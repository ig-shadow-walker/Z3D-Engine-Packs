//! Sheet ice (the reference's `SheetIceMaterial`): the thin, curling plates of Rimewalker. Clear
//! face-on and deep edge-on, a lip that lights once a plate has rolled, world-space rime grain
//! and glints, and a sublimation front that eats the corridor from the caster's end. The roll
//! itself is in the shader's vertex stage, clocked off the growth field's birth flash.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Rime, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    pub struct SheetIceU {
        curl: f32,
        curl_delay: f32,
        curl_spread: f32,
        curl_hinge: f32,
        // World XZ, the direction the plates peel toward.
        curl_dir: Vec2,
        sublime_origin: Vec3,
        sublime_dir: Vec3,
        // Metres downrange; below the field means intact.
        sublime_front: f32,
        sublime_edge: f32,
        sublime_glow: f32,
        color_sublime: Vec3,
        color_sheet: Vec3,
        color_deep: Vec3,
        color_lip: Vec3,
        color_glow: Vec3,
        depth_tint: f32,
        depth_power: f32,
        translucency: f32,
        fresnel: f32,
        fresnel_power: f32,
        lip_glow: f32,
        lip_width: f32,
        lip_power: f32,
        grain: f32,
        grain_scale: f32,
        glint: f32,
        glint_scale: f32,
        glint_speed: f32,
        glow: f32,
        birth_glow: f32,
        birth_power: f32,
        opacity: f32,
        roughness: f32,
    }
}

/// The plate material (the reference's `createSheetIceMaterial`): see-through, both sides drawn,
/// writing depth so the plates sort against each other.
pub fn sheet_ice_shape() -> ShapeDesc {
    let mut desc = shape_desc::<SheetIceU>("Rime plates", Mesh::from(Triangle3d::default()), "materials/sheet_ice.wesl", include_str!("sheet_ice.wesl"), FxBlend::Blend, true);
    desc.double_sided = true;
    desc.depth_write = true;
    desc
}

/// The cast's frame the material can't read for itself.
pub struct SheetIceCast {
    /// Flat, length 1: the way the plates peel and the axis the front is measured along.
    pub direction: Vec3,
    pub origin: Vec3,
    /// Metres downrange of the caster.
    pub sublime_front: f32,
}

/// The palette and every shading control from the settings (the reference material's `sync`).
pub fn sheet_ice_uniforms(c: &Rime, g: &SpellbookSettings, cast: &SheetIceCast) -> SheetIceU {
    SheetIceU {
        curl: c.curl,
        curl_delay: c.curl_delay.min(0.95),
        curl_spread: c.curl_spread * g.randomness,
        curl_hinge: c.curl_hinge,
        curl_dir: Vec2::new(cast.direction.x, cast.direction.z),
        sublime_origin: cast.origin,
        sublime_dir: cast.direction,
        sublime_front: cast.sublime_front,
        sublime_edge: c.sublime_edge.max(0.02),
        sublime_glow: c.sublime_glow,
        color_sublime: c.color_sublime,
        color_sheet: c.color_sheet,
        color_deep: c.color_deep,
        color_lip: c.color_lip,
        color_glow: c.color_glow,
        depth_tint: c.depth_tint,
        depth_power: c.depth_power,
        translucency: c.translucency,
        fresnel: c.fresnel * g.fresnel,
        fresnel_power: c.fresnel_power,
        lip_glow: c.lip_glow,
        lip_width: c.lip_width.min(0.99),
        lip_power: c.lip_power,
        grain: c.grain * g.shader_intensity,
        grain_scale: c.grain_scale * g.noise_frequency,
        glint: c.glint * g.shader_intensity,
        glint_scale: c.glint_scale,
        glint_speed: c.glint_speed * g.noise_speed,
        glow: c.glow * g.glow,
        birth_glow: c.birth_glow,
        birth_power: c.birth_power.max(0.5),
        opacity: c.opacity * g.opacity,
        roughness: c.roughness,
    }
}
