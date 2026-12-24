//! Umbral Spears's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `umbralspears.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Umbralspears {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub sink_delay: f32,
    pub sink_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub spear_count: f32,
    pub cluster_share: f32,
    pub cluster_radius: f32,
    pub width_near: f32,
    pub width: f32,
    pub width_curve: f32,
    pub front_bias: f32,
    pub clumping: f32,
    pub scatter: f32,
    pub height_near: f32,
    pub height: f32,
    pub height_curve: f32,
    pub height_jitter: f32,
    pub crown: f32,
    pub crown_power: f32,
    pub peak: f32,
    pub peak_width: f32,
    pub rubble: f32,
    pub rubble_scale: f32,
    pub rubble_spread: f32,
    pub min_height: f32,
    pub radius_near: f32,
    pub radius2: f32,
    pub radius_curve: f32,
    pub radius_jitter: f32,
    pub min_radius: f32,
    pub lean: f32,
    pub lean_jitter: f32,
    pub lean_ramp: f32,
    pub lean_forward: f32,
    pub lean_outward: f32,
    pub shadow_lean: f32,
    pub twist: f32,
    pub tilt: f32,
    pub rise_time: f32,
    pub rise_stagger: f32,
    pub rise_overshoot: f32,
    pub settle: f32,
    pub spring_rate: f32,
    pub emerge_sink: f32,
    pub birth_scale: f32,
    pub birth_fade: f32,
    pub breach_at: f32,
    pub sink_depth: f32,
    pub spear_sides: f32,
    pub spear_taper: f32,
    pub spear_barb: f32,
    pub spear_barb_at: f32,
    pub spear_rough: f32,
    pub spear_twist: f32,
    pub color_body: Vec3,
    pub color_rim: Vec3,
    pub color_birth: Vec3,
    pub rim_power: f32,
    pub rim_inner: f32,
    pub rim_gain: f32,
    pub rim_ceiling: f32,
    pub rim_shadow_bias: f32,
    pub rim_tip: f32,
    pub rim_grain: f32,
    pub rim_grain_scale: f32,
    pub birth_rim: f32,
    pub impact_rim: f32,
    pub impact_rim_time: f32,
    pub shadow_width: f32,
    pub shadow_offset: f32,
    pub shadow_depth: f32,
    pub shadow_pool: f32,
    pub shadow_edge: f32,
    pub shadow_ragged: f32,
    pub shadow_ragged_scale: f32,
    pub shadow_warp: f32,
    pub shadow_wander: f32,
    pub shadow_sharp: f32,
    pub shadow_relief: f32,
    pub shadow_ambient: f32,
    pub shadow_opacity: f32,
    pub shadow_emissive: f32,
    pub shadow_mark_life: f32,
    pub shadow_height: f32,
    pub color_shadow: Vec3,
    pub color_shadow_deep: Vec3,
    pub color_shadow_edge: Vec3,
    pub color_shadow_front: Vec3,
    pub gloom_rate: f32,
    pub gloom_size: f32,
    pub gloom_speed: f32,
    pub gloom_lifetime: f32,
    pub gloom_opacity: f32,
    pub gloom_rise: f32,
    pub color_gloom_a: Vec3,
    pub color_gloom_b: Vec3,
    pub color_gloom_c: Vec3,
    pub color_gloom_d: Vec3,
    pub grit_rate: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub breach_grit: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub impact_grit: f32,
}

