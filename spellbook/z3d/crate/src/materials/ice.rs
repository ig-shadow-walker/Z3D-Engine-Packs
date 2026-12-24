//! Ice (the reference's `IceMaterial`): crystals lit by the scene, tinted by their thickness,
//! cracked, veined, rimed at the base and glinting, with a flash as each one erupts.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::Solid;
use crate::settings::{Ice, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    pub struct IceU {
        color_deep: Vec3,
        color_ice: Vec3,
        color_rim: Vec3,
        color_core: Vec3,
        density: f32,
        fresnel: f32,
        fresnel_power: f32,
        translucency: f32,
        facet_sharp: f32,
        fracture: f32,
        fracture_scale: f32,
        veins: f32,
        vein_scale: f32,
        sparkle: f32,
        sparkle_scale: f32,
        sparkle_speed: f32,
        frost_line: f32,
        glow: f32,
        edge_glow: f32,
        birth_glow: f32,
        opacity: f32,
        // The scene hooks' disruption field (`fx.hooks.disrupt_uniforms()`).
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// The palette and every shading control from the spell's settings (the reference's `sync`),
/// and the disruption field as the scene hooks publish it.
pub fn ice_uniforms(c: &Ice, g: &SpellbookSettings, disrupt: (Vec4, Vec4, Vec4)) -> IceU {
    IceU {
        color_deep: c.color_deep,
        color_ice: c.color_ice,
        color_rim: c.color_rim,
        color_core: c.color_core,
        density: c.depth_tint,
        fresnel: c.fresnel * g.fresnel,
        fresnel_power: c.fresnel_power,
        translucency: c.translucency,
        facet_sharp: c.facet_sharp,
        fracture: c.fracture * g.shader_intensity,
        fracture_scale: c.fracture_scale * g.noise_frequency,
        veins: c.veins * g.shader_intensity,
        vein_scale: c.vein_scale * g.noise_frequency,
        sparkle: c.glint * g.shader_intensity,
        sparkle_scale: c.glint_scale,
        sparkle_speed: c.glint_speed * g.noise_speed,
        frost_line: c.frost_line,
        glow: c.glow * g.glow,
        edge_glow: c.edge_glow,
        birth_glow: c.birth_glow,
        opacity: c.opacity * g.opacity,
        disrupt_region: disrupt.0,
        disrupt_power: disrupt.1,
        disrupt_shard: disrupt.2,
    }
}

/// One standing crystal.
#[derive(Clone, Copy, Debug)]
pub struct IceCrystal {
    /// Which of the shapes it is.
    pub variant: usize,
    /// Where its base stands, in cast space.
    pub position: Vec3,
    /// Its lean and turn.
    pub rotation: Quat,
    /// Its footprint's and its height's scale in metres.
    pub radius: f32,
    pub height: f32,
    pub seed: f32,
    /// 1 as it erupts, falling to 0.
    pub birth: f32,
}

/// The crystals as one mesh, in the order given (the reference's instanced meshes).
pub fn ice_mesh(variants: &[Solid], crystals: &[IceCrystal]) -> Mesh {
    let mut positions = Vec::new();
    let mut a = Vec::new();
    let mut q = Vec::new();
    let mut b = Vec::new();
    let mut indices = Vec::new();
    for crystal in crystals {
        let solid = &variants[crystal.variant % variants.len()];
        let base = positions.len() as u32;
        for p in &solid.positions {
            positions.push(p.to_array());
            a.push([crystal.position.x, crystal.position.y, crystal.position.z, crystal.seed]);
            q.push(crystal.rotation.to_array());
            b.push([crystal.radius, crystal.height, crystal.birth, 0.0]);
        }
        indices.extend(solid.indices.iter().map(|i| base + i));
    }
    if indices.is_empty() {
        // Nothing standing (a hidden triangle keeps the mesh whole).
        positions = vec![[0.0; 3]; 3];
        a = vec![[0.0, -999.0, 0.0, 0.0]; 3];
        q = vec![[0.0, 0.0, 0.0, 1.0]; 3];
        b = vec![[0.0; 4]; 3];
        indices = vec![0, 1, 2];
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], a);
    mesh.insert_attribute(ATTRIBUTE_FX[1], q);
    mesh.insert_attribute(ATTRIBUTE_FX[2], b);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The field's shape (the reference's `createIceMaterial`): translucent, the walls facing the
/// camera only, and writing depth so the field doesn't sort through itself. Drawn before the
/// decals (the reference's render order 2, under their 6 and 8): rime behind a crystal is
/// hidden by it, not seen through it.
pub fn ice_shape() -> ShapeDesc {
    let mut desc = shape_desc::<IceU>("Ice crystals", ice_mesh(&[], &[]), "materials/ice.wesl", include_str!("ice.wesl"), FxBlend::Blend, true);
    desc.double_sided = false;
    desc.depth_write = true;
    desc.depth_bias = -4.0;
    desc
}
