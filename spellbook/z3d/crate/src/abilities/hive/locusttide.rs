//! Locust Tide: a colony thrown down the aimed line that forms shapes as it travels (the
//! reference's `LocusttideAbility`).
//!
//! The colony boils out of the caster's hand as a loose cloud, closes into a fist, opens into a
//! wall broadside to the line, draws itself into a spear as it reaches the target, drives that
//! spear into the floor, and comes apart. Behind it the ground is stripped in a ragged swathe.
//!
//! The colony is a `ColonySwarm`: the two shapes' fields are blended (never the agents'
//! points), and each agent keeps its own place in the field. This file owns the schedule, in
//! fractions of the cast line (`fist_at`, `wall_at`, `spear_at`), so short and long casts both
//! show all three shapes. The size triple morphs on the same fraction as the field. The swathe
//! is a `GroundField` in rut mode whose contact strength comes from how far the bottom of the
//! current shape is off the floor: the wall scours it, the spear barely marks it.

use std::f32::consts::PI;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Locusttide as Settings, SpellbookSettings};
use crate::vfx::colony::{ColonyShape, ColonySwarm, ColonySwarmParams};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::swarm::{LeadPath, Silhouette, SwarmOptions, SwarmParams};

/// The most agents: `locusts` is held to it.
const MAX_LOCUSTS: usize = 640;

/// Contact samples the stripped track carries.
const TRACK_MARKS: usize = 16;

/// How many points along the mass one frame's chaff is split between: a tide sheds from its
/// whole width.
const CHAFF_BATCHES: usize = 3;

// The half-extents of the three silhouettes in the colony's shape field, in its own units: the
// shapes aren't unit cubes, and the ground bite has to know where the bottom of each really is.
// They mirror `colony_shape_field` in the flock's shader.
const FIST_UNIT_HALF: f32 = 0.64;
const FIST_UNIT_WIDE: f32 = 0.72;
const WALL_UNIT_HALF: f32 = 0.96;
const WALL_UNIT_WIDE: f32 = 0.98;
const SPEAR_UNIT_HALF: f32 = 0.21;
const SPEAR_UNIT_WIDE: f32 = 0.21;

pub struct Locusttide {
    colony: ColonySwarm,
    /// The stripped swathe.
    track: GroundField,
    chaff: ParticleId,
    dust: ParticleId,
    glints: ParticleId,
    chaff_emitter: RateEmitter,
    dust_emitter: RateEmitter,
    glint_emitter: RateEmitter,
    /// Rolled every cast.
    seed: f32,
    /// Agents drawn last frame.
    live: usize,
    /// The contact samples: the fraction of the cast each was taken at, its dice to the side
    /// and when it was posted. How hard the colony pressed there is worked out every frame.
    mark_u: [f32; TRACK_MARKS],
    mark_x: [f32; TRACK_MARKS],
    mark_time: [f32; TRACK_MARKS],
    mark_count: usize,
    /// The light's factor this frame.
    shimmer: f32,
}

/// Where the colony is along the line, 0..1: held at the target after it lands.
fn lead_u(c: &CastCtx) -> f32 {
    if c.phase == CastPhase::Travel { c.u } else { 1.0 }
}

/// Seconds since the spear landed: zero while it is still on its way.
fn since_arrival(c: &CastCtx) -> f32 {
    if c.phase == CastPhase::Travel { 0.0 } else { c.impact_time + c.fade_time }
}

/// Which two shapes the morph is between at `u` (0: fist to wall, 1: wall to spear), and how
/// far across it is. The schedule's fractions are nudged apart so a transition can't divide by
/// zero. The blend is raised to `morph_curve` (above 1 it holds each silhouette and crosses
/// late) and then smoothstepped, so it arrives at each end without a kink.
fn stage_at(s: &Settings, u: f32) -> (usize, f32) {
    let fist = saturate(s.fist_at);
    let wall = (fist + 1e-3).max(saturate(s.wall_at));
    let spear = (wall + 1e-3).max(saturate(s.spear_at));

    let (index, k) = if u <= wall { (0, saturate((u - fist) / (wall - fist))) } else { (1, saturate((u - wall) / (spear - wall))) };
    let k = k.powf(s.morph_curve.max(0.05));
    (index, k * k * (3.0 - 2.0 * k))
}

