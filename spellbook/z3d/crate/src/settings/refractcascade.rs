//! Refraction Cascade's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `refractcascade.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Refractcascade {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub end_height: f32,
    pub pane_count: f32,
    pub pane_first: f32,
    pub pane_last: f32,
    pub pane_side: f32,
    pub pane_offset: f32,
    pub pane_offset_taper: f32,
    pub pane_altitude: f32,
    pub pane_rise: f32,
    pub pane_bob: f32,
    pub pane_bob_speed: f32,
    pub pane_roll: f32,
    pub pane_roll_step: f32,
    pub pane_stagger: f32,
    pub pane_width: f32,
    pub pane_tall: f32,
    pub pane_grow_scale: f32,
    pub pane_resolution: f32,
    pub pane_reflectivity: f32,
    pub pane_fresnel: f32,
    pub pane_fresnel_power: f32,
    pub pane_roughness: f32,
    pub pane_blur_radius: f32,
    pub pane_blur_taps: f32,
    pub pane_rough_stretch: f32,
    pub pane_ripple: f32,
    pub pane_ripple_scale: f32,
    pub pane_ripple_speed: f32,
    pub pane_opacity: f32,
    pub pane_edge_fade: f32,
    pub pane_corner: f32,
    pub pane_priority: f32,
    pub color_pane_tint: Vec3,
    pub color_pane_base: Vec3,
    pub beam_radius_near: f32,
    pub beam_radius_far: f32,
    pub beam_radius_curve: f32,
    pub beam_throb: f32,
    pub beam_throb_bands: f32,
    pub beam_throb_speed: f32,
    pub beam_tip_soft: f32,
    pub bounce_loss: f32,
    pub beam_core_sharp: f32,
    pub beam_core_tight: f32,
    pub beam_rim_power: f32,
    pub beam_rim: f32,
    pub beam_bands: f32,
    pub beam_band_depth: f32,
    pub beam_band_speed: f32,
    pub beam_band_stagger: f32,
    pub beam_grain: f32,
    pub beam_grain_scale: f32,
    pub beam_grain_speed: f32,
    pub beam_tip_glow: f32,
    pub beam_tip_length: f32,
    pub beam_glow: f32,
    pub beam_opacity: f32,
    pub beam_soft_fade: f32,
    pub color_beam_core: Vec3,
    pub color_beam_inner: Vec3,
    pub color_beam_outer: Vec3,
    pub color_beam_halo: Vec3,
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
    pub mote_scatter: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_opacity: f32,
    pub dust_rise: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_muzzle_a: Vec3,
    pub color_muzzle_b: Vec3,
    pub color_muzzle_c: Vec3,
    pub color_cast_flash: Vec3,
    pub bounce_size: f32,
    pub bounce_intensity: f32,
    pub bounce_sparks: f32,
    pub bounce_flash: f32,
    pub color_bounce_a: Vec3,
    pub color_bounce_b: Vec3,
    pub color_bounce_c: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_sparks: f32,
    pub burst_dust: f32,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub color_scorch: Vec3,
    pub color_ember: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub rumble: f32,
}

