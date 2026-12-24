//! Pistondrive: two rails of pistons punch up through deck plates along the cast line, one after
//! another, each on the same cam (the reference's `PistondriveAbility`).
//!
//! A piston's height is read off a cam profile at its own phase: dwell low, rise, dwell high
//! (ringing as it stops), fall. The profile also gives its heat, which bleeds off after each
//! stroke. Nothing is integrated, so the line runs the same at any frame rate.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Pistondrive as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::hard_surface::{BrushMode, HardAxis, HardMesh, HardMeshOptions, HardShape, HardSurfaceMaterial, HardSurfaceParams, PistonShape, PlateShape, ShapeCache, blackbody_color, heat_to_kelvin};

const MAX_PISTONS: usize = 16;

/// What the cam gives at a phase: how far up the stroke, and how hot.
#[derive(Clone, Copy, Default)]
struct Cam {
    lift: f32,
    heat: f32,
}

/// Where the cast is in its three beats.
#[derive(Clone, Copy)]
struct Beats {
    /// How far down the line the pistons have armed, 0..1.
    arm: f32,
    drive: f32,
    fade: f32,
}

pub struct Pistondrive {
    cache: ShapeCache,
    metal: HardSurfaceMaterial,
    deck_metal: HardSurfaceMaterial,
    /// The pistons, without and with a shadow (`pistonShadow` picks one).
    pistons: [HardMesh; 2],
    /// The plates they come up through, the same way.
    decks: [HardMesh; 2],
    /// The holes in the floor under the plates.
    ports: GroundField,
    dust: ParticleId,
    chips: ParticleId,
    sparks: ParticleId,
    vent_emitter: RateEmitter,
    /// Two rolls a piston: its port's strength, and its size.
    dice: [f32; MAX_PISTONS * 2],
    up: [bool; MAX_PISTONS],
    ported: usize,
    last_strike: usize,
    seed: f32,
    beats: Beats,
    live: usize,
    deck_live: usize,
    /// The light's pulse, kept from the settings each frame.
    light_pulse: f32,
    light_pulse_rate: f32,
}

fn piston_shape(s: &Settings) -> PistonShape {
    PistonShape {
        length: s.piston_length,
        segments: s.piston_segments.round().max(6.0),
        base_radius: s.base_radius,
        base_height: s.base_height,
        base_chamfer: s.base_chamfer,
        rod_radius: s.rod_radius,
        collar_at: s.collar_at,
        collar_radius: s.collar_radius,
        collar_height: s.collar_height,
        collar_chamfer: s.collar_chamfer,
        head_at: s.head_at,
        head_radius: s.head_radius,
        head_chamfer: s.head_chamfer,
        rings: s.rings.round().max(0.0),
        ring_depth: s.ring_depth,
        ring_height: s.ring_height,
        face_recess: s.face_recess,
        crease_angle: s.piston_crease,
        axis: HardAxis::Y,
    }
}

fn deck_shape(s: &Settings) -> PlateShape {
    PlateShape {
        width: s.deck_width,
        depth: s.deck_depth,
        thickness: s.deck_thickness,
        corner: s.deck_corner,
        bevel: s.deck_bevel,
        bolts: s.deck_bolts.round().max(0.0),
        bolt_radius: s.deck_bolt_radius,
        bolt_inset: s.deck_bolt_inset,
        counter_sink: s.deck_sink,
        axis: HardAxis::Y,
        ..default()
    }
}

/// A cam's motion law over one flank, 0..1: cycloidal (no jerk at either end) blended towards
/// parabolic by `hard`.
fn cam_law(x: f32, hard: f32) -> f32 {
    let t = saturate(x);
    let cyc = t - (TAU * t).sin() / TAU;
    let par = if t < 0.5 { 2.0 * t * t } else { 1.0 - 2.0 * (1.0 - t) * (1.0 - t) };
    lerp(cyc, par, saturate(hard))
}

