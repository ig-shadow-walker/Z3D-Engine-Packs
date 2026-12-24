//! Shrapnel Bloom: a machined canister (a real bolt) is thrown at the circle and lets go; its
//! fragments are hot steel that ricochet off the floor, cool from white to grey as they skitter,
//! dent the floor where they first land, and sink with it at the end (the reference's
//! `ShrapnelAbility` and its `RicochetField`).
//!
//! The ricochet: every fragment flies a piecewise ballistic, worked out again from the live
//! settings every frame. At each contact its vertical speed flips and is scaled by
//! `restitution`, its speed along the floor loses `friction`, and its tumble keeps `tumbleKeep`;
//! below `stopSpeed` it settles and slides out. The throw speed is fitted so the first touchdown
//! lands on the zone's ring (`R = v²·sin(2θ)/g`).

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Shrapnel as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::hard_surface::{BoltShape, BrushMode, HardGeometry, HardMesh, HardMeshOptions, HardShape, HardSurfaceMaterial, HardSurfaceParams, PlateShape, ShapeCache, blackbody_color, create_plate_geometry, heat_to_kelvin};
use crate::vfx::shatter_field::{ShatterField, ShatterOptions, ShatterRecord};

/// The most fragments in the air (`fragCount` is clamped to it).
const CAPACITY: usize = 96;
/// Two silhouettes: a torn plate and a bolt.
const VARIANTS: usize = 2;
/// Craters the floor carries: the first touchdowns sign it, the rest just bounce.
const POCK_MARKS: usize = 14;
/// Shape cache slots: the two fragment kinds and the canister.
const SLOT_PLATE: usize = 0;
const SLOT_BOLT: usize = 1;
const SLOT_CANISTER: usize = 2;

/// The live flight numbers (the reference's `_throw` params).
#[derive(Clone, Copy, Default)]
struct Throw {
    centre: Vec3,
    radius: f32,
    spawn_radius: f32,
    spawn_height: f32,
    range: f32,
    elevation: f32,
    speed_scale: f32,
    speed_jitter: f32,
    spread: f32,
    gravity: f32,
    restitution: f32,
    friction: f32,
    tumble_keep: f32,
    bounces: f32,
    stop_speed: f32,
    slide: f32,
    ground_spin: f32,
    seat: f32,
    floor: f32,
    size: f32,
    size_jitter: f32,
    shrink: f32,
    shrink_power: f32,
    spin: f32,
    spin_jitter: f32,
    lifetime: f32,
    randomness: f32,
}

/// Where a fragment was thrown from (the field's ZONE anchor).
fn anchor_of(r: &ShatterRecord, p: &Throw) -> Vec3 {
    let mut out = p.centre;
    let angle = r.angle * TAU;
    let radius = p.radius * r.radial * saturate(r.along);
    out.x += angle.cos() * radius;
    out.z += angle.sin() * radius;
    out.y += p.spawn_height;
    out + r.off * p.spawn_radius
}

/// A fragment's un-shrunk size, metres.
fn base_size_of(r: &ShatterRecord, p: &Throw) -> f32 {
    (p.size * (1.0 + r.size_roll * p.size_jitter * p.randomness)).max(0.001)
}

/// The height a resting fragment's centre sits at above the floor.
fn seat_of(r: &ShatterRecord, p: &Throw) -> f32 {
    base_size_of(r, p) * p.seat
}

/// Launch velocity: out along the fragment's bearing at `elevation`, at the speed whose
/// ballistic range is the zone's radius.
fn velocity_of(r: &ShatterRecord, p: &Throw) -> Vec3 {
    let spread = saturate(p.spread);
    let elevation = p.elevation.clamp(0.03, 1.5);
    let angle = r.angle * TAU;
    let bearing = Vec3::new(angle.cos(), 0.0, angle.sin());
    let mut out = (bearing * elevation.cos() + Vec3::Y * elevation.sin()).lerp(r.dir, spread);
    if out.length_squared() < 1e-8 {
        out = Vec3::Y;
    }
    out = out.normalize();

    let g = p.gravity.abs();
    let range = p.range.max(0.05);
    // sin(2θ) collapses at a vertical or grazing launch: the floor keeps the speed finite.
    let fitted = ((range * g) / (2.0 * elevation).sin().max(0.06)).sqrt();
    let speed = fitted * p.speed_scale * (1.0 + r.speed_roll * p.speed_jitter * p.randomness);
    out * speed
}

