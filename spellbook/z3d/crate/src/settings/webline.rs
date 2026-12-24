//! Web Line's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `webline.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Webline {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub spin_time: f32,
    pub hold_time: f32,
    pub fade_time: f32,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub hub_height: f32,
    pub hub_short: f32,
    pub lean: f32,
    pub rings: f32,
    pub spokes: f32,
    pub radius: f32,
    pub squash: f32,
    pub ring_curve: f32,
    pub ring_jitter: f32,
    pub spoke_jitter: f32,
    pub twist: f32,
    pub droop: f32,
    pub depth: f32,
    pub slack: f32,
    pub sway: f32,
    pub sway_rate: f32,
    pub strand_width: f32,
    pub width_jitter: f32,
    pub chord_width: f32,
    pub strand_opacity: f32,
    pub strand_glow: f32,
    pub silk_power: f32,
    pub silk_gain: f32,
    pub core_bias: f32,
    pub color_strand: Vec3,
    pub color_silk: Vec3,
    pub dish: f32,
    pub graze_power: f32,
    pub film_opacity: f32,
    pub film_bands: f32,
    pub film_shift: f32,
    pub film_sheen: f32,
    pub film_sheen_power: f32,
    pub film_fill: f32,
    pub tear_bias: f32,
    pub film_glow: f32,
    pub color_film_a: Vec3,
    pub color_film_b: Vec3,
    pub color_film_c: Vec3,
    pub color_film_d: Vec3,
    pub grow_feather: f32,
    pub order_scatter: f32,
    pub snap_sway: f32,
    pub snap_rate: f32,
    pub snap_decay: f32,
    pub snap_flash: f32,
    pub tear_slack: f32,
    pub tear_droop: f32,
    pub tear_film: f32,
    pub guys: f32,
    pub guy_threads: f32,
    pub guy_spread: f32,
    pub guy_reach: f32,
    pub guy_splay: f32,
    pub guy_floor: f32,
    pub guy_slack: f32,
    pub guy_curve: f32,
    pub guy_swing: f32,
    pub guy_swing_speed: f32,
    pub guy_taut: f32,
    pub guy_lead: f32,
    pub guy_dim: f32,
    pub guy_width: f32,
    pub guy_glow_width: f32,
    pub guy_glow_opacity: f32,
    pub guy_jitter: f32,
    pub guy_jitter_scale: f32,
    pub guy_octaves: f32,
    pub guy_jitter_falloff: f32,
    pub guy_crawl: f32,
    pub guy_pinch: f32,
    pub guy_restrike: f32,
    pub guy_flicker: f32,
    pub guy_flicker_speed: f32,
    pub guy_strand_flash: f32,
    pub guy_core_sharp: f32,
    pub guy_glow_falloff: f32,
    pub guy_soft_fade: f32,
    pub guy_opacity: f32,
    pub guy_glow: f32,
    pub color_guy_core: Vec3,
    pub color_guy_inner: Vec3,
    pub color_guy_outer: Vec3,
    pub color_guy_halo: Vec3,
    pub drag_rate: f32,
    pub silk_rate: f32,
    pub silk_size: f32,
    pub silk_speed: f32,
    pub silk_lifetime: f32,
    pub silk_rise: f32,
    pub silk_turbulence: f32,
    pub color_silk_a: Vec3,
    pub color_silk_b: Vec3,
    pub color_silk_c: Vec3,
    pub color_silk_d: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_opacity: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub chaff_tear: f32,
    pub chaff_rate: f32,
    pub chaff_size: f32,
    pub chaff_speed: f32,
    pub chaff_lifetime: f32,
    pub chaff_gravity: f32,
    pub color_chaff_a: Vec3,
    pub color_chaff_b: Vec3,
    pub color_chaff_c: Vec3,
    pub color_chaff_d: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub dust_ring_radius: f32,
    pub dust_ring_life: f32,
    pub dust_ring_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_dust_ring_a: Vec3,
    pub color_dust_ring_b: Vec3,
    pub catch_flash: f32,
    pub color_catch_flash: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
}

