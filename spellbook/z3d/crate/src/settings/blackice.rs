//! Black Ice's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `blackice.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Blackice {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub lifetime: f32,
    pub thaw_time: f32,
    pub flood_time: f32,
    pub freeze_delay: f32,
    pub freeze_time: f32,
    pub sheet_span: f32,
    pub sheet_height: f32,
    pub sheet_opacity: f32,
    pub sheet_edge_fade: f32,
    pub rough_wet: f32,
    pub rough_ice: f32,
    pub blur_radius: f32,
    pub blur_taps: f32,
    pub rough_stretch: f32,
    pub reflect_wet: f32,
    pub reflect_ice: f32,
    pub fresnel: f32,
    pub fresnel_power: f32,
    pub ripple: f32,
    pub ripple_scale: f32,
    pub ripple_speed: f32,
    pub resolution: f32,
    pub mirror_priority: f32,
    pub color_tint: Vec3,
    pub color_sheet: Vec3,
    pub pool_span: f32,
    pub pool_height: f32,
    pub pool_edge: f32,
    pub pool_ragged: f32,
    pub pool_ragged_scale: f32,
    pub pool_warp: f32,
    pub pool_relief: f32,
    pub pool_normal_step: f32,
    pub pool_ambient: f32,
    pub pool_wrap: f32,
    pub pool_specular: f32,
    pub pool_gloss: f32,
    pub pool_parallax: f32,
    pub pool_cell: f32,
    pub pool_thickness: f32,
    pub pool_lift: f32,
    pub pool_depth: f32,
    pub pool_detail: f32,
    pub pool_speed: f32,
    pub pool_flow: f32,
    pub pool_wind: f32,
    pub pool_emissive: f32,
    pub pool_opacity: f32,
    pub pool_depth_fade: f32,
    pub color_pool_base: Vec3,
    pub color_pool_edge: Vec3,
    pub color_pool_glow: Vec3,
    pub color_pool_deep: Vec3,
    pub crust_span: f32,
    pub crust_height: f32,
    pub crust_edge: f32,
    pub crust_ragged: f32,
    pub crust_ragged_scale: f32,
    pub crust_warp: f32,
    pub crust_relief: f32,
    pub crust_normal_step: f32,
    pub crust_ambient: f32,
    pub crust_wrap: f32,
    pub crust_specular: f32,
    pub crust_gloss: f32,
    pub crust_parallax: f32,
    pub crust_cell: f32,
    pub crust_cell_jitter: f32,
    pub crust_seam: f32,
    pub crust_thickness: f32,
    pub crust_lift: f32,
    pub crust_detail: f32,
    pub crust_emissive: f32,
    pub crust_opacity: f32,
    pub crust_depth_fade: f32,
    pub color_crust_base: Vec3,
    pub color_crust_edge: Vec3,
    pub color_crust_glow: Vec3,
    pub color_crust_deep: Vec3,
    pub mist_rate: f32,
    pub mist_speed: f32,
    pub mist_rise: f32,
    pub mist_size: f32,
    pub mist_lifetime: f32,
    pub mist_opacity: f32,
    pub impact_mist: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub glint_rate: f32,
    pub glint_speed: f32,
    pub glint_rise: f32,
    pub glint_size: f32,
    pub glint_lifetime: f32,
    pub glint_turbulence: f32,
    pub color_glint_a: Vec3,
    pub color_glint_b: Vec3,
    pub color_glint_c: Vec3,
    pub color_glint_d: Vec3,
    pub impact_spray: f32,
    pub thaw_spray: f32,
    pub spray_speed: f32,
    pub spray_gravity: f32,
    pub spray_size: f32,
    pub spray_lifetime: f32,
    pub color_spray_a: Vec3,
    pub color_spray_b: Vec3,
    pub color_spray_c: Vec3,
    pub color_spray_d: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub rumble: f32,
    pub light_color: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
}

