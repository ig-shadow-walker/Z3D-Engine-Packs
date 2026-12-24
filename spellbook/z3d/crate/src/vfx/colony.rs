//! Many small things behaving as one (the reference's `vfx/Colony`): the hive school's four
//! building blocks. They share a way of working: a structure without units is rolled once, and
//! every metre in it comes from the settings each frame.
//!
//! - [`ColonySwarm`]: a flock that settles onto a shape (a ball, wall, spear, fist, ring or
//!   column), morphs between two of them, carries a travelling density wave and can crawl on
//!   the floor. It is a [`Swarm`] with the colony part of the flock's shader driven.
//! - [`WebGraph`]: an orb web. Sagging strands between nodes, and the film in the faces those
//!   strands bound. Two draw calls.
//! - [`LatticeGrowth`]: a comb. Cells building outward from a seed, each on the lattice its own
//!   parent defined, with candidates that land on a placed cell refused. One draw call.
//! - [`PlateShell`]: a dome of plates. The Voronoi cells of a half sphere, each a solid plate
//!   that flies in and locks, with exact seams. One draw call.
//!
//! Each is made in a spell's `new`, placed and updated every frame, and reset in `on_destroy`.
//! `LatticeGrowth::update` and `PlateShell::update` take `now`, the seconds their build has been
//! running (both are staggered builds); `ColonySwarm` and `WebGraph` ignore it: their motion
//! runs on the shaders' shared clock.
//!
//! ```ignore
//! // In a spell's `new`:
//! let shell = PlateShell::new(fx, PlateShellOptions { capacity: 96, ..default() });
//! // Each frame:
//! shell.set_placement(centre, Some(c.direction));
//! shell.update(fx, since_landing, &PlateShellParams { sites: 46.0, seed, radius_x: 3.0, ..default() });
//! let closed = shell.progress(since_landing, &params);     // 0..1
//! let at = shell.plate_centre(index, &params);              // where plate `index` locks
//! // In `on_destroy`:
//! shell.reset(fx);
//! ```

use std::f64::consts::TAU as TAU64;
use std::ops::{Deref, DerefMut};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::math::saturate;
use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::swarm::{ColonyForm, Swarm, SwarmOptions, SwarmParams};

const TAU: f32 = std::f32::consts::TAU;

/// The golden angle, in radians: it spaces a spiral evenly.
const GOLDEN_ANGLE: f64 = std::f64::consts::PI * (3.0 - 2.236_067_977_499_79);

fn colour(text: &str) -> Vec3 {
    hex(text).unwrap_or(Vec3::ONE)
}

/// The reference's `hash11`, at the precision it runs at there: the structures below are grown
/// on the CPU from it.
fn hash11(n: f64) -> f64 {
    let s = (n * 127.1).sin() * 43_758.545_312_3;
    s - s.floor()
}

/// A number as the reference keeps it between steps (in a Float32Array), so the structures grown
/// here come out the same as there.
fn single(v: f64) -> f64 {
    v as f32 as f64
}

/// A mesh from positions, optional uvs and up to six vec4s a vertex. An empty one becomes a
/// single collapsed triangle, so the shape always has something to hold.
fn build_mesh(mut positions: Vec<[f32; 3]>, mut uvs: Option<Vec<[f32; 2]>>, mut extra: Vec<Vec<[f32; 4]>>, mut indices: Vec<u32>) -> Mesh {
    if positions.is_empty() {
        positions = vec![[0.0; 3]; 3];
        if let Some(uvs) = &mut uvs {
            *uvs = vec![[0.0; 2]; 3];
        }
        for values in &mut extra {
            *values = vec![[0.0; 4]; 3];
        }
        indices = vec![0, 1, 2];
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    if let Some(uvs) = uvs {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    }
    for (i, values) in extra.into_iter().enumerate() {
        mesh.insert_attribute(ATTRIBUTE_FX[i], values);
    }
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

// ---------------------------------------------------------------------------------------------
// 1. A flock that settles onto a shape
// ---------------------------------------------------------------------------------------------

/// The shapes a colony can settle into: few enough that each reads from across the arena at
/// agent scale. They are written in a unit space (x across, y up, z downrange); the metres come
/// afterwards from `shape_width`, `shape_height` and `shape_depth`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ColonyShape {
    /// A ball: the resting state.
    #[default]
    Ball = 0,
    /// A slab broadside to the caster.
    Wall = 1,
    /// A shaft with a spindle head, pointing downrange.
    Spear = 2,
    /// A closed fist: palm, four knuckles, a thumb folded across.
    Fist = 3,
    /// A torus about the cast's line: a hoop to fly through.
    Ring = 4,
    /// A standing pillar.
    Column = 5,
}

/// Names for an editor, in `ColonyShape`'s order.
pub const COLONY_SHAPE_NAMES: [&str; 6] = ["ball", "wall", "spear", "fist", "ring", "column"];

impl ColonyShape {
    /// The shape for a setting's number (rounded, held to 0..5).
    pub fn from_index(index: f32) -> ColonyShape {
        match index.round().clamp(0.0, 5.0) as u8 {
            1 => ColonyShape::Wall,
            2 => ColonyShape::Spear,
            3 => ColonyShape::Fist,
            4 => ColonyShape::Ring,
            5 => ColonyShape::Column,
            _ => ColonyShape::Ball,
        }
    }
}

/// Everything `ColonySwarm::update` reads (the reference's `colonySwarmParams()`): the flock's
/// own settings, and the shape, the wave and the crawl.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColonySwarmParams {
    /// The flock (see [`SwarmParams`]).
    pub swarm: SwarmParams,

    // The shape.
    pub shape_a: ColonyShape,
    /// The shape being morphed toward.
    pub shape_b: ColonyShape,
    /// 0 all A, 1 all B. The fields are blended, so the middle is a shape too.
    pub shape_blend: f32,
    /// 0 a flock, 1 the shape.
    pub condense: f32,
    /// Metres: half-extent across, up and downrange.
    pub shape_width: f32,
    pub shape_height: f32,
    pub shape_depth: f32,
    /// Metres from the lead: downrange, to the side, up.
    pub shape_forward: f32,
    pub shape_side: f32,
    pub shape_up: f32,
    /// Radians a second about the world's up.
    pub shape_spin: f32,
    /// 0 a shell of agents, 1 a solid body.
    pub shape_fill: f32,
    /// Descent steps, 1..4: 2 is soft, 4 is a shrink-wrap.
    pub shape_steps: f32,
    /// The share of each step taken; below 1 stops hollows ringing.
    pub shape_slack: f32,
    /// Slop off the surface, in the shape's own units: a crowd, not a membrane.
    pub shape_rough: f32,

    // The density wave.
    /// Metres of bunching along the wave.
    pub wave_amp: f32,
    /// Metres between crests, and metres a second they travel.
    pub wave_length: f32,
    pub wave_speed: f32,
    /// 0 the wave climbs, 1 it runs down the cast.
    pub wave_along: f32,

    // Crawling.
    /// 0 flying, 1 pinned to the floor.
    pub cling: f32,
    /// The floor's height, metres, and metres above it a crawler rides.
    pub floor_y: f32,
    pub crawl_height: f32,
}

impl Default for ColonySwarmParams {
    fn default() -> Self {
        ColonySwarmParams {
            swarm: SwarmParams::default(),
            shape_a: ColonyShape::Ball,
            shape_b: ColonyShape::Ball,
            shape_blend: 0.0,
            condense: 0.0,
            shape_width: 1.4,
            shape_height: 1.4,
            shape_depth: 1.4,
            shape_forward: 0.0,
            shape_side: 0.0,
            shape_up: 0.0,
            shape_spin: 0.35,
            shape_fill: 0.6,
            shape_steps: 3.0,
            shape_slack: 0.85,
            shape_rough: 0.06,
            wave_amp: 0.0,
            wave_length: 2.5,
            wave_speed: 3.0,
            wave_along: 0.0,
            cling: 0.0,
            floor_y: 0.0,
            crawl_height: 0.12,
        }
    }
}

/// The reference's `colonySwarmParams()`.
pub fn colony_swarm_params() -> ColonySwarmParams {
    ColonySwarmParams::default()
}

/// A [`Swarm`] that can settle onto a shape: everything a flock does, and a target shape, a
/// morph between two shapes, a travelling density wave and a floor-crawling mode. One draw call.
///
/// Every agent rolls one point and walks it onto the shape's distance field, so it keeps its own
/// place in the shape and morphs across with it. Drive `condense` and `shape_blend` from the
/// spell's beats: both of the block's ideas are transitions.
///
/// The flock's own operations (`set_basis`, `set_colors`, `roll`, `reset`, `lead_point`, `count`)
/// are the `Swarm`'s.
pub struct ColonySwarm {
    swarm: Swarm,
    /// What `update` was last given.
    p: ColonySwarmParams,
}

impl Deref for ColonySwarm {
    type Target = Swarm;
    fn deref(&self) -> &Swarm {
        &self.swarm
    }
}

impl DerefMut for ColonySwarm {
    fn deref_mut(&mut self) -> &mut Swarm {
        &mut self.swarm
    }
}

impl ColonySwarm {
    /// `options`: every `Swarm` option.
    pub fn new(fx: &mut Fx, options: SwarmOptions) -> Self {
        let silhouette = options.silhouette;
        let mut p = ColonySwarmParams::default();
        p.swarm.silhouette = silhouette;
        ColonySwarm { swarm: Swarm::new(fx, options), p }
    }

