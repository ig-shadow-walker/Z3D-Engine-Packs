//! Storm Lance: a bolt thrown from the hand along the aimed line. A strike front races out and a
//! bundle of lightning filaments is drawn behind it; the bundle holds, guttering and striking
//! again, then blows out. Sparks come off it the whole way, the floor under it takes a branching
//! burn and a scorch, and the far end gets a shell of ionised air (the reference's
//! `ThunderAbility`).
//!
//! The whole path is in the shader: a cast keeps one number, its seed, and every metre, radian
//! and second comes from the settings each frame.

use std::f32::consts::PI;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::lightning::{BoltPass, BoltState, lightning_shape, lightning_uniforms};
use crate::math::{ease, lerp, saturate};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry};
use crate::settings::{SpellbookSettings, Thunder as Settings};
use crate::uniforms::Uniforms;

/// The most filaments a bolt.
const MAX_STRANDS: usize = 24;
/// Samples along one filament: how fine a kink can be.
const NODES: usize = 72;
/// How many points along the bolt one frame's sparks are split between.
const SPARK_BATCHES: usize = 6;

pub struct Thunder {
    /// The halo, then the core: two passes over the same filaments.
    bolts: [(ShapeId, BoltPass); 2],
    /// Rolled a cast, so no two bolts draw the same shape.
    seed: f32,
    strand_count: usize,
    /// Metres of the front's travel already paid out in ground burns.
    burn_distance: f32,
    /// The light's guttering, from the settings.
    light_flicker: f32,
    light_flicker_speed: f32,
    sparks: ParticleId,
    motes: ParticleId,
    smoke: ParticleId,
    debris: ParticleId,
    spark_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    debris_emitter: RateEmitter,
}

/// Where the bolt leaves the caster: a hand, not the floor the cast is aimed along.
fn hand_point(c: &Settings, cast: &CastCtx) -> Vec3 {
    (cast.origin + cast.direction * c.hand_forward + cast.side * c.hand_side).with_y(c.hand_height)
}

/// Where it lands.
fn impact_point(c: &Settings, cast: &CastCtx) -> Vec3 {
    cast.point_at(1.0).with_y(c.end_height)
}

/// A point on the bolt's axis at `s` along it (0 to 1): the shader's first stage, so what's
/// spawned here sits on the bolt that's drawn.
fn axis_point(c: &Settings, cast: &CastCtx, s: f32) -> Vec3 {
    let t = saturate(s);
    let p = cast.origin + cast.direction * lerp(c.hand_forward, cast.length, t) + cast.side * (c.hand_side * (1.0 - t));
    p.with_y(lerp(c.hand_height, c.end_height, t) + c.sag * (t * PI).sin())
}

/// Half the bundle's width at `s`, in metres: how far sparks may be thrown.
fn bundle_radius(c: &Settings, s: f32) -> f32 {
    lerp(c.spread_near, c.spread, saturate(s).powf(c.spread_curve.max(0.01)))
}

impl Thunder {
    /// The settings and the cast's state into both passes of the bolt and the particle systems.
    /// `fade`: 1 while the bolt is lit, falling to 0 as it blows out.
    fn sync_uniforms(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.strand_count = (c.strands.round() as usize).clamp(1, MAX_STRANDS);
        self.light_flicker = c.light_flicker;
        self.light_flicker_speed = c.light_flicker_speed;
        let state = BoltState {
            origin: hand_point(c, cast),
            target: impact_point(c, cast),
            side: cast.side,
            progress: if cast.phase == CastPhase::Travel { cast.u } else { 1.0 },
            fade,
            seed: self.seed,
            strands: self.strand_count as f32,
        };
        for (id, pass) in self.bolts {
            let shape = fx.shapes.get_mut(id);
            lightning_uniforms(pass, &state, c, g).set(shape);
            shape.visible = true;
        }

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

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(c.color_mote_a, c.color_mote_b, c.color_mote_c, Some(c.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, c.mote_rise, 0.0);
        motes.u.size_scale = c.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = c.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 0.9 * g.glow;
        motes.u.turbulence = c.mote_turbulence * g.turbulence;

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

    /// The flash at the caster's hand as the bolt leaves it.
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
            color_a: Some(c.color_muzzle_a),
            color_b: Some(c.color_muzzle_b),
            color_c: Some(c.color_muzzle_c),
            ..default()
        });

