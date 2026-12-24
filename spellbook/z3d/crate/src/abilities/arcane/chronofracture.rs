//! Chronofracture: panes of frozen time hung over the circle (the reference's
//! `ChronofractureAbility`). They open out of nothing over half a second, then stand completely
//! still (no drift, no shimmer, no turning) until, a fifth of a second before the end, hairline
//! fractures ink across every pane and they all break at once.
//!
//! Four things draw: the panes (one mesh of up to 28 quads with their own shader), one
//! refraction hull made of the same quads, the flakes of the break (a `ShatterField`, empty
//! until then), and a rune seal on the floor, inked while the panes assemble.
//!
//! A cast keeps nine dice a pane, a seed and two instants: where a pane hangs, how big it is
//! and which way it faces are worked out from the settings every frame.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::fx_uniforms;
use crate::math::lerp;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Chronofracture as Settings, SpellbookSettings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::distortion::{DistortionField, DistortionMode, DistortionOptions, DistortionParams, hull_mesh};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::shatter_field::{ShatterField, ShatterLayout, ShatterLook, ShatterOptions, ShatterParams};

/// The most panes: past this the circle stops reading as sheets hanging in the air.
const MAX_PANES: usize = 28;
/// Fragment shapes in the break: a sliver and a chip.
const SHARD_VARIANTS: usize = 2;
/// The most fragments in the air: `paneCount` times `shardsPerPane` is clamped into this.
const SHARD_CAPACITY: usize = 224;

fx_uniforms! {
    struct PaneU {
        color_glass: Vec3,
        color_ghost: Vec3,
        color_rim: Vec3,
        color_seam: Vec3,
        color_crack: Vec3,
        opacity: f32,
        glow: f32,
        frost: f32,
        frost_scale: f32,
        grain: f32,
        fringe: f32,
        fringe_offset: f32,
        rim: f32,
        rim_power: f32,
        border: f32,
        still: f32,
        still_speed: f32,
        soft: f32,
        seam_width: f32,
        seam_glow: f32,
        crack: f32,
        crack_arms: f32,
        crack_rings: f32,
        crack_width: f32,
        crack_glow: f32,
        fade: f32,
        global_glow: f32,
        shader_intensity: f32,
    }
}

/// The reference's `hash11`, in its own precision (so the flakes have the reference's shapes).
fn hash11(n: f64) -> f64 {
    let s = (n * 127.1).sin() * 43_758.545_312_3;
    s - s.floor()
}

/// One fragment, unit size: a flat polygon, because a pane breaks into flakes and a chunky
/// shard reads as rock.
fn shard_mesh(variant: usize) -> Mesh {
    let v = variant as f64;
    let sides = 3 + variant;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(sides);
    let mut indices: Vec<u32> = Vec::with_capacity((sides - 2) * 3);

    for i in 0..sides {
        let f = i as f64;
        let angle = (f / sides as f64) * std::f64::consts::TAU + v * 0.73;
        let radius = 0.34 + 0.66 * hash11(f * 3.71 + v * 11.13);
        positions.push([(angle.cos() * radius) as f32, (angle.sin() * radius) as f32, ((hash11(f * 7.19 + v * 5.31) - 0.5) * 0.12) as f32]);
    }
    for i in 1..sides - 1 {
        indices.extend_from_slice(&[0, i as u32, i as u32 + 1]);
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 0.0, 1.0]; sides]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// A pane's dice: nothing here has a unit.
#[derive(Clone, Copy, Default)]
struct Pane {
    /// 0..1 of a turn about the circle.
    angle: f32,
    /// 0..1, square-rooted so the band fills evenly.
    radial: f32,
    height_roll: f32,
    yaw_roll: f32,
    tilt_roll: f32,
    size_roll: f32,
    /// 0..1 of the stagger.
    delay_roll: f32,
    /// 0..10.
    seed: f32,
}

/// A pane as it stands this frame.
struct Placed {
    position: Vec3,
    right: Vec3,
    lift: Vec3,
    normal: Vec3,
    half: Vec2,
    open: f32,
    seed: f32,
}

