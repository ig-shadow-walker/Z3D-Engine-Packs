//! Geyser's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `geyser.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Geyser {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub pre_fill: f32,
    pub vent_rise: f32,
    pub charge_time: f32,
    pub hold_time: f32,
    pub collapse_time: f32,
    pub surge: f32,
    pub surge_rate: f32,
    pub jet_height: f32,
    pub jet_base: f32,
    pub jet_taper: f32,
    pub light_ride: f32,
    pub light_height: f32,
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
    pub droplets: f32,
    pub seed_at: f32,
    pub gravity: f32,
    pub column_speed: f32,
    pub swirl_carry: f32,
    pub spread_speed: f32,
    pub drop_radius: f32,
    pub drop_size_jitter: f32,
    pub drop_stretch: f32,
    pub drop_align: f32,
    pub drop_spin: f32,
    pub drop_flash: f32,
    pub drop_path_curve: f32,
    pub drop_apex_curve: f32,
    pub drop_window: f32,
    pub drop_lead: f32,
    pub drop_speed_jitter: f32,
    pub drop_fill_bias: f32,
    pub drop_fill_scatter: f32,
    pub drop_hash_cell: f32,
    pub drop_ring_bias: f32,
    pub drop_linger: f32,
    pub drop_sink: f32,
    pub ripple_strength: f32,
    pub splash_per_drop: f32,
    pub trail_span: f32,
    pub trail_burn: f32,
    pub trail_width: f32,
    pub trail_taper: f32,
    pub trail_lift: f32,
    pub trail_opacity: f32,
    pub trail_glow: f32,
    pub trail_core: f32,
    pub trail_head_bias: f32,
    pub trail_noise: f32,
    pub trail_noise_scale: f32,
    pub trail_noise_speed: f32,
    pub trail_soft_fade: f32,
    pub color_trail_a: Vec3,
    pub color_trail_b: Vec3,
    pub color_trail_c: Vec3,
    pub color_trail_d: Vec3,
    pub drop_facets: f32,
    pub drop_rings: f32,
    pub drop_taper: f32,
    pub drop_pinch: f32,
    pub color_drop_clear: Vec3,
    pub color_drop_froth: Vec3,
    pub color_drop_spot: Vec3,
    pub color_drop_rim: Vec3,
    pub drop_ior: f32,
    pub drop_spot: f32,
    pub drop_spot_power: f32,
    pub drop_rim: f32,
    pub drop_rim_power: f32,
    pub drop_froth: f32,
    pub drop_froth_fade: f32,
    pub drop_ambient: f32,
    pub drop_shade: f32,
    pub drop_flash_gain: f32,
    pub drop_glow: f32,
    pub drop_opacity: f32,
    pub drop_soft_fade: f32,
    pub pool_height: f32,
    pub pool_opacity: f32,
    pub round: f32,
    pub edge_soft: f32,
    pub edge_noise: f32,
    pub edge_scale: f32,
    pub contact_fade: f32,
    pub wave_amp_a: f32,
    pub wave_amp_b: f32,
    pub wave_amp_c: f32,
    pub wave_amp_d: f32,
    pub wave_length_a: f32,
    pub wave_length_b: f32,
    pub wave_length_c: f32,
    pub wave_length_d: f32,
    pub wave_speed_a: f32,
    pub wave_speed_b: f32,
    pub wave_speed_c: f32,
    pub wave_speed_d: f32,
    pub wave_angle_a: f32,
    pub wave_angle_b: f32,
    pub wave_angle_c: f32,
    pub wave_angle_d: f32,
    pub steepness: f32,
    pub chop: f32,
    pub chop_scale: f32,
    pub chop_speed: f32,
    pub detail: f32,
    pub detail_scale: f32,
    pub detail_speed: f32,
    pub ripple_amp: f32,
    pub ripple_speed: f32,
    pub ripple_length: f32,
    pub ripple_width: f32,
    pub ripple_decay: f32,
    pub ripple_spread: f32,
    pub flow_angle: f32,
    pub flow_speed: f32,
    pub flow_radial: f32,
    pub flow_radial_fall: f32,
    pub flow_eddy: f32,
    pub flow_eddy_scale: f32,
    pub flow_eddy_speed: f32,
    pub flow_gravity: f32,
    pub foam: f32,
    pub foam_scale: f32,
    pub foam_sharp: f32,
    pub foam_crest: f32,
    pub foam_speed: f32,
    pub pool_depth: f32,
    pub depth_tint: f32,
    pub translucency: f32,
    pub ambient: f32,
    pub specular: f32,
    pub shininess: f32,
    pub fresnel: f32,
    pub env_intensity: f32,
    pub sky_intensity: f32,
    pub pool_glow: f32,
    pub normal_eps: f32,
    pub color_deep: Vec3,
    pub color_shallow: Vec3,
    pub color_foam: Vec3,
    pub color_spec: Vec3,
    pub color_sky: Vec3,
    pub spray_rate: f32,
    pub spray_speed: f32,
    pub spray_size: f32,
    pub spray_lifetime: f32,
    pub spray_gravity: f32,
    pub spray_turbulence: f32,
    pub color_spray_a: Vec3,
    pub color_spray_b: Vec3,
    pub color_spray_c: Vec3,
    pub color_spray_d: Vec3,
    pub steam_rate: f32,
    pub steam_speed: f32,
    pub steam_size: f32,
    pub steam_lifetime: f32,
    pub steam_rise: f32,
    pub steam_opacity: f32,
    pub color_steam_a: Vec3,
    pub color_steam_b: Vec3,
    pub color_steam_c: Vec3,
    pub color_steam_d: Vec3,
    pub grit_rate: f32,
    pub grit_speed: f32,
    pub grit_size: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub wet_marks: f32,
    pub wet_radius: f32,
    pub wet_life: f32,
    pub wet_intensity: f32,
    pub color_wet: Vec3,
    pub color_wet_edge: Vec3,
    pub vent_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub vent_flash: f32,
    pub color_flash: Vec3,
    pub light_color: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
}

