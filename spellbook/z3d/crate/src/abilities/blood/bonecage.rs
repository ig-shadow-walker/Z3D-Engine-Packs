//! Bone Cage: a call runs out to a circle, a ring of ribs comes up through the floor rim first,
//! lays over into a dome, stands, then withers and goes back under (the reference's
//! `BonecageAbility`). Dry bone lit by the scene: no glow, chips and dust that aren't additive,
//! and a broken floor where each rib came through.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::materials::bone_rib::{BONE_RIB_SHAPE, bone_rib_geometry, bone_rib_shape, bone_shape, bone_uniforms};
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Bonecage as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::growth_field::{Breach, GrowthEmerge, GrowthField, GrowthLayout, GrowthOptions, GrowthParams, growth_params, growth_disrupt_uniforms};

pub struct Bonecage {
    ribs: GrowthField,
    /// The broken floor: a crater where each rib came through.
    floor: GroundField,
    grit: ParticleId,
    dust: ParticleId,
    dust_emitter: RateEmitter,
    centre: Vec3,
    /// Seconds since the call landed.
    rise_time: f32,
    seed: f32,
    /// The light's shimmer this frame (the cage smothers it as it shuts).
    shimmer: f32,
}

impl Bonecage {
    fn radius(s: &Settings) -> f32 {
        s.zone_radius.max(0.1)
    }

