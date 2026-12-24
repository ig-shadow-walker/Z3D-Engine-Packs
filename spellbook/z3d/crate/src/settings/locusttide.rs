//! Locust Tide's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `locusttide.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Locusttide {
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
    pub locusts: f32,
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
    pub color_locust_a: Vec3,
    pub color_locust_b: Vec3,
    pub color_locust_c: Vec3,
    pub color_locust_d: Vec3,
    pub tint: f32,
    pub tint_jitter: f32,
    pub tint_along: f32,
    pub opacity: f32,
    pub glow: f32,
    pub soft_fade: f32,
    pub close_at: f32,
    pub fist_at: f32,
    pub wall_at: f32,
    pub spear_at: f32,
    pub morph_curve: f32,
    pub condense_max: f32,
    pub shape_forward: f32,
    pub shape_side: f32,
    pub shape_spin: f32,
    pub shape_fill: f32,
    pub shape_steps: f32,
    pub shape_slack: f32,
    pub shape_rough: f32,
    pub fist_width: f32,
    pub fist_height: f32,
    pub fist_depth: f32,
    pub fist_up: f32,
    pub wall_width: f32,
    pub wall_height: f32,
    pub wall_depth: f32,
    pub wall_up: f32,
    pub spear_width: f32,
    pub spear_height: f32,
    pub spear_depth: f32,
    pub spear_up: f32,
    pub hold_time: f32,
    pub disperse_time: f32,
    pub disperse_spacing: f32,
    pub disperse_wander: f32,
    pub disperse_churn: f32,
    pub disperse_lag: f32,
    pub vanish_delay: f32,
    pub vanish_time: f32,
    pub wave_amp: f32,
    pub wave_length: f32,
    pub wave_speed: f32,
    pub wave_along: f32,
    pub bite_reach: f32,
    pub bite_gain: f32,
    pub rut_samples: f32,
    pub rut_width: f32,
    pub rut_depth: f32,
    pub rut_sharp: f32,
    pub rut_cell: f32,
    pub rut_bite_depth: f32,
    pub rut_spoil: f32,
    pub rut_spoil_width: f32,
    pub rut_sample_blend: f32,
    pub rut_edge: f32,
    pub rut_ragged: f32,
    pub rut_ragged_scale: f32,
    pub rut_warp: f32,
    pub rut_relief: f32,
    pub rut_normal_step: f32,
    pub rut_ambient: f32,
    pub rut_wrap: f32,
    pub rut_specular: f32,
    pub rut_gloss: f32,
    pub rut_parallax: f32,
    pub rut_emissive: f32,
    pub rut_opacity: f32,
    pub rut_depth_fade: f32,
    pub rut_height: f32,
    pub rut_hold: f32,
    pub rut_fade_time: f32,
    pub color_rut_base: Vec3,
    pub color_rut_edge: Vec3,
    pub color_rut_glow: Vec3,
    pub color_rut_deep: Vec3,
    pub chaff_rate: f32,
    pub chaff_size: f32,
    pub chaff_speed: f32,
    pub chaff_spread: f32,
    pub chaff_lifetime: f32,
    pub chaff_gravity: f32,
    pub chaff_spin: f32,
    pub color_chaff_a: Vec3,
    pub color_chaff_b: Vec3,
    pub color_chaff_c: Vec3,
    pub color_chaff_d: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_opacity: f32,
    pub dust_turbulence: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub glint_rate: f32,
    pub glint_size: f32,
    pub glint_speed: f32,
    pub glint_lifetime: f32,
    pub glint_rise: f32,
    pub glint_turbulence: f32,
    pub glint_glow: f32,
    pub color_glint_a: Vec3,
    pub color_glint_b: Vec3,
    pub color_glint_c: Vec3,
    pub color_glint_d: Vec3,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub cast_glints: f32,
    pub color_muzzle_a: Vec3,
    pub color_muzzle_b: Vec3,
    pub color_muzzle_c: Vec3,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_chaff: f32,
    pub burst_glints: f32,
    pub shock_radius: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub color_flash: Vec3,
    pub light_color: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
}

