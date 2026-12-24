//! Thunderclap: a far cast read by its delay (the reference's `ThunderclapAbility`). The light
//! and the pressure arrive at different times, so it is three beats and the middle one is empty:
//!
//! 1. `clap_time`: a hard white flash and a dome that is fully out within a tenth of a second
//!    and then gone. No dust, no debris, no shake.
//! 2. `gap_time`: nothing. The dome is not drawn, both refraction emitters are off, no emitter
//!    ticks and the light drops to `gap_glow`.
//! 3. `front_time`: the pressure front arrives. `front_rings` shock fronts cross out to
//!    `zone_radius` through two refraction emitters, one facing the camera for the air and one
//!    lying flat for the stone; the shake, the dust and the grit are all on this beat.
//!
//! The beats' ends are read from the settings every frame; a cast keeps one seed.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::decals::{DecalOptions, DecalType};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Thunderclap as Settings};
use crate::shell_block;
use crate::vfx::distortion::{DistortionFacing, DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};

/// How many points round the wavefront one frame's dust is split between: from one bearing
/// the ring of dust came out as a hose sweeping round the circle.
const RING_BATCHES: usize = 6;

pub struct Thunderclap {
    /// Beat 1: the dome, and the knot that carries it downrange.
    dome: Shell,
    /// Beat 3: the same wavefront written twice, in the air and in the floor.
    air: DistortionField,
    floor: DistortionField,
    dust: ParticleId,
    grit: ParticleId,
    dust_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    seed: f32,
    boomed: bool,
    /// Metres of the front's travel already paid out in dust rings.
    front_distance: f32,
    /// The beats, as last read (for the light): the clap's length, when the boom lands, the
    /// front's length, and the light's settings.
    clap: f32,
    boom_at: f32,
    front: f32,
    knot_fade: f32,
    gap_glow: f32,
    front_decay: f32,
}

fn clap_span(s: &Settings, g: &SpellbookSettings) -> f32 {
    (s.clap_time * g.lifetime).max(0.01)
}

fn gap_span(s: &Settings, g: &SpellbookSettings) -> f32 {
    (s.gap_time * g.lifetime).max(0.0)
}

fn front_span(s: &Settings, g: &SpellbookSettings) -> f32 {
    (s.front_time * g.lifetime).max(0.02)
}

/// The front's radius at `t3` of its beat, metres.
fn wave(s: &Settings, t3: f32) -> f32 {
    let eased = 1.0 - (1.0 - saturate(t3)).powf(s.front_expand.max(0.05));
    s.zone_radius.max(0.01) * eased
}

/// A point on the wavefront at a bearing, and the way out from the centre there.
fn ring_point(c: &CastCtx, anchor: Vec3, bearing: f32, radius: f32) -> (Vec3, Vec3) {
    let normal = c.side * bearing.cos() + c.direction * bearing.sin();
    (anchor + normal * radius, normal)
}

impl Thunderclap {
    /// Seconds since the front landed, across the impact and the fade.
    fn clock(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        if c.phase == CastPhase::Fade {
            return clap_span(s, g) + gap_span(s, g) + front_span(s, g) + c.fade_time;
        }
        c.impact_time
    }

    /// Feeds both refraction emitters and the particles. `t3`: 0..1 through the front's beat;
    /// `amp`: how hard the front is still pushing.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, t3: f32, amp: f32) {
        let g = fx.g;
        self.clap = clap_span(s, g);
        self.boom_at = self.clap + gap_span(s, g);
        self.front = front_span(s, g);
        self.knot_fade = s.knot_fade;
        self.gap_glow = s.gap_glow;
        self.front_decay = s.front_decay;

        let anchor = c.point_at(1.0);
        let wave = wave(s, t3);
        let radius = s.zone_radius.max(0.05);

        // The front in the air.
        self.air.set_anchor_xyz(anchor.x, radius * s.air_height.max(0.0) * 0.5, anchor.z);
        let air = DistortionParams {
            width: radius * s.air_span.max(0.2) * 2.0,
            height: radius * s.air_height.max(0.05),
            strength: s.air_strength * amp,
            radius,
            window: s.air_window,
            max_offset: s.air_max_offset,
            wave,
            thickness: s.air_thickness,
            compression: s.air_compression,
            rarefaction: s.air_rarefaction,
            rings: s.front_rings,
            ring_gap: s.front_ring_gap,
            ring_decay: s.front_ring_decay,
            depth_reject: s.front_depth_reject,
            depth_fade: s.front_depth_fade,
            perspective: s.air_perspective,
            perspective_ref: s.air_perspective_ref,
            seed: self.seed,
            ..default()
        };
        self.air.update(fx, &air);

