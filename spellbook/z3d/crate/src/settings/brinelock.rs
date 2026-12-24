//! Brinelock's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `brinelock.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Brinelock {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub lane_length: f32,
    pub lane_width: f32,
    pub pool_height: f32,
    pub pool_opacity: f32,
    pub locked_opacity: f32,
    pub round: f32,
    pub edge_soft: f32,
    pub edge_noise: f32,
    pub edge_scale: f32,
    pub contact_fade: f32,
    pub wave_amp_a: f32,
    pub wave_amp_b: f32,
    pub wave_amp_c: f32,
    pub wave_amp_d: f32,
    pub wave_length_a: f32,
    pub wave_length_b: f32,
    pub wave_length_c: f32,
    pub wave_length_d: f32,
    pub wave_speed_a: f32,
    pub wave_speed_b: f32,
    pub wave_speed_c: f32,
    pub wave_speed_d: f32,
    pub wave_angle_a: f32,
    pub wave_angle_b: f32,
    pub wave_angle_c: f32,
    pub wave_angle_d: f32,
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
    pub crown_spacing: f32,
    pub crown_wander: f32,
    pub crown_strength: f32,
    pub crown_jitter: f32,
    pub impact_crown: f32,
    pub flow_angle: f32,
    pub flow_speed: f32,
    pub flow_radial: f32,
    pub flow_radial_fall: f32,
    pub flow_eddy: f32,
    pub flow_eddy_scale: f32,
    pub flow_eddy_speed: f32,
    pub flow_gravity: f32,
    pub foam: f32,
    pub foam_scale: f32,
    pub foam_sharp: f32,
    pub foam_crest: f32,
    pub foam_speed: f32,
    pub pool_depth: f32,
    pub depth_tint: f32,
    pub translucency: f32,
    pub ambient: f32,
    pub specular: f32,
    pub shininess: f32,
    pub fresnel: f32,
    pub env_intensity: f32,
    pub sky_intensity: f32,
    pub pool_glow: f32,
    pub normal_eps: f32,
    pub color_deep: Vec3,
    pub color_shallow: Vec3,
    pub color_foam: Vec3,
    pub color_spec: Vec3,
    pub color_sky: Vec3,
    pub lock_delay: f32,
    pub still_time: f32,
    pub glaze_time: f32,
    pub glaze_stagger: f32,
    pub water_fade: f32,
    pub blades: f32,
    pub ice_gain: f32,
    pub ice_floor: f32,
    pub blade_spread: f32,
    pub blade_spread_near: f32,
    pub blade_clumping: f32,
    pub blade_scatter: f32,
    pub blade_front_bias: f32,
    pub blade_radius: f32,
    pub blade_radius_tip: f32,
    pub blade_radius_curve: f32,
    pub blade_radius_jitter: f32,
    pub blade_lean: f32,
    pub blade_lean_jitter: f32,
    pub blade_lean_ramp: f32,
    pub blade_lean_forward: f32,
    pub blade_lean_outward: f32,
    pub blade_twist: f32,
    pub blade_tilt: f32,
    pub rise_time: f32,
    pub rise_overshoot: f32,
    pub settle: f32,
    pub spring_rate: f32,
    pub birth_scale: f32,
    pub birth_fade: f32,
    pub sink_depth: f32,
    pub facets: f32,
    pub rings: f32,
    pub taper: f32,
    pub waist: f32,
    pub bead: f32,
    pub bead_at: f32,
    pub bead_width: f32,
    pub shape_twist: f32,
    pub facet_jitter: f32,
    pub color_ice: Vec3,
    pub color_aerated: Vec3,
    pub color_seam: Vec3,
    pub color_ice_flash: Vec3,
    pub aerate: f32,
    pub aerate_power: f32,
    pub ice_depth_tint: f32,
    pub ice_pipe: f32,
    pub ice_pipe_power: f32,
    pub ice_translucency: f32,
    pub seam_scale: f32,
    pub seam_stretch: f32,
    pub seam_width: f32,
    pub seam_glow: f32,
    pub ice_fresnel: f32,
    pub ice_fresnel_power: f32,
    pub ice_glint: f32,
    pub ice_glint_scale: f32,
    pub ice_glint_speed: f32,
    pub ice_glow: f32,
    pub lock_glow: f32,
    pub lock_glow_power: f32,
    pub ice_opacity: f32,
    pub ice_roughness: f32,
    pub ice_env_intensity: f32,
    pub spray_rate: f32,
    pub spray_per_crown: f32,
    pub spray_speed: f32,
    pub spray_size: f32,
    pub spray_lifetime: f32,
    pub spray_gravity: f32,
    pub spray_turbulence: f32,
    pub color_spray_a: Vec3,
    pub color_spray_b: Vec3,
    pub color_spray_c: Vec3,
    pub color_spray_d: Vec3,
    pub frost_per_blade: f32,
    pub frost_speed: f32,
    pub frost_size: f32,
    pub frost_lifetime: f32,
    pub frost_rise: f32,
    pub frost_turbulence: f32,
    pub color_frost_a: Vec3,
    pub color_frost_b: Vec3,
    pub color_frost_c: Vec3,
    pub color_frost_d: Vec3,
    pub shard_rate: f32,
    pub shard_speed: f32,
    pub shard_size: f32,
    pub shard_lifetime: f32,
    pub shard_gravity: f32,
    pub color_shard_a: Vec3,
    pub color_shard_b: Vec3,
    pub color_shard_c: Vec3,
    pub color_shard_d: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub brine_marks: f32,
    pub brine_radius: f32,
    pub brine_life: f32,
    pub brine_intensity: f32,
    pub color_brine: Vec3,
    pub color_brine_edge: Vec3,
    pub impact_shake: f32,
    pub lock_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub lock_flash: f32,
    pub color_lock_flash: Vec3,
    pub light_color: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
}

