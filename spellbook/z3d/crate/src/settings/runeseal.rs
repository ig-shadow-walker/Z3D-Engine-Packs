//! Runic Seal's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `runeseal.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Runeseal {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub inscribe_time: f32,
    pub ignite_time: f32,
    pub discharge_time: f32,
    pub hold_time: f32,
    pub fade_time: f32,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub scribe_lift: f32,
    pub scribe_rate: f32,
    pub seal_height: f32,
    pub rings: f32,
    pub ring_inner: f32,
    pub glyph_size: f32,
    pub glyph_stroke: f32,
    pub glyph_gap: f32,
    pub spin: f32,
    pub spin_falloff: f32,
    pub rule: f32,
    pub arm_start: f32,
    pub arm_radius: f32,
    pub arm_sides: f32,
    pub arm_tangent: f32,
    pub arm_stroke: f32,
    pub arm_phase: f32,
    pub arm_spin: f32,
    pub tick_count: f32,
    pub tick_radius: f32,
    pub tick_length: f32,
    pub tick_stroke: f32,
    pub tick_major: f32,
    pub tick_major_len: f32,
    pub sigil_start: f32,
    pub sigil_radius: f32,
    pub sigil_size: f32,
    pub sigil_arms: f32,
    pub sigil_stroke: f32,
    pub sigil_ring: f32,
    pub sigil_spin: f32,
    pub incision: f32,
    pub incision_width: f32,
    pub relief: f32,
    pub ambient: f32,
    pub wrap: f32,
    pub specular: f32,
    pub gloss: f32,
    pub seal_edge: f32,
    pub seal_ragged: f32,
    pub seal_ragged_scale: f32,
    pub seal_warp: f32,
    pub seal_emissive: f32,
    pub seal_opacity: f32,
    pub seal_depth_fade: f32,
    pub color_ink: Vec3,
    pub color_rule: Vec3,
    pub color_fire: Vec3,
    pub color_char: Vec3,
    pub column_height: f32,
    pub column_rise: f32,
    pub column_collapse: f32,
    pub column_radius: f32,
    pub column_radius_near: f32,
    pub column_radius_curve: f32,
    pub column_flare: f32,
    pub column_flare_width: f32,
    pub column_throb: f32,
    pub column_throb_scale: f32,
    pub column_throb_speed: f32,
    pub column_wander: f32,
    pub column_wander_scale: f32,
    pub column_wander_speed: f32,
    pub column_ripple: f32,
    pub column_ripple_bands: f32,
    pub column_ripple_scale: f32,
    pub column_ripple_speed: f32,
    pub column_streak: f32,
    pub column_streak_sharp: f32,
    pub column_streak_scale: f32,
    pub column_streak_bands: f32,
    pub column_streak_glow: f32,
    pub column_flow_speed: f32,
    pub column_bands: f32,
    pub column_band_sharp: f32,
    pub column_band_depth: f32,
    pub column_band_speed: f32,
    pub column_core_width: f32,
    pub column_core_fill: f32,
    pub column_core_sharp: f32,
    pub column_edge_power: f32,
    pub column_sheath_width: f32,
    pub column_sheath_rim: f32,
    pub column_sheath_fill: f32,
    pub column_sheath_opacity: f32,
    pub column_halo_width: f32,
    pub column_halo_rim: f32,
    pub column_halo_opacity: f32,
    pub column_muzzle_glow: f32,
    pub column_muzzle_length: f32,
    pub column_tip_glow: f32,
    pub column_tip_length: f32,
    pub column_wave_rate: f32,
    pub column_wave_width: f32,
    pub column_wave_amp: f32,
    pub column_wave_gain: f32,
    pub column_wave_curve: f32,
    pub column_wave_roll: f32,
    pub column_sag: f32,
    pub column_crack_ratio: f32,
    pub column_throat: f32,
    pub column_skirt_flare: f32,
    pub column_skirt_height: f32,
    pub column_skirt_curve: f32,
    pub column_mouth_flare: f32,
    pub column_mouth_start: f32,
    pub column_mouth_curve: f32,
    pub column_spin: f32,
    pub column_spin_twist: f32,
    pub column_sway: f32,
    pub column_sway_scale: f32,
    pub column_sway_speed: f32,
    pub column_sway_curve: f32,
    pub column_tip_taper: f32,
    pub column_meander: f32,
    pub column_meander_turns: f32,
    pub column_recoil_amp: f32,
    pub column_recoil_freq: f32,
    pub column_recoil_damp: f32,
    pub column_recoil_sway: f32,
    pub column_arc_height: f32,
    pub column_arc_lateral: f32,
    pub column_arc_bias: f32,
    pub column_arc_curve: f32,
    pub column_opacity: f32,
    pub column_glow: f32,
    pub column_soft_fade: f32,
    pub column_color_core: Vec3,
    pub column_color_inner: Vec3,
    pub column_color_outer: Vec3,
    pub column_color_halo: Vec3,
    pub wave_radius: f32,
    pub wave_radius_end: f32,
    pub wave_expand: f32,
    pub wave_height: f32,
    pub wave_span: f32,
    pub wave_lift: f32,
    pub wave_displace: f32,
    pub wave_noise_scale: f32,
    pub wave_noise_speed: f32,
    pub wave_turbulence: f32,
    pub wave_fill: f32,
    pub wave_rim: f32,
    pub wave_rim_power: f32,
    pub wave_seal: f32,
    pub wave_seal_width: f32,
    pub wave_edge: f32,
    pub wave_edge_width: f32,
    pub wave_cone_curve: f32,
    pub wave_dissolve: f32,
    pub wave_rings: f32,
    pub wave_spacing: f32,
    pub wave_ring_speed: f32,
    pub wave_ring_thickness: f32,
    pub wave_ring_sharp: f32,
    pub wave_reflect: f32,
    pub wave_standing: f32,
    pub wave_swell: f32,
    pub wave_corona_reach: f32,
    pub wave_corona: f32,
    pub wave_corona_length: f32,
    pub wave_corona_scale: f32,
    pub wave_corona_warp: f32,
    pub wave_corona_speed: f32,
    pub wave_corona_sharp: f32,
    pub wave_granule: f32,
    pub wave_granule_scale: f32,
    pub wave_rim_width: f32,
    pub wave_opacity: f32,
    pub wave_glow: f32,
    pub wave_soft_fade: f32,
    pub wave_color_body: Vec3,
    pub wave_color_rim: Vec3,
    pub wave_color_edge: Vec3,
    pub wave_color_corona: Vec3,
    pub ember_rate: f32,
    pub ember_discharge_rate: f32,
    pub ember_size: f32,
    pub ember_speed: f32,
    pub ember_lifetime: f32,
    pub ember_rise: f32,
    pub ember_stretch: f32,
    pub ember_inset: f32,
    pub color_ember_a: Vec3,
    pub color_ember_b: Vec3,
    pub color_ember_c: Vec3,
    pub color_ember_d: Vec3,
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
    pub smoke_rate: f32,
    pub smoke_size: f32,
    pub smoke_speed: f32,
    pub smoke_lifetime: f32,
    pub smoke_opacity: f32,
    pub smoke_rise: f32,
    pub color_smoke_a: Vec3,
    pub color_smoke_b: Vec3,
    pub color_smoke_c: Vec3,
    pub color_smoke_d: Vec3,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub color_scorch: Vec3,
    pub color_soot: Vec3,
    pub ignite_flash: f32,
    pub color_ignite_flash: Vec3,
    pub discharge_flash: f32,
    pub color_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_embers: f32,
    pub burst_smoke: f32,
    pub discharge_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_height: f32,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
}

