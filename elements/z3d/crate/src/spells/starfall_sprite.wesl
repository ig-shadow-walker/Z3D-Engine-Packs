// Starfall's sprites (after Ultra Elements' starfall.js SPRITE_VERT/FRAG and SKY_VERT/FRAG). Added
// light, one quad per sprite. params[0].x picks the set: 0 the falling stars' heads (4-point
// diffraction spikes) and the impact flares, never under 6 px; 1 the twinkling stars inside the
// canopy, never under 3 px.
//
// Per vertex: position.xy the quad corner (-1..1); a = centre, size m (0 = dead); b = rgb times
// intensity, type ([0, 1) falling star (spin phase), [1, 2] flare (1 + age)).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, emit};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) col: vec3<f32>,
    @location(2) t: f32,
}

fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.q = vec2<f32>(0.0);
    o.col = vec3<f32>(0.0);
    o.t = 0.0;
    if (v.a.w <= 0.0) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }
    let sky = fx.params[0].x > 0.5;
    var vp = view.view_from_world * vec4<f32>(v.a.xyz, 1.0);
    let view_z = max(-vp.z, 0.05);
    let px_w = 2.0 * view_z / (view.clip_from_view[1][1] * view.viewport.w);
    var min_px = 6.0;
    if (sky) {
        min_px = 3.0;
    }
    let s = max(v.a.w, min_px * px_w);
    let aa = v.a.w / s;
    var rot = 0.0;
    if (!sky && v.b.w < 1.0) {
        rot = (v.b.w - 0.5) * 0.5;
    }
    let cs = vec2<f32>(cos(rot), sin(rot));
    o.q = mat2x2<f32>(cs.x, cs.y, -cs.y, cs.x) * v.position.xy;
    vp = vec4<f32>(vp.xy + v.position.xy * s, vp.z, vp.w);
    o.clip = view.clip_from_view * vp;
    if (sky) {
        o.col = v.b.rgb * aa * aa;
        o.t = -1.0;
    } else {
        o.col = v.b.rgb * aa * aa * sstep(0.2, 0.8, view_z);
        o.t = v.b.w;
    }
    return o;
}

// a thin cross whose energy falls off along each arm (diffraction spikes)
fn spikes(q: vec2<f32>, w: f32, p: f32) -> f32 {
    let a = abs(q);
    return exp(-a.y * w) * pow(max(1.0 - a.x, 0.0), p) + exp(-a.x * w) * pow(max(1.0 - a.y, 0.0), p);
}

@fragment
fn fragment(i: Out) -> @location(0) vec4<f32> {
    let r2 = dot(i.q, i.q);
    if (r2 >= 1.0) {
        discard;
    }
    var col: vec3<f32>;
    if (i.t < 0.0) {
        // a canopy star: a soft point with faint spikes
        let a = abs(i.q);
        let sp = exp(-a.y * 16.0) * pow(max(1.0 - a.x, 0.0), 3.0) + exp(-a.x * 16.0) * pow(max(1.0 - a.y, 0.0), 3.0);
        let e = 1.0 - r2;
        col = i.col * (exp(-r2 * 30.0) * 1.5 + sp * 0.4) * e * e;
        return vec4<f32>(emit(col), 1.0);
    }
    let white = vec3<f32>(max(i.col.r, max(i.col.g, i.col.b)));
    let dq = mat2x2<f32>(0.7071, 0.7071, -0.7071, 0.7071) * i.q;
    if (i.t < 1.0) {
        // falling star: white-hot core, halo, long spikes and short diagonals
        let core = exp(-r2 * 900.0);
        let inner = exp(-r2 * 110.0);
        let halo = exp(-r2 * 16.0) * 0.3 + exp(-sqrt(r2) * 7.0) * 0.1;
        let sp = spikes(i.q, 150.0, 3.0) + 0.4 * spikes(dq * 1.9, 170.0, 4.0);
        col = white * (core * 3.0 + inner * 0.7) + i.col * (inner + halo + sp * 0.7);
    } else {
        // impact flare (age x): a blinding core that collapses, an expanding ring, spikes that shrink
        let x = clamp(i.t - 1.0, 0.0, 1.0);
        let f = 1.0 - x;
        let r = sqrt(r2);
        let y = (r - 0.06 - 0.8 * x) / (0.02 + 0.07 * x);
        let ring = exp(-y * y) * f * f;
        let fl = exp(-r2 * (40.0 + 260.0 * x)) * f * f * f;
        let l = 0.3 + 0.7 * f;
        let sp = (spikes(i.q / l, 130.0, 2.5) + 0.45 * spikes(dq * 1.6 / l, 150.0, 3.5)) * f * f;
        col = white * fl * 2.5 + i.col * (ring * 1.3 + fl * 2.0 + sp * 0.9 + exp(-r2 * 6.0) * 0.12 * f);
    }
    let edge = 1.0 - r2;
    col *= edge * edge;
    return vec4<f32>(emit(col), 1.0);
}
