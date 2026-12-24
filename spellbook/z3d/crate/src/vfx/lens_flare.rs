//! A lens flare anchored to a world point (the reference's `vfx/LensFlare`): the core with its
//! iris starburst and halo, the anamorphic streak, the wide iris ring and a train of ghosts along
//! the line from the source through the frame's centre.
//!
//! It belongs to the camera, not the world: one shape drawn after everything with no depth test,
//! placed in NDC by its shader (sizes are fractions of the frame), and dimmed by hand: the depth
//! prepass is read round the source's screen point with a disc of taps, and the whole flare is
//! scaled by the share of that disc that is showing. One draw for every element.
//!
//! ```ignore
//! // In a spell's `new`:
//! let flare = LensFlare::new(fx, LensFlareOptions { ghosts: 8, name: Some("solarlens.flare".into()), ..default() });
//! // Each frame:
//! flare.set_anchor(point);
//! flare.update(fx, &LensFlareParams { intensity, occ_radius, ghosts: 5.0, ..default() });
//! flare.set_visible(fx, intensity > 0.005);
//! // In `on_destroy`:
//! flare.set_visible(fx, false);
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

/// The element roles, in instance order (the reference's `FlareRole`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlareRole {
    /// The source: hot core, iris starburst, tight halo.
    Core = 0,
    /// The horizontal anamorphic smear.
    Streak = 1,
    /// The wide, dim, chromatic iris ring.
    Ring = 2,
    /// Index 3 and up: the ghost train.
    Ghost = 3,
}

/// Elements that exist whatever the ghost count.
const FIXED_INSTANCES: usize = 3;
/// The most ghosts a flare can hold.
pub const MAX_FLARE_GHOSTS: usize = 8;
/// The occlusion kernel's ceiling.
const MAX_OCC_TAPS: f32 = 9.0;

/// How a flare is made (the reference's constructor options).
#[derive(Clone)]
pub struct LensFlareOptions {
    /// Ghosts built: the capacity `ghosts` in the params is clamped to.
    pub ghosts: usize,
    /// Later numbers draw over earlier ones (default 3000: after the scene).
    pub render_order: f32,
    pub name: Option<String>,
}

impl Default for LensFlareOptions {
    fn default() -> Self {
        LensFlareOptions { ghosts: MAX_FLARE_GHOSTS, render_order: 3000.0, name: None }
    }
}

