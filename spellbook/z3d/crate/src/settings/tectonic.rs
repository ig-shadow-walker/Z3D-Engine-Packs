//! Tectonic Slam's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `tectonic.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Tectonic {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub hold_time: f32,
    pub settle_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_forward: f32,
    pub arms: f32,
    pub arm_jitter: f32,
    pub wander: f32,
    pub fissure_speed: f32,
    pub speed_spread: f32,
    pub fissure_width: f32,
    pub open_lag: f32,
    pub tip_feather: f32,
    pub fissure_height: f32,
    pub fissure_grain: f32,
    pub gash_opacity: f32,
    pub forks: f32,
    pub fork_length: f32,
    pub ember_heat: f32,
    pub ember_cool: f32,
    pub ember_pulse: f32,
    pub ember_flicker: f32,
    pub tip_flash: f32,
    pub glow_width: f32,
    pub glow_opacity: f32,
    pub color_seam: Vec3,
    pub color_magma: Vec3,
    pub color_ember: Vec3,
    pub color_hot: Vec3,
    pub color_rubble: Vec3,
    pub rubble_size: f32,
    pub rubble_spread: f32,
    pub rubble_emerge: f32,
    pub ring_reach: f32,
    pub ring_fade: f32,
    pub ring_radius: f32,
    pub ring_expand: f32,
    pub ring_height: f32,
    pub ring_lift: f32,
    pub ring_displace: f32,
    pub ring_noise_scale: f32,
    pub ring_noise_speed: f32,
    pub ring_turbulence: f32,
    pub ring_fill: f32,
    pub ring_rim: f32,
    pub ring_rim_power: f32,
    pub ring_seal: f32,
    pub ring_seal_width: f32,
    pub ring_dissolve: f32,
    pub ring_opacity: f32,
    pub ring_glow: f32,
    pub ring_soft_fade: f32,
    pub ring_color_body: Vec3,
    pub ring_color_rim: Vec3,
    pub ring_color_edge: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_opacity: f32,
    pub dust_rise: f32,
    pub dust_turbulence: f32,
    pub dust_lag: f32,
    pub dust_lift: f32,
    pub dust_height: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub grit_rate: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub ember_rate: f32,
    pub ember_size: f32,
    pub ember_speed: f32,
    pub ember_lifetime: f32,
    pub ember_rise: f32,
    pub ember_turbulence: f32,
    pub ember_glow: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub mark_rate: f32,
    pub mark_radius: f32,
    pub mark_life: f32,
    pub mark_intensity: f32,
    pub star_radius: f32,
    pub star_width: f32,
    pub star_life: f32,
    pub star_intensity: f32,
    pub slam_dust: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub slam_size: f32,
    pub slam_intensity: f32,
    pub slam_grit: f32,
    pub slam_dust_count: f32,
    pub slam_shake: f32,
    pub slam_shake_time: f32,
    pub slam_flash: f32,
    pub color_flash: Vec3,
    pub slam_rumble: f32,
    pub shake_ramp: f32,
    pub shake_decay: f32,
    pub travel_rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_height: f32,
    pub light_breath: f32,
    pub light_floor: f32,
}

