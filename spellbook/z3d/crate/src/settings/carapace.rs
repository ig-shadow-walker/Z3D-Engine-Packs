//! Carapace's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `carapace.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Carapace {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub hold_time: f32,
    pub fade_time: f32,
    pub sites: f32,
    pub jitter: f32,
    pub dome_height: f32,
    pub thickness: f32,
    pub seam: f32,
    pub fly_out: f32,
    pub tumble_spin: f32,
    pub tumble_swing: f32,
    pub stagger: f32,
    pub lock_time: f32,
    pub order_scatter: f32,
    pub tint_height: f32,
    pub tint_jitter: f32,
    pub wrap: f32,
    pub rim_pow: f32,
    pub rim_gain: f32,
    pub sheen_pow: f32,
    pub sheen_gain: f32,
    pub seam_glow: f32,
    pub arrive_gain: f32,
    pub glow: f32,
    pub color_plate_a: Vec3,
    pub color_plate_b: Vec3,
    pub color_plate_c: Vec3,
    pub color_plate_d: Vec3,
    pub color_rim: Vec3,
    pub color_sheen: Vec3,
    pub color_seam: Vec3,
    pub color_arrive: Vec3,
    pub open_seam: f32,
    pub open_retract: f32,
    pub open_spill: f32,
    pub open_chips: f32,
    pub apron_radius: f32,
    pub apron_height: f32,
    pub apron_edge: f32,
    pub apron_ragged: f32,
    pub apron_ragged_scale: f32,
    pub apron_warp: f32,
    pub apron_cell: f32,
    pub apron_cell_jitter: f32,
    pub apron_seam: f32,
    pub apron_thickness: f32,
    pub apron_lift: f32,
    pub apron_relief: f32,
    pub apron_ambient: f32,
    pub apron_wrap: f32,
    pub apron_specular: f32,
    pub apron_gloss: f32,
    pub apron_emissive: f32,
    pub apron_opacity: f32,
    pub apron_depth_fade: f32,
    pub color_apron_base: Vec3,
    pub color_apron_edge: Vec3,
    pub color_apron_glow: Vec3,
    pub color_apron_deep: Vec3,
    pub chip_land: f32,
    pub chip_size: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_opacity: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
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
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub shock_radius: f32,
    pub crack_radius: f32,
    pub crack_life: f32,
    pub crack_intensity: f32,
    pub seal_flash: f32,
    pub open_flash: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub color_crack: Vec3,
    pub color_crack_deep: Vec3,
    pub color_seal_flash: Vec3,
    pub color_open_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_height: f32,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
    pub light_spill: f32,
}

impl SpellSettings for Carapace {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.sites.read(t, "sites");
        self.jitter.read(t, "jitter");
        self.dome_height.read(t, "domeHeight");
        self.thickness.read(t, "thickness");
        self.seam.read(t, "seam");
        self.fly_out.read(t, "flyOut");
        self.tumble_spin.read(t, "tumbleSpin");
        self.tumble_swing.read(t, "tumbleSwing");
        self.stagger.read(t, "stagger");
        self.lock_time.read(t, "lockTime");
        self.order_scatter.read(t, "orderScatter");
        self.tint_height.read(t, "tintHeight");
        self.tint_jitter.read(t, "tintJitter");
        self.wrap.read(t, "wrap");
        self.rim_pow.read(t, "rimPow");
        self.rim_gain.read(t, "rimGain");
        self.sheen_pow.read(t, "sheenPow");
        self.sheen_gain.read(t, "sheenGain");
        self.seam_glow.read(t, "seamGlow");
        self.arrive_gain.read(t, "arriveGain");
        self.glow.read(t, "glow");
        self.color_plate_a.read(t, "colorPlateA");
        self.color_plate_b.read(t, "colorPlateB");
        self.color_plate_c.read(t, "colorPlateC");
        self.color_plate_d.read(t, "colorPlateD");
        self.color_rim.read(t, "colorRim");
        self.color_sheen.read(t, "colorSheen");
        self.color_seam.read(t, "colorSeam");
        self.color_arrive.read(t, "colorArrive");
        self.open_seam.read(t, "openSeam");
        self.open_retract.read(t, "openRetract");
        self.open_spill.read(t, "openSpill");
        self.open_chips.read(t, "openChips");
        self.apron_radius.read(t, "apronRadius");
        self.apron_height.read(t, "apronHeight");
        self.apron_edge.read(t, "apronEdge");
        self.apron_ragged.read(t, "apronRagged");
        self.apron_ragged_scale.read(t, "apronRaggedScale");
        self.apron_warp.read(t, "apronWarp");
        self.apron_cell.read(t, "apronCell");
        self.apron_cell_jitter.read(t, "apronCellJitter");
        self.apron_seam.read(t, "apronSeam");
        self.apron_thickness.read(t, "apronThickness");
        self.apron_lift.read(t, "apronLift");
        self.apron_relief.read(t, "apronRelief");
        self.apron_ambient.read(t, "apronAmbient");
        self.apron_wrap.read(t, "apronWrap");
        self.apron_specular.read(t, "apronSpecular");
        self.apron_gloss.read(t, "apronGloss");
        self.apron_emissive.read(t, "apronEmissive");
        self.apron_opacity.read(t, "apronOpacity");
        self.apron_depth_fade.read(t, "apronDepthFade");
        self.color_apron_base.read(t, "colorApronBase");
        self.color_apron_edge.read(t, "colorApronEdge");
        self.color_apron_glow.read(t, "colorApronGlow");
        self.color_apron_deep.read(t, "colorApronDeep");
        self.chip_land.read(t, "chipLand");
        self.chip_size.read(t, "chipSize");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_opacity.read(t, "dustOpacity");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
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
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.shock_radius.read(t, "shockRadius");
        self.crack_radius.read(t, "crackRadius");
        self.crack_life.read(t, "crackLife");
        self.crack_intensity.read(t, "crackIntensity");
        self.seal_flash.read(t, "sealFlash");
        self.open_flash.read(t, "openFlash");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.color_crack.read(t, "colorCrack");
        self.color_crack_deep.read(t, "colorCrackDeep");
        self.color_seal_flash.read(t, "colorSealFlash");
        self.color_open_flash.read(t, "colorOpenFlash");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_height.read(t, "lightHeight");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_speed.read(t, "lightPulseSpeed");
        self.light_spill.read(t, "lightSpill");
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
