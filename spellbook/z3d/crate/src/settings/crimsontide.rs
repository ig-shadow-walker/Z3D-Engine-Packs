//! Crimson Tide's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `crimsontide.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Crimsontide {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub break_time: f32,
    pub drain_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub sheet_width: f32,
    pub sheet_lead: f32,
    pub sheet_tail: f32,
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
    pub crust: f32,
    pub crust_form: f32,
    pub crust_break: f32,
    pub crust_form_time: f32,
    pub crack_scale: f32,
    pub crack_stretch: f32,
    pub crack_width: f32,
    pub crust_advect: f32,
    pub crust_period: f32,
    pub crust_bump: f32,
    pub seam_glow: f32,
    pub melt_glow: f32,
    pub foam: f32,
    pub foam_scale: f32,
    pub foam_sharp: f32,
    pub foam_crest: f32,
    pub foam_speed: f32,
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
    pub pool_depth: f32,
    pub depth_tint: f32,
    pub translucency: f32,
    pub ambient: f32,
    pub specular: f32,
    pub shininess: f32,
    pub fresnel: f32,
    pub env_intensity: f32,
    pub sky_intensity: f32,
    pub emissive: f32,
    pub glow: f32,
    pub normal_eps: f32,
    pub color_deep: Vec3,
    pub color_shallow: Vec3,
    pub color_crust: Vec3,
    pub color_seam: Vec3,
    pub color_hot: Vec3,
    pub color_foam: Vec3,
    pub color_spec: Vec3,
    pub color_sky: Vec3,
    pub wet_along: f32,
    pub wet_radius: f32,
    pub wet_height: f32,
    pub wet_edge: f32,
    pub wet_ragged: f32,
    pub wet_ragged_scale: f32,
    pub wet_warp: f32,
    pub wet_relief: f32,
    pub wet_normal_step: f32,
    pub wet_ambient: f32,
    pub wet_wrap: f32,
    pub wet_specular: f32,
    pub wet_gloss: f32,
    pub wet_parallax: f32,
    pub wet_cell: f32,
    pub wet_lift: f32,
    pub wet_depth: f32,
    pub wet_detail: f32,
    pub wet_speed: f32,
    pub wet_flow: f32,
    pub wet_wind_angle: f32,
    pub wet_opacity: f32,
    pub wet_emissive: f32,
    pub wet_depth_fade: f32,
    pub wet_dry_delay: f32,
    pub wet_dry_time: f32,
    pub color_wet_base: Vec3,
    pub color_wet_edge: Vec3,
    pub color_wet_glow: Vec3,
    pub color_wet_deep: Vec3,
    pub drop_count: f32,
    pub drop_size: f32,
    pub drop_aspect: f32,
    pub drop_size_jitter: f32,
    pub drop_lift: f32,
    pub drop_rise: f32,
    pub drop_lattice_x: f32,
    pub drop_lattice_y: f32,
    pub drop_lattice_z: f32,
    pub drop_spacing_side: f32,
    pub drop_spacing_up: f32,
    pub drop_lag: f32,
    pub drop_jitter: f32,
    pub drop_churn: f32,
    pub drop_breathe: f32,
    pub drop_breathe_rate: f32,
    pub drop_wander: f32,
    pub drop_wander_scale: f32,
    pub drop_wander_speed: f32,
    pub drop_gather: f32,
    pub drop_bank: f32,
    pub drop_bank_max: f32,
    pub drop_curl: f32,
    pub drop_billboard: f32,
    pub drop_edge_stretch: f32,
    pub drop_edge_gain: f32,
    pub drop_reveal_spread: f32,
    pub drop_lit: f32,
    pub drop_tint: f32,
    pub drop_tint_jitter: f32,
    pub drop_tint_along: f32,
    pub drop_opacity: f32,
    pub drop_glow: f32,
    pub drop_soft_fade: f32,
    pub color_drop_a: Vec3,
    pub color_drop_b: Vec3,
    pub color_drop_c: Vec3,
    pub color_drop_d: Vec3,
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
    pub clot_rate: f32,
    pub clot_size: f32,
    pub clot_speed: f32,
    pub clot_lifetime: f32,
    pub clot_gravity: f32,
    pub color_clot_a: Vec3,
    pub color_clot_b: Vec3,
    pub color_clot_c: Vec3,
    pub color_clot_d: Vec3,
    pub slick_rate: f32,
    pub slick_radius: f32,
    pub slick_life: f32,
    pub slick_intensity: f32,
    pub color_slick_a: Vec3,
    pub color_slick_b: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_spray: f32,
    pub burst_clots: f32,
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

