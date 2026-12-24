//! Thrown and falling bodies (the reference's `vfx/Projectile`): one to a few hundred rocks,
//! needles, stars or blobs, each optionally dragging a ribbon trail. Two shapes: the bodies (one
//! mesh, rebuilt each frame from the live ones) and one strip that carries every trail.
//!
//! Every mode flies the same curve between two endpoints:
//!
//! ```text
//!   p(τ) = mix(launch, land, τ^pathCurve)
//!        + up   · apex · sin(πτ)^apexCurve
//!        + side · weaveSide · (1-τ)^decay · sin(2π·turns·τ + φ)
//!        + up   · weaveUp   · (1-τ)^decay · sin(2π·turnsUp·τ + φ + ψ)
//! ```
//!
//! The modes differ only in where the endpoints are and which coefficients aren't zero. `roll`
//! keeps unitless dice and nothing else; `update` is given a timestamp and works every metre out
//! again from its [`ProjectileParams`], so a body in the air follows its settings.
//!
//! ```ignore
//! // In a spell's `new`: the body's unit geometry is the mesh of its shape.
//! let stars = Projectile::new(fx, shape_desc::<StarU>("starfall.stars", star_mesh(), "abilities/arcane/starfall.wesl", include_str!("starfall.wesl"), FxBlend::Add, true), ProjectileOptions { capacity: 40, trail_nodes: 32, render_order: 12.0, ..default() });
//! // In `on_spawn`:
//! stars.roll(fx, Some(seed));
//! // Each frame:
//! stars.set_basis(c.origin, c.direction, c.side, c.length);
//! stars.update(fx, c.age, &ProjectileParams { mode: FlightMode::Fall, count: 22.0, ..default() });
//! for i in stars.arrivals.clone() { /* body i landed this frame: stars.land_point(i) */ }
//! // In `on_destroy`:
//! stars.reset(fx);
//! ```
//!
//! **The body's shader** has a `@vertex` of its own. Each vertex arrives already placed:
//! `position` is where it is in cast space (add `floor_height()`), `uv` is the body geometry's
//! own, and
//! - `@location(2)`: xyz the vertex on the unit body, w the body's seed (0..1);
//! - `@location(3)`: xyz its normal in the world, w the body's flight (0 leaving, 1 landing, more
//!   while it lingers);
//! - `@location(4)`: x its birth flash (1 fading to 0), y its radius in metres, z its index, w
//!   seconds since it left.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc, ShapeId};

use crate::fx_uniforms;
use crate::math::{lerp, saturate};
use crate::runtime::Fx;
use crate::uniforms::{Uniforms, shape_desc};

/// The step in flight used to find a body's heading.
const EPSILON: f32 = 0.004;

/// How a body gets from the hand to the ground: seven ways of choosing two endpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FlightMode {
    /// Hand to target, flat, with an optional lift. Bolts, needles, darts.
    Line,
    /// A lob. Launch, landing and apex are all live metres.
    #[default]
    Arc,
    /// On the floor, turned by distance over radius so it never skates.
    Roll,
    /// From one shared vanishing point above and behind the caster.
    Fall,
    /// Hand to target with a weave whose size decays to zero on arrival.
    Homing,
    /// As `Homing`, with the lateral and vertical weaves at different rates.
    Lissajous,
    /// A fanned line cast whose bodies leave one after another.
    Volley,
}

/// Where a body's launch delay comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Stagger {
    /// What the flight mode wants: a ripple for `Volley`, the hash for `Fall`, none for the rest.
    #[default]
    Auto,
    None,
    /// Index order: body 0 first, the last body last.
    Ripple,
    /// A hash of the landing point on a lattice, blended with a radial ordering.
    Hash,
}

/// An ordering key, 0..1, for a point on the floor: a hash of the lattice cell (`cell` metres)
/// the point is in, so neighbours share a key and a zone fills in patches. `seed` is the cast's,
/// so no two casts fill in the same order.
pub fn spatial_stagger(x: f32, z: f32, cell: f32, seed: f32) -> f32 {
    // (In doubles, as the reference: the products are too large for single precision.)
    let size = (cell as f64).max(0.01);
    let cx = (x as f64 / size).floor();
    let cz = (z as f64 / size).floor();
    let seed = seed as f64;
    // Two hashes of the same cell folded together: one sine hash alone bands along the diagonal.
    let a = (cx * 127.1 + cz * 311.7 + seed * 74.7).sin() * 43_758.545_312_3;
    let b = (cx * 269.5 + cz * 183.3 - seed * 41.3).sin() * 24_634.634_534_5;
    let h = (a - a.floor()) * 0.65 + (b - b.floor()) * 0.35;
    (h - h.floor()) as f32
}

