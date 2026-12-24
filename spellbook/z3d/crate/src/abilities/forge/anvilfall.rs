//! Anvilfall: an anvil drops out of the sky onto the far end of the cast line, dents the floor
//! and throws a pressure front, dust, chips and sparks (the reference's `AnvilfallAbility`).
//!
//! The anvil is one hard-surface body, rebuilt only when a shape setting changes. How fast it is
//! falling when it lands (its drop height over its travel time) is the load everything else
//! reads: how deep the dent is, how fast the shock runs, how hard the dust is thrown.

use std::f32::consts::{FRAC_PI_2, TAU};

use z3d_engine::prelude::*;

use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Anvilfall as Settings, SpellbookSettings};
use crate::shell_block;
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::hard_surface::{AnvilShape, BrushMode, HardMesh, HardMeshOptions, HardShape, HardSurfaceMaterial, HardSurfaceParams, ShapeCache, blackbody_color, heat_to_kelvin};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};

/// Dents along the anvil's foot, from its base to its horn.
const FOOT_MARKS: usize = 5;
/// Places round the foot the landing's particles are thrown from.
const CONTACT_BATCHES: usize = 6;

const SECTIONS: f32 = 26.0;
const CORNER_STEPS: f32 = 3.0;
const FILLET_PASSES: f32 = 4.0;
const HORN_SECTIONS: f32 = 10.0;
const HORN_STEPS: f32 = 12.0;

pub struct Anvilfall {
    metal: HardSurfaceMaterial,
    shapes: ShapeCache,
    anvil: HardMesh,
    /// The dent it leaves.
    dish: GroundField,
    /// The pressure front off the landing.
    shock: Shell,
    dust: ParticleId,
    chips: ParticleId,
    sparks: ParticleId,
    dust_emitter: RateEmitter,
    landed: bool,
    /// The cast's age when it landed, and the clock's time then.
    landed_at: f32,
    landed_time: f32,
    /// Rolled per cast.
    seed: f32,
    /// The cast line's length (what the fall's speed is worked out from).
    length: f32,
    land: Vec3,
    /// Where the anvil stands this frame.
    place: Vec3,
}

impl Anvilfall {
    fn travel_time(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (self.length / (s.speed * g.speed).max(0.2)).max(0.05)
    }

