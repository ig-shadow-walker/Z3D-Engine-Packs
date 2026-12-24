//! Ground marks (the reference's `vfx/GroundField`): one quad on the floor whose shader draws a
//! substance in metres from its anchor, in one of ten modes ([`GroundMode`]): sheet ice, a
//! written seal, craters, a rut, wet stone, blisters, a pit, vortex scour, a hex lattice, a pool.
//! Every mode shares a ragged growth front (`grow`, `recede`, `edge`, `ragged`), a fake normal
//! off a height field, and one lighting model.
//!
//! A spell owns its fields: it makes each in `new`, fills a [`GroundParams`] every frame (every
//! metre is read then, so a standing mark follows its settings) and hides it in `on_destroy`.
//!
//! ```ignore
//! // In a spell's `new`:
//! let floor = GroundField::new(fx, GroundOptions { mode: GroundMode::Wet, name: Some("nightfall.floor".into()), ..default() });
//! // In `on_spawn`:
//! floor.clear_marks();
//! floor.set_visible(fx, true);
//! // Each frame:
//! floor.update(fx, &GroundParams { centre: Some(hub), yaw: c.direction.x.atan2(c.direction.z), radius: s.zone_radius, grow, fade, color_base: s.color_floor, ..default() });
//! // POCK and RUT take events (a ring of `marks` of them): x and z as fractions of the radius.
//! floor.mark(0.3, -0.2, fx.time, 1.0);
//! // In `on_destroy`:
//! floor.set_visible(fx, false);
//! ```
//!
//! The mode, the number of marks and the depth test are fixed when the field is made (each
//! combination is its own shader, cut from `ground_field.wesl` by [`pick_blocks`]).

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc, ShapeId};

use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::{Field, Layout, SLOTS, Ty};

/// What a field draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GroundMode {
    /// Sheet ice: interlocking plates whose downwind edges lift.
    #[default]
    Plate = 0,
    /// A written seal: rings of glyphs, an armature, a tick collar and a central sigil.
    Rune = 1,
    /// Craters, one per mark.
    Pock = 2,
    /// A gouged track with spoil ridges (marks are force samples along it).
    Rut = 3,
    /// Soaked stone.
    Wet = 4,
    /// Blisters that inflate and burst.
    Pustule = 5,
    /// A pit with a calved lip.
    Funnel = 6,
    /// Spiral grooves under a vortex.
    Scour = 7,
    /// A hex lattice of lit traces.
    Lattice = 8,
    /// A pool with a meniscus.
    Pool = 9,
}

/// The modes' names, by number.
pub const GROUND_MODE_NAMES: [&str; 10] = ["plate", "rune", "pock", "rut", "wet", "pustule", "funnel", "scour", "lattice", "pool"];

/// The seal's rings and its alphabet (as the shader has them).
pub const RUNE_RINGS: usize = 4;
pub const GLYPH_COUNT: usize = 24;

impl GroundMode {
    pub fn name(self) -> &'static str {
        GROUND_MODE_NAMES[self as usize]
    }

    /// From a setting's number.
    pub fn from_number(n: f32) -> Self {
        match n.round() as i32 {
            1 => GroundMode::Rune,
            2 => GroundMode::Pock,
            3 => GroundMode::Rut,
            4 => GroundMode::Wet,
            5 => GroundMode::Pustule,
            6 => GroundMode::Funnel,
            7 => GroundMode::Scour,
            8 => GroundMode::Lattice,
            9 => GroundMode::Pool,
            _ => GroundMode::Plate,
        }
    }

    /// Whether the mode reads marks.
    fn marked(self) -> bool {
        matches!(self, GroundMode::Pock | GroundMode::Rut)
    }
}

/// What a field is made with.
#[derive(Clone, Debug)]
pub struct GroundOptions {
    pub mode: GroundMode,
    /// POCK and RUT: how many events the shader carries (the newest replace the oldest).
    pub marks: usize,
    /// Added to the floor from the start (`GroundParams::additive` drives it after).
    pub additive: bool,
    /// False draws it over whatever stands on it, and leaves hiding to the depth fade.
    pub depth_test: bool,
    /// Where it's drawn among other transparent things at the same depth: 6 laid over the
    /// floor or 8 added to it unless given.
    pub render_order: Option<f32>,
    pub name: Option<String>,
}

