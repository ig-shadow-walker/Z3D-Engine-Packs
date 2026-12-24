//! Bloomburst's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `bloomburst.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Bloomburst {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub rise_time: f32,
    pub wave_time: f32,
    pub wave_stagger: f32,
    pub wave_invert: bool,
    pub unfurl_time: f32,
    pub hold_time: f32,
    pub release_time: f32,
    pub wither_time: f32,
    pub flowers: f32,
    pub core_share: f32,
    pub inner_frac: f32,
    pub radial_curve: f32,
    pub radial_jitter: f32,
    pub angle_jitter: f32,
    pub height_near: f32,
    pub height: f32,
    pub height_curve: f32,
    pub height_jitter: f32,
    pub stalk_radius: f32,
    pub stalk_radius_top: f32,
    pub radius_curve: f32,
    pub radius_jitter: f32,
    pub lean: f32,
    pub lean_jitter: f32,
    pub lean_ramp: f32,
    pub lean_outward: f32,
    pub lean_forward: f32,
    pub tilt: f32,
    pub twist: f32,
    pub rise_overshoot: f32,
    pub settle: f32,
    pub spring_rate: f32,
    pub emerge_sink: f32,
    pub birth_scale: f32,
    pub breach_at: f32,
    pub sink_depth: f32,
    pub petals: f32,
    pub petal_segments: f32,
    pub stalk_sides: f32,
    pub stem_frac: f32,
    pub stem_radius: f32,
    pub heart_radius: f32,
    pub petal_width: f32,
    pub petal_width_bias: f32,
    pub petal_taper: f32,
    pub petal_crease: f32,
    pub petal_cup: f32,
    pub bud_mid_out: f32,
    pub bud_mid_up: f32,
    pub bud_tip_out: f32,
    pub bud_tip_up: f32,
    pub open_mid_out: f32,
    pub open_mid_up: f32,
    pub open_tip_out: f32,
    pub open_tip_up: f32,
    pub unfurl_curve: f32,
    pub petal_stagger: f32,
    pub release_throw: f32,
    pub release_lift: f32,
    pub release_spin: f32,
    pub release_shrink: f32,
    pub stem_wilt: f32,
    pub color_stem: Vec3,
    pub color_petal_base: Vec3,
    pub color_petal_mid: Vec3,
    pub color_petal_tip: Vec3,
    pub color_vein: Vec3,
    pub color_heart: Vec3,
    pub veins: f32,
    pub vein_count: f32,
    pub grain: f32,
    pub grain_scale: f32,
    pub fresnel: f32,
    pub fresnel_power: f32,
    pub translucency: f32,
    pub translucency_power: f32,
    pub petal_glow: f32,
    pub edge_glow: f32,
    pub heart_glow: f32,
    pub birth_glow: f32,
    pub petal_opacity: f32,
    pub petal_roughness: f32,
    pub env_intensity: f32,
    pub pollen_radius: f32,
    pub pollen_swell: f32,
    pub pollen_lift: f32,
    pub pollen_base: f32,
    pub pollen_haze: f32,
    pub pollen_settle: f32,
    pub pollen_steps: f32,
    pub pollen_jitter: f32,
    pub pollen_contact: f32,
    pub pollen_margin: f32,
    pub pollen_round: f32,
    pub pollen_height_bias: f32,
    pub pollen_feather: f32,
    pub pollen_hollow: f32,
    pub pollen_throat: f32,
    pub pollen_density: f32,
    pub pollen_density_curve: f32,
    pub pollen_softness: f32,
    pub pollen_noise_frequency: f32,
    pub pollen_noise_strength: f32,
    pub pollen_noise_warp: f32,
    pub pollen_octaves: f32,
    pub pollen_detail: f32,
    pub pollen_flow_x: f32,
    pub pollen_flow_y: f32,
    pub pollen_flow_z: f32,
    pub pollen_jet: f32,
    pub pollen_rise: f32,
    pub pollen_swirl: f32,
    pub pollen_flatten: f32,
    pub pollen_absorption: f32,
    pub pollen_scatter: f32,
    pub pollen_ambient: f32,
    pub pollen_anisotropy: f32,
    pub pollen_emission: f32,
    pub pollen_emission_curve: f32,
    pub pollen_shadow_taps: f32,
    pub pollen_shadow_strength: f32,
    pub pollen_shadow_length: f32,
    pub pollen_opacity: f32,
    pub pollen_boil_rate: f32,
    pub pollen_boil_scale: f32,
    pub pollen_boil_size: f32,
    pub pollen_boil_pop: f32,
    pub pollen_boil_warp: f32,
    pub pollen_boil_depth: f32,
    pub pollen_boil_flash: f32,
    pub pollen_speck_density: f32,
    pub pollen_speck_scale: f32,
    pub pollen_speck_size: f32,
    pub pollen_speck_glow: f32,
    pub pollen_void_bite: f32,
    pub pollen_color_core: Vec3,
    pub pollen_color_mid: Vec3,
    pub pollen_color_edge: Vec3,
    pub pollen_color_deep: Vec3,
    pub pollen_color_light: Vec3,
    pub pollen_color_event: Vec3,
    pub pollen_color_speck: Vec3,
    pub pollen_rate: f32,
    pub pollen_size: f32,
    pub pollen_speed: f32,
    pub pollen_lifetime: f32,
    pub pollen_drift: f32,
    pub pollen_turbulence: f32,
    pub pollen_glow: f32,
    pub color_pollen_a: Vec3,
    pub color_pollen_b: Vec3,
    pub color_pollen_c: Vec3,
    pub color_pollen_d: Vec3,
    pub confetti_size: f32,
    pub confetti_speed: f32,
    pub confetti_lifetime: f32,
    pub confetti_gravity: f32,
    pub confetti_spin: f32,
    pub color_confetti_a: Vec3,
    pub color_confetti_b: Vec3,
    pub color_confetti_c: Vec3,
    pub color_confetti_d: Vec3,
    pub haze_rate: f32,
    pub haze_size: f32,
    pub haze_speed: f32,
    pub haze_lifetime: f32,
    pub haze_opacity: f32,
    pub haze_rise: f32,
    pub color_haze_a: Vec3,
    pub color_haze_b: Vec3,
    pub color_haze_c: Vec3,
    pub color_haze_d: Vec3,
    pub moss_radius: f32,
    pub moss_life: f32,
    pub moss_intensity: f32,
    pub moss_spread: f32,
    pub color_moss: Vec3,
    pub color_moss_edge: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_pollen: f32,
    pub burst_confetti: f32,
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
    pub light_height: f32,
}

