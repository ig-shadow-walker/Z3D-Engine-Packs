//! Shatterlance: ice shards converge over the caster and weld into a fluted lance, which hangs,
//! bobbing, while it charges, then flies down the line and bursts at the end into a spray of
//! shards across a sheet of ice that spreads over the floor (the reference's
//! `ShatterlanceAbility`).

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::glacial_lance::{IntakeFrame, LANCE_SHAPE, MAX_INTAKE, intake_mesh, intake_shape_desc, intake_uniforms, lance_fragment_geometry, lance_geometry, lance_shape, lance_shape_desc, lance_uniforms};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Shatterlance as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::growth_field::{GrowthEmerge, GrowthField, GrowthLayout, GrowthOptions, GrowthParams, growth_disrupt_uniforms};
use crate::vfx::shatter_field::{ShatterField, ShatterLayout, ShatterLook, ShatterOptions, ShatterParams};

const MAX_FRAGMENTS: usize = 256;
const FRAGMENT_VARIANTS: usize = 2;
/// The break is thrown in this many batches down the lance's length.
const BREAK_BATCHES: usize = 12;

pub struct Shatterlance {
    lance: GrowthField,
    intake: ShapeId,
    intake_count: usize,
    /// How many shards the intake's mesh was last built with.
    intake_built: usize,
    frags: ShatterField,
    sheet: GroundField,
    motes: ParticleId,
    chips: ParticleId,
    mist: ParticleId,
    mote_emitter: RateEmitter,
    mist_emitter: RateEmitter,
    seed: f32,
    sheet_time: f32,
    /// The light's charge pulse, kept for `light_shimmer` (which has no settings).
    light_pulse: f32,
    light_pulse_speed: f32,
    wind_up: f32,
}

/// 0..1 through the wind-up.
fn assembly(s: &Settings, c: &CastCtx) -> f32 {
    saturate(c.age / s.assembly.max(0.01))
}

/// How far down the line the lance's point is.
fn tip_distance(s: &Settings, c: &CastCtx) -> f32 {
    lerp(s.hover_forward, c.length, c.u)
}

/// The lance's height: it bobs while it hovers, and steadies as it flies.
fn lance_height(s: &Settings, c: &CastCtx) -> f32 {
    s.lance_height + (c.age * s.hover_bob_speed * TAU).sin() * s.hover_bob * (1.0 - c.u)
}

/// The lance's length as a share of its full length: it forms from a seed.
fn length_form(s: &Settings, c: &CastCtx) -> f32 {
    lerp(s.form_seed, 1.0, assembly(s, c).powf(s.form_length_curve.max(0.05)))
}

fn radius_form(s: &Settings, c: &CastCtx) -> f32 {
    lerp(s.form_seed, 1.0, assembly(s, c).powf(s.form_radius_curve.max(0.05)))
}

/// The lance's centre.
fn lance_hub(s: &Settings, c: &CastCtx) -> Vec3 {
    let mut out = c.origin + c.direction * (tip_distance(s, c) - s.lance_length * length_form(s, c) * 0.5);
    out.y = lance_height(s, c);
    out
}

