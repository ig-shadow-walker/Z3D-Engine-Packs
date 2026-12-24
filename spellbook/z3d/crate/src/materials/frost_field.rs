//! Frost field (the reference's `FrostFieldMaterial`): the sheet of ice a crown stands on, and the
//! curtain of cold air standing on its boundary.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Glacier, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    pub struct FrostFieldU {
        /// The middle of the footprint, at the sheet's height.
        centre: Vec3,
        /// Metres the quad covers, edge to edge.
        quad_size: f32,
        /// The footprint's radius, in metres.
        radius: f32,
        /// The thickness of the band that is the edge.
        boundary: f32,
        boundary_glow: f32,
        fill: f32,
        falloff: f32,
        plates: f32,
        plate_scale: f32,
        seam: f32,
        fingers: f32,
        finger_scale: f32,
        warp: f32,
        crawl: f32,
        rings: f32,
        ring_speed: f32,
        sweep: f32,
        sweep_speed: f32,
        core: f32,
        core_size: f32,
        pulse: f32,
        pulse_speed: f32,
        /// 0..1: how far the sheet has spread.
        freeze: f32,
        seed: f32,
        fade: f32,
        opacity: f32,
        color_field: Vec3,
        color_edge: Vec3,
        global_glow: f32,
    }
}

fx_uniforms! {
    pub struct FrostVeilU {
        /// The middle of the ring, on the floor.
        centre: Vec3,
        /// The curtain's radius and height, in metres.
        radius: f32,
        height: f32,
        /// Radians it's turned about the ring's middle.
        turn: f32,
        flare: f32,
        billow: f32,
        scale: f32,
        stretch: f32,
        flow: f32,
        erode: f32,
        falloff: f32,
        soft_fade: f32,
        seed: f32,
        fade: f32,
        opacity: f32,
        color_veil: Vec3,
        color_crest: Vec3,
        global_glow: f32,
    }
}

/// The sheet this frame (the reference's field `state`, and where its mesh was put).
#[derive(Clone, Copy, Debug)]
pub struct FrostFieldState {
    pub centre: Vec3,
    pub radius: f32,
    pub quad_size: f32,
    pub freeze: f32,
    pub fade: f32,
    pub seed: f32,
}

/// The curtain this frame (the reference's veil `state`, and where its mesh was put).
#[derive(Clone, Copy, Debug)]
pub struct FrostVeilState {
    pub centre: Vec3,
    pub radius: f32,
    pub height: f32,
    pub turn: f32,
    pub fade: f32,
    pub seed: f32,
}

/// The sheet's numbers from the spell's settings (the reference's field `sync`).
pub fn frost_field_uniforms(c: &Glacier, g: &SpellbookSettings, state: &FrostFieldState) -> FrostFieldU {
    FrostFieldU {
        centre: state.centre,
        quad_size: state.quad_size,
        radius: state.radius,
        freeze: state.freeze,
        fade: state.fade,
        seed: state.seed,
        boundary: c.field_boundary,
        boundary_glow: c.field_boundary_glow,
        fill: c.field_fill,
        falloff: c.field_falloff,
        plates: c.field_plates,
        plate_scale: c.field_plate_scale * g.noise_frequency,
        seam: c.field_seam * g.shader_intensity,
        fingers: c.field_fingers * g.shader_intensity,
        finger_scale: c.field_finger_scale * g.noise_frequency,
        warp: c.field_warp * g.noise_strength,
        crawl: c.field_crawl * g.noise_speed,
        rings: c.field_rings,
        ring_speed: c.field_ring_speed,
        sweep: c.field_sweep,
        sweep_speed: c.field_sweep_speed,
        core: c.field_core,
        core_size: c.field_core_size,
        pulse: c.field_pulse,
        pulse_speed: c.field_pulse_speed,
        opacity: c.field_opacity * g.opacity,
        color_field: c.color_field,
        color_edge: c.color_field_edge,
        global_glow: g.glow,
    }
}

/// The curtain's numbers from the spell's settings (the reference's veil `sync`).
pub fn frost_veil_uniforms(c: &Glacier, g: &SpellbookSettings, state: &FrostVeilState) -> FrostVeilU {
    FrostVeilU {
        centre: state.centre,
        radius: state.radius,
        height: state.height,
        turn: state.turn,
        fade: state.fade,
        seed: state.seed,
        flare: c.veil_flare,
        billow: c.veil_billow * g.noise_strength,
        scale: c.veil_scale * g.noise_frequency,
        stretch: c.veil_stretch,
        flow: c.veil_flow * g.noise_speed,
        erode: c.veil_erode,
        falloff: c.veil_falloff,
        soft_fade: c.veil_soft_fade,
        opacity: c.veil * g.opacity,
        color_veil: c.color_veil,
        color_crest: c.color_veil_crest,
        global_glow: g.glow,
    }
}

/// A flat unit square about the origin (three.js's `PlaneGeometry(1, 1)` laid on the floor).
fn field_mesh() -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [-0.5, 0.0, 0.5], [0.5, 0.0, 0.5]]);
    // (Unused: a mesh drawn by a vertex shader of its own carries the first effect attribute.)
    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 4]);
    mesh.insert_indices(Indices::U32(vec![0, 2, 1, 2, 3, 1]));
    mesh
}

/// An open unit cylinder (three.js's `CylinderGeometry(1, 1, 1, 72, 12, true)`): radius 1, y from
/// -0.5 to 0.5; uv.x once around, uv.y 0 at the bottom and 1 at the top.
fn veil_mesh() -> Mesh {
    let (around, up) = (72usize, 12usize);
    let mut positions = Vec::with_capacity((around + 1) * (up + 1));
    let mut uvs = Vec::with_capacity((around + 1) * (up + 1));
    let mut indices = Vec::with_capacity(around * up * 6);
    for y in 0..=up {
        let v = y as f32 / up as f32;
        for x in 0..=around {
            let u = x as f32 / around as f32;
            let theta = u * TAU;
            positions.push([theta.sin(), 0.5 - v, theta.cos()]);
            uvs.push([u, 1.0 - v]);
        }
    }
    for x in 0..around {
        for y in 0..up {
            let a = (x + (around + 1) * y) as u32;
            let b = (x + (around + 1) * (y + 1)) as u32;
            let c = (x + 1 + (around + 1) * (y + 1)) as u32;
            let d = (x + 1 + (around + 1) * y) as u32;
            indices.extend_from_slice(&[a, b, d, b, c, d]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    let count = positions.len();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; count]);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The sheet's shape (the reference's `createFrostFieldMaterial`): added light on the floor.
pub fn frost_field_shape() -> ShapeDesc {
    shape_desc::<FrostFieldU>("Frost field", field_mesh(), "materials/frost_field.wesl", include_str!("frost_field.wesl"), FxBlend::Add, true)
}

/// The curtain's shape (the reference's `createFrostVeilMaterial`): added light, faded where it
/// meets the scene.
pub fn frost_veil_shape() -> ShapeDesc {
    let mut desc = shape_desc::<FrostVeilU>("Frost veil", veil_mesh(), "materials/frost_veil.wesl", include_str!("frost_veil.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    desc
}
