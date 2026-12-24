//! Hailwrath's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `hail.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Hail {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub storm_lead: f32,
    pub storm_time: f32,
    pub fall_time: f32,
    pub hold_time: f32,
    pub storm_ramp: f32,
    pub storm_peak: f32,
    pub storm_tail: f32,
    pub storm_floor: f32,
    pub stones: f32,
    pub fill_bias: f32,
    pub fill_scatter: f32,
    pub hash_cell: f32,
    pub rim_crowd: f32,
    pub speed_jitter: f32,
    pub stone_radius: f32,
    pub stone_jitter: f32,
    pub stone_stretch: f32,
    pub stone_align: f32,
    pub stone_spin: f32,
    pub stone_flash: f32,
    pub sky_height: f32,
    pub sky_back: f32,
    pub sky_spread: f32,
    pub fall_curve: f32,
    pub drift_side: f32,
    pub drift_turns: f32,
    pub drift_decay: f32,
    pub stone_facets: f32,
    pub stone_lumps: f32,
    pub stone_lump_scale: f32,
    pub stone_chip: f32,
    pub stone_cuts: f32,
    pub stone_cut_depth: f32,
    pub ice_roughness: f32,
    pub ice_milk: f32,
    pub ice_milk_scale: f32,
    pub ice_facet_tint: f32,
    pub ice_rim: f32,
    pub ice_rim_power: f32,
    pub ice_glint: f32,
    pub ice_glint_scale: f32,
    pub ice_lead: f32,
    pub ice_lead_sharp: f32,
    pub ice_glow: f32,
    pub color_ice: Vec3,
    pub color_milk: Vec3,
    pub color_rim: Vec3,
    pub color_glint: Vec3,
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
    pub pock_height: f32,
    pub pock_radius: f32,
    pub pock_depth: f32,
    pub pock_rim: f32,
    pub pock_lift: f32,
    pub pock_grain: f32,
    pub pock_dig: f32,
    pub pock_life: f32,
    pub pock_edge: f32,
    pub pock_ragged: f32,
    pub pock_ragged_scale: f32,
    pub pock_warp: f32,
    pub pock_relief: f32,
    pub pock_normal_step: f32,
    pub pock_ambient: f32,
    pub pock_wrap: f32,
    pub pock_specular: f32,
    pub pock_gloss: f32,
    pub pock_parallax: f32,
    pub pock_opacity: f32,
    pub pock_emissive: f32,
    pub pock_depth_fade: f32,
    pub color_pock: Vec3,
    pub color_pock_deep: Vec3,
    pub color_pock_rim: Vec3,
    pub color_pock_glow: Vec3,
    pub rime_share: f32,
    pub rime_rim: f32,
    pub rime_grain: f32,
    pub rime_specular: f32,
    pub rime_gloss: f32,
    pub rime_lift: f32,
    pub thaw_start: f32,
    pub mist_rate: f32,
    pub mist_size: f32,
    pub mist_speed: f32,
    pub mist_lifetime: f32,
    pub mist_rise: f32,
    pub mist_opacity: f32,
    pub mist_turbulence: f32,
    pub mist_spread: f32,
    pub mist_height: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub chip_count: f32,
    pub chip_size: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub chip_spread: f32,
    pub chip_spin: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
    pub spray_count: f32,
    pub spray_size: f32,
    pub spray_speed: f32,
    pub spray_lifetime: f32,
    pub spray_gravity: f32,
    pub spray_stretch: f32,
    pub spray_rise: f32,
    pub color_spray_a: Vec3,
    pub color_spray_b: Vec3,
    pub color_spray_c: Vec3,
    pub color_spray_d: Vec3,
    pub bounce_size: f32,
    pub bounce_speed: f32,
    pub bounce_lifetime: f32,
    pub bounce_spread: f32,
    pub bounce_spin: f32,
    pub glitter_rate: f32,
    pub glitter_size: f32,
    pub glitter_speed: f32,
    pub glitter_lifetime: f32,
    pub glitter_rise: f32,
    pub glitter_turbulence: f32,
    pub color_glitter_a: Vec3,
    pub color_glitter_b: Vec3,
    pub color_glitter_c: Vec3,
    pub color_glitter_d: Vec3,
    pub strike_shake: f32,
    pub strike_shake_decay: f32,
    pub strike_light: f32,
    pub chill_burst: f32,
    pub chill_intensity: f32,
    pub chill_flash: f32,
    pub color_chill_a: Vec3,
    pub color_chill_b: Vec3,
    pub color_chill_c: Vec3,
    pub color_chill_flash: Vec3,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Hail {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.storm_lead.read(t, "stormLead");
        self.storm_time.read(t, "stormTime");
        self.fall_time.read(t, "fallTime");
        self.hold_time.read(t, "holdTime");
        self.storm_ramp.read(t, "stormRamp");
        self.storm_peak.read(t, "stormPeak");
        self.storm_tail.read(t, "stormTail");
        self.storm_floor.read(t, "stormFloor");
        self.stones.read(t, "stones");
        self.fill_bias.read(t, "fillBias");
        self.fill_scatter.read(t, "fillScatter");
        self.hash_cell.read(t, "hashCell");
        self.rim_crowd.read(t, "rimCrowd");
        self.speed_jitter.read(t, "speedJitter");
        self.stone_radius.read(t, "stoneRadius");
        self.stone_jitter.read(t, "stoneJitter");
        self.stone_stretch.read(t, "stoneStretch");
        self.stone_align.read(t, "stoneAlign");
        self.stone_spin.read(t, "stoneSpin");
        self.stone_flash.read(t, "stoneFlash");
        self.sky_height.read(t, "skyHeight");
        self.sky_back.read(t, "skyBack");
        self.sky_spread.read(t, "skySpread");
        self.fall_curve.read(t, "fallCurve");
        self.drift_side.read(t, "driftSide");
        self.drift_turns.read(t, "driftTurns");
        self.drift_decay.read(t, "driftDecay");
        self.stone_facets.read(t, "stoneFacets");
        self.stone_lumps.read(t, "stoneLumps");
        self.stone_lump_scale.read(t, "stoneLumpScale");
        self.stone_chip.read(t, "stoneChip");
        self.stone_cuts.read(t, "stoneCuts");
        self.stone_cut_depth.read(t, "stoneCutDepth");
        self.ice_roughness.read(t, "iceRoughness");
        self.ice_milk.read(t, "iceMilk");
        self.ice_milk_scale.read(t, "iceMilkScale");
        self.ice_facet_tint.read(t, "iceFacetTint");
        self.ice_rim.read(t, "iceRim");
        self.ice_rim_power.read(t, "iceRimPower");
        self.ice_glint.read(t, "iceGlint");
        self.ice_glint_scale.read(t, "iceGlintScale");
        self.ice_lead.read(t, "iceLead");
        self.ice_lead_sharp.read(t, "iceLeadSharp");
        self.ice_glow.read(t, "iceGlow");
        self.color_ice.read(t, "colorIce");
        self.color_milk.read(t, "colorMilk");
        self.color_rim.read(t, "colorRim");
        self.color_glint.read(t, "colorGlint");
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
        self.pock_height.read(t, "pockHeight");
        self.pock_radius.read(t, "pockRadius");
        self.pock_depth.read(t, "pockDepth");
        self.pock_rim.read(t, "pockRim");
        self.pock_lift.read(t, "pockLift");
        self.pock_grain.read(t, "pockGrain");
        self.pock_dig.read(t, "pockDig");
        self.pock_life.read(t, "pockLife");
        self.pock_edge.read(t, "pockEdge");
        self.pock_ragged.read(t, "pockRagged");
        self.pock_ragged_scale.read(t, "pockRaggedScale");
        self.pock_warp.read(t, "pockWarp");
        self.pock_relief.read(t, "pockRelief");
        self.pock_normal_step.read(t, "pockNormalStep");
        self.pock_ambient.read(t, "pockAmbient");
        self.pock_wrap.read(t, "pockWrap");
        self.pock_specular.read(t, "pockSpecular");
        self.pock_gloss.read(t, "pockGloss");
        self.pock_parallax.read(t, "pockParallax");
        self.pock_opacity.read(t, "pockOpacity");
        self.pock_emissive.read(t, "pockEmissive");
        self.pock_depth_fade.read(t, "pockDepthFade");
        self.color_pock.read(t, "colorPock");
        self.color_pock_deep.read(t, "colorPockDeep");
        self.color_pock_rim.read(t, "colorPockRim");
        self.color_pock_glow.read(t, "colorPockGlow");
        self.rime_share.read(t, "rimeShare");
        self.rime_rim.read(t, "rimeRim");
        self.rime_grain.read(t, "rimeGrain");
        self.rime_specular.read(t, "rimeSpecular");
        self.rime_gloss.read(t, "rimeGloss");
        self.rime_lift.read(t, "rimeLift");
        self.thaw_start.read(t, "thawStart");
        self.mist_rate.read(t, "mistRate");
        self.mist_size.read(t, "mistSize");
        self.mist_speed.read(t, "mistSpeed");
        self.mist_lifetime.read(t, "mistLifetime");
        self.mist_rise.read(t, "mistRise");
        self.mist_opacity.read(t, "mistOpacity");
        self.mist_turbulence.read(t, "mistTurbulence");
        self.mist_spread.read(t, "mistSpread");
        self.mist_height.read(t, "mistHeight");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.chip_count.read(t, "chipCount");
        self.chip_size.read(t, "chipSize");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.chip_spread.read(t, "chipSpread");
        self.chip_spin.read(t, "chipSpin");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
        self.spray_count.read(t, "sprayCount");
        self.spray_size.read(t, "spraySize");
        self.spray_speed.read(t, "spraySpeed");
        self.spray_lifetime.read(t, "sprayLifetime");
        self.spray_gravity.read(t, "sprayGravity");
        self.spray_stretch.read(t, "sprayStretch");
        self.spray_rise.read(t, "sprayRise");
        self.color_spray_a.read(t, "colorSprayA");
        self.color_spray_b.read(t, "colorSprayB");
        self.color_spray_c.read(t, "colorSprayC");
        self.color_spray_d.read(t, "colorSprayD");
        self.bounce_size.read(t, "bounceSize");
        self.bounce_speed.read(t, "bounceSpeed");
        self.bounce_lifetime.read(t, "bounceLifetime");
        self.bounce_spread.read(t, "bounceSpread");
        self.bounce_spin.read(t, "bounceSpin");
        self.glitter_rate.read(t, "glitterRate");
        self.glitter_size.read(t, "glitterSize");
        self.glitter_speed.read(t, "glitterSpeed");
        self.glitter_lifetime.read(t, "glitterLifetime");
        self.glitter_rise.read(t, "glitterRise");
        self.glitter_turbulence.read(t, "glitterTurbulence");
        self.color_glitter_a.read(t, "colorGlitterA");
        self.color_glitter_b.read(t, "colorGlitterB");
        self.color_glitter_c.read(t, "colorGlitterC");
        self.color_glitter_d.read(t, "colorGlitterD");
        self.strike_shake.read(t, "strikeShake");
        self.strike_shake_decay.read(t, "strikeShakeDecay");
        self.strike_light.read(t, "strikeLight");
        self.chill_burst.read(t, "chillBurst");
        self.chill_intensity.read(t, "chillIntensity");
        self.chill_flash.read(t, "chillFlash");
        self.color_chill_a.read(t, "colorChillA");
        self.color_chill_b.read(t, "colorChillB");
        self.color_chill_c.read(t, "colorChillC");
        self.color_chill_flash.read(t, "colorChillFlash");
        self.rumble.read(t, "rumble");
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
