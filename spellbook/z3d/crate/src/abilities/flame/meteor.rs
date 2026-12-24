//! Cinder Fall: a burning rock lobbed along the aimed line, heating up on the way in, which
//! bursts where it lands, tears the floor open and throws its own shattered chunks about (the
//! reference's `MeteorAbility`).
//!
//! A cast keeps only dice: one seed, one tumble axis and a few unitless rolls a chunk. The arc,
//! the rock's size, the trail and the chunks' whole ballistic flight are worked out from the
//! settings every frame, so a meteor already in the air follows them.

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::effects::fissures::{FissureOptions, FissureSettings};
use crate::geometry::{AsteroidOptions, RibbonBuild, RibbonGeometry, RibbonMode, asteroid_triangles};
use crate::materials::meteor::{MeteorU, RockPlace, rock_mesh, rock_shape};
use crate::materials::volumetric_fire::{FireU, fire_hull_reach, fire_shape};
use crate::math::{ease, lerp, saturate, smoothstep};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry};
use crate::settings::{Meteor as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;

/// The most debris chunks.
const MAX_CHUNKS: usize = 28;
/// Slot 0 is the meteor; 1.. are the chunks it breaks into.
const SLOTS: usize = MAX_CHUNKS + 1;
/// How many points along the frame's travel the particle trail is split between.
const TRAIL_BATCHES: usize = 3;
/// Samples along the centre line of the flame's proxy hull.
const TRAIL_NODES: usize = 48;

/// The stream's radius profile, 0 tail to 1 head, in units of `trailWidth` (kept in step with
/// `flame_profile` in volumetric_fire.wesl, so the hull contains the volume).
fn radius_profile(u: f32, head_size: f32, wake_spread: f32) -> f32 {
    let body = (0.34 + 0.66 * u.powf(0.55)) * (1.0 + wake_spread * (1.0 - u).powf(1.8));
    body * (1.0 + (head_size - 1.0) * smoothstep(0.62, 1.0, u))
}

/// A chunk's dice: no metres, radians or seconds.
#[derive(Clone, Copy, Default)]
struct Chunk {
    /// Bearing of the throw, radians.
    angle: f32,
    /// 0..1 of the loft cone.
    elevation: f32,
    /// 0..1 speed jitter.
    speed: f32,
    /// 0..1 size jitter.
    size: f32,
    /// -1..1 tumble rate.
    spin: f32,
    spin_axis: Vec3,
}

/// A point on the unit sphere from two dice.
fn sphere_point(a: f32, b: f32) -> Vec3 {
    let phi = a.clamp(-1.0, 1.0).acos();
    let theta = b * TAU;
    Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin())
}

/// Where the meteor leaves the caster's hand.
fn launch_point(s: &Settings, c: &CastCtx) -> Vec3 {
    let p = c.origin + c.direction * s.hand_forward + c.side * s.hand_side;
    p.with_y(s.hand_height)
}

/// A point on the flight path, `t` from 0 (the hand) to 1 (the target). (`sin(π)` is a hair
/// below zero in f32, so it's clamped before the power: the reference's f64 lands just above.)
fn arc_point(s: &Settings, c: &CastCtx, t: f32) -> Vec3 {
    let t = saturate(t);
    let p = c.origin + c.direction * lerp(s.hand_forward, c.length, t) + c.side * (s.hand_side * (1.0 - t));
    p.with_y(lerp(s.hand_height, s.end_height, t) + s.arc * (t * PI).sin().max(0.0).powf(s.arc_curve.max(0.05)))
}

/// The unit direction of travel at `t`, differentiated numerically off the arc.
fn heading_at(s: &Settings, c: &CastCtx, t: f32) -> Vec3 {
    let d = arc_point(s, c, t + 0.01) - arc_point(s, c, t - 0.01);
    if d.length_squared() < 1e-8 { c.direction } else { d.normalize() }
}

fn rock_radius(s: &Settings) -> f32 {
    s.radius.max(0.02)
}

fn impact_length(s: &Settings, g: &SpellbookSettings) -> f32 {
    (s.lifetime * g.lifetime).max(0.2)
}