impl Shatterlance {
    fn growth(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> GrowthParams {
        let form = length_form(s, c);
        GrowthParams {
            layout: GrowthLayout::Line,
            emerge: GrowthEmerge::Scale,
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: tip_distance(s, c) - s.lance_length * form,
            cluster_radius: 0.0,
            height_jitter: 0.0,
            radius_jitter: 0.0,
            lean_jitter: 0.0,
            lean_ramp: 1.0,
            lean_forward: Some(1.0),
            lean_outward: 0.0,
            tilt: 0.0,
            crown: 0.0,
            peak: 1.0,
            rubble: 0.0,
            rise_time: 0.02,
            rise_overshoot: 0.0,
            birth_scale: 1.0,
            height_near: s.lance_length * form,
            height: s.lance_length * form,
            radius_near: s.lance_radius * radius_form(s, c),
            radius2: s.lance_radius * radius_form(s, c),
            base_height: lance_height(s, c),
            lean: s.lance_lean,
            twist: s.lance_roll,
            birth_fade: (s.assembly * 0.12).max(0.05),
            randomness: g.randomness,
            ..default()
        }
    }

    fn ground(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings, grow: f32, recede: f32, fade: f32) -> GroundParams {
        GroundParams {
            centre: Some(c.point_at(1.0)),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.sheet_height,
            radius: s.sheet_radius,
            seed: self.seed,
            grow,
            recede,
            fade,
            edge: s.sheet_edge,
            ragged: s.sheet_ragged,
            ragged_scale: s.sheet_ragged_scale,
            warp: s.sheet_warp,
            relief: s.sheet_relief,
            normal_step: s.sheet_normal_step,
            ambient: s.sheet_ambient,
            wrap: s.sheet_wrap,
            specular: s.sheet_specular,
            gloss: s.sheet_gloss,
            parallax: s.sheet_parallax,
            cell: s.sheet_cell,
            cell_jitter: s.sheet_cell_jitter,
            seam: s.sheet_seam,
            thickness: s.sheet_thickness,
            lift: s.sheet_lift,
            detail: s.sheet_detail,
            wind_angle: 0.0,
            additive: false,
            emissive: s.sheet_emissive,
            opacity: s.sheet_opacity,
            depth_fade: s.sheet_depth_fade,
            color_base: s.color_sheet_base,
            color_edge: s.color_sheet_edge,
            color_glow: s.color_sheet_glow,
            color_deep: s.color_sheet_deep,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        }
    }

    fn shatter(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> ShatterParams {
        ShatterParams {
            layout: ShatterLayout::Line,
            origin: Some(c.origin),
            direction: Some(c.direction),
            side: Some(c.side),
            length: c.length,
            width: s.lance_radius * 2.0,
            inherit: Some(c.direction * (s.speed * g.speed * s.frag_inherit)),
            inherit_scale: 1.0,
            spawn_radius: s.frag_spawn_radius,
            spawn_height: s.frag_spawn_height,
            speed: s.frag_speed,
            speed_jitter: s.frag_speed_jitter,
            spread: s.frag_spread,
            up_bias: s.frag_up_bias,
            gravity: s.frag_gravity,
            drag: s.frag_drag,
            size: s.frag_size,
            size_jitter: s.frag_size_jitter,
            shrink: s.frag_shrink,
            shrink_power: s.frag_shrink_power,
            spin: s.frag_spin,
            spin_jitter: s.frag_spin_jitter,
            lifetime: s.frag_lifetime,
            floor: s.frag_floor,
            floor_spin: s.frag_floor_spin,
            randomness: g.randomness,
            ..default()
        }
    }

    fn sheet_growth(&self, s: &Settings, c: &CastCtx) -> f32 {
        if self.sheet_time < 0.0 {
            return 0.0;
        }
        saturate((c.age - self.sheet_time) / s.sheet_grow.max(0.02))
    }

    fn sheet_recede(&self, s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        let k = saturate(c.fade_time / s.fade_time.max(0.05));
        let hold = s.sheet_hold.min(0.98);
        saturate((k - hold) / (1.0 - hold))
    }

    fn sync_uniforms(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;
        self.wind_up = s.assembly;
        let wind = assembly(s, c);

        lance_uniforms(s, g, wind, growth_disrupt_uniforms(fx)).set(fx.shapes.get_mut(self.lance.shape()));

        let count = (s.intake_count.round().max(0.0) as usize).min(MAX_INTAKE);
        let frame = IntakeFrame {
            hub: lance_hub(s, c),
            axis: c.direction,
            side: c.side,
            assembly: wind,
            lance_half: s.lance_length * length_form(s, c) * 0.5,
            lance_radius: s.lance_radius * radius_form(s, c),
            seed: self.seed,
            fade: 1.0 - saturate((wind - 0.92) / 0.08),
        };
        let shape = fx.shapes.get_mut(self.intake);
        intake_uniforms(s, g, &frame).set(shape);
        self.intake_count = count;
        if count > 0 && count != self.intake_built {
            self.intake_built = count;
            shape.set_mesh(intake_mesh(count));
        }
        shape.visible = count > 0;

        self.frags.sync(&ShatterLook {
            color_a: Some(s.color_frag_a),
            color_b: Some(s.color_frag_b),
            color_edge: Some(s.color_frag_edge),
            opacity: s.frag_opacity * g.opacity,
            glow: s.frag_glow * g.glow,
            rim: s.frag_rim,
            rim_power: s.frag_rim_power,
            shade: s.frag_shade,
            ambient: s.frag_ambient,
            fade_start: s.frag_fade_start,
            soft: s.frag_soft,
            ..default()
        });

        // The three particle systems.
        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 0.95 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;
        motes.u.swirl = s.mote_swirl;
        motes.u.swirl_expand = -s.mote_converge.min(0.99);

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = s.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = s.chip_lifetime * 0.5 * g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(s.color_mist_a, s.color_mist_b, s.color_mist_c, Some(s.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, s.mist_rise, 0.0);
        mist.u.size_scale = s.mist_size * g.particle_size;
        mist.u.life_scale = s.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = s.mist_speed * g.particle_speed;
        mist.u.opacity = s.mist_opacity * g.opacity;
        mist.u.turbulence = 0.4 * g.turbulence;
    }

    fn sync_fields(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.lance.sync_geometry(&lance_shape(s));
        let growth = self.growth(s, c, g);
        self.lance.update(fx, c.age, &growth, 0.0);
        let shatter = self.shatter(s, c, g);
        self.frags.update(fx, c.age, &shatter);
        let grow = self.sheet_growth(s, c);
        let ground = self.ground(s, c, g, grow, self.sheet_recede(s, c), saturate(grow * 4.0));
        self.sheet.update(fx, &ground);
        self.sheet.set_visible(fx, grow > 0.0);
    }

    fn charge_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let count = (self.mote_emitter.tick(dt, s.mote_rate, g) as f32 * g.particle_count).round() as usize;
        if count > 0 {
            let position = lance_hub(s, c);
            fx.emit(
                self.motes,
                count,
                Emit { position, radius: s.mote_shell, anchor: Some(position), direction: Some(Vec3::Y), speed: 0.0, speed_variance: 0.0, spread: 1.0, inherit: None, size: 0.07, size_variance: 0.6, life: s.mote_lifetime, life_variance: 0.35, spin: 0.0, tint: None },
            );
        }
        fx.rumble(s.charge_shake * assembly(s, c) * g.camera_shake, dt);
    }

    fn sheet_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = (self.mist_emitter.tick(dt, s.mist_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let spread = s.sheet_radius * self.sheet_growth(s, c);
        let position = c.point_at(1.0).with_y(0.15);
        fx.emit(
            self.mist,
            count,
            Emit { position, radius: spread.max(0.1), anchor: None, direction: Some(Vec3::Y), speed: s.mist_speed, speed_variance: 0.7, spread: 1.0, inherit: None, size: 1.0, size_variance: 0.5, life: s.mist_lifetime, life_variance: 0.4, spin: 0.4, tint: None },
        );
    }

    fn break_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let total = ((s.fragment_count * g.particle_count).round().max(0.0) as usize).min(MAX_FRAGMENTS);
        let per = ((total as f32 / BREAK_BATCHES as f32).round() as usize).max(1);
        let span = saturate(s.lance_length / c.length.max(0.5));
        for batch in 0..BREAK_BATCHES {
            let along = 1.0 - span * (1.0 - (batch as f32 + 0.5) / BREAK_BATCHES as f32);
            let lateral = fx.rand_range(-0.9, 0.9);
            self.frags.burst(fx, c.age, per, along, lateral);
        }
    }
}

impl Ability for Shatterlance {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let lance = GrowthField::new(fx, GrowthOptions { variants: 1, capacity: 1, render_order: 2.0, cast_shadow: true, receive_shadow: true, ..GrowthOptions::new(Box::new(lance_geometry), lance_shape_desc(), &LANCE_SHAPE) });

        let intake = fx.shapes.add(intake_shape_desc());

        let frags = ShatterField::new(fx, lance_fragment_geometry, ShatterOptions { variants: FRAGMENT_VARIANTS, capacity: MAX_FRAGMENTS, render_order: 6.0, name: Some("Shatterlance:frags".into()), ..default() });

        let mut sheet = GroundField::new(fx, GroundOptions { mode: GroundMode::Plate, additive: false, name: Some("Shatterlance:sheet".into()), ..default() });
        sheet.set_visible(fx, false);

        let motes = fx.particles.get("shatterlance.motes", ParticleOptions { capacity: 2400, shape: ParticleShape::Soft, additive: true, swirl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 2.2;
        u.end_size = 0.1;
        u.size_in = 0.05;
        u.fade_in = 0.1;
        u.fade_out = 0.3;

        let chips = fx.particles.get("shatterlance.chips", ParticleOptions { capacity: 2000, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.28;
        u.end_size = 0.75;
        u.fade_out = 0.72;

        let mist = fx.particles.get("shatterlance.mist", ParticleOptions { capacity: 2000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 2.0;
        u.end_size = 3.0;
        u.size_in = 0.12;
        u.fade_in = 0.16;
        u.fade_out = 0.3;

        Shatterlance {
            lance,
            intake,
            intake_count: 0,
            intake_built: MAX_INTAKE,
            frags,
            sheet,
            motes,
            chips,
            mist,
            mote_emitter: RateEmitter::new(0.0),
            mist_emitter: RateEmitter::new(0.0),
            seed: 0.0,
            sheet_time: -1.0,
            light_pulse: 0.0,
            light_pulse_speed: 1.0,
            wind_up: 1.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.lance.count() + self.frags.count() + self.intake_count
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let charging = 1.0 - saturate(c.age / self.wind_up.max(0.01));
        1.0 - self.light_pulse * charging * (0.5 - 0.5 * (c.age * self.light_pulse_speed * TAU).cos())
    }

    /// The lance holds over the caster until it has formed, then flies.
    fn advance(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) -> bool {
        let wind = s.assembly.max(0.0);
        if c.age < wind {
            return false;
        }
        let speed = s.speed * fx.g.speed;
        let since = c.age - wind;
        c.front += speed * ease::out_quad(saturate(since / 0.04)) * dt;
        let previous = c.u;
        c.u = saturate(c.front / c.length);
        c.position = c.point_at(c.u);
        c.u >= 1.0 && previous < 1.0
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.mist_emitter.reset();
        self.sheet_time = -1.0;
        self.seed = fx.rand() * 100.0;
        self.frags.clear(fx);
        self.lance.clear(fx);
        self.lance.plant(fx, 1, 1.0);
        self.lance.trigger_index(0.0, 0, 0.0);
        self.sync_uniforms(s, c, fx);
        self.sync_fields(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_uniforms(s, c, fx);
        self.sync_fields(s, c, fx);
        c.position = lance_hub(s, c);
        if c.age < s.assembly {
            self.charge_fx(s, c, fx, dt);
            return;
        }
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.sheet_time = c.age;
        self.break_fx(s, c, fx);
        self.lance.clear(fx);

        let target = c.point_at(1.0);
        let position = target.with_y(s.frag_spawn_height);

        // The shell of pulverised ice.
        fx.burst(
            BurstMode::Frost,
            position,
            BurstOptions { radius: s.burst_size * 0.2, end_radius: s.burst_size * g.explosion_intensity, life: 0.8, intensity: s.burst_intensity, opacity: 0.9, fresnel: 1.5, displace: 0.6, squash: 0.8, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        // The cold ring across the floor.
        fx.decal(DecalType::Shockwave, target, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.75, width: 0.045, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // Chips and vapour.
        let direction = (c.direction * 0.55).with_y(0.7).normalize();
        let radius = s.lance_radius * 2.0;
        fx.emit(
            self.chips,
            (s.chip_count * g.particle_count).round() as usize,
            Emit { position, radius, anchor: None, direction: Some(direction), speed: s.chip_speed, speed_variance: 0.85, spread: 0.95, inherit: None, size: 0.12, size_variance: 0.8, life: s.chip_lifetime, life_variance: 0.5, spin: 11.0, tint: None },
        );
        fx.emit(
            self.mist,
            (60.0 * g.particle_count).round() as usize,
            Emit { position, radius, anchor: None, direction: Some(direction), speed: s.mist_speed * 3.0, speed_variance: 0.85, spread: 1.0, inherit: None, size: 1.5, size_variance: 0.8, life: s.mist_lifetime * 1.2, life_variance: 0.5, spin: 0.5, tint: None },
        );

        fx.shake(s.break_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.break_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.6 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.sync_uniforms(s, c, fx);
        self.sync_fields(s, c, fx);
        c.position = c.point_at(1.0).with_y(s.frag_spawn_height * 0.6);
        let scale = if t <= 1.0 { 1.0 } else { 1.0 - saturate((t - 1.0) * 0.8) };
        self.sheet_fx(s, c, fx, dt, scale);
    }

    fn on_destroy(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.lance.clear(fx);
        self.frags.clear(fx);
        self.intake_count = 0;
        fx.shapes.get_mut(self.intake).visible = false;
        self.sheet_time = -1.0;
        let g = fx.g;
        let ground = self.ground(s, c, g, 0.0, 0.0, 0.0);
        self.sheet.update(fx, &ground);
        self.sheet.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Shatterlance>("shatterlance");
}