        fx.emit(self.sparks, (40.0 * g.particle_count).round() as usize, Emit { position: hand, radius: 0.18, direction: Some(cast.direction), speed: c.spark_speed * 1.5, speed_variance: 0.8, spread: 0.85, size: 0.2, size_variance: 0.7, life: c.spark_lifetime, life_variance: 0.5, spin: 0.0, ..default() });

        fx.flash(c.color_cast_flash, c.cast_flash * g.explosion_intensity);
        cast.light_boost = c.light_intensity * 0.8 * g.explosion_intensity;
    }

    /// Sparks, motes, smoke and debris shed along the bolt. `scale` (0 to 1) thins them once the
    /// bolt is only holding.
    fn bolt_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        // Only the drawn part of the bolt throws anything.
        let reach = if cast.phase == CastPhase::Travel { cast.u.max(0.02) } else { 1.0 };

        let mut spark_count = (self.spark_emitter.tick(dt, c.spark_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if spark_count > 0 {
            let mut emit = Emit { direction: Some((cast.direction * 0.45).with_y(0.55).normalize()), speed: c.spark_speed, speed_variance: 0.85, spread: 1.0, size: 0.16, size_variance: 0.7, life: c.spark_lifetime, life_variance: 0.55, spin: 0.0, ..default() };
            // The frame's sparks are spread over several points along the bolt: one origin makes
            // every batch a starburst.
            let batches = spark_count.min(SPARK_BATCHES);
            let per = spark_count.div_ceil(batches);
            while spark_count > 0 {
                let s = fx.rand_range(0.05, 1.0) * reach;
                emit.position = axis_point(c, cast, s);
                emit.radius = bundle_radius(c, s) * 1.1 + 0.05;
                fx.emit(self.sparks, per.min(spark_count), emit);
                spark_count = spark_count.saturating_sub(per);
            }
        }

        let mote_count = (self.mote_emitter.tick(dt, c.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let s = fx.rand() * reach;
            fx.emit(self.motes, mote_count, Emit { position: axis_point(c, cast, s), radius: bundle_radius(c, s) * 1.6 + 0.2, direction: Some(Vec3::Y), speed: c.mote_speed, speed_variance: 0.8, spread: 1.0, size: 0.08, size_variance: 0.6, life: c.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
        }

        let smoke_count = (self.smoke_emitter.tick(dt, c.smoke_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            // Smoke comes off the floor, not the bolt: it's the scorch burning.
            let position = cast.point_at(fx.rand() * reach).with_y(0.15);
            fx.emit(self.smoke, smoke_count, Emit { position, radius: c.scorch_radius * 2.5, direction: Some(Vec3::Y), speed: c.smoke_speed, speed_variance: 0.7, spread: 0.9, size: 0.8, size_variance: 0.5, life: c.smoke_lifetime, life_variance: 0.4, spin: 0.4, ..default() });
        }

        let debris_count = (self.debris_emitter.tick(dt, c.debris_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if debris_count > 0 {
            let position = cast.point_at(fx.rand() * reach).with_y(0.06);
            fx.emit(self.debris, debris_count, Emit { position, radius: c.scorch_radius * 1.8, direction: Some((cast.direction * 0.3).with_y(1.0).normalize()), speed: c.debris_speed, speed_variance: 0.75, spread: 0.8, size: 0.1, size_variance: 0.7, life: c.debris_lifetime, life_variance: 0.5, spin: 8.0, ..default() });
        }
    }

    /// Burns laid on the floor as the strike front passes over it.
    fn ground_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx) {
        let step = 1.0 / c.arc_rate.max(0.05);
        while cast.front - self.burn_distance >= step {
            self.burn_distance += step;
            let s = saturate(self.burn_distance / cast.length);
            let mut position = cast.point_at(s);
            // Off the axis, so the marks don't read as a dotted line.
            let wander = bundle_radius(c, s) * 0.8;
            position.x += cast.side.x * fx.rand_range(-wander, wander);
            position.z += cast.side.z * fx.rand_range(-wander, wander);

            let radius = c.arc_radius * fx.rand_range(0.7, 1.2);
            fx.decal(DecalType::Arc, position, DecalOptions { radius, life: c.arc_life, width: c.arc_branches, intensity: c.arc_intensity, color_a: Some(c.color_ember), color_b: Some(c.color_arc), ..default() });
            let radius = c.scorch_radius * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::Scorch, position, DecalOptions { radius, life: c.scorch_life, intensity: c.scorch_intensity, color_a: Some(c.color_scorch), color_b: Some(c.color_ember), height: 0.015, ..default() });
        }
    }
}

impl Ability for Thunder {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let bolts = [BoltPass::Glow, BoltPass::Core].map(|pass| (fx.shapes.add(lightning_shape(pass, NODES, MAX_STRANDS)), pass));

        // Sparks: streaks stretched along their velocity, under gravity.
        let sparks = fx.particles.get("thunder.sparks", ParticleOptions { capacity: 4000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.4;
        u.end_size = 0.25;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        // The slow ionised motes that hang in the air around the bolt.
        let motes = fx.particles.get("thunder.motes", ParticleOptions { capacity: 2400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.6;
        u.end_size = 0.15;
        u.size_in = 0.06;
        u.fade_in = 0.08;
        u.fade_out = 0.4;

        // Haze off the scorched floor: not added light, so it hides what's behind it.
        let smoke = fx.particles.get("thunder.smoke", ParticleOptions { capacity: 2000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.8;
        u.end_size = 3.0;
        u.size_in = 0.12;
        u.fade_in = 0.16;
        u.fade_out = 0.3;

        // Chips blown off the floor under the strike.
        let debris = fx.particles.get("thunder.debris", ParticleOptions { capacity: 1600, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(debris).u;
        u.drag = 0.25;
        u.end_size = 0.8;
        u.fade_out = 0.7;

        Thunder {
            bolts,
            seed: 0.0,
            strand_count: 1,
            burn_distance: 0.0,
            light_flicker: 0.0,
            light_flicker_speed: 1.0,
            sparks,
            motes,
            smoke,
            debris,
            spark_emitter: RateEmitter::default(),
            mote_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            debris_emitter: RateEmitter::default(),
        }
    }

    /// Two passes over the same filaments.
    fn instance_count(&self) -> usize {
        self.strand_count * self.bolts.len()
    }

    /// The bolt holds after it lands, then blows out.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Lightning gutters: a hard stutter, on the clock the bolt's own flicker runs on.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let step = (c.age * self.light_flicker_speed.max(1.0)).floor() as f64;
        let noise = ((step * 127.1).sin() * 43758.5453).abs().fract() as f32;
        1.0 - saturate(self.light_flicker) * noise
    }

    fn on_spawn(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        self.spark_emitter.reset();
        self.mote_emitter.reset();
        self.smoke_emitter.reset();
        self.debris_emitter.reset();
        self.burn_distance = 0.0;
        // The one thing a cast keeps.
        self.seed = fx.rand() * 100.0;

        self.sync_uniforms(c, cast, fx, 1.0);
        self.muzzle_fx(c, cast, fx);
    }

    fn on_travel(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_uniforms(c, cast, fx, 1.0);
        // The light rides the bolt's tip, not the floor under it.
        cast.position = axis_point(c, cast, cast.u);
        self.bolt_fx(c, cast, fx, dt, 1.0);
        self.ground_fx(c, cast, fx);
        fx.rumble(c.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let end = impact_point(c, cast);

        // The shell of ionised air.
        fx.burst(BurstMode::Storm, end, BurstOptions {
            radius: c.burst_size * 0.2,
            end_radius: c.burst_size * g.explosion_intensity,
            life: 0.7,
            intensity: c.burst_intensity,
            opacity: 0.9,
            fresnel: 1.6,
            displace: 0.6,
            squash: 0.8,
            color_a: Some(c.color_burst_a),
            color_b: Some(c.color_burst_b),
            color_c: Some(c.color_burst_c),
            ..default()
        });

        // The ring that snaps outward across the floor.
        let ground = cast.point_at(1.0);
        fx.decal(DecalType::Shockwave, ground, DecalOptions { radius: c.shock_radius * g.explosion_intensity, life: 0.6, width: 0.05, intensity: 1.0, color_a: Some(c.color_shock_a), color_b: Some(c.color_shock_b), ..default() });

        // A wide burn where it grounded out.
        fx.decal(DecalType::Arc, ground, DecalOptions { radius: c.arc_radius * 2.4, life: c.arc_life * 1.6, width: c.arc_branches, intensity: c.arc_intensity, color_a: Some(c.color_ember), color_b: Some(c.color_arc), ..default() });
        fx.decal(DecalType::Scorch, ground, DecalOptions { radius: c.scorch_radius * 2.6, life: c.scorch_life * 1.4, intensity: c.scorch_intensity * 1.3, color_a: Some(c.color_scorch), color_b: Some(c.color_ember), height: 0.015, ..default() });

        // Sparks and chips blown out of the strike.
        let mut emit = Emit {
            position: end,
            radius: 0.3,
            direction: Some((cast.direction * 0.5).with_y(0.7).normalize()),
            speed: c.spark_speed * 2.2,
            speed_variance: 0.85,
            spread: 1.0,
            size: 0.22,
            size_variance: 0.8,
            life: c.spark_lifetime * 1.5,
            life_variance: 0.6,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.sparks, (c.burst_sparks * g.particle_count).round() as usize, emit);

        emit.position = ground;
        emit.radius = c.scorch_radius * 2.0;
        emit.direction = Some(Vec3::Y);
        emit.speed = c.debris_speed * 1.8;
        emit.spread = 0.85;
        emit.size = 0.14;
        emit.life = c.debris_lifetime * 1.3;
        emit.spin = 10.0;
        fx.emit(self.debris, (c.burst_debris * g.particle_count).round() as usize, emit);

        emit.speed = c.smoke_speed * 2.2;
        emit.spread = 1.0;
        emit.size = 1.5;
        emit.life = c.smoke_lifetime * 1.3;
        emit.spin = 0.5;
        fx.emit(self.smoke, (45.0 * g.particle_count).round() as usize, emit);

        fx.shake(c.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(c.color_flash, c.impact_flash * g.explosion_intensity);
        cast.light_boost = c.light_intensity * 1.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0 to 1 while the bolt holds, then 1 to 2 while it blows out: it hangs on and
        // then goes.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync_uniforms(c, cast, fx, fade);

        // The light stays at the impact point once the front has arrived.
        cast.position = axis_point(c, cast, 1.0);

        // Thinned as it dies, but it keeps throwing sparks until it lets go.
        self.bolt_fx(c, cast, fx, dt, fade * if t <= 1.0 { 0.6 } else { 0.35 });
    }

    fn on_destroy(&mut self, _c: &Settings, _cast: &mut CastCtx, fx: &mut Fx) {
        self.strand_count = 1;
        for (id, _) in self.bolts {
            fx.shapes.get_mut(id).visible = false;
        }
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Thunder>("thunder");
}
