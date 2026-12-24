//! Wildfire's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `wildfire.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Wildfire {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub hold_time: f32,
    pub smoulder_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_forward: f32,
    pub hand_height: f32,
    pub grid: f32,
    pub tick_rate: f32,
    pub spread: f32,
    pub diagonal_bias: f32,
    pub wind_bias: f32,
    pub wind_angle: f32,
    pub fuel_floor: f32,
    pub fuel_scale: f32,
    pub fuel_bias: f32,
    pub spot_chance: f32,
    pub spot_range: f32,
    pub consume: f32,
    pub reburn_floor: f32,
    pub reburn_chance: f32,
    pub seeds: f32,
    pub seed_spread: f32,
    pub catch_time: f32,
    pub burn_time: f32,
    pub char_time: f32,
    pub ash_time: f32,
    pub cell_fill: f32,
    pub cell_jitter: f32,
    pub blockiness: f32,
    pub cell_rough: f32,
    pub cell_rough_scale: f32,
    pub cell_vein: f32,
    pub cell_lift: f32,
    pub cell_opacity: f32,
    pub cell_glow: f32,
    pub cell_soft_fade: f32,
    pub color_flash: Vec3,
    pub color_ember: Vec3,
    pub color_char: Vec3,
    pub color_ash: Vec3,
    pub flame_height: f32,
    pub flame_width: f32,
    pub flame_lean: f32,
    pub flame_waver: f32,
    pub flame_waver_rate: f32,
    pub flame_taper: f32,
    pub flame_bulge: f32,
    pub flame_noise_scale: f32,
    pub flame_noise_speed: f32,
    pub flame_erosion: f32,
    pub flame_opacity: f32,
    pub flame_glow: f32,
    pub flame_soft_fade: f32,
    pub color_flame_a: Vec3,
    pub color_flame_b: Vec3,
    pub color_flame_c: Vec3,
    pub color_flame_d: Vec3,
    pub pall_spread: f32,
    pub pall_height: f32,
    pub pall_slack: f32,
    pub pall_cells: f32,
    pub pall_steps: f32,
    pub pall_jitter: f32,
    pub pall_contact: f32,
    pub pall_margin: f32,
    pub pall_round: f32,
    pub pall_height_bias: f32,
    pub pall_feather: f32,
    pub pall_hollow: f32,
    pub pall_throat: f32,
    pub pall_density: f32,
    pub pall_density_curve: f32,
    pub pall_softness: f32,
    pub pall_noise_frequency: f32,
    pub pall_noise_strength: f32,
    pub pall_noise_warp: f32,
    pub pall_octaves: f32,
    pub pall_detail: f32,
    pub pall_flow_x: f32,
    pub pall_flow_y: f32,
    pub pall_flow_z: f32,
    pub pall_jet: f32,
    pub pall_rise: f32,
    pub pall_swirl: f32,
    pub pall_flatten: f32,
    pub pall_absorption: f32,
    pub pall_scatter: f32,
    pub pall_ambient: f32,
    pub pall_anisotropy: f32,
    pub pall_emission: f32,
    pub pall_emission_curve: f32,
    pub pall_shadow_taps: f32,
    pub pall_shadow_strength: f32,
    pub pall_shadow_length: f32,
    pub pall_opacity: f32,
    pub pall_boil_rate: f32,
    pub pall_boil_scale: f32,
    pub pall_boil_size: f32,
    pub pall_boil_pop: f32,
    pub pall_boil_warp: f32,
    pub pall_boil_depth: f32,
    pub pall_boil_flash: f32,
    pub pall_speck_density: f32,
    pub pall_speck_scale: f32,
    pub pall_speck_size: f32,
    pub pall_speck_glow: f32,
    pub pall_void_bite: f32,
    pub pall_color_core: Vec3,
    pub pall_color_mid: Vec3,
    pub pall_color_edge: Vec3,
    pub pall_color_deep: Vec3,
    pub pall_color_light: Vec3,
    pub pall_color_event: Vec3,
    pub pall_color_speck: Vec3,
    pub spot_edge: f32,
    pub spot_ragged: f32,
    pub spot_ragged_scale: f32,
    pub spot_warp: f32,
    pub spot_depth: f32,
    pub spot_lift: f32,
    pub spot_relief: f32,
    pub spot_normal_step: f32,
    pub spot_ambient: f32,
    pub spot_wrap: f32,
    pub spot_specular: f32,
    pub spot_gloss: f32,
    pub spot_parallax: f32,
    pub spot_mark_life: f32,
    pub spot_mark_radius: f32,
    pub spot_height: f32,
    pub spot_emissive: f32,
    pub spot_opacity: f32,
    pub spot_depth_fade: f32,
    pub color_spot_base: Vec3,
    pub color_spot_edge: Vec3,
    pub color_spot_glow: Vec3,
    pub color_spot_deep: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub mote_glow: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub smoke_rate: f32,
    pub smoke_size: f32,
    pub smoke_speed: f32,
    pub smoke_lifetime: f32,
    pub smoke_rise: f32,
    pub smoke_opacity: f32,
    pub color_smoke_a: Vec3,
    pub color_smoke_b: Vec3,
    pub color_smoke_c: Vec3,
    pub color_smoke_d: Vec3,
    pub land_shake: f32,
    pub shake_duration: f32,
    pub land_flash: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_color: Vec3,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
}

