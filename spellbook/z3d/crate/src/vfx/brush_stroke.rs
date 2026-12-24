//! A loaded brush (the reference's `BrushStroke`): brush marks with brush dynamics. A pressure
//! curve that swells and lifts, ink that pools where the brush slows or turns, an edge that wicks
//! into the paper, and a dry tail that comes apart into separate streaks, because every bristle
//! is drawn by itself and runs out of ink by itself. One shape for every stroke and bristle.
//!
//! A spell owns one: made in its `new`, its strokes laid out and [`BrushStroke::update`] called
//! every frame, [`BrushStroke::reset`] in `on_destroy`.
//!
//! ```ignore
//! let mut brush = BrushStroke::new(fx, BrushStrokeOptions { strokes: 3, bristles: 24, ..default() });
//! // on_spawn
//! brush.roll(fx, seed);
//! // every frame
//! brush.stroke(0).curve(p0, p1, p2, p3).pressure(0.12, 1.0, 0.8, 0.02).ink(9.0).timing(0.0, 1.0);
//! brush.update(fx, &BrushStrokeParams { width: s.width, progress, ..default() });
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

/// How the bristles are packed into the ferrule: it decides where the dry streaks appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BrushTip {
    /// A flat brush: bristles in one rank across the width.
    #[default]
    Flat,
    /// A round brush: bristles on a golden-angle disc, so streaks split in depth too (it needs
    /// `ferrule_depth` above 0 to show).
    Round,
    /// A worn brush whose bristles have clumped into three tufts, with gaps between.
    Split,
}

/// The tips' names, in order.
pub const BRUSH_TIP_NAMES: [&str; 3] = ["FLAT", "ROUND", "SPLIT"];

fx_uniforms! {
    pub struct BrushStrokeU {
        paper: Vec3,
        width: f32,
        depth: f32,
        ferrule_depth: f32,
        bristles: f32,
        bristle_width: f32,
        splay: f32,
        wobble: f32,
        fibre_scale: f32,
        flow_length: f32,
        flow_dwell: f32,
        speed_ref: f32,
        edge_starve: f32,
        load_jitter: f32,
        dry_band: f32,
        dry_thin: f32,
        skip_scale: f32,
        skip_soft: f32,
        skip_contrast: f32,
        pool_swell: f32,
        pool_curve: f32,
        pigment: f32,
        progress: f32,
        head_taper: f32,
        wet_length: f32,
        bleed: f32,
        fibre_edge: f32,
        dry_pigment: f32,
        wet_gain: f32,
        opacity: f32,
        fade: f32,
        lit: f32,
        back_lit: f32,
        ceiling: f32,
        soft_fade: f32,
        color_a: Vec3,
        color_b: Vec3,
        color_c: Vec3,
        color_d: Vec3,
        tint: f32,
        tint_density: f32,
        tint_jitter: f32,
    }
}

/// Everything [`BrushStroke::update`] takes, with the reference's defaults and units.
#[derive(Clone, Debug, PartialEq)]
pub struct BrushStrokeParams {
    /// Metres: the ferrule's half-width at pressure 1.
    pub width: f32,
    /// Metres: half-thickness through the paper's normal.
    pub depth: f32,
    /// Metres the bristles spread through that normal (round tips).
    pub ferrule_depth: f32,
    /// Over 1 the bristles overlap into a solid stroke, under 1 they separate.
    pub bristle_width: f32,
    /// How far the bristles fan out at full pressure, as a share.
    pub splay: f32,
    /// Metres each bristle wanders sideways.
    pub wobble: f32,
    /// Features per metre of that wander.
    pub fibre_scale: f32,
    /// The paper's normal (`None`: as `set_paper` left it).
    pub paper: Option<Vec3>,

