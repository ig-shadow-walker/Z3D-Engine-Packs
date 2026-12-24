//! A flat reflector (the reference's `vfx/Mirror`): a quad that shows what lies along the
//! reflected view ray, blurred by a jittered disc of `roughness × blur_radius`, stretched along
//! the normal's screen direction, rippled in world metres, weighted by a fresnel term over a base
//! colour, and cut to a rectangle or an ellipse with a soft edge.
//!
//! The reference renders the scene a second time from a camera mirrored about the plane into a
//! small picture (capped at two a frame, handed out by priority). There is no second scene pass
//! here: each fragment works out the mirrored camera's ray for every lookup the reference makes
//! in that picture and reads the engine's stand-in sky (`env_reflect`) along it. So the
//! reflection has no objects in it and no parallax; `resolution`, `priority` and the budget are
//! kept and reported but change nothing.
//!
//! ```ignore
//! // In a spell's `new`:
//! let sheet = Mirror::new(fx, MirrorOptions { double_sided: false, name: "blackice.sheet".into(), ..default() });
//! // Each frame:
//! sheet.set_placement(centre, Vec3::Y, c.direction);
//! sheet.update(fx, &MirrorParams { width, height, roughness, ..default() });
//! sheet.set_visible(fx, opacity > 0.02);
//! // In `on_destroy`:
//! sheet.set_visible(fx, false);
//! ```

use std::sync::atomic::{AtomicUsize, Ordering};

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::quads::upright_quad;

static BUDGET_MAX: AtomicUsize = AtomicUsize::new(2);
static LIVE: AtomicUsize = AtomicUsize::new(0);

/// The reference's `mirrorBudget`: the cap on reflection renders a frame and the live tally.
/// There is no reflection pass, so every visible mirror reflects every frame and nothing is
/// skipped or costs a draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MirrorBudget {
    pub max: usize,
    pub live: usize,
    pub rendered: usize,
    pub skipped: usize,
    pub calls: usize,
    pub triangles: usize,
}

pub fn mirror_budget() -> MirrorBudget {
    let live = LIVE.load(Ordering::Relaxed);
    MirrorBudget { max: BUDGET_MAX.load(Ordering::Relaxed), live, rendered: live, skipped: 0, calls: 0, triangles: 0 }
}

/// Sets the cap (0..8). Kept for the reference's API; it limits nothing here.
pub fn set_mirror_budget(n: f32) -> usize {
    let max = n.round().clamp(0.0, 8.0) as usize;
    BUDGET_MAX.store(max, Ordering::Relaxed);
    max
}

/// How a mirror is made (the reference's constructor options; it has no layers here).
#[derive(Clone)]
pub struct MirrorOptions {
    /// The reflection picture's edge in pixels (64..1024). Kept and reported only.
    pub resolution: f32,
    /// Later numbers draw over earlier ones.
    pub render_order: f32,
    /// Reflects from both sides (the plane turns to face the eye). Single-sided and seen from
    /// behind, it shows only its base colour.
    pub double_sided: bool,
    pub depth_write: bool,
    pub name: String,
}

impl Default for MirrorOptions {
    fn default() -> Self {
        MirrorOptions { resolution: 384.0, render_order: 4.0, double_sided: true, depth_write: false, name: "Mirror".into() }
    }
}

/// A mirror's numbers for a frame (the reference's `update` argument; the defaults are its
/// `DEFAULTS`). Colours are linear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MirrorParams {
    /// Metres along the placement's `along` axis, and along the other in-plane axis.
    pub width: f32,
    pub height: f32,
    pub opacity: f32,
    /// 0..1 of the half-extent.
    pub edge_fade: f32,
    /// 0 rectangle, 1 ellipse.
    pub corner: f32,
    /// The blur jitter's dice roll.
    pub seed: f32,

    /// Pixels. Kept and reported only.
    pub resolution: f32,
    pub reflectivity: f32,
    /// 0..1 how much the grazing angle shapes the reflection.
    pub fresnel: f32,
    pub fresnel_power: f32,

    /// 0 mirror-smooth, 1 fully scattered.
    pub roughness: f32,
    /// Reflection-picture radius at roughness 1.
    pub blur_radius: f32,
    /// 1..12.
    pub blur_taps: f32,
    /// Elongation along the normal's screen direction.
    pub rough_stretch: f32,

    /// Picture-space amplitude.
    pub ripple: f32,
    /// Cycles a metre.
    pub ripple_scale: f32,
    /// Metres a second.
    pub ripple_speed: f32,

    /// Claim on the per-frame budget. Kept only.
    pub priority: f32,

    /// Multiplies the reflection.
    pub color_tint: Vec3,
    /// What shows where it doesn't reflect.
    pub color_base: Vec3,
}

fn colour(text: &str) -> Vec3 {
    hex(text).unwrap_or(Vec3::ONE)
}

impl Default for MirrorParams {
    fn default() -> Self {
        MirrorParams {
            width: 4.0,
            height: 4.0,
            opacity: 1.0,
            edge_fade: 0.12,
            corner: 0.0,
            seed: 0.0,
            resolution: 384.0,
            reflectivity: 0.85,
            fresnel: 0.35,
            fresnel_power: 2.4,
            roughness: 0.25,
            blur_radius: 0.035,
            blur_taps: 6.0,
            rough_stretch: 1.2,
            ripple: 0.0,
            ripple_scale: 1.4,
            ripple_speed: 0.5,
            priority: 1.0,
            color_tint: colour("#ffffff"),
            color_base: colour("#0a1116"),
        }
    }
}

