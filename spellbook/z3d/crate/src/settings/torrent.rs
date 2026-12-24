//! Torrent's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `torrent.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Torrent {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hold_time: f32,
    pub fade_time: f32,
    pub open_time: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub hand_height: f32,
    pub surface_tilt: f32,
    pub surface_roll: f32,
    pub surface_height: f32,
    pub fan_concentration: f32,
    pub fan_reach: f32,
    pub fan_power: f32,
    pub fan_crown: f32,
    pub fan_crown_fall: f32,
    pub fan_fingers: f32,
    pub fan_finger_depth: f32,
    pub fan_finger_scale: f32,
    pub fan_finger_speed: f32,
    pub fan_ripple: f32,
    pub fan_ripple_scale: f32,
    pub fan_ripple_speed: f32,
    pub fan_thin: f32,
    pub fan_body: f32,
    pub fan_rim_width: f32,
    pub fan_rim_gain: f32,
    pub fan_fresnel: f32,
    pub fan_specular: f32,
    pub fan_gloss: f32,
    pub fan_opacity: f32,
    pub fan_glow: f32,
    pub fan_soft_fade: f32,
    pub color_sheet: Vec3,
    pub color_sheet_thin: Vec3,
    pub color_sheet_rim: Vec3,
    pub color_sheet_spray: Vec3,
    pub spray_rate: f32,
    pub spray_size: f32,
    pub spray_speed: f32,
    pub spray_speed_variance: f32,
    pub spray_lifetime: f32,
    pub spray_gravity: f32,
    pub spray_stretch: f32,
    pub spray_lift: f32,
    pub spray_jitter: f32,
    pub color_spray_a: Vec3,
    pub color_spray_b: Vec3,
    pub color_spray_c: Vec3,
    pub color_spray_d: Vec3,
    pub drop_rate: f32,
    pub drop_size: f32,
    pub drop_speed: f32,
    pub drop_lifetime: f32,
    pub drop_gravity: f32,
    pub color_drop_a: Vec3,
    pub color_drop_b: Vec3,
    pub color_drop_c: Vec3,
    pub color_drop_d: Vec3,
    pub mist_rate: f32,
    pub mist_size: f32,
    pub mist_speed: f32,
    pub mist_lifetime: f32,
    pub mist_rise: f32,
    pub mist_opacity: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub wet_radius: f32,
    pub wet_bias: f32,
    pub wet_height: f32,
    pub wet_edge: f32,
    pub wet_ragged: f32,
    pub wet_ragged_scale: f32,
    pub wet_warp: f32,
    pub wet_depth: f32,
    pub wet_lift: f32,
    pub wet_cell: f32,
    pub wet_flow: f32,
    pub wet_speed: f32,
    pub wet_detail: f32,
    pub wet_relief: f32,
    pub wet_normal_step: f32,
    pub wet_ambient: f32,
    pub wet_wrap: f32,
    pub wet_specular: f32,
    pub wet_gloss: f32,
    pub wet_opacity: f32,
    pub wet_emissive: f32,
    pub wet_grow: f32,
    pub wet_dry: f32,
    pub color_wet_base: Vec3,
    pub color_wet_edge: Vec3,
    pub color_wet_glow: Vec3,
    pub color_wet_deep: Vec3,
    pub foam_rate: f32,
    pub foam_radius: f32,
    pub foam_life: f32,
    pub foam_intensity: f32,
    pub color_foam_a: Vec3,
    pub color_foam_b: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub jet_radius: f32,
    pub jet_radius_near: f32,
    pub jet_radius_curve: f32,
    pub jet_flare: f32,
    pub jet_flare_width: f32,
    pub jet_throb: f32,
    pub jet_throb_scale: f32,
    pub jet_throb_speed: f32,
    pub jet_wander: f32,
    pub jet_wander_scale: f32,
    pub jet_wander_speed: f32,
    pub jet_ripple: f32,
    pub jet_ripple_bands: f32,
    pub jet_ripple_scale: f32,
    pub jet_ripple_speed: f32,
    pub jet_streak: f32,
    pub jet_streak_sharp: f32,
    pub jet_streak_scale: f32,
    pub jet_streak_bands: f32,
    pub jet_streak_glow: f32,
    pub jet_flow_speed: f32,
    pub jet_bands: f32,
    pub jet_band_sharp: f32,
    pub jet_band_depth: f32,
    pub jet_band_speed: f32,
    pub jet_core_width: f32,
    pub jet_core_fill: f32,
    pub jet_core_sharp: f32,
    pub jet_edge_power: f32,
    pub jet_sheath_width: f32,
    pub jet_sheath_rim: f32,
    pub jet_sheath_fill: f32,
    pub jet_sheath_opacity: f32,
    pub jet_halo_width: f32,
    pub jet_halo_rim: f32,
    pub jet_halo_opacity: f32,
    pub jet_muzzle_glow: f32,
    pub jet_muzzle_length: f32,
    pub jet_tip_glow: f32,
    pub jet_tip_length: f32,
    pub jet_wave_rate: f32,
    pub jet_wave_width: f32,
    pub jet_wave_amp: f32,
    pub jet_wave_gain: f32,
    pub jet_wave_curve: f32,
    pub jet_wave_roll: f32,
    pub jet_sag: f32,
    pub jet_crack_ratio: f32,
    pub jet_throat: f32,
    pub jet_skirt_flare: f32,
    pub jet_skirt_height: f32,
    pub jet_skirt_curve: f32,
    pub jet_mouth_flare: f32,
    pub jet_mouth_start: f32,
    pub jet_mouth_curve: f32,
    pub jet_spin: f32,
    pub jet_spin_twist: f32,
    pub jet_sway: f32,
    pub jet_sway_scale: f32,
    pub jet_sway_speed: f32,
    pub jet_sway_curve: f32,
    pub jet_tip_taper: f32,
    pub jet_meander: f32,
    pub jet_meander_turns: f32,
    pub jet_recoil_amp: f32,
    pub jet_recoil_freq: f32,
    pub jet_recoil_damp: f32,
    pub jet_recoil_sway: f32,
    pub jet_arc_height: f32,
    pub jet_arc_lateral: f32,
    pub jet_arc_bias: f32,
    pub jet_arc_curve: f32,
    pub jet_opacity: f32,
    pub jet_glow: f32,
    pub jet_soft_fade: f32,
    pub jet_color_core: Vec3,
    pub jet_color_inner: Vec3,
    pub jet_color_outer: Vec3,
    pub jet_color_halo: Vec3,
}

