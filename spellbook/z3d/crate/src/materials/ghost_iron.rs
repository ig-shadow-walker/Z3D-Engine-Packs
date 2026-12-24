//! Ghost iron (the reference's `GhostIronMaterial`): the soul chain's links, lit metal with a
//! glow inside each ring. The links are placed on the CPU and merged into one mesh a frame.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Soulchain, SpellbookSettings};
use crate::uniforms::shape_desc;

const TAU: f32 = std::f32::consts::TAU;
const PI: f32 = std::f32::consts::PI;

/// Steps round one link's stadium centreline.
pub const LINK_RINGS: usize = 44;
/// Facets round the bar a link is bent from.
pub const LINK_SIDES: usize = 8;

fx_uniforms! {
    pub struct GhostIronU {
        color_iron: Vec3,
        color_iron_deep: Vec3,
        color_soul: Vec3,
        color_ghost: Vec3,
        color_break: Vec3,
        pit: f32,
        pit_scale: f32,
        soul_glow: f32,
        soul_inner: f32,
        soul_pulse: f32,
        pulse_scale: f32,
        pulse_speed: f32,
        rim: f32,
        rim_power: f32,
        break_glow: f32,
        roughness: f32,
        metalness: f32,
        opacity: f32,
    }
}

/// One link swept in metres (the reference's `_buildLinkGeometry`): a stadium centreline, so the
/// flanks are parallel, with `length` and `width` its outer extents. `section` is the cosine of
/// each vertex's angle round the bar against the ring's outward direction: -1 is the inside of
/// the hole.
pub struct LinkGeometry {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub sections: Vec<f32>,
    pub indices: Vec<u32>,
}

pub fn link_geometry(length: f32, width: f32, bar: f32) -> LinkGeometry {
    let cap = ((width - bar) * 0.5).max(0.002);
    let straight = ((length - width) * 0.5).max(0.0);
    let bore = bar * 0.5;
    let perimeter = 4.0 * straight + TAU * cap;

    let count = LINK_RINGS * LINK_SIDES;
    let mut positions = Vec::with_capacity(count);
    let mut normals = Vec::with_capacity(count);
    let mut sections = Vec::with_capacity(count);
    for i in 0..LINK_RINGS {
        let s = i as f32 / LINK_RINGS as f32 * perimeter;
        // Walked anticlockwise from the bottom-left of the bottom flank, so (t.y, -t.x) faces out.
        let (cx, cy, tx, ty) = if s < 2.0 * straight {
            (-straight + s, -cap, 1.0, 0.0)
        } else if s < 2.0 * straight + PI * cap {
            let phi = -PI * 0.5 + (s - 2.0 * straight) / cap;
            (straight + cap * phi.cos(), cap * phi.sin(), -phi.sin(), phi.cos())
        } else if s < 4.0 * straight + PI * cap {
            (straight - (s - 2.0 * straight - PI * cap), cap, -1.0, 0.0)
        } else {
            let phi = PI * 0.5 + (s - 4.0 * straight - PI * cap) / cap;
            (-straight + cap * phi.cos(), cap * phi.sin(), -phi.sin(), phi.cos())
        };
        let (ox, oy) = (ty, -tx);
        for j in 0..LINK_SIDES {
            let alpha = j as f32 / LINK_SIDES as f32 * TAU;
            let (sn, ca) = alpha.sin_cos();
            positions.push(Vec3::new(cx + ox * ca * bore, cy + oy * ca * bore, sn * bore));
            normals.push(Vec3::new(ox * ca, oy * ca, sn));
            sections.push(ca);
        }
    }

    // Closed both ways; (v00, v10, v01) winds to the outward normal.
    let mut indices = Vec::with_capacity(count * 6);
    for i in 0..LINK_RINGS {
        let next_i = (i + 1) % LINK_RINGS;
        for j in 0..LINK_SIDES {
            let next_j = (j + 1) % LINK_SIDES;
            let v00 = (i * LINK_SIDES + j) as u32;
            let v01 = (i * LINK_SIDES + next_j) as u32;
            let v10 = (next_i * LINK_SIDES + j) as u32;
            let v11 = (next_i * LINK_SIDES + next_j) as u32;
            indices.extend_from_slice(&[v00, v10, v01, v01, v10, v11]);
        }
    }
    LinkGeometry { positions, normals, sections, indices }
}

