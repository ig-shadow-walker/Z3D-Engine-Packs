//! A hailstone (the reference's `HailMaterial`): clear ice with a cloudy core, lit by the scene.
//! The body of a [`Projectile`](crate::vfx::projectile::Projectile).

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Hail, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    /// The stone's numbers (the reference's `createHailMaterial`).
    pub struct HailU {
        color_ice: Vec3,
        color_milk: Vec3,
        color_rim: Vec3,
        color_glint: Vec3,
        milk: f32,
        milk_scale: f32,
        facet_tint: f32,
        rim: f32,
        rim_power: f32,
        glint: f32,
        glint_scale: f32,
        lead: f32,
        lead_sharp: f32,
        /// The heading of the fall, length 1: the facets that face it catch the light.
        heading: Vec3,
        glow: f32,
        roughness: f32,
        /// The stones' stretch along their fall (the reference's normal is scaled by it).
        stretch: f32,
    }
}

/// The stones' shape: `mesh` is one stone in unit space.
pub fn hail_shape(mesh: Mesh) -> ShapeDesc {
    let mut desc = shape_desc::<HailU>("hail.stones", mesh, "materials/hail.wesl", include_str!("hail.wesl"), FxBlend::Opaque, true);
    desc.double_sided = false;
    desc
}

/// The palette and every shading control from the live settings (the reference's
/// `material.userData.sync`).
pub fn hail_uniforms(c: &Hail, g: &SpellbookSettings, heading: Vec3) -> HailU {
    HailU {
        color_ice: c.color_ice,
        color_milk: c.color_milk,
        color_rim: c.color_rim,
        color_glint: c.color_glint,
        milk: c.ice_milk,
        milk_scale: c.ice_milk_scale * g.noise_frequency,
        facet_tint: c.ice_facet_tint * g.randomness,
        rim: c.ice_rim * g.fresnel,
        rim_power: c.ice_rim_power,
        glint: c.ice_glint * g.shader_intensity,
        glint_scale: c.ice_glint_scale * g.noise_frequency,
        lead: c.ice_lead,
        lead_sharp: c.ice_lead_sharp,
        heading,
        glow: c.ice_glow * g.glow,
        roughness: c.ice_roughness,
        stretch: c.stone_stretch,
    }
}
