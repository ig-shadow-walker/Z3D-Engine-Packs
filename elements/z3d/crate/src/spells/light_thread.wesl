// Judgment's helical threads wound round the kernel (after Ultra Elements' THREAD_PATH and
// THREAD_SHADE). p0: source xyz, width; p1: end xyz, seed; p2: helix radius, twist rad/m, -,
// head m; p3: spin rad/s, length m.

import z3d_engine::vfx::fx::{emit, time, basis_from};
import z3d_engine::vfx::ribbon::{RibbonVertex, RibbonOut, place, path_step};

fn path(t: f32, v: RibbonVertex) -> vec4<f32> {
    let ax = v.p1.xyz - v.p0.xyz;
    let dir = ax / max(v.p3.y, 1e-3);
    let B = basis_from(dir);
    let s = t * v.p3.y;
    let seed = v.p1.w;
    let ph = s * v.p2.y + seed * 6.283 + time() * v.p3.x;
    let rr = v.p2.x * (0.5 + 0.4 * sin(s * 0.41 + seed * 5.0 + time() * 2.3) + 0.1 * sin(s * 1.7 - time() * 8.0 + seed * 9.0));
    let width = v.p0.w * (0.6 + 0.4 * sin(s * 0.9 + seed * 3.0 - time() * 5.0));
    return vec4<f32>(v.p0.xyz + ax * t + (B[0] * cos(ph) + B[1] * sin(ph)) * rr, width);
}

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

@vertex
fn vertex(v: RibbonVertex) -> RibbonOut {
    let t = v.uv.x;
    let h = path_step();
    let c = path(t, v);
    return place(v, c.xyz, path(min(t + h, 1.0), v).xyz - path(max(t - h, 0.0), v).xyz, c.w);
}

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    let y = r.uv.y;
    let s = r.uv.x * r.p3.y;
    let prof = exp(-y * y * 5.0);
    let w = 0.5 + 0.5 * sin(s * 1.3 - time() * 34.0 + r.p1.w * 19.0) * sin(s * 0.37 - time() * 11.0 + r.p1.w * 7.0);
    let flow = 0.25 + 0.75 * w * w;
    let k = ss(0.5, 3.0, s) * ss(r.p2.w, r.p2.w - 0.5, s);
    return vec4<f32>(emit(r.color * prof * flow * k * r.aa), 1.0);
}
