//! Raymarched volumes (the reference's `vfx/VolumeHull`): a medium ([`Medium`]: flame, smoke,
//! ash, spores, sand, mist, boiling gas, a void) marched inside a simple hull ([`HullShape`]: a
//! box, cylinder, cone, dome or sphere). The hull is sized in metres from `set_size`, placed and
//! turned each frame, and its medium is read each frame from a block of the spell's settings.
//!
//! A spell's settings name a hull's 53 values with a prefix (`nightSteps`, `nightDensity`,
//! `nightColorCore`, ...: here `night_steps`, ...). [`hull_block!`](crate::hull_block) gathers
//! one prefix's values into a [`HullBlock`]:
//!
//! ```ignore
//! // In a spell's `new`:
//! let dome = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Dome, medium: Medium::Void, max_steps: 48, shadow: Some(false), seed: Some(0.0), ..default() });
//! // Each frame:
//! dome.place(hub, Some(c.direction)).set_size(r, h, r).set_fade(fx, fade).sync(fx, &hull_block!(s, night));
//! // What a spell changes over the block's values goes in after `sync`, then `write`:
//! dome.u.height_bias = s.night_height_bias + lid;
//! dome.write(fx);
//! // In `on_destroy`:
//! dome.set_fade(fx, 0.0);
//! ```
//!
//! The hull, the medium, the most steps and the shadow taps are fixed when the hull is made (each
//! combination is its own shader, cut from `volume_hull.wesl`). A hull's frame: a box, cylinder
//! or dome stands on its anchor (y up from 0 to the size's y), a sphere is centred on it, and a
//! cone has its apex on it and opens along its own +z.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc, ShapeId};

use super::ground_field::pick_blocks;
use crate::fx_uniforms;
use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::Uniforms;

/// The hull a medium is marched in. Sizes are half-extents across and the full height:
/// `set_size(x, y, z)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HullShape {
    /// A slab: x and z half-widths, y its height from the anchor up.
    Box = 0,
    /// Standing on the anchor: x and z radii, y its height.
    Cylinder = 1,
    /// Apex on the anchor, opening along the hull's +z: x and y its radii at the far end, z its length.
    Cone = 2,
    /// The upper half of an ellipsoid on the anchor: x, y and z its radii.
    Dome = 3,
    /// An ellipsoid about the anchor.
    #[default]
    Sphere = 4,
}

/// What fills the hull.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Medium {
    /// Emissive, and its grain follows the hull.
    Flame = 0,
    #[default]
    Smoke = 1,
    /// Smoke with embers.
    Ash = 2,
    /// Thin, with glints.
    Spore = 3,
    /// Grainy and opaque.
    Sand = 4,
    Mist = 5,
    /// Gas whose bubbles swell and pop.
    GasBoil = 6,
    /// Darkens what's behind it, with stars.
    Void = 7,
}

pub const HULL_NAMES: [&str; 5] = ["BOX", "CYLINDER", "CONE", "DOME", "SPHERE"];
pub const MEDIUM_NAMES: [&str; 8] = ["FLAME", "SMOKE", "ASH", "SPORE", "SAND", "MIST", "GAS_BOIL", "VOID"];

/// The field samples a frame the whole scene may spend on raymarched volumes (covered pixels x
/// steps x (1 + shadow taps): see [`VolumeHull::cost`]). A budget, not a measurement.
pub const VOLUME_SAMPLE_BUDGET: f32 = 20e6;

impl HullShape {
    pub fn name(self) -> &'static str {
        HULL_NAMES[self as usize]
    }
}

impl Medium {
    pub fn name(self) -> &'static str {
        MEDIUM_NAMES[self as usize]
    }
}

/// One hull's values (the reference's prefixed block): march, silhouette, field, advection,
/// optics, the boil, the sparse points, the void and seven colours (linear).
#[derive(Clone, Copy, Debug)]
pub struct HullBlock {
    pub steps: f32,
    pub jitter: f32,
    pub contact: f32,
    pub margin: f32,
    pub round: f32,
    pub height_bias: f32,
    pub feather: f32,
    pub hollow: f32,
    pub throat: f32,
    pub density: f32,
    pub density_curve: f32,
    pub softness: f32,
    pub noise_frequency: f32,
    pub noise_strength: f32,
    pub noise_warp: f32,
    pub octaves: f32,
    pub detail: f32,
    pub flow_x: f32,
    pub flow_y: f32,
    pub flow_z: f32,
    pub jet: f32,
    pub rise: f32,
    pub swirl: f32,
    pub flatten: f32,
    pub absorption: f32,
    pub scatter: f32,
    pub ambient: f32,
    pub anisotropy: f32,
    pub emission: f32,
    pub emission_curve: f32,
    pub shadow_taps: f32,
    pub shadow_strength: f32,
    pub shadow_length: f32,
    pub opacity: f32,
    pub boil_rate: f32,
    pub boil_scale: f32,
    pub boil_size: f32,
    pub boil_pop: f32,
    pub boil_warp: f32,
    pub boil_depth: f32,
    pub boil_flash: f32,
    pub speck_density: f32,
    pub speck_scale: f32,
    pub speck_size: f32,
    pub speck_glow: f32,
    pub void_bite: f32,
    pub color_core: Vec3,
    pub color_mid: Vec3,
    pub color_edge: Vec3,
    pub color_deep: Vec3,
    pub color_light: Vec3,
    pub color_event: Vec3,
    pub color_speck: Vec3,
}

