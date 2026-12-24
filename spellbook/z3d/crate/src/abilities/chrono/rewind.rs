//! Rewind: a gouge torn down the line with rubble thrown out of it, and then untorn (the
//! reference's `RewindAbility`). Nothing here is written twice: the rut, the rubble and the dust
//! are each worked out from a clock, and all three are given the same one, which runs forward,
//! holds, and then runs back. The cast keeps a seed, the instant it started and seven gates.
//!
//! What doesn't run backwards: the emitters (they only emit while the clock goes forward), and
//! the shell, flash and shake at the turn, which say which way time is about to go.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Rewind as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::shatter_field::{ShatterField, ShatterLayout, ShatterLook, ShatterOptions, ShatterParams};
use crate::vfx::time_control::{ReverseParams, RewindGate, TimeRegion, TimeRegionParams, reverse_rate, reverse_time};

/// Places along the line where the floor gives way: `breakGap` sets how far apart in time they
/// go, so a cast can use from one to all six.
const BREAK_STATIONS: usize = 6;
/// Fragment shapes: a wedge and a block.
const SHARD_VARIANTS: usize = 2;
/// The most rubble in the air: six stations of about 13 fragments, with room to spare.
const SHARD_CAPACITY: usize = 128;

/// The reference's `hash11`, in its own precision (so the rubble has the reference's shapes).
fn hash11(n: f64) -> f64 {
    let s = (n * 127.1).sin() * 43_758.545_312_3;
    s - s.floor()
}

