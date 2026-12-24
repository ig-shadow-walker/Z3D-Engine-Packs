//! Tubes (the reference's `vfx/Tube`): a rod of light along a path, drawn three times as a core
//! weighted towards its axis, a sheath weighted towards its silhouette and a wide halo. The path
//! is a chord, a cracking whip, a standing vortex, a growing vine or a bow.
//!
//! A tube reads one block of a spell's settings, named with a prefix (`threadRadius`,
//! `threadGlow`, ...: here `thread_radius`, ...). [`tube_block!`](crate::tube_block) gathers a
//! spell's block; every metre is read from it each frame, so a standing tube follows its
//! settings. The queries (`radius_at`, `point_at`, `tangent_at`, the tip and the crack) mirror the
//! shader's shape, for particles and lights that ride the tube; the axis's slow drift (`wander`)
//! is the one thing they leave out.
//!
//! ```ignore
//! // In a spell's `new`:
//! let thread = Tube::new(fx, TubeOptions { path: TubePath::Straight, prefix: "thread".into(), nodes: 48, sides: 8, render_order: 12.0 });
//! // In `on_spawn`:
//! thread.set_visible(fx, true);
//! // Each frame:
//! thread.sync(fx, &tube_block!(s, thread), &TubeState { origin: Some(from), target: Some(to), side: Some(c.side), progress: c.u, seed, time: c.age, ..default() });
//! // In `on_destroy`:
//! thread.set_visible(fx, false);
//! ```

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::geometry::create_beam_tube_geometry;
use crate::math::{saturate, smoothstep};
use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};

/// The shape of a tube's axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TubePath {
    /// A chord: the beam.
    #[default]
    Straight = 0,
    /// A loop travelling from the handle to the tip.
    Whip = 1,
    /// A vortex profile standing on the floor.
    Funnel = 2,
    /// Grows from its base, tapers to nothing, recoils on a spring.
    Vine = 3,
    /// A bow with an apex that can sit anywhere along it.
    Arc = 4,
}

/// One of a tube's three draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TubeLayer {
    /// The rod, weighted towards its axis.
    Core = 0,
    /// The hollow round it, weighted towards its silhouette.
    Sheath = 1,
    /// The wide bloom, silhouette only.
    Halo = 2,
}

pub const TUBE_PATH_NAMES: [&str; 5] = ["STRAIGHT", "WHIP", "FUNNEL", "VINE", "ARC"];

/// The length a whip's loop eats, per (amplitude² / width).
const WHIP_EATEN: f32 = 0.626_657_07;

/// A settings value that may be missing from a spell's block (the reference's `num` and `str`):
/// a missing number is NaN, and reads as the module's default.
pub trait BlockValue: Copy {
    const UNSET: Self;
    fn or(self, fallback: Self) -> Self;
}

impl BlockValue for f32 {
    const UNSET: Self = f32::NAN;
    fn or(self, fallback: Self) -> Self {
        if self.is_finite() { self } else { fallback }
    }
}

impl BlockValue for Vec3 {
    const UNSET: Self = Vec3::NAN;
    fn or(self, fallback: Self) -> Self {
        if self.is_finite() { self } else { fallback }
    }
}

