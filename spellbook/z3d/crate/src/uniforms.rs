//! A shader's own numbers, by name. An effect shape carries 80 vec4s for its shader
//! (`FxShape::params` and `more`); [`fx_uniforms!`] packs a struct's fields into them and writes
//! the shader's accessors, so the two sides can't disagree:
//!
//! ```ignore
//! fx_uniforms! {
//!     pub struct RingU {
//!         centre: Vec3,
//!         radius: f32,
//!         tint: Vec3,
//!     }
//! }
//! // Setting up: the shader's source with `u_centre()`, `u_radius()`, `u_tint()` added.
//! let desc = shape_desc::<RingU>("Ring", mesh, "materials/ring.wesl", include_str!("ring.wesl"), FxBlend::Add);
//! // Each frame:
//! RingU { centre, radius, tint }.set(shapes.get_mut(id));
//! ```
//!
//! Field types: `f32`, `Vec2`, `Vec3`, `Vec4` and `[Vec4; N]` (in the shader, `u_name(i)`).
//! The shader's file must import `fx` from `z3d_engine::vfx::fx`.

use bevy::math::{Vec2, Vec3, Vec4};
use z3d_engine::vfx::shapes::{FX_MORE, FxShape};
use z3d_engine::vfx::{FxBlend, ShapeDesc};

/// How many vec4s a shape has for its shader.
pub const SLOTS: usize = 16 + FX_MORE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    F32,
    Vec2,
    Vec3,
    Vec4,
    /// So many vec4s.
    Array(usize),
}

/// A type a uniform struct's field can have.
pub trait Field: Copy {
    const TY: Ty;
    fn zero() -> Self;
    /// Writes it at its slot and component.
    fn put(&self, at: (usize, usize), out: &mut [Vec4; SLOTS]);
}

impl Field for f32 {
    const TY: Ty = Ty::F32;
    fn zero() -> Self {
        0.0
    }
    fn put(&self, at: (usize, usize), out: &mut [Vec4; SLOTS]) {
        out[at.0][at.1] = *self;
    }
}

impl Field for Vec2 {
    const TY: Ty = Ty::Vec2;
    fn zero() -> Self {
        Vec2::ZERO
    }
    fn put(&self, at: (usize, usize), out: &mut [Vec4; SLOTS]) {
        out[at.0][at.1] = self.x;
        out[at.0][at.1 + 1] = self.y;
    }
}

impl Field for Vec3 {
    const TY: Ty = Ty::Vec3;
    fn zero() -> Self {
        Vec3::ZERO
    }
    fn put(&self, at: (usize, usize), out: &mut [Vec4; SLOTS]) {
        out[at.0].x = self.x;
        out[at.0].y = self.y;
        out[at.0].z = self.z;
    }
}

impl Field for Vec4 {
    const TY: Ty = Ty::Vec4;
    fn zero() -> Self {
        Vec4::ZERO
    }
    fn put(&self, at: (usize, usize), out: &mut [Vec4; SLOTS]) {
        out[at.0] = *self;
    }
}

impl<const N: usize> Field for [Vec4; N] {
    const TY: Ty = Ty::Array(N);
    fn zero() -> Self {
        [Vec4::ZERO; N]
    }
    fn put(&self, at: (usize, usize), out: &mut [Vec4; SLOTS]) {
        out[at.0..at.0 + N].copy_from_slice(self);
    }
}

/// Where each field of a uniform struct lives in the shape's vec4s.
#[derive(Debug)]
pub struct Layout {
    pub names: Vec<&'static str>,
    pub types: Vec<Ty>,
    /// Each field's slot and first component.
    pub at: Vec<(usize, usize)>,
    pub slots: usize,
}

