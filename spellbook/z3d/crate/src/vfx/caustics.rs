//! The net of light a water surface throws on the floor (the reference's `vfx/Caustics`): one
//! quad on the ground whose shader works the pattern out from a height field, so the pattern
//! and the water above it are the same thing seen twice.
//!
//! The height field is picked when the net is made ([`CausticSource`]): two drifting worley
//! lattices, the same swell, crest and ripples a [`LiquidSurface`] draws, or a WESL chunk of the
//! spell's own. So is the projector's falloff ([`CausticShape`]).
//!
//! ```ignore
//! // In a spell's `new`:
//! let water = LiquidSurface::new(fx, LiquidOptions { mode: LiquidMode::Wave, ..default() });
//! let net = Caustics::new(fx, CausticsOptions { source: CausticSource::Wave, shape: CausticShape::Disc, ..default() });
//! // Each frame, after `water.update`: one height field, two consumers.
//! net.bind_source(water.uniforms(), None);
//! net.set_visible(fx, true);
//! net.update(fx, &CausticsParams { centre: Some(c.origin), yaw, depth: s.caustic_depth, radius: 6.0, ..default() });
//! // In `on_destroy`:
//! net.set_visible(fx, false);
//! ```
//!
//! The reference's `bindSource` shares the surface's uniform boxes; here it copies the surface's
//! numbers as of its last `update`, so it's called every frame, before the net's own `update`.

use std::hash::{Hash, Hasher};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc, ShapeId};

use crate::fx_uniforms;
use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::{Field, Layout, SLOTS, Ty, Uniforms};
use crate::vfx::ground_field::pick_blocks;
use crate::vfx::liquid_surface::LiquidU;

/// Where the refracting height field comes from: fixed when the net is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CausticSource {
    /// Two counter-drifting worley lattices, differenced.
    #[default]
    Scroll = 0,
    /// The swell, breaking crest and ripple packets a `LiquidSurface` draws.
    Wave = 1,
    /// A WESL chunk the spell gives ([`CausticsOptions::custom`]).
    Custom = 2,
}

/// How the projector's own falloff shapes the net: fixed when the net is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CausticShape {
    #[default]
    Disc = 0,
    /// A cone from an apex up the light's axis.
    Cone = 1,
    /// A strip downrange, with a front.
    Lane = 2,
}

pub const CAUSTIC_SOURCE_NAMES: [&str; 3] = ["SCROLL", "WAVE", "CUSTOM"];
pub const CAUSTIC_SHAPE_NAMES: [&str; 3] = ["DISC", "CONE", "LANE"];

/// Ripple packets the WAVE source carries: the same count as `LiquidSurface`.
pub const CAUSTIC_RIPPLE_SLOTS: usize = 8;

/// The numbers `bind_source` takes from a liquid surface: all of them unless told otherwise.
pub const CAUSTIC_BOUND_KEYS: [&str; 25] = [
    "half",
    "seed",
    "now",
    "wave_amp",
    "wave_length",
    "wave_speed",
    "wave_angle",
    "chop",
    "chop_scale",
    "chop_speed",
    "wave_front",
    "crest_height",
    "crest_back",
    "crest_face",
    "crest_width",
    "crest_feather",
    "crest_break",
    "crest_break_scale",
    "ripples",
    "ripple_amp",
    "ripple_speed",
    "ripple_length",
    "ripple_width",
    "ripple_decay",
    "ripple_spread",
];

fx_uniforms! {
    /// The net's numbers, as its shader reads them.
    pub struct CausticsU {
        anchor: Vec3,
        light_axis: Vec3,
        color_net: Vec3,
        color_fringe: Vec3,
        color_wash: Vec3,
        wave_amp: Vec4,
        wave_length: Vec4,
        wave_speed: Vec4,
        wave_angle: Vec4,
        ripples: [Vec4; CAUSTIC_RIPPLE_SLOTS],
        quad_size: Vec2,
        drift: Vec2,
        half: Vec2,
        yaw: f32,
        radius: f32,
        length: f32,
        seed: f32,
        now: f32,
        depth: f32,
        bend: f32,
        dispersion: f32,
        step: f32,
        absorb: f32,
        fold_floor: f32,
        threshold: f32,
        gain: f32,
        sharpness: f32,
        rolloff: f32,
        source_amp: f32,
        cell_scale: f32,
        cell_ratio: f32,
        cell_jitter: f32,
        boil: f32,
        ridge_mix: f32,
        ridge_scale: f32,
        ridge_power: f32,
        chop: f32,
        chop_scale: f32,
        chop_speed: f32,
        wave_front: f32,
        crest_height: f32,
        crest_back: f32,
        crest_face: f32,
        crest_width: f32,
        crest_feather: f32,
        crest_break: f32,
        crest_break_scale: f32,
        ripple_amp: f32,
        ripple_speed: f32,
        ripple_length: f32,
        ripple_width: f32,
        ripple_decay: f32,
        ripple_spread: f32,
        penumbra: f32,
        cone_angle: f32,
        proj_height: f32,
        lane_width: f32,
        lane_feather: f32,
        front: f32,
        span_back: f32,
        span_front: f32,
        fade: f32,
        opacity: f32,
        emissive: f32,
        wash: f32,
        fringe_at: f32,
        depth_fade: f32,
        additive: f32,
        global_glow: f32,
        shader_intensity: f32,
    }
}

