//! Grovecall: a far cast that answers the circle with six trees (the reference's
//! `GrovecallAbility`). The call runs out along the floor to the aimed point, cracking roots as
//! it goes; when it lands a wave runs round the ring and the trunks come up out of the ground,
//! three metres in half a second, canopies opening at the top of the climb. Shafts of light come
//! down through them along the sun's own direction, leaves shed while the grove stands, then it
//! sinks back and takes the light with it.
//!
//! The shafts are a `Curtain` in SHAFT mode hung `shaft_top` metres over the circle with the
//! sun's direction as their up axis, long enough to reach the floor from there.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::fx_uniforms;
use crate::math::{ease, hash11};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Grovecall as Settings, SpellbookSettings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::curtain::{Curtain, CurtainLayout, CurtainMode, CurtainOptions, CurtainParams};
use crate::vfx::growth_field::{Breach, GrowthEmerge, GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams, growth_disrupt_uniforms};

/// The most trunks a cast.
const MAX_TREES: usize = 12;
/// Distinct tree silhouettes.
const VARIANTS: usize = 3;
/// The most light shafts.
const MAX_SHAFTS: usize = 16;

/// The reference's first tree: sides, trunk taper, base, lean, canopy base, branch stubs, branch
/// length, branch tilt, canopy discs, canopy radius, spread, dome, roughness.
const TREE_SHAPE: [f32; 13] = [5.0, 0.55, 0.19, 0.14, 0.52, 4.0, 0.3, 0.45, 5.0, 0.34, 0.16, 0.16, 0.4];

