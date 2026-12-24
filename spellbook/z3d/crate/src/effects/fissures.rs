//! Cracks in the ground (the reference's `GroundFissures`): a network of molten cracks racing
//! outward from an impact, with blocks of basalt heaved up along its lips. A spell asks for one
//! with [`Fx::fissure`].
//!
//! The network is generated in a disc of radius 1 (main arms that meander, each shedding side
//! branches) and scaled by its radius in the shader. The settings are the meteor's
//! (`fissure*` and its colours), as in the reference: they're taken when the ground tears.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, FxShapes, ShapeId, VfxSystems};

use crate::fx_uniforms;
use crate::geometry::{AsteroidOptions, asteroid_triangles, flat_mesh};
use crate::math::{ease, lerp, saturate};
use crate::runtime::{Fx, Spellbook};
use crate::settings::{Meteor, SpellbookSettings};
use crate::uniforms::{Uniforms, shape_desc};

/// Ribbon nodes across a whole network: the generator stops when it runs out.
const MAX_NODES: usize = 900;
/// Basalt chunks heaved up along the lips.
const MAX_LIPS: usize = 44;
/// Branches are generated at this count; the density setting culls them.
const MAX_BRANCHES: usize = 8;
/// The centreline's step, in the unit disc.
const STEP: f32 = 0.045;

/// Where and how long (the reference's `spawn` options).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FissureOptions {
    /// The network's reach in metres (`None`: the meteor's `fissureRadius`).
    pub radius: Option<f32>,
    /// Seconds (`None`: the meteor's `fissureLife`).
    pub life: Option<f32>,
    /// How far above the floor it lies, in metres.
    pub height: f32,
}

impl Default for FissureOptions {
    fn default() -> Self {
        FissureOptions { radius: None, life: None, height: 0.02 }
    }
}

/// The settings a fissure reads (the meteor's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FissureSettings {
    pub radius: f32,
    pub life: f32,
    /// Main cracks radiating from the impact.
    pub arms: f32,
    /// How hard an arm veers, radians a unit walked.
    pub wander: f32,
    /// The share of the branches kept, 0 to 1.
    pub branches: f32,
    pub branch_length: f32,
    /// The core's width in metres.
    pub width: f32,
    pub heat: f32,
    pub pulse: f32,
    /// Metres a second the front races out.
    pub growth: f32,
    pub rock_size: f32,
    pub color_scorch: Vec3,
    pub color_flame_edge: Vec3,
    pub color_crack: Vec3,
    pub color_hot: Vec3,
    pub color_char: Vec3,
}

impl From<&Meteor> for FissureSettings {
    fn from(c: &Meteor) -> Self {
        FissureSettings {
            radius: c.fissure_radius,
            life: c.fissure_life,
            arms: c.fissure_arms,
            wander: c.fissure_wander,
            branches: c.fissure_branches,
            branch_length: c.fissure_branch_length,
            width: c.fissure_width,
            heat: c.fissure_heat,
            pulse: c.fissure_pulse,
            growth: c.fissure_growth,
            rock_size: c.fissure_rock_size,
            color_scorch: c.color_scorch,
            color_flame_edge: c.color_flame_edge,
            color_crack: c.color_crack,
            color_hot: c.color_hot,
            color_char: c.color_char,
        }
    }
}

fx_uniforms! {
    pub struct FissureU {
        pass: f32,
        radius: f32,
        width: f32,
        branch_frac: f32,
        len_frac: f32,
        grown: f32,
        heat: f32,
        pulse: f32,
        fade: f32,
        yaw: f32,
        centre: Vec3,
        color_seam: Vec3,
        color_red: Vec3,
        color_orange: Vec3,
        color_white: Vec3,
        global_glow: f32,
    }
}

fx_uniforms! {
    pub struct FissureLipU {
        color: Vec3,
    }
}

/// A chunk of basalt on a lip: dice only (its metres come from the settings).
#[derive(Clone, Copy, Default)]
struct Lip {
    /// Where it sits, in the unit disc.
    x: f32,
    z: f32,
    /// Across the crack, signed: which lip.
    side_x: f32,
    side_z: f32,
    yaw: f32,
    /// How far along the crack it sits, 0 to 1.
    dist: f32,
    size: f32,
    flat: f32,
    offset: f32,
}

/// The shapes one fissure is drawn with: the underglow, the core, the basalt.
#[derive(Clone, Copy)]
struct Drawn {
    glow: ShapeId,
    core: ShapeId,
    lips: ShapeId,
}

struct Fissure {
    drawn: Option<Drawn>,
    /// The freshly generated ribbons, until they reach the shapes.
    ribbons: Option<Mesh>,
    lips: Vec<Lip>,
    /// What the basalt was last posed with (the front, the sinking).
    posed: Option<(f32, f32)>,
    /// In cast space (x, height, z), with the floor it lies on.
    centre: Vec3,
    floor: f32,
    yaw: f32,
    age: f32,
    life: f32,
    radius: f32,
    c: FissureSettings,
}