/// Every key with its default (the reference's `mirrorParams()`).
pub fn mirror_params() -> MirrorParams {
    MirrorParams::default()
}

fx_uniforms! {
    pub struct MirrorU {
        anchor: Vec3,
        size: Vec2,
        axis_x: Vec3,
        axis_y: Vec3,
        double_sided: f32,
        roughness: f32,
        blur_radius: f32,
        blur_taps: f32,
        rough_stretch: f32,
        reflectivity: f32,
        fresnel: f32,
        fresnel_power: f32,
        ripple: f32,
        ripple_scale: f32,
        ripple_speed: f32,
        opacity: f32,
        edge_fade: f32,
        corner: f32,
        seed: f32,
        color_tint: Vec3,
        color_base: Vec3,
    }
}

/// One mirror. A spell owns it, places it and feeds it its numbers each frame.
pub struct Mirror {
    pub double_sided: bool,
    /// Claim on the per-frame budget (re-read every update). Kept only.
    pub priority: f32,
    /// What the last reflection cost: always 0, there is no pass.
    pub last_calls: usize,
    pub last_triangles: usize,
    shape: ShapeId,
    resolution: f32,
    anchor: Vec3,
    axis_x: Vec3,
    axis_y: Vec3,
    visible: bool,
    disposed: bool,
}

fn clamp_resolution(value: f32) -> f32 {
    value.round().clamp(64.0, 1024.0)
}

impl Mirror {
    pub fn new(fx: &mut Fx, options: MirrorOptions) -> Self {
        let mut desc = shape_desc::<MirrorU>(format!("{}:mirror", options.name), upright_quad(), "vfx/mirror.wesl", include_str!("mirror.wesl"), FxBlend::Blend, true);
        desc.double_sided = true;
        desc.depth_write = options.depth_write;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        let mut mirror = Mirror {
            double_sided: options.double_sided,
            priority: 1.0,
            last_calls: 0,
            last_triangles: 0,
            shape,
            resolution: clamp_resolution(options.resolution),
            anchor: Vec3::ZERO,
            axis_x: Vec3::X,
            axis_y: Vec3::Z,
            visible: false,
            disposed: false,
        };
        let resolution = mirror.resolution;
        mirror.update(fx, &MirrorParams { resolution, ..default() });
        mirror
    }

    /// Its shape (the reference's `object3D`).
    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    /// One: the surface.
    pub fn draw_calls(&self) -> usize {
        1
    }

    /// The reflection picture's edge in pixels.
    pub fn resolution(&self) -> f32 {
        self.resolution
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    /// Shows or hides it (and counts it in the budget's `live`).
    pub fn set_visible(&mut self, fx: &mut Fx, v: bool) {
        let on = v && !self.disposed;
        fx.shapes.get_mut(self.shape).visible = on;
        if on == self.visible {
            return;
        }
        self.visible = on;
        if on {
            LIVE.fetch_add(1, Ordering::Relaxed);
        } else {
            let _ = LIVE.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| Some(n.saturating_sub(1)));
        }
    }

    /// Puts the plane somewhere (every frame): `anchor` its centre in cast space, `normal` the
    /// surface normal (world up for a floor), `along` an in-plane hint for the `width` axis, made
    /// square to the normal.
    pub fn set_placement(&mut self, anchor: Vec3, normal: Vec3, along: Vec3) -> &mut Self {
        let n = normal.normalize_or_zero();
        let mut ax = along - n * along.dot(n);
        if ax.length_squared() < 1e-8 {
            // `along` was parallel to the normal: any in-plane axis will do.
            ax = Vec3::X - n * n.x;
            if ax.length_squared() < 1e-8 {
                ax = Vec3::Z - n * n.z;
            }
        }
        let ax = ax.normalize_or_zero();
        self.anchor = anchor;
        self.axis_x = ax;
        self.axis_y = n.cross(ax).normalize_or_zero();
        self
    }

    /// Feeds it a frame's numbers (every frame).
    pub fn update(&mut self, fx: &mut Fx, p: &MirrorParams) -> &mut Self {
        MirrorU {
            anchor: self.anchor,
            size: Vec2::new(p.width, p.height),
            axis_x: self.axis_x,
            axis_y: self.axis_y,
            double_sided: if self.double_sided { 1.0 } else { 0.0 },
            roughness: p.roughness,
            blur_radius: p.blur_radius,
            blur_taps: p.blur_taps,
            rough_stretch: p.rough_stretch,
            reflectivity: p.reflectivity,
            fresnel: p.fresnel,
            fresnel_power: p.fresnel_power,
            ripple: p.ripple,
            ripple_scale: p.ripple_scale,
            ripple_speed: p.ripple_speed,
            opacity: p.opacity,
            edge_fade: p.edge_fade,
            corner: p.corner,
            seed: p.seed,
            color_tint: p.color_tint,
            color_base: p.color_base,
        }
        .set(fx.shapes.get_mut(self.shape));
        // (The shader places it by `anchor`; this is where it sorts among transparent things.)
        fx.shapes.get_mut(self.shape).transform.translation = self.anchor;
        self.priority = p.priority;
        self.resolution = clamp_resolution(p.resolution);
        self
    }

    /// Hides it for good (the reference's `dispose`: the shape itself lives as long as the spell).
    pub fn dispose(&mut self, fx: &mut Fx) {
        self.set_visible(fx, false);
        self.disposed = true;
    }
}
