//! Void Rift's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `voidrift.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Voidrift {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hold_time: f32,
    pub close_time: f32,
    pub after_time: f32,
    pub centre_bias: f32,
    pub rift_height: f32,
    pub rift_span: f32,
    pub rift_width: f32,
    pub tilt: f32,
    pub margin: f32,
    pub tear_seed: f32,
    pub tear_speed: f32,
    pub open_time: f32,
    pub close_draw: f32,
    pub after_open: f32,
    pub after_glow: f32,
    pub seam: f32,
    pub tear_jag: f32,
    pub tear_scale: f32,
    pub tear_crawl: f32,
    pub edge_soft: f32,
    pub rim: f32,
    pub rim_glow: f32,
    pub core: f32,
    pub core_glow: f32,
    pub throat: f32,
    pub throat_glow: f32,
    pub crack_count: f32,
    pub crack_width: f32,
    pub crack_length: f32,
    pub crack_glow: f32,
    pub parallax: f32,
    pub swirl: f32,
    pub interior_fade: f32,
    pub opacity: f32,
    pub star_size: f32,
    pub star_twinkle: f32,
    pub star_gain: f32,
    pub star_scale_a: f32,
    pub star_scale_b: f32,
    pub star_scale_c: f32,
    pub star_depth_a: f32,
    pub star_depth_b: f32,
    pub star_depth_c: f32,
    pub star_drift_a: f32,
    pub star_drift_b: f32,
    pub star_drift_c: f32,
    pub nebula_scale: f32,
    pub nebula_speed: f32,
    pub nebula_gain: f32,
    pub nebula_depth: f32,
    pub color_void: Vec3,
    pub color_rim: Vec3,
    pub color_core: Vec3,
    pub color_crack: Vec3,
    pub color_throat: Vec3,
    pub color_star_a: Vec3,
    pub color_star_b: Vec3,
    pub color_star_c: Vec3,
    pub color_nebula_a: Vec3,
    pub color_nebula_b: Vec3,
    pub lens_radius: f32,
    pub lens_quad: f32,
    pub lens_strength: f32,
    pub lens_window: f32,
    pub lens_core: f32,
    pub lens_swirl: f32,
    pub lens_max: f32,
    pub lens_lift: f32,
    pub lens_depth_reject: f32,
    pub lens_depth_fade: f32,
    pub lens_perspective: f32,
    pub lens_perspective_ref: f32,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_spread: f32,
    pub mote_drift: f32,
    pub mote_sink: f32,
    pub mote_spin: f32,
    pub mote_pull: f32,
    pub mote_lifetime: f32,
    pub mote_turbulence: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub ember_rate: f32,
    pub ember_size: f32,
    pub ember_speed: f32,
    pub ember_lifetime: f32,
    pub ember_gravity: f32,
    pub ember_stretch: f32,
    pub color_ember_a: Vec3,
    pub color_ember_b: Vec3,
    pub color_ember_c: Vec3,
    pub color_ember_d: Vec3,
    pub scorch_rate: f32,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub color_scorch: Vec3,
    pub color_scorch_edge: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_embers: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Voidrift {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hold_time.read(t, "holdTime");
        self.close_time.read(t, "closeTime");
        self.after_time.read(t, "afterTime");
        self.centre_bias.read(t, "centreBias");
        self.rift_height.read(t, "riftHeight");
        self.rift_span.read(t, "riftSpan");
        self.rift_width.read(t, "riftWidth");
        self.tilt.read(t, "tilt");
        self.margin.read(t, "margin");
        self.tear_seed.read(t, "tearSeed");
        self.tear_speed.read(t, "tearSpeed");
        self.open_time.read(t, "openTime");
        self.close_draw.read(t, "closeDraw");
        self.after_open.read(t, "afterOpen");
        self.after_glow.read(t, "afterGlow");
        self.seam.read(t, "seam");
        self.tear_jag.read(t, "tearJag");
        self.tear_scale.read(t, "tearScale");
        self.tear_crawl.read(t, "tearCrawl");
        self.edge_soft.read(t, "edgeSoft");
        self.rim.read(t, "rim");
        self.rim_glow.read(t, "rimGlow");
        self.core.read(t, "core");
        self.core_glow.read(t, "coreGlow");
        self.throat.read(t, "throat");
        self.throat_glow.read(t, "throatGlow");
        self.crack_count.read(t, "crackCount");
        self.crack_width.read(t, "crackWidth");
        self.crack_length.read(t, "crackLength");
        self.crack_glow.read(t, "crackGlow");
        self.parallax.read(t, "parallax");
        self.swirl.read(t, "swirl");
        self.interior_fade.read(t, "interiorFade");
        self.opacity.read(t, "opacity");
        self.star_size.read(t, "starSize");
        self.star_twinkle.read(t, "starTwinkle");
        self.star_gain.read(t, "starGain");
        self.star_scale_a.read(t, "starScaleA");
        self.star_scale_b.read(t, "starScaleB");
        self.star_scale_c.read(t, "starScaleC");
        self.star_depth_a.read(t, "starDepthA");
        self.star_depth_b.read(t, "starDepthB");
        self.star_depth_c.read(t, "starDepthC");
        self.star_drift_a.read(t, "starDriftA");
        self.star_drift_b.read(t, "starDriftB");
        self.star_drift_c.read(t, "starDriftC");
        self.nebula_scale.read(t, "nebulaScale");
        self.nebula_speed.read(t, "nebulaSpeed");
        self.nebula_gain.read(t, "nebulaGain");
        self.nebula_depth.read(t, "nebulaDepth");
        self.color_void.read(t, "colorVoid");
        self.color_rim.read(t, "colorRim");
        self.color_core.read(t, "colorCore");
        self.color_crack.read(t, "colorCrack");
        self.color_throat.read(t, "colorThroat");
        self.color_star_a.read(t, "colorStarA");
        self.color_star_b.read(t, "colorStarB");
        self.color_star_c.read(t, "colorStarC");
        self.color_nebula_a.read(t, "colorNebulaA");
        self.color_nebula_b.read(t, "colorNebulaB");
        self.lens_radius.read(t, "lensRadius");
        self.lens_quad.read(t, "lensQuad");
        self.lens_strength.read(t, "lensStrength");
        self.lens_window.read(t, "lensWindow");
        self.lens_core.read(t, "lensCore");
        self.lens_swirl.read(t, "lensSwirl");
        self.lens_max.read(t, "lensMax");
        self.lens_lift.read(t, "lensLift");
        self.lens_depth_reject.read(t, "lensDepthReject");
        self.lens_depth_fade.read(t, "lensDepthFade");
        self.lens_perspective.read(t, "lensPerspective");
        self.lens_perspective_ref.read(t, "lensPerspectiveRef");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_spread.read(t, "moteSpread");
        self.mote_drift.read(t, "moteDrift");
        self.mote_sink.read(t, "moteSink");
        self.mote_spin.read(t, "moteSpin");
        self.mote_pull.read(t, "motePull");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.ember_rate.read(t, "emberRate");
        self.ember_size.read(t, "emberSize");
        self.ember_speed.read(t, "emberSpeed");
        self.ember_lifetime.read(t, "emberLifetime");
        self.ember_gravity.read(t, "emberGravity");
        self.ember_stretch.read(t, "emberStretch");
        self.color_ember_a.read(t, "colorEmberA");
        self.color_ember_b.read(t, "colorEmberB");
        self.color_ember_c.read(t, "colorEmberC");
        self.color_ember_d.read(t, "colorEmberD");
        self.scorch_rate.read(t, "scorchRate");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.color_scorch.read(t, "colorScorch");
        self.color_scorch_edge.read(t, "colorScorchEdge");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_embers.read(t, "burstEmbers");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.rumble.read(t, "rumble");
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