/// The fissures open now, and the shapes they're drawn with (kept and reused).
#[derive(Default)]
pub struct Fissures {
    active: Vec<Fissure>,
    free: Vec<Drawn>,
    /// The block of basalt every chunk is a copy of.
    rock: Vec<Vec3>,
}

/// A fresh network in the unit disc: its ribbons' mesh and the chunks along its lips.
///
/// The walk is deliberately not radial: an arm veers as it advances and its branches veer
/// harder, which is the difference between a crack and a star of spokes.
fn generate(arms: usize, wander: f32, rand: &mut dyn FnMut() -> f32) -> (Mesh, Vec<Lip>) {
    #[derive(Clone, Copy)]
    struct Laid {
        x: f32,
        z: f32,
        angle: f32,
        dist: f32,
    }
    struct Net {
        positions: Vec<[f32; 3]>,
        a: Vec<[f32; 4]>,
        b: Vec<[f32; 4]>,
        indices: Vec<u32>,
        nodes: usize,
    }
    let mut net = Net { positions: Vec::new(), a: Vec::new(), b: Vec::new(), indices: Vec::new(), nodes: 0 };
    let range = |rand: &mut dyn FnMut() -> f32, a: f32, b: f32| a + rand() * (b - a);

    // Walks one crack across the floor; gives the nodes it laid, for branches to hang off.
    #[allow(clippy::too_many_arguments)]
    let walk = |net: &mut Net, rand: &mut dyn FnMut() -> f32, start_x: f32, start_z: f32, heading: f32, length: f32, rank: f32, origin_dist: f32, width_scale: f32| {
        let mut laid = Vec::new();
        let (mut x, mut z, mut angle, mut jitter) = (start_x, start_z, heading, 1.0f32);
        let curvature = range(rand, -wander, wander);
        let first = net.nodes;
        let mut travelled = 0.0f32;
        while travelled <= length {
            // A smoothed random walk: the width varies organically from node to node.
            jitter = (jitter + range(rand, -0.18, 0.18)).clamp(0.6, 1.45);
            let dist = saturate(origin_dist + travelled);
            // A crack ends in a needle, not a rounded cap.
            let tip = saturate((length - travelled) / 0.22).powf(0.65);
            let width = jitter * width_scale * if rank > 0.0 { 0.62 } else { tip };
            if net.nodes >= MAX_NODES {
                break;
            }
            // Across the crack: at right angles to its heading, in the floor.
            let (sx, sz) = ((angle + FRAC_PI_2).cos(), (angle + FRAC_PI_2).sin());
            for across in [-1.0, 1.0] {
                net.positions.push([x, 0.0, z]);
                net.a.push([sx, sz, across, dist]);
                net.b.push([width, if rank > 0.0 { travelled } else { 0.0 }, if rank > 0.0 { length } else { 1.0 }, rank]);
            }
            net.nodes += 1;
            laid.push(Laid { x, z, angle, dist });

            x += angle.cos() * STEP;
            z += angle.sin() * STEP;
            // It veers, with a little stagger so the line is never smooth...
            angle += curvature * STEP + range(rand, -0.35, 0.35) * STEP;
            // ... but is pulled back toward its launch bearing, or a steady veer curls an arm
            // into a circle instead of driving it away from the impact.
            angle = lerp(angle, heading, 0.06);
            travelled += STEP;
        }
        // Each run is stitched by itself: separate runs are never joined.
        for i in first..net.nodes.saturating_sub(1).max(first) {
            let v = (i * 2) as u32;
            net.indices.extend_from_slice(&[v, v + 1, v + 2, v + 1, v + 3, v + 2]);
        }
        laid
    };

    let spin = rand() * TAU;
    let mut mains = Vec::with_capacity(arms);
    for i in 0..arms {
        // Uneven spacing: equal angles read as a star however much they meander.
        let heading = spin + (i as f32 / arms as f32) * TAU + range(rand, -0.45, 0.45);
        let length = range(rand, 0.6, 1.0);
        // Just outside the crater's mouth rather than at a single point.
        let r0 = range(rand, 0.04, 0.12);
        mains.push(walk(&mut net, rand, heading.cos() * r0, heading.sin() * r0, heading, length, 0.0, r0, 1.0));
    }

    // Branches, hung off the arms.
    for b in 0..MAX_BRANCHES {
        let arm = &mains[((rand() * mains.len() as f32) as usize).min(mains.len() - 1)];
        if arm.len() < 4 {
            continue;
        }
        let at = arm[(range(rand, 1.0, (arm.len() - 1) as f32) as usize).min(arm.len() - 1)];
        let side = if rand() < 0.5 { 1.0 } else { -1.0 };
        // 32 to 72 degrees off the parent, like a lightning fork.
        let heading = at.angle + side * range(rand, 0.55, 1.25);
        let length = range(rand, 0.18, 0.42);
        walk(&mut net, rand, at.x, at.z, heading, length, (b + 1) as f32 / MAX_BRANCHES as f32, at.dist, 0.8);
    }

    // Basalt along the lips.
    let mut lips = Vec::new();
    for arm in &mains {
        let mut i = 2;
        while i < arm.len() && lips.len() < MAX_LIPS {
            let point = arm[i];
            let which = if i % 6 == 2 { 1.0 } else { -1.0 };
            lips.push(Lip {
                x: point.x,
                z: point.z,
                side_x: (point.angle + FRAC_PI_2).cos() * which,
                side_z: (point.angle + FRAC_PI_2).sin() * which,
                yaw: point.angle + range(rand, -0.5, 0.5),
                dist: point.dist,
                size: rand(),
                flat: rand(),
                offset: rand(),
            });
            i += 3;
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    if net.indices.is_empty() {
        // Nothing to draw (a hidden triangle keeps the mesh whole).
        net.positions = vec![[0.0; 3]; 3];
        net.a = vec![[0.0; 4]; 3];
        net.b = vec![[0.0, 0.0, 1.0, 2.0]; 3];
        net.indices = vec![0, 1, 2];
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, net.positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], net.a);
    mesh.insert_attribute(ATTRIBUTE_FX[1], net.b);
    mesh.insert_indices(Indices::U32(net.indices));
    (mesh, lips)
}

impl Fissures {
    /// Tears the ground open at `position` (cast space: only x and z are used; `floor` is the
    /// real floor's height there). `rand` gives the network its dice. Spells call
    /// [`Fx::fissure`], which gives both.
    pub fn spawn(&mut self, position: Vec3, options: FissureOptions, settings: FissureSettings, floor: f32, rand: &mut dyn FnMut() -> f32) {
        let c = settings;
        let yaw = rand() * TAU;
        let (ribbons, lips) = generate((c.arms.round() as usize).max(2), c.wander, rand);
        self.active.push(Fissure {
            drawn: None,
            ribbons: Some(ribbons),
            lips,
            posed: None,
            centre: Vec3::new(position.x, options.height, position.z),
            floor,
            yaw,
            age: 0.0,
            life: options.life.unwrap_or(c.life).max(0.2),
            radius: options.radius.unwrap_or(c.radius),
            c,
        });
    }

    /// Closes every fissure now.
    pub fn clear(&mut self) {
        for fissure in self.active.drain(..) {
            self.free.extend(fissure.drawn);
        }
    }

    /// How many are open.
    pub fn count(&self) -> usize {
        self.active.len()
    }
}

impl Fx<'_> {
    /// Tears the ground open at `position` (cast space): the reference's `ctx.fissures.spawn`.
    /// `settings` are the meteor's (`FissureSettings::from(s)`).
    pub fn fissure(&mut self, position: Vec3, options: FissureOptions, settings: FissureSettings) {
        let mut rng = self.rng;
        let mut rand = || {
            rng = crate::runtime::pcg(rng);
            (rng >> 8) as f32 * (1.0 / 16_777_216.0)
        };
        self.fissures.spawn(position, options, settings, self.floor, &mut rand);
        self.rng = rng;
    }
}

