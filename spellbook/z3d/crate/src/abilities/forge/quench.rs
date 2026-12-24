//! Quench: white-hot billets and offcuts drop into a bath at the end of the cast line; the vapour
//! blanket holds, collapses, and the steam comes off all at once (the reference's `QuenchAbility`).
//!
//! Each part cools on a three-stage curve (film boiling, nucleate boiling, convection), slowed by
//! its size. The heat the parts shed together drives the steam, the boil and the light. Every
//! part's temperature is worked out in closed form from the time since the plunge.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::hull_block;
use crate::math::{ease, hash11, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Quench as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::hard_surface::{BoltShape, BrushMode, HardAxis, HardMesh, HardMeshOptions, HardShape, HardSurfaceMaterial, HardSurfaceParams, PlateShape, ShapeCache, blackbody_color};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

const MAX_PLATES: usize = 8;
const MAX_BOLTS: usize = 16;
const MAX_PARTS: usize = MAX_PLATES + MAX_BOLTS;

/// A part's temperature (kelvin) and how fast it is shedding heat (kelvin a second).
#[derive(Clone, Copy, Default)]
struct Cool {
    kelvin: f32,
    flux: f32,
}

/// The reference's `coolingCurve`: film boiling while the vapour blanket holds, nucleate boiling
/// once it collapses, then convection. `scale` stretches every time constant (bigger parts cool
/// slower).
fn cooling_curve(s: &Settings, elapsed: f32, scale: f32) -> Cool {
    let bath = s.temp_bath;
    let start = s.temp_start.max(bath + 1.0);
    let film = s.film_time.max(0.0) * scale;
    let film_tau = s.film_tau.max(0.02) * scale;
    let boil_tau = s.boil_tau.max(0.02) * scale;
    let conv_tau = s.convect_tau.max(0.02) * scale;
    let boil_end = s.boil_end.max(bath + 1.0).min(start);
    let t = elapsed.max(0.0);
    if t <= film {
        let kelvin = bath + (start - bath) * (-t / film_tau).exp();
        return Cool { kelvin, flux: (kelvin - bath) / film_tau };
    }
    let at_collapse = bath + (start - bath) * (-film / film_tau).exp();
    if at_collapse > boil_end {
        let boil_for = boil_tau * ((at_collapse - bath) / (boil_end - bath)).ln();
        if t <= film + boil_for {
            let kelvin = bath + (at_collapse - bath) * (-(t - film) / boil_tau).exp();
            return Cool { kelvin, flux: (kelvin - bath) / boil_tau };
        }
        let kelvin = bath + (boil_end - bath) * (-(t - film - boil_for) / conv_tau).exp();
        return Cool { kelvin, flux: (kelvin - bath) / conv_tau };
    }
    let kelvin = bath + (at_collapse - bath) * (-(t - film) / conv_tau).exp();
    Cool { kelvin, flux: (kelvin - bath) / conv_tau }
}

fn plate_count(s: &Settings) -> usize {
    (s.plate_count.round().max(0.0) as usize).min(MAX_PLATES)
}

fn bolt_count(s: &Settings) -> usize {
    (s.bolt_count.round().max(0.0) as usize).min(MAX_BOLTS)
}

fn centre_point(c: &CastCtx) -> Vec3 {
    c.point_at(1.0)
}

/// A part's glow, 0..1, from its temperature.
fn heat_of(s: &Settings, kelvin: f32) -> f32 {
    let cold = s.heat_cold;
    let hot = s.heat_hot.max(cold + 1.0);
    saturate((kelvin - cold) / (hot - cold))
}

fn plate_shape(s: &Settings) -> PlateShape {
    PlateShape {
        width: s.plate_width,
        depth: s.plate_depth,
        thickness: s.plate_thickness,
        corner: s.plate_corner,
        bevel: s.plate_bevel,
        bolts: s.plate_bolts.round(),
        bolt_radius: s.plate_bolt_radius,
        bolt_inset: s.plate_bolt_inset,
        counter_sink: s.plate_counter_sink,
        counter_depth: s.plate_counter_depth,
        crease_angle: s.plate_crease,
        axis: HardAxis::Y,
        ..default()
    }
}

fn bolt_shape(s: &Settings) -> BoltShape {
    BoltShape {
        length: s.bolt_length,
        head_height: s.bolt_head_height,
        head_chamfer: s.bolt_head_chamfer,
        washer: s.bolt_washer,
        washer_radius: s.bolt_washer_radius,
        shank_radius: s.bolt_shank_radius,
        thread_turns: s.bolt_thread_turns.round(),
        thread_depth: s.bolt_thread_depth,
        thread_from: s.bolt_thread_from,
        tip_taper: s.bolt_tip_taper,
        crease_angle: s.bolt_crease,
        axis: HardAxis::X,
        ..default()
    }
}

pub struct Quench {
    metal: HardSurfaceMaterial,
    cache: ShapeCache,
    /// The billets (plates) and the offcuts (bolts).
    plates: HardMesh,
    bolts: HardMesh,
    steam_hull: VolumeHull,
    /// The water the parts go into.
    bath: GroundField,
    steam: ParticleId,
    sparks: ParticleId,
    drops: ParticleId,
    steam_emitter: RateEmitter,
    spark_emitter: RateEmitter,
    drop_emitter: RateEmitter,
    /// Rolls per part, plates first (`MAX_PLATES` of them), then bolts.
    size_roll: [f32; MAX_PARTS],
    radius_roll: [f32; MAX_PARTS],
    angle_roll: [f32; MAX_PARTS],
    yaw_roll: [f32; MAX_PARTS],
    tilt_roll: [f32; MAX_PARTS],
    kelvin: [f32; MAX_PARTS],
    part_power: [f32; MAX_PARTS],
    power_total: f32,
    seed: f32,
    plunged: bool,
    plunge_age: f32,
    /// How hard the bath is boiling, 0..1.
    boil: f32,
    /// The biggest part's temperature: it colours and drives the light.
    hero_kelvin: f32,
    fade: f32,
    live: usize,
    /// The light's strength from the hero's temperature, kept for `light_shimmer`.
    light_emit: f32,
}

impl Quench {
    fn size_of(&self, s: &Settings, index: usize) -> f32 {
        let plate = index < MAX_PLATES;
        let base = if plate { s.plate_size } else { s.bolt_size };
        let jitter = saturate(if plate { s.plate_size_jitter } else { s.bolt_size_jitter });
        (base * (1.0 - jitter * self.size_roll[index])).max(0.02)
    }

    /// Where part `index` is: scattered over the zone, dropping from the entry height to its rest
    /// depth as `drop` runs 0..1.
    fn place_of(&self, s: &Settings, c: &CastCtx, index: usize, drop: f32) -> Vec3 {
        let radius = s.zone_radius.max(0.2) * saturate(s.scatter);
        let r = radius * self.radius_roll[index].sqrt();
        let a = self.angle_roll[index] * TAU;
        let centre = centre_point(c);
        Vec3::new(centre.x + a.cos() * r, lerp(s.entry_height, s.rest_depth, ease::in_quad(saturate(drop))), centre.z + a.sin() * r)
    }

    fn resolve_cooling(&mut self, s: &Settings, c: &CastCtx) {
        let elapsed = if self.plunged { (c.age - self.plunge_age).max(0.0) } else { 0.0 };
        let reference = s.steam_ref.max(1.0);
        let mass_ref = s.mass_ref.max(0.02);
        let exponent = s.mass_exponent.max(0.0);
        let mut power = 0.0;
        let mut hero = s.temp_bath;
        let mut hero_size = -1.0;
        for (first, count) in [(0, plate_count(s)), (MAX_PLATES, bolt_count(s))] {
            for index in first..first + count {
                let size = self.size_of(s, index).max(0.02);
                let ratio = size / mass_ref;
                let cool = cooling_curve(s, elapsed, ratio.powf(exponent));
                self.kelvin[index] = cool.kelvin;
                // What it sheds goes with its volume.
                let share = ratio * ratio * ratio * cool.flux;
                self.part_power[index] = share;
                power += share;
                if size > hero_size {
                    hero_size = size;
                    hero = cool.kelvin;
                }
            }
        }
        self.power_total = power;
        self.boil = saturate(power / reference);
        self.hero_kelvin = if self.plunged { hero } else { s.temp_bath.max(s.temp_start) };
        let emit = (self.hero_kelvin.max(1.0) / s.heat_ref.max(1.0)).powf(s.heat_exponent.max(0.1));
        self.light_emit = emit.min(s.light_ceiling.max(0.01));
    }

    fn sync_parts(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, drop: f32) {
        let plate_geometry = self.cache.get(0, &HardShape::Plate(plate_shape(s)));
        self.plates.set_geometry(&plate_geometry);
        let bolt_geometry = self.cache.get(1, &HardShape::Bolt(bolt_shape(s)));
        self.bolts.set_geometry(&bolt_geometry);
        let plates = plate_count(s);
        let bolts = bolt_count(s);
        // They tumble on the way down and settle level as they land.
        let tumble = 1.0 - saturate(drop);
        self.write_instances(s, c, true, plates, drop, tumble);
        self.write_instances(s, c, false, bolts, drop, tumble);
        self.live = plates + bolts;
        self.plates.update(fx, &self.metal);
        self.bolts.update(fx, &self.metal);
    }

    fn write_instances(&mut self, s: &Settings, c: &CastCtx, plates: bool, count: usize, drop: f32, tumble: f32) {
        let first = if plates { 0 } else { MAX_PLATES };
        for n in 0..count {
            let index = first + n;
            let size = self.size_of(s, index);
            let translation = self.place_of(s, c, index, drop);
            let tilt = self.tilt_roll[index];
            let yaw = self.yaw_roll[index];
            let rotation = Quat::from_euler(
                EulerRot::XYZ,
                (tilt * 2.0 - 1.0) * s.entry_tilt * tumble + (tilt - 0.5) * s.plate_lean,
                yaw * TAU,
                (yaw * 2.0 - 1.0) * s.entry_tilt * tumble + (yaw - 0.5) * s.plate_lean,
            );
            let heat = heat_of(s, self.kelvin[index]);
            let mesh = if plates { &mut self.plates } else { &mut self.bolts };
            mesh.set_matrix_at(n, Transform { translation, rotation, scale: Vec3::splat(size) });
            mesh.set_heat_at(n, heat);
        }
        let mesh = if plates { &mut self.plates } else { &mut self.bolts };
        mesh.count = count;
        mesh.visible = count > 0;
    }

    fn sync_metal(&mut self, s: &Settings, g: &SpellbookSettings) {
        self.metal.sync(&HardSurfaceParams {
            color_metal: s.color_metal,
            color_deep: s.color_deep,
            color_scale: s.color_scale,
            color_polish: s.color_polish,
            color_spec: s.color_spec,
            roughness: s.roughness,
            metalness: s.metalness,
            env_intensity: s.env_intensity,
            brush: BrushMode::from_index(s.brush),
            brush_axis_x: 0.0,
            brush_axis_y: 1.0,
            brush_axis_z: 0.0,
            anisotropy: s.anisotropy,
            specular: s.specular,
            grain: s.grain,
            grain_scale: s.grain_scale,
            grain_stretch: s.grain_stretch,
            scale: s.scale,
            scale_scale: s.scale_scale,
            scale_sharp: s.scale_sharp,
            pit: s.pit,
            pit_scale: s.pit_scale,
            wear: s.wear,
            wear_grain: s.wear_grain,
            // Each part carries its own heat.
            heat: 0.0,
            heat_cold: s.heat_cold,
            heat_hot: s.heat_hot,
            heat_ref: s.heat_ref,
            heat_exponent: s.heat_exponent,
            heat_glow: s.heat_glow,
            heat_tint: s.heat_tint,
            heat_edge: s.heat_edge,
            glow: g.glow,
            shader_intensity: g.shader_intensity,
            noise_frequency: g.noise_frequency,
        });
    }

    fn sync_steam(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let radius = s.zone_radius.max(0.2);
        let body = saturate(self.boil).powf(s.steam_curve.max(0.05));
        self.steam_hull
            .place(centre_point(c).with_y(s.steam_lift), Some(c.direction))
            .set_size(radius * s.steam_width, radius * s.steam_height * 0.5, radius * s.steam_width)
            .set_fade(fx, body * fade * s.steam_fade)
            .sync(fx, &hull_block!(s, steam));
    }

    fn sync_bath(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, grow: f32, fade: f32) {
        let g = fx.g;
        let params = GroundParams {
            centre: Some(centre_point(c)),
            yaw: c.direction.x.atan2(c.direction.z),
            height: 0.012,
            radius: s.zone_radius.max(0.2),
            grow,
            fade,
            seed: self.seed,
            edge: s.field_edge,
            ragged: s.field_ragged,
            ragged_scale: s.field_ragged_scale,
            warp: s.field_warp,
            relief: s.field_relief,
            specular: s.field_specular,
            gloss: s.field_gloss,
            cell: s.field_cell,
            thickness: s.field_thickness,
            depth: s.field_depth,
            sharp: s.field_sharp,
            detail: s.field_detail,
            flow: s.field_flow,
            speed: s.field_speed,
            wind_angle: s.field_wind_angle,
            parallax: s.field_parallax,
            opacity: s.field_opacity,
            // The water glows with the boil.
            emissive: s.field_emissive * (0.25 + 1.6 * saturate(self.boil)),
            color_base: s.color_field_base,
            color_edge: s.color_field_edge,
            color_glow: s.color_field_glow,
            color_deep: s.color_field_deep,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.bath.set_visible(fx, fade > 0.001);
        self.bath.update(fx, &params);
    }

    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let steam = fx.particles.sys(self.steam);
        steam.set_gradient(s.color_steam_a, s.color_steam_b, s.color_steam_c, Some(s.color_steam_d));
        steam.u.gravity = Vec3::new(0.0, s.steam_rise, 0.0);
        steam.u.size_scale = s.steam_size * g.particle_size;
        steam.u.life_scale = s.steam_lifetime * 0.5 * g.particle_lifetime;
        steam.u.speed_scale = s.steam_speed * g.particle_speed;
        steam.u.opacity = s.steam_opacity * g.opacity;
        steam.u.turbulence = s.steam_turbulence * g.turbulence;
        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.heat_glow * 0.5 * g.glow;
        sparks.u.stretch = s.spark_stretch;
        sparks.u.turbulence = 0.25 * g.turbulence;
        let drops = fx.particles.sys(self.drops);
        drops.set_gradient(s.color_drop_a, s.color_drop_b, s.color_drop_c, Some(s.color_drop_d));
        drops.u.gravity = Vec3::new(0.0, s.drop_gravity, 0.0);
        drops.u.size_scale = s.drop_size * g.particle_size * 7.0;
        drops.u.life_scale = s.drop_lifetime * 0.5 * g.particle_lifetime;
        drops.u.speed_scale = g.particle_speed;
        drops.u.opacity = g.opacity;
    }

    /// Steam off the bath, drops thrown up by the boil, and sparks off whichever part is shedding
    /// the most heat.
    fn boil_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, fade: f32) {
        let g = fx.g;
        let boil = saturate(self.boil) * fade;
        if boil <= 1e-3 {
            return;
        }
        let radius = s.zone_radius.max(0.2) * saturate(s.scatter);
        let parts = plate_count(s) + bolt_count(s);
        let steam_count = (self.steam_emitter.tick(dt, s.steam_rate * boil, g) as f32 * g.particle_count).round();
        if steam_count > 0.0 {
            fx.emit(
                self.steam,
                steam_count as usize,
                Emit { position: centre_point(c).with_y(s.steam_lift.max(0.02)), radius: radius * 1.05, direction: Some(Vec3::Y), speed: s.steam_speed, speed_variance: 0.7, spread: 0.75, size: 1.0, size_variance: 0.5, life: s.steam_lifetime, life_variance: 0.45, spin: 0.35, ..default() },
            );
        }
        let drop_count = (self.drop_emitter.tick(dt, s.drop_rate * boil, g) as f32 * g.particle_count).round();
        if drop_count > 0.0 {
            fx.emit(
                self.drops,
                drop_count as usize,
                Emit { position: centre_point(c).with_y(0.05), radius, direction: Some(Vec3::Y), speed: s.drop_speed, speed_variance: 0.85, spread: 0.6, size: 0.1, size_variance: 0.8, life: s.drop_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
            );
        }
        let spark_count = (self.spark_emitter.tick(dt, s.spark_rate * boil, g) as f32 * g.particle_count).round();
        if spark_count > 0.0 && parts > 0 {
            let index = self.pick_part(s, fx);
            let mut position = self.place_of(s, c, index, 1.0);
            position.y = position.y.max(0.03);
            fx.emit(
                self.sparks,
                spark_count as usize,
                Emit { position, radius: self.size_of(s, index) * 0.5, direction: Some(Vec3::Y), speed: s.spark_speed, speed_variance: 0.8, spread: 0.9, size: 0.14, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, spin: 0.0, tint: Some(blackbody_color(self.kelvin[index])), ..default() },
            );
        }
    }

    /// A part picked by the heat it is shedding.
    fn pick_part(&self, s: &Settings, fx: &mut Fx) -> usize {
        let mut ticket = fx.rand() * self.power_total;
        let mut last = 0;
        for (first, count) in [(0, plate_count(s)), (MAX_PLATES, bolt_count(s))] {
            for index in first..first + count {
                last = index;
                ticket -= self.part_power[index];
                if ticket <= 0.0 {
                    return index;
                }
            }
        }
        last
    }
}

impl Ability for Quench {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let mut cache = ShapeCache::new(2);
        let mut plates = HardMesh::new(fx, HardMeshOptions { name: "Quench:billets".into(), capacity: MAX_PLATES, cast_shadow: true });
        plates.set_geometry(&cache.get(0, &HardShape::Plate(PlateShape::default())));
        plates.count = 0;
        plates.visible = false;
        let mut bolts = HardMesh::new(fx, HardMeshOptions { name: "Quench:offcuts".into(), capacity: MAX_BOLTS, cast_shadow: true });
        bolts.set_geometry(&cache.get(1, &HardShape::Bolt(BoltShape::default())));
        bolts.count = 0;
        bolts.visible = false;
        let steam_hull = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Cylinder, medium: Medium::Smoke, max_steps: 48, render_order: 12.0, ..default() });
        let mut bath = GroundField::new(fx, GroundOptions { mode: GroundMode::Pool, name: Some("Quench:bath".into()), ..default() });
        bath.set_visible(fx, false);

        let steam = fx.particles.get("quench.steam", ParticleOptions { capacity: 2200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(steam).u;
        u.drag = 1.4;
        u.end_size = 3.4;
        u.size_in = 0.1;
        u.fade_in = 0.12;
        u.fade_out = 0.34;
        let sparks = fx.particles.get("quench.sparks", ParticleOptions { capacity: 1400, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.7;
        u.end_size = 0.2;
        u.size_in = 0.03;
        u.fade_in = 0.04;
        u.fade_out = 0.5;
        let drops = fx.particles.get("quench.drops", ParticleOptions { capacity: 1600, shape: ParticleShape::Soft, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(drops).u;
        u.drag = 0.6;
        u.end_size = 0.5;
        u.fade_out = 0.55;

        Quench {
            metal: HardSurfaceMaterial::new(false),
            cache,
            plates,
            bolts,
            steam_hull,
            bath,
            steam,
            sparks,
            drops,
            steam_emitter: RateEmitter::default(),
            spark_emitter: RateEmitter::default(),
            drop_emitter: RateEmitter::default(),
            size_roll: [0.0; MAX_PARTS],
            radius_roll: [0.0; MAX_PARTS],
            angle_roll: [0.0; MAX_PARTS],
            yaw_roll: [0.0; MAX_PARTS],
            tilt_roll: [0.0; MAX_PARTS],
            kelvin: [0.0; MAX_PARTS],
            part_power: [0.0; MAX_PARTS],
            power_total: 0.0,
            seed: 0.0,
            plunged: false,
            plunge_age: 0.0,
            boil: 0.0,
            hero_kelvin: 300.0,
            fade: 1.0,
            live: 0,
            light_emit: 1.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// The reference scales its light by the hottest part's glow (capped by `lightCeiling`); that
    /// rides on the shimmer here.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        (0.94 + 0.06 * (c.age * 4.3).sin() * (c.age * 1.7).sin()) * self.light_emit
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.steam_emitter.reset();
        self.spark_emitter.reset();
        self.drop_emitter.reset();
        self.seed = fx.rand() * 100.0;
        self.plunged = false;
        self.plunge_age = 0.0;
        self.boil = 0.0;
        self.hero_kelvin = s.temp_start;
        self.fade = 1.0;
        self.live = 0;
        let seed = self.seed;
        for i in 0..MAX_PARTS {
            let i_f = i as f32;
            self.size_roll[i] = hash11(seed * 3.11 + i_f * 7.31);
            self.radius_roll[i] = hash11(seed * 5.77 + i_f * 2.19);
            self.angle_roll[i] = hash11(seed * 1.93 + i_f * 9.07);
            self.yaw_roll[i] = hash11(seed * 8.41 + i_f * 4.53);
            self.tilt_roll[i] = hash11(seed * 6.29 + i_f * 1.37);
        }
        self.resolve_cooling(s, c);
        self.sync_metal(s, fx.g);
        self.sync_particles(s, fx);
        self.sync_parts(s, c, fx, 0.0);
        self.sync_steam(s, c, fx, 0.0);
        self.sync_bath(s, c, fx, 0.0, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, _dt: f32) {
        self.fade = 1.0;
        self.resolve_cooling(s, c);
        self.sync_metal(s, fx.g);
        self.sync_particles(s, fx);
        // The parts fall as the cast travels; the bath opens under them.
        self.sync_parts(s, c, fx, c.u);
        self.sync_steam(s, c, fx, 0.0);
        self.sync_bath(s, c, fx, c.u, 1.0);
        c.position = self.place_of(s, c, 0, c.u);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.plunged = true;
        self.plunge_age = c.age;
        self.resolve_cooling(s, c);
        let centre = centre_point(c);
        fx.burst(
            BurstMode::Water,
            centre,
            BurstOptions { radius: s.burst_size * 0.25, end_radius: s.burst_size * g.explosion_intensity, life: 0.6, intensity: s.burst_intensity, opacity: 0.75, fresnel: 1.8, displace: 0.55, squash: 0.6, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );
        // The splash: water thrown up, and the first steam.
        let radius = s.zone_radius.max(0.2) * saturate(s.scatter);
        let mut splash = Emit { position: centre.with_y(0.06), radius: radius * 0.8, direction: Some(Vec3::Y), speed: s.drop_speed * 2.4, speed_variance: 0.85, spread: 0.75, size: 0.13, size_variance: 0.8, life: s.drop_lifetime * 1.4, life_variance: 0.5, spin: 0.0, ..default() };
        fx.emit(self.drops, (s.splash_drops * g.particle_count).round() as usize, splash);
        splash.speed = s.steam_speed * 1.6;
        splash.spread = 0.9;
        splash.size = 0.9;
        splash.life = s.steam_lifetime;
        splash.spin = 0.4;
        fx.emit(self.steam, (s.splash_steam * g.particle_count).round() as usize, splash);
        fx.shake(s.plunge_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.plunge_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0 to 1 while the parts cool in the bath, then 1 to 2 as it all fades.
        self.fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };
        let fade = self.fade;
        self.resolve_cooling(s, c);
        self.sync_metal(s, fx.g);
        self.sync_particles(s, fx);
        self.sync_parts(s, c, fx, 1.0);
        self.sync_steam(s, c, fx, fade);
        self.sync_bath(s, c, fx, 1.0, fade);
        self.boil_fx(s, c, fx, dt, fade);
        c.position = centre_point(c).with_y((s.rest_depth + 0.4).max(0.2));
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.plunged = false;
        self.boil = 0.0;
        self.power_total = 0.0;
        for mesh in [&mut self.plates, &mut self.bolts] {
            mesh.count = 0;
            mesh.visible = false;
            mesh.update(fx, &self.metal);
        }
        self.steam_hull.set_fade(fx, 0.0);
        self.bath.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Quench>("quench");
}