impl SpellSettings for Blackice {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.lifetime.read(t, "lifetime");
        self.thaw_time.read(t, "thawTime");
        self.flood_time.read(t, "floodTime");
        self.freeze_delay.read(t, "freezeDelay");
        self.freeze_time.read(t, "freezeTime");
        self.sheet_span.read(t, "sheetSpan");
        self.sheet_height.read(t, "sheetHeight");
        self.sheet_opacity.read(t, "sheetOpacity");
        self.sheet_edge_fade.read(t, "sheetEdgeFade");
        self.rough_wet.read(t, "roughWet");
        self.rough_ice.read(t, "roughIce");
        self.blur_radius.read(t, "blurRadius");
        self.blur_taps.read(t, "blurTaps");
        self.rough_stretch.read(t, "roughStretch");
        self.reflect_wet.read(t, "reflectWet");
        self.reflect_ice.read(t, "reflectIce");
        self.fresnel.read(t, "fresnel");
        self.fresnel_power.read(t, "fresnelPower");
        self.ripple.read(t, "ripple");
        self.ripple_scale.read(t, "rippleScale");
        self.ripple_speed.read(t, "rippleSpeed");
        self.resolution.read(t, "resolution");
        self.mirror_priority.read(t, "mirrorPriority");
        self.color_tint.read(t, "colorTint");
        self.color_sheet.read(t, "colorSheet");
        self.pool_span.read(t, "poolSpan");
        self.pool_height.read(t, "poolHeight");
        self.pool_edge.read(t, "poolEdge");
        self.pool_ragged.read(t, "poolRagged");
        self.pool_ragged_scale.read(t, "poolRaggedScale");
        self.pool_warp.read(t, "poolWarp");
        self.pool_relief.read(t, "poolRelief");
        self.pool_normal_step.read(t, "poolNormalStep");
        self.pool_ambient.read(t, "poolAmbient");
        self.pool_wrap.read(t, "poolWrap");
        self.pool_specular.read(t, "poolSpecular");
        self.pool_gloss.read(t, "poolGloss");
        self.pool_parallax.read(t, "poolParallax");
        self.pool_cell.read(t, "poolCell");
        self.pool_thickness.read(t, "poolThickness");
        self.pool_lift.read(t, "poolLift");
        self.pool_depth.read(t, "poolDepth");
        self.pool_detail.read(t, "poolDetail");
        self.pool_speed.read(t, "poolSpeed");
        self.pool_flow.read(t, "poolFlow");
        self.pool_wind.read(t, "poolWind");
        self.pool_emissive.read(t, "poolEmissive");
        self.pool_opacity.read(t, "poolOpacity");
        self.pool_depth_fade.read(t, "poolDepthFade");
        self.color_pool_base.read(t, "colorPoolBase");
        self.color_pool_edge.read(t, "colorPoolEdge");
        self.color_pool_glow.read(t, "colorPoolGlow");
        self.color_pool_deep.read(t, "colorPoolDeep");
        self.crust_span.read(t, "crustSpan");
        self.crust_height.read(t, "crustHeight");
        self.crust_edge.read(t, "crustEdge");
        self.crust_ragged.read(t, "crustRagged");
        self.crust_ragged_scale.read(t, "crustRaggedScale");
        self.crust_warp.read(t, "crustWarp");
        self.crust_relief.read(t, "crustRelief");
        self.crust_normal_step.read(t, "crustNormalStep");
        self.crust_ambient.read(t, "crustAmbient");
        self.crust_wrap.read(t, "crustWrap");
        self.crust_specular.read(t, "crustSpecular");
        self.crust_gloss.read(t, "crustGloss");
        self.crust_parallax.read(t, "crustParallax");
        self.crust_cell.read(t, "crustCell");
        self.crust_cell_jitter.read(t, "crustCellJitter");
        self.crust_seam.read(t, "crustSeam");
        self.crust_thickness.read(t, "crustThickness");
        self.crust_lift.read(t, "crustLift");
        self.crust_detail.read(t, "crustDetail");
        self.crust_emissive.read(t, "crustEmissive");
        self.crust_opacity.read(t, "crustOpacity");
        self.crust_depth_fade.read(t, "crustDepthFade");
        self.color_crust_base.read(t, "colorCrustBase");
        self.color_crust_edge.read(t, "colorCrustEdge");
        self.color_crust_glow.read(t, "colorCrustGlow");
        self.color_crust_deep.read(t, "colorCrustDeep");
        self.mist_rate.read(t, "mistRate");
        self.mist_speed.read(t, "mistSpeed");
        self.mist_rise.read(t, "mistRise");
        self.mist_size.read(t, "mistSize");
        self.mist_lifetime.read(t, "mistLifetime");
        self.mist_opacity.read(t, "mistOpacity");
        self.impact_mist.read(t, "impactMist");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.glint_rate.read(t, "glintRate");
        self.glint_speed.read(t, "glintSpeed");
        self.glint_rise.read(t, "glintRise");
        self.glint_size.read(t, "glintSize");
        self.glint_lifetime.read(t, "glintLifetime");
        self.glint_turbulence.read(t, "glintTurbulence");
        self.color_glint_a.read(t, "colorGlintA");
        self.color_glint_b.read(t, "colorGlintB");
        self.color_glint_c.read(t, "colorGlintC");
        self.color_glint_d.read(t, "colorGlintD");
        self.impact_spray.read(t, "impactSpray");
        self.thaw_spray.read(t, "thawSpray");
        self.spray_speed.read(t, "spraySpeed");
        self.spray_gravity.read(t, "sprayGravity");
        self.spray_size.read(t, "spraySize");
        self.spray_lifetime.read(t, "sprayLifetime");
        self.color_spray_a.read(t, "colorSprayA");
        self.color_spray_b.read(t, "colorSprayB");
        self.color_spray_c.read(t, "colorSprayC");
        self.color_spray_d.read(t, "colorSprayD");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.rumble.read(t, "rumble");
        self.light_color.read(t, "lightColor");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_speed.read(t, "lightPulseSpeed");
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
