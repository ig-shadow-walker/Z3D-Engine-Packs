//! Chronofracture's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `chronofracture.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Chronofracture {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub assemble_time: f32,
    pub hold_time: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub pane_count: f32,
    pub pane_inner: f32,
    pub pane_reach: f32,
    pub pane_height: f32,
    pub pane_rise: f32,
    pub pane_width: f32,
    pub pane_aspect: f32,
    pub pane_size_jitter: f32,
    pub pane_face_out: f32,
    pub pane_yaw: f32,
    pub pane_tilt: f32,
    pub assemble_stagger: f32,
    pub assemble_curve: f32,
    pub seam_width: f32,
    pub seam_glow: f32,
    pub pane_opacity: f32,
    pub pane_glow: f32,
    pub frost: f32,
    pub frost_scale: f32,
    pub grain: f32,
    pub fringe: f32,
    pub fringe_offset: f32,
    pub rim: f32,
    pub rim_power: f32,
    pub border: f32,
    pub stillness: f32,
    pub still_speed: f32,
    pub pane_soft: f32,
    pub crack_lead: f32,
    pub crack_arms: f32,
    pub crack_rings: f32,
    pub crack_width: f32,
    pub crack_glow: f32,
    pub color_glass: Vec3,
    pub color_ghost: Vec3,
    pub color_rim: Vec3,
    pub color_seam: Vec3,
    pub color_crack: Vec3,
    pub refract_strength: f32,
    pub refract_power: f32,
    pub refract_opacity: f32,
    pub refract_ripple: f32,
    pub refract_ripple_scale: f32,
    pub refract_ripple_speed: f32,
    pub refract_depth_reject: f32,
    pub refract_depth_fade: f32,
    pub shards_per_pane: f32,
    pub shard_size: f32,
    pub shard_size_jitter: f32,
    pub shard_speed: f32,
    pub shard_speed_jitter: f32,
    pub shard_spread: f32,
    pub shard_up: f32,
    pub shard_scatter: f32,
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
    pub shard_scene_mix: f32,
    pub shard_refract: f32,
    pub shard_saturation: f32,
    pub color_shard_a: Vec3,
    pub color_shard_b: Vec3,
    pub color_shard_edge: Vec3,
    pub color_shard_scene: Vec3,
    pub seal_scale: f32,
    pub seal_height: f32,
    pub seal_edge: f32,
    pub seal_ragged: f32,
    pub seal_ragged_scale: f32,
    pub seal_warp: f32,
    pub seal_relief: f32,
    pub seal_normal_step: f32,
    pub seal_ambient: f32,
    pub seal_wrap: f32,
    pub seal_specular: f32,
    pub seal_gloss: f32,
    pub seal_parallax: f32,
    pub seal_rings: f32,
    pub seal_ring_inner: f32,
    pub seal_glyph_size: f32,
    pub seal_glyph_stroke: f32,
    pub seal_glyph_gap: f32,
    pub seal_spin: f32,
    pub seal_spin_falloff: f32,
    pub seal_rule: f32,
    pub seal_thickness: f32,
    pub seal_depth: f32,
    pub seal_cell: f32,
    pub seal_detail: f32,
    pub seal_emissive: f32,
    pub seal_opacity: f32,
    pub seal_depth_fade: f32,
    pub color_seal_base: Vec3,
    pub color_seal_edge: Vec3,
    pub color_seal_glow: Vec3,
    pub color_seal_deep: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_drift: f32,
    pub mote_turbulence: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub glint_rate: f32,
    pub glint_size: f32,
    pub glint_speed: f32,
    pub glint_lifetime: f32,
    pub glint_gravity: f32,
    pub glint_stretch: f32,
    pub glint_burst: f32,
    pub color_glint_a: Vec3,
    pub color_glint_b: Vec3,
    pub color_glint_c: Vec3,
    pub color_glint_d: Vec3,
    pub chip_burst: f32,
    pub chip_size: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_hold: f32,
    pub light_break: f32,
    pub freeze_flash: f32,
    pub color_freeze_flash: Vec3,
    pub break_flash: f32,
    pub color_break_flash: Vec3,
    pub break_shake: f32,
    pub break_shake_duration: f32,
    pub break_burst: f32,
    pub break_burst_intensity: f32,
    pub color_break_a: Vec3,
    pub color_break_b: Vec3,
    pub color_break_c: Vec3,
}

