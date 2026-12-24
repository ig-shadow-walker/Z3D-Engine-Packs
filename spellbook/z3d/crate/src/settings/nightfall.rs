//! Nightfall's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `nightfall.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Nightfall {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub form_time: f32,
    pub close_time: f32,
    pub hold_time: f32,
    pub open_time: f32,
    pub settle_time: f32,
    pub dome_spread: f32,
    pub dome_height: f32,
    pub lid_open_rim: f32,
    pub lid_rim_share: f32,
    pub lid_curve: f32,
    pub lid_seal: f32,
    pub night_steps: f32,
    pub night_jitter: f32,
    pub night_contact: f32,
    pub night_margin: f32,
    pub night_round: f32,
    pub night_height_bias: f32,
    pub night_feather: f32,
    pub night_hollow: f32,
    pub night_throat: f32,
    pub night_density: f32,
    pub night_density_curve: f32,
    pub night_softness: f32,
    pub night_noise_frequency: f32,
    pub night_noise_strength: f32,
    pub night_noise_warp: f32,
    pub night_octaves: f32,
    pub night_detail: f32,
    pub night_flow_x: f32,
    pub night_flow_y: f32,
    pub night_flow_z: f32,
    pub night_jet: f32,
    pub night_rise: f32,
    pub night_swirl: f32,
    pub night_flatten: f32,
    pub night_absorption: f32,
    pub night_scatter: f32,
    pub night_ambient: f32,
    pub night_anisotropy: f32,
    pub night_emission: f32,
    pub night_emission_curve: f32,
    pub night_shadow_taps: f32,
    pub night_shadow_strength: f32,
    pub night_shadow_length: f32,
    pub night_opacity: f32,
    pub night_boil_rate: f32,
    pub night_boil_scale: f32,
    pub night_boil_size: f32,
    pub night_boil_pop: f32,
    pub night_boil_warp: f32,
    pub night_boil_depth: f32,
    pub night_boil_flash: f32,
    pub night_speck_density: f32,
    pub night_speck_scale: f32,
    pub night_speck_size: f32,
    pub night_speck_glow: f32,
    pub night_void_bite: f32,
    pub night_color_core: Vec3,
    pub night_color_mid: Vec3,
    pub night_color_edge: Vec3,
    pub night_color_deep: Vec3,
    pub night_color_light: Vec3,
    pub night_color_event: Vec3,
    pub night_color_speck: Vec3,
    pub floor_spread: f32,
    pub floor_grow: f32,
    pub floor_height: f32,
    pub floor_shallow: f32,
    pub floor_opacity: f32,
    pub floor_emissive: f32,
    pub floor_edge: f32,
    pub floor_ragged: f32,
    pub floor_ragged_scale: f32,
    pub floor_warp: f32,
    pub floor_relief: f32,
    pub floor_normal_step: f32,
    pub floor_ambient: f32,
    pub floor_wrap: f32,
    pub floor_specular: f32,
    pub floor_gloss: f32,
    pub floor_parallax: f32,
    pub floor_cell: f32,
    pub floor_depth: f32,
    pub floor_lift: f32,
    pub floor_detail: f32,
    pub floor_speed: f32,
    pub floor_flow: f32,
    pub floor_wind: f32,
    pub floor_depth_fade: f32,
    pub color_floor: Vec3,
    pub color_floor_edge: Vec3,
    pub color_floor_glow: Vec3,
    pub color_floor_deep: Vec3,
    pub veil_rate: f32,
    pub veil_size: f32,
    pub veil_speed: f32,
    pub veil_lifetime: f32,
    pub veil_rise: f32,
    pub veil_opacity: f32,
    pub veil_turbulence: f32,
    pub veil_seat: f32,
    pub color_veil_a: Vec3,
    pub color_veil_b: Vec3,
    pub color_veil_c: Vec3,
    pub color_veil_d: Vec3,
    pub star_rate: f32,
    pub star_size: f32,
    pub star_speed: f32,
    pub star_lifetime: f32,
    pub star_rise: f32,
    pub star_turbulence: f32,
    pub star_seat: f32,
    pub color_star_a: Vec3,
    pub color_star_b: Vec3,
    pub color_star_c: Vec3,
    pub color_star_d: Vec3,
    pub cast_dim: f32,
    pub color_fall: Vec3,
    pub seal_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub hold_rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_height: f32,
    pub light_smother: f32,
    pub light_struggle: f32,
}

