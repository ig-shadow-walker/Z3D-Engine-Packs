//! Sanguine Pact: a bargain sealed on a circle. The pool draws itself, a column of mist rises,
//! beads of blood climb on real inclined orbits round it, and the seal flattens every orbit into
//! one ring (the reference's `SanguinePactAbility`).

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::hull_block;
use crate::materials::bead_orbit::{BeadState, MAX_BEADS, bead_shape, bead_uniforms};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Sanguinepact as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

/// Samples along one filament.
const NODES: usize = 64;
/// The most filaments across all three roles.
const MAX_FILAMENTS: usize = 44;

const ROLE_THREADS: usize = 0;
const ROLE_RIM: usize = 1;
const ROLE_LEASH: usize = 2;

const TAU: f32 = std::f32::consts::TAU;

pub struct Sanguinepact {
    pool: GroundField,
    column: VolumeHull,
    beads: ShapeId,
    paths: FilamentPaths,
    motes: ParticleId,
    drips: ParticleId,
    mote_emitter: RateEmitter,
    drip_emitter: RateEmitter,
    /// The cast's one dice roll.
    seed: f32,
    /// Filaments and beads drawn last frame.
    live: usize,
    /// The stain is laid once a cast, at the seal.
    stained: bool,
}

impl Sanguinepact {
    /// 0..1 how far the pact has run out to the circle.
    fn draw(c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel { c.u } else { 1.0 }
    }

    /// 0..1 through the hold.
    fn hold(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        match c.phase {
            CastPhase::Travel => 0.0,
            CastPhase::Impact => saturate(c.impact_time / self.impact_duration(s, g)),
            _ => 1.0,
        }
    }

