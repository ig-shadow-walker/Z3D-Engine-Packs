//! Stone Spine: plates, not spikes. A heave front runs the aimed line and slabs of floor tear
//! loose behind it, each hinged along one edge: it doesn't rise, it swings, so the face that
//! comes up is the one that was underground. Grit slides off the tilted tops toward the hinge,
//! dust breaks out of the seam; the field holds, then the plates drop back flat and sink (the
//! reference's `StonespineAbility`).
//!
//! The hinge is the instance's own turn, not a shader: the slab's pivot edge is on the
//! instance's origin, so swinging about a line in the world is an ordinary rotation applied
//! after the plate's three sizes.

use std::f32::consts::{FRAC_PI_2, TAU};

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::fx_uniforms;
use crate::math::{ease, hash11, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Stonespine as Settings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::growth_field::{GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams, GrowthPlaced, growth_params, growth_disrupt_uniforms};

/// The most plates a cast.
const MAX_SLABS: usize = 96;
/// Distinct slab outlines.
const SLAB_VARIANTS: usize = 3;
/// How many points one frame's sand is split between, so it isn't a hose.
const SAND_BATCHES: usize = 4;

fx_uniforms! {
    pub struct SlabU {
        color_face: Vec3,
        color_flank: Vec3,
        color_soil: Vec3,
        color_soil_deep: Vec3,
        color_dust: Vec3,
        soil_line: f32,
        soil_blur: f32,
        soil_smear: f32,
        grain: f32,
        grain_scale: f32,
        speckle: f32,
        speckle_scale: f32,
        damp: f32,
        dust_film: f32,
        rim: f32,
        rim_power: f32,
        rough_face: f32,
        rough_soil: f32,
        birth_dust: f32,
        glow: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// One chunky irregular quad prism, hinged on its own origin. Not a growth field's usual unit
/// shape: x runs 0 on the hinge edge to 1 at the far edge (scaled by the reach), y 0 on the torn
/// underside to 1 on the dressed top face (the thickness), z -0.5..0.5 along the hinge (the
/// width). The hinge edge is one straight segment: it's a fracture, and a ragged one would rock
/// the plate on its corners. `shape`: edge_samples, ragged, chamfer, top_inset, tear.
fn slab_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let samples = (shape[0].round() as usize).clamp(6, 22);
    let ragged = shape[1].max(0.0);
    let chamfer = shape[2].clamp(0.0, 0.6);
    let inset = shape[3].clamp(0.0, 0.5);
    let tear = shape[4].clamp(0.0, 0.9);
    let seed = 4.1 + variant as f32 * 19.7;

    // The outline, walked from one hinge corner round to the other.
    let mut px = vec![0.0f32; samples];
    let mut pz = vec![0.0f32; samples];
    for i in 0..samples {
        let t = i as f32 / (samples - 1) as f32;
        let (mut x, mut z) = if t < 0.36 {
            (t / 0.36, -0.5)
        } else if t < 0.64 {
            (1.0, -0.5 + (t - 0.36) / 0.28)
        } else {
            (1.0 - (t - 0.64) / 0.36, 0.5)
        };
        // A jitter on each axis, not a push off the centre: that would round the corners off.
        x += (hash11(seed * 3.7 + i as f32 * 5.31) - 0.5) * ragged * 0.34;
        z += (hash11(seed * 9.13 + i as f32 * 2.87) - 0.5) * ragged * 0.3;
        // The two hinge corners are pinned.
        if i == 0 || i == samples - 1 {
            x = 0.0;
        }
        px[i] = x.max(0.0);
        pz[i] = z;
    }
    let cx = px.iter().sum::<f32>() / samples as f32;
    let cz = pz.iter().sum::<f32>() / samples as f32;

    // Three rings: torn bottom, shoulder, inset top.
    let shoulder_y = 1.0 - chamfer;
    let shrink = (inset * chamfer * 1.8).min(0.45);
    let mut by = vec![0.0f32; samples];
    let mut tx = vec![0.0f32; samples];
    let mut tz = vec![0.0f32; samples];
    for i in 0..samples {
        // The underside is ragged, except along the hinge, which stays flat on the floor.
        let hold = (px[i] / 0.3).min(1.0);
        by[i] = tear * hash11(seed * 13.9 + i as f32 * 7.13) * hold;
        tx[i] = lerp(px[i], cx, shrink);
        tz[i] = lerp(pz[i], cz, shrink);
    }

    let mut positions = Vec::with_capacity(samples * 18);
    let v = Vec3::new;
    for i in 0..samples {
        let j = (i + 1) % samples;
        // The flank: torn underside up to the shoulder.
        positions.extend_from_slice(&[v(px[i], by[i], pz[i]), v(px[i], shoulder_y, pz[i]), v(px[j], shoulder_y, pz[j])]);
        positions.extend_from_slice(&[v(px[i], by[i], pz[i]), v(px[j], shoulder_y, pz[j]), v(px[j], by[j], pz[j])]);
        // The bevel: shoulder out to the inset top rim.
        positions.extend_from_slice(&[v(px[i], shoulder_y, pz[i]), v(tx[i], 1.0, tz[i]), v(tx[j], 1.0, tz[j])]);
        positions.extend_from_slice(&[v(px[i], shoulder_y, pz[i]), v(tx[j], 1.0, tz[j]), v(px[j], shoulder_y, pz[j])]);
    }
    let bottom_y = tear * 0.5;
    for i in 0..samples {
        let j = (i + 1) % samples;
        // The top face, then the underside.
        positions.extend_from_slice(&[v(cx, 1.0, cz), v(tx[j], 1.0, tz[j]), v(tx[i], 1.0, tz[i])]);
        positions.extend_from_slice(&[v(cx, bottom_y, cz), v(px[i], by[i], pz[i]), v(px[j], by[j], pz[j])]);
    }
    GrowthGeometry::from_triangles(positions)
}

/// The plates' material (the reference's `createSlabMaterial`): solid stone, one face of each
/// wall.
fn slab_shape() -> ShapeDesc {
    let mut desc = shape_desc::<SlabU>("Stonespine slabs", Mesh::from(Triangle3d::default()), "abilities/stone/stonespine.wesl", include_str!("stonespine.wesl"), FxBlend::Opaque, true);
    desc.double_sided = false;
    desc
}

fn shape_numbers(s: &Settings) -> [f32; 5] {
    [s.edge_samples, s.ragged, s.chamfer, s.top_inset, s.tear]
}

/// The hinge's own measurements, which the growth field has never heard of.
#[derive(Clone, Copy)]
struct Hinge {
    thickness: f32,
    thickness_jitter: f32,
    angle: f32,
    jitter: f32,
    align: f32,
    shift: f32,
    heave: f32,
    burial: f32,
    retract: f32,
}

/// One plate as it stands this frame.
struct Frame {
    /// The point in the world the plate pivots about.
    hinge: Vec3,
    /// The flat bearing the far edge points along before the swing.
    tip: Vec3,
    /// The hinge line.
    axis: Vec3,
    /// The swing, radians.
    theta: f32,
    /// Hinge to far edge, the thickness and half the width, in metres.
    reach: f32,
    thick: f32,
    half: f32,
}

/// Works out one plate's frame (the reference's `SlabField._resolveFrame`). The growth field's
/// height is the plate's reach, its radius half the plate's width, its emergence the swing (with
/// the overshoot, so the plate rocks past its angle and back), and its position the plate's
/// site: the hinge sits `shift` reaches behind it.
fn resolve(field: &GrowthField, index: usize, now: f32, p: &GrowthParams, h: &Hinge) -> Frame {
    let jitter = p.randomness;
    let dice = field.dice_of(index);

    // Each plate's own bearing, blended toward the cast's heading as vectors (angles wrap).
    let bearing = dice.yaw * TAU;
    let mut tip = Vec3::new(bearing.cos(), 0.0, bearing.sin());
    let align = saturate(h.align);
    if align > 0.0 {
        tip.x = lerp(tip.x, p.direction.x, align);
        tip.z = lerp(tip.z, p.direction.z, align);
        tip.y = 0.0;
    }
    if tip.length_squared() < 1e-8 {
        tip = p.direction;
    }
    let tip = tip.normalize();

    // -(up × tip): the sign that makes a positive swing lift the far edge.
    let axis = Vec3::new(-tip.z, 0.0, tip.x);

    let reach = field.height_of(index, p);
    let half = field.radius_of(index, p);
    let thick = (h.thickness * (1.0 + dice.radius_roll * h.thickness_jitter * jitter)).max(0.01);

    let emerge = field.emergence_of(index, now, p);
    let settled = emerge.clamp(0.0, 1.0);

    let mut theta = h.angle * emerge.max(0.0) * (1.0 + dice.lean_roll * h.jitter * jitter);
    let retract = saturate(h.retract);
    if retract > 0.0 {
        theta *= 1.0 - saturate(retract * 1.6);
    }

    let mut hinge = field.position_of(index, p) - tip * (reach * h.shift);
    hinge.y += h.heave * emerge.max(0.0) - (1.0 - settled) * (thick + h.burial);
    if retract > 0.0 {
        hinge.y -= ease::in_cubic(retract) * (thick + p.sink_depth + h.heave);
    }

    Frame { hinge, tip, axis, theta: theta.max(0.0), reach, thick, half }
}

pub struct Stonespine {
    field: GrowthField,
    dust: ParticleId,
    grit: ParticleId,
    sand: ParticleId,
    dust_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    sand_emitter: RateEmitter,
    /// The emission being filled in: what one emission leaves, the next starts from (the
    /// reference's one scratch object).
    emit: Emit,
}

impl Stonespine {
    /// The growth field's measurements from the settings. Its `height` is the plate's reach and
    /// its `radius` half the plate's width across the hinge.
    fn growth(s: &Settings, c: &CastCtx, fx: &Fx) -> GrowthParams {
        GrowthParams {
            layout: GrowthLayout::Line,
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: c.length,
            width_near: s.width_near,
            width: s.width,
            width_curve: s.width_curve,
            front_bias: s.front_bias,
            clumping: s.clumping,
            scatter: s.scatter,
            cluster_radius: s.cluster_radius,
            height_near: s.reach_near,
            height: s.reach,
            height_curve: s.reach_curve,
            height_jitter: s.reach_jitter,
            min_height: s.min_reach,
            crown: s.crown,
            crown_power: s.crown_power,
            peak: s.peak,
            peak_width: s.peak_width,
            rubble: s.rubble,
            rubble_scale: s.rubble_scale,
            rubble_spread: s.rubble_spread,
            radius_near: s.plate_width,
            radius2: s.plate_width_far,
            radius_curve: s.plate_width_curve,
            radius_jitter: s.plate_width_jitter,
            min_radius: s.min_width,
            rise_time: s.rise_time,
            rise_overshoot: s.rise_overshoot,
            settle: s.settle,
            spring_rate: s.spring_rate,
            birth_scale: s.birth_scale,
            birth_fade: s.birth_fade,
            breach_at: s.breach_at,
            sink_depth: s.sink_depth,
            randomness: fx.g.randomness,
            ..growth_params()
        }
    }

    fn hinge(s: &Settings, retract: f32) -> Hinge {
        Hinge { thickness: s.thickness, thickness_jitter: s.thickness_jitter, angle: s.hinge_angle, jitter: s.hinge_jitter, align: s.hinge_align, shift: s.hinge_shift, heave: s.heave, burial: s.burial, retract }
    }

    /// Places every plate (the reference's `SlabField.update`): the unit prism scaled to metres,
    /// yawed so its +x lies along the plate's bearing, swung about the hinge line, and put where
    /// the hinge belongs.
    fn place(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, p: &GrowthParams, retract: f32) {
        let h = Self::hinge(s, retract);
        let birth_fade = p.birth_fade.max(0.02);
        let mut placed = Vec::with_capacity(self.field.count());
        let mut breaches = Vec::new();
        for i in 0..self.field.count() {
            let emerge = self.field.emergence_of(i, c.age, p);
            // Still buried: not drawn.
            if emerge < 0.0 {
                continue;
            }
            let f = resolve(&self.field, i, c.age, p, &h);
            let scale = lerp(p.birth_scale, 1.0, emerge.min(1.0));
            let yaw = Quat::from_axis_angle(Vec3::Y, (-f.tip.z).atan2(f.tip.x));
            let rotation = Quat::from_axis_angle(f.axis, f.theta) * yaw;
            let birth = saturate(1.0 - (c.age - self.field.dice_of(i).erupt_time) / birth_fade);
            placed.push(GrowthPlaced { index: i, position: f.hinge, rotation, scale: Vec3::new(f.reach, f.thick, f.half * 2.0) * scale, birth });

            // The moment the plate cracks the floor.
            if emerge > p.breach_at && self.field.breach(i) {
                breaches.push((i, f.hinge, f.half, f.reach));
            }
        }
        self.field.place(fx, &placed);
        for (index, position, half, reach) in breaches {
            self.breach_fx(s, c, fx, index, position, half, reach);
        }
    }

    /// A point on a plate's top face and the way rubble slides off it (the reference's
    /// `sampleTop`). `u`: 0 at the hinge, 1 at the far edge. The slide is the downhill tangent of
    /// the tilted face, which points back toward the hinge. Gives the swing too, or `None` while
    /// the plate is buried.
    fn sample_top(&self, index: usize, u: f32, now: f32, p: &GrowthParams, h: &Hinge) -> Option<(Vec3, Vec3, f32)> {
        if index >= self.field.count() || self.field.emergence_of(index, now, p) < 0.0 {
            return None;
        }
        let f = resolve(&self.field, index, now, p, h);
        let (sin, cos) = f.theta.sin_cos();
        let along = f.reach * saturate(u);
        let mut point = f.hinge + f.tip * (along * cos - f.thick * sin);
        point.y += along * sin + f.thick * cos;
        let mut slide = (f.tip * -cos).with_y(-sin);
        if slide.length_squared() < 1e-8 {
            slide = Vec3::NEG_Y;
        }
        Some((point, slide.normalize(), f.theta))
    }

    /// The palette and every shading control, and the three particle systems' looks.
    fn sync_uniforms(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let (disrupt_region, disrupt_power, disrupt_shard) = growth_disrupt_uniforms(fx);
        SlabU {
            color_face: s.color_face,
            color_flank: s.color_flank,
            color_soil: s.color_soil,
            color_soil_deep: s.color_soil_deep,
            color_dust: s.color_dust,
            soil_line: s.soil_line,
            soil_blur: s.soil_blur,
            soil_smear: s.soil_smear,
            grain: s.grain * g.shader_intensity,
            grain_scale: s.grain_scale * g.noise_frequency,
            speckle: s.speckle * g.shader_intensity,
            speckle_scale: s.speckle_scale * g.noise_frequency,
            damp: s.damp,
            dust_film: s.dust_film,
            rim: s.rim * g.fresnel,
            rim_power: s.rim_power,
            rough_face: s.rough_face,
            rough_soil: s.rough_soil,
            birth_dust: s.birth_dust,
            glow: s.glow * g.glow,
            disrupt_region,
            disrupt_power,
            disrupt_shard,
        }
        .set(fx.shapes.get_mut(self.field.shape()));
        self.field.sync_geometry(&shape_numbers(s));

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;

        let sand = fx.particles.sys(self.sand);
        sand.set_gradient(s.color_sand_a, s.color_sand_b, s.color_sand_c, Some(s.color_sand_d));
        sand.u.gravity = Vec3::new(0.0, s.sand_fall, 0.0);
        sand.u.size_scale = s.sand_size * g.particle_size * 7.0;
        sand.u.life_scale = s.sand_lifetime * 0.5 * g.particle_lifetime;
        sand.u.speed_scale = s.sand_speed * g.particle_speed;
        sand.u.opacity = g.opacity;
        sand.u.turbulence = s.sand_turbulence * g.turbulence;
    }

    /// The seam opening: a puff of dust out of the crack, chips off the lip, a fracture mark and
    /// a ring hugging the ground. It lands on the hinge line: the gap the plate left.
    fn breach_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, index: usize, position: Vec3, half: f32, reach: f32) {
        let g = fx.g;
        let pos = position.with_y(0.06);

        let e = &mut self.emit;
        e.position = pos;
        e.radius = half * 0.9;
        e.direction = Some((c.direction * 0.25).with_y(1.0).normalize());
        e.speed = s.grit_speed;
        e.speed_variance = 0.75;
        e.spread = 0.8;
        e.inherit = None;
        e.anchor = None;
        e.size = 0.11;
        e.size_variance = 0.7;
        e.life = s.grit_lifetime;
        e.life_variance = 0.45;
        e.spin = 8.0;
        e.tint = None;
        fx.emit(self.grit, (s.breach_grit * g.particle_count).round() as usize, *e);

        e.radius = half * 1.2;
        e.direction = Some(Vec3::Y);
        e.speed = s.dust_speed;
        e.speed_variance = 0.7;
        e.spread = 1.0;
        e.size = 0.75;
        e.size_variance = 0.5;
        e.life = s.dust_lifetime * 0.8;
        e.spin = 0.4;
        fx.emit(self.dust, (s.breach_dust * g.particle_count).round() as usize, *e);

        // Only a share of the plates mark the floor: forty fracture marks on one another would
        // be one flat black smear.
        if hash11(index as f32 * 7.31 + 1.7) < 0.55 {
            fx.decal(
                DecalType::Crack,
                pos,
                DecalOptions { radius: s.crack_radius * (0.7 + reach * 0.12), life: s.crack_life, width: s.crack_width, intensity: s.crack_intensity, color_a: Some(s.color_crack), color_b: Some(s.color_crack_edge), height: 0.014, ..default() },
            );
        }
        if hash11(index as f32 * 3.97 + 11.3) < 0.4 {
            fx.decal(DecalType::DustRing, pos, DecalOptions { radius: s.ring_radius, life: s.ring_life, intensity: 0.8, color_a: Some(s.color_ring_a), color_b: Some(s.color_ring_b), height: 0.018, ..default() });
        }
    }

    /// What the field sheds as it goes: dust and chips along the travelling front, and sand
    /// running downhill off the plates that are already over. `scale`: 0..1, thinned out once
    /// the field is only standing.
    fn field_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32, p: &GrowthParams, h: &Hinge) {
        let g = fx.g;
        let reach = if c.phase == CastPhase::Travel { c.u.max(0.02) } else { 1.0 };

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            let e = &mut self.emit;
            e.position = c.point_at(fx.rand() * reach).with_y(0.12);
            e.radius = lerp(s.width_near, s.width, reach) * 0.9;
            e.direction = Some(Vec3::Y);
            e.speed = s.dust_speed;
            e.speed_variance = 0.7;
            e.spread = 1.0;
            e.inherit = None;
            e.anchor = None;
            e.size = 0.9;
            e.size_variance = 0.5;
            e.life = s.dust_lifetime;
            e.life_variance = 0.4;
            e.spin = 0.4;
            e.tint = None;
            fx.emit(self.dust, dust_count, *e);
        }

        let grit_count = (self.grit_emitter.tick(dt, s.grit_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if grit_count > 0 {
            let e = &mut self.emit;
            e.position = c.point_at(fx.rand() * reach).with_y(0.08);
            e.radius = lerp(s.width_near, s.width, reach) * 0.7;
            e.direction = Some((c.direction * 0.3).with_y(1.0).normalize());
            e.speed = s.grit_speed;
            e.speed_variance = 0.75;
            e.spread = 0.85;
            e.size = 0.1;
            e.life = s.grit_lifetime;
            e.spin = 9.0;
            fx.emit(self.grit, grit_count, *e);
        }

        // Rubble sliding off the top faces.
        let mut sand_count = (self.sand_emitter.tick(dt, s.sand_rate * scale, g) as f32 * g.particle_count).round() as usize;
        let live = self.field.count();
        if sand_count > 0 && live > 0 {
            let batches = sand_count.min(SAND_BATCHES);
            let per = sand_count.div_ceil(batches);
            self.emit.speed_variance = 0.6;
            self.emit.spread = 0.45;
            self.emit.size = 0.09;
            self.emit.size_variance = 0.6;
            self.emit.life = s.sand_lifetime;
            self.emit.life_variance = 0.5;
            self.emit.spin = 0.0;
            while sand_count > 0 {
                let index = (fx.rand() * live as f32).floor() as usize;
                let u = fx.rand_range(0.25, 1.0);
                // A plate that has barely moved has nothing to shed: the slope is the permission.
                if let Some((point, slide, theta)) = self.sample_top(index, u, c.age, p, h)
                    && theta > 0.12
                {
                    self.emit.position = point;
                    self.emit.radius = 0.12;
                    self.emit.direction = Some(slide);
                    self.emit.speed = s.sand_speed * (0.4 + theta.min(FRAC_PI_2).sin());
                    fx.emit(self.sand, per.min(sand_count), self.emit);
                }
                sand_count = sand_count.saturating_sub(per);
            }
        }
    }
}

impl Ability for Stonespine {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // (The first shapes are the reference's defaults; `sync_geometry` remakes them from the
        // spell's settings on the first frame.)
        let field = GrowthField::new(fx, GrowthOptions { variants: SLAB_VARIANTS, capacity: MAX_SLABS, render_order: 2.0, ..GrowthOptions::new(Box::new(slab_geometry), slab_shape(), &[12.0, 0.3, 0.18, 0.16, 0.36]) });

        // The rolling ground dust: not additive, so it hides what's behind it.
        let dust = fx.particles.get("stonespine.dust", ParticleOptions { capacity: 2600, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.1;
        u.end_size = 3.6;
        u.size_in = 0.12;
        u.fade_in = 0.15;
        u.fade_out = 0.32;

        // Chips thrown out of the seam, lit by the scene.
        let grit = fx.particles.get("stonespine.grit", ParticleOptions { capacity: 2000, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.24;
        u.end_size = 0.85;
        u.fade_out = 0.7;

        // The fine stuff that slides off the tilted top faces.
        let sand = fx.particles.get("stonespine.sand", ParticleOptions { capacity: 2200, shape: ParticleShape::Soft, additive: false, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(sand).u;
        u.drag = 1.2;
        u.end_size = 0.5;
        u.size_in = 0.06;
        u.fade_in = 0.05;
        u.fade_out = 0.45;

        Stonespine { field, dust, grit, sand, dust_emitter: RateEmitter::default(), grit_emitter: RateEmitter::default(), sand_emitter: RateEmitter::default(), emit: Emit::default() }
    }

    fn instance_count(&self) -> usize {
        self.field.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.2)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.sink_delay + s.sink_time).max(0.2)
    }

    /// Stone doesn't gutter: a slow settle on the dust's light.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.92 + 0.08 * (c.age * 4.1).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.grit_emitter.reset();
        self.sand_emitter.reset();

        // The cast's dice: which plate goes where and which way each one falls.
        self.field.plant(fx, s.slab_count.round().max(0.0) as usize, s.cluster_share);
        self.sync_uniforms(s, fx);
        let p = Self::growth(s, c, fx);
        self.place(s, c, fx, &p, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_uniforms(s, fx);
        let p = Self::growth(s, c, fx);
        self.field.trigger_up_to(c.age, c.u, s.rise_stagger, s.front_bias, false);
        self.place(s, c, fx, &p, 0.0);
        self.field_fx(s, c, fx, dt, 1.0, &p, &Self::hinge(s, 0.0));

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // Everything still buried goes now, the ring at the far end included.
        self.field.trigger_up_to(c.age, 1.0, s.rise_stagger, s.front_bias, true);

        fx.burst(
            BurstMode::Earth,
            c.point_at(1.0).with_y(0.5),
            BurstOptions { radius: s.burst_size * 0.3, end_radius: s.burst_size * g.explosion_intensity, life: 1.0, intensity: s.burst_intensity, opacity: 0.9, fresnel: 1.1, displace: 0.7, squash: 0.7, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        let end = c.point_at(1.0);
        fx.decal(DecalType::Shockwave, end, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.7, width: 0.07, intensity: 0.85, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });
        fx.decal(DecalType::Crack, end, DecalOptions { radius: s.crack_radius * 2.6, life: s.crack_life * 1.4, width: s.crack_width, intensity: s.crack_intensity * 1.3, color_a: Some(s.color_crack), color_b: Some(s.color_crack_edge), height: 0.014, ..default() });

        let e = &mut self.emit;
        e.position = end.with_y(0.4);
        e.radius = s.cluster_radius * 0.8;
        e.direction = Some(Vec3::Y);
        e.speed = s.grit_speed * 1.8;
        e.speed_variance = 0.8;
        e.spread = 0.9;
        e.inherit = None;
        e.anchor = None;
        e.size = 0.15;
        e.size_variance = 0.8;
        e.life = s.grit_lifetime * 1.4;
        e.life_variance = 0.5;
        e.spin = 11.0;
        e.tint = None;
        fx.emit(self.grit, (s.burst_grit * g.particle_count).round() as usize, *e);

        e.speed = s.dust_speed * 2.6;
        e.spread = 1.0;
        e.size = 1.6;
        e.life = s.dust_lifetime * 1.4;
        e.spin = 0.5;
        fx.emit(self.dust, (s.burst_dust * g.particle_count).round() as usize, *e);

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.4 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.sync_uniforms(s, fx);

        // `t` runs 0..1 while the field stands, then 1..2 while it falls back.
        let retract = if c.phase == CastPhase::Fade { saturate((c.fade_time - s.sink_delay) / s.sink_time.max(0.05)) } else { 0.0 };
        let p = Self::growth(s, c, fx);
        self.place(s, c, fx, &p, retract);

        // The field keeps trickling while it stands and stops as it drops back: plates that are
        // flat have no slope for anything to run down.
        if retract < 0.7 {
            self.field_fx(s, c, fx, dt, (if t <= 1.0 { 0.45 } else { 0.2 }) * (1.0 - retract), &p, &Self::hinge(s, retract));
        }
        c.position = c.point_at(1.0);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.field.clear(fx);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Stonespine>("stonespine");
}
