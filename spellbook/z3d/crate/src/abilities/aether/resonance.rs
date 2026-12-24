//! Resonance: a chord struck down the aimed line (the reference's `ResonanceAbility`).
//!
//! The strike: a front runs out from the caster's hand and a train of compression rings follows
//! it; the far end of the run is the front, and nothing has come back yet. The ring: once the
//! front lands, the standing pattern builds over `establish_trips` crossings of the line. The
//! decay: the reflection damps, the nodes smear back into a plain outbound line and it goes out.
//!
//! The nodes are real: the ring train folds each ring off the far end and shapes it by the
//! outbound wave added to its reflection. Nothing here draws a node; the spell asks the shell
//! where the still places are (`node_position`), how hard the air is worked at a metre
//! (`standing_at`: the pockets' strength, the dust's rate, the light's pulse) and which spacing
//! fits `half_waves` half-waves on this cast (`resonant_spacing`), which it feeds back so the
//! pattern stands still.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Resonance as Settings, SpellbookSettings};
use crate::shell_block;
use crate::vfx::distortion::{DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};

/// Refraction pockets made with the spell. They sit on every few antinodes, so four span a
/// line of eight.
const MAX_POCKETS: usize = 4;
/// The most rings the train can draw: `chord_rings` stops here.
const RING_CAPACITY: usize = 24;

pub struct Resonance {
    /// The train: one draw, however many rings.
    chord: Shell,
    /// The pockets: nothing of their own to see, they bend what is behind them.
    pockets: Vec<DistortionField>,
    dust: ParticleId,
    grit: ParticleId,
    sparks: ParticleId,
    dust_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    spark_emitter: RateEmitter,
    seed: f32,
    /// When the front landed, and when its reflection arrived (-1: not yet).
    struck_at: f32,
    reflected_at: f32,
    /// The standing wave's amplitude at the first antinode: the light's pulse.
    breath: f32,
    /// 0..1: how far the standing pattern has formed.
    establish: f32,
    live_span: f32,
    /// Where the run starts.
    strike: Vec3,
    light_pulse: f32,
}

