//! Cyclone: a vortex touching down on the aimed circle (the reference's `CycloneAbility`).
//!
//! Four beats over three phases. Travel: a whorl of dust turns over on the target circle while
//! the cast goes out; the scour inks itself and the ground ribbons crawl in. Touchdown, the first
//! `spin_up` seconds of the impact phase: the column stands up out of the whorl, from a thread to
//! its full profile. Hold: it grinds, throws debris up the wall and drags grit in across the
//! floor. Rope-out, `fade_time`: the foot lifts to `rope_lift` of the height while the column
//! thins to a thread, so it dies from the bottom upward.
//!
//! The funnel's profile is one function, the tube's `radius_at`. Nothing here writes down a
//! radius: the wall ribbons, the flock's orbit, the dust ring, the debris and the scour all ask
//! the tube. The one measurement that isn't the profile is `zone_radius`, the aim circle: the
//! floor the vortex draws air off, wider than the foot.
//!
//! A cast keeps two dice rolls: the seed, and a 0..1 turn for the scour's grooves.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Cyclone as Settings, SpellbookSettings};
use crate::tube_block;
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::swarm::{LeadPath, Silhouette, Swarm, SwarmOptions, SwarmParams};
use crate::vfx::tube::{Tube, TubeOptions, TubePath, TubeState};

/// The most filaments a ribbon role holds.
const MAX_WALL: usize = 18;
const MAX_INTAKE: usize = 12;
/// Samples along one ribbon.
const RIBBON_NODES: usize = 64;
/// Agents the flock is built with; `swarm_count` stops here.
const SWARM_CAPACITY: usize = 192;
/// How many bearings one frame's dust is split between: a vortex sheds off its whole
/// circumference, and a frame's worth from one bearing reads as a puff thrown sideways.
const RING_BATCHES: usize = 4;

pub struct Cyclone {
    /// The column, and the profile everything reads.
    funnel: Tube,
    /// The wall ribbons and the intake.
    paths: FilamentPaths,
    /// Leaves, not birds: torn debris tumbles and curls.
    swarm: Swarm,
    scour: GroundField,
    /// The skirt. Not additive, so the vortex hides the floor behind it; swirling, so the skirt
    /// turns with the funnel.
    dust: ParticleId,
    /// Chips carried up the wall: lit, they are rock.
    debris: ParticleId,
    /// Grit streaming in across the floor, stretched along its velocity.
    grit: ParticleId,
    dust_emitter: RateEmitter,
    debris_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    seed: f32,
    yaw_roll: f32,
    /// The settings' shimmer, for the light.
    shimmer: f32,
    shimmer_speed: f32,
}

/// Whole filaments, never more than the role holds.
fn clamp_count(value: f32, max: usize) -> f32 {
    value.round().clamp(0.0, max as f32)
}