/// A flare's numbers for a frame (the reference's `lensFlareParams()`; the defaults are its
/// `DEFAULTS`). Sizes are fractions of the frame's height unless said otherwise. Colours are linear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensFlareParams {
    // Master.
    /// Multiplies every element.
    pub intensity: f32,
    pub opacity: f32,
    /// Spike jitter, ghost scatter, streak grain.
    pub seed: f32,
    /// Linear-light ceiling of the hue-preserving shoulder.
    pub headroom: f32,

    // Occlusion.
    /// 0..1: how much the depth test dims the flare.
    pub occlusion: f32,
    /// Screen fraction: the source's apparent half-size.
    pub occ_radius: f32,
    /// 1..9 kernel taps.
    pub occ_taps: f32,
    /// Metres over which the depth compare feathers.
    pub occ_fade: f32,
    /// Radians: turns the kernel off the pixel grid.
    pub occ_spin: f32,

    // Framing.
    /// |NDC| where the flare starts fading out of frame, and where it is gone.
    pub edge_start: f32,
    pub edge_end: f32,

    // Core and starburst.
    pub core_size: f32,
    pub core_glow: f32,
    /// Iris blades; odd counts throw twice as many spikes.
    pub burst_blades: f32,
    pub burst_length: f32,
    pub burst_sharp: f32,
    /// 0..1 per-spike length variation.
    pub burst_jitter: f32,
    /// Radians.
    pub burst_spin: f32,
    pub halo_size: f32,
    /// A fraction of `halo_size`.
    pub halo_width: f32,
    pub halo_glow: f32,

    // Anamorphic streak.
    /// A fraction of the frame's width, per side.
    pub streak_length: f32,
    pub streak_thickness: f32,
    pub streak_falloff: f32,
    pub streak_tight: f32,
    pub streak_glow: f32,
    /// Radians off horizontal.
    pub streak_tilt: f32,
    pub streak_grain: f32,
    /// 0..1 mix towards `color_streak_edge` at the ends.
    pub streak_chroma: f32,

    // Ghost train.
    /// 0..8.
    pub ghosts: f32,
    /// The first ghost, as a fraction of source to centre.
    pub ghost_spacing: f32,
    /// Added per ghost.
    pub ghost_stride: f32,
    pub ghost_scatter: f32,
    pub ghost_size: f32,
    /// Multiplied per ghost.
    pub ghost_size_step: f32,
    pub ghost_size_scatter: f32,
    /// One iris for the whole flare.
    pub ghost_blades: f32,
    /// 0 polygon, 1 disc.
    pub ghost_round: f32,
    pub ghost_round_step: f32,
    /// Radians per ghost.
    pub ghost_spin: f32,
    pub ghost_fill: f32,
    pub ghost_rim: f32,
    /// In apothems.
    pub ghost_rim_width: f32,
    pub ghost_soft: f32,
    pub ghost_chroma: f32,
    pub ghost_glow: f32,

    // Iris ring.
    /// 0 hides it.
    pub ring: f32,
    /// A fraction of source to centre; past 1 is the far side.
    pub ring_spacing: f32,
    pub ring_size: f32,
    pub ring_width: f32,
    pub ring_blades: f32,
    pub ring_chroma: f32,
    pub ring_glow: f32,

    pub color_core: Vec3,
    pub color_halo: Vec3,
    pub color_streak: Vec3,
    pub color_streak_edge: Vec3,
    pub color_ghost_a: Vec3,
    pub color_ghost_b: Vec3,
    pub color_ghost_c: Vec3,
    pub color_ghost_d: Vec3,
    pub color_ring: Vec3,
}

fn colour(text: &str) -> Vec3 {
    hex(text).unwrap_or(Vec3::ONE)
}

impl Default for LensFlareParams {
    fn default() -> Self {
        LensFlareParams {
            intensity: 1.0,
            opacity: 1.0,
            seed: 0.0,
            headroom: 6.0,
            occlusion: 1.0,
            occ_radius: 0.02,
            occ_taps: 7.0,
            occ_fade: 0.6,
            occ_spin: 0.0,
            edge_start: 0.8,
            edge_end: 1.35,
            core_size: 0.02,
            core_glow: 2.4,
            burst_blades: 6.0,
            burst_length: 0.12,
            burst_sharp: 26.0,
            burst_jitter: 0.35,
            burst_spin: 0.35,
            halo_size: 0.05,
            halo_width: 0.35,
            halo_glow: 0.7,
            streak_length: 0.3,
            streak_thickness: 0.014,
            streak_falloff: 2.2,
            streak_tight: 9.0,
            streak_glow: 1.3,
            streak_tilt: 0.0,
            streak_grain: 0.35,
            streak_chroma: 0.7,
            ghosts: 5.0,
            ghost_spacing: 0.34,
            ghost_stride: 0.3,
            ghost_scatter: 0.1,
            ghost_size: 0.045,
            ghost_size_step: 0.88,
            ghost_size_scatter: 0.25,
            ghost_blades: 6.0,
            ghost_round: 0.1,
            ghost_round_step: 0.14,
            ghost_spin: 0.5,
            ghost_fill: 0.3,
            ghost_rim: 0.9,
            ghost_rim_width: 0.14,
            ghost_soft: 0.22,
            ghost_chroma: 0.5,
            ghost_glow: 1.0,
            ring: 1.0,
            ring_spacing: 1.15,
            ring_size: 0.26,
            ring_width: 0.03,
            ring_blades: 6.0,
            ring_chroma: 1.0,
            ring_glow: 0.45,
            color_core: colour("#fff4dc"),
            color_halo: colour("#ffd7a0"),
            color_streak: colour("#bfe4ff"),
            color_streak_edge: colour("#2f5cff"),
            color_ghost_a: colour("#ffd9a0"),
            color_ghost_b: colour("#ff7fae"),
            color_ghost_c: colour("#7fe0d0"),
            color_ghost_d: colour("#8fa8ff"),
            color_ring: colour("#9fd8ff"),
        }
    }
}

