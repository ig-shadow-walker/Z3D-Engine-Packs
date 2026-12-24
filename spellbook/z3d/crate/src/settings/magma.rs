//! Magma Fount's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `magma.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Magma {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub pre_fill: f32,
    pub swell_time: f32,
    pub cool_time: f32,
    pub fount_ramp: f32,
    pub round: f32,
    pub edge_soft: f32,
    pub edge_noise: f32,
    pub edge_scale: f32,
    pub pool_opacity: f32,
    pub contact_fade: f32,
    pub pool_height: f32,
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
    pub ripple_strength: f32,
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
    pub pool_glow: f32,
    pub normal_eps: f32,
    pub color_deep: Vec3,
    pub color_shallow: Vec3,
    pub color_crust: Vec3,
    pub color_seam: Vec3,
    pub color_hot: Vec3,
    pub color_spec: Vec3,
    pub color_sky: Vec3,
    pub blobs: f32,
    pub blob_radius: f32,
    pub blob_size_jitter: f32,
    pub blob_stretch: f32,
    pub blob_align: f32,
    pub blob_spin: f32,
    pub blob_flash: f32,
    pub fount_forward: f32,
    pub fount_side: f32,
    pub fount_height: f32,
    pub blob_reach: f32,
    pub blob_bias: f32,
    pub blob_apex: f32,
    pub blob_apex_curve: f32,
    pub blob_path_curve: f32,
    pub blob_weave_side: f32,
    pub blob_weave_up: f32,
    pub blob_weave_turns: f32,
    pub blob_weave_decay: f32,
    pub blob_flight: f32,
    pub blob_speed_jitter: f32,
    pub blob_lead: f32,
    pub blob_window: f32,
    pub blob_fill_bias: f32,
    pub blob_fill_scatter: f32,
    pub blob_hash_cell: f32,
    pub blob_linger: f32,
    pub blob_sink: f32,
    pub blob_detail: f32,
    pub blob_lumpiness: f32,
    pub blob_noise_scale: f32,
    pub blob_roughness: f32,
    pub blob_crust: f32,
    pub blob_crust_grow: f32,
    pub blob_crack_scale: f32,
    pub blob_crack_width: f32,
    pub blob_seam_glow: f32,
    pub blob_rim: f32,
    pub blob_rim_power: f32,
    pub blob_shade: f32,
    pub blob_ambient: f32,
    pub blob_flash_gain: f32,
    pub blob_glow: f32,
    pub blob_opacity: f32,
    pub blob_soft_fade: f32,
    pub color_blob_hot: Vec3,
    pub color_blob_melt: Vec3,
    pub color_blob_crust: Vec3,
    pub color_blob_seam: Vec3,
    pub blob_trail_span: f32,
    pub blob_trail_burn: f32,
    pub blob_trail_width: f32,
    pub blob_trail_taper: f32,
    pub blob_trail_lift: f32,
    pub blob_trail_opacity: f32,
    pub blob_trail_glow: f32,
    pub blob_trail_core: f32,
    pub blob_trail_head_bias: f32,
    pub blob_trail_noise: f32,
    pub blob_trail_noise_scale: f32,
    pub blob_trail_noise_speed: f32,
    pub blob_trail_soft_fade: f32,
    pub color_blob_trail_a: Vec3,
    pub color_blob_trail_b: Vec3,
    pub color_blob_trail_c: Vec3,
    pub color_blob_trail_d: Vec3,
    pub haze_width: f32,
    pub haze_height: f32,
    pub haze_strength: f32,
    pub haze_opacity: f32,
    pub haze_frequency: f32,
    pub haze_speed: f32,
    pub haze_source_bias: f32,
    pub haze_spread: f32,
    pub haze_vertical: f32,
    pub haze_flicker: f32,
    pub haze_depth_reject: f32,
    pub haze_depth_fade: f32,
    pub haze_perspective: f32,
    pub haze_perspective_ref: f32,
    pub haze_hold: f32,
    pub haze_fade: f32,
    pub spatter_rate: f32,
    pub spatter_size: f32,
    pub spatter_speed: f32,
    pub spatter_lifetime: f32,
    pub spatter_gravity: f32,
    pub spatter_turbulence: f32,
    pub spatter_on_landing: f32,
    pub color_spatter_a: Vec3,
    pub color_spatter_b: Vec3,
    pub color_spatter_c: Vec3,
    pub color_spatter_d: Vec3,
    pub cinder_rate: f32,
    pub cinder_size: f32,
    pub cinder_speed: f32,
    pub cinder_lifetime: f32,
    pub cinder_gravity: f32,
    pub color_cinder_a: Vec3,
    pub color_cinder_b: Vec3,
    pub color_cinder_c: Vec3,
    pub color_cinder_d: Vec3,
    pub smoke_rate: f32,
    pub smoke_size: f32,
    pub smoke_speed: f32,
    pub smoke_lifetime: f32,
    pub smoke_rise: f32,
    pub smoke_opacity: f32,
    pub color_smoke_a: Vec3,
    pub color_smoke_b: Vec3,
    pub color_smoke_c: Vec3,
    pub color_smoke_d: Vec3,
    pub scorch_radius: f32,
    pub scorch_life: f32,
    pub scorch_intensity: f32,
    pub scorch_marks: f32,
    pub color_scorch: Vec3,
    pub color_scorch_ember: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_spatter: f32,
    pub burst_cinders: f32,
    pub shock_radius: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
    pub impact_flash: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_color: Vec3,
    pub light_flicker: f32,
    pub light_flicker_speed: f32,
}