impl Default for HullBlock {
    /// The neutral values, before a medium's own.
    fn default() -> Self {
        HullBlock {
            steps: 36.0,
            jitter: 1.0,
            contact: 0.9,
            margin: 0.18,
            round: 0.35,
            height_bias: 0.35,
            feather: 0.25,
            hollow: 0.0,
            throat: 0.12,
            density: 1.6,
            density_curve: 1.0,
            softness: 0.45,
            noise_frequency: 1.4,
            noise_strength: 0.85,
            noise_warp: 0.25,
            octaves: 4.0,
            detail: 0.5,
            flow_x: 0.0,
            flow_y: 0.0,
            flow_z: 0.0,
            jet: 0.0,
            rise: 0.6,
            swirl: 0.0,
            flatten: 0.0,
            absorption: 1.4,
            scatter: 1.0,
            ambient: 0.25,
            anisotropy: 0.25,
            emission: 0.0,
            emission_curve: 1.0,
            shadow_taps: 1.0,
            shadow_strength: 1.0,
            shadow_length: 0.6,
            opacity: 1.0,
            boil_rate: 0.5,
            boil_scale: 1.6,
            boil_size: 0.72,
            boil_pop: 0.55,
            boil_warp: 1.1,
            boil_depth: 0.8,
            boil_flash: 2.2,
            speck_density: 0.12,
            speck_scale: 2.2,
            speck_size: 0.3,
            speck_glow: 3.0,
            void_bite: 0.4,
            color_core: hex("#ffffff").unwrap_or(Vec3::ONE),
            color_mid: hex("#b0b0b0").unwrap_or(Vec3::ONE),
            color_edge: hex("#606060").unwrap_or(Vec3::ONE),
            color_deep: hex("#181818").unwrap_or(Vec3::ONE),
            color_light: hex("#fff4e0").unwrap_or(Vec3::ONE),
            color_event: hex("#ffb060").unwrap_or(Vec3::ONE),
            color_speck: hex("#c0d0ff").unwrap_or(Vec3::ONE),
        }
    }
}

/// A medium's own values over the neutral ones (the reference's `volumeHullDefaults`).
pub fn volume_hull_defaults(medium: Medium) -> HullBlock {
    let base = HullBlock::default();
    match medium {
            Medium::Flame => HullBlock {
                steps: 40.0, density: 2.4, density_curve: 1.2, softness: 0.35, noise_frequency: 2.4, noise_strength: 1.0, noise_warp: 0.35, margin: 0.3, rise: 2.6,
                absorption: 0.9, scatter: 0.35, anisotropy: 0.4, emission: 7.0, emission_curve: 1.5, shadow_taps: 0.0, ambient: 0.1, feather: 0.3, color_core:
                hex("#fff2c0").unwrap_or(Vec3::ONE), color_mid: hex("#ffb03a").unwrap_or(Vec3::ONE), color_edge: hex("#e0400f").unwrap_or(Vec3::ONE), color_deep:
                hex("#2a0a04").unwrap_or(Vec3::ONE), color_light: hex("#ffd9a0").unwrap_or(Vec3::ONE), color_event: hex("#ffe0a0").unwrap_or(Vec3::ONE),
                ..base
            },
            Medium::Smoke => HullBlock {
                steps: 32.0, density: 1.7, absorption: 2.6, scatter: 2.4, anisotropy: 0.2, emission: 0.0, noise_frequency: 1.1, rise: 0.9, shadow_taps: 1.0, ambient:
                0.42, color_core: hex("#d2d2d2").unwrap_or(Vec3::ONE), color_mid: hex("#8e8e8e").unwrap_or(Vec3::ONE), color_edge: hex("#4a4a4a").unwrap_or(Vec3::ONE),
                color_deep: hex("#1a1a1a").unwrap_or(Vec3::ONE), color_light: hex("#fff4e0").unwrap_or(Vec3::ONE),
                ..base
            },
            Medium::Ash => HullBlock {
                steps: 36.0, density: 2.0, absorption: 3.0, scatter: 1.9, anisotropy: 0.1, emission: 1.6, emission_curve: 0.7, noise_frequency: 1.6, detail: 0.8, rise:
                0.2, flow_y: -0.4, shadow_taps: 1.0, ambient: 0.34, speck_density: 0.1, speck_scale: 3.4, speck_size: 0.16, speck_glow: 9.0, color_core:
                hex("#8a7a6a").unwrap_or(Vec3::ONE), color_mid: hex("#5c2a10").unwrap_or(Vec3::ONE), color_edge: hex("#2a1a12").unwrap_or(Vec3::ONE), color_deep:
                hex("#1a1210").unwrap_or(Vec3::ONE), color_light: hex("#ffcf9a").unwrap_or(Vec3::ONE), color_event: hex("#ff7a2a").unwrap_or(Vec3::ONE),
                ..base
            },
            Medium::Spore => HullBlock {
                steps: 28.0, density: 0.9, absorption: 0.5, scatter: 1.4, anisotropy: 0.5, emission: 2.2, emission_curve: 0.6, noise_frequency: 1.8, detail: 0.9, rise:
                0.35, flatten: 0.4, shadow_taps: 0.0, ambient: 0.5, speck_density: 0.16, speck_scale: 2.8, speck_size: 0.2, speck_glow: 7.0, color_core:
                hex("#c8ff9a").unwrap_or(Vec3::ONE), color_mid: hex("#7ad0a0").unwrap_or(Vec3::ONE), color_edge: hex("#2a6b4a").unwrap_or(Vec3::ONE), color_deep:
                hex("#0e2018").unwrap_or(Vec3::ONE), color_light: hex("#d8ffe8").unwrap_or(Vec3::ONE),
                ..base
            },
            Medium::Sand => HullBlock {
                steps: 34.0, density: 2.2, absorption: 3.4, scatter: 2.4, anisotropy: 0.05, emission: 0.0, noise_frequency: 2.2, detail: 1.0, rise: -0.3, shadow_taps:
                1.0, ambient: 0.4, color_core: hex("#c8b48a").unwrap_or(Vec3::ONE), color_mid: hex("#9a8460").unwrap_or(Vec3::ONE), color_edge:
                hex("#565049").unwrap_or(Vec3::ONE), color_deep: hex("#221f1c").unwrap_or(Vec3::ONE), color_light: hex("#ffe8c0").unwrap_or(Vec3::ONE),
                ..base
            },
            Medium::Mist => HullBlock {
                steps: 24.0, density: 0.85, density_curve: 1.4, softness: 0.7, absorption: 0.9, scatter: 2.0, anisotropy: 0.72, emission: 0.0, octaves: 2.0,
                noise_frequency: 0.7, noise_strength: 0.55, margin: 0.1, rise: 0.15, flatten: 0.5, shadow_taps: 0.0, ambient: 0.55, color_core:
                hex("#e8f0ff").unwrap_or(Vec3::ONE), color_mid: hex("#b0c0d8").unwrap_or(Vec3::ONE), color_edge: hex("#68788c").unwrap_or(Vec3::ONE), color_deep:
                hex("#2a3340").unwrap_or(Vec3::ONE), color_light: hex("#ffffff").unwrap_or(Vec3::ONE),
                ..base
            },
            Medium::GasBoil => HullBlock {
                steps: 38.0, density: 1.8, absorption: 2.2, scatter: 1.9, anisotropy: 0.15, emission: 1.4, emission_curve: 0.5, noise_frequency: 0.9, octaves: 3.0, rise:
                0.5, shadow_taps: 1.0, ambient: 0.4, color_core: hex("#c8d86a").unwrap_or(Vec3::ONE), color_mid: hex("#9aa83a").unwrap_or(Vec3::ONE), color_edge:
                hex("#4a5a18").unwrap_or(Vec3::ONE), color_deep: hex("#161c08").unwrap_or(Vec3::ONE), color_light: hex("#f0ffc0").unwrap_or(Vec3::ONE), color_event:
                hex("#e8ff9a").unwrap_or(Vec3::ONE),
                ..base
            },
            Medium::Void => HullBlock {
                steps: 30.0, density: 1.8, density_curve: 0.8, softness: 0.55, absorption: 1.9, scatter: 0.25, ambient: 0.06, anisotropy: 0.0, emission: 1.0,
                emission_curve: 0.35, noise_frequency: 0.6, noise_strength: 0.5, octaves: 3.0, rise: 0.1, shadow_taps: 0.0, void_bite: 1.1, speck_density: 0.09,
                speck_scale: 1.8, speck_size: 0.14, speck_glow: 14.0, color_core: hex("#0a0a18").unwrap_or(Vec3::ONE), color_mid: hex("#050510").unwrap_or(Vec3::ONE),
                color_edge: hex("#020206").unwrap_or(Vec3::ONE), color_deep: hex("#000000").unwrap_or(Vec3::ONE), color_light: hex("#20203a").unwrap_or(Vec3::ONE),
                color_speck: hex("#c0d0ff").unwrap_or(Vec3::ONE),
                ..base
            },
    }
}

