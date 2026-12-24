//! Paper that folds without stretching (the reference's `FoldMesh`): a flat sheet with a crease
//! pattern, folded from one number, `progress`. Every vertex is moved by a product of rigid
//! motions, one for each crease, so the paper keeps every distance on it at every stage of the
//! fold. Its other mode, `FoldPattern::Unroll`, is a scroll: one continuous bend, the sheet placed
//! by arc length from its free end. One shape for the whole flock of sheets.
//!
//! A crease is a line on the unfolded sheet (which runs -0.5..0.5 on both axes) with a signed
//! angle. The half of the sheet to the right of the line's direction moves; a positive angle
//! lifts it (a valley, seen from above), a negative one drives it down (a mountain). Tables are
//! written root first: the folds that carry other folds come first.
//!
//! A spell owns one: made in its `new`, rolled in `on_spawn`, and every frame given the cast's
//! frame and its settings, then [`FoldMesh::reset`] in `on_destroy`.
//!
//! ```ignore
//! let mut paper = FoldMesh::new(fx, FoldMeshOptions { pattern: FoldPattern::Crane, layout: FoldLayout::Line, capacity: 24, ..default() });
//! // on_spawn
//! paper.roll(fx, seed);
//! // every frame (the side is mirrored so that the sheets' up, direction × side, points up)
//! paper.set_colors(s.color_paper, s.color_shade, s.color_transmit, s.color_ink, s.color_crease);
//! paper.set_basis(c.origin, c.direction, -c.side, c.length);
//! paper.update(fx, &FoldMeshParams { count: 12.0, progress, ..default() });
//! ```

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::runtime::{Fx, saturate};
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};

/// The most creases a table can have.
pub const MAX_CREASES: usize = 12;

/// Which crease table is loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FoldPattern {
    /// No creases: a sheet, a page, a leaf. What a crane unfolds into.
    Flat,
    /// A paper dart: keel, two nose folds, two wings. A rectangle will do.
    Dart,
    /// A stylised crane: body, swept wings, tail, neck, head. It wants a square.
    #[default]
    Crane,
    /// An accordion of parallel pleats, from [`fan_creases`].
    Fan,
    /// Not a crease pattern: the sheet wraps onto a spool, paid out by `payout`.
    Unroll,
}

/// Where the sheets stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FoldLayout {
    /// Strung down the cast's line, lying flat, nose first: a flock.
    #[default]
    Line,
    /// Standing upright around a circle, facing out: scrolls, banners, walls.
    Zone,
    /// One sheet at the anchor, carried down the cast by `travel`.
    Single,
}

/// Crease signs, so a table reads as folding instructions.
pub const VALLEY: f32 = 1.0;
pub const MOUNTAIN: f32 = -1.0;

/// One crease. Everything is without units: shares of the unfolded sheet, half-turns, and shares
/// of `progress`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crease {
    /// A point on the crease's line, in sheet units (-0.5..0.5).
    pub o: [f32; 2],
    /// The line's direction, in sheet units.
    pub dir: [f32; 2],
    /// The fold's angle in half-turns: positive a valley, negative a mountain.
    pub turns: f32,
    /// The progress at which this crease starts folding, and at which it's fully folded.
    pub t0: f32,
    pub t1: f32,
    /// Multiplies the hinge's radius.
    pub hinge: f32,
    /// The gate's direction through `o`: the fold only applies inside a slab along it (a cut, for
    /// creases that are strips and not halves). `None`: no gate.
    pub gate: Option<[f32; 2]>,
    /// The slab's bounds, in sheet units.
    pub span: [f32; 2],
}

impl Default for Crease {
    fn default() -> Self {
        Crease { o: [0.0, 0.0], dir: [0.0, 1.0], turns: 0.0, t0: 0.0, t1: 1.0, hinge: 1.0, gate: None, span: [-9.0, 9.0] }
    }
}

const fn crease(o: [f32; 2], dir: [f32; 2], turns: f32, t0: f32, t1: f32) -> Crease {
    Crease { o, dir, turns, t0, t1, hinge: 1.0, gate: None, span: [-9.0, 9.0] }
}

