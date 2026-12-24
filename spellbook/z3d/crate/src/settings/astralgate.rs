//! Astral Gate's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `astralgate.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Astralgate {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub open_time: f32,
    pub pour_time: f32,
    pub hold_time: f32,
    pub fade_time: f32,
    pub retract_curve: f32,
    pub shut_curve: f32,
    pub gate_height: f32,
    pub gate_span: f32,
    pub gate_margin: f32,
    pub gate_opacity: f32,
    pub tear_seam: f32,
    pub tear_jag: f32,
    pub tear_scale: f32,
    pub tear_crawl: f32,
    pub edge_soft: f32,
    pub rim: f32,
    pub rim_glow: f32,
    pub core: f32,
    pub core_glow: f32,
    pub throat: f32,
    pub throat_glow: f32,
    pub crack_count: f32,
    pub crack_width: f32,
    pub crack_length: f32,
    pub crack_glow: f32,
    pub parallax: f32,
    pub swirl: f32,
    pub interior_fade: f32,
    pub star_size: f32,
    pub star_twinkle: f32,
    pub star_gain: f32,
    pub star_scale_a: f32,
    pub star_scale_b: f32,
    pub star_scale_c: f32,
    pub star_depth_a: f32,
    pub star_depth_b: f32,
    pub star_depth_c: f32,
    pub star_drift_a: f32,
    pub star_drift_b: f32,
    pub star_drift_c: f32,
    pub nebula_scale: f32,
    pub nebula_speed: f32,
    pub nebula_gain: f32,
    pub nebula_depth: f32,
    pub color_void: Vec3,
    pub color_gate_rim: Vec3,
    pub color_gate_core: Vec3,
    pub color_gate_crack: Vec3,
    pub color_gate_throat: Vec3,
    pub color_star_a: Vec3,
    pub color_star_b: Vec3,
    pub color_star_c: Vec3,
    pub color_nebula_a: Vec3,
    pub color_nebula_b: Vec3,
    pub body_count: f32,
    pub body_cluster: f32,
    pub body_inner: f32,
    pub body_radial_curve: f32,
    pub body_radial_jitter: f32,
    pub body_angle_jitter: f32,
    pub rise_stagger: f32,
    pub body_height_near: f32,
    pub body_height: f32,
    pub body_height_curve: f32,
    pub body_height_jitter: f32,
    pub body_crown: f32,
    pub body_crown_power: f32,
    pub body_peak: f32,
    pub body_peak_width: f32,
    pub body_rubble: f32,
    pub body_rubble_scale: f32,
    pub body_rubble_spread: f32,
    pub body_radius_near: f32,
    pub body_radius: f32,
    pub body_radius_curve: f32,
    pub body_radius_jitter: f32,
    pub body_lean: f32,
    pub body_lean_jitter: f32,
    pub body_lean_ramp: f32,
    pub body_lean_outward: f32,
    pub body_lean_forward: f32,
    pub body_twist: f32,
    pub body_tilt: f32,
    pub rise_time: f32,
    pub rise_overshoot: f32,
    pub settle: f32,
    pub spring_rate: f32,
    pub emerge_sink: f32,
    pub birth_scale: f32,
    pub birth_fade: f32,
    pub breach_at: f32,
    pub sink_depth: f32,
    pub body_sides: f32,
    pub body_taper: f32,
    pub body_rough: f32,
    pub body_bend: f32,
    pub color_stone_deep: Vec3,
    pub color_stone_face: Vec3,
    pub color_stone_vein: Vec3,
    pub color_lip: Vec3,
    pub color_birth: Vec3,
    pub stone_face_curve: f32,
    pub stone_veins: f32,
    pub stone_vein_scale: f32,
    pub stone_vein_sharp: f32,
    pub stone_specks: f32,
    pub stone_speck_scale: f32,
    pub stone_grain: f32,
    pub stone_grain_scale: f32,
    pub stone_seed_offset: f32,
    pub stone_fresnel: f32,
    pub stone_fresnel_power: f32,
    pub stone_glow: f32,
    pub stone_roughness: f32,
    pub stone_metalness: f32,
    pub stone_env: f32,
    pub birth_glow: f32,
    pub lip_width: f32,
    pub lip_glow: f32,
    pub lens_span: f32,
    pub lens_strength: f32,
    pub lens_core: f32,
    pub lens_window: f32,
    pub lens_max_offset: f32,
    pub lens_fold: f32,
    pub lens_swirl: f32,
    pub lens_depth_fade: f32,
    pub lens_opacity: f32,
    pub mote_rate: f32,
    pub mote_open: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub grit_rate: f32,
    pub grit_breach: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub haze_rate: f32,
    pub haze_size: f32,
    pub haze_speed: f32,
    pub haze_lifetime: f32,
    pub haze_opacity: f32,
    pub haze_fall: f32,
    pub color_haze_a: Vec3,
    pub color_haze_b: Vec3,
    pub color_haze_c: Vec3,
    pub color_haze_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
    pub light_height: f32,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub ring_span: f32,
    pub color_ring_a: Vec3,
    pub color_ring_b: Vec3,
    pub open_flash: f32,
    pub color_flash: Vec3,
    pub open_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
}

