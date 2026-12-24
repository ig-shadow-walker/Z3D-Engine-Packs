//! Hemorrhage's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `hemolance.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Hemolance {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub needles: f32,
    pub ripple_phase: f32,
    pub volley_lead: f32,
    pub needle_time: f32,
    pub fan_width: f32,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub spread_side: f32,
    pub spread_forward: f32,
    pub land_height: f32,
    pub path_curve: f32,
    pub needle_radius: f32,
    pub needle_length: f32,
    pub needle_align: f32,
    pub needle_spin: f32,
    pub needle_flash: f32,
    pub needle_glow: f32,
    pub needle_opacity: f32,
    pub needle_rim: f32,
    pub needle_tip: f32,
    pub color_needle_core: Vec3,
    pub color_needle_edge: Vec3,
    pub color_needle_deep: Vec3,
    pub mist_life: f32,
    pub mist_width: f32,
    pub mist_spread: f32,
    pub mist_drift: f32,
    pub mist_wander: f32,
    pub mist_wander_scale: f32,
    pub mist_wander_speed: f32,
    pub mist_core: f32,
    pub mist_falloff: f32,
    pub mist_opacity: f32,
    pub mist_soft_fade: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub field_radius: f32,
    pub pool_radius: f32,
    pub pool_spread: f32,
    pub pool_life: f32,
    pub pool_rim: f32,
    pub pool_depth: f32,
    pub pool_thickness: f32,
    pub pool_detail: f32,
    pub field_edge: f32,
    pub field_ragged: f32,
    pub field_ragged_scale: f32,
    pub field_warp: f32,
    pub field_relief: f32,
    pub field_specular: f32,
    pub field_gloss: f32,
    pub field_emissive: f32,
    pub field_opacity: f32,
    pub field_height: f32,
    pub color_pool_base: Vec3,
    pub color_pool_edge: Vec3,
    pub color_pool_glow: Vec3,
    pub color_pool_deep: Vec3,
    pub droplet_burst: f32,
    pub droplet_size: f32,
    pub droplet_speed: f32,
    pub droplet_lifetime: f32,
    pub droplet_gravity: f32,
    pub color_droplet_a: Vec3,
    pub color_droplet_b: Vec3,
    pub color_droplet_c: Vec3,
    pub color_droplet_d: Vec3,
    pub spray_burst: f32,
    pub spray_size: f32,
    pub spray_speed: f32,
    pub spray_lifetime: f32,
    pub spray_gravity: f32,
    pub spray_stretch: f32,
    pub color_spray_a: Vec3,
    pub color_spray_b: Vec3,
    pub color_spray_c: Vec3,
    pub color_spray_d: Vec3,
    pub haze_burst: f32,
    pub haze_size: f32,
    pub haze_speed: f32,
    pub haze_lifetime: f32,
    pub haze_rise: f32,
    pub haze_opacity: f32,
    pub color_haze_a: Vec3,
    pub color_haze_b: Vec3,
    pub color_haze_c: Vec3,
    pub color_haze_d: Vec3,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_muzzle_a: Vec3,
    pub color_muzzle_b: Vec3,
    pub color_muzzle_c: Vec3,
    pub color_cast_flash: Vec3,
    pub shell_size: f32,
    pub shell_intensity: f32,
    pub shell_life: f32,
    pub color_shell_a: Vec3,
    pub color_shell_b: Vec3,
    pub color_shell_c: Vec3,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
    pub light_punch: f32,
}

