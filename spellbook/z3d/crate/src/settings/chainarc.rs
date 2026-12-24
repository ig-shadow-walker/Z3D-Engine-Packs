//! Chain Arc's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `chainarc.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Chainarc {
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
    pub nodes: f32,
    pub route: f32,
    pub filaments: f32,
    pub scatter: f32,
    pub lift: f32,
    pub along_jitter: f32,
    pub hop_sag: f32,
    pub hop_bow: f32,
    pub floor_y: f32,
    pub hop_stretch: f32,
    pub hold: f32,
    pub overlap: f32,
    pub tip: f32,
    pub kink: f32,
    pub chain_width: f32,
    pub dim: f32,
    pub ground_damp: f32,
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
    pub earth_chance: f32,
    pub spike_strands: f32,
    pub spike_life: f32,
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
    pub crawl_strands: f32,
    pub crawl_life: f32,
    pub crawl_grow: f32,
    pub crawl_inner: f32,
    pub crawl_reach: f32,
    pub crawl_curve: f32,
    pub crawl_wander: f32,
    pub crawl_arch: f32,
    pub crawl_hug: f32,
    pub crawl_spin: f32,
    pub crawl_kink: f32,
    pub crawl_width: f32,
    pub crawl_dim: f32,
    pub crawl_ground_damp: f32,
    pub crawl_floor: f32,
    pub crawl_tip: f32,
    pub crawl_tip_glow: f32,
    pub node_arc_radius: f32,
    pub node_arc_life: f32,
    pub node_arc_intensity: f32,
    pub node_arc_branches: f32,
    pub node_scorch_radius: f32,
    pub node_scorch_life: f32,
    pub node_scorch_intensity: f32,
    pub color_arc: Vec3,
    pub color_ember: Vec3,
    pub color_scorch: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub node_burst_size: f32,
    pub node_burst_intensity: f32,
    pub node_sparks: f32,
    pub node_light_punch: f32,
    pub color_node_a: Vec3,
    pub color_node_b: Vec3,
    pub color_node_c: Vec3,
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
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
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
    pub node_debris: f32,
    pub color_debris_a: Vec3,
    pub color_debris_b: Vec3,
    pub color_debris_c: Vec3,
    pub color_debris_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_sparks: f32,
    pub burst_debris: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
}

impl SpellSettings for Chainarc {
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
        self.nodes.read(t, "nodes");
        self.route.read(t, "route");
        self.filaments.read(t, "filaments");
        self.scatter.read(t, "scatter");
        self.lift.read(t, "lift");
        self.along_jitter.read(t, "alongJitter");
        self.hop_sag.read(t, "hopSag");
        self.hop_bow.read(t, "hopBow");
        self.floor_y.read(t, "floorY");
        self.hop_stretch.read(t, "hopStretch");
        self.hold.read(t, "hold");
        self.overlap.read(t, "overlap");
        self.tip.read(t, "tip");
        self.kink.read(t, "kink");
        self.chain_width.read(t, "chainWidth");
        self.dim.read(t, "dim");
        self.ground_damp.read(t, "groundDamp");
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
        self.earth_chance.read(t, "earthChance");
        self.spike_strands.read(t, "spikeStrands");
        self.spike_life.read(t, "spikeLife");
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
        self.crawl_strands.read(t, "crawlStrands");
        self.crawl_life.read(t, "crawlLife");
        self.crawl_grow.read(t, "crawlGrow");
        self.crawl_inner.read(t, "crawlInner");
        self.crawl_reach.read(t, "crawlReach");
        self.crawl_curve.read(t, "crawlCurve");
        self.crawl_wander.read(t, "crawlWander");
        self.crawl_arch.read(t, "crawlArch");
        self.crawl_hug.read(t, "crawlHug");
        self.crawl_spin.read(t, "crawlSpin");
        self.crawl_kink.read(t, "crawlKink");
        self.crawl_width.read(t, "crawlWidth");
        self.crawl_dim.read(t, "crawlDim");
        self.crawl_ground_damp.read(t, "crawlGroundDamp");
        self.crawl_floor.read(t, "crawlFloor");
        self.crawl_tip.read(t, "crawlTip");
        self.crawl_tip_glow.read(t, "crawlTipGlow");
        self.node_arc_radius.read(t, "nodeArcRadius");
        self.node_arc_life.read(t, "nodeArcLife");
        self.node_arc_intensity.read(t, "nodeArcIntensity");
        self.node_arc_branches.read(t, "nodeArcBranches");
        self.node_scorch_radius.read(t, "nodeScorchRadius");
        self.node_scorch_life.read(t, "nodeScorchLife");
        self.node_scorch_intensity.read(t, "nodeScorchIntensity");
        self.color_arc.read(t, "colorArc");
        self.color_ember.read(t, "colorEmber");
        self.color_scorch.read(t, "colorScorch");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.node_burst_size.read(t, "nodeBurstSize");
        self.node_burst_intensity.read(t, "nodeBurstIntensity");
        self.node_sparks.read(t, "nodeSparks");
        self.node_light_punch.read(t, "nodeLightPunch");
        self.color_node_a.read(t, "colorNodeA");
        self.color_node_b.read(t, "colorNodeB");
        self.color_node_c.read(t, "colorNodeC");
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
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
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
        self.node_debris.read(t, "nodeDebris");
        self.color_debris_a.read(t, "colorDebrisA");
        self.color_debris_b.read(t, "colorDebrisB");
        self.color_debris_c.read(t, "colorDebrisC");
        self.color_debris_d.read(t, "colorDebrisD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_flicker.read(t, "lightFlicker");
        self.light_flicker_speed.read(t, "lightFlickerSpeed");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_sparks.read(t, "burstSparks");
        self.burst_debris.read(t, "burstDebris");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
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
