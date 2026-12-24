//! Emberflight: a flock of burning birds thrown down the aimed line (the reference's
//! `EmberflockAbility`). Each bird draws a ribbon of embers behind it, the same closed-form flock
//! path run backwards in its own clock (materials/ember_trail), so a trail always passes through
//! its bird. At the far end the flock collapses into a fireball, rises as a column of embers and
//! burns out; the trails outlast the birds a little.

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::ember_trail::{EmberTrailU, ember_trail_mesh, ember_trail_shape};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Emberflock as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::swarm::{LeadPath, Silhouette, Swarm, SwarmOptions, SwarmParams};

const MAX_BIRDS: usize = 48;
const TRAIL_NODES: usize = 32;

pub struct Emberflock {
    flock: Swarm,
    trail: ShapeId,
    trail_u: EmberTrailU,
    /// How many ribbons the trail mesh was last built for, and whether the seeds changed since.
    trail_built: usize,
    trail_stale: bool,
    embers: ParticleId,
    sparks: ParticleId,
    smoke: ParticleId,
    ember_emitter: RateEmitter,
    spark_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    column_emitter: RateEmitter,
    seed: f32,
    live: usize,
    char_distance: f32,
    /// The fade phase's t (0 while travelling): past 1 everything dims out.
    beat: f32,
    /// For the light's flicker.
    flicker: f32,
    flicker_speed: f32,
}

impl Emberflock {
    // ---- The beats, as unitless fractions of live settings ----

    fn since_arrival(c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel { 0.0 } else { c.impact_time + c.fade_time }
    }

    fn collapse(s: &Settings, c: &CastCtx) -> f32 {
        ease::out_cubic(saturate(Self::since_arrival(c) / s.collapse_time.max(0.02)))
    }

    fn rise(s: &Settings, c: &CastCtx) -> f32 {
        let since = Self::since_arrival(c) - s.collapse_time;
        ease::out_cubic(saturate(since / s.column_time.max(0.02)))
    }

    fn bird_reveal(s: &Settings, c: &CastCtx) -> f32 {
        let in_wave = saturate(c.age / s.reveal_time.max(0.02));
        let dying = Self::since_arrival(c) - s.collapse_time - s.column_time;
        let out_wave = 1.0 - saturate(dying / s.bird_fade.max(0.02));
        in_wave.min(out_wave)
    }

    fn trail_reveal(s: &Settings, c: &CastCtx) -> f32 {
        let in_wave = saturate(c.age / s.reveal_time.max(0.02));
        let dying = Self::since_arrival(c) - s.collapse_time - s.column_time - s.bird_fade - s.trail_persist;
        let out_wave = 1.0 - saturate(dying / s.trail_fade_time.max(0.02));
        in_wave.min(out_wave)
    }

    fn flock_radius(s: &Settings, collapse: f32) -> f32 {
        let side = lerp(s.spacing_side, s.column_radius, collapse);
        let cells = s.lattice_x.round().max(1.0) - 1.0;
        cells * side * 0.5 + s.jitter + s.wander + s.size
    }

