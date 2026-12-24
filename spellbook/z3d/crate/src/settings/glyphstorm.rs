//! Glyphstorm's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `glyphstorm.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Glyphstorm {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub settle_time: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub hand_height: f32,
    pub flight_height: f32,
    pub lead_rise: f32,
    pub cards: f32,
    pub lattice_x: f32,
    pub lattice_y: f32,
    pub lattice_z: f32,
    pub spacing_side: f32,
    pub spacing_up: f32,
    pub lag: f32,
    pub form_jitter: f32,
    pub churn: f32,
    pub breathe: f32,
    pub breathe_rate: f32,
    pub wander: f32,
    pub wander_scale: f32,
    pub wander_speed: f32,
    pub gather_tight: f32,
    pub gather_storm: f32,
    pub gather_ramp: f32,
    pub reveal_ramp: f32,
    pub reveal_spread: f32,
    pub card_size: f32,
    pub card_aspect: f32,
    pub card_size_jitter: f32,
    pub billboard: f32,
    pub edge_stretch: f32,
    pub edge_gain: f32,
    pub bank: f32,
    pub bank_max: f32,
    pub dihedral: f32,
    pub flap_rate: f32,
    pub curl: f32,
    pub glyph_weight: f32,
    pub glyph_strokes: f32,
    pub card_frame: f32,
    pub card_lit: f32,
    pub tint: f32,
    pub tint_jitter: f32,
    pub tint_along: f32,
    pub card_opacity: f32,
    pub card_glow: f32,
    pub card_soft: f32,
    pub color_card_a: Vec3,
    pub color_card_b: Vec3,
    pub color_card_c: Vec3,
    pub color_card_d: Vec3,
    pub settle_height: f32,
    pub settle_spacing: f32,
    pub settle_churn: f32,
    pub settle_gather: f32,
    pub settle_dim: f32,
    pub burn_radius: f32,
    pub burn_grow: f32,
    pub burn_lead: f32,
    pub burn_height: f32,
    pub burn_cell: f32,
    pub burn_cell_jitter: f32,
    pub burn_seam: f32,
    pub burn_thickness: f32,
    pub burn_lift: f32,
    pub burn_depth: f32,
    pub burn_speed: f32,
    pub burn_edge: f32,
    pub burn_ragged: f32,
    pub burn_ragged_scale: f32,
    pub burn_warp: f32,
    pub burn_relief: f32,
    pub burn_normal_step: f32,
    pub burn_ambient: f32,
    pub burn_wrap: f32,
    pub burn_specular: f32,
    pub burn_gloss: f32,
    pub burn_parallax: f32,
    pub burn_emissive: f32,
    pub burn_opacity: f32,
    pub burn_depth_fade: f32,
    pub color_burn_base: Vec3,
    pub color_burn_edge: Vec3,
    pub color_burn_glow: Vec3,
    pub color_burn_deep: Vec3,
    pub ink_rate: f32,
    pub ink_size: f32,
    pub ink_speed: f32,
    pub ink_lifetime: f32,
    pub ink_rise: f32,
    pub ink_turbulence: f32,
    pub color_ink_a: Vec3,
    pub color_ink_b: Vec3,
    pub color_ink_c: Vec3,
    pub color_ink_d: Vec3,
    pub spark_rate: f32,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub spark_burst: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_settle: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_muzzle_a: Vec3,
    pub color_muzzle_b: Vec3,
    pub color_muzzle_c: Vec3,
    pub color_cast_flash: Vec3,
    pub settle_flash: f32,
    pub color_settle_flash: Vec3,
    pub settle_shake: f32,
    pub settle_shake_duration: f32,
    pub rumble: f32,
}

