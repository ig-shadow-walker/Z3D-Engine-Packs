//! Piston Drive's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `pistondrive.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Pistondrive {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub piston_count: f32,
    pub piston_height: f32,
    pub stroke: f32,
    pub rail_offset: f32,
    pub piston_splay: f32,
    pub piston_yaw: f32,
    pub size_jitter: f32,
    pub arm_feather: f32,
    pub piston_shadow: bool,
    pub piston_length: f32,
    pub piston_segments: f32,
    pub base_radius: f32,
    pub base_height: f32,
    pub base_chamfer: f32,
    pub rod_radius: f32,
    pub collar_at: f32,
    pub collar_radius: f32,
    pub collar_height: f32,
    pub collar_chamfer: f32,
    pub head_at: f32,
    pub head_radius: f32,
    pub head_chamfer: f32,
    pub rings: f32,
    pub ring_depth: f32,
    pub ring_height: f32,
    pub face_recess: f32,
    pub piston_crease: f32,
    pub cam_rate: f32,
    pub cam_phase: f32,
    pub cam_stagger: f32,
    pub cam_low: f32,
    pub cam_rise: f32,
    pub cam_high: f32,
    pub cam_fall: f32,
    pub cam_snap: f32,
    pub cam_drop: f32,
    pub cam_ring: f32,
    pub cam_ring_rate: f32,
    pub cam_ring_decay: f32,
    pub strike_at: f32,
    pub color_metal: Vec3,
    pub color_deep: Vec3,
    pub color_scale: Vec3,
    pub color_polish: Vec3,
    pub color_spec: Vec3,
    pub steel_rough: f32,
    pub steel_metalness: f32,
    pub steel_env: f32,
    pub brush_aniso: f32,
    pub brush_specular: f32,
    pub brush_grain: f32,
    pub brush_grain_scale: f32,
    pub brush_grain_stretch: f32,
    pub mill_scale: f32,
    pub mill_scale_patch: f32,
    pub mill_scale_sharp: f32,
    pub steel_pit: f32,
    pub steel_pit_scale: f32,
    pub steel_wear: f32,
    pub steel_wear_grain: f32,
    pub piston_heat_idle: f32,
    pub piston_heat_drive: f32,
    pub heat_bleed: f32,
    pub heat_cold: f32,
    pub heat_hot: f32,
    pub heat_ref: f32,
    pub heat_exponent: f32,
    pub heat_glow: f32,
    pub heat_tint: f32,
    pub heat_edge: f32,
    pub deck_size: f32,
    pub deck_lift: f32,
    pub deck_width: f32,
    pub deck_depth: f32,
    pub deck_thickness: f32,
    pub deck_corner: f32,
    pub deck_bevel: f32,
    pub deck_bolts: f32,
    pub deck_bolt_radius: f32,
    pub deck_bolt_inset: f32,
    pub deck_sink: f32,
    pub color_deck_metal: Vec3,
    pub color_deck_deep: Vec3,
    pub color_deck_scale: Vec3,
    pub color_deck_polish: Vec3,
    pub color_deck_spec: Vec3,
    pub deck_rough: f32,
    pub deck_metalness: f32,
    pub deck_scale: f32,
    pub deck_pit: f32,
    pub deck_heat: f32,
    pub port_height: f32,
    pub port_depth: f32,
    pub port_lift: f32,
    pub port_rim: f32,
    pub port_grain: f32,
    pub port_dig: f32,
    pub port_life: f32,
    pub port_radius: f32,
    pub port_edge: f32,
    pub port_relief: f32,
    pub port_normal_step: f32,
    pub port_ambient: f32,
    pub port_wrap: f32,
    pub port_specular: f32,
    pub port_gloss: f32,
    pub port_parallax: f32,
    pub port_emissive: f32,
    pub port_opacity: f32,
    pub port_depth_fade: f32,
    pub color_port_base: Vec3,
    pub color_port_edge: Vec3,
    pub color_port_glow: Vec3,
    pub color_port_deep: Vec3,
    pub strike_dust: f32,
    pub strike_chips: f32,
    pub strike_sparks: f32,
    pub vent_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_opacity: f32,
    pub dust_rise: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub chip_size: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub chip_spin: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
    pub spark_size: f32,
    pub spark_speed: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub spark_glow: f32,
    pub spark_heat: f32,
    pub spark_temper: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub strike_shake: f32,
    pub shake_duration: f32,
    pub strike_flash: f32,
    pub color_flash: Vec3,
    pub cast_shake: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub seat_size: f32,
    pub seat_intensity: f32,
    pub color_seat_a: Vec3,
    pub color_seat_b: Vec3,
    pub color_seat_c: Vec3,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_rate: f32,
}

