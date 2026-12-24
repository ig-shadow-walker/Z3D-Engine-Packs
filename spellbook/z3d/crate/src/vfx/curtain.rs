//! Curtains (the reference's `vfx/Curtain`): vertical sheets of light in air with a travelling
//! ripple, as rain, aurora or shafts of light, in a rank, a ring or scattered over a disc, with
//! an optional floor under them that goes wet and takes a pool of light under each sheet.
//!
//! A sheet carries only dice (nine rolls each, made in [`Curtain::roll`]). Every metre (spacing,
//! width, height, lean, ripple) is read from [`CurtainParams`] each frame, so a standing curtain
//! follows its settings. Coverage and brightness fall off up a sheet on two curves of their own
//! (`alpha_*`, `emission_*`): they are meant to differ.
//!
//! ```ignore
//! // In a spell's `new`:
//! let veil = Curtain::new(fx, CurtainOptions { capacity: 12, mode: CurtainMode::Aurora, layout: CurtainLayout::Ring, floor: true, ..default() });
//! // In `on_spawn`:
//! veil.reset(fx);
//! veil.roll(fx, None);
//! veil.set_visible(true);
//! // Each frame:
//! veil.set_placement(centre, c.direction, Vec3::Y);
//! veil.update(fx, c.age, &CurtainParams { count: 9.0, radius: s.zone_radius, rise: c.u, ..default() });
//! // In `on_destroy`:
//! veil.reset(fx);
//! ```

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};

/// What the sheets look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CurtainMode {
    /// Streaks running down the face.
    Rain = 0,
    /// Banded in several hues, slow, with a coloured hem.
    #[default]
    Aurora = 1,
    /// A tapered shaft of light with gaps in the canopy and dust motes.
    Shaft = 2,
}

impl CurtainMode {
    /// From a setting's number (0 rain, 1 aurora, 2 shaft).
    pub fn from_number(n: f32) -> Self {
        match n.round() as i32 {
            0 => CurtainMode::Rain,
            2 => CurtainMode::Shaft,
            _ => CurtainMode::Aurora,
        }
    }
}

/// Where the sheets stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CurtainLayout {
    /// A rank side by side along the placement's `along`: a wall.
    #[default]
    Line = 0,
    /// Standing round a circle.
    Ring = 1,
    /// Scattered over a disc, each at its own bearing: light shafts.
    Scatter = 2,
}

impl CurtainLayout {
    /// From a setting's number (0 line, 1 ring, 2 scatter).
    pub fn from_number(n: f32) -> Self {
        match n.round() as i32 {
            1 => CurtainLayout::Ring,
            2 => CurtainLayout::Scatter,
            _ => CurtainLayout::Line,
        }
    }
}

/// The most sheets the floor lays pools under.
const FLOOR_SHEETS: usize = 32;

/// What a curtain is made with.
#[derive(Clone, Debug)]
pub struct CurtainOptions {
    /// The most sheets.
    pub capacity: usize,
    /// Quads across a sheet (the ripple lives here) and up it.
    pub segments_x: usize,
    pub segments_y: usize,
    pub mode: CurtainMode,
    pub layout: CurtainLayout,
    /// The wet, lit floor under the sheets.
    pub floor: bool,
    /// Where it's drawn among other transparent things at the same depth (the floor one before).
    pub render_order: f32,
    pub name: String,
}

impl Default for CurtainOptions {
    fn default() -> Self {
        CurtainOptions { capacity: 16, segments_x: 32, segments_y: 16, mode: CurtainMode::Aurora, layout: CurtainLayout::Line, floor: false, render_order: 8.0, name: "Curtain".into() }
    }
}

/// Everything a curtain reads each frame (the reference's `curtainParams()`): metres, seconds,
/// 0..1 shares; colours are linear RGB.
#[derive(Clone, Copy, Debug)]
pub struct CurtainParams {
    // The layout.
    /// Sheets drawn.
    pub count: f32,
    /// Metres between sheets (line).
    pub spacing: f32,
    /// Metres (ring, scatter).
    pub radius: f32,
    /// Metres of slop off each sheet's nominal place.
    pub scatter: f32,
    pub seed: f32,

