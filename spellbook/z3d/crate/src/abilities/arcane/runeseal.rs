//! Runic Seal: a seal inscribed on the floor, which then goes off (the reference's
//! `RunesealAbility`).
//!
//! Every mark is the RUNE mode of the GroundField: rings of glyphs, a chord armature, a tick
//! collar and a central sigil, all inked on one clock. Four beats, all on the cast's own age:
//! inscribe (a scribe line of motes runs out and the seal writes itself), ignite (a front crosses
//! the seal from the middle out, shedding embers), discharge (a column of light stands up out of
//! the writing and a flattened pressure shell runs across the floor, with a burst, a shockwave
//! and a scorch) and burn out (the strokes char and the seal fades, leaving the scorch).
//! A cast keeps only a seed, a roll for the armature's bearing and the beats already fired;
//! every size is read from the settings each frame.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Runeseal as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};
use crate::vfx::tube::{Tube, TubeOptions, TubePath, TubeState};
use crate::{shell_block, tube_block};

/// How many points one frame's embers are split between, so the ignition front is sampled
/// round its circle rather than from one spot.
const EMBER_ARCS: usize = 5;

pub struct Runeseal {
    /// The seal: shaded rather than added, so the incision can be darker than the floor.
    field: GroundField,
    /// The discharge column.
    column: Tube,
    /// The ring: a pressure shell squashed flat, so its rim runs across the floor.
    wave: Shell,
    embers: ParticleId,
    motes: ParticleId,
    smoke: ParticleId,
    ember_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    /// Decorrelates the glyph choice.
    seed: f32,
    /// 0..1, turned into the armature's starting bearing every frame.
    arm_roll: f32,
    /// Beats already fired: one-way.
    ignited: bool,
    discharged: bool,
    /// Seconds since the discharge went off.
    discharge_age: f32,
    /// Metres of scribe travel already paid out in motes.
    scribe_distance: f32,
    column_on: bool,
    wave_on: bool,
    live: usize,
    /// lightPulse and lightPulseSpeed, kept for `light_shimmer`.
    pulse: f32,
    pulse_speed: f32,
}

/// A beat's length in seconds, under the global lifetime.
fn span(seconds: f32, g: &SpellbookSettings) -> f32 {
    (seconds * g.lifetime).max(0.01)
}

impl Runeseal {
    fn radius(s: &Settings) -> f32 {
        s.zone_radius.max(0.2)
    }

