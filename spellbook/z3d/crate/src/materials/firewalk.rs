//! Firewalk's two shapes (the reference's `FirewalkMaterial`): the burning soles on the floor
//! (`firewalk_sole.wesl`) and the pillar of flame each throws (`firewalk_pillar.wesl`). Both place
//! every print from the same numbers ([`Placement`]), so a pillar always stands on its own print.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Firewalk, SpellbookSettings};
use crate::uniforms::shape_desc;

/// The gait both shapes place the prints from (the reference's `createFirewalkPlacement`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Placement {
    /// Where the walk starts, on the floor; down the line; across it.
    pub origin: Vec3,
    pub forward: Vec3,
    pub side: Vec3,
    /// Metres before the first print, between prints, from the middle to a print, of slop.
    pub start: f32,
    pub step: f32,
    pub stride: f32,
    pub wander: f32,
    /// Metres above the floor.
    pub lift: f32,
    /// The cast's age.
    pub now: f32,
}

fx_uniforms! {
    pub struct FirewalkSoleU {
        origin: Vec3,
        forward: Vec3,
        side: Vec3,
        start: f32,
        step: f32,
        stride: f32,
        wander: f32,
        lift: f32,
        now: f32,
        foot_length: f32,
        foot_width: f32,
        pad: f32,
        toe_out: f32,
        heel_width: f32,
        ball_width: f32,
        arch_cut: f32,
        sole_round: f32,
        toe_size: f32,
        toe_spread: f32,
        toe_gap: f32,
        rim: f32,
        halo: f32,
        edge: f32,
        roll_time: f32,
        flash_time: f32,
        cool_time: f32,
        char_time: f32,
        grain: f32,
        vein: f32,
        ragged: f32,
        opacity: f32,
        glow: f32,
        fade: f32,
        soft_fade: f32,
        color_flash: Vec3,
        color_ember: Vec3,
        color_char: Vec3,
        color_ash: Vec3,
        color_halo: Vec3,
        global_glow: f32,
    }
}

fx_uniforms! {
    pub struct FirewalkPillarU {
        origin: Vec3,
        forward: Vec3,
        side: Vec3,
        start: f32,
        step: f32,
        stride: f32,
        wander: f32,
        lift: f32,
        now: f32,
        height: f32,
        width: f32,
        rise_time: f32,
        fall_time: f32,
        lean: f32,
        waver: f32,
        waver_rate: f32,
        taper: f32,
        bulge: f32,
        noise_scale: f32,
        noise_speed: f32,
        erosion: f32,
        opacity: f32,
        glow: f32,
        fade: f32,
        soft_fade: f32,
        color_a: Vec3,
        color_b: Vec3,
        color_c: Vec3,
        color_d: Vec3,
        global_glow: f32,
    }
}

/// The soles' numbers (the reference's `_syncSole`).
pub fn sole_uniforms(p: &Placement, c: &Firewalk, g: &SpellbookSettings, fade: f32) -> FirewalkSoleU {
    FirewalkSoleU {
        origin: p.origin,
        forward: p.forward,
        side: p.side,
        start: p.start,
        step: p.step,
        stride: p.stride,
        wander: p.wander,
        lift: p.lift,
        now: p.now,
        foot_length: c.foot_length,
        foot_width: c.foot_width,
        pad: c.sole_pad,
        toe_out: c.toe_out,
        heel_width: c.heel_width,
        ball_width: c.ball_width,
        arch_cut: c.arch_cut.clamp(0.0, 1.0),
        sole_round: c.sole_round,
        toe_size: c.toe_size,
        toe_spread: c.toe_spread,
        toe_gap: c.toe_gap,
        rim: c.sole_rim,
        halo: c.sole_halo,
        edge: c.sole_edge,
        roll_time: c.roll_time,
        flash_time: c.flash_time,
        // The global lifetime multiplier: this is the sole's whole life.
        cool_time: c.cool_time * g.particle_lifetime,
        char_time: c.char_time,
        grain: c.sole_grain * g.noise_frequency,
        vein: c.sole_vein,
        ragged: c.sole_ragged * g.noise_strength,
        opacity: c.sole_opacity * g.opacity,
        glow: c.sole_glow * g.glow,
        fade,
        soft_fade: c.sole_soft_fade,
        color_flash: c.color_flash,
        color_ember: c.color_ember,
        color_char: c.color_char,
        color_ash: c.color_ash,
        color_halo: c.color_halo,
        global_glow: g.glow,
    }
}