    // A sheet's body.
    pub width: f32,
    /// As a share either way.
    pub width_jitter: f32,
    pub height: f32,
    pub height_jitter: f32,
    /// Metres the foot sits above the anchor's plane.
    pub base: f32,
    /// The width's factor at the head (under 1 for a shaft).
    pub taper: f32,
    /// Metres the head is pushed along the sheet's normal.
    pub lean: f32,
    pub lean_jitter: f32,
    /// 0..1: how far the curtain has risen, and how staggered that is across the sheets.
    pub rise: f32,
    pub rise_spread: f32,

    // The travelling ripple.
    pub ripple_amp: f32,
    /// Metres along the sheet, crest to crest.
    pub ripple_length: f32,
    /// Metres a second.
    pub ripple_speed: f32,
    /// The power of height: 0 rigid, more pins the foot.
    pub ripple_curve: f32,
    /// The second, longer fold.
    pub fold_amp: f32,
    pub fold_length: f32,
    pub fold_speed: f32,
    /// Metres of noise on top, its cycles a metre and its speed.
    pub ripple_noise: f32,
    pub ripple_noise_scale: f32,
    pub ripple_noise_speed: f32,
    /// Turns of phase between sheets.
    pub phase_spread: f32,

    // The two curves: coverage and radiance at the foot and the head, and the power between.
    pub alpha_base: f32,
    pub alpha_top: f32,
    pub alpha_curve: f32,
    pub emission_base: f32,
    pub emission_top: f32,
    pub emission_curve: f32,

    /// 0..1: how much coverage the sheet may have at all.
    pub body: f32,
    /// Feathering of the bottom, the top (shares of the height) and the sides.
    pub foot_fade: f32,
    pub head_fade: f32,
    pub edge_fade: f32,
    /// 0..1: how much seeing a sheet edge-on thickens it, and the least facing it's worked from.
    pub graze: f32,
    pub graze_floor: f32,
    /// Metres of fade against what it touches.
    pub soft_fade: f32,
    pub opacity: f32,
    pub glow: f32,
    /// 0..1: how far apart neighbouring sheets are tinted.
    pub tint_spread: f32,

    // Rain.
    /// Lanes a metre across the face.
    pub streak_density: f32,
    /// Streaks up a sheet.
    pub streak_repeat: f32,
    /// Sheet heights a second.
    pub streak_speed: f32,
    pub streak_speed_jitter: f32,
    /// 0..1 of a lane.
    pub streak_width: f32,
    /// 0..1 of a repeat: the trailing smear.
    pub streak_tail: f32,
    /// 0..1 of the lanes carry a streak.
    pub streak_duty: f32,
    /// The veil between the streaks.
    pub haze: f32,

    // Aurora.
    /// Cycles a metre of the rays, and their drift (Hz).
    pub ray_scale: f32,
    pub ray_speed: f32,
    pub ray_sharp: f32,
    /// Cycles a metre of the hue band, and its drift.
    pub band_scale: f32,
    pub band_speed: f32,
    /// 0..1 of the height: the coloured band along the bottom.
    pub hem: f32,

    // Shaft.
    /// 0..1 of the half-width: the soft core.
    pub core_width: f32,
    /// How much light the canopy stops (0..1), how soft its gaps are and their cycles a metre.
    pub canopy: f32,
    pub canopy_soft: f32,
    pub canopy_scale: f32,
    /// Dust motes: how bright, how many a metre, how big, how fast they settle.
    pub mote: f32,
    pub mote_scale: f32,
    pub mote_size: f32,
    pub mote_drift: f32,

    pub color_a: Vec3,
    pub color_b: Vec3,
    pub color_c: Vec3,
    pub color_hem: Vec3,
    pub color_core: Vec3,
    pub color_mote: Vec3,
    /// What the sheet covers with, apart from what it shines.
    pub color_body: Vec3,

