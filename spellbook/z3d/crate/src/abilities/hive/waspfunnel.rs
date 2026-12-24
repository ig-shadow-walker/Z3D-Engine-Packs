//! Wasp Funnel: a nest opens on the aimed circle and a funnel of wasps stands up out of it (the
//! reference's `WaspfunnelAbility`).
//!
//! Four beats: the mouth chews itself open in the floor while the cast is still going out, the
//! column stands up over `stand_time`, it holds and surges for `lifetime`, and then it sinks:
//! the mouth dropping and the column thinning while the carpet of crawlers swells.
//!
//! The surge is a density wave: each agent is pushed along the wave axis by a sine of its own
//! place on that axis, so bands of crowded wasps climb the funnel. The same wave is read here
//! twice more, for the pollen thrown from the mouth on each crest and for the light. Every radius
//! is asked of the funnel tube (`radius_at`): the barrel of agents, the crawlers' disc, the pit
//! and the pollen ring. The agents fill only the funnel's cylindrical section (`barrel_from` to
//! `barrel_to`); the two flares are the tube's haze, the pit and the pollen.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Waspfunnel as Settings};
use crate::tube_block;
use crate::vfx::colony::{ColonyShape, ColonySwarm, ColonySwarmParams};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::swarm::{LeadPath, Silhouette, SwarmOptions, SwarmParams};
use crate::vfx::tube::{Tube, TubeOptions, TubePath, TubeState};

/// The most agents: `wasps` and `crawlers` are held to these.
const MAX_WASPS: usize = 760;
const MAX_CRAWLERS: usize = 260;

// The colony's column and ball in its shape field's own units (they mirror `colony_shape_field`
// in the flock's shader): dividing by them makes `column_hug = 1` exactly the tube's radius.
const COLUMN_UNIT_RADIUS: f32 = 0.46;
const COLUMN_UNIT_HALF: f32 = 0.96;
const BALL_UNIT_RADIUS: f32 = 0.9;

/// How many bearings one frame's grit is split between: a nest is disturbed all round its mouth.
const GRIT_BATCHES: usize = 3;

pub struct Waspfunnel {
    /// The haze column, and the profile everything else reads.
    funnel: Tube,
    /// The colony in the barrel.
    colony: ColonySwarm,
    /// The carpet on the mouth.
    crawlers: ColonySwarm,
    /// The mouth itself.
    pit: GroundField,
    motes: ParticleId,
    grit: ParticleId,
    haze: ParticleId,
    mote_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    haze_emitter: RateEmitter,
    /// Dice, rolled every cast.
    seed: f32,
    yaw_roll: f32,
    /// Agents drawn last frame, both colonies.
    live: usize,
    /// 0 while travelling, then `t` out of `on_fade`: 0..1 hold, 1..2 collapse.
    beat: f32,
    /// Set on the frame the collapse begins.
    sank: bool,
    /// The light's factor this frame.
    shimmer: f32,
}

/// Seconds since the nest opened: zero while the cast is still going out.
fn since_arrival(c: &CastCtx) -> f32 {
    if c.phase == CastPhase::Travel { 0.0 } else { c.impact_time + c.fade_time }
}

/// 0..1: how far the column has stood up out of the mouth.
fn stand(s: &Settings, c: &CastCtx) -> f32 {
    ease::out_cubic(saturate(since_arrival(c) / s.stand_time.max(0.02)))
}

/// 0..1: how far the mouth has chewed itself open. Runs from the cast, not the arrival.
fn mouth_open(s: &Settings, c: &CastCtx) -> f32 {
    ease::out_cubic(saturate(c.age / s.pit_grow_time.max(0.02)))
}

/// The wave axis, as `ColonySwarm` works it out: world up leant towards the flattened cast
/// heading by `wave_along`.
fn surge_axis(s: &Settings, c: &CastCtx) -> Vec3 {
    let out = Vec3::Y.lerp(c.direction.with_y(0.0001), saturate(s.wave_along));
    if out.length_squared() < 1e-8 { Vec3::Y } else { out.normalize() }
}

/// The surge at a point, -1..1: the colony's wave phase, on the shaders' clock, so an emitter
/// and a light can fire on the crest the eye is watching.
fn surge_at(s: &Settings, c: &CastCtx, fx: &Fx, point: Vec3) -> f32 {
    let len = s.wave_length.max(0.05);
    let along = point.dot(surge_axis(s, c));
    ((TAU * (along - s.wave_speed * fx.time)) / len).sin()
}

