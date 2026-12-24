//! Thornwake's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `thornwake.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Thornwake {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub thorns: f32,
    pub cluster_share: f32,
    pub cluster_radius: f32,
    pub rise_stagger: f32,
    pub front_bias: f32,
    pub width_near: f32,
    pub width: f32,
    pub width_curve: f32,
    pub clumping: f32,
    pub scatter: f32,
    pub height_near: f32,
    pub height: f32,
    pub height_curve: f32,
    pub height_jitter: f32,
    pub crown: f32,
    pub crown_power: f32,
    pub peak: f32,
    pub peak_width: f32,
    pub rubble: f32,
    pub rubble_scale: f32,
    pub rubble_spread: f32,
    pub radius_near: f32,
    pub radius2: f32,
    pub radius_curve: f32,
    pub radius_jitter: f32,
    pub lean: f32,
    pub lean_jitter: f32,
    pub lean_ramp: f32,
    pub lean_forward: f32,
    pub lean_outward: f32,
    pub twist: f32,
    pub tilt: f32,
    pub rise_time: f32,
    pub rise_overshoot: f32,
    pub settle: f32,
    pub spring_rate: f32,
    pub emerge_sink: f32,
    pub birth_scale: f32,
    pub birth_fade: f32,
    pub breach_at: f32,
    pub sink_depth: f32,
    pub thorn_sides: f32,
    pub thorn_taper: f32,
    pub thorn_curve: f32,
    pub thorn_barbs: f32,
    pub thorn_barb_length: f32,
    pub thorn_barb_tilt: f32,
    pub thorn_barb_spread: f32,
    pub thorn_rough: f32,
    pub color_bark: Vec3,
    pub color_heart: Vec3,
    pub color_moss: Vec3,
    pub color_tip: Vec3,
    pub color_sap: Vec3,
    pub bark_grain: f32,
    pub bark_grain_scale: f32,
    pub moss_amount: f32,
    pub moss_scale: f32,
    pub bark_rough: f32,
    pub tip_start: f32,
    pub tip_sharp: f32,
    pub tip_glow: f32,
    pub barb_edge: f32,
    pub barb_span: f32,
    pub sap_glow: f32,
    pub bark_glow: f32,
    pub bark_opacity: f32,
    pub vines: f32,
    pub vine_strands: f32,
    pub vine_reach: f32,
    pub vine_max_span: f32,
    pub vine_grip_low: f32,
    pub vine_grip_high: f32,
    pub vine_birth: f32,
    pub vine_grow: f32,
    pub vine_slack: f32,
    pub vine_curve: f32,
    pub vine_swing: f32,
    pub vine_swing_speed: f32,
    pub vine_taut: f32,
    pub vine_cinch: f32,
    pub cinch_time: f32,
    pub vine_spread: f32,
    pub vine_floor: f32,
    pub vine_ground_damp: f32,
    pub vine_width: f32,
    pub vine_glow_width: f32,
    pub vine_glow_opacity: f32,
    pub vine_kink: f32,
    pub vine_kink_scale: f32,
    pub vine_octaves: f32,
    pub vine_kink_falloff: f32,
    pub vine_crawl: f32,
    pub vine_pinch: f32,
    pub vine_restrike: f32,
    pub vine_flicker: f32,
    pub vine_flicker_speed: f32,
    pub vine_strand_flash: f32,
    pub vine_core_sharp: f32,
    pub vine_glow_falloff: f32,
    pub vine_soft_fade: f32,
    pub vine_opacity: f32,
    pub vine_glow: f32,
    pub vine_end_fade: f32,
    pub vine_end_taper: f32,
    pub vine_tip_length: f32,
    pub vine_tip_glow: f32,
    pub color_vine_core: Vec3,
    pub color_vine_inner: Vec3,
    pub color_vine_outer: Vec3,
    pub color_vine_halo: Vec3,
    pub chaff_rate: f32,
    pub chaff_breach: f32,
    pub chaff_size: f32,
    pub chaff_speed: f32,
    pub chaff_lifetime: f32,
    pub chaff_gravity: f32,
    pub chaff_spin: f32,
    pub color_chaff_a: Vec3,
    pub color_chaff_b: Vec3,
    pub color_chaff_c: Vec3,
    pub color_chaff_d: Vec3,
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
    pub soil_breach: f32,
    pub soil_size: f32,
    pub soil_speed: f32,
    pub soil_lifetime: f32,
    pub soil_gravity: f32,
    pub color_soil_a: Vec3,
    pub color_soil_b: Vec3,
    pub color_soil_c: Vec3,
    pub color_soil_d: Vec3,
    pub crack_chance: f32,
    pub crack_radius: f32,
    pub crack_life: f32,
    pub crack_width: f32,
    pub crack_intensity: f32,
    pub color_crack_a: Vec3,
    pub color_crack_b: Vec3,
    pub dust_radius: f32,
    pub dust_life: f32,
    pub dust_intensity: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_chaff: f32,
    pub burst_soil: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Thornwake {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.thorns.read(t, "thorns");
        self.cluster_share.read(t, "clusterShare");
        self.cluster_radius.read(t, "clusterRadius");
        self.rise_stagger.read(t, "riseStagger");
        self.front_bias.read(t, "frontBias");
        self.width_near.read(t, "widthNear");
        self.width.read(t, "width");
        self.width_curve.read(t, "widthCurve");
        self.clumping.read(t, "clumping");
        self.scatter.read(t, "scatter");
        self.height_near.read(t, "heightNear");
        self.height.read(t, "height");
        self.height_curve.read(t, "heightCurve");
        self.height_jitter.read(t, "heightJitter");
        self.crown.read(t, "crown");
        self.crown_power.read(t, "crownPower");
        self.peak.read(t, "peak");
        self.peak_width.read(t, "peakWidth");
        self.rubble.read(t, "rubble");
        self.rubble_scale.read(t, "rubbleScale");
        self.rubble_spread.read(t, "rubbleSpread");
        self.radius_near.read(t, "radiusNear");
        self.radius2.read(t, "radius2");
        self.radius_curve.read(t, "radiusCurve");
        self.radius_jitter.read(t, "radiusJitter");
        self.lean.read(t, "lean");
        self.lean_jitter.read(t, "leanJitter");
        self.lean_ramp.read(t, "leanRamp");
        self.lean_forward.read(t, "leanForward");
        self.lean_outward.read(t, "leanOutward");
        self.twist.read(t, "twist");
        self.tilt.read(t, "tilt");
        self.rise_time.read(t, "riseTime");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle.read(t, "settle");
        self.spring_rate.read(t, "springRate");
        self.emerge_sink.read(t, "emergeSink");
        self.birth_scale.read(t, "birthScale");
        self.birth_fade.read(t, "birthFade");
        self.breach_at.read(t, "breachAt");
        self.sink_depth.read(t, "sinkDepth");
        self.thorn_sides.read(t, "thornSides");
        self.thorn_taper.read(t, "thornTaper");
        self.thorn_curve.read(t, "thornCurve");
        self.thorn_barbs.read(t, "thornBarbs");
        self.thorn_barb_length.read(t, "thornBarbLength");
        self.thorn_barb_tilt.read(t, "thornBarbTilt");
        self.thorn_barb_spread.read(t, "thornBarbSpread");
        self.thorn_rough.read(t, "thornRough");
        self.color_bark.read(t, "colorBark");
        self.color_heart.read(t, "colorHeart");
        self.color_moss.read(t, "colorMoss");
        self.color_tip.read(t, "colorTip");
        self.color_sap.read(t, "colorSap");
        self.bark_grain.read(t, "barkGrain");
        self.bark_grain_scale.read(t, "barkGrainScale");
        self.moss_amount.read(t, "mossAmount");
        self.moss_scale.read(t, "mossScale");
        self.bark_rough.read(t, "barkRough");
        self.tip_start.read(t, "tipStart");
        self.tip_sharp.read(t, "tipSharp");
        self.tip_glow.read(t, "tipGlow");
        self.barb_edge.read(t, "barbEdge");
        self.barb_span.read(t, "barbSpan");
        self.sap_glow.read(t, "sapGlow");
        self.bark_glow.read(t, "barkGlow");
        self.bark_opacity.read(t, "barkOpacity");
        self.vines.read(t, "vines");
        self.vine_strands.read(t, "vineStrands");
        self.vine_reach.read(t, "vineReach");
        self.vine_max_span.read(t, "vineMaxSpan");
        self.vine_grip_low.read(t, "vineGripLow");
        self.vine_grip_high.read(t, "vineGripHigh");
        self.vine_birth.read(t, "vineBirth");
        self.vine_grow.read(t, "vineGrow");
        self.vine_slack.read(t, "vineSlack");
        self.vine_curve.read(t, "vineCurve");
        self.vine_swing.read(t, "vineSwing");
        self.vine_swing_speed.read(t, "vineSwingSpeed");
        self.vine_taut.read(t, "vineTaut");
        self.vine_cinch.read(t, "vineCinch");
        self.cinch_time.read(t, "cinchTime");
        self.vine_spread.read(t, "vineSpread");
        self.vine_floor.read(t, "vineFloor");
        self.vine_ground_damp.read(t, "vineGroundDamp");
        self.vine_width.read(t, "vineWidth");
        self.vine_glow_width.read(t, "vineGlowWidth");
        self.vine_glow_opacity.read(t, "vineGlowOpacity");
        self.vine_kink.read(t, "vineKink");
        self.vine_kink_scale.read(t, "vineKinkScale");
        self.vine_octaves.read(t, "vineOctaves");
        self.vine_kink_falloff.read(t, "vineKinkFalloff");
        self.vine_crawl.read(t, "vineCrawl");
        self.vine_pinch.read(t, "vinePinch");
        self.vine_restrike.read(t, "vineRestrike");
        self.vine_flicker.read(t, "vineFlicker");
        self.vine_flicker_speed.read(t, "vineFlickerSpeed");
        self.vine_strand_flash.read(t, "vineStrandFlash");
        self.vine_core_sharp.read(t, "vineCoreSharp");
        self.vine_glow_falloff.read(t, "vineGlowFalloff");
        self.vine_soft_fade.read(t, "vineSoftFade");
        self.vine_opacity.read(t, "vineOpacity");
        self.vine_glow.read(t, "vineGlow");
        self.vine_end_fade.read(t, "vineEndFade");
        self.vine_end_taper.read(t, "vineEndTaper");
        self.vine_tip_length.read(t, "vineTipLength");
        self.vine_tip_glow.read(t, "vineTipGlow");
        self.color_vine_core.read(t, "colorVineCore");
        self.color_vine_inner.read(t, "colorVineInner");
        self.color_vine_outer.read(t, "colorVineOuter");
        self.color_vine_halo.read(t, "colorVineHalo");
        self.chaff_rate.read(t, "chaffRate");
        self.chaff_breach.read(t, "chaffBreach");
        self.chaff_size.read(t, "chaffSize");
        self.chaff_speed.read(t, "chaffSpeed");
        self.chaff_lifetime.read(t, "chaffLifetime");
        self.chaff_gravity.read(t, "chaffGravity");
        self.chaff_spin.read(t, "chaffSpin");
        self.color_chaff_a.read(t, "colorChaffA");
        self.color_chaff_b.read(t, "colorChaffB");
        self.color_chaff_c.read(t, "colorChaffC");
        self.color_chaff_d.read(t, "colorChaffD");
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
        self.soil_breach.read(t, "soilBreach");
        self.soil_size.read(t, "soilSize");
        self.soil_speed.read(t, "soilSpeed");
        self.soil_lifetime.read(t, "soilLifetime");
        self.soil_gravity.read(t, "soilGravity");
        self.color_soil_a.read(t, "colorSoilA");
        self.color_soil_b.read(t, "colorSoilB");
        self.color_soil_c.read(t, "colorSoilC");
        self.color_soil_d.read(t, "colorSoilD");
        self.crack_chance.read(t, "crackChance");
        self.crack_radius.read(t, "crackRadius");
        self.crack_life.read(t, "crackLife");
        self.crack_width.read(t, "crackWidth");
        self.crack_intensity.read(t, "crackIntensity");
        self.color_crack_a.read(t, "colorCrackA");
        self.color_crack_b.read(t, "colorCrackB");
        self.dust_radius.read(t, "dustRadius");
        self.dust_life.read(t, "dustLife");
        self.dust_intensity.read(t, "dustIntensity");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_chaff.read(t, "burstChaff");
        self.burst_soil.read(t, "burstSoil");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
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
