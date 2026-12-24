//! Unmake's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `unmake.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Unmake {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub stand_time: f32,
    pub unmake_time: f32,
    pub settle_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub block_count: f32,
    pub cluster_share: f32,
    pub cluster_radius: f32,
    pub width_near: f32,
    pub width: f32,
    pub width_curve: f32,
    pub front_bias: f32,
    pub clumping: f32,
    pub scatter: f32,
    pub block_near: f32,
    pub block_far: f32,
    pub block_curve: f32,
    pub block_jitter: f32,
    pub crown: f32,
    pub crown_power: f32,
    pub peak: f32,
    pub peak_width: f32,
    pub rubble: f32,
    pub rubble_scale: f32,
    pub rubble_spread: f32,
    pub min_block: f32,
    pub block_segments: f32,
    pub block_round: f32,
    pub block_chip: f32,
    pub block_chip_scale: f32,
    pub lean: f32,
    pub lean_jitter: f32,
    pub lean_ramp: f32,
    pub lean_forward: f32,
    pub lean_outward: f32,
    pub twist: f32,
    pub tilt: f32,
    pub rise_time: f32,
    pub rise_stagger: f32,
    pub rise_overshoot: f32,
    pub settle: f32,
    pub spring_rate: f32,
    pub emerge_sink: f32,
    pub birth_scale: f32,
    pub birth_fade: f32,
    pub breach_at: f32,
    pub cell_size: f32,
    pub rungs: f32,
    pub take: f32,
    pub span: f32,
    pub blockiness: f32,
    pub facet: f32,
    pub hold: f32,
    pub drift: f32,
    pub drift_up: f32,
    pub lift: f32,
    pub gravity: f32,
    pub tumble: f32,
    pub wobble: f32,
    pub wobble_rate: f32,
    pub color_ember: Vec3,
    pub unmake_glow: f32,
    pub erode: f32,
    pub noise_scale: f32,
    pub warp: f32,
    pub edge_width: f32,
    pub color_edge: Vec3,
    pub color_stone: Vec3,
    pub color_seam: Vec3,
    pub color_birth: Vec3,
    pub stone_roughness: f32,
    pub stone_metalness: f32,
    pub seam_width: f32,
    pub seam_glow: f32,
    pub seam_ceiling: f32,
    pub seam_fade: f32,
    pub grain: f32,
    pub grain_scale: f32,
    pub birth_flash: f32,
    pub trench_width: f32,
    pub trench_depth: f32,
    pub trench_lift: f32,
    pub trench_thickness: f32,
    pub trench_edge: f32,
    pub trench_ragged: f32,
    pub trench_ragged_scale: f32,
    pub trench_warp: f32,
    pub trench_sharp: f32,
    pub trench_detail: f32,
    pub trench_relief: f32,
    pub trench_ambient: f32,
    pub trench_opacity: f32,
    pub trench_emissive: f32,
    pub trench_mark_life: f32,
    pub trench_height: f32,
    pub color_trench: Vec3,
    pub color_trench_deep: Vec3,
    pub color_trench_edge: Vec3,
    pub color_trench_glow: Vec3,
    pub chip_rate: f32,
    pub chip_size: f32,
    pub chip_rung_gain: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub breach_chips: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
    pub gloom_rate: f32,
    pub gloom_size: f32,
    pub gloom_speed: f32,
    pub gloom_lifetime: f32,
    pub gloom_opacity: f32,
    pub gloom_rise: f32,
    pub color_gloom_a: Vec3,
    pub color_gloom_b: Vec3,
    pub color_gloom_c: Vec3,
    pub color_gloom_d: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub heave_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub unmake_rumble: f32,
    pub impact_chips: f32,
}

