//! Hourglass: a column of sand pours through a waist in the air onto a heap that grows on its own
//! angle of repose; the flow stalls, turns, and the sand runs back up, gravity inside the glass
//! turning with it (the reference's `HourglassAbility`).

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::hull_block;
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Hourglass as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::scene_hooks::{Hook, HookOwner, HookToken};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

/// The least the shaders' clock is taken as, when a travel is divided by it.
const CLOCK_FLOOR: f32 = 0.01;

/// The spell's beats this frame, each worked out from the live durations.
#[derive(Clone, Copy)]
struct Beats {
    /// 0..1 how far the glass has seated.
    seat: f32,
    /// 0..1 how much sand is on the heap.
    level: f32,
    /// 1 pouring down, -1 running back up, through 0 at the turn.
    flow: f32,
    /// Seconds of flow, signed: what the hulls' noise has travelled.
    travel: f32,
    /// 0..1 how stalled the flow is.
    turn: f32,
    fade: f32,
}

/// The lengths of the impact's three beats, seconds.
struct Windows {
    drain: f32,
    stall: f32,
    rise: f32,
    total: f32,
}

pub struct Hourglass {
    /// The falling column: a cone with its apex at the waist, opening upward.
    sand: VolumeHull,
    /// The heap: a cone with its apex at the top, opening downward.
    dune: VolumeHull,
    scour: GroundField,
    grains: ParticleId,
    dust: ParticleId,
    motes: ParticleId,
    grain_emitter: RateEmitter,
    dust_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    owner: HookOwner,
    /// Gravity while a cast has it.
    grav: Option<HookToken>,
    seed: f32,
    /// How long the travel took: the flow's clock carries on from it.
    travel_seconds: f32,
    warned: bool,
    turned: bool,
    /// Gravity's scale at the waist this frame.
    gravity: f32,
    b: Beats,
    /// The light's breath this frame.
    shimmer: f32,
}

impl Hourglass {
    fn windows(s: &Settings, g: &SpellbookSettings) -> Windows {
        let life = g.lifetime.max(0.05);
        let drain = s.drain_time.max(0.02) * life;
        let stall = s.stall_time.max(0.02) * life;
        let rise = s.rise_time.max(0.02) * life;
        Windows { drain, stall, rise, total: drain + stall + rise }
    }

    /// The beats at `t`: 0..1 through the impact, 1..2 through the fade.
    fn resolve_beats(&mut self, s: &Settings, c: &CastCtx, g: &SpellbookSettings, t: f32) {
        let w = Self::windows(s, g);
        let seat_sec = s.seat_time.max(0.02) * g.lifetime.max(0.05);
        let b = &mut self.b;

        if c.phase == CastPhase::Travel {
            // The glass on its way out: a little sand already running.
            b.seat = saturate(s.seed_fill) * ease::out_quad(c.u);
            b.level = 0.0;
            b.flow = 1.0;
            b.travel = c.age;
            b.turn = 0.0;
            b.fade = 1.0;
        } else {
            // Seconds since the glass seated.
            let sec = if t <= 1.0 { saturate(t) * w.total } else { w.total + (t - 1.0) * s.settle_time.max(0.05) };
            let after_stall = w.drain + w.stall;

            if sec <= w.drain {
                b.flow = 1.0;
                b.travel = sec;
                b.level = saturate(sec / w.drain);
            } else if sec <= after_stall {
                // The stall: the flow eases through zero, and its travel is that eased flow summed.
                let k = (sec - w.drain) / w.stall;
                b.flow = (PI * k).cos();
                b.travel = w.drain + (w.stall / PI) * (PI * k).sin();
                b.level = 1.0;
            } else {
                b.flow = -1.0;
                b.travel = w.drain - (sec - after_stall);
                b.level = saturate(1.0 - (sec - after_stall) / w.rise);
            }

            b.travel += self.travel_seconds;
            b.turn = 1.0 - b.flow.abs();
            b.seat = lerp(saturate(s.seed_fill), 1.0, ease::out_cubic(saturate(sec / seat_sec)));
            b.fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        }

        let breath = 0.5 - 0.5 * (c.age * s.light_tick_rate).cos();
        self.shimmer = 1.0 + s.light_swell * self.b.turn - s.light_flicker * breath;
    }

    /// Under the glass, on the floor: it rides the cast out, then stays at the target.
    fn floor_point(c: &CastCtx) -> Vec3 {
        c.point_at(if c.phase == CastPhase::Travel { c.u } else { 1.0 })
    }

