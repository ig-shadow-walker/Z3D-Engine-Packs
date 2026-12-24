//! Silence's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `silence.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Silence {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub open_time: f32,
    pub hold_time: f32,
    pub close_time: f32,
    pub settle_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hole_lift: f32,
    pub hole_squash: f32,
    pub hole_weight: f32,
    pub open_bounce: f32,
    pub gather_radius: f32,
    pub rim_swell: f32,
    pub rim_pad: f32,
    pub rim_width: f32,
    pub rim_waver: f32,
    pub rim_waver_speed: f32,
    pub rim_opacity: f32,
    pub rim_inner_bias: f32,
    pub rim_travel: f32,
    pub lip_gain: f32,
    pub lip_ceiling: f32,
    pub color_rim: Vec3,
    pub color_lip: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_spawn: f32,
    pub dust_turbulence: f32,
    pub dust_opacity: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub cast_dim: f32,
    pub color_dim: Vec3,
    pub open_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
}

impl SpellSettings for Silence {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.open_time.read(t, "openTime");
        self.hold_time.read(t, "holdTime");
        self.close_time.read(t, "closeTime");
        self.settle_time.read(t, "settleTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hole_lift.read(t, "holeLift");
        self.hole_squash.read(t, "holeSquash");
        self.hole_weight.read(t, "holeWeight");
        self.open_bounce.read(t, "openBounce");
        self.gather_radius.read(t, "gatherRadius");
        self.rim_swell.read(t, "rimSwell");
        self.rim_pad.read(t, "rimPad");
        self.rim_width.read(t, "rimWidth");
        self.rim_waver.read(t, "rimWaver");
        self.rim_waver_speed.read(t, "rimWaverSpeed");
        self.rim_opacity.read(t, "rimOpacity");
        self.rim_inner_bias.read(t, "rimInnerBias");
        self.rim_travel.read(t, "rimTravel");
        self.lip_gain.read(t, "lipGain");
        self.lip_ceiling.read(t, "lipCeiling");
        self.color_rim.read(t, "colorRim");
        self.color_lip.read(t, "colorLip");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_spawn.read(t, "dustSpawn");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.dust_opacity.read(t, "dustOpacity");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.cast_dim.read(t, "castDim");
        self.color_dim.read(t, "colorDim");
        self.open_shake.read(t, "openShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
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