impl SpellSettings for Refractcascade {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.end_height.read(t, "endHeight");
        self.pane_count.read(t, "paneCount");
        self.pane_first.read(t, "paneFirst");
        self.pane_last.read(t, "paneLast");
        self.pane_side.read(t, "paneSide");
        self.pane_offset.read(t, "paneOffset");
        self.pane_offset_taper.read(t, "paneOffsetTaper");
        self.pane_altitude.read(t, "paneAltitude");
        self.pane_rise.read(t, "paneRise");
        self.pane_bob.read(t, "paneBob");
        self.pane_bob_speed.read(t, "paneBobSpeed");
        self.pane_roll.read(t, "paneRoll");
        self.pane_roll_step.read(t, "paneRollStep");
        self.pane_stagger.read(t, "paneStagger");
        self.pane_width.read(t, "paneWidth");
        self.pane_tall.read(t, "paneTall");
        self.pane_grow_scale.read(t, "paneGrowScale");
        self.pane_resolution.read(t, "paneResolution");
        self.pane_reflectivity.read(t, "paneReflectivity");
        self.pane_fresnel.read(t, "paneFresnel");
        self.pane_fresnel_power.read(t, "paneFresnelPower");
        self.pane_roughness.read(t, "paneRoughness");
        self.pane_blur_radius.read(t, "paneBlurRadius");
        self.pane_blur_taps.read(t, "paneBlurTaps");
        self.pane_rough_stretch.read(t, "paneRoughStretch");
        self.pane_ripple.read(t, "paneRipple");
        self.pane_ripple_scale.read(t, "paneRippleScale");
        self.pane_ripple_speed.read(t, "paneRippleSpeed");
        self.pane_opacity.read(t, "paneOpacity");
        self.pane_edge_fade.read(t, "paneEdgeFade");
        self.pane_corner.read(t, "paneCorner");
        self.pane_priority.read(t, "panePriority");
        self.color_pane_tint.read(t, "colorPaneTint");
        self.color_pane_base.read(t, "colorPaneBase");
        self.beam_radius_near.read(t, "beamRadiusNear");
        self.beam_radius_far.read(t, "beamRadiusFar");
        self.beam_radius_curve.read(t, "beamRadiusCurve");
        self.beam_throb.read(t, "beamThrob");
        self.beam_throb_bands.read(t, "beamThrobBands");
        self.beam_throb_speed.read(t, "beamThrobSpeed");
        self.beam_tip_soft.read(t, "beamTipSoft");
        self.bounce_loss.read(t, "bounceLoss");
        self.beam_core_sharp.read(t, "beamCoreSharp");
        self.beam_core_tight.read(t, "beamCoreTight");
        self.beam_rim_power.read(t, "beamRimPower");
        self.beam_rim.read(t, "beamRim");
        self.beam_bands.read(t, "beamBands");
        self.beam_band_depth.read(t, "beamBandDepth");
        self.beam_band_speed.read(t, "beamBandSpeed");
        self.beam_band_stagger.read(t, "beamBandStagger");
        self.beam_grain.read(t, "beamGrain");
        self.beam_grain_scale.read(t, "beamGrainScale");
        self.beam_grain_speed.read(t, "beamGrainSpeed");
        self.beam_tip_glow.read(t, "beamTipGlow");
        self.beam_tip_length.read(t, "beamTipLength");
        self.beam_glow.read(t, "beamGlow");
        self.beam_opacity.read(t, "beamOpacity");
        self.beam_soft_fade.read(t, "beamSoftFade");
        self.color_beam_core.read(t, "colorBeamCore");
        self.color_beam_inner.read(t, "colorBeamInner");
        self.color_beam_outer.read(t, "colorBeamOuter");
        self.color_beam_halo.read(t, "colorBeamHalo");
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
        self.mote_scatter.read(t, "moteScatter");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_rise.read(t, "dustRise");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_speed.read(t, "lightPulseSpeed");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_muzzle_a.read(t, "colorMuzzleA");
        self.color_muzzle_b.read(t, "colorMuzzleB");
        self.color_muzzle_c.read(t, "colorMuzzleC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.bounce_size.read(t, "bounceSize");
        self.bounce_intensity.read(t, "bounceIntensity");
        self.bounce_sparks.read(t, "bounceSparks");
        self.bounce_flash.read(t, "bounceFlash");
        self.color_bounce_a.read(t, "colorBounceA");
        self.color_bounce_b.read(t, "colorBounceB");
        self.color_bounce_c.read(t, "colorBounceC");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_sparks.read(t, "burstSparks");
        self.burst_dust.read(t, "burstDust");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.color_scorch.read(t, "colorScorch");
        self.color_ember.read(t, "colorEmber");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.rumble.read(t, "rumble");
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
