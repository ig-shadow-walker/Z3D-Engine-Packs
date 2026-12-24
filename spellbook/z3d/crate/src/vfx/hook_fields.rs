//! What the scene hooks publish (the reference's vfx/hookFields.js): the numbers a shader needs
//! to know how disrupted, how heavy, how aged and how lit a point is, and the same questions
//! answered for a spell's own code. The shader side is `hook_fields.wesl`:
//!
//! ```ignore
//! import z3d_pack_spellbook::vfx::hook_fields::{disrupt_at, disrupt_shade};
//! // vertex:    o.disrupt = disrupt_at(world, u_disrupt_region(), u_disrupt_power());
//! // fragment:  let d = disrupt_shade(colour, alpha, in.disrupt, in.clip.xy, u_disrupt_power(), u_disrupt_shard());
//! ```
//!
//! A shape that reads a hook has these among its numbers (`disrupt_region: Vec4,
//! disrupt_power: Vec4, disrupt_shard: Vec4`) and fills them every frame from
//! `fx.hooks.disrupt_uniforms()`. Everything here is in the world: cast space plus the floor.

use z3d_engine::prelude::*;

use crate::math::saturate;

/// GLSL's smoothstep, with edges that may meet (the reference's `smooth01`).
pub fn smooth01(a: f32, b: f32, x: f32) -> f32 {
    if b - a <= 0.0 {
        return if x >= b { 1.0 } else { 0.0 };
    }
    let t = saturate((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

/// The disruption field: where spell effects lose their colour and break up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisruptBlock {
    /// Centre and radius (0: no field).
    pub region: Vec4,
    /// Drain, fracture, dim (each 0..1) and the edge's softness.
    pub power: Vec4,
    /// x: a shard's size in pixels.
    pub shard: Vec4,
}

impl Default for DisruptBlock {
    fn default() -> Self {
        DisruptBlock { region: Vec4::ZERO, power: Vec4::new(0.0, 0.0, 0.0, 0.35), shard: Vec4::new(6.0, 0.0, 0.0, 0.0) }
    }
}

impl DisruptBlock {
    pub fn neutralise(&mut self) {
        self.region = Vec4::ZERO;
        self.power = Vec4::new(0.0, 0.0, 0.0, 0.35);
    }

    /// 0..1: how far inside the region a point in the world is (`disrupt_at` in the shader).
    pub fn at(&self, world: Vec3) -> f32 {
        if self.region.w <= 0.0 {
            return 0.0;
        }
        let edge = self.power.w.clamp(0.001, 1.0);
        let d = world.distance(self.region.truncate());
        1.0 - smooth01(self.region.w * (1.0 - edge), self.region.w, d)
    }
}

/// The gravity well: where falling things are heavier or lighter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GravityBlock {
    /// Centre and radius (0: no well).
    pub well: Vec4,
    /// The scale inside, the scale outside, the edge's softness.
    pub mix: Vec4,
}

impl Default for GravityBlock {
    fn default() -> Self {
        GravityBlock { well: Vec4::ZERO, mix: Vec4::new(1.0, 1.0, 0.25, 0.0) }
    }
}

impl GravityBlock {
    pub fn neutralise(&mut self) {
        *self = GravityBlock::default();
    }

    /// Gravity's scale at a point in the world (`gravity_scale_at` in the shader).
    pub fn at(&self, world: Vec3) -> f32 {
        if self.well.w <= 0.0 {
            return 1.0;
        }
        let edge = self.mix.z.clamp(0.001, 1.0);
        let d = world.distance(self.well.truncate());
        let k = 1.0 - smooth01(self.well.w * (1.0 - edge), self.well.w, d);
        self.mix.y + (self.mix.x - self.mix.y) * k
    }
}

/// The ageing field on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AgeBlock {
    /// Centre and radius (0: no field).
    pub field: Vec4,
    /// The edge's softness, the amount and the hollow middle's share of the radius.
    pub shape: Vec4,
    /// Rust, dust, moss, pitting.
    pub mix: Vec4,
    pub bleach: f32,
    /// Metres: the size of the patches.
    pub grain: f32,
    pub rust_color: Vec3,
    pub dust_color: Vec3,
    pub moss_color: Vec3,
}

impl Default for AgeBlock {
    fn default() -> Self {
        AgeBlock {
            field: Vec4::ZERO,
            shape: Vec4::new(0.35, 0.0, 0.0, 0.0),
            mix: Vec4::ZERO,
            bleach: 0.0,
            grain: 1.4,
            rust_color: crate::settings::hex("#7a3b1c").unwrap_or(Vec3::ONE),
            dust_color: crate::settings::hex("#8a8375").unwrap_or(Vec3::ONE),
            moss_color: crate::settings::hex("#3d5a20").unwrap_or(Vec3::ONE),
        }
    }
}

impl AgeBlock {
    pub fn neutralise(&mut self) {
        self.field = Vec4::ZERO;
        self.shape = Vec4::new(0.35, 0.0, 0.0, 0.0);
        self.mix = Vec4::ZERO;
        self.bleach = 0.0;
    }

    /// 0..1: how aged the ground is at (x, z) (`age_field_at` in the shader).
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let f = self.field;
        if f.w <= 0.0 {
            return 0.0;
        }
        let d = (x - f.x).hypot(z - f.z);
        let edge = self.shape.x.clamp(0.001, 1.0);
        let inner = self.shape.z.clamp(0.0, 0.999) * f.w;
        let rise = smooth01(inner * (1.0 - edge), inner + 1e-3, d);
        let fall = 1.0 - smooth01(f.w * (1.0 - edge), f.w, d);
        rise * fall * saturate(self.shape.y)
    }
}

/// The borrowed sun, for shapes that shade by the sun themselves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyBlock {
    /// Towards the sun as borrowed (already blended with the game's own); w is 1 while a spell
    /// aims it and 0 otherwise.
    pub dir: Vec4,
    /// What the sun's colour times strength is multiplied by (1, 1, 1: untouched).
    pub color: Vec4,
}

impl Default for KeyBlock {
    fn default() -> Self {
        KeyBlock { dir: Vec4::new(0.0, 1.0, 0.0, 0.0), color: Vec4::ONE }
    }
}

impl KeyBlock {
    pub fn neutralise(&mut self) {
        *self = KeyBlock::default();
    }
}