impl SpellSettings for Runeseal {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.inscribe_time.read(t, "inscribeTime");
        self.ignite_time.read(t, "igniteTime");
        self.discharge_time.read(t, "dischargeTime");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.scribe_lift.read(t, "scribeLift");
        self.scribe_rate.read(t, "scribeRate");
        self.seal_height.read(t, "sealHeight");
        self.rings.read(t, "rings");
        self.ring_inner.read(t, "ringInner");
        self.glyph_size.read(t, "glyphSize");
        self.glyph_stroke.read(t, "glyphStroke");
        self.glyph_gap.read(t, "glyphGap");
        self.spin.read(t, "spin");
        self.spin_falloff.read(t, "spinFalloff");
        self.rule.read(t, "rule");
        self.arm_start.read(t, "armStart");
        self.arm_radius.read(t, "armRadius");
        self.arm_sides.read(t, "armSides");
        self.arm_tangent.read(t, "armTangent");
        self.arm_stroke.read(t, "armStroke");
        self.arm_phase.read(t, "armPhase");
        self.arm_spin.read(t, "armSpin");
        self.tick_count.read(t, "tickCount");
        self.tick_radius.read(t, "tickRadius");
        self.tick_length.read(t, "tickLength");
        self.tick_stroke.read(t, "tickStroke");
        self.tick_major.read(t, "tickMajor");
        self.tick_major_len.read(t, "tickMajorLen");
        self.sigil_start.read(t, "sigilStart");
        self.sigil_radius.read(t, "sigilRadius");
        self.sigil_size.read(t, "sigilSize");
        self.sigil_arms.read(t, "sigilArms");
        self.sigil_stroke.read(t, "sigilStroke");
        self.sigil_ring.read(t, "sigilRing");
        self.sigil_spin.read(t, "sigilSpin");
        self.incision.read(t, "incision");
        self.incision_width.read(t, "incisionWidth");
        self.relief.read(t, "relief");
        self.ambient.read(t, "ambient");
        self.wrap.read(t, "wrap");
        self.specular.read(t, "specular");
        self.gloss.read(t, "gloss");
        self.seal_edge.read(t, "sealEdge");
        self.seal_ragged.read(t, "sealRagged");
        self.seal_ragged_scale.read(t, "sealRaggedScale");
        self.seal_warp.read(t, "sealWarp");
        self.seal_emissive.read(t, "sealEmissive");
        self.seal_opacity.read(t, "sealOpacity");
        self.seal_depth_fade.read(t, "sealDepthFade");
        self.color_ink.read(t, "colorInk");
        self.color_rule.read(t, "colorRule");
        self.color_fire.read(t, "colorFire");
        self.color_char.read(t, "colorChar");
        self.column_height.read(t, "columnHeight");
        self.column_rise.read(t, "columnRise");
        self.column_collapse.read(t, "columnCollapse");
        self.column_radius.read(t, "columnRadius");
        self.column_radius_near.read(t, "columnRadiusNear");
        self.column_radius_curve.read(t, "columnRadiusCurve");
        self.column_flare.read(t, "columnFlare");
        self.column_flare_width.read(t, "columnFlareWidth");
        self.column_throb.read(t, "columnThrob");
        self.column_throb_scale.read(t, "columnThrobScale");
        self.column_throb_speed.read(t, "columnThrobSpeed");
        self.column_wander.read(t, "columnWander");
        self.column_wander_scale.read(t, "columnWanderScale");
        self.column_wander_speed.read(t, "columnWanderSpeed");
        self.column_ripple.read(t, "columnRipple");
        self.column_ripple_bands.read(t, "columnRippleBands");
        self.column_ripple_scale.read(t, "columnRippleScale");
        self.column_ripple_speed.read(t, "columnRippleSpeed");
        self.column_streak.read(t, "columnStreak");
        self.column_streak_sharp.read(t, "columnStreakSharp");
        self.column_streak_scale.read(t, "columnStreakScale");
        self.column_streak_bands.read(t, "columnStreakBands");
        self.column_streak_glow.read(t, "columnStreakGlow");
        self.column_flow_speed.read(t, "columnFlowSpeed");
        self.column_bands.read(t, "columnBands");
        self.column_band_sharp.read(t, "columnBandSharp");
        self.column_band_depth.read(t, "columnBandDepth");
        self.column_band_speed.read(t, "columnBandSpeed");
        self.column_core_width.read(t, "columnCoreWidth");
        self.column_core_fill.read(t, "columnCoreFill");
        self.column_core_sharp.read(t, "columnCoreSharp");
        self.column_edge_power.read(t, "columnEdgePower");
        self.column_sheath_width.read(t, "columnSheathWidth");
        self.column_sheath_rim.read(t, "columnSheathRim");
        self.column_sheath_fill.read(t, "columnSheathFill");
        self.column_sheath_opacity.read(t, "columnSheathOpacity");
        self.column_halo_width.read(t, "columnHaloWidth");
        self.column_halo_rim.read(t, "columnHaloRim");
        self.column_halo_opacity.read(t, "columnHaloOpacity");
        self.column_muzzle_glow.read(t, "columnMuzzleGlow");
        self.column_muzzle_length.read(t, "columnMuzzleLength");
        self.column_tip_glow.read(t, "columnTipGlow");
        self.column_tip_length.read(t, "columnTipLength");
        self.column_wave_rate.read(t, "columnWaveRate");
        self.column_wave_width.read(t, "columnWaveWidth");
        self.column_wave_amp.read(t, "columnWaveAmp");
        self.column_wave_gain.read(t, "columnWaveGain");
        self.column_wave_curve.read(t, "columnWaveCurve");
        self.column_wave_roll.read(t, "columnWaveRoll");
        self.column_sag.read(t, "columnSag");
        self.column_crack_ratio.read(t, "columnCrackRatio");
        self.column_throat.read(t, "columnThroat");
        self.column_skirt_flare.read(t, "columnSkirtFlare");
        self.column_skirt_height.read(t, "columnSkirtHeight");
        self.column_skirt_curve.read(t, "columnSkirtCurve");
        self.column_mouth_flare.read(t, "columnMouthFlare");
        self.column_mouth_start.read(t, "columnMouthStart");
        self.column_mouth_curve.read(t, "columnMouthCurve");
        self.column_spin.read(t, "columnSpin");
        self.column_spin_twist.read(t, "columnSpinTwist");
        self.column_sway.read(t, "columnSway");
        self.column_sway_scale.read(t, "columnSwayScale");
        self.column_sway_speed.read(t, "columnSwaySpeed");
        self.column_sway_curve.read(t, "columnSwayCurve");
        self.column_tip_taper.read(t, "columnTipTaper");
        self.column_meander.read(t, "columnMeander");
        self.column_meander_turns.read(t, "columnMeanderTurns");
        self.column_recoil_amp.read(t, "columnRecoilAmp");
        self.column_recoil_freq.read(t, "columnRecoilFreq");
        self.column_recoil_damp.read(t, "columnRecoilDamp");
        self.column_recoil_sway.read(t, "columnRecoilSway");
        self.column_arc_height.read(t, "columnArcHeight");
        self.column_arc_lateral.read(t, "columnArcLateral");
        self.column_arc_bias.read(t, "columnArcBias");
        self.column_arc_curve.read(t, "columnArcCurve");
        self.column_opacity.read(t, "columnOpacity");
        self.column_glow.read(t, "columnGlow");
        self.column_soft_fade.read(t, "columnSoftFade");
        self.column_color_core.read(t, "columnColorCore");
        self.column_color_inner.read(t, "columnColorInner");
        self.column_color_outer.read(t, "columnColorOuter");
        self.column_color_halo.read(t, "columnColorHalo");
        self.wave_radius.read(t, "waveRadius");
        self.wave_radius_end.read(t, "waveRadiusEnd");
        self.wave_expand.read(t, "waveExpand");
        self.wave_height.read(t, "waveHeight");
        self.wave_span.read(t, "waveSpan");
        self.wave_lift.read(t, "waveLift");
        self.wave_displace.read(t, "waveDisplace");
        self.wave_noise_scale.read(t, "waveNoiseScale");
        self.wave_noise_speed.read(t, "waveNoiseSpeed");
        self.wave_turbulence.read(t, "waveTurbulence");
        self.wave_fill.read(t, "waveFill");
        self.wave_rim.read(t, "waveRim");
        self.wave_rim_power.read(t, "waveRimPower");
        self.wave_seal.read(t, "waveSeal");
        self.wave_seal_width.read(t, "waveSealWidth");
        self.wave_edge.read(t, "waveEdge");
        self.wave_edge_width.read(t, "waveEdgeWidth");
        self.wave_cone_curve.read(t, "waveConeCurve");
        self.wave_dissolve.read(t, "waveDissolve");
        self.wave_rings.read(t, "waveRings");
        self.wave_spacing.read(t, "waveSpacing");
        self.wave_ring_speed.read(t, "waveRingSpeed");
        self.wave_ring_thickness.read(t, "waveRingThickness");
        self.wave_ring_sharp.read(t, "waveRingSharp");
        self.wave_reflect.read(t, "waveReflect");
        self.wave_standing.read(t, "waveStanding");
        self.wave_swell.read(t, "waveSwell");
        self.wave_corona_reach.read(t, "waveCoronaReach");
        self.wave_corona.read(t, "waveCorona");
        self.wave_corona_length.read(t, "waveCoronaLength");
        self.wave_corona_scale.read(t, "waveCoronaScale");
        self.wave_corona_warp.read(t, "waveCoronaWarp");
        self.wave_corona_speed.read(t, "waveCoronaSpeed");
        self.wave_corona_sharp.read(t, "waveCoronaSharp");
        self.wave_granule.read(t, "waveGranule");
        self.wave_granule_scale.read(t, "waveGranuleScale");
        self.wave_rim_width.read(t, "waveRimWidth");
        self.wave_opacity.read(t, "waveOpacity");
        self.wave_glow.read(t, "waveGlow");
        self.wave_soft_fade.read(t, "waveSoftFade");
        self.wave_color_body.read(t, "waveColorBody");
        self.wave_color_rim.read(t, "waveColorRim");
        self.wave_color_edge.read(t, "waveColorEdge");
        self.wave_color_corona.read(t, "waveColorCorona");
        self.ember_rate.read(t, "emberRate");
        self.ember_discharge_rate.read(t, "emberDischargeRate");
        self.ember_size.read(t, "emberSize");
        self.ember_speed.read(t, "emberSpeed");
        self.ember_lifetime.read(t, "emberLifetime");
        self.ember_rise.read(t, "emberRise");
        self.ember_stretch.read(t, "emberStretch");
        self.ember_inset.read(t, "emberInset");
        self.color_ember_a.read(t, "colorEmberA");
        self.color_ember_b.read(t, "colorEmberB");
        self.color_ember_c.read(t, "colorEmberC");
        self.color_ember_d.read(t, "colorEmberD");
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
        self.smoke_rate.read(t, "smokeRate");
        self.smoke_size.read(t, "smokeSize");
        self.smoke_speed.read(t, "smokeSpeed");
        self.smoke_lifetime.read(t, "smokeLifetime");
        self.smoke_opacity.read(t, "smokeOpacity");
        self.smoke_rise.read(t, "smokeRise");
        self.color_smoke_a.read(t, "colorSmokeA");
        self.color_smoke_b.read(t, "colorSmokeB");
        self.color_smoke_c.read(t, "colorSmokeC");
        self.color_smoke_d.read(t, "colorSmokeD");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.color_scorch.read(t, "colorScorch");
        self.color_soot.read(t, "colorSoot");
        self.ignite_flash.read(t, "igniteFlash");
        self.color_ignite_flash.read(t, "colorIgniteFlash");
        self.discharge_flash.read(t, "dischargeFlash");
        self.color_flash.read(t, "colorFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_embers.read(t, "burstEmbers");
        self.burst_smoke.read(t, "burstSmoke");
        self.discharge_shake.read(t, "dischargeShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_height.read(t, "lightHeight");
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
