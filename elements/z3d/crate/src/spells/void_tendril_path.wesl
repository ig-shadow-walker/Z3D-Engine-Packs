// Void's tendrils (after Ultra Elements' TENDRIL_PATH): dark arms leaving the horizon, waving and
// twisting. p0: base, seed. p1: direction, length. p2: width, amplitude, twist, extension.
// p3: wave speed, wave number, -, darkness.

import z3d_engine::vfx::fx::{basis_from, time};
import z3d_engine::vfx::ribbon::{RibbonVertex, RibbonOut, place, path_step};

fn path(t: f32, v: RibbonVertex) -> vec4<f32> {
    let dir = normalize(v.p1.xyz);
    let b = basis_from(dir);
    let s = t * v.p2.w;
    let l = v.p1.w;
    let seed = v.p0.w;
    let ph = time() * v.p3.x - s * v.p3.y + seed * 6.2832;
    var wv = vec2<f32>(sin(ph), 0.8 * cos(ph * 0.71 + seed * 3.0)) + 0.35 * vec2<f32>(sin(ph * 2.3 + 1.7), sin(ph * 1.9 + seed));
    let tw = v.p2.z * s + seed;
    let c = cos(tw);
    let sn = sin(tw);
    // GLSL's mat2(c, -sn, sn, c) * wv, column-major.
    wv = vec2<f32>(c * wv.x + sn * wv.y, -sn * wv.x + c * wv.y);
    let width = v.p2.x * pow(max(1.0 - t, 0.0), 0.75) * smoothstep(0.0, 0.06, t + 0.01) * step(0.02, v.p2.w);
    let p = v.p0.xyz + dir * (s * l) + (b[0] * wv.x + b[1] * wv.y) * (v.p2.y * s * s * l);
    return vec4<f32>(p, width);
}

@vertex
fn vertex(v: RibbonVertex) -> RibbonOut {
    let t = v.uv.x;
    let h = path_step();
    let c = path(t, v);
    return place(v, c.xyz, path(min(t + h, 1.0), v).xyz - path(max(t - h, 0.0), v).xyz, c.w);
}
