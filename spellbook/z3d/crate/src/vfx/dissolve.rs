//! Taking away something that is already drawn (the reference's `vfx/Dissolve`), three ways:
//!
//! - **Cubes** ([`DissolveMode::Voxel`]): the matter comes apart into cubes that drift and wink
//!   out, bigger cubes as it goes.
//! - **Erosion** ([`DissolveMode::Erosion`]): a threshold on a noise field with a burning edge,
//!   on the object or in the world.
//! - **Granular** ([`DissolveMode::Granular`]): the thing becomes a heap that flows downhill and
//!   settles at its angle of repose: a shape of its own, [`DissolveField`].
//!
//! Cubes and erosion are a patch on whatever is drawing the thing, so they are functions its
//! shader calls (`vfx/dissolve.wesl`) and nine vec4s among its numbers:
//!
//! ```ignore
//! fx_uniforms! { pub struct MatterU { color: Vec3, dis: [Vec4; DISSOLVE_SLOTS] } }
//! // every frame:
//! let dis = dissolve_uniforms(&DissolveParams { progress, seed, cell: s.cell_size, ..DissolveParams::for_mode(DissolveMode::Voxel, DissolveSpace::Local) });
//! MatterU { color, dis }.set(fx.shapes.get_mut(shape));
//! ```
//!
//! ```wgsl
//! import z3d_pack_spellbook::vfx::dissolve::{dissolve_read, dissolve_resolve, dissolve_vertex, dissolve_cut, dissolve_glow};
//! // vertex:
//! let d = dissolve_read(u_dis(0u), u_dis(1u), u_dis(2u), u_dis(3u), u_dis(4u), u_dis(5u), u_dis(6u), u_dis(7u), u_dis(8u));
//! let cell = dissolve_resolve(d, rest);
//! let p = dissolve_vertex(d, cell, rest, time());
//! // fragment:
//! let edge = dissolve_cut(d, in.local, in.rest_world, in.dis_k);
//! s.emissive = glow_units(dissolve_glow(d, in.dis_k, edge));
//! ```
//!
//! Several shapes given the same nine vec4s dissolve as one event (the reference shares one
//! uniform box between materials).
//!
//! The heap:
//!
//! ```ignore
//! let heap = DissolveField::new(fx, HeapOptions::default());     // in the spell's `new`
//! heap.roll(fx.rand() * 100.0);                                  // on_spawn
//! heap.set_basis(c.origin, c.direction, c.side, c.length);       // every frame
//! heap.update(fx, c.age, &HeapParams { rate: s.rate, ..default() });
//! let front = heap.front_point(c.age, &params);                  // where to hang the dust
//! heap.reset(fx);                                                // on_destroy
//! ```

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::runtime::Fx;
use crate::uniforms::{Uniforms, shape_desc};

/// Rungs of the cubes' ladder at most: six doublings is 64 times the cell.
pub const MAX_RUNGS: usize = 6;
/// Lobes alive at once in a heap at most.
pub const MAX_LOBES: usize = 24;
/// The vec4s a dissolve takes among a shape's numbers (`dis: [Vec4; DISSOLVE_SLOTS]`).
pub const DISSOLVE_SLOTS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DissolveMode {
    /// The matter comes apart into a ladder of cubes. A patch on a shape's shader.
    #[default]
    Voxel = 0,
    /// The matter becomes a heap at its angle of repose. A [`DissolveField`].
    Granular = 1,
    /// Noise-threshold erosion with a burning edge. A patch on a shape's shader.
    Erosion = 2,
}

/// Where the erosion's noise field is sampled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DissolveSpace {
    /// On the object: the pattern rides along with it.
    #[default]
    Local = 0,
    /// In the world: several meshes dissolve as one event.
    World = 1,
}

