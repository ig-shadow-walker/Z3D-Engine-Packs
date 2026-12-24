//! Ink Bloom's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `inkbloom.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Inkbloom {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub pigment_delay: f32,
    pub hold_time: f32,
    pub fade_time: f32,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub drop_lift: f32,
    pub drop_rate: f32,
    pub wash_height: f32,
    pub wash_spread: f32,
    pub wash_spread_power: f32,
    pub wash_edge: f32,
    pub wash_clip_soft: f32,
    pub wash_core: f32,
    pub wash_falloff: f32,
    pub wash_film: f32,
    pub wash_granulation: f32,
    pub wash_gran_scale: f32,
    pub wash_ring: f32,
    pub wash_ring_width: f32,
    pub wash_dry_time: f32,
    pub wash_wet_darken: f32,
    pub wash_gloss: f32,
    pub wash_gloss_power: f32,
    pub wash_meniscus: f32,
    pub wash_opacity: f32,
    pub wash_ceiling: f32,
    pub wash_soft_fade: f32,
    pub wash_tint: f32,
    pub wash_tint_density: f32,
    pub wash_color_thin: Vec3,
    pub wash_color_body: Vec3,
    pub wash_color_deep: Vec3,
    pub wash_color_pool: Vec3,
    pub wash_color_ring: Vec3,
    pub wash_color_wet: Vec3,
    pub wash_color_gloss: Vec3,
    pub bloom_height: f32,
    pub bloom_spread: f32,
    pub bloom_spread_power: f32,
    pub bloom_edge: f32,
    pub bloom_clip_soft: f32,
    pub bloom_sources: f32,
    pub bloom_source_scatter: f32,
    pub bloom_source_delay: f32,
    pub bloom_finger: f32,
    pub bloom_finger_max: f32,
    pub bloom_coarse: f32,
    pub bloom_onset: f32,
    pub bloom_growth: f32,
    pub bloom_growth_max: f32,
    pub bloom_core: f32,
    pub bloom_falloff: f32,
    pub bloom_film: f32,
    pub bloom_granulation: f32,
    pub bloom_gran_scale: f32,
    pub bloom_ring: f32,
    pub bloom_ring_width: f32,
    pub bloom_dry_time: f32,
    pub bloom_wet_darken: f32,
    pub bloom_gloss: f32,
    pub bloom_gloss_power: f32,
    pub bloom_meniscus: f32,
    pub bloom_opacity: f32,
    pub bloom_ceiling: f32,
    pub bloom_soft_fade: f32,
    pub bloom_tint: f32,
    pub bloom_tint_density: f32,
    pub bloom_color_thin: Vec3,
    pub bloom_color_body: Vec3,
    pub bloom_color_deep: Vec3,
    pub bloom_color_pool: Vec3,
    pub bloom_color_ring: Vec3,
    pub bloom_color_wet: Vec3,
    pub bloom_color_gloss: Vec3,
    pub grain_rate: f32,
    pub grain_size: f32,
    pub grain_speed: f32,
    pub grain_lifetime: f32,
    pub grain_sink: f32,
    pub grain_turbulence: f32,
    pub grain_band: f32,
    pub color_grain_a: Vec3,
    pub color_grain_b: Vec3,
    pub color_grain_c: Vec3,
    pub color_grain_d: Vec3,
    pub veil_rate: f32,
    pub veil_size: f32,
    pub veil_speed: f32,
    pub veil_lifetime: f32,
    pub veil_opacity: f32,
    pub veil_rise: f32,
    pub color_veil_a: Vec3,
    pub color_veil_b: Vec3,
    pub color_veil_c: Vec3,
    pub color_veil_d: Vec3,
    pub drop_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
}

