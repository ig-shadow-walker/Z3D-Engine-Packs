//! Mycelial Web: the ability that is under the floor (the reference's `MyceliumAbility`). Nothing
//! draws a network: a fungal mat runs out beneath the flagstones and the only thing on screen is
//! light escaping through the stone's seams and pores (the seep quad), plus a damp patch where
//! the network stops (a `GroundField` WET, darker than the floor) and sparse spores and vapour.
//!
//! Beats: run (the growth front travels the line), knot (the mat creeps past the target and the
//! far end goes damp), rot (abandoned from the caster outward while the damp dries rim-inward).

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::materials::mycelium_seep::{MyceliumSeepU, SeepState, mycelium_seep_shape, seep_sync};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Mycelium as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};

const TAU: f32 = std::f32::consts::TAU;

pub struct Mycelium {
    seep: ShapeId,
    seep_u: MyceliumSeepU,
    damp: GroundField,
    spores: ParticleId,
    vapour: ParticleId,
    spore_emitter: RateEmitter,
    vapour_emitter: RateEmitter,
    /// Re-rolled per cast so two mats do not partition the floor the same way.
    seed: f32,
    /// Seconds since the front landed. Drives the creep and nothing else.
    knot_time: f32,
    /// Metres of front travel already paid out in spore puffs.
    puff_distance: f32,
    /// For the light's breathing.
    breathe: f32,
    breathe_rate: f32,
}