    /// Multiplies every stroke's own load.
    pub ink_load: f32,
    /// Pigment laid per metre of travel, at pressure 1.
    pub flow_length: f32,
    /// More pigment per metre where the brush dwells.
    pub flow_dwell: f32,
    /// Metres per unit of the spine's parameter at which the brush is "at speed".
    pub speed_ref: f32,
    /// The load at the edge of the ferrule, as a share.
    pub edge_starve: f32,
    /// How much each bristle's load varies, either way.
    pub load_jitter: f32,
    /// Ink (metre-pigment) over which a bristle goes from wet to dry.
    pub dry_band: f32,
    /// A fully dry bristle's width, as a share.
    pub dry_thin: f32,
    /// Features per metre of the noise that lifts a dry bristle off the paper.
    pub skip_scale: f32,
    pub skip_soft: f32,
    /// Spreads that noise away from its middle.
    pub skip_contrast: f32,

    /// How much the stroke widens per unit of extra pigment.
    pub pool_swell: f32,
    /// Extra pigment per 1/metre of the spine's curvature.
    pub pool_curve: f32,
    /// Multiplies all the pigment.
    pub pigment: f32,

    /// 0 to 1 across the whole set of strokes: how much has been written.
    pub progress: f32,
    /// The share of the drawn length the moving head tapers over.
    pub head_taper: f32,
    /// Metres behind the head that still look wet.
    pub wet_length: f32,

    /// The share of a bristle's half-width its edge wicks over.
    pub bleed: f32,
    /// How rough that edge is.
    pub fibre_edge: f32,
    /// Density where a bristle is dry, as a share.
    pub dry_pigment: f32,
    /// More density in the wet band behind the head.
    pub wet_gain: f32,
    pub opacity: f32,
    /// The spell's own fade, 0 to 1.
    pub fade: f32,
    /// 0 flat pigment, 1 wrapped diffuse.
    pub lit: f32,
    /// The darkest that wrap gets.
    pub back_lit: f32,
    /// The brightest the ink gets (linear luminance).
    pub ceiling: f32,
    /// Metres over which it fades into what it touches.
    pub soft_fade: f32,
    /// Where in the colours a mark with no density sits.
    pub tint: f32,
    /// How far density moves it.
    pub tint_density: f32,
    /// How much each bristle's tint varies, either way.
    pub tint_jitter: f32,

    /// The palest, wicked edge.
    pub color_wash: Vec3,
    pub color_body: Vec3,
    /// Full-strength ink.
    pub color_ink: Vec3,
    /// Where it pooled.
    pub color_pool: Vec3,
}

impl Default for BrushStrokeParams {
    fn default() -> Self {
        let color = |h| hex(h).unwrap_or(Vec3::ZERO);
        BrushStrokeParams {
            width: 0.34,
            depth: 0.035,
            ferrule_depth: 0.0,
            bristle_width: 1.7,
            splay: 0.18,
            wobble: 0.012,
            fibre_scale: 2.4,
            paper: None,
            ink_load: 1.0,
            flow_length: 0.65,
            flow_dwell: 0.35,
            speed_ref: 12.0,
            edge_starve: 0.55,
            load_jitter: 0.35,
            dry_band: 2.6,
            dry_thin: 0.55,
            skip_scale: 3.4,
            skip_soft: 0.12,
            skip_contrast: 1.8,
            pool_swell: 0.45,
            pool_curve: 0.35,
            pigment: 1.0,
            progress: 1.0,
            head_taper: 0.05,
            wet_length: 0.9,
            bleed: 0.22,
            fibre_edge: 0.16,
            dry_pigment: 0.7,
            wet_gain: 0.3,
            opacity: 1.0,
            fade: 1.0,
            lit: 0.35,
            back_lit: 0.72,
            ceiling: 0.62,
            soft_fade: 0.12,
            tint: 0.04,
            tint_density: 0.82,
            tint_jitter: 0.08,
            color_wash: color("#b6a893"),
            color_body: color("#544a41"),
            color_ink: color("#1b1815"),
            color_pool: color("#070605"),
        }
    }
}

