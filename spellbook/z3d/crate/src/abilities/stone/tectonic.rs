//! Tectonic Slam: the ground is hit once, and then it tears (the reference's
//! `TectonicAbility`).
//!
//! A shock front runs out along the floor to the aimed circle; at the slam five fissures whip out
//! from that point to the boundary at different speeds, each with a wave of dust riding just
//! behind its own tip. The floor of every crack opens white and cools to basalt on its own
//! clock, blocks of crust are shouldered up along the lips as each tip passes, and a pressure
//! ring goes out with the fastest crack and reaches the boundary on the same frame it does.
//!
//! A cast keeps only dice and a timestamp: a seed, a spin, each arm's unitless walk and the
//! moment of the slam. Every metre, radian and second is read from the settings each frame.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::geometry::{AsteroidOptions, asteroid_triangles, flat_mesh};
use crate::materials::tectonic::{FissurePass, FissureStrip, MAX_FISSURE_ARMS, TectonicRubbleU, TectonicU, fissure_shape, rubble_shape};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Tectonic as Settings};
use crate::shell_block;
use crate::uniforms::Uniforms;
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};

/// Samples along one main arm, centre to boundary.
const ARM_NODES: usize = 64;
/// Samples along one fork.
const FORK_NODES: usize = 18;
/// Forks hung off each arm (the `forks` setting culls them).
const FORKS_PER_ARM: usize = 2;
/// Blocks of crust shouldered up along the lips.
const MAX_LIPS: usize = 40;
/// Where an arm leaves the middle, as a share of the footprint.
const START_REACH: f32 = 0.05;

/// Which arm gets which speed, as a 0..1 dice: index 0 is always the fastest and index 1 the
/// slowest, so the network always has an arm at each end of the spread (the ring is timed
/// against the fastest). The rest are a low-discrepancy spread, not an even ramp.
const SPEED_ORDER: [f32; 8] = [1.0, 0.0, 0.62, 0.28, 0.85, 0.14, 0.46, 0.74];

/// A block of crust: dice only (its metres come from the settings).
#[derive(Clone, Copy, Default)]
struct LipRecord {
    arm: usize,
    /// 0..1 out along its arm.
    reach: f32,
    /// Which lip it was levered onto.
    side: f32,
    /// 0..1 of a turn.
    yaw: f32,
    size: f32,
    flat: f32,
    /// 0..1 how far outside the crack's edge.
    offset: f32,
}

pub struct Tectonic {
    /// The underglow under the gash.
    glow: ShapeId,
    gash: ShapeId,
    strip: FissureStrip,
    rubble: ShapeId,
    rock: Vec<Vec3>,
    ring: Shell,
    dust: ParticleId,
    grit: ParticleId,
    embers: ParticleId,
    dust_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    ember_emitter: RateEmitter,
    mark_emitter: RateEmitter,
    /// 0..1; the shader turns it into the fan's bearing.
    spin: f32,
    seed: f32,
    /// When the slam landed (the cast's age), or -1 while the front is on its way.
    slam_time: f32,
    lips_drawn: usize,
    lip_count: usize,
    mark_arm: usize,
    /// Per-arm dice, rolled each cast.
    bear_jitter: [f32; MAX_FISSURE_ARMS],
    /// Each arm's angular walk, and its derivative.
    wander: Vec<f32>,
    wander_rate: Vec<f32>,
    lips: [LipRecord; MAX_LIPS],
    centre: Vec3,
    /// The light's settings, as last read.
    light_breath: f32,
    light_floor: f32,
    ember_cool: f32,
}

/// The live footprint, metres.
fn radius(s: &Settings) -> f32 {
    s.zone_radius.max(0.2)
}

/// Metres a second of reach for one arm, given its speed dice.
fn speed_of(s: &Settings, g: &SpellbookSettings, dice: f32) -> f32 {
    let base = s.fissure_speed.max(0.2) * g.speed.max(0.05);
    base * (1.0 + s.speed_spread.max(0.0) * dice)
}

/// Seconds the fastest arm, and so the ring, takes to reach the rim.
fn fast_arrival(s: &Settings, g: &SpellbookSettings) -> f32 {
    radius(s) / speed_of(s, g, 1.0)
}

/// Seconds the slowest arm takes.
fn slow_arrival(s: &Settings, g: &SpellbookSettings) -> f32 {
    radius(s) / speed_of(s, g, 0.0)
}

