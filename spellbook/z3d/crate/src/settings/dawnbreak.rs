//! Dawnbreak's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `dawnbreak.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Dawnbreak {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub sweep_time: f32,
    pub settle_time: f32,
    pub reach_curve: f32,
    pub sun_weight: f32,
    pub elev_low: f32,
    pub elev_high: f32,
    pub elev_curve: f32,
    pub az_start: f32,
    pub az_sweep: f32,
    pub intensity_low: f32,
    pub intensity_high: f32,
    pub color_horizon: Vec3,
    pub color_zenith: Vec3,
    pub disc_distance: f32,
    pub disc_size: f32,
    pub disc_reach: f32,
    pub disc_soft: f32,
    pub disc_limb: f32,
    pub halo_size: f32,
    pub halo_falloff: f32,
    pub flare: f32,
    pub flare_length: f32,
    pub flare_width: f32,
    pub granule: f32,
    pub granule_scale: f32,
    pub granule_speed: f32,
    pub disc_glow: f32,
    pub disc_opacity: f32,
    pub color_disc: Vec3,
    pub color_disc_low: Vec3,
    pub color_halo: Vec3,
    pub mote_rate: f32,
    pub mote_graze: f32,
    pub mote_size: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_speed: f32,
    pub mote_turbulence: f32,
    pub mote_height: f32,
    pub mote_spread: f32,
    pub mote_jitter: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub light_color: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_noon: f32,
    pub crest_flash: f32,
    pub color_flash: Vec3,
}

impl SpellSettings for Dawnbreak {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.sweep_time.read(t, "sweepTime");
        self.settle_time.read(t, "settleTime");
        self.reach_curve.read(t, "reachCurve");
        self.sun_weight.read(t, "sunWeight");
        self.elev_low.read(t, "elevLow");
        self.elev_high.read(t, "elevHigh");
        self.elev_curve.read(t, "elevCurve");
        self.az_start.read(t, "azStart");
        self.az_sweep.read(t, "azSweep");
        self.intensity_low.read(t, "intensityLow");
        self.intensity_high.read(t, "intensityHigh");
        self.color_horizon.read(t, "colorHorizon");
        self.color_zenith.read(t, "colorZenith");
        self.disc_distance.read(t, "discDistance");
        self.disc_size.read(t, "discSize");
        self.disc_reach.read(t, "discReach");
        self.disc_soft.read(t, "discSoft");
        self.disc_limb.read(t, "discLimb");
        self.halo_size.read(t, "haloSize");
        self.halo_falloff.read(t, "haloFalloff");
        self.flare.read(t, "flare");
        self.flare_length.read(t, "flareLength");
        self.flare_width.read(t, "flareWidth");
        self.granule.read(t, "granule");
        self.granule_scale.read(t, "granuleScale");
        self.granule_speed.read(t, "granuleSpeed");
        self.disc_glow.read(t, "discGlow");
        self.disc_opacity.read(t, "discOpacity");
        self.color_disc.read(t, "colorDisc");
        self.color_disc_low.read(t, "colorDiscLow");
        self.color_halo.read(t, "colorHalo");
        self.mote_rate.read(t, "moteRate");
        self.mote_graze.read(t, "moteGraze");
        self.mote_size.read(t, "moteSize");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_height.read(t, "moteHeight");
        self.mote_spread.read(t, "moteSpread");
        self.mote_jitter.read(t, "moteJitter");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.light_color.read(t, "lightColor");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
        self.light_noon.read(t, "lightNoon");
        self.crest_flash.read(t, "crestFlash");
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
