//! Light in air (the reference's `vfx/LightShaft`): volumetric shafts, each pixel a real
//! in-scattering integral through a cone of lit air, stopped by the scene's depth, landing in a
//! bright band on the ground that comes from the same integral.
//!
//! One shape for every shaft: a tapered hull a shaft, only ever a bound, drawn from its back
//! faces with no depth test (the march stops at the scene's depth itself, feathered over
//! `contact` metres). The brightness carries the Henyey-Greenstein phase of the angle between
//! the view ray and the shaft's axis, so a shaft seen nearly end-on is several times brighter
//! than one seen across (`anisotropy`).
//!
//! A shaft's only state is four unitless dice and its index: every metre (length, radii,
//! spacing, ring, scatter) is worked out in the shader from [`LightShaft::update`]'s numbers each
//! frame.
//!
//! ```ignore
//! // In a spell's `new`:
//! let shafts = LightShaft::new(fx, LightShaftOptions { layout: ShaftLayout::Line, capacity: 8, ..default() });
//! // In `on_spawn`:
//! shafts.reset(fx);
//! shafts.roll(fx, Some(seed));
//! // Each frame:
//! shafts.set_placement(anchor, c.direction, up);
//! shafts.update(fx, &LightShaftParams { count: 7.0, length: s.shaft_length, sweep, ..default() });
//! // A particle in the beam, brightened by how lit it is (0..1):
//! let lit = shafts.irradiance_at(point, Some(&params));
//! // In `on_destroy`:
//! shafts.reset(fx);
//! ```
//!
//! `up` is the shafts' own up: the light travels along `-up`. Towards the sun makes them slant
//! with the game's sun.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};

/// How the shafts are laid out round the anchor (a number in the shader, free to change).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ShaftLayout {
    #[default]
    Single = 0,
    /// A rank along `along`, `spacing` apart.
    Line = 1,
    /// Evenly round a circle of `ring` metres.
    Ring = 2,
    /// At random inside a disc of `ring` metres.
    Scatter = 3,
}

pub const SHAFT_LAYOUT_NAMES: [&str; 4] = ["SINGLE", "LINE", "RING", "SCATTER"];

/// How the shafts are made (the reference's constructor options).
#[derive(Clone, Debug)]
pub struct LightShaftOptions {
    /// The most shafts.
    pub capacity: usize,
    /// The first layout; `update` sets it after.
    pub layout: ShaftLayout,
    /// The hull's sides (it is only a bound).
    pub sides: usize,
    /// The most samples the march takes.
    pub max_steps: usize,
    pub render_order: f32,
    pub name: Option<String>,
}

impl Default for LightShaftOptions {
    fn default() -> Self {
        LightShaftOptions { capacity: 6, layout: ShaftLayout::Single, sides: 14, max_steps: 48, render_order: 10.0, name: None }
    }
}

/// The shafts' numbers for a frame (the reference's `lightShaftParams()`, same defaults):
/// metres, seconds, radians, linear colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightShaftParams {
    // The rank.
    pub layout: ShaftLayout,
    /// Shafts drawn (kept to the capacity).
    pub count: f32,
    /// Metres between shafts (LINE).
    pub spacing: f32,
    /// Metres (RING, and SCATTER's reach).
    pub ring: f32,
    /// Metres of slop in where each stands.
    pub scatter: f32,
    pub seed: f32,

    // The shaft.
    /// Metres, mouth to foot.
    pub length: f32,
    /// Metres at the source, and where it lands.
    pub radius_mouth: f32,
    pub radius_foot: f32,
    /// 0..1.
    pub length_jitter: f32,
    pub radius_jitter: f32,
    /// How much wider than the shaft the hull is.
    pub hull_pad: f32,

    // The medium.
    /// Samples (kept to `max_steps`).
    pub steps: f32,
    /// 0..1 dither on the first sample.
    pub jitter: f32,
    /// Per metre: in-scattering.
    pub density: f32,
    /// Per metre down the shaft.
    pub extinct: f32,
    /// Widens the gaussian core.
    pub soft: f32,
    /// How the medium thins towards the mouth, and its density at the mouth (0..1).
    pub axial_curve: f32,
    pub axial_mouth: f32,
    /// -0.95..0.95: the Henyey-Greenstein g.
    pub anisotropy: f32,
    /// Metres of feather where the shaft meets the scene.
    pub contact: f32,

    // The canopy.
    /// 0..1 how much of the shaft the gaps eat.
    pub gobo: f32,
    /// Cycles a metre across the shaft.
    pub gobo_scale: f32,
    /// Bigger is more open sky.
    pub gobo_bias: f32,
    /// Radians a second the canopy stirs.
    pub gobo_drift: f32,

    // Dust.
    /// 0 turns the lattice off.
    pub mote: f32,
    /// Cells a metre.
    pub mote_scale: f32,
    /// 0..1 of a cell.
    pub mote_size: f32,
    /// Cells a second the lattice drifts down.
    pub mote_fall: f32,

    // The ground.
    /// How much of the landed light comes back.
    pub bounce: f32,
    /// Widens the band's gaussian.
    pub pool_soft: f32,
    /// Metres either side of the foot plane that count.
    pub land_band: f32,

    // The beats.
    pub fade: f32,
    /// 0..1: where the lit window is along the rank.
    pub sweep: f32,
    /// 0..1 of the rank lit at once; 1 lights it all.
    pub sweep_width: f32,

    pub intensity: f32,
    pub color_mouth: Vec3,
    pub color_foot: Vec3,
    pub color_mote: Vec3,
    pub color_pool: Vec3,

    // The global multipliers (1 is neutral).
    pub noise_strength: f32,
    pub noise_frequency: f32,
    pub noise_speed: f32,
    pub opacity_scale: f32,
}