/// The piecewise ballistic: where a fragment is `t` seconds after it was thrown, and the spin
/// seconds it has gathered (damped at every bounce, so its tumble doesn't jump).
fn flight(r: &ShatterRecord, p: &Throw, t: f32) -> (Vec3, f32) {
    let start = anchor_of(r, p);
    let vel = velocity_of(r, p);

    let floor_y = p.floor + seat_of(r, p);
    let g = p.gravity.min(-0.01);
    let bounce = saturate(p.restitution);
    let mu = saturate(p.friction);
    let keep = saturate(p.tumble_keep);
    let max_bounces = p.bounces.round().max(0.0) as usize;
    let stop = p.stop_speed.max(0.02);
    let slide = p.slide.max(0.0);
    let ground = saturate(p.ground_spin);

    let (mut x, mut y, mut z) = (start.x, start.y.max(floor_y), start.z);
    let (mut vx, mut vy, mut vz) = (vel.x, vel.y, vel.z);
    let mut remain = t.max(0.0);
    let mut rate = 1.0;
    let mut turns = 0.0;
    let mut hits = 0;

    for _ in 0..=max_bounces + 1 {
        let rel = (y - floor_y).max(0.0);
        let disc = vy * vy - 2.0 * g * rel;
        let hit = (-vy - disc.max(0.0).sqrt()) / g;
        // Sitting on the floor with nothing left (or a NaN).
        if !(hit > 1e-6) {
            break;
        }
        if hit >= remain {
            x += vx * remain;
            z += vz * remain;
            y += vy * remain + 0.5 * g * remain * remain;
            turns += rate * remain;
            remain = 0.0;
            break;
        }
        x += vx * hit;
        z += vz * hit;
        y = floor_y;
        // The speed it arrives with (<= 0).
        let into = vy + g * hit;
        vx *= 1.0 - mu;
        vz *= 1.0 - mu;
        turns += rate * hit;
        rate *= keep;
        remain -= hit;
        hits += 1;

        let rebound = if hits > max_bounces { 0.0 } else { -bounce * into };
        // (Settled: it slides from here, its vertical speed gone.)
        if rebound < stop {
            break;
        }
        vy = rebound;
    }

    if remain > 0.0 {
        // Settled: it slides out what is left of its speed along the floor.
        let decay = if slide > 1e-3 { (1.0 - (-slide * remain).exp()) / slide } else { remain };
        x += vx * decay;
        z += vz * decay;
        y = floor_y;
        turns += rate * ground * decay;
    }
    (Vec3::new(x, y, z), turns)
}

/// Where and when a fragment first touches and how it leaves: the time since it was thrown,
/// or `None` for a fragment that never comes down.
fn first_bounce(r: &ShatterRecord, p: &Throw) -> Option<(f32, Vec3, Vec3)> {
    let mut point = anchor_of(r, p);
    let mut vel = velocity_of(r, p);
    let floor_y = p.floor + seat_of(r, p);
    let g = p.gravity.min(-0.01);
    let rel = (point.y - floor_y).max(0.0);
    let disc = vel.y * vel.y - 2.0 * g * rel;
    let hit = (-vel.y - disc.max(0.0).sqrt()) / g;
    if !(hit > 1e-6) {
        return None;
    }
    point.x += vel.x * hit;
    point.z += vel.z * hit;
    point.y = floor_y;
    let into = vel.y + g * hit;
    let mu = saturate(p.friction);
    vel.x *= 1.0 - mu;
    vel.z *= 1.0 - mu;
    vel.y = -saturate(p.restitution) * into;
    Some((hit, point, vel))
}

/// A copy of a body moved so its bounding box is centred on its origin (three's `center()`):
/// the tumble turns it about that point.
fn centred(g: &HardGeometry) -> HardGeometry {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for p in &g.positions {
        let p = Vec3::from_array(*p);
        min = min.min(p);
        max = max.max(p);
    }
    let mid = (min + max) * 0.5;
    let mut out = g.clone();
    for p in &mut out.positions {
        *p = (Vec3::from_array(*p) - mid).to_array();
    }
    out
}

