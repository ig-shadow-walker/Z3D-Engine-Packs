// A star's chromosphere and corona (Solar Flare, Supernova), after Ultra Elements'
// solar-flare.glsl.js: a ragged rim of spicules, the inner and outer corona from each view ray's
// impact parameter, streamers from noise over direction, and a pulse ring running outwards.
// Added light. Same params as star_core.wesl.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{param, time, emit, noise3};
import z3d_engine::vfx::scene::{view_z, soft_fade};

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.world = vec3<f32>(0.0);
    let a = param(0u);
    let r = a.w * param(2u).y;
    let c = a.xyz;
    let to_c = c - view.world_position;
    let d = length(to_c);
    if (a.w <= 0.0 || d < r * 1.05) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }
    let f = to_c / d;
    var up = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(f.y) >= 0.99) {
        up = vec3<f32>(1.0, 0.0, 0.0);
    }
    let side = normalize(cross(f, up));
    let u = cross(side, f);
    let p = c + (side * v.position.x + u * v.position.y) * (r / sqrt(1.0 - (r / d) * (r / d)));
    o.world = p;
    o.clip = view.clip_from_world * vec4<f32>(p, 1.0);
    return o;
}

// smoothstep that also takes falling edges (WGSL leaves them undefined; the original relies on them)
fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let sa = param(0u);
    let sb = param(1u);
    let sc = param(2u);
    let sd = param(3u);
    let c = sa.xyz;
    let r = sa.w;
    let e = sc.y;
    let cam = view.world_position;
    let rd = normalize(in.world - cam);
    let qp = cam + rd * dot(c - cam, rd);
    let dv = qp - c;
    let rho = length(dv);
    let x = rho / r;
    if (x > e) {
        discard;
    }
    let dir = dv / max(rho, 1e-5);
    let t = time();
    let xo = max(x - 1.0, 0.0);
    let n1 = noise3(dir * 1.4 + sd.x);
    let n2 = noise3(dir * 3.7 + vec3<f32>(0.0, xo * 0.1 - t * 0.05, sd.x));
    let spic = noise3(dir * 11.0 + vec3<f32>(sd.x, t * 0.15, 0.0));
    // spicule forest: ragged in height and patchy round the limb, never a clean ring
    let rim = exp(-max(xo - 0.07 * smoothstep(0.25, 0.85, spic), 0.0) / 0.014) * (0.15 + 1.1 * smoothstep(0.35, 0.75, n2));
    let prof = 0.5 * rim + 0.4 * exp(-xo / 0.2) + 0.1 * exp(-xo / 0.8);
    let st = mix(1.0, 0.2 + 1.7 * n1 * n1 + 0.8 * (n2 - 0.5), sc.z * smoothstep(0.0, 0.3, xo));
    var ring = 0.0;
    if (sd.w > 0.0) {
        let k = (x - sd.w + 0.25 * (n2 - 0.5)) / (0.1 + 0.08 * sd.w);
        ring = exp(-k * k) * ss(e * 0.8, 1.2, sd.w) * (0.3 + 1.2 * n1);
    }
    let edge = ss(e, e * 0.55, x) * smoothstep(0.9, 1.0, x);
    let col = mix(param(5u).rgb * vec3<f32>(1.0, 0.8, 0.7), param(4u).rgb, 0.5 * exp(-xo / 0.06) * (1.0 - 0.5 * rim));
    let em = col * (prof * st + 0.5 * ring) * edge * sc.x * sb.w * (1.0 + 0.6 * sb.z);
    let s = soft_fade(in.clip, view_z(qp), 0.35);
    return vec4<f32>(emit(em * s), 0.0);
}
