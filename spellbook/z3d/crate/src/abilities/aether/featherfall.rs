//! Featherfall: feathers come down over the circle, stalling, sideslipping, catching and gliding
//! (the reference's `FeatherfallAbility`).

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::materials::feather::{FeatherU, feather_mesh, feather_shape};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Featherfall as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;

const MAX_FEATHERS: usize = 256;

pub struct Featherfall {
    feathers: ShapeId,
    down: ParticleId,
    down_emitter: RateEmitter,
    live: usize,
}

impl Featherfall {
    /// The middle of the circle, on the floor.
    fn centre(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let shape = fx.shapes.get_mut(self.feathers);
        shape.visible = self.live > 0;
        FeatherU {
            age: c.age,
            fade,
            origin: Self::centre(c),
            radius: s.zone_radius,
            ceiling: s.ceiling,
            ceiling_vary: s.ceiling_vary,
            stagger: s.stagger,
            floor: s.floor_height,
            wind: Vec2::new(s.wind_x, s.wind_z),
            size: s.feather_size,
            size_vary: s.feather_size_vary,
            vane_width: s.vane_width,
            width_bias: s.width_bias,
            taper: s.taper,
            lead_frac: s.lead_frac,
            quill: s.quill,
            cup: s.cup,
            arch: s.arch,
            barb: s.barb,
            barb_freq: s.barb_freq,
            pivot: s.pivot,
            sink: s.sink * g.speed,
            lift: s.lift,
            swing: s.swing * g.speed,
            flutter_rate: s.flutter_rate,
            flutter_vary: s.flutter_vary,
            pitch: s.pitch,
            spin: s.spin,
            tumble_share: s.tumble_share,
            tumble_rate: s.tumble_rate,
            tumble_drift: s.tumble_drift * g.speed,
            tumble_sink: s.tumble_sink * g.speed,
            tumble_bob: s.tumble_bob,
            catch_gain: s.catch_gain,
            catch_width: s.catch_width,
            catch_window: s.catch_window,
            birth_fade: s.birth_fade,
            settle_time: s.settle_time,
            color_quill: s.color_quill,
            color_vane: s.color_vane,
            color_tip: s.color_tip,
            color_glow: s.color_glow,
            rachis: s.rachis,
            barb_lines: s.barb_lines,
            barb_count: s.barb_count,
            grain: s.grain,
            grain_scale: s.grain_scale * g.noise_frequency,
            fresnel: s.fresnel,
            fresnel_power: s.fresnel_power,
            translucency: s.translucency,
            translucency_power: s.translucency_power,
            glow: s.glow * g.glow,
            opacity: s.opacity * g.opacity,
        }
        .set(shape);

        let down = fx.particles.sys(self.down);
        down.set_gradient(s.color_down_a, s.color_down_b, s.color_down_c, Some(s.color_down_d));
        down.u.gravity = Vec3::new(0.0, s.down_rise, 0.0);
        down.u.size_scale = s.down_size * g.particle_size * 7.0;
        down.u.life_scale = s.down_lifetime * 0.5 * g.particle_lifetime;
        down.u.speed_scale = g.particle_speed;
        down.u.opacity = s.opacity * g.opacity;
        down.u.turbulence = s.down_turbulence * g.turbulence;
    }

    /// Down drifting off the flock.
    fn down_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let count = (self.down_emitter.tick(dt, s.down_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let centre = Self::centre(c);
        let bearing = fx.rand() * std::f32::consts::TAU;
        let radius = s.zone_radius * fx.rand().sqrt();
        let position = Vec3::new(centre.x + bearing.cos() * radius, s.floor_height + fx.rand() * s.ceiling, centre.z + bearing.sin() * radius);
        fx.emit(self.down, count, Emit { position, radius: s.feather_size, direction: Some(Vec3::NEG_Y), speed: s.down_speed, speed_variance: 0.9, spread: 1.0, size: 0.06, size_variance: 0.7, life: s.down_lifetime, life_variance: 0.6, ..default() });
    }

    fn light_point(s: &Settings, c: &mut CastCtx) {
        c.position = Self::centre(c).with_y(s.ceiling * 0.45);
    }
}

impl Ability for Featherfall {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let feathers = fx.shapes.add(feather_shape());
        let down = fx.particles.get("featherfall.down", ParticleOptions { capacity: 900, shape: ParticleShape::Soft, additive: false, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(down).u;
        u.drag = 2.6;
        u.end_size = 1.1;
        u.size_in = 0.12;
        u.fade_in = 0.2;
        u.fade_out = 0.55;
        Featherfall { feathers, down, down_emitter: RateEmitter::default(), live: 0 }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.1)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.1)
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.92 + 0.08 * (c.age * 1.7).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.down_emitter.reset();
        let count = (s.count.round() as usize).clamp(1, MAX_FEATHERS);
        self.live = count;
        let seeds: Vec<[f32; 4]> = (0..count).map(|_| [fx.rand(), fx.rand(), fx.rand(), fx.rand()]).collect();
        fx.shapes.get_mut(self.feathers).set_mesh(feather_mesh(&seeds));
        self.sync(s, c, fx, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        Self::light_point(s, c);
        self.down_fx(s, c, fx, dt, 1.0);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - saturate(t - 1.0).powi(2) };
        self.sync(s, c, fx, fade);
        Self::light_point(s, c);
        self.down_fx(s, c, fx, dt, fade * if t <= 1.0 { 0.8 } else { 0.2 });
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        fx.shapes.get_mut(self.feathers).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Featherfall>("featherfall");
}
