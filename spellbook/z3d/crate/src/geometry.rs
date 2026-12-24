//! The spells' shared geometry, made in code (the reference's assets/ProceduralGeometry.js and
//! effects/RibbonGeometry.js): crystals and rocks, the parameter-space strips, tubes and discs
//! that shaders bend into bolts and beams, and the ribbon laid along a line of points.
//!
//! Crystals and rocks are deterministic in their `seed`. Where the reference rolled
//! `Math.random()` (a ribbon's per-vertex dice) the caller hands in the cast's random numbers.
//!
//! Shapes drawn by a vertex shader of their own carry their extra per-vertex data in
//! `ATTRIBUTE_FX` (the reference's instanced attributes become one merged mesh, with the
//! instance's value on each of its vertices):
//!
//! | geometry | position | fx0 | fx1 | fx2 | fx3 |
//! |---|---|---|---|---|---|
//! | bolt ribbon | (t, side, 0) | (strand, 0, 0, 0) | | | |
//! | beam tube | (t, around, 0) | zeros | | | |
//! | beam ring | (band, around, 0) | (ring, 0, 0, 0) | | | |
//! | ribbon | world | (normal, dist) | (side, random, 0, 0) | (centre, 0) | (tangent, 0) |

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;

/// The reference's `hash11`, in its own precision (so a seed gives the reference's shape).
fn hash11(n: f64) -> f32 {
    let s = (n * 127.1).sin() * 43_758.545_312_3;
    (s - s.floor()) as f32
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let span = if e1 - e0 == 0.0 { 1e-6 } else { e1 - e0 };
    let t = clamp01((x - e0) / span);
    t * t * (3.0 - 2.0 * t)
}

/// A mesh of separate triangles with each face's own normal (three.js's non-indexed geometry
/// after `computeVertexNormals`): for shapes drawn with the mesh's own vertices.
pub fn flat_mesh(triangles: &[Vec3]) -> Mesh {
    let mut normals = Vec::with_capacity(triangles.len());
    for tri in triangles.chunks_exact(3) {
        let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
        normals.extend_from_slice(&[n.to_array(); 3]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, triangles.iter().map(|p| p.to_array()).collect::<Vec<_>>());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; triangles.len()]);
    mesh
}

/* ---------------------------------------------------------------------- */
/* Crystal                                                                 */
/* ---------------------------------------------------------------------- */

/// Where a crystal's rings sit, as shares of the way to the tip.
const RING_HEIGHTS: [f32; 5] = [0.0, 0.22, 0.5, 0.75, 0.92];