    /// The middle of the cage, on the floor.
    fn centre_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// The casting hand.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// 0..1: the ring coming up.
    fn raise(&self, s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return 0.0;
        }
        saturate(self.rise_time / s.raise_time.max(0.05))
    }

    /// 0..1: the ribs laying over into a dome.
    fn closure(&self, s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return 0.0;
        }
        ease::out_cubic(saturate((self.rise_time - s.raise_time) / s.close_time.max(0.05)))
    }

    /// Chips, a puff of dust and a crater where a rib breaks the surface.
    fn on_breach(&mut self, s: &Settings, fx: &mut Fx, breach: &Breach) {
        let g = fx.g;
        let r = Self::radius(s);

        // (Stamped with the effects' clock, which a crater's weathering is read against.)
        self.floor.mark((breach.position.x - self.centre.x) / r, (breach.position.z - self.centre.z) / r, fx.time, saturate(0.4 + breach.radius / s.rib_girth.max(0.05) * 0.6));

        let chips = (s.breach_grit * g.particle_count).round() as usize;
        if chips > 0 {
            fx.emit(
                self.grit,
                chips,
                Emit {
                    position: breach.position.with_y(0.05),
                    radius: breach.radius * 1.6,
                    direction: Some(Vec3::Y),
                    speed: s.grit_speed,
                    speed_variance: 0.8,
                    spread: 0.85,
                    size: 0.1,
                    size_variance: 0.7,
                    life: s.grit_lifetime,
                    life_variance: 0.5,
                    spin: 9.0,
                    ..default()
                },
            );
        }

        let puff = (s.breach_dust * g.particle_count * saturate(breach.height / s.rib_length.max(0.1))).round() as usize;
        if puff > 0 {
            fx.emit(
                self.dust,
                puff,
                Emit {
                    position: breach.position.with_y(0.08),
                    radius: breach.radius * 2.2,
                    direction: Some(Vec3::Y),
                    speed: s.dust_speed,
                    speed_variance: 0.6,
                    spread: 0.9,
                    size: 0.55,
                    size_variance: 0.5,
                    life: s.dust_lifetime,
                    life_variance: 0.4,
                    spin: 0.3,
                    ..default()
                },
            );
        }
    }

    /// Reads everything again and rebuilds the cage. `rot`: 0..1, the cage going back under.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, rot: f32) {
        let g = fx.g;
        let r = Self::radius(s);
        let close = self.closure(s, c);
        self.centre = Self::centre_point(c);
        self.shimmer = 1.0 - saturate(s.light_smother) * close;

        self.ribs.sync_geometry(&bone_rib_shape(s));

        let p = GrowthParams {
            layout: GrowthLayout::Zone,
            emerge: GrowthEmerge::Push,
            centre: Some(self.centre),
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            radius: r * s.rib_ring,
            inner_radius: r * s.rib_inner,
            radial_curve: s.rib_radial_curve,
            radial_jitter: s.rib_radial_jitter,
            angle_jitter: s.rib_angle_jitter,
            height_near: s.rib_length_inner,
            height: s.rib_length,
            height_curve: s.rib_length_curve,
            height_jitter: s.rib_length_jitter,
            min_height: 0.05,
            radius_near: s.rib_girth_inner,
            radius2: s.rib_girth,
            radius_curve: s.rib_girth_curve,
            radius_jitter: s.rib_girth_jitter,
            min_radius: 0.02,
            // Negative: the ribs lean in over the middle, further as the cage shuts.
            lean: -(s.rib_lean_open + (s.rib_lean_shut - s.rib_lean_open) * close),
            lean_jitter: s.rib_lean_jitter,
            lean_ramp: s.rib_lean_ramp,
            lean_forward: Some(0.0),
            lean_outward: 1.0,
            twist: s.rib_roll,
            tilt: s.rib_tilt,
            rise_time: s.rib_rise_time,
            rise_overshoot: s.rib_overshoot,
            settle: s.rib_settle,
            spring_rate: s.rib_spring,
            emerge_sink: s.rib_sink,
            birth_scale: s.rib_birth_scale,
            birth_fade: s.rib_birth_fade,
            breach_at: s.rib_breach_at,
            sink_depth: s.rib_sink_depth,
            randomness: g.randomness,
            ..growth_params()
        };
        self.ribs.update(fx, c.age, &p, rot);
        for breach in self.ribs.take_breaches() {
            self.on_breach(s, fx, &breach);
        }

        let opacity = s.bone_opacity * g.opacity * (1.0 - ease::in_quad(rot) * s.crumble_fade);
        bone_uniforms(s, g, rot * s.wither_depth, opacity, growth_disrupt_uniforms(fx)).set(fx.shapes.get_mut(self.ribs.shape()));

        let fade = 1.0 - ease::in_quad(rot);
        let floor = GroundParams {
            centre: Some(self.centre),
            yaw: 0.0,
            height: s.floor_height,
            radius: r * s.floor_radius,
            grow: 1.0,
            recede: 0.0,
            fade,
            seed: self.seed,
            edge: s.floor_edge,
            ragged: s.floor_ragged,
            ragged_scale: s.floor_ragged_scale,
            warp: s.floor_warp,
            relief: s.floor_relief,
            normal_step: s.floor_normal_step,
            ambient: s.floor_ambient,
            specular: s.floor_specular,
            gloss: s.floor_gloss,
            parallax: s.floor_parallax,
            cell: s.floor_cell,
            lift: s.floor_lift,
            depth: s.floor_depth,
            detail: s.floor_detail,
            sharp: s.floor_sharp,
            speed: s.floor_speed,
            mark_life: s.floor_mark_life,
            mark_radius: s.floor_mark_radius,
            emissive: s.floor_emissive,
            opacity: s.floor_opacity,
            depth_fade: s.floor_depth_fade,
            color_base: s.color_floor_base,
            color_edge: s.color_floor_edge,
            color_glow: s.color_floor_glow,
            color_deep: s.color_floor_deep,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        // Nothing to draw until the first rib is through.
        self.floor.set_visible(fx, self.floor.mark_count() > 0 && fade > 0.004);
        self.floor.update(fx, &floor);

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = 0.5 * g.particle_lifetime;
        dust.u.speed_scale = g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = 0.3 * g.turbulence;
    }

    /// The cast: a dull thump at the hand, no light.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = Self::hand_point(s, c);

        fx.burst(
            BurstMode::Earth,
            hand,
            BurstOptions { radius: s.muzzle_size * 0.3, end_radius: s.muzzle_size * g.explosion_intensity, life: 0.45, intensity: s.muzzle_intensity, opacity: 0.4, fresnel: 1.1, displace: 0.35, squash: 0.8, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        fx.emit(
            self.dust,
            (12.0 * g.particle_count).round() as usize,
            Emit {
                position: hand,
                radius: 0.2,
                direction: Some((c.direction * 0.5).with_y(0.4).normalize()),
                speed: s.dust_speed,
                speed_variance: 0.6,
                spread: 0.8,
                size: 0.4,
                size_variance: 0.5,
                life: s.dust_lifetime,
                life_variance: 0.4,
                spin: 0.3,
                ..default()
            },
        );

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.3 * g.explosion_intensity;
    }

    /// Dust sifting up off the floor inside the ring.
    fn cage_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32, scale: f32) {
        let count = (self.dust_emitter.tick(dt, s.dust_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let bearing = fx.rand() * TAU;
        let r = Self::radius(s) * s.rib_ring * fx.rand().sqrt();
        fx.emit(
            self.dust,
            count,
            Emit {
                position: Vec3::new(self.centre.x + bearing.cos() * r, s.dust_birth_height, self.centre.z + bearing.sin() * r),
                radius: Self::radius(s) * 0.12,
                direction: Some(Vec3::new(bearing.cos() * 0.25, 1.0, bearing.sin() * 0.25).normalize()),
                speed: s.dust_speed * 0.6,
                speed_variance: 0.5,
                spread: 0.6,
                size: 0.6,
                size_variance: 0.5,
                life: s.dust_lifetime,
                life_variance: 0.4,
                spin: 0.2,
                ..default()
            },
        );
    }
}

impl Ability for Bonecage {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // (The first ribs are the reference's defaults; `sync_geometry` remakes them from the
        // spell's settings on the first frame.)
        let ribs = GrowthField::new(fx, GrowthOptions { variants: 3, capacity: 288, render_order: 2.0, cast_shadow: true, receive_shadow: true, ..GrowthOptions::new(Box::new(bone_rib_geometry), bone_shape(), &BONE_RIB_SHAPE) });
        let floor = GroundField::new(fx, GroundOptions { mode: GroundMode::Pock, marks: 16, additive: false, depth_test: true, render_order: Some(6.0), name: Some("BonecageFloor".into()), ..default() });

        // Chips of flagstone, lit by the scene.
        let grit = fx.particles.get("bonecage.grit", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.3;
        u.end_size = 0.7;
        u.fade_out = 0.65;

        // Bone dust: pale, not additive.
        let dust = fx.particles.get("bonecage.dust", ParticleOptions { capacity: 1100, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.2;
        u.end_size = 2.6;
        u.size_in = 0.16;
        u.fade_in = 0.2;
        u.fade_out = 0.35;

        Bonecage { ribs, floor, grit, dust, dust_emitter: RateEmitter::default(), centre: Vec3::ZERO, rise_time: 0.0, seed: 0.0, shimmer: 1.0 }
    }

    fn instance_count(&self) -> usize {
        self.ribs.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.raise_time + s.close_time + s.hold_time) * g.lifetime).max(0.2)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.crumble_time.max(0.2)
    }

    /// The cage smothers its light as it shuts.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        self.shimmer
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.rise_time = 0.0;
        self.seed = fx.rand() * 100.0;

        self.ribs.clear(fx);
        self.ribs.plant(fx, s.rib_count.round().max(0.0) as usize, 0.0);
        self.floor.clear_marks();
        self.floor.set_visible(fx, false);

        self.sync(s, c, fx, 0.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 0.0);
        c.position.y = s.light_height * 0.5;
        self.cage_fx(s, fx, dt, 0.25);

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.rise_time = 0.0;
        self.centre = Self::centre_point(c);

        fx.burst(
            BurstMode::Air,
            self.centre.with_y(s.rib_length * 0.2),
            BurstOptions { radius: s.burst_size * 0.3, end_radius: s.burst_size * g.explosion_intensity, life: 0.8, intensity: s.burst_intensity, opacity: 0.28, fresnel: 1.4, displace: 0.4, squash: 0.35, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        if t <= 1.0 {
            self.rise_time += dt;
        }
        // Rim first: the ring comes up from the outside in.
        self.ribs.trigger_radial(c.age, self.raise(s, c), s.rise_stagger, true, true);

        let rot = if t <= 1.0 { 0.0 } else { saturate(t - 1.0) };
        self.sync(s, c, fx, rot);

        c.position = Self::centre_point(c).with_y(s.light_height);
        self.cage_fx(s, fx, dt, (1.0 - rot) * if t <= 1.0 { 1.0 } else { 0.4 });
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.rise_time = 0.0;
        self.ribs.clear(fx);
        self.floor.clear_marks();
        self.floor.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Bonecage>("bonecage");
}