/// How a net is made (the reference's constructor options).
#[derive(Clone, Debug)]
pub struct CausticsOptions {
    pub source: CausticSource,
    pub shape: CausticShape,
    /// CUSTOM: a WESL chunk with `fn caustic_height(xz: vec2<f32>) -> f32` and
    /// `fn caustic_ridge(xz: vec2<f32>) -> f32`. It can read the net's own numbers (`u_seed()`,
    /// `time()`, ...) and the ones named in `uniforms`.
    pub custom: String,
    /// CUSTOM: more numbers for the chunk, read as `u_<name>()` and set with `set_uniform`.
    pub uniforms: Vec<(&'static str, Ty)>,
    /// Caustics are light; false lays the net over the floor instead (oil, ink).
    pub additive: bool,
    pub depth_test: bool,
    pub render_order: f32,
    pub name: Option<String>,
}

impl Default for CausticsOptions {
    fn default() -> Self {
        CausticsOptions { source: CausticSource::Scroll, shape: CausticShape::Disc, custom: String::new(), uniforms: Vec::new(), additive: true, depth_test: true, render_order: 7.0, name: None }
    }
}

/// A net's measurements for a frame: metres, seconds, radians, linear colours. `..default()`
/// gives the reference's defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CausticsParams {
    // Where it is.
    /// The quad's centre on the floor, in cast space (`None`: where it was, at `height`).
    pub centre: Option<Vec3>,
    /// The direction the light travels (`None`: straight down).
    pub light_axis: Option<Vec3>,
    /// Radians about +Y: local +Z is downrange.
    pub yaw: f32,
    /// Metres above the floor the quad sits at.
    pub height: f32,
    /// Metres: the projector's reach (DISC and CONE), and what the quad is sized from.
    pub radius: f32,
    /// Metres: LANE only, how far downrange the lane runs.
    pub length: f32,

    // The beats.
    pub fade: f32,
    /// LANE: 0..1, where the wave's front is.
    pub front: f32,
    /// Seconds since the cast began (the ripples' clock).
    pub now: f32,
    pub seed: f32,

    // Refraction.
    /// Metres of water between the surface and the floor.
    pub depth: f32,
    pub ior: f32,
    /// 0..1 how far red and blue sit either side of green.
    pub dispersion: f32,
    /// Metres between the Hessian's taps: the net's finest detail.
    pub sample_step: f32,
    /// Per metre: extinction down the water column.
    pub absorb: f32,

    // The fold.
    /// Keeps 1/|det| finite; the widest a filament gets.
    pub fold_floor: f32,
    /// Compression under this is flat water, and black.
    pub threshold: f32,
    pub gain: f32,
    pub sharpness: f32,
    /// A soft clip on the peak.
    pub rolloff: f32,

    // SCROLL only.
    /// Metres of relief in the fake surface.
    pub source_amp: f32,
    /// Cells per metre, and the second lattice's scale as a multiple of the first.
    pub cell_scale: f32,
    pub cell_ratio: f32,
    /// 0..1 how far a feature point wanders in its cell.
    pub cell_jitter: f32,
    /// The bearing the lattice drifts on, and cells a second.
    pub drift_angle: f32,
    pub drift_speed: f32,
    /// Radians a second the feature points orbit.
    pub boil: f32,
    /// 0..1 of the direct worley-difference net, how tight a vein of it is, and its exponent.
    pub ridge_mix: f32,
    pub ridge_scale: f32,
    pub ridge_power: f32,