/// Every measurement `update` reads, with its default (the reference's `projectileParams()`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectileParams {
    /* what is flying */
    pub mode: FlightMode,
    pub stagger: Stagger,
    /// Live bodies, up to the capacity.
    pub count: f32,
    /// Body radius in metres, and the fraction it varies by.
    pub radius: f32,
    pub size_jitter: f32,
    /// Scale along the aligned axis (needs `align`).
    pub stretch: f32,
    /// 0 tumbles freely, 1 lays the body's +Y along its heading.
    pub align: f32,
    /// Tumble, radians a second.
    pub spin: f32,
    /// Seconds the birth flash takes to fade.
    pub flash: f32,

    /* the launch */
    /// Metres downrange of the caster, to its side, and off the floor.
    pub hand_forward: f32,
    pub hand_side: f32,
    pub hand_height: f32,
    /// `Volley`: half the width of the fan the bodies leave in, metres.
    pub fan_width: f32,

    /* the landing */
    /// Metres off the floor at the target.
    pub land_height: f32,
    /// Metres either way across the cast line, and along it.
    pub spread_side: f32,
    pub spread_forward: f32,
    /// Land on the far disc instead of the line's end.
    pub land_in_zone: bool,
    /// That disc, metres.
    pub zone_radius: f32,
    /// 0.5 even, less crowds the rim, more crowds the middle.
    pub zone_bias: f32,

    /* the curve */
    /// Easing exponent on launch to land (more than 1 speeds up).
    pub path_curve: f32,
    /// Loft, metres.
    pub apex: f32,
    /// More than 1 flattens the top of the lob.
    pub apex_curve: f32,
    /// Weave at launch, metres: across and up.
    pub weave_side: f32,
    pub weave_up: f32,
    /// Cycles over the flight: across and up.
    pub weave_turns: f32,
    pub weave_turns_up: f32,
    /// Radians the vertical weave leads by.
    pub weave_phase: f32,
    /// More than 0 pulls the weave to zero exactly at the target.
    pub weave_decay: f32,

    /* the fall */
    /// Metres behind the caster the vanishing point sits, and above the floor.
    pub sky_back: f32,
    pub sky_height: f32,
    /// Metres of spread about it (0: every body leaves the same point).
    pub sky_scatter: f32,

    /* the clock */
    /// Seconds one body is in the air, and the fraction it varies by.
    pub flight_time: f32,
    pub speed_jitter: f32,
    /// Seconds before the first body leaves.
    pub lead: f32,
    /// Seconds the staggered launches are spread over.
    pub window: f32,
    /// 1 fills outward from the centre, -1 inward from the rim.
    pub fill_bias: f32,
    /// 0 radial order only, 1 the hash only.
    pub fill_scatter: f32,
    /// The hash lattice's size, metres.
    pub hash_cell: f32,
    /// Seconds a landed body stays on the floor.
    pub linger: f32,
    /// Body radii it sinks over that time.
    pub sink: f32,

    /* the rut */
    /// `Roll`: the most the body presses on the floor, 0..1.
    pub load: f32,

    /* the trail */
    /// Seconds of flight the tail reaches back over.
    pub trail_span: f32,
    /// Seconds the tail takes to catch up after landing.
    pub trail_burn: f32,
    /// Metres at the head.
    pub trail_width: f32,
    /// More than 1 sharpens the tail to a point.
    pub trail_taper: f32,
    /// Metres the tail floats above the flown path.
    pub trail_lift: f32,
    pub trail_opacity: f32,
    pub trail_glow: f32,
    /// How tightly light crowds the centre line.
    pub trail_core: f32,
    /// More than 0 keeps the brightness near the body.
    pub trail_head_bias: f32,
    pub trail_noise: f32,
    /// Features a metre.
    pub trail_noise_scale: f32,
    pub trail_noise_speed: f32,
    /// Metres of soft fade against the scene.
    pub trail_soft_fade: f32,
}

