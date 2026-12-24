//! Verdant Lash's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `vinelash.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Vinelash {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub end_height: f32,
    pub vine_radius: f32,
    pub vine_radius_near: f32,
    pub vine_radius_curve: f32,
    pub vine_flare: f32,
    pub vine_flare_width: f32,
    pub vine_throb: f32,
    pub vine_throb_scale: f32,
    pub vine_throb_speed: f32,
    pub vine_wander: f32,
    pub vine_wander_scale: f32,
    pub vine_wander_speed: f32,
    pub vine_ripple: f32,
    pub vine_ripple_bands: f32,
    pub vine_ripple_scale: f32,
    pub vine_ripple_speed: f32,
    pub vine_streak: f32,
    pub vine_streak_sharp: f32,
    pub vine_streak_scale: f32,
    pub vine_streak_bands: f32,
    pub vine_streak_glow: f32,
    pub vine_flow_speed: f32,
    pub vine_bands: f32,
    pub vine_band_sharp: f32,
    pub vine_band_depth: f32,
    pub vine_band_speed: f32,
    pub vine_core_width: f32,
    pub vine_core_fill: f32,
    pub vine_core_sharp: f32,
    pub vine_edge_power: f32,
    pub vine_sheath_width: f32,
    pub vine_sheath_rim: f32,
    pub vine_sheath_fill: f32,
    pub vine_sheath_opacity: f32,
    pub vine_halo_width: f32,
    pub vine_halo_rim: f32,
    pub vine_halo_opacity: f32,
    pub vine_muzzle_glow: f32,
    pub vine_muzzle_length: f32,
    pub vine_tip_glow: f32,
    pub vine_tip_length: f32,
    pub vine_wave_rate: f32,
    pub vine_wave_width: f32,
    pub vine_wave_amp: f32,
    pub vine_wave_gain: f32,
    pub vine_wave_curve: f32,
    pub vine_wave_roll: f32,
    pub vine_sag: f32,
    pub vine_crack_ratio: f32,
    pub vine_throat: f32,
    pub vine_skirt_flare: f32,
    pub vine_skirt_height: f32,
    pub vine_skirt_curve: f32,
    pub vine_mouth_flare: f32,
    pub vine_mouth_start: f32,
    pub vine_mouth_curve: f32,
    pub vine_spin: f32,
    pub vine_spin_twist: f32,
    pub vine_sway: f32,
    pub vine_sway_scale: f32,
    pub vine_sway_speed: f32,
    pub vine_sway_curve: f32,
    pub vine_tip_taper: f32,
    pub vine_meander: f32,
    pub vine_meander_turns: f32,
    pub vine_recoil_amp: f32,
    pub vine_recoil_freq: f32,
    pub vine_recoil_damp: f32,
    pub vine_recoil_sway: f32,
    pub vine_arc_height: f32,
    pub vine_arc_lateral: f32,
    pub vine_arc_bias: f32,
    pub vine_arc_curve: f32,
    pub vine_opacity: f32,
    pub vine_glow: f32,
    pub vine_soft_fade: f32,
    pub vine_color_core: Vec3,
    pub vine_color_inner: Vec3,
    pub vine_color_outer: Vec3,
    pub vine_color_halo: Vec3,
    pub bark_scale: f32,
    pub bark_swell: f32,
    pub bark_nodes: f32,
    pub bark_ridge: f32,
    pub bark_ridge_scale: f32,
    pub bark_ridge_bands: f32,
    pub bark_grain: f32,
    pub bark_grain_scale: f32,
    pub bark_grain_bands: f32,
    pub bark_depth: f32,
    pub bark_roughness: f32,
    pub bark_roughness_wet: f32,
    pub bark_env: f32,
    pub sap_glow: f32,
    pub sap_pulse: f32,
    pub sap_pulse_scale: f32,
    pub sap_pulse_speed: f32,
    pub sheen: f32,
    pub sheen_power: f32,
    pub glisten: f32,
    pub glisten_scale: f32,
    pub glisten_speed: f32,
    pub wither_darken: f32,
    pub color_bark: Vec3,
    pub color_bark_deep: Vec3,
    pub color_sap: Vec3,
    pub color_sheen: Vec3,
    pub color_wither: Vec3,
    pub leaf_count: f32,
    pub leaf_size: f32,
    pub leaf_aspect: f32,
    pub leaf_size_jitter: f32,
    pub leaf_curl: f32,
    pub leaf_bank: f32,
    pub leaf_bank_max: f32,
    pub leaf_fold: f32,
    pub leaf_flap_rate: f32,
    pub leaf_lattice_x: f32,
    pub leaf_lattice_y: f32,
    pub leaf_lattice_z: f32,
    pub leaf_spacing_side: f32,
    pub leaf_spacing_up: f32,
    pub leaf_span: f32,
    pub leaf_jitter: f32,
    pub leaf_churn: f32,
    pub leaf_breathe: f32,
    pub leaf_breathe_rate: f32,
    pub leaf_wander: f32,
    pub leaf_wander_scale: f32,
    pub leaf_wander_speed: f32,
    pub leaf_gather: f32,
    pub leaf_lead_rise: f32,
    pub leaf_reveal_spread: f32,
    pub leaf_billboard: f32,
    pub leaf_edge_stretch: f32,
    pub leaf_edge_gain: f32,
    pub leaf_lit: f32,
    pub leaf_tint: f32,
    pub leaf_tint_jitter: f32,
    pub leaf_tint_along: f32,
    pub leaf_opacity: f32,
    pub leaf_glow: f32,
    pub leaf_soft_fade: f32,
    pub color_leaf_a: Vec3,
    pub color_leaf_b: Vec3,
    pub color_leaf_c: Vec3,
    pub color_leaf_d: Vec3,
    pub strip_threshold: f32,
    pub strip_rate: f32,
    pub strip_burst: f32,
    pub strip_fade: f32,
    pub snap_shake: f32,
    pub shake_duration: f32,
    pub snap_flash: f32,
    pub rumble: f32,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub dust_radius: f32,
    pub dust_life: f32,
    pub dust_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_snap_flash: Vec3,
    pub color_dust: Vec3,
    pub torn_size: f32,
    pub torn_speed: f32,
    pub torn_lifetime: f32,
    pub torn_gravity: f32,
    pub torn_spin: f32,
    pub color_torn_a: Vec3,
    pub color_torn_b: Vec3,
    pub color_torn_c: Vec3,
    pub color_torn_d: Vec3,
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
    pub chip_rate: f32,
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
}

