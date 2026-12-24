//! Anvilfall's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `anvilfall.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Anvilfall {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hold_time: f32,
    pub fade_time: f32,
    pub drop_height: f32,
    pub fall_curve: f32,
    pub drift_forward: f32,
    pub drift_side: f32,
    pub yaw_turns: f32,
    pub tilt: f32,
    pub tilt_settle: f32,
    pub ref_speed: f32,
    pub settle_drop: f32,
    pub settle_time: f32,
    pub exit_start: f32,
    pub exit_sink: f32,
    pub anvil_size: f32,
    pub body_height: f32,
    pub face_width: f32,
    pub face_depth: f32,
    pub waist_width: f32,
    pub waist_height: f32,
    pub base_width: f32,
    pub horn_reach: f32,
    pub horn_droop: f32,
    pub fillet: f32,
    pub corner: f32,
    pub brush_mode: f32,
    pub brush_axis_x: f32,
    pub brush_axis_y: f32,
    pub brush_axis_z: f32,
    pub anisotropy: f32,
    pub specular: f32,
    pub grain: f32,
    pub grain_scale: f32,
    pub grain_stretch: f32,
    pub roughness: f32,
    pub metalness: f32,
    pub env_intensity: f32,
    pub mill_scale: f32,
    pub mill_scale_size: f32,
    pub mill_scale_sharp: f32,
    pub pit: f32,
    pub pit_scale: f32,
    pub wear: f32,
    pub wear_grain: f32,
    pub heat: f32,
    pub heat_cold: f32,
    pub heat_hot: f32,
    pub heat_ref: f32,
    pub heat_exponent: f32,
    pub heat_glow: f32,
    pub heat_tint: f32,
    pub heat_edge: f32,
    pub color_metal: Vec3,
    pub color_deep: Vec3,
    pub color_scale: Vec3,
    pub color_polish: Vec3,
    pub color_spec: Vec3,
    pub dish_radius: f32,
    pub dish_depth: f32,
    pub dish_curve: f32,
    pub dish_sink: f32,
    pub dish_footprint: f32,
    pub dish_lift: f32,
    pub dish_rim_width: f32,
    pub dish_mark_radius: f32,
    pub dish_dig: f32,
    pub dish_life: f32,
    pub dish_base_load: f32,
    pub dish_horn_load: f32,
    pub dish_grain: f32,
    pub dish_height: f32,
    pub dish_edge: f32,
    pub dish_ragged: f32,
    pub dish_ragged_scale: f32,
    pub dish_warp: f32,
    pub dish_relief: f32,
    pub dish_normal_step: f32,
    pub dish_ambient: f32,
    pub dish_wrap: f32,
    pub dish_specular: f32,
    pub dish_gloss: f32,
    pub dish_parallax: f32,
    pub dish_emissive: f32,
    pub dish_opacity: f32,
    pub dish_depth_fade: f32,
    pub color_dish_base: Vec3,
    pub color_dish_edge: Vec3,
    pub color_dish_glow: Vec3,
    pub color_dish_deep: Vec3,
    pub shock_radius: f32,
    pub shock_radius_end: f32,
    pub shock_expand: f32,
    pub shock_height: f32,
    pub shock_span: f32,
    pub shock_lift: f32,
    pub shock_displace: f32,
    pub shock_noise_scale: f32,
    pub shock_noise_speed: f32,
    pub shock_turbulence: f32,
    pub shock_fill: f32,
    pub shock_rim: f32,
    pub shock_rim_power: f32,
    pub shock_seal: f32,
    pub shock_seal_width: f32,
    pub shock_edge: f32,
    pub shock_edge_width: f32,
    pub shock_cone_curve: f32,
    pub shock_dissolve: f32,
    pub shock_rings: f32,
    pub shock_spacing: f32,
    pub shock_ring_speed: f32,
    pub shock_ring_thickness: f32,
    pub shock_ring_sharp: f32,
    pub shock_reflect: f32,
    pub shock_standing: f32,
    pub shock_swell: f32,
    pub shock_corona_reach: f32,
    pub shock_corona: f32,
    pub shock_corona_length: f32,
    pub shock_corona_scale: f32,
    pub shock_corona_warp: f32,
    pub shock_corona_speed: f32,
    pub shock_corona_sharp: f32,
    pub shock_granule: f32,
    pub shock_granule_scale: f32,
    pub shock_rim_width: f32,
    pub shock_opacity: f32,
    pub shock_glow: f32,
    pub shock_soft_fade: f32,
    pub shock_color_body: Vec3,
    pub shock_color_rim: Vec3,
    pub shock_color_edge: Vec3,
    pub shock_color_corona: Vec3,
    pub shock_speed_ratio: f32,
    pub shock_delay: f32,
    pub dust_count: f32,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_opacity: f32,
    pub dust_turbulence: f32,
    pub dust_height: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub chip_count: f32,
    pub chip_size: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub chip_spray: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
    pub spark_count: f32,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub spark_heat_tint: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub shake_frequency: f32,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub rumble: f32,
    pub settle_rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Anvilfall {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.drop_height.read(t, "dropHeight");
        self.fall_curve.read(t, "fallCurve");
        self.drift_forward.read(t, "driftForward");
        self.drift_side.read(t, "driftSide");
        self.yaw_turns.read(t, "yawTurns");
        self.tilt.read(t, "tilt");
        self.tilt_settle.read(t, "tiltSettle");
        self.ref_speed.read(t, "refSpeed");
        self.settle_drop.read(t, "settleDrop");
        self.settle_time.read(t, "settleTime");
        self.exit_start.read(t, "exitStart");
        self.exit_sink.read(t, "exitSink");
        self.anvil_size.read(t, "anvilSize");
        self.body_height.read(t, "bodyHeight");
        self.face_width.read(t, "faceWidth");
        self.face_depth.read(t, "faceDepth");
        self.waist_width.read(t, "waistWidth");
        self.waist_height.read(t, "waistHeight");
        self.base_width.read(t, "baseWidth");
        self.horn_reach.read(t, "hornReach");
        self.horn_droop.read(t, "hornDroop");
        self.fillet.read(t, "fillet");
        self.corner.read(t, "corner");
        self.brush_mode.read(t, "brushMode");
        self.brush_axis_x.read(t, "brushAxisX");
        self.brush_axis_y.read(t, "brushAxisY");
        self.brush_axis_z.read(t, "brushAxisZ");
        self.anisotropy.read(t, "anisotropy");
        self.specular.read(t, "specular");
        self.grain.read(t, "grain");
        self.grain_scale.read(t, "grainScale");
        self.grain_stretch.read(t, "grainStretch");
        self.roughness.read(t, "roughness");
        self.metalness.read(t, "metalness");
        self.env_intensity.read(t, "envIntensity");
        self.mill_scale.read(t, "millScale");
        self.mill_scale_size.read(t, "millScaleSize");
        self.mill_scale_sharp.read(t, "millScaleSharp");
        self.pit.read(t, "pit");
        self.pit_scale.read(t, "pitScale");
        self.wear.read(t, "wear");
        self.wear_grain.read(t, "wearGrain");
        self.heat.read(t, "heat");
        self.heat_cold.read(t, "heatCold");
        self.heat_hot.read(t, "heatHot");
        self.heat_ref.read(t, "heatRef");
        self.heat_exponent.read(t, "heatExponent");
        self.heat_glow.read(t, "heatGlow");
        self.heat_tint.read(t, "heatTint");
        self.heat_edge.read(t, "heatEdge");
        self.color_metal.read(t, "colorMetal");
        self.color_deep.read(t, "colorDeep");
        self.color_scale.read(t, "colorScale");
        self.color_polish.read(t, "colorPolish");
        self.color_spec.read(t, "colorSpec");
        self.dish_radius.read(t, "dishRadius");
        self.dish_depth.read(t, "dishDepth");
        self.dish_curve.read(t, "dishCurve");
        self.dish_sink.read(t, "dishSink");
        self.dish_footprint.read(t, "dishFootprint");
        self.dish_lift.read(t, "dishLift");
        self.dish_rim_width.read(t, "dishRimWidth");
        self.dish_mark_radius.read(t, "dishMarkRadius");
        self.dish_dig.read(t, "dishDig");
        self.dish_life.read(t, "dishLife");
        self.dish_base_load.read(t, "dishBaseLoad");
        self.dish_horn_load.read(t, "dishHornLoad");
        self.dish_grain.read(t, "dishGrain");
        self.dish_height.read(t, "dishHeight");
        self.dish_edge.read(t, "dishEdge");
        self.dish_ragged.read(t, "dishRagged");
        self.dish_ragged_scale.read(t, "dishRaggedScale");
        self.dish_warp.read(t, "dishWarp");
        self.dish_relief.read(t, "dishRelief");
        self.dish_normal_step.read(t, "dishNormalStep");
        self.dish_ambient.read(t, "dishAmbient");
        self.dish_wrap.read(t, "dishWrap");
        self.dish_specular.read(t, "dishSpecular");
        self.dish_gloss.read(t, "dishGloss");
        self.dish_parallax.read(t, "dishParallax");
        self.dish_emissive.read(t, "dishEmissive");
        self.dish_opacity.read(t, "dishOpacity");
        self.dish_depth_fade.read(t, "dishDepthFade");
        self.color_dish_base.read(t, "colorDishBase");
        self.color_dish_edge.read(t, "colorDishEdge");
        self.color_dish_glow.read(t, "colorDishGlow");
        self.color_dish_deep.read(t, "colorDishDeep");
        self.shock_radius.read(t, "shockRadius");
        self.shock_radius_end.read(t, "shockRadiusEnd");
        self.shock_expand.read(t, "shockExpand");
        self.shock_height.read(t, "shockHeight");
        self.shock_span.read(t, "shockSpan");
        self.shock_lift.read(t, "shockLift");
        self.shock_displace.read(t, "shockDisplace");
        self.shock_noise_scale.read(t, "shockNoiseScale");
        self.shock_noise_speed.read(t, "shockNoiseSpeed");
        self.shock_turbulence.read(t, "shockTurbulence");
        self.shock_fill.read(t, "shockFill");
        self.shock_rim.read(t, "shockRim");
        self.shock_rim_power.read(t, "shockRimPower");
        self.shock_seal.read(t, "shockSeal");
        self.shock_seal_width.read(t, "shockSealWidth");
        self.shock_edge.read(t, "shockEdge");
        self.shock_edge_width.read(t, "shockEdgeWidth");
        self.shock_cone_curve.read(t, "shockConeCurve");
        self.shock_dissolve.read(t, "shockDissolve");
        self.shock_rings.read(t, "shockRings");
        self.shock_spacing.read(t, "shockSpacing");
        self.shock_ring_speed.read(t, "shockRingSpeed");
        self.shock_ring_thickness.read(t, "shockRingThickness");
        self.shock_ring_sharp.read(t, "shockRingSharp");
        self.shock_reflect.read(t, "shockReflect");
        self.shock_standing.read(t, "shockStanding");
        self.shock_swell.read(t, "shockSwell");
        self.shock_corona_reach.read(t, "shockCoronaReach");
        self.shock_corona.read(t, "shockCorona");
        self.shock_corona_length.read(t, "shockCoronaLength");
        self.shock_corona_scale.read(t, "shockCoronaScale");
        self.shock_corona_warp.read(t, "shockCoronaWarp");
        self.shock_corona_speed.read(t, "shockCoronaSpeed");
        self.shock_corona_sharp.read(t, "shockCoronaSharp");
        self.shock_granule.read(t, "shockGranule");
        self.shock_granule_scale.read(t, "shockGranuleScale");
        self.shock_rim_width.read(t, "shockRimWidth");
        self.shock_opacity.read(t, "shockOpacity");
        self.shock_glow.read(t, "shockGlow");
        self.shock_soft_fade.read(t, "shockSoftFade");
        self.shock_color_body.read(t, "shockColorBody");
        self.shock_color_rim.read(t, "shockColorRim");
        self.shock_color_edge.read(t, "shockColorEdge");
        self.shock_color_corona.read(t, "shockColorCorona");
        self.shock_speed_ratio.read(t, "shockSpeedRatio");
        self.shock_delay.read(t, "shockDelay");
        self.dust_count.read(t, "dustCount");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.dust_height.read(t, "dustHeight");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.chip_count.read(t, "chipCount");
        self.chip_size.read(t, "chipSize");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.chip_spray.read(t, "chipSpray");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
        self.spark_count.read(t, "sparkCount");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.spark_heat_tint.read(t, "sparkHeatTint");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.shake_frequency.read(t, "shakeFrequency");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.rumble.read(t, "rumble");
        self.settle_rumble.read(t, "settleRumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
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
