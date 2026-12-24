//! Singularity's two own draws (the reference's `SingularityMaterial`): the infall, a ribbon per
//! stream on a closed-form in-spiral (`singularity.wesl`), and the event horizon, a camera-facing
//! disc darker than what it covers (`singularity_horizon.wesl`).

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, FxShape, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::create_bolt_ribbon_geometry;
use crate::settings::{Singularity, SpellbookSettings};
use crate::uniforms::{Uniforms, shape_desc};

fx_uniforms! {
    pub struct InfallU {
        age: f32,
        centre: Vec3,
        seed: f32,
        count: f32,
        fall_time: f32,
        radius_inner: f32,
        radius_outer: f32,
        horizon: f32,
        orbit_rate: f32,
        inclination: f32,
        flatten: f32,
        eject: f32,
        trail_time: f32,
        wobble: f32,
        wobble_turns: f32,
        width: f32,
        width_tail: f32,
        width_curve: f32,
        width_near: f32,
        enter: f32,
        exit: f32,
        open: f32,
        fade: f32,
        core_sharp: f32,
        heat: f32,
        glow: f32,
        global_glow: f32,
        opacity: f32,
        soft_fade: f32,
        color_tail: Vec3,
        color_head: Vec3,
        color_core: Vec3,
        color_halo: Vec3,
    }
}

fx_uniforms! {
    pub struct HorizonU {
        centre: Vec3,
        size: f32,
        radius: f32,
        edge: f32,
        ring: f32,
        ring_width: f32,
        ring_glow: f32,
        doppler: f32,
        halo: f32,
        halo_glow: f32,
        rim: f32,
        shimmer: f32,
        shimmer_rate: f32,
        opacity: f32,
        fade: f32,
        soft_fade: f32,
        global_glow: f32,
        color_void: Vec3,
        color_rim: Vec3,
        color_ring: Vec3,
        color_halo: Vec3,
    }
}

/// The cast's beats and place, handed to both draws.
#[derive(Clone, Copy, Debug, Default)]
pub struct WellState {
    /// The well, in cast space.
    pub centre: Vec3,
    pub age: f32,
    pub seed: f32,
    /// How much of the well exists, how far through the pull, the outward throw, the master fade.
    pub open: f32,
    pub pull: f32,
    pub blow: f32,
    pub fade: f32,
    /// Streams drawn.
    pub count: usize,
}

/// The infall: one ribbon of `nodes` samples a stream, `streams` of them.
pub fn infall_shape(nodes: usize, streams: usize) -> ShapeDesc {
    let mut desc = shape_desc::<InfallU>("Singularity:infall", create_bolt_ribbon_geometry(nodes, streams), "materials/singularity.wesl", include_str!("singularity.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    desc.depth_bias = 11.0;
    desc
}

/// One quad with uvs (the reference's `PlaneGeometry(1, 1)`): the shader places it. The empty
/// `fx0` gives the mesh the layout of a shape with its own vertex stage.
fn horizon_mesh() -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-0.5, 0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, -0.5, 0.0], [0.5, -0.5, 0.0]]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 1.0], [1.0, 1.0], [0.0, 0.0], [1.0, 0.0]]);
    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 4]);
    mesh.insert_indices(Indices::U32(vec![0, 2, 1, 2, 3, 1]));
    mesh
}

/// The horizon, drawn over the streams so they end at it.
pub fn horizon_shape() -> ShapeDesc {
    let mut desc = shape_desc::<HorizonU>("Singularity:horizon", horizon_mesh(), "materials/singularity_horizon.wesl", include_str!("singularity_horizon.wesl"), FxBlend::Blend, true);
    desc.reads_depth = true;
    desc.depth_bias = 13.0;
    desc
}

/// The settings and the cast's beats into the infall. The disc is narrower while the well forms
/// and while the pull hauls it in.
pub fn sync_infall(shape: &mut FxShape, c: &Singularity, g: &SpellbookSettings, state: &WellState) {
    let wide = c.disc_outer * c.zone_radius;
    let tight = c.disc_inner * c.zone_radius;
    let draw = 1.0 - c.disc_draw * state.pull;
    let open = c.disc_seed + (1.0 - c.disc_seed) * state.open;
    InfallU {
        age: state.age,
        centre: state.centre,
        seed: state.seed,
        count: state.count as f32,
        fall_time: (c.fall_time * (1.0 - c.fall_speed_up * state.pull)).max(0.05),
        radius_inner: tight * open * draw,
        radius_outer: wide * open * draw,
        horizon: c.horizon_radius * c.disc_swallow,
        orbit_rate: c.orbit_rate * (1.0 + c.orbit_pull * state.pull),
        inclination: c.inclination,
        flatten: c.flatten,
        eject: c.eject_distance * state.blow * g.explosion_intensity,
        trail_time: c.trail_time,
        wobble: c.stream_wobble * g.randomness * g.noise_strength,
        wobble_turns: c.stream_wobble_turns * g.noise_frequency,
        width: c.stream_width,
        width_tail: c.stream_width_tail,
        width_curve: c.stream_width_curve,
        width_near: c.stream_width_near,
        enter: c.stream_enter,
        exit: c.stream_exit,
        open: state.open,
        fade: state.fade,
        core_sharp: c.stream_core_sharp,
        heat: c.stream_heat,
        glow: c.stream_glow * g.glow,
        global_glow: g.glow,
        opacity: c.stream_opacity * g.opacity,
        soft_fade: c.stream_soft_fade,
        color_tail: c.color_stream_tail,
        color_head: c.color_stream_head,
        color_core: c.color_stream_core,
        color_halo: c.color_stream_halo,
    }
    .set(shape);
    // For sorting against the spell's other draws (the shader places the ribbons itself).
    shape.transform.translation = state.centre;
}

/// The settings and the cast's beats into the horizon. It opens out of nothing and is torn open
/// by the collapse before it goes.
pub fn sync_horizon(shape: &mut FxShape, c: &Singularity, g: &SpellbookSettings, state: &WellState) {
    let radius = c.horizon_radius * (c.horizon_seed + (1.0 - c.horizon_seed) * state.open) * (1.0 + c.horizon_burst * state.blow);
    HorizonU {
        centre: state.centre,
        // The quad covers the ring and the halo's whole tail.
        size: radius * c.horizon_ring + c.horizon_halo * 4.0 + c.horizon_ring_width * 3.0,
        radius,
        edge: c.horizon_edge,
        ring: c.horizon_ring,
        ring_width: c.horizon_ring_width,
        ring_glow: c.horizon_ring_glow * g.glow,
        doppler: c.horizon_doppler,
        halo: c.horizon_halo,
        halo_glow: c.horizon_halo_glow * g.glow,
        rim: c.horizon_rim,
        shimmer: c.horizon_shimmer * g.noise_strength,
        shimmer_rate: c.horizon_shimmer_rate * g.noise_speed,
        opacity: c.horizon_opacity * g.opacity,
        fade: state.fade,
        soft_fade: c.horizon_soft_fade,
        global_glow: g.glow,
        color_void: c.color_void,
        color_rim: c.color_rim,
        color_ring: c.color_ring,
        color_halo: c.color_horizon_halo,
    }
    .set(shape);
    shape.transform.translation = state.centre;
}