pub struct Meteor {
    rock: ShapeId,
    trail: ShapeId,
    ribbon: RibbonGeometry,
    trail_points: Vec<Vec3>,
    hull_points: Vec<Vec3>,
    /// The unit rock's triangles, and the shape settings it was made from.
    template: Vec<Vec3>,
    shape_key: Option<AsteroidOptions>,
    /// What the rock mesh was last built from.
    placed: Vec<RockPlace>,
    seeds: [f32; SLOTS],
    chunks: [Chunk; MAX_CHUNKS],
    chunk_count: usize,
    used: usize,
    seed: f32,
    tumble_axis: Vec3,
    /// How far along the line the trail was last paid out from.
    last_u: f32,
    /// The light's gutter, from the settings (the shimmer has no settings of its own).
    flicker: f32,
    flicker_speed: f32,
    embers: ParticleId,
    sparks: ParticleId,
    smoke: ParticleId,
    debris: ParticleId,
    ember_emitter: RateEmitter,
    spark_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
}

impl Meteor {
    /// The rock's shape options, as the reference's `_buildGeometry` reads them.
    fn asteroid_options(s: &Settings) -> AsteroidOptions {
        AsteroidOptions { seed: 11.7, detail: s.facets, lumpiness: s.lumpiness, noise_scale: s.lump_scale, roughness: s.surface_roughness, cuts: s.cuts, cut_depth: s.cut_depth, craters: s.craters, crater_depth: s.crater_depth, crater_size: s.crater_size }
    }

    /// Regenerates the rock when a shape setting moves.
    fn sync_geometry(&mut self, s: &Settings) {
        let options = Self::asteroid_options(s);
        if self.shape_key == Some(options) {
            return;
        }
        self.shape_key = Some(options);
        self.template = asteroid_triangles(&options);
        // Force a rebuild of the placed rocks.
        self.placed.clear();
    }

    /// How hot the rock is: 0 at the hand, 1 at the target.
    fn charge(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Travel {
            return 1.0;
        }
        saturate(c.u).powf(s.charge_curve.max(0.05))
    }

    fn chunk_radius(s: &Settings, record: &Chunk) -> f32 {
        (rock_radius(s) * s.chunk_scale * lerp(0.45, 1.15, record.size)).max(0.01)
    }

    /// The unit direction a chunk is thrown in: a loft cone, biased downrange.
    fn chunk_direction(s: &Settings, c: &CastCtx, record: &Chunk) -> Vec3 {
        let elevation = lerp(0.12, 1.4, record.elevation) * s.chunk_loft.max(0.0);
        let flat = elevation.cos();
        let mut out = Vec3::new(0.0, elevation.sin(), 0.0);
        out += c.side * (record.angle.cos() * flat);
        out += c.direction * (record.angle.sin() * flat + s.chunk_forward);
        if out.length_squared() < 1e-8 { Vec3::Y } else { out.normalize() }
    }

    /// Where a chunk is `elapsed` seconds after the impact (closed-form, landing on the floor),
    /// and its own clock, frozen when it lands.
    fn chunk_flight(s: &Settings, g: &SpellbookSettings, c: &CastCtx, record: &Chunk, elapsed: f32) -> (Vec3, f32) {
        let speed = s.chunk_speed * lerp(0.45, 1.35, record.speed) * g.particle_speed;
        let gravity = s.chunk_gravity.min(-0.01);
        let rest = Self::chunk_radius(s, record) * 0.8;
        let dir = Self::chunk_direction(s, c, record);
        let impact = arc_point(s, c, 1.0);
        let vy = dir.y * speed;
        let y0 = impact.y;
        // 0.5·g·t² + vy·t + (y0 − rest) = 0, the positive root.
        let discriminant = (vy * vy - 2.0 * gravity * (y0 - rest)).max(0.0);
        let landing = (vy + discriminant.sqrt()) / -gravity;
        let t = elapsed.min(landing);
        let mut out = impact + dir * (speed * t);
        out.y = rest.max(y0 + vy * t + 0.5 * gravity * t * t);
        (out, t)
    }

