//! Spellbreak's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `spellbreak.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Spellbreak {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub seal_time: f32,
    pub hold_time: f32,
    pub ring_time: f32,
    pub fade_time: f32,
    pub field_span: f32,
    pub field_lift: f32,
    pub field_edge: f32,
    pub warn_span: f32,
    pub warn_drain: f32,
    pub warn_dim: f32,
    pub drain: f32,
    pub dim: f32,
    pub fracture: f32,
    pub fracture_bite: f32,
    pub fracture_fall: f32,
    pub shard_pixels: f32,
    pub release_curve: f32,
    pub dome_start: f32,
    pub dome_span: f32,
    pub glass_expand: f32,
    pub glass_height: f32,
    pub glass_lift: f32,
    pub glass_displace: f32,
    pub glass_noise_scale: f32,
    pub glass_noise_speed: f32,
    pub glass_turbulence: f32,
    pub glass_fill: f32,
    pub glass_rim: f32,
    pub glass_rim_power: f32,
    pub glass_seal: f32,
    pub glass_seal_width: f32,
    pub glass_dissolve: f32,
    pub glass_opacity: f32,
    pub glass_glow: f32,
    pub glass_soft_fade: f32,
    pub glass_color_body: Vec3,
    pub glass_color_rim: Vec3,
    pub glass_color_edge: Vec3,
    pub glass_span: f32,
    pub glass_edge: f32,
    pub glass_edge_width: f32,
    pub glass_cone_curve: f32,
    pub glass_rings: f32,
    pub glass_spacing: f32,
    pub glass_ring_speed: f32,
    pub glass_ring_thickness: f32,
    pub glass_ring_sharp: f32,
    pub glass_reflect: f32,
    pub glass_standing: f32,
    pub glass_swell: f32,
    pub glass_corona_reach: f32,
    pub glass_corona: f32,
    pub glass_corona_length: f32,
    pub glass_corona_scale: f32,
    pub glass_corona_warp: f32,
    pub glass_corona_speed: f32,
    pub glass_corona_sharp: f32,
    pub glass_granule: f32,
    pub glass_granule_scale: f32,
    pub glass_rim_width: f32,
    pub glass_color_corona: Vec3,
    pub pane_count: f32,
    pub pane_sides: f32,
    pub pane_thickness: f32,
    pub pane_ragged: f32,
    pub pane_spawn_span: f32,
    pub pane_spawn_height: f32,
    pub pane_spawn_radius: f32,
    pub pane_size: f32,
    pub pane_size_jitter: f32,
    pub pane_speed: f32,
    pub pane_speed_jitter: f32,
    pub pane_spread: f32,
    pub pane_up: f32,
    pub pane_gravity: f32,
    pub pane_drag: f32,
    pub pane_spin: f32,
    pub pane_spin_jitter: f32,
    pub pane_lifetime: f32,
    pub pane_shrink: f32,
    pub pane_shrink_power: f32,
    pub pane_floor_spin: f32,
    pub pane_opacity: f32,
    pub pane_glow: f32,
    pub pane_rim: f32,
    pub pane_rim_power: f32,
    pub pane_shade: f32,
    pub pane_ambient: f32,
    pub pane_fade_start: f32,
    pub pane_soft: f32,
    pub pane_scene_mix: f32,
    pub pane_refract: f32,
    pub pane_saturation: f32,
    pub color_pane_a: Vec3,
    pub color_pane_b: Vec3,
    pub color_pane_edge: Vec3,
    pub color_pane_scene: Vec3,
    pub push_span: f32,
    pub push_lift: f32,
    pub push_strength: f32,
    pub push_window: f32,
    pub push_max_offset: f32,
    pub push_thickness: f32,
    pub push_compression: f32,
    pub push_rarefaction: f32,
    pub push_rings: f32,
    pub push_ring_gap: f32,
    pub push_ring_decay: f32,
    pub push_depth_fade: f32,
    pub push_opacity: f32,
    pub glint_rate: f32,
    pub glint_break: f32,
    pub glint_size: f32,
    pub glint_speed: f32,
    pub glint_lifetime: f32,
    pub glint_gravity: f32,
    pub glint_stretch: f32,
    pub color_glint_a: Vec3,
    pub color_glint_b: Vec3,
    pub color_glint_c: Vec3,
    pub color_glint_d: Vec3,
    pub dust_rate: f32,
    pub dust_break: f32,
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
    pub grit_break: f32,
    pub grit_size: f32,
    pub grit_speed: f32,
    pub grit_lifetime: f32,
    pub grit_gravity: f32,
    pub color_grit_a: Vec3,
    pub color_grit_b: Vec3,
    pub color_grit_c: Vec3,
    pub color_grit_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_pulse: f32,
    pub light_pulse_speed: f32,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub shock_span: f32,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub break_flash: f32,
    pub color_flash: Vec3,
    pub break_shake: f32,
    pub shake_duration: f32,
    pub rumble: f32,
}

