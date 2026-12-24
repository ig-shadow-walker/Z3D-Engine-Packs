//! Railcoil: the shot that is already there (the reference's `RailcoilAbility`).
//!
//! There is no travelling front. The front is held at the caster for the whole wind-up while
//! helical coils collapse inward along the barrel, and on the frame they meet it is at the
//! target: a channel the length of the cast exists one frame after none did. Everything after
//! that is decay, three things at once: the hot palette of the tube and the filaments cools to a
//! cold one, the channel droops, and it breaks. The tube's width collapses early and leaves the
//! filaments, drawn as up to three disconnected segments, each eaten from one end on a clock
//! offset by a noise sample at its own place on the channel, so it comes apart in a different
//! order every cast.
//!
//! A cast keeps one seed and two flags. The decay clock is
//! `(age - wind_up - flash_hold) / (lifetime + fade_time)`, worked out again every frame.

use std::f32::consts::PI;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, hash11, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Railcoil as Settings, SpellbookSettings};
use crate::tube_block;
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths};
use crate::vfx::tube::{Tube, TubeOptions, TubePath, TubeState};

/// Samples along one filament: a 26 m segment at 80 nodes is a node every 32 cm.
const FILAMENT_SAMPLES: usize = 80;
/// Filaments across all four roles.
const FILAMENT_CAPACITY: usize = 40;
/// Role 0 is the coil that survives the shot; roles 1..3 are channel segments.
const RINGDOWN_ROLE: usize = 0;
/// Roles left for the break-up: `segments` stops here.
const MAX_SEGMENTS: usize = 3;

pub struct Railcoil {
    /// The channel: the only part with a solid silhouette.
    channel: Tube,
    /// Four collapsing coils during the wind-up, then one ring-down coil and three segments.
    paths: FilamentPaths,
    sparks: ParticleId,
    motes: ParticleId,
    smoke: ParticleId,
    spark_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    /// Rolled each cast so two shots don't break up in the same order.
    seed: f32,
    /// The one-shot at the muzzle has run.
    fired: bool,
    /// The front has been handed to the impact phase.
    handed_over: bool,
    /// This frame's decay and the settings' flicker, for the light.
    decay: f32,
    light_flicker: f32,
    light_flicker_speed: f32,
}

impl Railcoil {
    /// Seconds the coils take to close.
    fn wind_up(s: &Settings) -> f32 {
        s.wind_up.max(0.01)
    }

    /// How far the coils have collapsed, 0..1.
    fn charge(s: &Settings, c: &CastCtx) -> f32 {
        saturate(c.age / Self::wind_up(s))
    }

    /// True once the coils have met and the shot exists.
    fn armed(s: &Settings, c: &CastCtx) -> bool {
        c.age >= Self::wind_up(s)
    }

    /// How far through the decay the channel is, 0..1: the shot begins when the coils meet,
    /// stands at full white for `flash_hold`, then dies over `lifetime + fade_time`.
    fn decay(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        let span = (s.lifetime * g.lifetime + s.fade_time).max(0.05);
        saturate((c.age - Self::wind_up(s) - s.flash_hold.max(0.0)) / span)
    }

    /// The breech, at the caster's hip.
    fn breech_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// The muzzle: the far end of the barrel, where the coils meet.
    fn muzzle_point(s: &Settings, c: &CastCtx) -> Vec3 {
        Self::breech_point(s, c) + c.direction * s.barrel_length
    }

    /// A point `f` of the way along the barrel, 0 the breech, 1 the muzzle.
    fn barrel_point(s: &Settings, c: &CastCtx, f: f32) -> Vec3 {
        Self::breech_point(s, c) + c.direction * (s.barrel_length * f)
    }

    /// A point `at` of the way along the shot, muzzle to target, with the sag applied. The droop
    /// is one arch over the whole span, so the broken segments stay parts of a single line.
    fn shot_point(s: &Settings, c: &CastCtx, at: f32, droop: f32) -> Vec3 {
        let t = saturate(at);
        let mut out = Self::muzzle_point(s, c);
        // The far end of the shot is the end of the cast line, not the end of the barrel.
        let mut axis = c.origin + c.direction * c.length - out;
        axis.y = s.end_height - out.y;
        out += axis * t;
        out.y += droop * (t * PI).sin();
        out
    }

    /// Metres the dead channel has drooped by, at this point in the decay.
    fn droop(s: &Settings, decay: f32) -> f32 {
        -s.channel_sag * decay.powf(s.channel_sag_curve.max(0.05))
    }