impl Layout {
    /// Packs the fields in order: vec4s, vec3s and arrays start a slot; a vec3 leaves its w to a
    /// later float; vec2s share slots in pairs; floats fill what's left open first.
    pub fn new(fields: &[(&'static str, Ty)]) -> Layout {
        let mut next = 0usize;
        // Slots with one open component, and slots whose z and w are open.
        let mut open1: Vec<(usize, usize)> = Vec::new();
        let mut open2: Vec<usize> = Vec::new();
        let mut at = Vec::new();
        for (name, ty) in fields {
            let place = match ty {
                Ty::Vec4 => {
                    next += 1;
                    (next - 1, 0)
                }
                Ty::Array(n) => {
                    // An array stays on one side of the params/more boundary.
                    if next < 16 && next + n > 16 {
                        next = 16;
                    }
                    next += n;
                    (next - n, 0)
                }
                Ty::Vec3 => {
                    next += 1;
                    open1.push((next - 1, 3));
                    (next - 1, 0)
                }
                Ty::Vec2 => match open2.pop() {
                    Some(slot) => (slot, 2),
                    None => {
                        next += 1;
                        open2.push(next - 1);
                        (next - 1, 0)
                    }
                },
                Ty::F32 => {
                    if !open1.is_empty() {
                        open1.remove(0)
                    } else if let Some(slot) = open2.pop() {
                        open1.push((slot, 3));
                        (slot, 2)
                    } else {
                        next += 1;
                        open1.push((next - 1, 1));
                        open2.push(next - 1);
                        (next - 1, 0)
                    }
                }
            };
            assert!(next <= SLOTS, "{name}: a shape's shader has {SLOTS} vec4s for its numbers, and these fields need more");
            at.push(place);
        }
        Layout { names: fields.iter().map(|f| f.0).collect(), types: fields.iter().map(|f| f.1).collect(), at, slots: next }
    }

    /// The shader's accessors: `fn u_<field>() -> <type>` for each field (`u_<field>(i)` for an
    /// array), reading the shape's numbers.
    pub fn wesl(&self) -> String {
        let slot = |s: usize| if s < 16 { format!("fx.params[{s}]") } else { format!("fx.more[{}]", s - 16) };
        let mut out = String::from("\n// The shape's numbers by name (written by fx_uniforms!).\n");
        for ((name, ty), (s, c)) in self.names.iter().zip(&self.types).zip(&self.at) {
            let comp = ["x", "y", "z", "w"];
            let line = match ty {
                Ty::F32 => format!("fn u_{name}() -> f32 {{ return {}.{}; }}\n", slot(*s), comp[*c]),
                Ty::Vec2 => format!("fn u_{name}() -> vec2<f32> {{ return {}.{}; }}\n", slot(*s), if *c == 0 { "xy" } else { "zw" }),
                Ty::Vec3 => format!("fn u_{name}() -> vec3<f32> {{ return {}.xyz; }}\n", slot(*s)),
                Ty::Vec4 => format!("fn u_{name}() -> vec4<f32> {{ return {}; }}\n", slot(*s)),
                Ty::Array(_) if *s < 16 => format!("fn u_{name}(i: u32) -> vec4<f32> {{ return fx.params[{s}u + i]; }}\n"),
                Ty::Array(_) => format!("fn u_{name}(i: u32) -> vec4<f32> {{ return fx.more[{}u + i]; }}\n", s - 16),
            };
            out.push_str(&line);
        }
        out
    }
}

/// A struct of a shader's numbers (made with [`fx_uniforms!`]).
pub trait Uniforms {
    fn layout() -> &'static Layout;
    fn write(&self, out: &mut [Vec4; SLOTS]);

    /// Gives a shape these numbers.
    fn set(&self, shape: &mut FxShape) {
        let mut all = [Vec4::ZERO; SLOTS];
        self.write(&mut all);
        let used = Self::layout().slots;
        let head = used.min(16);
        shape.params[..head].copy_from_slice(&all[..head]);
        if used > 16 {
            shape.more[..used - 16].copy_from_slice(&all[16..used]);
        }
    }
}

/// A shape drawn with `source` (the WESL file's text, from `include_str!`) and `U`'s accessors.
/// `name` is the shader's path inside the pack, as `materials/feather.wesl`: other pack shaders
/// can't import it, and two shapes with the same name and numbers share one pipeline. Its
/// `@vertex` entry point is used when `vertex` is true (else Bevy's mesh vertex shader).
pub fn shape_desc<U: Uniforms>(label: impl Into<String>, mesh: bevy::mesh::Mesh, name: &str, source: &str, blend: FxBlend, vertex: bool) -> ShapeDesc {
    let path = format!("embedded://z3d_pack_spellbook/{name}");
    let mut desc = ShapeDesc::new(label, mesh, path.clone(), blend);
    desc.code = Some(format!("{source}\n{}", U::layout().wesl()));
    if vertex {
        desc.vertex = Some(path);
    }
    desc
}

/// Declares a struct of a shader's numbers: see the module's notes.
#[macro_export]
macro_rules! fx_uniforms {
    ($(#[$m:meta])* $v:vis struct $name:ident { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug)]
        $v struct $name {
            $($(#[$fm])* pub $f: $t,)*
        }

        impl Default for $name {
            fn default() -> Self {
                $name { $($f: <$t as $crate::uniforms::Field>::zero(),)* }
            }
        }

        impl $crate::uniforms::Uniforms for $name {
            fn layout() -> &'static $crate::uniforms::Layout {
                static LAYOUT: std::sync::OnceLock<$crate::uniforms::Layout> = std::sync::OnceLock::new();
                LAYOUT.get_or_init(|| $crate::uniforms::Layout::new(&[$((stringify!($f), <$t as $crate::uniforms::Field>::TY),)*]))
            }

            fn write(&self, out: &mut [bevy::math::Vec4; $crate::uniforms::SLOTS]) {
                let layout = <Self as $crate::uniforms::Uniforms>::layout();
                let mut i = 0;
                $(
                    $crate::uniforms::Field::put(&self.$f, layout.at[i], out);
                    i += 1;
                )*
                let _ = i;
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fx_uniforms! {
        struct T {
            a: f32,
            b: Vec3,
            c: f32,
            d: Vec2,
            e: Vec2,
            f: [Vec4; 3],
            g: f32,
            h: Vec4,
        }
    }

    #[test]
    fn fields_pack_into_the_open_components_and_the_shader_reads_the_same_places() {
        let l = T::layout();
        // a opens slot 0 (y, then zw); b takes slot 1 and leaves its w; c fills slot 0's y; d takes
        // slot 0's zw; e opens slot 2; f takes 3..6; g fills slot 1's w; h takes slot 6.
        assert_eq!(l.at, vec![(0, 0), (1, 0), (0, 1), (0, 2), (2, 0), (3, 0), (1, 3), (6, 0)]);
        assert_eq!(l.slots, 7);
        let mut out = [Vec4::ZERO; SLOTS];
        T { a: 1.0, b: Vec3::new(2.0, 3.0, 4.0), c: 5.0, d: Vec2::new(6.0, 7.0), e: Vec2::new(8.0, 9.0), f: [Vec4::splat(10.0); 3], g: 11.0, h: Vec4::splat(12.0) }.write(&mut out);
        assert_eq!(out[0], Vec4::new(1.0, 5.0, 6.0, 7.0));
        assert_eq!(out[1], Vec4::new(2.0, 3.0, 4.0, 11.0));
        assert_eq!(out[2], Vec4::new(8.0, 9.0, 0.0, 0.0));
        assert_eq!(out[5], Vec4::splat(10.0));
        assert_eq!(out[6], Vec4::splat(12.0));
        let w = l.wesl();
        assert!(w.contains("fn u_c() -> f32 { return fx.params[0].y; }"), "{w}");
        assert!(w.contains("fn u_d() -> vec2<f32> { return fx.params[0].zw; }"), "{w}");
        assert!(w.contains("fn u_f(i: u32) -> vec4<f32> { return fx.params[3u + i]; }"), "{w}");
    }

    #[test]
    fn an_array_stays_on_one_side_of_the_boundary() {
        let l = Layout::new(&[("a", Ty::Array(14)), ("b", Ty::Array(4)), ("c", Ty::F32)]);
        assert_eq!(l.at, vec![(0, 0), (16, 0), (20, 0)]);
        assert!(l.wesl().contains("fn u_b(i: u32) -> vec4<f32> { return fx.more[0u + i]; }"));
    }
}
