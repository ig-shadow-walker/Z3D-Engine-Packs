//! Bark on the vine (the reference's `VineBarkMaterial`): a lit solid swept along the vine's
//! curve each frame, painted in stem coordinates (metres from the root, and the angle round the
//! section as a cosine and a sine), with sap pulsing in the grooves and a wet highlight on top.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{SpellbookSettings, Vinelash};
use crate::uniforms::shape_desc;

fx_uniforms! {
    /// The bark's numbers (the reference's `createVineBarkMaterial`).
    pub struct VineBarkU {
        color_bark: Vec3,
        color_deep: Vec3,
        color_sap: Vec3,
        color_sheen: Vec3,
        color_wither: Vec3,
        ridge_scale: f32,
        ridge_bands: f32,
        grain: f32,
        grain_scale: f32,
        grain_bands: f32,
        depth: f32,
        rough: f32,
        rough_wet: f32,
        sap_glow: f32,
        sap_pulse: f32,
        sap_pulse_scale: f32,
        sap_pulse_speed: f32,
        sheen: f32,
        sheen_power: f32,
        glisten: f32,
        glisten_scale: f32,
        glisten_speed: f32,
        wither: f32,
        opacity: f32,
    }
}

/// The bark's mesh: `positions` in cast space, `a` = (outward normal, metres from the root),
/// `b` = (cos, sin of the angle round the section, 0, 0).
pub fn bark_mesh(positions: Vec<[f32; 3]>, a: Vec<[f32; 4]>, b: Vec<[f32; 4]>, indices: Vec<u32>) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], a);
    mesh.insert_attribute(ATTRIBUTE_FX[1], b);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The bark's shape: solid and lit, front faces only, writing depth (it hides the sap tube
/// inside it), casting and receiving shadows. Blended so it can fade.
pub fn vine_bark_shape(mesh: Mesh) -> ShapeDesc {
    let mut desc = shape_desc::<VineBarkU>("vinelash.bark", mesh, "materials/vine_bark.wesl", include_str!("vine_bark.wesl"), FxBlend::Blend, true);
    desc.double_sided = false;
    desc.depth_write = true;
    desc.shadows = true;
    desc
}

/// The palette and every shading control from the live settings. `wither`: 0..1 how dead the
/// bark is; `opacity`: the material's.
pub fn vine_bark_uniforms(c: &Vinelash, g: &SpellbookSettings, wither: f32, opacity: f32) -> VineBarkU {
    VineBarkU {
        color_bark: c.color_bark,
        color_deep: c.color_bark_deep,
        color_sap: c.color_sap,
        color_sheen: c.color_sheen,
        color_wither: c.color_wither,
        ridge_scale: c.bark_ridge_scale * g.noise_frequency,
        ridge_bands: c.bark_ridge_bands * g.noise_frequency,
        grain: c.bark_grain * g.shader_intensity,
        grain_scale: c.bark_grain_scale * g.noise_frequency,
        grain_bands: c.bark_grain_bands * g.noise_frequency,
        depth: c.bark_depth * c.bark_ridge,
        rough: c.bark_roughness,
        rough_wet: c.bark_roughness_wet,
        sap_glow: c.sap_glow * g.glow,
        sap_pulse: c.sap_pulse,
        sap_pulse_scale: c.sap_pulse_scale,
        sap_pulse_speed: c.sap_pulse_speed * g.noise_speed,
        sheen: c.sheen * g.shader_intensity,
        sheen_power: c.sheen_power,
        glisten: c.glisten,
        glisten_scale: c.glisten_scale * g.noise_frequency,
        glisten_speed: c.glisten_speed * g.noise_speed,
        wither,
        opacity,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uniforms::Uniforms;

    #[test]
    fn vine_bark_numbers_match_the_shader() {
        let layout = VineBarkU::layout();
        let source = include_str!("vine_bark.wesl");
        for name in &layout.names {
            assert!(source.contains(&format!("u_{name}(")), "the shader never reads u_{name}()");
        }
    }
}
