//! Emberflight's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `emberflock.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Emberflock {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub hand_height: f32,
    pub end_height: f32,
    pub lead_rise: f32,
    pub birds: f32,
    pub lattice_x: f32,
    pub lattice_y: f32,
    pub lattice_z: f32,
    pub spacing_side: f32,
    pub spacing_up: f32,
    pub lag: f32,
    pub jitter: f32,
    pub churn: f32,
    pub breathe: f32,
    pub breathe_rate: f32,
    pub wander: f32,
    pub wander_scale: f32,
    pub wander_speed: f32,
    pub gather: f32,
    pub size: f32,
    pub aspect: f32,
    pub size_jitter: f32,
    pub sweep: f32,
    pub dihedral: f32,
    pub wing_curl: f32,
    pub flap_rate: f32,
    pub bank: f32,
    pub bank_max: f32,
    pub billboard: f32,
    pub edge_stretch: f32,
    pub edge_gain: f32,
    pub lit: f32,
    pub reveal_time: f32,
    pub reveal_spread: f32,
    pub color_bird_a: Vec3,
    pub color_bird_b: Vec3,
    pub color_bird_c: Vec3,
    pub color_bird_d: Vec3,
    pub tint: f32,
    pub tint_jitter: f32,
    pub tint_along: f32,
    pub opacity: f32,
    pub glow: f32,
    pub soft_fade: f32,
    pub trail_span: f32,
    pub trail_width: f32,
    pub trail_taper: f32,
    pub trail_lift: f32,
    pub trail_sag: f32,
    pub trail_wobble: f32,
    pub trail_wobble_scale: f32,
    pub trail_wobble_speed: f32,
    pub trail_core: f32,
    pub trail_head_bias: f32,
    pub trail_opacity: f32,
    pub trail_glow: f32,
    pub trail_soft_fade: f32,
    pub trail_tint: f32,
    pub trail_tint_along: f32,
    pub trail_tint_jitter: f32,
    pub trail_persist: f32,
    pub trail_fade_time: f32,
    pub color_trail_a: Vec3,
    pub color_trail_b: Vec3,
    pub color_trail_c: Vec3,
    pub color_trail_d: Vec3,
    pub collapse_time: f32,
    pub collapse_tighten: f32,
    pub column_time: f32,
    pub column_height: f32,
    pub column_radius: f32,
    pub column_spacing: f32,
    pub column_lag: f32,
    pub column_churn: f32,
    pub column_trail_span: f32,
    pub bird_fade: f32,
    pub ember_rate: f32,
    pub ember_size: f32,
    pub ember_speed: f32,
    pub ember_lifetime: f32,
    pub ember_rise: f32,
    pub ember_turbulence: f32,
    pub color_ember_a: Vec3,
    pub color_ember_b: Vec3,
    pub color_ember_c: Vec3,
    pub color_ember_d: Vec3,
    pub spark_rate: f32,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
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
    pub scorch_rate: f32,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub color_scorch: Vec3,
    pub color_char_ember: Vec3,
    pub gather_sparks: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_sparks: f32,
    pub burst_embers: f32,
    pub column_embers: f32,
    pub column_speed: f32,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
}

