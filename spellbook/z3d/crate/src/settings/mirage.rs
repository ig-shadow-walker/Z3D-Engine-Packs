//! Mirage's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `mirage.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Mirage {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub figure_scale: f32,
    pub figure_lead: f32,
    pub figure_side: f32,
    pub pose_delay: f32,
    pub rate: f32,
    pub window: f32,
    pub halt_time: f32,
    pub halt_coast: f32,
    pub stop_power: f32,
    pub stillness: f32,
    pub body_strength: f32,
    pub refract_power: f32,
    pub refract_ripple: f32,
    pub refract_ripple_scale: f32,
    pub refract_ripple_speed: f32,
    pub refract_opacity: f32,
    pub refract_depth_reject: f32,
    pub refract_depth_fade: f32,
    pub refract_perspective: f32,
    pub refract_perspective_ref: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Mirage {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.figure_scale.read(t, "figureScale");
        self.figure_lead.read(t, "figureLead");
        self.figure_side.read(t, "figureSide");
        self.pose_delay.read(t, "poseDelay");
        self.rate.read(t, "rate");
        self.window.read(t, "window");
        self.halt_time.read(t, "haltTime");
        self.halt_coast.read(t, "haltCoast");
        self.stop_power.read(t, "stopPower");
        self.stillness.read(t, "stillness");
        self.body_strength.read(t, "bodyStrength");
        self.refract_power.read(t, "refractPower");
        self.refract_ripple.read(t, "refractRipple");
        self.refract_ripple_scale.read(t, "refractRippleScale");
        self.refract_ripple_speed.read(t, "refractRippleSpeed");
        self.refract_opacity.read(t, "refractOpacity");
        self.refract_depth_reject.read(t, "refractDepthReject");
        self.refract_depth_fade.read(t, "refractDepthFade");
        self.refract_perspective.read(t, "refractPerspective");
        self.refract_perspective_ref.read(t, "refractPerspectiveRef");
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