/// A paper dart. Root first: the keel, the two nose folds inside it, then the wings. The nose
/// folds stop at 0.94 turns: a fold lying exactly flat on the sheet under it is two surfaces at
/// the same depth.
pub const DART_CREASES: [Crease; 6] = [
    crease([0.0, 0.0], [0.0, -1.0], 0.12 * VALLEY, 0.0, 0.35),
    crease([0.0, 0.0], [0.0, 1.0], 0.12 * VALLEY, 0.0, 0.35),
    crease([0.0, 0.5], [-0.7071, -0.7071], 0.94 * VALLEY, 0.15, 0.7),
    crease([0.0, 0.5], [0.7071, -0.7071], 0.94 * VALLEY, 0.15, 0.7),
    crease([-0.16, 0.0], [0.0, -1.0], 0.8 * MOUNTAIN, 0.55, 1.0),
    crease([0.16, 0.0], [0.0, 1.0], 0.8 * MOUNTAIN, 0.55, 1.0),
];

/// A crane, stylised. The sheet's +v is the head end. Root first: the spine lifts both halves
/// into the body, the wings break back out of them, and the tail, neck and head are gated strips
/// down the middle. The windows are laid end to end, so the bird assembles in the order it would
/// be folded.
pub const CRANE_CREASES: [Crease; 7] = [
    crease([0.0, 0.0], [0.0, -1.0], 0.55 * VALLEY, 0.0, 0.45),
    crease([0.0, 0.0], [0.0, 1.0], 0.55 * VALLEY, 0.0, 0.45),
    crease([-0.17, 0.0], [0.0, -1.0], 0.35 * MOUNTAIN, 0.3, 0.7),
    crease([0.17, 0.0], [0.0, 1.0], 0.35 * MOUNTAIN, 0.3, 0.7),
    // The tail: a strip, not a half.
    Crease { o: [0.0, -0.22], dir: [1.0, 0.0], turns: 0.5 * VALLEY, t0: 0.45, t1: 0.75, hinge: 1.0, gate: Some([0.0, 1.0]), span: [-0.13, 0.13] },
    // The neck.
    Crease { o: [0.0, 0.15], dir: [-1.0, 0.0], turns: 0.6 * VALLEY, t0: 0.55, t1: 0.9, hinge: 1.0, gate: Some([0.0, 1.0]), span: [-0.11, 0.11] },
    // The head.
    Crease { o: [0.0, 0.35], dir: [-1.0, 0.0], turns: 0.75 * MOUNTAIN, t0: 0.8, t1: 1.0, hinge: 0.6, gate: Some([0.0, 1.0]), span: [-0.11, 0.11] },
];

/// An accordion of `count` parallel pleats (2 to [`MAX_CREASES`]); `turns` is the first fold's
/// half-turns (1 lies flat; the reference's default is 0.5). The first crease turns the sheet by
/// the angle and every one after it by twice that the other way, because each has to undo its
/// parent and go as far again.
pub fn fan_creases(count: usize, turns: f32) -> Vec<Crease> {
    let n = count.clamp(2, MAX_CREASES);
    (0..n)
        .map(|i| {
            let u = -0.5 + (i + 1) as f32 / (n + 1) as f32;
            let magnitude = if i == 0 { turns } else { turns * 2.0 };
            let sign = if i % 2 == 0 { VALLEY } else { MOUNTAIN };
            // The moving flap is everything to the right of this pleat. Pleats close outward from
            // the first, a beat apart, so the fan opens like a fan.
            crease([u, 0.0], [0.0, 1.0], magnitude * sign, i as f32 / n as f32 * 0.5, 0.5 + i as f32 / n as f32 * 0.5)
        })
        .collect()
}

/// A pattern's crease table (`Flat` and `Unroll` have none).
pub fn crease_pattern(pattern: FoldPattern) -> Vec<Crease> {
    match pattern {
        FoldPattern::Flat | FoldPattern::Unroll => Vec::new(),
        FoldPattern::Dart => DART_CREASES.to_vec(),
        FoldPattern::Crane => CRANE_CREASES.to_vec(),
        FoldPattern::Fan => fan_creases(8, 0.5),
    }
}