impl SpellSettings for Vinelash {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.end_height.read(t, "endHeight");
        self.vine_radius.read(t, "vineRadius");
        self.vine_radius_near.read(t, "vineRadiusNear");
        self.vine_radius_curve.read(t, "vineRadiusCurve");
        self.vine_flare.read(t, "vineFlare");
        self.vine_flare_width.read(t, "vineFlareWidth");
        self.vine_throb.read(t, "vineThrob");
        self.vine_throb_scale.read(t, "vineThrobScale");
        self.vine_throb_speed.read(t, "vineThrobSpeed");
        self.vine_wander.read(t, "vineWander");
        self.vine_wander_scale.read(t, "vineWanderScale");
        self.vine_wander_speed.read(t, "vineWanderSpeed");
        self.vine_ripple.read(t, "vineRipple");
        self.vine_ripple_bands.read(t, "vineRippleBands");
        self.vine_ripple_scale.read(t, "vineRippleScale");
        self.vine_ripple_speed.read(t, "vineRippleSpeed");
        self.vine_streak.read(t, "vineStreak");
        self.vine_streak_sharp.read(t, "vineStreakSharp");
        self.vine_streak_scale.read(t, "vineStreakScale");
        self.vine_streak_bands.read(t, "vineStreakBands");
        self.vine_streak_glow.read(t, "vineStreakGlow");
        self.vine_flow_speed.read(t, "vineFlowSpeed");
        self.vine_bands.read(t, "vineBands");
        self.vine_band_sharp.read(t, "vineBandSharp");
        self.vine_band_depth.read(t, "vineBandDepth");
        self.vine_band_speed.read(t, "vineBandSpeed");
        self.vine_core_width.read(t, "vineCoreWidth");
        self.vine_core_fill.read(t, "vineCoreFill");
        self.vine_core_sharp.read(t, "vineCoreSharp");
        self.vine_edge_power.read(t, "vineEdgePower");
        self.vine_sheath_width.read(t, "vineSheathWidth");
        self.vine_sheath_rim.read(t, "vineSheathRim");
        self.vine_sheath_fill.read(t, "vineSheathFill");
        self.vine_sheath_opacity.read(t, "vineSheathOpacity");
        self.vine_halo_width.read(t, "vineHaloWidth");
        self.vine_halo_rim.read(t, "vineHaloRim");
        self.vine_halo_opacity.read(t, "vineHaloOpacity");
        self.vine_muzzle_glow.read(t, "vineMuzzleGlow");
        self.vine_muzzle_length.read(t, "vineMuzzleLength");
        self.vine_tip_glow.read(t, "vineTipGlow");
        self.vine_tip_length.read(t, "vineTipLength");
        self.vine_wave_rate.read(t, "vineWaveRate");
        self.vine_wave_width.read(t, "vineWaveWidth");
        self.vine_wave_amp.read(t, "vineWaveAmp");
        self.vine_wave_gain.read(t, "vineWaveGain");
        self.vine_wave_curve.read(t, "vineWaveCurve");
        self.vine_wave_roll.read(t, "vineWaveRoll");
        self.vine_sag.read(t, "vineSag");
        self.vine_crack_ratio.read(t, "vineCrackRatio");
        self.vine_throat.read(t, "vineThroat");
        self.vine_skirt_flare.read(t, "vineSkirtFlare");
        self.vine_skirt_height.read(t, "vineSkirtHeight");
        self.vine_skirt_curve.read(t, "vineSkirtCurve");
        self.vine_mouth_flare.read(t, "vineMouthFlare");
        self.vine_mouth_start.read(t, "vineMouthStart");
        self.vine_mouth_curve.read(t, "vineMouthCurve");
        self.vine_spin.read(t, "vineSpin");
        self.vine_spin_twist.read(t, "vineSpinTwist");
        self.vine_sway.read(t, "vineSway");
        self.vine_sway_scale.read(t, "vineSwayScale");
        self.vine_sway_speed.read(t, "vineSwaySpeed");
        self.vine_sway_curve.read(t, "vineSwayCurve");
        self.vine_tip_taper.read(t, "vineTipTaper");
        self.vine_meander.read(t, "vineMeander");
        self.vine_meander_turns.read(t, "vineMeanderTurns");
        self.vine_recoil_amp.read(t, "vineRecoilAmp");
        self.vine_recoil_freq.read(t, "vineRecoilFreq");
        self.vine_recoil_damp.read(t, "vineRecoilDamp");
        self.vine_recoil_sway.read(t, "vineRecoilSway");
        self.vine_arc_height.read(t, "vineArcHeight");
        self.vine_arc_lateral.read(t, "vineArcLateral");
        self.vine_arc_bias.read(t, "vineArcBias");
        self.vine_arc_curve.read(t, "vineArcCurve");
        self.vine_opacity.read(t, "vineOpacity");
        self.vine_glow.read(t, "vineGlow");
        self.vine_soft_fade.read(t, "vineSoftFade");
        self.vine_color_core.read(t, "vineColorCore");
        self.vine_color_inner.read(t, "vineColorInner");
        self.vine_color_outer.read(t, "vineColorOuter");
        self.vine_color_halo.read(t, "vineColorHalo");
        self.bark_scale.read(t, "barkScale");
        self.bark_swell.read(t, "barkSwell");
        self.bark_nodes.read(t, "barkNodes");
        self.bark_ridge.read(t, "barkRidge");
        self.bark_ridge_scale.read(t, "barkRidgeScale");
        self.bark_ridge_bands.read(t, "barkRidgeBands");
        self.bark_grain.read(t, "barkGrain");
        self.bark_grain_scale.read(t, "barkGrainScale");
        self.bark_grain_bands.read(t, "barkGrainBands");
        self.bark_depth.read(t, "barkDepth");
        self.bark_roughness.read(t, "barkRoughness");
        self.bark_roughness_wet.read(t, "barkRoughnessWet");
        self.bark_env.read(t, "barkEnv");
        self.sap_glow.read(t, "sapGlow");
        self.sap_pulse.read(t, "sapPulse");
        self.sap_pulse_scale.read(t, "sapPulseScale");
        self.sap_pulse_speed.read(t, "sapPulseSpeed");
        self.sheen.read(t, "sheen");
        self.sheen_power.read(t, "sheenPower");
        self.glisten.read(t, "glisten");
        self.glisten_scale.read(t, "glistenScale");
        self.glisten_speed.read(t, "glistenSpeed");
        self.wither_darken.read(t, "witherDarken");
        self.color_bark.read(t, "colorBark");
        self.color_bark_deep.read(t, "colorBarkDeep");
        self.color_sap.read(t, "colorSap");
        self.color_sheen.read(t, "colorSheen");
        self.color_wither.read(t, "colorWither");
        self.leaf_count.read(t, "leafCount");
        self.leaf_size.read(t, "leafSize");
        self.leaf_aspect.read(t, "leafAspect");
        self.leaf_size_jitter.read(t, "leafSizeJitter");
        self.leaf_curl.read(t, "leafCurl");
        self.leaf_bank.read(t, "leafBank");
        self.leaf_bank_max.read(t, "leafBankMax");
        self.leaf_fold.read(t, "leafFold");
        self.leaf_flap_rate.read(t, "leafFlapRate");
        self.leaf_lattice_x.read(t, "leafLatticeX");
        self.leaf_lattice_y.read(t, "leafLatticeY");
        self.leaf_lattice_z.read(t, "leafLatticeZ");
        self.leaf_spacing_side.read(t, "leafSpacingSide");
        self.leaf_spacing_up.read(t, "leafSpacingUp");
        self.leaf_span.read(t, "leafSpan");
        self.leaf_jitter.read(t, "leafJitter");
        self.leaf_churn.read(t, "leafChurn");
        self.leaf_breathe.read(t, "leafBreathe");
        self.leaf_breathe_rate.read(t, "leafBreatheRate");
        self.leaf_wander.read(t, "leafWander");
        self.leaf_wander_scale.read(t, "leafWanderScale");
        self.leaf_wander_speed.read(t, "leafWanderSpeed");
        self.leaf_gather.read(t, "leafGather");
        self.leaf_lead_rise.read(t, "leafLeadRise");
        self.leaf_reveal_spread.read(t, "leafRevealSpread");
        self.leaf_billboard.read(t, "leafBillboard");
        self.leaf_edge_stretch.read(t, "leafEdgeStretch");
        self.leaf_edge_gain.read(t, "leafEdgeGain");
        self.leaf_lit.read(t, "leafLit");
        self.leaf_tint.read(t, "leafTint");
        self.leaf_tint_jitter.read(t, "leafTintJitter");
        self.leaf_tint_along.read(t, "leafTintAlong");
        self.leaf_opacity.read(t, "leafOpacity");
        self.leaf_glow.read(t, "leafGlow");
        self.leaf_soft_fade.read(t, "leafSoftFade");
        self.color_leaf_a.read(t, "colorLeafA");
        self.color_leaf_b.read(t, "colorLeafB");
        self.color_leaf_c.read(t, "colorLeafC");
        self.color_leaf_d.read(t, "colorLeafD");
        self.strip_threshold.read(t, "stripThreshold");
        self.strip_rate.read(t, "stripRate");
        self.strip_burst.read(t, "stripBurst");
        self.strip_fade.read(t, "stripFade");
        self.snap_shake.read(t, "snapShake");
        self.shake_duration.read(t, "shakeDuration");
        self.snap_flash.read(t, "snapFlash");
        self.rumble.read(t, "rumble");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.dust_radius.read(t, "dustRadius");
        self.dust_life.read(t, "dustLife");
        self.dust_intensity.read(t, "dustIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_snap_flash.read(t, "colorSnapFlash");
        self.color_dust.read(t, "colorDust");
        self.torn_size.read(t, "tornSize");
        self.torn_speed.read(t, "tornSpeed");
        self.torn_lifetime.read(t, "tornLifetime");
        self.torn_gravity.read(t, "tornGravity");
        self.torn_spin.read(t, "tornSpin");
        self.color_torn_a.read(t, "colorTornA");
        self.color_torn_b.read(t, "colorTornB");
        self.color_torn_c.read(t, "colorTornC");
        self.color_torn_d.read(t, "colorTornD");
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
        self.chip_rate.read(t, "chipRate");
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