impl SpellSettings for Unmake {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.stand_time.read(t, "standTime");
        self.unmake_time.read(t, "unmakeTime");
        self.settle_time.read(t, "settleTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.block_count.read(t, "blockCount");
        self.cluster_share.read(t, "clusterShare");
        self.cluster_radius.read(t, "clusterRadius");
        self.width_near.read(t, "widthNear");
        self.width.read(t, "width");
        self.width_curve.read(t, "widthCurve");
        self.front_bias.read(t, "frontBias");
        self.clumping.read(t, "clumping");
        self.scatter.read(t, "scatter");
        self.block_near.read(t, "blockNear");
        self.block_far.read(t, "blockFar");
        self.block_curve.read(t, "blockCurve");
        self.block_jitter.read(t, "blockJitter");
        self.crown.read(t, "crown");
        self.crown_power.read(t, "crownPower");
        self.peak.read(t, "peak");
        self.peak_width.read(t, "peakWidth");
        self.rubble.read(t, "rubble");
        self.rubble_scale.read(t, "rubbleScale");
        self.rubble_spread.read(t, "rubbleSpread");
        self.min_block.read(t, "minBlock");
        self.block_segments.read(t, "blockSegments");
        self.block_round.read(t, "blockRound");
        self.block_chip.read(t, "blockChip");
        self.block_chip_scale.read(t, "blockChipScale");
        self.lean.read(t, "lean");
        self.lean_jitter.read(t, "leanJitter");
        self.lean_ramp.read(t, "leanRamp");
        self.lean_forward.read(t, "leanForward");
        self.lean_outward.read(t, "leanOutward");
        self.twist.read(t, "twist");
        self.tilt.read(t, "tilt");
        self.rise_time.read(t, "riseTime");
        self.rise_stagger.read(t, "riseStagger");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle.read(t, "settle");
        self.spring_rate.read(t, "springRate");
        self.emerge_sink.read(t, "emergeSink");
        self.birth_scale.read(t, "birthScale");
        self.birth_fade.read(t, "birthFade");
        self.breach_at.read(t, "breachAt");
        self.cell_size.read(t, "cellSize");
        self.rungs.read(t, "rungs");
        self.take.read(t, "take");
        self.span.read(t, "span");
        self.blockiness.read(t, "blockiness");
        self.facet.read(t, "facet");
        self.hold.read(t, "hold");
        self.drift.read(t, "drift");
        self.drift_up.read(t, "driftUp");
        self.lift.read(t, "lift");
        self.gravity.read(t, "gravity");
        self.tumble.read(t, "tumble");
        self.wobble.read(t, "wobble");
        self.wobble_rate.read(t, "wobbleRate");
        self.color_ember.read(t, "colorEmber");
        self.unmake_glow.read(t, "unmakeGlow");
        self.erode.read(t, "erode");
        self.noise_scale.read(t, "noiseScale");
        self.warp.read(t, "warp");
        self.edge_width.read(t, "edgeWidth");
        self.color_edge.read(t, "colorEdge");
        self.color_stone.read(t, "colorStone");
        self.color_seam.read(t, "colorSeam");
        self.color_birth.read(t, "colorBirth");
        self.stone_roughness.read(t, "stoneRoughness");
        self.stone_metalness.read(t, "stoneMetalness");
        self.seam_width.read(t, "seamWidth");
        self.seam_glow.read(t, "seamGlow");
        self.seam_ceiling.read(t, "seamCeiling");
        self.seam_fade.read(t, "seamFade");
        self.grain.read(t, "grain");
        self.grain_scale.read(t, "grainScale");
        self.birth_flash.read(t, "birthFlash");
        self.trench_width.read(t, "trenchWidth");
        self.trench_depth.read(t, "trenchDepth");
        self.trench_lift.read(t, "trenchLift");
        self.trench_thickness.read(t, "trenchThickness");
        self.trench_edge.read(t, "trenchEdge");
        self.trench_ragged.read(t, "trenchRagged");
        self.trench_ragged_scale.read(t, "trenchRaggedScale");
        self.trench_warp.read(t, "trenchWarp");
        self.trench_sharp.read(t, "trenchSharp");
        self.trench_detail.read(t, "trenchDetail");
        self.trench_relief.read(t, "trenchRelief");
        self.trench_ambient.read(t, "trenchAmbient");
        self.trench_opacity.read(t, "trenchOpacity");
        self.trench_emissive.read(t, "trenchEmissive");
        self.trench_mark_life.read(t, "trenchMarkLife");
        self.trench_height.read(t, "trenchHeight");
        self.color_trench.read(t, "colorTrench");
        self.color_trench_deep.read(t, "colorTrenchDeep");
        self.color_trench_edge.read(t, "colorTrenchEdge");
        self.color_trench_glow.read(t, "colorTrenchGlow");
        self.chip_rate.read(t, "chipRate");
        self.chip_size.read(t, "chipSize");
        self.chip_rung_gain.read(t, "chipRungGain");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.breach_chips.read(t, "breachChips");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
        self.gloom_rate.read(t, "gloomRate");
        self.gloom_size.read(t, "gloomSize");
        self.gloom_speed.read(t, "gloomSpeed");
        self.gloom_lifetime.read(t, "gloomLifetime");
        self.gloom_opacity.read(t, "gloomOpacity");
        self.gloom_rise.read(t, "gloomRise");
        self.color_gloom_a.read(t, "colorGloomA");
        self.color_gloom_b.read(t, "colorGloomB");
        self.color_gloom_c.read(t, "colorGloomC");
        self.color_gloom_d.read(t, "colorGloomD");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.heave_shake.read(t, "heaveShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.unmake_rumble.read(t, "unmakeRumble");
        self.impact_chips.read(t, "impactChips");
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
