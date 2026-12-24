//! Rimewalker's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `rime.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Rime {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub lifetime: f32,
    pub snap_delay: f32,
    pub sublime_time: f32,
    pub plate_count: f32,
    pub cluster_share: f32,
    pub cluster_radius: f32,
    pub width_near: f32,
    pub width: f32,
    pub width_curve: f32,
    pub front_bias: f32,
    pub clumping: f32,
    pub scatter: f32,
    pub lock_stagger: f32,
    pub tilt: f32,
    pub twist: f32,
    pub rise_time: f32,
    pub rise_overshoot: f32,
    pub settle: f32,
    pub spring_rate: f32,
    pub birth_scale: f32,
    pub plate_radius: f32,
    pub plate_radius_far: f32,
    pub radius_curve: f32,
    pub radius_jitter: f32,
    pub plate_height: f32,
    pub plate_height_far: f32,
    pub height_curve: f32,
    pub crown: f32,
    pub crown_power: f32,
    pub facets: f32,
    pub rings: f32,
    pub rim_jitter: f32,
    pub buckle: f32,
    pub thickness: f32,
    pub curl: f32,
    pub curl_time: f32,
    pub curl_delay: f32,
    pub curl_hinge: f32,
    pub curl_spread: f32,
    pub depth_tint: f32,
    pub depth_power: f32,
    pub translucency: f32,
    pub fresnel: f32,
    pub fresnel_power: f32,
    pub lip_glow: f32,
    pub lip_width: f32,
    pub lip_power: f32,
    pub grain: f32,
    pub grain_scale: f32,
    pub glint: f32,
    pub glint_scale: f32,
    pub glint_speed: f32,
    pub glow: f32,
    pub birth_glow: f32,
    pub birth_power: f32,
    pub opacity: f32,
    pub roughness: f32,
    pub env_intensity: f32,
    pub color_sheet: Vec3,
    pub color_deep: Vec3,
    pub color_lip: Vec3,
    pub color_glow: Vec3,
    pub sublime_edge: f32,
    pub sublime_glow: f32,
    pub color_sublime: Vec3,
    pub pool_radius: f32,
    pub pool_grow: f32,
    pub pool_hold: f32,
    pub pool_height: f32,
    pub pool_cell: f32,
    pub pool_cell_jitter: f32,
    pub pool_seam: f32,
    pub pool_thickness: f32,
    pub pool_lift: f32,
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
    pub pool_detail: f32,
    pub pool_emissive: f32,
    pub pool_opacity: f32,
    pub pool_depth_fade: f32,
    pub color_pool_base: Vec3,
    pub color_pool_edge: Vec3,
    pub color_pool_glow: Vec3,
    pub color_pool_deep: Vec3,
    pub shard_count: f32,
    pub shard_spawn_radius: f32,
    pub shard_spawn_height: f32,
    pub shard_size: f32,
    pub shard_size_jitter: f32,
    pub shard_speed: f32,
    pub shard_speed_jitter: f32,
    pub shard_spread: f32,
    pub shard_up_bias: f32,
    pub shard_gravity: f32,
    pub shard_drag: f32,
    pub shard_spin: f32,
    pub shard_spin_jitter: f32,
    pub shard_lifetime: f32,
    pub shard_shrink: f32,
    pub shard_shrink_power: f32,
    pub shard_floor: f32,
    pub shard_floor_spin: f32,
    pub shard_opacity: f32,
    pub shard_glow: f32,
    pub shard_rim: f32,
    pub shard_rim_power: f32,
    pub shard_shade: f32,
    pub shard_ambient: f32,
    pub shard_fade_start: f32,
    pub shard_soft: f32,
    pub color_shard_a: Vec3,
    pub color_shard_b: Vec3,
    pub color_shard_edge: Vec3,
    pub mist_rate: f32,
    pub mist_size: f32,
    pub mist_speed: f32,
    pub mist_lifetime: f32,
    pub mist_opacity: f32,
    pub mist_rise: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub glint_rate: f32,
    pub glint_size: f32,
    pub glint_lifetime: f32,
    pub glint_rise: f32,
    pub glint_turbulence: f32,
    pub color_glint_a: Vec3,
    pub color_glint_b: Vec3,
    pub color_glint_c: Vec3,
    pub color_glint_d: Vec3,
    pub breach_chips: f32,
    pub chip_size: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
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
    pub snap_shake: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
}

