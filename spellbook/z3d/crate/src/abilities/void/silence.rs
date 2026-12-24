//! Silence (the reference's abilities/void/SilenceAbility.js): a sphere of the world stops being
//! drawn. The hole hook is the whole effect; around it a thin rim marks the cut, and dust falls
//! in towards it.

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Silence as Settings, SpellbookSettings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::quads::upright_quad;
use crate::vfx::scene_hooks::{Hook, HookOwner, HookToken};

fx_uniforms! {
    struct RimU {
        anchor: Vec3,
        extent: f32,
        squash: f32,
        ring_at: f32,
        rim_width: f32,
        waver: f32,
        waver_speed: f32,
        seed: f32,
        rim_opacity: f32,
        inner_bias: f32,
        lip_gain: f32,
        lip_ceiling: f32,
        fade: f32,
        color_rim: Vec3,
        color_lip: Vec3,
    }
}

pub struct Silence {
    rim: ShapeId,
    rim_visible: bool,
    dust: ParticleId,
    dust_emitter: RateEmitter,
    owner: HookOwner,
    hole: Option<HookToken>,
    seed: f32,
}

impl Silence {
    fn hub_point(s: &Settings, c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(s.hole_lift)
    }

    fn radius(s: &Settings, c: &CastCtx) -> f32 {
        let full = s.zone_radius.max(0.01);
        match c.phase {
            CastPhase::Travel => 0.0,
            CastPhase::Fade => {
                let k = saturate(c.fade_time / s.close_time.max(0.02));
                full * (1.0 - ease::in_cubic(k))
            }
            _ => {
                let k = saturate(c.impact_time / s.open_time.max(0.02));
                full * ease::out_cubic(k) * (1.0 + s.open_bounce * (PI * k).sin())
            }
        }
    }

    fn rim_fade(s: &Settings, c: &CastCtx) -> f32 {
        match c.phase {
            CastPhase::Travel => s.rim_travel * saturate(c.u),
            CastPhase::Fade => 1.0 - saturate((c.fade_time - s.close_time) / s.settle_time.max(0.02)),
            _ => 1.0,
        }
    }

    fn ring_radius(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            let full = s.zone_radius.max(0.01);
            return full * lerp(s.gather_radius, s.rim_swell, ease::out_quad(saturate(c.u)));
        }
        (Self::radius(s, c) * s.rim_swell).max(0.01)
    }

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hub = Self::hub_point(s, c);
        let radius = Self::radius(s, c);

        if let Some(hole) = self.hole {
            fx.hooks.hole(hole).at_point(hub).size(radius, s.hole_squash).blend(saturate(s.hole_weight));
        }

        // The rim.
        let ring = Self::ring_radius(s, c);
        let extent = (ring * s.rim_pad.max(1.02)).max(0.02);
        let fade = Self::rim_fade(s, c);
        self.rim_visible = fade > 0.001;
        let shape = fx.shapes.get_mut(self.rim);
        shape.visible = self.rim_visible;
        RimU {
            anchor: hub,
            extent,
            squash: s.hole_squash,
            ring_at: ring / extent,
            rim_width: s.rim_width / extent,
            waver: s.rim_waver / extent,
            waver_speed: s.rim_waver_speed * g.noise_speed,
            seed: self.seed,
            rim_opacity: s.rim_opacity * g.opacity,
            inner_bias: s.rim_inner_bias,
            lip_gain: s.lip_gain * g.glow,
            lip_ceiling: s.lip_ceiling,
            fade,
            color_rim: s.color_rim,
            color_lip: s.color_lip,
        }
        .set(shape);

        // The dust.
        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size * 7.0;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;
    }

    fn dust_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let count = (self.dust_emitter.tick(dt, s.dust_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let open = Self::radius(s, c);
        let radius = (if open != 0.0 { open } else { s.zone_radius * 0.6 }).max(0.05);
        let bearing = fx.rand() * TAU;
        let shell = radius * s.dust_spawn.max(1.05);
        let hub = Self::hub_point(s, c);
        let dir = Vec3::new(bearing.cos(), 0.0, bearing.sin());
        let mut position = hub + dir * shell;
        position.y = hub.y + (fx.rand() - 0.5) * radius * 1.4;
        fx.emit(self.dust, count, Emit { position, radius: radius * 0.25, direction: Some(-dir), speed: s.dust_speed, speed_variance: 0.5, spread: 0.35, size: s.dust_size, size_variance: 0.6, life: s.dust_lifetime, life_variance: 0.45, spin: 0.0, ..default() });
    }
}

impl Ability for Silence {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let mut desc = shape_desc::<RimU>("SilenceRim", upright_quad(), "abilities/void/silence_rim.wesl", include_str!("silence_rim.wesl"), FxBlend::Blend, true);
        // The reference draws the rim late (renderOrder 14).
        desc.depth_bias = 14.0;
        let rim = fx.shapes.add(desc);
        fx.shapes.get_mut(rim).visible = false;
        let dust = fx.particles.get("silence.dust", ParticleOptions { capacity: 1200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 0.6;
        u.end_size = 0.3;
        u.size_in = 0.08;
        u.fade_in = 0.12;
        u.fade_out = 0.45;
        Silence { rim, rim_visible: false, dust, dust_emitter: RateEmitter::default(), owner: fx.hooks.owner(), hole: None, seed: 0.0 }
    }

    fn instance_count(&self) -> usize {
        usize::from(self.rim_visible) + usize::from(self.hole.is_some())
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.open_time + s.hold_time) * g.lifetime).max(0.1)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.close_time + s.settle_time).max(0.1)
    }

    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        1.0
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.seed = fx.rand() * 100.0;
        self.hole = Some(fx.hooks.acquire(Hook::Hole, self.owner, fx.floor));
        let owner = self.owner;
        c.borrow(move |fx| {
            fx.hooks.reclaim(owner);
        });
        self.sync(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx);
        c.position = c.point_at(c.u).with_y(s.hole_lift * 0.5);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.flash(s.color_dim, s.cast_dim * g.explosion_intensity);
        // (The reference also gives the shake's decay and frequency; the pack's shake has one of each.)
        fx.shake(s.open_shake * g.explosion_intensity * g.camera_shake);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        self.sync(s, c, fx);
        c.position = Self::hub_point(s, c);
        let open = saturate(Self::radius(s, c) / s.zone_radius.max(0.01));
        self.dust_fx(s, c, fx, dt, open);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        fx.hooks.reclaim(self.owner);
        self.hole = None;
        self.rim_visible = false;
        fx.shapes.get_mut(self.rim).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Silence>("silence");
}
