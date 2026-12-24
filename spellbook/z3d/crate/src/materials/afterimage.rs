//! Afterimage's body (the reference's `AfterimageMaterial`): a fan of slivers flying the line and
//! the frozen copies of it left behind, all one shape whose shader works every copy's instant out
//! from the cast's age.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Afterimage, SpellbookSettings};
use crate::uniforms::shape_desc;

/// The most blades a fan has.
pub const MAX_FINS: usize = 4;
/// The most frozen copies behind the live body.
pub const MAX_SNAPS: usize = 8;

const RINGS: usize = 16;
const SIDES: usize = 10;
/// The sliver's radius is sin(pi y) to this power (the shader's AI_PROFILE): both ends come to a point.
const PROFILE: f32 = 0.62;

fx_uniforms! {
    pub struct AfterimageU {
        /// The cast's own clock, in seconds.
        age: f32,
        /// Seconds of cast age between one copy and the next.
        snap_gap: f32,
        /// Metres a second the body flies at, metres to the far end, and its easing (over 1
        /// starts slow).
        speed: f32,
        length: f32,
        flight_curve: f32,
        origin: Vec3,
        dir: Vec3,
        side: Vec3,
        /// Metres above the floor at the start and the far end, the bow at mid-span, and the
        /// sideways wander and its wavelengths over the line.
        lift_near: f32,
        lift: f32,
        arc: f32,
        sway: f32,
        sway_waves: f32,
        seed: f32,
        /// Blades, radians a blade tilts off the axis and metres it steps off it when open, the
        /// fan's roll and radians a second it keeps rolling flying and held.
        fins: f32,
        splay: f32,
        fin_gap: f32,
        roll: f32,
        roll_speed: f32,
        hold_spin: f32,
        /// The blade's length and radius at the start and fully open, its flattening and how
        /// late it opens.
        len_near: f32,
        len: f32,
        rad_near: f32,
        rad: f32,
        flatten: f32,
        open_curve: f32,
        /// Seconds a frozen copy takes to give up, how fast it contracts and settles.
        hold_life: f32,
        hold_shrink: f32,
        hold_sink: f32,
        color_live: Vec3,
        color_held: Vec3,
        color_rim: Vec3,
        color_core: Vec3,
        rim: f32,
        rim_power: f32,
        core: f32,
        band_scale: f32,
        band_speed: f32,
        band_glow: f32,
        erode: f32,
        erode_scale: f32,
        edge: f32,
        edge_glow: f32,
        hold_dim: f32,
        glow: f32,
        global_glow: f32,
        opacity: f32,
        fade: f32,
        soft_fade: f32,
    }
}

