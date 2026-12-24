//! Hourglass's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `hourglass.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Hourglass {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_forward: f32,
    pub hand_height: f32,
    pub seat_time: f32,
    pub drain_time: f32,
    pub stall_time: f32,
    pub rise_time: f32,
    pub settle_time: f32,
    pub waist_height: f32,
    pub bulb_radius: f32,
    pub bulb_height: f32,
    pub bulb_empty: f32,
    pub pile_fill: f32,
    pub pile_max: f32,
    pub repose_angle: f32,
    pub neck_radius: f32,
    pub seed_fill: f32,
    pub hull_slack: f32,
    pub gravity_radius: f32,
    pub gravity_edge: f32,
    pub gravity_inside: f32,
    pub gravity_outside: f32,
    pub stream_jet: f32,
    pub stream_fall: f32,
    pub settle_jet: f32,
    pub settle_fall: f32,
    pub scour_turn: f32,
    pub sand_steps: f32,
    pub sand_jitter: f32,
    pub sand_contact: f32,
    pub sand_margin: f32,
    pub sand_round: f32,
    pub sand_height_bias: f32,
    pub sand_feather: f32,
    pub sand_hollow: f32,
    pub sand_throat: f32,
    pub sand_density: f32,
    pub sand_density_curve: f32,
    pub sand_softness: f32,
    pub sand_noise_frequency: f32,
    pub sand_noise_strength: f32,
    pub sand_noise_warp: f32,
    pub sand_octaves: f32,
    pub sand_detail: f32,
    pub sand_flow_x: f32,
    pub sand_flow_y: f32,
    pub sand_flow_z: f32,
    pub sand_jet: f32,
    pub sand_rise: f32,
    pub sand_swirl: f32,
    pub sand_flatten: f32,
    pub sand_absorption: f32,
    pub sand_scatter: f32,
    pub sand_ambient: f32,
    pub sand_anisotropy: f32,
    pub sand_emission: f32,
    pub sand_emission_curve: f32,
    pub sand_shadow_taps: f32,
    pub sand_shadow_strength: f32,
    pub sand_shadow_length: f32,
    pub sand_opacity: f32,
    pub sand_boil_rate: f32,
    pub sand_boil_scale: f32,
    pub sand_boil_size: f32,
    pub sand_boil_pop: f32,
    pub sand_boil_warp: f32,
    pub sand_boil_depth: f32,
    pub sand_boil_flash: f32,
    pub sand_speck_density: f32,
    pub sand_speck_scale: f32,
    pub sand_speck_size: f32,
    pub sand_speck_glow: f32,
    pub sand_void_bite: f32,
    pub sand_color_core: Vec3,
    pub sand_color_mid: Vec3,
    pub sand_color_edge: Vec3,
    pub sand_color_deep: Vec3,
    pub sand_color_light: Vec3,
    pub sand_color_event: Vec3,
    pub sand_color_speck: Vec3,
    pub dune_steps: f32,
    pub dune_jitter: f32,
    pub dune_contact: f32,
    pub dune_margin: f32,
    pub dune_round: f32,
    pub dune_height_bias: f32,
    pub dune_feather: f32,
    pub dune_hollow: f32,
    pub dune_throat: f32,
    pub dune_density: f32,
    pub dune_density_curve: f32,
    pub dune_softness: f32,
    pub dune_noise_frequency: f32,
    pub dune_noise_strength: f32,
    pub dune_noise_warp: f32,
    pub dune_octaves: f32,
    pub dune_detail: f32,
    pub dune_flow_x: f32,
    pub dune_flow_y: f32,
    pub dune_flow_z: f32,
    pub dune_jet: f32,
    pub dune_rise: f32,
    pub dune_swirl: f32,
    pub dune_flatten: f32,
    pub dune_absorption: f32,
    pub dune_scatter: f32,
    pub dune_ambient: f32,
    pub dune_anisotropy: f32,
    pub dune_emission: f32,
    pub dune_emission_curve: f32,
    pub dune_shadow_taps: f32,
    pub dune_shadow_strength: f32,
    pub dune_shadow_length: f32,
    pub dune_opacity: f32,
    pub dune_boil_rate: f32,
    pub dune_boil_scale: f32,
    pub dune_boil_size: f32,
    pub dune_boil_pop: f32,
    pub dune_boil_warp: f32,
    pub dune_boil_depth: f32,
    pub dune_boil_flash: f32,
    pub dune_speck_density: f32,
    pub dune_speck_scale: f32,
    pub dune_speck_size: f32,
    pub dune_speck_glow: f32,
    pub dune_void_bite: f32,
    pub dune_color_core: Vec3,
    pub dune_color_mid: Vec3,
    pub dune_color_edge: Vec3,
    pub dune_color_deep: Vec3,
    pub dune_color_light: Vec3,
    pub dune_color_event: Vec3,
    pub dune_color_speck: Vec3,
    pub scour_spread: f32,
    pub scour_edge: f32,
    pub scour_ragged: f32,
    pub scour_ragged_scale: f32,
    pub scour_warp: f32,
    pub scour_depth: f32,
    pub scour_lift: f32,
    pub scour_arms: f32,
    pub scour_swirl: f32,
    pub scour_sharp: f32,
    pub scour_detail: f32,
    pub scour_relief: f32,
    pub scour_normal_step: f32,
    pub scour_ambient: f32,
    pub scour_wrap: f32,
    pub scour_specular: f32,
    pub scour_gloss: f32,
    pub scour_parallax: f32,
    pub scour_emissive: f32,
    pub scour_turn_glow: f32,
    pub scour_opacity: f32,
    pub scour_height: f32,
    pub scour_depth_fade: f32,
    pub color_scour_base: Vec3,
    pub color_scour_edge: Vec3,
    pub color_scour_glow: Vec3,
    pub color_scour_deep: Vec3,
    pub grain_rate: f32,
    pub grain_size: f32,
    pub grain_speed: f32,
    pub grain_lifetime: f32,
    pub grain_gravity: f32,
    pub grain_spin: f32,
    pub grain_spread: f32,
    pub grain_burst: f32,
    pub color_grain_a: Vec3,
    pub color_grain_b: Vec3,
    pub color_grain_c: Vec3,
    pub color_grain_d: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_opacity: f32,
    pub dust_turbulence: f32,
    pub dust_spread: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub mote_glow: f32,
    pub mote_shell: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub seat_burst_size: f32,
    pub seat_burst_intensity: f32,
    pub warn_at: f32,
    pub warn_burst_size: f32,
    pub warn_burst_intensity: f32,
    pub warn_ring_radius: f32,
    pub warn_ring_intensity: f32,
    pub warn_flash: f32,
    pub turn_burst_size: f32,
    pub turn_burst_intensity: f32,
    pub turn_ring_radius: f32,
    pub turn_ring_intensity: f32,
    pub turn_flash: f32,
    pub seat_shake: f32,
    pub turn_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub color_seat_a: Vec3,
    pub color_seat_b: Vec3,
    pub color_seat_c: Vec3,
    pub color_warn_a: Vec3,
    pub color_warn_b: Vec3,
    pub color_warn_c: Vec3,
    pub color_turn_a: Vec3,
    pub color_turn_b: Vec3,
    pub color_turn_c: Vec3,
    pub color_warn_flash: Vec3,
    pub color_turn_flash: Vec3,
    pub color_ring_a: Vec3,
    pub color_ring_b: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_swell: f32,
    pub light_flicker: f32,
    pub light_tick_rate: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Hourglass {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_forward.read(t, "handForward");
        self.hand_height.read(t, "handHeight");
        self.seat_time.read(t, "seatTime");
        self.drain_time.read(t, "drainTime");
        self.stall_time.read(t, "stallTime");
        self.rise_time.read(t, "riseTime");
        self.settle_time.read(t, "settleTime");
        self.waist_height.read(t, "waistHeight");
        self.bulb_radius.read(t, "bulbRadius");
        self.bulb_height.read(t, "bulbHeight");
        self.bulb_empty.read(t, "bulbEmpty");
        self.pile_fill.read(t, "pileFill");
        self.pile_max.read(t, "pileMax");
        self.repose_angle.read(t, "reposeAngle");
        self.neck_radius.read(t, "neckRadius");
        self.seed_fill.read(t, "seedFill");
        self.hull_slack.read(t, "hullSlack");
        self.gravity_radius.read(t, "gravityRadius");
        self.gravity_edge.read(t, "gravityEdge");
        self.gravity_inside.read(t, "gravityInside");
        self.gravity_outside.read(t, "gravityOutside");
        self.stream_jet.read(t, "streamJet");
        self.stream_fall.read(t, "streamFall");
        self.settle_jet.read(t, "settleJet");
        self.settle_fall.read(t, "settleFall");
        self.scour_turn.read(t, "scourTurn");
        self.sand_steps.read(t, "sandSteps");
        self.sand_jitter.read(t, "sandJitter");
        self.sand_contact.read(t, "sandContact");
        self.sand_margin.read(t, "sandMargin");
        self.sand_round.read(t, "sandRound");
        self.sand_height_bias.read(t, "sandHeightBias");
        self.sand_feather.read(t, "sandFeather");
        self.sand_hollow.read(t, "sandHollow");
        self.sand_throat.read(t, "sandThroat");
        self.sand_density.read(t, "sandDensity");
        self.sand_density_curve.read(t, "sandDensityCurve");
        self.sand_softness.read(t, "sandSoftness");
        self.sand_noise_frequency.read(t, "sandNoiseFrequency");
        self.sand_noise_strength.read(t, "sandNoiseStrength");
        self.sand_noise_warp.read(t, "sandNoiseWarp");
        self.sand_octaves.read(t, "sandOctaves");
        self.sand_detail.read(t, "sandDetail");
        self.sand_flow_x.read(t, "sandFlowX");
        self.sand_flow_y.read(t, "sandFlowY");
        self.sand_flow_z.read(t, "sandFlowZ");
        self.sand_jet.read(t, "sandJet");
        self.sand_rise.read(t, "sandRise");
        self.sand_swirl.read(t, "sandSwirl");
        self.sand_flatten.read(t, "sandFlatten");
        self.sand_absorption.read(t, "sandAbsorption");
        self.sand_scatter.read(t, "sandScatter");
        self.sand_ambient.read(t, "sandAmbient");
        self.sand_anisotropy.read(t, "sandAnisotropy");
        self.sand_emission.read(t, "sandEmission");
        self.sand_emission_curve.read(t, "sandEmissionCurve");
        self.sand_shadow_taps.read(t, "sandShadowTaps");
        self.sand_shadow_strength.read(t, "sandShadowStrength");
        self.sand_shadow_length.read(t, "sandShadowLength");
        self.sand_opacity.read(t, "sandOpacity");
        self.sand_boil_rate.read(t, "sandBoilRate");
        self.sand_boil_scale.read(t, "sandBoilScale");
        self.sand_boil_size.read(t, "sandBoilSize");
        self.sand_boil_pop.read(t, "sandBoilPop");
        self.sand_boil_warp.read(t, "sandBoilWarp");
        self.sand_boil_depth.read(t, "sandBoilDepth");
        self.sand_boil_flash.read(t, "sandBoilFlash");
        self.sand_speck_density.read(t, "sandSpeckDensity");
        self.sand_speck_scale.read(t, "sandSpeckScale");
        self.sand_speck_size.read(t, "sandSpeckSize");
        self.sand_speck_glow.read(t, "sandSpeckGlow");
        self.sand_void_bite.read(t, "sandVoidBite");
        self.sand_color_core.read(t, "sandColorCore");
        self.sand_color_mid.read(t, "sandColorMid");
        self.sand_color_edge.read(t, "sandColorEdge");
        self.sand_color_deep.read(t, "sandColorDeep");
        self.sand_color_light.read(t, "sandColorLight");
        self.sand_color_event.read(t, "sandColorEvent");
        self.sand_color_speck.read(t, "sandColorSpeck");
        self.dune_steps.read(t, "duneSteps");
        self.dune_jitter.read(t, "duneJitter");
        self.dune_contact.read(t, "duneContact");
        self.dune_margin.read(t, "duneMargin");
        self.dune_round.read(t, "duneRound");
        self.dune_height_bias.read(t, "duneHeightBias");
        self.dune_feather.read(t, "duneFeather");
        self.dune_hollow.read(t, "duneHollow");
        self.dune_throat.read(t, "duneThroat");
        self.dune_density.read(t, "duneDensity");
        self.dune_density_curve.read(t, "duneDensityCurve");
        self.dune_softness.read(t, "duneSoftness");
        self.dune_noise_frequency.read(t, "duneNoiseFrequency");
        self.dune_noise_strength.read(t, "duneNoiseStrength");
        self.dune_noise_warp.read(t, "duneNoiseWarp");
        self.dune_octaves.read(t, "duneOctaves");
        self.dune_detail.read(t, "duneDetail");
        self.dune_flow_x.read(t, "duneFlowX");
        self.dune_flow_y.read(t, "duneFlowY");
        self.dune_flow_z.read(t, "duneFlowZ");
        self.dune_jet.read(t, "duneJet");
        self.dune_rise.read(t, "duneRise");
        self.dune_swirl.read(t, "duneSwirl");
        self.dune_flatten.read(t, "duneFlatten");
        self.dune_absorption.read(t, "duneAbsorption");
        self.dune_scatter.read(t, "duneScatter");
        self.dune_ambient.read(t, "duneAmbient");
        self.dune_anisotropy.read(t, "duneAnisotropy");
        self.dune_emission.read(t, "duneEmission");
        self.dune_emission_curve.read(t, "duneEmissionCurve");
        self.dune_shadow_taps.read(t, "duneShadowTaps");
        self.dune_shadow_strength.read(t, "duneShadowStrength");
        self.dune_shadow_length.read(t, "duneShadowLength");
        self.dune_opacity.read(t, "duneOpacity");
        self.dune_boil_rate.read(t, "duneBoilRate");
        self.dune_boil_scale.read(t, "duneBoilScale");
        self.dune_boil_size.read(t, "duneBoilSize");
        self.dune_boil_pop.read(t, "duneBoilPop");
        self.dune_boil_warp.read(t, "duneBoilWarp");
        self.dune_boil_depth.read(t, "duneBoilDepth");
        self.dune_boil_flash.read(t, "duneBoilFlash");
        self.dune_speck_density.read(t, "duneSpeckDensity");
        self.dune_speck_scale.read(t, "duneSpeckScale");
        self.dune_speck_size.read(t, "duneSpeckSize");
        self.dune_speck_glow.read(t, "duneSpeckGlow");
        self.dune_void_bite.read(t, "duneVoidBite");
        self.dune_color_core.read(t, "duneColorCore");
        self.dune_color_mid.read(t, "duneColorMid");
        self.dune_color_edge.read(t, "duneColorEdge");
        self.dune_color_deep.read(t, "duneColorDeep");
        self.dune_color_light.read(t, "duneColorLight");
        self.dune_color_event.read(t, "duneColorEvent");
        self.dune_color_speck.read(t, "duneColorSpeck");
        self.scour_spread.read(t, "scourSpread");
        self.scour_edge.read(t, "scourEdge");
        self.scour_ragged.read(t, "scourRagged");
        self.scour_ragged_scale.read(t, "scourRaggedScale");
        self.scour_warp.read(t, "scourWarp");
        self.scour_depth.read(t, "scourDepth");
        self.scour_lift.read(t, "scourLift");
        self.scour_arms.read(t, "scourArms");
        self.scour_swirl.read(t, "scourSwirl");
        self.scour_sharp.read(t, "scourSharp");
        self.scour_detail.read(t, "scourDetail");
        self.scour_relief.read(t, "scourRelief");
        self.scour_normal_step.read(t, "scourNormalStep");
        self.scour_ambient.read(t, "scourAmbient");
        self.scour_wrap.read(t, "scourWrap");
        self.scour_specular.read(t, "scourSpecular");
        self.scour_gloss.read(t, "scourGloss");
        self.scour_parallax.read(t, "scourParallax");
        self.scour_emissive.read(t, "scourEmissive");
        self.scour_turn_glow.read(t, "scourTurnGlow");
        self.scour_opacity.read(t, "scourOpacity");
        self.scour_height.read(t, "scourHeight");
        self.scour_depth_fade.read(t, "scourDepthFade");
        self.color_scour_base.read(t, "colorScourBase");
        self.color_scour_edge.read(t, "colorScourEdge");
        self.color_scour_glow.read(t, "colorScourGlow");
        self.color_scour_deep.read(t, "colorScourDeep");
        self.grain_rate.read(t, "grainRate");
        self.grain_size.read(t, "grainSize");
        self.grain_speed.read(t, "grainSpeed");
        self.grain_lifetime.read(t, "grainLifetime");
        self.grain_gravity.read(t, "grainGravity");
        self.grain_spin.read(t, "grainSpin");
        self.grain_spread.read(t, "grainSpread");
        self.grain_burst.read(t, "grainBurst");
        self.color_grain_a.read(t, "colorGrainA");
        self.color_grain_b.read(t, "colorGrainB");
        self.color_grain_c.read(t, "colorGrainC");
        self.color_grain_d.read(t, "colorGrainD");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.dust_spread.read(t, "dustSpread");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_glow.read(t, "moteGlow");
        self.mote_shell.read(t, "moteShell");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.seat_burst_size.read(t, "seatBurstSize");
        self.seat_burst_intensity.read(t, "seatBurstIntensity");
        self.warn_at.read(t, "warnAt");
        self.warn_burst_size.read(t, "warnBurstSize");
        self.warn_burst_intensity.read(t, "warnBurstIntensity");
        self.warn_ring_radius.read(t, "warnRingRadius");
        self.warn_ring_intensity.read(t, "warnRingIntensity");
        self.warn_flash.read(t, "warnFlash");
        self.turn_burst_size.read(t, "turnBurstSize");
        self.turn_burst_intensity.read(t, "turnBurstIntensity");
        self.turn_ring_radius.read(t, "turnRingRadius");
        self.turn_ring_intensity.read(t, "turnRingIntensity");
        self.turn_flash.read(t, "turnFlash");
        self.seat_shake.read(t, "seatShake");
        self.turn_shake.read(t, "turnShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.color_seat_a.read(t, "colorSeatA");
        self.color_seat_b.read(t, "colorSeatB");
        self.color_seat_c.read(t, "colorSeatC");
        self.color_warn_a.read(t, "colorWarnA");
        self.color_warn_b.read(t, "colorWarnB");
        self.color_warn_c.read(t, "colorWarnC");
        self.color_turn_a.read(t, "colorTurnA");
        self.color_turn_b.read(t, "colorTurnB");
        self.color_turn_c.read(t, "colorTurnC");
        self.color_warn_flash.read(t, "colorWarnFlash");
        self.color_turn_flash.read(t, "colorTurnFlash");
        self.color_ring_a.read(t, "colorRingA");
        self.color_ring_b.read(t, "colorRingB");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_swell.read(t, "lightSwell");
        self.light_flicker.read(t, "lightFlicker");
        self.light_tick_rate.read(t, "lightTickRate");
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
