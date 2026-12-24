//! The snare (the reference's `SnareMaterial`): the cage, a tower of lightning ribbons whose
//! paths the vertex shader makes (drawn as a wide halo and a hot core), and the charged circle on
//! the floor under it.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::create_bolt_ribbon_geometry;
use crate::settings::{Snare, SpellbookSettings};
use crate::uniforms::shape_desc;

/// The two passes the cage is drawn in: the same ribbons, a different width and profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnarePass {
    /// The hot filaments.
    Core,
    /// The wide halo they sit in.
    Glow,
}

fx_uniforms! {
    pub struct SnareCageU {
        centre: Vec3,
        hand: Vec3,
        front: Vec3,
        radius: f32,
        height: f32,
        seed: f32,
        restrike: f32,
        fade: f32,
        count_leash: f32,
        count_column: f32,
        count_tendril: f32,
        count_rim: f32,
        leash_sag: f32,
        leash_spread: f32,
        leash_cling: f32,
        leash_kink: f32,
        leash_width: f32,
        height_curve: f32,
        throat: f32,
        column_spread: f32,
        column_curve: f32,
        column_flare: f32,
        column_twist: f32,
        column_spin: f32,
        column_kink: f32,
        column_width: f32,
        column_taper: f32,
        tendril_inner: f32,
        tendril_reach: f32,
        tendril_curve: f32,
        tendril_wander: f32,
        tendril_arch: f32,
        tendril_hug: f32,
        tendril_spin: f32,
        tendril_kink: f32,
        tendril_width: f32,
        tendril_dim: f32,
        rim_span: f32,
        rim_speed: f32,
        rim_height: f32,
        rim_jitter: f32,
        rim_kink: f32,
        rim_width: f32,
        rim_dim: f32,
        jitter: f32,
        jitter_scale: f32,
        octaves: f32,
        jitter_falloff: f32,
        crawl: f32,
        pinch: f32,
        width: f32,
        width_scale: f32,
        pass_opacity: f32,
        strand_flash: f32,
        flicker_speed: f32,
        flicker: f32,
        core_sharp: f32,
        glow_falloff: f32,
        soft_fade: f32,
        opacity: f32,
        glow: f32,
        color_core: Vec3,
        color_inner: Vec3,
        color_outer: Vec3,
        color_halo: Vec3,
        global_glow: f32,
    }
}

fx_uniforms! {
    pub struct SnareFieldU {
        centre: Vec3,
        /// Radians it's turned about its middle.
        turn: f32,
        quad_size: f32,
        radius: f32,
        boundary: f32,
        boundary_glow: f32,
        fill: f32,
        falloff: f32,
        veins: f32,
        vein_scale: f32,
        vein_sharp: f32,
        warp: f32,
        crawl: f32,
        rings: f32,
        ring_speed: f32,
        spokes: f32,
        spoke_length: f32,
        spin: f32,
        core: f32,
        core_size: f32,
        pulse: f32,
        pulse_speed: f32,
        seed: f32,
        fade: f32,
        opacity: f32,
        color_field: Vec3,
        color_edge: Vec3,
        global_glow: f32,
    }
}

/// How many ribbons each role has now.
#[derive(Clone, Copy, Debug, Default)]
pub struct SnareCounts {
    pub leash: usize,
    pub column: usize,
    pub tendril: usize,
    pub rim: usize,
}

/// What a cast gives the cage's shader: everything else comes from the settings.
#[derive(Clone, Copy, Debug)]
pub struct SnareState {
    /// The trap's point on the floor.
    pub centre: Vec3,
    /// Where the leash leaves the caster, and its travelling tip.
    pub hand: Vec3,
    pub front: Vec3,
    /// The footprint in metres, eased by the snap; the column's height in metres.
    pub radius: f32,
    pub height: f32,
    pub fade: f32,
    pub seed: f32,
    pub counts: SnareCounts,
}

/// What a cast gives the field's shader.
#[derive(Clone, Copy, Debug)]
pub struct SnareFieldState {
    /// Its middle, in the cast's space.
    pub centre: Vec3,
    pub turn: f32,
    pub radius: f32,
    pub quad_size: f32,
    pub fade: f32,
    pub seed: f32,
}