/// One hull's block out of a spell's settings: `hull_block!(s, night)` reads `s.night_steps`,
/// `s.night_density`, ... `s.night_color_speck`. The prefixes are the spells' own: gas, mist,
/// sand, dune, flame, pyre, ash, pall, steam, cloud, pollen, spore, night.
#[macro_export]
macro_rules! hull_block {
    ($s:expr, gas) => {
        $crate::hull_block!(@make $s,
            gas_steps, gas_jitter, gas_contact, gas_margin, gas_round, gas_height_bias, gas_feather, gas_hollow, gas_throat, gas_density, gas_density_curve, gas_softness,
            gas_noise_frequency, gas_noise_strength, gas_noise_warp, gas_octaves, gas_detail, gas_flow_x, gas_flow_y, gas_flow_z, gas_jet, gas_rise, gas_swirl, gas_flatten,
            gas_absorption, gas_scatter, gas_ambient, gas_anisotropy, gas_emission, gas_emission_curve, gas_shadow_taps, gas_shadow_strength, gas_shadow_length, gas_opacity,
            gas_boil_rate, gas_boil_scale, gas_boil_size, gas_boil_pop, gas_boil_warp, gas_boil_depth, gas_boil_flash, gas_speck_density, gas_speck_scale, gas_speck_size,
            gas_speck_glow, gas_void_bite, gas_color_core, gas_color_mid, gas_color_edge, gas_color_deep, gas_color_light, gas_color_event, gas_color_speck)
    };
    ($s:expr, mist) => {
        $crate::hull_block!(@make $s,
            mist_steps, mist_jitter, mist_contact, mist_margin, mist_round, mist_height_bias, mist_feather, mist_hollow, mist_throat, mist_density, mist_density_curve,
            mist_softness, mist_noise_frequency, mist_noise_strength, mist_noise_warp, mist_octaves, mist_detail, mist_flow_x, mist_flow_y, mist_flow_z, mist_jet, mist_rise,
            mist_swirl, mist_flatten, mist_absorption, mist_scatter, mist_ambient, mist_anisotropy, mist_emission, mist_emission_curve, mist_shadow_taps, mist_shadow_strength,
            mist_shadow_length, mist_opacity, mist_boil_rate, mist_boil_scale, mist_boil_size, mist_boil_pop, mist_boil_warp, mist_boil_depth, mist_boil_flash, mist_speck_density,
            mist_speck_scale, mist_speck_size, mist_speck_glow, mist_void_bite, mist_color_core, mist_color_mid, mist_color_edge, mist_color_deep, mist_color_light,
            mist_color_event, mist_color_speck)
    };
    ($s:expr, sand) => {
        $crate::hull_block!(@make $s,
            sand_steps, sand_jitter, sand_contact, sand_margin, sand_round, sand_height_bias, sand_feather, sand_hollow, sand_throat, sand_density, sand_density_curve,
            sand_softness, sand_noise_frequency, sand_noise_strength, sand_noise_warp, sand_octaves, sand_detail, sand_flow_x, sand_flow_y, sand_flow_z, sand_jet, sand_rise,
            sand_swirl, sand_flatten, sand_absorption, sand_scatter, sand_ambient, sand_anisotropy, sand_emission, sand_emission_curve, sand_shadow_taps, sand_shadow_strength,
            sand_shadow_length, sand_opacity, sand_boil_rate, sand_boil_scale, sand_boil_size, sand_boil_pop, sand_boil_warp, sand_boil_depth, sand_boil_flash, sand_speck_density,
            sand_speck_scale, sand_speck_size, sand_speck_glow, sand_void_bite, sand_color_core, sand_color_mid, sand_color_edge, sand_color_deep, sand_color_light,
            sand_color_event, sand_color_speck)
    };
    ($s:expr, dune) => {
        $crate::hull_block!(@make $s,
            dune_steps, dune_jitter, dune_contact, dune_margin, dune_round, dune_height_bias, dune_feather, dune_hollow, dune_throat, dune_density, dune_density_curve,
            dune_softness, dune_noise_frequency, dune_noise_strength, dune_noise_warp, dune_octaves, dune_detail, dune_flow_x, dune_flow_y, dune_flow_z, dune_jet, dune_rise,
            dune_swirl, dune_flatten, dune_absorption, dune_scatter, dune_ambient, dune_anisotropy, dune_emission, dune_emission_curve, dune_shadow_taps, dune_shadow_strength,
            dune_shadow_length, dune_opacity, dune_boil_rate, dune_boil_scale, dune_boil_size, dune_boil_pop, dune_boil_warp, dune_boil_depth, dune_boil_flash, dune_speck_density,
            dune_speck_scale, dune_speck_size, dune_speck_glow, dune_void_bite, dune_color_core, dune_color_mid, dune_color_edge, dune_color_deep, dune_color_light,
            dune_color_event, dune_color_speck)
    };
    ($s:expr, flame) => {
        $crate::hull_block!(@make $s,
            flame_steps, flame_jitter, flame_contact, flame_margin, flame_round, flame_height_bias, flame_feather, flame_hollow, flame_throat, flame_density, flame_density_curve,
            flame_softness, flame_noise_frequency, flame_noise_strength, flame_noise_warp, flame_octaves, flame_detail, flame_flow_x, flame_flow_y, flame_flow_z, flame_jet,
            flame_rise, flame_swirl, flame_flatten, flame_absorption, flame_scatter, flame_ambient, flame_anisotropy, flame_emission, flame_emission_curve, flame_shadow_taps,
            flame_shadow_strength, flame_shadow_length, flame_opacity, flame_boil_rate, flame_boil_scale, flame_boil_size, flame_boil_pop, flame_boil_warp, flame_boil_depth,
            flame_boil_flash, flame_speck_density, flame_speck_scale, flame_speck_size, flame_speck_glow, flame_void_bite, flame_color_core, flame_color_mid, flame_color_edge,
            flame_color_deep, flame_color_light, flame_color_event, flame_color_speck)
    };
    ($s:expr, pyre) => {
        $crate::hull_block!(@make $s,
            pyre_steps, pyre_jitter, pyre_contact, pyre_margin, pyre_round, pyre_height_bias, pyre_feather, pyre_hollow, pyre_throat, pyre_density, pyre_density_curve,
            pyre_softness, pyre_noise_frequency, pyre_noise_strength, pyre_noise_warp, pyre_octaves, pyre_detail, pyre_flow_x, pyre_flow_y, pyre_flow_z, pyre_jet, pyre_rise,
            pyre_swirl, pyre_flatten, pyre_absorption, pyre_scatter, pyre_ambient, pyre_anisotropy, pyre_emission, pyre_emission_curve, pyre_shadow_taps, pyre_shadow_strength,
            pyre_shadow_length, pyre_opacity, pyre_boil_rate, pyre_boil_scale, pyre_boil_size, pyre_boil_pop, pyre_boil_warp, pyre_boil_depth, pyre_boil_flash, pyre_speck_density,
            pyre_speck_scale, pyre_speck_size, pyre_speck_glow, pyre_void_bite, pyre_color_core, pyre_color_mid, pyre_color_edge, pyre_color_deep, pyre_color_light,
            pyre_color_event, pyre_color_speck)
    };
    ($s:expr, ash) => {
        $crate::hull_block!(@make $s,
            ash_steps, ash_jitter, ash_contact, ash_margin, ash_round, ash_height_bias, ash_feather, ash_hollow, ash_throat, ash_density, ash_density_curve, ash_softness,
            ash_noise_frequency, ash_noise_strength, ash_noise_warp, ash_octaves, ash_detail, ash_flow_x, ash_flow_y, ash_flow_z, ash_jet, ash_rise, ash_swirl, ash_flatten,
            ash_absorption, ash_scatter, ash_ambient, ash_anisotropy, ash_emission, ash_emission_curve, ash_shadow_taps, ash_shadow_strength, ash_shadow_length, ash_opacity,
            ash_boil_rate, ash_boil_scale, ash_boil_size, ash_boil_pop, ash_boil_warp, ash_boil_depth, ash_boil_flash, ash_speck_density, ash_speck_scale, ash_speck_size,
            ash_speck_glow, ash_void_bite, ash_color_core, ash_color_mid, ash_color_edge, ash_color_deep, ash_color_light, ash_color_event, ash_color_speck)
    };
    ($s:expr, pall) => {
        $crate::hull_block!(@make $s,
            pall_steps, pall_jitter, pall_contact, pall_margin, pall_round, pall_height_bias, pall_feather, pall_hollow, pall_throat, pall_density, pall_density_curve,
            pall_softness, pall_noise_frequency, pall_noise_strength, pall_noise_warp, pall_octaves, pall_detail, pall_flow_x, pall_flow_y, pall_flow_z, pall_jet, pall_rise,
            pall_swirl, pall_flatten, pall_absorption, pall_scatter, pall_ambient, pall_anisotropy, pall_emission, pall_emission_curve, pall_shadow_taps, pall_shadow_strength,
            pall_shadow_length, pall_opacity, pall_boil_rate, pall_boil_scale, pall_boil_size, pall_boil_pop, pall_boil_warp, pall_boil_depth, pall_boil_flash, pall_speck_density,
            pall_speck_scale, pall_speck_size, pall_speck_glow, pall_void_bite, pall_color_core, pall_color_mid, pall_color_edge, pall_color_deep, pall_color_light,
            pall_color_event, pall_color_speck)
    };
    ($s:expr, steam) => {
        $crate::hull_block!(@make $s,
            steam_steps, steam_jitter, steam_contact, steam_margin, steam_round, steam_height_bias, steam_feather, steam_hollow, steam_throat, steam_density, steam_density_curve,
            steam_softness, steam_noise_frequency, steam_noise_strength, steam_noise_warp, steam_octaves, steam_detail, steam_flow_x, steam_flow_y, steam_flow_z, steam_jet,
            steam_rise, steam_swirl, steam_flatten, steam_absorption, steam_scatter, steam_ambient, steam_anisotropy, steam_emission, steam_emission_curve, steam_shadow_taps,
            steam_shadow_strength, steam_shadow_length, steam_opacity, steam_boil_rate, steam_boil_scale, steam_boil_size, steam_boil_pop, steam_boil_warp, steam_boil_depth,
            steam_boil_flash, steam_speck_density, steam_speck_scale, steam_speck_size, steam_speck_glow, steam_void_bite, steam_color_core, steam_color_mid, steam_color_edge,
            steam_color_deep, steam_color_light, steam_color_event, steam_color_speck)
    };
    ($s:expr, cloud) => {
        $crate::hull_block!(@make $s,
            cloud_steps, cloud_jitter, cloud_contact, cloud_margin, cloud_round, cloud_height_bias, cloud_feather, cloud_hollow, cloud_throat, cloud_density, cloud_density_curve,
            cloud_softness, cloud_noise_frequency, cloud_noise_strength, cloud_noise_warp, cloud_octaves, cloud_detail, cloud_flow_x, cloud_flow_y, cloud_flow_z, cloud_jet,
            cloud_rise, cloud_swirl, cloud_flatten, cloud_absorption, cloud_scatter, cloud_ambient, cloud_anisotropy, cloud_emission, cloud_emission_curve, cloud_shadow_taps,
            cloud_shadow_strength, cloud_shadow_length, cloud_opacity, cloud_boil_rate, cloud_boil_scale, cloud_boil_size, cloud_boil_pop, cloud_boil_warp, cloud_boil_depth,
            cloud_boil_flash, cloud_speck_density, cloud_speck_scale, cloud_speck_size, cloud_speck_glow, cloud_void_bite, cloud_color_core, cloud_color_mid, cloud_color_edge,
            cloud_color_deep, cloud_color_light, cloud_color_event, cloud_color_speck)
    };
    ($s:expr, pollen) => {
        $crate::hull_block!(@make $s,
            pollen_steps, pollen_jitter, pollen_contact, pollen_margin, pollen_round, pollen_height_bias, pollen_feather, pollen_hollow, pollen_throat, pollen_density,
            pollen_density_curve, pollen_softness, pollen_noise_frequency, pollen_noise_strength, pollen_noise_warp, pollen_octaves, pollen_detail, pollen_flow_x, pollen_flow_y,
            pollen_flow_z, pollen_jet, pollen_rise, pollen_swirl, pollen_flatten, pollen_absorption, pollen_scatter, pollen_ambient, pollen_anisotropy, pollen_emission,
            pollen_emission_curve, pollen_shadow_taps, pollen_shadow_strength, pollen_shadow_length, pollen_opacity, pollen_boil_rate, pollen_boil_scale, pollen_boil_size,
            pollen_boil_pop, pollen_boil_warp, pollen_boil_depth, pollen_boil_flash, pollen_speck_density, pollen_speck_scale, pollen_speck_size, pollen_speck_glow,
            pollen_void_bite, pollen_color_core, pollen_color_mid, pollen_color_edge, pollen_color_deep, pollen_color_light, pollen_color_event, pollen_color_speck)
    };
    ($s:expr, spore) => {
        $crate::hull_block!(@make $s,
            spore_steps, spore_jitter, spore_contact, spore_margin, spore_round, spore_height_bias, spore_feather, spore_hollow, spore_throat, spore_density, spore_density_curve,
            spore_softness, spore_noise_frequency, spore_noise_strength, spore_noise_warp, spore_octaves, spore_detail, spore_flow_x, spore_flow_y, spore_flow_z, spore_jet,
            spore_rise, spore_swirl, spore_flatten, spore_absorption, spore_scatter, spore_ambient, spore_anisotropy, spore_emission, spore_emission_curve, spore_shadow_taps,
            spore_shadow_strength, spore_shadow_length, spore_opacity, spore_boil_rate, spore_boil_scale, spore_boil_size, spore_boil_pop, spore_boil_warp, spore_boil_depth,
            spore_boil_flash, spore_speck_density, spore_speck_scale, spore_speck_size, spore_speck_glow, spore_void_bite, spore_color_core, spore_color_mid, spore_color_edge,
            spore_color_deep, spore_color_light, spore_color_event, spore_color_speck)
    };
    ($s:expr, night) => {
        $crate::hull_block!(@make $s,
            night_steps, night_jitter, night_contact, night_margin, night_round, night_height_bias, night_feather, night_hollow, night_throat, night_density, night_density_curve,
            night_softness, night_noise_frequency, night_noise_strength, night_noise_warp, night_octaves, night_detail, night_flow_x, night_flow_y, night_flow_z, night_jet,
            night_rise, night_swirl, night_flatten, night_absorption, night_scatter, night_ambient, night_anisotropy, night_emission, night_emission_curve, night_shadow_taps,
            night_shadow_strength, night_shadow_length, night_opacity, night_boil_rate, night_boil_scale, night_boil_size, night_boil_pop, night_boil_warp, night_boil_depth,
            night_boil_flash, night_speck_density, night_speck_scale, night_speck_size, night_speck_glow, night_void_bite, night_color_core, night_color_mid, night_color_edge,
            night_color_deep, night_color_light, night_color_event, night_color_speck)
    };
    (@make $s:expr,
        $steps:ident, $jitter:ident, $contact:ident, $margin:ident, $round:ident, $height_bias:ident, $feather:ident, $hollow:ident, $throat:ident, $density:ident,
        $density_curve:ident, $softness:ident, $noise_frequency:ident, $noise_strength:ident, $noise_warp:ident, $octaves:ident, $detail:ident, $flow_x:ident, $flow_y:ident,
        $flow_z:ident, $jet:ident, $rise:ident, $swirl:ident, $flatten:ident, $absorption:ident, $scatter:ident, $ambient:ident, $anisotropy:ident, $emission:ident,
        $emission_curve:ident, $shadow_taps:ident, $shadow_strength:ident, $shadow_length:ident, $opacity:ident, $boil_rate:ident, $boil_scale:ident, $boil_size:ident,
        $boil_pop:ident, $boil_warp:ident, $boil_depth:ident, $boil_flash:ident, $speck_density:ident, $speck_scale:ident, $speck_size:ident, $speck_glow:ident, $void_bite:ident,
        $color_core:ident, $color_mid:ident, $color_edge:ident, $color_deep:ident, $color_light:ident, $color_event:ident, $color_speck:ident
    ) => {
        $crate::vfx::volume_hull::HullBlock {
            steps: $s.$steps,
            jitter: $s.$jitter,
            contact: $s.$contact,
            margin: $s.$margin,
            round: $s.$round,
            height_bias: $s.$height_bias,
            feather: $s.$feather,
            hollow: $s.$hollow,
            throat: $s.$throat,
            density: $s.$density,
            density_curve: $s.$density_curve,
            softness: $s.$softness,
            noise_frequency: $s.$noise_frequency,
            noise_strength: $s.$noise_strength,
            noise_warp: $s.$noise_warp,
            octaves: $s.$octaves,
            detail: $s.$detail,
            flow_x: $s.$flow_x,
            flow_y: $s.$flow_y,
            flow_z: $s.$flow_z,
            jet: $s.$jet,
            rise: $s.$rise,
            swirl: $s.$swirl,
            flatten: $s.$flatten,
            absorption: $s.$absorption,
            scatter: $s.$scatter,
            ambient: $s.$ambient,
            anisotropy: $s.$anisotropy,
            emission: $s.$emission,
            emission_curve: $s.$emission_curve,
            shadow_taps: $s.$shadow_taps,
            shadow_strength: $s.$shadow_strength,
            shadow_length: $s.$shadow_length,
            opacity: $s.$opacity,
            boil_rate: $s.$boil_rate,
            boil_scale: $s.$boil_scale,
            boil_size: $s.$boil_size,
            boil_pop: $s.$boil_pop,
            boil_warp: $s.$boil_warp,
            boil_depth: $s.$boil_depth,
            boil_flash: $s.$boil_flash,
            speck_density: $s.$speck_density,
            speck_scale: $s.$speck_scale,
            speck_size: $s.$speck_size,
            speck_glow: $s.$speck_glow,
            void_bite: $s.$void_bite,
            color_core: $s.$color_core,
            color_mid: $s.$color_mid,
            color_edge: $s.$color_edge,
            color_deep: $s.$color_deep,
            color_light: $s.$color_light,
            color_event: $s.$color_event,
            color_speck: $s.$color_speck,
        }
    };
}