impl Default for GroundOptions {
    fn default() -> Self {
        GroundOptions { mode: GroundMode::Plate, marks: 12, additive: false, depth_test: true, render_order: None, name: None }
    }
}

/// A field's measurements for a frame, in the units the field wants: metres, seconds, radians,
/// linear colours. `..default()` gives the reference's defaults. What `cell`, `seam`,
/// `thickness`, `lift`, `depth`, `width`, `swirl`, `arms`, `speed`, `flow` and `wind_angle` mean
/// depends on the mode (the reference's table):
///
/// | | PLATE | RUNE | POCK | RUT | WET | PUSTULE | FUNNEL | SCOUR | LATTICE | POOL |
/// | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
/// | `cell` | plate size | | grain | chatter pitch | puddle scale | blister size | lip block | | hex size | ripple scale |
/// | `seam` | gap between plates | | | force blend | | skin gap | block gap | | node size | |
/// | `thickness` | sheet | stroke depth | rim width | spoil width | | | lip drop | | trace width | meniscus |
/// | `lift` | curl height | | rim height | spoil height | ripple | dome height | spoil | ridge | trace height | wave height |
/// | `depth` | | incision | crater | gouge | puddle | crater | the pit | groove | etch | body depth |
/// | `width` | | | | track half-width | | | | | | |
/// | `swirl` | | | | track wander | | | | spiral pitch | | |
/// | `arms` | | | | | | | | groove count | | |
/// | `speed` | | | dig rate | | ripple rate | bursts/s | | rotation | charge rate | ripple rate |
/// | `flow` | | | | | drift | splatter speed | | | | drift |
/// | `wind_angle` | downwind | | | | drift bearing | | | | | flow bearing |
#[derive(Clone, Copy, Debug)]
pub struct GroundParams {
    /// The anchor on the floor (cast space); `None` keeps where it was.
    pub centre: Option<Vec3>,
    /// About the vertical: 0 has the field's downrange along +z (`direction.x.atan2(direction.z)`).
    pub yaw: f32,
    /// Above the floor.
    pub height: f32,
    pub radius: f32,
    /// RUT: the track's length (it runs downrange from the anchor).
    pub length: f32,
    /// 0..1 how far the front has reached.
    pub grow: f32,
    /// 0..1 how far the outside has been eaten back.
    pub recede: f32,
    /// RUT: 0..1 how far the body has rolled.
    pub progress: f32,
    /// RUNE: 0..1 how much of the seal has been inked.
    pub inscribe: f32,
    /// RUNE: 0..1 the ignition front, inner ring first.
    pub ignite: f32,
    pub fade: f32,
    pub seed: f32,
    /// Metres of feather on the front.
    pub edge: f32,
    /// The fraction of the radius the front wanders by.
    pub ragged: f32,
    /// Lobes per metre.
    pub ragged_scale: f32,
    /// Metres of domain warp on the lobes.
    pub warp: f32,
    /// How hard the height field tilts the normal.
    pub relief: f32,
    /// Metres between the height taps.
    pub normal_step: f32,
    /// 0..1 floor on the diffuse term.
    pub ambient: f32,
    /// 0..1 wraps the terminator round the back.
    pub wrap: f32,
    pub specular: f32,
    /// The highlight's exponent.
    pub gloss: f32,
    /// Metres of view-driven offset on interior detail.
    pub parallax: f32,
    pub cell: f32,
    pub cell_jitter: f32,
    pub seam: f32,
    pub thickness: f32,
    pub lift: f32,
    pub depth: f32,
    pub width: f32,
    /// 0..1 profile hardness.
    pub sharp: f32,
    /// 0..1 fine grain.
    pub detail: f32,
    pub swirl: f32,
    pub arms: f32,
    pub speed: f32,
    pub flow: f32,
    pub wind_angle: f32,
    /// RUNE: nested rings, 1..4.
    pub rings: f32,
    /// The innermost ring, as a fraction of the radius.
    pub ring_inner: f32,
    /// Metres: a glyph's em box, the half-width of a stroke.
    pub glyph_size: f32,
    pub glyph_stroke: f32,
    /// The slot pitch, in glyph widths.
    pub glyph_gap: f32,
    /// Radians a second, ring 0; and how much slower each ring out turns.
    pub spin: f32,
    pub spin_falloff: f32,
    /// Metres, the half-width of the compass circles.
    pub rule: f32,
    /// 0..1 how far the seal has burnt down to a scar.
    pub scorch: f32,
    /// The armature: where in the inscription it begins (0..1), its circle as a fraction of
    /// the radius, how many chords, their apothem as a fraction of its radius, a line's
    /// half-width in metres, where the first chord starts and how fast it turns.
    pub arm_start: f32,
    pub arm_radius: f32,
    pub arm_sides: f32,
    pub arm_tangent: f32,
    pub arm_stroke: f32,
    pub arm_phase: f32,
    pub arm_spin: f32,
    /// The tick collar: how many, its radius as a fraction of the radius, a tick's length and
    /// half-width in metres, every which tick is a long one and by how much.
    pub tick_count: f32,
    pub tick_radius: f32,
    pub tick_length: f32,
    pub tick_stroke: f32,
    pub tick_major: f32,
    pub tick_major_len: f32,
    /// The central sigil: where in the inscription it begins, how far its glyph sits out, its
    /// em box, its rotational symmetry, its stroke, its enclosing circle (metres), its turn.
    pub sigil_start: f32,
    pub sigil_radius: f32,
    pub sigil_size: f32,
    pub sigil_arms: f32,
    pub sigil_stroke: f32,
    pub sigil_ring: f32,
    pub sigil_spin: f32,
    /// Seconds a mark takes to weather away, and a full-strength mark's radius in metres.
    pub mark_life: f32,
    pub mark_radius: f32,
    /// Added to the floor instead of laid over it.
    pub additive: bool,
    pub emissive: f32,
    pub opacity: f32,
    /// Metres over which it fades behind what stands on it.
    pub depth_fade: f32,
    pub color_base: Vec3,
    pub color_edge: Vec3,
    pub color_glow: Vec3,
    pub color_deep: Vec3,
    /// The spellbook's multipliers (`fx.g`), where a spell passes them on.
    pub noise_strength: f32,
    pub noise_frequency: f32,
    pub noise_speed: f32,
    pub opacity_scale: f32,
}

