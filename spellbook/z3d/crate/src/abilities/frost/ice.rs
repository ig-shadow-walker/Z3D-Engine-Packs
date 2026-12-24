//! Frost Lance: a fracture front races away from the caster and a field of crystal spikes tears
//! out of the floor behind it, ankle-high at the caster and a wall of blades at the far end,
//! with a last cluster thrown up around the impact. Rime spreads on the ground, fog rolls off
//! the base and glitter drifts up out of the wreckage (the reference's `IceAbility`).
//!
//! A spike's record holds only what the dice decided (fractions and jitters) and the moment it
//! erupted. Every metre, radian and second comes from the settings each frame, so a field that
//! is already standing follows them.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::geometry::{CrystalOptions, Solid, crystal};
use crate::materials::ice::{IceCrystal, ice_mesh, ice_shape, ice_uniforms};
use crate::math::{ease, lerp, saturate, smoothstep};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry};
use crate::settings::{Ice as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;

/// The most crystals a cast.
const MAX_SPIKES: usize = 288;
/// Distinct crystal shapes in the field: their facets differ, not just their proportions.
const VARIANTS: usize = 3;

#[derive(Clone, Copy, Default)]
struct Record {
    /// 0..1 down the cast's line.
    along: f32,
    /// -1..1 across the band, before clumping.
    lateral: f32,
    /// -1..1 more sideways jitter.
    scatter: f32,
    /// The impact cluster's bearing and distance (0..1).
    angle: f32,
    radial: f32,
    /// Held back for the cluster at the far end.
    impact: bool,
    /// Demoted to ankle-height wreckage.
    rubble: bool,
    height_jitter: f32,
    radius_jitter: f32,
    lean_jitter: f32,
    yaw: f32,
    /// 0..1 of `riseStagger`.
    stagger: f32,
    /// The age it was triggered at, or -1.
    erupt_time: f32,
    shattered: bool,
    seed: f32,
}

pub struct Ice {
    crystals: ShapeId,
    variants: Vec<Solid>,
    /// The geometry settings the shapes were made with.
    shape_key: [i32; 4],
    records: Vec<Record>,
    active: usize,
    impact_start: usize,
    frost_distance: f32,
    mist: ParticleId,
    shards: ParticleId,
    glitter: ParticleId,
    mist_emitter: RateEmitter,
    glitter_emitter: RateEmitter,
}

/// Half the band's width at `s` along the line, in metres.
fn half_width(s: f32, c: &Settings) -> f32 {
    lerp(c.width_near, c.width, saturate(s).powf(c.width_curve))
}

/// A record's signed sideways offset, as a share of the local half-width.
fn lateral_norm(r: &Record, c: &Settings) -> f32 {
    let clumped = if r.lateral == 0.0 { 0.0 } else { r.lateral.signum() * r.lateral.abs().powf(c.clumping) };
    clumped + r.scatter * c.scatter
}

/// Where a spike stands now.
fn spike_position(r: &Record, c: &Settings, cast: &CastCtx) -> Vec3 {
    if r.impact {
        let reach = half_width(1.0, c) * 1.25 * r.radial;
        return cast.point_at(1.0) + Vec3::new(r.angle.cos() * reach, 0.0, r.angle.sin() * reach);
    }
    cast.point_at(r.along) + cast.side * (lateral_norm(r, c) * half_width(r.along, c))
}

/// A spike's full height, in metres.
fn spike_height(r: &Record, c: &Settings, g: &SpellbookSettings) -> f32 {
    let mut h = lerp(c.height_near, c.height, saturate(r.along).powf(c.height_curve));
    // The swell at the impact point.
    h *= 1.0 + (c.peak - 1.0) * smoothstep(1.0 - c.peak_width, 1.0, r.along);
    // A domed silhouette: the blades on the flanks are shorter than the spine.
    let edge = if r.impact { r.radial } else { saturate(lateral_norm(r, c).abs()) };
    h *= lerp(1.0, 1.0 - saturate(c.crown), edge.powf(1.4));
    h *= 1.0 + r.height_jitter * c.height_jitter * g.randomness;
    if r.rubble {
        h *= c.rubble_scale;
    }
    h.max(0.02)
}

/// A spike's base radius, in metres.
fn spike_radius(r: &Record, c: &Settings, g: &SpellbookSettings) -> f32 {
    let grow = lerp(0.72, 1.15, saturate(r.along).powf(0.6));
    let jitter = 1.0 + r.radius_jitter * c.radius_jitter * g.randomness;
    (c.radius * grow * jitter * if r.rubble { 1.25 } else { 1.0 }).max(0.01)
}

/// How far out of the ground a spike is: 0 to 1, with a springy overshoot past 1; negative while
/// it's still buried.
fn emergence(r: &Record, c: &Settings, age: f32) -> f32 {
    if r.erupt_time < 0.0 {
        return -1.0;
    }
    let elapsed = age - r.erupt_time;
    if elapsed < 0.0 {
        return -1.0;
    }
    let rise_time = c.rise_time.max(0.02);
    if elapsed <= rise_time {
        return ease::out_quint(saturate(elapsed / rise_time));
    }
    // The punch-through carries past full height and settles back.
    let after = elapsed - rise_time;
    let spring = (after * 14.0).sin() * (-after / c.settle.max(0.05)).exp();
    1.0 + c.rise_overshoot * spring
}

impl Ice {
    /// Remakes the crystal shapes when a shape setting moves (facets, taper, roughness and bend
    /// are in the geometry).
    fn sync_geometry(&mut self, c: &Settings) {
        let key = [c.facets.round() as i32, (c.taper * 1000.0).round() as i32, (c.roughness * 1000.0).round() as i32, (c.bend * 1000.0).round() as i32];
        if key == self.shape_key && !self.variants.is_empty() {
            return;
        }
        self.shape_key = key;
        self.variants = (0..VARIANTS).map(|v| crystal(&CrystalOptions { seed: 7.3 + v as f32 * 21.7, sides: c.facets, taper: c.taper, roughness: c.roughness, bend: c.bend })).collect();
    }

    /// Triggers every spike the fracture front has reached (`limit`: how far down the line).
    fn trigger_up_to(&mut self, c: &Settings, age: f32, limit: f32, include_impact: bool) {
        for r in &mut self.records[..self.active] {
            if r.erupt_time >= 0.0 || (r.impact && !include_impact) || (!r.impact && r.along > limit) {
                continue;
            }
            r.erupt_time = age + r.stagger * c.rise_stagger;
        }
    }

    /// Places every crystal from the live settings. `retract`: 0..1, the whole field
    /// withdrawing into the floor.
    fn update_spikes(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, retract: f32) {
        let g = fx.g;
        let birth_fade = c.birth_fade.max(0.02);
        let mut standing: Vec<IceCrystal> = Vec::with_capacity(self.active);

        for i in 0..self.active {
            let r = self.records[i];
            let emerge = emergence(&r, c, cast.age);
            // Still buried.
            if emerge < 0.0 {
                continue;
            }
            let height = spike_height(&r, c, g);
            let radius = spike_radius(&r, c, g);

            // Chips at the moment it breaks the surface.
            if !r.shattered && emerge > 0.25 {
                self.records[i].shattered = true;
                self.breach_fx(&r, c, cast, fx, radius);
            }

            // It leans away from the caster, and outward across the band.
            let outward = if r.impact { r.angle.cos().signum() * r.radial } else { lateral_norm(&r, c) };
            let mut lean = cast.direction * 0.75 + cast.side * (outward * 0.85);
            if lean.length_squared() < 1e-6 {
                lean = cast.direction;
            }
            let lean = lean.normalize();
            let lean_angle = c.lean * (0.35 + 0.65 * r.along) * (1.0 + r.lean_jitter * c.lean_jitter * g.randomness);
            // Turning about (up × lean) tips the crystal's own +Y toward `lean`.
            let axis = Vec3::Y.cross(lean).normalize();
            let rotation = Quat::from_axis_angle(axis, lean_angle) * Quat::from_axis_angle(Vec3::Y, r.yaw * c.twist);

            // It slides up out of the floor.
            let settled = emerge.min(1.0);
            let mut position = spike_position(&r, c, cast);
            position.y = (emerge - 1.0) * height * 0.85;
            if retract > 0.0 {
                position.y -= ease::in_cubic(retract) * (height + radius + 0.4);
            }
            let scale = lerp(0.86, 1.0, settled);
            let crystal = IceCrystal { variant: i % VARIANTS, position, rotation, radius: radius * scale, height: height * scale, seed: r.seed, birth: saturate(1.0 - (cast.age - r.erupt_time) / birth_fade) };
            standing.push(crystal);
        }

        // Drawn a shape at a time, as the reference's three instanced meshes are.
        standing.sort_by_key(|crystal| crystal.variant);
        let shape = fx.shapes.get_mut(self.crystals);
        shape.visible = !standing.is_empty();
        shape.set_mesh(ice_mesh(&self.variants, &standing));
    }

    fn sync_uniforms(&mut self, c: &Settings, fx: &mut Fx) {
        let g = fx.g;
        self.sync_geometry(c);
        ice_uniforms(c, g, fx.hooks.disrupt_uniforms()).set(fx.shapes.get_mut(self.crystals));

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(c.color_mist_a, c.color_mist_b, c.color_mist_c, Some(c.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, c.mist_rise, 0.0);
        mist.u.size_scale = c.mist_size * g.particle_size;
        mist.u.life_scale = c.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = c.mist_speed * g.particle_speed;
        mist.u.opacity = c.mist_opacity * g.opacity;
        mist.u.turbulence = 0.4 * g.turbulence;

        let shards = fx.particles.sys(self.shards);
        shards.set_gradient(c.color_shard_a, c.color_shard_b, c.color_shard_c, Some(c.color_shard_d));
        shards.u.gravity = Vec3::new(0.0, c.shard_gravity, 0.0);
        shards.u.size_scale = c.shard_size * g.particle_size * 7.0;
        shards.u.life_scale = g.particle_lifetime;
        shards.u.speed_scale = g.particle_speed;
        shards.u.opacity = g.opacity;

        let glitter = fx.particles.sys(self.glitter);
        glitter.set_gradient(c.color_sparkle_a, c.color_sparkle_b, c.color_sparkle_c, Some(c.color_sparkle_d));
        glitter.u.gravity = Vec3::new(0.0, c.sparkle_rise, 0.0);
        glitter.u.size_scale = c.sparkle_size * g.particle_size * 7.0;
        glitter.u.life_scale = c.sparkle_lifetime * 0.5 * g.particle_lifetime;
        glitter.u.speed_scale = g.particle_speed;
        glitter.u.opacity = g.opacity;
        glitter.u.glow = 0.9 * g.glow;
        glitter.u.turbulence = c.sparkle_turbulence * g.turbulence;
    }

    /// Chips and a puff where a crystal breaks the surface.
    fn breach_fx(&mut self, r: &Record, c: &Settings, cast: &CastCtx, fx: &mut Fx, radius: f32) {
        let g = fx.g;
        let mut emit = Emit {
            position: spike_position(r, c, cast).with_y(0.08),
            radius: radius * 0.8,
            direction: Some((cast.direction * 0.35).with_y(1.0).normalize()),
            speed: c.shard_speed,
            speed_variance: 0.7,
            spread: 0.75,
            size: 0.1,
            size_variance: 0.7,
            life: c.shard_lifetime,
            life_variance: 0.45,
            spin: 7.0,
            ..default()
        };
        fx.emit(self.shards, (c.breach_shards * g.particle_count).round() as usize, emit);

        // Only some spikes puff: a few hundred smoking at once buries the field in haze.
        if fx.rand() < 0.4 {
            emit.speed = 0.7;
            emit.spread = 1.0;
            emit.size = 0.6;
            emit.size_variance = 0.5;
            emit.life = c.mist_lifetime * 0.7;
            emit.spin = 0.5;
            fx.emit(self.mist, (2.0 * g.particle_count).round() as usize, emit);
        }
    }

    /// Fog, glitter and rime shed along the travelling front.
    fn front_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let width = half_width(cast.u, c);

        let mist_count = (self.mist_emitter.tick(dt, c.mist_rate, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            fx.emit(self.mist, mist_count, Emit { position: cast.position.with_y(0.18), radius: width * 0.9, direction: Some(Vec3::Y), speed: c.mist_speed, speed_variance: 0.7, spread: 1.0, size: 0.9, size_variance: 0.5, life: c.mist_lifetime, life_variance: 0.4, spin: 0.5, ..default() });
        }

        let glitter_count = (self.glitter_emitter.tick(dt, c.sparkle_rate, g) as f32 * g.particle_count).round() as usize;
        if glitter_count > 0 {
            fx.emit(self.glitter, glitter_count, Emit { position: cast.position.with_y(0.5), radius: width, direction: Some(Vec3::Y), speed: c.sparkle_speed, speed_variance: 0.8, spread: 0.85, size: 0.09, size_variance: 0.6, life: c.sparkle_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
        }

        // Rime laid on the floor as the fracture passes over it.
        let step = 1.0 / c.frost_rate.max(0.1);
        while cast.front - self.frost_distance >= step {
            self.frost_distance += step;
            let s = saturate(self.frost_distance / cast.length);
            let width = half_width(s, c);
            let mut position = cast.point_at(s);
            position.x += cast.side.x * fx.rand_range(-0.7, 0.7) * width;
            position.z += cast.side.z * fx.rand_range(-0.7, 0.7) * width;
            let radius = width * c.frost_spread * fx.rand_range(0.6, 1.15);
            fx.decal(DecalType::Frost, position, DecalOptions { radius, life: c.frost_life, width: c.frost_crystals, intensity: c.frost_intensity, color_a: Some(c.color_frost), color_b: Some(c.color_frost_edge), ..default() });
        }
    }
}

impl Ability for Ice {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let crystals = fx.shapes.add(ice_shape());

        // Ground fog rolling off the eruption: not added light, it has to hide what's behind it.
        let mist = fx.particles.get("ice.mist", ParticleOptions { capacity: 3200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 1.9;
        u.end_size = 3.4;
        u.size_in = 0.1;
        u.fade_in = 0.14;
        u.fade_out = 0.3;

        // Chips torn off the crystals as they punch through the floor.
        let shards = fx.particles.get("ice.shards", ParticleOptions { capacity: 2400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(shards).u;
        u.drag = 0.22;
        u.end_size = 0.85;
        u.fade_out = 0.72;

        // The rising plume of glitter.
        let glitter = fx.particles.get("ice.glitter", ParticleOptions { capacity: 2800, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(glitter).u;
        u.drag = 1.1;
        u.end_size = 0.18;
        u.size_in = 0.05;
        u.fade_in = 0.06;
        u.fade_out = 0.35;

        Ice {
            crystals,
            variants: Vec::new(),
            shape_key: [0; 4],
            records: vec![Record { erupt_time: -1.0, ..default() }; MAX_SPIKES],
            active: 0,
            impact_start: MAX_SPIKES,
            frost_distance: 0.0,
            mist,
            shards,
            glitter,
            mist_emitter: RateEmitter::default(),
            glitter_emitter: RateEmitter::default(),
        }
    }

    fn instance_count(&self) -> usize {
        self.active
    }

    /// The field stands for its lifetime, then the fade withdraws it.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.2)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.shatter_delay + s.sink_time).max(0.2)
    }

    fn on_spawn(&mut self, c: &Settings, _cast: &mut CastCtx, fx: &mut Fx) {
        self.mist_emitter.reset();
        self.glitter_emitter.reset();
        self.frost_distance = 0.0;

        let wanted = ((c.spike_count * c.density).round() as usize).clamp(1, MAX_SPIKES);
        // The last slice is held back for the cluster thrown up at the impact point.
        let impact_count = (wanted as f32 * 0.22).round() as usize;
        self.active = wanted;
        self.impact_start = wanted - impact_count;

        for i in 0..wanted {
            let impact = i >= self.impact_start;
            let mut r = Record { impact, erupt_time: -1.0, ..default() };
            r.seed = fx.rand() * 10.0;
            r.yaw = fx.rand() * TAU;
            r.stagger = fx.rand();
            r.height_jitter = fx.rand_range(-1.0, 1.0);
            r.radius_jitter = fx.rand_range(-1.0, 1.0);
            r.lean_jitter = fx.rand_range(-1.0, 1.0);
            // (The reference rolls a pitch jitter here that nothing reads.)
            fx.rand();
            r.scatter = fx.rand_range(-1.0, 1.0);
            r.rubble = fx.rand() < c.rubble;
            if impact {
                r.angle = fx.rand() * TAU;
                // The square root keeps the cluster evenly dense, not piled in the middle.
                r.radial = fx.rand().sqrt();
                r.along = 1.0;
            } else {
                // `frontBias` under 1 crowds the field toward the impact point.
                r.along = ((i as f32 + fx.rand()) / self.impact_start.max(1) as f32).powf(c.front_bias);
                r.lateral = fx.rand_range(-1.0, 1.0);
            }
            self.records[i] = r;
        }
        for r in &mut self.records[wanted..] {
            r.erupt_time = -1.0;
        }
        fx.shapes.get_mut(self.crystals).visible = false;
    }

    fn on_travel(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_uniforms(c, fx);
        self.trigger_up_to(c, cast.age, cast.u, false);
        self.update_spikes(c, cast, fx, 0.0);
        self.front_fx(c, cast, fx, dt);
        fx.rumble(c.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // Everything still buried goes up now, including the cluster at the end.
        self.trigger_up_to(c, cast.age, 1.0, true);

        let end = cast.point_at(1.0).with_y(0.6);

        // The shell of freezing vapour.
        fx.burst(BurstMode::Frost, end, BurstOptions {
            radius: c.burst_size * 0.3,
            end_radius: c.burst_size * g.explosion_intensity,
            life: 0.95,
            intensity: c.burst_intensity,
            opacity: 0.85,
            fresnel: 1.3,
            displace: 0.55,
            squash: 0.72,
            color_a: Some(c.color_burst_a),
            color_b: Some(c.color_burst_b),
            color_c: Some(c.color_burst_c),
            ..default()
        });

        // The ring that snaps outward across the floor.
        fx.decal(DecalType::Shockwave, end, DecalOptions { radius: c.shock_radius * g.explosion_intensity, life: 0.75, width: 0.06, intensity: 0.9, color_a: Some(c.color_shock_a), color_b: Some(c.color_shock_b), ..default() });

        // A broad rime patch under the cluster.
        fx.decal(DecalType::Frost, end, DecalOptions { radius: half_width(1.0, c) * c.frost_spread * 2.2, life: c.frost_life * 1.3, width: c.frost_crystals, intensity: c.frost_intensity, color_a: Some(c.color_frost), color_b: Some(c.color_frost_edge), ..default() });

        // Chips, fog and glitter thrown out of the impact.
        let mut emit = Emit {
            position: end.with_y(0.4),
            radius: half_width(1.0, c) * 0.8,
            direction: Some(Vec3::Y),
            speed: c.shard_speed * 1.8,
            speed_variance: 0.75,
            spread: 0.9,
            size: 0.16,
            size_variance: 0.8,
            life: c.shard_lifetime * 1.4,
            life_variance: 0.5,
            spin: 9.0,
            ..default()
        };
        fx.emit(self.shards, (c.burst_shards * g.particle_count).round() as usize, emit);

        emit.speed = c.mist_speed * 2.4;
        emit.spread = 1.0;
        emit.size = 1.6;
        emit.life = c.mist_lifetime * 1.5;
        emit.spin = 0.6;
        fx.emit(self.mist, (90.0 * g.particle_count).round() as usize, emit);

        emit.speed = c.sparkle_speed * 1.6;
        emit.spread = 0.8;
        emit.size = 0.1;
        emit.life = c.sparkle_lifetime * 1.3;
        emit.spin = 0.0;
        fx.emit(self.glitter, (150.0 * g.particle_count).round() as usize, emit);

        fx.shake(c.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(c.color_flash, c.impact_flash * g.explosion_intensity);
        cast.light_boost = c.light_intensity * 1.6 * g.explosion_intensity;
    }

    fn on_fade(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        self.sync_uniforms(c, fx);

        let retract = if cast.phase == CastPhase::Fade { saturate((cast.fade_time - c.shatter_delay) / c.sink_time.max(0.05)) } else { 0.0 };
        self.update_spikes(c, cast, fx, retract);

        // The field keeps steaming while it stands, then stops as it withdraws.
        if retract < 0.6 {
            let g = fx.g;
            let count = (self.glitter_emitter.tick(dt, c.sparkle_rate * 0.35, g) as f32 * g.particle_count).round() as usize;
            if count > 0 {
                let position = cast.point_at(fx.rand_range(0.25, 1.0)).with_y(0.35);
                fx.emit(self.glitter, count, Emit { position, radius: half_width(1.0, c), direction: Some(Vec3::Y), speed: c.sparkle_speed * 0.7, speed_variance: 0.8, spread: 0.9, size: 0.08, size_variance: 0.6, life: c.sparkle_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
            }
        }
    }

    fn on_destroy(&mut self, _c: &Settings, _cast: &mut CastCtx, fx: &mut Fx) {
        self.active = 0;
        fx.shapes.get_mut(self.crystals).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Ice>("ice");
}