    /// The far end of the aimed line, on the floor.
    fn centre(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// Where the scribe line leaves the caster.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// A point on the scribe line at `at` along it, 0..1: it drops from the hand to just above
    /// the floor at the seal.
    fn scribe_point(s: &Settings, c: &CastCtx, at: f32) -> Vec3 {
        let t = saturate(at);
        let p = c.origin + c.direction * lerp(s.hand_forward, c.length, t) + c.side * (s.hand_side * (1.0 - t));
        p.with_y(lerp(s.hand_height, s.scribe_lift, t))
    }

    fn inscribe_amount(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        saturate(c.age / span(s.inscribe_time, g))
    }

    fn ignite_amount(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        saturate((c.age - span(s.inscribe_time, g)) / span(s.ignite_time, g))
    }

    fn discharge_amount(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        saturate(self.discharge_age / span(s.discharge_time, g))
    }

    /// Pushes the settings and the cast's state into the seal, the column, the ring and the
    /// particle systems. `fade`: 1 while the seal stands; `scorch`: 0..1 how far it has charred.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, scorch: f32) {
        let g = fx.g;
        let centre = Self::centre(c);
        let radius = Self::radius(s);
        self.pulse = s.light_pulse;
        self.pulse_speed = s.light_pulse_speed;

        self.field.update(
            fx,
            &GroundParams {
                centre: Some(centre),
                yaw: c.direction.x.atan2(c.direction.z),
                height: s.seal_height,
                radius,
                grow: 1.0,
                recede: 0.0,
                inscribe: Self::inscribe_amount(s, c, g),
                ignite: Self::ignite_amount(s, c, g),
                scorch,
                fade,
                seed: self.seed,
                edge: s.seal_edge,
                ragged: s.seal_ragged,
                ragged_scale: s.seal_ragged_scale,
                warp: s.seal_warp,
                relief: s.relief,
                ambient: s.ambient,
                wrap: s.wrap,
                specular: s.specular,
                gloss: s.gloss,
                // In RUNE, depth is how far the nib cuts and thickness the bevel on its walls.
                depth: s.incision,
                thickness: s.incision_width,
                rings: s.rings,
                ring_inner: s.ring_inner,
                glyph_size: s.glyph_size,
                glyph_stroke: s.glyph_stroke,
                glyph_gap: s.glyph_gap,
                spin: s.spin,
                spin_falloff: s.spin_falloff,
                rule: s.rule,
                arm_start: s.arm_start,
                arm_radius: s.arm_radius,
                arm_sides: s.arm_sides,
                arm_tangent: s.arm_tangent,
                arm_stroke: s.arm_stroke,
                arm_phase: s.arm_phase + self.arm_roll * TAU,
                arm_spin: s.arm_spin,
                tick_count: s.tick_count,
                tick_radius: s.tick_radius,
                tick_length: s.tick_length,
                tick_stroke: s.tick_stroke,
                tick_major: s.tick_major,
                tick_major_len: s.tick_major_len,
                sigil_start: s.sigil_start,
                sigil_radius: s.sigil_radius,
                sigil_size: s.sigil_size,
                sigil_arms: s.sigil_arms,
                sigil_stroke: s.sigil_stroke,
                sigil_ring: s.sigil_ring,
                sigil_spin: s.sigil_spin,
                additive: false,
                emissive: s.seal_emissive * g.shader_intensity,
                opacity: s.seal_opacity,
                depth_fade: s.seal_depth_fade,
                color_base: s.color_ink,
                color_edge: s.color_rule,
                color_glow: s.color_fire,
                color_deep: s.color_char,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );

        // The column thins out rather than dims: it narrows to a thread and lets go.
        let dis = self.discharge_amount(s, g);
        let rise = ease::out_cubic(saturate(self.discharge_age / s.column_rise.max(0.01)));
        let collapse = 1.0 - dis.powf(s.column_collapse.max(0.2));
        let tube = TubeState {
            origin: Some(centre.with_y(s.seal_height)),
            target: Some(centre.with_y(s.seal_height + s.column_height.max(0.05) * rise)),
            side: Some(c.side),
            progress: 1.0,
            fade: if self.discharged { fade * collapse } else { 0.0 },
            width_fade: 1.0 - dis.powf(1.6) * 0.85,
            seed: self.seed,
            time: self.discharge_age,
            ..default()
        };
        self.column.sync(fx, &tube_block!(s, column), &tube);
        self.column_on = tube.fade > 0.002;
        self.column.set_visible(fx, self.column_on);

        let shell = ShellState {
            origin: Some(centre.with_y(s.seal_height)),
            axis: Some(Vec3::Y),
            side: Some(c.side),
            span: radius * 2.0,
            t: dis,
            fade: if self.discharged { fade } else { 0.0 },
            seed: self.seed,
        };
        self.wave.sync(fx, &shell_block!(s, wave), &shell);
        self.wave_on = shell.fade > 0.002 && dis < 0.999;
        self.wave.set_visible(fx, self.wave_on);

        self.live = 1 + if self.column_on { 3 } else { 0 } + if self.wave_on { 1 } else { 0 };

        let embers = fx.particles.sys(self.embers);
        embers.set_gradient(s.color_ember_a, s.color_ember_b, s.color_ember_c, Some(s.color_ember_d));
        // Upward gravity: burning ink lifts off the floor.
        embers.u.gravity = Vec3::new(0.0, s.ember_rise, 0.0);
        embers.u.size_scale = s.ember_size * g.particle_size * 7.0;
        embers.u.life_scale = s.ember_lifetime * 0.5 * g.particle_lifetime;
        embers.u.speed_scale = g.particle_speed;
        embers.u.opacity = g.opacity;
        embers.u.glow = 1.2 * g.glow;
        embers.u.stretch = s.ember_stretch;
        embers.u.turbulence = 0.3 * g.turbulence;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 0.95 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.4 * g.turbulence;
    }

    /// A small flare of motes at the hand as the scribe line leaves it.
    fn cast_fx(s: &Settings, c: &mut CastCtx, fx: &mut Fx, motes: ParticleId) {
        let g = fx.g;
        let emit = Emit {
            position: Self::hand_point(s, c),
            radius: 0.14,
            direction: Some(c.direction),
            speed: s.mote_speed * 3.5,
            speed_variance: 0.7,
            spread: 0.55,
            size: 0.12,
            size_variance: 0.6,
            life: s.mote_lifetime * 0.7,
            life_variance: 0.5,
            spin: 0.0,
            ..default()
        };
        fx.emit(motes, (26.0 * g.particle_count).round() as usize, emit);
        c.light_boost = s.light_intensity * 0.35 * g.explosion_intensity;
    }

    /// Motes paid out per metre of scribe travel, so the line has the same density at any range.
    fn scribe_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let step = 1.0 / s.scribe_rate.max(0.05);
        while c.front - self.scribe_distance >= step {
            self.scribe_distance += step;
            let at = saturate(self.scribe_distance / c.length);
            let emit = Emit {
                position: Self::scribe_point(s, c, at),
                radius: 0.1,
                direction: Some(Vec3::Y),
                speed: s.mote_speed,
                speed_variance: 0.6,
                spread: 0.8,
                size: 0.07,
                size_variance: 0.6,
                life: s.mote_lifetime * 0.55,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            };
            fx.emit(self.motes, 2, emit);
        }
    }