/// Where the nest is: a far cast lands on its circle, so this is the target.
fn centre_point(c: &CastCtx) -> Vec3 {
    c.point_at(1.0)
}

impl Waspfunnel {
    /// 0..1: how far it has sunk back into the mouth. `beat` runs 1..2 through the collapse.
    fn sink(&self) -> f32 {
        ease::in_quad(saturate(self.beat - 1.0))
    }

    /// The four modules and the three particle systems from the settings. The tube goes first:
    /// every `radius_at` and `point_at` below reads what that sync worked out. `fade`: 1 while
    /// the funnel stands, down to 0 as it sinks.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let stand = stand(s, c);
        let sink = self.sink();
        let base = s.base_height;
        let centre = centre_point(c);

        // The haze column.
        let state = TubeState {
            origin: Some(Vec3::new(centre.x, base, centre.z)),
            // The mouth drops as the nest takes the colony back in: the column dies downward.
            target: Some(Vec3::new(centre.x, (base + 0.3).max(s.height * lerp(1.0, s.sink_drop, sink)), centre.z)),
            side: Some(c.side),
            progress: 1.0,
            fade: fade * stand,
            // Two collapses on one number: the thread the column stands up out of, and the
            // thread it sinks back to.
            width_fade: lerp(s.stand_taper, 1.0, stand) * lerp(1.0, s.sink_taper, sink),
            seed: self.seed,
            time: c.age,
            ..default()
        };
        self.funnel.sync(fx, &tube_block!(s, funnel), &state);
        self.funnel.set_visible(fx, state.fade > 0.002);

        // The colony, placed against the profile.
        let from = saturate(s.barrel_from.min(s.barrel_to));
        let to = (from + 1e-3).max(saturate(s.barrel_from.max(s.barrel_to)));
        let mid = (from + to) * 0.5;
        let barrel_bottom = self.funnel.point_at(from).y;
        let barrel_top = self.funnel.point_at(to).y;
        let barrel_mid = (barrel_bottom + barrel_top) * 0.5;
        let barrel_radius = self.funnel.radius_at(mid) * s.column_hug;

        let wasps = s.wasps.round().clamp(0.0, MAX_WASPS as f32) as usize;
        // Filled on its own clock and emptied as the column sinks, agent by agent against their
        // own dice. `reveal_time` isn't `stand_time`: the shape standing up and the funnel
        // filling with wasps are two beats.
        let appear = saturate(since_arrival(c) / s.reveal_time.max(0.02));
        let p = ColonySwarmParams {
            swarm: SwarmParams {
                count: wasps as f32,
                // The lead doesn't travel, it stands at the nest. The barrel's mid height goes
                // to the lead, not to `shape_up`, so the flock the agents fall back into as
                // `condense` drops is centred where the shape is.
                lead_mode: LeadPath::Point,
                lead_s: 0.0,
                lead_rate: 0.0,
                end_height: barrel_mid,

                lattice_x: s.lattice_x,
                lattice_y: s.lattice_y,
                lattice_z: s.lattice_z,
                spacing_side: s.spacing_side,
                spacing_up: s.spacing_up,
                lag: s.lag,
                jitter: s.jitter * g.randomness,
                churn: s.churn,
                breathe: s.breathe,
                breathe_rate: s.breathe_rate,
                wander: s.wander * g.turbulence,
                wander_scale: s.wander_scale * g.noise_frequency,
                wander_speed: s.wander_speed * g.noise_speed,
                gather: s.gather,

                size: s.size,
                aspect: s.aspect,
                size_jitter: s.size_jitter * g.randomness,
                billboard: s.billboard,
                bank: s.bank,
                bank_max: s.bank_max,
                dihedral: s.dihedral,
                flap_rate: s.flap_rate,
                curl: s.wing_curl,
                edge_stretch: s.edge_stretch,
                reveal: saturate(appear.min(1.0 - sink)),
                reveal_spread: s.reveal_spread,

                silhouette: Silhouette::Bird,
                sweep: s.sweep,
                edge_gain: s.edge_gain,
                lit: s.lit,
                tint: s.tint,
                tint_jitter: s.tint_jitter,
                tint_along: s.tint_along,
                opacity: s.opacity * g.opacity * fade,
                glow: s.glow * g.glow,
                soft_fade: s.soft_fade,
                ..default()
            },

            // The barrel. Both shapes are the column and the blend is 0: this spell doesn't
            // morph, it surges.
            shape_a: ColonyShape::Column,
            shape_b: ColonyShape::Column,
            shape_blend: 0.0,
            condense: saturate(s.condense) * stand,
            shape_width: barrel_radius / COLUMN_UNIT_RADIUS,
            shape_depth: barrel_radius / COLUMN_UNIT_RADIUS,
            shape_height: ((barrel_top - barrel_bottom) * 0.5).max(0.05) / COLUMN_UNIT_HALF,
            shape_forward: 0.0,
            shape_side: 0.0,
            shape_up: 0.0,
            shape_spin: s.shape_spin,
            shape_fill: s.shape_fill,
            shape_steps: s.shape_steps,
            shape_slack: s.shape_slack,
            shape_rough: s.shape_rough * g.randomness,

            // The density wave.
            wave_amp: s.wave_amp,
            wave_length: s.wave_length,
            wave_speed: s.wave_speed,
            wave_along: s.wave_along,

            cling: 0.0,
            floor_y: 0.0,
            crawl_height: 0.0,
            ..default()
        };

