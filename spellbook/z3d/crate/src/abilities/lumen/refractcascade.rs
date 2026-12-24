//! Refraction Cascade: a shot that reaches the far end by bouncing (the reference's
//! `RefractCascadeAbility`). Panes of glass hang in a zig-zag down the aimed line; the shot leaves
//! the hand, strikes the first, comes off at the reflected angle, crosses to the next, and lands on
//! the floor at the end, losing width and light at every bounce.
//!
//! The path is authored and the panes follow it: each pane's normal is the bisector of the two
//! legs meeting on it, `normalize(out − in)`, so a pane can't be aimed wrong. Every metre is read
//! from the live settings each frame, and a bounce fires when the front crosses its pane's share
//! of the live path.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::cascade_beam::{BeamState, MAX_BEAM_SEGMENTS, cascade_beam_shape, cascade_beam_uniforms};
use crate::math::{ease, lerp, saturate};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry};
use crate::settings::{Refractcascade as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::mirror::{Mirror, MirrorOptions, MirrorParams};

/// Panes the cascade may hang: one a leg, less the run to the floor.
const MAX_PANES: usize = MAX_BEAM_SEGMENTS - 1;
/// Samples along one leg.
const BEAM_NODES: usize = 24;
/// Facets around a leg.
const BEAM_SIDES: usize = 18;

pub struct RefractCascade {
    panes: Vec<Mirror>,
    beam: ShapeId,
    sparks: ParticleId,
    motes: ParticleId,
    dust: ParticleId,
    spark_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    dust_emitter: RateEmitter,
    /// The polyline: the hand, every pane in order, then the floor. Rewritten every frame.
    nodes: [Vec3; MAX_BEAM_SEGMENTS + 1],
    /// Each pane's arrival, as a share of the whole path.
    arrive: [f32; MAX_PANES],
    /// Which panes have been struck this cast.
    struck: [bool; MAX_PANES],
    /// The one dice roll a cast makes.
    seed: f32,
    /// Legs live this frame: panes + 1.
    legs: usize,
    pane_count: usize,
    light_pulse: f32,
    light_pulse_speed: f32,
}

impl RefractCascade {
    /// Panes hanging this cast, 1..4.
    fn pane_count(s: &Settings) -> usize {
        (s.pane_count.round() as i32).clamp(1, MAX_PANES as i32) as usize
    }

    /// Where the shot leaves the caster.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// Where pane `i` hangs.
    fn pane_point(&self, s: &Settings, c: &CastCtx, i: usize, count: usize) -> Vec3 {
        let share = if count <= 1 { 0.5 } else { i as f32 / (count - 1) as f32 };
        let at = lerp(s.pane_first, s.pane_last, share).clamp(0.02, 0.99);
        // Alternating sides, the throw tapering downrange.
        let sign = (if i % 2 == 0 { 1.0 } else { -1.0 }) * (if s.pane_side < 0.0 { -1.0 } else { 1.0 });
        let throw = s.pane_offset * s.pane_offset_taper.max(0.01).powi(i as i32) * sign;
        let p = c.point_at(at) + c.side * throw;
        p.with_y(s.pane_altitude + s.pane_rise * i as f32 + s.pane_bob * (c.age * s.pane_bob_speed * TAU + i as f32 * 1.7 + self.seed).sin())
    }

    /// Rewrites the polyline and each pane's arrival from the live settings. Returns the legs.
    fn resolve_nodes(&mut self, s: &Settings, c: &CastCtx) -> usize {
        let count = Self::pane_count(s);
        self.pane_count = count;

        self.nodes[0] = Self::hand_point(s, c);
        for i in 0..count {
            self.nodes[i + 1] = self.pane_point(s, c, i, count);
        }
        self.nodes[count + 1] = c.point_at(1.0).with_y(s.end_height);

        // The front reaches a pane when it reaches the pane, not when a timer says so.
        let mut total = 0.0;
        for i in 0..=count {
            total += self.nodes[i].distance(self.nodes[i + 1]);
        }
        let total = f32::max(total, 1e-4);
        let mut cursor = 0.0;
        for i in 0..count {
            cursor += self.nodes[i].distance(self.nodes[i + 1]);
            self.arrive[i] = cursor / total;
        }
        for i in count..MAX_PANES {
            self.arrive[i] = 2.0;
        }

        self.legs = count + 1;
        self.legs
    }

    /// A point on the drawn path at `s`, 0..1 of the whole polyline.
    fn path_point(&self, s: f32) -> Vec3 {
        let legs = self.legs;
        let mut total = 0.0;
        for i in 0..legs {
            total += self.nodes[i].distance(self.nodes[i + 1]);
        }
        let total = f32::max(total, 1e-4);

        let want = saturate(s) * total;
        let mut cursor = 0.0;
        for i in 0..legs {
            let length = self.nodes[i].distance(self.nodes[i + 1]);
            if want <= cursor + length || i == legs - 1 {
                let local = if length <= 1e-5 { 0.0 } else { saturate((want - cursor) / length) };
                return self.nodes[i].lerp(self.nodes[i + 1], local);
            }
            cursor += length;
        }
        self.nodes[legs]
    }

    /// How far the light has got along the whole polyline, 0..1.
    fn progress(c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel { c.u } else { 1.0 }
    }

    /// How far pane `i` has faded in: each comes up over `pane_stagger` of the span before the
    /// beam gets to it.
    fn pane_grow(&self, s: &Settings, c: &CastCtx, i: usize) -> f32 {
        if c.phase != CastPhase::Travel {
            return 1.0;
        }
        let lead = s.pane_stagger.max(0.01);
        saturate((c.u - (self.arrive[i] - lead)) / lead)
    }

    /// The live settings and this frame's polyline into the panes, the beam and the particles.
    fn sync_uniforms(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;
        let count = self.resolve_nodes(s, c);
        let panes = count - 1;

        for i in 0..MAX_PANES {
            if i >= panes {
                self.panes[i].set_visible(fx, false);
                continue;
            }
            let grow = self.pane_grow(s, c, i) * fade;
            if grow <= 0.01 {
                self.panes[i].set_visible(fx, false);
                continue;
            }

            // The normal is the bisector of the legs meeting on the pane.
            let incoming = (self.nodes[i + 1] - self.nodes[i]).normalize_or_zero();
            let outgoing = (self.nodes[i + 2] - self.nodes[i + 1]).normalize_or_zero();
            let mut normal = outgoing - incoming;
            if normal.length_squared() < 1e-8 {
                // Collinear legs: face the incoming light.
                normal = -incoming;
            }
            let normal = normal.normalize_or_zero();

            // An in-plane axis that keeps the pane standing up, then rolled about the normal (the
            // one turn that can't break the reflection).
            let mut along = Vec3::Y.cross(normal);
            if along.length_squared() < 1e-8 {
                along = c.side;
            }
            let roll = s.pane_roll + s.pane_roll_step * i as f32;
            let along = (Quat::from_axis_angle(normal, roll) * along.normalize_or_zero()).normalize_or_zero();

            let scale = lerp(s.pane_grow_scale, 1.0, ease::out_cubic(grow));
            let params = MirrorParams {
                width: (s.pane_width * scale).max(0.05),
                height: (s.pane_tall * scale).max(0.05),
                opacity: s.pane_opacity * g.opacity * grow,
                edge_fade: s.pane_edge_fade,
                corner: s.pane_corner,
                seed: self.seed + i as f32 * 3.7,
                resolution: s.pane_resolution,
                reflectivity: s.pane_reflectivity,
                fresnel: s.pane_fresnel * g.fresnel,
                fresnel_power: s.pane_fresnel_power,
                roughness: s.pane_roughness,
                blur_radius: s.pane_blur_radius,
                blur_taps: s.pane_blur_taps,
                rough_stretch: s.pane_rough_stretch,
                ripple: s.pane_ripple * g.noise_strength,
                ripple_scale: s.pane_ripple_scale * g.noise_frequency,
                ripple_speed: s.pane_ripple_speed * g.noise_speed,
                // Nearer panes are struck first and get the budget first.
                priority: s.pane_priority * (1.0 + (panes - i) as f32 * 0.15),
                color_tint: s.color_pane_tint,
                color_base: s.color_pane_base,
            };
            let pane = &mut self.panes[i];
            pane.set_visible(fx, true);
            pane.set_placement(self.nodes[i + 1], normal, along);
            pane.update(fx, &params);
        }

        // The beam.
        let state = BeamState { progress: Self::progress(c), fade, seed: self.seed };
        cascade_beam_uniforms(s, g, &self.nodes, count, &state).set(fx.shapes.get_mut(self.beam));
        let beam = fx.shapes.get_mut(self.beam);
        beam.visible = true;
        // (Where it sorts among transparent things.)
        beam.transform.translation = self.path_point(0.5);

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.beam_glow * 0.4 * g.glow;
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

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = 0.3 * g.turbulence;
    }

    /// The flash at the caster's hand as the shot leaves it.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.burst(
            BurstMode::Air,
            Self::hand_point(s, c),
            BurstOptions { radius: s.muzzle_size * 0.2, end_radius: s.muzzle_size * g.explosion_intensity, life: 0.3, intensity: s.muzzle_intensity, opacity: 0.85, fresnel: 1.6, displace: 0.4, color_a: Some(s.color_muzzle_a), color_b: Some(s.color_muzzle_b), color_c: Some(s.color_muzzle_c), ..default() },
        );
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    /// One bounce: a shell at the pane and sparks leaving along the outgoing leg.
    fn bounce_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, index: usize) {
        let g = fx.g;
        let pos = self.nodes[index + 1];

        fx.burst(
            BurstMode::Air,
            pos,
            BurstOptions { radius: s.bounce_size * 0.2, end_radius: s.bounce_size * g.explosion_intensity, life: 0.36, intensity: s.bounce_intensity, opacity: 0.8, fresnel: 1.8, displace: 0.3, squash: 0.75, color_a: Some(s.color_bounce_a), color_b: Some(s.color_bounce_b), color_c: Some(s.color_bounce_c), ..default() },
        );

        let out = (self.nodes[index + 2] - self.nodes[index + 1]).normalize_or_zero();
        fx.emit(
            self.sparks,
            (s.bounce_sparks * g.particle_count).round() as usize,
            Emit { position: pos, radius: 0.14, direction: Some(out), speed: s.spark_speed * 1.6, speed_variance: 0.8, spread: 0.5, size: 0.15, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
        );

        fx.flash(s.color_bounce_c, s.bounce_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.55 * g.explosion_intensity;
    }

    /// Sparks shed along the drawn part of the cascade, motes round the panes, dust at the far
    /// end. `scale` thins it once the beam is only holding.
    fn shed_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let reach = Self::progress(c).max(0.02);

        let spark_count = (self.spark_emitter.tick(dt, s.spark_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if spark_count > 0 {
            let at = fx.rand_range(0.02, 1.0) * reach;
            let pos = self.path_point(at);
            fx.emit(
                self.sparks,
                spark_count,
                Emit { position: pos, radius: s.beam_radius_near * 2.2, direction: Some(Vec3::Y), speed: s.spark_speed, speed_variance: 0.85, spread: 1.0, size: 0.12, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.55, spin: 0.0, ..default() },
            );
        }

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            // Round a pane the beam has already reached.
            let panes = self.legs - 1;
            let mut pick = 0;
            for i in (0..panes).rev() {
                if self.arrive[i] <= reach {
                    pick = i;
                    break;
                }
            }
            fx.emit(
                self.motes,
                mote_count,
                Emit { position: self.nodes[pick + 1], radius: s.mote_scatter, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.85, spread: 1.0, size: 0.07, size_variance: 0.6, life: s.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
            );
        }

        // Dust only once the last leg stands on the floor.
        if Self::progress(c) < 0.999 {
            return;
        }
        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            fx.emit(
                self.dust,
                dust_count,
                Emit { position: c.point_at(1.0).with_y(0.1), radius: s.scorch_radius * 2.2, direction: Some(Vec3::Y), speed: s.dust_speed, speed_variance: 0.7, spread: 0.85, size: 0.75, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.45, spin: 0.35, ..default() },
            );
        }
    }
}

impl Ability for RefractCascade {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let panes = (0..MAX_PANES).map(|i| Mirror::new(fx, MirrorOptions { resolution: 320.0, double_sided: true, render_order: 4.0, name: format!("RefractCascade:pane{i}"), ..default() })).collect();

        // Every leg, one draw.
        let beam = fx.shapes.add(cascade_beam_shape(BEAM_NODES, BEAM_SIDES, 12.0));
        fx.shapes.get_mut(beam).visible = false;

        // Sparks off the bounces and along the beam: velocity-stretched streaks.
        let sparks = fx.particles.get("refractcascade.sparks", ParticleOptions { capacity: 2000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.6;
        u.end_size = 0.24;
        u.size_in = 0.02;
        u.fade_in = 0.04;
        u.fade_out = 0.45;

        // Glass dust round the panes: it says there is a solid thing there.
        let motes = fx.particles.get("refractcascade.motes", ParticleOptions { capacity: 1400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.6;
        u.end_size = 0.2;
        u.size_in = 0.07;
        u.fade_in = 0.1;
        u.fade_out = 0.42;

        // Dust off the floor at the far end: not additive, so it occludes.
        let dust = fx.particles.get("refractcascade.dust", ParticleOptions { capacity: 1000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 1.8;
        u.end_size = 2.6;
        u.size_in = 0.12;
        u.fade_in = 0.16;
        u.fade_out = 0.32;

        RefractCascade {
            panes,
            beam,
            sparks,
            motes,
            dust,
            spark_emitter: RateEmitter::default(),
            mote_emitter: RateEmitter::default(),
            dust_emitter: RateEmitter::default(),
            nodes: [Vec3::ZERO; MAX_BEAM_SEGMENTS + 1],
            arrive: [2.0; MAX_PANES],
            struck: [false; MAX_PANES],
            seed: 0.0,
            legs: 2,
            pane_count: 1,
            light_pulse: 0.0,
            light_pulse_speed: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.legs + self.pane_count
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Glass rings; it doesn't gutter.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - self.light_pulse * (0.5 - 0.5 * (c.age * self.light_pulse_speed * TAU).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spark_emitter.reset();
        self.mote_emitter.reset();
        self.dust_emitter.reset();
        self.struck = [false; MAX_PANES];

        // The one thing a cast captures.
        self.seed = fx.rand() * 100.0;

        self.sync_uniforms(s, c, fx, 1.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_uniforms(s, c, fx, 1.0);

        // Polled against the live geometry, never scheduled.
        let panes = self.legs - 1;
        for i in 0..panes {
            if !self.struck[i] && c.u >= self.arrive[i] {
                self.struck[i] = true;
                self.bounce_fx(s, c, fx, i);
            }
        }

        // The light rides the head of the beam along the drawn path.
        c.position = self.path_point(c.u);

        self.shed_fx(s, c, fx, dt, 1.0);
        fx.rumble(s.rumble * 0.5 * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        self.sync_uniforms(s, c, fx, 1.0);
        // A pane the front skipped past inside one long frame still gets its bounce.
        let panes = self.legs - 1;
        for i in 0..panes {
            if !self.struck[i] {
                self.struck[i] = true;
                self.bounce_fx(s, c, fx, i);
            }
        }

        let pos = self.nodes[self.legs];
        let floor = c.point_at(1.0);

        // The shell where the last leg lands.
        fx.burst(
            BurstMode::Air,
            pos,
            BurstOptions { radius: s.burst_size * 0.2, end_radius: s.burst_size * g.explosion_intensity, life: 0.6, intensity: s.burst_intensity, opacity: 0.9, fresnel: 1.7, displace: 0.5, squash: 0.85, color_a: Some(s.color_bounce_a), color_b: Some(s.color_bounce_b), color_c: Some(s.color_bounce_c), ..default() },
        );

        // The ring and the burn on the floor under it.
        fx.decal(DecalType::Shockwave, floor, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.55, width: 0.045, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });
        let scorch = s.scorch_radius * fx.rand_range(1.5, 2.3);
        fx.decal(DecalType::Scorch, floor, DecalOptions { radius: scorch, life: s.scorch_life, intensity: s.scorch_intensity, color_a: Some(s.color_scorch), color_b: Some(s.color_ember), height: 0.015, ..default() });

        // Sparks out of the landing, dust off the floor under it.
        fx.emit(
            self.sparks,
            (s.burst_sparks * g.particle_count).round() as usize,
            Emit { position: pos, radius: 0.24, direction: Some((c.direction * 0.4).with_y(0.7).normalize()), speed: s.spark_speed * 2.1, speed_variance: 0.85, spread: 1.0, size: 0.18, size_variance: 0.8, life: s.spark_lifetime * 1.4, life_variance: 0.6, spin: 0.0, ..default() },
        );
        fx.emit(
            self.dust,
            (s.burst_dust * g.particle_count).round() as usize,
            Emit { position: floor, radius: s.scorch_radius * 2.0, direction: Some(Vec3::Y), speed: s.dust_speed * 2.0, speed_variance: 0.85, spread: 1.0, size: 1.2, size_variance: 0.8, life: s.dust_lifetime * 1.2, life_variance: 0.6, spin: 0.4, ..default() },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // Cubic on the way out: light doesn't dim, it stops.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync_uniforms(s, c, fx, fade);
        c.position = self.path_point(1.0);
        self.shed_fx(s, c, fx, dt, fade * if t <= 1.0 { 0.55 } else { 0.2 });
        fx.rumble(s.rumble * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        for pane in &mut self.panes {
            pane.set_visible(fx, false);
        }
        self.struck = [false; MAX_PANES];
        self.legs = 2;
        fx.shapes.get_mut(self.beam).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<RefractCascade>("refractcascade");
}
