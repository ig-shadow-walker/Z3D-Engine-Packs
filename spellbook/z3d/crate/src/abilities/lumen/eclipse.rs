//! Eclipse: the moon crosses a sun laid on the floor (the reference's `EclipseAbility`). The
//! whole stage goes cold and dim before anything is drawn: the spell holds the grade and the key
//! light hooks and leans on them as the front travels, then the corona opens round a black disc
//! and, at second contact, beads of light run round the limb.
//!
//! Two things draw: the corona (a sundisc `Shell`) and the umbra over it (one floor quad). A cast
//! keeps a seed and one flag.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::materials::umbra::{UmbraU, umbra_shape};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Eclipse as Settings, SpellbookSettings};
use crate::shell_block;
use crate::uniforms::Uniforms;
use crate::vfx::scene_hooks::{Hook, HookOwner, HookToken};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};

/// The most places round the ring a frame's particles start from.
const DRAIN_ARCS: usize = 4;

/// A beat's length in seconds, under the global lifetime.
fn span(seconds: f32, g: &SpellbookSettings) -> f32 {
    (seconds * g.lifetime).max(0.01)
}

/// Where the zone is: the far end of the aimed line, on the floor.
fn zone_centre(c: &CastCtx) -> Vec3 {
    c.point_at(1.0).with_y(0.0)
}

/// 0..1: how near `open` is to second contact, squared.
fn bead_amount(s: &Settings, open: f32) -> f32 {
    let d = (open - saturate(s.bead_at)).abs() / s.bead_window.max(1e-3);
    let k = (1.0 - d).max(0.0);
    k * k
}

pub struct Eclipse {
    /// The sun on the floor.
    corona: Shell,
    /// The moon over it.
    umbra: ShapeId,
    /// Colour pulled in towards the disc.
    drain: ParticleId,
    /// Light thrown off the limb.
    sparks: ParticleId,
    drain_emitter: RateEmitter,
    spark_emitter: RateEmitter,
    owner: HookOwner,
    grade: Option<HookToken>,
    key: Option<HookToken>,
    seed: f32,
    /// Second contact has fired.
    contact: bool,
    /// 0..1: the beads, which is also how far the light comes back.
    flare: f32,
    centre: Vec3,
    light_totality: f32,
}

impl Eclipse {
    /// 0..1: how far the corona has opened, from the impact phase's `t`.
    fn open_amount(&self, s: &Settings, g: &SpellbookSettings, t: f32) -> f32 {
        saturate((t.min(1.0) * self.impact_duration(s, g)) / span(s.open_time, g))
    }

    /// The umbra's radius, metres.
    fn umbra_radius(&self, s: &Settings) -> f32 {
        (self.corona.radius() * s.umbra_scale).max(0.01)
    }

    /// The hooks, the corona, the umbra and the particles from the settings and the cast as they
    /// are now. `wrong` is how far the stage has gone cold, `open` how far the corona has opened.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, wrong: f32, open: f32, fade: f32) {
        let g = fx.g;
        self.light_totality = s.light_totality;

        self.centre = zone_centre(c);
        let drive = saturate(wrong);

        if let Some(grade) = self.grade {
            fx.hooks.grade(grade).saturate(s.grade_saturation).temper(s.grade_temper).raise(s.grade_lift).darken(s.grade_vignette).blend(drive * saturate(s.grade_weight));
        }
        if let Some(key) = self.key {
            fx.hooks.key_light(key).tint(s.color_cold).brightness(s.key_dim).blend(drive * saturate(s.key_weight));
        }

        let state = ShellState { origin: Some(self.centre), axis: Some(Vec3::Y), side: Some(c.side), span: s.zone_radius.max(0.05), t: saturate(open), fade, seed: self.seed };
        self.corona.sync(fx, &shell_block!(s, disc), &state);

        let radius = self.umbra_radius(s);
        self.flare = bead_amount(s, saturate(open)) * fade;
        let (grade_mix, grade_vignette) = fx.hooks.grade_uniforms();

