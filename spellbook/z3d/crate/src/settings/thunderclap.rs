//! Thunderclap's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `thunderclap.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Thunderclap {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub clap_time: f32,
    pub gap_time: f32,
    pub front_time: f32,
    pub fade_time: f32,
    pub knot_fade: f32,
    pub clap_flash: f32,
    pub color_clap_flash: Vec3,
    pub clap_light: f32,
    pub clap_shake: f32,
    pub gap_glow: f32,
    pub front_expand: f32,
    pub front_decay: f32,
    pub front_rings: f32,
    pub front_ring_gap: f32,
    pub front_ring_decay: f32,
    pub front_rumble: f32,
    pub front_depth_reject: f32,
    pub front_depth_fade: f32,
    pub air_strength: f32,
    pub air_thickness: f32,
    pub air_window: f32,
    pub air_compression: f32,
    pub air_rarefaction: f32,
    pub air_span: f32,
    pub air_height: f32,
    pub air_max_offset: f32,
    pub air_perspective: f32,
    pub air_perspective_ref: f32,
    pub floor_strength: f32,
    pub floor_thickness: f32,
    pub floor_window: f32,
    pub floor_compression: f32,
    pub floor_rarefaction: f32,
    pub floor_span: f32,
    pub floor_height: f32,
    pub floor_max_offset: f32,
    pub boom_shake: f32,
    pub boom_shake_time: f32,
    pub boom_flash: f32,
    pub color_boom_flash: Vec3,
    pub boom_light: f32,
    pub shock_life: f32,
    pub shock_width: f32,
    pub shock_intensity: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub ring_rate: f32,
    pub ring_radius: f32,
    pub ring_life: f32,
    pub ring_intensity: f32,
    pub color_ring_a: Vec3,
    pub color_ring_b: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_spread: f32,
    pub dust_opacity: f32,
    pub boom_dust: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub grit_rate: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub boom_grit: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub dome_radius: f32,
    pub dome_radius_end: f32,
    pub dome_expand: f32,
    pub dome_height: f32,
    pub dome_span: f32,
    pub dome_lift: f32,
    pub dome_displace: f32,
    pub dome_noise_scale: f32,
    pub dome_noise_speed: f32,
    pub dome_turbulence: f32,
    pub dome_fill: f32,
    pub dome_rim: f32,
    pub dome_rim_power: f32,
    pub dome_seal: f32,
    pub dome_seal_width: f32,
    pub dome_edge: f32,
    pub dome_edge_width: f32,
    pub dome_cone_curve: f32,
    pub dome_dissolve: f32,
    pub dome_rings: f32,
    pub dome_spacing: f32,
    pub dome_ring_speed: f32,
    pub dome_ring_thickness: f32,
    pub dome_ring_sharp: f32,
    pub dome_reflect: f32,
    pub dome_standing: f32,
    pub dome_swell: f32,
    pub dome_corona_reach: f32,
    pub dome_corona: f32,
    pub dome_corona_length: f32,
    pub dome_corona_scale: f32,
    pub dome_corona_warp: f32,
    pub dome_corona_speed: f32,
    pub dome_corona_sharp: f32,
    pub dome_granule: f32,
    pub dome_granule_scale: f32,
    pub dome_rim_width: f32,
    pub dome_opacity: f32,
    pub dome_glow: f32,
    pub dome_soft_fade: f32,
    pub dome_color_body: Vec3,
    pub dome_color_rim: Vec3,
    pub dome_color_edge: Vec3,
    pub dome_color_corona: Vec3,
}

