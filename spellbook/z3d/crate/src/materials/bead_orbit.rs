//! Beads of blood on inclined orbits (the reference's `BeadOrbitMaterial`): solid spheres flown
//! entirely in the shader from a dice roll and an index each.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::icosphere_triangles;
use crate::settings::{Sanguinepact, SpellbookSettings};
use crate::uniforms::shape_desc;

/// The most beads; `beadCount` clamps here.
pub const MAX_BEADS: usize = 96;

fx_uniforms! {
    pub struct BeadOrbitU {
        age: f32,
        centre: Vec3,
        seed: f32,
        count: f32,
        radius: f32,
        radius_jitter: f32,
        eccentric: f32,
        tilt: f32,
        tilt_spread: f32,
        node_jitter: f32,
        spin: f32,
        spin_jitter: f32,
        climb_base: f32,
        climb_top: f32,
        climb: f32,
        wobble: f32,
        wobble_rate: f32,
        seal: f32,
        rim_radius: f32,
        rim_height: f32,
        merge: f32,
        merge_stretch: f32,
        bead_size: f32,
        size_jitter: f32,
        reveal: f32,
        reveal_spread: f32,
        ambient: f32,
        wrap: f32,
        specular: f32,
        gloss: f32,
        fresnel: f32,
        glow: f32,
        opacity: f32,
        fade: f32,
        tint_along: f32,
        tint_jitter: f32,
        color_body: Vec3,
        color_deep: Vec3,
        color_rim: Vec3,
        color_sheen: Vec3,
        global_glow: f32,
    }
}

/// What the spell hands the beads each frame: a world point, the cast's age and seed, the live
/// count, and four beats (the reference's `sync(state)`).
pub struct BeadState {
    pub centre: Vec3,
    pub age: f32,
    pub seed: f32,
    pub count: f32,
    pub climb: f32,
    pub seal: f32,
    pub reveal: f32,
    pub fade: f32,
}

/// One unit icosphere (detail 1) for each bead's dice, the dice and the index in `fx0`
/// (the reference's `createBeadGeometry`, instanced, merged here).
pub fn bead_mesh(seeds: &[f32]) -> Mesh {
    let sphere = icosphere_triangles(1);
    let mut positions = Vec::with_capacity(seeds.len() * sphere.len());
    let mut dice = Vec::with_capacity(seeds.len() * sphere.len());
    for (i, seed) in seeds.iter().enumerate() {
        for p in &sphere {
            positions.push(p.to_array());
            dice.push([*seed, i as f32, 0.0, 0.0]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], dice);
    mesh
}

/// The beads' shape: solid bodies that write depth, so they pass in front of and behind the
/// mist and each other.
pub fn bead_shape(seeds: &[f32]) -> ShapeDesc {
    let mut desc = shape_desc::<BeadOrbitU>("SanguinePact:beads", bead_mesh(seeds), "materials/bead_orbit.wesl", include_str!("bead_orbit.wesl"), FxBlend::Blend, true);
    desc.double_sided = false;
    desc.depth_write = true;
    desc.depth_bias = 10.0;
    desc
}

/// Every dimension from the live settings, and the cast's state.
pub fn bead_uniforms(c: &Sanguinepact, g: &SpellbookSettings, state: &BeadState) -> BeadOrbitU {
    let zone = c.zone_radius.max(0.05);
    BeadOrbitU {
        age: state.age,
        centre: state.centre,
        seed: state.seed,
        count: state.count,
        climb: state.climb,
        seal: state.seal,
        reveal: state.reveal,
        fade: state.fade,
        radius: zone * c.orbit_scale,
        radius_jitter: c.orbit_radius_jitter * g.randomness,
        eccentric: c.orbit_eccentric,
        tilt: c.orbit_tilt,
        tilt_spread: c.orbit_tilt_spread * g.randomness,
        node_jitter: c.orbit_node_jitter * g.randomness,
        spin: c.orbit_spin,
        spin_jitter: c.orbit_spin_jitter * g.randomness,
        climb_base: c.bead_climb_base,
        climb_top: c.bead_climb_top,
        wobble: c.bead_wobble,
        wobble_rate: c.bead_wobble_rate,
        rim_radius: zone * c.rim_scale,
        rim_height: c.rim_height,
        merge: c.rim_merge,
        merge_stretch: c.rim_merge_stretch,
        bead_size: c.bead_size,
        size_jitter: c.bead_size_jitter * g.randomness,
        reveal_spread: c.bead_reveal_spread,
        ambient: c.bead_ambient,
        wrap: c.bead_wrap,
        specular: c.bead_specular,
        gloss: c.bead_gloss,
        fresnel: c.bead_fresnel * g.fresnel,
        glow: c.bead_glow * g.glow,
        opacity: c.bead_opacity * g.opacity,
        tint_along: c.bead_tint_along,
        tint_jitter: c.bead_tint_jitter,
        color_body: c.color_bead_body,
        color_deep: c.color_bead_deep,
        color_rim: c.color_bead_rim,
        color_sheen: c.color_bead_sheen,
        global_glow: g.glow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uniforms::Uniforms;

    #[test]
    fn bead_orbit_numbers_match_the_shader() {
        let layout = BeadOrbitU::layout();
        let source = include_str!("bead_orbit.wesl");
        for name in &layout.names {
            assert!(source.contains(&format!("u_{name}(")), "the shader never reads u_{name}()");
        }
    }
}