impl Default for GroundParams {
    fn default() -> Self {
        GroundParams {
            centre: None,
            yaw: 0.0,
            height: 0.02,
            radius: 4.0,
            length: 10.0,
            grow: 1.0,
            recede: 0.0,
            progress: 1.0,
            inscribe: 1.0,
            ignite: 0.0,
            fade: 1.0,
            seed: 0.0,
            edge: 0.35,
            ragged: 0.28,
            ragged_scale: 0.7,
            warp: 0.5,
            relief: 0.6,
            normal_step: 0.06,
            ambient: 0.32,
            wrap: 0.45,
            specular: 0.5,
            gloss: 24.0,
            parallax: 0.35,
            cell: 0.55,
            cell_jitter: 0.85,
            seam: 0.05,
            thickness: 0.05,
            lift: 0.12,
            depth: 0.25,
            width: 0.5,
            sharp: 0.5,
            detail: 0.6,
            swirl: 0.3,
            arms: 5.0,
            speed: 1.2,
            flow: 0.35,
            wind_angle: 0.6,
            rings: 3.0,
            ring_inner: 0.35,
            glyph_size: 0.55,
            glyph_stroke: 0.045,
            glyph_gap: 1.35,
            spin: 0.12,
            spin_falloff: 0.6,
            rule: 0.012,
            scorch: 0.0,
            arm_start: 1.0,
            arm_radius: 0.66,
            arm_sides: 7.0,
            arm_tangent: 0.4,
            arm_stroke: 0.02,
            arm_phase: 0.35,
            arm_spin: -0.05,
            tick_count: 60.0,
            tick_radius: 0.95,
            tick_length: 0.13,
            tick_stroke: 0.011,
            tick_major: 6.0,
            tick_major_len: 0.15,
            sigil_start: 1.0,
            sigil_radius: 0.36,
            sigil_size: 0.72,
            sigil_arms: 5.0,
            sigil_stroke: 0.032,
            sigil_ring: 0.92,
            sigil_spin: 0.06,
            mark_life: 6.0,
            mark_radius: 0.7,
            additive: false,
            emissive: 1.0,
            opacity: 1.0,
            depth_fade: 0.5,
            color_base: hex("#8a8f96").unwrap_or(Vec3::ONE),
            color_edge: hex("#dfe8f0").unwrap_or(Vec3::ONE),
            color_glow: hex("#ffd27a").unwrap_or(Vec3::ONE),
            color_deep: hex("#161a1e").unwrap_or(Vec3::ZERO),
            noise_strength: 1.0,
            noise_frequency: 1.0,
            noise_speed: 1.0,
            opacity_scale: 1.0,
        }
    }
}

