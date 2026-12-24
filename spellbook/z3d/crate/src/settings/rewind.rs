//! Rewind's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `rewind.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Rewind {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub forward_rate: f32,
    pub turn_at: f32,
    pub hold_time: f32,
    pub back_rate: f32,
    pub reach_back: f32,
    pub settle_time: f32,
    pub field_radius: f32,
    pub field_along: f32,
    pub field_height: f32,
    pub field_core: f32,
    pub field_strength: f32,
    pub rut_time: f32,
    pub rut_width: f32,
    pub rut_depth: f32,
    pub rut_height: f32,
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
    pub rut_sharp: f32,
    pub rut_chatter: f32,
    pub rut_chatter_depth: f32,
    pub rut_spoil: f32,
    pub rut_spoil_width: f32,
    pub rut_drift: f32,
    pub rut_emissive: f32,
    pub rut_opacity: f32,
    pub rut_depth_fade: f32,
    pub color_rut_base: Vec3,
    pub color_rut_edge: Vec3,
    pub color_rut_churn: Vec3,
    pub color_rut_deep: Vec3,
    pub break_at: f32,
    pub break_gap: f32,
    pub break_shards: f32,
    pub shard_size: f32,
    pub shard_size_jitter: f32,
    pub shard_scatter: f32,
    pub shard_height: f32,
    pub shard_speed: f32,
    pub shard_speed_jitter: f32,
    pub shard_spread: f32,
    pub shard_up: f32,
    pub shard_gravity: f32,
    pub shard_drag: f32,
    pub shard_spin: f32,
    pub shard_spin_jitter: f32,
    pub shard_shrink: f32,
    pub shard_shrink_power: f32,
    pub shard_floor: f32,
    pub shard_floor_spin: f32,
    pub shard_life: f32,
    pub shard_opacity: f32,
    pub shard_glow: f32,
    pub shard_rim: f32,
    pub shard_rim_power: f32,
    pub shard_shade: f32,
    pub shard_ambient: f32,
    pub shard_fade_start: f32,
    pub shard_soft: f32,
    pub shard_scene_mix: f32,
    pub shard_refract: f32,
    pub shard_saturation: f32,
    pub color_shard_a: Vec3,
    pub color_shard_b: Vec3,
    pub color_shard_edge: Vec3,
    pub color_shard_scene: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_life: f32,
    pub dust_rise: f32,
    pub dust_spread: f32,
    pub dust_opacity: f32,
    pub dust_turbulence: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub grit_rate: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_life: f32,
    pub grit_gravity: f32,
    pub grit_spread: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub turn_burst_size: f32,
    pub turn_burst_intensity: f32,
    pub turn_flash: f32,
    pub turn_shake: f32,
    pub shake_duration: f32,
    pub color_turn_a: Vec3,
    pub color_turn_b: Vec3,
    pub color_turn_c: Vec3,
    pub color_turn_flash: Vec3,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_sag: f32,
}

impl SpellSettings for Rewind {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.forward_rate.read(t, "forwardRate");
        self.turn_at.read(t, "turnAt");
        self.hold_time.read(t, "holdTime");
        self.back_rate.read(t, "backRate");
        self.reach_back.read(t, "reachBack");
        self.settle_time.read(t, "settleTime");
        self.field_radius.read(t, "fieldRadius");
        self.field_along.read(t, "fieldAlong");
        self.field_height.read(t, "fieldHeight");
        self.field_core.read(t, "fieldCore");
        self.field_strength.read(t, "fieldStrength");
        self.rut_time.read(t, "rutTime");
        self.rut_width.read(t, "rutWidth");
        self.rut_depth.read(t, "rutDepth");
        self.rut_height.read(t, "rutHeight");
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
        self.rut_sharp.read(t, "rutSharp");
        self.rut_chatter.read(t, "rutChatter");
        self.rut_chatter_depth.read(t, "rutChatterDepth");
        self.rut_spoil.read(t, "rutSpoil");
        self.rut_spoil_width.read(t, "rutSpoilWidth");
        self.rut_drift.read(t, "rutDrift");
        self.rut_emissive.read(t, "rutEmissive");
        self.rut_opacity.read(t, "rutOpacity");
        self.rut_depth_fade.read(t, "rutDepthFade");
        self.color_rut_base.read(t, "colorRutBase");
        self.color_rut_edge.read(t, "colorRutEdge");
        self.color_rut_churn.read(t, "colorRutChurn");
        self.color_rut_deep.read(t, "colorRutDeep");
        self.break_at.read(t, "breakAt");
        self.break_gap.read(t, "breakGap");
        self.break_shards.read(t, "breakShards");
        self.shard_size.read(t, "shardSize");
        self.shard_size_jitter.read(t, "shardSizeJitter");
        self.shard_scatter.read(t, "shardScatter");
        self.shard_height.read(t, "shardHeight");
        self.shard_speed.read(t, "shardSpeed");
        self.shard_speed_jitter.read(t, "shardSpeedJitter");
        self.shard_spread.read(t, "shardSpread");
        self.shard_up.read(t, "shardUp");
        self.shard_gravity.read(t, "shardGravity");
        self.shard_drag.read(t, "shardDrag");
        self.shard_spin.read(t, "shardSpin");
        self.shard_spin_jitter.read(t, "shardSpinJitter");
        self.shard_shrink.read(t, "shardShrink");
        self.shard_shrink_power.read(t, "shardShrinkPower");
        self.shard_floor.read(t, "shardFloor");
        self.shard_floor_spin.read(t, "shardFloorSpin");
        self.shard_life.read(t, "shardLife");
        self.shard_opacity.read(t, "shardOpacity");
        self.shard_glow.read(t, "shardGlow");
        self.shard_rim.read(t, "shardRim");
        self.shard_rim_power.read(t, "shardRimPower");
        self.shard_shade.read(t, "shardShade");
        self.shard_ambient.read(t, "shardAmbient");
        self.shard_fade_start.read(t, "shardFadeStart");
        self.shard_soft.read(t, "shardSoft");
        self.shard_scene_mix.read(t, "shardSceneMix");
        self.shard_refract.read(t, "shardRefract");
        self.shard_saturation.read(t, "shardSaturation");
        self.color_shard_a.read(t, "colorShardA");
        self.color_shard_b.read(t, "colorShardB");
        self.color_shard_edge.read(t, "colorShardEdge");
        self.color_shard_scene.read(t, "colorShardScene");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_life.read(t, "dustLife");
        self.dust_rise.read(t, "dustRise");
        self.dust_spread.read(t, "dustSpread");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.grit_rate.read(t, "gritRate");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_life.read(t, "gritLife");
        self.grit_gravity.read(t, "gritGravity");
        self.grit_spread.read(t, "gritSpread");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.turn_burst_size.read(t, "turnBurstSize");
        self.turn_burst_intensity.read(t, "turnBurstIntensity");
        self.turn_flash.read(t, "turnFlash");
        self.turn_shake.read(t, "turnShake");
        self.shake_duration.read(t, "shakeDuration");
        self.color_turn_a.read(t, "colorTurnA");
        self.color_turn_b.read(t, "colorTurnB");
        self.color_turn_c.read(t, "colorTurnC");
        self.color_turn_flash.read(t, "colorTurnFlash");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.rumble.read(t, "rumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_sag.read(t, "lightSag");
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
