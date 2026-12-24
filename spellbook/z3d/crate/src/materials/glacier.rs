//! Glacier (the reference's `GlacierMaterial`): blades of ice you look through, lit from inside,
//! that crystallise upward behind a freeze front and shatter plate by plate.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::Solid;
use crate::settings::{Glacier, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    pub struct GlacierU {
        color_glass: Vec3,
        color_edge: Vec3,
        color_prism_a: Vec3,
        color_prism_b: Vec3,
        color_core: Vec3,
        color_tip: Vec3,
        body: f32,
        edge_power: f32,
        edge_gain: f32,
        dispersion: f32,
        pipe: f32,
        tip_bias: f32,
        bands: f32,
        pulse_speed: f32,
        tip_start: f32,
        tip_glow: f32,
        stria: f32,
        stria_scale: f32,
        env_intensity: f32,
        specular: f32,
        birth_glow: f32,
        front_rough: f32,
        front_width: f32,
        front_glow: f32,
        shatter_scale: f32,
        shatter_edge: f32,
        shatter_glow: f32,
        glow: f32,
        opacity: f32,
        global_glow: f32,
    }
}

/// The palette and every shading control from the spell's settings (the reference's `sync`).
pub fn glacier_uniforms(c: &Glacier, g: &SpellbookSettings) -> GlacierU {
    GlacierU {
        color_glass: c.color_glass,
        color_edge: c.color_edge,
        color_prism_a: c.color_prism_a,
        color_prism_b: c.color_prism_b,
        color_core: c.color_core,
        color_tip: c.color_tip,
        body: c.body,
        edge_power: c.edge_power,
        edge_gain: c.edge_gain * g.fresnel,
        dispersion: c.dispersion,
        pipe: c.pipe * g.shader_intensity,
        tip_bias: c.tip_bias,
        bands: c.bands,
        pulse_speed: c.pulse_speed * g.noise_speed,
        tip_start: c.tip_start,
        tip_glow: c.tip_glow,
        stria: c.stria * g.shader_intensity,
        stria_scale: c.stria_scale * g.noise_frequency,
        env_intensity: c.env_intensity,
        specular: c.specular,
        birth_glow: c.birth_glow,
        front_rough: c.front_rough * g.noise_strength,
        front_width: c.front_width,
        front_glow: c.front_glow,
        shatter_scale: c.shatter_scale * g.noise_frequency,
        shatter_edge: c.shatter_edge,
        shatter_glow: c.shatter_glow,
        glow: c.glow * g.glow,
        opacity: c.opacity * g.opacity,
        global_glow: g.glow,
    }
}

/// One standing blade.
#[derive(Clone, Copy, Debug)]
pub struct GlacierBlade {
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
    /// How far the ice has crystallised up it, 0..1.
    pub grow: f32,
    /// How far it has broken up, 0..1.
    pub shatter: f32,
}

/// The blades as one mesh, in the order given (the reference's instanced meshes).
pub fn glacier_mesh(variants: &[Solid], blades: &[GlacierBlade]) -> Mesh {
    let mut positions = Vec::new();
    let mut a = Vec::new();
    let mut q = Vec::new();
    let mut b = Vec::new();
    let mut c = Vec::new();
    let mut indices = Vec::new();
    for blade in blades {
        let solid = &variants[blade.variant % variants.len()];
        let base = positions.len() as u32;
        for p in &solid.positions {
            positions.push(p.to_array());
            a.push([blade.position.x, blade.position.y, blade.position.z, blade.seed]);
            q.push(blade.rotation.to_array());
            b.push([blade.radius, blade.height, blade.birth, blade.grow]);
            c.push([blade.shatter, 0.0, 0.0, 0.0]);
        }
        indices.extend(solid.indices.iter().map(|i| base + i));
    }
    if indices.is_empty() {
        // Nothing standing (a hidden triangle keeps the mesh whole).
        positions = vec![[0.0; 3]; 3];
        a = vec![[0.0, -999.0, 0.0, 0.0]; 3];
        q = vec![[0.0, 0.0, 0.0, 1.0]; 3];
        b = vec![[0.0; 4]; 3];
        c = vec![[0.0; 4]; 3];
        indices = vec![0, 1, 2];
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], a);
    mesh.insert_attribute(ATTRIBUTE_FX[1], q);
    mesh.insert_attribute(ATTRIBUTE_FX[2], b);
    mesh.insert_attribute(ATTRIBUTE_FX[3], c);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The crown's shape (the reference's `createGlacierMaterial`): translucent, both walls drawn,
/// writing depth so the crown doesn't sort through itself.
pub fn glacier_shape() -> ShapeDesc {
    let mut desc = shape_desc::<GlacierU>("Glacier blades", glacier_mesh(&[], &[]), "materials/glacier.wesl", include_str!("glacier.wesl"), FxBlend::Blend, true);
    desc.double_sided = true;
    desc.depth_write = true;
    desc
}
