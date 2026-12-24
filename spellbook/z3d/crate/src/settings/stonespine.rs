//! Stone Spine's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `stonespine.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Stonespine {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub slab_count: f32,
    pub cluster_share: f32,
    pub rise_stagger: f32,
    pub front_bias: f32,
    pub width_near: f32,
    pub width: f32,
    pub width_curve: f32,
    pub clumping: f32,
    pub scatter: f32,
    pub cluster_radius: f32,
    pub reach_near: f32,
    pub reach: f32,
    pub reach_curve: f32,
    pub reach_jitter: f32,
    pub min_reach: f32,
    pub plate_width: f32,
    pub plate_width_far: f32,
    pub plate_width_curve: f32,
    pub plate_width_jitter: f32,
    pub min_width: f32,
    pub thickness: f32,
    pub thickness_jitter: f32,
    pub crown: f32,
    pub crown_power: f32,
    pub peak: f32,
    pub peak_width: f32,
    pub rubble: f32,
    pub rubble_scale: f32,
    pub rubble_spread: f32,
    pub hinge_angle: f32,
    pub hinge_jitter: f32,
    pub hinge_align: f32,
    pub hinge_shift: f32,
    pub heave: f32,
    pub burial: f32,
    pub rise_time: f32,
    pub rise_overshoot: f32,
    pub settle: f32,
    pub spring_rate: f32,
    pub birth_scale: f32,
    pub birth_fade: f32,
    pub breach_at: f32,
    pub sink_delay: f32,
    pub sink_time: f32,
    pub sink_depth: f32,
    pub edge_samples: f32,
    pub ragged: f32,
    pub chamfer: f32,
    pub top_inset: f32,
    pub tear: f32,
    pub color_face: Vec3,
    pub color_flank: Vec3,
    pub color_soil: Vec3,
    pub color_soil_deep: Vec3,
    pub color_dust: Vec3,
    pub soil_line: f32,
    pub soil_blur: f32,
    pub soil_smear: f32,
    pub grain: f32,
    pub grain_scale: f32,
    pub speckle: f32,
    pub speckle_scale: f32,
    pub damp: f32,
    pub dust_film: f32,
    pub rim: f32,
    pub rim_power: f32,
    pub rough_face: f32,
    pub rough_soil: f32,
    pub env_intensity: f32,
    pub birth_dust: f32,
    pub glow: f32,
    pub opacity: f32,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_opacity: f32,
    pub dust_rise: f32,
    pub dust_turbulence: f32,
    pub breach_dust: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub grit_rate: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub breach_grit: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub sand_rate: f32,
    pub sand_size: f32,
    pub sand_speed: f32,
    pub sand_lifetime: f32,
    pub sand_fall: f32,
    pub sand_turbulence: f32,
    pub color_sand_a: Vec3,
    pub color_sand_b: Vec3,
    pub color_sand_c: Vec3,
    pub color_sand_d: Vec3,
    pub crack_radius: f32,
    pub crack_life: f32,
    pub crack_intensity: f32,
    pub crack_width: f32,
    pub color_crack: Vec3,
    pub color_crack_edge: Vec3,
    pub ring_radius: f32,
    pub ring_life: f32,
    pub color_ring_a: Vec3,
    pub color_ring_b: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_dust: f32,
    pub burst_grit: f32,
    pub shock_radius: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Stonespine {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.slab_count.read(t, "slabCount");
        self.cluster_share.read(t, "clusterShare");
        self.rise_stagger.read(t, "riseStagger");
        self.front_bias.read(t, "frontBias");
        self.width_near.read(t, "widthNear");
        self.width.read(t, "width");
        self.width_curve.read(t, "widthCurve");
        self.clumping.read(t, "clumping");
        self.scatter.read(t, "scatter");
        self.cluster_radius.read(t, "clusterRadius");
        self.reach_near.read(t, "reachNear");
        self.reach.read(t, "reach");
        self.reach_curve.read(t, "reachCurve");
        self.reach_jitter.read(t, "reachJitter");
        self.min_reach.read(t, "minReach");
        self.plate_width.read(t, "plateWidth");
        self.plate_width_far.read(t, "plateWidthFar");
        self.plate_width_curve.read(t, "plateWidthCurve");
        self.plate_width_jitter.read(t, "plateWidthJitter");
        self.min_width.read(t, "minWidth");
        self.thickness.read(t, "thickness");
        self.thickness_jitter.read(t, "thicknessJitter");
        self.crown.read(t, "crown");
        self.crown_power.read(t, "crownPower");
        self.peak.read(t, "peak");
        self.peak_width.read(t, "peakWidth");
        self.rubble.read(t, "rubble");
        self.rubble_scale.read(t, "rubbleScale");
        self.rubble_spread.read(t, "rubbleSpread");
        self.hinge_angle.read(t, "hingeAngle");
        self.hinge_jitter.read(t, "hingeJitter");
        self.hinge_align.read(t, "hingeAlign");
        self.hinge_shift.read(t, "hingeShift");
        self.heave.read(t, "heave");
        self.burial.read(t, "burial");
        self.rise_time.read(t, "riseTime");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle.read(t, "settle");
        self.spring_rate.read(t, "springRate");
        self.birth_scale.read(t, "birthScale");
        self.birth_fade.read(t, "birthFade");
        self.breach_at.read(t, "breachAt");
        self.sink_delay.read(t, "sinkDelay");
        self.sink_time.read(t, "sinkTime");
        self.sink_depth.read(t, "sinkDepth");
        self.edge_samples.read(t, "edgeSamples");
        self.ragged.read(t, "ragged");
        self.chamfer.read(t, "chamfer");
        self.top_inset.read(t, "topInset");
        self.tear.read(t, "tear");
        self.color_face.read(t, "colorFace");
        self.color_flank.read(t, "colorFlank");
        self.color_soil.read(t, "colorSoil");
        self.color_soil_deep.read(t, "colorSoilDeep");
        self.color_dust.read(t, "colorDust");
        self.soil_line.read(t, "soilLine");
        self.soil_blur.read(t, "soilBlur");
        self.soil_smear.read(t, "soilSmear");
        self.grain.read(t, "grain");
        self.grain_scale.read(t, "grainScale");
        self.speckle.read(t, "speckle");
        self.speckle_scale.read(t, "speckleScale");
        self.damp.read(t, "damp");
        self.dust_film.read(t, "dustFilm");
        self.rim.read(t, "rim");
        self.rim_power.read(t, "rimPower");
        self.rough_face.read(t, "roughFace");
        self.rough_soil.read(t, "roughSoil");
        self.env_intensity.read(t, "envIntensity");
        self.birth_dust.read(t, "birthDust");
        self.glow.read(t, "glow");
        self.opacity.read(t, "opacity");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_rise.read(t, "dustRise");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.breach_dust.read(t, "breachDust");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.grit_rate.read(t, "gritRate");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.breach_grit.read(t, "breachGrit");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.sand_rate.read(t, "sandRate");
        self.sand_size.read(t, "sandSize");
        self.sand_speed.read(t, "sandSpeed");
        self.sand_lifetime.read(t, "sandLifetime");
        self.sand_fall.read(t, "sandFall");
        self.sand_turbulence.read(t, "sandTurbulence");
        self.color_sand_a.read(t, "colorSandA");
        self.color_sand_b.read(t, "colorSandB");
        self.color_sand_c.read(t, "colorSandC");
        self.color_sand_d.read(t, "colorSandD");
        self.crack_radius.read(t, "crackRadius");
        self.crack_life.read(t, "crackLife");
        self.crack_intensity.read(t, "crackIntensity");
        self.crack_width.read(t, "crackWidth");
        self.color_crack.read(t, "colorCrack");
        self.color_crack_edge.read(t, "colorCrackEdge");
        self.ring_radius.read(t, "ringRadius");
        self.ring_life.read(t, "ringLife");
        self.color_ring_a.read(t, "colorRingA");
        self.color_ring_b.read(t, "colorRingB");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_dust.read(t, "burstDust");
        self.burst_grit.read(t, "burstGrit");
        self.shock_radius.read(t, "shockRadius");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.color_flash.read(t, "colorFlash");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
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
