//! Astral stone (the reference's `AstralStoneMaterial`): obelisks of dark stone with a starfield
//! in them, clipped by the gate's plane, with a hot lip where they cross it. A growth field's
//! material.
//!
//! Drawn with the see-through shapes (writing depth) so the engine's depth prepass, which draws
//! the field's mesh as it stands, doesn't hold the place of the clipped-off part.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::runtime::Fx;
use crate::settings::Astralgate;
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::growth_field::growth_disrupt_uniforms;

fx_uniforms! {
    pub struct AstralStoneU {
        gate_point: Vec3,
        gate_normal: Vec3,
        color_deep: Vec3,
        color_face: Vec3,
        color_vein: Vec3,
        color_lip: Vec3,
        color_birth: Vec3,
        face_curve: f32,
        veins: f32,
        vein_scale: f32,
        vein_sharp: f32,
        specks: f32,
        speck_scale: f32,
        grain: f32,
        grain_scale: f32,
        seed_offset: f32,
        fresnel: f32,
        fresnel_power: f32,
        glow: f32,
        birth_glow: f32,
        lip_width: f32,
        lip_glow: f32,
        roughness: f32,
        metalness: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// The material (the reference's `createAstralStoneMaterial`): one face of each wall, flat
/// shaded.
pub fn astral_stone_shape() -> ShapeDesc {
    let mut desc = shape_desc::<AstralStoneU>("Astral stone", Mesh::from(Triangle3d::default()), "materials/astral_stone.wesl", include_str!("astral_stone.wesl"), FxBlend::Blend, true);
    desc.double_sided = false;
    desc.depth_write = true;
    desc
}

/// Everything again from the settings (the reference's `userData.sync`): `point` and `normal`
/// are the gate's plane, in cast space. (The reference's `stoneEnv`, the environment map's
/// strength, has nothing to drive here.)
pub fn sync_astral_stone(fx: &mut Fx, shape: z3d_engine::vfx::ShapeId, c: &Astralgate, point: Vec3, normal: Vec3) {
    let g = fx.g;
    let (disrupt_region, disrupt_power, disrupt_shard) = growth_disrupt_uniforms(fx);
    AstralStoneU {
        gate_point: point,
        gate_normal: normal,
        color_deep: c.color_stone_deep,
        color_face: c.color_stone_face,
        color_vein: c.color_stone_vein,
        color_lip: c.color_lip,
        color_birth: c.color_birth,
        face_curve: c.stone_face_curve,
        veins: c.stone_veins * g.shader_intensity,
        vein_scale: c.stone_vein_scale * g.noise_frequency,
        vein_sharp: c.stone_vein_sharp,
        specks: c.stone_specks * g.shader_intensity,
        speck_scale: c.stone_speck_scale * g.noise_frequency,
        grain: c.stone_grain * g.shader_intensity,
        grain_scale: c.stone_grain_scale * g.noise_frequency,
        seed_offset: c.stone_seed_offset,
        fresnel: c.stone_fresnel * g.fresnel,
        fresnel_power: c.stone_fresnel_power,
        glow: c.stone_glow * g.glow,
        birth_glow: c.birth_glow * g.glow,
        lip_width: c.lip_width,
        lip_glow: c.lip_glow * g.glow,
        roughness: c.stone_roughness,
        metalness: c.stone_metalness,
        disrupt_region,
        disrupt_power,
        disrupt_shard,
    }
    .set(fx.shapes.get_mut(shape));
}