/// The numbers of a cube or erosion dissolve, with units. `default()` is the reference's
/// `dissolveParams()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DissolveParams {
    /// 0 intact, 1 gone.
    pub progress: f32,
    pub seed: f32,
    pub space: DissolveSpace,

    /// 0..1: how much of the cube behaviour is on.
    pub voxel: f32,
    /// Metres: the finest rung.
    pub cell: f32,
    /// Doublings, 1..[`MAX_RUNGS`].
    pub rungs: f32,
    /// The share of cells a rung claims.
    pub take: f32,
    /// Progress one cell takes to let go.
    pub span: f32,
    /// 0..1: how far a chunk snaps to the lattice.
    pub block: f32,
    /// The sub-lattice's size, as a share of the cell.
    pub facet: f32,
    /// 0..1 of a cell's life before it starts shrinking.
    pub hold: f32,
    /// Metres a chunk travels.
    pub drift: f32,
    /// Added to every chunk's drift direction (the reference's driftBiasX/Y/Z).
    pub drift_bias: Vec3,
    /// Metres up.
    pub lift: f32,
    /// Metres of fall, on k squared.
    pub gravity: f32,
    /// Radians a chunk turns.
    pub tumble: f32,
    /// Metres of wander.
    pub wobble: f32,
    /// Radians a second.
    pub wobble_rate: f32,

    /// 0..1: how much of the threshold behaviour is on.
    pub erode: f32,
    /// Features a metre.
    pub noise_scale: f32,
    /// Metres of domain warp.
    pub warp: f32,
    /// The burning band's width, in noise units.
    pub edge: f32,
    /// Turns the rash into a front (the reference's biasX/Y/Z).
    pub bias: Vec3,
    /// How far the threshold shifts a metre along `bias`.
    pub bias_amount: f32,

    /// The burning edge.
    pub color_edge: Vec3,
    /// A chunk lighting up as it lets go.
    pub color_ember: Vec3,
    pub glow: f32,
}

impl Default for DissolveParams {
    fn default() -> Self {
        DissolveParams {
            progress: 0.0,
            seed: 0.0,
            space: DissolveSpace::Local,
            voxel: 1.0,
            cell: 0.12,
            rungs: 4.0,
            take: 0.55,
            span: 0.22,
            block: 0.7,
            facet: 0.5,
            hold: 0.45,
            drift: 0.9,
            drift_bias: Vec3::new(0.0, 0.35, 0.0),
            lift: 0.35,
            gravity: 0.8,
            tumble: 1.6,
            wobble: 0.06,
            wobble_rate: 5.5,
            erode: 0.0,
            noise_scale: 2.4,
            warp: 0.35,
            edge: 0.12,
            bias: Vec3::ZERO,
            bias_amount: 0.0,
            // #ff9a3c and #a06bff.
            color_edge: Vec3::new(1.0, 0.3231, 0.0452),
            color_ember: Vec3::new(0.3515, 0.1470, 1.0),
            glow: 1.2,
        }
    }
}

impl DissolveParams {
    /// The reference's numbers with the switches a mode starts with (what its
    /// `patchDissolveMaterial` makes when it isn't handed a box): cubes on for everything but
    /// erosion, the threshold on for everything but cubes.
    pub fn for_mode(mode: DissolveMode, space: DissolveSpace) -> Self {
        DissolveParams { space, voxel: if mode == DissolveMode::Erosion { 0.0 } else { 1.0 }, erode: if mode == DissolveMode::Voxel { 0.0 } else { 1.0 }, ..default() }
    }
}

/// A dissolve as a shape's shader takes it (the reference's `syncDissolve`): the nine vec4s
/// `dissolve_read` of `vfx/dissolve.wesl` unpacks.
pub fn dissolve_uniforms(p: &DissolveParams) -> [Vec4; DISSOLVE_SLOTS] {
    let rungs = p.rungs.round().clamp(1.0, MAX_RUNGS as f32);
    [
        Vec4::new(p.progress, p.seed, p.space as u8 as f32, p.voxel),
        Vec4::new(p.cell, rungs, p.take, p.span),
        Vec4::new(p.block, p.facet, p.hold, p.drift),
        p.drift_bias.extend(p.lift),
        Vec4::new(p.gravity, p.tumble, p.wobble, p.wobble_rate),
        Vec4::new(p.erode, p.noise_scale, p.warp, p.edge),
        p.bias.extend(p.bias_amount),
        p.color_edge.extend(p.glow),
        p.color_ember.extend(0.0),
    ]
}