impl SpellSettings for Chronofracture {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.assemble_time.read(t, "assembleTime");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.pane_count.read(t, "paneCount");
        self.pane_inner.read(t, "paneInner");
        self.pane_reach.read(t, "paneReach");
        self.pane_height.read(t, "paneHeight");
        self.pane_rise.read(t, "paneRise");
        self.pane_width.read(t, "paneWidth");
        self.pane_aspect.read(t, "paneAspect");
        self.pane_size_jitter.read(t, "paneSizeJitter");
        self.pane_face_out.read(t, "paneFaceOut");
        self.pane_yaw.read(t, "paneYaw");
        self.pane_tilt.read(t, "paneTilt");
        self.assemble_stagger.read(t, "assembleStagger");
        self.assemble_curve.read(t, "assembleCurve");
        self.seam_width.read(t, "seamWidth");
        self.seam_glow.read(t, "seamGlow");
        self.pane_opacity.read(t, "paneOpacity");
        self.pane_glow.read(t, "paneGlow");
        self.frost.read(t, "frost");
        self.frost_scale.read(t, "frostScale");
        self.grain.read(t, "grain");
        self.fringe.read(t, "fringe");
        self.fringe_offset.read(t, "fringeOffset");
        self.rim.read(t, "rim");
        self.rim_power.read(t, "rimPower");
        self.border.read(t, "border");
        self.stillness.read(t, "stillness");
        self.still_speed.read(t, "stillSpeed");
        self.pane_soft.read(t, "paneSoft");
        self.crack_lead.read(t, "crackLead");
        self.crack_arms.read(t, "crackArms");
        self.crack_rings.read(t, "crackRings");
        self.crack_width.read(t, "crackWidth");
        self.crack_glow.read(t, "crackGlow");
        self.color_glass.read(t, "colorGlass");
        self.color_ghost.read(t, "colorGhost");
        self.color_rim.read(t, "colorRim");
        self.color_seam.read(t, "colorSeam");
        self.color_crack.read(t, "colorCrack");
        self.refract_strength.read(t, "refractStrength");
        self.refract_power.read(t, "refractPower");
        self.refract_opacity.read(t, "refractOpacity");
        self.refract_ripple.read(t, "refractRipple");
        self.refract_ripple_scale.read(t, "refractRippleScale");
        self.refract_ripple_speed.read(t, "refractRippleSpeed");
        self.refract_depth_reject.read(t, "refractDepthReject");
        self.refract_depth_fade.read(t, "refractDepthFade");
        self.shards_per_pane.read(t, "shardsPerPane");
        self.shard_size.read(t, "shardSize");
        self.shard_size_jitter.read(t, "shardSizeJitter");
        self.shard_speed.read(t, "shardSpeed");
        self.shard_speed_jitter.read(t, "shardSpeedJitter");
        self.shard_spread.read(t, "shardSpread");
        self.shard_up.read(t, "shardUp");
        self.shard_scatter.read(t, "shardScatter");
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
        self.shard_scene_mix.read(t, "shardSceneMix");
        self.shard_refract.read(t, "shardRefract");
        self.shard_saturation.read(t, "shardSaturation");
        self.color_shard_a.read(t, "colorShardA");
        self.color_shard_b.read(t, "colorShardB");
        self.color_shard_edge.read(t, "colorShardEdge");
        self.color_shard_scene.read(t, "colorShardScene");
        self.seal_scale.read(t, "sealScale");
        self.seal_height.read(t, "sealHeight");
        self.seal_edge.read(t, "sealEdge");
        self.seal_ragged.read(t, "sealRagged");
        self.seal_ragged_scale.read(t, "sealRaggedScale");
        self.seal_warp.read(t, "sealWarp");
        self.seal_relief.read(t, "sealRelief");
        self.seal_normal_step.read(t, "sealNormalStep");
        self.seal_ambient.read(t, "sealAmbient");
        self.seal_wrap.read(t, "sealWrap");
        self.seal_specular.read(t, "sealSpecular");
        self.seal_gloss.read(t, "sealGloss");
        self.seal_parallax.read(t, "sealParallax");
        self.seal_rings.read(t, "sealRings");
        self.seal_ring_inner.read(t, "sealRingInner");
        self.seal_glyph_size.read(t, "sealGlyphSize");
        self.seal_glyph_stroke.read(t, "sealGlyphStroke");
        self.seal_glyph_gap.read(t, "sealGlyphGap");
        self.seal_spin.read(t, "sealSpin");
        self.seal_spin_falloff.read(t, "sealSpinFalloff");
        self.seal_rule.read(t, "sealRule");
        self.seal_thickness.read(t, "sealThickness");
        self.seal_depth.read(t, "sealDepth");
        self.seal_cell.read(t, "sealCell");
        self.seal_detail.read(t, "sealDetail");
        self.seal_emissive.read(t, "sealEmissive");
        self.seal_opacity.read(t, "sealOpacity");
        self.seal_depth_fade.read(t, "sealDepthFade");
        self.color_seal_base.read(t, "colorSealBase");
        self.color_seal_edge.read(t, "colorSealEdge");
        self.color_seal_glow.read(t, "colorSealGlow");
        self.color_seal_deep.read(t, "colorSealDeep");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_drift.read(t, "moteDrift");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.glint_rate.read(t, "glintRate");
        self.glint_size.read(t, "glintSize");
        self.glint_speed.read(t, "glintSpeed");
        self.glint_lifetime.read(t, "glintLifetime");
        self.glint_gravity.read(t, "glintGravity");
        self.glint_stretch.read(t, "glintStretch");
        self.glint_burst.read(t, "glintBurst");
        self.color_glint_a.read(t, "colorGlintA");
        self.color_glint_b.read(t, "colorGlintB");
        self.color_glint_c.read(t, "colorGlintC");
        self.color_glint_d.read(t, "colorGlintD");
        self.chip_burst.read(t, "chipBurst");
        self.chip_size.read(t, "chipSize");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_hold.read(t, "lightHold");
        self.light_break.read(t, "lightBreak");
        self.freeze_flash.read(t, "freezeFlash");
        self.color_freeze_flash.read(t, "colorFreezeFlash");
        self.break_flash.read(t, "breakFlash");
        self.color_break_flash.read(t, "colorBreakFlash");
        self.break_shake.read(t, "breakShake");
        self.break_shake_duration.read(t, "breakShakeDuration");
        self.break_burst.read(t, "breakBurst");
        self.break_burst_intensity.read(t, "breakBurstIntensity");
        self.color_break_a.read(t, "colorBreakA");
        self.color_break_b.read(t, "colorBreakB");
        self.color_break_c.read(t, "colorBreakC");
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
