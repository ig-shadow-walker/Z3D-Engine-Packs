//! Origami: a flock of paper cranes flies down the aimed line with its offcuts, and over the
//! target every bird unfolds back into a flat written sheet, which then sinks and goes (the
//! reference's `OrigamiAbility`).
//!
//! The cranes are one `FoldMesh` (Crane pattern, Line layout) folded by `progress`; the scraps
//! are a `Swarm` of leaves leading down the same line. A cast keeps one seed.

use z3d_engine::prelude::*;

use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Origami as Settings, SpellbookSettings};
use crate::vfx::fold_mesh::{FoldLayout, FoldMesh, FoldMeshOptions, FoldMeshParams, FoldPattern};
use crate::vfx::swarm::{LeadPath, Silhouette, Swarm, SwarmOptions, SwarmParams};

/// The most cranes, and the most scraps flying with them.
const MAX_SHEETS: usize = 28;
const MAX_SCRAPS: usize = 192;
/// The grid on each sheet: enough for the crane's creases.
const SEGMENTS: usize = 26;

/// The cast's beats, all without units, worked out every frame.
#[derive(Clone, Copy, Default)]
struct Beats {
    /// 0 to 1 down the line.
    fly: f32,
    /// 0 to 1: the cranes unfold.
    open: f32,
    /// 0 to 1: the flock coasting on past the target.
    coast: f32,
    /// 0 to 1: the sheets sinking.
    fall: f32,
    /// 0 to 1: the wave that brings the birds into being.
    appear: f32,
    /// 1 to 0: master opacity.
    fade: f32,
}

pub struct Origami {
    paper: FoldMesh,
    scraps: Swarm,
    dust: ParticleId,
    chaff: ParticleId,
    dust_emitter: RateEmitter,
    chaff_emitter: RateEmitter,
    /// The one thing a cast keeps.
    seed: f32,
    b: Beats,
    /// What the paper was last given (the sheet points read it).
    p: FoldMeshParams,
    /// The settings' `bobRate`, for the lamp's breathing.
    bob_rate: f32,
}

impl Origami {
    /// `t`: 0 to 1 through the impact phase, then 1 to 2 through the fade.
    fn resolve_beats(&mut self, s: &Settings, c: &CastCtx, t: f32) {
        let b = &mut self.b;
        if c.phase == CastPhase::Travel {
            b.fly = c.u;
            b.open = 0.0;
            b.coast = 0.0;
            b.fall = 0.0;
            b.appear = ease::out_quad(c.u);
            b.fade = 1.0;
            return;
        }

        b.fly = 1.0;
        b.appear = 1.0;
        b.coast = saturate(t * 0.5);

        if t <= 1.0 {
            let open_frac = saturate(s.open_time / (s.open_time + s.hold_time).max(1e-3));
            b.open = saturate(t / open_frac.max(1e-3));
            b.fall = 0.0;
            b.fade = 1.0;
            return;
        }

        b.open = 1.0;
        let w = saturate(t - 1.0);
        b.fall = w;
        b.fade = 1.0 - ease::in_cubic(w);
    }

    /// How far down the line the flock is, with the overrun it coasts on.
    fn travel_fraction(&self, s: &Settings, c: &CastCtx) -> f32 {
        self.b.fly + s.overrun * self.b.coast / c.length.max(1e-3)
    }

    /// The flock's height: it lifts as it opens and sinks as it goes.
    fn altitude(&self, s: &Settings) -> f32 {
        let b = self.b;
        s.lift + s.open_lift * ease::out_cubic(b.open) - s.sink * s.sink_time * ease::in_quad(b.fall)
    }

    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.sync_paper(s, c, fx);
        self.sync_scraps(s, c, fx);
        self.sync_particles(s, fx);
        self.bob_rate = s.bob_rate;

