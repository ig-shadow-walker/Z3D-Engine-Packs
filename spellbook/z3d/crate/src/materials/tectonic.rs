//! Tectonic Slam's fissures (the reference's `TectonicMaterial`): one ribbon strip drawn twice,
//! the gash (blended) and the underglow (added), placed entirely in the vertex shader from a
//! unitless walk. Also the shape of the crust levered up along the lips.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::flat_mesh;
use crate::uniforms::shape_desc;

/// The most main arms in one slam: the network is always generated for this many and the `arms`
/// setting culls them in the shader.
pub const MAX_FISSURE_ARMS: usize = 8;

/// Which of the two passes over the ribbon a shape draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FissurePass {
    /// The open crack: dark seam, hot floor, white tip.
    Gash = 0,
    /// The ember light it throws onto the stone either side.
    Underglow = 1,
}

fx_uniforms! {
    pub struct TectonicU {
        pass: f32,
        centre: Vec3,
        radius: f32,
        age: f32,
        spin: f32,
        arms: f32,
        arm_jitter: f32,
        wander: f32,
        speed_min: f32,
        speed_max: f32,
        width: f32,
        width_scale: f32,
        open_lag: f32,
        fork_frac: f32,
        fork_length: f32,
        fade: f32,
        seed: f32,
        tip_feather: f32,
        heat: f32,
        cool: f32,
        pulse: f32,
        flicker: f32,
        tip_flash: f32,
        grain: f32,
        pass_opacity: f32,
        global_glow: f32,
        shader_intensity: f32,
        color_seam: Vec3,
        color_red: Vec3,
        color_ember: Vec3,
        color_hot: Vec3,
    }
}

fx_uniforms! {
    pub struct TectonicRubbleU {
        color: Vec3,
    }
}

/// The ribbon's buffers, filled once a cast: two vertices a node.
#[derive(Default)]
pub struct FissureStrip {
    pub positions: Vec<[f32; 3]>,
    pub shapes: Vec<[f32; 4]>,
    pub roles: Vec<[f32; 4]>,
    pub edges: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

impl FissureStrip {
    pub fn clear(&mut self) {
        self.positions.clear();
        self.shapes.clear();
        self.roles.clear();
        self.edges.clear();
        self.indices.clear();
    }

    /// The node count so far.
    pub fn nodes(&self) -> usize {
        self.positions.len() / 2
    }

    /// One node: both edges of the ribbon.
    pub fn push(&mut self, position: [f32; 3], shape: [f32; 4], role: [f32; 4], rank: f32) {
        for across in [-1.0, 1.0] {
            self.positions.push(position);
            self.shapes.push(shape);
            self.roles.push(role);
            self.edges.push([across, rank, 0.0, 0.0]);
        }
    }

    /// Stitches the nodes `first..last` into quads. Runs are never joined.
    pub fn stitch(&mut self, first: usize, last: usize) {
        for i in first..last.saturating_sub(1) {
            let a = (i * 2) as u32;
            self.indices.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }

    pub fn mesh(&self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone());
        mesh.insert_attribute(ATTRIBUTE_FX[0], self.shapes.clone());
        mesh.insert_attribute(ATTRIBUTE_FX[1], self.roles.clone());
        mesh.insert_attribute(ATTRIBUTE_FX[2], self.edges.clone());
        mesh.insert_indices(Indices::U32(self.indices.clone()));
        mesh
    }
}

/// One pass of the network (the reference's `createFissureMaterial`).
pub fn fissure_shape(pass: FissurePass) -> ShapeDesc {
    let (label, blend) = match pass {
        FissurePass::Gash => ("tectonic.gash", FxBlend::Blend),
        FissurePass::Underglow => ("tectonic.underglow", FxBlend::Add),
    };
    let mut strip = FissureStrip::default();
    strip.push([0.0; 3], [0.0; 4], [0.0; 4], 0.0);
    strip.push([0.0; 3], [0.0; 4], [0.0; 4], 0.0);
    strip.stitch(0, 2);
    shape_desc::<TectonicU>(label, strip.mesh(), "materials/tectonic.wesl", include_str!("tectonic.wesl"), blend, true)
}

/// The crust's shape: solid, lit, front faces only, casting and receiving shadows.
pub fn rubble_shape() -> ShapeDesc {
    let mut desc = shape_desc::<TectonicRubbleU>("tectonic.rubble", flat_mesh(&[Vec3::ZERO; 3]), "materials/tectonic_rubble.wesl", include_str!("tectonic_rubble.wesl"), FxBlend::Opaque, true);
    desc.double_sided = false;
    desc.shadows = true;
    desc
}
