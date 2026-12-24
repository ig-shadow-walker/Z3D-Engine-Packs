//! Prism Lance: white light in, spectrum out (the reference's `PrismLanceAbility`). A lance of
//! white light winds up in the hand, is let out along the aimed line, stops part-way at a
//! refracting solid hanging in the air, and goes on from there as a fan of coloured child beams
//! that bow apart and meet again where the lance was aimed. It holds; then the solid cracks into
//! chips and the fan whitens as it dies.
//!
//! A cast keeps one seed and two timestamps (the split and the crack); every metre is worked out
//! from the settings each frame.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::prism::{FanState, MAX_CHILDREN, PrismState, fan_shape, fan_uniforms, prism_shape, prism_uniforms};
use crate::math::{ease, hash11, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Prismlance as Settings, SpellbookSettings};
use crate::tube_block;
use crate::uniforms::Uniforms;
use crate::vfx::shatter_field::{ShatterField, ShatterLayout, ShatterLook, ShatterOptions, ShatterParams};
use crate::vfx::tube::{Tube, TubeOptions, TubePath, TubeState};

/// Samples along one child beam.
const FAN_NODES: usize = 56;
/// Distinct chip shapes.
const CHIP_VARIANTS: usize = 2;
/// The most chips in the air at once.
const CHIP_CAPACITY: usize = 192;
/// How many points along the light one frame's motes are split between.
const SPARK_BATCHES: usize = 4;