fn live_arms(s: &Settings) -> usize {
    (s.arms.round() as i64).clamp(1, MAX_FISSURE_ARMS as i64) as usize
}

impl Tectonic {
    /// Seconds since the slam.
    fn slam_age(&self, c: &CastCtx) -> f32 {
        if self.slam_time < 0.0 { 0.0 } else { (c.age - self.slam_time).max(0.0) }
    }

    /// The propagation, 0..1, against the slowest arm.
    fn propagation(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        saturate(self.slam_age(c) / slow_arrival(s, g).max(0.02))
    }

    /// Rolls a fresh network: everything here is unitless.
    fn generate(&mut self, fx: &mut Fx) {
        let dr = (1.0 - START_REACH) / (ARM_NODES - 1) as f32;
        self.strip.clear();

        for arm in 0..MAX_FISSURE_ARMS {
            self.bear_jitter[arm] = fx.rand_range(-1.0, 1.0);
            let speed01 = SPEED_ORDER[arm];
            let base = arm * ARM_NODES;

            // The angular walk: a steady curvature plus a smoothed stagger, pulled back towards
            // the launch bearing each step so an arm drives out instead of curling round.
            let curvature = fx.rand_range(-1.0, 1.0);
            let mut rate = curvature;
            let mut walk = 0.0;
            for i in 0..ARM_NODES {
                self.wander[base + i] = walk;
                rate = (rate + fx.rand_range(-0.45, 0.45)).clamp(-3.0, 3.0);
                rate = lerp(rate, curvature, 0.08);
                walk = walk * 0.94 + rate * dr;
            }
            // The walk's own derivative, by central difference.
            for i in 0..ARM_NODES {
                let lo = i.saturating_sub(1);
                let hi = (i + 1).min(ARM_NODES - 1);
                let span = (hi - lo) as f32 * dr;
                self.wander_rate[base + i] = if span > 1e-6 { (self.wander[base + hi] - self.wander[base + lo]) / span } else { 0.0 };
            }

            // The arm, pinched where it leaves the middle and needled at the rim.
            let mut jitter: f32 = 1.0;
            let arm_first = self.strip.nodes();
            for i in 0..ARM_NODES {
                let reach = START_REACH + i as f32 * dr;
                jitter = (jitter + fx.rand_range(-0.16, 0.16)).clamp(0.6, 1.45);
                let tip = saturate((1.0 - reach) / 0.16).powf(0.55);
                let root = saturate((reach - START_REACH) / 0.07).powf(0.5);
                self.strip.push([reach, 0.0, 0.0], [self.wander[base + i], self.wander_rate[base + i], reach, jitter * tip * root], [arm as f32, self.bear_jitter[arm], 0.0, speed01], 0.0);
            }
            let last = self.strip.nodes();
            self.strip.stitch(arm_first, last);

            // Forks, hung off it in its own frame, 30 to 70 degrees off the parent.
            for f in 0..FORKS_PER_ARM {
                let anchor = fx.rand_range(ARM_NODES as f32 * 0.28, ARM_NODES as f32 * 0.82).floor() as usize;
                let anchor_reach = START_REACH + anchor as f32 * dr;
                let sign = if fx.rand() < 0.5 { 1.0 } else { -1.0 };
                let phi = sign * fx.rand_range(0.52, 1.22);
                let (sin, cos) = phi.sin_cos();
                let span = fx.rand_range(0.16, 0.34);
                let rank = (f * MAX_FISSURE_ARMS + arm + 1) as f32 / (FORKS_PER_ARM * MAX_FISSURE_ARMS) as f32;
                let fork_first = self.strip.nodes();
                for j in 0..FORK_NODES {
                    let t = j as f32 / (FORK_NODES - 1) as f32;
                    let travelled = t * span;
                    let width = 0.62 * (1.0 - t * 0.25) * fx.rand_range(0.8, 1.2);
                    self.strip.push(
                        [anchor_reach, cos * travelled, sin * travelled],
                        [self.wander[base + anchor], self.wander_rate[base + anchor], anchor_reach + travelled, width],
                        [arm as f32, self.bear_jitter[arm], t.max(1e-3), speed01],
                        rank,
                    );
                }
                let last = self.strip.nodes();
                self.strip.stitch(fork_first, last);
            }
        }

        let mesh = self.strip.mesh();
        fx.shapes.get_mut(self.glow).set_mesh(mesh.clone());
        fx.shapes.get_mut(self.gash).set_mesh(mesh);

        // Where the crust gets levered up.
        let mut lip = 0;
        let stride = 3usize.max((ARM_NODES - 10) / MAX_LIPS.div_ceil(MAX_FISSURE_ARMS));
        for arm in 0..MAX_FISSURE_ARMS {
            if lip >= MAX_LIPS {
                break;
            }
            let mut i = 6;
            while i < ARM_NODES - 2 && lip < MAX_LIPS {
                let side = if i % (stride * 2) == 6 % (stride * 2) { 1.0 } else { -1.0 };
                let (yaw, size, flat, offset) = (fx.rand(), fx.rand(), fx.rand(), fx.rand());
                self.lips[lip] = LipRecord { arm, reach: START_REACH + i as f32 * dr, side, yaw, size, flat, offset };
                lip += 1;
                i += stride;
            }
        }
        self.lip_count = lip;
    }