impl SpellSettings for Geyser {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.pre_fill.read(t, "preFill");
        self.vent_rise.read(t, "ventRise");
        self.charge_time.read(t, "chargeTime");
        self.hold_time.read(t, "holdTime");
        self.collapse_time.read(t, "collapseTime");
        self.surge.read(t, "surge");
        self.surge_rate.read(t, "surgeRate");
        self.jet_height.read(t, "jetHeight");
        self.jet_base.read(t, "jetBase");
        self.jet_taper.read(t, "jetTaper");
        self.light_ride.read(t, "lightRide");
        self.light_height.read(t, "lightHeight");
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
        self.droplets.read(t, "droplets");
        self.seed_at.read(t, "seedAt");
        self.gravity.read(t, "gravity");
        self.column_speed.read(t, "columnSpeed");
        self.swirl_carry.read(t, "swirlCarry");
        self.spread_speed.read(t, "spreadSpeed");
        self.drop_radius.read(t, "dropRadius");
        self.drop_size_jitter.read(t, "dropSizeJitter");
        self.drop_stretch.read(t, "dropStretch");
        self.drop_align.read(t, "dropAlign");
        self.drop_spin.read(t, "dropSpin");
        self.drop_flash.read(t, "dropFlash");
        self.drop_path_curve.read(t, "dropPathCurve");
        self.drop_apex_curve.read(t, "dropApexCurve");
        self.drop_window.read(t, "dropWindow");
        self.drop_lead.read(t, "dropLead");
        self.drop_speed_jitter.read(t, "dropSpeedJitter");
        self.drop_fill_bias.read(t, "dropFillBias");
        self.drop_fill_scatter.read(t, "dropFillScatter");
        self.drop_hash_cell.read(t, "dropHashCell");
        self.drop_ring_bias.read(t, "dropRingBias");
        self.drop_linger.read(t, "dropLinger");
        self.drop_sink.read(t, "dropSink");
        self.ripple_strength.read(t, "rippleStrength");
        self.splash_per_drop.read(t, "splashPerDrop");
        self.trail_span.read(t, "trailSpan");
        self.trail_burn.read(t, "trailBurn");
        self.trail_width.read(t, "trailWidth");
        self.trail_taper.read(t, "trailTaper");
        self.trail_lift.read(t, "trailLift");
        self.trail_opacity.read(t, "trailOpacity");
        self.trail_glow.read(t, "trailGlow");
        self.trail_core.read(t, "trailCore");
        self.trail_head_bias.read(t, "trailHeadBias");
        self.trail_noise.read(t, "trailNoise");
        self.trail_noise_scale.read(t, "trailNoiseScale");
        self.trail_noise_speed.read(t, "trailNoiseSpeed");
        self.trail_soft_fade.read(t, "trailSoftFade");
        self.color_trail_a.read(t, "colorTrailA");
        self.color_trail_b.read(t, "colorTrailB");
        self.color_trail_c.read(t, "colorTrailC");
        self.color_trail_d.read(t, "colorTrailD");
        self.drop_facets.read(t, "dropFacets");
        self.drop_rings.read(t, "dropRings");
        self.drop_taper.read(t, "dropTaper");
        self.drop_pinch.read(t, "dropPinch");
        self.color_drop_clear.read(t, "colorDropClear");
        self.color_drop_froth.read(t, "colorDropFroth");
        self.color_drop_spot.read(t, "colorDropSpot");
        self.color_drop_rim.read(t, "colorDropRim");
        self.drop_ior.read(t, "dropIor");
        self.drop_spot.read(t, "dropSpot");
        self.drop_spot_power.read(t, "dropSpotPower");
        self.drop_rim.read(t, "dropRim");
        self.drop_rim_power.read(t, "dropRimPower");
        self.drop_froth.read(t, "dropFroth");
        self.drop_froth_fade.read(t, "dropFrothFade");
        self.drop_ambient.read(t, "dropAmbient");
        self.drop_shade.read(t, "dropShade");
        self.drop_flash_gain.read(t, "dropFlashGain");
        self.drop_glow.read(t, "dropGlow");
        self.drop_opacity.read(t, "dropOpacity");
        self.drop_soft_fade.read(t, "dropSoftFade");
        self.pool_height.read(t, "poolHeight");
        self.pool_opacity.read(t, "poolOpacity");
        self.round.read(t, "round");
        self.edge_soft.read(t, "edgeSoft");
        self.edge_noise.read(t, "edgeNoise");
        self.edge_scale.read(t, "edgeScale");
        self.contact_fade.read(t, "contactFade");
        self.wave_amp_a.read(t, "waveAmpA");
        self.wave_amp_b.read(t, "waveAmpB");
        self.wave_amp_c.read(t, "waveAmpC");
        self.wave_amp_d.read(t, "waveAmpD");
        self.wave_length_a.read(t, "waveLengthA");
        self.wave_length_b.read(t, "waveLengthB");
        self.wave_length_c.read(t, "waveLengthC");
        self.wave_length_d.read(t, "waveLengthD");
        self.wave_speed_a.read(t, "waveSpeedA");
        self.wave_speed_b.read(t, "waveSpeedB");
        self.wave_speed_c.read(t, "waveSpeedC");
        self.wave_speed_d.read(t, "waveSpeedD");
        self.wave_angle_a.read(t, "waveAngleA");
        self.wave_angle_b.read(t, "waveAngleB");
        self.wave_angle_c.read(t, "waveAngleC");
        self.wave_angle_d.read(t, "waveAngleD");
        self.steepness.read(t, "steepness");
        self.chop.read(t, "chop");
        self.chop_scale.read(t, "chopScale");
        self.chop_speed.read(t, "chopSpeed");
        self.detail.read(t, "detail");
        self.detail_scale.read(t, "detailScale");
        self.detail_speed.read(t, "detailSpeed");
        self.ripple_amp.read(t, "rippleAmp");
        self.ripple_speed.read(t, "rippleSpeed");
        self.ripple_length.read(t, "rippleLength");
        self.ripple_width.read(t, "rippleWidth");
        self.ripple_decay.read(t, "rippleDecay");
        self.ripple_spread.read(t, "rippleSpread");
        self.flow_angle.read(t, "flowAngle");
        self.flow_speed.read(t, "flowSpeed");
        self.flow_radial.read(t, "flowRadial");
        self.flow_radial_fall.read(t, "flowRadialFall");
        self.flow_eddy.read(t, "flowEddy");
        self.flow_eddy_scale.read(t, "flowEddyScale");
        self.flow_eddy_speed.read(t, "flowEddySpeed");
        self.flow_gravity.read(t, "flowGravity");
        self.foam.read(t, "foam");
        self.foam_scale.read(t, "foamScale");
        self.foam_sharp.read(t, "foamSharp");
        self.foam_crest.read(t, "foamCrest");
        self.foam_speed.read(t, "foamSpeed");
        self.pool_depth.read(t, "poolDepth");
        self.depth_tint.read(t, "depthTint");
        self.translucency.read(t, "translucency");
        self.ambient.read(t, "ambient");
        self.specular.read(t, "specular");
        self.shininess.read(t, "shininess");
        self.fresnel.read(t, "fresnel");
        self.env_intensity.read(t, "envIntensity");
        self.sky_intensity.read(t, "skyIntensity");
        self.pool_glow.read(t, "poolGlow");
        self.normal_eps.read(t, "normalEps");
        self.color_deep.read(t, "colorDeep");
        self.color_shallow.read(t, "colorShallow");
        self.color_foam.read(t, "colorFoam");
        self.color_spec.read(t, "colorSpec");
        self.color_sky.read(t, "colorSky");
        self.spray_rate.read(t, "sprayRate");
        self.spray_speed.read(t, "spraySpeed");
        self.spray_size.read(t, "spraySize");
        self.spray_lifetime.read(t, "sprayLifetime");
        self.spray_gravity.read(t, "sprayGravity");
        self.spray_turbulence.read(t, "sprayTurbulence");
        self.color_spray_a.read(t, "colorSprayA");
        self.color_spray_b.read(t, "colorSprayB");
        self.color_spray_c.read(t, "colorSprayC");
        self.color_spray_d.read(t, "colorSprayD");
        self.steam_rate.read(t, "steamRate");
        self.steam_speed.read(t, "steamSpeed");
        self.steam_size.read(t, "steamSize");
        self.steam_lifetime.read(t, "steamLifetime");
        self.steam_rise.read(t, "steamRise");
        self.steam_opacity.read(t, "steamOpacity");
        self.color_steam_a.read(t, "colorSteamA");
        self.color_steam_b.read(t, "colorSteamB");
        self.color_steam_c.read(t, "colorSteamC");
        self.color_steam_d.read(t, "colorSteamD");
        self.grit_rate.read(t, "gritRate");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_size.read(t, "gritSize");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.wet_marks.read(t, "wetMarks");
        self.wet_radius.read(t, "wetRadius");
        self.wet_life.read(t, "wetLife");
        self.wet_intensity.read(t, "wetIntensity");
        self.color_wet.read(t, "colorWet");
        self.color_wet_edge.read(t, "colorWetEdge");
        self.vent_shake.read(t, "ventShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.vent_flash.read(t, "ventFlash");
        self.color_flash.read(t, "colorFlash");
        self.light_color.read(t, "lightColor");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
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
