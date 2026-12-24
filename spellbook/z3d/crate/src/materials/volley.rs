//! Arcane Volley's two draws (the reference's `VolleyMaterial`): the trails and the heads, both
//! placed by the same flight in `volley.wesl`. `bolt_point` is that flight on the CPU, for the
//! light and the motes: change one and change the other.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::create_bolt_ribbon_geometry;
use crate::settings::{Arcanevolley, SpellbookSettings};
use crate::uniforms::shape_desc;

/// The most bolts: `bolts` stops here, and the meshes are built for it.
pub const MAX_BOLTS: usize = 8;

/// Lateral : vertical cycles over the flight, a bolt. Near-coprime, so the bolts cross at
/// irregular intervals instead of all reaching their widest point together.
pub const RATIOS: [[f32; 2]; MAX_BOLTS] = [[1.0, 2.0], [2.0, 3.0], [3.0, 2.0], [2.0, 1.0], [3.0, 4.0], [1.0, 3.0], [4.0, 3.0], [5.0, 3.0]];

/// The two draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolleyPass {
    Trail,
    Head,
}

fx_uniforms! {
    pub struct VolleyU {
        pass: f32,
        hand: Vec3,
        target: Vec3,
        side: Vec3,
        seed: f32,
        count: f32,
        ratio: [Vec4; 8],
        weave_side: f32,
        weave_up: f32,
        weave_turns: f32,
        weave_phase: f32,
        weave_decay: f32,
        path_curve: f32,
        orbit_turns: f32,
        orbit_start: f32,
        charge_curve: f32,
        q_head: f32,
        q_tail: f32,
        fade: f32,
        width: f32,
        taper: f32,
        flicker: f32,
        flicker_speed: f32,
        core_sharp: f32,
        core_width: f32,
        halo_falloff: f32,
        halo_opacity: f32,
        opacity: f32,
        glow: f32,
        soft_fade: f32,
        color_a: Vec3,
        color_b: Vec3,
        color_c: Vec3,
        color_d: Vec3,
        size: f32,
        soft: f32,
        color_core: Vec3,
        color_rim: Vec3,
        global_glow: f32,
    }
}

/// A cast's own state (the reference's `sync` argument).
#[derive(Clone, Copy, Debug, Default)]
pub struct VolleyState {
    /// Where the bolts gather and where they all arrive, in cast space.
    pub hand: Vec3,
    pub target: Vec3,
    pub side: Vec3,
    pub seed: f32,
    pub count: f32,
    pub q_head: f32,
    pub q_tail: f32,
    pub fade: f32,
}

/// One draw's numbers from the settings and the cast's state.
pub fn volley_uniforms(pass: VolleyPass, state: &VolleyState, c: &Arcanevolley, g: &SpellbookSettings) -> VolleyU {
    let mut ratio = [Vec4::ZERO; 8];
    for (r, pair) in ratio.iter_mut().zip(RATIOS) {
        *r = Vec4::new(pair[0], pair[1], 0.0, 0.0);
    }
    let mut u = VolleyU {
        pass: 0.0,
        hand: state.hand,
        target: state.target,
        side: state.side,
        seed: state.seed,
        count: state.count,
        ratio,
        weave_side: c.weave_side,
        weave_up: c.weave_up,
        weave_turns: c.weave_turns,
        weave_phase: c.weave_phase,
        weave_decay: c.weave_decay,
        path_curve: c.path_curve,
        orbit_turns: c.orbit_turns,
        orbit_start: c.orbit_start,
        charge_curve: c.charge_curve,
        q_head: state.q_head,
        q_tail: state.q_tail,
        fade: state.fade,
        global_glow: g.glow,
        ..default()
    };
    match pass {
        VolleyPass::Trail => {
            u.width = c.trail_width;
            u.taper = c.trail_taper;
            u.flicker = c.trail_flicker;
            u.flicker_speed = c.trail_flicker_speed;
            u.core_sharp = c.trail_core_sharp;
            u.core_width = c.trail_core_width;
            u.halo_falloff = c.trail_halo_falloff;
            u.halo_opacity = c.trail_halo_opacity;
            u.opacity = c.trail_opacity * g.opacity;
            u.glow = c.trail_glow * g.glow;
            u.soft_fade = c.trail_soft_fade;
            u.color_a = c.color_trail_a;
            u.color_b = c.color_trail_b;
            u.color_c = c.color_trail_c;
            u.color_d = c.color_trail_d;
        }
        VolleyPass::Head => {
            u.pass = 1.0;
            u.size = c.head_size;
            u.core_sharp = c.head_core_sharp;
            u.soft = c.head_soft;
            u.glow = c.head_glow * g.glow;
            u.opacity = c.head_opacity * g.opacity;
            u.soft_fade = c.head_soft_fade;
            u.color_core = c.color_head_core;
            u.color_rim = c.color_head_rim;
        }
    }
    u
}

/// One quad a bolt, corners (±1, ±1), `fx0.x` the bolt's index (the reference's
/// `createHeadQuadGeometry`, merged).
pub fn head_quad_mesh(bolts: usize) -> Mesh {
    let count = bolts.max(1);
    let mut positions = Vec::with_capacity(count * 4);
    let mut fx0 = Vec::with_capacity(count * 4);
    let mut indices = Vec::with_capacity(count * 6);
    for i in 0..count {
        let base = (i * 4) as u32;
        positions.extend_from_slice(&[[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]]);
        fx0.extend_from_slice(&[[i as f32, 0.0, 0.0, 0.0]; 4]);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], fx0);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// One draw: the trails are ribbons of `nodes` samples, a bolt each.
pub fn volley_shape(pass: VolleyPass, nodes: usize) -> ShapeDesc {
    let (label, mesh) = match pass {
        VolleyPass::Trail => ("Volley trails", create_bolt_ribbon_geometry(nodes, MAX_BOLTS)),
        VolleyPass::Head => ("Volley heads", head_quad_mesh(MAX_BOLTS)),
    };
    let mut desc = shape_desc::<VolleyU>(label, mesh, "materials/volley.wesl", include_str!("volley.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    // The heads over the trails.
    desc.depth_bias = if pass == VolleyPass::Head { 2.0 } else { 0.0 };
    desc
}

/// Where bolt `bolt` is at `q` (see `volley.wesl`), given the frame across the flight.
#[allow(clippy::too_many_arguments)]
pub fn bolt_point(c: &Arcanevolley, seed: f32, bolt: usize, count: usize, q: f32, hand: Vec3, target: Vec3, n1: Vec3, n2: Vec3) -> Vec3 {
    use std::f32::consts::TAU;
    let tau = q.clamp(0.0, 1.0);
    let wind = q.clamp(-1.0, 0.0);
    let ratio = RATIOS[bolt.min(MAX_BOLTS - 1)];

    let mut phase = (bolt as f32 / count.max(1) as f32) * TAU + seed;
    phase += wind * c.orbit_turns * TAU;

    let grow = (1.0 + wind).max(0.0).powf(c.charge_curve.max(0.05));
    let gate = c.orbit_start + (1.0 - c.orbit_start) * grow;
    let decay = (1.0 - tau).powf(c.weave_decay.max(0.01)) * gate;

    let mut out = hand.lerp(target, tau.powf(c.path_curve.max(0.05)));
    out += n1 * (c.weave_side * decay * (TAU * ratio[0] * c.weave_turns * tau + phase).sin());
    out += n2 * (c.weave_up * decay * (TAU * ratio[1] * c.weave_turns * tau + phase + c.weave_phase).sin());
    out
}