/// The chunks that have come up, placed in cast space, as one mesh.
fn pose_lips(fissure: &Fissure, rock: &[Vec3], grown: f32, sink: f32) -> Option<Mesh> {
    let c = &fissure.c;
    let turn = Quat::from_rotation_y(fissure.yaw);
    let mut triangles = Vec::new();
    for lip in &fissure.lips {
        // Chunks are heaved up as the crack's front passes them.
        let emerge = saturate((grown - lip.dist) / 0.18);
        if emerge <= 0.0 {
            continue;
        }
        let size = c.rock_size * lerp(0.55, 1.35, lip.size);
        let out = c.width * 0.55 + lip.offset * c.width * 0.6 + size * 0.15;
        // Sunk well in, so only the top ridge breaks through: broken crust, not pebbles.
        let position = Vec3::new(lip.x * fissure.radius + lip.side_x * out, -size * lerp(0.3, 0.6, lip.flat) - sink * (size * 2.0 + 0.4), lip.z * fissure.radius + lip.side_z * out);
        let grow = ease::out_back(emerge);
        let scale = Vec3::new(size * grow, size * lerp(0.45, 0.85, lip.flat) * grow, size * 0.8 * grow);
        let spin = Quat::from_rotation_y(lip.yaw);
        triangles.extend(rock.iter().map(|p| fissure.centre + turn * (position + spin * (*p * scale))));
    }
    (!triangles.is_empty()).then(|| flat_mesh(&triangles))
}

