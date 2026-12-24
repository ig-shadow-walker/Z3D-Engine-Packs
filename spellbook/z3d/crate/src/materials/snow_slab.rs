//! Wind-packed snow (the reference's `SnowSlabMaterial`): a block broken out of a slab, solid and
//! lit by the scene, with a raw fracture face against the flow, strata level in the world and a
//! hashed grain. For a growth field's instances only.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Avalanche, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    pub struct SnowSlabU {
        color_crust: Vec3,
        color_fracture: Vec3,
        color_shade: Vec3,
        color_glow: Vec3,
        // Unit heading of the flow: the crown face points at minus this.
        flow: Vec3,
        strata: f32,
        strata_scale: f32,
        grain: f32,
        grain_scale: f32,
        fracture: f32,
        fracture_sharp: f32,
        rim: f32,
        rim_power: f32,
        glow: f32,
        birth_glow: f32,
        rough: f32,
    }
}

/// The slab material (the reference's `createSnowSlabMaterial`): an opaque solid, faceted, the
/// walls of one side.
pub fn snow_slab_shape() -> ShapeDesc {
    let mut desc = shape_desc::<SnowSlabU>("Avalanche slabs", Mesh::from(Triangle3d::default()), "materials/snow_slab.wesl", include_str!("snow_slab.wesl"), FxBlend::Opaque, true);
    desc.double_sided = false;
    desc
}

/// The palette and every shading control from the settings (the reference material's `sync`).
/// `flow`: the avalanche's unit heading.
pub fn snow_slab_uniforms(c: &Avalanche, g: &SpellbookSettings, flow: Vec3) -> SnowSlabU {
    SnowSlabU {
        color_crust: c.color_crust,
        color_fracture: c.color_fracture,
        color_shade: c.color_shade,
        color_glow: c.color_slab_glow,
        flow,
        strata: c.strata,
        strata_scale: c.strata_scale * g.noise_frequency,
        grain: c.grain * g.randomness,
        grain_scale: c.grain_scale * g.noise_frequency,
        fracture: c.fracture,
        fracture_sharp: c.fracture_sharp,
        rim: c.slab_rim * g.fresnel,
        rim_power: c.slab_rim_power,
        glow: c.slab_glow * g.glow,
        birth_glow: c.slab_birth_glow * g.shader_intensity,
        rough: c.slab_roughness,
    }
}
