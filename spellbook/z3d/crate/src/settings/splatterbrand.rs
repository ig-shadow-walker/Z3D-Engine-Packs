//! Splatterbrand's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `splatterbrand.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Splatterbrand {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hold_time: f32,
    pub fade_time: f32,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub apex: f32,
    pub apex_curve: f32,
    pub path_curve: f32,
    pub mass_radius: f32,
    pub drop_scale: f32,
    pub drop_stretch: f32,
    pub drop_spin: f32,
    pub drop_flash: f32,
    pub drop_linger: f32,
    pub drop_sink: f32,
    pub blob_facets: f32,
    pub blob_lumps: f32,
    pub blob_lump_scale: f32,
    pub blob_rough: f32,
    pub blob_roughness: f32,
    pub blob_metalness: f32,
    pub color_blob: Vec3,
    pub mark_radius: f32,
    pub mark_height: f32,
    pub spread: f32,
    pub spread_power: f32,
    pub edge: f32,
    pub clip_soft: f32,
    pub sources: f32,
    pub source_scatter: f32,
    pub source_delay: f32,
    pub finger: f32,
    pub finger_max: f32,
    pub coarse: f32,
    pub onset: f32,
    pub growth: f32,
    pub growth_max: f32,
    pub core: f32,
    pub falloff: f32,
    pub film: f32,
    pub granulation: f32,
    pub gran_scale: f32,
    pub ring: f32,
    pub ring_width: f32,
    pub dry_time: f32,
    pub wet_darken: f32,
    pub gloss: f32,
    pub gloss_power: f32,
    pub meniscus: f32,
    pub mass_along: f32,
    pub mass_across: f32,
    pub mass_lead: f32,
    pub mass_rear: f32,
    pub crown: f32,
    pub crown_spacing: f32,
    pub crown_sharp: f32,
    pub crown_gate: f32,
    pub satellites: f32,
    pub sat_min: f32,
    pub sat_max: f32,
    pub sat_alpha: f32,
    pub throw_near: f32,
    pub throw_far: f32,
    pub throw_curve: f32,
    pub throw_spread: f32,
    pub sat_tail: f32,
    pub sat_delay: f32,
    pub sat_jitter: f32,
    pub sat_pop: f32,
    pub mark_opacity: f32,
    pub mark_ceiling: f32,
    pub mark_soft_fade: f32,
    pub mark_tint: f32,
    pub mark_tint_density: f32,
    pub color_mark_thin: Vec3,
    pub color_mark_body: Vec3,
    pub color_mark_deep: Vec3,
    pub color_mark_pool: Vec3,
    pub color_mark_ring: Vec3,
    pub color_mark_wet: Vec3,
    pub color_mark_gloss: Vec3,
    pub trail_span: f32,
    pub trail_burn: f32,
    pub trail_width: f32,
    pub trail_taper: f32,
    pub trail_lift: f32,
    pub trail_opacity: f32,
    pub trail_glow: f32,
    pub trail_core: f32,
    pub trail_head_bias: f32,
    pub trail_noise: f32,
    pub trail_noise_scale: f32,
    pub trail_noise_speed: f32,
    pub trail_soft_fade: f32,
    pub color_trail_a: Vec3,
    pub color_trail_b: Vec3,
    pub color_trail_c: Vec3,
    pub color_trail_d: Vec3,
    pub spatter_count: f32,
    pub spatter_mass_count: f32,
    pub spatter_size: f32,
    pub spatter_speed: f32,
    pub spatter_lifetime: f32,
    pub spatter_gravity: f32,
    pub color_spatter_a: Vec3,
    pub color_spatter_b: Vec3,
    pub color_spatter_c: Vec3,
    pub color_spatter_d: Vec3,
    pub mist_count: f32,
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
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
}

