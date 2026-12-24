//! One drop of the geyser's column on its way back down (the reference's `GeyserDropMaterial`):
//! a lens with its hot spot on the far side, white with air where it tore off and clearing as it
//! falls. The body of a [`Projectile`](crate::vfx::projectile::Projectile).

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{Geyser, SpellbookSettings};
use crate::uniforms::shape_desc;

fx_uniforms! {
    /// The drop's numbers (the reference's `createGeyserDropMaterial`).
    pub struct GeyserDropU {
        color_clear: Vec3,
        color_froth: Vec3,
        color_spot: Vec3,
        color_rim: Vec3,
        ior: f32,
        spot: f32,
        spot_power: f32,
        rim: f32,
        rim_power: f32,
        froth: f32,
        froth_fade: f32,
        ambient: f32,
        shade: f32,
        flash_gain: f32,
        glow: f32,
        opacity: f32,
        soft_fade: f32,
        global_glow: f32,
    }
}

/// The drops' shape: `mesh` is one drop in unit space. Transparent, not writing depth (a hundred
/// drops sorting against one another punch holes in the ones behind), both faces.
pub fn geyser_drop_shape(mesh: Mesh) -> ShapeDesc {
    let mut desc = shape_desc::<GeyserDropU>("geyser.drops", mesh, "materials/geyser_drop.wesl", include_str!("geyser_drop.wesl"), FxBlend::Blend, true);
    desc.double_sided = true;
    desc.depth_write = false;
    desc.reads_depth = true;
    desc
}

/// The four pickers and every shading control from the live settings.
pub fn geyser_drop_uniforms(c: &Geyser, g: &SpellbookSettings) -> GeyserDropU {
    GeyserDropU {
        color_clear: c.color_drop_clear,
        color_froth: c.color_drop_froth,
        color_spot: c.color_drop_spot,
        color_rim: c.color_drop_rim,
        ior: c.drop_ior.max(1.001),
        spot: c.drop_spot,
        spot_power: c.drop_spot_power,
        rim: c.drop_rim * g.fresnel,
        rim_power: c.drop_rim_power,
        froth: c.drop_froth,
        froth_fade: c.drop_froth_fade,
        ambient: c.drop_ambient,
        shade: c.drop_shade,
        flash_gain: c.drop_flash_gain,
        glow: c.drop_glow * g.glow,
        opacity: c.drop_opacity * g.opacity,
        soft_fade: c.drop_soft_fade,
        global_glow: g.glow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uniforms::Uniforms;

    #[test]
    fn geyser_drop_numbers_match_the_shader() {
        let layout = GeyserDropU::layout();
        let source = include_str!("geyser_drop.wesl");
        for name in &layout.names {
            assert!(source.contains(&format!("u_{name}(")), "the shader never reads u_{name}()");
        }
    }
}
