//! Slipstream: a blade of vacuum drawn along the aimed line (the reference's
//! `SlipstreamAbility`). Almost nothing is drawn: a hairline thread, and the world behind the
//! blade sliding sideways through one refraction emitter. The blade is invisible square-on and
//! strongest seen nearly edge-on, which is how the caster sees it.
//!
//! Travel: the cut runs along the blade's length (drawn further, not scaled). The cut: for
//! `lifetime` seconds the refraction spikes by `refract_cut` and decays. The heal: strength,
//! coverage, wake and the thread's radius all run down over `fade_time`, leaving a line of dust.

use z3d_engine::prelude::*;

use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Slipstream as Settings, SpellbookSettings};
use crate::tube_block;
use crate::vfx::distortion::{DistortionFacing, DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::tube::{Tube, TubeOptions, TubePath, TubeState};

pub struct Slipstream {
    /// The blade: placed by the cast's own basis, without its own hairline (the thread is the
    /// hairline, and two of them fight).
    blade: DistortionField,
    /// The hairline. Few nodes and sides: a straight tube 1.6 cm across needs no more.
    thread: Tube,
    /// Slow, small motes drawn into the seam along the part of the line already cut.
    dust: ParticleId,
    dust_emitter: RateEmitter,
    /// The one thing a cast rolls.
    seed: f32,
}

impl Slipstream {
    /// A point on the cutting edge at `s` along the cast, 0..1. The edge leaves the hand at
    /// `cut_height` and arrives at `end_height`.
    fn edge_point(s: &Settings, c: &CastCtx, at: f32) -> Vec3 {
        let t = saturate(at);
        let p = c.origin + c.direction * lerp(s.blade_lead, c.length, t) + c.side * s.blade_side;
        p.with_y(lerp(s.cut_height, s.end_height, t))
    }

    /// Feeds the settings and the beat to the blade, the thread and the dust. `cut`: 0..1 of the
    /// blade's length opened; `spike`: 0..1 of the cut beat's extra refraction; `heal`: 0..1 of
    /// the way back to undisturbed air.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, cut: f32, spike: f32, heal: f32) {
        let g = fx.g;

        // The plane.
        let from = Self::edge_point(s, c, 0.0);
        let to = Self::edge_point(s, c, 1.0);
        let mut axis = to - from;
        let span = axis.length().max(0.05);
        axis /= span;

        // The crosses `set_basis` makes, here as well: the anchor sits half a blade below the
        // cutting edge, and only this knows which way "below" ended up once the plane was made
        // square to a tilted axis.
        let mut normal = axis.cross(Vec3::Y);
        normal = if normal.length_squared() < 1e-8 { Vec3::X } else { normal.normalize() };
        let plane = normal.cross(axis).normalize();

        let height = s.blade_height.max(0.05);
        let anchor = from - plane * (height * 0.5);

        self.blade.set_basis(axis, Vec3::Y);
        self.blade.set_anchor(anchor);

        // The refraction. Amplitude and mask are separate: `strength` is the amplitude, the
        // silhouette lives in `cut`, `wake` and `opacity`.
        let open = 1.0 - ease::in_quad(heal);
        let warp = DistortionParams {
            width: span,
            height,
            cut: cut.clamp(0.001, 1.0),
            strength: s.refract_strength * open + s.refract_cut * spike,
            // Metres in the settings, shares of the height in the module.
            edge: (s.refract_edge_width / height).clamp(0.002, 1.0),
            edge_gain: s.refract_edge_gain,
            wake: ((s.refract_wake_depth / height) * (1.0 - heal * 0.8)).clamp(0.02, 1.0),
            grazing: s.refract_grazing.max(0.05),
            ripple: s.refract_ripple,
            ripple_scale: s.refract_ripple_scale * g.noise_frequency,
            ripple_speed: s.refract_ripple_speed * g.noise_speed,
            opacity: s.refract_opacity * open,
            depth_reject: s.refract_depth_reject,
            depth_fade: s.refract_depth_fade,
            perspective: s.refract_perspective,
            perspective_ref: s.refract_perspective_ref,
            seed: self.seed,
            ..default()
        };
        self.blade.update(fx, &warp);

        // The hairline. It collapses to a filament before it goes out, rather than just dimming.
        let state = TubeState {
            origin: Some(from),
            target: Some(to),
            side: Some(c.side),
            progress: cut,
            fade: 1.0 - ease::in_cubic(heal),
            width_fade: 1.0 - ease::out_quad(heal) * 0.92,
            seed: self.seed,
            time: c.age,
            ..default()
        };
        self.thread.sync(fx, &tube_block!(s, thread), &state);

        // The dust.
        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size * 7.0;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = g.particle_speed;
        dust.u.opacity = g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;
    }

    /// Motes drawn into the seam behind the front. `cut`: 0..1 of the line opened; `scale`:
    /// thins them as the cut heals.
    fn dust_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, cut: f32, scale: f32) {
        let count = (self.dust_emitter.tick(dt, s.dust_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let position = Self::edge_point(s, c, fx.rand_range(0.04, 1.0) * cut.max(0.04));
        fx.emit(
            self.dust,
            count,
            Emit {
                position,
                radius: s.dust_spread,
                // Towards the seam, not away from it: a low-pressure line, not a smoke trail.
                direction: Some((c.side * -0.25).with_y(0.9).normalize()),
                speed: s.dust_speed,
                speed_variance: 0.85,
                spread: 1.0,
                size: 0.09,
                size_variance: 0.6,
                life: s.dust_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );
    }
}

impl Ability for Slipstream {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // It sits low in the order: a blade should lose to a lens rather than win.
        let blade = DistortionField::new(
            fx,
            DistortionOptions { mode: DistortionMode::Blade, facing: Some(DistortionFacing::World), edge: false, render_order: 2.0, name: "slipstream.blade".into(), ..default() },
        );
        let thread = Tube::new(fx, TubeOptions { path: TubePath::Straight, prefix: "thread".into(), nodes: 48, sides: 8, render_order: 12.0 });

        // Nearly empty by design: a full cast lands under a hundred live particles.
        let dust = fx.particles.get("slipstream.dust", ParticleOptions { capacity: 900, shape: ParticleShape::Soft, additive: false, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.2;
        u.end_size = 1.6;
        u.size_in = 0.1;
        u.fade_in = 0.12;
        u.fade_out = 0.55;

        Slipstream { blade, thread, dust, dust_emitter: RateEmitter::default(), seed: 0.0 }
    }

    /// The cut holds wide open for this long: short on purpose.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.02)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Nothing here is instanced: one quad and three barrels of a hairline.
    fn instance_count(&self) -> usize {
        0
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.seed = fx.rand() * 100.0;

        self.blade.set_visible(fx, true);
        self.thread.set_visible(fx, true);

        // Once before the first frame is drawn, or the blade stands at the last cast's length
        // for a frame.
        self.sync(s, c, fx, 0.0, 0.0, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, c.u, 0.0, 0.0);

        // The light rides the cutting edge, not the floor beneath it.
        c.position = Self::edge_point(s, c, c.u);

        self.dust_fx(s, c, fx, dt, c.u, 1.0);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // No shell, no burn, no shockwave: the event is a spike in the refraction (in `sync`),
        // plus a breath of dust, a flick of the camera and a faint flash.
        fx.emit(
            self.dust,
            (s.dust_cut * g.particle_count).round() as usize,
            Emit {
                position: Self::edge_point(s, c, 0.85),
                radius: c.length * 0.32,
                direction: Some((c.side * -0.2).with_y(1.0).normalize()),
                speed: s.dust_speed * 2.4,
                speed_variance: 0.9,
                spread: 1.0,
                size: 0.11,
                size_variance: 0.7,
                life: s.dust_lifetime * 1.3,
                life_variance: 0.6,
                spin: 0.0,
                ..default()
            },
        );

        fx.shake(s.cut_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_cut_flash, s.cut_flash * g.explosion_intensity);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0..1 through the cut and 1..2 through the heal.
        let held = saturate(t);
        let heal = saturate(t - 1.0);
        // The spike decays over the hold on its own exponent.
        let spike = if t <= 1.0 { (1.0 - held).powf(s.refract_cut_sharp.max(0.05)) } else { 0.0 };

        self.sync(s, c, fx, 1.0, spike, heal);
        c.position = Self::edge_point(s, c, 1.0);

        self.dust_fx(s, c, fx, dt, 1.0, (1.0 - heal) * 0.45);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.blade.set_visible(fx, false);
        self.thread.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Slipstream>("slipstream");
}