impl SpellSettings for Torrent {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.open_time.read(t, "openTime");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.hand_height.read(t, "handHeight");
        self.surface_tilt.read(t, "surfaceTilt");
        self.surface_roll.read(t, "surfaceRoll");
        self.surface_height.read(t, "surfaceHeight");
        self.fan_concentration.read(t, "fanConcentration");
        self.fan_reach.read(t, "fanReach");
        self.fan_power.read(t, "fanPower");
        self.fan_crown.read(t, "fanCrown");
        self.fan_crown_fall.read(t, "fanCrownFall");
        self.fan_fingers.read(t, "fanFingers");
        self.fan_finger_depth.read(t, "fanFingerDepth");
        self.fan_finger_scale.read(t, "fanFingerScale");
        self.fan_finger_speed.read(t, "fanFingerSpeed");
        self.fan_ripple.read(t, "fanRipple");
        self.fan_ripple_scale.read(t, "fanRippleScale");
        self.fan_ripple_speed.read(t, "fanRippleSpeed");
        self.fan_thin.read(t, "fanThin");
        self.fan_body.read(t, "fanBody");
        self.fan_rim_width.read(t, "fanRimWidth");
        self.fan_rim_gain.read(t, "fanRimGain");
        self.fan_fresnel.read(t, "fanFresnel");
        self.fan_specular.read(t, "fanSpecular");
        self.fan_gloss.read(t, "fanGloss");
        self.fan_opacity.read(t, "fanOpacity");
        self.fan_glow.read(t, "fanGlow");
        self.fan_soft_fade.read(t, "fanSoftFade");
        self.color_sheet.read(t, "colorSheet");
        self.color_sheet_thin.read(t, "colorSheetThin");
        self.color_sheet_rim.read(t, "colorSheetRim");
        self.color_sheet_spray.read(t, "colorSheetSpray");
        self.spray_rate.read(t, "sprayRate");
        self.spray_size.read(t, "spraySize");
        self.spray_speed.read(t, "spraySpeed");
        self.spray_speed_variance.read(t, "spraySpeedVariance");
        self.spray_lifetime.read(t, "sprayLifetime");
        self.spray_gravity.read(t, "sprayGravity");
        self.spray_stretch.read(t, "sprayStretch");
        self.spray_lift.read(t, "sprayLift");
        self.spray_jitter.read(t, "sprayJitter");
        self.color_spray_a.read(t, "colorSprayA");
        self.color_spray_b.read(t, "colorSprayB");
        self.color_spray_c.read(t, "colorSprayC");
        self.color_spray_d.read(t, "colorSprayD");
        self.drop_rate.read(t, "dropRate");
        self.drop_size.read(t, "dropSize");
        self.drop_speed.read(t, "dropSpeed");
        self.drop_lifetime.read(t, "dropLifetime");
        self.drop_gravity.read(t, "dropGravity");
        self.color_drop_a.read(t, "colorDropA");
        self.color_drop_b.read(t, "colorDropB");
        self.color_drop_c.read(t, "colorDropC");
        self.color_drop_d.read(t, "colorDropD");
        self.mist_rate.read(t, "mistRate");
        self.mist_size.read(t, "mistSize");
        self.mist_speed.read(t, "mistSpeed");
        self.mist_lifetime.read(t, "mistLifetime");
        self.mist_rise.read(t, "mistRise");
        self.mist_opacity.read(t, "mistOpacity");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.wet_radius.read(t, "wetRadius");
        self.wet_bias.read(t, "wetBias");
        self.wet_height.read(t, "wetHeight");
        self.wet_edge.read(t, "wetEdge");
        self.wet_ragged.read(t, "wetRagged");
        self.wet_ragged_scale.read(t, "wetRaggedScale");
        self.wet_warp.read(t, "wetWarp");
        self.wet_depth.read(t, "wetDepth");
        self.wet_lift.read(t, "wetLift");
        self.wet_cell.read(t, "wetCell");
        self.wet_flow.read(t, "wetFlow");
        self.wet_speed.read(t, "wetSpeed");
        self.wet_detail.read(t, "wetDetail");
        self.wet_relief.read(t, "wetRelief");
        self.wet_normal_step.read(t, "wetNormalStep");
        self.wet_ambient.read(t, "wetAmbient");
        self.wet_wrap.read(t, "wetWrap");
        self.wet_specular.read(t, "wetSpecular");
        self.wet_gloss.read(t, "wetGloss");
        self.wet_opacity.read(t, "wetOpacity");
        self.wet_emissive.read(t, "wetEmissive");
        self.wet_grow.read(t, "wetGrow");
        self.wet_dry.read(t, "wetDry");
        self.color_wet_base.read(t, "colorWetBase");
        self.color_wet_edge.read(t, "colorWetEdge");
        self.color_wet_glow.read(t, "colorWetGlow");
        self.color_wet_deep.read(t, "colorWetDeep");
        self.foam_rate.read(t, "foamRate");
        self.foam_radius.read(t, "foamRadius");
        self.foam_life.read(t, "foamLife");
        self.foam_intensity.read(t, "foamIntensity");
        self.color_foam_a.read(t, "colorFoamA");
        self.color_foam_b.read(t, "colorFoamB");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.jet_radius.read(t, "jetRadius");
        self.jet_radius_near.read(t, "jetRadiusNear");
        self.jet_radius_curve.read(t, "jetRadiusCurve");
        self.jet_flare.read(t, "jetFlare");
        self.jet_flare_width.read(t, "jetFlareWidth");
        self.jet_throb.read(t, "jetThrob");
        self.jet_throb_scale.read(t, "jetThrobScale");
        self.jet_throb_speed.read(t, "jetThrobSpeed");
        self.jet_wander.read(t, "jetWander");
        self.jet_wander_scale.read(t, "jetWanderScale");
        self.jet_wander_speed.read(t, "jetWanderSpeed");
        self.jet_ripple.read(t, "jetRipple");
        self.jet_ripple_bands.read(t, "jetRippleBands");
        self.jet_ripple_scale.read(t, "jetRippleScale");
        self.jet_ripple_speed.read(t, "jetRippleSpeed");
        self.jet_streak.read(t, "jetStreak");
        self.jet_streak_sharp.read(t, "jetStreakSharp");
        self.jet_streak_scale.read(t, "jetStreakScale");
        self.jet_streak_bands.read(t, "jetStreakBands");
        self.jet_streak_glow.read(t, "jetStreakGlow");
        self.jet_flow_speed.read(t, "jetFlowSpeed");
        self.jet_bands.read(t, "jetBands");
        self.jet_band_sharp.read(t, "jetBandSharp");
        self.jet_band_depth.read(t, "jetBandDepth");
        self.jet_band_speed.read(t, "jetBandSpeed");
        self.jet_core_width.read(t, "jetCoreWidth");
        self.jet_core_fill.read(t, "jetCoreFill");
        self.jet_core_sharp.read(t, "jetCoreSharp");
        self.jet_edge_power.read(t, "jetEdgePower");
        self.jet_sheath_width.read(t, "jetSheathWidth");
        self.jet_sheath_rim.read(t, "jetSheathRim");
        self.jet_sheath_fill.read(t, "jetSheathFill");
        self.jet_sheath_opacity.read(t, "jetSheathOpacity");
        self.jet_halo_width.read(t, "jetHaloWidth");
        self.jet_halo_rim.read(t, "jetHaloRim");
        self.jet_halo_opacity.read(t, "jetHaloOpacity");
        self.jet_muzzle_glow.read(t, "jetMuzzleGlow");
        self.jet_muzzle_length.read(t, "jetMuzzleLength");
        self.jet_tip_glow.read(t, "jetTipGlow");
        self.jet_tip_length.read(t, "jetTipLength");
        self.jet_wave_rate.read(t, "jetWaveRate");
        self.jet_wave_width.read(t, "jetWaveWidth");
        self.jet_wave_amp.read(t, "jetWaveAmp");
        self.jet_wave_gain.read(t, "jetWaveGain");
        self.jet_wave_curve.read(t, "jetWaveCurve");
        self.jet_wave_roll.read(t, "jetWaveRoll");
        self.jet_sag.read(t, "jetSag");
        self.jet_crack_ratio.read(t, "jetCrackRatio");
        self.jet_throat.read(t, "jetThroat");
        self.jet_skirt_flare.read(t, "jetSkirtFlare");
        self.jet_skirt_height.read(t, "jetSkirtHeight");
        self.jet_skirt_curve.read(t, "jetSkirtCurve");
        self.jet_mouth_flare.read(t, "jetMouthFlare");
        self.jet_mouth_start.read(t, "jetMouthStart");
        self.jet_mouth_curve.read(t, "jetMouthCurve");
        self.jet_spin.read(t, "jetSpin");
        self.jet_spin_twist.read(t, "jetSpinTwist");
        self.jet_sway.read(t, "jetSway");
        self.jet_sway_scale.read(t, "jetSwayScale");
        self.jet_sway_speed.read(t, "jetSwaySpeed");
        self.jet_sway_curve.read(t, "jetSwayCurve");
        self.jet_tip_taper.read(t, "jetTipTaper");
        self.jet_meander.read(t, "jetMeander");
        self.jet_meander_turns.read(t, "jetMeanderTurns");
        self.jet_recoil_amp.read(t, "jetRecoilAmp");
        self.jet_recoil_freq.read(t, "jetRecoilFreq");
        self.jet_recoil_damp.read(t, "jetRecoilDamp");
        self.jet_recoil_sway.read(t, "jetRecoilSway");
        self.jet_arc_height.read(t, "jetArcHeight");
        self.jet_arc_lateral.read(t, "jetArcLateral");
        self.jet_arc_bias.read(t, "jetArcBias");
        self.jet_arc_curve.read(t, "jetArcCurve");
        self.jet_opacity.read(t, "jetOpacity");
        self.jet_glow.read(t, "jetGlow");
        self.jet_soft_fade.read(t, "jetSoftFade");
        self.jet_color_core.read(t, "jetColorCore");
        self.jet_color_inner.read(t, "jetColorInner");
        self.jet_color_outer.read(t, "jetColorOuter");
        self.jet_color_halo.read(t, "jetColorHalo");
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
