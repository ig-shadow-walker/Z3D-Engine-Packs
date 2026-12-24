//! Wyrm's Breath's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `dragonbreath.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Dragonbreath {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub hand_height: f32,
    pub end_height: f32,
    pub sustain_time: f32,
    pub fade_time: f32,
    pub reach: f32,
    pub dieback: f32,
    pub cone_flare: f32,
    pub cone_squash: f32,
    pub cone_slack: f32,
    pub flame_steps: f32,
    pub flame_jitter: f32,
    pub flame_contact: f32,
    pub flame_margin: f32,
    pub flame_round: f32,
    pub flame_height_bias: f32,
    pub flame_feather: f32,
    pub flame_hollow: f32,
    pub flame_throat: f32,
    pub flame_density: f32,
    pub flame_density_curve: f32,
    pub flame_softness: f32,
    pub flame_noise_frequency: f32,
    pub flame_noise_strength: f32,
    pub flame_noise_warp: f32,
    pub flame_octaves: f32,
    pub flame_detail: f32,
    pub flame_flow_x: f32,
    pub flame_flow_y: f32,
    pub flame_flow_z: f32,
    pub flame_jet: f32,
    pub flame_rise: f32,
    pub flame_swirl: f32,
    pub flame_flatten: f32,
    pub flame_absorption: f32,
    pub flame_scatter: f32,
    pub flame_ambient: f32,
    pub flame_anisotropy: f32,
    pub flame_emission: f32,
    pub flame_emission_curve: f32,
    pub flame_shadow_taps: f32,
    pub flame_shadow_strength: f32,
    pub flame_shadow_length: f32,
    pub flame_opacity: f32,
    pub flame_boil_rate: f32,
    pub flame_boil_scale: f32,
    pub flame_boil_size: f32,
    pub flame_boil_pop: f32,
    pub flame_boil_warp: f32,
    pub flame_boil_depth: f32,
    pub flame_boil_flash: f32,
    pub flame_speck_density: f32,
    pub flame_speck_scale: f32,
    pub flame_speck_size: f32,
    pub flame_speck_glow: f32,
    pub flame_void_bite: f32,
    pub flame_color_core: Vec3,
    pub flame_color_mid: Vec3,
    pub flame_color_edge: Vec3,
    pub flame_color_deep: Vec3,
    pub flame_color_light: Vec3,
    pub flame_color_event: Vec3,
    pub flame_color_speck: Vec3,
    pub scorch_width: f32,
    pub scorch_edge: f32,
    pub scorch_depth: f32,
    pub scorch_lift: f32,
    pub scorch_thickness: f32,
    pub scorch_seam: f32,
    pub scorch_cell: f32,
    pub scorch_wander: f32,
    pub scorch_ragged_scale: f32,
    pub scorch_sharp: f32,
    pub scorch_detail: f32,
    pub scorch_relief: f32,
    pub scorch_normal_step: f32,
    pub scorch_ambient: f32,
    pub scorch_wrap: f32,
    pub scorch_specular: f32,
    pub scorch_gloss: f32,
    pub scorch_parallax: f32,
    pub scorch_emissive: f32,
    pub scorch_opacity: f32,
    pub scorch_height: f32,
    pub scorch_depth_fade: f32,
    pub mark_rate: f32,
    pub mark_near: f32,
    pub color_scorch_base: Vec3,
    pub color_scorch_edge: Vec3,
    pub color_scorch_glow: Vec3,
    pub color_scorch_deep: Vec3,
    pub tongue_count: f32,
    pub tongue_start: f32,
    pub tongue_overshoot: f32,
    pub tongue_near: f32,
    pub tongue_fan: f32,
    pub tongue_spread_curve: f32,
    pub tongue_sag: f32,
    pub tongue_twist: f32,
    pub tongue_twist_speed: f32,
    pub tongue_converge: f32,
    pub tongue_lick_base: f32,
    pub tongue_lick_depth: f32,
    pub tongue_lick_speed: f32,
    pub tongue_tip_length: f32,
    pub tongue_tip_glow: f32,
    pub tongue_fade_start: f32,
    pub tongue_fade_end: f32,
    pub tongue_taper_start: f32,
    pub tongue_taper_end: f32,
    pub tongue_kink: f32,
    pub tongue_width_scale: f32,
    pub tongue_dim: f32,
    pub tongue_ground_damp: f32,
    pub tongue_floor: f32,
    pub tongue_width: f32,
    pub tongue_glow_width: f32,
    pub tongue_glow_opacity: f32,
    pub tongue_jitter: f32,
    pub tongue_jitter_scale: f32,
    pub tongue_octaves: f32,
    pub tongue_jitter_falloff: f32,
    pub tongue_crawl: f32,
    pub tongue_pinch: f32,
    pub tongue_restrike: f32,
    pub tongue_flicker: f32,
    pub tongue_flicker_speed: f32,
    pub tongue_strand_flash: f32,
    pub tongue_core_sharp: f32,
    pub tongue_glow_falloff: f32,
    pub tongue_soft_fade: f32,
    pub tongue_opacity: f32,
    pub tongue_glow: f32,
    pub color_tongue_core: Vec3,
    pub color_tongue_inner: Vec3,
    pub color_tongue_outer: Vec3,
    pub color_tongue_halo: Vec3,
    pub ember_rate: f32,
    pub ember_size: f32,
    pub ember_speed: f32,
    pub ember_lifetime: f32,
    pub ember_gravity: f32,
    pub ember_stretch: f32,
    pub ember_spread: f32,
    pub ember_glow: f32,
    pub color_ember_a: Vec3,
    pub color_ember_b: Vec3,
    pub color_ember_c: Vec3,
    pub color_ember_d: Vec3,
    pub drip_rate: f32,
    pub drip_size: f32,
    pub drip_speed: f32,
    pub drip_lifetime: f32,
    pub drip_gravity: f32,
    pub drip_turbulence: f32,
    pub drip_glow: f32,
    pub drip_seat: f32,
    pub color_drip_a: Vec3,
    pub color_drip_b: Vec3,
    pub color_drip_c: Vec3,
    pub color_drip_d: Vec3,
    pub smoke_rate: f32,
    pub smoke_size: f32,
    pub smoke_speed: f32,
    pub smoke_lifetime: f32,
    pub smoke_rise: f32,
    pub smoke_opacity: f32,
    pub color_smoke_a: Vec3,
    pub color_smoke_b: Vec3,
    pub color_smoke_c: Vec3,
    pub color_smoke_d: Vec3,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub impact_flash: f32,
    pub mouth_burst_size: f32,
    pub mouth_burst_intensity: f32,
    pub mouth_burst_rate: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_cast_flash: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_span: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Dragonbreath {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.hand_height.read(t, "handHeight");
        self.end_height.read(t, "endHeight");
        self.sustain_time.read(t, "sustainTime");
        self.fade_time.read(t, "fadeTime");
        self.reach.read(t, "reach");
        self.dieback.read(t, "dieback");
        self.cone_flare.read(t, "coneFlare");
        self.cone_squash.read(t, "coneSquash");
        self.cone_slack.read(t, "coneSlack");
        self.flame_steps.read(t, "flameSteps");
        self.flame_jitter.read(t, "flameJitter");
        self.flame_contact.read(t, "flameContact");
        self.flame_margin.read(t, "flameMargin");
        self.flame_round.read(t, "flameRound");
        self.flame_height_bias.read(t, "flameHeightBias");
        self.flame_feather.read(t, "flameFeather");
        self.flame_hollow.read(t, "flameHollow");
        self.flame_throat.read(t, "flameThroat");
        self.flame_density.read(t, "flameDensity");
        self.flame_density_curve.read(t, "flameDensityCurve");
        self.flame_softness.read(t, "flameSoftness");
        self.flame_noise_frequency.read(t, "flameNoiseFrequency");
        self.flame_noise_strength.read(t, "flameNoiseStrength");
        self.flame_noise_warp.read(t, "flameNoiseWarp");
        self.flame_octaves.read(t, "flameOctaves");
        self.flame_detail.read(t, "flameDetail");
        self.flame_flow_x.read(t, "flameFlowX");
        self.flame_flow_y.read(t, "flameFlowY");
        self.flame_flow_z.read(t, "flameFlowZ");
        self.flame_jet.read(t, "flameJet");
        self.flame_rise.read(t, "flameRise");
        self.flame_swirl.read(t, "flameSwirl");
        self.flame_flatten.read(t, "flameFlatten");
        self.flame_absorption.read(t, "flameAbsorption");
        self.flame_scatter.read(t, "flameScatter");
        self.flame_ambient.read(t, "flameAmbient");
        self.flame_anisotropy.read(t, "flameAnisotropy");
        self.flame_emission.read(t, "flameEmission");
        self.flame_emission_curve.read(t, "flameEmissionCurve");
        self.flame_shadow_taps.read(t, "flameShadowTaps");
        self.flame_shadow_strength.read(t, "flameShadowStrength");
        self.flame_shadow_length.read(t, "flameShadowLength");
        self.flame_opacity.read(t, "flameOpacity");
        self.flame_boil_rate.read(t, "flameBoilRate");
        self.flame_boil_scale.read(t, "flameBoilScale");
        self.flame_boil_size.read(t, "flameBoilSize");
        self.flame_boil_pop.read(t, "flameBoilPop");
        self.flame_boil_warp.read(t, "flameBoilWarp");
        self.flame_boil_depth.read(t, "flameBoilDepth");
        self.flame_boil_flash.read(t, "flameBoilFlash");
        self.flame_speck_density.read(t, "flameSpeckDensity");
        self.flame_speck_scale.read(t, "flameSpeckScale");
        self.flame_speck_size.read(t, "flameSpeckSize");
        self.flame_speck_glow.read(t, "flameSpeckGlow");
        self.flame_void_bite.read(t, "flameVoidBite");
        self.flame_color_core.read(t, "flameColorCore");
        self.flame_color_mid.read(t, "flameColorMid");
        self.flame_color_edge.read(t, "flameColorEdge");
        self.flame_color_deep.read(t, "flameColorDeep");
        self.flame_color_light.read(t, "flameColorLight");
        self.flame_color_event.read(t, "flameColorEvent");
        self.flame_color_speck.read(t, "flameColorSpeck");
        self.scorch_width.read(t, "scorchWidth");
        self.scorch_edge.read(t, "scorchEdge");
        self.scorch_depth.read(t, "scorchDepth");
        self.scorch_lift.read(t, "scorchLift");
        self.scorch_thickness.read(t, "scorchThickness");
        self.scorch_seam.read(t, "scorchSeam");
        self.scorch_cell.read(t, "scorchCell");
        self.scorch_wander.read(t, "scorchWander");
        self.scorch_ragged_scale.read(t, "scorchRaggedScale");
        self.scorch_sharp.read(t, "scorchSharp");
        self.scorch_detail.read(t, "scorchDetail");
        self.scorch_relief.read(t, "scorchRelief");
        self.scorch_normal_step.read(t, "scorchNormalStep");
        self.scorch_ambient.read(t, "scorchAmbient");
        self.scorch_wrap.read(t, "scorchWrap");
        self.scorch_specular.read(t, "scorchSpecular");
        self.scorch_gloss.read(t, "scorchGloss");
        self.scorch_parallax.read(t, "scorchParallax");
        self.scorch_emissive.read(t, "scorchEmissive");
        self.scorch_opacity.read(t, "scorchOpacity");
        self.scorch_height.read(t, "scorchHeight");
        self.scorch_depth_fade.read(t, "scorchDepthFade");
        self.mark_rate.read(t, "markRate");
        self.mark_near.read(t, "markNear");
        self.color_scorch_base.read(t, "colorScorchBase");
        self.color_scorch_edge.read(t, "colorScorchEdge");
        self.color_scorch_glow.read(t, "colorScorchGlow");
        self.color_scorch_deep.read(t, "colorScorchDeep");
        self.tongue_count.read(t, "tongueCount");
        self.tongue_start.read(t, "tongueStart");
        self.tongue_overshoot.read(t, "tongueOvershoot");
        self.tongue_near.read(t, "tongueNear");
        self.tongue_fan.read(t, "tongueFan");
        self.tongue_spread_curve.read(t, "tongueSpreadCurve");
        self.tongue_sag.read(t, "tongueSag");
        self.tongue_twist.read(t, "tongueTwist");
        self.tongue_twist_speed.read(t, "tongueTwistSpeed");
        self.tongue_converge.read(t, "tongueConverge");
        self.tongue_lick_base.read(t, "tongueLickBase");
        self.tongue_lick_depth.read(t, "tongueLickDepth");
        self.tongue_lick_speed.read(t, "tongueLickSpeed");
        self.tongue_tip_length.read(t, "tongueTipLength");
        self.tongue_tip_glow.read(t, "tongueTipGlow");
        self.tongue_fade_start.read(t, "tongueFadeStart");
        self.tongue_fade_end.read(t, "tongueFadeEnd");
        self.tongue_taper_start.read(t, "tongueTaperStart");
        self.tongue_taper_end.read(t, "tongueTaperEnd");
        self.tongue_kink.read(t, "tongueKink");
        self.tongue_width_scale.read(t, "tongueWidthScale");
        self.tongue_dim.read(t, "tongueDim");
        self.tongue_ground_damp.read(t, "tongueGroundDamp");
        self.tongue_floor.read(t, "tongueFloor");
        self.tongue_width.read(t, "tongueWidth");
        self.tongue_glow_width.read(t, "tongueGlowWidth");
        self.tongue_glow_opacity.read(t, "tongueGlowOpacity");
        self.tongue_jitter.read(t, "tongueJitter");
        self.tongue_jitter_scale.read(t, "tongueJitterScale");
        self.tongue_octaves.read(t, "tongueOctaves");
        self.tongue_jitter_falloff.read(t, "tongueJitterFalloff");
        self.tongue_crawl.read(t, "tongueCrawl");
        self.tongue_pinch.read(t, "tonguePinch");
        self.tongue_restrike.read(t, "tongueRestrike");
        self.tongue_flicker.read(t, "tongueFlicker");
        self.tongue_flicker_speed.read(t, "tongueFlickerSpeed");
        self.tongue_strand_flash.read(t, "tongueStrandFlash");
        self.tongue_core_sharp.read(t, "tongueCoreSharp");
        self.tongue_glow_falloff.read(t, "tongueGlowFalloff");
        self.tongue_soft_fade.read(t, "tongueSoftFade");
        self.tongue_opacity.read(t, "tongueOpacity");
        self.tongue_glow.read(t, "tongueGlow");
        self.color_tongue_core.read(t, "colorTongueCore");
        self.color_tongue_inner.read(t, "colorTongueInner");
        self.color_tongue_outer.read(t, "colorTongueOuter");
        self.color_tongue_halo.read(t, "colorTongueHalo");
        self.ember_rate.read(t, "emberRate");
        self.ember_size.read(t, "emberSize");
        self.ember_speed.read(t, "emberSpeed");
        self.ember_lifetime.read(t, "emberLifetime");
        self.ember_gravity.read(t, "emberGravity");
        self.ember_stretch.read(t, "emberStretch");
        self.ember_spread.read(t, "emberSpread");
        self.ember_glow.read(t, "emberGlow");
        self.color_ember_a.read(t, "colorEmberA");
        self.color_ember_b.read(t, "colorEmberB");
        self.color_ember_c.read(t, "colorEmberC");
        self.color_ember_d.read(t, "colorEmberD");
        self.drip_rate.read(t, "dripRate");
        self.drip_size.read(t, "dripSize");
        self.drip_speed.read(t, "dripSpeed");
        self.drip_lifetime.read(t, "dripLifetime");
        self.drip_gravity.read(t, "dripGravity");
        self.drip_turbulence.read(t, "dripTurbulence");
        self.drip_glow.read(t, "dripGlow");
        self.drip_seat.read(t, "dripSeat");
        self.color_drip_a.read(t, "colorDripA");
        self.color_drip_b.read(t, "colorDripB");
        self.color_drip_c.read(t, "colorDripC");
        self.color_drip_d.read(t, "colorDripD");
        self.smoke_rate.read(t, "smokeRate");
        self.smoke_size.read(t, "smokeSize");
        self.smoke_speed.read(t, "smokeSpeed");
        self.smoke_lifetime.read(t, "smokeLifetime");
        self.smoke_rise.read(t, "smokeRise");
        self.smoke_opacity.read(t, "smokeOpacity");
        self.color_smoke_a.read(t, "colorSmokeA");
        self.color_smoke_b.read(t, "colorSmokeB");
        self.color_smoke_c.read(t, "colorSmokeC");
        self.color_smoke_d.read(t, "colorSmokeD");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.impact_flash.read(t, "impactFlash");
        self.mouth_burst_size.read(t, "mouthBurstSize");
        self.mouth_burst_intensity.read(t, "mouthBurstIntensity");
        self.mouth_burst_rate.read(t, "mouthBurstRate");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.color_flash.read(t, "colorFlash");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_span.read(t, "lightSpan");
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