impl SpellSettings for Brinelock {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.lane_length.read(t, "laneLength");
        self.lane_width.read(t, "laneWidth");
        self.pool_height.read(t, "poolHeight");
        self.pool_opacity.read(t, "poolOpacity");
        self.locked_opacity.read(t, "lockedOpacity");
        self.round.read(t, "round");
        self.edge_soft.read(t, "edgeSoft");
        self.edge_noise.read(t, "edgeNoise");
        self.edge_scale.read(t, "edgeScale");
        self.contact_fade.read(t, "contactFade");
        self.wave_amp_a.read(t, "waveAmpA");
        self.wave_amp_b.read(t, "waveAmpB");
        self.wave_amp_c.read(t, "waveAmpC");
        self.wave_amp_d.read(t, "waveAmpD");
        self.wave_length_a.read(t, "waveLengthA");
        self.wave_length_b.read(t, "waveLengthB");
        self.wave_length_c.read(t, "waveLengthC");
        self.wave_length_d.read(t, "waveLengthD");
        self.wave_speed_a.read(t, "waveSpeedA");
        self.wave_speed_b.read(t, "waveSpeedB");
        self.wave_speed_c.read(t, "waveSpeedC");
        self.wave_speed_d.read(t, "waveSpeedD");
        self.wave_angle_a.read(t, "waveAngleA");
        self.wave_angle_b.read(t, "waveAngleB");
        self.wave_angle_c.read(t, "waveAngleC");
        self.wave_angle_d.read(t, "waveAngleD");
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
        self.crown_spacing.read(t, "crownSpacing");
        self.crown_wander.read(t, "crownWander");
        self.crown_strength.read(t, "crownStrength");
        self.crown_jitter.read(t, "crownJitter");
        self.impact_crown.read(t, "impactCrown");
        self.flow_angle.read(t, "flowAngle");
        self.flow_speed.read(t, "flowSpeed");
        self.flow_radial.read(t, "flowRadial");
        self.flow_radial_fall.read(t, "flowRadialFall");
        self.flow_eddy.read(t, "flowEddy");
        self.flow_eddy_scale.read(t, "flowEddyScale");
        self.flow_eddy_speed.read(t, "flowEddySpeed");
        self.flow_gravity.read(t, "flowGravity");
        self.foam.read(t, "foam");
        self.foam_scale.read(t, "foamScale");
        self.foam_sharp.read(t, "foamSharp");
        self.foam_crest.read(t, "foamCrest");
        self.foam_speed.read(t, "foamSpeed");
        self.pool_depth.read(t, "poolDepth");
        self.depth_tint.read(t, "depthTint");
        self.translucency.read(t, "translucency");
        self.ambient.read(t, "ambient");
        self.specular.read(t, "specular");
        self.shininess.read(t, "shininess");
        self.fresnel.read(t, "fresnel");
        self.env_intensity.read(t, "envIntensity");
        self.sky_intensity.read(t, "skyIntensity");
        self.pool_glow.read(t, "poolGlow");
        self.normal_eps.read(t, "normalEps");
        self.color_deep.read(t, "colorDeep");
        self.color_shallow.read(t, "colorShallow");
        self.color_foam.read(t, "colorFoam");
        self.color_spec.read(t, "colorSpec");
        self.color_sky.read(t, "colorSky");
        self.lock_delay.read(t, "lockDelay");
        self.still_time.read(t, "stillTime");
        self.glaze_time.read(t, "glazeTime");
        self.glaze_stagger.read(t, "glazeStagger");
        self.water_fade.read(t, "waterFade");
        self.blades.read(t, "blades");
        self.ice_gain.read(t, "iceGain");
        self.ice_floor.read(t, "iceFloor");
        self.blade_spread.read(t, "bladeSpread");
        self.blade_spread_near.read(t, "bladeSpreadNear");
        self.blade_clumping.read(t, "bladeClumping");
        self.blade_scatter.read(t, "bladeScatter");
        self.blade_front_bias.read(t, "bladeFrontBias");
        self.blade_radius.read(t, "bladeRadius");
        self.blade_radius_tip.read(t, "bladeRadiusTip");
        self.blade_radius_curve.read(t, "bladeRadiusCurve");
        self.blade_radius_jitter.read(t, "bladeRadiusJitter");
        self.blade_lean.read(t, "bladeLean");
        self.blade_lean_jitter.read(t, "bladeLeanJitter");
        self.blade_lean_ramp.read(t, "bladeLeanRamp");
        self.blade_lean_forward.read(t, "bladeLeanForward");
        self.blade_lean_outward.read(t, "bladeLeanOutward");
        self.blade_twist.read(t, "bladeTwist");
        self.blade_tilt.read(t, "bladeTilt");
        self.rise_time.read(t, "riseTime");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle.read(t, "settle");
        self.spring_rate.read(t, "springRate");
        self.birth_scale.read(t, "birthScale");
        self.birth_fade.read(t, "birthFade");
        self.sink_depth.read(t, "sinkDepth");
        self.facets.read(t, "facets");
        self.rings.read(t, "rings");
        self.taper.read(t, "taper");
        self.waist.read(t, "waist");
        self.bead.read(t, "bead");
        self.bead_at.read(t, "beadAt");
        self.bead_width.read(t, "beadWidth");
        self.shape_twist.read(t, "shapeTwist");
        self.facet_jitter.read(t, "facetJitter");
        self.color_ice.read(t, "colorIce");
        self.color_aerated.read(t, "colorAerated");
        self.color_seam.read(t, "colorSeam");
        self.color_ice_flash.read(t, "colorIceFlash");
        self.aerate.read(t, "aerate");
        self.aerate_power.read(t, "aeratePower");
        self.ice_depth_tint.read(t, "iceDepthTint");
        self.ice_pipe.read(t, "icePipe");
        self.ice_pipe_power.read(t, "icePipePower");
        self.ice_translucency.read(t, "iceTranslucency");
        self.seam_scale.read(t, "seamScale");
        self.seam_stretch.read(t, "seamStretch");
        self.seam_width.read(t, "seamWidth");
        self.seam_glow.read(t, "seamGlow");
        self.ice_fresnel.read(t, "iceFresnel");
        self.ice_fresnel_power.read(t, "iceFresnelPower");
        self.ice_glint.read(t, "iceGlint");
        self.ice_glint_scale.read(t, "iceGlintScale");
        self.ice_glint_speed.read(t, "iceGlintSpeed");
        self.ice_glow.read(t, "iceGlow");
        self.lock_glow.read(t, "lockGlow");
        self.lock_glow_power.read(t, "lockGlowPower");
        self.ice_opacity.read(t, "iceOpacity");
        self.ice_roughness.read(t, "iceRoughness");
        self.ice_env_intensity.read(t, "iceEnvIntensity");
        self.spray_rate.read(t, "sprayRate");
        self.spray_per_crown.read(t, "sprayPerCrown");
        self.spray_speed.read(t, "spraySpeed");
        self.spray_size.read(t, "spraySize");
        self.spray_lifetime.read(t, "sprayLifetime");
        self.spray_gravity.read(t, "sprayGravity");
        self.spray_turbulence.read(t, "sprayTurbulence");
        self.color_spray_a.read(t, "colorSprayA");
        self.color_spray_b.read(t, "colorSprayB");
        self.color_spray_c.read(t, "colorSprayC");
        self.color_spray_d.read(t, "colorSprayD");
        self.frost_per_blade.read(t, "frostPerBlade");
        self.frost_speed.read(t, "frostSpeed");
        self.frost_size.read(t, "frostSize");
        self.frost_lifetime.read(t, "frostLifetime");
        self.frost_rise.read(t, "frostRise");
        self.frost_turbulence.read(t, "frostTurbulence");
        self.color_frost_a.read(t, "colorFrostA");
        self.color_frost_b.read(t, "colorFrostB");
        self.color_frost_c.read(t, "colorFrostC");
        self.color_frost_d.read(t, "colorFrostD");
        self.shard_rate.read(t, "shardRate");
        self.shard_speed.read(t, "shardSpeed");
        self.shard_size.read(t, "shardSize");
        self.shard_lifetime.read(t, "shardLifetime");
        self.shard_gravity.read(t, "shardGravity");
        self.color_shard_a.read(t, "colorShardA");
        self.color_shard_b.read(t, "colorShardB");
        self.color_shard_c.read(t, "colorShardC");
        self.color_shard_d.read(t, "colorShardD");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.brine_marks.read(t, "brineMarks");
        self.brine_radius.read(t, "brineRadius");
        self.brine_life.read(t, "brineLife");
        self.brine_intensity.read(t, "brineIntensity");
        self.color_brine.read(t, "colorBrine");
        self.color_brine_edge.read(t, "colorBrineEdge");
        self.impact_shake.read(t, "impactShake");
        self.lock_shake.read(t, "lockShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.lock_flash.read(t, "lockFlash");
        self.color_lock_flash.read(t, "colorLockFlash");
        self.light_color.read(t, "lightColor");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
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