    /// Gives the shader this frame's settings. `now` is ignored, as the flock's is: the shape's
    /// spin and the density wave run on the shaders' shared clock, so a colony that has been in
    /// the air for four seconds doesn't start its surge again when it settles.
    pub fn update(&mut self, fx: &mut Fx, now: f32, p: &ColonySwarmParams) {
        self.p = *p;

        // One number instead of a vector: 0 a wave climbing a funnel, 1 a wave running down the
        // cast.
        let mut axis = Vec3::Y.lerp(self.swarm.direction().with_y(0.0001), saturate(p.wave_along));
        if axis.length_squared() < 1e-8 {
            axis = Vec3::Y;
        }
        let form = ColonyForm {
            shape_a: p.shape_a as u8 as f32,
            shape_b: p.shape_b as u8 as f32,
            shape_blend: p.shape_blend,
            condense: p.condense,
            shape_size: Vec3::new(p.shape_width, p.shape_height, p.shape_depth),
            shape_offset: Vec3::new(p.shape_forward, p.shape_side, p.shape_up),
            shape_spin: p.shape_spin,
            shape_fill: p.shape_fill,
            shape_steps: p.shape_steps,
            shape_slack: p.shape_slack,
            shape_rough: p.shape_rough,
            wave_amp: p.wave_amp,
            wave_length: p.wave_length,
            wave_speed: p.wave_speed,
            wave_axis: axis.normalize(),
            cling: p.cling,
            floor_y: p.floor_y,
            crawl_height: p.crawl_height,
        };
        self.swarm.update_form(fx, now, &p.swarm, &form);
    }

    /// Where the shape's centre is (cast space), for a light, a burst or an emitter: what the
    /// shader's `colony_target` builds the shape around.
    pub fn shape_centre(&self) -> Vec3 {
        let mut out = self.swarm.lead_point() + self.swarm.direction() * self.p.shape_forward + self.swarm.side() * self.p.shape_side;
        out.y += self.p.shape_up;
        out
    }
}

// ---------------------------------------------------------------------------------------------
// 2. A web: the graph and the film between its strands
// ---------------------------------------------------------------------------------------------

/// What a web is made with.
#[derive(Clone, Debug)]
pub struct WebGraphOptions {
    /// The most rings and spokes `rings` and `spokes` can ask for.
    pub max_rings: usize,
    pub max_spokes: usize,
    /// Segments along one strand: ten is enough for a sag.
    pub samples: usize,
    /// Quads a film panel has along each side. The panel is curved: 1 would draw its two
    /// triangles straight across the belly.
    pub film_subdiv: usize,
    pub additive: bool,
    pub render_order: f32,
    pub name: Option<String>,
}

impl Default for WebGraphOptions {
    fn default() -> Self {
        WebGraphOptions { max_rings: 8, max_spokes: 16, samples: 10, film_subdiv: 2, additive: false, render_order: 11.0, name: None }
    }
}

/// Everything `WebGraph::update` reads (the reference's `webGraphParams()`). `rings` and
/// `spokes` are the structure: changing either rebuilds the meshes on that frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WebGraphParams {
    // The graph.
    /// Rings of chords outside the hub, and radials: whole numbers.
    pub rings: f32,
    pub spokes: f32,
    /// Metres to the outer ring.
    pub radius: f32,
    /// 1 round, below 1 an ellipse lying down.
    pub squash: f32,
    /// Above 1 crowds the rings toward the rim, as a real web does.
    pub ring_curve: f32,
    /// A share of a ring's radius, and of a spoke's spacing.
    pub ring_jitter: f32,
    pub spoke_jitter: f32,
    /// Radians of shear per unit of radius.
    pub twist: f32,
    /// Metres the whole disc sags at the rim, and of out-of-plane scatter.
    pub droop: f32,
    pub depth: f32,

    // The strands.
    /// Sag as a share of a strand's own span.
    pub slack: f32,
    /// Metres of breeze out of the plane, and its radians a second.
    pub sway: f32,
    pub sway_rate: f32,
    /// Metres, plus or minus a share, and what chords are multiplied by (so the radials read as
    /// the frame).
    pub strand_width: f32,
    pub width_jitter: f32,
    pub chord_width: f32,
    pub strand_opacity: f32,
    pub strand_glow: f32,
    /// The fibre highlight's exponent (the band across the threads) and its strength.
    pub silk_power: f32,
    pub silk_gain: f32,
    /// How much brighter a thread's spine is than its edge.
    pub core_bias: f32,

    // The film.
    /// Metres each panel bellies between its four threads.
    pub dish: f32,
    /// Higher is a thinner rim of visibility.
    pub graze_power: f32,
    pub film_opacity: f32,
    /// Times round the gradient from head-on to edge-on, and each face's offset along it.
    pub film_bands: f32,
    pub film_shift: f32,
    pub film_sheen: f32,
    pub film_sheen_power: f32,
    /// 0..1 of the faces that carry any film at all: never let it reach 1.
    pub film_fill: f32,
    /// 1 tears the rim first, 0 tears evenly.
    pub tear_bias: f32,
    pub film_glow: f32,

    // The spinning.
    /// 0..1 of the web that has been spun, and the width of the spinning front.
    pub grow: f32,
    pub grow_feather: f32,
    /// 0 the film fills ring by ring, 1 at random.
    pub order_scatter: f32,

    // Colour: none worked out from another.
    pub strand_color: Vec3,
    pub silk_color: Vec3,
    pub film_a: Vec3,
    pub film_b: Vec3,
    pub film_c: Vec3,
    pub film_d: Vec3,
    pub film_sheen_color: Vec3,
}

impl Default for WebGraphParams {
    fn default() -> Self {
        WebGraphParams {
            rings: 5.0,
            spokes: 12.0,
            radius: 3.2,
            squash: 0.82,
            ring_curve: 1.35,
            ring_jitter: 0.12,
            spoke_jitter: 0.22,
            twist: 0.25,
            droop: 0.35,
            depth: 0.28,
            slack: 0.09,
            sway: 0.05,
            sway_rate: 1.7,
            strand_width: 0.02,
            width_jitter: 0.35,
            chord_width: 0.75,
            strand_opacity: 1.0,
            strand_glow: 1.1,
            silk_power: 22.0,
            silk_gain: 1.6,
            core_bias: 0.5,
            dish: 0.07,
            graze_power: 2.6,
            film_opacity: 0.55,
            film_bands: 2.2,
            film_shift: 0.7,
            film_sheen: 0.8,
            film_sheen_power: 34.0,
            film_fill: 0.8,
            tear_bias: 0.65,
            film_glow: 1.0,
            grow: 1.0,
            grow_feather: 0.18,
            order_scatter: 0.25,
            strand_color: colour("#efe7d2"),
            silk_color: colour("#ffffff"),
            film_a: colour("#9fe8d8"),
            film_b: colour("#cfd2ff"),
            film_c: colour("#ffd9b0"),
            film_d: colour("#8fa8c8"),
            film_sheen_color: colour("#ffffff"),
        }
    }
}

/// The reference's `webGraphParams()`.
pub fn web_graph_params() -> WebGraphParams {
    WebGraphParams::default()
}

fx_uniforms! {
    pub struct WebStrandU {
        anchor: Vec3,
        axis_x: Vec3,
        axis_y: Vec3,
        normal_axis: Vec3,
        rings: f32,
        spokes: f32,
        radius: f32,
        squash: f32,
        ring_curve: f32,
        ring_jitter: f32,
        spoke_jitter: f32,
        twist: f32,
        droop: f32,
        depth: f32,
        slack: f32,
        sway: f32,
        sway_rate: f32,
        seed: f32,
        grow: f32,
        grow_feather: f32,
        strand_width: f32,
        width_jitter: f32,
        chord_width: f32,
        strand_color: Vec3,
        silk_color: Vec3,
        silk_power: f32,
        silk_gain: f32,
        strand_opacity: f32,
        strand_glow: f32,
        core_bias: f32,
        global_glow: f32,
        additive: f32,
    }
}

fx_uniforms! {
    pub struct WebFilmU {
        anchor: Vec3,
        axis_x: Vec3,
        axis_y: Vec3,
        normal_axis: Vec3,
        rings: f32,
        spokes: f32,
        radius: f32,
        squash: f32,
        ring_curve: f32,
        ring_jitter: f32,
        spoke_jitter: f32,
        twist: f32,
        droop: f32,
        depth: f32,
        slack: f32,
        sway: f32,
        sway_rate: f32,
        seed: f32,
        grow: f32,
        grow_feather: f32,
        dish: f32,
        order_scatter: f32,
        film_a: Vec3,
        film_b: Vec3,
        film_c: Vec3,
        film_d: Vec3,
        film_sheen_color: Vec3,
        graze_power: f32,
        film_opacity: f32,
        film_bands: f32,
        film_shift: f32,
        film_sheen: f32,
        film_sheen_power: f32,
        film_fill: f32,
        tear_bias: f32,
        film_glow: f32,
        global_glow: f32,
        additive: f32,
    }
}

