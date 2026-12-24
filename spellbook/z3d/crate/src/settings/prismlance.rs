//! Prism Lance's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `prismlance.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Prismlance {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub charge: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub end_height: f32,
    pub charge_stub: f32,
    pub charge_swell: f32,
    pub charge_shake: f32,
    pub prism_at: f32,
    pub prism_height: f32,
    pub prism_radius: f32,
    pub prism_length: f32,
    pub prism_spin: f32,
    pub prism_tilt: f32,
    pub prism_bob: f32,
    pub prism_bob_speed: f32,
    pub prism_swell: f32,
    pub prism_ior: f32,
    pub prism_dispersion: f32,
    pub prism_fresnel_power: f32,
    pub prism_fresnel_scale: f32,
    pub prism_env_intensity: f32,
    pub prism_env_mix: f32,
    pub prism_facet: f32,
    pub prism_facet_scale: f32,
    pub prism_glow: f32,
    pub prism_opacity: f32,
    pub prism_load_glow: f32,
    pub prism_crack_time: f32,
    pub prism_crack_scale: f32,
    pub prism_crack_edge: f32,
    pub prism_crack_glow: f32,
    pub color_prism_body: Vec3,
    pub color_prism_rim: Vec3,
    pub color_prism_fire: Vec3,
    pub color_prism_sky_up: Vec3,
    pub color_prism_sky_down: Vec3,
    pub children: f32,
    pub fan_spread: f32,
    pub fan_dispersion: f32,
    pub fan_bow: f32,
    pub fan_bow_curve: f32,
    pub fan_spin: f32,
    pub fan_wave: f32,
    pub fan_wave_scale: f32,
    pub fan_wave_speed: f32,
    pub fan_width: f32,
    pub fan_width_tip: f32,
    pub fan_core_sharp: f32,
    pub fan_core_width: f32,
    pub fan_halo_falloff: f32,
    pub fan_halo_opacity: f32,
    pub fan_tip_glow: f32,
    pub fan_tip_length: f32,
    pub fan_flicker: f32,
    pub fan_flicker_speed: f32,
    pub fan_glow: f32,
    pub fan_opacity: f32,
    pub fan_soft_fade: f32,
    pub fan_collapse: f32,
    pub color_child1: Vec3,
    pub color_child2: Vec3,
    pub color_child3: Vec3,
    pub color_child4: Vec3,
    pub color_child5: Vec3,
    pub color_child6: Vec3,
    pub color_child7: Vec3,
    pub color_child8: Vec3,
    pub color_fan_core: Vec3,
    pub color_collapse: Vec3,
    pub chip_count: f32,
    pub chip_scatter: f32,
    pub chip_speed: f32,
    pub chip_speed_jitter: f32,
    pub chip_spread: f32,
    pub chip_up_bias: f32,
    pub chip_gravity: f32,
    pub chip_drag: f32,
    pub chip_size: f32,
    pub chip_size_jitter: f32,
    pub chip_shrink: f32,
    pub chip_shrink_power: f32,
    pub chip_spin: f32,
    pub chip_spin_jitter: f32,
    pub chip_lifetime: f32,
    pub chip_floor_spin: f32,
    pub chip_glow: f32,
    pub chip_rim: f32,
    pub chip_rim_power: f32,
    pub chip_opacity: f32,
    pub chip_fade_start: f32,
    pub chip_shade: f32,
    pub chip_ambient: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_edge: Vec3,
    pub color_chip_scene: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub split_sparks: f32,
    pub burst_sparks: f32,
    pub crack_sparks: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_opacity: f32,
    pub burst_dust: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub shock_radius: f32,
    pub color_scorch: Vec3,
    pub color_ember: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_muzzle_a: Vec3,
    pub color_muzzle_b: Vec3,
    pub color_muzzle_c: Vec3,
    pub color_cast_flash: Vec3,
    pub split_size: f32,
    pub split_intensity: f32,
    pub split_flash: f32,
    pub color_split_a: Vec3,
    pub color_split_b: Vec3,
    pub color_split_c: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
    pub lance_radius: f32,
    pub lance_radius_near: f32,
    pub lance_radius_curve: f32,
    pub lance_flare: f32,
    pub lance_flare_width: f32,
    pub lance_throb: f32,
    pub lance_throb_scale: f32,
    pub lance_throb_speed: f32,
    pub lance_wander: f32,
    pub lance_wander_scale: f32,
    pub lance_wander_speed: f32,
    pub lance_ripple: f32,
    pub lance_ripple_bands: f32,
    pub lance_ripple_scale: f32,
    pub lance_ripple_speed: f32,
    pub lance_streak: f32,
    pub lance_streak_sharp: f32,
    pub lance_streak_scale: f32,
    pub lance_streak_bands: f32,
    pub lance_streak_glow: f32,
    pub lance_flow_speed: f32,
    pub lance_bands: f32,
    pub lance_band_sharp: f32,
    pub lance_band_depth: f32,
    pub lance_band_speed: f32,
    pub lance_core_width: f32,
    pub lance_core_fill: f32,
    pub lance_core_sharp: f32,
    pub lance_edge_power: f32,
    pub lance_sheath_width: f32,
    pub lance_sheath_rim: f32,
    pub lance_sheath_fill: f32,
    pub lance_sheath_opacity: f32,
    pub lance_halo_width: f32,
    pub lance_halo_rim: f32,
    pub lance_halo_opacity: f32,
    pub lance_muzzle_glow: f32,
    pub lance_muzzle_length: f32,
    pub lance_tip_glow: f32,
    pub lance_tip_length: f32,
    pub lance_wave_rate: f32,
    pub lance_wave_width: f32,
    pub lance_wave_amp: f32,
    pub lance_wave_gain: f32,
    pub lance_wave_curve: f32,
    pub lance_wave_roll: f32,
    pub lance_sag: f32,
    pub lance_crack_ratio: f32,
    pub lance_throat: f32,
    pub lance_skirt_flare: f32,
    pub lance_skirt_height: f32,
    pub lance_skirt_curve: f32,
    pub lance_mouth_flare: f32,
    pub lance_mouth_start: f32,
    pub lance_mouth_curve: f32,
    pub lance_spin: f32,
    pub lance_spin_twist: f32,
    pub lance_sway: f32,
    pub lance_sway_scale: f32,
    pub lance_sway_speed: f32,
    pub lance_sway_curve: f32,
    pub lance_tip_taper: f32,
    pub lance_meander: f32,
    pub lance_meander_turns: f32,
    pub lance_recoil_amp: f32,
    pub lance_recoil_freq: f32,
    pub lance_recoil_damp: f32,
    pub lance_recoil_sway: f32,
    pub lance_arc_height: f32,
    pub lance_arc_lateral: f32,
    pub lance_arc_bias: f32,
    pub lance_arc_curve: f32,
    pub lance_opacity: f32,
    pub lance_glow: f32,
    pub lance_soft_fade: f32,
    pub lance_color_core: Vec3,
    pub lance_color_inner: Vec3,
    pub lance_color_outer: Vec3,
    pub lance_color_halo: Vec3,
}