    /// Seconds since the meteor landed.
    fn since_impact(s: &Settings, g: &SpellbookSettings, c: &CastCtx) -> f32 {
        match c.phase {
            CastPhase::Fade => impact_length(s, g) + c.fade_time,
            CastPhase::Impact => c.impact_time,
            _ => 0.0,
        }
    }

    /// The live settings into the rock, the trail and the four particle systems.
    fn sync_uniforms(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.sync_geometry(s);
        self.flicker = s.light_flicker;
        self.flicker_speed = s.light_flicker_speed;

        let at = if c.phase == CastPhase::Travel { c.u } else { 1.0 };
        let heading = heading_at(s, c, at);
        MeteorU::from_settings(s, g, Self::charge(s, c), heading).set(fx.shapes.get_mut(self.rock));

        // The trail's uniforms are written in `update_trail`, which knows the hull.

        let embers = fx.particles.sys(self.embers);
        embers.set_gradient(s.color_ember_a, s.color_ember_b, s.color_ember_c, Some(s.color_ember_d));
        embers.u.gravity = Vec3::new(0.0, s.ember_rise, 0.0);
        embers.u.size_scale = s.ember_size * g.particle_size * 7.0;
        embers.u.life_scale = s.ember_lifetime * 0.5 * g.particle_lifetime;
        embers.u.speed_scale = g.particle_speed;
        embers.u.opacity = g.opacity;
        embers.u.glow = s.ember_glow * g.glow;
        embers.u.turbulence = s.ember_turbulence * g.turbulence;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.ember_glow * 0.8 * g.glow;
        sparks.u.stretch = s.spark_stretch;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.45 * g.turbulence;

        let debris = fx.particles.sys(self.debris);
        debris.set_gradient(s.color_debris_a, s.color_debris_b, s.color_debris_c, Some(s.color_debris_d));
        debris.u.gravity = Vec3::new(0.0, s.debris_gravity, 0.0);
        debris.u.size_scale = s.debris_size * g.particle_size * 7.0;
        debris.u.life_scale = g.particle_lifetime;
        debris.u.speed_scale = g.particle_speed;
        debris.u.opacity = g.opacity;
    }

    /// Places every rock from the live settings; `retract` 0..1 sinks the debris into the floor.
    fn update_rock(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, retract: f32) {
        let g = fx.g;
        let travelling = c.phase == CastPhase::Travel;
        let mut places = Vec::with_capacity(1 + self.chunk_count);

        // Slot 0: the meteor itself (once it has shattered it isn't drawn).
        if travelling {
            places.push(RockPlace { position: arc_point(s, c, c.u), rotation: Quat::from_axis_angle(self.tumble_axis, c.age * s.spin), scale: rock_radius(s), seed: self.seeds[0], heat: 1.0 });
        }

        // The chunks.
        let since = Self::since_impact(s, g, c);
        let cool = s.chunk_cool.max(0.05);
        for i in 0..self.chunk_count {
            let record = self.chunks[i];
            let radius = Self::chunk_radius(s, &record);
            let (mut pos, flight) = Self::chunk_flight(s, g, c, &record, since);
            if retract > 0.0 {
                pos.y -= ease::in_cubic(retract) * (radius * 2.0 + 0.5);
            }
            places.push(RockPlace { position: pos, rotation: Quat::from_axis_angle(record.spin_axis, record.spin * s.chunk_spin * flight), scale: radius, seed: self.seeds[1 + i], heat: saturate(1.0 - since / cool) });
        }

        self.used = if travelling { 1 } else { 1 + self.chunk_count };
        let shape = fx.shapes.get_mut(self.rock);
        shape.visible = !places.is_empty();
        // Rebuilt only when something moved.
        if places != self.placed {
            shape.set_mesh(rock_mesh(&self.template, &places));
            self.placed = places;
        }
    }

