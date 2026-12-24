//! Sporefall: a slab of spore haze settling over the aimed circle (the reference's
//! `SporefallAbility`). A raymarched box of spores lands, spreads out low over the ground, holds,
//! then creeps outward and sinks as it disperses; a pool of spore-stained ground grows under it,
//! motes rise off it and drift rolls out along the floor.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::hull_block;
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Sporefall as Settings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

pub struct Sporefall {
    slab: VolumeHull,
    pool: GroundField,
    motes: ParticleId,
    drift: ParticleId,
    mote_emitter: RateEmitter,
    drift_emitter: RateEmitter,
    seed: f32,
    /// Seconds since the slab landed: drives the spread, nothing else.
    spread_time: f32,
    /// The light's breathing (the reference reads it from the settings in `lightShimmer`).
    breathe: f32,
    breathe_rate: f32,
}

impl Sporefall {
    fn radius(s: &Settings) -> f32 {
        s.zone_radius.max(0.05)
    }

    fn centre_point(c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * c.length).with_y(0.0)
    }

    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    fn spread(&self, s: &Settings) -> f32 {
        ease::out_cubic(saturate(self.spread_time / s.seep_time.max(0.05)))
    }

    fn disperse(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / s.disperse_time.max(0.05))
    }

    /// How long a mote lives to rise from its birth height to its death height under its drag.
    fn mote_lifetime(s: &Settings, g: &SpellbookSettings) -> f32 {
        let k = s.mote_drag.max(0.05);
        let v = (s.mote_rise * g.particle_speed).max(0.01);
        let h = (s.mote_death_height - s.mote_birth_height).max(0.02);
        let ratio = (h * k / v).min(0.97);
        -(1.0 - ratio).ln() / k
    }

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, spread: f32, disperse: f32) {
        let g = fx.g;
        let r = Self::radius(s);
        let centre = Self::centre_point(c);
        self.breathe = s.light_breathe;
        self.breathe_rate = s.light_breathe_rate;

        // The slab.
        let reach = r * s.spore_radius * (s.spore_gather + (1.0 - s.spore_gather) * spread) * (1.0 + s.spore_creep * disperse);
        let thickness = (s.spore_thickness * (s.spore_heap + (1.0 - s.spore_heap) * spread)).max(0.02) * (1.0 - saturate(s.spore_sink) * disperse);
        let arrive = saturate(spread * 5.0);
        let fade = arrive * (1.0 - ease::in_quad(disperse));
        self.slab
            .place(Vec3::new(centre.x, s.spore_base, centre.z), Some(c.direction))
            .set_size(reach, thickness, reach)
            .set_fade(fx, fade)
            .sync(fx, &hull_block!(s, spore));

        // The pool.
        let pool_fade = 1.0 - ease::in_quad(disperse);
        self.pool.set_visible(fx, spread > 0.001 && pool_fade > 0.004);
        self.pool.update(
            fx,
            &GroundParams {
                centre: Some(centre),
                yaw: 0.0,
                height: s.pool_height,
                radius: r * s.pool_radius,
                grow: spread,
                recede: disperse,
                fade: pool_fade,
                seed: self.seed,
                edge: s.pool_edge,
                ragged: s.pool_ragged,
                ragged_scale: s.pool_ragged_scale,
                warp: s.pool_warp,
                relief: s.pool_relief,
                ambient: s.pool_ambient,
                specular: s.pool_specular,
                gloss: s.pool_gloss,
                cell: s.pool_cell,
                depth: s.pool_depth,
                flow: s.pool_flow,
                swirl: s.pool_swirl,
                detail: s.pool_detail,
                sharp: s.pool_sharp,
                speed: s.pool_speed,
                emissive: s.pool_emissive * g.glow,
                opacity: s.pool_opacity,
                depth_fade: s.pool_depth_fade,
                color_base: s.color_pool_base,
                color_edge: s.color_pool_edge,
                color_glow: s.color_pool_glow,
                color_deep: s.color_pool_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );

        // The two particle systems.
        let mote_life = Self::mote_lifetime(s, &g);
        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.speed_scale = s.mote_rise * g.particle_speed;
        motes.u.life_scale = mote_life;
        motes.u.drag = s.mote_drag.max(0.05);
        motes.u.gravity = Vec3::new(0.0, s.mote_sag, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.mote_glow * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let drift = fx.particles.sys(self.drift);
        drift.set_gradient(s.color_drift_a, s.color_drift_b, s.color_drift_c, Some(s.color_drift_d));
        drift.u.gravity = Vec3::new(0.0, s.drift_rise, 0.0);
        drift.u.size_scale = s.drift_size * g.particle_size;
        drift.u.life_scale = s.drift_lifetime * 0.5 * g.particle_lifetime;
        drift.u.speed_scale = s.drift_speed * g.particle_speed;
        drift.u.opacity = s.drift_opacity * g.opacity;
        drift.u.turbulence = 0.3 * g.turbulence;
    }

    /// The puff at the hand.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = Self::hand_point(s, c);
        fx.burst(
            BurstMode::Earth,
            hand,
            BurstOptions {
                radius: s.muzzle_size * 0.3,
                end_radius: s.muzzle_size * g.explosion_intensity,
                life: 0.6,
                intensity: s.muzzle_intensity,
                opacity: 0.4,
                fresnel: 1.2,
                displace: 0.45,
                squash: 0.7,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );
        self.emit_motes(s, fx, (18.0 * g.particle_count).round() as usize, hand, 0.18);
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;
    }

    /// Motes with a unit life and speed: the real ones live in the system's scales.
    fn emit_motes(&mut self, s: &Settings, fx: &mut Fx, count: usize, at: Vec3, spread: f32) {
        if count == 0 {
            return;
        }
        fx.emit(
            self.motes,
            count,
            Emit {
                position: at,
                radius: spread,
                direction: Some(Vec3::Y),
                speed: 1.0,
                speed_variance: s.mote_speed_variance,
                spread: s.mote_spread,
                size: 0.08,
                size_variance: 0.6,
                life: 1.0,
                life_variance: 0.0,
                spin: 0.0,
                ..default()
            },
        );
    }

    /// Drift dragged along the floor behind the travelling front.
    fn front_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let count = (self.drift_emitter.tick(dt, s.drift_rate * 0.5, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        fx.emit(
            self.drift,
            count,
            Emit {
                position: c.position.with_y(0.08),
                radius: 0.4,
                direction: Some((c.direction * 0.7).with_y(0.25).normalize()),
                speed: 1.0,
                speed_variance: 0.6,
                spread: 0.7,
                size: 0.6,
                size_variance: 0.5,
                life: 1.0,
                life_variance: 0.4,
                spin: 0.3,
                ..default()
            },
        );
    }

    /// Motes off the slab and drift rolling out from under it.
    fn field_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32, spread: f32) {
        let g = fx.g;
        let r = Self::radius(s) * spread;
        let centre = Self::centre_point(c);

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let bearing = fx.rand() * TAU;
            let d = r * s.mote_inset * fx.rand().sqrt();
            let at = Vec3::new(centre.x + bearing.cos() * d, s.mote_birth_height, centre.z + bearing.sin() * d);
            self.emit_motes(s, fx, mote_count, at, r * 0.06 + 0.05);
        }

        let drift_count = (self.drift_emitter.tick(dt, s.drift_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if drift_count > 0 {
            let bearing = fx.rand() * TAU;
            let d = r * s.drift_inset;
            fx.emit(
                self.drift,
                drift_count,
                Emit {
                    position: Vec3::new(centre.x + bearing.cos() * d, (s.spore_thickness * 0.35).max(0.04), centre.z + bearing.sin() * d),
                    radius: r * 0.1,
                    direction: Some(Vec3::new(bearing.cos(), 0.1, bearing.sin()).normalize()),
                    speed: 1.0,
                    speed_variance: 0.55,
                    spread: 0.4,
                    size: 0.75,
                    size_variance: 0.5,
                    life: 1.0,
                    life_variance: 0.35,
                    spin: 0.25,
                    ..default()
                },
            );
        }
    }
}

impl Ability for Sporefall {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Few steps: this volume covers a lot of screen and is nearly uniform inside.
        let slab = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Box, medium: Medium::Spore, max_steps: 36, render_order: 12.0, ..default() });
        let pool = GroundField::new(fx, GroundOptions { mode: GroundMode::Pool, additive: false, depth_test: true, render_order: Some(7.0), name: Some("SporePool".into()), ..default() });

        // Unit life and speed: the real ones are rewritten every frame.
        let motes = fx.particles.get("sporefall.motes", ParticleOptions { capacity: 1600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.end_size = 0.35;
        u.size_in = 0.14;
        u.fade_in = 0.16;
        u.fade_out = 0.55;

        let drift = fx.particles.get("sporefall.drift", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(drift).u;
        u.drag = 2.4;
        u.end_size = 3.2;
        u.size_in = 0.16;
        u.fade_in = 0.22;
        u.fade_out = 0.3;

        Sporefall {
            slab,
            pool,
            motes,
            drift,
            mote_emitter: RateEmitter::default(),
            drift_emitter: RateEmitter::default(),
            seed: 0.0,
            spread_time: 0.0,
            breathe: 0.0,
            breathe_rate: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        2
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.seep_time + s.hold_time) * g.lifetime).max(0.2)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.disperse_time.max(0.2)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - saturate(self.breathe) * 0.5 * (1.0 - (c.age * self.breathe_rate * TAU).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.drift_emitter.reset();
        self.spread_time = 0.0;
        self.seed = fx.rand() * 100.0;

        self.pool.clear_marks();
        self.slab.set_fade(fx, 0.0);
        self.pool.set_visible(fx, false);

        self.sync(s, c, fx, 0.0, 0.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 0.0, 0.0);
        c.position.y = s.light_height * 0.4;
        self.front_fx(s, c, fx, dt);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.spread_time = 0.0;
        let centre = Self::centre_point(c);

        // The low shell as the slab lands, squashed hard.
        fx.burst(
            BurstMode::Earth,
            centre.with_y(s.spore_thickness * 0.5),
            BurstOptions {
                radius: s.burst_size * 0.3,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 1.1,
                intensity: s.burst_intensity,
                opacity: 0.35,
                fresnel: 1.3,
                displace: 0.5,
                squash: 0.25,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        let r = Self::radius(s);
        self.emit_motes(s, fx, (s.burst_motes * g.particle_count).round() as usize, centre.with_y(s.mote_birth_height), r * 0.5);

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.6 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        if t <= 1.0 {
            self.spread_time += dt;
        }
        let spread = self.spread(s);
        let disperse = Self::disperse(s, c);

        self.sync(s, c, fx, spread, disperse);

        c.position = Self::centre_point(c).with_y(s.light_height * (1.0 - saturate(s.spore_sink) * disperse));

        self.field_fx(s, c, fx, dt, (1.0 - disperse) * if t <= 1.0 { 1.0 } else { 0.6 }, spread.max(0.05));
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.spread_time = 0.0;
        self.slab.set_fade(fx, 0.0);
        self.pool.set_visible(fx, false);
        self.pool.clear_marks();
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Sporefall>("sporefall");
}
