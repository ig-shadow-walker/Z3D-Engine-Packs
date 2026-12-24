//! Fulminant Orb's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `balllightning.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Balllightning {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub end_height: f32,
    pub bob_amp: f32,
    pub bob_rate: f32,
    pub wander_amp: f32,
    pub wander_rate: f32,
    pub orb_radius: f32,
    pub orb_radius_end: f32,
    pub orb_expand: f32,
    pub orb_height: f32,
    pub orb_span: f32,
    pub orb_lift: f32,
    pub orb_displace: f32,
    pub orb_noise_scale: f32,
    pub orb_noise_speed: f32,
    pub orb_turbulence: f32,
    pub orb_fill: f32,
    pub orb_rim: f32,
    pub orb_rim_power: f32,
    pub orb_seal: f32,
    pub orb_seal_width: f32,
    pub orb_edge: f32,
    pub orb_edge_width: f32,
    pub orb_cone_curve: f32,
    pub orb_dissolve: f32,
    pub orb_rings: f32,
    pub orb_spacing: f32,
    pub orb_ring_speed: f32,
    pub orb_ring_thickness: f32,
    pub orb_ring_sharp: f32,
    pub orb_reflect: f32,
    pub orb_standing: f32,
    pub orb_swell: f32,
    pub orb_corona_reach: f32,
    pub orb_corona: f32,
    pub orb_corona_length: f32,
    pub orb_corona_scale: f32,
    pub orb_corona_warp: f32,
    pub orb_corona_speed: f32,
    pub orb_corona_sharp: f32,
    pub orb_granule: f32,
    pub orb_granule_scale: f32,
    pub orb_rim_width: f32,
    pub orb_opacity: f32,
    pub orb_glow: f32,
    pub orb_soft_fade: f32,
    pub orb_color_body: Vec3,
    pub orb_color_rim: Vec3,
    pub orb_color_edge: Vec3,
    pub orb_color_corona: Vec3,
    pub orbit_count: f32,
    pub orbit_radius: f32,
    pub orbit_arc: f32,
    pub orbit_spin: f32,
    pub orbit_wobble: f32,
    pub orbit_tilt: f32,
    pub orbit_tilt_spread: f32,
    pub orbit_jitter: f32,
    pub orbit_lean: f32,
    pub orbit_kink: f32,
    pub orbit_width: f32,
    pub orbit_dim: f32,
    pub orbit_ground_damp: f32,
    pub orbit_burst: f32,
    pub width: f32,
    pub glow_width: f32,
    pub glow_opacity: f32,
    pub jitter: f32,
    pub jitter_scale: f32,
    pub octaves: f32,
    pub jitter_falloff: f32,
    pub crawl: f32,
    pub pinch: f32,
    pub restrike: f32,
    pub flicker: f32,
    pub flicker_speed: f32,
    pub strand_flash: f32,
    pub core_sharp: f32,
    pub glow_falloff: f32,
    pub soft_fade: f32,
    pub opacity: f32,
    pub glow: f32,
    pub color_core: Vec3,
    pub color_inner: Vec3,
    pub color_outer: Vec3,
    pub color_halo: Vec3,
    pub earth_rate: f32,
    pub earth_chance: f32,
    pub earth_duty: f32,
    pub spike_strands: f32,
    pub spike_burst: f32,
    pub spike_exit: f32,
    pub spike_drop: f32,
    pub spike_wander: f32,
    pub spike_floor: f32,
    pub spike_sag: f32,
    pub spike_near: f32,
    pub spike_spread: f32,
    pub spike_curve: f32,
    pub spike_twist: f32,
    pub spike_twist_speed: f32,
    pub spike_converge: f32,
    pub spike_kink: f32,
    pub spike_width: f32,
    pub spike_dim: f32,
    pub spike_ground_damp: f32,
    pub spike_tip_glow: f32,
    pub ring_count: f32,
    pub ring_radius: f32,
    pub ring_span: f32,
    pub ring_speed: f32,
    pub ring_lift: f32,
    pub ring_jitter: f32,
    pub ring_hug: f32,
    pub ring_phase: f32,
    pub ring_kink: f32,
    pub ring_width: f32,
    pub ring_dim: f32,
    pub ring_ground_damp: f32,
    pub ring_floor: f32,
    pub ring_grow: f32,
    pub ring_tip: f32,
    pub ring_tip_glow: f32,
    pub wake_rate: f32,
    pub wake_radius: f32,
    pub wake_life: f32,
    pub wake_intensity: f32,
    pub wake_branches: f32,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub color_arc: Vec3,
    pub color_ember: Vec3,
    pub color_scorch: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub mote_shell: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub spark_rate: f32,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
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
    pub debris_size: f32,
    pub debris_speed: f32,
    pub debris_lifetime: f32,
    pub debris_gravity: f32,
    pub color_debris_a: Vec3,
    pub color_debris_b: Vec3,
    pub color_debris_c: Vec3,
    pub color_debris_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub hum_depth: f32,
    pub hum_rate: f32,
    pub hum_beat: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_sparks: f32,
    pub burst_debris: f32,
    pub burst_motes: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub impact_light_punch: f32,
    pub rumble: f32,
    pub color_muzzle_a: Vec3,
    pub color_muzzle_b: Vec3,
    pub color_muzzle_c: Vec3,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
}