    /// Metres a second, on the frame it lands.
    fn impact_speed(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.drop_height.max(0.0) * s.fall_curve.max(0.05)) / self.travel_time(s, g)
    }

    /// How hard it lands, against the reference speed: 0 to 2.5.
    fn impact_load(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (self.impact_speed(s, g) / s.ref_speed.max(0.5)).clamp(0.0, 2.5)
    }

    fn dent_depth(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        s.dish_depth * self.impact_load(s, g).powf(s.dish_curve.max(0.05))
    }

    fn shock_time(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        let speed = (self.impact_speed(s, g) * s.shock_speed_ratio.max(0.01)).max(0.5);
        (s.shock_radius_end / speed).max(0.05)
    }

    fn landing_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.point_at(1.0) + c.direction * s.drift_forward + c.side * s.drift_side).with_y(0.0)
    }

    /// The height of the anvil's foot: falling, then bedding into its dent, then sinking away.
    fn seat_height(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings, fade_phase: f32) -> f32 {
        if !self.landed {
            let u = if c.phase == CastPhase::Travel { saturate(c.u) } else { 1.0 };
            return s.drop_height.max(0.0) * (1.0 - u.powf(s.fall_curve.max(0.05)));
        }
        let since = (c.age - self.landed_at).max(0.0);
        let settle = ease::out_cubic(saturate(since / s.settle_time.max(0.02)));
        let bed = (self.dent_depth(s, g) * saturate(s.dish_sink) + s.settle_drop) * settle;
        let exit = s.exit_sink * s.anvil_size * ease::in_quad(saturate(fade_phase));
        -(bed + exit)
    }

    fn yaw(&self, s: &Settings, c: &CastCtx) -> f32 {
        let spin_for = if self.landed { self.landed_at } else { c.age };
        self.seed * TAU + s.yaw_turns * TAU * spin_for
    }

    fn tilt(&self, s: &Settings, c: &CastCtx) -> f32 {
        if self.landed {
            return 0.0;
        }
        let u = if c.phase == CastPhase::Travel { saturate(c.u) } else { 1.0 };
        s.tilt * (1.0 - u).powf(s.tilt_settle.max(0.05))
    }

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, fade_phase: f32) {
        let g = fx.g;
        self.length = c.length;
        self.sync_shape(s);

        self.land = Self::landing_point(s, c);
        self.place = self.land.with_y(self.seat_height(s, c, g, fade_phase));
        let tilt = self.tilt(s, c);
        self.anvil.set_transform(Transform { translation: self.place, rotation: Quat::from_euler(EulerRot::XYZ, tilt, self.yaw(s, c), tilt * 0.4), scale: Vec3::splat(s.anvil_size.max(0.02)) });

        self.sync_metal(s, g);
        self.anvil.update(fx, &self.metal);
        self.sync_dent(s, c, fx, fade);
        self.sync_shock(s, c, fx, fade);
        self.sync_particles(s, fx);
    }

    fn sync_shape(&mut self, s: &Settings) {
        let shape = AnvilShape {
            sections: SECTIONS,
            corner_steps: CORNER_STEPS,
            fillet_passes: FILLET_PASSES,
            horn_sections: HORN_SECTIONS,
            horn_steps: HORN_STEPS,
            height: s.body_height.max(0.15),
            face_width: s.face_width.max(0.05),
            face_depth: s.face_depth.max(0.05),
            waist_width: s.waist_width.max(0.03),
            waist_depth: (s.waist_width * 0.92).max(0.03),
            waist_height: s.waist_height.max(0.03),
            base_width: s.base_width.max(0.05),
            base_depth: (s.base_width * 0.79).max(0.05),
            horn: s.horn_reach.max(0.0),
            horn_droop: s.horn_droop,
            fillet: saturate(s.fillet),
            corner: s.corner.clamp(0.0, 0.9),
            ..default()
        };
        let geometry = self.shapes.get(0, &HardShape::Anvil(shape));
        self.anvil.set_geometry(&geometry);
    }

    /// The steel, every frame.
    fn sync_metal(&mut self, s: &Settings, g: &SpellbookSettings) {
        self.metal.sync(&HardSurfaceParams {
            color_metal: s.color_metal,
            color_deep: s.color_deep,
            color_scale: s.color_scale,
            color_polish: s.color_polish,
            color_spec: s.color_spec,
            roughness: s.roughness,
            metalness: s.metalness,
            env_intensity: s.env_intensity,
            brush: BrushMode::from_index(s.brush_mode),
            brush_axis_x: s.brush_axis_x,
            brush_axis_y: s.brush_axis_y,
            brush_axis_z: s.brush_axis_z,
            anisotropy: s.anisotropy,
            specular: s.specular,
            grain: s.grain,
            grain_scale: s.grain_scale,
            grain_stretch: s.grain_stretch,
            scale: s.mill_scale,
            scale_scale: s.mill_scale_size,
            scale_sharp: s.mill_scale_sharp,
            pit: s.pit,
            pit_scale: s.pit_scale,
            wear: s.wear,
            wear_grain: s.wear_grain,
            heat: s.heat,
            heat_cold: s.heat_cold,
            heat_hot: s.heat_hot,
            heat_ref: s.heat_ref,
            heat_exponent: s.heat_exponent,
            heat_glow: s.heat_glow,
            heat_tint: s.heat_tint,
            heat_edge: s.heat_edge,
            glow: g.glow,
            shader_intensity: g.shader_intensity,
            noise_frequency: g.noise_frequency,
        });
    }

    fn sync_dent(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let radius = s.dish_radius.max(0.2);
        let depth = self.dent_depth(s, g);

        // The dents sit along the anvil's own long axis, loaded from its base to its horn: they
        // are placed again every frame, so they follow the settings.
        if self.landed {
            let span = s.anvil_size * s.dish_footprint;
            self.dish.clear_marks();
            for i in 0..FOOT_MARKS {
                let along = if FOOT_MARKS > 1 { i as f32 / (FOOT_MARKS - 1) as f32 - 0.5 } else { 0.0 };
                let load = saturate(crate::math::lerp(s.dish_base_load, s.dish_horn_load, i as f32 / (FOOT_MARKS - 1).max(1) as f32));
                self.dish.mark(0.0, (along * span) / radius, self.landed_time, load);
            }
        }

        let params = GroundParams {
            centre: Some(self.land),
            yaw: self.yaw(s, c) + FRAC_PI_2,
            height: s.dish_height,
            radius,
            length: radius * 2.0,
            grow: 1.0,
            recede: 0.0,
            progress: 1.0,
            fade,
            seed: self.seed * 100.0,

            edge: s.dish_edge,
            ragged: s.dish_ragged,
            ragged_scale: s.dish_ragged_scale,
            warp: s.dish_warp,

            relief: s.dish_relief,
            normal_step: s.dish_normal_step,
            ambient: s.dish_ambient,
            wrap: s.dish_wrap,
            specular: s.dish_specular,
            gloss: s.dish_gloss,
            parallax: s.dish_parallax,

            depth,
            lift: s.dish_lift,
            thickness: s.dish_rim_width,
            detail: s.dish_grain,
            speed: s.dish_dig,
            mark_life: s.dish_life,
            mark_radius: s.dish_mark_radius,

            additive: false,
            emissive: s.dish_emissive,
            opacity: s.dish_opacity,
            depth_fade: s.dish_depth_fade,
            color_base: s.color_dish_base,
            color_edge: s.color_dish_edge,
            color_glow: s.color_dish_glow,
            color_deep: s.color_dish_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.dish.update(fx, &params);
        self.dish.set_visible(fx, self.landed && fade > 0.004);
    }

    fn sync_shock(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        if !self.landed {
            self.shock.set_visible(fx, false);
            return;
        }
        let since = (c.age - self.landed_at - s.shock_delay).max(0.0);
        let t = saturate(since / self.shock_time(s, fx.g));
        let fade = fade * (1.0 - t) * (1.0 - t);
        let state = ShellState { origin: Some(self.land), axis: Some(Vec3::Y), side: Some(c.side), span: s.shock_span, t, fade, seed: self.seed * 100.0 };
        self.shock.sync(fx, &shell_block!(s, shock), &state);
        self.shock.set_visible(fx, fade > 0.004);
    }

    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let load = self.impact_load(s, g);

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * load * g.particle_speed * 0.2;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = s.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = 1.6 * g.glow;
        sparks.u.stretch = s.spark_stretch;
    }

    /// The colour steel throws sparks at this heat, pulled towards the spark setting.
    fn spark_tint(s: &Settings) -> Vec3 {
        blackbody_color(heat_to_kelvin(saturate(s.heat), s.heat_cold, s.heat_hot)).lerp(s.color_spark_a, 1.0 - saturate(s.spark_heat_tint))
    }

    /// Throws `total` particles outwards from places round the foot.
    fn ring_emit(&self, fx: &mut Fx, system: ParticleId, total: usize, radius: f32, height: f32, up: f32, scatter: f32, emit: Emit) {
        if total == 0 {
            return;
        }
        let per = ((total as f32 / CONTACT_BATCHES as f32).round() as usize).max(1);
        let mut left = total as i64;
        for i in 0..CONTACT_BATCHES {
            if left <= 0 {
                break;
            }
            let angle = (i as f32 / CONTACT_BATCHES as f32 + self.seed) * TAU;
            let (cz, cx) = angle.sin_cos();
            let position = Vec3::new(self.land.x + cx * radius, height, self.land.z + cz * radius);
            let direction = Vec3::new(cx, up.max(0.05), cz).normalize();
            fx.emit(system, per.min(left as usize), Emit { position, direction: Some(direction), radius: scatter, ..emit });
            left -= per as i64;
        }
    }
}