fn colour(text: &str) -> Vec3 {
    hex(text).unwrap_or(Vec3::ONE)
}

impl Default for LightShaftParams {
    fn default() -> Self {
        LightShaftParams {
            layout: ShaftLayout::Single,
            count: 1.0,
            spacing: 3.2,
            ring: 4.0,
            scatter: 0.4,
            seed: 0.0,
            length: 9.0,
            radius_mouth: 0.5,
            radius_foot: 1.6,
            length_jitter: 0.15,
            radius_jitter: 0.2,
            hull_pad: 1.35,
            steps: 28.0,
            jitter: 0.9,
            density: 0.5,
            extinct: 0.06,
            soft: 0.55,
            axial_curve: 0.55,
            axial_mouth: 0.4,
            anisotropy: 0.62,
            contact: 0.7,
            gobo: 0.55,
            gobo_scale: 0.5,
            gobo_bias: 0.18,
            gobo_drift: 0.08,
            mote: 0.7,
            mote_scale: 2.6,
            mote_size: 0.13,
            mote_fall: 0.09,
            bounce: 0.9,
            pool_soft: 0.75,
            land_band: 0.5,
            fade: 1.0,
            sweep: 0.5,
            sweep_width: 1.0,
            intensity: 1.0,
            color_mouth: colour("#fff4d6"),
            color_foot: colour("#ffd79a"),
            color_mote: colour("#fffbee"),
            color_pool: colour("#ffe6b4"),
            noise_strength: 1.0,
            noise_frequency: 1.0,
            noise_speed: 1.0,
            opacity_scale: 1.0,
        }
    }
}

/// The reference's `lightShaftParams()`.
pub fn light_shaft_params() -> LightShaftParams {
    LightShaftParams::default()
}

fx_uniforms! {
    pub struct LightShaftU {
        anchor: Vec3,
        along: Vec3,
        side: Vec3,
        up: Vec3,
        layout: f32,
        count: f32,
        spacing: f32,
        ring: f32,
        scatter: f32,
        seed: f32,
        length: f32,
        radius_mouth: f32,
        radius_foot: f32,
        length_jitter: f32,
        radius_jitter: f32,
        hull_pad: f32,
        fade: f32,
        sweep: f32,
        sweep_width: f32,
        steps: f32,
        max_steps: f32,
        jitter: f32,
        density: f32,
        extinct: f32,
        soft: f32,
        axial_curve: f32,
        axial_mouth: f32,
        anisotropy: f32,
        contact: f32,
        gobo: f32,
        gobo_scale: f32,
        gobo_bias: f32,
        gobo_drift: f32,
        mote: f32,
        mote_scale: f32,
        mote_size: f32,
        mote_fall: f32,
        bounce: f32,
        pool_soft: f32,
        land_band: f32,
        intensity: f32,
        color_mouth: Vec3,
        color_foot: Vec3,
        color_mote: Vec3,
        color_pool: Vec3,
        global_glow: f32,
        shader_intensity: f32,
    }
}

