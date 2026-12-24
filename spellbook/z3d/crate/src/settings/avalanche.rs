//! Avalanche's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `avalanche.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Avalanche {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub lifetime: f32,
    pub settle_time: f32,
    pub runout: f32,
    pub runout_curve: f32,
    pub heap_lead: f32,
    pub heap_width: f32,
    pub heap_floor: f32,
    pub heap_height: f32,
    pub lobes: f32,
    pub lobe_rate: f32,
    pub lobe_volume: f32,
    pub lobe_jitter: f32,
    pub repose: f32,
    pub excess: f32,
    pub slump: f32,
    pub creep: f32,
    pub lobe_scatter: f32,
    pub widen: f32,
    pub bed: f32,
    pub bed_ramp: f32,
    pub bed_width: f32,
    pub bed_curve: f32,
    pub settle_sink: f32,
    pub settle_flatten: f32,
    pub snow_ambient: f32,
    pub snow_wrap: f32,
    pub snow_fresh: f32,
    pub snow_grain: f32,
    pub snow_grain_scale: f32,
    pub snow_glint: f32,
    pub snow_glint_scale: f32,
    pub heap_toe: f32,
    pub heap_opacity: f32,
    pub color_fresh: Vec3,
    pub color_settled: Vec3,
    pub color_face: Vec3,
    pub color_deep: Vec3,
    pub slab_count: f32,
    pub slab_cluster: f32,
    pub slab_cluster_radius: f32,
    pub slab_width_near: f32,
    pub slab_width: f32,
    pub slab_width_curve: f32,
    pub slab_bias: f32,
    pub slab_clump: f32,
    pub slab_scatter: f32,
    pub slab_stagger: f32,
    pub slab_height_near: f32,
    pub slab_height: f32,
    pub slab_height_curve: f32,
    pub slab_height_jitter: f32,
    pub slab_crown: f32,
    pub slab_crown_power: f32,
    pub slab_rubble: f32,
    pub slab_rubble_scale: f32,
    pub slab_radius_near: f32,
    pub slab_radius: f32,
    pub slab_radius_curve: f32,
    pub slab_radius_jitter: f32,
    pub slab_lean: f32,
    pub slab_repose: f32,
    pub slab_lean_ramp: f32,
    pub slab_twist: f32,
    pub slab_tilt: f32,
    pub slab_rise: f32,
    pub slab_overshoot: f32,
    pub slab_settle: f32,
    pub slab_spring: f32,
    pub slab_sink: f32,
    pub slab_birth_scale: f32,
    pub slab_birth_fade: f32,
    pub slab_breach: f32,
    pub slab_retract_sink: f32,
    pub facets: f32,
    pub shear: f32,
    pub taper: f32,
    pub rough: f32,
    pub notch: f32,
    pub slab_roughness: f32,
    pub strata: f32,
    pub strata_scale: f32,
    pub grain: f32,
    pub grain_scale: f32,
    pub fracture: f32,
    pub fracture_sharp: f32,
    pub slab_rim: f32,
    pub slab_rim_power: f32,
    pub slab_glow: f32,
    pub slab_birth_glow: f32,
    pub color_crust: Vec3,
    pub color_fracture: Vec3,
    pub color_shade: Vec3,
    pub color_slab_glow: Vec3,
    pub powder_rate: f32,
    pub powder_speed: f32,
    pub powder_rise: f32,
    pub powder_size: f32,
    pub powder_lifetime: f32,
    pub powder_opacity: f32,
    pub impact_powder: f32,
    pub color_powder_a: Vec3,
    pub color_powder_b: Vec3,
    pub color_powder_c: Vec3,
    pub color_powder_d: Vec3,
    pub drift_rate: f32,
    pub drift_speed: f32,
    pub drift_rise: f32,
    pub drift_size: f32,
    pub drift_lifetime: f32,
    pub drift_turbulence: f32,
    pub color_drift_a: Vec3,
    pub color_drift_b: Vec3,
    pub color_drift_c: Vec3,
    pub color_drift_d: Vec3,
    pub breach_chunks: f32,
    pub impact_chunks: f32,
    pub chunk_speed: f32,
    pub chunk_gravity: f32,
    pub chunk_size: f32,
    pub chunk_lifetime: f32,
    pub color_chunk_a: Vec3,
    pub color_chunk_b: Vec3,
    pub color_chunk_c: Vec3,
    pub color_chunk_d: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub rumble: f32,
    pub light_color: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
}