pub struct Shrapnel {
    steel: HardSurfaceMaterial,
    shapes: ShapeCache,
    plate: PlateShape,
    bolt: BoltShape,
    canister_shape: BoltShape,
    /// The fragments' bodies, centred, by variant.
    bodies: [Option<Arc<HardGeometry>>; VARIANTS],
    /// The fragments' dice (the field is never drawn: the bodies are steel).
    field: ShatterField,
    frags: [HardMesh; VARIANTS],
    canister: HardMesh,
    canister_position: Vec3,
    pocks: GroundField,
    sparks: ParticleId,
    smoke: ParticleId,
    burst: bool,
    burst_at: f32,
    /// The one dice roll: the sheaf's resting phase, 0..1 of a turn.
    seed: f32,
    throw: Throw,
    land: Vec3,
    live: usize,
    /// Fragments past their lifetime (the field retires them for good).
    retired: [bool; CAPACITY],
    /// Has each fragment's first contact been signed.
    bounced: [bool; CAPACITY],
    /// The craters: whose fragment made each, when, and where it was last.
    mark_fragment: [usize; POCK_MARKS],
    mark_time: [f32; POCK_MARKS],
    mark_at: [Vec2; POCK_MARKS],
    mark_count: usize,
}

impl Shrapnel {
    fn since_burst(&self, c: &CastCtx) -> f32 {
        if self.burst { (c.age - self.burst_at).max(0.0) } else { 0.0 }
    }

    /// The steel's temperature, 0..1: Newton's cooling from `heatStart` once it has burst.
    fn heat_now(&self, s: &Settings, c: &CastCtx) -> f32 {
        if !self.burst {
            return saturate(s.heat_start);
        }
        saturate(s.heat_start) * (-s.cool_rate.max(0.0) * self.since_burst(c)).exp()
    }