fx_uniforms! {
    /// The shader's numbers (vfx/volume_hull.wesl), as `sync` works them out. A spell that
    /// changes one over its block's value does it after `sync`, then calls `write`.
    pub struct VolumeHullU {
        anchor: Vec3,
        size: Vec3,
        flow: Vec3,
        color_core: Vec3,
        color_mid: Vec3,
        color_edge: Vec3,
        color_deep: Vec3,
        color_light: Vec3,
        color_event: Vec3,
        color_speck: Vec3,
        turn: Vec4,
        seed: f32,
        steps: f32,
        jitter: f32,
        contact: f32,
        round: f32,
        margin: f32,
        height_bias: f32,
        feather: f32,
        hollow: f32,
        throat: f32,
        density: f32,
        density_curve: f32,
        softness: f32,
        noise_frequency: f32,
        noise_strength: f32,
        noise_warp: f32,
        octaves: f32,
        detail: f32,
        jet: f32,
        rise: f32,
        swirl: f32,
        flatten: f32,
        absorption: f32,
        scatter: f32,
        ambient: f32,
        anisotropy: f32,
        emission: f32,
        emission_curve: f32,
        shadow_taps: f32,
        shadow_strength: f32,
        shadow_length: f32,
        opacity: f32,
        boil_rate: f32,
        boil_scale: f32,
        boil_size: f32,
        boil_pop: f32,
        boil_warp: f32,
        boil_depth: f32,
        boil_flash: f32,
        speck_density: f32,
        speck_scale: f32,
        speck_size: f32,
        speck_glow: f32,
        void_bite: f32,
        global_glow: f32,
        shader_intensity: f32,
        additive: f32,
    }
}

