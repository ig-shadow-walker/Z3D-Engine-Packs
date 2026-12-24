//! Afterimage: a fan of blades flies down the line, and every `snap_gap` seconds sheds a copy of
//! itself that stops where it was and holds the shape it had (the reference's
//! `AfterimageAbility`). No copy is stored: each is the same body worked out at
//! `min(age, k × snap_gap)`, so the row re-places itself when a setting changes.

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::afterimage::{AfterimageState, MAX_FINS, MAX_SNAPS, afterimage_mesh, afterimage_shape, afterimage_uniforms};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Afterimage as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::time_control::{TimeRegion, TimeRegionParams};

pub struct Afterimage {
    body: ShapeId,
    /// How many instances the body's mesh has now.
    meshed: usize,
    /// What the body sheds as it flies: slow and long-lived, so the stasis bubble can be seen to
    /// stop them.
    motes: ParticleId,
    /// The shutter click: streaks thrown sideways as a copy is left behind.
    shear: ParticleId,
    mote_emitter: RateEmitter,
    /// The stasis bubble on the newest frozen copy (`None` when the field's four slots are taken).
    region: Option<TimeRegion>,
    /// Copies whose instant has already passed. Counts shutter clicks, nothing else.
    frozen: usize,
    /// Copies drawn this frame, the live head included.
    live: usize,
    seed: f32,
    /// The light's steps and how deep they go (the spell's `lightSteps` and `lightStagger`).
    light_steps: usize,
    light_stagger: f32,
}

impl Afterimage {
    /// How far down the line the body had travelled at `age` seconds: the same closed form the
    /// vertex shader works out.
    fn progress_at(s: &Settings, c: &CastCtx, g: &SpellbookSettings, age: f32) -> f32 {
        let speed = (s.speed * g.speed).max(0.01);
        let travel = (c.length / speed).max(1e-4);
        saturate(age / travel).powf(s.flight_curve.max(0.05))
    }

    /// The instant copy `k` is showing. `k = 0` is the live body.
    fn shown_age_of(s: &Settings, c: &CastCtx, k: usize) -> f32 {
        if k == 0 { c.age } else { c.age.min(k as f32 * s.snap_gap) }
    }

    /// Where copy `k` is (the shader's `centre`: sway, bow and settling included).
    fn body_point(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings, k: usize) -> Vec3 {
        let shown = Self::shown_age_of(s, c, k);
        let held = (c.age - shown).max(0.0);
        let along = Self::progress_at(s, c, g, shown);

        let mut out = c.point_at(along);
        out += c.side * (((along * s.sway_waves + self.seed) * TAU).sin() * s.sway);
        out.y += lerp(s.lift_near, s.lift, along) + s.arc * (along * PI).sin() - held * s.hold_sink;
        out
    }

    fn keep_light(&mut self, s: &Settings) {
        self.light_steps = s.light_steps.round().max(1.0) as usize;
        self.light_stagger = s.light_stagger;
    }

    /// Copies standing behind the body, 0..MAX_SNAPS.
    fn snap_count(s: &Settings) -> usize {
        (s.snaps.round().max(0.0) as usize).min(MAX_SNAPS)
    }

    /// Gives the shader the cast's frame and clock, and re-counts the row.
    fn sync_body(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let state = AfterimageState { origin: c.origin, dir: c.direction, side: c.side, length: c.length, age: c.age, seed: self.seed, fade };
        let shape = fx.shapes.get_mut(self.body);
        afterimage_uniforms(s, fx.g, &state).set(shape);
        shape.visible = true;

        // Copy by copy, so lowering `snaps` drops the oldest copies rather than half of the
        // newest one's fan.
        self.live = Self::snap_count(s) + 1;
        let instances = self.live * MAX_FINS;
        if instances != self.meshed {
            shape.set_mesh(afterimage_mesh(instances));
            self.meshed = instances;
        }
    }

    /// The stasis bubble, placed and given its numbers every frame.
    fn sync_region(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        if self.region.is_none() {
            return;
        }
        // On the newest copy that has frozen; on the body itself before any has.
        let hold = self.body_point(s, c, fx.g, self.frozen.min(Self::snap_count(s)));
        if let Some(region) = &mut self.region {
            region.place(hold);
            region.sync(fx, &TimeRegionParams { radius: s.hold_radius, core: s.hold_core, strength: s.hold_strength, rate: s.hold_rate });
        }
    }