impl Ability for Anvilfall {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let anvil = HardMesh::new(fx, HardMeshOptions { name: "anvilfall.anvil".into(), capacity: 1, cast_shadow: true });

        // The dent darkens the floor, so it is laid over it.
        let mut dish = GroundField::new(fx, GroundOptions { mode: GroundMode::Pock, marks: FOOT_MARKS, additive: false, depth_test: true, name: Some("AnvilDent".into()), ..default() });
        dish.set_visible(fx, false);

        let mut shock = Shell::new(fx, ShellOptions { mode: ShellMode::Pressure, prefix: "shock".into(), nodes: 40, sides: 40, render_order: 12.0, ..default() });
        shock.set_visible(fx, false);

        let dust = fx.particles.get("anvilfall.dust", ParticleOptions { capacity: 2200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.2;
        u.end_size = 3.2;
        u.size_in = 0.09;
        u.fade_in = 0.1;
        u.fade_out = 0.34;

        let chips = fx.particles.get("anvilfall.chips", ParticleOptions { capacity: 1400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.24;
        u.end_size = 0.8;
        u.fade_out = 0.72;

        let sparks = fx.particles.get("anvilfall.sparks", ParticleOptions { capacity: 1200, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.5;
        u.end_size = 0.22;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        Anvilfall {
            metal: HardSurfaceMaterial::new(false),
            shapes: ShapeCache::new(1),
            anvil,
            dish,
            shock,
            dust,
            chips,
            sparks,
            dust_emitter: RateEmitter::default(),
            landed: false,
            landed_at: 0.0,
            landed_time: 0.0,
            seed: 0.0,
            length: 1.0,
            land: Vec3::ZERO,
            place: Vec3::ZERO,
        }
    }

    fn instance_count(&self) -> usize {
        1
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        let busy = (self.shock_time(s, g) + s.shock_delay).max(s.settle_time).max(s.dust_lifetime * 0.6);
        ((busy + s.hold_time) * g.lifetime).max(0.3)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.2)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.94 + 0.06 * (c.age * 2.1).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.seed = fx.rand();
        self.landed = false;
        self.landed_at = 0.0;
        self.dish.clear_marks();
        self.dish.set_visible(fx, false);
        self.shock.set_visible(fx, false);
        self.anvil.visible = true;
        self.sync(s, c, fx, 0.0, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0, 0.0);
        // The light falls with the anvil.
        c.position = self.place + Vec3::Y * (s.anvil_size * 0.4);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.length = c.length;
        let load = self.impact_load(s, g);

        self.landed = true;
        self.landed_at = c.age;
        self.landed_time = fx.time;
        self.dish.set_visible(fx, true);
        self.sync(s, c, fx, 1.0, 0.0);

        let rim = (s.anvil_size * 0.5).max(0.1);
        let count = |n: f32| (n * g.particle_count).round().max(0.0) as usize;

        // Dust rolls out along the floor.
        let dust = Emit { speed: s.dust_speed * load, speed_variance: 0.8, spread: 0.7, size: 1.0, size_variance: 0.55, life: s.dust_lifetime, life_variance: 0.45, spin: 0.4, ..default() };
        self.ring_emit(fx, self.dust, count(s.dust_count), rim * 1.15, s.dust_height, 0.55, rim * 0.6, dust);

        // Chips of floor, thrown flatter the more they spray.
        let chips = Emit { speed: s.chip_speed * load, speed_variance: 0.85, spread: 0.55, size: 0.1, size_variance: 0.75, life: s.chip_lifetime, life_variance: 0.5, spin: 11.0, ..dust };
        self.ring_emit(fx, self.chips, count(s.chip_count), rim, 0.05, 1.0 - saturate(s.chip_spray), rim * 0.4, chips);

        // Sparks, the colour the steel's heat makes them.
        let sparks = Emit { speed: s.spark_speed * load, speed_variance: 0.9, spread: 0.5, size: 0.16, size_variance: 0.8, life: s.spark_lifetime, life_variance: 0.55, spin: 0.0, tint: Some(Self::spark_tint(s)), ..chips };
        self.ring_emit(fx, self.sparks, count(s.spark_count), rim * 0.9, 0.08, 0.35, rim * 0.3, sparks);

        fx.shake(s.impact_shake * load * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * load * g.explosion_intensity);
        c.light_boost = s.light_intensity * load * 0.9 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let g = fx.g;
        // `t` runs 0 to 1 while it stands, then 1 to 2 while it sinks away.
        let fade_phase = if t <= 1.0 { 0.0 } else { saturate((t - 1.0 - s.exit_start) / (1.0 - s.exit_start).max(0.05)) };
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade, fade_phase);
        c.position = self.land.with_y(s.light_height);

        // Dust keeps lifting off the dent for a moment after the landing.
        let settle = if c.phase == CastPhase::Impact { 1.0 - saturate(t / 0.7) } else { 0.0 };
        let rate = s.dust_rate * settle * self.impact_load(s, g);
        let count = (self.dust_emitter.tick(dt, rate, g) as f32 * g.particle_count).round() as usize;
        if count > 0 {
            fx.emit(
                self.dust,
                count,
                Emit { position: self.land.with_y(s.dust_height * 0.6), radius: (s.anvil_size * 0.8).max(0.1), direction: Some(Vec3::Y), speed: s.dust_speed * 0.3, speed_variance: 0.7, spread: 0.95, size: 0.8, size_variance: 0.5, life: s.dust_lifetime * 0.8, life_variance: 0.4, spin: 0.3, ..default() },
            );
        }
        fx.rumble(s.settle_rumble * fade * settle * g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.landed = false;
        self.landed_at = 0.0;
        self.dish.clear_marks();
        self.dish.set_visible(fx, false);
        self.shock.set_visible(fx, false);
        self.anvil.visible = false;
        self.anvil.update(fx, &self.metal);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Anvilfall>("anvilfall");
}
