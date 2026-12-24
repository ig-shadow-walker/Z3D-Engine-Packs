//! Soul Tether: a chain of discrete iron links thrown down the line (the reference's
//! `SoulchainAbility`). The links are threaded on FilamentPaths' LINK catenary, spaced by arc
//! length, each turned a quarter from its neighbour; the slack snaps taut with an overshoot, the
//! links shiver, then part one at a time from the far end and fly on a closed form of the time
//! since they broke.

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::ghost_iron::{LinkGeometry, LinkInstance, ghost_iron_shape, ghost_iron_uniforms, link_geometry, links_mesh};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Soulchain as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths};

const TAU: f32 = std::f32::consts::TAU;
const PI: f32 = std::f32::consts::PI;

/// The most links.
const MAX_LINKS: usize = 56;
/// Samples in the arc-length table.
const ARC_SAMPLES: usize = 48;
/// Iron fragments a break may throw in one frame.
const MAX_BREAKS_PER_FRAME: usize = 8;

/// The reference's `hash11`, in double precision as it computes it.
fn hash11(n: f32) -> f32 {
    let s = (n as f64 * 127.1).sin() * 43_758.545_312_3;
    (s - s.floor()) as f32
}

pub struct Soulchain {
    paths: FilamentPaths,
    links: ShapeId,
    link: LinkGeometry,
    built_length: f32,
    built_width: f32,
    built_bar: f32,
    shards: ParticleId,
    motes: ParticleId,
    haze: ParticleId,
    mote_emitter: RateEmitter,
    haze_emitter: RateEmitter,
    seed: f32,
    /// Four dice per link slot: throw bearing, pitch, spin axis, phase.
    dice: [f32; MAX_LINKS * 4],
    link_seeds: [f32; MAX_LINKS],
    /// `age` at which the chain went taut, or -1.
    taut_at: f32,
    /// `age` at which links began to part, or -1.
    break_at: f32,
    /// How many breaks have already thrown their shards.
    broken_seen: usize,
    count: usize,
    broken: usize,
    /// Metres of sag this frame, read by the links and the strip alike.
    sag: f32,
    arc: [f32; ARC_SAMPLES + 1],
    from: Vec3,
    to: Vec3,
    dir: Vec3,
    n1: Vec3,
    instances: Vec<LinkInstance>,
    pulse_speed: f32,
}

impl Soulchain {
    /// Where the chain leaves the caster's hand.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// How much of the throw has been paid out, 0..1.
    fn throw(c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel { c.u.max(0.001) } else { 1.0 }
    }

    /// Both anchors, the chain's own frame (as the shader's) and this frame's sag. The sag
    /// overshoots on the snap, so it's driven in metres and the strip is handed `taut = 0`.
    fn resolve_chain(&mut self, s: &Settings, c: &CastCtx) {
        let paid = Self::throw(c);
        self.from = Self::hand_point(s, c);
        self.to = c.point_at(paid).with_y(lerp(s.hand_height, s.end_height, paid));

        let d = self.to - self.from;
        let span = d.length().max(1e-4);
        self.dir = d / span;
        let up = if self.dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        self.n1 = self.dir.cross(up).normalize();

        let taut = if self.taut_at < 0.0 { 0.0 } else { ease::out_back(saturate((c.age - self.taut_at) / s.taut_time.max(0.02))) };
        // Scaled by the throw: the droop belongs to how much chain is in the air.
        self.sag = paid * (s.chain_sag + (s.chain_sag_held - s.chain_sag) * taut);
    }

    /// A point on the chain at `t` (0 the hand, 1 the far anchor): the shader's LINK curve, sway
    /// and all.
    fn chain_point(&self, s: &Settings, t: f32, time: f32) -> Vec3 {
        let mut out = self.from.lerp(self.to, t);
        let k = s.chain_curve.max(0.01);
        let ck = k.cosh();
        let bow = (ck - (k * (2.0 * t - 1.0)).cosh()) / (ck - 1.0).max(1e-4);
        out.y -= self.sag * bow;
        let sway = (time * s.chain_swing_speed + self.seed).sin() * s.chain_swing * (t * PI).sin();
        out + self.n1 * sway
    }

    /// The unit tangent at `t`, by a central difference on the same curve.
    fn chain_tangent(&self, s: &Settings, t: f32, time: f32) -> Vec3 {
        let h = 0.004;
        let d = self.chain_point(s, (t + h).clamp(0.0, 1.0), time) - self.chain_point(s, (t - h).clamp(0.0, 1.0), time);
        if d.length_squared() > 1e-12 { d.normalize() } else { self.dir }
    }

