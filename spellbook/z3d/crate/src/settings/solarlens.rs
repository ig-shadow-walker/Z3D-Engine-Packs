//! Solar Lens's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `solarlens.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Solarlens {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub lens_altitude: f32,
    pub lens_lead: f32,
    pub lens_climb: f32,
    pub lens_bob: f32,
    pub lens_bob_speed: f32,
    pub lens_sway: f32,
    pub lens_sway_speed: f32,
    pub focus_time: f32,
    pub focus_curve: f32,
    pub focus_wide: f32,
    pub focus_tight: f32,
    pub focus_lift: f32,
    pub walk_speed: f32,
    pub walk_petals: f32,
    pub walk_inner: f32,
    pub walk_outer: f32,
    pub walk_phase: f32,
    pub walk_wobble: f32,
    pub walk_wobble_rate: f32,
    pub char_marks_per_turn: f32,
    pub char_mark_radius: f32,
    pub char_mark_life: f32,
    pub char_depth: f32,
    pub char_lift: f32,
    pub char_sharp: f32,
    pub char_detail: f32,
    pub char_edge: f32,
    pub char_ragged: f32,
    pub char_ragged_scale: f32,
    pub char_warp: f32,
    pub char_relief: f32,
    pub char_normal_step: f32,
    pub char_ambient: f32,
    pub char_wrap: f32,
    pub char_specular: f32,
    pub char_gloss: f32,
    pub char_parallax: f32,
    pub char_emissive: f32,
    pub char_opacity: f32,
    pub char_depth_fade: f32,
    pub color_char_base: Vec3,
    pub color_char_edge: Vec3,
    pub color_char_glow: Vec3,
    pub color_char_deep: Vec3,
    pub net_radius: f32,
    pub net_depth: f32,
    pub net_ior: f32,
    pub net_dispersion: f32,
    pub net_sample_step: f32,
    pub net_absorb: f32,
    pub net_fold_floor: f32,
    pub net_threshold: f32,
    pub net_gain: f32,
    pub net_sharpness: f32,
    pub net_rolloff: f32,
    pub net_amp: f32,
    pub net_cell_scale: f32,
    pub net_cell_ratio: f32,
    pub net_cell_jitter: f32,
    pub net_drift_angle: f32,
    pub net_drift_speed: f32,
    pub net_boil: f32,
    pub net_ridge_mix: f32,
    pub net_ridge_scale: f32,
    pub net_ridge_power: f32,
    pub net_penumbra: f32,
    pub net_emissive: f32,
    pub net_opacity: f32,
    pub net_wash: f32,
    pub net_fringe_at: f32,
    pub net_depth_fade: f32,
    pub color_net: Vec3,
    pub color_fringe: Vec3,
    pub color_wash: Vec3,
    pub flare_intensity: f32,
    pub flare_opacity: f32,
    pub flare_headroom: f32,
    pub flare_occlusion: f32,
    pub flare_occ_radius: f32,
    pub flare_occ_taps: f32,
    pub flare_occ_fade: f32,
    pub flare_occ_spin: f32,
    pub flare_edge_start: f32,
    pub flare_edge_end: f32,
    pub flare_core_size: f32,
    pub flare_core_glow: f32,
    pub flare_burst_blades: f32,
    pub flare_burst_length: f32,
    pub flare_burst_sharp: f32,
    pub flare_burst_jitter: f32,
    pub flare_burst_spin: f32,
    pub flare_halo_size: f32,
    pub flare_halo_width: f32,
    pub flare_halo_glow: f32,
    pub flare_streak_length: f32,
    pub flare_streak_thickness: f32,
    pub flare_streak_falloff: f32,
    pub flare_streak_tight: f32,
    pub flare_streak_glow: f32,
    pub flare_streak_tilt: f32,
    pub flare_streak_grain: f32,
    pub flare_streak_chroma: f32,
    pub flare_ghosts: f32,
    pub flare_ghost_spacing: f32,
    pub flare_ghost_stride: f32,
    pub flare_ghost_scatter: f32,
    pub flare_ghost_size: f32,
    pub flare_ghost_size_step: f32,
    pub flare_ghost_size_scatter: f32,
    pub flare_ghost_blades: f32,
    pub flare_ghost_round: f32,
    pub flare_ghost_round_step: f32,
    pub flare_ghost_spin: f32,
    pub flare_ghost_fill: f32,
    pub flare_ghost_rim: f32,
    pub flare_ghost_rim_width: f32,
    pub flare_ghost_soft: f32,
    pub flare_ghost_chroma: f32,
    pub flare_ghost_glow: f32,
    pub flare_ring: f32,
    pub flare_ring_spacing: f32,
    pub flare_ring_size: f32,
    pub flare_ring_width: f32,
    pub flare_ring_blades: f32,
    pub flare_ring_chroma: f32,
    pub flare_ring_glow: f32,
    pub color_flare_core: Vec3,
    pub color_flare_halo: Vec3,
    pub color_flare_streak: Vec3,
    pub color_flare_streak_edge: Vec3,
    pub color_flare_ghost_a: Vec3,
    pub color_flare_ghost_b: Vec3,
    pub color_flare_ghost_c: Vec3,
    pub color_flare_ghost_d: Vec3,
    pub color_flare_ring: Vec3,
    pub disc_radius: f32,
    pub disc_radius_end: f32,
    pub disc_expand: f32,
    pub disc_height: f32,
    pub disc_span: f32,
    pub disc_lift: f32,
    pub disc_displace: f32,
    pub disc_noise_scale: f32,
    pub disc_noise_speed: f32,
    pub disc_turbulence: f32,
    pub disc_fill: f32,
    pub disc_rim: f32,
    pub disc_rim_power: f32,
    pub disc_seal: f32,
    pub disc_seal_width: f32,
    pub disc_edge: f32,
    pub disc_edge_width: f32,
    pub disc_cone_curve: f32,
    pub disc_dissolve: f32,
    pub disc_rings: f32,
    pub disc_spacing: f32,
    pub disc_ring_speed: f32,
    pub disc_ring_thickness: f32,
    pub disc_ring_sharp: f32,
    pub disc_reflect: f32,
    pub disc_standing: f32,
    pub disc_swell: f32,
    pub disc_corona_reach: f32,
    pub disc_corona: f32,
    pub disc_corona_length: f32,
    pub disc_corona_scale: f32,
    pub disc_corona_warp: f32,
    pub disc_corona_speed: f32,
    pub disc_corona_sharp: f32,
    pub disc_granule: f32,
    pub disc_granule_scale: f32,
    pub disc_rim_width: f32,
    pub disc_opacity: f32,
    pub disc_glow: f32,
    pub disc_soft_fade: f32,
    pub disc_color_body: Vec3,
    pub disc_color_rim: Vec3,
    pub disc_color_edge: Vec3,
    pub disc_color_corona: Vec3,
    pub ember_rate: f32,
    pub ember_size: f32,
    pub ember_speed: f32,
    pub ember_lifetime: f32,
    pub ember_gravity: f32,
    pub ember_stretch: f32,
    pub ember_scatter: f32,
    pub color_ember_a: Vec3,
    pub color_ember_b: Vec3,
    pub color_ember_c: Vec3,
    pub color_ember_d: Vec3,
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
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub mote_spread: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub ignite_size: f32,
    pub ignite_intensity: f32,
    pub ignite_flash: f32,
    pub ignite_embers: f32,
    pub color_ignite_a: Vec3,
    pub color_ignite_b: Vec3,
    pub color_ignite_c: Vec3,
    pub color_flash: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
}