/// The reference's `brushStrokeParams()`: every setting at its default.
pub fn brush_stroke_params() -> BrushStrokeParams {
    BrushStrokeParams::default()
}

/// What a brush is made with.
#[derive(Clone, Copy, Debug)]
pub struct BrushStrokeOptions {
    /// Marks the brush can hold at once.
    pub strokes: usize,
    /// Bristles a mark: how finely the dry tail frays.
    pub bristles: usize,
    /// Segments along a spine.
    pub samples: usize,
    /// Vertices around the swept ellipse.
    pub sides: usize,
    pub tip: BrushTip,
    pub name: &'static str,
}

impl Default for BrushStrokeOptions {
    fn default() -> Self {
        BrushStrokeOptions { strokes: 6, bristles: 14, samples: 40, sides: 6, tip: BrushTip::Flat, name: "BrushStroke" }
    }
}

/// One mark of the brush. A spell sets everything on it every frame.
#[derive(Clone, Debug)]
pub struct Stroke {
    pub index: usize,
    /// The spine: a cubic Bézier's four control points, in cast space.
    pub p0: Vec3,
    pub p1: Vec3,
    pub p2: Vec3,
    pub p3: Vec3,
    /// The pressure curve's control points (in ferrule half-widths).
    pub press_entry: f32,
    pub press_swell: f32,
    pub press_hold: f32,
    pub press_exit: f32,
    /// Where in the brush's `progress` this stroke is written.
    pub draw_start: f32,
    pub draw_span: f32,
    /// Ink in the ferrule, in metre-pigment: the metres of full-pressure stroke it can lay.
    pub load: f32,
    /// Set by `roll`: shifts this stroke's bristle noise.
    pub seed: f32,
    /// Left out entirely when false.
    pub active: bool,
    paper: Vec3,
}

impl Stroke {
    fn new(index: usize) -> Self {
        Stroke { index, p0: Vec3::ZERO, p1: Vec3::ZERO, p2: Vec3::ZERO, p3: Vec3::ZERO, press_entry: 0.15, press_swell: 1.0, press_hold: 0.85, press_exit: 0.05, draw_start: 0.0, draw_span: 1.0, load: 9.0, seed: 0.0, active: true, paper: Vec3::Y }
    }

    /// The spine as a cubic.
    pub fn curve(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3) -> &mut Self {
        self.p0 = p0;
        self.p1 = p1;
        self.p2 = p2;
        self.p3 = p3;
        self
    }

    /// A stroke from `from` to `to`, bowed `bow` metres sideways in the paper's plane and lifted
    /// `lift` metres along its normal in the middle: one arc.
    pub fn line(&mut self, from: Vec3, to: Vec3, bow: f32, lift: f32) -> &mut Self {
        let mut dir = to - from;
        let span = dir.length();
        dir = if span > 1e-5 { dir / span } else { Vec3::Z };
        let mut side = dir.cross(self.paper);
        if side.length_squared() < 1e-8 {
            side = dir.cross(Vec3::Y);
        }
        if side.length_squared() < 1e-8 {
            side = Vec3::X;
        }
        side = side.normalize();
        let mid = side * bow + self.paper * lift;
        self.p0 = from;
        self.p3 = to;
        self.p1 = from.lerp(to, 1.0 / 3.0) + mid;
        self.p2 = from.lerp(to, 2.0 / 3.0) + mid;
        self
    }

    /// The pressure curve: `entry` and `exit` are met exactly, `swell` and `hold` pull at the
    /// body. A sumi stroke is about (0.12, 1.0, 0.8, 0.02); seal script (0.75, 0.9, 0.9, 0.7).
    pub fn pressure(&mut self, entry: f32, swell: f32, hold: f32, exit: f32) -> &mut Self {
        self.press_entry = entry;
        self.press_swell = swell;
        self.press_hold = hold;
        self.press_exit = exit;
        self
    }

