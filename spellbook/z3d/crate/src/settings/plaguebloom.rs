//! Plague Bloom's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `plaguebloom.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Plaguebloom {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub cloud_spread: f32,
    pub cloud_height: f32,
    pub cloud_lift: f32,
    pub seep_density: f32,
    pub rise_time: f32,
    pub disperse_spread: f32,
    pub disperse_lift: f32,
    pub disperse_curve: f32,
    pub gas_steps: f32,
    pub gas_jitter: f32,
    pub gas_contact: f32,
    pub gas_margin: f32,
    pub gas_round: f32,
    pub gas_height_bias: f32,
    pub gas_feather: f32,
    pub gas_hollow: f32,
    pub gas_throat: f32,
    pub gas_density: f32,
    pub gas_density_curve: f32,
    pub gas_softness: f32,
    pub gas_noise_frequency: f32,
    pub gas_noise_strength: f32,
    pub gas_noise_warp: f32,
    pub gas_octaves: f32,
    pub gas_detail: f32,
    pub gas_flow_x: f32,
    pub gas_flow_y: f32,
    pub gas_flow_z: f32,
    pub gas_jet: f32,
    pub gas_rise: f32,
    pub gas_swirl: f32,
    pub gas_flatten: f32,
    pub gas_absorption: f32,
    pub gas_scatter: f32,
    pub gas_ambient: f32,
    pub gas_anisotropy: f32,
    pub gas_emission: f32,
    pub gas_emission_curve: f32,
    pub gas_shadow_taps: f32,
    pub gas_shadow_strength: f32,
    pub gas_shadow_length: f32,
    pub gas_opacity: f32,
    pub gas_boil_rate: f32,
    pub gas_boil_scale: f32,
    pub gas_boil_size: f32,
    pub gas_boil_pop: f32,
    pub gas_boil_warp: f32,
    pub gas_boil_depth: f32,
    pub gas_boil_flash: f32,
    pub gas_speck_density: f32,
    pub gas_speck_scale: f32,
    pub gas_speck_size: f32,
    pub gas_speck_glow: f32,
    pub gas_void_bite: f32,
    pub gas_color_core: Vec3,
    pub gas_color_mid: Vec3,
    pub gas_color_edge: Vec3,
    pub gas_color_deep: Vec3,
    pub gas_color_light: Vec3,
    pub gas_color_event: Vec3,
    pub gas_color_speck: Vec3,
    pub pustule_height: f32,
    pub pustule_jitter: f32,
    pub pustule_seam: f32,
    pub pustule_lift: f32,
    pub pustule_depth: f32,
    pub pustule_sharp: f32,
    pub pustule_detail: f32,
    pub pustule_edge: f32,
    pub pustule_ragged: f32,
    pub pustule_ragged_scale: f32,
    pub pustule_warp: f32,
    pub pustule_relief: f32,
    pub pustule_normal_step: f32,
    pub pustule_ambient: f32,
    pub pustule_wrap: f32,
    pub pustule_specular: f32,
    pub pustule_gloss: f32,
    pub pustule_parallax: f32,
    pub pustule_emissive: f32,
    pub pustule_opacity: f32,
    pub pustule_depth_fade: f32,
    pub pustule_color_base: Vec3,
    pub pustule_color_edge: Vec3,
    pub pustule_color_glow: Vec3,
    pub pustule_color_deep: Vec3,
    pub stain_spread: f32,
    pub stain_height: f32,
    pub stain_cell: f32,
    pub stain_thickness: f32,
    pub stain_lift: f32,
    pub stain_depth: f32,
    pub stain_sharp: f32,
    pub stain_detail: f32,
    pub stain_speed: f32,
    pub stain_flow: f32,
    pub stain_wind_angle: f32,
    pub stain_edge: f32,
    pub stain_ragged: f32,
    pub stain_ragged_scale: f32,
    pub stain_warp: f32,
    pub stain_relief: f32,
    pub stain_normal_step: f32,
    pub stain_ambient: f32,
    pub stain_wrap: f32,
    pub stain_specular: f32,
    pub stain_gloss: f32,
    pub stain_parallax: f32,
    pub stain_depth_fade: f32,
    pub stain_opacity: f32,
    pub stain_emissive: f32,
    pub stain_recede: f32,
    pub stain_color_base: Vec3,
    pub stain_color_edge: Vec3,
    pub stain_color_glow: Vec3,
    pub stain_color_deep: Vec3,
    pub vent_share: f32,
    pub vent_puffs: f32,
    pub vent_spatter: f32,
    pub vent_light: f32,
    pub vent_radius: f32,
    pub puff_size: f32,
    pub puff_speed: f32,
    pub puff_lifetime: f32,
    pub puff_rise: f32,
    pub puff_opacity: f32,
    pub puff_turbulence: f32,
    pub color_puff_a: Vec3,
    pub color_puff_b: Vec3,
    pub color_puff_c: Vec3,
    pub color_puff_d: Vec3,
    pub spatter_size: f32,
    pub spatter_speed: f32,
    pub spatter_lifetime: f32,
    pub spatter_gravity: f32,
    pub color_spatter_a: Vec3,
    pub color_spatter_b: Vec3,
    pub color_spatter_c: Vec3,
    pub color_spatter_d: Vec3,
    pub spore_rate: f32,
    pub spore_size: f32,
    pub spore_speed: f32,
    pub spore_lifetime: f32,
    pub spore_rise: f32,
    pub spore_turbulence: f32,
    pub spore_spread: f32,
    pub spore_ceiling: f32,
    pub color_spore_a: Vec3,
    pub color_spore_b: Vec3,
    pub color_spore_c: Vec3,
    pub color_spore_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_height: f32,
    pub light_breath: f32,
    pub light_breath_speed: f32,
}

