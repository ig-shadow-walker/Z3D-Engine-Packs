//! Arcane Volley's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `arcanevolley.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Arcanevolley {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub charge: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub end_height: f32,
    pub orbit_turns: f32,
    pub orbit_start: f32,
    pub charge_curve: f32,
    pub charge_shake: f32,
    pub bolts: f32,
    pub weave_side: f32,
    pub weave_up: f32,
    pub weave_turns: f32,
    pub weave_phase: f32,
    pub weave_decay: f32,
    pub path_curve: f32,
    pub trail_span: f32,
    pub trail_burn: f32,
    pub trail_width: f32,
    pub trail_taper: f32,
    pub trail_core_sharp: f32,
    pub trail_core_width: f32,
    pub trail_halo_falloff: f32,
    pub trail_halo_opacity: f32,
    pub trail_flicker: f32,
    pub trail_flicker_speed: f32,
    pub trail_glow: f32,
    pub trail_opacity: f32,
    pub trail_soft_fade: f32,
    pub color_trail_a: Vec3,
    pub color_trail_b: Vec3,
    pub color_trail_c: Vec3,
    pub color_trail_d: Vec3,
    pub head_size: f32,
    pub head_core_sharp: f32,
    pub head_soft: f32,
    pub head_glow: f32,
    pub head_opacity: f32,
    pub head_soft_fade: f32,
    pub color_head_core: Vec3,
    pub color_head_rim: Vec3,
    pub intake_rate: f32,
    pub mote_rate: f32,
    pub mote_shell: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_swirl: f32,
    pub mote_swirl_expand: f32,
    pub mote_turbulence: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub burst_sparks: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_opacity: f32,
    pub burst_dust: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub shock_radius: f32,
    pub color_scorch: Vec3,
    pub color_ember: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_muzzle_a: Vec3,
    pub color_muzzle_b: Vec3,
    pub color_muzzle_c: Vec3,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
}

impl SpellSettings for Arcanevolley {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.charge.read(t, "charge");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.end_height.read(t, "endHeight");
        self.orbit_turns.read(t, "orbitTurns");
        self.orbit_start.read(t, "orbitStart");
        self.charge_curve.read(t, "chargeCurve");
        self.charge_shake.read(t, "chargeShake");
        self.bolts.read(t, "bolts");
        self.weave_side.read(t, "weaveSide");
        self.weave_up.read(t, "weaveUp");
        self.weave_turns.read(t, "weaveTurns");
        self.weave_phase.read(t, "weavePhase");
        self.weave_decay.read(t, "weaveDecay");
        self.path_curve.read(t, "pathCurve");
        self.trail_span.read(t, "trailSpan");
        self.trail_burn.read(t, "trailBurn");
        self.trail_width.read(t, "trailWidth");
        self.trail_taper.read(t, "trailTaper");
        self.trail_core_sharp.read(t, "trailCoreSharp");
        self.trail_core_width.read(t, "trailCoreWidth");
        self.trail_halo_falloff.read(t, "trailHaloFalloff");
        self.trail_halo_opacity.read(t, "trailHaloOpacity");
        self.trail_flicker.read(t, "trailFlicker");
        self.trail_flicker_speed.read(t, "trailFlickerSpeed");
        self.trail_glow.read(t, "trailGlow");
        self.trail_opacity.read(t, "trailOpacity");
        self.trail_soft_fade.read(t, "trailSoftFade");
        self.color_trail_a.read(t, "colorTrailA");
        self.color_trail_b.read(t, "colorTrailB");
        self.color_trail_c.read(t, "colorTrailC");
        self.color_trail_d.read(t, "colorTrailD");
        self.head_size.read(t, "headSize");
        self.head_core_sharp.read(t, "headCoreSharp");
        self.head_soft.read(t, "headSoft");
        self.head_glow.read(t, "headGlow");
        self.head_opacity.read(t, "headOpacity");
        self.head_soft_fade.read(t, "headSoftFade");
        self.color_head_core.read(t, "colorHeadCore");
        self.color_head_rim.read(t, "colorHeadRim");
        self.intake_rate.read(t, "intakeRate");
        self.mote_rate.read(t, "moteRate");
        self.mote_shell.read(t, "moteShell");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_swirl.read(t, "moteSwirl");
        self.mote_swirl_expand.read(t, "moteSwirlExpand");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.burst_sparks.read(t, "burstSparks");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_opacity.read(t, "dustOpacity");
        self.burst_dust.read(t, "burstDust");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.shock_radius.read(t, "shockRadius");
        self.color_scorch.read(t, "colorScorch");
        self.color_ember.read(t, "colorEmber");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_muzzle_a.read(t, "colorMuzzleA");
        self.color_muzzle_b.read(t, "colorMuzzleB");
        self.color_muzzle_c.read(t, "colorMuzzleC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_flash.read(t, "colorFlash");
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