fx_uniforms! {
    pub struct FoldMeshU {
        origin: Vec3,
        forward: Vec3,
        side: Vec3,
        up: Vec3,
        color_paper: Vec3,
        color_shade: Vec3,
        color_transmit: Vec3,
        color_ink: Vec3,
        color_crease: Vec3,
        sheet_size: Vec2,
        seed: f32,
        mode: f32,
        length: f32,
        layout: f32,
        count: f32,
        travel: f32,
        spread: f32,
        stretch: f32,
        lift: f32,
        lift_jitter: f32,
        radius: f32,
        radius_jitter: f32,
        arc: f32,
        arc_phase: f32,
        pitch: f32,
        yaw: f32,
        yaw_jitter: f32,
        roll: f32,
        roll_jitter: f32,
        bob: f32,
        bob_rate: f32,
        tumble: f32,
        size_jitter: f32,
        spread_stagger: f32,
        reveal: f32,
        reveal_spread: f32,
        progress: f32,
        fold_gain: f32,
        hinge: f32,
        stage_ease: f32,
        thickness: f32,
        crease_count: f32,
        payout: f32,
        core: f32,
        paper: f32,
        curl: f32,
        spool_climb: f32,
        spin: f32,
        shader_intensity: f32,
        ambient: f32,
        wrap: f32,
        transmit: f32,
        transmit_power: f32,
        sheen: f32,
        gloss: f32,
        grain: f32,
        grain_scale: f32,
        grain_angle: f32,
        grain_aniso: f32,
        fleck: f32,
        laid: f32,
        laid_pitch: f32,
        chain_pitch: f32,
        crease_glow: f32,
        crease_dark: f32,
        crease_sharp: f32,
        ink: f32,
        ink_rows: f32,
        ink_cols: f32,
        ink_fill: f32,
        ink_weight: f32,
        ink_margin: f32,
        ink_seed: f32,
        ink_ghost: f32,
        edge: f32,
        tint_spread: f32,
        opacity: f32,
        wound_shade: f32,
        cutout: f32,
        crease_line: [Vec4; MAX_CREASES],
        crease_fold: [Vec4; MAX_CREASES],
        crease_gate: [Vec4; MAX_CREASES],
    }
}

/// Everything [`FoldMesh::update`] takes, with the reference's defaults and units. (The five
/// colours are set with [`FoldMesh::set_colors`], as in the reference.)
#[derive(Clone, Debug, PartialEq)]
pub struct FoldMeshParams {
    /// Sheets shown (to the mesh's capacity).
    pub count: f32,

    /// Metres across (the u axis) and along (the v axis).
    pub sheet_width: f32,
    pub sheet_length: f32,
    /// Multiplies the width. A crane wants 1.
    pub aspect: f32,
    /// How much each sheet's size varies, either way.
    pub size_jitter: f32,
    /// Metres of paper for each stacked flap (keeps flaps from sharing a depth).
    pub thickness: f32,

    /// 0 flat, 1 folded. Run it backwards to unfold.
    pub progress: f32,
    /// Multiplies every crease's angle; over 1 overfolds.
    pub fold_gain: f32,
    /// Metres: the crease's radius. Under one cell of the grid it kinks.
    pub hinge: f32,
    /// 0: creases fold evenly through their windows; 1: eased in and out.
    pub stage_ease: f32,
    /// The share of progress spread across the flock.
    pub fold_stagger: f32,

    /// Unroll: 0 to 1 of the sheet off the roll.
    pub payout: f32,
    /// Metres: the spool's core radius.
    pub core: f32,
    /// Metres: the paper's thickness on the roll, which sets how fast the roll grows.
    pub paper: f32,
    /// 1/metres: the curvature left in the paid-out run.
    pub curl: f32,
    /// 0: the spool stays and the sheet falls; 1: the free end stays and the spool climbs.
    pub spool_climb: f32,
    /// Radians of phase on the roll.
    pub spin: f32,

    /// 0 to 1 of the cast the flock has covered.
    pub travel: f32,
    /// Metres of scatter sideways and along the line (Line).
    pub spread: f32,
    pub stretch: f32,
    /// Metres off the floor, and how much that varies, either way.
    pub lift: f32,
    pub lift_jitter: f32,
    /// Metres (Zone), and how much it varies as a share, either way.
    pub radius: f32,
    pub radius_jitter: f32,
    /// Radians the Zone's ring covers, and where it starts.
    pub arc: f32,
    pub arc_phase: f32,

    /// Radians: nose up, turn, bank; the jitters are either way for each sheet.
    pub pitch: f32,
    pub yaw: f32,
    pub yaw_jitter: f32,
    pub roll: f32,
    pub roll_jitter: f32,
    /// Metres the sheets breathe up and down, and how fast (radians a second).
    pub bob: f32,
    pub bob_rate: f32,
    /// Radians a second about the sheet's normal.
    pub tumble: f32,