impl SpellSettings for Locusttide {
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
        self.locusts.read(t, "locusts");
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
        self.color_locust_a.read(t, "colorLocustA");
        self.color_locust_b.read(t, "colorLocustB");
        self.color_locust_c.read(t, "colorLocustC");
        self.color_locust_d.read(t, "colorLocustD");
        self.tint.read(t, "tint");
        self.tint_jitter.read(t, "tintJitter");
        self.tint_along.read(t, "tintAlong");
        self.opacity.read(t, "opacity");
        self.glow.read(t, "glow");
        self.soft_fade.read(t, "softFade");
        self.close_at.read(t, "closeAt");
        self.fist_at.read(t, "fistAt");
        self.wall_at.read(t, "wallAt");
        self.spear_at.read(t, "spearAt");
        self.morph_curve.read(t, "morphCurve");
        self.condense_max.read(t, "condenseMax");
        self.shape_forward.read(t, "shapeForward");
        self.shape_side.read(t, "shapeSide");
        self.shape_spin.read(t, "shapeSpin");
        self.shape_fill.read(t, "shapeFill");
        self.shape_steps.read(t, "shapeSteps");
        self.shape_slack.read(t, "shapeSlack");
        self.shape_rough.read(t, "shapeRough");
        self.fist_width.read(t, "fistWidth");
        self.fist_height.read(t, "fistHeight");
        self.fist_depth.read(t, "fistDepth");
        self.fist_up.read(t, "fistUp");
        self.wall_width.read(t, "wallWidth");
        self.wall_height.read(t, "wallHeight");
        self.wall_depth.read(t, "wallDepth");
        self.wall_up.read(t, "wallUp");
        self.spear_width.read(t, "spearWidth");
        self.spear_height.read(t, "spearHeight");
        self.spear_depth.read(t, "spearDepth");
        self.spear_up.read(t, "spearUp");
        self.hold_time.read(t, "holdTime");
        self.disperse_time.read(t, "disperseTime");
        self.disperse_spacing.read(t, "disperseSpacing");
        self.disperse_wander.read(t, "disperseWander");
        self.disperse_churn.read(t, "disperseChurn");
        self.disperse_lag.read(t, "disperseLag");
        self.vanish_delay.read(t, "vanishDelay");
        self.vanish_time.read(t, "vanishTime");
        self.wave_amp.read(t, "waveAmp");
        self.wave_length.read(t, "waveLength");
        self.wave_speed.read(t, "waveSpeed");
        self.wave_along.read(t, "waveAlong");
        self.bite_reach.read(t, "biteReach");
        self.bite_gain.read(t, "biteGain");
        self.rut_samples.read(t, "rutSamples");
        self.rut_width.read(t, "rutWidth");
        self.rut_depth.read(t, "rutDepth");
        self.rut_sharp.read(t, "rutSharp");
        self.rut_cell.read(t, "rutCell");
        self.rut_bite_depth.read(t, "rutBiteDepth");
        self.rut_spoil.read(t, "rutSpoil");
        self.rut_spoil_width.read(t, "rutSpoilWidth");
        self.rut_sample_blend.read(t, "rutSampleBlend");
        self.rut_edge.read(t, "rutEdge");
        self.rut_ragged.read(t, "rutRagged");
        self.rut_ragged_scale.read(t, "rutRaggedScale");
        self.rut_warp.read(t, "rutWarp");
        self.rut_relief.read(t, "rutRelief");
        self.rut_normal_step.read(t, "rutNormalStep");
        self.rut_ambient.read(t, "rutAmbient");
        self.rut_wrap.read(t, "rutWrap");
        self.rut_specular.read(t, "rutSpecular");
        self.rut_gloss.read(t, "rutGloss");
        self.rut_parallax.read(t, "rutParallax");
        self.rut_emissive.read(t, "rutEmissive");
        self.rut_opacity.read(t, "rutOpacity");
        self.rut_depth_fade.read(t, "rutDepthFade");
        self.rut_height.read(t, "rutHeight");
        self.rut_hold.read(t, "rutHold");
        self.rut_fade_time.read(t, "rutFadeTime");
        self.color_rut_base.read(t, "colorRutBase");
        self.color_rut_edge.read(t, "colorRutEdge");
        self.color_rut_glow.read(t, "colorRutGlow");
        self.color_rut_deep.read(t, "colorRutDeep");
        self.chaff_rate.read(t, "chaffRate");
        self.chaff_size.read(t, "chaffSize");
        self.chaff_speed.read(t, "chaffSpeed");
        self.chaff_spread.read(t, "chaffSpread");
        self.chaff_lifetime.read(t, "chaffLifetime");
        self.chaff_gravity.read(t, "chaffGravity");
        self.chaff_spin.read(t, "chaffSpin");
        self.color_chaff_a.read(t, "colorChaffA");
        self.color_chaff_b.read(t, "colorChaffB");
        self.color_chaff_c.read(t, "colorChaffC");
        self.color_chaff_d.read(t, "colorChaffD");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.glint_rate.read(t, "glintRate");
        self.glint_size.read(t, "glintSize");
        self.glint_speed.read(t, "glintSpeed");
        self.glint_lifetime.read(t, "glintLifetime");
        self.glint_rise.read(t, "glintRise");
        self.glint_turbulence.read(t, "glintTurbulence");
        self.glint_glow.read(t, "glintGlow");
        self.color_glint_a.read(t, "colorGlintA");
        self.color_glint_b.read(t, "colorGlintB");
        self.color_glint_c.read(t, "colorGlintC");
        self.color_glint_d.read(t, "colorGlintD");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.cast_glints.read(t, "castGlints");
        self.color_muzzle_a.read(t, "colorMuzzleA");
        self.color_muzzle_b.read(t, "colorMuzzleB");
        self.color_muzzle_c.read(t, "colorMuzzleC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_chaff.read(t, "burstChaff");
        self.burst_glints.read(t, "burstGlints");
        self.shock_radius.read(t, "shockRadius");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.color_flash.read(t, "colorFlash");
        self.light_color.read(t, "lightColor");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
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
