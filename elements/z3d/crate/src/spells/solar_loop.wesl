// Solar Flare's plasma loops, after Ultra Elements' LOOP_PATH and LOOP_SHADE: analytic ribbons,
// ONE fine strand each; a loop is a bundle of them. Each strand sits at its own place in the flux
// tube's cross-section and twists along the loop; its brightness is patchy along its length,
// plasma knots drain from the apex down both legs, and as it cools (heat 1 -> 0) the light
// gathers in the legs. Added light.
//
// p0: foot A, strand width (m); p1: foot B, apex height above the chord (m); p2: apex direction
// (unit), flux-tube radius (m); p3: strand seed 0..1 (its place in the tube), twist (turns along
// the loop), top bulge, heat 0..1.

import z3d_engine::vfx::fx::{time, emit, noise3v, PI};
import z3d_engine::vfx::ribbon::{RibbonVertex, RibbonOut, place, path_step};

fn path(t: f32, v: RibbonVertex) -> vec4<f32> {
    let a = v.p0.xyz;
    let ch = v.p1.xyz - a;
    let u = v.p2.xyz;
    let s = sin(PI * t);
    let lift = pow(max(s, 0.0), 0.6);
    var p = a + ch * (t + v.p3.z * (t - 0.5) * lift) + u * (v.p1.w * lift);
    let side = normalize(cross(ch, u) + vec3<f32>(1e-6));
    // this strand's place in the tube, braided round the axis along the loop and writhing slowly;
    // the tube pinches at the feet
    let ph = fract(sin(v.p3.x * 91.7) * 4375.85) * 6.2832 + t * v.p3.y * 6.2832 + time() * 0.25;
    p += (side * cos(ph) + u * sin(ph)) * (v.p2.w * v.p3.x * (0.25 + 0.75 * s));
    return vec4<f32>(p, v.p0.w * (0.55 + 0.45 * s));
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
    let tm = time();
    let y = r.uv.y;
    let s = abs(2.0 * r.uv.x - 1.0);   // 0 at the apex .. 1 at the feet
    let sd = r.p3.x * 13.0;
    let heat = r.p3.w;
    let core = exp(-y * y * 4.0);
    // fine structure: patchy brightness along the strand at two scales, slowly evolving
    let patchy = smoothstep(0.38, 0.8, noise3v(vec3<f32>(r.uv.x * 2.3 + sd, sd * 0.37, tm * 0.04)).r)
        * (0.35 + 0.65 * smoothstep(0.3, 0.7, noise3v(vec3<f32>(r.uv.x * 7.1 + sd * 1.7, sd * 0.53 + 0.4, tm * 0.07)).r));
    // plasma knots sliding from the apex down both legs
    let k = smoothstep(0.55, 0.85, noise3v(vec3<f32>(s * 2.0 - tm * 0.45, sd * 0.71, 0.5 + sd * 0.11)).r);
    let feet = exp(-(1.0 - s) * 10.0);
    let top = exp(-s * s * 14.0);
    let body = (0.06 + 0.94 * patchy) * mix(0.25 + 0.75 * s * s, 1.0, heat);
    let c = r.color * core * (0.7 * body + (0.3 + 0.7 * heat) * top + 1.1 * feet + 1.6 * k * (1.0 - 0.5 * heat));
    return vec4<f32>(emit(c * r.aa), 0.0);
}
