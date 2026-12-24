//! Hemolance: a fanned volley of blood needles thrown at one point, each leaving a thread of red
//! mist in the air behind it (the reference's `HemolanceAbility`). The needles leave one after
//! another, so the volley arrives as a ripple with the flash on the last one, and each leaves a
//! pool where it lands.
//!
//! The mist is the trail: one strip of ribbons that mirrors the needles' straight flights, each
//! point of it as old as the time since its needle passed, swelling and lifting as it ages.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::fx_uniforms;
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Hemolance as Settings, SpellbookSettings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::projectile::{FlightMode, Projectile, ProjectileOptions, ProjectileParams, Stagger};

/// The most needles a volley.
const MAX_NEEDLES: usize = 16;
/// Samples along one mist thread.
const MIST_NODES: usize = 28;
/// Three sides: a lance, not a rod.
const NEEDLE_SIDES: usize = 3;
/// How many pools the floor carries at once.
const FLOOR_MARKS: usize = 12;

/// The reference's `hash11`, in its own precision.
fn hash11(n: f64) -> f32 {
    let s = (n * 127.1).sin() * 43_758.545_312_3;
    (s - s.floor()) as f32
}

/// One needle in unit space: the tip at y = 1, the tail at y = -1, the widest ring a third of
/// the way back from the tip. Separate triangles (the projectile gives each face its normal).
fn needle_mesh() -> Mesh {
    use std::f64::consts::TAU;
    let sides = NEEDLE_SIDES;
    let rings: [[f64; 2]; 4] = [[-1.0, 0.0], [-0.62, 0.55], [0.34, 1.0], [1.0, 0.0]];
    let ring_points: Vec<Vec<[f32; 3]>> = rings
        .iter()
        .map(|[y, r]| {
            (0..sides)
                .map(|i| {
                    let angle = (i as f64 / sides as f64) * TAU;
                    [(angle.cos() * r) as f32, *y as f32, (angle.sin() * r) as f32]
                })
                .collect()
        })
        .collect();

    let mut positions: Vec<[f32; 3]> = Vec::new();
    for ring in 0..ring_points.len() - 1 {
        let lower = &ring_points[ring];
        let upper = &ring_points[ring + 1];
        for i in 0..sides {
            let j = (i + 1) % sides;
            positions.extend_from_slice(&[lower[i], lower[j], upper[i], lower[j], upper[j], upper[i]]);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh
}

fx_uniforms! {
    /// The needles' numbers (the reference's `createNeedleMaterial`).
    pub struct NeedleU {
        color_core: Vec3,
        color_edge: Vec3,
        color_deep: Vec3,
        glow: f32,
        opacity: f32,
        rim: f32,
        tip: f32,
        global_glow: f32,
        shader_intensity: f32,
    }
}

fx_uniforms! {
    /// The mist threads' numbers.
    pub struct MistU {
        /// The cast's age, seconds.
        clock: f32,
        /// The same as the needles'.
        path_curve: f32,
        /// Seconds a point of mist lasts.
        life: f32,
        /// Metres: its half-width where it's laid, and what it swells by at full age.
        width: f32,
        spread: f32,
        /// Metres a second it rises.
        drift: f32,
        /// Metres of wander at full age, features a metre, and how fast they move.
        wander: f32,
        wander_scale: f32,
        wander_speed: f32,
        color_a: Vec3,
        color_b: Vec3,
        color_c: Vec3,
        color_d: Vec3,
        opacity: f32,
        core: f32,
        falloff: f32,
        soft_fade: f32,
        shader_intensity: f32,
    }
}

/// One thread: where its needle leaves and lands, when, and two dice.
#[derive(Clone, Copy, Default)]
struct Thread {
    launch: Vec3,
    land: Vec3,
    delay: f32,
    flight: f32,
    seed: f32,
    hand: f32,
}

/// The mist: one strip that carries a ribbon a needle (the reference's `MistThreads`).
struct MistThreads {
    shape: ShapeId,
    threads: [Thread; MAX_NEEDLES],
    live: usize,
}

impl MistThreads {
    fn new(fx: &mut Fx) -> Self {
        let mut desc = shape_desc::<MistU>("hemolance.mist", Mesh::from(Triangle3d::default()), "abilities/blood/hemolance_mist.wesl", include_str!("hemolance_mist.wesl"), FxBlend::Blend, true);
        desc.reads_depth = true;
        desc.depth_bias = 11.0;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        MistThreads { shape, threads: [Thread::default(); MAX_NEEDLES], live: 0 }
    }

    fn count(&self) -> usize {
        self.live
    }

    fn set_thread(&mut self, slot: usize, thread: Thread) {
        if slot < MAX_NEEDLES {
            self.threads[slot] = thread;
        }
    }

    /// Draws the first `count` threads with `u`.
    fn commit(&mut self, fx: &mut Fx, count: usize, u: &MistU) {
        self.live = count.min(MAX_NEEDLES);
        let shape = fx.shapes.get_mut(self.shape);
        shape.visible = self.live > 0;
        u.set(shape);
        if self.live == 0 {
            return;
        }

        let mut positions: Vec<[f32; 3]> = Vec::with_capacity(self.live * MIST_NODES * 2);
        let mut launch: Vec<[f32; 4]> = Vec::with_capacity(positions.capacity());
        let mut land: Vec<[f32; 4]> = Vec::with_capacity(positions.capacity());
        let mut dice: Vec<[f32; 4]> = Vec::with_capacity(positions.capacity());
        let mut indices: Vec<u32> = Vec::with_capacity(self.live * (MIST_NODES - 1) * 6);
        for t in &self.threads[..self.live] {
            let base = positions.len() as u32;
            for n in 0..MIST_NODES {
                let v = n as f32 / (MIST_NODES - 1) as f32;
                for side in [-1.0, 1.0] {
                    positions.push([v, side, 0.0]);
                    launch.push([t.launch.x, t.launch.y, t.launch.z, t.delay]);
                    land.push([t.land.x, t.land.y, t.land.z, t.flight]);
                    dice.push([t.seed, t.hand, 0.0, 0.0]);
                }
            }
            for n in 0..(MIST_NODES - 1) as u32 {
                let a = base + n * 2;
                indices.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            }
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(ATTRIBUTE_FX[0], launch);
        mesh.insert_attribute(ATTRIBUTE_FX[1], land);
        mesh.insert_attribute(ATTRIBUTE_FX[2], dice);
        mesh.insert_indices(Indices::U32(indices));
        shape.set_mesh(mesh);
    }

    fn reset(&mut self, fx: &mut Fx) {
        self.live = 0;
        fx.shapes.get_mut(self.shape).visible = false;
    }
}

pub struct Hemolance {
    needles: Projectile,
    mist: MistThreads,
    /// Every pool, in one quad.
    floor: GroundField,
    /// Blood thrown up off the floor: lit, so it reads as a liquid.
    droplets: ParticleId,
    /// Spray thrown back along the lance.
    spray: ParticleId,
    /// The red haze that hangs where the volley struck.
    haze: ParticleId,
    /// Rolled per cast.
    seed: f32,
    /// Has the last needle landed? The flash goes on the end of the ripple.
    closed: bool,
    /// Needles drawn on the last sync.
    live: usize,
    /// Where the needles converge, as of the last sync.
    centre: Vec3,
    /// The light's pulse, as of the last sync.
    pulse: f32,
    pulse_speed: f32,
}

impl Hemolance {
    fn clock(g: &SpellbookSettings) -> f32 {
        g.speed.max(0.05)
    }

    fn needle_count(s: &Settings) -> usize {
        s.needles.round().clamp(0.0, MAX_NEEDLES as f32) as usize
    }

    /// When needle `index` leaves, seconds: the same ripple the projectile works out.
    fn needle_delay(s: &Settings, g: &SpellbookSettings, index: usize) -> f32 {
        (s.volley_lead.max(0.0) + s.ripple_phase.max(0.0) * index as f32) / Self::clock(g)
    }

    /// Seconds a needle is in the air.
    fn needle_flight(s: &Settings, g: &SpellbookSettings) -> f32 {
        s.needle_time.max(0.02) / Self::clock(g)
    }

    /// Seconds from the cast to the last needle landing.
    fn volley_duration(s: &Settings, g: &SpellbookSettings) -> f32 {
        let last = Self::needle_count(s).saturating_sub(1);
        Self::needle_delay(s, g, last) + Self::needle_flight(s, g)
    }

    /// Where the volley leaves the caster.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    fn yaw(c: &CastCtx) -> f32 {
        c.direction.x.atan2(c.direction.z)
    }

    /// The flight, from the live settings.
    fn fill_flight(s: &Settings, g: &SpellbookSettings) -> ProjectileParams {
        let count = Self::needle_count(s);
        ProjectileParams {
            mode: FlightMode::Volley,
            // (`needle_delay` mirrors the ripple, and only the ripple.)
            stagger: Stagger::Ripple,
            count: count as f32,
            radius: s.needle_radius,
            size_jitter: 0.0,
            stretch: s.needle_length,
            align: s.needle_align,
            spin: s.needle_spin,
            flash: s.needle_flash,

            hand_forward: s.hand_forward,
            hand_side: s.hand_side,
            hand_height: s.hand_height,
            fan_width: s.fan_width,
            sky_back: 0.0,
            sky_height: 0.0,
            sky_scatter: 0.0,

            land_height: s.land_height,
            spread_side: s.spread_side,
            spread_forward: s.spread_forward,
            land_in_zone: false,
            zone_radius: 1.0,
            zone_bias: 0.5,

            // Dead straight, which is what lets the mist mirror it.
            path_curve: s.path_curve,
            apex: 0.0,
            apex_curve: 1.0,
            weave_side: 0.0,
            weave_up: 0.0,
            weave_turns: 1.0,
            weave_turns_up: 1.0,
            weave_phase: 0.0,
            weave_decay: 1.0,

            flight_time: Self::needle_flight(s, g),
            speed_jitter: 0.0,
            lead: Self::needle_delay(s, g, 0),
            window: (s.ripple_phase.max(0.0) * count.saturating_sub(1) as f32) / Self::clock(g),
            fill_bias: 0.0,
            fill_scatter: 0.0,
            hash_cell: 1.0,
            linger: 0.0,
            sink: 0.0,
            load: 0.0,

            // No trail: the mist strip is the trail.
            trail_width: 0.0,
            trail_opacity: 0.0,
            ..default()
        }
    }

    /// The pools, from the live settings.
    fn fill_ground(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings, fade: f32) -> GroundParams {
        GroundParams {
            centre: Some(self.centre),
            yaw: Self::yaw(c),
            height: s.field_height,
            radius: s.field_radius,
            length: s.field_radius * 2.0,
            grow: 1.0,
            recede: 0.0,
            progress: 1.0,
            inscribe: 1.0,
            ignite: 0.0,
            fade,
            seed: self.seed,

            edge: s.field_edge,
            ragged: s.field_ragged,
            ragged_scale: s.field_ragged_scale,
            warp: s.field_warp,

            relief: s.field_relief,
            normal_step: 0.04,
            ambient: 0.26,
            wrap: 0.4,
            specular: s.field_specular,
            gloss: s.field_gloss,
            parallax: 0.12,

            cell: 0.5,
            cell_jitter: 0.8,
            seam: 0.05,
            thickness: s.pool_thickness,
            lift: s.pool_rim,
            depth: s.pool_depth,
            width: 0.5,
            sharp: 0.5,
            detail: s.pool_detail,
            swirl: 0.0,
            arms: 5.0,
            // The dig rate, run fast: blood arrives at the speed of the hit.
            speed: s.pool_spread,
            flow: 0.0,
            wind_angle: 0.0,

            mark_life: s.pool_life,
            mark_radius: s.pool_radius,

            additive: false,
            emissive: s.field_emissive * g.glow,
            opacity: s.field_opacity,
            depth_fade: 0.35,
            color_base: s.color_pool_base,
            color_edge: s.color_pool_edge,
            color_glow: s.color_pool_glow,
            color_deep: s.color_pool_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        }
    }

    /// Lays a thread behind each needle, from the endpoints the projectile has just worked out,
    /// and draws them.
    fn sync_mist(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let count = Self::needle_count(s);
        let flight = Self::needle_flight(s, g);
        for i in 0..count {
            // Half the threads take their width to the other side of the axis, so they don't
            // all catch the light alike.
            let hand = if hash11(self.seed as f64 + i as f64 * 4.13) < 0.5 { -1.0 } else { 1.0 };
            self.mist.set_thread(i, Thread { launch: self.needles.point_at(i, 0.0), land: self.needles.land_point(i), delay: Self::needle_delay(s, g, i), flight, seed: hash11(self.seed as f64 + i as f64 * 9.7), hand });
        }

        let u = MistU {
            clock: c.age,
            path_curve: s.path_curve.max(0.05),
            life: (s.mist_life * g.lifetime).max(0.02),
            width: s.mist_width,
            spread: s.mist_spread,
            drift: s.mist_drift,
            wander: s.mist_wander * g.turbulence,
            wander_scale: s.mist_wander_scale * g.noise_frequency,
            wander_speed: s.mist_wander_speed * g.noise_speed,
            color_a: s.color_mist_a,
            color_b: s.color_mist_b,
            color_c: s.color_mist_c,
            color_d: s.color_mist_d,
            opacity: s.mist_opacity * fade * g.opacity,
            core: s.mist_core,
            falloff: s.mist_falloff,
            soft_fade: s.mist_soft_fade,
            shader_intensity: g.shader_intensity,
        };
        self.mist.commit(fx, count, &u);
    }

    /// The live settings into the needle material and the three particle systems.
    fn sync_look(&mut self, s: &Settings, fx: &mut Fx, fade: f32) {
        let g = fx.g;

        NeedleU {
            color_core: s.color_needle_core,
            color_edge: s.color_needle_edge,
            color_deep: s.color_needle_deep,
            glow: s.needle_glow * g.glow,
            opacity: s.needle_opacity * fade * g.opacity,
            rim: s.needle_rim.max(0.05),
            tip: s.needle_tip,
            global_glow: g.glow,
            shader_intensity: g.shader_intensity,
        }
        .set(fx.shapes.get_mut(self.needles.body()));

        let droplets = fx.particles.sys(self.droplets);
        droplets.set_gradient(s.color_droplet_a, s.color_droplet_b, s.color_droplet_c, Some(s.color_droplet_d));
        droplets.u.gravity = Vec3::new(0.0, s.droplet_gravity, 0.0);
        droplets.u.size_scale = s.droplet_size * g.particle_size * 7.0;
        droplets.u.life_scale = s.droplet_lifetime * 0.5 * g.particle_lifetime;
        droplets.u.speed_scale = g.particle_speed;
        droplets.u.opacity = g.opacity;
        droplets.u.turbulence = 0.2 * g.turbulence;

        let spray = fx.particles.sys(self.spray);
        spray.set_gradient(s.color_spray_a, s.color_spray_b, s.color_spray_c, Some(s.color_spray_d));
        spray.u.gravity = Vec3::new(0.0, s.spray_gravity, 0.0);
        spray.u.size_scale = s.spray_size * g.particle_size * 7.0;
        spray.u.life_scale = s.spray_lifetime * 0.5 * g.particle_lifetime;
        spray.u.speed_scale = g.particle_speed;
        spray.u.opacity = g.opacity;
        spray.u.stretch = s.spray_stretch;
        spray.u.turbulence = 0.25 * g.turbulence;

        let haze = fx.particles.sys(self.haze);
        haze.set_gradient(s.color_haze_a, s.color_haze_b, s.color_haze_c, Some(s.color_haze_d));
        haze.u.gravity = Vec3::new(0.0, s.haze_rise, 0.0);
        haze.u.size_scale = s.haze_size * g.particle_size;
        haze.u.life_scale = s.haze_lifetime * 0.5 * g.particle_lifetime;
        haze.u.speed_scale = s.haze_speed * g.particle_speed;
        haze.u.opacity = s.haze_opacity * g.opacity;
        haze.u.turbulence = 0.35 * g.turbulence;
    }

    /// One frame of the whole spell.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, fade: f32) {
        // The pools are anchored where the needles converge, not at the caster.
        self.centre = c.point_at(1.0);
        self.pulse = s.light_pulse;
        self.pulse_speed = s.light_pulse_speed;
        self.sync_look(s, fx, fade);

        let flight = Self::fill_flight(s, fx.g);
        self.needles.set_basis(c.origin, c.direction, c.side, c.length);
        self.needles.update(fx, c.age, &flight);
        self.live = self.needles.count();

        for k in 0..self.needles.arrival_count() {
            let index = self.needles.arrivals[k];
            self.needle_impact(s, c, fx, index);
        }

        self.sync_mist(s, c, fx, fade);
        let ground = self.fill_ground(s, c, fx.g, fade);
        self.floor.update(fx, &ground);
    }

    /// The burst at the caster's hand as the volley leaves.
    fn muzzle_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = Self::hand_point(s, c);

        fx.burst(BurstMode::Water, hand, BurstOptions { radius: s.muzzle_size * 0.25, end_radius: s.muzzle_size * g.explosion_intensity, life: 0.35, intensity: s.muzzle_intensity, opacity: 0.85, fresnel: 1.5, displace: 0.4, color_a: Some(s.color_muzzle_a), color_b: Some(s.color_muzzle_b), color_c: Some(s.color_muzzle_c), ..default() });

        let direction = (c.direction * 0.7).with_y(0.4).normalize();
        fx.emit(self.spray, (18.0 * g.particle_count).round() as usize, Emit { position: hand, radius: 0.14, direction: Some(direction), speed: s.spray_speed * 0.6, speed_variance: 0.8, spread: 0.7, size: 0.1, size_variance: 0.6, life: s.spray_lifetime, life_variance: 0.5, spin: 0.0, ..default() });

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
    }

    /// One needle has landed.
    fn needle_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, index: usize) {
        let g = fx.g;
        let pos = self.needles.land_point(index);

        // The pool, as fractions of the footprint.
        let yaw = Self::yaw(c);
        let (sin, cos) = yaw.sin_cos();
        let ox = pos.x - self.centre.x;
        let oz = pos.z - self.centre.z;
        let radius = s.field_radius.max(0.05);
        let strength = 0.6 + 0.4 * hash11(self.seed as f64 + index as f64 * 5.31);
        self.floor.mark((cos * ox - sin * oz) / radius, (sin * ox + cos * oz) / radius, fx.time, strength);

        // The splash.
        fx.burst(BurstMode::Water, pos, BurstOptions { radius: s.shell_size * 0.2, end_radius: s.shell_size * g.explosion_intensity, life: s.shell_life.max(0.05), intensity: s.shell_intensity, opacity: 0.8, fresnel: 1.6, displace: 0.5, squash: 0.85, color_a: Some(s.color_shell_a), color_b: Some(s.color_shell_b), color_c: Some(s.color_shell_c), ..default() });

        // Spray thrown back along the lance, droplets thrown up.
        let back = (c.direction * -0.75).with_y(0.5).normalize();
        let emit = Emit { position: pos, radius: 0.08, direction: Some(back), speed: s.spray_speed, speed_variance: 0.85, spread: 0.8, size: 0.12, size_variance: 0.7, life: s.spray_lifetime, life_variance: 0.55, spin: 0.0, ..default() };
        fx.emit(self.spray, (s.spray_burst * g.particle_count).round() as usize, emit);
        let emit = Emit { radius: 0.16, direction: Some(Vec3::Y), speed: s.droplet_speed, speed_variance: 0.8, spread: 0.95, size: 0.14, life: s.droplet_lifetime, ..emit };
        fx.emit(self.droplets, (s.droplet_burst * g.particle_count).round() as usize, emit);
        let emit = Emit { radius: 0.3, speed: s.haze_speed, spread: 1.0, size: 0.7, life: s.haze_lifetime, spin: 0.3, ..emit };
        fx.emit(self.haze, (s.haze_burst * g.particle_count).round() as usize, emit);

        // The room.
        c.position = pos;
        c.light_boost = (c.light_boost + s.light_punch * g.explosion_intensity).min(50.0);
        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);

        // The flash belongs to the last needle: the ripple builds and the flash ends it.
        let last = Self::needle_count(s).saturating_sub(1);
        if !self.closed && index >= last {
            self.closed = true;
            fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        }
    }
}

