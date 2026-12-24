//! Railcoil's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `railcoil.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Railcoil {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub wind_up: f32,
    pub flash_hold: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub end_height: f32,
    pub barrel_length: f32,
    pub coil_count: f32,
    pub coil_filaments: f32,
    pub coil_span: f32,
    pub coil_radius: f32,
    pub coil_radius_end: f32,
    pub coil_turns: f32,
    pub coil_spin: f32,
    pub coil_spread: f32,
    pub coil_taper: f32,
    pub coil_gather: f32,
    pub coil_kink: f32,
    pub coil_width: f32,
    pub coil_dim: f32,
    pub coil_lift: f32,
    pub ringdown_filaments: f32,
    pub ringdown_radius: f32,
    pub ringdown_turns: f32,
    pub ringdown_spin: f32,
    pub ringdown_life: f32,
    pub ringdown_dim: f32,
    pub channel_radius: f32,
    pub channel_radius_near: f32,
    pub channel_radius_curve: f32,
    pub channel_flare: f32,
    pub channel_flare_width: f32,
    pub channel_throb: f32,
    pub channel_throb_scale: f32,
    pub channel_throb_speed: f32,
    pub channel_wander: f32,
    pub channel_wander_scale: f32,
    pub channel_wander_speed: f32,
    pub channel_ripple: f32,
    pub channel_ripple_bands: f32,
    pub channel_ripple_scale: f32,
    pub channel_ripple_speed: f32,
    pub channel_streak: f32,
    pub channel_streak_sharp: f32,
    pub channel_streak_scale: f32,
    pub channel_streak_bands: f32,
    pub channel_streak_glow: f32,
    pub channel_flow_speed: f32,
    pub channel_bands: f32,
    pub channel_band_sharp: f32,
    pub channel_band_depth: f32,
    pub channel_band_speed: f32,
    pub channel_core_width: f32,
    pub channel_core_fill: f32,
    pub channel_core_sharp: f32,
    pub channel_edge_power: f32,
    pub channel_sheath_width: f32,
    pub channel_sheath_rim: f32,
    pub channel_sheath_fill: f32,
    pub channel_sheath_opacity: f32,
    pub channel_halo_width: f32,
    pub channel_halo_rim: f32,
    pub channel_halo_opacity: f32,
    pub channel_muzzle_glow: f32,
    pub channel_muzzle_length: f32,
    pub channel_tip_glow: f32,
    pub channel_tip_length: f32,
    pub channel_wave_rate: f32,
    pub channel_wave_width: f32,
    pub channel_wave_amp: f32,
    pub channel_wave_gain: f32,
    pub channel_wave_curve: f32,
    pub channel_wave_roll: f32,
    pub channel_sag: f32,
    pub channel_crack_ratio: f32,
    pub channel_throat: f32,
    pub channel_skirt_flare: f32,
    pub channel_skirt_height: f32,
    pub channel_skirt_curve: f32,
    pub channel_mouth_flare: f32,
    pub channel_mouth_start: f32,
    pub channel_mouth_curve: f32,
    pub channel_spin: f32,
    pub channel_spin_twist: f32,
    pub channel_sway: f32,
    pub channel_sway_scale: f32,
    pub channel_sway_speed: f32,
    pub channel_sway_curve: f32,
    pub channel_tip_taper: f32,
    pub channel_meander: f32,
    pub channel_meander_turns: f32,
    pub channel_recoil_amp: f32,
    pub channel_recoil_freq: f32,
    pub channel_recoil_damp: f32,
    pub channel_recoil_sway: f32,
    pub channel_arc_height: f32,
    pub channel_arc_lateral: f32,
    pub channel_arc_bias: f32,
    pub channel_arc_curve: f32,
    pub channel_opacity: f32,
    pub channel_glow: f32,
    pub channel_soft_fade: f32,
    pub channel_color_core: Vec3,
    pub channel_color_inner: Vec3,
    pub channel_color_outer: Vec3,
    pub channel_color_halo: Vec3,
    pub channel_collapse: f32,
    pub cool_curve: f32,
    pub color_cool_core: Vec3,
    pub color_cool_inner: Vec3,
    pub color_cool_outer: Vec3,
    pub color_cool_halo: Vec3,
    pub segments: f32,
    pub segment_filaments: f32,
    pub segment_gap: f32,
    pub segment_spread: f32,
    pub segment_kink: f32,
    pub segment_width: f32,
    pub segment_fray: f32,
    pub dissolve_noise: f32,
    pub dissolve_stagger: f32,
    pub dissolve_tip: f32,
    pub channel_sag_curve: f32,
    pub width: f32,
    pub glow_width: f32,
    pub glow_opacity: f32,
    pub jitter: f32,
    pub jitter_scale: f32,
    pub octaves: f32,
    pub jitter_falloff: f32,
    pub crawl: f32,
    pub pinch: f32,
    pub restrike: f32,
    pub flicker: f32,
    pub flicker_speed: f32,
    pub strand_flash: f32,
    pub core_sharp: f32,
    pub glow_falloff: f32,
    pub soft_fade: f32,
    pub opacity: f32,
    pub glow: f32,
    pub recoil_shake: f32,
    pub recoil_time: f32,
    pub recoil_freq: f32,
    pub charge_shake: f32,
    pub fire_flash: f32,
    pub color_fire_flash: Vec3,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub color_muzzle_a: Vec3,
    pub color_muzzle_b: Vec3,
    pub color_muzzle_c: Vec3,
    pub fire_light: f32,
    pub scorch_marks: f32,
    pub scorch_radius: f32,
    pub scorch_jitter: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub color_scorch: Vec3,
    pub color_scorch_ember: Vec3,
    pub fire_sparks: f32,
    pub spark_rate: f32,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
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
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
}

