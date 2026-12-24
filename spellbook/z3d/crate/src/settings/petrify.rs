//! Petrifying Gaze's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `petrify.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Petrify {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub hold_time: f32,
    pub crumble_time: f32,
    pub sand_tail: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub axis_height: f32,
    pub end_height: f32,
    pub axis_sag: f32,
    pub axis_forward: f32,
    pub column_radius_near: f32,
    pub column_radius: f32,
    pub column_curve: f32,
    pub facet_count: f32,
    pub shell_radius: f32,
    pub shell_jitter: f32,
    pub shell_drift: f32,
    pub swirl: f32,
    pub tumble: f32,
    pub accrete_time: f32,
    pub accrete_stagger: f32,
    pub overshoot: f32,
    pub spring_rate: f32,
    pub settle: f32,
    pub birth_fade: f32,
    pub facet_size: f32,
    pub facet_size_near: f32,
    pub facet_size_jitter: f32,
    pub facet_thickness: f32,
    pub facet_sides: f32,
    pub facet_taper: f32,
    pub facet_rough: f32,
    pub facet_shoulder: f32,
    pub color_stone: Vec3,
    pub color_shade: Vec3,
    pub color_seam: Vec3,
    pub color_pale: Vec3,
    pub grain: f32,
    pub grain_scale: f32,
    pub seam_depth: f32,
    pub facet_sharp: f32,
    pub birth_pale: f32,
    pub emission: f32,
    pub stone_roughness: f32,
    pub env_intensity: f32,
    pub opacity: f32,
    pub crumble_stagger: f32,
    pub crumble_span: f32,
    pub crumble_drop: f32,
    pub crumble_spin: f32,
    pub sand_lead: f32,
    pub sand_onset: f32,
    pub sand_girth: f32,
    pub sand_head: f32,
    pub sand_dust: f32,
    pub sand_steps: f32,
    pub sand_jitter: f32,
    pub sand_contact: f32,
    pub sand_margin: f32,
    pub sand_round: f32,
    pub sand_height_bias: f32,
    pub sand_feather: f32,
    pub sand_hollow: f32,
    pub sand_throat: f32,
    pub sand_density: f32,
    pub sand_density_curve: f32,
    pub sand_softness: f32,
    pub sand_noise_frequency: f32,
    pub sand_noise_strength: f32,
    pub sand_noise_warp: f32,
    pub sand_octaves: f32,
    pub sand_detail: f32,
    pub sand_flow_x: f32,
    pub sand_flow_y: f32,
    pub sand_flow_z: f32,
    pub sand_jet: f32,
    pub sand_rise: f32,
    pub sand_swirl: f32,
    pub sand_flatten: f32,
    pub sand_absorption: f32,
    pub sand_scatter: f32,
    pub sand_ambient: f32,
    pub sand_anisotropy: f32,
    pub sand_emission: f32,
    pub sand_emission_curve: f32,
    pub sand_shadow_taps: f32,
    pub sand_shadow_strength: f32,
    pub sand_shadow_length: f32,
    pub sand_opacity: f32,
    pub sand_boil_rate: f32,
    pub sand_boil_scale: f32,
    pub sand_boil_size: f32,
    pub sand_boil_pop: f32,
    pub sand_boil_warp: f32,
    pub sand_boil_depth: f32,
    pub sand_boil_flash: f32,
    pub sand_speck_density: f32,
    pub sand_speck_scale: f32,
    pub sand_speck_size: f32,
    pub sand_speck_glow: f32,
    pub sand_void_bite: f32,
    pub sand_color_core: Vec3,
    pub sand_color_mid: Vec3,
    pub sand_color_edge: Vec3,
    pub sand_color_deep: Vec3,
    pub sand_color_light: Vec3,
    pub sand_color_event: Vec3,
    pub sand_color_speck: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_opacity: f32,
    pub dust_rise: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub grit_rate: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub grain_rate: f32,
    pub grain_size: f32,
    pub grain_speed: f32,
    pub grain_lifetime: f32,
    pub grain_gravity: f32,
    pub grain_stretch: f32,
    pub grain_opacity: f32,
    pub color_grain_a: Vec3,
    pub color_grain_b: Vec3,
    pub color_grain_c: Vec3,
    pub color_grain_d: Vec3,
    pub crack_radius: f32,
    pub crack_life: f32,
    pub crack_intensity: f32,
    pub dune_radius: f32,
    pub dune_life: f32,
    pub dune_intensity: f32,
    pub dune_rate: f32,
    pub color_crack: Vec3,
    pub color_crack_edge: Vec3,
    pub color_dune: Vec3,
    pub color_dune_edge: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub lock_shake: f32,
    pub shake_duration: f32,
    pub crumble_shake: f32,
    pub rumble: f32,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_grit: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
}