fx_uniforms! {
    pub struct LensFlareU {
        anchor: Vec3,
        occlusion: f32,
        occ_radius: f32,
        occ_taps: f32,
        occ_fade: f32,
        occ_spin: f32,
        edge_start: f32,
        edge_end: f32,
        intensity: f32,
        opacity: f32,
        seed: f32,
        headroom: f32,
        core_size: f32,
        core_glow: f32,
        burst_blades: f32,
        burst_length: f32,
        burst_sharp: f32,
        burst_jitter: f32,
        burst_spin: f32,
        halo_size: f32,
        halo_width: f32,
        halo_glow: f32,
        streak_length: f32,
        streak_thickness: f32,
        streak_falloff: f32,
        streak_tight: f32,
        streak_glow: f32,
        streak_tilt: f32,
        streak_grain: f32,
        streak_chroma: f32,
        ghost_count: f32,
        ghost_spacing: f32,
        ghost_stride: f32,
        ghost_scatter: f32,
        ghost_size: f32,
        ghost_size_step: f32,
        ghost_size_scatter: f32,
        ghost_blades: f32,
        ghost_round: f32,
        ghost_round_step: f32,
        ghost_spin: f32,
        ghost_fill: f32,
        ghost_rim: f32,
        ghost_rim_width: f32,
        ghost_soft: f32,
        ghost_chroma: f32,
        ghost_glow: f32,
        ring: f32,
        ring_spacing: f32,
        ring_size: f32,
        ring_width: f32,
        ring_blades: f32,
        ring_chroma: f32,
        ring_glow: f32,
        color_core: Vec3,
        color_halo: Vec3,
        color_streak: Vec3,
        color_streak_edge: Vec3,
        color_ghost_a: Vec3,
        color_ghost_b: Vec3,
        color_ghost_c: Vec3,
        color_ghost_d: Vec3,
        color_ring: Vec3,
        global_glow: f32,
        shader_intensity: f32,
    }
}

/// One quad per element, -1..1, with its role and ghost ordinal in fx0.
fn flare_mesh(total: usize) -> Mesh {
    let mut positions = Vec::with_capacity(total * 4);
    let mut roles = Vec::with_capacity(total * 4);
    let mut indices = Vec::with_capacity(total * 6);
    for i in 0..total {
        let (role, slot) = if i < FIXED_INSTANCES { (i as f32, 0.0) } else { (FlareRole::Ghost as i32 as f32, (i - FIXED_INSTANCES) as f32) };
        let base = positions.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            positions.push([x, y, 0.0f32]);
            roles.push([role, slot, 0.0, 0.0]);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], roles);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// One flare. A spell owns it, anchors it and feeds it its numbers each frame.
pub struct LensFlare {
    /// How many ghosts exist: `update` can't draw more.
    pub capacity: usize,
    shape: ShapeId,
    anchor: Vec3,
    visible: bool,
}

impl LensFlare {
    pub fn new(fx: &mut Fx, options: LensFlareOptions) -> Self {
        let capacity = options.ghosts.min(MAX_FLARE_GHOSTS);
        let label = options.name.map(|n| format!("{n}:flare")).unwrap_or_else(|| "LensFlare".into());
        let mut desc = shape_desc::<LensFlareU>(label, flare_mesh(FIXED_INSTANCES + capacity), "vfx/lens_flare.wesl", include_str!("lens_flare.wesl"), FxBlend::Add, true);
        // On the lens, so in front of everything: the occlusion is the shader's own.
        desc.depth_always = true;
        desc.reads_depth = true;
        desc.double_sided = true;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        let mut flare = LensFlare { capacity, shape, anchor: Vec3::ZERO, visible: false };
        flare.update(fx, &LensFlareParams::default());
        flare
    }