/// Declares a module's settings block: the struct, `missing()` (every field unset) and `or`
/// (its fields, with another block's where one is unset).
#[macro_export]
macro_rules! settings_block {
    ($(#[$m:meta])* pub struct $name:ident { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $name {
            $($(#[$fm])* pub $f: $t,)*
        }

        impl $name {
            /// Every field unset.
            pub fn missing() -> Self {
                $name { $($f: <$t as $crate::vfx::tube::BlockValue>::UNSET,)* }
            }

            /// Its fields, with `fallback`'s where one is unset.
            pub fn or(&self, fallback: &Self) -> Self {
                $name { $($f: $crate::vfx::tube::BlockValue::or(self.$f, fallback.$f),)* }
            }
        }
    };
}

settings_block! {
    /// One tube's settings (the reference's `TUBE_FIELDS`, without the prefix).
    pub struct TubeBlock {
        // The radius profile (straight, whip and arc).
        /// The half-width at the far end, metres.
        radius: f32,
        /// The half-width at the muzzle, metres.
        radius_near: f32,
        /// Under 1 opens early, over 1 stays thin then opens late.
        radius_curve: f32,
        /// Extra half-width where it lands, times the radius.
        flare: f32,
        /// How much of the far end flares, as a share of the length.
        flare_width: f32,
        /// Breathing, times the radius.
        throb: f32,
        throb_scale: f32,
        throb_speed: f32,

        // The axis.
        /// Smooth drift of the axis, metres.
        wander: f32,
        wander_scale: f32,
        wander_speed: f32,

        // The surface.
        /// Radial break-up of the barrel, times the radius.
        ripple: f32,
        ripple_bands: f32,
        ripple_scale: f32,
        ripple_speed: f32,
        /// Filaments streaming down the surface.
        streak: f32,
        /// 0 a soft wash, 1 hard threads.
        streak_sharp: f32,
        streak_scale: f32,
        streak_bands: f32,
        /// How hard the sheath's filaments burn to the core's colour.
        streak_glow: f32,
        flow_speed: f32,
        /// Rings along the length, cycles per length (0: none).
        bands: f32,
        band_sharp: f32,
        band_depth: f32,
        band_speed: f32,

        // The three layers.
        /// The core's radius, times the profile.
        core_width: f32,
        core_fill: f32,
        core_sharp: f32,
        edge_power: f32,
        sheath_width: f32,
        sheath_rim: f32,
        sheath_fill: f32,
        sheath_opacity: f32,
        halo_width: f32,
        halo_rim: f32,
        halo_opacity: f32,

        // The ends.
        muzzle_glow: f32,
        /// As a share of the length.
        muzzle_length: f32,
        tip_glow: f32,
        tip_length: f32,

        // Whip.
        /// Loops per second from the handle to the tip.
        wave_rate: f32,
        wave_width: f32,
        wave_amp: f32,
        wave_gain: f32,
        wave_curve: f32,
        /// The plane the loop cracks in, radians (0: vertical).
        wave_roll: f32,
        /// How far it hangs under its own weight, metres.
        sag: f32,
        /// Tip speed over wave speed at which the crack fires.
        crack_ratio: f32,

        // Funnel.
        /// The vortex's waist, metres.
        throat: f32,
        skirt_flare: f32,
        skirt_height: f32,
        skirt_curve: f32,
        mouth_flare: f32,
        mouth_start: f32,
        mouth_curve: f32,
        /// Turns per second.
        spin: f32,
        spin_twist: f32,
        /// How far the axis precesses, metres.
        sway: f32,
        sway_scale: f32,
        sway_speed: f32,
        sway_curve: f32,

        // Vine.
        tip_taper: f32,
        /// Helical wander of the stem, metres.
        meander: f32,
        meander_turns: f32,
        /// How far the spring pulls the tip back, as a share.
        recoil_amp: f32,
        recoil_freq: f32,
        recoil_damp: f32,
        recoil_sway: f32,

        // Arc.
        /// The apex's height above the chord, metres.
        arc_height: f32,
        arc_lateral: f32,
        /// Where the apex sits, 0..1 along the chord.
        arc_bias: f32,
        arc_curve: f32,

        // Rendering.
        opacity: f32,
        glow: f32,
        /// Metres of fade against the opaque scene.
        soft_fade: f32,

        // Colours (linear).
        color_core: Vec3,
        color_inner: Vec3,
        color_outer: Vec3,
        color_halo: Vec3,
    }
}

impl TubeBlock {
    /// A path's defaults (the reference's `tubeDefaults`).
    pub fn defaults(path: TubePath) -> TubeBlock {
        let color = |text| hex(text).unwrap_or(Vec3::ONE);
        let base = TubeBlock {
            radius: 0.62,
            radius_near: 0.22,
            radius_curve: 0.7,
            flare: 0.9,
            flare_width: 0.22,
            throb: 0.06,
            throb_scale: 2.4,
            throb_speed: 1.6,
            wander: 0.06,
            wander_scale: 0.9,
            wander_speed: 0.7,
            ripple: 0.12,
            ripple_bands: 1.6,
            ripple_scale: 3.2,
            ripple_speed: 2.4,
            streak: 0.9,
            streak_sharp: 0.45,
            streak_scale: 5.5,
            streak_bands: 2.6,
            streak_glow: 1.1,
            flow_speed: 7.0,
            bands: 0.0,
            band_sharp: 2.0,
            band_depth: 0.5,
            band_speed: 0.6,
            core_width: 0.38,
            core_fill: 0.85,
            core_sharp: 1.4,
            edge_power: 2.2,
            sheath_width: 1.0,
            sheath_rim: 0.9,
            sheath_fill: 0.18,
            sheath_opacity: 0.9,
            halo_width: 1.9,
            halo_rim: 3.4,
            halo_opacity: 0.5,
            muzzle_glow: 1.5,
            muzzle_length: 0.1,
            tip_glow: 1.6,
            tip_length: 0.06,
            wave_rate: 1.35,
            wave_width: 0.16,
            wave_amp: 0.3,
            wave_gain: 2.2,
            wave_curve: 1.6,
            wave_roll: 0.0,
            sag: 0.12,
            crack_ratio: 1.0,
            throat: 0.55,
            skirt_flare: 1.6,
            skirt_height: 0.24,
            skirt_curve: 1.7,
            mouth_flare: 2.4,
            mouth_start: 0.55,
            mouth_curve: 1.4,
            spin: 0.9,
            spin_twist: 1.6,
            sway: 0.35,
            sway_scale: 0.5,
            sway_speed: 0.25,
            sway_curve: 1.8,
            tip_taper: 1.3,
            meander: 0.18,
            meander_turns: 1.4,
            recoil_amp: 0.35,
            recoil_freq: 2.6,
            recoil_damp: 3.4,
            recoil_sway: 0.6,
            arc_height: 2.6,
            arc_lateral: 0.0,
            arc_bias: 0.5,
            arc_curve: 1.0,
            opacity: 1.0,
            glow: 2.2,
            soft_fade: 0.6,
            color_core: color("#ffffff"),
            color_inner: color("#d2f5ff"),
            color_outer: color("#4ac7ff"),
            color_halo: color("#0d33d9"),
        };
        match path {
            TubePath::Straight => base,
            TubePath::Whip => TubeBlock { radius: 0.16, radius_near: 0.09, radius_curve: 1.6, flare: 0.0, flare_width: 0.1, wander: 0.02, streak_scale: 9.0, glow: 2.6, tip_glow: 2.4, tip_length: 0.04, ..base },
            TubePath::Funnel => TubeBlock {
                flare: 0.0,
                flare_width: 0.1,
                throb: 0.03,
                wander: 0.05,
                ripple_scale: 2.2,
                streak_scale: 2.6,
                flow_speed: -2.5,
                streak_sharp: 0.6,
                core_width: 0.94,
                core_fill: 0.2,
                sheath_width: 1.0,
                halo_width: 1.22,
                halo_rim: 2.2,
                glow: 1.2,
                ..base
            },
            TubePath::Vine => TubeBlock {
                radius: 0.22,
                throb: 0.02,
                wander: 0.03,
                ripple: 0.25,
                streak: 0.35,
                bands: 7.0,
                band_depth: 0.45,
                core_width: 0.55,
                core_fill: 0.5,
                halo_width: 1.5,
                halo_rim: 2.6,
                glow: 1.1,
                ..base
            },
            TubePath::Arc => TubeBlock { flare: 0.3, flare_width: 0.3, ..base },
        }
    }
}

/// One tube's block out of a spell's settings: `tube_block!(s, thread)` reads
/// `s.thread_radius`, `s.thread_glow`, ... `s.thread_color_halo`. The prefixes are the spells'
/// own: thread, jet, funnel, lance, channel, column, lash, vine.
#[macro_export]
macro_rules! tube_block {
    (@make $s:expr, $($field:ident = $key:ident),* $(,)?) => {
        $crate::vfx::tube::TubeBlock { $($field: $s.$key,)* ..$crate::vfx::tube::TubeBlock::missing() }
    };
    ($s:expr, thread) => {
        $crate::tube_block!(@make $s,
            radius = thread_radius, radius_near = thread_radius_near, radius_curve = thread_radius_curve, flare = thread_flare, flare_width =
            thread_flare_width, throb = thread_throb, throb_scale = thread_throb_scale, throb_speed = thread_throb_speed, wander = thread_wander,
            wander_scale = thread_wander_scale, wander_speed = thread_wander_speed, ripple = thread_ripple, ripple_bands = thread_ripple_bands,
            ripple_scale = thread_ripple_scale, ripple_speed = thread_ripple_speed, streak = thread_streak, streak_sharp = thread_streak_sharp,
            streak_scale = thread_streak_scale, streak_bands = thread_streak_bands, streak_glow = thread_streak_glow, flow_speed = thread_flow_speed,
            bands = thread_bands, band_sharp = thread_band_sharp, band_depth = thread_band_depth, band_speed = thread_band_speed, core_width =
            thread_core_width, core_fill = thread_core_fill, core_sharp = thread_core_sharp, edge_power = thread_edge_power, sheath_width =
            thread_sheath_width, sheath_rim = thread_sheath_rim, sheath_fill = thread_sheath_fill, sheath_opacity = thread_sheath_opacity, halo_width
            = thread_halo_width, halo_rim = thread_halo_rim, halo_opacity = thread_halo_opacity, muzzle_glow = thread_muzzle_glow, muzzle_length =
            thread_muzzle_length, tip_glow = thread_tip_glow, tip_length = thread_tip_length, wave_rate = thread_wave_rate, wave_width =
            thread_wave_width, wave_amp = thread_wave_amp, wave_gain = thread_wave_gain, wave_curve = thread_wave_curve, wave_roll = thread_wave_roll,
            sag = thread_sag, crack_ratio = thread_crack_ratio, throat = thread_throat, skirt_flare = thread_skirt_flare, skirt_height =
            thread_skirt_height, skirt_curve = thread_skirt_curve, mouth_flare = thread_mouth_flare, mouth_start = thread_mouth_start, mouth_curve =
            thread_mouth_curve, spin = thread_spin, spin_twist = thread_spin_twist, sway = thread_sway, sway_scale = thread_sway_scale, sway_speed =
            thread_sway_speed, sway_curve = thread_sway_curve, tip_taper = thread_tip_taper, meander = thread_meander, meander_turns =
            thread_meander_turns, recoil_amp = thread_recoil_amp, recoil_freq = thread_recoil_freq, recoil_damp = thread_recoil_damp, recoil_sway =
            thread_recoil_sway, arc_height = thread_arc_height, arc_lateral = thread_arc_lateral, arc_bias = thread_arc_bias, arc_curve =
            thread_arc_curve, opacity = thread_opacity, glow = thread_glow, soft_fade = thread_soft_fade, color_core = thread_color_core, color_inner
            = thread_color_inner, color_outer = thread_color_outer, color_halo = thread_color_halo)
    };
    ($s:expr, jet) => {
        $crate::tube_block!(@make $s,
            radius = jet_radius, radius_near = jet_radius_near, radius_curve = jet_radius_curve, flare = jet_flare, flare_width = jet_flare_width,
            throb = jet_throb, throb_scale = jet_throb_scale, throb_speed = jet_throb_speed, wander = jet_wander, wander_scale = jet_wander_scale,
            wander_speed = jet_wander_speed, ripple = jet_ripple, ripple_bands = jet_ripple_bands, ripple_scale = jet_ripple_scale, ripple_speed =
            jet_ripple_speed, streak = jet_streak, streak_sharp = jet_streak_sharp, streak_scale = jet_streak_scale, streak_bands = jet_streak_bands,
            streak_glow = jet_streak_glow, flow_speed = jet_flow_speed, bands = jet_bands, band_sharp = jet_band_sharp, band_depth = jet_band_depth,
            band_speed = jet_band_speed, core_width = jet_core_width, core_fill = jet_core_fill, core_sharp = jet_core_sharp, edge_power =
            jet_edge_power, sheath_width = jet_sheath_width, sheath_rim = jet_sheath_rim, sheath_fill = jet_sheath_fill, sheath_opacity =
            jet_sheath_opacity, halo_width = jet_halo_width, halo_rim = jet_halo_rim, halo_opacity = jet_halo_opacity, muzzle_glow = jet_muzzle_glow,
            muzzle_length = jet_muzzle_length, tip_glow = jet_tip_glow, tip_length = jet_tip_length, wave_rate = jet_wave_rate, wave_width =
            jet_wave_width, wave_amp = jet_wave_amp, wave_gain = jet_wave_gain, wave_curve = jet_wave_curve, wave_roll = jet_wave_roll, sag = jet_sag,
            crack_ratio = jet_crack_ratio, throat = jet_throat, skirt_flare = jet_skirt_flare, skirt_height = jet_skirt_height, skirt_curve =
            jet_skirt_curve, mouth_flare = jet_mouth_flare, mouth_start = jet_mouth_start, mouth_curve = jet_mouth_curve, spin = jet_spin, spin_twist
            = jet_spin_twist, sway = jet_sway, sway_scale = jet_sway_scale, sway_speed = jet_sway_speed, sway_curve = jet_sway_curve, tip_taper =
            jet_tip_taper, meander = jet_meander, meander_turns = jet_meander_turns, recoil_amp = jet_recoil_amp, recoil_freq = jet_recoil_freq,
            recoil_damp = jet_recoil_damp, recoil_sway = jet_recoil_sway, arc_height = jet_arc_height, arc_lateral = jet_arc_lateral, arc_bias =
            jet_arc_bias, arc_curve = jet_arc_curve, opacity = jet_opacity, glow = jet_glow, soft_fade = jet_soft_fade, color_core = jet_color_core,
            color_inner = jet_color_inner, color_outer = jet_color_outer, color_halo = jet_color_halo)
    };
    ($s:expr, funnel) => {
        $crate::tube_block!(@make $s,
            radius = funnel_radius, radius_near = funnel_radius_near, radius_curve = funnel_radius_curve, flare = funnel_flare, flare_width =
            funnel_flare_width, throb = funnel_throb, throb_scale = funnel_throb_scale, throb_speed = funnel_throb_speed, wander = funnel_wander,
            wander_scale = funnel_wander_scale, wander_speed = funnel_wander_speed, ripple = funnel_ripple, ripple_bands = funnel_ripple_bands,
            ripple_scale = funnel_ripple_scale, ripple_speed = funnel_ripple_speed, streak = funnel_streak, streak_sharp = funnel_streak_sharp,
            streak_scale = funnel_streak_scale, streak_bands = funnel_streak_bands, streak_glow = funnel_streak_glow, flow_speed = funnel_flow_speed,
            bands = funnel_bands, band_sharp = funnel_band_sharp, band_depth = funnel_band_depth, band_speed = funnel_band_speed, core_width =
            funnel_core_width, core_fill = funnel_core_fill, core_sharp = funnel_core_sharp, edge_power = funnel_edge_power, sheath_width =
            funnel_sheath_width, sheath_rim = funnel_sheath_rim, sheath_fill = funnel_sheath_fill, sheath_opacity = funnel_sheath_opacity, halo_width
            = funnel_halo_width, halo_rim = funnel_halo_rim, halo_opacity = funnel_halo_opacity, muzzle_glow = funnel_muzzle_glow, muzzle_length =
            funnel_muzzle_length, tip_glow = funnel_tip_glow, tip_length = funnel_tip_length, wave_rate = funnel_wave_rate, wave_width =
            funnel_wave_width, wave_amp = funnel_wave_amp, wave_gain = funnel_wave_gain, wave_curve = funnel_wave_curve, wave_roll = funnel_wave_roll,
            sag = funnel_sag, crack_ratio = funnel_crack_ratio, throat = funnel_throat, skirt_flare = funnel_skirt_flare, skirt_height =
            funnel_skirt_height, skirt_curve = funnel_skirt_curve, mouth_flare = funnel_mouth_flare, mouth_start = funnel_mouth_start, mouth_curve =
            funnel_mouth_curve, spin = funnel_spin, spin_twist = funnel_spin_twist, sway = funnel_sway, sway_scale = funnel_sway_scale, sway_speed =
            funnel_sway_speed, sway_curve = funnel_sway_curve, tip_taper = funnel_tip_taper, meander = funnel_meander, meander_turns =
            funnel_meander_turns, recoil_amp = funnel_recoil_amp, recoil_freq = funnel_recoil_freq, recoil_damp = funnel_recoil_damp, recoil_sway =
            funnel_recoil_sway, arc_height = funnel_arc_height, arc_lateral = funnel_arc_lateral, arc_bias = funnel_arc_bias, arc_curve =
            funnel_arc_curve, opacity = funnel_opacity, glow = funnel_glow, soft_fade = funnel_soft_fade, color_core = funnel_color_core, color_inner
            = funnel_color_inner, color_outer = funnel_color_outer, color_halo = funnel_color_halo)
    };
    ($s:expr, lance) => {
        $crate::tube_block!(@make $s,
            radius = lance_radius, radius_near = lance_radius_near, radius_curve = lance_radius_curve, flare = lance_flare, flare_width =
            lance_flare_width, throb = lance_throb, throb_scale = lance_throb_scale, throb_speed = lance_throb_speed, wander = lance_wander,
            wander_scale = lance_wander_scale, wander_speed = lance_wander_speed, ripple = lance_ripple, ripple_bands = lance_ripple_bands,
            ripple_scale = lance_ripple_scale, ripple_speed = lance_ripple_speed, streak = lance_streak, streak_sharp = lance_streak_sharp,
            streak_scale = lance_streak_scale, streak_bands = lance_streak_bands, streak_glow = lance_streak_glow, flow_speed = lance_flow_speed,
            bands = lance_bands, band_sharp = lance_band_sharp, band_depth = lance_band_depth, band_speed = lance_band_speed, core_width =
            lance_core_width, core_fill = lance_core_fill, core_sharp = lance_core_sharp, edge_power = lance_edge_power, sheath_width =
            lance_sheath_width, sheath_rim = lance_sheath_rim, sheath_fill = lance_sheath_fill, sheath_opacity = lance_sheath_opacity, halo_width =
            lance_halo_width, halo_rim = lance_halo_rim, halo_opacity = lance_halo_opacity, muzzle_glow = lance_muzzle_glow, muzzle_length =
            lance_muzzle_length, tip_glow = lance_tip_glow, tip_length = lance_tip_length, wave_rate = lance_wave_rate, wave_width = lance_wave_width,
            wave_amp = lance_wave_amp, wave_gain = lance_wave_gain, wave_curve = lance_wave_curve, wave_roll = lance_wave_roll, sag = lance_sag,
            crack_ratio = lance_crack_ratio, throat = lance_throat, skirt_flare = lance_skirt_flare, skirt_height = lance_skirt_height, skirt_curve =
            lance_skirt_curve, mouth_flare = lance_mouth_flare, mouth_start = lance_mouth_start, mouth_curve = lance_mouth_curve, spin = lance_spin,
            spin_twist = lance_spin_twist, sway = lance_sway, sway_scale = lance_sway_scale, sway_speed = lance_sway_speed, sway_curve =
            lance_sway_curve, tip_taper = lance_tip_taper, meander = lance_meander, meander_turns = lance_meander_turns, recoil_amp =
            lance_recoil_amp, recoil_freq = lance_recoil_freq, recoil_damp = lance_recoil_damp, recoil_sway = lance_recoil_sway, arc_height =
            lance_arc_height, arc_lateral = lance_arc_lateral, arc_bias = lance_arc_bias, arc_curve = lance_arc_curve, opacity = lance_opacity, glow =
            lance_glow, soft_fade = lance_soft_fade, color_core = lance_color_core, color_inner = lance_color_inner, color_outer = lance_color_outer,
            color_halo = lance_color_halo)
    };
    ($s:expr, channel) => {
        $crate::tube_block!(@make $s,
            radius = channel_radius, radius_near = channel_radius_near, radius_curve = channel_radius_curve, flare = channel_flare, flare_width =
            channel_flare_width, throb = channel_throb, throb_scale = channel_throb_scale, throb_speed = channel_throb_speed, wander = channel_wander,
            wander_scale = channel_wander_scale, wander_speed = channel_wander_speed, ripple = channel_ripple, ripple_bands = channel_ripple_bands,
            ripple_scale = channel_ripple_scale, ripple_speed = channel_ripple_speed, streak = channel_streak, streak_sharp = channel_streak_sharp,
            streak_scale = channel_streak_scale, streak_bands = channel_streak_bands, streak_glow = channel_streak_glow, flow_speed =
            channel_flow_speed, bands = channel_bands, band_sharp = channel_band_sharp, band_depth = channel_band_depth, band_speed =
            channel_band_speed, core_width = channel_core_width, core_fill = channel_core_fill, core_sharp = channel_core_sharp, edge_power =
            channel_edge_power, sheath_width = channel_sheath_width, sheath_rim = channel_sheath_rim, sheath_fill = channel_sheath_fill,
            sheath_opacity = channel_sheath_opacity, halo_width = channel_halo_width, halo_rim = channel_halo_rim, halo_opacity =
            channel_halo_opacity, muzzle_glow = channel_muzzle_glow, muzzle_length = channel_muzzle_length, tip_glow = channel_tip_glow, tip_length =
            channel_tip_length, wave_rate = channel_wave_rate, wave_width = channel_wave_width, wave_amp = channel_wave_amp, wave_gain =
            channel_wave_gain, wave_curve = channel_wave_curve, wave_roll = channel_wave_roll, sag = channel_sag, crack_ratio = channel_crack_ratio,
            throat = channel_throat, skirt_flare = channel_skirt_flare, skirt_height = channel_skirt_height, skirt_curve = channel_skirt_curve,
            mouth_flare = channel_mouth_flare, mouth_start = channel_mouth_start, mouth_curve = channel_mouth_curve, spin = channel_spin, spin_twist =
            channel_spin_twist, sway = channel_sway, sway_scale = channel_sway_scale, sway_speed = channel_sway_speed, sway_curve =
            channel_sway_curve, tip_taper = channel_tip_taper, meander = channel_meander, meander_turns = channel_meander_turns, recoil_amp =
            channel_recoil_amp, recoil_freq = channel_recoil_freq, recoil_damp = channel_recoil_damp, recoil_sway = channel_recoil_sway, arc_height =
            channel_arc_height, arc_lateral = channel_arc_lateral, arc_bias = channel_arc_bias, arc_curve = channel_arc_curve, opacity =
            channel_opacity, glow = channel_glow, soft_fade = channel_soft_fade, color_core = channel_color_core, color_inner = channel_color_inner,
            color_outer = channel_color_outer, color_halo = channel_color_halo)
    };
    ($s:expr, column) => {
        $crate::tube_block!(@make $s,
            radius = column_radius, radius_near = column_radius_near, radius_curve = column_radius_curve, flare = column_flare, flare_width =
            column_flare_width, throb = column_throb, throb_scale = column_throb_scale, throb_speed = column_throb_speed, wander = column_wander,
            wander_scale = column_wander_scale, wander_speed = column_wander_speed, ripple = column_ripple, ripple_bands = column_ripple_bands,
            ripple_scale = column_ripple_scale, ripple_speed = column_ripple_speed, streak = column_streak, streak_sharp = column_streak_sharp,
            streak_scale = column_streak_scale, streak_bands = column_streak_bands, streak_glow = column_streak_glow, flow_speed = column_flow_speed,
            bands = column_bands, band_sharp = column_band_sharp, band_depth = column_band_depth, band_speed = column_band_speed, core_width =
            column_core_width, core_fill = column_core_fill, core_sharp = column_core_sharp, edge_power = column_edge_power, sheath_width =
            column_sheath_width, sheath_rim = column_sheath_rim, sheath_fill = column_sheath_fill, sheath_opacity = column_sheath_opacity, halo_width
            = column_halo_width, halo_rim = column_halo_rim, halo_opacity = column_halo_opacity, muzzle_glow = column_muzzle_glow, muzzle_length =
            column_muzzle_length, tip_glow = column_tip_glow, tip_length = column_tip_length, wave_rate = column_wave_rate, wave_width =
            column_wave_width, wave_amp = column_wave_amp, wave_gain = column_wave_gain, wave_curve = column_wave_curve, wave_roll = column_wave_roll,
            sag = column_sag, crack_ratio = column_crack_ratio, throat = column_throat, skirt_flare = column_skirt_flare, skirt_height =
            column_skirt_height, skirt_curve = column_skirt_curve, mouth_flare = column_mouth_flare, mouth_start = column_mouth_start, mouth_curve =
            column_mouth_curve, spin = column_spin, spin_twist = column_spin_twist, sway = column_sway, sway_scale = column_sway_scale, sway_speed =
            column_sway_speed, sway_curve = column_sway_curve, tip_taper = column_tip_taper, meander = column_meander, meander_turns =
            column_meander_turns, recoil_amp = column_recoil_amp, recoil_freq = column_recoil_freq, recoil_damp = column_recoil_damp, recoil_sway =
            column_recoil_sway, arc_height = column_arc_height, arc_lateral = column_arc_lateral, arc_bias = column_arc_bias, arc_curve =
            column_arc_curve, opacity = column_opacity, glow = column_glow, soft_fade = column_soft_fade, color_core = column_color_core, color_inner
            = column_color_inner, color_outer = column_color_outer, color_halo = column_color_halo)
    };
    ($s:expr, lash) => {
        $crate::tube_block!(@make $s,
            radius = lash_radius, radius_near = lash_radius_near, radius_curve = lash_radius_curve, flare = lash_flare, flare_width =
            lash_flare_width, throb = lash_throb, throb_scale = lash_throb_scale, throb_speed = lash_throb_speed, wander = lash_wander, wander_scale =
            lash_wander_scale, wander_speed = lash_wander_speed, ripple = lash_ripple, ripple_bands = lash_ripple_bands, ripple_scale =
            lash_ripple_scale, ripple_speed = lash_ripple_speed, streak = lash_streak, streak_sharp = lash_streak_sharp, streak_scale =
            lash_streak_scale, streak_bands = lash_streak_bands, streak_glow = lash_streak_glow, flow_speed = lash_flow_speed, bands = lash_bands,
            band_sharp = lash_band_sharp, band_depth = lash_band_depth, band_speed = lash_band_speed, core_width = lash_core_width, core_fill =
            lash_core_fill, core_sharp = lash_core_sharp, edge_power = lash_edge_power, sheath_width = lash_sheath_width, sheath_rim =
            lash_sheath_rim, sheath_fill = lash_sheath_fill, sheath_opacity = lash_sheath_opacity, halo_width = lash_halo_width, halo_rim =
            lash_halo_rim, halo_opacity = lash_halo_opacity, muzzle_glow = lash_muzzle_glow, muzzle_length = lash_muzzle_length, tip_glow =
            lash_tip_glow, tip_length = lash_tip_length, wave_rate = lash_wave_rate, wave_width = lash_wave_width, wave_amp = lash_wave_amp, wave_gain
            = lash_wave_gain, wave_curve = lash_wave_curve, wave_roll = lash_wave_roll, sag = lash_sag, crack_ratio = lash_crack_ratio, throat =
            lash_throat, skirt_flare = lash_skirt_flare, skirt_height = lash_skirt_height, skirt_curve = lash_skirt_curve, mouth_flare =
            lash_mouth_flare, mouth_start = lash_mouth_start, mouth_curve = lash_mouth_curve, spin = lash_spin, spin_twist = lash_spin_twist, sway =
            lash_sway, sway_scale = lash_sway_scale, sway_speed = lash_sway_speed, sway_curve = lash_sway_curve, tip_taper = lash_tip_taper, meander =
            lash_meander, meander_turns = lash_meander_turns, recoil_amp = lash_recoil_amp, recoil_freq = lash_recoil_freq, recoil_damp =
            lash_recoil_damp, recoil_sway = lash_recoil_sway, arc_height = lash_arc_height, arc_lateral = lash_arc_lateral, arc_bias = lash_arc_bias,
            arc_curve = lash_arc_curve, opacity = lash_opacity, glow = lash_glow, soft_fade = lash_soft_fade, color_core = lash_color_core,
            color_inner = lash_color_inner, color_outer = lash_color_outer, color_halo = lash_color_halo)
    };
    ($s:expr, vine) => {
        $crate::tube_block!(@make $s,
            radius = vine_radius, radius_near = vine_radius_near, radius_curve = vine_radius_curve, flare = vine_flare, flare_width =
            vine_flare_width, throb = vine_throb, throb_scale = vine_throb_scale, throb_speed = vine_throb_speed, wander = vine_wander, wander_scale =
            vine_wander_scale, wander_speed = vine_wander_speed, ripple = vine_ripple, ripple_bands = vine_ripple_bands, ripple_scale =
            vine_ripple_scale, ripple_speed = vine_ripple_speed, streak = vine_streak, streak_sharp = vine_streak_sharp, streak_scale =
            vine_streak_scale, streak_bands = vine_streak_bands, streak_glow = vine_streak_glow, flow_speed = vine_flow_speed, bands = vine_bands,
            band_sharp = vine_band_sharp, band_depth = vine_band_depth, band_speed = vine_band_speed, core_width = vine_core_width, core_fill =
            vine_core_fill, core_sharp = vine_core_sharp, edge_power = vine_edge_power, sheath_width = vine_sheath_width, sheath_rim =
            vine_sheath_rim, sheath_fill = vine_sheath_fill, sheath_opacity = vine_sheath_opacity, halo_width = vine_halo_width, halo_rim =
            vine_halo_rim, halo_opacity = vine_halo_opacity, muzzle_glow = vine_muzzle_glow, muzzle_length = vine_muzzle_length, tip_glow =
            vine_tip_glow, tip_length = vine_tip_length, wave_rate = vine_wave_rate, wave_width = vine_wave_width, wave_amp = vine_wave_amp, wave_gain
            = vine_wave_gain, wave_curve = vine_wave_curve, wave_roll = vine_wave_roll, sag = vine_sag, crack_ratio = vine_crack_ratio, throat =
            vine_throat, skirt_flare = vine_skirt_flare, skirt_height = vine_skirt_height, skirt_curve = vine_skirt_curve, mouth_flare =
            vine_mouth_flare, mouth_start = vine_mouth_start, mouth_curve = vine_mouth_curve, spin = vine_spin, spin_twist = vine_spin_twist, sway =
            vine_sway, sway_scale = vine_sway_scale, sway_speed = vine_sway_speed, sway_curve = vine_sway_curve, tip_taper = vine_tip_taper, meander =
            vine_meander, meander_turns = vine_meander_turns, recoil_amp = vine_recoil_amp, recoil_freq = vine_recoil_freq, recoil_damp =
            vine_recoil_damp, recoil_sway = vine_recoil_sway, arc_height = vine_arc_height, arc_lateral = vine_arc_lateral, arc_bias = vine_arc_bias,
            arc_curve = vine_arc_curve, opacity = vine_opacity, glow = vine_glow, soft_fade = vine_soft_fade, color_core = vine_color_core,
            color_inner = vine_color_inner, color_outer = vine_color_outer, color_halo = vine_color_halo)
    };
}

/// How a tube is made (the reference's constructor options).
#[derive(Clone, Debug)]
pub struct TubeOptions {
    pub path: TubePath,
    /// Its settings' prefix: only names its shapes here ([`tube_block!`](crate::tube_block)
    /// picks the block).
    pub prefix: String,
    /// Rings along its length, and facets round it.
    pub nodes: usize,
    pub sides: usize,
    /// The halo's; the sheath draws one later and the core two.
    pub render_order: f32,
}

impl Default for TubeOptions {
    fn default() -> Self {
        TubeOptions { path: TubePath::Straight, prefix: "tube".into(), nodes: 96, sides: 26, render_order: 11.0 }
    }
}

/// What a spell tells a tube each frame (the reference's `sync` state).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TubeState {
    /// The ends and the cast's side, in cast space (`None`: as they were).
    pub origin: Option<Vec3>,
    pub target: Option<Vec3>,
    pub side: Option<Vec3>,
    /// 0..1 of the column that exists yet.
    pub progress: f32,
    /// Its alpha.
    pub fade: f32,
    /// Its radius: the collapse to a thread.
    pub width_fade: f32,
    /// A roll from the cast.
    pub seed: f32,
    /// Seconds since the path's own beat began.
    pub time: f32,
    /// Vine: the front, 0..1.
    pub grow: f32,
    /// Vine: seconds since the recoil was set off (under 0: not yet).
    pub snap_age: f32,
}

impl Default for TubeState {
    fn default() -> Self {
        TubeState { origin: None, target: None, side: None, progress: 1.0, fade: 1.0, width_fade: 1.0, seed: 0.0, time: 0.0, grow: 1.0, snap_age: -1.0 }
    }
}

/// A whip's crack: `fired` is true for the one frame its tip goes over the crack speed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TubeCrack {
    pub fired: bool,
    pub point: Vec3,
    pub speed: f32,
    /// The clock when it fired.
    pub at: f32,
}

