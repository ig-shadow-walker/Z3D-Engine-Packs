//! Soap film (the reference's `ThinFilmMaterial`): a cage of bubbles placed in the vertex shader
//! from four dice each, coloured by thin-film interference worked out in the shader.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::uniforms::shape_desc;

fx_uniforms! {
    pub struct ThinFilmU {
        age: f32,
        centre: Vec3,
        seed: f32,
        fade: f32,
        cage_radius: f32,
        cage_squash: f32,
        breathe: f32,
        breathe_speed: f32,
        jostle: f32,
        jostle_speed: f32,
        bubble_radius: f32,
        stagger: f32,
        inflate: f32,
        overshoot: f32,
        swell: f32,
        pop_at: f32,
        pop_spread: f32,
        burst_time: f32,
        rupture_jitter: f32,
        thickness: f32,
        ior: f32,
        drain: f32,
        drain_seed: f32,
        marble: f32,
        marble_scale: f32,
        flow: f32,
        thin_rate: f32,
        reflect: f32,
        fresnel: f32,
        film_gain: f32,
        film_sat: f32,
        rim: f32,
        rim_power: f32,
        sheen: f32,
        sheen_sharp: f32,
        burst_flash: f32,
        burst_width: f32,
        opacity: f32,
        glow: f32,
        soft_fade: f32,
        global_glow: f32,
        color_body: Vec3,
        color_black: Vec3,
        color_sheen: Vec3,
        color_rim: Vec3,
    }
}

/// One bubble's dice: a unit direction on the cage, a decorrelation seed, a size fraction and a
/// pop roll.
#[derive(Clone, Copy, Debug, Default)]
pub struct BubbleDice {
    pub dir: Vec3,
    pub seed: f32,
    pub scale: f32,
    pub pop: f32,
}

/// A unit sphere laid out as three.js's `SphereGeometry(1, segments, rings)`: positions and
/// indices.
fn unit_sphere(segments: usize, rings: usize) -> (Vec<[f32; 3]>, Vec<u32>) {
    let mut positions = Vec::with_capacity((segments + 1) * (rings + 1));
    for iy in 0..=rings {
        let v = iy as f32 / rings as f32;
        for ix in 0..=segments {
            let u = ix as f32 / segments as f32;
            let (phi, theta) = (u * std::f32::consts::TAU, v * std::f32::consts::PI);
            positions.push([-phi.cos() * theta.sin(), theta.cos(), phi.sin() * theta.sin()]);
        }
    }
    let row = segments + 1;
    let mut indices = Vec::new();
    for iy in 0..rings {
        for ix in 0..segments {
            let a = (iy * row + ix + 1) as u32;
            let b = (iy * row + ix) as u32;
            let c = ((iy + 1) * row + ix) as u32;
            let d = ((iy + 1) * row + ix + 1) as u32;
            if iy != 0 {
                indices.extend_from_slice(&[a, b, d]);
            }
            if iy != rings - 1 {
                indices.extend_from_slice(&[b, c, d]);
            }
        }
    }
    (positions, indices)
}

/// One sphere for each bubble (the reference's `createBubbleGeometry`, instanced there), with
/// the bubble's dice on every vertex.
pub fn bubble_mesh(bubbles: &[BubbleDice], segments: usize, rings: usize) -> Mesh {
    let (sphere, sphere_indices) = unit_sphere(segments, rings);
    let count = bubbles.len().max(1);
    let mut positions = Vec::with_capacity(count * sphere.len());
    let mut a = Vec::with_capacity(count * sphere.len());
    let mut b = Vec::with_capacity(count * sphere.len());
    let mut indices = Vec::with_capacity(count * sphere_indices.len());
    let blank = [BubbleDice::default()];
    for (i, bubble) in (if bubbles.is_empty() { &blank[..] } else { bubbles }).iter().enumerate() {
        let base = (i * sphere.len()) as u32;
        for p in &sphere {
            positions.push(*p);
            a.push([bubble.dir.x, bubble.dir.y, bubble.dir.z, bubble.seed]);
            b.push([bubble.scale, bubble.pop, 0.0, 0.0]);
        }
        indices.extend(sphere_indices.iter().map(|k| base + k));
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], a);
    mesh.insert_attribute(ATTRIBUTE_FX[1], b);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The cage's shape (the reference's `createThinFilmMaterial`): added, double sided, soft
/// against the scene.
pub fn thin_film_shape(segments: usize, rings: usize) -> ShapeDesc {
    let mut desc = shape_desc::<ThinFilmU>("bubblecage.film", bubble_mesh(&[], segments, rings), "materials/thin_film.wesl", include_str!("thin_film.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    desc.double_sided = true;
    desc
}