    /// Rebuilds the camera-facing proxy hull the fire is marched inside, sampled straight off the
    /// arc; `burn` 0..1 as the trail dies after the impact.
    fn update_trail(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, burn: f32) {
        let g = fx.g;
        let head = if c.phase == CastPhase::Travel { c.u } else { 1.0 };
        let span = s.trail_span.max(0.05) / c.length.max(0.1);
        // Once the rock is gone the tail eats its way up to the head.
        let tail = saturate(head - span * (1.0 - burn));

        let mut visible = (head - tail) * c.length > 0.06;
        let count = TRAIL_NODES + 1;
        let mut length = 0.0;
        if visible {
            for i in 0..count {
                self.trail_points[i] = arc_point(s, c, lerp(tail, head, i as f32 / (count - 1) as f32));
            }
            for i in 1..count {
                length += self.trail_points[i].distance(self.trail_points[i - 1]);
            }
            visible = length >= 1e-3;
        }
        let camera = fx.camera;
        let shape = fx.shapes.get_mut(self.trail);
        shape.visible = visible;
        if !visible {
            self.ribbon.clear();
            return;
        }

        // The volume thins out as it dies rather than only fading.
        let radius = s.trail_width.max(0.01) * (1.0 - burn * 0.65);
        let head_size = s.trail_head_size;
        let wake_spread = s.trail_wake_spread;
        let head_radius = radius * head_size;
        let reach = fire_hull_reach(s);
        let tail_pad = radius * radius_profile(0.0, 1.0, wake_spread) * reach;
        let head_pad = head_radius * reach;

        // Cap padding along the arc's own heading at each end; the wake has floated upward the
        // longer it has been behind the rock.
        self.hull_points[0] = self.trail_points[0] - heading_at(s, c, tail) * tail_pad;
        for i in 0..count {
            let age = 1.0 - i as f32 / (count - 1) as f32;
            self.hull_points[i + 1] = self.trail_points[i] + Vec3::Y * (s.trail_rise * age.powf(1.5));
        }
        self.hull_points[0].y += s.trail_rise;
        self.hull_points[count + 1] = self.trail_points[count - 1] + heading_at(s, c, head) * head_pad;

        let arc_length = tail_pad + length + head_pad;

        let mut u = FireU::from_settings(s, g);
        // The volume is no longer fed once the rock is gone: it thins, cools and tears apart.
        u.opacity = lerp(s.trail_opacity * g.opacity, 0.0, burn);
        u.head_fade = burn * 0.35;
        u.detachment = lerp(s.trail_detachment, 1.1, burn);
        u.seed = self.seed * 0.2;
        u.radius = radius;
        u.stream_length = length;
        u.arc_length = arc_length;
        u.tail_pad = tail_pad;
        u.set(shape);

        // Stretched upward and pushed outward by the noise: the hull is wider than the tube.
        let cover = 1.08 * reach * s.trail_plume.max(1.0);
        let profile = |t: f32, _i: usize| radius_profile(saturate((t * arc_length - tail_pad) / length), head_size, wake_spread) / head_size;
        self.ribbon.build(&self.hull_points, &RibbonBuild { count: Some(count + 2), width: 2.0 * head_radius * cover, mode: RibbonMode::Billboard, camera_position: Some(camera), width_profile: Some(&profile), ..default() });
        shape.set_mesh(self.ribbon.mesh());
    }

    /// The flash at the caster's hand as the rock leaves it.
    fn launch_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let pos = launch_point(s, c);

        // Off by default (muzzleSize 0).
        if s.muzzle_size > 0.0 {
            fx.burst(BurstMode::Fire, pos, BurstOptions { radius: s.muzzle_size * 0.25, end_radius: s.muzzle_size * g.explosion_intensity, life: 0.4, intensity: s.muzzle_intensity, opacity: 0.85, fresnel: 1.2, displace: 0.45, color_a: Some(s.color_hot), color_b: Some(s.color_flame_mid), color_c: Some(s.color_flame_edge), ..default() });
        }

