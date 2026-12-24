//! Shatterlance's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `shatterlance.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Shatterlance {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub assembly: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub lance_length: f32,
    pub lance_radius: f32,
    pub lance_height: f32,
    pub lance_lean: f32,
    pub lance_roll: f32,
    pub hover_forward: f32,
    pub hover_bob: f32,
    pub hover_bob_speed: f32,
    pub form_length_curve: f32,
    pub form_radius_curve: f32,
    pub form_seed: f32,
    pub facets: f32,
    pub swell: f32,
    pub tail_width: f32,
    pub tip_curve: f32,
    pub flute: f32,
    pub flute_twist: f32,
    pub body_jitter: f32,
    pub depth_tint: f32,
    pub fresnel: f32,
    pub fresnel_power: f32,
    pub facet_sharp: f32,
    pub fracture: f32,
    pub fracture_scale: f32,
    pub veins: f32,
    pub vein_scale: f32,
    pub seam_glow: f32,
    pub seam_count: f32,
    pub seam_width: f32,
    pub seam_twist: f32,
    pub glint: f32,
    pub glint_scale: f32,
    pub glint_speed: f32,
    pub glow: f32,
    pub charge_glow: f32,
    pub opacity: f32,
    pub roughness: f32,
    pub env_intensity: f32,
    pub color_ice: Vec3,
    pub color_deep: Vec3,
    pub color_seam: Vec3,
    pub color_rim: Vec3,
    pub intake_count: f32,
    pub intake_sphere: f32,
    pub intake_spread: f32,
    pub intake_stagger: f32,
    pub intake_size: f32,
    pub intake_spin: f32,
    pub intake_ease: f32,
    pub intake_opacity: f32,
    pub intake_glow: f32,
    pub intake_rim: f32,
    pub intake_rim_power: f32,
    pub intake_shade: f32,
    pub intake_ambient: f32,
    pub color_intake_a: Vec3,
    pub color_intake_b: Vec3,
    pub color_intake_edge: Vec3,
    pub fragment_count: f32,
    pub frag_spawn_radius: f32,
    pub frag_spawn_height: f32,
    pub frag_inherit: f32,
    pub frag_size: f32,
    pub frag_size_jitter: f32,
    pub frag_speed: f32,
    pub frag_speed_jitter: f32,
    pub frag_spread: f32,
    pub frag_up_bias: f32,
    pub frag_gravity: f32,
    pub frag_drag: f32,
    pub frag_spin: f32,
    pub frag_spin_jitter: f32,
    pub frag_lifetime: f32,
    pub frag_shrink: f32,
    pub frag_shrink_power: f32,
    pub frag_floor: f32,
    pub frag_floor_spin: f32,
    pub frag_opacity: f32,
    pub frag_glow: f32,
    pub frag_rim: f32,
    pub frag_rim_power: f32,
    pub frag_shade: f32,
    pub frag_ambient: f32,
    pub frag_fade_start: f32,
    pub frag_soft: f32,
    pub color_frag_a: Vec3,
    pub color_frag_b: Vec3,
    pub color_frag_edge: Vec3,
    pub sheet_radius: f32,
    pub sheet_grow: f32,
    pub sheet_hold: f32,
    pub sheet_height: f32,
    pub sheet_cell: f32,
    pub sheet_cell_jitter: f32,
    pub sheet_seam: f32,
    pub sheet_thickness: f32,
    pub sheet_lift: f32,
    pub sheet_edge: f32,
    pub sheet_ragged: f32,
    pub sheet_ragged_scale: f32,
    pub sheet_warp: f32,
    pub sheet_relief: f32,
    pub sheet_normal_step: f32,
    pub sheet_ambient: f32,
    pub sheet_wrap: f32,
    pub sheet_specular: f32,
    pub sheet_gloss: f32,
    pub sheet_parallax: f32,
    pub sheet_detail: f32,
    pub sheet_emissive: f32,
    pub sheet_opacity: f32,
    pub sheet_depth_fade: f32,
    pub color_sheet_base: Vec3,
    pub color_sheet_edge: Vec3,
    pub color_sheet_glow: Vec3,
    pub color_sheet_deep: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_lifetime: f32,
    pub mote_shell: f32,
    pub mote_swirl: f32,
    pub mote_converge: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub chip_count: f32,
    pub chip_size: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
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
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub break_flash: f32,
    pub color_flash: Vec3,
    pub break_shake: f32,
    pub shake_duration: f32,
    pub charge_shake: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
}