fx_uniforms! {
    pub struct GroveU {
        color_bark: Vec3,
        color_bark_deep: Vec3,
        color_leaf: Vec3,
        color_leaf_deep: Vec3,
        color_leaf_glow: Vec3,
        color_sap: Vec3,
        split: f32,
        split_soft: f32,
        bark_grain: f32,
        bark_scale: f32,
        leaf_mottle: f32,
        leaf_scale: f32,
        backlight: f32,
        backlight_sharp: f32,
        sap_glow: f32,
        glow: f32,
        opacity: f32,
        roughness: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// The reference's `hash11`, in double precision so the shapes match the reference's.
fn hash(n: f64) -> f64 {
    let s = (n * 127.1).sin() * 43758.5453123;
    s - s.floor()
}

/// Ring heights up the trunk, as shares of the trunk's own length.
const TRUNK_T: [f64; 6] = [0.0, 0.2, 0.42, 0.66, 0.86, 1.0];
/// Facets round one canopy disc.
const DISC_SIDES: usize = 7;

/// A tree on the unit shape (footprint within 0.5 of the axis, top at 1): a tapered, leaning
/// trunk capped at both ends, short pyramid branch stubs out of it, and a crown of shallow
/// cones at random bearings, so the outline is ragged from every side.
fn tree_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let tau = std::f64::consts::TAU;
    let seed = 11.3 + variant as f64 * 27.1;
    let n = |i: usize| shape[i] as f64;
    let (trunk_taper, trunk_base, trunk_lean, canopy_base) = (n(1), n(2), n(3), n(4));
    let (branch_length, branch_tilt) = (n(6), n(7));
    let (canopy_radius, canopy_spread, canopy_dome, rough) = (n(9), n(10), n(11), n(12));
    let faces = (n(0).round() as usize).clamp(3, 8);
    let stubs = (n(5).round().max(0.0) as usize).min(6);
    let discs = (n(8).round().max(1.0) as usize).min(8);

    // The trunk runs a little way into the crown so the two never look like separate things.
    let trunk_top = (canopy_base + 0.28).min(0.96);
    let bend = hash(seed * 1.77) * tau;
    let (bend_x, bend_z) = (bend.cos(), bend.sin());
    let trunk_radius = |u: f64| (trunk_base * (1.0 - u * 0.9).max(0.02).powf(trunk_taper)).max(0.006);
    let drift = |u: f64| trunk_lean * u.powf(1.4);

    let mut positions: Vec<Vec3> = Vec::new();
    let mut push = |p: [f64; 3]| positions.push(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32));

    // The trunk.
    let angles: Vec<f64> = (0..faces)
        .map(|i| {
            let jitter = (hash(seed * 3.13 + i as f64 * 7.7) - 0.5) * (tau / faces as f64) * 0.5 * rough;
            (i as f64 / faces as f64) * tau + jitter
        })
        .collect();
    let rings: Vec<Vec<[f64; 3]>> = TRUNK_T
        .iter()
        .enumerate()
        .map(|(ring_index, &u)| {
            let r0 = trunk_radius(u);
            let (dx, dz) = (bend_x * drift(u), bend_z * drift(u));
            let y = u * trunk_top;
            angles
                .iter()
                .enumerate()
                .map(|(i, &angle)| {
                    let wobble = 1.0 + (hash(seed * 11.1 + ring_index as f64 * 13.7 + i as f64 * 3.9) - 0.5) * rough * 0.9;
                    let r = (r0 * wobble).max(0.004);
                    [angle.cos() * r + dx, y, angle.sin() * r + dz]
                })
                .collect()
        })
        .collect();
    for ring in 0..rings.len() - 1 {
        let (lower, upper) = (&rings[ring], &rings[ring + 1]);
        for i in 0..faces {
            let j = (i + 1) % faces;
            for p in [lower[i], lower[j], upper[i], lower[j], upper[j], upper[i]] {
                push(p);
            }
        }
    }

    // Both ends capped: an open tube shows as a black notch when a shaft passes behind it.
    let top = &rings[rings.len() - 1];
    let base = &rings[0];
    let top_centre = [bend_x * drift(1.0), trunk_top, bend_z * drift(1.0)];
    for i in 0..faces {
        let j = (i + 1) % faces;
        for p in [top[i], top[j], top_centre, [0.0; 3], base[j], base[i]] {
            push(p);
        }
    }

    // The branch stubs: without them the crown floats and reads as a mushroom.
    for k in 0..stubs {
        let kf = k as f64;
        let roll = hash(seed * 23.7 + kf * 5.13);
        let u = 0.45 + 0.45 * ((kf + 0.4 * roll) / (stubs.max(1) as f64));
        let bearing = (kf * 0.61803 + 0.35 * hash(seed * 31.1 + kf * 9.7)) * tau;
        let (cos, sin) = (bearing.cos(), bearing.sin());

        let r = trunk_radius(u);
        let cx = bend_x * drift(u) + cos * r * 0.7;
        let cy = u * trunk_top;
        let cz = bend_z * drift(u) + sin * r * 0.7;

        let dl = (cos * cos + branch_tilt * branch_tilt + sin * sin).sqrt();
        let dl = if dl == 0.0 { 1.0 } else { dl };
        let (dxx, dyy, dzz) = (cos / dl, branch_tilt / dl, sin / dl);

        let length = branch_length * (0.7 + 0.6 * hash(seed * 41.3 + kf * 3.7));
        let tip = [cx + dxx * length, cy + dyy * length, cz + dzz * length];

        let ul = (dzz * dzz + dxx * dxx).sqrt();
        let ul = if ul == 0.0 { 1.0 } else { ul };
        let (ux, uy, uz) = (-dzz / ul, 0.0, dxx / ul);
        let (vx, vy, vz) = (dyy * uz - dzz * uy, dzz * ux - dxx * uz, dxx * uy - dyy * ux);

        let root = (r * 0.5).max(0.01);
        let ring: Vec<[f64; 3]> = (0..3)
            .map(|i| {
                let a = (i as f64 / 3.0) * tau + roll * tau;
                let (ca, sa) = (a.cos() * root, a.sin() * root);
                [cx + ux * ca + vx * sa, cy + uy * ca + vy * sa, cz + uz * ca + vz * sa]
            })
            .collect();
        for i in 0..3 {
            let j = (i + 1) % 3;
            for p in [ring[i], ring[j], tip] {
                push(p);
            }
        }
    }

    // The canopy: shallow cones off the axis, each tipped its own way.
    for k in 0..discs {
        let kf = k as f64;
        let h1 = hash(seed * 53.1 + kf * 7.9);
        let h2 = hash(seed * 61.7 + kf * 11.3);
        let h3 = hash(seed * 71.9 + kf * 13.1);

        let off_angle = h1 * tau;
        let off_r = canopy_spread * h2.sqrt();
        // Kept inside the unit footprint, so an instance's radius stays true.
        let radius = (canopy_radius * (0.7 + 0.6 * h3)).min((0.5 - off_r).max(0.06));

        let cx = bend_x * drift(1.0) + off_angle.cos() * off_r;
        let cy = canopy_base + (0.99 - canopy_base) * hash(seed * 83.3 + kf * 3.3);
        let cz = bend_z * drift(1.0) + off_angle.sin() * off_r;

        let tip_bearing = hash(seed * 97.1 + kf * 5.7) * tau;
        let tip_angle = (0.15 + 0.45 * hash(seed * 101.3 + kf * 2.9)) * (0.3 + 0.7 * rough);
        let (nx, ny, nz) = (tip_bearing.cos() * tip_angle.sin(), tip_angle.cos(), tip_bearing.sin() * tip_angle.sin());

        let ul = (nz * nz + nx * nx).sqrt();
        let ul = if ul == 0.0 { 1.0 } else { ul };
        let (ux, uy, uz) = (-nz / ul, 0.0, nx / ul);
        let (vx, vy, vz) = (ny * uz - nz * uy, nz * ux - nx * uz, nx * uy - ny * ux);

        let apex = [cx + nx * canopy_dome, cy + ny * canopy_dome, cz + nz * canopy_dome];
        let rim: Vec<[f64; 3]> = (0..DISC_SIDES)
            .map(|i| {
                let a = (i as f64 / DISC_SIDES as f64) * tau + h1 * tau;
                let rr = radius * (1.0 + (hash(seed * 113.7 + kf * 17.3 + i as f64 * 4.1) - 0.5) * rough * 0.8);
                let (ca, sa) = (a.cos() * rr, a.sin() * rr);
                [cx + ux * ca + vx * sa, cy + uy * ca + vy * sa, cz + uz * ca + vz * sa]
            })
            .collect();
        for i in 0..DISC_SIDES {
            let j = (i + 1) % DISC_SIDES;
            for p in [apex, rim[i], rim[j]] {
                push(p);
            }
        }
    }

    GrowthGeometry::from_triangles(positions)
}