    // The floor.
    /// Metres, the quad's whole extent, and the share of its half-extent it fades over.
    pub floor_size: f32,
    pub floor_fade: f32,
    /// 0..1: how wet the stone is, and how much that darkens it.
    pub wet: f32,
    pub wet_dark: f32,
    /// The reflection's strength, its ripple's cycles a metre and speed.
    pub sheen: f32,
    pub sheen_rough: f32,
    pub sheen_speed: f32,
    pub floor_fresnel: f32,
    /// The pools under the sheets: how strong, metres either side, the share of the sheet's
    /// half-width they run, metres of feather.
    pub pool: f32,
    pub pool_width: f32,
    pub pool_length: f32,
    pub pool_soft: f32,
    /// Impact rings: how strong, cells a metre, seconds a ring, metres it reaches and is wide.
    pub rings: f32,
    pub ring_scale: f32,
    pub ring_period: f32,
    pub ring_radius: f32,
    pub ring_width: f32,
    pub floor_opacity: f32,
    pub color_wet: Vec3,
    pub color_pool: Vec3,
    pub color_ring: Vec3,
}

impl Default for CurtainParams {
    fn default() -> Self {
        let color = |text: &str| hex(text).unwrap_or(Vec3::ONE);
        CurtainParams {
            count: 7.0,
            spacing: 1.4,
            radius: 5.0,
            scatter: 0.35,
            seed: 0.0,

            width: 4.0,
            width_jitter: 0.25,
            height: 5.0,
            height_jitter: 0.2,
            base: 0.0,
            taper: 1.0,
            lean: 0.6,
            lean_jitter: 0.5,
            rise: 1.0,
            rise_spread: 0.45,

            ripple_amp: 0.5,
            ripple_length: 3.2,
            ripple_speed: 1.1,
            ripple_curve: 1.2,
            fold_amp: 0.9,
            fold_length: 9.0,
            fold_speed: 0.45,
            ripple_noise: 0.18,
            ripple_noise_scale: 0.35,
            ripple_noise_speed: 0.15,
            phase_spread: 1.0,

            alpha_base: 1.0,
            alpha_top: 0.0,
            alpha_curve: 2.4,
            emission_base: 1.0,
            emission_top: 0.35,
            emission_curve: 0.7,

            body: 0.25,
            foot_fade: 0.03,
            head_fade: 0.25,
            edge_fade: 0.3,
            graze: 1.0,
            graze_floor: 0.12,
            soft_fade: 0.5,
            opacity: 1.0,
            glow: 1.2,
            tint_spread: 0.4,

            streak_density: 9.0,
            streak_repeat: 2.4,
            streak_speed: 1.6,
            streak_speed_jitter: 0.35,
            streak_width: 0.14,
            streak_tail: 0.09,
            streak_duty: 0.55,
            haze: 0.35,

            ray_scale: 0.9,
            ray_speed: 0.07,
            ray_sharp: 0.45,
            band_scale: 0.12,
            band_speed: 0.04,
            hem: 0.12,

            core_width: 0.45,
            canopy: 0.4,
            canopy_soft: 0.25,
            canopy_scale: 0.6,
            mote: 0.7,
            mote_scale: 2.2,
            mote_size: 0.06,
            mote_drift: 0.06,

            color_a: color("#5fffc0"),
            color_b: color("#3a9aff"),
            color_c: color("#c05fff"),
            color_hem: color("#ff5f9a"),
            color_core: color("#e8f0c0"),
            color_mote: color("#ffffff"),
            color_body: color("#101c2a"),

            floor_size: 18.0,
            floor_fade: 0.35,
            wet: 0.7,
            wet_dark: 0.55,
            sheen: 0.8,
            sheen_rough: 1.1,
            sheen_speed: 0.5,
            floor_fresnel: 1.4,
            pool: 1.0,
            pool_width: 1.6,
            pool_length: 1.0,
            pool_soft: 1.1,
            rings: 0.8,
            ring_scale: 0.55,
            ring_period: 0.9,
            ring_radius: 0.5,
            ring_width: 0.035,
            floor_opacity: 1.0,
            color_wet: color("#101c2a"),
            color_pool: color("#2a4258"),
            color_ring: color("#c8dcea"),
        }
    }
}

