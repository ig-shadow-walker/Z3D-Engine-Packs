//! Verdant Lash: a vine grows down the line, leafing as it goes, then snaps back and sheds (the
//! reference's `VinelashAbility`).
//!
//! It grows rather than flies: the stem is a Tube on the VINE path, where the front is the
//! length, so the radius tapers to nothing at the growing tip. The leaf flock's lag is worked out
//! as a share of the grown stem each frame, so the leaves always cover exactly the stem so far.
//!
//! At full extension it snaps: a damped cosine hauls the curve back and lets it ring past its
//! length. The leaves come off because the geometry moves: the strip rate follows the tip's
//! speed, which the tube measures on the spring's own clock.
//!
//! The bark is one lit mesh swept along the tube's live curve every frame (`point_at`,
//! `radius_at`, `tangent_at`); the tube itself is only the sap, added, hidden by the bark it sits
//! inside except at the rim and the bare tapering tip.
//!
//! A cast keeps a seed and the moment the snap fired.

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::vine_bark::{bark_mesh, vine_bark_shape, vine_bark_uniforms};
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Vinelash as Settings};
use crate::tube_block;
use crate::uniforms::Uniforms;
use crate::vfx::swarm::{LeadPath, Silhouette, Swarm, SwarmOptions, SwarmParams};
use crate::vfx::tube::{Tube, TubeOptions, TubePath, TubeState};

/// Rings along the bark sweep: where the meander helix stops faceting.
const BARK_NODES: usize = 56;
/// Facets round the section.
const BARK_SIDES: usize = 10;
/// The most leaves (`leaf_count` is held to it).
const LEAF_CAPACITY: usize = 224;

/// The bark's triangles: (v00, v01, v10) and (v01, v11, v10) of each lattice cell, wound so the
/// outward normal faces out.
fn bark_indices() -> Vec<u32> {
    let mut index = Vec::with_capacity((BARK_NODES - 1) * BARK_SIDES * 6);
    for i in 0..BARK_NODES - 1 {
        for j in 0..BARK_SIDES {
            let jn = (j + 1) % BARK_SIDES;
            let v00 = (i * BARK_SIDES + j) as u32;
            let v01 = (i * BARK_SIDES + jn) as u32;
            let v10 = ((i + 1) * BARK_SIDES + j) as u32;
            let v11 = ((i + 1) * BARK_SIDES + jn) as u32;
            index.extend_from_slice(&[v00, v01, v10, v01, v11, v10]);
        }
    }
    index
}

/// Each vertex's place round the section, which never changes: (cos, sin, 0, 0).
fn bark_ring() -> Vec<[f32; 4]> {
    let mut ring = Vec::with_capacity(BARK_NODES * BARK_SIDES);
    for _ in 0..BARK_NODES {
        for j in 0..BARK_SIDES {
            let angle = (j as f32 / BARK_SIDES as f32) * TAU;
            ring.push([angle.cos(), angle.sin(), 0.0, 0.0]);
        }
    }
    ring
}