/// The trees' material (the reference's `createGroveMaterial`): lit, see-through, both sides
/// drawn (the canopy discs are single fans), writing depth.
fn grove_shape() -> ShapeDesc {
    let mut desc = shape_desc::<GroveU>("Grovecall trees", Mesh::from(Triangle3d::default()), "abilities/verdant/grovecall.wesl", include_str!("grovecall.wesl"), FxBlend::Blend, true);
    desc.double_sided = true;
    desc.depth_write = true;
    desc
}

fn shape_numbers(s: &Settings) -> [f32; 13] {
    [
        s.tree_sides,
        s.trunk_taper,
        s.trunk_base,
        s.trunk_lean,
        s.canopy_base,
        s.branch_stubs,
        s.branch_length,
        s.branch_tilt,
        s.canopy_discs,
        s.canopy_radius,
        s.canopy_spread,
        s.canopy_dome,
        s.tree_rough,
    ]
}

pub struct Grovecall {
    field: GrowthField,
    shafts: Curtain,
    leaves: ParticleId,
    pollen: ParticleId,
    soil: ParticleId,
    leaf_emitter: RateEmitter,
    pollen_emitter: RateEmitter,
    seed: f32,
    /// The age the call landed at, or -1.
    call_time: f32,
    /// Metres of the run-out already paid out in root cracks.
    call_distance: f32,
}

impl Grovecall {
    /// The live footprint, metres.
    fn radius(s: &Settings) -> f32 {
        s.zone_radius.max(0.1)
    }

