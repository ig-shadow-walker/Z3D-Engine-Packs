//! Refraction emitters (the reference's `vfx/Distortion`): a quad, or a hull, that shifts the
//! scene seen through it. Heat shimmer, a gravity lens, a shock ring, a vacuum blade and a
//! refracting hull.
//!
//! The reference draws these into an offset buffer that a later pass bends the frame by. Here the
//! shape reads the frame behind it directly ([`FxBlend::Refract`]), so there is no buffer and no
//! pass: the emitter's maths and that pass's decode are both in `distortion.wesl`.
//!
//! Amplitude and mask are separate: `strength` is how far the scene moves, the mode's own
//! falloff (`window`, `spread`, `wake`, `cut`) and `opacity` are where. Fade an emitter with
//! `opacity`. Magnitudes are fractions of the screen's width, not metres; `perspective` 1 makes
//! one shrink with distance like a thing in the world.
//!
//! ```ignore
//! // In a spell's `new`:
//! let blade = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Blade, facing: Some(DistortionFacing::World), render_order: 2.0, name: "slipstream.blade".into(), ..default() });
//! // In `on_spawn`:
//! blade.set_visible(fx, true);
//! // Each frame:
//! blade.set_basis(axis, Vec3::Y);
//! blade.set_anchor(anchor);
//! blade.update(fx, &DistortionParams { width: span, height, cut, strength, ..default() });
//! // In `on_destroy`:
//! blade.set_visible(fx, false);
//! ```

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::runtime::Fx;
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::quads::upright_quad;

/// What an emitter does to the scene behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DistortionMode {
    /// Shimmer rising off something hot, strongest at its base.
    #[default]
    Heat = 0,
    /// A gravity well: the shift goes as 1/r² inside a falloff.
    Lens = 1,
    /// A travelling ring of compression then rarefaction.
    Shock = 2,
    /// A razor-thin plane, strongest seen edge-on, with a hairline at its cutting edge.
    Blade = 3,
    /// A hull that bends what is behind it along its own normal.
    Refract = 4,
}

/// How an emitter's quad faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DistortionFacing {
    /// Faces the camera.
    #[default]
    Billboard = 0,
    /// Stands along the world's up and turns about it to face the camera.
    Upright = 1,
    /// Lies flat on the floor.
    Ground = 2,
    /// Along the axes given with [`DistortionField::set_basis`].
    World = 3,
}

/// How an emitter is made (the reference's constructor options).
#[derive(Clone)]
pub struct DistortionOptions {
    pub mode: DistortionMode,
    /// `None`: by the mode (a hull and a blade the world's axes, heat upright, the rest facing
    /// the camera).
    pub facing: Option<DistortionFacing>,
    /// A hull to draw instead of the quad (with normals): for [`DistortionMode::Refract`].
    pub geometry: Option<Mesh>,
    /// Draws the blade's bright hairline too ([`DistortionMode::Blade`] only).
    pub edge: bool,
    /// Later numbers draw over earlier ones.
    pub render_order: f32,
    /// A hull's back faces too (`None`: front faces only, as the reference's hull; a quad is
    /// always drawn from both sides).
    pub double_sided: Option<bool>,
    pub name: String,
}

impl Default for DistortionOptions {
    fn default() -> Self {
        DistortionOptions { mode: DistortionMode::Heat, facing: None, geometry: None, edge: false, render_order: 0.0, double_sided: None, name: "DistortionField".into() }
    }
}

