//! Glacial Crown's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `glacier.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Glacier {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub snap_time: f32,
    pub lifetime: f32,
    pub shatter_delay: f32,
    pub shatter_stagger: f32,
    pub sink_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub spike_count: f32,
    pub density: f32,
    pub ring_share: f32,
    pub core_share: f32,
    pub late_share: f32,
    pub ring_seat: f32,
    pub ring_scatter: f32,
    pub skirt_seat: f32,
    pub skirt_band: f32,
    pub skirt_bias: f32,
    pub core_spread: f32,
    pub ring_height: f32,
    pub ring_wave: f32,
    pub skirt_height: f32,
    pub core_height: f32,
    pub height_jitter: f32,
    pub ring_lean: f32,
    pub skirt_lean: f32,
    pub core_lean: f32,
    pub lean_jitter: f32,
    pub fan: f32,
    pub twist: f32,
    pub rubble: f32,
    pub rubble_scale: f32,
    pub radius: f32,
    pub radius_jitter: f32,
    pub taper: f32,
    pub facets: f32,
    pub roughness: f32,
    pub bend: f32,
    pub rise_time: f32,
    pub rise_overshoot: f32,
    pub settle: f32,
    pub sweep_time: f32,
    pub skirt_delay: f32,
    pub skirt_wave: f32,
    pub core_delay: f32,
    pub stagger: f32,
    pub bloom_spread: f32,
    pub color_glass: Vec3,
    pub color_edge: Vec3,
    pub color_prism_a: Vec3,
    pub color_prism_b: Vec3,
    pub color_core: Vec3,
    pub color_tip: Vec3,
    pub body: f32,
    pub edge_power: f32,
    pub edge_gain: f32,
    pub dispersion: f32,
    pub pipe: f32,
    pub tip_bias: f32,
    pub bands: f32,
    pub pulse_speed: f32,
    pub tip_start: f32,
    pub tip_glow: f32,
    pub stria: f32,
    pub stria_scale: f32,
    pub env_intensity: f32,
    pub specular: f32,
    pub glow: f32,
    pub opacity: f32,
    pub birth_glow: f32,
    pub birth_fade: f32,
    pub front_rough: f32,
    pub front_width: f32,
    pub front_glow: f32,
    pub shatter_scale: f32,
    pub shatter_edge: f32,
    pub shatter_glow: f32,
    pub field_boundary: f32,
    pub field_boundary_glow: f32,
    pub field_fill: f32,
    pub field_falloff: f32,
    pub field_plates: f32,
    pub field_plate_scale: f32,
    pub field_seam: f32,
    pub field_fingers: f32,
    pub field_finger_scale: f32,
    pub field_warp: f32,
    pub field_crawl: f32,
    pub field_rings: f32,
    pub field_ring_speed: f32,
    pub field_sweep: f32,
    pub field_sweep_speed: f32,
    pub field_core: f32,
    pub field_core_size: f32,
    pub field_pulse: f32,
    pub field_pulse_speed: f32,
    pub field_opacity: f32,
    pub field_height: f32,
    pub color_field: Vec3,
    pub color_field_edge: Vec3,
    pub veil: f32,
    pub veil_height: f32,
    pub veil_radius: f32,
    pub veil_flare: f32,
    pub veil_billow: f32,
    pub veil_scale: f32,
    pub veil_stretch: f32,
    pub veil_flow: f32,
    pub veil_erode: f32,
    pub veil_falloff: f32,
    pub veil_spin: f32,
    pub veil_soft_fade: f32,
    pub color_veil: Vec3,
    pub color_veil_crest: Vec3,
    pub trail_frost_rate: f32,
    pub trail_frost_radius: f32,
    pub frost_spread: f32,
    pub frost_life: f32,
    pub frost_intensity: f32,
    pub frost_crystals: f32,
    pub frost_collar: f32,
    pub rime_rate: f32,
    pub rime_radius: f32,
    pub color_frost: Vec3,
    pub color_frost_edge: Vec3,
    pub shock_radius: f32,
    pub ring_rate: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub mist_rate: f32,
    pub mist_size: f32,
    pub mist_speed: f32,
    pub mist_lifetime: f32,
    pub mist_opacity: f32,
    pub mist_rise: f32,
    pub mist_turbulence: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub shard_size: f32,
    pub shard_speed: f32,
    pub shard_lifetime: f32,
    pub shard_gravity: f32,
    pub breach_shards: f32,
    pub shatter_shards: f32,
    pub color_shard_a: Vec3,
    pub color_shard_b: Vec3,
    pub color_shard_c: Vec3,
    pub color_shard_d: Vec3,
    pub glitter_rate: f32,
    pub glitter_size: f32,
    pub glitter_speed: f32,
    pub glitter_lifetime: f32,
    pub glitter_rise: f32,
    pub glitter_turbulence: f32,
    pub glitter_glow: f32,
    pub color_glitter_a: Vec3,
    pub color_glitter_b: Vec3,
    pub color_glitter_c: Vec3,
    pub color_glitter_d: Vec3,
    pub snow_rate: f32,
    pub snow_size: f32,
    pub snow_speed: f32,
    pub snow_lifetime: f32,
    pub snow_fall: f32,
    pub snow_turbulence: f32,
    pub snow_glow: f32,
    pub snow_inset: f32,
    pub snow_height: f32,
    pub color_snow_a: Vec3,
    pub color_snow_b: Vec3,
    pub color_snow_c: Vec3,
    pub color_snow_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_color: Vec3,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_shards: f32,
    pub burst_mist: f32,
    pub burst_glitter: f32,
    pub vapour_rate: f32,
    pub vapour_size: f32,
    pub vapour_intensity: f32,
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