impl SpellSettings for Balllightning {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.end_height.read(t, "endHeight");
        self.bob_amp.read(t, "bobAmp");
        self.bob_rate.read(t, "bobRate");
        self.wander_amp.read(t, "wanderAmp");
        self.wander_rate.read(t, "wanderRate");
        self.orb_radius.read(t, "orbRadius");
        self.orb_radius_end.read(t, "orbRadiusEnd");
        self.orb_expand.read(t, "orbExpand");
        self.orb_height.read(t, "orbHeight");
        self.orb_span.read(t, "orbSpan");
        self.orb_lift.read(t, "orbLift");
        self.orb_displace.read(t, "orbDisplace");
        self.orb_noise_scale.read(t, "orbNoiseScale");
        self.orb_noise_speed.read(t, "orbNoiseSpeed");
        self.orb_turbulence.read(t, "orbTurbulence");
        self.orb_fill.read(t, "orbFill");
        self.orb_rim.read(t, "orbRim");
        self.orb_rim_power.read(t, "orbRimPower");
        self.orb_seal.read(t, "orbSeal");
        self.orb_seal_width.read(t, "orbSealWidth");
        self.orb_edge.read(t, "orbEdge");
        self.orb_edge_width.read(t, "orbEdgeWidth");
        self.orb_cone_curve.read(t, "orbConeCurve");
        self.orb_dissolve.read(t, "orbDissolve");
        self.orb_rings.read(t, "orbRings");
        self.orb_spacing.read(t, "orbSpacing");
        self.orb_ring_speed.read(t, "orbRingSpeed");
        self.orb_ring_thickness.read(t, "orbRingThickness");
        self.orb_ring_sharp.read(t, "orbRingSharp");
        self.orb_reflect.read(t, "orbReflect");
        self.orb_standing.read(t, "orbStanding");
        self.orb_swell.read(t, "orbSwell");
        self.orb_corona_reach.read(t, "orbCoronaReach");
        self.orb_corona.read(t, "orbCorona");
        self.orb_corona_length.read(t, "orbCoronaLength");
        self.orb_corona_scale.read(t, "orbCoronaScale");
        self.orb_corona_warp.read(t, "orbCoronaWarp");
        self.orb_corona_speed.read(t, "orbCoronaSpeed");
        self.orb_corona_sharp.read(t, "orbCoronaSharp");
        self.orb_granule.read(t, "orbGranule");
        self.orb_granule_scale.read(t, "orbGranuleScale");
        self.orb_rim_width.read(t, "orbRimWidth");
        self.orb_opacity.read(t, "orbOpacity");
        self.orb_glow.read(t, "orbGlow");
        self.orb_soft_fade.read(t, "orbSoftFade");
        self.orb_color_body.read(t, "orbColorBody");
        self.orb_color_rim.read(t, "orbColorRim");
        self.orb_color_edge.read(t, "orbColorEdge");
        self.orb_color_corona.read(t, "orbColorCorona");
        self.orbit_count.read(t, "orbitCount");
        self.orbit_radius.read(t, "orbitRadius");
        self.orbit_arc.read(t, "orbitArc");
        self.orbit_spin.read(t, "orbitSpin");
        self.orbit_wobble.read(t, "orbitWobble");
        self.orbit_tilt.read(t, "orbitTilt");
        self.orbit_tilt_spread.read(t, "orbitTiltSpread");
        self.orbit_jitter.read(t, "orbitJitter");
        self.orbit_lean.read(t, "orbitLean");
        self.orbit_kink.read(t, "orbitKink");
        self.orbit_width.read(t, "orbitWidth");
        self.orbit_dim.read(t, "orbitDim");
        self.orbit_ground_damp.read(t, "orbitGroundDamp");
        self.orbit_burst.read(t, "orbitBurst");
        self.width.read(t, "width");
        self.glow_width.read(t, "glowWidth");
        self.glow_opacity.read(t, "glowOpacity");
        self.jitter.read(t, "jitter");
        self.jitter_scale.read(t, "jitterScale");
        self.octaves.read(t, "octaves");
        self.jitter_falloff.read(t, "jitterFalloff");
        self.crawl.read(t, "crawl");
        self.pinch.read(t, "pinch");
        self.restrike.read(t, "restrike");
        self.flicker.read(t, "flicker");
        self.flicker_speed.read(t, "flickerSpeed");
        self.strand_flash.read(t, "strandFlash");
        self.core_sharp.read(t, "coreSharp");
        self.glow_falloff.read(t, "glowFalloff");
        self.soft_fade.read(t, "softFade");
        self.opacity.read(t, "opacity");
        self.glow.read(t, "glow");
        self.color_core.read(t, "colorCore");
        self.color_inner.read(t, "colorInner");
        self.color_outer.read(t, "colorOuter");
        self.color_halo.read(t, "colorHalo");
        self.earth_rate.read(t, "earthRate");
        self.earth_chance.read(t, "earthChance");
        self.earth_duty.read(t, "earthDuty");
        self.spike_strands.read(t, "spikeStrands");
        self.spike_burst.read(t, "spikeBurst");
        self.spike_exit.read(t, "spikeExit");
        self.spike_drop.read(t, "spikeDrop");
        self.spike_wander.read(t, "spikeWander");
        self.spike_floor.read(t, "spikeFloor");
        self.spike_sag.read(t, "spikeSag");
        self.spike_near.read(t, "spikeNear");
        self.spike_spread.read(t, "spikeSpread");
        self.spike_curve.read(t, "spikeCurve");
        self.spike_twist.read(t, "spikeTwist");
        self.spike_twist_speed.read(t, "spikeTwistSpeed");
        self.spike_converge.read(t, "spikeConverge");
        self.spike_kink.read(t, "spikeKink");
        self.spike_width.read(t, "spikeWidth");
        self.spike_dim.read(t, "spikeDim");
        self.spike_ground_damp.read(t, "spikeGroundDamp");
        self.spike_tip_glow.read(t, "spikeTipGlow");
        self.ring_count.read(t, "ringCount");
        self.ring_radius.read(t, "ringRadius");
        self.ring_span.read(t, "ringSpan");
        self.ring_speed.read(t, "ringSpeed");
        self.ring_lift.read(t, "ringLift");
        self.ring_jitter.read(t, "ringJitter");
        self.ring_hug.read(t, "ringHug");
        self.ring_phase.read(t, "ringPhase");
        self.ring_kink.read(t, "ringKink");
        self.ring_width.read(t, "ringWidth");
        self.ring_dim.read(t, "ringDim");
        self.ring_ground_damp.read(t, "ringGroundDamp");
        self.ring_floor.read(t, "ringFloor");
        self.ring_grow.read(t, "ringGrow");
        self.ring_tip.read(t, "ringTip");
        self.ring_tip_glow.read(t, "ringTipGlow");
        self.wake_rate.read(t, "wakeRate");
        self.wake_radius.read(t, "wakeRadius");
        self.wake_life.read(t, "wakeLife");
        self.wake_intensity.read(t, "wakeIntensity");
        self.wake_branches.read(t, "wakeBranches");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.color_arc.read(t, "colorArc");
        self.color_ember.read(t, "colorEmber");
        self.color_scorch.read(t, "colorScorch");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_shell.read(t, "moteShell");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.spark_rate.read(t, "sparkRate");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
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
        self.debris_size.read(t, "debrisSize");
        self.debris_speed.read(t, "debrisSpeed");
        self.debris_lifetime.read(t, "debrisLifetime");
        self.debris_gravity.read(t, "debrisGravity");
        self.color_debris_a.read(t, "colorDebrisA");
        self.color_debris_b.read(t, "colorDebrisB");
        self.color_debris_c.read(t, "colorDebrisC");
        self.color_debris_d.read(t, "colorDebrisD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.hum_depth.read(t, "humDepth");
        self.hum_rate.read(t, "humRate");
        self.hum_beat.read(t, "humBeat");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_sparks.read(t, "burstSparks");
        self.burst_debris.read(t, "burstDebris");
        self.burst_motes.read(t, "burstMotes");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.impact_light_punch.read(t, "impactLightPunch");
        self.rumble.read(t, "rumble");
        self.color_muzzle_a.read(t, "colorMuzzleA");
        self.color_muzzle_b.read(t, "colorMuzzleB");
        self.color_muzzle_c.read(t, "colorMuzzleC");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_flash.read(t, "colorFlash");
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
