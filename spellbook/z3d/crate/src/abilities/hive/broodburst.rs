//! Broodburst: a clutch that swells, splits, and lets something out (the reference's
//! `BroodburstAbility`).
//!
//! Four beats: the clutch is carried out along the aimed line to the circle, trailing spore haze;
//! eggs accrete in place on a wave that runs from the middle of the circle outward, each one
//! inflating until the thing inside shows through the shell and the seam gives; as each egg
//! splits it lets its crawlers out, which pin to the floor, mill about the husks and close into a
//! ring that keeps widening; and in the fade the husks sink, the ring lets go and the crawlers
//! wink out in the order they arrived.
//!
//! Every egg has its own timer, and the timer is the shell: the growth field's birth value runs
//! 1 to 0 over the sum of the rise and the swell, and the egg material puts every beat of the
//! hatch on thresholds of that one number. The eggs are laid on a radial wave with a random
//! stagger each, so the middle is hatching while the rim is still swelling.
//!
//! The crawlers follow the floor: the colony's `cling` overwrites an agent's height at the very
//! end, so the lattice, the lag and the banking all still work but the swarm can't leave the
//! ground.
//!
//! The hatch ledger: an egg throws goo and shell fragments when it splits, and that moment is
//! worked out again every frame from the field's own timestamps, with no timer kept here.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::brood_egg::{brood_egg_shape, brood_egg_uniforms};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Broodburst as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::colony::{ColonyShape, ColonySwarm, ColonySwarmParams};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::growth_field::{GrowthEmerge, GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams, growth_params};
use crate::vfx::swarm::{LeadPath, Silhouette, SwarmOptions, SwarmParams};

/// The most eggs a cast: `eggs` is held to this.
const MAX_EGGS: usize = 72;
/// The most crawlers: `crawlers` is held to this.
const MAX_CRAWLERS: usize = 256;
/// Distinct shells. They differ in where their seam wanders and in nothing else.
const VARIANTS: usize = 3;
/// The reference's default egg: rings, sides, tear.
const EGG_SHAPE: [f32; 3] = [16.0, 12.0, 0.16];

/// A seam edge's bearing at height `v`, in radians. Both halves ask with the same arguments and
/// get the same answer, so the closed egg has no gap. The two edges wander independently
/// (`edge` 0 is the one at +π/2, 1 the one at −π/2), on two sines that don't line up, so the
/// tear reads as torn and not cut.
fn seam_bearing(v: f32, tear: f32, variant: usize, edge: usize) -> f32 {
    let k = variant as f32 * 3.77 + edge as f32 * 11.3;
    let w = (v * 9.1 + k).sin() * 0.62 + (v * 17.7 + k * 1.7).sin() * 0.38;
    (if edge == 0 { FRAC_PI_2 } else { -FRAC_PI_2 }) + tear * w
}