    /// Metre-pigment in the ferrule. Less, and the tail frays sooner.
    pub fn ink(&mut self, load: f32) -> &mut Self {
        self.load = load;
        self
    }

    /// The window of the brush's `progress` this stroke is written in.
    pub fn timing(&mut self, start: f32, span: f32) -> &mut Self {
        self.draw_start = start;
        self.draw_span = span;
        self
    }

    /// How far this stroke has been written at `progress`, 0 to 1 of its own length.
    pub fn head(&self, progress: f32) -> f32 {
        ((progress - self.draw_start) / self.draw_span.max(1e-4)).clamp(0.0, 1.0)
    }

    /// The spine at `t`.
    pub fn point_at(&self, t: f32) -> Vec3 {
        let m = 1.0 - t;
        self.p0 * (m * m * m) + self.p1 * (3.0 * m * m * t) + self.p2 * (3.0 * m * t * t) + self.p3 * (t * t * t)
    }

    /// The spine's derivative at `t`: metres per unit of the parameter.
    pub fn derivative_at(&self, t: f32) -> Vec3 {
        let m = 1.0 - t;
        (self.p1 - self.p0) * (3.0 * m * m) + (self.p2 - self.p1) * (6.0 * m * t) + (self.p3 - self.p2) * (3.0 * t * t)
    }

    /// The pressure curve at `t`.
    pub fn pressure_at(&self, t: f32) -> f32 {
        let m = 1.0 - t;
        m * m * m * self.press_entry + 3.0 * m * m * t * self.press_swell + 3.0 * m * t * t * self.press_hold + t * t * t * self.press_exit
    }
}

/// A brush and the marks it's making.
pub struct BrushStroke {
    shape: ShapeId,
    pub strokes: usize,
    pub bristles: usize,
    pub samples: usize,
    pub sides: usize,
    /// Bristles in all: `strokes * bristles`.
    pub capacity: usize,
    /// The seed of the last `roll`.
    pub seed: f32,
    handles: Vec<Stroke>,
    live_strokes: usize,
    live_instances: usize,
    paper: Vec3,
    tip: BrushTip,
    colors: [Vec3; 4],
    /// The last settings `update` took.
    p: BrushStrokeParams,
    /// Each bristle's place in the ferrule and its dice: across, through, load, seed.
    brush: Vec<[f32; 4]>,
    /// What the mesh was last built from: six vec4s a bristle.
    drawn: Vec<[f32; 4]>,
}

impl BrushStroke {
    pub fn new(fx: &mut Fx, options: BrushStrokeOptions) -> Self {
        let strokes = options.strokes.max(1);
        let bristles = options.bristles.max(1);
        let samples = options.samples.max(2);
        let sides = options.sides.max(3);
        let capacity = strokes * bristles;
        let mut desc = shape_desc::<BrushStrokeU>(options.name, brush_mesh(samples, sides, &[[0.0; 4]; 6]), "vfx/brush_stroke.wesl", include_str!("brush_stroke.wesl"), FxBlend::Blend, true);
        desc.reads_depth = true;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        let defaults = BrushStrokeParams::default();
        let mut brush = BrushStroke {
            shape,
            strokes,
            bristles,
            samples,
            sides,
            capacity,
            seed: 0.0,
            handles: (0..strokes).map(Stroke::new).collect(),
            live_strokes: strokes,
            live_instances: 0,
            paper: Vec3::Y,
            tip: options.tip,
            colors: [defaults.color_wash, defaults.color_body, defaults.color_ink, defaults.color_pool],
            p: defaults,
            brush: vec![[0.0; 4]; capacity],
            drawn: Vec::new(),
        };
        brush.roll(fx, 0.0);
        brush.retip(options.tip);
        brush
    }

    /// The brush's shape, for a spell that wants to steer it itself.
    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    /// One, however many strokes and bristles.
    pub fn draw_calls(&self) -> usize {
        1
    }

    /// Bristles drawn on the last update (for `Ability::instance_count`).
    pub fn count(&self) -> usize {
        self.live_instances
    }