    // WAVE only (and each is left alone while `bind_source` drives it).
    /// Metres: the surface's half-extent, both ways.
    pub half: f32,
    /// The swell: split over four waves.
    pub wave_amp: f32,
    pub wave_length: f32,
    pub wave_speed: f32,
    pub wave_angle: f32,
    pub chop: f32,
    pub chop_scale: f32,
    pub chop_speed: f32,
    pub wave_front: f32,
    pub crest_height: f32,
    pub crest_back: f32,
    pub crest_face: f32,
    pub crest_width: f32,
    pub crest_feather: f32,
    pub crest_break: f32,
    pub crest_break_scale: f32,
    pub ripple_amp: f32,
    pub ripple_speed: f32,
    pub ripple_length: f32,
    pub ripple_width: f32,
    pub ripple_decay: f32,
    pub ripple_spread: f32,

    // The projector.
    /// 0..1 of the reach, over which the edge dies.
    pub penumbra: f32,
    /// CONE: radians, the half-angle, and metres up the axis to the apex.
    pub cone_angle: f32,
    pub projector_height: f32,
    /// LANE: metres, the half-width and its feather.
    pub lane_width: f32,
    pub lane_feather: f32,
    /// LANE: metres behind the front the net survives, and ahead of it.
    pub span_back: f32,
    pub span_front: f32,

    // Output.
    pub additive: bool,
    pub emissive: f32,
    pub opacity: f32,
    /// The lit pool between the filaments.
    pub wash: f32,
    /// Where on the fold the colour hands over to the fringe.
    pub fringe_at: f32,
    /// Metres of soft fade against standing geometry.
    pub depth_fade: f32,
    pub color_net: Vec3,
    pub color_fringe: Vec3,
    pub color_wash: Vec3,

    // The spellbook's own multipliers (1: neutral).
    pub noise_strength: f32,
    pub noise_frequency: f32,
    pub noise_speed: f32,
    pub opacity_scale: f32,
}

impl Default for CausticsParams {
    fn default() -> Self {
        let color = |text: &str| hex(text).unwrap_or(Vec3::ONE);
        CausticsParams {
            centre: None,
            light_axis: None,
            yaw: 0.0,
            height: 0.015,
            radius: 6.0,
            length: 18.0,

            fade: 1.0,
            front: 0.5,
            now: 0.0,
            seed: 0.0,

            depth: 1.4,
            ior: 1.333,
            dispersion: 0.06,
            sample_step: 0.09,
            absorb: 0.18,

            fold_floor: 0.22,
            threshold: 1.15,
            gain: 0.55,
            sharpness: 1.35,
            rolloff: 0.22,

            source_amp: 0.16,
            cell_scale: 0.55,
            cell_ratio: 1.63,
            cell_jitter: 0.85,
            drift_angle: 0.7,
            drift_speed: 0.12,
            boil: 0.9,
            ridge_mix: 0.12,
            ridge_scale: 2.2,
            ridge_power: 6.0,

            half: 8.0,
            wave_amp: 0.16,
            wave_length: 5.5,
            wave_speed: 1.6,
            wave_angle: 0.4,
            chop: 0.05,
            chop_scale: 0.55,
            chop_speed: 0.3,
            wave_front: 0.5,
            crest_height: 1.1,
            crest_back: 3.2,
            crest_face: 0.5,
            crest_width: 0.8,
            crest_feather: 0.25,
            crest_break: 0.35,
            crest_break_scale: 0.6,
            ripple_amp: 0.12,
            ripple_speed: 3.2,
            ripple_length: 1.1,
            ripple_width: 0.7,
            ripple_decay: 1.4,
            ripple_spread: 3.0,

            penumbra: 0.35,
            cone_angle: 0.45,
            projector_height: 5.0,
            lane_width: 2.6,
            lane_feather: 0.9,
            span_back: 2.0,
            span_front: 7.0,

            additive: true,
            emissive: 1.0,
            opacity: 1.0,
            wash: 0.18,
            fringe_at: 1.6,
            depth_fade: 0.45,
            color_net: color("#9fe6ff"),
            color_fringe: color("#ffffff"),
            color_wash: color("#2a6d86"),

            noise_strength: 1.0,
            noise_frequency: 1.0,
            noise_speed: 1.0,
            opacity_scale: 1.0,
        }
    }
}

/// The reference's defaults (the same as `CausticsParams::default()`).
pub fn caustics_params() -> CausticsParams {
    CausticsParams::default()
}

const SOURCE: &str = include_str!("caustics.wesl");

