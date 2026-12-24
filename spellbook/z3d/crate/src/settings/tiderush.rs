//! Tiderush's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `tiderush.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Tiderush {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub break_time: f32,
    pub drain_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub sheet_span: f32,
    pub crest_seat: f32,
    pub sheet_tail: f32,
    pub sheet_width: f32,
    pub sheet_height: f32,
    pub sheet_fill: f32,
    pub sheet_round: f32,
    pub sheet_edge: f32,
    pub sheet_ragged: f32,
    pub sheet_ragged_scale: f32,
    pub sheet_opacity: f32,
    pub contact_fade: f32,
    pub swell_amp_a: f32,
    pub swell_amp_b: f32,
    pub swell_amp_c: f32,
    pub swell_amp_d: f32,
    pub swell_length_a: f32,
    pub swell_length_b: f32,
    pub swell_length_c: f32,
    pub swell_length_d: f32,
    pub swell_speed_a: f32,
    pub swell_speed_b: f32,
    pub swell_speed_c: f32,
    pub swell_speed_d: f32,
    pub swell_angle_a: f32,
    pub swell_angle_b: f32,
    pub swell_angle_c: f32,
    pub swell_angle_d: f32,
    pub steepness: f32,
    pub chop: f32,
    pub chop_scale: f32,
    pub chop_speed: f32,
    pub detail: f32,
    pub detail_scale: f32,
    pub detail_speed: f32,
    pub crest_height: f32,
    pub crest_back: f32,
    pub crest_face: f32,
    pub crest_curl: f32,
    pub crest_width: f32,
    pub crest_feather: f32,
    pub crest_break: f32,
    pub crest_break_scale: f32,
    pub crest_rise: f32,
    pub crest_peak: f32,
    pub crest_curl_peak: f32,
    pub crest_break_peak: f32,
    pub crest_overshoot: f32,
    pub ripple_amp: f32,
    pub ripple_speed: f32,
    pub ripple_length: f32,
    pub ripple_width: f32,
    pub ripple_decay: f32,
    pub ripple_spread: f32,
    pub ripple_rate: f32,
    pub ripple_span: f32,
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
    pub foam_gate_low: f32,
    pub foam_gate_high: f32,
    pub pool_depth: f32,
    pub depth_tint: f32,
    pub translucency: f32,
    pub ambient: f32,
    pub specular: f32,
    pub shininess: f32,
    pub fresnel: f32,
    pub env_intensity: f32,
    pub sky_intensity: f32,
    pub glow: f32,
    pub normal_eps: f32,
    pub color_deep: Vec3,
    pub color_shallow: Vec3,
    pub color_foam: Vec3,
    pub color_spec: Vec3,
    pub color_sky: Vec3,
    pub net_reach: f32,
    pub net_height: f32,
    pub net_depth: f32,
    pub net_depth_crest: f32,
    pub net_ior: f32,
    pub net_dispersion: f32,
    pub net_step: f32,
    pub net_absorb: f32,
    pub net_fold_floor: f32,
    pub net_threshold: f32,
    pub net_gain: f32,
    pub net_sharp: f32,
    pub net_rolloff: f32,
    pub net_penumbra: f32,
    pub net_wash: f32,
    pub net_fringe_at: f32,
    pub net_emissive: f32,
    pub net_opacity: f32,
    pub net_depth_fade: f32,
    pub net_break_gain: f32,
    pub color_net: Vec3,
    pub color_fringe: Vec3,
    pub color_wash: Vec3,
    pub spray_rate: f32,
    pub spray_size: f32,
    pub spray_speed: f32,
    pub spray_lifetime: f32,
    pub spray_gravity: f32,
    pub color_spray_a: Vec3,
    pub color_spray_b: Vec3,
    pub color_spray_c: Vec3,
    pub color_spray_d: Vec3,
    pub mist_rate: f32,
    pub mist_size: f32,
    pub mist_speed: f32,
    pub mist_lifetime: f32,
    pub mist_rise: f32,
    pub mist_opacity: f32,
    pub mist_turbulence: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub glint_rate: f32,
    pub glint_size: f32,
    pub glint_speed: f32,
    pub glint_lifetime: f32,
    pub glint_gravity: f32,
    pub glint_glow: f32,
    pub color_glint_a: Vec3,
    pub color_glint_b: Vec3,
    pub color_glint_c: Vec3,
    pub color_glint_d: Vec3,
    pub wet_rate: f32,
    pub wet_radius: f32,
    pub wet_life: f32,
    pub wet_intensity: f32,
    pub color_wet_a: Vec3,
    pub color_wet_b: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_spray: f32,
    pub burst_glints: f32,
    pub burst_ripples: f32,
    pub shock_radius: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Tiderush {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.break_time.read(t, "breakTime");
        self.drain_time.read(t, "drainTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.sheet_span.read(t, "sheetSpan");
        self.crest_seat.read(t, "crestSeat");
        self.sheet_tail.read(t, "sheetTail");
        self.sheet_width.read(t, "sheetWidth");
        self.sheet_height.read(t, "sheetHeight");
        self.sheet_fill.read(t, "sheetFill");
        self.sheet_round.read(t, "sheetRound");
        self.sheet_edge.read(t, "sheetEdge");
        self.sheet_ragged.read(t, "sheetRagged");
        self.sheet_ragged_scale.read(t, "sheetRaggedScale");
        self.sheet_opacity.read(t, "sheetOpacity");
        self.contact_fade.read(t, "contactFade");
        self.swell_amp_a.read(t, "swellAmpA");
        self.swell_amp_b.read(t, "swellAmpB");
        self.swell_amp_c.read(t, "swellAmpC");
        self.swell_amp_d.read(t, "swellAmpD");
        self.swell_length_a.read(t, "swellLengthA");
        self.swell_length_b.read(t, "swellLengthB");
        self.swell_length_c.read(t, "swellLengthC");
        self.swell_length_d.read(t, "swellLengthD");
        self.swell_speed_a.read(t, "swellSpeedA");
        self.swell_speed_b.read(t, "swellSpeedB");
        self.swell_speed_c.read(t, "swellSpeedC");
        self.swell_speed_d.read(t, "swellSpeedD");
        self.swell_angle_a.read(t, "swellAngleA");
        self.swell_angle_b.read(t, "swellAngleB");
        self.swell_angle_c.read(t, "swellAngleC");
        self.swell_angle_d.read(t, "swellAngleD");
        self.steepness.read(t, "steepness");
        self.chop.read(t, "chop");
        self.chop_scale.read(t, "chopScale");
        self.chop_speed.read(t, "chopSpeed");
        self.detail.read(t, "detail");
        self.detail_scale.read(t, "detailScale");
        self.detail_speed.read(t, "detailSpeed");
        self.crest_height.read(t, "crestHeight");
        self.crest_back.read(t, "crestBack");
        self.crest_face.read(t, "crestFace");
        self.crest_curl.read(t, "crestCurl");
        self.crest_width.read(t, "crestWidth");
        self.crest_feather.read(t, "crestFeather");
        self.crest_break.read(t, "crestBreak");
        self.crest_break_scale.read(t, "crestBreakScale");
        self.crest_rise.read(t, "crestRise");
        self.crest_peak.read(t, "crestPeak");
        self.crest_curl_peak.read(t, "crestCurlPeak");
        self.crest_break_peak.read(t, "crestBreakPeak");
        self.crest_overshoot.read(t, "crestOvershoot");
        self.ripple_amp.read(t, "rippleAmp");
        self.ripple_speed.read(t, "rippleSpeed");
        self.ripple_length.read(t, "rippleLength");
        self.ripple_width.read(t, "rippleWidth");
        self.ripple_decay.read(t, "rippleDecay");
        self.ripple_spread.read(t, "rippleSpread");
        self.ripple_rate.read(t, "rippleRate");
        self.ripple_span.read(t, "rippleSpan");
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
        self.foam_gate_low.read(t, "foamGateLow");
        self.foam_gate_high.read(t, "foamGateHigh");
        self.pool_depth.read(t, "poolDepth");
        self.depth_tint.read(t, "depthTint");
        self.translucency.read(t, "translucency");
        self.ambient.read(t, "ambient");
        self.specular.read(t, "specular");
        self.shininess.read(t, "shininess");
        self.fresnel.read(t, "fresnel");
        self.env_intensity.read(t, "envIntensity");
        self.sky_intensity.read(t, "skyIntensity");
        self.glow.read(t, "glow");
        self.normal_eps.read(t, "normalEps");
        self.color_deep.read(t, "colorDeep");
        self.color_shallow.read(t, "colorShallow");
        self.color_foam.read(t, "colorFoam");
        self.color_spec.read(t, "colorSpec");
        self.color_sky.read(t, "colorSky");
        self.net_reach.read(t, "netReach");
        self.net_height.read(t, "netHeight");
        self.net_depth.read(t, "netDepth");
        self.net_depth_crest.read(t, "netDepthCrest");
        self.net_ior.read(t, "netIor");
        self.net_dispersion.read(t, "netDispersion");
        self.net_step.read(t, "netStep");
        self.net_absorb.read(t, "netAbsorb");
        self.net_fold_floor.read(t, "netFoldFloor");
        self.net_threshold.read(t, "netThreshold");
        self.net_gain.read(t, "netGain");
        self.net_sharp.read(t, "netSharp");
        self.net_rolloff.read(t, "netRolloff");
        self.net_penumbra.read(t, "netPenumbra");
        self.net_wash.read(t, "netWash");
        self.net_fringe_at.read(t, "netFringeAt");
        self.net_emissive.read(t, "netEmissive");
        self.net_opacity.read(t, "netOpacity");
        self.net_depth_fade.read(t, "netDepthFade");
        self.net_break_gain.read(t, "netBreakGain");
        self.color_net.read(t, "colorNet");
        self.color_fringe.read(t, "colorFringe");
        self.color_wash.read(t, "colorWash");
        self.spray_rate.read(t, "sprayRate");
        self.spray_size.read(t, "spraySize");
        self.spray_speed.read(t, "spraySpeed");
        self.spray_lifetime.read(t, "sprayLifetime");
        self.spray_gravity.read(t, "sprayGravity");
        self.color_spray_a.read(t, "colorSprayA");
        self.color_spray_b.read(t, "colorSprayB");
        self.color_spray_c.read(t, "colorSprayC");
        self.color_spray_d.read(t, "colorSprayD");
        self.mist_rate.read(t, "mistRate");
        self.mist_size.read(t, "mistSize");
        self.mist_speed.read(t, "mistSpeed");
        self.mist_lifetime.read(t, "mistLifetime");
        self.mist_rise.read(t, "mistRise");
        self.mist_opacity.read(t, "mistOpacity");
        self.mist_turbulence.read(t, "mistTurbulence");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.glint_rate.read(t, "glintRate");
        self.glint_size.read(t, "glintSize");
        self.glint_speed.read(t, "glintSpeed");
        self.glint_lifetime.read(t, "glintLifetime");
        self.glint_gravity.read(t, "glintGravity");
        self.glint_glow.read(t, "glintGlow");
        self.color_glint_a.read(t, "colorGlintA");
        self.color_glint_b.read(t, "colorGlintB");
        self.color_glint_c.read(t, "colorGlintC");
        self.color_glint_d.read(t, "colorGlintD");
        self.wet_rate.read(t, "wetRate");
        self.wet_radius.read(t, "wetRadius");
        self.wet_life.read(t, "wetLife");
        self.wet_intensity.read(t, "wetIntensity");
        self.color_wet_a.read(t, "colorWetA");
        self.color_wet_b.read(t, "colorWetB");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_spray.read(t, "burstSpray");
        self.burst_glints.read(t, "burstGlints");
        self.burst_ripples.read(t, "burstRipples");
        self.shock_radius.read(t, "shockRadius");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.color_flash.read(t, "colorFlash");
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