        self.colony.set_basis(c.origin, c.direction, c.side, c.length);
        self.colony.set_colors(s.color_wasp_a, s.color_wasp_b, s.color_wasp_c, Some(s.color_wasp_d));
        self.colony.update(fx, c.age, &p);

        // The carpet, also placed against the profile.
        let skirt = self.funnel.radius_at(0.0);
        let carpet_radius = skirt * s.crawl_reach;
        let crawlers = (s.crawlers * lerp(1.0, s.crawl_swell, sink)).round().clamp(0.0, MAX_CRAWLERS as f32) as usize;
        let q = ColonySwarmParams {
            swarm: SwarmParams {
                count: crawlers as f32,
                lead_mode: LeadPath::Point,
                lead_s: 0.0,
                lead_rate: 0.0,
                end_height: s.crawl_height,

                lattice_x: s.crawl_lattice_x,
                lattice_y: 1.0,
                lattice_z: s.crawl_lattice_z,
                spacing_side: s.crawl_spacing,
                spacing_up: s.crawl_spacing,
                lag: 0.0,
                jitter: s.crawl_jitter * g.randomness,
                churn: s.crawl_churn,
                breathe: 0.0,
                breathe_rate: s.breathe_rate,
                wander: s.wander * 0.5 * g.turbulence,
                wander_scale: s.wander_scale * g.noise_frequency,
                wander_speed: s.wander_speed * g.noise_speed,
                gather: s.gather,

                size: s.size * s.crawl_size,
                aspect: s.aspect,
                size_jitter: s.size_jitter * g.randomness,
                billboard: s.billboard,
                bank: s.bank,
                bank_max: s.bank_max,
                dihedral: s.dihedral,
                flap_rate: s.flap_rate,
                curl: s.wing_curl,
                edge_stretch: s.edge_stretch,
                // The carpet arrives with the mouth, not with the column: these are the wasps
                // that never left.
                reveal: mouth_open(s, c),
                reveal_spread: s.reveal_spread,

                silhouette: Silhouette::Bird,
                sweep: s.sweep,
                edge_gain: s.edge_gain,
                lit: s.lit,
                tint: s.tint,
                tint_jitter: s.tint_jitter,
                tint_along: s.tint_along,
                opacity: s.crawl_opacity * g.opacity * fade,
                glow: s.glow * g.glow,
                soft_fade: s.soft_fade,
                ..default()
            },

            // A ball squashed flat is a disc; `cling` then pins the agents to the floor.
            shape_a: ColonyShape::Ball,
            shape_b: ColonyShape::Ball,
            shape_blend: 0.0,
            condense: saturate(s.crawl_condense),
            shape_width: carpet_radius / BALL_UNIT_RADIUS,
            shape_depth: carpet_radius / BALL_UNIT_RADIUS,
            shape_height: s.crawl_thickness / BALL_UNIT_RADIUS,
            shape_forward: 0.0,
            shape_side: 0.0,
            shape_up: 0.0,
            shape_spin: s.crawl_churn * 0.3,
            shape_fill: 1.0,
            shape_steps: s.shape_steps,
            shape_slack: s.shape_slack,
            shape_rough: s.shape_rough * g.randomness,

            // The same wave runs through the carpet, and `cling` flattens it back onto the
            // floor: the crawlers bunch and thin in step with the column above them.
            wave_amp: s.wave_amp,
            wave_length: s.wave_length,
            wave_speed: s.wave_speed,
            wave_along: s.wave_along,

            cling: saturate(s.crawl_cling),
            floor_y: 0.0,
            crawl_height: s.crawl_height,
            ..default()
        };