/// The cam at `phase` (turns): dwell low, rise, dwell high, fall.
fn cam_sample(s: &Settings, phase: f32) -> Cam {
    let low = s.cam_low.max(0.0);
    let rise = s.cam_rise.max(1e-4);
    let high = s.cam_high.max(0.0);
    let fall = s.cam_fall.max(1e-4);
    let total = low + rise + high + fall;
    let mut a = (phase - phase.floor()) * total;
    // Seconds a unit of the profile takes.
    let per_unit = 1.0 / (s.cam_rate.abs().max(1e-3) * total);
    let bleed = s.heat_bleed.max(0.01);

    if a < low {
        let since = (a + fall + high) * per_unit;
        return Cam { lift: 0.0, heat: (-since * bleed).exp() };
    }
    a -= low;
    if a < rise {
        let lift = cam_law(a / rise, s.cam_snap);
        return Cam { lift, heat: lift };
    }
    a -= rise;
    if a < high {
        // It rings as it stops at the top.
        let since = a * per_unit;
        let lift = 1.0 + s.cam_ring * (-since * s.cam_ring_decay.max(0.01)).exp() * (TAU * s.cam_ring_rate * since).sin();
        return Cam { lift, heat: (-since * bleed).exp() };
    }
    a -= high;
    let since = (a + high) * per_unit;
    Cam { lift: 1.0 - cam_law(a / fall, s.cam_drop), heat: (-since * bleed).exp() }
}

fn rail_of(i: usize) -> f32 {
    if i % 2 == 0 { -1.0 } else { 1.0 }
}

fn station_at(i: usize, count: usize) -> f32 {
    (i as f32 + 0.5) / count.max(1) as f32
}

fn station_point(s: &Settings, c: &CastCtx, i: usize, count: usize) -> Vec3 {
    c.point_at(station_at(i, count)) + c.side * (rail_of(i) * s.rail_offset)
}

fn count_of(s: &Settings) -> usize {
    (s.piston_count.round() as usize).clamp(1, MAX_PISTONS)
}

impl Pistondrive {
    fn phase_of(s: &Settings, c: &CastCtx, i: usize) -> f32 {
        s.cam_rate * c.age - i as f32 * s.cam_stagger + s.cam_phase
    }

    fn height_of(&self, s: &Settings, i: usize) -> f32 {
        (s.piston_height * (1.0 + self.dice[i * 2 + 1] * s.size_jitter)).max(0.05)
    }

    /// How far piston `i` has come into play, 0..1: the line arms from the caster outwards.
    fn arm_of(&self, s: &Settings, i: usize, count: usize) -> f32 {
        saturate((self.beats.arm - station_at(i, count)) / s.arm_feather.max(1e-3)) * self.beats.drive
    }

    fn resolve_beats(&mut self, c: &CastCtx, t: f32) {
        if c.phase == CastPhase::Travel {
            self.beats = Beats { arm: c.u, drive: 1.0, fade: 1.0 };
            return;
        }
        if t <= 1.0 {
            self.beats = Beats { arm: 1.0, drive: 1.0, fade: 1.0 };
            return;
        }
        let k = saturate(t - 1.0);
        self.beats = Beats { arm: 1.0, drive: 1.0 - ease::in_cubic(k), fade: 1.0 - ease::in_quad(k) };
    }

    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let count = count_of(s);
        self.light_pulse = s.light_pulse;
        self.light_pulse_rate = s.light_pulse_rate;

        // The bodies are cut again only when a number they are made from changes.
        let piston_geometry = self.cache.get(0, &HardShape::Piston(piston_shape(s)));
        let deck_geometry = self.cache.get(1, &HardShape::Plate(deck_shape(s)));
        let shadowed = s.piston_shadow as usize;
        for which in 0..2 {
            if !self.pistons[which].geometry().is_some_and(|kept| std::sync::Arc::ptr_eq(kept, &piston_geometry)) {
                self.pistons[which].set_geometry(&piston_geometry);
            }
            if !self.decks[which].geometry().is_some_and(|kept| std::sync::Arc::ptr_eq(kept, &deck_geometry)) {
                self.decks[which].set_geometry(&deck_geometry);
            }
        }

        let yaw = c.direction.x.atan2(c.direction.z) + s.piston_yaw;
        let strike_at = s.strike_at.clamp(0.02, 0.98);
        let mut live = 0;
        let mut deck_live = 0;
        let mut load = 0.0;