        UmbraU {
            centre: self.centre.with_y(s.umbra_lift),
            radius,
            reach: s.umbra_reach.max(1.02),
            seed: self.seed,
            fade,
            edge: s.umbra_edge,
            shade: s.umbra_shade,
            opacity: s.umbra_opacity * g.opacity,
            rim: s.rim_glow * g.glow,
            rim_width: s.rim_width,
            bead: self.flare * s.bead_flash,
            bead_count: s.bead_count,
            bead_size: s.bead_size,
            bead_width: s.bead_width,
            bead_spin: s.bead_spin,
            color_umbra: s.color_umbra,
            color_limb: s.color_limb,
            color_bead: s.color_bead,
            global_glow: g.glow,
            shader_intensity: g.shader_intensity,
            grade_mix,
            grade_vignette,
        }
        .set(fx.shapes.get_mut(self.umbra));

        let drain = fx.particles.sys(self.drain);
        drain.set_gradient(s.color_drain_a, s.color_drain_b, s.color_drain_c, Some(s.color_drain_d));
        drain.u.gravity = Vec3::new(0.0, s.drain_rise, 0.0);
        drain.u.size_scale = s.drain_size * g.particle_size * 7.0;
        drain.u.life_scale = s.drain_lifetime * 0.5 * g.particle_lifetime;
        drain.u.speed_scale = g.particle_speed;
        drain.u.opacity = g.opacity;
        drain.u.turbulence = s.drain_turbulence * g.turbulence;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.rim_glow * g.glow;
        sparks.u.stretch = s.spark_stretch;

        c.position = self.centre.with_y(s.light_height);
    }

    /// Motes starting on a ring outside the disc and falling in towards it.
    fn drain_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let mut count = (self.drain_emitter.tick(dt, s.drain_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }

        let ring = (s.zone_radius * s.drain_radius).max(0.2);
        let batches = count.min(DRAIN_ARCS);
        let per = (count as f32 / batches as f32).ceil() as usize;
        while count > 0 {
            let angle = fx.rand_range(0.0, TAU);
            let (sin, cos) = angle.sin_cos();
            let position = Vec3::new(self.centre.x + cos * ring, fx.rand_range(0.05, s.drain_height.max(0.06)), self.centre.z + sin * ring);
            fx.emit(
                self.drain,
                per.min(count),
                Emit { position, radius: s.drain_jitter, direction: Some(Vec3::new(-cos, 0.0, -sin).normalize()), speed: s.drain_speed, speed_variance: 0.5, spread: 0.22, size: 0.1, size_variance: 0.6, life: s.drain_lifetime, life_variance: 0.4, spin: 0.0, ..default() },
            );
            count = count.saturating_sub(per);
        }
    }

    /// Streaks off the limb, outward and up.
    fn spark_fx(&mut self, s: &Settings, fx: &mut Fx, count: usize, speed_scale: f32) {
        if count == 0 {
            return;
        }
        let radius = self.umbra_radius(s);

        let batches = count.min(DRAIN_ARCS);
        let per = (count as f32 / batches as f32).ceil() as usize;
        let mut left = count;
        while left > 0 {
            let angle = fx.rand_range(0.0, TAU);
            let (sin, cos) = angle.sin_cos();
            let position = Vec3::new(self.centre.x + cos * radius, s.umbra_lift + radius * 0.04, self.centre.z + sin * radius);
            fx.emit(
                self.sparks,
                per.min(left),
                Emit { position, radius: radius * 0.06, direction: Some(Vec3::new(cos, 0.55, sin).normalize()), speed: s.spark_speed * speed_scale, speed_variance: 0.7, spread: 0.55, size: 0.16, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
            );
            left = left.saturating_sub(per);
        }
    }
}

impl Ability for Eclipse {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let mut corona = Shell::new(fx, ShellOptions { mode: ShellMode::Sundisc, prefix: "disc".into(), segments: 128, render_order: 5.0, ..default() });
        corona.set_visible(fx, false);