/// A deterministic 0..1 stream from one integer seed (the reference's `diceStream`, bit for bit).
fn dice_stream(seed: u32) -> impl FnMut() -> f32 {
    let mut t = seed.wrapping_mul(1013904223).wrapping_add(1664525);
    move || {
        t = t.wrapping_add(0x6d2b79f5);
        let mut x = (t ^ (t >> 15)).wrapping_mul(1 | t);
        x = x.wrapping_add((x ^ (x >> 7)).wrapping_mul(61 | x)) ^ x;
        ((x ^ (x >> 14)) as f64 / 4294967296.0) as f32
    }
}

/// three.js's `CylinderGeometry(1, 1, 1, sides, 1, false)`: positions and indices, same order and
/// winding (+0.5 is the top).
fn cylinder(sides: usize) -> (Vec<[f32; 3]>, Vec<u32>) {
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    let half = 0.5;
    let mut rows: Vec<Vec<u32>> = Vec::new();
    for y in 0..=1 {
        let mut row = Vec::new();
        for x in 0..=sides {
            let theta = x as f32 / sides as f32 * TAU;
            row.push(positions.len() as u32);
            positions.push([theta.sin(), -(y as f32) + half, theta.cos()]);
        }
        rows.push(row);
    }
    for x in 0..sides {
        let (a, b, c, d) = (rows[0][x], rows[1][x], rows[1][x + 1], rows[0][x + 1]);
        indices.extend_from_slice(&[a, b, d, b, c, d]);
    }
    for top in [true, false] {
        let sign = if top { 1.0 } else { -1.0 };
        let centre_start = positions.len() as u32;
        for _ in 1..=sides {
            positions.push([0.0, half * sign, 0.0]);
        }
        let centre_end = positions.len() as u32;
        for x in 0..=sides {
            let theta = x as f32 / sides as f32 * TAU;
            positions.push([theta.sin(), half * sign, theta.cos()]);
        }
        for x in 0..sides as u32 {
            let c = centre_start + x;
            let i = centre_end + x;
            if top {
                indices.extend_from_slice(&[i, i + 1, c]);
            } else {
                indices.extend_from_slice(&[i + 1, i, c]);
            }
        }
    }
    (positions, indices)
}

/// One capped hull a shaft: its index in `fx0.x`, its dice in `fx1`.
fn hull_mesh(sides: usize, dice: &[f32]) -> Mesh {
    let (hull, hull_indices) = cylinder(sides.max(3));
    let count = dice.len() / 4;
    let mut positions = Vec::with_capacity(hull.len() * count);
    let mut fx0 = Vec::with_capacity(hull.len() * count);
    let mut fx1 = Vec::with_capacity(hull.len() * count);
    let mut indices = Vec::with_capacity(hull_indices.len() * count);
    for shaft in 0..count {
        let base = positions.len() as u32;
        positions.extend_from_slice(&hull);
        fx0.extend(std::iter::repeat_n([shaft as f32, 0.0, 0.0, 0.0], hull.len()));
        let d = [dice[shaft * 4], dice[shaft * 4 + 1], dice[shaft * 4 + 2], dice[shaft * 4 + 3]];
        fx1.extend(std::iter::repeat_n(d, hull.len()));
        indices.extend(hull_indices.iter().map(|i| base + i));
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], fx0);
    mesh.insert_attribute(ATTRIBUTE_FX[1], fx1);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// A rank of shafts. A spell owns it, places it and feeds it its numbers each frame.
pub struct LightShaft {
    shape: ShapeId,
    capacity: usize,
    max_steps: usize,
    sides: usize,
    count: usize,
    /// Four unitless rolls a shaft: the only state a cast keeps.
    dice: Vec<f32>,
    /// The shader's numbers as last written (the CPU mirrors read them).
    u: LightShaftU,
    visible: bool,
}

