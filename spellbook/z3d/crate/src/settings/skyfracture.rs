//! Sky Fracture's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `skyfracture.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Skyfracture {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub sky_gap: f32,
    pub sky_draw: f32,
    pub pressure_gap: f32,
    pub pressure_rise: f32,
    pub crack_count: f32,
    pub crack_angle: f32,
    pub crack_length_frac: f32,
    pub crack_depth_falloff: f32,
    pub crack_spread: f32,
    pub crack_start: f32,
    pub crack_fork_bias: f32,
    pub crack_lead: f32,
    pub crack_restrike: f32,
    pub crack_jitter: f32,
    pub crack_jitter_scale: f32,
    pub crack_octaves: f32,
    pub crack_jitter_falloff: f32,
    pub crack_crawl: f32,
    pub crack_pinch: f32,
    pub ground_height: f32,
    pub ground_clearance: f32,
    pub sky_height: f32,
    pub sky_sag: f32,
    pub sky_tip_glow: f32,
    pub sky_tip_length: f32,
    pub sky_width: f32,
    pub sky_glow_width: f32,
    pub sky_glow_opacity: f32,
    pub sky_flicker: f32,
    pub sky_flicker_speed: f32,
    pub sky_strand_flash: f32,
    pub sky_core_sharp: f32,
    pub sky_glow_falloff: f32,
    pub sky_soft_fade: f32,
    pub sky_opacity: f32,
    pub sky_glow: f32,
    pub color_sky_core: Vec3,
    pub color_sky_inner: Vec3,
    pub color_sky_outer: Vec3,
    pub color_sky_halo: Vec3,
    pub floor_tip_glow: f32,
    pub floor_tip_length: f32,
    pub floor_width: f32,
    pub floor_glow_width: f32,
    pub floor_glow_opacity: f32,
    pub floor_flicker: f32,
    pub floor_flicker_speed: f32,
    pub floor_strand_flash: f32,
    pub floor_core_sharp: f32,
    pub floor_glow_falloff: f32,
    pub floor_soft_fade: f32,
    pub floor_opacity: f32,
    pub floor_glow: f32,
    pub floor_sky_boost: f32,
    pub color_floor_core: Vec3,
    pub color_floor_inner: Vec3,
    pub color_floor_outer: Vec3,
    pub color_floor_halo: Vec3,
    pub wet_span: f32,
    pub wet_margin: f32,
    pub wet_edge: f32,
    pub wet_ragged: f32,
    pub wet_ragged_scale: f32,
    pub wet_warp: f32,
    pub wet_relief: f32,
    pub wet_normal_step: f32,
    pub wet_ambient: f32,
    pub wet_wrap: f32,
    pub wet_specular: f32,
    pub wet_gloss: f32,
    pub wet_parallax: f32,
    pub wet_cell: f32,
    pub wet_lift: f32,
    pub wet_depth: f32,
    pub wet_detail: f32,
    pub wet_speed: f32,
    pub wet_flow: f32,
    pub wet_wind: f32,
    pub wet_emissive: f32,
    pub wet_opacity: f32,
    pub wet_depth_fade: f32,
    pub color_wet_base: Vec3,
    pub color_wet_edge: Vec3,
    pub color_wet_glow: Vec3,
    pub color_wet_deep: Vec3,
    pub wave_radius: f32,
    pub wave_radius_end: f32,
    pub wave_expand: f32,
    pub wave_height: f32,
    pub wave_span: f32,
    pub wave_lift: f32,
    pub wave_displace: f32,
    pub wave_noise_scale: f32,
    pub wave_noise_speed: f32,
    pub wave_turbulence: f32,
    pub wave_fill: f32,
    pub wave_rim: f32,
    pub wave_rim_power: f32,
    pub wave_seal: f32,
    pub wave_seal_width: f32,
    pub wave_edge: f32,
    pub wave_edge_width: f32,
    pub wave_cone_curve: f32,
    pub wave_dissolve: f32,
    pub wave_rings: f32,
    pub wave_spacing: f32,
    pub wave_ring_speed: f32,
    pub wave_ring_thickness: f32,
    pub wave_ring_sharp: f32,
    pub wave_reflect: f32,
    pub wave_standing: f32,
    pub wave_swell: f32,
    pub wave_corona_reach: f32,
    pub wave_corona: f32,
    pub wave_corona_length: f32,
    pub wave_corona_scale: f32,
    pub wave_corona_warp: f32,
    pub wave_corona_speed: f32,
    pub wave_corona_sharp: f32,
    pub wave_granule: f32,
    pub wave_granule_scale: f32,
    pub wave_rim_width: f32,
    pub wave_opacity: f32,
    pub wave_glow: f32,
    pub wave_soft_fade: f32,
    pub wave_color_body: Vec3,
    pub wave_color_rim: Vec3,
    pub wave_color_edge: Vec3,
    pub wave_color_corona: Vec3,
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
    pub glint_rate: f32,
    pub glint_size: f32,
    pub glint_speed: f32,
    pub glint_lifetime: f32,
    pub glint_fall: f32,
    pub glint_turbulence: f32,
    pub glint_burst: f32,
    pub color_glint_a: Vec3,
    pub color_glint_b: Vec3,
    pub color_glint_c: Vec3,
    pub color_glint_d: Vec3,
    pub sky_flash: f32,
    pub color_sky_flash: Vec3,
    pub pressure_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Skyfracture {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.sky_gap.read(t, "skyGap");
        self.sky_draw.read(t, "skyDraw");
        self.pressure_gap.read(t, "pressureGap");
        self.pressure_rise.read(t, "pressureRise");
        self.crack_count.read(t, "crackCount");
        self.crack_angle.read(t, "crackAngle");
        self.crack_length_frac.read(t, "crackLengthFrac");
        self.crack_depth_falloff.read(t, "crackDepthFalloff");
        self.crack_spread.read(t, "crackSpread");
        self.crack_start.read(t, "crackStart");
        self.crack_fork_bias.read(t, "crackForkBias");
        self.crack_lead.read(t, "crackLead");
        self.crack_restrike.read(t, "crackRestrike");
        self.crack_jitter.read(t, "crackJitter");
        self.crack_jitter_scale.read(t, "crackJitterScale");
        self.crack_octaves.read(t, "crackOctaves");
        self.crack_jitter_falloff.read(t, "crackJitterFalloff");
        self.crack_crawl.read(t, "crackCrawl");
        self.crack_pinch.read(t, "crackPinch");
        self.ground_height.read(t, "groundHeight");
        self.ground_clearance.read(t, "groundClearance");
        self.sky_height.read(t, "skyHeight");
        self.sky_sag.read(t, "skySag");
        self.sky_tip_glow.read(t, "skyTipGlow");
        self.sky_tip_length.read(t, "skyTipLength");
        self.sky_width.read(t, "skyWidth");
        self.sky_glow_width.read(t, "skyGlowWidth");
        self.sky_glow_opacity.read(t, "skyGlowOpacity");
        self.sky_flicker.read(t, "skyFlicker");
        self.sky_flicker_speed.read(t, "skyFlickerSpeed");
        self.sky_strand_flash.read(t, "skyStrandFlash");
        self.sky_core_sharp.read(t, "skyCoreSharp");
        self.sky_glow_falloff.read(t, "skyGlowFalloff");
        self.sky_soft_fade.read(t, "skySoftFade");
        self.sky_opacity.read(t, "skyOpacity");
        self.sky_glow.read(t, "skyGlow");
        self.color_sky_core.read(t, "colorSkyCore");
        self.color_sky_inner.read(t, "colorSkyInner");
        self.color_sky_outer.read(t, "colorSkyOuter");
        self.color_sky_halo.read(t, "colorSkyHalo");
        self.floor_tip_glow.read(t, "floorTipGlow");
        self.floor_tip_length.read(t, "floorTipLength");
        self.floor_width.read(t, "floorWidth");
        self.floor_glow_width.read(t, "floorGlowWidth");
        self.floor_glow_opacity.read(t, "floorGlowOpacity");
        self.floor_flicker.read(t, "floorFlicker");
        self.floor_flicker_speed.read(t, "floorFlickerSpeed");
        self.floor_strand_flash.read(t, "floorStrandFlash");
        self.floor_core_sharp.read(t, "floorCoreSharp");
        self.floor_glow_falloff.read(t, "floorGlowFalloff");
        self.floor_soft_fade.read(t, "floorSoftFade");
        self.floor_opacity.read(t, "floorOpacity");
        self.floor_glow.read(t, "floorGlow");
        self.floor_sky_boost.read(t, "floorSkyBoost");
        self.color_floor_core.read(t, "colorFloorCore");
        self.color_floor_inner.read(t, "colorFloorInner");
        self.color_floor_outer.read(t, "colorFloorOuter");
        self.color_floor_halo.read(t, "colorFloorHalo");
        self.wet_span.read(t, "wetSpan");
        self.wet_margin.read(t, "wetMargin");
        self.wet_edge.read(t, "wetEdge");
        self.wet_ragged.read(t, "wetRagged");
        self.wet_ragged_scale.read(t, "wetRaggedScale");
        self.wet_warp.read(t, "wetWarp");
        self.wet_relief.read(t, "wetRelief");
        self.wet_normal_step.read(t, "wetNormalStep");
        self.wet_ambient.read(t, "wetAmbient");
        self.wet_wrap.read(t, "wetWrap");
        self.wet_specular.read(t, "wetSpecular");
        self.wet_gloss.read(t, "wetGloss");
        self.wet_parallax.read(t, "wetParallax");
        self.wet_cell.read(t, "wetCell");
        self.wet_lift.read(t, "wetLift");
        self.wet_depth.read(t, "wetDepth");
        self.wet_detail.read(t, "wetDetail");
        self.wet_speed.read(t, "wetSpeed");
        self.wet_flow.read(t, "wetFlow");
        self.wet_wind.read(t, "wetWind");
        self.wet_emissive.read(t, "wetEmissive");
        self.wet_opacity.read(t, "wetOpacity");
        self.wet_depth_fade.read(t, "wetDepthFade");
        self.color_wet_base.read(t, "colorWetBase");
        self.color_wet_edge.read(t, "colorWetEdge");
        self.color_wet_glow.read(t, "colorWetGlow");
        self.color_wet_deep.read(t, "colorWetDeep");
        self.wave_radius.read(t, "waveRadius");
        self.wave_radius_end.read(t, "waveRadiusEnd");
        self.wave_expand.read(t, "waveExpand");
        self.wave_height.read(t, "waveHeight");
        self.wave_span.read(t, "waveSpan");
        self.wave_lift.read(t, "waveLift");
        self.wave_displace.read(t, "waveDisplace");
        self.wave_noise_scale.read(t, "waveNoiseScale");
        self.wave_noise_speed.read(t, "waveNoiseSpeed");
        self.wave_turbulence.read(t, "waveTurbulence");
        self.wave_fill.read(t, "waveFill");
        self.wave_rim.read(t, "waveRim");
        self.wave_rim_power.read(t, "waveRimPower");
        self.wave_seal.read(t, "waveSeal");
        self.wave_seal_width.read(t, "waveSealWidth");
        self.wave_edge.read(t, "waveEdge");
        self.wave_edge_width.read(t, "waveEdgeWidth");
        self.wave_cone_curve.read(t, "waveConeCurve");
        self.wave_dissolve.read(t, "waveDissolve");
        self.wave_rings.read(t, "waveRings");
        self.wave_spacing.read(t, "waveSpacing");
        self.wave_ring_speed.read(t, "waveRingSpeed");
        self.wave_ring_thickness.read(t, "waveRingThickness");
        self.wave_ring_sharp.read(t, "waveRingSharp");
        self.wave_reflect.read(t, "waveReflect");
        self.wave_standing.read(t, "waveStanding");
        self.wave_swell.read(t, "waveSwell");
        self.wave_corona_reach.read(t, "waveCoronaReach");
        self.wave_corona.read(t, "waveCorona");
        self.wave_corona_length.read(t, "waveCoronaLength");
        self.wave_corona_scale.read(t, "waveCoronaScale");
        self.wave_corona_warp.read(t, "waveCoronaWarp");
        self.wave_corona_speed.read(t, "waveCoronaSpeed");
        self.wave_corona_sharp.read(t, "waveCoronaSharp");
        self.wave_granule.read(t, "waveGranule");
        self.wave_granule_scale.read(t, "waveGranuleScale");
        self.wave_rim_width.read(t, "waveRimWidth");
        self.wave_opacity.read(t, "waveOpacity");
        self.wave_glow.read(t, "waveGlow");
        self.wave_soft_fade.read(t, "waveSoftFade");
        self.wave_color_body.read(t, "waveColorBody");
        self.wave_color_rim.read(t, "waveColorRim");
        self.wave_color_edge.read(t, "waveColorEdge");
        self.wave_color_corona.read(t, "waveColorCorona");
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
        self.glint_rate.read(t, "glintRate");
        self.glint_size.read(t, "glintSize");
        self.glint_speed.read(t, "glintSpeed");
        self.glint_lifetime.read(t, "glintLifetime");
        self.glint_fall.read(t, "glintFall");
        self.glint_turbulence.read(t, "glintTurbulence");
        self.glint_burst.read(t, "glintBurst");
        self.color_glint_a.read(t, "colorGlintA");
        self.color_glint_b.read(t, "colorGlintB");
        self.color_glint_c.read(t, "colorGlintC");
        self.color_glint_d.read(t, "colorGlintD");
        self.sky_flash.read(t, "skyFlash");
        self.color_sky_flash.read(t, "colorSkyFlash");
        self.pressure_shake.read(t, "pressureShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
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