    fn waist_y(&self, s: &Settings) -> f32 {
        s.waist_height * s.zone_radius * self.b.seat
    }

    /// The neck of the glass.
    fn waist_point(&self, s: &Settings, c: &CastCtx) -> Vec3 {
        Self::floor_point(c).with_y(self.waist_y(s))
    }

    /// The top of the heap.
    fn pile_apex(&self, s: &Settings, c: &CastCtx) -> Vec3 {
        Self::floor_point(c).with_y(self.pile_height(s))
    }

    fn pile_height(&self, s: &Settings) -> f32 {
        (self.waist_y(s) * s.pile_fill * saturate(self.b.level)).max(0.0)
    }

    /// The heap's foot, from its height and the sand's angle of repose.
    fn pile_radius(s: &Settings, height: f32) -> f32 {
        let slope = s.repose_angle.clamp(5.0, 85.0).to_radians().tan();
        (height / slope.max(0.05)).min(s.pile_max * s.zone_radius)
    }

    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let waist = self.waist_point(s, c);
        self.gravity = self.sync_gravity(s, fx, waist);
        self.sync_hulls(s, fx, waist);
        self.sync_scour(s, c, fx);
        self.sync_particles(s, fx, self.gravity);
        c.position = waist;
    }

    /// Writes the well of turned gravity around the glass, and reads back its scale at the waist.
    fn sync_gravity(&mut self, s: &Settings, fx: &mut Fx, waist: Vec3) -> f32 {
        let b = self.b;
        if let Some(grav) = self.grav {
            fx.hooks
                .gravity(grav)
                .at_point(waist)
                .well((s.gravity_radius * s.zone_radius).max(0.05), s.gravity_edge.clamp(0.01, 1.0))
                .scale(b.flow * s.gravity_inside, s.gravity_outside)
                .blend(saturate(b.seat) * saturate(b.fade));
        }
        fx.hooks.apply();
        fx.hooks.gravity_at(waist, fx.floor)
    }

    /// The two cones. Their sizes are divided by what the medium's margin keeps empty, so the
    /// settings mean the size of the sand and not of the hull around it.
    fn sync_hulls(&mut self, s: &Settings, fx: &mut Fx, waist: Vec3) {
        let g = fx.g;
        let b = self.b;
        let radius = s.zone_radius;

        // The falling column: a cone that empties by shrinking.
        let open = lerp(1.0, saturate(s.bulb_empty), saturate(b.level));
        let bulb_r = (s.bulb_radius * radius * b.seat * open).max(1e-3);
        let bulb_l = (s.bulb_height * radius * b.seat * open).max(1e-3);
        let k_sand = s.hull_slack.max(1.0) / (1.0 - s.sand_margin).max(0.2);
        self.sand.place(waist, None).set_size(bulb_r * k_sand, bulb_r * k_sand, bulb_l * k_sand).set_fade(fx, b.fade * saturate(b.seat)).sync(fx, &hull_block!(s, sand));

        // The heap: a cone that grows on its own angle of repose.
        let pile_h = self.pile_height(s);
        let pile_r = Self::pile_radius(s, pile_h);
        let k_dune = s.hull_slack.max(1.0) / (1.0 - s.dune_margin).max(0.2);
        let apex = Vec3::new(waist.x, pile_h.max(1e-3), waist.z);
        self.dune
            .place(apex, None)
            .set_size(pile_r.max(1e-3) * k_dune, pile_r.max(1e-3) * k_dune, pile_h.max(1e-3) * k_dune)
            .set_fade(fx, b.fade * saturate(b.level * 8.0))
            .sync(fx, &hull_block!(s, dune));

        // The advection, as a displacement: the shader multiplies these by its clock, so the
        // noise has moved by the flow's signed travel, and runs back when the flow turns.
        let clock = fx.time.max(CLOCK_FLOOR);
        let carry = (b.travel * g.noise_speed) / clock;
        self.sand.u.jet = -s.stream_jet * carry;
        self.sand.u.rise = -s.stream_fall * carry;
        self.sand.write(fx);
        self.dune.u.jet = s.settle_jet * carry;
        self.dune.u.rise = -s.settle_fall * carry;
        self.dune.write(fx);
    }

    /// The floor the sand has scoured.
    fn sync_scour(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let b = self.b;

        self.scour.update(
            fx,
            &GroundParams {
                centre: Some(Self::floor_point(c)),
                yaw: 0.0,
                height: s.scour_height,
                radius: (s.scour_spread * s.zone_radius).max(0.1),

                grow: ease::out_cubic(saturate(b.seat)),
                recede: ease::in_quad(saturate(1.0 - b.fade)),
                fade: b.fade,
                seed: self.seed,

                edge: s.scour_edge,
                ragged: s.scour_ragged,
                ragged_scale: s.scour_ragged_scale,
                warp: s.scour_warp,

                relief: s.scour_relief,
                normal_step: s.scour_normal_step,
                ambient: s.scour_ambient,
                wrap: s.scour_wrap,
                specular: s.scour_specular,
                gloss: s.scour_gloss,
                parallax: s.scour_parallax,

                depth: s.scour_depth,
                lift: s.scour_lift,
                arms: s.scour_arms,
                swirl: s.scour_swirl,
                sharp: s.scour_sharp,
                detail: s.scour_detail,
                speed: s.scour_turn,

                additive: false,
                emissive: s.scour_emissive * lerp(1.0, s.scour_turn_glow, saturate(b.turn)),
                opacity: s.scour_opacity,
                depth_fade: s.scour_depth_fade,
                color_base: s.color_scour_base,
                color_edge: s.color_scour_edge,
                color_glow: s.color_scour_glow,
                color_deep: s.color_scour_deep,

                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );
    }

    /// `gravity`: the scale at the waist, so the grains fall the way the glass says.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx, gravity: f32) {
        let g = fx.g;

        let grains = fx.particles.sys(self.grains);
        grains.set_gradient(s.color_grain_a, s.color_grain_b, s.color_grain_c, Some(s.color_grain_d));
        grains.u.gravity = Vec3::new(0.0, s.grain_gravity * gravity, 0.0);
        grains.u.size_scale = s.grain_size * g.particle_size * 7.0;
        grains.u.life_scale = s.grain_lifetime * 0.5 * g.particle_lifetime;
        grains.u.speed_scale = g.particle_speed;
        grains.u.opacity = g.opacity;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise * gravity, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise * gravity, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.mote_glow * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;
    }

    /// The puff at the hand as the glass is thrown.
    fn cast_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = (c.origin + c.direction * s.hand_forward).with_y(s.hand_height);

        fx.burst(
            BurstMode::Earth,
            hand,
            BurstOptions {
                radius: s.seat_burst_size * 0.3,
                end_radius: s.seat_burst_size * 0.6 * g.explosion_intensity,
                life: 0.3,
                intensity: s.seat_burst_intensity * 0.7,
                opacity: 0.75,
                fresnel: 1.8,
                displace: 0.4,
                color_a: Some(s.color_seat_a),
                color_b: Some(s.color_seat_b),
                color_c: Some(s.color_seat_c),
                ..default()
            },
        );
        c.light_boost = s.light_intensity * 0.3 * g.explosion_intensity;
    }

    /// Grains through the neck, dust where they land and motes around the glass. `gravity`
    /// decides which way is down: the grains leave the waist while it's positive and the heap
    /// once it has turned.
    fn glass_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32, gravity: f32) {
        let g = fx.g;
        let b = self.b;
        let rate = b.flow.abs() * scale;
        let falling = gravity >= 0.0;

        let waist = self.waist_point(s, c);
        let apex = self.pile_apex(s, c);
        let (source, sink) = if falling { (waist, apex) } else { (apex, waist) };

        let grain_count = (self.grain_emitter.tick(dt, s.grain_rate * rate, g) as f32 * g.particle_count).round() as usize;
        if grain_count > 0 {
            fx.emit(
                self.grains,
                grain_count,
                Emit {
                    position: source,
                    radius: s.neck_radius,
                    direction: Some(if falling { Vec3::NEG_Y } else { Vec3::Y }),
                    speed: s.grain_speed,
                    speed_variance: 0.7,
                    spread: s.grain_spread,
                    size: 0.1,
                    size_variance: 0.7,
                    life: s.grain_lifetime,
                    life_variance: 0.4,
                    spin: s.grain_spin,
                    ..default()
                },
            );
        }

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * rate, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            fx.emit(
                self.dust,
                dust_count,
                Emit { position: sink, radius: s.dust_spread, direction: Some(Vec3::Y), speed: s.dust_speed, speed_variance: 0.7, spread: 0.95, size: 0.7, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.35, spin: 0.35, ..default() },
            );
        }

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            // On a shell around the bulb, anywhere up its height.
            let bearing = fx.rand() * TAU;
            let shell = s.bulb_radius * s.zone_radius * s.mote_shell * fx.rand_range(0.55, 1.1);
            let y = fx.rand_range(0.1, (waist.y + s.bulb_height * s.zone_radius).max(0.2));
            let position = Vec3::new(waist.x + bearing.cos() * shell, y, waist.z + bearing.sin() * shell);
            fx.emit(
                self.motes,
                mote_count,
                Emit { position, radius: 0.25, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.8, spread: 1.0, size: 0.1, size_variance: 0.7, life: s.mote_lifetime, life_variance: 0.45, spin: 0.0, ..default() },
            );
        }
    }

    /// The flow has all but stopped: a thin shell and a ring say it's about to turn.
    fn warn_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        fx.burst(
            BurstMode::Air,
            self.waist_point(s, c),
            BurstOptions {
                radius: s.warn_burst_size * 0.15,
                end_radius: s.warn_burst_size * g.explosion_intensity,
                life: 0.75,
                intensity: s.warn_burst_intensity,
                opacity: 0.7,
                fresnel: 2.4,
                displace: 0.25,
                color_a: Some(s.color_warn_a),
                color_b: Some(s.color_warn_b),
                color_c: Some(s.color_warn_c),
                ..default()
            },
        );

        fx.decal(
            DecalType::Shockwave,
            Self::floor_point(c),
            DecalOptions { radius: s.warn_ring_radius * g.explosion_intensity, life: 0.9, width: 0.04, intensity: s.warn_ring_intensity, color_a: Some(s.color_ring_a), color_b: Some(s.color_ring_b), ..default() },
        );

        fx.flash(s.color_warn_flash, s.warn_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;
    }

    /// The turn: the heap throws its sand back up.
    fn turn_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        fx.burst(
            BurstMode::Earth,
            self.waist_point(s, c),
            BurstOptions {
                radius: s.turn_burst_size * 0.2,
                end_radius: s.turn_burst_size * g.explosion_intensity,
                life: 0.85,
                intensity: s.turn_burst_intensity,
                opacity: 0.9,
                fresnel: 1.6,
                displace: 0.55,
                squash: 0.85,
                color_a: Some(s.color_turn_a),
                color_b: Some(s.color_turn_b),
                color_c: Some(s.color_turn_c),
                ..default()
            },
        );

        let apex = self.pile_apex(s, c);
        fx.emit(
            self.grains,
            (s.grain_burst * g.particle_count).round() as usize,
            Emit {
                position: apex.with_y((apex.y * 0.4).max(0.05)),
                radius: (Self::pile_radius(s, self.pile_height(s)) * 0.9).max(0.2),
                direction: Some(Vec3::Y),
                speed: s.grain_speed * 2.2,
                speed_variance: 0.8,
                spread: 0.85,
                size: 0.12,
                size_variance: 0.75,
                life: s.grain_lifetime * 1.6,
                life_variance: 0.5,
                spin: s.grain_spin * 1.4,
                ..default()
            },
        );

        fx.decal(
            DecalType::Shockwave,
            Self::floor_point(c),
            DecalOptions { radius: s.turn_ring_radius * g.explosion_intensity, life: 0.7, width: 0.05, intensity: s.turn_ring_intensity, color_a: Some(s.color_ring_a), color_b: Some(s.color_ring_b), ..default() },
        );

        fx.shake(s.turn_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_turn_flash, s.turn_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }
}