pub struct Vinelash {
    /// The sap column, and the authority on the curve.
    vine: Tube,
    bark: ShapeId,
    leaves: Swarm,
    torn: ParticleId,
    pollen: ParticleId,
    chips: ParticleId,
    torn_emitter: RateEmitter,
    pollen_emitter: RateEmitter,
    /// Rolled for each cast.
    seed: f32,
    /// The age at which the snap fired, or -1 while the vine is still growing.
    snap_at: f32,
    /// Metres of growth already paid out in bark chips.
    chip_distance: f32,
    /// 0..1 how dead the bark is.
    wither: f32,
    /// The sap pulse's rate, for the light.
    sap_pulse_speed: f32,
    ring: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Vinelash {
    /// Where the stem sprouts.
    fn root_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// Where it would reach at full extension.
    fn reach_point(s: &Settings, c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(s.end_height)
    }

    /// How far the vine has grown, 0..1 of the cast line.
    fn grow(c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel { c.u.max(0.001) } else { 1.0 }
    }

    /// Seconds since the recoil was set off; -1 while it is still growing.
    fn snap_age(&self, c: &CastCtx) -> f32 {
        if self.snap_at < 0.0 { -1.0 } else { (c.age - self.snap_at).max(0.0) }
    }

    /// The cast's state and the live block into the sap column. `fade`: its alpha; `width_fade`:
    /// its radius, the collapse to a thread.
    fn sync_vine(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, width_fade: f32) {
        let grow = Self::grow(c);
        let state = TubeState {
            origin: Some(Self::root_point(s, c)),
            target: Some(Self::reach_point(s, c)),
            side: Some(c.side),
            // The VINE path reads `grow` in its place.
            progress: grow,
            fade,
            width_fade,
            seed: self.seed,
            time: c.age,
            grow,
            snap_age: self.snap_age(c),
        };
        self.vine.sync(fx, &tube_block!(s, vine), &state);
    }

    /// Sweeps the bark onto the tube's curve as it is now. Two passes: the spine (centre,
    /// tangent, radius and arc length per ring), then the skin, whose normals lean back by the
    /// radius's slope so the tapering tip is lit as a cone, not a disc.
    fn sync_bark(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let grow = Self::grow(c);
        let span = self.vine.span();

        let mut rp = [Vec3::ZERO; BARK_NODES];
        let mut rt = [Vec3::ZERO; BARK_NODES];
        let mut rr = [0.0f32; BARK_NODES];
        let mut ra = [0.0f32; BARK_NODES];

        let mut arc = 0.0;
        let mut prev = Vec3::ZERO;
        for i in 0..BARK_NODES {
            let t = (i as f32 / (BARK_NODES - 1) as f32) * grow;
            let pos = self.vine.point_at(t);
            if i > 0 {
                arc += pos.distance(prev);
            }
            prev = pos;
            // Node swellings, in metres of stem so they keep their spacing on a longer cast.
            let material = t * span;
            let bulge = 1.0 + s.bark_swell * (0.5 + 0.5 * (material * s.bark_nodes * TAU).sin());
            rp[i] = pos;
            rt[i] = self.vine.tangent_at(t);
            rr[i] = self.vine.radius_at(t) * s.bark_scale * bulge;
            ra[i] = arc;
        }

        let count = BARK_NODES * BARK_SIDES;
        let mut positions = Vec::with_capacity(count);
        let mut a = Vec::with_capacity(count);
        for i in 0..BARK_NODES {
            let tan = rt[i];
            // The section's frame, square to the cast's own side, so the bark's seam stays put.
            let mut n1 = c.side - tan * c.side.dot(tan);
            n1 = if n1.length_squared() > 1e-8 { n1.normalize() } else { Vec3::Y.cross(tan).normalize() };
            let n2 = tan.cross(n1).normalize();

            let lo = i.saturating_sub(1);
            let hi = (i + 1).min(BARK_NODES - 1);
            let ds = ra[hi] - ra[lo];
            let slope = if ds > 1e-5 { (rr[hi] - rr[lo]) / ds } else { 0.0 };
            let n_scale = 1.0 / (1.0 + slope * slope).sqrt();

            let r = rr[i];
            let t = (i as f32 / (BARK_NODES - 1) as f32) * grow;
            let material = t * span;
            for j in 0..BARK_SIDES {
                let angle = (j as f32 / BARK_SIDES as f32) * TAU;
                let n = n1 * angle.cos() + n2 * angle.sin();
                let p = rp[i] + n * r;
                let normal = (n - tan * slope) * n_scale;
                positions.push([p.x, p.y, p.z]);
                a.push([normal.x, normal.y, normal.z, material]);
            }
        }

        let shape = fx.shapes.get_mut(self.bark);
        shape.set_mesh(bark_mesh(positions, a, self.ring.clone(), self.indices.clone()));
        vine_bark_uniforms(s, g, self.wither, saturate(fade) * g.opacity).set(shape);
        shape.transform.translation = rp[BARK_NODES / 2];
        shape.visible = grow > 0.01 && fade > 0.02;
    }

    /// The leaf flock. Its lag is the grown stem as a share of the lead's rate, so its ranks run
    /// from the root to the growing tip on every frame. `strip`: 0..1 through the shedding.
    fn sync_leaves(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, strip: f32, fade: f32) {
        let g = fx.g;
        let grow = Self::grow(c);
        let rate = (s.speed * g.speed) / c.length.max(0.1);
        let flock = SwarmParams {
            count: (LEAF_CAPACITY as f32).min((s.leaf_count * g.particle_count).round()),
            lead_mode: LeadPath::Line,
            lead_s: grow,
            lead_rate: rate,
            lead_rise: s.leaf_lead_rise,
            hand_forward: s.hand_forward,
            hand_side: s.hand_side,
            hand_height: s.hand_height,
            end_height: s.end_height,
            lattice_x: s.leaf_lattice_x,
            lattice_y: s.leaf_lattice_y,
            lattice_z: s.leaf_lattice_z,
            spacing_side: s.leaf_spacing_side,
            spacing_up: s.leaf_spacing_up,
            lag: (s.leaf_span * grow) / rate.max(0.01),
            jitter: s.leaf_jitter * g.randomness,
            churn: s.leaf_churn * g.animation_speed,
            breathe: s.leaf_breathe,
            breathe_rate: s.leaf_breathe_rate * g.animation_speed,
            wander: s.leaf_wander * g.turbulence,
            wander_scale: s.leaf_wander_scale * g.noise_frequency,
            wander_speed: s.leaf_wander_speed * g.noise_speed,
            gather: s.leaf_gather,
            size: s.leaf_size * g.particle_size,
            aspect: s.leaf_aspect,
            size_jitter: s.leaf_size_jitter * g.randomness,
            billboard: s.leaf_billboard,
            bank: s.leaf_bank,
            bank_max: s.leaf_bank_max,
            dihedral: s.leaf_fold,
            flap_rate: s.leaf_flap_rate * g.animation_speed,
            curl: s.leaf_curl,
            edge_stretch: s.leaf_edge_stretch,
            edge_gain: s.leaf_edge_gain,
            // Unfurling and stripping are one control read from both ends.
            reveal: saturate(grow) * (1.0 - saturate(strip)),
            reveal_spread: s.leaf_reveal_spread,
            silhouette: Silhouette::Leaf,
            lit: s.leaf_lit,
            tint: s.leaf_tint,
            tint_jitter: s.leaf_tint_jitter * g.randomness,
            tint_along: s.leaf_tint_along,
            opacity: s.leaf_opacity * fade * g.opacity,
            glow: s.leaf_glow * g.glow,
            soft_fade: s.leaf_soft_fade,
            ..default()
        };
        self.leaves.set_basis(c.origin, c.direction, c.side, c.length);
        self.leaves.set_colors(s.color_leaf_a, s.color_leaf_b, s.color_leaf_c, Some(s.color_leaf_d));
        self.leaves.update(fx, c.age, &flock);
    }

    /// The live gradients and scales into the three particle systems.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let torn = fx.particles.sys(self.torn);
        torn.set_gradient(s.color_torn_a, s.color_torn_b, s.color_torn_c, Some(s.color_torn_d));
        torn.u.gravity = Vec3::new(0.0, s.torn_gravity, 0.0);
        torn.u.size_scale = s.torn_size * g.particle_size * 7.0;
        torn.u.life_scale = g.particle_lifetime;
        torn.u.speed_scale = g.particle_speed;
        torn.u.opacity = g.opacity;
        torn.u.turbulence = 0.5 * g.turbulence;

        let pollen = fx.particles.sys(self.pollen);
        pollen.set_gradient(s.color_pollen_a, s.color_pollen_b, s.color_pollen_c, Some(s.color_pollen_d));
        pollen.u.gravity = Vec3::new(0.0, s.pollen_rise, 0.0);
        pollen.u.size_scale = s.pollen_size * g.particle_size * 7.0;
        pollen.u.life_scale = s.pollen_lifetime * 0.5 * g.particle_lifetime;
        pollen.u.speed_scale = g.particle_speed;
        pollen.u.opacity = g.opacity;
        pollen.u.glow = 1.1 * g.glow;
        pollen.u.turbulence = s.pollen_turbulence * g.turbulence;

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = s.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;
    }

