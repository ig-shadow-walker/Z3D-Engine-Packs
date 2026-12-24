//! Marks on the ground: scorches, frost, rings, foam (the reference's `GroundDecals`). A spell
//! asks for one with [`Fx::decal`]; it spreads, ages and fades by itself.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, FxShapes, ShapeId, VfxSystems};

use crate::fx_uniforms;
use crate::runtime::{Fx, Spellbook};
use crate::settings::SpellbookSettings;
use crate::uniforms::{Uniforms, shape_desc};

/// What a mark is (the reference's `DecalType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DecalType {
    /// Burnt ground with cooling embers.
    #[default]
    Scorch,
    /// An expanding water ring.
    Ripple,
    /// Radial fractures with a hot glow.
    Crack,
    /// A thin expanding ring.
    Shockwave,
    /// A soft puff of dust hugging the ground.
    DustRing,
    /// Sea foam spreading over wet stone.
    Foam,
    /// Rime creeping outward in plates.
    Frost,
    /// A branching electric burn.
    Arc,
}

impl DecalType {
    /// Drawn as added light (the others cover the floor).
    pub fn additive(self) -> bool {
        matches!(self, DecalType::Ripple | DecalType::Shockwave | DecalType::Arc)
    }
}

/// A mark's numbers (the reference's `spawn` options, with its defaults).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecalOptions {
    /// Metres.
    pub radius: f32,
    /// Seconds.
    pub life: f32,
    /// `None`: a scorch's dark ground and embers.
    pub color_a: Option<Vec3>,
    pub color_b: Option<Vec3>,
    pub intensity: f32,
    /// A crack's or a ring's thickness; frost's grain.
    pub width: f32,
    /// How much wider it gets over its life (0: it keeps its size).
    pub growth: f32,
    /// How far above the floor it lies, in metres.
    pub height: f32,
}

impl Default for DecalOptions {
    fn default() -> Self {
        DecalOptions { radius: 2.0, life: 2.0, color_a: None, color_b: None, intensity: 1.0, width: 0.12, growth: 0.0, height: 0.02 }
    }
}

fx_uniforms! {
    pub struct DecalU {
        kind: f32,
        additive: f32,
        age: f32,
        seed: f32,
        intensity: f32,
        width: f32,
        radius: f32,
        yaw: f32,
        color_a: Vec3,
        color_b: Vec3,
        centre: Vec3,
        size: f32,
        global_glow: f32,
    }
}

struct Decal {
    shape: Option<ShapeId>,
    additive: bool,
    floor: f32,
    age: f32,
    life: f32,
    radius: f32,
    growth: f32,
    u: DecalU,
}

/// The marks on the ground now, and the shapes they're drawn with (kept and reused).
#[derive(Default)]
pub struct Decals {
    active: Vec<Decal>,
    /// Free shapes: those that cover the floor, and those of added light.
    free: [Vec<ShapeId>; 2],
}

impl Decals {
    /// Lays a mark at `position` (cast space: only x and z are used; `floor` is the real floor's
    /// height under it). `seed` and `turn` are its own random numbers, 0 to 1. Spells call
    /// [`Fx::decal`], which gives all three.
    pub fn spawn(&mut self, kind: DecalType, position: Vec3, options: DecalOptions, floor: f32, seed: f32, turn: f32) {
        let o = options;
        let u = DecalU {
            kind: kind as u8 as f32,
            additive: if kind.additive() { 1.0 } else { 0.0 },
            age: 0.0,
            seed,
            intensity: o.intensity,
            width: o.width,
            radius: o.radius,
            yaw: turn * TAU,
            color_a: o.color_a.unwrap_or(Vec3::new(0.1, 0.06, 0.05)),
            color_b: o.color_b.unwrap_or(Vec3::new(1.0, 0.5, 0.15)),
            centre: Vec3::new(position.x, o.height, position.z),
            size: o.radius * 2.0,
            global_glow: 1.0,
        };
        self.active.push(Decal { shape: None, additive: kind.additive(), floor, age: 0.0, life: o.life.max(0.05), radius: o.radius, growth: o.growth, u });
    }

    /// Removes every mark now.
    pub fn clear(&mut self) {
        for decal in self.active.drain(..) {
            if let Some(id) = decal.shape {
                self.free[decal.additive as usize].push(id);
            }
        }
    }

    /// How many are on the ground.
    pub fn count(&self) -> usize {
        self.active.len()
    }
}

impl Fx<'_> {
    /// A mark on the ground at `position` (cast space): the reference's `ctx.decals.spawn`.
    pub fn decal(&mut self, kind: DecalType, position: Vec3, options: DecalOptions) {
        let seed = self.rand();
        let turn = self.rand();
        self.decals.spawn(kind, position, options, self.floor, seed, turn);
    }
}

/// three.js's `PlaneGeometry(1, 1)` laid flat: x and -y of the plane along the floor's x and z.
fn decal_mesh() -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [-0.5, 0.0, 0.5], [0.5, 0.0, 0.5]]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 1.0], [1.0, 1.0], [0.0, 0.0], [1.0, 0.0]]);
    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 4]);
    mesh.insert_indices(Indices::U32(vec![0, 2, 1, 2, 3, 1]));
    mesh
}

/// Ages every mark and draws it; a finished one gives its shape back.
pub fn update_decals(time: Res<Time>, settings: Res<SpellbookSettings>, mut book: ResMut<Spellbook>, mut shapes: ResMut<FxShapes>) {
    let Decals { active, free } = &mut book.decals;
    for id in free.iter().flatten() {
        shapes.get_mut(*id).visible = false;
    }
    if active.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    active.retain_mut(|decal| {
        decal.age += dt;
        let t = decal.age / decal.life;
        let pool = &mut free[decal.additive as usize];
        let additive = decal.additive;
        let id = *decal.shape.get_or_insert_with(|| {
            pool.pop().unwrap_or_else(|| {
                let (label, blend, bias) = if additive { ("Decal (light)", FxBlend::Add, -1.0) } else { ("Decal", FxBlend::Blend, -3.0) };
                let mut desc = shape_desc::<DecalU>(label, decal_mesh(), "effects/decals.wesl", include_str!("decals.wesl"), blend, true);
                // Under the other effects standing at the same place.
                desc.depth_bias = bias;
                shapes.add(desc)
            })
        });
        let shape = shapes.get_mut(id);
        if t >= 1.0 {
            shape.visible = false;
            pool.push(id);
            return false;
        }
        decal.u.age = t;
        decal.u.size = decal.radius * 2.0 * (1.0 + decal.growth * t);
        decal.u.global_glow = settings.glow;
        decal.u.set(shape);
        shape.floor = decal.floor;
        shape.visible = true;
        true
    });
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, update_decals.in_set(VfxSystems::Simulate));
}
