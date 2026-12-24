//! Voltaic Snare's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `snare.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Snare {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub snap_time: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub leash_strands: f32,
    pub leash_sag: f32,
    pub leash_spread: f32,
    pub leash_kink: f32,
    pub leash_width: f32,
    pub leash_cling: f32,
    pub strands: f32,
    pub height: f32,
    pub height_curve: f32,
    pub throat: f32,
    pub column_spread: f32,
    pub column_curve: f32,
    pub column_flare: f32,
    pub column_twist: f32,
    pub column_spin: f32,
    pub column_kink: f32,
    pub column_width: f32,
    pub column_taper: f32,
    pub tendrils: f32,
    pub tendril_inner: f32,
    pub tendril_reach: f32,
    pub tendril_curve: f32,
    pub tendril_wander: f32,
    pub tendril_arch: f32,
    pub tendril_hug: f32,
    pub tendril_spin: f32,
    pub tendril_kink: f32,
    pub tendril_width: f32,
    pub tendril_dim: f32,
    pub rim_arcs: f32,
    pub rim_span: f32,
    pub rim_speed: f32,
    pub rim_height: f32,
    pub rim_jitter: f32,
    pub rim_kink: f32,
    pub rim_width: f32,
    pub rim_dim: f32,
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
    pub width: f32,
    pub core_sharp: f32,
    pub glow_width: f32,
    pub glow_falloff: f32,
    pub glow_opacity: f32,
    pub soft_fade: f32,
    pub color_core: Vec3,
    pub color_inner: Vec3,
    pub color_outer: Vec3,
    pub color_halo: Vec3,
    pub glow: f32,
    pub opacity: f32,
    pub field_boundary: f32,
    pub field_boundary_glow: f32,
    pub field_fill: f32,
    pub field_falloff: f32,
    pub field_veins: f32,
    pub field_vein_scale: f32,
    pub field_vein_sharp: f32,
    pub field_warp: f32,
    pub field_crawl: f32,
    pub field_rings: f32,
    pub field_ring_speed: f32,
    pub field_spokes: f32,
    pub field_spoke_length: f32,
    pub field_spin: f32,
    pub field_core: f32,
    pub field_core_size: f32,
    pub field_pulse: f32,
    pub field_pulse_speed: f32,
    pub field_opacity: f32,
    pub field_height: f32,
    pub color_field: Vec3,
    pub color_field_edge: Vec3,
    pub arc_rate: f32,
    pub arc_radius: f32,
    pub arc_life: f32,
    pub arc_intensity: f32,
    pub arc_branches: f32,
    pub trail_rate: f32,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub color_arc: Vec3,
    pub color_ember: Vec3,
    pub color_scorch: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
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
    pub updraft_rate: f32,
    pub updraft_size: f32,
    pub updraft_speed: f32,
    pub updraft_lifetime: f32,
    pub updraft_rise: f32,
    pub updraft_inset: f32,
    pub updraft_turbulence: f32,
    pub color_updraft_a: Vec3,
    pub color_updraft_b: Vec3,
    pub color_updraft_c: Vec3,
    pub color_updraft_d: Vec3,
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
    pub debris_rate: f32,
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
    pub light_height: f32,
    pub light_color: Vec3,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_sparks: f32,
    pub burst_debris: f32,
    pub pulse_rate: f32,
    pub pulse_size: f32,
    pub pulse_intensity: f32,
    pub ring_rate: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub hold_shake: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
}