/// One lump of floor, unit size: two rings between a bottom and a top point, the cheapest closed
/// solid that still has a silhouette. Chunky rather than a flat flake, which reads as glass.
fn rubble_mesh(variant: usize) -> Mesh {
    let v = variant as f64;
    let sides = 5 + variant * 2;
    let rings = 2;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(sides * rings + 2);
    let mut indices: Vec<u32> = Vec::new();

    for r in 0..rings {
        let rf = r as f64;
        let across = (rf + 1.0) / (rings as f64 + 1.0);
        let y = (across - 0.5) * (0.7 + 0.5 * hash11(v * 3.1 + rf * 7.7));
        for i in 0..sides {
            let angle = (i as f64 / sides as f64) * std::f64::consts::TAU + rf * 0.4 + v * 1.13;
            let radius = 0.32 + 0.5 * hash11(i as f64 * 5.19 + rf * 11.7 + v * 2.3);
            positions.push([(angle.cos() * radius) as f32, y as f32, (angle.sin() * radius) as f32]);
        }
    }
    let bottom = (sides * rings) as u32;
    let top = bottom + 1;
    positions.push([0.0, (-0.55 - 0.2 * hash11(v * 9.7)) as f32, 0.0]);
    positions.push([0.0, (0.5 + 0.25 * hash11(v * 13.3)) as f32, 0.0]);

    let n = sides as u32;
    for i in 0..n {
        let j = (i + 1) % n;
        indices.extend_from_slice(&[bottom, j, i]);
        indices.extend_from_slice(&[i, j, n + j]);
        indices.extend_from_slice(&[i, n + j, n + i]);
        indices.extend_from_slice(&[n + i, n + j, top]);
    }

    // (The field gives it normals.)
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

pub struct Rewind {
    /// The gouge.
    rut: GroundField,
    /// What comes out of it.
    shards: ShatterField,
    /// The dust off the head of the gouge: it's what visibly gathers when the clock turns.
    dust: ParticleId,
    /// Chips flicked out of the trough.
    grit: ParticleId,
    dust_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    /// The bent time around the line, when the shared field had room.
    region: Option<TimeRegion>,
    /// One crossing latch a station: each holds only which side of its mark the clock is on, so
    /// where the marks are stays a live setting.
    gates: [RewindGate; BREAK_STATIONS],
    /// The turn itself, watched the same way.
    turn_gate: RewindGate,
    /// Rolled per cast, so two gouges don't tear alike.
    seed: f32,
    /// The instant the cast started, on the game's clock.
    spawn_clock: f32,
    /// Live fragments.
    live: usize,
    /// The cast's length and the beat as of the last frame, for the phase lengths and the light.
    length: f32,
    beat: ReverseParams,
    light_sag: f32,
}

impl Rewind {
    /// Seconds of the cast's age at which the clock stops going forward.
    fn turn_at(s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.turn_at * g.lifetime).max(0.05)
    }

    /// Seconds it's held there.
    fn hold_span(s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.hold_time * g.lifetime).max(0.0)
    }

    /// Seconds the way back takes: the clock has `turnAt * forwardRate - reachBack` seconds to
    /// give back and gives them at `backRate`, so this is when it comes to rest on its floor.
    fn rewind_span(s: &Settings, g: &SpellbookSettings) -> f32 {
        let peak = Self::turn_at(s, g) * s.forward_rate;
        (peak - s.reach_back).max(0.0) / s.back_rate.max(0.05)
    }

    /// The beat from the live settings (kept for the phase lengths and the light).
    fn fill_beat(&mut self, s: &Settings, g: &SpellbookSettings) -> ReverseParams {
        self.beat = ReverseParams { rate: s.forward_rate, turn_at: Self::turn_at(s, g), hold: Self::hold_span(s, g), back: s.back_rate, floor: s.reach_back };
        self.light_sag = s.light_sag;
        self.beat
    }

    /// The bent clock, in seconds of the cast's age. It can go negative.
    fn bent_age(&mut self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        reverse_time(c.age, &self.fill_beat(s, g))
    }

    /// How far the head of the gouge has got, 0..1. While the front still travels the tear can't
    /// outrun it; after that the clock has the head to itself, forwards and back.
    fn head(s: &Settings, c: &CastCtx, bent: f32) -> f32 {
        let drawn = saturate(bent / s.rut_time.max(0.02));
        if c.phase == CastPhase::Travel { drawn.min(c.u) } else { drawn }
    }

    /// The live settings and the bent clock, into the region, the rut and the rubble.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, bent: f32) {
        self.length = c.length;
        self.sync_region(s, c, fx);
        self.sync_rut(s, c, fx, bent);
        self.sync_shard_look(s, fx);
        let flight = Self::shard_flight(s, c, fx.g);
        self.live = self.shards.update(fx, bent, &flight);
        self.sync_particles(s, fx);

        // The light rides the head of the gouge, on the way home too.
        c.position = c.point_at(Self::head(s, c, bent)).with_y(0.5);
    }

    /// The region everybody else's effects follow. Its rate is `reverseTime(age) / age`, not
    /// `reverseRate(age)`: a region is a straight line about the instant it locked, not a speed,
    /// and with that instant the cast's start this makes its inside the same bent clock.
    fn sync_region(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        if self.region.is_none() {
            return;
        }
        let beat = self.fill_beat(s, fx.g);
        let centre = c.point_at(saturate(s.field_along)).with_y(s.field_height);
        let age = c.age;
        // Under a frame's worth of age the quotient is 0/0; the answer there is the forward rate.
        let rate = if age > 1e-4 { reverse_time(age, &beat) / age } else { s.forward_rate };
        if let Some(region) = &mut self.region {
            region.place(centre);
            region.sync(fx, &TimeRegionParams { radius: s.field_radius.max(0.05), core: saturate(s.field_core), strength: saturate(s.field_strength), rate });
        }
    }

    /// The gouge. Its whole beat is `progress`, and `progress` is the clock.
    fn sync_rut(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, bent: f32) {
        let g = fx.g;
        let head = Self::head(s, c, bent);

        let p = GroundParams {
            centre: Some(c.origin),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.rut_height,
            // For a rut the radius only sizes the quad; the track's own width is `width`.
            radius: (s.rut_width * 3.0).max(0.2),
            length: c.length.max(0.5),
            progress: head,
            grow: 1.0,
            recede: 0.0,
            inscribe: 1.0,
            ignite: 0.0,
            // The track doesn't dim as it closes: it shortens, and then the last of it goes.
            fade: if head > 0.001 { 1.0 } else { 0.0 },
            seed: self.seed,

            edge: s.rut_edge,
            ragged: s.rut_ragged,
            ragged_scale: s.rut_ragged_scale,
            warp: s.rut_warp,

            relief: s.rut_relief,
            normal_step: s.rut_normal_step,
            ambient: s.rut_ambient,
            wrap: s.rut_wrap,
            specular: s.rut_specular,
            gloss: s.rut_gloss,
            parallax: s.rut_parallax,

            width: s.rut_width,
            depth: s.rut_depth,
            sharp: s.rut_sharp,
            cell: s.rut_chatter.max(0.05),
            detail: s.rut_chatter_depth,
            lift: s.rut_spoil,
            thickness: s.rut_spoil_width,
            seam: 0.05,
            swirl: s.rut_drift,
            speed: 1.0,
            flow: 0.0,
            wind_angle: 0.0,

            additive: false,
            emissive: s.rut_emissive,
            opacity: s.rut_opacity,
            depth_fade: s.rut_depth_fade,
            color_base: s.color_rut_base,
            color_edge: s.color_rut_edge,
            color_glow: s.color_rut_churn,
            color_deep: s.color_rut_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.rut.update(fx, &p);
    }

    /// The rubble's colours and shading.
    fn sync_shard_look(&mut self, s: &Settings, fx: &Fx) {
        let g = fx.g;
        self.shards.sync(&ShatterLook {
            color_a: Some(s.color_shard_a),
            color_b: Some(s.color_shard_b),
            color_edge: Some(s.color_shard_edge),
            color_scene: Some(s.color_shard_scene),
            opacity: s.shard_opacity * g.opacity,
            glow: s.shard_glow * g.glow,
            rim: s.shard_rim * g.fresnel,
            rim_power: s.shard_rim_power,
            shade: s.shard_shade,
            ambient: s.shard_ambient,
            fade_start: s.shard_fade_start,
            soft: s.shard_soft,
            scene_mix: s.shard_scene_mix,
            refract: s.shard_refract,
            saturation: s.shard_saturation,
        });
    }

    /// The rubble's line and flight.
    fn shard_flight(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> ShatterParams {
        ShatterParams {
            layout: ShatterLayout::Line,
            origin: Some(c.origin),
            direction: Some(c.direction),
            side: Some(c.side),
            length: c.length,
            width: s.rut_width.max(0.05),
            centre: None,
            radius: s.rut_width.max(0.05),

            spawn_radius: s.shard_scatter,
            spawn_height: s.shard_height,

            speed: s.shard_speed,
            speed_jitter: s.shard_speed_jitter,
            spread: s.shard_spread,
            up_bias: s.shard_up,
            inherit: None,
            inherit_scale: 1.0,

            gravity: s.shard_gravity,
            drag: s.shard_drag,

            size: s.shard_size * g.particle_size,
            size_jitter: s.shard_size_jitter,
            shrink: s.shard_shrink,
            shrink_power: s.shard_shrink_power,
            spin: s.shard_spin,
            spin_jitter: s.shard_spin_jitter,

            lifetime: s.shard_life.max(0.05),
            floor: s.shard_floor,
            floor_spin: s.shard_floor_spin,
            randomness: g.randomness,
        }
    }

    /// Both particle systems, coloured and scaled again every frame.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_life * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = s.grit_life * 0.5 * g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;
    }

    /// The front leaving the caster.
    fn cast_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.3 * g.explosion_intensity;
    }

    /// Dust and grit off the head of the gouge. The caller only asks while the clock goes forward.
    fn wake_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, head: f32) {
        let g = fx.g;

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            let mut position = c.point_at((head - fx.rand() * 0.12).max(0.0));
            position.x += c.side.x * fx.rand_range(-s.rut_width, s.rut_width);
            position.z += c.side.z * fx.rand_range(-s.rut_width, s.rut_width);
            position.y = 0.15;

            let direction = (c.direction * 0.35).with_y(1.0).normalize();
            fx.emit(self.dust, dust_count, Emit { position, radius: s.rut_width * 0.8, direction: Some(direction), speed: s.dust_speed, speed_variance: 0.75, spread: s.dust_spread, size: 0.7, size_variance: 0.5, life: s.dust_life, life_variance: 0.4, spin: 0.35, ..default() });
        }

        let grit_count = (self.grit_emitter.tick(dt, s.grit_rate, g) as f32 * g.particle_count).round() as usize;
        if grit_count > 0 {
            let position = c.point_at((head - fx.rand() * 0.08).max(0.0)).with_y(0.08);

            let direction = (c.direction * 0.45).with_y(1.0).normalize();
            fx.emit(self.grit, grit_count, Emit { position, radius: s.rut_width * 0.9, direction: Some(direction), speed: s.grit_speed, speed_variance: 0.7, spread: s.grit_spread, size: 0.1, size_variance: 0.7, life: s.grit_life, life_variance: 0.45, spin: 9.0, ..default() });
        }
    }

    /// Polls the six stations against the bent clock. A forward crossing throws a handful of
    /// fragments. A backward crossing does nothing: the fragments thrown there have flown
    /// themselves back into the floor by the time the clock reaches the mark. The gate is still
    /// polled, so it arms again.
    fn poll_stations(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, bent: f32) {
        let count = (s.break_shards * fx.g.particle_count).round().max(0.0) as usize;

        for i in 0..BREAK_STATIONS {
            let mark = s.break_at + i as f32 * s.break_gap;
            if self.gates[i].poll(bent, mark) <= 0 {
                continue;
            }
            // Where the head was when this station gave way: the rubble comes out of the trough.
            let along = Self::head(s, c, mark);
            let lateral = fx.rand_range(-0.7, 0.7);
            self.shards.burst(fx, bent, count, along, lateral);
        }
    }

    /// The turn: the one beat in the cast that only runs one way.
    fn turn_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = c.point_at(saturate(s.field_along)).with_y(s.field_height);

        fx.burst(BurstMode::Air, position, BurstOptions { radius: s.turn_burst_size * 0.2, end_radius: s.turn_burst_size * g.explosion_intensity, life: 0.5, intensity: s.turn_burst_intensity, opacity: 0.75, fresnel: 2.4, displace: 0.3, squash: 0.85, color_a: Some(s.color_turn_a), color_b: Some(s.color_turn_b), color_c: Some(s.color_turn_c), ..default() });

        fx.shake(s.turn_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_turn_flash, s.turn_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.7 * g.explosion_intensity;
    }
}

