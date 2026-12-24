//! Starfall's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `starfall.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Starfall {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub sky_height: f32,
    pub sky_back: f32,
    pub sky_scatter: f32,
    pub stars: f32,
    pub star_lead: f32,
    pub star_window: f32,
    pub fall_time: f32,
    pub fall_jitter: f32,
    pub fall_curve: f32,
    pub fill_bias: f32,
    pub fill_scatter: f32,
    pub hash_cell: f32,
    pub zone_bias: f32,
    pub spread_height: f32,
    pub star_size: f32,
    pub star_size_jitter: f32,
    pub star_stretch: f32,
    pub star_spin: f32,
    pub star_align: f32,
    pub star_flash: f32,
    pub star_glow: f32,
    pub star_opacity: f32,
    pub star_rim: f32,
    pub star_heat: f32,
    pub star_facet: f32,
    pub star_facets: f32,
    pub color_star_core: Vec3,
    pub color_star_edge: Vec3,
    pub color_star_deep: Vec3,
    pub trail_span: f32,
    pub trail_burn: f32,
    pub trail_width: f32,
    pub trail_taper: f32,
    pub trail_lift: f32,
    pub trail_opacity: f32,
    pub trail_glow: f32,
    pub trail_core: f32,
    pub trail_head_bias: f32,
    pub trail_noise: f32,
    pub trail_noise_scale: f32,
    pub trail_noise_speed: f32,
    pub trail_soft_fade: f32,
    pub color_trail_a: Vec3,
    pub color_trail_b: Vec3,
    pub color_trail_c: Vec3,
    pub color_trail_d: Vec3,
    pub ring_radius: f32,
    pub ring_dig: f32,
    pub ring_life: f32,
    pub ring_rim: f32,
    pub ring_depth: f32,
    pub ring_thickness: f32,
    pub ring_detail: f32,
    pub field_edge: f32,
    pub field_ragged: f32,
    pub field_ragged_scale: f32,
    pub field_warp: f32,
    pub field_relief: f32,
    pub field_specular: f32,
    pub field_gloss: f32,
    pub field_emissive: f32,
    pub field_opacity: f32,
    pub field_height: f32,
    pub color_field_base: Vec3,
    pub color_field_edge: Vec3,
    pub color_field_glow: Vec3,
    pub color_field_deep: Vec3,
    pub spark_burst: f32,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub mote_burst: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub sparkle_rate: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub dust_burst: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_opacity: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub call_size: f32,
    pub call_intensity: f32,
    pub call_height: f32,
    pub call_forward: f32,
    pub cast_flash: f32,
    pub color_call_a: Vec3,
    pub color_call_b: Vec3,
    pub color_call_c: Vec3,
    pub color_cast_flash: Vec3,
    pub shell_size: f32,
    pub shell_intensity: f32,
    pub shell_life: f32,
    pub color_shell_a: Vec3,
    pub color_shell_b: Vec3,
    pub color_shell_c: Vec3,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_twinkle: f32,
    pub light_twinkle_speed: f32,
    pub light_punch: f32,
}

