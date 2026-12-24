//! Singularity: a gravity well opened over the aimed circle (the reference's
//! `SingularityAbility`).
//!
//! Three beats: it forms as a seed thrown downrange, pulls for a long couple of seconds while
//! everything nearby winds inward, then inverts: the lens flips sign for a moment and everything
//! is thrown back out. The lens (a Distortion LENS bending the frame round the well) is the spell;
//! the streams fall in on a closed-form orbit, the horizon is a disc darker than what it covers,
//! dust motes on a contracting lattice wind in, and the floor opens into a funnel under it.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::singularity::{WellState, horizon_shape, infall_shape, sync_horizon, sync_infall};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Singularity as Settings, SpellbookSettings};
use crate::vfx::distortion::{DistortionFacing, DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::swarm::{LeadPath, Silhouette, Swarm, SwarmOptions, SwarmParams};

/// The most infall streams.
const MAX_STREAMS: usize = 160;
/// Samples along one stream's tail.
const TRAIL_NODES: usize = 22;
/// The most dust motes.
const MAX_MOTES: usize = 288;

/// The cast's beats, all 0..1, refilled every frame.
#[derive(Clone, Copy, Debug, Default)]
struct Beats {
    /// How much of the well exists.
    open: f32,
    /// How far through the long haul.
    pull: f32,
    /// The collapse impulse, 1 to 0 over `invertTime`.
    flip: f32,
    /// The outward throw.
    blow: f32,
    /// The master opacity.
    fade: f32,
}

pub struct Singularity {
    streams: ShapeId,
    horizon: ShapeId,
    lens: DistortionField,
    funnel: GroundField,
    motes: Swarm,
    dust: ParticleId,
    shards: ParticleId,
    sparks: ParticleId,
    dust_emitter: RateEmitter,
    shard_emitter: RateEmitter,
    /// Rolled each cast so no two wells draw the same disc.
    seed: f32,
    /// The collapse has fired.
    inverted: bool,
    stream_count: usize,
    b: Beats,
    state: WellState,
    /// The light's breathing (the shimmer takes no settings).
    light_breathe: f32,
    light_breathe_rate: f32,
}

impl Singularity {
    /// The travel parameter: the front's while it flies, 1 once it has landed.
    fn s_of(c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel { c.u } else { 1.0 }
    }

    /// Where the well hangs: a seed riding the front low, then at `wellHeight` over the circle.
    fn well_point(s: &Settings, c: &CastCtx) -> Vec3 {
        let k = Self::s_of(c);
        c.point_at(k).with_y(lerp(s.launch_height, s.well_height, ease::out_quad(k)))
    }

    /// The floor point under the well.
    fn floor_point(c: &CastCtx) -> Vec3 {
        c.point_at(Self::s_of(c))
    }

    /// The beats from the phase clock: `t` 0..1 through the impact phase, then 1..2 through the
    /// fade. The splits are fractions of their own phase, so the lifetime setting stretches the
    /// pull without sliding the form.
    fn resolve_beats(&mut self, s: &Settings, c: &CastCtx, t: f32) {
        let b = &mut self.b;
        if c.phase == CastPhase::Travel {
            b.open = s.seed_open * ease::out_quad(c.u);
            b.pull = 0.0;
            b.flip = 0.0;
            b.blow = 0.0;
            b.fade = 1.0;
            return;
        }
        if t <= 1.0 {
            let form_frac = saturate(s.form_time / (s.form_time + s.pull_time).max(1e-3));
            let f = saturate(t / form_frac.max(1e-3));
            b.open = lerp(s.seed_open, 1.0, ease::out_cubic(f));
            b.pull = saturate((t - form_frac) / (1.0 - form_frac).max(1e-3));
            b.flip = 0.0;
            b.blow = 0.0;
            b.fade = 1.0;
            return;
        }
        let flip_frac = saturate(s.invert_time / (s.invert_time + s.throw_time).max(1e-3));
        let k = saturate(t - 1.0);
        // The impulse: 1 on the frame the well lets go, gone `invertTime` later.
        b.flip = 1.0 - saturate(k / flip_frac.max(1e-3));
        b.blow = ease::out_cubic(k);
        b.open = 1.0;
        b.pull = 1.0;
        // The well holds through the whole flip and only then dies.
        b.fade = 1.0 - ease::in_cubic(saturate((k - flip_frac) / (1.0 - flip_frac).max(1e-3)));
    }

    /// Everything that draws, from the settings and the beats; every part gets the same centre.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let b = self.b;
        self.light_breathe = s.light_breathe;
        self.light_breathe_rate = s.light_breathe_rate;

        self.stream_count = (s.streams.round() as i64).clamp(1, MAX_STREAMS as i64) as usize;
        self.state = WellState { centre: Self::well_point(s, c), age: c.age, seed: self.seed, open: b.open, pull: b.pull, blow: b.blow, fade: b.fade, count: self.stream_count };

        let streams = fx.shapes.get_mut(self.streams);
        streams.visible = true;
        sync_infall(streams, s, g, &self.state);
        let horizon = fx.shapes.get_mut(self.horizon);
        horizon.visible = true;
        sync_horizon(horizon, s, g, &self.state);

        self.sync_lens(s, fx);
        self.sync_funnel(s, c, fx);
        self.sync_motes(s, c, fx);
        self.sync_particles(s, fx);

        // The light lives on the well.
        c.position = self.state.centre;
    }

    /// The lens. Its falloff is metres in its own plane, and the quad is exactly twice it.
    fn sync_lens(&mut self, s: &Settings, fx: &mut Fx) {
        let b = self.b;
        let radius = s.lens_radius * s.zone_radius * lerp(s.lens_seed, 1.0, b.open);
        // A power on the open beat: the lens deepens rather than dissolving in.
        let ramp = saturate(b.open).powf(s.lens_curve.max(0.05));
        // The sign flips on the collapse: sampling inward magnifies.
        let flipping = s.lens_flips && b.flip > 0.001;
        let p = DistortionParams {
            width: radius * 2.0,
            height: radius * 2.0,
            radius,
            window: s.lens_window,
            core: s.lens_core,
            max_offset: s.lens_max,
            strength: s.lens_strength * ramp * (1.0 + s.lens_pull * b.pull) * (1.0 + s.lens_burst * b.flip) * b.fade,
            swirl: s.lens_swirl * (1.0 + s.lens_swirl_pull * b.pull),
            invert: if flipping || s.lens_inverted { 1.0 } else { 0.0 },
            fold: s.lens_fold,
            depth_reject: s.lens_depth_reject,
            depth_fade: s.lens_depth_fade,
            perspective: s.lens_perspective,
            perspective_ref: s.lens_perspective_ref,
            opacity: s.lens_opacity * b.fade,
            seed: self.seed,
            ..default()
        };
        self.lens.set_anchor(self.state.centre);
        self.lens.update(fx, &p);
    }

    /// The hole the well pulls the floor into; it deepens as the pull tightens.
    fn sync_funnel(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let b = self.b;
        let p = GroundParams {
            centre: Some(Self::floor_point(c)),
            yaw: 0.0,
            height: s.funnel_height,
            radius: s.funnel_radius * s.zone_radius * lerp(s.funnel_seed, 1.0, b.open),
            grow: ease::out_cubic(saturate(b.open)),
            recede: ease::in_quad(saturate(1.0 - b.fade)),
            fade: b.fade,
            seed: self.seed,
            edge: s.funnel_edge,
            ragged: s.funnel_ragged,
            ragged_scale: s.funnel_ragged_scale,
            warp: s.funnel_warp,
            relief: s.funnel_relief,
            parallax: s.funnel_parallax,
            cell: s.funnel_cell,
            cell_jitter: s.funnel_cell_jitter,
            seam: s.funnel_seam,
            thickness: s.funnel_thickness,
            lift: s.funnel_lift,
            depth: s.funnel_depth * lerp(1.0, s.funnel_deepen, b.pull),
            sharp: s.funnel_sharp,
            detail: s.funnel_detail,
            additive: false,
            emissive: s.funnel_emissive,
            opacity: s.funnel_opacity,
            depth_fade: s.funnel_depth_fade,
            color_base: s.color_funnel_base,
            color_edge: s.color_funnel_edge,
            color_glow: s.color_funnel_glow,
            color_deep: s.color_funnel_deep,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.funnel.update(fx, &p);
    }

    /// The dust: a lattice about the well (the POINT lead is the far end of the cast line) whose
    /// spacing contracts on the pull and is thrown out on the collapse.
    fn sync_motes(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let b = self.b;
        let squeeze = lerp(1.0, s.mote_collapse, ease::in_out_cubic(b.pull));
        let eject = 1.0 + s.mote_eject * b.blow;
        let p = SwarmParams {
            count: (s.mote_count * g.particle_count).round(),
            lead_mode: LeadPath::Point,
            end_height: s.well_height,
            lattice_x: s.mote_lattice_x,
            lattice_y: s.mote_lattice_y,
            lattice_z: s.mote_lattice_z,
            spacing_side: s.mote_spacing * squeeze * eject,
            spacing_up: s.mote_spacing_up * squeeze * eject,
            jitter: s.mote_jitter * squeeze * g.randomness,
            lag: s.mote_lag,
            // Not ramped: it's a rate on the shared clock, so changing it mid-cast slews the flock.
            churn: s.mote_churn,
            breathe: s.mote_breathe,
            breathe_rate: s.mote_breathe_rate,
            wander: s.mote_wander * g.turbulence,
            wander_scale: s.mote_wander_scale * g.noise_frequency,
            wander_speed: s.mote_wander_speed * g.noise_speed,
            gather: s.mote_gather,
            size: s.mote_size * g.particle_size,
            aspect: s.mote_aspect,
            size_jitter: s.mote_size_jitter * g.randomness,
            billboard: 1.0,
            bank: 0.0,
            bank_max: 0.0,
            dihedral: 0.0,
            flap_rate: 0.0,
            curl: 0.0,
            edge_stretch: s.mote_edge_stretch,
            reveal: saturate(b.open),
            reveal_spread: s.mote_reveal_spread,
            silhouette: Silhouette::Mote,
            edge_gain: 1.0,
            lit: 0.0,
            tint: s.mote_tint,
            tint_jitter: s.mote_tint_jitter,
            tint_along: s.mote_tint_along,
            opacity: s.mote_opacity * g.opacity * b.fade,
            glow: s.mote_glow * g.glow,
            soft_fade: s.mote_soft_fade,
            ..default()
        };
        self.motes.set_colors(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        self.motes.set_basis(c.origin, c.direction, c.side, c.length);
        self.motes.update(fx, c.age, &p);
    }

    /// The three particle systems, recoloured and rescaled every frame.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let pull = self.b.pull;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size * 7.0;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.glow = s.dust_glow * g.glow;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;
        // Radians a second about the well, and a negative expansion so the offset closes on it.
        dust.u.swirl = s.dust_swirl * (1.0 + s.dust_swirl_pull * pull);
        dust.u.swirl_expand = s.dust_contract;

        let shards = fx.particles.sys(self.shards);
        shards.set_gradient(s.color_shard_a, s.color_shard_b, s.color_shard_c, Some(s.color_shard_d));
        shards.u.gravity = Vec3::new(0.0, s.shard_gravity, 0.0);
        shards.u.size_scale = s.shard_size * g.particle_size * 7.0;
        shards.u.life_scale = s.shard_lifetime * 0.5 * g.particle_lifetime;
        shards.u.speed_scale = g.particle_speed;
        shards.u.opacity = g.opacity;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.spark_glow * g.glow;
        sparks.u.stretch = s.spark_stretch;
    }

    /// The seed leaving the caster's hand.
    fn cast_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = Self::well_point(s, c);
        fx.burst(BurstMode::Air, position, BurstOptions { radius: s.cast_burst_size * 0.9, end_radius: s.cast_burst_size * 0.15, life: 0.35, intensity: s.cast_burst_intensity, opacity: 0.85, fresnel: 2.2, displace: 0.35, color_a: Some(s.color_cast_a), color_b: Some(s.color_cast_b), color_c: Some(s.color_cast_c), ..default() });
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;
    }

    /// Dust drawn off the floor and chips torn out of it, both seeded on a ring at the disc's
    /// outer radius. `scale`: thinned once the well is only holding.
    fn well_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let rim = s.disc_outer * s.zone_radius * lerp(s.disc_seed, 1.0, self.b.open);
        let centre = self.state.centre;

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * scale, &g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            let bearing = fx.rand() * TAU;
            let r = rim * fx.rand_range(s.dust_ring, 1.15);
            let mut position = centre;
            position.x += bearing.cos() * r;
            position.z += bearing.sin() * r;
            position.y += fx.rand_range(-1.0, 1.0) * s.dust_spread;
            // Anchored on the well: the swirl turns each particle's offset from it.
            fx.emit(self.dust, dust_count, Emit { position, radius: s.dust_spread, anchor: Some(centre), direction: Some(Vec3::Y), speed: 0.0, speed_variance: 0.0, spread: 1.0, size: 0.1, size_variance: 0.7, life: s.dust_lifetime, life_variance: 0.35, ..default() });
        }

        let shard_count = (self.shard_emitter.tick(dt, s.shard_rate * scale, &g) as f32 * g.particle_count).round() as usize;
        if shard_count > 0 {
            let bearing = fx.rand() * TAU;
            let r = rim * fx.rand_range(0.5, 1.3);
            let mut position = Self::floor_point(c);
            position.x += bearing.cos() * r;
            position.z += bearing.sin() * r;
            position.y += 0.08;
            // Thrown at the well.
            let direction = (centre - position).normalize_or_zero();
            fx.emit(self.shards, shard_count, Emit { position, radius: s.shard_spread, direction: Some(direction), speed: s.shard_speed, speed_variance: 0.5, spread: 0.35, size: 0.12, size_variance: 0.65, life: s.shard_lifetime, life_variance: 0.4, spin: 9.0, ..default() });
        }
    }

    /// The well lets go and throws everything back out.
    fn invert_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = Self::well_point(s, c);

        fx.burst(BurstMode::Storm, position, BurstOptions { radius: s.collapse_size * 0.15, end_radius: s.collapse_size * g.explosion_intensity, life: 0.8, intensity: s.collapse_intensity, opacity: 0.95, fresnel: 1.5, displace: 0.7, color_a: Some(s.color_collapse_a), color_b: Some(s.color_collapse_b), color_c: Some(s.color_collapse_c), ..default() });

        let count = (s.collapse_sparks * g.particle_count).round() as usize;
        fx.emit(self.sparks, count, Emit { position, radius: s.horizon_radius * 1.5, direction: Some(Vec3::new(0.0, 0.25, 0.0)), speed: s.spark_speed, speed_variance: 0.8, spread: 1.0, size: 0.2, size_variance: 0.75, life: s.spark_lifetime, life_variance: 0.5, ..default() });

        // The reference reuses the sparks' emit block here: size and life variance carry over.
        let floor = Self::floor_point(c);
        let count = (s.collapse_shards * g.particle_count).round() as usize;
        fx.emit(self.shards, count, Emit { position: floor, radius: s.disc_outer * s.zone_radius * 0.7, direction: Some(Vec3::Y), speed: s.shard_speed * s.collapse_throw, speed_variance: 0.7, spread: 0.9, size: 0.15, size_variance: 0.75, life: s.shard_lifetime * 1.4, life_variance: 0.5, spin: 12.0, ..default() });

        fx.decal(DecalType::Shockwave, floor, DecalOptions { radius: s.collapse_ring_radius * g.explosion_intensity, life: 0.7, width: 0.05, intensity: s.collapse_ring_intensity, color_a: Some(s.color_ring_a), color_b: Some(s.color_ring_b), ..default() });
        fx.decal(DecalType::Crack, floor, DecalOptions { radius: s.crack_radius, life: s.crack_life, width: s.crack_branches, intensity: s.crack_intensity, color_a: Some(s.color_crack_a), color_b: Some(s.color_crack_b), ..default() });

        fx.shake(s.collapse_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_collapse_flash, s.collapse_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 2.0 * g.explosion_intensity;
    }
}