/// The panes' mesh: one quad a pane, already placed. `uv` is the corner in metres from the
/// pane's centre, the extras are (normal, seed) and (half width, half height, open).
fn pane_mesh(panes: &[Placed]) -> Mesh {
    let n = panes.len().max(1);
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n * 4);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(n * 4);
    let mut facing: Vec<[f32; 4]> = Vec::with_capacity(n * 4);
    let mut size: Vec<[f32; 4]> = Vec::with_capacity(n * 4);
    let mut indices: Vec<u32> = Vec::with_capacity(n * 6);

    for (i, p) in panes.iter().enumerate() {
        for corner in 0..4 {
            let sx = if corner & 1 != 0 { 1.0 } else { -1.0 };
            let sy = if corner & 2 != 0 { 1.0 } else { -1.0 };
            positions.push((p.position + p.right * (sx * p.half.x) + p.lift * (sy * p.half.y)).to_array());
            uvs.push([sx * p.half.x, sy * p.half.y]);
            facing.push([p.normal.x, p.normal.y, p.normal.z, p.seed]);
            size.push([p.half.x, p.half.y, p.open, 0.0]);
        }
        let base = i as u32 * 4;
        indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
    }
    if panes.is_empty() {
        positions.extend_from_slice(&[[0.0; 3]; 4]);
        uvs.extend_from_slice(&[[0.0; 2]; 4]);
        facing.extend_from_slice(&[[0.0, 0.0, 1.0, 0.0]; 4]);
        size.extend_from_slice(&[[0.0; 4]; 4]);
        indices.extend_from_slice(&[0, 1, 2, 2, 1, 3]);
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(ATTRIBUTE_FX[0], facing);
    mesh.insert_attribute(ATTRIBUTE_FX[1], size);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

pub struct Chronofracture {
    panes: ShapeId,
    /// The same quads, bending what is behind them.
    hull: DistortionField,
    /// The break: empty until then.
    shatter: ShatterField,
    /// The seal on the floor.
    seal: GroundField,
    /// Dust that stopped when time did.
    motes: ParticleId,
    /// The sparks a pane throws as it locks, and the glitter of the break.
    glints: ParticleId,
    /// The heavy debris.
    chips: ParticleId,
    mote_emitter: RateEmitter,
    glint_emitter: RateEmitter,
    seed: f32,
    /// The cast's age when the last pane locked, and when they broke (-1 before).
    locked_at: f32,
    shatter_at: f32,
    dice: [Pane; MAX_PANES],
    live_count: usize,
    live_shards: usize,
    /// `lightHold` and the assembly's span, as last read (for the light).
    light_hold: f32,
    assemble_span: f32,
}

/// The centre of the circle, on the floor.
fn zone_centre(c: &CastCtx) -> Vec3 {
    c.point_at(1.0)
}

/// Seconds the panes take to open: scaled by `lifetime` as the impact phase is.
fn assemble_span(s: &Settings, g: &SpellbookSettings) -> f32 {
    (s.assemble_time * g.lifetime).max(0.02)
}

fn pane_count(s: &Settings) -> usize {
    (s.pane_count.round().max(0.0) as usize).min(MAX_PANES)
}

impl Chronofracture {
    /// Places every pane and rewrites the refraction hull to match. `age`: seconds since the
    /// panes started opening (under 0 before). Returns the panes drawn.
    fn place_panes(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, age: f32) -> usize {
        let g = fx.g;
        let count = pane_count(s);
        if count == 0 || age < 0.0 {
            fx.shapes.get_mut(self.panes).visible = false;
            self.hull.set_visible(fx, false);
            return 0;
        }
        self.hull.set_visible(fx, true);

        let centre = zone_centre(c);
        let span = assemble_span(s, &g);
        let stagger = s.assemble_stagger.clamp(0.0, 0.98);
        let open_span = (span * (1.0 - stagger)).max(0.02);
        let curve = s.assemble_curve.max(0.05);
        let jitter = g.randomness;

        let mut placed: Vec<Placed> = Vec::with_capacity(count);
        let mut hull_positions: Vec<[f32; 3]> = Vec::with_capacity(count * 4);
        let mut hull_normals: Vec<[f32; 3]> = Vec::with_capacity(count * 4);
        let mut hull_indices: Vec<u32> = Vec::with_capacity(count * 6);

        for (i, pane) in self.dice.iter().take(count).enumerate() {
            // Ease-in: a pane creeps apart and then snaps the last of the way.
            let raw = saturate((age - pane.delay_roll * stagger * span) / open_span);
            let open = raw.powf(curve);

            // Where it hangs.
            let bearing = pane.angle * TAU;
            let (sin, cos) = bearing.sin_cos();
            let radius = s.zone_radius * lerp(s.pane_inner, s.pane_reach, pane.radial);
            let mut position = centre + c.direction * (cos * radius) + c.side * (sin * radius);
            position.y = s.pane_height + pane.height_roll * s.pane_rise * jitter;

            // Which way it faces: radially outward, blended toward the cast's heading.
            let mut normal = c.direction * cos + c.side * sin;
            if normal.length_squared() < 1e-8 {
                normal = c.direction;
            }
            normal = normal.normalize().lerp(c.direction, 1.0 - saturate(s.pane_face_out));
            if normal.length_squared() < 1e-8 {
                normal = c.direction;
            }
            normal = normal.normalize();
            normal = Quat::from_axis_angle(Vec3::Y, pane.yaw_roll * s.pane_yaw * jitter) * normal;

            let mut right = Vec3::Y.cross(normal);
            if right.length_squared() < 1e-8 {
                right = Vec3::X;
            }
            right = right.normalize();

            normal = (Quat::from_axis_angle(right, pane.tilt_roll * s.pane_tilt * jitter) * normal).normalize();
            let lift = normal.cross(right).normalize();

            let scale = 1.0 + pane.size_roll * s.pane_size_jitter * jitter;
            let width = (s.pane_width * scale).max(0.02);
            let height = (width * s.pane_aspect).max(0.02);
            placed.push(Placed { position, right, lift, normal, half: Vec2::new(width * 0.5, height * 0.5), open, seed: pane.seed });

            // The same quad in the refraction hull. Only the open part refracts, so the warp
            // grows with the pane.
            let half_w = width * 0.5 * open;
            let half_h = height * 0.5;
            for corner in 0..4 {
                let sx = if corner & 1 != 0 { 1.0 } else { -1.0 };
                let sy = if corner & 2 != 0 { 1.0 } else { -1.0 };
                hull_positions.push((position + right * (sx * half_w) + lift * (sy * half_h)).to_array());
                hull_normals.push(normal.to_array());
            }
            let base = i as u32 * 4;
            hull_indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
        }

        let shape = fx.shapes.get_mut(self.panes);
        shape.set_mesh(pane_mesh(&placed));
        shape.visible = true;
        self.hull.set_hull(fx, &hull_positions, &hull_normals, &hull_indices);
        count
    }

    /// The panes' look and the hull's, every frame.
    fn sync_pane_look(&mut self, s: &Settings, fx: &mut Fx, crack: f32, fade: f32) {
        let g = fx.g;
        PaneU {
            color_glass: s.color_glass,
            color_ghost: s.color_ghost,
            color_rim: s.color_rim,
            color_seam: s.color_seam,
            color_crack: s.color_crack,
            opacity: s.pane_opacity * g.opacity,
            glow: s.pane_glow * g.glow,
            frost: s.frost * g.noise_strength,
            frost_scale: s.frost_scale * g.noise_frequency,
            grain: s.grain,
            fringe: s.fringe,
            fringe_offset: s.fringe_offset,
            rim: s.rim * g.fresnel,
            rim_power: s.rim_power,
            border: s.border,
            still: s.stillness,
            still_speed: s.still_speed * g.noise_speed,
            soft: s.pane_soft,
            seam_width: s.seam_width,
            seam_glow: s.seam_glow,
            crack,
            crack_arms: s.crack_arms.round().max(1.0),
            crack_rings: s.crack_rings,
            crack_width: s.crack_width,
            crack_glow: s.crack_glow,
            fade,
            global_glow: g.glow,
            shader_intensity: g.shader_intensity,
        }
        .set(fx.shapes.get_mut(self.panes));

        // The hull rides the same beats.
        self.hull.update(
            fx,
            &DistortionParams {
                strength: s.refract_strength * fade,
                power: s.refract_power,
                opacity: s.refract_opacity,
                ripple: s.refract_ripple,
                ripple_scale: s.refract_ripple_scale,
                ripple_speed: s.refract_ripple_speed,
                depth_reject: s.refract_depth_reject,
                depth_fade: s.refract_depth_fade,
                seed: self.seed,
                ..default()
            },
        );
    }

    /// The seal on the floor. `grow`: the front spreading out; `inscribe`: how much of the
    /// script has been inked; `fade`: the whole seal.
    fn sync_seal(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, grow: f32, inscribe: f32, fade: f32) {
        let g = fx.g;
        self.seal.update(
            fx,
            &GroundParams {
                centre: Some(zone_centre(c)),
                yaw: c.direction.x.atan2(c.direction.z),
                height: s.seal_height,
                radius: (s.zone_radius * s.seal_scale).max(0.1),
                grow,
                recede: 0.0,
                inscribe,
                // The innermost ring is already alight while the outer one is still being written.
                ignite: saturate(inscribe * 1.35 - 0.35),
                fade,
                seed: self.seed,
                edge: s.seal_edge,
                ragged: s.seal_ragged,
                ragged_scale: s.seal_ragged_scale,
                warp: s.seal_warp,
                relief: s.seal_relief,
                normal_step: s.seal_normal_step,
                ambient: s.seal_ambient,
                wrap: s.seal_wrap,
                specular: s.seal_specular,
                gloss: s.seal_gloss,
                parallax: s.seal_parallax,
                cell: s.seal_cell,
                detail: s.seal_detail,
                thickness: s.seal_thickness,
                depth: s.seal_depth,
                rings: s.seal_rings.round(),
                ring_inner: s.seal_ring_inner,
                glyph_size: s.seal_glyph_size,
                glyph_stroke: s.seal_glyph_stroke,
                glyph_gap: s.seal_glyph_gap,
                spin: s.seal_spin,
                spin_falloff: s.seal_spin_falloff,
                rule: s.seal_rule,
                additive: false,
                emissive: s.seal_emissive,
                opacity: s.seal_opacity,
                depth_fade: s.seal_depth_fade,
                color_base: s.color_seal_base,
                color_edge: s.color_seal_edge,
                color_glow: s.color_seal_glow,
                color_deep: s.color_seal_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );
    }

    /// The fragments' colours and shading.
    fn sync_shatter_look(&mut self, s: &Settings, fx: &Fx) {
        let g = fx.g;
        self.shatter.sync(&ShatterLook {
            color_a: Some(s.color_shard_a),
            color_b: Some(s.color_shard_b),
            color_edge: Some(s.color_shard_edge),
            color_scene: Some(s.color_shard_scene),
            opacity: s.shard_opacity * g.opacity,
            glow: s.shard_glow * g.glow,
            rim: s.shard_rim * g.fresnel,
            rim_power: s.shard_rim_power,
            shade: s.shard_shade,
            ambient: s.shard_ambient,
            fade_start: s.shard_fade_start,
            soft: s.shard_soft,
            scene_mix: s.shard_scene_mix,
            refract: s.shard_refract,
            saturation: s.shard_saturation,
        });
    }

    /// The fragments' flight. A line laid across the circle rather than a zone, because a burst
    /// can only be aimed with `along` and `lateral`, and a pane that broke on the left has to
    /// leave its glass on the left.
    fn sync_shatter_flight(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let reach = s.pane_inner.max(s.pane_reach).max(0.01);
        let half = s.zone_radius * reach;
        let centre = zone_centre(c);

        self.live_shards = self.shatter.update(
            fx,
            c.age,
            &ShatterParams {
                layout: ShatterLayout::Line,
                origin: Some(centre - c.direction * half),
                direction: Some(c.direction),
                side: Some(c.side),
                length: half * 2.0,
                width: half,
                centre: None,
                radius: half,
                spawn_height: s.pane_height,
                spawn_radius: s.shard_scatter,
                speed: s.shard_speed,
                speed_jitter: s.shard_speed_jitter,
                spread: s.shard_spread,
                up_bias: s.shard_up,
                inherit: None,
                inherit_scale: 1.0,
                gravity: s.shard_gravity,
                drag: s.shard_drag,
                size: s.shard_size,
                size_jitter: s.shard_size_jitter,
                shrink: s.shard_shrink,
                shrink_power: s.shard_shrink_power,
                spin: s.shard_spin,
                spin_jitter: s.shard_spin_jitter,
                lifetime: s.shard_lifetime,
                floor: s.shard_floor,
                floor_spin: s.shard_floor_spin,
                randomness: g.randomness,
            },
        );
    }

    /// A random point inside the band the panes hang in.
    fn band_point(s: &Settings, c: &CastCtx, fx: &mut Fx) -> Vec3 {
        let bearing = fx.rand() * TAU;
        let radius = s.zone_radius * lerp(s.pane_inner, s.pane_reach, fx.rand().sqrt());
        let mut out = zone_centre(c) + c.direction * (bearing.cos() * radius) + c.side * (bearing.sin() * radius);
        out.y = s.pane_height + (fx.rand() * 2.0 - 1.0) * s.pane_rise;
        out
    }

    /// Motes and glints. `scale`: hard down during the hold, because dust that is visibly
    /// streaming is dust that has not stopped.
    fn air_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let position = Self::band_point(s, c, fx);
            fx.emit(self.motes, mote_count, Emit { position, radius: s.zone_radius * 0.12, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.9, spread: 1.0, size: 0.1, size_variance: 0.6, life: s.mote_lifetime, life_variance: 0.4, spin: 0.0, ..default() });
        }

        let glint_count = (self.glint_emitter.tick(dt, s.glint_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if glint_count > 0 {
            let position = Self::band_point(s, c, fx);
            fx.emit(self.glints, glint_count, Emit { position, radius: s.pane_width * 0.6, direction: Some(Vec3::NEG_Y), speed: s.glint_speed, speed_variance: 0.8, spread: 1.0, size: 0.18, size_variance: 0.7, life: s.glint_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
        }
    }

    /// The particles' gradients and scales, every frame.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_drift, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 0.85 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let glints = fx.particles.sys(self.glints);
        glints.set_gradient(s.color_glint_a, s.color_glint_b, s.color_glint_c, Some(s.color_glint_d));
        glints.u.gravity = Vec3::new(0.0, s.glint_gravity, 0.0);
        glints.u.size_scale = s.glint_size * g.particle_size * 7.0;
        glints.u.life_scale = s.glint_lifetime * 0.5 * g.particle_lifetime;
        glints.u.speed_scale = g.particle_speed;
        glints.u.opacity = g.opacity;
        glints.u.glow = 1.1 * g.glow;
        glints.u.stretch = s.glint_stretch;

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = s.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = s.chip_lifetime * 0.5 * g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;
    }

    /// All at once: every pane throws its glass from its own footprint on the same frame,
    /// because a staggered break is a collapse and this is a failure.
    fn shatter_panes(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.shatter_at = c.age;

        // The fragments, pane by pane.
        let count = pane_count(s);
        let per = s.shards_per_pane.round().max(0.0) as usize;
        let reach = s.pane_inner.max(s.pane_reach).max(0.01);
        for i in 0..count {
            let pane = self.dice[i];
            let bearing = pane.angle * TAU;
            let fraction = lerp(s.pane_inner, s.pane_reach, pane.radial) / reach;
            // The circle is mapped onto 0..1 along the line, its centre at 0.5.
            self.shatter.burst(fx, c.age, per, 0.5 + 0.5 * bearing.cos() * fraction, bearing.sin() * fraction);
        }

        // The shell of released time.
        let position = zone_centre(c).with_y(s.pane_height);
        fx.burst(BurstMode::Frost, position, BurstOptions { radius: s.break_burst * 0.25, end_radius: s.break_burst * g.explosion_intensity, life: 0.6, intensity: s.break_burst_intensity, opacity: 0.85, fresnel: 1.7, displace: 0.4, squash: 0.9, color_a: Some(s.color_break_a), color_b: Some(s.color_break_b), color_c: Some(s.color_break_c), ..default() });

        // Glitter and heavy debris.
        let glitter = Emit { position, radius: s.zone_radius * 0.85, direction: Some(Vec3::NEG_Y), speed: s.glint_speed * 2.4, speed_variance: 0.9, spread: 1.0, size: 0.24, size_variance: 0.8, life: s.glint_lifetime * 1.6, life_variance: 0.6, spin: 0.0, ..default() };
        fx.emit(self.glints, (s.glint_burst * g.particle_count).round() as usize, Emit { ..glitter });
        fx.emit(self.chips, (s.chip_burst * g.particle_count).round() as usize, Emit { speed: s.chip_speed, size: 0.16, life: s.chip_lifetime, spin: 9.0, ..glitter });

        // The room notices.
        fx.shake(s.break_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_break_flash, s.break_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * s.light_break * 0.1 * g.explosion_intensity;
    }
}

impl Ability for Chronofracture {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Not additive: the wash has to be able to make what is behind it darker and greyer.
        let mut desc = shape_desc::<PaneU>("Chronofracture:panes", pane_mesh(&[]), "abilities/arcane/chronofracture.wesl", include_str!("chronofracture.wesl"), FxBlend::Blend, true);
        desc.reads_depth = true;
        // The reference draws the panes late (renderOrder 9).
        desc.depth_bias = 9.0;
        let panes = fx.shapes.add(desc);
        fx.shapes.get_mut(panes).visible = false;

        // Every pane in one hull, so they all refract for one draw. Two-sided: half the panes
        // always face away from the eye.
        let hull = DistortionField::new(
            fx,
            DistortionOptions { mode: DistortionMode::Refract, geometry: Some(hull_mesh(&[[0.0; 3]; 4], &[[0.0, 0.0, 1.0]; 4], &[0, 1, 2, 2, 1, 3])), render_order: 4.0, double_sided: Some(true), name: "chronofracture.panes".into(), ..default() },
        );

        let shatter = ShatterField::new(fx, shard_mesh, ShatterOptions { variants: SHARD_VARIANTS, capacity: SHARD_CAPACITY, additive: false, depth_write: false, render_order: 10.0, name: Some("chronofracture.shards".into()), ..default() });

        let mut seal = GroundField::new(fx, GroundOptions { mode: GroundMode::Rune, additive: false, render_order: Some(7.0), name: Some("Chronofracture:seal".into()), ..default() });
        seal.set_visible(fx, false);

        // Dust that stopped when time did: emitted almost without speed, so it hangs.
        let motes = fx.particles.get("chronofracture.motes", ParticleOptions { capacity: 1400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 3.2;
        u.end_size = 0.6;
        u.size_in = 0.25;
        u.fade_in = 0.3;
        u.fade_out = 0.45;

        let glints = fx.particles.get("chronofracture.glints", ParticleOptions { capacity: 2200, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(glints).u;
        u.drag = 1.6;
        u.end_size = 0.2;
        u.size_in = 0.03;
        u.fade_in = 0.04;
        u.fade_out = 0.5;

        // Lit rather than additive: falling glass is a solid.
        let chips = fx.particles.get("chronofracture.chips", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.3;
        u.end_size = 0.7;
        u.fade_out = 0.65;

        Chronofracture {
            panes,
            hull,
            shatter,
            seal,
            motes,
            glints,
            chips,
            mote_emitter: RateEmitter::default(),
            glint_emitter: RateEmitter::default(),
            seed: 0.0,
            locked_at: -1.0,
            shatter_at: -1.0,
            dice: [Pane::default(); MAX_PANES],
            live_count: 0,
            live_shards: 0,
            light_hold: 1.0,
            assemble_span: 0.02,
        }
    }

    /// Panes drawn plus fragments in the air.
    fn instance_count(&self) -> usize {
        self.live_count + self.live_shards
    }

    /// Assembly then hold. The break is the boundary into the fade.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.assemble_time + s.hold_time) * g.lifetime).max(0.05)
    }

    /// How long the fragments have to fall.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// The light doesn't gutter: it sits at full while the panes open and drops to `lightHold`
    /// once they are still, a step on the frame the last pane locks.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return 1.0;
        }
        if self.shatter_at >= 0.0 {
            return self.light_hold;
        }
        if c.impact_time >= self.assemble_span { self.light_hold } else { 1.0 }
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.glint_emitter.reset();
        self.shatter.clear(fx);

        self.seed = fx.rand() * 100.0;
        self.locked_at = -1.0;
        self.shatter_at = -1.0;
        self.live_count = 0;
        self.live_shards = 0;
        self.light_hold = s.light_hold;
        self.assemble_span = assemble_span(s, &fx.g);

        // Nine dice a pane. Every metre they stand at is worked out in `place_panes`.
        for pane in &mut self.dice {
            pane.angle = fx.rand();
            pane.radial = fx.rand().sqrt();
            pane.height_roll = fx.rand() * 2.0 - 1.0;
            pane.yaw_roll = fx.rand() * 2.0 - 1.0;
            pane.tilt_roll = fx.rand() * 2.0 - 1.0;
            pane.size_roll = fx.rand() * 2.0 - 1.0;
            pane.delay_roll = fx.rand();
            pane.seed = fx.rand() * 10.0;
        }

        self.seal.set_visible(fx, true);
        self.sync_pane_look(s, fx, 0.0, 1.0);
        self.sync_seal(s, c, fx, 0.0, 0.0, 1.0);
        self.sync_shatter_look(s, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, _dt: f32) {
        self.light_hold = s.light_hold;
        self.assemble_span = assemble_span(s, &fx.g);

        self.sync_particles(s, fx);
        // The seal is inked ahead of the panes: by the time the front lands, the script is
        // already most of the way round.
        self.sync_seal(s, c, fx, c.u, saturate(c.u * 0.8), 1.0);
        self.sync_pane_look(s, fx, 0.0, 1.0);
        self.sync_shatter_look(s, fx);
        self.sync_shatter_flight(s, c, fx);
        self.live_count = self.place_panes(s, c, fx, -1.0);

        // The light rides the front out and then sits in the middle of the band.
        c.position.y = lerp(0.2, s.pane_height, saturate(c.u));
    }

    /// Nothing one-shot: the impact is the assembly.
    fn on_impact(&mut self, s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        fx.shake(s.break_shake * 0.25 * fx.g.camera_shake);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let g = fx.g;
        self.light_hold = s.light_hold;
        self.assemble_span = assemble_span(s, &g);

        self.sync_particles(s, fx);
        self.sync_shatter_look(s, fx);

        if t <= 1.0 {
            // Assembly, then the hold.
            let age = c.impact_time;
            let span = self.assemble_span;
            let remaining = (self.impact_duration(s, &g) - age).max(0.0);
            let assembling = age < span;

            // The one moving thing in the hold, and it lasts `crackLead` seconds.
            let crack = if s.crack_lead > 1e-4 { saturate(1.0 - remaining / s.crack_lead) } else { 0.0 };

            self.sync_pane_look(s, fx, crack, 1.0);
            self.sync_seal(s, c, fx, 1.0, saturate(0.8 + age / span.max(1e-3) * 0.2), 1.0);
            self.live_count = self.place_panes(s, c, fx, age);
            self.sync_shatter_flight(s, c, fx);

            if !assembling && self.locked_at < 0.0 {
                self.locked_at = c.age;
                fx.flash(s.color_freeze_flash, s.freeze_flash * g.explosion_intensity);
            }

            // Emission collapses to almost nothing once the panes are still.
            self.air_fx(s, c, fx, dt, if assembling { 1.0 } else { 0.12 });

            c.position = zone_centre(c).with_y(s.pane_height);
            return;
        }

        // The break, and the fall.
        if self.shatter_at < 0.0 {
            self.shatter_panes(s, c, fx);
        }

        let fall = saturate(t - 1.0);
        self.sync_pane_look(s, fx, 1.0, 0.0);
        self.live_count = self.place_panes(s, c, fx, -1.0);
        self.sync_seal(s, c, fx, 1.0, 1.0, 1.0 - fall * fall);
        self.sync_shatter_flight(s, c, fx);
        self.air_fx(s, c, fx, dt, 0.25 * (1.0 - fall));

        c.position = zone_centre(c).with_y(s.pane_height * (1.0 - fall * 0.7));
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.shatter.clear(fx);
        self.live_count = 0;
        self.live_shards = 0;
        fx.shapes.get_mut(self.panes).visible = false;
        self.hull.set_visible(fx, false);
        self.seal.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Chronofracture>("chronofracture");
}
