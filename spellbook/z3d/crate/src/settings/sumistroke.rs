//! Sumi Stroke's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `sumistroke.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Sumistroke {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub lift_time: f32,
    pub hold_time: f32,
    pub soak_time: f32,
    pub fade_time: f32,
    pub paper_lift: f32,
    pub start_inset: f32,
    pub end_overshoot: f32,
    pub bow: f32,
    pub bow_skew: f32,
    pub entry_dwell: f32,
    pub exit_rush: f32,
    pub width: f32,
    pub depth: f32,
    pub ferrule_depth: f32,
    pub bristle_width: f32,
    pub splay: f32,
    pub wobble: f32,
    pub fibre_scale: f32,
    pub ink_load: f32,
    pub main_load: f32,
    pub press_load: f32,
    pub shoulder_load: f32,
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
    pub press_length: f32,
    pub press_angle: f32,
    pub press_start: f32,
    pub press_span: f32,
    pub press_entry: f32,
    pub press_swell: f32,
    pub press_hold: f32,
    pub press_exit: f32,
    pub main_start: f32,
    pub main_span: f32,
    pub main_entry: f32,
    pub main_swell: f32,
    pub main_hold: f32,
    pub main_exit: f32,
    pub shoulder_offset: f32,
    pub shoulder_scale: f32,
    pub shoulder_start: f32,
    pub shoulder_span: f32,
    pub shoulder_entry: f32,
    pub shoulder_swell: f32,
    pub shoulder_hold: f32,
    pub shoulder_exit: f32,
    pub head_taper: f32,
    pub wet_length: f32,
    pub bleed: f32,
    pub bleed_soak: f32,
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
    pub mist_rate: f32,
    pub mist_size: f32,
    pub mist_speed: f32,
    pub mist_lifetime: f32,
    pub mist_rise: f32,
    pub mist_turbulence: f32,
    pub mist_opacity: f32,
    pub mist_glow: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub flake_rate: f32,
    pub flake_size: f32,
    pub flake_speed: f32,
    pub flake_lifetime: f32,
    pub flake_gravity: f32,
    pub flake_spin: f32,
    pub flake_opacity: f32,
    pub color_flake_a: Vec3,
    pub color_flake_b: Vec3,
    pub color_flake_c: Vec3,
    pub color_flake_d: Vec3,
    pub spatter_tuck: f32,
    pub spatter_lift: f32,
    pub spatter_size: f32,
    pub spatter_speed: f32,
    pub spatter_lifetime: f32,
    pub spatter_gravity: f32,
    pub spatter_opacity: f32,
    pub color_spatter_a: Vec3,
    pub color_spatter_b: Vec3,
    pub color_spatter_c: Vec3,
    pub color_spatter_d: Vec3,
    pub rumble: f32,
    pub lift_shake: f32,
    pub shake_duration: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Sumistroke {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.lift_time.read(t, "liftTime");
        self.hold_time.read(t, "holdTime");
        self.soak_time.read(t, "soakTime");
        self.fade_time.read(t, "fadeTime");
        self.paper_lift.read(t, "paperLift");
        self.start_inset.read(t, "startInset");
        self.end_overshoot.read(t, "endOvershoot");
        self.bow.read(t, "bow");
        self.bow_skew.read(t, "bowSkew");
        self.entry_dwell.read(t, "entryDwell");
        self.exit_rush.read(t, "exitRush");
        self.width.read(t, "width");
        self.depth.read(t, "depth");
        self.ferrule_depth.read(t, "ferruleDepth");
        self.bristle_width.read(t, "bristleWidth");
        self.splay.read(t, "splay");
        self.wobble.read(t, "wobble");
        self.fibre_scale.read(t, "fibreScale");
        self.ink_load.read(t, "inkLoad");
        self.main_load.read(t, "mainLoad");
        self.press_load.read(t, "pressLoad");
        self.shoulder_load.read(t, "shoulderLoad");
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
        self.press_length.read(t, "pressLength");
        self.press_angle.read(t, "pressAngle");
        self.press_start.read(t, "pressStart");
        self.press_span.read(t, "pressSpan");
        self.press_entry.read(t, "pressEntry");
        self.press_swell.read(t, "pressSwell");
        self.press_hold.read(t, "pressHold");
        self.press_exit.read(t, "pressExit");
        self.main_start.read(t, "mainStart");
        self.main_span.read(t, "mainSpan");
        self.main_entry.read(t, "mainEntry");
        self.main_swell.read(t, "mainSwell");
        self.main_hold.read(t, "mainHold");
        self.main_exit.read(t, "mainExit");
        self.shoulder_offset.read(t, "shoulderOffset");
        self.shoulder_scale.read(t, "shoulderScale");
        self.shoulder_start.read(t, "shoulderStart");
        self.shoulder_span.read(t, "shoulderSpan");
        self.shoulder_entry.read(t, "shoulderEntry");
        self.shoulder_swell.read(t, "shoulderSwell");
        self.shoulder_hold.read(t, "shoulderHold");
        self.shoulder_exit.read(t, "shoulderExit");
        self.head_taper.read(t, "headTaper");
        self.wet_length.read(t, "wetLength");
        self.bleed.read(t, "bleed");
        self.bleed_soak.read(t, "bleedSoak");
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
        self.mist_rate.read(t, "mistRate");
        self.mist_size.read(t, "mistSize");
        self.mist_speed.read(t, "mistSpeed");
        self.mist_lifetime.read(t, "mistLifetime");
        self.mist_rise.read(t, "mistRise");
        self.mist_turbulence.read(t, "mistTurbulence");
        self.mist_opacity.read(t, "mistOpacity");
        self.mist_glow.read(t, "mistGlow");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.flake_rate.read(t, "flakeRate");
        self.flake_size.read(t, "flakeSize");
        self.flake_speed.read(t, "flakeSpeed");
        self.flake_lifetime.read(t, "flakeLifetime");
        self.flake_gravity.read(t, "flakeGravity");
        self.flake_spin.read(t, "flakeSpin");
        self.flake_opacity.read(t, "flakeOpacity");
        self.color_flake_a.read(t, "colorFlakeA");
        self.color_flake_b.read(t, "colorFlakeB");
        self.color_flake_c.read(t, "colorFlakeC");
        self.color_flake_d.read(t, "colorFlakeD");
        self.spatter_tuck.read(t, "spatterTuck");
        self.spatter_lift.read(t, "spatterLift");
        self.spatter_size.read(t, "spatterSize");
        self.spatter_speed.read(t, "spatterSpeed");
        self.spatter_lifetime.read(t, "spatterLifetime");
        self.spatter_gravity.read(t, "spatterGravity");
        self.spatter_opacity.read(t, "spatterOpacity");
        self.color_spatter_a.read(t, "colorSpatterA");
        self.color_spatter_b.read(t, "colorSpatterB");
        self.color_spatter_c.read(t, "colorSpatterC");
        self.color_spatter_d.read(t, "colorSpatterD");
        self.rumble.read(t, "rumble");
        self.lift_shake.read(t, "liftShake");
        self.shake_duration.read(t, "shakeDuration");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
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
