//! Sawline's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `sawline.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Sawline {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub blade_diameter: f32,
    pub blade_bite: f32,
    pub blade_bite_in: f32,
    pub blade_spin: f32,
    pub blade_lean: f32,
    pub blade_wander: f32,
    pub blade_wander_scale: f32,
    pub blade_exit: f32,
    pub blade_shadow: bool,
    pub teeth: f32,
    pub tooth_rake: f32,
    pub tooth_clearance: f32,
    pub tooth_gullet: f32,
    pub tooth_land: f32,
    pub blade_thickness: f32,
    pub blade_chamfer: f32,
    pub blade_arbor: f32,
    pub blade_slots: f32,
    pub slot_depth: f32,
    pub slot_width: f32,
    pub blade_crease: f32,
    pub color_metal: Vec3,
    pub color_deep: Vec3,
    pub color_scale: Vec3,
    pub color_polish: Vec3,
    pub color_spec: Vec3,
    pub steel_rough: f32,
    pub steel_metalness: f32,
    pub steel_env: f32,
    pub brush_aniso: f32,
    pub brush_specular: f32,
    pub brush_grain: f32,
    pub brush_grain_scale: f32,
    pub brush_grain_stretch: f32,
    pub mill_scale: f32,
    pub mill_scale_patch: f32,
    pub mill_scale_sharp: f32,
    pub steel_pit: f32,
    pub steel_pit_scale: f32,
    pub steel_wear: f32,
    pub steel_wear_grain: f32,
    pub blade_heat_idle: f32,
    pub blade_heat: f32,
    pub heat_cold: f32,
    pub heat_hot: f32,
    pub heat_ref: f32,
    pub heat_exponent: f32,
    pub heat_glow: f32,
    pub heat_tint: f32,
    pub heat_edge: f32,
    pub contact_phase: f32,
    pub grind_lift: f32,
    pub grind_bounce: f32,
    pub grind_rise: f32,
    pub grind_gain: f32,
    pub grind_floor: f32,
    pub grind_ceiling: f32,
    pub grind_fan: f32,
    pub grind_swing: f32,
    pub grind_graze: f32,
    pub grind_jets: f32,
    pub grind_spread: f32,
    pub grind_variance: f32,
    pub grind_drift: f32,
    pub spark_rate: f32,
    pub spark_size: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub spark_glow: f32,
    pub spark_heat: f32,
    pub spark_temper: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub grit_rate: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub grit_spin: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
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
    pub kerf_height: f32,
    pub kerf_width: f32,
    pub kerf_depth: f32,
    pub kerf_lift: f32,
    pub kerf_sharp: f32,
    pub kerf_edge: f32,
    pub kerf_thickness: f32,
    pub kerf_wander: f32,
    pub kerf_wander_scale: f32,
    pub kerf_seam: f32,
    pub kerf_relief: f32,
    pub kerf_normal_step: f32,
    pub kerf_ambient: f32,
    pub kerf_wrap: f32,
    pub kerf_specular: f32,
    pub kerf_gloss: f32,
    pub kerf_parallax: f32,
    pub kerf_detail: f32,
    pub kerf_emissive: f32,
    pub kerf_opacity: f32,
    pub kerf_depth_fade: f32,
    pub bite_rate: f32,
    pub kerf_mark_life: f32,
    pub kerf_mark_radius: f32,
    pub color_kerf_base: Vec3,
    pub color_kerf_edge: Vec3,
    pub color_kerf_glow: Vec3,
    pub color_kerf_deep: Vec3,
    pub offcut_count: f32,
    pub offcut_radius: f32,
    pub offcut_jitter: f32,
    pub offcut_stretch: f32,
    pub offcut_align: f32,
    pub offcut_spin: f32,
    pub offcut_flash: f32,
    pub offcut_throw: f32,
    pub offcut_spread_side: f32,
    pub offcut_spread_forward: f32,
    pub offcut_apex: f32,
    pub offcut_apex_curve: f32,
    pub offcut_curve: f32,
    pub offcut_flight: f32,
    pub offcut_flight_jitter: f32,
    pub offcut_window: f32,
    pub offcut_lead: f32,
    pub offcut_linger: f32,
    pub offcut_sink: f32,
    pub offcut_land_sparks: f32,
    pub slug_width: f32,
    pub slug_depth: f32,
    pub slug_thickness: f32,
    pub slug_corner: f32,
    pub slug_bevel: f32,
    pub color_slag_metal: Vec3,
    pub color_slag_deep: Vec3,
    pub color_slag_scale: Vec3,
    pub color_slag_polish: Vec3,
    pub color_slag_spec: Vec3,
    pub slag_rough: f32,
    pub slag_metalness: f32,
    pub slag_scale: f32,
    pub slag_pit: f32,
    pub slag_heat: f32,
    pub slag_heat_glow: f32,
    pub slag_heat_tint: f32,
    pub trail_span: f32,
    pub trail_burn: f32,
    pub trail_width: f32,
    pub trail_taper: f32,
    pub trail_lift: f32,
    pub trail_opacity: f32,
    pub trail_glow: f32,
    pub trail_core: f32,
    pub trail_head_bias: f32,
    pub trail_noise: f32,
    pub trail_noise_scale: f32,
    pub trail_noise_speed: f32,
    pub trail_soft_fade: f32,
    pub color_trail_a: Vec3,
    pub color_trail_b: Vec3,
    pub color_trail_c: Vec3,
    pub color_trail_d: Vec3,
    pub drop_size: f32,
    pub drop_intensity: f32,
    pub drop_sparks: f32,
    pub cast_flash: f32,
    pub color_drop_a: Vec3,
    pub color_drop_b: Vec3,
    pub color_drop_c: Vec3,
    pub color_cast_flash: Vec3,
    pub bite_size: f32,
    pub bite_intensity: f32,
    pub bite_sparks: f32,
    pub bite_shake: f32,
    pub shake_duration: f32,
    pub bite_flash: f32,
    pub rumble: f32,
    pub color_bite_a: Vec3,
    pub color_bite_b: Vec3,
    pub color_bite_c: Vec3,
    pub color_flash: Vec3,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub color_scorch: Vec3,
    pub color_ember: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
}