    /// Where arm `arm` is at `reach` (0..1 of the footprint), and which way it heads there: the
    /// first half of the fissure shader's vertex stage, so the dust lands on the crack.
    fn arm_frame(&self, s: &Settings, g: &SpellbookSettings, arm: usize, reach: f32) -> (Vec3, Vec3) {
        let arms = live_arms(s) as f32;
        let radius = radius(s);

        let f = saturate((reach - START_REACH) / (1.0 - START_REACH)) * (ARM_NODES - 1) as f32;
        let i0 = (f.floor() as usize).min(ARM_NODES - 1);
        let i1 = (i0 + 1).min(ARM_NODES - 1);
        let k = f - i0 as f32;
        let base = arm * ARM_NODES;
        let walk = lerp(self.wander[base + i0], self.wander[base + i1], k);
        let rate = lerp(self.wander_rate[base + i0], self.wander_rate[base + i1], k);

        let wander = s.wander * g.randomness;
        let bearing = self.spin * TAU + ((arm as f32 + 0.5) / arms) * TAU + self.bear_jitter[arm] * s.arm_jitter;
        let theta = bearing + walk * wander;
        let d_theta = rate * wander;
        let (sin, cos) = theta.sin_cos();

        let point = Vec3::new(self.centre.x + cos * reach * radius, s.fissure_height, self.centre.z + sin * reach * radius);
        let mut tangent = Vec3::new(cos - reach * d_theta * sin, 0.0, sin + reach * d_theta * cos);
        if tangent.length_squared() < 1e-8 {
            tangent = Vec3::new(cos, 0.0, sin);
        }
        (point, tangent.normalize())
    }

    /// How far arm `arm`'s tip has got, 0..1 of the footprint.
    fn tip_reach(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings, arm: usize) -> f32 {
        saturate(self.slam_age(c) * speed_of(s, g, SPEED_ORDER[arm]) / radius(s))
    }

    /// Feeds both fissure passes, the rubble, the ring and the particle systems. `fade`: 1 while
    /// the ground is open, to 0 as it settles.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.centre = c.point_at(1.0).with_y(0.0);
        self.light_breath = s.light_breath;
        self.light_floor = s.light_floor;
        self.ember_cool = s.ember_cool;

        let slammed = self.slam_time >= 0.0;
        for (id, pass) in [(self.glow, FissurePass::Underglow), (self.gash, FissurePass::Gash)] {
            let underglow = pass == FissurePass::Underglow;
            let shape = fx.shapes.get_mut(id);
            TectonicU {
                pass: pass as u8 as f32,
                centre: self.centre.with_y(s.fissure_height),
                radius: radius(s),
                age: self.slam_age(c),
                spin: self.spin * TAU,
                arms: live_arms(s) as f32,
                arm_jitter: s.arm_jitter,
                wander: s.wander * g.randomness,
                speed_min: s.fissure_speed.max(0.2) * g.speed,
                speed_max: (s.fissure_speed * (1.0 + s.speed_spread.max(0.0))).max(0.2) * g.speed,
                width: s.fissure_width,
                width_scale: if underglow { s.glow_width } else { 1.0 },
                open_lag: s.open_lag,
                fork_frac: s.forks,
                fork_length: s.fork_length,
                fade,
                seed: self.seed,
                tip_feather: s.tip_feather,
                heat: s.ember_heat * g.shader_intensity,
                cool: s.ember_cool,
                pulse: s.ember_pulse,
                flicker: s.ember_flicker,
                tip_flash: s.tip_flash,
                grain: s.fissure_grain * g.noise_strength,
                pass_opacity: if underglow { s.glow_opacity } else { s.gash_opacity } * g.opacity,
                global_glow: g.glow,
                shader_intensity: g.shader_intensity,
                color_seam: s.color_seam,
                color_red: s.color_magma,
                color_ember: s.color_ember,
                color_hot: s.color_hot,
            }
            .set(shape);
            shape.visible = slammed && fade > 0.002;
            // Sorted from the middle of the footprint: the underglow under the gash.
            shape.transform.translation = self.centre;
        }