impl SpellSettings for Spellbreak {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.seal_time.read(t, "sealTime");
        self.hold_time.read(t, "holdTime");
        self.ring_time.read(t, "ringTime");
        self.fade_time.read(t, "fadeTime");
        self.field_span.read(t, "fieldSpan");
        self.field_lift.read(t, "fieldLift");
        self.field_edge.read(t, "fieldEdge");
        self.warn_span.read(t, "warnSpan");
        self.warn_drain.read(t, "warnDrain");
        self.warn_dim.read(t, "warnDim");
        self.drain.read(t, "drain");
        self.dim.read(t, "dim");
        self.fracture.read(t, "fracture");
        self.fracture_bite.read(t, "fractureBite");
        self.fracture_fall.read(t, "fractureFall");
        self.shard_pixels.read(t, "shardPixels");
        self.release_curve.read(t, "releaseCurve");
        self.dome_start.read(t, "domeStart");
        self.dome_span.read(t, "domeSpan");
        self.glass_expand.read(t, "glassExpand");
        self.glass_height.read(t, "glassHeight");
        self.glass_lift.read(t, "glassLift");
        self.glass_displace.read(t, "glassDisplace");
        self.glass_noise_scale.read(t, "glassNoiseScale");
        self.glass_noise_speed.read(t, "glassNoiseSpeed");
        self.glass_turbulence.read(t, "glassTurbulence");
        self.glass_fill.read(t, "glassFill");
        self.glass_rim.read(t, "glassRim");
        self.glass_rim_power.read(t, "glassRimPower");
        self.glass_seal.read(t, "glassSeal");
        self.glass_seal_width.read(t, "glassSealWidth");
        self.glass_dissolve.read(t, "glassDissolve");
        self.glass_opacity.read(t, "glassOpacity");
        self.glass_glow.read(t, "glassGlow");
        self.glass_soft_fade.read(t, "glassSoftFade");
        self.glass_color_body.read(t, "glassColorBody");
        self.glass_color_rim.read(t, "glassColorRim");
        self.glass_color_edge.read(t, "glassColorEdge");
        self.glass_span.read(t, "glassSpan");
        self.glass_edge.read(t, "glassEdge");
        self.glass_edge_width.read(t, "glassEdgeWidth");
        self.glass_cone_curve.read(t, "glassConeCurve");
        self.glass_rings.read(t, "glassRings");
        self.glass_spacing.read(t, "glassSpacing");
        self.glass_ring_speed.read(t, "glassRingSpeed");
        self.glass_ring_thickness.read(t, "glassRingThickness");
        self.glass_ring_sharp.read(t, "glassRingSharp");
        self.glass_reflect.read(t, "glassReflect");
        self.glass_standing.read(t, "glassStanding");
        self.glass_swell.read(t, "glassSwell");
        self.glass_corona_reach.read(t, "glassCoronaReach");
        self.glass_corona.read(t, "glassCorona");
        self.glass_corona_length.read(t, "glassCoronaLength");
        self.glass_corona_scale.read(t, "glassCoronaScale");
        self.glass_corona_warp.read(t, "glassCoronaWarp");
        self.glass_corona_speed.read(t, "glassCoronaSpeed");
        self.glass_corona_sharp.read(t, "glassCoronaSharp");
        self.glass_granule.read(t, "glassGranule");
        self.glass_granule_scale.read(t, "glassGranuleScale");
        self.glass_rim_width.read(t, "glassRimWidth");
        self.glass_color_corona.read(t, "glassColorCorona");
        self.pane_count.read(t, "paneCount");
        self.pane_sides.read(t, "paneSides");
        self.pane_thickness.read(t, "paneThickness");
        self.pane_ragged.read(t, "paneRagged");
        self.pane_spawn_span.read(t, "paneSpawnSpan");
        self.pane_spawn_height.read(t, "paneSpawnHeight");
        self.pane_spawn_radius.read(t, "paneSpawnRadius");
        self.pane_size.read(t, "paneSize");
        self.pane_size_jitter.read(t, "paneSizeJitter");
        self.pane_speed.read(t, "paneSpeed");
        self.pane_speed_jitter.read(t, "paneSpeedJitter");
        self.pane_spread.read(t, "paneSpread");
        self.pane_up.read(t, "paneUp");
        self.pane_gravity.read(t, "paneGravity");
        self.pane_drag.read(t, "paneDrag");
        self.pane_spin.read(t, "paneSpin");
        self.pane_spin_jitter.read(t, "paneSpinJitter");
        self.pane_lifetime.read(t, "paneLifetime");
        self.pane_shrink.read(t, "paneShrink");
        self.pane_shrink_power.read(t, "paneShrinkPower");
        self.pane_floor_spin.read(t, "paneFloorSpin");
        self.pane_opacity.read(t, "paneOpacity");
        self.pane_glow.read(t, "paneGlow");
        self.pane_rim.read(t, "paneRim");
        self.pane_rim_power.read(t, "paneRimPower");
        self.pane_shade.read(t, "paneShade");
        self.pane_ambient.read(t, "paneAmbient");
        self.pane_fade_start.read(t, "paneFadeStart");
        self.pane_soft.read(t, "paneSoft");
        self.pane_scene_mix.read(t, "paneSceneMix");
        self.pane_refract.read(t, "paneRefract");
        self.pane_saturation.read(t, "paneSaturation");
        self.color_pane_a.read(t, "colorPaneA");
        self.color_pane_b.read(t, "colorPaneB");
        self.color_pane_edge.read(t, "colorPaneEdge");
        self.color_pane_scene.read(t, "colorPaneScene");
        self.push_span.read(t, "pushSpan");
        self.push_lift.read(t, "pushLift");
        self.push_strength.read(t, "pushStrength");
        self.push_window.read(t, "pushWindow");
        self.push_max_offset.read(t, "pushMaxOffset");
        self.push_thickness.read(t, "pushThickness");
        self.push_compression.read(t, "pushCompression");
        self.push_rarefaction.read(t, "pushRarefaction");
        self.push_rings.read(t, "pushRings");
        self.push_ring_gap.read(t, "pushRingGap");
        self.push_ring_decay.read(t, "pushRingDecay");
        self.push_depth_fade.read(t, "pushDepthFade");
        self.push_opacity.read(t, "pushOpacity");
        self.glint_rate.read(t, "glintRate");
        self.glint_break.read(t, "glintBreak");
        self.glint_size.read(t, "glintSize");
        self.glint_speed.read(t, "glintSpeed");
        self.glint_lifetime.read(t, "glintLifetime");
        self.glint_gravity.read(t, "glintGravity");
        self.glint_stretch.read(t, "glintStretch");
        self.color_glint_a.read(t, "colorGlintA");
        self.color_glint_b.read(t, "colorGlintB");
        self.color_glint_c.read(t, "colorGlintC");
        self.color_glint_d.read(t, "colorGlintD");
        self.dust_rate.read(t, "dustRate");
        self.dust_break.read(t, "dustBreak");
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
        self.grit_break.read(t, "gritBreak");
        self.grit_size.read(t, "gritSize");
        self.grit_speed.read(t, "gritSpeed");
        self.grit_lifetime.read(t, "gritLifetime");
        self.grit_gravity.read(t, "gritGravity");
        self.color_grit_a.read(t, "colorGritA");
        self.color_grit_b.read(t, "colorGritB");
        self.color_grit_c.read(t, "colorGritC");
        self.color_grit_d.read(t, "colorGritD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_speed.read(t, "lightPulseSpeed");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.shock_span.read(t, "shockSpan");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.break_flash.read(t, "breakFlash");
        self.color_flash.read(t, "colorFlash");
        self.break_shake.read(t, "breakShake");
        self.shake_duration.read(t, "shakeDuration");
        self.rumble.read(t, "rumble");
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
