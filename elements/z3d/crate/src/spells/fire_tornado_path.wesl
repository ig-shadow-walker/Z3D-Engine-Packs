// Fire Tornado's helix flame ribbons, their path (the original's PATH_GLSL). p0: the foot (xyz);
// p1: height, foot radius, top radius, turns; p2: angle, lean x, lean z, width; p3: seed, reveal,
// distortion (m), heat.
import z3d_engine::vfx::fx::time;
import z3d_engine::vfx::ribbon::{RibbonVertex, RibbonOut, place, path_step};

fn ft_ss(e0: f32, e1: f32, x: f32) -> f32 {
    let k = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return k * k * (3.0 - 2.0 * k);
}

fn path(t: f32, v: RibbonVertex) -> vec4<f32> {
    let r = mix(v.p1.y, v.p1.z, pow(t, 1.5)) * (1.0 + 0.1 * sin(t * 7.0 + v.p3.x * 6.2831853 + time() * 3.1));
    let th = v.p2.x + t * v.p1.w * 6.2831853;
    let width = v.p2.w * mix(0.55, 1.5, t) * ft_ss(0.0, 0.05, t);
    let p = v.p0.xyz + vec3<f32>(v.p2.y, 0.0, v.p2.z) * (t * t) + vec3<f32>(cos(th) * r, t * v.p1.x, sin(th) * r);
    return vec4<f32>(p, width);
}

@vertex
fn vertex(v: RibbonVertex) -> RibbonOut {
    let t = v.uv.x;
    let h = path_step();
    let c = path(t, v);
    return place(v, c.xyz, path(min(t + h, 1.0), v).xyz - path(max(t - h, 0.0), v).xyz, c.w);
}