/// One placed link: its three axes (scaled to nothing once gone), its position in cast space,
/// and the numbers the shader reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct LinkInstance {
    pub axes: [Vec3; 3],
    pub position: Vec3,
    pub station: f32,
    pub seed: f32,
    pub broke: f32,
}

/// The links merged into one mesh.
pub fn links_mesh(link: &LinkGeometry, links: &[LinkInstance]) -> Mesh {
    let per = link.positions.len();
    let total = per * links.len().max(1);
    let mut positions = Vec::with_capacity(total);
    let mut a = Vec::with_capacity(total);
    let mut b = Vec::with_capacity(total);
    let mut c = Vec::with_capacity(total);
    let mut d = Vec::with_capacity(total);
    let mut e = Vec::with_capacity(total);
    let mut indices = Vec::with_capacity(link.indices.len() * links.len().max(1));
    let empty = [LinkInstance::default()];
    let links = if links.is_empty() { &empty[..] } else { links };
    for (k, l) in links.iter().enumerate() {
        let base = (k * per) as u32;
        let [x, y, z] = l.axes;
        for v in 0..per {
            positions.push(link.positions[v].to_array());
            a.push(link.normals[v].extend(link.sections[v]).to_array());
            b.push(x.extend(l.position.x).to_array());
            c.push(y.extend(l.position.y).to_array());
            d.push(z.extend(l.position.z).to_array());
            e.push([l.station, l.seed, l.broke, 0.0]);
        }
        indices.extend(link.indices.iter().map(|i| i + base));
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], a);
    mesh.insert_attribute(ATTRIBUTE_FX[1], b);
    mesh.insert_attribute(ATTRIBUTE_FX[2], c);
    mesh.insert_attribute(ATTRIBUTE_FX[3], d);
    mesh.insert_attribute(ATTRIBUTE_FX[4], e);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The links' shape: lit, see-through yet writing depth, both faces, casting and taking shadows.
pub fn ghost_iron_shape(link: &LinkGeometry) -> ShapeDesc {
    let mut desc = shape_desc::<GhostIronU>("soulchain.links", links_mesh(link, &[]), "materials/ghost_iron.wesl", include_str!("ghost_iron.wesl"), FxBlend::Blend, true);
    desc.double_sided = true;
    desc.depth_write = true;
    desc.shadows = true;
    desc.depth_bias = 2.0;
    desc
}

/// The palette and every shading control from the live settings; `opacity` is the material's.
pub fn ghost_iron_uniforms(c: &Soulchain, g: &SpellbookSettings, opacity: f32) -> GhostIronU {
    GhostIronU {
        color_iron: c.color_iron,
        color_iron_deep: c.color_iron_deep,
        color_soul: c.color_soul,
        color_ghost: c.color_ghost,
        color_break: c.color_break,
        pit: c.iron_pit * g.shader_intensity,
        pit_scale: c.iron_pit_scale * g.noise_frequency,
        soul_glow: c.soul_glow * g.glow,
        soul_inner: c.soul_inner,
        soul_pulse: c.soul_pulse,
        pulse_scale: c.soul_pulse_scale,
        pulse_speed: c.soul_pulse_speed * g.noise_speed,
        rim: c.ghost_rim * g.fresnel,
        rim_power: c.ghost_rim_power,
        break_glow: c.break_glow * g.glow,
        roughness: c.iron_rough.min(1.0),
        metalness: c.iron_metal.min(1.0),
        opacity,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uniforms::Uniforms;

    #[test]
    fn ghost_iron_numbers_match_the_shader() {
        let layout = GhostIronU::layout();
        let source = include_str!("ghost_iron.wesl");
        for name in &layout.names {
            assert!(source.contains(&format!("u_{name}(")), "the shader never reads u_{name}()");
        }
    }

    #[test]
    fn link_is_closed() {
        let link = link_geometry(0.42, 0.2, 0.05);
        assert_eq!(link.positions.len(), LINK_RINGS * LINK_SIDES);
        assert_eq!(link.indices.len(), LINK_RINGS * LINK_SIDES * 6);
        // Outer extent along x is the link's length.
        let max_x = link.positions.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        assert!((max_x - 0.21).abs() < 0.01, "{max_x}");
    }
}