    /// Strokes the spell is using now.
    pub fn stroke_count(&self) -> usize {
        self.live_strokes
    }

    pub fn tip(&self) -> BrushTip {
        self.tip
    }

    /// How many of the strokes are written this cast (at most `strokes`).
    pub fn set_stroke_count(&mut self, n: usize) -> &mut Self {
        self.live_strokes = n.min(self.strokes);
        self
    }

    /// Stroke `i`, to lay out. Past the end gives the last one.
    pub fn stroke(&mut self, i: usize) -> &mut Stroke {
        let i = i.min(self.strokes - 1);
        &mut self.handles[i]
    }

    /// Stroke `i`, to read.
    pub fn stroke_at(&self, i: usize) -> &Stroke {
        &self.handles[i.min(self.strokes - 1)]
    }

    /// The plane the writing lies in, as its normal: up for a stroke on the floor, the way it
    /// faces for writing that hangs in the air.
    pub fn set_paper(&mut self, normal: Vec3) -> &mut Self {
        self.paper = if normal.length_squared() < 1e-8 { Vec3::Y } else { normal.normalize() };
        for stroke in &mut self.handles {
            stroke.paper = self.paper;
        }
        self
    }

    /// The four colours: wicked edge, body, full ink, pooled (`None`: as the ink).
    pub fn set_colors(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Option<Vec3>) -> &mut Self {
        self.colors = [a, b, c, d.unwrap_or(c)];
        self
    }

    /// Rolls the bristles' dice again (how much ink each starts with next to its neighbours,
    /// and where its contact noise sits). Call it from `on_spawn` only.
    pub fn roll(&mut self, fx: &mut Fx, seed: f32) -> &mut Self {
        self.seed = seed;
        for bristle in &mut self.brush {
            bristle[2] = fx.rand();
            bristle[3] = fx.rand();
        }
        // From the seed, so the same seed writes the same strokes.
        for (s, stroke) in self.handles.iter_mut().enumerate() {
            stroke.seed = ((seed * 0.618_033_988_7 + s as f32 * 0.754_877_666_2) % 1.0) * 100.0;
        }
        self
    }

    /// Lays the bristles out in the ferrule.
    pub fn retip(&mut self, tip: BrushTip) -> &mut Self {
        self.tip = tip;
        let n = self.bristles;
        for b in 0..n {
            let mut through = 0.0;
            let across = match tip {
                BrushTip::Round => {
                    // Vogel's spiral: fills a disc with no clumps and no preferred axis.
                    let r = ((b as f32 + 0.5) / n as f32).sqrt();
                    let a = b as f32 * 2.399_963_2;
                    through = r * a.sin();
                    r * a.cos()
                }
                BrushTip::Split => {
                    let tufts = 3usize;
                    let per = n.div_ceil(tufts).max(1);
                    let tuft = (b / per).min(tufts - 1);
                    let within = if per > 1 { ((b % per) as f32 / (per - 1) as f32 - 0.5) * 2.0 } else { 0.0 };
                    // Much narrower than a tuft's share of the ferrule: the paper between the
                    // tufts is what makes a split brush.
                    ((tuft as f32 + 0.5) / tufts as f32 - 0.5) * 2.0 + within * (0.42 / tufts as f32)
                }
                BrushTip::Flat => {
                    if n > 1 { ((b as f32 + 0.5) / n as f32 - 0.5) * 2.0 } else { 0.0 }
                }
            };
            for s in 0..self.strokes {
                let bristle = &mut self.brush[s * n + b];
                bristle[0] = across;
                bristle[1] = through;
            }
        }
        self
    }

    /// Hides the brush, ready for the next cast.
    pub fn reset(&mut self, fx: &mut Fx) -> &mut Self {
        self.live_instances = 0;
        self.live_strokes = self.strokes;
        fx.shapes.get_mut(self.shape).visible = false;
        for stroke in &mut self.handles {
            stroke.active = true;
            stroke.p0 = Vec3::ZERO;
            stroke.p1 = Vec3::ZERO;
            stroke.p2 = Vec3::ZERO;
            stroke.p3 = Vec3::ZERO;
            stroke.timing(0.0, 1.0);
        }
        self
    }