/// One measurement across whichever transition is live, from the three stages' values, so the
/// size triple and the field cross on the same fraction.
fn stage_value(s: &Settings, u: f32, fist: f32, wall: f32, spear: f32) -> f32 {
    let (index, blend) = stage_at(s, u);
    if index == 0 { lerp(fist, wall, blend) } else { lerp(wall, spear, blend) }
}

/// 0..1: how completely the shape has taken the flock over at `u`.
fn condense_at(s: &Settings, u: f32) -> f32 {
    let close = saturate(s.close_at);
    let fist = (close + 1e-3).max(saturate(s.fist_at));
    ease::out_cubic(saturate((u - close) / (fist - close))) * saturate(s.condense_max)
}

/// 0..1: how far the shape has let the colony go again.
fn disperse(s: &Settings, c: &CastCtx) -> f32 {
    let since = since_arrival(c) - s.hold_time;
    ease::out_cubic(saturate(since / s.disperse_time.max(0.02)))
}

/// The reveal wave, 0..1: up as the colony gathers at the hand, down as it scatters. The flock
/// compares it against each agent's own dice, so they appear and wink out one at a time.
fn reveal(s: &Settings, c: &CastCtx) -> f32 {
    let in_wave = saturate(c.age / s.reveal_time.max(0.02));
    let dying = since_arrival(c) - s.hold_time - s.vanish_delay;
    let out_wave = 1.0 - saturate(dying / s.vanish_time.max(0.02));
    in_wave.min(out_wave)
}

/// How high the shape's centre rides above the floor at `u`, in metres. (The flock measures
/// `shape_up` from the lead, which lofts over the middle of its throw: `sync` converts.)
fn shape_centre_y(s: &Settings, u: f32) -> f32 {
    stage_value(s, u, s.fist_up, s.wall_up, s.spear_up)
}

/// The lead's height at `u`, in metres: what the flock's shader works out for a line.
fn lead_height(s: &Settings, u: f32) -> f32 {
    let t = saturate(u);
    lerp(s.hand_height, s.end_height, t) + s.lead_rise * (PI * t).sin()
}

/// How hard the colony is pressing on the floor at `u`, 0..1: the shape's centre height less
/// its real half-height, weakened over `bite_reach` metres of clearance.
fn bite_at(s: &Settings, u: f32) -> f32 {
    let half = stage_value(s, u, s.fist_height * FIST_UNIT_HALF, s.wall_height * WALL_UNIT_HALF, s.spear_height * SPEAR_UNIT_HALF);
    let clearance = (shape_centre_y(s, u) - half).max(0.0);
    let contact = 1.0 - saturate(clearance / s.bite_reach.max(0.05));
    saturate(contact * condense_at(s, u) * s.bite_gain)
}

/// Half the mass's extent to the side at `u`, in metres: how far off the centre an emitter may
/// throw something and still be inside the colony.
fn mass_radius(s: &Settings, u: f32) -> f32 {
    stage_value(s, u, s.fist_width * FIST_UNIT_WIDE, s.wall_width * WALL_UNIT_WIDE, s.spear_width * SPEAR_UNIT_WIDE) + s.size
}

impl Locusttide {
    /// The colony, its swathe and its particle systems from the settings. `fade`: 1 while the
    /// colony is up, down to 0 as it blows out.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let travelling = c.phase == CastPhase::Travel;
        let u = lead_u(c);
        let disperse = disperse(s, c);
        // The shape's grip: what the schedule closed, less what the dispersal has let go of.
        let closed = condense_at(s, u) * (1.0 - disperse);

        self.live = s.locusts.round().clamp(0.0, MAX_LOCUSTS as f32) as usize;