/// The numbers of a heap, with units. `default()` is the reference's `heapParams()`: a snow
/// avalanche (a 33 degree angle of repose, released a few times a second, over-steep by 12
/// degrees and relaxing within half a second).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeapParams {
    /// Metres either side of the cast's line the sheet covers.
    pub half_width: f32,
    /// Metres: the height the heap sits at (off zero to beat the floor).
    pub floor: f32,
    /// Multiplier on the whole heap.
    pub height_gain: f32,

    /// Lobes alive at once, 1..[`MAX_LOBES`]. This is the cost.
    pub lobes: f32,
    /// Lobes released a second.
    pub rate: f32,
    /// m/s the release point advances down the line.
    pub front_speed: f32,
    /// Cubic metres a lobe.
    pub volume: f32,
    /// Plus or minus this share.
    pub volume_jitter: f32,
    /// Radians: the angle the heap refuses to exceed.
    pub repose: f32,
    /// Radians above repose at release.
    pub excess: f32,
    /// 1/s the excess decays at.
    pub slump: f32,
    /// m/s a lobe's centre crawls forward as it collapses.
    pub creep: f32,
    /// Metres of sideways scatter on release.
    pub scatter: f32,
    /// Over 1 stretches a lobe across the line.
    pub widen: f32,

    /// Metres of settled deposit in the tail.
    pub bed: f32,
    /// Metres it takes to reach that depth behind the front.
    pub bed_ramp: f32,
    /// Metres, half-width.
    pub bed_width: f32,
    /// How sharply it thins toward its edges.
    pub bed_curve: f32,

    /// The floor under the diffuse term.
    pub ambient: f32,
    /// How far light bends round a grain.
    pub wrap: f32,
    /// Seconds a lobe counts as fresh for.
    pub fresh: f32,
    /// Speckle depth.
    pub grain: f32,
    /// Grains a metre.
    pub grain_scale: f32,
    /// Pinpoint sparkle.
    pub glint: f32,
    pub glint_scale: f32,
    /// Metres of height the heap fades out over.
    pub toe: f32,
    pub opacity: f32,
}

impl Default for HeapParams {
    fn default() -> Self {
        HeapParams {
            half_width: 3.2,
            floor: 0.005,
            height_gain: 1.0,
            lobes: 16.0,
            rate: 5.0,
            front_speed: 7.0,
            volume: 1.4,
            volume_jitter: 0.45,
            repose: 0.58,
            excess: 0.21,
            slump: 2.4,
            creep: 1.6,
            scatter: 0.9,
            widen: 1.4,
            bed: 0.22,
            bed_ramp: 2.5,
            bed_width: 2.6,
            bed_curve: 0.6,
            ambient: 0.5,
            wrap: 0.5,
            fresh: 0.7,
            grain: 0.12,
            grain_scale: 70.0,
            glint: 0.5,
            glint_scale: 120.0,
            toe: 0.06,
            opacity: 1.0,
        }
    }
}

/// A heap's four colours (the reference's colorFresh, colorSettled, colorFace, colorDeep):
/// just-collapsed material at the front, the tail, the slip face, and the shadow inside.
/// `default()` is snow: #f2f6fb, #cfd8e4, #ffffff, #6d7f96.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeapColors {
    pub fresh: Vec3,
    pub settled: Vec3,
    pub face: Vec3,
    pub deep: Vec3,
}

impl Default for HeapColors {
    fn default() -> Self {
        HeapColors { fresh: Vec3::new(0.8879, 0.9216, 0.9647), settled: Vec3::new(0.6239, 0.6867, 0.7758), face: Vec3::ONE, deep: Vec3::new(0.1529, 0.2122, 0.3050) }
    }
}