    /// Gives the shader this frame's settings and strokes. (The reference's first argument, a
    /// clock, is unused there: the only thing that moves a mark is `progress`.)
    pub fn update(&mut self, fx: &mut Fx, params: &BrushStrokeParams) {
        self.p = params.clone();
        let p = params;
        if let Some(paper) = p.paper {
            self.paper = if paper.length_squared() < 1e-8 { Vec3::Y } else { paper.normalize() };
            for stroke in &mut self.handles {
                stroke.paper = self.paper;
            }
        }
        self.colors = [p.color_wash, p.color_body, p.color_ink, p.color_pool];

        // Every bristle of every stroke in use. A stroke that isn't active keeps its place
        // (its bristles' dice live there) with its draw window pushed past the end of the clock.
        let n = self.bristles;
        let mut data = Vec::with_capacity(self.live_strokes * n * 6);
        let mut live = 0;
        for s in 0..self.live_strokes {
            let stroke = &self.handles[s];
            let parked = !stroke.active;
            for b in 0..n {
                data.push(stroke.p0.extend(stroke.press_entry).to_array());
                data.push(stroke.p1.extend(stroke.press_swell).to_array());
                data.push(stroke.p2.extend(stroke.press_hold).to_array());
                data.push(stroke.p3.extend(stroke.press_exit).to_array());
                data.push([if parked { 1e4 } else { stroke.draw_start }, stroke.draw_span.max(1e-4), stroke.seed, stroke.load * p.ink_load]);
                data.push(self.brush[s * n + b]);
            }
            if !parked {
                live = (s + 1) * n;
            }
        }
        data.truncate(live * 6);
        self.live_instances = live;

        let shape = fx.shapes.get_mut(self.shape);
        shape.visible = live > 0 && p.opacity > 0.0 && p.fade > 0.0 && p.width > 0.0;
        // The mesh carries the strokes: rebuilt only when one of them changed.
        if live > 0 && data != self.drawn {
            shape.set_mesh(brush_mesh(self.samples, self.sides, &data));
            self.drawn = data;
        }

        BrushStrokeU {
            paper: self.paper,
            width: p.width,
            depth: p.depth,
            ferrule_depth: p.ferrule_depth,
            bristles: self.bristles as f32,
            bristle_width: p.bristle_width,
            splay: p.splay,
            wobble: p.wobble,
            fibre_scale: p.fibre_scale,
            flow_length: p.flow_length,
            flow_dwell: p.flow_dwell,
            speed_ref: p.speed_ref,
            edge_starve: p.edge_starve,
            load_jitter: p.load_jitter,
            dry_band: p.dry_band,
            dry_thin: p.dry_thin,
            skip_scale: p.skip_scale,
            skip_soft: p.skip_soft,
            skip_contrast: p.skip_contrast,
            pool_swell: p.pool_swell,
            pool_curve: p.pool_curve,
            pigment: p.pigment,
            progress: p.progress,
            head_taper: p.head_taper,
            wet_length: p.wet_length,
            bleed: p.bleed,
            fibre_edge: p.fibre_edge,
            dry_pigment: p.dry_pigment,
            wet_gain: p.wet_gain,
            opacity: p.opacity,
            fade: p.fade,
            lit: p.lit,
            back_lit: p.back_lit,
            ceiling: p.ceiling,
            soft_fade: p.soft_fade,
            color_a: self.colors[0],
            color_b: self.colors[1],
            color_c: self.colors[2],
            color_d: self.colors[3],
            tint: p.tint,
            tint_density: p.tint_density,
            tint_jitter: p.tint_jitter,
        }
        .set(shape);
    }