        let (index, blend) = stage_at(s, u);
        let p = ColonySwarmParams {
            swarm: SwarmParams {
                // The lead.
                count: self.live as f32,
                lead_mode: LeadPath::Line,
                lead_s: u,
                // d(s)/dt, so the shader can rewind the lead for the lagged ranks.
                lead_rate: if travelling { (s.speed * g.speed) / c.length.max(0.1) } else { 0.0 },
                lead_rise: s.lead_rise,
                hand_forward: s.hand_forward,
                hand_side: s.hand_side,
                hand_height: s.hand_height,
                end_height: s.end_height,

                // The formation, opening out as the shape lets go.
                lattice_x: s.lattice_x,
                lattice_y: s.lattice_y,
                lattice_z: s.lattice_z,
                spacing_side: s.spacing_side * lerp(1.0, s.disperse_spacing, disperse),
                spacing_up: s.spacing_up * lerp(1.0, s.disperse_spacing, disperse),
                lag: s.lag * lerp(1.0, s.disperse_lag, disperse),
                jitter: s.jitter * g.randomness,
                churn: s.churn * lerp(1.0, s.disperse_churn, disperse),
                breathe: s.breathe,
                breathe_rate: s.breathe_rate,
                wander: s.wander * lerp(1.0, s.disperse_wander, disperse) * g.turbulence,
                wander_scale: s.wander_scale * g.noise_frequency,
                wander_speed: s.wander_speed * g.noise_speed,
                gather: s.gather,

                // One locust.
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
                reveal: reveal(s, c),
                reveal_spread: s.reveal_spread,

                // The silhouette and its colour.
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

            // Which two shapes, and how far across.
            shape_a: if index == 0 { ColonyShape::Fist } else { ColonyShape::Wall },
            shape_b: if index == 0 { ColonyShape::Wall } else { ColonyShape::Spear },
            shape_blend: blend,
            condense: closed,
            // The same fraction the fields are crossing on.
            shape_width: stage_value(s, u, s.fist_width, s.wall_width, s.spear_width),
            shape_height: stage_value(s, u, s.fist_height, s.wall_height, s.spear_height),
            shape_depth: stage_value(s, u, s.fist_depth, s.wall_depth, s.spear_depth),
            shape_forward: s.shape_forward,
            shape_side: s.shape_side,
            // Set against the floor, handed over in the lead's frame.
            shape_up: shape_centre_y(s, u) - lead_height(s, u),
            shape_spin: s.shape_spin,
            shape_fill: s.shape_fill,
            shape_steps: s.shape_steps,
            shape_slack: s.shape_slack,
            shape_rough: s.shape_rough * g.randomness,

            // The surge running down the mass.
            wave_amp: s.wave_amp,
            wave_length: s.wave_length,
            wave_speed: s.wave_speed,
            wave_along: s.wave_along,
            ..default()
        };

        self.colony.set_basis(c.origin, c.direction, c.side, c.length);
        self.colony.set_colors(s.color_locust_a, s.color_locust_b, s.color_locust_c, Some(s.color_locust_d));
        self.colony.update(fx, c.age, &p);

        self.sync_track(s, c, fx, fade);
        self.sync_particles(s, fx);

        // The light shimmers on the wingbeat: a shallow, fast, stepped flutter.
        let step = (c.age * s.light_flicker_speed.max(1.0)).floor() as f64;
        let noise = ((step * 127.1).sin() * 43_758.545_3).abs() % 1.0;
        self.shimmer = 1.0 - saturate(s.light_flicker) * noise as f32;
    }

