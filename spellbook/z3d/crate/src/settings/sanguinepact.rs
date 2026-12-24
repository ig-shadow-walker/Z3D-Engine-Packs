//! Sanguine Pact's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `sanguinepact.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Sanguinepact {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub hold_time: f32,
    pub seal_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub climb_time: f32,
    pub column_time: f32,
    pub seal_snap: f32,
    pub seal_hold: f32,
    pub pool_scale: f32,
    pub pool_height: f32,
    pub pool_edge: f32,
    pub pool_ragged: f32,
    pub pool_ragged_scale: f32,
    pub pool_warp: f32,
    pub pool_relief: f32,
    pub pool_normal_step: f32,
    pub pool_ambient: f32,
    pub pool_wrap: f32,
    pub pool_specular: f32,
    pub pool_gloss: f32,
    pub pool_parallax: f32,
    pub pool_cell: f32,
    pub pool_lift: f32,
    pub pool_depth: f32,
    pub pool_thickness: f32,
    pub pool_detail: f32,
    pub pool_speed: f32,
    pub pool_flow: f32,
    pub pool_wind_angle: f32,
    pub pool_emissive: f32,
    pub pool_opacity: f32,
    pub pool_depth_fade: f32,
    pub color_pool_base: Vec3,
    pub color_pool_edge: Vec3,
    pub color_pool_glow: Vec3,
    pub color_pool_deep: Vec3,
    pub mist_scale: f32,
    pub mist_height: f32,
    pub mist_steps: f32,
    pub mist_jitter: f32,
    pub mist_contact: f32,
    pub mist_margin: f32,
    pub mist_round: f32,
    pub mist_height_bias: f32,
    pub mist_feather: f32,
    pub mist_hollow: f32,
    pub mist_throat: f32,
    pub mist_density: f32,
    pub mist_density_curve: f32,
    pub mist_softness: f32,
    pub mist_noise_frequency: f32,
    pub mist_noise_strength: f32,
    pub mist_noise_warp: f32,
    pub mist_octaves: f32,
    pub mist_detail: f32,
    pub mist_flow_x: f32,
    pub mist_flow_y: f32,
    pub mist_flow_z: f32,
    pub mist_jet: f32,
    pub mist_rise: f32,
    pub mist_swirl: f32,
    pub mist_flatten: f32,
    pub mist_absorption: f32,
    pub mist_scatter: f32,
    pub mist_ambient: f32,
    pub mist_anisotropy: f32,
    pub mist_emission: f32,
    pub mist_emission_curve: f32,
    pub mist_shadow_taps: f32,
    pub mist_shadow_strength: f32,
    pub mist_shadow_length: f32,
    pub mist_opacity: f32,
    pub mist_boil_rate: f32,
    pub mist_boil_scale: f32,
    pub mist_boil_size: f32,
    pub mist_boil_pop: f32,
    pub mist_boil_warp: f32,
    pub mist_boil_depth: f32,
    pub mist_boil_flash: f32,
    pub mist_speck_density: f32,
    pub mist_speck_scale: f32,
    pub mist_speck_size: f32,
    pub mist_speck_glow: f32,
    pub mist_void_bite: f32,
    pub mist_color_core: Vec3,
    pub mist_color_mid: Vec3,
    pub mist_color_edge: Vec3,
    pub mist_color_deep: Vec3,
    pub mist_color_light: Vec3,
    pub mist_color_event: Vec3,
    pub mist_color_speck: Vec3,
    pub bead_count: f32,
    pub bead_size: f32,
    pub bead_size_jitter: f32,
    pub bead_climb_base: f32,
    pub bead_climb_top: f32,
    pub bead_wobble: f32,
    pub bead_wobble_rate: f32,
    pub bead_reveal_spread: f32,
    pub bead_ambient: f32,
    pub bead_wrap: f32,
    pub bead_specular: f32,
    pub bead_gloss: f32,
    pub bead_fresnel: f32,
    pub bead_glow: f32,
    pub bead_opacity: f32,
    pub bead_tint_along: f32,
    pub bead_tint_jitter: f32,
    pub color_bead_body: Vec3,
    pub color_bead_deep: Vec3,
    pub color_bead_rim: Vec3,
    pub color_bead_sheen: Vec3,
    pub orbit_scale: f32,
    pub orbit_radius_jitter: f32,
    pub orbit_eccentric: f32,
    pub orbit_tilt: f32,
    pub orbit_tilt_spread: f32,
    pub orbit_node_jitter: f32,
    pub orbit_spin: f32,
    pub orbit_spin_jitter: f32,
    pub rim_scale: f32,
    pub rim_height: f32,
    pub rim_merge: f32,
    pub rim_merge_stretch: f32,
    pub thread_count: f32,
    pub thread_radius_scale: f32,
    pub thread_pole_height: f32,
    pub thread_arc: f32,
    pub thread_spin: f32,
    pub thread_wobble: f32,
    pub thread_tilt: f32,
    pub thread_tilt_spread: f32,
    pub thread_radius_jitter: f32,
    pub thread_kink: f32,
    pub thread_width_scale: f32,
    pub thread_dim: f32,
    pub rim_arcs: f32,
    pub rim_span: f32,
    pub rim_speed: f32,
    pub rim_arc_lift: f32,
    pub rim_arc_jitter: f32,
    pub rim_arc_hug: f32,
    pub rim_kink: f32,
    pub rim_width_scale: f32,
    pub rim_dim: f32,
    pub leash_count: f32,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub leash_sag: f32,
    pub leash_spread: f32,
    pub leash_spread_near: f32,
    pub leash_spread_curve: f32,
    pub leash_twist: f32,
    pub leash_twist_speed: f32,
    pub leash_converge: f32,
    pub leash_kink: f32,
    pub leash_width_scale: f32,
    pub leash_dim: f32,
    pub thread_width: f32,
    pub thread_glow_width: f32,
    pub thread_glow_opacity: f32,
    pub thread_jitter: f32,
    pub thread_jitter_scale: f32,
    pub thread_octaves: f32,
    pub thread_jitter_falloff: f32,
    pub thread_crawl: f32,
    pub thread_pinch: f32,
    pub thread_restrike: f32,
    pub thread_flicker: f32,
    pub thread_flicker_speed: f32,
    pub thread_strand_flash: f32,
    pub thread_core_sharp: f32,
    pub thread_glow_falloff: f32,
    pub thread_soft_fade: f32,
    pub thread_opacity: f32,
    pub thread_glow: f32,
    pub color_thread_core: Vec3,
    pub color_thread_inner: Vec3,
    pub color_thread_outer: Vec3,
    pub color_thread_halo: Vec3,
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
    pub drip_rate: f32,
    pub drip_size: f32,
    pub drip_speed: f32,
    pub drip_lifetime: f32,
    pub drip_gravity: f32,
    pub color_drip_a: Vec3,
    pub color_drip_b: Vec3,
    pub color_drip_c: Vec3,
    pub color_drip_d: Vec3,
    pub seal_burst_size: f32,
    pub seal_burst_intensity: f32,
    pub seal_drips: f32,
    pub seal_motes: f32,
    pub seal_shock_radius: f32,
    pub seal_shake: f32,
    pub seal_shake_duration: f32,
    pub seal_flash: f32,
    pub rumble: f32,
    pub color_seal_a: Vec3,
    pub color_seal_b: Vec3,
    pub color_seal_c: Vec3,
    pub color_seal_shock_a: Vec3,
    pub color_seal_shock_b: Vec3,
    pub color_flash: Vec3,
    pub stain_radius: f32,
    pub stain_life: f32,
    pub stain_intensity: f32,
    pub color_stain_a: Vec3,
    pub color_stain_b: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Sanguinepact {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.hold_time.read(t, "holdTime");
        self.seal_time.read(t, "sealTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.climb_time.read(t, "climbTime");
        self.column_time.read(t, "columnTime");
        self.seal_snap.read(t, "sealSnap");
        self.seal_hold.read(t, "sealHold");
        self.pool_scale.read(t, "poolScale");
        self.pool_height.read(t, "poolHeight");
        self.pool_edge.read(t, "poolEdge");
        self.pool_ragged.read(t, "poolRagged");
        self.pool_ragged_scale.read(t, "poolRaggedScale");
        self.pool_warp.read(t, "poolWarp");
        self.pool_relief.read(t, "poolRelief");
        self.pool_normal_step.read(t, "poolNormalStep");
        self.pool_ambient.read(t, "poolAmbient");
        self.pool_wrap.read(t, "poolWrap");
        self.pool_specular.read(t, "poolSpecular");
        self.pool_gloss.read(t, "poolGloss");
        self.pool_parallax.read(t, "poolParallax");
        self.pool_cell.read(t, "poolCell");
        self.pool_lift.read(t, "poolLift");
        self.pool_depth.read(t, "poolDepth");
        self.pool_thickness.read(t, "poolThickness");
        self.pool_detail.read(t, "poolDetail");
        self.pool_speed.read(t, "poolSpeed");
        self.pool_flow.read(t, "poolFlow");
        self.pool_wind_angle.read(t, "poolWindAngle");
        self.pool_emissive.read(t, "poolEmissive");
        self.pool_opacity.read(t, "poolOpacity");
        self.pool_depth_fade.read(t, "poolDepthFade");
        self.color_pool_base.read(t, "colorPoolBase");
        self.color_pool_edge.read(t, "colorPoolEdge");
        self.color_pool_glow.read(t, "colorPoolGlow");
        self.color_pool_deep.read(t, "colorPoolDeep");
        self.mist_scale.read(t, "mistScale");
        self.mist_height.read(t, "mistHeight");
        self.mist_steps.read(t, "mistSteps");
        self.mist_jitter.read(t, "mistJitter");
        self.mist_contact.read(t, "mistContact");
        self.mist_margin.read(t, "mistMargin");
        self.mist_round.read(t, "mistRound");
        self.mist_height_bias.read(t, "mistHeightBias");
        self.mist_feather.read(t, "mistFeather");
        self.mist_hollow.read(t, "mistHollow");
        self.mist_throat.read(t, "mistThroat");
        self.mist_density.read(t, "mistDensity");
        self.mist_density_curve.read(t, "mistDensityCurve");
        self.mist_softness.read(t, "mistSoftness");
        self.mist_noise_frequency.read(t, "mistNoiseFrequency");
        self.mist_noise_strength.read(t, "mistNoiseStrength");
        self.mist_noise_warp.read(t, "mistNoiseWarp");
        self.mist_octaves.read(t, "mistOctaves");
        self.mist_detail.read(t, "mistDetail");
        self.mist_flow_x.read(t, "mistFlowX");
        self.mist_flow_y.read(t, "mistFlowY");
        self.mist_flow_z.read(t, "mistFlowZ");
        self.mist_jet.read(t, "mistJet");
        self.mist_rise.read(t, "mistRise");
        self.mist_swirl.read(t, "mistSwirl");
        self.mist_flatten.read(t, "mistFlatten");
        self.mist_absorption.read(t, "mistAbsorption");
        self.mist_scatter.read(t, "mistScatter");
        self.mist_ambient.read(t, "mistAmbient");
        self.mist_anisotropy.read(t, "mistAnisotropy");
        self.mist_emission.read(t, "mistEmission");
        self.mist_emission_curve.read(t, "mistEmissionCurve");
        self.mist_shadow_taps.read(t, "mistShadowTaps");
        self.mist_shadow_strength.read(t, "mistShadowStrength");
        self.mist_shadow_length.read(t, "mistShadowLength");
        self.mist_opacity.read(t, "mistOpacity");
        self.mist_boil_rate.read(t, "mistBoilRate");
        self.mist_boil_scale.read(t, "mistBoilScale");
        self.mist_boil_size.read(t, "mistBoilSize");
        self.mist_boil_pop.read(t, "mistBoilPop");
        self.mist_boil_warp.read(t, "mistBoilWarp");
        self.mist_boil_depth.read(t, "mistBoilDepth");
        self.mist_boil_flash.read(t, "mistBoilFlash");
        self.mist_speck_density.read(t, "mistSpeckDensity");
        self.mist_speck_scale.read(t, "mistSpeckScale");
        self.mist_speck_size.read(t, "mistSpeckSize");
        self.mist_speck_glow.read(t, "mistSpeckGlow");
        self.mist_void_bite.read(t, "mistVoidBite");
        self.mist_color_core.read(t, "mistColorCore");
        self.mist_color_mid.read(t, "mistColorMid");
        self.mist_color_edge.read(t, "mistColorEdge");
        self.mist_color_deep.read(t, "mistColorDeep");
        self.mist_color_light.read(t, "mistColorLight");
        self.mist_color_event.read(t, "mistColorEvent");
        self.mist_color_speck.read(t, "mistColorSpeck");
        self.bead_count.read(t, "beadCount");
        self.bead_size.read(t, "beadSize");
        self.bead_size_jitter.read(t, "beadSizeJitter");
        self.bead_climb_base.read(t, "beadClimbBase");
        self.bead_climb_top.read(t, "beadClimbTop");
        self.bead_wobble.read(t, "beadWobble");
        self.bead_wobble_rate.read(t, "beadWobbleRate");
        self.bead_reveal_spread.read(t, "beadRevealSpread");
        self.bead_ambient.read(t, "beadAmbient");
        self.bead_wrap.read(t, "beadWrap");
        self.bead_specular.read(t, "beadSpecular");
        self.bead_gloss.read(t, "beadGloss");
        self.bead_fresnel.read(t, "beadFresnel");
        self.bead_glow.read(t, "beadGlow");
        self.bead_opacity.read(t, "beadOpacity");
        self.bead_tint_along.read(t, "beadTintAlong");
        self.bead_tint_jitter.read(t, "beadTintJitter");
        self.color_bead_body.read(t, "colorBeadBody");
        self.color_bead_deep.read(t, "colorBeadDeep");
        self.color_bead_rim.read(t, "colorBeadRim");
        self.color_bead_sheen.read(t, "colorBeadSheen");
        self.orbit_scale.read(t, "orbitScale");
        self.orbit_radius_jitter.read(t, "orbitRadiusJitter");
        self.orbit_eccentric.read(t, "orbitEccentric");
        self.orbit_tilt.read(t, "orbitTilt");
        self.orbit_tilt_spread.read(t, "orbitTiltSpread");
        self.orbit_node_jitter.read(t, "orbitNodeJitter");
        self.orbit_spin.read(t, "orbitSpin");
        self.orbit_spin_jitter.read(t, "orbitSpinJitter");
        self.rim_scale.read(t, "rimScale");
        self.rim_height.read(t, "rimHeight");
        self.rim_merge.read(t, "rimMerge");
        self.rim_merge_stretch.read(t, "rimMergeStretch");
        self.thread_count.read(t, "threadCount");
        self.thread_radius_scale.read(t, "threadRadiusScale");
        self.thread_pole_height.read(t, "threadPoleHeight");
        self.thread_arc.read(t, "threadArc");
        self.thread_spin.read(t, "threadSpin");
        self.thread_wobble.read(t, "threadWobble");
        self.thread_tilt.read(t, "threadTilt");
        self.thread_tilt_spread.read(t, "threadTiltSpread");
        self.thread_radius_jitter.read(t, "threadRadiusJitter");
        self.thread_kink.read(t, "threadKink");
        self.thread_width_scale.read(t, "threadWidthScale");
        self.thread_dim.read(t, "threadDim");
        self.rim_arcs.read(t, "rimArcs");
        self.rim_span.read(t, "rimSpan");
        self.rim_speed.read(t, "rimSpeed");
        self.rim_arc_lift.read(t, "rimArcLift");
        self.rim_arc_jitter.read(t, "rimArcJitter");
        self.rim_arc_hug.read(t, "rimArcHug");
        self.rim_kink.read(t, "rimKink");
        self.rim_width_scale.read(t, "rimWidthScale");
        self.rim_dim.read(t, "rimDim");
        self.leash_count.read(t, "leashCount");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.leash_sag.read(t, "leashSag");
        self.leash_spread.read(t, "leashSpread");
        self.leash_spread_near.read(t, "leashSpreadNear");
        self.leash_spread_curve.read(t, "leashSpreadCurve");
        self.leash_twist.read(t, "leashTwist");
        self.leash_twist_speed.read(t, "leashTwistSpeed");
        self.leash_converge.read(t, "leashConverge");
        self.leash_kink.read(t, "leashKink");
        self.leash_width_scale.read(t, "leashWidthScale");
        self.leash_dim.read(t, "leashDim");
        self.thread_width.read(t, "threadWidth");
        self.thread_glow_width.read(t, "threadGlowWidth");
        self.thread_glow_opacity.read(t, "threadGlowOpacity");
        self.thread_jitter.read(t, "threadJitter");
        self.thread_jitter_scale.read(t, "threadJitterScale");
        self.thread_octaves.read(t, "threadOctaves");
        self.thread_jitter_falloff.read(t, "threadJitterFalloff");
        self.thread_crawl.read(t, "threadCrawl");
        self.thread_pinch.read(t, "threadPinch");
        self.thread_restrike.read(t, "threadRestrike");
        self.thread_flicker.read(t, "threadFlicker");
        self.thread_flicker_speed.read(t, "threadFlickerSpeed");
        self.thread_strand_flash.read(t, "threadStrandFlash");
        self.thread_core_sharp.read(t, "threadCoreSharp");
        self.thread_glow_falloff.read(t, "threadGlowFalloff");
        self.thread_soft_fade.read(t, "threadSoftFade");
        self.thread_opacity.read(t, "threadOpacity");
        self.thread_glow.read(t, "threadGlow");
        self.color_thread_core.read(t, "colorThreadCore");
        self.color_thread_inner.read(t, "colorThreadInner");
        self.color_thread_outer.read(t, "colorThreadOuter");
        self.color_thread_halo.read(t, "colorThreadHalo");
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
        self.drip_rate.read(t, "dripRate");
        self.drip_size.read(t, "dripSize");
        self.drip_speed.read(t, "dripSpeed");
        self.drip_lifetime.read(t, "dripLifetime");
        self.drip_gravity.read(t, "dripGravity");
        self.color_drip_a.read(t, "colorDripA");
        self.color_drip_b.read(t, "colorDripB");
        self.color_drip_c.read(t, "colorDripC");
        self.color_drip_d.read(t, "colorDripD");
        self.seal_burst_size.read(t, "sealBurstSize");
        self.seal_burst_intensity.read(t, "sealBurstIntensity");
        self.seal_drips.read(t, "sealDrips");
        self.seal_motes.read(t, "sealMotes");
        self.seal_shock_radius.read(t, "sealShockRadius");
        self.seal_shake.read(t, "sealShake");
        self.seal_shake_duration.read(t, "sealShakeDuration");
        self.seal_flash.read(t, "sealFlash");
        self.rumble.read(t, "rumble");
        self.color_seal_a.read(t, "colorSealA");
        self.color_seal_b.read(t, "colorSealB");
        self.color_seal_c.read(t, "colorSealC");
        self.color_seal_shock_a.read(t, "colorSealShockA");
        self.color_seal_shock_b.read(t, "colorSealShockB");
        self.color_flash.read(t, "colorFlash");
        self.stain_radius.read(t, "stainRadius");
        self.stain_life.read(t, "stainLife");
        self.stain_intensity.read(t, "stainIntensity");
        self.color_stain_a.read(t, "colorStainA");
        self.color_stain_b.read(t, "colorStainB");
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
