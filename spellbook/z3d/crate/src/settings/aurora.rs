//! Aurora Veil's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `aurora.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Aurora {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub veil_layout: f32,
    pub veil_count: f32,
    pub veil_spacing: f32,
    pub veil_spread: f32,
    pub veil_scatter: f32,
    pub veil_rise_spread: f32,
    pub veil_width: f32,
    pub veil_width_jitter: f32,
    pub veil_height: f32,
    pub veil_height_jitter: f32,
    pub veil_base: f32,
    pub veil_taper: f32,
    pub veil_lean: f32,
    pub veil_lean_jitter: f32,
    pub fade_lift: f32,
    pub ripple_amp: f32,
    pub ripple_length: f32,
    pub ripple_speed: f32,
    pub ripple_curve: f32,
    pub fold_amp: f32,
    pub fold_length: f32,
    pub fold_speed: f32,
    pub ripple_noise: f32,
    pub ripple_noise_scale: f32,
    pub ripple_noise_speed: f32,
    pub phase_spread: f32,
    pub alpha_base: f32,
    pub alpha_top: f32,
    pub alpha_curve: f32,
    pub emission_base: f32,
    pub emission_top: f32,
    pub emission_curve: f32,
    pub veil_body: f32,
    pub veil_foot_fade: f32,
    pub veil_head_fade: f32,
    pub veil_edge_fade: f32,
    pub veil_graze: f32,
    pub veil_graze_floor: f32,
    pub veil_soft_fade: f32,
    pub veil_opacity: f32,
    pub veil_glow: f32,
    pub veil_tint_spread: f32,
    pub ray_scale: f32,
    pub ray_speed: f32,
    pub ray_sharp: f32,
    pub band_scale: f32,
    pub band_speed: f32,
    pub hem: f32,
    pub color_a: Vec3,
    pub color_b: Vec3,
    pub color_c: Vec3,
    pub color_hem: Vec3,
    pub color_body: Vec3,
    pub wash_spread: f32,
    pub wash_fade: f32,
    pub wash_wet: f32,
    pub wash_dark: f32,
    pub wash_sheen: f32,
    pub wash_sheen_rough: f32,
    pub wash_sheen_speed: f32,
    pub wash_fresnel: f32,
    pub wash_pool: f32,
    pub wash_pool_width: f32,
    pub wash_pool_length: f32,
    pub wash_pool_soft: f32,
    pub wash_opacity: f32,
    pub color_wash: Vec3,
    pub color_pool: Vec3,
    pub color_ring: Vec3,
    pub drift_rate: f32,
    pub drift_size: f32,
    pub drift_speed: f32,
    pub drift_lifetime: f32,
    pub drift_rise: f32,
    pub drift_turbulence: f32,
    pub drift_spread: f32,
    pub drift_ceiling: f32,
    pub color_drift_a: Vec3,
    pub color_drift_b: Vec3,
    pub color_drift_c: Vec3,
    pub color_drift_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_height: f32,
    pub light_sway: f32,
    pub light_sway_speed: f32,
}

impl SpellSettings for Aurora {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.veil_layout.read(t, "veilLayout");
        self.veil_count.read(t, "veilCount");
        self.veil_spacing.read(t, "veilSpacing");
        self.veil_spread.read(t, "veilSpread");
        self.veil_scatter.read(t, "veilScatter");
        self.veil_rise_spread.read(t, "veilRiseSpread");
        self.veil_width.read(t, "veilWidth");
        self.veil_width_jitter.read(t, "veilWidthJitter");
        self.veil_height.read(t, "veilHeight");
        self.veil_height_jitter.read(t, "veilHeightJitter");
        self.veil_base.read(t, "veilBase");
        self.veil_taper.read(t, "veilTaper");
        self.veil_lean.read(t, "veilLean");
        self.veil_lean_jitter.read(t, "veilLeanJitter");
        self.fade_lift.read(t, "fadeLift");
        self.ripple_amp.read(t, "rippleAmp");
        self.ripple_length.read(t, "rippleLength");
        self.ripple_speed.read(t, "rippleSpeed");
        self.ripple_curve.read(t, "rippleCurve");
        self.fold_amp.read(t, "foldAmp");
        self.fold_length.read(t, "foldLength");
        self.fold_speed.read(t, "foldSpeed");
        self.ripple_noise.read(t, "rippleNoise");
        self.ripple_noise_scale.read(t, "rippleNoiseScale");
        self.ripple_noise_speed.read(t, "rippleNoiseSpeed");
        self.phase_spread.read(t, "phaseSpread");
        self.alpha_base.read(t, "alphaBase");
        self.alpha_top.read(t, "alphaTop");
        self.alpha_curve.read(t, "alphaCurve");
        self.emission_base.read(t, "emissionBase");
        self.emission_top.read(t, "emissionTop");
        self.emission_curve.read(t, "emissionCurve");
        self.veil_body.read(t, "veilBody");
        self.veil_foot_fade.read(t, "veilFootFade");
        self.veil_head_fade.read(t, "veilHeadFade");
        self.veil_edge_fade.read(t, "veilEdgeFade");
        self.veil_graze.read(t, "veilGraze");
        self.veil_graze_floor.read(t, "veilGrazeFloor");
        self.veil_soft_fade.read(t, "veilSoftFade");
        self.veil_opacity.read(t, "veilOpacity");
        self.veil_glow.read(t, "veilGlow");
        self.veil_tint_spread.read(t, "veilTintSpread");
        self.ray_scale.read(t, "rayScale");
        self.ray_speed.read(t, "raySpeed");
        self.ray_sharp.read(t, "raySharp");
        self.band_scale.read(t, "bandScale");
        self.band_speed.read(t, "bandSpeed");
        self.hem.read(t, "hem");
        self.color_a.read(t, "colorA");
        self.color_b.read(t, "colorB");
        self.color_c.read(t, "colorC");
        self.color_hem.read(t, "colorHem");
        self.color_body.read(t, "colorBody");
        self.wash_spread.read(t, "washSpread");
        self.wash_fade.read(t, "washFade");
        self.wash_wet.read(t, "washWet");
        self.wash_dark.read(t, "washDark");
        self.wash_sheen.read(t, "washSheen");
        self.wash_sheen_rough.read(t, "washSheenRough");
        self.wash_sheen_speed.read(t, "washSheenSpeed");
        self.wash_fresnel.read(t, "washFresnel");
        self.wash_pool.read(t, "washPool");
        self.wash_pool_width.read(t, "washPoolWidth");
        self.wash_pool_length.read(t, "washPoolLength");
        self.wash_pool_soft.read(t, "washPoolSoft");
        self.wash_opacity.read(t, "washOpacity");
        self.color_wash.read(t, "colorWash");
        self.color_pool.read(t, "colorPool");
        self.color_ring.read(t, "colorRing");
        self.drift_rate.read(t, "driftRate");
        self.drift_size.read(t, "driftSize");
        self.drift_speed.read(t, "driftSpeed");
        self.drift_lifetime.read(t, "driftLifetime");
        self.drift_rise.read(t, "driftRise");
        self.drift_turbulence.read(t, "driftTurbulence");
        self.drift_spread.read(t, "driftSpread");
        self.drift_ceiling.read(t, "driftCeiling");
        self.color_drift_a.read(t, "colorDriftA");
        self.color_drift_b.read(t, "colorDriftB");
        self.color_drift_c.read(t, "colorDriftC");
        self.color_drift_d.read(t, "colorDriftD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_height.read(t, "lightHeight");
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