impl LightShaft {
    pub fn new(fx: &mut Fx, options: LightShaftOptions) -> Self {
        let capacity = options.capacity.max(1);
        let max_steps = options.max_steps.max(4);
        let sides = options.sides.max(3);
        let name = options.name.clone().unwrap_or_else(|| format!("LightShaft:{}", SHAFT_LAYOUT_NAMES[options.layout as usize]));
        let dice = vec![0.0; capacity * 4];
        // Drawn from the hull's back faces with no depth test: every ray into it gets one
        // fragment, and the shader stops at the scene's depth itself.
        let mut desc = shape_desc::<LightShaftU>(name, hull_mesh(sides, &dice), "vfx/light_shaft.wesl", include_str!("light_shaft.wesl"), FxBlend::Add, true);
        desc.inside = true;
        desc.reads_depth = true;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;

        let u = LightShaftU {
            anchor: Vec3::ZERO,
            along: Vec3::Z,
            side: Vec3::X,
            up: Vec3::Y,
            layout: options.layout as u8 as f32,
            count: 1.0,
            spacing: 3.2,
            ring: 4.0,
            scatter: 0.4,
            seed: 0.0,
            length: 9.0,
            radius_mouth: 0.5,
            radius_foot: 1.6,
            length_jitter: 0.15,
            radius_jitter: 0.2,
            hull_pad: 1.35,
            fade: 1.0,
            sweep: 0.5,
            sweep_width: 1.0,
            steps: 28.0,
            max_steps: max_steps as f32,
            jitter: 0.9,
            density: 0.5,
            extinct: 0.06,
            soft: 0.55,
            axial_curve: 0.55,
            axial_mouth: 0.4,
            anisotropy: 0.62,
            contact: 0.7,
            gobo: 0.55,
            gobo_scale: 0.5,
            gobo_bias: 0.18,
            gobo_drift: 0.08,
            mote: 0.7,
            mote_scale: 2.6,
            mote_size: 0.13,
            mote_fall: 0.09,
            bounce: 0.9,
            pool_soft: 0.75,
            land_band: 0.5,
            intensity: 1.0,
            color_mouth: Vec3::new(1.0, 0.96, 0.84),
            color_foot: Vec3::new(1.0, 0.84, 0.6),
            color_mote: Vec3::new(1.0, 0.98, 0.93),
            color_pool: Vec3::new(1.0, 0.9, 0.7),
            global_glow: 1.0,
            shader_intensity: 1.0,
        };
        let mut shafts = LightShaft { shape, capacity, max_steps, sides, count: 0, dice, u, visible: false };
        shafts.roll(fx, Some(0.0));
        shafts.push(fx);
        shafts
    }

    /// Its shape (the reference's `object3D`).
    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    /// One, for any number of shafts.
    pub fn draw_calls(&self) -> usize {
        1
    }