    /// Its shape (the reference's `object3D`).
    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    /// Always one.
    pub fn draw_calls(&self) -> usize {
        1
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, fx: &mut Fx, on: bool) {
        self.visible = on;
        fx.shapes.get_mut(self.shape).visible = on;
    }

    /// Pins the flare to a point in cast space, metres.
    pub fn set_anchor(&mut self, v: Vec3) -> &mut Self {
        self.anchor = v;
        self
    }

    pub fn set_anchor_xyz(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.anchor = Vec3::new(x, y, z);
        self
    }

    /// Where the flare hangs now.
    pub fn anchor(&self) -> Vec3 {
        self.anchor
    }

    /// Feeds it a frame's numbers (every frame).
    pub fn update(&mut self, fx: &mut Fx, p: &LensFlareParams) -> &mut Self {
        let ghosts = p.ghosts.round().clamp(0.0, self.capacity as f32);
        LensFlareU {
            anchor: self.anchor,
            occlusion: p.occlusion,
            occ_radius: p.occ_radius,
            occ_taps: p.occ_taps.clamp(1.0, MAX_OCC_TAPS),
            occ_fade: p.occ_fade,
            occ_spin: p.occ_spin,
            edge_start: p.edge_start,
            edge_end: p.edge_end,
            intensity: p.intensity,
            opacity: p.opacity,
            seed: p.seed,
            headroom: p.headroom,
            core_size: p.core_size,
            core_glow: p.core_glow,
            burst_blades: p.burst_blades,
            burst_length: p.burst_length,
            burst_sharp: p.burst_sharp,
            burst_jitter: p.burst_jitter,
            burst_spin: p.burst_spin,
            halo_size: p.halo_size,
            halo_width: p.halo_width,
            halo_glow: p.halo_glow,
            streak_length: p.streak_length,
            streak_thickness: p.streak_thickness,
            streak_falloff: p.streak_falloff,
            streak_tight: p.streak_tight,
            streak_glow: p.streak_glow,
            streak_tilt: p.streak_tilt,
            streak_grain: p.streak_grain,
            streak_chroma: p.streak_chroma,
            ghost_count: ghosts,
            ghost_spacing: p.ghost_spacing,
            ghost_stride: p.ghost_stride,
            ghost_scatter: p.ghost_scatter,
            ghost_size: p.ghost_size,
            ghost_size_step: p.ghost_size_step,
            ghost_size_scatter: p.ghost_size_scatter,
            ghost_blades: p.ghost_blades,
            ghost_round: p.ghost_round,
            ghost_round_step: p.ghost_round_step,
            ghost_spin: p.ghost_spin,
            ghost_fill: p.ghost_fill,
            ghost_rim: p.ghost_rim,
            ghost_rim_width: p.ghost_rim_width,
            ghost_soft: p.ghost_soft,
            ghost_chroma: p.ghost_chroma,
            ghost_glow: p.ghost_glow,
            ring: p.ring,
            ring_spacing: p.ring_spacing,
            ring_size: p.ring_size,
            ring_width: p.ring_width,
            ring_blades: p.ring_blades,
            ring_chroma: p.ring_chroma,
            ring_glow: p.ring_glow,
            color_core: p.color_core,
            color_halo: p.color_halo,
            color_streak: p.color_streak,
            color_streak_edge: p.color_streak_edge,
            color_ghost_a: p.color_ghost_a,
            color_ghost_b: p.color_ghost_b,
            color_ghost_c: p.color_ghost_c,
            color_ghost_d: p.color_ghost_d,
            color_ring: p.color_ring,
            // The reference's shared glow and shader intensity.
            global_glow: fx.g.glow,
            shader_intensity: fx.g.shader_intensity,
        }
        .set(fx.shapes.get_mut(self.shape));
        // (The shader places it; this is where it sorts, with the bias putting it last.)
        fx.shapes.get_mut(self.shape).transform.translation = self.anchor;
        self
    }

    /// Hides it (the reference's `dispose`: the shape itself lives as long as the spell).
    pub fn dispose(&mut self, fx: &mut Fx) {
        self.set_visible(fx, false);
    }
}