impl SpellSettings for Crimsontide {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.break_time.read(t, "breakTime");
        self.drain_time.read(t, "drainTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.sheet_width.read(t, "sheetWidth");
        self.sheet_lead.read(t, "sheetLead");
        self.sheet_tail.read(t, "sheetTail");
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
        self.crust.read(t, "crust");
        self.crust_form.read(t, "crustForm");
        self.crust_break.read(t, "crustBreak");
        self.crust_form_time.read(t, "crustFormTime");
        self.crack_scale.read(t, "crackScale");
        self.crack_stretch.read(t, "crackStretch");
        self.crack_width.read(t, "crackWidth");
        self.crust_advect.read(t, "crustAdvect");
        self.crust_period.read(t, "crustPeriod");
        self.crust_bump.read(t, "crustBump");
        self.seam_glow.read(t, "seamGlow");
        self.melt_glow.read(t, "meltGlow");
        self.foam.read(t, "foam");
        self.foam_scale.read(t, "foamScale");
        self.foam_sharp.read(t, "foamSharp");
        self.foam_crest.read(t, "foamCrest");
        self.foam_speed.read(t, "foamSpeed");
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
        self.pool_depth.read(t, "poolDepth");
        self.depth_tint.read(t, "depthTint");
        self.translucency.read(t, "translucency");
        self.ambient.read(t, "ambient");
        self.specular.read(t, "specular");
        self.shininess.read(t, "shininess");
        self.fresnel.read(t, "fresnel");
        self.env_intensity.read(t, "envIntensity");
        self.sky_intensity.read(t, "skyIntensity");
        self.emissive.read(t, "emissive");
        self.glow.read(t, "glow");
        self.normal_eps.read(t, "normalEps");
        self.color_deep.read(t, "colorDeep");
        self.color_shallow.read(t, "colorShallow");
        self.color_crust.read(t, "colorCrust");
        self.color_seam.read(t, "colorSeam");
        self.color_hot.read(t, "colorHot");
        self.color_foam.read(t, "colorFoam");
        self.color_spec.read(t, "colorSpec");
        self.color_sky.read(t, "colorSky");
        self.wet_along.read(t, "wetAlong");
        self.wet_radius.read(t, "wetRadius");
        self.wet_height.read(t, "wetHeight");
        self.wet_edge.read(t, "wetEdge");
        self.wet_ragged.read(t, "wetRagged");
        self.wet_ragged_scale.read(t, "wetRaggedScale");
        self.wet_warp.read(t, "wetWarp");
        self.wet_relief.read(t, "wetRelief");
        self.wet_normal_step.read(t, "wetNormalStep");
        self.wet_ambient.read(t, "wetAmbient");
        self.wet_wrap.read(t, "wetWrap");
        self.wet_specular.read(t, "wetSpecular");
        self.wet_gloss.read(t, "wetGloss");
        self.wet_parallax.read(t, "wetParallax");
        self.wet_cell.read(t, "wetCell");
        self.wet_lift.read(t, "wetLift");
        self.wet_depth.read(t, "wetDepth");
        self.wet_detail.read(t, "wetDetail");
        self.wet_speed.read(t, "wetSpeed");
        self.wet_flow.read(t, "wetFlow");
        self.wet_wind_angle.read(t, "wetWindAngle");
        self.wet_opacity.read(t, "wetOpacity");
        self.wet_emissive.read(t, "wetEmissive");
        self.wet_depth_fade.read(t, "wetDepthFade");
        self.wet_dry_delay.read(t, "wetDryDelay");
        self.wet_dry_time.read(t, "wetDryTime");
        self.color_wet_base.read(t, "colorWetBase");
        self.color_wet_edge.read(t, "colorWetEdge");
        self.color_wet_glow.read(t, "colorWetGlow");
        self.color_wet_deep.read(t, "colorWetDeep");
        self.drop_count.read(t, "dropCount");
        self.drop_size.read(t, "dropSize");
        self.drop_aspect.read(t, "dropAspect");
        self.drop_size_jitter.read(t, "dropSizeJitter");
        self.drop_lift.read(t, "dropLift");
        self.drop_rise.read(t, "dropRise");
        self.drop_lattice_x.read(t, "dropLatticeX");
        self.drop_lattice_y.read(t, "dropLatticeY");
        self.drop_lattice_z.read(t, "dropLatticeZ");
        self.drop_spacing_side.read(t, "dropSpacingSide");
        self.drop_spacing_up.read(t, "dropSpacingUp");
        self.drop_lag.read(t, "dropLag");
        self.drop_jitter.read(t, "dropJitter");
        self.drop_churn.read(t, "dropChurn");
        self.drop_breathe.read(t, "dropBreathe");
        self.drop_breathe_rate.read(t, "dropBreatheRate");
        self.drop_wander.read(t, "dropWander");
        self.drop_wander_scale.read(t, "dropWanderScale");
        self.drop_wander_speed.read(t, "dropWanderSpeed");
        self.drop_gather.read(t, "dropGather");
        self.drop_bank.read(t, "dropBank");
        self.drop_bank_max.read(t, "dropBankMax");
        self.drop_curl.read(t, "dropCurl");
        self.drop_billboard.read(t, "dropBillboard");
        self.drop_edge_stretch.read(t, "dropEdgeStretch");
        self.drop_edge_gain.read(t, "dropEdgeGain");
        self.drop_reveal_spread.read(t, "dropRevealSpread");
        self.drop_lit.read(t, "dropLit");
        self.drop_tint.read(t, "dropTint");
        self.drop_tint_jitter.read(t, "dropTintJitter");
        self.drop_tint_along.read(t, "dropTintAlong");
        self.drop_opacity.read(t, "dropOpacity");
        self.drop_glow.read(t, "dropGlow");
        self.drop_soft_fade.read(t, "dropSoftFade");
        self.color_drop_a.read(t, "colorDropA");
        self.color_drop_b.read(t, "colorDropB");
        self.color_drop_c.read(t, "colorDropC");
        self.color_drop_d.read(t, "colorDropD");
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
        self.clot_rate.read(t, "clotRate");
        self.clot_size.read(t, "clotSize");
        self.clot_speed.read(t, "clotSpeed");
        self.clot_lifetime.read(t, "clotLifetime");
        self.clot_gravity.read(t, "clotGravity");
        self.color_clot_a.read(t, "colorClotA");
        self.color_clot_b.read(t, "colorClotB");
        self.color_clot_c.read(t, "colorClotC");
        self.color_clot_d.read(t, "colorClotD");
        self.slick_rate.read(t, "slickRate");
        self.slick_radius.read(t, "slickRadius");
        self.slick_life.read(t, "slickLife");
        self.slick_intensity.read(t, "slickIntensity");
        self.color_slick_a.read(t, "colorSlickA");
        self.color_slick_b.read(t, "colorSlickB");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_spray.read(t, "burstSpray");
        self.burst_clots.read(t, "burstClots");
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