impl SpellSettings for Shatterlance {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.assembly.read(t, "assembly");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.lance_length.read(t, "lanceLength");
        self.lance_radius.read(t, "lanceRadius");
        self.lance_height.read(t, "lanceHeight");
        self.lance_lean.read(t, "lanceLean");
        self.lance_roll.read(t, "lanceRoll");
        self.hover_forward.read(t, "hoverForward");
        self.hover_bob.read(t, "hoverBob");
        self.hover_bob_speed.read(t, "hoverBobSpeed");
        self.form_length_curve.read(t, "formLengthCurve");
        self.form_radius_curve.read(t, "formRadiusCurve");
        self.form_seed.read(t, "formSeed");
        self.facets.read(t, "facets");
        self.swell.read(t, "swell");
        self.tail_width.read(t, "tailWidth");
        self.tip_curve.read(t, "tipCurve");
        self.flute.read(t, "flute");
        self.flute_twist.read(t, "fluteTwist");
        self.body_jitter.read(t, "bodyJitter");
        self.depth_tint.read(t, "depthTint");
        self.fresnel.read(t, "fresnel");
        self.fresnel_power.read(t, "fresnelPower");
        self.facet_sharp.read(t, "facetSharp");
        self.fracture.read(t, "fracture");
        self.fracture_scale.read(t, "fractureScale");
        self.veins.read(t, "veins");
        self.vein_scale.read(t, "veinScale");
        self.seam_glow.read(t, "seamGlow");
        self.seam_count.read(t, "seamCount");
        self.seam_width.read(t, "seamWidth");
        self.seam_twist.read(t, "seamTwist");
        self.glint.read(t, "glint");
        self.glint_scale.read(t, "glintScale");
        self.glint_speed.read(t, "glintSpeed");
        self.glow.read(t, "glow");
        self.charge_glow.read(t, "chargeGlow");
        self.opacity.read(t, "opacity");
        self.roughness.read(t, "roughness");
        self.env_intensity.read(t, "envIntensity");
        self.color_ice.read(t, "colorIce");
        self.color_deep.read(t, "colorDeep");
        self.color_seam.read(t, "colorSeam");
        self.color_rim.read(t, "colorRim");
        self.intake_count.read(t, "intakeCount");
        self.intake_sphere.read(t, "intakeSphere");
        self.intake_spread.read(t, "intakeSpread");
        self.intake_stagger.read(t, "intakeStagger");
        self.intake_size.read(t, "intakeSize");
        self.intake_spin.read(t, "intakeSpin");
        self.intake_ease.read(t, "intakeEase");
        self.intake_opacity.read(t, "intakeOpacity");
        self.intake_glow.read(t, "intakeGlow");
        self.intake_rim.read(t, "intakeRim");
        self.intake_rim_power.read(t, "intakeRimPower");
        self.intake_shade.read(t, "intakeShade");
        self.intake_ambient.read(t, "intakeAmbient");
        self.color_intake_a.read(t, "colorIntakeA");
        self.color_intake_b.read(t, "colorIntakeB");
        self.color_intake_edge.read(t, "colorIntakeEdge");
        self.fragment_count.read(t, "fragmentCount");
        self.frag_spawn_radius.read(t, "fragSpawnRadius");
        self.frag_spawn_height.read(t, "fragSpawnHeight");
        self.frag_inherit.read(t, "fragInherit");
        self.frag_size.read(t, "fragSize");
        self.frag_size_jitter.read(t, "fragSizeJitter");
        self.frag_speed.read(t, "fragSpeed");
        self.frag_speed_jitter.read(t, "fragSpeedJitter");
        self.frag_spread.read(t, "fragSpread");
        self.frag_up_bias.read(t, "fragUpBias");
        self.frag_gravity.read(t, "fragGravity");
        self.frag_drag.read(t, "fragDrag");
        self.frag_spin.read(t, "fragSpin");
        self.frag_spin_jitter.read(t, "fragSpinJitter");
        self.frag_lifetime.read(t, "fragLifetime");
        self.frag_shrink.read(t, "fragShrink");
        self.frag_shrink_power.read(t, "fragShrinkPower");
        self.frag_floor.read(t, "fragFloor");
        self.frag_floor_spin.read(t, "fragFloorSpin");
        self.frag_opacity.read(t, "fragOpacity");
        self.frag_glow.read(t, "fragGlow");
        self.frag_rim.read(t, "fragRim");
        self.frag_rim_power.read(t, "fragRimPower");
        self.frag_shade.read(t, "fragShade");
        self.frag_ambient.read(t, "fragAmbient");
        self.frag_fade_start.read(t, "fragFadeStart");
        self.frag_soft.read(t, "fragSoft");
        self.color_frag_a.read(t, "colorFragA");
        self.color_frag_b.read(t, "colorFragB");
        self.color_frag_edge.read(t, "colorFragEdge");
        self.sheet_radius.read(t, "sheetRadius");
        self.sheet_grow.read(t, "sheetGrow");
        self.sheet_hold.read(t, "sheetHold");
        self.sheet_height.read(t, "sheetHeight");
        self.sheet_cell.read(t, "sheetCell");
        self.sheet_cell_jitter.read(t, "sheetCellJitter");
        self.sheet_seam.read(t, "sheetSeam");
        self.sheet_thickness.read(t, "sheetThickness");
        self.sheet_lift.read(t, "sheetLift");
        self.sheet_edge.read(t, "sheetEdge");
        self.sheet_ragged.read(t, "sheetRagged");
        self.sheet_ragged_scale.read(t, "sheetRaggedScale");
        self.sheet_warp.read(t, "sheetWarp");
        self.sheet_relief.read(t, "sheetRelief");
        self.sheet_normal_step.read(t, "sheetNormalStep");
        self.sheet_ambient.read(t, "sheetAmbient");
        self.sheet_wrap.read(t, "sheetWrap");
        self.sheet_specular.read(t, "sheetSpecular");
        self.sheet_gloss.read(t, "sheetGloss");
        self.sheet_parallax.read(t, "sheetParallax");
        self.sheet_detail.read(t, "sheetDetail");
        self.sheet_emissive.read(t, "sheetEmissive");
        self.sheet_opacity.read(t, "sheetOpacity");
        self.sheet_depth_fade.read(t, "sheetDepthFade");
        self.color_sheet_base.read(t, "colorSheetBase");
        self.color_sheet_edge.read(t, "colorSheetEdge");
        self.color_sheet_glow.read(t, "colorSheetGlow");
        self.color_sheet_deep.read(t, "colorSheetDeep");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_shell.read(t, "moteShell");
        self.mote_swirl.read(t, "moteSwirl");
        self.mote_converge.read(t, "moteConverge");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.chip_count.read(t, "chipCount");
        self.chip_size.read(t, "chipSize");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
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
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.break_flash.read(t, "breakFlash");
        self.color_flash.read(t, "colorFlash");
        self.break_shake.read(t, "breakShake");
        self.shake_duration.read(t, "shakeDuration");
        self.charge_shake.read(t, "chargeShake");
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