    /// 0 to 1: sheets appear as this passes their dice, over `reveal_spread`.
    pub reveal: f32,
    pub reveal_spread: f32,

    /// The floor under the diffuse light.
    pub ambient: f32,
    /// How far light bends around the sheet, 0 to 1.
    pub wrap: f32,
    /// How much light comes through from behind, and how tight that lobe is.
    pub transmit: f32,
    pub transmit_power: f32,
    /// The grazing highlight and its exponent.
    pub sheen: f32,
    pub gloss: f32,

    /// How much fibre shows.
    pub grain: f32,
    /// Fibres a metre.
    pub grain_scale: f32,
    /// Radians: the direction the fibres lie along, and how far they're stretched along it.
    pub grain_angle: f32,
    pub grain_aniso: f32,
    /// Sparse darker specks in the pulp.
    pub fleck: f32,
    /// The regular ribbing of a laid sheet; its fine lines and coarse chain lines, a metre.
    pub laid: f32,
    pub laid_pitch: f32,
    pub chain_pitch: f32,

    /// How much a mountain crease catches the light, and a valley crease holds shadow.
    pub crease_glow: f32,
    pub crease_dark: f32,
    /// The exponent on the crease band's profile: its apparent width.
    pub crease_sharp: f32,

    /// 0 blank paper, 1 fully written.
    pub ink: f32,
    /// Characters down the sheet, and columns across.
    pub ink_rows: f32,
    pub ink_cols: f32,
    /// The share of cells that carry a mark.
    pub ink_fill: f32,
    /// A stroke's half-width, in cells.
    pub ink_weight: f32,
    /// The share of the sheet left blank at the edges.
    pub ink_margin: f32,
    /// Shifts the whole text.
    pub ink_seed: f32,
    /// How much the writing shows through the back.
    pub ink_ghost: f32,

    /// Deckle: the share of the sheet its edge thins over.
    pub edge: f32,
    /// How much each sheet's brightness varies, either way.
    pub tint_spread: f32,
    pub opacity: f32,
    /// How much darker the paper is on the roll.
    pub wound_shade: f32,
}

impl Default for FoldMeshParams {
    fn default() -> Self {
        FoldMeshParams {
            count: 12.0,
            sheet_width: 0.42,
            sheet_length: 0.42,
            aspect: 1.0,
            size_jitter: 0.18,
            thickness: 0.0008,
            progress: 1.0,
            fold_gain: 1.0,
            hinge: 0.02,
            stage_ease: 1.0,
            fold_stagger: 0.35,
            payout: 0.5,
            core: 0.03,
            paper: 0.0006,
            curl: 0.35,
            spool_climb: 1.0,
            spin: 0.0,
            travel: 0.0,
            spread: 1.2,
            stretch: 1.6,
            lift: 1.2,
            lift_jitter: 0.5,
            radius: 3.5,
            radius_jitter: 0.12,
            arc: std::f32::consts::TAU,
            arc_phase: 0.0,
            pitch: 0.0,
            yaw: 0.0,
            yaw_jitter: 0.5,
            roll: 0.0,
            roll_jitter: 0.35,
            bob: 0.09,
            bob_rate: 2.1,
            tumble: 0.0,
            reveal: 1.0,
            reveal_spread: 0.3,
            ambient: 0.45,
            wrap: 0.35,
            transmit: 0.55,
            transmit_power: 6.0,
            sheen: 0.25,
            gloss: 24.0,
            grain: 0.5,
            grain_scale: 55.0,
            grain_angle: 0.2,
            grain_aniso: 9.0,
            fleck: 0.3,
            laid: 0.16,
            laid_pitch: 42.0,
            chain_pitch: 1.6,
            crease_glow: 0.5,
            crease_dark: 0.35,
            crease_sharp: 1.6,
            ink: 0.0,
            ink_rows: 14.0,
            ink_cols: 5.0,
            ink_fill: 0.8,
            ink_weight: 0.07,
            ink_margin: 0.08,
            ink_seed: 3.7,
            ink_ghost: 0.35,
            edge: 0.02,
            tint_spread: 0.06,
            opacity: 1.0,
            wound_shade: 0.35,
        }
    }
}