    /// The stripped swathe. Every sample already in the floor is worked out again here: how
    /// hard the colony was pressing on it follows the schedule as it is now.
    fn sync_track(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.track.clear_marks();
        for i in 0..self.mark_count {
            let u = self.mark_u[i];
            self.track.mark(self.mark_x[i], u, self.mark_time[i], bite_at(s, u));
        }

        // The swathe holds at full strength and then weathers away, on its own clock: the
        // insects leave before the damage does.
        let since = since_arrival(c);
        let weather = 1.0 - ease::in_quad(saturate((since - s.rut_hold) / s.rut_fade_time.max(0.05)));

        let rut = GroundParams {
            centre: Some(c.origin),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.rut_height,
            // A rut reads `radius` only to size its quad; three half-widths across leaves room
            // for the spoil.
            radius: (s.rut_width * 3.0).max(0.2),
            length: c.length.max(0.5),
            progress: lead_u(c),
            grow: 1.0,
            recede: 0.0,
            fade: fade * weather,
            seed: self.seed,

            edge: s.rut_edge,
            ragged: s.rut_ragged,
            ragged_scale: s.rut_ragged_scale * g.noise_frequency,
            warp: s.rut_warp * g.noise_strength,

            relief: s.rut_relief,
            normal_step: s.rut_normal_step,
            ambient: s.rut_ambient,
            wrap: s.rut_wrap,
            specular: s.rut_specular,
            gloss: s.rut_gloss,
            parallax: s.rut_parallax,

            width: s.rut_width,
            depth: s.rut_depth,
            sharp: s.rut_sharp,
            cell: s.rut_cell,
            detail: s.rut_bite_depth,
            lift: s.rut_spoil,
            thickness: s.rut_spoil_width,
            seam: s.rut_sample_blend,
            // The swathe follows the cast line: no drift to the side.
            swirl: 0.0,
            speed: 1.0,
            flow: 0.0,
            wind_angle: 0.0,

            additive: false,
            emissive: s.rut_emissive,
            opacity: s.rut_opacity,
            depth_fade: s.rut_depth_fade,
            color_base: s.color_rut_base,
            color_edge: s.color_rut_edge,
            color_glow: s.color_rut_glow,
            color_deep: s.color_rut_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.track.update(fx, &rut);
        self.track.set_visible(fx, rut.fade > 0.001);
    }

    /// The three particle systems' colours and scales, every frame.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let chaff = fx.particles.sys(self.chaff);
        chaff.set_gradient(s.color_chaff_a, s.color_chaff_b, s.color_chaff_c, Some(s.color_chaff_d));
        chaff.u.gravity = Vec3::new(0.0, s.chaff_gravity, 0.0);
        chaff.u.size_scale = s.chaff_size * g.particle_size * 7.0;
        chaff.u.life_scale = s.chaff_lifetime * 0.5 * g.particle_lifetime;
        chaff.u.speed_scale = g.particle_speed;
        chaff.u.opacity = g.opacity;
        chaff.u.turbulence = 0.3 * g.turbulence;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        let glints = fx.particles.sys(self.glints);
        glints.set_gradient(s.color_glint_a, s.color_glint_b, s.color_glint_c, Some(s.color_glint_d));
        glints.u.gravity = Vec3::new(0.0, s.glint_rise, 0.0);
        glints.u.size_scale = s.glint_size * g.particle_size * 7.0;
        glints.u.life_scale = s.glint_lifetime * 0.5 * g.particle_lifetime;
        glints.u.speed_scale = g.particle_speed;
        glints.u.opacity = g.opacity;
        glints.u.glow = s.glint_glow * g.glow;
        glints.u.turbulence = s.glint_turbulence * g.turbulence;
    }

    /// The boil at the caster's hand as the colony comes out of it.
    fn release_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = self.colony.lead_point();

        fx.burst(
            BurstMode::Earth,
            position,
            BurstOptions {
                radius: s.muzzle_size * 0.25,
                end_radius: s.muzzle_size * g.explosion_intensity,
                life: 0.35,
                intensity: s.muzzle_intensity,
                opacity: 0.85,
                fresnel: 1.3,
                displace: 0.7,
                color_a: Some(s.color_muzzle_a),
                color_b: Some(s.color_muzzle_b),
                color_c: Some(s.color_muzzle_c),
                ..default()
            },
        );