/// One prism chip: a thin triangular plate centred on its own origin (the reference's
/// `createChipGeometry`), the same for a variant every time.
fn chip_geometry(variant: usize) -> Mesh {
    let seed = variant as f32 * 13.7 + 3.1;
    let corner: Vec<[f32; 2]> = (0..3)
        .map(|i| {
            let i = i as f32;
            let a = (i / 3.0) * TAU + hash11(seed + i) * 1.1;
            let r = 0.55 + hash11(seed + i * 3.3) * 0.45;
            [a.cos() * r, a.sin() * r]
        })
        .collect();
    let half = 0.07 + hash11(seed + 9.4) * 0.1;

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(24);
    let mut v = |i: usize, sign: f32| positions.push([corner[i][0], corner[i][1], sign * half]);
    // Front and back, wound opposite ways.
    v(0, 1.0);
    v(1, 1.0);
    v(2, 1.0);
    v(2, -1.0);
    v(1, -1.0);
    v(0, -1.0);
    // The three edges, two triangles each.
    for i in 0..3 {
        let j = (i + 1) % 3;
        v(i, 1.0);
        v(j, -1.0);
        v(j, 1.0);
        v(i, 1.0);
        v(i, -1.0);
        v(j, -1.0);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh
}

pub struct Prismlance {
    /// The white lance, hand to prism.
    lance: Tube,
    prism: ShapeId,
    /// Every child beam, one mesh.
    fan: ShapeId,
    chips: ShatterField,
    motes: ParticleId,
    sparks: ParticleId,
    dust: ParticleId,
    mote_emitter: RateEmitter,
    /// The one roll a cast makes.
    seed: f32,
    /// Children drawn this frame.
    child_count: usize,
    /// When the lance reached the solid, and when the solid cracked (-1: not yet).
    split_at: f32,
    crack_at: f32,
    /// The light's breathing, kept for `light_shimmer` (which has no settings).
    light_pulse: f32,
    light_pulse_speed: f32,
}

/// How far the lance has wound up in the hand, 0..1.
fn charge(s: &Settings, c: &CastCtx) -> f32 {
    saturate(c.age / s.charge.max(0.01))
}

/// Where along the span the solid floats, kept off both ends.
fn prism_fraction(s: &Settings) -> f32 {
    s.prism_at.clamp(0.02, 0.98)
}

/// Where the lance leaves the caster.
fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
    (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
}

/// Where the solid hangs: its bob is a sine on the cast's clock.
fn prism_point(s: &Settings, c: &CastCtx) -> Vec3 {
    c.point_at(prism_fraction(s)).with_y(s.prism_height + s.prism_bob * (c.age * s.prism_bob_speed * TAU).sin())
}

/// Where the fan meets again.
fn impact_point(s: &Settings, c: &CastCtx) -> Vec3 {
    c.point_at(1.0).with_y(s.end_height)
}

/// A point on the light's own path at `t`, 0..1: hand, prism, target.
fn path_point(s: &Settings, c: &CastCtx, t: f32) -> Vec3 {
    let at = prism_fraction(s);
    let t = saturate(t);
    if t <= at {
        let k = if at <= 1e-4 { 1.0 } else { t / at };
        return hand_point(s, c).lerp(prism_point(s, c), k);
    }
    prism_point(s, c).lerp(impact_point(s, c), (t - at) / (1.0 - at).max(1e-4))
}

/// Half-width of the fan at `t` along the fan, metres.
fn fan_radius(s: &Settings, t: f32) -> f32 {
    let t = saturate(t);
    let bow = (PI * t.powf(s.fan_bow.max(0.05))).sin().powf(s.fan_bow_curve.max(0.05));
    s.fan_spread * s.fan_dispersion.max(1.0) * bow
}

impl Prismlance {
    /// Feeds the settings and the cast's state to the lance, the solid, the fan, the chips and
    /// the particles. `fade`: 1 while the cast is lit, down to 0 as it dies.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let at = prism_fraction(s);
        let charge = charge(s, c);
        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;

        let hand = hand_point(s, c);
        let prism = prism_point(s, c);
        let target = impact_point(s, c);

        // How much of each half exists yet: before the release the lance is a stub creeping out
        // of the hand; after it, the front's share of the span is spread over each half.
        let travelling = c.phase == CastPhase::Travel;
        let lance_progress = if !travelling {
            1.0
        } else if c.u <= 0.0 {
            ease::out_quad(charge) * s.charge_stub
        } else {
            saturate(c.u / at)
        };
        let fan_progress = if travelling { saturate((c.u - at) / (1.0 - at).max(1e-4)) } else { 1.0 };

        // The white lance: thin while it winds up, full width once it goes.
        let width_fade = if travelling && c.u <= 0.0 { lerp(s.charge_swell, 1.0, ease::in_quad(charge)) } else { 1.0 };
        self.lance.sync(
            fx,
            &tube_block!(s, lance),
            &TubeState { origin: Some(hand), target: Some(prism), side: Some(c.side), progress: lance_progress, fade, width_fade, seed: self.seed, time: c.age, ..default() },
        );

        // The fan: once the solid has cracked nothing separates the children, so they run back
        // to white.
        self.child_count = (s.children.round() as usize).clamp(1, MAX_CHILDREN);
        let white = if self.crack_at < 0.0 { 0.0 } else { saturate((c.age - self.crack_at) / s.prism_crack_time.max(0.05)).powf(s.fan_collapse.max(0.05)) };
        let fan = FanState { prism, target, side: c.side, progress: fan_progress, fade, seed: self.seed, count: self.child_count, white };
        fan_uniforms(s, g, &fan).set(fx.shapes.get_mut(self.fan));

        // The solid: fades in over the wind-up, blazes while the lance is in it, and is eaten by
        // its own fracture field on the way out.
        let crack = if self.crack_at < 0.0 { 0.0 } else { saturate((c.age - self.crack_at) / s.prism_crack_time.max(0.05)) };
        let load = if self.split_at < 0.0 { charge * 0.35 } else { 1.0 - crack };
        let swell = lerp(1.0, s.prism_swell, load);
        let radius = (s.prism_radius * swell).max(0.01);
        let length = (s.prism_length * swell).max(0.01);
        // The reference's Euler (tilt, spin, 0) in XYZ order.
        let basis = Mat3::from_rotation_x(s.prism_tilt) * Mat3::from_rotation_y(c.age * s.prism_spin * TAU + self.seed);
        let state = PrismState { centre: prism, basis, scale: Vec3::new(radius, length, radius), fade: ease::out_cubic(charge) * fade * (1.0 - crack), load, crack, seed: self.seed };
        prism_uniforms(s, g, &state).set(fx.shapes.get_mut(self.prism));

        // The chips.
        self.chips.sync(&ShatterLook {
            color_a: Some(s.color_chip_a),
            color_b: Some(s.color_chip_b),
            color_edge: Some(s.color_chip_edge),
            color_scene: Some(s.color_chip_scene),
            opacity: s.chip_opacity * g.opacity * fade,
            glow: s.chip_glow * g.glow,
            rim: s.chip_rim,
            rim_power: s.chip_rim_power,
            shade: s.chip_shade,
            ambient: s.chip_ambient,
            fade_start: s.chip_fade_start,
            soft: 0.0,
            scene_mix: 0.75,
            refract: 0.05,
            saturation: 0.3,
        });
        let params = ShatterParams {
            layout: ShatterLayout::Line,
            origin: Some(c.origin),
            direction: Some(c.direction),
            side: Some(c.side),
            length: c.length,
            width: s.fan_spread,
            spawn_radius: s.chip_scatter,
            spawn_height: s.prism_height,
            speed: s.chip_speed,
            speed_jitter: s.chip_speed_jitter,
            spread: s.chip_spread,
            up_bias: s.chip_up_bias,
            gravity: s.chip_gravity,
            drag: s.chip_drag,
            size: s.chip_size,
            size_jitter: s.chip_size_jitter,
            shrink: s.chip_shrink,
            shrink_power: s.chip_shrink_power,
            spin: s.chip_spin * g.animation_speed,
            spin_jitter: s.chip_spin_jitter,
            lifetime: s.chip_lifetime * g.lifetime,
            floor_spin: s.chip_floor_spin,
            randomness: g.randomness,
            ..default()
        };
        self.chips.update(fx, c.age, &params);

        // The three particle systems.
        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 1.1 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.fan_glow * 0.5 * g.glow;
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

    /// The flash at the hand as the lance leaves it.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.burst(
            BurstMode::Air,
            hand_point(s, c),
            BurstOptions { radius: s.muzzle_size * 0.2, end_radius: s.muzzle_size * g.explosion_intensity, life: 0.32, intensity: s.muzzle_intensity, opacity: 0.85, fresnel: 1.6, displace: 0.4, color_a: Some(s.color_muzzle_a), color_b: Some(s.color_muzzle_b), color_c: Some(s.color_muzzle_c), ..default() },
        );
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    /// The moment the lance reaches the solid: it fires on the frame the front crosses it.
    fn split_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = prism_point(s, c);
        fx.burst(
            BurstMode::Air,
            position,
            BurstOptions {
                radius: s.split_size * 0.15,
                end_radius: s.split_size * g.explosion_intensity,
                life: 0.45,
                intensity: s.split_intensity,
                opacity: 0.8,
                fresnel: 2.0,
                displace: 0.35,
                squash: 0.7,
                color_a: Some(s.color_split_a),
                color_b: Some(s.color_split_b),
                color_c: Some(s.color_split_c),
                ..default()
            },
        );
        fx.emit(
            self.sparks,
            (s.split_sparks * g.particle_count).round() as usize,
            Emit { position, radius: 0.16, anchor: None, direction: Some(c.direction), speed: s.spark_speed * 1.4, speed_variance: 0.85, spread: 0.95, inherit: None, size: 0.18, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, spin: 0.0, tint: None },
        );
        fx.flash(s.color_split_c, s.split_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.8 * g.explosion_intensity;
    }

    /// The solid letting go: the chips, and the sparks that come with them.
    fn crack_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.chips.burst(fx, c.age, (s.chip_count * g.particle_count).round() as usize, prism_fraction(s), 0.0);
        let direction = (c.direction * 0.4).with_y(0.6).normalize();
        fx.emit(
            self.sparks,
            (s.crack_sparks * g.particle_count).round() as usize,
            Emit { position: prism_point(s, c), radius: s.chip_scatter, anchor: None, direction: Some(direction), speed: s.spark_speed, speed_variance: 0.9, spread: 1.0, inherit: None, size: 0.16, size_variance: 0.75, life: s.spark_lifetime * 1.2, life_variance: 0.55, spin: 0.0, tint: None },
        );
    }

    /// Motes shed by the solid and along whichever part of the light exists.
    fn shed_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        // Strung along the light: one origin would read as a puff pinned to the prism.
        let reach = if c.phase == CastPhase::Travel { c.u.max(0.02) } else { 1.0 };
        let batches = count.min(SPARK_BATCHES);
        let per = count.div_ceil(batches);
        let at = prism_fraction(s);
        let mut left = count;
        while left > 0 {
            let t = fx.rand_range(0.02, 1.0) * reach;
            let position = path_point(s, c, t);
            let radius = 0.1 + fan_radius(s, saturate((t - at) / (1.0 - at).max(1e-4))) * 0.6;
            fx.emit(
                self.motes,
                per.min(left),
                Emit { position, radius, anchor: None, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.8, spread: 1.0, inherit: None, size: 0.09, size_variance: 0.6, life: s.mote_lifetime, life_variance: 0.5, spin: 0.0, tint: None },
            );
            left = left.saturating_sub(per);
        }
    }
}