fx_uniforms! {
    pub struct TubeU {
        path: f32,
        layer: f32,
        origin: Vec3,
        target: Vec3,
        side: Vec3,
        seed: f32,
        progress: f32,
        fade: f32,
        width_fade: f32,
        radius: f32,
        radius_near: f32,
        radius_curve: f32,
        radius_scale: f32,
        flare: f32,
        flare_width: f32,
        throb: f32,
        throb_scale: f32,
        throb_speed: f32,
        wander: f32,
        wander_scale: f32,
        wander_speed: f32,
        wave_phase: f32,
        wave_width: f32,
        wave_amp: f32,
        wave_gain: f32,
        wave_curve: f32,
        wave_roll: f32,
        sag: f32,
        throat: f32,
        skirt_flare: f32,
        skirt_height: f32,
        skirt_curve: f32,
        mouth_flare: f32,
        mouth_start: f32,
        mouth_curve: f32,
        spin: f32,
        spin_twist: f32,
        sway: f32,
        sway_scale: f32,
        sway_speed: f32,
        sway_curve: f32,
        grow: f32,
        tip_taper: f32,
        meander: f32,
        meander_turns: f32,
        recoil: f32,
        recoil_sway: f32,
        arc_height: f32,
        arc_lateral: f32,
        arc_bias: f32,
        arc_curve: f32,
        ripple: f32,
        ripple_bands: f32,
        ripple_scale: f32,
        ripple_speed: f32,
        streak: f32,
        streak_sharp: f32,
        streak_scale: f32,
        streak_bands: f32,
        streak_glow: f32,
        flow_speed: f32,
        bands: f32,
        band_sharp: f32,
        band_depth: f32,
        band_speed: f32,
        core_sharp: f32,
        core_fill: f32,
        edge_power: f32,
        sheath_rim: f32,
        sheath_fill: f32,
        halo_rim: f32,
        layer_opacity: f32,
        muzzle_glow: f32,
        muzzle_length: f32,
        tip_glow: f32,
        tip_length: f32,
        opacity: f32,
        glow: f32,
        soft_fade: f32,
        color_core: Vec3,
        color_inner: Vec3,
        color_outer: Vec3,
        color_halo: Vec3,
        global_glow: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// One tube. A spell owns it and feeds it its settings block and its ends each frame.
pub struct Tube {
    pub path: TubePath,
    pub prefix: String,
    /// The halo, the sheath and the core.
    shapes: [ShapeId; 3],
    visible: bool,

    // The frame, worked out once a sync and used by every query.
    origin: Vec3,
    target: Vec3,
    side_ref: Vec3,
    dir: Vec3,
    n1: Vec3,
    n2: Vec3,
    up: Vec3,
    side: Vec3,
    span: f32,

    /// The settings as last read, with the global multipliers on.
    r: TubeBlock,
    grow: f32,
    recoil: f32,
    width_fade: f32,
    wave_phase: f32,
    snap_age: f32,
    seed: f32,
    progress: f32,
    fade: f32,
    /// The clock at the last sync.
    clock: f32,

    /// Where the tip is, in cast space.
    pub tip_point: Vec3,
    /// How fast it moves, metres a second.
    pub tip_speed: f32,
    /// How fast a whip's loop travels, metres a second.
    pub wave_speed: f32,
    pub crack: TubeCrack,
    armed: bool,
    defaults: TubeBlock,
}

impl Tube {
    pub fn new(fx: &mut Fx, options: TubeOptions) -> Self {
        let path = options.path;
        let mesh = create_beam_tube_geometry(options.nodes, options.sides);
        // Additive, so the order only matters to the engine's sorting: halo, sheath, core.
        let shapes = [("halo", 0.0), ("sheath", 1.0), ("core", 2.0)].map(|(name, order)| {
            let mut desc = shape_desc::<TubeU>(format!("Tube:{}:{name}", options.prefix), mesh.clone(), "vfx/tube.wesl", include_str!("tube.wesl"), FxBlend::Add, true);
            desc.reads_depth = true;
            desc.depth_bias = options.render_order + order;
            let id = fx.shapes.add(desc);
            fx.shapes.get_mut(id).visible = false;
            id
        });
        let defaults = TubeBlock::defaults(path);
        Tube {
            path,
            prefix: options.prefix,
            shapes,
            visible: false,
            origin: Vec3::ZERO,
            target: Vec3::ZERO,
            side_ref: Vec3::X,
            dir: Vec3::Z,
            n1: Vec3::X,
            n2: Vec3::Y,
            up: Vec3::Y,
            side: Vec3::X,
            span: 1.0,
            r: TubeBlock::defaults(TubePath::Straight),
            grow: 1.0,
            recoil: 1.0,
            width_fade: 1.0,
            wave_phase: 0.0,
            snap_age: -1.0,
            seed: 0.0,
            progress: 1.0,
            fade: 1.0,
            clock: 0.0,
            tip_point: Vec3::ZERO,
            tip_speed: 0.0,
            wave_speed: 0.0,
            crack: TubeCrack::default(),
            armed: false,
            defaults,
        }
    }

    /// Always three: core, sheath and halo.
    pub fn draw_calls(&self) -> usize {
        3
    }

    /// Its shapes: the halo, the sheath and the core.
    pub fn shapes(&self) -> [ShapeId; 3] {
        self.shapes
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, fx: &mut Fx, on: bool) {
        self.visible = on;
        for id in self.shapes {
            fx.shapes.get_mut(id).visible = on;
        }
    }

    /// Reads the block and the state and feeds the three layers. `block`: the spell's
    /// (`tube_block!(s, prefix)`); a field it lacks reads as the path's default.
    pub fn sync(&mut self, fx: &mut Fx, block: &TubeBlock, state: &TubeState) {
        let g = fx.g;
        let c = block.or(&self.defaults);
        self.clock = fx.time;

        // The cast's own geometry.
        if let Some(v) = state.origin {
            self.origin = v;
        }
        if let Some(v) = state.target {
            self.target = v;
        }
        if let Some(v) = state.side {
            self.side_ref = v;
        }
        self.build_frame();

        let mut r = c;
        r.throb_speed = c.throb_speed * g.animation_speed;
        self.width_fade = state.width_fade;

        r.sway_speed = c.sway_speed * g.animation_speed;

        r.wave_rate = c.wave_rate * g.animation_speed;
        // The loop's position along the whip: it enters at the handle at 0 and leaves the tip
        // at 1.
        self.wave_phase = state.time * r.wave_rate;

        self.grow = saturate(state.grow);
        r.recoil_freq = c.recoil_freq * g.animation_speed;
        self.snap_age = state.snap_age;
        self.r = r;
        self.recoil = self.spring_at(state.snap_age);

        r.ripple = c.ripple * g.noise_strength;
        r.ripple_scale = c.ripple_scale * g.noise_frequency;
        r.ripple_speed = c.ripple_speed * g.noise_speed;
        r.streak_scale = c.streak_scale * g.noise_frequency;
        r.flow_speed = c.flow_speed * g.noise_speed;
        r.band_speed = c.band_speed * g.animation_speed;
        r.spin = c.spin * g.animation_speed;
        // The drift is noise: it answers to the noise sliders and to randomness.
        r.wander = c.wander * g.randomness * g.noise_strength;
        r.wander_scale = c.wander_scale * g.noise_frequency;
        r.wander_speed = c.wander_speed * g.noise_speed;
        r.opacity = c.opacity * g.opacity;
        self.r = r;

        self.seed = state.seed;
        self.progress = if self.path == TubePath::Vine { self.grow } else { state.progress };
        self.fade = state.fade;

        self.measure_tip();

        let (region, power, shard) = fx.hooks.disrupt_uniforms();
        let layers = [TubeLayer::Halo, TubeLayer::Sheath, TubeLayer::Core];
        for (id, layer) in self.shapes.into_iter().zip(layers) {
            // Which of the three radii this layer is, and how hard it is drawn.
            let (radius_scale, layer_opacity, glow) = match layer {
                TubeLayer::Core => (r.core_width, 1.0, r.glow),
                TubeLayer::Sheath => (r.sheath_width, r.sheath_opacity, r.glow),
                TubeLayer::Halo => (r.halo_width, r.halo_opacity, r.glow * 0.8),
            };
            TubeU {
                path: self.path as i32 as f32,
                layer: layer as i32 as f32,
                origin: self.origin,
                target: self.target,
                side: self.side_ref,
                seed: self.seed,
                progress: self.progress,
                fade: self.fade,
                width_fade: self.width_fade,
                radius: r.radius,
                radius_near: r.radius_near,
                radius_curve: r.radius_curve,
                radius_scale,
                flare: r.flare,
                flare_width: r.flare_width,
                throb: r.throb,
                throb_scale: r.throb_scale,
                throb_speed: r.throb_speed,
                wander: r.wander,
                wander_scale: r.wander_scale,
                wander_speed: r.wander_speed,
                wave_phase: self.wave_phase,
                wave_width: r.wave_width,
                wave_amp: r.wave_amp,
                wave_gain: r.wave_gain,
                wave_curve: r.wave_curve,
                wave_roll: r.wave_roll,
                sag: r.sag,
                throat: r.throat,
                skirt_flare: r.skirt_flare,
                skirt_height: r.skirt_height,
                skirt_curve: r.skirt_curve,
                mouth_flare: r.mouth_flare,
                mouth_start: r.mouth_start,
                mouth_curve: r.mouth_curve,
                spin: r.spin,
                spin_twist: r.spin_twist,
                sway: r.sway,
                sway_scale: r.sway_scale,
                sway_speed: r.sway_speed,
                sway_curve: r.sway_curve,
                grow: self.grow,
                tip_taper: r.tip_taper,
                meander: r.meander,
                meander_turns: r.meander_turns,
                recoil: self.recoil,
                recoil_sway: r.recoil_sway,
                arc_height: r.arc_height,
                arc_lateral: r.arc_lateral,
                arc_bias: r.arc_bias,
                arc_curve: r.arc_curve,
                ripple: r.ripple,
                ripple_bands: r.ripple_bands,
                ripple_scale: r.ripple_scale,
                ripple_speed: r.ripple_speed,
                streak: r.streak,
                streak_sharp: r.streak_sharp,
                streak_scale: r.streak_scale,
                streak_bands: r.streak_bands,
                streak_glow: r.streak_glow,
                flow_speed: r.flow_speed,
                bands: r.bands,
                band_sharp: r.band_sharp,
                band_depth: r.band_depth,
                band_speed: r.band_speed,
                core_sharp: r.core_sharp,
                core_fill: r.core_fill,
                edge_power: r.edge_power,
                sheath_rim: r.sheath_rim,
                sheath_fill: r.sheath_fill,
                halo_rim: r.halo_rim,
                layer_opacity,
                muzzle_glow: r.muzzle_glow,
                muzzle_length: r.muzzle_length,
                tip_glow: r.tip_glow,
                tip_length: r.tip_length,
                opacity: r.opacity,
                glow,
                soft_fade: r.soft_fade,
                color_core: r.color_core,
                color_inner: r.color_inner,
                color_outer: r.color_outer,
                color_halo: r.color_halo,
                global_glow: g.glow,
                disrupt_region: region,
                disrupt_power: power,
                disrupt_shard: shard,
            }
            .set(fx.shapes.get_mut(id));
        }
    }

    /// The half-width at `t` along the tube (0..1), metres, before a layer's own width (times
    /// `core_width`, `sheath_width` or `halo_width` for one layer's silhouette).
    pub fn radius_at(&self, t: f32) -> f32 {
        let r = &self.r;
        let u = saturate(t);
        let mut out = match self.path {
            TubePath::Funnel => {
                let skirt = r.skirt_flare * (1.0 - smoothstep(0.0, r.skirt_height.max(1e-3), u)).powf(r.skirt_curve.max(0.05));
                let mouth = r.mouth_flare * smoothstep(r.mouth_start.min(0.99), 1.0, u).powf(r.mouth_curve.max(0.05));
                r.throat + skirt + mouth
            }
            TubePath::Vine => {
                let s = saturate(u / self.grow.max(1e-3));
                r.radius * (1.0 - s).powf(r.tip_taper.max(0.01))
            }
            _ => {
                let out = r.radius_near + (r.radius - r.radius_near) * u.powf(r.radius_curve.max(0.01));
                out * (1.0 + r.flare * smoothstep(1.0 - r.flare_width.max(1e-3), 1.0, u))
            }
        };
        out *= 1.0 + r.throb * ((u * r.throb_scale - self.clock * r.throb_speed) * TAU).sin();
        (out * self.width_fade).max(1e-4)
    }

    /// The point on the mean axis at `t` (0..1), in cast space: the slow drift (`wander`) is the
    /// one thing left out.
    pub fn point_at(&self, t: f32) -> Vec3 {
        self.axis_at(t, self.drive())
    }

    /// The axis's direction at `t`, length 1.
    pub fn tangent_at(&self, t: f32) -> Vec3 {
        let h = 1e-3;
        let drive = self.drive();
        let d = self.axis_at((t + h).clamp(0.0, 1.0), drive) - self.axis_at((t - h).clamp(0.0, 1.0), drive);
        if d.length_squared() > 1e-12 { d.normalize() } else { self.dir }
    }

    /// The chord's length, metres.
    pub fn span(&self) -> f32 {
        self.span
    }

    /// The funnel's radius at its top.
    pub fn mouth_radius(&self) -> f32 {
        self.radius_at(1.0)
    }

    /// The funnel's radius at the floor.
    pub fn skirt_radius(&self) -> f32 {
        self.radius_at(0.0)
    }

    /// Hides it (the reference's `dispose`: the shapes live as long as the spell).
    pub fn dispose(&mut self, fx: &mut Fx) {
        self.set_visible(fx, false);
    }

    /// What drives the path this frame: the whip's loop position, or the vine's recoil age.
    fn drive(&self) -> f32 {
        match self.path {
            TubePath::Whip => self.wave_phase,
            TubePath::Vine => self.snap_age,
            _ => 0.0,
        }
    }

    /// The vine's damped spring: 1 at rest, under 1 hauled back, over 1 overshooting.
    fn spring_at(&self, age: f32) -> f32 {
        if !(age >= 0.0) {
            return 1.0;
        }
        let r = &self.r;
        1.0 - r.recoil_amp * (-r.recoil_damp * age).exp() * (TAU * r.recoil_freq * age).cos()
    }

    fn build_frame(&mut self) {
        let delta = self.target - self.origin;
        self.span = delta.length().max(0.01);
        self.dir = delta / self.span;

        let lat = self.side_ref - self.dir * self.side_ref.dot(self.dir);
        self.n1 = if lat.length_squared() > 1e-8 { lat.normalize() } else { Vec3::Y.cross(self.dir).normalize_or_zero() };
        self.n2 = self.dir.cross(self.n1).normalize_or_zero();

        let up = Vec3::Y - self.dir * self.dir.y;
        self.up = if up.length_squared() > 1e-8 { up.normalize() } else { self.n1 };
        self.side = self.dir.cross(self.up).normalize_or_zero();
    }

    fn axis_at(&self, t: f32, drive: f32) -> Vec3 {
        let r = &self.r;
        let mut axial = t;
        let mut lat = Vec3::ZERO;
        match self.path {
            TubePath::Whip => {
                let w = r.wave_width.max(1e-3);
                let x = (t - drive) / w;
                let lobe = (-x * x).exp();
                let amp = r.wave_amp * (1.0 + (r.wave_gain - 1.0) * saturate(drive).powf(r.wave_curve.max(0.05)));
                axial = t - (WHIP_EATEN * amp * amp) / w * smoothstep(-1.6, 1.6, x);
                lat = (self.up * r.wave_roll.cos() + self.side * r.wave_roll.sin()) * (amp * lobe * self.span);
                lat -= self.up * (r.sag * (saturate(t) * PI).sin());
            }
            TubePath::Funnel => {
                let ang = (self.clock * r.sway_speed + t * r.sway_scale) * TAU + self.seed * 6.283;
                let amount = r.sway * saturate(t).powf(r.sway_curve.max(0.05));
                lat = self.side * (ang.cos() * amount) + self.up * (ang.sin() * amount);
            }
            TubePath::Vine => {
                // `drive` is the recoil's age here, so the tip's speed can be measured by
                // nudging it.
                let recoil = self.spring_at(drive);
                axial = t * recoil;
                let coil = (t * r.meander_turns + self.seed) * TAU;
                lat = self.n1 * (coil.cos() * r.meander * t) + self.n2 * (coil.sin() * r.meander * t);
                lat += self.side * (r.recoil_sway * (1.0 - recoil) * (saturate(t) * PI).sin());
            }
            TubePath::Arc => {
                let b = r.arc_bias.clamp(0.05, 0.95);
                let k = if t < b { t / b } else { (1.0 - t) / (1.0 - b) };
                let bell = smoothstep(0.0, 1.0, saturate(k)).powf(r.arc_curve.max(0.05));
                lat = self.up * (r.arc_height * bell) + self.side * (r.arc_lateral * bell);
            }
            TubePath::Straight => {}
        }
        self.origin + self.dir * (axial * self.span) + lat
    }

    /// Where the tip is, how fast it moves, and whether a whip's crack fires this frame.
    fn measure_tip(&mut self) {
        let tip_t = if self.path == TubePath::Vine { self.grow } else { 1.0 };
        let drive = self.drive();
        self.tip_point = self.axis_at(tip_t, drive);

        let rate = match self.path {
            TubePath::Whip => self.r.wave_rate,
            // The vine's driver is seconds.
            TubePath::Vine if self.snap_age >= 0.0 => 1.0,
            _ => 0.0,
        };
        if rate == 0.0 {
            self.tip_speed = 0.0;
            self.wave_speed = 0.0;
            self.crack.fired = false;
            self.armed = false;
            return;
        }

        let h = 1e-3;
        let pa = self.axis_at(tip_t, drive - h);
        let pb = self.axis_at(tip_t, drive + h);
        self.tip_speed = pa.distance(pb) / (2.0 * h) * rate;

        // The loop crosses the whole length in one unit of its position.
        self.wave_speed = if self.path == TubePath::Whip { self.span * self.r.wave_rate } else { 0.0 };

        let threshold = self.wave_speed * self.r.crack_ratio.max(0.01);
        let over = self.wave_speed > 0.0 && self.tip_speed >= threshold;
        self.crack.fired = over && !self.armed;
        if self.crack.fired {
            self.crack.point = self.tip_point;
            self.crack.speed = self.tip_speed;
            self.crack.at = self.clock;
        }
        self.armed = over;
    }
}