fn profile_radius(t: f32, taper: f32) -> f32 {
    taper + (1.0 - taper) * (1.0 - t).powf(1.15)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrystalOptions {
    /// The same seed always gives the same crystal.
    pub seed: f32,
    /// Facets around the prism (5 to 8 read best).
    pub sides: f32,
    /// The tip's radius as a share of the base's.
    pub taper: f32,
    /// How far facets are pushed off a clean prism.
    pub roughness: f32,
    /// The sideways curve from base to tip.
    pub bend: f32,
}

impl Default for CrystalOptions {
    fn default() -> Self {
        CrystalOptions { seed: 1.0, sides: 6.0, taper: 0.13, roughness: 0.28, bend: 0.22 }
    }
}

/// A closed solid as shared corners and triangles (wound to face outwards).
#[derive(Clone, Debug, Default)]
pub struct Solid {
    pub positions: Vec<Vec3>,
    pub indices: Vec<u32>,
}

impl Solid {
    /// Its triangles one after another, three corners each.
    pub fn triangles(&self) -> Vec<Vec3> {
        self.indices.iter().map(|&i| self.positions[i as usize]).collect()
    }
}

/// One ice crystal: a tapered, faceted, slightly bent prism. Its base ring is on y = 0 with a
/// radius of 0.5 and its tip is at y = 1, so footprint and height scale apart and `y` is how far
/// up the crystal a point is.
///
/// The corners are the five rings (`facets` each), then the tip, then the middle of the base.
pub fn crystal(options: &CrystalOptions) -> Solid {
    let CrystalOptions { seed, sides, taper, roughness, bend } = *options;
    let seed64 = seed as f64;
    let facets = (sides.round() as usize).max(3);
    let tip_radius = taper.clamp(0.01, 0.9);

    // One bend direction a crystal, so a field leans rather than every spike curving one way.
    let bend_angle = hash11(seed64 * 1.77) * TAU;
    let (bend_x, bend_z) = (bend_angle.cos(), bend_angle.sin());
    let axis_offset = |t: f32| bend * 0.5 * t.powf(1.6);

    // The angles are jittered once and shared by every ring, so facets stay straight edges.
    let angles: Vec<f32> = (0..facets)
        .map(|i| {
            let jitter = (hash11(seed64 * 3.13 + i as f64 * 7.7) - 0.5) * (TAU / facets as f32) * 0.55 * roughness * 3.0;
            (i as f32 / facets as f32) * TAU + jitter
        })
        .collect();

    let mut positions = Vec::with_capacity(RING_HEIGHTS.len() * facets + 2);
    for (ring, &t) in RING_HEIGHTS.iter().enumerate() {
        let base_r = profile_radius(t, tip_radius) * 0.5;
        let drift = axis_offset(t);
        let y = t + (hash11(seed64 * 5.9 + ring as f64 * 2.3) - 0.5) * 0.06 * roughness * if t > 0.0 { 1.0 } else { 0.0 };
        for (i, angle) in angles.iter().enumerate() {
            // Rounder where it leaves the ground, more ragged towards the tip.
            let wobble = 1.0 + (hash11(seed64 * 11.1 + ring as f64 * 13.7 + i as f64 * 3.9) - 0.5) * roughness * 1.3 * (0.35 + 0.65 * t);
            let r = (base_r * wobble).max(0.002);
            positions.push(Vec3::new(angle.cos() * r + bend_x * drift, y, angle.sin() * r + bend_z * drift));
        }
    }

    // The tip sits a little off the axis, so it reads as chipped.
    let apex_drift = axis_offset(1.0);
    let apex = positions.len() as u32;
    positions.push(Vec3::new(bend_x * apex_drift + (hash11(seed64 * 17.3) - 0.5) * 0.09 * roughness, 1.0, bend_z * apex_drift + (hash11(seed64 * 19.7) - 0.5) * 0.09 * roughness));
    let floor_centre = positions.len() as u32;
    positions.push(Vec3::ZERO);

    let f = facets as u32;
    let rings = RING_HEIGHTS.len() as u32;
    let mut indices = Vec::with_capacity(((rings - 1) * f * 6 + f * 6) as usize);
    for ring in 0..rings - 1 {
        let (lower, upper) = (ring * f, (ring + 1) * f);
        for i in 0..f {
            let j = (i + 1) % f;
            indices.extend_from_slice(&[lower + i, upper + i, lower + j, lower + j, upper + i, upper + j]);
        }
    }
    let top = (rings - 1) * f;
    for i in 0..f {
        let j = (i + 1) % f;
        indices.extend_from_slice(&[top + i, apex, top + j]);
        indices.extend_from_slice(&[floor_centre, i, j]);
    }
    Solid { positions, indices }
}

/// A crystal as a mesh with a flat normal a facet (the reference's `createCrystalGeometry`).
pub fn create_crystal_geometry(options: &CrystalOptions) -> Mesh {
    flat_mesh(&crystal(options).triangles())
}

/// What the reference's `createShardGeometry` asks of a crystal: short and wide, the ankle-high
/// rubble around the main spikes.
pub fn shard_options(seed: f32, sides: f32) -> CrystalOptions {
    CrystalOptions { seed: seed * 2.7 + 41.0, sides, taper: 0.22, roughness: 0.55, bend: 0.35 }
}

pub fn create_shard_geometry(seed: f32, sides: f32) -> Mesh {
    create_crystal_geometry(&shard_options(seed, sides))
}

/* ---------------------------------------------------------------------- */
/* Asteroid                                                                */
/* ---------------------------------------------------------------------- */

fn lattice(ix: f64, iy: f64, iz: f64, seed: f64) -> f32 {
    hash11(ix * 127.1 + iy * 311.7 + iz * 74.7 + seed * 19.19)
}

/// Value noise on a smoothstepped lattice, 0..1.
fn value_noise3(x: f32, y: f32, z: f32, seed: f32) -> f32 {
    let (ix, iy, iz) = (x.floor(), y.floor(), z.floor());
    let (fx, fy, fz) = (x - ix, y - iy, z - iz);
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let uz = fz * fz * (3.0 - 2.0 * fz);
    let (ix, iy, iz, seed) = (ix as f64, iy as f64, iz as f64, seed as f64);

    let c000 = lattice(ix, iy, iz, seed);
    let c100 = lattice(ix + 1.0, iy, iz, seed);
    let c010 = lattice(ix, iy + 1.0, iz, seed);
    let c110 = lattice(ix + 1.0, iy + 1.0, iz, seed);
    let c001 = lattice(ix, iy, iz + 1.0, seed);
    let c101 = lattice(ix + 1.0, iy, iz + 1.0, seed);
    let c011 = lattice(ix, iy + 1.0, iz + 1.0, seed);
    let c111 = lattice(ix + 1.0, iy + 1.0, iz + 1.0, seed);

    let x00 = c000 + (c100 - c000) * ux;
    let x10 = c010 + (c110 - c010) * ux;
    let x01 = c001 + (c101 - c001) * ux;
    let x11 = c011 + (c111 - c011) * ux;
    let y0 = x00 + (x10 - x00) * uy;
    let y1 = x01 + (x11 - x01) * uy;
    y0 + (y1 - y0) * uz
}

/// Signed fbm over the value noise, about -1..1.
fn fbm_value(x: f32, y: f32, z: f32, seed: f32, octaves: usize) -> f32 {
    let mut value = 0.0;
    let mut amplitude = 0.5;
    let mut frequency = 1.0;
    for i in 0..octaves {
        value += amplitude * (value_noise3(x * frequency, y * frequency, z * frequency, seed + i as f32 * 7.7) * 2.0 - 1.0);
        frequency *= 2.03;
        amplitude *= 0.5;
    }
    value
}

/// three.js's `IcosahedronGeometry(1, detail)` as separate triangles on the unit sphere:
/// `20 * (detail + 1)²` of them.
pub fn icosphere_triangles(detail: u32) -> Vec<Vec3> {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let corners = [
        Vec3::new(-1.0, t, 0.0), Vec3::new(1.0, t, 0.0), Vec3::new(-1.0, -t, 0.0), Vec3::new(1.0, -t, 0.0),
        Vec3::new(0.0, -1.0, t), Vec3::new(0.0, 1.0, t), Vec3::new(0.0, -1.0, -t), Vec3::new(0.0, 1.0, -t),
        Vec3::new(t, 0.0, -1.0), Vec3::new(t, 0.0, 1.0), Vec3::new(-t, 0.0, -1.0), Vec3::new(-t, 0.0, 1.0),
    ];
    #[rustfmt::skip]
    const FACES: [[usize; 3]; 20] = [
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
        [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];
    let cols = detail as usize + 1;
    let mut out = Vec::with_capacity(20 * cols * cols * 3);
    let mut grid: Vec<Vec<Vec3>> = Vec::with_capacity(cols + 1);
    for [a, b, c] in FACES {
        let (a, b, c) = (corners[a], corners[b], corners[c]);
        grid.clear();
        for i in 0..=cols {
            let aj = a.lerp(c, i as f32 / cols as f32);
            let bj = b.lerp(c, i as f32 / cols as f32);
            let rows = cols - i;
            grid.push((0..=rows).map(|j| if j == 0 && i == cols { aj } else { aj.lerp(bj, j as f32 / rows as f32) }).collect());
        }
        for i in 0..cols {
            for j in 0..2 * (cols - i) - 1 {
                let k = j / 2;
                if j % 2 == 0 {
                    out.extend_from_slice(&[grid[i][k + 1], grid[i + 1][k], grid[i][k]]);
                } else {
                    out.extend_from_slice(&[grid[i][k + 1], grid[i + 1][k + 1], grid[i + 1][k]]);
                }
            }
        }
    }
    for p in &mut out {
        *p = p.normalize();
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AsteroidOptions {
    pub seed: f32,
    /// Icosphere subdivisions, 0 to 3.
    pub detail: f32,
    /// Low-frequency deformation, times the radius.
    pub lumpiness: f32,
    /// Lumps a unit of radius.
    pub noise_scale: f32,
    /// High-frequency chipping.
    pub roughness: f32,
    /// Flat fracture faces sliced off it.
    pub cuts: f32,
    /// How far in those planes bite, times the radius.
    pub cut_depth: f32,
    /// Impact bowls punched into it.
    pub craters: f32,
    /// How deep those bowls go, times the radius.
    pub crater_depth: f32,
    /// Their angular radius, radians.
    pub crater_size: f32,
}

impl Default for AsteroidOptions {
    fn default() -> Self {
        AsteroidOptions { seed: 1.0, detail: 3.0, lumpiness: 0.26, noise_scale: 1.5, roughness: 0.16, cuts: 7.0, cut_depth: 0.2, craters: 5.0, crater_depth: 0.18, crater_size: 0.5 }
    }
}

/// A meteor: a fractured, cratered ball of rock about a unit across its radius, as separate
/// triangles (flat facets). Lumps from noise, flat faces where planes slice it, and bowls with
/// a heaped rim; each a function of the corner's direction, so the facets stay joined.
pub fn asteroid_triangles(options: &AsteroidOptions) -> Vec<Vec3> {
    let o = *options;
    let seed = o.seed as f64;
    let mut triangles = icosphere_triangles(o.detail.round().clamp(0.0, 3.0) as u32);

    // A point on the unit sphere for a pair of numbers.
    let direction = |a: f64, b: f64| {
        let phi = (2.0 * hash11(a) - 1.0).acos();
        let theta = hash11(b) * TAU;
        Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin())
    };

    // (normal, how far along it the plane sits: 1 touches, less shaves a face off).
    let planes: Vec<(Vec3, f32)> = (0..o.cuts.round().max(0.0) as usize)
        .map(|i| {
            let i = i as f64;
            (direction(seed * 2.3 + i * 9.1, seed * 5.7 + i * 4.3), 1.0 - o.cut_depth * (0.35 + 0.9 * hash11(seed * 13.1 + i * 6.7)))
        })
        .collect();
    // (centre, angular radius, depth).
    let bowls: Vec<(Vec3, f32, f32)> = (0..o.craters.round().max(0.0) as usize)
        .map(|i| {
            let i = i as f64;
            (direction(seed * 3.1 + i * 12.9, seed * 7.7 + i * 5.3), (o.crater_size * (0.45 + 0.8 * hash11(seed * 11.3 + i * 3.7))).max(0.08), o.crater_depth * (0.5 + hash11(seed * 17.9 + i * 2.1)))
        })
        .collect();

    for p in &mut triangles {
        let d = *p;
        // The lumpy body.
        let mut radius = 1.0;
        radius += fbm_value(d.x * o.noise_scale, d.y * o.noise_scale, d.z * o.noise_scale, o.seed, 3) * o.lumpiness;
        radius += fbm_value(d.x * o.noise_scale * 4.3, d.y * o.noise_scale * 4.3, d.z * o.noise_scale * 4.3, o.seed + 31.7, 2) * o.roughness * 0.5;

        // Craters, before the cuts so a cut can shear one in half.
        for (centre, size, depth) in &bowls {
            let angle = d.dot(*centre).clamp(-1.0, 1.0).acos();
            let q = angle / size;
            if q >= 1.4 {
                continue;
            }
            radius -= depth * (1.0 - q * q).max(0.0);
            radius += depth * 0.5 * smoothstep(0.72, 1.0, q) * (1.0 - smoothstep(1.0, 1.4, q));
        }

        let mut point = d * radius.max(0.35);

        // Slice off the flat faces: what's outside a plane lands on it.
        for (normal, offset) in &planes {
            let over = point.dot(*normal) - offset;
            if over > 0.0 {
                point -= *normal * over;
            }
        }
        *p = point;
    }
    triangles
}

/// A meteor as a mesh with a flat normal a facet (the reference's `createAsteroidGeometry`).
pub fn create_asteroid_geometry(options: &AsteroidOptions) -> Mesh {
    flat_mesh(&asteroid_triangles(options))
}

/* ---------------------------------------------------------------------- */
/* Parameter-space strips: bolt, beam                                      */
/* ---------------------------------------------------------------------- */

fn param_mesh(positions: Vec<[f32; 3]>, fx0: Vec<[f32; 4]>, indices: Vec<u32>) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], fx0);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The strips lightning filaments are drawn on: a ladder of quads a filament, in parameter
/// space. `position = (t, side, 0)`: `t` runs 0 to 1 from the caster's hand to the impact and
/// `side` is -1 or 1 across the ribbon; `fx0.x` is the filament's index. The shader turns that
/// into a world position, so one strip serves a bolt of any length and shape.
///
/// `nodes`: samples along the bolt; `strands`: how many filaments (draw fewer by rebuilding, or
/// by having the shader fold away those past a count).
pub fn create_bolt_ribbon_geometry(nodes: usize, strands: usize) -> Mesh {
    let steps = nodes.max(2);
    let count = strands.max(1);
    let mut positions = Vec::with_capacity(count * steps * 2);
    let mut fx0 = Vec::with_capacity(count * steps * 2);
    let mut indices = Vec::with_capacity(count * (steps - 1) * 6);
    for strand in 0..count {
        let base = (strand * steps * 2) as u32;
        for i in 0..steps {
            let t = i as f32 / (steps - 1) as f32;
            positions.push([t, -1.0, 0.0]);
            positions.push([t, 1.0, 0.0]);
            fx0.push([strand as f32, 0.0, 0.0, 0.0]);
            fx0.push([strand as f32, 0.0, 0.0, 0.0]);
        }
        for i in 0..steps as u32 - 1 {
            let a = base + i * 2;
            indices.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }
    param_mesh(positions, fx0, indices)
}

/// The column a beam is drawn on: a tube in parameter space. `position = (t, a, 0)`: `t` runs
/// 0 to 1 from the muzzle to the impact and `a` 0 to 1 once around the barrel (the seam column
/// is doubled so `a` reaches 1).
pub fn create_beam_tube_geometry(nodes: usize, sides: usize) -> Mesh {
    let steps = nodes.max(2);
    let facets = sides.max(3);
    let columns = facets + 1;
    let mut positions = Vec::with_capacity(steps * columns);
    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        for j in 0..columns {
            positions.push([t, j as f32 / facets as f32, 0.0]);
        }
    }
    let mut indices = Vec::with_capacity((steps - 1) * facets * 6);
    for i in 0..steps - 1 {
        for j in 0..facets {
            let a = (i * columns + j) as u32;
            let b = a + columns as u32;
            indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    let fx0 = vec![[0.0; 4]; positions.len()];
    param_mesh(positions, fx0, indices)
}

/// The shock discs that race down a beam: flat rings in parameter space. `position =
/// (band, a, 0)`: `band` is 0 at the inner lip and 1 at the outer, `a` once around; `fx0.x` is
/// the disc's index (the shader spaces the discs along the column from it).
pub fn create_beam_ring_geometry(rings: usize, segments: usize) -> Mesh {
    let count = rings.max(1);
    let facets = segments.max(6);
    let columns = facets + 1;
    let mut positions = Vec::with_capacity(count * 2 * columns);
    let mut fx0 = Vec::with_capacity(count * 2 * columns);
    let mut indices = Vec::with_capacity(count * facets * 6);
    for ring in 0..count {
        let base = (ring * 2 * columns) as u32;
        for band in 0..2 {
            for j in 0..columns {
                positions.push([band as f32, j as f32 / facets as f32, 0.0]);
                fx0.push([ring as f32, 0.0, 0.0, 0.0]);
            }
        }
        for j in 0..facets as u32 {
            let a = base + j;
            let b = base + columns as u32 + j;
            indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    param_mesh(positions, fx0, indices)
}

/* ---------------------------------------------------------------------- */
/* Ribbon                                                                  */
/* ---------------------------------------------------------------------- */

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RibbonMode {
    /// Lies in the ground plane.
    Flat,
    /// Always faces the camera.
    #[default]
    Billboard,
    /// Keeps the normal given with each build.
    Oriented,
    /// A standing curtain: its lower edge on the line, its upper edge `width` above it.
    Upright,
}

/// How a ribbon is laid along its points (the reference's `build` options).
#[derive(Clone, Copy)]
pub struct RibbonBuild<'a> {
    /// The ribbon's width in metres (it straddles the line, except `Upright`).
    pub width: f32,
    pub mode: RibbonMode,
    /// For `Billboard`.
    pub camera_position: Option<Vec3>,
    /// For `Oriented`.
    pub normal: Option<Vec3>,
    /// A width multiplier along the ribbon: (0..1 along it, the point's index).
    pub width_profile: Option<&'a dyn Fn(f32, usize) -> f32>,
    /// Radians the ribbon rolls about its line from one end to the other, and where it starts.
    pub twist: f32,
    pub twist_phase: f32,
    /// How many of the points to use (all of them otherwise).
    pub count: Option<usize>,
}

impl Default for RibbonBuild<'_> {
    fn default() -> Self {
        RibbonBuild { width: 0.5, mode: RibbonMode::Billboard, camera_position: None, normal: None, width_profile: None, twist: 0.0, twist_phase: 0.0, count: None }
    }
}

/// A strip of quads along a line of points, rebuilt as the line moves (the reference's
/// `RibbonGeometry`). `build` lays it; `mesh` gives what to draw (`FxShape::set_mesh`).
///
/// Per vertex: `position` in the world, `uv` (x along, y across), `fx0` = (normal, the share of
/// the length along), `fx1` = (-1 or 1 for its edge, a fixed random number, 0, 0); with `frame`
/// also `fx2` = the line's point it was offset from and `fx3` = the line's tangent there.
pub struct RibbonGeometry {
    pub max_segments: usize,
    pub has_frame: bool,
    pub segment_count: usize,
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    /// (normal, dist).
    fx0: Vec<[f32; 4]>,
    /// (side, random, 0, 0).
    fx1: Vec<[f32; 4]>,
    centres: Vec<[f32; 4]>,
    tangents: Vec<[f32; 4]>,
}

impl RibbonGeometry {
    /// `rand` gives each vertex its fixed random number (the cast's: `&mut || fx.rand()`).
    pub fn new(max_segments: usize, frame: bool, rand: &mut dyn FnMut() -> f32) -> Self {
        let vertices = (max_segments + 1) * 2;
        let fx1 = (0..vertices).map(|i| [if i % 2 == 0 { -1.0 } else { 1.0 }, rand(), 0.0, 0.0]).collect();
        RibbonGeometry {
            max_segments,
            has_frame: frame,
            segment_count: 0,
            positions: vec![[0.0; 3]; vertices],
            uvs: vec![[0.0; 2]; vertices],
            fx0: vec![[0.0; 4]; vertices],
            fx1,
            centres: if frame { vec![[0.0; 4]; vertices] } else { Vec::new() },
            tangents: if frame { vec![[0.0; 4]; vertices] } else { Vec::new() },
        }
    }

    /// Lays the ribbon along `points` (two or more).
    pub fn build(&mut self, points: &[Vec3], options: &RibbonBuild) -> &mut Self {
        let count = options.count.unwrap_or(points.len()).min(points.len()).min(self.max_segments + 1);
        if count < 2 {
            self.segment_count = 0;
            return self;
        }
        let o = options;

        // Arc length first, so uvs and profiles go by distance, not by index.
        let total: f32 = (1..count).map(|i| points[i].distance(points[i - 1])).sum();
        let inv_total = if total > 1e-5 { 1.0 / total } else { 0.0 };

        let mut travelled = 0.0;
        for i in 0..count {
            let point = points[i];
            if i > 0 {
                travelled += point.distance(points[i - 1]);
            }
            let t = travelled * inv_total;

            let mut tangent = if i == 0 {
                points[1] - points[0]
            } else if i == count - 1 {
                points[count - 1] - points[count - 2]
            } else {
                points[i + 1] - points[i - 1]
            };
            if tangent.length_squared() < 1e-10 {
                tangent = Vec3::Z;
            }
            let tangent = tangent.normalize();

            let upright = o.mode == RibbonMode::Upright;
            let mut side = match (o.mode, o.normal) {
                (RibbonMode::Upright, _) => Vec3::Y,
                (RibbonMode::Flat, _) => tangent.cross(Vec3::Y),
                (RibbonMode::Oriented, Some(normal)) => tangent.cross(normal),
                _ => tangent.cross(o.camera_position.unwrap_or(Vec3::Y) - point),
            };
            if side.length_squared() < 1e-10 {
                side = Vec3::X;
            }
            let mut side = side.normalize();
            if o.twist != 0.0 {
                side = Quat::from_axis_angle(tangent, o.twist * t + o.twist_phase) * side;
            }
            let normal = tangent.cross(side).normalize_or_zero();

            let scaled = o.width * o.width_profile.map_or(1.0, |f| f(t, i));
            // Upright ribbons grow from the line; the others straddle it.
            let (low, high) = if upright { (0.0, scaled) } else { (-scaled * 0.5, scaled * 0.5) };

            let i2 = i * 2;
            self.positions[i2] = (point + side * low).to_array();
            self.positions[i2 + 1] = (point + side * high).to_array();
            self.uvs[i2] = [t, 0.0];
            self.uvs[i2 + 1] = [t, 1.0];
            for v in 0..2 {
                self.fx0[i2 + v] = [normal.x, normal.y, normal.z, t];
                if self.has_frame {
                    self.centres[i2 + v] = [point.x, point.y, point.z, 0.0];
                    self.tangents[i2 + v] = [tangent.x, tangent.y, tangent.z, 0.0];
                }
            }
        }
        self.segment_count = count - 1;
        self
    }

    /// Nothing to draw until it's built again.
    pub fn clear(&mut self) {
        self.segment_count = 0;
    }

    /// What's built, as a mesh (one hidden triangle when nothing is: hide the shape then).
    pub fn mesh(&self) -> Mesh {
        let vertices = if self.segment_count == 0 { 3 } else { (self.segment_count + 1) * 2 };
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        if self.segment_count == 0 {
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3]);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; 3]);
            mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 3]);
            mesh.insert_attribute(ATTRIBUTE_FX[1], vec![[0.0f32; 4]; 3]);
            if self.has_frame {
                mesh.insert_attribute(ATTRIBUTE_FX[2], vec![[0.0f32; 4]; 3]);
                mesh.insert_attribute(ATTRIBUTE_FX[3], vec![[0.0f32; 4]; 3]);
            }
            mesh.insert_indices(Indices::U32(vec![0, 1, 2]));
            return mesh;
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions[..vertices].to_vec());
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs[..vertices].to_vec());
        mesh.insert_attribute(ATTRIBUTE_FX[0], self.fx0[..vertices].to_vec());
        mesh.insert_attribute(ATTRIBUTE_FX[1], self.fx1[..vertices].to_vec());
        if self.has_frame {
            mesh.insert_attribute(ATTRIBUTE_FX[2], self.centres[..vertices].to_vec());
            mesh.insert_attribute(ATTRIBUTE_FX[3], self.tangents[..vertices].to_vec());
        }
        let mut indices = Vec::with_capacity(self.segment_count * 6);
        for s in 0..self.segment_count as u32 {
            let a = s * 2;
            indices.extend_from_slice(&[a, a + 1, a + 2, a + 2, a + 1, a + 3]);
        }
        mesh.insert_indices(Indices::U32(indices));
        mesh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crystal_is_closed_and_faces_outwards() {
        let solid = crystal(&CrystalOptions { sides: 7.0, ..Default::default() });
        assert_eq!(solid.positions.len(), 5 * 7 + 2);
        assert_eq!(solid.indices.len(), (4 * 7 * 2 + 7 * 2) * 3);
        // Outward faces: the volume by the divergence theorem is positive.
        let volume: f32 = solid.triangles().chunks_exact(3).map(|t| t[0].dot(t[1].cross(t[2])) / 6.0).sum();
        assert!(volume > 0.02, "{volume}");
    }

    #[test]
    fn an_icosphere_has_three_js_triangle_counts_on_the_unit_sphere() {
        for detail in 0..4 {
            let tris = icosphere_triangles(detail);
            assert_eq!(tris.len(), 20 * (detail as usize + 1).pow(2) * 3);
            assert!(tris.iter().all(|p| (p.length() - 1.0).abs() < 1e-5));
        }
        let volume: f32 = icosphere_triangles(2).chunks_exact(3).map(|t| t[0].dot(t[1].cross(t[2])) / 6.0).sum();
        assert!(volume > 3.5, "{volume}");
    }

    #[test]
    fn an_asteroid_keeps_its_facets_joined() {
        let tris = asteroid_triangles(&AsteroidOptions { detail: 1.0, ..Default::default() });
        assert_eq!(tris.len(), 20 * 4 * 3);
        assert!(tris.iter().all(|p| p.length() > 0.3 && p.length() < 1.6));
    }

    #[test]
    fn a_ribbon_lays_two_vertices_a_point() {
        let mut dice = 0.0;
        let mut ribbon = RibbonGeometry::new(8, true, &mut || {
            dice += 0.01;
            dice
        });
        let points = [Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 0.0, -3.0)];
        ribbon.build(&points, &RibbonBuild { width: 1.0, mode: RibbonMode::Flat, ..Default::default() });
        assert_eq!(ribbon.segment_count, 2);
        let mesh = ribbon.mesh();
        assert_eq!(mesh.count_vertices(), 6);
        assert_eq!(ribbon.positions[0], [-0.5, 0.0, 0.0]);
        assert_eq!(ribbon.positions[1], [0.5, 0.0, 0.0]);
        assert!((ribbon.fx0[2][3] - 1.0 / 3.0).abs() < 1e-6);
    }
}
