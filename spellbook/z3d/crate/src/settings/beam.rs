//! Nova Beam's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `beam.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Beam {
    pub range: f32,
    pub min_range: f32,
    pub charge: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub end_height: f32,
    pub radius_near: f32,
    pub radius: f32,
    pub radius_curve: f32,
    pub flare: f32,
    pub flare_width: f32,
    pub throb: f32,
    pub throb_scale: f32,
    pub throb_speed: f32,
    pub wander: f32,
    pub wander_scale: f32,
    pub wander_speed: f32,
    pub core_width: f32,
    pub core_sharp: f32,
    pub core_fill: f32,
    pub shell_width: f32,
    pub shell_rim: f32,
    pub shell_fill: f32,
    pub shell_opacity: f32,
    pub halo_width: f32,
    pub halo_rim: f32,
    pub halo_opacity: f32,
    pub edge_power: f32,
    pub ripple: f32,
    pub ripple_bands: f32,
    pub ripple_scale: f32,
    pub ripple_speed: f32,
    pub streak: f32,
    pub streak_sharp: f32,
    pub streak_scale: f32,
    pub streak_bands: f32,
    pub streak_glow: f32,
    pub flow_speed: f32,
    pub mouth_glow: f32,
    pub mouth_length: f32,
    pub tip_glow: f32,
    pub tip_length: f32,
    pub soft_fade: f32,
    pub color_core: Vec3,
    pub color_inner: Vec3,
    pub color_outer: Vec3,
    pub color_halo: Vec3,
    pub glow: f32,
    pub opacity: f32,
    pub coils: f32,
    pub coil_turns: f32,
    pub coil_speed: f32,
    pub coil_radius: f32,
    pub coil_flare: f32,
    pub coil_width: f32,
    pub coil_width_tip: f32,
    pub coil_sharp: f32,
    pub coil_pulse: f32,
    pub coil_pulse_freq: f32,
    pub coil_pulse_speed: f32,
    pub coil_glow: f32,
    pub coil_opacity: f32,
    pub color_coil: Vec3,
    pub color_coil_edge: Vec3,
    pub rings: f32,
    pub ring_speed: f32,
    pub ring_inner: f32,
    pub ring_outer: f32,
    pub ring_swell: f32,
    pub ring_fade: f32,
    pub ring_sharp: f32,
    pub ring_glow: f32,
    pub ring_opacity: f32,
    pub color_ring: Vec3,
    pub orb_size: f32,
    pub orb_throb: f32,
    pub orb_throb_speed: f32,
    pub orb_turbulence: f32,
    pub orb_scale: f32,
    pub orb_flow: f32,
    pub orb_bands: f32,
    pub orb_rim: f32,
    pub orb_glow: f32,
    pub orb_opacity: f32,
    pub scorch_rate: f32,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub color_scorch: Vec3,
    pub color_ember: Vec3,
    pub dust_rate: f32,
    pub dust_radius: f32,
    pub dust_life: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub shock_rate: f32,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub spark_rate: f32,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub spark_forward: f32,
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
    pub intake_rate: f32,
    pub intake_radius: f32,
    pub intake_speed: f32,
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
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
    pub muzzle_light_intensity: f32,
    pub muzzle_light_radius: f32,
    pub charge_shake: f32,
    pub cast_flash: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_sparks: f32,
    pub burst_debris: f32,
    pub pulse_rate: f32,
    pub pulse_size: f32,
    pub pulse_intensity: f32,
    pub splash_rate: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub burn_shake: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
}

