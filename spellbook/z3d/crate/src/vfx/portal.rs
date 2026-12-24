//! A hole, not a decal (the reference's `vfx/Portal`): a disc or a slit with something behind it.
//!
//! One shape, drawn premultiplied: the interior is opaque black with three parallaxing star
//! shells and a nebula (it removes the stage), the fracture rim and its crown of cracks are
//! added light. `open` is not a scale: it sweeps a threshold over a ragged field, so the hole
//! tears open and closes in the same places. `parallax` (1 is geometrically honest) is the number
//! that makes it a hole in space instead of a hole in a wall.
//!
//! The depth test is on and depth writing off, so nearer solid things hide it; with
//! `write_depth` the solid part of the hole also writes depth (hiding later transparents, with a
//! hard edge).
//!
//! ```ignore
//! // In a spell's `new`:
//! let rift = Portal::new(fx, PortalOptions { render_order: 7.0, name: "voidrift.rift".into(), ..default() });
//! // In `on_spawn`:
//! rift.set_visible(fx, true);
//! // Each frame:
//! rift.set_placement(centre, c.direction, up);
//! rift.update(fx, &PortalParams { radius_x: half, radius_y: width, open, seam, ..default() });
//! // In `on_destroy`:
//! rift.set_visible(fx, false);
//! ```
//!
//! Pair it with a [`crate::vfx::distortion::DistortionField`] in `Lens` mode at the same anchor
//! for the ring of bent floor round the edge: the portal bends nothing itself.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::quads::upright_quad;

/// How a portal is made (the reference's constructor options).
#[derive(Clone)]
pub struct PortalOptions {
    /// Faces the camera instead of using [`Portal::set_placement`].
    pub billboard: bool,
    /// The solid part of the hole writes depth.
    pub write_depth: bool,
    /// Later numbers draw over earlier ones.
    pub render_order: f32,
    pub name: String,
}

impl Default for PortalOptions {
    fn default() -> Self {
        PortalOptions { billboard: false, write_depth: false, render_order: 6.0, name: "Portal".into() }
    }
}

/// A portal's numbers for a frame (the reference's `update` argument; the defaults are its
/// `DEFAULTS`). Colours are linear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalParams {
    // The shape.
    /// Half-extents in metres: equal makes a disc, unequal a slit.
    pub radius_x: f32,
    pub radius_y: f32,
    /// 0..1 extra quad round the aperture for the cracks.
    pub margin: f32,
    pub seed: f32,
    pub opacity: f32,

    // The tear.
    /// 0..1 (not a scale).
    pub open: f32,
    /// 0 unzips from the centre, 1 from the long centreline.
    pub seam: f32,
    pub tear_jag: f32,
    /// Cycles a metre of the crack grain.
    pub tear_scale: f32,
    /// Hz.
    pub tear_crawl: f32,
    pub edge_soft: f32,

    // The fracture.
    pub rim: f32,
    pub rim_glow: f32,
    pub core: f32,
    pub core_glow: f32,
    pub throat: f32,
    pub throat_glow: f32,
    pub crack_count: f32,
    pub crack_width: f32,
    pub crack_length: f32,
    pub crack_glow: f32,

    // The interior.
    /// 1 is geometrically honest.
    pub parallax: f32,
    /// Radians a second.
    pub swirl: f32,
    pub interior_fade: f32,
    pub star_size: f32,
    pub star_twinkle: f32,
    pub star_gain: f32,
    /// Stars a metre, per shell.
    pub star_scale_a: f32,
    pub star_scale_b: f32,
    pub star_scale_c: f32,
    /// Metres behind the plane, per shell.
    pub star_depth_a: f32,
    pub star_depth_b: f32,
    pub star_depth_c: f32,
    /// Radians a second, per shell.
    pub star_drift_a: f32,
    pub star_drift_b: f32,
    pub star_drift_c: f32,
    pub nebula_scale: f32,
    pub nebula_speed: f32,
    pub nebula_gain: f32,
    pub nebula_depth: f32,

    pub color_void: Vec3,
    pub color_rim: Vec3,
    pub color_core: Vec3,
    pub color_crack: Vec3,
    pub color_throat: Vec3,
    pub color_star_a: Vec3,
    pub color_star_b: Vec3,
    pub color_star_c: Vec3,
    pub color_nebula_a: Vec3,
    pub color_nebula_b: Vec3,
}

