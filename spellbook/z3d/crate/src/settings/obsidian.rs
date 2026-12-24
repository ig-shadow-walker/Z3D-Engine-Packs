//! Obsidian Bloom's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `obsidian.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Obsidian {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hold_time: f32,
    pub fade_time: f32,
    pub shards: f32,
    pub cluster_share: f32,
    pub cluster_radius: f32,
    pub bloom_time: f32,
    pub rise_stagger: f32,
    pub ring_inner: f32,
    pub ring_outer: f32,
    pub radial_curve: f32,
    pub radial_jitter: f32,
    pub angle_jitter: f32,
    pub height_near: f32,
    pub blade_height: f32,
    pub height_curve: f32,
    pub height_jitter: f32,
    pub crown: f32,
    pub crown_power: f32,
    pub peak: f32,
    pub rubble: f32,
    pub rubble_scale: f32,
    pub rubble_spread: f32,
    pub blade_radius: f32,
    pub blade_radius2: f32,
    pub radius_curve: f32,
    pub radius_jitter: f32,
    pub lean: f32,
    pub lean_jitter: f32,
    pub lean_ramp: f32,
    pub lean_outward: f32,
    pub lean_forward: f32,
    pub twist: f32,
    pub tilt: f32,
    pub rise_time: f32,
    pub rise_overshoot: f32,
    pub settle: f32,
    pub spring_rate: f32,
    pub emerge_sink: f32,
    pub birth_scale: f32,
    pub birth_fade: f32,
    pub breach_at: f32,
    pub sink_depth: f32,
    pub face_sides: f32,
    pub face_rings: f32,
    pub face_arc: f32,
    pub tip_taper: f32,
    pub tip_curve: f32,
    pub tip_rise: f32,
    pub bulge: f32,
    pub dish: f32,
    pub dish_bias: f32,
    pub dish_stretch: f32,
    pub ripple: f32,
    pub ripple_pitch: f32,
    pub shear: f32,
    pub chip: f32,
    pub color_glass: Vec3,
    pub color_deep: Vec3,
    pub color_sheen: Vec3,
    pub color_bleed: Vec3,
    pub color_heat: Vec3,
    pub glass_rough: f32,
    pub glass_metal: f32,
    pub env_intensity: f32,
    pub glass_opacity: f32,
    pub fresnel: f32,
    pub fresnel_power: f32,
    pub glint: f32,
    pub glint_sharp: f32,
    pub bleed: f32,
    pub bleed_power: f32,
    pub heat: f32,
    pub heat_band: f32,
    pub banding: f32,
    pub band_scale: f32,
    pub emission: f32,
    pub break_time: f32,
    pub flakes: f32,
    pub flake_size: f32,
    pub flake_jitter: f32,
    pub flake_spawn_radius: f32,
    pub flake_spawn_height: f32,
    pub flake_speed: f32,
    pub flake_speed_jitter: f32,
    pub flake_spread: f32,
    pub flake_up: f32,
    pub flake_gravity: f32,
    pub flake_drag: f32,
    pub flake_spin: f32,
    pub flake_spin_jitter: f32,
    pub flake_life: f32,
    pub flake_shrink: f32,
    pub flake_shrink_power: f32,
    pub flake_floor: f32,
    pub flake_floor_spin: f32,
    pub color_flake_a: Vec3,
    pub color_flake_b: Vec3,
    pub color_flake_edge: Vec3,
    pub color_flake_scene: Vec3,
    pub flake_opacity: f32,
    pub flake_glow: f32,
    pub flake_rim: f32,
    pub flake_rim_power: f32,
    pub flake_shade: f32,
    pub flake_ambient: f32,
    pub flake_fade_start: f32,
    pub flake_soft: f32,
    pub flake_scene_mix: f32,
    pub flake_refract: f32,
    pub flake_saturation: f32,
    pub glaze_span: f32,
    pub glaze_height: f32,
    pub glaze_edge: f32,
    pub glaze_ragged: f32,
    pub glaze_ragged_scale: f32,
    pub glaze_warp: f32,
    pub glaze_relief: f32,
    pub glaze_normal_step: f32,
    pub glaze_ambient: f32,
    pub glaze_wrap: f32,
    pub glaze_specular: f32,
    pub glaze_gloss: f32,
    pub glaze_parallax: f32,
    pub glaze_detail: f32,
    pub glaze_flow: f32,
    pub glaze_sharp: f32,
    pub glaze_emissive: f32,
    pub glaze_opacity: f32,
    pub color_glaze_base: Vec3,
    pub color_glaze_edge: Vec3,
    pub color_glaze_glow: Vec3,
    pub color_glaze_deep: Vec3,
    pub breach_chips: f32,
    pub break_chips: f32,
    pub chip_size: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
    pub breach_ash: f32,
    pub break_ash: f32,
    pub ash_size: f32,
    pub ash_speed: f32,
    pub ash_lifetime: f32,
    pub ash_rise: f32,
    pub ash_opacity: f32,
    pub color_ash_a: Vec3,
    pub color_ash_b: Vec3,
    pub color_ash_c: Vec3,
    pub color_ash_d: Vec3,
    pub glint_rate: f32,
    pub glint_size: f32,
    pub glint_speed: f32,
    pub glint_lifetime: f32,
    pub glint_rise: f32,
    pub color_glint_a: Vec3,
    pub color_glint_b: Vec3,
    pub color_glint_c: Vec3,
    pub color_glint_d: Vec3,
    pub bloom_shake: f32,
    pub bloom_shake_time: f32,
    pub break_shake: f32,
    pub break_shake_time: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Obsidian {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.shards.read(t, "shards");
        self.cluster_share.read(t, "clusterShare");
        self.cluster_radius.read(t, "clusterRadius");
        self.bloom_time.read(t, "bloomTime");
        self.rise_stagger.read(t, "riseStagger");
        self.ring_inner.read(t, "ringInner");
        self.ring_outer.read(t, "ringOuter");
        self.radial_curve.read(t, "radialCurve");
        self.radial_jitter.read(t, "radialJitter");
        self.angle_jitter.read(t, "angleJitter");
        self.height_near.read(t, "heightNear");
        self.blade_height.read(t, "bladeHeight");
        self.height_curve.read(t, "heightCurve");
        self.height_jitter.read(t, "heightJitter");
        self.crown.read(t, "crown");
        self.crown_power.read(t, "crownPower");
        self.peak.read(t, "peak");
        self.rubble.read(t, "rubble");
        self.rubble_scale.read(t, "rubbleScale");
        self.rubble_spread.read(t, "rubbleSpread");
        self.blade_radius.read(t, "bladeRadius");
        self.blade_radius2.read(t, "bladeRadius2");
        self.radius_curve.read(t, "radiusCurve");
        self.radius_jitter.read(t, "radiusJitter");
        self.lean.read(t, "lean");
        self.lean_jitter.read(t, "leanJitter");
        self.lean_ramp.read(t, "leanRamp");
        self.lean_outward.read(t, "leanOutward");
        self.lean_forward.read(t, "leanForward");
        self.twist.read(t, "twist");
        self.tilt.read(t, "tilt");
        self.rise_time.read(t, "riseTime");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle.read(t, "settle");
        self.spring_rate.read(t, "springRate");
        self.emerge_sink.read(t, "emergeSink");
        self.birth_scale.read(t, "birthScale");
        self.birth_fade.read(t, "birthFade");
        self.breach_at.read(t, "breachAt");
        self.sink_depth.read(t, "sinkDepth");
        self.face_sides.read(t, "faceSides");
        self.face_rings.read(t, "faceRings");
        self.face_arc.read(t, "faceArc");
        self.tip_taper.read(t, "tipTaper");
        self.tip_curve.read(t, "tipCurve");
        self.tip_rise.read(t, "tipRise");
        self.bulge.read(t, "bulge");
        self.dish.read(t, "dish");
        self.dish_bias.read(t, "dishBias");
        self.dish_stretch.read(t, "dishStretch");
        self.ripple.read(t, "ripple");
        self.ripple_pitch.read(t, "ripplePitch");
        self.shear.read(t, "shear");
        self.chip.read(t, "chip");
        self.color_glass.read(t, "colorGlass");
        self.color_deep.read(t, "colorDeep");
        self.color_sheen.read(t, "colorSheen");
        self.color_bleed.read(t, "colorBleed");
        self.color_heat.read(t, "colorHeat");
        self.glass_rough.read(t, "glassRough");
        self.glass_metal.read(t, "glassMetal");
        self.env_intensity.read(t, "envIntensity");
        self.glass_opacity.read(t, "glassOpacity");
        self.fresnel.read(t, "fresnel");
        self.fresnel_power.read(t, "fresnelPower");
        self.glint.read(t, "glint");
        self.glint_sharp.read(t, "glintSharp");
        self.bleed.read(t, "bleed");
        self.bleed_power.read(t, "bleedPower");
        self.heat.read(t, "heat");
        self.heat_band.read(t, "heatBand");
        self.banding.read(t, "banding");
        self.band_scale.read(t, "bandScale");
        self.emission.read(t, "emission");
        self.break_time.read(t, "breakTime");
        self.flakes.read(t, "flakes");
        self.flake_size.read(t, "flakeSize");
        self.flake_jitter.read(t, "flakeJitter");
        self.flake_spawn_radius.read(t, "flakeSpawnRadius");
        self.flake_spawn_height.read(t, "flakeSpawnHeight");
        self.flake_speed.read(t, "flakeSpeed");
        self.flake_speed_jitter.read(t, "flakeSpeedJitter");
        self.flake_spread.read(t, "flakeSpread");
        self.flake_up.read(t, "flakeUp");
        self.flake_gravity.read(t, "flakeGravity");
        self.flake_drag.read(t, "flakeDrag");
        self.flake_spin.read(t, "flakeSpin");
        self.flake_spin_jitter.read(t, "flakeSpinJitter");
        self.flake_life.read(t, "flakeLife");
        self.flake_shrink.read(t, "flakeShrink");
        self.flake_shrink_power.read(t, "flakeShrinkPower");
        self.flake_floor.read(t, "flakeFloor");
        self.flake_floor_spin.read(t, "flakeFloorSpin");
        self.color_flake_a.read(t, "colorFlakeA");
        self.color_flake_b.read(t, "colorFlakeB");
        self.color_flake_edge.read(t, "colorFlakeEdge");
        self.color_flake_scene.read(t, "colorFlakeScene");
        self.flake_opacity.read(t, "flakeOpacity");
        self.flake_glow.read(t, "flakeGlow");
        self.flake_rim.read(t, "flakeRim");
        self.flake_rim_power.read(t, "flakeRimPower");
        self.flake_shade.read(t, "flakeShade");
        self.flake_ambient.read(t, "flakeAmbient");
        self.flake_fade_start.read(t, "flakeFadeStart");
        self.flake_soft.read(t, "flakeSoft");
        self.flake_scene_mix.read(t, "flakeSceneMix");
        self.flake_refract.read(t, "flakeRefract");
        self.flake_saturation.read(t, "flakeSaturation");
        self.glaze_span.read(t, "glazeSpan");
        self.glaze_height.read(t, "glazeHeight");
        self.glaze_edge.read(t, "glazeEdge");
        self.glaze_ragged.read(t, "glazeRagged");
        self.glaze_ragged_scale.read(t, "glazeRaggedScale");
        self.glaze_warp.read(t, "glazeWarp");
        self.glaze_relief.read(t, "glazeRelief");
        self.glaze_normal_step.read(t, "glazeNormalStep");
        self.glaze_ambient.read(t, "glazeAmbient");
        self.glaze_wrap.read(t, "glazeWrap");
        self.glaze_specular.read(t, "glazeSpecular");
        self.glaze_gloss.read(t, "glazeGloss");
        self.glaze_parallax.read(t, "glazeParallax");
        self.glaze_detail.read(t, "glazeDetail");
        self.glaze_flow.read(t, "glazeFlow");
        self.glaze_sharp.read(t, "glazeSharp");
        self.glaze_emissive.read(t, "glazeEmissive");
        self.glaze_opacity.read(t, "glazeOpacity");
        self.color_glaze_base.read(t, "colorGlazeBase");
        self.color_glaze_edge.read(t, "colorGlazeEdge");
        self.color_glaze_glow.read(t, "colorGlazeGlow");
        self.color_glaze_deep.read(t, "colorGlazeDeep");
        self.breach_chips.read(t, "breachChips");
        self.break_chips.read(t, "breakChips");
        self.chip_size.read(t, "chipSize");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
        self.breach_ash.read(t, "breachAsh");
        self.break_ash.read(t, "breakAsh");
        self.ash_size.read(t, "ashSize");
        self.ash_speed.read(t, "ashSpeed");
        self.ash_lifetime.read(t, "ashLifetime");
        self.ash_rise.read(t, "ashRise");
        self.ash_opacity.read(t, "ashOpacity");
        self.color_ash_a.read(t, "colorAshA");
        self.color_ash_b.read(t, "colorAshB");
        self.color_ash_c.read(t, "colorAshC");
        self.color_ash_d.read(t, "colorAshD");
        self.glint_rate.read(t, "glintRate");
        self.glint_size.read(t, "glintSize");
        self.glint_speed.read(t, "glintSpeed");
        self.glint_lifetime.read(t, "glintLifetime");
        self.glint_rise.read(t, "glintRise");
        self.color_glint_a.read(t, "colorGlintA");
        self.color_glint_b.read(t, "colorGlintB");
        self.color_glint_c.read(t, "colorGlintC");
        self.color_glint_d.read(t, "colorGlintD");
        self.bloom_shake.read(t, "bloomShake");
        self.bloom_shake_time.read(t, "bloomShakeTime");
        self.break_shake.read(t, "breakShake");
        self.break_shake_time.read(t, "breakShakeTime");
        self.rumble.read(t, "rumble");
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