impl SpellSettings for Sawline {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.blade_diameter.read(t, "bladeDiameter");
        self.blade_bite.read(t, "bladeBite");
        self.blade_bite_in.read(t, "bladeBiteIn");
        self.blade_spin.read(t, "bladeSpin");
        self.blade_lean.read(t, "bladeLean");
        self.blade_wander.read(t, "bladeWander");
        self.blade_wander_scale.read(t, "bladeWanderScale");
        self.blade_exit.read(t, "bladeExit");
        self.blade_shadow.read(t, "bladeShadow");
        self.teeth.read(t, "teeth");
        self.tooth_rake.read(t, "toothRake");
        self.tooth_clearance.read(t, "toothClearance");
        self.tooth_gullet.read(t, "toothGullet");
        self.tooth_land.read(t, "toothLand");
        self.blade_thickness.read(t, "bladeThickness");
        self.blade_chamfer.read(t, "bladeChamfer");
        self.blade_arbor.read(t, "bladeArbor");
        self.blade_slots.read(t, "bladeSlots");
        self.slot_depth.read(t, "slotDepth");
        self.slot_width.read(t, "slotWidth");
        self.blade_crease.read(t, "bladeCrease");
        self.color_metal.read(t, "colorMetal");
        self.color_deep.read(t, "colorDeep");
        self.color_scale.read(t, "colorScale");
        self.color_polish.read(t, "colorPolish");
        self.color_spec.read(t, "colorSpec");
        self.steel_rough.read(t, "steelRough");
        self.steel_metalness.read(t, "steelMetalness");
        self.steel_env.read(t, "steelEnv");
        self.brush_aniso.read(t, "brushAniso");
        self.brush_specular.read(t, "brushSpecular");
        self.brush_grain.read(t, "brushGrain");
        self.brush_grain_scale.read(t, "brushGrainScale");
        self.brush_grain_stretch.read(t, "brushGrainStretch");
        self.mill_scale.read(t, "millScale");
        self.mill_scale_patch.read(t, "millScalePatch");
        self.mill_scale_sharp.read(t, "millScaleSharp");
        self.steel_pit.read(t, "steelPit");
        self.steel_pit_scale.read(t, "steelPitScale");
        self.steel_wear.read(t, "steelWear");
        self.steel_wear_grain.read(t, "steelWearGrain");
        self.blade_heat_idle.read(t, "bladeHeatIdle");
        self.blade_heat.read(t, "bladeHeat");
        self.heat_cold.read(t, "heatCold");
        self.heat_hot.read(t, "heatHot");
        self.heat_ref.read(t, "heatRef");
        self.heat_exponent.read(t, "heatExponent");
        self.heat_glow.read(t, "heatGlow");
        self.heat_tint.read(t, "heatTint");
        self.heat_edge.read(t, "heatEdge");
        self.contact_phase.read(t, "contactPhase");
        self.grind_lift.read(t, "grindLift");
        self.grind_bounce.read(t, "grindBounce");
        self.grind_rise.read(t, "grindRise");
        self.grind_gain.read(t, "grindGain");
        self.grind_floor.read(t, "grindFloor");
        self.grind_ceiling.read(t, "grindCeiling");
        self.grind_fan.read(t, "grindFan");
        self.grind_swing.read(t, "grindSwing");
        self.grind_graze.read(t, "grindGraze");
        self.grind_jets.read(t, "grindJets");
        self.grind_spread.read(t, "grindSpread");
        self.grind_variance.read(t, "grindVariance");
        self.grind_drift.read(t, "grindDrift");
        self.spark_rate.read(t, "sparkRate");
        self.spark_size.read(t, "sparkSize");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.spark_glow.read(t, "sparkGlow");
        self.spark_heat.read(t, "sparkHeat");
        self.spark_temper.read(t, "sparkTemper");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.grit_rate.read(t, "gritRate");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.grit_spin.read(t, "gritSpin");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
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
        self.kerf_height.read(t, "kerfHeight");
        self.kerf_width.read(t, "kerfWidth");
        self.kerf_depth.read(t, "kerfDepth");
        self.kerf_lift.read(t, "kerfLift");
        self.kerf_sharp.read(t, "kerfSharp");
        self.kerf_edge.read(t, "kerfEdge");
        self.kerf_thickness.read(t, "kerfThickness");
        self.kerf_wander.read(t, "kerfWander");
        self.kerf_wander_scale.read(t, "kerfWanderScale");
        self.kerf_seam.read(t, "kerfSeam");
        self.kerf_relief.read(t, "kerfRelief");
        self.kerf_normal_step.read(t, "kerfNormalStep");
        self.kerf_ambient.read(t, "kerfAmbient");
        self.kerf_wrap.read(t, "kerfWrap");
        self.kerf_specular.read(t, "kerfSpecular");
        self.kerf_gloss.read(t, "kerfGloss");
        self.kerf_parallax.read(t, "kerfParallax");
        self.kerf_detail.read(t, "kerfDetail");
        self.kerf_emissive.read(t, "kerfEmissive");
        self.kerf_opacity.read(t, "kerfOpacity");
        self.kerf_depth_fade.read(t, "kerfDepthFade");
        self.bite_rate.read(t, "biteRate");
        self.kerf_mark_life.read(t, "kerfMarkLife");
        self.kerf_mark_radius.read(t, "kerfMarkRadius");
        self.color_kerf_base.read(t, "colorKerfBase");
        self.color_kerf_edge.read(t, "colorKerfEdge");
        self.color_kerf_glow.read(t, "colorKerfGlow");
        self.color_kerf_deep.read(t, "colorKerfDeep");
        self.offcut_count.read(t, "offcutCount");
        self.offcut_radius.read(t, "offcutRadius");
        self.offcut_jitter.read(t, "offcutJitter");
        self.offcut_stretch.read(t, "offcutStretch");
        self.offcut_align.read(t, "offcutAlign");
        self.offcut_spin.read(t, "offcutSpin");
        self.offcut_flash.read(t, "offcutFlash");
        self.offcut_throw.read(t, "offcutThrow");
        self.offcut_spread_side.read(t, "offcutSpreadSide");
        self.offcut_spread_forward.read(t, "offcutSpreadForward");
        self.offcut_apex.read(t, "offcutApex");
        self.offcut_apex_curve.read(t, "offcutApexCurve");
        self.offcut_curve.read(t, "offcutCurve");
        self.offcut_flight.read(t, "offcutFlight");
        self.offcut_flight_jitter.read(t, "offcutFlightJitter");
        self.offcut_window.read(t, "offcutWindow");
        self.offcut_lead.read(t, "offcutLead");
        self.offcut_linger.read(t, "offcutLinger");
        self.offcut_sink.read(t, "offcutSink");
        self.offcut_land_sparks.read(t, "offcutLandSparks");
        self.slug_width.read(t, "slugWidth");
        self.slug_depth.read(t, "slugDepth");
        self.slug_thickness.read(t, "slugThickness");
        self.slug_corner.read(t, "slugCorner");
        self.slug_bevel.read(t, "slugBevel");
        self.color_slag_metal.read(t, "colorSlagMetal");
        self.color_slag_deep.read(t, "colorSlagDeep");
        self.color_slag_scale.read(t, "colorSlagScale");
        self.color_slag_polish.read(t, "colorSlagPolish");
        self.color_slag_spec.read(t, "colorSlagSpec");
        self.slag_rough.read(t, "slagRough");
        self.slag_metalness.read(t, "slagMetalness");
        self.slag_scale.read(t, "slagScale");
        self.slag_pit.read(t, "slagPit");
        self.slag_heat.read(t, "slagHeat");
        self.slag_heat_glow.read(t, "slagHeatGlow");
        self.slag_heat_tint.read(t, "slagHeatTint");
        self.trail_span.read(t, "trailSpan");
        self.trail_burn.read(t, "trailBurn");
        self.trail_width.read(t, "trailWidth");
        self.trail_taper.read(t, "trailTaper");
        self.trail_lift.read(t, "trailLift");
        self.trail_opacity.read(t, "trailOpacity");
        self.trail_glow.read(t, "trailGlow");
        self.trail_core.read(t, "trailCore");
        self.trail_head_bias.read(t, "trailHeadBias");
        self.trail_noise.read(t, "trailNoise");
        self.trail_noise_scale.read(t, "trailNoiseScale");
        self.trail_noise_speed.read(t, "trailNoiseSpeed");
        self.trail_soft_fade.read(t, "trailSoftFade");
        self.color_trail_a.read(t, "colorTrailA");
        self.color_trail_b.read(t, "colorTrailB");
        self.color_trail_c.read(t, "colorTrailC");
        self.color_trail_d.read(t, "colorTrailD");
        self.drop_size.read(t, "dropSize");
        self.drop_intensity.read(t, "dropIntensity");
        self.drop_sparks.read(t, "dropSparks");
        self.cast_flash.read(t, "castFlash");
        self.color_drop_a.read(t, "colorDropA");
        self.color_drop_b.read(t, "colorDropB");
        self.color_drop_c.read(t, "colorDropC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.bite_size.read(t, "biteSize");
        self.bite_intensity.read(t, "biteIntensity");
        self.bite_sparks.read(t, "biteSparks");
        self.bite_shake.read(t, "biteShake");
        self.shake_duration.read(t, "shakeDuration");
        self.bite_flash.read(t, "biteFlash");
        self.rumble.read(t, "rumble");
        self.color_bite_a.read(t, "colorBiteA");
        self.color_bite_b.read(t, "colorBiteB");
        self.color_bite_c.read(t, "colorBiteC");
        self.color_flash.read(t, "colorFlash");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.color_scorch.read(t, "colorScorch");
        self.color_ember.read(t, "colorEmber");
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
