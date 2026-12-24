//! Obsidian Bloom: a ring of volcanic glass opening out of the floor (the reference's
//! `ObsidianAbility`). The heat front runs out to the zone and the floor vitrifies behind it; the
//! blades punch up from the centre outward, leaning out from the middle; they stand and glint;
//! then they break into flakes of the same glass.
//!
//! The blades aren't faceted: glass breaks along smooth curved shells that meet in razor edges,
//! with rib marks spreading from where each face was struck. All of that is in the mesh
//! (`conchoidal`); the material is near-black, nearly mirror-smooth, white at the silhouette.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::math::{ease, hash11, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Obsidian as Settings, SpellbookSettings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::growth_field::{Breach, GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams, growth_params, growth_disrupt_uniforms};
use crate::vfx::shatter_field::{ShatterField, ShatterLayout, ShatterLook, ShatterOptions, ShatterParams};

/// The most blades in one bloom.
const MAX_SHARDS: usize = 120;
/// Distinct blade outlines.
const VARIANTS: usize = 3;
/// Distinct flake outlines.
const FLAKE_VARIANTS: usize = 2;

fx_uniforms! {
    pub struct ObsidianU {
        color_glass: Vec3,
        color_deep: Vec3,
        color_sheen: Vec3,
        color_bleed: Vec3,
        color_heat: Vec3,
        fresnel: f32,
        fresnel_power: f32,
        glint: f32,
        glint_sharp: f32,
        bleed: f32,
        bleed_power: f32,
        heat: f32,
        heat_band: f32,
        banding: f32,
        band_scale: f32,
        emission: f32,
        glass_rough: f32,
        glass_metal: f32,
        opacity: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// A shard's shape numbers: sides, rings, arc, taper, tip_curve, tip_rise, bulge, dish,
/// dish_bias, dish_stretch, ripple, ripple_pitch, shear, chip.
const BLADE_SHAPE: [f32; 14] = [6.0, 5.0, 3.0, 0.14, 1.7, 0.15, 0.22, 0.3, 0.18, 1.35, 0.045, 2.6, 0.32, 0.3];
/// A flake: two or three broad shells, almost no taper, a deep dish (variant 0; the sides go up
/// by one a variant).
const FLAKE_SHAPE: [f32; 14] = [4.0, 3.0, 3.0, 0.55, 0.9, 0.3, 0.1, 0.55, 0.3, 1.1, 0.06, 2.2, 0.1, 0.5];

/// A shard of volcanic glass on a growth field's unit shape (footprint within 0.5 of the axis on
/// y = 0, the point at y = 1): a conchoidal fracture, in the mesh.
///
/// Each of the `sides` faces is a grid, `arc` by `rings`, and each vertex inside it is pushed
/// inward by `dish`, weighted by `sin(pi u)` across the face so the push is nothing at both
/// edges: curved faces meeting in sharp edges. The dish is deepest one radius from the point the
/// face was struck at (`u = 0.5, v = dish_bias`) and shallows past it, and the rib marks are
/// rings about that same point. Each face owns its vertices, so smooth normals average inside a
/// face and never across an edge. The radius at each height is worked out per bearing, not per
/// face, so the two faces meeting at an edge agree there.
fn conchoidal(seed: f32, shape: &[f32]) -> (Vec<Vec3>, Vec<u32>) {
    let sides = (shape[0].round() as usize).clamp(4, 9);
    let rings = (shape[1].round() as usize).clamp(2, 8);
    let arc = (shape[2].round() as usize).clamp(2, 6);
    let taper = shape[3].clamp(0.01, 0.9);
    let tip_curve = shape[4].max(0.2);
    let tip_rise = shape[5].clamp(0.01, 0.6);
    let bulge = shape[6].clamp(0.0, 1.0);
    let dish = shape[7].clamp(0.0, 0.95);
    let dish_bias = shape[8].clamp(0.0, 1.0);
    let dish_stretch = shape[9].max(0.1);
    let ripple = shape[10].clamp(0.0, 0.4);
    let ripple_pitch = shape[11].max(0.0);
    let shear = shape[12];
    let chip = shape[13].clamp(0.0, 1.0);

    // Where the faces hand over to the point.
    let cap_base = 1.0 - tip_rise;

    // The bearings, jittered once and shared by every ring.
    let mut angles = vec![0.0f32; sides + 1];
    for k in 0..sides {
        let wobble = (hash11(seed * 3.13 + k as f32 * 7.7) - 0.5) * (TAU / sides as f32) * 0.55;
        angles[k] = (k as f32 / sides as f32) * TAU + wobble;
    }
    angles[sides] = angles[0] + TAU;

    // The radius at every (ring, bearing).
    let row = sides + 1;
    let mut radial = vec![0.0f32; (rings + 1) * row];
    let mut widest = 1e-6f32;
    for j in 0..=rings {
        let v = (j as f32 / rings as f32) * cap_base;
        let body = taper + (1.0 - taper) * (1.0 - v).powf(tip_curve);
        let swell = 1.0 + bulge * (PI * v).sin();
        let base = 0.5 * body * swell;
        for k in 0..sides {
            let r = base * (1.0 + (hash11(seed * 11.1 + k as f32 * 13.7 + j as f32 * 3.9) - 0.5) * chip);
            radial[j * row + k] = r;
            widest = widest.max(r);
        }
        radial[j * row + sides] = radial[j * row];
    }
    // The widest point of the blade is exactly the unit footprint.
    let norm = 0.5 / widest;
    for r in &mut radial {
        *r *= norm;
    }

    // A point on face `f` at height `v` and `u` across it.
    let point = |f: usize, j: usize, v: f32, u: f32, phase: f32| {
        let row_a = radial[j * row + f];
        let row_b = radial[j * row + f + 1];
        let dv = (v - dish_bias) * dish_stretch;
        let across = (PI * u).sin();
        let du = (u - 0.5) * 2.0;
        let d = (du * du + dv * dv).sqrt();
        // Deepest one radius out from the blow, shallowing beyond it.
        let bow = d * (1.0 - d).exp() * across;
        let rib = ripple * ((d * ripple_pitch + phase) * TAU).sin() * across;
        let angle = lerp(angles[f], angles[f + 1], u) + shear * v;
        let r = (lerp(row_a, row_b, u) * (1.0 - dish * bow - rib)).max(0.004);
        Vec3::new(angle.cos() * r, v, angle.sin() * r)
    };

    let mut positions: Vec<Vec3> = Vec::new();
    let mut index: Vec<u32> = Vec::new();

    // The faces.
    for f in 0..sides {
        let first = positions.len() as u32;
        let phase = hash11(seed * 23.9 + f as f32 * 5.3);
        for j in 0..=rings {
            let v = (j as f32 / rings as f32) * cap_base;
            for i in 0..=arc {
                positions.push(point(f, j, v, i as f32 / arc as f32, phase));
            }
        }
        let stride = (arc + 1) as u32;
        for j in 0..rings as u32 {
            for i in 0..arc as u32 {
                let v0 = first + j * stride + i;
                let v1 = v0 + 1;
                let v2 = v0 + stride;
                let v3 = v2 + 1;
                index.extend_from_slice(&[v0, v1, v2, v1, v3, v2]);
            }
        }
    }

    // The point, with vertices of its own: the join to the faces is a hard edge.
    let apex = positions.len() as u32;
    positions.push(Vec3::new((hash11(seed * 31.7) - 0.5) * taper * 0.5, 1.0, (hash11(seed * 37.1) - 0.5) * taper * 0.5));
    let cap_first = positions.len() as u32;
    let mut cap_count = 0u32;
    for f in 0..sides {
        let phase = hash11(seed * 23.9 + f as f32 * 5.3);
        // `arc` steps, not one more: the last is the next face's first, so the ring closes.
        for i in 0..arc {
            positions.push(point(f, rings, cap_base, i as f32 / arc as f32, phase));
            cap_count += 1;
        }
    }
    for i in 0..cap_count {
        index.extend_from_slice(&[apex, cap_first + i, cap_first + (i + 1) % cap_count]);
    }
    (positions, index)
}

fn blade_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let (positions, indices) = conchoidal(4.7 + variant as f32 * 19.3, shape);
    GrowthGeometry { positions, normals: None, extra: None, indices }.with_smooth_normals()
}

/// A flake of the same glass, for the break: the same shape with the proportions of something
/// that came off a face.
fn flake_mesh(variant: usize) -> Mesh {
    let mut shape = FLAKE_SHAPE;
    shape[0] += variant as f32;
    let (positions, indices) = conchoidal(71.3 + variant as f32 * 13.9, &shape);
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.iter().map(|p| p.to_array()).collect::<Vec<_>>());
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The glass (the reference's `createObsidianMaterial`): see-through as it breaks, and still
/// hiding what's behind it.
fn obsidian_shape() -> ShapeDesc {
    let mut desc = shape_desc::<ObsidianU>("Obsidian blades", Mesh::from(Triangle3d::default()), "abilities/stone/obsidian.wesl", include_str!("obsidian.wesl"), FxBlend::Blend, true);
    desc.double_sided = false;
    desc.depth_write = true;
    desc
}

fn shape_numbers(s: &Settings) -> [f32; 14] {
    [s.face_sides, s.face_rings, s.face_arc, s.tip_taper, s.tip_curve, s.tip_rise, s.bulge, s.dish, s.dish_bias, s.dish_stretch, s.ripple, s.ripple_pitch, s.shear, s.chip]
}

pub struct Obsidian {
    field: GrowthField,
    flakes: ShatterField,
    /// The vitrified floor.
    glaze: GroundField,
    chips: ParticleId,
    ash: ParticleId,
    glints: ParticleId,
    glint_emitter: RateEmitter,
    /// Rolled a cast, so two blooms don't glaze the floor the same.
    seed: f32,
    /// The age the bloom was let go at, or -1.
    bloom_at: f32,
    /// Set at the break.
    broke: bool,
    /// The cast's light this frame, as a factor.
    shimmer: f32,
    /// The emission being filled in: what one emission leaves, the next starts from (the
    /// reference's one scratch object).
    emit: Emit,
}

impl Obsidian {
    /// The zone's radius in metres.
    fn radius(s: &Settings) -> f32 {
        s.zone_radius.max(0.1)
    }

    /// The zone's centre, on the floor.
    fn centre(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// 0..1 through the ring opening.
    fn bloom(&self, s: &Settings, c: &CastCtx) -> f32 {
        if self.bloom_at < 0.0 {
            return 0.0;
        }
        saturate((c.age - self.bloom_at) / s.bloom_time.max(0.02))
    }

    /// 0..1 through the break, once the fade has started.
    fn broken(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / s.break_time.max(0.02))
    }

    /// The light is the magma, not the glass: it comes up with the bloom and is gone well before
    /// the hold ends, so the standing blades are lit by the scene.
    fn shimmer(&self, s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return 0.25 + 0.35 * c.u;
        }
        let bloom = self.bloom(s, c);
        let cool = saturate((c.age - self.bloom_at - s.bloom_time) / (s.birth_fade * 3.0).max(0.05));
        (bloom * (1.0 - ease::in_quad(cool))).max(0.05)
    }

    fn growth(s: &Settings, c: &CastCtx, fx: &Fx) -> GrowthParams {
        let radius = Self::radius(s);
        GrowthParams {
            layout: GrowthLayout::Zone,
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: c.length,
            centre: Some(Self::centre(c)),
            radius: radius * s.ring_outer,
            inner_radius: (radius * s.ring_outer).min(radius * s.ring_inner),
            radial_curve: s.radial_curve,
            radial_jitter: s.radial_jitter,
            angle_jitter: s.angle_jitter,
            cluster_radius: s.cluster_radius,
            height_near: s.height_near,
            height: s.blade_height,
            height_curve: s.height_curve,
            height_jitter: s.height_jitter,
            crown: s.crown,
            crown_power: s.crown_power,
            peak: s.peak,
            rubble: s.rubble,
            rubble_scale: s.rubble_scale,
            rubble_spread: s.rubble_spread,
            radius_near: s.blade_radius,
            radius2: s.blade_radius2,
            radius_curve: s.radius_curve,
            radius_jitter: s.radius_jitter,
            lean: s.lean,
            lean_jitter: s.lean_jitter,
            lean_ramp: s.lean_ramp,
            lean_outward: s.lean_outward,
            lean_forward: Some(s.lean_forward),
            twist: s.twist,
            tilt: s.tilt,
            rise_time: s.rise_time,
            rise_overshoot: s.rise_overshoot,
            settle: s.settle,
            spring_rate: s.spring_rate,
            emerge_sink: s.emerge_sink,
            birth_scale: s.birth_scale,
            birth_fade: s.birth_fade,
            breach_at: s.breach_at,
            sink_depth: s.sink_depth,
            randomness: fx.g.randomness,
            ..growth_params()
        }
    }

    fn shatter(s: &Settings, c: &CastCtx, fx: &Fx) -> ShatterParams {
        ShatterParams {
            layout: ShatterLayout::Zone,
            origin: Some(c.origin),
            direction: Some(c.direction),
            side: Some(c.side),
            length: c.length,
            centre: Some(Self::centre(c)),
            radius: Self::radius(s) * s.ring_outer,
            spawn_radius: s.flake_spawn_radius,
            spawn_height: s.flake_spawn_height,
            speed: s.flake_speed,
            speed_jitter: s.flake_speed_jitter,
            spread: s.flake_spread,
            up_bias: s.flake_up,
            inherit: None,
            inherit_scale: 1.0,
            gravity: s.flake_gravity,
            drag: s.flake_drag,
            size: s.flake_size,
            size_jitter: s.flake_jitter,
            shrink: s.flake_shrink,
            shrink_power: s.flake_shrink_power,
            spin: s.flake_spin,
            spin_jitter: s.flake_spin_jitter,
            lifetime: s.flake_life,
            floor: s.flake_floor,
            floor_spin: s.flake_floor_spin,
            randomness: fx.g.randomness,
            ..default()
        }
    }

    /// The glaze: `grow`, 0..1, spreading outward; `fade`, 0..1, over the lot.
    fn glaze(&self, s: &Settings, c: &CastCtx, fx: &Fx, grow: f32, fade: f32) -> GroundParams {
        let g = fx.g;
        GroundParams {
            centre: Some(Self::centre(c)),
            // The field's own +z is downrange, so its turn is the cast's bearing.
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.glaze_height,
            radius: Self::radius(s) * s.glaze_span.max(0.05),
            grow,
            recede: 0.0,
            fade,
            seed: self.seed,
            edge: s.glaze_edge,
            ragged: s.glaze_ragged,
            ragged_scale: s.glaze_ragged_scale,
            warp: s.glaze_warp,
            relief: s.glaze_relief,
            normal_step: s.glaze_normal_step,
            ambient: s.glaze_ambient,
            wrap: s.glaze_wrap,
            specular: s.glaze_specular,
            gloss: s.glaze_gloss,
            parallax: s.glaze_parallax,
            detail: s.glaze_detail,
            flow: s.glaze_flow,
            sharp: s.glaze_sharp,
            additive: false,
            emissive: s.glaze_emissive * g.glow,
            opacity: s.glaze_opacity,
            color_base: s.color_glaze_base,
            color_edge: s.color_glaze_edge,
            color_glow: s.color_glaze_glow,
            color_deep: s.color_glaze_deep,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        }
    }

    /// The three particle systems' looks, the flakes' look and the glass. `fade`: 0..1 on the
    /// blades' opacity.
    fn sync_looks(&mut self, s: &Settings, fx: &mut Fx, fade: f32) {
        let g = fx.g;

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = s.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = s.chip_lifetime * 0.5 * g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;

        let ash = fx.particles.sys(self.ash);
        ash.set_gradient(s.color_ash_a, s.color_ash_b, s.color_ash_c, Some(s.color_ash_d));
        ash.u.gravity = Vec3::new(0.0, s.ash_rise, 0.0);
        ash.u.size_scale = s.ash_size * g.particle_size;
        ash.u.life_scale = s.ash_lifetime * 0.5 * g.particle_lifetime;
        ash.u.speed_scale = s.ash_speed * g.particle_speed;
        ash.u.opacity = s.ash_opacity * g.opacity;
        ash.u.turbulence = 0.4 * g.turbulence;

        let glints = fx.particles.sys(self.glints);
        glints.set_gradient(s.color_glint_a, s.color_glint_b, s.color_glint_c, Some(s.color_glint_d));
        glints.u.gravity = Vec3::new(0.0, s.glint_rise, 0.0);
        glints.u.size_scale = s.glint_size * g.particle_size * 7.0;
        glints.u.life_scale = s.glint_lifetime * 0.5 * g.particle_lifetime;
        glints.u.speed_scale = g.particle_speed;
        glints.u.opacity = g.opacity;
        glints.u.glow = s.glint * 0.4 * g.glow;

        self.flakes.sync(&ShatterLook {
            color_a: Some(s.color_flake_a),
            color_b: Some(s.color_flake_b),
            color_edge: Some(s.color_flake_edge),
            color_scene: Some(s.color_flake_scene),
            opacity: s.flake_opacity * g.opacity,
            glow: s.flake_glow * g.glow,
            rim: s.flake_rim,
            rim_power: s.flake_rim_power,
            shade: s.flake_shade,
            ambient: s.flake_ambient,
            fade_start: s.flake_fade_start,
            soft: s.flake_soft,
            scene_mix: s.flake_scene_mix,
            refract: s.flake_refract,
            saturation: s.flake_saturation,
        });

        let (disrupt_region, disrupt_power, disrupt_shard) = growth_disrupt_uniforms(fx);
        ObsidianU {
            color_glass: s.color_glass,
            color_deep: s.color_deep,
            color_sheen: s.color_sheen,
            color_bleed: s.color_bleed,
            color_heat: s.color_heat,
            fresnel: s.fresnel * g.shader_intensity,
            fresnel_power: s.fresnel_power,
            glint: s.glint * g.glow,
            glint_sharp: s.glint_sharp,
            bleed: s.bleed * g.shader_intensity,
            bleed_power: s.bleed_power,
            heat: s.heat * g.glow,
            heat_band: s.heat_band,
            banding: s.banding * g.shader_intensity,
            band_scale: s.band_scale * g.noise_frequency,
            emission: s.emission * g.glow,
            glass_rough: s.glass_rough,
            glass_metal: s.glass_metal,
            opacity: s.glass_opacity * g.opacity * fade,
            disrupt_region,
            disrupt_power,
            disrupt_shard,
        }
        .set(fx.shapes.get_mut(self.field.shape()));
    }

    /// A blade breaking the surface: chips, ash, and one glint at the tip while it is still its
    /// own light.
    fn on_breach(&mut self, s: &Settings, fx: &mut Fx, breach: &Breach) {
        let g = fx.g;
        let e = &mut self.emit;
        e.position = breach.position.with_y(0.05);
        e.radius = breach.radius * 1.4;
        e.direction = Some(Vec3::Y);
        e.speed = s.chip_speed;
        e.speed_variance = 0.8;
        e.spread = 0.75;
        e.inherit = None;
        e.anchor = None;
        e.size = 0.1;
        e.size_variance = 0.7;
        e.life = s.chip_lifetime;
        e.life_variance = 0.5;
        e.spin = 9.0;
        e.tint = None;
        fx.emit(self.chips, (s.breach_chips * g.particle_count).round() as usize, *e);

        e.radius = breach.radius * 2.0;
        e.speed = s.ash_speed;
        e.spread = 0.9;
        e.size = 0.7;
        e.life = s.ash_lifetime;
        e.spin = 0.3;
        fx.emit(self.ash, (s.breach_ash * g.particle_count).round() as usize, *e);

        e.position = breach.position.with_y(breach.height * 0.85);
        e.radius = breach.radius * 0.6;
        e.speed = s.glint_speed;
        e.spread = 1.0;
        e.size = 0.08;
        e.life = s.glint_lifetime;
        e.spin = 0.0;
        fx.emit(self.glints, ((2.0 * g.particle_count).round() as usize).max(1), *e);
    }

    /// Sparkles off the standing glass, on the blades themselves.
    fn glint_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let count = (self.glint_emitter.tick(dt, s.glint_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let p = Self::growth(s, c, fx);
        let live = self.field.count().max(1);
        let pick = (fx.rand() * live as f32).floor() as usize % live;
        // (A field with nothing planted has no blade to read.)
        let (mut position, radius) = if pick < self.field.count() { (self.field.tip_of(pick, &p), self.field.radius_of(pick, &p)) } else { (Self::centre(c), 0.0) };
        position.y *= 0.55 + 0.45 * fx.rand();

        let e = &mut self.emit;
        e.position = position;
        e.radius = radius * 1.2;
        e.direction = Some(Vec3::Y);
        e.speed = s.glint_speed;
        e.speed_variance = 0.8;
        e.spread = 1.0;
        e.inherit = None;
        e.anchor = None;
        e.size = 0.07;
        e.size_variance = 0.8;
        e.life = s.glint_lifetime;
        e.life_variance = 0.6;
        e.spin = 0.0;
        e.tint = None;
        fx.emit(self.glints, count, *e);
    }

    /// The break: one burst of flakes, one jolt, one cloud of ash.
    fn shatter_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.flakes.burst(fx, c.age, (s.flakes * g.particle_count).round().max(0.0) as usize, 1.0, 0.0);

        let e = &mut self.emit;
        e.position = Self::centre(c).with_y((s.flake_spawn_height * 0.6).max(0.1));
        e.radius = Self::radius(s) * s.ring_outer;
        e.direction = Some(Vec3::Y);
        e.speed = s.chip_speed * 1.4;
        e.speed_variance = 0.85;
        e.spread = 1.0;
        e.inherit = None;
        e.anchor = None;
        e.size = 0.11;
        e.size_variance = 0.8;
        e.life = s.chip_lifetime * 1.2;
        e.life_variance = 0.55;
        e.spin = 12.0;
        e.tint = None;
        fx.emit(self.chips, (s.break_chips * g.particle_count).round() as usize, *e);

        e.speed = s.ash_speed * 1.6;
        e.size = 1.1;
        e.life = s.ash_lifetime;
        e.spin = 0.4;
        fx.emit(self.ash, (s.break_ash * g.particle_count).round() as usize, *e);

        fx.shake(s.break_shake * g.explosion_intensity);
    }

    /// Places the blades and answers the ones that broke the surface.
    fn update_field(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, retract: f32) {
        let p = Self::growth(s, c, fx);
        self.field.update(fx, c.age, &p, retract);
        for breach in self.field.take_breaches() {
            self.on_breach(s, fx, &breach);
        }
    }
}

impl Ability for Obsidian {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // (The first shapes are the reference's defaults; `sync_geometry` remakes them from the
        // spell's settings.)
        let field = GrowthField::new(fx, GrowthOptions { variants: VARIANTS, capacity: MAX_SHARDS, render_order: 2.0, ..GrowthOptions::new(Box::new(blade_geometry), obsidian_shape(), &BLADE_SHAPE) });
        let flakes = ShatterField::new(fx, flake_mesh, ShatterOptions { variants: FLAKE_VARIANTS, capacity: 192, render_order: 6.0, ..default() });
        // Darkened, reflective stone: what a floor looks like after glass was poured over it.
        // The heat is in its colours.
        let glaze = GroundField::new(fx, GroundOptions { mode: GroundMode::Wet, additive: false, render_order: Some(5.0), name: Some("obsidian.glaze".into()), ..default() });

        // Chips of glass, lit by the scene: dark against the flash.
        let chips = fx.particles.get("obsidian.chips", ParticleOptions { capacity: 1400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.3;
        u.end_size = 0.7;
        u.fade_out = 0.65;

        // Ash off the pour.
        let ash = fx.particles.get("obsidian.ash", ParticleOptions { capacity: 1000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(ash).u;
        u.drag = 1.8;
        u.end_size = 2.8;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.35;

        // The sun catching an edge: small and short-lived.
        let glints = fx.particles.get("obsidian.glints", ParticleOptions { capacity: 700, shape: ParticleShape::Soft, additive: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(glints).u;
        u.drag = 2.4;
        u.end_size = 0.1;
        u.size_in = 0.03;
        u.fade_in = 0.04;
        u.fade_out = 0.5;

        Obsidian { field, flakes, glaze, chips, ash, glints, glint_emitter: RateEmitter::default(), seed: 0.0, bloom_at: -1.0, broke: false, shimmer: 0.25, emit: Emit::default() }
    }

    fn instance_count(&self) -> usize {
        self.field.count() + self.flakes.count()
    }

    /// The bloom opening plus the hold.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.bloom_time + s.hold_time) * g.lifetime).max(0.1)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.1)
    }

    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        self.shimmer
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.glint_emitter.reset();
        self.bloom_at = -1.0;
        self.broke = false;
        self.seed = fx.rand() * 100.0;
        self.shimmer = self.shimmer(s, c);

        self.field.clear(fx);
        self.field.plant(fx, (s.shards.round().max(0.0) as usize).min(MAX_SHARDS), s.cluster_share);
        self.flakes.clear(fx);
        self.glaze.set_visible(fx, true);

        self.sync_looks(s, fx, 1.0);
        let glaze = self.glaze(s, c, fx, 0.0, 1.0);
        self.glaze.update(fx, &glaze);
        self.update_field(s, c, fx, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_looks(s, fx, 1.0);
        self.field.sync_geometry(&shape_numbers(s));
        self.update_field(s, c, fx, 0.0);
        let shatter = Self::shatter(s, c, fx);
        self.flakes.update(fx, c.age, &shatter);

        // The pour runs out ahead of the bloom, as far along as the front is.
        let glaze = self.glaze(s, c, fx, c.u, 1.0);
        self.glaze.update(fx, &glaze);

        fx.rumble(s.rumble * c.u, dt);
        self.shimmer = self.shimmer(s, c);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.bloom_at = c.age;
        self.broke = false;
        fx.shake(s.bloom_shake * fx.g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.4 * fx.g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        let bloom = self.bloom(s, c);
        let broke = Self::broken(s, c);

        // The blades keep their opacity until the break and then lose it fast.
        let solid = if broke <= 0.0 { 1.0 } else { 1.0 - ease::in_cubic(broke) };

        self.sync_looks(s, fx, solid);
        self.field.sync_geometry(&shape_numbers(s));

        // From the centre out, on the clock the ring opens on.
        self.field.trigger_radial(c.age, bloom, s.rise_stagger, false, true);
        self.update_field(s, c, fx, broke);

        if c.phase != CastPhase::Fade {
            self.broke = false;
        } else if !self.broke {
            self.broke = true;
            self.shatter_fx(s, c, fx);
        }
        let shatter = Self::shatter(s, c, fx);
        self.flakes.update(fx, c.age, &shatter);

        // The glaze outlives the glass: the floor stays vitrified through the fade and goes
        // with the cast.
        let fade = if c.phase == CastPhase::Fade { 1.0 - saturate(c.fade_time / self.fade_duration(s, fx.g)) } else { 1.0 };
        let glaze = self.glaze(s, c, fx, 1.0, fade);
        self.glaze.update(fx, &glaze);

        // The light sits at the middle of the ring, at blade height.
        c.position = Self::centre(c).with_y((s.blade_height * 0.5).max(0.2));

        self.glint_fx(s, c, fx, dt, solid * (0.35 + 0.65 * bloom));
        self.shimmer = self.shimmer(s, c);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.field.clear(fx);
        self.flakes.clear(fx);
        self.glaze.clear_marks();
        self.glaze.set_visible(fx, false);
        self.bloom_at = -1.0;
        self.broke = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Obsidian>("obsidian");
}
