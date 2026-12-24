//! Scrollward: a ring of scrolls stands up around the aimed circle and pays itself out into a
//! wall of writing, holds, then winds back onto its rolls and goes (the reference's
//! `ScrollwardAbility`).
//!
//! One `FoldMesh` in `Unroll` mode with the `Zone` layout: each sheet is placed by arc length from
//! its free end, an arc of constant curvature where it's paid out and an Archimedean spiral where
//! it's still wound. A cast keeps one seed; every metre is read from the settings each frame.

use z3d_engine::prelude::*;

use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Scrollward as Settings, SpellbookSettings};
use crate::vfx::fold_mesh::{FoldLayout, FoldMesh, FoldMeshOptions, FoldMeshParams, FoldPattern};

/// The most scrolls (the `scrolls` setting is clamped here).
const MAX_SCROLLS: usize = 20;
/// The grid across a scroll and along it: along has to resolve the spiral's turns.
const SEGMENTS_ACROSS: usize = 10;
const SEGMENTS_ALONG: usize = 80;

/// The cast's beats, all without units, worked out every frame.
#[derive(Clone, Copy, Default)]
struct Beats {
    /// 0 to 1 through the payout.
    pay: f32,
    /// 0 to 1: the wave that brings the scrolls into being.
    appear: f32,
    /// 0 to 1 through the wind-back.
    wind: f32,
    /// 1 to 0: master opacity.
    fade: f32,
}

pub struct Scrollward {
    paper: FoldMesh,
    dust: ParticleId,
    flakes: ParticleId,
    dust_emitter: RateEmitter,
    flake_emitter: RateEmitter,
    /// The one thing a cast keeps, so two rings don't stand in the same places.
    seed: f32,
    b: Beats,
    /// What the paper was last given (the spool points read it).
    p: FoldMeshParams,
    /// The settings' `bobRate`, for the lamp's breathing.
    bob_rate: f32,
}

impl Scrollward {
    /// `t`: 0 to 1 through the impact phase, then 1 to 2 through the fade.
    fn resolve_beats(&mut self, s: &Settings, c: &CastCtx, t: f32) {
        let b = &mut self.b;
        if c.phase == CastPhase::Travel {
            // The rolls are already lying on the circle; the cast is what wakes them.
            b.pay = 0.0;
            b.appear = ease::out_quad(c.u);
            b.wind = 0.0;
            b.fade = 1.0;
            return;
        }

        b.appear = 1.0;

        if t <= 1.0 {
            let pay_frac = saturate(s.unroll_time / (s.unroll_time + s.hold_time).max(1e-3));
            b.pay = saturate(t / pay_frac.max(1e-3));
            b.wind = 0.0;
            b.fade = 1.0;
            return;
        }

        b.pay = 1.0;
        let w = saturate(t - 1.0);
        b.wind = w;
        // The wall holds full opacity for the first `windHold` of the fade, so it's seen winding.
        let hold = saturate(s.wind_hold);
        b.fade = 1.0 - ease::in_cubic(saturate((w - hold) / (1.0 - hold).max(1e-3)));
    }