    /// Shafts drawn now: the spell's `instance_count`.
    pub fn instance_count(&self) -> usize {
        self.count
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn layout(&self) -> ShaftLayout {
        match self.u.layout.round() as i32 {
            1 => ShaftLayout::Line,
            2 => ShaftLayout::Ring,
            3 => ShaftLayout::Scatter,
            _ => ShaftLayout::Single,
        }
    }

    pub fn set_layout(&mut self, fx: &mut Fx, layout: ShaftLayout) {
        self.u.layout = layout as u8 as f32;
        self.push(fx);
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, fx: &mut Fx, on: bool) {
        self.visible = on;
        fx.shapes.get_mut(self.shape).visible = on;
    }

    /// The frame the rank is laid out in: `anchor` on the floor (cast space), `along` the rank's
    /// heading, `up` the shafts' own up (they point down `-up`).
    pub fn set_placement(&mut self, anchor: Vec3, along: Vec3, up: Vec3) -> &mut Self {
        self.u.anchor = anchor;
        let along = if along.length_squared() < 1e-8 { Vec3::Z } else { along.normalize() };
        let up = if up.length_squared() < 1e-8 { Vec3::Y } else { up.normalize() };
        let side = up.cross(along);
        let side = if side.length_squared() < 1e-8 { Vec3::X } else { side.normalize() };
        self.u.along = along;
        self.u.up = up;
        self.u.side = side;
        self
    }

    /// Rolls every shaft's dice again: the only place they're written. `None` draws a seed from
    /// the cast's random numbers (`fx.rand() * 100`).
    pub fn roll(&mut self, fx: &mut Fx, seed: Option<f32>) -> &mut Self {
        let seed = seed.unwrap_or_else(|| fx.rand() * 100.0);
        let mut next = dice_stream(((seed.abs() as f64 * 1013.0).floor() as u32).wrapping_add(7));
        for d in self.dice.iter_mut() {
            *d = next();
        }
        fx.shapes.get_mut(self.shape).set_mesh(hull_mesh(self.sides, &self.dice));
        self.u.seed = seed;
        self.push(fx);
        self
    }

    /// Leaves it ready to use again: nothing drawn, hidden.
    pub fn reset(&mut self, fx: &mut Fx) -> &mut Self {
        self.count = 0;
        self.set_visible(fx, false);
        self
    }

    /// Works every metre out again from a frame's numbers (every frame).
    pub fn update(&mut self, fx: &mut Fx, p: &LightShaftParams) {
        let nf = p.noise_frequency;
        let ns = p.noise_strength;
        let nsp = p.noise_speed;
        let u = &mut self.u;

        let count = (p.count.round().max(0.0) as usize).min(self.capacity);
        self.count = count;
        self.visible = count > 0 && p.fade > 0.0005;

        u.layout = p.layout as u8 as f32;
        u.count = count.max(1) as f32;
        u.spacing = p.spacing;
        u.ring = p.ring.max(0.0);
        u.scatter = p.scatter.max(0.0);
        u.seed = p.seed;

        u.length = p.length.max(0.05);
        u.radius_mouth = p.radius_mouth.max(0.01);
        u.radius_foot = p.radius_foot.max(0.01);
        u.length_jitter = p.length_jitter.clamp(0.0, 1.0);
        u.radius_jitter = p.radius_jitter.clamp(0.0, 1.0);
        u.hull_pad = p.hull_pad.max(1.0);

        u.fade = p.fade * p.opacity_scale;
        u.sweep = p.sweep;
        u.sweep_width = p.sweep_width.max(0.01);

        // The medium.
        u.steps = p.steps.round().clamp(4.0, self.max_steps as f32);
        u.max_steps = self.max_steps as f32;
        u.jitter = p.jitter.max(0.0);
        u.density = p.density.max(0.0);
        u.extinct = p.extinct.max(0.0);
        u.soft = p.soft.max(0.02);
        u.axial_curve = p.axial_curve.max(0.0);
        u.axial_mouth = p.axial_mouth.clamp(0.0, 1.0);
        u.anisotropy = p.anisotropy.clamp(-0.95, 0.95);
        u.contact = p.contact.max(0.001);

        // The canopy.
        u.gobo = (p.gobo * ns).clamp(0.0, 1.0);
        u.gobo_scale = (p.gobo_scale * nf).max(0.01);
        u.gobo_bias = p.gobo_bias;
        u.gobo_drift = p.gobo_drift * nsp;

        // Dust.
        u.mote = p.mote.max(0.0);
        u.mote_scale = (p.mote_scale * nf).max(0.01);
        u.mote_size = p.mote_size.clamp(0.001, 0.9);
        u.mote_fall = p.mote_fall * nsp;

        // The ground.
        u.bounce = p.bounce.max(0.0);
        u.pool_soft = p.pool_soft.max(0.02);
        u.land_band = p.land_band.max(0.001);

        u.intensity = p.intensity.max(0.0);
        u.color_mouth = p.color_mouth;
        u.color_foot = p.color_foot;
        u.color_mote = p.color_mote;
        u.color_pool = p.color_pool;

        // The reference's shared glow and shader intensity.
        u.global_glow = fx.g.glow;
        u.shader_intensity = fx.g.shader_intensity;

        self.push(fx);
    }

    fn push(&self, fx: &mut Fx) {
        let shape = fx.shapes.get_mut(self.shape);
        self.u.set(shape);
        shape.visible = self.visible;
        // (The shader places the hulls; this is where it sorts among transparent things.)
        shape.transform.translation = self.u.anchor;
    }

    fn die(&self, i: usize) -> [f32; 4] {
        [self.dice[i * 4], self.dice[i * 4 + 1], self.dice[i * 4 + 2], self.dice[i * 4 + 3]]
    }

    /// Where shaft `index` meets the ground, in cast space: the same numbers the shader reads
    /// (or `p`'s, where given).
    pub fn foot_point(&self, index: usize, p: Option<&LightShaftParams>) -> Vec3 {
        let u = &self.u;
        let i = index.min(self.capacity - 1);
        let [d0, d1, d2, d3] = self.die(i);
        let count = self.count.max(1) as f32;
        let layout = p.map_or(self.layout(), |p| p.layout);
        let ring = p.map_or(u.ring, |p| p.ring).max(0.0);
        let scatter = p.map_or(u.scatter, |p| p.scatter).max(0.0);
        let spacing = p.map_or(u.spacing, |p| p.spacing);
        let seed = p.map_or(u.seed, |p| p.seed);

        let mut out = u.anchor;
        match layout {
            ShaftLayout::Line => out += u.along * ((i as f32 - (count - 1.0) * 0.5) * spacing),
            ShaftLayout::Ring => {
                let bearing = TAU * (i as f32 / count) + seed;
                out += u.side * (bearing.cos() * ring) + u.along * (bearing.sin() * ring);
            }
            ShaftLayout::Scatter => {
                let bearing = TAU * d0;
                let reach = d1.sqrt() * ring;
                out += u.side * (bearing.cos() * reach) + u.along * (bearing.sin() * reach);
            }
            ShaftLayout::Single => {}
        }
        out + u.side * ((d2 - 0.5) * scatter) + u.along * ((d3 - 0.5) * scatter)
    }

    /// Where shaft `index` enters, in cast space.
    pub fn mouth_point(&self, index: usize, p: Option<&LightShaftParams>) -> Vec3 {
        let i = index.min(self.capacity - 1);
        let jitter = p.map_or(self.u.length_jitter, |p| p.length_jitter);
        let len = (p.map_or(self.u.length, |p| p.length) * (1.0 + (self.dice[i * 4] - 0.5) * jitter)).max(0.05);
        self.foot_point(i, p) + self.u.up * len
    }

    /// How brightly the shafts light a point (cast space), 0..1, the strongest shaft: the
    /// radial gaussian, the axial curve and the extinction, without the canopy (a smooth
    /// envelope for a particle's brightness).
    pub fn irradiance_at(&self, point: Vec3, p: Option<&LightShaftParams>) -> f32 {
        let u = &self.u;
        if self.count == 0 {
            return 0.0;
        }
        let axis = -u.up;
        let soft = p.map_or(u.soft, |p| p.soft).max(0.02);
        let curve = p.map_or(u.axial_curve, |p| p.axial_curve).max(0.001);
        let mouth = p.map_or(u.axial_mouth, |p| p.axial_mouth).clamp(0.0, 1.0);
        let extinct = p.map_or(u.extinct, |p| p.extinct).max(0.0);
        let r_jit = p.map_or(u.radius_jitter, |p| p.radius_jitter);
        let l_jit = p.map_or(u.length_jitter, |p| p.length_jitter);
        let r_mouth0 = p.map_or(u.radius_mouth, |p| p.radius_mouth).max(0.01);
        let r_foot0 = p.map_or(u.radius_foot, |p| p.radius_foot).max(0.01);
        let len0 = p.map_or(u.length, |p| p.length).max(0.05);
        let fade = p.map_or(u.fade, |p| p.fade) * p.map_or(u.intensity, |p| p.intensity);

        let mut best = 0.0f32;
        for i in 0..self.count {
            let len = (len0 * (1.0 + (self.dice[i * 4] - 0.5) * l_jit)).max(0.05);
            let jr = 1.0 + (self.dice[i * 4 + 1] - 0.5) * r_jit;
            let foot = self.foot_point(i, p);
            // The mouth is `len` up the axis from the foot; `a` runs down from it.
            let rel = point - foot;
            let axial_up = -rel.dot(axis);
            let a = len - axial_up;
            if !(0.0..=len).contains(&a) {
                continue;
            }
            let k = a / len;
            let rad = ((r_mouth0 + (r_foot0 - r_mouth0) * k) * jr).max(0.01);
            let axial_len = rel.dot(axis);
            let perp2 = (rel.length_squared() - axial_len * axial_len).max(0.0);
            let fall = (-perp2 / (rad * rad * soft).max(1e-6)).exp();
            let axial = mouth + (1.0 - mouth) * k.powf(curve);
            let lit = fall * axial * (-extinct * a).exp();
            if lit > best {
                best = lit;
            }
        }
        (best * fade).clamp(0.0, 1.0)
    }

    /// Hides it (the reference's `dispose`: the shape itself lives as long as the spell).
    pub fn dispose(&mut self, fx: &mut Fx) {
        self.reset(fx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_shaft_numbers_fit_and_the_shader_reads_them() {
        let layout = LightShaftU::layout();
        assert!(layout.slots <= crate::uniforms::SLOTS);
        let source = include_str!("light_shaft.wesl");
        for name in &layout.names {
            assert!(source.contains(&format!("u_{name}(")), "the shader never reads u_{name}()");
        }
    }

    #[test]
    fn light_shaft_dice_match_the_reference_stream() {
        // The reference's diceStream(7), and the stream roll(42.5) starts.
        let mut next = dice_stream(7);
        for want in [0.24945966596715152, 0.05977458134293556, 0.8762985644862056] {
            assert!((next() - want as f32).abs() < 1e-6);
        }
        let mut next = dice_stream((42.5f64 * 1013.0).floor() as u32 + 7);
        for want in [0.7208379439543933, 0.21797976247034967] {
            assert!((next() - want as f32).abs() < 1e-6);
        }
    }
}