impl SpellSettings for Magma {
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
        self.swell_time.read(t, "swellTime");
        self.cool_time.read(t, "coolTime");
        self.fount_ramp.read(t, "fountRamp");
        self.round.read(t, "round");
        self.edge_soft.read(t, "edgeSoft");
        self.edge_noise.read(t, "edgeNoise");
        self.edge_scale.read(t, "edgeScale");
        self.pool_opacity.read(t, "poolOpacity");
        self.contact_fade.read(t, "contactFade");
        self.pool_height.read(t, "poolHeight");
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
        self.ripple_strength.read(t, "rippleStrength");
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
        self.pool_glow.read(t, "poolGlow");
        self.normal_eps.read(t, "normalEps");
        self.color_deep.read(t, "colorDeep");
        self.color_shallow.read(t, "colorShallow");
        self.color_crust.read(t, "colorCrust");
        self.color_seam.read(t, "colorSeam");
        self.color_hot.read(t, "colorHot");
        self.color_spec.read(t, "colorSpec");
        self.color_sky.read(t, "colorSky");
        self.blobs.read(t, "blobs");
        self.blob_radius.read(t, "blobRadius");
        self.blob_size_jitter.read(t, "blobSizeJitter");
        self.blob_stretch.read(t, "blobStretch");
        self.blob_align.read(t, "blobAlign");
        self.blob_spin.read(t, "blobSpin");
        self.blob_flash.read(t, "blobFlash");
        self.fount_forward.read(t, "fountForward");
        self.fount_side.read(t, "fountSide");
        self.fount_height.read(t, "fountHeight");
        self.blob_reach.read(t, "blobReach");
        self.blob_bias.read(t, "blobBias");
        self.blob_apex.read(t, "blobApex");
        self.blob_apex_curve.read(t, "blobApexCurve");
        self.blob_path_curve.read(t, "blobPathCurve");
        self.blob_weave_side.read(t, "blobWeaveSide");
        self.blob_weave_up.read(t, "blobWeaveUp");
        self.blob_weave_turns.read(t, "blobWeaveTurns");
        self.blob_weave_decay.read(t, "blobWeaveDecay");
        self.blob_flight.read(t, "blobFlight");
        self.blob_speed_jitter.read(t, "blobSpeedJitter");
        self.blob_lead.read(t, "blobLead");
        self.blob_window.read(t, "blobWindow");
        self.blob_fill_bias.read(t, "blobFillBias");
        self.blob_fill_scatter.read(t, "blobFillScatter");
        self.blob_hash_cell.read(t, "blobHashCell");
        self.blob_linger.read(t, "blobLinger");
        self.blob_sink.read(t, "blobSink");
        self.blob_detail.read(t, "blobDetail");
        self.blob_lumpiness.read(t, "blobLumpiness");
        self.blob_noise_scale.read(t, "blobNoiseScale");
        self.blob_roughness.read(t, "blobRoughness");
        self.blob_crust.read(t, "blobCrust");
        self.blob_crust_grow.read(t, "blobCrustGrow");
        self.blob_crack_scale.read(t, "blobCrackScale");
        self.blob_crack_width.read(t, "blobCrackWidth");
        self.blob_seam_glow.read(t, "blobSeamGlow");
        self.blob_rim.read(t, "blobRim");
        self.blob_rim_power.read(t, "blobRimPower");
        self.blob_shade.read(t, "blobShade");
        self.blob_ambient.read(t, "blobAmbient");
        self.blob_flash_gain.read(t, "blobFlashGain");
        self.blob_glow.read(t, "blobGlow");
        self.blob_opacity.read(t, "blobOpacity");
        self.blob_soft_fade.read(t, "blobSoftFade");
        self.color_blob_hot.read(t, "colorBlobHot");
        self.color_blob_melt.read(t, "colorBlobMelt");
        self.color_blob_crust.read(t, "colorBlobCrust");
        self.color_blob_seam.read(t, "colorBlobSeam");
        self.blob_trail_span.read(t, "blobTrailSpan");
        self.blob_trail_burn.read(t, "blobTrailBurn");
        self.blob_trail_width.read(t, "blobTrailWidth");
        self.blob_trail_taper.read(t, "blobTrailTaper");
        self.blob_trail_lift.read(t, "blobTrailLift");
        self.blob_trail_opacity.read(t, "blobTrailOpacity");
        self.blob_trail_glow.read(t, "blobTrailGlow");
        self.blob_trail_core.read(t, "blobTrailCore");
        self.blob_trail_head_bias.read(t, "blobTrailHeadBias");
        self.blob_trail_noise.read(t, "blobTrailNoise");
        self.blob_trail_noise_scale.read(t, "blobTrailNoiseScale");
        self.blob_trail_noise_speed.read(t, "blobTrailNoiseSpeed");
        self.blob_trail_soft_fade.read(t, "blobTrailSoftFade");
        self.color_blob_trail_a.read(t, "colorBlobTrailA");
        self.color_blob_trail_b.read(t, "colorBlobTrailB");
        self.color_blob_trail_c.read(t, "colorBlobTrailC");
        self.color_blob_trail_d.read(t, "colorBlobTrailD");
        self.haze_width.read(t, "hazeWidth");
        self.haze_height.read(t, "hazeHeight");
        self.haze_strength.read(t, "hazeStrength");
        self.haze_opacity.read(t, "hazeOpacity");
        self.haze_frequency.read(t, "hazeFrequency");
        self.haze_speed.read(t, "hazeSpeed");
        self.haze_source_bias.read(t, "hazeSourceBias");
        self.haze_spread.read(t, "hazeSpread");
        self.haze_vertical.read(t, "hazeVertical");
        self.haze_flicker.read(t, "hazeFlicker");
        self.haze_depth_reject.read(t, "hazeDepthReject");
        self.haze_depth_fade.read(t, "hazeDepthFade");
        self.haze_perspective.read(t, "hazePerspective");
        self.haze_perspective_ref.read(t, "hazePerspectiveRef");
        self.haze_hold.read(t, "hazeHold");
        self.haze_fade.read(t, "hazeFade");
        self.spatter_rate.read(t, "spatterRate");
        self.spatter_size.read(t, "spatterSize");
        self.spatter_speed.read(t, "spatterSpeed");
        self.spatter_lifetime.read(t, "spatterLifetime");
        self.spatter_gravity.read(t, "spatterGravity");
        self.spatter_turbulence.read(t, "spatterTurbulence");
        self.spatter_on_landing.read(t, "spatterOnLanding");
        self.color_spatter_a.read(t, "colorSpatterA");
        self.color_spatter_b.read(t, "colorSpatterB");
        self.color_spatter_c.read(t, "colorSpatterC");
        self.color_spatter_d.read(t, "colorSpatterD");
        self.cinder_rate.read(t, "cinderRate");
        self.cinder_size.read(t, "cinderSize");
        self.cinder_speed.read(t, "cinderSpeed");
        self.cinder_lifetime.read(t, "cinderLifetime");
        self.cinder_gravity.read(t, "cinderGravity");
        self.color_cinder_a.read(t, "colorCinderA");
        self.color_cinder_b.read(t, "colorCinderB");
        self.color_cinder_c.read(t, "colorCinderC");
        self.color_cinder_d.read(t, "colorCinderD");
        self.smoke_rate.read(t, "smokeRate");
        self.smoke_size.read(t, "smokeSize");
        self.smoke_speed.read(t, "smokeSpeed");
        self.smoke_lifetime.read(t, "smokeLifetime");
        self.smoke_rise.read(t, "smokeRise");
        self.smoke_opacity.read(t, "smokeOpacity");
        self.color_smoke_a.read(t, "colorSmokeA");
        self.color_smoke_b.read(t, "colorSmokeB");
        self.color_smoke_c.read(t, "colorSmokeC");
        self.color_smoke_d.read(t, "colorSmokeD");
        self.scorch_radius.read(t, "scorchRadius");
        self.scorch_life.read(t, "scorchLife");
        self.scorch_intensity.read(t, "scorchIntensity");
        self.scorch_marks.read(t, "scorchMarks");
        self.color_scorch.read(t, "colorScorch");
        self.color_scorch_ember.read(t, "colorScorchEmber");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_spatter.read(t, "burstSpatter");
        self.burst_cinders.read(t, "burstCinders");
        self.shock_radius.read(t, "shockRadius");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_flash.read(t, "colorFlash");
        self.impact_flash.read(t, "impactFlash");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
        self.light_color.read(t, "lightColor");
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
