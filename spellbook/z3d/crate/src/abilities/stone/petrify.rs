//! Petrify: a column of stone that gathers out of the air and then lets go (the reference's
//! `PetrifyAbility`). The gaze runs the aimed line; behind it grey plates appear on a shell
//! around the cast axis and converge inward until they lock against the column's surface. The
//! column stands. Then it crumbles from the caster's end forward: the plates shrink to nothing
//! while, in the same volume, a fall of sand takes over.
//!
//! The gathering is the placing, not the scaling: a plate's place is `axis(s) + radial(θ) · r`,
//! with `r` running from the shell down to the column's surface on that plate's own arrival
//! clock, a swirl about the axis on the way in, a roll about its own normal, a wander along the
//! axis while it is still out there, and a damped spring that carries it past the surface. The
//! sand's clock starts `sand_lead` seconds before the crumble, in the tail of the hold, so there
//! is no frame with neither.
//!
//! A plate's record holds dice and one timestamp: every metre, radian and second is worked out
//! from the settings each frame.

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::fx_uniforms;
use crate::hull_block;
use crate::math::{ease, hash11, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Petrify as Settings, SpellbookSettings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::growth_field::{GrowthField, GrowthGeometry, GrowthOptions, GrowthPlaced, growth_disrupt_uniforms};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

/// The most plates in one column.
const MAX_FACETS: usize = 264;
/// Distinct plate outlines.
const VARIANTS: usize = 3;

fx_uniforms! {
    pub struct PetrifyU {
        color_stone: Vec3,
        color_shade: Vec3,
        color_seam: Vec3,
        color_pale: Vec3,
        grain: f32,
        grain_scale: f32,
        seam_depth: f32,
        facet_sharp: f32,
        birth_pale: f32,
        emission: f32,
        stone_roughness: f32,
        opacity: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// One stone plate: an irregular prism with three rings and two caps, on a growth field's unit
/// shape (footprint within 0.5 of the axis on y = 0, the far face at y = 1). Its +y is its
/// normal, not its length: it lies flat against the column with +y pointing away from it. The
/// shoulder ring keeps it from being a plain frustum: broken stone is widest a little way off
/// the face it came from. `shape`: sides, taper, rough, shoulder.
fn facet_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let seed = 4.7 + variant as f32 * 19.3;
    let sides = (shape[0].round() as usize).clamp(4, 9);
    let taper = shape[1].clamp(0.05, 1.6);
    let rough = shape[2].clamp(0.0, 1.0);
    let shoulder = shape[3].clamp(0.05, 0.95);

    // One jittered set of bearings shared by all three rings, so the side faces stay planes.
    let angles: Vec<f32> = (0..sides)
        .map(|i| {
            let wobble = (hash11(seed * 3.13 + i as f32 * 7.7) - 0.5) * (TAU / sides as f32) * 0.6 * rough * 2.0;
            (i as f32 / sides as f32) * TAU + wobble
        })
        .collect();

    let ring_y = [0.0, shoulder, 1.0];
    let ring_r = [0.5 * lerp(0.78, 1.0, taper * 0.5), 0.5, 0.5 * taper];
    let rings: Vec<Vec<Vec3>> = (0..3)
        .map(|ring| {
            angles
                .iter()
                .enumerate()
                .map(|(i, angle)| {
                    let chip = 1.0 + (hash11(seed * 11.1 + ring as f32 * 13.7 + i as f32 * 3.9) - 0.5) * rough * 1.15;
                    let r = (ring_r[ring] * chip).max(0.004);
                    Vec3::new(angle.cos() * r, ring_y[ring], angle.sin() * r)
                })
                .collect()
        })
        .collect();

    let mut positions: Vec<Vec3> = Vec::with_capacity(sides * 18);
    for ring in 0..2 {
        let (lower, upper) = (&rings[ring], &rings[ring + 1]);
        for i in 0..sides {
            let j = (i + 1) % sides;
            positions.extend_from_slice(&[lower[i], lower[j], upper[i], lower[j], upper[j], upper[i]]);
        }
    }

    // Both caps are fans off their own centre. The outer one is off the axis, so the face that
    // catches the light is never quite flat.
    let inner = Vec3::ZERO;
    let outer = Vec3::new((hash11(seed * 17.3) - 0.5) * 0.12 * rough, 1.0, (hash11(seed * 19.7) - 0.5) * 0.12 * rough);
    let (base, top) = (&rings[0], &rings[2]);
    for i in 0..sides {
        let j = (i + 1) % sides;
        positions.extend_from_slice(&[inner, base[j], base[i], top[i], top[j], outer]);
    }
    GrowthGeometry::from_triangles(positions)
}

/// The stone (the reference's `createPetrifyMaterial`).
fn petrify_shape() -> ShapeDesc {
    let mut desc = shape_desc::<PetrifyU>("Petrify plates", Mesh::from(Triangle3d::default()), "abilities/stone/petrify.wesl", include_str!("petrify.wesl"), FxBlend::Blend, true);
    desc.double_sided = false;
    desc.depth_write = true;
    desc
}

fn shape_numbers(s: &Settings) -> [f32; 4] {
    [s.facet_sides, s.facet_taper, s.facet_rough, s.facet_shoulder]
}

/// One plate: dice and one timestamp.
#[derive(Clone, Copy)]
struct Facet {
    /// 0..1 down the cast line.
    along: f32,
    /// 0..1 of a turn about the cast axis.
    angle: f32,
    /// 0..1 of a turn about the plate's own normal.
    roll: f32,
    /// -1..1: how far out it starts.
    shell_roll: f32,
    /// -1..1: its wander along the axis while it is still out there.
    drift_roll: f32,
    /// -1..1.
    size_roll: f32,
    /// ±1: which way round the axis it comes in.
    swirl_sign: f32,
    /// 0..1 of `accrete_stagger`.
    stagger: f32,
    /// The age it was released at, or -1.
    accrete_at: f32,
    /// Its arrival puff has gone.
    landed: bool,
}

impl Default for Facet {
    fn default() -> Self {
        Facet { along: 0.0, angle: 0.0, roll: 0.0, shell_roll: 0.0, drift_roll: 0.0, size_roll: 0.0, swirl_sign: 1.0, stagger: 0.0, accrete_at: -1.0, landed: false }
    }
}

pub struct Petrify {
    field: GrowthField,
    /// The sand that replaces the column.
    sand: VolumeHull,
    dust: ParticleId,
    grit: ParticleId,
    grains: ParticleId,
    dust_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    grain_emitter: RateEmitter,
    records: Vec<Facet>,
    active: usize,
    /// Metres of crumble front already paid out in ground marks.
    dune_distance: f32,
    /// The emission being filled in: what one emission leaves, the next starts from (the
    /// reference's one scratch object).
    emit: Emit,
}

impl Petrify {
    /// Metres of column between the caster and the target.
    fn span(s: &Settings, c: &CastCtx) -> f32 {
        (c.length - s.axis_forward).max(0.2)
    }

    /// A point on the column's axis at `t` along it, 0..1. The sag is a half-sine: nothing at
    /// both ends.
    fn axis_point(s: &Settings, c: &CastCtx, t: f32) -> Vec3 {
        let t = saturate(t);
        let mut out = c.origin + c.direction * (s.axis_forward + t * Self::span(s, c));
        out.y = lerp(s.axis_height, s.end_height, t) - s.axis_sag * (t * PI).sin();
        out
    }

    /// The column's surface radius at `t`, metres.
    fn surface_radius(s: &Settings, t: f32) -> f32 {
        lerp(s.column_radius_near, s.column_radius, saturate(t).powf(s.column_curve.max(0.05)))
    }

    /// How far one plate is through its arrival: 0 to 1 with a damped overshoot past 1, negative
    /// while it hasn't been released.
    fn arrival(s: &Settings, c: &CastCtx, record: &Facet) -> f32 {
        if record.accrete_at < 0.0 {
            return -1.0;
        }
        let elapsed = c.age - record.accrete_at;
        if elapsed < 0.0 {
            return -1.0;
        }
        let time = s.accrete_time.max(0.02);
        if elapsed <= time {
            return ease::out_quint(saturate(elapsed / time));
        }
        // Past the surface and back: the knock of a plate hitting something.
        let after = elapsed - time;
        let spring = (after * s.spring_rate).sin() * (-after / s.settle.max(0.05)).exp();
        1.0 + s.overshoot * spring
    }

    /// How far one plate is through its own collapse, 0..1. The front runs the line:
    /// `crumble_stagger` is the share of the crumble spent travelling, `crumble_span` how long
    /// one plate takes once its turn comes, both as shares of `crumble_time`.
    fn crumble_of(s: &Settings, c: &CastCtx, record: &Facet) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        let k = saturate(c.fade_time / s.crumble_time.max(0.05));
        let stagger = saturate(s.crumble_stagger);
        let span = s.crumble_span.max(0.05);
        saturate((k * (1.0 + stagger) - record.along * stagger) / span)
    }

    /// Where the crumble front has reached, 0..1 along the line.
    fn crumble_front(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        let k = saturate(c.fade_time / s.crumble_time.max(0.05));
        let stagger = saturate(s.crumble_stagger);
        if stagger > 1e-3 { saturate((k * (1.0 + stagger)) / stagger) } else { k }
    }

    /// Seconds the sand has been falling for: `sand_lead` seconds ahead of the crumble, out of
    /// the tail of the hold.
    fn sand_age(&self, s: &Settings, c: &CastCtx, fx: &Fx) -> f32 {
        match c.phase {
            CastPhase::Fade => s.sand_lead + c.fade_time,
            CastPhase::Impact => (s.sand_lead - (self.impact_duration(s, fx.g) - c.impact_time)).max(0.0),
            _ => 0.0,
        }
    }

    /// Releases every plate the gaze has reached. `limit`: 0..1.
    fn trigger_up_to(&mut self, s: &Settings, c: &CastCtx, limit: f32) {
        for record in &mut self.records[..self.active] {
            if record.accrete_at >= 0.0 || record.along > limit {
                continue;
            }
            record.accrete_at = c.age + record.stagger * s.accrete_stagger;
        }
    }

    /// Places every plate from the settings, and the sand.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;

        self.field.sync_geometry(&shape_numbers(s));
        let (disrupt_region, disrupt_power, disrupt_shard) = growth_disrupt_uniforms(fx);
        PetrifyU {
            color_stone: s.color_stone,
            color_shade: s.color_shade,
            color_seam: s.color_seam,
            color_pale: s.color_pale,
            grain: s.grain * g.shader_intensity,
            grain_scale: s.grain_scale * g.noise_frequency,
            seam_depth: s.seam_depth,
            facet_sharp: s.facet_sharp,
            birth_pale: s.birth_pale,
            emission: s.emission * g.glow,
            stone_roughness: s.stone_roughness,
            opacity: s.opacity * g.opacity,
            disrupt_region,
            disrupt_power,
            disrupt_shard,
        }
        .set(fx.shapes.get_mut(self.field.shape()));
        self.sync_particles(s, fx);

        let birth_fade = s.birth_fade.max(0.02);
        let jitter = g.randomness;
        let mut placed: Vec<GrowthPlaced> = Vec::with_capacity(self.active);

        for i in 0..self.active {
            let record = self.records[i];
            let arrival = Self::arrival(s, c, &record);
            // Not released yet: not drawn.
            if arrival < 0.0 {
                continue;
            }

            let lock = arrival.clamp(0.0, 1.3);
            let crumble = Self::crumble_of(s, c, &record);
            let t = record.along;

            // Where it is: a point on the shell, sliding onto the surface.
            let shell = s.shell_radius * (1.0 + record.shell_roll * s.shell_jitter * jitter);
            let radius = lerp(shell, Self::surface_radius(s, t), lock);
            let theta = record.angle * TAU + s.swirl * (1.0 - lock) * record.swirl_sign;
            let radial = c.side * theta.cos() + Vec3::Y * theta.sin();

            let mut position = Self::axis_point(s, c, t) + radial * radius + c.direction * (s.shell_drift * record.drift_roll * (1.0 - lock) * jitter);
            // It falls as it goes to pieces.
            if crumble > 0.0 {
                position.y -= s.crumble_drop * crumble * crumble;
            }

            // The arrival puff, once, as it touches the column.
            if !record.landed && arrival > 0.82 {
                self.records[i].landed = true;
                self.land_fx(s, fx, position, radial);
            }

            // Which way it faces: +y is the plate's normal.
            let rotation = Quat::from_rotation_arc(Vec3::Y, radial) * Quat::from_axis_angle(Vec3::Y, record.roll * TAU + s.tumble * (1.0 - lock) * record.swirl_sign + s.crumble_spin * crumble);

            // How big.
            let plate = lerp(s.facet_size_near, s.facet_size, t) * (1.0 + record.size_roll * s.facet_size_jitter * jitter);
            let grow = arrival.min(1.0) * (1.0 - crumble);
            let scale = Vec3::new(plate, (plate * s.facet_thickness).max(0.004), plate) * grow.max(0.0001);

            placed.push(GrowthPlaced { index: i, position, rotation, scale, birth: saturate(1.0 - (c.age - record.accrete_at) / birth_fade) });
        }
        self.field.place(fx, &placed);

        self.sync_sand(s, c, fx);
        if dt > 0.0 {
            self.grain_fx(s, c, fx, dt);
        }
    }

    /// Places, sizes and thins the sand. The box is the column's footprint taken down to the
    /// floor: half-width from the column radius, height from the axis plus a plate's worth of
    /// headroom, half-length from the span.
    fn sync_sand(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let age = self.sand_age(s, c, fx);

        let mut fade = ease::out_quad(saturate(age / s.sand_onset.max(0.05)));
        if c.phase == CastPhase::Fade {
            fade *= 1.0 - ease::in_quad(saturate((c.fade_time - s.crumble_time) / s.sand_tail.max(0.05)));
        }
        fade = saturate(fade * s.sand_dust);

        let span = Self::span(s, c);
        // The box stands on the floor: the anchor is under the middle of the axis.
        let centre = Self::axis_point(s, c, 0.5).with_y(0.0);
        let half = s.column_radius.max(s.column_radius_near) * s.sand_girth;
        let top = s.axis_height.max(s.end_height) + s.column_radius + s.sand_head;

        self.sand.place(centre, Some(c.direction)).set_size(half, top, span * 0.5).set_fade(fx, fade).sync(fx, &hull_block!(s, sand));
    }

    fn sync_particles(&self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = 0.3 * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;

        let grains = fx.particles.sys(self.grains);
        grains.set_gradient(s.color_grain_a, s.color_grain_b, s.color_grain_c, Some(s.color_grain_d));
        grains.u.gravity = Vec3::new(0.0, s.grain_gravity, 0.0);
        grains.u.size_scale = s.grain_size * g.particle_size * 7.0;
        grains.u.life_scale = s.grain_lifetime * 0.5 * g.particle_lifetime;
        grains.u.speed_scale = g.particle_speed;
        grains.u.opacity = s.grain_opacity * g.opacity;
        grains.u.stretch = s.grain_stretch;
    }

    /// A few chips as a plate knocks into the column. Only some plates throw anything: two
    /// hundred puffs at once would bury the column.
    fn land_fx(&mut self, s: &Settings, fx: &mut Fx, position: Vec3, radial: Vec3) {
        if fx.rand() > 0.35 {
            return;
        }
        let e = &mut self.emit;
        e.position = position;
        e.radius = s.column_radius * 0.5;
        e.direction = Some(radial);
        e.speed = s.grit_speed;
        e.speed_variance = 0.8;
        e.spread = 0.9;
        e.inherit = None;
        e.anchor = None;
        e.size = 0.08;
        e.size_variance = 0.7;
        e.life = s.grit_lifetime;
        e.life_variance = 0.5;
        e.spin = 6.0;
        e.tint = None;
        fx.emit(self.grit, (3.0 * fx.g.particle_count).round() as usize, *e);
    }

    /// The haze the gathering sheds, along whatever part of the column exists.
    fn dust_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, reach: f32) {
        let count = (self.dust_emitter.tick(dt, s.dust_rate, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let t = fx.rand() * reach.max(0.02);
        let e = &mut self.emit;
        e.position = Self::axis_point(s, c, t);
        e.radius = s.shell_radius * 0.4;
        e.direction = Some(Vec3::Y);
        e.speed = s.dust_speed;
        e.speed_variance = 0.7;
        e.spread = 1.0;
        e.inherit = None;
        e.anchor = None;
        e.size = 0.7;
        e.size_variance = 0.5;
        e.life = s.dust_lifetime;
        e.life_variance = 0.4;
        e.spin = 0.3;
        e.tint = None;
        fx.emit(self.dust, count, *e);
    }

    /// The grains, and the dust rings where they land: both off the crumble front, so the fall
    /// travels the line as the collapse does.
    fn grain_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        if c.phase != CastPhase::Fade {
            return;
        }
        let front = Self::crumble_front(s, c);
        if front <= 0.0 {
            return;
        }
        let g = fx.g;

        let count = (self.grain_emitter.tick(dt, s.grain_rate, g) as f32 * g.particle_count).round() as usize;
        if count > 0 {
            let t = fx.rand() * front;
            let e = &mut self.emit;
            e.position = Self::axis_point(s, c, t);
            e.radius = Self::surface_radius(s, t) * 1.1;
            e.direction = Some(Vec3::NEG_Y);
            e.speed = s.grain_speed;
            e.speed_variance = 0.6;
            e.spread = 0.35;
            e.inherit = None;
            e.anchor = None;
            e.size = 0.1;
            e.size_variance = 0.6;
            e.life = s.grain_lifetime;
            e.life_variance = 0.4;
            e.spin = 0.0;
            e.tint = None;
            fx.emit(self.grains, count, *e);
        }

        // Lumps as well as grains: a column sheds lumps and then dissolves.
        let chips = (self.grit_emitter.tick(dt, s.grit_rate, g) as f32 * g.particle_count).round() as usize;
        if chips > 0 {
            let t = fx.rand() * front;
            let e = &mut self.emit;
            e.position = Self::axis_point(s, c, t);
            e.radius = Self::surface_radius(s, t);
            e.direction = Some(Vec3::NEG_Y);
            e.speed = s.grit_speed * 0.5;
            e.speed_variance = 0.7;
            e.spread = 0.5;
            e.inherit = None;
            e.anchor = None;
            e.size = 0.09;
            e.size_variance = 0.7;
            e.life = s.grit_lifetime;
            e.life_variance = 0.5;
            e.spin = 5.0;
            e.tint = None;
            fx.emit(self.grit, chips, *e);
        }

        // The dust rings the fall leaves on the floor.
        let step = 1.0 / s.dune_rate.max(0.05);
        let span = Self::span(s, c);
        let reached = front * span;
        while reached - self.dune_distance >= step {
            self.dune_distance += step;
            let mut pos = Self::axis_point(s, c, saturate(self.dune_distance / span)).with_y(0.0);
            pos.x += c.side.x * fx.rand_range(-0.5, 0.5) * s.column_radius;
            pos.z += c.side.z * fx.rand_range(-0.5, 0.5) * s.column_radius;
            let radius = s.dune_radius * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::DustRing, pos, DecalOptions { radius, life: s.dune_life, intensity: s.dune_intensity, color_a: Some(s.color_dune), color_b: Some(s.color_dune_edge), height: 0.014, ..default() });
        }
    }
}

