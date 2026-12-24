//! Singularity's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `singularity.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Singularity {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub form_time: f32,
    pub pull_time: f32,
    pub invert_time: f32,
    pub throw_time: f32,
    pub well_height: f32,
    pub launch_height: f32,
    pub seed_open: f32,
    pub lens_radius: f32,
    pub lens_seed: f32,
    pub lens_strength: f32,
    pub lens_pull: f32,
    pub lens_burst: f32,
    pub lens_curve: f32,
    pub lens_window: f32,
    pub lens_core: f32,
    pub lens_max: f32,
    pub lens_swirl: f32,
    pub lens_swirl_pull: f32,
    pub lens_fold: f32,
    pub lens_inverted: bool,
    pub lens_flips: bool,
    pub lens_depth_reject: f32,
    pub lens_depth_fade: f32,
    pub lens_perspective: f32,
    pub lens_perspective_ref: f32,
    pub lens_opacity: f32,
    pub streams: f32,
    pub fall_time: f32,
    pub fall_speed_up: f32,
    pub disc_outer: f32,
    pub disc_inner: f32,
    pub disc_seed: f32,
    pub disc_draw: f32,
    pub disc_swallow: f32,
    pub orbit_rate: f32,
    pub orbit_pull: f32,
    pub inclination: f32,
    pub flatten: f32,
    pub trail_time: f32,
    pub eject_distance: f32,
    pub stream_wobble: f32,
    pub stream_wobble_turns: f32,
    pub stream_width: f32,
    pub stream_width_tail: f32,
    pub stream_width_curve: f32,
    pub stream_width_near: f32,
    pub stream_enter: f32,
    pub stream_exit: f32,
    pub stream_core_sharp: f32,
    pub stream_heat: f32,
    pub stream_glow: f32,
    pub stream_opacity: f32,
    pub stream_soft_fade: f32,
    pub color_stream_tail: Vec3,
    pub color_stream_head: Vec3,
    pub color_stream_core: Vec3,
    pub color_stream_halo: Vec3,
    pub horizon_radius: f32,
    pub horizon_seed: f32,
    pub horizon_burst: f32,
    pub horizon_edge: f32,
    pub horizon_ring: f32,
    pub horizon_ring_width: f32,
    pub horizon_ring_glow: f32,
    pub horizon_doppler: f32,
    pub horizon_halo: f32,
    pub horizon_halo_glow: f32,
    pub horizon_rim: f32,
    pub horizon_shimmer: f32,
    pub horizon_shimmer_rate: f32,
    pub horizon_opacity: f32,
    pub horizon_soft_fade: f32,
    pub color_void: Vec3,
    pub color_rim: Vec3,
    pub color_ring: Vec3,
    pub color_horizon_halo: Vec3,
    pub funnel_radius: f32,
    pub funnel_seed: f32,
    pub funnel_depth: f32,
    pub funnel_deepen: f32,
    pub funnel_lift: f32,
    pub funnel_thickness: f32,
    pub funnel_cell: f32,
    pub funnel_cell_jitter: f32,
    pub funnel_seam: f32,
    pub funnel_sharp: f32,
    pub funnel_detail: f32,
    pub funnel_edge: f32,
    pub funnel_ragged: f32,
    pub funnel_ragged_scale: f32,
    pub funnel_warp: f32,
    pub funnel_relief: f32,
    pub funnel_parallax: f32,
    pub funnel_emissive: f32,
    pub funnel_opacity: f32,
    pub funnel_depth_fade: f32,
    pub funnel_height: f32,
    pub color_funnel_base: Vec3,
    pub color_funnel_edge: Vec3,
    pub color_funnel_glow: Vec3,
    pub color_funnel_deep: Vec3,
    pub mote_count: f32,
    pub mote_lattice_x: f32,
    pub mote_lattice_y: f32,
    pub mote_lattice_z: f32,
    pub mote_spacing: f32,
    pub mote_spacing_up: f32,
    pub mote_collapse: f32,
    pub mote_eject: f32,
    pub mote_lag: f32,
    pub mote_jitter: f32,
    pub mote_churn: f32,
    pub mote_breathe: f32,
    pub mote_breathe_rate: f32,
    pub mote_wander: f32,
    pub mote_wander_scale: f32,
    pub mote_wander_speed: f32,
    pub mote_gather: f32,
    pub mote_size: f32,
    pub mote_aspect: f32,
    pub mote_size_jitter: f32,
    pub mote_edge_stretch: f32,
    pub mote_reveal_spread: f32,
    pub mote_tint: f32,
    pub mote_tint_jitter: f32,
    pub mote_tint_along: f32,
    pub mote_glow: f32,
    pub mote_opacity: f32,
    pub mote_soft_fade: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub dust_rate: f32,
    pub dust_ring: f32,
    pub dust_spread: f32,
    pub dust_size: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_swirl: f32,
    pub dust_swirl_pull: f32,
    pub dust_contract: f32,
    pub dust_turbulence: f32,
    pub dust_opacity: f32,
    pub dust_glow: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub shard_rate: f32,
    pub shard_spread: f32,
    pub shard_size: f32,
    pub shard_speed: f32,
    pub shard_lifetime: f32,
    pub shard_gravity: f32,
    pub color_shard_a: Vec3,
    pub color_shard_b: Vec3,
    pub color_shard_c: Vec3,
    pub color_shard_d: Vec3,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub spark_glow: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub travel_emission: f32,
    pub hold_emission: f32,
    pub rumble: f32,
    pub rumble_pull: f32,
    pub shake_duration: f32,
    pub cast_burst_size: f32,
    pub cast_burst_intensity: f32,
    pub cast_flash: f32,
    pub color_cast_a: Vec3,
    pub color_cast_b: Vec3,
    pub color_cast_c: Vec3,
    pub color_cast_flash: Vec3,
    pub form_burst_size: f32,
    pub form_burst_intensity: f32,
    pub form_ring_radius: f32,
    pub form_ring_intensity: f32,
    pub form_flash: f32,
    pub form_shake: f32,
    pub color_form_a: Vec3,
    pub color_form_b: Vec3,
    pub color_form_c: Vec3,
    pub color_form_flash: Vec3,
    pub collapse_size: f32,
    pub collapse_intensity: f32,
    pub collapse_sparks: f32,
    pub collapse_shards: f32,
    pub collapse_throw: f32,
    pub collapse_ring_radius: f32,
    pub collapse_ring_intensity: f32,
    pub collapse_flash: f32,
    pub collapse_shake: f32,
    pub color_collapse_a: Vec3,
    pub color_collapse_b: Vec3,
    pub color_collapse_c: Vec3,
    pub color_collapse_flash: Vec3,
    pub color_ring_a: Vec3,
    pub color_ring_b: Vec3,
    pub crack_radius: f32,
    pub crack_life: f32,
    pub crack_branches: f32,
    pub crack_intensity: f32,
    pub color_crack_a: Vec3,
    pub color_crack_b: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_breathe: f32,
    pub light_breathe_rate: f32,
}