    /// 0 to 1 of the sheet off the roll.
    fn payout(&self, s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return s.payout_seed;
        }
        let out = lerp(s.payout_seed, s.payout_end, ease::out_cubic(self.b.pay));
        lerp(out, s.rewind, ease::in_out_cubic(self.b.wind))
    }

    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.sync_paper(s, c, fx);
        self.sync_particles(s, fx);
        self.bob_rate = s.bob_rate;

        // The lamp climbs inside the ring with the wall.
        c.position = c.point_at(1.0);
        c.position.y = s.lift + s.light_height * self.payout(s, c) * s.sheet_length;
    }

    /// The ring. The side is mirrored so the sheets' up (direction × side) points up, and the
    /// origin is the circle, not the caster.
    fn sync_paper(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let b = self.b;
        let payout = self.payout(s, c);

        self.p = FoldMeshParams {
            count: (s.scrolls.round()).clamp(0.0, MAX_SCROLLS as f32),

            sheet_width: s.sheet_width,
            sheet_length: s.sheet_length,
            aspect: s.aspect,
            size_jitter: s.size_jitter * g.randomness,
            thickness: s.thickness,

            payout,
            core: s.core,
            paper: s.paper,
            // The run relaxes as it comes off.
            curl: lerp(s.curl_roll, s.curl_flat, saturate(payout)),
            spool_climb: s.spool_climb,
            spin: s.spin,

            radius: s.ring_radius * s.zone_radius,
            radius_jitter: s.radius_jitter,
            arc: s.arc,
            arc_phase: s.arc_phase,
            lift: s.lift,
            lift_jitter: s.lift_jitter * g.randomness,
            bob: s.bob,
            bob_rate: s.bob_rate,

            pitch: s.pitch,
            yaw: 0.0,
            yaw_jitter: s.yaw_jitter * g.randomness,
            roll: 0.0,
            roll_jitter: s.roll_jitter * g.randomness,
            tumble: s.tumble,

            reveal: b.appear,
            reveal_spread: s.reveal_spread,

            ambient: s.ambient,
            wrap: s.wrap,
            transmit: s.transmit,
            transmit_power: s.transmit_power,
            sheen: s.sheen,
            gloss: s.gloss,

            grain: s.grain,
            grain_scale: s.grain_scale,
            grain_angle: s.grain_angle,
            grain_aniso: s.grain_aniso,
            fleck: s.fleck,
            laid: s.laid,
            laid_pitch: s.laid_pitch,
            chain_pitch: s.chain_pitch,

            crease_glow: s.crease_glow,
            crease_dark: s.crease_dark,
            crease_sharp: s.crease_sharp,

            ink: s.ink,
            ink_rows: s.ink_rows,
            ink_cols: s.ink_cols,
            ink_fill: s.ink_fill,
            ink_weight: s.ink_weight,
            ink_margin: s.ink_margin,
            ink_seed: s.ink_seed,
            ink_ghost: s.ink_ghost,

            edge: s.edge,
            tint_spread: s.tint_spread,
            wound_shade: s.wound_shade,
            opacity: s.paper_opacity * g.opacity * b.fade,
            ..FoldMeshParams::default()
        };

        self.paper.set_colors(s.color_paper, s.color_shade, s.color_transmit, s.color_ink, s.color_crease);
        self.paper.set_basis(c.point_at(1.0), c.direction, -c.side, c.length);
        self.paper.update(fx, &self.p);
    }

    /// The two particle systems, re-coloured and re-scaled every frame.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        let flakes = fx.particles.sys(self.flakes);
        flakes.set_gradient(s.color_flake_a, s.color_flake_b, s.color_flake_c, Some(s.color_flake_d));
        flakes.u.gravity = Vec3::new(0.0, s.flake_gravity, 0.0);
        flakes.u.size_scale = s.flake_size * g.particle_size * 7.0;
        flakes.u.life_scale = s.flake_lifetime * 0.5 * g.particle_lifetime;
        flakes.u.speed_scale = g.particle_speed;
        flakes.u.opacity = g.opacity;
    }

    /// Where a scroll's spool is now: the dust comes off it as it climbs.
    fn spool_point(&self, index: usize) -> Vec3 {
        let count = (self.p.count.round().max(1.0)) as usize;
        self.paper.spool_point(index % count, &self.p)
    }

    /// Dust and flakes off the turning spools. `scale`: the emission ramp, 0 to 1.
    fn wall_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        if scale <= 0.0 {
            return;
        }

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            let position = self.spool_point((fx.rand() * MAX_SCROLLS as f32).floor() as usize);
            // Downward: dust falls off a turning roll, it isn't blown off one.
            fx.emit(self.dust, dust_count, Emit { position, radius: s.sheet_width * 0.6, direction: Some(Vec3::NEG_Y), speed: s.dust_speed, speed_variance: 0.75, spread: s.dust_spread, size: 0.45, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.25, ..default() });
        }

        let flake_count = (self.flake_emitter.tick(dt, s.flake_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if flake_count > 0 {
            let position = self.spool_point((fx.rand() * MAX_SCROLLS as f32).floor() as usize);
            fx.emit(self.flakes, flake_count, Emit { position, radius: s.sheet_width * 0.5, direction: Some(Vec3::NEG_Y), speed: s.flake_speed, speed_variance: 0.8, spread: s.flake_spread, size: 0.1, size_variance: 0.6, life: s.flake_lifetime, life_variance: 0.45, spin: s.flake_spin, ..default() });
        }
    }
}

