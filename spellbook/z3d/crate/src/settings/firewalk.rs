//! Firewalk's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `firewalk.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Firewalk {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub start_offset: f32,
    pub step_length: f32,
    pub stride: f32,
    pub wander: f32,
    pub toe_out: f32,
    pub print_lift: f32,
    pub foot_length: f32,
    pub foot_width: f32,
    pub heel_width: f32,
    pub ball_width: f32,
    pub arch_cut: f32,
    pub sole_round: f32,
    pub toe_size: f32,
    pub toe_spread: f32,
    pub toe_gap: f32,
    pub sole_pad: f32,
    pub roll_time: f32,
    pub flash_time: f32,
    pub cool_time: f32,
    pub char_time: f32,
    pub sole_rim: f32,
    pub sole_halo: f32,
    pub sole_edge: f32,
    pub sole_grain: f32,
    pub sole_vein: f32,
    pub sole_ragged: f32,
    pub sole_opacity: f32,
    pub sole_glow: f32,
    pub sole_soft_fade: f32,
    pub color_flash: Vec3,
    pub color_ember: Vec3,
    pub color_char: Vec3,
    pub color_ash: Vec3,
    pub color_halo: Vec3,
    pub pillar_height: f32,
    pub pillar_width: f32,
    pub pillar_rise: f32,
    pub pillar_fall: f32,
    pub pillar_lean: f32,
    pub pillar_waver: f32,
    pub pillar_waver_rate: f32,
    pub pillar_taper: f32,
    pub pillar_bulge: f32,
    pub pillar_noise_scale: f32,
    pub pillar_noise_speed: f32,
    pub pillar_erosion: f32,
    pub pillar_opacity: f32,
    pub pillar_glow: f32,
    pub pillar_soft_fade: f32,
    pub color_pillar_a: Vec3,
    pub color_pillar_b: Vec3,
    pub color_pillar_c: Vec3,
    pub color_pillar_d: Vec3,
    pub pyre_width: f32,
    pub pyre_height: f32,
    pub pyre_slack: f32,
    pub pyre_linger: f32,
    pub pyre_steps: f32,
    pub pyre_jitter: f32,
    pub pyre_contact: f32,
    pub pyre_margin: f32,
    pub pyre_round: f32,
    pub pyre_height_bias: f32,
    pub pyre_feather: f32,
    pub pyre_hollow: f32,
    pub pyre_throat: f32,
    pub pyre_density: f32,
    pub pyre_density_curve: f32,
    pub pyre_softness: f32,
    pub pyre_noise_frequency: f32,
    pub pyre_noise_strength: f32,
    pub pyre_noise_warp: f32,
    pub pyre_octaves: f32,
    pub pyre_detail: f32,
    pub pyre_flow_x: f32,
    pub pyre_flow_y: f32,
    pub pyre_flow_z: f32,
    pub pyre_jet: f32,
    pub pyre_rise: f32,
    pub pyre_swirl: f32,
    pub pyre_flatten: f32,
    pub pyre_absorption: f32,
    pub pyre_scatter: f32,
    pub pyre_ambient: f32,
    pub pyre_anisotropy: f32,
    pub pyre_emission: f32,
    pub pyre_emission_curve: f32,
    pub pyre_shadow_taps: f32,
    pub pyre_shadow_strength: f32,
    pub pyre_shadow_length: f32,
    pub pyre_opacity: f32,
    pub pyre_boil_rate: f32,
    pub pyre_boil_scale: f32,
    pub pyre_boil_size: f32,
    pub pyre_boil_pop: f32,
    pub pyre_boil_warp: f32,
    pub pyre_boil_depth: f32,
    pub pyre_boil_flash: f32,
    pub pyre_speck_density: f32,
    pub pyre_speck_scale: f32,
    pub pyre_speck_size: f32,
    pub pyre_speck_glow: f32,
    pub pyre_void_bite: f32,
    pub pyre_color_core: Vec3,
    pub pyre_color_mid: Vec3,
    pub pyre_color_edge: Vec3,
    pub pyre_color_deep: Vec3,
    pub pyre_color_light: Vec3,
    pub pyre_color_event: Vec3,
    pub pyre_color_speck: Vec3,
    pub lane_reach: f32,
    pub lane_width: f32,
    pub lane_depth: f32,
    pub lane_lift: f32,
    pub lane_thickness: f32,
    pub lane_edge: f32,
    pub lane_ragged: f32,
    pub lane_ragged_scale: f32,
    pub lane_warp: f32,
    pub lane_relief: f32,
    pub lane_normal_step: f32,
    pub lane_ambient: f32,
    pub lane_wrap: f32,
    pub lane_specular: f32,
    pub lane_gloss: f32,
    pub lane_parallax: f32,
    pub lane_cell: f32,
    pub lane_seam: f32,
    pub lane_sharp: f32,
    pub lane_detail: f32,
    pub lane_swirl: f32,
    pub lane_mark_life: f32,
    pub lane_mark_radius: f32,
    pub lane_height: f32,
    pub lane_emissive: f32,
    pub lane_opacity: f32,
    pub lane_depth_fade: f32,
    pub color_lane_base: Vec3,
    pub color_lane_edge: Vec3,
    pub color_lane_glow: Vec3,
    pub color_lane_deep: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub mote_glow: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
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
    pub spark_stamp: f32,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub stamp_shake: f32,
    pub shake_duration: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_color: Vec3,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
}