impl SpellSettings for Pistondrive {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.piston_count.read(t, "pistonCount");
        self.piston_height.read(t, "pistonHeight");
        self.stroke.read(t, "stroke");
        self.rail_offset.read(t, "railOffset");
        self.piston_splay.read(t, "pistonSplay");
        self.piston_yaw.read(t, "pistonYaw");
        self.size_jitter.read(t, "sizeJitter");
        self.arm_feather.read(t, "armFeather");
        self.piston_shadow.read(t, "pistonShadow");
        self.piston_length.read(t, "pistonLength");
        self.piston_segments.read(t, "pistonSegments");
        self.base_radius.read(t, "baseRadius");
        self.base_height.read(t, "baseHeight");
        self.base_chamfer.read(t, "baseChamfer");
        self.rod_radius.read(t, "rodRadius");
        self.collar_at.read(t, "collarAt");
        self.collar_radius.read(t, "collarRadius");
        self.collar_height.read(t, "collarHeight");
        self.collar_chamfer.read(t, "collarChamfer");
        self.head_at.read(t, "headAt");
        self.head_radius.read(t, "headRadius");
        self.head_chamfer.read(t, "headChamfer");
        self.rings.read(t, "rings");
        self.ring_depth.read(t, "ringDepth");
        self.ring_height.read(t, "ringHeight");
        self.face_recess.read(t, "faceRecess");
        self.piston_crease.read(t, "pistonCrease");
        self.cam_rate.read(t, "camRate");
        self.cam_phase.read(t, "camPhase");
        self.cam_stagger.read(t, "camStagger");
        self.cam_low.read(t, "camLow");
        self.cam_rise.read(t, "camRise");
        self.cam_high.read(t, "camHigh");
        self.cam_fall.read(t, "camFall");
        self.cam_snap.read(t, "camSnap");
        self.cam_drop.read(t, "camDrop");
        self.cam_ring.read(t, "camRing");
        self.cam_ring_rate.read(t, "camRingRate");
        self.cam_ring_decay.read(t, "camRingDecay");
        self.strike_at.read(t, "strikeAt");
        self.color_metal.read(t, "colorMetal");
        self.color_deep.read(t, "colorDeep");
        self.color_scale.read(t, "colorScale");
        self.color_polish.read(t, "colorPolish");
        self.color_spec.read(t, "colorSpec");
        self.steel_rough.read(t, "steelRough");
        self.steel_metalness.read(t, "steelMetalness");
        self.steel_env.read(t, "steelEnv");
        self.brush_aniso.read(t, "brushAniso");
        self.brush_specular.read(t, "brushSpecular");
        self.brush_grain.read(t, "brushGrain");
        self.brush_grain_scale.read(t, "brushGrainScale");
        self.brush_grain_stretch.read(t, "brushGrainStretch");
        self.mill_scale.read(t, "millScale");
        self.mill_scale_patch.read(t, "millScalePatch");
        self.mill_scale_sharp.read(t, "millScaleSharp");
        self.steel_pit.read(t, "steelPit");
        self.steel_pit_scale.read(t, "steelPitScale");
        self.steel_wear.read(t, "steelWear");
        self.steel_wear_grain.read(t, "steelWearGrain");
        self.piston_heat_idle.read(t, "pistonHeatIdle");
        self.piston_heat_drive.read(t, "pistonHeatDrive");
        self.heat_bleed.read(t, "heatBleed");
        self.heat_cold.read(t, "heatCold");
        self.heat_hot.read(t, "heatHot");
        self.heat_ref.read(t, "heatRef");
        self.heat_exponent.read(t, "heatExponent");
        self.heat_glow.read(t, "heatGlow");
        self.heat_tint.read(t, "heatTint");
        self.heat_edge.read(t, "heatEdge");
        self.deck_size.read(t, "deckSize");
        self.deck_lift.read(t, "deckLift");
        self.deck_width.read(t, "deckWidth");
        self.deck_depth.read(t, "deckDepth");
        self.deck_thickness.read(t, "deckThickness");
        self.deck_corner.read(t, "deckCorner");
        self.deck_bevel.read(t, "deckBevel");
        self.deck_bolts.read(t, "deckBolts");
        self.deck_bolt_radius.read(t, "deckBoltRadius");
        self.deck_bolt_inset.read(t, "deckBoltInset");
        self.deck_sink.read(t, "deckSink");
        self.color_deck_metal.read(t, "colorDeckMetal");
        self.color_deck_deep.read(t, "colorDeckDeep");
        self.color_deck_scale.read(t, "colorDeckScale");
        self.color_deck_polish.read(t, "colorDeckPolish");
        self.color_deck_spec.read(t, "colorDeckSpec");
        self.deck_rough.read(t, "deckRough");
        self.deck_metalness.read(t, "deckMetalness");
        self.deck_scale.read(t, "deckScale");
        self.deck_pit.read(t, "deckPit");
        self.deck_heat.read(t, "deckHeat");
        self.port_height.read(t, "portHeight");
        self.port_depth.read(t, "portDepth");
        self.port_lift.read(t, "portLift");
        self.port_rim.read(t, "portRim");
        self.port_grain.read(t, "portGrain");
        self.port_dig.read(t, "portDig");
        self.port_life.read(t, "portLife");
        self.port_radius.read(t, "portRadius");
        self.port_edge.read(t, "portEdge");
        self.port_relief.read(t, "portRelief");
        self.port_normal_step.read(t, "portNormalStep");
        self.port_ambient.read(t, "portAmbient");
        self.port_wrap.read(t, "portWrap");
        self.port_specular.read(t, "portSpecular");
        self.port_gloss.read(t, "portGloss");
        self.port_parallax.read(t, "portParallax");
        self.port_emissive.read(t, "portEmissive");
        self.port_opacity.read(t, "portOpacity");
        self.port_depth_fade.read(t, "portDepthFade");
        self.color_port_base.read(t, "colorPortBase");
        self.color_port_edge.read(t, "colorPortEdge");
        self.color_port_glow.read(t, "colorPortGlow");
        self.color_port_deep.read(t, "colorPortDeep");
        self.strike_dust.read(t, "strikeDust");
        self.strike_chips.read(t, "strikeChips");
        self.strike_sparks.read(t, "strikeSparks");
        self.vent_rate.read(t, "ventRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_rise.read(t, "dustRise");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.chip_size.read(t, "chipSize");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.chip_spin.read(t, "chipSpin");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
        self.spark_size.read(t, "sparkSize");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.spark_glow.read(t, "sparkGlow");
        self.spark_heat.read(t, "sparkHeat");
        self.spark_temper.read(t, "sparkTemper");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.strike_shake.read(t, "strikeShake");
        self.shake_duration.read(t, "shakeDuration");
        self.strike_flash.read(t, "strikeFlash");
        self.color_flash.read(t, "colorFlash");
        self.cast_shake.read(t, "castShake");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.seat_size.read(t, "seatSize");
        self.seat_intensity.read(t, "seatIntensity");
        self.color_seat_a.read(t, "colorSeatA");
        self.color_seat_b.read(t, "colorSeatB");
        self.color_seat_c.read(t, "colorSeatC");
        self.rumble.read(t, "rumble");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_rate.read(t, "lightPulseRate");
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