        let direction = (c.direction * 0.7).with_y(0.4).normalize();
        fx.emit(self.glints, (s.cast_glints * g.particle_count).round() as usize, Emit { position, radius: mass_radius(s, 0.0) * 0.4, direction: Some(direction), speed: s.glint_speed * 2.2, speed_variance: 0.85, spread: 1.0, size: 0.1, size_variance: 0.7, life: s.glint_lifetime, life_variance: 0.6, spin: 0.0, ..default() });

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;
    }

    /// Everything the tide sheds while it is up. `scale`: 0..1, thinned once the colony is only
    /// holding.
    fn colony_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let u = lead_u(c);
        let radius = mass_radius(s, u);
        // The chaff and the dust are the ground answering, so they follow the bite, not the
        // colony: a spear flying overhead lifts nothing.
        let bite = bite_at(s, u);
        let centre = self.colony.shape_centre();
        let ground = c.point_at(u);

        let mut chaff_count = (self.chaff_emitter.tick(dt, s.chaff_rate * scale * bite, g) as f32 * g.particle_count).round() as usize;
        if chaff_count > 0 {
            let direction = (c.direction * 0.35).with_y(1.0).normalize();
            // Split along the swathe, not fired from one point.
            let batches = chaff_count.min(CHAFF_BATCHES);
            let per = chaff_count.div_ceil(batches);
            while chaff_count > 0 {
                let back = fx.rand_range(0.0, 0.1);
                let position = c.point_at(saturate(u - back)).with_y(0.05);
                fx.emit(self.chaff, per.min(chaff_count), Emit { position, radius: s.rut_width, direction: Some(direction), speed: s.chaff_speed, speed_variance: 0.8, spread: s.chaff_spread, size: 0.1, size_variance: 0.75, life: s.chaff_lifetime, life_variance: 0.5, spin: s.chaff_spin, ..default() });
                chaff_count = chaff_count.saturating_sub(per);
            }
        }

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * scale * bite, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            fx.emit(self.dust, dust_count, Emit { position: ground.with_y(0.12), radius: s.rut_width * 1.4, direction: Some(Vec3::Y), speed: s.dust_speed, speed_variance: 0.7, spread: 0.95, size: 0.9, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.3, ..default() });
        }

        // The glints come off the mass, at whatever height it is flying.
        let glint_count = (self.glint_emitter.tick(dt, s.glint_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if glint_count > 0 {
            fx.emit(self.glints, glint_count, Emit { position: centre, radius, direction: Some(Vec3::Y), speed: s.glint_speed, speed_variance: 0.9, spread: 1.0, size: 0.07, size_variance: 0.8, life: s.glint_lifetime, life_variance: 0.6, spin: 0.0, ..default() });
        }
    }

    /// Posts contact samples along the track as the front passes them: the fraction of the cast
    /// it was taken at, a roll to the side so the swathe isn't a ruled line, and the time.
    fn track_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let samples = (s.rut_samples.round() as usize).clamp(1, TRACK_MARKS);
        let u = lead_u(c);
        while self.mark_count < samples && u >= (self.mark_count + 1) as f32 / samples as f32 {
            let at = (self.mark_count + 1) as f32 / samples as f32;
            let x = fx.rand_range(-0.35, 0.35);
            self.mark_u[self.mark_count] = at;
            self.mark_x[self.mark_count] = x;
            self.mark_time[self.mark_count] = fx.time;
            self.track.mark(x, at, fx.time, bite_at(s, at));
            self.mark_count += 1;
        }
    }
}

impl Ability for Locusttide {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Not additive: chitin covers chitin, and a fist that gets darker where it is thick is
        // why the shape reads. A bird's silhouette with the aspect pulled in and the flap rate
        // pushed up is an insect.
        let colony = ColonySwarm::new(fx, SwarmOptions { capacity: MAX_LOCUSTS, silhouette: Silhouette::Bird, additive: false, render_order: 13.0, name: Some("locusttide.colony".into()) });
        let track = GroundField::new(fx, GroundOptions { mode: GroundMode::Rut, marks: TRACK_MARKS, additive: false, depth_test: true, name: Some("LocustTrack".into()), ..default() });