impl Ability for Scrollward {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The wall: one draw for every scroll in it.
        let paper = FoldMesh::new(fx, FoldMeshOptions { pattern: FoldPattern::Unroll, layout: FoldLayout::Zone, capacity: MAX_SCROLLS, segments: SEGMENTS_ACROSS, segments_v: Some(SEGMENTS_ALONG), render_order: 4.0, name: "Scrollward:scrolls" });

        // Dust off a roll that has been somewhere a long time. Not added light: it sits in front
        // of the wall and dims it.
        let dust = fx.particles.get("scrollward.dust", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 0.6, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.6;
        u.end_size = 2.4;
        u.size_in = 0.16;
        u.fade_in = 0.2;
        u.fade_out = 0.45;

        // Flakes off the edge of an old sheet: they have a chord and flutter.
        let flakes = fx.particles.get("scrollward.flakes", ParticleOptions { capacity: 1000, shape: ParticleShape::Leaf, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(flakes).u;
        u.drag = 2.1;
        u.end_size = 0.9;
        u.size_in = 0.07;
        u.fade_in = 0.06;
        u.fade_out = 0.55;

        Scrollward { paper, dust, flakes, dust_emitter: RateEmitter::default(), flake_emitter: RateEmitter::default(), seed: 0.0, b: Beats { fade: 1.0, ..default() }, p: FoldMeshParams::default(), bob_rate: 0.9 }
    }

    fn instance_count(&self) -> usize {
        self.paper.count()
    }

    /// The payout and the hold share the impact phase.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.unroll_time + s.hold_time) * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.wind_time.max(0.05)
    }

    /// A lamp in a room, not a flame: it breathes with the paper.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 + 0.05 * (c.age * self.bob_rate).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.flake_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.paper.roll(fx, self.seed);
        self.paper.set_visible(fx, true);

        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
        // A roll that isn't turning barely sheds; the ramp is the reveal.
        self.wall_fx(s, fx, dt, self.b.appear * 0.12);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    /// The stand-up: the frame the ring starts to pay out.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);

        // Dust knocked off the floor at the foot of a few scrolls, spread round the live ones.
        let marks = (s.mark_count.round()).clamp(0.0, MAX_SCROLLS as f32) as usize;
        let live = (self.p.count.round().max(1.0)) as usize;
        for i in 0..marks {
            let position = self.paper.sheet_point(i * live / marks.max(1), &self.p);
            fx.decal(DecalType::DustRing, position, DecalOptions { radius: s.mark_radius * g.explosion_intensity, life: s.mark_life, intensity: s.mark_intensity, growth: 0.35, color_a: Some(s.color_mark_a), color_b: Some(s.color_mark_b), height: 0.011, ..default() });
        }

        // The puff of a room's worth of old paper being moved at once.
        let position = c.point_at(1.0).with_y(s.lift);
        let radius = s.ring_radius * s.zone_radius;
        let mut emit = Emit { position, radius, direction: Some(Vec3::Y), speed: s.dust_speed * 1.5, speed_variance: 0.8, spread: 1.0, size: 0.55, size_variance: 0.55, life: s.dust_lifetime * 1.2, life_variance: 0.4, spin: 0.3, ..default() };
        fx.emit(self.dust, (s.dust_burst * g.particle_count).round() as usize, emit);

        emit.direction = Some(Vec3::Y);
        emit.speed = s.flake_speed * 1.6;
        emit.spread = 1.0;
        emit.size = 0.11;
        emit.life = s.flake_lifetime;
        emit.spin = s.flake_spin * 1.2;
        fx.emit(self.flakes, (s.flake_burst * g.particle_count).round() as usize, emit);

        fx.shake(s.stand_shake * g.explosion_intensity * g.camera_shake);
        // No screen flash: paper standing up isn't an explosion.
        c.light_boost = s.light_intensity * 0.2 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.resolve_beats(s, c, t);
        self.sync(s, c, fx);

        let b = self.b;
        // The rolls shed while they turn, either way: hard through the payout, again winding back.
        let turning = if t <= 1.0 { 1.0 - ease::in_quad(b.pay) } else { ease::out_quad(1.0 - b.wind) * 0.7 };
        self.wall_fx(s, fx, dt, turning * b.fade);

        if t <= 1.0 {
            fx.rumble(s.rumble * (1.0 - ease::in_quad(b.pay)) * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.paper.reset(fx);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Scrollward>("scrollward");
}
