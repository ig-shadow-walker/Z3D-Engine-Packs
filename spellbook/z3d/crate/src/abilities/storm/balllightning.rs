//! Fulminant Orb: a caged ball of current that walks downrange (the reference's
//! `BallLightningAbility`).
//!
//! The filaments orbit rather than radiate: great slow loops round a point, each on its own
//! inclined plane, so they pass in front of the orb and behind it. Inside the cage is a pressure
//! shell, nearly all rim; the cage is sized in multiples of that shell's live radius, so it opens
//! in step when the shell expands at the discharge. It travels at walking pace, bobbing and
//! drifting off the aim line, and lays a wake of burns on the floor. Now and then a spike earths
//! it; once it has landed the spike stays and a ring of ground current runs round the footprint.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, hash11, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Balllightning as Settings, SpellbookSettings};
use crate::shell_block;
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};

/// Samples along one filament: an orbit is a smooth curve with no corners to resolve.
const SAMPLES: usize = 72;

/// Filaments across the cage, the spike and the ring.
const CAPACITY: usize = 48;

/// Role slots on the shared strip, structural first: the capacity is handed out in role order,
/// so the cage can't be starved by the ring.
const ROLE_CAGE: usize = 0;
const ROLE_SPIKE: usize = 1;
const ROLE_RING: usize = 2;

pub struct Balllightning {
    paths: FilamentPaths,
    /// The pressure ball the cage is wrapped round.
    shell: Shell,
    motes: ParticleId,
    sparks: ParticleId,
    smoke: ParticleId,
    debris: ParticleId,
    mote_emitter: RateEmitter,
    spark_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    /// Rolled each cast so no two orbs wear the same cage.
    seed: f32,
    /// 0..1 of the discharge, from the phase clock.
    discharge: f32,
    /// When the orb landed, seconds of age; negative until it has.
    impact_at: f32,
    /// Metres of travel already paid out in wake burns.
    wake_distance: f32,
    /// The settings' hum, for the light.
    hum_rate: f32,
    hum_beat: f32,
    hum_depth: f32,
}

impl Balllightning {
    /// Where the orb is. The bob and the drift are worked out from the age, not accumulated.
    fn orb_point(s: &Settings, c: &CastCtx) -> Vec3 {
        let u = saturate(c.u);
        let mut out = c.point_at(u);
        // The forward and the lateral offset both ease out of the hand.
        out += c.direction * (s.hand_forward * (1.0 - u));
        out += c.side * (s.hand_side * (1.0 - u));
        out += c.side * ((c.age * s.wander_rate * TAU).sin() * s.wander_amp * u);
        out.y = lerp(s.hand_height, s.end_height, u) + (c.age * s.bob_rate * TAU).sin() * s.bob_amp;
        out
    }

    /// The earthing spike's brightness, 0 when there is none. The clock is cut into
    /// `earth_rate` slots a second and the slot's number decides; once the orb has landed the
    /// spike is permanent.
    fn spike_level(&self, s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Travel {
            return 1.0;
        }
        let rate = s.earth_rate.max(0.05);
        let slot = (c.age * rate).floor();
        if hash11(self.seed * 3.17 + slot * 61.7) >= saturate(s.earth_chance) {
            return 0.0;
        }
        let within = c.age * rate - slot;
        1.0 - saturate(within / s.earth_duty.max(0.02))
    }

    /// Where on the shell the current spike leaves.
    fn spike_from(&self, s: &Settings, c: &CastCtx) -> Vec3 {
        let rate = s.earth_rate.max(0.05);
        let slot = (c.age * rate).floor();
        let angle = hash11(self.seed + slot * 17.31) * TAU;
        let r = self.shell.radius();
        let mut out = Self::orb_point(s, c);
        out += c.side * (angle.cos() * r * s.spike_exit);
        out += c.direction * (angle.sin() * r * s.spike_exit);
        out.y -= r * s.spike_drop;
        out
    }

    fn look(s: &Settings, g: &SpellbookSettings) -> FilamentLook {
        FilamentLook {
            width: s.width,
            glow_width: s.glow_width,
            glow_opacity: s.glow_opacity,
            jitter: s.jitter,
            jitter_scale: s.jitter_scale,
            octaves: s.octaves,
            jitter_falloff: s.jitter_falloff,
            crawl: s.crawl,
            pinch: s.pinch,
            restrike: s.restrike,
            flicker: s.flicker,
            flicker_speed: s.flicker_speed,
            strand_flash: s.strand_flash,
            core_sharp: s.core_sharp,
            glow_falloff: s.glow_falloff,
            soft_fade: s.soft_fade,
            opacity: s.opacity,
            glow: s.glow,
            color_core: s.color_core,
            color_inner: s.color_inner,
            color_outer: s.color_outer,
            color_halo: s.color_halo,
            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        }
    }