/// One egg on a growth field's unit shape: two separate half-shells that meet along a torn seam
/// (corners doubled along it), so the split can be a rigid motion; each half closed underneath
/// with a fan, so an opened husk has a bottom. `shape`: rings, sides, tear. A corner's own
/// numbers: (cos bearing, sin bearing, rim weight, which half).
fn egg_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let rings = shape[0].round().clamp(6.0, 28.0) as usize;
    let sides = shape[1].round().clamp(5.0, 24.0) as usize;
    let tear = shape[2].clamp(0.0, 0.6);

    let per_half = (rings + 1) * (sides + 1) + 1;
    let mut positions = Vec::with_capacity(per_half * 2);
    let mut extra = Vec::with_capacity(per_half * 2);
    let mut indices: Vec<u32> = Vec::with_capacity((rings * sides * 2 + sides) * 6);

    for h in 0..2 {
        let sign = if h == 0 { 1.0 } else { -1.0 };
        let base = positions.len() as u32;

        for j in 0..=rings {
            let v = j as f32 / rings as f32;
            // Sampled from 0.12, not 0: the base is a disc, an egg bedded into the ground.
            let profile = (PI * (0.12 + 0.88 * v)).sin().max(0.0).powf(0.7) * (1.0 - 0.28 * v);
            let r = 0.5 * profile;

            // This half's two seam edges. Half 0 runs from the −π/2 seam to the +π/2 one, half 1
            // the rest of the way round.
            let a0 = if h == 0 { seam_bearing(v, tear, variant, 1) } else { seam_bearing(v, tear, variant, 0) };
            let a1 = if h == 0 { seam_bearing(v, tear, variant, 0) } else { seam_bearing(v, tear, variant, 1) + TAU };

            for k in 0..=sides {
                let f = k as f32 / sides as f32;
                let bearing = a0 + (a1 - a0) * f;
                let (sin, cos) = bearing.sin_cos();
                positions.push(Vec3::new(cos * r, v, sin * r));
                // 1 on either seam edge, 0 in the middle of the half.
                extra.push([cos, sin, (f * 2.0 - 1.0).abs(), sign]);
            }
        }

        // The underside's centre.
        let cap_centre = positions.len() as u32;
        positions.push(Vec3::ZERO);
        extra.push([1.0, 0.0, 0.0, sign]);

        let stride = sides as u32 + 1;
        for j in 0..rings as u32 {
            for k in 0..sides as u32 {
                let n0 = base + j * stride + k;
                let n1 = n0 + 1;
                let n2 = n0 + stride;
                let n3 = n2 + 1;
                indices.extend_from_slice(&[n0, n2, n1, n1, n2, n3]);
            }
        }
        for k in 0..sides as u32 {
            indices.extend_from_slice(&[base + k, base + k + 1, cap_centre]);
        }
    }

    GrowthGeometry { positions, normals: None, extra: Some(extra), indices }
}

/// The egg's shape numbers, in the order `egg_geometry` reads them.
fn egg_shape(s: &Settings) -> [f32; 3] {
    [s.egg_rings, s.egg_sides, s.seam_tear]
}

/// The circle's radius, in metres.
fn radius(s: &Settings) -> f32 {
    s.zone_radius.max(0.05)
}

/// Seconds from an egg starting to rise to its shell being gone: the whole ramp the material
/// puts its thresholds on.
fn egg_ramp(s: &Settings) -> f32 {
    (s.rise_time + s.swell_time).max(0.05)
}

/// Seconds from an egg being laid to its seam giving.
fn first_split(s: &Settings) -> f32 {
    egg_ramp(s) * saturate(s.split_at)
}

fn impact_seconds(s: &Settings, g: &SpellbookSettings) -> f32 {
    ((s.lay_time + s.lay_stagger + egg_ramp(s) + s.crawl_time) * g.lifetime).max(0.2)
}

/// Seconds since the clutch arrived, running on through the fade.
fn clutch_age(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
    match c.phase {
        CastPhase::Loading | CastPhase::Travel => 0.0,
        CastPhase::Impact => c.impact_time,
        _ => impact_seconds(s, g) + c.fade_time,
    }
}

/// 0..1: how far out from the centre the laying wave has got.
fn lay_front(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
    ease::out_cubic(saturate(clutch_age(s, c, g) / s.lay_time.max(0.02)))
}

/// 0..1 across the crawl: it starts when the first seam gives.
fn crawl_beat(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
    let start = s.lay_time + first_split(s);
    saturate((clutch_age(s, c, g) - start) / s.crawl_time.max(0.05))
}

/// 0..1 across the fade.
fn scatter(s: &Settings, c: &CastCtx) -> f32 {
    if c.phase != CastPhase::Fade {
        return 0.0;
    }
    saturate(c.fade_time / s.scatter_time.max(0.05))
}

/// The middle of the circle, on the floor.
fn centre_point(c: &CastCtx) -> Vec3 {
    c.point_at(1.0).with_y(0.0)
}

fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
    (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
}

/// `crawl_shape` as the flock's silhouette.
fn crawl_silhouette(s: &Settings) -> Silhouette {
    match s.crawl_shape.round().clamp(0.0, 4.0) as u8 {
        1 => Silhouette::Leaf,
        2 => Silhouette::Card,
        3 => Silhouette::Droplet,
        4 => Silhouette::Mote,
        _ => Silhouette::Bird,
    }
}

