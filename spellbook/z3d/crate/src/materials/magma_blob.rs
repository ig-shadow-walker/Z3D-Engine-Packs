//! A lump of the pool in the air (the reference's `MagmaBlobMaterial`): melt that chills into
//! cracked black plates over its flight. The body of a [`Projectile`](crate::vfx::projectile::Projectile).

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Magma, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    /// The blob's numbers (the reference's `createMagmaBlobMaterial`).
    pub struct MagmaBlobU {
        color_hot: Vec3,
        color_melt: Vec3,
        color_crust: Vec3,
        color_seam: Vec3,
        crust: f32,
        crust_grow: f32,
        crack_scale: f32,
        crack_width: f32,
        seam_glow: f32,
        rim: f32,
        rim_power: f32,
        shade: f32,
        ambient: f32,
        flash_gain: f32,
        glow: f32,
        opacity: f32,
        soft_fade: f32,
        global_glow: f32,
    }
}

/// The blobs' shape: `mesh` is one blob in unit space. Transparent but writing depth, both
/// faces, soft against the scene.
pub fn magma_blob_shape(mesh: Mesh) -> ShapeDesc {
    let mut desc = shape_desc::<MagmaBlobU>("magma.blobs", mesh, "materials/magma_blob.wesl", include_str!("magma_blob.wesl"), FxBlend::Blend, true);
    desc.double_sided = true;
    desc.depth_write = true;
    desc.reads_depth = true;
    desc
}

/// The palette and every shading control from the live settings.
pub fn magma_blob_uniforms(c: &Magma, g: &SpellbookSettings) -> MagmaBlobU {
    MagmaBlobU {
        color_hot: c.color_blob_hot,
        color_melt: c.color_blob_melt,
        color_crust: c.color_blob_crust,
        color_seam: c.color_blob_seam,
        crust: c.blob_crust,
        crust_grow: c.blob_crust_grow,
        crack_scale: c.blob_crack_scale * g.noise_frequency,
        crack_width: c.blob_crack_width,
        seam_glow: c.blob_seam_glow,
        rim: c.blob_rim,
        rim_power: c.blob_rim_power,
        shade: c.blob_shade,
        ambient: c.blob_ambient,
        flash_gain: c.blob_flash_gain,
        glow: c.blob_glow * g.glow,
        opacity: c.blob_opacity * g.opacity,
        soft_fade: c.blob_soft_fade,
        global_glow: g.glow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uniforms::Uniforms;

    #[test]
    fn magma_blob_numbers_match_the_shader() {
        let layout = MagmaBlobU::layout();
        let source = include_str!("magma_blob.wesl");
        for name in &layout.names {
            assert!(source.contains(&format!("u_{name}(")), "the shader never reads u_{name}()");
        }
    }
}
