//! The meteor's fire trail (the reference's `VolumetricFireMaterial`): a black-body volume
//! raymarched inside a camera-facing proxy hull (a `RibbonGeometry` with its frame).

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::RibbonGeometry;
use crate::settings::{Meteor, SpellbookSettings};
use crate::uniforms::shape_desc;

/// How far past the nominal tube radius the fringe shred can push density (the shader's
/// `REACH_HI`).
pub const FIRE_SHRED_REACH: f32 = 1.55;

/// The volume's whole outward reach in units of the tube radius: what the hull has to contain
/// (the 1.3 is margin, so the cap's silhouette never sits on the hull's edge).
pub fn fire_hull_reach(c: &Meteor) -> f32 {
    FIRE_SHRED_REACH * (1.0 + c.trail_bulge) * 1.3
}

fx_uniforms! {
    pub struct FireU {
        color_core: Vec3,
        color_mid: Vec3,
        color_edge: Vec3,
        color_smoke: Vec3,
        /* shape */
        radius: f32,
        head_size: f32,
        plume: f32,
        wake_spread: f32,
        stream_length: f32,
        arc_length: f32,
        tail_pad: f32,
        detachment: f32,
        softness: f32,
        shred: f32,
        bulge: f32,
        bulge_scale: f32,
        /* motion */
        flow: f32,
        buoyancy: f32,
        swirl: f32,
        swirl_speed: f32,
        vortex: f32,
        ring_freq: f32,
        ring_speed: f32,
        noise_frequency: f32,
        noise_strength: f32,
        warp: f32,
        tongue: f32,
        stream_stretch: f32,
        wisp: f32,
        flicker: f32,
        lick: f32,
        octaves: f32,
        /* temperature and radiance */
        temp_core: f32,
        temp_edge: f32,
        emission_curve: f32,
        heat_focus: f32,
        heat_falloff: f32,
        heat_follow: f32,
        tail_heat: f32,
        palette: f32,
        scatter: f32,
        scatter_falloff: f32,
        /* rendering */
        density: f32,
        soot: f32,
        core_clarity: f32,
        emission: f32,
        opacity: f32,
        steps: f32,
        seed: f32,
        head_fade: f32,
        tail_fade: f32,
        shader_intensity: f32,
        global_glow: f32,
    }
}

impl FireU {
    /// The settings' values (the reference's `sync`). The hull's numbers (`radius`,
    /// `stream_length`, `arc_length`, `tail_pad`) and the cast's (`seed`, `head_fade`) are the
    /// spell's to write after.
    pub fn from_settings(c: &Meteor, g: &SpellbookSettings) -> Self {
        FireU {
            radius: c.trail_width,
            head_size: c.trail_head_size,
            plume: c.trail_plume,
            wake_spread: c.trail_wake_spread,
            stream_length: 6.0,
            arc_length: 7.0,
            tail_pad: 0.3,
            detachment: c.trail_detachment,
            softness: c.trail_softness,
            shred: c.trail_shred,
            bulge: c.trail_bulge,
            bulge_scale: c.trail_bulge_scale,
            flow: c.trail_speed * g.noise_speed,
            buoyancy: c.trail_buoyancy * g.noise_speed,
            swirl: c.trail_curl * g.turbulence,
            swirl_speed: c.trail_speed * 0.35 * g.noise_speed,
            vortex: c.trail_vortex * g.turbulence,
            ring_freq: c.trail_ring_frequency,
            ring_speed: c.trail_ring_speed * g.noise_speed,
            noise_frequency: c.trail_noise_frequency * g.noise_frequency,
            noise_strength: 0.28 * c.trail_turbulence * c.trail_noise_strength * g.turbulence * g.noise_strength,
            warp: c.trail_warp * g.turbulence,
            tongue: c.trail_tongue,
            stream_stretch: c.trail_stream_stretch,
            wisp: c.trail_wisps,
            flicker: c.trail_flicker,
            lick: c.trail_lick,
            octaves: c.trail_octaves,
            temp_core: c.trail_temp_core,
            temp_edge: c.trail_temp_edge,
            emission_curve: c.trail_emission_curve,
            heat_focus: c.trail_heat_focus,
            heat_falloff: c.trail_heat_falloff,
            heat_follow: c.trail_heat_follow,
            tail_heat: c.trail_tail_heat,
            palette: c.trail_palette,
            scatter: c.trail_scatter,
            scatter_falloff: c.trail_scatter_falloff,
            density: c.trail_density,
            soot: c.trail_soot,
            core_clarity: c.trail_core_clarity,
            emission: c.trail_glow * 2.4,
            opacity: c.trail_opacity * g.opacity,
            steps: c.trail_steps,
            seed: 0.0,
            head_fade: 0.0,
            tail_fade: c.trail_tail_fade,
            // The palette is shared with the rock's seams and the detonation.
            color_core: c.color_hot,
            color_mid: c.color_flame_mid,
            color_edge: c.color_flame_edge,
            color_smoke: c.color_flame_smoke,
            shader_intensity: g.shader_intensity,
            global_glow: g.glow,
        }
    }
}

/// The trail's shape on `ribbon`'s mesh: premultiplied, no depth test (the march clips itself on
/// the scene's depth), drawn after the smoke and before the additive particles.
pub fn fire_shape(ribbon: &RibbonGeometry) -> ShapeDesc {
    let mut desc = shape_desc::<FireU>("meteor.trail", ribbon.mesh(), "materials/volumetric_fire.wesl", include_str!("volumetric_fire.wesl"), FxBlend::Premultiplied, true);
    desc.reads_depth = true;
    desc.depth_always = true;
    desc.depth_bias = 11.0;
    desc
}