impl Ability for Singularity {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The infall: one ribbon a stream, one draw. The horizon over it.
        let streams = fx.shapes.add(infall_shape(TRAIL_NODES, MAX_STREAMS));
        fx.shapes.get_mut(streams).visible = false;
        let horizon = fx.shapes.add(horizon_shape());
        fx.shapes.get_mut(horizon).visible = false;

        let lens = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Lens, facing: Some(DistortionFacing::Billboard), name: "Singularity:lens".into(), ..default() });

        let mut funnel = GroundField::new(fx, GroundOptions { mode: GroundMode::Funnel, additive: false, name: Some("Singularity:funnel".into()), ..default() });
        funnel.set_visible(fx, false);

        let motes = Swarm::new(fx, SwarmOptions { capacity: MAX_MOTES, silhouette: Silhouette::Mote, additive: true, render_order: 12.0, name: None });

        // Dust on the particles' swirl path: the offset from the well contracts over a mote's
        // life, so each runs an inward spiral. Emitted at rest so the anchor doesn't drift.
        let dust = fx.particles.get("singularity.dust", ParticleOptions { capacity: 2400, shape: ParticleShape::Soft, additive: true, swirl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 1.2;
        u.end_size = 0.35;
        u.size_in = 0.1;
        u.fade_in = 0.12;
        u.fade_out = 0.45;

        // Chips torn off the floor: lit, silhouetted against the glow.
        let shards = fx.particles.get("singularity.shards", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(shards).u;
        u.drag = 0.4;
        u.end_size = 0.7;
        u.fade_out = 0.6;

        // What the collapse spits back out.
        let sparks = fx.particles.get("singularity.sparks", ParticleOptions { capacity: 1600, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.1;
        u.end_size = 0.2;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.4;

        Singularity {
            streams,
            horizon,
            lens,
            funnel,
            motes,
            dust,
            shards,
            sparks,
            dust_emitter: RateEmitter::default(),
            shard_emitter: RateEmitter::default(),
            seed: 0.0,
            inverted: false,
            stream_count: 1,
            b: Beats { fade: 1.0, ..default() },
            state: WellState::default(),
            light_breathe: 0.0,
            light_breathe_rate: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.stream_count + self.motes.count()
    }

    /// Form and pull share the impact phase; the collapse owns the fade.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.form_time + s.pull_time) * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.invert_time + s.throw_time).max(0.05)
    }

    /// The well breathes slowly.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - self.light_breathe * (0.5 - 0.5 * (c.age * self.light_breathe_rate).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.shard_emitter.reset();
        self.inverted = false;

        self.seed = fx.rand() * 100.0;
        self.motes.roll(fx, Some(self.seed));

        self.lens.set_visible(fx, true);
        self.funnel.set_visible(fx, true);
        self.funnel.clear_marks();

        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
        self.cast_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
        self.well_fx(s, c, fx, dt, s.travel_emission);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    /// The well opens.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.resolve_beats(s, c, 0.0);
        let position = Self::well_point(s, c);

        fx.burst(BurstMode::Air, position, BurstOptions { radius: s.form_burst_size * g.explosion_intensity, end_radius: s.form_burst_size * 0.12, life: 0.55, intensity: s.form_burst_intensity, opacity: 0.9, fresnel: 2.4, displace: 0.4, squash: 0.85, color_a: Some(s.color_form_a), color_b: Some(s.color_form_b), color_c: Some(s.color_form_c), ..default() });

        // The ground snapping as the well seats.
        fx.decal(DecalType::Shockwave, Self::floor_point(c), DecalOptions { radius: s.form_ring_radius * g.explosion_intensity, life: 0.55, width: 0.07, intensity: s.form_ring_intensity, color_a: Some(s.color_ring_a), color_b: Some(s.color_ring_b), ..default() });

        fx.shake(s.form_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_form_flash, s.form_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.7 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // The collapse fires on the first frame of the fade, the frame the lens changes sign.
        if t > 1.0 && !self.inverted {
            self.inverted = true;
            self.invert_fx(s, c, fx);
        }

        self.resolve_beats(s, c, t);
        self.sync(s, c, fx);

        // Dust is drawn in right up to the flip, then stops dead.
        let pull = self.b.pull;
        self.well_fx(s, c, fx, dt, if t <= 1.0 { lerp(1.0, s.hold_emission, pull) } else { 0.0 });

        if t <= 1.0 {
            fx.rumble(s.rumble * (1.0 + pull * s.rumble_pull) * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.lens.set_visible(fx, false);
        self.funnel.set_visible(fx, false);
        self.funnel.clear_marks();
        self.motes.reset(fx);
        self.inverted = false;
        self.stream_count = 1;
        fx.shapes.get_mut(self.streams).visible = false;
        fx.shapes.get_mut(self.horizon).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Singularity>("singularity");
}