impl SpellSettings for Firewalk {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.start_offset.read(t, "startOffset");
        self.step_length.read(t, "stepLength");
        self.stride.read(t, "stride");
        self.wander.read(t, "wander");
        self.toe_out.read(t, "toeOut");
        self.print_lift.read(t, "printLift");
        self.foot_length.read(t, "footLength");
        self.foot_width.read(t, "footWidth");
        self.heel_width.read(t, "heelWidth");
        self.ball_width.read(t, "ballWidth");
        self.arch_cut.read(t, "archCut");
        self.sole_round.read(t, "soleRound");
        self.toe_size.read(t, "toeSize");
        self.toe_spread.read(t, "toeSpread");
        self.toe_gap.read(t, "toeGap");
        self.sole_pad.read(t, "solePad");
        self.roll_time.read(t, "rollTime");
        self.flash_time.read(t, "flashTime");
        self.cool_time.read(t, "coolTime");
        self.char_time.read(t, "charTime");
        self.sole_rim.read(t, "soleRim");
        self.sole_halo.read(t, "soleHalo");
        self.sole_edge.read(t, "soleEdge");
        self.sole_grain.read(t, "soleGrain");
        self.sole_vein.read(t, "soleVein");
        self.sole_ragged.read(t, "soleRagged");
        self.sole_opacity.read(t, "soleOpacity");
        self.sole_glow.read(t, "soleGlow");
        self.sole_soft_fade.read(t, "soleSoftFade");
        self.color_flash.read(t, "colorFlash");
        self.color_ember.read(t, "colorEmber");
        self.color_char.read(t, "colorChar");
        self.color_ash.read(t, "colorAsh");
        self.color_halo.read(t, "colorHalo");
        self.pillar_height.read(t, "pillarHeight");
        self.pillar_width.read(t, "pillarWidth");
        self.pillar_rise.read(t, "pillarRise");
        self.pillar_fall.read(t, "pillarFall");
        self.pillar_lean.read(t, "pillarLean");
        self.pillar_waver.read(t, "pillarWaver");
        self.pillar_waver_rate.read(t, "pillarWaverRate");
        self.pillar_taper.read(t, "pillarTaper");
        self.pillar_bulge.read(t, "pillarBulge");
        self.pillar_noise_scale.read(t, "pillarNoiseScale");
        self.pillar_noise_speed.read(t, "pillarNoiseSpeed");
        self.pillar_erosion.read(t, "pillarErosion");
        self.pillar_opacity.read(t, "pillarOpacity");
        self.pillar_glow.read(t, "pillarGlow");
        self.pillar_soft_fade.read(t, "pillarSoftFade");
        self.color_pillar_a.read(t, "colorPillarA");
        self.color_pillar_b.read(t, "colorPillarB");
        self.color_pillar_c.read(t, "colorPillarC");
        self.color_pillar_d.read(t, "colorPillarD");
        self.pyre_width.read(t, "pyreWidth");
        self.pyre_height.read(t, "pyreHeight");
        self.pyre_slack.read(t, "pyreSlack");
        self.pyre_linger.read(t, "pyreLinger");
        self.pyre_steps.read(t, "pyreSteps");
        self.pyre_jitter.read(t, "pyreJitter");
        self.pyre_contact.read(t, "pyreContact");
        self.pyre_margin.read(t, "pyreMargin");
        self.pyre_round.read(t, "pyreRound");
        self.pyre_height_bias.read(t, "pyreHeightBias");
        self.pyre_feather.read(t, "pyreFeather");
        self.pyre_hollow.read(t, "pyreHollow");
        self.pyre_throat.read(t, "pyreThroat");
        self.pyre_density.read(t, "pyreDensity");
        self.pyre_density_curve.read(t, "pyreDensityCurve");
        self.pyre_softness.read(t, "pyreSoftness");
        self.pyre_noise_frequency.read(t, "pyreNoiseFrequency");
        self.pyre_noise_strength.read(t, "pyreNoiseStrength");
        self.pyre_noise_warp.read(t, "pyreNoiseWarp");
        self.pyre_octaves.read(t, "pyreOctaves");
        self.pyre_detail.read(t, "pyreDetail");
        self.pyre_flow_x.read(t, "pyreFlowX");
        self.pyre_flow_y.read(t, "pyreFlowY");
        self.pyre_flow_z.read(t, "pyreFlowZ");
        self.pyre_jet.read(t, "pyreJet");
        self.pyre_rise.read(t, "pyreRise");
        self.pyre_swirl.read(t, "pyreSwirl");
        self.pyre_flatten.read(t, "pyreFlatten");
        self.pyre_absorption.read(t, "pyreAbsorption");
        self.pyre_scatter.read(t, "pyreScatter");
        self.pyre_ambient.read(t, "pyreAmbient");
        self.pyre_anisotropy.read(t, "pyreAnisotropy");
        self.pyre_emission.read(t, "pyreEmission");
        self.pyre_emission_curve.read(t, "pyreEmissionCurve");
        self.pyre_shadow_taps.read(t, "pyreShadowTaps");
        self.pyre_shadow_strength.read(t, "pyreShadowStrength");
        self.pyre_shadow_length.read(t, "pyreShadowLength");
        self.pyre_opacity.read(t, "pyreOpacity");
        self.pyre_boil_rate.read(t, "pyreBoilRate");
        self.pyre_boil_scale.read(t, "pyreBoilScale");
        self.pyre_boil_size.read(t, "pyreBoilSize");
        self.pyre_boil_pop.read(t, "pyreBoilPop");
        self.pyre_boil_warp.read(t, "pyreBoilWarp");
        self.pyre_boil_depth.read(t, "pyreBoilDepth");
        self.pyre_boil_flash.read(t, "pyreBoilFlash");
        self.pyre_speck_density.read(t, "pyreSpeckDensity");
        self.pyre_speck_scale.read(t, "pyreSpeckScale");
        self.pyre_speck_size.read(t, "pyreSpeckSize");
        self.pyre_speck_glow.read(t, "pyreSpeckGlow");
        self.pyre_void_bite.read(t, "pyreVoidBite");
        self.pyre_color_core.read(t, "pyreColorCore");
        self.pyre_color_mid.read(t, "pyreColorMid");
        self.pyre_color_edge.read(t, "pyreColorEdge");
        self.pyre_color_deep.read(t, "pyreColorDeep");
        self.pyre_color_light.read(t, "pyreColorLight");
        self.pyre_color_event.read(t, "pyreColorEvent");
        self.pyre_color_speck.read(t, "pyreColorSpeck");
        self.lane_reach.read(t, "laneReach");
        self.lane_width.read(t, "laneWidth");
        self.lane_depth.read(t, "laneDepth");
        self.lane_lift.read(t, "laneLift");
        self.lane_thickness.read(t, "laneThickness");
        self.lane_edge.read(t, "laneEdge");
        self.lane_ragged.read(t, "laneRagged");
        self.lane_ragged_scale.read(t, "laneRaggedScale");
        self.lane_warp.read(t, "laneWarp");
        self.lane_relief.read(t, "laneRelief");
        self.lane_normal_step.read(t, "laneNormalStep");
        self.lane_ambient.read(t, "laneAmbient");
        self.lane_wrap.read(t, "laneWrap");
        self.lane_specular.read(t, "laneSpecular");
        self.lane_gloss.read(t, "laneGloss");
        self.lane_parallax.read(t, "laneParallax");
        self.lane_cell.read(t, "laneCell");
        self.lane_seam.read(t, "laneSeam");
        self.lane_sharp.read(t, "laneSharp");
        self.lane_detail.read(t, "laneDetail");
        self.lane_swirl.read(t, "laneSwirl");
        self.lane_mark_life.read(t, "laneMarkLife");
        self.lane_mark_radius.read(t, "laneMarkRadius");
        self.lane_height.read(t, "laneHeight");
        self.lane_emissive.read(t, "laneEmissive");
        self.lane_opacity.read(t, "laneOpacity");
        self.lane_depth_fade.read(t, "laneDepthFade");
        self.color_lane_base.read(t, "colorLaneBase");
        self.color_lane_edge.read(t, "colorLaneEdge");
        self.color_lane_glow.read(t, "colorLaneGlow");
        self.color_lane_deep.read(t, "colorLaneDeep");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_glow.read(t, "moteGlow");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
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
        self.spark_stamp.read(t, "sparkStamp");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.stamp_shake.read(t, "stampShake");
        self.shake_duration.read(t, "shakeDuration");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.rumble.read(t, "rumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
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
