//! Afterimage's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `afterimage.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Afterimage {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub snaps: f32,
    pub snap_gap: f32,
    pub flight_curve: f32,
    pub lift_near: f32,
    pub lift: f32,
    pub arc: f32,
    pub sway: f32,
    pub sway_waves: f32,
    pub fins: f32,
    pub splay: f32,
    pub fin_gap: f32,
    pub roll: f32,
    pub roll_speed: f32,
    pub hold_spin: f32,
    pub length_near: f32,
    pub blade_length: f32,
    pub radius_near: f32,
    pub blade_radius: f32,
    pub flatten: f32,
    pub open_curve: f32,
    pub hold_life: f32,
    pub hold_shrink: f32,
    pub hold_sink: f32,
    pub hold_dim: f32,
    pub erode: f32,
    pub erode_scale: f32,
    pub erode_edge: f32,
    pub edge_glow: f32,
    pub color_live: Vec3,
    pub color_held: Vec3,
    pub color_rim: Vec3,
    pub color_core: Vec3,
    pub rim: f32,
    pub rim_power: f32,
    pub core: f32,
    pub band_scale: f32,
    pub band_speed: f32,
    pub band_glow: f32,
    pub glow: f32,
    pub opacity: f32,
    pub soft_fade: f32,
    pub hold_radius: f32,
    pub hold_core: f32,
    pub hold_strength: f32,
    pub hold_rate: f32,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub mote_spread: f32,
    pub mote_opacity: f32,
    pub mote_glow: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub shear_per_snap: f32,
    pub shear_size: f32,
    pub shear_speed: f32,
    pub shear_lifetime: f32,
    pub shear_gravity: f32,
    pub shear_stretch: f32,
    pub shear_spread: f32,
    pub shear_glow: f32,
    pub color_shear_a: Vec3,
    pub color_shear_b: Vec3,
    pub color_shear_c: Vec3,
    pub color_shear_d: Vec3,
    pub snap_ring_radius: f32,
    pub snap_ring_life: f32,
    pub snap_ring_width: f32,
    pub snap_ring_intensity: f32,
    pub snap_punch: f32,
    pub color_snap_ring_a: Vec3,
    pub color_snap_ring_b: Vec3,
    pub arrival_size: f32,
    pub arrival_intensity: f32,
    pub arrival_shear: f32,
    pub arrival_shake: f32,
    pub shake_duration: f32,
    pub arrival_flash: f32,
    pub rumble: f32,
    pub color_arrival_a: Vec3,
    pub color_arrival_b: Vec3,
    pub color_arrival_c: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_steps: f32,
    pub light_stagger: f32,
}

impl SpellSettings for Afterimage {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.snaps.read(t, "snaps");
        self.snap_gap.read(t, "snapGap");
        self.flight_curve.read(t, "flightCurve");
        self.lift_near.read(t, "liftNear");
        self.lift.read(t, "lift");
        self.arc.read(t, "arc");
        self.sway.read(t, "sway");
        self.sway_waves.read(t, "swayWaves");
        self.fins.read(t, "fins");
        self.splay.read(t, "splay");
        self.fin_gap.read(t, "finGap");
        self.roll.read(t, "roll");
        self.roll_speed.read(t, "rollSpeed");
        self.hold_spin.read(t, "holdSpin");
        self.length_near.read(t, "lengthNear");
        self.blade_length.read(t, "bladeLength");
        self.radius_near.read(t, "radiusNear");
        self.blade_radius.read(t, "bladeRadius");
        self.flatten.read(t, "flatten");
        self.open_curve.read(t, "openCurve");
        self.hold_life.read(t, "holdLife");
        self.hold_shrink.read(t, "holdShrink");
        self.hold_sink.read(t, "holdSink");
        self.hold_dim.read(t, "holdDim");
        self.erode.read(t, "erode");
        self.erode_scale.read(t, "erodeScale");
        self.erode_edge.read(t, "erodeEdge");
        self.edge_glow.read(t, "edgeGlow");
        self.color_live.read(t, "colorLive");
        self.color_held.read(t, "colorHeld");
        self.color_rim.read(t, "colorRim");
        self.color_core.read(t, "colorCore");
        self.rim.read(t, "rim");
        self.rim_power.read(t, "rimPower");
        self.core.read(t, "core");
        self.band_scale.read(t, "bandScale");
        self.band_speed.read(t, "bandSpeed");
        self.band_glow.read(t, "bandGlow");
        self.glow.read(t, "glow");
        self.opacity.read(t, "opacity");
        self.soft_fade.read(t, "softFade");
        self.hold_radius.read(t, "holdRadius");
        self.hold_core.read(t, "holdCore");
        self.hold_strength.read(t, "holdStrength");
        self.hold_rate.read(t, "holdRate");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_spread.read(t, "moteSpread");
        self.mote_opacity.read(t, "moteOpacity");
        self.mote_glow.read(t, "moteGlow");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.shear_per_snap.read(t, "shearPerSnap");
        self.shear_size.read(t, "shearSize");
        self.shear_speed.read(t, "shearSpeed");
        self.shear_lifetime.read(t, "shearLifetime");
        self.shear_gravity.read(t, "shearGravity");
        self.shear_stretch.read(t, "shearStretch");
        self.shear_spread.read(t, "shearSpread");
        self.shear_glow.read(t, "shearGlow");
        self.color_shear_a.read(t, "colorShearA");
        self.color_shear_b.read(t, "colorShearB");
        self.color_shear_c.read(t, "colorShearC");
        self.color_shear_d.read(t, "colorShearD");
        self.snap_ring_radius.read(t, "snapRingRadius");
        self.snap_ring_life.read(t, "snapRingLife");
        self.snap_ring_width.read(t, "snapRingWidth");
        self.snap_ring_intensity.read(t, "snapRingIntensity");
        self.snap_punch.read(t, "snapPunch");
        self.color_snap_ring_a.read(t, "colorSnapRingA");
        self.color_snap_ring_b.read(t, "colorSnapRingB");
        self.arrival_size.read(t, "arrivalSize");
        self.arrival_intensity.read(t, "arrivalIntensity");
        self.arrival_shear.read(t, "arrivalShear");
        self.arrival_shake.read(t, "arrivalShake");
        self.shake_duration.read(t, "shakeDuration");
        self.arrival_flash.read(t, "arrivalFlash");
        self.rumble.read(t, "rumble");
        self.color_arrival_a.read(t, "colorArrivalA");
        self.color_arrival_b.read(t, "colorArrivalB");
        self.color_arrival_c.read(t, "colorArrivalC");
        self.color_flash.read(t, "colorFlash");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_steps.read(t, "lightSteps");
        self.light_stagger.read(t, "lightStagger");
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