impl SpellSettings for Railcoil {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.wind_up.read(t, "windUp");
        self.flash_hold.read(t, "flashHold");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.end_height.read(t, "endHeight");
        self.barrel_length.read(t, "barrelLength");
        self.coil_count.read(t, "coilCount");
        self.coil_filaments.read(t, "coilFilaments");
        self.coil_span.read(t, "coilSpan");
        self.coil_radius.read(t, "coilRadius");
        self.coil_radius_end.read(t, "coilRadiusEnd");
        self.coil_turns.read(t, "coilTurns");
        self.coil_spin.read(t, "coilSpin");
        self.coil_spread.read(t, "coilSpread");
        self.coil_taper.read(t, "coilTaper");
        self.coil_gather.read(t, "coilGather");
        self.coil_kink.read(t, "coilKink");
        self.coil_width.read(t, "coilWidth");
        self.coil_dim.read(t, "coilDim");
        self.coil_lift.read(t, "coilLift");
        self.ringdown_filaments.read(t, "ringdownFilaments");
        self.ringdown_radius.read(t, "ringdownRadius");
        self.ringdown_turns.read(t, "ringdownTurns");
        self.ringdown_spin.read(t, "ringdownSpin");
        self.ringdown_life.read(t, "ringdownLife");
        self.ringdown_dim.read(t, "ringdownDim");
        self.channel_radius.read(t, "channelRadius");
        self.channel_radius_near.read(t, "channelRadiusNear");
        self.channel_radius_curve.read(t, "channelRadiusCurve");
        self.channel_flare.read(t, "channelFlare");
        self.channel_flare_width.read(t, "channelFlareWidth");
        self.channel_throb.read(t, "channelThrob");
        self.channel_throb_scale.read(t, "channelThrobScale");
        self.channel_throb_speed.read(t, "channelThrobSpeed");
        self.channel_wander.read(t, "channelWander");
        self.channel_wander_scale.read(t, "channelWanderScale");
        self.channel_wander_speed.read(t, "channelWanderSpeed");
        self.channel_ripple.read(t, "channelRipple");
        self.channel_ripple_bands.read(t, "channelRippleBands");
        self.channel_ripple_scale.read(t, "channelRippleScale");
        self.channel_ripple_speed.read(t, "channelRippleSpeed");
        self.channel_streak.read(t, "channelStreak");
        self.channel_streak_sharp.read(t, "channelStreakSharp");
        self.channel_streak_scale.read(t, "channelStreakScale");
        self.channel_streak_bands.read(t, "channelStreakBands");
        self.channel_streak_glow.read(t, "channelStreakGlow");
        self.channel_flow_speed.read(t, "channelFlowSpeed");
        self.channel_bands.read(t, "channelBands");
        self.channel_band_sharp.read(t, "channelBandSharp");
        self.channel_band_depth.read(t, "channelBandDepth");
        self.channel_band_speed.read(t, "channelBandSpeed");
        self.channel_core_width.read(t, "channelCoreWidth");
        self.channel_core_fill.read(t, "channelCoreFill");
        self.channel_core_sharp.read(t, "channelCoreSharp");
        self.channel_edge_power.read(t, "channelEdgePower");
        self.channel_sheath_width.read(t, "channelSheathWidth");
        self.channel_sheath_rim.read(t, "channelSheathRim");
        self.channel_sheath_fill.read(t, "channelSheathFill");
        self.channel_sheath_opacity.read(t, "channelSheathOpacity");
        self.channel_halo_width.read(t, "channelHaloWidth");
        self.channel_halo_rim.read(t, "channelHaloRim");
        self.channel_halo_opacity.read(t, "channelHaloOpacity");
        self.channel_muzzle_glow.read(t, "channelMuzzleGlow");
        self.channel_muzzle_length.read(t, "channelMuzzleLength");
        self.channel_tip_glow.read(t, "channelTipGlow");
        self.channel_tip_length.read(t, "channelTipLength");
        self.channel_wave_rate.read(t, "channelWaveRate");
        self.channel_wave_width.read(t, "channelWaveWidth");
        self.channel_wave_amp.read(t, "channelWaveAmp");
        self.channel_wave_gain.read(t, "channelWaveGain");
        self.channel_wave_curve.read(t, "channelWaveCurve");
        self.channel_wave_roll.read(t, "channelWaveRoll");
        self.channel_sag.read(t, "channelSag");
        self.channel_crack_ratio.read(t, "channelCrackRatio");
        self.channel_throat.read(t, "channelThroat");
        self.channel_skirt_flare.read(t, "channelSkirtFlare");
        self.channel_skirt_height.read(t, "channelSkirtHeight");
        self.channel_skirt_curve.read(t, "channelSkirtCurve");
        self.channel_mouth_flare.read(t, "channelMouthFlare");
        self.channel_mouth_start.read(t, "channelMouthStart");
        self.channel_mouth_curve.read(t, "channelMouthCurve");
        self.channel_spin.read(t, "channelSpin");
        self.channel_spin_twist.read(t, "channelSpinTwist");
        self.channel_sway.read(t, "channelSway");
        self.channel_sway_scale.read(t, "channelSwayScale");
        self.channel_sway_speed.read(t, "channelSwaySpeed");
        self.channel_sway_curve.read(t, "channelSwayCurve");
        self.channel_tip_taper.read(t, "channelTipTaper");
        self.channel_meander.read(t, "channelMeander");
        self.channel_meander_turns.read(t, "channelMeanderTurns");
        self.channel_recoil_amp.read(t, "channelRecoilAmp");
        self.channel_recoil_freq.read(t, "channelRecoilFreq");
        self.channel_recoil_damp.read(t, "channelRecoilDamp");
        self.channel_recoil_sway.read(t, "channelRecoilSway");
        self.channel_arc_height.read(t, "channelArcHeight");
        self.channel_arc_lateral.read(t, "channelArcLateral");
        self.channel_arc_bias.read(t, "channelArcBias");
        self.channel_arc_curve.read(t, "channelArcCurve");
        self.channel_opacity.read(t, "channelOpacity");
        self.channel_glow.read(t, "channelGlow");
        self.channel_soft_fade.read(t, "channelSoftFade");
        self.channel_color_core.read(t, "channelColorCore");
        self.channel_color_inner.read(t, "channelColorInner");
        self.channel_color_outer.read(t, "channelColorOuter");
        self.channel_color_halo.read(t, "channelColorHalo");
        self.channel_collapse.read(t, "channelCollapse");
        self.cool_curve.read(t, "coolCurve");
        self.color_cool_core.read(t, "colorCoolCore");
        self.color_cool_inner.read(t, "colorCoolInner");
        self.color_cool_outer.read(t, "colorCoolOuter");
        self.color_cool_halo.read(t, "colorCoolHalo");
        self.segments.read(t, "segments");
        self.segment_filaments.read(t, "segmentFilaments");
        self.segment_gap.read(t, "segmentGap");
        self.segment_spread.read(t, "segmentSpread");
        self.segment_kink.read(t, "segmentKink");
        self.segment_width.read(t, "segmentWidth");
        self.segment_fray.read(t, "segmentFray");
        self.dissolve_noise.read(t, "dissolveNoise");
        self.dissolve_stagger.read(t, "dissolveStagger");
        self.dissolve_tip.read(t, "dissolveTip");
        self.channel_sag_curve.read(t, "channelSagCurve");
        self.width.read(t, "width");
        self.glow_width.read(t, "glowWidth");
        self.glow_opacity.read(t, "glowOpacity");
        self.jitter.read(t, "jitter");
        self.jitter_scale.read(t, "jitterScale");
        self.octaves.read(t, "octaves");
        self.jitter_falloff.read(t, "jitterFalloff");
        self.crawl.read(t, "crawl");
        self.pinch.read(t, "pinch");
        self.restrike.read(t, "restrike");
        self.flicker.read(t, "flicker");
        self.flicker_speed.read(t, "flickerSpeed");
        self.strand_flash.read(t, "strandFlash");
        self.core_sharp.read(t, "coreSharp");
        self.glow_falloff.read(t, "glowFalloff");
        self.soft_fade.read(t, "softFade");
        self.opacity.read(t, "opacity");
        self.glow.read(t, "glow");
        self.recoil_shake.read(t, "recoilShake");
        self.recoil_time.read(t, "recoilTime");
        self.recoil_freq.read(t, "recoilFreq");
        self.charge_shake.read(t, "chargeShake");
        self.fire_flash.read(t, "fireFlash");
        self.color_fire_flash.read(t, "colorFireFlash");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.color_muzzle_a.read(t, "colorMuzzleA");
        self.color_muzzle_b.read(t, "colorMuzzleB");
        self.color_muzzle_c.read(t, "colorMuzzleC");
        self.fire_light.read(t, "fireLight");
        self.scorch_marks.read(t, "scorchMarks");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_jitter.read(t, "scorchJitter");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.color_scorch.read(t, "colorScorch");
        self.color_scorch_ember.read(t, "colorScorchEmber");
        self.fire_sparks.read(t, "fireSparks");
        self.spark_rate.read(t, "sparkRate");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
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
