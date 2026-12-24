//! Eclipse's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `eclipse.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Eclipse {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub open_time: f32,
    pub hold_time: f32,
    pub close_time: f32,
    pub wrong_curve: f32,
    pub grade_weight: f32,
    pub anticipate_weight: f32,
    pub grade_saturation: f32,
    pub grade_temper: f32,
    pub grade_lift: f32,
    pub grade_vignette: f32,
    pub key_weight: f32,
    pub key_dim: f32,
    pub color_cold: Vec3,
    pub disc_radius: f32,
    pub disc_radius_end: f32,
    pub disc_expand: f32,
    pub disc_height: f32,
    pub disc_span: f32,
    pub disc_lift: f32,
    pub disc_displace: f32,
    pub disc_noise_scale: f32,
    pub disc_noise_speed: f32,
    pub disc_turbulence: f32,
    pub disc_fill: f32,
    pub disc_rim: f32,
    pub disc_rim_power: f32,
    pub disc_seal: f32,
    pub disc_seal_width: f32,
    pub disc_edge: f32,
    pub disc_edge_width: f32,
    pub disc_cone_curve: f32,
    pub disc_dissolve: f32,
    pub disc_rings: f32,
    pub disc_spacing: f32,
    pub disc_ring_speed: f32,
    pub disc_ring_thickness: f32,
    pub disc_ring_sharp: f32,
    pub disc_reflect: f32,
    pub disc_standing: f32,
    pub disc_swell: f32,
    pub disc_corona_reach: f32,
    pub disc_corona: f32,
    pub disc_corona_length: f32,
    pub disc_corona_scale: f32,
    pub disc_corona_warp: f32,
    pub disc_corona_speed: f32,
    pub disc_corona_sharp: f32,
    pub disc_granule: f32,
    pub disc_granule_scale: f32,
    pub disc_rim_width: f32,
    pub disc_opacity: f32,
    pub disc_glow: f32,
    pub disc_soft_fade: f32,
    pub disc_color_body: Vec3,
    pub disc_color_rim: Vec3,
    pub disc_color_edge: Vec3,
    pub disc_color_corona: Vec3,
    pub umbra_scale: f32,
    pub umbra_reach: f32,
    pub umbra_edge: f32,
    pub umbra_shade: f32,
    pub umbra_opacity: f32,
    pub umbra_lift: f32,
    pub rim_glow: f32,
    pub rim_width: f32,
    pub bead_count: f32,
    pub bead_size: f32,
    pub bead_width: f32,
    pub bead_spin: f32,
    pub bead_at: f32,
    pub bead_window: f32,
    pub bead_flash: f32,
    pub color_umbra: Vec3,
    pub color_limb: Vec3,
    pub color_bead: Vec3,
    pub drain_rate: f32,
    pub drain_radius: f32,
    pub drain_speed: f32,
    pub drain_size: f32,
    pub drain_lifetime: f32,
    pub drain_rise: f32,
    pub drain_height: f32,
    pub drain_turbulence: f32,
    pub drain_jitter: f32,
    pub color_drain_a: Vec3,
    pub color_drain_b: Vec3,
    pub color_drain_c: Vec3,
    pub color_drain_d: Vec3,
    pub spark_burst: f32,
    pub spark_rate: f32,
    pub spark_speed: f32,
    pub spark_size: f32,
    pub spark_lifetime: f32,
    pub spark_stretch: f32,
    pub spark_gravity: f32,
    pub color_spark_a: Vec3,
    pub color_spark_b: Vec3,
    pub color_spark_c: Vec3,
    pub color_spark_d: Vec3,
    pub light_color: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_totality: f32,
    pub contact_flash: f32,
    pub color_flash: Vec3,
}