impl SpellSettings for Wildfire {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.hold_time.read(t, "holdTime");
        self.smoulder_time.read(t, "smoulderTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_forward.read(t, "handForward");
        self.hand_height.read(t, "handHeight");
        self.grid.read(t, "grid");
        self.tick_rate.read(t, "tickRate");
        self.spread.read(t, "spread");
        self.diagonal_bias.read(t, "diagonalBias");
        self.wind_bias.read(t, "windBias");
        self.wind_angle.read(t, "windAngle");
        self.fuel_floor.read(t, "fuelFloor");
        self.fuel_scale.read(t, "fuelScale");
        self.fuel_bias.read(t, "fuelBias");
        self.spot_chance.read(t, "spotChance");
        self.spot_range.read(t, "spotRange");
        self.consume.read(t, "consume");
        self.reburn_floor.read(t, "reburnFloor");
        self.reburn_chance.read(t, "reburnChance");
        self.seeds.read(t, "seeds");
        self.seed_spread.read(t, "seedSpread");
        self.catch_time.read(t, "catchTime");
        self.burn_time.read(t, "burnTime");
        self.char_time.read(t, "charTime");
        self.ash_time.read(t, "ashTime");
        self.cell_fill.read(t, "cellFill");
        self.cell_jitter.read(t, "cellJitter");
        self.blockiness.read(t, "blockiness");
        self.cell_rough.read(t, "cellRough");
        self.cell_rough_scale.read(t, "cellRoughScale");
        self.cell_vein.read(t, "cellVein");
        self.cell_lift.read(t, "cellLift");
        self.cell_opacity.read(t, "cellOpacity");
        self.cell_glow.read(t, "cellGlow");
        self.cell_soft_fade.read(t, "cellSoftFade");
        self.color_flash.read(t, "colorFlash");
        self.color_ember.read(t, "colorEmber");
        self.color_char.read(t, "colorChar");
        self.color_ash.read(t, "colorAsh");
        self.flame_height.read(t, "flameHeight");
        self.flame_width.read(t, "flameWidth");
        self.flame_lean.read(t, "flameLean");
        self.flame_waver.read(t, "flameWaver");
        self.flame_waver_rate.read(t, "flameWaverRate");
        self.flame_taper.read(t, "flameTaper");
        self.flame_bulge.read(t, "flameBulge");
        self.flame_noise_scale.read(t, "flameNoiseScale");
        self.flame_noise_speed.read(t, "flameNoiseSpeed");
        self.flame_erosion.read(t, "flameErosion");
        self.flame_opacity.read(t, "flameOpacity");
        self.flame_glow.read(t, "flameGlow");
        self.flame_soft_fade.read(t, "flameSoftFade");
        self.color_flame_a.read(t, "colorFlameA");
        self.color_flame_b.read(t, "colorFlameB");
        self.color_flame_c.read(t, "colorFlameC");
        self.color_flame_d.read(t, "colorFlameD");
        self.pall_spread.read(t, "pallSpread");
        self.pall_height.read(t, "pallHeight");
        self.pall_slack.read(t, "pallSlack");
        self.pall_cells.read(t, "pallCells");
        self.pall_steps.read(t, "pallSteps");
        self.pall_jitter.read(t, "pallJitter");
        self.pall_contact.read(t, "pallContact");
        self.pall_margin.read(t, "pallMargin");
        self.pall_round.read(t, "pallRound");
        self.pall_height_bias.read(t, "pallHeightBias");
        self.pall_feather.read(t, "pallFeather");
        self.pall_hollow.read(t, "pallHollow");
        self.pall_throat.read(t, "pallThroat");
        self.pall_density.read(t, "pallDensity");
        self.pall_density_curve.read(t, "pallDensityCurve");
        self.pall_softness.read(t, "pallSoftness");
        self.pall_noise_frequency.read(t, "pallNoiseFrequency");
        self.pall_noise_strength.read(t, "pallNoiseStrength");
        self.pall_noise_warp.read(t, "pallNoiseWarp");
        self.pall_octaves.read(t, "pallOctaves");
        self.pall_detail.read(t, "pallDetail");
        self.pall_flow_x.read(t, "pallFlowX");
        self.pall_flow_y.read(t, "pallFlowY");
        self.pall_flow_z.read(t, "pallFlowZ");
        self.pall_jet.read(t, "pallJet");
        self.pall_rise.read(t, "pallRise");
        self.pall_swirl.read(t, "pallSwirl");
        self.pall_flatten.read(t, "pallFlatten");
        self.pall_absorption.read(t, "pallAbsorption");
        self.pall_scatter.read(t, "pallScatter");
        self.pall_ambient.read(t, "pallAmbient");
        self.pall_anisotropy.read(t, "pallAnisotropy");
        self.pall_emission.read(t, "pallEmission");
        self.pall_emission_curve.read(t, "pallEmissionCurve");
        self.pall_shadow_taps.read(t, "pallShadowTaps");
        self.pall_shadow_strength.read(t, "pallShadowStrength");
        self.pall_shadow_length.read(t, "pallShadowLength");
        self.pall_opacity.read(t, "pallOpacity");
        self.pall_boil_rate.read(t, "pallBoilRate");
        self.pall_boil_scale.read(t, "pallBoilScale");
        self.pall_boil_size.read(t, "pallBoilSize");
        self.pall_boil_pop.read(t, "pallBoilPop");
        self.pall_boil_warp.read(t, "pallBoilWarp");
        self.pall_boil_depth.read(t, "pallBoilDepth");
        self.pall_boil_flash.read(t, "pallBoilFlash");
        self.pall_speck_density.read(t, "pallSpeckDensity");
        self.pall_speck_scale.read(t, "pallSpeckScale");
        self.pall_speck_size.read(t, "pallSpeckSize");
        self.pall_speck_glow.read(t, "pallSpeckGlow");
        self.pall_void_bite.read(t, "pallVoidBite");
        self.pall_color_core.read(t, "pallColorCore");
        self.pall_color_mid.read(t, "pallColorMid");
        self.pall_color_edge.read(t, "pallColorEdge");
        self.pall_color_deep.read(t, "pallColorDeep");
        self.pall_color_light.read(t, "pallColorLight");
        self.pall_color_event.read(t, "pallColorEvent");
        self.pall_color_speck.read(t, "pallColorSpeck");
        self.spot_edge.read(t, "spotEdge");
        self.spot_ragged.read(t, "spotRagged");
        self.spot_ragged_scale.read(t, "spotRaggedScale");
        self.spot_warp.read(t, "spotWarp");
        self.spot_depth.read(t, "spotDepth");
        self.spot_lift.read(t, "spotLift");
        self.spot_relief.read(t, "spotRelief");
        self.spot_normal_step.read(t, "spotNormalStep");
        self.spot_ambient.read(t, "spotAmbient");
        self.spot_wrap.read(t, "spotWrap");
        self.spot_specular.read(t, "spotSpecular");
        self.spot_gloss.read(t, "spotGloss");
        self.spot_parallax.read(t, "spotParallax");
        self.spot_mark_life.read(t, "spotMarkLife");
        self.spot_mark_radius.read(t, "spotMarkRadius");
        self.spot_height.read(t, "spotHeight");
        self.spot_emissive.read(t, "spotEmissive");
        self.spot_opacity.read(t, "spotOpacity");
        self.spot_depth_fade.read(t, "spotDepthFade");
        self.color_spot_base.read(t, "colorSpotBase");
        self.color_spot_edge.read(t, "colorSpotEdge");
        self.color_spot_glow.read(t, "colorSpotGlow");
        self.color_spot_deep.read(t, "colorSpotDeep");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_glow.read(t, "moteGlow");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.smoke_rate.read(t, "smokeRate");
        self.smoke_size.read(t, "smokeSize");
        self.smoke_speed.read(t, "smokeSpeed");
        self.smoke_lifetime.read(t, "smokeLifetime");
        self.smoke_rise.read(t, "smokeRise");
        self.smoke_opacity.read(t, "smokeOpacity");
        self.color_smoke_a.read(t, "colorSmokeA");
        self.color_smoke_b.read(t, "colorSmokeB");
        self.color_smoke_c.read(t, "colorSmokeC");
        self.color_smoke_d.read(t, "colorSmokeD");
        self.land_shake.read(t, "landShake");
        self.shake_duration.read(t, "shakeDuration");
        self.land_flash.read(t, "landFlash");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
        self.light_color.read(t, "lightColor");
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
