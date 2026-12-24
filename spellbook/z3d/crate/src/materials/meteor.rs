//! Burning rock (the reference's `MeteorMaterial`): the meteor and its debris, lit, with lava
//! seams welded to each rock's own space.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Meteor, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    pub struct MeteorU {
        color_rock: Vec3,
        color_char: Vec3,
        color_crack: Vec3,
        color_hot: Vec3,
        /// Unit heading of the meteor: drives the leading-face heat.
        heading: Vec3,
        crack_scale: f32,
        crack_width: f32,
        crack_branches: f32,
        crack_glow: f32,
        flow: f32,
        flow_speed: f32,
        rock_scale: f32,
        facet_tint: f32,
        cavity: f32,
        soot: f32,
        rim_heat: f32,
        lead: f32,
        lead_sharp: f32,
        /// 0..1, how far into its run-up the meteor is.
        charge: f32,
        glow: f32,
    }
}

impl MeteorU {
    /// The palette and every shading control from the settings (the reference's `sync`).
    pub fn from_settings(c: &Meteor, g: &SpellbookSettings, charge: f32, heading: Vec3) -> Self {
        MeteorU {
            color_rock: c.color_rock,
            color_char: c.color_char,
            color_crack: c.color_crack,
            color_hot: c.color_hot,
            heading,
            crack_scale: c.crack_scale * g.noise_frequency,
            crack_width: c.crack_width,
            crack_branches: c.crack_branches,
            crack_glow: c.crack_glow * g.shader_intensity,
            flow: c.crack_flow,
            flow_speed: c.crack_flow_speed * g.noise_speed,
            rock_scale: c.rock_scale * g.noise_frequency,
            facet_tint: c.facet_tint * g.randomness,
            cavity: c.cavity,
            soot: c.soot,
            rim_heat: c.rim_heat * g.fresnel,
            lead: c.lead_glow,
            lead_sharp: c.lead_sharp,
            charge,
            glow: c.glow * g.glow,
        }
    }
}

/// One placed rock: where it is, how it's turned, its radius, its seed and its heat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RockPlace {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: f32,
    pub seed: f32,
    pub heat: f32,
}

/// The rocks as one mesh: `template` is the unit rock's triangles (separate, flat), copied to
/// each place. `fx0` = (the vertex on the unit rock, the seed), `fx1` = (heat, 0, 0, 0).
pub fn rock_mesh(template: &[Vec3], places: &[RockPlace]) -> Mesh {
    let count = if places.is_empty() || template.is_empty() { 3 } else { places.len() * template.len() };
    let mut positions = Vec::with_capacity(count);
    let mut local = Vec::with_capacity(count);
    let mut heat = Vec::with_capacity(count);
    if places.is_empty() || template.is_empty() {
        positions.resize(3, [0.0f32; 3]);
        local.resize(3, [0.0f32; 4]);
        heat.resize(3, [0.0f32; 4]);
    }
    for place in places {
        for p in template {
            positions.push((place.position + place.rotation * (*p * place.scale)).to_array());
            local.push([p.x, p.y, p.z, place.seed]);
            heat.push([place.heat, 0.0, 0.0, 0.0]);
        }
    }
    // Each face's own normal, for the prepass (the shader works its own out).
    let mut normals = Vec::with_capacity(positions.len());
    for tri in positions.chunks_exact(3) {
        let (a, b, c) = (Vec3::from(tri[0]), Vec3::from(tri[1]), Vec3::from(tri[2]));
        let n = (b - a).cross(c - a).normalize_or_zero();
        normals.extend_from_slice(&[n.to_array(); 3]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(ATTRIBUTE_FX[0], local);
    mesh.insert_attribute(ATTRIBUTE_FX[1], heat);
    mesh
}

/// The rocks' shape: solid, lit, front faces only, casting and receiving shadows.
pub fn rock_shape() -> ShapeDesc {
    let mut desc = shape_desc::<MeteorU>("meteor.rock", rock_mesh(&[], &[]), "materials/meteor.wesl", include_str!("meteor.wesl"), FxBlend::Opaque, true);
    desc.double_sided = false;
    desc.shadows = true;
    desc.depth_bias = 2.0;
    desc
}