/// What a hull is made with.
#[derive(Clone, Debug)]
pub struct VolumeHullOptions {
    pub hull: HullShape,
    pub medium: Medium,
    /// The most samples a ray takes (the block's `steps` is capped by it).
    pub max_steps: usize,
    /// Taps towards the sun, for a lit side and a dark side; `None`: on unless the medium is
    /// flame, void or spores.
    pub shadow: Option<bool>,
    /// Added to the scene instead of laid over it.
    pub additive: bool,
    /// Where it's drawn among other transparent things at the same depth.
    pub render_order: f32,
    /// Where its noise starts; `None`: its own roll.
    pub seed: Option<f32>,
}

impl Default for VolumeHullOptions {
    fn default() -> Self {
        VolumeHullOptions { hull: HullShape::Sphere, medium: Medium::Smoke, max_steps: 48, shadow: None, additive: false, render_order: 12.0, seed: None }
    }
}

const SOURCE: &str = include_str!("volume_hull.wesl");

/// A combination's shader: its blocks of the file, with its step count.
fn shader(hull: HullShape, medium: Medium, max_steps: usize, shadow: bool) -> String {
    let mut names = vec![hull.name(), medium.name()];
    if shadow {
        names.push("SHADOW");
    }
    let picked = pick_blocks(SOURCE, &names).replace("const VH_MAX_STEPS: i32 = 48;", &format!("const VH_MAX_STEPS: i32 = {max_steps};"));
    format!("{picked}\n{}", VolumeHullU::layout().wesl())
}