/// Ages every fissure, runs its front out and draws it; a finished one gives its shapes back.
pub fn update_fissures(time: Res<Time>, settings: Res<SpellbookSettings>, mut book: ResMut<Spellbook>, mut shapes: ResMut<FxShapes>) {
    let Fissures { active, free, rock } = &mut book.fissures;
    for drawn in free.iter() {
        for id in [drawn.glow, drawn.core, drawn.lips] {
            shapes.get_mut(id).visible = false;
        }
    }
    if active.is_empty() {
        return;
    }
    if rock.is_empty() {
        // Few cuts: these want to read as blocks of crust shouldered out of the ground.
        *rock = asteroid_triangles(&AsteroidOptions { seed: 4.2, detail: 1.0, lumpiness: 0.34, cuts: 3.0, cut_depth: 0.16, craters: 2.0, ..default() });
    }
    let dt = time.delta_secs();
    active.retain_mut(|fissure| {
        let drawn = *fissure.drawn.get_or_insert_with(|| {
            free.pop().unwrap_or_else(|| {
                let blank = || {
                    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
                    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3]);
                    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 3]);
                    mesh.insert_attribute(ATTRIBUTE_FX[1], vec![[0.0f32; 4]; 3]);
                    mesh
                };
                // The underglow is drawn first, so the core adds on top of it.
                let mut glow = shape_desc::<FissureU>("Fissure glow", blank(), "effects/fissures.wesl", include_str!("fissures.wesl"), FxBlend::Add, true);
                glow.depth_bias = -2.0;
                let mut core = shape_desc::<FissureU>("Fissure core", blank(), "effects/fissures.wesl", include_str!("fissures.wesl"), FxBlend::Add, true);
                core.depth_bias = -0.5;
                let mut lips = shape_desc::<FissureLipU>("Fissure basalt", flat_mesh(&[Vec3::ZERO; 3]), "effects/fissure_lips.wesl", include_str!("fissure_lips.wesl"), FxBlend::Opaque, false);
                lips.double_sided = false;
                lips.shadows = true;
                Drawn { glow: shapes.add(glow), core: shapes.add(core), lips: shapes.add(lips) }
            })
        });
        if let Some(mesh) = fissure.ribbons.take() {
            shapes.get_mut(drawn.glow).set_mesh(mesh.clone());
            shapes.get_mut(drawn.core).set_mesh(mesh);
        }

        fissure.age += dt;
        let c = &fissure.c;
        let t = saturate(fissure.age / fissure.life);
        if t >= 1.0 {
            for id in [drawn.glow, drawn.core, drawn.lips] {
                shapes.get_mut(id).visible = false;
            }
            free.push(drawn);
            return false;
        }

        // The front races out from the impact, then the lips sink back as it dies.
        let grown = saturate((fissure.age * c.growth) / fissure.radius.max(0.05));
        let sink = ease::in_cubic(saturate((t - 0.82) / 0.18));
        // The melt cools long before the crack closes, then the whole thing fades.
        let heat = c.heat * (1.0 - ease::in_quad(saturate((t - 0.25) / 0.75))) * settings.shader_intensity;
        let fade = 1.0 - ease::in_quad(saturate((t - 0.7) / 0.3));

        for (id, pass, width) in [(drawn.glow, 1.0, c.width * 3.4 + 0.16), (drawn.core, 0.0, c.width)] {
            let shape = shapes.get_mut(id);
            FissureU {
                pass,
                radius: fissure.radius,
                width,
                branch_frac: saturate(c.branches),
                len_frac: saturate(c.branch_length),
                grown,
                heat,
                pulse: c.pulse,
                fade,
                yaw: fissure.yaw,
                centre: fissure.centre,
                color_seam: c.color_scorch,
                color_red: c.color_flame_edge,
                color_orange: c.color_crack,
                color_white: c.color_hot,
                global_glow: settings.glow,
            }
            .set(shape);
            shape.floor = fissure.floor;
            shape.visible = true;
        }

        // The basalt is posed again only while it moves.
        if fissure.posed != Some((grown, sink)) {
            fissure.posed = Some((grown, sink));
            let mesh = pose_lips(fissure, rock, grown, sink);
            let shape = shapes.get_mut(drawn.lips);
            shape.visible = mesh.is_some();
            if let Some(mesh) = mesh {
                shape.set_mesh(mesh);
            }
        }
        let shape = shapes.get_mut(drawn.lips);
        // Charred, not grey: these sit in the melt.
        FissureLipU { color: fissure.c.color_char }.set(shape);
        shape.floor = fissure.floor;
        true
    });
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, update_fissures.in_set(VfxSystems::Simulate));
}