    fn master(&self) -> f32 {
        if self.beat <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(self.beat - 1.0)) }
    }

    // ---- The frame ----

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let travelling = c.phase == CastPhase::Travel;
        let collapse = Self::collapse(s, c);
        let rise = Self::rise(s, c);
        let master = self.master();
        let loose = 1.0 - collapse * saturate(s.collapse_tighten);

        self.live = (s.birds.round().max(0.0) as usize).min(MAX_BIRDS);
        self.flicker = s.light_flicker;
        self.flicker_speed = s.light_flicker_speed;

        // The flock.
        let p = SwarmParams {
            count: self.live as f32,
            lead_mode: LeadPath::Line,
            lead_s: if travelling { c.u } else { 1.0 },
            lead_rate: if travelling { (s.speed * g.speed) / c.length.max(0.1) } else { 0.0 },
            lead_rise: s.lead_rise * (1.0 - collapse),
            hand_forward: s.hand_forward,
            hand_side: s.hand_side,
            hand_height: s.hand_height,
            end_height: s.end_height + s.column_height * rise,

            lattice_x: s.lattice_x,
            lattice_y: s.lattice_y,
            lattice_z: s.lattice_z,
            spacing_side: lerp(s.spacing_side, s.column_radius, collapse),
            spacing_up: lerp(s.spacing_up, s.column_spacing, collapse),
            lag: lerp(s.lag, s.column_lag, collapse),
            jitter: s.jitter * loose,
            churn: lerp(s.churn, s.column_churn, collapse),
            breathe: s.breathe * loose,
            breathe_rate: s.breathe_rate,
            wander: s.wander * loose * g.turbulence,
            wander_scale: s.wander_scale * g.noise_frequency,
            wander_speed: s.wander_speed * g.noise_speed,
            gather: s.gather,

            size: s.size,
            aspect: s.aspect,
            size_jitter: s.size_jitter * g.randomness,
            billboard: s.billboard,
            bank: s.bank,
            bank_max: s.bank_max,
            dihedral: s.dihedral,
            flap_rate: s.flap_rate,
            curl: s.wing_curl,
            edge_stretch: s.edge_stretch,
            reveal: Self::bird_reveal(s, c),
            reveal_spread: s.reveal_spread,

            silhouette: Silhouette::Bird,
            sweep: s.sweep,
            edge_gain: s.edge_gain,
            lit: s.lit,
            tint: s.tint,
            tint_jitter: s.tint_jitter,
            tint_along: s.tint_along,
            opacity: s.opacity * g.opacity * master,
            glow: s.glow * g.glow,
            soft_fade: s.soft_fade,
            ..default()
        };
        self.flock.set_basis(c.origin, c.direction, c.side, c.length);
        self.flock.set_colors(s.color_bird_a, s.color_bird_b, s.color_bird_c, Some(s.color_bird_d));
        self.flock.update(fx, c.age, &p);

        // The trails: the flock's own path numbers, then the ribbon's.
        let t = &mut self.trail_u;
        t.set_path(&self.flock.path());
        t.span = lerp(s.trail_span, s.column_trail_span, collapse);
        t.width = s.trail_width;
        t.width_taper = s.trail_taper;
        t.lift = s.trail_lift;
        t.sag = s.trail_sag;
        t.wobble = s.trail_wobble * loose * g.turbulence;
        t.wobble_scale = s.trail_wobble_scale * g.noise_frequency;
        t.wobble_speed = s.trail_wobble_speed * g.noise_speed;
        t.reveal = Self::trail_reveal(s, c);
        t.reveal_spread = s.reveal_spread;
        t.fade = master;
        t.tint = s.trail_tint;
        t.tint_along = s.trail_tint_along;
        t.tint_jitter = s.trail_tint_jitter;
        t.core = s.trail_core;
        t.head_bias = s.trail_head_bias;
        t.opacity = s.trail_opacity * g.opacity;
        t.glow = s.trail_glow * g.glow;
        t.soft_fade = s.trail_soft_fade;
        t.color_a = s.color_trail_a;
        t.color_b = s.color_trail_b;
        t.color_c = s.color_trail_c;
        t.color_d = s.color_trail_d;
        t.global_glow = g.glow;
        let visible = self.live > 0 && t.reveal > 0.001;
        let shape = fx.shapes.get_mut(self.trail);
        if self.live > 0 && (self.trail_stale || self.trail_built != self.live) {
            shape.set_mesh(ember_trail_mesh(TRAIL_NODES, &self.flock.seeds()[..self.live]));
            self.trail_built = self.live;
            self.trail_stale = false;
        }
        shape.visible = visible;
        self.trail_u.set(shape);

        // The particle systems.
        let embers = fx.particles.sys(self.embers);
        embers.set_gradient(s.color_ember_a, s.color_ember_b, s.color_ember_c, Some(s.color_ember_d));
        embers.u.gravity = Vec3::new(0.0, s.ember_rise, 0.0);
        embers.u.size_scale = s.ember_size * g.particle_size * 7.0;
        embers.u.life_scale = s.ember_lifetime * 0.5 * g.particle_lifetime;
        embers.u.speed_scale = g.particle_speed;
        embers.u.opacity = g.opacity;
        embers.u.glow = s.glow * 0.7 * g.glow;
        embers.u.turbulence = s.ember_turbulence * g.turbulence;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.glow * 0.9 * g.glow;
        sparks.u.stretch = s.spark_stretch;
        sparks.u.turbulence = 0.2 * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.4 * g.turbulence;
    }

    // ---- Feedback ----

    fn release_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = self.flock.lead_point();
        let direction = (c.direction * 0.6).with_y(0.5).normalize();
        let count = (s.gather_sparks * g.particle_count).round().max(0.0) as usize;
        fx.emit(self.sparks, count, Emit { position, radius: Self::flock_radius(s, 0.0) * 0.6, direction: Some(direction), speed: s.spark_speed * 1.3, speed_variance: 0.8, spread: 0.9, size: 0.16, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, ..default() });

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    fn flock_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32, collapse: f32) {
        let g = fx.g;
        let radius = Self::flock_radius(s, collapse);
        let lead = self.flock.lead_point();

        let ember_count = (self.ember_emitter.tick(dt, s.ember_rate * scale, g) as f32 * g.particle_count).round();
        if ember_count > 0.0 {
            let position = lead + c.direction * -fx.rand_range(0.0, radius);
            fx.emit(self.embers, ember_count as usize, Emit { position, radius, direction: Some(Vec3::Y), speed: s.ember_speed, speed_variance: 0.85, spread: 1.0, size: 0.1, size_variance: 0.7, life: s.ember_lifetime, life_variance: 0.55, ..default() });
        }

        let spark_count = (self.spark_emitter.tick(dt, s.spark_rate * scale, g) as f32 * g.particle_count).round();
        if spark_count > 0.0 {
            let direction = (c.direction * -0.4).with_y(0.35).normalize();
            fx.emit(self.sparks, spark_count as usize, Emit { position: lead, radius: radius * 0.9, direction: Some(direction), speed: s.spark_speed, speed_variance: 0.9, spread: 1.0, size: 0.12, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.6, ..default() });
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate * scale, g) as f32 * g.particle_count).round();
        if smoke_count > 0.0 {
            let position = lead + c.direction * -fx.rand_range(0.0, radius * 2.0);
            fx.emit(self.smoke, smoke_count as usize, Emit { position, radius: radius * 1.2, direction: Some(Vec3::Y), speed: s.smoke_speed, speed_variance: 0.7, spread: 0.95, size: 0.8, size_variance: 0.5, life: s.smoke_lifetime, life_variance: 0.4, spin: 0.35, ..default() });
        }
    }

    fn ground_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let step = 1.0 / s.scorch_rate.max(0.02);
        while c.front - self.char_distance >= step {
            self.char_distance += step;
            let at = saturate(self.char_distance / c.length);
            let mut pos = c.point_at(at);
            let wander = Self::flock_radius(s, 0.0) * 0.7;
            pos.x += c.side.x * fx.rand_range(-wander, wander);
            pos.z += c.side.z * fx.rand_range(-wander, wander);
            let radius = s.scorch_radius * fx.rand_range(0.6, 1.3);
            fx.decal(DecalType::Scorch, pos, DecalOptions { radius, life: s.scorch_life, intensity: s.scorch_intensity, color_a: Some(s.color_scorch), color_b: Some(s.color_char_ember), height: 0.012, ..default() });
        }
    }

    fn column_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, rise: f32) {
        let g = fx.g;
        let gate = if rise > 0.0 { 1.0 - rise * rise } else { 0.0 };
        let count = (self.column_emitter.tick(dt, s.column_embers * gate, g) as f32 * g.particle_count).round();
        if count <= 0.0 {
            return;
        }
        let position = c.point_at(1.0).with_y(s.end_height);
        fx.emit(self.embers, count as usize, Emit { position, radius: Self::flock_radius(s, 1.0) * 1.4, direction: Some(Vec3::Y), speed: s.column_speed, speed_variance: 0.5, spread: 0.16, size: 0.13, size_variance: 0.8, life: s.ember_lifetime * 1.4, life_variance: 0.5, ..default() });
    }
}