    fn landing_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// One fragment silhouette: 0 a torn plate, 1 a bolt; centred once each time it's rebuilt.
    fn fragment_geometry(&mut self, s: &Settings, variant: usize) -> Arc<HardGeometry> {
        let geometry = if variant == 0 {
            let p = &mut self.plate;
            p.width = s.plate_width.max(0.1);
            p.depth = s.plate_depth.max(0.1);
            p.thickness = s.plate_thickness.max(0.01);
            p.bevel = s.plate_bevel.max(0.0);
            p.corner = s.plate_corner.clamp(0.0, 0.5);
            p.bolts = s.plate_bolts.round().max(0.0);
            p.bolt_radius = s.plate_bolt_radius.max(0.005);
            self.shapes.get(SLOT_PLATE, &HardShape::Plate(*p))
        } else {
            let b = &mut self.bolt;
            b.length = s.bolt_length.max(0.4);
            b.head_height = s.bolt_head.max(0.1);
            b.shank_radius = s.bolt_shank.clamp(0.05, 0.48);
            b.thread_turns = s.bolt_thread.max(0.0);
            b.thread_depth = s.bolt_thread_depth.max(0.0);
            self.shapes.get(SLOT_BOLT, &HardShape::Bolt(*b))
        };
        if self.shapes.changed || self.bodies[variant].is_none() {
            self.bodies[variant] = Some(Arc::new(centred(&geometry)));
        }
        self.bodies[variant].clone().unwrap()
    }

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, fade_phase: f32, poll: bool) {
        let g = fx.g;
        self.land = Self::landing_point(c);
        self.sync_steel(s, c, g);
        self.sync_canister(s, c, fx);
        self.sync_fragments(s, c, fx, fade_phase);
        if poll {
            self.poll_contacts(s, c, fx);
        }
        self.sync_pocks(s, c, fx, fade);
        self.sync_particles(s, fx);
    }

    fn steel_params(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> HardSurfaceParams {
        HardSurfaceParams {
            color_metal: s.color_metal,
            color_deep: s.color_deep,
            color_scale: s.color_scale,
            color_polish: s.color_polish,
            color_spec: s.color_spec,
            roughness: s.roughness,
            metalness: s.metalness,
            env_intensity: s.env_intensity,
            brush: BrushMode::from_index(s.brush_mode.clamp(0.0, 2.0).round()),
            brush_axis_x: s.brush_axis_x,
            brush_axis_y: s.brush_axis_y,
            brush_axis_z: s.brush_axis_z,
            anisotropy: s.anisotropy,
            specular: s.specular,
            grain: s.grain,
            grain_scale: s.grain_scale,
            grain_stretch: s.grain_stretch,
            scale: s.mill_scale,
            scale_scale: s.mill_scale_size,
            scale_sharp: s.mill_scale_sharp,
            pit: s.pit,
            pit_scale: s.pit_scale,
            wear: s.wear,
            wear_grain: s.wear_grain,
            heat: self.heat_now(s, c),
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
        }
    }

    fn sync_steel(&mut self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) {
        let p = self.steel_params(s, c, g);
        self.steel.sync(&p);
    }

    /// The canister on its arc over the cast line: `apex·sin(πu)`, tumbling end over end.
    fn sync_canister(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        if self.burst {
            self.canister.visible = false;
            self.canister.update(fx, &self.steel);
            return;
        }
        let shape = &mut self.canister_shape;
        shape.length = s.canister_length.max(0.4);
        shape.head_height = s.canister_head.max(0.1);
        shape.shank_radius = s.canister_shank.clamp(0.05, 0.48);
        shape.thread_turns = s.canister_thread.max(0.0);
        shape.washer = s.canister_washer.max(0.0);
        let geometry = self.shapes.get(SLOT_CANISTER, &HardShape::Bolt(*shape));
        self.canister.set_geometry(&geometry);

        let u = if c.phase == CastPhase::Travel { saturate(c.u) } else { 1.0 };
        let mut position = c.point_at(u);
        position.y = s.canister_height * (1.0 - u) + s.charge_height * u + s.canister_apex * (PI * u).sin();
        self.canister_position = position;
        let rotation = Quat::from_euler(EulerRot::XYZ, s.canister_spin * c.age, self.seed * TAU, c.direction.x.atan2(c.direction.z));
        self.canister.set_transform(Transform { translation: position, rotation, scale: Vec3::splat(s.canister_size.max(0.02)) });
        self.canister.visible = true;
        self.canister.update(fx, &self.steel);
    }

    /// The sheaf: the live flight numbers, then every fragment flown again and drawn.
    fn sync_fragments(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade_phase: f32) {
        let g = fx.g;
        let bodies = [self.fragment_geometry(s, 0), self.fragment_geometry(s, 1)];
        for (v, body) in bodies.iter().enumerate() {
            self.frags[v].set_geometry(body);
        }

        self.throw = Throw {
            centre: self.land,
            radius: s.charge_radius,
            spawn_radius: s.charge_radius,
            spawn_height: s.charge_height,
            // The launch, fitted to the aim indicator.
            range: s.zone_radius.max(0.1),
            elevation: s.elevation,
            speed_scale: s.speed_scale,
            speed_jitter: s.speed_jitter,
            spread: s.spread,
            gravity: s.gravity,
            // The ricochet.
            restitution: s.restitution,
            friction: s.friction,
            tumble_keep: s.tumble_keep,
            bounces: s.bounces,
            stop_speed: s.stop_speed,
            slide: s.slide,
            ground_spin: s.ground_spin,
            seat: s.seat,
            // The exit: the floor drops away under the settled pieces.
            floor: -s.exit_sink * ease::in_quad(saturate(fade_phase)),
            // The bodies.
            size: s.frag_size,
            size_jitter: s.frag_size_jitter,
            shrink: s.frag_shrink,
            shrink_power: s.frag_shrink_power,
            spin: s.frag_spin,
            spin_jitter: s.frag_spin_jitter,
            lifetime: s.frag_lifetime * g.lifetime,
            randomness: g.randomness,
        };
        self.update_fragments(fx, c.age);
    }

    /// The field's frame loop with the ricochet's flight (no floor clamp: the solver owns the
    /// floor) and a tumble read from the gathered spin seconds.
    fn update_fragments(&mut self, fx: &mut Fx, now: f32) {
        let p = self.throw;
        let lifetime = p.lifetime.max(0.02);
        let shrink = saturate(p.shrink);
        let mut used = [0usize; VARIANTS];
        let mut live = 0;
        let parked = Transform { translation: Vec3::new(0.0, -999.0, 0.0), rotation: Quat::IDENTITY, scale: Vec3::splat(0.0001) };

        for i in 0..CAPACITY {
            let record = self.field.records()[i];
            let variant = i % VARIANTS;
            let slot = i / VARIANTS;
            let born = if self.retired[i] { -1.0 } else { record.born };
            let age = if born < 0.0 { -1.0 } else { now - born };
            let life = age / lifetime;

            if age < 0.0 || life >= 1.0 {
                if born >= 0.0 && life >= 1.0 {
                    self.retired[i] = true;
                }
                self.frags[variant].set_matrix_at(slot, parked);
                used[variant] = used[variant].max(slot + 1);
                continue;
            }

            let size = base_size_of(&record, &p) * (1.0 - shrink * life.powf(p.shrink_power));
            let (position, turns) = flight(&record, &p, age);
            let rate = p.spin * (1.0 + record.spin_roll * p.spin_jitter * p.randomness);
            let axis = if record.axis.length_squared() < 1e-8 { Vec3::Y } else { record.axis.normalize() };
            self.frags[variant].set_matrix_at(slot, Transform { translation: position, rotation: Quat::from_axis_angle(axis, rate * turns), scale: Vec3::splat(size.max(0.0005)) });
            used[variant] = used[variant].max(slot + 1);
            live += 1;
        }

        for v in 0..VARIANTS {
            self.frags[v].count = used[v];
            self.frags[v].visible = live > 0;
            self.frags[v].update(fx, &self.steel);
        }
        self.live = live;
    }

    fn record_live(&self, i: usize) -> Option<ShatterRecord> {
        let record = self.field.records()[i];
        (record.born >= 0.0 && !self.retired[i]).then_some(record)
    }

    /// The craters, worked out again from the solver every frame so they follow the settings.
    fn sync_pocks(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let radius = s.pock_radius.max(0.5);

        self.pocks.clear_marks();
        for i in 0..self.mark_count {
            if let Some(record) = self.record_live(self.mark_fragment[i])
                && let Some((_, contact, _)) = first_bounce(&record, &self.throw)
            {
                self.mark_at[i] = Vec2::new((contact.x - self.land.x) / radius, (contact.z - self.land.z) / radius);
            }
            self.pocks.mark(self.mark_at[i].x, self.mark_at[i].y, self.mark_time[i], saturate(s.pock_load));
        }

        let heat = self.heat_now(s, c);
        let params = GroundParams {
            centre: Some(self.land),
            yaw: 0.0,
            height: s.pock_height,
            radius,
            length: radius * 2.0,
            grow: 1.0,
            recede: 0.0,
            progress: 1.0,
            fade,
            seed: self.seed * 100.0,

            edge: s.pock_edge,
            ragged: s.pock_ragged,
            ragged_scale: s.pock_ragged_scale,
            warp: s.pock_warp,

            relief: s.pock_relief,
            normal_step: s.pock_normal_step,
            ambient: s.pock_ambient,
            wrap: s.pock_wrap,
            specular: s.pock_specular,
            gloss: s.pock_gloss,
            parallax: s.pock_parallax,

            depth: s.pock_depth,
            lift: s.pock_lift,
            thickness: s.pock_rim_width,
            detail: s.pock_grain,
            speed: s.pock_dig,
            mark_life: s.pock_life,
            mark_radius: s.pock_mark_radius,

            additive: false,
            // The scorch is the fragment's own temperature: it fades with the cooling.
            emissive: s.pock_emissive * (0.25 + 0.75 * heat),
            opacity: s.pock_opacity,
            depth_fade: s.pock_depth_fade,
            color_base: s.color_pock_base,
            color_edge: s.color_pock_edge,
            color_glow: s.color_pock_glow,
            color_deep: s.color_pock_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.pocks.update(fx, &params);
        self.pocks.set_visible(fx, self.mark_count > 0 && fade > 0.004);
    }

    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = 1.8 * g.glow;
        sparks.u.stretch = s.spark_stretch;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = s.smoke_turbulence * g.turbulence;
    }

    /// The tint sparks leave at: the black-body colour of the steel that threw them, let back
    /// toward the first gradient stop by `sparkHeatTint`.
    fn spark_tint(&self, s: &Settings, c: &CastCtx) -> Vec3 {
        blackbody_color(heat_to_kelvin(self.heat_now(s, c), s.heat_cold, s.heat_hot)).lerp(s.color_spark_a, 1.0 - saturate(s.spark_heat_tint))
    }

    /// A crater and a spray wherever a fragment has just touched down for the first time.
    fn poll_contacts(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let count = (s.bounce_sparks * g.particle_count).round() as usize;
        for i in 0..CAPACITY {
            if self.bounced[i] {
                continue;
            }
            let Some(record) = self.record_live(i) else { continue };
            let Some((hit, contact, outgoing)) = first_bounce(&record, &self.throw) else { continue };
            if c.age - record.born < hit {
                continue;
            }
            self.bounced[i] = true;

            if self.mark_count < POCK_MARKS {
                let index = self.mark_count;
                self.mark_count += 1;
                let radius = s.pock_radius.max(0.5);
                self.mark_fragment[index] = i;
                self.mark_time[index] = fx.time;
                self.mark_at[index] = Vec2::new((contact.x - self.land.x) / radius, (contact.z - self.land.z) / radius);
            }

            if count > 0 {
                // Along the outgoing velocity: sparks off a ricochet leave the way it did.
                let tint = self.spark_tint(s, c);
                fx.emit(
                    self.sparks,
                    count,
                    Emit { position: contact, radius: 0.05, direction: Some(outgoing.normalize_or_zero()), speed: s.spark_speed * 0.55, speed_variance: 0.7, spread: 0.35, size: 0.1, size_variance: 0.7, life: s.spark_lifetime * 0.7, life_variance: 0.5, spin: 0.0, tint: Some(tint), ..default() },
                );
            }
        }
    }
}