impl SpellSettings for Splatterbrand {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.apex.read(t, "apex");
        self.apex_curve.read(t, "apexCurve");
        self.path_curve.read(t, "pathCurve");
        self.mass_radius.read(t, "massRadius");
        self.drop_scale.read(t, "dropScale");
        self.drop_stretch.read(t, "dropStretch");
        self.drop_spin.read(t, "dropSpin");
        self.drop_flash.read(t, "dropFlash");
        self.drop_linger.read(t, "dropLinger");
        self.drop_sink.read(t, "dropSink");
        self.blob_facets.read(t, "blobFacets");
        self.blob_lumps.read(t, "blobLumps");
        self.blob_lump_scale.read(t, "blobLumpScale");
        self.blob_rough.read(t, "blobRough");
        self.blob_roughness.read(t, "blobRoughness");
        self.blob_metalness.read(t, "blobMetalness");
        self.color_blob.read(t, "colorBlob");
        self.mark_radius.read(t, "markRadius");
        self.mark_height.read(t, "markHeight");
        self.spread.read(t, "spread");
        self.spread_power.read(t, "spreadPower");
        self.edge.read(t, "edge");
        self.clip_soft.read(t, "clipSoft");
        self.sources.read(t, "sources");
        self.source_scatter.read(t, "sourceScatter");
        self.source_delay.read(t, "sourceDelay");
        self.finger.read(t, "finger");
        self.finger_max.read(t, "fingerMax");
        self.coarse.read(t, "coarse");
        self.onset.read(t, "onset");
        self.growth.read(t, "growth");
        self.growth_max.read(t, "growthMax");
        self.core.read(t, "core");
        self.falloff.read(t, "falloff");
        self.film.read(t, "film");
        self.granulation.read(t, "granulation");
        self.gran_scale.read(t, "granScale");
        self.ring.read(t, "ring");
        self.ring_width.read(t, "ringWidth");
        self.dry_time.read(t, "dryTime");
        self.wet_darken.read(t, "wetDarken");
        self.gloss.read(t, "gloss");
        self.gloss_power.read(t, "glossPower");
        self.meniscus.read(t, "meniscus");
        self.mass_along.read(t, "massAlong");
        self.mass_across.read(t, "massAcross");
        self.mass_lead.read(t, "massLead");
        self.mass_rear.read(t, "massRear");
        self.crown.read(t, "crown");
        self.crown_spacing.read(t, "crownSpacing");
        self.crown_sharp.read(t, "crownSharp");
        self.crown_gate.read(t, "crownGate");
        self.satellites.read(t, "satellites");
        self.sat_min.read(t, "satMin");
        self.sat_max.read(t, "satMax");
        self.sat_alpha.read(t, "satAlpha");
        self.throw_near.read(t, "throwNear");
        self.throw_far.read(t, "throwFar");
        self.throw_curve.read(t, "throwCurve");
        self.throw_spread.read(t, "throwSpread");
        self.sat_tail.read(t, "satTail");
        self.sat_delay.read(t, "satDelay");
        self.sat_jitter.read(t, "satJitter");
        self.sat_pop.read(t, "satPop");
        self.mark_opacity.read(t, "markOpacity");
        self.mark_ceiling.read(t, "markCeiling");
        self.mark_soft_fade.read(t, "markSoftFade");
        self.mark_tint.read(t, "markTint");
        self.mark_tint_density.read(t, "markTintDensity");
        self.color_mark_thin.read(t, "colorMarkThin");
        self.color_mark_body.read(t, "colorMarkBody");
        self.color_mark_deep.read(t, "colorMarkDeep");
        self.color_mark_pool.read(t, "colorMarkPool");
        self.color_mark_ring.read(t, "colorMarkRing");
        self.color_mark_wet.read(t, "colorMarkWet");
        self.color_mark_gloss.read(t, "colorMarkGloss");
        self.trail_span.read(t, "trailSpan");
        self.trail_burn.read(t, "trailBurn");
        self.trail_width.read(t, "trailWidth");
        self.trail_taper.read(t, "trailTaper");
        self.trail_lift.read(t, "trailLift");
        self.trail_opacity.read(t, "trailOpacity");
        self.trail_glow.read(t, "trailGlow");
        self.trail_core.read(t, "trailCore");
        self.trail_head_bias.read(t, "trailHeadBias");
        self.trail_noise.read(t, "trailNoise");
        self.trail_noise_scale.read(t, "trailNoiseScale");
        self.trail_noise_speed.read(t, "trailNoiseSpeed");
        self.trail_soft_fade.read(t, "trailSoftFade");
        self.color_trail_a.read(t, "colorTrailA");
        self.color_trail_b.read(t, "colorTrailB");
        self.color_trail_c.read(t, "colorTrailC");
        self.color_trail_d.read(t, "colorTrailD");
        self.spatter_count.read(t, "spatterCount");
        self.spatter_mass_count.read(t, "spatterMassCount");
        self.spatter_size.read(t, "spatterSize");
        self.spatter_speed.read(t, "spatterSpeed");
        self.spatter_lifetime.read(t, "spatterLifetime");
        self.spatter_gravity.read(t, "spatterGravity");
        self.color_spatter_a.read(t, "colorSpatterA");
        self.color_spatter_b.read(t, "colorSpatterB");
        self.color_spatter_c.read(t, "colorSpatterC");
        self.color_spatter_d.read(t, "colorSpatterD");
        self.mist_count.read(t, "mistCount");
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
        self.impact_shake.read(t, "impactShake");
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