impl SpellSettings for Beam {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.charge.read(t, "charge");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.end_height.read(t, "endHeight");
        self.radius_near.read(t, "radiusNear");
        self.radius.read(t, "radius");
        self.radius_curve.read(t, "radiusCurve");
        self.flare.read(t, "flare");
        self.flare_width.read(t, "flareWidth");
        self.throb.read(t, "throb");
        self.throb_scale.read(t, "throbScale");
        self.throb_speed.read(t, "throbSpeed");
        self.wander.read(t, "wander");
        self.wander_scale.read(t, "wanderScale");
        self.wander_speed.read(t, "wanderSpeed");
        self.core_width.read(t, "coreWidth");
        self.core_sharp.read(t, "coreSharp");
        self.core_fill.read(t, "coreFill");
        self.shell_width.read(t, "shellWidth");
        self.shell_rim.read(t, "shellRim");
        self.shell_fill.read(t, "shellFill");
        self.shell_opacity.read(t, "shellOpacity");
        self.halo_width.read(t, "haloWidth");
        self.halo_rim.read(t, "haloRim");
        self.halo_opacity.read(t, "haloOpacity");
        self.edge_power.read(t, "edgePower");
        self.ripple.read(t, "ripple");
        self.ripple_bands.read(t, "rippleBands");
        self.ripple_scale.read(t, "rippleScale");
        self.ripple_speed.read(t, "rippleSpeed");
        self.streak.read(t, "streak");
        self.streak_sharp.read(t, "streakSharp");
        self.streak_scale.read(t, "streakScale");
        self.streak_bands.read(t, "streakBands");
        self.streak_glow.read(t, "streakGlow");
        self.flow_speed.read(t, "flowSpeed");
        self.mouth_glow.read(t, "mouthGlow");
        self.mouth_length.read(t, "mouthLength");
        self.tip_glow.read(t, "tipGlow");
        self.tip_length.read(t, "tipLength");
        self.soft_fade.read(t, "softFade");
        self.color_core.read(t, "colorCore");
        self.color_inner.read(t, "colorInner");
        self.color_outer.read(t, "colorOuter");
        self.color_halo.read(t, "colorHalo");
        self.glow.read(t, "glow");
        self.opacity.read(t, "opacity");
        self.coils.read(t, "coils");
        self.coil_turns.read(t, "coilTurns");
        self.coil_speed.read(t, "coilSpeed");
        self.coil_radius.read(t, "coilRadius");
        self.coil_flare.read(t, "coilFlare");
        self.coil_width.read(t, "coilWidth");
        self.coil_width_tip.read(t, "coilWidthTip");
        self.coil_sharp.read(t, "coilSharp");
        self.coil_pulse.read(t, "coilPulse");
        self.coil_pulse_freq.read(t, "coilPulseFreq");
        self.coil_pulse_speed.read(t, "coilPulseSpeed");
        self.coil_glow.read(t, "coilGlow");
        self.coil_opacity.read(t, "coilOpacity");
        self.color_coil.read(t, "colorCoil");
        self.color_coil_edge.read(t, "colorCoilEdge");
        self.rings.read(t, "rings");
        self.ring_speed.read(t, "ringSpeed");
        self.ring_inner.read(t, "ringInner");
        self.ring_outer.read(t, "ringOuter");
        self.ring_swell.read(t, "ringSwell");
        self.ring_fade.read(t, "ringFade");
        self.ring_sharp.read(t, "ringSharp");
        self.ring_glow.read(t, "ringGlow");
        self.ring_opacity.read(t, "ringOpacity");
        self.color_ring.read(t, "colorRing");
        self.orb_size.read(t, "orbSize");
        self.orb_throb.read(t, "orbThrob");
        self.orb_throb_speed.read(t, "orbThrobSpeed");
        self.orb_turbulence.read(t, "orbTurbulence");
        self.orb_scale.read(t, "orbScale");
        self.orb_flow.read(t, "orbFlow");
        self.orb_bands.read(t, "orbBands");
        self.orb_rim.read(t, "orbRim");
        self.orb_glow.read(t, "orbGlow");
        self.orb_opacity.read(t, "orbOpacity");
        self.scorch_rate.read(t, "scorchRate");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.color_scorch.read(t, "colorScorch");
        self.color_ember.read(t, "colorEmber");
        self.dust_rate.read(t, "dustRate");
        self.dust_radius.read(t, "dustRadius");
        self.dust_life.read(t, "dustLife");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.shock_rate.read(t, "shockRate");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.spark_rate.read(t, "sparkRate");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.spark_forward.read(t, "sparkForward");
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
        self.intake_rate.read(t, "intakeRate");
        self.intake_radius.read(t, "intakeRadius");
        self.intake_speed.read(t, "intakeSpeed");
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
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_speed.read(t, "lightPulseSpeed");
        self.muzzle_light_intensity.read(t, "muzzleLightIntensity");
        self.muzzle_light_radius.read(t, "muzzleLightRadius");
        self.charge_shake.read(t, "chargeShake");
        self.cast_flash.read(t, "castFlash");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_sparks.read(t, "burstSparks");
        self.burst_debris.read(t, "burstDebris");
        self.pulse_rate.read(t, "pulseRate");
        self.pulse_size.read(t, "pulseSize");
        self.pulse_intensity.read(t, "pulseIntensity");
        self.splash_rate.read(t, "splashRate");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.burn_shake.read(t, "burnShake");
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