        c.position = c.point_at(self.travel_fraction(s, c));
        c.position.y = self.altitude(s);
    }

    fn sync_paper(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let b = self.b;
        // Both open terms are angles, not rates.
        let open = ease::in_out_cubic(b.open);

        self.p = FoldMeshParams {
            count: s.sheets.round().clamp(0.0, MAX_SHEETS as f32),

            sheet_width: s.sheet_width,
            sheet_length: s.sheet_length,
            aspect: s.aspect,
            size_jitter: s.size_jitter * g.randomness,
            thickness: s.thickness,

            // The one number: folded (past 1, so the last of the stagger is folded too) to flat.
            progress: lerp(1.0 + s.fold_stagger, 0.0, open),
            fold_gain: s.fold_gain,
            hinge: s.hinge,
            stage_ease: s.stage_ease,
            fold_stagger: s.fold_stagger,

            travel: self.travel_fraction(s, c),
            spread: s.spread,
            stretch: s.stretch,
            lift: self.altitude(s),
            lift_jitter: s.lift_jitter * g.randomness,
            bob: s.bob,
            bob_rate: s.bob_rate,

            pitch: s.fly_pitch + s.open_pitch * open,
            yaw: 0.0,
            yaw_jitter: s.yaw_jitter * g.randomness,
            roll: s.open_roll * open,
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
            opacity: s.paper_opacity * g.opacity * b.fade,
            ..FoldMeshParams::default()
        };

        self.paper.set_colors(s.color_paper, s.color_shade, s.color_transmit, s.color_ink, s.color_crease);
        self.paper.set_basis(c.origin, c.direction, -c.side, c.length);
        self.paper.update(fx, &self.p);
    }

    fn sync_scraps(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let b = self.b;
        let p = SwarmParams {
            count: (s.scraps.min(MAX_SCRAPS as f32) * g.particle_count).round(),
            lead_mode: LeadPath::Line,
            lead_s: self.travel_fraction(s, c),
            lead_rate: s.speed * g.speed / c.length.max(1e-3),
            lead_rise: s.scrap_rise,
            hand_forward: 0.0,
            hand_side: 0.0,
            hand_height: s.lift,
            end_height: s.scrap_end,
            lattice_x: s.scrap_lattice_x,
            lattice_y: s.scrap_lattice_y,
            lattice_z: s.scrap_lattice_z,
            spacing_side: s.scrap_spacing,
            spacing_up: s.scrap_spacing_up,
            jitter: s.scrap_jitter * g.randomness,
            lag: s.scrap_lag,
            churn: s.scrap_churn,
            breathe: s.scrap_breathe,
            breathe_rate: s.scrap_breathe_rate,
            wander: s.scrap_wander * g.turbulence,
            wander_scale: s.scrap_wander_scale * g.noise_frequency,
            wander_speed: s.scrap_wander_speed * g.noise_speed,
            gather: s.scrap_gather,
            size: s.scrap_size * g.particle_size,
            aspect: s.scrap_aspect,
            size_jitter: s.scrap_size_jitter * g.randomness,
            billboard: 0.0,
            bank: s.scrap_bank,
            bank_max: s.scrap_bank_max,
            dihedral: 0.0,
            flap_rate: 0.0,
            curl: s.scrap_curl,
            edge_stretch: s.scrap_edge_stretch,
            reveal: ease::out_quad(b.open),
            reveal_spread: s.scrap_reveal_spread,
            silhouette: Silhouette::Leaf,
            edge_gain: 1.0,
            lit: 1.0,
            tint: s.scrap_tint,
            tint_jitter: s.scrap_tint_jitter * g.randomness,
            tint_along: s.scrap_tint_along,
            opacity: s.scrap_opacity * g.opacity * b.fade,
            glow: s.scrap_glow * g.glow,
            soft_fade: s.scrap_soft_fade,
            ..SwarmParams::default()
        };
        self.scraps.set_colors(s.color_scrap_a, s.color_scrap_b, s.color_scrap_c, Some(s.color_scrap_d));
        self.scraps.set_basis(c.origin, c.direction, -c.side, c.length);
        self.scraps.update(fx, c.age, &p);
    }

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

        let chaff = fx.particles.sys(self.chaff);
        chaff.set_gradient(s.color_chaff_a, s.color_chaff_b, s.color_chaff_c, Some(s.color_chaff_d));
        chaff.u.gravity = Vec3::new(0.0, s.chaff_gravity, 0.0);
        chaff.u.size_scale = s.chaff_size * g.particle_size * 7.0;
        chaff.u.life_scale = s.chaff_lifetime * 0.5 * g.particle_lifetime;
        chaff.u.speed_scale = g.particle_speed;
        chaff.u.opacity = g.opacity;
    }

    /// Where a random live sheet is.
    fn sheet_point(&self, fx: &mut Fx) -> Vec3 {
        let count = self.p.count.round().max(1.0);
        let index = (fx.rand() * count).floor() as usize;
        self.paper.sheet_point(index, &self.p)
    }

    /// Dust and chaff off the flock. `scale`: the emission ramp, 0 to 1.
    fn flock_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        if scale <= 0.0 {
            return;
        }

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            let position = self.sheet_point(fx);
            fx.emit(self.dust, dust_count, Emit { position, radius: s.sheet_width * 0.9, direction: Some(Vec3::Y), speed: s.dust_speed, speed_variance: 0.8, spread: s.dust_spread, size: 0.5, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.3, ..default() });
        }

        let chaff_count = (self.chaff_emitter.tick(dt, s.chaff_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if chaff_count > 0 {
            let position = self.sheet_point(fx);
            let direction = (c.direction * -0.5).with_y(0.7).normalize();
            fx.emit(self.chaff, chaff_count, Emit { position, radius: s.sheet_width * 0.7, direction: Some(direction), speed: s.chaff_speed, speed_variance: 0.7, spread: s.chaff_spread, size: 0.12, size_variance: 0.65, life: s.chaff_lifetime, life_variance: 0.45, spin: s.chaff_spin, ..default() });
        }
    }
}

