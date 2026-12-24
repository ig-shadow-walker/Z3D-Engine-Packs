//! The two unit quads flat effects are drawn on (the reference's vfx/quads.js): one lying on the
//! floor, one standing. The reference shares one geometry between every user and counts them;
//! here a shape owns its mesh, so each call makes one and there is nothing to give back.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;

fn quad(positions: Vec<[f32; 3]>, normal: [f32; 3], own_vertex: bool) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 1.0], [1.0, 1.0], [0.0, 0.0], [1.0, 0.0]]);
    if own_vertex {
        // What marks a mesh as drawn by a shader's own `@vertex` (position, uv, then this).
        mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 4]);
    } else {
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![normal; 4]);
    }
    mesh.insert_indices(Indices::U32(vec![0, 2, 1, 2, 3, 1]));
    mesh
}

const FLAT: [[f32; 3]; 4] = [[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [-0.5, 0.0, 0.5], [0.5, 0.0, 0.5]];
const UPRIGHT: [[f32; 3]; 4] = [[-0.5, 0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, -0.5, 0.0], [0.5, -0.5, 0.0]];

/// A 1 by 1 quad lying on the floor (x and z from -0.5 to 0.5, facing up), for a shader with its
/// own `@vertex` (inputs: position at 0, uv at 1).
pub fn acquire_ground_quad() -> Mesh {
    quad(FLAT.to_vec(), [0.0, 1.0, 0.0], true)
}

/// The reference counts the ground quad's users; here there is nothing to give back.
pub fn release_ground_quad() {}

/// A 1 by 1 quad standing in the xy plane (facing +z), for a shader with its own `@vertex`
/// (inputs: position at 0, uv at 1): billboards and screens.
pub fn upright_quad() -> Mesh {
    quad(UPRIGHT.to_vec(), [0.0, 0.0, 1.0], true)
}

/// The ground quad for a shape without `@vertex` (placed by its transform): with normals.
pub fn ground_quad_placed() -> Mesh {
    quad(FLAT.to_vec(), [0.0, 1.0, 0.0], false)
}

/// The upright quad for a shape without `@vertex` (placed by its transform): with normals.
pub fn upright_quad_placed() -> Mesh {
    quad(UPRIGHT.to_vec(), [0.0, 0.0, 1.0], false)
}