        // And the same front in the floor.
        self.floor.set_anchor_xyz(anchor.x, s.floor_height.max(0.002), anchor.z);
        let floor = DistortionParams {
            width: radius * s.floor_span.max(0.2) * 2.0,
            height: radius * s.floor_span.max(0.2) * 2.0,
            strength: s.floor_strength * amp,
            radius,
            window: s.floor_window,
            max_offset: s.floor_max_offset,
            wave,
            thickness: s.floor_thickness,
            compression: s.floor_compression,
            rarefaction: s.floor_rarefaction,
            rings: s.front_rings,
            ring_gap: s.front_ring_gap,
            ring_decay: s.front_ring_decay,
            depth_reject: s.front_depth_reject,
            depth_fade: s.front_depth_fade,
            seed: self.seed + 11.0,
            ..default()
        };
        self.floor.update(fx, &floor);

        // The particle systems.
        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = 0.4 * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = s.grit_lifetime * 0.5 * g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;
    }

    /// The dome, on the floor under `at`. `t`: 0..1 through the clap.
    fn sync_dome(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, at: Vec3, t: f32, fade: f32) {
        let state = ShellState { origin: Some(at.with_y(0.0)), axis: Some(Vec3::Y), side: Some(c.side), t: saturate(t), fade: saturate(fade), seed: self.seed, ..default() };
        self.dome.sync(fx, &shell_block!(s, dome), &state);
    }

    /// The boom, once: the ring on the floor, the dust and chips it lifts, the shake.
    fn boom(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.front_distance = 0.0;
        let anchor = c.point_at(1.0);

        // The ring it leaves on the floor.
        fx.decal(DecalType::Shockwave, anchor, DecalOptions {
            radius: s.zone_radius.max(0.05),
            life: s.shock_life,
            width: s.shock_width,
            intensity: s.shock_intensity,
            color_a: Some(s.color_shock_a),
            color_b: Some(s.color_shock_b),
            ..default()
        });

        // The dust and the chips it lifts as it goes.
        let lifted = Emit {
            position: anchor,
            radius: s.zone_radius.max(0.05) * 0.2,
            direction: Some(Vec3::Y),
            speed: s.dust_speed * 1.4,
            speed_variance: 0.8,
            spread: 1.0,
            size: 1.1,
            size_variance: 0.6,
            life: s.dust_lifetime,
            life_variance: 0.45,
            spin: 0.35,
            ..default()
        };
        fx.emit(self.dust, (s.boom_dust * g.particle_count).round() as usize, lifted);
        fx.emit(self.grit, (s.boom_grit * g.particle_count).round() as usize, Emit { speed: s.grit_speed * 1.6, size: 0.12, life: s.grit_lifetime, spin: 9.0, ..lifted });

        fx.shake(s.boom_shake * g.explosion_intensity);
        fx.flash(s.color_boom_flash, s.boom_flash * g.explosion_intensity);
        c.light_boost = s.boom_light * g.explosion_intensity;
    }

    /// What the front lifts as it crosses: dust and grit round the wavefront, and a dust ring
    /// on the floor for every stretch it travels.
    fn front_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, wave: f32, amp: f32) {
        let g = fx.g;
        let anchor = c.point_at(1.0);

        let mut dust_count = (self.dust_emitter.tick(dt, s.dust_rate * amp, g) as f32 * g.particle_count).round() as i32;
        if dust_count > 0 {
            let batches = dust_count.min(RING_BATCHES as i32);
            let per = (dust_count as f32 / batches as f32).ceil() as i32;
            while dust_count > 0 {
                let bearing = fx.rand() * TAU;
                let (point, normal) = ring_point(c, anchor, bearing, wave);
                fx.emit(
                    self.dust,
                    per.min(dust_count) as usize,
                    Emit {
                        position: point.with_y(0.12),
                        radius: s.dust_size * 0.6,
                        direction: Some(normal.with_y(0.45).normalize()),
                        speed: s.dust_speed,
                        speed_variance: 0.7,
                        spread: saturate(s.dust_spread),
                        size: 0.9,
                        size_variance: 0.6,
                        life: s.dust_lifetime,
                        life_variance: 0.4,
                        spin: 0.3,
                        ..default()
                    },
                );
                dust_count -= per;
            }
        }

        let grit_count = (self.grit_emitter.tick(dt, s.grit_rate * amp, g) as f32 * g.particle_count).round() as i32;
        if grit_count > 0 {
            let bearing = fx.rand() * TAU;
            let (point, normal) = ring_point(c, anchor, bearing, wave);
            fx.emit(
                self.grit,
                grit_count as usize,
                Emit {
                    position: point.with_y(0.05),
                    radius: s.ring_radius * 0.4,
                    direction: Some(normal.with_y(1.1).normalize()),
                    speed: s.grit_speed,
                    speed_variance: 0.75,
                    spread: 0.7,
                    size: 0.1,
                    size_variance: 0.7,
                    life: s.grit_lifetime,
                    life_variance: 0.5,
                    spin: 8.0,
                    ..default()
                },
            );
        }

        // Puffs paid out per metre of the front's travel, not per second.
        let step = 1.0 / s.ring_rate.max(0.05);
        let mut guard = 24;
        while wave - self.front_distance >= step && guard > 0 {
            guard -= 1;
            self.front_distance += step;
            let bearing = fx.rand() * TAU;
            let (point, _) = ring_point(c, anchor, bearing, self.front_distance);
            let radius = s.ring_radius * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::DustRing, point, DecalOptions { radius, life: s.ring_life, intensity: s.ring_intensity, color_a: Some(s.color_ring_a), color_b: Some(s.color_ring_b), ..default() });
        }
    }
}

