//! Bursts: expanding shells of light at impacts (the reference's `BurstSphere`). A spell asks
//! for one with [`Fx::burst`]; it swells, billows and dissolves by itself.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, FxShapes, ShapeId, VfxSystems};

use crate::fx_uniforms;
use crate::geometry::icosphere_triangles;
use crate::math::ease;
use crate::runtime::{Fx, Spellbook};
use crate::settings::SpellbookSettings;
use crate::uniforms::{Uniforms, shape_desc};

/// What a burst is made of (the reference's `BurstMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BurstMode {
    /// A billowing fireball.
    #[default]
    Fire,
    /// A splash dome, bright at its rim.
    Water,
    /// A thin pressure shell.
    Air,
    /// A dense ball of dust.
    Earth,
    /// A shell of freezing vapour tearing into plates.
    Frost,
    /// Ionised air: filaments racing over a near-invisible shell.
    Storm,
}

/// A burst's numbers (the reference's `spawn` options, with its defaults).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BurstOptions {
    /// Its radius at the start, and when it's gone, in metres.
    pub radius: f32,
    pub end_radius: f32,
    /// Seconds.
    pub life: f32,
    pub intensity: f32,
    pub opacity: f32,
    pub fresnel: f32,
    /// How far the surface billows.
    pub displace: f32,
    pub turbulence: f32,
    /// Its colours from hot to cool (`None`: a fireball's).
    pub color_a: Option<Vec3>,
    pub color_b: Option<Vec3>,
    pub color_c: Option<Vec3>,
    /// Its height as a share of its width.
    pub squash: f32,
}

impl Default for BurstOptions {
    fn default() -> Self {
        BurstOptions { radius: 0.4, end_radius: 3.0, life: 0.9, intensity: 1.0, opacity: 1.0, fresnel: 1.0, displace: 0.45, turbulence: 1.0, color_a: None, color_b: None, color_c: None, squash: 1.0 }
    }
}

fx_uniforms! {
    pub struct BurstU {
        mode: f32,
        age: f32,
        seed: f32,
        displace: f32,
        turbulence: f32,
        intensity: f32,
        fresnel: f32,
        opacity: f32,
        color_a: Vec3,
        color_b: Vec3,
        color_c: Vec3,
        centre: Vec3,
        scale: Vec3,
        global_glow: f32,
        shader_intensity: f32,
    }
}

struct Burst {
    shape: Option<ShapeId>,
    /// In cast space, with the floor it stands on.
    position: Vec3,
    floor: f32,
    age: f32,
    life: f32,
    radius: f32,
    end_radius: f32,
    squash: f32,
    u: BurstU,
}

/// The bursts in the air, and the shapes they're drawn with (kept and reused).
#[derive(Default)]
pub struct Bursts {
    active: Vec<Burst>,
    free: Vec<ShapeId>,
    mesh: Option<Mesh>,
}

impl Bursts {
    /// Starts a burst at `position` (cast space; `floor` is the real floor's height under it).
    /// `seed` is its own random number, 0 to 10. Spells call [`Fx::burst`], which gives both.
    pub fn spawn(&mut self, mode: BurstMode, position: Vec3, options: BurstOptions, floor: f32, seed: f32) {
        let o = options;
        let u = BurstU {
            mode: mode as u8 as f32,
            age: 0.0,
            seed,
            displace: o.displace,
            turbulence: o.turbulence,
            intensity: o.intensity,
            fresnel: o.fresnel,
            opacity: o.opacity,
            color_a: o.color_a.unwrap_or(Vec3::new(1.0, 0.9, 0.6)),
            color_b: o.color_b.unwrap_or(Vec3::new(1.0, 0.45, 0.1)),
            color_c: o.color_c.unwrap_or(Vec3::new(0.4, 0.08, 0.03)),
            ..default()
        };
        self.active.push(Burst { shape: None, position, floor, age: 0.0, life: o.life.max(0.05), radius: o.radius, end_radius: o.end_radius, squash: o.squash, u });
    }

    /// Ends every burst now.
    pub fn clear(&mut self) {
        for burst in self.active.drain(..) {
            self.free.extend(burst.shape);
        }
    }

    /// How many are in the air.
    pub fn count(&self) -> usize {
        self.active.len()
    }
}

impl Fx<'_> {
    /// An expanding shell at `position` (cast space): the reference's `ctx.bursts.spawn`.
    pub fn burst(&mut self, mode: BurstMode, position: Vec3, options: BurstOptions) {
        let seed = self.rand() * 10.0;
        self.bursts.spawn(mode, position, options, self.floor, seed);
    }
}

/// Bursts draw after every effect of a lower render order wherever it stands (the reference's
/// render order 14, the highest but the lens flare's). Natively the order is metres of view
/// depth, so 14 plus 46 m of margin: over the ash domes (12), particles (10, 12) and ground
/// fields (6, 8), and under the screen flash (100).
const DEPTH_BIAS: f32 = 60.0;

/// The unit sphere bursts are drawn on (three.js's `IcosahedronGeometry(1, 4)`).
fn burst_mesh() -> Mesh {
    let positions: Vec<[f32; 3]> = icosphere_triangles(4).iter().map(|p| p.to_array()).collect();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; positions.len()]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh
}

/// Ages every burst, swells it and draws it; a finished one gives its shape back.
pub fn update_bursts(time: Res<Time>, settings: Res<SpellbookSettings>, mut book: ResMut<Spellbook>, mut shapes: ResMut<FxShapes>) {
    let bursts = &mut book.bursts;
    for id in &bursts.free {
        shapes.get_mut(*id).visible = false;
    }
    if bursts.active.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    let Bursts { active, free, mesh } = bursts;
    active.retain_mut(|burst| {
        burst.age += dt;
        let t = (burst.age / burst.life).min(1.0);
        let id = *burst.shape.get_or_insert_with(|| {
            free.pop().unwrap_or_else(|| {
                let mesh = mesh.get_or_insert_with(burst_mesh).clone();
                let mut desc = shape_desc::<BurstU>("Burst", mesh, "effects/bursts.wesl", include_str!("bursts.wesl"), FxBlend::Add, true);
                desc.reads_depth = true;
                desc.depth_bias = DEPTH_BIAS;
                shapes.add(desc)
            })
        });
        let shape = shapes.get_mut(id);
        if t >= 1.0 {
            shape.visible = false;
            free.push(id);
            return false;
        }
        // Fast expansion that eases out.
        let scale = burst.radius + (burst.end_radius - burst.radius) * ease::out_quint(t);
        burst.u.age = t;
        burst.u.centre = burst.position;
        burst.u.scale = Vec3::new(scale, scale * burst.squash, scale);
        burst.u.global_glow = settings.glow;
        burst.u.shader_intensity = settings.shader_intensity;
        burst.u.set(shape);
        shape.floor = burst.floor;
        // The shader places the shell; this is where it sorts among see-through shapes.
        shape.transform.translation = burst.position;
        shape.visible = true;
        true
    });
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, update_bursts.in_set(VfxSystems::Simulate));
}
