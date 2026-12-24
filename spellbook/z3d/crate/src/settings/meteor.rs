//! Cinder Fall's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `meteor.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Meteor {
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
    pub arc: f32,
    pub arc_curve: f32,
    pub radius: f32,
    pub facets: f32,
    pub lumpiness: f32,
    pub lump_scale: f32,
    pub surface_roughness: f32,
    pub cuts: f32,
    pub cut_depth: f32,
    pub craters: f32,
    pub crater_depth: f32,
    pub crater_size: f32,
    pub spin: f32,
    pub charge_curve: f32,
    pub crack_scale: f32,
    pub crack_width: f32,
    pub crack_branches: f32,
    pub crack_glow: f32,
    pub crack_flow: f32,
    pub crack_flow_speed: f32,
    pub rock_scale: f32,
    pub facet_tint: f32,
    pub cavity: f32,
    pub soot: f32,
    pub rim_heat: f32,
    pub lead_glow: f32,
    pub lead_sharp: f32,
    pub glow: f32,
    pub env_intensity: f32,
    pub color_rock: Vec3,
    pub color_char: Vec3,
    pub color_crack: Vec3,
    pub color_hot: Vec3,
    pub trail_span: f32,
    pub trail_width: f32,
    pub trail_head_size: f32,
    pub trail_plume: f32,
    pub trail_wake_spread: f32,
    pub trail_rise: f32,
    pub trail_bulge: f32,
    pub trail_bulge_scale: f32,
    pub trail_vortex: f32,
    pub trail_ring_frequency: f32,
    pub trail_ring_speed: f32,
    pub trail_curl: f32,
    pub trail_turbulence: f32,
    pub trail_warp: f32,
    pub trail_tongue: f32,
    pub trail_stream_stretch: f32,
    pub trail_lick: f32,
    pub trail_wisps: f32,
    pub trail_shred: f32,
    pub trail_octaves: f32,
    pub trail_speed: f32,
    pub trail_buoyancy: f32,
    pub trail_detachment: f32,
    pub trail_noise_strength: f32,
    pub trail_noise_frequency: f32,
    pub trail_softness: f32,
    pub trail_flicker: f32,
    pub trail_density: f32,
    pub trail_soot: f32,
    pub trail_core_clarity: f32,
    pub trail_steps: f32,
    pub trail_glow: f32,
    pub trail_opacity: f32,
    pub trail_tail_fade: f32,
    pub trail_burnout: f32,
    pub trail_temp_core: f32,
    pub trail_temp_edge: f32,
    pub trail_emission_curve: f32,
    pub trail_heat_focus: f32,
    pub trail_heat_falloff: f32,
    pub trail_heat_follow: f32,
    pub trail_tail_heat: f32,
    pub trail_palette: f32,
    pub trail_scatter: f32,
    pub trail_scatter_falloff: f32,
    pub color_flame_mid: Vec3,
    pub color_flame_edge: Vec3,
    pub color_flame_smoke: Vec3,
    pub chunk_count: f32,
    pub chunk_scale: f32,
    pub chunk_speed: f32,
    pub chunk_forward: f32,
    pub chunk_loft: f32,
    pub chunk_gravity: f32,
    pub chunk_spin: f32,
    pub chunk_cool: f32,
    pub chunk_linger: f32,
    pub chunk_sink: f32,
    pub ember_rate: f32,
    pub ember_size: f32,
    pub ember_speed: f32,
    pub ember_lifetime: f32,
    pub ember_rise: f32,
    pub ember_glow: f32,
    pub ember_turbulence: f32,
    pub color_ember_a: Vec3,
    pub color_ember_b: Vec3,
    pub color_ember_c: Vec3,
    pub color_ember_d: Vec3,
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
    pub fissure_radius: f32,
    pub fissure_life: f32,
    pub fissure_arms: f32,
    pub fissure_wander: f32,
    pub fissure_branches: f32,
    pub fissure_branch_length: f32,
    pub fissure_width: f32,
    pub fissure_heat: f32,
    pub fissure_pulse: f32,
    pub fissure_growth: f32,
    pub fissure_rock_size: f32,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub shock_radius: f32,
    pub color_scorch: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_turbulence: f32,
    pub burst_embers: f32,
    pub burst_sparks: f32,
    pub burst_debris: f32,
    pub burst_smoke: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_flash: Vec3,
}