    /// Everything the spell draws. `phase_fade`: 1 while the cast is lit, falling to 0 at the end.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, phase_fade: f32) {
        let g = fx.g;
        let decay = Self::decay(s, c, g);
        // The cooling ramp: one number, read by the tube and the filaments alike.
        let cool = decay.powf(s.cool_curve.max(0.05));
        self.decay = decay;
        self.light_flicker = s.light_flicker;
        self.light_flicker_speed = s.light_flicker_speed;

        self.sync_channel(s, c, fx, phase_fade, decay, cool);
        self.sync_filaments(s, c, fx, phase_fade, decay, cool);
        self.sync_particle_look(s, fx);
    }

    /// The tube: drawn only once the shot exists, and collapsing as it dies.
    fn sync_channel(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, phase_fade: f32, decay: f32, cool: f32) {
        let state = TubeState {
            origin: Some(Self::muzzle_point(s, c)),
            // The tube is straight, so its far end goes on the sagged curve's end.
            target: Some(Self::shot_point(s, c, 1.0, Self::droop(s, decay))),
            side: Some(c.side),
            progress: if Self::armed(s, c) { 1.0 } else { 0.0 },
            width_fade: lerp(1.0, 0.08, saturate(decay / s.channel_collapse.max(0.02))),
            fade: phase_fade * (1.0 - ease::in_quad(decay)),
            seed: self.seed,
            time: c.age,
            ..default()
        };

        // The hot palette blended towards the cold one.
        let mut block = tube_block!(s, channel);
        block.color_core = block.color_core.lerp(s.color_cool_core, cool);
        block.color_inner = block.color_inner.lerp(s.color_cool_inner, cool);
        block.color_outer = block.color_outer.lerp(s.color_cool_outer, cool);
        block.color_halo = block.color_halo.lerp(s.color_cool_halo, cool);
        self.channel.sync(fx, &block, &state);
    }

    /// The look the shared strip reads, at this point of the cooling.
    fn look(s: &Settings, g: &SpellbookSettings, cool: f32) -> FilamentLook {
        FilamentLook {
            width: s.width,
            glow_width: s.glow_width,
            glow_opacity: s.glow_opacity,
            jitter: s.jitter,
            jitter_scale: s.jitter_scale,
            octaves: s.octaves,
            jitter_falloff: s.jitter_falloff,
            crawl: s.crawl,
            pinch: s.pinch,
            restrike: s.restrike,
            flicker: s.flicker,
            flicker_speed: s.flicker_speed,
            strand_flash: s.strand_flash,
            core_sharp: s.core_sharp,
            glow_falloff: s.glow_falloff,
            soft_fade: s.soft_fade,
            opacity: s.opacity,
            glow: s.glow,
            // The channel's hot palette, cooled as the tube's is.
            color_core: s.channel_color_core.lerp(s.color_cool_core, cool),
            color_inner: s.channel_color_inner.lerp(s.color_cool_inner, cool),
            color_outer: s.channel_color_outer.lerp(s.color_cool_outer, cool),
            color_halo: s.channel_color_halo.lerp(s.color_cool_halo, cool),
            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        }
    }

    /// The four role slots: coils before the shot, the ring-down and the broken channel after it.
    fn sync_filaments(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, phase_fade: f32, decay: f32, cool: f32) {
        if Self::armed(s, c) {
            self.lay_decay(s, c, decay);
        } else {
            self.lay_coils(s, c);
        }
        self.paths.sync(fx, &Self::look(s, fx.g, cool), phase_fade, self.seed);
    }

    /// The wind-up: `coil_count` helices collapsing inward along the barrel. One number,
    /// `gather`, slides the coils' centres to the muzzle, shortens their spans to nothing and
    /// closes their radii.
    fn lay_coils(&mut self, s: &Settings, c: &CastCtx) {
        let count = (s.coil_count.round().max(0.0) as usize).clamp(1, 4);
        let charge = Self::charge(s, c);
        let gather = charge.powf(s.coil_gather.max(0.05));
        let radius = lerp(s.coil_radius, s.coil_radius_end, gather);
        // The coils brighten as they close.
        let bright = s.coil_dim * (0.3 + 0.7 * charge);
        let half = (0.5 * s.coil_span * (1.0 - gather)).max(0.004);

        for i in 0..4 {
            if i >= count {
                self.paths.role(i).retire();
                continue;
            }
            let base = (i as f32 + 0.5) / count as f32;
            let centre = lerp(base, 1.0, gather);
            let from = Self::barrel_point(s, c, saturate(centre - half));
            let to = Self::barrel_point(s, c, saturate(centre + half));

            self.paths
                .role(i)
                .set_count(s.coil_filaments.round().max(1.0))
                .helix(from, to, radius, radius * 0.82, s.coil_turns, s.coil_spin, s.coil_lift, s.coil_spread, s.coil_taper)
                .style(s.coil_kink, s.coil_width, bright, 1.0)
                .ends(0.7, 0.7, 0.85, 0.85)
                .draw(2.0, 0.08, -1e4, 0.0);
        }
    }

    /// The decay: one ring-down coil, and the channel broken into segments. Role 0 keeps being
    /// the same coil, so it answers to the coil's own radius, kink, width, spread and taper.
    fn lay_decay(&mut self, s: &Settings, c: &CastCtx, decay: f32) {
        // Role 0: the coil that survives.
        let alive = saturate(1.0 - decay / s.ringdown_life.max(0.02));
        let filaments = s.ringdown_filaments.round();
        let droop = Self::droop(s, decay);
        if alive <= 0.0 || filaments <= 0.0 {
            self.paths.role(RINGDOWN_ROLE).retire();
        } else {
            let from = Self::shot_point(s, c, 0.0, droop);
            let to = Self::shot_point(s, c, 1.0, droop);
            // It starts at the radius the coils closed to and blooms outward as it unwinds.
            let radius = lerp(s.coil_radius_end, s.ringdown_radius, 1.0 - alive);
            self.paths
                .role(RINGDOWN_ROLE)
                .set_count(filaments)
                .helix(from, to, radius, radius * 0.6, s.ringdown_turns, s.ringdown_spin, 0.0, s.coil_spread, s.coil_taper)
                .style(s.coil_kink, s.coil_width, s.ringdown_dim * alive, 1.0)
                .ends(0.8, 0.8, 0.9, 0.9)
                .draw(2.0, 0.1, -1e4, 0.0);
        }

        // Roles 1..3: the channel, coming apart.
        let segments = (s.segments.round().max(0.0) as usize).clamp(1, MAX_SEGMENTS);
        let gap = s.segment_gap.max(0.0) * 0.5;
        let tip = s.dissolve_tip.max(0.01);
        let stagger = s.dissolve_stagger.clamp(0.0, 0.95);
        let spread = s.segment_spread.max(0.0);

        for i in 0..MAX_SEGMENTS {
            if i >= segments {
                self.paths.role(i + 1).retire();
                continue;
            }

            let a = saturate(i as f32 / segments as f32 + gap);
            let b = saturate((i + 1) as f32 / segments as f32 - gap);
            let mid = (a + b) * 0.5;

            // The dissolve clock, sampled along the channel rather than off the index, so the
            // order doesn't depend on how many segments there are.
            let noise = hash11(mid * s.dissolve_noise + self.seed * 0.137);
            let k = saturate((decay - noise * stagger) / (1.0 - stagger).max(0.05));
            if k >= 1.0 {
                self.paths.role(i + 1).retire();
                continue;
            }

            let p0 = Self::shot_point(s, c, a, droop);
            let p1 = Self::shot_point(s, c, b, droop);
            // Half of them are eaten from the far end: the front only clips from the top of
            // the path, so the anchors are swapped.
            let (from, to) = if noise > 0.5 { (p1, p0) } else { (p0, p1) };

            // The chord deviation of this stretch of the shared sag arch.
            let local_sag = droop * ((mid * PI).sin() - 0.5 * ((a * PI).sin() + (b * PI).sin()));

            self.paths
                .role(i + 1)
                .set_count(s.segment_filaments.round().max(1.0))
                .line(from, to, local_sag, spread * 0.35, spread, 1.0, 0.2, 0.25, 1.0)
                // It frays as it goes: a dying segment kinks harder and thins out.
                .style(s.segment_kink * (1.0 + k * s.segment_fray), s.segment_width * (1.0 - 0.55 * k), 1.0 - k, 1.0)
                .ends(0.7, 0.7, 0.9, 0.9)
                .draw((1.0 + tip) - k * (1.0 + 2.0 * tip), tip, -1e4, 0.5);
        }
    }

    /// The three particle systems' looks.
    fn sync_particle_look(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = 0.7 * g.glow;
        sparks.u.stretch = s.spark_stretch;
        sparks.u.turbulence = 0.25 * g.turbulence;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 0.9 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.3 * g.turbulence;
    }

    /// The shot, on the frame the coils meet.
    fn fire(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let muzzle = Self::muzzle_point(s, c);

        fx.burst(
            BurstMode::Storm,
            muzzle,
            BurstOptions {
                radius: s.muzzle_size * 0.15,
                end_radius: s.muzzle_size * g.explosion_intensity,
                life: 0.4,
                intensity: s.muzzle_intensity,
                opacity: 0.9,
                fresnel: 1.6,
                displace: 0.5,
                squash: 0.7,
                color_a: Some(s.color_muzzle_a),
                color_b: Some(s.color_muzzle_b),
                color_c: Some(s.color_muzzle_c),
                ..default()
            },
        );

        // Tight: metal coming off a rail, not a firework.
        fx.emit(
            self.sparks,
            (s.fire_sparks * g.particle_count).round() as usize,
            Emit { position: muzzle, radius: 0.18, direction: Some(c.direction), speed: s.spark_speed * 2.4, speed_variance: 0.7, spread: 0.32, size: 0.24, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
        );

        // The scorch line, laid whole because the shot arrived whole.
        let marks = s.scorch_marks.round().max(0.0) as usize;
        for i in 0..marks {
            let at = if marks > 1 { i as f32 / (marks - 1) as f32 } else { 0.5 };
            let mut pos = Self::shot_point(s, c, at, 0.0).with_y(0.012);
            pos += c.side * fx.rand_range(-s.scorch_jitter, s.scorch_jitter);
            let radius = s.scorch_radius * fx.rand_range(0.75, 1.3);
            fx.decal(DecalType::Scorch, pos, DecalOptions { radius, life: s.scorch_life, intensity: s.scorch_intensity, color_a: Some(s.color_scorch), color_b: Some(s.color_scorch_ember), height: 0.012, ..default() });
        }

        fx.shake(s.recoil_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_fire_flash, s.fire_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * s.fire_light * g.explosion_intensity;
    }

    /// Sparks, motes and haze off the channel while it dies.
    fn channel_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let decay = Self::decay(s, c, g);
        let droop = Self::droop(s, decay);
        // Sparks only while it is hot; motes all the way, and hardest at the end.
        let hot = 1.0 - saturate(decay / s.channel_collapse.max(0.02));

        let spark_count = (self.spark_emitter.tick(dt, s.spark_rate * hot, g) as f32 * g.particle_count).round() as usize;
        if spark_count > 0 {
            let position = Self::shot_point(s, c, fx.rand(), droop);
            fx.emit(
                self.sparks,
                spark_count,
                Emit { position, radius: 0.14, direction: Some(Vec3::Y), speed: s.spark_speed * 0.5, speed_variance: 0.8, spread: 1.0, size: 0.14, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
            );
        }

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * (0.35 + 0.65 * decay), g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let position = Self::shot_point(s, c, fx.rand(), droop);
            fx.emit(
                self.motes,
                mote_count,
                Emit { position, radius: 0.3, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.8, spread: 1.0, size: 0.08, size_variance: 0.6, life: s.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
            );
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            let position = Self::shot_point(s, c, fx.rand(), droop);
            fx.emit(
                self.smoke,
                smoke_count,
                Emit { position, radius: 0.4, direction: Some(Vec3::Y), speed: s.smoke_speed, speed_variance: 0.7, spread: 0.9, size: 0.8, size_variance: 0.5, life: s.smoke_lifetime, life_variance: 0.4, spin: 0.3, ..default() },
            );
        }
    }

    /// Sparks spat out of the barrel while the coils close.
    fn charge_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let charge = Self::charge(s, c);

        let count = (self.spark_emitter.tick(dt, s.spark_rate * 0.35 * charge, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }

        let position = Self::barrel_point(s, c, fx.rand_range(0.2, 1.0));
        fx.emit(
            self.sparks,
            count,
            Emit {
                position,
                radius: s.coil_radius * (1.0 - charge) + 0.06,
                direction: Some((c.direction * 0.4).with_y(0.5).normalize()),
                speed: s.spark_speed * 0.5,
                speed_variance: 0.85,
                spread: 1.0,
                size: 0.12,
                size_variance: 0.7,
                life: s.spark_lifetime * 0.7,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );
    }

    /// Puts the light on the channel: near the muzzle at first, drifting downrange as it cools.
    fn light_at(s: &Settings, c: &mut CastCtx, g: &SpellbookSettings) {
        let decay = Self::decay(s, c, g);
        c.position = Self::shot_point(s, c, lerp(0.15, 0.5, decay), Self::droop(s, decay));
    }
}

impl Ability for Railcoil {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Straight: a rail shot is a chord; the sag lives on the filaments.
        let channel = Tube::new(fx, TubeOptions { path: TubePath::Straight, prefix: "channel".into(), nodes: 72, sides: 18, render_order: 11.0 });

        let paths = FilamentPaths::new(fx, FilamentOptions { samples: FILAMENT_SAMPLES, capacity: FILAMENT_CAPACITY, render_order: 12.0 });

        // Sparks: rail metal, thrown out of the muzzle and shed off the channel while it is hot.
        let sparks = fx.particles.get("railcoil.sparks", ParticleOptions { capacity: 3000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.5;
        u.end_size = 0.22;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        // The ionised air the channel leaves behind: these outlive the channel.
        let motes = fx.particles.get("railcoil.motes", ParticleOptions { capacity: 2600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.7;
        u.end_size = 0.18;
        u.size_in = 0.05;
        u.fade_in = 0.07;
        u.fade_out = 0.4;

        let smoke = fx.particles.get("railcoil.smoke", ParticleOptions { capacity: 1400, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.8;
        u.end_size = 3.0;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.32;

        Railcoil {
            channel,
            paths,
            sparks,
            motes,
            smoke,
            spark_emitter: RateEmitter::default(),
            mote_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            seed: 0.0,
            fired: false,
            handed_over: false,
            decay: 0.0,
            light_flicker: 0.0,
            light_flicker_speed: 1.0,
        }
    }

    fn instance_count(&self) -> usize {
        // Filaments are drawn twice (halo and core); the channel is three layers.
        self.paths.live_count() * 2 + self.channel.draw_calls()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// The channel gutters harder the deader it is.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let depth = saturate(self.light_flicker) * (0.3 + 0.7 * self.decay);
        let step = (c.age * self.light_flicker_speed.max(1.0)).floor();
        let noise = hash11(step * 1.7 + 3.1);
        1.0 - depth * noise
    }

    /// The front is at the caster or at the target, with no frame in which it is anywhere else;
    /// the frame's seconds aren't read. The hand-over to the impact phase is held back by
    /// `flash_hold`, so the full-length shot gets one beat at full white before the decay.
    fn advance(&mut self, s: &Settings, c: &mut CastCtx, _fx: &mut Fx, _dt: f32) -> bool {
        let armed = c.age >= s.wind_up.max(0.01);

        c.front = if armed { c.length } else { 0.0 };
        c.u = if armed { 1.0 } else { 0.0 };
        c.position = c.point_at(c.u);

        let done = c.age >= s.wind_up.max(0.01) + s.flash_hold.max(0.0);
        let hand_over = done && !self.handed_over;
        self.handed_over = done;
        hand_over
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spark_emitter.reset();
        self.mote_emitter.reset();
        self.smoke_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.fired = false;
        self.handed_over = false;

        self.paths.clear(fx);
        self.channel.set_visible(fx, true);
        self.sync(s, c, fx, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let armed = Self::armed(s, c);

        // The one-shot goes on the frame the front jumped, not on the phase change.
        if armed && !self.fired {
            self.fired = true;
            self.fire(s, c, fx);
        }

        self.sync(s, c, fx, 1.0);

        if armed {
            Self::light_at(s, c, fx.g);
            self.channel_fx(s, c, fx, dt);
        } else {
            c.position = Self::muzzle_point(s, c);
            self.charge_fx(s, c, fx, dt);
            fx.rumble(s.charge_shake * Self::charge(s, c) * fx.g.camera_shake, dt);
        }
    }

    /// Nothing loud here: the shot already happened, `flash_hold` ago.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        Self::light_at(s, c, fx.g);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // The look is driven by the decay, which spans both halves; this only takes the last of
        // it off at the very end.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);
        Self::light_at(s, c, fx.g);
        self.channel_fx(s, c, fx, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.paths.clear(fx);
        self.channel.set_visible(fx, false);
        self.fired = false;
        self.handed_over = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Railcoil>("railcoil");
}
