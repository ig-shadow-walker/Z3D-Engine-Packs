// Dust Devils' dust sheets: helices peeling off each column (after Ultra Elements' dust-devils.js
// PATH_GLSL). p0 (foot x, distortion, foot z, seed), p1 (height, foot radius, top radius, turns),
// p2 (angle, lean x, lean z, width), p3 (bend x, bend z, reveal, alpha). The axis snakes: lean (the
// top lags the walk) plus a bend in the middle. The foot sits 2 cm off the floor.

import z3d_engine::vfx::fx::time;
import z3d_engine::vfx::ribbon::{RibbonVertex, RibbonOut, place, path_step};

fn path(t: f32, v: RibbonVertex) -> vec4<f32> {
    let rr = mix(v.p1.y, v.p1.z, pow(t, 1.35)) * (1.0 + 0.11 * sin(t * 8.0 + v.p0.w * 6.2831853 - time() * 3.3));
    let column = v.p1.w == 0.0;
    let th = v.p2.x + t * v.p1.w * 6.2831853;
    let r = select(rr, 0.0, column);
    let w = select(v.p2.w * mix(0.4, 1.3, t), 2.0 * rr, column);
    let axis = vec3<f32>(v.p2.y, 0.0, v.p2.z) * (t * t) + vec3<f32>(v.p3.x, 0.0, v.p3.y) * sin(3.14159265 * t);
    let foot = vec3<f32>(v.p0.x, 0.02, v.p0.z);
    return vec4<f32>(foot + axis + vec3<f32>(cos(th) * r, t * v.p1.x, sin(th) * r), w);
}

@vertex
fn vertex(v: RibbonVertex) -> RibbonOut {
    let t = v.uv.x;
    let h = path_step();
    let c = path(t, v);
    return place(v, c.xyz, path(min(t + h, 1.0), v).xyz - path(max(t - h, 0.0), v).xyz, c.w);
}
