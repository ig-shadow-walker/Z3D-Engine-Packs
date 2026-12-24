//! Resonant Chord's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `resonance.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Resonance {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub origin_forward: f32,
    pub origin_side: f32,
    pub line_height: f32,
    pub establish_trips: f32,
    pub half_waves: f32,
    pub lock_spacing: f32,
    pub pockets: f32,
    pub chord_radius: f32,
    pub chord_radius_end: f32,
    pub chord_expand: f32,
    pub chord_span: f32,
    pub chord_lift: f32,
    pub chord_rings: f32,
    pub chord_spacing: f32,
    pub chord_ring_speed: f32,
    pub chord_ring_thickness: f32,
    pub chord_ring_sharp: f32,
    pub chord_reflect: f32,
    pub chord_standing: f32,
    pub chord_swell: f32,
    pub chord_opacity: f32,
    pub chord_glow: f32,
    pub chord_soft_fade: f32,
    pub chord_color_body: Vec3,
    pub chord_color_rim: Vec3,
    pub chord_color_edge: Vec3,
    pub chord_height: f32,
    pub chord_displace: f32,
    pub chord_noise_scale: f32,
    pub chord_noise_speed: f32,
    pub chord_turbulence: f32,
    pub chord_fill: f32,
    pub chord_rim: f32,
    pub chord_rim_power: f32,
    pub chord_seal: f32,
    pub chord_seal_width: f32,
    pub chord_edge: f32,
    pub chord_edge_width: f32,
    pub chord_cone_curve: f32,
    pub chord_dissolve: f32,
    pub chord_corona_reach: f32,
    pub chord_corona: f32,
    pub chord_corona_length: f32,
    pub chord_corona_scale: f32,
    pub chord_corona_warp: f32,
    pub chord_corona_speed: f32,
    pub chord_corona_sharp: f32,
    pub chord_granule: f32,
    pub chord_granule_scale: f32,
    pub chord_rim_width: f32,
    pub chord_color_corona: Vec3,
    pub pocket_width: f32,
    pub pocket_height: f32,
    pub pocket_radius: f32,
    pub pocket_window: f32,
    pub pocket_wave: f32,
    pub pocket_thickness: f32,
    pub pocket_compression: f32,
    pub pocket_rarefaction: f32,
    pub pocket_rings: f32,
    pub pocket_ring_gap: f32,
    pub pocket_ring_decay: f32,
    pub pocket_strength: f32,
    pub pocket_max_offset: f32,
    pub pocket_opacity: f32,
    pub pocket_depth_reject: f32,
    pub pocket_depth_fade: f32,
    pub pocket_perspective: f32,
    pub pocket_perspective_ref: f32,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_turbulence: f32,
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
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub strike_size: f32,
    pub strike_intensity: f32,
    pub strike_sparks: f32,
    pub strike_flash: f32,
    pub strike_shake: f32,
    pub shake_duration: f32,
    pub reflect_size: f32,
    pub reflect_intensity: f32,
    pub reflect_sparks: f32,
    pub reflect_shake: f32,
    pub rumble: f32,
    pub color_strike_a: Vec3,
    pub color_strike_b: Vec3,
    pub color_strike_c: Vec3,
    pub color_flash: Vec3,
}

