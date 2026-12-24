//! Sporefall's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `sporefall.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Sporefall {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub seep_time: f32,
    pub hold_time: f32,
    pub disperse_time: f32,
    pub spore_radius: f32,
    pub spore_thickness: f32,
    pub spore_base: f32,
    pub spore_gather: f32,
    pub spore_heap: f32,
    pub spore_sink: f32,
    pub spore_creep: f32,
    pub spore_steps: f32,
    pub spore_jitter: f32,
    pub spore_contact: f32,
    pub spore_margin: f32,
    pub spore_round: f32,
    pub spore_height_bias: f32,
    pub spore_feather: f32,
    pub spore_hollow: f32,
    pub spore_throat: f32,
    pub spore_density: f32,
    pub spore_density_curve: f32,
    pub spore_softness: f32,
    pub spore_noise_frequency: f32,
    pub spore_noise_strength: f32,
    pub spore_noise_warp: f32,
    pub spore_octaves: f32,
    pub spore_detail: f32,
    pub spore_flow_x: f32,
    pub spore_flow_y: f32,
    pub spore_flow_z: f32,
    pub spore_jet: f32,
    pub spore_rise: f32,
    pub spore_swirl: f32,
    pub spore_flatten: f32,
    pub spore_absorption: f32,
    pub spore_scatter: f32,
    pub spore_ambient: f32,
    pub spore_anisotropy: f32,
    pub spore_emission: f32,
    pub spore_emission_curve: f32,
    pub spore_shadow_taps: f32,
    pub spore_shadow_strength: f32,
    pub spore_shadow_length: f32,
    pub spore_opacity: f32,
    pub spore_boil_rate: f32,
    pub spore_boil_scale: f32,
    pub spore_boil_size: f32,
    pub spore_boil_pop: f32,
    pub spore_boil_warp: f32,
    pub spore_boil_depth: f32,
    pub spore_boil_flash: f32,
    pub spore_speck_density: f32,
    pub spore_speck_scale: f32,
    pub spore_speck_size: f32,
    pub spore_speck_glow: f32,
    pub spore_void_bite: f32,
    pub spore_color_core: Vec3,
    pub spore_color_mid: Vec3,
    pub spore_color_edge: Vec3,
    pub spore_color_deep: Vec3,
    pub spore_color_light: Vec3,
    pub spore_color_event: Vec3,
    pub spore_color_speck: Vec3,
    pub pool_radius: f32,
    pub pool_height: f32,
    pub pool_edge: f32,
    pub pool_ragged: f32,
    pub pool_ragged_scale: f32,
    pub pool_warp: f32,
    pub pool_relief: f32,
    pub pool_ambient: f32,
    pub pool_specular: f32,
    pub pool_gloss: f32,
    pub pool_cell: f32,
    pub pool_depth: f32,
    pub pool_flow: f32,
    pub pool_swirl: f32,
    pub pool_detail: f32,
    pub pool_sharp: f32,
    pub pool_speed: f32,
    pub pool_emissive: f32,
    pub pool_opacity: f32,
    pub pool_depth_fade: f32,
    pub color_pool_base: Vec3,
    pub color_pool_edge: Vec3,
    pub color_pool_glow: Vec3,
    pub color_pool_deep: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_rise: f32,
    pub mote_drag: f32,
    pub mote_spread: f32,
    pub mote_speed_variance: f32,
    pub mote_birth_height: f32,
    pub mote_death_height: f32,
    pub mote_sag: f32,
    pub mote_turbulence: f32,
    pub mote_glow: f32,
    pub mote_inset: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub drift_rate: f32,
    pub drift_size: f32,
    pub drift_speed: f32,
    pub drift_lifetime: f32,
    pub drift_opacity: f32,
    pub drift_rise: f32,
    pub drift_inset: f32,
    pub color_drift_a: Vec3,
    pub color_drift_b: Vec3,
    pub color_drift_c: Vec3,
    pub color_drift_d: Vec3,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_motes: f32,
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
    pub light_height: f32,
    pub light_color: Vec3,
    pub light_breathe: f32,
    pub light_breathe_rate: f32,
}