/// The unit hull, a little outside the shape it stands for (its flat sides circumscribe the
/// round ones), in the frame the shader intersects.
fn unit_hull(shape: HullShape) -> Mesh {
    const RADIAL: u32 = 20;
    let circumscribe = 1.0 / (std::f32::consts::PI / RADIAL as f32).cos();
    match shape {
        HullShape::Box => Cuboid::new(2.0, 1.0, 2.0).mesh().build().translated_by(Vec3::new(0.0, 0.5, 0.0)),
        HullShape::Cylinder => Cylinder::new(circumscribe, 1.0).mesh().resolution(RADIAL).segments(1).build().translated_by(Vec3::new(0.0, 0.5, 0.0)),
        // Apex on the origin, base circle at z = 1.
        HullShape::Cone => {
            Cone { radius: circumscribe, height: 1.0 }.mesh().resolution(RADIAL).build().translated_by(Vec3::new(0.0, -0.5, 0.0)).rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
        }
        HullShape::Dome | HullShape::Sphere => Sphere::new(1.0 / (std::f32::consts::PI / 12.0).cos()).mesh().uv(24, 12),
    }
}

/// One raymarched volume.
pub struct VolumeHull {
    shape: ShapeId,
    hull: HullShape,
    medium: Medium,
    max_steps: usize,
    shadow_compiled: bool,
    additive: bool,
    fade: f32,
    steps: usize,
    shadow_taps: usize,
    seed: f32,
    size: Vec3,
    /// Where its anchor is (cast space), and how it's turned: `place` sets both; a spell that
    /// needs another turn (a cone pointing up) sets `rotation` after it.
    pub position: Vec3,
    pub rotation: Quat,
    /// The shader's numbers as last worked out by `sync`.
    pub u: VolumeHullU,
}

