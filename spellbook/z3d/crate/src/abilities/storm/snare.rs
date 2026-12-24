//! Voltaic Snare: a trap, not a throw. A leash of lightning runs out along the floor to the aimed
//! point; where it arrives the ground takes a charge and a tower of lightning stands up on it: a
//! pinched column of helical strands, tendrils crawling out over the floor to the boundary, arcs
//! skittering around the rim, and a charged circle under it all. It holds, pulling motes inward
//! and up, burning the floor around its edge, then lets go (the reference's `SnareAbility`).
//!
//! The whole cage is in the shader: a cast keeps its seed and how long the trap has been open,
//! and every metre, radian and second comes from the settings each frame.

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::geometry::create_bolt_ribbon_geometry;
use crate::materials::snare::{SnareCounts, SnareFieldState, SnarePass, SnareState, snare_cage_shape, snare_cage_uniforms, snare_field_shape, snare_field_uniforms};
use crate::math::{ease, saturate};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry};
use crate::settings::{Snare as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;

/// The most ribbons each role may have.
const MAX_LEASH: usize = 6;
const MAX_COLUMN: usize = 16;
const MAX_TENDRIL: usize = 20;
const MAX_RIM: usize = 14;
const MAX_FILAMENTS: usize = MAX_LEASH + MAX_COLUMN + MAX_TENDRIL + MAX_RIM;
/// Samples along one ribbon: how fine a kink can be.
const NODES: usize = 64;
/// How many points one frame's sparks, and its updraft motes, are split between.
const SPARK_BATCHES: usize = 5;
const UPDRAFT_BATCHES: usize = 4;

pub struct Snare {
    /// The halo, then the core: two passes over the same ribbons.
    cage: [(ShapeId, SnarePass); 2],
    field: ShapeId,
    /// Rolled a cast, so no two traps draw the same cage.
    seed: f32,
    /// The field's turn about its middle, rolled a cast.
    turn: f32,
    /// Seconds since the trap snapped open.
    open_time: f32,
    /// Metres of the leash's travel already paid out in ground burns.
    burn_distance: f32,
    filament_count: usize,
    /// How many ribbons the mesh holds now.
    built: usize,
    /// The cage's footprint and height this frame, for what's spawned around it.
    centre: Vec3,
    radius: f32,
    height: f32,
    /// The light's guttering, from the settings.
    light_flicker: f32,
    light_flicker_speed: f32,
    sparks: ParticleId,
    updraft: ParticleId,
    smoke: ParticleId,
    debris: ParticleId,
    spark_emitter: RateEmitter,
    updraft_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    debris_emitter: RateEmitter,
    arc_emitter: RateEmitter,
    pulse_emitter: RateEmitter,
    ring_emitter: RateEmitter,
}

fn clamp_count(value: f32, max: usize) -> usize {
    (value.round().max(0.0) as usize).min(max)
}

/// Where the leash leaves the caster.
fn hand_point(c: &Settings, cast: &CastCtx) -> Vec3 {
    (cast.origin + cast.direction * c.hand_forward + cast.side * c.hand_side).with_y(c.hand_height)
}

/// The trap's point on the floor.
fn centre_point(cast: &CastCtx) -> Vec3 {
    cast.point_at(1.0).with_y(0.0)
}

/// The leash's travelling tip, hugging the floor.
fn front_point(c: &Settings, cast: &CastCtx) -> Vec3 {
    let u = if cast.phase == CastPhase::Travel { cast.u } else { 1.0 };
    cast.point_at(u).with_y(c.leash_cling)
}

/// The trap's full footprint, in metres.
fn zone(c: &Settings) -> f32 {
    c.zone_radius.max(0.05)
}

impl Snare {
    /// How far open the footprint is, 0 to 1 and a little past: it snaps out and overshoots.
    fn open_amount(&self, c: &Settings) -> f32 {
        let snap = c.snap_time.max(0.01);
        let t = saturate(self.open_time / snap);
        let bump = (PI * t.powf(1.7)).sin();
        ease::out_cubic(t) * (1.0 + 0.16 * bump)
    }

    /// How far the column has climbed, 0 to 1: slower than the footprint opens.
    fn climb_amount(&self, c: &Settings) -> f32 {
        let snap = c.snap_time.max(0.01) * 1.7;
        ease::out_cubic(saturate(self.open_time / snap))
    }

    /// The settings and the cast's state into the cage, the field and the particle systems.
    /// `fade`: 1 while the trap is lit, falling to 0 as it lets go.
    fn sync(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let travelling = cast.phase == CastPhase::Travel;
        self.light_flicker = c.light_flicker;
        self.light_flicker_speed = c.light_flicker_speed;

        // The leash while the cast travels; the cage once it has landed.
        let open = if travelling { 0.0 } else { self.open_amount(c) };
        let counts = SnareCounts {
            leash: if travelling { clamp_count(c.leash_strands, MAX_LEASH) } else { 0 },
            column: if travelling { 0 } else { clamp_count(c.strands, MAX_COLUMN) },
            tendril: if travelling { 0 } else { clamp_count(c.tendrils, MAX_TENDRIL) },
            rim: if travelling { 0 } else { clamp_count(c.rim_arcs, MAX_RIM) },
        };
        let state = SnareState {
            centre: centre_point(cast),
            hand: hand_point(c, cast),
            front: front_point(c, cast),
            radius: (zone(c) * open).max(0.05),
            height: (c.height * if travelling { 0.0 } else { self.climb_amount(c) }).max(0.05),
            fade,
            seed: self.seed,
            counts,
        };
        self.centre = state.centre;
        self.radius = state.radius;
        self.height = state.height;
        self.filament_count = counts.leash + counts.column + counts.tendril + counts.rim;

        // Only the ribbons in use are in the mesh.
        let drawn = self.filament_count.max(1);
        for (id, pass) in self.cage {
            let shape = fx.shapes.get_mut(id);
            if self.built != drawn {
                shape.set_mesh(create_bolt_ribbon_geometry(NODES, drawn));
            }
            snare_cage_uniforms(pass, &state, c, g).set(shape);
            shape.visible = true;
        }
        self.built = drawn;

        let field_state = SnareFieldState {
            centre: state.centre.with_y(c.field_height),
            turn: self.turn,
            radius: state.radius,
            // The quad is cut to the footprint, with a margin for the boundary's glow.
            quad_size: (zone(c) + c.field_boundary + 0.6) * 2.0,
            fade: if travelling { 0.0 } else { fade },
            seed: self.seed,
        };
        let field = fx.shapes.get_mut(self.field);
        snare_field_uniforms(&field_state, c, g).set(field);
        field.visible = !travelling;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(c.color_spark_a, c.color_spark_b, c.color_spark_c, Some(c.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, c.spark_gravity, 0.0);
        sparks.u.size_scale = c.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = c.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = c.glow * 0.6 * g.glow;
        sparks.u.stretch = c.spark_stretch;
        sparks.u.turbulence = 0.25 * g.turbulence;

        let updraft = fx.particles.sys(self.updraft);
        updraft.set_gradient(c.color_updraft_a, c.color_updraft_b, c.color_updraft_c, Some(c.color_updraft_d));
        updraft.u.gravity = Vec3::new(0.0, c.updraft_rise, 0.0);
        updraft.u.size_scale = c.updraft_size * g.particle_size * 7.0;
        updraft.u.life_scale = c.updraft_lifetime * 0.5 * g.particle_lifetime;
        updraft.u.speed_scale = g.particle_speed;
        updraft.u.opacity = g.opacity;
        updraft.u.glow = 1.1 * g.glow;
        updraft.u.turbulence = c.updraft_turbulence * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(c.color_smoke_a, c.color_smoke_b, c.color_smoke_c, Some(c.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, c.smoke_rise, 0.0);
        smoke.u.size_scale = c.smoke_size * g.particle_size;
        smoke.u.life_scale = c.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = c.smoke_speed * g.particle_speed;
        smoke.u.opacity = c.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.35 * g.turbulence;

        let debris = fx.particles.sys(self.debris);
        debris.set_gradient(c.color_debris_a, c.color_debris_b, c.color_debris_c, Some(c.color_debris_d));
        debris.u.gravity = Vec3::new(0.0, c.debris_gravity, 0.0);
        debris.u.size_scale = c.debris_size * g.particle_size * 7.0;
        debris.u.life_scale = g.particle_lifetime;
        debris.u.speed_scale = g.particle_speed;
        debris.u.opacity = g.opacity;
    }

    /// The flash at the caster's hand as the leash leaves it.
    fn muzzle_fx(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = hand_point(c, cast);

        fx.burst(BurstMode::Storm, hand, BurstOptions {
            radius: c.muzzle_size * 0.2,
            end_radius: c.muzzle_size * g.explosion_intensity,
            life: 0.3,
            intensity: c.muzzle_intensity,
            opacity: 0.9,
            fresnel: 1.5,
            displace: 0.5,
            color_a: Some(c.color_burst_a),
            color_b: Some(c.color_burst_b),
            color_c: Some(c.color_burst_c),
            ..default()
        });

        fx.emit(self.sparks, (34.0 * g.particle_count).round() as usize, Emit { position: hand, radius: 0.16, direction: Some(cast.direction), speed: c.spark_speed * 1.4, speed_variance: 0.8, spread: 0.8, size: 0.18, size_variance: 0.7, life: c.spark_lifetime, life_variance: 0.5, spin: 0.0, ..default() });

        fx.flash(c.color_cast_flash, c.cast_flash * g.explosion_intensity);
        cast.light_boost = c.light_intensity * 0.7 * g.explosion_intensity;
    }

    /// What the leash sheds while it runs out: sparks along it and a trail of burns under it.
    fn leash_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;

        let spark_count = (self.spark_emitter.tick(dt, c.spark_rate * 0.5, g) as f32 * g.particle_count).round() as usize;
        if spark_count > 0 {
            let mut emit = Emit { radius: 0.22, direction: Some((cast.direction * 0.4).with_y(0.6).normalize()), speed: c.spark_speed * 0.8, speed_variance: 0.85, spread: 1.0, size: 0.14, size_variance: 0.7, life: c.spark_lifetime * 0.8, life_variance: 0.55, spin: 0.0, ..default() };
            let mut remaining = spark_count;
            let per = spark_count.div_ceil(spark_count.min(SPARK_BATCHES));
            while remaining > 0 {
                emit.position = cast.point_at(fx.rand_range(0.1, 1.0) * cast.u).with_y(c.leash_cling + 0.05);
                fx.emit(self.sparks, per.min(remaining), emit);
                remaining = remaining.saturating_sub(per);
            }
        }

        let step = 1.0 / c.trail_rate.max(0.05);
        while cast.front - self.burn_distance >= step {
            self.burn_distance += step;
            let s = saturate(self.burn_distance / cast.length);
            let mut position = cast.point_at(s);
            position.x += cast.side.x * fx.rand_range(-0.4, 0.4);
            position.z += cast.side.z * fx.rand_range(-0.4, 0.4);
            let radius = c.arc_radius * fx.rand_range(0.5, 0.85);
            fx.decal(DecalType::Arc, position, DecalOptions { radius, life: c.arc_life * 0.7, width: c.arc_branches, intensity: c.arc_intensity * 0.8, color_a: Some(c.color_ember), color_b: Some(c.color_arc), ..default() });
        }
    }

    /// What the standing trap does: sparks off the column and the rim, motes pulled inward and
    /// up, smoke and chips off the floor, burns around the edge, pressure shells at the column's
    /// foot and rings across the floor. `scale` (0 to 1) thins it as the trap lets go.
    fn field_fx(&mut self, c: &Settings, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let centre = self.centre;
        let radius = self.radius;
        let height = self.height;

        let mut spark_count = (self.spark_emitter.tick(dt, c.spark_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if spark_count > 0 {
            let mut emit = Emit { speed: c.spark_speed, speed_variance: 0.85, spread: 1.0, size: 0.16, size_variance: 0.7, life: c.spark_lifetime, life_variance: 0.55, spin: 0.0, ..default() };
            let per = spark_count.div_ceil(spark_count.min(SPARK_BATCHES));
            while spark_count > 0 {
                if fx.rand() < 0.66 {
                    // Off the column, anywhere up its height.
                    emit.position = centre.with_y(fx.rand_range(0.1, 1.0) * height);
                    emit.radius = radius * c.column_spread * 1.4 + 0.1;
                    emit.direction = Some(Vec3::Y);
                } else {
                    // Off the rim.
                    let a = fx.rand() * TAU;
                    emit.position = Vec3::new(centre.x + a.cos() * radius, 0.08, centre.z + a.sin() * radius);
                    emit.radius = 0.25;
                    emit.direction = Some(Vec3::new(a.cos() * 0.4, 1.0, a.sin() * 0.4).normalize());
                }
                fx.emit(self.sparks, per.min(spark_count), emit);
                spark_count = spark_count.saturating_sub(per);
            }
        }

        let mut updraft_count = (self.updraft_emitter.tick(dt, c.updraft_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if updraft_count > 0 {
            // Tight headings: these are being pulled, not thrown.
            let mut emit = Emit { radius: 0.2, speed: c.updraft_speed, speed_variance: 0.5, spread: 0.25, size: 0.09, size_variance: 0.6, life: c.updraft_lifetime, life_variance: 0.45, spin: 0.0, ..default() };
            let per = updraft_count.div_ceil(updraft_count.min(UPDRAFT_BATCHES));
            while updraft_count > 0 {
                let a = fx.rand() * TAU;
                let r = radius * (1.0 - c.updraft_inset) * fx.rand().sqrt();
                let position = Vec3::new(centre.x + a.cos() * r, fx.rand_range(0.05, 0.5), centre.z + a.sin() * r);
                emit.position = position;
                // Inward along the floor and up: drawn into the column.
                let inward = Vec3::new(centre.x - position.x, 0.0, centre.z - position.z).normalize_or_zero();
                emit.direction = Some((inward * 0.8).with_y(1.0).normalize());
                fx.emit(self.updraft, per.min(updraft_count), emit);
                updraft_count = updraft_count.saturating_sub(per);
            }
        }

        let smoke_count = (self.smoke_emitter.tick(dt, c.smoke_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand().sqrt();
            let position = Vec3::new(centre.x + a.cos() * r, 0.15, centre.z + a.sin() * r);
            fx.emit(self.smoke, smoke_count, Emit { position, radius: radius * 0.25, direction: Some(Vec3::Y), speed: c.smoke_speed, speed_variance: 0.7, spread: 0.9, size: 0.8, size_variance: 0.5, life: c.smoke_lifetime, life_variance: 0.4, spin: 0.4, ..default() });
        }

        let debris_count = (self.debris_emitter.tick(dt, c.debris_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if debris_count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand().sqrt();
            let position = Vec3::new(centre.x + a.cos() * r, 0.06, centre.z + a.sin() * r);
            fx.emit(self.debris, debris_count, Emit { position, radius: 0.3, direction: Some(Vec3::Y), speed: c.debris_speed, speed_variance: 0.75, spread: 0.7, size: 0.1, size_variance: 0.7, life: c.debris_lifetime, life_variance: 0.5, spin: 8.0, ..default() });
        }

        // Branching burns around the edge.
        let arc_count = self.arc_emitter.tick(dt, c.arc_rate * scale, g);
        for _ in 0..arc_count {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand_range(0.72, 1.02);
            let position = Vec3::new(centre.x + a.cos() * r, 0.0, centre.z + a.sin() * r);
            let size = c.arc_radius * fx.rand_range(0.7, 1.25);
            fx.decal(DecalType::Arc, position, DecalOptions { radius: size, life: c.arc_life, width: c.arc_branches, intensity: c.arc_intensity, color_a: Some(c.color_ember), color_b: Some(c.color_arc), ..default() });
        }

        // Pressure shells at the column's foot, flattened: spreading over the floor.
        let pulse_count = self.pulse_emitter.tick(dt, c.pulse_rate * scale, g);
        for _ in 0..pulse_count {
            let position = centre.with_y(height * fx.rand_range(0.02, 0.14));
            fx.burst(BurstMode::Storm, position, BurstOptions {
                radius: c.pulse_size * 0.25,
                end_radius: c.pulse_size * g.explosion_intensity,
                life: 0.42,
                intensity: c.pulse_intensity,
                opacity: 0.3,
                fresnel: 2.2,
                displace: 0.5,
                squash: 0.45,
                color_a: Some(c.color_burst_a),
                color_b: Some(c.color_burst_b),
                color_c: Some(c.color_burst_c),
                ..default()
            });
        }

        let ring_count = self.ring_emitter.tick(dt, c.ring_rate * scale, g);
        for _ in 0..ring_count {
            fx.decal(DecalType::Shockwave, centre, DecalOptions { radius: radius * 1.05, life: 0.7, width: 0.06, intensity: 0.6, color_a: Some(c.color_shock_a), color_b: Some(c.color_shock_b), ..default() });
        }
    }
}

impl Ability for Snare {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let cage = [SnarePass::Glow, SnarePass::Core].map(|pass| (fx.shapes.add(snare_cage_shape(pass, NODES, MAX_FILAMENTS)), pass));
        let field = fx.shapes.add(snare_field_shape());

        // Sparks: streaks stretched along their velocity, under gravity.
        let sparks = fx.particles.get("snare.sparks", ParticleOptions { capacity: 4000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.4;
        u.end_size = 0.25;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        // The updraft: motes drawn in across the floor and up the column.
        let updraft = fx.particles.get("snare.updraft", ParticleOptions { capacity: 3000, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(updraft).u;
        u.drag = 0.9;
        u.end_size = 0.2;
        u.size_in = 0.05;
        u.fade_in = 0.1;
        u.fade_out = 0.45;

        // Haze off the charged floor: not added light, so it hides what's behind it.
        let smoke = fx.particles.get("snare.smoke", ParticleOptions { capacity: 2000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.8;
        u.end_size = 3.0;
        u.size_in = 0.12;
        u.fade_in = 0.16;
        u.fade_out = 0.3;

        // Chips shaken off the floor.
        let debris = fx.particles.get("snare.debris", ParticleOptions { capacity: 1600, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(debris).u;
        u.drag = 0.25;
        u.end_size = 0.8;
        u.fade_out = 0.7;

        Snare {
            cage,
            field,
            seed: 0.0,
            turn: 0.0,
            open_time: 0.0,
            burn_distance: 0.0,
            filament_count: 1,
            built: MAX_FILAMENTS,
            centre: Vec3::ZERO,
            radius: 1.0,
            height: 1.0,
            light_flicker: 0.0,
            light_flicker_speed: 1.0,
            sparks,
            updraft,
            smoke,
            debris,
            spark_emitter: RateEmitter::default(),
            updraft_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            debris_emitter: RateEmitter::default(),
            arc_emitter: RateEmitter::default(),
            pulse_emitter: RateEmitter::default(),
            ring_emitter: RateEmitter::default(),
        }
    }

    /// Two passes over the same ribbons.
    fn instance_count(&self) -> usize {
        self.filament_count * self.cage.len()
    }

    /// The trap stands for its lifetime after it snaps open, then lets go.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Lightning gutters: a hard stutter, on the clock the cage's own flicker runs on.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let step = (c.age * self.light_flicker_speed.max(1.0)).floor() as f64;
        let noise = ((step * 127.1).sin() * 43758.5453).abs().fract() as f32;
        1.0 - saturate(self.light_flicker) * noise
    }

    fn on_spawn(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        self.spark_emitter.reset();
        self.updraft_emitter.reset();
        self.smoke_emitter.reset();
        self.debris_emitter.reset();
        self.arc_emitter.reset();
        self.pulse_emitter.reset();
        self.ring_emitter.reset();
        self.burn_distance = 0.0;
        self.open_time = 0.0;
        self.seed = fx.rand() * 100.0;
        self.turn = fx.rand() * TAU;

        self.sync(c, cast, fx, 1.0);
        self.muzzle_fx(c, cast, fx);
    }

    fn on_travel(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(c, cast, fx, 1.0);
        // The light rides the leash's tip, a little off the floor.
        cast.position = front_point(c, cast) + Vec3::Y * 0.3;
        self.leash_fx(c, cast, fx, dt);
        fx.rumble(c.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.open_time = 0.0;
        let centre = centre_point(cast);

        // The ground taking the charge.
        fx.burst(BurstMode::Storm, centre, BurstOptions {
            radius: c.burst_size * 0.2,
            end_radius: c.burst_size * g.explosion_intensity,
            life: 0.45,
            intensity: c.burst_intensity,
            opacity: 0.6,
            fresnel: 1.6,
            displace: 0.6,
            squash: 0.55,
            color_a: Some(c.color_burst_a),
            color_b: Some(c.color_burst_b),
            color_c: Some(c.color_burst_c),
            ..default()
        });

        fx.decal(DecalType::Shockwave, centre, DecalOptions { radius: c.shock_radius * g.explosion_intensity, life: 0.65, width: 0.05, intensity: 1.0, color_a: Some(c.color_shock_a), color_b: Some(c.color_shock_b), ..default() });
        fx.decal(DecalType::Scorch, centre, DecalOptions { radius: c.scorch_radius, life: c.scorch_life, intensity: c.scorch_intensity, color_a: Some(c.color_scorch), color_b: Some(c.color_ember), height: 0.012, ..default() });

        // Branching burns around the edge as it snaps open.
        let marks = 6;
        for i in 0..marks {
            let a = (i as f32 / marks as f32 + fx.rand() * 0.1) * TAU;
            let r = zone(c) * fx.rand_range(0.85, 1.0);
            let position = centre + Vec3::new(a.cos() * r, 0.0, a.sin() * r);
            let radius = c.arc_radius * fx.rand_range(1.1, 1.7);
            fx.decal(DecalType::Arc, position, DecalOptions { radius, life: c.arc_life * 1.5, width: c.arc_branches, intensity: c.arc_intensity, color_a: Some(c.color_ember), color_b: Some(c.color_arc), ..default() });
        }

        // Sparks, chips and haze thrown up off the floor.
        let mut emit = Emit {
            position: centre,
            radius: zone(c) * 0.35,
            direction: Some(Vec3::Y),
            speed: c.spark_speed * 1.9,
            speed_variance: 0.85,
            spread: 1.0,
            size: 0.2,
            size_variance: 0.8,
            life: c.spark_lifetime * 1.4,
            life_variance: 0.6,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.sparks, (c.burst_sparks * g.particle_count).round() as usize, emit);

        emit.radius = zone(c) * 0.6;
        emit.speed = c.debris_speed * 1.7;
        emit.spread = 0.8;
        emit.size = 0.13;
        emit.life = c.debris_lifetime * 1.3;
        emit.spin = 10.0;
        fx.emit(self.debris, (c.burst_debris * g.particle_count).round() as usize, emit);

        emit.speed = c.smoke_speed * 2.0;
        emit.spread = 1.0;
        emit.size = 1.4;
        emit.life = c.smoke_lifetime * 1.2;
        emit.spin = 0.5;
        fx.emit(self.smoke, (40.0 * g.particle_count).round() as usize, emit);

        fx.shake(c.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(c.color_flash, c.impact_flash * g.explosion_intensity);
        cast.light_boost = c.light_intensity * 1.4 * g.explosion_intensity;
    }

    fn on_fade(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.open_time += dt;
        // `t` runs 0 to 1 while the trap stands, then 1 to 2 while it lets go.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(c, cast, fx, fade);

        // The light sits in the column.
        cast.position = centre_point(cast).with_y(self.height * saturate(c.light_height));

        self.field_fx(c, fx, dt, fade * if t <= 1.0 { 1.0 } else { 0.4 });
        fx.rumble(c.hold_shake * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _c: &Settings, _cast: &mut CastCtx, fx: &mut Fx) {
        self.filament_count = 1;
        for (id, _) in self.cage {
            fx.shapes.get_mut(id).visible = false;
        }
        fx.shapes.get_mut(self.field).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Snare>("snare");
}