    /// Walks the curve and fills the arc-length table; returns its total in metres.
    fn measure_chain(&mut self, s: &Settings, time: f32) -> f32 {
        let mut prev = self.chain_point(s, 0.0, time);
        self.arc[0] = 0.0;
        for i in 1..=ARC_SAMPLES {
            let p = self.chain_point(s, i as f32 / ARC_SAMPLES as f32, time);
            self.arc[i] = self.arc[i - 1] + p.distance(prev);
            prev = p;
        }
        self.arc[ARC_SAMPLES]
    }

    /// The curve parameter `m` metres along the chain.
    fn t_at_arc(&self, m: f32) -> f32 {
        let total = self.arc[ARC_SAMPLES];
        if !(m > 0.0) || !(total > 1e-5) {
            return 0.0;
        }
        if m >= total {
            return 1.0;
        }
        let mut i = 1;
        while i < ARC_SAMPLES && self.arc[i] < m {
            i += 1;
        }
        let (lo, hi) = (self.arc[i - 1], self.arc[i]);
        let f = if hi > lo { (m - lo) / (hi - lo) } else { 0.0 };
        (i as f32 - 1.0 + f) / ARC_SAMPLES as f32
    }

    fn spacing(&self, s: &Settings) -> f32 {
        (self.built_length * (1.0 - s.link_overlap.clamp(0.0, 0.9))).max(0.02)
    }

    /// Rebuilds the link when one of its three dimensions has moved.
    fn sync_link_geometry(&mut self, s: &Settings) {
        let length = s.link_length.max(0.02);
        let width = s.link_width.clamp(0.01, length * 0.98);
        let bar = s.link_thickness.clamp(0.002, width * 0.9);
        if (length - self.built_length).abs() < 1e-5 && (width - self.built_width).abs() < 1e-5 && (bar - self.built_bar).abs() < 1e-6 {
            return;
        }
        self.built_length = length;
        self.built_width = width;
        self.built_bar = bar;
        self.link = link_geometry(length, width, bar);
    }

    /// Threads the links along the curve.
    fn sync_links(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let time = fx.time;
        self.sync_link_geometry(s);
        let arc_length = self.measure_chain(s, time);

        // The link count falls out of the arc length: a deeper droop is a longer chain.
        let spacing = self.spacing(s);
        let count = ((arc_length / spacing).floor() as usize).clamp(1, MAX_LINKS);
        self.count = count;

        let break_age = if self.break_at < 0.0 { -1.0 } else { (c.age - self.break_at).max(0.0) };
        let break_step = 1.0 / s.break_rate.max(0.1);
        self.broken = if break_age < 0.0 { 0 } else { ((break_age / break_step).floor().max(0.0) as usize).min(count) };

        // The rattle dies away once the chain hangs still; full while it's thrown.
        let settled = if self.taut_at < 0.0 { 0.0 } else { (c.age - self.taut_at).max(0.0) };
        let jangle = if self.taut_at < 0.0 { 1.0 } else { (-s.rattle_decay * settled).exp() };
        let rattle = s.rattle_amp * jangle * g.randomness;
        let shiver = s.rattle_sway * jangle * g.randomness;
        let life = s.break_life.max(0.05);

        self.instances.clear();
        for i in 0..count {
            let t = self.t_at_arc((i as f32 + 0.5) * spacing);
            let mut pos = self.chain_point(s, t, time);
            let tan = self.chain_tangent(s, t, time);

            // The section frame, off the chain's own n1, so the twist keeps its phase as it bends.
            let mut ax = self.n1 - tan * self.n1.dot(tan);
            ax = if ax.length_squared() > 1e-8 { ax.normalize() } else { Vec3::Y.cross(tan).normalize() };
            let ay = tan.cross(ax).normalize();

            let phase = self.dice[i * 4 + 3] * TAU;
            let roll = i as f32 * s.link_twist + rattle * (time * s.rattle_rate + phase).sin();

            // z is the hole's normal, x the long axis along the chain.
            let az = ax * roll.cos() + ay * roll.sin();
            let ax = tan;
            let ay = az.cross(ax).normalize();

            pos += az * (shiver * (time * s.rattle_rate * 0.63 + phase * 1.7).sin());

            // 0 is the far end: the first to let go.
            let j = (count - 1 - i) as f32;
            let free_for = if break_age < 0.0 { -1.0 } else { break_age - j * break_step };

            let (axes, broke) = if free_for <= 0.0 {
                ([ax, ay, az], -1.0)
            } else if free_for >= life {
                // Gone: collapsed to a point rather than shuffling the stations.
                ([Vec3::ZERO; 3], 1.0)
            } else {
                // A closed form against the live settings.
                let bearing = self.dice[i * 4] * TAU;
                let pitch = (self.dice[i * 4 + 1] - 0.5) * s.break_spread;
                let mut axis = az * bearing.cos() + ay * bearing.sin() + ax * pitch;
                axis = if axis.length_squared() > 1e-8 { axis.normalize() } else { az };
                pos += axis * (s.break_speed * free_for);
                pos.y += 0.5 * s.break_gravity * free_for * free_for;
                let rot = Quat::from_axis_angle(axis, s.break_spin * free_for);
                ([rot * ax, rot * ay, rot * az], free_for / life)
            };

            let station = if count > 1 { i as f32 / (count - 1) as f32 } else { 0.0 };
            self.instances.push(LinkInstance { axes, position: pos, station, seed: self.link_seeds[i], broke });
        }

        let opacity = saturate(s.link_opacity * fade * g.opacity);
        let shape = fx.shapes.get_mut(self.links);
        shape.set_mesh(links_mesh(&self.link, &self.instances));
        ghost_iron_uniforms(s, g, opacity).set(shape);
        shape.transform.translation = Vec3::ZERO;
        shape.visible = fade > 0.02 && s.link_opacity > 0.001;
    }

