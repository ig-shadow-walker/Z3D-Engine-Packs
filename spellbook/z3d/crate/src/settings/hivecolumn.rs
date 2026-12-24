//! Hive Column's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `hivecolumn.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Hivecolumn {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub build_pad: f32,
    pub hold_time: f32,
    pub collapse_time: f32,
    pub cells: f32,
    pub drift: f32,
    pub refuse: f32,
    pub climb: f32,
    pub outward: f32,
    pub layers: f32,
    pub pitch: f32,
    pub cell_radius: f32,
    pub size_jitter: f32,
    pub height_base: f32,
    pub height_peak: f32,
    pub height_falloff: f32,
    pub layer_height: f32,
    pub base_y: f32,
    pub rise: f32,
    pub stagger: f32,
    pub grow_time: f32,
    pub overshoot: f32,
    pub tint_radius: f32,
    pub tint_jitter: f32,
    pub comb_wrap: f32,
    pub rim_pow: f32,
    pub rim_gain: f32,
    pub sheen_pow: f32,
    pub sheen_gain: f32,
    pub core_glow: f32,
    pub flash_gain: f32,
    pub comb_glow: f32,
    pub color_comb_a: Vec3,
    pub color_comb_b: Vec3,
    pub color_comb_c: Vec3,
    pub color_comb_d: Vec3,
    pub color_comb_core: Vec3,
    pub color_comb_rim: Vec3,
    pub color_comb_sheen: Vec3,
    pub color_comb_flash: Vec3,
    pub floor_radius: f32,
    pub floor_height: f32,
    pub floor_edge: f32,
    pub floor_ragged: f32,
    pub floor_ragged_scale: f32,
    pub floor_warp: f32,
    pub floor_relief: f32,
    pub floor_cell: f32,
    pub floor_seam: f32,
    pub floor_thickness: f32,
    pub floor_lift: f32,
    pub floor_depth: f32,
    pub floor_speed: f32,
    pub floor_ambient: f32,
    pub floor_wrap: f32,
    pub floor_specular: f32,
    pub floor_gloss: f32,
    pub floor_parallax: f32,
    pub floor_detail: f32,
    pub floor_sharp: f32,
    pub floor_emissive: f32,
    pub floor_opacity: f32,
    pub floor_depth_fade: f32,
    pub color_floor_base: Vec3,
    pub color_floor_edge: Vec3,
    pub color_floor_glow: Vec3,
    pub color_floor_deep: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub mote_glow: f32,
    pub cell_motes: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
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
    pub chip_size: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub chip_spin: f32,
    pub cell_chip_chance: f32,
    pub collapse_chips: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub hand_height: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_motes: f32,
    pub shock_radius: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
    pub color_seat: Vec3,
    pub color_seat_edge: Vec3,
    pub seat_radius: f32,
    pub seat_life: f32,
    pub seat_intensity: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_pulse: f32,
    pub light_pulse_rate: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Hivecolumn {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.build_pad.read(t, "buildPad");
        self.hold_time.read(t, "holdTime");
        self.collapse_time.read(t, "collapseTime");
        self.cells.read(t, "cells");
        self.drift.read(t, "drift");
        self.refuse.read(t, "refuse");
        self.climb.read(t, "climb");
        self.outward.read(t, "outward");
        self.layers.read(t, "layers");
        self.pitch.read(t, "pitch");
        self.cell_radius.read(t, "cellRadius");
        self.size_jitter.read(t, "sizeJitter");
        self.height_base.read(t, "heightBase");
        self.height_peak.read(t, "heightPeak");
        self.height_falloff.read(t, "heightFalloff");
        self.layer_height.read(t, "layerHeight");
        self.base_y.read(t, "baseY");
        self.rise.read(t, "rise");
        self.stagger.read(t, "stagger");
        self.grow_time.read(t, "growTime");
        self.overshoot.read(t, "overshoot");
        self.tint_radius.read(t, "tintRadius");
        self.tint_jitter.read(t, "tintJitter");
        self.comb_wrap.read(t, "combWrap");
        self.rim_pow.read(t, "rimPow");
        self.rim_gain.read(t, "rimGain");
        self.sheen_pow.read(t, "sheenPow");
        self.sheen_gain.read(t, "sheenGain");
        self.core_glow.read(t, "coreGlow");
        self.flash_gain.read(t, "flashGain");
        self.comb_glow.read(t, "combGlow");
        self.color_comb_a.read(t, "colorCombA");
        self.color_comb_b.read(t, "colorCombB");
        self.color_comb_c.read(t, "colorCombC");
        self.color_comb_d.read(t, "colorCombD");
        self.color_comb_core.read(t, "colorCombCore");
        self.color_comb_rim.read(t, "colorCombRim");
        self.color_comb_sheen.read(t, "colorCombSheen");
        self.color_comb_flash.read(t, "colorCombFlash");
        self.floor_radius.read(t, "floorRadius");
        self.floor_height.read(t, "floorHeight");
        self.floor_edge.read(t, "floorEdge");
        self.floor_ragged.read(t, "floorRagged");
        self.floor_ragged_scale.read(t, "floorRaggedScale");
        self.floor_warp.read(t, "floorWarp");
        self.floor_relief.read(t, "floorRelief");
        self.floor_cell.read(t, "floorCell");
        self.floor_seam.read(t, "floorSeam");
        self.floor_thickness.read(t, "floorThickness");
        self.floor_lift.read(t, "floorLift");
        self.floor_depth.read(t, "floorDepth");
        self.floor_speed.read(t, "floorSpeed");
        self.floor_ambient.read(t, "floorAmbient");
        self.floor_wrap.read(t, "floorWrap");
        self.floor_specular.read(t, "floorSpecular");
        self.floor_gloss.read(t, "floorGloss");
        self.floor_parallax.read(t, "floorParallax");
        self.floor_detail.read(t, "floorDetail");
        self.floor_sharp.read(t, "floorSharp");
        self.floor_emissive.read(t, "floorEmissive");
        self.floor_opacity.read(t, "floorOpacity");
        self.floor_depth_fade.read(t, "floorDepthFade");
        self.color_floor_base.read(t, "colorFloorBase");
        self.color_floor_edge.read(t, "colorFloorEdge");
        self.color_floor_glow.read(t, "colorFloorGlow");
        self.color_floor_deep.read(t, "colorFloorDeep");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_glow.read(t, "moteGlow");
        self.cell_motes.read(t, "cellMotes");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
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
        self.chip_size.read(t, "chipSize");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.chip_spin.read(t, "chipSpin");
        self.cell_chip_chance.read(t, "cellChipChance");
        self.collapse_chips.read(t, "collapseChips");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.hand_height.read(t, "handHeight");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_motes.read(t, "burstMotes");
        self.shock_radius.read(t, "shockRadius");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_flash.read(t, "colorFlash");
        self.color_seat.read(t, "colorSeat");
        self.color_seat_edge.read(t, "colorSeatEdge");
        self.seat_radius.read(t, "seatRadius");
        self.seat_life.read(t, "seatLife");
        self.seat_intensity.read(t, "seatIntensity");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_rate.read(t, "lightPulseRate");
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