    /// One frame of the orb: the shell, then the three roles, then the look. The shell goes
    /// first: two of the roles are sized in multiples of its radius, which only means this
    /// frame's once it has been synced. `fade`: 1 while lit, falling to 0 as it dies.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.hum_rate = s.hum_rate;
        self.hum_beat = s.hum_beat;
        self.hum_depth = s.hum_depth;

        let state = ShellState { origin: Some(Self::orb_point(s, c)), axis: Some(Vec3::Y), side: Some(c.side), span: c.length, t: self.discharge, fade, seed: self.seed };
        self.shell.sync(fx, &shell_block!(s, orb), &state);

        self.sync_cage(s, c, fade);
        self.sync_spike(s, c, fade);
        self.sync_ring(s, c, fade);
        self.paths.sync(fx, &Self::look(s, g), fade, self.seed);
    }

    /// The cage: loops round the orb. The pole is a point along the mean orbital axis, leaning
    /// along the heading by `orbit_lean` metres, which tips the whole cage into the travel.
    fn sync_cage(&mut self, s: &Settings, c: &CastCtx, fade: f32) {
        let count = (s.orbit_count * if self.impact_at < 0.0 { 1.0 } else { s.orbit_burst }).round();
        if count < 1.0 {
            self.paths.role(ROLE_CAGE).retire();
            return;
        }

        let orb = Self::orb_point(s, c);
        let pole = orb + c.direction * s.orbit_lean + Vec3::Y;

        let radius = self.shell.radius() * s.orbit_radius;
        self.paths
            .role(ROLE_CAGE)
            .set_count(count)
            .orbit(orb, pole, radius, s.orbit_arc, s.orbit_spin, s.orbit_wobble, s.orbit_tilt, s.orbit_tilt_spread, s.orbit_jitter)
            .style(s.orbit_kink, s.orbit_width, s.orbit_dim * fade, s.orbit_ground_damp)
            // Both ends loose and tapered.
            .ends(1.0, 1.0, 1.0, 1.0)
            .draw(2.0, 0.1, -1e4, 0.0);
    }

    /// The occasional earthing spike, and the permanent one after it lands.
    fn sync_spike(&mut self, s: &Settings, c: &CastCtx, fade: f32) {
        let level = self.spike_level(s, c);
        if level <= 0.0 {
            self.paths.role(ROLE_SPIKE).retire();
            return;
        }

        let grounded = self.impact_at >= 0.0;
        let count = (s.spike_strands * if grounded { s.spike_burst } else { 1.0 }).round().max(1.0);

        let from = self.spike_from(s, c);
        let mut to = from;
        // Never a zero-length line, even when the orb has sunk to the floor.
        to.y = s.spike_floor.min(from.y - 0.05);
        to += c.side * ((hash11(self.seed + 4.9) - 0.5) * 2.0 * s.spike_wander);

        self.paths
            .role(ROLE_SPIKE)
            .set_count(count)
            .line(from, to, s.spike_sag, s.spike_near, s.spike_spread, s.spike_curve, s.spike_twist, s.spike_twist_speed, s.spike_converge)
            .style(s.spike_kink, s.spike_width, s.spike_dim * level * fade, s.spike_ground_damp)
            .ends(0.0, 1.0, 0.0, 1.0)
            .draw(2.0, 0.12, s.spike_floor, s.spike_tip_glow);
    }

    /// The ring of ground current the discharge lays down: arcs travelling round the footprint.
    fn sync_ring(&mut self, s: &Settings, c: &CastCtx, fade: f32) {
        if self.impact_at < 0.0 || s.ring_count < 1.0 {
            self.paths.role(ROLE_RING).retire();
            return;
        }

        let since = c.age - self.impact_at;
        let grow = saturate(since / s.ring_grow.max(0.02));

        let from = c.point_at(1.0).with_y(s.ring_floor);
        let pole = from + Vec3::Y;

        let radius = self.shell.radius() * s.ring_radius;
        self.paths
            .role(ROLE_RING)
            .set_count(s.ring_count.round())
            .rim(from, pole, radius, s.ring_span, s.ring_speed, s.ring_lift, s.ring_jitter, s.ring_hug, s.ring_phase)
            .style(s.ring_kink, s.ring_width, s.ring_dim * fade, s.ring_ground_damp)
            .ends(1.0, 1.0, 1.0, 1.0)
            .draw(grow + s.ring_tip, s.ring_tip, s.ring_floor, s.ring_tip_glow);
    }

    /// The live gradients and scales of all four particle systems.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.glow * 0.5 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.glow * 0.6 * g.glow;
        sparks.u.stretch = s.spark_stretch;
        sparks.u.turbulence = 0.25 * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.35 * g.turbulence;

        let debris = fx.particles.sys(self.debris);
        debris.set_gradient(s.color_debris_a, s.color_debris_b, s.color_debris_c, Some(s.color_debris_d));
        debris.u.gravity = Vec3::new(0.0, s.debris_gravity, 0.0);
        debris.u.size_scale = s.debris_size * g.particle_size * 7.0;
        debris.u.life_scale = s.debris_lifetime * 0.5 * g.particle_lifetime;
        debris.u.speed_scale = g.particle_speed;
        debris.u.opacity = g.opacity;
    }

    /// Motes, sparks and smoke shed while the orb is alive. Motes are born on the shell, not at
    /// its centre. `scale`: thinned once the orb is only discharging.
    fn orb_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let radius = self.shell.radius();
        let orb = Self::orb_point(s, c);

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            fx.emit(
                self.motes,
                mote_count,
                Emit { position: orb, radius: radius * s.mote_shell, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.85, spread: 1.0, size: 0.08, size_variance: 0.6, life: s.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
            );
        }

        let spark_count = (self.spark_emitter.tick(dt, s.spark_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if spark_count > 0 {
            fx.emit(
                self.sparks,
                spark_count,
                Emit {
                    position: orb,
                    radius: radius * s.orbit_radius,
                    direction: Some(Vec3::NEG_Y),
                    speed: s.spark_speed,
                    speed_variance: 0.9,
                    spread: 1.0,
                    size: 0.14,
                    size_variance: 0.7,
                    life: s.spark_lifetime,
                    life_variance: 0.55,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            // Off the floor under the orb: the wake smouldering, not the orb.
            fx.emit(
                self.smoke,
                smoke_count,
                Emit {
                    position: Vec3::new(orb.x, 0.15, orb.z),
                    radius: s.scorch_radius * 2.2,
                    direction: Some(Vec3::Y),
                    speed: s.smoke_speed,
                    speed_variance: 0.7,
                    spread: 0.9,
                    size: 0.8,
                    size_variance: 0.5,
                    life: s.smoke_lifetime,
                    life_variance: 0.4,
                    spin: 0.4,
                    ..default()
                },
            );
        }
    }

    /// The wake of burns the orb leaves on the floor as it passes over it.
    fn wake_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let step = 1.0 / s.wake_rate.max(0.05);

        while c.front - self.wake_distance >= step {
            self.wake_distance += step;
            let at = c.point_at(saturate(self.wake_distance / c.length));

            let radius = s.wake_radius * fx.rand_range(0.7, 1.2);
            fx.decal(DecalType::Arc, at, DecalOptions { radius, life: s.wake_life, width: s.wake_branches, intensity: s.wake_intensity, color_a: Some(s.color_ember), color_b: Some(s.color_arc), ..default() });
            let radius = s.scorch_radius * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::Scorch, at, DecalOptions { radius, life: s.scorch_life, intensity: s.scorch_intensity, color_a: Some(s.color_scorch), color_b: Some(s.color_ember), height: 0.015, ..default() });
        }
    }
}