impl Mycelium {
    /// Where the cast leaves the caster.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// How far past the target the mat has crept, 0..1.
    fn creep(&self, s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return 0.0;
        }
        ease::out_cubic(saturate(self.knot_time / s.creep_time.max(0.05)))
    }

    /// The mat's full length in metres, creep included.
    fn reach(&self, s: &Settings, c: &CastCtx) -> f32 {
        c.length * (1.0 + s.creep_reach.max(0.0) * self.creep(s, c))
    }

    /// Half-width of the lane at `t` along it, metres (the shader's taper).
    fn lane_half(s: &Settings, t: f32) -> f32 {
        (s.lane_half_width * (1.0 - saturate(s.lane_taper) * saturate(t))).max(0.02)
    }

    /// The live settings into the seep quad, the damp and both particle systems.
    /// `retreat`: 0..1 how far the mat has been abandoned from the caster; `fade`: the master dim.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, retreat: f32, fade: f32) {
        let g = fx.g;
        let creep = self.creep(s, c);
        let reach = self.reach(s, c);

        // The seep quad. The grow is divided by the creep, so the drawn front sits at the same
        // world point during travel however far the mat will eventually reach.
        let state = SeepState {
            length: reach,
            grow: if c.phase == CastPhase::Travel { saturate((c.u * c.length) / reach.max(0.01)) } else { 1.0 },
            retreat,
            fade,
            seed: self.seed,
        };
        seep_sync(&mut self.seep_u, &state, s, g);
        // Centred on the middle of the mat and yawed onto the heading, re-derived as it creeps.
        let mid = c.point_at(0.5 * (reach / c.length.max(0.01)));
        self.seep_u.centre = Vec3::new(mid.x, s.seep_height, mid.z);
        self.seep_u.yaw = c.direction.x.atan2(c.direction.z);
        let (region, power, shard) = fx.hooks.disrupt_uniforms();
        self.seep_u.disrupt_region = region;
        self.seep_u.disrupt_power = power;
        self.seep_u.disrupt_shard = shard;
        let shape = fx.shapes.get_mut(self.seep);
        self.seep_u.set(shape);
        shape.visible = fade > 0.004;

        // The damp: dries from the rim inward while the glow dies back from the caster outward.
        let far = c.point_at(1.0);
        self.damp.set_visible(fx, creep > 0.001 && fade > 0.004);
        self.damp.update(
            fx,
            &GroundParams {
                centre: Some(far),
                yaw: 0.0,
                height: s.damp_height,
                radius: s.damp_radius.max(0.1),
                grow: creep,
                recede: retreat,
                fade,
                seed: self.seed,
                edge: s.damp_edge,
                ragged: s.damp_ragged,
                ragged_scale: s.damp_ragged_scale,
                warp: s.damp_warp,
                relief: s.damp_relief,
                ambient: s.damp_ambient,
                specular: s.damp_specular,
                gloss: s.damp_gloss,
                cell: s.damp_cell,
                lift: s.damp_lift,
                depth: s.damp_depth,
                flow: s.damp_flow,
                detail: s.damp_detail,
                speed: s.damp_speed,
                wind_angle: s.damp_wind_angle,
                emissive: s.damp_emissive * g.glow,
                opacity: s.damp_opacity,
                depth_fade: s.damp_depth_fade,
                color_base: s.color_damp_base,
                color_edge: s.color_damp_edge,
                color_glow: s.color_damp_glow,
                color_deep: s.color_damp_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );

        // The two particle systems.
        let spores = fx.particles.sys(self.spores);
        spores.set_gradient(s.color_spore_a, s.color_spore_b, s.color_spore_c, Some(s.color_spore_d));
        spores.u.gravity = Vec3::new(0.0, s.spore_sag, 0.0);
        spores.u.drag = s.spore_drag.max(0.05);
        spores.u.size_scale = s.spore_size * g.particle_size * 7.0;
        spores.u.life_scale = s.spore_lifetime * 0.5 * g.particle_lifetime;
        spores.u.speed_scale = s.spore_rise * g.particle_speed;
        spores.u.opacity = g.opacity;
        spores.u.glow = s.spore_glow * g.glow;
        spores.u.turbulence = s.spore_turbulence * g.turbulence;

        let vapour = fx.particles.sys(self.vapour);
        vapour.set_gradient(s.color_vapour_a, s.color_vapour_b, s.color_vapour_c, Some(s.color_vapour_d));
        vapour.u.gravity = Vec3::new(0.0, s.vapour_rise, 0.0);
        vapour.u.size_scale = s.vapour_size * g.particle_size;
        vapour.u.life_scale = s.vapour_lifetime * 0.5 * g.particle_lifetime;
        vapour.u.speed_scale = s.vapour_speed * g.particle_speed;
        vapour.u.opacity = s.vapour_opacity * g.opacity;
        vapour.u.turbulence = 0.25 * g.turbulence;
    }

    /// The cough of spores at the hand as the mat is put into the ground.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = Self::hand_point(s, c);

        fx.burst(
            BurstMode::Earth,
            hand,
            BurstOptions {
                radius: s.muzzle_size * 0.3,
                end_radius: s.muzzle_size * g.explosion_intensity,
                life: 0.55,
                intensity: s.muzzle_intensity,
                opacity: 0.35,
                fresnel: 1.2,
                displace: 0.4,
                squash: 0.7,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        self.emit_spores(s, fx, (14.0 * g.particle_count).round() as usize, hand, 0.2);

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.35 * g.explosion_intensity;
    }

    /// Releases `count` spores in a ball of `spread` metres about `at`.
    fn emit_spores(&self, s: &Settings, fx: &mut Fx, count: usize, at: Vec3, spread: f32) {
        if count == 0 {
            return;
        }
        // Unit speed: the metres a second live in the speed scale, rewritten every frame.
        fx.emit(
            self.spores,
            count,
            Emit {
                position: at,
                radius: spread,
                direction: Some(Vec3::Y),
                speed: 1.0,
                speed_variance: s.spore_speed_variance,
                spread: s.spore_spread,
                size: 0.07,
                size_variance: 0.65,
                life: 1.0,
                life_variance: 0.45,
                spin: 0.0,
                ..default()
            },
        );
    }

    /// Spores leaking out along the lit part of the mat, and vapour off the damp.
    /// `scale`: 0..1, thinned out once the mat is only holding.
    fn lane_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let reach = if c.phase == CastPhase::Travel { c.u.max(0.02) } else { 1.0 };

        let spore_count = (self.spore_emitter.tick(dt, s.spore_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if spore_count > 0 {
            let t = fx.rand() * reach;
            let half = Self::lane_half(s, t);
            // Off the spine by a real fraction of the lane, so the leak follows the band.
            let pos = (c.point_at(t) + c.side * fx.rand_range(-half, half)).with_y(s.spore_birth_height);
            self.emit_spores(s, fx, spore_count, pos, half * 0.25 + 0.05);
        }

        let vapour_count = (self.vapour_emitter.tick(dt, s.vapour_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if vapour_count > 0 {
            // Off the damp once the front has landed; off the growth front before that.
            let at = if c.phase == CastPhase::Travel { c.u } else { 1.0 };
            let mut pos = c.point_at(at);
            let bearing = fx.rand() * TAU;
            let spill = s.damp_radius.max(0.1) * 0.75 * fx.rand().sqrt();
            pos.x += bearing.cos() * spill;
            pos.z += bearing.sin() * spill;
            pos.y = s.vapour_birth_height;
            fx.emit(
                self.vapour,
                vapour_count,
                Emit {
                    position: pos,
                    radius: s.damp_radius.max(0.1) * 0.2,
                    direction: Some(Vec3::new(bearing.cos() * 0.4, 1.0, bearing.sin() * 0.4).normalize()),
                    speed: 1.0,
                    speed_variance: 0.55,
                    spread: 0.5,
                    size: 0.7,
                    size_variance: 0.5,
                    life: 1.0,
                    life_variance: 0.4,
                    spin: 0.2,
                    ..default()
                },
            );
        }
    }

    /// A puff of spores every `1 / puff_rate` metres of front travel (distance-driven, so the
    /// puffs are evenly spaced whatever the speed).
    fn front_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let step = 1.0 / s.puff_rate.max(0.05);
        while c.front - self.puff_distance >= step {
            self.puff_distance += step;
            let t = saturate(self.puff_distance / c.length);
            let half = Self::lane_half(s, t);
            let pos = (c.point_at(t) + c.side * fx.rand_range(-half, half)).with_y(s.spore_birth_height);
            self.emit_spores(s, fx, (s.puff_spores * g.particle_count).round() as usize, pos, half * 0.3 + 0.06);
        }
    }
}

impl Ability for Mycelium {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Under the damp's colour and over it in light: the wet stone is composited first.
        let mut desc = mycelium_seep_shape();
        desc.depth_bias = 8.0;
        let seep = fx.shapes.add(desc);
        fx.shapes.get_mut(seep).visible = false;

        let damp = GroundField::new(fx, GroundOptions { mode: GroundMode::Wet, additive: false, depth_test: true, render_order: Some(6.0), name: Some("MyceliumDamp".into()), ..default() });

        let spores = fx.particles.get("mycelium.spores", ParticleOptions { capacity: 1400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.35, ..default() });
        let u = &mut fx.particles.sys(spores).u;
        u.end_size = 0.4;
        u.size_in = 0.18;
        u.fade_in = 0.22;
        u.fade_out = 0.5;

        let vapour = fx.particles.get("mycelium.vapour", ParticleOptions { capacity: 900, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(vapour).u;
        u.drag = 2.6;
        u.end_size = 2.8;
        u.size_in = 0.2;
        u.fade_in = 0.25;
        u.fade_out = 0.35;

        Mycelium {
            seep,
            seep_u: MyceliumSeepU::default(),
            damp,
            spores,
            vapour,
            spore_emitter: RateEmitter::default(),
            vapour_emitter: RateEmitter::default(),
            seed: 0.0,
            knot_time: 0.0,
            puff_distance: 0.0,
            breathe: 0.0,
            breathe_rate: 0.0,
        }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.creep_time + s.hold_time) * g.lifetime).max(0.2)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.rot_time.max(0.2)
    }

    fn instance_count(&self) -> usize {
        // Two meshes, neither instanced.
        2
    }

    /// A slow breathe, not a flicker: light from under the floor has no business snapping.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - saturate(self.breathe) * 0.5 * (1.0 - (c.age * self.breathe_rate * TAU).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spore_emitter.reset();
        self.vapour_emitter.reset();
        self.knot_time = 0.0;
        self.puff_distance = 0.0;
        self.breathe = s.light_breathe;
        self.breathe_rate = s.light_breathe_rate;

        // The one thing a cast captures, besides the moment the front landed.
        self.seed = fx.rand() * 100.0;

        self.damp.clear_marks();
        self.damp.set_visible(fx, false);
        fx.shapes.get_mut(self.seep).visible = true;

        self.sync(s, c, fx, 0.0, 1.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.breathe = s.light_breathe;
        self.breathe_rate = s.light_breathe_rate;
        self.sync(s, c, fx, 0.0, 1.0);

        // The light rides the growth front, low: this is light coming out of the floor.
        c.position.y = s.light_height;

        self.front_fx(s, c, fx);
        self.lane_fx(s, c, fx, dt, 1.0);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.knot_time = 0.0;
        let far = c.point_at(1.0);

        // The mat knotting up: a low, wide, almost transparent shell.
        fx.burst(
            BurstMode::Earth,
            far.with_y(s.damp_height + 0.05),
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 1.0,
                intensity: s.burst_intensity,
                opacity: 0.3,
                fresnel: 1.3,
                displace: 0.45,
                squash: 0.22,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        self.emit_spores(s, fx, (s.burst_spores * g.particle_count).round() as usize, far.with_y(s.spore_birth_height), s.damp_radius.max(0.1) * 0.6);

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.breathe = s.light_breathe;
        self.breathe_rate = s.light_breathe_rate;
        if t <= 1.0 {
            self.knot_time += dt;
        }

        // `t` runs 0..1 while the mat holds, then 1..2 while it rots. The die-back is eased out
        // and the dim eased in.
        let rot = if t <= 1.0 { 0.0 } else { saturate(t - 1.0) };
        let retreat = ease::out_quad(rot) * saturate(s.die_back);
        let fade = 1.0 - ease::in_quad(rot);

        self.sync(s, c, fx, retreat, fade);

        // The light settles into the knot at the far end and sinks with it.
        let creep = self.creep(s, c);
        c.position = c.point_at(lerp(1.0, 1.0 + s.creep_reach.max(0.0) * 0.5, creep));
        c.position.y = s.light_height * (1.0 - 0.5 * rot);

        self.lane_fx(s, c, fx, dt, fade * if t <= 1.0 { 0.7 } else { 0.3 });
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.knot_time = 0.0;
        self.puff_distance = 0.0;
        let shape = fx.shapes.get_mut(self.seep);
        shape.visible = false;
        self.seep_u.fade = 0.0;
        self.seep_u.set(shape);
        self.damp.set_visible(fx, false);
        self.damp.clear_marks();
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Mycelium>("mycelium");
}
