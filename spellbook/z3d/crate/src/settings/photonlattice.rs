//! Photon Lattice's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `photonlattice.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Photonlattice {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub grid_x: f32,
    pub grid_y: f32,
    pub grid_z: f32,
    pub lattice_spread: f32,
    pub lattice_height: f32,
    pub lattice_lift: f32,
    pub lattice_overhang: f32,
    pub lattice_spin: f32,
    pub lattice_spin_speed: f32,
    pub beam_radius: f32,
    pub halo_scale: f32,
    pub hull_pad: f32,
    pub density: f32,
    pub core_gain: f32,
    pub halo_gain: f32,
    pub end_taper: f32,
    pub end_tint: f32,
    pub intensity: f32,
    pub color_core: Vec3,
    pub color_halo: Vec3,
    pub color_end: Vec3,
    pub stagger: f32,
    pub flicker: f32,
    pub flicker_speed: f32,
    pub pulse: f32,
    pub pulse_width: f32,
    pub pulse_speed: f32,
    pub retract: f32,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub mote_spread: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub shock_radius: f32,
    pub shock_life: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub lock_flash: f32,
    pub color_flash: Vec3,
    pub lock_shake: f32,
    pub shake_duration: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_sway: f32,
    pub light_sway_speed: f32,
}

impl SpellSettings for Photonlattice {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.grid_x.read(t, "gridX");
        self.grid_y.read(t, "gridY");
        self.grid_z.read(t, "gridZ");
        self.lattice_spread.read(t, "latticeSpread");
        self.lattice_height.read(t, "latticeHeight");
        self.lattice_lift.read(t, "latticeLift");
        self.lattice_overhang.read(t, "latticeOverhang");
        self.lattice_spin.read(t, "latticeSpin");
        self.lattice_spin_speed.read(t, "latticeSpinSpeed");
        self.beam_radius.read(t, "beamRadius");
        self.halo_scale.read(t, "haloScale");
        self.hull_pad.read(t, "hullPad");
        self.density.read(t, "density");
        self.core_gain.read(t, "coreGain");
        self.halo_gain.read(t, "haloGain");
        self.end_taper.read(t, "endTaper");
        self.end_tint.read(t, "endTint");
        self.intensity.read(t, "intensity");
        self.color_core.read(t, "colorCore");
        self.color_halo.read(t, "colorHalo");
        self.color_end.read(t, "colorEnd");
        self.stagger.read(t, "stagger");
        self.flicker.read(t, "flicker");
        self.flicker_speed.read(t, "flickerSpeed");
        self.pulse.read(t, "pulse");
        self.pulse_width.read(t, "pulseWidth");
        self.pulse_speed.read(t, "pulseSpeed");
        self.retract.read(t, "retract");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_spread.read(t, "moteSpread");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.shock_radius.read(t, "shockRadius");
        self.shock_life.read(t, "shockLife");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.lock_flash.read(t, "lockFlash");
        self.color_flash.read(t, "colorFlash");
        self.lock_shake.read(t, "lockShake");
        self.shake_duration.read(t, "shakeDuration");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_sway.read(t, "lightSway");
        self.light_sway_speed.read(t, "lightSwaySpeed");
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