impl Default for ProjectileParams {
    fn default() -> Self {
        ProjectileParams {
            mode: FlightMode::Arc,
            stagger: Stagger::Auto,
            count: 1.0,
            radius: 0.35,
            size_jitter: 0.25,
            stretch: 1.0,
            align: 0.0,
            spin: 4.0,
            flash: 0.12,

            hand_forward: 0.55,
            hand_side: 0.34,
            hand_height: 1.35,
            fan_width: 0.5,

            land_height: 0.0,
            spread_side: 0.0,
            spread_forward: 0.0,
            land_in_zone: false,
            zone_radius: 4.0,
            zone_bias: 0.5,

            path_curve: 1.0,
            apex: 1.6,
            apex_curve: 1.0,
            weave_side: 0.0,
            weave_up: 0.0,
            weave_turns: 1.5,
            weave_turns_up: 2.5,
            weave_phase: PI * 0.5,
            weave_decay: 1.6,

            sky_back: 9.0,
            sky_height: 26.0,
            sky_scatter: 0.4,

            flight_time: 0.7,
            speed_jitter: 0.15,
            lead: 0.0,
            window: 0.9,
            fill_bias: -1.0,
            fill_scatter: 0.55,
            hash_cell: 1.1,
            linger: 0.0,
            sink: 1.2,

            load: 1.0,

            trail_span: 0.3,
            trail_burn: 0.22,
            trail_width: 0.16,
            trail_taper: 1.4,
            trail_lift: 0.0,
            trail_opacity: 1.0,
            trail_glow: 1.4,
            trail_core: 2.2,
            trail_head_bias: 0.45,
            trail_noise: 0.5,
            trail_noise_scale: 1.6,
            trail_noise_speed: 0.6,
            trail_soft_fade: 0.4,
        }
    }
}

/// The reference's `projectileParams()`.
pub fn projectile_params() -> ProjectileParams {
    ProjectileParams::default()
}

/// How a projectile is made.
#[derive(Clone, Debug)]
pub struct ProjectileOptions {
    /// The most bodies.
    pub capacity: usize,
    /// Makes the strip of trails.
    pub trail: bool,
    /// Samples along one trail.
    pub trail_nodes: usize,
    /// The trails add light (else ordinary transparency).
    pub trail_additive: bool,
    /// The bodies' place among transparent things at the same depth.
    pub render_order: f32,
    /// The bodies cast and receive shadows (for a lit body shape).
    pub cast_shadow: bool,
    /// Names the trail's shape.
    pub name: Option<String>,
}

impl Default for ProjectileOptions {
    fn default() -> Self {
        ProjectileOptions { capacity: 48, trail: true, trail_nodes: 28, trail_additive: true, render_order: 2.0, cast_shadow: false, name: None }
    }
}

/// One body's rolls: every field is unitless.
#[derive(Clone, Copy, Debug)]
pub struct Dice {
    /// 0..1, for anything.
    pub seed: f32,
    /// 0..1 of a turn: the bearing of the landing point.
    pub angle: f32,
    /// 0..1: the radius fraction before the bias exponent.
    pub radial: f32,
    /// -1..1 across the cast line, and along it.
    pub lateral: f32,
    pub depth: f32,
    /// -1..1: flight time, and radius.
    pub speed: f32,
    pub size: f32,
    /// 0..1 of a turn: the weave's phase.
    pub phase: f32,
    /// -1..1: the weave's size and handedness, and the tumble rate.
    pub weave: f32,
    pub spin: f32,
    /// The tumble axis, length 1.
    pub axis: Vec3,
}

impl Default for Dice {
    fn default() -> Self {
        Dice { seed: 0.0, angle: 0.0, radial: 0.0, lateral: 0.0, depth: 0.0, speed: 0.0, size: 0.0, phase: 0.0, weave: 0.0, spin: 0.0, axis: Vec3::Y }
    }
}

fx_uniforms! {
    pub struct TrailU {
        /// Seconds since the cast began.
        clock: f32,
        /// The cast's lateral unit vector.
        side_axis: Vec3,
        path_curve: f32,
        apex: f32,
        apex_curve: f32,
        weave_side: f32,
        weave_up: f32,
        weave_turns: f32,
        weave_turns_up: f32,
        weave_phase: f32,
        weave_decay: f32,
        trail_span: f32,
        trail_burn: f32,
        trail_width: f32,
        trail_taper: f32,
        trail_lift: f32,
        /// At the head, then towards the tail.
        color_a: Vec3,
        color_b: Vec3,
        color_c: Vec3,
        color_d: Vec3,
        opacity: f32,
        glow: f32,
        core: f32,
        head_bias: f32,
        noise: f32,
        noise_scale: f32,
        noise_speed: f32,
        soft_fade: f32,
        /// The spellbook's glow.
        global_glow: f32,
        /// 1: the trails add light.
        additive: f32,
    }
}

