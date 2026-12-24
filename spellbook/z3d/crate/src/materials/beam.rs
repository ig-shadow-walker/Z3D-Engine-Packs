//! The beam (the reference's `BeamMaterial`): a sustained column of light whose whole shape the
//! vertex shader makes, drawn in six passes over four meshes: the tube three times (halo, shell,
//! core), the coils' ribbons, the shock discs and the charge held in the hands.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::icosphere_triangles;
use crate::settings::{Beam, SpellbookSettings};
use crate::uniforms::shape_desc;

/// The passes a beam is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeamPass {
    /// The white-hot rod.
    Core = 0,
    /// The sheath around it.
    Shell = 1,
    /// The wide outer bloom.
    Halo = 2,
    /// Ribbons spiralling around the column.
    Coil = 3,
    /// Shock discs racing downrange.
    Ring = 4,
    /// The charge in the caster's hands.
    Orb = 5,
}

fx_uniforms! {
    pub struct BeamU {
        origin: Vec3,
        target: Vec3,
        side: Vec3,
        seed: f32,
        progress: f32,
        fade: f32,
        width_fade: f32,
        charge: f32,
        radius: f32,
        radius_near: f32,
        radius_curve: f32,
        radius_scale: f32,
        flare: f32,
        flare_width: f32,
        throb: f32,
        throb_scale: f32,
        throb_speed: f32,
        wander: f32,
        wander_scale: f32,
        wander_speed: f32,
        ripple: f32,
        ripple_bands: f32,
        ripple_scale: f32,
        ripple_speed: f32,
        streak: f32,
        streak_sharp: f32,
        streak_scale: f32,
        streak_bands: f32,
        streak_glow: f32,
        flow_speed: f32,
        core_sharp: f32,
        core_fill: f32,
        edge_power: f32,
        shell_rim: f32,
        shell_fill: f32,
        halo_rim: f32,
        pass_opacity: f32,
        mouth_glow: f32,
        mouth_length: f32,
        tip_glow: f32,
        tip_length: f32,
        coils: f32,
        coil_turns: f32,
        coil_speed: f32,
        coil_radius: f32,
        coil_flare: f32,
        coil_width: f32,
        coil_width_tip: f32,
        coil_sharp: f32,
        coil_pulse: f32,
        coil_pulse_freq: f32,
        coil_pulse_speed: f32,
        ring_count: f32,
        ring_speed: f32,
        ring_inner: f32,
        ring_outer: f32,
        ring_swell: f32,
        ring_fade: f32,
        ring_sharp: f32,
        orb_turbulence: f32,
        orb_scale: f32,
        orb_flow: f32,
        orb_bands: f32,
        orb_rim: f32,
        orb_centre: Vec3,
        orb_size: f32,
        opacity: f32,
        glow: f32,
        soft_fade: f32,
        color_core: Vec3,
        color_inner: Vec3,
        color_outer: Vec3,
        color_halo: Vec3,
        color_coil: Vec3,
        color_coil_edge: Vec3,
        color_ring: Vec3,
        global_glow: f32,
    }
}

/// What a cast gives the shader: everything else comes from the settings.
#[derive(Clone, Copy, Debug)]
pub struct BeamState {
    /// The hands, and where the column lands.
    pub origin: Vec3,
    pub target: Vec3,
    pub side: Vec3,
    /// How far the leading edge has got, 0 to 1.
    pub progress: f32,
    pub fade: f32,
    pub width_fade: f32,
    /// The wind-up, 0 to 1.
    pub charge: f32,
    pub seed: f32,
    pub coils: f32,
    pub rings: f32,
    /// The charge's size, in metres (it sits at `origin`).
    pub orb_size: f32,
}