/// Every strand of a `rings` x `spokes` web as a strip of `samples` segments. Each vertex
/// carries the two nodes it runs between as (ring, spoke), where it comes in the spinning, and
/// its kind (0 a radial, 1 a chord). Returns the mesh and the number of strands.
fn web_strand_mesh(rings: usize, spokes: usize, samples: usize) -> (Mesh, usize) {
    let mut strands: Vec<([f32; 4], [f32; 4])> = Vec::with_capacity(rings * spokes * 2);
    // Radials first, hub outward: the frame is laid before the spiral.
    for r in 0..rings {
        let order = 0.45 * ((r + 1) as f32 / rings as f32);
        for j in 0..spokes {
            strands.push(([r as f32 - 1.0, j as f32, r as f32, j as f32], [order, 0.0, 0.0, 0.0]));
        }
    }
    // Then the spiral, rim inward: the way the animal walks it.
    for r in 0..rings {
        let order = 0.5 + 0.5 * (1.0 - (r + 1) as f32 / rings as f32);
        for j in 0..spokes {
            strands.push(([r as f32, j as f32, r as f32, ((j + 1) % spokes) as f32], [order, 1.0, 0.0, 0.0]));
        }
    }

    let columns = samples + 1;
    let mut positions = Vec::with_capacity(strands.len() * columns * 2);
    let mut uvs = Vec::with_capacity(strands.len() * columns * 2);
    let mut ends = Vec::with_capacity(strands.len() * columns * 2);
    let mut info = Vec::with_capacity(strands.len() * columns * 2);
    let mut indices = Vec::with_capacity(strands.len() * samples * 6);
    for (n, (nodes, strand)) in strands.iter().enumerate() {
        let base = (n * columns * 2) as u32;
        for i in 0..columns {
            let u = i as f32 / samples as f32;
            for row in 0..2 {
                positions.push([u, if row == 0 { -1.0 } else { 1.0 }, 0.0]);
                uvs.push([u, row as f32]);
                ends.push(*nodes);
                info.push(*strand);
            }
        }
        for i in 0..samples as u32 {
            let a = base + i * 2;
            indices.extend_from_slice(&[a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
    }
    (build_mesh(positions, Some(uvs), vec![ends, info], indices), strands.len())
}

/// Every face of the web as a grid of `sub` x `sub` quads. Each vertex carries where on the face
/// it is (0..1 each way) and the face's four corner nodes, in the order the edge curves expect:
/// c0-c1 is the inner chord, c3-c2 the outer, c0-c3 and c1-c2 the two radials (swap a pair and
/// the film turns inside out). Returns the mesh and the number of faces.
fn web_film_mesh(rings: usize, spokes: usize, sub: usize) -> (Mesh, usize) {
    let per_face = (sub + 1) * (sub + 1);
    let faces = rings * spokes;
    let mut positions = Vec::with_capacity(faces * per_face);
    let mut inner = Vec::with_capacity(faces * per_face);
    let mut outer = Vec::with_capacity(faces * per_face);
    let mut indices = Vec::with_capacity(faces * sub * sub * 6);
    let mut face = 0u32;
    for r in 0..rings {
        for j in 0..spokes {
            let jn = (j + 1) % spokes;
            let base = face * per_face as u32;
            for a in 0..=sub {
                for b in 0..=sub {
                    positions.push([a as f32 / sub as f32, b as f32 / sub as f32, 0.0]);
                    inner.push([r as f32 - 1.0, j as f32, r as f32 - 1.0, jn as f32]);
                    outer.push([r as f32, jn as f32, r as f32, j as f32]);
                }
            }
            let row = (sub + 1) as u32;
            for a in 0..sub as u32 {
                for b in 0..sub as u32 {
                    let v00 = base + a * row + b;
                    let v10 = base + (a + 1) * row + b;
                    let v11 = base + (a + 1) * row + b + 1;
                    let v01 = base + a * row + b + 1;
                    indices.extend_from_slice(&[v00, v10, v11, v00, v11, v01]);
                }
            }
            face += 1;
        }
    }
    (build_mesh(positions, None, vec![inner, outer], indices), faces)
}

/// An orb web: radial strands from a hub out to a rim, chords between them, every strand sagging
/// by a share of its own span, and the film in the faces those strands bound. Two draw calls.
///
/// A node is (ring, spoke) and nothing else; ring -1 is the hub. Every metre is a setting, so
/// the whole web re-spans with `radius`, film included: the film is built from the same
/// functions the strands are (`colony.wesl`).
///
/// The film is a grazing-angle effect: it isn't there head-on. Put the caster somewhere they
/// will move, and keep `film_fill` under 1.
pub struct WebGraph {
    strand: ShapeId,
    film: ShapeId,
    max_rings: usize,
    max_spokes: usize,
    samples: usize,
    subdivision: usize,
    additive: bool,
    /// The rings and spokes the meshes were last built for.
    topology: Option<(usize, usize)>,
    strands: usize,
    faces: usize,
    anchor: Vec3,
    axis_x: Vec3,
    axis_y: Vec3,
    normal_axis: Vec3,
    /// The cast's number: it feeds the shader's rolls.
    pub seed: f32,
}

impl WebGraph {
    pub fn new(fx: &mut Fx, options: WebGraphOptions) -> Self {
        let max_rings = options.max_rings.max(1);
        let max_spokes = options.max_spokes.max(3);
        let samples = options.samples.max(2);
        let subdivision = options.film_subdiv.max(1);
        let label = options.name.unwrap_or_else(|| "WebGraph".to_string());
        let blend = if options.additive { FxBlend::Add } else { FxBlend::Blend };

        let rings = 5.min(max_rings);
        let spokes = 12.min(max_spokes);
        let (film_mesh, faces) = web_film_mesh(rings, spokes, subdivision);
        let mut desc = shape_desc::<WebFilmU>(format!("{label}:film"), film_mesh, "vfx/colony_film.wesl", include_str!("colony_film.wesl"), blend, true);
        desc.depth_bias = options.render_order;
        let film = fx.shapes.add(desc);
        fx.shapes.get_mut(film).visible = false;

        let (strand_mesh, strands) = web_strand_mesh(rings, spokes, samples);
        let mut desc = shape_desc::<WebStrandU>(format!("{label}:strands"), strand_mesh, "vfx/colony_strand.wesl", include_str!("colony_strand.wesl"), blend, true);
        desc.depth_bias = options.render_order + 1.0;
        let strand = fx.shapes.add(desc);
        fx.shapes.get_mut(strand).visible = false;

        WebGraph {
            strand,
            film,
            max_rings,
            max_spokes,
            samples,
            subdivision,
            additive: options.additive,
            topology: Some((rings, spokes)),
            strands,
            faces,
            anchor: Vec3::ZERO,
            axis_x: Vec3::X,
            axis_y: Vec3::Y,
            normal_axis: Vec3::Z,
            seed: 0.0,
        }
    }

    /// Two: the strands and the film.
    pub fn draw_calls(&self) -> usize {
        2
    }

    /// Live strands (a spell's `instance_count`).
    pub fn count(&self) -> usize {
        self.strands
    }

    pub fn strands(&self) -> usize {
        self.strands
    }

    /// Film panels.
    pub fn faces(&self) -> usize {
        self.faces
    }

    /// Rolls the web again (rolled from the cast's random numbers if `None`). The seed only
    /// feeds the shader's rolls, so this is safe at any time.
    pub fn roll(&mut self, fx: &mut Fx, seed: Option<f32>) -> &mut Self {
        self.seed = match seed {
            Some(seed) => seed,
            None => fx.rand() * 100.0,
        };
        self
    }

    /// Hides the web, ready for the next cast.
    pub fn reset(&mut self, fx: &mut Fx) {
        fx.shapes.get_mut(self.strand).visible = false;
        fx.shapes.get_mut(self.film).visible = false;
    }

    /// Where the web hangs and which way it faces. `anchor`: the hub, in metres. `normal`: out
    /// of the web's plane (for a line cast the cast's direction, so the web stands across the
    /// lane). `up`: what the web's own up is built from (the world's if `None`).
    pub fn set_placement(&mut self, anchor: Vec3, normal: Vec3, up: Option<Vec3>) -> &mut Self {
        self.anchor = anchor;
        let mut n = normal;
        if n.length_squared() < 1e-8 {
            n = Vec3::Z;
        }
        let n = n.normalize();
        let mut u = up.unwrap_or(Vec3::Y);
        if u.length_squared() < 1e-8 {
            u = Vec3::Y;
        }
        // Squared off against the normal, so a caster aiming steeply downhill doesn't get a web
        // sheared into a sliver.
        u -= n * u.dot(n);
        if u.length_squared() < 1e-8 {
            u = Vec3::Y - n * n.y;
        }
        let u = u.normalize();
        self.normal_axis = n;
        self.axis_y = u;
        self.axis_x = u.cross(n).normalize();
        self
    }

    /// Gives the shaders this frame's settings, rebuilding the meshes first if `rings` or
    /// `spokes` changed. `_now` is ignored: the breeze runs on the shaders' shared clock, and
    /// the spinning is `p.grow`, which the spell drives from its own beats.
    pub fn update(&mut self, fx: &mut Fx, _now: f32, p: &WebGraphParams) {
        let rings = (p.rings.round().max(1.0) as usize).clamp(1, self.max_rings);
        let spokes = (p.spokes.round().max(3.0) as usize).clamp(3, self.max_spokes);
        if self.topology != Some((rings, spokes)) {
            self.topology = Some((rings, spokes));
            let (mesh, strands) = web_strand_mesh(rings, spokes, self.samples);
            fx.shapes.get_mut(self.strand).set_mesh(mesh);
            self.strands = strands;
            let (mesh, faces) = web_film_mesh(rings, spokes, self.subdivision);
            fx.shapes.get_mut(self.film).set_mesh(mesh);
            self.faces = faces;
        }

        let global_glow = fx.g.glow;
        let additive = if self.additive { 1.0 } else { 0.0 };
        let shown = p.grow > 0.001 && p.radius > 0.0;

        let shape = fx.shapes.get_mut(self.strand);
        shape.visible = shown && p.strand_opacity > 0.0 && p.strand_width > 0.0;
        WebStrandU {
            anchor: self.anchor,
            axis_x: self.axis_x,
            axis_y: self.axis_y,
            normal_axis: self.normal_axis,
            rings: rings as f32,
            spokes: spokes as f32,
            radius: p.radius,
            squash: p.squash,
            ring_curve: p.ring_curve,
            ring_jitter: p.ring_jitter,
            spoke_jitter: p.spoke_jitter,
            twist: p.twist,
            droop: p.droop,
            depth: p.depth,
            slack: p.slack,
            sway: p.sway,
            sway_rate: p.sway_rate,
            seed: self.seed,
            grow: p.grow,
            grow_feather: p.grow_feather,
            strand_width: p.strand_width,
            width_jitter: p.width_jitter,
            chord_width: p.chord_width,
            strand_color: p.strand_color,
            silk_color: p.silk_color,
            silk_power: p.silk_power,
            silk_gain: p.silk_gain,
            strand_opacity: p.strand_opacity,
            strand_glow: p.strand_glow,
            core_bias: p.core_bias,
            global_glow,
            additive,
        }
        .set(shape);

        let shape = fx.shapes.get_mut(self.film);
        shape.visible = shown && p.film_opacity > 0.0 && p.film_fill > 0.0;
        WebFilmU {
            anchor: self.anchor,
            axis_x: self.axis_x,
            axis_y: self.axis_y,
            normal_axis: self.normal_axis,
            rings: rings as f32,
            spokes: spokes as f32,
            radius: p.radius,
            squash: p.squash,
            ring_curve: p.ring_curve,
            ring_jitter: p.ring_jitter,
            spoke_jitter: p.spoke_jitter,
            twist: p.twist,
            droop: p.droop,
            depth: p.depth,
            slack: p.slack,
            sway: p.sway,
            sway_rate: p.sway_rate,
            seed: self.seed,
            grow: p.grow,
            grow_feather: p.grow_feather,
            dish: p.dish,
            order_scatter: p.order_scatter,
            film_a: p.film_a,
            film_b: p.film_b,
            film_c: p.film_c,
            film_d: p.film_d,
            film_sheen_color: p.film_sheen_color,
            graze_power: p.graze_power,
            film_opacity: p.film_opacity,
            film_bands: p.film_bands,
            film_shift: p.film_shift,
            film_sheen: p.film_sheen,
            film_sheen_power: p.film_sheen_power,
            film_fill: p.film_fill,
            tear_bias: p.tear_bias,
            film_glow: p.film_glow,
            global_glow,
            additive,
        }
        .set(shape);
    }

    /// Where node (`ring`, `spoke`) is (cast space); ring -1 is the hub. Without the per-node
    /// jitter, which is rolled in the shader: within `ring_jitter` of where the strand is.
    pub fn node_point(&self, ring: f32, spoke: f32, p: &WebGraphParams) -> Vec3 {
        let rings = p.rings.round().max(1.0);
        let spokes = p.spokes.round().max(3.0);
        let curve = p.ring_curve.max(0.05);
        let rho = saturate((ring + 1.0) / rings).powf(curve);
        let a = (spoke / spokes) * TAU + p.twist * rho;
        let x = a.cos() * rho * p.radius;
        let y = a.sin() * rho * p.radius * p.squash - p.droop * rho * rho;
        self.anchor + self.axis_x * x + self.axis_y * y
    }
}

// ---------------------------------------------------------------------------------------------
// 3. A comb: lattice growth
// ---------------------------------------------------------------------------------------------

/// What a comb is made with.
#[derive(Clone, Debug)]
pub struct LatticeGrowthOptions {
    /// The most cells it will ever hold.
    pub capacity: usize,
    /// A cell's sides: 6 is a hive; 4 and 8 read too.
    pub sides: usize,
    /// Wall thickness, as a share of a cell's radius.
    pub wall: f32,
    /// How deep the recess goes, as a share of a cell's height.
    pub recess: f32,
    pub render_order: f32,
    /// Kept from the reference. Neither does anything here: a shape placed by its own vertex
    /// shader would cast its mesh's shadow, not the comb's.
    pub cast_shadow: bool,
    pub receive_shadow: bool,
    pub name: Option<String>,
}

impl Default for LatticeGrowthOptions {
    fn default() -> Self {
        LatticeGrowthOptions { capacity: 192, sides: 6, wall: 0.24, recess: 0.62, render_order: 2.0, cast_shadow: true, receive_shadow: true, name: None }
    }
}

/// Everything `LatticeGrowth::update` reads (the reference's `latticeGrowthParams()`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatticeGrowthParams {
    // The structure: changing any of these grows the comb again.
    /// Cells to try for, a whole number.
    pub cells: f32,
    /// The growth's dice.
    pub seed: f32,
    /// Turns of lattice drift a child may take from its parent.
    pub drift: f32,
    /// Lattice units: candidates closer than this to a placed cell are refused. Just under 1,
    /// so a clean neighbour passes and a drifted one doesn't: what makes the edge ragged.
    pub refuse: f32,
    /// 0..1: how readily it starts a new layer instead of spreading.
    pub climb: f32,
    /// 0..1: how much it prefers candidates further from the seed.
    pub outward: f32,
    /// The most stacked layers, a whole number.
    pub layers: f32,

    // The metres.
    /// Between the centres of neighbouring cells, and one cell's circumradius.
    pub pitch: f32,
    pub cell_radius: f32,
    /// Plus or minus a share, on height and radius.
    pub size_jitter: f32,
    /// A cell's height far from the seed and at it, and the lattice units over which the one
    /// falls to the other.
    pub height_base: f32,
    pub height_peak: f32,
    pub height_falloff: f32,
    /// Between stacked layers.
    pub layer_height: f32,
    /// The floor the comb stands on.
    pub base_y: f32,
    /// Metres a cell climbs out of the floor as it lands.
    pub rise: f32,

    // The clock.
    /// Seconds between one cell and the next, and seconds a cell takes to land.
    pub stagger: f32,
    pub grow_time: f32,
    /// The share it overshoots by on the way.
    pub overshoot: f32,
    /// 1 fully built, 0 fully withdrawn.
    pub retract: f32,

    // The look.
    /// Lattice units over which the gradient is walked.
    pub tint_radius: f32,
    pub tint_jitter: f32,
    /// 0 a hard terminator, 1 fully wrapped.
    pub wrap: f32,
    pub rim_pow: f32,
    pub rim_gain: f32,
    pub sheen_pow: f32,
    pub sheen_gain: f32,
    /// How hot the recess is.
    pub core_glow: f32,
    pub flash_gain: f32,
    pub glow: f32,

    // Colour: none worked out from another.
    pub comb_a: Vec3,
    pub comb_b: Vec3,
    pub comb_c: Vec3,
    pub comb_d: Vec3,
    pub core_color: Vec3,
    pub rim_color: Vec3,
    pub sheen_color: Vec3,
    pub flash_color: Vec3,
}

impl Default for LatticeGrowthParams {
    fn default() -> Self {
        LatticeGrowthParams {
            cells: 120.0,
            seed: 0.0,
            drift: 0.16,
            refuse: 0.94,
            climb: 0.15,
            outward: 0.55,
            layers: 4.0,
            pitch: 0.34,
            cell_radius: 0.2,
            size_jitter: 0.12,
            height_base: 0.22,
            height_peak: 1.1,
            height_falloff: 5.0,
            layer_height: 0.26,
            base_y: 0.0,
            rise: 0.35,
            stagger: 0.012,
            grow_time: 0.22,
            overshoot: 0.28,
            retract: 1.0,
            tint_radius: 7.0,
            tint_jitter: 0.14,
            wrap: 0.45,
            rim_pow: 3.2,
            rim_gain: 0.5,
            sheen_pow: 42.0,
            sheen_gain: 0.6,
            core_glow: 0.7,
            flash_gain: 1.4,
            glow: 1.0,
            comb_a: colour("#e8d27a"),
            comb_b: colour("#c8a03c"),
            comb_c: colour("#8a6218"),
            comb_d: colour("#3a2a10"),
            core_color: colour("#ffd24a"),
            rim_color: colour("#fff0b0"),
            sheen_color: colour("#fffbe8"),
            flash_color: colour("#fff6c8"),
        }
    }
}

/// The reference's `latticeGrowthParams()`.
pub fn lattice_growth_params() -> LatticeGrowthParams {
    LatticeGrowthParams::default()
}

fx_uniforms! {
    pub struct LatticeU {
        anchor: Vec3,
        axis_x: Vec3,
        axis_z: Vec3,
        now: f32,
        cell_pitch: f32,
        cell_radius: f32,
        size_jitter: f32,
        height_base: f32,
        height_peak: f32,
        height_falloff: f32,
        layer_height: f32,
        base_y: f32,
        rise: f32,
        stagger: f32,
        grow_time: f32,
        overshoot: f32,
        retract: f32,
        comb_a: Vec3,
        comb_b: Vec3,
        comb_c: Vec3,
        comb_d: Vec3,
        core_color: Vec3,
        rim_color: Vec3,
        sheen_color: Vec3,
        flash_color: Vec3,
        tint_radius: f32,
        tint_jitter: f32,
        wrap: f32,
        rim_pow: f32,
        rim_gain: f32,
        sheen_pow: f32,
        sheen_gain: f32,
        core_glow: f32,
        flash_gain: f32,
        glow: f32,
        global_glow: f32,
    }
}

/// One comb cell in its own space: circumradius 1 across, height 1 up, open at the top with a
/// rim and a recess. Not a prism: the wall's thickness, the shadowed recess behind it and the
/// floor down there are what say hive. Every face carries a kind, so the shader can light the
/// recess alone. Normals are flat and written out, and the cell is drawn two-sided.
struct CombCell {
    positions: Vec<[f32; 3]>,
    /// The normal, and the face's kind: 0 outer wall, 1 rim, 2 inner wall, 3 the recess's
    /// floor, 4 underside.
    normals: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

/// `wall`: wall thickness as a share of the circumradius; `depth`: the recess's depth as a share
/// of the height.
fn build_comb_cell(sides: usize, wall: f32, depth: f32) -> CombCell {
    let n = sides.max(3);
    let inner = (1.0 - wall).clamp(0.05, 0.98);
    let y_floor = (1.0 - depth).clamp(0.02, 0.98);

    let mut cell = CombCell { positions: Vec::with_capacity(n * 18), normals: Vec::with_capacity(n * 18), indices: Vec::with_capacity(n * 24) };
    fn put(cell: &mut CombCell, p: [f32; 3], normal: [f32; 3], kind: f32) -> u32 {
        cell.positions.push(p);
        cell.normals.push([normal[0], normal[1], normal[2], kind]);
        (cell.positions.len() - 1) as u32
    }

    for k in 0..n {
        let a0 = ((k as f32 + 0.5) / n as f32) * TAU;
        let a1 = ((k as f32 + 1.5) / n as f32) * TAU;
        let (x0, z0) = (a0.cos(), a0.sin());
        let (x1, z1) = (a1.cos(), a1.sin());
        // A wall's normal is the bisector of its two corners.
        let (mx, mz) = (x0 + x1, z0 + z1);
        let ml = mx.hypot(mz);
        let ml = if ml == 0.0 { 1.0 } else { ml };
        let (nx, nz) = (mx / ml, mz / ml);

        let quad = |cell: &mut CombCell, corners: [[f32; 3]; 4], normal: [f32; 3], kind: f32| {
            let a = put(cell, corners[0], normal, kind);
            let b = put(cell, corners[1], normal, kind);
            let c = put(cell, corners[2], normal, kind);
            let d = put(cell, corners[3], normal, kind);
            cell.indices.extend_from_slice(&[a, b, c, a, c, d]);
        };
        // The outer wall.
        quad(&mut cell, [[x0, 0.0, z0], [x1, 0.0, z1], [x1, 1.0, z1], [x0, 1.0, z0]], [nx, 0.0, nz], 0.0);
        // The rim, between the outer and inner polygons at full height.
        quad(&mut cell, [[x0, 1.0, z0], [x1, 1.0, z1], [x1 * inner, 1.0, z1 * inner], [x0 * inner, 1.0, z0 * inner]], [0.0, 1.0, 0.0], 1.0);
        // The inner wall, down into the recess: its normal points inward.
        quad(&mut cell, [[x0 * inner, 1.0, z0 * inner], [x1 * inner, 1.0, z1 * inner], [x1 * inner, y_floor, z1 * inner], [x0 * inner, y_floor, z0 * inner]], [-nx, 0.0, -nz], 2.0);

        let tri = |cell: &mut CombCell, corners: [[f32; 3]; 3], normal: [f32; 3], kind: f32| {
            let a = put(cell, corners[0], normal, kind);
            let b = put(cell, corners[1], normal, kind);
            let c = put(cell, corners[2], normal, kind);
            cell.indices.extend_from_slice(&[a, b, c]);
        };
        // The floor of the recess.
        tri(&mut cell, [[0.0, y_floor, 0.0], [x0 * inner, y_floor, z0 * inner], [x1 * inner, y_floor, z1 * inner]], [0.0, 1.0, 0.0], 3.0);
        // The underside.
        tri(&mut cell, [[0.0, 0.0, 0.0], [x1, 0.0, z1], [x0, 0.0, z0]], [0.0, -1.0, 0.0], 4.0);
    }
    cell
}

/// Buckets in the refusal's spatial hash: a power of two.
const LATTICE_BUCKETS: usize = 2048;

/// What the growth last ran against.
#[derive(Clone, Copy, PartialEq)]
struct LatticeStructure {
    cells: usize,
    seed: f32,
    drift: f32,
    refuse: f32,
    climb: f32,
    outward: f32,
    layers: i32,
}

/// A comb: cells building outward from a seed, each one on the lattice its own parent defined,
/// each landing on its own staggered clock. One draw call however many cells.
///
/// It is not a hex grid filled by radius. Each cell carries its own lattice frame, inherited
/// from its parent and turned by up to `drift` of a turn; a child buds one lattice unit away
/// along one of its parent's six directions. Locally the packing is exactly hexagonal, but two
/// branches that went round opposite sides of a void come back out of register, and the
/// candidate that lands within `refuse` of a placed cell is thrown away. That refusal puts a
/// seam where two growth fronts met, a hole where three did, and gives the comb a jagged edge
/// that follows its own history. `refuse` and `drift` are one control: start at 0.94 and 0.16.
pub struct LatticeGrowth {
    shape: ShapeId,
    capacity: usize,
    cell: CombCell,
    // The structure, all without units: lattice coordinates, the layer, the frame's turn (a
    // share of a turn) and the distance from the seed.
    x: Vec<f64>,
    z: Vec<f64>,
    layer: Vec<i32>,
    turn: Vec<f64>,
    rad: Vec<f64>,
    dice: Vec<f64>,
    /// The refusal's spatial hash: the last cell put in each bucket, and the one before each.
    head: Vec<i32>,
    next: Vec<i32>,
    cells: usize,
    structure: Option<LatticeStructure>,
    anchor: Vec3,
    axis_x: Vec3,
    axis_z: Vec3,
}

impl LatticeGrowth {
    pub fn new(fx: &mut Fx, options: LatticeGrowthOptions) -> Self {
        let capacity = options.capacity.max(1);
        let label = options.name.unwrap_or_else(|| "LatticeGrowth".to_string());
        let cell = build_comb_cell(options.sides, options.wall, options.recess);
        let mesh = build_mesh(Vec::new(), None, vec![Vec::new(), Vec::new(), Vec::new()], Vec::new());
        let desc = shape_desc::<LatticeU>(label, mesh, "vfx/colony_lattice.wesl", include_str!("colony_lattice.wesl"), FxBlend::Opaque, true);
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        LatticeGrowth {
            shape,
            capacity,
            cell,
            x: vec![0.0; capacity],
            z: vec![0.0; capacity],
            layer: vec![0; capacity],
            turn: vec![0.0; capacity],
            rad: vec![0.0; capacity],
            dice: vec![0.0; capacity],
            head: vec![-1; LATTICE_BUCKETS],
            next: vec![-1; capacity],
            cells: 0,
            structure: None,
            anchor: Vec3::ZERO,
            axis_x: Vec3::X,
            axis_z: Vec3::Z,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// One, however many cells.
    pub fn draw_calls(&self) -> usize {
        1
    }

    /// Cells that survived the refusal (a spell's `instance_count`).
    pub fn count(&self) -> usize {
        self.cells
    }

    pub fn cells(&self) -> usize {
        self.cells
    }

    /// Hides the comb, ready for the next cast.
    pub fn reset(&mut self, fx: &mut Fx) {
        fx.shapes.get_mut(self.shape).visible = false;
    }

    /// Where the comb sits and which way its lattice points. `anchor`: the seed cell, in
    /// metres. `forward`: the lattice's second axis (the first is worked out from it), so a
    /// cast's direction is the natural thing to pass; `None` is +z.
    pub fn set_placement(&mut self, anchor: Vec3, forward: Option<Vec3>) -> &mut Self {
        self.anchor = anchor;
        let mut f = forward.unwrap_or(Vec3::Z).with_y(0.0);
        if f.length_squared() < 1e-8 {
            f = Vec3::Z;
        }
        let f = f.normalize();
        self.axis_z = f;
        self.axis_x = Vec3::new(f.z, 0.0, -f.x);
        self
    }

    fn bucket(ix: i32, iz: i32, layer: i32) -> usize {
        ((ix.wrapping_mul(73_856_093) ^ iz.wrapping_mul(19_349_663) ^ layer.wrapping_mul(83_492_791)) as u32 as usize) & (LATTICE_BUCKETS - 1)
    }

    /// Whether a candidate lands on top of something already placed.
    fn refused(&self, x: f64, z: f64, layer: i32, refuse: f64) -> bool {
        let r2 = refuse * refuse;
        let cx = x.floor() as i32;
        let cz = z.floor() as i32;
        for dx in -1..=1 {
            for dz in -1..=1 {
                let mut i = self.head[Self::bucket(cx + dx, cz + dz, layer)];
                while i >= 0 {
                    let at = i as usize;
                    if self.layer[at] == layer {
                        let ex = self.x[at] - x;
                        let ez = self.z[at] - z;
                        if ex * ex + ez * ez < r2 {
                            return true;
                        }
                    }
                    i = self.next[at];
                }
            }
        }
        false
    }

    fn place(&mut self, x: f64, z: f64, layer: i32, turn: f64, n: usize) {
        self.x[n] = single(x);
        self.z[n] = single(z);
        self.layer[n] = layer;
        self.turn[n] = single(turn);
        self.rad[n] = single(x.hypot(z));
        let b = Self::bucket(x.floor() as i32, z.floor() as i32, layer);
        self.next[n] = self.head[b];
        self.head[b] = n as i32;
    }

    /// Runs the growth: lattice coordinates and nothing else.
    fn grow(&mut self, count: usize, seed: f64, drift: f64, refuse: f64, climb: f64, outward: f64, layers: i32) {
        self.head.fill(-1);
        self.place(0.0, 0.0, 0, hash11(seed * 3.7) * drift, 0);
        let mut n = 1usize;

        // A breadth-first frontier: the parent moves on only when it has budded `BRANCH` times
        // or is enclosed, which keeps the frontier a ring. Taking the newest cell as the parent
        // every time grows a single chain. One child a parent gives a spiral, six a disc with
        // no history in it; three leaves the lobes.
        const BRANCH: usize = 3;
        let mut head = 0usize;
        let mut budded = 0usize;
        let budget = count * 16;
        let mut attempt = 0usize;
        while attempt < budget && n < count {
            attempt += 1;
            // The frontier can run out before the count is met when refusals are dense: the
            // interior tries again.
            if head >= n {
                head = 0;
                budded = 0;
            }
            let parent = head;
            let px = self.x[parent];
            let pz = self.z[parent];
            let pl = self.layer[parent];
            let pt = self.turn[parent];
            let plen = px.hypot(pz);

            let mut best = -1e9f64;
            let mut found: Option<(f64, f64, i32, f64)> = None;
            for k in 0..7 {
                let (cx, cz, cl, ct, score);
                if k == 6 {
                    if climb <= 0.0 || pl + 1 >= layers {
                        continue;
                    }
                    cx = px;
                    cz = pz;
                    cl = pl + 1;
                    ct = pt;
                    // Climbing competes with spreading, so a blocked front goes up on its own.
                    score = hash11(seed + parent as f64 * 5.13 + 77.1) * 0.5 + climb * 2.0 - 1.0;
                } else {
                    // The child's frame is its parent's, turned: there is no lattice of the
                    // world's here.
                    let turn = pt + (hash11(seed + n as f64 * 7.13 + k as f64 * 2.71) - 0.5) * drift;
                    let a = (k as f64 / 6.0 + pt) * TAU64;
                    cx = px + a.cos();
                    cz = pz + a.sin();
                    cl = pl;
                    ct = turn;
                    let radial = cx.hypot(cz) - plen;
                    score = hash11(seed + parent as f64 * 13.77 + k as f64 * 4.31) + outward * radial;
                }
                if score <= best {
                    continue;
                }
                if self.refused(cx, cz, cl, refuse) {
                    continue;
                }
                best = score;
                found = Some((cx, cz, cl, ct));
            }

            let Some((bx, bz, bl, bt)) = found else {
                // Every direction refused: this cell is enclosed and will never bud.
                head += 1;
                budded = 0;
                continue;
            };
            self.place(bx, bz, bl, bt, n);
            n += 1;
            budded += 1;
            if budded >= BRANCH {
                head += 1;
                budded = 0;
            }
        }

        self.cells = n;
        for i in 0..n {
            self.dice[i] = hash11(seed + i as f64 * 1.913 + 0.37);
        }
    }

    /// The comb's mesh: the cell's shape once for every cell placed, each vertex carrying its
    /// cell's lattice place and layer, and its turn, number in the build order, dice and
    /// distance from the seed.
    fn mesh(&self) -> Mesh {
        let per = self.cell.positions.len();
        let n = self.cells;
        let mut positions = Vec::with_capacity(n * per);
        let mut normals = Vec::with_capacity(n * per);
        let mut place = Vec::with_capacity(n * per);
        let mut info = Vec::with_capacity(n * per);
        let mut indices = Vec::with_capacity(n * self.cell.indices.len());
        for i in 0..n {
            let base = (i * per) as u32;
            positions.extend_from_slice(&self.cell.positions);
            normals.extend_from_slice(&self.cell.normals);
            let at = [self.x[i] as f32, self.z[i] as f32, self.layer[i] as f32, 0.0];
            let about = [self.turn[i] as f32, i as f32, self.dice[i] as f32, self.rad[i] as f32];
            for _ in 0..per {
                place.push(at);
                info.push(about);
            }
            indices.extend(self.cell.indices.iter().map(|v| base + v));
        }
        build_mesh(positions, None, vec![normals, place, info], indices)
    }

    /// Gives the shader this frame's settings, growing the comb again first if its structure
    /// changed. `now`: seconds the build has been running (the stagger is measured against it).
    pub fn update(&mut self, fx: &mut Fx, now: f32, p: &LatticeGrowthParams) {
        let count = (p.cells.round().max(1.0) as usize).clamp(1, self.capacity);
        let layers = p.layers.round().max(1.0) as i32;
        let structure = LatticeStructure { cells: count, seed: p.seed, drift: p.drift, refuse: p.refuse, climb: p.climb, outward: p.outward, layers };
        if self.structure != Some(structure) {
            self.structure = Some(structure);
            self.grow(count, p.seed as f64, p.drift.max(0.0) as f64, p.refuse.max(0.01) as f64, saturate(p.climb) as f64, p.outward as f64, layers);
            let mesh = self.mesh();
            fx.shapes.get_mut(self.shape).set_mesh(mesh);
        }

        let global_glow = fx.g.glow;
        let shape = fx.shapes.get_mut(self.shape);
        shape.visible = self.cells > 0 && p.retract > 0.0 && p.cell_radius > 0.0;
        LatticeU {
            anchor: self.anchor,
            axis_x: self.axis_x,
            axis_z: self.axis_z,
            now,
            cell_pitch: p.pitch,
            cell_radius: p.cell_radius,
            size_jitter: p.size_jitter,
            height_base: p.height_base,
            height_peak: p.height_peak,
            height_falloff: p.height_falloff,
            layer_height: p.layer_height,
            base_y: p.base_y,
            rise: p.rise,
            stagger: p.stagger,
            grow_time: p.grow_time,
            overshoot: p.overshoot,
            retract: p.retract,
            comb_a: p.comb_a,
            comb_b: p.comb_b,
            comb_c: p.comb_c,
            comb_d: p.comb_d,
            core_color: p.core_color,
            rim_color: p.rim_color,
            sheen_color: p.sheen_color,
            flash_color: p.flash_color,
            tint_radius: p.tint_radius,
            tint_jitter: p.tint_jitter,
            wrap: p.wrap,
            rim_pow: p.rim_pow,
            rim_gain: p.rim_gain,
            sheen_pow: p.sheen_pow,
            sheen_gain: p.sheen_gain,
            core_glow: p.core_glow,
            flash_gain: p.flash_gain,
            glow: p.glow,
            global_glow,
        }
        .set(shape);
    }

    /// Where cell `index` stands (cast space), for an emitter, a light or a decal: from the
    /// same numbers the shader reads, so it lands on the cell. `height`: 0 the cell's base, 1
    /// its rim.
    pub fn cell_point(&self, index: usize, p: &LatticeGrowthParams, height: f32) -> Vec3 {
        let i = index.min(self.cells.saturating_sub(1));
        let far = saturate(self.rad[i] as f32 / p.height_falloff.max(0.01));
        let h = p.height_peak * (1.0 - far) + p.height_base * far;
        let mut out = self.anchor + self.axis_x * (self.x[i] as f32 * p.pitch) + self.axis_z * (self.z[i] as f32 * p.pitch);
        out.y = p.base_y + self.layer[i] as f32 * p.layer_height + h * height;
        out
    }
}

// ---------------------------------------------------------------------------------------------
// 4. A dome of plates: shell tessellation
// ---------------------------------------------------------------------------------------------

/// The most corners a plate's polygon may have. A Voronoi cell over a Fibonacci half sphere is
/// nearly always a hexagon; twelve is plenty of headroom. Every plate takes the same number of
/// vertices whatever its real side count: unused ones sit on the last real corner and draw as
/// triangles with no area.
const MAX_PLATE_SIDES: usize = 12;

/// Vertices a plate: two fan centres, two rims, four a side wall.
const PLATE_VERTS: usize = 2 + 6 * MAX_PLATE_SIDES;

/// How far out the polygon each cell starts as reaches, before any clipping: several times any
/// real cell's reach, so it never contributes an edge of its own.
const PLATE_SEED_RADIUS: f64 = 2.2;

/// Vertices the clipper's two scratch polygons hold.
const CLIP_SLOTS: usize = MAX_PLATE_SIDES * 4;

/// What a dome is made with.
#[derive(Clone, Debug)]
pub struct PlateShellOptions {
    /// The most plates it will ever hold (12..400).
    pub capacity: usize,
    pub render_order: f32,
    /// Kept from the reference. Neither does anything here: a shape placed by its own vertex
    /// shader would cast its mesh's shadow, not the dome's.
    pub cast_shadow: bool,
    pub receive_shadow: bool,
    pub name: Option<String>,
}

impl Default for PlateShellOptions {
    fn default() -> Self {
        PlateShellOptions { capacity: 64, render_order: 2.0, cast_shadow: true, receive_shadow: false, name: None }
    }
}

/// Everything `PlateShell::update` reads (the reference's `plateShellParams()`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateShellParams {
    // The tessellation: changing any of these cuts the dome again.
    /// Plates, a whole number, at least 12.
    pub sites: f32,
    pub seed: f32,
    /// Wobble on the Fibonacci sites: 0 is too regular.
    pub jitter: f32,

    // The metres.
    pub radius_x: f32,
    /// A dome is squatter than a half sphere.
    pub radius_y: f32,
    pub radius_z: f32,
    /// Metres a plate is thick, inward.
    pub thickness: f32,
    /// 0..1: how far the rim is drawn in toward the plate's centre.
    pub seam: f32,
    /// Metres a plate starts out from where it locks.
    pub fly_out: f32,
    /// Radians it starts turned about its own axis, and tipped off the dome.
    pub tumble_spin: f32,
    pub tumble_swing: f32,

    // The clock.
    /// Seconds between one plate locking and the next, and seconds one takes to arrive.
    pub stagger: f32,
    pub lock_time: f32,
    /// 0 they lock from the ground up, 1 at random.
    pub order_scatter: f32,
    /// 1 the dome is closed, 0 it is gone.
    pub retract: f32,

    // The look.
    /// How much of the gradient the dome's height walks.
    pub tint_height: f32,
    pub tint_jitter: f32,
    pub wrap: f32,
    pub rim_pow: f32,
    pub rim_gain: f32,
    pub sheen_pow: f32,
    pub sheen_gain: f32,
    /// How hot the side walls are.
    pub seam_glow: f32,
    /// The flash as a plate locks.
    pub arrive_gain: f32,
    pub glow: f32,

    // Colour: none worked out from another.
    pub plate_a: Vec3,
    pub plate_b: Vec3,
    pub plate_c: Vec3,
    pub plate_d: Vec3,
    pub rim_color: Vec3,
    pub sheen_color: Vec3,
    pub seam_color: Vec3,
    pub arrive_color: Vec3,
}

impl Default for PlateShellParams {
    fn default() -> Self {
        PlateShellParams {
            sites: 46.0,
            seed: 0.0,
            jitter: 0.35,
            radius_x: 3.2,
            radius_y: 2.4,
            radius_z: 3.2,
            thickness: 0.12,
            seam: 0.045,
            fly_out: 2.6,
            tumble_spin: 1.9,
            tumble_swing: 1.1,
            stagger: 0.013,
            lock_time: 0.34,
            order_scatter: 0.3,
            retract: 1.0,
            tint_height: 0.85,
            tint_jitter: 0.16,
            wrap: 0.35,
            rim_pow: 3.0,
            rim_gain: 0.65,
            sheen_pow: 56.0,
            sheen_gain: 0.9,
            seam_glow: 0.35,
            arrive_gain: 1.6,
            glow: 1.0,
            plate_a: colour("#5a4a22"),
            plate_b: colour("#8a7028"),
            plate_c: colour("#c8a83c"),
            plate_d: colour("#e8d888"),
            rim_color: colour("#fff2c0"),
            sheen_color: colour("#ffffff"),
            seam_color: colour("#ffb43a"),
            arrive_color: colour("#fff0b8"),
        }
    }
}

/// The reference's `plateShellParams()`.
pub fn plate_shell_params() -> PlateShellParams {
    PlateShellParams::default()
}

fx_uniforms! {
    pub struct ShellU {
        anchor: Vec3,
        axis_x: Vec3,
        axis_z: Vec3,
        now: f32,
        radius: Vec3,
        thickness: f32,
        seam: f32,
        fly_out: f32,
        tumble_spin: f32,
        tumble_swing: f32,
        stagger: f32,
        lock_time: f32,
        order_scatter: f32,
        retract: f32,
        plate_a: Vec3,
        plate_b: Vec3,
        plate_c: Vec3,
        plate_d: Vec3,
        rim_color: Vec3,
        sheen_color: Vec3,
        seam_color: Vec3,
        arrive_color: Vec3,
        tint_height: f32,
        tint_jitter: f32,
        wrap: f32,
        rim_pow: f32,
        rim_gain: f32,
        sheen_pow: f32,
        sheen_gain: f32,
        seam_glow: f32,
        arrive_gain: f32,
        glow: f32,
        global_glow: f32,
    }
}

type P3 = [f64; 3];

fn cross3(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot3(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn single3(a: P3) -> P3 {
    [single(a[0]), single(a[1]), single(a[2])]
}

fn unit3(a: P3) -> P3 {
    let len = dot3(a, a).sqrt();
    let len = if len == 0.0 { 1.0 } else { len };
    [a[0] / len, a[1] / len, a[2] / len]
}

/// Clips a polygon by the half-space `dot(x, m) <= 0`, whose plane passes through the origin
/// (Sutherland-Hodgman, in 3D). Returns how many vertices it wrote to `dst`.
fn clip_polygon(src: &[P3], n: usize, dst: &mut [P3], m: P3) -> usize {
    let mut out = 0;
    for a in 0..n {
        let b = (a + 1) % n;
        let pa = src[a];
        let pb = src[b];
        let da = dot3(pa, m);
        let db = dot3(pb, m);
        let keep_a = da <= 0.0;
        if keep_a && out < CLIP_SLOTS {
            dst[out] = pa;
            out += 1;
        }
        if keep_a != (db <= 0.0) && out < CLIP_SLOTS {
            // The crossing point: both cells that share this plane work it out from the same
            // two ends.
            let t = da / (da - db);
            dst[out] = single3([pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t, pa[2] + (pb[2] - pa[2]) * t]);
            out += 1;
        }
    }
    out
}

/// A dome made of interlocking chitin plates: a Voronoi tessellation of a half sphere, each cell
/// a solid plate with a rim and a side wall, each flying in from outside and locking against its
/// neighbours. One draw call however many plates.
///
/// Why the seams are exact: two points on a unit sphere are equally far from a third exactly
/// when the third lies on the plane through the origin whose normal is their difference. So a
/// cell is an intersection of half-spaces through the origin and can be cut by ordinary polygon
/// clipping: start each cell as a wide polygon in the tangent plane at its site, clip it by one
/// plane for every other site, and put what survives back on the sphere. The edge cell i gets
/// from the plane between i and j lies in the same plane cell j gets, cut by the same third
/// planes, so two plates that meet at a seam share their corners. The ground line is one more
/// plane through the origin (`y >= 0`).
///
/// Let it finish, and keep `seam` small: everything this is worth is in the last tenth of a
/// second, when the last plates drop into holes exactly their own shape.
pub struct PlateShell {
    shape: ShapeId,
    capacity: usize,
    // The tessellation: the sites, each live plate's centre, its corners (up to twelve) and
    // how many of them are real.
    sites: Vec<P3>,
    centres: Vec<P3>,
    poly: Vec<P3>,
    poly_count: Vec<usize>,
    plates: usize,
    /// The sites, seed and jitter the clipper last ran with, and that seed for the plates' dice.
    structure: Option<(usize, f32, f32)>,
    seed: f64,
    /// The mesh is behind the tessellation.
    stale: bool,
    anchor: Vec3,
    axis_x: Vec3,
    axis_z: Vec3,
}

impl PlateShell {
    pub fn new(fx: &mut Fx, options: PlateShellOptions) -> Self {
        let capacity = options.capacity.clamp(12, 400);
        let label = options.name.unwrap_or_else(|| "PlateShell".to_string());
        let mesh = build_mesh(Vec::new(), None, vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()], Vec::new());
        let mut desc = shape_desc::<ShellU>(label, mesh, "vfx/colony_shell.wesl", include_str!("colony_shell.wesl"), FxBlend::Opaque, true);
        // Only a plate's outside is drawn, as in the reference.
        desc.double_sided = false;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        PlateShell {
            shape,
            capacity,
            sites: vec![[0.0; 3]; capacity],
            centres: vec![[0.0; 3]; capacity],
            poly: vec![[0.0; 3]; capacity * MAX_PLATE_SIDES],
            poly_count: vec![0; capacity],
            plates: 0,
            structure: None,
            seed: 0.0,
            stale: false,
            anchor: Vec3::ZERO,
            axis_x: Vec3::X,
            axis_z: Vec3::Z,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// One, however many plates.
    pub fn draw_calls(&self) -> usize {
        1
    }

    /// Plates in the tessellation (a spell's `instance_count`).
    pub fn count(&self) -> usize {
        self.plates
    }

    pub fn plates(&self) -> usize {
        self.plates
    }

    /// Hides the dome, ready for the next cast.
    pub fn reset(&mut self, fx: &mut Fx) {
        fx.shapes.get_mut(self.shape).visible = false;
    }

    /// Where the dome stands (its base is at `anchor.y`) and which way its z axis points
    /// (`None`: +z).
    pub fn set_placement(&mut self, anchor: Vec3, forward: Option<Vec3>) -> &mut Self {
        self.anchor = anchor;
        let mut f = forward.unwrap_or(Vec3::Z).with_y(0.0);
        if f.length_squared() < 1e-8 {
            f = Vec3::Z;
        }
        let f = f.normalize();
        self.axis_z = f;
        self.axis_x = Vec3::new(f.z, 0.0, -f.x);
        self
    }

    /// Cuts the dome: `sites` plates (at least 12) from `seed`, with `jitter` of wobble on the
    /// Fibonacci sites. `update` calls it when any of the three changed. Returns the plates made.
    pub fn tessellate(&mut self, sites: f32, seed: f32, jitter: f32) -> usize {
        let n = (sites.round().max(12.0) as usize).clamp(12, self.capacity);
        let seed = seed as f64;
        let jitter = jitter as f64;

        // The sites: a Fibonacci half sphere. Point i of n is at height (i + 0.5) / n, which
        // spreads area evenly because a sphere's area is even in height. A jittered lattice,
        // not a random scatter: random points clump, and a clumped Voronoi gives one plate the
        // size of four.
        for i in 0..n {
            let y = (i as f64 + 0.5) / n as f64;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let phi = i as f64 * GOLDEN_ANGLE + seed;
            let mut x = phi.cos() * r;
            let mut z = phi.sin() * r;
            let mut yy = y;
            if jitter > 0.0 {
                let j = jitter / (n as f64).sqrt();
                x += (hash11(seed + i as f64 * 3.71) - 0.5) * 2.0 * j;
                yy += (hash11(seed + i as f64 * 7.13 + 5.1) - 0.5) * 2.0 * j;
                z += (hash11(seed + i as f64 * 11.9 + 9.7) - 0.5) * 2.0 * j;
                // A site jittered under the ground line would own a cell the clip throws away
                // whole, so it's folded back up.
                yy = yy.abs();
            }
            self.sites[i] = single3(unit3([x, yy, z]));
        }

        // One cell at a time.
        let mut scratch_a = [[0.0f64; 3]; CLIP_SLOTS];
        let mut scratch_b = [[0.0f64; 3]; CLIP_SLOTS];
        let mut live = 0;
        for i in 0..n {
            let s = self.sites[i];

            // A tangent basis at the site, and an octagon out at the seed radius.
            let mut up = [0.0, 1.0, 0.0];
            if s[1].abs() > 0.9 {
                up = [1.0, 0.0, 0.0];
            }
            let t0 = unit3(cross3(up, s));
            let t1 = unit3(cross3(s, t0));

            let (mut src, mut dst) = (&mut scratch_a, &mut scratch_b);
            let mut count = 8;
            for k in 0..8 {
                let a = (k as f64 / 8.0) * TAU64;
                let (ca, sa) = (a.cos(), a.sin());
                src[k] = single3([s[0] + (t0[0] * ca + t1[0] * sa) * PLATE_SEED_RADIUS, s[1] + (t0[1] * ca + t1[1] * sa) * PLATE_SEED_RADIUS, s[2] + (t0[2] * ca + t1[2] * sa) * PLATE_SEED_RADIUS]);
            }

            for j in 0..n {
                if count < 3 {
                    break;
                }
                if j == i {
                    continue;
                }
                let o = self.sites[j];
                count = clip_polygon(&src[..], count, &mut dst[..], [o[0] - s[0], o[1] - s[1], o[2] - s[2]]);
                std::mem::swap(&mut src, &mut dst);
            }
            // The ground line: one more plane through the origin, so the dome's rim is as
            // exact as every other seam.
            if count >= 3 {
                count = clip_polygon(&src[..], count, &mut dst[..], [0.0, -1.0, 0.0]);
                std::mem::swap(&mut src, &mut dst);
            }

            if count < 3 {
                self.poly_count[live] = 0;
                continue;
            }

            let k = count.min(MAX_PLATE_SIDES);
            let mut centre = [0.0f64; 3];
            for v in 0..k {
                let p = unit3(src[v]);
                self.poly[live * MAX_PLATE_SIDES + v] = single3(p);
                centre[0] += p[0];
                centre[1] += p[1];
                centre[2] += p[2];
            }
            self.centres[live] = single3(unit3(centre));
            self.poly_count[live] = k;
            live += 1;
        }

        self.plates = live;
        self.seed = seed;
        self.stale = true;
        live
    }

    /// The dome's mesh: every plate in the same layout of vertices. Each carries its corner on
    /// the unit sphere, its plate's centre, its face's normal, its face (side: 0 outer, 1
    /// inner; rim; side wall) and its plate's two places in the order and its dice.
    fn mesh(&self) -> Mesh {
        const M: usize = MAX_PLATE_SIDES;
        let verts = self.plates * PLATE_VERTS;
        let mut dir = vec![[0.0f32; 3]; verts];
        let mut centre = vec![[0.0f32; 4]; verts];
        let mut normal = vec![[0.0f32; 4]; verts];
        let mut face = vec![[0.0f32; 4]; verts];
        let mut plate = vec![[0.0f32; 4]; verts];
        let mut indices = Vec::with_capacity(self.plates * 12 * M);

        for p in 0..self.plates {
            let k = self.poly_count[p];
            let base = p * PLATE_VERTS;
            let c = self.centres[p];
            let dice = hash11(self.seed + p as f64 * 2.713 + 0.91);
            // The base plates lock first: a dome that closes from the ground up is being built,
            // one that closes from the top down is being dropped on you.
            let order_y = 1.0 - c[1].clamp(0.0, 1.0);
            let order_hash = hash11(self.seed + p as f64 * 5.317 + 13.3);

            let mut put = |slot: usize, d: P3, n: P3, side: f32, rim: f32, wall: f32| {
                let v = base + slot;
                dir[v] = [d[0] as f32, d[1] as f32, d[2] as f32];
                centre[v] = [c[0] as f32, c[1] as f32, c[2] as f32, 0.0];
                normal[v] = [n[0] as f32, n[1] as f32, n[2] as f32, 0.0];
                face[v] = [side, rim, wall, 0.0];
                plate[v] = [order_y as f32, order_hash as f32, dice as f32, 0.0];
            };
            let inward = [-c[0], -c[1], -c[2]];

            // The fan centres. The outer face's normal is the plate's own centre at every
            // vertex, not the vertex's direction: a flat normal over a curved position is what
            // makes the dome read as panels.
            put(0, c, c, 0.0, 0.0, 0.0);
            put(1 + M, c, inward, 1.0, 0.0, 0.0);

            for j in 0..M {
                // Vertices past the real side count sit on the last real corner.
                let a = self.poly[p * M + j.min(k - 1)];
                put(1 + j, a, c, 0.0, 1.0, 0.0);
                put(2 + M + j, a, inward, 1.0, 1.0, 0.0);
            }

            for j in 0..M {
                // Real edges are (j, j + 1), the last going back to 0; the spare ones have both
                // ends on the last real corner and vanish.
                let j0 = j.min(k - 1);
                let j1 = if j + 1 < k {
                    j + 1
                } else if j + 1 == k {
                    0
                } else {
                    j0
                };
                let a = self.poly[p * M + j0];
                let b = self.poly[p * M + j1];

                // The wall's outward normal: square to the edge and to the plate's own axis,
                // turned to face away from the plate's centre.
                let mut n = cross3([b[0] - a[0], b[1] - a[1], b[2] - a[2]], c);
                if dot3(n, n) < 1e-12 {
                    n = [a[0] - c[0], a[1] - c[1], a[2] - c[2]];
                }
                n = unit3(n);
                let out = [(a[0] + b[0]) * 0.5 - c[0], (a[1] + b[1]) * 0.5 - c[1], (a[2] + b[2]) * 0.5 - c[2]];
                if dot3(n, out) < 0.0 {
                    n = [-n[0], -n[1], -n[2]];
                }

                let w = 2 + 2 * M + j * 4;
                put(w, a, n, 0.0, 1.0, 1.0);
                put(w + 1, b, n, 0.0, 1.0, 1.0);
                put(w + 2, b, n, 1.0, 1.0, 1.0);
                put(w + 3, a, n, 1.0, 1.0, 1.0);
            }

            let base = base as u32;
            let outer_centre = base;
            let outer_rim = base + 1;
            let inner_centre = base + 1 + M as u32;
            let inner_rim = base + 2 + M as u32;
            let wall = base + 2 + 2 * M as u32;
            for j in 0..M as u32 {
                let jn = (j + 1) % M as u32;
                let w = wall + j * 4;
                indices.extend_from_slice(&[outer_centre, outer_rim + j, outer_rim + jn, inner_centre, inner_rim + jn, inner_rim + j, w, w + 1, w + 2, w, w + 2, w + 3]);
            }
        }
        build_mesh(dir, None, vec![centre, normal, face, plate], indices)
    }

    /// Gives the shader this frame's settings, cutting the dome again first if `sites`, `seed`
    /// or `jitter` changed. `now`: seconds the build has been running (the lock stagger is
    /// measured against it).
    pub fn update(&mut self, fx: &mut Fx, now: f32, p: &PlateShellParams) {
        let sites = (p.sites.round().max(12.0) as usize).clamp(12, self.capacity);
        let structure = (sites, p.seed, p.jitter);
        if self.structure != Some(structure) {
            self.structure = Some(structure);
            self.tessellate(sites as f32, p.seed, p.jitter.max(0.0));
        }

        let global_glow = fx.g.glow;
        let shape = fx.shapes.get_mut(self.shape);
        if self.stale {
            shape.set_mesh(self.mesh());
            self.stale = false;
        }
        shape.visible = self.plates > 0 && p.retract > 0.0;
        ShellU {
            anchor: self.anchor,
            axis_x: self.axis_x,
            axis_z: self.axis_z,
            now,
            radius: Vec3::new(p.radius_x, p.radius_y, p.radius_z),
            thickness: p.thickness,
            seam: p.seam,
            fly_out: p.fly_out,
            tumble_spin: p.tumble_spin,
            tumble_swing: p.tumble_swing,
            stagger: p.stagger,
            lock_time: p.lock_time,
            order_scatter: p.order_scatter,
            retract: p.retract,
            plate_a: p.plate_a,
            plate_b: p.plate_b,
            plate_c: p.plate_c,
            plate_d: p.plate_d,
            rim_color: p.rim_color,
            sheen_color: p.sheen_color,
            seam_color: p.seam_color,
            arrive_color: p.arrive_color,
            tint_height: p.tint_height,
            tint_jitter: p.tint_jitter,
            wrap: p.wrap,
            rim_pow: p.rim_pow,
            rim_gain: p.rim_gain,
            sheen_pow: p.sheen_pow,
            sheen_gain: p.sheen_gain,
            seam_glow: p.seam_glow,
            arrive_gain: p.arrive_gain,
            glow: p.glow,
            global_glow,
        }
        .set(shape);
    }

    /// 0..1 of the dome that has locked, `now` seconds into the build: what a spell asks to
    /// know when to fire the impact.
    pub fn progress(&self, now: f32, p: &PlateShellParams) -> f32 {
        let lock = p.lock_time.max(1e-3);
        let span = (self.plates.saturating_sub(1)).max(1) as f32 * p.stagger + lock;
        saturate(now / span)
    }

    /// Where plate `index`'s centre locks (cast space), for a light, an emitter or a decal. The
    /// fly-in is left out: this is where the plate is going.
    pub fn plate_centre(&self, index: usize, p: &PlateShellParams) -> Vec3 {
        let i = index.min(self.plates.saturating_sub(1));
        let d = self.centres[i];
        let mut out = self.anchor + self.axis_x * (p.radius_x * d[0] as f32) + self.axis_z * (p.radius_z * d[2] as f32);
        out.y += p.radius_y * d[1] as f32;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comb_cell_has_eighteen_vertices_a_side() {
        let cell = build_comb_cell(6, 0.24, 0.62);
        assert_eq!(cell.positions.len(), 6 * 18);
        assert_eq!(cell.indices.len(), 6 * 24);
    }

    #[test]
    fn a_web_has_two_strands_and_one_face_for_every_ring_and_spoke() {
        let (mesh, strands) = web_strand_mesh(5, 12, 10);
        assert_eq!(strands, 120);
        assert_eq!(mesh.count_vertices(), 120 * 11 * 2);
        let (mesh, faces) = web_film_mesh(5, 12, 2);
        assert_eq!(faces, 60);
        assert_eq!(mesh.count_vertices(), 60 * 9);
    }

    #[test]
    fn clipping_a_square_by_a_plane_through_its_middle_keeps_half() {
        let square = [[-1.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, -1.0, 0.0], [-1.0, -1.0, 0.0]];
        let mut out = [[0.0; 3]; CLIP_SLOTS];
        // Keeps x <= 0.
        let n = clip_polygon(&square, 4, &mut out, [1.0, 0.0, 0.0]);
        assert_eq!(n, 4);
        assert!(out[..n].iter().all(|p| p[0] <= 1e-12));
    }
}