/// The settings and a cast's state as one pass's numbers (the reference's cage `sync`).
pub fn snare_cage_uniforms(pass: SnarePass, state: &SnareState, c: &Snare, g: &SpellbookSettings) -> SnareCageU {
    let glow = pass == SnarePass::Glow;
    SnareCageU {
        centre: state.centre,
        hand: state.hand,
        front: state.front,
        radius: state.radius,
        height: state.height,
        seed: state.seed,
        fade: state.fade,
        count_leash: state.counts.leash as f32,
        count_column: state.counts.column as f32,
        count_tendril: state.counts.tendril as f32,
        count_rim: state.counts.rim as f32,
        restrike: c.restrike,
        leash_sag: c.leash_sag,
        leash_spread: c.leash_spread,
        leash_cling: c.leash_cling,
        leash_kink: c.leash_kink,
        leash_width: c.leash_width,
        height_curve: c.height_curve,
        throat: c.throat,
        column_spread: c.column_spread,
        column_curve: c.column_curve,
        column_flare: c.column_flare,
        column_twist: c.column_twist,
        column_spin: c.column_spin,
        column_kink: c.column_kink,
        column_width: c.column_width,
        column_taper: c.column_taper,
        tendril_inner: c.tendril_inner,
        tendril_reach: c.tendril_reach,
        tendril_curve: c.tendril_curve,
        tendril_wander: c.tendril_wander,
        tendril_arch: c.tendril_arch,
        tendril_hug: c.tendril_hug,
        tendril_spin: c.tendril_spin,
        tendril_kink: c.tendril_kink,
        tendril_width: c.tendril_width,
        tendril_dim: c.tendril_dim,
        rim_span: c.rim_span,
        rim_speed: c.rim_speed,
        rim_height: c.rim_height,
        rim_jitter: c.rim_jitter,
        rim_kink: c.rim_kink,
        rim_width: c.rim_width,
        rim_dim: c.rim_dim,
        // The kinks are where the randomness and noise multipliers bite.
        jitter: c.jitter * g.randomness * g.noise_strength,
        jitter_scale: c.jitter_scale * g.noise_frequency,
        octaves: c.octaves.round(),
        jitter_falloff: c.jitter_falloff,
        crawl: c.crawl * g.noise_speed,
        pinch: c.pinch,
        width: c.width,
        width_scale: if glow { c.glow_width } else { 1.0 },
        pass_opacity: if glow { c.glow_opacity } else { 1.0 },
        strand_flash: c.strand_flash,
        flicker_speed: c.flicker_speed,
        flicker: c.flicker,
        core_sharp: c.core_sharp,
        glow_falloff: c.glow_falloff,
        soft_fade: c.soft_fade,
        opacity: c.opacity * g.opacity,
        glow: c.glow,
        color_core: c.color_core,
        color_inner: c.color_inner,
        color_outer: c.color_outer,
        color_halo: c.color_halo,
        global_glow: g.glow,
    }
}

/// The settings and a cast's state as the field's numbers (the reference's field `sync`).
pub fn snare_field_uniforms(state: &SnareFieldState, c: &Snare, g: &SpellbookSettings) -> SnareFieldU {
    SnareFieldU {
        centre: state.centre,
        turn: state.turn,
        quad_size: state.quad_size,
        radius: state.radius,
        fade: state.fade,
        seed: state.seed,
        boundary: c.field_boundary,
        boundary_glow: c.field_boundary_glow,
        fill: c.field_fill,
        falloff: c.field_falloff,
        veins: c.field_veins * g.shader_intensity,
        vein_scale: c.field_vein_scale * g.noise_frequency,
        vein_sharp: c.field_vein_sharp,
        warp: c.field_warp * g.noise_strength,
        crawl: c.field_crawl * g.noise_speed,
        rings: c.field_rings,
        ring_speed: c.field_ring_speed,
        spokes: c.field_spokes.round().max(0.0),
        spoke_length: c.field_spoke_length,
        spin: c.field_spin,
        core: c.field_core,
        core_size: c.field_core_size,
        pulse: c.field_pulse,
        pulse_speed: c.field_pulse_speed,
        opacity: c.field_opacity * g.opacity,
        color_field: c.color_field,
        color_edge: c.color_field_edge,
        global_glow: g.glow,
    }
}

/// One pass of the cage over `strands` ribbons of `nodes` samples each (the reference's
/// `createSnareCageMaterial` on its ribbon strip).
pub fn snare_cage_shape(pass: SnarePass, nodes: usize, strands: usize) -> ShapeDesc {
    let glow = pass == SnarePass::Glow;
    let (label, name) = if glow { ("Snare cage halo", "materials/snare-glow.wesl") } else { ("Snare cage core", "materials/snare-core.wesl") };
    let source = include_str!("snare.wesl").replace("const CAGE_GLOW: bool = false;", &format!("const CAGE_GLOW: bool = {glow};"));
    let mut desc = shape_desc::<SnareCageU>(label, create_bolt_ribbon_geometry(nodes, strands), name, &source, FxBlend::Add, true);
    desc.reads_depth = true;
    // The halo first, so the core adds on top of it (the reference's render orders 11 and 13).
    desc.depth_bias = if glow { 11.0 } else { 13.0 };
    desc
}

/// A flat unit square about the origin (three.js's `PlaneGeometry(1, 1)` laid on the floor).
fn field_mesh() -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [-0.5, 0.0, 0.5], [0.5, 0.0, 0.5]]);
    // (Unused: a mesh drawn by a vertex shader of its own carries the first effect attribute.)
    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 4]);
    mesh.insert_indices(Indices::U32(vec![0, 2, 1, 2, 3, 1]));
    mesh
}

/// The charged circle on the floor (the reference's `createSnareFieldMaterial`): added light,
/// over the decals and under the cage.
pub fn snare_field_shape() -> ShapeDesc {
    let mut desc = shape_desc::<SnareFieldU>("Snare field", field_mesh(), "materials/snare_field.wesl", include_str!("snare_field.wesl"), FxBlend::Add, true);
    // Between the decals that hide and the decals that add (the reference's render order 7).
    desc.depth_bias = -2.0;
    desc
}