impl Ability for Balllightning {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let paths = FilamentPaths::new(fx, FilamentOptions { samples: SAMPLES, capacity: CAPACITY, render_order: 11.0 });

        // A pressure shell sweeps its polar angle a full half-turn: a ball, not a dome.
        let shell = Shell::new(fx, ShellOptions { mode: ShellMode::Pressure, prefix: "orb".into(), nodes: 48, sides: 48, render_order: 14.0, ..default() });

        // The ionised air the orb drags with it: what gives the orb a volume to read against.
        let motes = fx.particles.get("balllightning.motes", ParticleOptions { capacity: 2400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 2.2;
        u.end_size = 0.18;
        u.size_in = 0.06;
        u.fade_in = 0.1;
        u.fade_out = 0.45;

        // Sparks shed by the cage.
        let sparks = fx.particles.get("balllightning.sparks", ParticleOptions { capacity: 2400, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.5;
        u.end_size = 0.25;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        // Haze off the wake. Not additive, so it occludes.
        let smoke = fx.particles.get("balllightning.smoke", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.8;
        u.end_size = 3.0;
        u.size_in = 0.12;
        u.fade_in = 0.16;
        u.fade_out = 0.3;

        // Chips, at the discharge only.
        let debris = fx.particles.get("balllightning.debris", ParticleOptions { capacity: 1000, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(debris).u;
        u.drag = 0.25;
        u.end_size = 0.8;
        u.fade_out = 0.7;

        Balllightning {
            paths,
            shell,
            motes,
            sparks,
            smoke,
            debris,
            mote_emitter: RateEmitter::default(),
            spark_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            seed: 0.0,
            discharge: 0.0,
            impact_at: -1.0,
            wake_distance: 0.0,
            hum_rate: 0.0,
            hum_beat: 1.0,
            hum_depth: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.paths.live_count() + self.shell.instance_count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// The hum: two sines whose rates are in an awkward ratio, summed and folded into 0..1, so
    /// the light wobbles without a countable pulse.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let first = (c.age * self.hum_rate * TAU).sin();
        let second = (c.age * self.hum_rate * self.hum_beat * TAU + 1.7).sin();
        1.0 - saturate(self.hum_depth) * (0.5 - 0.25 * (first + second))
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.spark_emitter.reset();
        self.smoke_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.discharge = 0.0;
        self.impact_at = -1.0;
        self.wake_distance = 0.0;

        self.shell.set_visible(fx, true);
        self.sync_particles(s, fx);
        self.sync(s, c, fx, 1.0);
        c.position = Self::orb_point(s, c);

        let g = fx.g;
        fx.burst(
            BurstMode::Storm,
            c.position,
            BurstOptions {
                radius: s.muzzle_size * 0.2,
                end_radius: s.muzzle_size * g.explosion_intensity,
                life: 0.35,
                intensity: s.muzzle_intensity,
                opacity: 0.9,
                fresnel: 1.5,
                displace: 0.4,
                color_a: Some(s.color_muzzle_a),
                color_b: Some(s.color_muzzle_b),
                color_c: Some(s.color_muzzle_c),
                ..default()
            },
        );
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        self.sync_particles(s, fx);
        // The light rides the orb, not the floor line.
        c.position = Self::orb_point(s, c);

        self.orb_fx(s, c, fx, dt, 1.0);
        self.wake_fx(s, c, fx);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        self.impact_at = c.age;
        let orb = Self::orb_point(s, c);
        let ground = c.point_at(1.0);

        // The shell of ionised air the cage becomes.
        fx.burst(
            BurstMode::Storm,
            orb,
            BurstOptions {
                radius: s.burst_size * 0.2,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.8,
                intensity: s.burst_intensity,
                opacity: 0.9,
                fresnel: 1.6,
                displace: 0.55,
                squash: 0.85,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring that snaps outward across the floor.
        fx.decal(DecalType::Shockwave, ground, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.7, width: 0.05, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // A wide burn where it grounded out: the wake burn, scaled up.
        fx.decal(DecalType::Arc, ground, DecalOptions { radius: s.wake_radius * 3.4, life: s.wake_life * 1.8, width: s.wake_branches, intensity: s.wake_intensity * 1.6, color_a: Some(s.color_ember), color_b: Some(s.color_arc), ..default() });
        fx.decal(
            DecalType::Scorch,
            ground,
            DecalOptions { radius: s.scorch_radius * 3.0, life: s.scorch_life * 1.4, intensity: s.scorch_intensity * 1.4, color_a: Some(s.color_scorch), color_b: Some(s.color_ember), height: 0.015, ..default() },
        );

        // The cage letting go.
        let sparks = Emit {
            position: orb,
            radius: 0.35,
            direction: Some((c.direction * 0.4).with_y(0.7).normalize()),
            speed: s.spark_speed * 2.6,
            speed_variance: 0.9,
            spread: 1.0,
            size: 0.2,
            size_variance: 0.8,
            life: s.spark_lifetime * 1.6,
            life_variance: 0.6,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.sparks, (s.burst_sparks * g.particle_count).round() as usize, sparks);

        let motes = Emit { radius: self.shell.radius(), direction: Some(Vec3::Y), speed: s.mote_speed * 3.0, spread: 1.0, size: 0.1, life: s.mote_lifetime * 1.4, ..sparks };
        fx.emit(self.motes, (s.burst_motes * g.particle_count).round() as usize, motes);

        let chips = Emit { position: ground, radius: s.scorch_radius * 2.4, speed: s.debris_speed * 1.8, spread: 0.85, size: 0.14, life: s.debris_lifetime * 1.3, spin: 10.0, ..motes };
        fx.emit(self.debris, (s.burst_debris * g.particle_count).round() as usize, chips);

        fx.emit(self.smoke, (38.0 * g.particle_count).round() as usize, Emit { speed: s.smoke_speed * 2.4, spread: 1.0, size: 1.4, life: s.smoke_lifetime * 1.3, spin: 0.5, ..chips });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.impact_light_punch * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0..1 through the discharge, then 1..2 as it dies. The shell's expansion is
        // driven by the first half and holds through the second.
        self.discharge = saturate(t);
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };

        self.sync(s, c, fx, fade);
        self.sync_particles(s, fx);
        c.position = Self::orb_point(s, c);
        self.orb_fx(s, c, fx, dt, fade * lerp(0.7, 0.2, saturate(t - 1.0)));
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.paths.clear(fx);
        self.shell.set_visible(fx, false);
        self.discharge = 0.0;
        self.impact_at = -1.0;
        self.wake_distance = 0.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Balllightning>("balllightning");
}
