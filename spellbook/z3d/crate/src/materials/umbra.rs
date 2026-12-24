//! The umbra (the reference's materials/UmbraMaterial.js): the moon's disc over Eclipse's sun,
//! drawn on one floor quad.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::uniforms::shape_desc;
use crate::vfx::quads::acquire_ground_quad;

fx_uniforms! {
    pub struct UmbraU {
        centre: Vec3,
        radius: f32,
        reach: f32,
        seed: f32,
        fade: f32,
        edge: f32,
        shade: f32,
        opacity: f32,
        rim: f32,
        rim_width: f32,
        bead: f32,
        bead_count: f32,
        bead_size: f32,
        bead_width: f32,
        bead_spin: f32,
        color_umbra: Vec3,
        color_limb: Vec3,
        color_bead: Vec3,
        global_glow: f32,
        shader_intensity: f32,
        /// The grade hook (`SceneHooks::grade_uniforms`).
        grade_mix: Vec4,
        grade_vignette: Vec4,
    }
}

/// The disc's shape (the reference's `createUmbraMaterial` on the ground quad).
pub fn umbra_shape() -> ShapeDesc {
    shape_desc::<UmbraU>("Umbra", acquire_ground_quad(), "materials/umbra.wesl", include_str!("umbra.wesl"), FxBlend::Blend, true)
}