/// Every setting with its default (the reference's `curtainParams()`).
pub fn curtain_params() -> CurtainParams {
    CurtainParams::default()
}

fx_uniforms! {
    /// The sheets' shader's numbers (vfx/curtain.wesl).
    pub struct CurtainU {
        anchor: Vec3,
        axis_x: Vec3,
        axis_y: Vec3,
        axis_z: Vec3,
        layout: f32,
        count: f32,
        spacing: f32,
        radius: f32,
        scatter: f32,
        seed: f32,
        mode: f32,
        width: f32,
        width_jitter: f32,
        height: f32,
        height_jitter: f32,
        base: f32,
        taper: f32,
        lean: f32,
        lean_jitter: f32,
        rise: f32,
        rise_spread: f32,
        ripple_amp: f32,
        ripple_length: f32,
        ripple_speed: f32,
        ripple_curve: f32,
        fold_amp: f32,
        fold_length: f32,
        fold_speed: f32,
        ripple_noise: f32,
        ripple_noise_scale: f32,
        ripple_noise_speed: f32,
        phase_spread: f32,
        alpha_base: f32,
        alpha_top: f32,
        alpha_curve: f32,
        emission_base: f32,
        emission_top: f32,
        emission_curve: f32,
        body: f32,
        foot_fade: f32,
        head_fade: f32,
        edge_fade: f32,
        graze: f32,
        graze_floor: f32,
        soft_fade: f32,
        streak_density: f32,
        streak_repeat: f32,
        streak_speed: f32,
        streak_speed_jitter: f32,
        streak_width: f32,
        streak_tail: f32,
        streak_duty: f32,
        haze: f32,
        ray_scale: f32,
        ray_speed: f32,
        ray_sharp: f32,
        band_scale: f32,
        band_speed: f32,
        hem: f32,
        core_width: f32,
        canopy: f32,
        canopy_soft: f32,
        canopy_scale: f32,
        mote: f32,
        mote_scale: f32,
        mote_size: f32,
        mote_drift: f32,
        color_a: Vec3,
        color_b: Vec3,
        color_c: Vec3,
        color_hem: Vec3,
        color_core: Vec3,
        color_mote: Vec3,
        color_body: Vec3,
        tint_spread: f32,
        glow: f32,
        opacity: f32,
        global_glow: f32,
        shader_intensity: f32,
    }
}

fx_uniforms! {
    /// The floor's shader's numbers (vfx/curtain_floor.wesl).
    pub struct CurtainFloorU {
        anchor: Vec3,
        axis_x: Vec3,
        axis_y: Vec3,
        axis_z: Vec3,
        layout: f32,
        count: f32,
        spacing: f32,
        radius: f32,
        scatter: f32,
        seed: f32,
        floor_size: f32,
        floor_fade: f32,
        wet: f32,
        wet_dark: f32,
        sheen: f32,
        sheen_rough: f32,
        sheen_speed: f32,
        fresnel: f32,
        pool: f32,
        pool_width: f32,
        pool_length: f32,
        pool_soft: f32,
        rings: f32,
        ring_scale: f32,
        ring_period: f32,
        ring_radius: f32,
        ring_width: f32,
        color_wet: Vec3,
        color_pool: Vec3,
        color_ring: Vec3,
        floor_opacity: f32,
        sheet_half: f32,
        global_glow: f32,
        shader_intensity: f32,
        /// Each sheet's (disc radius, disc angle, bearing, jitter along), as the sheets carry them.
        sheet_dice: [Vec4; 32],
        /// Each sheet's jitter across, four to a vector.
        sheet_jitter: [Vec4; 8],
    }
}