        for i in 0..count {
            let arm = self.arm_of(s, i, count);
            let height = self.height_of(s, i);
            let station = station_point(s, c, i, count);

            // The plate slides up into its seat as the piston arms.
            if arm > 0.001 {
                let size = s.deck_size.max(0.02);
                let seat = -s.deck_lift;
                let translation = Vec3::new(station.x, lerp(seat - size * s.deck_thickness, seat, arm), station.z);
                self.decks[shadowed].set_matrix_at(deck_live, Transform { translation, rotation: Quat::from_rotation_y(yaw), scale: Vec3::splat(size) });
                deck_live += 1;
            }

            if arm <= 0.001 {
                self.up[i] = false;
                continue;
            }

            let cam = cam_sample(s, Self::phase_of(s, c, i));
            let lift = cam.lift * arm;
            load += cam.heat.max(0.0) * arm;

            // Its crown is flush with the floor at the bottom of the stroke.
            let translation = Vec3::new(station.x, -height + s.stroke * lift, station.z);
            let rotation = Quat::from_euler(EulerRot::XYZ, 0.0, yaw, rail_of(i) * s.piston_splay);
            self.pistons[shadowed].set_matrix_at(live, Transform { translation, rotation, scale: Vec3::splat(height) });
            self.pistons[shadowed].set_heat_at(live, s.piston_heat_drive * saturate(cam.heat) * arm);
            live += 1;

            if i >= self.ported {
                self.post_port(s, c, fx, i, count);
            }

            let up = cam.lift >= strike_at;
            if up && !self.up[i] {
                self.last_strike = i;
                self.strike_fx(s, c, fx, i, station, height, lift);
            }
            self.up[i] = up;
        }

        self.live = live;
        self.deck_live = deck_live;
        self.sync_materials(s, fx.g);
        for which in 0..2 {
            self.pistons[which].count = if which == shadowed { live } else { 0 };
            self.decks[which].count = if which == shadowed { deck_live } else { 0 };
            self.pistons[which].update(fx, &self.metal);
            self.decks[which].update(fx, &self.deck_metal);
        }
        self.sync_ports(s, c, fx);
        self.sync_particles(s, fx);
        self.vent_fx(s, c, fx, dt, count, load);