/// The reference's `foldMeshParams()`: every setting at its default.
pub fn fold_mesh_params() -> FoldMeshParams {
    FoldMeshParams::default()
}

/// The five default colours: the sheet, its shaded side, the light coming through it, the ink
/// and the crease.
pub fn fold_mesh_colors() -> [Vec3; 5] {
    ["#efe7d6", "#b6a992", "#ffe9bd", "#241d18", "#fffaf0"].map(|h| hex(h).unwrap_or(Vec3::ONE))
}

/// What a fold mesh is made with.
#[derive(Clone, Copy, Debug)]
pub struct FoldMeshOptions {
    pub pattern: FoldPattern,
    pub layout: FoldLayout,
    /// Sheets in the pool.
    pub capacity: usize,
    /// The grid across the sheet. A crease is only as sharp as the grid: 24 is a crane; a scroll
    /// wants 12 across and 48 along.
    pub segments: usize,
    /// The grid along the sheet (`None`: as `segments`). `Unroll` spends nearly everything here.
    pub segments_v: Option<usize>,
    /// Draw order against other see-through shapes (the reference's renderOrder).
    pub render_order: f32,
    pub name: &'static str,
}

impl Default for FoldMeshOptions {
    fn default() -> Self {
        FoldMeshOptions { pattern: FoldPattern::Crane, layout: FoldLayout::Line, capacity: 32, segments: 20, segments_v: None, render_order: 4.0, name: "FoldMesh" }
    }
}

/// A flock of folding sheets.
pub struct FoldMesh {
    shape: ShapeId,
    /// Sheets in the pool.
    pub capacity: usize,
    /// The pattern last loaded by name.
    pub pattern: FoldPattern,
    /// The seed of the last `roll`.
    pub seed: f32,
    nx: usize,
    nz: usize,
    layout: FoldLayout,
    unroll: bool,
    visible: bool,
    shown: bool,
    live_sheets: usize,
    crease_count: usize,
    crease_line: [Vec4; MAX_CREASES],
    crease_fold: [Vec4; MAX_CREASES],
    crease_gate: [Vec4; MAX_CREASES],
    colors: [Vec3; 5],
    origin: Vec3,
    direction: Vec3,
    side: Vec3,
    up: Vec3,
    length: f32,
    /// Each sheet's rolls: (lateral, along, lift, size) and (bearing, phase, tint, stagger).
    dice: Vec<[f32; 4]>,
    dice_b: Vec<[f32; 4]>,
    /// The mesh holds the sheets shown and their dice: rebuilt when either changes.
    stale: bool,
    drawn: usize,
}

impl FoldMesh {
    pub fn new(fx: &mut Fx, options: FoldMeshOptions) -> Self {
        let capacity = options.capacity.max(1);
        let nx = options.segments.max(1);
        let nz = options.segments_v.unwrap_or(options.segments).max(1);
        // Paper, not light: blended, and it writes depth so the flaps of a sheet and the sheets of
        // a flock hide each other properly (the reference's transparent + depthWrite).
        let mut desc = shape_desc::<FoldMeshU>(options.name, fold_mesh(nx, nz, &[[0.0; 4]], &[[0.0; 4]]), "vfx/fold_mesh.wesl", include_str!("fold_mesh.wesl"), FxBlend::Blend, true);
        desc.double_sided = true;
        desc.depth_write = true;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        let mut mesh = FoldMesh {
            shape,
            capacity,
            pattern: options.pattern,
            seed: 0.0,
            nx,
            nz,
            layout: options.layout,
            unroll: false,
            visible: true,
            shown: false,
            live_sheets: 0,
            crease_count: 0,
            crease_line: [Vec4::new(0.0, 0.0, 0.0, 1.0); MAX_CREASES],
            crease_fold: [Vec4::new(0.0, 0.0, 1.0, 1.0); MAX_CREASES],
            crease_gate: [Vec4::new(0.0, 0.0, -9.0, 9.0); MAX_CREASES],
            colors: fold_mesh_colors(),
            origin: Vec3::ZERO,
            direction: Vec3::Z,
            side: Vec3::X,
            up: Vec3::Y,
            length: 1.0,
            dice: vec![[0.0; 4]; capacity],
            dice_b: vec![[0.0; 4]; capacity],
            stale: true,
            drawn: 0,
        };
        mesh.set_pattern(options.pattern);
        mesh.roll(fx, 0.0);
        mesh
    }