impl SpellSettings for Petrify {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.hold_time.read(t, "holdTime");
        self.crumble_time.read(t, "crumbleTime");
        self.sand_tail.read(t, "sandTail");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.axis_height.read(t, "axisHeight");
        self.end_height.read(t, "endHeight");
        self.axis_sag.read(t, "axisSag");
        self.axis_forward.read(t, "axisForward");
        self.column_radius_near.read(t, "columnRadiusNear");
        self.column_radius.read(t, "columnRadius");
        self.column_curve.read(t, "columnCurve");
        self.facet_count.read(t, "facetCount");
        self.shell_radius.read(t, "shellRadius");
        self.shell_jitter.read(t, "shellJitter");
        self.shell_drift.read(t, "shellDrift");
        self.swirl.read(t, "swirl");
        self.tumble.read(t, "tumble");
        self.accrete_time.read(t, "accreteTime");
        self.accrete_stagger.read(t, "accreteStagger");
        self.overshoot.read(t, "overshoot");
        self.spring_rate.read(t, "springRate");
        self.settle.read(t, "settle");
        self.birth_fade.read(t, "birthFade");
        self.facet_size.read(t, "facetSize");
        self.facet_size_near.read(t, "facetSizeNear");
        self.facet_size_jitter.read(t, "facetSizeJitter");
        self.facet_thickness.read(t, "facetThickness");
        self.facet_sides.read(t, "facetSides");
        self.facet_taper.read(t, "facetTaper");
        self.facet_rough.read(t, "facetRough");
        self.facet_shoulder.read(t, "facetShoulder");
        self.color_stone.read(t, "colorStone");
        self.color_shade.read(t, "colorShade");
        self.color_seam.read(t, "colorSeam");
        self.color_pale.read(t, "colorPale");
        self.grain.read(t, "grain");
        self.grain_scale.read(t, "grainScale");
        self.seam_depth.read(t, "seamDepth");
        self.facet_sharp.read(t, "facetSharp");
        self.birth_pale.read(t, "birthPale");
        self.emission.read(t, "emission");
        self.stone_roughness.read(t, "stoneRoughness");
        self.env_intensity.read(t, "envIntensity");
        self.opacity.read(t, "opacity");
        self.crumble_stagger.read(t, "crumbleStagger");
        self.crumble_span.read(t, "crumbleSpan");
        self.crumble_drop.read(t, "crumbleDrop");
        self.crumble_spin.read(t, "crumbleSpin");
        self.sand_lead.read(t, "sandLead");
        self.sand_onset.read(t, "sandOnset");
        self.sand_girth.read(t, "sandGirth");
        self.sand_head.read(t, "sandHead");
        self.sand_dust.read(t, "sandDust");
        self.sand_steps.read(t, "sandSteps");
        self.sand_jitter.read(t, "sandJitter");
        self.sand_contact.read(t, "sandContact");
        self.sand_margin.read(t, "sandMargin");
        self.sand_round.read(t, "sandRound");
        self.sand_height_bias.read(t, "sandHeightBias");
        self.sand_feather.read(t, "sandFeather");
        self.sand_hollow.read(t, "sandHollow");
        self.sand_throat.read(t, "sandThroat");
        self.sand_density.read(t, "sandDensity");
        self.sand_density_curve.read(t, "sandDensityCurve");
        self.sand_softness.read(t, "sandSoftness");
        self.sand_noise_frequency.read(t, "sandNoiseFrequency");
        self.sand_noise_strength.read(t, "sandNoiseStrength");
        self.sand_noise_warp.read(t, "sandNoiseWarp");
        self.sand_octaves.read(t, "sandOctaves");
        self.sand_detail.read(t, "sandDetail");
        self.sand_flow_x.read(t, "sandFlowX");
        self.sand_flow_y.read(t, "sandFlowY");
        self.sand_flow_z.read(t, "sandFlowZ");
        self.sand_jet.read(t, "sandJet");
        self.sand_rise.read(t, "sandRise");
        self.sand_swirl.read(t, "sandSwirl");
        self.sand_flatten.read(t, "sandFlatten");
        self.sand_absorption.read(t, "sandAbsorption");
        self.sand_scatter.read(t, "sandScatter");
        self.sand_ambient.read(t, "sandAmbient");
        self.sand_anisotropy.read(t, "sandAnisotropy");
        self.sand_emission.read(t, "sandEmission");
        self.sand_emission_curve.read(t, "sandEmissionCurve");
        self.sand_shadow_taps.read(t, "sandShadowTaps");
        self.sand_shadow_strength.read(t, "sandShadowStrength");
        self.sand_shadow_length.read(t, "sandShadowLength");
        self.sand_opacity.read(t, "sandOpacity");
        self.sand_boil_rate.read(t, "sandBoilRate");
        self.sand_boil_scale.read(t, "sandBoilScale");
        self.sand_boil_size.read(t, "sandBoilSize");
        self.sand_boil_pop.read(t, "sandBoilPop");
        self.sand_boil_warp.read(t, "sandBoilWarp");
        self.sand_boil_depth.read(t, "sandBoilDepth");
        self.sand_boil_flash.read(t, "sandBoilFlash");
        self.sand_speck_density.read(t, "sandSpeckDensity");
        self.sand_speck_scale.read(t, "sandSpeckScale");
        self.sand_speck_size.read(t, "sandSpeckSize");
        self.sand_speck_glow.read(t, "sandSpeckGlow");
        self.sand_void_bite.read(t, "sandVoidBite");
        self.sand_color_core.read(t, "sandColorCore");
        self.sand_color_mid.read(t, "sandColorMid");
        self.sand_color_edge.read(t, "sandColorEdge");
        self.sand_color_deep.read(t, "sandColorDeep");
        self.sand_color_light.read(t, "sandColorLight");
        self.sand_color_event.read(t, "sandColorEvent");
        self.sand_color_speck.read(t, "sandColorSpeck");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_rise.read(t, "dustRise");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.grit_rate.read(t, "gritRate");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.grain_rate.read(t, "grainRate");
        self.grain_size.read(t, "grainSize");
        self.grain_speed.read(t, "grainSpeed");
        self.grain_lifetime.read(t, "grainLifetime");
        self.grain_gravity.read(t, "grainGravity");
        self.grain_stretch.read(t, "grainStretch");
        self.grain_opacity.read(t, "grainOpacity");
        self.color_grain_a.read(t, "colorGrainA");
        self.color_grain_b.read(t, "colorGrainB");
        self.color_grain_c.read(t, "colorGrainC");
        self.color_grain_d.read(t, "colorGrainD");
        self.crack_radius.read(t, "crackRadius");
        self.crack_life.read(t, "crackLife");
        self.crack_intensity.read(t, "crackIntensity");
        self.dune_radius.read(t, "duneRadius");
        self.dune_life.read(t, "duneLife");
        self.dune_intensity.read(t, "duneIntensity");
        self.dune_rate.read(t, "duneRate");
        self.color_crack.read(t, "colorCrack");
        self.color_crack_edge.read(t, "colorCrackEdge");
        self.color_dune.read(t, "colorDune");
        self.color_dune_edge.read(t, "colorDuneEdge");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.lock_shake.read(t, "lockShake");
        self.shake_duration.read(t, "shakeDuration");
        self.crumble_shake.read(t, "crumbleShake");
        self.rumble.read(t, "rumble");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_grit.read(t, "burstGrit");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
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