/// One sheet's rolls, all 0..1: `a` = (disc radius, disc angle, bearing, jitter along),
/// `b` = (jitter across, width, height, lean), `seed` its phase, hue and reveal.
#[derive(Clone, Copy, Debug, Default)]
struct SheetDice {
    a: [f32; 4],
    b: [f32; 4],
    seed: f32,
}

/// `dice.len()` sheets as one mesh: a grid each (three.js's PlaneGeometry: rows from the top
/// down), carrying its sheet's dice and slot on every vertex.
fn curtain_mesh(dice: &[SheetDice], segments_x: usize, segments_y: usize) -> Mesh {
    let (sx, sy) = (segments_x.max(1), segments_y.max(1));
    let per = (sx + 1) * (sy + 1);
    let mut positions = Vec::with_capacity(dice.len() * per);
    let mut uvs = Vec::with_capacity(dice.len() * per);
    let mut a = Vec::with_capacity(dice.len() * per);
    let mut b = Vec::with_capacity(dice.len() * per);
    let mut c = Vec::with_capacity(dice.len() * per);
    let mut indices = Vec::with_capacity(dice.len() * sx * sy * 6);
    for (slot, d) in dice.iter().enumerate() {
        let first = (slot * per) as u32;
        for iy in 0..=sy {
            for ix in 0..=sx {
                let (u, v) = (ix as f32 / sx as f32, 1.0 - iy as f32 / sy as f32);
                positions.push([u - 0.5, v - 0.5, 0.0]);
                uvs.push([u, v]);
                a.push(d.a);
                b.push(d.b);
                c.push([d.seed, slot as f32, 0.0, 0.0]);
            }
        }
        for iy in 0..sy {
            for ix in 0..sx {
                let p0 = first + (ix + (sx + 1) * iy) as u32;
                let p1 = first + (ix + (sx + 1) * (iy + 1)) as u32;
                let p2 = first + (ix + 1 + (sx + 1) * (iy + 1)) as u32;
                let p3 = first + (ix + 1 + (sx + 1) * iy) as u32;
                indices.extend_from_slice(&[p0, p1, p3, p1, p2, p3]);
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(ATTRIBUTE_FX[0], a);
    mesh.insert_attribute(ATTRIBUTE_FX[1], b);
    mesh.insert_attribute(ATTRIBUTE_FX[2], c);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The floor's quad: its uv is all the shader reads.
fn floor_mesh() -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-0.5, 0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, -0.5, 0.0], [0.5, -0.5, 0.0]]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 1.0], [1.0, 1.0], [0.0, 0.0], [1.0, 0.0]]);
    // (Unread: a mesh with an effect attribute gets the layout shaders with their own vertex stage need.)
    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 4]);
    mesh.insert_indices(Indices::U32(vec![0, 2, 1, 2, 3, 1]));
    mesh
}

/// A curtain: a spell makes one in its `new`, rolls it at each cast and drives it every frame.
pub struct Curtain {
    capacity: usize,
    segments_x: usize,
    segments_y: usize,
    mode: CurtainMode,
    layout: CurtainLayout,
    sheets: ShapeId,
    floor: Option<ShapeId>,
    dice: Vec<SheetDice>,
    seed: f32,
    anchor: Vec3,
    axis_x: Vec3,
    axis_y: Vec3,
    axis_z: Vec3,
    visible: bool,
    /// Sheets drawn this frame.
    count: usize,
    /// Sheets in the mesh, and whether their dice have changed since it was built.
    built: usize,
    rolled: bool,
}