impl Cyclone {
    /// Where the vortex stands: the far end of the aimed line, on the floor.
    fn centre_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// 0 while the cast travels, 1 once the column is fully up.
    fn stand_amount(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return 0.0;
        }
        if c.phase == CastPhase::Fade {
            return 1.0;
        }
        ease::out_cubic(saturate(c.impact_time / s.spin_up.max(0.01)))
    }

    /// 0 while it stands, 1 when it has roped out entirely.
    fn rope_amount(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / s.fade_time.max(0.05))
    }

    /// Metres the foot floats at. This is the whole of the dissipation: the column keeps its
    /// mouth where it was and lifts its base, so the skirt travels up the shaft.
    fn base_height(s: &Settings, c: &CastCtx) -> f32 {
        lerp(s.base_height, s.height * s.rope_lift, ease::in_quad(Self::rope_amount(s, c)))
    }

    /// A point on the circle of `radius` about the vortex's axis, at height `y`, on the bearing
    /// `angle`. Its two axes are the cast's own side and direction.
    fn ring_point(c: &CastCtx, centre: Vec3, radius: f32, y: f32, angle: f32) -> Vec3 {
        (centre + c.side * (angle.cos() * radius) + c.direction * (angle.sin() * radius)).with_y(y)
    }

    /// Every metre from the settings, into the four modules and the three particle systems. The
    /// tube goes first: every `radius_at` and `point_at` below reads what its sync worked out.
    /// `fade`: 1 while the funnel stands, falling as it ropes out.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let stand = Self::stand_amount(s, c);
        let rope = Self::rope_amount(s, c);
        let base = Self::base_height(s, c);
        let centre = Self::centre_point(c);

        self.shimmer = s.light_shimmer;
        self.shimmer_speed = s.light_shimmer_speed;

        // 1. The column.
        let state = TubeState {
            origin: Some(Vec3::new(centre.x, base, centre.z)),
            // The mouth stays where it was put; only the foot climbs.
            target: Some(Vec3::new(centre.x, (base + 0.25).max(s.height), centre.z)),
            side: Some(c.side),
            progress: 1.0,
            fade: fade * stand,
            // Two collapses on one number: the touchdown thread on the way up and the rope on
            // the way out.
            width_fade: lerp(s.touch_taper, 1.0, stand) * lerp(1.0, s.rope_taper, ease::in_quad(rope)),
            seed: self.seed,
            time: c.age,
            ..default()
        };
        self.funnel.sync(fx, &tube_block!(s, funnel), &state);
        self.funnel.set_visible(fx, state.fade > 0.002);

        // 2. The ribbons, placed against the profile.
        let wall_top = s.ribbon_top.max(0.05);
        let foot_radius = self.funnel.radius_at(0.0);
        let a = self.funnel.point_at(0.0);
        let b = self.funnel.point_at(wall_top);
        self.paths
            .role(0)
            .spiral_in(a, b, foot_radius * s.ribbon_hug, self.funnel.radius_at(wall_top) * s.ribbon_hug, s.ribbon_turns, s.ribbon_spin, s.ribbon_curve, s.ribbon_phase, s.ribbon_wobble)
            .style(1.0, 1.0, s.ribbon_dim, 1.0)
            .ends(1.0, 1.0, 1.0, 1.0)
            .draw(2.0, 0.12, -1e4, 0.0)
            .set_count((clamp_count(s.wall_ribbons, MAX_WALL) * stand).round());

        // The intake crawls in from the aim circle to the foot. It is the one role that touches
        // the floor, so it gets the ground damping and a clamp.
        let floor = base + s.intake_floor;
        let a = Vec3::new(centre.x, floor + s.intake_lift.max(0.05), centre.z);
        let b = Vec3::new(centre.x, floor, centre.z);
        self.paths
            .role(1)
            .spiral_in(a, b, foot_radius.max(s.zone_radius), foot_radius, s.intake_turns, s.intake_spin, s.intake_curve, s.intake_phase, s.intake_wobble)
            .style(1.0, 1.0, s.intake_dim, s.intake_damp)
            .ends(1.0, 1.0, 1.0, 1.0)
            .draw(2.0, 0.2, floor, 0.0)
            // It belongs to the ground: drawn while the whorl gathers and retired as the foot
            // leaves the floor.
            .set_count((clamp_count(s.intake_arms, MAX_INTAKE) * (1.0 - ease::out_quad(rope))).round());

        let look = FilamentLook {
            width: s.ribbon_width,
            glow_width: s.ribbon_glow_width,
            glow_opacity: s.ribbon_glow_opacity,
            jitter: s.ribbon_jitter,
            jitter_scale: s.ribbon_jitter_scale,
            octaves: s.ribbon_octaves,
            jitter_falloff: s.ribbon_jitter_falloff,
            crawl: s.ribbon_crawl,
            pinch: s.ribbon_pinch,
            restrike: s.ribbon_restrike,
            flicker: s.ribbon_flicker,
            flicker_speed: s.ribbon_flicker_speed,
            strand_flash: s.ribbon_strand_flash,
            core_sharp: s.ribbon_core_sharp,
            glow_falloff: s.ribbon_glow_falloff,
            soft_fade: s.ribbon_soft_fade,
            opacity: s.ribbon_opacity,
            glow: s.ribbon_glow,
            color_core: s.color_ribbon_core,
            color_inner: s.color_ribbon_inner,
            color_outer: s.color_ribbon_outer,
            color_halo: s.color_ribbon_halo,
            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        };
        self.paths.sync(fx, &look, fade, self.seed);

        // 3. The flock, also placed against the profile.
        let ride = saturate(s.swarm_ride);
        let flock = SwarmParams {
            count: s.swarm_count,
            lead_mode: LeadPath::Orbit,
            // The cast's own clock times a rate.
            lead_s: c.age * s.swarm_rate,
            lead_rate: s.swarm_rate,
            orbit_turns: s.swarm_turns,
            orbit_radius: self.funnel.radius_at(ride) * s.swarm_hug,
            orbit_height: self.funnel.point_at(ride).y,
            end_height: 0.0,
            lattice_x: s.swarm_lattice_x,
            lattice_y: s.swarm_lattice_y,
            lattice_z: s.swarm_lattice_z,
            spacing_side: s.swarm_spacing_side,
            spacing_up: s.swarm_spacing_up,
            lag: s.swarm_lag,
            jitter: s.swarm_jitter,
            churn: s.swarm_churn,
            breathe: s.swarm_breathe,
            breathe_rate: s.swarm_breathe_rate,
            wander: s.swarm_wander,
            wander_scale: s.swarm_wander_scale,
            wander_speed: s.swarm_wander_speed,
            gather: s.swarm_gather,
            size: s.swarm_size,
            aspect: s.swarm_aspect,
            size_jitter: s.swarm_size_jitter,
            billboard: s.swarm_billboard,
            bank: s.swarm_bank,
            bank_max: s.swarm_bank_max,
            dihedral: s.swarm_dihedral,
            flap_rate: s.swarm_flap_rate,
            curl: s.swarm_curl,
            edge_stretch: s.swarm_edge_stretch,
            edge_gain: s.swarm_edge_gain,
            // Debris is picked up as the column stands and dropped as it lets go.
            reveal: stand * (1.0 - ease::in_quad(rope)),
            reveal_spread: s.swarm_reveal_spread,
            silhouette: Silhouette::Leaf,
            lit: s.swarm_lit,
            tint: s.swarm_tint,
            tint_jitter: s.swarm_tint_jitter,
            tint_along: s.swarm_tint_along,
            opacity: s.swarm_opacity * g.opacity * fade,
            glow: s.swarm_glow * g.glow,
            soft_fade: s.swarm_soft_fade,
            ..default()
        };
        self.swarm.set_basis(c.origin, c.direction, c.side, c.length);
        self.swarm.set_colors(s.color_swarm_a, s.color_swarm_b, s.color_swarm_c, Some(s.color_swarm_d));
        self.swarm.update(fx, c.age, &flock);

        // 4. The floor, the last reader of the same radius.
        let travelling = c.phase == CastPhase::Travel;
        self.scour.update(
            fx,
            &GroundParams {
                centre: Some(centre),
                yaw: self.yaw_roll * TAU,
                radius: foot_radius * s.scour_reach,
                height: s.scour_height,
                // The grooves are cut as the whorl arrives and weather out from the outside in
                // once the vortex has gone.
                grow: if travelling { ease::out_quad(c.u) } else { 1.0 },
                recede: ease::in_quad(rope) * 0.85,
                fade: 1.0,
                seed: self.seed,
                edge: s.scour_edge,
                ragged: s.scour_ragged,
                ragged_scale: s.scour_ragged_scale,
                warp: s.scour_warp,
                relief: s.scour_relief,
                normal_step: s.scour_normal_step,
                ambient: s.scour_ambient,
                wrap: s.scour_wrap,
                specular: s.scour_specular,
                gloss: s.scour_gloss,
                parallax: s.scour_parallax,
                depth: s.scour_depth,
                lift: s.scour_lift,
                sharp: s.scour_sharp,
                detail: s.scour_detail,
                swirl: s.scour_swirl,
                arms: s.scour_arms,
                speed: s.scour_spin,
                additive: s.scour_additive,
                emissive: s.scour_emissive,
                opacity: s.scour_opacity,
                depth_fade: s.scour_depth_fade,
                color_base: s.color_scour_base,
                color_edge: s.color_scour_edge,
                color_glow: s.color_scour_glow,
                color_deep: s.color_scour_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );

        // 5. The particle systems.
        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, if travelling { s.whorl_rise } else { s.dust_rise }, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;
        // The whorl is wound tighter and faster than the standing skirt.
        dust.u.swirl = if travelling { s.whorl_swirl } else { s.dust_swirl };
        dust.u.swirl_expand = s.dust_swirl_expand;

        let debris = fx.particles.sys(self.debris);
        debris.set_gradient(s.color_debris_a, s.color_debris_b, s.color_debris_c, Some(s.color_debris_d));
        debris.u.gravity = Vec3::new(0.0, s.debris_gravity, 0.0);
        debris.u.size_scale = s.debris_size * g.particle_size * 7.0;
        debris.u.life_scale = s.debris_lifetime * 0.5 * g.particle_lifetime;
        debris.u.speed_scale = g.particle_speed;
        debris.u.opacity = g.opacity;
        debris.u.swirl = s.debris_swirl;
        debris.u.swirl_expand = s.debris_swirl_expand;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_rise, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = s.grit_lifetime * 0.5 * g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;
        grit.u.stretch = s.grit_stretch;
        grit.u.turbulence = s.grit_turbulence * g.turbulence;
    }

    /// Dust, debris and grit, all three emitted onto the profile. `scale`: thinned while the
    /// column is still standing up.
    fn vortex_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let base = Self::base_height(s, c);
        let centre = Self::centre_point(c);
        let whorling = c.phase == CastPhase::Travel;
        let skirt = self.funnel.radius_at(0.0);

        // The skirt, or the whorl while travelling.
        let dust_rate = if whorling { s.whorl_rate } else { s.dust_rate };
        let mut dust_count = (self.dust_emitter.tick(dt, dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            // The anchor is the point on the axis the grain turns about; it starts out on the
            // skirt.
            let anchor = Vec3::new(centre.x, base + 0.05, centre.z);
            let batches = dust_count.min(RING_BATCHES);
            let per = dust_count.div_ceil(batches);
            while dust_count > 0 {
                // Whorling: the dust is still being gathered, so it comes off the whole disc.
                let r = if whorling { skirt * fx.rand_range(0.2, 1.15) } else { skirt * fx.rand_range(0.85, 1.15) };
                let y = base + fx.rand_range(0.02, 0.5);
                let position = Self::ring_point(c, centre, r, y, fx.rand_range(0.0, TAU));
                fx.emit(
                    self.dust,
                    per.min(dust_count),
                    Emit {
                        position,
                        radius: skirt * 0.12,
                        anchor: Some(anchor),
                        direction: Some(Vec3::Y),
                        speed: if whorling { s.dust_speed * 0.35 } else { s.dust_speed },
                        speed_variance: 0.6,
                        spread: 0.35,
                        size: 1.0,
                        size_variance: 0.5,
                        life: s.dust_lifetime,
                        life_variance: 0.4,
                        spin: 0.3,
                        ..default()
                    },
                );
                dust_count = dust_count.saturating_sub(per);
            }
        }

        if whorling {
            return;
        }

        // Chips torn off and carried up the wall, thrown from the wall at the height they were
        // picked up at.
        let debris_count = (self.debris_emitter.tick(dt, s.debris_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if debris_count > 0 {
            let u = saturate(fx.rand() * s.ribbon_top);
            let wall_radius = self.funnel.radius_at(u);
            let axis = self.funnel.point_at(u);
            let position = Self::ring_point(c, centre, wall_radius, axis.y, fx.rand_range(0.0, TAU));
            fx.emit(
                self.debris,
                debris_count,
                Emit { position, anchor: Some(axis), radius: wall_radius * 0.1, direction: Some(Vec3::Y), speed: s.debris_speed, speed_variance: 0.7, spread: 0.5, size: 1.0, size_variance: 0.7, life: s.debris_lifetime, life_variance: 0.5, spin: 9.0, ..default() },
            );
        }

        // Grit dragged in across the floor, from the aim circle.
        let mut grit_count = (self.grit_emitter.tick(dt, s.grit_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if grit_count > 0 {
            let batches = grit_count.min(RING_BATCHES);
            let per = grit_count.div_ceil(batches);
            while grit_count > 0 {
                let angle = fx.rand_range(0.0, TAU);
                let r = fx.rand_range(skirt, (skirt + 0.1).max(s.zone_radius));
                let y = s.intake_floor + fx.rand_range(0.0, 0.15);
                let position = Self::ring_point(c, centre, r, y, angle);
                // Inward and slightly across, which gives the intake its curl.
                let mut dir = (centre - position).with_y(0.35).normalize();
                dir += c.side * (-angle.sin() * 0.55);
                dir += c.direction * (angle.cos() * 0.55);
                fx.emit(
                    self.grit,
                    per.min(grit_count),
                    Emit { position, radius: 0.2, direction: Some(dir.normalize()), speed: s.grit_speed, speed_variance: 0.5, spread: 0.22, size: 1.0, size_variance: 0.6, life: s.grit_lifetime, life_variance: 0.45, spin: 0.0, ..default() },
                );
                grit_count = grit_count.saturating_sub(per);
            }
        }
    }
}

impl Ability for Cyclone {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Smooth along its length and detailed around it: the barrel needs facets or the
        // silhouette shows its sides up close.
        let funnel = Tube::new(fx, TubeOptions { path: TubePath::Funnel, prefix: "funnel".into(), nodes: 72, sides: 34, render_order: 10.0 });

        let paths = FilamentPaths::new(fx, FilamentOptions { samples: RIBBON_NODES, capacity: MAX_WALL + MAX_INTAKE, render_order: 12.0 });

        let swarm = Swarm::new(fx, SwarmOptions { capacity: SWARM_CAPACITY, silhouette: Silhouette::Leaf, additive: false, render_order: 13.0, name: Some("cyclone.swarm".into()) });

        let scour = GroundField::new(fx, GroundOptions { mode: GroundMode::Scour, additive: false, depth_test: true, name: Some("CycloneScour".into()), ..default() });

        let dust = fx.particles.get("cyclone.dust", ParticleOptions { capacity: 2400, shape: ParticleShape::Smoke, additive: false, curl: true, swirl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 0.7;
        u.end_size = 2.6;
        u.size_in = 0.14;
        u.fade_in = 0.18;
        u.fade_out = 0.42;

        let debris = fx.particles.get("cyclone.debris", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, swirl: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(debris).u;
        u.drag = 0.35;
        u.end_size = 0.9;
        u.fade_out = 0.7;

        let grit = fx.particles.get("cyclone.grit", ParticleOptions { capacity: 2000, shape: ParticleShape::Streak, additive: false, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 1.1;
        u.end_size = 0.4;
        u.size_in = 0.04;
        u.fade_in = 0.05;
        u.fade_out = 0.45;

        Cyclone {
            funnel,
            paths,
            swarm,
            scour,
            dust,
            debris,
            grit,
            dust_emitter: RateEmitter::default(),
            debris_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            seed: 0.0,
            yaw_roll: 0.0,
            shimmer: 0.0,
            shimmer_speed: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.paths.live_count() + self.swarm.count()
    }

    /// The funnel stands for `lifetime`, then ropes out over `fade_time`.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Dust breathes: one slow raised cosine, not a beat of two sines.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - self.shimmer * 0.5 * (1.0 - (c.age * self.shimmer_speed * TAU).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.debris_emitter.reset();
        self.grit_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.yaw_roll = fx.rand();

        self.swarm.roll(fx, Some(self.seed));
        self.scour.set_visible(fx, true);
        self.sync(s, c, fx, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        self.vortex_fx(s, c, fx, dt, 1.0);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let centre = Self::centre_point(c);
        let foot = self.funnel.radius_at(0.0);
        let pos = Vec3::new(centre.x, s.base_height + foot * 0.35, centre.z);

        // The ball of dust at touchdown, sized off the foot.
        fx.burst(
            BurstMode::Earth,
            pos,
            BurstOptions {
                radius: foot * 0.5,
                end_radius: s.touch_size * g.explosion_intensity,
                life: 0.9,
                intensity: s.touch_intensity,
                opacity: 0.65,
                fresnel: 1.4,
                displace: 0.7,
                squash: 0.55,
                color_a: Some(s.color_touch_a),
                color_b: Some(s.color_touch_b),
                color_c: Some(s.color_touch_c),
                ..default()
            },
        );

        // A hard slug of grit thrown off the ring the instant the foot bites.
        fx.emit(
            self.grit,
            (140.0 * g.particle_count).round() as usize,
            Emit { position: pos, radius: foot * 0.8, direction: Some(Vec3::Y), speed: s.grit_speed * 1.4, speed_variance: 0.8, spread: 1.0, size: 1.3, size_variance: 0.7, life: s.grit_lifetime * 1.6, life_variance: 0.5, spin: 0.0, ..default() },
        );

        fx.shake(s.touch_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_touch_flash, s.touch_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0..1 while it stands, then 1..2 while it ropes out. The column's own collapse
        // is in the width and the rising foot, so the fade only takes the last of the light out.
        let rope = if t <= 1.0 { 0.0 } else { saturate(t - 1.0) };
        self.sync(s, c, fx, 1.0 - ease::in_cubic(rope) * 0.9);

        // The light rides the column and climbs with the foot.
        c.position = self.funnel.point_at(saturate(s.light_ride));

        self.vortex_fx(s, c, fx, dt, Self::stand_amount(s, c) * (1.0 - rope * 0.7));
        fx.rumble(s.rumble * fx.g.camera_shake * (1.0 - rope), dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.paths.clear(fx);
        self.swarm.reset(fx);
        self.scour.set_visible(fx, false);
        self.funnel.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Cyclone>("cyclone");
}