impl SpellSettings for Avalanche {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.lifetime.read(t, "lifetime");
        self.settle_time.read(t, "settleTime");
        self.runout.read(t, "runout");
        self.runout_curve.read(t, "runoutCurve");
        self.heap_lead.read(t, "heapLead");
        self.heap_width.read(t, "heapWidth");
        self.heap_floor.read(t, "heapFloor");
        self.heap_height.read(t, "heapHeight");
        self.lobes.read(t, "lobes");
        self.lobe_rate.read(t, "lobeRate");
        self.lobe_volume.read(t, "lobeVolume");
        self.lobe_jitter.read(t, "lobeJitter");
        self.repose.read(t, "repose");
        self.excess.read(t, "excess");
        self.slump.read(t, "slump");
        self.creep.read(t, "creep");
        self.lobe_scatter.read(t, "lobeScatter");
        self.widen.read(t, "widen");
        self.bed.read(t, "bed");
        self.bed_ramp.read(t, "bedRamp");
        self.bed_width.read(t, "bedWidth");
        self.bed_curve.read(t, "bedCurve");
        self.settle_sink.read(t, "settleSink");
        self.settle_flatten.read(t, "settleFlatten");
        self.snow_ambient.read(t, "snowAmbient");
        self.snow_wrap.read(t, "snowWrap");
        self.snow_fresh.read(t, "snowFresh");
        self.snow_grain.read(t, "snowGrain");
        self.snow_grain_scale.read(t, "snowGrainScale");
        self.snow_glint.read(t, "snowGlint");
        self.snow_glint_scale.read(t, "snowGlintScale");
        self.heap_toe.read(t, "heapToe");
        self.heap_opacity.read(t, "heapOpacity");
        self.color_fresh.read(t, "colorFresh");
        self.color_settled.read(t, "colorSettled");
        self.color_face.read(t, "colorFace");
        self.color_deep.read(t, "colorDeep");
        self.slab_count.read(t, "slabCount");
        self.slab_cluster.read(t, "slabCluster");
        self.slab_cluster_radius.read(t, "slabClusterRadius");
        self.slab_width_near.read(t, "slabWidthNear");
        self.slab_width.read(t, "slabWidth");
        self.slab_width_curve.read(t, "slabWidthCurve");
        self.slab_bias.read(t, "slabBias");
        self.slab_clump.read(t, "slabClump");
        self.slab_scatter.read(t, "slabScatter");
        self.slab_stagger.read(t, "slabStagger");
        self.slab_height_near.read(t, "slabHeightNear");
        self.slab_height.read(t, "slabHeight");
        self.slab_height_curve.read(t, "slabHeightCurve");
        self.slab_height_jitter.read(t, "slabHeightJitter");
        self.slab_crown.read(t, "slabCrown");
        self.slab_crown_power.read(t, "slabCrownPower");
        self.slab_rubble.read(t, "slabRubble");
        self.slab_rubble_scale.read(t, "slabRubbleScale");
        self.slab_radius_near.read(t, "slabRadiusNear");
        self.slab_radius.read(t, "slabRadius");
        self.slab_radius_curve.read(t, "slabRadiusCurve");
        self.slab_radius_jitter.read(t, "slabRadiusJitter");
        self.slab_lean.read(t, "slabLean");
        self.slab_repose.read(t, "slabRepose");
        self.slab_lean_ramp.read(t, "slabLeanRamp");
        self.slab_twist.read(t, "slabTwist");
        self.slab_tilt.read(t, "slabTilt");
        self.slab_rise.read(t, "slabRise");
        self.slab_overshoot.read(t, "slabOvershoot");
        self.slab_settle.read(t, "slabSettle");
        self.slab_spring.read(t, "slabSpring");
        self.slab_sink.read(t, "slabSink");
        self.slab_birth_scale.read(t, "slabBirthScale");
        self.slab_birth_fade.read(t, "slabBirthFade");
        self.slab_breach.read(t, "slabBreach");
        self.slab_retract_sink.read(t, "slabRetractSink");
        self.facets.read(t, "facets");
        self.shear.read(t, "shear");
        self.taper.read(t, "taper");
        self.rough.read(t, "rough");
        self.notch.read(t, "notch");
        self.slab_roughness.read(t, "slabRoughness");
        self.strata.read(t, "strata");
        self.strata_scale.read(t, "strataScale");
        self.grain.read(t, "grain");
        self.grain_scale.read(t, "grainScale");
        self.fracture.read(t, "fracture");
        self.fracture_sharp.read(t, "fractureSharp");
        self.slab_rim.read(t, "slabRim");
        self.slab_rim_power.read(t, "slabRimPower");
        self.slab_glow.read(t, "slabGlow");
        self.slab_birth_glow.read(t, "slabBirthGlow");
        self.color_crust.read(t, "colorCrust");
        self.color_fracture.read(t, "colorFracture");
        self.color_shade.read(t, "colorShade");
        self.color_slab_glow.read(t, "colorSlabGlow");
        self.powder_rate.read(t, "powderRate");
        self.powder_speed.read(t, "powderSpeed");
        self.powder_rise.read(t, "powderRise");
        self.powder_size.read(t, "powderSize");
        self.powder_lifetime.read(t, "powderLifetime");
        self.powder_opacity.read(t, "powderOpacity");
        self.impact_powder.read(t, "impactPowder");
        self.color_powder_a.read(t, "colorPowderA");
        self.color_powder_b.read(t, "colorPowderB");
        self.color_powder_c.read(t, "colorPowderC");
        self.color_powder_d.read(t, "colorPowderD");
        self.drift_rate.read(t, "driftRate");
        self.drift_speed.read(t, "driftSpeed");
        self.drift_rise.read(t, "driftRise");
        self.drift_size.read(t, "driftSize");
        self.drift_lifetime.read(t, "driftLifetime");
        self.drift_turbulence.read(t, "driftTurbulence");
        self.color_drift_a.read(t, "colorDriftA");
        self.color_drift_b.read(t, "colorDriftB");
        self.color_drift_c.read(t, "colorDriftC");
        self.color_drift_d.read(t, "colorDriftD");
        self.breach_chunks.read(t, "breachChunks");
        self.impact_chunks.read(t, "impactChunks");
        self.chunk_speed.read(t, "chunkSpeed");
        self.chunk_gravity.read(t, "chunkGravity");
        self.chunk_size.read(t, "chunkSize");
        self.chunk_lifetime.read(t, "chunkLifetime");
        self.color_chunk_a.read(t, "colorChunkA");
        self.color_chunk_b.read(t, "colorChunkB");
        self.color_chunk_c.read(t, "colorChunkC");
        self.color_chunk_d.read(t, "colorChunkD");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.rumble.read(t, "rumble");
        self.light_color.read(t, "lightColor");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_speed.read(t, "lightPulseSpeed");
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