impl Curtain {
    pub fn new(fx: &mut Fx, options: CurtainOptions) -> Self {
        let capacity = options.capacity.max(1);
        let (segments_x, segments_y) = (options.segments_x.max(1), options.segments_y.max(1));
        let dice = vec![SheetDice::default(); capacity];

        // The floor first, so that it's drawn under the sheets.
        let floor = options.floor.then(|| {
            let mut desc = shape_desc::<CurtainFloorU>(format!("{}:floor", options.name), floor_mesh(), "vfx/curtain_floor.wesl", include_str!("curtain_floor.wesl"), FxBlend::Premultiplied, true);
            desc.reads_depth = true;
            desc.depth_bias = options.render_order - 1.0;
            let id = fx.shapes.add(desc);
            fx.shapes.get_mut(id).visible = false;
            id
        });

        let mut desc = shape_desc::<CurtainU>(format!("{}:sheets", options.name), curtain_mesh(&dice[..1], segments_x, segments_y), "vfx/curtain.wesl", include_str!("curtain.wesl"), FxBlend::Premultiplied, true);
        desc.reads_depth = true;
        desc.depth_bias = options.render_order;
        let sheets = fx.shapes.add(desc);
        fx.shapes.get_mut(sheets).visible = false;

        let mut curtain = Curtain {
            capacity,
            segments_x,
            segments_y,
            mode: options.mode,
            layout: options.layout,
            sheets,
            floor,
            dice,
            seed: 0.0,
            anchor: Vec3::ZERO,
            axis_x: Vec3::X,
            axis_y: Vec3::Y,
            axis_z: Vec3::Z,
            visible: true,
            count: 0,
            built: 1,
            rolled: false,
        };
        curtain.roll(fx, None);
        curtain
    }

    /// The most sheets it can draw.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// One, or two with the floor.
    pub fn draw_calls(&self) -> usize {
        if self.floor.is_some() { 2 } else { 1 }
    }

