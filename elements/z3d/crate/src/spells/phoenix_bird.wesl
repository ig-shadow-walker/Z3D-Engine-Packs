// Phoenix's bird ribbons: the path (see phoenix_common.wesl). Each ribbon's p0 = (mode, slot,
// side, -): mode 0 body, 1 wing leading edge, 2 wing feather, 3 tail, 4 crest; p1 = (span s |
// lateral, length, width, splay angle | phase); p2 = (seed, heat, temperature K, -).

import z3d_engine::vfx::fx::{param, time};
import z3d_engine::vfx::ribbon::{RibbonVertex, RibbonOut, place, path_step};
import z3d_pack_elements::spells::phoenix_common::{arm_flat, fold_w, flap_w, sstep, gauss};

fn path(t: f32, v: RibbonVertex) -> vec4<f32> {
    let mode = i32(v.p0.x + 0.5);
    let b = u32(v.p0.y + 0.5);
    let a = param(1u + 5u * b);
    let f = param(2u + 5u * b);
    let uu = param(3u + 5u * b);
    let w = param(4u + 5u * b);
    let tb = param(5u + 5u * b);
    let k = w.x;
    let beta = (1.0 - k) * 1.3 + w.y * 0.6;
    // the body rises on the downstroke
    let bob = 0.035 * sin(f.w + 1.7);
    var q = vec3<f32>(0.0);
    var width = 0.0;
    let p1 = v.p1;
    if (mode == 0) {
        q = vec3<f32>(0.0, 0.2 * sstep(0.5, 0.82, t) - 0.06 * sstep(0.84, 1.0, t) - 0.04 * gauss(t, 0.35, 0.2) + bob * sstep(0.4, 1.0, t), -0.5 + 1.34 * t);
        width = (0.09 * (1.0 - t) + 0.26 * gauss(t, 0.36, 0.17) + 0.19 * gauss(t, 0.8, 0.075)) * (1.0 - sstep(0.86, 1.0, t));
    } else if (mode <= 2) {
        var fl = vec3<f32>(0.0);
        var lag = 0.0;
        if (mode == 1) {
            fl = arm_flat(t, k);
            width = p1.z * (1.0 - 0.6 * t);
        } else {
            let len = p1.y * mix(0.55, 1.0, k);
            let an = p1.w * mix(0.15, 1.0, k) + 0.18 * t;
            fl = arm_flat(p1.x, k) + vec3<f32>(0.0, -0.01, -0.02) + vec3<f32>(sin(an), -0.05 * t, -cos(an)) * (len * t);
            lag = len * t;
            width = p1.z * sstep(0.0, 0.2, t) * (1.0 - 0.75 * t * t);
        }
        q = flap_w(fold_w(fl, beta), lag, f.w, uu.w, w.z);
        q.y += bob * 0.3;
        q.x *= v.p0.z;
    } else if (mode == 3) {
        let len = p1.y;
        let ph = p1.w + time() * 5.0;
        q = vec3<f32>(p1.x * t * 1.3, -0.05 * t, -0.45 - len * t);
        q.x += sin(4.5 * t - ph) * 0.16 * t * t * (1.0 + abs(p1.x) * 4.0);
        q.y += cos(3.5 * t - ph * 0.8) * 0.12 * t * t;
        q = vec3<f32>(q.xy + tb.xy * (t * t * len), q.z);
        width = p1.z * (0.45 * (1.0 - t) + 1.25 * gauss(t, 0.8, 0.12)) * (1.0 - sstep(0.92, 1.0, t));
    } else {
        let ph = p1.w + time() * 9.0;
        q = vec3<f32>(0.0, 0.21 + bob, 0.56) + vec3<f32>(p1.x * t, 0.07 * t + 0.14 * t * t + 0.035 * sin(t * 6.0 - ph) * t, -p1.y * t);
        width = p1.z * pow(max(1.0 - t, 0.0), 0.8) * sstep(0.0, 0.12, t);
    }
    width *= param(0u).y * a.w;
    let fw = f.xyz;
    let uw = uu.xyz;
    let rw = cross(uw, fw);
    return vec4<f32>(a.xyz + (rw * q.x + uw * q.y + fw * q.z) * a.w, width);
}

@vertex
fn vertex(v: RibbonVertex) -> RibbonOut {
    let t = v.uv.x;
    let h = path_step();
    let c = path(t, v);
    return place(v, c.xyz, path(min(t + h, 1.0), v).xyz - path(max(t - h, 0.0), v).xyz, c.w);
}
