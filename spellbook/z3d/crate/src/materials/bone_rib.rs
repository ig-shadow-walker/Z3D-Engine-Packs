//! Dry bone (the reference's `BoneRibMaterial`): a rib for a growth field (a bulb, a neck, a long
//! blade and a knuckle) and its chalk material, with no sheen, a surface that lightens at a
//! grazing angle, a capped warm scatter where the bone is thin, and a dirty birth.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::math::{hash11, lerp, saturate, smoothstep};
use crate::settings::{Bonecage, SpellbookSettings};
use crate::uniforms::shape_desc;
use crate::vfx::growth_field::GrowthGeometry;

fx_uniforms! {
    pub struct BoneU {
        color_bone: Vec3,
        color_shade: Vec3,
        color_marrow: Vec3,
        color_stain: Vec3,
        color_grime: Vec3,
        grain: f32,
        grain_scale: f32,
        grain_bands: f32,
        pit: f32,
        pit_scale: f32,
        pit_cut: f32,
        chalk: f32,
        chalk_power: f32,
        rough: f32,
        rough_pit: f32,
        sss: f32,
        sss_power: f32,
        sss_distort: f32,
        sss_ambient: f32,
        sss_ceiling: f32,
        thin_base: f32,
        thin_edge: f32,
        stain: f32,
        stain_height: f32,
        grime: f32,
        wither: f32,
        opacity: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// A rib's shape numbers, in the order `bone_rib_geometry` reads them.
pub fn bone_rib_shape(s: &Bonecage) -> [f32; 11] {
    [(s.rib_sides.round()).max(4.0), (s.rib_rings.round()).max(5.0), s.rib_flatten, s.rib_twist, s.rib_groove, s.rib_head, s.rib_neck, s.rib_shaft, s.rib_taper, s.rib_knuckle, s.rib_warp]
}

/// The reference's default rib.
pub const BONE_RIB_SHAPE: [f32; 11] = [7.0, 12.0, 0.44, 0.18, 0.3, 1.05, 0.52, 0.7, 0.1, 0.2, 0.28];

struct Rib {
    head_swell: f32,
    neck: f32,
    shaft: f32,
    taper: f32,
    knuckle: f32,
}

/// A rib's radius `t` of the way along it (0 at the buried head, 1 at the tip), as a share of
/// the unit footprint: the bulb of the head, the pinch above it, the blade, and the small swell
/// before the end.
fn rib_radius(t: f32, s: &Rib) -> f32 {
    // The head: a bulb that has died away by a tenth of the way up.
    let bulb = (-(t / 0.1).powi(2)).exp() * (s.head_swell - s.neck).max(0.0);
    let body = s.neck + (s.shaft - s.neck) * smoothstep(0.06, 0.34, t);
    // Past the shoulder the blade thins out, slowly and then quickly.
    let fall = (1.0 - saturate((t - 0.34) / 0.66)).powf(0.75);
    let bladed = s.taper + (body - s.taper) * if t <= 0.34 { 1.0 } else { fall };
    let knuckle = s.knuckle * (-((t - 0.8) / 0.07).powi(2)).exp();
    (bladed + bulb + knuckle).max(0.02) * 0.5
}

/// One rib on a growth field's unit shape, shaded smooth. It's straight: a field turns each
/// instance about its own axis, so the cage's curve is in the lean. `shape`: sides, rings,
/// flatten, twist, groove, head, neck, shaft, taper, knuckle, warp.
pub fn bone_rib_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let sides = (shape[0].round() as usize).max(4);
    let rings = (shape[1].round() as usize).max(5);
    let flatten = saturate(shape[2]);
    let twist = shape[3];
    let groove = saturate(shape[4]);
    let rib = Rib { head_swell: shape[5], neck: shape[6], shaft: shape[7], taper: shape[8], knuckle: shape[9] };
    let warp = shape[10];

    // The same variant always builds the same rib.
    let seed = 3.17 + variant as f32 * 11.9;
    let phase = hash11(seed * 1.7) * TAU;
    // Each variant is a slightly different bone.
    let length_bias = 1.0 + (hash11(seed * 2.3) - 0.5) * 0.22;
    let flatten = saturate(flatten * (1.0 + (hash11(seed * 3.9) - 0.5) * 0.4));

    let mut positions = Vec::with_capacity(rings * sides + 2);
    let mut indices: Vec<u32> = Vec::with_capacity(rings * sides * 6);

    for ring in 0..rings {
        let u = ring as f32 / (rings - 1) as f32;
        // Rings crowd toward both ends, where the shape is.
        let t = (u - (u * TAU).sin() * 0.09).min(0.985);
        let roll = phase + twist * t * TAU;
        let radius = rib_radius(t, &rib) * lerp(1.0, length_bias, t);

        for i in 0..sides {
            let a = (i as f32 / sides as f32) * TAU + roll;
            let (sa, ca) = a.sin_cos();
            // The groove: a channel down one face, along the blade only.
            let cut = groove * (-sa).max(0.0).powi(3) * smoothstep(0.22, 0.4, t) * (1.0 - smoothstep(0.78, 0.95, t));
            // The surface's irregularity.
            let wobble = 1.0 + (hash11(seed * 7.3 + ring as f32 * 13.1 + i as f32 * 3.7) - 0.5) * warp * (0.3 + 0.7 * t);
            let rx = radius * wobble * (1.0 - cut);
            let rz = radius * wobble * (1.0 - flatten) * (1.0 - cut);
            positions.push(Vec3::new(ca * rx, t, sa * rz));
        }
    }

    let (sides32, rings32) = (sides as u32, rings as u32);
    for ring in 0..rings32 - 1 {
        for i in 0..sides32 {
            let j = (i + 1) % sides32;
            let (v0, v1, v2, v3) = (ring * sides32 + i, ring * sides32 + j, (ring + 1) * sides32 + i, (ring + 1) * sides32 + j);
            indices.extend_from_slice(&[v0, v1, v2, v1, v3, v2]);
        }
    }

    // The tip, and the underside.
    let apex = positions.len() as u32;
    positions.push(Vec3::Y);
    let last_ring = (rings32 - 1) * sides32;
    for i in 0..sides32 {
        let j = (i + 1) % sides32;
        indices.extend_from_slice(&[last_ring + i, last_ring + j, apex]);
    }
    let floor_centre = positions.len() as u32;
    positions.push(Vec3::ZERO);
    for i in 0..sides32 {
        let j = (i + 1) % sides32;
        indices.extend_from_slice(&[floor_centre, j, i]);
    }

    GrowthGeometry { positions, normals: None, extra: None, indices }.with_smooth_normals()
}

/// The bone material for a growth field (the reference's `createBoneMaterial`): see-through when
/// its opacity drops, the walls of one side, writing depth.
pub fn bone_shape() -> ShapeDesc {
    let mut desc = shape_desc::<BoneU>("Bone ribs", Mesh::from(Triangle3d::default()), "materials/bone_rib.wesl", include_str!("bone_rib.wesl"), FxBlend::Blend, true);
    desc.double_sided = false;
    desc.depth_write = true;
    desc
}

/// The palette and every shading control from the settings (the reference material's `sync`).
/// `wither`: 0..1, how far through its death the bone is; `opacity`: the material's own.
pub fn bone_uniforms(c: &Bonecage, g: &SpellbookSettings, wither: f32, opacity: f32, disrupt: (Vec4, Vec4, Vec4)) -> BoneU {
    BoneU {
        color_bone: c.color_bone,
        color_shade: c.color_bone_shade,
        color_marrow: c.color_marrow,
        color_stain: c.color_stain,
        color_grime: c.color_grime,
        grain: c.bone_grain * g.shader_intensity,
        grain_scale: c.bone_grain_scale * g.noise_frequency,
        grain_bands: c.bone_grain_bands * g.noise_frequency,
        pit: c.bone_pit * g.shader_intensity,
        pit_scale: c.bone_pit_scale * g.noise_frequency,
        pit_cut: c.bone_pit_cut,
        chalk: c.bone_chalk * g.shader_intensity,
        chalk_power: c.bone_chalk_power,
        rough: c.bone_roughness,
        rough_pit: c.bone_roughness_pit,
        // The global glow may scale the scatter; the ceiling is applied on top of it.
        sss: c.sss_strength * g.glow,
        sss_power: c.sss_power,
        sss_distort: c.sss_distort,
        sss_ambient: c.sss_ambient,
        sss_ceiling: c.sss_ceiling,
        thin_base: c.sss_thin_base,
        thin_edge: c.sss_thin_edge,
        stain: c.stain_amount,
        stain_height: c.stain_height,
        grime: c.grime_amount,
        wither: saturate(wither),
        opacity,
        disrupt_region: disrupt.0,
        disrupt_power: disrupt.1,
        disrupt_shard: disrupt.2,
    }
}