/// The body's unit geometry, as the projectile keeps it.
struct Body {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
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
    let uvs: Vec<[f32; 2]> = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(VertexAttributeValues::Float32x2(v)) if v.len() == positions.len() => v.clone(),
        _ => vec![[0.0, 0.0]; positions.len()],
    };
    Body { positions, normals, uvs, indices }
}

/// Bodies in flight, and their trails. A spell owns it: made in the spell's `new`, rolled in
/// `on_spawn`, flown by `update` every frame, hidden by `reset` in `on_destroy`.
pub struct Projectile {
    capacity: usize,
    body: ShapeId,
    template: Body,
    shape_hash: String,
    trail: Option<ShapeId>,
    trail_nodes: usize,
    trail_u: TrailU,

    /// Each body's rolls.
    pub dice: Vec<Dice>,
    /// Endpoints, worked out again every frame.
    launch_points: Vec<Vec3>,
    land_points: Vec<Vec3>,
    slot_points: Vec<Vec3>,
    landed: Vec<bool>,

    /// The bodies that landed on the last `update` (by index): read it straight after.
    pub arrivals: Vec<usize>,
    /// `Roll`: where the body touches the floor, and how hard (0..1).
    pub contact: Vec3,
    pub contact_load: f32,

    live_bodies: usize,
    live_trails: usize,
    /// The cast's seed, as given to `roll`.
    pub seed: f32,

    origin: Vec3,
    direction: Vec3,
    side: Vec3,
    length: f32,
    /// What the last `update` was given.
    p: ProjectileParams,
}

impl Projectile {
    /// `body` is the bodies' shape: its mesh is one body in unit space (+Y is the end that
    /// arrives first when `align` is 1), its shader has a `@vertex` that reads the layout in this
    /// module's notes.
    pub fn new(fx: &mut Fx, mut body: ShapeDesc, options: ProjectileOptions) -> Self {
        let capacity = options.capacity.max(1);
        let template = body_of(&body.mesh);
        body.depth_bias = options.render_order;
        body.shadows = options.cast_shadow;
        let label = options.name.clone().unwrap_or_else(|| body.name.clone());
        let body = fx.shapes.add(body);
        fx.shapes.get_mut(body).visible = false;

        let trail_nodes = options.trail_nodes.max(2);
        let trail = options.trail.then(|| {
            let mut desc = shape_desc::<TrailU>(format!("{label}.trails"), Mesh::from(Triangle3d::default()), "vfx/projectile.wesl", include_str!("projectile.wesl"), if options.trail_additive { FxBlend::Add } else { FxBlend::Blend }, true);
            desc.reads_depth = true;
            // After the smoke so a plume can hide it, before the additive particles.
            desc.depth_bias = 11.0;
            let id = fx.shapes.add(desc);
            fx.shapes.get_mut(id).visible = false;
            id
        });
        let trail_u = TrailU {
            side_axis: Vec3::X,
            path_curve: 1.0,
            apex_curve: 1.0,
            weave_turns: 1.0,
            weave_turns_up: 1.0,
            weave_phase: PI * 0.5,
            weave_decay: 1.6,
            trail_span: 0.35,
            trail_burn: 0.25,
            trail_width: 0.18,
            trail_taper: 1.4,
            color_a: Vec3::ONE,
            color_b: Color::srgb_u8(0xff, 0xc2, 0x7a).to_linear().to_vec3(),
            color_c: Color::srgb_u8(0xa0, 0x3a, 0x12).to_linear().to_vec3(),
            color_d: Color::srgb_u8(0x10, 0x08, 0x06).to_linear().to_vec3(),
            opacity: 1.0,
            glow: 1.4,
            core: 2.2,
            head_bias: 0.45,
            noise: 0.5,
            noise_scale: 1.6,
            noise_speed: 0.6,
            soft_fade: 0.4,
            global_glow: 1.0,
            additive: if options.trail_additive { 1.0 } else { 0.0 },
            ..default()
        };

        Projectile {
            capacity,
            body,
            template,
            shape_hash: String::new(),
            trail,
            trail_nodes,
            trail_u,
            dice: vec![Dice::default(); capacity],
            launch_points: vec![Vec3::ZERO; capacity],
            land_points: vec![Vec3::ZERO; capacity],
            slot_points: vec![Vec3::ZERO; capacity],
            landed: vec![false; capacity],
            arrivals: Vec::with_capacity(capacity),
            contact: Vec3::ZERO,
            contact_load: 0.0,
            live_bodies: 0,
            live_trails: 0,
            seed: 0.0,
            origin: Vec3::ZERO,
            direction: Vec3::Z,
            side: Vec3::X,
            length: 1.0,
            p: ProjectileParams::default(),
        }
    }