        // The light sits on the crown that struck last.
        c.position = self.crown_of(s, c, self.last_strike.min(count - 1), count);
    }

    fn crown_of(&self, s: &Settings, c: &CastCtx, i: usize, count: usize) -> Vec3 {
        let cam = cam_sample(s, Self::phase_of(s, c, i));
        station_point(s, c, i, count).with_y((s.stroke * cam.lift * self.arm_of(s, i, count)).max(0.0))
    }

    fn sync_materials(&mut self, s: &Settings, g: &SpellbookSettings) {
        let mut p = HardSurfaceParams {
            color_metal: s.color_metal,
            color_deep: s.color_deep,
            color_scale: s.color_scale,
            color_polish: s.color_polish,
            color_spec: s.color_spec,
            roughness: s.steel_rough,
            metalness: s.steel_metalness,
            env_intensity: s.steel_env,
            // Turned stock: the brush runs round the rod.
            brush: BrushMode::Circumferential,
            brush_axis_x: 0.0,
            brush_axis_y: 1.0,
            brush_axis_z: 0.0,
            anisotropy: s.brush_aniso,
            specular: s.brush_specular,
            grain: s.brush_grain,
            grain_scale: s.brush_grain_scale,
            grain_stretch: s.brush_grain_stretch,
            scale: s.mill_scale,
            scale_scale: s.mill_scale_patch,
            scale_sharp: s.mill_scale_sharp,
            pit: s.steel_pit,
            pit_scale: s.steel_pit_scale,
            wear: s.steel_wear,
            wear_grain: s.steel_wear_grain,
            heat: s.piston_heat_idle,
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
        };
        self.metal.sync(&p);

        // The plates: rolled stock, brushed along their length, in their own colours.
        p.color_metal = s.color_deck_metal;
        p.color_deep = s.color_deck_deep;
        p.color_scale = s.color_deck_scale;
        p.color_polish = s.color_deck_polish;
        p.color_spec = s.color_deck_spec;
        p.roughness = s.deck_rough;
        p.metalness = s.deck_metalness;
        p.scale = s.deck_scale;
        p.pit = s.deck_pit;
        p.brush = BrushMode::Linear;
        p.brush_axis_x = 0.0;
        p.brush_axis_y = 0.0;
        p.brush_axis_z = 1.0;
        p.heat = s.deck_heat;
        self.deck_metal.sync(&p);
    }

    fn sync_ports(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let params = GroundParams {
            centre: Some(c.point_at(0.5)),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.port_height,
            radius: (c.length * 0.5).max(0.5),
            length: c.length,
            grow: 1.0,
            recede: 0.0,
            fade: self.beats.fade,
            seed: self.seed,

            edge: s.port_edge,
            ragged: 0.0,
            warp: 0.0,

            relief: s.port_relief,
            normal_step: s.port_normal_step,
            ambient: s.port_ambient,
            wrap: s.port_wrap,
            specular: s.port_specular,
            gloss: s.port_gloss,
            parallax: s.port_parallax,

            depth: s.port_depth,
            lift: s.port_lift,
            thickness: s.port_rim,
            detail: s.port_grain,
            speed: s.port_dig,
            mark_life: s.port_life,
            mark_radius: s.port_radius,

            additive: false,
            emissive: s.port_emissive * g.glow,
            opacity: s.port_opacity,
            depth_fade: s.port_depth_fade,
            color_base: s.color_port_base,
            color_edge: s.color_port_edge,
            color_glow: s.color_port_glow,
            color_deep: s.color_port_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.ports.update(fx, &params);
    }

    /// Opens piston `i`'s port in the floor, once, as it arms.
    fn post_port(&mut self, s: &Settings, c: &CastCtx, fx: &Fx, i: usize, count: usize) {
        let radius = (c.length * 0.5).max(0.5);
        let z = (station_at(i, count) - 0.5) * c.length;
        let x = rail_of(i) * s.rail_offset;
        self.ports.mark(x / radius, z / radius, fx.time, 0.6 + 0.4 * self.dice[i * 2]);
        self.ported = i + 1;
    }

    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = 0.3 * g.turbulence;

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = s.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = s.chip_lifetime * 0.5 * g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.spark_glow * g.glow;
        sparks.u.stretch = s.spark_stretch;
    }

    /// The colour steel throws sparks at `sparkHeat`, tempered towards white.
    fn spark_tint(s: &Settings) -> Vec3 {
        let kelvin = heat_to_kelvin(s.spark_heat, s.heat_cold, s.heat_hot);
        Vec3::ONE.lerp(blackbody_color(kelvin), saturate(s.spark_temper))
    }

    /// A piston reaches the top of its stroke.
    #[allow(clippy::too_many_arguments)]
    fn strike_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, i: usize, point: Vec3, height: f32, lift: f32) {
        let g = fx.g;
        let rim = (s.deck_size * 0.5).max(0.05);
        let position = point.with_y(0.06);

        let dust_count = (s.strike_dust * g.particle_count).round();
        if dust_count > 0.0 {
            fx.emit(
                self.dust,
                dust_count as usize,
                Emit { position, radius: rim, direction: Some(Vec3::Y), speed: s.dust_speed, speed_variance: 0.7, spread: 1.0, size: 0.7, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.4, ..default() },
            );
        }

        // Chips are thrown out to the piston's own side of the line.
        let chip_count = (s.strike_chips * g.particle_count).round();
        if chip_count > 0.0 {
            let direction = (c.side * (rail_of(i) * 0.75)).with_y(0.9).normalize();
            fx.emit(
                self.chips,
                chip_count as usize,
                Emit { position, radius: rim * 0.8, direction: Some(direction), speed: s.chip_speed, speed_variance: 0.75, spread: 0.8, size: 0.12, size_variance: 0.7, life: s.chip_lifetime, life_variance: 0.45, spin: s.chip_spin, ..default() },
            );
        }

        let spark_count = (s.strike_sparks * g.particle_count).round();
        if spark_count > 0.0 {
            let direction = (c.direction * 0.35).with_y(0.2).normalize();
            fx.emit(
                self.sparks,
                spark_count as usize,
                Emit { position, radius: rim * 0.6, direction: Some(direction), speed: s.spark_speed, speed_variance: 0.8, spread: 1.0, size: 0.13, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, spin: 0.0, tint: Some(Self::spark_tint(s)), ..default() },
            );
        }

        fx.shake(s.strike_shake * saturate(lift) * (height / s.piston_height.max(0.05)) * g.explosion_intensity * g.camera_shake);
        if s.strike_flash > 0.0 {
            fx.flash(s.color_flash, s.strike_flash * g.explosion_intensity);
        }
        c.light_boost = s.light_intensity * 0.45 * g.explosion_intensity;
    }

    /// Dust venting off a random station, by how hot the line is running.
    fn vent_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, count: usize, load: f32) {
        if dt <= 0.0 {
            return;
        }
        let g = fx.g;
        let share = load / count.max(1) as f32;
        let n = (self.vent_emitter.tick(dt, s.vent_rate * share, g) as f32 * g.particle_count).round();
        if n <= 0.0 {
            return;
        }
        let i = ((fx.rand() * count as f32).floor() as usize).min(count - 1);
        fx.emit(
            self.dust,
            n as usize,
            Emit { position: station_point(s, c, i, count).with_y(0.08), radius: (s.deck_size * 0.6).max(0.05), direction: Some(Vec3::Y), speed: s.dust_speed * 0.5, speed_variance: 0.6, spread: 0.9, size: 0.5, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.3, ..default() },
        );
    }

    /// The cast seats the line at the caster's end.
    fn seat_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.burst(
            BurstMode::Earth,
            c.point_at(0.0).with_y(0.1),
            BurstOptions { radius: s.seat_size * 0.2, end_radius: s.seat_size * g.explosion_intensity, life: 0.45, intensity: s.seat_intensity, opacity: 0.85, fresnel: 1.7, displace: 0.5, squash: 0.55, color_a: Some(s.color_seat_a), color_b: Some(s.color_seat_b), color_c: Some(s.color_seat_c), ..default() },
        );
        fx.shake(s.cast_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.6 * g.explosion_intensity;
    }
}