/// The shader for a source and a shape, with the layout's accessors.
fn shader(source: CausticSource, shape: CausticShape, custom: &str, layout: &Layout) -> String {
    let picked = pick_blocks(SOURCE, &[CAUSTIC_SOURCE_NAMES[source as usize], CAUSTIC_SHAPE_NAMES[shape as usize]]).replace("// CAUSTIC_CUSTOM_SOURCE", custom);
    format!("{picked}\n{}", layout.wesl())
}

/// The unit quad: x across, z downrange. `up` has its front face up; the other way round it's
/// drawn from inside (no depth test).
fn quad(up: bool) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [-0.5, 0.0, 0.5], [0.5, 0.0, 0.5]]);
    mesh.insert_indices(Indices::U32(if up { vec![0, 2, 1, 2, 3, 1] } else { vec![0, 1, 2, 2, 1, 3] }));
    mesh
}

/// What the uniforms hold before the first `update` (the reference's constructor values).
fn initial(additive: bool) -> CausticsU {
    let p = CausticsParams::default();
    CausticsU {
        anchor: Vec3::ZERO,
        light_axis: Vec3::NEG_Y,
        color_net: p.color_net,
        color_fringe: p.color_fringe,
        color_wash: p.color_wash,
        wave_amp: Vec4::new(0.16, 0.11, 0.07, 0.04),
        wave_length: Vec4::new(5.5, 3.1, 1.9, 1.1),
        wave_speed: Vec4::new(1.6, 1.2, 0.9, 0.7),
        wave_angle: Vec4::new(0.4, 1.1, 2.2, 3.4),
        ripples: [Vec4::new(0.0, 0.0, -1e4, 0.0); CAUSTIC_RIPPLE_SLOTS],
        quad_size: Vec2::new(12.0, 12.0),
        drift: Vec2::new(0.08, 0.09),
        half: Vec2::new(8.0, 8.0),
        yaw: 0.0,
        radius: 6.0,
        length: 18.0,
        seed: 0.0,
        now: 0.0,
        depth: 1.4,
        bend: 1.0 - 1.0 / 1.333,
        dispersion: 0.06,
        step: 0.09,
        absorb: 0.18,
        fold_floor: 0.22,
        threshold: 1.15,
        gain: 0.55,
        sharpness: 1.35,
        rolloff: 0.22,
        source_amp: 0.16,
        cell_scale: 0.55,
        cell_ratio: 1.63,
        cell_jitter: 0.85,
        boil: 0.9,
        ridge_mix: 0.12,
        ridge_scale: 2.2,
        ridge_power: 6.0,
        chop: 0.05,
        chop_scale: 0.55,
        chop_speed: 0.3,
        wave_front: 0.5,
        crest_height: 1.1,
        crest_back: 3.2,
        crest_face: 0.5,
        crest_width: 0.8,
        crest_feather: 0.25,
        crest_break: 0.35,
        crest_break_scale: 0.6,
        ripple_amp: 0.12,
        ripple_speed: 3.2,
        ripple_length: 1.1,
        ripple_width: 0.7,
        ripple_decay: 1.4,
        ripple_spread: 3.0,
        penumbra: 0.35,
        cone_angle: 0.45,
        proj_height: 5.0,
        lane_width: 2.6,
        lane_feather: 0.9,
        front: 0.5,
        span_back: 2.0,
        span_front: 7.0,
        fade: 1.0,
        opacity: 1.0,
        emissive: 1.0,
        wash: 0.18,
        fringe_at: 1.6,
        depth_fade: 0.45,
        additive: if additive { 1.0 } else { 0.0 },
        global_glow: 1.0,
        shader_intensity: 1.0,
    }
}

/// One net of light on the floor.
pub struct Caustics {
    shape: ShapeId,
    source: CausticSource,
    form: CausticShape,
    /// The shader's numbers: the net's own, then a CUSTOM chunk's.
    layout: Layout,
    u: CausticsU,
    /// A CUSTOM chunk's numbers, in the order they were named.
    extra: Vec<Vec4>,
    /// Which of [`CAUSTIC_BOUND_KEYS`] a liquid surface drives.
    bound: [bool; CAUSTIC_BOUND_KEYS.len()],
    /// The net's own packets (what the shader reads unless a surface drives them).
    ripples: [Vec4; CAUSTIC_RIPPLE_SLOTS],
    ripple_next: usize,
    additive: bool,
    visible: bool,
    position: Vec3,
}