        self.crawlers.set_basis(c.origin, c.direction, c.side, c.length);
        self.crawlers.set_colors(s.color_wasp_a, s.color_wasp_b, s.color_wasp_c, Some(s.color_wasp_d));
        self.crawlers.update(fx, c.age, &q);

        self.live = wasps + crawlers;

        // The mouth, the last reader of the same radius.
        let pit = GroundParams {
            centre: Some(centre),
            yaw: self.yaw_roll * TAU,
            height: s.pit_height,
            radius: (skirt * s.pit_reach).max(0.2),
            length: 1.0,
            grow: mouth_open(s, c),
            recede: 0.0,
            progress: 1.0,
            fade,
            seed: self.seed,

            edge: s.pit_edge,
            ragged: s.pit_ragged,
            ragged_scale: s.pit_ragged_scale * g.noise_frequency,
            warp: s.pit_warp * g.noise_strength,

            relief: s.pit_relief,
            normal_step: s.pit_normal_step,
            ambient: s.pit_ambient,
            wrap: s.pit_wrap,
            specular: s.pit_specular,
            gloss: s.pit_gloss,
            parallax: s.pit_parallax,

            cell: s.pit_cell,
            cell_jitter: s.pit_cell_jitter,
            seam: s.pit_seam,
            thickness: s.pit_lip_drop,
            lift: s.pit_spoil,
            depth: s.pit_depth,
            sharp: s.pit_sharp,
            detail: s.pit_detail,
            // A funnel reads none of these.
            swirl: 0.0,
            arms: 0.0,
            speed: 0.0,
            flow: 0.0,
            wind_angle: 0.0,

            additive: false,
            emissive: s.pit_emissive,
            opacity: s.pit_opacity,
            depth_fade: s.pit_depth_fade,
            color_base: s.color_pit_base,
            color_edge: s.color_pit_edge,
            color_glow: s.color_pit_glow,
            color_deep: s.color_pit_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.pit.update(fx, &pit);
        self.pit.set_visible(fx, fade > 0.001);

        self.sync_particles(s, fx);

        // The light carries the wingbeat and the surge: a shallow, fast, stepped flutter, and
        // brighter as a crest climbs past the height it sits at.
        let step = (c.age * s.light_flicker_speed.max(1.0)).floor() as f64;
        let noise = ((step * 127.1).sin() * 43_758.545_3).abs() % 1.0;
        let wing = 1.0 - saturate(s.light_flicker) * noise as f32;
        let ride = self.funnel.point_at(saturate(s.light_ride));
        self.shimmer = (wing * (1.0 + saturate(s.light_surge) * surge_at(s, c, fx, ride))).max(0.0);
    }

    /// The three particle systems' colours and scales, every frame.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.mote_glow * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = s.grit_lifetime * 0.5 * g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;
        grit.u.turbulence = 0.3 * g.turbulence;