impl SpellSettings for Resonance {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.origin_forward.read(t, "originForward");
        self.origin_side.read(t, "originSide");
        self.line_height.read(t, "lineHeight");
        self.establish_trips.read(t, "establishTrips");
        self.half_waves.read(t, "halfWaves");
        self.lock_spacing.read(t, "lockSpacing");
        self.pockets.read(t, "pockets");
        self.chord_radius.read(t, "chordRadius");
        self.chord_radius_end.read(t, "chordRadiusEnd");
        self.chord_expand.read(t, "chordExpand");
        self.chord_span.read(t, "chordSpan");
        self.chord_lift.read(t, "chordLift");
        self.chord_rings.read(t, "chordRings");
        self.chord_spacing.read(t, "chordSpacing");
        self.chord_ring_speed.read(t, "chordRingSpeed");
        self.chord_ring_thickness.read(t, "chordRingThickness");
        self.chord_ring_sharp.read(t, "chordRingSharp");
        self.chord_reflect.read(t, "chordReflect");
        self.chord_standing.read(t, "chordStanding");
        self.chord_swell.read(t, "chordSwell");
        self.chord_opacity.read(t, "chordOpacity");
        self.chord_glow.read(t, "chordGlow");
        self.chord_soft_fade.read(t, "chordSoftFade");
        self.chord_color_body.read(t, "chordColorBody");
        self.chord_color_rim.read(t, "chordColorRim");
        self.chord_color_edge.read(t, "chordColorEdge");
        self.chord_height.read(t, "chordHeight");
        self.chord_displace.read(t, "chordDisplace");
        self.chord_noise_scale.read(t, "chordNoiseScale");
        self.chord_noise_speed.read(t, "chordNoiseSpeed");
        self.chord_turbulence.read(t, "chordTurbulence");
        self.chord_fill.read(t, "chordFill");
        self.chord_rim.read(t, "chordRim");
        self.chord_rim_power.read(t, "chordRimPower");
        self.chord_seal.read(t, "chordSeal");
        self.chord_seal_width.read(t, "chordSealWidth");
        self.chord_edge.read(t, "chordEdge");
        self.chord_edge_width.read(t, "chordEdgeWidth");
        self.chord_cone_curve.read(t, "chordConeCurve");
        self.chord_dissolve.read(t, "chordDissolve");
        self.chord_corona_reach.read(t, "chordCoronaReach");
        self.chord_corona.read(t, "chordCorona");
        self.chord_corona_length.read(t, "chordCoronaLength");
        self.chord_corona_scale.read(t, "chordCoronaScale");
        self.chord_corona_warp.read(t, "chordCoronaWarp");
        self.chord_corona_speed.read(t, "chordCoronaSpeed");
        self.chord_corona_sharp.read(t, "chordCoronaSharp");
        self.chord_granule.read(t, "chordGranule");
        self.chord_granule_scale.read(t, "chordGranuleScale");
        self.chord_rim_width.read(t, "chordRimWidth");
        self.chord_color_corona.read(t, "chordColorCorona");
        self.pocket_width.read(t, "pocketWidth");
        self.pocket_height.read(t, "pocketHeight");
        self.pocket_radius.read(t, "pocketRadius");
        self.pocket_window.read(t, "pocketWindow");
        self.pocket_wave.read(t, "pocketWave");
        self.pocket_thickness.read(t, "pocketThickness");
        self.pocket_compression.read(t, "pocketCompression");
        self.pocket_rarefaction.read(t, "pocketRarefaction");
        self.pocket_rings.read(t, "pocketRings");
        self.pocket_ring_gap.read(t, "pocketRingGap");
        self.pocket_ring_decay.read(t, "pocketRingDecay");
        self.pocket_strength.read(t, "pocketStrength");
        self.pocket_max_offset.read(t, "pocketMaxOffset");
        self.pocket_opacity.read(t, "pocketOpacity");
        self.pocket_depth_reject.read(t, "pocketDepthReject");
        self.pocket_depth_fade.read(t, "pocketDepthFade");
        self.pocket_perspective.read(t, "pocketPerspective");
        self.pocket_perspective_ref.read(t, "pocketPerspectiveRef");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_turbulence.read(t, "dustTurbulence");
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
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_pulse.read(t, "lightPulse");
        self.strike_size.read(t, "strikeSize");
        self.strike_intensity.read(t, "strikeIntensity");
        self.strike_sparks.read(t, "strikeSparks");
        self.strike_flash.read(t, "strikeFlash");
        self.strike_shake.read(t, "strikeShake");
        self.shake_duration.read(t, "shakeDuration");
        self.reflect_size.read(t, "reflectSize");
        self.reflect_intensity.read(t, "reflectIntensity");
        self.reflect_sparks.read(t, "reflectSparks");
        self.reflect_shake.read(t, "reflectShake");
        self.rumble.read(t, "rumble");
        self.color_strike_a.read(t, "colorStrikeA");
        self.color_strike_b.read(t, "colorStrikeB");
        self.color_strike_c.read(t, "colorStrikeC");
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