    /// The bodies' shape, to set its shader's numbers each frame.
    pub fn body(&self) -> ShapeId {
        self.body
    }

    /// The trails' shape, if it has trails.
    pub fn trail(&self) -> Option<ShapeId> {
        self.trail
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Bodies drawn on the last update: for the spell's `instance_count`.
    pub fn count(&self) -> usize {
        self.live_bodies
    }

    /// Trails drawn on the last update.
    pub fn live_trails(&self) -> usize {
        self.live_trails
    }

    /// How many bodies landed on the last `update`.
    pub fn arrival_count(&self) -> usize {
        self.arrivals.len()
    }

    /// One for the bodies, one more if they carry trails.
    pub fn draw_calls(&self) -> usize {
        if self.trail.is_some() { 2 } else { 1 }
    }

    /// The trails' numbers, for anything the params don't cover (written on the next `update`).
    pub fn trail_uniforms(&mut self) -> &mut TrailU {
        &mut self.trail_u
    }

    /// Head to tail colours. Without `d` the tail has `c`.
    pub fn set_trail_colors(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Option<Vec3>) {
        self.trail_u.color_a = a;
        self.trail_u.color_b = b;
        self.trail_u.color_c = c;
        self.trail_u.color_d = d.unwrap_or(c);
    }

    /// Rebuilds the body's unit geometry when a shape setting moves: `key` names the settings
    /// the shape is made from, and `make` runs only when it has changed (the reference's
    /// `shapeKey` and geometry factory). Call it before `update`.
    pub fn sync_geometry(&mut self, key: &str, make: impl FnOnce() -> Mesh) {
        if key == self.shape_hash {
            return;
        }
        self.shape_hash = key.to_string();
        self.template = body_of(&make());
    }

    /// The cast's frame: call it every frame before `update`.
    pub fn set_basis(&mut self, origin: Vec3, direction: Vec3, side: Vec3, length: f32) -> &mut Self {
        self.origin = origin;
        self.direction = direction;
        self.side = side;
        self.length = length.max(0.01);
        self
    }

    /// Rolls every body's dice again: in `on_spawn` only. `seed` is the cast's (rolled here if
    /// `None`).
    pub fn roll(&mut self, fx: &mut Fx, seed: Option<f32>) -> &mut Self {
        self.seed = seed.unwrap_or_else(|| fx.rand() * 100.0);
        for d in &mut self.dice {
            d.seed = fx.rand();
            d.angle = fx.rand();
            d.radial = fx.rand();
            d.lateral = fx.rand() * 2.0 - 1.0;
            d.depth = fx.rand() * 2.0 - 1.0;
            d.speed = fx.rand() * 2.0 - 1.0;
            d.size = fx.rand() * 2.0 - 1.0;
            d.phase = fx.rand();
            d.weave = fx.rand() * 2.0 - 1.0;
            d.spin = fx.rand() * 2.0 - 1.0;

            // Even over the sphere: the angle from a uniform cosine, or the axes bunch at the poles.
            let phi = (fx.rand() * 2.0 - 1.0).acos();
            let theta = fx.rand() * TAU;
            let sin_phi = phi.sin();
            d.axis = Vec3::new(sin_phi * theta.cos(), phi.cos(), sin_phi * theta.sin());
        }
        self.landed.fill(false);
        self.arrivals.clear();
        self
    }

    /// Hides everything; the projectile can be used again.
    pub fn reset(&mut self, fx: &mut Fx) {
        self.live_bodies = 0;
        self.live_trails = 0;
        self.arrivals.clear();
        self.contact_load = 0.0;
        fx.shapes.get_mut(self.body).visible = false;
        if let Some(trail) = self.trail {
            fx.shapes.get_mut(trail).visible = false;
        }
        self.landed.fill(false);
    }

    /// How many bodies this cast flies.
    fn body_count(&self, p: &ProjectileParams) -> usize {
        (p.count.round().max(0.0) as usize).min(self.capacity)
    }

    /// Where a body leaves from, metres.
    fn resolve_launch(&self, i: usize, p: &ProjectileParams) -> Vec3 {
        let d = &self.dice[i];

        if p.mode == FlightMode::Fall {
            // One shared vanishing point, above and behind the caster, with a little scatter.
            let mut out = self.origin + self.direction * (-p.sky_back + d.depth * p.sky_scatter) + self.side * (d.lateral * p.sky_scatter);
            out.y = p.sky_height;
            return out;
        }

        let mut out = self.origin + self.direction * p.hand_forward + self.side * p.hand_side;
        // A volley leaves the hand as a fan rather than from one point.
        if p.mode == FlightMode::Volley {
            let total = self.body_count(p);
            let fan = if total > 1 { (i as f32 / (total - 1) as f32) * 2.0 - 1.0 } else { 0.0 };
            out += self.side * (fan * p.fan_width);
        }
        out.y = if p.mode == FlightMode::Roll { self.radius(i, p) } else { p.hand_height };
        out
    }

    /// Where a body lands, metres.
    fn resolve_land(&self, i: usize, p: &ProjectileParams) -> Vec3 {
        let d = &self.dice[i];

        let mut out = if p.mode == FlightMode::Fall || p.land_in_zone {
            // Even over the disc at bias 0.5.
            let radius = p.zone_radius * saturate(d.radial).powf(p.zone_bias.max(0.05));
            let angle = d.angle * TAU;
            self.origin + self.direction * (self.length + radius * angle.sin()) + self.side * (radius * angle.cos())
        } else {
            self.origin + self.direction * (self.length + d.depth * p.spread_forward) + self.side * (d.lateral * p.spread_side)
        };

        out.y = if p.mode == FlightMode::Roll { self.radius(i, p) } else { p.land_height };
        out
    }

    /// Body radius, metres.
    fn radius(&self, i: usize, p: &ProjectileParams) -> f32 {
        (p.radius * (1.0 + p.size_jitter * self.dice[i].size)).max(0.005)
    }

    /// A body's launch delay, seconds (after its landing point is known).
    fn launch_delay(&self, i: usize, p: &ProjectileParams) -> f32 {
        let mut mode = p.stagger;
        if mode == Stagger::Auto {
            mode = match p.mode {
                FlightMode::Fall => Stagger::Hash,
                FlightMode::Volley => Stagger::Ripple,
                _ => Stagger::None,
            };
        }

        let mut order = 0.0;
        if mode == Stagger::Ripple {
            let total = self.body_count(p);
            order = if total > 1 { i as f32 / (total - 1) as f32 } else { 0.0 };
        } else if mode == Stagger::Hash {
            let land = self.land_points[i];
            // Radial ordering first: 1 fills outward from the centre, -1 inward from the rim.
            let radial = saturate(saturate(self.dice[i].radial).powf(p.zone_bias.max(0.05)));
            let radial_order = saturate(0.5 + p.fill_bias * (radial - 0.5));
            let hashed = spatial_stagger(land.x, land.z, p.hash_cell, self.seed);
            order = saturate(lerp(radial_order, hashed, saturate(p.fill_scatter)));
        }

        p.lead + p.window * order
    }

    /// A body's flight time, seconds.
    fn flight_time(&self, i: usize, p: &ProjectileParams) -> f32 {
        (p.flight_time * (1.0 + p.speed_jitter * self.dice[i].speed)).max(0.02)
    }

    /// The flight: the same curve `path_at` in projectile.wesl draws the trail along.
    fn path_point(&self, i: usize, tau: f32, p: &ProjectileParams) -> Vec3 {
        let d = &self.dice[i];
        let t = saturate(tau);
        let s = t.powf(p.path_curve.max(0.01));

        let mut out = self.launch_points[i].lerp(self.land_points[i], s);
        out.y += p.apex * (PI * t).sin().max(0.0).powf(p.apex_curve.max(0.05));

        let decay = (1.0 - t).powf(p.weave_decay.max(0.0));
        let phase = d.phase * TAU;
        out += self.side * (p.weave_side * d.weave * decay * (TAU * p.weave_turns * t + phase).sin());
        out.y += p.weave_up * d.weave * decay * (TAU * p.weave_turns_up * t + phase + p.weave_phase).sin();
        out
    }

    /// The heading at `tau`, length 1: found by stepping, so it follows every setting.
    fn heading(&self, i: usize, tau: f32, p: &ProjectileParams) -> Vec3 {
        let out = self.path_point(i, tau + EPSILON, p) - self.path_point(i, tau - EPSILON, p);
        if out.length_squared() < 1e-10 { self.direction } else { out.normalize() }
    }

    /// Rebuilds every body and trail from the live params. `now` is seconds since the cast
    /// began (or any clock of the spell's). `arrivals` then holds the bodies that landed on this
    /// call; they aren't raised again.
    pub fn update(&mut self, fx: &mut Fx, now: f32, params: &ProjectileParams) {
        let p = *params;
        self.p = p;

        let count = self.body_count(&p);
        let linger = p.linger.max(0.0);
        let trail_burn = p.trail_burn.max(0.001);
        let align = saturate(p.align);

        let mut body_slot = 0;
        let mut trail_slot = 0;
        self.arrivals.clear();
        self.contact_load = 0.0;

        let verts = self.template.positions.len();
        let mut positions: Vec<[f32; 3]> = Vec::with_capacity(count * verts);
        let mut normals: Vec<[f32; 3]> = Vec::with_capacity(count * verts);
        let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(count * verts);
        let mut fx0: Vec<[f32; 4]> = Vec::with_capacity(count * verts);
        let mut fx1: Vec<[f32; 4]> = Vec::with_capacity(count * verts);
        let mut fx2: Vec<[f32; 4]> = Vec::with_capacity(count * verts);
        let mut indices: Vec<u32> = Vec::with_capacity(count * self.template.indices.len());

        let nodes = self.trail_nodes;
        let mut t_positions: Vec<[f32; 3]> = Vec::new();
        let mut t_launch: Vec<[f32; 4]> = Vec::new();
        let mut t_land: Vec<[f32; 4]> = Vec::new();
        let mut t_dice: Vec<[f32; 4]> = Vec::new();
        let mut t_indices: Vec<u32> = Vec::new();

        for i in 0..count {
            let d = self.dice[i];
            self.launch_points[i] = self.resolve_launch(i, &p);
            self.land_points[i] = self.resolve_land(i, &p);

            let delay = self.launch_delay(i, &p);
            let flight = self.flight_time(i, &p);
            // Seconds since this body left.
            let since = now - delay;
            let tau = since / flight;

            // Arrivals, worked out again rather than remembered.
            if tau >= 1.0 {
                if !self.landed[i] {
                    self.landed[i] = true;
                    self.arrivals.push(i);
                }
            } else if self.landed[i] {
                // A setting can put a landed body back in the air.
                self.landed[i] = false;
            }

            if tau < 0.0 {
                continue;
            }

            // Seconds since landing (negative in flight).
            let over = (tau - 1.0) * flight;

            if self.trail.is_some() && (tau <= 1.0 || over <= trail_burn) {
                let launch = self.launch_points[i];
                let land = self.land_points[i];
                let base = t_positions.len() as u32;
                for n in 0..nodes {
                    let v = n as f32 / (nodes - 1) as f32;
                    for side in [-1.0, 1.0] {
                        t_positions.push([v, side, 0.0]);
                        t_launch.push([launch.x, launch.y, launch.z, delay]);
                        t_land.push([land.x, land.y, land.z, flight]);
                        t_dice.push([d.seed, d.phase, d.weave, d.spin]);
                    }
                }
                for n in 0..(nodes - 1) as u32 {
                    let a = base + n * 2;
                    t_indices.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
                }
                trail_slot += 1;
            }

            if tau > 1.0 && over > linger {
                continue;
            }

            let held = tau.min(1.0);
            let mut point = self.path_point(i, held, &p);
            let radius = self.radius(i, &p);

            // A body sinks into the floor as it lingers rather than blinking out.
            if over > 0.0 && p.sink > 0.0 {
                point.y -= (over / linger.max(0.001)) * p.sink * radius;
            }

            self.slot_points[body_slot] = point;

            let mut spin = if p.mode == FlightMode::Roll {
                // Rolling: the point of contact is at rest, so the angle is distance over radius
                // and nothing else. A body moving along `direction` turns about `side`, forward.
                let travelled = self.launch_points[i].distance(point);
                // Where the body presses, and how hard: flat while it rolls, zero once it stops.
                self.contact = point.with_y(0.0);
                self.contact_load = if tau <= 1.0 { saturate(p.load) } else { 0.0 };
                Quat::from_axis_angle(self.side, -travelled / radius.max(0.01))
            } else {
                Quat::from_axis_angle(d.axis, p.spin * d.spin * since.max(0.0))
            };

            if align > 0.0 {
                let aligned = Quat::from_rotation_arc(Vec3::Y, self.heading(i, held, &p));
                spin = spin.slerp(aligned, align);
            }

            let scale = Vec3::new(radius, radius * p.stretch.max(0.01), radius);
            // (Normals through an uneven scale: divided by it, then turned.)
            let inverse = Vec3::ONE / scale;
            let flash = saturate(1.0 - since / p.flash.max(0.001));
            let base = positions.len() as u32;
            for v in 0..verts {
                let local = self.template.positions[v];
                let normal = (spin * (self.template.normals[v] * inverse)).normalize_or_zero();
                positions.push((point + spin * (local * scale)).to_array());
                normals.push(normal.to_array());
                uvs.push(self.template.uvs[v]);
                fx0.push([local.x, local.y, local.z, d.seed]);
                fx1.push([normal.x, normal.y, normal.z, tau]);
                fx2.push([flash, radius, i as f32, since]);
            }
            indices.extend(self.template.indices.iter().map(|j| base + j));
            body_slot += 1;
        }

        self.live_bodies = body_slot;
        self.live_trails = trail_slot;

        let shape = fx.shapes.get_mut(self.body);
        shape.visible = body_slot > 0 && !indices.is_empty();
        if shape.visible {
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
            mesh.insert_attribute(ATTRIBUTE_FX[0], fx0);
            mesh.insert_attribute(ATTRIBUTE_FX[1], fx1);
            mesh.insert_attribute(ATTRIBUTE_FX[2], fx2);
            mesh.insert_indices(Indices::U32(indices));
            shape.set_mesh(mesh);
        }

        if let Some(trail) = self.trail {
            let u = &mut self.trail_u;
            u.clock = now;
            u.side_axis = self.side;
            u.path_curve = p.path_curve;
            u.apex = p.apex;
            u.apex_curve = p.apex_curve;
            u.weave_side = p.weave_side;
            u.weave_up = p.weave_up;
            u.weave_turns = p.weave_turns;
            u.weave_turns_up = p.weave_turns_up;
            u.weave_phase = p.weave_phase;
            u.weave_decay = p.weave_decay;
            u.trail_span = p.trail_span;
            u.trail_burn = p.trail_burn;
            u.trail_width = p.trail_width;
            u.trail_taper = p.trail_taper;
            u.trail_lift = p.trail_lift;
            u.opacity = p.trail_opacity;
            u.glow = p.trail_glow;
            u.core = p.trail_core;
            u.head_bias = p.trail_head_bias;
            u.noise = p.trail_noise;
            u.noise_scale = p.trail_noise_scale;
            u.noise_speed = p.trail_noise_speed;
            u.soft_fade = p.trail_soft_fade;
            u.global_glow = fx.g.glow;

            let shape = fx.shapes.get_mut(trail);
            shape.visible = trail_slot > 0 && p.trail_width > 0.0 && p.trail_opacity > 0.0;
            if shape.visible {
                let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, t_positions);
                mesh.insert_attribute(ATTRIBUTE_FX[0], t_launch);
                mesh.insert_attribute(ATTRIBUTE_FX[1], t_land);
                mesh.insert_attribute(ATTRIBUTE_FX[2], t_dice);
                mesh.insert_indices(Indices::U32(t_indices));
                shape.set_mesh(mesh);
            }
            self.trail_u.set(shape);
        }
    }