impl Ability for Shrapnel {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let steel = HardSurfaceMaterial::new(false);
        let mut shapes = ShapeCache::new(3);
        let plate = PlateShape { corner_steps: 4.0, bolt_segments: 12.0, bolt_inset: 0.2, ..default() };
        let bolt = BoltShape { shank_segments: 14.0, thread_steps: 5.0, ..default() };
        let canister_shape = BoltShape { shank_segments: 18.0, thread_steps: 6.0, ..default() };

        // The fragments' dice. Its own drawing is never shown: the bodies are drawn in steel below.
        let field = ShatterField::new(fx, |_| create_plate_geometry(&PlateShape { bolts: 0.0, corner_steps: 1.0, ..default() }).mesh(), ShatterOptions { variants: VARIANTS, capacity: CAPACITY, render_order: 2.0, name: Some("ShrapnelDice".into()), ..default() });

        let frag = |fx: &mut Fx, v: usize| {
            let mut mesh = HardMesh::new(fx, HardMeshOptions { name: format!("Shrapnel:frags{v}"), capacity: CAPACITY / VARIANTS, cast_shadow: true });
            mesh.count = 0;
            mesh.visible = false;
            mesh
        };
        let frags = [frag(fx, 0), frag(fx, 1)];

        let mut canister = HardMesh::new(fx, HardMeshOptions { name: "Shrapnel:canister".into(), capacity: 1, cast_shadow: true });
        canister.set_geometry(&shapes.get(SLOT_CANISTER, &HardShape::Bolt(canister_shape)));
        canister.count = 0;