        let direction = (c.direction * 0.5).with_y(0.7).normalize();
        let count = (30.0 * g.particle_count).round() as usize;
        fx.emit(self.sparks, count, Emit { position: pos, radius: 0.22, direction: Some(direction), speed: s.spark_speed * 0.9, speed_variance: 0.8, spread: 0.9, size: 0.16, size_variance: 0.7, life: s.spark_lifetime * 0.8, life_variance: 0.5, spin: 0.0, ..default() });

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.6 * g.explosion_intensity;
    }

    /// Embers, sparks and smoke shed along the stretch of arc covered this frame.
    fn trail_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let radius = rock_radius(s);
        // Pushed off the back of the rock.
        let back = -heading_at(s, c, c.u);

        let mut ember_count = (self.ember_emitter.tick(dt, s.ember_rate, g) as f32 * g.particle_count).round() as i64;
        if ember_count > 0 {
            let direction = back.with_y(back.y + 0.35).normalize();
            let batches = ember_count.min(TRAIL_BATCHES as i64);
            let per = (ember_count as f32 / batches as f32).ceil() as i64;
            while ember_count > 0 {
                let r = fx.rand();
                let position = arc_point(s, c, lerp(self.last_u, c.u, r));
                fx.emit(self.embers, per.min(ember_count) as usize, Emit { position, radius: radius * 0.9, direction: Some(direction), speed: s.ember_speed, speed_variance: 0.7, spread: 0.85, size: 0.13, size_variance: 0.6, life: s.ember_lifetime, life_variance: 0.45, spin: 0.0, ..default() });
                ember_count -= per;
            }
        }

        let spark_count = (self.spark_emitter.tick(dt, s.spark_rate, g) as f32 * g.particle_count).round() as usize;
        if spark_count > 0 {
            let r = fx.rand();
            let position = arc_point(s, c, lerp(self.last_u, c.u, r));
            let direction = back.with_y(back.y + 0.2).normalize();
            fx.emit(self.sparks, spark_count, Emit { position, radius: radius * 0.7, direction: Some(direction), speed: s.spark_speed, speed_variance: 0.85, spread: 0.95, size: 0.15, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.55, spin: 0.0, ..default() });
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            let r = fx.rand();
            let position = arc_point(s, c, lerp(self.last_u, c.u, r));
            fx.emit(self.smoke, smoke_count, Emit { position, radius: radius * 1.1, direction: Some(back), speed: s.smoke_speed, speed_variance: 0.6, spread: 0.75, size: 0.85, size_variance: 0.5, life: s.smoke_lifetime, life_variance: 0.4, spin: 0.5, ..default() });
        }
    }

    /// The crater keeps burning after the rock is gone.
    fn crater_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let impact = arc_point(s, c, 1.0);

        let ember_count = (self.ember_emitter.tick(dt, s.ember_rate * 0.5 * scale, g) as f32 * g.particle_count).round() as usize;
        if ember_count > 0 {
            fx.emit(self.embers, ember_count, Emit { position: impact.with_y(0.25), radius: s.scorch_radius * 0.9, direction: Some(Vec3::Y), speed: s.ember_speed * 0.8, speed_variance: 0.75, spread: 0.9, size: 0.14, size_variance: 0.6, life: s.ember_lifetime * 1.2, life_variance: 0.5, spin: 0.0, ..default() });
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate * 0.8 * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            fx.emit(self.smoke, smoke_count, Emit { position: impact.with_y(0.2), radius: s.scorch_radius * 1.1, direction: Some(Vec3::Y), speed: s.smoke_speed * 1.2, speed_variance: 0.6, spread: 0.85, size: 1.3, size_variance: 0.5, life: s.smoke_lifetime * 1.4, life_variance: 0.4, spin: 0.6, ..default() });
        }
    }
}

impl Ability for Meteor {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let rock = fx.shapes.add(rock_shape());
        fx.shapes.get_mut(rock).visible = false;

        // The fire trail's proxy hull: two points past the sampled window pad its end caps.
        let ribbon = RibbonGeometry::new(TRAIL_NODES + 2, true, &mut || fx.rand());
        let trail = fx.shapes.add(fire_shape(&ribbon));
        fx.shapes.get_mut(trail).visible = false;

        let mut seeds = [0.0; SLOTS];
        for seed in &mut seeds {
            *seed = fx.rand() * 10.0;
        }

