// Wind's ribbons, one path for all (after Ultra Elements' wind.js PATH_GLSL). p0.w picks the shape:
//  0 helix up the funnel: p0 foot, p1 (height, foot radius, top radius, turns),
//    p2 (angle, lean x, lean z, width), p3 (seed, reveal, distortion m, body)
//  1 crescent (the blade): p0 its middle (leading point), p1 (forward, radius), p2 (transverse, width),
//    p3 (seed, half arc, distortion m, body)
//  2 swirl into the focus: p0 centre, p1 (outer r, inner r, turns, rise), p2 (angle, -, -, width),
//    p3 (seed, reveal, distortion m, body)

import z3d_engine::vfx::fx::time;
import z3d_engine::vfx::ribbon::{RibbonVertex, RibbonOut, place, path_step};

fn path(t: f32, v: RibbonVertex) -> vec4<f32> {
    let mode = i32(v.p0.w + 0.5);
    if (mode == 1) {
        // the middle leads and the tips trail; width tapers to points
        let a = v.p3.y;
        let th = (t * 2.0 - 1.0) * a;
        let w = v.p2.w * pow(max(cos(th / a * 1.5707963), 1e-6), 0.7);
        return vec4<f32>(v.p0.xyz + v.p1.xyz * (v.p1.w * (cos(th) - 1.0)) + v.p2.xyz * (v.p1.w * sin(th)), w);
    }
    if (mode == 2) {
        let th = v.p2.x - t * v.p1.z * 6.2831853;
        let r = mix(v.p1.x, v.p1.y, t);
        return vec4<f32>(v.p0.xyz + vec3<f32>(cos(th) * r, (t - 0.5) * v.p1.w, sin(th) * r), v.p2.w * (1.0 - 0.6 * t));
    }
    let r = mix(v.p1.y, v.p1.z, pow(t, 1.6)) * (1.0 + 0.07 * sin(t * 6.0 + v.p3.x * 6.2831853 + time() * 2.3));
    let th = v.p2.x + t * v.p1.w * 6.2831853;
    return vec4<f32>(v.p0.xyz + vec3<f32>(v.p2.y, 0.0, v.p2.z) * (t * t) + vec3<f32>(cos(th) * r, t * v.p1.x, sin(th) * r), v.p2.w * mix(0.6, 1.6, t));
}

@vertex
fn vertex(v: RibbonVertex) -> RibbonOut {
    let t = v.uv.x;
    let h = path_step();
    let c = path(t, v);
    return place(v, c.xyz, path(min(t + h, 1.0), v).xyz - path(max(t - h, 0.0), v).xyz, c.w);
}