impl SpellSettings for Glacier {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.snap_time.read(t, "snapTime");
        self.lifetime.read(t, "lifetime");
        self.shatter_delay.read(t, "shatterDelay");
        self.shatter_stagger.read(t, "shatterStagger");
        self.sink_time.read(t, "sinkTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.spike_count.read(t, "spikeCount");
        self.density.read(t, "density");
        self.ring_share.read(t, "ringShare");
        self.core_share.read(t, "coreShare");
        self.late_share.read(t, "lateShare");
        self.ring_seat.read(t, "ringSeat");
        self.ring_scatter.read(t, "ringScatter");
        self.skirt_seat.read(t, "skirtSeat");
        self.skirt_band.read(t, "skirtBand");
        self.skirt_bias.read(t, "skirtBias");
        self.core_spread.read(t, "coreSpread");
        self.ring_height.read(t, "ringHeight");
        self.ring_wave.read(t, "ringWave");
        self.skirt_height.read(t, "skirtHeight");
        self.core_height.read(t, "coreHeight");
        self.height_jitter.read(t, "heightJitter");
        self.ring_lean.read(t, "ringLean");
        self.skirt_lean.read(t, "skirtLean");
        self.core_lean.read(t, "coreLean");
        self.lean_jitter.read(t, "leanJitter");
        self.fan.read(t, "fan");
        self.twist.read(t, "twist");
        self.rubble.read(t, "rubble");
        self.rubble_scale.read(t, "rubbleScale");
        self.radius.read(t, "radius");
        self.radius_jitter.read(t, "radiusJitter");
        self.taper.read(t, "taper");
        self.facets.read(t, "facets");
        self.roughness.read(t, "roughness");
        self.bend.read(t, "bend");
        self.rise_time.read(t, "riseTime");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle.read(t, "settle");
        self.sweep_time.read(t, "sweepTime");
        self.skirt_delay.read(t, "skirtDelay");
        self.skirt_wave.read(t, "skirtWave");
        self.core_delay.read(t, "coreDelay");
        self.stagger.read(t, "stagger");
        self.bloom_spread.read(t, "bloomSpread");
        self.color_glass.read(t, "colorGlass");
        self.color_edge.read(t, "colorEdge");
        self.color_prism_a.read(t, "colorPrismA");
        self.color_prism_b.read(t, "colorPrismB");
        self.color_core.read(t, "colorCore");
        self.color_tip.read(t, "colorTip");
        self.body.read(t, "body");
        self.edge_power.read(t, "edgePower");
        self.edge_gain.read(t, "edgeGain");
        self.dispersion.read(t, "dispersion");
        self.pipe.read(t, "pipe");
        self.tip_bias.read(t, "tipBias");
        self.bands.read(t, "bands");
        self.pulse_speed.read(t, "pulseSpeed");
        self.tip_start.read(t, "tipStart");
        self.tip_glow.read(t, "tipGlow");
        self.stria.read(t, "stria");
        self.stria_scale.read(t, "striaScale");
        self.env_intensity.read(t, "envIntensity");
        self.specular.read(t, "specular");
        self.glow.read(t, "glow");
        self.opacity.read(t, "opacity");
        self.birth_glow.read(t, "birthGlow");
        self.birth_fade.read(t, "birthFade");
        self.front_rough.read(t, "frontRough");
        self.front_width.read(t, "frontWidth");
        self.front_glow.read(t, "frontGlow");
        self.shatter_scale.read(t, "shatterScale");
        self.shatter_edge.read(t, "shatterEdge");
        self.shatter_glow.read(t, "shatterGlow");
        self.field_boundary.read(t, "fieldBoundary");
        self.field_boundary_glow.read(t, "fieldBoundaryGlow");
        self.field_fill.read(t, "fieldFill");
        self.field_falloff.read(t, "fieldFalloff");
        self.field_plates.read(t, "fieldPlates");
        self.field_plate_scale.read(t, "fieldPlateScale");
        self.field_seam.read(t, "fieldSeam");
        self.field_fingers.read(t, "fieldFingers");
        self.field_finger_scale.read(t, "fieldFingerScale");
        self.field_warp.read(t, "fieldWarp");
        self.field_crawl.read(t, "fieldCrawl");
        self.field_rings.read(t, "fieldRings");
        self.field_ring_speed.read(t, "fieldRingSpeed");
        self.field_sweep.read(t, "fieldSweep");
        self.field_sweep_speed.read(t, "fieldSweepSpeed");
        self.field_core.read(t, "fieldCore");
        self.field_core_size.read(t, "fieldCoreSize");
        self.field_pulse.read(t, "fieldPulse");
        self.field_pulse_speed.read(t, "fieldPulseSpeed");
        self.field_opacity.read(t, "fieldOpacity");
        self.field_height.read(t, "fieldHeight");
        self.color_field.read(t, "colorField");
        self.color_field_edge.read(t, "colorFieldEdge");
        self.veil.read(t, "veil");
        self.veil_height.read(t, "veilHeight");
        self.veil_radius.read(t, "veilRadius");
        self.veil_flare.read(t, "veilFlare");
        self.veil_billow.read(t, "veilBillow");
        self.veil_scale.read(t, "veilScale");
        self.veil_stretch.read(t, "veilStretch");
        self.veil_flow.read(t, "veilFlow");
        self.veil_erode.read(t, "veilErode");
        self.veil_falloff.read(t, "veilFalloff");
        self.veil_spin.read(t, "veilSpin");
        self.veil_soft_fade.read(t, "veilSoftFade");
        self.color_veil.read(t, "colorVeil");
        self.color_veil_crest.read(t, "colorVeilCrest");
        self.trail_frost_rate.read(t, "trailFrostRate");
        self.trail_frost_radius.read(t, "trailFrostRadius");
        self.frost_spread.read(t, "frostSpread");
        self.frost_life.read(t, "frostLife");
        self.frost_intensity.read(t, "frostIntensity");
        self.frost_crystals.read(t, "frostCrystals");
        self.frost_collar.read(t, "frostCollar");
        self.rime_rate.read(t, "rimeRate");
        self.rime_radius.read(t, "rimeRadius");
        self.color_frost.read(t, "colorFrost");
        self.color_frost_edge.read(t, "colorFrostEdge");
        self.shock_radius.read(t, "shockRadius");
        self.ring_rate.read(t, "ringRate");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.mist_rate.read(t, "mistRate");
        self.mist_size.read(t, "mistSize");
        self.mist_speed.read(t, "mistSpeed");
        self.mist_lifetime.read(t, "mistLifetime");
        self.mist_opacity.read(t, "mistOpacity");
        self.mist_rise.read(t, "mistRise");
        self.mist_turbulence.read(t, "mistTurbulence");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.shard_size.read(t, "shardSize");
        self.shard_speed.read(t, "shardSpeed");
        self.shard_lifetime.read(t, "shardLifetime");
        self.shard_gravity.read(t, "shardGravity");
        self.breach_shards.read(t, "breachShards");
        self.shatter_shards.read(t, "shatterShards");
        self.color_shard_a.read(t, "colorShardA");
        self.color_shard_b.read(t, "colorShardB");
        self.color_shard_c.read(t, "colorShardC");
        self.color_shard_d.read(t, "colorShardD");
        self.glitter_rate.read(t, "glitterRate");
        self.glitter_size.read(t, "glitterSize");
        self.glitter_speed.read(t, "glitterSpeed");
        self.glitter_lifetime.read(t, "glitterLifetime");
        self.glitter_rise.read(t, "glitterRise");
        self.glitter_turbulence.read(t, "glitterTurbulence");
        self.glitter_glow.read(t, "glitterGlow");
        self.color_glitter_a.read(t, "colorGlitterA");
        self.color_glitter_b.read(t, "colorGlitterB");
        self.color_glitter_c.read(t, "colorGlitterC");
        self.color_glitter_d.read(t, "colorGlitterD");
        self.snow_rate.read(t, "snowRate");
        self.snow_size.read(t, "snowSize");
        self.snow_speed.read(t, "snowSpeed");
        self.snow_lifetime.read(t, "snowLifetime");
        self.snow_fall.read(t, "snowFall");
        self.snow_turbulence.read(t, "snowTurbulence");
        self.snow_glow.read(t, "snowGlow");
        self.snow_inset.read(t, "snowInset");
        self.snow_height.read(t, "snowHeight");
        self.color_snow_a.read(t, "colorSnowA");
        self.color_snow_b.read(t, "colorSnowB");
        self.color_snow_c.read(t, "colorSnowC");
        self.color_snow_d.read(t, "colorSnowD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
        self.light_color.read(t, "lightColor");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_shards.read(t, "burstShards");
        self.burst_mist.read(t, "burstMist");
        self.burst_glitter.read(t, "burstGlitter");
        self.vapour_rate.read(t, "vapourRate");
        self.vapour_size.read(t, "vapourSize");
        self.vapour_intensity.read(t, "vapourIntensity");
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
