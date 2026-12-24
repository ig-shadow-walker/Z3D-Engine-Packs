//! Debris (the reference's `vfx/ShatterField`): a fixed pool of fragments thrown in bursts, each
//! flying a closed-form arc (gravity and drag), tumbling, shrinking and coming to rest on the
//! floor. A burst keeps only dice and the moment it happened: every metre and second is read from
//! the [`ShatterParams`] given to `update`, so a fragment in the air follows its settings, and a
//! clock that runs backwards flies the debris back to where it broke off.
//!
//! ```ignore
//! // In a spell's `new`: the fragment shapes (unit size, centred on their own origin), by variant.
//! let shards = ShatterField::new(fx, rubble_mesh, ShatterOptions { capacity: 128, ..default() });
//! // In `on_spawn` and `on_destroy`:
//! shards.clear(fx);
//! // On a break: 12 fragments from 60% of the way down the line, a little left of it.
//! shards.burst(fx, c.age, 12, 0.6, -0.3);
//! // Each frame: the look, then the flight.
//! shards.sync(&ShatterLook { color_a: Some(s.color_shard_a), opacity: s.shard_opacity, ..default() });
//! let live = shards.update(fx, c.age, &ShatterParams { origin: Some(c.origin), direction: Some(c.direction), side: Some(c.side), length: c.length, speed: s.shard_speed, ..default() });
//! // Where fragment 3 is now (for a trail or a light).
//! let at = shards.position_of(3, c.age, &params);
//! ```
//!
//! `now` is any clock of the spell's (its age, or a bent one). A fragment whose age is negative
//! isn't drawn (it hasn't broken off yet); one that outlives `lifetime` is retired for good.
//!
//! The fragments are one mesh rebuilt each frame from the live ones. A field made with
//! `scene: true` shows the scene behind each fragment (`scene_mix`, `refract`, `saturation`,
//! `color_scene`); without it the fragments are solid. A spell's own material goes in through
//! [`ShatterField::with_shape`]: its shader has no `@vertex` and reads a fragment's life from
//! `uv.x` and its seed from `uv.y`.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc, ShapeId};

use crate::fx_uniforms;
use crate::runtime::{Fx, saturate};
use crate::uniforms::{Uniforms, shape_desc};

/// Where fragments start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ShatterLayout {
    /// Along the cast line: `along` of the way down it, `lateral` of `width` to the side.
    #[default]
    Line,
    /// Inside a disc of `radius` about `centre`.
    Zone,
}

/// The flight, read fresh by every `update` (the reference's `shatterParams()`).
#[derive(Clone, Copy, Debug)]
pub struct ShatterParams {
    pub layout: ShatterLayout,
    /// The start of the line, on the floor (the origin of cast space if `None`).
    pub origin: Option<Vec3>,
    /// Down the line, flat, length 1: also the way fragments are thrown (+z if `None`).
    pub direction: Option<Vec3>,
    /// Across the line, length 1 (+x if `None`).
    pub side: Option<Vec3>,
    /// Metres down the line.
    pub length: f32,
    /// The middle of a zone: the far end of the line if `None`.
    pub centre: Option<Vec3>,
    /// Metres: the zone the fragments start inside.
    pub radius: f32,
    /// Metres: the half-width of the line that a burst's `lateral` is a fraction of.
    pub width: f32,

    /// Metres of scatter about a fragment's starting point.
    pub spawn_radius: f32,
    /// Metres the starting point is above the floor.
    pub spawn_height: f32,

    /// Metres a second, and the fraction it varies by.
    pub speed: f32,
    pub speed_jitter: f32,
    /// 0 throws every fragment along `direction`, 1 any way at all.
    pub spread: f32,
    /// How much straight up is folded into the throw.
    pub up_bias: f32,
    /// Metres a second: the velocity of whatever broke, and how much of it the fragments keep.
    pub inherit: Option<Vec3>,
    pub inherit_scale: f32,

    /// Metres a second squared (negative falls).
    pub gravity: f32,
    /// A second: 0 is a plain ballistic arc.
    pub drag: f32,

    /// Metres (the fragment shapes are unit size), and the fraction it varies by.
    pub size: f32,
    pub size_jitter: f32,
    /// The share of its size a fragment has lost by the end of its life, and how late that bites.
    pub shrink: f32,
    pub shrink_power: f32,
    /// Radians a second of tumble, and the fraction it varies by.
    pub spin: f32,
    pub spin_jitter: f32,