impl SpellSettings for Hemolance {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.needles.read(t, "needles");
        self.ripple_phase.read(t, "ripplePhase");
        self.volley_lead.read(t, "volleyLead");
        self.needle_time.read(t, "needleTime");
        self.fan_width.read(t, "fanWidth");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.spread_side.read(t, "spreadSide");
        self.spread_forward.read(t, "spreadForward");
        self.land_height.read(t, "landHeight");
        self.path_curve.read(t, "pathCurve");
        self.needle_radius.read(t, "needleRadius");
        self.needle_length.read(t, "needleLength");
        self.needle_align.read(t, "needleAlign");
        self.needle_spin.read(t, "needleSpin");
        self.needle_flash.read(t, "needleFlash");
        self.needle_glow.read(t, "needleGlow");
        self.needle_opacity.read(t, "needleOpacity");
        self.needle_rim.read(t, "needleRim");
        self.needle_tip.read(t, "needleTip");
        self.color_needle_core.read(t, "colorNeedleCore");
        self.color_needle_edge.read(t, "colorNeedleEdge");
        self.color_needle_deep.read(t, "colorNeedleDeep");
        self.mist_life.read(t, "mistLife");
        self.mist_width.read(t, "mistWidth");
        self.mist_spread.read(t, "mistSpread");
        self.mist_drift.read(t, "mistDrift");
        self.mist_wander.read(t, "mistWander");
        self.mist_wander_scale.read(t, "mistWanderScale");
        self.mist_wander_speed.read(t, "mistWanderSpeed");
        self.mist_core.read(t, "mistCore");
        self.mist_falloff.read(t, "mistFalloff");
        self.mist_opacity.read(t, "mistOpacity");
        self.mist_soft_fade.read(t, "mistSoftFade");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.field_radius.read(t, "fieldRadius");
        self.pool_radius.read(t, "poolRadius");
        self.pool_spread.read(t, "poolSpread");
        self.pool_life.read(t, "poolLife");
        self.pool_rim.read(t, "poolRim");
        self.pool_depth.read(t, "poolDepth");
        self.pool_thickness.read(t, "poolThickness");
        self.pool_detail.read(t, "poolDetail");
        self.field_edge.read(t, "fieldEdge");
        self.field_ragged.read(t, "fieldRagged");
        self.field_ragged_scale.read(t, "fieldRaggedScale");
        self.field_warp.read(t, "fieldWarp");
        self.field_relief.read(t, "fieldRelief");
        self.field_specular.read(t, "fieldSpecular");
        self.field_gloss.read(t, "fieldGloss");
        self.field_emissive.read(t, "fieldEmissive");
        self.field_opacity.read(t, "fieldOpacity");
        self.field_height.read(t, "fieldHeight");
        self.color_pool_base.read(t, "colorPoolBase");
        self.color_pool_edge.read(t, "colorPoolEdge");
        self.color_pool_glow.read(t, "colorPoolGlow");
        self.color_pool_deep.read(t, "colorPoolDeep");
        self.droplet_burst.read(t, "dropletBurst");
        self.droplet_size.read(t, "dropletSize");
        self.droplet_speed.read(t, "dropletSpeed");
        self.droplet_lifetime.read(t, "dropletLifetime");
        self.droplet_gravity.read(t, "dropletGravity");
        self.color_droplet_a.read(t, "colorDropletA");
        self.color_droplet_b.read(t, "colorDropletB");
        self.color_droplet_c.read(t, "colorDropletC");
        self.color_droplet_d.read(t, "colorDropletD");
        self.spray_burst.read(t, "sprayBurst");
        self.spray_size.read(t, "spraySize");
        self.spray_speed.read(t, "spraySpeed");
        self.spray_lifetime.read(t, "sprayLifetime");
        self.spray_gravity.read(t, "sprayGravity");
        self.spray_stretch.read(t, "sprayStretch");
        self.color_spray_a.read(t, "colorSprayA");
        self.color_spray_b.read(t, "colorSprayB");
        self.color_spray_c.read(t, "colorSprayC");
        self.color_spray_d.read(t, "colorSprayD");
        self.haze_burst.read(t, "hazeBurst");
        self.haze_size.read(t, "hazeSize");
        self.haze_speed.read(t, "hazeSpeed");
        self.haze_lifetime.read(t, "hazeLifetime");
        self.haze_rise.read(t, "hazeRise");
        self.haze_opacity.read(t, "hazeOpacity");
        self.color_haze_a.read(t, "colorHazeA");
        self.color_haze_b.read(t, "colorHazeB");
        self.color_haze_c.read(t, "colorHazeC");
        self.color_haze_d.read(t, "colorHazeD");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_muzzle_a.read(t, "colorMuzzleA");
        self.color_muzzle_b.read(t, "colorMuzzleB");
        self.color_muzzle_c.read(t, "colorMuzzleC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.shell_size.read(t, "shellSize");
        self.shell_intensity.read(t, "shellIntensity");
        self.shell_life.read(t, "shellLife");
        self.color_shell_a.read(t, "colorShellA");
        self.color_shell_b.read(t, "colorShellB");
        self.color_shell_c.read(t, "colorShellC");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_speed.read(t, "lightPulseSpeed");
        self.light_punch.read(t, "lightPunch");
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
