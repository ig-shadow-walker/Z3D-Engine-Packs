//! The daystar (the reference's materials/DaystarMaterial.js): the sun Dawnbreak sweeps across
//! the sky, drawn on one camera-facing quad.

use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::uniforms::shape_desc;
use crate::vfx::quads::upright_quad;
use z3d_engine::prelude::*;

fx_uniforms! {
    pub struct DaystarU {
        centre: Vec3,
        size: f32,
        span: f32,
        seed: f32,
        fade: f32,
        warm: f32,
        soft: f32,
        limb: f32,
        halo: f32,
        halo_falloff: f32,
        flare: f32,
        flare_length: f32,
        flare_width: f32,
        granule: f32,
        granule_scale: f32,
        granule_speed: f32,
        glow: f32,
        shader_intensity: f32,
        opacity: f32,
        color_core: Vec3,
        color_low: Vec3,
        color_halo: Vec3,
    }
}

/// The disc's shape (the reference's `createDaystarMaterial` on its upright quad).
pub fn daystar_shape() -> ShapeDesc {
    shape_desc::<DaystarU>("Daystar", upright_quad(), "materials/daystar.wesl", include_str!("daystar.wesl"), FxBlend::Add, true)
}