    /// Seconds a fragment lasts.
    pub lifetime: f32,

    /// Metres: fragments never sink below this plus part of their own size.
    pub floor: f32,
    /// The share of its tumble a fragment keeps once it's on the floor.
    pub floor_spin: f32,

    /// Scales every jitter above (the spellbook's `randomness`).
    pub randomness: f32,
}

impl Default for ShatterParams {
    fn default() -> Self {
        ShatterParams {
            layout: ShatterLayout::Line,
            origin: None,
            direction: None,
            side: None,
            length: 10.0,
            centre: None,
            radius: 4.0,
            width: 1.0,
            spawn_radius: 0.5,
            spawn_height: 0.4,
            speed: 6.0,
            speed_jitter: 0.6,
            spread: 0.45,
            up_bias: 0.5,
            inherit: None,
            inherit_scale: 1.0,
            gravity: -18.0,
            drag: 0.8,
            size: 0.28,
            size_jitter: 0.55,
            shrink: 0.7,
            shrink_power: 1.6,
            spin: 9.0,
            spin_jitter: 0.8,
            lifetime: 1.4,
            floor: 0.0,
            floor_spin: 0.25,
            randomness: 1.0,
        }
    }
}

/// The reference's `shatterParams()`.
pub fn shatter_params() -> ShatterParams {
    ShatterParams::default()
}

/// How a field is made.
#[derive(Clone, Debug)]
pub struct ShatterOptions {
    /// Different fragment shapes: fragment `i` has shape `i % variants`.
    pub variants: usize,
    /// The most fragments alive at once (a burst past it replaces the oldest).
    pub capacity: usize,
    /// Added light, for glowing debris.
    pub additive: bool,
    /// Fragments hide what's behind them from later transparent things (not for `additive` or
    /// `scene` fields).
    pub depth_write: bool,
    /// Shows the scene behind each fragment, bent along its surface (the reference's
    /// `setSceneTexture`). Not with `additive`.
    pub scene: bool,
    pub render_order: f32,
    pub cast_shadow: bool,
    pub receive_shadow: bool,
    pub name: Option<String>,
}

impl Default for ShatterOptions {
    fn default() -> Self {
        ShatterOptions { variants: 2, capacity: 192, additive: false, depth_write: true, scene: false, render_order: 6.0, cast_shadow: false, receive_shadow: false, name: None }
    }
}

/// The fragments' look (the reference's `sync(look)`). A colour left `None` stays as it was.
#[derive(Clone, Copy, Debug)]
pub struct ShatterLook {
    /// A fresh fragment, and one at the end of its life.
    pub color_a: Option<Vec3>,
    pub color_b: Option<Vec3>,
    /// The glowing rim.
    pub color_edge: Option<Vec3>,
    /// Tints the scene seen through a fragment.
    pub color_scene: Option<Vec3>,
    pub opacity: f32,
    pub glow: f32,
    pub rim: f32,
    pub rim_power: f32,
    /// 0 flat colour, 1 fully lit by the sun; and the light its shadowed side keeps.
    pub shade: f32,
    pub ambient: f32,
    /// The share of its life after which a fragment fades out.
    pub fade_start: f32,
    /// Metres of soft fade where a fragment meets the scene (0: none).
    pub soft: f32,
    /// How much of a fragment is the scene behind it, how far that's bent (in screens), and how
    /// much of its colour it keeps.
    pub scene_mix: f32,
    pub refract: f32,
    pub saturation: f32,
}

impl Default for ShatterLook {
    fn default() -> Self {
        ShatterLook { color_a: None, color_b: None, color_edge: None, color_scene: None, opacity: 1.0, glow: 1.0, rim: 0.8, rim_power: 2.4, shade: 1.0, ambient: 0.35, fade_start: 0.6, soft: 0.0, scene_mix: 0.75, refract: 0.05, saturation: 0.3 }
    }
}

fx_uniforms! {
    pub struct ShatterU {
        color_a: Vec3,
        color_b: Vec3,
        color_edge: Vec3,
        color_scene: Vec3,
        opacity: f32,
        glow: f32,
        rim: f32,
        rim_power: f32,
        shade: f32,
        ambient: f32,
        fade_start: f32,
        soft: f32,
        scene_mix: f32,
        refract: f32,
        saturation: f32,
        /// The spellbook's glow and shader intensity.
        global_glow: f32,
        shader_intensity: f32,
        /// 0: ordinary transparency, 1: added light, 2: premultiplied.
        blend: f32,
    }
}