    /// The middle of the circle.
    fn centre(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// Towards the sun (the reference's `frame.uLightDir`).
    fn light_dir(fx: &Fx) -> Vec3 {
        (-fx.hooks.sun_direction()).normalize_or(Vec3::Y)
    }

    fn growth(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> GrowthParams {
        let r = Self::radius(s);
        GrowthParams {
            layout: GrowthLayout::Zone,
            emerge: GrowthEmerge::Push,
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: c.length,
            centre: Some(Self::centre(c)),
            // The band the trunks stand in, both ends off the circle's one radius.
            radius: r * s.ring_outer,
            inner_radius: (r * s.ring_outer).min(r * s.ring_inner),
            radial_curve: s.radial_curve,
            radial_jitter: s.radial_jitter,
            angle_jitter: s.angle_jitter,
            height_near: s.height_near,
            height: s.tree_height,
            height_curve: s.height_curve,
            height_jitter: s.height_jitter,
            crown: 0.0,
            peak: 1.0,
            rubble: 0.0,
            radius_near: s.tree_radius,
            radius2: s.tree_radius2,
            radius_curve: s.radius_curve,
            radius_jitter: s.radius_jitter,
            lean: s.lean,
            lean_jitter: s.lean_jitter,
            lean_ramp: 1.0,
            lean_forward: Some(s.lean_forward),
            lean_outward: s.lean_outward,
            twist: s.twist,
            tilt: s.tilt,
            rise_time: s.grow_time,
            rise_overshoot: s.rise_overshoot,
            settle: s.settle,
            spring_rate: s.spring_rate,
            emerge_sink: s.emerge_sink,
            birth_scale: s.birth_scale,
            birth_fade: s.birth_fade,
            breach_at: s.breach_at,
            sink_depth: s.sink_depth,
            randomness: g.randomness,
            ..default()
        }
    }

    /// The palette and every shading control into the bark and leaf.
    fn sync_material(&self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let (disrupt_region, disrupt_power, disrupt_shard) = growth_disrupt_uniforms(fx);
        GroveU {
            color_bark: s.color_bark,
            color_bark_deep: s.color_bark_deep,
            color_leaf: s.color_leaf,
            color_leaf_deep: s.color_leaf_deep,
            color_leaf_glow: s.color_leaf_glow,
            color_sap: s.color_sap,
            split: s.canopy_split,
            split_soft: s.canopy_soft,
            bark_grain: s.bark_grain * g.shader_intensity,
            bark_scale: s.bark_scale * g.noise_frequency,
            leaf_mottle: s.leaf_mottle * g.shader_intensity,
            leaf_scale: s.leaf_scale * g.noise_frequency,
            backlight: s.backlight * g.shader_intensity,
            backlight_sharp: s.backlight_sharp,
            sap_glow: s.sap_glow,
            glow: s.grove_glow * g.glow,
            opacity: s.grove_opacity * g.opacity,
            roughness: s.leaf_rough,
            disrupt_region,
            disrupt_power,
            disrupt_shard,
        }
        .set(fx.shapes.get_mut(self.field.shape()));
    }

    /// Re-reads the settings and re-places every tree, then handles the trunks that broke the
    /// surface this frame.
    fn sync_field(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, retract: f32) {
        self.field.sync_geometry(&shape_numbers(s));
        self.sync_material(s, fx);
        let growth = Self::growth(s, c, fx.g);
        self.field.update(fx, c.age, &growth, retract);
        // Sorted from where the grove stands, so the shafts and leaves layer over it.
        fx.shapes.get_mut(self.field.shape()).transform.translation = Self::centre(c);
        for breach in self.field.take_breaches() {
            self.on_breach(s, fx, &breach, &growth);
        }
    }

    /// How far the grove has arrived, 0..1: over the wave plus one tree's climb from the call.
    fn grown(&self, s: &Settings, c: &CastCtx) -> f32 {
        if self.call_time < 0.0 {
            return 0.0;
        }
        let span = (s.sweep_time + s.grow_time).max(0.05);
        saturate((c.age - self.call_time) / span)
    }

    /// Hangs the shafts off the sun and works out every metre of them. `rise`: 0..1 how far
    /// they have come in; `fade`: 0..1, to zero as the grove sinks.
    fn sync_shafts(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, rise: f32, fade: f32) {
        let g = fx.g;
        let light = Self::light_dir(fx);
        let vertical = light.y.max(0.25);
        // Down the light: the sheets grow from their anchor along this.
        let up = -light;
        // Across the light, so the placement leaves the up axis exactly on the sun.
        let mut along = up.cross(Vec3::Y);
        if along.length_squared() < 1e-6 {
            along = c.direction;
        }
        let along = along.normalize();

        let anchor = Self::centre(c).with_y(s.shaft_top);
        self.shafts.set_placement(anchor, along, up);

        // The drop to the floor down the light, from wherever the sun is.
        let drop = (s.shaft_top / vertical) * s.shaft_overshoot;

        let params = CurtainParams {
            count: if fade > 0.002 { s.shafts.round().min(MAX_SHAFTS as f32) } else { 0.0 },
            radius: Self::radius(s) * s.shaft_spread,
            scatter: s.shaft_scatter,

            width: s.shaft_width,
            width_jitter: s.shaft_width_jitter,
            height: drop,
            height_jitter: s.shaft_height_jitter,
            base: 0.0,
            taper: s.shaft_taper,
            lean: s.shaft_lean,
            lean_jitter: s.shaft_lean_jitter,
            rise,
            rise_spread: s.shaft_rise_spread,

            ripple_amp: s.shaft_ripple,
            ripple_length: s.shaft_ripple_length,
            ripple_speed: s.shaft_ripple_speed * g.noise_speed,
            ripple_curve: 1.0,
            fold_amp: s.shaft_fold,
            fold_length: s.shaft_fold_length,
            fold_speed: s.shaft_fold_speed * g.noise_speed,
            ripple_noise: 0.0,
            phase_spread: 1.0,

            alpha_base: s.shaft_alpha_base,
            alpha_top: s.shaft_alpha_top,
            alpha_curve: s.shaft_alpha_curve,
            emission_base: s.shaft_emission_base,
            emission_top: s.shaft_emission_top,
            emission_curve: s.shaft_emission_curve,

            body: s.shaft_body,
            foot_fade: s.shaft_foot_fade,
            head_fade: s.shaft_head_fade,
            edge_fade: s.shaft_edge_fade,
            graze: s.shaft_graze,
            graze_floor: s.shaft_graze_floor,
            soft_fade: s.shaft_soft_fade,
            tint_spread: s.shaft_tint_spread,
            opacity: s.shaft_opacity * fade * g.opacity,
            glow: s.shaft_glow * g.glow,

            core_width: s.shaft_core,
            canopy: s.shaft_canopy,
            canopy_soft: s.shaft_canopy_soft,
            canopy_scale: s.shaft_canopy_scale * g.noise_frequency,
            mote: s.shaft_mote,
            mote_scale: s.shaft_mote_scale,
            mote_size: s.shaft_mote_size,
            mote_drift: s.shaft_mote_drift * g.noise_speed,

            color_core: s.color_shaft,
            color_a: s.color_shaft_edge,
            color_mote: s.color_shaft_mote,
            color_body: s.color_shaft_body,
            ..default()
        };
        self.shafts.update(fx, c.age, &params);
    }

    /// One trunk breaking the surface: roots split the floor, soil goes up, and the opening
    /// canopy throws its own litter.
    fn on_breach(&mut self, s: &Settings, fx: &mut Fx, breach: &Breach, growth: &GrowthParams) {
        let g = fx.g;
        fx.emit(
            self.soil,
            (s.soil_breach * g.particle_count).round() as usize,
            Emit {
                position: breach.position,
                radius: breach.radius * 1.2,
                direction: Some(Vec3::Y),
                speed: s.soil_speed,
                speed_variance: 0.8,
                spread: 0.9,
                size: 0.12,
                size_variance: 0.75,
                life: s.soil_lifetime,
                life_variance: 0.5,
                spin: 10.0,
                ..default()
            },
        );

        let radius = s.root_radius * fx.rand_range(0.8, 1.25);
        fx.decal(DecalType::Crack, breach.position, DecalOptions { radius, life: s.root_life, width: s.root_width, intensity: s.root_intensity, color_a: Some(s.color_root_a), color_b: Some(s.color_root_b), ..default() });
        let radius = s.duff_radius * fx.rand_range(0.8, 1.2);
        fx.decal(DecalType::DustRing, breach.position, DecalOptions { radius, life: s.duff_life, intensity: s.duff_intensity, color_a: Some(s.color_duff_a), color_b: Some(s.color_duff_b), ..default() });

        // From the crown, not the roots, so the two read as one tree.
        let mut pos = breach.position;
        pos.y += self.field.height_of(breach.index, growth) * 0.8;
        fx.emit(
            self.leaves,
            (s.leaf_burst * g.particle_count).round() as usize,
            Emit {
                position: pos,
                radius: self.field.radius_of(breach.index, growth) * 1.1,
                direction: Some(Vec3::new(0.0, -0.2, 0.0)),
                speed: s.leaf_speed * 1.6,
                speed_variance: 0.8,
                spread: 1.0,
                size: 0.16,
                size_variance: 0.75,
                life: s.leaf_lifetime,
                life_variance: 0.5,
                spin: s.leaf_spin,
                ..default()
            },
        );
    }

    /// Root cracks laid along the floor as the call runs out to the circle.
    fn call_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let step = 1.0 / s.call_rate.max(0.05);
        while c.front - self.call_distance >= step {
            self.call_distance += step;
            let along = saturate(self.call_distance / c.length);
            let mut pos = c.point_at(along);
            let wander = 0.4 + along * 0.6;
            pos.x += c.side.x * fx.rand_range(-wander, wander);
            pos.z += c.side.z * fx.rand_range(-wander, wander);

            let radius = s.call_radius * fx.rand_range(0.7, 1.4);
            fx.decal(DecalType::Crack, pos, DecalOptions { radius, life: s.call_life, width: s.root_width, intensity: s.root_intensity * 0.7, color_a: Some(s.color_root_a), color_b: Some(s.color_root_b), ..default() });
        }
    }

    /// Leaves shedding off the canopies and pollen hanging in the beams.
    fn grove_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = self.field.count();
        if count < 1 {
            return;
        }
        let growth = Self::growth(s, c, g);

        let leaf_count = (self.leaf_emitter.tick(dt, s.leaf_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if leaf_count > 0 {
            // Off a canopy, not off the ring.
            let i = (count - 1).min((fx.rand() * count as f32) as usize);
            let emerge = self.field.emergence_of(i, c.age, &growth);
            if emerge > 0.4 {
                let mut pos = self.field.position_of(i, &growth);
                pos.y += self.field.height_of(i, &growth) * fx.rand_range(0.62, 0.98);
                fx.emit(
                    self.leaves,
                    leaf_count,
                    Emit {
                        position: pos,
                        radius: self.field.radius_of(i, &growth),
                        direction: Some(Vec3::new(0.0, -0.4, 0.0)),
                        speed: s.leaf_speed,
                        speed_variance: 0.8,
                        spread: 1.0,
                        size: 0.15,
                        size_variance: 0.7,
                        life: s.leaf_lifetime,
                        life_variance: 0.45,
                        spin: s.leaf_spin,
                        ..default()
                    },
                );
            }
        }

        let pollen_count = (self.pollen_emitter.tick(dt, s.pollen_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if pollen_count > 0 {
            let angle = fx.rand() * TAU;
            let r = Self::radius(s) * s.shaft_spread * fx.rand().sqrt();
            let centre = Self::centre(c);
            let y = s.shaft_top * fx.rand_range(0.15, 0.85);
            fx.emit(
                self.pollen,
                pollen_count,
                Emit {
                    position: Vec3::new(centre.x + angle.cos() * r, y, centre.z + angle.sin() * r),
                    radius: s.shaft_width * 0.5,
                    direction: Some(Vec3::Y),
                    speed: s.pollen_speed,
                    speed_variance: 0.8,
                    spread: 1.0,
                    size: 0.08,
                    size_variance: 0.6,
                    life: s.pollen_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }
    }

    fn sync_particles(&self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let leaves = fx.particles.sys(self.leaves);
        leaves.set_gradient(s.color_leaf_a, s.color_leaf_b, s.color_leaf_c, Some(s.color_leaf_d));
        leaves.u.gravity = Vec3::new(0.0, s.leaf_gravity, 0.0);
        leaves.u.size_scale = s.leaf_size * g.particle_size * 7.0;
        leaves.u.life_scale = s.leaf_lifetime * 0.5 * g.particle_lifetime;
        leaves.u.speed_scale = g.particle_speed;
        leaves.u.opacity = g.opacity;
        leaves.u.turbulence = s.leaf_drift * g.turbulence;

        let pollen = fx.particles.sys(self.pollen);
        pollen.set_gradient(s.color_pollen_a, s.color_pollen_b, s.color_pollen_c, Some(s.color_pollen_d));
        pollen.u.gravity = Vec3::new(0.0, s.pollen_rise, 0.0);
        pollen.u.size_scale = s.pollen_size * g.particle_size * 7.0;
        pollen.u.life_scale = s.pollen_lifetime * 0.5 * g.particle_lifetime;
        pollen.u.speed_scale = g.particle_speed;
        pollen.u.opacity = g.opacity;
        pollen.u.glow = 0.9 * g.glow;
        pollen.u.turbulence = s.pollen_turbulence * g.turbulence;

        let soil = fx.particles.sys(self.soil);
        soil.set_gradient(s.color_soil_a, s.color_soil_b, s.color_soil_c, Some(s.color_soil_d));
        soil.u.gravity = Vec3::new(0.0, s.soil_gravity, 0.0);
        soil.u.size_scale = s.soil_size * g.particle_size * 7.0;
        soil.u.life_scale = g.particle_lifetime;
        soil.u.speed_scale = g.particle_speed;
        soil.u.opacity = g.opacity;
    }
}

impl Ability for Grovecall {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // (The first shapes are the reference's defaults; `sync_geometry` remakes them from the
        // spell's settings on the first frame.)
        let field = GrowthField::new(fx, GrowthOptions { variants: VARIANTS, capacity: MAX_TREES, render_order: 2.0, ..GrowthOptions::new(Box::new(tree_geometry), grove_shape(), &TREE_SHAPE) });
        let shafts = Curtain::new(fx, CurtainOptions { capacity: MAX_SHAFTS, segments_x: 20, segments_y: 10, mode: CurtainMode::Shaft, layout: CurtainLayout::Scatter, floor: false, render_order: 9.0, name: "Grovecall:shafts".into() });

        // Leaves: lit and not added, so a leaf falling through a shaft is lit by it.
        let leaves = fx.particles.get("grovecall.leaves", ParticleOptions { capacity: 2400, shape: ParticleShape::Leaf, additive: false, lit: true, curl: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(leaves).u;
        u.drag = 2.4;
        u.end_size = 0.95;
        u.size_in = 0.03;
        u.fade_in = 0.05;
        u.fade_out = 0.35;

        // Pollen hanging in the beams: added light.
        let pollen = fx.particles.get("grovecall.pollen", ParticleOptions { capacity: 1600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(pollen).u;
        u.drag = 1.7;
        u.end_size = 0.25;
        u.size_in = 0.1;
        u.fade_in = 0.2;
        u.fade_out = 0.55;

        // Soil off the roots.
        let soil = fx.particles.get("grovecall.soil", ParticleOptions { capacity: 1400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(soil).u;
        u.drag = 0.4;
        u.end_size = 0.7;
        u.fade_out = 0.6;

        Grovecall { field, shafts, leaves, pollen, soil, leaf_emitter: RateEmitter::default(), pollen_emitter: RateEmitter::default(), seed: 0.0, call_time: -1.0, call_distance: 0.0 }
    }

    fn instance_count(&self) -> usize {
        self.field.count() + self.shafts.instance_count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.2)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.2)
    }

    /// Dappled, not flickering: a slow two-rate breath, like light through leaves.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.86 + 0.14 * (c.age * 2.6).sin() * (c.age * 5.9).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.leaf_emitter.reset();
        self.pollen_emitter.reset();
        self.seed = fx.rand() * 100.0;
        self.call_time = -1.0;
        self.call_distance = 0.0;

        self.field.plant(fx, (s.trees.round().max(0.0) as usize).min(MAX_TREES), 0.0);
        self.shafts.roll(fx, Some(self.seed));
        self.shafts.set_visible(true);

        self.sync_field(s, c, fx, 0.0);
        self.sync_shafts(s, c, fx, 0.0, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        // Nothing is triggered yet; the field is still updated so the settings reshape what is
        // about to arrive.
        self.sync_field(s, c, fx, 0.0);
        self.sync_particles(s, fx);
        self.sync_shafts(s, c, fx, 0.0, 0.0);

        self.call_fx(s, c, fx);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    /// The call lands: a wave runs round the ring and lets the trunks go, starting on the far
    /// side and breaking towards the caster.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let growth = Self::growth(s, c, g);
        let centre = Self::centre(c);
        self.call_time = c.age;

        let heading = c.direction.x.atan2(c.direction.z);
        for i in 0..self.field.count() {
            let pos = self.field.position_of(i, &growth);
            // The bearing from each tree's live place, against the heading: 0 is the far side.
            let bearing = (pos.x - centre.x).atan2(pos.z - centre.z);
            let mut turn = (bearing - heading) / TAU;
            turn -= turn.floor();
            let delay = turn * s.sweep_time + hash11(i as f32 * 7.31 + self.seed) * s.sweep_stagger;
            self.field.trigger_index(c.age, i, delay);
        }

        let pos = centre.with_y(s.tree_height * 0.35);
        fx.burst(
            BurstMode::Storm,
            pos,
            BurstOptions { radius: s.burst_size * 0.25, end_radius: s.burst_size * g.explosion_intensity, life: 0.8, intensity: s.burst_intensity, opacity: 0.8, fresnel: 1.4, displace: 0.6, squash: 0.7, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        fx.emit(
            self.leaves,
            (s.burst_leaves * g.particle_count).round() as usize,
            Emit { position: pos, radius: Self::radius(s) * 0.9, direction: Some(Vec3::Y), speed: s.leaf_speed * 2.4, speed_variance: 0.85, spread: 1.0, size: 0.18, size_variance: 0.8, life: s.leaf_lifetime, life_variance: 0.5, spin: s.leaf_spin * 1.5, ..default() },
        );
        fx.emit(
            self.soil,
            (s.burst_soil * g.particle_count).round() as usize,
            Emit { position: centre, radius: Self::radius(s) * 0.7, direction: Some(Vec3::Y), speed: s.soil_speed * 1.5, speed_variance: 0.85, spread: 1.0, size: 0.13, size_variance: 0.8, life: s.soil_lifetime * 1.2, life_variance: 0.5, spin: 12.0, ..default() },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let retract = if t <= 1.0 { 0.0 } else { saturate(t - 1.0) };
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(retract) };

        self.sync_field(s, c, fx, retract);
        self.sync_particles(s, fx);
        // The shafts hold while the grove stands and die with the canopies that gate them.
        let grown = self.grown(s, c);
        self.sync_shafts(s, c, fx, grown, fade);

        self.grove_fx(s, c, fx, dt, fade * if t <= 1.0 { 1.0 } else { 0.35 });

        // The light sits in the middle of the grove once it has arrived.
        c.position = Self::centre(c).with_y(s.tree_height * 0.45);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.field.clear(fx);
        self.shafts.reset(fx);
        self.call_time = -1.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Grovecall>("grovecall");
}