impl VolumeHull {
    pub fn new(fx: &mut Fx, options: VolumeHullOptions) -> Self {
        let VolumeHullOptions { hull, medium, .. } = options;
        let max_steps = options.max_steps.max(4);
        let shadow = options.shadow.unwrap_or(!matches!(medium, Medium::Flame | Medium::Void | Medium::Spore));
        let seed = match options.seed {
            Some(seed) => seed,
            None => fx.rand() * 97.0,
        };
        let file = format!("vfx/volume_hull_{}_{}_{max_steps}{}.wesl", hull.name().to_lowercase(), medium.name().to_lowercase(), if shadow { "_shadow" } else { "" });
        let path = format!("embedded://z3d_pack_spellbook/{file}");
        let mut desc = ShapeDesc::new(format!("VolumeHull:{}:{}", hull.name(), medium.name()), unit_hull(hull), path.clone(), FxBlend::Premultiplied);
        desc.code = Some(shader(hull, medium, max_steps, shadow));
        desc.vertex = Some(path);
        desc.inside = true;
        desc.reads_depth = true;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        VolumeHull {
            shape,
            hull,
            medium,
            max_steps,
            shadow_compiled: shadow,
            additive: options.additive,
            fade: 1.0,
            steps: 0,
            shadow_taps: 0,
            seed,
            size: Vec3::ONE,
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            u: VolumeHullU::default(),
        }
    }

    pub fn hull(&self) -> HullShape {
        self.hull
    }

    pub fn medium(&self) -> Medium {
        self.medium
    }

    pub fn max_steps(&self) -> usize {
        self.max_steps
    }

    /// Puts the anchor at `position` (cast space) and turns the hull about the vertical to face
    /// along `direction` (its +z).
    pub fn place(&mut self, position: Vec3, direction: Option<Vec3>) -> &mut Self {
        self.position = position;
        if let Some(direction) = direction {
            let flat = Vec3::new(direction.x, 0.0, direction.z);
            if flat.length_squared() > 1e-8 {
                self.rotation = Quat::from_rotation_y(flat.x.atan2(flat.z));
            }
        }
        self
    }

    /// Sizes the hull in metres (see [`HullShape`]).
    pub fn set_size(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.size = Vec3::new(x.max(1e-3), y.max(1e-3), z.max(1e-3));
        self
    }

    /// 0..1: thins the medium (`sync` multiplies the density by it), and hides the hull at 0.
    pub fn set_fade(&mut self, fx: &mut Fx, k: f32) -> &mut Self {
        self.fade = k.clamp(0.0, 1.0);
        fx.shapes.get_mut(self.shape).visible = self.visible();
        self
    }

    pub fn visible(&self) -> bool {
        self.fade > 0.002
    }

    /// Works the shader's numbers out from a block of settings, with the spellbook's multipliers
    /// (`fx.g`), and gives them to the shape. Call it every frame the hull shows.
    pub fn sync(&mut self, fx: &mut Fx, c: &HullBlock) -> &mut Self {
        let g = fx.g;
        // (The reference's `global.volumeQuality` is 1 when absent, as here.)
        let quality = 1.0;
        self.steps = ((c.steps * quality).round().max(4.0) as usize).min(self.max_steps);
        self.shadow_taps = if self.shadow_compiled { (c.shadow_taps * quality).round().clamp(0.0, 2.0) as usize } else { 0 };
        // Metres a second, so the noise speed belongs to all of them.
        let speed = g.noise_speed;
        self.u = VolumeHullU {
            anchor: self.position,
            size: self.size,
            turn: Vec4::from(self.rotation),
            seed: self.seed,
            steps: self.steps as f32,
            jitter: c.jitter,
            contact: c.contact,
            margin: c.margin,
            round: c.round,
            height_bias: c.height_bias,
            feather: c.feather,
            hollow: c.hollow,
            throat: c.throat,
            // The fade thins the medium.
            density: c.density * self.fade,
            density_curve: c.density_curve,
            softness: c.softness,
            noise_frequency: c.noise_frequency * g.noise_frequency,
            noise_strength: c.noise_strength * g.noise_strength * g.turbulence,
            noise_warp: c.noise_warp * g.turbulence,
            octaves: c.octaves,
            detail: c.detail,
            flow: Vec3::new(c.flow_x, c.flow_y, c.flow_z) * speed,
            jet: c.jet * speed,
            rise: c.rise * speed,
            swirl: c.swirl * speed,
            flatten: c.flatten,
            absorption: c.absorption,
            scatter: c.scatter,
            ambient: c.ambient,
            anisotropy: c.anisotropy,
            emission: c.emission * g.glow,
            emission_curve: c.emission_curve,
            shadow_taps: self.shadow_taps as f32,
            shadow_strength: c.shadow_strength,
            shadow_length: c.shadow_length,
            opacity: c.opacity * g.opacity,
            boil_rate: c.boil_rate * speed,
            boil_scale: c.boil_scale,
            boil_size: c.boil_size,
            boil_pop: c.boil_pop,
            boil_warp: c.boil_warp,
            boil_depth: c.boil_depth,
            boil_flash: c.boil_flash * g.glow,
            speck_density: c.speck_density,
            speck_scale: c.speck_scale,
            speck_size: c.speck_size,
            speck_glow: c.speck_glow * g.glow,
            void_bite: c.void_bite,
            color_core: c.color_core,
            color_mid: c.color_mid,
            color_edge: c.color_edge,
            color_deep: c.color_deep,
            color_light: c.color_light,
            color_event: c.color_event,
            color_speck: c.color_speck,
            global_glow: g.glow,
            shader_intensity: g.shader_intensity,
            additive: if self.additive { 1.0 } else { 0.0 },
        };
        self.write(fx);
        self
    }

