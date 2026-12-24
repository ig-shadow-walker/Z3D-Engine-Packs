//! The ember trails (the reference's materials/EmberTrailMaterial.js): one camera-facing ribbon
//! per bird of a `Swarm`, the flock's own closed-form path evaluated backwards in each bird's
//! clock. The path numbers are the flock's, copied every frame from `Swarm::path()` (the
//! reference shares the flock's uniform objects).

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::uniforms::shape_desc;
use crate::vfx::swarm::SwarmPath;

fx_uniforms! {
    pub struct EmberTrailU {
        // The flock's path (vfx/swarm.wesl's names).
        seed: f32,
        lead_mode: f32,
        lead_a: Vec3,
        lead_b: Vec3,
        forward: Vec3,
        side_axis: Vec3,
        lead_rise: f32,
        lead_s: f32,
        lead_rate: f32,
        orbit_radius: f32,
        orbit_height: f32,
        orbit_turns: f32,
        lattice: Vec3,
        spacing_side: f32,
        spacing_up: f32,
        lag: f32,
        jitter: f32,
        churn: f32,
        breathe: f32,
        breathe_rate: f32,
        wander: f32,
        wander_scale: f32,
        wander_speed: f32,
        gather: f32,

        // The ribbon.
        span: f32,
        width: f32,
        width_taper: f32,
        lift: f32,
        sag: f32,
        wobble: f32,
        wobble_scale: f32,
        wobble_speed: f32,
        reveal: f32,
        reveal_spread: f32,
        fade: f32,

        color_a: Vec3,
        color_b: Vec3,
        color_c: Vec3,
        color_d: Vec3,
        tint: f32,
        tint_along: f32,
        tint_jitter: f32,
        core: f32,
        head_bias: f32,
        opacity: f32,
        glow: f32,
        soft_fade: f32,
        global_glow: f32,
    }
}

impl EmberTrailU {
    /// The flock's path numbers, as the flock's shader has them this frame.
    pub fn set_path(&mut self, p: &SwarmPath) {
        self.seed = p.seed;
        self.lead_mode = p.lead_mode;
        self.lead_a = p.lead_a;
        self.lead_b = p.lead_b;
        self.forward = p.forward;
        self.side_axis = p.side_axis;
        self.lead_rise = p.lead_rise;
        self.lead_s = p.lead_s;
        self.lead_rate = p.lead_rate;
        self.orbit_radius = p.orbit_radius;
        self.orbit_height = p.orbit_height;
        self.orbit_turns = p.orbit_turns;
        self.lattice = p.lattice;
        self.spacing_side = p.spacing_side;
        self.spacing_up = p.spacing_up;
        self.lag = p.lag;
        self.jitter = p.jitter;
        self.churn = p.churn;
        self.breathe = p.breathe;
        self.breathe_rate = p.breathe_rate;
        self.wander = p.wander;
        self.wander_scale = p.wander_scale;
        self.wander_speed = p.wander_speed;
        self.gather = p.gather;
    }
}

/// One ribbon of `nodes` nodes per seed (the reference's `createBoltRibbonGeometry`, instanced
/// there, merged here): position (v, side, 0), fx0 = (the bird's seed, its slot, 0, 0).
pub fn ember_trail_mesh(nodes: usize, seeds: &[f32]) -> Mesh {
    let steps = nodes.max(2);
    let count = seeds.len().max(1);
    let mut positions = Vec::with_capacity(count * steps * 2);
    let mut birds = Vec::with_capacity(count * steps * 2);
    let mut indices = Vec::with_capacity(count * (steps - 1) * 6);
    for slot in 0..count {
        let seed = seeds.get(slot).copied().unwrap_or(0.0);
        let base = (slot * steps * 2) as u32;
        for i in 0..steps {
            let t = i as f32 / (steps - 1) as f32;
            positions.push([t, -1.0, 0.0]);
            positions.push([t, 1.0, 0.0]);
            birds.push([seed, slot as f32, 0.0, 0.0]);
            birds.push([seed, slot as f32, 0.0, 0.0]);
        }
        for i in 0..(steps - 1) as u32 {
            let a = base + i * 2;
            indices.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], birds);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The trails' shape: additive, depth-tested, no depth write.
pub fn ember_trail_shape(nodes: usize, seeds: &[f32]) -> ShapeDesc {
    let mut desc = shape_desc::<EmberTrailU>("EmberTrail", ember_trail_mesh(nodes, seeds), "materials/ember_trail.wesl", include_str!("ember_trail.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    desc
}
