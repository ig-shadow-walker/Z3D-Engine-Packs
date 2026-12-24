//! Sunspear's javelin (the reference's `SunspearMaterial`): one additive pass over a faceted
//! spindle, bright and pointed. The body of a [`Projectile`](crate::vfx::projectile::Projectile).

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{SpellbookSettings, Sunspear};
use crate::uniforms::shape_desc;

fx_uniforms! {
    /// The javelin's numbers (the reference's `createSunspearMaterial`).
    pub struct SunspearU {
        color_core: Vec3,
        color_fire: Vec3,
        color_edge: Vec3,
        /// How far across the shaft the white core reaches, 0..1.
        core: f32,
        falloff: f32,
        /// Where along the shaft the hotter head starts, 0..1.
        head: f32,
        head_gain: f32,
        fresnel: f32,
        fresnel_power: f32,
        noise: f32,
        noise_scale: f32,
        noise_speed: f32,
        glow: f32,
        opacity: f32,
        /// Metres of depth fade against the scene.
        soft: f32,
        /// 1 while the spear is in the air, 0 once it has landed.
        fade: f32,
        global_glow: f32,
        /// The body's long axis in the world, and its stretch along it: the reference turns the
        /// normal by the instance matrix itself (scale included), which leans it towards the axis.
        axis: Vec3,
        stretch: f32,
    }
}

/// The javelin's shape: `mesh` is the spindle in unit space.
pub fn sunspear_shape(mesh: Mesh) -> ShapeDesc {
    let mut desc = shape_desc::<SunspearU>("sunspear.spear", mesh, "materials/sunspear.wesl", include_str!("sunspear.wesl"), FxBlend::Add, true);
    // The spindle is thin enough that its far side shows all the time.
    desc.double_sided = true;
    desc.reads_depth = true;
    desc
}

/// Every shading control from the live settings (the reference's `material.userData.sync`).
/// `fade`: 1 while the spear is in the air, 0 once it has landed. `axis`: the body's long axis in
/// the world (its +Y turned as the Projectile turns it).
pub fn sunspear_uniforms(c: &Sunspear, g: &SpellbookSettings, fade: f32, axis: Vec3) -> SunspearU {
    SunspearU {
        color_core: c.color_spear_core,
        color_fire: c.color_spear_fire,
        color_edge: c.color_spear_edge,
        core: c.spear_core.max(0.01),
        falloff: c.spear_falloff,
        head: c.spear_head,
        head_gain: c.spear_head_gain,
        fresnel: c.spear_fresnel * g.fresnel,
        fresnel_power: c.spear_fresnel_power,
        noise: c.spear_noise * g.noise_strength,
        noise_scale: c.spear_noise_scale * g.noise_frequency,
        noise_speed: c.spear_noise_speed * g.noise_speed,
        glow: c.spear_glow * g.glow,
        opacity: c.spear_opacity * g.opacity,
        soft: c.spear_soft_fade,
        fade,
        global_glow: g.glow,
        axis,
        stretch: c.spear_stretch.max(0.01),
    }
}
