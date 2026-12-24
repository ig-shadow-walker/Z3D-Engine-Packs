//! Sunspear's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `sunspear.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Sunspear {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub disc_hold: f32,
    pub disc_fade: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub hand_height: f32,
    pub land_height: f32,
    pub spear_flight: f32,
    pub arc_apex: f32,
    pub arc_apex_curve: f32,
    pub arc_curve: f32,
    pub spear_radius: f32,
    pub spear_stretch: f32,
    pub spear_align: f32,
    pub spear_spin: f32,
    pub spear_flash: f32,
    pub spear_sides: f32,
    pub spear_taper: f32,
    pub spear_rough: f32,
    pub spear_bend: f32,
    pub spear_core: f32,
    pub spear_falloff: f32,
    pub spear_head: f32,
    pub spear_head_gain: f32,
    pub spear_fresnel: f32,
    pub spear_fresnel_power: f32,
    pub spear_noise: f32,
    pub spear_noise_scale: f32,
    pub spear_noise_speed: f32,
    pub spear_glow: f32,
    pub spear_opacity: f32,
    pub spear_soft_fade: f32,
    pub color_spear_core: Vec3,
    pub color_spear_fire: Vec3,
    pub color_spear_edge: Vec3,
    pub wake_width: f32,
    pub wake_height: f32,
    pub wake_strength: f32,
    pub wake_opacity: f32,
    pub wake_frequency: f32,
    pub wake_speed: f32,
    pub wake_source_bias: f32,
    pub wake_spread: f32,
    pub wake_vertical: f32,
    pub wake_flicker: f32,
    pub wake_depth_reject: f32,
    pub wake_depth_fade: f32,
    pub wake_perspective: f32,
    pub wake_perspective_ref: f32,
    pub wake_fall: f32,
    pub disc_wake_width: f32,
    pub disc_wake_height: f32,
    pub disc_wake_strength: f32,
    pub disc_wake_settle: f32,
    pub wake_span: f32,
    pub wake_burn: f32,
    pub wake_trail_width: f32,
    pub wake_trail_taper: f32,
    pub wake_trail_lift: f32,
    pub wake_trail_opacity: f32,
    pub wake_trail_glow: f32,
    pub wake_trail_core: f32,
    pub wake_trail_head_bias: f32,
    pub wake_trail_noise: f32,
    pub wake_trail_noise_scale: f32,
    pub wake_trail_noise_speed: f32,
    pub wake_trail_soft_fade: f32,
    pub color_wake_a: Vec3,
    pub color_wake_b: Vec3,
    pub color_wake_c: Vec3,
    pub color_wake_d: Vec3,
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
    pub flare_count: f32,
    pub flare_radius: f32,
    pub flare_span: f32,
    pub flare_speed: f32,
    pub flare_lift: f32,
    pub flare_jitter: f32,
    pub flare_hug: f32,
    pub lick_count: f32,
    pub lick_radius: f32,
    pub lick_span: f32,
    pub lick_speed: f32,
    pub lick_lift: f32,
    pub lick_jitter: f32,
    pub lick_hug: f32,
    pub lick_phase: f32,
    pub flare_width: f32,
    pub flare_glow_width: f32,
    pub flare_glow_opacity: f32,
    pub flare_kink: f32,
    pub flare_kink_scale: f32,
    pub flare_octaves: f32,
    pub flare_kink_falloff: f32,
    pub flare_crawl: f32,
    pub flare_pinch: f32,
    pub flare_restrike: f32,
    pub flare_flicker: f32,
    pub flare_flicker_speed: f32,
    pub flare_strand_flash: f32,
    pub flare_core_sharp: f32,
    pub flare_falloff: f32,
    pub flare_soft_fade: f32,
    pub flare_opacity: f32,
    pub flare_glow: f32,
    pub color_flare_core: Vec3,
    pub color_flare_inner: Vec3,
    pub color_flare_outer: Vec3,
    pub color_flare_halo: Vec3,
    pub ember_rate: f32,
    pub ember_size: f32,
    pub ember_speed: f32,
    pub ember_lifetime: f32,
    pub ember_gravity: f32,
    pub ember_stretch: f32,
    pub ember_burst: f32,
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
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub impact_flash: f32,
    pub cast_flash: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
    pub color_cast_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Sunspear {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.disc_hold.read(t, "discHold");
        self.disc_fade.read(t, "discFade");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.hand_height.read(t, "handHeight");
        self.land_height.read(t, "landHeight");
        self.spear_flight.read(t, "spearFlight");
        self.arc_apex.read(t, "arcApex");
        self.arc_apex_curve.read(t, "arcApexCurve");
        self.arc_curve.read(t, "arcCurve");
        self.spear_radius.read(t, "spearRadius");
        self.spear_stretch.read(t, "spearStretch");
        self.spear_align.read(t, "spearAlign");
        self.spear_spin.read(t, "spearSpin");
        self.spear_flash.read(t, "spearFlash");
        self.spear_sides.read(t, "spearSides");
        self.spear_taper.read(t, "spearTaper");
        self.spear_rough.read(t, "spearRough");
        self.spear_bend.read(t, "spearBend");
        self.spear_core.read(t, "spearCore");
        self.spear_falloff.read(t, "spearFalloff");
        self.spear_head.read(t, "spearHead");
        self.spear_head_gain.read(t, "spearHeadGain");
        self.spear_fresnel.read(t, "spearFresnel");
        self.spear_fresnel_power.read(t, "spearFresnelPower");
        self.spear_noise.read(t, "spearNoise");
        self.spear_noise_scale.read(t, "spearNoiseScale");
        self.spear_noise_speed.read(t, "spearNoiseSpeed");
        self.spear_glow.read(t, "spearGlow");
        self.spear_opacity.read(t, "spearOpacity");
        self.spear_soft_fade.read(t, "spearSoftFade");
        self.color_spear_core.read(t, "colorSpearCore");
        self.color_spear_fire.read(t, "colorSpearFire");
        self.color_spear_edge.read(t, "colorSpearEdge");
        self.wake_width.read(t, "wakeWidth");
        self.wake_height.read(t, "wakeHeight");
        self.wake_strength.read(t, "wakeStrength");
        self.wake_opacity.read(t, "wakeOpacity");
        self.wake_frequency.read(t, "wakeFrequency");
        self.wake_speed.read(t, "wakeSpeed");
        self.wake_source_bias.read(t, "wakeSourceBias");
        self.wake_spread.read(t, "wakeSpread");
        self.wake_vertical.read(t, "wakeVertical");
        self.wake_flicker.read(t, "wakeFlicker");
        self.wake_depth_reject.read(t, "wakeDepthReject");
        self.wake_depth_fade.read(t, "wakeDepthFade");
        self.wake_perspective.read(t, "wakePerspective");
        self.wake_perspective_ref.read(t, "wakePerspectiveRef");
        self.wake_fall.read(t, "wakeFall");
        self.disc_wake_width.read(t, "discWakeWidth");
        self.disc_wake_height.read(t, "discWakeHeight");
        self.disc_wake_strength.read(t, "discWakeStrength");
        self.disc_wake_settle.read(t, "discWakeSettle");
        self.wake_span.read(t, "wakeSpan");
        self.wake_burn.read(t, "wakeBurn");
        self.wake_trail_width.read(t, "wakeTrailWidth");
        self.wake_trail_taper.read(t, "wakeTrailTaper");
        self.wake_trail_lift.read(t, "wakeTrailLift");
        self.wake_trail_opacity.read(t, "wakeTrailOpacity");
        self.wake_trail_glow.read(t, "wakeTrailGlow");
        self.wake_trail_core.read(t, "wakeTrailCore");
        self.wake_trail_head_bias.read(t, "wakeTrailHeadBias");
        self.wake_trail_noise.read(t, "wakeTrailNoise");
        self.wake_trail_noise_scale.read(t, "wakeTrailNoiseScale");
        self.wake_trail_noise_speed.read(t, "wakeTrailNoiseSpeed");
        self.wake_trail_soft_fade.read(t, "wakeTrailSoftFade");
        self.color_wake_a.read(t, "colorWakeA");
        self.color_wake_b.read(t, "colorWakeB");
        self.color_wake_c.read(t, "colorWakeC");
        self.color_wake_d.read(t, "colorWakeD");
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
        self.flare_count.read(t, "flareCount");
        self.flare_radius.read(t, "flareRadius");
        self.flare_span.read(t, "flareSpan");
        self.flare_speed.read(t, "flareSpeed");
        self.flare_lift.read(t, "flareLift");
        self.flare_jitter.read(t, "flareJitter");
        self.flare_hug.read(t, "flareHug");
        self.lick_count.read(t, "lickCount");
        self.lick_radius.read(t, "lickRadius");
        self.lick_span.read(t, "lickSpan");
        self.lick_speed.read(t, "lickSpeed");
        self.lick_lift.read(t, "lickLift");
        self.lick_jitter.read(t, "lickJitter");
        self.lick_hug.read(t, "lickHug");
        self.lick_phase.read(t, "lickPhase");
        self.flare_width.read(t, "flareWidth");
        self.flare_glow_width.read(t, "flareGlowWidth");
        self.flare_glow_opacity.read(t, "flareGlowOpacity");
        self.flare_kink.read(t, "flareKink");
        self.flare_kink_scale.read(t, "flareKinkScale");
        self.flare_octaves.read(t, "flareOctaves");
        self.flare_kink_falloff.read(t, "flareKinkFalloff");
        self.flare_crawl.read(t, "flareCrawl");
        self.flare_pinch.read(t, "flarePinch");
        self.flare_restrike.read(t, "flareRestrike");
        self.flare_flicker.read(t, "flareFlicker");
        self.flare_flicker_speed.read(t, "flareFlickerSpeed");
        self.flare_strand_flash.read(t, "flareStrandFlash");
        self.flare_core_sharp.read(t, "flareCoreSharp");
        self.flare_falloff.read(t, "flareFalloff");
        self.flare_soft_fade.read(t, "flareSoftFade");
        self.flare_opacity.read(t, "flareOpacity");
        self.flare_glow.read(t, "flareGlow");
        self.color_flare_core.read(t, "colorFlareCore");
        self.color_flare_inner.read(t, "colorFlareInner");
        self.color_flare_outer.read(t, "colorFlareOuter");
        self.color_flare_halo.read(t, "colorFlareHalo");
        self.ember_rate.read(t, "emberRate");
        self.ember_size.read(t, "emberSize");
        self.ember_speed.read(t, "emberSpeed");
        self.ember_lifetime.read(t, "emberLifetime");
        self.ember_gravity.read(t, "emberGravity");
        self.ember_stretch.read(t, "emberStretch");
        self.ember_burst.read(t, "emberBurst");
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
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.impact_flash.read(t, "impactFlash");
        self.cast_flash.read(t, "castFlash");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_flash.read(t, "colorFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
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
