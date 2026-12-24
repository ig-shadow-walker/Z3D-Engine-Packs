//! The glacial lance (the reference's `GlacialLanceMaterial`): the lance's faceted ice for a growth
//! field (`createLanceMaterial`) and the shards that converge on it while it forms
//! (`createIntakeMaterial`), with the lance's and the shards' geometry.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;

use crate::fx_uniforms;
use crate::geometry::{CrystalOptions, crystal};
use crate::math::{hash11, lerp};
use crate::settings::{Shatterlance, SpellbookSettings};
use crate::uniforms::shape_desc;
use crate::vfx::growth_field::GrowthGeometry;

fx_uniforms! {
    /// The lance's numbers (the reference's `createLanceMaterial` uniforms).
    pub struct LanceU {
        color_ice: Vec3,
        color_deep: Vec3,
        color_seam: Vec3,
        color_rim: Vec3,
        depth_tint: f32,
        fresnel: f32,
        fresnel_power: f32,
        facet_sharp: f32,
        fracture: f32,
        fracture_scale: f32,
        veins: f32,
        vein_scale: f32,
        seam_glow: f32,
        seam_count: f32,
        seam_width: f32,
        seam_twist: f32,
        glint: f32,
        glint_scale: f32,
        glint_speed: f32,
        glow: f32,
        /// 0..1, the wind-up: filled below it, welding at it.
        charge: f32,
        charge_glow: f32,
        opacity: f32,
        roughness: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

fx_uniforms! {
    /// The converging shards' numbers (the reference's `createIntakeMaterial` uniforms).
    pub struct IntakeU {
        /// The lance's centre in cast space.
        hub: Vec3,
        /// Unit, down the lance.
        axis: Vec3,
        /// Unit, across it.
        side: Vec3,
        /// Unit, `axis × side`.
        up: Vec3,
        /// 0..1, the wind-up clock.
        assembly: f32,
        stagger: f32,
        sphere: f32,
        spread: f32,
        lance_half: f32,
        lance_radius: f32,
        size: f32,
        spin: f32,
        ease: f32,
        /// Per cast, so two casts don't draw the same intake.
        seed: f32,
        fade: f32,
        color_a: Vec3,
        color_b: Vec3,
        color_edge: Vec3,
        opacity: f32,
        glow: f32,
        rim: f32,
        rim_power: f32,
        shade: f32,
        ambient: f32,
        global_glow: f32,
    }
}

/// The lance's shape numbers, in the order `lance_geometry` reads them: facets, swell, tail
/// width, tip curve, flute, flute twist, body jitter.
pub fn lance_shape(c: &Shatterlance) -> [f32; 7] {
    [c.facets, c.swell, c.tail_width, c.tip_curve, c.flute, c.flute_twist, c.body_jitter]
}

/// The reference's default lance.
pub const LANCE_SHAPE: [f32; 7] = [7.0, 0.26, 0.22, 1.35, 0.28, 0.5, 0.12];

/// The lance on a growth field's unit shape (the reference's `createLanceGeometry`): a fluted
/// spindle, the tail at y = 0 and the point at y = 1, its widest at `swell`. Flat shaded.
pub fn lance_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let seed = 9.7 + variant as f32 * 31.3;
    let facets = shape[0].round().clamp(4.0, 20.0) as usize;
    let swell = shape[1].clamp(0.05, 0.9);
    let tail_width = shape[2].clamp(0.02, 1.0);
    let tip_curve = shape[3].max(0.2);
    let flute = shape[4].clamp(0.0, 0.8);
    let flute_twist = shape[5];
    let jitter = shape[6].clamp(0.0, 0.8);

    let sides = facets * 2;
    let heights = [0.03, swell * 0.45, swell, lerp(swell, 1.0, 0.35), lerp(swell, 1.0, 0.68), lerp(swell, 1.0, 0.88)];
    let profile = |t: f32| {
        let r = if t <= swell { tail_width + (1.0 - tail_width) * (t / swell.max(1e-3)).powf(0.65) } else { (1.0 - (t - swell) / (1.0 - swell).max(1e-3)).powf(tip_curve) };
        r * 0.5
    };

    let rings: Vec<Vec<Vec3>> = heights
        .iter()
        .enumerate()
        .map(|(ring_index, &t)| {
            let base = profile(t);
            let spin = flute_twist * t * (TAU / facets as f32);
            (0..sides)
                .map(|j| {
                    let angle = (j as f32 / sides as f32) * TAU + spin;
                    let groove = if j % 2 == 0 { 1.0 } else { 1.0 - flute };
                    let wobble = 1.0 + (hash11(seed * 7.3 + ring_index as f32 * 13.1 + j as f32 * 3.7) - 0.5) * jitter * 0.6;
                    let radius = (base * groove * wobble).max(0.002);
                    Vec3::new(angle.cos() * radius, t, angle.sin() * radius)
                })
                .collect()
        })
        .collect();

    let tail = Vec3::ZERO;
    let tip = Vec3::new((hash11(seed * 17.3) - 0.5) * 0.04 * jitter, 1.0, (hash11(seed * 19.9) - 0.5) * 0.04 * jitter);

    let mut positions = Vec::with_capacity(sides * (2 + (rings.len() - 1) * 2) * 3);
    let last = rings.len() - 1;
    for j in 0..sides {
        let k = (j + 1) % sides;
        positions.extend_from_slice(&[tail, rings[0][j], rings[0][k]]);
        for r in 0..last {
            positions.extend_from_slice(&[rings[r][j], rings[r + 1][j], rings[r][k]]);
            positions.extend_from_slice(&[rings[r][k], rings[r + 1][j], rings[r + 1][k]]);
        }
        positions.extend_from_slice(&[rings[last][j], tip, rings[last][k]]);
    }
    GrowthGeometry::from_triangles(positions)
}

/// One crystal (the reference's `createCrystalGeometry`), as a triangle soup.
fn crystal_triangles(options: &CrystalOptions) -> Vec<Vec3> {
    crystal(options).triangles()
}

/// A shard the lance breaks into (the reference's `createLanceFragmentGeometry`): a long crystal,
/// centred, a little slimmer than it is tall.
pub fn lance_fragment_geometry(variant: usize) -> Mesh {
    let triangles: Vec<[f32; 3]> = crystal_triangles(&CrystalOptions { seed: 11.3 + variant as f32 * 23.9, sides: 5.0, taper: 0.1, roughness: 0.55, bend: 0.3 })
        .into_iter()
        .map(|p| [p.x * 0.8, p.y - 0.5, p.z * 0.8])
        .collect();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    let count = triangles.len();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, triangles);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; count]);
    mesh
}