impl SpellSettings for Prismlance {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.charge.read(t, "charge");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.end_height.read(t, "endHeight");
        self.charge_stub.read(t, "chargeStub");
        self.charge_swell.read(t, "chargeSwell");
        self.charge_shake.read(t, "chargeShake");
        self.prism_at.read(t, "prismAt");
        self.prism_height.read(t, "prismHeight");
        self.prism_radius.read(t, "prismRadius");
        self.prism_length.read(t, "prismLength");
        self.prism_spin.read(t, "prismSpin");
        self.prism_tilt.read(t, "prismTilt");
        self.prism_bob.read(t, "prismBob");
        self.prism_bob_speed.read(t, "prismBobSpeed");
        self.prism_swell.read(t, "prismSwell");
        self.prism_ior.read(t, "prismIor");
        self.prism_dispersion.read(t, "prismDispersion");
        self.prism_fresnel_power.read(t, "prismFresnelPower");
        self.prism_fresnel_scale.read(t, "prismFresnelScale");
        self.prism_env_intensity.read(t, "prismEnvIntensity");
        self.prism_env_mix.read(t, "prismEnvMix");
        self.prism_facet.read(t, "prismFacet");
        self.prism_facet_scale.read(t, "prismFacetScale");
        self.prism_glow.read(t, "prismGlow");
        self.prism_opacity.read(t, "prismOpacity");
        self.prism_load_glow.read(t, "prismLoadGlow");
        self.prism_crack_time.read(t, "prismCrackTime");
        self.prism_crack_scale.read(t, "prismCrackScale");
        self.prism_crack_edge.read(t, "prismCrackEdge");
        self.prism_crack_glow.read(t, "prismCrackGlow");
        self.color_prism_body.read(t, "colorPrismBody");
        self.color_prism_rim.read(t, "colorPrismRim");
        self.color_prism_fire.read(t, "colorPrismFire");
        self.color_prism_sky_up.read(t, "colorPrismSkyUp");
        self.color_prism_sky_down.read(t, "colorPrismSkyDown");
        self.children.read(t, "children");
        self.fan_spread.read(t, "fanSpread");
        self.fan_dispersion.read(t, "fanDispersion");
        self.fan_bow.read(t, "fanBow");
        self.fan_bow_curve.read(t, "fanBowCurve");
        self.fan_spin.read(t, "fanSpin");
        self.fan_wave.read(t, "fanWave");
        self.fan_wave_scale.read(t, "fanWaveScale");
        self.fan_wave_speed.read(t, "fanWaveSpeed");
        self.fan_width.read(t, "fanWidth");
        self.fan_width_tip.read(t, "fanWidthTip");
        self.fan_core_sharp.read(t, "fanCoreSharp");
        self.fan_core_width.read(t, "fanCoreWidth");
        self.fan_halo_falloff.read(t, "fanHaloFalloff");
        self.fan_halo_opacity.read(t, "fanHaloOpacity");
        self.fan_tip_glow.read(t, "fanTipGlow");
        self.fan_tip_length.read(t, "fanTipLength");
        self.fan_flicker.read(t, "fanFlicker");
        self.fan_flicker_speed.read(t, "fanFlickerSpeed");
        self.fan_glow.read(t, "fanGlow");
        self.fan_opacity.read(t, "fanOpacity");
        self.fan_soft_fade.read(t, "fanSoftFade");
        self.fan_collapse.read(t, "fanCollapse");
        self.color_child1.read(t, "colorChild1");
        self.color_child2.read(t, "colorChild2");
        self.color_child3.read(t, "colorChild3");
        self.color_child4.read(t, "colorChild4");
        self.color_child5.read(t, "colorChild5");
        self.color_child6.read(t, "colorChild6");
        self.color_child7.read(t, "colorChild7");
        self.color_child8.read(t, "colorChild8");
        self.color_fan_core.read(t, "colorFanCore");
        self.color_collapse.read(t, "colorCollapse");
        self.chip_count.read(t, "chipCount");
        self.chip_scatter.read(t, "chipScatter");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_speed_jitter.read(t, "chipSpeedJitter");
        self.chip_spread.read(t, "chipSpread");
        self.chip_up_bias.read(t, "chipUpBias");
        self.chip_gravity.read(t, "chipGravity");
        self.chip_drag.read(t, "chipDrag");
        self.chip_size.read(t, "chipSize");
        self.chip_size_jitter.read(t, "chipSizeJitter");
        self.chip_shrink.read(t, "chipShrink");
        self.chip_shrink_power.read(t, "chipShrinkPower");
        self.chip_spin.read(t, "chipSpin");
        self.chip_spin_jitter.read(t, "chipSpinJitter");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_floor_spin.read(t, "chipFloorSpin");
        self.chip_glow.read(t, "chipGlow");
        self.chip_rim.read(t, "chipRim");
        self.chip_rim_power.read(t, "chipRimPower");
        self.chip_opacity.read(t, "chipOpacity");
        self.chip_fade_start.read(t, "chipFadeStart");
        self.chip_shade.read(t, "chipShade");
        self.chip_ambient.read(t, "chipAmbient");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_edge.read(t, "colorChipEdge");
        self.color_chip_scene.read(t, "colorChipScene");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.split_sparks.read(t, "splitSparks");
        self.burst_sparks.read(t, "burstSparks");
        self.crack_sparks.read(t, "crackSparks");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_opacity.read(t, "dustOpacity");
        self.burst_dust.read(t, "burstDust");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.shock_radius.read(t, "shockRadius");
        self.color_scorch.read(t, "colorScorch");
        self.color_ember.read(t, "colorEmber");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_muzzle_a.read(t, "colorMuzzleA");
        self.color_muzzle_b.read(t, "colorMuzzleB");
        self.color_muzzle_c.read(t, "colorMuzzleC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.split_size.read(t, "splitSize");
        self.split_intensity.read(t, "splitIntensity");
        self.split_flash.read(t, "splitFlash");
        self.color_split_a.read(t, "colorSplitA");
        self.color_split_b.read(t, "colorSplitB");
        self.color_split_c.read(t, "colorSplitC");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_flash.read(t, "colorFlash");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_speed.read(t, "lightPulseSpeed");
        self.lance_radius.read(t, "lanceRadius");
        self.lance_radius_near.read(t, "lanceRadiusNear");
        self.lance_radius_curve.read(t, "lanceRadiusCurve");
        self.lance_flare.read(t, "lanceFlare");
        self.lance_flare_width.read(t, "lanceFlareWidth");
        self.lance_throb.read(t, "lanceThrob");
        self.lance_throb_scale.read(t, "lanceThrobScale");
        self.lance_throb_speed.read(t, "lanceThrobSpeed");
        self.lance_wander.read(t, "lanceWander");
        self.lance_wander_scale.read(t, "lanceWanderScale");
        self.lance_wander_speed.read(t, "lanceWanderSpeed");
        self.lance_ripple.read(t, "lanceRipple");
        self.lance_ripple_bands.read(t, "lanceRippleBands");
        self.lance_ripple_scale.read(t, "lanceRippleScale");
        self.lance_ripple_speed.read(t, "lanceRippleSpeed");
        self.lance_streak.read(t, "lanceStreak");
        self.lance_streak_sharp.read(t, "lanceStreakSharp");
        self.lance_streak_scale.read(t, "lanceStreakScale");
        self.lance_streak_bands.read(t, "lanceStreakBands");
        self.lance_streak_glow.read(t, "lanceStreakGlow");
        self.lance_flow_speed.read(t, "lanceFlowSpeed");
        self.lance_bands.read(t, "lanceBands");
        self.lance_band_sharp.read(t, "lanceBandSharp");
        self.lance_band_depth.read(t, "lanceBandDepth");
        self.lance_band_speed.read(t, "lanceBandSpeed");
        self.lance_core_width.read(t, "lanceCoreWidth");
        self.lance_core_fill.read(t, "lanceCoreFill");
        self.lance_core_sharp.read(t, "lanceCoreSharp");
        self.lance_edge_power.read(t, "lanceEdgePower");
        self.lance_sheath_width.read(t, "lanceSheathWidth");
        self.lance_sheath_rim.read(t, "lanceSheathRim");
        self.lance_sheath_fill.read(t, "lanceSheathFill");
        self.lance_sheath_opacity.read(t, "lanceSheathOpacity");
        self.lance_halo_width.read(t, "lanceHaloWidth");
        self.lance_halo_rim.read(t, "lanceHaloRim");
        self.lance_halo_opacity.read(t, "lanceHaloOpacity");
        self.lance_muzzle_glow.read(t, "lanceMuzzleGlow");
        self.lance_muzzle_length.read(t, "lanceMuzzleLength");
        self.lance_tip_glow.read(t, "lanceTipGlow");
        self.lance_tip_length.read(t, "lanceTipLength");
        self.lance_wave_rate.read(t, "lanceWaveRate");
        self.lance_wave_width.read(t, "lanceWaveWidth");
        self.lance_wave_amp.read(t, "lanceWaveAmp");
        self.lance_wave_gain.read(t, "lanceWaveGain");
        self.lance_wave_curve.read(t, "lanceWaveCurve");
        self.lance_wave_roll.read(t, "lanceWaveRoll");
        self.lance_sag.read(t, "lanceSag");
        self.lance_crack_ratio.read(t, "lanceCrackRatio");
        self.lance_throat.read(t, "lanceThroat");
        self.lance_skirt_flare.read(t, "lanceSkirtFlare");
        self.lance_skirt_height.read(t, "lanceSkirtHeight");
        self.lance_skirt_curve.read(t, "lanceSkirtCurve");
        self.lance_mouth_flare.read(t, "lanceMouthFlare");
        self.lance_mouth_start.read(t, "lanceMouthStart");
        self.lance_mouth_curve.read(t, "lanceMouthCurve");
        self.lance_spin.read(t, "lanceSpin");
        self.lance_spin_twist.read(t, "lanceSpinTwist");
        self.lance_sway.read(t, "lanceSway");
        self.lance_sway_scale.read(t, "lanceSwayScale");
        self.lance_sway_speed.read(t, "lanceSwaySpeed");
        self.lance_sway_curve.read(t, "lanceSwayCurve");
        self.lance_tip_taper.read(t, "lanceTipTaper");
        self.lance_meander.read(t, "lanceMeander");
        self.lance_meander_turns.read(t, "lanceMeanderTurns");
        self.lance_recoil_amp.read(t, "lanceRecoilAmp");
        self.lance_recoil_freq.read(t, "lanceRecoilFreq");
        self.lance_recoil_damp.read(t, "lanceRecoilDamp");
        self.lance_recoil_sway.read(t, "lanceRecoilSway");
        self.lance_arc_height.read(t, "lanceArcHeight");
        self.lance_arc_lateral.read(t, "lanceArcLateral");
        self.lance_arc_bias.read(t, "lanceArcBias");
        self.lance_arc_curve.read(t, "lanceArcCurve");
        self.lance_opacity.read(t, "lanceOpacity");
        self.lance_glow.read(t, "lanceGlow");
        self.lance_soft_fade.read(t, "lanceSoftFade");
        self.lance_color_core.read(t, "lanceColorCore");
        self.lance_color_inner.read(t, "lanceColorInner");
        self.lance_color_outer.read(t, "lanceColorOuter");
        self.lance_color_halo.read(t, "lanceColorHalo");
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