        let haze = fx.particles.sys(self.haze);
        haze.set_gradient(s.color_haze_a, s.color_haze_b, s.color_haze_c, Some(s.color_haze_d));
        haze.u.gravity = Vec3::new(0.0, s.haze_rise, 0.0);
        haze.u.size_scale = s.haze_size * g.particle_size;
        haze.u.life_scale = s.haze_lifetime * 0.5 * g.particle_lifetime;
        haze.u.speed_scale = s.haze_speed * g.particle_speed;
        haze.u.opacity = s.haze_opacity * g.opacity;
        haze.u.turbulence = s.haze_turbulence * g.turbulence;
    }

    /// Everything the nest sheds while it is up. The pollen's rate follows the surge at the
    /// mouth, so a puff leaves the top each time a crest arrives there. `scale`: 0..1, thinned
    /// as the column sinks.
    fn nest_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let centre = centre_point(c);
        let mouth = self.funnel.point_at(1.0);
        let skirt = self.funnel.radius_at(0.0);
        let mouth_radius = self.funnel.radius_at(1.0);

        // 0 in the trough, 2 on the crest, and never under 0.
        let crest = (1.0 + saturate(s.surge_gain) * surge_at(s, c, fx, mouth)).max(0.0);

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale * crest, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            fx.emit(self.motes, mote_count, Emit { position: mouth, radius: mouth_radius, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.8, spread: 0.85, size: 0.08, size_variance: 0.7, life: s.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
        }

        let mut grit_count = (self.grit_emitter.tick(dt, s.grit_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if grit_count > 0 {
            // Round the mouth, not out of the middle of it.
            let batches = grit_count.min(GRIT_BATCHES);
            let per = grit_count.div_ceil(batches);
            while grit_count > 0 {
                let a = fx.rand() * TAU;
                // Between the skirt the funnel has and the circle the aim promised.
                let r = fx.rand_range(skirt, skirt.max(s.zone_radius));
                let position = Vec3::new(centre.x + a.cos() * r, 0.06, centre.z + a.sin() * r);
                fx.emit(self.grit, per.min(grit_count), Emit { position, radius: skirt * 0.25, direction: Some(Vec3::Y), speed: s.grit_speed, speed_variance: 0.85, spread: 0.95, size: 0.09, size_variance: 0.75, life: s.grit_lifetime, life_variance: 0.5, spin: s.grit_spin, ..default() });
                grit_count = grit_count.saturating_sub(per);
            }
        }

        let haze_count = (self.haze_emitter.tick(dt, s.haze_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if haze_count > 0 {
            fx.emit(self.haze, haze_count, Emit { position: Vec3::new(centre.x, 0.15, centre.z), radius: skirt.max(s.zone_radius) * 0.9, direction: Some(Vec3::Y), speed: s.haze_speed, speed_variance: 0.7, spread: 0.95, size: 0.9, size_variance: 0.5, life: s.haze_lifetime, life_variance: 0.4, spin: 0.3, ..default() });
        }
    }

    /// The one-shot as the mouth tears open and the column comes out of it.
    fn open_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let centre = centre_point(c);

        fx.burst(
            BurstMode::Earth,
            centre.with_y(s.base_height + self.funnel.radius_at(0.0) * 0.4),
            BurstOptions {
                radius: s.open_size * 0.25,
                end_radius: s.open_size * g.explosion_intensity,
                life: 0.6,
                intensity: s.open_intensity,
                opacity: 0.9,
                fresnel: 1.3,
                displace: 0.75,
                squash: 0.7,
                color_a: Some(s.color_open_a),
                color_b: Some(s.color_open_b),
                color_c: Some(s.color_open_c),
                ..default()
            },
        );

        fx.decal(DecalType::DustRing, centre, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.9, width: 0.07, intensity: 0.8, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), height: 0.02, ..default() });

        let grit = Emit { position: centre, radius: self.funnel.radius_at(0.0), direction: Some(Vec3::Y), speed: s.grit_speed * 2.2, speed_variance: 0.85, spread: 1.0, size: 0.12, size_variance: 0.8, life: s.grit_lifetime * 1.3, life_variance: 0.6, spin: s.grit_spin * 1.4, ..default() };
        fx.emit(self.grit, (s.open_grit * g.particle_count).round() as usize, grit.clone());
        fx.emit(self.motes, (s.open_motes * g.particle_count).round() as usize, Emit { speed: s.mote_speed * 2.6, spread: 0.9, size: 0.08, life: s.mote_lifetime, spin: 0.0, ..grit });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.1 * g.explosion_intensity;
    }

    /// The one-shot on the frame the column starts to sink.
    fn collapse_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let centre = centre_point(c);
        fx.emit(self.grit, (s.collapse_grit * g.particle_count).round() as usize, Emit { position: centre, radius: self.funnel.radius_at(0.0) * 1.2, direction: Some(Vec3::Y), speed: s.grit_speed * 1.4, speed_variance: 0.8, spread: 0.9, size: 0.1, size_variance: 0.8, life: s.grit_lifetime, life_variance: 0.5, spin: s.grit_spin, ..default() });
    }
}