/// The settings and a cast's state as one pass's numbers (the reference's `sync`).
pub fn beam_uniforms(pass: BeamPass, state: &BeamState, c: &Beam, g: &SpellbookSettings) -> BeamU {
    let (radius_scale, pass_opacity, glow) = match pass {
        BeamPass::Core => (c.core_width, 1.0, c.glow),
        BeamPass::Shell => (c.shell_width, c.shell_opacity, c.glow),
        BeamPass::Halo => (c.halo_width, c.halo_opacity, c.glow * 0.8),
        BeamPass::Coil => (1.0, c.coil_opacity, c.coil_glow),
        BeamPass::Ring => (1.0, c.ring_opacity, c.ring_glow),
        BeamPass::Orb => (1.0, c.orb_opacity, c.orb_glow),
    };
    BeamU {
        origin: state.origin,
        target: state.target,
        side: state.side,
        seed: state.seed,
        progress: state.progress,
        fade: state.fade,
        width_fade: state.width_fade,
        charge: state.charge,
        radius: c.radius,
        radius_near: c.radius_near,
        radius_curve: c.radius_curve,
        radius_scale,
        flare: c.flare,
        flare_width: c.flare_width,
        throb: c.throb,
        throb_scale: c.throb_scale,
        throb_speed: c.throb_speed * g.animation_speed,
        wander: c.wander * g.randomness * g.noise_strength,
        wander_scale: c.wander_scale * g.noise_frequency,
        wander_speed: c.wander_speed * g.noise_speed,
        ripple: c.ripple * g.noise_strength,
        ripple_bands: c.ripple_bands,
        ripple_scale: c.ripple_scale * g.noise_frequency,
        ripple_speed: c.ripple_speed * g.noise_speed,
        streak: c.streak,
        streak_sharp: c.streak_sharp,
        streak_scale: c.streak_scale * g.noise_frequency,
        streak_bands: c.streak_bands,
        streak_glow: c.streak_glow,
        flow_speed: c.flow_speed * g.noise_speed,
        core_sharp: c.core_sharp,
        core_fill: c.core_fill,
        edge_power: c.edge_power,
        shell_rim: c.shell_rim,
        shell_fill: c.shell_fill,
        halo_rim: c.halo_rim,
        pass_opacity,
        mouth_glow: c.mouth_glow,
        mouth_length: c.mouth_length,
        tip_glow: c.tip_glow,
        tip_length: c.tip_length,
        coils: state.coils,
        coil_turns: c.coil_turns,
        coil_speed: c.coil_speed,
        coil_radius: c.coil_radius,
        coil_flare: c.coil_flare,
        coil_width: c.coil_width,
        coil_width_tip: c.coil_width_tip,
        coil_sharp: c.coil_sharp,
        coil_pulse: c.coil_pulse,
        coil_pulse_freq: c.coil_pulse_freq,
        coil_pulse_speed: c.coil_pulse_speed,
        ring_count: state.rings,
        ring_speed: c.ring_speed,
        ring_inner: c.ring_inner,
        ring_outer: c.ring_outer,
        ring_swell: c.ring_swell,
        ring_fade: c.ring_fade,
        ring_sharp: c.ring_sharp,
        orb_turbulence: c.orb_turbulence * g.turbulence,
        orb_scale: c.orb_scale,
        orb_flow: c.orb_flow * g.noise_speed,
        orb_bands: c.orb_bands,
        orb_rim: c.orb_rim,
        orb_centre: state.origin,
        orb_size: state.orb_size,
        opacity: c.opacity * g.opacity,
        glow,
        soft_fade: c.soft_fade,
        color_core: c.color_core,
        color_inner: c.color_inner,
        color_outer: c.color_outer,
        color_halo: c.color_halo,
        color_coil: c.color_coil,
        color_coil_edge: c.color_coil_edge,
        color_ring: c.color_ring,
        global_glow: g.glow,
    }
}

/// The charge's mesh: a unit sphere (the reference's icosahedron of detail 4).
pub fn beam_orb_mesh() -> Mesh {
    let positions: Vec<[f32; 3]> = icosphere_triangles(4).iter().map(|p| p.to_array()).collect();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; positions.len()]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh
}

/// One pass of a beam over `mesh` (the reference's `createBeamMaterial`): added light, both
/// faces, drawn in the reference's order (the halo, the shell, then the rest, the charge last).
pub fn beam_shape(pass: BeamPass, mesh: Mesh) -> ShapeDesc {
    let (label, name, order) = match pass {
        BeamPass::Core => ("Beam core", "materials/beam-core.wesl", 13.0),
        BeamPass::Shell => ("Beam shell", "materials/beam-shell.wesl", 12.0),
        BeamPass::Halo => ("Beam halo", "materials/beam-halo.wesl", 11.0),
        BeamPass::Coil => ("Beam coils", "materials/beam-coil.wesl", 13.0),
        BeamPass::Ring => ("Beam discs", "materials/beam-ring.wesl", 13.0),
        BeamPass::Orb => ("Beam charge", "materials/beam-orb.wesl", 14.0),
    };
    let source = include_str!("beam.wesl").replace("const BEAM_PASS: i32 = 0;", &format!("const BEAM_PASS: i32 = {};", pass as i32));
    let mut desc = shape_desc::<BeamU>(label, mesh, name, &source, FxBlend::Add, true);
    desc.reads_depth = true;
    desc.depth_bias = order;
    desc
}