        self.pose_lips(s, c, fx, fade);
        self.sync_ring(s, c, fx, fade);

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;

        let embers = fx.particles.sys(self.embers);
        embers.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        embers.u.gravity = Vec3::new(0.0, s.ember_rise, 0.0);
        embers.u.size_scale = s.ember_size * g.particle_size * 7.0;
        embers.u.life_scale = s.ember_lifetime * 0.5 * g.particle_lifetime;
        embers.u.speed_scale = g.particle_speed;
        embers.u.opacity = g.opacity;
        embers.u.glow = s.ember_glow * g.glow;
        embers.u.turbulence = s.ember_turbulence * g.turbulence;
    }

    /// Places every block of crust from the live settings, as one mesh.
    fn pose_lips(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        // The blocks drop back into the lip as the cracks close.
        let sink = ease::in_cubic(saturate(1.0 - fade));
        let arms = live_arms(s);
        let mut triangles = Vec::new();

        for record in &self.lips[..self.lip_count] {
            // Rubble of an arm the setting has culled isn't drawn.
            let live = record.arm < arms;
            let behind = self.slam_age(c) * speed_of(s, g, SPEED_ORDER[record.arm]) - record.reach * radius(s);
            let emerge = if live { saturate(behind / s.rubble_emerge.max(0.05)) } else { 0.0 };
            if emerge <= 0.001 {
                continue;
            }
            let size = s.rubble_size * lerp(0.55, 1.35, record.size) * (1.0 + record.flat * 0.2 * g.randomness);
            let (point, tangent) = self.arm_frame(s, g, record.arm, record.reach);
            let out = s.fissure_width * 0.55 + record.offset * s.rubble_spread + size * 0.15;
            // The crack's lateral is the tangent turned a quarter turn in the floor plane. Sunk
            // well in, so only the top ridge breaks the surface.
            let position = Vec3::new(point.x - tangent.z * out * record.side, -size * lerp(0.3, 0.6, record.flat) - sink * (size * 2.0 + 0.4), point.z + tangent.x * out * record.side);
            let grow = ease::out_back(emerge.min(1.0));
            let scale = Vec3::new(size * grow, size * lerp(0.45, 0.85, record.flat) * grow, size * 0.8 * grow);
            let spin = Quat::from_rotation_y(record.yaw * TAU);
            triangles.extend(self.rock.iter().map(|p| position + spin * (*p * scale)));
        }

        self.lips_drawn = self.lip_count;
        let shape = fx.shapes.get_mut(self.rubble);
        shape.visible = !triangles.is_empty();
        if !triangles.is_empty() {
            shape.set_mesh(flat_mesh(&triangles));
        }
        TectonicRubbleU { color: s.color_rubble }.set(shape);
    }

    /// The pressure ring: its clock is the fastest arm's arrival and its end radius the
    /// footprint, so it lands on the rim with the fastest crack whatever the settings.
    fn sync_ring(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let arrival = fast_arrival(s, fx.g).max(0.02);
        let slam_age = self.slam_age(c);
        let mut block = shell_block!(s, ring);
        block.radius_end = radius(s) * s.ring_reach;
        // It dies the moment it lands on the rim.
        let fade = fade * (1.0 - saturate((slam_age - arrival) / s.ring_fade.max(0.05)));
        let state = ShellState { origin: Some(self.centre), axis: Some(Vec3::Y), side: Some(c.side), span: 0.0, t: saturate(slam_age / arrival), fade, seed: self.seed };
        self.ring.sync(fx, &block, &state);
        self.ring.set_visible(fx, self.slam_time >= 0.0 && fade > 0.004);
    }

    /// The stamp at the caster's feet as the shock front leaves.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let pos = (c.origin + c.direction * s.hand_forward).with_y(0.1);
        fx.burst(BurstMode::Earth, pos, BurstOptions {
            radius: s.muzzle_size * 0.25,
            end_radius: s.muzzle_size * g.explosion_intensity,
            life: 0.5,
            intensity: s.muzzle_intensity,
            opacity: 0.7,
            fresnel: 1.2,
            displace: 0.6,
            squash: 0.45,
            color_a: Some(s.color_dust_b),
            color_b: Some(s.color_dust_a),
            color_c: Some(s.color_rubble),
            ..default()
        });
        let direction = (c.direction * 0.5).with_y(0.7).normalize();
        fx.emit(self.grit, (14.0 * g.particle_count).round() as usize, Emit {
            position: pos,
            radius: 0.3,
            direction: Some(direction),
            speed: s.grit_speed * 0.7,
            speed_variance: 0.8,
            spread: 0.9,
            size: 0.1,
            size_variance: 0.7,
            life: s.grit_lifetime * 0.7,
            life_variance: 0.5,
            spin: 8.0,
            ..default()
        });
        c.light_boost = s.light_intensity * 0.35 * g.explosion_intensity;
    }

    /// Dust kicked up under the shock front on its way to the circle.
    fn front_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let count = (self.dust_emitter.tick(dt, s.dust_rate * 0.25, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        fx.emit(self.dust, count, Emit {
            position: c.position.with_y(0.1),
            radius: 0.45,
            direction: Some(Vec3::Y),
            speed: s.dust_speed * 0.6,
            speed_variance: 0.7,
            spread: 1.0,
            size: 0.6,
            size_variance: 0.5,
            life: s.dust_lifetime * 0.7,
            life_variance: 0.4,
            spin: 0.4,
            ..default()
        });
    }

    /// The wave riding behind each tip, chips off the tearing edge, embers out of the open
    /// crack and dust rings dropped behind the tips. `scale`: thinned once the arms have landed.
    fn tip_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let arms = live_arms(s);
        let lag = s.dust_lag / radius(s);

        let dust_total = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        let grit_total = (self.grit_emitter.tick(dt, s.grit_rate * scale, g) as f32 * g.particle_count).round() as usize;
        let ember_total = (self.ember_emitter.tick(dt, s.ember_rate * scale, g) as f32 * g.particle_count).round() as usize;

        for arm in 0..arms {
            let tip = self.tip_reach(s, c, g, arm);
            // A tip that has reached the boundary stops throwing anything.
            let running = if tip < 1.0 { 1 } else { 0 };
            let behind = START_REACH.max(tip - lag);

            let dust = (dust_total / arms) * running;
            if dust > 0 {
                let (point, tangent) = self.arm_frame(s, g, arm, behind);
                let flip = if arm % 2 == 0 { 1.0 } else { -1.0 };
                // Off the lip, with a little lift: a bow wave, not a plume.
                let direction = Vec3::new(-tangent.z * flip, s.dust_lift, tangent.x * flip).normalize();
                fx.emit(self.dust, dust, Emit {
                    position: point.with_y(s.dust_height),
                    radius: s.fissure_width * 1.6 + 0.1,
                    direction: Some(direction),
                    speed: s.dust_speed,
                    speed_variance: 0.75,
                    spread: 0.85,
                    size: 0.7,
                    size_variance: 0.5,
                    life: s.dust_lifetime,
                    life_variance: 0.4,
                    spin: 0.5,
                    ..default()
                });
            }

            let grit = (grit_total / arms) * running;
            if grit > 0 {
                let (point, tangent) = self.arm_frame(s, g, arm, tip);
                fx.emit(self.grit, grit, Emit {
                    position: point.with_y(0.05),
                    radius: s.fissure_width * 0.8,
                    direction: Some(Vec3::new(tangent.x * 0.35, 1.0, tangent.z * 0.35).normalize()),
                    speed: s.grit_speed,
                    speed_variance: 0.8,
                    spread: 0.7,
                    size: 0.1,
                    size_variance: 0.75,
                    life: s.grit_lifetime,
                    life_variance: 0.5,
                    spin: 9.0,
                    ..default()
                });
            }

            let ember = ember_total / arms;
            if ember > 0 {
                // Off the open crack behind the tip, not the tip itself.
                let at = START_REACH.max(tip * (0.15 + 0.7 * fx.rand()));
                let (point, _) = self.arm_frame(s, g, arm, at);
                fx.emit(self.embers, ember, Emit {
                    position: point.with_y(0.08),
                    radius: s.fissure_width * 0.7,
                    direction: Some(Vec3::Y),
                    speed: s.ember_speed,
                    speed_variance: 0.8,
                    spread: 0.9,
                    size: 0.07,
                    size_variance: 0.6,
                    life: s.ember_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                });
            }
        }

        // Dust rings dropped behind the tips.
        let marks = self.mark_emitter.tick(dt, s.mark_rate * scale, g);
        for _ in 0..marks {
            self.mark_arm = (self.mark_arm + 1) % arms;
            let tip = self.tip_reach(s, c, g, self.mark_arm);
            if tip >= 1.0 {
                continue;
            }
            let (point, _) = self.arm_frame(s, g, self.mark_arm, START_REACH.max(tip - lag * 0.5));
            let radius = s.mark_radius * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::DustRing, point, DecalOptions { radius, life: s.mark_life, intensity: s.mark_intensity, color_a: Some(s.color_dust_b), color_b: Some(s.color_dust_a), height: 0.012, ..default() });
        }
    }

    /// The slam: one punch, and everything the impact throws.
    fn centre_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let centre = c.point_at(1.0).with_y(0.0);
        let pos = centre.with_y(0.3);

        // The ball of dust punched out of the floor.
        fx.burst(BurstMode::Earth, pos, BurstOptions {
            radius: s.slam_size * 0.3,
            end_radius: s.slam_size * g.explosion_intensity,
            life: 0.85,
            intensity: s.slam_intensity,
            opacity: 0.85,
            fresnel: 1.1,
            displace: 0.7,
            squash: 0.45,
            color_a: Some(s.color_dust_b),
            color_b: Some(s.color_dust_a),
            color_c: Some(s.color_ember),
            ..default()
        });

        // The star of cracks under the point of impact, and the dust it sits in.
        fx.decal(DecalType::Crack, centre, DecalOptions {
            radius: radius(s) * s.star_radius,
            life: s.star_life,
            width: s.star_width,
            intensity: s.star_intensity,
            color_a: Some(s.color_seam),
            color_b: Some(s.color_ember),
            height: 0.014,
            ..default()
        });
        fx.decal(DecalType::DustRing, centre, DecalOptions {
            radius: radius(s) * s.slam_dust,
            life: s.mark_life * 1.6,
            intensity: s.mark_intensity,
            color_a: Some(s.color_dust_a),
            color_b: Some(s.color_dust_b),
            height: 0.01,
            ..default()
        });

        // Chips and dust thrown straight up out of the middle.
        let chips = Emit {
            position: pos,
            radius: radius(s) * 0.18,
            direction: Some(Vec3::Y),
            speed: s.grit_speed * 1.6,
            speed_variance: 0.85,
            spread: 0.85,
            size: 0.14,
            size_variance: 0.8,
            life: s.grit_lifetime * 1.3,
            life_variance: 0.5,
            spin: 11.0,
            ..default()
        };
        fx.emit(self.grit, (s.slam_grit * g.particle_count).round() as usize, chips);
        fx.emit(self.dust, (s.slam_dust_count * g.particle_count).round() as usize, Emit { radius: radius(s) * 0.3, speed: s.dust_speed * 1.8, spread: 1.0, size: 1.2, life: s.dust_lifetime * 1.2, spin: 0.6, ..chips });

        // A punch, and only a punch: the rest of the shake climbs with the cracks.
        fx.shake(s.slam_shake * g.explosion_intensity);
        fx.flash(s.color_flash, s.slam_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }
}

