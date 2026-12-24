//! Feathers (the reference's `FeatherMaterial`): a flock flown in the vertex shader.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::uniforms::shape_desc;

fx_uniforms! {
    pub struct FeatherU {
        age: f32,
        fade: f32,
        origin: Vec3,
        radius: f32,
        ceiling: f32,
        ceiling_vary: f32,
        stagger: f32,
        floor: f32,
        wind: Vec2,
        size: f32,
        size_vary: f32,
        vane_width: f32,
        width_bias: f32,
        taper: f32,
        lead_frac: f32,
        quill: f32,
        cup: f32,
        arch: f32,
        barb: f32,
        barb_freq: f32,
        pivot: f32,
        sink: f32,
        lift: f32,
        swing: f32,
        flutter_rate: f32,
        flutter_vary: f32,
        pitch: f32,
        spin: f32,
        tumble_share: f32,
        tumble_rate: f32,
        tumble_drift: f32,
        tumble_sink: f32,
        tumble_bob: f32,
        catch_gain: f32,
        catch_width: f32,
        catch_window: f32,
        birth_fade: f32,
        settle_time: f32,
        color_quill: Vec3,
        color_vane: Vec3,
        color_tip: Vec3,
        color_glow: Vec3,
        rachis: f32,
        barb_lines: f32,
        barb_count: f32,
        grain: f32,
        grain_scale: f32,
        fresnel: f32,
        fresnel_power: f32,
        translucency: f32,
        translucency_power: f32,
        glow: f32,
        opacity: f32,
    }
}

/// One sheet for each feather's dice (the reference's `createFeatherGeometry`: a plane 5 across
/// and 14 along, instanced).
pub fn feather_mesh(seeds: &[[f32; 4]]) -> Mesh {
    let (across, along) = (5usize, 14usize);
    let per = (across + 1) * (along + 1);
    let mut positions = Vec::with_capacity(seeds.len() * per);
    let mut uvs = Vec::with_capacity(seeds.len() * per);
    let mut dice = Vec::with_capacity(seeds.len() * per);
    let mut indices = Vec::with_capacity(seeds.len() * across * along * 6);
    for (f, seed) in seeds.iter().enumerate() {
        let base = (f * per) as u32;
        // three.js's PlaneGeometry: rows from the top (uv.y 1) down.
        for iy in 0..=along {
            for ix in 0..=across {
                let (u, v) = (ix as f32 / across as f32, 1.0 - iy as f32 / along as f32);
                positions.push([u - 0.5, v - 0.5, 0.0]);
                uvs.push([u, v]);
                dice.push(*seed);
            }
        }
        for iy in 0..along {
            for ix in 0..across {
                let a = base + (ix + (across + 1) * iy) as u32;
                let b = base + (ix + (across + 1) * (iy + 1)) as u32;
                let c = base + (ix + 1 + (across + 1) * (iy + 1)) as u32;
                let d = base + (ix + 1 + (across + 1) * iy) as u32;
                indices.extend_from_slice(&[a, b, d, b, c, d]);
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(ATTRIBUTE_FX[0], dice);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The flock's shape (the reference's `createFeatherMaterial`).
pub fn feather_shape() -> ShapeDesc {
    shape_desc::<FeatherU>("Feathers", feather_mesh(&[[0.0; 4]]), "materials/feather.wesl", include_str!("feather.wesl"), FxBlend::Blend, true)
}
