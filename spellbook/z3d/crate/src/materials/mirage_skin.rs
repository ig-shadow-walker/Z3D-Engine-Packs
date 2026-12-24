//! The mirage's skin (the reference's `MirageSkinMaterial`): a body drawn only by how it bends
//! the scene behind it.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Mirage, SpellbookSettings};
use crate::uniforms::shape_desc;

/// The share of the frame's width the reference's refraction pass moves the scene by, for a
/// strength of 1.
const PASS_SCALE: f32 = 0.045;

fx_uniforms! {
    pub struct MirageSkinU {
        /// Frame widths (times `distortion`) the body bends by.
        strength: f32,
        /// The outline's exponent: 0 flattens the body to a plain pane.
        power: f32,
        /// The break-up of the surface's normal, its cycles a metre and metres a second it crawls.
        ripple: f32,
        ripple_scale: f32,
        ripple_speed: f32,
        /// Coverage.
        opacity: f32,
        /// How hard the real world hides it, and the metres that feathers over.
        depth_reject: f32,
        depth_fade: f32,
        /// 0: a flat share of the screen, 1: shrinks with range; and the metres at which it's 1.
        perspective: f32,
        perspective_ref: f32,
        /// The spell's own envelope.
        fade: f32,
        shader_intensity: f32,
        /// The refraction pass's scale and the spellbook's distortion multiplier.
        distortion: f32,
    }
}

/// The skin on a figure's mesh (the reference's `createMirageSkinMaterial`). Both faces are
/// drawn: a limb is a closed hull, and the far wall is half the bend.
pub fn mirage_skin_shape(mesh: Mesh) -> ShapeDesc {
    let mut desc = shape_desc::<MirageSkinU>("Mirage", mesh, "materials/mirage_skin.wesl", include_str!("mirage_skin.wesl"), FxBlend::Refract, false);
    desc.reads_depth = true;
    desc
}

/// Every refraction control from the spell's settings (the reference material's `sync`).
pub fn mirage_skin_uniforms(s: &Mirage, g: &SpellbookSettings, fade: f32) -> MirageSkinU {
    MirageSkinU {
        strength: s.body_strength,
        power: s.refract_power,
        ripple: s.refract_ripple,
        ripple_scale: s.refract_ripple_scale,
        ripple_speed: s.refract_ripple_speed,
        opacity: s.refract_opacity,
        depth_reject: s.refract_depth_reject,
        depth_fade: s.refract_depth_fade,
        perspective: s.refract_perspective,
        perspective_ref: s.refract_perspective_ref,
        fade,
        shader_intensity: g.shader_intensity,
        distortion: PASS_SCALE * g.distortion,
    }
}
