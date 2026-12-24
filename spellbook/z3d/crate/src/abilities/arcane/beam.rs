//! Nova Beam: a charge gathered in the hands, then a column of light let out along the aimed
//! line that holds there burning. The wind-up pulls motes inward into the charge; the release
//! shoves the air out of the way; the column sheds sparks dragged downrange, burns the floor
//! under it, and keeps drilling its far end (sparks thrown back up the line, pressure shells,
//! dust and shock rings) until it pinches to a thread and blinks out (the reference's
//! `BeamAbility`).
//!
//! The whole column is in the shader: a cast keeps one number, its seed, and every metre, radian
//! and second comes from the settings each frame.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::geometry::{create_beam_ring_geometry, create_beam_tube_geometry, create_bolt_ribbon_geometry};
use crate::materials::beam::{BeamPass, BeamState, beam_orb_mesh, beam_shape, beam_uniforms};
use crate::math::{ease, lerp, saturate, smoothstep};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry};
use crate::settings::{Beam as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;

/// The most ribbons spiralling around a column, and the most shock discs.
const MAX_COILS: usize = 8;
const MAX_RINGS: usize = 12;
/// Samples along the column and facets around it.
const TUBE_NODES: usize = 96;
const TUBE_SIDES: usize = 26;
/// Samples along one coil: enough to keep a tight spiral round.
const COIL_NODES: usize = 128;
const RING_SEGMENTS: usize = 44;
/// How many points along the column one frame's sparks are split between.
const SPARK_BATCHES: usize = 5;

pub struct Beam {
    /// The halo, the shell and the core over the tube; then the coils, the discs and the charge.
    passes: [(ShapeId, BeamPass); 6],
    /// Rolled a cast, so no two beams streak alike.
    seed: f32,
    coil_count: usize,
    ring_count: usize,
    /// How many ribbons and discs the meshes hold now.
    built_coils: usize,
    built_rings: usize,
    /// The release has happened.
    fired: bool,
    /// Metres of the front's travel already paid out in ground burns.
    burn_distance: f32,
    /// The light's breathing, from the settings.
    light_pulse: f32,
    light_pulse_speed: f32,
    /// A second light, at the hands.
    muzzle_light: Option<usize>,
    sparks: ParticleId,
    motes: ParticleId,
    smoke: ParticleId,
    debris: ParticleId,
    spark_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    intake_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    debris_emitter: RateEmitter,
    splash_emitter: RateEmitter,
    pulse_emitter: RateEmitter,
    dust_emitter: RateEmitter,
    shock_emitter: RateEmitter,
}

/// The wind-up, 0 to 1.
fn charge(c: &Settings, cast: &CastCtx) -> f32 {
    saturate(cast.age / c.charge.max(0.01))
}

/// Where the column leaves the caster: the hands, not the floor the cast is aimed along.
fn hand_point(c: &Settings, cast: &CastCtx) -> Vec3 {
    (cast.origin + cast.direction * c.hand_forward + cast.side * c.hand_side).with_y(c.hand_height)
}

/// Where it lands.
fn impact_point(c: &Settings, cast: &CastCtx) -> Vec3 {
    cast.point_at(1.0).with_y(c.end_height)
}

/// A point on the column's axis at `s` along it (0 to 1): the shader's, without its drift.
fn axis_point(c: &Settings, cast: &CastCtx, s: f32) -> Vec3 {
    let t = saturate(s);
    let p = cast.origin + cast.direction * lerp(c.hand_forward, cast.length, t) + cast.side * (c.hand_side * (1.0 - t));
    p.with_y(lerp(c.hand_height, c.end_height, t))
}

/// The column's half-width at `s`, in metres: the shader's, without its throb, so what's thrown
/// off it starts on its surface.
fn beam_radius(c: &Settings, s: f32) -> f32 {
    let t = saturate(s);
    let r = lerp(c.radius_near, c.radius, t.powf(c.radius_curve.max(0.01)));
    r * (1.0 + c.flare * smoothstep(1.0 - c.flare_width.max(1e-3), 1.0, t))
}

/// A direction out from the column, `angle` around it.
fn radial_at(cast: &CastCtx, angle: f32) -> Vec3 {
    (cast.side * angle.cos() + Vec3::Y * angle.sin()).normalize()
}

impl Beam {
    /// The settings and the cast's state into all six passes, the hands' light and the particle
    /// systems. `fade`: 1 while the beam is lit, falling to 0 as it dies; `width_fade`: the same
    /// for the column's width, which goes to a thread faster than it dims.
    fn sync_uniforms(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32, fade: f32, width_fade: f32) {
        let g = fx.g;
        self.light_pulse = c.light_pulse;
        self.light_pulse_speed = c.light_pulse_speed;
        self.coil_count = (c.coils.round() as usize).clamp(1, MAX_COILS);
        self.ring_count = (c.rings.round() as usize).clamp(1, MAX_RINGS);

        let wound = charge(c, cast);
        // The charge: placed and sized here, shaded in the shader.
        let swell = 1.0 + c.orb_throb * (cast.age * c.orb_throb_speed * TAU).sin();
        let size = c.orb_size * (0.28 + 0.72 * ease::out_cubic(wound)) * swell * width_fade;
        let state = BeamState {
            origin: hand_point(c, cast),
            target: impact_point(c, cast),
            side: cast.side,
            progress: if cast.phase == CastPhase::Travel { cast.u } else { 1.0 },
            fade,
            width_fade,
            charge: wound,
            seed: self.seed,
            coils: self.coil_count as f32,
            rings: self.ring_count as f32,
            orb_size: size.max(0.01),
        };

        for (id, pass) in self.passes {
            let shape = fx.shapes.get_mut(id);
            // Only the ribbons and discs the settings ask for are in the mesh.
            if pass == BeamPass::Coil && self.built_coils != self.coil_count {
                shape.set_mesh(create_bolt_ribbon_geometry(COIL_NODES, self.coil_count));
                self.built_coils = self.coil_count;
            }
            if pass == BeamPass::Ring && self.built_rings != self.ring_count {
                shape.set_mesh(create_beam_ring_geometry(self.ring_count, RING_SEGMENTS));
                self.built_rings = self.ring_count;
            }
            beam_uniforms(pass, &state, c, g).set(shape);
            shape.visible = true;
        }

        fx.lights.set(self.muzzle_light, state.origin + Vec3::Y * cast.floor, c.light_color, c.muzzle_light_intensity * wound * fade, c.muzzle_light_radius, dt, g);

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
        motes.u.glow = 1.1 * g.glow;
        motes.u.turbulence = c.mote_turbulence * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(c.color_smoke_a, c.color_smoke_b, c.color_smoke_c, Some(c.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, c.smoke_rise, 0.0);
        smoke.u.size_scale = c.smoke_size * g.particle_size;
        smoke.u.life_scale = c.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = c.smoke_speed * g.particle_speed;
        smoke.u.opacity = c.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.4 * g.turbulence;

        let debris = fx.particles.sys(self.debris);
        debris.set_gradient(c.color_debris_a, c.color_debris_b, c.color_debris_c, Some(c.color_debris_d));
        debris.u.gravity = Vec3::new(0.0, c.debris_gravity, 0.0);
        debris.u.size_scale = c.debris_size * g.particle_size * 7.0;
        debris.u.life_scale = g.particle_lifetime;
        debris.u.speed_scale = g.particle_speed;
        debris.u.opacity = g.opacity;
    }

    /// The wind-up: light pulled inward out of the air and swallowed by the charge. The motes the
    /// column sheds later, thrown the other way: started on a shell around the hands, heading at
    /// them, in small batches with headings of their own (one heading a frame reads as a stream).
    fn intake_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let wound = charge(c, cast);
        let mut count = (self.intake_emitter.tick(dt, c.intake_rate * (0.35 + wound), g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let hand = hand_point(c, cast);
        // The shell tightens as the charge fills, so the intake closes in.
        let shell = c.intake_radius * lerp(1.0, 0.45, wound);
        let mut emit = Emit { radius: 0.12, speed: c.intake_speed, speed_variance: 0.35, spread: 0.12, size: 0.09, size_variance: 0.6, life: shell / c.intake_speed.max(0.5) * 1.5, life_variance: 0.3, spin: 0.0, ..default() };
        let per = ((count as f32 / 6.0).round() as usize).max(1);
        while count > 0 {
            let theta = fx.rand() * TAU;
            let phi = fx.rand_range(-1.0, 1.0).acos();
            let s = phi.sin();
            let dir = Vec3::new(s * theta.cos(), phi.cos() * 0.7, s * theta.sin()).normalize();
            emit.position = hand + dir * (shell * fx.rand_range(0.7, 1.15));
            emit.direction = Some(-dir);
            fx.emit(self.motes, per.min(count), emit);
            count = count.saturating_sub(per);
        }
    }

    /// The release: the charge lets go and the column is thrown out of it.
    fn release_fx(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = hand_point(c, cast);

        // A pressure shell, not a fireball: nothing burns here, the air is shoved out of the way.
        fx.burst(BurstMode::Air, hand, BurstOptions {
            radius: c.muzzle_size * 0.2,
            end_radius: c.muzzle_size * g.explosion_intensity,
            life: 0.4,
            intensity: c.muzzle_intensity,
            opacity: 0.9,
            fresnel: 2.0,
            displace: 0.35,
            color_a: Some(c.color_burst_a),
            color_b: Some(c.color_burst_c),
            ..default()
        });

        // The same shove across the floor at the caster's feet.
        fx.decal(DecalType::Shockwave, cast.origin, DecalOptions { radius: c.muzzle_size * 2.2 * g.explosion_intensity, life: 0.5, width: 0.06, intensity: 0.9, color_a: Some(c.color_shock_a), color_b: Some(c.color_shock_b), ..default() });

        fx.emit(self.sparks, (70.0 * g.particle_count).round() as usize, Emit { position: hand, radius: 0.22, direction: Some(cast.direction), speed: c.spark_speed * 1.8, speed_variance: 0.8, spread: 0.7, size: 0.2, size_variance: 0.7, life: c.spark_lifetime, life_variance: 0.5, spin: 0.0, ..default() });

        fx.flash(c.color_cast_flash, c.cast_flash * g.explosion_intensity);
        fx.shake(c.impact_shake * 0.45 * g.explosion_intensity * g.camera_shake);
        cast.light_boost = c.light_intensity * 0.7 * g.explosion_intensity;
    }

    /// What the column sheds along its length. `scale` (0 to 1) thins it as the beam collapses.
    fn column_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        // Only the drawn part of the column throws anything.
        let reach = if cast.phase == CastPhase::Travel { cast.u.max(0.02) } else { 1.0 };

        let mut spark_count = (self.spark_emitter.tick(dt, c.spark_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if spark_count > 0 {
            let mut emit = Emit { speed: c.spark_speed, speed_variance: 0.8, spread: 0.35, size: 0.15, size_variance: 0.7, life: c.spark_lifetime, life_variance: 0.55, spin: 0.0, ..default() };
            let per = spark_count.div_ceil(spark_count.min(SPARK_BATCHES));
            while spark_count > 0 {
                let s = fx.rand_range(0.04, 1.0) * reach;
                let radius = beam_radius(c, s);
                let radial = radial_at(cast, fx.rand() * TAU);
                emit.position = axis_point(c, cast, s) + radial * (radius * fx.rand_range(0.8, 1.25));
                emit.radius = radius * 0.3;
                // Thrown off the surface, then dragged downrange by the flow: pressure, where a
                // bolt's sparks fall.
                emit.direction = Some((radial + cast.direction * c.spark_forward).normalize());
                fx.emit(self.sparks, per.min(spark_count), emit);
                spark_count = spark_count.saturating_sub(per);
            }
        }

        let mote_count = (self.mote_emitter.tick(dt, c.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let s = fx.rand() * reach;
            fx.emit(self.motes, mote_count, Emit { position: axis_point(c, cast, s), radius: beam_radius(c, s) * 2.2, direction: Some((cast.direction * 0.5).with_y(0.7).normalize()), speed: c.mote_speed, speed_variance: 0.8, spread: 0.9, size: 0.09, size_variance: 0.6, life: c.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
        }

        let smoke_count = (self.smoke_emitter.tick(dt, c.smoke_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            // Steam comes off the floor, not the column, blown out sideways from under it.
            let s = fx.rand() * reach;
            let position = cast.point_at(s).with_y(0.12);
            let mut radial = radial_at(cast, fx.rand_range(0.0, TAU));
            radial.y = radial.y.abs() * 0.35;
            fx.emit(self.smoke, smoke_count, Emit { position, radius: c.scorch_radius * 1.6, direction: Some(radial.normalize()), speed: c.smoke_speed, speed_variance: 0.7, spread: 0.55, size: 0.9, size_variance: 0.5, life: c.smoke_lifetime, life_variance: 0.4, spin: 0.4, ..default() });
        }

        let debris_count = (self.debris_emitter.tick(dt, c.debris_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if debris_count > 0 {
            let position = cast.point_at(fx.rand() * reach).with_y(0.06);
            fx.emit(self.debris, debris_count, Emit { position, radius: c.scorch_radius * 1.4, direction: Some((cast.direction * 0.35).with_y(1.0).normalize()), speed: c.debris_speed, speed_variance: 0.75, spread: 0.8, size: 0.1, size_variance: 0.7, life: c.debris_lifetime, life_variance: 0.5, spin: 9.0, ..default() });
        }
    }

    /// Burns laid on the floor as the leading edge passes over it.
    fn ground_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx) {
        let step = 1.0 / c.scorch_rate.max(0.05);
        while cast.front - self.burn_distance >= step {
            self.burn_distance += step;
            let s = saturate(self.burn_distance / cast.length);
            let mut position = cast.point_at(s);
            // Off the axis, so the line doesn't read as a row of stamps.
            let wander = beam_radius(c, s) * 0.5;
            position.x += cast.side.x * fx.rand_range(-wander, wander);
            position.z += cast.side.z * fx.rand_range(-wander, wander);

            let radius = c.scorch_radius * fx.rand_range(0.8, 1.3);
            fx.decal(DecalType::Scorch, position, DecalOptions { radius, life: c.scorch_life, intensity: c.scorch_intensity, color_a: Some(c.color_scorch), color_b: Some(c.color_ember), height: 0.015, ..default() });
        }
    }

    /// What the far end does while the beam stands on it: an impact that keeps happening. Sparks
    /// thrown back up the beam, pressure shells shed off the burning point, dust and shock rings
    /// pushed out across the floor. `scale` (0 to 1) thins it as the beam collapses.
    fn burn_fx(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let end = impact_point(c, cast);
        let ground = cast.point_at(1.0);

        let splash = (self.splash_emitter.tick(dt, c.splash_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if splash > 0 {
            // Back up the line and upward: the wash off something being drilled, not an
            // explosion leaving it.
            fx.emit(self.sparks, splash, Emit { position: end, radius: beam_radius(c, 1.0) * 0.7, direction: Some((cast.direction * -0.65).with_y(0.75).normalize()), speed: c.spark_speed * 1.4, speed_variance: 0.9, spread: 0.95, size: 0.18, size_variance: 0.8, life: c.spark_lifetime * 1.2, life_variance: 0.6, spin: 0.0, ..default() });
        }

        if self.pulse_emitter.tick(dt, c.pulse_rate * scale, g) > 0 {
            fx.burst(BurstMode::Air, end, BurstOptions {
                radius: c.pulse_size * 0.25,
                end_radius: c.pulse_size * g.explosion_intensity,
                life: 0.45,
                intensity: c.pulse_intensity,
                opacity: 0.8,
                fresnel: 2.2,
                displace: 0.3,
                squash: 0.85,
                color_a: Some(c.color_burst_a),
                color_b: Some(c.color_burst_c),
                ..default()
            });
            cast.light_boost = cast.light_boost.max(c.light_intensity * 0.2 * g.explosion_intensity);
        }

        if self.dust_emitter.tick(dt, c.dust_rate * scale, g) > 0 {
            let radius = c.dust_radius * fx.rand_range(0.75, 1.15);
            fx.decal(DecalType::DustRing, ground, DecalOptions { radius, life: c.dust_life, intensity: 0.7, color_a: Some(c.color_dust_a), color_b: Some(c.color_dust_b), height: 0.02, ..default() });
        }

        if self.shock_emitter.tick(dt, c.shock_rate * scale, g) > 0 {
            fx.decal(DecalType::Shockwave, ground, DecalOptions { radius: c.shock_radius * 0.55 * g.explosion_intensity, life: 0.45, width: 0.04, intensity: 0.8, color_a: Some(c.color_shock_a), color_b: Some(c.color_shock_b), ..default() });
        }
    }
}

impl Ability for Beam {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let passes = [BeamPass::Halo, BeamPass::Shell, BeamPass::Core, BeamPass::Coil, BeamPass::Ring, BeamPass::Orb].map(|pass| {
            let mesh = match pass {
                BeamPass::Coil => create_bolt_ribbon_geometry(COIL_NODES, MAX_COILS),
                BeamPass::Ring => create_beam_ring_geometry(MAX_RINGS, RING_SEGMENTS),
                BeamPass::Orb => beam_orb_mesh(),
                _ => create_beam_tube_geometry(TUBE_NODES, TUBE_SIDES),
            };
            (fx.shapes.add(beam_shape(pass, mesh)), pass)
        });

        // Sparks: streaks stretched along their velocity. Less gravity than a bolt's and more
        // drag: they're stripped off a pressurised column and smeared downrange.
        let sparks = fx.particles.get("beam.sparks", ParticleOptions { capacity: 5000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.5;
        u.end_size = 0.2;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.4;

        // Motes: pulled into the charge during the wind-up, shed by the column afterwards.
        let motes = fx.particles.get("beam.motes", ParticleOptions { capacity: 3600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.1;
        u.end_size = 0.12;
        u.size_in = 0.05;
        u.fade_in = 0.07;
        u.fade_out = 0.35;

        // Steam off the burnt floor: not added light, so it hides what's behind it.
        let smoke = fx.particles.get("beam.smoke", ParticleOptions { capacity: 2200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.7;
        u.end_size = 3.2;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.3;

        // Chips blown off the floor under the column.
        let debris = fx.particles.get("beam.debris", ParticleOptions { capacity: 1800, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(debris).u;
        u.drag = 0.25;
        u.end_size = 0.8;
        u.fade_out = 0.7;

        Beam {
            passes,
            seed: 0.0,
            coil_count: 1,
            ring_count: 1,
            built_coils: MAX_COILS,
            built_rings: MAX_RINGS,
            fired: false,
            burn_distance: 0.0,
            light_pulse: 0.0,
            light_pulse_speed: 1.0,
            muzzle_light: None,
            sparks,
            motes,
            smoke,
            debris,
            spark_emitter: RateEmitter::default(),
            mote_emitter: RateEmitter::default(),
            intake_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            debris_emitter: RateEmitter::default(),
            splash_emitter: RateEmitter::default(),
            pulse_emitter: RateEmitter::default(),
            dust_emitter: RateEmitter::default(),
            shock_emitter: RateEmitter::default(),
        }
    }

    /// The three tube passes and the charge, a ribbon a coil and a disc a ring.
    fn instance_count(&self) -> usize {
        4 + self.coil_count + self.ring_count
    }

    /// The beam is held: it burns for its lifetime after the front lands, then collapses.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// The light breathes with the column: a steady throb, not a bolt's stutter.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - self.light_pulse * (0.5 - 0.5 * (c.age * self.light_pulse_speed * TAU).cos())
    }

    /// The front holds at the caster through the wind-up, then goes.
    fn advance(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) -> bool {
        let wind_up = s.charge.max(0.0);
        if c.age < wind_up {
            return false;
        }
        let speed = s.speed * fx.g.speed;
        let since = c.age - wind_up;
        c.front += speed * ease::out_quad(saturate(since / 0.05)) * dt;
        let before = c.u;
        c.u = saturate(c.front / c.length);
        c.position = c.point_at(c.u);
        c.u >= 1.0 && before < 1.0
    }

    fn on_spawn(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        self.spark_emitter.reset();
        self.mote_emitter.reset();
        self.intake_emitter.reset();
        self.smoke_emitter.reset();
        self.debris_emitter.reset();
        self.splash_emitter.reset();
        self.pulse_emitter.reset();
        self.dust_emitter.reset();
        self.shock_emitter.reset();
        self.burn_distance = 0.0;
        self.fired = false;
        // The one thing a cast keeps.
        self.seed = fx.rand() * 100.0;

        self.muzzle_light = fx.lights.acquire();
        self.sync_uniforms(c, cast, fx, 0.0, 1.0, 1.0);
    }

    fn on_travel(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        self.sync_uniforms(c, cast, fx, dt, 1.0, 1.0);

        if cast.age < c.charge {
            // Still winding up: the light is at the caster, not down the empty line.
            cast.position = hand_point(c, cast);
            self.intake_fx(c, cast, fx, dt);
            fx.rumble(c.charge_shake * charge(c, cast) * g.camera_shake, dt);
            return;
        }

        if !self.fired {
            self.fired = true;
            self.release_fx(c, cast, fx);
        }

        // The light rides the leading edge, not the floor under it.
        cast.position = axis_point(c, cast, cast.u);
        self.column_fx(c, cast, fx, dt, 1.0);
        self.ground_fx(c, cast, fx);
        fx.rumble(c.rumble * g.camera_shake, dt);
    }

    fn on_impact(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let end = impact_point(c, cast);
        let ground = cast.point_at(1.0);

        // The shell of compressed air where it grounded out.
        fx.burst(BurstMode::Storm, end, BurstOptions {
            radius: c.burst_size * 0.18,
            end_radius: c.burst_size * g.explosion_intensity,
            life: 0.75,
            intensity: c.burst_intensity,
            opacity: 0.9,
            fresnel: 1.8,
            displace: 0.5,
            squash: 0.85,
            color_a: Some(c.color_burst_a),
            color_b: Some(c.color_burst_b),
            color_c: Some(c.color_burst_c),
            ..default()
        });

        // The ring that snaps outward across the floor.
        fx.decal(DecalType::Shockwave, ground, DecalOptions { radius: c.shock_radius * g.explosion_intensity, life: 0.65, width: 0.05, intensity: 1.0, color_a: Some(c.color_shock_a), color_b: Some(c.color_shock_b), ..default() });

        // A wide scorch under the burning point.
        fx.decal(DecalType::Scorch, ground, DecalOptions { radius: c.scorch_radius * 3.2, life: c.scorch_life * 1.4, intensity: c.scorch_intensity * 1.4, color_a: Some(c.color_scorch), color_b: Some(c.color_ember), height: 0.015, ..default() });
        fx.decal(DecalType::DustRing, ground, DecalOptions { radius: c.dust_radius * 1.8, life: c.dust_life * 1.6, intensity: 0.85, color_a: Some(c.color_dust_a), color_b: Some(c.color_dust_b), height: 0.02, ..default() });

        // Sparks and chips blown out of the strike.
        let mut emit = Emit {
            position: end,
            radius: 0.35,
            direction: Some((cast.direction * -0.35).with_y(0.85).normalize()),
            speed: c.spark_speed * 2.4,
            speed_variance: 0.85,
            spread: 1.0,
            size: 0.24,
            size_variance: 0.8,
            life: c.spark_lifetime * 1.6,
            life_variance: 0.6,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.sparks, (c.burst_sparks * g.particle_count).round() as usize, emit);

        emit.position = ground;
        emit.radius = c.scorch_radius * 2.2;
        emit.direction = Some(Vec3::Y);
        emit.speed = c.debris_speed * 1.9;
        emit.spread = 0.85;
        emit.size = 0.14;
        emit.life = c.debris_lifetime * 1.3;
        emit.spin = 11.0;
        fx.emit(self.debris, (c.burst_debris * g.particle_count).round() as usize, emit);

        emit.speed = c.smoke_speed * 2.4;
        emit.spread = 1.0;
        emit.size = 1.4;
        emit.life = c.smoke_lifetime * 1.2;
        emit.spin = 0.5;
        fx.emit(self.smoke, (55.0 * g.particle_count).round() as usize, emit);

        fx.shake(c.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(c.color_flash, c.impact_flash * g.explosion_intensity);
        cast.light_boost = c.light_intensity * 1.2 * g.explosion_intensity;
    }

    fn on_fade(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let g = fx.g;
        // `t` runs 0 to 1 while the beam burns, then 1 to 2 while it collapses.
        let mut fade = 1.0;
        let mut width_fade = 1.0;
        if t > 1.0 {
            let k = saturate(t - 1.0);
            // Brightness hangs on and then goes; the width pinches early: the column snaps back
            // to a thread and blinks out.
            fade = 1.0 - ease::in_cubic(k);
            width_fade = (1.0 - ease::out_cubic(k) * 0.94).max(0.04);
        }
        self.sync_uniforms(c, cast, fx, dt, fade, width_fade);

        // The light stays on the burning point once the front has arrived.
        cast.position = axis_point(c, cast, 1.0);

        let scale = if t <= 1.0 { 1.0 } else { fade * 0.5 };
        self.column_fx(c, cast, fx, dt, scale * 0.85);
        self.burn_fx(c, cast, fx, dt, scale);
        if t <= 1.0 {
            fx.rumble(c.burn_shake * g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _c: &Settings, _cast: &mut CastCtx, fx: &mut Fx) {
        fx.lights.release(self.muzzle_light.take());
        self.coil_count = 1;
        self.ring_count = 1;
        for (id, _) in self.passes {
            fx.shapes.get_mut(id).visible = false;
        }
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Beam>("beam");
}