impl Ability for Pistondrive {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let made = |fx: &mut Fx, name: &str, cast_shadow: bool| {
            let mut mesh = HardMesh::new(fx, HardMeshOptions { name: name.into(), capacity: MAX_PISTONS, cast_shadow });
            mesh.count = 0;
            mesh
        };
        let pistons = [made(fx, "Pistondrive:pistons", false), made(fx, "Pistondrive:pistons (shadow)", true)];
        let decks = [made(fx, "Pistondrive:decks", false), made(fx, "Pistondrive:decks (shadow)", true)];

        let mut ports = GroundField::new(fx, GroundOptions { mode: GroundMode::Pock, marks: MAX_PISTONS, additive: false, name: Some("Pistondrive:ports".into()), ..default() });
        ports.set_visible(fx, false);

        let dust = fx.particles.get("pistondrive.dust", ParticleOptions { capacity: 1600, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.0;
        u.end_size = 2.8;
        u.size_in = 0.1;
        u.fade_in = 0.12;
        u.fade_out = 0.35;

        let chips = fx.particles.get("pistondrive.chips", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.3;
        u.end_size = 0.75;
        u.fade_out = 0.6;

        let sparks = fx.particles.get("pistondrive.sparks", ParticleOptions { capacity: 1400, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.3;
        u.end_size = 0.2;
        u.size_in = 0.02;
        u.fade_in = 0.02;
        u.fade_out = 0.45;

        Pistondrive {
            cache: ShapeCache::new(4),
            metal: HardSurfaceMaterial::new(false),
            deck_metal: HardSurfaceMaterial::new(false),
            pistons,
            decks,
            ports,
            dust,
            chips,
            sparks,
            vent_emitter: RateEmitter::default(),
            dice: [0.0; MAX_PISTONS * 2],
            up: [false; MAX_PISTONS],
            ported: 0,
            last_strike: 0,
            seed: 0.0,
            beats: Beats { arm: 0.0, drive: 0.0, fade: 1.0 },
            live: 0,
            deck_live: 0,
            light_pulse: 0.0,
            light_pulse_rate: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.live + self.deck_live
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - saturate(self.light_pulse) * (0.5 - 0.5 * (TAU * c.age * self.light_pulse_rate).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.vent_emitter.reset();
        self.ported = 0;
        self.last_strike = 0;
        self.up = [false; MAX_PISTONS];
        self.seed = fx.rand() * 100.0;
        for i in 0..MAX_PISTONS {
            self.dice[i * 2] = fx.rand();
            self.dice[i * 2 + 1] = fx.rand() * 2.0 - 1.0;
        }
        self.ports.clear_marks();
        self.ports.set_visible(fx, true);
        for which in 0..2 {
            self.pistons[which].visible = true;
            self.decks[which].visible = true;
        }
        self.resolve_beats(c, 0.0);
        self.sync(s, c, fx, 0.0);
        self.seat_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.resolve_beats(c, 0.0);
        self.sync(s, c, fx, dt);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.resolve_beats(c, 0.0);
        self.sync(s, c, fx, 0.0);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.resolve_beats(c, t);
        self.sync(s, c, fx, dt);
        if t <= 1.0 {
            fx.rumble(s.rumble * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        for which in 0..2 {
            self.pistons[which].count = 0;
            self.decks[which].count = 0;
            self.pistons[which].visible = false;
            self.decks[which].visible = false;
            self.pistons[which].update(fx, &self.metal);
            self.decks[which].update(fx, &self.deck_metal);
        }
        self.live = 0;
        self.deck_live = 0;
        self.ports.clear_marks();
        self.ports.set_visible(fx, false);
        self.up = [false; MAX_PISTONS];
        self.ported = 0;
        self.last_strike = 0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Pistondrive>("pistondrive");
}
