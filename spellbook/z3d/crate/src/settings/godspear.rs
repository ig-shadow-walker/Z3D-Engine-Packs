//! Godspear's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `godspear.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Godspear {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub shaft_count: f32,
    pub shaft_span: f32,
    pub shaft_scatter: f32,
    pub shaft_length_jitter: f32,
    pub shaft_radius_jitter: f32,
    pub shaft_length: f32,
    pub shaft_radius_mouth: f32,
    pub shaft_radius_foot: f32,
    pub shaft_tilt: f32,
    pub shaft_pad: f32,
    pub steps: f32,
    pub jitter: f32,
    pub density: f32,
    pub extinct: f32,
    pub soft: f32,
    pub axial_curve: f32,
    pub axial_mouth: f32,
    pub anisotropy: f32,
    pub contact: f32,
    pub gobo: f32,
    pub gobo_scale: f32,
    pub gobo_bias: f32,
    pub gobo_drift: f32,
    pub shaft_mote: f32,
    pub bounce: f32,
    pub pool_soft: f32,
    pub land_band: f32,
    pub intensity: f32,
    pub sweep_width: f32,
    pub flood_time: f32,
    pub retract: f32,
    pub color_mouth: Vec3,
    pub color_foot: Vec3,
    pub color_mote: Vec3,
    pub color_pool: Vec3,
    pub dust_gain: f32,
    pub dust_tint: f32,
    pub dust_swell: f32,
    pub color_dust: Vec3,
    pub net_width: f32,
    pub net_feather: f32,
    pub net_back: f32,
    pub net_ahead: f32,
    pub net_depth: f32,
    pub net_ior: f32,
    pub net_dispersion: f32,
    pub net_step: f32,
    pub net_absorb: f32,
    pub net_fold_floor: f32,
    pub net_threshold: f32,
    pub net_gain: f32,
    pub net_sharp: f32,
    pub net_rolloff: f32,
    pub net_amp: f32,
    pub net_cell_scale: f32,
    pub net_cell_ratio: f32,
    pub net_cell_jitter: f32,
    pub net_drift_angle: f32,
    pub net_drift_speed: f32,
    pub net_boil: f32,
    pub net_ridge_mix: f32,
    pub net_ridge_scale: f32,
    pub net_ridge_power: f32,
    pub net_penumbra: f32,
    pub net_emissive: f32,
    pub net_opacity: f32,
    pub net_wash: f32,
    pub net_fringe_at: f32,
    pub net_depth_fade: f32,
    pub net_height: f32,
    pub color_net: Vec3,
    pub color_fringe: Vec3,
    pub color_wash: Vec3,
    pub ash_rate: f32,
    pub ash_size: f32,
    pub ash_speed: f32,
    pub ash_lifetime: f32,
    pub ash_rise: f32,
    pub ash_turbulence: f32,
    pub ash_spread: f32,
    pub color_ash_a: Vec3,
    pub color_ash_b: Vec3,
    pub color_ash_c: Vec3,
    pub color_ash_d: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_height: f32,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
}

impl SpellSettings for Godspear {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.shaft_count.read(t, "shaftCount");
        self.shaft_span.read(t, "shaftSpan");
        self.shaft_scatter.read(t, "shaftScatter");
        self.shaft_length_jitter.read(t, "shaftLengthJitter");
        self.shaft_radius_jitter.read(t, "shaftRadiusJitter");
        self.shaft_length.read(t, "shaftLength");
        self.shaft_radius_mouth.read(t, "shaftRadiusMouth");
        self.shaft_radius_foot.read(t, "shaftRadiusFoot");
        self.shaft_tilt.read(t, "shaftTilt");
        self.shaft_pad.read(t, "shaftPad");
        self.steps.read(t, "steps");
        self.jitter.read(t, "jitter");
        self.density.read(t, "density");
        self.extinct.read(t, "extinct");
        self.soft.read(t, "soft");
        self.axial_curve.read(t, "axialCurve");
        self.axial_mouth.read(t, "axialMouth");
        self.anisotropy.read(t, "anisotropy");
        self.contact.read(t, "contact");
        self.gobo.read(t, "gobo");
        self.gobo_scale.read(t, "goboScale");
        self.gobo_bias.read(t, "goboBias");
        self.gobo_drift.read(t, "goboDrift");
        self.shaft_mote.read(t, "shaftMote");
        self.bounce.read(t, "bounce");
        self.pool_soft.read(t, "poolSoft");
        self.land_band.read(t, "landBand");
        self.intensity.read(t, "intensity");
        self.sweep_width.read(t, "sweepWidth");
        self.flood_time.read(t, "floodTime");
        self.retract.read(t, "retract");
        self.color_mouth.read(t, "colorMouth");
        self.color_foot.read(t, "colorFoot");
        self.color_mote.read(t, "colorMote");
        self.color_pool.read(t, "colorPool");
        self.dust_gain.read(t, "dustGain");
        self.dust_tint.read(t, "dustTint");
        self.dust_swell.read(t, "dustSwell");
        self.color_dust.read(t, "colorDust");
        self.net_width.read(t, "netWidth");
        self.net_feather.read(t, "netFeather");
        self.net_back.read(t, "netBack");
        self.net_ahead.read(t, "netAhead");
        self.net_depth.read(t, "netDepth");
        self.net_ior.read(t, "netIor");
        self.net_dispersion.read(t, "netDispersion");
        self.net_step.read(t, "netStep");
        self.net_absorb.read(t, "netAbsorb");
        self.net_fold_floor.read(t, "netFoldFloor");
        self.net_threshold.read(t, "netThreshold");
        self.net_gain.read(t, "netGain");
        self.net_sharp.read(t, "netSharp");
        self.net_rolloff.read(t, "netRolloff");
        self.net_amp.read(t, "netAmp");
        self.net_cell_scale.read(t, "netCellScale");
        self.net_cell_ratio.read(t, "netCellRatio");
        self.net_cell_jitter.read(t, "netCellJitter");
        self.net_drift_angle.read(t, "netDriftAngle");
        self.net_drift_speed.read(t, "netDriftSpeed");
        self.net_boil.read(t, "netBoil");
        self.net_ridge_mix.read(t, "netRidgeMix");
        self.net_ridge_scale.read(t, "netRidgeScale");
        self.net_ridge_power.read(t, "netRidgePower");
        self.net_penumbra.read(t, "netPenumbra");
        self.net_emissive.read(t, "netEmissive");
        self.net_opacity.read(t, "netOpacity");
        self.net_wash.read(t, "netWash");
        self.net_fringe_at.read(t, "netFringeAt");
        self.net_depth_fade.read(t, "netDepthFade");
        self.net_height.read(t, "netHeight");
        self.color_net.read(t, "colorNet");
        self.color_fringe.read(t, "colorFringe");
        self.color_wash.read(t, "colorWash");
        self.ash_rate.read(t, "ashRate");
        self.ash_size.read(t, "ashSize");
        self.ash_speed.read(t, "ashSpeed");
        self.ash_lifetime.read(t, "ashLifetime");
        self.ash_rise.read(t, "ashRise");
        self.ash_turbulence.read(t, "ashTurbulence");
        self.ash_spread.read(t, "ashSpread");
        self.color_ash_a.read(t, "colorAshA");
        self.color_ash_b.read(t, "colorAshB");
        self.color_ash_c.read(t, "colorAshC");
        self.color_ash_d.read(t, "colorAshD");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_height.read(t, "lightHeight");
        self.light_flicker.read(t, "lightFlicker");
        self.light_flicker_speed.read(t, "lightFlickerSpeed");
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