impl Ability for Petrify {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // (The first shapes are the reference's defaults; `sync_geometry` remakes them from the
        // spell's settings.)
        let field = GrowthField::new(fx, GrowthOptions { variants: VARIANTS, capacity: MAX_FACETS, render_order: 2.0, cast_shadow: true, receive_shadow: true, ..GrowthOptions::new(Box::new(facet_geometry), petrify_shape(), &[6.0, 0.66, 0.44, 0.62]) });

        // A box, not a cylinder: the column lies along the floor and the sand doesn't, so the
        // grains fill the column's footprint taken straight down. Few steps: the hull is long
        // and fills much of the view.
        let sand = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Box, medium: Medium::Sand, max_steps: 32, render_order: 12.0, ..default() });

        // Rock dust hanging round the column: not additive, so it hides what's behind it.
        let dust = fx.particles.get("petrify.dust", ParticleOptions { capacity: 2200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.1;
        u.end_size = 3.0;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.32;

        // Chips flicked off as a plate knocks into the column.
        let grit = fx.particles.get("petrify.grit", ParticleOptions { capacity: 1600, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.3;
        u.end_size = 0.75;
        u.fade_out = 0.7;

        // The fall of sand, as grains: stretched along their speed just enough to read as falling.
        let grains = fx.particles.get("petrify.grains", ParticleOptions { capacity: 3000, shape: ParticleShape::Streak, additive: false, stretch: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(grains).u;
        u.drag = 0.9;
        u.end_size = 0.5;
        u.size_in = 0.04;
        u.fade_in = 0.06;
        u.fade_out = 0.45;

        Petrify {
            field,
            sand,
            dust,
            grit,
            grains,
            dust_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            grain_emitter: RateEmitter::default(),
            records: vec![Facet::default(); MAX_FACETS],
            active: 0,
            dune_distance: 0.0,
            emit: Emit::default(),
        }
    }

    fn instance_count(&self) -> usize {
        self.active
    }

    /// The column stands for `hold_time`, then the fade crumbles it.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.hold_time * g.lifetime).max(0.1)
    }

    /// The crumble, plus the tail the sand keeps falling for once every plate has gone.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.crumble_time + s.sand_tail).max(0.1)
    }

    /// Stone doesn't gutter or glint.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        1.0
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.grit_emitter.reset();
        self.grain_emitter.reset();
        self.dune_distance = 0.0;

        let wanted = (s.facet_count.round().max(1.0) as usize).min(MAX_FACETS);
        self.active = wanted;
        self.field.clear(fx);
        self.field.plant(fx, wanted, 0.0);

        for i in 0..wanted {
            let record = &mut self.records[i];
            record.accrete_at = -1.0;
            record.landed = false;
            // Spread evenly along the line with a jitter, so a sparse column still covers it.
            record.along = (i as f32 + fx.rand()) / wanted as f32;
            record.angle = fx.rand();
            record.roll = fx.rand();
            record.shell_roll = fx.rand_range(-1.0, 1.0);
            record.drift_roll = fx.rand_range(-1.0, 1.0);
            record.size_roll = fx.rand_range(-1.0, 1.0);
            record.swirl_sign = if fx.rand() < 0.5 { -1.0 } else { 1.0 };
            record.stagger = fx.rand();
        }
        for record in &mut self.records[wanted..] {
            record.accrete_at = -1.0;
        }

        self.sync(s, c, fx, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.trigger_up_to(s, c, c.u);
        self.sync(s, c, fx, dt);
        self.dust_fx(s, c, fx, dt, c.u);

        // The light rides the front, on the axis.
        c.position = Self::axis_point(s, c, c.u);

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // Everything still waiting goes now: the far end of the column closes.
        self.trigger_up_to(s, c, 1.0);

        fx.burst(
            BurstMode::Earth,
            Self::axis_point(s, c, 1.0),
            BurstOptions { radius: s.burst_size * 0.35, end_radius: s.burst_size * g.explosion_intensity, life: 0.9, intensity: s.burst_intensity, opacity: 0.7, fresnel: 0.9, displace: 0.5, squash: 0.85, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        // The floor under the far end takes the weight.
        let end = c.point_at(1.0);
        fx.decal(DecalType::Crack, end, DecalOptions { radius: s.crack_radius, life: s.crack_life, width: 0.5, intensity: s.crack_intensity, color_a: Some(s.color_crack), color_b: Some(s.color_crack_edge), ..default() });

        let e = &mut self.emit;
        e.position = end;
        e.radius = s.crack_radius * 0.6;
        e.direction = Some(Vec3::Y);
        e.speed = s.grit_speed * 1.8;
        e.speed_variance = 0.8;
        e.spread = 0.85;
        e.inherit = None;
        e.anchor = None;
        e.size = 0.11;
        e.size_variance = 0.7;
        e.life = s.grit_lifetime * 1.3;
        e.life_variance = 0.5;
        e.spin = 8.0;
        e.tint = None;
        fx.emit(self.grit, (s.burst_grit * g.particle_count).round() as usize, *e);

        fx.shake(s.lock_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.6 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.sync(s, c, fx, dt);

        // The light sits on the middle of the column while it stands, and follows the collapse
        // down the line once it lets go.
        c.position = if c.phase == CastPhase::Fade { Self::axis_point(s, c, Self::crumble_front(s, c)) } else { Self::axis_point(s, c, 0.5) };

        // The column keeps shedding while it stands.
        self.dust_fx(s, c, fx, dt, 1.0);

        if c.phase == CastPhase::Fade && t < 1.4 {
            fx.rumble(s.crumble_shake * fx.g.camera_shake * 0.3, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.active = 0;
        self.field.clear(fx);
        self.sand.set_fade(fx, 0.0);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Petrify>("petrify");
}