impl SpellSettings for Thunderclap {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.clap_time.read(t, "clapTime");
        self.gap_time.read(t, "gapTime");
        self.front_time.read(t, "frontTime");
        self.fade_time.read(t, "fadeTime");
        self.knot_fade.read(t, "knotFade");
        self.clap_flash.read(t, "clapFlash");
        self.color_clap_flash.read(t, "colorClapFlash");
        self.clap_light.read(t, "clapLight");
        self.clap_shake.read(t, "clapShake");
        self.gap_glow.read(t, "gapGlow");
        self.front_expand.read(t, "frontExpand");
        self.front_decay.read(t, "frontDecay");
        self.front_rings.read(t, "frontRings");
        self.front_ring_gap.read(t, "frontRingGap");
        self.front_ring_decay.read(t, "frontRingDecay");
        self.front_rumble.read(t, "frontRumble");
        self.front_depth_reject.read(t, "frontDepthReject");
        self.front_depth_fade.read(t, "frontDepthFade");
        self.air_strength.read(t, "airStrength");
        self.air_thickness.read(t, "airThickness");
        self.air_window.read(t, "airWindow");
        self.air_compression.read(t, "airCompression");
        self.air_rarefaction.read(t, "airRarefaction");
        self.air_span.read(t, "airSpan");
        self.air_height.read(t, "airHeight");
        self.air_max_offset.read(t, "airMaxOffset");
        self.air_perspective.read(t, "airPerspective");
        self.air_perspective_ref.read(t, "airPerspectiveRef");
        self.floor_strength.read(t, "floorStrength");
        self.floor_thickness.read(t, "floorThickness");
        self.floor_window.read(t, "floorWindow");
        self.floor_compression.read(t, "floorCompression");
        self.floor_rarefaction.read(t, "floorRarefaction");
        self.floor_span.read(t, "floorSpan");
        self.floor_height.read(t, "floorHeight");
        self.floor_max_offset.read(t, "floorMaxOffset");
        self.boom_shake.read(t, "boomShake");
        self.boom_shake_time.read(t, "boomShakeTime");
        self.boom_flash.read(t, "boomFlash");
        self.color_boom_flash.read(t, "colorBoomFlash");
        self.boom_light.read(t, "boomLight");
        self.shock_life.read(t, "shockLife");
        self.shock_width.read(t, "shockWidth");
        self.shock_intensity.read(t, "shockIntensity");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.ring_rate.read(t, "ringRate");
        self.ring_radius.read(t, "ringRadius");
        self.ring_life.read(t, "ringLife");
        self.ring_intensity.read(t, "ringIntensity");
        self.color_ring_a.read(t, "colorRingA");
        self.color_ring_b.read(t, "colorRingB");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_spread.read(t, "dustSpread");
        self.dust_opacity.read(t, "dustOpacity");
        self.boom_dust.read(t, "boomDust");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.grit_rate.read(t, "gritRate");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.boom_grit.read(t, "boomGrit");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.dome_radius.read(t, "domeRadius");
        self.dome_radius_end.read(t, "domeRadiusEnd");
        self.dome_expand.read(t, "domeExpand");
        self.dome_height.read(t, "domeHeight");
        self.dome_span.read(t, "domeSpan");
        self.dome_lift.read(t, "domeLift");
        self.dome_displace.read(t, "domeDisplace");
        self.dome_noise_scale.read(t, "domeNoiseScale");
        self.dome_noise_speed.read(t, "domeNoiseSpeed");
        self.dome_turbulence.read(t, "domeTurbulence");
        self.dome_fill.read(t, "domeFill");
        self.dome_rim.read(t, "domeRim");
        self.dome_rim_power.read(t, "domeRimPower");
        self.dome_seal.read(t, "domeSeal");
        self.dome_seal_width.read(t, "domeSealWidth");
        self.dome_edge.read(t, "domeEdge");
        self.dome_edge_width.read(t, "domeEdgeWidth");
        self.dome_cone_curve.read(t, "domeConeCurve");
        self.dome_dissolve.read(t, "domeDissolve");
        self.dome_rings.read(t, "domeRings");
        self.dome_spacing.read(t, "domeSpacing");
        self.dome_ring_speed.read(t, "domeRingSpeed");
        self.dome_ring_thickness.read(t, "domeRingThickness");
        self.dome_ring_sharp.read(t, "domeRingSharp");
        self.dome_reflect.read(t, "domeReflect");
        self.dome_standing.read(t, "domeStanding");
        self.dome_swell.read(t, "domeSwell");
        self.dome_corona_reach.read(t, "domeCoronaReach");
        self.dome_corona.read(t, "domeCorona");
        self.dome_corona_length.read(t, "domeCoronaLength");
        self.dome_corona_scale.read(t, "domeCoronaScale");
        self.dome_corona_warp.read(t, "domeCoronaWarp");
        self.dome_corona_speed.read(t, "domeCoronaSpeed");
        self.dome_corona_sharp.read(t, "domeCoronaSharp");
        self.dome_granule.read(t, "domeGranule");
        self.dome_granule_scale.read(t, "domeGranuleScale");
        self.dome_rim_width.read(t, "domeRimWidth");
        self.dome_opacity.read(t, "domeOpacity");
        self.dome_glow.read(t, "domeGlow");
        self.dome_soft_fade.read(t, "domeSoftFade");
        self.dome_color_body.read(t, "domeColorBody");
        self.dome_color_rim.read(t, "domeColorRim");
        self.dome_color_edge.read(t, "domeColorEdge");
        self.dome_color_corona.read(t, "domeColorCorona");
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