impl SpellSettings for Nightfall {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.form_time.read(t, "formTime");
        self.close_time.read(t, "closeTime");
        self.hold_time.read(t, "holdTime");
        self.open_time.read(t, "openTime");
        self.settle_time.read(t, "settleTime");
        self.dome_spread.read(t, "domeSpread");
        self.dome_height.read(t, "domeHeight");
        self.lid_open_rim.read(t, "lidOpenRim");
        self.lid_rim_share.read(t, "lidRimShare");
        self.lid_curve.read(t, "lidCurve");
        self.lid_seal.read(t, "lidSeal");
        self.night_steps.read(t, "nightSteps");
        self.night_jitter.read(t, "nightJitter");
        self.night_contact.read(t, "nightContact");
        self.night_margin.read(t, "nightMargin");
        self.night_round.read(t, "nightRound");
        self.night_height_bias.read(t, "nightHeightBias");
        self.night_feather.read(t, "nightFeather");
        self.night_hollow.read(t, "nightHollow");
        self.night_throat.read(t, "nightThroat");
        self.night_density.read(t, "nightDensity");
        self.night_density_curve.read(t, "nightDensityCurve");
        self.night_softness.read(t, "nightSoftness");
        self.night_noise_frequency.read(t, "nightNoiseFrequency");
        self.night_noise_strength.read(t, "nightNoiseStrength");
        self.night_noise_warp.read(t, "nightNoiseWarp");
        self.night_octaves.read(t, "nightOctaves");
        self.night_detail.read(t, "nightDetail");
        self.night_flow_x.read(t, "nightFlowX");
        self.night_flow_y.read(t, "nightFlowY");
        self.night_flow_z.read(t, "nightFlowZ");
        self.night_jet.read(t, "nightJet");
        self.night_rise.read(t, "nightRise");
        self.night_swirl.read(t, "nightSwirl");
        self.night_flatten.read(t, "nightFlatten");
        self.night_absorption.read(t, "nightAbsorption");
        self.night_scatter.read(t, "nightScatter");
        self.night_ambient.read(t, "nightAmbient");
        self.night_anisotropy.read(t, "nightAnisotropy");
        self.night_emission.read(t, "nightEmission");
        self.night_emission_curve.read(t, "nightEmissionCurve");
        self.night_shadow_taps.read(t, "nightShadowTaps");
        self.night_shadow_strength.read(t, "nightShadowStrength");
        self.night_shadow_length.read(t, "nightShadowLength");
        self.night_opacity.read(t, "nightOpacity");
        self.night_boil_rate.read(t, "nightBoilRate");
        self.night_boil_scale.read(t, "nightBoilScale");
        self.night_boil_size.read(t, "nightBoilSize");
        self.night_boil_pop.read(t, "nightBoilPop");
        self.night_boil_warp.read(t, "nightBoilWarp");
        self.night_boil_depth.read(t, "nightBoilDepth");
        self.night_boil_flash.read(t, "nightBoilFlash");
        self.night_speck_density.read(t, "nightSpeckDensity");
        self.night_speck_scale.read(t, "nightSpeckScale");
        self.night_speck_size.read(t, "nightSpeckSize");
        self.night_speck_glow.read(t, "nightSpeckGlow");
        self.night_void_bite.read(t, "nightVoidBite");
        self.night_color_core.read(t, "nightColorCore");
        self.night_color_mid.read(t, "nightColorMid");
        self.night_color_edge.read(t, "nightColorEdge");
        self.night_color_deep.read(t, "nightColorDeep");
        self.night_color_light.read(t, "nightColorLight");
        self.night_color_event.read(t, "nightColorEvent");
        self.night_color_speck.read(t, "nightColorSpeck");
        self.floor_spread.read(t, "floorSpread");
        self.floor_grow.read(t, "floorGrow");
        self.floor_height.read(t, "floorHeight");
        self.floor_shallow.read(t, "floorShallow");
        self.floor_opacity.read(t, "floorOpacity");
        self.floor_emissive.read(t, "floorEmissive");
        self.floor_edge.read(t, "floorEdge");
        self.floor_ragged.read(t, "floorRagged");
        self.floor_ragged_scale.read(t, "floorRaggedScale");
        self.floor_warp.read(t, "floorWarp");
        self.floor_relief.read(t, "floorRelief");
        self.floor_normal_step.read(t, "floorNormalStep");
        self.floor_ambient.read(t, "floorAmbient");
        self.floor_wrap.read(t, "floorWrap");
        self.floor_specular.read(t, "floorSpecular");
        self.floor_gloss.read(t, "floorGloss");
        self.floor_parallax.read(t, "floorParallax");
        self.floor_cell.read(t, "floorCell");
        self.floor_depth.read(t, "floorDepth");
        self.floor_lift.read(t, "floorLift");
        self.floor_detail.read(t, "floorDetail");
        self.floor_speed.read(t, "floorSpeed");
        self.floor_flow.read(t, "floorFlow");
        self.floor_wind.read(t, "floorWind");
        self.floor_depth_fade.read(t, "floorDepthFade");
        self.color_floor.read(t, "colorFloor");
        self.color_floor_edge.read(t, "colorFloorEdge");
        self.color_floor_glow.read(t, "colorFloorGlow");
        self.color_floor_deep.read(t, "colorFloorDeep");
        self.veil_rate.read(t, "veilRate");
        self.veil_size.read(t, "veilSize");
        self.veil_speed.read(t, "veilSpeed");
        self.veil_lifetime.read(t, "veilLifetime");
        self.veil_rise.read(t, "veilRise");
        self.veil_opacity.read(t, "veilOpacity");
        self.veil_turbulence.read(t, "veilTurbulence");
        self.veil_seat.read(t, "veilSeat");
        self.color_veil_a.read(t, "colorVeilA");
        self.color_veil_b.read(t, "colorVeilB");
        self.color_veil_c.read(t, "colorVeilC");
        self.color_veil_d.read(t, "colorVeilD");
        self.star_rate.read(t, "starRate");
        self.star_size.read(t, "starSize");
        self.star_speed.read(t, "starSpeed");
        self.star_lifetime.read(t, "starLifetime");
        self.star_rise.read(t, "starRise");
        self.star_turbulence.read(t, "starTurbulence");
        self.star_seat.read(t, "starSeat");
        self.color_star_a.read(t, "colorStarA");
        self.color_star_b.read(t, "colorStarB");
        self.color_star_c.read(t, "colorStarC");
        self.color_star_d.read(t, "colorStarD");
        self.cast_dim.read(t, "castDim");
        self.color_fall.read(t, "colorFall");
        self.seal_shake.read(t, "sealShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.hold_rumble.read(t, "holdRumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_height.read(t, "lightHeight");
        self.light_smother.read(t, "lightSmother");
        self.light_struggle.read(t, "lightStruggle");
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