pub struct Broodburst {
    /// The clutch.
    field: GrowthField,
    /// What comes out of it.
    crawlers: ColonySwarm,
    /// The wet patch it sits in.
    slick: GroundField,
    goo: ParticleId,
    chips: ParticleId,
    haze: ParticleId,
    goo_emitter: RateEmitter,
    haze_emitter: RateEmitter,
    seed: f32,
    /// The eggs whose seam has given, redone every frame.
    hatched: [bool; MAX_EGGS],
    hatched_count: usize,
    /// The light's pulse, kept for `light_shimmer`.
    light_pulse: f32,
    light_pulse_rate: f32,
}

impl Broodburst {
    /// The clutch's measurements from the settings.
    fn growth(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> GrowthParams {
        let r = radius(s);
        GrowthParams {
            layout: GrowthLayout::Zone,
            emerge: GrowthEmerge::Scale,
            centre: Some(centre_point(c)),
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: c.length,

            radius: r,
            inner_radius: r * saturate(s.inner_frac),
            radial_curve: s.radial_curve,
            radial_jitter: s.radial_jitter,
            angle_jitter: s.angle_jitter,

            height_near: s.egg_height,
            height: s.egg_height_rim,
            height_curve: s.height_curve,
            height_jitter: s.height_jitter,
            radius_near: s.egg_radius,
            radius2: s.egg_radius_rim,
            radius_curve: s.radius_curve,
            radius_jitter: s.radius_jitter,

            // Eggs sit; they don't lean.
            lean: 0.0,
            tilt: s.egg_tilt,
            twist: 1.0,

            rise_time: s.rise_time,
            rise_overshoot: s.rise_overshoot,
            settle: s.settle_time,
            spring_rate: s.spring_rate,
            emerge_sink: s.egg_sink,
            birth_scale: s.birth_scale,
            sink_depth: s.sink_depth,

            // The whole hatch: the material's ramp.
            birth_fade: egg_ramp(s),
            // Never: the hatch is the event here, not the breach.
            breach_at: 2.0,
            randomness: g.randomness,
            ..growth_params()
        }
    }

    /// The crawlers' flock from the settings. `scatter`: 0..1 across the fade.
    fn flock(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings, scatter: f32) -> ColonySwarmParams {
        let r = radius(s);
        let beat = crawl_beat(s, c, g);
        // The crawlers come out as the eggs open.
        let hatched = if self.field.count() > 0 { self.hatched_count as f32 / self.field.count() as f32 } else { 0.0 };
        let ring = r * (s.crawl_ring + s.crawl_ring_grow * beat);

        ColonySwarmParams {
            swarm: SwarmParams {
                count: (s.crawlers * g.particle_count).round().clamp(0.0, MAX_CRAWLERS as f32),

                // The lead circles the middle of the clutch.
                lead_mode: LeadPath::Orbit,
                lead_s: 0.0,
                lead_rate: s.crawl_lead_rate,
                orbit_radius: s.crawl_orbit_radius,
                orbit_height: 0.0,
                orbit_turns: s.crawl_orbit_turns,
                end_height: s.crawl_height,
                hand_forward: s.hand_forward,
                hand_side: s.hand_side,
                hand_height: s.hand_height,
                lead_rise: 0.0,

                lattice_x: s.crawl_lattice_x,
                lattice_y: s.crawl_lattice_y,
                lattice_z: s.crawl_lattice_z,
                spacing_side: s.crawl_spacing,
                spacing_up: s.crawl_spacing_up,
                lag: s.crawl_lag,
                jitter: s.crawl_jitter * g.randomness,
                churn: s.crawl_churn,
                breathe: s.crawl_breathe,
                breathe_rate: s.crawl_breathe_rate,
                wander: s.crawl_wander,
                wander_scale: s.crawl_wander_scale * g.noise_frequency,
                wander_speed: s.crawl_wander_speed * g.noise_speed,
                gather: s.crawl_gather,

                size: s.crawl_size,
                aspect: s.crawl_aspect,
                size_jitter: s.crawl_size_jitter * g.randomness,
                billboard: 0.0,
                bank: s.crawl_bank,
                bank_max: s.crawl_bank_max,
                dihedral: s.crawl_dihedral,
                flap_rate: s.crawl_scuttle,
                silhouette: crawl_silhouette(s),
                sweep: s.crawl_sweep,
                edge_gain: s.crawl_edge_gain,
                lit: s.crawl_lit,

                reveal: saturate(hatched * (1.0 - scatter) - scatter * 0.15),
                reveal_spread: s.crawl_reveal_spread,

                tint: s.crawl_tint,
                tint_jitter: s.crawl_tint_jitter * g.randomness,
                tint_along: s.crawl_tint_along,
                opacity: s.crawl_opacity * g.opacity,
                glow: s.crawl_glow * g.glow,
                soft_fade: s.crawl_soft_fade,
                ..default()
            },

            // A ring about the clutch that closes as the crawl goes on and keeps widening.
            shape_a: ColonyShape::Ring,
            shape_b: ColonyShape::Ring,
            shape_blend: 0.0,
            condense: s.crawl_condense * ease::out_quad(saturate(beat * 3.0)) * (1.0 - scatter),
            shape_width: ring,
            shape_depth: ring,
            shape_height: r * s.crawl_ring_thick,
            shape_forward: 0.0,
            shape_side: 0.0,
            shape_up: 0.0,
            shape_spin: s.crawl_spin,
            shape_fill: s.crawl_fill,
            shape_steps: s.crawl_steps.round().clamp(1.0, 4.0),
            shape_slack: s.crawl_slack,
            shape_rough: s.crawl_rough,

            wave_amp: 0.0,

            // Pinned to the floor.
            cling: 1.0,
            floor_y: 0.0,
            crawl_height: s.crawl_height,
            ..default()
        }
    }

    /// The wet patch from the settings.
    fn slick_params(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings, scatter: f32) -> GroundParams {
        GroundParams {
            centre: Some(centre_point(c)),
            radius: radius(s) * s.slick_radius,
            height: s.slick_height,
            seed: self.seed,
            // Spreads with the laying wave, dries back in the fade.
            grow: lay_front(s, c, g),
            recede: saturate(s.slick_dry) * scatter,
            fade: 1.0,

            edge: s.slick_edge,
            ragged: s.slick_ragged,
            ragged_scale: s.slick_ragged_scale,
            warp: s.slick_warp,
            relief: s.slick_relief,
            ambient: s.slick_ambient,
            specular: s.slick_specular,
            gloss: s.slick_gloss,
            cell: s.slick_cell,
            lift: s.slick_lift,
            depth: s.slick_depth,
            detail: s.slick_detail,
            sharp: s.slick_sharp,
            flow: s.slick_flow,
            speed: s.slick_speed,

            additive: false,
            emissive: s.slick_emissive * g.shader_intensity,
            opacity: s.slick_opacity,
            depth_fade: s.slick_depth_fade,
            color_base: s.color_slick_base,
            color_edge: s.color_slick_edge,
            color_glow: s.color_slick_glow,
            color_deep: s.color_slick_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        }
    }

    /// The three modules and the three particle systems from the settings. `fade`: 1 while the
    /// clutch stands, down to 0 as it dies.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let scatter = scatter(s, c);

        // The clutch.
        self.field.sync_geometry(&egg_shape(s));
        brood_egg_uniforms(s, &g, fade).set(fx.shapes.get_mut(self.field.shape()));
        let growth = self.growth(s, c, &g);
        // `scatter` is the retract: the husks sink back as the crawlers leave.
        self.field.update(fx, c.age, &growth, scatter);

        // The crawlers.
        let flock = self.flock(s, c, &g, scatter);
        self.crawlers.set_basis(c.origin, c.direction, c.side, c.length);
        self.crawlers.set_colors(s.color_crawl_a, s.color_crawl_b, s.color_crawl_c, Some(s.color_crawl_d));
        self.crawlers.update(fx, c.age, &flock);

        // The slick.
        let slick = self.slick_params(s, c, &g, scatter);
        self.slick.set_visible(fx, slick.grow > 0.0);
        self.slick.update(fx, &slick);

        let goo = fx.particles.sys(self.goo);
        goo.set_gradient(s.color_goo_a, s.color_goo_b, s.color_goo_c, Some(s.color_goo_d));
        goo.u.gravity = Vec3::new(0.0, s.goo_gravity, 0.0);
        goo.u.size_scale = s.goo_size * g.particle_size * 7.0;
        goo.u.life_scale = s.goo_lifetime * 0.5 * g.particle_lifetime;
        goo.u.speed_scale = g.particle_speed;
        goo.u.opacity = g.opacity;
        goo.u.glow = s.goo_glow * g.glow;

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = s.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = s.chip_lifetime * 0.5 * g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;

        let haze = fx.particles.sys(self.haze);
        haze.set_gradient(s.color_haze_a, s.color_haze_b, s.color_haze_c, Some(s.color_haze_d));
        haze.u.gravity = Vec3::new(0.0, s.haze_rise, 0.0);
        haze.u.size_scale = s.haze_size * g.particle_size;
        haze.u.life_scale = s.haze_lifetime * 0.5 * g.particle_lifetime;
        haze.u.speed_scale = s.haze_speed * g.particle_speed;
        haze.u.opacity = s.haze_opacity * g.opacity;
        haze.u.turbulence = 0.4 * g.turbulence;

        self.light_pulse = s.light_pulse;
        self.light_pulse_rate = s.light_pulse_rate;
    }