/// One fragment: dice and the moment it was thrown.
#[derive(Clone, Copy, Debug)]
pub struct ShatterRecord {
    /// When it was thrown (on the clock given to `burst`), or -1 for none.
    pub born: f32,
    /// 0..1 down the cast line it came off.
    pub along: f32,
    /// -1..1 across the line.
    pub lateral: f32,
    /// 0..1 of a turn, and 0..1 of the radius: where in a zone.
    pub angle: f32,
    pub radial: f32,
    /// Scatter about its starting point, the way it's thrown, and the axis it tumbles about:
    /// each a point on the unit sphere.
    pub off: Vec3,
    pub dir: Vec3,
    pub axis: Vec3,
    /// -1..1 each.
    pub speed_roll: f32,
    pub size_roll: f32,
    pub spin_roll: f32,
    /// 0..10.
    pub seed: f32,
}

impl Default for ShatterRecord {
    fn default() -> Self {
        ShatterRecord { born: -1.0, along: 1.0, lateral: 0.0, angle: 0.0, radial: 0.0, off: Vec3::ZERO, dir: Vec3::Y, axis: Vec3::Y, speed_roll: 0.0, size_roll: 0.0, spin_roll: 0.0, seed: 0.0 }
    }
}

/// One fragment shape, as the field keeps it.
struct Body {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    indices: Vec<u32>,
}

/// A mesh's triangles. A mesh without normals gets them as three.js's `computeVertexNormals`
/// makes them: each vertex the area-weighted mean of its faces (indexed), or its face's own.
fn body_of(mesh: &Mesh) -> Body {
    let positions: Vec<Vec3> = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(v)) => v.iter().map(|p| Vec3::from_array(*p)).collect(),
        _ => Vec::new(),
    };
    let indexed = mesh.indices().is_some();
    let indices: Vec<u32> = match mesh.indices() {
        Some(Indices::U16(v)) => v.iter().map(|i| *i as u32).collect(),
        Some(Indices::U32(v)) => v.clone(),
        None => (0..positions.len() as u32).collect(),
    };
    let normals: Vec<Vec3> = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(v)) if v.len() == positions.len() => v.iter().map(|n| Vec3::from_array(*n)).collect(),
        _ => {
            let mut normals = vec![Vec3::ZERO; positions.len()];
            for t in indices.chunks_exact(3) {
                let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
                let face = (positions[c] - positions[b]).cross(positions[a] - positions[b]);
                let face = if indexed { face } else { face.normalize_or_zero() };
                normals[a] += face;
                normals[b] += face;
                normals[c] += face;
            }
            normals.iter().map(|n| n.normalize_or_zero()).collect()
        }
    };
    Body { positions, normals, indices }
}

/// A point on the unit sphere, evenly spread (the reference's `randomUnit`).
fn random_unit(fx: &mut Fx) -> Vec3 {
    let z = fx.rand() * 2.0 - 1.0;
    let angle = fx.rand() * TAU;
    let r = (1.0 - z * z).max(0.0).sqrt();
    Vec3::new(angle.cos() * r, z, angle.sin() * r)
}

/// A pool of debris a spell owns: made in the spell's `new`, thrown by `burst`, flown by
/// `update` every frame, emptied by `clear` in `on_spawn` and `on_destroy`.
pub struct ShatterField {
    shape: ShapeId,
    bodies: Vec<Body>,
    records: Vec<ShatterRecord>,
    capacity: usize,
    cursor: usize,
    live: usize,
    /// The built-in material's numbers (`None` with a material of the spell's own).
    u: Option<ShatterU>,
}