/// An emitter's numbers for a frame (the reference's `update` argument, with its defaults).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DistortionParams {
    /// The quad's size in metres (a hull's comes from its mesh and transform).
    pub width: f32,
    pub height: f32,
    /// How far the scene moves, in screen widths.
    pub strength: f32,
    pub opacity: f32,
    pub seed: f32,
    /// 0..1: how much opaque things in front cut it.
    pub depth_reject: f32,
    /// Metres that cut is feathered over.
    pub depth_fade: f32,
    /// 0: a constant size on the screen; 1: shrinks with distance.
    pub perspective: f32,
    /// The distance at which it has its authored strength.
    pub perspective_ref: f32,

    // Lens and shock.
    /// The emitter's extent in metres.
    pub radius: f32,
    /// The fraction of `radius` the falloff starts at.
    pub window: f32,
    pub core: f32,
    pub max_offset: f32,
    /// Over 0.5: the lens pushes out instead of pulling in.
    pub invert: f32,
    /// 0: the image never folds through the centre; 1: it may.
    pub fold: f32,
    pub swirl: f32,

    // Shock.
    /// The leading front's radius in metres.
    pub wave: f32,
    pub thickness: f32,
    pub compression: f32,
    pub rarefaction: f32,
    /// Fronts, up to 4.
    pub rings: f32,
    pub ring_gap: f32,
    pub ring_decay: f32,

    // Heat.
    pub frequency: f32,
    pub speed: f32,
    pub source_bias: f32,
    pub spread: f32,
    pub vertical: f32,
    pub flicker: f32,

    // Blade.
    /// 0..1 of its length drawn.
    pub cut: f32,
    pub grazing: f32,
    /// The hairline's width as a fraction of the height.
    pub edge: f32,
    pub edge_gain: f32,
    /// How far behind the edge the wake reaches, as a fraction of the height.
    pub wake: f32,
    pub edge_glow: f32,
    pub edge_color: Vec3,

    // Blade and refract.
    pub ripple: f32,
    pub ripple_scale: f32,
    pub ripple_speed: f32,

    // Refract.
    pub power: f32,
}

impl Default for DistortionParams {
    fn default() -> Self {
        DistortionParams {
            width: 1.0,
            height: 1.0,
            strength: 0.35,
            opacity: 1.0,
            seed: 0.0,
            depth_reject: 1.0,
            depth_fade: 0.35,
            perspective: 0.0,
            perspective_ref: 12.0,
            radius: 3.0,
            window: 0.55,
            core: 0.16,
            max_offset: 1.6,
            invert: 0.0,
            fold: 0.0,
            swirl: 0.0,
            wave: 1.0,
            thickness: 0.45,
            compression: 1.0,
            rarefaction: 0.7,
            rings: 1.0,
            ring_gap: 0.9,
            ring_decay: 0.8,
            frequency: 1.1,
            speed: 1.4,
            source_bias: 1.4,
            spread: 0.8,
            vertical: 0.35,
            flicker: 0.25,
            cut: 1.0,
            grazing: 1.5,
            edge: 0.06,
            edge_gain: 2.2,
            wake: 1.0,
            edge_glow: 3.0,
            edge_color: Vec3::ONE,
            ripple: 0.0,
            ripple_scale: 1.6,
            ripple_speed: 1.2,
            power: 1.6,
        }
    }
}

fx_uniforms! {
    pub struct DistortionU {
        mode: f32,
        facing: f32,
        hull: f32,
        anchor: Vec3,
        size: Vec2,
        pivot: Vec2,
        axis_x: Vec3,
        axis_y: Vec3,
        hull_c0: Vec3,
        hull_c1: Vec3,
        hull_c2: Vec3,
        hull_c3: Vec3,
        strength: f32,
        opacity: f32,
        seed: f32,
        depth_reject: f32,
        depth_fade: f32,
        perspective: f32,
        perspective_ref: f32,
        post_scale: f32,
        radius: f32,
        window: f32,
        core: f32,
        max_offset: f32,
        invert: f32,
        fold: f32,
        swirl: f32,
        wave: f32,
        thickness: f32,
        compression: f32,
        rarefaction: f32,
        rings: f32,
        ring_gap: f32,
        ring_decay: f32,
        frequency: f32,
        speed: f32,
        source_bias: f32,
        spread: f32,
        vertical: f32,
        flicker: f32,
        cut: f32,
        grazing: f32,
        edge: f32,
        edge_gain: f32,
        wake: f32,
        ripple: f32,
        ripple_scale: f32,
        ripple_speed: f32,
        power: f32,
        shader_intensity: f32,
    }
}

fx_uniforms! {
    pub struct DistortionEdgeU {
        facing: f32,
        anchor: Vec3,
        size: Vec2,
        pivot: Vec2,
        axis_x: Vec3,
        axis_y: Vec3,
        cut: f32,
        edge: f32,
        opacity: f32,
        color_edge: Vec3,
        edge_glow: f32,
        global_glow: f32,
    }
}