    /// 0..1 through the seal phase.
    fn seal_phase(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / self.fade_duration(s, g))
    }

    /// 0..1 how flat the orbits are: snaps over the first `sealSnap` of the seal phase.
    fn seal(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        ease::out_cubic(saturate(self.seal_phase(s, c, g) / s.seal_snap.max(0.02)))
    }

    /// 0..1 how far the beads have climbed the column.
    fn climb(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        match c.phase {
            CastPhase::Travel => 0.0,
            CastPhase::Impact => ease::out_cubic(saturate(self.hold(s, c, g) / s.climb_time.max(0.02))),
            _ => 1.0,
        }
    }

    /// 0..1 how far the mist column has risen.
    fn rise(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        match c.phase {
            CastPhase::Travel => 0.0,
            CastPhase::Impact => ease::out_quad(saturate(self.hold(s, c, g) / s.column_time.max(0.02))),
            _ => 1.0,
        }
    }

    /// The footprint the indicator measured out, metres.
    fn radius(s: &Settings) -> f32 {
        s.zone_radius.max(0.05)
    }

    /// The centre of the pact: the far end of the aimed line, on the floor.
    fn centre_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// Where the leash leaves the caster.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// Works the pool, the column, the beads and the three filament roles out from the live
    /// settings. `fade` is 1 while the pact stands, falling to 0 as it goes out.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let zone = Self::radius(s);
        let draw = Self::draw(c);
        let climb = self.climb(s, c, g);
        let rise = self.rise(s, c, g);
        let seal = self.seal(s, c, g);
        let centre = Self::centre_point(c);

        // The pool draws itself on the travel clock, and at the end of the seal is pulled back
        // into the rim rather than dimmed.
        let grow = draw;
        self.pool.set_visible(fx, fade > 0.002 && grow > 0.002);
        self.pool.update(
            fx,
            &GroundParams {
                centre: Some(centre),
                yaw: c.direction.x.atan2(c.direction.z),
                height: s.pool_height,
                radius: zone * s.pool_scale,
                grow,
                recede: ease::in_quad(saturate((self.seal_phase(s, c, g) - s.seal_hold) / (1.0 - s.seal_hold).max(0.02))),
                fade,
                seed: self.seed,
                edge: s.pool_edge,
                ragged: s.pool_ragged,
                ragged_scale: s.pool_ragged_scale,
                warp: s.pool_warp,
                relief: s.pool_relief,
                normal_step: s.pool_normal_step,
                ambient: s.pool_ambient,
                wrap: s.pool_wrap,
                specular: s.pool_specular,
                gloss: s.pool_gloss,
                parallax: s.pool_parallax,
                cell: s.pool_cell,
                lift: s.pool_lift,
                depth: s.pool_depth,
                thickness: s.pool_thickness,
                detail: s.pool_detail,
                speed: s.pool_speed,
                flow: s.pool_flow,
                wind_angle: s.pool_wind_angle,
                additive: false,
                emissive: s.pool_emissive,
                opacity: s.pool_opacity,
                depth_fade: s.pool_depth_fade,
                color_base: s.color_pool_base,
                color_edge: s.color_pool_edge,
                color_glow: s.color_pool_glow,
                color_deep: s.color_pool_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );

        // The column grows with the rise, so the hull is never taller than the mist in it.
        let column_radius = (zone * s.mist_scale).max(0.05);
        self.column
            .place(centre, Some(c.direction))
            .set_size(column_radius, (s.mist_height * rise).max(0.05), column_radius)
            .set_fade(fx, fade * rise)
            .sync(fx, &hull_block!(s, mist));

        // The beads climb out of the pool as it draws, and go out with the fade.
        let count = (s.bead_count * g.particle_count).round().clamp(0.0, MAX_BEADS as f32);
        let state = BeadState { centre, age: c.age, seed: self.seed, count, climb, seal, reveal: draw.min(fade), fade };
        let beads = fx.shapes.get_mut(self.beads);
        bead_uniforms(s, g, &state).set(beads);
        // Sorted against the mist and the pool by where it stands.
        beads.transform.translation = centre;
        beads.visible = count > 0.0 && fade > 0.002;

        // Threads climb with the beads and are retired by the seal.
        let a = centre.with_y(s.bead_climb_base);
        let b = a.with_y(a.y + s.thread_pole_height);
        self.paths
            .role(ROLE_THREADS)
            .set_count(s.thread_count * (1.0 - seal))
            .orbit(a, b, zone * s.thread_radius_scale, s.thread_arc, s.thread_spin, s.thread_wobble, s.thread_tilt, s.thread_tilt_spread, s.thread_radius_jitter)
            .style(s.thread_kink, s.thread_width_scale, s.thread_dim * climb, 1.0)
            .ends(1.0, 1.0, 1.0, 1.0)
            .draw(2.0, 0.1, -1e4, 0.0);

        // Rim arcs don't exist until the seal lands. A flat filament keeps its kink low.
        let a = centre.with_y(s.rim_height);
        let b = a.with_y(a.y + 1.0);
        self.paths
            .role(ROLE_RIM)
            .set_count(s.rim_arcs * seal)
            .rim(a, b, zone * s.rim_scale, s.rim_span, s.rim_speed, s.rim_arc_lift, s.rim_arc_jitter, s.rim_arc_hug, self.seed)
            .style(s.rim_kink, s.rim_width_scale, s.rim_dim, 0.3)
            .ends(1.0, 1.0, 1.0, 1.0)
            .draw(2.0, 0.08, s.rim_height * 0.25, 0.6);

        // The leash exists only while the pact is being offered.
        let offering = if c.phase == CastPhase::Travel { 1.0 } else { 0.0 };
        let hand = Self::hand_point(s, c);
        let a = centre.with_y(s.pool_height);
        self.paths
            .role(ROLE_LEASH)
            .set_count(s.leash_count * offering)
            .line(hand, a, s.leash_sag, s.leash_spread_near, s.leash_spread, s.leash_spread_curve, s.leash_twist, s.leash_twist_speed, s.leash_converge)
            .style(s.leash_kink, s.leash_width_scale, s.leash_dim, 0.6)
            .ends(0.0, 1.0, 0.0, 1.0)
            .draw(draw, 0.12, 0.0, 1.2);

        let look = FilamentLook {
            width: s.thread_width,
            glow_width: s.thread_glow_width,
            glow_opacity: s.thread_glow_opacity,
            jitter: s.thread_jitter,
            jitter_scale: s.thread_jitter_scale,
            octaves: s.thread_octaves,
            jitter_falloff: s.thread_jitter_falloff,
            crawl: s.thread_crawl,
            pinch: s.thread_pinch,
            restrike: s.thread_restrike,
            flicker: s.thread_flicker,
            flicker_speed: s.thread_flicker_speed,
            strand_flash: s.thread_strand_flash,
            core_sharp: s.thread_core_sharp,
            glow_falloff: s.thread_glow_falloff,
            soft_fade: s.thread_soft_fade,
            opacity: s.thread_opacity,
            glow: s.thread_glow,
            color_core: s.color_thread_core,
            color_inner: s.color_thread_inner,
            color_outer: s.color_thread_outer,
            color_halo: s.color_thread_halo,
            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        };
        self.paths.sync(fx, &look, fade, self.seed);
        self.live = count as usize + self.paths.live_count();

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let drips = fx.particles.sys(self.drips);
        drips.set_gradient(s.color_drip_a, s.color_drip_b, s.color_drip_c, Some(s.color_drip_d));
        drips.u.gravity = Vec3::new(0.0, s.drip_gravity, 0.0);
        drips.u.size_scale = s.drip_size * g.particle_size * 7.0;
        drips.u.life_scale = s.drip_lifetime * 0.5 * g.particle_lifetime;
        drips.u.speed_scale = g.particle_speed;
        drips.u.opacity = g.opacity;

        // The light stands a third of the way up the column.
        c.position = centre.with_y(s.mist_height * rise * 0.34 + s.pool_height);
    }

    /// Motes lifted by the column and drips shed by the beads; `scale` thins them.
    fn pact_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let zone = Self::radius(s);
        let centre = Self::centre_point(c);

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            // Off the pool's surface: the column carries them, it doesn't make them.
            fx.emit(
                self.motes,
                mote_count,
                Emit {
                    position: centre.with_y(s.pool_height + 0.05),
                    radius: zone * s.pool_scale * 0.85,
                    direction: Some(Vec3::Y),
                    speed: s.mote_speed,
                    speed_variance: 0.7,
                    spread: 0.35,
                    size: 0.07,
                    size_variance: 0.7,
                    life: s.mote_lifetime,
                    life_variance: 0.45,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        let drip_count = (self.drip_emitter.tick(dt, s.drip_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if drip_count > 0 {
            // From the beads' mean orbit, at a height inside the climbing band.
            let angle = fx.rand() * TAU;
            let orbit = zone * s.orbit_scale;
            let climb = self.climb(s, c, g);
            let y = s.bead_climb_base + s.bead_climb_top * fx.rand() * climb;
            fx.emit(
                self.drips,
                drip_count,
                Emit {
                    position: Vec3::new(centre.x + angle.cos() * orbit, y, centre.z + angle.sin() * orbit),
                    radius: s.bead_size * 3.0,
                    direction: Some(Vec3::NEG_Y),
                    speed: s.drip_speed,
                    speed_variance: 0.6,
                    spread: 0.5,
                    size: 0.09,
                    size_variance: 0.6,
                    life: s.drip_lifetime,
                    life_variance: 0.4,
                    spin: 0.0,
                    ..default()
                },
            );
        }
    }

    /// The snap: the rim arrives and the pact is sealed.
    fn seal_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let centre = Self::centre_point(c);

        fx.burst(
            BurstMode::Water,
            centre.with_y(s.rim_height),
            BurstOptions {
                radius: s.seal_burst_size * 0.25,
                end_radius: s.seal_burst_size * g.explosion_intensity,
                life: 0.55,
                intensity: s.seal_burst_intensity,
                opacity: 0.8,
                fresnel: 1.5,
                displace: 0.4,
                // Squashed hard: the seal is a ring closing in a plane.
                squash: 0.3,
                color_a: Some(s.color_seal_a),
                color_b: Some(s.color_seal_b),
                color_c: Some(s.color_seal_c),
                ..default()
            },
        );

        fx.decal(
            DecalType::Shockwave,
            centre,
            DecalOptions {
                radius: s.seal_shock_radius * g.explosion_intensity,
                life: 0.5,
                width: 0.06,
                intensity: 0.9,
                color_a: Some(s.color_seal_shock_a),
                color_b: Some(s.color_seal_shock_b),
                ..default()
            },
        );

        fx.decal(
            DecalType::Foam,
            centre,
            DecalOptions { radius: s.stain_radius, life: s.stain_life, intensity: s.stain_intensity, color_a: Some(s.color_stain_a), color_b: Some(s.color_stain_b), height: 0.013, ..default() },
        );

        // Drips flung outward off the closing rim, and motes with them.
        let mut emit = Emit {
            position: centre.with_y(s.rim_height),
            radius: Self::radius(s) * s.rim_scale,
            direction: Some(Vec3::Y),
            speed: s.drip_speed * 3.2,
            speed_variance: 0.85,
            spread: 1.0,
            size: 0.11,
            size_variance: 0.7,
            life: s.drip_lifetime * 1.4,
            life_variance: 0.5,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.drips, (s.seal_drips * g.particle_count).round().max(0.0) as usize, emit);

        emit.speed = s.mote_speed * 3.5;
        emit.size = 0.08;
        emit.life = s.mote_lifetime;
        fx.emit(self.motes, (s.seal_motes * g.particle_count).round().max(0.0) as usize, emit);

        fx.shake(s.seal_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.seal_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }
}

impl Ability for Sanguinepact {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Not additive: a pool of blood is darker than the floor it lies on.
        let pool = GroundField::new(fx, GroundOptions { mode: GroundMode::Pool, additive: false, depth_test: true, render_order: Some(5.0), name: Some("SanguinePact:pool".into()), ..default() });
        let column = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Cylinder, medium: Medium::Mist, max_steps: 40, render_order: 12.0, ..default() });
        let seeds: Vec<f32> = (0..MAX_BEADS).map(|_| fx.rand()).collect();
        let beads = fx.shapes.add(bead_shape(&seeds));
        let paths = FilamentPaths::new(fx, FilamentOptions { samples: NODES, capacity: MAX_FILAMENTS, render_order: 11.0 });

        // Hard flecks of blood carried up by the column; not additive, so no pink sparks.
        let motes = fx.particles.get("sanguinepact.motes", ParticleOptions { capacity: 2000, shape: ParticleShape::Soft, additive: false, curl: true, lit: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.1;
        u.end_size = 0.3;
        u.size_in = 0.08;
        u.fade_in = 0.12;
        u.fade_out = 0.4;

        // What the beads shed on the way round: falls back into the pool.
        let drips = fx.particles.get("sanguinepact.drips", ParticleOptions { capacity: 1200, shape: ParticleShape::Soft, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(drips).u;
        u.drag = 0.5;
        u.end_size = 0.5;
        u.size_in = 0.03;
        u.fade_in = 0.05;
        u.fade_out = 0.45;

        Sanguinepact { pool, column, beads, paths, motes, drips, mote_emitter: RateEmitter::default(), drip_emitter: RateEmitter::default(), seed: 0.0, live: 0, stained: false }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// The column stands and the beads climb.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.hold_time * g.lifetime).max(0.05)
    }

    /// Then the pact seals and goes out.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.seal_time.max(0.05)
    }

    /// Two slow beats, so the light breathes.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.85 + 0.15 * (c.age * 1.9).sin() * (c.age * 0.7).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.drip_emitter.reset();
        self.stained = false;
        self.seed = fx.rand() * 100.0;
        self.sync(s, c, fx, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        // The pool is still drawing itself, so it sheds little yet.
        self.pact_fx(s, c, fx, dt, Self::draw(c) * 0.5);
    }

    /// The pact is offered here, not sealed: the leash lets go and the pool rings.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.decal(
            DecalType::Ripple,
            Self::centre_point(c),
            DecalOptions {
                radius: Self::radius(s) * s.pool_scale * 1.1,
                life: 0.9,
                width: 0.08,
                intensity: 0.55,
                color_a: Some(s.color_pool_edge),
                color_b: Some(s.color_pool_base),
                ..default()
            },
        );
        c.light_boost = s.light_intensity * 0.35 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // Full strength until `sealHold` of the seal phase has gone by, then out.
        let phase = if t <= 1.0 { 0.0 } else { saturate(t - 1.0) };
        let out = saturate((phase - s.seal_hold) / (1.0 - s.seal_hold).max(0.02));
        let fade = 1.0 - ease::in_quad(out);

        self.sync(s, c, fx, fade);

        // The one-shot fires as the flattening completes, not on entry to the phase.
        if !self.stained && self.seal(s, c, fx.g) > 0.85 {
            self.stained = true;
            self.seal_fx(s, c, fx);
        }

        let scale = if t <= 1.0 { lerp(0.5, 1.0, self.climb(s, c, fx.g)) } else { fade * 0.3 };
        self.pact_fx(s, c, fx, dt, scale);

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.stained = false;
        self.pool.set_visible(fx, false);
        self.pool.clear_marks();
        self.column.set_fade(fx, 0.0);
        self.paths.clear(fx);
        fx.shapes.get_mut(self.beads).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Sanguinepact>("sanguinepact");
}