impl ShatterField {
    /// `geometry` makes each fragment shape: a body inside a unit sphere, centred on its own
    /// origin (the tumble turns it about that point), for variants 0, 1, ...
    pub fn new(fx: &mut Fx, geometry: impl Fn(usize) -> Mesh, options: ShatterOptions) -> Self {
        let (blend, mode) = if options.scene {
            (FxBlend::Refract, 2.0)
        } else if options.additive {
            (FxBlend::Add, 1.0)
        } else {
            (FxBlend::Blend, 0.0)
        };
        let label = options.name.clone().unwrap_or_else(|| "ShatterField".into());
        let source = include_str!("shatter_field.wesl");
        // A field that reads the scene is its own shader.
        let (file, source) = if options.scene {
            ("vfx/shatter_field_scene.wesl", source.replace("return vec3<f32>(0.0); // SHATTER_SCENE", "return scene_color(uv);").replace("const SHATTER_SCENE: bool = false;", "const SHATTER_SCENE: bool = true;"))
        } else {
            ("vfx/shatter_field.wesl", source.to_string())
        };
        let mut desc = shape_desc::<ShatterU>(label, geometry(0), file, &source, blend, false);
        desc.reads_depth = true;
        desc.depth_write = blend == FxBlend::Blend && options.depth_write;
        let u = ShatterU {
            color_a: Vec3::ONE,
            color_b: Vec3::new(0.4, 0.6, 0.8),
            color_edge: Vec3::ONE,
            color_scene: Vec3::ONE,
            opacity: 1.0,
            glow: 1.0,
            rim: 0.8,
            rim_power: 2.4,
            shade: 1.0,
            ambient: 0.35,
            fade_start: 0.6,
            soft: 0.0,
            scene_mix: 0.75,
            refract: 0.05,
            saturation: 0.3,
            global_glow: 1.0,
            shader_intensity: 1.0,
            blend: mode,
        };
        Self::build(fx, geometry, &options, desc, Some(u))
    }

    /// The same pool drawn with a material of the spell's own (the reference's
    /// `options.material`): `desc`'s shader has no `@vertex` and reads a fragment's life from
    /// `uv.x` and its seed from `uv.y`. `sync` does nothing; the spell sets the shape's numbers
    /// itself (`shape()`). The options' `additive`, `depth_write` and `scene` are `desc`'s to say.
    pub fn with_shape(fx: &mut Fx, geometry: impl Fn(usize) -> Mesh, options: ShatterOptions, desc: ShapeDesc) -> Self {
        Self::build(fx, geometry, &options, desc, None)
    }

    fn build(fx: &mut Fx, geometry: impl Fn(usize) -> Mesh, options: &ShatterOptions, mut desc: ShapeDesc, u: Option<ShatterU>) -> Self {
        let variants = options.variants.max(1);
        let capacity = options.capacity.max(1);
        desc.depth_bias = options.render_order;
        desc.shadows = options.cast_shadow || options.receive_shadow;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        ShatterField { shape, bodies: (0..variants).map(|v| body_of(&geometry(v))).collect(), records: vec![ShatterRecord::default(); capacity], capacity, cursor: 0, live: 0, u }
    }