impl SpellSettings for Rime {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.lifetime.read(t, "lifetime");
        self.snap_delay.read(t, "snapDelay");
        self.sublime_time.read(t, "sublimeTime");
        self.plate_count.read(t, "plateCount");
        self.cluster_share.read(t, "clusterShare");
        self.cluster_radius.read(t, "clusterRadius");
        self.width_near.read(t, "widthNear");
        self.width.read(t, "width");
        self.width_curve.read(t, "widthCurve");
        self.front_bias.read(t, "frontBias");
        self.clumping.read(t, "clumping");
        self.scatter.read(t, "scatter");
        self.lock_stagger.read(t, "lockStagger");
        self.tilt.read(t, "tilt");
        self.twist.read(t, "twist");
        self.rise_time.read(t, "riseTime");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle.read(t, "settle");
        self.spring_rate.read(t, "springRate");
        self.birth_scale.read(t, "birthScale");
        self.plate_radius.read(t, "plateRadius");
        self.plate_radius_far.read(t, "plateRadiusFar");
        self.radius_curve.read(t, "radiusCurve");
        self.radius_jitter.read(t, "radiusJitter");
        self.plate_height.read(t, "plateHeight");
        self.plate_height_far.read(t, "plateHeightFar");
        self.height_curve.read(t, "heightCurve");
        self.crown.read(t, "crown");
        self.crown_power.read(t, "crownPower");
        self.facets.read(t, "facets");
        self.rings.read(t, "rings");
        self.rim_jitter.read(t, "rimJitter");
        self.buckle.read(t, "buckle");
        self.thickness.read(t, "thickness");
        self.curl.read(t, "curl");
        self.curl_time.read(t, "curlTime");
        self.curl_delay.read(t, "curlDelay");
        self.curl_hinge.read(t, "curlHinge");
        self.curl_spread.read(t, "curlSpread");
        self.depth_tint.read(t, "depthTint");
        self.depth_power.read(t, "depthPower");
        self.translucency.read(t, "translucency");
        self.fresnel.read(t, "fresnel");
        self.fresnel_power.read(t, "fresnelPower");
        self.lip_glow.read(t, "lipGlow");
        self.lip_width.read(t, "lipWidth");
        self.lip_power.read(t, "lipPower");
        self.grain.read(t, "grain");
        self.grain_scale.read(t, "grainScale");
        self.glint.read(t, "glint");
        self.glint_scale.read(t, "glintScale");
        self.glint_speed.read(t, "glintSpeed");
        self.glow.read(t, "glow");
        self.birth_glow.read(t, "birthGlow");
        self.birth_power.read(t, "birthPower");
        self.opacity.read(t, "opacity");
        self.roughness.read(t, "roughness");
        self.env_intensity.read(t, "envIntensity");
        self.color_sheet.read(t, "colorSheet");
        self.color_deep.read(t, "colorDeep");
        self.color_lip.read(t, "colorLip");
        self.color_glow.read(t, "colorGlow");
        self.sublime_edge.read(t, "sublimeEdge");
        self.sublime_glow.read(t, "sublimeGlow");
        self.color_sublime.read(t, "colorSublime");
        self.pool_radius.read(t, "poolRadius");
        self.pool_grow.read(t, "poolGrow");
        self.pool_hold.read(t, "poolHold");
        self.pool_height.read(t, "poolHeight");
        self.pool_cell.read(t, "poolCell");
        self.pool_cell_jitter.read(t, "poolCellJitter");
        self.pool_seam.read(t, "poolSeam");
        self.pool_thickness.read(t, "poolThickness");
        self.pool_lift.read(t, "poolLift");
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
        self.pool_detail.read(t, "poolDetail");
        self.pool_emissive.read(t, "poolEmissive");
        self.pool_opacity.read(t, "poolOpacity");
        self.pool_depth_fade.read(t, "poolDepthFade");
        self.color_pool_base.read(t, "colorPoolBase");
        self.color_pool_edge.read(t, "colorPoolEdge");
        self.color_pool_glow.read(t, "colorPoolGlow");
        self.color_pool_deep.read(t, "colorPoolDeep");
        self.shard_count.read(t, "shardCount");
        self.shard_spawn_radius.read(t, "shardSpawnRadius");
        self.shard_spawn_height.read(t, "shardSpawnHeight");
        self.shard_size.read(t, "shardSize");
        self.shard_size_jitter.read(t, "shardSizeJitter");
        self.shard_speed.read(t, "shardSpeed");
        self.shard_speed_jitter.read(t, "shardSpeedJitter");
        self.shard_spread.read(t, "shardSpread");
        self.shard_up_bias.read(t, "shardUpBias");
        self.shard_gravity.read(t, "shardGravity");
        self.shard_drag.read(t, "shardDrag");
        self.shard_spin.read(t, "shardSpin");
        self.shard_spin_jitter.read(t, "shardSpinJitter");
        self.shard_lifetime.read(t, "shardLifetime");
        self.shard_shrink.read(t, "shardShrink");
        self.shard_shrink_power.read(t, "shardShrinkPower");
        self.shard_floor.read(t, "shardFloor");
        self.shard_floor_spin.read(t, "shardFloorSpin");
        self.shard_opacity.read(t, "shardOpacity");
        self.shard_glow.read(t, "shardGlow");
        self.shard_rim.read(t, "shardRim");
        self.shard_rim_power.read(t, "shardRimPower");
        self.shard_shade.read(t, "shardShade");
        self.shard_ambient.read(t, "shardAmbient");
        self.shard_fade_start.read(t, "shardFadeStart");
        self.shard_soft.read(t, "shardSoft");
        self.color_shard_a.read(t, "colorShardA");
        self.color_shard_b.read(t, "colorShardB");
        self.color_shard_edge.read(t, "colorShardEdge");
        self.mist_rate.read(t, "mistRate");
        self.mist_size.read(t, "mistSize");
        self.mist_speed.read(t, "mistSpeed");
        self.mist_lifetime.read(t, "mistLifetime");
        self.mist_opacity.read(t, "mistOpacity");
        self.mist_rise.read(t, "mistRise");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.glint_rate.read(t, "glintRate");
        self.glint_size.read(t, "glintSize");
        self.glint_lifetime.read(t, "glintLifetime");
        self.glint_rise.read(t, "glintRise");
        self.glint_turbulence.read(t, "glintTurbulence");
        self.color_glint_a.read(t, "colorGlintA");
        self.color_glint_b.read(t, "colorGlintB");
        self.color_glint_c.read(t, "colorGlintC");
        self.color_glint_d.read(t, "colorGlintD");
        self.breach_chips.read(t, "breachChips");
        self.chip_size.read(t, "chipSize");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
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
        self.snap_shake.read(t, "snapShake");
        self.rumble.read(t, "rumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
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
