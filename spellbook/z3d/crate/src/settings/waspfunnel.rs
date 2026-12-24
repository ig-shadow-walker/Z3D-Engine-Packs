//! Wasp Funnel's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `waspfunnel.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Waspfunnel {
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
    pub stand_time: f32,
    pub stand_taper: f32,
    pub sink_taper: f32,
    pub sink_drop: f32,
    pub light_ride: f32,
    pub wave_amp: f32,
    pub wave_length: f32,
    pub wave_speed: f32,
    pub wave_along: f32,
    pub surge_gain: f32,
    pub light_surge: f32,
    pub funnel_radius: f32,
    pub funnel_radius_near: f32,
    pub funnel_radius_curve: f32,
    pub funnel_flare: f32,
    pub funnel_flare_width: f32,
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
    pub funnel_wave_rate: f32,
    pub funnel_wave_width: f32,
    pub funnel_wave_amp: f32,
    pub funnel_wave_gain: f32,
    pub funnel_wave_curve: f32,
    pub funnel_wave_roll: f32,
    pub funnel_sag: f32,
    pub funnel_crack_ratio: f32,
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
    pub funnel_opacity: f32,
    pub funnel_glow: f32,
    pub funnel_soft_fade: f32,
    pub funnel_color_core: Vec3,
    pub funnel_color_inner: Vec3,
    pub funnel_color_outer: Vec3,
    pub funnel_color_halo: Vec3,
    pub wasps: f32,
    pub barrel_from: f32,
    pub barrel_to: f32,
    pub column_hug: f32,
    pub condense: f32,
    pub shape_fill: f32,
    pub shape_steps: f32,
    pub shape_slack: f32,
    pub shape_rough: f32,
    pub shape_spin: f32,
    pub lattice_x: f32,
    pub lattice_y: f32,
    pub lattice_z: f32,
    pub spacing_side: f32,
    pub spacing_up: f32,
    pub lag: f32,
    pub jitter: f32,
    pub churn: f32,
    pub breathe: f32,
    pub breathe_rate: f32,
    pub wander: f32,
    pub wander_scale: f32,
    pub wander_speed: f32,
    pub gather: f32,
    pub reveal_time: f32,
    pub reveal_spread: f32,
    pub size: f32,
    pub aspect: f32,
    pub size_jitter: f32,
    pub sweep: f32,
    pub dihedral: f32,
    pub wing_curl: f32,
    pub flap_rate: f32,
    pub bank: f32,
    pub bank_max: f32,
    pub billboard: f32,
    pub edge_stretch: f32,
    pub edge_gain: f32,
    pub lit: f32,
    pub color_wasp_a: Vec3,
    pub color_wasp_b: Vec3,
    pub color_wasp_c: Vec3,
    pub color_wasp_d: Vec3,
    pub tint: f32,
    pub tint_jitter: f32,
    pub tint_along: f32,
    pub opacity: f32,
    pub glow: f32,
    pub soft_fade: f32,
    pub crawlers: f32,
    pub crawl_reach: f32,
    pub crawl_height: f32,
    pub crawl_cling: f32,
    pub crawl_condense: f32,
    pub crawl_thickness: f32,
    pub crawl_lattice_x: f32,
    pub crawl_lattice_z: f32,
    pub crawl_spacing: f32,
    pub crawl_churn: f32,
    pub crawl_jitter: f32,
    pub crawl_size: f32,
    pub crawl_opacity: f32,
    pub crawl_swell: f32,
    pub pit_reach: f32,
    pub pit_depth: f32,
    pub pit_sharp: f32,
    pub pit_cell: f32,
    pub pit_cell_jitter: f32,
    pub pit_seam: f32,
    pub pit_lip_drop: f32,
    pub pit_spoil: f32,
    pub pit_detail: f32,
    pub pit_grow_time: f32,
    pub pit_edge: f32,
    pub pit_ragged: f32,
    pub pit_ragged_scale: f32,
    pub pit_warp: f32,
    pub pit_relief: f32,
    pub pit_normal_step: f32,
    pub pit_ambient: f32,
    pub pit_wrap: f32,
    pub pit_specular: f32,
    pub pit_gloss: f32,
    pub pit_parallax: f32,
    pub pit_emissive: f32,
    pub pit_opacity: f32,
    pub pit_depth_fade: f32,
    pub pit_height: f32,
    pub color_pit_base: Vec3,
    pub color_pit_edge: Vec3,
    pub color_pit_glow: Vec3,
    pub color_pit_deep: Vec3,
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
    pub grit_rate: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub grit_spin: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub haze_rate: f32,
    pub haze_size: f32,
    pub haze_speed: f32,
    pub haze_lifetime: f32,
    pub haze_rise: f32,
    pub haze_opacity: f32,
    pub haze_turbulence: f32,
    pub color_haze_a: Vec3,
    pub color_haze_b: Vec3,
    pub color_haze_c: Vec3,
    pub color_haze_d: Vec3,
    pub open_size: f32,
    pub open_intensity: f32,
    pub open_grit: f32,
    pub open_motes: f32,
    pub shock_radius: f32,
    pub cast_flash: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub collapse_grit: f32,
    pub color_open_a: Vec3,
    pub color_open_b: Vec3,
    pub color_open_c: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub color_cast_flash: Vec3,
    pub color_flash: Vec3,
    pub light_color: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
}

