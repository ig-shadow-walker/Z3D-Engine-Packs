//! Entropy Wave's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `entropy.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Entropy {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_forward: f32,
    pub hand_height: f32,
    pub spread_time: f32,
    pub hold_time: f32,
    pub retreat_time: f32,
    pub restore_hold: f32,
    pub field_spread: f32,
    pub field_edge: f32,
    pub field_amount: f32,
    pub field_grain: f32,
    pub spread_curve: f32,
    pub retreat_curve: f32,
    pub retreat_trail: f32,
    pub seed_reach: f32,
    pub wear_rust: f32,
    pub wear_dust: f32,
    pub wear_moss: f32,
    pub wear_pit: f32,
    pub wear_bleach: f32,
    pub rust_onset: f32,
    pub dust_onset: f32,
    pub moss_onset: f32,
    pub pit_onset: f32,
    pub bleach_onset: f32,
    pub color_rust: Vec3,
    pub color_dust: Vec3,
    pub color_moss: Vec3,
    pub front_strength: f32,
    pub front_thickness: f32,
    pub front_compression: f32,
    pub front_rarefaction: f32,
    pub front_rings: f32,
    pub front_ring_gap: f32,
    pub front_ring_decay: f32,
    pub front_window: f32,
    pub front_max_offset: f32,
    pub front_opacity: f32,
    pub front_falloff: f32,
    pub front_lift: f32,
    pub front_depth_reject: f32,
    pub front_depth_fade: f32,
    pub front_perspective: f32,
    pub front_perspective_ref: f32,
    pub age_bias: f32,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_opacity: f32,
    pub mote_turbulence: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub flake_rate: f32,
    pub flake_size: f32,
    pub flake_speed: f32,
    pub flake_lifetime: f32,
    pub flake_gravity: f32,
    pub flake_spin: f32,
    pub color_flake_a: Vec3,
    pub color_flake_b: Vec3,
    pub color_flake_c: Vec3,
    pub color_flake_d: Vec3,
    pub spore_rate: f32,
    pub spore_size: f32,
    pub spore_speed: f32,
    pub spore_lifetime: f32,
    pub spore_rise: f32,
    pub spore_glow: f32,
    pub spore_turbulence: f32,
    pub color_spore_a: Vec3,
    pub color_spore_b: Vec3,
    pub color_spore_c: Vec3,
    pub color_spore_d: Vec3,
    pub cast_burst_size: f32,
    pub cast_burst_intensity: f32,
    pub cast_flash: f32,
    pub peak_ring_radius: f32,
    pub peak_ring_intensity: f32,
    pub restore_flash: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub color_cast_a: Vec3,
    pub color_cast_b: Vec3,
    pub color_cast_c: Vec3,
    pub color_cast_flash: Vec3,
    pub color_restore_flash: Vec3,
    pub color_ring_a: Vec3,
    pub color_ring_b: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_drain: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Entropy {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_forward.read(t, "handForward");
        self.hand_height.read(t, "handHeight");
        self.spread_time.read(t, "spreadTime");
        self.hold_time.read(t, "holdTime");
        self.retreat_time.read(t, "retreatTime");
        self.restore_hold.read(t, "restoreHold");
        self.field_spread.read(t, "fieldSpread");
        self.field_edge.read(t, "fieldEdge");
        self.field_amount.read(t, "fieldAmount");
        self.field_grain.read(t, "fieldGrain");
        self.spread_curve.read(t, "spreadCurve");
        self.retreat_curve.read(t, "retreatCurve");
        self.retreat_trail.read(t, "retreatTrail");
        self.seed_reach.read(t, "seedReach");
        self.wear_rust.read(t, "wearRust");
        self.wear_dust.read(t, "wearDust");
        self.wear_moss.read(t, "wearMoss");
        self.wear_pit.read(t, "wearPit");
        self.wear_bleach.read(t, "wearBleach");
        self.rust_onset.read(t, "rustOnset");
        self.dust_onset.read(t, "dustOnset");
        self.moss_onset.read(t, "mossOnset");
        self.pit_onset.read(t, "pitOnset");
        self.bleach_onset.read(t, "bleachOnset");
        self.color_rust.read(t, "colorRust");
        self.color_dust.read(t, "colorDust");
        self.color_moss.read(t, "colorMoss");
        self.front_strength.read(t, "frontStrength");
        self.front_thickness.read(t, "frontThickness");
        self.front_compression.read(t, "frontCompression");
        self.front_rarefaction.read(t, "frontRarefaction");
        self.front_rings.read(t, "frontRings");
        self.front_ring_gap.read(t, "frontRingGap");
        self.front_ring_decay.read(t, "frontRingDecay");
        self.front_window.read(t, "frontWindow");
        self.front_max_offset.read(t, "frontMaxOffset");
        self.front_opacity.read(t, "frontOpacity");
        self.front_falloff.read(t, "frontFalloff");
        self.front_lift.read(t, "frontLift");
        self.front_depth_reject.read(t, "frontDepthReject");
        self.front_depth_fade.read(t, "frontDepthFade");
        self.front_perspective.read(t, "frontPerspective");
        self.front_perspective_ref.read(t, "frontPerspectiveRef");
        self.age_bias.read(t, "ageBias");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_opacity.read(t, "moteOpacity");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.flake_rate.read(t, "flakeRate");
        self.flake_size.read(t, "flakeSize");
        self.flake_speed.read(t, "flakeSpeed");
        self.flake_lifetime.read(t, "flakeLifetime");
        self.flake_gravity.read(t, "flakeGravity");
        self.flake_spin.read(t, "flakeSpin");
        self.color_flake_a.read(t, "colorFlakeA");
        self.color_flake_b.read(t, "colorFlakeB");
        self.color_flake_c.read(t, "colorFlakeC");
        self.color_flake_d.read(t, "colorFlakeD");
        self.spore_rate.read(t, "sporeRate");
        self.spore_size.read(t, "sporeSize");
        self.spore_speed.read(t, "sporeSpeed");
        self.spore_lifetime.read(t, "sporeLifetime");
        self.spore_rise.read(t, "sporeRise");
        self.spore_glow.read(t, "sporeGlow");
        self.spore_turbulence.read(t, "sporeTurbulence");
        self.color_spore_a.read(t, "colorSporeA");
        self.color_spore_b.read(t, "colorSporeB");
        self.color_spore_c.read(t, "colorSporeC");
        self.color_spore_d.read(t, "colorSporeD");
        self.cast_burst_size.read(t, "castBurstSize");
        self.cast_burst_intensity.read(t, "castBurstIntensity");
        self.cast_flash.read(t, "castFlash");
        self.peak_ring_radius.read(t, "peakRingRadius");
        self.peak_ring_intensity.read(t, "peakRingIntensity");
        self.restore_flash.read(t, "restoreFlash");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.color_cast_a.read(t, "colorCastA");
        self.color_cast_b.read(t, "colorCastB");
        self.color_cast_c.read(t, "colorCastC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.color_restore_flash.read(t, "colorRestoreFlash");
        self.color_ring_a.read(t, "colorRingA");
        self.color_ring_b.read(t, "colorRingB");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_drain.read(t, "lightDrain");
        self.light_color.read(t, "lightColor");
    }
    fn speed(&self) -> f32 {
        self.speed
    }
    fn range(&self) -> f32 {
        self.range
    }
    fn min_range(&self) -> f32 {
        self.min_range
    }
    fn cooldown(&self) -> f32 {
        self.cooldown
    }
    fn zone_radius(&self) -> f32 {
        self.zone_radius
    }
    fn light_color(&self) -> Vec3 {
        self.light_color
    }
    fn light_intensity(&self) -> f32 {
        self.light_intensity
    }
    fn light_radius(&self) -> f32 {
        self.light_radius
    }
}
