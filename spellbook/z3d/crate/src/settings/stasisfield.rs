//! Stasis Field's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `stasisfield.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Stasisfield {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hold_time: f32,
    pub release_time: f32,
    pub settle_time: f32,
    pub field_scale: f32,
    pub field_height: f32,
    pub field_core: f32,
    pub field_strength: f32,
    pub hold_rate: f32,
    pub arm_lag: f32,
    pub arm_curve: f32,
    pub glass_scale: f32,
    pub glass_squash: f32,
    pub glass_lift: f32,
    pub glass_strength: f32,
    pub glass_power: f32,
    pub glass_ripple: f32,
    pub glass_ripple_scale: f32,
    pub glass_ripple_speed: f32,
    pub glass_opacity: f32,
    pub glass_depth_reject: f32,
    pub glass_depth_fade: f32,
    pub glass_perspective: f32,
    pub glass_perspective_ref: f32,
    pub lattice_scale: f32,
    pub lattice_time: f32,
    pub lattice_height: f32,
    pub lattice_cell: f32,
    pub lattice_seam: f32,
    pub lattice_thickness: f32,
    pub lattice_lift: f32,
    pub lattice_depth: f32,
    pub lattice_sharp: f32,
    pub lattice_detail: f32,
    pub lattice_edge: f32,
    pub lattice_ragged: f32,
    pub lattice_ragged_scale: f32,
    pub lattice_warp: f32,
    pub lattice_relief: f32,
    pub lattice_normal_step: f32,
    pub lattice_ambient: f32,
    pub lattice_wrap: f32,
    pub lattice_specular: f32,
    pub lattice_gloss: f32,
    pub lattice_parallax: f32,
    pub lattice_speed: f32,
    pub lattice_emissive: f32,
    pub lattice_opacity: f32,
    pub lattice_depth_fade: f32,
    pub color_lattice_base: Vec3,
    pub color_lattice_edge: Vec3,
    pub color_lattice_glow: Vec3,
    pub color_lattice_deep: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub mote_glow: f32,
    pub mote_opacity: f32,
    pub rim_band: f32,
    pub snap_motes: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_rise: f32,
    pub dust_opacity: f32,
    pub snap_dust: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub snap_burst_size: f32,
    pub snap_burst_intensity: f32,
    pub snap_flash: f32,
    pub snap_shake: f32,
    pub shake_duration: f32,
    pub snap_ring_radius: f32,
    pub snap_ring_intensity: f32,
    pub color_snap_a: Vec3,
    pub color_snap_b: Vec3,
    pub color_snap_c: Vec3,
    pub color_snap_flash: Vec3,
    pub color_ring_a: Vec3,
    pub color_ring_b: Vec3,
    pub release_burst_size: f32,
    pub release_burst_intensity: f32,
    pub release_flash: f32,
    pub release_shake: f32,
    pub color_release_a: Vec3,
    pub color_release_b: Vec3,
    pub color_release_c: Vec3,
    pub color_release_flash: Vec3,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub rumble: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Stasisfield {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hold_time.read(t, "holdTime");
        self.release_time.read(t, "releaseTime");
        self.settle_time.read(t, "settleTime");
        self.field_scale.read(t, "fieldScale");
        self.field_height.read(t, "fieldHeight");
        self.field_core.read(t, "fieldCore");
        self.field_strength.read(t, "fieldStrength");
        self.hold_rate.read(t, "holdRate");
        self.arm_lag.read(t, "armLag");
        self.arm_curve.read(t, "armCurve");
        self.glass_scale.read(t, "glassScale");
        self.glass_squash.read(t, "glassSquash");
        self.glass_lift.read(t, "glassLift");
        self.glass_strength.read(t, "glassStrength");
        self.glass_power.read(t, "glassPower");
        self.glass_ripple.read(t, "glassRipple");
        self.glass_ripple_scale.read(t, "glassRippleScale");
        self.glass_ripple_speed.read(t, "glassRippleSpeed");
        self.glass_opacity.read(t, "glassOpacity");
        self.glass_depth_reject.read(t, "glassDepthReject");
        self.glass_depth_fade.read(t, "glassDepthFade");
        self.glass_perspective.read(t, "glassPerspective");
        self.glass_perspective_ref.read(t, "glassPerspectiveRef");
        self.lattice_scale.read(t, "latticeScale");
        self.lattice_time.read(t, "latticeTime");
        self.lattice_height.read(t, "latticeHeight");
        self.lattice_cell.read(t, "latticeCell");
        self.lattice_seam.read(t, "latticeSeam");
        self.lattice_thickness.read(t, "latticeThickness");
        self.lattice_lift.read(t, "latticeLift");
        self.lattice_depth.read(t, "latticeDepth");
        self.lattice_sharp.read(t, "latticeSharp");
        self.lattice_detail.read(t, "latticeDetail");
        self.lattice_edge.read(t, "latticeEdge");
        self.lattice_ragged.read(t, "latticeRagged");
        self.lattice_ragged_scale.read(t, "latticeRaggedScale");
        self.lattice_warp.read(t, "latticeWarp");
        self.lattice_relief.read(t, "latticeRelief");
        self.lattice_normal_step.read(t, "latticeNormalStep");
        self.lattice_ambient.read(t, "latticeAmbient");
        self.lattice_wrap.read(t, "latticeWrap");
        self.lattice_specular.read(t, "latticeSpecular");
        self.lattice_gloss.read(t, "latticeGloss");
        self.lattice_parallax.read(t, "latticeParallax");
        self.lattice_speed.read(t, "latticeSpeed");
        self.lattice_emissive.read(t, "latticeEmissive");
        self.lattice_opacity.read(t, "latticeOpacity");
        self.lattice_depth_fade.read(t, "latticeDepthFade");
        self.color_lattice_base.read(t, "colorLatticeBase");
        self.color_lattice_edge.read(t, "colorLatticeEdge");
        self.color_lattice_glow.read(t, "colorLatticeGlow");
        self.color_lattice_deep.read(t, "colorLatticeDeep");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.mote_glow.read(t, "moteGlow");
        self.mote_opacity.read(t, "moteOpacity");
        self.rim_band.read(t, "rimBand");
        self.snap_motes.read(t, "snapMotes");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_rise.read(t, "dustRise");
        self.dust_opacity.read(t, "dustOpacity");
        self.snap_dust.read(t, "snapDust");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.snap_burst_size.read(t, "snapBurstSize");
        self.snap_burst_intensity.read(t, "snapBurstIntensity");
        self.snap_flash.read(t, "snapFlash");
        self.snap_shake.read(t, "snapShake");
        self.shake_duration.read(t, "shakeDuration");
        self.snap_ring_radius.read(t, "snapRingRadius");
        self.snap_ring_intensity.read(t, "snapRingIntensity");
        self.color_snap_a.read(t, "colorSnapA");
        self.color_snap_b.read(t, "colorSnapB");
        self.color_snap_c.read(t, "colorSnapC");
        self.color_snap_flash.read(t, "colorSnapFlash");
        self.color_ring_a.read(t, "colorRingA");
        self.color_ring_b.read(t, "colorRingB");
        self.release_burst_size.read(t, "releaseBurstSize");
        self.release_burst_intensity.read(t, "releaseBurstIntensity");
        self.release_flash.read(t, "releaseFlash");
        self.release_shake.read(t, "releaseShake");
        self.color_release_a.read(t, "colorReleaseA");
        self.color_release_b.read(t, "colorReleaseB");
        self.color_release_c.read(t, "colorReleaseC");
        self.color_release_flash.read(t, "colorReleaseFlash");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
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
