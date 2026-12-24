//! Quench's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `quench.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Quench {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub plate_count: f32,
    pub bolt_count: f32,
    pub plate_size: f32,
    pub plate_size_jitter: f32,
    pub bolt_size: f32,
    pub bolt_size_jitter: f32,
    pub scatter: f32,
    pub entry_height: f32,
    pub entry_tilt: f32,
    pub rest_depth: f32,
    pub plate_lean: f32,
    pub plate_width: f32,
    pub plate_depth: f32,
    pub plate_thickness: f32,
    pub plate_corner: f32,
    pub plate_bevel: f32,
    pub plate_bolts: f32,
    pub plate_bolt_radius: f32,
    pub plate_bolt_inset: f32,
    pub plate_counter_sink: f32,
    pub plate_counter_depth: f32,
    pub plate_crease: f32,
    pub bolt_length: f32,
    pub bolt_head_height: f32,
    pub bolt_head_chamfer: f32,
    pub bolt_washer: f32,
    pub bolt_washer_radius: f32,
    pub bolt_shank_radius: f32,
    pub bolt_thread_turns: f32,
    pub bolt_thread_depth: f32,
    pub bolt_thread_from: f32,
    pub bolt_tip_taper: f32,
    pub bolt_crease: f32,
    pub temp_start: f32,
    pub temp_bath: f32,
    pub film_time: f32,
    pub film_tau: f32,
    pub boil_tau: f32,
    pub boil_end: f32,
    pub convect_tau: f32,
    pub mass_ref: f32,
    pub mass_exponent: f32,
    pub steam_ref: f32,
    pub color_metal: Vec3,
    pub color_deep: Vec3,
    pub color_scale: Vec3,
    pub color_polish: Vec3,
    pub color_spec: Vec3,
    pub roughness: f32,
    pub metalness: f32,
    pub env_intensity: f32,
    pub brush: f32,
    pub anisotropy: f32,
    pub specular: f32,
    pub grain: f32,
    pub grain_scale: f32,
    pub grain_stretch: f32,
    pub scale: f32,
    pub scale_scale: f32,
    pub scale_sharp: f32,
    pub pit: f32,
    pub pit_scale: f32,
    pub wear: f32,
    pub wear_grain: f32,
    pub heat_cold: f32,
    pub heat_hot: f32,
    pub heat_ref: f32,
    pub heat_exponent: f32,
    pub heat_glow: f32,
    pub heat_tint: f32,
    pub heat_edge: f32,
    pub steam_steps: f32,
    pub steam_jitter: f32,
    pub steam_contact: f32,
    pub steam_margin: f32,
    pub steam_round: f32,
    pub steam_height_bias: f32,
    pub steam_feather: f32,
    pub steam_hollow: f32,
    pub steam_throat: f32,
    pub steam_density: f32,
    pub steam_density_curve: f32,
    pub steam_softness: f32,
    pub steam_noise_frequency: f32,
    pub steam_noise_strength: f32,
    pub steam_noise_warp: f32,
    pub steam_octaves: f32,
    pub steam_detail: f32,
    pub steam_flow_x: f32,
    pub steam_flow_y: f32,
    pub steam_flow_z: f32,
    pub steam_jet: f32,
    pub steam_rise: f32,
    pub steam_swirl: f32,
    pub steam_flatten: f32,
    pub steam_absorption: f32,
    pub steam_scatter: f32,
    pub steam_ambient: f32,
    pub steam_anisotropy: f32,
    pub steam_emission: f32,
    pub steam_emission_curve: f32,
    pub steam_shadow_taps: f32,
    pub steam_shadow_strength: f32,
    pub steam_shadow_length: f32,
    pub steam_opacity: f32,
    pub steam_boil_rate: f32,
    pub steam_boil_scale: f32,
    pub steam_boil_size: f32,
    pub steam_boil_pop: f32,
    pub steam_boil_warp: f32,
    pub steam_boil_depth: f32,
    pub steam_boil_flash: f32,
    pub steam_speck_density: f32,
    pub steam_speck_scale: f32,
    pub steam_speck_size: f32,
    pub steam_speck_glow: f32,
    pub steam_void_bite: f32,
    pub steam_color_core: Vec3,
    pub steam_color_mid: Vec3,
    pub steam_color_edge: Vec3,
    pub steam_color_deep: Vec3,
    pub steam_color_light: Vec3,
    pub steam_color_event: Vec3,
    pub steam_color_speck: Vec3,
    pub steam_width: f32,
    pub steam_height: f32,
    pub steam_lift: f32,
    pub steam_fade: f32,
    pub steam_curve: f32,
    pub field_edge: f32,
    pub field_ragged: f32,
    pub field_ragged_scale: f32,
    pub field_warp: f32,
    pub field_relief: f32,
    pub field_cell: f32,
    pub field_thickness: f32,
    pub field_depth: f32,
    pub field_sharp: f32,
    pub field_detail: f32,
    pub field_flow: f32,
    pub field_speed: f32,
    pub field_wind_angle: f32,
    pub field_parallax: f32,
    pub field_specular: f32,
    pub field_gloss: f32,
    pub field_opacity: f32,
    pub field_emissive: f32,
    pub color_field_base: Vec3,
    pub color_field_edge: Vec3,
    pub color_field_glow: Vec3,
    pub color_field_deep: Vec3,
    pub steam_rate: f32,
    pub steam_size: f32,
    pub steam_speed: f32,
    pub steam_lifetime: f32,
    pub steam_turbulence: f32,
    pub color_steam_a: Vec3,
    pub color_steam_b: Vec3,
    pub color_steam_c: Vec3,
    pub color_steam_d: Vec3,
    pub spark_rate: f32,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub drop_rate: f32,
    pub drop_size: f32,
    pub drop_speed: f32,
    pub drop_lifetime: f32,
    pub drop_gravity: f32,
    pub color_drop_a: Vec3,
    pub color_drop_b: Vec3,
    pub color_drop_c: Vec3,
    pub color_drop_d: Vec3,
    pub splash_drops: f32,
    pub splash_steam: f32,
    pub plunge_shake: f32,
    pub shake_duration: f32,
    pub plunge_flash: f32,
    pub color_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_blackbody: f32,
    pub light_ceiling: f32,
}