impl SpellSettings for Bloomburst {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.rise_time.read(t, "riseTime");
        self.wave_time.read(t, "waveTime");
        self.wave_stagger.read(t, "waveStagger");
        self.wave_invert.read(t, "waveInvert");
        self.unfurl_time.read(t, "unfurlTime");
        self.hold_time.read(t, "holdTime");
        self.release_time.read(t, "releaseTime");
        self.wither_time.read(t, "witherTime");
        self.flowers.read(t, "flowers");
        self.core_share.read(t, "coreShare");
        self.inner_frac.read(t, "innerFrac");
        self.radial_curve.read(t, "radialCurve");
        self.radial_jitter.read(t, "radialJitter");
        self.angle_jitter.read(t, "angleJitter");
        self.height_near.read(t, "heightNear");
        self.height.read(t, "height");
        self.height_curve.read(t, "heightCurve");
        self.height_jitter.read(t, "heightJitter");
        self.stalk_radius.read(t, "stalkRadius");
        self.stalk_radius_top.read(t, "stalkRadiusTop");
        self.radius_curve.read(t, "radiusCurve");
        self.radius_jitter.read(t, "radiusJitter");
        self.lean.read(t, "lean");
        self.lean_jitter.read(t, "leanJitter");
        self.lean_ramp.read(t, "leanRamp");
        self.lean_outward.read(t, "leanOutward");
        self.lean_forward.read(t, "leanForward");
        self.tilt.read(t, "tilt");
        self.twist.read(t, "twist");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle.read(t, "settle");
        self.spring_rate.read(t, "springRate");
        self.emerge_sink.read(t, "emergeSink");
        self.birth_scale.read(t, "birthScale");
        self.breach_at.read(t, "breachAt");
        self.sink_depth.read(t, "sinkDepth");
        self.petals.read(t, "petals");
        self.petal_segments.read(t, "petalSegments");
        self.stalk_sides.read(t, "stalkSides");
        self.stem_frac.read(t, "stemFrac");
        self.stem_radius.read(t, "stemRadius");
        self.heart_radius.read(t, "heartRadius");
        self.petal_width.read(t, "petalWidth");
        self.petal_width_bias.read(t, "petalWidthBias");
        self.petal_taper.read(t, "petalTaper");
        self.petal_crease.read(t, "petalCrease");
        self.petal_cup.read(t, "petalCup");
        self.bud_mid_out.read(t, "budMidOut");
        self.bud_mid_up.read(t, "budMidUp");
        self.bud_tip_out.read(t, "budTipOut");
        self.bud_tip_up.read(t, "budTipUp");
        self.open_mid_out.read(t, "openMidOut");
        self.open_mid_up.read(t, "openMidUp");
        self.open_tip_out.read(t, "openTipOut");
        self.open_tip_up.read(t, "openTipUp");
        self.unfurl_curve.read(t, "unfurlCurve");
        self.petal_stagger.read(t, "petalStagger");
        self.release_throw.read(t, "releaseThrow");
        self.release_lift.read(t, "releaseLift");
        self.release_spin.read(t, "releaseSpin");
        self.release_shrink.read(t, "releaseShrink");
        self.stem_wilt.read(t, "stemWilt");
        self.color_stem.read(t, "colorStem");
        self.color_petal_base.read(t, "colorPetalBase");
        self.color_petal_mid.read(t, "colorPetalMid");
        self.color_petal_tip.read(t, "colorPetalTip");
        self.color_vein.read(t, "colorVein");
        self.color_heart.read(t, "colorHeart");
        self.veins.read(t, "veins");
        self.vein_count.read(t, "veinCount");
        self.grain.read(t, "grain");
        self.grain_scale.read(t, "grainScale");
        self.fresnel.read(t, "fresnel");
        self.fresnel_power.read(t, "fresnelPower");
        self.translucency.read(t, "translucency");
        self.translucency_power.read(t, "translucencyPower");
        self.petal_glow.read(t, "petalGlow");
        self.edge_glow.read(t, "edgeGlow");
        self.heart_glow.read(t, "heartGlow");
        self.birth_glow.read(t, "birthGlow");
        self.petal_opacity.read(t, "petalOpacity");
        self.petal_roughness.read(t, "petalRoughness");
        self.env_intensity.read(t, "envIntensity");
        self.pollen_radius.read(t, "pollenRadius");
        self.pollen_swell.read(t, "pollenSwell");
        self.pollen_lift.read(t, "pollenLift");
        self.pollen_base.read(t, "pollenBase");
        self.pollen_haze.read(t, "pollenHaze");
        self.pollen_settle.read(t, "pollenSettle");
        self.pollen_steps.read(t, "pollenSteps");
        self.pollen_jitter.read(t, "pollenJitter");
        self.pollen_contact.read(t, "pollenContact");
        self.pollen_margin.read(t, "pollenMargin");
        self.pollen_round.read(t, "pollenRound");
        self.pollen_height_bias.read(t, "pollenHeightBias");
        self.pollen_feather.read(t, "pollenFeather");
        self.pollen_hollow.read(t, "pollenHollow");
        self.pollen_throat.read(t, "pollenThroat");
        self.pollen_density.read(t, "pollenDensity");
        self.pollen_density_curve.read(t, "pollenDensityCurve");
        self.pollen_softness.read(t, "pollenSoftness");
        self.pollen_noise_frequency.read(t, "pollenNoiseFrequency");
        self.pollen_noise_strength.read(t, "pollenNoiseStrength");
        self.pollen_noise_warp.read(t, "pollenNoiseWarp");
        self.pollen_octaves.read(t, "pollenOctaves");
        self.pollen_detail.read(t, "pollenDetail");
        self.pollen_flow_x.read(t, "pollenFlowX");
        self.pollen_flow_y.read(t, "pollenFlowY");
        self.pollen_flow_z.read(t, "pollenFlowZ");
        self.pollen_jet.read(t, "pollenJet");
        self.pollen_rise.read(t, "pollenRise");
        self.pollen_swirl.read(t, "pollenSwirl");
        self.pollen_flatten.read(t, "pollenFlatten");
        self.pollen_absorption.read(t, "pollenAbsorption");
        self.pollen_scatter.read(t, "pollenScatter");
        self.pollen_ambient.read(t, "pollenAmbient");
        self.pollen_anisotropy.read(t, "pollenAnisotropy");
        self.pollen_emission.read(t, "pollenEmission");
        self.pollen_emission_curve.read(t, "pollenEmissionCurve");
        self.pollen_shadow_taps.read(t, "pollenShadowTaps");
        self.pollen_shadow_strength.read(t, "pollenShadowStrength");
        self.pollen_shadow_length.read(t, "pollenShadowLength");
        self.pollen_opacity.read(t, "pollenOpacity");
        self.pollen_boil_rate.read(t, "pollenBoilRate");
        self.pollen_boil_scale.read(t, "pollenBoilScale");
        self.pollen_boil_size.read(t, "pollenBoilSize");
        self.pollen_boil_pop.read(t, "pollenBoilPop");
        self.pollen_boil_warp.read(t, "pollenBoilWarp");
        self.pollen_boil_depth.read(t, "pollenBoilDepth");
        self.pollen_boil_flash.read(t, "pollenBoilFlash");
        self.pollen_speck_density.read(t, "pollenSpeckDensity");
        self.pollen_speck_scale.read(t, "pollenSpeckScale");
        self.pollen_speck_size.read(t, "pollenSpeckSize");
        self.pollen_speck_glow.read(t, "pollenSpeckGlow");
        self.pollen_void_bite.read(t, "pollenVoidBite");
        self.pollen_color_core.read(t, "pollenColorCore");
        self.pollen_color_mid.read(t, "pollenColorMid");
        self.pollen_color_edge.read(t, "pollenColorEdge");
        self.pollen_color_deep.read(t, "pollenColorDeep");
        self.pollen_color_light.read(t, "pollenColorLight");
        self.pollen_color_event.read(t, "pollenColorEvent");
        self.pollen_color_speck.read(t, "pollenColorSpeck");
        self.pollen_rate.read(t, "pollenRate");
        self.pollen_size.read(t, "pollenSize");
        self.pollen_speed.read(t, "pollenSpeed");
        self.pollen_lifetime.read(t, "pollenLifetime");
        self.pollen_drift.read(t, "pollenDrift");
        self.pollen_turbulence.read(t, "pollenTurbulence");
        self.pollen_glow.read(t, "pollenGlow");
        self.color_pollen_a.read(t, "colorPollenA");
        self.color_pollen_b.read(t, "colorPollenB");
        self.color_pollen_c.read(t, "colorPollenC");
        self.color_pollen_d.read(t, "colorPollenD");
        self.confetti_size.read(t, "confettiSize");
        self.confetti_speed.read(t, "confettiSpeed");
        self.confetti_lifetime.read(t, "confettiLifetime");
        self.confetti_gravity.read(t, "confettiGravity");
        self.confetti_spin.read(t, "confettiSpin");
        self.color_confetti_a.read(t, "colorConfettiA");
        self.color_confetti_b.read(t, "colorConfettiB");
        self.color_confetti_c.read(t, "colorConfettiC");
        self.color_confetti_d.read(t, "colorConfettiD");
        self.haze_rate.read(t, "hazeRate");
        self.haze_size.read(t, "hazeSize");
        self.haze_speed.read(t, "hazeSpeed");
        self.haze_lifetime.read(t, "hazeLifetime");
        self.haze_opacity.read(t, "hazeOpacity");
        self.haze_rise.read(t, "hazeRise");
        self.color_haze_a.read(t, "colorHazeA");
        self.color_haze_b.read(t, "colorHazeB");
        self.color_haze_c.read(t, "colorHazeC");
        self.color_haze_d.read(t, "colorHazeD");
        self.moss_radius.read(t, "mossRadius");
        self.moss_life.read(t, "mossLife");
        self.moss_intensity.read(t, "mossIntensity");
        self.moss_spread.read(t, "mossSpread");
        self.color_moss.read(t, "colorMoss");
        self.color_moss_edge.read(t, "colorMossEdge");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_pollen.read(t, "burstPollen");
        self.burst_confetti.read(t, "burstConfetti");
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
        self.light_height.read(t, "lightHeight");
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
