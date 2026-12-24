//! Small things the hybrid spells (Frozen Lightning, Fire Tornado, Black Flame) share.

use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::{Emitter, ParticlePool, Shape};

use crate::spell::Fx;

pub const TAU: f32 = std::f32::consts::TAU;

pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

/// The original's `smooth(a, b, x)`: a smoothstep that tolerates reversed edges.
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

pub fn lerp(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::rgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

pub fn scale(a: LinearRgba, k: f32) -> LinearRgba {
    LinearRgba::rgb(a.red * k, a.green * k, a.blue * k)
}

pub fn mul(a: LinearRgba, b: LinearRgba) -> LinearRgba {
    LinearRgba::rgb(a.red * b.red, a.green * b.green, a.blue * b.blue)
}

pub fn vec(c: LinearRgba) -> Vec4 {
    Vec4::new(c.red, c.green, c.blue, 1.0)
}

/// An emitter of `spell.kind` (kind 0 if the file doesn't have it).
pub fn emitter(pool: &ParticlePool, kind: &str, shape: Shape, radius: f32, spread: f32, radial: f32) -> Emitter {
    Emitter::new(pool.kind(kind).unwrap_or(0), shape, radius, spread, radial)
}

/// A ground splat of the original's fields.
pub fn splat(fx: &mut Fx, s: Splat) {
    fx.ground.splat(s);
}

pub fn pattern(name: &str) -> Pattern {
    Pattern::from_name(name)
}

/// The original's `rig.punch` (left out with less motion).
pub fn punch(fx: &mut Fx, degrees: f32, settle: f32) {
    if !fx.reduced {
        fx.punch.add(degrees, settle);
    }
}