impl SpellSettings for Webline {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.spin_time.read(t, "spinTime");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.hub_height.read(t, "hubHeight");
        self.hub_short.read(t, "hubShort");
        self.lean.read(t, "lean");
        self.rings.read(t, "rings");
        self.spokes.read(t, "spokes");
        self.radius.read(t, "radius");
        self.squash.read(t, "squash");
        self.ring_curve.read(t, "ringCurve");
        self.ring_jitter.read(t, "ringJitter");
        self.spoke_jitter.read(t, "spokeJitter");
        self.twist.read(t, "twist");
        self.droop.read(t, "droop");
        self.depth.read(t, "depth");
        self.slack.read(t, "slack");
        self.sway.read(t, "sway");
        self.sway_rate.read(t, "swayRate");
        self.strand_width.read(t, "strandWidth");
        self.width_jitter.read(t, "widthJitter");
        self.chord_width.read(t, "chordWidth");
        self.strand_opacity.read(t, "strandOpacity");
        self.strand_glow.read(t, "strandGlow");
        self.silk_power.read(t, "silkPower");
        self.silk_gain.read(t, "silkGain");
        self.core_bias.read(t, "coreBias");
        self.color_strand.read(t, "colorStrand");
        self.color_silk.read(t, "colorSilk");
        self.dish.read(t, "dish");
        self.graze_power.read(t, "grazePower");
        self.film_opacity.read(t, "filmOpacity");
        self.film_bands.read(t, "filmBands");
        self.film_shift.read(t, "filmShift");
        self.film_sheen.read(t, "filmSheen");
        self.film_sheen_power.read(t, "filmSheenPower");
        self.film_fill.read(t, "filmFill");
        self.tear_bias.read(t, "tearBias");
        self.film_glow.read(t, "filmGlow");
        self.color_film_a.read(t, "colorFilmA");
        self.color_film_b.read(t, "colorFilmB");
        self.color_film_c.read(t, "colorFilmC");
        self.color_film_d.read(t, "colorFilmD");
        self.grow_feather.read(t, "growFeather");
        self.order_scatter.read(t, "orderScatter");
        self.snap_sway.read(t, "snapSway");
        self.snap_rate.read(t, "snapRate");
        self.snap_decay.read(t, "snapDecay");
        self.snap_flash.read(t, "snapFlash");
        self.tear_slack.read(t, "tearSlack");
        self.tear_droop.read(t, "tearDroop");
        self.tear_film.read(t, "tearFilm");
        self.guys.read(t, "guys");
        self.guy_threads.read(t, "guyThreads");
        self.guy_spread.read(t, "guySpread");
        self.guy_reach.read(t, "guyReach");
        self.guy_splay.read(t, "guySplay");
        self.guy_floor.read(t, "guyFloor");
        self.guy_slack.read(t, "guySlack");
        self.guy_curve.read(t, "guyCurve");
        self.guy_swing.read(t, "guySwing");
        self.guy_swing_speed.read(t, "guySwingSpeed");
        self.guy_taut.read(t, "guyTaut");
        self.guy_lead.read(t, "guyLead");
        self.guy_dim.read(t, "guyDim");
        self.guy_width.read(t, "guyWidth");
        self.guy_glow_width.read(t, "guyGlowWidth");
        self.guy_glow_opacity.read(t, "guyGlowOpacity");
        self.guy_jitter.read(t, "guyJitter");
        self.guy_jitter_scale.read(t, "guyJitterScale");
        self.guy_octaves.read(t, "guyOctaves");
        self.guy_jitter_falloff.read(t, "guyJitterFalloff");
        self.guy_crawl.read(t, "guyCrawl");
        self.guy_pinch.read(t, "guyPinch");
        self.guy_restrike.read(t, "guyRestrike");
        self.guy_flicker.read(t, "guyFlicker");
        self.guy_flicker_speed.read(t, "guyFlickerSpeed");
        self.guy_strand_flash.read(t, "guyStrandFlash");
        self.guy_core_sharp.read(t, "guyCoreSharp");
        self.guy_glow_falloff.read(t, "guyGlowFalloff");
        self.guy_soft_fade.read(t, "guySoftFade");
        self.guy_opacity.read(t, "guyOpacity");
        self.guy_glow.read(t, "guyGlow");
        self.color_guy_core.read(t, "colorGuyCore");
        self.color_guy_inner.read(t, "colorGuyInner");
        self.color_guy_outer.read(t, "colorGuyOuter");
        self.color_guy_halo.read(t, "colorGuyHalo");
        self.drag_rate.read(t, "dragRate");
        self.silk_rate.read(t, "silkRate");
        self.silk_size.read(t, "silkSize");
        self.silk_speed.read(t, "silkSpeed");
        self.silk_lifetime.read(t, "silkLifetime");
        self.silk_rise.read(t, "silkRise");
        self.silk_turbulence.read(t, "silkTurbulence");
        self.color_silk_a.read(t, "colorSilkA");
        self.color_silk_b.read(t, "colorSilkB");
        self.color_silk_c.read(t, "colorSilkC");
        self.color_silk_d.read(t, "colorSilkD");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_opacity.read(t, "dustOpacity");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.chaff_tear.read(t, "chaffTear");
        self.chaff_rate.read(t, "chaffRate");
        self.chaff_size.read(t, "chaffSize");
        self.chaff_speed.read(t, "chaffSpeed");
        self.chaff_lifetime.read(t, "chaffLifetime");
        self.chaff_gravity.read(t, "chaffGravity");
        self.color_chaff_a.read(t, "colorChaffA");
        self.color_chaff_b.read(t, "colorChaffB");
        self.color_chaff_c.read(t, "colorChaffC");
        self.color_chaff_d.read(t, "colorChaffD");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.dust_ring_radius.read(t, "dustRingRadius");
        self.dust_ring_life.read(t, "dustRingLife");
        self.dust_ring_intensity.read(t, "dustRingIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_dust_ring_a.read(t, "colorDustRingA");
        self.color_dust_ring_b.read(t, "colorDustRingB");
        self.catch_flash.read(t, "catchFlash");
        self.color_catch_flash.read(t, "colorCatchFlash");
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
