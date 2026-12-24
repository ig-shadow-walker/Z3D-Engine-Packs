//! Grovecall's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `grovecall.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Grovecall {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub trees: f32,
    pub ring_inner: f32,
    pub ring_outer: f32,
    pub radial_curve: f32,
    pub radial_jitter: f32,
    pub angle_jitter: f32,
    pub sweep_time: f32,
    pub sweep_stagger: f32,
    pub grow_time: f32,
    pub rise_overshoot: f32,
    pub settle: f32,
    pub spring_rate: f32,
    pub emerge_sink: f32,
    pub birth_scale: f32,
    pub birth_fade: f32,
    pub breach_at: f32,
    pub sink_depth: f32,
    pub tree_height: f32,
    pub height_near: f32,
    pub height_curve: f32,
    pub height_jitter: f32,
    pub tree_radius: f32,
    pub tree_radius2: f32,
    pub radius_curve: f32,
    pub radius_jitter: f32,
    pub lean: f32,
    pub lean_jitter: f32,
    pub lean_outward: f32,
    pub lean_forward: f32,
    pub twist: f32,
    pub tilt: f32,
    pub tree_sides: f32,
    pub trunk_taper: f32,
    pub trunk_base: f32,
    pub trunk_lean: f32,
    pub canopy_base: f32,
    pub branch_stubs: f32,
    pub branch_length: f32,
    pub branch_tilt: f32,
    pub canopy_discs: f32,
    pub canopy_radius: f32,
    pub canopy_spread: f32,
    pub canopy_dome: f32,
    pub tree_rough: f32,
    pub color_bark: Vec3,
    pub color_bark_deep: Vec3,
    pub color_leaf: Vec3,
    pub color_leaf_deep: Vec3,
    pub color_leaf_glow: Vec3,
    pub color_sap: Vec3,
    pub canopy_split: f32,
    pub canopy_soft: f32,
    pub bark_grain: f32,
    pub bark_scale: f32,
    pub leaf_mottle: f32,
    pub leaf_scale: f32,
    pub backlight: f32,
    pub backlight_sharp: f32,
    pub leaf_rough: f32,
    pub sap_glow: f32,
    pub grove_glow: f32,
    pub grove_opacity: f32,
    pub shafts: f32,
    pub shaft_top: f32,
    pub shaft_overshoot: f32,
    pub shaft_spread: f32,
    pub shaft_scatter: f32,
    pub shaft_width: f32,
    pub shaft_width_jitter: f32,
    pub shaft_height_jitter: f32,
    pub shaft_taper: f32,
    pub shaft_lean: f32,
    pub shaft_lean_jitter: f32,
    pub shaft_rise_spread: f32,
    pub shaft_core: f32,
    pub shaft_canopy: f32,
    pub shaft_canopy_soft: f32,
    pub shaft_canopy_scale: f32,
    pub shaft_mote: f32,
    pub shaft_mote_scale: f32,
    pub shaft_mote_size: f32,
    pub shaft_mote_drift: f32,
    pub shaft_ripple: f32,
    pub shaft_ripple_length: f32,
    pub shaft_ripple_speed: f32,
    pub shaft_fold: f32,
    pub shaft_fold_length: f32,
    pub shaft_fold_speed: f32,
    pub shaft_body: f32,
    pub shaft_alpha_base: f32,
    pub shaft_alpha_top: f32,
    pub shaft_alpha_curve: f32,
    pub shaft_emission_base: f32,
    pub shaft_emission_top: f32,
    pub shaft_emission_curve: f32,
    pub shaft_foot_fade: f32,
    pub shaft_head_fade: f32,
    pub shaft_edge_fade: f32,
    pub shaft_graze: f32,
    pub shaft_graze_floor: f32,
    pub shaft_soft_fade: f32,
    pub shaft_glow: f32,
    pub shaft_opacity: f32,
    pub shaft_tint_spread: f32,
    pub color_shaft: Vec3,
    pub color_shaft_edge: Vec3,
    pub color_shaft_mote: Vec3,
    pub color_shaft_body: Vec3,
    pub leaf_rate: f32,
    pub leaf_burst: f32,
    pub leaf_size: f32,
    pub leaf_speed: f32,
    pub leaf_lifetime: f32,
    pub leaf_gravity: f32,
    pub leaf_spin: f32,
    pub leaf_drift: f32,
    pub color_leaf_a: Vec3,
    pub color_leaf_b: Vec3,
    pub color_leaf_c: Vec3,
    pub color_leaf_d: Vec3,
    pub pollen_rate: f32,
    pub pollen_size: f32,
    pub pollen_speed: f32,
    pub pollen_lifetime: f32,
    pub pollen_rise: f32,
    pub pollen_turbulence: f32,
    pub color_pollen_a: Vec3,
    pub color_pollen_b: Vec3,
    pub color_pollen_c: Vec3,
    pub color_pollen_d: Vec3,
    pub soil_breach: f32,
    pub soil_size: f32,
    pub soil_speed: f32,
    pub soil_lifetime: f32,
    pub soil_gravity: f32,
    pub color_soil_a: Vec3,
    pub color_soil_b: Vec3,
    pub color_soil_c: Vec3,
    pub color_soil_d: Vec3,
    pub root_radius: f32,
    pub root_life: f32,
    pub root_width: f32,
    pub root_intensity: f32,
    pub color_root_a: Vec3,
    pub color_root_b: Vec3,
    pub duff_radius: f32,
    pub duff_life: f32,
    pub duff_intensity: f32,
    pub color_duff_a: Vec3,
    pub color_duff_b: Vec3,
    pub call_rate: f32,
    pub call_radius: f32,
    pub call_life: f32,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_leaves: f32,
    pub burst_soil: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Grovecall {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.trees.read(t, "trees");
        self.ring_inner.read(t, "ringInner");
        self.ring_outer.read(t, "ringOuter");
        self.radial_curve.read(t, "radialCurve");
        self.radial_jitter.read(t, "radialJitter");
        self.angle_jitter.read(t, "angleJitter");
        self.sweep_time.read(t, "sweepTime");
        self.sweep_stagger.read(t, "sweepStagger");
        self.grow_time.read(t, "growTime");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle.read(t, "settle");
        self.spring_rate.read(t, "springRate");
        self.emerge_sink.read(t, "emergeSink");
        self.birth_scale.read(t, "birthScale");
        self.birth_fade.read(t, "birthFade");
        self.breach_at.read(t, "breachAt");
        self.sink_depth.read(t, "sinkDepth");
        self.tree_height.read(t, "treeHeight");
        self.height_near.read(t, "heightNear");
        self.height_curve.read(t, "heightCurve");
        self.height_jitter.read(t, "heightJitter");
        self.tree_radius.read(t, "treeRadius");
        self.tree_radius2.read(t, "treeRadius2");
        self.radius_curve.read(t, "radiusCurve");
        self.radius_jitter.read(t, "radiusJitter");
        self.lean.read(t, "lean");
        self.lean_jitter.read(t, "leanJitter");
        self.lean_outward.read(t, "leanOutward");
        self.lean_forward.read(t, "leanForward");
        self.twist.read(t, "twist");
        self.tilt.read(t, "tilt");
        self.tree_sides.read(t, "treeSides");
        self.trunk_taper.read(t, "trunkTaper");
        self.trunk_base.read(t, "trunkBase");
        self.trunk_lean.read(t, "trunkLean");
        self.canopy_base.read(t, "canopyBase");
        self.branch_stubs.read(t, "branchStubs");
        self.branch_length.read(t, "branchLength");
        self.branch_tilt.read(t, "branchTilt");
        self.canopy_discs.read(t, "canopyDiscs");
        self.canopy_radius.read(t, "canopyRadius");
        self.canopy_spread.read(t, "canopySpread");
        self.canopy_dome.read(t, "canopyDome");
        self.tree_rough.read(t, "treeRough");
        self.color_bark.read(t, "colorBark");
        self.color_bark_deep.read(t, "colorBarkDeep");
        self.color_leaf.read(t, "colorLeaf");
        self.color_leaf_deep.read(t, "colorLeafDeep");
        self.color_leaf_glow.read(t, "colorLeafGlow");
        self.color_sap.read(t, "colorSap");
        self.canopy_split.read(t, "canopySplit");
        self.canopy_soft.read(t, "canopySoft");
        self.bark_grain.read(t, "barkGrain");
        self.bark_scale.read(t, "barkScale");
        self.leaf_mottle.read(t, "leafMottle");
        self.leaf_scale.read(t, "leafScale");
        self.backlight.read(t, "backlight");
        self.backlight_sharp.read(t, "backlightSharp");
        self.leaf_rough.read(t, "leafRough");
        self.sap_glow.read(t, "sapGlow");
        self.grove_glow.read(t, "groveGlow");
        self.grove_opacity.read(t, "groveOpacity");
        self.shafts.read(t, "shafts");
        self.shaft_top.read(t, "shaftTop");
        self.shaft_overshoot.read(t, "shaftOvershoot");
        self.shaft_spread.read(t, "shaftSpread");
        self.shaft_scatter.read(t, "shaftScatter");
        self.shaft_width.read(t, "shaftWidth");
        self.shaft_width_jitter.read(t, "shaftWidthJitter");
        self.shaft_height_jitter.read(t, "shaftHeightJitter");
        self.shaft_taper.read(t, "shaftTaper");
        self.shaft_lean.read(t, "shaftLean");
        self.shaft_lean_jitter.read(t, "shaftLeanJitter");
        self.shaft_rise_spread.read(t, "shaftRiseSpread");
        self.shaft_core.read(t, "shaftCore");
        self.shaft_canopy.read(t, "shaftCanopy");
        self.shaft_canopy_soft.read(t, "shaftCanopySoft");
        self.shaft_canopy_scale.read(t, "shaftCanopyScale");
        self.shaft_mote.read(t, "shaftMote");
        self.shaft_mote_scale.read(t, "shaftMoteScale");
        self.shaft_mote_size.read(t, "shaftMoteSize");
        self.shaft_mote_drift.read(t, "shaftMoteDrift");
        self.shaft_ripple.read(t, "shaftRipple");
        self.shaft_ripple_length.read(t, "shaftRippleLength");
        self.shaft_ripple_speed.read(t, "shaftRippleSpeed");
        self.shaft_fold.read(t, "shaftFold");
        self.shaft_fold_length.read(t, "shaftFoldLength");
        self.shaft_fold_speed.read(t, "shaftFoldSpeed");
        self.shaft_body.read(t, "shaftBody");
        self.shaft_alpha_base.read(t, "shaftAlphaBase");
        self.shaft_alpha_top.read(t, "shaftAlphaTop");
        self.shaft_alpha_curve.read(t, "shaftAlphaCurve");
        self.shaft_emission_base.read(t, "shaftEmissionBase");
        self.shaft_emission_top.read(t, "shaftEmissionTop");
        self.shaft_emission_curve.read(t, "shaftEmissionCurve");
        self.shaft_foot_fade.read(t, "shaftFootFade");
        self.shaft_head_fade.read(t, "shaftHeadFade");
        self.shaft_edge_fade.read(t, "shaftEdgeFade");
        self.shaft_graze.read(t, "shaftGraze");
        self.shaft_graze_floor.read(t, "shaftGrazeFloor");
        self.shaft_soft_fade.read(t, "shaftSoftFade");
        self.shaft_glow.read(t, "shaftGlow");
        self.shaft_opacity.read(t, "shaftOpacity");
        self.shaft_tint_spread.read(t, "shaftTintSpread");
        self.color_shaft.read(t, "colorShaft");
        self.color_shaft_edge.read(t, "colorShaftEdge");
        self.color_shaft_mote.read(t, "colorShaftMote");
        self.color_shaft_body.read(t, "colorShaftBody");
        self.leaf_rate.read(t, "leafRate");
        self.leaf_burst.read(t, "leafBurst");
        self.leaf_size.read(t, "leafSize");
        self.leaf_speed.read(t, "leafSpeed");
        self.leaf_lifetime.read(t, "leafLifetime");
        self.leaf_gravity.read(t, "leafGravity");
        self.leaf_spin.read(t, "leafSpin");
        self.leaf_drift.read(t, "leafDrift");
        self.color_leaf_a.read(t, "colorLeafA");
        self.color_leaf_b.read(t, "colorLeafB");
        self.color_leaf_c.read(t, "colorLeafC");
        self.color_leaf_d.read(t, "colorLeafD");
        self.pollen_rate.read(t, "pollenRate");
        self.pollen_size.read(t, "pollenSize");
        self.pollen_speed.read(t, "pollenSpeed");
        self.pollen_lifetime.read(t, "pollenLifetime");
        self.pollen_rise.read(t, "pollenRise");
        self.pollen_turbulence.read(t, "pollenTurbulence");
        self.color_pollen_a.read(t, "colorPollenA");
        self.color_pollen_b.read(t, "colorPollenB");
        self.color_pollen_c.read(t, "colorPollenC");
        self.color_pollen_d.read(t, "colorPollenD");
        self.soil_breach.read(t, "soilBreach");
        self.soil_size.read(t, "soilSize");
        self.soil_speed.read(t, "soilSpeed");
        self.soil_lifetime.read(t, "soilLifetime");
        self.soil_gravity.read(t, "soilGravity");
        self.color_soil_a.read(t, "colorSoilA");
        self.color_soil_b.read(t, "colorSoilB");
        self.color_soil_c.read(t, "colorSoilC");
        self.color_soil_d.read(t, "colorSoilD");
        self.root_radius.read(t, "rootRadius");
        self.root_life.read(t, "rootLife");
        self.root_width.read(t, "rootWidth");
        self.root_intensity.read(t, "rootIntensity");
        self.color_root_a.read(t, "colorRootA");
        self.color_root_b.read(t, "colorRootB");
        self.duff_radius.read(t, "duffRadius");
        self.duff_life.read(t, "duffLife");
        self.duff_intensity.read(t, "duffIntensity");
        self.color_duff_a.read(t, "colorDuffA");
        self.color_duff_b.read(t, "colorDuffB");
        self.call_rate.read(t, "callRate");
        self.call_radius.read(t, "callRadius");
        self.call_life.read(t, "callLife");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_leaves.read(t, "burstLeaves");
        self.burst_soil.read(t, "burstSoil");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_flash.read(t, "colorFlash");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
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