impl SpellSettings for Eclipse {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.open_time.read(t, "openTime");
        self.hold_time.read(t, "holdTime");
        self.close_time.read(t, "closeTime");
        self.wrong_curve.read(t, "wrongCurve");
        self.grade_weight.read(t, "gradeWeight");
        self.anticipate_weight.read(t, "anticipateWeight");
        self.grade_saturation.read(t, "gradeSaturation");
        self.grade_temper.read(t, "gradeTemper");
        self.grade_lift.read(t, "gradeLift");
        self.grade_vignette.read(t, "gradeVignette");
        self.key_weight.read(t, "keyWeight");
        self.key_dim.read(t, "keyDim");
        self.color_cold.read(t, "colorCold");
        self.disc_radius.read(t, "discRadius");
        self.disc_radius_end.read(t, "discRadiusEnd");
        self.disc_expand.read(t, "discExpand");
        self.disc_height.read(t, "discHeight");
        self.disc_span.read(t, "discSpan");
        self.disc_lift.read(t, "discLift");
        self.disc_displace.read(t, "discDisplace");
        self.disc_noise_scale.read(t, "discNoiseScale");
        self.disc_noise_speed.read(t, "discNoiseSpeed");
        self.disc_turbulence.read(t, "discTurbulence");
        self.disc_fill.read(t, "discFill");
        self.disc_rim.read(t, "discRim");
        self.disc_rim_power.read(t, "discRimPower");
        self.disc_seal.read(t, "discSeal");
        self.disc_seal_width.read(t, "discSealWidth");
        self.disc_edge.read(t, "discEdge");
        self.disc_edge_width.read(t, "discEdgeWidth");
        self.disc_cone_curve.read(t, "discConeCurve");
        self.disc_dissolve.read(t, "discDissolve");
        self.disc_rings.read(t, "discRings");
        self.disc_spacing.read(t, "discSpacing");
        self.disc_ring_speed.read(t, "discRingSpeed");
        self.disc_ring_thickness.read(t, "discRingThickness");
        self.disc_ring_sharp.read(t, "discRingSharp");
        self.disc_reflect.read(t, "discReflect");
        self.disc_standing.read(t, "discStanding");
        self.disc_swell.read(t, "discSwell");
        self.disc_corona_reach.read(t, "discCoronaReach");
        self.disc_corona.read(t, "discCorona");
        self.disc_corona_length.read(t, "discCoronaLength");
        self.disc_corona_scale.read(t, "discCoronaScale");
        self.disc_corona_warp.read(t, "discCoronaWarp");
        self.disc_corona_speed.read(t, "discCoronaSpeed");
        self.disc_corona_sharp.read(t, "discCoronaSharp");
        self.disc_granule.read(t, "discGranule");
        self.disc_granule_scale.read(t, "discGranuleScale");
        self.disc_rim_width.read(t, "discRimWidth");
        self.disc_opacity.read(t, "discOpacity");
        self.disc_glow.read(t, "discGlow");
        self.disc_soft_fade.read(t, "discSoftFade");
        self.disc_color_body.read(t, "discColorBody");
        self.disc_color_rim.read(t, "discColorRim");
        self.disc_color_edge.read(t, "discColorEdge");
        self.disc_color_corona.read(t, "discColorCorona");
        self.umbra_scale.read(t, "umbraScale");
        self.umbra_reach.read(t, "umbraReach");
        self.umbra_edge.read(t, "umbraEdge");
        self.umbra_shade.read(t, "umbraShade");
        self.umbra_opacity.read(t, "umbraOpacity");
        self.umbra_lift.read(t, "umbraLift");
        self.rim_glow.read(t, "rimGlow");
        self.rim_width.read(t, "rimWidth");
        self.bead_count.read(t, "beadCount");
        self.bead_size.read(t, "beadSize");
        self.bead_width.read(t, "beadWidth");
        self.bead_spin.read(t, "beadSpin");
        self.bead_at.read(t, "beadAt");
        self.bead_window.read(t, "beadWindow");
        self.bead_flash.read(t, "beadFlash");
        self.color_umbra.read(t, "colorUmbra");
        self.color_limb.read(t, "colorLimb");
        self.color_bead.read(t, "colorBead");
        self.drain_rate.read(t, "drainRate");
        self.drain_radius.read(t, "drainRadius");
        self.drain_speed.read(t, "drainSpeed");
        self.drain_size.read(t, "drainSize");
        self.drain_lifetime.read(t, "drainLifetime");
        self.drain_rise.read(t, "drainRise");
        self.drain_height.read(t, "drainHeight");
        self.drain_turbulence.read(t, "drainTurbulence");
        self.drain_jitter.read(t, "drainJitter");
        self.color_drain_a.read(t, "colorDrainA");
        self.color_drain_b.read(t, "colorDrainB");
        self.color_drain_c.read(t, "colorDrainC");
        self.color_drain_d.read(t, "colorDrainD");
        self.spark_burst.read(t, "sparkBurst");
        self.spark_rate.read(t, "sparkRate");
        self.spark_speed.read(t, "sparkSpeed");
        self.spark_size.read(t, "sparkSize");
        self.spark_lifetime.read(t, "sparkLifetime");
        self.spark_stretch.read(t, "sparkStretch");
        self.spark_gravity.read(t, "sparkGravity");
        self.color_spark_a.read(t, "colorSparkA");
        self.color_spark_b.read(t, "colorSparkB");
        self.color_spark_c.read(t, "colorSparkC");
        self.color_spark_d.read(t, "colorSparkD");
        self.light_color.read(t, "lightColor");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
        self.light_totality.read(t, "lightTotality");
        self.contact_flash.read(t, "contactFlash");
        self.color_flash.read(t, "colorFlash");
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
