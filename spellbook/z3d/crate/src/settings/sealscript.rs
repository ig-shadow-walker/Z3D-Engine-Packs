//! Seal Script's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `sealscript.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Sealscript {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub lead_time: f32,
    pub write_time: f32,
    pub hold_time: f32,
    pub fade_time: f32,
    pub chars: f32,
    pub em_size: f32,
    pub char_pitch: f32,
    pub base_height: f32,
    pub column_drift: f32,
    pub column_bow: f32,
    pub char_twist: f32,
    pub char_pause: f32,
    pub stroke_overlap: f32,
    pub stroke_width: f32,
    pub depth: f32,
    pub ferrule_depth: f32,
    pub bristle_width: f32,
    pub splay: f32,
    pub wobble: f32,
    pub fibre_scale: f32,
    pub press_entry: f32,
    pub press_swell: f32,
    pub press_hold: f32,
    pub press_exit: f32,
    pub ink_load: f32,
    pub stroke_ink: f32,
    pub ink_falloff: f32,
    pub flow_length: f32,
    pub flow_dwell: f32,
    pub speed_ref: f32,
    pub edge_starve: f32,
    pub load_jitter: f32,
    pub dry_band: f32,
    pub dry_thin: f32,
    pub skip_scale: f32,
    pub skip_soft: f32,
    pub skip_contrast: f32,
    pub pool_swell: f32,
    pub pool_curve: f32,
    pub pigment: f32,
    pub head_taper: f32,
    pub wet_length: f32,
    pub bleed: f32,
    pub fibre_edge: f32,
    pub dry_pigment: f32,
    pub wet_gain: f32,
    pub opacity: f32,
    pub lit: f32,
    pub back_lit: f32,
    pub ceiling: f32,
    pub soft_fade: f32,
    pub tint: f32,
    pub tint_density: f32,
    pub tint_jitter: f32,
    pub color_wash: Vec3,
    pub color_body: Vec3,
    pub color_ink: Vec3,
    pub color_pool: Vec3,
    pub wash_height: f32,
    pub wash_spread: f32,
    pub wash_power: f32,
    pub wash_edge: f32,
    pub wash_clip: f32,
    pub wash_sources: f32,
    pub wash_scatter: f32,
    pub wash_delay: f32,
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
    pub color_film_a: Vec3,
    pub color_film_b: Vec3,
    pub color_film_c: Vec3,
    pub color_film_d: Vec3,
    pub color_film_ring: Vec3,
    pub color_film_wet: Vec3,
    pub color_film_gloss: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub mote_opacity: f32,
    pub mote_glow: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub drip_rate: f32,
    pub drip_burst: f32,
    pub drip_size: f32,
    pub drip_speed: f32,
    pub drip_lifetime: f32,
    pub drip_gravity: f32,
    pub drip_opacity: f32,
    pub color_drip_a: Vec3,
    pub color_drip_b: Vec3,
    pub color_drip_c: Vec3,
    pub color_drip_d: Vec3,
    pub rumble: f32,
    pub finish_shake: f32,
    pub shake_duration: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Sealscript {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.lead_time.read(t, "leadTime");
        self.write_time.read(t, "writeTime");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.chars.read(t, "chars");
        self.em_size.read(t, "emSize");
        self.char_pitch.read(t, "charPitch");
        self.base_height.read(t, "baseHeight");
        self.column_drift.read(t, "columnDrift");
        self.column_bow.read(t, "columnBow");
        self.char_twist.read(t, "charTwist");
        self.char_pause.read(t, "charPause");
        self.stroke_overlap.read(t, "strokeOverlap");
        self.stroke_width.read(t, "strokeWidth");
        self.depth.read(t, "depth");
        self.ferrule_depth.read(t, "ferruleDepth");
        self.bristle_width.read(t, "bristleWidth");
        self.splay.read(t, "splay");
        self.wobble.read(t, "wobble");
        self.fibre_scale.read(t, "fibreScale");
        self.press_entry.read(t, "pressEntry");
        self.press_swell.read(t, "pressSwell");
        self.press_hold.read(t, "pressHold");
        self.press_exit.read(t, "pressExit");
        self.ink_load.read(t, "inkLoad");
        self.stroke_ink.read(t, "strokeInk");
        self.ink_falloff.read(t, "inkFalloff");
        self.flow_length.read(t, "flowLength");
        self.flow_dwell.read(t, "flowDwell");
        self.speed_ref.read(t, "speedRef");
        self.edge_starve.read(t, "edgeStarve");
        self.load_jitter.read(t, "loadJitter");
        self.dry_band.read(t, "dryBand");
        self.dry_thin.read(t, "dryThin");
        self.skip_scale.read(t, "skipScale");
        self.skip_soft.read(t, "skipSoft");
        self.skip_contrast.read(t, "skipContrast");
        self.pool_swell.read(t, "poolSwell");
        self.pool_curve.read(t, "poolCurve");
        self.pigment.read(t, "pigment");
        self.head_taper.read(t, "headTaper");
        self.wet_length.read(t, "wetLength");
        self.bleed.read(t, "bleed");
        self.fibre_edge.read(t, "fibreEdge");
        self.dry_pigment.read(t, "dryPigment");
        self.wet_gain.read(t, "wetGain");
        self.opacity.read(t, "opacity");
        self.lit.read(t, "lit");
        self.back_lit.read(t, "backLit");
        self.ceiling.read(t, "ceiling");
        self.soft_fade.read(t, "softFade");
        self.tint.read(t, "tint");
        self.tint_density.read(t, "tintDensity");
        self.tint_jitter.read(t, "tintJitter");
        self.color_wash.read(t, "colorWash");
        self.color_body.read(t, "colorBody");
        self.color_ink.read(t, "colorInk");
        self.color_pool.read(t, "colorPool");
        self.wash_height.read(t, "washHeight");
        self.wash_spread.read(t, "washSpread");
        self.wash_power.read(t, "washPower");
        self.wash_edge.read(t, "washEdge");
        self.wash_clip.read(t, "washClip");
        self.wash_sources.read(t, "washSources");
        self.wash_scatter.read(t, "washScatter");
        self.wash_delay.read(t, "washDelay");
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
        self.color_film_a.read(t, "colorFilmA");
        self.color_film_b.read(t, "colorFilmB");
        self.color_film_c.read(t, "colorFilmC");
        self.color_film_d.read(t, "colorFilmD");
        self.color_film_ring.read(t, "colorFilmRing");
        self.color_film_wet.read(t, "colorFilmWet");
        self.color_film_gloss.read(t, "colorFilmGloss");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_opacity.read(t, "moteOpacity");
        self.mote_glow.read(t, "moteGlow");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.drip_rate.read(t, "dripRate");
        self.drip_burst.read(t, "dripBurst");
        self.drip_size.read(t, "dripSize");
        self.drip_speed.read(t, "dripSpeed");
        self.drip_lifetime.read(t, "dripLifetime");
        self.drip_gravity.read(t, "dripGravity");
        self.drip_opacity.read(t, "dripOpacity");
        self.color_drip_a.read(t, "colorDripA");
        self.color_drip_b.read(t, "colorDripB");
        self.color_drip_c.read(t, "colorDripC");
        self.color_drip_d.read(t, "colorDripD");
        self.rumble.read(t, "rumble");
        self.finish_shake.read(t, "finishShake");
        self.shake_duration.read(t, "shakeDuration");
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