impl SpellSettings for Meteor {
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
        self.arc.read(t, "arc");
        self.arc_curve.read(t, "arcCurve");
        self.radius.read(t, "radius");
        self.facets.read(t, "facets");
        self.lumpiness.read(t, "lumpiness");
        self.lump_scale.read(t, "lumpScale");
        self.surface_roughness.read(t, "surfaceRoughness");
        self.cuts.read(t, "cuts");
        self.cut_depth.read(t, "cutDepth");
        self.craters.read(t, "craters");
        self.crater_depth.read(t, "craterDepth");
        self.crater_size.read(t, "craterSize");
        self.spin.read(t, "spin");
        self.charge_curve.read(t, "chargeCurve");
        self.crack_scale.read(t, "crackScale");
        self.crack_width.read(t, "crackWidth");
        self.crack_branches.read(t, "crackBranches");
        self.crack_glow.read(t, "crackGlow");
        self.crack_flow.read(t, "crackFlow");
        self.crack_flow_speed.read(t, "crackFlowSpeed");
        self.rock_scale.read(t, "rockScale");
        self.facet_tint.read(t, "facetTint");
        self.cavity.read(t, "cavity");
        self.soot.read(t, "soot");
        self.rim_heat.read(t, "rimHeat");
        self.lead_glow.read(t, "leadGlow");
        self.lead_sharp.read(t, "leadSharp");
        self.glow.read(t, "glow");
        self.env_intensity.read(t, "envIntensity");
        self.color_rock.read(t, "colorRock");
        self.color_char.read(t, "colorChar");
        self.color_crack.read(t, "colorCrack");
        self.color_hot.read(t, "colorHot");
        self.trail_span.read(t, "trailSpan");
        self.trail_width.read(t, "trailWidth");
        self.trail_head_size.read(t, "trailHeadSize");
        self.trail_plume.read(t, "trailPlume");
        self.trail_wake_spread.read(t, "trailWakeSpread");
        self.trail_rise.read(t, "trailRise");
        self.trail_bulge.read(t, "trailBulge");
        self.trail_bulge_scale.read(t, "trailBulgeScale");
        self.trail_vortex.read(t, "trailVortex");
        self.trail_ring_frequency.read(t, "trailRingFrequency");
        self.trail_ring_speed.read(t, "trailRingSpeed");
        self.trail_curl.read(t, "trailCurl");
        self.trail_turbulence.read(t, "trailTurbulence");
        self.trail_warp.read(t, "trailWarp");
        self.trail_tongue.read(t, "trailTongue");
        self.trail_stream_stretch.read(t, "trailStreamStretch");
        self.trail_lick.read(t, "trailLick");
        self.trail_wisps.read(t, "trailWisps");
        self.trail_shred.read(t, "trailShred");
        self.trail_octaves.read(t, "trailOctaves");
        self.trail_speed.read(t, "trailSpeed");
        self.trail_buoyancy.read(t, "trailBuoyancy");
        self.trail_detachment.read(t, "trailDetachment");
        self.trail_noise_strength.read(t, "trailNoiseStrength");
        self.trail_noise_frequency.read(t, "trailNoiseFrequency");
        self.trail_softness.read(t, "trailSoftness");
        self.trail_flicker.read(t, "trailFlicker");
        self.trail_density.read(t, "trailDensity");
        self.trail_soot.read(t, "trailSoot");
        self.trail_core_clarity.read(t, "trailCoreClarity");
        self.trail_steps.read(t, "trailSteps");
        self.trail_glow.read(t, "trailGlow");
        self.trail_opacity.read(t, "trailOpacity");
        self.trail_tail_fade.read(t, "trailTailFade");
        self.trail_burnout.read(t, "trailBurnout");
        self.trail_temp_core.read(t, "trailTempCore");
        self.trail_temp_edge.read(t, "trailTempEdge");
        self.trail_emission_curve.read(t, "trailEmissionCurve");
        self.trail_heat_focus.read(t, "trailHeatFocus");
        self.trail_heat_falloff.read(t, "trailHeatFalloff");
        self.trail_heat_follow.read(t, "trailHeatFollow");
        self.trail_tail_heat.read(t, "trailTailHeat");
        self.trail_palette.read(t, "trailPalette");
        self.trail_scatter.read(t, "trailScatter");
        self.trail_scatter_falloff.read(t, "trailScatterFalloff");
        self.color_flame_mid.read(t, "colorFlameMid");
        self.color_flame_edge.read(t, "colorFlameEdge");
        self.color_flame_smoke.read(t, "colorFlameSmoke");
        self.chunk_count.read(t, "chunkCount");
        self.chunk_scale.read(t, "chunkScale");
        self.chunk_speed.read(t, "chunkSpeed");
        self.chunk_forward.read(t, "chunkForward");
        self.chunk_loft.read(t, "chunkLoft");
        self.chunk_gravity.read(t, "chunkGravity");
        self.chunk_spin.read(t, "chunkSpin");
        self.chunk_cool.read(t, "chunkCool");
        self.chunk_linger.read(t, "chunkLinger");
        self.chunk_sink.read(t, "chunkSink");
        self.ember_rate.read(t, "emberRate");
        self.ember_size.read(t, "emberSize");
        self.ember_speed.read(t, "emberSpeed");
        self.ember_lifetime.read(t, "emberLifetime");
        self.ember_rise.read(t, "emberRise");
        self.ember_glow.read(t, "emberGlow");
        self.ember_turbulence.read(t, "emberTurbulence");
        self.color_ember_a.read(t, "colorEmberA");
        self.color_ember_b.read(t, "colorEmberB");
        self.color_ember_c.read(t, "colorEmberC");
        self.color_ember_d.read(t, "colorEmberD");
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
        self.fissure_radius.read(t, "fissureRadius");
        self.fissure_life.read(t, "fissureLife");
        self.fissure_arms.read(t, "fissureArms");
        self.fissure_wander.read(t, "fissureWander");
        self.fissure_branches.read(t, "fissureBranches");
        self.fissure_branch_length.read(t, "fissureBranchLength");
        self.fissure_width.read(t, "fissureWidth");
        self.fissure_heat.read(t, "fissureHeat");
        self.fissure_pulse.read(t, "fissurePulse");
        self.fissure_growth.read(t, "fissureGrowth");
        self.fissure_rock_size.read(t, "fissureRockSize");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.shock_radius.read(t, "shockRadius");
        self.color_scorch.read(t, "colorScorch");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_flicker.read(t, "lightFlicker");
        self.light_flicker_speed.read(t, "lightFlickerSpeed");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_turbulence.read(t, "burstTurbulence");
        self.burst_embers.read(t, "burstEmbers");
        self.burst_sparks.read(t, "burstSparks");
        self.burst_debris.read(t, "burstDebris");
        self.burst_smoke.read(t, "burstSmoke");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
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
