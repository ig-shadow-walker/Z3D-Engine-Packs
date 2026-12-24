//! Gearlock's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `gearlock.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Gearlock {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub gear_count: f32,
    pub teeth_a: f32,
    pub teeth_b: f32,
    pub teeth_c: f32,
    pub module_frac: f32,
    pub addendum: f32,
    pub bearing_spread: f32,
    pub bearing_bias: f32,
    pub spin: f32,
    pub phase: f32,
    pub lift: f32,
    pub pressure_angle: f32,
    pub dedendum: f32,
    pub backlash: f32,
    pub root_fillet: f32,
    pub flank_steps: f32,
    pub tip_steps: f32,
    pub root_steps: f32,
    pub thickness: f32,
    pub chamfer: f32,
    pub bore: f32,
    pub bore_segments: f32,
    pub bore_chamfer: f32,
    pub lighten_holes: f32,
    pub lighten_radius: f32,
    pub lighten_ring: f32,
    pub lighten_segments: f32,
    pub crease_angle: f32,
    pub rise_time: f32,
    pub rise_stagger: f32,
    pub rise_depth: f32,
    pub spin_up: f32,
    pub seize_time: f32,
    pub shudder: f32,
    pub shudder_rate: f32,
    pub shudder_decay: f32,
    pub heat_gain: f32,
    pub heat_speed: f32,
    pub seize_heat: f32,
    pub seize_heat_decay: f32,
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
    pub field_edge: f32,
    pub field_ragged: f32,
    pub field_ragged_scale: f32,
    pub field_warp: f32,
    pub field_relief: f32,
    pub field_cell: f32,
    pub field_cell_jitter: f32,
    pub field_seam: f32,
    pub field_thickness: f32,
    pub field_lift: f32,
    pub field_depth: f32,
    pub field_sharp: f32,
    pub field_detail: f32,
    pub field_speed: f32,
    pub field_parallax: f32,
    pub field_opacity: f32,
    pub field_emissive: f32,
    pub color_field_base: Vec3,
    pub color_field_edge: Vec3,
    pub color_field_glow: Vec3,
    pub color_field_deep: Vec3,
    pub slide_offset: f32,
    pub slide_ref: f32,
    pub grind_lift: f32,
    pub grind_bounce: f32,
    pub grind_rise: f32,
    pub grind_speed_gain: f32,
    pub grind_speed_floor: f32,
    pub grind_speed_ceiling: f32,
    pub grind_fan: f32,
    pub grind_swing: f32,
    pub grind_graze: f32,
    pub grind_jets: f32,
    pub grind_spread: f32,
    pub grind_variance: f32,
    pub grind_drift: f32,
    pub spark_rate: f32,
    pub spark_size: f32,
    pub spark_lifetime: f32,
    pub spark_gravity: f32,
    pub spark_stretch: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub swarf_rate: f32,
    pub swarf_size: f32,
    pub swarf_speed: f32,
    pub swarf_lifetime: f32,
    pub swarf_gravity: f32,
    pub color_swarf_a: Vec3,
    pub color_swarf_b: Vec3,
    pub color_swarf_c: Vec3,
    pub color_swarf_d: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_opacity: f32,
    pub dust_rise: f32,
    pub dust_turbulence: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub lock_sparks: f32,
    pub lock_shake: f32,
    pub shake_duration: f32,
    pub lock_flash: f32,
    pub color_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Gearlock {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.gear_count.read(t, "gearCount");
        self.teeth_a.read(t, "teethA");
        self.teeth_b.read(t, "teethB");
        self.teeth_c.read(t, "teethC");
        self.module_frac.read(t, "moduleFrac");
        self.addendum.read(t, "addendum");
        self.bearing_spread.read(t, "bearingSpread");
        self.bearing_bias.read(t, "bearingBias");
        self.spin.read(t, "spin");
        self.phase.read(t, "phase");
        self.lift.read(t, "lift");
        self.pressure_angle.read(t, "pressureAngle");
        self.dedendum.read(t, "dedendum");
        self.backlash.read(t, "backlash");
        self.root_fillet.read(t, "rootFillet");
        self.flank_steps.read(t, "flankSteps");
        self.tip_steps.read(t, "tipSteps");
        self.root_steps.read(t, "rootSteps");
        self.thickness.read(t, "thickness");
        self.chamfer.read(t, "chamfer");
        self.bore.read(t, "bore");
        self.bore_segments.read(t, "boreSegments");
        self.bore_chamfer.read(t, "boreChamfer");
        self.lighten_holes.read(t, "lightenHoles");
        self.lighten_radius.read(t, "lightenRadius");
        self.lighten_ring.read(t, "lightenRing");
        self.lighten_segments.read(t, "lightenSegments");
        self.crease_angle.read(t, "creaseAngle");
        self.rise_time.read(t, "riseTime");
        self.rise_stagger.read(t, "riseStagger");
        self.rise_depth.read(t, "riseDepth");
        self.spin_up.read(t, "spinUp");
        self.seize_time.read(t, "seizeTime");
        self.shudder.read(t, "shudder");
        self.shudder_rate.read(t, "shudderRate");
        self.shudder_decay.read(t, "shudderDecay");
        self.heat_gain.read(t, "heatGain");
        self.heat_speed.read(t, "heatSpeed");
        self.seize_heat.read(t, "seizeHeat");
        self.seize_heat_decay.read(t, "seizeHeatDecay");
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
        self.field_edge.read(t, "fieldEdge");
        self.field_ragged.read(t, "fieldRagged");
        self.field_ragged_scale.read(t, "fieldRaggedScale");
        self.field_warp.read(t, "fieldWarp");
        self.field_relief.read(t, "fieldRelief");
        self.field_cell.read(t, "fieldCell");
        self.field_cell_jitter.read(t, "fieldCellJitter");
        self.field_seam.read(t, "fieldSeam");
        self.field_thickness.read(t, "fieldThickness");
        self.field_lift.read(t, "fieldLift");
        self.field_depth.read(t, "fieldDepth");
        self.field_sharp.read(t, "fieldSharp");
        self.field_detail.read(t, "fieldDetail");
        self.field_speed.read(t, "fieldSpeed");
        self.field_parallax.read(t, "fieldParallax");
        self.field_opacity.read(t, "fieldOpacity");
        self.field_emissive.read(t, "fieldEmissive");
        self.color_field_base.read(t, "colorFieldBase");
        self.color_field_edge.read(t, "colorFieldEdge");
        self.color_field_glow.read(t, "colorFieldGlow");
        self.color_field_deep.read(t, "colorFieldDeep");
        self.slide_offset.read(t, "slideOffset");
        self.slide_ref.read(t, "slideRef");
        self.grind_lift.read(t, "grindLift");
        self.grind_bounce.read(t, "grindBounce");
        self.grind_rise.read(t, "grindRise");
        self.grind_speed_gain.read(t, "grindSpeedGain");
        self.grind_speed_floor.read(t, "grindSpeedFloor");
        self.grind_speed_ceiling.read(t, "grindSpeedCeiling");
        self.grind_fan.read(t, "grindFan");
        self.grind_swing.read(t, "grindSwing");
        self.grind_graze.read(t, "grindGraze");
        self.grind_jets.read(t, "grindJets");
        self.grind_spread.read(t, "grindSpread");
        self.grind_variance.read(t, "grindVariance");
        self.grind_drift.read(t, "grindDrift");
        self.spark_rate.read(t, "sparkRate");
        self.spark_size.read(t, "sparkSize");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_gravity.read(t, "sparkGravity");
        self.spark_stretch.read(t, "sparkStretch");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.swarf_rate.read(t, "swarfRate");
        self.swarf_size.read(t, "swarfSize");
        self.swarf_speed.read(t, "swarfSpeed");
        self.swarf_lifetime.read(t, "swarfLifetime");
        self.swarf_gravity.read(t, "swarfGravity");
        self.color_swarf_a.read(t, "colorSwarfA");
        self.color_swarf_b.read(t, "colorSwarfB");
        self.color_swarf_c.read(t, "colorSwarfC");
        self.color_swarf_d.read(t, "colorSwarfD");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_rise.read(t, "dustRise");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.lock_sparks.read(t, "lockSparks");
        self.lock_shake.read(t, "lockShake");
        self.shake_duration.read(t, "shakeDuration");
        self.lock_flash.read(t, "lockFlash");
        self.color_flash.read(t, "colorFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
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