        // Shredded stubble kicked up under the mass: lit, so it reads as matter.
        let chaff = fx.particles.get("locusttide.chaff", ParticleOptions { capacity: 2400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chaff).u;
        u.drag = 0.9;
        u.end_size = 0.7;
        u.size_in = 0.04;
        u.fade_in = 0.05;
        u.fade_out = 0.55;

        // The dry ground haze the colony drags along with it.
        let dust = fx.particles.get("locusttide.dust", ParticleOptions { capacity: 1400, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.0;
        u.end_size = 2.8;
        u.size_in = 0.16;
        u.fade_in = 0.22;
        u.fade_out = 0.34;

        // Sunlight caught on a wing: tiny, short and the only bright thing in the spell.
        let glints = fx.particles.get("locusttide.glints", ParticleOptions { capacity: 2200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(glints).u;
        u.drag = 1.8;
        u.end_size = 0.15;
        u.size_in = 0.03;
        u.fade_in = 0.04;
        u.fade_out = 0.5;

        Locusttide {
            colony,
            track,
            chaff,
            dust,
            glints,
            chaff_emitter: RateEmitter::default(),
            dust_emitter: RateEmitter::default(),
            glint_emitter: RateEmitter::default(),
            seed: 0.0,
            live: 0,
            mark_u: [0.0; TRACK_MARKS],
            mark_x: [0.0; TRACK_MARKS],
            mark_time: [0.0; TRACK_MARKS],
            mark_count: 0,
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
        self.chaff_emitter.reset();
        self.dust_emitter.reset();
        self.glint_emitter.reset();

        self.mark_count = 0;
        self.track.clear_marks();
        self.track.set_visible(fx, true);

        self.seed = fx.rand() * 100.0;
        self.colony.roll(fx, Some(self.seed));

        self.sync(s, c, fx, 1.0);
        self.release_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);

        // The light rides the shape, not the floor under it.
        c.position = self.colony.shape_centre();

        self.colony_fx(s, c, fx, dt, 1.0);
        self.track_fx(s, c, fx);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = self.colony.shape_centre();
        let ground = c.point_at(1.0);

        // The dust the spear drives out of the floor.
        fx.burst(
            BurstMode::Earth,
            position,
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.7,
                intensity: s.burst_intensity,
                opacity: 0.9,
                fresnel: 1.3,
                displace: 0.8,
                squash: 0.85,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring of chaff blown out across the ground.
        fx.decal(DecalType::DustRing, ground, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.9, width: 0.07, intensity: 0.8, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), height: 0.02, ..default() });

        // And the stubble it throws up.
        let direction = (c.direction * 0.25).with_y(1.0).normalize();
        let chaff = Emit { position: ground, radius: s.rut_width * 1.6, direction: Some(direction), speed: s.chaff_speed * 2.4, speed_variance: 0.85, spread: 1.0, size: 0.13, size_variance: 0.8, life: s.chaff_lifetime * 1.4, life_variance: 0.6, spin: s.chaff_spin * 1.5, ..default() };
        fx.emit(self.chaff, (s.burst_chaff * g.particle_count).round() as usize, chaff.clone());
        fx.emit(self.glints, (s.burst_glints * g.particle_count).round() as usize, Emit { position, radius: mass_radius(s, 1.0), direction: Some(Vec3::Y), speed: s.glint_speed * 3.2, spread: 1.0, size: 0.09, life: s.glint_lifetime * 1.3, spin: 0.0, ..chaff });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.1 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // 1 through the hold, easing to 0 through the blow-out. Cubic, so the last of the colony
        // hangs on and then goes.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);

        c.position = self.colony.shape_centre();

        // Thinned as it dies, but never cut dead: a colony coming apart is still shedding.
        self.colony_fx(s, c, fx, dt, fade * if t <= 1.0 { 0.7 } else { 0.3 });
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.mark_count = 0;
        self.colony.reset(fx);
        self.track.clear_marks();
        self.track.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Locusttide>("locusttide");
}
