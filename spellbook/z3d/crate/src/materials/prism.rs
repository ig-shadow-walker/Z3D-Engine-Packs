//! Prism Lance's two shaders (the reference's `PrismMaterial`): the refracting solid, and the fan
//! of coloured child beams drawn in one go.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::create_bolt_ribbon_geometry;
use crate::settings::{Prismlance, SpellbookSettings};
use crate::uniforms::shape_desc;

/// The most child beams: `children` stops here, and so does the fan's mesh.
pub const MAX_CHILDREN: usize = 8;

fx_uniforms! {
    pub struct PrismU {
        centre: Vec3,
        scale: Vec3,
        axis_x: Vec3,
        axis_y: Vec3,
        axis_z: Vec3,
        env_intensity: f32,
        env_mix: f32,
        ior: f32,
        dispersion: f32,
        fresnel_power: f32,
        fresnel_scale: f32,
        facet: f32,
        facet_scale: f32,
        glow: f32,
        opacity: f32,
        fade: f32,
        load: f32,
        load_glow: f32,
        crack: f32,
        crack_scale: f32,
        crack_edge: f32,
        crack_glow: f32,
        seed: f32,
        color_body: Vec3,
        color_rim: Vec3,
        color_fire: Vec3,
        color_sky_up: Vec3,
        color_sky_down: Vec3,
        global_glow: f32,
    }
}

fx_uniforms! {
    pub struct PrismFanU {
        prism: Vec3,
        target: Vec3,
        side: Vec3,
        seed: f32,
        count: f32,
        fade: f32,
        progress: f32,
        spread: f32,
        dispersion: f32,
        bow_bias: f32,
        bow_curve: f32,
        spin: f32,
        wave: f32,
        wave_scale: f32,
        wave_speed: f32,
        width: f32,
        width_tip: f32,
        flicker: f32,
        flicker_speed: f32,
        white: f32,
        core_sharp: f32,
        core_width: f32,
        halo_falloff: f32,
        halo_opacity: f32,
        tip_glow: f32,
        tip_length: f32,
        opacity: f32,
        glow: f32,
        soft_fade: f32,
        child_color: [Vec4; 8],
        color_core: Vec3,
        color_collapse: Vec3,
        global_glow: f32,
    }
}

/// The solid's state from the cast (the reference's `sync(state)`), placed as its model matrix
/// was: `basis` is its rotation, `scale` (radius, length, radius).
pub struct PrismState {
    pub centre: Vec3,
    pub basis: Mat3,
    pub scale: Vec3,
    pub fade: f32,
    pub load: f32,
    pub crack: f32,
    pub seed: f32,
}

/// The fan's state from the cast.
pub struct FanState {
    pub prism: Vec3,
    pub target: Vec3,
    pub side: Vec3,
    pub progress: f32,
    pub fade: f32,
    pub seed: f32,
    pub count: usize,
    pub white: f32,
}

pub fn prism_uniforms(c: &Prismlance, g: &SpellbookSettings, state: &PrismState) -> PrismU {
    PrismU {
        centre: state.centre,
        scale: state.scale,
        axis_x: state.basis.x_axis,
        axis_y: state.basis.y_axis,
        axis_z: state.basis.z_axis,
        env_intensity: c.prism_env_intensity,
        env_mix: c.prism_env_mix,
        ior: c.prism_ior,
        dispersion: c.prism_dispersion,
        fresnel_power: c.prism_fresnel_power,
        fresnel_scale: c.prism_fresnel_scale * g.fresnel,
        facet: c.prism_facet * g.noise_strength,
        facet_scale: c.prism_facet_scale * g.noise_frequency,
        glow: c.prism_glow * g.glow,
        opacity: c.prism_opacity * g.opacity,
        fade: state.fade,
        load: state.load,
        load_glow: c.prism_load_glow,
        crack: state.crack,
        crack_scale: c.prism_crack_scale * g.noise_frequency,
        crack_edge: c.prism_crack_edge,
        crack_glow: c.prism_crack_glow,
        seed: state.seed,
        color_body: c.color_prism_body,
        color_rim: c.color_prism_rim,
        color_fire: c.color_prism_fire,
        color_sky_up: c.color_prism_sky_up,
        color_sky_down: c.color_prism_sky_down,
        global_glow: g.glow,
    }
}

pub fn fan_uniforms(c: &Prismlance, g: &SpellbookSettings, state: &FanState) -> PrismFanU {
    // Eight pickers, none derived from another.
    let children = [c.color_child1, c.color_child2, c.color_child3, c.color_child4, c.color_child5, c.color_child6, c.color_child7, c.color_child8];
    PrismFanU {
        prism: state.prism,
        target: state.target,
        side: state.side,
        seed: state.seed,
        count: state.count as f32,
        fade: state.fade,
        progress: state.progress,
        spread: c.fan_spread,
        dispersion: c.fan_dispersion,
        bow_bias: c.fan_bow,
        bow_curve: c.fan_bow_curve,
        spin: c.fan_spin * g.animation_speed,
        wave: c.fan_wave * g.noise_strength,
        wave_scale: c.fan_wave_scale * g.noise_frequency,
        wave_speed: c.fan_wave_speed * g.noise_speed,
        width: c.fan_width,
        width_tip: c.fan_width_tip,
        flicker: c.fan_flicker,
        flicker_speed: c.fan_flicker_speed,
        white: state.white,
        core_sharp: c.fan_core_sharp,
        core_width: c.fan_core_width,
        halo_falloff: c.fan_halo_falloff,
        halo_opacity: c.fan_halo_opacity,
        tip_glow: c.fan_tip_glow,
        tip_length: c.fan_tip_length,
        opacity: c.fan_opacity * g.opacity,
        glow: c.fan_glow * g.glow,
        soft_fade: c.fan_soft_fade,
        child_color: children.map(|v| v.extend(0.0)),
        color_core: c.color_fan_core,
        color_collapse: c.color_collapse,
        global_glow: g.glow,
    }
}

/// A triangular bipyramid in unit space: equator radius 1 at y = 0, apexes at y = ±1. Six
/// faces, none sharing a vertex, so each shades flat.
pub fn bipyramid_mesh() -> Mesh {
    let equator: Vec<Vec3> = (0..3)
        .map(|i| {
            let a = (i as f32 / 3.0) * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2;
            Vec3::new(a.cos(), 0.0, a.sin())
        })
        .collect();
    let (apex, nadir) = (Vec3::Y, Vec3::NEG_Y);
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(18);
    for i in 0..3 {
        let a = equator[i];
        let b = equator[(i + 1) % 3];
        for p in [apex, b, a, nadir, a, b] {
            positions.push(p.to_array());
        }
    }
    let indices: Vec<u32> = (0..positions.len() as u32).collect();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The solid: see-through glass, drawn from both sides without writing depth so its back faces
/// show through the front ones.
pub fn prism_shape() -> ShapeDesc {
    let mut desc = shape_desc::<PrismU>("Prismlance:prism", bipyramid_mesh(), "materials/prism.wesl", include_str!("prism.wesl"), FxBlend::Blend, true);
    desc.depth_bias = 14.0;
    desc
}

/// The fan: one ribbon a child, `nodes` samples along each.
pub fn fan_shape(nodes: usize) -> ShapeDesc {
    let mut desc = shape_desc::<PrismFanU>("Prismlance:fan", create_bolt_ribbon_geometry(nodes, MAX_CHILDREN), "materials/prism_fan.wesl", include_str!("prism_fan.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    desc.depth_bias = 12.0;
    desc
}