    /// Pollen off the length of the stem, and bark chips off the front (per metre of travel).
    fn growth_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let grow = Self::grow(c);

        let pollen_count = (self.pollen_emitter.tick(dt, s.pollen_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if pollen_count > 0 {
            let at = fx.rand() * grow;
            let position = self.vine.point_at(at);
            let radius = self.vine.radius_at(at) * 2.2 + 0.06;
            fx.emit(
                self.pollen,
                pollen_count,
                Emit { position, radius, direction: Some(Vec3::Y), speed: s.pollen_speed, speed_variance: 0.8, spread: 1.0, size: 0.1, size_variance: 0.6, life: s.pollen_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
            );
        }

        let step = 1.0 / s.chip_rate.max(0.05);
        let mut guard = 0;
        while c.front - self.chip_distance >= step && guard < 24 {
            guard += 1;
            self.chip_distance += step;
            let at = saturate(self.chip_distance / c.length.max(0.1));
            let position = self.vine.point_at(at);
            let radius = self.vine.radius_at(at) * 1.4 + 0.04;
            fx.emit(
                self.chips,
                g.particle_count.round().max(1.0) as usize,
                Emit {
                    position,
                    radius,
                    direction: Some((c.direction * 0.3).with_y(-0.5).normalize()),
                    speed: s.chip_speed,
                    speed_variance: 0.8,
                    spread: 0.9,
                    size: 0.1,
                    size_variance: 0.7,
                    life: s.chip_lifetime,
                    life_variance: 0.5,
                    spin: 9.0,
                    ..default()
                },
            );
        }

        fx.rumble(s.rumble * g.camera_shake, dt);
    }

    /// Leaves torn off by the recoil, at a rate that follows the tip's speed.
    fn strip_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let over = (self.vine.tip_speed - s.strip_threshold).max(0.0);
        if over <= 0.0 {
            self.torn_emitter.tick(dt, 0.0, g);
            return;
        }
        let count = (self.torn_emitter.tick(dt, over * s.strip_rate, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let at = fx.rand_range(0.15, 1.0);
        let position = self.vine.point_at(at);
        let radius = self.vine.radius_at(at) * 2.5 + 0.1;
        self.torn_emit(s, c.direction, fx, position, radius, count, 1.0);
    }

    /// One batch of torn leaves: the trickle and the snap's burst. `heading`: the cast's.
    #[allow(clippy::too_many_arguments)]
    fn torn_emit(&self, s: &Settings, heading: Vec3, fx: &mut Fx, position: Vec3, radius: f32, count: usize, force: f32) {
        fx.emit(
            self.torn,
            count,
            Emit {
                position,
                radius,
                direction: Some((heading * -0.35).with_y(0.7).normalize()),
                speed: s.torn_speed * force,
                speed_variance: 0.9,
                spread: 1.0,
                size: 0.14,
                size_variance: 0.8,
                life: s.torn_lifetime,
                life_variance: 0.55,
                spin: s.torn_spin,
                ..default()
            },
        );
    }
}

impl Ability for Vinelash {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let vine = Tube::new(fx, TubeOptions { path: TubePath::Vine, prefix: "vine".into(), nodes: 96, sides: 18, render_order: 11.0 });

        let ring = bark_ring();
        let indices = bark_indices();
        let blank = vec![[0.0f32; 3]; BARK_NODES * BARK_SIDES];
        let mut desc = vine_bark_shape(bark_mesh(blank, vec![[0.0, 1.0, 0.0, 0.0]; BARK_NODES * BARK_SIDES], ring.clone(), indices.clone()));
        desc.depth_bias = 2.0;
        let bark = fx.shapes.add(desc);
        fx.shapes.get_mut(bark).visible = false;

        // Lit foliage, not embers.
        let leaves = Swarm::new(fx, SwarmOptions { capacity: LEAF_CAPACITY, silhouette: Silhouette::Leaf, additive: false, render_order: 12.0, name: None });

        // The leaves that come off in the snap: real particles, free of the stem.
        let torn = fx.particles.get("vinelash.torn", ParticleOptions { capacity: 1200, shape: ParticleShape::Leaf, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(torn).u;
        u.drag = 1.9;
        u.end_size = 0.9;
        u.size_in = 0.05;
        u.fade_in = 0.06;
        u.fade_out = 0.5;

        // Pollen shaken off the stem as it grows.
        let pollen = fx.particles.get("vinelash.pollen", ParticleOptions { capacity: 1400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.45, ..default() });
        let u = &mut fx.particles.sys(pollen).u;
        u.drag = 1.5;
        u.end_size = 0.2;
        u.size_in = 0.08;
        u.fade_in = 0.1;
        u.fade_out = 0.45;

        // Bark shed behind the front.
        let chips = fx.particles.get("vinelash.chips", ParticleOptions { capacity: 800, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.5;
        u.end_size = 0.7;
        u.fade_out = 0.6;

        Vinelash {
            vine,
            bark,
            leaves,
            torn,
            pollen,
            chips,
            torn_emitter: RateEmitter::default(),
            pollen_emitter: RateEmitter::default(),
            seed: 0.0,
            snap_at: -1.0,
            chip_distance: 0.0,
            wither: 0.0,
            sap_pulse_speed: 0.0,
            ring,
            indices,
        }
    }

    fn instance_count(&self) -> usize {
        self.leaves.count()
    }

    /// The vine holds and rings after the snap, then withers.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Sap light pulses on the bark's sap clock.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.82 + 0.18 * (c.age * self.sap_pulse_speed * PI).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.torn_emitter.reset();
        self.pollen_emitter.reset();
        self.chip_distance = 0.0;
        self.snap_at = -1.0;
        self.sap_pulse_speed = s.sap_pulse_speed;

        self.seed = fx.rand() * 100.0;
        self.leaves.roll(fx, Some(self.seed));
        self.vine.set_visible(fx, true);
        self.wither = 0.0;

        self.sync_vine(s, c, fx, 1.0, 1.0);
        self.sync_bark(s, c, fx, 1.0);
        self.sync_leaves(s, c, fx, 0.0, 1.0);
        self.sync_particles(s, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sap_pulse_speed = s.sap_pulse_speed;
        self.sync_vine(s, c, fx, 1.0, 1.0);
        self.sync_bark(s, c, fx, 1.0);
        self.sync_leaves(s, c, fx, 0.0, 1.0);
        self.sync_particles(s, fx);
        self.growth_fx(s, c, fx, dt, 1.0);

        // The light rides the growing tip.
        c.position = self.vine.tip_point;
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // The one timestamp: the recoil is a function of age - snap_at against live settings.
        self.snap_at = c.age;
        self.sync_vine(s, c, fx, 1.0, 1.0);

        // Leaf litter where the tip was.
        fx.burst(
            BurstMode::Earth,
            self.vine.tip_point,
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.6,
                intensity: s.burst_intensity,
                opacity: 0.85,
                fresnel: 1.4,
                displace: 0.7,
                squash: 0.85,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // Dust kicked off the floor beneath it.
        fx.decal(
            DecalType::DustRing,
            c.point_at(1.0),
            DecalOptions { radius: s.dust_radius * g.explosion_intensity, life: s.dust_life, intensity: s.dust_intensity, color_a: Some(s.color_dust), color_b: Some(s.color_burst_a), ..default() },
        );

        // The leaves that leave all at once.
        let at = self.vine.point_at(0.6);
        self.torn_emit(s, c.direction, fx, at, (c.length * 0.3).max(0.4), (s.strip_burst * g.particle_count).round() as usize, 1.6);

        fx.shake(s.snap_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_snap_flash, s.snap_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.9 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.sap_pulse_speed = s.sap_pulse_speed;

        // `t` runs 0..1 while the vine holds and the spring rings out, then 1..2 while it
        // withers: thinner before it goes.
        let dying = saturate(t - 1.0);
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(dying) };
        let width_fade = (1.0 - 0.9 * ease::out_quad(dying)).max(0.04);
        self.wither = s.wither_darken * ease::out_quad(dying);

        self.sync_vine(s, c, fx, fade, width_fade);
        self.sync_bark(s, c, fx, fade);

        let strip = saturate(self.snap_age(c) / s.strip_fade.max(0.05));
        self.sync_leaves(s, c, fx, strip, fade);
        self.sync_particles(s, fx);

        self.strip_fx(s, c, fx, dt);
        self.growth_fx(s, c, fx, dt, fade * if t <= 1.0 { 0.5 } else { 0.2 });

        c.position = self.vine.tip_point;
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.leaves.reset(fx);
        fx.shapes.get_mut(self.bark).visible = false;
        self.vine.set_visible(fx, false);
        self.snap_at = -1.0;
        self.wither = 0.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Vinelash>("vinelash");
}