    /// The flock's shape, for a spell that wants to steer it itself.
    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    /// Sheets drawn on the last update (for `Ability::instance_count`).
    pub fn count(&self) -> usize {
        self.live_sheets
    }

    /// One, however many sheets.
    pub fn draw_calls(&self) -> usize {
        1
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    /// Shows or hides the whole flock, whatever `update` decides.
    pub fn set_visible(&mut self, fx: &mut Fx, visible: bool) -> &mut Self {
        self.visible = visible;
        fx.shapes.get_mut(self.shape).visible = self.visible && self.shown;
        self
    }

    /// Where the flock stands.
    pub fn layout(&self) -> FoldLayout {
        self.layout
    }

    pub fn set_layout(&mut self, layout: FoldLayout) -> &mut Self {
        self.layout = layout;
        self
    }

    /// Loads a pattern's crease table (and switches between folding and unrolling). Free to call
    /// every frame.
    pub fn set_pattern(&mut self, pattern: FoldPattern) -> &mut Self {
        self.set_creases(&crease_pattern(pattern));
        self.pattern = pattern;
        self.unroll = pattern == FoldPattern::Unroll;
        self
    }

    /// Loads a crease table of the spell's own (the first [`MAX_CREASES`] of it). The mode stays
    /// as the last named pattern left it.
    pub fn set_creases(&mut self, table: &[Crease]) -> &mut Self {
        let n = table.len().min(MAX_CREASES);
        for i in 0..MAX_CREASES {
            if i >= n {
                self.crease_fold[i] = Vec4::new(0.0, 0.0, 1.0, 1.0);
                continue;
            }
            let c = &table[i];
            let len = c.dir[0].hypot(c.dir[1]);
            let len = if len > 0.0 { len } else { 1.0 };
            self.crease_line[i] = Vec4::new(c.o[0], c.o[1], c.dir[0] / len, c.dir[1] / len);
            self.crease_fold[i] = Vec4::new(c.turns, c.t0, c.t1, c.hinge);
            self.crease_gate[i] = match c.gate {
                Some(g) => {
                    let gl = g[0].hypot(g[1]);
                    let gl = if gl > 0.0 { gl } else { 1.0 };
                    Vec4::new(g[0] / gl, g[1] / gl, c.span[0], c.span[1])
                }
                None => Vec4::new(0.0, 0.0, -9.0, 9.0),
            };
        }
        self.crease_count = n;
        self
    }

    /// The five colours: the sheet, its shaded side, the light coming through it, the ink, the
    /// crease.
    pub fn set_colors(&mut self, paper: Vec3, shade: Vec3, transmit: Vec3, ink: Vec3, crease: Vec3) -> &mut Self {
        self.colors = [paper, shade, transmit, ink, crease];
        self
    }

    /// The cast's frame: call it every frame. The sheets' up is `direction × side`, so with a
    /// cast's own side (direction × up) they'd hang under the floor: pass `-c.side`.
    pub fn set_basis(&mut self, origin: Vec3, direction: Vec3, side: Vec3, length: f32) -> &mut Self {
        self.origin = origin;
        self.direction = direction;
        self.side = side;
        self.up = direction.cross(side).normalize_or_zero();
        if self.up.length_squared() < 0.5 {
            self.up = Vec3::Y;
        }
        self.length = length.max(0.01);
        self
    }

    /// Rolls the sheets' dice again: where each sits across and along the lane, how high, how
    /// big, its bearing, its bob's phase, its tint and its place in the fold's stagger. Call it
    /// from `on_spawn` only.
    pub fn roll(&mut self, fx: &mut Fx, seed: f32) -> &mut Self {
        self.seed = seed;
        for i in 0..self.capacity {
            for k in 0..4 {
                self.dice[i][k] = fx.rand();
            }
            for k in 0..4 {
                self.dice_b[i][k] = fx.rand();
            }
        }
        self.stale = true;
        self
    }

    /// Hides the flock, ready for the next cast.
    pub fn reset(&mut self, fx: &mut Fx) -> &mut Self {
        self.live_sheets = 0;
        self.shown = false;
        fx.shapes.get_mut(self.shape).visible = false;
        self
    }

    /// Gives the shader this frame's settings. (The reference's first argument, a clock, is
    /// unused there: the sheets stand on the shared time and fold on `progress`.)
    pub fn update(&mut self, fx: &mut Fx, p: &FoldMeshParams) {
        let count = (p.count.round().max(0.0) as usize).min(self.capacity);
        self.live_sheets = count;
        self.shown = count > 0 && p.opacity > 0.0 && p.sheet_width > 0.0 && p.sheet_length > 0.0;
        let shader_intensity = fx.g.shader_intensity;

        let shape = fx.shapes.get_mut(self.shape);
        shape.visible = self.visible && self.shown;
        if count > 0 && (self.stale || count != self.drawn) {
            shape.set_mesh(fold_mesh(self.nx, self.nz, &self.dice[..count], &self.dice_b[..count]));
            self.stale = false;
            self.drawn = count;
        }

        FoldMeshU {
            origin: self.origin,
            forward: self.direction,
            side: self.side,
            up: self.up,
            color_paper: self.colors[0],
            color_shade: self.colors[1],
            color_transmit: self.colors[2],
            color_ink: self.colors[3],
            color_crease: self.colors[4],
            // The aspect multiplies the across axis.
            sheet_size: Vec2::new(p.sheet_width * p.aspect, p.sheet_length),
            seed: self.seed,
            mode: if self.unroll { 1.0 } else { 0.0 },
            length: self.length,
            layout: match self.layout {
                FoldLayout::Line => 0.0,
                FoldLayout::Zone => 1.0,
                FoldLayout::Single => 2.0,
            },
            count: count as f32,
            travel: p.travel,
            spread: p.spread,
            stretch: p.stretch,
            lift: p.lift,
            lift_jitter: p.lift_jitter,
            radius: p.radius,
            radius_jitter: p.radius_jitter,
            arc: p.arc,
            arc_phase: p.arc_phase,
            pitch: p.pitch,
            yaw: p.yaw,
            yaw_jitter: p.yaw_jitter,
            roll: p.roll,
            roll_jitter: p.roll_jitter,
            bob: p.bob,
            bob_rate: p.bob_rate,
            tumble: p.tumble,
            size_jitter: p.size_jitter,
            spread_stagger: p.fold_stagger,
            reveal: p.reveal,
            reveal_spread: p.reveal_spread,
            progress: p.progress,
            fold_gain: p.fold_gain,
            hinge: p.hinge,
            stage_ease: p.stage_ease,
            thickness: p.thickness,
            crease_count: self.crease_count as f32,
            payout: p.payout,
            core: p.core,
            paper: p.paper,
            curl: p.curl,
            spool_climb: p.spool_climb,
            spin: p.spin,
            shader_intensity,
            ambient: p.ambient,
            wrap: p.wrap,
            transmit: p.transmit,
            transmit_power: p.transmit_power,
            sheen: p.sheen,
            gloss: p.gloss,
            grain: p.grain,
            grain_scale: p.grain_scale,
            grain_angle: p.grain_angle,
            grain_aniso: p.grain_aniso,
            fleck: p.fleck,
            laid: p.laid,
            laid_pitch: p.laid_pitch,
            chain_pitch: p.chain_pitch,
            crease_glow: p.crease_glow,
            crease_dark: p.crease_dark,
            crease_sharp: p.crease_sharp,
            ink: p.ink,
            ink_rows: p.ink_rows,
            ink_cols: p.ink_cols,
            ink_fill: p.ink_fill,
            ink_weight: p.ink_weight,
            ink_margin: p.ink_margin,
            ink_seed: p.ink_seed,
            ink_ghost: p.ink_ghost,
            edge: p.edge,
            tint_spread: p.tint_spread,
            opacity: p.opacity,
            wound_shade: p.wound_shade,
            cutout: 0.0,
            crease_line: self.crease_line,
            crease_fold: self.crease_fold,
            crease_gate: self.crease_gate,
        }
        .set(shape);
    }

    /// Where sheet `index` stands, in cast space: the shader's placement (not its fold), for
    /// hanging a light, a burst or an emitter on a sheet. `p`: what `update` is given.
    pub fn sheet_point(&self, index: usize, p: &FoldMeshParams) -> Vec3 {
        let i = index.min(self.capacity - 1);
        let d = self.dice[i];
        let b0 = self.dice_b[i][0];
        let count = (p.count.round().max(1.0) as usize).min(self.capacity) as f32;
        let mut out = match self.layout {
            FoldLayout::Zone => {
                let bearing = p.arc_phase + (index as f32 + 0.5) / count * p.arc + (b0 - 0.5) * 0.35 * (p.arc / count);
                let r = p.radius * (1.0 + (d[0] - 0.5) * 2.0 * p.radius_jitter);
                self.origin + self.side * (bearing.cos() * r) + self.direction * (bearing.sin() * r)
            }
            FoldLayout::Single => self.origin + self.direction * (p.travel * self.length),
            FoldLayout::Line => {
                let along = p.travel * self.length + (d[1] - 0.5) * 2.0 * p.stretch;
                self.origin + self.direction * along + self.side * ((d[0] - 0.5) * 2.0 * p.spread)
            }
        };
        out += self.up * (p.lift + (d[2] - 0.5) * 2.0 * p.lift_jitter);
        out
    }

    /// Where the spool of sheet `index` is, in cast space (`Unroll` only): the roll climbs as the
    /// paper pays out, so this is where dust comes off and where a light wants to be.
    pub fn spool_point(&self, index: usize, p: &FoldMeshParams) -> Vec3 {
        let out = self.sheet_point(index, p);
        let payout = saturate(p.payout);
        let climb = saturate(p.spool_climb);
        let kappa = p.curl;
        let a = payout * p.sheet_length;
        // The shader's arc, with its guard.
        let run = if kappa.abs() > 1e-3 { (kappa * a).sin() / kappa } else { a };
        let axis = if self.layout == FoldLayout::Zone { self.up } else { self.direction };
        out + axis * (run * climb)
    }
}

/// The sheets' grids in one mesh: each vertex's place on its unfolded sheet (-0.5..0.5) as its
/// uv, and its sheet's dice and slot.
fn fold_mesh(nx: usize, nz: usize, dice: &[[f32; 4]], dice_b: &[[f32; 4]]) -> Mesh {
    let sheets = dice.len();
    let per = (nx + 1) * (nz + 1);
    let mut uvs = Vec::with_capacity(sheets * per);
    let mut fx0 = Vec::with_capacity(sheets * per);
    let mut fx1 = Vec::with_capacity(sheets * per);
    let mut fx2 = Vec::with_capacity(sheets * per);
    let mut indices = Vec::with_capacity(sheets * nx * nz * 6);
    for s in 0..sheets {
        let base = (s * per) as u32;
        for j in 0..=nz {
            for i in 0..=nx {
                uvs.push([i as f32 / nx as f32 - 0.5, j as f32 / nz as f32 - 0.5]);
                fx0.push(dice[s]);
                fx1.push(dice_b[s]);
                fx2.push([s as f32, 0.0, 0.0, 0.0]);
            }
        }
        for j in 0..nz {
            for i in 0..nx {
                let a = base + (j * (nx + 1) + i) as u32;
                let b = a + 1;
                let c = a + nx as u32 + 1;
                let d = c + 1;
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    // The shader places every vertex: the positions are only there because a mesh has them.
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; sheets * per]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(ATTRIBUTE_FX[0], fx0);
    mesh.insert_attribute(ATTRIBUTE_FX[1], fx1);
    mesh.insert_attribute(ATTRIBUTE_FX[2], fx2);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fan_turns_once_then_twice_the_other_way() {
        let fan = fan_creases(4, 0.5);
        assert_eq!(fan.len(), 4);
        assert_eq!(fan[0].turns, 0.5);
        assert_eq!(fan[1].turns, -1.0);
        assert_eq!(fan[2].turns, 1.0);
        assert!((fan[0].o[0] + 0.3).abs() < 1e-6);
        assert!((fan[3].t1 - 0.875).abs() < 1e-6);
        assert_eq!(fan_creases(40, 0.5).len(), MAX_CREASES);
    }

    #[test]
    fn the_mesh_has_a_grid_for_each_sheet() {
        let mesh = fold_mesh(4, 6, &[[0.5; 4]; 3], &[[0.5; 4]; 3]);
        assert_eq!(mesh.count_vertices(), 3 * 5 * 7);
        assert_eq!(mesh.indices().unwrap().len(), 3 * 4 * 6 * 6);
    }

    #[test]
    fn the_uniforms_fit_a_shape() {
        assert!(FoldMeshU::layout().slots <= crate::uniforms::SLOTS);
    }
}