impl SpellSettings for Astralgate {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.open_time.read(t, "openTime");
        self.pour_time.read(t, "pourTime");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.retract_curve.read(t, "retractCurve");
        self.shut_curve.read(t, "shutCurve");
        self.gate_height.read(t, "gateHeight");
        self.gate_span.read(t, "gateSpan");
        self.gate_margin.read(t, "gateMargin");
        self.gate_opacity.read(t, "gateOpacity");
        self.tear_seam.read(t, "tearSeam");
        self.tear_jag.read(t, "tearJag");
        self.tear_scale.read(t, "tearScale");
        self.tear_crawl.read(t, "tearCrawl");
        self.edge_soft.read(t, "edgeSoft");
        self.rim.read(t, "rim");
        self.rim_glow.read(t, "rimGlow");
        self.core.read(t, "core");
        self.core_glow.read(t, "coreGlow");
        self.throat.read(t, "throat");
        self.throat_glow.read(t, "throatGlow");
        self.crack_count.read(t, "crackCount");
        self.crack_width.read(t, "crackWidth");
        self.crack_length.read(t, "crackLength");
        self.crack_glow.read(t, "crackGlow");
        self.parallax.read(t, "parallax");
        self.swirl.read(t, "swirl");
        self.interior_fade.read(t, "interiorFade");
        self.star_size.read(t, "starSize");
        self.star_twinkle.read(t, "starTwinkle");
        self.star_gain.read(t, "starGain");
        self.star_scale_a.read(t, "starScaleA");
        self.star_scale_b.read(t, "starScaleB");
        self.star_scale_c.read(t, "starScaleC");
        self.star_depth_a.read(t, "starDepthA");
        self.star_depth_b.read(t, "starDepthB");
        self.star_depth_c.read(t, "starDepthC");
        self.star_drift_a.read(t, "starDriftA");
        self.star_drift_b.read(t, "starDriftB");
        self.star_drift_c.read(t, "starDriftC");
        self.nebula_scale.read(t, "nebulaScale");
        self.nebula_speed.read(t, "nebulaSpeed");
        self.nebula_gain.read(t, "nebulaGain");
        self.nebula_depth.read(t, "nebulaDepth");
        self.color_void.read(t, "colorVoid");
        self.color_gate_rim.read(t, "colorGateRim");
        self.color_gate_core.read(t, "colorGateCore");
        self.color_gate_crack.read(t, "colorGateCrack");
        self.color_gate_throat.read(t, "colorGateThroat");
        self.color_star_a.read(t, "colorStarA");
        self.color_star_b.read(t, "colorStarB");
        self.color_star_c.read(t, "colorStarC");
        self.color_nebula_a.read(t, "colorNebulaA");
        self.color_nebula_b.read(t, "colorNebulaB");
        self.body_count.read(t, "bodyCount");
        self.body_cluster.read(t, "bodyCluster");
        self.body_inner.read(t, "bodyInner");
        self.body_radial_curve.read(t, "bodyRadialCurve");
        self.body_radial_jitter.read(t, "bodyRadialJitter");
        self.body_angle_jitter.read(t, "bodyAngleJitter");
        self.rise_stagger.read(t, "riseStagger");
        self.body_height_near.read(t, "bodyHeightNear");
        self.body_height.read(t, "bodyHeight");
        self.body_height_curve.read(t, "bodyHeightCurve");
        self.body_height_jitter.read(t, "bodyHeightJitter");
        self.body_crown.read(t, "bodyCrown");
        self.body_crown_power.read(t, "bodyCrownPower");
        self.body_peak.read(t, "bodyPeak");
        self.body_peak_width.read(t, "bodyPeakWidth");
        self.body_rubble.read(t, "bodyRubble");
        self.body_rubble_scale.read(t, "bodyRubbleScale");
        self.body_rubble_spread.read(t, "bodyRubbleSpread");
        self.body_radius_near.read(t, "bodyRadiusNear");
        self.body_radius.read(t, "bodyRadius");
        self.body_radius_curve.read(t, "bodyRadiusCurve");
        self.body_radius_jitter.read(t, "bodyRadiusJitter");
        self.body_lean.read(t, "bodyLean");
        self.body_lean_jitter.read(t, "bodyLeanJitter");
        self.body_lean_ramp.read(t, "bodyLeanRamp");
        self.body_lean_outward.read(t, "bodyLeanOutward");
        self.body_lean_forward.read(t, "bodyLeanForward");
        self.body_twist.read(t, "bodyTwist");
        self.body_tilt.read(t, "bodyTilt");
        self.rise_time.read(t, "riseTime");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle.read(t, "settle");
        self.spring_rate.read(t, "springRate");
        self.emerge_sink.read(t, "emergeSink");
        self.birth_scale.read(t, "birthScale");
        self.birth_fade.read(t, "birthFade");
        self.breach_at.read(t, "breachAt");
        self.sink_depth.read(t, "sinkDepth");
        self.body_sides.read(t, "bodySides");
        self.body_taper.read(t, "bodyTaper");
        self.body_rough.read(t, "bodyRough");
        self.body_bend.read(t, "bodyBend");
        self.color_stone_deep.read(t, "colorStoneDeep");
        self.color_stone_face.read(t, "colorStoneFace");
        self.color_stone_vein.read(t, "colorStoneVein");
        self.color_lip.read(t, "colorLip");
        self.color_birth.read(t, "colorBirth");
        self.stone_face_curve.read(t, "stoneFaceCurve");
        self.stone_veins.read(t, "stoneVeins");
        self.stone_vein_scale.read(t, "stoneVeinScale");
        self.stone_vein_sharp.read(t, "stoneVeinSharp");
        self.stone_specks.read(t, "stoneSpecks");
        self.stone_speck_scale.read(t, "stoneSpeckScale");
        self.stone_grain.read(t, "stoneGrain");
        self.stone_grain_scale.read(t, "stoneGrainScale");
        self.stone_seed_offset.read(t, "stoneSeedOffset");
        self.stone_fresnel.read(t, "stoneFresnel");
        self.stone_fresnel_power.read(t, "stoneFresnelPower");
        self.stone_glow.read(t, "stoneGlow");
        self.stone_roughness.read(t, "stoneRoughness");
        self.stone_metalness.read(t, "stoneMetalness");
        self.stone_env.read(t, "stoneEnv");
        self.birth_glow.read(t, "birthGlow");
        self.lip_width.read(t, "lipWidth");
        self.lip_glow.read(t, "lipGlow");
        self.lens_span.read(t, "lensSpan");
        self.lens_strength.read(t, "lensStrength");
        self.lens_core.read(t, "lensCore");
        self.lens_window.read(t, "lensWindow");
        self.lens_max_offset.read(t, "lensMaxOffset");
        self.lens_fold.read(t, "lensFold");
        self.lens_swirl.read(t, "lensSwirl");
        self.lens_depth_fade.read(t, "lensDepthFade");
        self.lens_opacity.read(t, "lensOpacity");
        self.mote_rate.read(t, "moteRate");
        self.mote_open.read(t, "moteOpen");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.grit_rate.read(t, "gritRate");
        self.grit_breach.read(t, "gritBreach");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.haze_rate.read(t, "hazeRate");
        self.haze_size.read(t, "hazeSize");
        self.haze_speed.read(t, "hazeSpeed");
        self.haze_lifetime.read(t, "hazeLifetime");
        self.haze_opacity.read(t, "hazeOpacity");
        self.haze_fall.read(t, "hazeFall");
        self.color_haze_a.read(t, "colorHazeA");
        self.color_haze_b.read(t, "colorHazeB");
        self.color_haze_c.read(t, "colorHazeC");
        self.color_haze_d.read(t, "colorHazeD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_speed.read(t, "lightPulseSpeed");
        self.light_height.read(t, "lightHeight");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.ring_span.read(t, "ringSpan");
        self.color_ring_a.read(t, "colorRingA");
        self.color_ring_b.read(t, "colorRingB");
        self.open_flash.read(t, "openFlash");
        self.color_flash.read(t, "colorFlash");
        self.open_shake.read(t, "openShake");
        self.shake_duration.read(t, "shakeDuration");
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