        // A nick in the floor shades it; it never lights it.
        let mut pocks = GroundField::new(fx, GroundOptions { mode: GroundMode::Pock, marks: POCK_MARKS, additive: false, depth_test: true, name: Some("ShrapnelPocks".into()), ..default() });
        pocks.set_visible(fx, false);

        let sparks = fx.particles.get("shrapnel.sparks", ParticleOptions { capacity: 3000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.5;
        u.end_size = 0.22;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.44;

        // Propellant smoke, not additive: it hides the fragments crossing it.
        let smoke = fx.particles.get("shrapnel.smoke", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.9;
        u.end_size = 3.0;
        u.size_in = 0.1;
        u.fade_in = 0.14;
        u.fade_out = 0.32;

        Shrapnel {
            steel,
            shapes,
            plate,
            bolt,
            canister_shape,
            bodies: [None, None],
            field,
            frags,
            canister,
            canister_position: Vec3::ZERO,
            pocks,
            sparks,
            smoke,
            burst: false,
            burst_at: 0.0,
            seed: 0.0,
            throw: Throw::default(),
            land: Vec3::ZERO,
            live: 0,
            retired: [false; CAPACITY],
            bounced: [false; CAPACITY],
            mark_fragment: [0; POCK_MARKS],
            mark_time: [0.0; POCK_MARKS],
            mark_at: [Vec2::ZERO; POCK_MARKS],
            mark_count: 0,
        }
    }

    fn instance_count(&self) -> usize {
        self.live + if self.burst { 0 } else { 1 }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.hold_time + s.smoke_lifetime * 0.5) * g.lifetime).max(0.4)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.2)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.seed = fx.rand();
        self.burst = false;
        self.burst_at = 0.0;
        self.mark_count = 0;
        self.bounced = [false; CAPACITY];
        self.retired = [false; CAPACITY];

