//! Bone Cage's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `bonecage.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Bonecage {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub raise_time: f32,
    pub close_time: f32,
    pub hold_time: f32,
    pub crumble_time: f32,
    pub rib_count: f32,
    pub rib_ring: f32,
    pub rib_inner: f32,
    pub rib_radial_curve: f32,
    pub rib_radial_jitter: f32,
    pub rib_angle_jitter: f32,
    pub rise_stagger: f32,
    pub rib_length: f32,
    pub rib_length_inner: f32,
    pub rib_length_curve: f32,
    pub rib_length_jitter: f32,
    pub rib_girth: f32,
    pub rib_girth_inner: f32,
    pub rib_girth_curve: f32,
    pub rib_girth_jitter: f32,
    pub rib_lean_open: f32,
    pub rib_lean_shut: f32,
    pub rib_lean_jitter: f32,
    pub rib_lean_ramp: f32,
    pub rib_roll: f32,
    pub rib_tilt: f32,
    pub rib_rise_time: f32,
    pub rib_overshoot: f32,
    pub rib_settle: f32,
    pub rib_spring: f32,
    pub rib_sink: f32,
    pub rib_birth_scale: f32,
    pub rib_birth_fade: f32,
    pub rib_breach_at: f32,
    pub rib_sink_depth: f32,
    pub rib_sides: f32,
    pub rib_rings: f32,
    pub rib_flatten: f32,
    pub rib_twist: f32,
    pub rib_groove: f32,
    pub rib_head: f32,
    pub rib_neck: f32,
    pub rib_shaft: f32,
    pub rib_taper: f32,
    pub rib_knuckle: f32,
    pub rib_warp: f32,
    pub bone_roughness: f32,
    pub bone_roughness_pit: f32,
    pub bone_env: f32,
    pub bone_opacity: f32,
    pub bone_grain: f32,
    pub bone_grain_scale: f32,
    pub bone_grain_bands: f32,
    pub bone_pit: f32,
    pub bone_pit_scale: f32,
    pub bone_pit_cut: f32,
    pub bone_chalk: f32,
    pub bone_chalk_power: f32,
    pub stain_amount: f32,
    pub stain_height: f32,
    pub grime_amount: f32,
    pub color_bone: Vec3,
    pub color_bone_shade: Vec3,
    pub color_marrow: Vec3,
    pub color_stain: Vec3,
    pub color_grime: Vec3,
    pub sss_strength: f32,
    pub sss_power: f32,
    pub sss_distort: f32,
    pub sss_ambient: f32,
    pub sss_ceiling: f32,
    pub sss_thin_base: f32,
    pub sss_thin_edge: f32,
    pub wither_depth: f32,
    pub crumble_fade: f32,
    pub floor_radius: f32,
    pub floor_height: f32,
    pub floor_edge: f32,
    pub floor_ragged: f32,
    pub floor_ragged_scale: f32,
    pub floor_warp: f32,
    pub floor_relief: f32,
    pub floor_normal_step: f32,
    pub floor_ambient: f32,
    pub floor_specular: f32,
    pub floor_gloss: f32,
    pub floor_parallax: f32,
    pub floor_cell: f32,
    pub floor_lift: f32,
    pub floor_depth: f32,
    pub floor_detail: f32,
    pub floor_sharp: f32,
    pub floor_speed: f32,
    pub floor_mark_life: f32,
    pub floor_mark_radius: f32,
    pub floor_emissive: f32,
    pub floor_opacity: f32,
    pub floor_depth_fade: f32,
    pub color_floor_base: Vec3,
    pub color_floor_edge: Vec3,
    pub color_floor_glow: Vec3,
    pub color_floor_deep: Vec3,
    pub breach_grit: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub grit_size: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub breach_dust: f32,
    pub dust_rate: f32,
    pub dust_birth_height: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_size: f32,
    pub dust_rise: f32,
    pub dust_opacity: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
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
    pub light_height: f32,
    pub light_smother: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Bonecage {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.raise_time.read(t, "raiseTime");
        self.close_time.read(t, "closeTime");
        self.hold_time.read(t, "holdTime");
        self.crumble_time.read(t, "crumbleTime");
        self.rib_count.read(t, "ribCount");
        self.rib_ring.read(t, "ribRing");
        self.rib_inner.read(t, "ribInner");
        self.rib_radial_curve.read(t, "ribRadialCurve");
        self.rib_radial_jitter.read(t, "ribRadialJitter");
        self.rib_angle_jitter.read(t, "ribAngleJitter");
        self.rise_stagger.read(t, "riseStagger");
        self.rib_length.read(t, "ribLength");
        self.rib_length_inner.read(t, "ribLengthInner");
        self.rib_length_curve.read(t, "ribLengthCurve");
        self.rib_length_jitter.read(t, "ribLengthJitter");
        self.rib_girth.read(t, "ribGirth");
        self.rib_girth_inner.read(t, "ribGirthInner");
        self.rib_girth_curve.read(t, "ribGirthCurve");
        self.rib_girth_jitter.read(t, "ribGirthJitter");
        self.rib_lean_open.read(t, "ribLeanOpen");
        self.rib_lean_shut.read(t, "ribLeanShut");
        self.rib_lean_jitter.read(t, "ribLeanJitter");
        self.rib_lean_ramp.read(t, "ribLeanRamp");
        self.rib_roll.read(t, "ribRoll");
        self.rib_tilt.read(t, "ribTilt");
        self.rib_rise_time.read(t, "ribRiseTime");
        self.rib_overshoot.read(t, "ribOvershoot");
        self.rib_settle.read(t, "ribSettle");
        self.rib_spring.read(t, "ribSpring");
        self.rib_sink.read(t, "ribSink");
        self.rib_birth_scale.read(t, "ribBirthScale");
        self.rib_birth_fade.read(t, "ribBirthFade");
        self.rib_breach_at.read(t, "ribBreachAt");
        self.rib_sink_depth.read(t, "ribSinkDepth");
        self.rib_sides.read(t, "ribSides");
        self.rib_rings.read(t, "ribRings");
        self.rib_flatten.read(t, "ribFlatten");
        self.rib_twist.read(t, "ribTwist");
        self.rib_groove.read(t, "ribGroove");
        self.rib_head.read(t, "ribHead");
        self.rib_neck.read(t, "ribNeck");
        self.rib_shaft.read(t, "ribShaft");
        self.rib_taper.read(t, "ribTaper");
        self.rib_knuckle.read(t, "ribKnuckle");
        self.rib_warp.read(t, "ribWarp");
        self.bone_roughness.read(t, "boneRoughness");
        self.bone_roughness_pit.read(t, "boneRoughnessPit");
        self.bone_env.read(t, "boneEnv");
        self.bone_opacity.read(t, "boneOpacity");
        self.bone_grain.read(t, "boneGrain");
        self.bone_grain_scale.read(t, "boneGrainScale");
        self.bone_grain_bands.read(t, "boneGrainBands");
        self.bone_pit.read(t, "bonePit");
        self.bone_pit_scale.read(t, "bonePitScale");
        self.bone_pit_cut.read(t, "bonePitCut");
        self.bone_chalk.read(t, "boneChalk");
        self.bone_chalk_power.read(t, "boneChalkPower");
        self.stain_amount.read(t, "stainAmount");
        self.stain_height.read(t, "stainHeight");
        self.grime_amount.read(t, "grimeAmount");
        self.color_bone.read(t, "colorBone");
        self.color_bone_shade.read(t, "colorBoneShade");
        self.color_marrow.read(t, "colorMarrow");
        self.color_stain.read(t, "colorStain");
        self.color_grime.read(t, "colorGrime");
        self.sss_strength.read(t, "sssStrength");
        self.sss_power.read(t, "sssPower");
        self.sss_distort.read(t, "sssDistort");
        self.sss_ambient.read(t, "sssAmbient");
        self.sss_ceiling.read(t, "sssCeiling");
        self.sss_thin_base.read(t, "sssThinBase");
        self.sss_thin_edge.read(t, "sssThinEdge");
        self.wither_depth.read(t, "witherDepth");
        self.crumble_fade.read(t, "crumbleFade");
        self.floor_radius.read(t, "floorRadius");
        self.floor_height.read(t, "floorHeight");
        self.floor_edge.read(t, "floorEdge");
        self.floor_ragged.read(t, "floorRagged");
        self.floor_ragged_scale.read(t, "floorRaggedScale");
        self.floor_warp.read(t, "floorWarp");
        self.floor_relief.read(t, "floorRelief");
        self.floor_normal_step.read(t, "floorNormalStep");
        self.floor_ambient.read(t, "floorAmbient");
        self.floor_specular.read(t, "floorSpecular");
        self.floor_gloss.read(t, "floorGloss");
        self.floor_parallax.read(t, "floorParallax");
        self.floor_cell.read(t, "floorCell");
        self.floor_lift.read(t, "floorLift");
        self.floor_depth.read(t, "floorDepth");
        self.floor_detail.read(t, "floorDetail");
        self.floor_sharp.read(t, "floorSharp");
        self.floor_speed.read(t, "floorSpeed");
        self.floor_mark_life.read(t, "floorMarkLife");
        self.floor_mark_radius.read(t, "floorMarkRadius");
        self.floor_emissive.read(t, "floorEmissive");
        self.floor_opacity.read(t, "floorOpacity");
        self.floor_depth_fade.read(t, "floorDepthFade");
        self.color_floor_base.read(t, "colorFloorBase");
        self.color_floor_edge.read(t, "colorFloorEdge");
        self.color_floor_glow.read(t, "colorFloorGlow");
        self.color_floor_deep.read(t, "colorFloorDeep");
        self.breach_grit.read(t, "breachGrit");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.grit_size.read(t, "gritSize");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.breach_dust.read(t, "breachDust");
        self.dust_rate.read(t, "dustRate");
        self.dust_birth_height.read(t, "dustBirthHeight");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_size.read(t, "dustSize");
        self.dust_rise.read(t, "dustRise");
        self.dust_opacity.read(t, "dustOpacity");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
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
        self.light_height.read(t, "lightHeight");
        self.light_smother.read(t, "lightSmother");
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
