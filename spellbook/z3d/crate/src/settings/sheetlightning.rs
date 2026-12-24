//! Sheet Lightning's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `sheetlightning.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Sheetlightning {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub fade_time: f32,
    pub flashes: f32,
    pub strobe_rate: f32,
    pub flash_width: f32,
    pub flash_decay: f32,
    pub flash_vary: f32,
    pub double_chance: f32,
    pub double_gap: f32,
    pub double_level: f32,
    pub afterglow: f32,
    pub afterglow_level: f32,
    pub key_flash: f32,
    pub key_dark: f32,
    pub key_charge: f32,
    pub key_weight: f32,
    pub arm_time: f32,
    pub release_time: f32,
    pub color_key_flash: Vec3,
    pub color_key_dark: Vec3,
    pub sheet_height: f32,
    pub sheet_span: f32,
    pub sheet_sag: f32,
    pub sheet_drop: f32,
    pub strands: f32,
    pub cross_strands: f32,
    pub feeler_count: f32,
    pub feeler_drop: f32,
    pub feeler_floor: f32,
    pub feeler_sag: f32,
    pub sheet_idle: f32,
    pub crack_angle: f32,
    pub crack_length: f32,
    pub crack_falloff: f32,
    pub crack_spread: f32,
    pub crack_start: f32,
    pub crack_fork_bias: f32,
    pub sheet_width: f32,
    pub sheet_glow_width: f32,
    pub sheet_glow_opacity: f32,
    pub sheet_jitter: f32,
    pub sheet_jitter_scale: f32,
    pub sheet_octaves: f32,
    pub sheet_jitter_falloff: f32,
    pub sheet_crawl: f32,
    pub sheet_pinch: f32,
    pub sheet_restrike: f32,
    pub sheet_flicker: f32,
    pub sheet_flicker_speed: f32,
    pub sheet_strand_flash: f32,
    pub sheet_core_sharp: f32,
    pub sheet_glow_falloff: f32,
    pub sheet_soft_fade: f32,
    pub sheet_opacity: f32,
    pub sheet_glow: f32,
    pub color_sheet_core: Vec3,
    pub color_sheet_inner: Vec3,
    pub color_sheet_outer: Vec3,
    pub color_sheet_halo: Vec3,
    pub cloud_lift: f32,
    pub cloud_thickness: f32,
    pub cloud_span: f32,
    pub cloud_idle: f32,
    pub cloud_steps: f32,
    pub cloud_jitter: f32,
    pub cloud_contact: f32,
    pub cloud_margin: f32,
    pub cloud_round: f32,
    pub cloud_height_bias: f32,
    pub cloud_feather: f32,
    pub cloud_hollow: f32,
    pub cloud_throat: f32,
    pub cloud_density: f32,
    pub cloud_density_curve: f32,
    pub cloud_softness: f32,
    pub cloud_noise_frequency: f32,
    pub cloud_noise_strength: f32,
    pub cloud_noise_warp: f32,
    pub cloud_octaves: f32,
    pub cloud_detail: f32,
    pub cloud_flow_x: f32,
    pub cloud_flow_y: f32,
    pub cloud_flow_z: f32,
    pub cloud_jet: f32,
    pub cloud_rise: f32,
    pub cloud_swirl: f32,
    pub cloud_flatten: f32,
    pub cloud_absorption: f32,
    pub cloud_scatter: f32,
    pub cloud_ambient: f32,
    pub cloud_anisotropy: f32,
    pub cloud_emission: f32,
    pub cloud_emission_curve: f32,
    pub cloud_shadow_taps: f32,
    pub cloud_shadow_strength: f32,
    pub cloud_shadow_length: f32,
    pub cloud_opacity: f32,
    pub cloud_boil_rate: f32,
    pub cloud_boil_scale: f32,
    pub cloud_boil_size: f32,
    pub cloud_boil_pop: f32,
    pub cloud_boil_warp: f32,
    pub cloud_boil_depth: f32,
    pub cloud_boil_flash: f32,
    pub cloud_speck_density: f32,
    pub cloud_speck_scale: f32,
    pub cloud_speck_size: f32,
    pub cloud_speck_glow: f32,
    pub cloud_void_bite: f32,
    pub cloud_color_core: Vec3,
    pub cloud_color_mid: Vec3,
    pub cloud_color_edge: Vec3,
    pub cloud_color_deep: Vec3,
    pub cloud_color_light: Vec3,
    pub cloud_color_event: Vec3,
    pub cloud_color_speck: Vec3,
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
    pub haze_rate: f32,
    pub haze_size: f32,
    pub haze_speed: f32,
    pub haze_lifetime: f32,
    pub haze_rise: f32,
    pub haze_opacity: f32,
    pub color_haze_a: Vec3,
    pub color_haze_b: Vec3,
    pub color_haze_c: Vec3,
    pub color_haze_d: Vec3,
    pub open_shake: f32,
    pub open_shake_time: f32,
    pub roll_rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Sheetlightning {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.fade_time.read(t, "fadeTime");
        self.flashes.read(t, "flashes");
        self.strobe_rate.read(t, "strobeRate");
        self.flash_width.read(t, "flashWidth");
        self.flash_decay.read(t, "flashDecay");
        self.flash_vary.read(t, "flashVary");
        self.double_chance.read(t, "doubleChance");
        self.double_gap.read(t, "doubleGap");
        self.double_level.read(t, "doubleLevel");
        self.afterglow.read(t, "afterglow");
        self.afterglow_level.read(t, "afterglowLevel");
        self.key_flash.read(t, "keyFlash");
        self.key_dark.read(t, "keyDark");
        self.key_charge.read(t, "keyCharge");
        self.key_weight.read(t, "keyWeight");
        self.arm_time.read(t, "armTime");
        self.release_time.read(t, "releaseTime");
        self.color_key_flash.read(t, "colorKeyFlash");
        self.color_key_dark.read(t, "colorKeyDark");
        self.sheet_height.read(t, "sheetHeight");
        self.sheet_span.read(t, "sheetSpan");
        self.sheet_sag.read(t, "sheetSag");
        self.sheet_drop.read(t, "sheetDrop");
        self.strands.read(t, "strands");
        self.cross_strands.read(t, "crossStrands");
        self.feeler_count.read(t, "feelerCount");
        self.feeler_drop.read(t, "feelerDrop");
        self.feeler_floor.read(t, "feelerFloor");
        self.feeler_sag.read(t, "feelerSag");
        self.sheet_idle.read(t, "sheetIdle");
        self.crack_angle.read(t, "crackAngle");
        self.crack_length.read(t, "crackLength");
        self.crack_falloff.read(t, "crackFalloff");
        self.crack_spread.read(t, "crackSpread");
        self.crack_start.read(t, "crackStart");
        self.crack_fork_bias.read(t, "crackForkBias");
        self.sheet_width.read(t, "sheetWidth");
        self.sheet_glow_width.read(t, "sheetGlowWidth");
        self.sheet_glow_opacity.read(t, "sheetGlowOpacity");
        self.sheet_jitter.read(t, "sheetJitter");
        self.sheet_jitter_scale.read(t, "sheetJitterScale");
        self.sheet_octaves.read(t, "sheetOctaves");
        self.sheet_jitter_falloff.read(t, "sheetJitterFalloff");
        self.sheet_crawl.read(t, "sheetCrawl");
        self.sheet_pinch.read(t, "sheetPinch");
        self.sheet_restrike.read(t, "sheetRestrike");
        self.sheet_flicker.read(t, "sheetFlicker");
        self.sheet_flicker_speed.read(t, "sheetFlickerSpeed");
        self.sheet_strand_flash.read(t, "sheetStrandFlash");
        self.sheet_core_sharp.read(t, "sheetCoreSharp");
        self.sheet_glow_falloff.read(t, "sheetGlowFalloff");
        self.sheet_soft_fade.read(t, "sheetSoftFade");
        self.sheet_opacity.read(t, "sheetOpacity");
        self.sheet_glow.read(t, "sheetGlow");
        self.color_sheet_core.read(t, "colorSheetCore");
        self.color_sheet_inner.read(t, "colorSheetInner");
        self.color_sheet_outer.read(t, "colorSheetOuter");
        self.color_sheet_halo.read(t, "colorSheetHalo");
        self.cloud_lift.read(t, "cloudLift");
        self.cloud_thickness.read(t, "cloudThickness");
        self.cloud_span.read(t, "cloudSpan");
        self.cloud_idle.read(t, "cloudIdle");
        self.cloud_steps.read(t, "cloudSteps");
        self.cloud_jitter.read(t, "cloudJitter");
        self.cloud_contact.read(t, "cloudContact");
        self.cloud_margin.read(t, "cloudMargin");
        self.cloud_round.read(t, "cloudRound");
        self.cloud_height_bias.read(t, "cloudHeightBias");
        self.cloud_feather.read(t, "cloudFeather");
        self.cloud_hollow.read(t, "cloudHollow");
        self.cloud_throat.read(t, "cloudThroat");
        self.cloud_density.read(t, "cloudDensity");
        self.cloud_density_curve.read(t, "cloudDensityCurve");
        self.cloud_softness.read(t, "cloudSoftness");
        self.cloud_noise_frequency.read(t, "cloudNoiseFrequency");
        self.cloud_noise_strength.read(t, "cloudNoiseStrength");
        self.cloud_noise_warp.read(t, "cloudNoiseWarp");
        self.cloud_octaves.read(t, "cloudOctaves");
        self.cloud_detail.read(t, "cloudDetail");
        self.cloud_flow_x.read(t, "cloudFlowX");
        self.cloud_flow_y.read(t, "cloudFlowY");
        self.cloud_flow_z.read(t, "cloudFlowZ");
        self.cloud_jet.read(t, "cloudJet");
        self.cloud_rise.read(t, "cloudRise");
        self.cloud_swirl.read(t, "cloudSwirl");
        self.cloud_flatten.read(t, "cloudFlatten");
        self.cloud_absorption.read(t, "cloudAbsorption");
        self.cloud_scatter.read(t, "cloudScatter");
        self.cloud_ambient.read(t, "cloudAmbient");
        self.cloud_anisotropy.read(t, "cloudAnisotropy");
        self.cloud_emission.read(t, "cloudEmission");
        self.cloud_emission_curve.read(t, "cloudEmissionCurve");
        self.cloud_shadow_taps.read(t, "cloudShadowTaps");
        self.cloud_shadow_strength.read(t, "cloudShadowStrength");
        self.cloud_shadow_length.read(t, "cloudShadowLength");
        self.cloud_opacity.read(t, "cloudOpacity");
        self.cloud_boil_rate.read(t, "cloudBoilRate");
        self.cloud_boil_scale.read(t, "cloudBoilScale");
        self.cloud_boil_size.read(t, "cloudBoilSize");
        self.cloud_boil_pop.read(t, "cloudBoilPop");
        self.cloud_boil_warp.read(t, "cloudBoilWarp");
        self.cloud_boil_depth.read(t, "cloudBoilDepth");
        self.cloud_boil_flash.read(t, "cloudBoilFlash");
        self.cloud_speck_density.read(t, "cloudSpeckDensity");
        self.cloud_speck_scale.read(t, "cloudSpeckScale");
        self.cloud_speck_size.read(t, "cloudSpeckSize");
        self.cloud_speck_glow.read(t, "cloudSpeckGlow");
        self.cloud_void_bite.read(t, "cloudVoidBite");
        self.cloud_color_core.read(t, "cloudColorCore");
        self.cloud_color_mid.read(t, "cloudColorMid");
        self.cloud_color_edge.read(t, "cloudColorEdge");
        self.cloud_color_deep.read(t, "cloudColorDeep");
        self.cloud_color_light.read(t, "cloudColorLight");
        self.cloud_color_event.read(t, "cloudColorEvent");
        self.cloud_color_speck.read(t, "cloudColorSpeck");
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
        self.haze_rate.read(t, "hazeRate");
        self.haze_size.read(t, "hazeSize");
        self.haze_speed.read(t, "hazeSpeed");
        self.haze_lifetime.read(t, "hazeLifetime");
        self.haze_rise.read(t, "hazeRise");
        self.haze_opacity.read(t, "hazeOpacity");
        self.color_haze_a.read(t, "colorHazeA");
        self.color_haze_b.read(t, "colorHazeB");
        self.color_haze_c.read(t, "colorHazeC");
        self.color_haze_d.read(t, "colorHazeD");
        self.open_shake.read(t, "openShake");
        self.open_shake_time.read(t, "openShakeTime");
        self.roll_rumble.read(t, "rollRumble");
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