    /// Sheets drawn this frame.
    pub fn instance_count(&self) -> usize {
        self.count
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn mode(&self) -> CurtainMode {
        self.mode
    }

    /// Rain, aurora or shaft: it can change at any time.
    pub fn set_mode(&mut self, mode: CurtainMode) {
        self.mode = mode;
    }

    pub fn layout(&self) -> CurtainLayout {
        self.layout
    }

    /// Line, ring or scatter: it can change at any time, and the floor follows.
    pub fn set_layout(&mut self, layout: CurtainLayout) {
        self.layout = layout;
    }

    /// Places the curtain: `anchor` is its foot (cast space, metres), `along` the layout's +X
    /// (for a wall across a cast, the cast's side, not its direction), `up` the sheets' up axis
    /// (tilt it, towards the sun say, for slanted shafts).
    pub fn set_placement(&mut self, anchor: Vec3, along: Vec3, up: Vec3) {
        self.anchor = anchor;
        let ax = along.normalize_or_zero();
        let az = up.cross(ax).normalize_or_zero();
        let ay = ax.cross(az).normalize_or_zero();
        self.axis_x = ax;
        self.axis_y = ay;
        self.axis_z = az;
    }

    /// Rolls every sheet's dice again, from the cast's random numbers: at the start of a cast
    /// and nowhere else. `seed` is the cast's own number for the layout (rolled if `None`).
    pub fn roll(&mut self, fx: &mut Fx, seed: Option<f32>) {
        self.seed = match seed {
            Some(seed) => seed,
            None => fx.rand() * 100.0,
        };
        for d in &mut self.dice {
            d.a = [fx.rand(), fx.rand(), fx.rand(), fx.rand()];
            d.b = [fx.rand(), fx.rand(), fx.rand(), fx.rand()];
            d.seed = fx.rand();
        }
        self.rolled = true;
    }

    /// Hides it, ready for the next cast.
    pub fn reset(&mut self, fx: &mut Fx) {
        self.count = 0;
        self.visible = false;
        fx.shapes.get_mut(self.sheets).visible = false;
        if let Some(floor) = self.floor {
            fx.shapes.get_mut(floor).visible = false;
        }
    }

    /// Gives the shaders this frame's numbers. `now` (seconds since the cast began) is taken as
    /// the reference takes it: a curtain's motion rides the shared clock, so it doesn't restart
    /// with each cast.
    pub fn update(&mut self, fx: &mut Fx, _now: f32, p: &CurtainParams) {
        let count = (p.count.round().max(0.0) as usize).min(self.capacity);
        self.count = count;
        self.seed = p.seed;
        let g = fx.g;

        let shape = fx.shapes.get_mut(self.sheets);
        shape.visible = self.visible && count > 0;
        if count > 0 && (count != self.built || self.rolled) {
            shape.set_mesh(curtain_mesh(&self.dice[..count], self.segments_x, self.segments_y));
            self.built = count;
            self.rolled = false;
        }
        CurtainU {
            anchor: self.anchor,
            axis_x: self.axis_x,
            axis_y: self.axis_y,
            axis_z: self.axis_z,
            layout: self.layout as i32 as f32,
            count: count as f32,
            spacing: p.spacing,
            radius: p.radius,
            scatter: p.scatter,
            seed: self.seed,
            mode: self.mode as i32 as f32,
            width: p.width,
            width_jitter: p.width_jitter,
            height: p.height,
            height_jitter: p.height_jitter,
            base: p.base,
            taper: p.taper,
            lean: p.lean,
            lean_jitter: p.lean_jitter,
            rise: p.rise,
            // Under 1: at 1 every sheet would pop in at once or never appear.
            rise_spread: p.rise_spread.min(0.95),
            ripple_amp: p.ripple_amp,
            ripple_length: p.ripple_length,
            ripple_speed: p.ripple_speed,
            ripple_curve: p.ripple_curve,
            fold_amp: p.fold_amp,
            fold_length: p.fold_length,
            fold_speed: p.fold_speed,
            ripple_noise: p.ripple_noise,
            ripple_noise_scale: p.ripple_noise_scale,
            ripple_noise_speed: p.ripple_noise_speed,
            phase_spread: p.phase_spread,
            alpha_base: p.alpha_base,
            alpha_top: p.alpha_top,
            alpha_curve: p.alpha_curve,
            emission_base: p.emission_base,
            emission_top: p.emission_top,
            emission_curve: p.emission_curve,
            body: p.body,
            foot_fade: p.foot_fade,
            head_fade: p.head_fade,
            edge_fade: p.edge_fade,
            graze: p.graze,
            graze_floor: p.graze_floor,
            soft_fade: p.soft_fade,
            streak_density: p.streak_density,
            streak_repeat: p.streak_repeat,
            streak_speed: p.streak_speed,
            streak_speed_jitter: p.streak_speed_jitter,
            streak_width: p.streak_width,
            streak_tail: p.streak_tail,
            streak_duty: p.streak_duty,
            haze: p.haze,
            ray_scale: p.ray_scale,
            ray_speed: p.ray_speed,
            ray_sharp: p.ray_sharp,
            band_scale: p.band_scale,
            band_speed: p.band_speed,
            hem: p.hem,
            core_width: p.core_width,
            canopy: p.canopy,
            canopy_soft: p.canopy_soft,
            canopy_scale: p.canopy_scale,
            mote: p.mote,
            mote_scale: p.mote_scale,
            mote_size: p.mote_size,
            mote_drift: p.mote_drift,
            color_a: p.color_a,
            color_b: p.color_b,
            color_c: p.color_c,
            color_hem: p.color_hem,
            color_core: p.color_core,
            color_mote: p.color_mote,
            color_body: p.color_body,
            tint_spread: p.tint_spread,
            glow: p.glow,
            opacity: p.opacity,
            global_glow: g.glow,
            shader_intensity: g.shader_intensity,
        }
        .set(shape);

        let Some(floor) = self.floor else { return };
        let mut sheet_dice = [Vec4::ZERO; FLOOR_SHEETS];
        let mut sheet_jitter = [Vec4::ZERO; FLOOR_SHEETS / 4];
        for i in 0..FLOOR_SHEETS {
            let d = &self.dice[if i < self.capacity { i } else { 0 }];
            sheet_dice[i] = Vec4::from_array(d.a);
            sheet_jitter[i / 4][i % 4] = d.b[0];
        }
        let shape = fx.shapes.get_mut(floor);
        shape.visible = self.visible;
        CurtainFloorU {
            anchor: self.anchor,
            axis_x: self.axis_x,
            axis_y: self.axis_y,
            axis_z: self.axis_z,
            layout: self.layout as i32 as f32,
            count: count as f32,
            spacing: p.spacing,
            radius: p.radius,
            scatter: p.scatter,
            seed: self.seed,
            floor_size: p.floor_size,
            floor_fade: p.floor_fade,
            wet: p.wet,
            wet_dark: p.wet_dark,
            sheen: p.sheen,
            sheen_rough: p.sheen_rough,
            sheen_speed: p.sheen_speed,
            fresnel: p.floor_fresnel,
            pool: p.pool,
            pool_width: p.pool_width,
            pool_length: p.pool_length,
            pool_soft: p.pool_soft,
            rings: p.rings,
            ring_scale: p.ring_scale,
            ring_period: p.ring_period,
            ring_radius: p.ring_radius,
            ring_width: p.ring_width,
            color_wet: p.color_wet,
            color_pool: p.color_pool,
            color_ring: p.color_ring,
            floor_opacity: p.floor_opacity,
            // The pools follow the sheets' width as it is now.
            sheet_half: p.width * 0.5,
            global_glow: g.glow,
            shader_intensity: g.shader_intensity,
            sheet_dice,
            sheet_jitter,
        }
        .set(shape);
    }

    /// A point on sheet `index` (0 to count - 1), in cast space: where to hang an emitter.
    /// `across` is -1..1 over the sheet's width, `height` 0..1 up it. It's where the shader
    /// puts the sheet, without the travelling ripple (droplets should leave a clean line).
    /// `p` is what `update` was given.
    pub fn sheet_point(&self, index: usize, p: &CurtainParams, across: f32, height: f32) -> Vec3 {
        let n = (p.count.round().max(0.0) as usize).clamp(1, self.capacity);
        let slot = index.min(n - 1);
        let d = &self.dice[slot];
        let (ax, ay, az) = (self.axis_x, self.axis_y, self.axis_z);
        let tau = std::f32::consts::TAU;

        let (mut centre, along, norm);
        match self.layout {
            CurtainLayout::Ring => {
                let a = (slot as f32 + 0.5) / n as f32 * tau;
                norm = ax * a.cos() + az * a.sin();
                along = ax * -a.sin() + az * a.cos();
                centre = self.anchor + norm * p.radius;
            }
            CurtainLayout::Scatter => {
                let rr = p.radius * d.a[0].clamp(0.0, 1.0).sqrt();
                let aa = d.a[1] * tau;
                centre = self.anchor + ax * (aa.cos() * rr) + az * (aa.sin() * rr);
                let b = d.a[2] * tau;
                along = ax * b.cos() + az * b.sin();
                norm = along.cross(ay).normalize_or_zero();
            }
            CurtainLayout::Line => {
                centre = self.anchor + ax * ((slot as f32 - (n as f32 - 1.0) * 0.5) * p.spacing);
                along = ax;
                norm = az;
            }
        }
        centre += along * ((d.a[3] - 0.5) * p.scatter * 2.0) + norm * ((d.b[0] - 0.5) * p.scatter * 2.0);

        let hh = height.clamp(0.0, 1.0);
        let w = p.width * (1.0 + (d.b[1] - 0.5) * 2.0 * p.width_jitter) * (1.0 + (p.taper - 1.0) * hh);
        let tall = p.height * (1.0 + (d.b[2] - 0.5) * 2.0 * p.height_jitter);
        let lean = p.lean * (1.0 + (d.b[3] - 0.5) * 2.0 * p.lean_jitter);
        centre + along * (across * w * 0.5) + ay * (p.base + hh * tall) + norm * (lean * hh)
    }
}
