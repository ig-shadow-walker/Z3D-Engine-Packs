//! The sheet a jet throws where it lands (the reference's `DeflectionSheetMaterial`): the jet's
//! in-plane momentum spread round the contact point by the Poisson kernel, a crown lifted by the
//! reversed normal momentum, thinning as q / r with a bright rim. Added, both faces, soft
//! against the scene.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::geometry::create_beam_tube_geometry;
use crate::settings::{SpellbookSettings, Torrent};
use crate::uniforms::shape_desc;

fx_uniforms! {
    /// The sheet's numbers (the reference's `createDeflectionSheetMaterial`).
    pub struct DeflectionSheetU {
        contact: Vec3,
        normal: Vec3,
        axis: Vec3,
        binormal: Vec3,
        k: f32,
        reach: f32,
        fan_power: f32,
        open: f32,
        crown: f32,
        crown_fall: f32,
        fingers: f32,
        finger_depth: f32,
        finger_scale: f32,
        finger_speed: f32,
        ripple: f32,
        ripple_scale: f32,
        ripple_speed: f32,
        age: f32,
        seed: f32,
        thin: f32,
        body: f32,
        rim_width: f32,
        rim_gain: f32,
        fresnel: f32,
        specular: f32,
        gloss: f32,
        opacity: f32,
        glow: f32,
        soft_fade: f32,
        fade: f32,
        color_sheet: Vec3,
        color_thin: Vec3,
        color_rim: Vec3,
        color_spray: Vec3,
        global_glow: f32,
    }
}

/// The cast's own frame for the sheet this frame (the reference's sync `state`).
#[derive(Clone, Copy, Debug)]
pub struct SheetState {
    pub contact: Vec3,
    pub normal: Vec3,
    pub axis: Vec3,
    pub binormal: Vec3,
    /// The in-plane momentum fraction, 0..0.985.
    pub k: f32,
    /// The reversed normal momentum, 0..1.
    pub crown: f32,
    /// 0..1 of the fan that exists yet.
    pub open: f32,
    pub age: f32,
    pub seed: f32,
    pub fade: f32,
}

/// The sheet's shape on a `rings` by `bearings` grid.
pub fn deflection_sheet_shape(rings: usize, bearings: usize) -> ShapeDesc {
    let mut desc = shape_desc::<DeflectionSheetU>("torrent.sheet", create_beam_tube_geometry(rings, bearings), "materials/deflection_sheet.wesl", include_str!("deflection_sheet.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    desc.double_sided = true;
    desc
}

/// The live settings and the cast's frame.
pub fn deflection_sheet_uniforms(c: &Torrent, g: &SpellbookSettings, state: &SheetState) -> DeflectionSheetU {
    DeflectionSheetU {
        contact: state.contact,
        normal: state.normal,
        axis: state.axis,
        binormal: state.binormal,
        k: state.k,
        open: state.open,
        age: state.age,
        seed: state.seed,
        fade: state.fade,
        reach: c.fan_reach,
        fan_power: c.fan_power,
        // Scaled by the reflection's own normal component.
        crown: c.fan_crown * state.crown,
        crown_fall: c.fan_crown_fall,
        fingers: c.fan_fingers,
        finger_depth: c.fan_finger_depth * g.randomness,
        finger_scale: c.fan_finger_scale * g.noise_frequency,
        finger_speed: c.fan_finger_speed * g.noise_speed,
        ripple: c.fan_ripple * g.noise_strength,
        ripple_scale: c.fan_ripple_scale * g.noise_frequency,
        ripple_speed: c.fan_ripple_speed * g.noise_speed,
        thin: c.fan_thin,
        body: c.fan_body,
        rim_width: c.fan_rim_width,
        rim_gain: c.fan_rim_gain,
        fresnel: c.fan_fresnel * g.fresnel,
        specular: c.fan_specular,
        gloss: c.fan_gloss,
        opacity: c.fan_opacity * g.opacity,
        glow: c.fan_glow * g.glow,
        soft_fade: c.fan_soft_fade,
        color_sheet: c.color_sheet,
        color_thin: c.color_sheet_thin,
        color_rim: c.color_sheet_rim,
        color_spray: c.color_sheet_spray,
        global_glow: g.glow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uniforms::Uniforms;

    #[test]
    fn deflection_sheet_numbers_match_the_shader() {
        let layout = DeflectionSheetU::layout();
        let source = include_str!("deflection_sheet.wesl");
        for name in &layout.names {
            assert!(source.contains(&format!("u_{name}(")), "the shader never reads u_{name}()");
        }
    }
}
