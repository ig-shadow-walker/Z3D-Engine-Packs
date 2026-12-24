// Radiant Lance's full-res core: a straight strip (after Ultra Elements' CORE_PATH/CORE_SHADE).
// p0: source xyz, width; p1: end xyz; p2: seed, length m, source fade fraction, head m.

import z3d_engine::vfx::fx::{emit, time};
import z3d_engine::vfx::ribbon::{RibbonVertex, RibbonOut, place, path_step};

fn path(t: f32, v: RibbonVertex) -> vec4<f32> {
    return vec4<f32>(mix(v.p0.xyz, v.p1.xyz, t), v.p0.w);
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
    let s = r.uv.x * r.p2.y;
    let hot = exp(-y * y * 22.0);
    let soft = exp(-y * y * 3.5) * 0.3;
    let flow = 0.82 + 0.18 * sin(s * 2.7 - time() * 40.0 + r.p2.x) * sin(s * 1.1 - time() * 21.0 + r.p2.x * 1.7);
    let k = ss(0.0, r.p2.z, r.uv.x) * ss(r.p2.w, r.p2.w - 0.5, s);
    let c = r.color;
    let peak = max(c.r, max(c.g, c.b));
    return vec4<f32>(emit((mix(c, vec3<f32>(peak), 0.65) * hot + c * soft) * flow * k * r.aa), 1.0);
}