impl SpellSettings for Glyphstorm {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.settle_time.read(t, "settleTime");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.hand_height.read(t, "handHeight");
        self.flight_height.read(t, "flightHeight");
        self.lead_rise.read(t, "leadRise");
        self.cards.read(t, "cards");
        self.lattice_x.read(t, "latticeX");
        self.lattice_y.read(t, "latticeY");
        self.lattice_z.read(t, "latticeZ");
        self.spacing_side.read(t, "spacingSide");
        self.spacing_up.read(t, "spacingUp");
        self.lag.read(t, "lag");
        self.form_jitter.read(t, "formJitter");
        self.churn.read(t, "churn");
        self.breathe.read(t, "breathe");
        self.breathe_rate.read(t, "breatheRate");
        self.wander.read(t, "wander");
        self.wander_scale.read(t, "wanderScale");
        self.wander_speed.read(t, "wanderSpeed");
        self.gather_tight.read(t, "gatherTight");
        self.gather_storm.read(t, "gatherStorm");
        self.gather_ramp.read(t, "gatherRamp");
        self.reveal_ramp.read(t, "revealRamp");
        self.reveal_spread.read(t, "revealSpread");
        self.card_size.read(t, "cardSize");
        self.card_aspect.read(t, "cardAspect");
        self.card_size_jitter.read(t, "cardSizeJitter");
        self.billboard.read(t, "billboard");
        self.edge_stretch.read(t, "edgeStretch");
        self.edge_gain.read(t, "edgeGain");
        self.bank.read(t, "bank");
        self.bank_max.read(t, "bankMax");
        self.dihedral.read(t, "dihedral");
        self.flap_rate.read(t, "flapRate");
        self.curl.read(t, "curl");
        self.glyph_weight.read(t, "glyphWeight");
        self.glyph_strokes.read(t, "glyphStrokes");
        self.card_frame.read(t, "cardFrame");
        self.card_lit.read(t, "cardLit");
        self.tint.read(t, "tint");
        self.tint_jitter.read(t, "tintJitter");
        self.tint_along.read(t, "tintAlong");
        self.card_opacity.read(t, "cardOpacity");
        self.card_glow.read(t, "cardGlow");
        self.card_soft.read(t, "cardSoft");
        self.color_card_a.read(t, "colorCardA");
        self.color_card_b.read(t, "colorCardB");
        self.color_card_c.read(t, "colorCardC");
        self.color_card_d.read(t, "colorCardD");
        self.settle_height.read(t, "settleHeight");
        self.settle_spacing.read(t, "settleSpacing");
        self.settle_churn.read(t, "settleChurn");
        self.settle_gather.read(t, "settleGather");
        self.settle_dim.read(t, "settleDim");
        self.burn_radius.read(t, "burnRadius");
        self.burn_grow.read(t, "burnGrow");
        self.burn_lead.read(t, "burnLead");
        self.burn_height.read(t, "burnHeight");
        self.burn_cell.read(t, "burnCell");
        self.burn_cell_jitter.read(t, "burnCellJitter");
        self.burn_seam.read(t, "burnSeam");
        self.burn_thickness.read(t, "burnThickness");
        self.burn_lift.read(t, "burnLift");
        self.burn_depth.read(t, "burnDepth");
        self.burn_speed.read(t, "burnSpeed");
        self.burn_edge.read(t, "burnEdge");
        self.burn_ragged.read(t, "burnRagged");
        self.burn_ragged_scale.read(t, "burnRaggedScale");
        self.burn_warp.read(t, "burnWarp");
        self.burn_relief.read(t, "burnRelief");
        self.burn_normal_step.read(t, "burnNormalStep");
        self.burn_ambient.read(t, "burnAmbient");
        self.burn_wrap.read(t, "burnWrap");
        self.burn_specular.read(t, "burnSpecular");
        self.burn_gloss.read(t, "burnGloss");
        self.burn_parallax.read(t, "burnParallax");
        self.burn_emissive.read(t, "burnEmissive");
        self.burn_opacity.read(t, "burnOpacity");
        self.burn_depth_fade.read(t, "burnDepthFade");
        self.color_burn_base.read(t, "colorBurnBase");
        self.color_burn_edge.read(t, "colorBurnEdge");
        self.color_burn_glow.read(t, "colorBurnGlow");
        self.color_burn_deep.read(t, "colorBurnDeep");
        self.ink_rate.read(t, "inkRate");
        self.ink_size.read(t, "inkSize");
        self.ink_speed.read(t, "inkSpeed");
        self.ink_lifetime.read(t, "inkLifetime");
        self.ink_rise.read(t, "inkRise");
        self.ink_turbulence.read(t, "inkTurbulence");
        self.color_ink_a.read(t, "colorInkA");
        self.color_ink_b.read(t, "colorInkB");
        self.color_ink_c.read(t, "colorInkC");
        self.color_ink_d.read(t, "colorInkD");
        self.spark_rate.read(t, "sparkRate");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.spark_burst.read(t, "sparkBurst");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_settle.read(t, "lightSettle");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_muzzle_a.read(t, "colorMuzzleA");
        self.color_muzzle_b.read(t, "colorMuzzleB");
        self.color_muzzle_c.read(t, "colorMuzzleC");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.settle_flash.read(t, "settleFlash");
        self.color_settle_flash.read(t, "colorSettleFlash");
        self.settle_shake.read(t, "settleShake");
        self.settle_shake_duration.read(t, "settleShakeDuration");
        self.rumble.read(t, "rumble");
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
