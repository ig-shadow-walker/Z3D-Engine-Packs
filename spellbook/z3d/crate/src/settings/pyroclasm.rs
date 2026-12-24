//! Pyroclasm's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `pyroclasm.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Pyroclasm {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_forward: f32,
    pub hand_height: f32,
    pub collapse_time: f32,
    pub hold_time: f32,
    pub blast_time: f32,
    pub settle_time: f32,
    pub form_spread: f32,
    pub collapse_radius: f32,
    pub blast_spread: f32,
    pub hull_slack: f32,
    pub char_seat: f32,
    pub form_height: f32,
    pub compress_height: f32,
    pub blast_height: f32,
    pub blast_height_bias: f32,
    pub blast_density_curve: f32,
    pub blast_erosion: f32,
    pub blast_margin: f32,
    pub blast_density: f32,
    pub blast_rise: f32,
    pub ash_steps: f32,
    pub ash_jitter: f32,
    pub ash_contact: f32,
    pub ash_margin: f32,
    pub ash_round: f32,
    pub ash_height_bias: f32,
    pub ash_feather: f32,
    pub ash_hollow: f32,
    pub ash_throat: f32,
    pub ash_density: f32,
    pub ash_density_curve: f32,
    pub ash_softness: f32,
    pub ash_noise_frequency: f32,
    pub ash_noise_strength: f32,
    pub ash_noise_warp: f32,
    pub ash_octaves: f32,
    pub ash_detail: f32,
    pub ash_flow_x: f32,
    pub ash_flow_y: f32,
    pub ash_flow_z: f32,
    pub ash_jet: f32,
    pub ash_rise: f32,
    pub ash_swirl: f32,
    pub ash_flatten: f32,
    pub ash_absorption: f32,
    pub ash_scatter: f32,
    pub ash_ambient: f32,
    pub ash_anisotropy: f32,
    pub ash_emission: f32,
    pub ash_emission_curve: f32,
    pub ash_shadow_taps: f32,
    pub ash_shadow_strength: f32,
    pub ash_shadow_length: f32,
    pub ash_opacity: f32,
    pub ash_boil_rate: f32,
    pub ash_boil_scale: f32,
    pub ash_boil_size: f32,
    pub ash_boil_pop: f32,
    pub ash_boil_warp: f32,
    pub ash_boil_depth: f32,
    pub ash_boil_flash: f32,
    pub ash_speck_density: f32,
    pub ash_speck_scale: f32,
    pub ash_speck_size: f32,
    pub ash_speck_glow: f32,
    pub ash_void_bite: f32,
    pub ash_color_core: Vec3,
    pub ash_color_mid: Vec3,
    pub ash_color_edge: Vec3,
    pub ash_color_deep: Vec3,
    pub ash_color_light: Vec3,
    pub ash_color_event: Vec3,
    pub ash_color_speck: Vec3,
    pub haze_strength: f32,
    pub haze_width: f32,
    pub haze_height: f32,
    pub haze_lift: f32,
    pub haze_travel: f32,
    pub haze_frequency: f32,
    pub haze_speed: f32,
    pub haze_source_bias: f32,
    pub haze_spread: f32,
    pub haze_vertical: f32,
    pub haze_flicker: f32,
    pub haze_perspective: f32,
    pub haze_perspective_ref: f32,
    pub haze_depth_reject: f32,
    pub haze_depth_fade: f32,
    pub scorch_spread: f32,
    pub scorch_edge: f32,
    pub scorch_ragged: f32,
    pub scorch_ragged_scale: f32,
    pub scorch_warp: f32,
    pub scorch_depth: f32,
    pub scorch_lift: f32,
    pub scorch_arms: f32,
    pub scorch_swirl: f32,
    pub scorch_sharp: f32,
    pub scorch_detail: f32,
    pub scorch_turn: f32,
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
    pub color_scorch_base: Vec3,
    pub color_scorch_edge: Vec3,
    pub color_scorch_glow: Vec3,
    pub color_scorch_deep: Vec3,
    pub ember_rate: f32,
    pub ember_size: f32,
    pub ember_speed: f32,
    pub ember_lifetime: f32,
    pub ember_fall: f32,
    pub ember_turbulence: f32,
    pub ember_glow: f32,
    pub ember_inset: f32,
    pub ember_ceiling: f32,
    pub ember_burst: f32,
    pub color_ember_a: Vec3,
    pub color_ember_b: Vec3,
    pub color_ember_c: Vec3,
    pub color_ember_d: Vec3,
    pub pall_rate: f32,
    pub pall_size: f32,
    pub pall_speed: f32,
    pub pall_lifetime: f32,
    pub pall_rise: f32,
    pub pall_opacity: f32,
    pub pall_burst: f32,
    pub color_pall_a: Vec3,
    pub color_pall_b: Vec3,
    pub color_pall_c: Vec3,
    pub color_pall_d: Vec3,
    pub grit_rate: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub grit_burst: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub blast_burst_size: f32,
    pub blast_burst_intensity: f32,
    pub shock_radius: f32,
    pub cast_flash: f32,
    pub collapse_flash: f32,
    pub blast_flash: f32,
    pub impact_shake: f32,
    pub blast_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_cast_flash: Vec3,
    pub color_flash: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Pyroclasm {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_forward.read(t, "handForward");
        self.hand_height.read(t, "handHeight");
        self.collapse_time.read(t, "collapseTime");
        self.hold_time.read(t, "holdTime");
        self.blast_time.read(t, "blastTime");
        self.settle_time.read(t, "settleTime");
        self.form_spread.read(t, "formSpread");
        self.collapse_radius.read(t, "collapseRadius");
        self.blast_spread.read(t, "blastSpread");
        self.hull_slack.read(t, "hullSlack");
        self.char_seat.read(t, "charSeat");
        self.form_height.read(t, "formHeight");
        self.compress_height.read(t, "compressHeight");
        self.blast_height.read(t, "blastHeight");
        self.blast_height_bias.read(t, "blastHeightBias");
        self.blast_density_curve.read(t, "blastDensityCurve");
        self.blast_erosion.read(t, "blastErosion");
        self.blast_margin.read(t, "blastMargin");
        self.blast_density.read(t, "blastDensity");
        self.blast_rise.read(t, "blastRise");
        self.ash_steps.read(t, "ashSteps");
        self.ash_jitter.read(t, "ashJitter");
        self.ash_contact.read(t, "ashContact");
        self.ash_margin.read(t, "ashMargin");
        self.ash_round.read(t, "ashRound");
        self.ash_height_bias.read(t, "ashHeightBias");
        self.ash_feather.read(t, "ashFeather");
        self.ash_hollow.read(t, "ashHollow");
        self.ash_throat.read(t, "ashThroat");
        self.ash_density.read(t, "ashDensity");
        self.ash_density_curve.read(t, "ashDensityCurve");
        self.ash_softness.read(t, "ashSoftness");
        self.ash_noise_frequency.read(t, "ashNoiseFrequency");
        self.ash_noise_strength.read(t, "ashNoiseStrength");
        self.ash_noise_warp.read(t, "ashNoiseWarp");
        self.ash_octaves.read(t, "ashOctaves");
        self.ash_detail.read(t, "ashDetail");
        self.ash_flow_x.read(t, "ashFlowX");
        self.ash_flow_y.read(t, "ashFlowY");
        self.ash_flow_z.read(t, "ashFlowZ");
        self.ash_jet.read(t, "ashJet");
        self.ash_rise.read(t, "ashRise");
        self.ash_swirl.read(t, "ashSwirl");
        self.ash_flatten.read(t, "ashFlatten");
        self.ash_absorption.read(t, "ashAbsorption");
        self.ash_scatter.read(t, "ashScatter");
        self.ash_ambient.read(t, "ashAmbient");
        self.ash_anisotropy.read(t, "ashAnisotropy");
        self.ash_emission.read(t, "ashEmission");
        self.ash_emission_curve.read(t, "ashEmissionCurve");
        self.ash_shadow_taps.read(t, "ashShadowTaps");
        self.ash_shadow_strength.read(t, "ashShadowStrength");
        self.ash_shadow_length.read(t, "ashShadowLength");
        self.ash_opacity.read(t, "ashOpacity");
        self.ash_boil_rate.read(t, "ashBoilRate");
        self.ash_boil_scale.read(t, "ashBoilScale");
        self.ash_boil_size.read(t, "ashBoilSize");
        self.ash_boil_pop.read(t, "ashBoilPop");
        self.ash_boil_warp.read(t, "ashBoilWarp");
        self.ash_boil_depth.read(t, "ashBoilDepth");
        self.ash_boil_flash.read(t, "ashBoilFlash");
        self.ash_speck_density.read(t, "ashSpeckDensity");
        self.ash_speck_scale.read(t, "ashSpeckScale");
        self.ash_speck_size.read(t, "ashSpeckSize");
        self.ash_speck_glow.read(t, "ashSpeckGlow");
        self.ash_void_bite.read(t, "ashVoidBite");
        self.ash_color_core.read(t, "ashColorCore");
        self.ash_color_mid.read(t, "ashColorMid");
        self.ash_color_edge.read(t, "ashColorEdge");
        self.ash_color_deep.read(t, "ashColorDeep");
        self.ash_color_light.read(t, "ashColorLight");
        self.ash_color_event.read(t, "ashColorEvent");
        self.ash_color_speck.read(t, "ashColorSpeck");
        self.haze_strength.read(t, "hazeStrength");
        self.haze_width.read(t, "hazeWidth");
        self.haze_height.read(t, "hazeHeight");
        self.haze_lift.read(t, "hazeLift");
        self.haze_travel.read(t, "hazeTravel");
        self.haze_frequency.read(t, "hazeFrequency");
        self.haze_speed.read(t, "hazeSpeed");
        self.haze_source_bias.read(t, "hazeSourceBias");
        self.haze_spread.read(t, "hazeSpread");
        self.haze_vertical.read(t, "hazeVertical");
        self.haze_flicker.read(t, "hazeFlicker");
        self.haze_perspective.read(t, "hazePerspective");
        self.haze_perspective_ref.read(t, "hazePerspectiveRef");
        self.haze_depth_reject.read(t, "hazeDepthReject");
        self.haze_depth_fade.read(t, "hazeDepthFade");
        self.scorch_spread.read(t, "scorchSpread");
        self.scorch_edge.read(t, "scorchEdge");
        self.scorch_ragged.read(t, "scorchRagged");
        self.scorch_ragged_scale.read(t, "scorchRaggedScale");
        self.scorch_warp.read(t, "scorchWarp");
        self.scorch_depth.read(t, "scorchDepth");
        self.scorch_lift.read(t, "scorchLift");
        self.scorch_arms.read(t, "scorchArms");
        self.scorch_swirl.read(t, "scorchSwirl");
        self.scorch_sharp.read(t, "scorchSharp");
        self.scorch_detail.read(t, "scorchDetail");
        self.scorch_turn.read(t, "scorchTurn");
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
        self.color_scorch_base.read(t, "colorScorchBase");
        self.color_scorch_edge.read(t, "colorScorchEdge");
        self.color_scorch_glow.read(t, "colorScorchGlow");
        self.color_scorch_deep.read(t, "colorScorchDeep");
        self.ember_rate.read(t, "emberRate");
        self.ember_size.read(t, "emberSize");
        self.ember_speed.read(t, "emberSpeed");
        self.ember_lifetime.read(t, "emberLifetime");
        self.ember_fall.read(t, "emberFall");
        self.ember_turbulence.read(t, "emberTurbulence");
        self.ember_glow.read(t, "emberGlow");
        self.ember_inset.read(t, "emberInset");
        self.ember_ceiling.read(t, "emberCeiling");
        self.ember_burst.read(t, "emberBurst");
        self.color_ember_a.read(t, "colorEmberA");
        self.color_ember_b.read(t, "colorEmberB");
        self.color_ember_c.read(t, "colorEmberC");
        self.color_ember_d.read(t, "colorEmberD");
        self.pall_rate.read(t, "pallRate");
        self.pall_size.read(t, "pallSize");
        self.pall_speed.read(t, "pallSpeed");
        self.pall_lifetime.read(t, "pallLifetime");
        self.pall_rise.read(t, "pallRise");
        self.pall_opacity.read(t, "pallOpacity");
        self.pall_burst.read(t, "pallBurst");
        self.color_pall_a.read(t, "colorPallA");
        self.color_pall_b.read(t, "colorPallB");
        self.color_pall_c.read(t, "colorPallC");
        self.color_pall_d.read(t, "colorPallD");
        self.grit_rate.read(t, "gritRate");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.grit_burst.read(t, "gritBurst");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.blast_burst_size.read(t, "blastBurstSize");
        self.blast_burst_intensity.read(t, "blastBurstIntensity");
        self.shock_radius.read(t, "shockRadius");
        self.cast_flash.read(t, "castFlash");
        self.collapse_flash.read(t, "collapseFlash");
        self.blast_flash.read(t, "blastFlash");
        self.impact_shake.read(t, "impactShake");
        self.blast_shake.read(t, "blastShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.color_flash.read(t, "colorFlash");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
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