impl SpellSettings for Waspfunnel {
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
        self.stand_time.read(t, "standTime");
        self.stand_taper.read(t, "standTaper");
        self.sink_taper.read(t, "sinkTaper");
        self.sink_drop.read(t, "sinkDrop");
        self.light_ride.read(t, "lightRide");
        self.wave_amp.read(t, "waveAmp");
        self.wave_length.read(t, "waveLength");
        self.wave_speed.read(t, "waveSpeed");
        self.wave_along.read(t, "waveAlong");
        self.surge_gain.read(t, "surgeGain");
        self.light_surge.read(t, "lightSurge");
        self.funnel_radius.read(t, "funnelRadius");
        self.funnel_radius_near.read(t, "funnelRadiusNear");
        self.funnel_radius_curve.read(t, "funnelRadiusCurve");
        self.funnel_flare.read(t, "funnelFlare");
        self.funnel_flare_width.read(t, "funnelFlareWidth");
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
        self.funnel_wave_rate.read(t, "funnelWaveRate");
        self.funnel_wave_width.read(t, "funnelWaveWidth");
        self.funnel_wave_amp.read(t, "funnelWaveAmp");
        self.funnel_wave_gain.read(t, "funnelWaveGain");
        self.funnel_wave_curve.read(t, "funnelWaveCurve");
        self.funnel_wave_roll.read(t, "funnelWaveRoll");
        self.funnel_sag.read(t, "funnelSag");
        self.funnel_crack_ratio.read(t, "funnelCrackRatio");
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
        self.funnel_opacity.read(t, "funnelOpacity");
        self.funnel_glow.read(t, "funnelGlow");
        self.funnel_soft_fade.read(t, "funnelSoftFade");
        self.funnel_color_core.read(t, "funnelColorCore");
        self.funnel_color_inner.read(t, "funnelColorInner");
        self.funnel_color_outer.read(t, "funnelColorOuter");
        self.funnel_color_halo.read(t, "funnelColorHalo");
        self.wasps.read(t, "wasps");
        self.barrel_from.read(t, "barrelFrom");
        self.barrel_to.read(t, "barrelTo");
        self.column_hug.read(t, "columnHug");
        self.condense.read(t, "condense");
        self.shape_fill.read(t, "shapeFill");
        self.shape_steps.read(t, "shapeSteps");
        self.shape_slack.read(t, "shapeSlack");
        self.shape_rough.read(t, "shapeRough");
        self.shape_spin.read(t, "shapeSpin");
        self.lattice_x.read(t, "latticeX");
        self.lattice_y.read(t, "latticeY");
        self.lattice_z.read(t, "latticeZ");
        self.spacing_side.read(t, "spacingSide");
        self.spacing_up.read(t, "spacingUp");
        self.lag.read(t, "lag");
        self.jitter.read(t, "jitter");
        self.churn.read(t, "churn");
        self.breathe.read(t, "breathe");
        self.breathe_rate.read(t, "breatheRate");
        self.wander.read(t, "wander");
        self.wander_scale.read(t, "wanderScale");
        self.wander_speed.read(t, "wanderSpeed");
        self.gather.read(t, "gather");
        self.reveal_time.read(t, "revealTime");
        self.reveal_spread.read(t, "revealSpread");
        self.size.read(t, "size");
        self.aspect.read(t, "aspect");
        self.size_jitter.read(t, "sizeJitter");
        self.sweep.read(t, "sweep");
        self.dihedral.read(t, "dihedral");
        self.wing_curl.read(t, "wingCurl");
        self.flap_rate.read(t, "flapRate");
        self.bank.read(t, "bank");
        self.bank_max.read(t, "bankMax");
        self.billboard.read(t, "billboard");
        self.edge_stretch.read(t, "edgeStretch");
        self.edge_gain.read(t, "edgeGain");
        self.lit.read(t, "lit");
        self.color_wasp_a.read(t, "colorWaspA");
        self.color_wasp_b.read(t, "colorWaspB");
        self.color_wasp_c.read(t, "colorWaspC");
        self.color_wasp_d.read(t, "colorWaspD");
        self.tint.read(t, "tint");
        self.tint_jitter.read(t, "tintJitter");
        self.tint_along.read(t, "tintAlong");
        self.opacity.read(t, "opacity");
        self.glow.read(t, "glow");
        self.soft_fade.read(t, "softFade");
        self.crawlers.read(t, "crawlers");
        self.crawl_reach.read(t, "crawlReach");
        self.crawl_height.read(t, "crawlHeight");
        self.crawl_cling.read(t, "crawlCling");
        self.crawl_condense.read(t, "crawlCondense");
        self.crawl_thickness.read(t, "crawlThickness");
        self.crawl_lattice_x.read(t, "crawlLatticeX");
        self.crawl_lattice_z.read(t, "crawlLatticeZ");
        self.crawl_spacing.read(t, "crawlSpacing");
        self.crawl_churn.read(t, "crawlChurn");
        self.crawl_jitter.read(t, "crawlJitter");
        self.crawl_size.read(t, "crawlSize");
        self.crawl_opacity.read(t, "crawlOpacity");
        self.crawl_swell.read(t, "crawlSwell");
        self.pit_reach.read(t, "pitReach");
        self.pit_depth.read(t, "pitDepth");
        self.pit_sharp.read(t, "pitSharp");
        self.pit_cell.read(t, "pitCell");
        self.pit_cell_jitter.read(t, "pitCellJitter");
        self.pit_seam.read(t, "pitSeam");
        self.pit_lip_drop.read(t, "pitLipDrop");
        self.pit_spoil.read(t, "pitSpoil");
        self.pit_detail.read(t, "pitDetail");
        self.pit_grow_time.read(t, "pitGrowTime");
        self.pit_edge.read(t, "pitEdge");
        self.pit_ragged.read(t, "pitRagged");
        self.pit_ragged_scale.read(t, "pitRaggedScale");
        self.pit_warp.read(t, "pitWarp");
        self.pit_relief.read(t, "pitRelief");
        self.pit_normal_step.read(t, "pitNormalStep");
        self.pit_ambient.read(t, "pitAmbient");
        self.pit_wrap.read(t, "pitWrap");
        self.pit_specular.read(t, "pitSpecular");
        self.pit_gloss.read(t, "pitGloss");
        self.pit_parallax.read(t, "pitParallax");
        self.pit_emissive.read(t, "pitEmissive");
        self.pit_opacity.read(t, "pitOpacity");
        self.pit_depth_fade.read(t, "pitDepthFade");
        self.pit_height.read(t, "pitHeight");
        self.color_pit_base.read(t, "colorPitBase");
        self.color_pit_edge.read(t, "colorPitEdge");
        self.color_pit_glow.read(t, "colorPitGlow");
        self.color_pit_deep.read(t, "colorPitDeep");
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
        self.grit_rate.read(t, "gritRate");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.grit_spin.read(t, "gritSpin");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.haze_rate.read(t, "hazeRate");
        self.haze_size.read(t, "hazeSize");
        self.haze_speed.read(t, "hazeSpeed");
        self.haze_lifetime.read(t, "hazeLifetime");
        self.haze_rise.read(t, "hazeRise");
        self.haze_opacity.read(t, "hazeOpacity");
        self.haze_turbulence.read(t, "hazeTurbulence");
        self.color_haze_a.read(t, "colorHazeA");
        self.color_haze_b.read(t, "colorHazeB");
        self.color_haze_c.read(t, "colorHazeC");
        self.color_haze_d.read(t, "colorHazeD");
        self.open_size.read(t, "openSize");
        self.open_intensity.read(t, "openIntensity");
        self.open_grit.read(t, "openGrit");
        self.open_motes.read(t, "openMotes");
        self.shock_radius.read(t, "shockRadius");
        self.cast_flash.read(t, "castFlash");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.collapse_grit.read(t, "collapseGrit");
        self.color_open_a.read(t, "colorOpenA");
        self.color_open_b.read(t, "colorOpenB");
        self.color_open_c.read(t, "colorOpenC");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.color_flash.read(t, "colorFlash");
        self.light_color.read(t, "lightColor");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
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