        let mut desc = umbra_shape();
        // Under the corona's rim, over its body (the reference's renderOrder 4).
        desc.depth_bias = 4.0;
        let umbra = fx.shapes.add(desc);
        fx.shapes.get_mut(umbra).visible = false;

        // Not additive: colour leaving the room is darker than the room.
        let drain = fx.particles.get("eclipse.drain", ParticleOptions { capacity: 1100, shape: ParticleShape::Soft, additive: false, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(drain).u;
        u.drag = 0.9;
        u.end_size = 0.35;
        u.size_in = 0.08;
        u.fade_in = 0.14;
        u.fade_out = 0.5;

        let sparks = fx.particles.get("eclipse.sparks", ParticleOptions { capacity: 900, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.3;
        u.end_size = 0.2;
        u.size_in = 0.03;
        u.fade_in = 0.05;
        u.fade_out = 0.45;

        Eclipse {
            corona,
            umbra,
            drain,
            sparks,
            drain_emitter: RateEmitter::default(),
            spark_emitter: RateEmitter::default(),
            owner: fx.hooks.owner(),
            grade: None,
            key: None,
            seed: 0.0,
            contact: false,
            flare: 0.0,
            centre: Vec3::ZERO,
            light_totality: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        2
    }

    /// The corona opening, then totality.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        span(s.open_time, g) + span(s.hold_time, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.close_time.max(0.05)
    }

    /// The light is held down through totality and let back by the beads.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        lerp(saturate(self.light_totality), 1.0, self.flare)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.drain_emitter.reset();
        self.spark_emitter.reset();
        self.contact = false;
        self.flare = 0.0;
        self.seed = fx.rand() * 100.0;

        // Given back however the cast ends, which is what puts the stage's light back.
        self.grade = Some(fx.hooks.acquire(Hook::Grade, self.owner, fx.floor));
        self.key = Some(fx.hooks.acquire(Hook::KeyLight, self.owner, fx.floor));
        let owner = self.owner;
        c.borrow(move |fx| {
            fx.hooks.reclaim(owner);
        });

        self.corona.set_visible(fx, true);
        fx.shapes.get_mut(self.umbra).visible = true;

        self.sync(s, c, fx, 0.0, 0.0, 0.0);
    }

    /// Nothing is drawn yet: the stage going wrong is the whole of the travel.
    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let wrong = saturate(c.u).powf(s.wrong_curve.max(0.05)) * saturate(s.anticipate_weight);
        self.sync(s, c, fx, wrong, 0.0, 0.0);
        self.drain_fx(s, fx, dt, wrong);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.sync(s, c, fx, s.anticipate_weight, 0.0, 0.0);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let g = fx.g;
        let open = self.open_amount(s, g, t);
        let let_go = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_out_quad(saturate(t - 1.0)) };

        let wrong = lerp(saturate(s.anticipate_weight), 1.0, open) * let_go;
        self.sync(s, c, fx, wrong, open, let_go);

        // Second contact: the beads, once.
        if !self.contact && open >= saturate(s.bead_at) {
            self.contact = true;
            self.spark_fx(s, fx, (s.spark_burst * g.particle_count).round() as usize, 1.6);
            fx.flash(s.color_flash, s.contact_flash * g.explosion_intensity);
            c.light_boost = s.light_intensity * 0.9 * g.explosion_intensity;
        }

        let sparks = (self.spark_emitter.tick(dt, s.spark_rate * open * let_go, g) as f32 * g.particle_count).round() as usize;
        self.spark_fx(s, fx, sparks, 1.0);
        self.drain_fx(s, fx, dt, wrong * 0.45);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        fx.hooks.reclaim(self.owner);
        self.grade = None;
        self.key = None;
        self.contact = false;
        self.flare = 0.0;
        fx.shapes.get_mut(self.umbra).visible = false;
        self.corona.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Eclipse>("eclipse");
}