/// The reference's defaults (the same as `GroundParams::default()`).
pub fn ground_field_params() -> GroundParams {
    GroundParams::default()
}

/// Cuts a shader file down to the blocks asked for. A line `//#if A B` keeps what follows, up to
/// its `//#else` or `//#endif`, when any of its names is in `names` (`!A`: when A isn't);
/// `//#else` keeps the rest otherwise. Blocks nest. Dropped lines are left empty, so line numbers
/// stay the file's.
pub fn pick_blocks(source: &str, names: &[&str]) -> String {
    let mut out = String::with_capacity(source.len());
    // For each open block: whether it's kept, and whether what's around it is.
    let mut open: Vec<(bool, bool)> = Vec::new();
    for line in source.lines() {
        let text = line.trim_start();
        let around = open.last().is_none_or(|b| b.0);
        if let Some(rest) = text.strip_prefix("//#if ") {
            let wanted = rest.split_whitespace().any(|term| match term.strip_prefix('!') {
                Some(name) => !names.contains(&name),
                None => names.contains(&term),
            });
            open.push((around && wanted, around));
        } else if text.starts_with("//#else") {
            if let Some(block) = open.last_mut() {
                block.0 = block.1 && !block.0;
            }
        } else if text.starts_with("//#endif") {
            open.pop();
        } else if around {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

const SOURCE: &str = include_str!("ground_field.wesl");

/// The shader's numbers for a mode, in the order `update` writes them.
fn fields(mode: GroundMode, marks: usize) -> Vec<(&'static str, Ty)> {
    let mut f: Vec<(&'static str, Ty)> = vec![
        ("anchor", Ty::Vec3),
        ("color_base", Ty::Vec3),
        ("color_edge", Ty::Vec3),
        ("color_glow", Ty::Vec3),
        ("color_deep", Ty::Vec3),
        ("disrupt_region", Ty::Vec4),
        ("disrupt_power", Ty::Vec4),
        ("quad_size", Ty::Vec2),
        ("wind", Ty::Vec2),
    ];
    const FLOATS: [&str; 34] = [
        "yaw", "radius", "seed", "grow", "recede", "edge", "ragged", "ragged_scale", "warp", "relief", "normal_step", "ambient", "wrap", "specular", "gloss", "parallax", "cell",
        "cell_jitter", "seam", "thickness", "lift", "depth", "width", "sharp", "detail", "swirl", "arms", "speed", "flow", "opacity", "emissive", "depth_fade", "additive", "disrupt_grain",
    ];
    const RUNE: [&str; 31] = [
        "rings", "ring_inner", "glyph_size", "glyph_stroke", "glyph_gap", "spin", "spin_falloff", "rule", "inscribe", "ignite", "scorch", "arm_start", "arm_radius", "arm_sides", "arm_tangent",
        "arm_stroke", "arm_phase", "arm_spin", "tick_count", "tick_radius", "tick_length", "tick_stroke", "tick_major", "tick_major_len", "sigil_start", "sigil_radius", "sigil_size", "sigil_arms",
        "sigil_stroke", "sigil_ring", "sigil_spin",
    ];
    f.extend(FLOATS.iter().map(|n| (*n, Ty::F32)));
    if mode == GroundMode::Rune {
        f.extend(RUNE.iter().map(|n| (*n, Ty::F32)));
    }
    if mode.marked() {
        f.extend(["mark_count", "mark_life", "mark_radius"].iter().map(|n| (*n, Ty::F32)));
    }
    if mode == GroundMode::Rut {
        f.extend(["length", "progress"].iter().map(|n| (*n, Ty::F32)));
    }
    if mode.marked() && marks > 0 {
        f.push(("marks", Ty::Array(marks)));
    }
    f
}

/// How many marks a mode's shader has room for.
fn mark_room(mode: GroundMode) -> usize {
    let head = Layout::new(&fields(mode, 0)).slots;
    if head <= 16 { SLOTS - 16 } else { SLOTS - head }
}

/// A mode's shader: its blocks of the file, with its mark count.
fn shader(mode: GroundMode, marks: usize, layout: &Layout) -> String {
    let name = mode.name().to_uppercase();
    let picked = pick_blocks(SOURCE, &[name.as_str()]).replace("const GF_MARKS: i32 = 12;", &format!("const GF_MARKS: i32 = {marks};"));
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

/// Writes a layout's fields in order.
struct Put<'a> {
    layout: &'a Layout,
    out: [Vec4; SLOTS],
    next: usize,
}

impl Put<'_> {
    fn put<T: Field>(&mut self, name: &str, value: T) {
        debug_assert_eq!(self.layout.names[self.next], name);
        value.put(self.layout.at[self.next], &mut self.out);
        self.next += 1;
    }
}

/// One mark on the ground.
pub struct GroundField {
    shape: ShapeId,
    mode: GroundMode,
    layout: Layout,
    /// The events, as (x, z, time, strength): x and z are fractions of the radius, so a mark
    /// moves with the radius setting.
    marks: Vec<Vec4>,
    mark_count: usize,
    mark_next: usize,
    additive: bool,
    visible: bool,
    position: Vec3,
}

impl GroundField {
    pub fn new(fx: &mut Fx, options: GroundOptions) -> Self {
        let mode = options.mode;
        let marks = if mode.marked() { options.marks.max(1).min(mark_room(mode)) } else { 0 };
        let layout = Layout::new(&fields(mode, marks));
        let name = options.name.clone().unwrap_or_else(|| format!("GroundField:{}", mode.name()));
        let file = format!("vfx/ground_field_{}_{marks}{}.wesl", mode.name(), if options.depth_test { "" } else { "_over" });
        let path = format!("embedded://z3d_pack_spellbook/{file}");
        let mut desc = ShapeDesc::new(name, quad(options.depth_test), path.clone(), FxBlend::Premultiplied);
        desc.code = Some(shader(mode, marks, &layout));
        desc.vertex = Some(path);
        desc.reads_depth = true;
        desc.inside = !options.depth_test;
        desc.depth_bias = options.render_order.unwrap_or(if options.additive { 8.0 } else { 6.0 });
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        GroundField {
            shape,
            mode,
            layout,
            marks: vec![Vec4::new(0.0, 0.0, -1e4, 1.0); marks],
            mark_count: 0,
            mark_next: 0,
            additive: options.additive,
            visible: false,
            position: Vec3::ZERO,
        }
    }

    pub fn mode(&self) -> GroundMode {
        self.mode
    }

    pub fn draw_calls(&self) -> usize {
        1
    }

    /// How many marks it holds now.
    pub fn mark_count(&self) -> usize {
        self.mark_count
    }

    /// How many it can hold.
    pub fn marks(&self) -> usize {
        self.marks.len()
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, fx: &mut Fx, visible: bool) {
        self.visible = visible;
        fx.shapes.get_mut(self.shape).visible = visible;
    }

    /// Posts an event (POCK: a crater; RUT: a force sample at `z` of the way down the track).
    /// `x` and `z` are fractions of the radius in the field's frame, `time` is `fx.time`.
    pub fn mark(&mut self, x: f32, z: f32, time: f32, strength: f32) -> Option<&mut Vec4> {
        if self.marks.is_empty() {
            return None;
        }
        let i = self.mark_next;
        self.marks[i] = Vec4::new(x, z, time, strength);
        self.mark_next = (self.mark_next + 1) % self.marks.len();
        self.mark_count = (self.mark_count + 1).min(self.marks.len());
        Some(&mut self.marks[i])
    }

    pub fn clear_marks(&mut self) {
        self.mark_count = 0;
        self.mark_next = 0;
        self.marks.fill(Vec4::new(0.0, 0.0, -1e4, 1.0));
    }

    /// Laid over the floor, or added to it (`update` sets it from its params).
    pub fn set_additive(&mut self, additive: bool) {
        self.additive = additive;
    }

    /// Reads every measurement and places the quad: call it every frame the field shows.
    pub fn update(&mut self, fx: &mut Fx, p: &GroundParams) {
        let nf = p.noise_frequency;
        let ns = p.noise_strength;
        let nsp = p.noise_speed;
        let radius = p.radius.max(0.05);
        let length = p.length.max(0.2);
        let edge = p.edge.max(0.001);
        self.set_additive(p.additive);

        // The quad covers the mark and its feather, wander and relief.
        let pad = edge + radius * p.ragged + p.lift.max(p.thickness).max(0.0) * 4.0 + 0.6;
        let across = (radius + pad) * 2.0;
        let down = if self.mode == GroundMode::Rut { length + pad * 2.0 } else { across };
        if let Some(centre) = p.centre {
            // A rut runs downrange from its anchor.
            let slide = if self.mode == GroundMode::Rut { length * 0.5 } else { 0.0 };
            self.position.x = centre.x + p.yaw.sin() * slide;
            self.position.z = centre.z + p.yaw.cos() * slide;
        }
        self.position.y = p.height;

        // (The spellbook's glow multiplies the whole colour, which is linear in these four.)
        let glow = fx.g.glow;
        // The scene hooks' disruption field (in the world, as the shader reads it).
        let (disrupt_region, disrupt_power, disrupt_shard) = fx.hooks.disrupt_uniforms();
        let mut u = Put { layout: &self.layout, out: [Vec4::ZERO; SLOTS], next: 0 };
        u.put("anchor", self.position);
        u.put("color_base", p.color_base * glow);
        u.put("color_edge", p.color_edge * glow);
        u.put("color_glow", p.color_glow * glow);
        u.put("color_deep", p.color_deep * glow);
        u.put("disrupt_region", disrupt_region);
        u.put("disrupt_power", disrupt_power);
        u.put("quad_size", Vec2::new(across, down));
        u.put("wind", Vec2::new(p.wind_angle.sin(), p.wind_angle.cos()));
        u.put("yaw", p.yaw);
        u.put("radius", radius);
        u.put("seed", p.seed);
        u.put("grow", p.grow);
        u.put("recede", p.recede);
        u.put("edge", edge);
        u.put("ragged", p.ragged * ns);
        u.put("ragged_scale", p.ragged_scale * nf);
        u.put("warp", p.warp * ns);
        u.put("relief", p.relief);
        u.put("normal_step", p.normal_step.max(0.005));
        u.put("ambient", p.ambient);
        u.put("wrap", p.wrap);
        u.put("specular", p.specular);
        u.put("gloss", p.gloss.max(1.0));
        u.put("parallax", p.parallax);
        u.put("cell", p.cell.max(0.02));
        u.put("cell_jitter", p.cell_jitter);
        u.put("seam", p.seam.max(0.001));
        u.put("thickness", p.thickness.max(0.001));
        u.put("lift", p.lift);
        u.put("depth", p.depth);
        u.put("width", p.width.max(0.01));
        u.put("sharp", p.sharp);
        u.put("detail", p.detail);
        u.put("swirl", p.swirl);
        u.put("arms", p.arms.round().max(1.0));
        u.put("speed", p.speed * nsp);
        u.put("flow", p.flow * nsp);
        // (The shader's opacity carries the fade too.)
        u.put("opacity", p.fade * p.opacity * p.opacity_scale);
        u.put("emissive", p.emissive);
        u.put("depth_fade", p.depth_fade.max(0.001));
        u.put("additive", if self.additive { 1.0 } else { 0.0 });
        u.put("disrupt_grain", disrupt_shard.x);
        if self.mode == GroundMode::Rune {
            u.put("rings", p.rings.round().clamp(1.0, RUNE_RINGS as f32));
            u.put("ring_inner", p.ring_inner.clamp(0.02, 0.95));
            u.put("glyph_size", p.glyph_size.max(0.02));
            u.put("glyph_stroke", p.glyph_stroke.max(0.002));
            u.put("glyph_gap", p.glyph_gap.max(0.5));
            u.put("spin", p.spin);
            u.put("spin_falloff", p.spin_falloff);
            u.put("rule", p.rule.max(0.001));
            u.put("inscribe", p.inscribe);
            u.put("ignite", p.ignite);
            u.put("scorch", p.scorch);
            u.put("arm_start", p.arm_start.clamp(0.02, 1.0));
            u.put("arm_radius", p.arm_radius);
            u.put("arm_sides", p.arm_sides.round().max(3.0));
            u.put("arm_tangent", p.arm_tangent);
            u.put("arm_stroke", p.arm_stroke.max(0.001));
            u.put("arm_phase", p.arm_phase);
            u.put("arm_spin", p.arm_spin);
            u.put("tick_count", p.tick_count.round().max(4.0));
            u.put("tick_radius", p.tick_radius);
            u.put("tick_length", p.tick_length.max(0.001));
            u.put("tick_stroke", p.tick_stroke.max(0.001));
            u.put("tick_major", p.tick_major.round().max(1.0));
            u.put("tick_major_len", p.tick_major_len.max(0.0));
            u.put("sigil_start", p.sigil_start.clamp(0.03, 1.0));
            u.put("sigil_radius", p.sigil_radius.max(0.0));
            u.put("sigil_size", p.sigil_size.max(0.02));
            u.put("sigil_arms", p.sigil_arms.round().max(1.0));
            u.put("sigil_stroke", p.sigil_stroke.max(0.002));
            u.put("sigil_ring", p.sigil_ring.max(0.01));
            u.put("sigil_spin", p.sigil_spin);
        }
        if self.mode.marked() {
            u.put("mark_count", self.mark_count as f32);
            u.put("mark_life", p.mark_life.max(0.05));
            u.put("mark_radius", p.mark_radius.max(0.02));
        }
        if self.mode == GroundMode::Rut {
            u.put("length", length);
            u.put("progress", p.progress);
        }
        let mut out = u.out;
        if !self.marks.is_empty() {
            let at = self.layout.at[self.layout.at.len() - 1].0;
            out[at..at + self.marks.len()].copy_from_slice(&self.marks);
        }

        let shape = fx.shapes.get_mut(self.shape);
        shape.visible = self.visible;
        // (The shader places it by `anchor`; this is where it sorts among transparent things.)
        shape.transform.translation = self.position;
        let used = self.layout.slots;
        let head = used.min(16);
        shape.params[..head].copy_from_slice(&out[..head]);
        if used > 16 {
            shape.more[..used - 16].copy_from_slice(&out[16..used]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODES: [GroundMode; 10] = [
        GroundMode::Plate,
        GroundMode::Rune,
        GroundMode::Pock,
        GroundMode::Rut,
        GroundMode::Wet,
        GroundMode::Pustule,
        GroundMode::Funnel,
        GroundMode::Scour,
        GroundMode::Lattice,
        GroundMode::Pool,
    ];

    /// The `u_name` numbers a shader reads.
    pub(crate) fn reads(source: &str) -> Vec<String> {
        let mut names = Vec::new();
        let code: String = source.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
        let bytes = code.as_bytes();
        let mut i = 0;
        while let Some(at) = code[i..].find("u_") {
            let start = i + at;
            let mut end = start + 2;
            while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                end += 1;
            }
            let fresh = start == 0 || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
            if fresh && end < bytes.len() && bytes[end] == b'(' {
                let name = code[start + 2..end].to_string();
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            i = end;
        }
        names
    }

    #[test]
    fn ground_field_modes_each_get_their_own_shader_and_numbers() {
        for mode in MODES {
            let marks = if mode.marked() { 12 } else { 0 };
            let layout = Layout::new(&fields(mode, marks));
            let name = mode.name().to_uppercase();
            let picked = pick_blocks(SOURCE, &[name.as_str()]);
            assert!(!picked.lines().any(|l| l.trim_start().starts_with("//#")), "{mode:?}");
            assert_eq!(picked.matches("fn gf_height(").count(), if mode == GroundMode::Rune { 0 } else { 1 }, "{mode:?}");
            assert_eq!(picked.lines().count(), SOURCE.lines().count());
            // Every number the mode's shader reads is one `update` writes.
            for name in reads(&picked) {
                assert!(layout.names.contains(&name.as_str()), "{mode:?} reads u_{name}, which isn't written");
            }
        }
    }

    #[test]
    fn ground_field_marks_fit_the_shape() {
        // The 64 craters the biggest spell asks for.
        assert_eq!(mark_room(GroundMode::Pock), 64);
        assert!(mark_room(GroundMode::Rut) >= 32);
        assert!(Layout::new(&fields(GroundMode::Pock, 64)).slots <= SLOTS);
        assert!(Layout::new(&fields(GroundMode::Rune, 0)).slots <= SLOTS);
    }

    #[test]
    fn pick_blocks_keeps_the_named_blocks() {
        let source = "a\n//#if X Y\nb\n//#else\nc\n//#endif\n//#if !X\nd\n//#endif\ne\n";
        assert_eq!(pick_blocks(source, &["X"]), "a\n\nb\n\n\n\n\n\n\ne\n");
        assert_eq!(pick_blocks(source, &["Z"]), "a\n\n\n\nc\n\n\nd\n\ne\n");
    }
}
