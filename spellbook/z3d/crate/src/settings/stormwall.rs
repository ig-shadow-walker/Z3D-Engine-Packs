//! Tempest Wall's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `stormwall.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Stormwall {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub rise_time: f32,
    pub hold_time: f32,
    pub fall_time: f32,
    pub wall_width: f32,
    pub wall_height: f32,
    pub sheets: f32,
    pub sheet_overlap: f32,
    pub sheet_scatter: f32,
    pub sheet_lean: f32,
    pub sheet_lean_jitter: f32,
    pub sheet_taper: f32,
    pub sheet_width_jitter: f32,
    pub sheet_height_jitter: f32,
    pub rise_spread: f32,
    pub fall_sink: f32,
    pub phase_spread: f32,
    pub ripple_amp: f32,
    pub ripple_length: f32,
    pub ripple_speed: f32,
    pub ripple_curve: f32,
    pub fold_amp: f32,
    pub fold_length: f32,
    pub fold_speed: f32,
    pub ripple_noise: f32,
    pub ripple_noise_scale: f32,
    pub ripple_noise_speed: f32,
    pub alpha_base: f32,
    pub alpha_top: f32,
    pub alpha_curve: f32,
    pub emission_base: f32,
    pub emission_top: f32,
    pub emission_curve: f32,
    pub body: f32,
    pub foot_fade: f32,
    pub head_fade: f32,
    pub edge_fade: f32,
    pub graze: f32,
    pub graze_floor: f32,
    pub curtain_soft_fade: f32,
    pub curtain_opacity: f32,
    pub curtain_glow: f32,
    pub tint_spread: f32,
    pub streak_density: f32,
    pub streak_repeat: f32,
    pub streak_speed: f32,
    pub streak_speed_jitter: f32,
    pub streak_width: f32,
    pub streak_tail: f32,
    pub streak_duty: f32,
    pub haze: f32,
    pub color_rain_tail: Vec3,
    pub color_rain_head: Vec3,
    pub color_rain_body: Vec3,
    pub bolt_filaments: f32,
    pub strike_rate: f32,
    pub strike_hold: f32,
    pub bolt_top: f32,
    pub bolt_bottom: f32,
    pub bolt_drift: f32,
    pub crack_angle: f32,
    pub crack_length: f32,
    pub crack_falloff: f32,
    pub crack_spread: f32,
    pub crack_start: f32,
    pub crack_sag: f32,
    pub crack_fork: f32,
    pub bolt_taper: f32,
    pub foot_filaments: f32,
    pub foot_sag: f32,
    pub foot_spread: f32,
    pub foot_kink: f32,
    pub foot_dim: f32,
    pub foot_damp: f32,
    pub foot_floor: f32,
    pub fil_width: f32,
    pub fil_glow_width: f32,
    pub fil_glow_opacity: f32,
    pub fil_jitter: f32,
    pub fil_jitter_scale: f32,
    pub fil_octaves: f32,
    pub fil_jitter_falloff: f32,
    pub fil_crawl: f32,
    pub fil_pinch: f32,
    pub fil_restrike: f32,
    pub fil_flicker: f32,
    pub fil_flicker_speed: f32,
    pub fil_strand_flash: f32,
    pub fil_core_sharp: f32,
    pub fil_glow_falloff: f32,
    pub fil_soft_fade: f32,
    pub fil_opacity: f32,
    pub fil_glow: f32,
    pub color_bolt_core: Vec3,
    pub color_bolt_inner: Vec3,
    pub color_bolt_outer: Vec3,
    pub color_bolt_halo: Vec3,
    pub wet_radius: f32,
    pub wet_forward: f32,
    pub wet_height: f32,
    pub wet_dry: f32,
    pub wet_edge: f32,
    pub wet_ragged: f32,
    pub wet_ragged_scale: f32,
    pub wet_warp: f32,
    pub wet_cell: f32,
    pub wet_cell_jitter: f32,
    pub wet_lift: f32,
    pub wet_depth: f32,
    pub wet_sharp: f32,
    pub wet_detail: f32,
    pub wet_speed: f32,
    pub wet_flow: f32,
    pub wet_wind: f32,
    pub wet_relief: f32,
    pub wet_normal_step: f32,
    pub wet_ambient: f32,
    pub wet_wrap: f32,
    pub wet_specular: f32,
    pub wet_gloss: f32,
    pub wet_parallax: f32,
    pub wet_emissive: f32,
    pub wet_opacity: f32,
    pub wet_depth_fade: f32,
    pub color_wet_base: Vec3,
    pub color_wet_edge: Vec3,
    pub color_wet_glow: Vec3,
    pub color_wet_deep: Vec3,
    pub spray_rate: f32,
    pub spray_size: f32,
    pub spray_speed: f32,
    pub spray_lifetime: f32,
    pub spray_gravity: f32,
    pub spray_spread: f32,
    pub color_spray_a: Vec3,
    pub color_spray_b: Vec3,
    pub color_spray_c: Vec3,
    pub color_spray_d: Vec3,
    pub mist_rate: f32,
    pub mist_size: f32,
    pub mist_speed: f32,
    pub mist_lifetime: f32,
    pub mist_rise: f32,
    pub mist_opacity: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub strike_sparks: f32,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub rise_shake: f32,
    pub rise_shake_time: f32,
    pub strike_flash: f32,
    pub color_strike_flash: Vec3,
    pub strike_light: f32,
    pub hold_rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Stormwall {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.rise_time.read(t, "riseTime");
        self.hold_time.read(t, "holdTime");
        self.fall_time.read(t, "fallTime");
        self.wall_width.read(t, "wallWidth");
        self.wall_height.read(t, "wallHeight");
        self.sheets.read(t, "sheets");
        self.sheet_overlap.read(t, "sheetOverlap");
        self.sheet_scatter.read(t, "sheetScatter");
        self.sheet_lean.read(t, "sheetLean");
        self.sheet_lean_jitter.read(t, "sheetLeanJitter");
        self.sheet_taper.read(t, "sheetTaper");
        self.sheet_width_jitter.read(t, "sheetWidthJitter");
        self.sheet_height_jitter.read(t, "sheetHeightJitter");
        self.rise_spread.read(t, "riseSpread");
        self.fall_sink.read(t, "fallSink");
        self.phase_spread.read(t, "phaseSpread");
        self.ripple_amp.read(t, "rippleAmp");
        self.ripple_length.read(t, "rippleLength");
        self.ripple_speed.read(t, "rippleSpeed");
        self.ripple_curve.read(t, "rippleCurve");
        self.fold_amp.read(t, "foldAmp");
        self.fold_length.read(t, "foldLength");
        self.fold_speed.read(t, "foldSpeed");
        self.ripple_noise.read(t, "rippleNoise");
        self.ripple_noise_scale.read(t, "rippleNoiseScale");
        self.ripple_noise_speed.read(t, "rippleNoiseSpeed");
        self.alpha_base.read(t, "alphaBase");
        self.alpha_top.read(t, "alphaTop");
        self.alpha_curve.read(t, "alphaCurve");
        self.emission_base.read(t, "emissionBase");
        self.emission_top.read(t, "emissionTop");
        self.emission_curve.read(t, "emissionCurve");
        self.body.read(t, "body");
        self.foot_fade.read(t, "footFade");
        self.head_fade.read(t, "headFade");
        self.edge_fade.read(t, "edgeFade");
        self.graze.read(t, "graze");
        self.graze_floor.read(t, "grazeFloor");
        self.curtain_soft_fade.read(t, "curtainSoftFade");
        self.curtain_opacity.read(t, "curtainOpacity");
        self.curtain_glow.read(t, "curtainGlow");
        self.tint_spread.read(t, "tintSpread");
        self.streak_density.read(t, "streakDensity");
        self.streak_repeat.read(t, "streakRepeat");
        self.streak_speed.read(t, "streakSpeed");
        self.streak_speed_jitter.read(t, "streakSpeedJitter");
        self.streak_width.read(t, "streakWidth");
        self.streak_tail.read(t, "streakTail");
        self.streak_duty.read(t, "streakDuty");
        self.haze.read(t, "haze");
        self.color_rain_tail.read(t, "colorRainTail");
        self.color_rain_head.read(t, "colorRainHead");
        self.color_rain_body.read(t, "colorRainBody");
        self.bolt_filaments.read(t, "boltFilaments");
        self.strike_rate.read(t, "strikeRate");
        self.strike_hold.read(t, "strikeHold");
        self.bolt_top.read(t, "boltTop");
        self.bolt_bottom.read(t, "boltBottom");
        self.bolt_drift.read(t, "boltDrift");
        self.crack_angle.read(t, "crackAngle");
        self.crack_length.read(t, "crackLength");
        self.crack_falloff.read(t, "crackFalloff");
        self.crack_spread.read(t, "crackSpread");
        self.crack_start.read(t, "crackStart");
        self.crack_sag.read(t, "crackSag");
        self.crack_fork.read(t, "crackFork");
        self.bolt_taper.read(t, "boltTaper");
        self.foot_filaments.read(t, "footFilaments");
        self.foot_sag.read(t, "footSag");
        self.foot_spread.read(t, "footSpread");
        self.foot_kink.read(t, "footKink");
        self.foot_dim.read(t, "footDim");
        self.foot_damp.read(t, "footDamp");
        self.foot_floor.read(t, "footFloor");
        self.fil_width.read(t, "filWidth");
        self.fil_glow_width.read(t, "filGlowWidth");
        self.fil_glow_opacity.read(t, "filGlowOpacity");
        self.fil_jitter.read(t, "filJitter");
        self.fil_jitter_scale.read(t, "filJitterScale");
        self.fil_octaves.read(t, "filOctaves");
        self.fil_jitter_falloff.read(t, "filJitterFalloff");
        self.fil_crawl.read(t, "filCrawl");
        self.fil_pinch.read(t, "filPinch");
        self.fil_restrike.read(t, "filRestrike");
        self.fil_flicker.read(t, "filFlicker");
        self.fil_flicker_speed.read(t, "filFlickerSpeed");
        self.fil_strand_flash.read(t, "filStrandFlash");
        self.fil_core_sharp.read(t, "filCoreSharp");
        self.fil_glow_falloff.read(t, "filGlowFalloff");
        self.fil_soft_fade.read(t, "filSoftFade");
        self.fil_opacity.read(t, "filOpacity");
        self.fil_glow.read(t, "filGlow");
        self.color_bolt_core.read(t, "colorBoltCore");
        self.color_bolt_inner.read(t, "colorBoltInner");
        self.color_bolt_outer.read(t, "colorBoltOuter");
        self.color_bolt_halo.read(t, "colorBoltHalo");
        self.wet_radius.read(t, "wetRadius");
        self.wet_forward.read(t, "wetForward");
        self.wet_height.read(t, "wetHeight");
        self.wet_dry.read(t, "wetDry");
        self.wet_edge.read(t, "wetEdge");
        self.wet_ragged.read(t, "wetRagged");
        self.wet_ragged_scale.read(t, "wetRaggedScale");
        self.wet_warp.read(t, "wetWarp");
        self.wet_cell.read(t, "wetCell");
        self.wet_cell_jitter.read(t, "wetCellJitter");
        self.wet_lift.read(t, "wetLift");
        self.wet_depth.read(t, "wetDepth");
        self.wet_sharp.read(t, "wetSharp");
        self.wet_detail.read(t, "wetDetail");
        self.wet_speed.read(t, "wetSpeed");
        self.wet_flow.read(t, "wetFlow");
        self.wet_wind.read(t, "wetWind");
        self.wet_relief.read(t, "wetRelief");
        self.wet_normal_step.read(t, "wetNormalStep");
        self.wet_ambient.read(t, "wetAmbient");
        self.wet_wrap.read(t, "wetWrap");
        self.wet_specular.read(t, "wetSpecular");
        self.wet_gloss.read(t, "wetGloss");
        self.wet_parallax.read(t, "wetParallax");
        self.wet_emissive.read(t, "wetEmissive");
        self.wet_opacity.read(t, "wetOpacity");
        self.wet_depth_fade.read(t, "wetDepthFade");
        self.color_wet_base.read(t, "colorWetBase");
        self.color_wet_edge.read(t, "colorWetEdge");
        self.color_wet_glow.read(t, "colorWetGlow");
        self.color_wet_deep.read(t, "colorWetDeep");
        self.spray_rate.read(t, "sprayRate");
        self.spray_size.read(t, "spraySize");
        self.spray_speed.read(t, "spraySpeed");
        self.spray_lifetime.read(t, "sprayLifetime");
        self.spray_gravity.read(t, "sprayGravity");
        self.spray_spread.read(t, "spraySpread");
        self.color_spray_a.read(t, "colorSprayA");
        self.color_spray_b.read(t, "colorSprayB");
        self.color_spray_c.read(t, "colorSprayC");
        self.color_spray_d.read(t, "colorSprayD");
        self.mist_rate.read(t, "mistRate");
        self.mist_size.read(t, "mistSize");
        self.mist_speed.read(t, "mistSpeed");
        self.mist_lifetime.read(t, "mistLifetime");
        self.mist_rise.read(t, "mistRise");
        self.mist_opacity.read(t, "mistOpacity");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.strike_sparks.read(t, "strikeSparks");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.rise_shake.read(t, "riseShake");
        self.rise_shake_time.read(t, "riseShakeTime");
        self.strike_flash.read(t, "strikeFlash");
        self.color_strike_flash.read(t, "colorStrikeFlash");
        self.strike_light.read(t, "strikeLight");
        self.hold_rumble.read(t, "holdRumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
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