impl SpellSettings for Plaguebloom {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.cloud_spread.read(t, "cloudSpread");
        self.cloud_height.read(t, "cloudHeight");
        self.cloud_lift.read(t, "cloudLift");
        self.seep_density.read(t, "seepDensity");
        self.rise_time.read(t, "riseTime");
        self.disperse_spread.read(t, "disperseSpread");
        self.disperse_lift.read(t, "disperseLift");
        self.disperse_curve.read(t, "disperseCurve");
        self.gas_steps.read(t, "gasSteps");
        self.gas_jitter.read(t, "gasJitter");
        self.gas_contact.read(t, "gasContact");
        self.gas_margin.read(t, "gasMargin");
        self.gas_round.read(t, "gasRound");
        self.gas_height_bias.read(t, "gasHeightBias");
        self.gas_feather.read(t, "gasFeather");
        self.gas_hollow.read(t, "gasHollow");
        self.gas_throat.read(t, "gasThroat");
        self.gas_density.read(t, "gasDensity");
        self.gas_density_curve.read(t, "gasDensityCurve");
        self.gas_softness.read(t, "gasSoftness");
        self.gas_noise_frequency.read(t, "gasNoiseFrequency");
        self.gas_noise_strength.read(t, "gasNoiseStrength");
        self.gas_noise_warp.read(t, "gasNoiseWarp");
        self.gas_octaves.read(t, "gasOctaves");
        self.gas_detail.read(t, "gasDetail");
        self.gas_flow_x.read(t, "gasFlowX");
        self.gas_flow_y.read(t, "gasFlowY");
        self.gas_flow_z.read(t, "gasFlowZ");
        self.gas_jet.read(t, "gasJet");
        self.gas_rise.read(t, "gasRise");
        self.gas_swirl.read(t, "gasSwirl");
        self.gas_flatten.read(t, "gasFlatten");
        self.gas_absorption.read(t, "gasAbsorption");
        self.gas_scatter.read(t, "gasScatter");
        self.gas_ambient.read(t, "gasAmbient");
        self.gas_anisotropy.read(t, "gasAnisotropy");
        self.gas_emission.read(t, "gasEmission");
        self.gas_emission_curve.read(t, "gasEmissionCurve");
        self.gas_shadow_taps.read(t, "gasShadowTaps");
        self.gas_shadow_strength.read(t, "gasShadowStrength");
        self.gas_shadow_length.read(t, "gasShadowLength");
        self.gas_opacity.read(t, "gasOpacity");
        self.gas_boil_rate.read(t, "gasBoilRate");
        self.gas_boil_scale.read(t, "gasBoilScale");
        self.gas_boil_size.read(t, "gasBoilSize");
        self.gas_boil_pop.read(t, "gasBoilPop");
        self.gas_boil_warp.read(t, "gasBoilWarp");
        self.gas_boil_depth.read(t, "gasBoilDepth");
        self.gas_boil_flash.read(t, "gasBoilFlash");
        self.gas_speck_density.read(t, "gasSpeckDensity");
        self.gas_speck_scale.read(t, "gasSpeckScale");
        self.gas_speck_size.read(t, "gasSpeckSize");
        self.gas_speck_glow.read(t, "gasSpeckGlow");
        self.gas_void_bite.read(t, "gasVoidBite");
        self.gas_color_core.read(t, "gasColorCore");
        self.gas_color_mid.read(t, "gasColorMid");
        self.gas_color_edge.read(t, "gasColorEdge");
        self.gas_color_deep.read(t, "gasColorDeep");
        self.gas_color_light.read(t, "gasColorLight");
        self.gas_color_event.read(t, "gasColorEvent");
        self.gas_color_speck.read(t, "gasColorSpeck");
        self.pustule_height.read(t, "pustuleHeight");
        self.pustule_jitter.read(t, "pustuleJitter");
        self.pustule_seam.read(t, "pustuleSeam");
        self.pustule_lift.read(t, "pustuleLift");
        self.pustule_depth.read(t, "pustuleDepth");
        self.pustule_sharp.read(t, "pustuleSharp");
        self.pustule_detail.read(t, "pustuleDetail");
        self.pustule_edge.read(t, "pustuleEdge");
        self.pustule_ragged.read(t, "pustuleRagged");
        self.pustule_ragged_scale.read(t, "pustuleRaggedScale");
        self.pustule_warp.read(t, "pustuleWarp");
        self.pustule_relief.read(t, "pustuleRelief");
        self.pustule_normal_step.read(t, "pustuleNormalStep");
        self.pustule_ambient.read(t, "pustuleAmbient");
        self.pustule_wrap.read(t, "pustuleWrap");
        self.pustule_specular.read(t, "pustuleSpecular");
        self.pustule_gloss.read(t, "pustuleGloss");
        self.pustule_parallax.read(t, "pustuleParallax");
        self.pustule_emissive.read(t, "pustuleEmissive");
        self.pustule_opacity.read(t, "pustuleOpacity");
        self.pustule_depth_fade.read(t, "pustuleDepthFade");
        self.pustule_color_base.read(t, "pustuleColorBase");
        self.pustule_color_edge.read(t, "pustuleColorEdge");
        self.pustule_color_glow.read(t, "pustuleColorGlow");
        self.pustule_color_deep.read(t, "pustuleColorDeep");
        self.stain_spread.read(t, "stainSpread");
        self.stain_height.read(t, "stainHeight");
        self.stain_cell.read(t, "stainCell");
        self.stain_thickness.read(t, "stainThickness");
        self.stain_lift.read(t, "stainLift");
        self.stain_depth.read(t, "stainDepth");
        self.stain_sharp.read(t, "stainSharp");
        self.stain_detail.read(t, "stainDetail");
        self.stain_speed.read(t, "stainSpeed");
        self.stain_flow.read(t, "stainFlow");
        self.stain_wind_angle.read(t, "stainWindAngle");
        self.stain_edge.read(t, "stainEdge");
        self.stain_ragged.read(t, "stainRagged");
        self.stain_ragged_scale.read(t, "stainRaggedScale");
        self.stain_warp.read(t, "stainWarp");
        self.stain_relief.read(t, "stainRelief");
        self.stain_normal_step.read(t, "stainNormalStep");
        self.stain_ambient.read(t, "stainAmbient");
        self.stain_wrap.read(t, "stainWrap");
        self.stain_specular.read(t, "stainSpecular");
        self.stain_gloss.read(t, "stainGloss");
        self.stain_parallax.read(t, "stainParallax");
        self.stain_depth_fade.read(t, "stainDepthFade");
        self.stain_opacity.read(t, "stainOpacity");
        self.stain_emissive.read(t, "stainEmissive");
        self.stain_recede.read(t, "stainRecede");
        self.stain_color_base.read(t, "stainColorBase");
        self.stain_color_edge.read(t, "stainColorEdge");
        self.stain_color_glow.read(t, "stainColorGlow");
        self.stain_color_deep.read(t, "stainColorDeep");
        self.vent_share.read(t, "ventShare");
        self.vent_puffs.read(t, "ventPuffs");
        self.vent_spatter.read(t, "ventSpatter");
        self.vent_light.read(t, "ventLight");
        self.vent_radius.read(t, "ventRadius");
        self.puff_size.read(t, "puffSize");
        self.puff_speed.read(t, "puffSpeed");
        self.puff_lifetime.read(t, "puffLifetime");
        self.puff_rise.read(t, "puffRise");
        self.puff_opacity.read(t, "puffOpacity");
        self.puff_turbulence.read(t, "puffTurbulence");
        self.color_puff_a.read(t, "colorPuffA");
        self.color_puff_b.read(t, "colorPuffB");
        self.color_puff_c.read(t, "colorPuffC");
        self.color_puff_d.read(t, "colorPuffD");
        self.spatter_size.read(t, "spatterSize");
        self.spatter_speed.read(t, "spatterSpeed");
        self.spatter_lifetime.read(t, "spatterLifetime");
        self.spatter_gravity.read(t, "spatterGravity");
        self.color_spatter_a.read(t, "colorSpatterA");
        self.color_spatter_b.read(t, "colorSpatterB");
        self.color_spatter_c.read(t, "colorSpatterC");
        self.color_spatter_d.read(t, "colorSpatterD");
        self.spore_rate.read(t, "sporeRate");
        self.spore_size.read(t, "sporeSize");
        self.spore_speed.read(t, "sporeSpeed");
        self.spore_lifetime.read(t, "sporeLifetime");
        self.spore_rise.read(t, "sporeRise");
        self.spore_turbulence.read(t, "sporeTurbulence");
        self.spore_spread.read(t, "sporeSpread");
        self.spore_ceiling.read(t, "sporeCeiling");
        self.color_spore_a.read(t, "colorSporeA");
        self.color_spore_b.read(t, "colorSporeB");
        self.color_spore_c.read(t, "colorSporeC");
        self.color_spore_d.read(t, "colorSporeD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_height.read(t, "lightHeight");
        self.light_breath.read(t, "lightBreath");
        self.light_breath_speed.read(t, "lightBreathSpeed");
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