fn colour(text: &str) -> Vec3 {
    hex(text).unwrap_or(Vec3::ONE)
}

impl Default for PortalParams {
    fn default() -> Self {
        PortalParams {
            radius_x: 1.6,
            radius_y: 1.6,
            margin: 0.45,
            seed: 0.0,
            opacity: 1.0,
            open: 1.0,
            seam: 0.0,
            tear_jag: 0.65,
            tear_scale: 1.8,
            tear_crawl: 0.12,
            edge_soft: 0.045,
            rim: 0.035,
            rim_glow: 2.4,
            core: 0.01,
            core_glow: 5.0,
            throat: 0.16,
            throat_glow: 0.6,
            crack_count: 14.0,
            crack_width: 0.09,
            crack_length: 0.22,
            crack_glow: 1.8,
            parallax: 1.6,
            swirl: 0.05,
            interior_fade: 0.35,
            star_size: 0.045,
            star_twinkle: 0.35,
            star_gain: 1.0,
            star_scale_a: 2.6,
            star_scale_b: 5.2,
            star_scale_c: 9.5,
            star_depth_a: 2.5,
            star_depth_b: 7.0,
            star_depth_c: 18.0,
            star_drift_a: 0.03,
            star_drift_b: 0.017,
            star_drift_c: 0.008,
            nebula_scale: 0.22,
            nebula_speed: 0.05,
            nebula_gain: 0.55,
            nebula_depth: 11.0,
            color_void: colour("#000000"),
            color_rim: colour("#b07aff"),
            color_core: colour("#ffffff"),
            color_crack: colour("#8a5fd0"),
            color_throat: colour("#3a1a6a"),
            color_star_a: colour("#ffffff"),
            color_star_b: colour("#c0d0ff"),
            color_star_c: colour("#8a7aff"),
            color_nebula_a: colour("#12061f"),
            color_nebula_b: colour("#5a2ea0"),
        }
    }
}

fx_uniforms! {
    pub struct PortalU {
        billboard: f32,
        write_depth: f32,
        anchor: Vec3,
        size: Vec2,
        axis_x: Vec3,
        axis_y: Vec3,
        radii: Vec2,
        open: f32,
        seam: f32,
        tear_jag: f32,
        tear_scale: f32,
        tear_crawl: f32,
        edge_soft: f32,
        seed: f32,
        opacity: f32,
        rim: f32,
        rim_glow: f32,
        core: f32,
        core_glow: f32,
        throat: f32,
        throat_glow: f32,
        crack_count: f32,
        crack_width: f32,
        crack_length: f32,
        crack_glow: f32,
        parallax: f32,
        swirl: f32,
        interior_fade: f32,
        star_size: f32,
        star_twinkle: f32,
        star_gain: f32,
        star_scale: Vec3,
        star_depth: Vec3,
        star_drift: Vec3,
        nebula_scale: f32,
        nebula_speed: f32,
        nebula_gain: f32,
        nebula_depth: f32,
        color_void: Vec3,
        color_rim: Vec3,
        color_core: Vec3,
        color_crack: Vec3,
        color_throat: Vec3,
        color_star_a: Vec3,
        color_star_b: Vec3,
        color_star_c: Vec3,
        color_nebula_a: Vec3,
        color_nebula_b: Vec3,
        global_glow: f32,
        shader_intensity: f32,
    }
}

/// One portal. A spell owns it, places it and feeds it its numbers each frame.
pub struct Portal {
    pub billboard: bool,
    pub write_depth: bool,
    shape: ShapeId,
    anchor: Vec3,
    axis_x: Vec3,
    axis_y: Vec3,
    visible: bool,
}