/// A hull for a refraction emitter from its corners, their normals and its triangles.
pub fn hull_mesh(positions: &[[f32; 3]], normals: &[[f32; 3]], indices: &[u32]) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.to_vec());
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; positions.len()]);
    // The shader reads the normal from the mesh's first extra attribute.
    let normals: Vec<[f32; 4]> = (0..positions.len()).map(|i| normals.get(i).map_or([0.0, 1.0, 0.0, 0.0], |n| [n[0], n[1], n[2], 0.0])).collect();
    mesh.insert_attribute(ATTRIBUTE_FX[0], normals);
    mesh.insert_indices(Indices::U32(indices.to_vec()));
    mesh
}

/// A hull for a refraction emitter from an ordinary mesh with normals (a sphere, say).
pub fn hull_from_mesh(mesh: &Mesh) -> Mesh {
    let positions: Vec<[f32; 3]> = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(p)) => p.clone(),
        _ => Vec::new(),
    };
    let normals: Vec<[f32; 3]> = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(n)) => n.clone(),
        _ => Vec::new(),
    };
    let indices: Vec<u32> = match mesh.indices() {
        Some(Indices::U32(i)) => i.clone(),
        Some(Indices::U16(i)) => i.iter().map(|&i| i as u32).collect(),
        None => (0..positions.len() as u32).collect(),
    };
    hull_mesh(&positions, &normals, &indices)
}

/// One refraction emitter. A spell owns it, places it and feeds it its numbers each frame.
pub struct DistortionField {
    pub mode: DistortionMode,
    pub facing: DistortionFacing,
    /// Whether it draws a hull instead of the quad.
    pub is_hull: bool,
    shape: ShapeId,
    edge_shape: Option<ShapeId>,
    anchor: Vec3,
    axis_x: Vec3,
    axis_y: Vec3,
    pivot: Vec2,
    /// A hull's place, turn and size.
    transform: Transform,
    visible: bool,
}

impl DistortionField {
    pub fn new(fx: &mut Fx, options: DistortionOptions) -> Self {
        let mode = options.mode;
        let is_hull = options.geometry.is_some();
        let facing = options.facing.unwrap_or(if is_hull {
            DistortionFacing::World
        } else {
            match mode {
                DistortionMode::Heat => DistortionFacing::Upright,
                DistortionMode::Blade => DistortionFacing::World,
                _ => DistortionFacing::Billboard,
            }
        });
        // Where the anchor sits on the quad: heat rises from its base and a blade is drawn from
        // its near end.
        let pivot = match mode {
            DistortionMode::Heat => Vec2::new(0.5, 0.0),
            DistortionMode::Blade => Vec2::new(0.0, 0.5),
            _ => Vec2::new(0.5, 0.5),
        };

        let mesh = match &options.geometry {
            Some(hull) => hull_from_mesh(hull),
            None => upright_quad(),
        };
        let mut desc = shape_desc::<DistortionU>(format!("{}:distortion", options.name), mesh, "vfx/distortion.wesl", include_str!("distortion.wesl"), FxBlend::Refract, true);
        desc.reads_depth = true;
        desc.double_sided = options.double_sided.unwrap_or(!is_hull);
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;

        let edge_shape = (options.edge && mode == DistortionMode::Blade).then(|| {
            let mut desc = shape_desc::<DistortionEdgeU>(format!("{}:edge", options.name), upright_quad(), "vfx/distortion_edge.wesl", include_str!("distortion_edge.wesl"), FxBlend::Add, true);
            desc.depth_bias = 14.0;
            let id = fx.shapes.add(desc);
            fx.shapes.get_mut(id).visible = false;
            id
        });

        DistortionField { mode, facing, is_hull, shape, edge_shape, anchor: Vec3::ZERO, axis_x: Vec3::X, axis_y: Vec3::Y, pivot, transform: Transform::IDENTITY, visible: false }
    }

    /// Its shape (the reference's `object3D`).
    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    /// The blade's hairline, if it has one.
    pub fn edge_shape(&self) -> Option<ShapeId> {
        self.edge_shape
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, fx: &mut Fx, on: bool) {
        self.visible = on;
        fx.shapes.get_mut(self.shape).visible = on;
        if let Some(edge) = self.edge_shape {
            fx.shapes.get_mut(edge).visible = on;
        }
    }