impl Ability for Thunderclap {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let dome = Shell::new(fx, ShellOptions { mode: ShellMode::Dome, prefix: "dome".into(), nodes: 40, sides: 56, ..default() });

        let air = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Shock, facing: Some(DistortionFacing::Billboard), render_order: 2.0, name: "thunderclap.air".into(), ..default() });
        let floor = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Shock, facing: Some(DistortionFacing::Ground), render_order: 1.0, name: "thunderclap.floor".into(), ..default() });

        // Dust lifted by the front.
        let dust = fx.particles.get("thunderclap.dust", ParticleOptions { capacity: 2200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.2;
        u.end_size = 3.4;
        u.size_in = 0.1;
        u.fade_in = 0.12;
        u.fade_out = 0.35;

        // Chips of the floor.
        let grit = fx.particles.get("thunderclap.grit", ParticleOptions { capacity: 1400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.3;
        u.end_size = 0.8;
        u.fade_out = 0.65;

        Thunderclap {
            dome,
            air,
            floor,
            dust,
            grit,
            dust_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            seed: 0.0,
            boomed: false,
            front_distance: 0.0,
            clap: 0.01,
            boom_at: 0.01,
            front: 0.02,
            knot_fade: 0.0,
            gap_glow: 0.0,
            front_decay: 1.0,
        }
    }

    /// The three beats together.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        clap_span(s, g) + gap_span(s, g) + front_span(s, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn instance_count(&self) -> usize {
        if self.dome.visible() { 1 } else { 0 }
    }

    /// The light: the knot's on the way, full for the clap, `gap_glow` through the gap, then
    /// the front's decay.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return saturate(self.knot_fade);
        }
        let local = if c.phase == CastPhase::Fade { self.boom_at + self.front + c.fade_time } else { c.impact_time };
        let gap = saturate(self.gap_glow);
        if local < self.clap {
            return 1.0;
        }
        if local < self.boom_at {
            return gap;
        }
        let t3 = saturate((local - self.boom_at) / self.front);
        gap + (1.0 - gap) * (1.0 - t3).powf(self.front_decay.max(0.05))
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.grit_emitter.reset();
        self.boomed = false;
        self.front_distance = 0.0;
        self.seed = fx.rand() * 100.0;

        self.dome.set_visible(fx, true);
        self.air.set_visible(fx, false);
        self.floor.set_visible(fx, false);
        self.sync(s, c, fx, 0.0, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, _dt: f32) {
        // The knot: the dome at its smallest, riding the front downrange.
        self.dome.set_visible(fx, true);
        self.sync_dome(s, c, fx, c.position, 0.0, saturate(s.knot_fade));
        self.sync(s, c, fx, 0.0, 0.0);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.boomed = false;
        self.front_distance = 0.0;

        // Beat 1: the light. No dust, no debris.
        fx.flash(s.color_clap_flash, s.clap_flash * g.explosion_intensity);
        fx.shake(s.clap_shake * g.explosion_intensity);
        c.light_boost = s.clap_light * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        let g = fx.g;
        let local = self.clock(s, c, g);
        let clap = clap_span(s, g);
        let boom_at = clap + gap_span(s, g);
        let front = front_span(s, g);

        let anchor = c.point_at(1.0);
        c.position = anchor.with_y((s.dome_radius_end * 0.35).max(0.1));

        // Beat 1: the dome is out and gone within the clap.
        let t1 = saturate(local / clap);
        let in_clap = local <= clap;
        self.dome.set_visible(fx, in_clap);
        self.sync_dome(s, c, fx, anchor, t1, if in_clap { 1.0 - t1 * t1 * t1 } else { 0.0 });

        // Beat 3, and the latch: tested against the live boundary, so it can re-arm.
        let t3 = saturate((local - boom_at) / front);
        if local < boom_at {
            self.boomed = false;
        } else if !self.boomed {
            self.boomed = true;
            self.boom(s, c, fx);
        }

        let crossing = local >= boom_at && t3 < 1.0;
        let amp = if crossing { (1.0 - t3).powf(s.front_decay.max(0.05)) } else { 0.0 };
        self.air.set_visible(fx, crossing);
        self.floor.set_visible(fx, crossing);
        self.sync(s, c, fx, t3, amp);

        if crossing {
            self.front_fx(s, c, fx, dt, wave(s, t3), amp);
            fx.rumble(s.front_rumble * amp, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.air.set_visible(fx, false);
        self.floor.set_visible(fx, false);
        self.dome.set_visible(fx, false);
        self.boomed = false;
        self.front_distance = 0.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Thunderclap>("thunderclap");
}