        // Embers streaming off the rock: buoyant, so the trail rises and hangs.
        let embers = fx.particles.get("meteor.embers", ParticleOptions { capacity: 4000, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(embers).u;
        u.drag = 1.2;
        u.end_size = 0.06;
        u.size_in = 0.05;
        u.fade_in = 0.05;
        u.fade_out = 0.3;

        // Sparks: velocity-stretched streaks under gravity.
        let sparks = fx.particles.get("meteor.sparks", ParticleOptions { capacity: 3000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 0.7;
        u.end_size = 0.25;
        u.size_in = 0.02;
        u.fade_out = 0.5;

        // The smoke column: not additive, so it occludes.
        let smoke = fx.particles.get("meteor.smoke", ParticleOptions { capacity: 2600, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.7;
        u.end_size = 3.6;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.32;

        // Grit blown off the floor: lit, so it reads as rock.
        let debris = fx.particles.get("meteor.debris", ParticleOptions { capacity: 1800, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(debris).u;
        u.drag = 0.25;
        u.end_size = 0.85;
        u.fade_out = 0.72;

        Meteor {
            rock,
            trail,
            ribbon,
            trail_points: vec![Vec3::ZERO; TRAIL_NODES + 1],
            hull_points: vec![Vec3::ZERO; TRAIL_NODES + 3],
            template: Vec::new(),
            shape_key: None,
            placed: Vec::new(),
            seeds,
            chunks: [Chunk { spin_axis: Vec3::Y, ..default() }; MAX_CHUNKS],
            chunk_count: 0,
            used: 0,
            seed: 0.0,
            tumble_axis: Vec3::Y,
            last_u: 0.0,
            flicker: 0.25,
            flicker_speed: 13.0,
            embers,
            sparks,
            smoke,
            debris,
            ember_emitter: RateEmitter::default(),
            spark_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
        }
    }

    fn instance_count(&self) -> usize {
        self.used
    }

    /// The crater burns for `lifetime`, then everything withdraws over `fadeTime`.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        impact_length(s, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.2)
    }

    /// Fire gutters: a fast, uneven guttering.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let rate = self.flicker_speed.max(0.1);
        let wobble = (c.age * rate).sin() * (c.age * rate * 0.37 + 1.7).sin();
        1.0 - saturate(self.flicker) * (0.5 + 0.5 * wobble)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.ember_emitter.reset();
        self.spark_emitter.reset();
        self.smoke_emitter.reset();
        self.last_u = 0.0;
        self.chunk_count = 0;
        self.used = 1;

        // All a cast keeps: a seed, a tumble axis and the chunks' dice.
        self.seed = fx.rand() * 100.0;
        let (a, b) = (fx.rand_range(-1.0, 1.0), fx.rand());
        self.tumble_axis = sphere_point(a, b);
        for record in &mut self.chunks {
            record.angle = fx.rand() * TAU;
            record.elevation = fx.rand();
            record.speed = fx.rand();
            record.size = fx.rand();
            record.spin = fx.rand_range(-1.0, 1.0);
            let (a, b) = (fx.rand_range(-1.0, 1.0), fx.rand());
            record.spin_axis = sphere_point(a, b);
        }

        self.sync_uniforms(s, c, fx);
        self.update_rock(s, c, fx, 0.0);
        self.update_trail(s, c, fx, 0.0);
        self.launch_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_uniforms(s, c, fx);
        // The light rides the meteor, not the floor under it.
        c.position = arc_point(s, c, c.u);
        self.update_rock(s, c, fx, 0.0);
        self.update_trail(s, c, fx, 0.0);
        self.trail_fx(s, c, fx, dt);
        self.last_u = c.u;
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let scale = s.burst_size * g.explosion_intensity;
        self.chunk_count = (s.chunk_count.round().max(0.0) as usize).min(MAX_CHUNKS);

        let (hot, mid, edge) = (s.color_hot, s.color_flame_mid, s.color_flame_edge);
        let impact = arc_point(s, c, 1.0);
        let pos = impact.with_y(impact.y + scale * 0.28);

        // The fireball, and a faster inner flash that sells the detonation.
        fx.burst(BurstMode::Fire, pos, BurstOptions { radius: scale * 0.22, end_radius: scale, life: 0.9, intensity: s.burst_intensity, opacity: 0.95, fresnel: 1.1, displace: 0.55, turbulence: s.burst_turbulence * 0.6, color_a: Some(hot), color_b: Some(mid), color_c: Some(edge), ..default() });
        fx.burst(BurstMode::Fire, pos, BurstOptions { radius: scale * 0.1, end_radius: scale * 0.55, life: 0.35, intensity: s.burst_intensity * 2.2, opacity: 1.0, displace: 0.2, color_a: Some(hot), color_b: Some(hot), color_c: Some(mid), ..default() });

        // The ring that snaps outward across the floor.
        fx.decal(DecalType::Shockwave, impact, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.65, width: 0.07, intensity: 1.2, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // The crater: molten cracks torn through the floor.
        fx.fissure(impact, FissureOptions { radius: Some(s.fissure_radius * g.explosion_intensity), life: Some(s.fissure_life), ..default() }, FissureSettings::from(s));

        // A burnt patch under the lot.
        fx.decal(DecalType::Scorch, impact, DecalOptions { radius: s.scorch_radius * g.explosion_intensity, life: s.scorch_life, intensity: s.scorch_intensity, color_a: Some(s.color_scorch), color_b: Some(s.color_crack), height: 0.015, ..default() });

        // Everything thrown out of it.
        let thrown = Emit { position: pos, radius: scale * 0.22, direction: Some(Vec3::new(0.0, 0.6, 0.0)), speed: s.ember_speed * 2.6, speed_variance: 0.8, spread: 1.0, size: 0.2, size_variance: 0.7, life: s.ember_lifetime * 1.5, life_variance: 0.55, spin: 0.0, ..default() };
        fx.emit(self.embers, (s.burst_embers * g.particle_count).round() as usize, thrown);
        fx.emit(self.sparks, (s.burst_sparks * g.particle_count).round() as usize, Emit { speed: s.spark_speed * 2.4, size: 0.22, life: s.spark_lifetime * 1.6, ..thrown });

        let ground = Emit { position: impact.with_y(0.25), radius: s.scorch_radius * 0.7, direction: Some(Vec3::Y), speed: s.debris_speed, speed_variance: 0.75, spread: 0.85, size: 0.15, size_variance: 0.7, life: s.debris_lifetime, life_variance: 0.55, spin: 9.0, ..default() };
        fx.emit(self.debris, (s.burst_debris * g.particle_count).round() as usize, ground);
        fx.emit(self.smoke, (s.burst_smoke * g.particle_count).round() as usize, Emit { speed: s.smoke_speed * 2.6, spread: 1.0, size: 1.7, size_variance: 0.5, life: s.smoke_lifetime * 1.6, spin: 0.6, ..ground });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 2.4 * g.explosion_intensity;

        self.update_rock(s, c, fx, 0.0);
        self.update_trail(s, c, fx, 0.0);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let g = fx.g;
        // The trail is no longer fed, so it burns back from the head.
        let burn = saturate(Self::since_impact(s, g, c) / s.trail_burnout.max(0.05));
        self.sync_uniforms(s, c, fx);

        // The light drops onto the crater and stays there.
        c.position = arc_point(s, c, 1.0);

        let retract = if c.phase == CastPhase::Fade { saturate((c.fade_time - s.chunk_linger) / s.chunk_sink.max(0.05)) } else { 0.0 };
        self.update_rock(s, c, fx, retract);
        self.update_trail(s, c, fx, burn);

        // The crater burns while the debris lies there, and stops as it withdraws.
        if retract < 0.6 {
            self.crater_fx(s, c, fx, dt, if t <= 1.0 { 1.0 - t * 0.5 } else { 0.25 });
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.chunk_count = 0;
        self.used = 0;
        self.ribbon.clear();
        self.placed.clear();
        fx.shapes.get_mut(self.rock).visible = false;
        fx.shapes.get_mut(self.trail).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Meteor>("meteor");
}
