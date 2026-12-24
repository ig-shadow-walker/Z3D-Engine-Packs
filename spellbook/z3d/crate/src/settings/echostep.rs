//! Echo Step's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `echostep.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Echostep {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub sample_rate: f32,
    pub memory: f32,
    pub ghosts: f32,
    pub ghost_delay: f32,
    pub delay_growth: f32,
    pub ghost_stride: f32,
    pub stride_growth: f32,
    pub ghost_lift: f32,
    pub ghost_sink: f32,
    pub ghost_scale: f32,
    pub scale_decay: f32,
    pub ghost_yaw: f32,
    pub weave: f32,
    pub weave_waves: f32,
    pub catch_up: f32,
    pub catch_curve: f32,
    pub color_ghost: Vec3,
    pub color_ghost_deep: Vec3,
    pub color_rim: Vec3,
    pub bleach: f32,
    pub ghost_opacity: f32,
    pub opacity_decay: f32,
    pub facing: f32,
    pub rim: f32,
    pub rim_power: f32,
    pub band_glow: f32,
    pub band_scale: f32,
    pub band_speed: f32,
    pub erode: f32,
    pub erode_step: f32,
    pub erode_scale: f32,
    pub erode_edge: f32,
    pub edge_glow: f32,
    pub erode_out: f32,
    pub track_width: f32,
    pub track_canvas: f32,
    pub track_depth: f32,
    pub track_spoil: f32,
    pub track_spoil_width: f32,
    pub track_sharp: f32,
    pub track_chatter: f32,
    pub track_chatter_depth: f32,
    pub track_wander: f32,
    pub track_wander_scale: f32,
    pub step_blur: f32,
    pub track_edge: f32,
    pub track_height: f32,
    pub track_relief: f32,
    pub track_normal_step: f32,
    pub track_ambient: f32,
    pub track_wrap: f32,
    pub track_specular: f32,
    pub track_gloss: f32,
    pub track_parallax: f32,
    pub track_emissive: f32,
    pub track_opacity: f32,
    pub track_depth_fade: f32,
    pub color_track: Vec3,
    pub color_track_edge: Vec3,
    pub color_track_glow: Vec3,
    pub color_track_deep: Vec3,
    pub steps: f32,
    pub step_stagger: f32,
    pub step_weight: f32,
    pub weight_decay: f32,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub mote_height: f32,
    pub mote_spread: f32,
    pub mote_opacity: f32,
    pub mote_glow: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub dust_per_step: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_turbulence: f32,
    pub dust_height: f32,
    pub dust_spread: f32,
    pub dust_opacity: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub arrival_size: f32,
    pub arrival_intensity: f32,
    pub arrival_height: f32,
    pub arrival_shake: f32,
    pub shake_duration: f32,
    pub arrival_flash: f32,
    pub color_arrival_a: Vec3,
    pub color_arrival_b: Vec3,
    pub color_arrival_c: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_height: f32,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
}

impl SpellSettings for Echostep {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.sample_rate.read(t, "sampleRate");
        self.memory.read(t, "memory");
        self.ghosts.read(t, "ghosts");
        self.ghost_delay.read(t, "ghostDelay");
        self.delay_growth.read(t, "delayGrowth");
        self.ghost_stride.read(t, "ghostStride");
        self.stride_growth.read(t, "strideGrowth");
        self.ghost_lift.read(t, "ghostLift");
        self.ghost_sink.read(t, "ghostSink");
        self.ghost_scale.read(t, "ghostScale");
        self.scale_decay.read(t, "scaleDecay");
        self.ghost_yaw.read(t, "ghostYaw");
        self.weave.read(t, "weave");
        self.weave_waves.read(t, "weaveWaves");
        self.catch_up.read(t, "catchUp");
        self.catch_curve.read(t, "catchCurve");
        self.color_ghost.read(t, "colorGhost");
        self.color_ghost_deep.read(t, "colorGhostDeep");
        self.color_rim.read(t, "colorRim");
        self.bleach.read(t, "bleach");
        self.ghost_opacity.read(t, "ghostOpacity");
        self.opacity_decay.read(t, "opacityDecay");
        self.facing.read(t, "facing");
        self.rim.read(t, "rim");
        self.rim_power.read(t, "rimPower");
        self.band_glow.read(t, "bandGlow");
        self.band_scale.read(t, "bandScale");
        self.band_speed.read(t, "bandSpeed");
        self.erode.read(t, "erode");
        self.erode_step.read(t, "erodeStep");
        self.erode_scale.read(t, "erodeScale");
        self.erode_edge.read(t, "erodeEdge");
        self.edge_glow.read(t, "edgeGlow");
        self.erode_out.read(t, "erodeOut");
        self.track_width.read(t, "trackWidth");
        self.track_canvas.read(t, "trackCanvas");
        self.track_depth.read(t, "trackDepth");
        self.track_spoil.read(t, "trackSpoil");
        self.track_spoil_width.read(t, "trackSpoilWidth");
        self.track_sharp.read(t, "trackSharp");
        self.track_chatter.read(t, "trackChatter");
        self.track_chatter_depth.read(t, "trackChatterDepth");
        self.track_wander.read(t, "trackWander");
        self.track_wander_scale.read(t, "trackWanderScale");
        self.step_blur.read(t, "stepBlur");
        self.track_edge.read(t, "trackEdge");
        self.track_height.read(t, "trackHeight");
        self.track_relief.read(t, "trackRelief");
        self.track_normal_step.read(t, "trackNormalStep");
        self.track_ambient.read(t, "trackAmbient");
        self.track_wrap.read(t, "trackWrap");
        self.track_specular.read(t, "trackSpecular");
        self.track_gloss.read(t, "trackGloss");
        self.track_parallax.read(t, "trackParallax");
        self.track_emissive.read(t, "trackEmissive");
        self.track_opacity.read(t, "trackOpacity");
        self.track_depth_fade.read(t, "trackDepthFade");
        self.color_track.read(t, "colorTrack");
        self.color_track_edge.read(t, "colorTrackEdge");
        self.color_track_glow.read(t, "colorTrackGlow");
        self.color_track_deep.read(t, "colorTrackDeep");
        self.steps.read(t, "steps");
        self.step_stagger.read(t, "stepStagger");
        self.step_weight.read(t, "stepWeight");
        self.weight_decay.read(t, "weightDecay");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_height.read(t, "moteHeight");
        self.mote_spread.read(t, "moteSpread");
        self.mote_opacity.read(t, "moteOpacity");
        self.mote_glow.read(t, "moteGlow");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.dust_per_step.read(t, "dustPerStep");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.dust_height.read(t, "dustHeight");
        self.dust_spread.read(t, "dustSpread");
        self.dust_opacity.read(t, "dustOpacity");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.arrival_size.read(t, "arrivalSize");
        self.arrival_intensity.read(t, "arrivalIntensity");
        self.arrival_height.read(t, "arrivalHeight");
        self.arrival_shake.read(t, "arrivalShake");
        self.shake_duration.read(t, "shakeDuration");
        self.arrival_flash.read(t, "arrivalFlash");
        self.color_arrival_a.read(t, "colorArrivalA");
        self.color_arrival_b.read(t, "colorArrivalB");
        self.color_arrival_c.read(t, "colorArrivalC");
        self.color_flash.read(t, "colorFlash");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_height.read(t, "lightHeight");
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
