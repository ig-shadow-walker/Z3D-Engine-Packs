// Phoenix's burning feathers: stateless ribbons, ballistic with drag, settling at a terminal speed
// with a flutter, tumbling about a random axis. p0 = (origin xyz, birth time), p1 = (initial
// velocity xyz, life), p2 = (terminal fall m/s, tumble rad, temperature K, drag 1/s), p3 = (length
// m, width m, seed, heat 0..1). param(0).y is the layer's width factor.

import z3d_engine::vfx::fx::{param, time, hash31};
import z3d_engine::vfx::ribbon::{RibbonVertex, RibbonOut, place, path_step};
import z3d_pack_elements::spells::phoenix_common::sstep;

fn rot_axis(v: vec3<f32>, k: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return v * c + cross(k, v) * s + k * dot(k, v) * (1.0 - c);
}

fn path(t: f32, v: RibbonVertex) -> vec4<f32> {
    let age = (time() - v.p0.w + 3600.0) % 3600.0;
    let kd = v.p2.w;
    let e = (1.0 - exp(-kd * age)) / kd;
    let s = v.p3.z;
    var c = v.p0.xyz + v.p1.xyz * e;
    c.y -= v.p2.x * (age - e);
    let fl = 1.0 - exp(-age * 1.5);
    c.x += sin(age * 3.1 + s * 7.0) * 0.25 * fl;
    c.z += cos(age * 2.7 + s * 5.0) * 0.25 * fl;
    c.y = max(c.y, 0.06);
    let sp = normalize(hash31(s * 17.0 + 3.1) - 0.5 + 1e-3);
    let ax = rot_axis(normalize(v.p1.xyz + vec3<f32>(0.0, 1e-3, 0.0)), sp, v.p2.y * e + 0.7 * sin(age * 2.3 + s * 3.0) * fl);
    let bend = normalize(cross(ax, sp) + 1e-4);
    let len = v.p3.x;
    let width = v.p3.y * sstep(0.0, 0.25, t) * (1.0 - t * t * t) * param(0u).y;
    return vec4<f32>(c + ax * ((t - 0.55) * len) + bend * ((t - 0.5) * (t - 0.5) * len * 0.35), width);
}

@vertex
fn vertex(v: RibbonVertex) -> RibbonOut {
    let t = v.uv.x;
    let h = path_step();
    let c = path(t, v);
    return place(v, c.xyz, path(min(t + h, 1.0), v).xyz - path(max(t - h, 0.0), v).xyz, c.w);
}