impl Ability for Hourglass {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The falling column. A cone's apex is its anchor and it opens along its own +z: turned
        // to open upward, the apex is the waist.
        let mut sand = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Cone, medium: Medium::Sand, max_steps: 40, render_order: 12.0, ..default() });
        sand.rotation = Quat::from_rotation_arc(Vec3::Z, Vec3::Y);

        // The heap: the same cone turned to open downward, its apex the top of the pile.
        let mut dune = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Cone, medium: Medium::Sand, max_steps: 32, render_order: 11.0, ..default() });
        dune.rotation = Quat::from_rotation_arc(Vec3::Z, Vec3::NEG_Y);

        let mut scour = GroundField::new(fx, GroundOptions { mode: GroundMode::Scour, additive: false, name: Some("Hourglass:scour".into()), ..default() });
        scour.set_visible(fx, false);

        // Grains through the neck.
        let grains = fx.particles.get("hourglass.grains", ParticleOptions { capacity: 2400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(grains).u;
        u.drag = 0.35;
        u.end_size = 0.7;
        u.size_in = 0.04;
        u.fade_in = 0.05;
        u.fade_out = 0.5;

        // Dust where they land.
        let dust = fx.particles.get("hourglass.dust", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 0.9, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 1.9;
        u.end_size = 2.4;
        u.size_in = 0.14;
        u.fade_in = 0.18;
        u.fade_out = 0.32;

        // Motes hanging around the glass.
        let motes = fx.particles.get("hourglass.motes", ParticleOptions { capacity: 1600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.5;
        u.end_size = 0.2;
        u.size_in = 0.08;
        u.fade_in = 0.12;
        u.fade_out = 0.42;

        Hourglass {
            sand,
            dune,
            scour,
            grains,
            dust,
            motes,
            grain_emitter: RateEmitter::default(),
            dust_emitter: RateEmitter::default(),
            mote_emitter: RateEmitter::default(),
            owner: fx.hooks.owner(),
            grav: None,
            seed: 0.0,
            travel_seconds: 0.0,
            warned: false,
            turned: false,
            gravity: 1.0,
            b: Beats { seat: 0.0, level: 0.0, flow: 1.0, travel: 0.0, turn: 0.0, fade: 1.0 },
            shimmer: 1.0,
        }
    }

    /// The drain, the stall and the rise.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        Self::windows(s, g).total
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.settle_time.max(0.05)
    }

    fn instance_count(&self) -> usize {
        0
    }

    /// A slow tick, swelling at the turn.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        self.shimmer
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.grain_emitter.reset();
        self.dust_emitter.reset();
        self.mote_emitter.reset();

        self.warned = false;
        self.turned = false;
        self.travel_seconds = 0.0;
        self.seed = fx.rand() * 100.0;

        // Gravity, borrowed: given back however the cast ends.
        self.grav = Some(fx.hooks.acquire(Hook::Gravity, self.owner, fx.floor));
        let owner = self.owner;
        c.borrow(move |fx| {
            fx.hooks.reclaim(owner);
        });

        self.scour.set_visible(fx, true);
        self.scour.clear_marks();

        self.resolve_beats(s, c, fx.g, 0.0);
        self.sync(s, c, fx);
        self.cast_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.resolve_beats(s, c, fx.g, 0.0);
        self.sync(s, c, fx);
        self.glass_fx(s, c, fx, dt, saturate(self.b.seat), self.gravity);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        self.travel_seconds = c.age;
        self.resolve_beats(s, c, g, 0.0);

        // The glass seats.
        fx.burst(
            BurstMode::Earth,
            self.waist_point(s, c),
            BurstOptions {
                radius: s.seat_burst_size * 0.25,
                end_radius: s.seat_burst_size * g.explosion_intensity,
                life: 0.5,
                intensity: s.seat_burst_intensity,
                opacity: 0.85,
                fresnel: 1.7,
                displace: 0.45,
                squash: 0.8,
                color_a: Some(s.color_seat_a),
                color_b: Some(s.color_seat_b),
                color_c: Some(s.color_seat_c),
                ..default()
            },
        );

        fx.decal(
            DecalType::DustRing,
            Self::floor_point(c),
            DecalOptions { radius: s.scour_spread * s.zone_radius * g.explosion_intensity, life: 1.1, intensity: 0.9, color_a: Some(s.color_scour_base), color_b: Some(s.color_scour_edge), ..default() },
        );

        fx.shake(s.seat_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.resolve_beats(s, c, fx.g, t);
        let b = self.b;

        if !self.warned && b.turn >= saturate(s.warn_at) {
            self.warned = true;
            self.warn_fx(s, c, fx);
        }
        if !self.turned && b.flow < 0.0 {
            self.turned = true;
            self.turn_fx(s, c, fx);
        }

        self.sync(s, c, fx);
        self.glass_fx(s, c, fx, dt, if t <= 1.0 { 1.0 } else { b.fade }, self.gravity);

        if t <= 1.0 {
            fx.rumble(s.rumble * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        fx.hooks.reclaim(self.owner);
        self.grav = None;
        self.warned = false;
        self.turned = false;
        self.travel_seconds = 0.0;
        self.sand.set_fade(fx, 0.0);
        self.dune.set_fade(fx, 0.0);
        self.scour.set_visible(fx, false);
        self.scour.clear_marks();
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Hourglass>("hourglass");
}
