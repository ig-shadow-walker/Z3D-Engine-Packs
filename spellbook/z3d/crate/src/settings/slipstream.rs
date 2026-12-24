//! Slipstream's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `slipstream.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Slipstream {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub blade_height: f32,
    pub cut_height: f32,
    pub end_height: f32,
    pub blade_lead: f32,
    pub blade_side: f32,
    pub refract_strength: f32,
    pub refract_cut: f32,
    pub refract_cut_sharp: f32,
    pub refract_grazing: f32,
    pub refract_edge_width: f32,
    pub refract_edge_gain: f32,
    pub refract_wake_depth: f32,
    pub refract_ripple: f32,
    pub refract_ripple_scale: f32,
    pub refract_ripple_speed: f32,
    pub refract_opacity: f32,
    pub refract_depth_reject: f32,
    pub refract_depth_fade: f32,
    pub refract_perspective: f32,
    pub refract_perspective_ref: f32,
    pub thread_radius: f32,
    pub thread_radius_near: f32,
    pub thread_radius_curve: f32,
    pub thread_flare: f32,
    pub thread_flare_width: f32,
    pub thread_throb: f32,
    pub thread_throb_scale: f32,
    pub thread_throb_speed: f32,
    pub thread_wander: f32,
    pub thread_wander_scale: f32,
    pub thread_wander_speed: f32,
    pub thread_ripple: f32,
    pub thread_ripple_bands: f32,
    pub thread_ripple_scale: f32,
    pub thread_ripple_speed: f32,
    pub thread_streak: f32,
    pub thread_streak_sharp: f32,
    pub thread_streak_scale: f32,
    pub thread_streak_bands: f32,
    pub thread_streak_glow: f32,
    pub thread_flow_speed: f32,
    pub thread_bands: f32,
    pub thread_band_sharp: f32,
    pub thread_band_depth: f32,
    pub thread_band_speed: f32,
    pub thread_core_width: f32,
    pub thread_core_fill: f32,
    pub thread_core_sharp: f32,
    pub thread_edge_power: f32,
    pub thread_sheath_width: f32,
    pub thread_sheath_rim: f32,
    pub thread_sheath_fill: f32,
    pub thread_sheath_opacity: f32,
    pub thread_halo_width: f32,
    pub thread_halo_rim: f32,
    pub thread_halo_opacity: f32,
    pub thread_muzzle_glow: f32,
    pub thread_muzzle_length: f32,
    pub thread_tip_glow: f32,
    pub thread_tip_length: f32,
    pub thread_opacity: f32,
    pub thread_glow: f32,
    pub thread_soft_fade: f32,
    pub thread_color_core: Vec3,
    pub thread_color_inner: Vec3,
    pub thread_color_outer: Vec3,
    pub thread_color_halo: Vec3,
    pub thread_wave_rate: f32,
    pub thread_wave_width: f32,
    pub thread_wave_amp: f32,
    pub thread_wave_gain: f32,
    pub thread_wave_curve: f32,
    pub thread_wave_roll: f32,
    pub thread_sag: f32,
    pub thread_crack_ratio: f32,
    pub thread_throat: f32,
    pub thread_skirt_flare: f32,
    pub thread_skirt_height: f32,
    pub thread_skirt_curve: f32,
    pub thread_mouth_flare: f32,
    pub thread_mouth_start: f32,
    pub thread_mouth_curve: f32,
    pub thread_spin: f32,
    pub thread_spin_twist: f32,
    pub thread_sway: f32,
    pub thread_sway_scale: f32,
    pub thread_sway_speed: f32,
    pub thread_sway_curve: f32,
    pub thread_tip_taper: f32,
    pub thread_meander: f32,
    pub thread_meander_turns: f32,
    pub thread_recoil_amp: f32,
    pub thread_recoil_freq: f32,
    pub thread_recoil_damp: f32,
    pub thread_recoil_sway: f32,
    pub thread_arc_height: f32,
    pub thread_arc_lateral: f32,
    pub thread_arc_bias: f32,
    pub thread_arc_curve: f32,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_spread: f32,
    pub dust_turbulence: f32,
    pub dust_cut: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub cut_flash: f32,
    pub color_cut_flash: Vec3,
    pub cut_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Slipstream {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.blade_height.read(t, "bladeHeight");
        self.cut_height.read(t, "cutHeight");
        self.end_height.read(t, "endHeight");
        self.blade_lead.read(t, "bladeLead");
        self.blade_side.read(t, "bladeSide");
        self.refract_strength.read(t, "refractStrength");
        self.refract_cut.read(t, "refractCut");
        self.refract_cut_sharp.read(t, "refractCutSharp");
        self.refract_grazing.read(t, "refractGrazing");
        self.refract_edge_width.read(t, "refractEdgeWidth");
        self.refract_edge_gain.read(t, "refractEdgeGain");
        self.refract_wake_depth.read(t, "refractWakeDepth");
        self.refract_ripple.read(t, "refractRipple");
        self.refract_ripple_scale.read(t, "refractRippleScale");
        self.refract_ripple_speed.read(t, "refractRippleSpeed");
        self.refract_opacity.read(t, "refractOpacity");
        self.refract_depth_reject.read(t, "refractDepthReject");
        self.refract_depth_fade.read(t, "refractDepthFade");
        self.refract_perspective.read(t, "refractPerspective");
        self.refract_perspective_ref.read(t, "refractPerspectiveRef");
        self.thread_radius.read(t, "threadRadius");
        self.thread_radius_near.read(t, "threadRadiusNear");
        self.thread_radius_curve.read(t, "threadRadiusCurve");
        self.thread_flare.read(t, "threadFlare");
        self.thread_flare_width.read(t, "threadFlareWidth");
        self.thread_throb.read(t, "threadThrob");
        self.thread_throb_scale.read(t, "threadThrobScale");
        self.thread_throb_speed.read(t, "threadThrobSpeed");
        self.thread_wander.read(t, "threadWander");
        self.thread_wander_scale.read(t, "threadWanderScale");
        self.thread_wander_speed.read(t, "threadWanderSpeed");
        self.thread_ripple.read(t, "threadRipple");
        self.thread_ripple_bands.read(t, "threadRippleBands");
        self.thread_ripple_scale.read(t, "threadRippleScale");
        self.thread_ripple_speed.read(t, "threadRippleSpeed");
        self.thread_streak.read(t, "threadStreak");
        self.thread_streak_sharp.read(t, "threadStreakSharp");
        self.thread_streak_scale.read(t, "threadStreakScale");
        self.thread_streak_bands.read(t, "threadStreakBands");
        self.thread_streak_glow.read(t, "threadStreakGlow");
        self.thread_flow_speed.read(t, "threadFlowSpeed");
        self.thread_bands.read(t, "threadBands");
        self.thread_band_sharp.read(t, "threadBandSharp");
        self.thread_band_depth.read(t, "threadBandDepth");
        self.thread_band_speed.read(t, "threadBandSpeed");
        self.thread_core_width.read(t, "threadCoreWidth");
        self.thread_core_fill.read(t, "threadCoreFill");
        self.thread_core_sharp.read(t, "threadCoreSharp");
        self.thread_edge_power.read(t, "threadEdgePower");
        self.thread_sheath_width.read(t, "threadSheathWidth");
        self.thread_sheath_rim.read(t, "threadSheathRim");
        self.thread_sheath_fill.read(t, "threadSheathFill");
        self.thread_sheath_opacity.read(t, "threadSheathOpacity");
        self.thread_halo_width.read(t, "threadHaloWidth");
        self.thread_halo_rim.read(t, "threadHaloRim");
        self.thread_halo_opacity.read(t, "threadHaloOpacity");
        self.thread_muzzle_glow.read(t, "threadMuzzleGlow");
        self.thread_muzzle_length.read(t, "threadMuzzleLength");
        self.thread_tip_glow.read(t, "threadTipGlow");
        self.thread_tip_length.read(t, "threadTipLength");
        self.thread_opacity.read(t, "threadOpacity");
        self.thread_glow.read(t, "threadGlow");
        self.thread_soft_fade.read(t, "threadSoftFade");
        self.thread_color_core.read(t, "threadColorCore");
        self.thread_color_inner.read(t, "threadColorInner");
        self.thread_color_outer.read(t, "threadColorOuter");
        self.thread_color_halo.read(t, "threadColorHalo");
        self.thread_wave_rate.read(t, "threadWaveRate");
        self.thread_wave_width.read(t, "threadWaveWidth");
        self.thread_wave_amp.read(t, "threadWaveAmp");
        self.thread_wave_gain.read(t, "threadWaveGain");
        self.thread_wave_curve.read(t, "threadWaveCurve");
        self.thread_wave_roll.read(t, "threadWaveRoll");
        self.thread_sag.read(t, "threadSag");
        self.thread_crack_ratio.read(t, "threadCrackRatio");
        self.thread_throat.read(t, "threadThroat");
        self.thread_skirt_flare.read(t, "threadSkirtFlare");
        self.thread_skirt_height.read(t, "threadSkirtHeight");
        self.thread_skirt_curve.read(t, "threadSkirtCurve");
        self.thread_mouth_flare.read(t, "threadMouthFlare");
        self.thread_mouth_start.read(t, "threadMouthStart");
        self.thread_mouth_curve.read(t, "threadMouthCurve");
        self.thread_spin.read(t, "threadSpin");
        self.thread_spin_twist.read(t, "threadSpinTwist");
        self.thread_sway.read(t, "threadSway");
        self.thread_sway_scale.read(t, "threadSwayScale");
        self.thread_sway_speed.read(t, "threadSwaySpeed");
        self.thread_sway_curve.read(t, "threadSwayCurve");
        self.thread_tip_taper.read(t, "threadTipTaper");
        self.thread_meander.read(t, "threadMeander");
        self.thread_meander_turns.read(t, "threadMeanderTurns");
        self.thread_recoil_amp.read(t, "threadRecoilAmp");
        self.thread_recoil_freq.read(t, "threadRecoilFreq");
        self.thread_recoil_damp.read(t, "threadRecoilDamp");
        self.thread_recoil_sway.read(t, "threadRecoilSway");
        self.thread_arc_height.read(t, "threadArcHeight");
        self.thread_arc_lateral.read(t, "threadArcLateral");
        self.thread_arc_bias.read(t, "threadArcBias");
        self.thread_arc_curve.read(t, "threadArcCurve");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_spread.read(t, "dustSpread");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.dust_cut.read(t, "dustCut");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.cut_flash.read(t, "cutFlash");
        self.color_cut_flash.read(t, "colorCutFlash");
        self.cut_shake.read(t, "cutShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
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
