//! Frost Lance's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `ice.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Ice {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub width_near: f32,
    pub width: f32,
    pub width_curve: f32,
    pub spike_count: f32,
    pub density: f32,
    pub clumping: f32,
    pub scatter: f32,
    pub front_bias: f32,
    pub height_near: f32,
    pub height: f32,
    pub height_curve: f32,
    pub height_jitter: f32,
    pub crown: f32,
    pub peak: f32,
    pub peak_width: f32,
    pub rubble: f32,
    pub rubble_scale: f32,
    pub radius: f32,
    pub radius_jitter: f32,
    pub taper: f32,
    pub facets: f32,
    pub roughness: f32,
    pub bend: f32,
    pub lean: f32,
    pub lean_jitter: f32,
    pub twist: f32,
    pub rise_time: f32,
    pub rise_overshoot: f32,
    pub rise_stagger: f32,
    pub settle: f32,
    pub shatter_delay: f32,
    pub sink_time: f32,
    pub color_deep: Vec3,
    pub color_ice: Vec3,
    pub color_rim: Vec3,
    pub color_core: Vec3,
    pub opacity: f32,
    pub depth_tint: f32,
    pub fresnel: f32,
    pub fresnel_power: f32,
    pub translucency: f32,
    pub env_intensity: f32,
    pub facet_sharp: f32,
    pub fracture: f32,
    pub fracture_scale: f32,
    pub veins: f32,
    pub vein_scale: f32,
    pub glint: f32,
    pub glint_scale: f32,
    pub glint_speed: f32,
    pub frost_line: f32,
    pub glow: f32,
    pub edge_glow: f32,
    pub birth_glow: f32,
    pub birth_fade: f32,
    pub frost_spread: f32,
    pub frost_rate: f32,
    pub frost_life: f32,
    pub frost_intensity: f32,
    pub frost_crystals: f32,
    pub color_frost: Vec3,
    pub color_frost_edge: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub mist_rate: f32,
    pub mist_size: f32,
    pub mist_speed: f32,
    pub mist_lifetime: f32,
    pub mist_opacity: f32,
    pub mist_rise: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub breach_shards: f32,
    pub shard_size: f32,
    pub shard_speed: f32,
    pub shard_lifetime: f32,
    pub shard_gravity: f32,
    pub color_shard_a: Vec3,
    pub color_shard_b: Vec3,
    pub color_shard_c: Vec3,
    pub color_shard_d: Vec3,
    pub sparkle_rate: f32,
    pub sparkle_size: f32,
    pub sparkle_speed: f32,
    pub sparkle_lifetime: f32,
    pub sparkle_rise: f32,
    pub sparkle_turbulence: f32,
    pub color_sparkle_a: Vec3,
    pub color_sparkle_b: Vec3,
    pub color_sparkle_c: Vec3,
    pub color_sparkle_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_shards: f32,
    pub impact_shake: f32,
    pub impact_flash: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
}

impl SpellSettings for Ice {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.width_near.read(t, "widthNear");
        self.width.read(t, "width");
        self.width_curve.read(t, "widthCurve");
        self.spike_count.read(t, "spikeCount");
        self.density.read(t, "density");
        self.clumping.read(t, "clumping");
        self.scatter.read(t, "scatter");
        self.front_bias.read(t, "frontBias");
        self.height_near.read(t, "heightNear");
        self.height.read(t, "height");
        self.height_curve.read(t, "heightCurve");
        self.height_jitter.read(t, "heightJitter");
        self.crown.read(t, "crown");
        self.peak.read(t, "peak");
        self.peak_width.read(t, "peakWidth");
        self.rubble.read(t, "rubble");
        self.rubble_scale.read(t, "rubbleScale");
        self.radius.read(t, "radius");
        self.radius_jitter.read(t, "radiusJitter");
        self.taper.read(t, "taper");
        self.facets.read(t, "facets");
        self.roughness.read(t, "roughness");
        self.bend.read(t, "bend");
        self.lean.read(t, "lean");
        self.lean_jitter.read(t, "leanJitter");
        self.twist.read(t, "twist");
        self.rise_time.read(t, "riseTime");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.rise_stagger.read(t, "riseStagger");
        self.settle.read(t, "settle");
        self.shatter_delay.read(t, "shatterDelay");
        self.sink_time.read(t, "sinkTime");
        self.color_deep.read(t, "colorDeep");
        self.color_ice.read(t, "colorIce");
        self.color_rim.read(t, "colorRim");
        self.color_core.read(t, "colorCore");
        self.opacity.read(t, "opacity");
        self.depth_tint.read(t, "depthTint");
        self.fresnel.read(t, "fresnel");
        self.fresnel_power.read(t, "fresnelPower");
        self.translucency.read(t, "translucency");
        self.env_intensity.read(t, "envIntensity");
        self.facet_sharp.read(t, "facetSharp");
        self.fracture.read(t, "fracture");
        self.fracture_scale.read(t, "fractureScale");
        self.veins.read(t, "veins");
        self.vein_scale.read(t, "veinScale");
        self.glint.read(t, "glint");
        self.glint_scale.read(t, "glintScale");
        self.glint_speed.read(t, "glintSpeed");
        self.frost_line.read(t, "frostLine");
        self.glow.read(t, "glow");
        self.edge_glow.read(t, "edgeGlow");
        self.birth_glow.read(t, "birthGlow");
        self.birth_fade.read(t, "birthFade");
        self.frost_spread.read(t, "frostSpread");
        self.frost_rate.read(t, "frostRate");
        self.frost_life.read(t, "frostLife");
        self.frost_intensity.read(t, "frostIntensity");
        self.frost_crystals.read(t, "frostCrystals");
        self.color_frost.read(t, "colorFrost");
        self.color_frost_edge.read(t, "colorFrostEdge");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.mist_rate.read(t, "mistRate");
        self.mist_size.read(t, "mistSize");
        self.mist_speed.read(t, "mistSpeed");
        self.mist_lifetime.read(t, "mistLifetime");
        self.mist_opacity.read(t, "mistOpacity");
        self.mist_rise.read(t, "mistRise");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.breach_shards.read(t, "breachShards");
        self.shard_size.read(t, "shardSize");
        self.shard_speed.read(t, "shardSpeed");
        self.shard_lifetime.read(t, "shardLifetime");
        self.shard_gravity.read(t, "shardGravity");
        self.color_shard_a.read(t, "colorShardA");
        self.color_shard_b.read(t, "colorShardB");
        self.color_shard_c.read(t, "colorShardC");
        self.color_shard_d.read(t, "colorShardD");
        self.sparkle_rate.read(t, "sparkleRate");
        self.sparkle_size.read(t, "sparkleSize");
        self.sparkle_speed.read(t, "sparkleSpeed");
        self.sparkle_lifetime.read(t, "sparkleLifetime");
        self.sparkle_rise.read(t, "sparkleRise");
        self.sparkle_turbulence.read(t, "sparkleTurbulence");
        self.color_sparkle_a.read(t, "colorSparkleA");
        self.color_sparkle_b.read(t, "colorSparkleB");
        self.color_sparkle_c.read(t, "colorSparkleC");
        self.color_sparkle_d.read(t, "colorSparkleD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_shards.read(t, "burstShards");
        self.impact_shake.read(t, "impactShake");
        self.impact_flash.read(t, "impactFlash");
        self.shake_duration.read(t, "shakeDuration");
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