impl Caustics {
    /// Panics when the source is CUSTOM and no chunk was given.
    pub fn new(fx: &mut Fx, options: CausticsOptions) -> Self {
        let (source, form) = (options.source, options.shape);
        assert!(
            source != CausticSource::Custom || !options.custom.is_empty(),
            "Caustics: CausticSource::Custom needs options.custom: a WESL chunk with fn caustic_height(xz: vec2<f32>) -> f32 and fn caustic_ridge(xz: vec2<f32>) -> f32"
        );

        let base = CausticsU::layout();
        let mut fields: Vec<(&'static str, Ty)> = base.names.iter().copied().zip(base.types.iter().copied()).collect();
        let custom = if source == CausticSource::Custom { options.custom.as_str() } else { "" };
        if source == CausticSource::Custom {
            fields.extend(options.uniforms.iter().copied());
        }
        let extra = fields.len() - base.names.len();
        let layout = Layout::new(&fields);

        let (source_name, shape_name) = (CAUSTIC_SOURCE_NAMES[source as usize], CAUSTIC_SHAPE_NAMES[form as usize]);
        // (A chunk of its own is a shader of its own.)
        let chunk = if custom.is_empty() {
            String::new()
        } else {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            custom.hash(&mut hasher);
            options.uniforms.iter().for_each(|f| f.0.hash(&mut hasher));
            format!("_{:016x}", hasher.finish())
        };
        let file = format!("vfx/caustics_{}_{}{}{chunk}.wesl", source_name.to_lowercase(), shape_name.to_lowercase(), if options.depth_test { "" } else { "_over" });
        let path = format!("embedded://z3d_pack_spellbook/{file}");
        let name = options.name.clone().unwrap_or_else(|| format!("Caustics:{source_name}/{shape_name}"));
        let mut desc = ShapeDesc::new(name, quad(options.depth_test), path.clone(), FxBlend::Premultiplied);
        desc.code = Some(shader(source, form, custom, &layout));
        desc.vertex = Some(path);
        desc.reads_depth = true;
        desc.inside = !options.depth_test;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;

        let u = initial(options.additive);
        Caustics {
            shape,
            source,
            form,
            layout,
            u,
            extra: vec![Vec4::ZERO; extra],
            bound: [false; CAUSTIC_BOUND_KEYS.len()],
            ripples: u.ripples,
            ripple_next: 0,
            additive: options.additive,
            visible: false,
            position: Vec3::ZERO,
        }
    }

    pub fn source(&self) -> CausticSource {
        self.source
    }

    pub fn shape(&self) -> CausticShape {
        self.form
    }

    /// Its shape in the effects (for a spell that wants its draw order or opacity).
    pub fn shape_id(&self) -> ShapeId {
        self.shape
    }

    /// Always one.
    pub fn draw_calls(&self) -> usize {
        1
    }

    /// How many of its numbers a liquid surface drives.
    pub fn bound_count(&self) -> usize {
        self.bound.iter().filter(|b| **b).count()
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, fx: &mut Fx, visible: bool) {
        self.visible = visible;
        fx.shapes.get_mut(self.shape).visible = visible;
    }

    fn is_bound(&self, key: &str) -> bool {
        CAUSTIC_BOUND_KEYS.iter().position(|k| *k == key).is_some_and(|i| self.bound[i])
    }

    /// Takes the height field's numbers from a liquid surface (`water.uniforms()`), so the wave
    /// and the light under it are one field: `update` then leaves those alone. It copies them
    /// as they are now, so call it every frame after the surface's `update` and before this
    /// net's. `keys`: which of [`CAUSTIC_BOUND_KEYS`] (`None`: all). Returns how many are bound.
    pub fn bind_source(&mut self, source: &LiquidU, keys: Option<&[&str]>) -> usize {
        for (i, key) in CAUSTIC_BOUND_KEYS.iter().enumerate() {
            if keys.is_some_and(|keys| !keys.contains(key)) {
                continue;
            }
            self.bound[i] = true;
        }
        let u = &mut self.u;
        for (i, key) in CAUSTIC_BOUND_KEYS.iter().enumerate() {
            if !self.bound[i] {
                continue;
            }
            match *key {
                "half" => u.half = source.half,
                "seed" => u.seed = source.seed,
                "now" => u.now = source.now,
                "wave_amp" => u.wave_amp = source.wave_amp,
                "wave_length" => u.wave_length = source.wave_length,
                "wave_speed" => u.wave_speed = source.wave_speed,
                "wave_angle" => u.wave_angle = source.wave_angle,
                "chop" => u.chop = source.chop,
                "chop_scale" => u.chop_scale = source.chop_scale,
                "chop_speed" => u.chop_speed = source.chop_speed,
                "wave_front" => u.wave_front = source.wave_front,
                "crest_height" => u.crest_height = source.crest_height,
                "crest_back" => u.crest_back = source.crest_back,
                "crest_face" => u.crest_face = source.crest_face,
                "crest_width" => u.crest_width = source.crest_width,
                "crest_feather" => u.crest_feather = source.crest_feather,
                "crest_break" => u.crest_break = source.crest_break,
                "crest_break_scale" => u.crest_break_scale = source.crest_break_scale,
                "ripples" => u.ripples = source.ripples,
                "ripple_amp" => u.ripple_amp = source.ripple_amp,
                "ripple_speed" => u.ripple_speed = source.ripple_speed,
                "ripple_length" => u.ripple_length = source.ripple_length,
                "ripple_width" => u.ripple_width = source.ripple_width,
                "ripple_decay" => u.ripple_decay = source.ripple_decay,
                "ripple_spread" => u.ripple_spread = source.ripple_spread,
                _ => {}
            }
        }
        self.bound_count()
    }

    /// Gives the numbers back to this net: they keep the values they had, and its own packets
    /// return.
    pub fn unbind_source(&mut self) {
        if self.is_bound("ripples") {
            self.u.ripples = self.ripples;
        }
        self.bound = [false; CAUSTIC_BOUND_KEYS.len()];
    }

    /// Posts a ripple packet for a net that isn't driven by a surface. `u` and `v` are -1..1
    /// across the half-extent, `now` the cast's clock. Returns the slot it took (`None` while
    /// a surface drives the packets: post it there).
    pub fn ripple(&mut self, u: f32, v: f32, strength: f32, now: f32) -> Option<usize> {
        if self.is_bound("ripples") {
            return None;
        }
        let slot = self.ripple_next;
        self.ripples[slot] = Vec4::new(u, v, now, strength);
        self.u.ripples = self.ripples;
        self.ripple_next = (self.ripple_next + 1) % CAUSTIC_RIPPLE_SLOTS;
        Some(slot)
    }

    pub fn clear_ripples(&mut self) {
        if self.is_bound("ripples") {
            return;
        }
        self.ripples = [Vec4::new(0.0, 0.0, -1e4, 0.0); CAUSTIC_RIPPLE_SLOTS];
        self.u.ripples = self.ripples;
        self.ripple_next = 0;
    }

    /// Ready for the next cast: its packets blanked, and shown.
    pub fn reset(&mut self, fx: &mut Fx) {
        self.clear_ripples();
        self.set_visible(fx, true);
    }

    /// Sets one of a CUSTOM chunk's numbers (a float is `value.x`, a vec2 its xy, a vec3 its
    /// xyz). The next `update` sends it.
    pub fn set_uniform(&mut self, name: &str, value: Vec4) {
        let first = self.layout.names.len() - self.extra.len();
        if let Some(i) = self.layout.names[first..].iter().position(|n| *n == name) {
            self.extra[i] = value;
        }
    }

    /// Added to the floor, or laid over it: free to change every frame.
    pub fn set_additive(&mut self, additive: bool) {
        self.additive = additive;
    }

    /// Reads every measurement and places the quad: call it every frame the net shows.
    pub fn update(&mut self, fx: &mut Fx, p: &CausticsParams) {
        let nf = p.noise_frequency;
        let ns = p.noise_strength;
        let nsp = p.noise_speed;
        let bound = self.bound;
        let is = |key: &str| CAUSTIC_BOUND_KEYS.iter().position(|k| *k == key).is_some_and(|i| bound[i]);
        let u = &mut self.u;

        let radius = p.radius.max(0.05);
        let length = p.length.max(0.2);
        u.radius = radius;
        u.length = length;
        if !is("seed") {
            u.seed = p.seed;
        }
        if !is("now") {
            u.now = p.now;
        }

        // Refraction.
        let ior = p.ior.max(1.0001);
        u.depth = p.depth.max(0.0);
        u.bend = 1.0 - 1.0 / ior;
        u.dispersion = p.dispersion.clamp(0.0, 1.0);
        u.step = (p.sample_step / nf.max(0.05)).max(0.005);
        u.absorb = p.absorb.max(0.0);

        // The fold.
        u.fold_floor = p.fold_floor.max(0.001);
        u.threshold = p.threshold.max(0.0);
        u.gain = p.gain.max(0.0);
        u.sharpness = p.sharpness.max(0.05);
        u.rolloff = p.rolloff.max(0.0);

        // SCROLL.
        u.source_amp = p.source_amp * ns;
        u.cell_scale = (p.cell_scale * nf).max(0.01);
        u.cell_ratio = p.cell_ratio.max(0.05);
        u.cell_jitter = p.cell_jitter.clamp(0.0, 1.0);
        let drift_speed = p.drift_speed * nsp;
        u.drift = Vec2::new(p.drift_angle.cos() * drift_speed, p.drift_angle.sin() * drift_speed);
        u.boil = p.boil * nsp;
        u.ridge_mix = p.ridge_mix.max(0.0);
        u.ridge_scale = p.ridge_scale.max(0.01);
        u.ridge_power = p.ridge_power.max(0.1);

        // WAVE: only what nobody else is driving.
        if self.source == CausticSource::Wave && bound.iter().any(|b| !*b) {
            if !is("half") {
                let half = p.half.max(0.2);
                u.half = Vec2::splat(half);
            }
            if !is("wave_amp") {
                let amp = p.wave_amp * ns;
                u.wave_amp = Vec4::new(amp, amp * 0.68, amp * 0.44, amp * 0.26);
            }
            if !is("wave_length") {
                let len = p.wave_length.max(0.05);
                u.wave_length = Vec4::new(len, len * 0.56, len * 0.35, len * 0.2);
            }
            if !is("wave_speed") {
                let spd = p.wave_speed * nsp;
                u.wave_speed = Vec4::new(spd, spd * 0.75, spd * 0.56, spd * 0.44);
            }
            if !is("wave_angle") {
                let ang = p.wave_angle;
                u.wave_angle = Vec4::new(ang, ang + 0.7, ang + 1.8, ang + 3.0);
            }
            if !is("chop") {
                u.chop = p.chop * ns;
            }
            if !is("chop_scale") {
                u.chop_scale = (p.chop_scale * nf).max(0.01);
            }
            if !is("chop_speed") {
                u.chop_speed = p.chop_speed * nsp;
            }
            if !is("wave_front") {
                u.wave_front = p.wave_front;
            }
            if !is("crest_height") {
                u.crest_height = p.crest_height.max(0.0);
            }
            if !is("crest_back") {
                u.crest_back = p.crest_back.max(0.02);
            }
            if !is("crest_face") {
                u.crest_face = p.crest_face.max(0.01);
            }
            if !is("crest_width") {
                u.crest_width = p.crest_width.clamp(0.0, 1.0);
            }
            if !is("crest_feather") {
                u.crest_feather = p.crest_feather.max(0.001);
            }
            if !is("crest_break") {
                u.crest_break = p.crest_break.clamp(0.0, 1.0);
            }
            if !is("crest_break_scale") {
                u.crest_break_scale = (p.crest_break_scale * nf).max(0.01);
            }
            if !is("ripple_amp") {
                u.ripple_amp = p.ripple_amp * ns;
            }
            if !is("ripple_speed") {
                u.ripple_speed = (p.ripple_speed * nsp).max(0.01);
            }
            if !is("ripple_length") {
                u.ripple_length = p.ripple_length.max(0.05);
            }
            if !is("ripple_width") {
                u.ripple_width = p.ripple_width.max(0.02);
            }
            if !is("ripple_decay") {
                u.ripple_decay = p.ripple_decay.max(0.02);
            }
            if !is("ripple_spread") {
                u.ripple_spread = p.ripple_spread.max(0.05);
            }
        }

        // The projector.
        let penumbra = p.penumbra.clamp(0.02, 1.0);
        let cone_angle = p.cone_angle.clamp(0.01, 1.5);
        let proj_height = p.projector_height.max(0.05);
        let lane_width = p.lane_width.max(0.05);
        let lane_feather = p.lane_feather.max(0.02);
        let span_back = p.span_back.max(0.0);
        let span_front = p.span_front.max(0.0);
        u.penumbra = penumbra;
        u.cone_angle = cone_angle;
        u.proj_height = proj_height;
        u.lane_width = lane_width;
        u.lane_feather = lane_feather;
        u.front = p.front.clamp(0.0, 1.0);
        u.span_back = span_back;
        u.span_front = span_front;

        // Output.
        u.fade = p.fade;
        u.opacity = p.opacity * p.opacity_scale;
        u.emissive = p.emissive;
        u.wash = p.wash.max(0.0);
        u.fringe_at = p.fringe_at.max(0.0);
        u.depth_fade = p.depth_fade.max(0.001);
        u.color_net = p.color_net;
        u.color_fringe = p.color_fringe;
        u.color_wash = p.color_wash;
        self.additive = p.additive;
        u.additive = if p.additive { 1.0 } else { 0.0 };
        u.global_glow = fx.g.glow;
        u.shader_intensity = fx.g.shader_intensity;

        // The axis the projector points down.
        let axis = p.light_axis.filter(|a| a.length_squared() >= 1e-8).map_or(Vec3::NEG_Y, |a| a.normalize());
        u.light_axis = axis;

        // The quad: as big as the projector's footprint, and no bigger.
        let (across, down) = match self.form {
            CausticShape::Lane => ((lane_width + lane_feather) * 2.0 + 0.4, length + span_front + span_back + lane_feather * 2.0 + 0.4),
            CausticShape::Cone => {
                // A leaning cone lands off-centre: grow the quad to hold the slid ellipse.
                let drop = axis.y.abs().max(0.2);
                let reach = proj_height * cone_angle.tan() * (1.0 + penumbra);
                let slide = proj_height * axis.x.hypot(axis.z) / drop;
                let across = (radius.max(reach + slide) + 0.4) * 2.0;
                (across, across)
            }
            CausticShape::Disc => ((radius + 0.4) * 2.0, (radius + 0.4) * 2.0),
        };
        u.quad_size = Vec2::new(across, down);

        match p.centre {
            Some(centre) => self.position = Vec3::new(centre.x, centre.y + p.height, centre.z),
            None => self.position.y = p.height,
        }
        u.anchor = self.position;
        u.yaw = p.yaw;

        let mut all = [Vec4::ZERO; SLOTS];
        self.u.write(&mut all);
        let first = self.layout.names.len() - self.extra.len();
        for (i, value) in self.extra.iter().enumerate() {
            let at = self.layout.at[first + i];
            match self.layout.types[first + i] {
                Ty::F32 => value.x.put(at, &mut all),
                Ty::Vec2 => value.truncate().truncate().put(at, &mut all),
                Ty::Vec3 => value.truncate().put(at, &mut all),
                _ => value.put(at, &mut all),
            }
        }

        let shape = fx.shapes.get_mut(self.shape);
        shape.visible = self.visible;
        // (The shader places the quad by `anchor`; this is where it sorts.)
        shape.transform.translation = self.position;
        let used = self.layout.slots;
        let head = used.min(16);
        shape.params[..head].copy_from_slice(&all[..head]);
        if used > 16 {
            shape.more[..used - 16].copy_from_slice(&all[16..used]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caustics_numbers_fit_the_shape_and_match_the_shader() {
        let layout = CausticsU::layout();
        assert!(layout.slots <= SLOTS);
        for name in &layout.names {
            assert!(SOURCE.contains(&format!("u_{name}(")), "the shader never reads u_{name}()");
        }
        for key in CAUSTIC_BOUND_KEYS {
            assert!(layout.names.contains(&key), "{key} isn't one of the net's numbers");
            assert!(LiquidU::layout().names.contains(&key), "{key} isn't one of the liquid's numbers");
        }
    }

    #[test]
    fn caustics_variants_keep_one_height_field_and_one_envelope() {
        for source in CAUSTIC_SOURCE_NAMES {
            for shape in CAUSTIC_SHAPE_NAMES {
                let code = pick_blocks(SOURCE, &[source, shape]).replace("// CAUSTIC_CUSTOM_SOURCE", "\nfn caustic_height(xz: vec2<f32>) -> f32 { return 0.0; }\nfn caustic_ridge(xz: vec2<f32>) -> f32 { return 0.0; }");
                assert_eq!(code.matches("\nfn caustic_height(").count(), 1, "{source}/{shape}");
                assert_eq!(code.matches("\nfn caustic_ridge(").count(), 1, "{source}/{shape}");
                let envelope = &code[code.find("\nfn caustic_envelope").unwrap()..code.find("\n@fragment").unwrap()];
                assert_eq!(envelope.matches("return ").count(), 1, "{source}/{shape}");
            }
        }
    }

    #[test]
    fn a_custom_chunks_numbers_come_after_the_nets_own() {
        let base = CausticsU::layout();
        let mut fields: Vec<(&'static str, Ty)> = base.names.iter().copied().zip(base.types.iter().copied()).collect();
        fields.push(("lens", Ty::F32));
        fields.push(("pull", Ty::Vec3));
        let all = Layout::new(&fields);
        assert_eq!(&all.at[..base.at.len()], &base.at[..]);
    }
}