        self.field.clear(fx);
        self.pocks.clear_marks();
        self.pocks.set_visible(fx, false);
        self.canister.visible = true;

        self.sync(s, c, fx, 1.0, 0.0, false);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0, 0.0, false);
        // The light rides the canister.
        c.position = self.canister_position;
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.burst = true;
        self.burst_at = c.age;
        self.land = Self::landing_point(c);

        // `along = 1`: every fragment from the circle's centre, scattered inside `chargeRadius`.
        self.field.burst(fx, c.age, (s.frag_count.round() as usize).min(CAPACITY), 1.0, 0.0);
        self.sync(s, c, fx, 1.0, 0.0, false);

        let position = self.land.with_y(s.charge_height);
        fx.burst(
            BurstMode::Fire,
            position,
            BurstOptions { radius: s.burst_size * 0.25, end_radius: s.burst_size * g.explosion_intensity, life: 0.5, intensity: s.burst_intensity, opacity: 0.85, fresnel: 1.4, displace: 0.7, squash: 0.7, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        let radius = s.charge_radius.max(0.05);
        fx.emit(
            self.sparks,
            (s.burst_sparks * g.particle_count).round() as usize,
            Emit { position, radius, direction: Some(Vec3::Y), speed: s.spark_speed, speed_variance: 0.9, spread: 1.0, size: 0.18, size_variance: 0.8, life: s.spark_lifetime, life_variance: 0.6, spin: 0.0, tint: Some(self.spark_tint(s, c)), ..default() },
        );
        fx.emit(
            self.smoke,
            (s.smoke_count * g.particle_count).round() as usize,
            Emit { position, radius, direction: Some(Vec3::Y), speed: s.smoke_speed, speed_variance: 0.75, spread: 0.95, size: 0.85, size_variance: 0.5, life: s.smoke_lifetime, life_variance: 0.4, spin: 0.5, ..default() },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, _dt: f32, t: f32) {
        // `t` 0..1 while the pieces move, then 1..2 while the floor drops out from under them.
        let fade_phase = if t <= 1.0 { 0.0 } else { saturate(t - 1.0) };
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(fade_phase) };
        self.sync(s, c, fx, fade, fade_phase, true);
        c.position = self.land.with_y(s.light_height);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.burst = false;
        self.burst_at = 0.0;
        self.mark_count = 0;
        self.bounced = [false; CAPACITY];
        self.field.clear(fx);
        self.pocks.clear_marks();
        self.pocks.set_visible(fx, false);
        self.live = 0;
        for frag in &mut self.frags {
            frag.count = 0;
            frag.update(fx, &self.steel);
        }
        self.canister.visible = false;
        self.canister.update(fx, &self.steel);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Shrapnel>("shrapnel");
}