fx_uniforms! {
    pub struct HeapU {
        now: f32,
        seed: f32,
        origin: Vec3,
        forward: Vec3,
        side: Vec3,
        length: f32,
        half_width: f32,
        floor: f32,
        height_gain: f32,
        lobes: f32,
        rate: f32,
        front_speed: f32,
        volume: f32,
        volume_jitter: f32,
        repose: f32,
        excess: f32,
        slump: f32,
        creep: f32,
        scatter: f32,
        widen: f32,
        bed: f32,
        bed_ramp: f32,
        bed_width: f32,
        bed_curve: f32,
        shader_intensity: f32,
        color_fresh: Vec3,
        color_settled: Vec3,
        color_face: Vec3,
        color_deep: Vec3,
        ambient: f32,
        wrap: f32,
        fresh: f32,
        grain: f32,
        grain_scale: f32,
        glint: f32,
        glint_scale: f32,
        toe: f32,
        opacity: f32,
    }
}

/// How a heap is made.
#[derive(Clone, Debug)]
pub struct HeapOptions {
    /// Grid cells down the cast. The lobes are metres across, so this decides whether a ridge
    /// is a ridge or a staircase.
    pub along: usize,
    /// Grid cells across it.
    pub across: usize,
    pub render_order: f32,
    pub name: Option<String>,
}

impl Default for HeapOptions {
    fn default() -> Self {
        HeapOptions { along: 72, across: 40, render_order: 3.0, name: None }
    }
}

/// The granular heap: one mesh, one draw call, no state but its seed. Everything else (where
/// each lobe was released, how big it was, how far it has collapsed) is worked out from `now`
/// and the params handed to [`DissolveField::update`].
pub struct DissolveField {
    shape: ShapeId,
    origin: Vec3,
    direction: Vec3,
    side: Vec3,
    length: f32,
    colors: HeapColors,
    pub seed: f32,
}

impl DissolveField {
    pub fn new(fx: &mut Fx, options: HeapOptions) -> Self {
        let name = options.name.unwrap_or_else(|| "DissolveField".into());
        let mut desc = shape_desc::<HeapU>(&name, grid(options.along, options.across), "vfx/dissolve_heap.wesl", include_str!("dissolve_heap.wesl"), FxBlend::Blend, true);
        desc.double_sided = true;
        desc.depth_write = true;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        DissolveField { shape, origin: Vec3::ZERO, direction: Vec3::Z, side: Vec3::X, length: 1.0, colors: HeapColors::default(), seed: 0.0 }
    }

    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    /// One, however deep the heap.
    pub fn draw_calls(&self) -> usize {
        1
    }

    pub fn visible(&self, fx: &Fx) -> bool {
        fx.shapes.get(self.shape).visible
    }

    pub fn set_visible(&mut self, fx: &mut Fx, visible: bool) {
        fx.shapes.get_mut(self.shape).visible = visible;
    }

    /// The cast's frame, in cast space (the floor at 0). Called once a frame by the spell.
    pub fn set_basis(&mut self, origin: Vec3, direction: Vec3, side: Vec3, length: f32) {
        self.origin = origin;
        self.direction = direction;
        self.side = side;
        self.length = length.max(0.01);
    }

    /// Seeds the lobe train again (`fx.rand() * 100.0`). Call from `on_spawn` and nowhere else.
    pub fn roll(&mut self, seed: f32) {
        self.seed = seed;
    }

    /// Hides the heap. It can be used again.
    pub fn reset(&mut self, fx: &mut Fx) {
        fx.shapes.get_mut(self.shape).visible = false;
    }

    /// Four colours, none worked out from another.
    pub fn set_colors(&mut self, colors: HeapColors) {
        self.colors = colors;
    }

