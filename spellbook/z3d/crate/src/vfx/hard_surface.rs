//! Machined metal bodies (the reference's `vfx/HardSurface`): gears, pistons, saw blades, plates,
//! bolts and anvils built from their measurements, the brushed-metal surface they're drawn with,
//! and two solvers (a meshing gear train, and the sparks off a grinding contact).
//!
//! **Shapes.** Each kind has a struct of measurements whose `Default` is the reference's
//! ([`GearShape`], [`PistonShape`], [`SawbladeShape`], [`PlateShape`], [`BoltShape`],
//! [`AnvilShape`]); [`HardShape`] holds one of any kind. `create_*_geometry` builds a
//! [`HardGeometry`]: a unit body (1 across or 1 tall, whichever is larger), standing on y = 0,
//! centred on the y axis, with creased normals and each vertex's edge wear. [`ShapeCache`] rebuilds
//! one only when a measurement changes.
//!
//! **Drawing.** [`HardSurfaceMaterial`] is the look ([`HardSurfaceParams`], the reference's
//! `hardSurfaceParams()`); a [`HardMesh`] draws one geometry at up to `capacity` places with it
//! (the reference's `Mesh` or `InstancedMesh` with the patched material):
//!
//! ```ignore
//! // In a spell's `new`:
//! let metal = HardSurfaceMaterial::new(false);
//! let cache = ShapeCache::new(1);
//! let gears = HardMesh::new(fx, HardMeshOptions { name: "gearlock.gears".into(), capacity: 12, ..default() });
//! // Each frame:
//! metal.sync(&HardSurfaceParams { color_metal: s.color_metal, heat: 0.2, glow: fx.g.glow, ..default() });
//! gears.set_geometry(&cache.get(0, &HardShape::Gear(GearShape { teeth: 14.0, ..default() })));
//! gears.count = 2;
//! gears.set_matrix_at(0, Transform::from_xyz(0.0, 0.1, 0.0).with_scale(Vec3::splat(1.2)));
//! gears.set_heat_at(0, 0.3);
//! gears.update(fx, &metal);
//! // In `on_destroy`:
//! gears.count = 0;
//! gears.update(fx, &metal);
//! ```
//!
//! The bodies are placed here, on the CPU, into one mesh (so they cast the shadows they should),
//! and the shader (`hard_surface.wesl`) reads each vertex's place on the unit body, its world
//! normal, its edge wear and its body's heat. Another system that places bodies itself
//! (`Projectile`) can draw them with the same surface: [`hard_surface_shape`] is the shape and
//! [`HardSurfaceMaterial::set`] gives it the look.

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::math::{Affine3A, Mat3A};
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::{ATTRIBUTE_FX, FxShape};
use z3d_engine::vfx::{FxBlend, ShapeDesc, ShapeId};

use crate::fx_uniforms;
use crate::particles::Emit;
use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};

const DEG: f64 = PI / 180.0;

fn sat(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn smooth(e0: f64, e1: f64, x: f64) -> f64 {
    let span = if e1 - e0 == 0.0 { 1e-6 } else { e1 - e0 };
    let t = sat((x - e0) / span);
    t * t * (3.0 - 2.0 * t)
}

/// The reference's `hash11`, in doubles as JavaScript works it out.
fn hash11(n: f64) -> f64 {
    let s = (n * 127.1).sin() * 43_758.545_312_3;
    s - s.floor()
}

/// Which way a body's own axis points once built (the builders make it along z).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HardAxis {
    #[default]
    Y,
    X,
    Z,
}

pub const HARD_SHAPE_NAMES: [&str; 6] = ["GEAR", "PISTON", "SAWBLADE", "PLATE", "BOLT", "ANVIL"];

/// An involute spur gear. Lengths are in tooth modules or shares of the tip radius; counts are
/// rounded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GearShape {
    pub teeth: f32,
    pub pressure_angle: f32,
    pub addendum: f32,
    pub dedendum: f32,
    pub backlash: f32,
    pub root_fillet: f32,
    pub flank_steps: f32,
    pub tip_steps: f32,
    pub root_steps: f32,
    pub thickness: f32,
    pub chamfer: f32,
    pub bore: f32,
    pub bore_segments: f32,
    pub bore_chamfer: f32,
    pub lighten_holes: f32,
    pub lighten_radius: f32,
    pub lighten_ring: f32,
    pub lighten_segments: f32,
    pub crease_angle: f32,
    pub axis: HardAxis,
}

impl Default for GearShape {
    fn default() -> Self {
        GearShape {
            teeth: 14.0,
            pressure_angle: 20.0,
            addendum: 1.0,
            dedendum: 1.25,
            backlash: 0.04,
            root_fillet: 0.45,
            flank_steps: 6.0,
            tip_steps: 2.0,
            root_steps: 2.0,
            thickness: 0.22,
            chamfer: 0.018,
            bore: 0.3,
            bore_segments: 28.0,
            bore_chamfer: 0.014,
            lighten_holes: 0.0,
            lighten_radius: 0.14,
            lighten_ring: 0.58,
            lighten_segments: 16.0,
            crease_angle: 30.0,
            axis: HardAxis::Y,
        }
    }
}

/// A piston: a base, a rod with a collar, and a ringed head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PistonShape {
    pub length: f32,
    pub segments: f32,
    pub base_radius: f32,
    pub base_height: f32,
    pub base_chamfer: f32,
    pub rod_radius: f32,
    pub collar_at: f32,
    pub collar_radius: f32,
    pub collar_height: f32,
    pub collar_chamfer: f32,
    pub head_at: f32,
    pub head_radius: f32,
    pub head_chamfer: f32,
    pub rings: f32,
    pub ring_depth: f32,
    pub ring_height: f32,
    pub face_recess: f32,
    pub crease_angle: f32,
    pub axis: HardAxis,
}

impl Default for PistonShape {
    fn default() -> Self {
        PistonShape {
            length: 2.4,
            segments: 24.0,
            base_radius: 0.46,
            base_height: 0.16,
            base_chamfer: 0.05,
            rod_radius: 0.17,
            collar_at: 0.46,
            collar_radius: 0.3,
            collar_height: 0.13,
            collar_chamfer: 0.045,
            head_at: 0.7,
            head_radius: 0.5,
            head_chamfer: 0.07,
            rings: 2.0,
            ring_depth: 0.035,
            ring_height: 0.05,
            face_recess: 0.05,
            crease_angle: 26.0,
            axis: HardAxis::Y,
        }
    }
}

/// A circular saw blade: raked teeth, gullets, an arbor hole and expansion slots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SawbladeShape {
    pub teeth: f32,
    pub rake: f32,
    pub clearance: f32,
    pub gullet: f32,
    pub gullet_steps: f32,
    pub flank_steps: f32,
    pub tip_land: f32,
    pub thickness: f32,
    pub chamfer: f32,
    pub arbor: f32,
    pub arbor_segments: f32,
    pub slots: f32,
    pub slot_depth: f32,
    pub slot_width: f32,
    pub slot_steps: f32,
    pub crease_angle: f32,
    pub axis: HardAxis,
}

impl Default for SawbladeShape {
    fn default() -> Self {
        SawbladeShape {
            teeth: 22.0,
            rake: 14.0,
            clearance: 26.0,
            gullet: 0.16,
            gullet_steps: 4.0,
            flank_steps: 3.0,
            tip_land: 0.35,
            thickness: 0.05,
            chamfer: 0.012,
            arbor: 0.16,
            arbor_segments: 20.0,
            slots: 4.0,
            slot_depth: 0.3,
            slot_width: 0.035,
            slot_steps: 3.0,
            crease_angle: 30.0,
            axis: HardAxis::X,
        }
    }
}

/// A rounded plate with bevelled edges and countersunk bolt holes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateShape {
    pub width: f32,
    pub depth: f32,
    pub thickness: f32,
    pub corner: f32,
    pub corner_steps: f32,
    pub bevel: f32,
    pub bolts: f32,
    pub bolt_radius: f32,
    pub bolt_inset: f32,
    pub bolt_segments: f32,
    pub counter_sink: f32,
    pub counter_depth: f32,
    pub crease_angle: f32,
    pub axis: HardAxis,
}

impl Default for PlateShape {
    fn default() -> Self {
        PlateShape {
            width: 1.0,
            depth: 0.7,
            thickness: 0.12,
            corner: 0.1,
            corner_steps: 4.0,
            bevel: 0.03,
            bolts: 4.0,
            bolt_radius: 0.055,
            bolt_inset: 0.16,
            bolt_segments: 14.0,
            counter_sink: 0.03,
            counter_depth: 0.035,
            crease_angle: 34.0,
            axis: HardAxis::Y,
        }
    }
}

/// A hex-head bolt with a washer and a cut thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoltShape {
    pub length: f32,
    pub head_height: f32,
    pub head_chamfer: f32,
    pub washer: f32,
    pub washer_radius: f32,
    pub shank_radius: f32,
    pub shank_segments: f32,
    pub thread_turns: f32,
    pub thread_depth: f32,
    pub thread_from: f32,
    pub thread_steps: f32,
    pub tip_taper: f32,
    pub crease_angle: f32,
    pub axis: HardAxis,
}

impl Default for BoltShape {
    fn default() -> Self {
        BoltShape {
            length: 2.2,
            head_height: 0.62,
            head_chamfer: 0.09,
            washer: 0.06,
            washer_radius: 0.62,
            shank_radius: 0.29,
            shank_segments: 18.0,
            thread_turns: 9.0,
            thread_depth: 0.035,
            thread_from: 0.28,
            thread_steps: 6.0,
            tip_taper: 0.1,
            crease_angle: 28.0,
            axis: HardAxis::Y,
        }
    }
}

/// An anvil: a base, a waist and a face lofted through rounded sections, with a horn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnvilShape {
    pub height: f32,
    pub face_width: f32,
    pub face_depth: f32,
    pub face_height: f32,
    pub waist_width: f32,
    pub waist_depth: f32,
    pub waist_height: f32,
    pub base_width: f32,
    pub base_depth: f32,
    pub base_height: f32,
    pub corner: f32,
    pub corner_steps: f32,
    pub fillet: f32,
    pub fillet_passes: f32,
    pub sections: f32,
    pub horn: f32,
    pub horn_radius: f32,
    pub horn_droop: f32,
    pub horn_sections: f32,
    pub horn_steps: f32,
    pub crease_angle: f32,
    pub axis: HardAxis,
}

impl Default for AnvilShape {
    fn default() -> Self {
        AnvilShape {
            height: 0.66,
            face_width: 0.5,
            face_depth: 0.42,
            face_height: 0.14,
            waist_width: 0.24,
            waist_depth: 0.22,
            waist_height: 0.28,
            base_width: 0.52,
            base_depth: 0.44,
            base_height: 0.12,
            corner: 0.11,
            corner_steps: 3.0,
            fillet: 0.62,
            fillet_passes: 4.0,
            sections: 26.0,
            horn: 0.46,
            horn_radius: 0.3,
            horn_droop: 0.06,
            horn_sections: 10.0,
            horn_steps: 12.0,
            crease_angle: 34.0,
            axis: HardAxis::Y,
        }
    }
}

/// One body's kind and measurements (the reference's `HardShape` number with its shape block).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HardShape {
    Gear(GearShape),
    Piston(PistonShape),
    Sawblade(SawbladeShape),
    Plate(PlateShape),
    Bolt(BoltShape),
    Anvil(AnvilShape),
}

impl HardShape {
    /// The reference's number for its kind (0 gear ... 5 anvil).
    pub fn kind(&self) -> usize {
        match self {
            HardShape::Gear(_) => 0,
            HardShape::Piston(_) => 1,
            HardShape::Sawblade(_) => 2,
            HardShape::Plate(_) => 3,
            HardShape::Bolt(_) => 4,
            HardShape::Anvil(_) => 5,
        }
    }

    pub fn name(&self) -> &'static str {
        HARD_SHAPE_NAMES[self.kind()]
    }
}

/// A kind's default measurements, by the reference's number (its `hardShape(kind)`).
pub fn hard_shape(kind: usize) -> HardShape {
    match kind {
        0 => HardShape::Gear(GearShape::default()),
        1 => HardShape::Piston(PistonShape::default()),
        2 => HardShape::Sawblade(SawbladeShape::default()),
        3 => HardShape::Plate(PlateShape::default()),
        4 => HardShape::Bolt(BoltShape::default()),
        5 => HardShape::Anvil(AnvilShape::default()),
        _ => panic!("HardSurface: unknown shape kind {kind}"),
    }
}

/// A built body: a unit solid with creased normals and, for each vertex, how much wear its edge
/// takes (0 a flat face, 1 a sharp corner).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HardGeometry {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub edges: Vec<f32>,
    pub indices: Vec<u32>,
}

impl HardGeometry {
    /// The unit body as a mesh: positions, normals, and the edge wear in `uv.x` (what
    /// `Projectile` wants for a body drawn with [`hard_surface_shape`]).
    pub fn mesh(&self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.edges.iter().map(|e| [*e, 0.0]).collect::<Vec<_>>());
        mesh.insert_indices(Indices::U32(self.indices.clone()));
        mesh
    }
}

type P2 = [f64; 2];
type P3 = [f64; 3];

/// Vertices, triangles and each vertex's wear hint, before the normals are worked out.
#[derive(Default)]
struct Surface {
    pos: Vec<P3>,
    tri: Vec<u32>,
    hint: Vec<f64>,
}

impl Surface {
    fn vertex(&mut self, x: f64, y: f64, z: f64, hint: f64) -> u32 {
        self.pos.push([x, y, z]);
        self.hint.push(hint);
        (self.hint.len() - 1) as u32
    }

    fn face(&mut self, a: u32, b: u32, c: u32) {
        self.tri.extend_from_slice(&[a, b, c]);
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri.extend_from_slice(&[a, b, c, a, c, d]);
    }
}