impl SpellSettings for Starfall {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.sky_height.read(t, "skyHeight");
        self.sky_back.read(t, "skyBack");
        self.sky_scatter.read(t, "skyScatter");
        self.stars.read(t, "stars");
        self.star_lead.read(t, "starLead");
        self.star_window.read(t, "starWindow");
        self.fall_time.read(t, "fallTime");
        self.fall_jitter.read(t, "fallJitter");
        self.fall_curve.read(t, "fallCurve");
        self.fill_bias.read(t, "fillBias");
        self.fill_scatter.read(t, "fillScatter");
        self.hash_cell.read(t, "hashCell");
        self.zone_bias.read(t, "zoneBias");
        self.spread_height.read(t, "spreadHeight");
        self.star_size.read(t, "starSize");
        self.star_size_jitter.read(t, "starSizeJitter");
        self.star_stretch.read(t, "starStretch");
        self.star_spin.read(t, "starSpin");
        self.star_align.read(t, "starAlign");
        self.star_flash.read(t, "starFlash");
        self.star_glow.read(t, "starGlow");
        self.star_opacity.read(t, "starOpacity");
        self.star_rim.read(t, "starRim");
        self.star_heat.read(t, "starHeat");
        self.star_facet.read(t, "starFacet");
        self.star_facets.read(t, "starFacets");
        self.color_star_core.read(t, "colorStarCore");
        self.color_star_edge.read(t, "colorStarEdge");
        self.color_star_deep.read(t, "colorStarDeep");
        self.trail_span.read(t, "trailSpan");
        self.trail_burn.read(t, "trailBurn");
        self.trail_width.read(t, "trailWidth");
        self.trail_taper.read(t, "trailTaper");
        self.trail_lift.read(t, "trailLift");
        self.trail_opacity.read(t, "trailOpacity");
        self.trail_glow.read(t, "trailGlow");
        self.trail_core.read(t, "trailCore");
        self.trail_head_bias.read(t, "trailHeadBias");
        self.trail_noise.read(t, "trailNoise");
        self.trail_noise_scale.read(t, "trailNoiseScale");
        self.trail_noise_speed.read(t, "trailNoiseSpeed");
        self.trail_soft_fade.read(t, "trailSoftFade");
        self.color_trail_a.read(t, "colorTrailA");
        self.color_trail_b.read(t, "colorTrailB");
        self.color_trail_c.read(t, "colorTrailC");
        self.color_trail_d.read(t, "colorTrailD");
        self.ring_radius.read(t, "ringRadius");
        self.ring_dig.read(t, "ringDig");
        self.ring_life.read(t, "ringLife");
        self.ring_rim.read(t, "ringRim");
        self.ring_depth.read(t, "ringDepth");
        self.ring_thickness.read(t, "ringThickness");
        self.ring_detail.read(t, "ringDetail");
        self.field_edge.read(t, "fieldEdge");
        self.field_ragged.read(t, "fieldRagged");
        self.field_ragged_scale.read(t, "fieldRaggedScale");
        self.field_warp.read(t, "fieldWarp");
        self.field_relief.read(t, "fieldRelief");
        self.field_specular.read(t, "fieldSpecular");
        self.field_gloss.read(t, "fieldGloss");
        self.field_emissive.read(t, "fieldEmissive");
        self.field_opacity.read(t, "fieldOpacity");
        self.field_height.read(t, "fieldHeight");
        self.color_field_base.read(t, "colorFieldBase");
        self.color_field_edge.read(t, "colorFieldEdge");
        self.color_field_glow.read(t, "colorFieldGlow");
        self.color_field_deep.read(t, "colorFieldDeep");
        self.spark_burst.read(t, "sparkBurst");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.mote_burst.read(t, "moteBurst");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.sparkle_rate.read(t, "sparkleRate");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.dust_burst.read(t, "dustBurst");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_opacity.read(t, "dustOpacity");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.call_size.read(t, "callSize");
        self.call_intensity.read(t, "callIntensity");
        self.call_height.read(t, "callHeight");
        self.call_forward.read(t, "callForward");
        self.cast_flash.read(t, "castFlash");
        self.color_call_a.read(t, "colorCallA");
        self.color_call_b.read(t, "colorCallB");
        self.color_call_c.read(t, "colorCallC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.shell_size.read(t, "shellSize");
        self.shell_intensity.read(t, "shellIntensity");
        self.shell_life.read(t, "shellLife");
        self.color_shell_a.read(t, "colorShellA");
        self.color_shell_b.read(t, "colorShellB");
        self.color_shell_c.read(t, "colorShellC");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_twinkle.read(t, "lightTwinkle");
        self.light_twinkle_speed.read(t, "lightTwinkleSpeed");
        self.light_punch.read(t, "lightPunch");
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