impl Ability for Hemolance {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // (Ordinary transparency, drawn after the mist.)
        let body = shape_desc::<NeedleU>("hemolance.needles", needle_mesh(), "abilities/blood/hemolance.wesl", include_str!("hemolance.wesl"), FxBlend::Blend, true);
        let needles = Projectile::new(fx, body, ProjectileOptions { capacity: MAX_NEEDLES, trail: false, render_order: 12.0, ..default() });

        let mist = MistThreads::new(fx);

        let floor = GroundField::new(fx, GroundOptions { mode: GroundMode::Pock, marks: FLOOR_MARKS, additive: false, depth_test: true, name: Some("hemolance.pools".into()), ..default() });

        let droplets = fx.particles.get("hemolance.droplets", ParticleOptions { capacity: 900, shape: ParticleShape::Soft, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(droplets).u;
        u.drag = 0.5;
        u.end_size = 0.7;
        u.size_in = 0.04;
        u.fade_in = 0.05;
        u.fade_out = 0.6;

        let spray = fx.particles.get("hemolance.spray", ParticleOptions { capacity: 1000, shape: ParticleShape::Streak, additive: false, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(spray).u;
        u.drag = 1.8;
        u.end_size = 0.25;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.4;

        // Hides what's behind it, so it can sit in front of the threads and soften them.
        let haze = fx.particles.get("hemolance.haze", ParticleOptions { capacity: 700, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(haze).u;
        u.drag = 2.1;
        u.end_size = 2.4;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.35;

        Hemolance { needles, mist, floor, droplets, spray, haze, seed: 0.0, closed: false, live: 0, centre: Vec3::ZERO, pulse: 0.0, pulse_speed: 1.0 }
    }

    fn instance_count(&self) -> usize {
        self.live + self.mist.count()
    }

    /// Long enough for the whole volley and half the mist's life, whatever `lifetime` says.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        let needed = Self::volley_duration(s, g) + s.mist_life.max(0.0) * 0.5;
        (s.lifetime.max(needed) * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// A heartbeat: a strong beat, a weaker one and a rest.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        use std::f32::consts::PI;
        let beat = c.age * self.pulse_speed.max(0.05);
        let wave = (beat * PI).sin().powi(2) * (0.65 + 0.35 * (beat * PI * 0.5).sin());
        1.0 - saturate(self.pulse) * (1.0 - wave)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.floor.clear_marks();
        self.floor.set_visible(fx, true);
        self.mist.reset(fx);
        self.closed = false;
        self.live = 0;

        self.seed = fx.rand() * 100.0;
        self.needles.roll(fx, Some(self.seed));

        self.sync(s, c, fx, 1.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        // The light rides the leading needle while any are flying, so the floor lights up ahead
        // of the volley.
        if self.live > 0 {
            c.position = self.needles.slot_position(0);
        }
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    // The front reaching the end of the line isn't an event here: each needle brings its own.
    fn on_impact(&mut self, _s: &Settings, _c: &mut CastCtx, _fx: &mut Fx) {}

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0 to 1 while the volley holds, then 1 to 2 while the mist lets go.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);
        if t <= 1.0 && self.live > 0 {
            c.position = self.needles.slot_position(0);
            fx.rumble(s.rumble * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.needles.reset(fx);
        self.mist.reset(fx);
        self.floor.clear_marks();
        self.floor.set_visible(fx, false);
        self.live = 0;
        self.closed = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Hemolance>("hemolance");
}