    /// Everything the standing seal sheds. `scale`: thinned as it burns down; `ignite`: where
    /// the ignition front is.
    fn seal_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32, ignite: f32) {
        let g = fx.g;
        let radius = Self::radius(s);
        let centre = Self::centre(c);

        // Embers off the ignition front: an annulus at ignite x radius, held a little inside
        // the rim, opening out to cover the seal once the front has crossed.
        let rate = if self.discharged { s.ember_discharge_rate } else { s.ember_rate };
        let mut count = (self.ember_emitter.tick(dt, rate * scale * ignite, g) as f32 * g.particle_count).round() as usize;
        if count > 0 {
            let inset = 1.0 - saturate(s.ember_inset);
            let band = lerp(0.14, 0.9, ignite) * radius;
            let front = ignite * radius * inset;
            let per = count.div_ceil(count.min(EMBER_ARCS));
            while count > 0 {
                let a = fx.rand() * TAU;
                let r = (front + fx.rand_range(-band, band) * 0.5).max(0.0);
                let emit = Emit {
                    position: Vec3::new(centre.x + a.cos() * r, 0.04, centre.z + a.sin() * r),
                    radius: radius * 0.06 + 0.05,
                    // Up and slightly outward, along the bevel of the cut.
                    direction: Some(Vec3::new(a.cos() * 0.3, 1.0, a.sin() * 0.3).normalize()),
                    speed: s.ember_speed,
                    speed_variance: 0.8,
                    spread: 0.75,
                    size: 0.13,
                    size_variance: 0.7,
                    life: s.ember_lifetime,
                    life_variance: 0.55,
                    spin: 0.0,
                    ..default()
                };
                fx.emit(self.embers, per.min(count), emit);
                count = count.saturating_sub(per);
            }
        }

        // Gold motes hanging over the writing.
        let count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand().sqrt();
            let y = fx.rand_range(0.05, 0.4);
            let emit = Emit {
                position: Vec3::new(centre.x + a.cos() * r, y, centre.z + a.sin() * r),
                radius: radius * 0.12,
                direction: Some(Vec3::Y),
                speed: s.mote_speed,
                speed_variance: 0.7,
                spread: 0.9,
                size: 0.06,
                size_variance: 0.6,
                life: s.mote_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            };
            fx.emit(self.motes, count, emit);
        }

        // Char smoke, once there is char to make it.
        let count = (self.smoke_emitter.tick(dt, s.smoke_rate * scale * ignite, g) as f32 * g.particle_count).round() as usize;
        if count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand().sqrt();
            let emit = Emit {
                position: Vec3::new(centre.x + a.cos() * r, 0.12, centre.z + a.sin() * r),
                radius: radius * 0.2,
                direction: Some(Vec3::Y),
                speed: s.smoke_speed,
                speed_variance: 0.7,
                spread: 0.9,
                size: 0.9,
                size_variance: 0.5,
                life: s.smoke_lifetime,
                life_variance: 0.4,
                spin: 0.35,
                ..default()
            };
            fx.emit(self.smoke, count, emit);
        }
    }

    /// The two one-shots, tested against the beat lengths every frame. Both are one-way.
    fn check_beats(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        if !self.ignited && c.age >= span(s.inscribe_time, g) {
            self.ignited = true;
            fx.flash(s.color_ignite_flash, s.ignite_flash * g.explosion_intensity);
            c.light_boost = s.light_intensity * 0.6 * g.explosion_intensity;
        }
        if !self.discharged && c.age >= span(s.inscribe_time, g) + span(s.ignite_time, g) {
            self.discharged = true;
            self.discharge_age = 0.0;
            self.discharge_fx(s, c, fx);
        }
    }

    /// The seal goes off: the burst, the shockwave, the burn and the embers.
    fn discharge_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let radius = Self::radius(s);
        let hit = Self::centre(c);

        // The shell of hot air over the writing.
        fx.burst(
            BurstMode::Fire,
            hit.with_y(s.seal_height + 0.2),
            BurstOptions {
                radius: s.burst_size * 0.2,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.6,
                intensity: s.burst_intensity,
                opacity: 0.75,
                fresnel: 1.5,
                displace: 0.5,
                squash: 0.7,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring that snaps out across the floor under the pressure shell.
        fx.decal(
            DecalType::Shockwave,
            hit,
            DecalOptions { radius: radius * 2.1 * g.explosion_intensity, life: 0.65, width: 0.05, intensity: 1.0, color_a: Some(s.color_burst_b), color_b: Some(s.color_burst_c), ..default() },
        );

        // The burn the seal stands in, which outlives the cast.
        fx.decal(
            DecalType::Scorch,
            hit,
            DecalOptions { radius: s.scorch_radius, life: s.scorch_life, intensity: s.scorch_intensity, color_a: Some(s.color_scorch), color_b: Some(s.color_soot), height: 0.012, ..default() },
        );

        // Embers blown up out of every stroke at once.
        let embers = Emit {
            position: hit,
            radius: radius * 0.75,
            direction: Some(Vec3::Y),
            speed: s.ember_speed * 2.4,
            speed_variance: 0.85,
            spread: 0.5,
            size: 0.18,
            size_variance: 0.8,
            life: s.ember_lifetime * 1.6,
            life_variance: 0.6,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.embers, (s.burst_embers * g.particle_count).round() as usize, embers.clone());

        // The smoke shares the embers' variances (the reference reuses one emit object).
        let smoke = Emit { radius: radius * 0.55, speed: s.smoke_speed * 2.4, spread: 1.0, size: 1.5, life: s.smoke_lifetime * 1.2, spin: 0.5, ..embers };
        fx.emit(self.smoke, (s.burst_smoke * g.particle_count).round() as usize, smoke);

        fx.shake(s.discharge_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.discharge_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.6 * g.explosion_intensity;
    }
}

impl Ability for Runeseal {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let mut field = GroundField::new(fx, GroundOptions { mode: GroundMode::Rune, additive: false, name: Some("RunicSeal".into()), ..default() });
        field.set_visible(fx, false);
        let column = Tube::new(fx, TubeOptions { path: TubePath::Straight, prefix: "column".into(), nodes: 72, sides: 26, render_order: 12.0 });
        let wave = Shell::new(fx, ShellOptions { mode: ShellMode::Pressure, prefix: "wave".into(), nodes: 40, sides: 48, render_order: 13.0, ..default() });

        // Velocity-stretched, so a rising ember reads as a streak of burning ink.
        let embers = fx.particles.get("runeseal.embers", ParticleOptions { capacity: 3200, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(embers).u;
        u.drag = 1.1;
        u.end_size = 0.2;
        u.size_in = 0.04;
        u.fade_in = 0.05;
        u.fade_out = 0.5;

        // The ink itself lifting off the writing, and the scribe line on the way out.
        let motes = fx.particles.get("runeseal.motes", ParticleOptions { capacity: 2400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.45, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.5;
        u.end_size = 0.18;
        u.size_in = 0.07;
        u.fade_in = 0.1;
        u.fade_out = 0.42;

        // Char smoke: not added, so it hides the writing it comes off.
        let smoke = fx.particles.get("runeseal.smoke", ParticleOptions { capacity: 1800, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.9;
        u.end_size = 3.2;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.3;

        Runeseal {
            field,
            column,
            wave,
            embers,
            motes,
            smoke,
            ember_emitter: RateEmitter::default(),
            mote_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            seed: 0.0,
            arm_roll: 0.0,
            ignited: false,
            discharged: false,
            discharge_age: 0.0,
            scribe_distance: 0.0,
            column_on: false,
            wave_on: false,
            live: 1,
            pulse: 0.0,
            pulse_speed: 0.0,
        }
    }

    /// The impact phase holds all four beats.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        span(s.inscribe_time, g) + span(s.ignite_time, g) + span(s.discharge_time, g) + span(s.hold_time, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// Burning ink breathes rather than flickers.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - saturate(self.pulse) * 0.5 * (1.0 - (c.age * self.pulse_speed).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.ember_emitter.reset();
        self.mote_emitter.reset();
        self.smoke_emitter.reset();
        self.ignited = false;
        self.discharged = false;
        self.discharge_age = 0.0;
        self.scribe_distance = 0.0;

        self.seed = fx.rand() * 100.0;
        self.arm_roll = fx.rand();

        self.field.set_visible(fx, true);
        self.sync(s, c, fx, 1.0, 0.0);
        Self::cast_fx(s, c, fx, self.motes);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0, 0.0);
        // The beats run on the cast's own age, so a short cast can ignite while still in the air.
        self.check_beats(s, c, fx);

        // The light rides the scribe line out, then sits on the seal.
        c.position = Self::scribe_point(s, c, c.u);

        self.scribe_fx(s, c, fx);
        let ignite = Self::ignite_amount(s, c, fx.g);
        self.seal_fx(s, c, fx, dt, 1.0, ignite);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, _s: &Settings, c: &mut CastCtx, _fx: &mut Fx) {
        // Nothing fires on arrival: the beats are on the seal's own clock.
        c.position = Self::centre(c);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        if self.discharged {
            self.discharge_age += dt;
        }
        self.check_beats(s, c, fx);

        // t runs 0..1 while the seal stands, then 1..2 while it burns down. Charring follows the
        // discharge: the fire leaves the ink over the back half of the column's life.
        let out = saturate(t - 1.0);
        let scorch = saturate(self.discharge_amount(s, fx.g) * 2.0 - 1.0);
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(out) };

        self.sync(s, c, fx, fade, scorch);

        // The light climbs into the column while it's up and settles back onto the scar.
        let lift = if self.discharged { 1.0 - self.discharge_amount(s, fx.g) * 0.6 } else { 0.0 };
        c.position = Self::centre(c).with_y(s.seal_height + s.column_height.max(0.05) * saturate(s.light_height) * lift);

        let ignite = Self::ignite_amount(s, c, fx.g);
        self.seal_fx(s, c, fx, dt, fade * if t <= 1.0 { 1.0 } else { 0.45 }, ignite);
        fx.rumble(s.rumble * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 1;
        self.ignited = false;
        self.discharged = false;
        self.discharge_age = 0.0;
        self.field.set_visible(fx, false);
        self.column.set_visible(fx, false);
        self.wave.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Runeseal>("runeseal");
}