impl Resonance {
    /// Where the chord is struck: ahead of the caster, at the line's height.
    fn strike_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.origin_forward + c.side * s.origin_side).with_y(s.line_height)
    }

    /// The middle of the stretch between nodes `i` and `i + 1`: where the air moves most.
    fn antinode_point(&self, i: usize) -> Vec3 {
        self.chord.node_position(i).lerp(self.chord.node_position(i + 1), 0.5)
    }

    fn antinode_count(&self) -> usize {
        (self.chord.node_count() - 1).max(1)
    }

    /// Which antinode pocket `i` of `want` sits on: spread along the line.
    fn pocket_index(&self, i: usize, want: usize) -> usize {
        let stride = (self.antinode_count() / want.max(1)).max(1);
        (i * stride).min(self.antinode_count() - 1)
    }

    /// Feeds the train, the pockets and the particles from the settings. `fade`: 1 to 0 as the
    /// cast goes out.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let travelling = c.phase == CastPhase::Travel;
        self.light_pulse = s.light_pulse;

        // The run: from the strike to the front while it travels, then the whole line.
        let origin = Self::strike_point(s, c);
        self.strike = origin;
        let reach = (if travelling { c.u } else { 1.0 }) * c.length - s.origin_forward;
        let span = reach.max(0.3);
        self.live_span = span;

        // How far the pattern has got: a wavefront left the hand when the front landed, and the
        // pattern is whole `establish_trips` crossings later.
        let since_strike = if self.struck_at >= 0.0 { c.age - self.struck_at } else { 0.0 };
        let travelled = since_strike * s.chord_ring_speed * g.speed;
        let trips = s.establish_trips.max(0.05);
        self.establish = if travelling { 0.0 } else { saturate(travelled / (span * trips)) };
        let fade_duration = s.fade_time.max(0.05);
        let decay = if c.phase == CastPhase::Fade { saturate(c.fade_time / fade_duration) } else { 0.0 };

        // The three keys the spell works out: the locked wavelength, the ring count that tiles
        // it, and the reflection its clock beats.
        let lock = saturate(s.lock_spacing);
        let mut tuned = shell_block!(s, chord);
        tuned.spacing = lerp(s.chord_spacing, self.chord.resonant_spacing(s.half_waves), lock);
        tuned.rings = lerp(s.chord_rings, s.half_waves.round(), lock);
        tuned.reflect = s.chord_reflect * self.establish * (1.0 - ease::in_quad(decay));

        let state = ShellState { origin: Some(origin), axis: Some(c.direction), side: Some(c.side), span, t: self.establish, fade, seed: self.seed };
        self.chord.sync(fx, &tuned, &state);

        // The pockets, on the antinodes and nowhere else.
        let want = (s.pockets.round().max(0.0) as usize).min(MAX_POCKETS);
        let established = self.establish;

        self.breath = saturate(self.chord.standing_at(self.antinode_point(0).distance(origin)));

        for i in 0..MAX_POCKETS {
            // Pocket 0 rides the front out during the strike.
            let riding = i == 0;
            if i >= want || fade <= 0.01 || (established <= 0.02 && !riding) {
                self.pockets[i].set_visible(fx, false);
                continue;
            }

            let node = self.antinode_point(self.pocket_index(i, want));
            let mut amp = saturate(self.chord.standing_at(node.distance(origin)));
            let at = if riding {
                amp = lerp(1.0, amp, established);
                (origin + c.direction * span).lerp(node, established)
            } else {
                amp *= established;
                node
            };

            let field = &mut self.pockets[i];
            field.set_visible(fx, true);
            field.set_anchor(at);
            let shock = DistortionParams {
                width: s.pocket_width,
                height: s.pocket_height,
                radius: s.pocket_radius,
                window: s.pocket_window,
                wave: s.pocket_wave,
                thickness: s.pocket_thickness,
                compression: s.pocket_compression,
                rarefaction: s.pocket_rarefaction,
                rings: s.pocket_rings,
                ring_gap: s.pocket_ring_gap,
                ring_decay: s.pocket_ring_decay,
                strength: s.pocket_strength * amp * fade,
                max_offset: s.pocket_max_offset,
                opacity: s.pocket_opacity,
                depth_reject: s.pocket_depth_reject,
                depth_fade: s.pocket_depth_fade,
                perspective: s.pocket_perspective,
                perspective_ref: s.pocket_perspective_ref,
                seed: self.seed + i as f32,
                ..default()
            };
            field.update(fx, &shock);
        }

        // The particle systems.
        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size * 7.0;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = g.particle_speed;
        dust.u.opacity = g.opacity;
        dust.u.glow = 1.1 * g.glow;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = s.grit_lifetime * 0.5 * g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = 1.4 * g.glow;
        sparks.u.stretch = s.spark_stretch;
    }

    /// Dust lifted, grit bounced and sparks thrown at the antinodes, each weighted by how hard
    /// the air is worked there. `scale` thins all three.
    fn antinode_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = self.antinode_count();
        let origin = self.strike;

        let mut dust_budget = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as i32;
        let mut grit_budget = (self.grit_emitter.tick(dt, s.grit_rate * scale, g) as f32 * g.particle_count).round() as i32;
        let spark_budget = (self.spark_emitter.tick(dt, s.spark_rate * scale, g) as f32 * g.particle_count).round() as i32;
        if dust_budget <= 0 && grit_budget <= 0 && spark_budget <= 0 {
            return;
        }

        let per_dust = (dust_budget as f32 / count as f32).round().max(1.0);
        let per_grit = (grit_budget as f32 / count as f32).round().max(1.0);

        for i in 0..count {
            if dust_budget <= 0 && grit_budget <= 0 {
                break;
            }
            let mut pos = self.antinode_point(i);
            let amp = saturate(self.chord.standing_at(pos.distance(origin)));
            if amp < 0.15 {
                continue;
            }

            if dust_budget > 0 {
                let n = dust_budget.min((per_dust * amp).round() as i32);
                if n > 0 {
                    let lean = fx.rand_range(-1.0, 1.0);
                    fx.emit(
                        self.dust,
                        n as usize,
                        Emit {
                            position: pos,
                            radius: self.chord.radius() * 0.85,
                            direction: Some((c.side * lean).with_y(0.75).normalize()),
                            speed: s.dust_speed * amp,
                            speed_variance: 0.7,
                            spread: 0.9,
                            size: 1.0,
                            size_variance: 0.6,
                            life: s.dust_lifetime,
                            life_variance: 0.45,
                            spin: 0.0,
                            ..default()
                        },
                    );
                    dust_budget -= n;
                }
            }

            if grit_budget > 0 {
                let n = grit_budget.min((per_grit * amp).round() as i32);
                if n > 0 {
                    pos.y = 0.05;
                    fx.emit(
                        self.grit,
                        n as usize,
                        Emit {
                            position: pos,
                            radius: self.chord.radius() * 0.7,
                            direction: Some(Vec3::Y),
                            speed: s.grit_speed * amp,
                            speed_variance: 0.6,
                            spread: 0.55,
                            size: 1.0,
                            size_variance: 0.7,
                            life: s.grit_lifetime,
                            life_variance: 0.5,
                            spin: 7.0,
                            ..default()
                        },
                    );
                    grit_budget -= n;
                }
            }
        }

        if spark_budget > 0 {
            let pick = (fx.rand() * count as f32).floor() as usize;
            fx.emit(
                self.sparks,
                spark_budget as usize,
                Emit {
                    position: self.antinode_point(pick),
                    radius: self.chord.radius(),
                    direction: Some(Vec3::Y),
                    speed: s.spark_speed,
                    speed_variance: 0.8,
                    spread: 1.0,
                    size: 1.0,
                    size_variance: 0.7,
                    life: s.spark_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }
    }

    /// The strike: a pressure burst and a fan of sparks down the line.
    fn strike_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let pos = Self::strike_point(s, c);

        fx.burst(BurstMode::Air, pos, BurstOptions {
            radius: s.strike_size * 0.25,
            end_radius: s.strike_size * g.explosion_intensity,
            life: 0.45,
            intensity: s.strike_intensity,
            opacity: 0.8,
            fresnel: 2.0,
            displace: 0.3,
            color_a: Some(s.color_strike_a),
            color_b: Some(s.color_strike_b),
            color_c: Some(s.color_strike_c),
            ..default()
        });

        fx.emit(
            self.sparks,
            (s.strike_sparks * g.particle_count).round() as usize,
            Emit {
                position: pos,
                radius: 0.16,
                direction: Some(c.direction),
                speed: s.spark_speed * 1.3,
                speed_variance: 0.8,
                spread: 0.7,
                size: 1.0,
                size_variance: 0.7,
                life: s.spark_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );

        fx.shake(s.strike_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.strike_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.6 * g.explosion_intensity;
    }

    /// The reflection: the wavefront reaches the far end and comes back.
    fn reflect_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let far = c.point_at(1.0).with_y(s.line_height);

        fx.burst(BurstMode::Air, far, BurstOptions {
            radius: s.reflect_size * 0.2,
            end_radius: s.reflect_size * g.explosion_intensity,
            life: 0.6,
            intensity: s.reflect_intensity,
            opacity: 0.85,
            fresnel: 2.2,
            displace: 0.35,
            squash: 0.7,
            color_a: Some(s.color_strike_a),
            color_b: Some(s.color_strike_b),
            color_c: Some(s.color_strike_c),
            ..default()
        });

        fx.emit(
            self.sparks,
            (s.reflect_sparks * g.particle_count).round() as usize,
            Emit {
                position: far,
                radius: self.chord.radius() * 0.8,
                direction: Some((c.direction * -0.6).with_y(0.55).normalize()),
                speed: s.spark_speed * 1.8,
                speed_variance: 0.85,
                spread: 0.9,
                size: 1.0,
                size_variance: 0.8,
                life: s.spark_lifetime * 1.4,
                life_variance: 0.6,
                spin: 0.0,
                ..default()
            },
        );

        fx.shake(s.reflect_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }
}

impl Ability for Resonance {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let chord = Shell::new(fx, ShellOptions { mode: ShellMode::RingTrain, prefix: "chord".into(), rings: RING_CAPACITY, segments: 108, render_order: 14.0, ..default() });

        let pockets = (0..MAX_POCKETS)
            .map(|i| DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Shock, name: format!("resonance.pocket{i}"), ..default() }))
            .collect();

        // Dust lifted off the floor at the antinodes.
        let dust = fx.particles.get("resonance.dust", ParticleOptions { capacity: 2000, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 1.5;
        u.end_size = 0.2;
        u.size_in = 0.05;
        u.fade_in = 0.08;
        u.fade_out = 0.4;

        // Grit bouncing on the floor under them.
        let grit = fx.particles.get("resonance.grit", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.3;
        u.end_size = 0.7;
        u.fade_out = 0.7;

        let sparks = fx.particles.get("resonance.sparks", ParticleOptions { capacity: 2000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.3;
        u.end_size = 0.25;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        Resonance {
            chord,
            pockets,
            dust,
            grit,
            sparks,
            dust_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            spark_emitter: RateEmitter::default(),
            seed: 0.0,
            struck_at: -1.0,
            reflected_at: -1.0,
            breath: 1.0,
            establish: 0.0,
            live_span: 1.0,
            strike: Vec3::ZERO,
            light_pulse: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.chord.instance_count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// The light breathes with the standing wave.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        1.0 - self.light_pulse + self.light_pulse * self.breath
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.grit_emitter.reset();
        self.spark_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.struck_at = -1.0;
        self.reflected_at = -1.0;
        self.breath = 1.0;
        self.establish = 0.0;

        self.chord.set_visible(fx, true);
        self.sync(s, c, fx, 1.0);
        self.strike_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        self.antinode_fx(s, c, fx, dt, 0.25);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.struck_at = c.age;
        self.sync(s, c, fx, 1.0);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0..1 through the hold and 1..2 through the decay.
        let decay = if t <= 1.0 { 0.0 } else { saturate(t - 1.0) };
        self.sync(s, c, fx, 1.0 - ease::in_cubic(decay));

        // The reflection arrives one crossing of the line after the strike.
        if self.reflected_at < 0.0 && self.struck_at >= 0.0 {
            let travelled = (c.age - self.struck_at) * s.chord_ring_speed * fx.g.speed;
            if travelled >= self.live_span {
                self.reflected_at = c.age;
                self.reflect_fx(s, c, fx);
            }
        }

        // The light sits on the middle antinode.
        c.position = self.antinode_point(self.antinode_count() / 2);

        self.antinode_fx(s, c, fx, dt, self.establish * (1.0 - decay));
        fx.rumble(s.rumble * fx.g.camera_shake * self.establish * self.breath * (1.0 - decay), dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        for field in &mut self.pockets {
            field.set_visible(fx, false);
        }
        self.chord.set_visible(fx, false);
        self.struck_at = -1.0;
        self.reflected_at = -1.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Resonance>("resonance");
}