impl SpellSettings for Singularity {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.form_time.read(t, "formTime");
        self.pull_time.read(t, "pullTime");
        self.invert_time.read(t, "invertTime");
        self.throw_time.read(t, "throwTime");
        self.well_height.read(t, "wellHeight");
        self.launch_height.read(t, "launchHeight");
        self.seed_open.read(t, "seedOpen");
        self.lens_radius.read(t, "lensRadius");
        self.lens_seed.read(t, "lensSeed");
        self.lens_strength.read(t, "lensStrength");
        self.lens_pull.read(t, "lensPull");
        self.lens_burst.read(t, "lensBurst");
        self.lens_curve.read(t, "lensCurve");
        self.lens_window.read(t, "lensWindow");
        self.lens_core.read(t, "lensCore");
        self.lens_max.read(t, "lensMax");
        self.lens_swirl.read(t, "lensSwirl");
        self.lens_swirl_pull.read(t, "lensSwirlPull");
        self.lens_fold.read(t, "lensFold");
        self.lens_inverted.read(t, "lensInverted");
        self.lens_flips.read(t, "lensFlips");
        self.lens_depth_reject.read(t, "lensDepthReject");
        self.lens_depth_fade.read(t, "lensDepthFade");
        self.lens_perspective.read(t, "lensPerspective");
        self.lens_perspective_ref.read(t, "lensPerspectiveRef");
        self.lens_opacity.read(t, "lensOpacity");
        self.streams.read(t, "streams");
        self.fall_time.read(t, "fallTime");
        self.fall_speed_up.read(t, "fallSpeedUp");
        self.disc_outer.read(t, "discOuter");
        self.disc_inner.read(t, "discInner");
        self.disc_seed.read(t, "discSeed");
        self.disc_draw.read(t, "discDraw");
        self.disc_swallow.read(t, "discSwallow");
        self.orbit_rate.read(t, "orbitRate");
        self.orbit_pull.read(t, "orbitPull");
        self.inclination.read(t, "inclination");
        self.flatten.read(t, "flatten");
        self.trail_time.read(t, "trailTime");
        self.eject_distance.read(t, "ejectDistance");
        self.stream_wobble.read(t, "streamWobble");
        self.stream_wobble_turns.read(t, "streamWobbleTurns");
        self.stream_width.read(t, "streamWidth");
        self.stream_width_tail.read(t, "streamWidthTail");
        self.stream_width_curve.read(t, "streamWidthCurve");
        self.stream_width_near.read(t, "streamWidthNear");
        self.stream_enter.read(t, "streamEnter");
        self.stream_exit.read(t, "streamExit");
        self.stream_core_sharp.read(t, "streamCoreSharp");
        self.stream_heat.read(t, "streamHeat");
        self.stream_glow.read(t, "streamGlow");
        self.stream_opacity.read(t, "streamOpacity");
        self.stream_soft_fade.read(t, "streamSoftFade");
        self.color_stream_tail.read(t, "colorStreamTail");
        self.color_stream_head.read(t, "colorStreamHead");
        self.color_stream_core.read(t, "colorStreamCore");
        self.color_stream_halo.read(t, "colorStreamHalo");
        self.horizon_radius.read(t, "horizonRadius");
        self.horizon_seed.read(t, "horizonSeed");
        self.horizon_burst.read(t, "horizonBurst");
        self.horizon_edge.read(t, "horizonEdge");
        self.horizon_ring.read(t, "horizonRing");
        self.horizon_ring_width.read(t, "horizonRingWidth");
        self.horizon_ring_glow.read(t, "horizonRingGlow");
        self.horizon_doppler.read(t, "horizonDoppler");
        self.horizon_halo.read(t, "horizonHalo");
        self.horizon_halo_glow.read(t, "horizonHaloGlow");
        self.horizon_rim.read(t, "horizonRim");
        self.horizon_shimmer.read(t, "horizonShimmer");
        self.horizon_shimmer_rate.read(t, "horizonShimmerRate");
        self.horizon_opacity.read(t, "horizonOpacity");
        self.horizon_soft_fade.read(t, "horizonSoftFade");
        self.color_void.read(t, "colorVoid");
        self.color_rim.read(t, "colorRim");
        self.color_ring.read(t, "colorRing");
        self.color_horizon_halo.read(t, "colorHorizonHalo");
        self.funnel_radius.read(t, "funnelRadius");
        self.funnel_seed.read(t, "funnelSeed");
        self.funnel_depth.read(t, "funnelDepth");
        self.funnel_deepen.read(t, "funnelDeepen");
        self.funnel_lift.read(t, "funnelLift");
        self.funnel_thickness.read(t, "funnelThickness");
        self.funnel_cell.read(t, "funnelCell");
        self.funnel_cell_jitter.read(t, "funnelCellJitter");
        self.funnel_seam.read(t, "funnelSeam");
        self.funnel_sharp.read(t, "funnelSharp");
        self.funnel_detail.read(t, "funnelDetail");
        self.funnel_edge.read(t, "funnelEdge");
        self.funnel_ragged.read(t, "funnelRagged");
        self.funnel_ragged_scale.read(t, "funnelRaggedScale");
        self.funnel_warp.read(t, "funnelWarp");
        self.funnel_relief.read(t, "funnelRelief");
        self.funnel_parallax.read(t, "funnelParallax");
        self.funnel_emissive.read(t, "funnelEmissive");
        self.funnel_opacity.read(t, "funnelOpacity");
        self.funnel_depth_fade.read(t, "funnelDepthFade");
        self.funnel_height.read(t, "funnelHeight");
        self.color_funnel_base.read(t, "colorFunnelBase");
        self.color_funnel_edge.read(t, "colorFunnelEdge");
        self.color_funnel_glow.read(t, "colorFunnelGlow");
        self.color_funnel_deep.read(t, "colorFunnelDeep");
        self.mote_count.read(t, "moteCount");
        self.mote_lattice_x.read(t, "moteLatticeX");
        self.mote_lattice_y.read(t, "moteLatticeY");
        self.mote_lattice_z.read(t, "moteLatticeZ");
        self.mote_spacing.read(t, "moteSpacing");
        self.mote_spacing_up.read(t, "moteSpacingUp");
        self.mote_collapse.read(t, "moteCollapse");
        self.mote_eject.read(t, "moteEject");
        self.mote_lag.read(t, "moteLag");
        self.mote_jitter.read(t, "moteJitter");
        self.mote_churn.read(t, "moteChurn");
        self.mote_breathe.read(t, "moteBreathe");
        self.mote_breathe_rate.read(t, "moteBreatheRate");
        self.mote_wander.read(t, "moteWander");
        self.mote_wander_scale.read(t, "moteWanderScale");
        self.mote_wander_speed.read(t, "moteWanderSpeed");
        self.mote_gather.read(t, "moteGather");
        self.mote_size.read(t, "moteSize");
        self.mote_aspect.read(t, "moteAspect");
        self.mote_size_jitter.read(t, "moteSizeJitter");
        self.mote_edge_stretch.read(t, "moteEdgeStretch");
        self.mote_reveal_spread.read(t, "moteRevealSpread");
        self.mote_tint.read(t, "moteTint");
        self.mote_tint_jitter.read(t, "moteTintJitter");
        self.mote_tint_along.read(t, "moteTintAlong");
        self.mote_glow.read(t, "moteGlow");
        self.mote_opacity.read(t, "moteOpacity");
        self.mote_soft_fade.read(t, "moteSoftFade");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.dust_rate.read(t, "dustRate");
        self.dust_ring.read(t, "dustRing");
        self.dust_spread.read(t, "dustSpread");
        self.dust_size.read(t, "dustSize");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_swirl.read(t, "dustSwirl");
        self.dust_swirl_pull.read(t, "dustSwirlPull");
        self.dust_contract.read(t, "dustContract");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_glow.read(t, "dustGlow");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.shard_rate.read(t, "shardRate");
        self.shard_spread.read(t, "shardSpread");
        self.shard_size.read(t, "shardSize");
        self.shard_speed.read(t, "shardSpeed");
        self.shard_lifetime.read(t, "shardLifetime");
        self.shard_gravity.read(t, "shardGravity");
        self.color_shard_a.read(t, "colorShardA");
        self.color_shard_b.read(t, "colorShardB");
        self.color_shard_c.read(t, "colorShardC");
        self.color_shard_d.read(t, "colorShardD");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.spark_glow.read(t, "sparkGlow");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.travel_emission.read(t, "travelEmission");
        self.hold_emission.read(t, "holdEmission");
        self.rumble.read(t, "rumble");
        self.rumble_pull.read(t, "rumblePull");
        self.shake_duration.read(t, "shakeDuration");
        self.cast_burst_size.read(t, "castBurstSize");
        self.cast_burst_intensity.read(t, "castBurstIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_a.read(t, "colorCastA");
        self.color_cast_b.read(t, "colorCastB");
        self.color_cast_c.read(t, "colorCastC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.form_burst_size.read(t, "formBurstSize");
        self.form_burst_intensity.read(t, "formBurstIntensity");
        self.form_ring_radius.read(t, "formRingRadius");
        self.form_ring_intensity.read(t, "formRingIntensity");
        self.form_flash.read(t, "formFlash");
        self.form_shake.read(t, "formShake");
        self.color_form_a.read(t, "colorFormA");
        self.color_form_b.read(t, "colorFormB");
        self.color_form_c.read(t, "colorFormC");
        self.color_form_flash.read(t, "colorFormFlash");
        self.collapse_size.read(t, "collapseSize");
        self.collapse_intensity.read(t, "collapseIntensity");
        self.collapse_sparks.read(t, "collapseSparks");
        self.collapse_shards.read(t, "collapseShards");
        self.collapse_throw.read(t, "collapseThrow");
        self.collapse_ring_radius.read(t, "collapseRingRadius");
        self.collapse_ring_intensity.read(t, "collapseRingIntensity");
        self.collapse_flash.read(t, "collapseFlash");
        self.collapse_shake.read(t, "collapseShake");
        self.color_collapse_a.read(t, "colorCollapseA");
        self.color_collapse_b.read(t, "colorCollapseB");
        self.color_collapse_c.read(t, "colorCollapseC");
        self.color_collapse_flash.read(t, "colorCollapseFlash");
        self.color_ring_a.read(t, "colorRingA");
        self.color_ring_b.read(t, "colorRingB");
        self.crack_radius.read(t, "crackRadius");
        self.crack_life.read(t, "crackLife");
        self.crack_branches.read(t, "crackBranches");
        self.crack_intensity.read(t, "crackIntensity");
        self.color_crack_a.read(t, "colorCrackA");
        self.color_crack_b.read(t, "colorCrackB");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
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