    /// Gives the shape `u` as it is now, with the hull's place, turn and size: for a spell that
    /// changed some of `u` after `sync`.
    pub fn write(&mut self, fx: &mut Fx) {
        self.u.anchor = self.position;
        self.u.size = self.size;
        self.u.turn = Vec4::from(self.rotation);
        let shape = fx.shapes.get_mut(self.shape);
        shape.visible = self.visible();
        // (The shader places it by `anchor`; this is where it sorts among transparent things.)
        shape.transform.translation = self.position;
        self.u.set(shape);
    }

    /// The steps marched last frame, and the shadow taps taken.
    pub fn steps(&self) -> usize {
        self.steps
    }

    pub fn shadow_taps(&self) -> usize {
        self.shadow_taps
    }

    /// The field samples a frame this hull costs when it covers so many pixels (compare the
    /// scene's total with [`VOLUME_SAMPLE_BUDGET`]).
    pub fn cost(&self, covered_pixels: f32) -> f32 {
        covered_pixels * self.steps as f32 * (1 + self.shadow_taps) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings;

    const HULLS: [HullShape; 5] = [HullShape::Box, HullShape::Cylinder, HullShape::Cone, HullShape::Dome, HullShape::Sphere];
    const MEDIA: [Medium; 8] = [Medium::Flame, Medium::Smoke, Medium::Ash, Medium::Spore, Medium::Sand, Medium::Mist, Medium::GasBoil, Medium::Void];

    #[test]
    fn volume_hull_combinations_each_get_their_own_shader() {
        let written = &VolumeHullU::layout().names;
        for hull in HULLS {
            for medium in MEDIA {
                for shadow in [false, true] {
                    let code = shader(hull, medium, 40, shadow);
                    assert!(!code.lines().any(|l| l.trim_start().starts_with("//#")), "{hull:?} {medium:?}");
                    assert!(code.contains("const VH_MAX_STEPS: i32 = 40;"));
                    // One hull's code and one medium's.
                    assert_eq!(code.matches("vh_clip_quadric(").count() - 1, if hull == HullShape::Box { 0 } else { 1 }, "{hull:?}");
                    assert_eq!(code.contains("fn vh_boil_field("), medium == Medium::GasBoil);
                    assert_eq!(code.contains("vh_medium_density(lp + light_l"), shadow);
                    assert_eq!(code.matches("vh_speck(").count() - 1, usize::from(matches!(medium, Medium::Ash | Medium::Spore | Medium::Void)), "{medium:?}");
                }
            }
        }
        // Every number the shader reads is one `sync` writes.
        let source: String = SOURCE.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
        let mut rest = source.as_str();
        while let Some(at) = rest.find("u_") {
            let fresh = at == 0 || !rest.as_bytes()[at - 1].is_ascii_alphanumeric() && rest.as_bytes()[at - 1] != b'_';
            let tail = &rest[at + 2..];
            let end = tail.find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')).unwrap_or(tail.len());
            if fresh && tail[end..].starts_with('(') {
                assert!(written.contains(&&tail[..end]), "the shader reads u_{}, which isn't written", &tail[..end]);
            }
            rest = &tail[end..];
        }
    }

    #[test]
    fn volume_hull_blocks_read_every_spell_prefix() {
        // Each prefix against the spell that uses it: its 53 settings are there by name.
        let night = hull_block!(settings::Nightfall::default(), night);
        assert_eq!(night.steps, 0.0);
        let _ = hull_block!(settings::Plaguebloom::default(), gas);
        let _ = hull_block!(settings::Sanguinepact::default(), mist);
        let _ = hull_block!(settings::Hourglass::default(), sand);
        let _ = hull_block!(settings::Hourglass::default(), dune);
        let _ = hull_block!(settings::Petrify::default(), sand);
        let _ = hull_block!(settings::Dragonbreath::default(), flame);
        let _ = hull_block!(settings::Firewalk::default(), pyre);
        let _ = hull_block!(settings::Pyroclasm::default(), ash);
        let _ = hull_block!(settings::Wildfire::default(), pall);
        let _ = hull_block!(settings::Quench::default(), steam);
        let _ = hull_block!(settings::Sheetlightning::default(), cloud);
        let _ = hull_block!(settings::Bloomburst::default(), pollen);
        let _ = hull_block!(settings::Sporefall::default(), spore);
    }

    #[test]
    fn volume_hull_defaults_are_a_mediums_own_over_the_neutral_ones() {
        let void = volume_hull_defaults(Medium::Void);
        assert_eq!((void.steps, void.void_bite, void.jitter, void.margin), (30.0, 1.1, 1.0, 0.18));
        assert_eq!(volume_hull_defaults(Medium::Mist).octaves, 2.0);
        assert_eq!(volume_hull_defaults(Medium::Ash).flow_y, -0.4);
    }
}