impl SpellSettings for Sporefall {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.seep_time.read(t, "seepTime");
        self.hold_time.read(t, "holdTime");
        self.disperse_time.read(t, "disperseTime");
        self.spore_radius.read(t, "sporeRadius");
        self.spore_thickness.read(t, "sporeThickness");
        self.spore_base.read(t, "sporeBase");
        self.spore_gather.read(t, "sporeGather");
        self.spore_heap.read(t, "sporeHeap");
        self.spore_sink.read(t, "sporeSink");
        self.spore_creep.read(t, "sporeCreep");
        self.spore_steps.read(t, "sporeSteps");
        self.spore_jitter.read(t, "sporeJitter");
        self.spore_contact.read(t, "sporeContact");
        self.spore_margin.read(t, "sporeMargin");
        self.spore_round.read(t, "sporeRound");
        self.spore_height_bias.read(t, "sporeHeightBias");
        self.spore_feather.read(t, "sporeFeather");
        self.spore_hollow.read(t, "sporeHollow");
        self.spore_throat.read(t, "sporeThroat");
        self.spore_density.read(t, "sporeDensity");
        self.spore_density_curve.read(t, "sporeDensityCurve");
        self.spore_softness.read(t, "sporeSoftness");
        self.spore_noise_frequency.read(t, "sporeNoiseFrequency");
        self.spore_noise_strength.read(t, "sporeNoiseStrength");
        self.spore_noise_warp.read(t, "sporeNoiseWarp");
        self.spore_octaves.read(t, "sporeOctaves");
        self.spore_detail.read(t, "sporeDetail");
        self.spore_flow_x.read(t, "sporeFlowX");
        self.spore_flow_y.read(t, "sporeFlowY");
        self.spore_flow_z.read(t, "sporeFlowZ");
        self.spore_jet.read(t, "sporeJet");
        self.spore_rise.read(t, "sporeRise");
        self.spore_swirl.read(t, "sporeSwirl");
        self.spore_flatten.read(t, "sporeFlatten");
        self.spore_absorption.read(t, "sporeAbsorption");
        self.spore_scatter.read(t, "sporeScatter");
        self.spore_ambient.read(t, "sporeAmbient");
        self.spore_anisotropy.read(t, "sporeAnisotropy");
        self.spore_emission.read(t, "sporeEmission");
        self.spore_emission_curve.read(t, "sporeEmissionCurve");
        self.spore_shadow_taps.read(t, "sporeShadowTaps");
        self.spore_shadow_strength.read(t, "sporeShadowStrength");
        self.spore_shadow_length.read(t, "sporeShadowLength");
        self.spore_opacity.read(t, "sporeOpacity");
        self.spore_boil_rate.read(t, "sporeBoilRate");
        self.spore_boil_scale.read(t, "sporeBoilScale");
        self.spore_boil_size.read(t, "sporeBoilSize");
        self.spore_boil_pop.read(t, "sporeBoilPop");
        self.spore_boil_warp.read(t, "sporeBoilWarp");
        self.spore_boil_depth.read(t, "sporeBoilDepth");
        self.spore_boil_flash.read(t, "sporeBoilFlash");
        self.spore_speck_density.read(t, "sporeSpeckDensity");
        self.spore_speck_scale.read(t, "sporeSpeckScale");
        self.spore_speck_size.read(t, "sporeSpeckSize");
        self.spore_speck_glow.read(t, "sporeSpeckGlow");
        self.spore_void_bite.read(t, "sporeVoidBite");
        self.spore_color_core.read(t, "sporeColorCore");
        self.spore_color_mid.read(t, "sporeColorMid");
        self.spore_color_edge.read(t, "sporeColorEdge");
        self.spore_color_deep.read(t, "sporeColorDeep");
        self.spore_color_light.read(t, "sporeColorLight");
        self.spore_color_event.read(t, "sporeColorEvent");
        self.spore_color_speck.read(t, "sporeColorSpeck");
        self.pool_radius.read(t, "poolRadius");
        self.pool_height.read(t, "poolHeight");
        self.pool_edge.read(t, "poolEdge");
        self.pool_ragged.read(t, "poolRagged");
        self.pool_ragged_scale.read(t, "poolRaggedScale");
        self.pool_warp.read(t, "poolWarp");
        self.pool_relief.read(t, "poolRelief");
        self.pool_ambient.read(t, "poolAmbient");
        self.pool_specular.read(t, "poolSpecular");
        self.pool_gloss.read(t, "poolGloss");
        self.pool_cell.read(t, "poolCell");
        self.pool_depth.read(t, "poolDepth");
        self.pool_flow.read(t, "poolFlow");
        self.pool_swirl.read(t, "poolSwirl");
        self.pool_detail.read(t, "poolDetail");
        self.pool_sharp.read(t, "poolSharp");
        self.pool_speed.read(t, "poolSpeed");
        self.pool_emissive.read(t, "poolEmissive");
        self.pool_opacity.read(t, "poolOpacity");
        self.pool_depth_fade.read(t, "poolDepthFade");
        self.color_pool_base.read(t, "colorPoolBase");
        self.color_pool_edge.read(t, "colorPoolEdge");
        self.color_pool_glow.read(t, "colorPoolGlow");
        self.color_pool_deep.read(t, "colorPoolDeep");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_rise.read(t, "moteRise");
        self.mote_drag.read(t, "moteDrag");
        self.mote_spread.read(t, "moteSpread");
        self.mote_speed_variance.read(t, "moteSpeedVariance");
        self.mote_birth_height.read(t, "moteBirthHeight");
        self.mote_death_height.read(t, "moteDeathHeight");
        self.mote_sag.read(t, "moteSag");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_glow.read(t, "moteGlow");
        self.mote_inset.read(t, "moteInset");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.drift_rate.read(t, "driftRate");
        self.drift_size.read(t, "driftSize");
        self.drift_speed.read(t, "driftSpeed");
        self.drift_lifetime.read(t, "driftLifetime");
        self.drift_opacity.read(t, "driftOpacity");
        self.drift_rise.read(t, "driftRise");
        self.drift_inset.read(t, "driftInset");
        self.color_drift_a.read(t, "colorDriftA");
        self.color_drift_b.read(t, "colorDriftB");
        self.color_drift_c.read(t, "colorDriftC");
        self.color_drift_d.read(t, "colorDriftD");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_motes.read(t, "burstMotes");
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
        self.light_height.read(t, "lightHeight");
        self.light_color.read(t, "lightColor");
        self.light_breathe.read(t, "lightBreathe");
        self.light_breathe_rate.read(t, "lightBreatheRate");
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
