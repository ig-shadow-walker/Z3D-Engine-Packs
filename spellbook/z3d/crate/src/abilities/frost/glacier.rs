//! Glacial Crown: a cold front races along the floor to the aimed point, the disc freezes outward
//! to its boundary and a wall of crystal tears up out of the ground around it: a ring of blades
//! leaning outward with a skirt of wreckage banked against their feet. It stands, glints and
//! breathes cold off its rim, then shatters plate by plate and sinks back into the floor (the
//! reference's `GlacierAbility`). The middle stays open.
//!
//! A shard's record holds only what the dice decided (a role, a bearing, fractions and jitters)
//! and the moment it erupts. Every metre, radian and second comes from the settings each frame,
//! so a crown that is already standing follows them.

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::geometry::{CrystalOptions, Solid, crystal};
use crate::materials::frost_field::{FrostFieldState, FrostVeilState, frost_field_shape, frost_field_uniforms, frost_veil_shape, frost_veil_uniforms};
use crate::materials::glacier::{GlacierBlade, glacier_mesh, glacier_shape, glacier_uniforms};
use crate::math::{ease, lerp, saturate};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry};
use crate::settings::{Glacier as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;

/// The most shards a cast.
const MAX_SPIKES: usize = 320;
/// Distinct crystal shapes in the crown: their facets differ, not just their proportions.
const VARIANTS: usize = 3;

/// What a shard is for: where it stands, how tall it is, which way it leans and when it goes up.
#[derive(Clone, Copy, Default, PartialEq)]
enum Role {
    /// The wall of blades on the boundary.
    Ring,
    /// The broken shards banked against its foot, inside and out.
    #[default]
    Skirt,
    /// The spire in the middle (off by default).
    Core,
}

#[derive(Clone, Copy, Default)]
struct Record {
    role: Role,
    /// Its bearing about the centre, in radians.
    angle: f32,
    /// Ring: -1..1 seat jitter. Skirt: 0..1 across the band. Core: 0..1 out.
    radial: f32,
    /// Held back to push up during the hold.
    late: bool,
    /// Demoted to ankle-height wreckage.
    rubble: bool,
    height_jitter: f32,
    radius_jitter: f32,
    lean_jitter: f32,
    /// -1..1 splay off its own radius.
    fan_jitter: f32,
    yaw: f32,
    /// 0..1 of its role's scatter.
    stagger: f32,
    /// The age it erupts at, or -1.
    erupt_time: f32,
    breached: bool,
    crumbled: bool,
    seed: f32,
}

pub struct Glacier {
    blades: ShapeId,
    field: ShapeId,
    veil: ShapeId,
    variants: Vec<Solid>,
    /// The geometry settings the shapes were made with.
    shape_key: [i32; 4],
    records: Vec<Record>,
    active: usize,
    drawn: usize,
    /// Rolled a cast, so no two crowns draw the same ring.
    seed: f32,
    /// Seconds since the crown started opening.
    open_time: f32,
    /// The bearing the front arrived on: where the sweep starts.
    entry_angle: f32,
    frost_distance: f32,
    mist: ParticleId,
    shards: ParticleId,
    glitter: ParticleId,
    snow: ParticleId,
    mist_emitter: RateEmitter,
    glitter_emitter: RateEmitter,
    snow_emitter: RateEmitter,
    rime_emitter: RateEmitter,
    vapour_emitter: RateEmitter,
    ring_emitter: RateEmitter,
}

/// The shortest signed angle from `b` to `a`, in radians (-π..π).
fn angle_delta(a: f32, b: f32) -> f32 {
    let d = a - b;
    d.sin().atan2(d.cos())
}

/// The footprint, in metres.
fn zone_radius(c: &Settings) -> f32 {
    c.zone_radius.max(0.05)
}

/// The centre of the crown: the far end of the aimed line.
fn centre_point(cast: &CastCtx) -> Vec3 {
    cast.point_at(1.0).with_y(0.0)
}

/// The collapse: a stagger, then the break-up and the sink.
fn collapse_time(c: &Settings) -> f32 {
    (c.shatter_delay + c.shatter_stagger + c.sink_time).max(0.2)
}

/// Where a shard stands.
fn spike_position(r: &Record, c: &Settings, centre: Vec3) -> Vec3 {
    let radius = zone_radius(c);
    let reach = match r.role {
        Role::Ring => radius * (c.ring_seat + r.radial * c.ring_scatter),
        Role::Core => radius * c.core_spread * r.radial,
        // A band around the wall, not a disc: the wreckage banks up against the ring on both
        // sides of it.
        Role::Skirt => radius * (c.skirt_seat + r.radial.powf(c.skirt_bias) * c.skirt_band),
    };
    Vec3::new(centre.x + r.angle.cos() * reach, 0.0, centre.z + r.angle.sin() * reach)
}

/// A shard's full height, in metres. The ring's rides two harmonics of its own bearing, seeded a
/// cast, so the crest is uneven.
fn spike_height(r: &Record, c: &Settings, g: &SpellbookSettings, seed: f32) -> f32 {
    let mut h = match r.role {
        Role::Ring => {
            let wave = (r.angle * 3.0 + seed).sin() * 0.62 + (r.angle * 5.0 - seed * 2.1).sin() * 0.38;
            c.ring_height * (1.0 + c.ring_wave * wave)
        }
        Role::Core => c.core_height * lerp(1.0, 0.55, r.radial),
        // Tallest where it meets the wall and tapering away on both sides.
        Role::Skirt => c.skirt_height * lerp(0.55, 1.2, 1.0 - (r.radial - 0.5).abs() * 2.0),
    };
    h *= 1.0 + r.height_jitter * c.height_jitter * g.randomness;
    if r.rubble {
        h *= c.rubble_scale;
    }
    h.max(0.02)
}

/// A shard's base radius, in metres.
fn spike_radius(r: &Record, c: &Settings, g: &SpellbookSettings) -> f32 {
    let role = match r.role {
        Role::Ring => 1.0,
        Role::Core => 1.35,
        Role::Skirt => 0.85,
    };
    let jitter = 1.0 + r.radius_jitter * c.radius_jitter * g.randomness;
    (c.radius * role * jitter * if r.rubble { 1.3 } else { 1.0 }).max(0.01)
}

/// How far a shard leans away from the middle, in radians.
fn spike_lean(r: &Record, c: &Settings, g: &SpellbookSettings) -> f32 {
    let base = match r.role {
        Role::Ring => c.ring_lean,
        Role::Core => c.core_lean,
        Role::Skirt => c.skirt_lean,
    };
    base * (1.0 + r.lean_jitter * c.lean_jitter * g.randomness)
}

/// How far out of the ground a shard is: 0 to 1, with a springy overshoot past 1; negative while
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

/// How far the ice has crystallised up the shard's own axis, 0..1: done just before the shard
/// tops out, so the freeze front is still travelling while the body moves.
fn growth(r: &Record, c: &Settings, age: f32) -> f32 {
    if r.erupt_time < 0.0 {
        return 0.0;
    }
    saturate((age - r.erupt_time) / (c.rise_time * 0.85).max(0.02))
}

/// How far a shard has broken up, 0..1: only in the collapse.
fn shatter_amount(r: &Record, c: &Settings, cast: &CastCtx) -> f32 {
    if cast.phase != CastPhase::Fade {
        return 0.0;
    }
    let delay = c.shatter_delay + r.stagger * c.shatter_stagger;
    saturate((cast.fade_time - delay) / c.sink_time.max(0.05))
}

impl Glacier {
    /// Remakes the crystal shapes when a shape setting moves (facets, taper, roughness and bend
    /// are in the geometry).
    fn sync_geometry(&mut self, c: &Settings) {
        let key = [c.facets.round() as i32, (c.taper * 1000.0).round() as i32, (c.roughness * 1000.0).round() as i32, (c.bend * 1000.0).round() as i32];
        if key == self.shape_key && !self.variants.is_empty() {
            return;
        }
        self.shape_key = key;
        self.variants = (0..VARIANTS).map(|v| crystal(&CrystalOptions { seed: 3.9 + v as f32 * 17.3, sides: c.facets, taper: c.taper, roughness: c.roughness, bend: c.bend })).collect();
    }

    /// How far the sheet has spread, 0..1 of the boundary.
    fn open_amount(&self, c: &Settings) -> f32 {
        ease::out_cubic(saturate(self.open_time / c.snap_time.max(0.02)))
    }

    /// How far the thaw has eaten back into the sheet, 0..1.
    fn thaw_amount(&self, c: &Settings, cast: &CastCtx) -> f32 {
        if cast.phase != CastPhase::Fade {
            return 0.0;
        }
        let hold = c.shatter_delay * 0.35;
        saturate((cast.fade_time - hold) / (collapse_time(c) - hold).max(0.05))
    }

    /// Gives every shard the moment it goes up: the ring sweeps around from the near side, the
    /// skirt follows it outward, the spire comes up last and the late ones are scattered across
    /// the hold.
    fn schedule_eruption(&mut self, c: &Settings, g: &SpellbookSettings, age: f32) {
        let hold = (c.lifetime * g.lifetime).max(0.2);
        for r in &mut self.records[..self.active] {
            let delay = if r.late {
                hold * (0.12 + r.stagger * saturate(c.bloom_spread))
            } else {
                match r.role {
                    Role::Ring => {
                        // 0 on the near side, 1 at the far side: the two arms of the wave meet
                        // behind the crown.
                        let around = angle_delta(r.angle, self.entry_angle).abs() / PI;
                        around * c.sweep_time + r.stagger * c.stagger
                    }
                    Role::Core => c.core_delay + r.stagger * c.stagger,
                    Role::Skirt => c.skirt_delay + r.radial * c.skirt_wave + r.stagger * c.stagger,
                }
            };
            r.erupt_time = age + delay;
        }
    }

    /// Places every shard from the live settings.
    fn update_spikes(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let birth_fade = c.birth_fade.max(0.02);
        let centre = centre_point(cast);
        let mut standing: Vec<GlacierBlade> = Vec::with_capacity(self.active);

        for i in 0..self.active {
            let r = self.records[i];
            let emerge = emergence(&r, c, cast.age);
            // Still buried.
            if emerge < 0.0 {
                continue;
            }
            let height = spike_height(&r, c, g, self.seed);
            let radius = spike_radius(&r, c, g);
            let shatter = shatter_amount(&r, c, cast);

            // Chips as it breaks the surface, and again as it breaks up.
            if !r.breached && emerge > 0.22 {
                self.records[i].breached = true;
                self.breach_fx(&r, c, centre, fx, radius);
            }
            if !r.crumbled && shatter > 0.12 {
                self.records[i].crumbled = true;
                self.crumble_fx(&r, c, centre, fx, radius, height);
            }

            // Thrown outward, and fanned off its own radius: neighbouring blades are splayed to
            // either side of the radius they stand on, so they cross as they go over.
            let bearing = r.angle + r.fan_jitter * c.fan;
            let lean = Vec3::new(bearing.cos(), 0.0, bearing.sin());
            // Turning about (up × lean) tips the crystal's own +Y toward `lean`.
            let axis = Vec3::Y.cross(lean).normalize();
            let rotation = Quat::from_axis_angle(axis, spike_lean(&r, c, g)) * Quat::from_axis_angle(Vec3::Y, r.yaw * c.twist);

            // It slides up out of the floor, and drops back in as it goes.
            let settled = emerge.min(1.0);
            let mut position = spike_position(&r, c, centre);
            position.y = (emerge - 1.0) * height * 0.9;
            if shatter > 0.0 {
                position.y -= ease::in_cubic(shatter) * (height * 0.45 + radius + 0.3);
            }
            let scale = lerp(0.86, 1.0, settled);
            standing.push(GlacierBlade {
                variant: i % VARIANTS,
                position,
                rotation,
                radius: radius * scale,
                height: height * scale,
                seed: r.seed,
                birth: saturate(1.0 - (cast.age - r.erupt_time) / birth_fade),
                grow: growth(&r, c, cast.age),
                shatter,
            });
        }

        self.drawn = self.active;
        // Drawn a shape at a time, as the reference's three instanced meshes are.
        standing.sort_by_key(|blade| blade.variant);
        let shape = fx.shapes.get_mut(self.blades);
        shape.visible = !standing.is_empty();
        shape.set_mesh(glacier_mesh(&self.variants, &standing));
    }

    /// The live settings and the cast's state for the blades, the sheet, the curtain and the four
    /// particle systems. `fade`: 1 while the crown stands, falling to 0 as it goes.
    fn sync(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let travelling = cast.phase == CastPhase::Travel;

        self.sync_geometry(c);
        glacier_uniforms(c, g).set(fx.shapes.get_mut(self.blades));

        let centre = centre_point(cast);
        let radius = zone_radius(c);
        let open = if travelling { 0.0 } else { self.open_amount(c) };
        let thaw = self.thaw_amount(c, cast);
        let freeze = open * (1.0 - thaw);

        // The sheet.
        let state = FrostFieldState { centre: centre.with_y(c.field_height), radius, quad_size: (radius + c.field_boundary + 0.8) * 2.0, freeze, fade, seed: self.seed };
        let field = fx.shapes.get_mut(self.field);
        field.visible = !travelling && freeze > 0.002 && fade > 0.002;
        frost_field_uniforms(c, g, &state).set(field);

        // The curtain.
        let veil_height = (c.veil_height * ease::out_cubic(open)).max(0.05);
        let state = FrostVeilState { centre: centre.with_y(veil_height * 0.5), radius: radius * c.veil_radius, height: veil_height, turn: self.seed + cast.age * c.veil_spin * TAU, fade: fade * (1.0 - thaw), seed: self.seed };
        let veil = fx.shapes.get_mut(self.veil);
        veil.visible = !travelling && c.veil > 0.001 && open > 0.02 && state.fade > 0.004;
        frost_veil_uniforms(c, g, &state).set(veil);

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(c.color_mist_a, c.color_mist_b, c.color_mist_c, Some(c.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, c.mist_rise, 0.0);
        mist.u.size_scale = c.mist_size * g.particle_size;
        mist.u.life_scale = c.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = c.mist_speed * g.particle_speed;
        mist.u.opacity = c.mist_opacity * g.opacity;
        mist.u.turbulence = c.mist_turbulence * g.turbulence;

        let shards = fx.particles.sys(self.shards);
        shards.set_gradient(c.color_shard_a, c.color_shard_b, c.color_shard_c, Some(c.color_shard_d));
        shards.u.gravity = Vec3::new(0.0, c.shard_gravity, 0.0);
        shards.u.size_scale = c.shard_size * g.particle_size * 7.0;
        shards.u.life_scale = g.particle_lifetime;
        shards.u.speed_scale = g.particle_speed;
        shards.u.opacity = g.opacity;

        let glitter = fx.particles.sys(self.glitter);
        glitter.set_gradient(c.color_glitter_a, c.color_glitter_b, c.color_glitter_c, Some(c.color_glitter_d));
        glitter.u.gravity = Vec3::new(0.0, c.glitter_rise, 0.0);
        glitter.u.size_scale = c.glitter_size * g.particle_size * 7.0;
        glitter.u.life_scale = c.glitter_lifetime * 0.5 * g.particle_lifetime;
        glitter.u.speed_scale = g.particle_speed;
        glitter.u.opacity = g.opacity;
        glitter.u.glow = c.glitter_glow * g.glow;
        glitter.u.turbulence = c.glitter_turbulence * g.turbulence;

        let snow = fx.particles.sys(self.snow);
        snow.set_gradient(c.color_snow_a, c.color_snow_b, c.color_snow_c, Some(c.color_snow_d));
        // Negative: this one is falling.
        snow.u.gravity = Vec3::new(0.0, c.snow_fall, 0.0);
        snow.u.size_scale = c.snow_size * g.particle_size * 7.0;
        snow.u.life_scale = c.snow_lifetime * 0.5 * g.particle_lifetime;
        snow.u.speed_scale = g.particle_speed;
        snow.u.opacity = g.opacity;
        snow.u.glow = c.snow_glow * g.glow;
        snow.u.turbulence = c.snow_turbulence * g.turbulence;
    }

    /// The puff at the caster's hand as the front leaves it.
    fn muzzle_fx(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = (cast.origin + cast.direction * c.hand_forward + cast.side * c.hand_side).with_y(c.hand_height);

        fx.burst(BurstMode::Frost, hand, BurstOptions {
            radius: c.muzzle_size * 0.25,
            end_radius: c.muzzle_size * g.explosion_intensity,
            life: 0.45,
            intensity: c.muzzle_intensity,
            opacity: 0.75,
            fresnel: 1.4,
            displace: 0.5,
            color_a: Some(c.color_burst_a),
            color_b: Some(c.color_burst_b),
            color_c: Some(c.color_burst_c),
            ..default()
        });

        let mut emit = Emit {
            position: hand,
            radius: 0.18,
            direction: Some((cast.direction * 0.6).with_y(0.4).normalize()),
            speed: c.shard_speed * 0.9,
            speed_variance: 0.8,
            spread: 0.85,
            size: 0.12,
            size_variance: 0.7,
            life: c.shard_lifetime * 0.8,
            life_variance: 0.5,
            spin: 7.0,
            ..default()
        };
        fx.emit(self.shards, (20.0 * g.particle_count).round() as usize, emit);

        emit.speed = c.glitter_speed * 0.8;
        emit.spread = 0.9;
        emit.size = 0.09;
        emit.life = c.glitter_lifetime * 0.7;
        emit.spin = 0.0;
        fx.emit(self.glitter, (30.0 * g.particle_count).round() as usize, emit);

        fx.flash(c.color_cast_flash, c.cast_flash * g.explosion_intensity);
        cast.light_boost = c.light_intensity * 0.5 * g.explosion_intensity;
    }

    /// Fog, glitter and rime laid under the front while it races out.
    fn front_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;

        // Fog boiling off the freezing floor.
        let mist_count = (self.mist_emitter.tick(dt, c.mist_rate * 0.5, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            fx.emit(self.mist, mist_count, Emit { position: cast.position.with_y(0.12), radius: 0.5, direction: Some(Vec3::Y), speed: c.mist_speed, speed_variance: 0.7, spread: 1.0, size: 0.7, size_variance: 0.5, life: c.mist_lifetime * 0.8, life_variance: 0.4, spin: 0.5, ..default() });
        }

        // Glitter thrown up off the fracture.
        let glitter_count = (self.glitter_emitter.tick(dt, c.glitter_rate * 0.4, g) as f32 * g.particle_count).round() as usize;
        if glitter_count > 0 {
            fx.emit(self.glitter, glitter_count, Emit { position: cast.position.with_y(0.3), radius: 0.4, direction: Some(Vec3::Y), speed: c.glitter_speed, speed_variance: 0.8, spread: 0.85, size: 0.08, size_variance: 0.6, life: c.glitter_lifetime * 0.8, life_variance: 0.5, spin: 0.0, ..default() });
        }

        // Rime laid on the floor as the front passes over it.
        let step = 1.0 / c.trail_frost_rate.max(0.05);
        while cast.front - self.frost_distance >= step {
            self.frost_distance += step;
            let s = saturate(self.frost_distance / cast.length);
            let mut position = cast.point_at(s);
            position.x += cast.side.x * fx.rand_range(-0.9, 0.9);
            position.z += cast.side.z * fx.rand_range(-0.9, 0.9);
            let radius = c.trail_frost_radius * fx.rand_range(0.55, 1.1);
            fx.decal(DecalType::Frost, position, DecalOptions { radius, life: c.frost_life * 0.8, width: c.frost_crystals, intensity: c.frost_intensity, color_a: Some(c.color_frost), color_b: Some(c.color_frost_edge), ..default() });
        }
    }

    /// Chips and a puff where a shard breaks the surface.
    fn breach_fx(&mut self, r: &Record, c: &Settings, centre: Vec3, fx: &mut Fx, radius: f32) {
        let g = fx.g;
        let foot = spike_position(r, c, centre);

        // Chips are thrown outward, away from the middle of the crown: the way the shard leans.
        let mut emit = Emit {
            position: foot.with_y(0.08),
            radius: radius * 0.9,
            direction: Some(Vec3::new(r.angle.cos() * 0.55, 1.0, r.angle.sin() * 0.55).normalize()),
            speed: c.shard_speed,
            speed_variance: 0.7,
            spread: 0.7,
            size: 0.1,
            size_variance: 0.7,
            life: c.shard_lifetime,
            life_variance: 0.45,
            spin: 7.0,
            ..default()
        };
        fx.emit(self.shards, (c.breach_shards * g.particle_count).round() as usize, emit);

        // Only some shards puff: a few hundred steaming at once buries the crown in haze.
        if fx.rand() < 0.35 {
            emit.speed = c.mist_speed * 0.8;
            emit.spread = 1.0;
            emit.size = 0.55;
            emit.size_variance = 0.5;
            emit.life = c.mist_lifetime * 0.7;
            emit.spin = 0.5;
            fx.emit(self.mist, (2.0 * g.particle_count).round() as usize, emit);
        }

        // A collar of rime around the foot of a ring blade, so the wall is seated on the ground.
        if r.role == Role::Ring && fx.rand() < 0.5 {
            let radius = radius * c.frost_collar * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::Frost, foot, DecalOptions { radius, life: c.frost_life, width: c.frost_crystals, intensity: c.frost_intensity * 0.9, color_a: Some(c.color_frost), color_b: Some(c.color_frost_edge), ..default() });
        }
    }

    /// The burst of plates when a shard starts to come apart.
    fn crumble_fx(&mut self, r: &Record, c: &Settings, centre: Vec3, fx: &mut Fx, radius: f32, height: f32) {
        let g = fx.g;
        let mut emit = Emit {
            position: spike_position(r, c, centre).with_y(height * 0.45),
            radius: radius * 1.1,
            direction: Some(Vec3::new(r.angle.cos() * 0.7, 0.7, r.angle.sin() * 0.7).normalize()),
            speed: c.shard_speed * 0.75,
            speed_variance: 0.85,
            spread: 0.9,
            size: 0.13,
            size_variance: 0.8,
            life: c.shard_lifetime * 1.2,
            life_variance: 0.5,
            spin: 9.0,
            ..default()
        };
        fx.emit(self.shards, (c.shatter_shards * g.particle_count).round() as usize, emit);

        if fx.rand() < 0.5 {
            emit.speed = c.glitter_speed * 0.6;
            emit.spread = 1.0;
            emit.size = 0.07;
            emit.life = c.glitter_lifetime;
            emit.spin = 0.0;
            fx.emit(self.glitter, (6.0 * g.particle_count).round() as usize, emit);
        }
    }

    /// Everything the standing crown sheds: cold spilling off the rim, snow through the middle,
    /// glitter off the sheet, rime creeping around the boundary, vapour shells off the wall and
    /// pressure rings across the floor. `scale`: 0..1, thinned out as the crown collapses.
    fn field_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let centre = centre_point(cast);
        let radius = zone_radius(c);
        let open = self.open_amount(c);

        // Cold air pouring off the rim and out across the floor.
        let mist_count = (self.mist_emitter.tick(dt, c.mist_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand_range(0.75, 1.05);
            let position = Vec3::new(centre.x + a.cos() * r, fx.rand_range(0.05, 0.5), centre.z + a.sin() * r);
            // Outward and barely up: heavy air falling off a wall of ice.
            fx.emit(self.mist, mist_count, Emit { position, radius: radius * 0.18, direction: Some(Vec3::new(a.cos(), 0.18, a.sin()).normalize()), speed: c.mist_speed, speed_variance: 0.7, spread: 0.6, size: 0.85, size_variance: 0.5, life: c.mist_lifetime, life_variance: 0.4, spin: 0.4, ..default() });
        }

        // Glitter lifting off the sheet.
        let glitter_count = (self.glitter_emitter.tick(dt, c.glitter_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if glitter_count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand().sqrt();
            let position = Vec3::new(centre.x + a.cos() * r, fx.rand_range(0.05, 0.6), centre.z + a.sin() * r);
            fx.emit(self.glitter, glitter_count, Emit { position, radius: radius * 0.15, direction: Some(Vec3::Y), speed: c.glitter_speed, speed_variance: 0.8, spread: 0.8, size: 0.08, size_variance: 0.6, life: c.glitter_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
        }

        // And ice dust falling back through it.
        let snow_count = (self.snow_emitter.tick(dt, c.snow_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if snow_count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * c.snow_inset * fx.rand().sqrt();
            let position = Vec3::new(centre.x + a.cos() * r, c.ring_height * c.snow_height * open, centre.z + a.sin() * r);
            fx.emit(self.snow, snow_count, Emit { position, radius: radius * 0.25, direction: Some(Vec3::NEG_Y), speed: c.snow_speed, speed_variance: 0.6, spread: 0.5, size: 0.07, size_variance: 0.7, life: c.snow_lifetime, life_variance: 0.45, spin: 0.0, ..default() });
        }

        // Rime creeping around the boundary.
        for _ in 0..self.rime_emitter.tick(dt, c.rime_rate * scale, g) {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand_range(0.7, 1.05);
            let position = Vec3::new(centre.x + a.cos() * r, 0.0, centre.z + a.sin() * r);
            let size = c.rime_radius * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::Frost, position, DecalOptions { radius: size, life: c.frost_life, width: c.frost_crystals, intensity: c.frost_intensity, color_a: Some(c.color_frost), color_b: Some(c.color_frost_edge), ..default() });
        }

        // Vapour shells shed off the wall: kept low and squashed, so they read as cold coming
        // off the ice, not as bubbles in mid-air.
        for _ in 0..self.vapour_emitter.tick(dt, c.vapour_rate * scale, g) {
            let a = fx.rand() * TAU;
            let x = centre.x + a.cos() * radius * fx.rand_range(0.5, 0.95);
            let y = c.ring_height * fx.rand_range(0.05, 0.3) * open;
            let z = centre.z + a.sin() * radius * fx.rand_range(0.5, 0.95);
            fx.burst(BurstMode::Frost, Vec3::new(x, y, z), BurstOptions {
                radius: c.vapour_size * 0.3,
                end_radius: c.vapour_size * g.explosion_intensity,
                life: 0.75,
                intensity: c.vapour_intensity,
                opacity: 0.28,
                fresnel: 1.8,
                displace: 0.55,
                squash: 0.5,
                color_a: Some(c.color_burst_a),
                color_b: Some(c.color_burst_b),
                color_c: Some(c.color_burst_c),
                ..default()
            });
        }

        // Pressure rings pushed out across the floor.
        for _ in 0..self.ring_emitter.tick(dt, c.ring_rate * scale, g) {
            fx.decal(DecalType::Shockwave, centre, DecalOptions { radius: radius * 1.08, life: 0.8, width: 0.05, intensity: 0.55, color_a: Some(c.color_shock_a), color_b: Some(c.color_shock_b), ..default() });
        }
    }
}

impl Ability for Glacier {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The blades are solid things in the world: drawn before the decals, the sheet, the
        // curtain and the particles, which stop at them (the reference's render order 2).
        let mut desc = glacier_shape();
        desc.depth_bias = -4.0;
        let blades = fx.shapes.add(desc);

        // The sheet of ice on the floor: over the decals, under the ones that add light (the
        // reference's render order 7).
        let mut desc = frost_field_shape();
        desc.depth_bias = -2.0;
        let field = fx.shapes.add(desc);

        // The curtain of cold air standing on the boundary.
        let mut desc = frost_veil_shape();
        desc.depth_bias = 9.0;
        let veil = fx.shapes.add(desc);

        // Cold air rolling off the ice: not added light, it has to hide what's behind it.
        let mist = fx.particles.get("glacier.mist", ParticleOptions { capacity: 3600, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 2.1;
        u.end_size = 3.6;
        u.size_in = 0.1;
        u.fade_in = 0.14;
        u.fade_out = 0.28;

        // Chips torn off the shards as they punch through the floor, and again as they break up.
        let shards = fx.particles.get("glacier.shards", ParticleOptions { capacity: 3000, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(shards).u;
        u.drag = 0.2;
        u.end_size = 0.8;
        u.fade_out = 0.74;

        // The glitter lifting off the field.
        let glitter = fx.particles.get("glacier.glitter", ParticleOptions { capacity: 3000, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(glitter).u;
        u.drag = 1.1;
        u.end_size = 0.18;
        u.size_in = 0.05;
        u.fade_in = 0.06;
        u.fade_out = 0.35;

        // Ice dust falling through the crown from above it.
        let snow = fx.particles.get("glacier.snow", ParticleOptions { capacity: 2600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(snow).u;
        u.drag = 1.6;
        u.end_size = 0.5;
        u.size_in = 0.08;
        u.fade_in = 0.12;
        u.fade_out = 0.5;

        Glacier {
            blades,
            field,
            veil,
            variants: Vec::new(),
            shape_key: [0; 4],
            records: vec![Record { erupt_time: -1.0, ..default() }; MAX_SPIKES],
            active: 0,
            drawn: 0,
            seed: 0.0,
            open_time: 0.0,
            entry_angle: 0.0,
            frost_distance: 0.0,
            mist,
            shards,
            glitter,
            snow,
            mist_emitter: RateEmitter::default(),
            glitter_emitter: RateEmitter::default(),
            snow_emitter: RateEmitter::default(),
            rime_emitter: RateEmitter::default(),
            vapour_emitter: RateEmitter::default(),
            ring_emitter: RateEmitter::default(),
        }
    }

    fn instance_count(&self) -> usize {
        self.drawn
    }

    /// The crown blooms, then stands.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.2)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        collapse_time(s)
    }

    fn on_spawn(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        self.mist_emitter.reset();
        self.glitter_emitter.reset();
        self.snow_emitter.reset();
        self.rime_emitter.reset();
        self.vapour_emitter.reset();
        self.ring_emitter.reset();

        self.frost_distance = 0.0;
        self.open_time = 0.0;
        self.seed = fx.rand() * 100.0;
        // The sweep starts on the near side: the bearing from the centre back toward the caster.
        self.entry_angle = (-cast.direction.z).atan2(-cast.direction.x);

        let wanted = ((c.spike_count * c.density).round() as usize).clamp(1, MAX_SPIKES);
        let ring_count = (wanted as f32 * saturate(c.ring_share)).round() as usize;
        let core_count = (wanted as f32 * saturate(c.core_share)).round() as usize;
        let late_count = (wanted as f32 * saturate(c.late_share)).round() as usize;
        self.active = wanted;

        for i in 0..wanted {
            let mut r = Record { erupt_time: -1.0, ..default() };
            r.seed = fx.rand() * 10.0;
            r.yaw = fx.rand() * TAU;
            r.stagger = fx.rand();
            r.height_jitter = fx.rand_range(-1.0, 1.0);
            r.radius_jitter = fx.rand_range(-1.0, 1.0);
            r.lean_jitter = fx.rand_range(-1.0, 1.0);
            r.fan_jitter = fx.rand_range(-1.0, 1.0);

            if i < ring_count {
                r.role = Role::Ring;
                // Evenly stepped around the circle with a jittered stride, so the wall has no
                // gaps but never looks stamped.
                r.angle = (i as f32 + fx.rand_range(-0.4, 0.4)) / ring_count.max(1) as f32 * TAU;
                r.radial = fx.rand_range(-1.0, 1.0);
                r.rubble = fx.rand() < c.rubble * 0.35;
            } else if i < ring_count + core_count {
                r.role = Role::Core;
                r.angle = fx.rand() * TAU;
                r.radial = fx.rand().sqrt();
                r.rubble = false;
            } else {
                r.role = Role::Skirt;
                r.angle = fx.rand() * TAU;
                // Flat across the band: the skirt is an annulus, not a disc.
                r.radial = fx.rand();
                r.rubble = fx.rand() < c.rubble;
            }

            // Only the skirt is held back: sharing the wall out over the hold would break the
            // sweep.
            r.late = r.role == Role::Skirt && i + late_count >= wanted;
            self.records[i] = r;
        }
        for r in &mut self.records[wanted..] {
            r.erupt_time = -1.0;
        }
        self.drawn = 0;
        fx.shapes.get_mut(self.blades).visible = false;

        self.sync(c, cast, fx, 1.0);
        self.muzzle_fx(c, cast, fx);
    }

    fn on_travel(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(c, cast, fx, 1.0);
        self.update_spikes(c, cast, fx);

        // The light rides the front, a little off the floor.
        cast.position.y = 0.35;

        self.front_fx(c, cast, fx, dt);
        fx.rumble(c.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let radius = zone_radius(c);

        self.open_time = 0.0;
        self.schedule_eruption(c, g, cast.age);
        let centre = centre_point(cast);

        // The shell of freezing vapour thrown off as the sheet snaps outward.
        fx.burst(BurstMode::Frost, centre.with_y(0.5), BurstOptions {
            radius: c.burst_size * 0.25,
            end_radius: c.burst_size * g.explosion_intensity,
            life: 0.9,
            intensity: c.burst_intensity,
            opacity: 0.8,
            fresnel: 1.4,
            displace: 0.6,
            squash: 0.6,
            color_a: Some(c.color_burst_a),
            color_b: Some(c.color_burst_b),
            color_c: Some(c.color_burst_c),
            ..default()
        });

        // The ring that snaps outward across the floor, past the boundary.
        fx.decal(DecalType::Shockwave, centre, DecalOptions { radius: c.shock_radius * g.explosion_intensity, life: 0.8, width: 0.05, intensity: 1.0, color_a: Some(c.color_shock_a), color_b: Some(c.color_shock_b), ..default() });

        // The sheet of rime the crown is seated on.
        fx.decal(DecalType::Frost, centre, DecalOptions { radius: radius * c.frost_spread, life: c.frost_life * 1.4, width: c.frost_crystals, intensity: c.frost_intensity, color_a: Some(c.color_frost), color_b: Some(c.color_frost_edge), ..default() });

        // Chips, fog and glitter blown out of the bloom.
        let mut emit = Emit {
            position: centre.with_y(0.4),
            radius: radius * 0.5,
            direction: Some(Vec3::Y),
            speed: c.shard_speed * 1.7,
            speed_variance: 0.8,
            spread: 1.0,
            size: 0.15,
            size_variance: 0.8,
            life: c.shard_lifetime * 1.3,
            life_variance: 0.5,
            spin: 9.0,
            ..default()
        };
        fx.emit(self.shards, (c.burst_shards * g.particle_count).round() as usize, emit);

        emit.radius = radius * 0.8;
        emit.speed = c.mist_speed * 2.2;
        emit.spread = 1.0;
        emit.size = 1.3;
        emit.life = c.mist_lifetime * 1.3;
        emit.spin = 0.6;
        fx.emit(self.mist, (c.burst_mist * g.particle_count).round() as usize, emit);

        emit.radius = radius * 0.6;
        emit.speed = c.glitter_speed * 1.5;
        emit.spread = 0.9;
        emit.size = 0.1;
        emit.life = c.glitter_lifetime * 1.2;
        emit.spin = 0.0;
        fx.emit(self.glitter, (c.burst_glitter * g.particle_count).round() as usize, emit);

        fx.shake(c.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(c.color_flash, c.impact_flash * g.explosion_intensity);
        cast.light_boost = c.light_intensity * 1.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.open_time += dt;

        // `t` runs 0..1 while the crown stands, then 1..2 while it collapses. The thaw carries
        // the sheet and the curtain out; this takes the last of the alpha with it.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };

        self.sync(c, cast, fx, fade);
        self.update_spikes(c, cast, fx);

        // The light climbs into the crown and stays there.
        cast.position = centre_point(cast).with_y(c.ring_height * saturate(c.light_height) * self.open_amount(c));

        self.field_fx(c, cast, fx, dt, fade * if t <= 1.0 { 1.0 } else { 0.35 });
        fx.rumble(c.hold_shake * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _c: &Settings, _cast: &mut CastCtx, fx: &mut Fx) {
        self.active = 0;
        self.drawn = 0;
        fx.shapes.get_mut(self.blades).visible = false;
        fx.shapes.get_mut(self.field).visible = false;
        fx.shapes.get_mut(self.veil).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Glacier>("glacier");
}
