//! Sinkhole's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `sinkhole.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Sinkhole {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub zone_radius: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub crack_time: f32,
    pub drop_time: f32,
    pub lifetime: f32,
    pub sink_time: f32,
    pub depth: f32,
    pub wall_curve: f32,
    pub apron: f32,
    pub apron_fade: f32,
    pub lip: f32,
    pub rough: f32,
    pub rough_scale: f32,
    pub strata: f32,
    pub strata_scale: f32,
    pub throat: f32,
    pub calve: f32,
    pub calve_cells: f32,
    pub calve_drop: f32,
    pub spokes: f32,
    pub rings: f32,
    pub color_ground: Vec3,
    pub color_wall: Vec3,
    pub color_deep: Vec3,
    pub color_void: Vec3,
    pub color_lip: Vec3,
    pub ambient: f32,
    pub wrap: f32,
    pub specular: f32,
    pub gloss: f32,
    pub depth_tint: f32,
    pub grit: f32,
    pub grit_scale: f32,
    pub rim_light: f32,
    pub opacity: f32,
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
    pub field_parallax: f32,
    pub field_opacity: f32,
    pub color_field_base: Vec3,
    pub color_field_edge: Vec3,
    pub color_field_glow: Vec3,
    pub color_field_deep: Vec3,
    pub debris_count: f32,
    pub debris_radius: f32,
    pub debris_size_jitter: f32,
    pub debris_spin: f32,
    pub debris_flash: f32,
    pub debris_back: f32,
    pub debris_spread: f32,
    pub debris_launch_height: f32,
    pub debris_sink_spread: f32,
    pub debris_sink_depth: f32,
    pub debris_path_curve: f32,
    pub debris_flight_time: f32,
    pub debris_speed_jitter: f32,
    pub debris_lead: f32,
    pub debris_window: f32,
    pub debris_fill_bias: f32,
    pub debris_fill_scatter: f32,
    pub debris_hash_cell: f32,
    pub color_debris: Vec3,
    pub debris_roughness: f32,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_opacity: f32,
    pub dust_rise: f32,
    pub dust_turbulence: f32,
    pub blast_dust: f32,
    pub blast_speed: f32,
    pub blast_lift: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub pebble_rate: f32,
    pub pebble_size: f32,
    pub pebble_speed: f32,
    pub pebble_lifetime: f32,
    pub pebble_gravity: f32,
    pub pebble_band: f32,
    pub color_pebble_a: Vec3,
    pub color_pebble_b: Vec3,
    pub color_pebble_c: Vec3,
    pub color_pebble_d: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub shock_radius: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub settle_shake: f32,
    pub rumble: f32,
    pub impact_flash: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Sinkhole {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.zone_radius.read(t, "zoneRadius");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.crack_time.read(t, "crackTime");
        self.drop_time.read(t, "dropTime");
        self.lifetime.read(t, "lifetime");
        self.sink_time.read(t, "sinkTime");
        self.depth.read(t, "depth");
        self.wall_curve.read(t, "wallCurve");
        self.apron.read(t, "apron");
        self.apron_fade.read(t, "apronFade");
        self.lip.read(t, "lip");
        self.rough.read(t, "rough");
        self.rough_scale.read(t, "roughScale");
        self.strata.read(t, "strata");
        self.strata_scale.read(t, "strataScale");
        self.throat.read(t, "throat");
        self.calve.read(t, "calve");
        self.calve_cells.read(t, "calveCells");
        self.calve_drop.read(t, "calveDrop");
        self.spokes.read(t, "spokes");
        self.rings.read(t, "rings");
        self.color_ground.read(t, "colorGround");
        self.color_wall.read(t, "colorWall");
        self.color_deep.read(t, "colorDeep");
        self.color_void.read(t, "colorVoid");
        self.color_lip.read(t, "colorLip");
        self.ambient.read(t, "ambient");
        self.wrap.read(t, "wrap");
        self.specular.read(t, "specular");
        self.gloss.read(t, "gloss");
        self.depth_tint.read(t, "depthTint");
        self.grit.read(t, "grit");
        self.grit_scale.read(t, "gritScale");
        self.rim_light.read(t, "rimLight");
        self.opacity.read(t, "opacity");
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
        self.field_parallax.read(t, "fieldParallax");
        self.field_opacity.read(t, "fieldOpacity");
        self.color_field_base.read(t, "colorFieldBase");
        self.color_field_edge.read(t, "colorFieldEdge");
        self.color_field_glow.read(t, "colorFieldGlow");
        self.color_field_deep.read(t, "colorFieldDeep");
        self.debris_count.read(t, "debrisCount");
        self.debris_radius.read(t, "debrisRadius");
        self.debris_size_jitter.read(t, "debrisSizeJitter");
        self.debris_spin.read(t, "debrisSpin");
        self.debris_flash.read(t, "debrisFlash");
        self.debris_back.read(t, "debrisBack");
        self.debris_spread.read(t, "debrisSpread");
        self.debris_launch_height.read(t, "debrisLaunchHeight");
        self.debris_sink_spread.read(t, "debrisSinkSpread");
        self.debris_sink_depth.read(t, "debrisSinkDepth");
        self.debris_path_curve.read(t, "debrisPathCurve");
        self.debris_flight_time.read(t, "debrisFlightTime");
        self.debris_speed_jitter.read(t, "debrisSpeedJitter");
        self.debris_lead.read(t, "debrisLead");
        self.debris_window.read(t, "debrisWindow");
        self.debris_fill_bias.read(t, "debrisFillBias");
        self.debris_fill_scatter.read(t, "debrisFillScatter");
        self.debris_hash_cell.read(t, "debrisHashCell");
        self.color_debris.read(t, "colorDebris");
        self.debris_roughness.read(t, "debrisRoughness");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_rise.read(t, "dustRise");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.blast_dust.read(t, "blastDust");
        self.blast_speed.read(t, "blastSpeed");
        self.blast_lift.read(t, "blastLift");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.pebble_rate.read(t, "pebbleRate");
        self.pebble_size.read(t, "pebbleSize");
        self.pebble_speed.read(t, "pebbleSpeed");
        self.pebble_lifetime.read(t, "pebbleLifetime");
        self.pebble_gravity.read(t, "pebbleGravity");
        self.pebble_band.read(t, "pebbleBand");
        self.color_pebble_a.read(t, "colorPebbleA");
        self.color_pebble_b.read(t, "colorPebbleB");
        self.color_pebble_c.read(t, "colorPebbleC");
        self.color_pebble_d.read(t, "colorPebbleD");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.shock_radius.read(t, "shockRadius");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.settle_shake.read(t, "settleShake");
        self.rumble.read(t, "rumble");
        self.impact_flash.read(t, "impactFlash");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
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