    // The same cubic the shader draws, for hanging a light or an emitter on the brush.

    /// The spine of stroke `i` at `t`, in cast space.
    pub fn point_at(&self, i: usize, t: f32) -> Vec3 {
        self.stroke_at(i).point_at(t)
    }

    /// The unit tangent of stroke `i` at `t` (+z if it has none).
    pub fn tangent_at(&self, i: usize, t: f32) -> Vec3 {
        let d = self.stroke_at(i).derivative_at(t);
        if d.length_squared() < 1e-10 { Vec3::Z } else { d.normalize() }
    }

    /// How far stroke `i` has been written, 0 to 1 of its own length.
    pub fn head_of(&self, i: usize) -> f32 {
        self.stroke_at(i).head(self.p.progress)
    }

    /// Where the brush is now on stroke `i`.
    pub fn tip_point(&self, i: usize) -> Vec3 {
        self.point_at(i, self.head_of(i))
    }

    /// The pressure curve of stroke `i` at `t`.
    pub fn pressure_of(&self, i: usize, t: f32) -> f32 {
        self.stroke_at(i).pressure_at(t)
    }

    /// The half-width of stroke `i`'s mark at `t`, in metres.
    pub fn width_at(&self, i: usize, t: f32) -> f32 {
        self.pressure_of(i, t).max(0.0) * self.p.width
    }
}

/// The swept strips, one for each bristle: `data` holds six vec4s a bristle (the spine's four
/// control points with the pressure curve in their w, the stroke's numbers, the bristle's).
fn brush_mesh(samples: usize, sides: usize, data: &[[f32; 4]]) -> Mesh {
    let instances = data.len() / 6;
    let rings = samples + 1;
    let per = rings * sides;
    let mut positions = Vec::with_capacity(instances * per);
    let mut fx: [Vec<[f32; 4]>; 6] = std::array::from_fn(|_| Vec::with_capacity(instances * per));
    let mut indices = Vec::with_capacity(instances * samples * sides * 6);
    for n in 0..instances {
        let base = (n * per) as u32;
        for i in 0..rings {
            let u = i as f32 / samples as f32;
            for j in 0..sides {
                // Along the spine, and around the ellipse (the indices close the ring).
                positions.push([u, j as f32 / sides as f32, 0.0]);
                for (k, column) in fx.iter_mut().enumerate() {
                    column.push(data[n * 6 + k]);
                }
            }
        }
        for i in 0..samples {
            for j in 0..sides {
                let j1 = (j + 1) % sides;
                let a = base + (i * sides + j) as u32;
                let b = base + (i * sides + j1) as u32;
                let c = base + ((i + 1) * sides + j) as u32;
                let d = base + ((i + 1) * sides + j1) as u32;
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    for (k, column) in fx.into_iter().enumerate() {
        mesh.insert_attribute(ATTRIBUTE_FX[k], column);
    }
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_one_arc_bowed_in_the_paper_and_lifted_off_it() {
        let mut stroke = Stroke::new(0);
        stroke.line(Vec3::ZERO, Vec3::new(0.0, 0.0, 3.0), 0.5, 0.2);
        // side = dir × paper = z × y = -x.
        assert!((stroke.p1 - Vec3::new(-0.5, 0.2, 1.0)).length() < 1e-5);
        assert!((stroke.p2 - Vec3::new(-0.5, 0.2, 2.0)).length() < 1e-5);
        assert!((stroke.point_at(0.0) - stroke.p0).length() < 1e-6);
        assert!((stroke.point_at(1.0) - stroke.p3).length() < 1e-6);
    }

    #[test]
    fn the_mesh_has_a_closed_strip_for_each_bristle() {
        let data = vec![[1.0; 4]; 12];
        let mesh = brush_mesh(4, 6, &data);
        assert_eq!(mesh.count_vertices(), 2 * 5 * 6);
        assert_eq!(mesh.indices().unwrap().len(), 2 * 4 * 6 * 6);
    }
}
