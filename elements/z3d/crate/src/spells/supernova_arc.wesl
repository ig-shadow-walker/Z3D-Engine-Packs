// Supernova's arcs, after Ultra Elements' ARC_PATH and ARC_SHADE (analytic ribbons): the
// condensation ring (a tilted circle of lit mist, clumped round its length, with a shock-heated
// glow only in its first instant) and the pulsar's beams (soft searchlight shafts through the
// smoke). This file: the path and the added light; supernova_arc_media.wesl: the ring's mist.
//
// ring: p0 centre, radius; p1 in-plane axis e1, width; p2 in-plane axis e2, wobble; p3 seed, 1,
// opacity, hot glow. beam: p0 start, width; p1 end, width; p3 seed, 0.

import z3d_engine::vfx::fx::{time, emit, noise3};
import z3d_engine::vfx::ribbon::{RibbonVertex, RibbonOut, place, path_step};

fn path(t: f32, v: RibbonVertex) -> vec4<f32> {
    if (v.p3.y > 0.5) {
        let a = t * 6.2831853;
        let wob = 1.0 + v.p2.w * (0.6 * sin(a * 3.0 + v.p3.x * 6.2831) + 0.4 * sin(a * 7.0 + v.p3.x * 11.0));
        return vec4<f32>(v.p0.xyz + (v.p1.xyz * cos(a) + v.p2.xyz * sin(a)) * (v.p0.w * wob), v.p1.w);
    }
    return vec4<f32>(mix(v.p0.xyz, v.p1.xyz, t), mix(v.p0.w, v.p1.w, t));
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
    if (r.p3.y > 0.5) {
        let a = r.uv.x * 6.2831853;
        let d = vec3<f32>(cos(a), sin(a), r.p3.x);
        let n = noise3(d * 1.1 + vec3<f32>(0.0, y * 0.12, time() * 0.05));
        let n2 = noise3(d * 3.1 + vec3<f32>(0.5, y * 0.3, 0.2));
        let clump = smoothstep(0.25, 0.75, 0.75 * n + 0.45 * n2);
        return vec4<f32>(emit(r.color * (r.p3.w * exp(-y * y * 5.0) * (0.3 + clump)) * r.aa), 0.0);
    }
    // a searchlight through smoke: soft, brightest near the star, grainy with the smoke it lights
    let t = r.uv.x;
    let along = smoothstep(0.0, 0.03, t) * pow(1.0 - t, 1.6);
    let smoke = 0.45 + 0.9 * noise3(vec3<f32>(t * 2.4 - time() * 0.2, y * 0.15, r.p3.x));
    let c = r.color;
    let grey = vec3<f32>(max(c.r, max(c.g, c.b)));
    let col = (mix(c, grey, 0.5) * exp(-y * y * 9.0) * (0.3 + 0.7 * exp(-t * 6.0)) + c * exp(-y * y * 1.8) * 0.35 * smoke) * along;
    return vec4<f32>(emit(col * r.aa), 0.0);
}