impl Ability for Waspfunnel {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Smooth along its length, detailed round it: the barrel needs facets or its outline
        // shows its polygons when the camera comes near.
        let funnel = Tube::new(fx, TubeOptions { path: TubePath::Funnel, prefix: "funnel".into(), nodes: 64, sides: 30, render_order: 10.0 });

        // Not additive: wasps cover wasps, so a crest reads as thicker.
        let colony = ColonySwarm::new(fx, SwarmOptions { capacity: MAX_WASPS, silhouette: Silhouette::Bird, additive: false, render_order: 13.0, name: Some("waspfunnel.colony".into()) });
        let crawlers = ColonySwarm::new(fx, SwarmOptions { capacity: MAX_CRAWLERS, silhouette: Silhouette::Bird, additive: false, render_order: 12.0, name: Some("waspfunnel.crawlers".into()) });

        let pit = GroundField::new(fx, GroundOptions { mode: GroundMode::Funnel, additive: false, depth_test: true, name: Some("WaspNestMouth".into()), ..default() });

        // Pollen and wing-dust thrown out of the mouth: the one bright thing in the spell, and
        // it fires on the crest of the surge.
        let motes = fx.particles.get("waspfunnel.motes", ParticleOptions { capacity: 2200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.35, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.6;
        u.end_size = 0.2;
        u.size_in = 0.05;
        u.fade_in = 0.06;
        u.fade_out = 0.45;

        // Chips of chewed ground whipped off the skirt: lit, so it reads as matter.
        let grit = fx.particles.get("waspfunnel.grit", ParticleOptions { capacity: 1800, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 1.0;
        u.end_size = 0.6;
        u.size_in = 0.04;
        u.fade_in = 0.05;
        u.fade_out = 0.5;

        // Dry haze standing round the foot.
        let haze = fx.particles.get("waspfunnel.haze", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(haze).u;
        u.drag = 2.1;
        u.end_size = 2.6;
        u.size_in = 0.18;
        u.fade_in = 0.24;
        u.fade_out = 0.3;

        Waspfunnel {
            funnel,
            colony,
            crawlers,
            pit,
            motes,
            grit,
            haze,
            mote_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            haze_emitter: RateEmitter::default(),
            seed: 0.0,
            yaw_roll: 0.0,
            live: 0,
            beat: 0.0,
            sank: false,
            shimmer: 1.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        self.shimmer
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.grit_emitter.reset();
        self.haze_emitter.reset();

        self.beat = 0.0;
        self.sank = false;

        self.seed = fx.rand() * 100.0;
        self.yaw_roll = fx.rand();

        self.colony.roll(fx, Some(self.seed));
        self.crawlers.roll(fx, Some(self.seed + 41.7));
        self.pit.set_visible(fx, true);

        self.sync(s, c, fx, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.beat = 0.0;
        self.sync(s, c, fx, 1.0);

        // The light sits at the nest from the moment the cast leaves: what the player watches
        // is the circle, not the throw.
        c.position = self.funnel.point_at(saturate(s.light_ride));

        // Only the ground is doing anything while the cast is still out: the mouth is chewing
        // itself open and throwing grit, and there is no column yet.
        self.nest_fx(s, c, fx, dt, mouth_open(s, c) * 0.5);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.sync(s, c, fx, 1.0);
        self.open_fx(s, c, fx);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.beat = t;

        // 1 through the stand, easing to 0 through the collapse. Cubic, so the last of the
        // colony hangs on and then goes.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);

        if t > 1.0 && !self.sank {
            self.sank = true;
            self.collapse_fx(s, c, fx);
        }

        c.position = self.funnel.point_at(saturate(s.light_ride));
        self.nest_fx(s, c, fx, dt, fade * if t <= 1.0 { 1.0 } else { 0.4 });
        fx.rumble(s.rumble * fx.g.camera_shake * fade, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.beat = 0.0;
        self.sank = false;
        self.colony.reset(fx);
        self.crawlers.reset(fx);
        self.funnel.set_visible(fx, false);
        self.pit.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Waspfunnel>("waspfunnel");
}