    /// The spirit thread the links are strung on, and the fray at the broken end.
    fn sync_tether(&mut self, s: &Settings, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let time = fx.time;
        let look = FilamentLook {
            width: s.tether_width,
            glow_width: s.tether_glow_width,
            glow_opacity: s.tether_glow_opacity,
            jitter: s.tether_jitter,
            jitter_scale: s.tether_jitter_scale,
            octaves: s.tether_octaves,
            jitter_falloff: s.tether_jitter_falloff,
            crawl: s.tether_crawl,
            pinch: s.tether_pinch,
            restrike: s.tether_restrike,
            flicker: s.tether_flicker,
            flicker_speed: s.tether_flicker_speed,
            strand_flash: s.tether_strand_flash,
            core_sharp: s.tether_core_sharp,
            glow_falloff: s.tether_glow_falloff,
            soft_fade: s.tether_soft_fade,
            opacity: s.tether_opacity,
            glow: s.tether_glow,
            color_core: s.color_tether_core,
            color_inner: s.color_tether_inner,
            color_outer: s.color_tether_outer,
            color_halo: s.color_tether_halo,
            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        };

        // The thread retracts with the links rather than hanging on past them.
        let remaining = if self.count > 0 { saturate((self.count - self.broken) as f32 / self.count as f32) } else { 0.0 };

        let (from, to, sag) = (self.from, self.to, self.sag);
        // `taut` is 0: the collapse is already in the sag.
        self.paths
            .role(0)
            .set_count(s.tether_count.round().max(0.0))
            .style(s.tether_kink, 1.0, 1.0, 1.0)
            .ends(0.02, 0.04, 0.12, 0.12)
            .link(from, to, sag, s.chain_curve, s.chain_swing, s.chain_swing_speed, 0.0, s.tether_spread)
            .draw(remaining, s.tether_tip_length, -1e4, s.tether_tip_glow);

        if self.broken > 0 && remaining > 0.001 {
            let t = self.t_at_arc(self.arc[ARC_SAMPLES] * remaining);
            let fray_a = self.chain_point(s, t, time);
            let fray_b = fray_a + self.chain_tangent(s, t, time) * s.fray_reach;
            self.paths
                .role(1)
                .set_count(s.fray_count.round().max(1.0))
                .style(s.fray_kink, s.fray_width, s.fray_dim, 1.0)
                .ends(0.02, 0.6, 0.05, 0.9)
                .crack(fray_a, fray_b, s.fray_angle, s.fray_length, s.fray_falloff, s.fray_spread, s.fray_start, s.fray_sag, s.fray_fork_bias)
                .draw(2.0, s.tether_tip_length, -1e4, s.tether_tip_glow);
        } else {
            self.paths.role(1).retire();
        }

        self.paths.sync(fx, &look, fade, self.seed);
    }

    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        self.pulse_speed = s.soul_pulse_speed;

