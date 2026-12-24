//! The mycelium seep (the reference's materials/MyceliumSeepMaterial.js): light arriving from
//! under the floor, let out only through the stone's seams and pores. One additive floor quad.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Mycelium as Settings, SpellbookSettings};
use crate::uniforms::shape_desc;
use crate::vfx::quads::acquire_ground_quad;

fx_uniforms! {
    pub struct MyceliumSeepU {
        /// The quad's middle (cast space) and its turn.
        centre: Vec3,
        yaw: f32,
        /// Metres the quad covers: x across, y downrange.
        quad_size: Vec2,
        length: f32,
        half_width: f32,
        taper: f32,
        back: f32,
        edge: f32,
        ragged: f32,
        ragged_scale: f32,
        warp: f32,
        grow: f32,
        retreat: f32,
        seed: f32,

        cell: f32,
        stretch: f32,
        jitter: f32,
        core: f32,
        spread: f32,
        depth_min: f32,
        depth_max: f32,
        depth_pitch: f32,
        absorb: f32,
        parallax: f32,
        branch: f32,
        branch_scale: f32,

        pulse_spacing: f32,
        pulse_speed: f32,
        pulse_sharp: f32,
        pulse_gain: f32,

        stone_step: f32,
        seam_level: f32,
        seam_width: f32,
        seam_weight: f32,
        seam_relief: f32,
        seam_glow: f32,
        pore_pitch: f32,
        pore_cut: f32,
        pore_weight: f32,
        polish_seal: f32,
        bleed: f32,

        fade: f32,
        opacity: f32,
        emissive: f32,
        depth_fade: f32,
        color_deep: Vec3,
        color_shallow: Vec3,
        color_pulse: Vec3,
        color_seam: Vec3,
        global_glow: f32,

        /// The scene hooks' disruption field (Spellbreak): `fx.hooks.disrupt_uniforms()`.
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// The beats a cast owns (the reference's `state`); everything with a unit comes off the settings.
#[derive(Clone, Copy, Debug, Default)]
pub struct SeepState {
    pub length: f32,
    pub grow: f32,
    pub retreat: f32,
    pub fade: f32,
    pub seed: f32,
}

/// The seep quad's shape (the reference's `createMyceliumSeepMaterial` on the ground quad).
pub fn mycelium_seep_shape() -> ShapeDesc {
    let mut desc = shape_desc::<MyceliumSeepU>("MyceliumSeep", acquire_ground_quad(), "materials/mycelium_seep.wesl", include_str!("mycelium_seep.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    desc
}

/// Every number re-resolved from the settings (the reference's `userData.sync`). Placement
/// (`centre`, `yaw`) and the disruption field are left for the caller; `quad_size` is the
/// returned canvas.
pub fn seep_sync(u: &mut MyceliumSeepU, state: &SeepState, c: &Settings, g: &SpellbookSettings) -> Vec2 {
    let length = state.length.max(0.4);

    u.length = length;
    u.grow = state.grow;
    u.retreat = state.retreat;
    u.fade = state.fade;
    u.seed = state.seed;

    u.half_width = c.lane_half_width.max(0.05);
    u.taper = c.lane_taper;
    u.back = c.lane_back.max(0.0);
    u.edge = c.lane_edge.max(0.01);
    u.ragged = c.lane_ragged * g.noise_strength;
    u.ragged_scale = (c.lane_ragged_scale * g.noise_frequency).max(0.02);
    u.warp = c.lane_warp * g.noise_strength;

    u.cell = c.web_cell.max(0.03);
    u.stretch = c.web_stretch.max(0.05);
    u.jitter = c.web_jitter;
    u.core = c.web_core.max(0.001);
    u.spread = c.web_spread.max(0.0);
    u.depth_min = c.web_depth_min.max(0.0);
    u.depth_max = (c.web_depth_min + 0.005).max(c.web_depth_max);
    u.depth_pitch = (c.web_depth_pitch * g.noise_frequency).max(0.01);
    u.absorb = c.web_absorb.max(0.0);
    u.parallax = c.web_parallax;
    u.branch = c.web_branch;
    u.branch_scale = c.web_branch_scale.max(1.0);

    u.pulse_spacing = c.pulse_spacing.max(0.05);
    u.pulse_speed = c.pulse_speed * g.noise_speed;
    u.pulse_sharp = c.pulse_sharp.max(1.0);
    u.pulse_gain = c.pulse_gain * g.shader_intensity;

    u.stone_step = c.stone_step.max(0.02);
    u.seam_level = c.seam_level;
    u.seam_width = c.seam_width.max(0.002);
    u.seam_weight = c.seam_weight;
    u.seam_relief = c.seam_relief;
    u.seam_glow = c.seam_glow * g.glow;
    u.pore_pitch = (c.pore_pitch * g.noise_frequency).max(0.1);
    u.pore_cut = c.pore_cut;
    u.pore_weight = c.pore_weight;
    u.polish_seal = c.polish_seal;
    u.bleed = c.stone_bleed;

    u.emissive = c.seep_emissive * g.glow;
    u.opacity = c.seep_opacity * g.opacity;
    u.depth_fade = c.seep_depth_fade.max(0.01);
    u.color_deep = c.color_seep_deep;
    u.color_shallow = c.color_seep_shallow;
    u.color_pulse = c.color_seep_pulse;
    u.color_seam = c.color_seep_seam;
    u.global_glow = g.glow;

    // The quad, re-derived every frame so a drag re-scales the canvas.
    let pad = c.lane_edge.max(0.01) + c.lane_ragged.abs() + 0.4;
    let across = (c.lane_half_width.max(0.05) + pad) * 2.0;
    let down = length + c.lane_back.max(0.0) * 2.0 + pad * 2.0;
    u.quad_size = Vec2::new(across, down);
    u.quad_size
}
