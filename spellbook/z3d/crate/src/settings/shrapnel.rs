//! Shrapnel Bloom's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `shrapnel.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Shrapnel {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hold_time: f32,
    pub fade_time: f32,
    pub canister_size: f32,
    pub canister_apex: f32,
    pub canister_height: f32,
    pub canister_spin: f32,
    pub canister_length: f32,
    pub canister_head: f32,
    pub canister_shank: f32,
    pub canister_thread: f32,
    pub canister_washer: f32,
    pub frag_count: f32,
    pub elevation: f32,
    pub speed_scale: f32,
    pub speed_jitter: f32,
    pub spread: f32,
    pub gravity: f32,
    pub charge_radius: f32,
    pub charge_height: f32,
    pub frag_lifetime: f32,
    pub restitution: f32,
    pub friction: f32,
    pub tumble_keep: f32,
    pub bounces: f32,
    pub stop_speed: f32,
    pub slide: f32,
    pub ground_spin: f32,
    pub seat: f32,
    pub exit_sink: f32,
    pub frag_size: f32,
    pub frag_size_jitter: f32,
    pub frag_shrink: f32,
    pub frag_shrink_power: f32,
    pub frag_spin: f32,
    pub frag_spin_jitter: f32,
    pub plate_width: f32,
    pub plate_depth: f32,
    pub plate_thickness: f32,
    pub plate_bevel: f32,
    pub plate_corner: f32,
    pub plate_bolts: f32,
    pub plate_bolt_radius: f32,
    pub bolt_length: f32,
    pub bolt_head: f32,
    pub bolt_shank: f32,
    pub bolt_thread: f32,
    pub bolt_thread_depth: f32,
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
    pub heat_start: f32,
    pub cool_rate: f32,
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
    pub pock_radius: f32,
    pub pock_depth: f32,
    pub pock_lift: f32,
    pub pock_rim_width: f32,
    pub pock_mark_radius: f32,
    pub pock_dig: f32,
    pub pock_life: f32,
    pub pock_load: f32,
    pub pock_grain: f32,
    pub pock_height: f32,
    pub pock_edge: f32,
    pub pock_ragged: f32,
    pub pock_ragged_scale: f32,
    pub pock_warp: f32,
    pub pock_relief: f32,
    pub pock_normal_step: f32,
    pub pock_ambient: f32,
    pub pock_wrap: f32,
    pub pock_specular: f32,
    pub pock_gloss: f32,
    pub pock_parallax: f32,
    pub pock_emissive: f32,
    pub pock_opacity: f32,
    pub pock_depth_fade: f32,
    pub color_pock_base: Vec3,
    pub color_pock_edge: Vec3,
    pub color_pock_glow: Vec3,
    pub color_pock_deep: Vec3,
    pub burst_sparks: f32,
    pub bounce_sparks: f32,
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
    pub smoke_count: f32,
    pub smoke_size: f32,
    pub smoke_speed: f32,
    pub smoke_lifetime: f32,
    pub smoke_rise: f32,
    pub smoke_opacity: f32,
    pub smoke_turbulence: f32,
    pub color_smoke_a: Vec3,
    pub color_smoke_b: Vec3,
    pub color_smoke_c: Vec3,
    pub color_smoke_d: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub shake_frequency: f32,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Shrapnel {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.canister_size.read(t, "canisterSize");
        self.canister_apex.read(t, "canisterApex");
        self.canister_height.read(t, "canisterHeight");
        self.canister_spin.read(t, "canisterSpin");
        self.canister_length.read(t, "canisterLength");
        self.canister_head.read(t, "canisterHead");
        self.canister_shank.read(t, "canisterShank");
        self.canister_thread.read(t, "canisterThread");
        self.canister_washer.read(t, "canisterWasher");
        self.frag_count.read(t, "fragCount");
        self.elevation.read(t, "elevation");
        self.speed_scale.read(t, "speedScale");
        self.speed_jitter.read(t, "speedJitter");
        self.spread.read(t, "spread");
        self.gravity.read(t, "gravity");
        self.charge_radius.read(t, "chargeRadius");
        self.charge_height.read(t, "chargeHeight");
        self.frag_lifetime.read(t, "fragLifetime");
        self.restitution.read(t, "restitution");
        self.friction.read(t, "friction");
        self.tumble_keep.read(t, "tumbleKeep");
        self.bounces.read(t, "bounces");
        self.stop_speed.read(t, "stopSpeed");
        self.slide.read(t, "slide");
        self.ground_spin.read(t, "groundSpin");
        self.seat.read(t, "seat");
        self.exit_sink.read(t, "exitSink");
        self.frag_size.read(t, "fragSize");
        self.frag_size_jitter.read(t, "fragSizeJitter");
        self.frag_shrink.read(t, "fragShrink");
        self.frag_shrink_power.read(t, "fragShrinkPower");
        self.frag_spin.read(t, "fragSpin");
        self.frag_spin_jitter.read(t, "fragSpinJitter");
        self.plate_width.read(t, "plateWidth");
        self.plate_depth.read(t, "plateDepth");
        self.plate_thickness.read(t, "plateThickness");
        self.plate_bevel.read(t, "plateBevel");
        self.plate_corner.read(t, "plateCorner");
        self.plate_bolts.read(t, "plateBolts");
        self.plate_bolt_radius.read(t, "plateBoltRadius");
        self.bolt_length.read(t, "boltLength");
        self.bolt_head.read(t, "boltHead");
        self.bolt_shank.read(t, "boltShank");
        self.bolt_thread.read(t, "boltThread");
        self.bolt_thread_depth.read(t, "boltThreadDepth");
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
        self.heat_start.read(t, "heatStart");
        self.cool_rate.read(t, "coolRate");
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
        self.pock_radius.read(t, "pockRadius");
        self.pock_depth.read(t, "pockDepth");
        self.pock_lift.read(t, "pockLift");
        self.pock_rim_width.read(t, "pockRimWidth");
        self.pock_mark_radius.read(t, "pockMarkRadius");
        self.pock_dig.read(t, "pockDig");
        self.pock_life.read(t, "pockLife");
        self.pock_load.read(t, "pockLoad");
        self.pock_grain.read(t, "pockGrain");
        self.pock_height.read(t, "pockHeight");
        self.pock_edge.read(t, "pockEdge");
        self.pock_ragged.read(t, "pockRagged");
        self.pock_ragged_scale.read(t, "pockRaggedScale");
        self.pock_warp.read(t, "pockWarp");
        self.pock_relief.read(t, "pockRelief");
        self.pock_normal_step.read(t, "pockNormalStep");
        self.pock_ambient.read(t, "pockAmbient");
        self.pock_wrap.read(t, "pockWrap");
        self.pock_specular.read(t, "pockSpecular");
        self.pock_gloss.read(t, "pockGloss");
        self.pock_parallax.read(t, "pockParallax");
        self.pock_emissive.read(t, "pockEmissive");
        self.pock_opacity.read(t, "pockOpacity");
        self.pock_depth_fade.read(t, "pockDepthFade");
        self.color_pock_base.read(t, "colorPockBase");
        self.color_pock_edge.read(t, "colorPockEdge");
        self.color_pock_glow.read(t, "colorPockGlow");
        self.color_pock_deep.read(t, "colorPockDeep");
        self.burst_sparks.read(t, "burstSparks");
        self.bounce_sparks.read(t, "bounceSparks");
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
        self.smoke_count.read(t, "smokeCount");
        self.smoke_size.read(t, "smokeSize");
        self.smoke_speed.read(t, "smokeSpeed");
        self.smoke_lifetime.read(t, "smokeLifetime");
        self.smoke_rise.read(t, "smokeRise");
        self.smoke_opacity.read(t, "smokeOpacity");
        self.smoke_turbulence.read(t, "smokeTurbulence");
        self.color_smoke_a.read(t, "colorSmokeA");
        self.color_smoke_b.read(t, "colorSmokeB");
        self.color_smoke_c.read(t, "colorSmokeC");
        self.color_smoke_d.read(t, "colorSmokeD");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.shake_frequency.read(t, "shakeFrequency");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.rumble.read(t, "rumble");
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
