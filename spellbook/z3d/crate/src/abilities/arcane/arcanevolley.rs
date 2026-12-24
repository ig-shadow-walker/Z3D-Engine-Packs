//! Arcane Volley: seven bolts, seven paths, one hit (the reference's `ArcaneVolleyAbility`).
//!
//! The bolts gather at the hand and circle it while the cast winds up, leave together and weave
//! apart, crossing each other all the way down the line, and arrive at one point on one frame.
//! Each bolt is a Lissajous figure whose weave is multiplied by (1 - tau)^weaveDecay, zero at the
//! target, so nothing steers: they land together because the maths leaves them nowhere else.
//! The wind-up is the same figure at tau = 0 with its phase turning, so the release has no seam.
//! Trails and heads are two draws for the whole volley, and both work out the flight in the
//! shader (`materials/volley.wesl`); a cast keeps only a seed and when the volley landed.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::volley::{MAX_BOLTS, VolleyPass, VolleyState, bolt_point, volley_shape, volley_uniforms};
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Arcanevolley as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;

/// Samples along one trail: enough for a figure of three turns to stay smooth.
const TRAIL_NODES: usize = 48;

pub struct Arcanevolley {
    trails: ShapeId,
    heads: ShapeId,
    motes: ParticleId,
    sparks: ParticleId,
    dust: ParticleId,
    intake_emitter: RateEmitter,
    shed_emitter: RateEmitter,
    /// The one roll a cast makes.
    seed: f32,
    /// Bolts drawn this frame.
    bolt_count: usize,
    /// When the volley landed, on the cast's clock; under 0: not yet.
    landed_at: f32,
    /// lightPulse and lightPulseSpeed, kept for `light_shimmer`.
    pulse: f32,
    pulse_speed: f32,
}

impl Arcanevolley {
    /// How far the gather has wound up, 0..1.
    fn charge(s: &Settings, c: &CastCtx) -> f32 {
        saturate(c.age / s.charge.max(0.01))
    }

    /// Seconds one bolt spends in the air.
    fn flight_time(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        c.length / (s.speed * g.speed).max(0.01)
    }

    /// Where the bolts gather.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// Where all of them arrive.
    fn impact_point(s: &Settings, c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(s.end_height)
    }

    /// The plane across the flight the weave lives in: the cast's side made square to it.
    fn frame(c: &CastCtx, hand: Vec3, target: Vec3) -> (Vec3, Vec3) {
        let delta = target - hand;
        let dir = delta / delta.length().max(0.01);
        let mut n1 = c.side - dir * c.side.dot(dir);
        n1 = if n1.length_squared() > 1e-8 { n1.normalize() } else { dir.cross(Vec3::Y).normalize() };
        let n2 = dir.cross(n1).normalize();
        (n1, n2)
    }