    fn sync_particles(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, fade: f32) {
        let g = fx.g;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = s.mote_opacity * g.opacity;
        motes.u.glow = s.mote_glow * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let shear = fx.particles.sys(self.shear);
        shear.set_gradient(s.color_shear_a, s.color_shear_b, s.color_shear_c, Some(s.color_shear_d));
        shear.u.gravity = Vec3::new(0.0, s.shear_gravity, 0.0);
        shear.u.size_scale = s.shear_size * g.particle_size * 7.0;
        shear.u.life_scale = s.shear_lifetime * 0.5 * g.particle_lifetime;
        shear.u.speed_scale = g.particle_speed;
        shear.u.opacity = g.opacity;
        shear.u.glow = s.shear_glow * g.glow;
        shear.u.stretch = s.shear_stretch;

        if dt <= 0.0 {
            return;
        }
        let count = (self.mote_emitter.tick(dt, s.mote_rate * fade, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }

        let position = self.body_point(s, c, g, 0);
        let direction = (c.direction * -0.4).with_y(0.35).normalize();
        fx.emit(self.motes, count, Emit { position, radius: s.mote_spread, direction: Some(direction), speed: s.mote_speed, speed_variance: 0.8, spread: 1.0, size: 0.11, size_variance: 0.7, life: s.mote_lifetime, life_variance: 0.5, ..default() });
    }

    /// Fires the shutter for every copy whose instant has just passed. Only on a real frame: a
    /// freeze is an event, and the count only goes up within a cast.
    fn poll_freezes(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let gap = s.snap_gap.max(1e-3);
        let due = Self::snap_count(s).min((c.age / gap).floor() as usize);
        while self.frozen < due {
            self.frozen += 1;
            self.freeze_fx(s, c, fx, self.frozen);
        }
    }

    /// The click: a ring of shear, a mark on the floor, and the bubble locking again.
    fn freeze_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, copy: usize) {
        let g = fx.g;
        let now = fx.time;
        let mut position = self.body_point(s, c, g, copy);

        // Thrown sideways, in the plane the copy is being left behind through.
        fx.emit(self.shear, (s.shear_per_snap * g.particle_count).round() as usize, Emit { position, radius: s.shear_spread, direction: Some(c.side), speed: s.shear_speed, speed_variance: 0.9, spread: 1.0, size: 0.17, size_variance: 0.8, life: s.shear_lifetime, life_variance: 0.55, ..default() });

        // A thin ring on the floor under the copy: the record of an instant, which expires.
        position.y = 0.0;
        fx.decal(DecalType::Shockwave, position, DecalOptions { radius: s.snap_ring_radius, life: s.snap_ring_life, width: s.snap_ring_width, intensity: s.snap_ring_intensity, color_a: Some(s.color_snap_ring_a), color_b: Some(s.color_snap_ring_b), ..default() });

        // The bubble follows the newest held moment, and stamps the instant it's holding.
        if let Some(region) = &mut self.region {
            region.lock(now);
        }
        c.light_boost = s.light_intensity * s.snap_punch * g.explosion_intensity;
    }
}

impl Ability for Afterimage {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let body = fx.shapes.add(afterimage_shape());
        fx.shapes.get_mut(body).visible = false;

        let motes = fx.particles.get("afterimage.motes", ParticleOptions { capacity: 1800, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.45, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.5;
        u.end_size = 0.2;
        u.size_in = 0.08;
        u.fade_in = 0.1;
        u.fade_out = 0.5;

        let shear = fx.particles.get("afterimage.shear", ParticleOptions { capacity: 1400, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(shear).u;
        u.drag = 2.6;
        u.end_size = 0.15;
        u.size_in = 0.02;
        u.fade_in = 0.02;
        u.fade_out = 0.5;

        Afterimage { body, meshed: MAX_FINS, motes, shear, mote_emitter: RateEmitter::default(), region: None, frozen: 0, live: 1, seed: 0.0, light_steps: 1, light_stagger: 0.0 }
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

    /// A held light. It steps rather than swells: one level for each copy shed.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        let steps = self.light_steps.max(1);
        let step = self.frozen % steps;
        1.0 - self.light_stagger * (step as f32 / steps as f32)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.frozen = 0;
        self.live = 1;
        self.seed = fx.rand() * 10.0;
        self.keep_light(s);

        // The cast gives the region back however it ends; it's locked at this instant.
        self.region = TimeRegion::acquire(c, fx);

        self.sync_body(s, c, fx, 1.0);
        self.sync_region(s, c, fx);
        self.sync_particles(s, c, fx, 0.0, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.keep_light(s);
        self.poll_freezes(s, c, fx, dt);
        self.sync_body(s, c, fx, 1.0);
        self.sync_region(s, c, fx);
        self.sync_particles(s, c, fx, dt, 1.0);

        // The light rides the live body, which is above the floor.
        c.position = self.body_point(s, c, fx.g, 0);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = self.body_point(s, c, g, 0);

        fx.burst(BurstMode::Air, position, BurstOptions { radius: s.arrival_size * 0.25, end_radius: s.arrival_size * g.explosion_intensity, life: 0.8, intensity: s.arrival_intensity, opacity: 0.6, fresnel: 2.0, displace: 0.3, squash: 0.9, color_a: Some(s.color_arrival_a), color_b: Some(s.color_arrival_b), color_c: Some(s.color_arrival_c), ..default() });

        let direction = (c.direction * 0.3).with_y(0.5).normalize();
        fx.emit(self.shear, (s.arrival_shear * g.particle_count).round() as usize, Emit { position, radius: s.shear_spread * 1.6, direction: Some(direction), speed: s.shear_speed * 1.7, speed_variance: 0.9, spread: 1.0, size: 0.2, size_variance: 0.8, life: s.shear_lifetime * 1.4, life_variance: 0.6, ..default() });

        fx.shake(s.arrival_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.arrival_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // The row holds through `t <= 1` and then lets go, cubic: the frozen moments hang on and
        // then vanish together rather than dimming.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };

        self.keep_light(s);
        self.poll_freezes(s, c, fx, dt);
        self.sync_body(s, c, fx, fade);
        self.sync_region(s, c, fx);
        self.sync_particles(s, c, fx, dt, fade * 0.35);

        c.position = self.body_point(s, c, fx.g, 0);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        // The slot is free on the frame the cast ends (the cast gives it back too).
        if let Some(region) = self.region.take() {
            region.release(fx);
        }
        self.frozen = 0;
        self.live = 1;
        fx.shapes.get_mut(self.body).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Afterimage>("afterimage");
}