impl SpellSettings for Snare {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.snap_time.read(t, "snapTime");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.leash_strands.read(t, "leashStrands");
        self.leash_sag.read(t, "leashSag");
        self.leash_spread.read(t, "leashSpread");
        self.leash_kink.read(t, "leashKink");
        self.leash_width.read(t, "leashWidth");
        self.leash_cling.read(t, "leashCling");
        self.strands.read(t, "strands");
        self.height.read(t, "height");
        self.height_curve.read(t, "heightCurve");
        self.throat.read(t, "throat");
        self.column_spread.read(t, "columnSpread");
        self.column_curve.read(t, "columnCurve");
        self.column_flare.read(t, "columnFlare");
        self.column_twist.read(t, "columnTwist");
        self.column_spin.read(t, "columnSpin");
        self.column_kink.read(t, "columnKink");
        self.column_width.read(t, "columnWidth");
        self.column_taper.read(t, "columnTaper");
        self.tendrils.read(t, "tendrils");
        self.tendril_inner.read(t, "tendrilInner");
        self.tendril_reach.read(t, "tendrilReach");
        self.tendril_curve.read(t, "tendrilCurve");
        self.tendril_wander.read(t, "tendrilWander");
        self.tendril_arch.read(t, "tendrilArch");
        self.tendril_hug.read(t, "tendrilHug");
        self.tendril_spin.read(t, "tendrilSpin");
        self.tendril_kink.read(t, "tendrilKink");
        self.tendril_width.read(t, "tendrilWidth");
        self.tendril_dim.read(t, "tendrilDim");
        self.rim_arcs.read(t, "rimArcs");
        self.rim_span.read(t, "rimSpan");
        self.rim_speed.read(t, "rimSpeed");
        self.rim_height.read(t, "rimHeight");
        self.rim_jitter.read(t, "rimJitter");
        self.rim_kink.read(t, "rimKink");
        self.rim_width.read(t, "rimWidth");
        self.rim_dim.read(t, "rimDim");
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
        self.width.read(t, "width");
        self.core_sharp.read(t, "coreSharp");
        self.glow_width.read(t, "glowWidth");
        self.glow_falloff.read(t, "glowFalloff");
        self.glow_opacity.read(t, "glowOpacity");
        self.soft_fade.read(t, "softFade");
        self.color_core.read(t, "colorCore");
        self.color_inner.read(t, "colorInner");
        self.color_outer.read(t, "colorOuter");
        self.color_halo.read(t, "colorHalo");
        self.glow.read(t, "glow");
        self.opacity.read(t, "opacity");
        self.field_boundary.read(t, "fieldBoundary");
        self.field_boundary_glow.read(t, "fieldBoundaryGlow");
        self.field_fill.read(t, "fieldFill");
        self.field_falloff.read(t, "fieldFalloff");
        self.field_veins.read(t, "fieldVeins");
        self.field_vein_scale.read(t, "fieldVeinScale");
        self.field_vein_sharp.read(t, "fieldVeinSharp");
        self.field_warp.read(t, "fieldWarp");
        self.field_crawl.read(t, "fieldCrawl");
        self.field_rings.read(t, "fieldRings");
        self.field_ring_speed.read(t, "fieldRingSpeed");
        self.field_spokes.read(t, "fieldSpokes");
        self.field_spoke_length.read(t, "fieldSpokeLength");
        self.field_spin.read(t, "fieldSpin");
        self.field_core.read(t, "fieldCore");
        self.field_core_size.read(t, "fieldCoreSize");
        self.field_pulse.read(t, "fieldPulse");
        self.field_pulse_speed.read(t, "fieldPulseSpeed");
        self.field_opacity.read(t, "fieldOpacity");
        self.field_height.read(t, "fieldHeight");
        self.color_field.read(t, "colorField");
        self.color_field_edge.read(t, "colorFieldEdge");
        self.arc_rate.read(t, "arcRate");
        self.arc_radius.read(t, "arcRadius");
        self.arc_life.read(t, "arcLife");
        self.arc_intensity.read(t, "arcIntensity");
        self.arc_branches.read(t, "arcBranches");
        self.trail_rate.read(t, "trailRate");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.color_arc.read(t, "colorArc");
        self.color_ember.read(t, "colorEmber");
        self.color_scorch.read(t, "colorScorch");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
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
        self.updraft_rate.read(t, "updraftRate");
        self.updraft_size.read(t, "updraftSize");
        self.updraft_speed.read(t, "updraftSpeed");
        self.updraft_lifetime.read(t, "updraftLifetime");
        self.updraft_rise.read(t, "updraftRise");
        self.updraft_inset.read(t, "updraftInset");
        self.updraft_turbulence.read(t, "updraftTurbulence");
        self.color_updraft_a.read(t, "colorUpdraftA");
        self.color_updraft_b.read(t, "colorUpdraftB");
        self.color_updraft_c.read(t, "colorUpdraftC");
        self.color_updraft_d.read(t, "colorUpdraftD");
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
        self.debris_rate.read(t, "debrisRate");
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
        self.light_height.read(t, "lightHeight");
        self.light_color.read(t, "lightColor");
        self.light_flicker.read(t, "lightFlicker");
        self.light_flicker_speed.read(t, "lightFlickerSpeed");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_sparks.read(t, "burstSparks");
        self.burst_debris.read(t, "burstDebris");
        self.pulse_rate.read(t, "pulseRate");
        self.pulse_size.read(t, "pulseSize");
        self.pulse_intensity.read(t, "pulseIntensity");
        self.ring_rate.read(t, "ringRate");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.hold_shake.read(t, "holdShake");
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