impl Portal {
    pub fn new(fx: &mut Fx, options: PortalOptions) -> Self {
        let mut desc = shape_desc::<PortalU>(format!("{}:surface", options.name), upright_quad(), "vfx/portal.wesl", include_str!("portal.wesl"), FxBlend::Premultiplied, true);
        desc.double_sided = true;
        desc.depth_write = options.write_depth;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        let mut portal = Portal { billboard: options.billboard, write_depth: options.write_depth, shape, anchor: Vec3::ZERO, axis_x: Vec3::X, axis_y: Vec3::Y, visible: false };
        portal.update(fx, &PortalParams::default());
        portal
    }

    /// Its shape (the reference's `object3D`).
    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, fx: &mut Fx, on: bool) {
        self.visible = on;
        fx.shapes.get_mut(self.shape).visible = on;
    }

    /// Places the aperture: `anchor` is its centre in cast space, `along` its local +X (a slit's
    /// length) and `up` its local +Y, made square to it. The plane faces `along × up`.
    pub fn set_placement(&mut self, anchor: Vec3, along: Vec3, up: Vec3) -> &mut Self {
        self.anchor = anchor;
        let ax = along.normalize_or_zero();
        let n = ax.cross(up).normalize_or_zero();
        let ay = n.cross(ax).normalize_or_zero();
        self.axis_x = ax;
        self.axis_y = ay;
        self
    }

    /// Feeds it a frame's numbers (every frame).
    pub fn update(&mut self, fx: &mut Fx, p: &PortalParams) -> &mut Self {
        // The quad holds the aperture and the crown of cracks.
        let size = Vec2::new(p.radius_x * 2.0 * (1.0 + p.margin), p.radius_y * 2.0 * (1.0 + p.margin));
        PortalU {
            billboard: if self.billboard { 1.0 } else { 0.0 },
            write_depth: if self.write_depth { 1.0 } else { 0.0 },
            anchor: self.anchor,
            size,
            axis_x: self.axis_x,
            axis_y: self.axis_y,
            radii: Vec2::new(p.radius_x, p.radius_y),
            open: p.open,
            seam: p.seam,
            tear_jag: p.tear_jag,
            tear_scale: p.tear_scale,
            tear_crawl: p.tear_crawl,
            edge_soft: p.edge_soft,
            seed: p.seed,
            opacity: p.opacity,
            rim: p.rim,
            rim_glow: p.rim_glow,
            core: p.core,
            core_glow: p.core_glow,
            throat: p.throat,
            throat_glow: p.throat_glow,
            crack_count: p.crack_count,
            crack_width: p.crack_width,
            crack_length: p.crack_length,
            crack_glow: p.crack_glow,
            parallax: p.parallax,
            swirl: p.swirl,
            interior_fade: p.interior_fade,
            star_size: p.star_size,
            star_twinkle: p.star_twinkle,
            star_gain: p.star_gain,
            star_scale: Vec3::new(p.star_scale_a, p.star_scale_b, p.star_scale_c),
            star_depth: Vec3::new(p.star_depth_a, p.star_depth_b, p.star_depth_c),
            star_drift: Vec3::new(p.star_drift_a, p.star_drift_b, p.star_drift_c),
            nebula_scale: p.nebula_scale,
            nebula_speed: p.nebula_speed,
            nebula_gain: p.nebula_gain,
            nebula_depth: p.nebula_depth,
            color_void: p.color_void,
            color_rim: p.color_rim,
            color_core: p.color_core,
            color_crack: p.color_crack,
            color_throat: p.color_throat,
            color_star_a: p.color_star_a,
            color_star_b: p.color_star_b,
            color_star_c: p.color_star_c,
            color_nebula_a: p.color_nebula_a,
            color_nebula_b: p.color_nebula_b,
            // The reference's shared glow and shader intensity.
            global_glow: fx.g.glow,
            shader_intensity: fx.g.shader_intensity,
        }
        .set(fx.shapes.get_mut(self.shape));
        // (The shader places it by `anchor`; this is where it sorts among transparent things.)
        fx.shapes.get_mut(self.shape).transform.translation = self.anchor;
        self
    }

    /// Hides it (the reference's `dispose`: the shape itself lives as long as the spell).
    pub fn dispose(&mut self, fx: &mut Fx) {
        self.set_visible(fx, false);
    }
}