        let shards = fx.particles.sys(self.shards);
        shards.set_gradient(s.color_shard_a, s.color_shard_b, s.color_shard_c, Some(s.color_shard_d));
        shards.u.gravity = Vec3::new(0.0, s.shard_gravity, 0.0);
        shards.u.size_scale = s.shard_size * g.particle_size * 7.0;
        shards.u.life_scale = g.particle_lifetime;
        shards.u.speed_scale = g.particle_speed;
        shards.u.opacity = g.opacity;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 1.2 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let haze = fx.particles.sys(self.haze);
        haze.set_gradient(s.color_haze_a, s.color_haze_b, s.color_haze_c, Some(s.color_haze_d));
        haze.u.gravity = Vec3::new(0.0, s.haze_rise, 0.0);
        haze.u.size_scale = s.haze_size * g.particle_size;
        haze.u.life_scale = s.haze_lifetime * 0.5 * g.particle_lifetime;
        haze.u.speed_scale = s.haze_speed * g.particle_speed;
        haze.u.opacity = s.haze_opacity * g.opacity;
        haze.u.turbulence = 0.3 * g.turbulence;
    }

    /// Soul motes off the length of the chain, and cold haze under it.
    fn chain_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let time = fx.time;

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let position = self.chain_point(s, fx.rand(), time);
            fx.emit(
                self.motes,
                mote_count,
                Emit {
                    position,
                    radius: self.built_width * 1.5 + 0.05,
                    direction: Some(Vec3::Y),
                    speed: s.mote_speed,
                    speed_variance: 0.8,
                    spread: 1.0,
                    size: 0.09,
                    size_variance: 0.6,
                    life: s.mote_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        let haze_count = (self.haze_emitter.tick(dt, s.haze_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if haze_count > 0 {
            let position = self.chain_point(s, fx.rand(), time);
            fx.emit(
                self.haze,
                haze_count,
                Emit {
                    position,
                    radius: self.built_length * 2.0 + 0.2,
                    direction: Some(Vec3::NEG_Y),
                    speed: s.haze_speed,
                    speed_variance: 0.7,
                    spread: 0.95,
                    size: 0.9,
                    size_variance: 0.5,
                    life: s.haze_lifetime,
                    life_variance: 0.4,
                    spin: 0.3,
                    ..default()
                },
            );
        }
    }

    /// Shards and a mote burst for every link that has parted since last frame.
    fn break_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        if self.broken <= self.broken_seen {
            return;
        }
        let mut budget = MAX_BREAKS_PER_FRAME;
        while self.broken_seen < self.broken && budget > 0 {
            budget -= 1;
            let index = (self.count as isize - 1 - self.broken_seen as isize).max(0) as f32;
            self.broken_seen += 1;

            let t = self.t_at_arc((index + 0.5) * self.spacing(s));
            let position = self.chain_point(s, t, fx.time);
            let mut emit = Emit {
                position,
                radius: self.built_width * 0.6,
                direction: Some((c.direction * 0.2).with_y(0.8).normalize()),
                speed: s.shard_speed,
                speed_variance: 0.85,
                spread: 1.0,
                size: 0.12,
                size_variance: 0.7,
                life: s.shard_lifetime,
                life_variance: 0.5,
                spin: 11.0,
                ..default()
            };
            fx.emit(self.shards, (s.shard_per_break * g.particle_count).round().max(0.0) as usize, emit);

            emit.direction = Some(Vec3::Y);
            emit.speed = s.mote_speed * 3.0;
            emit.size = 0.11;
            emit.life = s.mote_lifetime;
            emit.spin = 0.0;
            fx.emit(self.motes, (6.0 * g.particle_count).round().max(0.0) as usize, emit);
        }
        self.broken_seen = self.broken_seen.min(self.count);
    }
}

impl Ability for Soulchain {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let paths = FilamentPaths::new(fx, FilamentOptions { samples: 80, capacity: 24, render_order: 11.0 });
        // Rebuilt from the settings on the first frame.
        let link = link_geometry(0.42, 0.2, 0.05);
        let links = fx.shapes.add(ghost_iron_shape(&link));
        fx.shapes.get_mut(links).visible = false;

        // Iron off a parting link.
        let shards = fx.particles.get("soulchain.shards", ParticleOptions { capacity: 900, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(shards).u;
        u.drag = 0.7;
        u.end_size = 0.6;
        u.fade_out = 0.55;

        // What was bound in the iron, leaving it.
        let motes = fx.particles.get("soulchain.motes", ParticleOptions { capacity: 1200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.7;
        u.end_size = 0.18;
        u.size_in = 0.07;
        u.fade_in = 0.09;
        u.fade_out = 0.42;

        // Cold breath sinking off the chain; not additive, so it hides the links behind it.
        let haze = fx.particles.get("soulchain.haze", ParticleOptions { capacity: 900, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(haze).u;
        u.drag = 2.1;
        u.end_size = 2.4;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.35;

        Soulchain {
            paths,
            links,
            link,
            built_length: -1.0,
            built_width: -1.0,
            built_bar: -1.0,
            shards,
            motes,
            haze,
            mote_emitter: RateEmitter::default(),
            haze_emitter: RateEmitter::default(),
            seed: 0.0,
            dice: [0.0; MAX_LINKS * 4],
            link_seeds: [0.0; MAX_LINKS],
            taut_at: -1.0,
            break_at: -1.0,
            broken_seen: 0,
            count: 0,
            broken: 0,
            sag: 0.0,
            arc: [0.0; ARC_SAMPLES + 1],
            from: Vec3::ZERO,
            to: Vec3::ZERO,
            dir: Vec3::Z,
            n1: Vec3::X,
            instances: Vec::with_capacity(MAX_LINKS),
            pulse_speed: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.count + self.paths.live_count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// The soul light breathes on the clock of the pulse along the links.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.78 + 0.22 * (c.age * self.pulse_speed * PI).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.haze_emitter.reset();
        self.taut_at = -1.0;
        self.break_at = -1.0;
        self.broken_seen = 0;
        self.broken = 0;

        // One set of dice per link slot, stable however many links the sag makes.
        self.seed = fx.rand() * 100.0;
        for i in 0..MAX_LINKS {
            for k in 0..4 {
                self.dice[i * 4 + k] = fx.rand();
            }
            self.link_seeds[i] = hash11(self.seed + i as f32 * 3.77);
        }

        self.paths.set_visible(fx, true);
        self.resolve_chain(s, c);
        self.sync_links(s, c, fx, 1.0);
        self.sync_tether(s, fx, 1.0);
        self.sync_particles(s, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.resolve_chain(s, c);
        self.sync_links(s, c, fx, 1.0);
        self.sync_tether(s, fx, 1.0);
        self.sync_particles(s, fx);
        self.chain_fx(s, fx, dt, 1.0);

        // The light rides the travelling end.
        c.position = self.to;
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.taut_at = c.age;
        self.resolve_chain(s, c);

        let end = c.point_at(1.0);
        fx.burst(
            BurstMode::Air,
            end.with_y(s.end_height),
            BurstOptions {
                radius: s.burst_size * 0.2,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.55,
                intensity: s.burst_intensity,
                opacity: 0.8,
                fresnel: 1.8,
                displace: 0.4,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        fx.decal(
            DecalType::Shockwave,
            end,
            DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.55, width: 0.05, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() },
        );

        // The jangle: motes thrown off the chain the instant the slack goes.
        let along = fx.rand_range(0.3, 0.9);
        let position = self.chain_point(s, along, fx.time);
        fx.emit(
            self.motes,
            (70.0 * g.particle_count).round() as usize,
            Emit {
                position,
                radius: (c.length * 0.28).max(0.5),
                direction: Some(Vec3::Y),
                speed: s.mote_speed * 4.0,
                speed_variance: 0.9,
                spread: 1.0,
                size: 0.12,
                size_variance: 0.7,
                life: s.mote_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );

        fx.shake(s.snap_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_snap_flash, s.snap_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.8 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // 0..1 the chain hangs taut and rattles, 1..2 it comes apart.
        if t > 1.0 && self.break_at < 0.0 {
            self.break_at = c.age;
        }
        let dying = saturate(t - 1.0);
        // The links leave one at a time; only the last fifth is a fade.
        let fade = 1.0 - ease::in_cubic(saturate((dying - 0.8) / 0.2));

        self.resolve_chain(s, c);
        self.sync_links(s, c, fx, fade);
        self.sync_tether(s, fx, fade);
        self.sync_particles(s, fx);
        self.break_fx(s, c, fx);
        self.chain_fx(s, fx, dt, fade * if t <= 1.0 { 0.7 } else { 0.35 });

        c.position = self.to;
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        fx.shapes.get_mut(self.links).visible = false;
        self.paths.clear(fx);
        self.paths.set_visible(fx, false);
        self.count = 0;
        self.broken = 0;
        self.broken_seen = 0;
        self.taut_at = -1.0;
        self.break_at = -1.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Soulchain>("soulchain");
}