impl SpellSettings for Emberflock {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.hand_height.read(t, "handHeight");
        self.end_height.read(t, "endHeight");
        self.lead_rise.read(t, "leadRise");
        self.birds.read(t, "birds");
        self.lattice_x.read(t, "latticeX");
        self.lattice_y.read(t, "latticeY");
        self.lattice_z.read(t, "latticeZ");
        self.spacing_side.read(t, "spacingSide");
        self.spacing_up.read(t, "spacingUp");
        self.lag.read(t, "lag");
        self.jitter.read(t, "jitter");
        self.churn.read(t, "churn");
        self.breathe.read(t, "breathe");
        self.breathe_rate.read(t, "breatheRate");
        self.wander.read(t, "wander");
        self.wander_scale.read(t, "wanderScale");
        self.wander_speed.read(t, "wanderSpeed");
        self.gather.read(t, "gather");
        self.size.read(t, "size");
        self.aspect.read(t, "aspect");
        self.size_jitter.read(t, "sizeJitter");
        self.sweep.read(t, "sweep");
        self.dihedral.read(t, "dihedral");
        self.wing_curl.read(t, "wingCurl");
        self.flap_rate.read(t, "flapRate");
        self.bank.read(t, "bank");
        self.bank_max.read(t, "bankMax");
        self.billboard.read(t, "billboard");
        self.edge_stretch.read(t, "edgeStretch");
        self.edge_gain.read(t, "edgeGain");
        self.lit.read(t, "lit");
        self.reveal_time.read(t, "revealTime");
        self.reveal_spread.read(t, "revealSpread");
        self.color_bird_a.read(t, "colorBirdA");
        self.color_bird_b.read(t, "colorBirdB");
        self.color_bird_c.read(t, "colorBirdC");
        self.color_bird_d.read(t, "colorBirdD");
        self.tint.read(t, "tint");
        self.tint_jitter.read(t, "tintJitter");
        self.tint_along.read(t, "tintAlong");
        self.opacity.read(t, "opacity");
        self.glow.read(t, "glow");
        self.soft_fade.read(t, "softFade");
        self.trail_span.read(t, "trailSpan");
        self.trail_width.read(t, "trailWidth");
        self.trail_taper.read(t, "trailTaper");
        self.trail_lift.read(t, "trailLift");
        self.trail_sag.read(t, "trailSag");
        self.trail_wobble.read(t, "trailWobble");
        self.trail_wobble_scale.read(t, "trailWobbleScale");
        self.trail_wobble_speed.read(t, "trailWobbleSpeed");
        self.trail_core.read(t, "trailCore");
        self.trail_head_bias.read(t, "trailHeadBias");
        self.trail_opacity.read(t, "trailOpacity");
        self.trail_glow.read(t, "trailGlow");
        self.trail_soft_fade.read(t, "trailSoftFade");
        self.trail_tint.read(t, "trailTint");
        self.trail_tint_along.read(t, "trailTintAlong");
        self.trail_tint_jitter.read(t, "trailTintJitter");
        self.trail_persist.read(t, "trailPersist");
        self.trail_fade_time.read(t, "trailFadeTime");
        self.color_trail_a.read(t, "colorTrailA");
        self.color_trail_b.read(t, "colorTrailB");
        self.color_trail_c.read(t, "colorTrailC");
        self.color_trail_d.read(t, "colorTrailD");
        self.collapse_time.read(t, "collapseTime");
        self.collapse_tighten.read(t, "collapseTighten");
        self.column_time.read(t, "columnTime");
        self.column_height.read(t, "columnHeight");
        self.column_radius.read(t, "columnRadius");
        self.column_spacing.read(t, "columnSpacing");
        self.column_lag.read(t, "columnLag");
        self.column_churn.read(t, "columnChurn");
        self.column_trail_span.read(t, "columnTrailSpan");
        self.bird_fade.read(t, "birdFade");
        self.ember_rate.read(t, "emberRate");
        self.ember_size.read(t, "emberSize");
        self.ember_speed.read(t, "emberSpeed");
        self.ember_lifetime.read(t, "emberLifetime");
        self.ember_rise.read(t, "emberRise");
        self.ember_turbulence.read(t, "emberTurbulence");
        self.color_ember_a.read(t, "colorEmberA");
        self.color_ember_b.read(t, "colorEmberB");
        self.color_ember_c.read(t, "colorEmberC");
        self.color_ember_d.read(t, "colorEmberD");
        self.spark_rate.read(t, "sparkRate");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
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
        self.scorch_rate.read(t, "scorchRate");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.color_scorch.read(t, "colorScorch");
        self.color_char_ember.read(t, "colorCharEmber");
        self.gather_sparks.read(t, "gatherSparks");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_sparks.read(t, "burstSparks");
        self.burst_embers.read(t, "burstEmbers");
        self.column_embers.read(t, "columnEmbers");
        self.column_speed.read(t, "columnSpeed");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_flash.read(t, "colorFlash");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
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
