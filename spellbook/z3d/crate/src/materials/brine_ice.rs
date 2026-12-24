//! Brine ice (the reference's `BrineIceMaterial`): Brinelock's frozen splash fingers. Milky at
//! the foot and glass at the tip, bright down the axis, cracked by world-space expansion seams,
//! glinting, and a flash of light as each finger locks. A growth field's material, lit.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Brinelock, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    /// The finger's numbers (the reference's `createBrineIceMaterial`).
    pub struct BrineIceU {
        color_ice: Vec3,
        color_aerated: Vec3,
        color_seam: Vec3,
        color_flash: Vec3,
        aerate: f32,
        aerate_power: f32,
        depth_tint: f32,
        pipe: f32,
        pipe_power: f32,
        translucency: f32,
        seam_scale: f32,
        seam_stretch: f32,
        seam_width: f32,
        seam_glow: f32,
        fresnel: f32,
        fresnel_power: f32,
        glint: f32,
        glint_scale: f32,
        glint_speed: f32,
        glow: f32,
        flash_glow: f32,
        flash_power: f32,
        opacity: f32,
        roughness: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// The ice: see-through, both sides drawn (the far wall of a finger shows through the near one),
/// writing depth.
pub fn brine_ice_shape() -> ShapeDesc {
    let mut desc = shape_desc::<BrineIceU>("Brinelock ice", Mesh::from(Triangle3d::default()), "materials/brine_ice.wesl", include_str!("brine_ice.wesl"), FxBlend::Blend, true);
    desc.double_sided = true;
    desc.depth_write = true;
    desc
}

/// The palette and every shading control from the live settings (the reference material's
/// `sync`). `ice_env_intensity` has no counterpart here: the lit surface has no environment map
/// strength. `disrupt`: `growth_disrupt_uniforms(fx)`.
pub fn brine_ice_uniforms(c: &Brinelock, g: &SpellbookSettings, disrupt: (Vec4, Vec4, Vec4)) -> BrineIceU {
    BrineIceU {
        color_ice: c.color_ice,
        color_aerated: c.color_aerated,
        color_seam: c.color_seam,
        color_flash: c.color_ice_flash,
        aerate: c.aerate,
        aerate_power: c.aerate_power.max(0.05),
        depth_tint: c.ice_depth_tint,
        pipe: c.ice_pipe,
        pipe_power: c.ice_pipe_power.max(0.2),
        translucency: c.ice_translucency,
        seam_scale: c.seam_scale * g.noise_frequency,
        seam_stretch: c.seam_stretch,
        seam_width: c.seam_width,
        seam_glow: c.seam_glow * g.shader_intensity,
        fresnel: c.ice_fresnel * g.fresnel,
        fresnel_power: c.ice_fresnel_power,
        glint: c.ice_glint * g.shader_intensity,
        glint_scale: c.ice_glint_scale,
        glint_speed: c.ice_glint_speed * g.noise_speed,
        glow: c.ice_glow * g.glow,
        flash_glow: c.lock_glow,
        flash_power: c.lock_glow_power.max(0.5),
        opacity: c.ice_opacity * g.opacity,
        roughness: c.ice_roughness,
        disrupt_region: disrupt.0,
        disrupt_power: disrupt.1,
        disrupt_shard: disrupt.2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uniforms::Uniforms;

    #[test]
    fn brine_ice_numbers_match_the_shader() {
        let layout = BrineIceU::layout();
        let source = include_str!("brine_ice.wesl");
        for name in &layout.names {
            assert!(source.contains(&format!("u_{name}(")), "the shader never reads u_{name}()");
        }
    }
}