    /// Where a drawn body is: `slot` counts the bodies drawn on the last update.
    pub fn slot_position(&self, slot: usize) -> Vec3 {
        self.slot_points[slot.min(self.live_bodies.saturating_sub(1))]
    }

    /// Where body `index` lands, metres (after `update`).
    pub fn land_point(&self, index: usize) -> Vec3 {
        self.land_points[index.min(self.capacity - 1)]
    }

    /// Where body `index` is at `tau` of its flight (after `update`).
    pub fn point_at(&self, index: usize, tau: f32) -> Vec3 {
        self.path_point(index.min(self.capacity - 1), tau, &self.p)
    }

    /// The heading of body `index` at `tau`, length 1.
    pub fn heading_at(&self, index: usize, tau: f32) -> Vec3 {
        self.heading(index.min(self.capacity - 1), tau, &self.p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_the_references() {
        // Values from the reference's spatialStagger().
        assert!((spatial_stagger(1.3, -2.7, 1.1, 42.5) - 0.501_701_5).abs() < 1e-4);
        assert!((spatial_stagger(-0.2, 0.4, 0.5, 7.25) - 0.258_919_8).abs() < 1e-4);
    }

    #[test]
    fn neighbours_in_a_cell_share_a_key() {
        assert_eq!(spatial_stagger(0.1, 0.1, 1.0, 3.0), spatial_stagger(0.9, 0.9, 1.0, 3.0));
    }
}