    /// Its shape (to set a material of the spell's own each frame).
    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    pub fn variants(&self) -> usize {
        self.bodies.len()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// The fragments, by index (dice and when each was thrown).
    pub fn records(&self) -> &[ShatterRecord] {
        &self.records
    }

    /// Live fragments as of the last `update`: for the spell's `instance_count`.
    pub fn count(&self) -> usize {
        self.live
    }

    /// Draw calls while anything is in the air.
    pub fn draw_calls(&self) -> usize {
        1
    }

    /// The look, from the spell's settings (shown from the next `update`).
    pub fn sync(&mut self, look: &ShatterLook) {
        let Some(u) = &mut self.u else { return };
        if let Some(c) = look.color_a {
            u.color_a = c;
        }
        if let Some(c) = look.color_b {
            u.color_b = c;
        }
        if let Some(c) = look.color_edge {
            u.color_edge = c;
        }
        if let Some(c) = look.color_scene {
            u.color_scene = c;
        }
        u.opacity = look.opacity;
        u.glow = look.glow;
        u.rim = look.rim;
        u.rim_power = look.rim_power;
        u.shade = look.shade;
        u.ambient = look.ambient;
        u.fade_start = look.fade_start;
        u.soft = look.soft;
        u.scene_mix = look.scene_mix;
        u.refract = look.refract;
        u.saturation = look.saturation;
    }

    /// Throws `count` fragments at `now` (the clock `update` is given): the only place dice are
    /// rolled. `along` is 0..1 down the cast line (or the share of a zone's radius) the break
    /// happened at, `lateral` -1..1 across the line. Past the capacity the oldest are replaced.
    /// Returns how many were thrown.
    pub fn burst(&mut self, fx: &mut Fx, now: f32, count: usize, along: f32, lateral: f32) -> usize {
        for _ in 0..count {
            let index = self.cursor;
            self.cursor = (self.cursor + 1) % self.capacity;

            let angle = fx.rand();
            let radial = fx.rand().sqrt();
            let seed = fx.rand() * 10.0;
            let speed_roll = fx.rand() * 2.0 - 1.0;
            let size_roll = fx.rand() * 2.0 - 1.0;
            let spin_roll = fx.rand() * 2.0 - 1.0;
            let off = random_unit(fx);
            let dir = random_unit(fx);
            let axis = random_unit(fx);
            self.records[index] = ShatterRecord { born: now, along: saturate(along), lateral, angle, radial, off, dir, axis, speed_roll, size_roll, spin_roll, seed };
        }
        count
    }

    /// Removes every fragment.
    pub fn clear(&mut self, fx: &mut Fx) {
        for record in &mut self.records {
            record.born = -1.0;
        }
        self.live = 0;
        self.cursor = 0;
        fx.shapes.get_mut(self.shape).visible = false;
    }

    /// Where a fragment was thrown from.
    fn anchor_of(record: &ShatterRecord, p: &ShatterParams) -> Vec3 {
        let origin = p.origin.unwrap_or(Vec3::ZERO);
        let direction = p.direction.unwrap_or(Vec3::Z);
        let side = p.side.unwrap_or(Vec3::X);

        let mut out = if p.layout == ShatterLayout::Zone {
            let mut out = p.centre.unwrap_or(origin + direction * p.length);
            let angle = record.angle * TAU;
            let r = p.radius * record.radial * saturate(record.along);
            out.x += angle.cos() * r;
            out.z += angle.sin() * r;
            out
        } else {
            origin + direction * (record.along * p.length) + side * (record.lateral * p.width)
        };

        out.y += p.spawn_height;
        out += record.off * p.spawn_radius;
        out
    }

    /// A fragment's velocity as it's thrown, metres a second.
    fn velocity_of(record: &ShatterRecord, p: &ShatterParams) -> Vec3 {
        let spread = saturate(p.spread);

        let mut out = p.direction.unwrap_or(Vec3::Z) + Vec3::Y * p.up_bias;
        if out.length_squared() < 1e-8 {
            out = Vec3::Y;
        }
        out = out.normalize().lerp(record.dir, spread);
        if out.length_squared() < 1e-8 {
            out = record.dir;
        }
        out = out.normalize();

        let speed = p.speed * (1.0 + record.speed_roll * p.speed_jitter * p.randomness);
        out *= speed;
        if let Some(inherit) = p.inherit {
            out += inherit * p.inherit_scale;
        }
        out
    }

    /// Where a fragment is `t` seconds after it was thrown: the exact arc under gravity and drag.
    fn flight(record: &ShatterRecord, p: &ShatterParams, t: f32) -> Vec3 {
        let mut out = Self::anchor_of(record, p);
        let v = Self::velocity_of(record, p);

        let g = p.gravity;
        let k = p.drag;

        if k > 1e-3 {
            // (In doubles, as the reference: with little drag the fall is the small difference
            // of two large terms.)
            let (g, k, t) = (g as f64, k as f64, t as f64);
            let e = (-k * t).exp();
            let decay = (1.0 - e) / k;
            // The fall speed drag settles at, metres a second.
            let terminal = g / k;
            out.x += (v.x as f64 * decay) as f32;
            out.z += (v.z as f64 * decay) as f32;
            out.y += ((v.y as f64 - terminal) * decay + terminal * t) as f32;
        } else {
            out.x += v.x * t;
            out.z += v.z * t;
            out.y += v.y * t + 0.5 * g * t * t;
        }
        out
    }

    /// Where fragment `index` is at `now`, in cast space (for trails and lights). A fragment
    /// that isn't there is far under the floor.
    pub fn position_of(&self, index: usize, now: f32, p: &ShatterParams) -> Vec3 {
        let record = &self.records[index];
        if record.born < 0.0 {
            return Vec3::new(0.0, -999.0, 0.0);
        }
        Self::flight(record, p, (now - record.born).max(0.0))
    }

    /// Flies every fragment again from `p` and redraws them. Returns how many are live.
    pub fn update(&mut self, fx: &mut Fx, now: f32, p: &ShatterParams) -> usize {
        let lifetime = p.lifetime.max(0.02);
        let jitter = p.randomness;
        let shrink = saturate(p.shrink);
        let mut live = 0;

        let mut positions: Vec<[f32; 3]> = Vec::new();
        let mut normals: Vec<[f32; 3]> = Vec::new();
        let mut uvs: Vec<[f32; 2]> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();

        for i in 0..self.capacity {
            let record = &mut self.records[i];
            let age = if record.born < 0.0 { -1.0 } else { now - record.born };
            let life = age / lifetime;

            if age < 0.0 || life >= 1.0 {
                // Gone for good, or not thrown yet.
                if record.born >= 0.0 && life >= 1.0 {
                    record.born = -1.0;
                }
                continue;
            }
            let record = *record;

            // Its size, before the flight: the floor needs it.
            let size = (p.size * (1.0 + record.size_roll * p.size_jitter * jitter)).max(0.001) * (1.0 - shrink * life.powf(p.shrink_power));

            let mut position = Self::flight(&record, p, age);

            let rest = p.floor + size * 0.35;
            let mut grounded = false;
            if position.y < rest {
                position.y = rest;
                grounded = true;
            }

            // A fragment on the floor keeps `floor_spin` of its tumble rather than stopping dead.
            let rate = p.spin * (1.0 + record.spin_roll * p.spin_jitter * jitter) * if grounded { saturate(p.floor_spin) } else { 1.0 };
            let axis = if record.axis.length_squared() < 1e-8 { Vec3::Y } else { record.axis.normalize() };
            let spin = Quat::from_axis_angle(axis, rate * age);

            let body = &self.bodies[i % self.bodies.len()];
            let base = positions.len() as u32;
            for (v, n) in body.positions.iter().zip(&body.normals) {
                positions.push((position + spin * (*v * size)).to_array());
                normals.push((spin * *n).to_array());
                uvs.push([life, record.seed]);
            }
            indices.extend(body.indices.iter().map(|j| base + j));
            live += 1;
        }

        self.live = live;
        let global_glow = fx.g.glow;
        let shader_intensity = fx.g.shader_intensity;
        let shape = fx.shapes.get_mut(self.shape);
        shape.visible = live > 0 && !indices.is_empty();
        if shape.visible {
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
            mesh.insert_indices(Indices::U32(indices));
            shape.set_mesh(mesh);
        }
        if let Some(u) = &mut self.u {
            u.global_glow = global_glow;
            u.shader_intensity = shader_intensity;
            u.set(shape);
        }
        live
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> ShatterRecord {
        ShatterRecord { born: 0.0, along: 0.5, lateral: 0.5, angle: 0.25, radial: 1.0, off: Vec3::Y, dir: Vec3::Y, axis: Vec3::Y, speed_roll: 0.0, size_roll: 0.0, spin_roll: 0.0, seed: 3.0 }
    }

    #[test]
    fn a_fragment_starts_at_its_anchor() {
        let p = ShatterParams { origin: Some(Vec3::new(1.0, 0.0, 2.0)), direction: Some(Vec3::NEG_Z), side: Some(Vec3::X), length: 8.0, width: 2.0, spawn_radius: 0.5, spawn_height: 0.4, ..default() };
        // Half way down the line, half the width to the side, then up by the height and scatter.
        let at = ShatterField::flight(&record(), &p, 0.0);
        assert!((at - Vec3::new(2.0, 0.9, -2.0)).length() < 1e-5, "{at}");
    }

    #[test]
    fn a_zone_spreads_about_its_centre() {
        let p = ShatterParams { layout: ShatterLayout::Zone, centre: Some(Vec3::new(3.0, 0.0, 3.0)), radius: 4.0, spawn_radius: 0.0, spawn_height: 0.0, ..default() };
        // A quarter turn, the whole radius, half of it for a break half way out.
        let at = ShatterField::anchor_of(&record(), &p);
        assert!((at - Vec3::new(3.0, 0.0, 5.0)).length() < 1e-5, "{at}");
    }

    #[test]
    fn drag_and_no_drag_agree_when_drag_is_slight() {
        let dragged = ShatterParams { drag: 0.0011, ..default() };
        let free = ShatterParams { drag: 0.0, ..default() };
        let a = ShatterField::flight(&record(), &dragged, 0.8);
        let b = ShatterField::flight(&record(), &free, 0.8);
        assert!((a - b).length() < 0.01, "{a} {b}");
    }

    #[test]
    fn normals_are_made_for_a_mesh_without_them() {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]]);
        mesh.insert_indices(Indices::U32(vec![0, 1, 2]));
        let body = body_of(&mesh);
        assert!(body.normals.iter().all(|n| (*n - Vec3::Y).length() < 1e-5), "{:?}", body.normals);
    }
}