    /// Redoes the hatch ledger and fires the burst for every egg whose seam has just given. An
    /// egg is due once the cast's age passes its own eruption plus the split delay; dragging the
    /// split later un-hatches it, so it can go again.
    fn walk_hatches(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let growth = self.growth(s, c, &fx.g);
        let delay = egg_ramp(s) * saturate(s.split_at);
        let mut hatched = 0;
        for i in 0..self.field.count() {
            // Set off, and `delay` seconds into its ramp: the field answers -1 before that.
            let due = self.field.emergence_of(i, c.age - delay, &growth) > -1.0;
            if due {
                hatched += 1;
                if !self.hatched[i] {
                    self.hatched[i] = true;
                    self.hatch_fx(s, fx, &growth, i);
                }
            } else if self.hatched[i] {
                self.hatched[i] = false;
            }
        }
        self.hatched_count = hatched;
    }

    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = hand_point(s, c);

        fx.burst(
            BurstMode::Earth,
            hand,
            BurstOptions {
                radius: s.muzzle_size * 0.25,
                end_radius: s.muzzle_size * g.explosion_intensity,
                life: 0.4,
                intensity: s.muzzle_intensity,
                opacity: 0.6,
                fresnel: 1.3,
                displace: 0.5,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        let direction = (c.direction * 0.7).with_y(0.4).normalize();
        fx.emit(self.goo, (18.0 * g.particle_count).round() as usize, Emit { position: hand, radius: 0.16, direction: Some(direction), speed: s.goo_speed * 1.2, speed_variance: 0.8, spread: 0.85, size: 0.08, size_variance: 0.7, life: s.goo_lifetime * 0.7, life_variance: 0.5, spin: 0.0, ..default() });

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;
    }

    /// Spore haze off the clutch as it is carried out.
    fn carry_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let count = (self.haze_emitter.tick(dt, s.haze_rate * 0.5, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        fx.emit(self.haze, count, Emit { position: c.position.with_y(0.12), radius: 0.45, direction: Some(Vec3::Y), speed: s.haze_speed, speed_variance: 0.7, spread: 1.0, size: 0.55, size_variance: 0.5, life: s.haze_lifetime * 0.7, life_variance: 0.4, spin: 0.4, ..default() });
    }

    /// One egg giving: a gout of goo and a scatter of shell fragments, from where that egg is.
    fn hatch_fx(&mut self, s: &Settings, fx: &mut Fx, growth: &GrowthParams, index: usize) {
        let g = fx.g;
        let height = self.field.height_of(index, growth);
        let radius = self.field.radius_of(index, growth);
        let mut position = self.field.position_of(index, growth);
        position.y += height * 0.55;

        let goo = (s.goo_burst * g.particle_count).round() as usize;
        if goo > 0 {
            fx.emit(self.goo, goo, Emit { position, radius: radius * 0.6, direction: Some(Vec3::Y), speed: s.goo_speed, speed_variance: 0.85, spread: 0.8, size: 0.09, size_variance: 0.8, life: s.goo_lifetime, life_variance: 0.55, spin: 0.0, ..default() });
        }

        let chips = (s.chip_burst * g.particle_count).round() as usize;
        if chips > 0 {
            fx.emit(self.chips, chips, Emit { position, radius: radius * 0.9, direction: Some(Vec3::Y), speed: s.chip_speed, speed_variance: 0.9, spread: 1.0, size: 0.08, size_variance: 0.7, life: s.chip_lifetime, life_variance: 0.5, spin: s.chip_spin, ..default() });
        }
    }

    /// What the standing clutch sheds: goo dripping off an opened husk picked at random, and
    /// haze over the whole circle. `scale`: 0..1, thinned through the fade.
    fn clutch_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = self.field.count();
        if count == 0 {
            return;
        }
        let centre = centre_point(c);

        let goo = (self.goo_emitter.tick(dt, s.goo_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if goo > 0 {
            let index = (count - 1).min((fx.rand() * count as f32) as usize);
            // Only an opened egg drips.
            if self.hatched[index] {
                let growth = self.growth(s, c, &g);
                let mut position = self.field.position_of(index, &growth);
                position.y += self.field.height_of(index, &growth) * 0.4;
                fx.emit(self.goo, goo, Emit { position, radius: self.field.radius_of(index, &growth) * 0.8, direction: Some(Vec3::Y), speed: s.goo_speed * 0.35, speed_variance: 0.8, spread: 1.0, size: 0.07, size_variance: 0.7, life: s.goo_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
            }
        }

        let haze = (self.haze_emitter.tick(dt, s.haze_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if haze > 0 {
            let bearing = fx.rand() * TAU;
            let r = radius(s) * fx.rand().sqrt();
            let position = Vec3::new(centre.x + bearing.cos() * r, 0.14, centre.z + bearing.sin() * r);
            fx.emit(self.haze, haze, Emit { position, radius: radius(s) * 0.14, direction: Some(Vec3::Y), speed: s.haze_speed, speed_variance: 0.7, spread: 0.95, size: 0.65, size_variance: 0.5, life: s.haze_lifetime, life_variance: 0.4, spin: 0.35, ..default() });
        }
    }
}

impl Ability for Broodburst {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The reference's eggs take shadows and cast none. A field's shadows are one switch
        // here, so they are off: nothing was casting on the clutch but the eggs themselves.
        let field = GrowthField::new(fx, GrowthOptions { variants: VARIANTS, capacity: MAX_EGGS, render_order: 2.0, cast_shadow: false, receive_shadow: false, ..GrowthOptions::new(Box::new(egg_geometry), brood_egg_shape(), &EGG_SHAPE) });

        // Not additive: crawlers cover crawlers.
        let crawlers = ColonySwarm::new(fx, SwarmOptions { capacity: MAX_CRAWLERS, additive: false, render_order: 12.0, name: Some("broodburst.crawlers".into()), ..default() });

        let slick = GroundField::new(fx, GroundOptions { mode: GroundMode::Wet, additive: false, render_order: Some(6.0), name: Some("BroodSlick".into()), ..default() });

        // Goo: lit, so it reads as matter thrown out of an egg and not as sparks.
        let goo = fx.particles.get("broodburst.goo", ParticleOptions { capacity: 2000, shape: ParticleShape::Soft, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(goo).u;
        u.drag = 1.1;
        u.end_size = 0.35;
        u.size_in = 0.05;
        u.fade_in = 0.05;
        u.fade_out = 0.5;

        // Shell fragments.
        let chips = fx.particles.get("broodburst.chips", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.35;
        u.end_size = 0.6;
        u.fade_out = 0.6;

        // Spore haze.
        let haze = fx.particles.get("broodburst.haze", ParticleOptions { capacity: 1400, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(haze).u;
        u.drag = 2.0;
        u.end_size = 2.4;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.34;

        Broodburst {
            field,
            crawlers,
            slick,
            goo,
            chips,
            haze,
            goo_emitter: RateEmitter::default(),
            haze_emitter: RateEmitter::default(),
            seed: 0.0,
            hatched: [false; MAX_EGGS],
            hatched_count: 0,
            light_pulse: 0.0,
            light_pulse_rate: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.field.count() + self.crawlers.count()
    }

    /// The lay, its stagger, one whole egg ramp and the crawl.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        impact_seconds(s, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.scatter_time.max(0.2)
    }

    /// A slow, deep pulse: something breathing in there.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - saturate(self.light_pulse) * 0.5 * (1.0 - (c.age * self.light_pulse_rate).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.goo_emitter.reset();
        self.haze_emitter.reset();
        self.hatched = [false; MAX_EGGS];
        self.hatched_count = 0;

        self.seed = fx.rand() * 100.0;

        self.field.plant(fx, (s.eggs.round().max(0.0) as usize).min(MAX_EGGS), s.cluster_share);
        self.crawlers.roll(fx, Some(self.seed));

        self.sync(s, c, fx, 1.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        c.position.y = 0.3;
        self.carry_fx(s, c, fx, dt);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let centre = centre_point(c);
        let r = radius(s);
        let position = centre.with_y(s.egg_height * 0.4);

        fx.burst(
            BurstMode::Earth,
            position,
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.7,
                intensity: s.burst_intensity,
                opacity: 0.5,
                fresnel: 1.4,
                displace: 0.5,
                squash: 0.6,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        fx.decal(DecalType::Foam, centre, DecalOptions { radius: r * s.slick_decal_radius, life: s.slick_decal_life, intensity: s.slick_decal_intensity, color_a: Some(s.color_mat), color_b: Some(s.color_mat_edge), ..default() });
        fx.decal(DecalType::DustRing, centre, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.8, width: 0.05, intensity: 0.6, color_a: Some(s.color_mat_edge), color_b: Some(s.color_mat), ..default() });

        fx.emit(self.goo, (s.burst_goo * g.particle_count).round() as usize, Emit { position, radius: r * 0.4, direction: Some(Vec3::Y), speed: s.goo_speed * 1.6, speed_variance: 0.85, spread: 1.0, size: 0.09, size_variance: 0.8, life: s.goo_lifetime * 1.2, life_variance: 0.55, spin: 0.0, ..default() });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.8 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let g = fx.g;
        let scatter = scatter(s, c);

        // The laying wave runs outward from the middle of the circle. Through the fade the front
        // is past everything.
        let front = if t <= 1.0 { lay_front(s, c, &g) } else { 1.0 };
        self.field.trigger_radial(c.age, front, s.lay_stagger, false, front >= 0.999);

        let fade = 1.0 - ease::in_quad(scatter);
        self.walk_hatches(s, c, fx);
        self.sync(s, c, fx, fade);

        // The light rides the clutch and lifts a little once the crawlers are out.
        c.position = centre_point(c).with_y(lerp(s.egg_height * 0.6, s.light_height, crawl_beat(s, c, &g)));

        self.clutch_fx(s, c, fx, dt, if t <= 1.0 { 1.0 } else { 1.0 - scatter });
    }

    fn on_destroy(&mut self, s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.field.clear(fx);
        self.crawlers.reset(fx);
        self.slick.set_visible(fx, false);
        brood_egg_uniforms(s, &fx.g, 1.0).set(fx.shapes.get_mut(self.field.shape()));
        self.hatched = [false; MAX_EGGS];
        self.hatched_count = 0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Broodburst>("broodburst");
}
