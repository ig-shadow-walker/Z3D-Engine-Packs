//! Cyclone's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `cyclone.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Cyclone {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub height: f32,
    pub base_height: f32,
    pub spin_up: f32,
    pub touch_taper: f32,
    pub rope_lift: f32,
    pub rope_taper: f32,
    pub light_ride: f32,
    pub funnel_throat: f32,
    pub funnel_skirt_flare: f32,
    pub funnel_skirt_height: f32,
    pub funnel_skirt_curve: f32,
    pub funnel_mouth_flare: f32,
    pub funnel_mouth_start: f32,
    pub funnel_mouth_curve: f32,
    pub funnel_spin: f32,
    pub funnel_spin_twist: f32,
    pub funnel_sway: f32,
    pub funnel_sway_scale: f32,
    pub funnel_sway_speed: f32,
    pub funnel_sway_curve: f32,
    pub funnel_throb: f32,
    pub funnel_throb_scale: f32,
    pub funnel_throb_speed: f32,
    pub funnel_wander: f32,
    pub funnel_wander_scale: f32,
    pub funnel_wander_speed: f32,
    pub funnel_ripple: f32,
    pub funnel_ripple_bands: f32,
    pub funnel_ripple_scale: f32,
    pub funnel_ripple_speed: f32,
    pub funnel_streak: f32,
    pub funnel_streak_sharp: f32,
    pub funnel_streak_scale: f32,
    pub funnel_streak_bands: f32,
    pub funnel_streak_glow: f32,
    pub funnel_flow_speed: f32,
    pub funnel_bands: f32,
    pub funnel_band_sharp: f32,
    pub funnel_band_depth: f32,
    pub funnel_band_speed: f32,
    pub funnel_core_width: f32,
    pub funnel_core_fill: f32,
    pub funnel_core_sharp: f32,
    pub funnel_edge_power: f32,
    pub funnel_sheath_width: f32,
    pub funnel_sheath_rim: f32,
    pub funnel_sheath_fill: f32,
    pub funnel_sheath_opacity: f32,
    pub funnel_halo_width: f32,
    pub funnel_halo_rim: f32,
    pub funnel_halo_opacity: f32,
    pub funnel_muzzle_glow: f32,
    pub funnel_muzzle_length: f32,
    pub funnel_tip_glow: f32,
    pub funnel_tip_length: f32,
    pub funnel_color_core: Vec3,
    pub funnel_color_inner: Vec3,
    pub funnel_color_outer: Vec3,
    pub funnel_color_halo: Vec3,
    pub funnel_opacity: f32,
    pub funnel_glow: f32,
    pub funnel_soft_fade: f32,
    pub funnel_radius: f32,
    pub funnel_radius_near: f32,
    pub funnel_radius_curve: f32,
    pub funnel_flare: f32,
    pub funnel_flare_width: f32,
    pub funnel_wave_rate: f32,
    pub funnel_wave_width: f32,
    pub funnel_wave_amp: f32,
    pub funnel_wave_gain: f32,
    pub funnel_wave_curve: f32,
    pub funnel_wave_roll: f32,
    pub funnel_sag: f32,
    pub funnel_crack_ratio: f32,
    pub funnel_tip_taper: f32,
    pub funnel_meander: f32,
    pub funnel_meander_turns: f32,
    pub funnel_recoil_amp: f32,
    pub funnel_recoil_freq: f32,
    pub funnel_recoil_damp: f32,
    pub funnel_recoil_sway: f32,
    pub funnel_arc_height: f32,
    pub funnel_arc_lateral: f32,
    pub funnel_arc_bias: f32,
    pub funnel_arc_curve: f32,
    pub wall_ribbons: f32,
    pub ribbon_top: f32,
    pub ribbon_hug: f32,
    pub ribbon_turns: f32,
    pub ribbon_spin: f32,
    pub ribbon_curve: f32,
    pub ribbon_phase: f32,
    pub ribbon_wobble: f32,
    pub intake_arms: f32,
    pub intake_lift: f32,
    pub intake_floor: f32,
    pub intake_turns: f32,
    pub intake_spin: f32,
    pub intake_curve: f32,
    pub intake_phase: f32,
    pub intake_wobble: f32,
    pub intake_damp: f32,
    pub ribbon_width: f32,
    pub ribbon_glow_width: f32,
    pub ribbon_glow_opacity: f32,
    pub ribbon_jitter: f32,
    pub ribbon_jitter_scale: f32,
    pub ribbon_octaves: f32,
    pub ribbon_jitter_falloff: f32,
    pub ribbon_crawl: f32,
    pub ribbon_pinch: f32,
    pub ribbon_restrike: f32,
    pub ribbon_flicker: f32,
    pub ribbon_flicker_speed: f32,
    pub ribbon_strand_flash: f32,
    pub ribbon_core_sharp: f32,
    pub ribbon_glow_falloff: f32,
    pub ribbon_soft_fade: f32,
    pub ribbon_opacity: f32,
    pub ribbon_glow: f32,
    pub ribbon_dim: f32,
    pub intake_dim: f32,
    pub color_ribbon_core: Vec3,
    pub color_ribbon_inner: Vec3,
    pub color_ribbon_outer: Vec3,
    pub color_ribbon_halo: Vec3,
    pub swarm_count: f32,
    pub swarm_ride: f32,
    pub swarm_hug: f32,
    pub swarm_rate: f32,
    pub swarm_turns: f32,
    pub swarm_lattice_x: f32,
    pub swarm_lattice_y: f32,
    pub swarm_lattice_z: f32,
    pub swarm_spacing_side: f32,
    pub swarm_spacing_up: f32,
    pub swarm_lag: f32,
    pub swarm_jitter: f32,
    pub swarm_churn: f32,
    pub swarm_breathe: f32,
    pub swarm_breathe_rate: f32,
    pub swarm_wander: f32,
    pub swarm_wander_scale: f32,
    pub swarm_wander_speed: f32,
    pub swarm_gather: f32,
    pub swarm_size: f32,
    pub swarm_aspect: f32,
    pub swarm_size_jitter: f32,
    pub swarm_billboard: f32,
    pub swarm_bank: f32,
    pub swarm_bank_max: f32,
    pub swarm_dihedral: f32,
    pub swarm_flap_rate: f32,
    pub swarm_curl: f32,
    pub swarm_edge_stretch: f32,
    pub swarm_edge_gain: f32,
    pub swarm_reveal_spread: f32,
    pub swarm_lit: f32,
    pub swarm_tint: f32,
    pub swarm_tint_jitter: f32,
    pub swarm_tint_along: f32,
    pub swarm_opacity: f32,
    pub swarm_glow: f32,
    pub swarm_soft_fade: f32,
    pub color_swarm_a: Vec3,
    pub color_swarm_b: Vec3,
    pub color_swarm_c: Vec3,
    pub color_swarm_d: Vec3,
    pub scour_reach: f32,
    pub scour_height: f32,
    pub scour_edge: f32,
    pub scour_ragged: f32,
    pub scour_ragged_scale: f32,
    pub scour_warp: f32,
    pub scour_relief: f32,
    pub scour_normal_step: f32,
    pub scour_ambient: f32,
    pub scour_wrap: f32,
    pub scour_specular: f32,
    pub scour_gloss: f32,
    pub scour_parallax: f32,
    pub scour_depth: f32,
    pub scour_lift: f32,
    pub scour_sharp: f32,
    pub scour_detail: f32,
    pub scour_swirl: f32,
    pub scour_arms: f32,
    pub scour_spin: f32,
    pub scour_emissive: f32,
    pub scour_opacity: f32,
    pub scour_depth_fade: f32,
    pub scour_additive: bool,
    pub color_scour_base: Vec3,
    pub color_scour_edge: Vec3,
    pub color_scour_glow: Vec3,
    pub color_scour_deep: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_swirl: f32,
    pub dust_swirl_expand: f32,
    pub dust_opacity: f32,
    pub dust_turbulence: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub debris_rate: f32,
    pub debris_size: f32,
    pub debris_speed: f32,
    pub debris_lifetime: f32,
    pub debris_gravity: f32,
    pub debris_swirl: f32,
    pub debris_swirl_expand: f32,
    pub color_debris_a: Vec3,
    pub color_debris_b: Vec3,
    pub color_debris_c: Vec3,
    pub color_debris_d: Vec3,
    pub grit_rate: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_rise: f32,
    pub grit_stretch: f32,
    pub grit_turbulence: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub whorl_rate: f32,
    pub whorl_rise: f32,
    pub whorl_swirl: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_shimmer: f32,
    pub light_shimmer_speed: f32,
    pub touch_size: f32,
    pub touch_intensity: f32,
    pub touch_flash: f32,
    pub touch_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub color_touch_a: Vec3,
    pub color_touch_b: Vec3,
    pub color_touch_c: Vec3,
    pub color_touch_flash: Vec3,
}