    /// The point in cast space the quad is built round. A hull keeps it as its centre for the
    /// maths that needs one.
    pub fn set_anchor(&mut self, v: Vec3) -> &mut Self {
        self.anchor = v;
        self
    }

    pub fn set_anchor_xyz(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.anchor = Vec3::new(x, y, z);
        self
    }

    /// The quad's axes for [`DistortionFacing::World`]: `along` is its local +X, and its +Y is
    /// `up` made square to it.
    pub fn set_basis(&mut self, along: Vec3, up: Vec3) -> &mut Self {
        let ax = along.normalize_or_zero();
        let n = ax.cross(up).normalize_or_zero();
        let ay = n.cross(ax).normalize_or_zero();
        self.axis_x = ax;
        self.axis_y = ay;
        self
    }

    /// A hull's place, turn and size in cast space (the reference moves the hull's mesh).
    pub fn set_transform(&mut self, transform: Transform) -> &mut Self {
        self.transform = transform;
        self
    }

    /// A hull's transform, as set.
    pub fn transform(&self) -> Transform {
        self.transform
    }

    /// Replaces a hull's mesh (one that is rebuilt as it moves).
    pub fn set_hull(&mut self, fx: &mut Fx, positions: &[[f32; 3]], normals: &[[f32; 3]], indices: &[u32]) {
        if self.is_hull {
            fx.shapes.get_mut(self.shape).set_mesh(hull_mesh(positions, normals, indices));
        }
    }

    /// Feeds it a frame's numbers.
    pub fn update(&mut self, fx: &mut Fx, p: &DistortionParams) -> &mut Self {
        let size = if self.is_hull { Vec2::ONE } else { Vec2::new(p.width, p.height) };
        let m = self.transform.to_matrix();
        DistortionU {
            mode: self.mode as i32 as f32,
            facing: self.facing as i32 as f32,
            hull: if self.is_hull { 1.0 } else { 0.0 },
            anchor: self.anchor,
            size,
            pivot: self.pivot,
            axis_x: self.axis_x,
            axis_y: self.axis_y,
            hull_c0: m.x_axis.truncate(),
            hull_c1: m.y_axis.truncate(),
            hull_c2: m.z_axis.truncate(),
            hull_c3: m.w_axis.truncate(),
            strength: p.strength,
            opacity: p.opacity,
            seed: p.seed,
            depth_reject: p.depth_reject,
            depth_fade: p.depth_fade,
            perspective: p.perspective,
            perspective_ref: p.perspective_ref,
            // The reference's master gain (its post setting is 1).
            post_scale: fx.g.distortion,
            radius: p.radius,
            window: p.window,
            core: p.core,
            max_offset: p.max_offset,
            invert: p.invert,
            fold: p.fold,
            swirl: p.swirl,
            wave: p.wave,
            thickness: p.thickness,
            compression: p.compression,
            rarefaction: p.rarefaction,
            rings: p.rings,
            ring_gap: p.ring_gap,
            ring_decay: p.ring_decay,
            frequency: p.frequency,
            speed: p.speed,
            source_bias: p.source_bias,
            spread: p.spread,
            vertical: p.vertical,
            flicker: p.flicker,
            cut: p.cut,
            grazing: p.grazing,
            edge: p.edge,
            edge_gain: p.edge_gain,
            wake: p.wake,
            ripple: p.ripple,
            ripple_scale: p.ripple_scale,
            ripple_speed: p.ripple_speed,
            power: p.power,
            shader_intensity: fx.g.shader_intensity,
        }
        .set(fx.shapes.get_mut(self.shape));

        if let Some(edge) = self.edge_shape {
            DistortionEdgeU {
                facing: self.facing as i32 as f32,
                anchor: self.anchor,
                size,
                pivot: self.pivot,
                axis_x: self.axis_x,
                axis_y: self.axis_y,
                cut: p.cut,
                edge: p.edge,
                opacity: p.opacity,
                color_edge: p.edge_color,
                edge_glow: p.edge_glow,
                global_glow: fx.g.glow,
            }
            .set(fx.shapes.get_mut(edge));
        }
        self
    }

    /// Hides it (the reference's `dispose`: the shape itself lives as long as the spell).
    pub fn dispose(&mut self, fx: &mut Fx) {
        self.set_visible(fx, false);
    }
}
