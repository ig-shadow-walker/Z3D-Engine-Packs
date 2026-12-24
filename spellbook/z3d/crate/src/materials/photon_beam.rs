//! Photon beams (the reference's `PhotonBeamMaterial`): a lattice of thin gaussian beams in one
//! draw, each pixel the closed-form line integral of a beam along the view ray.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::uniforms::shape_desc;

/// Beams the mesh holds: 3 × 5 × 5 = 75 is a 5-node lattice.
pub const MAX_PHOTON_BEAMS: usize = 96;

fx_uniforms! {
    pub struct PhotonBeamU {
        anchor: Vec3,
        along: Vec3,
        side: Vec3,
        up: Vec3,
        grid: Vec3,
        span: Vec3,
        lift: f32,
        overhang: f32,
        spin: f32,
        seed: f32,
        radius: f32,
        halo_scale: f32,
        hull_pad: f32,
        assemble: f32,
        stagger: f32,
        flicker: f32,
        flicker_speed: f32,
        fade: f32,
        density: f32,
        core_gain: f32,
        halo_gain: f32,
        end_taper: f32,
        end_tint: f32,
        pulse: f32,
        pulse_at: f32,
        pulse_width: f32,
        intensity: f32,
        color_core: Vec3,
        color_halo: Vec3,
        color_end: Vec3,
        global_glow: f32,
        shader_intensity: f32,
    }
}

/// How many beams a node count gives: three families of plane-grids.
pub fn photon_beam_count(gx: f32, gy: f32, gz: f32) -> usize {
    let x = gx.round().max(1.0) as usize;
    let y = gy.round().max(1.0) as usize;
    let z = gz.round().max(1.0) as usize;
    (y * z + x * z + x * y).min(MAX_PHOTON_BEAMS)
}

/// three.js's `CylinderGeometry(1, 1, 1, sides, 1, false)`: positions and indices, same order and
/// winding.
fn cylinder(sides: usize) -> (Vec<[f32; 3]>, Vec<u32>) {
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    let half = 0.5;
    // The side.
    let mut rows: Vec<Vec<u32>> = Vec::new();
    for y in 0..=1 {
        let mut row = Vec::new();
        for x in 0..=sides {
            let theta = x as f32 / sides as f32 * TAU;
            row.push(positions.len() as u32);
            positions.push([theta.sin(), -(y as f32) + half, theta.cos()]);
        }
        rows.push(row);
    }
    for x in 0..sides {
        let (a, b, c, d) = (rows[0][x], rows[1][x], rows[1][x + 1], rows[0][x + 1]);
        indices.extend_from_slice(&[a, b, d, b, c, d]);
    }
    // The caps.
    for top in [true, false] {
        let sign = if top { 1.0 } else { -1.0 };
        let centre_start = positions.len() as u32;
        for _ in 1..=sides {
            positions.push([0.0, half * sign, 0.0]);
        }
        let centre_end = positions.len() as u32;
        for x in 0..=sides {
            let theta = x as f32 / sides as f32 * TAU;
            positions.push([theta.sin(), half * sign, theta.cos()]);
        }
        for x in 0..sides as u32 {
            let c = centre_start + x;
            let i = centre_end + x;
            if top {
                indices.extend_from_slice(&[i, i + 1, c]);
            } else {
                indices.extend_from_slice(&[i + 1, i, c]);
            }
        }
    }
    (positions, indices)
}

/// `capacity` capped six-sided hulls, one a beam, with the beam's index in `fx0.x`.
pub fn photon_beam_mesh(capacity: usize, sides: usize) -> Mesh {
    let (hull, hull_indices) = cylinder(sides.max(3));
    let count = capacity.max(1);
    let mut positions = Vec::with_capacity(hull.len() * count);
    let mut fx0 = Vec::with_capacity(hull.len() * count);
    let mut indices = Vec::with_capacity(hull_indices.len() * count);
    for beam in 0..count {
        let base = positions.len() as u32;
        positions.extend_from_slice(&hull);
        fx0.extend(std::iter::repeat_n([beam as f32, 0.0, 0.0, 0.0], hull.len()));
        indices.extend(hull_indices.iter().map(|i| base + i));
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], fx0);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The lattice: added light, drawn from its hulls' back faces with no depth test (the integral
/// stops at the scene's depth itself).
pub fn photon_beam_shape() -> ShapeDesc {
    let mut desc = shape_desc::<PhotonBeamU>("Photonlattice:beams", photon_beam_mesh(MAX_PHOTON_BEAMS, 6), "materials/photon_beam.wesl", include_str!("photon_beam.wesl"), FxBlend::Add, true);
    desc.inside = true;
    desc.reads_depth = true;
    desc.depth_bias = 12.0;
    desc
}