impl SpellSettings for Quench {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.plate_count.read(t, "plateCount");
        self.bolt_count.read(t, "boltCount");
        self.plate_size.read(t, "plateSize");
        self.plate_size_jitter.read(t, "plateSizeJitter");
        self.bolt_size.read(t, "boltSize");
        self.bolt_size_jitter.read(t, "boltSizeJitter");
        self.scatter.read(t, "scatter");
        self.entry_height.read(t, "entryHeight");
        self.entry_tilt.read(t, "entryTilt");
        self.rest_depth.read(t, "restDepth");
        self.plate_lean.read(t, "plateLean");
        self.plate_width.read(t, "plateWidth");
        self.plate_depth.read(t, "plateDepth");
        self.plate_thickness.read(t, "plateThickness");
        self.plate_corner.read(t, "plateCorner");
        self.plate_bevel.read(t, "plateBevel");
        self.plate_bolts.read(t, "plateBolts");
        self.plate_bolt_radius.read(t, "plateBoltRadius");
        self.plate_bolt_inset.read(t, "plateBoltInset");
        self.plate_counter_sink.read(t, "plateCounterSink");
        self.plate_counter_depth.read(t, "plateCounterDepth");
        self.plate_crease.read(t, "plateCrease");
        self.bolt_length.read(t, "boltLength");
        self.bolt_head_height.read(t, "boltHeadHeight");
        self.bolt_head_chamfer.read(t, "boltHeadChamfer");
        self.bolt_washer.read(t, "boltWasher");
        self.bolt_washer_radius.read(t, "boltWasherRadius");
        self.bolt_shank_radius.read(t, "boltShankRadius");
        self.bolt_thread_turns.read(t, "boltThreadTurns");
        self.bolt_thread_depth.read(t, "boltThreadDepth");
        self.bolt_thread_from.read(t, "boltThreadFrom");
        self.bolt_tip_taper.read(t, "boltTipTaper");
        self.bolt_crease.read(t, "boltCrease");
        self.temp_start.read(t, "tempStart");
        self.temp_bath.read(t, "tempBath");
        self.film_time.read(t, "filmTime");
        self.film_tau.read(t, "filmTau");
        self.boil_tau.read(t, "boilTau");
        self.boil_end.read(t, "boilEnd");
        self.convect_tau.read(t, "convectTau");
        self.mass_ref.read(t, "massRef");
        self.mass_exponent.read(t, "massExponent");
        self.steam_ref.read(t, "steamRef");
        self.color_metal.read(t, "colorMetal");
        self.color_deep.read(t, "colorDeep");
        self.color_scale.read(t, "colorScale");
        self.color_polish.read(t, "colorPolish");
        self.color_spec.read(t, "colorSpec");
        self.roughness.read(t, "roughness");
        self.metalness.read(t, "metalness");
        self.env_intensity.read(t, "envIntensity");
        self.brush.read(t, "brush");
        self.anisotropy.read(t, "anisotropy");
        self.specular.read(t, "specular");
        self.grain.read(t, "grain");
        self.grain_scale.read(t, "grainScale");
        self.grain_stretch.read(t, "grainStretch");
        self.scale.read(t, "scale");
        self.scale_scale.read(t, "scaleScale");
        self.scale_sharp.read(t, "scaleSharp");
        self.pit.read(t, "pit");
        self.pit_scale.read(t, "pitScale");
        self.wear.read(t, "wear");
        self.wear_grain.read(t, "wearGrain");
        self.heat_cold.read(t, "heatCold");
        self.heat_hot.read(t, "heatHot");
        self.heat_ref.read(t, "heatRef");
        self.heat_exponent.read(t, "heatExponent");
        self.heat_glow.read(t, "heatGlow");
        self.heat_tint.read(t, "heatTint");
        self.heat_edge.read(t, "heatEdge");
        self.steam_steps.read(t, "steamSteps");
        self.steam_jitter.read(t, "steamJitter");
        self.steam_contact.read(t, "steamContact");
        self.steam_margin.read(t, "steamMargin");
        self.steam_round.read(t, "steamRound");
        self.steam_height_bias.read(t, "steamHeightBias");
        self.steam_feather.read(t, "steamFeather");
        self.steam_hollow.read(t, "steamHollow");
        self.steam_throat.read(t, "steamThroat");
        self.steam_density.read(t, "steamDensity");
        self.steam_density_curve.read(t, "steamDensityCurve");
        self.steam_softness.read(t, "steamSoftness");
        self.steam_noise_frequency.read(t, "steamNoiseFrequency");
        self.steam_noise_strength.read(t, "steamNoiseStrength");
        self.steam_noise_warp.read(t, "steamNoiseWarp");
        self.steam_octaves.read(t, "steamOctaves");
        self.steam_detail.read(t, "steamDetail");
        self.steam_flow_x.read(t, "steamFlowX");
        self.steam_flow_y.read(t, "steamFlowY");
        self.steam_flow_z.read(t, "steamFlowZ");
        self.steam_jet.read(t, "steamJet");
        self.steam_rise.read(t, "steamRise");
        self.steam_swirl.read(t, "steamSwirl");
        self.steam_flatten.read(t, "steamFlatten");
        self.steam_absorption.read(t, "steamAbsorption");
        self.steam_scatter.read(t, "steamScatter");
        self.steam_ambient.read(t, "steamAmbient");
        self.steam_anisotropy.read(t, "steamAnisotropy");
        self.steam_emission.read(t, "steamEmission");
        self.steam_emission_curve.read(t, "steamEmissionCurve");
        self.steam_shadow_taps.read(t, "steamShadowTaps");
        self.steam_shadow_strength.read(t, "steamShadowStrength");
        self.steam_shadow_length.read(t, "steamShadowLength");
        self.steam_opacity.read(t, "steamOpacity");
        self.steam_boil_rate.read(t, "steamBoilRate");
        self.steam_boil_scale.read(t, "steamBoilScale");
        self.steam_boil_size.read(t, "steamBoilSize");
        self.steam_boil_pop.read(t, "steamBoilPop");
        self.steam_boil_warp.read(t, "steamBoilWarp");
        self.steam_boil_depth.read(t, "steamBoilDepth");
        self.steam_boil_flash.read(t, "steamBoilFlash");
        self.steam_speck_density.read(t, "steamSpeckDensity");
        self.steam_speck_scale.read(t, "steamSpeckScale");
        self.steam_speck_size.read(t, "steamSpeckSize");
        self.steam_speck_glow.read(t, "steamSpeckGlow");
        self.steam_void_bite.read(t, "steamVoidBite");
        self.steam_color_core.read(t, "steamColorCore");
        self.steam_color_mid.read(t, "steamColorMid");
        self.steam_color_edge.read(t, "steamColorEdge");
        self.steam_color_deep.read(t, "steamColorDeep");
        self.steam_color_light.read(t, "steamColorLight");
        self.steam_color_event.read(t, "steamColorEvent");
        self.steam_color_speck.read(t, "steamColorSpeck");
        self.steam_width.read(t, "steamWidth");
        self.steam_height.read(t, "steamHeight");
        self.steam_lift.read(t, "steamLift");
        self.steam_fade.read(t, "steamFade");
        self.steam_curve.read(t, "steamCurve");
        self.field_edge.read(t, "fieldEdge");
        self.field_ragged.read(t, "fieldRagged");
        self.field_ragged_scale.read(t, "fieldRaggedScale");
        self.field_warp.read(t, "fieldWarp");
        self.field_relief.read(t, "fieldRelief");
        self.field_cell.read(t, "fieldCell");
        self.field_thickness.read(t, "fieldThickness");
        self.field_depth.read(t, "fieldDepth");
        self.field_sharp.read(t, "fieldSharp");
        self.field_detail.read(t, "fieldDetail");
        self.field_flow.read(t, "fieldFlow");
        self.field_speed.read(t, "fieldSpeed");
        self.field_wind_angle.read(t, "fieldWindAngle");
        self.field_parallax.read(t, "fieldParallax");
        self.field_specular.read(t, "fieldSpecular");
        self.field_gloss.read(t, "fieldGloss");
        self.field_opacity.read(t, "fieldOpacity");
        self.field_emissive.read(t, "fieldEmissive");
        self.color_field_base.read(t, "colorFieldBase");
        self.color_field_edge.read(t, "colorFieldEdge");
        self.color_field_glow.read(t, "colorFieldGlow");
        self.color_field_deep.read(t, "colorFieldDeep");
        self.steam_rate.read(t, "steamRate");
        self.steam_size.read(t, "steamSize");
        self.steam_speed.read(t, "steamSpeed");
        self.steam_lifetime.read(t, "steamLifetime");
        self.steam_turbulence.read(t, "steamTurbulence");
        self.color_steam_a.read(t, "colorSteamA");
        self.color_steam_b.read(t, "colorSteamB");
        self.color_steam_c.read(t, "colorSteamC");
        self.color_steam_d.read(t, "colorSteamD");
        self.spark_rate.read(t, "sparkRate");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.drop_rate.read(t, "dropRate");
        self.drop_size.read(t, "dropSize");
        self.drop_speed.read(t, "dropSpeed");
        self.drop_lifetime.read(t, "dropLifetime");
        self.drop_gravity.read(t, "dropGravity");
        self.color_drop_a.read(t, "colorDropA");
        self.color_drop_b.read(t, "colorDropB");
        self.color_drop_c.read(t, "colorDropC");
        self.color_drop_d.read(t, "colorDropD");
        self.splash_drops.read(t, "splashDrops");
        self.splash_steam.read(t, "splashSteam");
        self.plunge_shake.read(t, "plungeShake");
        self.shake_duration.read(t, "shakeDuration");
        self.plunge_flash.read(t, "plungeFlash");
        self.color_flash.read(t, "colorFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_blackbody.read(t, "lightBlackbody");
        self.light_ceiling.read(t, "lightCeiling");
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