impl Ability for Origami {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The flock: one draw, every bird folded in the vertex stage.
        let paper = FoldMesh::new(fx, FoldMeshOptions { pattern: FoldPattern::Crane, layout: FoldLayout::Line, capacity: MAX_SHEETS, segments: SEGMENTS, segments_v: None, render_order: 4.0, name: "Origami:cranes" });
        // The offcuts flying with it.
        let scraps = Swarm::new(fx, SwarmOptions { capacity: MAX_SCRAPS, silhouette: Silhouette::Leaf, additive: false, render_order: 5.0, name: Some("Origami:scraps".into()) });

        let dust = fx.particles.get("origami.dust", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 0.6, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.4;
        u.end_size = 2.2;
        u.size_in = 0.14;
        u.fade_in = 0.18;
        u.fade_out = 0.45;

        let chaff = fx.particles.get("origami.chaff", ParticleOptions { capacity: 1400, shape: ParticleShape::Leaf, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(chaff).u;
        u.drag = 1.9;
        u.end_size = 1.0;
        u.size_in = 0.06;
        u.fade_in = 0.05;
        u.fade_out = 0.55;

        Origami { paper, scraps, dust, chaff, dust_emitter: RateEmitter::default(), chaff_emitter: RateEmitter::default(), seed: 0.0, b: Beats { fade: 1.0, ..default() }, p: FoldMeshParams::default(), bob_rate: 1.0 }
    }

    fn instance_count(&self) -> usize {
        self.paper.count() + self.scraps.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.open_time + s.hold_time) * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.sink_time.max(0.05)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 + 0.06 * (c.age * self.bob_rate).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.chaff_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.paper.roll(fx, self.seed);
        self.scraps.roll(fx, Some(self.seed));
        self.paper.set_visible(fx, true);

        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
        self.flock_fx(s, c, fx, dt, self.b.fly * 0.15);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);

        // The ring of dust the flock knocks off the floor beneath it.
        fx.decal(DecalType::DustRing, c.point_at(1.0), DecalOptions { radius: s.ring_radius * g.explosion_intensity, life: s.ring_life, intensity: s.ring_intensity, growth: 0.6, color_a: Some(s.color_ring_a), color_b: Some(s.color_ring_b), height: 0.012, ..default() });

        // The torn corners, thrown from the flock rather than from the floor.
        let position = self.sheet_point(fx);
        let direction = (c.direction * -0.35).with_y(0.85).normalize();
        let mut emit = Emit { position, radius: s.stretch * 0.5, direction: Some(direction), speed: s.chaff_speed * 1.4, speed_variance: 0.85, spread: 1.0, size: 0.14, size_variance: 0.75, life: s.chaff_lifetime * 1.2, life_variance: 0.5, spin: s.chaff_spin * 1.3, ..default() };
        fx.emit(self.chaff, (s.chaff_burst * g.particle_count).round() as usize, emit);

        emit.direction = Some(Vec3::Y);
        emit.speed = s.dust_speed * 1.6;
        emit.spread = 1.0;
        emit.size = 0.6;
        emit.life = s.dust_lifetime * 1.15;
        emit.spin = 0.4;
        fx.emit(self.dust, (s.dust_burst * g.particle_count).round() as usize, emit);

        fx.shake(s.open_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.25 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.resolve_beats(s, c, t);
        self.sync(s, c, fx);

        let opening = if t <= 1.0 { 1.0 - ease::in_quad(self.b.open) } else { 0.0 };
        self.flock_fx(s, c, fx, dt, opening);

        if t <= 1.0 {
            fx.rumble(s.rumble * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.paper.reset(fx);
        self.scraps.reset(fx);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Origami>("origami");
}