impl Ability for Emberflock {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let flock = Swarm::new(fx, SwarmOptions { capacity: MAX_BIRDS, silhouette: Silhouette::Bird, additive: true, render_order: 13.0, name: Some("Emberflock:birds".into()) });

        // Drawn under the birds.
        let mut desc = ember_trail_shape(TRAIL_NODES, &[0.0]);
        desc.depth_bias = 11.0;
        let trail = fx.shapes.add(desc);
        fx.shapes.get_mut(trail).visible = false;

        let embers = fx.particles.get("emberflock.embers", ParticleOptions { capacity: 3200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(embers).u;
        u.drag = 1.5;
        u.end_size = 0.2;
        u.size_in = 0.08;
        u.fade_in = 0.1;
        u.fade_out = 0.45;

        let sparks = fx.particles.get("emberflock.sparks", ParticleOptions { capacity: 2400, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.1;
        u.end_size = 0.2;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.5;

        let smoke = fx.particles.get("emberflock.smoke", ParticleOptions { capacity: 1600, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.9;
        u.end_size = 2.6;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.32;

        Emberflock {
            flock,
            trail,
            trail_u: EmberTrailU::default(),
            trail_built: 1,
            trail_stale: true,
            embers,
            sparks,
            smoke,
            ember_emitter: RateEmitter::default(),
            spark_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            column_emitter: RateEmitter::default(),
            seed: 0.0,
            live: 0,
            char_distance: 0.0,
            beat: 0.0,
            flicker: 0.0,
            flicker_speed: 1.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.live * 2
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let step = (c.age * self.flicker_speed.max(1.0)).floor();
        let noise = ((step * 127.1).sin() * 43758.5453).abs().fract();
        1.0 - saturate(self.flicker) * noise
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.ember_emitter.reset();
        self.spark_emitter.reset();
        self.smoke_emitter.reset();
        self.column_emitter.reset();
        self.char_distance = 0.0;
        self.beat = 0.0;

        self.seed = fx.rand() * 100.0;
        self.flock.roll(fx, Some(self.seed));
        // The ribbons take the flock's new seeds, so each stays threaded through its own bird.
        self.trail_stale = true;

        self.sync(s, c, fx);
        self.release_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.beat = 0.0;
        self.sync(s, c, fx);

        c.position = self.flock.lead_point();

        self.flock_fx(s, c, fx, dt, 1.0, 0.0);
        self.ground_fx(s, c, fx);

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let pos = c.point_at(1.0).with_y(s.end_height);

        // The fireball the flock collapses into.
        fx.burst(
            BurstMode::Fire,
            pos,
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.65,
                intensity: s.burst_intensity,
                opacity: 0.9,
                fresnel: 1.4,
                displace: 0.75,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring across the floor under it.
        let ground = c.point_at(1.0);
        fx.decal(DecalType::Shockwave, ground, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.55, width: 0.06, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });
        fx.decal(DecalType::Scorch, ground, DecalOptions { radius: s.scorch_radius * 3.2, life: s.scorch_life * 1.4, intensity: s.scorch_intensity * 1.4, color_a: Some(s.color_scorch), color_b: Some(s.color_char_ember), height: 0.012, ..default() });

        // Sparks and embers blown out of the collapse.
        let sparks = Emit { position: pos, radius: Self::flock_radius(s, 0.0) * 0.5, direction: Some(Vec3::Y), speed: s.spark_speed * 2.0, speed_variance: 0.85, spread: 1.0, size: 0.16, size_variance: 0.8, life: s.spark_lifetime * 1.4, life_variance: 0.6, ..default() };
        fx.emit(self.sparks, (s.burst_sparks * g.particle_count).round().max(0.0) as usize, sparks.clone());
        let embers = Emit { speed: s.ember_speed * 2.4, spread: 0.85, size: 0.12, life: s.ember_lifetime, ..sparks };
        fx.emit(self.embers, (s.burst_embers * g.particle_count).round().max(0.0) as usize, embers);

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.beat = t;
        self.sync(s, c, fx);

        let rise = Self::rise(s, c);
        c.position = self.flock.lead_point();

        let master = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        let collapse = Self::collapse(s, c);
        self.flock_fx(s, c, fx, dt, master * if t <= 1.0 { 0.7 } else { 0.35 }, collapse);
        self.column_fx(s, c, fx, dt, rise);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.beat = 0.0;
        self.flock.reset(fx);
        fx.shapes.get_mut(self.trail).visible = false;
        self.trail_u.fade = 0.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Emberflock>("emberflock");
}
