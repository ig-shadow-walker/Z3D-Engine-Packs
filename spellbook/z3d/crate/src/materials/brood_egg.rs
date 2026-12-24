//! A brood egg (the reference's `BroodEggMaterial`): the material of a two-piece chitin shell
//! that inflates, thins and splits, for a growth field whose shape is the two half-shells
//! Broodburst builds. The pose and the shading are in `brood_egg.wesl`.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Broodburst, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    pub struct BroodEggU {
        // The swell: where on the ramp (0..1) it starts, where the seam gives, how much of the
        // ramp the seam takes to open, and where the husk stops being there.
        swell_at: f32,
        split_at: f32,
        split_span: f32,
        husk_at: f32,
        swell: f32,
        swell_curve: f32,
        bulge: f32,
        stretch: f32,
        throb: f32,
        throb_rate: f32,
        // The split.
        gape: f32,
        gape_slide: f32,
        gape_lift: f32,
        gape_curve: f32,
        // The shell.
        veins: f32,
        vein_scale: f32,
        vein_bands: f32,
        vein_sharp: f32,
        mottle: f32,
        mottle_scale: f32,
        rim_width: f32,
        rim_dark: f32,
        rim_glow: f32,
        fresnel: f32,
        fresnel_power: f32,
        thin: f32,
        thin_power: f32,
        brood_glow: f32,
        brood_rise: f32,
        glow: f32,
        // 0..1, the whole clutch's alpha.
        husk_fade: f32,
        roughness: f32,
        color_shell: Vec3,
        color_belly: Vec3,
        color_vein: Vec3,
        color_brood: Vec3,
        color_rim: Vec3,
    }
}

/// The egg material for a growth field (the reference's `createBroodEggMaterial`): see-through,
/// both sides (once the seam gives you look straight into the shell), writing depth.
pub fn brood_egg_shape() -> ShapeDesc {
    let mut desc = shape_desc::<BroodEggU>("Brood eggs", Mesh::from(Triangle3d::default()), "materials/brood_egg.wesl", include_str!("brood_egg.wesl"), FxBlend::Blend, true);
    desc.double_sided = true;
    desc.depth_write = true;
    desc
}

/// The palette and every shading control from the settings (the reference material's `sync`).
/// `fade`: 1 while the clutch stands, down to 0 as it dies.
pub fn brood_egg_uniforms(c: &Broodburst, g: &SpellbookSettings, fade: f32) -> BroodEggU {
    BroodEggU {
        swell_at: c.swell_at,
        split_at: c.split_at,
        split_span: c.split_span,
        husk_at: c.husk_at,
        swell: c.swell,
        swell_curve: c.swell_curve,
        bulge: c.bulge,
        stretch: c.stretch,
        throb: c.throb,
        throb_rate: c.throb_rate,

        gape: c.gape,
        gape_slide: c.gape_slide,
        gape_lift: c.gape_lift,
        gape_curve: c.gape_curve,

        veins: c.veins * g.shader_intensity,
        vein_scale: c.vein_scale * g.noise_frequency,
        vein_bands: c.vein_bands * g.noise_frequency,
        vein_sharp: c.vein_sharp,
        mottle: c.mottle * g.noise_strength,
        mottle_scale: c.mottle_scale * g.noise_frequency,
        rim_width: c.rim_width,
        rim_dark: c.rim_dark,
        rim_glow: c.rim_glow,
        fresnel: c.shell_fresnel * g.fresnel,
        fresnel_power: c.shell_fresnel_power,
        thin: c.thin * g.shader_intensity,
        thin_power: c.thin_power,
        brood_glow: c.brood_glow,
        brood_rise: c.brood_rise,
        glow: c.shell_glow * g.glow,
        husk_fade: fade,
        roughness: c.shell_roughness,

        color_shell: c.color_shell,
        color_belly: c.color_belly,
        color_vein: c.color_vein,
        color_brood: c.color_brood,
        color_rim: c.color_rim,
    }
}