impl Ability for Rewind {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let mut rut = GroundField::new(fx, GroundOptions { mode: GroundMode::Rut, additive: false, render_order: Some(3.0), name: Some("rewind.rut".into()), ..default() });
        rut.set_visible(fx, false);

        let shards = ShatterField::new(fx, rubble_mesh, ShatterOptions { variants: SHARD_VARIANTS, capacity: SHARD_CAPACITY, additive: false, depth_write: true, render_order: 5.0, name: Some("rewind.shards".into()), ..default() });

        // Not additive, so it really hides what's behind it.
        let dust = fx.particles.get("rewind.dust", ParticleOptions { capacity: 2000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 1.9;
        u.end_size = 3.0;
        u.size_in = 0.12;
        u.fade_in = 0.14;
        u.fade_out = 0.34;

        // Lit rather than additive: rock.
        let grit = fx.particles.get("rewind.grit", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.35;
        u.end_size = 0.8;
        u.fade_out = 0.65;

        Rewind {
            rut,
            shards,
            dust,
            grit,
            dust_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            region: None,
            gates: [RewindGate::new(); BREAK_STATIONS],
            turn_gate: RewindGate::new(),
            seed: 0.0,
            spawn_clock: 0.0,
            live: 0,
            length: 0.0,
            beat: ReverseParams::default(),
            light_sag: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.live + 1
    }

    /// The impact carries what's left of the forward leg after the front has landed, plus the
    /// hold. `turnAt` is an age, so the travel time comes out of it.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        let travel = self.length / (s.speed * g.speed).max(1e-3);
        (Self::turn_at(s, g) + Self::hold_span(s, g) - travel).max(0.05)
    }

    /// The fade is the way back plus the settle after it.
    fn fade_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (Self::rewind_span(s, g) + s.settle_time).max(0.05)
    }

    /// The light dips once the clock has turned over: a step, because the turn is a beat.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        if reverse_rate(c.age, &self.beat) < 0.0 { 1.0 - saturate(self.light_sag) } else { 1.0 }
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.grit_emitter.reset();
        self.shards.clear(fx);
        self.rut.clear_marks();
        self.rut.set_visible(fx, true);

        self.seed = fx.rand() * 100.0;
        self.spawn_clock = fx.time;
        self.live = 0;
        for gate in &mut self.gates {
            gate.reset();
        }
        self.turn_gate.reset();

        // Locked at the cast, so the region's clock minus its hold is the cast's own age.
        self.region = TimeRegion::acquire_at(c, fx, self.spawn_clock);
        if let Some(region) = &mut self.region {
            region.lock(self.spawn_clock);
        }

        self.sync(s, c, fx, 0.0);
        self.cast_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let bent = self.bent_age(s, c, fx.g);
        self.poll_stations(s, c, fx, bent);
        self.sync(s, c, fx, bent);
        self.wake_fx(s, c, fx, dt, Self::head(s, c, bent));
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    // The front reaching the end of the line isn't a beat here: the turn is, and it's an instant
    // on the clock, watched in `on_fade`.
    fn on_impact(&mut self, _s: &Settings, _c: &mut CastCtx, _fx: &mut Fx) {}

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        let g = fx.g;
        let bent = self.bent_age(s, c, g);
        let rate = reverse_rate(c.age, &self.beat);

        // The turn, watched as a crossing of the peak: on the way up the clock crosses it forward
        // and nothing happens; a moment later it crosses back, and that frame the shell goes off.
        if self.turn_gate.poll(bent, Self::turn_at(s, g) * s.forward_rate) < 0 {
            self.turn_fx(s, c, fx);
        }

        self.poll_stations(s, c, fx, bent);
        self.sync(s, c, fx, bent);

        // Emission only while the clock goes forward.
        if rate > 0.0 {
            self.wake_fx(s, c, fx, dt, Self::head(s, c, bent));
        }

        if rate > 0.0 {
            fx.rumble(s.rumble * g.camera_shake, dt);
        } else if rate < 0.0 {
            // A finer rumble on the way home: the floor closing isn't the floor opening.
            fx.rumble(s.rumble * 0.45 * g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        if let Some(region) = self.region.take() {
            region.release(fx);
        }
        self.shards.clear(fx);
        self.rut.clear_marks();
        self.rut.set_visible(fx, false);
        for gate in &mut self.gates {
            gate.reset();
        }
        self.turn_gate.reset();
        self.live = 0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Rewind>("rewind");
}