impl SpellSettings for Tectonic {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.hold_time.read(t, "holdTime");
        self.settle_time.read(t, "settleTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_forward.read(t, "handForward");
        self.arms.read(t, "arms");
        self.arm_jitter.read(t, "armJitter");
        self.wander.read(t, "wander");
        self.fissure_speed.read(t, "fissureSpeed");
        self.speed_spread.read(t, "speedSpread");
        self.fissure_width.read(t, "fissureWidth");
        self.open_lag.read(t, "openLag");
        self.tip_feather.read(t, "tipFeather");
        self.fissure_height.read(t, "fissureHeight");
        self.fissure_grain.read(t, "fissureGrain");
        self.gash_opacity.read(t, "gashOpacity");
        self.forks.read(t, "forks");
        self.fork_length.read(t, "forkLength");
        self.ember_heat.read(t, "emberHeat");
        self.ember_cool.read(t, "emberCool");
        self.ember_pulse.read(t, "emberPulse");
        self.ember_flicker.read(t, "emberFlicker");
        self.tip_flash.read(t, "tipFlash");
        self.glow_width.read(t, "glowWidth");
        self.glow_opacity.read(t, "glowOpacity");
        self.color_seam.read(t, "colorSeam");
        self.color_magma.read(t, "colorMagma");
        self.color_ember.read(t, "colorEmber");
        self.color_hot.read(t, "colorHot");
        self.color_rubble.read(t, "colorRubble");
        self.rubble_size.read(t, "rubbleSize");
        self.rubble_spread.read(t, "rubbleSpread");
        self.rubble_emerge.read(t, "rubbleEmerge");
        self.ring_reach.read(t, "ringReach");
        self.ring_fade.read(t, "ringFade");
        self.ring_radius.read(t, "ringRadius");
        self.ring_expand.read(t, "ringExpand");
        self.ring_height.read(t, "ringHeight");
        self.ring_lift.read(t, "ringLift");
        self.ring_displace.read(t, "ringDisplace");
        self.ring_noise_scale.read(t, "ringNoiseScale");
        self.ring_noise_speed.read(t, "ringNoiseSpeed");
        self.ring_turbulence.read(t, "ringTurbulence");
        self.ring_fill.read(t, "ringFill");
        self.ring_rim.read(t, "ringRim");
        self.ring_rim_power.read(t, "ringRimPower");
        self.ring_seal.read(t, "ringSeal");
        self.ring_seal_width.read(t, "ringSealWidth");
        self.ring_dissolve.read(t, "ringDissolve");
        self.ring_opacity.read(t, "ringOpacity");
        self.ring_glow.read(t, "ringGlow");
        self.ring_soft_fade.read(t, "ringSoftFade");
        self.ring_color_body.read(t, "ringColorBody");
        self.ring_color_rim.read(t, "ringColorRim");
        self.ring_color_edge.read(t, "ringColorEdge");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_rise.read(t, "dustRise");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.dust_lag.read(t, "dustLag");
        self.dust_lift.read(t, "dustLift");
        self.dust_height.read(t, "dustHeight");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.grit_rate.read(t, "gritRate");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.ember_rate.read(t, "emberRate");
        self.ember_size.read(t, "emberSize");
        self.ember_speed.read(t, "emberSpeed");
        self.ember_lifetime.read(t, "emberLifetime");
        self.ember_rise.read(t, "emberRise");
        self.ember_turbulence.read(t, "emberTurbulence");
        self.ember_glow.read(t, "emberGlow");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.mark_rate.read(t, "markRate");
        self.mark_radius.read(t, "markRadius");
        self.mark_life.read(t, "markLife");
        self.mark_intensity.read(t, "markIntensity");
        self.star_radius.read(t, "starRadius");
        self.star_width.read(t, "starWidth");
        self.star_life.read(t, "starLife");
        self.star_intensity.read(t, "starIntensity");
        self.slam_dust.read(t, "slamDust");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.slam_size.read(t, "slamSize");
        self.slam_intensity.read(t, "slamIntensity");
        self.slam_grit.read(t, "slamGrit");
        self.slam_dust_count.read(t, "slamDustCount");
        self.slam_shake.read(t, "slamShake");
        self.slam_shake_time.read(t, "slamShakeTime");
        self.slam_flash.read(t, "slamFlash");
        self.color_flash.read(t, "colorFlash");
        self.slam_rumble.read(t, "slamRumble");
        self.shake_ramp.read(t, "shakeRamp");
        self.shake_decay.read(t, "shakeDecay");
        self.travel_rumble.read(t, "travelRumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_height.read(t, "lightHeight");
        self.light_breath.read(t, "lightBreath");
        self.light_floor.read(t, "lightFloor");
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