impl Ability for Prismlance {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let lance = Tube::new(fx, TubeOptions { path: TubePath::Straight, prefix: "lance".into(), nodes: 72, sides: 22, render_order: 11.0 });
        let prism = fx.shapes.add(prism_shape());
        let fan = fx.shapes.add(fan_shape(FAN_NODES));
        let chips = ShatterField::new(fx, chip_geometry, ShatterOptions { variants: CHIP_VARIANTS, capacity: CHIP_CAPACITY, additive: false, depth_write: false, render_order: 8.0, name: Some("Prismlance:chips".into()), ..default() });

        // Spectral motes shed by the solid.
        let motes = fx.particles.get("prismlance.motes", ParticleOptions { capacity: 2000, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.5;
        u.end_size = 0.2;
        u.size_in = 0.06;
        u.fade_in = 0.1;
        u.fade_out = 0.45;

        // Sparks: the split, the crack and the impact.
        let sparks = fx.particles.get("prismlance.sparks", ParticleOptions { capacity: 2400, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.5;
        u.end_size = 0.25;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        // Dust off the floor where the fan meets.
        let dust = fx.particles.get("prismlance.dust", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 1.8;
        u.end_size = 2.6;
        u.size_in = 0.12;
        u.fade_in = 0.16;
        u.fade_out = 0.32;

        Prismlance {
            lance,
            prism,
            fan,
            chips,
            motes,
            sparks,
            dust,
            mote_emitter: RateEmitter::new(0.0),
            seed: 0.0,
            child_count: 1,
            split_at: -1.0,
            crack_at: -1.0,
            light_pulse: 0.0,
            light_pulse_speed: 1.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.child_count + self.chips.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// A slow breath, not a stutter.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - self.light_pulse * (0.5 - 0.5 * (c.age * self.light_pulse_speed * TAU).cos())
    }

    /// The front stays in the hand until the lance has wound up.
    fn advance(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) -> bool {
        let wind = s.charge.max(0.0);
        if c.age < wind {
            return false;
        }
        let speed = s.speed * fx.g.speed;
        let since = c.age - wind;
        c.front += speed * ease::out_quad(saturate(since / 0.06)) * dt;
        let previous = c.u;
        c.u = saturate(c.front / c.length);
        c.position = c.point_at(c.u);
        c.u >= 1.0 && previous < 1.0
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.chips.clear(fx);
        self.split_at = -1.0;
        self.crack_at = -1.0;
        self.seed = fx.rand() * 100.0;
        self.lance.set_visible(fx, true);
        fx.shapes.get_mut(self.prism).visible = true;
        fx.shapes.get_mut(self.fan).visible = true;
        self.sync(s, c, fx, 1.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        // The split is polled against the live fraction, so moving the solid moves the moment.
        if self.split_at < 0.0 && c.u >= prism_fraction(s) && c.u > 0.0 {
            self.split_at = c.age;
            self.split_fx(s, c, fx);
        }
        self.sync(s, c, fx, 1.0);

        // The light rides the front along the light's own path, turning the corner at the solid.
        c.position = if c.u <= 0.0 { hand_point(s, c) } else { path_point(s, c, c.u) };

        self.shed_fx(s, c, fx, dt, if c.u <= 0.0 { 0.5 } else { 1.0 });

        let shake = if c.u <= 0.0 { s.charge_shake * charge(s, c) } else { s.rumble };
        fx.rumble(shake * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = impact_point(s, c);
        let target = c.point_at(1.0);

        // The shell where the children meet again.
        fx.burst(
            BurstMode::Air,
            position,
            BurstOptions {
                radius: s.burst_size * 0.2,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.65,
                intensity: s.burst_intensity,
                opacity: 0.9,
                fresnel: 1.7,
                displace: 0.5,
                squash: 0.85,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring across the floor, and the pale burn under it.
        fx.decal(DecalType::Shockwave, target, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.55, width: 0.045, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });
        let scorch = s.scorch_radius * fx.rand_range(1.6, 2.4);
        fx.decal(DecalType::Scorch, target, DecalOptions { radius: scorch, life: s.scorch_life, intensity: s.scorch_intensity, color_a: Some(s.color_scorch), color_b: Some(s.color_ember), height: 0.015, ..default() });

        // Sparks out of the meeting point, dust off the floor under it.
        let direction = (c.direction * 0.45).with_y(0.7).normalize();
        fx.emit(
            self.sparks,
            (s.burst_sparks * g.particle_count).round() as usize,
            Emit { position, radius: 0.28, anchor: None, direction: Some(direction), speed: s.spark_speed * 2.0, speed_variance: 0.85, spread: 1.0, inherit: None, size: 0.2, size_variance: 0.8, life: s.spark_lifetime * 1.4, life_variance: 0.6, spin: 0.0, tint: None },
        );
        // The reference reuses the sparks' emit, so its variances carry over.
        fx.emit(
            self.dust,
            (s.burst_dust * g.particle_count).round() as usize,
            Emit { position: target, radius: s.scorch_radius * 2.0, anchor: None, direction: Some(Vec3::Y), speed: s.dust_speed * 2.0, speed_variance: 0.85, spread: 1.0, inherit: None, size: 1.3, size_variance: 0.8, life: s.dust_lifetime * 1.2, life_variance: 0.6, spin: 0.4, tint: None },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // The crack fires on the hold's end, so a longer lifetime keeps the solid whole longer.
        if t >= 1.0 && self.crack_at < 0.0 {
            self.crack_at = c.age;
            self.crack_fx(s, c, fx);
        }
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);

        c.position = path_point(s, c, 1.0);
        self.shed_fx(s, c, fx, dt, fade * if t <= 1.0 { 0.7 } else { 0.25 });
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.child_count = 1;
        self.chips.clear(fx);
        self.lance.set_visible(fx, false);
        fx.shapes.get_mut(self.prism).visible = false;
        fx.shapes.get_mut(self.fan).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Prismlance>("prismlance");
}
