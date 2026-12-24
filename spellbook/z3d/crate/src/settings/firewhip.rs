//! Ashen Lash's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `firewhip.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Firewhip {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub wind_up: f32,
    pub wind_up_reach: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub tip_height: f32,
    pub fall_height: f32,
    pub fall_time: f32,
    pub fall_curve: f32,
    pub lash_radius: f32,
    pub lash_radius_near: f32,
    pub lash_radius_curve: f32,
    pub lash_flare: f32,
    pub lash_flare_width: f32,
    pub lash_throb: f32,
    pub lash_throb_scale: f32,
    pub lash_throb_speed: f32,
    pub lash_wander: f32,
    pub lash_wander_scale: f32,
    pub lash_wander_speed: f32,
    pub lash_ripple: f32,
    pub lash_ripple_bands: f32,
    pub lash_ripple_scale: f32,
    pub lash_ripple_speed: f32,
    pub lash_streak: f32,
    pub lash_streak_sharp: f32,
    pub lash_streak_scale: f32,
    pub lash_streak_bands: f32,
    pub lash_streak_glow: f32,
    pub lash_flow_speed: f32,
    pub lash_bands: f32,
    pub lash_band_sharp: f32,
    pub lash_band_depth: f32,
    pub lash_band_speed: f32,
    pub lash_core_width: f32,
    pub lash_core_fill: f32,
    pub lash_core_sharp: f32,
    pub lash_edge_power: f32,
    pub lash_sheath_width: f32,
    pub lash_sheath_rim: f32,
    pub lash_sheath_fill: f32,
    pub lash_sheath_opacity: f32,
    pub lash_halo_width: f32,
    pub lash_halo_rim: f32,
    pub lash_halo_opacity: f32,
    pub lash_muzzle_glow: f32,
    pub lash_muzzle_length: f32,
    pub lash_tip_glow: f32,
    pub lash_tip_length: f32,
    pub lash_wave_rate: f32,
    pub lash_wave_width: f32,
    pub lash_wave_amp: f32,
    pub lash_wave_gain: f32,
    pub lash_wave_curve: f32,
    pub lash_wave_roll: f32,
    pub lash_sag: f32,
    pub lash_crack_ratio: f32,
    pub lash_throat: f32,
    pub lash_skirt_flare: f32,
    pub lash_skirt_height: f32,
    pub lash_skirt_curve: f32,
    pub lash_mouth_flare: f32,
    pub lash_mouth_start: f32,
    pub lash_mouth_curve: f32,
    pub lash_spin: f32,
    pub lash_spin_twist: f32,
    pub lash_sway: f32,
    pub lash_sway_scale: f32,
    pub lash_sway_speed: f32,
    pub lash_sway_curve: f32,
    pub lash_tip_taper: f32,
    pub lash_meander: f32,
    pub lash_meander_turns: f32,
    pub lash_recoil_amp: f32,
    pub lash_recoil_freq: f32,
    pub lash_recoil_damp: f32,
    pub lash_recoil_sway: f32,
    pub lash_arc_height: f32,
    pub lash_arc_lateral: f32,
    pub lash_arc_bias: f32,
    pub lash_arc_curve: f32,
    pub lash_opacity: f32,
    pub lash_glow: f32,
    pub lash_soft_fade: f32,
    pub lash_color_core: Vec3,
    pub lash_color_inner: Vec3,
    pub lash_color_outer: Vec3,
    pub lash_color_halo: Vec3,
    pub crack_radius: f32,
    pub crack_radius_end: f32,
    pub crack_expand: f32,
    pub crack_height: f32,
    pub crack_span: f32,
    pub crack_lift: f32,
    pub crack_displace: f32,
    pub crack_noise_scale: f32,
    pub crack_noise_speed: f32,
    pub crack_turbulence: f32,
    pub crack_fill: f32,
    pub crack_rim: f32,
    pub crack_rim_power: f32,
    pub crack_seal: f32,
    pub crack_seal_width: f32,
    pub crack_edge: f32,
    pub crack_edge_width: f32,
    pub crack_cone_curve: f32,
    pub crack_dissolve: f32,
    pub crack_rings: f32,
    pub crack_spacing: f32,
    pub crack_ring_speed: f32,
    pub crack_ring_thickness: f32,
    pub crack_ring_sharp: f32,
    pub crack_reflect: f32,
    pub crack_standing: f32,
    pub crack_swell: f32,
    pub crack_corona_reach: f32,
    pub crack_corona: f32,
    pub crack_corona_length: f32,
    pub crack_corona_scale: f32,
    pub crack_corona_warp: f32,
    pub crack_corona_speed: f32,
    pub crack_corona_sharp: f32,
    pub crack_granule: f32,
    pub crack_granule_scale: f32,
    pub crack_rim_width: f32,
    pub crack_opacity: f32,
    pub crack_glow: f32,
    pub crack_soft_fade: f32,
    pub crack_color_body: Vec3,
    pub crack_color_rim: Vec3,
    pub crack_color_edge: Vec3,
    pub crack_color_corona: Vec3,
    pub crack_life: f32,
    pub crack_shake: f32,
    pub crack_shake_time: f32,
    pub crack_flash: f32,
    pub crack_light: f32,
    pub crack_sparks: f32,
    pub crack_ash_burst: f32,
    pub crack_burst_size: f32,
    pub crack_burst_intensity: f32,
    pub color_crack_burst_a: Vec3,
    pub color_crack_burst_b: Vec3,
    pub color_crack_burst_c: Vec3,
    pub color_crack_flash: Vec3,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub release_sparks: f32,
    pub color_muzzle_a: Vec3,
    pub color_muzzle_b: Vec3,
    pub color_muzzle_c: Vec3,
    pub color_cast_flash: Vec3,
    pub snap_shake: f32,
    pub snap_shake_time: f32,
    pub snap_sparks: f32,
    pub rumble: f32,
    pub ember_rate: f32,
    pub ember_fall_rate: f32,
    pub ember_size: f32,
    pub ember_speed: f32,
    pub ember_spread: f32,
    pub ember_lifetime: f32,
    pub ember_gravity: f32,
    pub ember_stretch: f32,
    pub color_ember_a: Vec3,
    pub color_ember_b: Vec3,
    pub color_ember_c: Vec3,
    pub color_ember_d: Vec3,
    pub ash_rate: f32,
    pub ash_size: f32,
    pub ash_speed: f32,
    pub ash_spread: f32,
    pub ash_lifetime: f32,
    pub ash_gravity: f32,
    pub ash_spin: f32,
    pub ash_turbulence: f32,
    pub color_ash_a: Vec3,
    pub color_ash_b: Vec3,
    pub color_ash_c: Vec3,
    pub color_ash_d: Vec3,
    pub smoke_rate: f32,
    pub smoke_size: f32,
    pub smoke_speed: f32,
    pub smoke_lifetime: f32,
    pub smoke_opacity: f32,
    pub smoke_rise: f32,
    pub color_smoke_a: Vec3,
    pub color_smoke_b: Vec3,
    pub color_smoke_c: Vec3,
    pub color_smoke_d: Vec3,
    pub scorch_rate: f32,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub color_scorch: Vec3,
    pub color_scorch_ember: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
}

