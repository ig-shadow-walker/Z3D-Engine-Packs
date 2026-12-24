//! Lightning (the reference's `LightningMaterial`): a bolt of filaments whose whole path the
//! vertex shader makes, drawn as a wide halo and a hot core over the same ribbons.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::create_bolt_ribbon_geometry;
use crate::settings::{SpellbookSettings, Thunder};
use crate::uniforms::shape_desc;

/// The two passes a bolt is drawn in: the same ribbons, a different width and profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoltPass {
    /// The hot filament.
    Core,
    /// The wide halo it sits in.
    Glow,
}

fx_uniforms! {
    pub struct LightningU {
        pass: f32,
        origin: Vec3,
        target: Vec3,
        side: Vec3,
        sag: f32,
        seed: f32,
        restrike: f32,
        progress: f32,
        fade: f32,
        strands: f32,
        spread: f32,
        spread_near: f32,
        spread_curve: f32,
        twist: f32,
        twist_speed: f32,
        branch_dim: f32,
        jitter: f32,
        jitter_scale: f32,
        octaves: f32,
        jitter_falloff: f32,
        crawl: f32,
        pinch: f32,
        converge: f32,
        width: f32,
        width_tip: f32,
        width_curve: f32,
        core_width: f32,
        core_sharp: f32,
        glow_falloff: f32,
        width_scale: f32,
        pass_opacity: f32,
        soft_fade: f32,
        flicker: f32,
        flicker_speed: f32,
        strand_flash: f32,
        tip_glow: f32,
        tip_length: f32,
        opacity: f32,
        glow: f32,
        color_core: Vec3,
        color_inner: Vec3,
        color_outer: Vec3,
        color_halo: Vec3,
        global_glow: f32,
    }
}

/// A cast's own state (the reference's `sync` argument).
#[derive(Clone, Copy, Debug, Default)]
pub struct BoltState {
    /// The hand and the impact point, in cast space.
    pub origin: Vec3,
    pub target: Vec3,
    pub side: Vec3,
    /// How far the strike front has got, 0 to 1.
    pub progress: f32,
    pub fade: f32,
    pub seed: f32,
    pub strands: f32,
}

/// One pass's numbers from the spell's settings and the cast's state (the reference's `sync`).
pub fn lightning_uniforms(pass: BoltPass, state: &BoltState, c: &Thunder, g: &SpellbookSettings) -> LightningU {
    let halo = pass == BoltPass::Glow;
    LightningU {
        pass: if halo { 1.0 } else { 0.0 },
        origin: state.origin,
        target: state.target,
        side: state.side,
        seed: state.seed,
        progress: state.progress,
        fade: state.fade,
        strands: state.strands,
        sag: c.sag,
        restrike: c.restrike,
        spread: c.spread,
        spread_near: c.spread_near,
        spread_curve: c.spread_curve,
        twist: c.twist,
        twist_speed: c.twist_speed,
        branch_dim: c.branch_dim,
        // The kinks are where the randomness and noise multipliers bite.
        jitter: c.jitter * g.randomness * g.noise_strength,
        jitter_scale: c.jitter_scale * g.noise_frequency,
        octaves: c.octaves.round(),
        jitter_falloff: c.jitter_falloff,
        crawl: c.crawl * g.noise_speed,
        pinch: c.pinch,
        converge: c.converge,
        width: c.width,
        width_tip: c.width_tip,
        width_curve: c.width_curve,
        core_width: c.core_width,
        core_sharp: c.core_sharp,
        glow_falloff: c.glow_falloff,
        width_scale: if halo { c.glow_width } else { 1.0 },
        pass_opacity: if halo { c.glow_opacity } else { 1.0 },
        soft_fade: c.soft_fade,
        flicker: c.flicker,
        flicker_speed: c.flicker_speed,
        strand_flash: c.strand_flash,
        tip_glow: c.tip_glow,
        tip_length: c.tip_length,
        opacity: c.opacity * g.opacity,
        glow: c.glow,
        color_core: c.color_core,
        color_inner: c.color_inner,
        color_outer: c.color_outer,
        color_halo: c.color_halo,
        global_glow: g.glow,
    }
}

/// One pass of a bolt of up to `strands` filaments, `nodes` samples each (the reference's
/// `createLightningMaterial` on its bolt ribbon).
pub fn lightning_shape(pass: BoltPass, nodes: usize, strands: usize) -> ShapeDesc {
    let label = if pass == BoltPass::Glow { "Lightning halo" } else { "Lightning core" };
    let mut desc = shape_desc::<LightningU>(label, create_bolt_ribbon_geometry(nodes, strands), "materials/lightning.wesl", include_str!("lightning.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    // The halo first, so the core adds on top of it.
    desc.depth_bias = if pass == BoltPass::Glow { 0.0 } else { 1.0 };
    desc
}