impl SpellSettings for Umbralspears {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.sink_delay.read(t, "sinkDelay");
        self.sink_time.read(t, "sinkTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.spear_count.read(t, "spearCount");
        self.cluster_share.read(t, "clusterShare");
        self.cluster_radius.read(t, "clusterRadius");
        self.width_near.read(t, "widthNear");
        self.width.read(t, "width");
        self.width_curve.read(t, "widthCurve");
        self.front_bias.read(t, "frontBias");
        self.clumping.read(t, "clumping");
        self.scatter.read(t, "scatter");
        self.height_near.read(t, "heightNear");
        self.height.read(t, "height");
        self.height_curve.read(t, "heightCurve");
        self.height_jitter.read(t, "heightJitter");
        self.crown.read(t, "crown");
        self.crown_power.read(t, "crownPower");
        self.peak.read(t, "peak");
        self.peak_width.read(t, "peakWidth");
        self.rubble.read(t, "rubble");
        self.rubble_scale.read(t, "rubbleScale");
        self.rubble_spread.read(t, "rubbleSpread");
        self.min_height.read(t, "minHeight");
        self.radius_near.read(t, "radiusNear");
        self.radius2.read(t, "radius2");
        self.radius_curve.read(t, "radiusCurve");
        self.radius_jitter.read(t, "radiusJitter");
        self.min_radius.read(t, "minRadius");
        self.lean.read(t, "lean");
        self.lean_jitter.read(t, "leanJitter");
        self.lean_ramp.read(t, "leanRamp");
        self.lean_forward.read(t, "leanForward");
        self.lean_outward.read(t, "leanOutward");
        self.shadow_lean.read(t, "shadowLean");
        self.twist.read(t, "twist");
        self.tilt.read(t, "tilt");
        self.rise_time.read(t, "riseTime");
        self.rise_stagger.read(t, "riseStagger");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle.read(t, "settle");
        self.spring_rate.read(t, "springRate");
        self.emerge_sink.read(t, "emergeSink");
        self.birth_scale.read(t, "birthScale");
        self.birth_fade.read(t, "birthFade");
        self.breach_at.read(t, "breachAt");
        self.sink_depth.read(t, "sinkDepth");
        self.spear_sides.read(t, "spearSides");
        self.spear_taper.read(t, "spearTaper");
        self.spear_barb.read(t, "spearBarb");
        self.spear_barb_at.read(t, "spearBarbAt");
        self.spear_rough.read(t, "spearRough");
        self.spear_twist.read(t, "spearTwist");
        self.color_body.read(t, "colorBody");
        self.color_rim.read(t, "colorRim");
        self.color_birth.read(t, "colorBirth");
        self.rim_power.read(t, "rimPower");
        self.rim_inner.read(t, "rimInner");
        self.rim_gain.read(t, "rimGain");
        self.rim_ceiling.read(t, "rimCeiling");
        self.rim_shadow_bias.read(t, "rimShadowBias");
        self.rim_tip.read(t, "rimTip");
        self.rim_grain.read(t, "rimGrain");
        self.rim_grain_scale.read(t, "rimGrainScale");
        self.birth_rim.read(t, "birthRim");
        self.impact_rim.read(t, "impactRim");
        self.impact_rim_time.read(t, "impactRimTime");
        self.shadow_width.read(t, "shadowWidth");
        self.shadow_offset.read(t, "shadowOffset");
        self.shadow_depth.read(t, "shadowDepth");
        self.shadow_pool.read(t, "shadowPool");
        self.shadow_edge.read(t, "shadowEdge");
        self.shadow_ragged.read(t, "shadowRagged");
        self.shadow_ragged_scale.read(t, "shadowRaggedScale");
        self.shadow_warp.read(t, "shadowWarp");
        self.shadow_wander.read(t, "shadowWander");
        self.shadow_sharp.read(t, "shadowSharp");
        self.shadow_relief.read(t, "shadowRelief");
        self.shadow_ambient.read(t, "shadowAmbient");
        self.shadow_opacity.read(t, "shadowOpacity");
        self.shadow_emissive.read(t, "shadowEmissive");
        self.shadow_mark_life.read(t, "shadowMarkLife");
        self.shadow_height.read(t, "shadowHeight");
        self.color_shadow.read(t, "colorShadow");
        self.color_shadow_deep.read(t, "colorShadowDeep");
        self.color_shadow_edge.read(t, "colorShadowEdge");
        self.color_shadow_front.read(t, "colorShadowFront");
        self.gloom_rate.read(t, "gloomRate");
        self.gloom_size.read(t, "gloomSize");
        self.gloom_speed.read(t, "gloomSpeed");
        self.gloom_lifetime.read(t, "gloomLifetime");
        self.gloom_opacity.read(t, "gloomOpacity");
        self.gloom_rise.read(t, "gloomRise");
        self.color_gloom_a.read(t, "colorGloomA");
        self.color_gloom_b.read(t, "colorGloomB");
        self.color_gloom_c.read(t, "colorGloomC");
        self.color_gloom_d.read(t, "colorGloomD");
        self.grit_rate.read(t, "gritRate");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.breach_grit.read(t, "breachGrit");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.impact_grit.read(t, "impactGrit");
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