impl SpellSettings for Cyclone {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.height.read(t, "height");
        self.base_height.read(t, "baseHeight");
        self.spin_up.read(t, "spinUp");
        self.touch_taper.read(t, "touchTaper");
        self.rope_lift.read(t, "ropeLift");
        self.rope_taper.read(t, "ropeTaper");
        self.light_ride.read(t, "lightRide");
        self.funnel_throat.read(t, "funnelThroat");
        self.funnel_skirt_flare.read(t, "funnelSkirtFlare");
        self.funnel_skirt_height.read(t, "funnelSkirtHeight");
        self.funnel_skirt_curve.read(t, "funnelSkirtCurve");
        self.funnel_mouth_flare.read(t, "funnelMouthFlare");
        self.funnel_mouth_start.read(t, "funnelMouthStart");
        self.funnel_mouth_curve.read(t, "funnelMouthCurve");
        self.funnel_spin.read(t, "funnelSpin");
        self.funnel_spin_twist.read(t, "funnelSpinTwist");
        self.funnel_sway.read(t, "funnelSway");
        self.funnel_sway_scale.read(t, "funnelSwayScale");
        self.funnel_sway_speed.read(t, "funnelSwaySpeed");
        self.funnel_sway_curve.read(t, "funnelSwayCurve");
        self.funnel_throb.read(t, "funnelThrob");
        self.funnel_throb_scale.read(t, "funnelThrobScale");
        self.funnel_throb_speed.read(t, "funnelThrobSpeed");
        self.funnel_wander.read(t, "funnelWander");
        self.funnel_wander_scale.read(t, "funnelWanderScale");
        self.funnel_wander_speed.read(t, "funnelWanderSpeed");
        self.funnel_ripple.read(t, "funnelRipple");
        self.funnel_ripple_bands.read(t, "funnelRippleBands");
        self.funnel_ripple_scale.read(t, "funnelRippleScale");
        self.funnel_ripple_speed.read(t, "funnelRippleSpeed");
        self.funnel_streak.read(t, "funnelStreak");
        self.funnel_streak_sharp.read(t, "funnelStreakSharp");
        self.funnel_streak_scale.read(t, "funnelStreakScale");
        self.funnel_streak_bands.read(t, "funnelStreakBands");
        self.funnel_streak_glow.read(t, "funnelStreakGlow");
        self.funnel_flow_speed.read(t, "funnelFlowSpeed");
        self.funnel_bands.read(t, "funnelBands");
        self.funnel_band_sharp.read(t, "funnelBandSharp");
        self.funnel_band_depth.read(t, "funnelBandDepth");
        self.funnel_band_speed.read(t, "funnelBandSpeed");
        self.funnel_core_width.read(t, "funnelCoreWidth");
        self.funnel_core_fill.read(t, "funnelCoreFill");
        self.funnel_core_sharp.read(t, "funnelCoreSharp");
        self.funnel_edge_power.read(t, "funnelEdgePower");
        self.funnel_sheath_width.read(t, "funnelSheathWidth");
        self.funnel_sheath_rim.read(t, "funnelSheathRim");
        self.funnel_sheath_fill.read(t, "funnelSheathFill");
        self.funnel_sheath_opacity.read(t, "funnelSheathOpacity");
        self.funnel_halo_width.read(t, "funnelHaloWidth");
        self.funnel_halo_rim.read(t, "funnelHaloRim");
        self.funnel_halo_opacity.read(t, "funnelHaloOpacity");
        self.funnel_muzzle_glow.read(t, "funnelMuzzleGlow");
        self.funnel_muzzle_length.read(t, "funnelMuzzleLength");
        self.funnel_tip_glow.read(t, "funnelTipGlow");
        self.funnel_tip_length.read(t, "funnelTipLength");
        self.funnel_color_core.read(t, "funnelColorCore");
        self.funnel_color_inner.read(t, "funnelColorInner");
        self.funnel_color_outer.read(t, "funnelColorOuter");
        self.funnel_color_halo.read(t, "funnelColorHalo");
        self.funnel_opacity.read(t, "funnelOpacity");
        self.funnel_glow.read(t, "funnelGlow");
        self.funnel_soft_fade.read(t, "funnelSoftFade");
        self.funnel_radius.read(t, "funnelRadius");
        self.funnel_radius_near.read(t, "funnelRadiusNear");
        self.funnel_radius_curve.read(t, "funnelRadiusCurve");
        self.funnel_flare.read(t, "funnelFlare");
        self.funnel_flare_width.read(t, "funnelFlareWidth");
        self.funnel_wave_rate.read(t, "funnelWaveRate");
        self.funnel_wave_width.read(t, "funnelWaveWidth");
        self.funnel_wave_amp.read(t, "funnelWaveAmp");
        self.funnel_wave_gain.read(t, "funnelWaveGain");
        self.funnel_wave_curve.read(t, "funnelWaveCurve");
        self.funnel_wave_roll.read(t, "funnelWaveRoll");
        self.funnel_sag.read(t, "funnelSag");
        self.funnel_crack_ratio.read(t, "funnelCrackRatio");
        self.funnel_tip_taper.read(t, "funnelTipTaper");
        self.funnel_meander.read(t, "funnelMeander");
        self.funnel_meander_turns.read(t, "funnelMeanderTurns");
        self.funnel_recoil_amp.read(t, "funnelRecoilAmp");
        self.funnel_recoil_freq.read(t, "funnelRecoilFreq");
        self.funnel_recoil_damp.read(t, "funnelRecoilDamp");
        self.funnel_recoil_sway.read(t, "funnelRecoilSway");
        self.funnel_arc_height.read(t, "funnelArcHeight");
        self.funnel_arc_lateral.read(t, "funnelArcLateral");
        self.funnel_arc_bias.read(t, "funnelArcBias");
        self.funnel_arc_curve.read(t, "funnelArcCurve");
        self.wall_ribbons.read(t, "wallRibbons");
        self.ribbon_top.read(t, "ribbonTop");
        self.ribbon_hug.read(t, "ribbonHug");
        self.ribbon_turns.read(t, "ribbonTurns");
        self.ribbon_spin.read(t, "ribbonSpin");
        self.ribbon_curve.read(t, "ribbonCurve");
        self.ribbon_phase.read(t, "ribbonPhase");
        self.ribbon_wobble.read(t, "ribbonWobble");
        self.intake_arms.read(t, "intakeArms");
        self.intake_lift.read(t, "intakeLift");
        self.intake_floor.read(t, "intakeFloor");
        self.intake_turns.read(t, "intakeTurns");
        self.intake_spin.read(t, "intakeSpin");
        self.intake_curve.read(t, "intakeCurve");
        self.intake_phase.read(t, "intakePhase");
        self.intake_wobble.read(t, "intakeWobble");
        self.intake_damp.read(t, "intakeDamp");
        self.ribbon_width.read(t, "ribbonWidth");
        self.ribbon_glow_width.read(t, "ribbonGlowWidth");
        self.ribbon_glow_opacity.read(t, "ribbonGlowOpacity");
        self.ribbon_jitter.read(t, "ribbonJitter");
        self.ribbon_jitter_scale.read(t, "ribbonJitterScale");
        self.ribbon_octaves.read(t, "ribbonOctaves");
        self.ribbon_jitter_falloff.read(t, "ribbonJitterFalloff");
        self.ribbon_crawl.read(t, "ribbonCrawl");
        self.ribbon_pinch.read(t, "ribbonPinch");
        self.ribbon_restrike.read(t, "ribbonRestrike");
        self.ribbon_flicker.read(t, "ribbonFlicker");
        self.ribbon_flicker_speed.read(t, "ribbonFlickerSpeed");
        self.ribbon_strand_flash.read(t, "ribbonStrandFlash");
        self.ribbon_core_sharp.read(t, "ribbonCoreSharp");
        self.ribbon_glow_falloff.read(t, "ribbonGlowFalloff");
        self.ribbon_soft_fade.read(t, "ribbonSoftFade");
        self.ribbon_opacity.read(t, "ribbonOpacity");
        self.ribbon_glow.read(t, "ribbonGlow");
        self.ribbon_dim.read(t, "ribbonDim");
        self.intake_dim.read(t, "intakeDim");
        self.color_ribbon_core.read(t, "colorRibbonCore");
        self.color_ribbon_inner.read(t, "colorRibbonInner");
        self.color_ribbon_outer.read(t, "colorRibbonOuter");
        self.color_ribbon_halo.read(t, "colorRibbonHalo");
        self.swarm_count.read(t, "swarmCount");
        self.swarm_ride.read(t, "swarmRide");
        self.swarm_hug.read(t, "swarmHug");
        self.swarm_rate.read(t, "swarmRate");
        self.swarm_turns.read(t, "swarmTurns");
        self.swarm_lattice_x.read(t, "swarmLatticeX");
        self.swarm_lattice_y.read(t, "swarmLatticeY");
        self.swarm_lattice_z.read(t, "swarmLatticeZ");
        self.swarm_spacing_side.read(t, "swarmSpacingSide");
        self.swarm_spacing_up.read(t, "swarmSpacingUp");
        self.swarm_lag.read(t, "swarmLag");
        self.swarm_jitter.read(t, "swarmJitter");
        self.swarm_churn.read(t, "swarmChurn");
        self.swarm_breathe.read(t, "swarmBreathe");
        self.swarm_breathe_rate.read(t, "swarmBreatheRate");
        self.swarm_wander.read(t, "swarmWander");
        self.swarm_wander_scale.read(t, "swarmWanderScale");
        self.swarm_wander_speed.read(t, "swarmWanderSpeed");
        self.swarm_gather.read(t, "swarmGather");
        self.swarm_size.read(t, "swarmSize");
        self.swarm_aspect.read(t, "swarmAspect");
        self.swarm_size_jitter.read(t, "swarmSizeJitter");
        self.swarm_billboard.read(t, "swarmBillboard");
        self.swarm_bank.read(t, "swarmBank");
        self.swarm_bank_max.read(t, "swarmBankMax");
        self.swarm_dihedral.read(t, "swarmDihedral");
        self.swarm_flap_rate.read(t, "swarmFlapRate");
        self.swarm_curl.read(t, "swarmCurl");
        self.swarm_edge_stretch.read(t, "swarmEdgeStretch");
        self.swarm_edge_gain.read(t, "swarmEdgeGain");
        self.swarm_reveal_spread.read(t, "swarmRevealSpread");
        self.swarm_lit.read(t, "swarmLit");
        self.swarm_tint.read(t, "swarmTint");
        self.swarm_tint_jitter.read(t, "swarmTintJitter");
        self.swarm_tint_along.read(t, "swarmTintAlong");
        self.swarm_opacity.read(t, "swarmOpacity");
        self.swarm_glow.read(t, "swarmGlow");
        self.swarm_soft_fade.read(t, "swarmSoftFade");
        self.color_swarm_a.read(t, "colorSwarmA");
        self.color_swarm_b.read(t, "colorSwarmB");
        self.color_swarm_c.read(t, "colorSwarmC");
        self.color_swarm_d.read(t, "colorSwarmD");
        self.scour_reach.read(t, "scourReach");
        self.scour_height.read(t, "scourHeight");
        self.scour_edge.read(t, "scourEdge");
        self.scour_ragged.read(t, "scourRagged");
        self.scour_ragged_scale.read(t, "scourRaggedScale");
        self.scour_warp.read(t, "scourWarp");
        self.scour_relief.read(t, "scourRelief");
        self.scour_normal_step.read(t, "scourNormalStep");
        self.scour_ambient.read(t, "scourAmbient");
        self.scour_wrap.read(t, "scourWrap");
        self.scour_specular.read(t, "scourSpecular");
        self.scour_gloss.read(t, "scourGloss");
        self.scour_parallax.read(t, "scourParallax");
        self.scour_depth.read(t, "scourDepth");
        self.scour_lift.read(t, "scourLift");
        self.scour_sharp.read(t, "scourSharp");
        self.scour_detail.read(t, "scourDetail");
        self.scour_swirl.read(t, "scourSwirl");
        self.scour_arms.read(t, "scourArms");
        self.scour_spin.read(t, "scourSpin");
        self.scour_emissive.read(t, "scourEmissive");
        self.scour_opacity.read(t, "scourOpacity");
        self.scour_depth_fade.read(t, "scourDepthFade");
        self.scour_additive.read(t, "scourAdditive");
        self.color_scour_base.read(t, "colorScourBase");
        self.color_scour_edge.read(t, "colorScourEdge");
        self.color_scour_glow.read(t, "colorScourGlow");
        self.color_scour_deep.read(t, "colorScourDeep");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_swirl.read(t, "dustSwirl");
        self.dust_swirl_expand.read(t, "dustSwirlExpand");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.debris_rate.read(t, "debrisRate");
        self.debris_size.read(t, "debrisSize");
        self.debris_speed.read(t, "debrisSpeed");
        self.debris_lifetime.read(t, "debrisLifetime");
        self.debris_gravity.read(t, "debrisGravity");
        self.debris_swirl.read(t, "debrisSwirl");
        self.debris_swirl_expand.read(t, "debrisSwirlExpand");
        self.color_debris_a.read(t, "colorDebrisA");
        self.color_debris_b.read(t, "colorDebrisB");
        self.color_debris_c.read(t, "colorDebrisC");
        self.color_debris_d.read(t, "colorDebrisD");
        self.grit_rate.read(t, "gritRate");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_rise.read(t, "gritRise");
        self.grit_stretch.read(t, "gritStretch");
        self.grit_turbulence.read(t, "gritTurbulence");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.whorl_rate.read(t, "whorlRate");
        self.whorl_rise.read(t, "whorlRise");
        self.whorl_swirl.read(t, "whorlSwirl");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_shimmer.read(t, "lightShimmer");
        self.light_shimmer_speed.read(t, "lightShimmerSpeed");
        self.touch_size.read(t, "touchSize");
        self.touch_intensity.read(t, "touchIntensity");
        self.touch_flash.read(t, "touchFlash");
        self.touch_shake.read(t, "touchShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.color_touch_a.read(t, "colorTouchA");
        self.color_touch_b.read(t, "colorTouchB");
        self.color_touch_c.read(t, "colorTouchC");
        self.color_touch_flash.read(t, "colorTouchFlash");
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
