//! Storm Lance's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `thunder.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Thunder {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub end_height: f32,
    pub sag: f32,
    pub strands: f32,
    pub spread: f32,
    pub spread_near: f32,
    pub spread_curve: f32,
    pub twist: f32,
    pub twist_speed: f32,
    pub branch_dim: f32,
    pub jitter: f32,
    pub jitter_scale: f32,
    pub octaves: f32,
    pub jitter_falloff: f32,
    pub crawl: f32,
    pub pinch: f32,
    pub converge: f32,
    pub width: f32,
    pub width_tip: f32,
    pub width_curve: f32,
    pub core_width: f32,
    pub core_sharp: f32,
    pub glow_width: f32,
    pub glow_falloff: f32,
    pub glow_opacity: f32,
    pub soft_fade: f32,
    pub restrike: f32,
    pub flicker: f32,
    pub flicker_speed: f32,
    pub strand_flash: f32,
    pub tip_glow: f32,
    pub tip_length: f32,
    pub color_core: Vec3,
    pub color_inner: Vec3,
    pub color_outer: Vec3,
    pub color_halo: Vec3,
    pub glow: f32,
    pub opacity: f32,
    pub arc_rate: f32,
    pub arc_radius: f32,
    pub arc_life: f32,
    pub arc_intensity: f32,
    pub arc_branches: f32,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub color_arc: Vec3,
    pub color_scorch: Vec3,
    pub color_ember: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub spark_rate: f32,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub smoke_rate: f32,
    pub smoke_size: f32,
    pub smoke_speed: f32,
    pub smoke_lifetime: f32,
    pub smoke_opacity: f32,
    pub smoke_rise: f32,
    pub color_smoke_a: Vec3,
    pub color_smoke_b: Vec3,
    pub color_smoke_c: Vec3,
    pub color_smoke_d: Vec3,
    pub debris_rate: f32,
    pub debris_size: f32,
    pub debris_speed: f32,
    pub debris_lifetime: f32,
    pub debris_gravity: f32,
    pub color_debris_a: Vec3,
    pub color_debris_b: Vec3,
    pub color_debris_c: Vec3,
    pub color_debris_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_muzzle_a: Vec3,
    pub color_muzzle_b: Vec3,
    pub color_muzzle_c: Vec3,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_sparks: f32,
    pub burst_debris: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
}

impl SpellSettings for Thunder {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.end_height.read(t, "endHeight");
        self.sag.read(t, "sag");
        self.strands.read(t, "strands");
        self.spread.read(t, "spread");
        self.spread_near.read(t, "spreadNear");
        self.spread_curve.read(t, "spreadCurve");
        self.twist.read(t, "twist");
        self.twist_speed.read(t, "twistSpeed");
        self.branch_dim.read(t, "branchDim");
        self.jitter.read(t, "jitter");
        self.jitter_scale.read(t, "jitterScale");
        self.octaves.read(t, "octaves");
        self.jitter_falloff.read(t, "jitterFalloff");
        self.crawl.read(t, "crawl");
        self.pinch.read(t, "pinch");
        self.converge.read(t, "converge");
        self.width.read(t, "width");
        self.width_tip.read(t, "widthTip");
        self.width_curve.read(t, "widthCurve");
        self.core_width.read(t, "coreWidth");
        self.core_sharp.read(t, "coreSharp");
        self.glow_width.read(t, "glowWidth");
        self.glow_falloff.read(t, "glowFalloff");
        self.glow_opacity.read(t, "glowOpacity");
        self.soft_fade.read(t, "softFade");
        self.restrike.read(t, "restrike");
        self.flicker.read(t, "flicker");
        self.flicker_speed.read(t, "flickerSpeed");
        self.strand_flash.read(t, "strandFlash");
        self.tip_glow.read(t, "tipGlow");
        self.tip_length.read(t, "tipLength");
        self.color_core.read(t, "colorCore");
        self.color_inner.read(t, "colorInner");
        self.color_outer.read(t, "colorOuter");
        self.color_halo.read(t, "colorHalo");
        self.glow.read(t, "glow");
        self.opacity.read(t, "opacity");
        self.arc_rate.read(t, "arcRate");
        self.arc_radius.read(t, "arcRadius");
        self.arc_life.read(t, "arcLife");
        self.arc_intensity.read(t, "arcIntensity");
        self.arc_branches.read(t, "arcBranches");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.color_arc.read(t, "colorArc");
        self.color_scorch.read(t, "colorScorch");
        self.color_ember.read(t, "colorEmber");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.spark_rate.read(t, "sparkRate");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.smoke_rate.read(t, "smokeRate");
        self.smoke_size.read(t, "smokeSize");
        self.smoke_speed.read(t, "smokeSpeed");
        self.smoke_lifetime.read(t, "smokeLifetime");
        self.smoke_opacity.read(t, "smokeOpacity");
        self.smoke_rise.read(t, "smokeRise");
        self.color_smoke_a.read(t, "colorSmokeA");
        self.color_smoke_b.read(t, "colorSmokeB");
        self.color_smoke_c.read(t, "colorSmokeC");
        self.color_smoke_d.read(t, "colorSmokeD");
        self.debris_rate.read(t, "debrisRate");
        self.debris_size.read(t, "debrisSize");
        self.debris_speed.read(t, "debrisSpeed");
        self.debris_lifetime.read(t, "debrisLifetime");
        self.debris_gravity.read(t, "debrisGravity");
        self.color_debris_a.read(t, "colorDebrisA");
        self.color_debris_b.read(t, "colorDebrisB");
        self.color_debris_c.read(t, "colorDebrisC");
        self.color_debris_d.read(t, "colorDebrisD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_flicker.read(t, "lightFlicker");
        self.light_flicker_speed.read(t, "lightFlickerSpeed");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_muzzle_a.read(t, "colorMuzzleA");
        self.color_muzzle_b.read(t, "colorMuzzleB");
        self.color_muzzle_c.read(t, "colorMuzzleC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_sparks.read(t, "burstSparks");
        self.burst_debris.read(t, "burstDebris");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_flash.read(t, "colorFlash");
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