impl Ability for Tectonic {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The underglow is drawn under the gash.
        let mut glow = fissure_shape(FissurePass::Underglow);
        glow.depth_bias = 7.0;
        let mut gash = fissure_shape(FissurePass::Gash);
        gash.depth_bias = 9.0;
        let glow = fx.shapes.add(glow);
        let gash = fx.shapes.add(gash);
        let rubble = fx.shapes.add(rubble_shape());

        // Few cuts: heavily sliced rock rounds off into pebbles, and these are blocks of crust.
        let rock = asteroid_triangles(&AsteroidOptions { seed: 8.3, detail: 1.0, lumpiness: 0.3, noise_scale: 1.7, roughness: 0.2, cuts: 4.0, cut_depth: 0.22, craters: 2.0, ..default() });

        // A dome squashed almost flat: a ring standing on the floor with a bright seal.
        let ring = Shell::new(fx, ShellOptions { mode: ShellMode::Dome, prefix: "ring".into(), nodes: 36, sides: 72, render_order: 13.0, ..default() });

        // The wave behind each tip: not additive, it has to hide the floor.
        let dust = fx.particles.get("tectonic.dust", ParticleOptions { capacity: 3000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.2;
        u.end_size = 3.4;
        u.size_in = 0.1;
        u.fade_in = 0.12;
        u.fade_out = 0.34;

        // Chips of floor thrown up by the tearing tip.
        let grit = fx.particles.get("tectonic.grit", ParticleOptions { capacity: 2000, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.2;
        u.end_size = 0.8;
        u.fade_out = 0.72;

        // Embers lifting out of the open crack.
        let embers = fx.particles.get("tectonic.embers", ParticleOptions { capacity: 2200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(embers).u;
        u.drag = 1.5;
        u.end_size = 0.16;
        u.size_in = 0.05;
        u.fade_in = 0.07;
        u.fade_out = 0.42;

        Tectonic {
            glow,
            gash,
            strip: FissureStrip::default(),
            rubble,
            rock,
            ring,
            dust,
            grit,
            embers,
            dust_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            ember_emitter: RateEmitter::default(),
            mark_emitter: RateEmitter::default(),
            spin: 0.0,
            seed: 0.0,
            slam_time: -1.0,
            lips_drawn: 0,
            lip_count: 0,
            mark_arm: 0,
            bear_jitter: [0.0; MAX_FISSURE_ARMS],
            wander: vec![0.0; MAX_FISSURE_ARMS * ARM_NODES],
            wander_rate: vec![0.0; MAX_FISSURE_ARMS * ARM_NODES],
            lips: [LipRecord::default(); MAX_LIPS],
            centre: Vec3::ZERO,
            light_breath: 0.0,
            light_floor: 0.0,
            ember_cool: 1.0,
        }
    }

    /// The slowest arm's arrival, then the hold.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (slow_arrival(s, g) + s.hold_time * g.lifetime).max(0.2)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.settle_time.max(0.2)
    }

    fn instance_count(&self) -> usize {
        self.lips_drawn + self.ring.instance_count()
    }

    /// One slow breath, cooling with the ground on the cracks' own `ember_cool`.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let breathe = 0.86 + 0.14 * (c.age * self.light_breath).sin();
        if self.slam_time < 0.0 {
            return breathe;
        }
        breathe * (self.light_floor + (1.0 - self.light_floor) * (-self.slam_age(c) / self.ember_cool.max(0.05)).exp())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.grit_emitter.reset();
        self.ember_emitter.reset();
        self.mark_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.spin = fx.rand();
        self.slam_time = -1.0;
        self.mark_arm = 0;

        self.generate(fx);

        self.lips_drawn = 0;
        fx.shapes.get_mut(self.rubble).visible = false;
        self.ring.set_visible(fx, false);
        fx.shapes.get_mut(self.glow).visible = false;
        fx.shapes.get_mut(self.gash).visible = false;

        self.sync(s, c, fx, 1.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        c.position.y = 0.3;
        self.front_fx(s, c, fx, dt);
        fx.rumble(s.travel_rumble, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        // The one timestamp the propagation runs off.
        self.slam_time = c.age;
        self.centre_fx(s, c, fx);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);

        // The light sits in the middle of the footprint, just off the floor.
        c.position = c.point_at(1.0).with_y(s.light_height);

        self.tip_fx(s, c, fx, dt, fade * if t <= 1.0 { 1.0 } else { 0.3 });

        // The rumble climbs with the propagation, peaks as the last tip lands, then decays.
        let g = fx.g;
        let propagation = self.propagation(s, c, g);
        let ramp = if propagation < 1.0 { propagation.powf(s.shake_ramp.max(0.05)) } else { (-(self.slam_age(c) - slow_arrival(s, g)) / s.shake_decay.max(0.05)).exp() };
        fx.rumble(s.slam_rumble * ramp * fade, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.slam_time = -1.0;
        self.lips_drawn = 0;
        fx.shapes.get_mut(self.rubble).visible = false;
        self.ring.set_visible(fx, false);
        fx.shapes.get_mut(self.glow).visible = false;
        fx.shapes.get_mut(self.gash).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Tectonic>("tectonic");
}