/// `instances` slivers (the reference's `createAfterimageGeometry` drawn with that
/// `instanceCount`): `MAX_FINS` for each copy, the live body first, so
/// `(snaps + 1) * MAX_FINS` shows `snaps` frozen copies. A sliver is a turned shape along +y from
/// 0 to 1, radius 1 at its widest; `uv` is the cosine and sine of the angle round it, and
/// `fx0` is (copy, fin, dice).
pub fn afterimage_mesh(instances: usize) -> Mesh {
    let instances = instances.clamp(1, (MAX_SNAPS + 1) * MAX_FINS);
    let per = (RINGS + 1) * (SIDES + 1);
    let mut positions = Vec::with_capacity(instances * per);
    let mut uvs = Vec::with_capacity(instances * per);
    let mut which = Vec::with_capacity(instances * per);
    let mut indices = Vec::with_capacity(instances * RINGS * SIDES * 6);
    for i in 0..instances {
        let base = (i * per) as u32;
        // Fixed dice: they outlive every cast.
        let seed = (i as f32 * 0.618_033_99) % 1.0;
        let fx = [(i / MAX_FINS) as f32, (i % MAX_FINS) as f32, seed, 0.0];
        for r in 0..=RINGS {
            let y = r as f32 / RINGS as f32;
            let radius = (std::f32::consts::PI * y).sin().max(0.0).powf(PROFILE);
            for s in 0..=SIDES {
                let theta = s as f32 / SIDES as f32 * std::f32::consts::TAU;
                let (sin, cos) = theta.sin_cos();
                positions.push([radius * cos, y, radius * sin]);
                uvs.push([cos, sin]);
                which.push(fx);
            }
        }
        for r in 0..RINGS {
            for s in 0..SIDES {
                let a = base + (r * (SIDES + 1) + s) as u32;
                let b = a + (SIDES + 1) as u32;
                indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(ATTRIBUTE_FX[0], which);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The body's shape (the reference's `createAfterimageMaterial`): added light, both faces, no
/// depth written, so copies seen through each other add up. It starts as the live body alone:
/// give it `afterimage_mesh((snaps + 1) * MAX_FINS)` when the count of copies changes.
pub fn afterimage_shape() -> ShapeDesc {
    let mut desc = shape_desc::<AfterimageU>("Afterimage", afterimage_mesh(MAX_FINS), "materials/afterimage.wesl", include_str!("afterimage.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    desc
}

/// A cast's own part of the shader's numbers: its frame, how far it reaches, its clock, its one
/// dice roll and its fade.
#[derive(Clone, Copy, Debug)]
pub struct AfterimageState {
    pub origin: Vec3,
    pub dir: Vec3,
    pub side: Vec3,
    pub length: f32,
    pub age: f32,
    pub seed: f32,
    pub fade: f32,
}

/// The spell's settings and this frame's cast as the shader's numbers (the reference material's
/// `sync`).
pub fn afterimage_uniforms(s: &Afterimage, g: &SpellbookSettings, state: &AfterimageState) -> AfterimageU {
    AfterimageU {
        age: state.age,
        seed: state.seed,
        fade: state.fade,
        origin: state.origin,
        dir: state.dir,
        side: state.side,
        length: state.length,
        snap_gap: s.snap_gap,
        speed: s.speed * g.speed,
        flight_curve: s.flight_curve,
        lift_near: s.lift_near,
        lift: s.lift,
        arc: s.arc,
        sway: s.sway,
        sway_waves: s.sway_waves,
        fins: s.fins,
        splay: s.splay,
        fin_gap: s.fin_gap,
        roll: s.roll,
        roll_speed: s.roll_speed,
        hold_spin: s.hold_spin,
        len_near: s.length_near,
        len: s.blade_length,
        rad_near: s.radius_near,
        rad: s.blade_radius,
        flatten: s.flatten,
        open_curve: s.open_curve,
        hold_life: s.hold_life,
        hold_shrink: s.hold_shrink,
        hold_sink: s.hold_sink,
        color_live: s.color_live,
        color_held: s.color_held,
        color_rim: s.color_rim,
        color_core: s.color_core,
        rim: s.rim,
        rim_power: s.rim_power,
        core: s.core,
        band_scale: s.band_scale,
        band_speed: s.band_speed,
        band_glow: s.band_glow,
        erode: s.erode,
        erode_scale: s.erode_scale,
        edge: s.erode_edge,
        edge_glow: s.edge_glow,
        hold_dim: s.hold_dim,
        glow: s.glow * g.glow,
        global_glow: g.glow,
        opacity: s.opacity * g.opacity,
        soft_fade: s.soft_fade,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mesh_is_a_sliver_for_each_fin_of_each_copy() {
        let mesh = afterimage_mesh(3 * MAX_FINS);
        assert_eq!(mesh.count_vertices(), 3 * MAX_FINS * (RINGS + 1) * (SIDES + 1));
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(fx)) = mesh.attribute(ATTRIBUTE_FX[0]) else { panic!("no fx0") };
        let last = fx[fx.len() - 1];
        assert_eq!((last[0], last[1]), (2.0, 3.0));
        // Never more than the live body and eight copies.
        assert_eq!(afterimage_mesh(999).count_vertices(), (MAX_SNAPS + 1) * MAX_FINS * (RINGS + 1) * (SIDES + 1));
    }
}