/// The wear a creased edge gets when its builder gave it none.
const CREASE_WEAR: f64 = 0.22;

/// A length as JavaScript's `Math.hypot` works it out (scaled by the largest part, summed with
/// compensation): faces that meet at exactly the crease angle then fall the same side of it as in
/// the reference.
fn js_hypot(parts: &[f64]) -> f64 {
    let max = parts.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0f64, 0.0f64);
    for c in parts {
        let n = c.abs() / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

fn hypot3(v: P3) -> f64 {
    js_hypot(&v)
}

fn hypot2(x: f64, y: f64) -> f64 {
    js_hypot(&[x, y])
}

/// A measurement as the double its decimal spells (0.12, not the nearest `f32` to it widened), so
/// the bodies come out the same as the reference's to the last bit that matters.
fn d(v: f32) -> f64 {
    v.to_string().parse().unwrap_or(v as f64)
}

/// Splits each vertex where its faces meet at more than `crease_angle`, gives every split its own
/// normal, wears the creases, and seats the body as a unit on its axis.
fn finish_surface(surface: &Surface, crease_angle: f64, axis: HardAxis) -> HardGeometry {
    let crease_cos = (crease_angle.clamp(1.0, 179.0) * DEG).cos();
    let pos = &surface.pos;
    let src = &surface.tri;
    let vertex_count = pos.len();

    let mut centre = [0.0f64; 3];
    for p in pos {
        centre[0] += p[0];
        centre[1] += p[1];
        centre[2] += p[2];
    }
    if vertex_count > 0 {
        for c in &mut centre {
            *c /= vertex_count as f64;
        }
    }

    // Each vertex's groups of faces that agree within the crease angle (their summed normals).
    let mut groups: Vec<Vec<P3>> = vec![Vec::new(); vertex_count];
    let mut kept: Vec<u32> = Vec::with_capacity(src.len());
    let mut corner_group: Vec<usize> = Vec::with_capacity(src.len());
    for t in src.chunks_exact(3) {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let u = [pos[b][0] - pos[a][0], pos[b][1] - pos[a][1], pos[b][2] - pos[a][2]];
        let v = [pos[c][0] - pos[a][0], pos[c][1] - pos[a][1], pos[c][2] - pos[a][2]];
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let area2 = hypot3(n);
        if area2.is_nan() || area2 <= 1e-12 {
            continue;
        }
        let f = [n[0] / area2, n[1] / area2, n[2] / area2];
        kept.extend_from_slice(t);
        for corner in [a, b, c] {
            let list = &mut groups[corner];
            let mut picked = None;
            for (g, group) in list.iter().enumerate() {
                let len = hypot3(*group);
                if len <= 1e-12 {
                    continue;
                }
                if (group[0] * f[0] + group[1] * f[1] + group[2] * f[2]) / len >= crease_cos {
                    picked = Some(g);
                    break;
                }
            }
            let picked = picked.unwrap_or_else(|| {
                list.push([0.0; 3]);
                list.len() - 1
            });
            let group = &mut list[picked];
            group[0] += n[0];
            group[1] += n[1];
            group[2] += n[2];
            corner_group.push(picked);
        }
    }

    let mut out_pos: Vec<P3> = Vec::new();
    let mut out_normal: Vec<P3> = Vec::new();
    let mut out_edge: Vec<f32> = Vec::new();
    let mut base = vec![0usize; vertex_count];
    for v in 0..vertex_count {
        let list = &groups[v];
        base[v] = out_edge.len();
        let p = pos[v];
        for group in list {
            let len = hypot3(*group);
            let len = if len == 0.0 { 1.0 } else { len };
            let n = [group[0] / len, group[1] / len, group[2] / len];
            out_pos.push(p);
            out_normal.push(n);
            let mut edge = surface.hint[v];
            if list.len() > 1 {
                // A convex crease is bright (it's the first thing a hand or a tool rubs); a
                // concave one is left dark.
                let d = [p[0] - centre[0], p[1] - centre[1], p[2] - centre[2]];
                let dlen = hypot3(d);
                let dlen = if dlen == 0.0 { 1.0 } else { dlen };
                let outward = (n[0] * d[0] + n[1] * d[1] + n[2] * d[2]) / dlen;
                edge = edge.max(CREASE_WEAR * smooth(-0.25, 0.35, outward));
            }
            out_edge.push(sat(edge) as f32);
        }
    }
    let indices: Vec<u32> = kept.iter().zip(&corner_group).map(|(v, g)| (base[*v as usize] + g) as u32).collect();

    seat_unit(&mut out_pos, &mut out_normal, axis);

    HardGeometry {
        positions: out_pos.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect(),
        normals: out_normal.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect(),
        edges: out_edge,
        indices,
    }
}

/// Turns the body's own axis (z as built) to `axis`, stands it on y = 0, centres it on the y axis
/// and scales it to a unit (its width or its height, whichever is larger).
fn seat_unit(pos: &mut [P3], normal: &mut [P3], axis: HardAxis) {
    if pos.is_empty() {
        return;
    }
    for list in [&mut *pos, &mut *normal] {
        for p in list.iter_mut() {
            let [x, y, z] = *p;
            match axis {
                HardAxis::Y => *p = [x, z, -y],
                HardAxis::X => *p = [z, y, -x],
                HardAxis::Z => {}
            }
        }
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for p in pos.iter() {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    let mid_x = (min[0] + max[0]) * 0.5;
    let mid_z = (min[2] + max[2]) * 0.5;
    let mut radius = 0.0f64;
    for p in pos.iter() {
        radius = radius.max(hypot2(p[0] - mid_x, p[2] - mid_z));
    }
    let span = (radius * 2.0).max(max[1] - min[1]).max(1e-4);
    let scale = 1.0 / span;
    for p in pos.iter_mut() {
        *p = [(p[0] - mid_x) * scale, (p[1] - min[1]) * scale, (p[2] - mid_z) * scale];
    }
}

/// The sharpest a mitred corner's inset may get (so a spike doesn't shoot past the contour).
const MITER_MIN: f64 = 0.34;

/// A closed contour moved in by `inset` along its corners' mitres (to the left of its direction).
fn inset_contour(points: &[P2], inset: f64) -> Vec<P2> {
    let n = points.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let p = points[i];
        let prev = points[(i + n - 1) % n];
        let next = points[(i + 1) % n];
        let (mut ax, mut ay) = (p[0] - prev[0], p[1] - prev[1]);
        let al = hypot2(ax, ay);
        let al = if al == 0.0 { 1.0 } else { al };
        ax /= al;
        ay /= al;
        let (mut bx, mut by) = (next[0] - p[0], next[1] - p[1]);
        let bl = hypot2(bx, by);
        let bl = if bl == 0.0 { 1.0 } else { bl };
        bx /= bl;
        by /= bl;
        let (n1x, n1y) = (-ay, ax);
        let (n2x, n2y) = (-by, bx);
        let (mut mx, mut my) = (n1x + n2x, n1y + n2y);
        let ml = hypot2(mx, my);
        if ml < 1e-6 {
            mx = n2x;
            my = n2y;
        } else {
            mx /= ml;
            my /= ml;
        }
        let cos = (mx * n2x + my * n2y).max(MITER_MIN);
        let scale = inset / cos;
        out.push([p[0] + mx * scale, p[1] + my * scale]);
    }
    out
}

fn circle_contour(cx: f64, cy: f64, radius: f64, segments: f64, winding: f64) -> Vec<P2> {
    let n = segments.round().max(3.0) as usize;
    (0..n)
        .map(|i| {
            let a = (winding * i as f64 * TAU) / n as f64;
            [cx + a.cos() * radius, cy + a.sin() * radius]
        })
        .collect()
}

struct Extrude<'a> {
    outline: &'a [P2],
    holes: &'a [Vec<P2>],
    z0: f64,
    z1: f64,
    chamfer: f64,
    chamfer_depth: Option<f64>,
    hole_chamfer: f64,
    hole_chamfer_depth: Option<f64>,
    hint: f64,
}

/// A contour with holes pushed from `z0` to `z1`, its rims chamfered, capped at both ends.
fn extrude_contour(surface: &mut Surface, spec: &Extrude) {
    let Extrude { outline, holes, z0, z1, chamfer, hole_chamfer, hint, .. } = *spec;
    let height = z1 - z0;
    let c_depth = spec.chamfer_depth.unwrap_or(chamfer).min(height * 0.45);
    let h_depth = spec.hole_chamfer_depth.unwrap_or(hole_chamfer).min(height * 0.45);
    let mut sorted = [z0, z0 + c_depth, z0 + h_depth, z1 - h_depth, z1 - c_depth, z1];
    sorted.sort_by(|a, b| a.total_cmp(b));
    let heights: Vec<f64> = sorted.iter().enumerate().filter(|(i, z)| *i == 0 || **z - sorted[*i - 1] > 1e-7).map(|(_, z)| *z).collect();
    let ramp_at = |z: f64, inset: f64, depth: f64| {
        if inset <= 1e-7 {
            return 0.0;
        }
        let from_bottom = if depth > 1e-7 { sat((z - z0) / depth) } else { 1.0 };
        let from_top = if depth > 1e-7 { sat((z1 - z) / depth) } else { 1.0 };
        inset * (1.0 - from_bottom.min(from_top))
    };

    let contours: Vec<&[P2]> = std::iter::once(outline).chain(holes.iter().map(|h| h.as_slice())).collect();
    // One row for each height: every contour's vertex ids and where they are.
    let mut rings: Vec<Vec<(Vec<u32>, Vec<P2>)>> = Vec::new();
    for z in &heights {
        let oi = ramp_at(*z, chamfer, c_depth);
        let hi = ramp_at(*z, hole_chamfer, h_depth);
        let mut row = Vec::new();
        for (c, contour) in contours.iter().enumerate() {
            let inset = if c == 0 { oi } else { hi };
            let full = if c == 0 { chamfer } else { hole_chamfer };
            let pts = if inset > 1e-7 { inset_contour(contour, inset) } else { contour.to_vec() };
            let wear = if full > 1e-7 { hint.max(inset / full) } else { hint };
            let ids = pts.iter().map(|p| surface.vertex(p[0], p[1], *z, wear)).collect();
            row.push((ids, pts));
        }
        rings.push(row);
    }
    for l in 0..rings.len() - 1 {
        for c in 0..contours.len() {
            let lower = &rings[l][c].0;
            let upper = &rings[l + 1][c].0;
            let n = lower.len();
            for i in 0..n {
                let j = (i + 1) % n;
                surface.tri.extend_from_slice(&[lower[i], lower[j], upper[j], lower[i], upper[j], upper[i]]);
            }
        }
    }
    cap_contour_ring(surface, &rings[0], false);
    cap_contour_ring(surface, &rings[rings.len() - 1], true);
}

fn cap_contour_ring(surface: &mut Surface, row: &[(Vec<u32>, Vec<P2>)], up: bool) {
    let holes: Vec<&[P2]> = row[1..].iter().map(|h| h.1.as_slice()).collect();
    let faces = triangulate_shape(&row[0].1, &holes);
    let flat: Vec<u32> = row.iter().flat_map(|r| r.0.iter().copied()).collect();
    for face in faces {
        let (Some(a), Some(b), Some(c)) = (flat.get(face[0]), flat.get(face[1]), flat.get(face[2])) else { continue };
        if up {
            surface.face(*a, *b, *c);
        } else {
            surface.face(*a, *c, *b);
        }
    }
}

struct Station {
    r: f64,
    z: f64,
    hint: f64,
}

/// A profile of radii turned about z. `radial` may change each vertex's radius (a thread).
fn revolve_profile(surface: &mut Surface, stations: &[Station], segments: f64, radial: Option<&dyn Fn(f64, f64, f64) -> f64>, cap_bottom: bool, cap_top: bool, hint: f64) {
    let n = segments.round().max(3.0) as usize;
    // (true: a single vertex on the axis.)
    let mut rings: Vec<(bool, Vec<u32>)> = Vec::new();
    for station in stations {
        let r = station.r.max(0.0);
        if r < 1e-5 {
            rings.push((true, vec![surface.vertex(0.0, 0.0, station.z, station.hint)]));
            continue;
        }
        let ids = (0..n)
            .map(|i| {
                let a = (i as f64 * TAU) / n as f64;
                let rr = radial.map_or(r, |f| f(station.z, a, r));
                surface.vertex(a.cos() * rr, a.sin() * rr, station.z, station.hint)
            })
            .collect();
        rings.push((false, ids));
    }
    for s in 0..rings.len() - 1 {
        let (lower, upper) = (&rings[s], &rings[s + 1]);
        if lower.0 && upper.0 {
            continue;
        }
        for i in 0..n {
            let j = (i + 1) % n;
            if lower.0 {
                surface.tri.extend_from_slice(&[lower.1[0], upper.1[i], upper.1[j]]);
            } else if upper.0 {
                surface.tri.extend_from_slice(&[upper.1[0], lower.1[j], lower.1[i]]);
            } else {
                surface.tri.extend_from_slice(&[lower.1[i], lower.1[j], upper.1[j], lower.1[i], upper.1[j], upper.1[i]]);
            }
        }
    }
    let first = rings[0].clone();
    let last = rings[rings.len() - 1].clone();
    if cap_bottom && !first.0 {
        let centre = surface.vertex(0.0, 0.0, stations[0].z, hint);
        for i in 0..n {
            surface.face(centre, first.1[(i + 1) % n], first.1[i]);
        }
    }
    if cap_top && !last.0 {
        let centre = surface.vertex(0.0, 0.0, stations[stations.len() - 1].z, hint);
        for i in 0..n {
            surface.face(centre, last.1[i], last.1[(i + 1) % n]);
        }
    }
}

/// A skin through a run of sections (each with the same number of points), fanned shut at the
/// ends.
fn loft_sections(surface: &mut Surface, sections: &[Vec<P3>], cap_first: bool, cap_last: bool, hint: f64, hints: Option<&[f64]>) {
    let rings: Vec<Vec<u32>> = sections
        .iter()
        .enumerate()
        .map(|(s, section)| {
            let wear = hints.and_then(|h| h.get(s).copied()).unwrap_or(hint);
            section.iter().map(|p| surface.vertex(p[0], p[1], p[2], wear)).collect()
        })
        .collect();
    for s in 0..rings.len() - 1 {
        let n = rings[s].len();
        for i in 0..n {
            let j = (i + 1) % n;
            surface.quad(rings[s][i], rings[s][j], rings[s + 1][j], rings[s + 1][i]);
        }
    }
    let mut fan = |ring: &[u32], section: &[P3], forward: bool| {
        let mut c = [0.0f64; 3];
        for p in section {
            c[0] += p[0];
            c[1] += p[1];
            c[2] += p[2];
        }
        let inv = 1.0 / section.len().max(1) as f64;
        let centre = surface.vertex(c[0] * inv, c[1] * inv, c[2] * inv, hint);
        let n = ring.len();
        for i in 0..n {
            let j = (i + 1) % n;
            if forward {
                surface.face(centre, ring[i], ring[j]);
            } else {
                surface.face(centre, ring[j], ring[i]);
            }
        }
    };
    if cap_first {
        fan(&rings[0], &sections[0], false);
    }
    if cap_last {
        fan(&rings[rings.len() - 1], &sections[sections.len() - 1], true);
    }
}

fn rounded_rect(half_width: f64, half_depth: f64, corner: f64, steps: f64, z: f64) -> Vec<P3> {
    let r = corner.min(half_width * 0.99).min(half_depth * 0.99);
    let x = (half_width - r).max(0.0);
    let y = (half_depth - r).max(0.0);
    let n = steps.round().max(1.0) as usize;
    let mut out = Vec::with_capacity((n + 1) * 4);
    for (ox, oy, from) in [(x, y, 0.0), (-x, y, PI / 2.0), (-x, -y, PI), (x, -y, PI * 1.5)] {
        for i in 0..=n {
            let a = from + (i as f64 / n as f64) * (PI / 2.0);
            out.push([ox + a.cos() * r, oy + a.sin() * r, z]);
        }
    }
    out
}

/// Half widths and depths (z, w, d) between `keys`, sampled evenly and relaxed so the steps
/// between them become fillets.
fn smooth_profile(keys: &[P3], samples: f64, weight: f64, passes: f64) -> Vec<P3> {
    let count = samples.round().max(3.0) as usize;
    let mut out: Vec<P3> = Vec::with_capacity(count);
    let z_first = keys[0][0];
    let z_last = keys[keys.len() - 1][0];
    for i in 0..count {
        let z = z_first + ((z_last - z_first) * i as f64) / (count - 1) as f64;
        let mut k = 0;
        while k + 2 < keys.len() && keys[k + 1][0] < z {
            k += 1;
        }
        let (a, b) = (keys[k], keys[k + 1]);
        let t = if b[0] - a[0] > 1e-9 { ((z - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0) } else { 0.0 };
        out.push([z, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]);
    }
    let k = sat(weight);
    for _ in 0..passes.round().max(0.0) as usize {
        let copy = out.clone();
        for i in 1..out.len() - 1 {
            for c in [1, 2, 0] {
                out[i][c] = copy[i][c] + ((copy[i - 1][c] + copy[i + 1][c]) * 0.5 - copy[i][c]) * k;
            }
        }
    }
    out
}

fn involute(alpha: f64) -> f64 {
    alpha.tan() - alpha
}

/// Half a tooth's angle at radius `x` on its involute flank.
fn tooth_half_angle(x: f64, base_radius: f64, psi_pitch: f64, inv_alpha: f64) -> f64 {
    let cos_ax = (base_radius / x.max(1e-6)).clamp(-1.0, 1.0);
    psi_pitch + inv_alpha - involute(cos_ax.acos())
}

struct GearRadii {
    teeth: usize,
    pitch: f64,
    base: f64,
    outer: f64,
    root: f64,
    psi_pitch: f64,
    inv_alpha: f64,
    flank_start: f64,
    half_at_start: f64,
    half_at_tip: f64,
    pointed: bool,
}

/// A gear's radii for a tip radius of one half (its tooth module is whatever that takes).
fn gear_radii(shape: &GearShape) -> GearRadii {
    let teeth = d(shape.teeth).round().max(4.0);
    let addendum = d(shape.addendum).max(0.05);
    let dedendum = d(shape.dedendum).max(addendum * 0.2);
    let module = 1.0 / (teeth + 2.0 * addendum);
    let pitch = (module * teeth) / 2.0;
    let alpha = d(shape.pressure_angle).clamp(5.0, 35.0) * DEG;
    let base = pitch * alpha.cos();
    let tip = pitch + addendum * module;
    let root = (pitch - dedendum * module).max(module * 0.15);
    let psi_pitch = (PI / (2.0 * teeth)) * (1.0 - d(shape.backlash).clamp(0.0, 0.5));
    let inv_alpha = involute(alpha);
    // The flank can't start wider than its share of the pitch (few teeth, deep roots).
    let cap_angle = (PI / teeth) * 0.92;
    let mut flank_start = base.max(root) + 1e-5;
    if tooth_half_angle(flank_start, base, psi_pitch, inv_alpha) > cap_angle {
        let (mut lo, mut hi) = (flank_start, tip);
        for _ in 0..28 {
            let mid = (lo + hi) * 0.5;
            if tooth_half_angle(mid, base, psi_pitch, inv_alpha) > cap_angle {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        flank_start = hi;
    }
    // A tooth whose flanks meet below the tip ends in a point there.
    let mut outer = tip;
    if tooth_half_angle(tip, base, psi_pitch, inv_alpha) <= 1e-4 {
        let (mut lo, mut hi) = (flank_start, tip);
        for _ in 0..28 {
            let mid = (lo + hi) * 0.5;
            if tooth_half_angle(mid, base, psi_pitch, inv_alpha) > 1e-4 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        outer = lo.max(flank_start * 1.02);
    }
    GearRadii {
        teeth: teeth as usize,
        pitch,
        base,
        outer,
        root,
        psi_pitch,
        inv_alpha,
        flank_start,
        half_at_start: tooth_half_angle(flank_start, base, psi_pitch, inv_alpha).clamp(1e-4, cap_angle),
        half_at_tip: tooth_half_angle(outer, base, psi_pitch, inv_alpha).max(0.0),
        pointed: outer < tip - 1e-6,
    }
}

/// A gear's pitch radius as a share of its tip radius: what scales a built gear to mesh.
pub fn gear_pitch_fraction(shape: &GearShape) -> f32 {
    let r = gear_radii(shape);
    (r.pitch / r.outer) as f32
}

pub fn gear_root_fraction(shape: &GearShape) -> f32 {
    let r = gear_radii(shape);
    (r.root / r.outer) as f32
}

fn gear_outline(shape: &GearShape) -> Vec<P2> {
    let GearRadii { teeth, base, root, psi_pitch, inv_alpha, flank_start, half_at_start, half_at_tip, outer: tip_radius, pointed, .. } = gear_radii(shape);
    let flank_steps = d(shape.flank_steps).round().max(2.0) as usize;
    let tip_steps = d(shape.tip_steps).round().max(1.0) as usize;
    let root_steps = d(shape.root_steps).round().max(1.0) as usize;
    let tooth = PI / teeth as f64;
    let gap_half = tooth - half_at_start;
    let fillet_span = d(shape.root_fillet).clamp(0.0, 1.0) * gap_half.max(0.0) * 0.8;

    let mut points: Vec<P2> = Vec::new();
    let at = |points: &mut Vec<P2>, radius: f64, angle: f64| points.push([angle.cos() * radius, angle.sin() * radius]);
    let bezier = |points: &mut Vec<P2>, p0: P2, c: P2, p1: P2, t: f64| {
        let u = 1.0 - t;
        points.push([u * u * p0[0] + 2.0 * u * t * c[0] + t * t * p1[0], u * u * p0[1] + 2.0 * u * t * c[1] + t * t * p1[1]]);
    };
    let polar = |radius: f64, angle: f64| -> P2 { [angle.cos() * radius, angle.sin() * radius] };
    for k in 0..teeth {
        let centre = (k as f64 * TAU) / teeth as f64;
        // The root, then a fillet up into the leading flank.
        let gap_from = centre - tooth + fillet_span;
        let gap_to = centre - half_at_start - fillet_span;
        for i in 0..root_steps {
            at(&mut points, root, gap_from + ((gap_to - gap_from) * i as f64) / root_steps as f64);
        }
        let (f0, ct, f1) = (polar(root, gap_to), polar(root, centre - half_at_start), polar(flank_start, centre - half_at_start));
        for i in 0..3 {
            bezier(&mut points, f0, ct, f1, i as f64 / 3.0);
        }
        for i in 0..flank_steps {
            let x = flank_start + ((tip_radius - flank_start) * i as f64) / flank_steps as f64;
            at(&mut points, x, centre - tooth_half_angle(x, base, psi_pitch, inv_alpha).max(half_at_tip));
        }
        if pointed {
            at(&mut points, tip_radius, centre);
        } else {
            for i in 0..=tip_steps {
                at(&mut points, tip_radius, centre - half_at_tip + ((2.0 * half_at_tip) * i as f64) / tip_steps as f64);
            }
        }
        for i in (0..flank_steps).rev() {
            let x = flank_start + ((tip_radius - flank_start) * i as f64) / flank_steps as f64;
            at(&mut points, x, centre + tooth_half_angle(x, base, psi_pitch, inv_alpha).max(half_at_tip));
        }
        let (g0, cl, g1) = (polar(flank_start, centre + half_at_start), polar(root, centre + half_at_start), polar(root, centre + half_at_start + fillet_span));
        for i in 1..=3 {
            bezier(&mut points, g0, cl, g1, i as f64 / 3.0);
        }
    }
    dedupe_contour(points, 1e-6)
}

/// Drops points that repeat the one before (and a last that repeats the first).
fn dedupe_contour(points: Vec<P2>, epsilon: f64) -> Vec<P2> {
    let mut out: Vec<P2> = Vec::with_capacity(points.len());
    for p in points {
        if let Some(last) = out.last()
            && (last[0] - p[0]).abs() < epsilon
            && (last[1] - p[1]).abs() < epsilon
        {
            continue;
        }
        out.push(p);
    }
    while out.len() > 3 {
        let (first, last) = (out[0], out[out.len() - 1]);
        if (first[0] - last[0]).abs() < epsilon && (first[1] - last[1]).abs() < epsilon {
            out.pop();
        } else {
            break;
        }
    }
    out
}

pub fn create_gear_geometry(s: &GearShape) -> HardGeometry {
    let radii = gear_radii(s);
    let mut surface = Surface::default();
    let mut holes: Vec<Vec<P2>> = Vec::new();
    let bore = d(s.bore).clamp(0.0, 0.85) * radii.outer;
    if bore > 1e-3 {
        holes.push(circle_contour(0.0, 0.0, bore, d(s.bore_segments), -1.0));
    }
    let lighten = d(s.lighten_holes).round().max(0.0) as usize;
    if lighten > 0 {
        let ring = d(s.lighten_ring).clamp(0.0, 0.92) * radii.outer;
        let r = (d(s.lighten_radius).clamp(0.0, 0.4) * radii.outer).max(1e-3);
        for i in 0..lighten {
            let a = (i as f64 * TAU) / lighten as f64;
            holes.push(circle_contour(a.cos() * ring, a.sin() * ring, r, d(s.lighten_segments), -1.0));
        }
    }
    let thickness = d(s.thickness).max(0.01);
    extrude_contour(
        &mut surface,
        &Extrude { outline: &gear_outline(s), holes: &holes, z0: 0.0, z1: thickness, chamfer: d(s.chamfer).min(thickness * 0.4), chamfer_depth: None, hole_chamfer: d(s.bore_chamfer).min(thickness * 0.4), hole_chamfer_depth: None, hint: 0.0 },
    );
    finish_surface(&surface, d(s.crease_angle), s.axis)
}

fn saw_outline(shape: &SawbladeShape) -> Vec<P2> {
    let teeth = d(shape.teeth).round().max(3.0) as usize;
    let tip = 0.5f64;
    let gullet_radius = (tip * (1.0 - d(shape.gullet).clamp(0.02, 0.6))).max(tip * 0.2);
    let pitch_angle = TAU / teeth as f64;
    let land = d(shape.tip_land).clamp(0.02, 0.7) * pitch_angle * 0.5;
    // Both faces are logarithmic spirals (a constant angle to the radius), so their sweep is
    // tan(angle) * ln(tip / r); they're eased together when the tooth would overrun its pitch.
    let log_depth = (tip / gullet_radius).ln();
    let mut tan_rake = (d(shape.rake).clamp(-35.0, 45.0) * DEG).tan();
    let mut tan_clear = (d(shape.clearance).clamp(0.0, 60.0) * DEG).tan();
    let sum = (tan_rake + tan_clear) * log_depth;
    let upper = (pitch_angle - 2.0 * land) * 0.82;
    let lower = -2.0 * land * 0.82;
    let mut k = 1.0;
    if sum > upper && sum > 1e-9 {
        k = upper / sum;
    } else if sum < lower && sum < -1e-9 {
        k = lower / sum;
    }
    tan_rake *= k;
    tan_clear *= k;
    let steps = d(shape.flank_steps).round().max(1.0) as usize;
    let gullet_steps = d(shape.gullet_steps).round().max(1.0) as usize;

    let mut points: Vec<P2> = Vec::new();
    let mut at = |radius: f64, angle: f64| points.push([angle.cos() * radius, angle.sin() * radius]);
    for k in 0..teeth {
        let centre = k as f64 * pitch_angle;
        for i in 0..=steps {
            let r = gullet_radius + ((tip - gullet_radius) * i as f64) / steps as f64;
            at(r, centre - land - tan_clear * (tip / r).ln());
        }
        at(tip, centre + land);
        for i in 1..=steps {
            let r = tip - ((tip - gullet_radius) * i as f64) / steps as f64;
            at(r, centre + land + tan_rake * (tip / r).ln());
        }
        let from = centre + land + tan_rake * log_depth;
        let to = centre + pitch_angle - land - tan_clear * log_depth;
        for i in 1..gullet_steps {
            at(gullet_radius, from + ((to - from) * i as f64) / gullet_steps as f64);
        }
    }
    dedupe_contour(points, 1e-6)
}

/// A round-ended slot along the radius at `angle`, wound as a hole.
fn slot_contour(angle: f64, from: f64, to: f64, half_width: f64, steps: f64) -> Vec<P2> {
    let mut points: Vec<P2> = Vec::new();
    let (cos, sin) = (angle.cos(), angle.sin());
    let (perp_x, perp_y) = (-sin, cos);
    let n = steps.round().max(1.0) as usize;
    let mut cap = |radius: f64, sign: f64| {
        for i in 0..=n {
            let a = (PI * i as f64) / n as f64;
            let w = a.cos() * half_width * sign;
            let d = a.sin() * half_width * sign;
            points.push([cos * (radius + d) + perp_x * w, sin * (radius + d) + perp_y * w]);
        }
    };
    cap(to, 1.0);
    cap(from, -1.0);
    points.reverse();
    dedupe_contour(points, 1e-6)
}

pub fn create_sawblade_geometry(s: &SawbladeShape) -> HardGeometry {
    let mut surface = Surface::default();
    let tip = 0.5f64;
    let mut holes: Vec<Vec<P2>> = Vec::new();
    let arbor = d(s.arbor).clamp(0.0, 0.6) * tip;
    if arbor > 1e-3 {
        holes.push(circle_contour(0.0, 0.0, arbor, d(s.arbor_segments), -1.0));
    }
    let slots = d(s.slots).round().max(0.0) as usize;
    if slots > 0 {
        let gullet_radius = tip * (1.0 - d(s.gullet).clamp(0.02, 0.6));
        let to = gullet_radius - tip * 0.03;
        let from = (to - d(s.slot_depth).clamp(0.02, 0.7) * tip).max(arbor + tip * 0.06);
        let half_width = (d(s.slot_width).clamp(0.005, 0.2) * tip).max(1e-3);
        if to - from > half_width * 2.2 {
            for i in 0..slots {
                holes.push(slot_contour((i as f64 * TAU) / slots as f64 + PI / slots as f64, from, to, half_width, d(s.slot_steps)));
            }
        }
    }
    let thickness = d(s.thickness).max(0.006);
    extrude_contour(
        &mut surface,
        &Extrude { outline: &saw_outline(s), holes: &holes, z0: 0.0, z1: thickness, chamfer: d(s.chamfer).min(thickness * 0.4), chamfer_depth: None, hole_chamfer: (d(s.chamfer) * 0.6).min(thickness * 0.3), hole_chamfer_depth: None, hint: 0.0 },
    );
    finish_surface(&surface, d(s.crease_angle), s.axis)
}

pub fn create_plate_geometry(s: &PlateShape) -> HardGeometry {
    let mut surface = Surface::default();
    let half_w = d(s.width).max(0.05) * 0.5;
    let half_d = d(s.depth).max(0.05) * 0.5;
    let short = half_w.min(half_d) * 2.0;
    let corner = d(s.corner).clamp(0.0, 0.5) * short;
    let outline: Vec<P2> = rounded_rect(half_w, half_d, corner, d(s.corner_steps), 0.0).iter().map(|p| [p[0], p[1]]).collect();
    let bolts = d(s.bolts).round().max(0.0) as usize;
    let mut holes: Vec<Vec<P2>> = Vec::new();
    if bolts > 0 {
        let inset = d(s.bolt_inset).clamp(0.05, 0.45) * short;
        let r = (d(s.bolt_radius).clamp(0.005, 0.25) * short).max(1e-3);
        let x = (half_w - inset).max(0.0);
        let y = (half_d - inset).max(0.0);
        let spots = [[x, y], [-x, y], [-x, -y], [x, -y], [0.0, y], [0.0, -y], [x, 0.0], [-x, 0.0]];
        for spot in spots.iter().take(bolts) {
            holes.push(circle_contour(spot[0], spot[1], r, d(s.bolt_segments), -1.0));
        }
    }
    let thickness = d(s.thickness).max(0.01);
    extrude_contour(
        &mut surface,
        &Extrude {
            outline: &outline,
            holes: &holes,
            z0: 0.0,
            z1: thickness,
            chamfer: d(s.bevel).min(thickness * 0.4),
            chamfer_depth: None,
            hole_chamfer: d(s.counter_sink).clamp(0.0, 0.3) * short,
            hole_chamfer_depth: Some(d(s.counter_depth).min(thickness * 0.45)),
            hint: 0.0,
        },
    );
    finish_surface(&surface, d(s.crease_angle), s.axis)
}

/// Keeps a profile's stations from stepping back down the axis.
fn settle_stations(stations: &mut [Station]) {
    for i in 1..stations.len() {
        if stations[i].z < stations[i - 1].z {
            stations[i].z = stations[i - 1].z;
        }
    }
}

pub fn create_piston_geometry(s: &PistonShape) -> HardGeometry {
    let mut surface = Surface::default();
    let length = d(s.length).max(0.2);
    let mut stations: Vec<Station> = Vec::new();
    let mut add = |r: f64, z: f64, hint: f64| stations.push(Station { r: r.max(0.0), z, hint });

    let base_r = d(s.base_radius).max(0.02);
    let rod_r = d(s.rod_radius).clamp(0.01, base_r);
    let base_h = d(s.base_height).max(0.01) * length * 0.25;
    let base_c = d(s.base_chamfer).min(base_h * 0.45).min(base_r * 0.45);
    add(0.0, 0.0, 0.0);
    add(base_r - base_c, 0.0, 1.0);
    add(base_r, base_c, 0.0);
    add(base_r, base_h - base_c, 0.0);
    add(base_r - base_c, base_h, 1.0);
    add(rod_r, base_h + base_c * 0.4, 0.0);

    let collar_z = d(s.collar_at).clamp(0.05, 0.95) * length;
    let collar_r = d(s.collar_radius).clamp(rod_r, (base_r * 1.2).max(rod_r));
    let collar_h = d(s.collar_height).max(0.01) * length * 0.5;
    let collar_c = d(s.collar_chamfer).min(collar_h * 0.45).min((collar_r - rod_r) * 0.9 + 1e-4);
    add(rod_r, (collar_z - collar_h * 0.5 - collar_c).max(base_h + base_c), 0.0);
    add(collar_r - collar_c, collar_z - collar_h * 0.5, 1.0);
    add(collar_r, collar_z - collar_h * 0.5 + collar_c, 0.0);
    add(collar_r, collar_z + collar_h * 0.5 - collar_c, 0.0);
    add(collar_r - collar_c, collar_z + collar_h * 0.5, 1.0);
    add(rod_r, collar_z + collar_h * 0.5 + collar_c, 0.0);

    let head_z = d(s.head_at).clamp(0.2, 0.98) * length;
    let head_r = d(s.head_radius).max(collar_r);
    let head_c = d(s.head_chamfer).min(head_r * 0.4).min((length - head_z) * 0.4);
    add(rod_r, (head_z - head_c).max(collar_z + collar_h * 0.5 + collar_c * 1.5), 0.0);
    add(head_r - head_c, head_z, 1.0);
    add(head_r, head_z + head_c, 0.0);

    let rings = d(s.rings).round().max(0.0) as usize;
    let crown = length;
    let ring_span = crown - head_c - (head_z + head_c);
    if rings > 0 && ring_span > 0.0 {
        let depth = d(s.ring_depth).min(head_r * 0.5);
        let height = (d(s.ring_height) * length * 0.4).min(ring_span / (rings as f64 * 2.4));
        for i in 0..rings {
            let z = head_z + head_c + (ring_span * (i as f64 + 0.7)) / (rings as f64 + 0.4);
            add(head_r, z - height, 1.0);
            add(head_r - depth, z - height * 0.35, 0.0);
            add(head_r - depth, z + height * 0.35, 0.0);
            add(head_r, z + height, 1.0);
        }
    }
    add(head_r, crown - head_c, 0.0);
    let recess = d(s.face_recess).clamp(0.0, 0.4);
    add(head_r - head_c, crown, 1.0);
    if recess > 1e-4 {
        add(head_r * 0.72, crown, 1.0);
        add(head_r * 0.6, crown - recess * head_r * 0.5, 0.0);
        add(0.0, crown - recess * head_r * 0.55, 0.0);
    } else {
        add(0.0, crown, 0.0);
    }
    settle_stations(&mut stations);
    let (cap_bottom, cap_top) = (stations[0].r > 1e-5, stations[stations.len() - 1].r > 1e-5);
    revolve_profile(&mut surface, &stations, d(s.segments), None, cap_bottom, cap_top, 0.0);
    finish_surface(&surface, d(s.crease_angle), s.axis)
}

pub fn create_bolt_geometry(s: &BoltShape) -> HardGeometry {
    let mut surface = Surface::default();
    let length = d(s.length).max(0.3);
    let head_height = d(s.head_height).max(0.05);
    let across_flats = 0.5f64;
    let across_corners = across_flats / (PI / 6.0).cos();

    let hex: Vec<P2> = (0..6)
        .map(|i| {
            let a = (i as f64 * TAU) / 6.0 + PI / 6.0;
            [a.cos() * across_corners, a.sin() * across_corners]
        })
        .collect();
    extrude_contour(
        &mut surface,
        &Extrude { outline: &hex, holes: &[], z0: length - head_height, z1: length, chamfer: d(s.head_chamfer).min(head_height * 0.4).min(across_flats * 0.4), chamfer_depth: None, hole_chamfer: 0.0, hole_chamfer_depth: None, hint: 0.0 },
    );

    let shank_r = d(s.shank_radius).clamp(0.02, across_flats * 0.95);
    let washer = d(s.washer).max(0.0);
    let washer_r = (d(s.washer_radius) * 0.5).max(shank_r);
    let shank_top = length - head_height;
    let mut stations: Vec<Station> = Vec::new();
    let mut add = |r: f64, z: f64, hint: f64| stations.push(Station { r: r.max(0.0), z, hint });

    let taper = d(s.tip_taper).clamp(0.0, 0.5) * length;
    add(0.0, 0.0, 0.0);
    add(shank_r * 0.45, 0.0, 1.0);
    if taper > 1e-3 {
        add(shank_r, taper, 0.0);
    } else {
        add(shank_r, 0.0, 0.0);
    }
    let thread_from = d(s.thread_from).clamp(0.0, 0.9) * shank_top;
    let thread_to = thread_from.max(shank_top - washer * 1.2);
    let turns = d(s.thread_turns).round().max(0.0);
    let depth = d(s.thread_depth).clamp(0.0, shank_r * 0.6);
    let threaded = turns > 0.0 && depth > 1e-4 && thread_to - thread_from > 1e-3;
    if threaded {
        let steps = (d(s.thread_steps).round().max(3.0) * turns) as usize;
        for i in 0..=steps {
            add(shank_r, thread_from + ((thread_to - thread_from) * i as f64) / steps as f64, 0.0);
        }
    } else {
        add(shank_r, thread_to, 0.0);
    }
    if washer > 1e-4 {
        add(shank_r, shank_top - washer, 0.0);
        add(washer_r, shank_top - washer, 1.0);
        add(washer_r, shank_top, 1.0);
    } else {
        add(shank_r, shank_top, 0.0);
    }
    add(0.0, shank_top, 0.0);
    settle_stations(&mut stations);

    let pitch = if threaded { (thread_to - thread_from) / turns } else { 1.0 };
    // One helical groove: the radius dips as a triangle wave of height along the axis less the
    // turn round it.
    let thread = move |z: f64, theta: f64, r: f64| {
        if z < thread_from - 1e-6 || z > thread_to + 1e-6 || r < shank_r - 1e-6 {
            return r;
        }
        let phase = (z - thread_from) / pitch - theta / TAU;
        let f = phase - phase.floor();
        r - depth * (1.0 - (f * 2.0 - 1.0).abs())
    };
    revolve_profile(&mut surface, &stations, d(s.shank_segments), if threaded { Some(&thread) } else { None }, false, false, 0.0);
    finish_surface(&surface, d(s.crease_angle), s.axis)
}

pub fn create_anvil_geometry(s: &AnvilShape) -> HardGeometry {
    let mut surface = Surface::default();
    let height = d(s.height).max(0.15);
    let base_h = d(s.base_height).max(0.02) * height;
    let waist_h = d(s.waist_height).max(0.02) * height;
    let face_h = d(s.face_height).max(0.02) * height;
    let total = base_h + waist_h + face_h;
    let k = if total > 1e-4 { height / total } else { 1.0 };
    let z_base = base_h * k;
    let z_waist = z_base + waist_h * k;
    let z_top = z_waist + face_h * k;
    let (base_w, base_d) = (d(s.base_width), d(s.base_depth));
    let (waist_w, waist_d) = (d(s.waist_width), d(s.waist_depth));
    let (face_w, face_d) = (d(s.face_width), d(s.face_depth));

    // (z, half width, half depth) up the body.
    let keys: [P3; 7] = [
        [0.0, base_w * 0.5, base_d * 0.5],
        [z_base * 0.55, base_w * 0.5, base_d * 0.5],
        [z_base, waist_w * 0.62, waist_d * 0.62],
        [z_base + (z_waist - z_base) * 0.45, waist_w * 0.5, waist_d * 0.5],
        [z_waist, waist_w * 0.62, waist_d * 0.62],
        [z_waist + (z_top - z_waist) * 0.42, face_w * 0.5, face_d * 0.5],
        [z_top, face_w * 0.5, face_d * 0.5],
    ];
    let profile = smooth_profile(&keys, d(s.sections), d(s.fillet), d(s.fillet_passes));
    let sections: Vec<Vec<P3>> = profile
        .iter()
        .map(|station| {
            let half = station[1].min(station[2]);
            rounded_rect(station[1].max(1e-3), station[2].max(1e-3), d(s.corner).clamp(0.0, 0.9) * half, d(s.corner_steps), station[0])
        })
        .collect();
    // The face is the working surface: worn bright, with the section below it part-worn.
    let count = sections.len();
    let body_hints: Vec<f64> = (0..count).map(|i| if i + 1 == count { 1.0 } else if i + 2 == count { 0.45 } else { 0.0 }).collect();
    loft_sections(&mut surface, &sections, true, true, 0.0, Some(&body_hints));

    let reach = d(s.horn).max(0.0);
    if reach > 1e-3 {
        let root_x = face_w.max(0.05) * 0.5 - 1e-3;
        let root_r = (d(s.horn_radius).clamp(0.05, 1.0) * face_d * 0.5).max(1e-3);
        let centre_z = z_top - root_r.min(face_h * k * 0.9);
        let steps = d(s.horn_steps).round().max(3.0) as usize;
        let count = d(s.horn_sections).round().max(3.0) as usize;
        let mut horn_sections: Vec<Vec<P3>> = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let t = i as f64 / count as f64;
            let x = root_x + reach * t;
            let r = (root_r * (1.0 - t * t * (3.0 - 2.0 * t)) * (1.0 - t * 0.15) + root_r * 0.06 * (1.0 - t)).max(1e-3);
            let droop = d(s.horn_droop) * t * t;
            horn_sections.push(
                (0..steps)
                    .map(|j| {
                        let a = (j as f64 * TAU) / steps as f64;
                        [x, a.cos() * r, centre_z - droop + a.sin() * r]
                    })
                    .collect(),
            );
        }
        loft_sections(&mut surface, &horn_sections, false, true, 0.0, None);
    }
    finish_surface(&surface, d(s.crease_angle), s.axis)
}

/// Builds any kind (the reference's `hardSurfaceGeometry`).
pub fn hard_surface_geometry(shape: &HardShape) -> HardGeometry {
    match shape {
        HardShape::Gear(s) => create_gear_geometry(s),
        HardShape::Piston(s) => create_piston_geometry(s),
        HardShape::Sawblade(s) => create_sawblade_geometry(s),
        HardShape::Plate(s) => create_plate_geometry(s),
        HardShape::Bolt(s) => create_bolt_geometry(s),
        HardShape::Anvil(s) => create_anvil_geometry(s),
    }
}

/// Built bodies by slot, rebuilt only when a slot's measurements change: a spell asks every frame
/// and pays only when a setting moved.
pub struct ShapeCache {
    capacity: usize,
    slots: BTreeMap<usize, (HardShape, Arc<HardGeometry>)>,
    /// Whether the last `get` built its geometry anew.
    pub changed: bool,
}

impl ShapeCache {
    pub fn new(capacity: usize) -> Self {
        ShapeCache { capacity: capacity.max(1), slots: BTreeMap::new(), changed: false }
    }

    pub fn size(&self) -> usize {
        self.slots.len()
    }

    pub fn get(&mut self, slot: usize, shape: &HardShape) -> Arc<HardGeometry> {
        if let Some((kept, geometry)) = self.slots.get(&slot)
            && kept == shape
        {
            self.changed = false;
            return geometry.clone();
        }
        assert!(self.slots.contains_key(&slot) || self.slots.len() < self.capacity, "HardSurface: ShapeCache is full at {} slots: raise its capacity", self.capacity);
        self.changed = true;
        let geometry = Arc::new(hard_surface_geometry(shape));
        self.slots.insert(slot, (*shape, geometry.clone()));
        geometry
    }

    pub fn clear(&mut self) {
        self.slots.clear();
    }
}

// Triangles for a contour with holes (three.js's `ShapeUtils.triangulateShape`, which is Mapbox's
// earcut; its z-order index only speeds the same answer up, so it's left out): the holes are bridged into the outline, then ears are cut.

#[derive(Clone, Copy)]
struct Node {
    i: usize,
    x: f64,
    y: f64,
    prev: usize,
    next: usize,
    steiner: bool,
}

#[derive(Default)]
struct Earcut {
    nodes: Vec<Node>,
    triangles: Vec<[usize; 3]>,
}

fn ring_area(pts: &[P2], start: usize, end: usize) -> f64 {
    let mut sum = 0.0;
    let mut j = end - 1;
    for i in start..end {
        sum += (pts[j][0] - pts[i][0]) * (pts[i][1] + pts[j][1]);
        j = i;
    }
    sum
}

fn point_in_triangle(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, px: f64, py: f64) -> bool {
    (cx - px) * (ay - py) >= (ax - px) * (cy - py) && (ax - px) * (by - py) >= (bx - px) * (ay - py) && (bx - px) * (cy - py) >= (cx - px) * (by - py)
}

impl Earcut {
    fn insert_node(&mut self, i: usize, x: f64, y: f64, last: Option<usize>) -> usize {
        let p = self.nodes.len();
        self.nodes.push(Node { i, x, y, prev: p, next: p, steiner: false });
        if let Some(last) = last {
            let next = self.nodes[last].next;
            self.nodes[p].next = next;
            self.nodes[p].prev = last;
            self.nodes[next].prev = p;
            self.nodes[last].next = p;
        }
        p
    }

    fn remove_node(&mut self, p: usize) {
        let Node { prev, next, .. } = self.nodes[p];
        self.nodes[next].prev = prev;
        self.nodes[prev].next = next;
    }

    fn next(&self, p: usize) -> usize {
        self.nodes[p].next
    }

    fn prev(&self, p: usize) -> usize {
        self.nodes[p].prev
    }

    /// Twice the signed area of the corner p, q, r (negative when it turns left, y up).
    fn area(&self, p: usize, q: usize, r: usize) -> f64 {
        let (p, q, r) = (&self.nodes[p], &self.nodes[q], &self.nodes[r]);
        (q.y - p.y) * (r.x - q.x) - (q.x - p.x) * (r.y - q.y)
    }

    fn equals(&self, a: usize, b: usize) -> bool {
        self.nodes[a].x == self.nodes[b].x && self.nodes[a].y == self.nodes[b].y
    }

    /// A ring of the points `start..end`, in the winding asked for.
    fn linked_list(&mut self, pts: &[P2], start: usize, end: usize, clockwise: bool) -> Option<usize> {
        let mut last = None;
        if clockwise == (ring_area(pts, start, end) > 0.0) {
            for i in start..end {
                last = Some(self.insert_node(i, pts[i][0], pts[i][1], last));
            }
        } else {
            for i in (start..end).rev() {
                last = Some(self.insert_node(i, pts[i][0], pts[i][1], last));
            }
        }
        if let Some(l) = last
            && self.equals(l, self.next(l))
        {
            self.remove_node(l);
            last = Some(self.next(l));
        }
        last
    }

    /// Drops points that repeat or lie on a straight run.
    fn filter_points(&mut self, start: usize, end: Option<usize>) -> usize {
        let mut end = end.unwrap_or(start);
        let mut p = start;
        loop {
            let mut again = false;
            if !self.nodes[p].steiner && (self.equals(p, self.next(p)) || self.area(self.prev(p), p, self.next(p)) == 0.0) {
                self.remove_node(p);
                end = self.prev(p);
                p = end;
                if p == self.next(p) {
                    break;
                }
                again = true;
            } else {
                p = self.next(p);
            }
            if !again && p == end {
                break;
            }
        }
        end
    }

    fn earcut_linked(&mut self, ear: usize, pass: u8) {
        let mut ear = ear;
        let mut stop = ear;
        while self.prev(ear) != self.next(ear) {
            let (prev, next) = (self.prev(ear), self.next(ear));
            if self.is_ear(ear) {
                self.triangles.push([self.nodes[prev].i, self.nodes[ear].i, self.nodes[next].i]);
                self.remove_node(ear);
                ear = self.next(next);
                stop = self.next(next);
                continue;
            }
            ear = next;
            if ear == stop {
                // No ear left: tidy the ring, then cut across local crossings, then split it.
                match pass {
                    0 => {
                        let e = self.filter_points(ear, None);
                        self.earcut_linked(e, 1);
                    }
                    1 => {
                        let e = self.filter_points(ear, None);
                        let e = self.cure_local_intersections(e);
                        self.earcut_linked(e, 2);
                    }
                    _ => self.split_earcut(ear),
                }
                break;
            }
        }
    }

    fn is_ear(&self, ear: usize) -> bool {
        let (a, b, c) = (self.prev(ear), ear, self.next(ear));
        if self.area(a, b, c) >= 0.0 {
            return false;
        }
        let (na, nb, nc) = (self.nodes[a], self.nodes[b], self.nodes[c]);
        let (x0, x1) = (na.x.min(nb.x).min(nc.x), na.x.max(nb.x).max(nc.x));
        let (y0, y1) = (na.y.min(nb.y).min(nc.y), na.y.max(nb.y).max(nc.y));
        let mut p = self.next(c);
        while p != a {
            let n = self.nodes[p];
            if n.x >= x0 && n.x <= x1 && n.y >= y0 && n.y <= y1 && !(na.x == n.x && na.y == n.y) && point_in_triangle(na.x, na.y, nb.x, nb.y, nc.x, nc.y, n.x, n.y) && self.area(self.prev(p), p, self.next(p)) >= 0.0 {
                return false;
            }
            p = self.next(p);
        }
        true
    }

    fn cure_local_intersections(&mut self, start: usize) -> usize {
        let mut start = start;
        let mut p = start;
        loop {
            let a = self.prev(p);
            let b = self.next(self.next(p));
            if !self.equals(a, b) && self.intersects(a, p, self.next(p), b) && self.locally_inside(a, b) && self.locally_inside(b, a) {
                self.triangles.push([self.nodes[a].i, self.nodes[p].i, self.nodes[b].i]);
                let pn = self.next(p);
                self.remove_node(p);
                self.remove_node(pn);
                p = b;
                start = b;
            }
            p = self.next(p);
            if p == start {
                break;
            }
        }
        self.filter_points(p, None)
    }

    fn split_earcut(&mut self, start: usize) {
        let mut a = start;
        loop {
            let mut b = self.next(self.next(a));
            while b != self.prev(a) {
                if self.nodes[a].i != self.nodes[b].i && self.is_valid_diagonal(a, b) {
                    let c = self.split_polygon(a, b);
                    let a2 = self.filter_points(a, Some(self.next(a)));
                    let c2 = self.filter_points(c, Some(self.next(c)));
                    self.earcut_linked(a2, 0);
                    self.earcut_linked(c2, 0);
                    return;
                }
                b = self.next(b);
            }
            a = self.next(a);
            if a == start {
                break;
            }
        }
    }

    fn eliminate_holes(&mut self, pts: &[P2], holes: &[(usize, usize)], outer: usize) -> usize {
        let mut queue: Vec<usize> = Vec::new();
        for (start, end) in holes {
            if let Some(list) = self.linked_list(pts, *start, *end, false) {
                if list == self.next(list) {
                    self.nodes[list].steiner = true;
                }
                queue.push(self.leftmost(list));
            }
        }
        // Left to right, then bottom to top, then by the slope they leave at.
        queue.sort_by(|a, b| {
            let (na, nb) = (self.nodes[*a], self.nodes[*b]);
            let mut result = na.x - nb.x;
            if result == 0.0 {
                result = na.y - nb.y;
                if result == 0.0 {
                    let (an, bn) = (self.nodes[na.next], self.nodes[nb.next]);
                    result = (an.y - na.y) / (an.x - na.x) - (bn.y - nb.y) / (bn.x - nb.x);
                }
            }
            result.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut outer = outer;
        for hole in queue {
            outer = self.eliminate_hole(hole, outer);
        }
        outer
    }

    fn eliminate_hole(&mut self, hole: usize, outer: usize) -> usize {
        let Some(bridge) = self.find_hole_bridge(hole, outer) else { return outer };
        let bridge_reverse = self.split_polygon(bridge, hole);
        self.filter_points(bridge_reverse, Some(self.next(bridge_reverse)));
        self.filter_points(bridge, Some(self.next(bridge)))
    }

    /// The outline's point a hole's leftmost point can be joined to without crossing anything.
    fn find_hole_bridge(&self, hole: usize, outer: usize) -> Option<usize> {
        let (hx, hy) = (self.nodes[hole].x, self.nodes[hole].y);
        let mut qx = f64::NEG_INFINITY;
        let mut m: Option<usize> = None;
        let mut p = outer;
        if self.equals(hole, p) {
            return Some(p);
        }
        loop {
            let (n, nn) = (self.nodes[p], self.nodes[self.next(p)]);
            if self.equals(hole, self.next(p)) {
                return Some(self.next(p));
            } else if hy <= n.y && hy >= nn.y && nn.y != n.y {
                let x = n.x + ((hy - n.y) * (nn.x - n.x)) / (nn.y - n.y);
                if x <= hx && x > qx {
                    qx = x;
                    m = Some(if n.x < nn.x { p } else { self.next(p) });
                    if x == hx {
                        return m;
                    }
                }
            }
            p = self.next(p);
            if p == outer {
                break;
            }
        }
        let mut m = m?;
        let stop = m;
        let (mx, my) = (self.nodes[m].x, self.nodes[m].y);
        let mut tan_min = f64::INFINITY;
        p = m;
        loop {
            let n = self.nodes[p];
            if hx >= n.x && n.x >= mx && hx != n.x && point_in_triangle(if hy < my { hx } else { qx }, hy, mx, my, if hy < my { qx } else { hx }, hy, n.x, n.y) {
                let tan = (hy - n.y).abs() / (hx - n.x);
                if self.locally_inside(p, hole) && (tan < tan_min || (tan == tan_min && (n.x > self.nodes[m].x || (n.x == self.nodes[m].x && self.sector_contains_sector(m, p))))) {
                    m = p;
                    tan_min = tan;
                }
            }
            p = self.next(p);
            if p == stop {
                break;
            }
        }
        Some(m)
    }

    fn sector_contains_sector(&self, m: usize, p: usize) -> bool {
        self.area(self.prev(m), m, self.prev(p)) < 0.0 && self.area(self.next(p), m, self.next(m)) < 0.0
    }

    fn leftmost(&self, start: usize) -> usize {
        let mut p = start;
        let mut leftmost = start;
        loop {
            let (n, l) = (self.nodes[p], self.nodes[leftmost]);
            if n.x < l.x || (n.x == l.x && n.y < l.y) {
                leftmost = p;
            }
            p = self.next(p);
            if p == start {
                break;
            }
        }
        leftmost
    }

    fn is_valid_diagonal(&self, a: usize, b: usize) -> bool {
        self.nodes[self.next(a)].i != self.nodes[b].i
            && self.nodes[self.prev(a)].i != self.nodes[b].i
            && !self.intersects_polygon(a, b)
            && ((self.locally_inside(a, b) && self.locally_inside(b, a) && self.middle_inside(a, b) && (self.area(self.prev(a), a, self.prev(b)) != 0.0 || self.area(a, self.prev(b), b) != 0.0))
                || (self.equals(a, b) && self.area(self.prev(a), a, self.next(a)) > 0.0 && self.area(self.prev(b), b, self.next(b)) > 0.0))
    }

    fn on_segment(&self, p: usize, q: usize, r: usize) -> bool {
        let (p, q, r) = (self.nodes[p], self.nodes[q], self.nodes[r]);
        q.x <= p.x.max(r.x) && q.x >= p.x.min(r.x) && q.y <= p.y.max(r.y) && q.y >= p.y.min(r.y)
    }

    fn intersects(&self, p1: usize, q1: usize, p2: usize, q2: usize) -> bool {
        let sign = |v: f64| if v > 0.0 { 1 } else if v < 0.0 { -1 } else { 0 };
        let o1 = sign(self.area(p1, q1, p2));
        let o2 = sign(self.area(p1, q1, q2));
        let o3 = sign(self.area(p2, q2, p1));
        let o4 = sign(self.area(p2, q2, q1));
        (o1 != o2 && o3 != o4) || (o1 == 0 && self.on_segment(p1, p2, q1)) || (o2 == 0 && self.on_segment(p1, q2, q1)) || (o3 == 0 && self.on_segment(p2, p1, q2)) || (o4 == 0 && self.on_segment(p2, q1, q2))
    }

    fn intersects_polygon(&self, a: usize, b: usize) -> bool {
        let mut p = a;
        loop {
            let pn = self.next(p);
            let (ia, ib) = (self.nodes[a].i, self.nodes[b].i);
            if self.nodes[p].i != ia && self.nodes[pn].i != ia && self.nodes[p].i != ib && self.nodes[pn].i != ib && self.intersects(p, pn, a, b) {
                return true;
            }
            p = pn;
            if p == a {
                break;
            }
        }
        false
    }

    fn locally_inside(&self, a: usize, b: usize) -> bool {
        if self.area(self.prev(a), a, self.next(a)) < 0.0 {
            self.area(a, b, self.next(a)) >= 0.0 && self.area(a, self.prev(a), b) >= 0.0
        } else {
            self.area(a, b, self.prev(a)) < 0.0 || self.area(a, self.next(a), b) < 0.0
        }
    }

    fn middle_inside(&self, a: usize, b: usize) -> bool {
        let mut p = a;
        let mut inside = false;
        let px = (self.nodes[a].x + self.nodes[b].x) / 2.0;
        let py = (self.nodes[a].y + self.nodes[b].y) / 2.0;
        loop {
            let (n, nn) = (self.nodes[p], self.nodes[self.next(p)]);
            if ((n.y > py) != (nn.y > py)) && nn.y != n.y && (px < ((nn.x - n.x) * (py - n.y)) / (nn.y - n.y) + n.x) {
                inside = !inside;
            }
            p = self.next(p);
            if p == a {
                break;
            }
        }
        inside
    }

    /// Joins a and b with a bridge, making one ring of two (or two of one); returns b's twin.
    fn split_polygon(&mut self, a: usize, b: usize) -> usize {
        let (na, nb) = (self.nodes[a], self.nodes[b]);
        let a2 = self.nodes.len();
        self.nodes.push(Node { i: na.i, x: na.x, y: na.y, prev: a2, next: a2, steiner: false });
        let b2 = self.nodes.len();
        self.nodes.push(Node { i: nb.i, x: nb.x, y: nb.y, prev: b2, next: b2, steiner: false });
        let an = na.next;
        let bp = nb.prev;
        self.nodes[a].next = b;
        self.nodes[b].prev = a;
        self.nodes[a2].next = an;
        self.nodes[an].prev = a2;
        self.nodes[b2].next = a2;
        self.nodes[a2].prev = b2;
        self.nodes[bp].next = b2;
        self.nodes[b2].prev = bp;
        b2
    }
}

/// Triangles filling `outline` less `holes`: each is three indices into the outline's points
/// followed by every hole's, wound anticlockwise (y up) whichever way the contours run.
fn triangulate_shape(outline: &[P2], holes: &[&[P2]]) -> Vec<[usize; 3]> {
    let mut pts: Vec<P2> = outline.to_vec();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for hole in holes {
        ranges.push((pts.len(), pts.len() + hole.len()));
        pts.extend_from_slice(hole);
    }
    let mut cut = Earcut::default();
    if outline.is_empty() {
        return cut.triangles;
    }
    let Some(mut outer) = cut.linked_list(&pts, 0, outline.len(), true) else { return cut.triangles };
    if cut.next(outer) == cut.prev(outer) {
        return cut.triangles;
    }
    if !ranges.is_empty() {
        outer = cut.eliminate_holes(&pts, &ranges, outer);
    }
    cut.earcut_linked(outer, 0);
    cut.triangles
}

/// What a [`GearTrain`] is solved from (the reference's `gearTrainParams()`).
#[derive(Clone, Debug)]
pub struct GearTrainParams {
    /// Where the first gear's hub is.
    pub origin: Option<Vec3>,
    /// The plane the train lies in: bearings are measured from `direction` towards `side`.
    pub direction: Option<Vec3>,
    pub side: Option<Vec3>,
    /// The tooth size every gear shares, in metres (pitch diameter over teeth).
    pub module: f32,
    pub addendum: f32,
    /// The tooth counts gears are dealt from (empty: 10, 14, 18).
    pub teeth: Vec<f32>,
    /// The first gear's turning, in radians a second.
    pub spin: f32,
    pub time: f32,
    /// The first gear's starting angle, in turns.
    pub phase: f32,
    /// How far each next gear's bearing may swing from the last, in turns, and a steady bend.
    pub bearing_spread: f32,
    pub bearing_bias: f32,
    pub lift: f32,
    pub reverse: bool,
}

impl Default for GearTrainParams {
    fn default() -> Self {
        GearTrainParams { origin: None, direction: None, side: None, module: 0.16, addendum: 1.0, teeth: Vec::new(), spin: 1.6, time: 0.0, phase: 0.0, bearing_spread: 0.13, bearing_bias: 0.0, lift: 0.02, reverse: false }
    }
}

pub fn gear_train_params() -> GearTrainParams {
    GearTrainParams::default()
}

const DEFAULT_TEETH: [f32; 3] = [10.0, 14.0, 18.0];

/// A chain of spur gears that really mesh: each next gear sits at the sum of the two pitch radii
/// along its bearing, turns the other way at the ratio of the tooth counts, and is phased so a
/// tooth meets a gap on the line between the hubs. `plant` keeps dice only; `solve` works every
/// number out again from its params, so a planted train follows its settings.
pub struct GearTrain {
    capacity: usize,
    /// Each gear's dice: which tooth count it's dealt, and its bearing's swing (-1..1).
    nodes: Vec<(f64, f64)>,
    count: usize,
    teeth: Vec<i32>,
    pitch: Vec<f64>,
    tip: Vec<f64>,
    angle: Vec<f64>,
    rate: Vec<f64>,
    u: Vec<f64>,
    v: Vec<f64>,
    bearing: Vec<f64>,
    handed: f64,
    lift: f64,
}

impl GearTrain {
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        let zeros = vec![0.0f64; capacity];
        GearTrain {
            capacity,
            nodes: vec![(0.0, 0.0); capacity],
            count: 0,
            teeth: vec![0; capacity],
            pitch: zeros.clone(),
            tip: zeros.clone(),
            angle: zeros.clone(),
            rate: zeros.clone(),
            u: zeros.clone(),
            v: zeros.clone(),
            bearing: zeros,
            handed: -1.0,
            lift: 0.0,
        }
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// Deals `count` gears their dice from `seed`.
    pub fn plant(&mut self, count: f32, seed: f64) -> usize {
        self.count = (count.round().max(0.0) as usize).min(self.capacity);
        for i in 0..self.count {
            self.nodes[i] = (hash11(seed * 7.13 + i as f64 * 3.77), hash11(seed * 2.91 + i as f64 * 9.41) * 2.0 - 1.0);
        }
        self.count
    }

    pub fn clear(&mut self) {
        self.count = 0;
    }

    pub fn solve(&mut self, p: &GearTrainParams) {
        let teeth_list: &[f32] = if p.teeth.is_empty() { &DEFAULT_TEETH } else { &p.teeth };
        let module = (p.module as f64).max(1e-4);
        let addendum = p.addendum as f64;
        let spread = p.bearing_spread as f64 * TAU;
        let bias = p.bearing_bias as f64 * TAU;
        let spin = p.spin as f64 * if p.reverse { -1.0 } else { 1.0 };
        let time = p.time as f64;
        self.lift = p.lift as f64;
        // Which way a turn about the plane's normal runs in the world.
        self.handed = match (p.direction, p.side) {
            (Some(d), Some(s)) => {
                let h = d.z * s.x - d.x * s.z;
                if h > 0.0 {
                    1.0
                } else {
                    -1.0
                }
            }
            _ => -1.0,
        };

        let mut bearing = 0.0;
        for i in 0..self.count {
            let (teeth_roll, bearing_roll) = self.nodes[i];
            let pick = ((teeth_roll * teeth_list.len() as f64).floor() as usize).min(teeth_list.len() - 1);
            let teeth = (teeth_list[pick] as f64).round().max(4.0);
            self.teeth[i] = teeth as i32;
            self.pitch[i] = (module * teeth) / 2.0;
            self.tip[i] = self.pitch[i] + addendum * module;
            if i == 0 {
                self.u[0] = 0.0;
                self.v[0] = 0.0;
                self.bearing[0] = 0.0;
                self.angle[0] = p.phase as f64 * TAU + spin * time;
                self.rate[0] = spin;
                continue;
            }
            bearing += bias + bearing_roll * spread;
            self.bearing[i] = bearing;
            let distance = self.pitch[i - 1] + self.pitch[i];
            self.u[i] = self.u[i - 1] + bearing.cos() * distance;
            self.v[i] = self.v[i - 1] + bearing.sin() * distance;
            // Rolling without slip at the pitch point, then half a tooth on so a tooth faces the
            // driver's gap.
            let ratio = self.teeth[i - 1] as f64 / teeth;
            self.angle[i] = bearing + PI + ratio * (bearing - self.angle[i - 1]) - PI / teeth;
            self.rate[i] = -ratio * self.rate[i - 1];
        }
    }

    pub fn teeth_of(&self, i: usize) -> i32 {
        self.teeth[i]
    }

    pub fn pitch_radius_of(&self, i: usize) -> f32 {
        self.pitch[i] as f32
    }

    pub fn tip_radius_of(&self, i: usize) -> f32 {
        self.tip[i] as f32
    }

    /// The scale that makes a unit gear this one: from its geometry's pitch fraction
    /// ([`gear_pitch_fraction`]) so the pitch circles touch, or from the tip radius without one.
    pub fn scale_of(&self, i: usize, pitch_fraction: f32) -> f32 {
        if pitch_fraction > 1e-6 {
            return ((self.pitch[i] * 2.0) / pitch_fraction as f64) as f32;
        }
        (self.tip[i] * 2.0) as f32
    }

    /// Its angle in the train's plane, in radians.
    pub fn angle_of(&self, i: usize) -> f32 {
        self.angle[i] as f32
    }

    /// Its turning, in radians a second (signed: neighbours turn opposite ways).
    pub fn rate_of(&self, i: usize) -> f32 {
        self.rate[i] as f32
    }

    /// Its angle as a turn about the world's up.
    pub fn yaw_of(&self, i: usize) -> f32 {
        (self.handed * self.angle[i]) as f32
    }

    pub fn position_of(&self, i: usize, p: &GearTrainParams) -> Vec3 {
        let mut out = p.origin.unwrap_or(Vec3::ZERO);
        if let Some(d) = p.direction {
            out += d * self.u[i] as f32;
        }
        if let Some(s) = p.side {
            out += s * self.v[i] as f32;
        }
        out.y += self.lift as f32;
        out
    }

    /// Where gear `i` meets the one before it: the pitch point on the line between their hubs.
    pub fn contact_of(&self, i: usize, p: &GearTrainParams) -> Vec3 {
        if i == 0 {
            return self.position_of(0, p);
        }
        let (a, b) = (self.pitch[i - 1], self.pitch[i]);
        let t = if a + b > 1e-9 { a / (a + b) } else { 0.5 };
        self.position_of(i - 1, p).lerp(self.position_of(i, p), t as f32)
    }
}

/// Which way the tool marks run over a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BrushMode {
    /// Along the brush axis (rolled or drawn stock).
    Linear,
    /// Round the axis (turned on a lathe).
    #[default]
    Circumferential,
    /// Out from the axis (a faced disc).
    Radial,
}

impl BrushMode {
    /// From a setting's number (0, 1 or 2).
    pub fn from_index(v: f32) -> Self {
        match v.clamp(0.0, 2.0).round() as i32 {
            0 => BrushMode::Linear,
            1 => BrushMode::Circumferential,
            _ => BrushMode::Radial,
        }
    }
}

pub const BRUSH_MODE_NAMES: [&str; 3] = ["LINEAR", "CIRCUMFERENTIAL", "RADIAL"];

/// The metal's look (the reference's `hardSurfaceParams()`): colours are linear RGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HardSurfaceParams {
    pub color_metal: Vec3,
    /// In the pits.
    pub color_deep: Vec3,
    /// Mill scale.
    pub color_scale: Vec3,
    /// Worn edges.
    pub color_polish: Vec3,
    /// The stretched highlight.
    pub color_spec: Vec3,
    pub roughness: f32,
    pub metalness: f32,
    /// (Kept from the reference; the scene's own reflections aren't scaled by it here.)
    pub env_intensity: f32,
    pub brush: BrushMode,
    pub brush_axis_x: f32,
    pub brush_axis_y: f32,
    pub brush_axis_z: f32,
    pub anisotropy: f32,
    pub specular: f32,
    pub grain: f32,
    pub grain_scale: f32,
    pub grain_stretch: f32,
    pub scale: f32,
    pub scale_scale: f32,
    pub scale_sharp: f32,
    pub pit: f32,
    pub pit_scale: f32,
    pub wear: f32,
    pub wear_grain: f32,
    /// 0 cold to 1 at `heat_hot` kelvin (each body's own heat is added to it).
    pub heat: f32,
    pub heat_cold: f32,
    pub heat_hot: f32,
    pub heat_ref: f32,
    pub heat_exponent: f32,
    pub heat_glow: f32,
    pub heat_tint: f32,
    pub heat_edge: f32,
    pub glow: f32,
    pub shader_intensity: f32,
    pub noise_frequency: f32,
}

impl Default for HardSurfaceParams {
    fn default() -> Self {
        let color = |text: &str| hex(text).unwrap_or(Vec3::ONE);
        HardSurfaceParams {
            color_metal: color("#9aa1a9"),
            color_deep: color("#3d4248"),
            color_scale: color("#2b2723"),
            color_polish: color("#e6edf5"),
            color_spec: color("#fff3e2"),
            roughness: 0.36,
            metalness: 0.94,
            env_intensity: 1.0,
            brush: BrushMode::Circumferential,
            brush_axis_x: 0.0,
            brush_axis_y: 1.0,
            brush_axis_z: 0.0,
            anisotropy: 0.78,
            specular: 1.5,
            grain: 0.55,
            grain_scale: 90.0,
            grain_stretch: 24.0,
            scale: 0.3,
            scale_scale: 6.5,
            scale_sharp: 0.55,
            pit: 0.35,
            pit_scale: 55.0,
            wear: 0.6,
            wear_grain: 0.4,
            heat: 0.0,
            heat_cold: 300.0,
            heat_hot: 2000.0,
            heat_ref: 1250.0,
            heat_exponent: 4.0,
            heat_glow: 2.4,
            heat_tint: 0.8,
            heat_edge: 0.22,
            glow: 1.0,
            shader_intensity: 1.0,
            noise_frequency: 1.0,
        }
    }
}

pub fn hard_surface_params() -> HardSurfaceParams {
    HardSurfaceParams::default()
}

/// The colour of a black body at `kelvin` (linear RGB, its brightest channel 1): the same curve
/// the metal's shader glows with, for sparks and lights that should match it.
pub fn blackbody_color(kelvin: f32) -> Vec3 {
    let t = (kelvin as f64).clamp(700.0, 25000.0);
    let i1 = 1.0 / t;
    let i2 = i1 * i1;
    let i3 = i2 * i1;
    let x = if t < 1667.0 {
        let u = 1000.0 * i1;
        0.32933 + 0.495206 * u - 0.171736 * u * u
    } else if t < 4000.0 {
        -0.2661239e9 * i3 - 0.2343589e6 * i2 + 0.8776956e3 * i1 + 0.17991
    } else {
        -3.0258469e9 * i3 + 2.1070379e6 * i2 + 0.2226347e3 * i1 + 0.24039
    };
    let x2 = x * x;
    let x3 = x2 * x;
    let y = if t < 2222.0 {
        -1.1063814 * x3 - 1.3481102 * x2 + 2.18555832 * x - 0.20219683
    } else if t < 4000.0 {
        -0.9549476 * x3 - 1.37418593 * x2 + 2.09137015 * x - 0.16748867
    } else {
        3.081758 * x3 - 5.8733867 * x2 + 3.75112997 * x - 0.37001483
    };
    let y = y.max(1e-3);
    let big_x = x / y;
    let big_z = (1.0 - x - y) / y;
    let r = (3.2404542 * big_x - 1.5371385 - 0.4985314 * big_z).max(0.0);
    let g = (-0.969266 * big_x + 1.8760108 + 0.041556 * big_z).max(0.0);
    let b = (0.0556434 * big_x - 0.2040259 + 1.0572252 * big_z).max(0.0);
    let peak = r.max(g).max(b).max(1e-4);
    Vec3::new((r / peak) as f32, (g / peak) as f32, (b / peak) as f32)
}

/// A heat of 0..1 as kelvin between a look's `heat_cold` and `heat_hot`.
pub fn heat_to_kelvin(heat: f32, heat_cold: f32, heat_hot: f32) -> f32 {
    heat_cold + (heat_hot - heat_cold) * heat.clamp(0.0, 1.0)
}

fx_uniforms! {
    /// The shader's numbers (`hard_surface.wesl`).
    pub struct HardU {
        color_metal: Vec3,
        color_deep: Vec3,
        color_scale: Vec3,
        color_polish: Vec3,
        color_spec: Vec3,
        brush_axis: Vec3,
        brush_mode: f32,
        aniso: f32,
        specular: f32,
        grain: f32,
        grain_scale: f32,
        grain_stretch: f32,
        scale: f32,
        scale_scale: f32,
        scale_sharp: f32,
        pit: f32,
        pit_scale: f32,
        wear: f32,
        wear_grain: f32,
        heat: f32,
        heat_cold: f32,
        heat_hot: f32,
        heat_ref: f32,
        heat_exponent: f32,
        heat_glow: f32,
        heat_tint: f32,
        heat_edge: f32,
        roughness: f32,
        metalness: f32,
        flat: f32,
    }
}

/// The metal's surface as shapes are given it (the reference's patched material). One can dress
/// any number of [`HardMesh`]es.
#[derive(Clone, Copy, Debug)]
pub struct HardSurfaceMaterial {
    pub u: HardU,
    /// (Kept from the reference; nothing reads it here.)
    pub env_intensity: f32,
}

impl HardSurfaceMaterial {
    /// `flat_shading`: every triangle lit by its own face instead of the creased normals.
    pub fn new(flat_shading: bool) -> Self {
        let mut material = HardSurfaceMaterial { u: HardU { flat: if flat_shading { 1.0 } else { 0.0 }, ..default() }, env_intensity: 1.0 };
        material.sync(&HardSurfaceParams::default());
        material
    }

    /// Takes a look (the reference's `syncHardSurfaceMaterial`).
    pub fn sync(&mut self, p: &HardSurfaceParams) -> &mut Self {
        let u = &mut self.u;
        u.color_metal = p.color_metal;
        u.color_deep = p.color_deep;
        u.color_scale = p.color_scale;
        u.color_polish = p.color_polish;
        u.color_spec = p.color_spec;
        u.brush_mode = p.brush as u8 as f32;
        u.brush_axis = Vec3::new(p.brush_axis_x, p.brush_axis_y, p.brush_axis_z);
        u.aniso = p.anisotropy.clamp(0.0, 1.0);
        u.specular = p.specular * p.shader_intensity;
        u.grain = p.grain * p.shader_intensity;
        u.grain_scale = p.grain_scale * p.noise_frequency;
        u.grain_stretch = p.grain_stretch.max(1.0);
        u.scale = p.scale.clamp(0.0, 1.0);
        u.scale_scale = p.scale_scale * p.noise_frequency;
        u.scale_sharp = p.scale_sharp.clamp(0.0, 1.0);
        u.pit = p.pit.clamp(0.0, 1.0);
        u.pit_scale = p.pit_scale * p.noise_frequency;
        u.wear = p.wear.clamp(0.0, 1.0);
        u.wear_grain = p.wear_grain.clamp(0.0, 1.0);
        u.heat = p.heat.clamp(0.0, 1.0);
        u.heat_cold = p.heat_cold.max(1.0);
        u.heat_hot = p.heat_hot.max(u.heat_cold + 1.0);
        u.heat_ref = p.heat_ref.max(1.0);
        u.heat_exponent = p.heat_exponent.max(0.1);
        u.heat_glow = p.heat_glow * p.glow;
        u.heat_tint = p.heat_tint.clamp(0.0, 1.0);
        u.heat_edge = p.heat_edge.clamp(0.0, 1.0);
        u.roughness = p.roughness.clamp(0.02, 1.0);
        u.metalness = p.metalness.clamp(0.0, 1.0);
        self.env_intensity = p.env_intensity;
        self
    }

    /// Gives a shape made with [`hard_surface_shape`] this look.
    pub fn set(&self, shape: &mut FxShape) {
        self.u.set(shape);
    }
}

pub fn create_hard_surface_material(flat_shading: bool) -> HardSurfaceMaterial {
    HardSurfaceMaterial::new(flat_shading)
}

pub fn sync_hard_surface_material(material: &mut HardSurfaceMaterial, p: &HardSurfaceParams) {
    material.sync(p);
}

/// The mesh a hard-surface shape is drawn from: `bodies` is each body's geometry, where it is and
/// its own heat. Positions are placed here; the shader gets each vertex's place on the unit body
/// (`ATTRIBUTE_FX[0]`), its world normal (`ATTRIBUTE_FX[1]`), and its edge wear and heat (uv).
fn merged_mesh(bodies: &[(&HardGeometry, Affine3A, f32)]) -> Mesh {
    let total: usize = bodies.iter().map(|b| b.0.positions.len()).sum();
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(total);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(total);
    let mut unit: Vec<[f32; 4]> = Vec::with_capacity(total);
    let mut normals: Vec<[f32; 4]> = Vec::with_capacity(total);
    let mut indices: Vec<u32> = Vec::with_capacity(bodies.iter().map(|b| b.0.indices.len()).sum());
    for (geometry, matrix, heat) in bodies {
        let base = positions.len() as u32;
        // Normals turn with the inverse transpose, so a stretched body is still lit right.
        let turn = if matrix.matrix3.determinant().abs() > 1e-12 { matrix.matrix3.inverse().transpose() } else { Mat3A::IDENTITY };
        for ((p, n), edge) in geometry.positions.iter().zip(&geometry.normals).zip(&geometry.edges) {
            let world = matrix.transform_point3(Vec3::from_array(*p));
            let normal = (turn * Vec3::from_array(*n)).normalize_or_zero();
            positions.push(world.to_array());
            uvs.push([*edge, *heat]);
            unit.push([p[0], p[1], p[2], 0.0]);
            normals.push([normal.x, normal.y, normal.z, 0.0]);
        }
        indices.extend(geometry.indices.iter().map(|i| i + base));
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    // (The shadow pass offsets along these.)
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals.iter().map(|n| [n[0], n[1], n[2]]).collect::<Vec<_>>());
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(ATTRIBUTE_FX[0], unit);
    mesh.insert_attribute(ATTRIBUTE_FX[1], normals);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// A shape drawn with the hard surface (solid, lit, single sided), for a system that places the
/// bodies itself. Its mesh's vertices carry: `position` in cast space, `uv.x` the edge wear and
/// `uv.y` the body's own heat, `ATTRIBUTE_FX[0].xyz` the vertex on the unit body and
/// `ATTRIBUTE_FX[1].xyz` its world normal. Give it its numbers with [`HardSurfaceMaterial::set`].
pub fn hard_surface_shape(label: impl Into<String>, mesh: Mesh, cast_shadow: bool) -> ShapeDesc {
    let mut desc = shape_desc::<HardU>(label, mesh, "vfx/hard_surface.wesl", include_str!("hard_surface.wesl"), FxBlend::Opaque, true);
    desc.double_sided = false;
    desc.shadows = cast_shadow;
    desc
}

#[derive(Clone, Debug)]
pub struct HardMeshOptions {
    pub name: String,
    /// The most bodies it draws (the reference's `InstancedMesh` count; 1 for a `Mesh`).
    pub capacity: usize,
    /// Fixed when it's made.
    pub cast_shadow: bool,
}

impl Default for HardMeshOptions {
    fn default() -> Self {
        HardMeshOptions { name: "HardSurface".into(), capacity: 1, cast_shadow: true }
    }
}

/// One geometry drawn at up to `capacity` places with a [`HardSurfaceMaterial`] (the reference's
/// `Mesh` / `InstancedMesh`). Set the geometry, `count`, each body's matrix and heat, then
/// `update` once a frame.
pub struct HardMesh {
    shape: ShapeId,
    capacity: usize,
    geometry: Option<Arc<HardGeometry>>,
    /// How many of its places are drawn.
    pub count: usize,
    pub visible: bool,
    matrices: Vec<Affine3A>,
    heat: Vec<f32>,
    dirty: bool,
    drawn: usize,
}

impl HardMesh {
    pub fn new(fx: &mut Fx, options: HardMeshOptions) -> Self {
        let capacity = options.capacity.max(1);
        // (A stand-in until the first `update`: one empty triangle.)
        let stand_in = HardGeometry { positions: vec![[0.0; 3]; 3], normals: vec![[0.0, 1.0, 0.0]; 3], edges: vec![0.0; 3], indices: vec![0, 1, 2] };
        let shape = fx.shapes.add(hard_surface_shape(options.name, merged_mesh(&[(&stand_in, Affine3A::IDENTITY, 0.0)]), options.cast_shadow));
        fx.shapes.get_mut(shape).visible = false;
        HardMesh { shape, capacity, geometry: None, count: 0, visible: true, matrices: vec![Affine3A::IDENTITY; capacity], heat: vec![0.0; capacity], dirty: true, drawn: 0 }
    }

    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn geometry(&self) -> Option<&Arc<HardGeometry>> {
        self.geometry.as_ref()
    }

    pub fn set_geometry(&mut self, geometry: &Arc<HardGeometry>) {
        if self.geometry.as_ref().is_some_and(|g| Arc::ptr_eq(g, geometry)) {
            return;
        }
        self.geometry = Some(geometry.clone());
        self.dirty = true;
    }

    /// Where body `i` is (the reference's `setMatrixAt`): the unit body's own space to cast space.
    pub fn set_matrix_at(&mut self, i: usize, transform: Transform) {
        self.set_affine_at(i, transform.compute_affine());
    }

    pub fn set_affine_at(&mut self, i: usize, matrix: Affine3A) {
        if i < self.capacity && self.matrices[i] != matrix {
            self.matrices[i] = matrix;
            self.dirty = true;
        }
    }

    /// Body `i`'s own heat, added to the material's (the reference's per-instance `aHeat`).
    pub fn set_heat_at(&mut self, i: usize, heat: f32) {
        if i < self.capacity && self.heat[i] != heat {
            self.heat[i] = heat;
            self.dirty = true;
        }
    }

    /// One body at `transform` (the reference's plain `Mesh` with a position, rotation and scale).
    pub fn set_transform(&mut self, transform: Transform) {
        self.count = 1;
        self.set_matrix_at(0, transform);
    }

    /// Draws what was set, with `material`'s look.
    pub fn update(&mut self, fx: &mut Fx, material: &HardSurfaceMaterial) {
        let count = self.count.min(self.capacity);
        let shape = fx.shapes.get_mut(self.shape);
        let Some(geometry) = self.geometry.as_ref().filter(|_| self.visible && count > 0) else {
            shape.visible = false;
            return;
        };
        shape.visible = true;
        material.set(shape);
        if !self.dirty && self.drawn == count {
            return;
        }
        let bodies: Vec<(&HardGeometry, Affine3A, f32)> = (0..count).map(|i| (geometry.as_ref(), self.matrices[i], self.heat[i])).collect();
        shape.set_mesh(merged_mesh(&bodies));
        self.dirty = false;
        self.drawn = count;
    }
}

/// How a grinding contact throws its sparks (the reference's `grindParams()`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrindParams {
    /// Metres off the surface the sparks start.
    pub lift: f32,
    /// How much of the speed into the surface comes back out (0..1).
    pub bounce: f32,
    /// A share of the surface normal added to the throw.
    pub rise: f32,
    /// Spark speed for each metre a second of rim speed, and its limits.
    pub speed_gain: f32,
    pub speed_floor: f32,
    pub speed_ceiling: f32,
    /// The jets fan out over this many radians in the plane of the throw.
    pub fan: f32,
    /// Each jet swings up to this many radians about the normal.
    pub swing: f32,
    /// The least a jet may leave the surface by.
    pub graze: f32,
    pub jets: f32,
    pub spread: f32,
    pub speed_variance: f32,
    /// The share of the rim's velocity the sparks keep.
    pub drift: f32,
}

impl Default for GrindParams {
    fn default() -> Self {
        GrindParams { lift: 0.05, bounce: 0.55, rise: 0.3, speed_gain: 0.55, speed_floor: 1.2, speed_ceiling: 26.0, fan: 0.6, swing: 0.22, graze: 0.04, jets: 5.0, spread: 0.1, speed_variance: 0.5, drift: 0.12 }
    }
}

pub fn grind_params() -> GrindParams {
    GrindParams::default()
}

/// Sparks off a moving rim where it touches something: they leave along the rim's velocity,
/// reflected off the surface, in a fan of jets.
#[derive(Clone, Debug)]
pub struct GrindContact {
    pub origin: Vec3,
    pub direction: Vec3,
    pub normal: Vec3,
    pub binormal: Vec3,
    pub rim_speed: f32,
    pub speed: f32,
    pub jets: usize,
    inherit: Vec3,
    spread: f32,
    variance: f32,
    fan: f32,
    swing: f32,
    graze: f32,
}

impl Default for GrindContact {
    fn default() -> Self {
        GrindContact { origin: Vec3::ZERO, direction: Vec3::ZERO, normal: Vec3::Y, binormal: Vec3::X, rim_speed: 0.0, speed: 0.0, jets: 1, inherit: Vec3::ZERO, spread: 0.1, variance: 0.5, fan: 0.6, swing: 0.22, graze: 0.04 }
    }
}

impl GrindContact {
    pub fn new() -> Self {
        Self::default()
    }

    /// The velocity of a point on a body turning about `axis` through `centre` at `rate` radians
    /// a second.
    pub fn rim_velocity(axis: Vec3, rate: f32, point: Vec3, centre: Vec3) -> Vec3 {
        (axis.normalize_or_zero() * rate).cross(point - centre)
    }

    pub fn solve(&mut self, contact: Vec3, normal: Vec3, rim_vel: Vec3, p: &GrindParams) -> &mut Self {
        let bounce = p.bounce.clamp(0.0, 1.0);
        let rise = p.rise.clamp(0.0, 1.0);
        self.normal = if normal.length_squared() < 1e-8 { Vec3::Y } else { normal.normalize() };
        self.rim_speed = rim_vel.length();
        self.origin = contact + self.normal * p.lift;

        // Speed into the surface is turned back out of it.
        let mut throw = rim_vel;
        let into = throw.dot(self.normal);
        if into < 0.0 {
            throw += self.normal * (-(1.0 + bounce) * into);
        }
        if throw.length_squared() < 1e-10 {
            throw = self.normal;
        }
        throw = throw.normalize();
        throw = (throw + self.normal * rise).normalize();
        self.direction = throw;

        let mut binormal = self.normal.cross(self.direction);
        if binormal.length_squared() < 1e-10 {
            binormal = Vec3::new(self.normal.y, self.normal.z, self.normal.x).cross(self.normal);
        }
        self.binormal = binormal.normalize();

        self.speed = (self.rim_speed * p.speed_gain).clamp(p.speed_floor, p.speed_ceiling.max(p.speed_floor));
        self.inherit = rim_vel * p.drift;
        self.jets = p.jets.round().max(1.0) as usize;
        self.fan = p.fan;
        self.swing = p.swing;
        self.graze = p.graze.max(0.0);
        self.spread = p.spread;
        self.variance = p.speed_variance;
        self
    }

    /// Fills `emit` for jet `index` (its place, heading, speed, spread and the rim's drift).
    pub fn jet(&self, index: usize, emit: &mut Emit) {
        let t = if self.jets > 1 { index as f32 / (self.jets - 1) as f32 - 0.5 } else { 0.0 };
        let angle = t * self.fan;
        let swing = (hash11(index as f64 * 12.9898 + 4.1) as f32 * 2.0 - 1.0) * self.swing;
        let mut jet = Quat::from_axis_angle(self.binormal, angle) * self.direction;
        jet = (Quat::from_axis_angle(self.normal, swing) * jet).normalize();
        let under = self.graze - jet.dot(self.normal);
        if under > 0.0 {
            jet = (jet + self.normal * under).normalize();
        }
        emit.position = self.origin;
        emit.direction = Some(jet);
        emit.speed = self.speed;
        emit.spread = self.spread;
        emit.speed_variance = self.variance;
        emit.inherit = Some(self.inherit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polygon_area(p: &[P2]) -> f64 {
        (0..p.len()).map(|i| p[i][0] * p[(i + 1) % p.len()][1] - p[(i + 1) % p.len()][0] * p[i][1]).sum::<f64>() * 0.5
    }

    fn triangles_area(pts: &[P2], tris: &[[usize; 3]]) -> f64 {
        tris.iter().map(|t| polygon_area(&[pts[t[0]], pts[t[1]], pts[t[2]]])).sum()
    }

    #[test]
    fn a_gear_with_holes_is_filled_exactly_and_wound_anticlockwise() {
        let shape = GearShape { teeth: 17.0, lighten_holes: 5.0, ..default() };
        let outline = gear_outline(&shape);
        let radii = gear_radii(&shape);
        let mut holes = vec![circle_contour(0.0, 0.0, 0.3 * radii.outer, 28.0, -1.0)];
        for i in 0..5 {
            let a = i as f64 * TAU / 5.0;
            holes.push(circle_contour(a.cos() * 0.58 * radii.outer, a.sin() * 0.58 * radii.outer, 0.14 * radii.outer, 16.0, -1.0));
        }
        let refs: Vec<&[P2]> = holes.iter().map(|h| h.as_slice()).collect();
        let tris = triangulate_shape(&outline, &refs);
        let mut pts = outline.clone();
        for h in &holes {
            pts.extend_from_slice(h);
        }
        let want = polygon_area(&outline) - holes.iter().map(|h| polygon_area(h).abs()).sum::<f64>();
        let got = triangles_area(&pts, &tris);
        assert!((want - got).abs() < 1e-9, "{want} {got}");
        assert!(tris.iter().all(|t| polygon_area(&[pts[t[0]], pts[t[1]], pts[t[2]]]) > 0.0));
    }

    #[test]
    fn every_kind_builds_the_reference_body() {
        // From the reference's own builders at their defaults: vertices, triangles, the summed
        // face normals (not zero where the reference winds an end fan inwards) and the mean wear.
        let want: [(usize, usize, [f32; 3], f32); 6] = [
            (3836, 4200, [0.0, 0.0, 0.0], 0.50349),
            (1178, 1248, [0.0, 0.18057, 0.0], 0.48615),
            (3778, 3522, [0.0, 0.0, 0.0], 0.51487),
            (708, 924, [0.0, 0.0, 0.0], 0.49416),
            (1637, 2204, [0.0, -0.20115, 0.0], 0.18942),
            (595, 1084, [0.02434, 0.0, 0.0], 0.0842),
        ];
        for (kind, (vertices, triangles, normal_sum, wear)) in want.iter().enumerate() {
            let g = hard_surface_geometry(&hard_shape(kind));
            // (The saw blade's slot ends bend by exactly its crease angle, so a few of their
            // vertices split or not on the last bit of a sine.)
            assert!(g.positions.len().abs_diff(*vertices) <= if kind == 2 { 8 } else { 0 }, "{kind}: {}", g.positions.len());
            assert_eq!(g.indices.len() / 3, *triangles, "{kind}");
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in &g.positions {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            assert!(lo[1].abs() < 1e-5, "{kind} stands on y = 0");
            let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]);
            assert!(span > 0.7 && span < 1.0001, "{kind} is a unit: {span}");
            let mut sum = Vec3::ZERO;
            for t in g.indices.chunks_exact(3) {
                let (a, b, c) = (Vec3::from_array(g.positions[t[0] as usize]), Vec3::from_array(g.positions[t[1] as usize]), Vec3::from_array(g.positions[t[2] as usize]));
                sum += (b - a).cross(c - a);
            }
            assert!(sum.distance(Vec3::from_array(*normal_sum)) < 2e-4, "{kind}: {sum}");
            let mean = g.edges.iter().sum::<f32>() / g.edges.len() as f32;
            assert!((mean - wear).abs() < if kind == 2 { 2e-4 } else { 2e-5 }, "{kind}: {mean}");
        }
    }

    #[test]
    fn neighbours_in_a_train_touch_at_their_pitch_circles_and_turn_opposite_ways() {
        let mut train = GearTrain::new(6);
        train.plant(5.0, 12.5);
        let p = GearTrainParams { origin: Some(Vec3::ZERO), direction: Some(Vec3::NEG_Z), side: Some(Vec3::X), time: 0.7, ..default() };
        train.solve(&p);
        for i in 1..train.count() {
            let d = train.position_of(i, &p).distance(train.position_of(i - 1, &p));
            assert!((d - (train.pitch_radius_of(i) + train.pitch_radius_of(i - 1))).abs() < 1e-4);
            assert!(train.rate_of(i) * train.rate_of(i - 1) < 0.0);
            // Rim speeds at the pitch point agree.
            assert!((train.rate_of(i).abs() * train.pitch_radius_of(i) - train.rate_of(i - 1).abs() * train.pitch_radius_of(i - 1)).abs() < 1e-4);
        }
    }

    #[test]
    fn a_black_body_goes_from_red_to_white() {
        let red = blackbody_color(1000.0);
        assert!(red.x == 1.0 && red.y < 0.3 && red.z < 0.05, "{red}");
        let white = blackbody_color(6500.0);
        assert!(white.min_element() > 0.85, "{white}");
    }
}