/// The most shards the intake draws.
pub const MAX_INTAKE: usize = 256;

/// The shard every intake piece is a copy of (the reference's `createIntakeGeometry`), as corners
/// and their face normals.
fn intake_shard() -> (Vec<Vec3>, Vec<Vec3>) {
    let corners: Vec<Vec3> = crystal_triangles(&CrystalOptions { seed: 4.2, sides: 5.0, taper: 0.16, roughness: 0.5, bend: 0.25 }).into_iter().map(|p| p - Vec3::Y * 0.5).collect();
    let mut normals = Vec::with_capacity(corners.len());
    for t in corners.chunks_exact(3) {
        let n = (t[2] - t[1]).cross(t[0] - t[1]).normalize_or_zero();
        normals.extend_from_slice(&[n; 3]);
    }
    (corners, normals)
}

/// `count` intake shards in one mesh: each corner carries its normal and its shard's seed (the
/// reference's instanced `aSeed`, `0.13 + i·φ`).
pub fn intake_mesh(count: usize) -> Mesh {
    let (corners, normals) = intake_shard();
    // An empty mesh can't be drawn: one shard stays, faded out by the shader when count is 0.
    let count = count.clamp(1, MAX_INTAKE);
    let mut positions = Vec::with_capacity(corners.len() * count);
    let mut fx0 = Vec::with_capacity(corners.len() * count);
    for i in 0..count {
        let seed = 0.13 + i as f32 * 0.618_034;
        for (p, n) in corners.iter().zip(&normals) {
            positions.push(p.to_array());
            fx0.push([n.x, n.y, n.z, seed]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], fx0);
    mesh
}

/// The lance's ice for a growth field: see-through, both sides drawn, writing depth.
pub fn lance_shape_desc() -> ShapeDesc {
    let mut desc = shape_desc::<LanceU>("Shatterlance:lance", Mesh::from(Triangle3d::default()), "materials/glacial_lance.wesl", include_str!("glacial_lance.wesl"), FxBlend::Blend, true);
    desc.double_sided = true;
    desc.depth_write = true;
    desc
}

/// The intake's shape: ordinary transparency, both sides, writing depth, drawn over the lance
/// (the reference's render order 7).
pub fn intake_shape_desc() -> ShapeDesc {
    let mut desc = shape_desc::<IntakeU>("Shatterlance:intake", intake_mesh(MAX_INTAKE), "materials/glacial_lance_intake.wesl", include_str!("glacial_lance_intake.wesl"), FxBlend::Blend, true);
    desc.double_sided = true;
    desc.depth_write = true;
    desc.depth_bias = 7.0;
    desc
}

/// The lance's palette and shading from the settings (the reference material's `sync`), with the
/// charge (`uCharge`) and the growth disruption.
pub fn lance_uniforms(c: &Shatterlance, g: &SpellbookSettings, charge: f32, disrupt: (Vec4, Vec4, Vec4)) -> LanceU {
    LanceU {
        color_ice: c.color_ice,
        color_deep: c.color_deep,
        color_seam: c.color_seam,
        color_rim: c.color_rim,
        depth_tint: c.depth_tint,
        fresnel: c.fresnel * g.fresnel,
        fresnel_power: c.fresnel_power,
        facet_sharp: c.facet_sharp,
        fracture: c.fracture * g.shader_intensity,
        fracture_scale: c.fracture_scale * g.noise_frequency,
        veins: c.veins * g.shader_intensity,
        vein_scale: c.vein_scale * g.noise_frequency,
        seam_glow: c.seam_glow,
        seam_count: c.seam_count.max(0.5),
        seam_width: c.seam_width,
        seam_twist: c.seam_twist,
        glint: c.glint * g.shader_intensity,
        glint_scale: c.glint_scale,
        glint_speed: c.glint_speed * g.noise_speed,
        glow: c.glow * g.glow,
        charge,
        charge_glow: c.charge_glow,
        opacity: c.opacity * g.opacity,
        roughness: c.roughness,
        disrupt_region: disrupt.0,
        disrupt_power: disrupt.1,
        disrupt_shard: disrupt.2,
    }
}

/// Where the intake converges and how far through the wind-up it is.
pub struct IntakeFrame {
    pub hub: Vec3,
    pub axis: Vec3,
    pub side: Vec3,
    pub assembly: f32,
    pub lance_half: f32,
    pub lance_radius: f32,
    pub seed: f32,
    pub fade: f32,
}

/// The intake's numbers from the settings (the reference material's `sync`) and this frame.
pub fn intake_uniforms(c: &Shatterlance, g: &SpellbookSettings, f: &IntakeFrame) -> IntakeU {
    IntakeU {
        hub: f.hub,
        axis: f.axis,
        side: f.side,
        up: f.axis.cross(f.side).normalize_or_zero(),
        assembly: f.assembly,
        stagger: c.intake_stagger.min(0.95),
        sphere: c.intake_sphere,
        spread: c.intake_spread,
        lance_half: f.lance_half,
        lance_radius: f.lance_radius,
        size: c.intake_size,
        spin: c.intake_spin,
        ease: c.intake_ease.max(1.0),
        seed: f.seed,
        fade: f.fade,
        color_a: c.color_intake_a,
        color_b: c.color_intake_b,
        color_edge: c.color_intake_edge,
        opacity: c.intake_opacity * g.opacity,
        glow: c.intake_glow * g.glow,
        rim: c.intake_rim,
        rim_power: c.intake_rim_power,
        shade: c.intake_shade,
        ambient: c.intake_ambient,
        global_glow: g.glow,
    }
}