impl SpellSettings for Inkbloom {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.pigment_delay.read(t, "pigmentDelay");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.drop_lift.read(t, "dropLift");
        self.drop_rate.read(t, "dropRate");
        self.wash_height.read(t, "washHeight");
        self.wash_spread.read(t, "washSpread");
        self.wash_spread_power.read(t, "washSpreadPower");
        self.wash_edge.read(t, "washEdge");
        self.wash_clip_soft.read(t, "washClipSoft");
        self.wash_core.read(t, "washCore");
        self.wash_falloff.read(t, "washFalloff");
        self.wash_film.read(t, "washFilm");
        self.wash_granulation.read(t, "washGranulation");
        self.wash_gran_scale.read(t, "washGranScale");
        self.wash_ring.read(t, "washRing");
        self.wash_ring_width.read(t, "washRingWidth");
        self.wash_dry_time.read(t, "washDryTime");
        self.wash_wet_darken.read(t, "washWetDarken");
        self.wash_gloss.read(t, "washGloss");
        self.wash_gloss_power.read(t, "washGlossPower");
        self.wash_meniscus.read(t, "washMeniscus");
        self.wash_opacity.read(t, "washOpacity");
        self.wash_ceiling.read(t, "washCeiling");
        self.wash_soft_fade.read(t, "washSoftFade");
        self.wash_tint.read(t, "washTint");
        self.wash_tint_density.read(t, "washTintDensity");
        self.wash_color_thin.read(t, "washColorThin");
        self.wash_color_body.read(t, "washColorBody");
        self.wash_color_deep.read(t, "washColorDeep");
        self.wash_color_pool.read(t, "washColorPool");
        self.wash_color_ring.read(t, "washColorRing");
        self.wash_color_wet.read(t, "washColorWet");
        self.wash_color_gloss.read(t, "washColorGloss");
        self.bloom_height.read(t, "bloomHeight");
        self.bloom_spread.read(t, "bloomSpread");
        self.bloom_spread_power.read(t, "bloomSpreadPower");
        self.bloom_edge.read(t, "bloomEdge");
        self.bloom_clip_soft.read(t, "bloomClipSoft");
        self.bloom_sources.read(t, "bloomSources");
        self.bloom_source_scatter.read(t, "bloomSourceScatter");
        self.bloom_source_delay.read(t, "bloomSourceDelay");
        self.bloom_finger.read(t, "bloomFinger");
        self.bloom_finger_max.read(t, "bloomFingerMax");
        self.bloom_coarse.read(t, "bloomCoarse");
        self.bloom_onset.read(t, "bloomOnset");
        self.bloom_growth.read(t, "bloomGrowth");
        self.bloom_growth_max.read(t, "bloomGrowthMax");
        self.bloom_core.read(t, "bloomCore");
        self.bloom_falloff.read(t, "bloomFalloff");
        self.bloom_film.read(t, "bloomFilm");
        self.bloom_granulation.read(t, "bloomGranulation");
        self.bloom_gran_scale.read(t, "bloomGranScale");
        self.bloom_ring.read(t, "bloomRing");
        self.bloom_ring_width.read(t, "bloomRingWidth");
        self.bloom_dry_time.read(t, "bloomDryTime");
        self.bloom_wet_darken.read(t, "bloomWetDarken");
        self.bloom_gloss.read(t, "bloomGloss");
        self.bloom_gloss_power.read(t, "bloomGlossPower");
        self.bloom_meniscus.read(t, "bloomMeniscus");
        self.bloom_opacity.read(t, "bloomOpacity");
        self.bloom_ceiling.read(t, "bloomCeiling");
        self.bloom_soft_fade.read(t, "bloomSoftFade");
        self.bloom_tint.read(t, "bloomTint");
        self.bloom_tint_density.read(t, "bloomTintDensity");
        self.bloom_color_thin.read(t, "bloomColorThin");
        self.bloom_color_body.read(t, "bloomColorBody");
        self.bloom_color_deep.read(t, "bloomColorDeep");
        self.bloom_color_pool.read(t, "bloomColorPool");
        self.bloom_color_ring.read(t, "bloomColorRing");
        self.bloom_color_wet.read(t, "bloomColorWet");
        self.bloom_color_gloss.read(t, "bloomColorGloss");
        self.grain_rate.read(t, "grainRate");
        self.grain_size.read(t, "grainSize");
        self.grain_speed.read(t, "grainSpeed");
        self.grain_lifetime.read(t, "grainLifetime");
        self.grain_sink.read(t, "grainSink");
        self.grain_turbulence.read(t, "grainTurbulence");
        self.grain_band.read(t, "grainBand");
        self.color_grain_a.read(t, "colorGrainA");
        self.color_grain_b.read(t, "colorGrainB");
        self.color_grain_c.read(t, "colorGrainC");
        self.color_grain_d.read(t, "colorGrainD");
        self.veil_rate.read(t, "veilRate");
        self.veil_size.read(t, "veilSize");
        self.veil_speed.read(t, "veilSpeed");
        self.veil_lifetime.read(t, "veilLifetime");
        self.veil_opacity.read(t, "veilOpacity");
        self.veil_rise.read(t, "veilRise");
        self.color_veil_a.read(t, "colorVeilA");
        self.color_veil_b.read(t, "colorVeilB");
        self.color_veil_c.read(t, "colorVeilC");
        self.color_veil_d.read(t, "colorVeilD");
        self.drop_shake.read(t, "dropShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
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
