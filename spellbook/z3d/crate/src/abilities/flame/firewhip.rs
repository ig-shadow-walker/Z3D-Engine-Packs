//! Ashen Lash: a burning lash thrown along the aimed line in four beats (the reference's
//! `FirewhipAbility`): it winds up (a loop forms in the leather at the handle), it goes, it
//! cracks, then it falls and burns out, dropping embers along its own curve and shedding ash.
//!
//! The crack is an event in the geometry, not a timer: the WHIP tube's travelling loop hauls the
//! tip back and lets it go, and the frame its tip breaks the wave speed the tube reports
//! `crack.fired`; the spell polls it straight after every sync and fires the shock ring there. A
//! cast captures a seed, the crack's time and its place as fractions of the cast's length.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Firewhip as Settings, SpellbookSettings};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};
use crate::vfx::tube::{Tube, TubeOptions, TubePath, TubeState};
use crate::{shell_block, tube_block};

/// Samples along the lash: the loop is a tight lobe, and fewer nodes facet its shoulders.
const LASH_NODES: usize = 128;
/// Facets round the barrel.
const LASH_SIDES: usize = 14;
/// Points along the lash one frame's embers are split between.
const EMBER_BATCHES: usize = 5;

pub struct Firewhip {
    lash: Tube,
    ring: Shell,
    embers: ParticleId,
    ash: ParticleId,
    smoke: ParticleId,
    ember_emitter: RateEmitter,
    ash_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    scorch_emitter: RateEmitter,
    /// Re-rolled per cast so two lashes do not kink identically.
    seed: f32,
    /// Seconds since spawn at which the crack fired; < 0 for "not yet".
    crack_at: f32,
    /// Where it fired, as fractions of `length` in the cast's own frame.
    crack_along: f32,
    crack_side: f32,
    crack_lift: f32,
    /// `crack.speed / wave_speed`: unitless, and how hard everything hits.
    crack_power: f32,
    /// How far the lash has fallen, 0..1. Rewritten every frame.
    fall: f32,
    /// For the light's flicker.
    flicker: f32,
    flicker_speed: f32,
}

impl Firewhip {
    /// The handle: a whip comes out of a hand, not off the floor.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// The far end of the lash, which comes down as it falls.
    fn end_point(&self, s: &Settings, c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(lerp(s.tip_height, s.fall_height, self.fall))
    }

    /// How far the lash has come down, 0..1, measured from the crack (the phase is only a floor
    /// under it, so a whip too slack to crack still comes down).
    fn fall_amount(&self, s: &Settings, c: &CastCtx, phase_t: f32) -> f32 {
        let mut k = 0.0;
        if self.crack_at >= 0.0 {
            k = saturate((c.age - self.crack_at) / s.fall_time.max(0.05));
        }
        if phase_t > 1.0 {
            k = k.max(saturate(phase_t - 1.0));
        }
        k.powf(s.fall_curve.max(0.05))
    }

    /// How much of the lash exists, 0..1: during the wind-up only the loop near the hand; after
    /// release the front, never below the wind-up's reach.
    fn progress(s: &Settings, c: &CastCtx) -> f32 {
        let wind = s.wind_up.max(0.0);
        if c.phase != CastPhase::Travel {
            return 1.0;
        }
        if c.age < wind {
            return saturate(s.wind_up_reach * ease::out_quad(saturate(c.age / wind.max(0.01))));
        }
        c.u.max(saturate(s.wind_up_reach))
    }