    /// The heads' place on their own clock: -1 the start of the gather, 0 the release, 1 the
    /// target.
    fn q(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            if c.u > 0.0 { c.u } else { -(1.0 - Self::charge(s, c)) }
        } else {
            1.0
        }
    }

    fn bolt_point(&self, s: &Settings, c: &CastCtx, index: usize, q: f32) -> Vec3 {
        let hand = Self::hand_point(s, c);
        let target = Self::impact_point(s, c);
        let (n1, n2) = Self::frame(c, hand, target);
        bolt_point(s, self.seed, index, self.bolt_count, q, hand, target, n1, n2)
    }

    /// Pushes the settings and the cast's state into both draws and the particle systems. The
    /// trail's length is in seconds, turned into a span of `q` by whichever clock the head is on.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.pulse = s.light_pulse;
        self.pulse_speed = s.light_pulse_speed;
        self.bolt_count = (s.bolts.round() as i64).clamp(1, MAX_BOLTS as i64) as usize;

        let q_head = Self::q(s, c);
        let clock = if q_head <= 0.0 { s.charge.max(0.01) } else { Self::flight_time(s, c, g).max(0.01) };
        let mut span_q = s.trail_span / clock;
        // Once landed, the tail walks forward to meet the stopped head: it shortens, not dims.
        if self.landed_at >= 0.0 {
            let burn = saturate((c.age - self.landed_at) / s.trail_burn.max(0.02));
            span_q *= 1.0 - ease::out_quad(burn);
        }
        let state = VolleyState {
            hand: Self::hand_point(s, c),
            target: Self::impact_point(s, c),
            side: c.side,
            seed: self.seed,
            count: self.bolt_count as f32,
            q_head,
            q_tail: (q_head - span_q).clamp(-1.0, 1.0),
            fade,
        };
        volley_uniforms(VolleyPass::Trail, &state, s, g).set(fx.shapes.get_mut(self.trails));
        volley_uniforms(VolleyPass::Head, &state, s, g).set(fx.shapes.get_mut(self.heads));

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.trail_glow * 0.5 * g.glow;
        motes.u.swirl = s.mote_swirl * g.animation_speed;
        motes.u.swirl_expand = s.mote_swirl_expand;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.head_glow * 0.5 * g.glow;
        sparks.u.stretch = s.spark_stretch;
        sparks.u.turbulence = 0.25 * g.turbulence;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = 0.3 * g.turbulence;
    }

    /// The flash at the hand as the bolts let go of it.
    fn muzzle_fx(s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.burst(
            BurstMode::Air,
            Self::hand_point(s, c),
            BurstOptions {
                radius: s.muzzle_size * 0.2,
                end_radius: s.muzzle_size * g.explosion_intensity,
                life: 0.34,
                intensity: s.muzzle_intensity,
                opacity: 0.85,
                fresnel: 1.7,
                displace: 0.4,
                color_a: Some(s.color_muzzle_a),
                color_b: Some(s.color_muzzle_b),
                color_c: Some(s.color_muzzle_c),
                ..default()
            },
        );
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    /// The gather: motes born on a shell round the hand, swirling in on a shrinking orbit.
    fn intake_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let count = (self.intake_emitter.tick(dt, s.intake_rate * Self::charge(s, c), g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let emit = Emit {
            position: Self::hand_point(s, c),
            radius: s.mote_shell,
            // A drift of the orbit's centre; the approach is mote_swirl_expand.
            direction: Some(Vec3::Y),
            speed: s.mote_speed * 0.3,
            speed_variance: 0.7,
            spread: 0.6,
            size: 0.09,
            size_variance: 0.6,
            life: s.mote_lifetime,
            life_variance: 0.4,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.motes, count, emit);
    }

    /// Motes shed off every bolt in flight.
    fn shed_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = (self.shed_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let q = Self::q(s, c);
        let per = count.div_ceil(self.bolt_count).max(1);
        for i in 0..self.bolt_count {
            let position = self.bolt_point(s, c, i, q);
            let emit = Emit {
                position,
                radius: 0.06,
                direction: Some(Vec3::Y),
                speed: s.mote_speed,
                speed_variance: 0.8,
                spread: 1.0,
                anchor: Some(position),
                size: 0.07,
                size_variance: 0.5,
                life: s.mote_lifetime * 0.7,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            };
            fx.emit(self.motes, per, emit);
        }
    }
}

impl Ability for Arcanevolley {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let trails = fx.shapes.add(volley_shape(VolleyPass::Trail, TRAIL_NODES));
        let heads = fx.shapes.add(volley_shape(VolleyPass::Head, TRAIL_NODES));

        // The gather: swirling motes whose orbit walks inward as they age.
        let motes = fx.particles.get("arcanevolley.motes", ParticleOptions { capacity: 2400, shape: ParticleShape::Soft, additive: true, swirl: true, soft_fade: 0.35, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.4;
        u.end_size = 0.1;
        u.size_in = 0.05;
        u.fade_in = 0.08;
        u.fade_out = 0.5;

        // The combined impact.
        let sparks = fx.particles.get("arcanevolley.sparks", ParticleOptions { capacity: 2400, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.5;
        u.end_size = 0.25;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        // Floor dust under it: not added, so it hides what's behind.
        let dust = fx.particles.get("arcanevolley.dust", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 1.8;
        u.end_size = 2.4;
        u.size_in = 0.12;
        u.fade_in = 0.16;
        u.fade_out = 0.32;

        Arcanevolley {
            trails,
            heads,
            motes,
            sparks,
            dust,
            intake_emitter: RateEmitter::default(),
            shed_emitter: RateEmitter::default(),
            seed: 0.0,
            bolt_count: 1,
            landed_at: -1.0,
            pulse: 0.0,
            pulse_speed: 0.0,
        }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Two draws over the same bolts.
    fn instance_count(&self) -> usize {
        self.bolt_count * 2
    }

    /// A slow breath, not a stutter.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - self.pulse * (0.5 - 0.5 * (c.age * self.pulse_speed * TAU).cos())
    }

    /// Holds the volley at the hand until the gather is up to power.
    fn advance(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) -> bool {
        let charge = s.charge.max(0.0);
        if c.age < charge {
            return false;
        }
        let speed = s.speed * fx.g.speed;
        let since = c.age - charge;
        c.front += speed * ease::out_quad(saturate(since / 0.05)) * dt;
        let before = c.u;
        c.u = saturate(c.front / c.length);
        c.position = c.point_at(c.u);
        c.u >= 1.0 && before < 1.0
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.intake_emitter.reset();
        self.shed_emitter.reset();
        self.landed_at = -1.0;
        self.seed = fx.rand() * 100.0;

        fx.shapes.get_mut(self.trails).visible = true;
        fx.shapes.get_mut(self.heads).visible = true;
        self.sync(s, c, fx, 1.0);
        Self::muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        self.sync(s, c, fx, 1.0);

        // The light rides the middle of the volley, not the floor under it.
        c.position = self.bolt_point(s, c, 0, Self::q(s, c));

        if c.u <= 0.0 {
            self.intake_fx(s, c, fx, dt);
            fx.rumble(s.charge_shake * Self::charge(s, c) * g.camera_shake, dt);
        } else {
            self.shed_fx(s, c, fx, dt, 1.0);
            fx.rumble(s.rumble * g.camera_shake, dt);
        }
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.landed_at = c.age;
        let pos = Self::impact_point(s, c);
        let target = c.point_at(1.0);

        // One shell: seven bolts landing together are one hit.
        fx.burst(
            BurstMode::Air,
            pos,
            BurstOptions {
                radius: s.burst_size * 0.18,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.6,
                intensity: s.burst_intensity,
                opacity: 0.9,
                fresnel: 1.6,
                displace: 0.55,
                squash: 0.9,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        fx.decal(
            DecalType::Shockwave,
            target,
            DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.5, width: 0.05, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() },
        );
        fx.decal(
            DecalType::Scorch,
            target,
            DecalOptions { radius: s.scorch_radius * 2.2, life: s.scorch_life, intensity: s.scorch_intensity, color_a: Some(s.color_scorch), color_b: Some(s.color_ember), height: 0.015, ..default() },
        );

        let sparks = Emit {
            position: pos,
            radius: 0.25,
            direction: Some((c.direction * 0.4).with_y(0.75).normalize()),
            speed: s.spark_speed * 2.1,
            speed_variance: 0.85,
            spread: 1.0,
            size: 0.2,
            size_variance: 0.8,
            life: s.spark_lifetime * 1.4,
            life_variance: 0.6,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.sparks, (s.burst_sparks * g.particle_count).round() as usize, sparks.clone());

        // The dust shares the sparks' variances (the reference reuses one emit object).
        let dust = Emit {
            position: target,
            radius: s.scorch_radius * 2.0,
            direction: Some(Vec3::Y),
            speed: s.dust_speed * 2.0,
            spread: 1.0,
            size: 1.3,
            life: s.dust_lifetime * 1.2,
            spin: 0.4,
            ..sparks
        };
        fx.emit(self.dust, (s.burst_dust * g.particle_count).round() as usize, dust);

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.3 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // t runs 0..1 while the spent trails hang, then 1..2 while they blow out.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);
        c.position = Self::impact_point(s, c);
        self.shed_fx(s, c, fx, dt, fade * 0.25);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.bolt_count = 1;
        self.landed_at = -1.0;
        fx.shapes.get_mut(self.trails).visible = false;
        fx.shapes.get_mut(self.heads).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Arcanevolley>("arcanevolley");
}