impl SpellSettings for Solarlens {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.lens_altitude.read(t, "lensAltitude");
        self.lens_lead.read(t, "lensLead");
        self.lens_climb.read(t, "lensClimb");
        self.lens_bob.read(t, "lensBob");
        self.lens_bob_speed.read(t, "lensBobSpeed");
        self.lens_sway.read(t, "lensSway");
        self.lens_sway_speed.read(t, "lensSwaySpeed");
        self.focus_time.read(t, "focusTime");
        self.focus_curve.read(t, "focusCurve");
        self.focus_wide.read(t, "focusWide");
        self.focus_tight.read(t, "focusTight");
        self.focus_lift.read(t, "focusLift");
        self.walk_speed.read(t, "walkSpeed");
        self.walk_petals.read(t, "walkPetals");
        self.walk_inner.read(t, "walkInner");
        self.walk_outer.read(t, "walkOuter");
        self.walk_phase.read(t, "walkPhase");
        self.walk_wobble.read(t, "walkWobble");
        self.walk_wobble_rate.read(t, "walkWobbleRate");
        self.char_marks_per_turn.read(t, "charMarksPerTurn");
        self.char_mark_radius.read(t, "charMarkRadius");
        self.char_mark_life.read(t, "charMarkLife");
        self.char_depth.read(t, "charDepth");
        self.char_lift.read(t, "charLift");
        self.char_sharp.read(t, "charSharp");
        self.char_detail.read(t, "charDetail");
        self.char_edge.read(t, "charEdge");
        self.char_ragged.read(t, "charRagged");
        self.char_ragged_scale.read(t, "charRaggedScale");
        self.char_warp.read(t, "charWarp");
        self.char_relief.read(t, "charRelief");
        self.char_normal_step.read(t, "charNormalStep");
        self.char_ambient.read(t, "charAmbient");
        self.char_wrap.read(t, "charWrap");
        self.char_specular.read(t, "charSpecular");
        self.char_gloss.read(t, "charGloss");
        self.char_parallax.read(t, "charParallax");
        self.char_emissive.read(t, "charEmissive");
        self.char_opacity.read(t, "charOpacity");
        self.char_depth_fade.read(t, "charDepthFade");
        self.color_char_base.read(t, "colorCharBase");
        self.color_char_edge.read(t, "colorCharEdge");
        self.color_char_glow.read(t, "colorCharGlow");
        self.color_char_deep.read(t, "colorCharDeep");
        self.net_radius.read(t, "netRadius");
        self.net_depth.read(t, "netDepth");
        self.net_ior.read(t, "netIor");
        self.net_dispersion.read(t, "netDispersion");
        self.net_sample_step.read(t, "netSampleStep");
        self.net_absorb.read(t, "netAbsorb");
        self.net_fold_floor.read(t, "netFoldFloor");
        self.net_threshold.read(t, "netThreshold");
        self.net_gain.read(t, "netGain");
        self.net_sharpness.read(t, "netSharpness");
        self.net_rolloff.read(t, "netRolloff");
        self.net_amp.read(t, "netAmp");
        self.net_cell_scale.read(t, "netCellScale");
        self.net_cell_ratio.read(t, "netCellRatio");
        self.net_cell_jitter.read(t, "netCellJitter");
        self.net_drift_angle.read(t, "netDriftAngle");
        self.net_drift_speed.read(t, "netDriftSpeed");
        self.net_boil.read(t, "netBoil");
        self.net_ridge_mix.read(t, "netRidgeMix");
        self.net_ridge_scale.read(t, "netRidgeScale");
        self.net_ridge_power.read(t, "netRidgePower");
        self.net_penumbra.read(t, "netPenumbra");
        self.net_emissive.read(t, "netEmissive");
        self.net_opacity.read(t, "netOpacity");
        self.net_wash.read(t, "netWash");
        self.net_fringe_at.read(t, "netFringeAt");
        self.net_depth_fade.read(t, "netDepthFade");
        self.color_net.read(t, "colorNet");
        self.color_fringe.read(t, "colorFringe");
        self.color_wash.read(t, "colorWash");
        self.flare_intensity.read(t, "flareIntensity");
        self.flare_opacity.read(t, "flareOpacity");
        self.flare_headroom.read(t, "flareHeadroom");
        self.flare_occlusion.read(t, "flareOcclusion");
        self.flare_occ_radius.read(t, "flareOccRadius");
        self.flare_occ_taps.read(t, "flareOccTaps");
        self.flare_occ_fade.read(t, "flareOccFade");
        self.flare_occ_spin.read(t, "flareOccSpin");
        self.flare_edge_start.read(t, "flareEdgeStart");
        self.flare_edge_end.read(t, "flareEdgeEnd");
        self.flare_core_size.read(t, "flareCoreSize");
        self.flare_core_glow.read(t, "flareCoreGlow");
        self.flare_burst_blades.read(t, "flareBurstBlades");
        self.flare_burst_length.read(t, "flareBurstLength");
        self.flare_burst_sharp.read(t, "flareBurstSharp");
        self.flare_burst_jitter.read(t, "flareBurstJitter");
        self.flare_burst_spin.read(t, "flareBurstSpin");
        self.flare_halo_size.read(t, "flareHaloSize");
        self.flare_halo_width.read(t, "flareHaloWidth");
        self.flare_halo_glow.read(t, "flareHaloGlow");
        self.flare_streak_length.read(t, "flareStreakLength");
        self.flare_streak_thickness.read(t, "flareStreakThickness");
        self.flare_streak_falloff.read(t, "flareStreakFalloff");
        self.flare_streak_tight.read(t, "flareStreakTight");
        self.flare_streak_glow.read(t, "flareStreakGlow");
        self.flare_streak_tilt.read(t, "flareStreakTilt");
        self.flare_streak_grain.read(t, "flareStreakGrain");
        self.flare_streak_chroma.read(t, "flareStreakChroma");
        self.flare_ghosts.read(t, "flareGhosts");
        self.flare_ghost_spacing.read(t, "flareGhostSpacing");
        self.flare_ghost_stride.read(t, "flareGhostStride");
        self.flare_ghost_scatter.read(t, "flareGhostScatter");
        self.flare_ghost_size.read(t, "flareGhostSize");
        self.flare_ghost_size_step.read(t, "flareGhostSizeStep");
        self.flare_ghost_size_scatter.read(t, "flareGhostSizeScatter");
        self.flare_ghost_blades.read(t, "flareGhostBlades");
        self.flare_ghost_round.read(t, "flareGhostRound");
        self.flare_ghost_round_step.read(t, "flareGhostRoundStep");
        self.flare_ghost_spin.read(t, "flareGhostSpin");
        self.flare_ghost_fill.read(t, "flareGhostFill");
        self.flare_ghost_rim.read(t, "flareGhostRim");
        self.flare_ghost_rim_width.read(t, "flareGhostRimWidth");
        self.flare_ghost_soft.read(t, "flareGhostSoft");
        self.flare_ghost_chroma.read(t, "flareGhostChroma");
        self.flare_ghost_glow.read(t, "flareGhostGlow");
        self.flare_ring.read(t, "flareRing");
        self.flare_ring_spacing.read(t, "flareRingSpacing");
        self.flare_ring_size.read(t, "flareRingSize");
        self.flare_ring_width.read(t, "flareRingWidth");
        self.flare_ring_blades.read(t, "flareRingBlades");
        self.flare_ring_chroma.read(t, "flareRingChroma");
        self.flare_ring_glow.read(t, "flareRingGlow");
        self.color_flare_core.read(t, "colorFlareCore");
        self.color_flare_halo.read(t, "colorFlareHalo");
        self.color_flare_streak.read(t, "colorFlareStreak");
        self.color_flare_streak_edge.read(t, "colorFlareStreakEdge");
        self.color_flare_ghost_a.read(t, "colorFlareGhostA");
        self.color_flare_ghost_b.read(t, "colorFlareGhostB");
        self.color_flare_ghost_c.read(t, "colorFlareGhostC");
        self.color_flare_ghost_d.read(t, "colorFlareGhostD");
        self.color_flare_ring.read(t, "colorFlareRing");
        self.disc_radius.read(t, "discRadius");
        self.disc_radius_end.read(t, "discRadiusEnd");
        self.disc_expand.read(t, "discExpand");
        self.disc_height.read(t, "discHeight");
        self.disc_span.read(t, "discSpan");
        self.disc_lift.read(t, "discLift");
        self.disc_displace.read(t, "discDisplace");
        self.disc_noise_scale.read(t, "discNoiseScale");
        self.disc_noise_speed.read(t, "discNoiseSpeed");
        self.disc_turbulence.read(t, "discTurbulence");
        self.disc_fill.read(t, "discFill");
        self.disc_rim.read(t, "discRim");
        self.disc_rim_power.read(t, "discRimPower");
        self.disc_seal.read(t, "discSeal");
        self.disc_seal_width.read(t, "discSealWidth");
        self.disc_edge.read(t, "discEdge");
        self.disc_edge_width.read(t, "discEdgeWidth");
        self.disc_cone_curve.read(t, "discConeCurve");
        self.disc_dissolve.read(t, "discDissolve");
        self.disc_rings.read(t, "discRings");
        self.disc_spacing.read(t, "discSpacing");
        self.disc_ring_speed.read(t, "discRingSpeed");
        self.disc_ring_thickness.read(t, "discRingThickness");
        self.disc_ring_sharp.read(t, "discRingSharp");
        self.disc_reflect.read(t, "discReflect");
        self.disc_standing.read(t, "discStanding");
        self.disc_swell.read(t, "discSwell");
        self.disc_corona_reach.read(t, "discCoronaReach");
        self.disc_corona.read(t, "discCorona");
        self.disc_corona_length.read(t, "discCoronaLength");
        self.disc_corona_scale.read(t, "discCoronaScale");
        self.disc_corona_warp.read(t, "discCoronaWarp");
        self.disc_corona_speed.read(t, "discCoronaSpeed");
        self.disc_corona_sharp.read(t, "discCoronaSharp");
        self.disc_granule.read(t, "discGranule");
        self.disc_granule_scale.read(t, "discGranuleScale");
        self.disc_rim_width.read(t, "discRimWidth");
        self.disc_opacity.read(t, "discOpacity");
        self.disc_glow.read(t, "discGlow");
        self.disc_soft_fade.read(t, "discSoftFade");
        self.disc_color_body.read(t, "discColorBody");
        self.disc_color_rim.read(t, "discColorRim");
        self.disc_color_edge.read(t, "discColorEdge");
        self.disc_color_corona.read(t, "discColorCorona");
        self.ember_rate.read(t, "emberRate");
        self.ember_size.read(t, "emberSize");
        self.ember_speed.read(t, "emberSpeed");
        self.ember_lifetime.read(t, "emberLifetime");
        self.ember_gravity.read(t, "emberGravity");
        self.ember_stretch.read(t, "emberStretch");
        self.ember_scatter.read(t, "emberScatter");
        self.color_ember_a.read(t, "colorEmberA");
        self.color_ember_b.read(t, "colorEmberB");
        self.color_ember_c.read(t, "colorEmberC");
        self.color_ember_d.read(t, "colorEmberD");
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
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_spread.read(t, "moteSpread");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_speed.read(t, "lightPulseSpeed");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.ignite_size.read(t, "igniteSize");
        self.ignite_intensity.read(t, "igniteIntensity");
        self.ignite_flash.read(t, "igniteFlash");
        self.ignite_embers.read(t, "igniteEmbers");
        self.color_ignite_a.read(t, "colorIgniteA");
        self.color_ignite_b.read(t, "colorIgniteB");
        self.color_ignite_c.read(t, "colorIgniteC");
        self.color_flash.read(t, "colorFlash");
        self.impact_shake.read(t, "impactShake");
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