    /// Where the crack happened, rebuilt from the captured fractions against the live cast.
    fn crack_point(&self, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * (self.crack_along * c.length) + c.side * (self.crack_side * c.length)).with_y(self.crack_lift * c.length)
    }

    /// The live settings and the cast into the lash, and the crack polled on the very next line.
    fn sync_lash(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, fade: f32, width_fade: f32, phase_t: f32) {
        let g = fx.g;
        self.fall = self.fall_amount(s, c, phase_t);

        let state = TubeState {
            origin: Some(Self::hand_point(s, c)),
            target: Some(self.end_point(s, c)),
            side: Some(c.side),
            progress: Self::progress(s, c),
            fade,
            width_fade,
            seed: self.seed,
            // Seconds since the lash was released: the clock the loop runs on.
            time: (c.age - s.wind_up.max(0.0)).max(0.0),
            ..default()
        };
        self.lash.sync(fx, &tube_block!(s, lash), &state);

        // THE POLL. One cast, one crack.
        if self.lash.crack.fired && self.crack_at < 0.0 {
            self.fire_crack(s, c, fx);
        }

        self.sync_ring(s, c, fx);

        // The three particle systems.
        let embers = fx.particles.sys(self.embers);
        embers.set_gradient(s.color_ember_a, s.color_ember_b, s.color_ember_c, Some(s.color_ember_d));
        embers.u.gravity = Vec3::new(0.0, s.ember_gravity, 0.0);
        embers.u.size_scale = s.ember_size * g.particle_size * 7.0;
        embers.u.life_scale = s.ember_lifetime * 0.5 * g.particle_lifetime;
        embers.u.speed_scale = g.particle_speed;
        embers.u.opacity = g.opacity;
        embers.u.glow = 1.4 * g.glow;
        embers.u.stretch = s.ember_stretch;
        embers.u.turbulence = 0.4 * g.turbulence;

        let ash = fx.particles.sys(self.ash);
        ash.set_gradient(s.color_ash_a, s.color_ash_b, s.color_ash_c, Some(s.color_ash_d));
        ash.u.gravity = Vec3::new(0.0, s.ash_gravity, 0.0);
        ash.u.size_scale = s.ash_size * g.particle_size * 7.0;
        ash.u.life_scale = s.ash_lifetime * 0.5 * g.particle_lifetime;
        ash.u.speed_scale = g.particle_speed;
        ash.u.opacity = g.opacity;
        ash.u.turbulence = s.ash_turbulence * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.4 * g.turbulence;
    }

    /// The shock ring, standing at the crack for `crack_life` seconds.
    fn sync_ring(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        if self.crack_at < 0.0 {
            self.ring.set_visible(fx, false);
            return;
        }
        let t = (c.age - self.crack_at) / s.crack_life.max(0.02);
        if t > 1.0 {
            self.ring.set_visible(fx, false);
            return;
        }
        // Across the lash: its axis is the heading.
        let state = ShellState {
            origin: Some(self.crack_point(c)),
            axis: Some(c.direction),
            side: Some(c.side),
            span: c.length,
            t: saturate(t),
            fade: (1.0 - saturate(t)) * self.crack_power.min(1.8),
            seed: self.seed,
        };
        self.ring.set_visible(fx, true);
        self.ring.sync(fx, &shell_block!(s, crack), &state);
    }

    /// The flare at the handle as the lash goes.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let pos = Self::hand_point(s, c);

        fx.burst(
            BurstMode::Fire,
            pos,
            BurstOptions {
                radius: s.muzzle_size * 0.25,
                end_radius: s.muzzle_size * g.explosion_intensity,
                life: 0.35,
                intensity: s.muzzle_intensity,
                opacity: 0.85,
                fresnel: 1.3,
                displace: 0.7,
                color_a: Some(s.color_muzzle_a),
                color_b: Some(s.color_muzzle_b),
                color_c: Some(s.color_muzzle_c),
                ..default()
            },
        );

        fx.emit(
            self.embers,
            (s.release_sparks * g.particle_count).round() as usize,
            Emit {
                position: pos,
                radius: 0.16,
                direction: Some((c.direction * 0.6).with_y(0.5).normalize()),
                speed: s.ember_speed * 2.2,
                speed_variance: 0.8,
                spread: s.ember_spread,
                size: 0.2,
                size_variance: 0.7,
                life: s.ember_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    /// The crack, on the frame the tip broke the wave speed, where the tube says it did.
    fn fire_crack(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let crack = self.lash.crack;

        // Capture: a timestamp, three fractions and a unitless ratio.
        let inv = 1.0 / c.length.max(0.01);
        let rel = crack.point - c.origin;
        self.crack_along = rel.dot(c.direction) * inv;
        self.crack_side = rel.dot(c.side) * inv;
        self.crack_lift = crack.point.y * inv;
        self.crack_power = if self.lash.wave_speed > 0.0 { crack.speed / self.lash.wave_speed } else { 1.0 };
        self.crack_at = c.age;

        let power = self.crack_power.min(3.0);
        let pos = self.crack_point(c);

        fx.burst(
            BurstMode::Fire,
            pos,
            BurstOptions {
                radius: s.crack_burst_size * 0.2,
                end_radius: s.crack_burst_size * power * g.explosion_intensity,
                life: 0.45,
                intensity: s.crack_burst_intensity,
                opacity: 0.9,
                fresnel: 1.5,
                displace: 0.8,
                color_a: Some(s.color_crack_burst_a),
                color_b: Some(s.color_crack_burst_b),
                color_c: Some(s.color_crack_burst_c),
                ..default()
            },
        );

        let sparks = Emit {
            position: pos,
            radius: 0.2,
            direction: Some((c.direction * 0.35).with_y(0.6).normalize()),
            speed: s.ember_speed * 3.4 * power,
            speed_variance: 0.85,
            spread: 1.0,
            size: 0.22,
            size_variance: 0.8,
            life: s.ember_lifetime * 1.4,
            life_variance: 0.6,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.embers, (s.crack_sparks * g.particle_count).round() as usize, sparks.clone());

        // The ash burst reuses the sparks' emit with a few fields changed, as the reference does.
        fx.emit(
            self.ash,
            (s.crack_ash_burst * g.particle_count).round() as usize,
            Emit { direction: Some(Vec3::Y), speed: s.ash_speed * 2.6 * power, spread: 1.0, size: 0.16, life: s.ash_lifetime, spin: s.ash_spin, ..sparks },
        );

        fx.shake(s.crack_shake * power * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_crack_flash, s.crack_flash * power * g.explosion_intensity);
        c.light_boost = s.light_intensity * s.crack_light * power * g.explosion_intensity;
    }

    /// Embers, ash and smoke shed along the lash, placed on the tube's own curve.
    /// `scale`: 0..1, thinned as the lash dies.
    fn lash_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let reach = Self::progress(s, c).max(0.05);
        // Once it is down and burning, the embers pour rather than shed.
        let ember_rate = lerp(s.ember_rate, s.ember_fall_rate, self.fall) * scale;

        let mut ember_count = (self.ember_emitter.tick(dt, ember_rate, g) as f32 * g.particle_count).round() as usize;
        if ember_count > 0 {
            let batches = ember_count.min(EMBER_BATCHES);
            let per = ember_count.div_ceil(batches);
            while ember_count > 0 {
                let t = fx.rand_range(0.04, 1.0) * reach;
                let pos = self.lash.point_at(t);
                let radius = self.lash.radius_at(t) * 1.6;
                fx.emit(
                    self.embers,
                    per.min(ember_count),
                    Emit {
                        position: pos,
                        radius,
                        direction: Some(Vec3::Y),
                        speed: s.ember_speed,
                        speed_variance: 0.8,
                        spread: s.ember_spread,
                        size: 0.14,
                        size_variance: 0.7,
                        life: s.ember_lifetime,
                        life_variance: 0.55,
                        spin: 0.0,
                        ..default()
                    },
                );
                ember_count = ember_count.saturating_sub(per);
            }
        }

        let ash_count = (self.ash_emitter.tick(dt, s.ash_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if ash_count > 0 {
            let t = fx.rand() * reach;
            let pos = self.lash.point_at(t);
            let radius = self.lash.radius_at(t) * 2.4;
            fx.emit(
                self.ash,
                ash_count,
                Emit {
                    position: pos,
                    radius,
                    direction: Some(Vec3::Y),
                    speed: s.ash_speed,
                    speed_variance: 0.85,
                    spread: s.ash_spread,
                    size: 0.12,
                    size_variance: 0.8,
                    life: s.ash_lifetime,
                    life_variance: 0.6,
                    spin: s.ash_spin,
                    ..default()
                },
            );
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            let t = fx.rand() * reach;
            let pos = self.lash.point_at(t);
            let radius = self.lash.radius_at(t) * 3.5;
            fx.emit(
                self.smoke,
                smoke_count,
                Emit {
                    position: pos,
                    radius,
                    direction: Some(Vec3::Y),
                    speed: s.smoke_speed,
                    speed_variance: 0.7,
                    spread: 0.9,
                    size: 0.8,
                    size_variance: 0.5,
                    life: s.smoke_lifetime,
                    life_variance: 0.4,
                    spin: 0.3,
                    ..default()
                },
            );
        }
    }

    /// Burn marks laid under the lash while it lies on the floor burning out.
    fn ground_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32) {
        if self.fall <= 0.02 {
            return;
        }
        let marks = self.scorch_emitter.tick(dt, s.scorch_rate * self.fall, fx.g);
        for _ in 0..marks {
            let t = fx.rand();
            let pos = self.lash.point_at(t).with_y(0.015);
            let radius = s.scorch_radius * fx.rand_range(0.7, 1.35);
            fx.decal(
                DecalType::Scorch,
                pos,
                DecalOptions {
                    radius,
                    life: s.scorch_life,
                    intensity: s.scorch_intensity,
                    color_a: Some(s.color_scorch),
                    color_b: Some(s.color_scorch_ember),
                    height: 0.015,
                    ..default()
                },
            );
        }
    }
}

impl Ability for Firewhip {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Halo, sheath and core.
        let mut lash = Tube::new(fx, TubeOptions { path: TubePath::Whip, prefix: "lash".into(), nodes: LASH_NODES, sides: LASH_SIDES, render_order: 11.0 });
        lash.set_visible(fx, false);

        // The shock ring: a PRESSURE shell squashed along its axis is a lens standing across the
        // whip, in the air.
        let mut ring = Shell::new(fx, ShellOptions { mode: ShellMode::Pressure, prefix: "crack".into(), nodes: 28, sides: 44, render_order: 14.0, ..default() });
        ring.set_visible(fx, false);

        // Embers: slow, big streaks under a light gravity.
        let embers = fx.particles.get("firewhip.embers", ParticleOptions { capacity: 2600, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(embers).u;
        u.drag = 1.1;
        u.end_size = 0.15;
        u.size_in = 0.05;
        u.fade_in = 0.06;
        u.fade_out = 0.5;

        // Ash flakes: lit, darker than what is behind them.
        let ash = fx.particles.get("firewhip.ash", ParticleOptions { capacity: 1800, shape: ParticleShape::Leaf, additive: false, lit: true, curl: true, soft_fade: 0.35, ..default() });
        let u = &mut fx.particles.sys(ash).u;
        u.drag = 2.2;
        u.end_size = 0.9;
        u.size_in = 0.1;
        u.fade_in = 0.12;
        u.fade_out = 0.45;

        // Thin haze off the burn.
        let smoke = fx.particles.get("firewhip.smoke", ParticleOptions { capacity: 1400, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.7;
        u.end_size = 3.2;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.35;

        Firewhip {
            lash,
            ring,
            embers,
            ash,
            smoke,
            ember_emitter: RateEmitter::default(),
            ash_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            scorch_emitter: RateEmitter::default(),
            seed: 0.0,
            crack_at: -1.0,
            crack_along: 0.0,
            crack_side: 0.0,
            crack_lift: 0.0,
            crack_power: 1.0,
            fall: 0.0,
            flicker: 0.0,
            flicker_speed: 1.0,
        }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn instance_count(&self) -> usize {
        self.lash.draw_calls() + if self.ring.visible() { self.ring.draw_calls() } else { 0 }
    }

    /// Firelight on two clocks: a slow breath and a quantised stutter.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let depth = saturate(self.flicker);
        let step = (c.age * self.flicker_speed.max(1.0)).floor();
        let stutter = ((step * 91.7).sin() * 43758.5453).abs() % 1.0;
        let breath = 0.5 - 0.5 * (c.age * 6.1).cos();
        1.0 - depth * (0.65 * stutter + 0.35 * breath)
    }

    /// Holds the front at the hand while the loop forms; the ease off the standstill is keyed off
    /// the release.
    fn advance(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) -> bool {
        let wind = s.wind_up.max(0.0);
        if c.age < wind {
            c.front = 0.0;
            c.u = 0.0;
            c.position = c.point_at(0.0);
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
        self.ember_emitter.reset();
        self.ash_emitter.reset();
        self.smoke_emitter.reset();
        self.scorch_emitter.reset();
        self.flicker = s.light_flicker;
        self.flicker_speed = s.light_flicker_speed;

        self.seed = fx.rand() * 100.0;
        self.crack_at = -1.0;
        self.crack_along = 1.0;
        self.crack_side = 0.0;
        self.crack_lift = 0.0;
        self.crack_power = 1.0;
        self.fall = 0.0;
        self.ring.set_visible(fx, false);
        self.lash.set_visible(fx, true);

        // One sync first, so the tube's crack detector is disarmed at wave phase zero.
        self.sync_lash(s, c, fx, 1.0, 1.0, 0.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.flicker = s.light_flicker;
        self.flicker_speed = s.light_flicker_speed;
        self.sync_lash(s, c, fx, 1.0, 1.0, 0.0);

        // The light rides the tip of the lash.
        c.position = self.lash.tip_point;

        // Nothing sheds off a lash that is still coiled in the hand.
        let out = if c.age < s.wind_up.max(0.0) { 0.35 } else { 1.0 };
        self.lash_fx(s, c, fx, dt, out);

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    /// Full extension: a thump and a handful of embers, nothing to upstage the crack.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let pos = self.lash.point_at(1.0);
        fx.emit(
            self.embers,
            (s.snap_sparks * g.particle_count).round() as usize,
            Emit {
                position: pos,
                radius: self.lash.radius_at(1.0) * 2.5,
                direction: Some((c.direction * 0.5).with_y(0.45).normalize()),
                speed: s.ember_speed * 2.4,
                speed_variance: 0.85,
                spread: 1.0,
                size: 0.18,
                size_variance: 0.8,
                life: s.ember_lifetime * 1.2,
                life_variance: 0.6,
                spin: 0.0,
                ..default()
            },
        );

        fx.shake(s.snap_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.flicker = s.light_flicker;
        self.flicker_speed = s.light_flicker_speed;
        // `t` runs 0..1 while the lash hangs, then 1..2 while it burns out: brightness goes
        // cubically, the width collapses on a gentler curve to a thin burning thread.
        let dying = saturate(t - 1.0);
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(dying) };
        let width_fade = lerp(1.0, 0.22, ease::out_quad(dying));

        self.sync_lash(s, c, fx, fade, width_fade, t);
        c.position = self.lash.tip_point;

        self.lash_fx(s, c, fx, dt, fade * if t <= 1.0 { 0.85 } else { 0.5 });
        self.ground_fx(s, fx, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.ring.set_visible(fx, false);
        self.lash.set_visible(fx, false);
        self.crack_at = -1.0;
        self.fall = 0.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Firewhip>("firewhip");
}