/// The pillars' numbers (the reference's `_syncPillars`).
pub fn pillar_uniforms(p: &Placement, c: &Firewalk, g: &SpellbookSettings, fade: f32) -> FirewalkPillarU {
    FirewalkPillarU {
        origin: p.origin,
        forward: p.forward,
        side: p.side,
        start: p.start,
        step: p.step,
        stride: p.stride,
        wander: p.wander,
        lift: p.lift,
        now: p.now,
        height: c.pillar_height,
        width: c.pillar_width,
        rise_time: c.pillar_rise,
        fall_time: c.pillar_fall * g.lifetime,
        lean: c.pillar_lean,
        waver: c.pillar_waver,
        waver_rate: c.pillar_waver_rate,
        taper: c.pillar_taper,
        bulge: c.pillar_bulge,
        noise_scale: c.pillar_noise_scale * g.noise_frequency,
        noise_speed: c.pillar_noise_speed * g.noise_speed,
        erosion: c.pillar_erosion * g.noise_strength,
        opacity: c.pillar_opacity * g.opacity,
        glow: c.pillar_glow * g.glow,
        fade,
        soft_fade: c.pillar_soft_fade,
        color_a: c.color_pillar_a,
        color_b: c.color_pillar_b,
        color_c: c.color_pillar_c,
        color_d: c.color_pillar_d,
        global_glow: g.glow,
    }
}

/// One unit quad a print (the reference's `printQuad`): on the floor (`ground`, the soles) or
/// standing (the pillars). Each print's four numbers (footfall number, dice roll, wander roll,
/// birth time) go on its quad's vertices as `fx0`.
pub fn print_mesh(ground: bool, prints: &[[f32; 4]]) -> Mesh {
    let corners: [[f32; 3]; 4] = if ground {
        [[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [0.5, 0.0, 0.5], [-0.5, 0.0, 0.5]]
    } else {
        [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]]
    };
    // A mesh needs a quad; an empty walk draws one that's never stepped on.
    let none = [[0.0, 0.0, 0.0, -1.0]];
    let prints = if prints.is_empty() { &none[..] } else { prints };
    let mut positions = Vec::with_capacity(prints.len() * 4);
    let mut data = Vec::with_capacity(prints.len() * 4);
    let mut indices = Vec::with_capacity(prints.len() * 6);
    for (i, print) in prints.iter().enumerate() {
        let base = (i * 4) as u32;
        for corner in corners {
            positions.push(corner);
            data.push(*print);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], data);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The soles (the reference's `createSoleMaterial`): alpha-blended, under the pillars and over
/// the lane (its render order 7).
pub fn sole_shape() -> ShapeDesc {
    let mut desc = shape_desc::<FirewalkSoleU>("Firewalk soles", print_mesh(true, &[]), "materials/firewalk_sole.wesl", include_str!("firewalk_sole.wesl"), FxBlend::Blend, true);
    desc.reads_depth = true;
    desc.depth_bias = 7.0;
    desc
}

/// The pillars (the reference's `createPillarMaterial`): added light (its render order 12).
pub fn pillar_shape() -> ShapeDesc {
    let mut desc = shape_desc::<FirewalkPillarU>("Firewalk pillars", print_mesh(false, &[]), "materials/firewalk_pillar.wesl", include_str!("firewalk_pillar.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    desc.depth_bias = 12.0;
    desc
}