    /// `now`: seconds since the cast began (the lobe train is an event with a start, so it runs
    /// on the cast's own clock).
    pub fn update(&mut self, fx: &mut Fx, now: f32, p: &HeapParams) {
        let shader_intensity = fx.g.shader_intensity;
        let shape = fx.shapes.get_mut(self.shape);
        HeapU {
            now,
            seed: self.seed,
            origin: self.origin,
            forward: self.direction,
            side: self.side,
            length: self.length,
            half_width: p.half_width,
            floor: p.floor,
            height_gain: p.height_gain,
            lobes: p.lobes.round().clamp(1.0, MAX_LOBES as f32),
            rate: p.rate,
            front_speed: p.front_speed,
            volume: p.volume,
            volume_jitter: p.volume_jitter,
            repose: p.repose,
            excess: p.excess,
            slump: p.slump,
            creep: p.creep,
            scatter: p.scatter,
            widen: p.widen,
            bed: p.bed,
            bed_ramp: p.bed_ramp,
            bed_width: p.bed_width,
            bed_curve: p.bed_curve,
            shader_intensity,
            color_fresh: self.colors.fresh,
            color_settled: self.colors.settled,
            color_face: self.colors.face,
            color_deep: self.colors.deep,
            ambient: p.ambient,
            wrap: p.wrap,
            fresh: p.fresh,
            grain: p.grain,
            grain_scale: p.grain_scale,
            glint: p.glint,
            glint_scale: p.glint_scale,
            toe: p.toe,
            opacity: p.opacity,
        }
        .set(shape);
        shape.visible = p.opacity > 0.0 && p.height_gain > 0.0;
    }

    /// Where the release point is now, on the floor, in cast space: what the shader's front
    /// does, on the CPU (a spell hangs its dust, light and shake on it).
    pub fn front_point(&self, now: f32, p: &HeapParams) -> Vec3 {
        let along = (now * p.front_speed).min(self.length);
        (self.origin + self.direction * along).with_y(p.floor + p.bed)
    }

    /// The height of the youngest lobe, metres: where the crest is.
    pub fn crest_height(&self, now: f32, p: &HeapParams) -> f32 {
        let rate = p.rate.max(1e-3);
        let age = (now * rate - (now * rate).floor()) / rate;
        let slope = (p.repose + p.excess * (-p.slump * age).exp()).clamp(0.06, 1.45);
        let tn = slope.tan();
        let volume = p.volume.max(1e-5);
        ((3.0 * volume * tn * tn) / std::f32::consts::PI).cbrt() * p.height_gain
    }
}

/// The heap's grid: each vertex carries (along 0..1, across -0.5..0.5, 0, 0). The shader places it.
fn grid(along: usize, across: usize) -> Mesh {
    let nx = along.max(2);
    let nz = across.max(2);
    let mut cells: Vec<[f32; 4]> = Vec::with_capacity((nx + 1) * (nz + 1));
    for j in 0..=nz {
        for i in 0..=nx {
            cells.push([i as f32 / nx as f32, j as f32 / nz as f32 - 0.5, 0.0, 0.0]);
        }
    }
    let mut indices: Vec<u32> = Vec::with_capacity(nx * nz * 6);
    for j in 0..nz {
        for i in 0..nx {
            let a = (j * (nx + 1) + i) as u32;
            let b = a + 1;
            let c = a + nx as u32 + 1;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 0.0, 0.0]; cells.len()]);
    mesh.insert_attribute(ATTRIBUTE_FX[0], cells);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_start_with_their_switches() {
        let voxel = DissolveParams::for_mode(DissolveMode::Voxel, DissolveSpace::Local);
        assert_eq!((voxel.voxel, voxel.erode), (1.0, 0.0));
        let erosion = DissolveParams::for_mode(DissolveMode::Erosion, DissolveSpace::World);
        assert_eq!((erosion.voxel, erosion.erode, erosion.space), (0.0, 1.0, DissolveSpace::World));
        let granular = DissolveParams::for_mode(DissolveMode::Granular, DissolveSpace::Local);
        assert_eq!((granular.voxel, granular.erode), (1.0, 1.0));
    }

    #[test]
    fn rungs_are_whole_and_within_the_ladder() {
        let u = dissolve_uniforms(&DissolveParams { rungs: 9.4, ..default() });
        assert_eq!(u[1].y, MAX_RUNGS as f32);
        let u = dissolve_uniforms(&DissolveParams { rungs: 0.2, ..default() });
        assert_eq!(u[1].y, 1.0);
        let u = dissolve_uniforms(&DissolveParams { rungs: 3.6, space: DissolveSpace::World, ..default() });
        assert_eq!((u[1].y, u[0].z), (4.0, 1.0));
    }
}
