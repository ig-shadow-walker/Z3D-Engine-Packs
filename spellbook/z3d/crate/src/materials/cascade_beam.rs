//! The cascade's beam (the reference's `CascadeBeamMaterial`): every leg between the panes in one
//! draw. The mesh is a tube in parameter space, one copy a leg with the leg's index in `fx0.x`;
//! the shader places each between its two points.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Refractcascade, SpellbookSettings};
use crate::uniforms::shape_desc;

/// Legs the shader can carry: four panes plus the run to the floor.
pub const MAX_BEAM_SEGMENTS: usize = 5;

fx_uniforms! {
    pub struct CascadeBeamU {
        from: [Vec4; 5],
        to: [Vec4; 5],
        span: [Vec4; 5],
        count: f32,
        progress: f32,
        tip_soft: f32,
        radius_near: f32,
        radius_far: f32,
        radius_curve: f32,
        throb: f32,
        throb_bands: f32,
        throb_speed: f32,
        loss: f32,
        seed: f32,
        color_core: Vec3,
        color_inner: Vec3,
        color_outer: Vec3,
        color_halo: Vec3,
        core_sharp: f32,
        core_tight: f32,
        rim_power: f32,
        rim: f32,
        bands: f32,
        band_depth: f32,
        band_speed: f32,
        band_stagger: f32,
        grain: f32,
        grain_scale: f32,
        grain_speed: f32,
        tip_glow: f32,
        tip_length: f32,
        glow: f32,
        opacity: f32,
        soft: f32,
        fade: f32,
        global_glow: f32,
    }
}

/// What a frame of the cascade hands the beam: how far down the path the light is, the fade and
/// the cast's seed.
#[derive(Clone, Copy, Debug, Default)]
pub struct BeamState {
    pub progress: f32,
    pub fade: f32,
    pub seed: f32,
}

/// The column every leg is drawn on: `nodes` rings of `sides` facets, each vertex (t, a, 0) with
/// t 0..1 along the leg and a once around (the seam column doubled so a reaches 1), one copy a
/// leg.
pub fn cascade_beam_mesh(nodes: usize, sides: usize, segments: usize) -> Mesh {
    let steps = nodes.max(2);
    let facets = sides.max(3);
    let columns = facets + 1;
    let count = segments.max(1);

    let mut grid = Vec::with_capacity(steps * columns);
    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        for j in 0..columns {
            grid.push([t, j as f32 / facets as f32, 0.0]);
        }
    }
    let mut grid_indices = Vec::with_capacity((steps - 1) * facets * 6);
    for i in 0..steps - 1 {
        for j in 0..facets {
            let a = (i * columns + j) as u32;
            let b = a + columns as u32;
            grid_indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }

    let mut positions = Vec::with_capacity(grid.len() * count);
    let mut fx0 = Vec::with_capacity(grid.len() * count);
    let mut indices = Vec::with_capacity(grid_indices.len() * count);
    for seg in 0..count {
        let base = positions.len() as u32;
        positions.extend_from_slice(&grid);
        fx0.extend(std::iter::repeat_n([seg as f32, 0.0, 0.0, 0.0], grid.len()));
        indices.extend(grid_indices.iter().map(|i| base + i));
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], fx0);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The beam's shape: added light, both walls, soft where it meets the scene.
pub fn cascade_beam_shape(nodes: usize, sides: usize, render_order: f32) -> ShapeDesc {
    let mut desc = shape_desc::<CascadeBeamU>("RefractCascade:beam", cascade_beam_mesh(nodes, sides, MAX_BEAM_SEGMENTS), "materials/cascade_beam.wesl", include_str!("cascade_beam.wesl"), FxBlend::Add, true);
    desc.double_sided = true;
    desc.reads_depth = true;
    desc.depth_bias = render_order;
    desc
}

/// The live settings and this frame's polyline (`legs + 1` points, the hand first, in cast
/// space). Each leg's share of the path is worked out from where the points are now, so the
/// front crosses every leg at one speed.
pub fn cascade_beam_uniforms(c: &Refractcascade, g: &SpellbookSettings, nodes: &[Vec3], legs: usize, state: &BeamState) -> CascadeBeamU {
    let count = legs.clamp(1, MAX_BEAM_SEGMENTS);

    let mut total = 0.0;
    for i in 0..count {
        total += nodes[i].distance(nodes[i + 1]);
    }
    let total = total.max(1e-4);

    let mut from = [Vec4::ZERO; 5];
    let mut to = [Vec4::ZERO; 5];
    let mut span = [Vec4::ZERO; 5];
    let mut cursor = 0.0;
    for i in 0..MAX_BEAM_SEGMENTS {
        let live = i < count;
        let a = nodes[if live { i } else { count }];
        let b = nodes[if live { i + 1 } else { count }];
        from[i] = a.extend(0.0);
        to[i] = b.extend(0.0);
        let length = if live { a.distance(b) } else { 0.0 };
        span[i] = Vec4::new(cursor / total, (cursor + length) / total, 0.0, 0.0);
        cursor += length;
    }

    CascadeBeamU {
        from,
        to,
        span,
        count: count as f32,
        progress: state.progress,
        tip_soft: c.beam_tip_soft.max(1e-4),
        radius_near: c.beam_radius_near,
        radius_far: c.beam_radius_far,
        radius_curve: c.beam_radius_curve,
        throb: c.beam_throb,
        throb_bands: c.beam_throb_bands,
        throb_speed: c.beam_throb_speed * g.animation_speed,
        loss: c.bounce_loss,
        seed: state.seed,
        color_core: c.color_beam_core,
        color_inner: c.color_beam_inner,
        color_outer: c.color_beam_outer,
        color_halo: c.color_beam_halo,
        core_sharp: c.beam_core_sharp,
        core_tight: c.beam_core_tight,
        rim_power: c.beam_rim_power,
        rim: c.beam_rim * g.fresnel,
        bands: c.beam_bands,
        band_depth: c.beam_band_depth,
        band_speed: c.beam_band_speed * g.animation_speed,
        band_stagger: c.beam_band_stagger,
        grain: c.beam_grain * g.noise_strength,
        grain_scale: c.beam_grain_scale * g.noise_frequency,
        grain_speed: c.beam_grain_speed * g.noise_speed,
        tip_glow: c.beam_tip_glow,
        tip_length: c.beam_tip_length,
        glow: c.beam_glow * g.glow,
        opacity: c.beam_opacity * g.opacity,
        soft: c.beam_soft_fade,
        fade: state.fade,
        // The reference's shared glow, applied on top of `glow` as it does.
        global_glow: g.glow,
    }
}