impl SpellSettings for Firewhip {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.wind_up.read(t, "windUp");
        self.wind_up_reach.read(t, "windUpReach");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.tip_height.read(t, "tipHeight");
        self.fall_height.read(t, "fallHeight");
        self.fall_time.read(t, "fallTime");
        self.fall_curve.read(t, "fallCurve");
        self.lash_radius.read(t, "lashRadius");
        self.lash_radius_near.read(t, "lashRadiusNear");
        self.lash_radius_curve.read(t, "lashRadiusCurve");
        self.lash_flare.read(t, "lashFlare");
        self.lash_flare_width.read(t, "lashFlareWidth");
        self.lash_throb.read(t, "lashThrob");
        self.lash_throb_scale.read(t, "lashThrobScale");
        self.lash_throb_speed.read(t, "lashThrobSpeed");
        self.lash_wander.read(t, "lashWander");
        self.lash_wander_scale.read(t, "lashWanderScale");
        self.lash_wander_speed.read(t, "lashWanderSpeed");
        self.lash_ripple.read(t, "lashRipple");
        self.lash_ripple_bands.read(t, "lashRippleBands");
        self.lash_ripple_scale.read(t, "lashRippleScale");
        self.lash_ripple_speed.read(t, "lashRippleSpeed");
        self.lash_streak.read(t, "lashStreak");
        self.lash_streak_sharp.read(t, "lashStreakSharp");
        self.lash_streak_scale.read(t, "lashStreakScale");
        self.lash_streak_bands.read(t, "lashStreakBands");
        self.lash_streak_glow.read(t, "lashStreakGlow");
        self.lash_flow_speed.read(t, "lashFlowSpeed");
        self.lash_bands.read(t, "lashBands");
        self.lash_band_sharp.read(t, "lashBandSharp");
        self.lash_band_depth.read(t, "lashBandDepth");
        self.lash_band_speed.read(t, "lashBandSpeed");
        self.lash_core_width.read(t, "lashCoreWidth");
        self.lash_core_fill.read(t, "lashCoreFill");
        self.lash_core_sharp.read(t, "lashCoreSharp");
        self.lash_edge_power.read(t, "lashEdgePower");
        self.lash_sheath_width.read(t, "lashSheathWidth");
        self.lash_sheath_rim.read(t, "lashSheathRim");
        self.lash_sheath_fill.read(t, "lashSheathFill");
        self.lash_sheath_opacity.read(t, "lashSheathOpacity");
        self.lash_halo_width.read(t, "lashHaloWidth");
        self.lash_halo_rim.read(t, "lashHaloRim");
        self.lash_halo_opacity.read(t, "lashHaloOpacity");
        self.lash_muzzle_glow.read(t, "lashMuzzleGlow");
        self.lash_muzzle_length.read(t, "lashMuzzleLength");
        self.lash_tip_glow.read(t, "lashTipGlow");
        self.lash_tip_length.read(t, "lashTipLength");
        self.lash_wave_rate.read(t, "lashWaveRate");
        self.lash_wave_width.read(t, "lashWaveWidth");
        self.lash_wave_amp.read(t, "lashWaveAmp");
        self.lash_wave_gain.read(t, "lashWaveGain");
        self.lash_wave_curve.read(t, "lashWaveCurve");
        self.lash_wave_roll.read(t, "lashWaveRoll");
        self.lash_sag.read(t, "lashSag");
        self.lash_crack_ratio.read(t, "lashCrackRatio");
        self.lash_throat.read(t, "lashThroat");
        self.lash_skirt_flare.read(t, "lashSkirtFlare");
        self.lash_skirt_height.read(t, "lashSkirtHeight");
        self.lash_skirt_curve.read(t, "lashSkirtCurve");
        self.lash_mouth_flare.read(t, "lashMouthFlare");
        self.lash_mouth_start.read(t, "lashMouthStart");
        self.lash_mouth_curve.read(t, "lashMouthCurve");
        self.lash_spin.read(t, "lashSpin");
        self.lash_spin_twist.read(t, "lashSpinTwist");
        self.lash_sway.read(t, "lashSway");
        self.lash_sway_scale.read(t, "lashSwayScale");
        self.lash_sway_speed.read(t, "lashSwaySpeed");
        self.lash_sway_curve.read(t, "lashSwayCurve");
        self.lash_tip_taper.read(t, "lashTipTaper");
        self.lash_meander.read(t, "lashMeander");
        self.lash_meander_turns.read(t, "lashMeanderTurns");
        self.lash_recoil_amp.read(t, "lashRecoilAmp");
        self.lash_recoil_freq.read(t, "lashRecoilFreq");
        self.lash_recoil_damp.read(t, "lashRecoilDamp");
        self.lash_recoil_sway.read(t, "lashRecoilSway");
        self.lash_arc_height.read(t, "lashArcHeight");
        self.lash_arc_lateral.read(t, "lashArcLateral");
        self.lash_arc_bias.read(t, "lashArcBias");
        self.lash_arc_curve.read(t, "lashArcCurve");
        self.lash_opacity.read(t, "lashOpacity");
        self.lash_glow.read(t, "lashGlow");
        self.lash_soft_fade.read(t, "lashSoftFade");
        self.lash_color_core.read(t, "lashColorCore");
        self.lash_color_inner.read(t, "lashColorInner");
        self.lash_color_outer.read(t, "lashColorOuter");
        self.lash_color_halo.read(t, "lashColorHalo");
        self.crack_radius.read(t, "crackRadius");
        self.crack_radius_end.read(t, "crackRadiusEnd");
        self.crack_expand.read(t, "crackExpand");
        self.crack_height.read(t, "crackHeight");
        self.crack_span.read(t, "crackSpan");
        self.crack_lift.read(t, "crackLift");
        self.crack_displace.read(t, "crackDisplace");
        self.crack_noise_scale.read(t, "crackNoiseScale");
        self.crack_noise_speed.read(t, "crackNoiseSpeed");
        self.crack_turbulence.read(t, "crackTurbulence");
        self.crack_fill.read(t, "crackFill");
        self.crack_rim.read(t, "crackRim");
        self.crack_rim_power.read(t, "crackRimPower");
        self.crack_seal.read(t, "crackSeal");
        self.crack_seal_width.read(t, "crackSealWidth");
        self.crack_edge.read(t, "crackEdge");
        self.crack_edge_width.read(t, "crackEdgeWidth");
        self.crack_cone_curve.read(t, "crackConeCurve");
        self.crack_dissolve.read(t, "crackDissolve");
        self.crack_rings.read(t, "crackRings");
        self.crack_spacing.read(t, "crackSpacing");
        self.crack_ring_speed.read(t, "crackRingSpeed");
        self.crack_ring_thickness.read(t, "crackRingThickness");
        self.crack_ring_sharp.read(t, "crackRingSharp");
        self.crack_reflect.read(t, "crackReflect");
        self.crack_standing.read(t, "crackStanding");
        self.crack_swell.read(t, "crackSwell");
        self.crack_corona_reach.read(t, "crackCoronaReach");
        self.crack_corona.read(t, "crackCorona");
        self.crack_corona_length.read(t, "crackCoronaLength");
        self.crack_corona_scale.read(t, "crackCoronaScale");
        self.crack_corona_warp.read(t, "crackCoronaWarp");
        self.crack_corona_speed.read(t, "crackCoronaSpeed");
        self.crack_corona_sharp.read(t, "crackCoronaSharp");
        self.crack_granule.read(t, "crackGranule");
        self.crack_granule_scale.read(t, "crackGranuleScale");
        self.crack_rim_width.read(t, "crackRimWidth");
        self.crack_opacity.read(t, "crackOpacity");
        self.crack_glow.read(t, "crackGlow");
        self.crack_soft_fade.read(t, "crackSoftFade");
        self.crack_color_body.read(t, "crackColorBody");
        self.crack_color_rim.read(t, "crackColorRim");
        self.crack_color_edge.read(t, "crackColorEdge");
        self.crack_color_corona.read(t, "crackColorCorona");
        self.crack_life.read(t, "crackLife");
        self.crack_shake.read(t, "crackShake");
        self.crack_shake_time.read(t, "crackShakeTime");
        self.crack_flash.read(t, "crackFlash");
        self.crack_light.read(t, "crackLight");
        self.crack_sparks.read(t, "crackSparks");
        self.crack_ash_burst.read(t, "crackAshBurst");
        self.crack_burst_size.read(t, "crackBurstSize");
        self.crack_burst_intensity.read(t, "crackBurstIntensity");
        self.color_crack_burst_a.read(t, "colorCrackBurstA");
        self.color_crack_burst_b.read(t, "colorCrackBurstB");
        self.color_crack_burst_c.read(t, "colorCrackBurstC");
        self.color_crack_flash.read(t, "colorCrackFlash");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.release_sparks.read(t, "releaseSparks");
        self.color_muzzle_a.read(t, "colorMuzzleA");
        self.color_muzzle_b.read(t, "colorMuzzleB");
        self.color_muzzle_c.read(t, "colorMuzzleC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.snap_shake.read(t, "snapShake");
        self.snap_shake_time.read(t, "snapShakeTime");
        self.snap_sparks.read(t, "snapSparks");
        self.rumble.read(t, "rumble");
        self.ember_rate.read(t, "emberRate");
        self.ember_fall_rate.read(t, "emberFallRate");
        self.ember_size.read(t, "emberSize");
        self.ember_speed.read(t, "emberSpeed");
        self.ember_spread.read(t, "emberSpread");
        self.ember_lifetime.read(t, "emberLifetime");
        self.ember_gravity.read(t, "emberGravity");
        self.ember_stretch.read(t, "emberStretch");
        self.color_ember_a.read(t, "colorEmberA");
        self.color_ember_b.read(t, "colorEmberB");
        self.color_ember_c.read(t, "colorEmberC");
        self.color_ember_d.read(t, "colorEmberD");
        self.ash_rate.read(t, "ashRate");
        self.ash_size.read(t, "ashSize");
        self.ash_speed.read(t, "ashSpeed");
        self.ash_spread.read(t, "ashSpread");
        self.ash_lifetime.read(t, "ashLifetime");
        self.ash_gravity.read(t, "ashGravity");
        self.ash_spin.read(t, "ashSpin");
        self.ash_turbulence.read(t, "ashTurbulence");
        self.color_ash_a.read(t, "colorAshA");
        self.color_ash_b.read(t, "colorAshB");
        self.color_ash_c.read(t, "colorAshC");
        self.color_ash_d.read(t, "colorAshD");
        self.smoke_rate.read(t, "smokeRate");
        self.smoke_size.read(t, "smokeSize");
        self.smoke_speed.read(t, "smokeSpeed");
        self.smoke_lifetime.read(t, "smokeLifetime");
        self.smoke_opacity.read(t, "smokeOpacity");
        self.smoke_rise.read(t, "smokeRise");
        self.color_smoke_a.read(t, "colorSmokeA");
        self.color_smoke_b.read(t, "colorSmokeB");
        self.color_smoke_c.read(t, "colorSmokeC");
        self.color_smoke_d.read(t, "colorSmokeD");
        self.scorch_rate.read(t, "scorchRate");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.color_scorch.read(t, "colorScorch");
        self.color_scorch_ember.read(t, "colorScorchEmber");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_flicker.read(t, "lightFlicker");
        self.light_flicker_speed.read(t, "lightFlickerSpeed");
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
