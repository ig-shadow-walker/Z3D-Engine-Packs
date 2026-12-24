//! Petals (the reference's `PetalMaterial`): procedurally shaded, procedurally posed flowers for
//! Bloomburst. Every petal is stored once, unbent, as (along, across, bearing, dice), and the
//! shader bends it from a closed bud to an open flower on each instance's own clock (the growth
//! field's birth flash), then throws it in the release. Shaded with a base-to-tip gradient, a vein
//! fan, a world-space grain, backlit translucency and a heart glow.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Bloomburst, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    pub struct PetalU {
        // The stalk and the heart, in the flower's own unit space.
        stem_top: f32,
        stem_radius: f32,
        heart_radius: f32,
        // The blade.
        width: f32,
        width_bias: f32,
        taper: f32,
        crease: f32,
        cup: f32,
        // The two poses: (mid.radial, mid.up, tip.radial, tip.up).
        bud: Vec4,
        open: Vec4,
        unfurl_curve: f32,
        petal_stagger: f32,
        open_delay: f32,
        // The release.
        release: f32,
        // `throw` is a reserved word in WGSL.
        release_throw: f32,
        lift: f32,
        spin: f32,
        shrink: f32,
        wilt: f32,
        // Colour.
        color_stem: Vec3,
        color_base: Vec3,
        color_mid: Vec3,
        color_tip: Vec3,
        color_vein: Vec3,
        color_heart: Vec3,
        veins: f32,
        vein_count: f32,
        grain: f32,
        grain_scale: f32,
        fresnel: f32,
        fresnel_power: f32,
        translucency: f32,
        translucency_power: f32,
        glow: f32,
        edge_glow: f32,
        heart_glow: f32,
        birth_glow: f32,
        opacity: f32,
        roughness: f32,
    }
}

/// The flower material (the reference's `createPetalMaterial`): see-through, both sides drawn (a
/// petal has no back), writing depth.
pub fn petal_shape() -> ShapeDesc {
    let mut desc = shape_desc::<PetalU>("Bloomburst flowers", Mesh::from(Triangle3d::default()), "materials/petal.wesl", include_str!("petal.wesl"), FxBlend::Blend, true);
    desc.double_sided = true;
    desc.depth_write = true;
    desc
}

/// The pose, the palette and every shading control from the settings (the reference material's
/// `sync`). `release`: 0..1, how far the petals have let go (the fade clock, not a setting).
pub fn petal_uniforms(c: &Bloomburst, g: &SpellbookSettings, release: f32) -> PetalU {
    PetalU {
        stem_top: c.stem_frac,
        stem_radius: c.stem_radius,
        heart_radius: c.heart_radius,
        width: c.petal_width,
        width_bias: c.petal_width_bias,
        taper: c.petal_taper,
        crease: c.petal_crease,
        cup: c.petal_cup,
        bud: Vec4::new(c.bud_mid_out, c.bud_mid_up, c.bud_tip_out, c.bud_tip_up),
        open: Vec4::new(c.open_mid_out, c.open_mid_up, c.open_tip_out, c.open_tip_up),
        unfurl_curve: c.unfurl_curve,
        petal_stagger: c.petal_stagger,
        // The share of the field's birth ramp (rise + unfurl long) spent climbing.
        open_delay: c.rise_time / (c.rise_time + c.unfurl_time).max(1e-3),
        release,
        release_throw: c.release_throw,
        lift: c.release_lift,
        spin: c.release_spin,
        shrink: c.release_shrink,
        wilt: c.stem_wilt,
        color_stem: c.color_stem,
        color_base: c.color_petal_base,
        color_mid: c.color_petal_mid,
        color_tip: c.color_petal_tip,
        color_vein: c.color_vein,
        color_heart: c.color_heart,
        veins: c.veins * g.shader_intensity,
        vein_count: c.vein_count,
        grain: c.grain * g.shader_intensity,
        grain_scale: c.grain_scale * g.noise_frequency,
        fresnel: c.fresnel * g.fresnel,
        fresnel_power: c.fresnel_power,
        translucency: c.translucency,
        translucency_power: c.translucency_power,
        glow: c.petal_glow * g.glow,
        edge_glow: c.edge_glow,
        heart_glow: c.heart_glow,
        birth_glow: c.birth_glow,
        opacity: c.petal_opacity * g.opacity,
        roughness: c.petal_roughness,
    }
}
