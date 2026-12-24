//! Undertow's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `undertow.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Undertow {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub pull_time: f32,
    pub close_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub swirl: f32,
    pub drain: f32,
    pub core_radius: f32,
    pub spin_up: f32,
    pub flow_sample_at: f32,
    pub eddy_share: f32,
    pub radial_fall: f32,
    pub pool_height: f32,
    pub pool_fill: f32,
    pub pool_round: f32,
    pub pool_edge: f32,
    pub pool_ragged: f32,
    pub pool_ragged_scale: f32,
    pub pool_opacity: f32,
    pub contact_fade: f32,
    pub open_curve: f32,
    pub swell_amp_a: f32,
    pub swell_amp_b: f32,
    pub swell_amp_c: f32,
    pub swell_amp_d: f32,
    pub swell_length_a: f32,
    pub swell_length_b: f32,
    pub swell_length_c: f32,
    pub swell_length_d: f32,
    pub swell_speed_a: f32,
    pub swell_speed_b: f32,
    pub swell_speed_c: f32,
    pub swell_speed_d: f32,
    pub swell_angle_a: f32,
    pub swell_angle_b: f32,
    pub swell_angle_c: f32,
    pub swell_angle_d: f32,
    pub steepness: f32,
    pub chop: f32,
    pub chop_scale: f32,
    pub chop_speed: f32,
    pub detail: f32,
    pub detail_scale: f32,
    pub detail_speed: f32,
    pub ripple_amp: f32,
    pub ripple_speed: f32,
    pub ripple_length: f32,
    pub ripple_width: f32,
    pub ripple_decay: f32,
    pub ripple_spread: f32,
    pub ripple_rate: f32,
    pub foam: f32,
    pub foam_scale: f32,
    pub foam_sharp: f32,
    pub foam_crest: f32,
    pub foam_speed: f32,
    pub foam_gate_low: f32,
    pub foam_gate_high: f32,
    pub pool_depth: f32,
    pub depth_tint: f32,
    pub translucency: f32,
    pub ambient: f32,
    pub specular: f32,
    pub shininess: f32,
    pub fresnel: f32,
    pub env_intensity: f32,
    pub sky_intensity: f32,
    pub glow: f32,
    pub normal_eps: f32,
    pub color_deep: Vec3,
    pub color_shallow: Vec3,
    pub color_foam: Vec3,
    pub color_spec: Vec3,
    pub color_sky: Vec3,
    pub net_height: f32,
    pub net_depth_bias: f32,
    pub net_ior: f32,
    pub net_dispersion: f32,
    pub net_step: f32,
    pub net_absorb: f32,
    pub net_fold_floor: f32,
    pub net_threshold: f32,
    pub net_gain: f32,
    pub net_sharp: f32,
    pub net_rolloff: f32,
    pub net_penumbra: f32,
    pub net_reach: f32,
    pub net_wash: f32,
    pub net_fringe_at: f32,
    pub net_emissive: f32,
    pub net_opacity: f32,
    pub net_depth_fade: f32,
    pub color_net: Vec3,
    pub color_fringe: Vec3,
    pub color_wash: Vec3,
    pub debris_count: f32,
    pub debris_size: f32,
    pub debris_aspect: f32,
    pub debris_size_jitter: f32,
    pub debris_lattice_x: f32,
    pub debris_lattice_y: f32,
    pub debris_lattice_z: f32,
    pub debris_spacing_side: f32,
    pub debris_spacing_up: f32,
    pub debris_lag: f32,
    pub debris_jitter: f32,
    pub debris_churn: f32,
    pub debris_breathe: f32,
    pub debris_breathe_rate: f32,
    pub debris_wander: f32,
    pub debris_wander_scale: f32,
    pub debris_wander_speed: f32,
    pub debris_gather: f32,
    pub debris_sink_rim: f32,
    pub debris_sink_core: f32,
    pub debris_bank: f32,
    pub debris_bank_max: f32,
    pub debris_curl: f32,
    pub debris_billboard: f32,
    pub debris_edge_stretch: f32,
    pub debris_edge_gain: f32,
    pub debris_fade_in: f32,
    pub debris_fade_out: f32,
    pub debris_reveal_spread: f32,
    pub debris_lit: f32,
    pub debris_tint: f32,
    pub debris_tint_jitter: f32,
    pub debris_tint_along: f32,
    pub debris_opacity: f32,
    pub debris_glow: f32,
    pub debris_soft_fade: f32,
    pub color_debris_a: Vec3,
    pub color_debris_b: Vec3,
    pub color_debris_c: Vec3,
    pub color_debris_d: Vec3,
    pub spume_rate: f32,
    pub spume_size: f32,
    pub spume_speed: f32,
    pub spume_lifetime: f32,
    pub spume_gravity: f32,
    pub spume_at: f32,
    pub color_spume_a: Vec3,
    pub color_spume_b: Vec3,
    pub color_spume_c: Vec3,
    pub color_spume_d: Vec3,
    pub mist_rate: f32,
    pub mist_size: f32,
    pub mist_speed: f32,
    pub mist_lifetime: f32,
    pub mist_rise: f32,
    pub mist_opacity: f32,
    pub mist_turbulence: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub grit_rate: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub rim_rate: f32,
    pub rim_radius: f32,
    pub rim_life: f32,
    pub rim_intensity: f32,
    pub color_rim_a: Vec3,
    pub color_rim_b: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_spume: f32,
    pub burst_grit: f32,
    pub burst_ripples: f32,
    pub shock_radius: f32,
    pub open_shake: f32,
    pub shake_duration: f32,
    pub open_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Undertow {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.pull_time.read(t, "pullTime");
        self.close_time.read(t, "closeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.swirl.read(t, "swirl");
        self.drain.read(t, "drain");
        self.core_radius.read(t, "coreRadius");
        self.spin_up.read(t, "spinUp");
        self.flow_sample_at.read(t, "flowSampleAt");
        self.eddy_share.read(t, "eddyShare");
        self.radial_fall.read(t, "radialFall");
        self.pool_height.read(t, "poolHeight");
        self.pool_fill.read(t, "poolFill");
        self.pool_round.read(t, "poolRound");
        self.pool_edge.read(t, "poolEdge");
        self.pool_ragged.read(t, "poolRagged");
        self.pool_ragged_scale.read(t, "poolRaggedScale");
        self.pool_opacity.read(t, "poolOpacity");
        self.contact_fade.read(t, "contactFade");
        self.open_curve.read(t, "openCurve");
        self.swell_amp_a.read(t, "swellAmpA");
        self.swell_amp_b.read(t, "swellAmpB");
        self.swell_amp_c.read(t, "swellAmpC");
        self.swell_amp_d.read(t, "swellAmpD");
        self.swell_length_a.read(t, "swellLengthA");
        self.swell_length_b.read(t, "swellLengthB");
        self.swell_length_c.read(t, "swellLengthC");
        self.swell_length_d.read(t, "swellLengthD");
        self.swell_speed_a.read(t, "swellSpeedA");
        self.swell_speed_b.read(t, "swellSpeedB");
        self.swell_speed_c.read(t, "swellSpeedC");
        self.swell_speed_d.read(t, "swellSpeedD");
        self.swell_angle_a.read(t, "swellAngleA");
        self.swell_angle_b.read(t, "swellAngleB");
        self.swell_angle_c.read(t, "swellAngleC");
        self.swell_angle_d.read(t, "swellAngleD");
        self.steepness.read(t, "steepness");
        self.chop.read(t, "chop");
        self.chop_scale.read(t, "chopScale");
        self.chop_speed.read(t, "chopSpeed");
        self.detail.read(t, "detail");
        self.detail_scale.read(t, "detailScale");
        self.detail_speed.read(t, "detailSpeed");
        self.ripple_amp.read(t, "rippleAmp");
        self.ripple_speed.read(t, "rippleSpeed");
        self.ripple_length.read(t, "rippleLength");
        self.ripple_width.read(t, "rippleWidth");
        self.ripple_decay.read(t, "rippleDecay");
        self.ripple_spread.read(t, "rippleSpread");
        self.ripple_rate.read(t, "rippleRate");
        self.foam.read(t, "foam");
        self.foam_scale.read(t, "foamScale");
        self.foam_sharp.read(t, "foamSharp");
        self.foam_crest.read(t, "foamCrest");
        self.foam_speed.read(t, "foamSpeed");
        self.foam_gate_low.read(t, "foamGateLow");
        self.foam_gate_high.read(t, "foamGateHigh");
        self.pool_depth.read(t, "poolDepth");
        self.depth_tint.read(t, "depthTint");
        self.translucency.read(t, "translucency");
        self.ambient.read(t, "ambient");
        self.specular.read(t, "specular");
        self.shininess.read(t, "shininess");
        self.fresnel.read(t, "fresnel");
        self.env_intensity.read(t, "envIntensity");
        self.sky_intensity.read(t, "skyIntensity");
        self.glow.read(t, "glow");
        self.normal_eps.read(t, "normalEps");
        self.color_deep.read(t, "colorDeep");
        self.color_shallow.read(t, "colorShallow");
        self.color_foam.read(t, "colorFoam");
        self.color_spec.read(t, "colorSpec");
        self.color_sky.read(t, "colorSky");
        self.net_height.read(t, "netHeight");
        self.net_depth_bias.read(t, "netDepthBias");
        self.net_ior.read(t, "netIor");
        self.net_dispersion.read(t, "netDispersion");
        self.net_step.read(t, "netStep");
        self.net_absorb.read(t, "netAbsorb");
        self.net_fold_floor.read(t, "netFoldFloor");
        self.net_threshold.read(t, "netThreshold");
        self.net_gain.read(t, "netGain");
        self.net_sharp.read(t, "netSharp");
        self.net_rolloff.read(t, "netRolloff");
        self.net_penumbra.read(t, "netPenumbra");
        self.net_reach.read(t, "netReach");
        self.net_wash.read(t, "netWash");
        self.net_fringe_at.read(t, "netFringeAt");
        self.net_emissive.read(t, "netEmissive");
        self.net_opacity.read(t, "netOpacity");
        self.net_depth_fade.read(t, "netDepthFade");
        self.color_net.read(t, "colorNet");
        self.color_fringe.read(t, "colorFringe");
        self.color_wash.read(t, "colorWash");
        self.debris_count.read(t, "debrisCount");
        self.debris_size.read(t, "debrisSize");
        self.debris_aspect.read(t, "debrisAspect");
        self.debris_size_jitter.read(t, "debrisSizeJitter");
        self.debris_lattice_x.read(t, "debrisLatticeX");
        self.debris_lattice_y.read(t, "debrisLatticeY");
        self.debris_lattice_z.read(t, "debrisLatticeZ");
        self.debris_spacing_side.read(t, "debrisSpacingSide");
        self.debris_spacing_up.read(t, "debrisSpacingUp");
        self.debris_lag.read(t, "debrisLag");
        self.debris_jitter.read(t, "debrisJitter");
        self.debris_churn.read(t, "debrisChurn");
        self.debris_breathe.read(t, "debrisBreathe");
        self.debris_breathe_rate.read(t, "debrisBreatheRate");
        self.debris_wander.read(t, "debrisWander");
        self.debris_wander_scale.read(t, "debrisWanderScale");
        self.debris_wander_speed.read(t, "debrisWanderSpeed");
        self.debris_gather.read(t, "debrisGather");
        self.debris_sink_rim.read(t, "debrisSinkRim");
        self.debris_sink_core.read(t, "debrisSinkCore");
        self.debris_bank.read(t, "debrisBank");
        self.debris_bank_max.read(t, "debrisBankMax");
        self.debris_curl.read(t, "debrisCurl");
        self.debris_billboard.read(t, "debrisBillboard");
        self.debris_edge_stretch.read(t, "debrisEdgeStretch");
        self.debris_edge_gain.read(t, "debrisEdgeGain");
        self.debris_fade_in.read(t, "debrisFadeIn");
        self.debris_fade_out.read(t, "debrisFadeOut");
        self.debris_reveal_spread.read(t, "debrisRevealSpread");
        self.debris_lit.read(t, "debrisLit");
        self.debris_tint.read(t, "debrisTint");
        self.debris_tint_jitter.read(t, "debrisTintJitter");
        self.debris_tint_along.read(t, "debrisTintAlong");
        self.debris_opacity.read(t, "debrisOpacity");
        self.debris_glow.read(t, "debrisGlow");
        self.debris_soft_fade.read(t, "debrisSoftFade");
        self.color_debris_a.read(t, "colorDebrisA");
        self.color_debris_b.read(t, "colorDebrisB");
        self.color_debris_c.read(t, "colorDebrisC");
        self.color_debris_d.read(t, "colorDebrisD");
        self.spume_rate.read(t, "spumeRate");
        self.spume_size.read(t, "spumeSize");
        self.spume_speed.read(t, "spumeSpeed");
        self.spume_lifetime.read(t, "spumeLifetime");
        self.spume_gravity.read(t, "spumeGravity");
        self.spume_at.read(t, "spumeAt");
        self.color_spume_a.read(t, "colorSpumeA");
        self.color_spume_b.read(t, "colorSpumeB");
        self.color_spume_c.read(t, "colorSpumeC");
        self.color_spume_d.read(t, "colorSpumeD");
        self.mist_rate.read(t, "mistRate");
        self.mist_size.read(t, "mistSize");
        self.mist_speed.read(t, "mistSpeed");
        self.mist_lifetime.read(t, "mistLifetime");
        self.mist_rise.read(t, "mistRise");
        self.mist_opacity.read(t, "mistOpacity");
        self.mist_turbulence.read(t, "mistTurbulence");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.grit_rate.read(t, "gritRate");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.rim_rate.read(t, "rimRate");
        self.rim_radius.read(t, "rimRadius");
        self.rim_life.read(t, "rimLife");
        self.rim_intensity.read(t, "rimIntensity");
        self.color_rim_a.read(t, "colorRimA");
        self.color_rim_b.read(t, "colorRimB");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_spume.read(t, "burstSpume");
        self.burst_grit.read(t, "burstGrit");
        self.burst_ripples.read(t, "burstRipples");
        self.shock_radius.read(t, "shockRadius");
        self.open_shake.read(t, "openShake");
        self.shake_duration.read(t, "shakeDuration");
        self.open_flash.read(t, "openFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.color_flash.read(t, "colorFlash");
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
