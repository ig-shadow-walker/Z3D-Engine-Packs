// Aurora Veil's curtains (after Ultra Elements' CURTAIN_VERT/CURTAIN_FRAG). One strip per curtain:
// the vertex stage folds a vertical sheet with three travelling waves (the top lags a little, like
// drapery); the fragment stage builds vertical rays from drifting noise, a razor lower border with
// a thin fringe, a body fading upward into the top colour, folds seen edge-on blazing, and a thin
// dusk-blue veil dimming the sky round them. Premultiplied.
// param(0): centre xyz, length m; param(1): axis xz, lower border y, height m
// param(2): seed, fold amplitude m, fold clock, ray clock; param(3): energy, reveal, fringe, rays
// param(4): body colour; param(5): top colour; param(6): fringe colour; param(7): scale, veil

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{param, time, emit, hash11};
import z3d_engine::vfx::scene::soft_fade;

struct CurtainOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) s: f32,
    @location(4) view_z: f32,
}

fn fold(s: f32, tau: f32, ph: f32) -> vec2<f32> {
    let k0 = 0.17;
    let k1 = 0.43;
    let k2 = 1.05;
    let x0 = k0 * s + tau * 0.31 + ph;
    let x1 = k1 * s - tau * 0.83 + ph * 2.3;
    let x2 = k2 * s + tau * 1.7 + ph * 4.1;
    let d = 1.6 * k0 * cos(x0) + 1.25 * k1 * cos(x1) + 0.45 * k2 * cos(x2);
    return vec2<f32>(1.6 * sin(x0) + 1.25 * sin(x1) + 0.45 * sin(x2), d);
}

@vertex
fn vertex(@location(0) position: vec3<f32>) -> CurtainOut {
    var out: CurtainOut;
    let p0 = param(0u);
    let p1 = param(1u);
    let p2 = param(2u);
    let p3 = param(3u);
    out.uv = position.xy;
    out.world = vec3<f32>(0.0);
    out.normal = vec3<f32>(0.0, 0.0, 1.0);
    out.s = 0.0;
    out.view_z = 1.0;
    if (p3.x <= 0.0 || p3.y <= 0.0) {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let u = position.x;
    let v = position.y;
    let L = p0.w;
    let s = (u - 0.5) * L;
    let ax = vec3<f32>(p1.x, 0.0, p1.y);
    let pp = vec3<f32>(-p1.y, 0.0, p1.x);
    let A = p2.y * (1.0 + 0.3 * v);
    let fd = fold(s, p2.z - v * 0.8, p2.x) * A;
    let b = 0.24 * L * (u - 0.5) * (u - 0.5);
    let db = 0.48 * (u - 0.5);
    var w = p0.xyz + ax * s + pp * (fd.x + b);
    w.y = p1.z + (0.22 * sin(s * 0.9 - p2.z * 1.7 + p2.x) + 0.1 * sin(s * 2.7 + p2.z * 3.1)) * (1.0 - v) + v * p1.w;
    out.normal = normalize(pp - ax * (fd.y + db));
    out.world = w;
    out.s = s;
    let vp = view.view_from_world * vec4<f32>(w, 1.0);
    out.view_z = -vp.z;
    out.clip = view.clip_from_world * vec4<f32>(w, 1.0);
    return out;
}

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn vnoise(x: f32) -> f32 {
    let i = floor(x);
    var f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(hash11(i), hash11(i + 1.0), f);
}

@fragment
fn fragment(c: CurtainOut) -> @location(0) vec4<f32> {
    let p2 = param(2u);
    let p3 = param(3u);
    let body_c = param(4u).rgb;
    let top_c = param(5u).rgb;
    let fringe_c = param(6u).rgb;
    let scale = param(7u).x;
    let veil = param(7u).y;
    let u = c.uv.x;
    let v = c.uv.y;
    let E = p3.x;
    let reveal = p3.y;
    let fringe = p3.z;
    let rays = p3.w;
    let drift = p2.w;
    let du = abs(u - 0.5) * 2.0;
    let ends = ss(1.0, 0.6, du) * ss(reveal * 1.2, reveal * 1.2 - 0.3, du);
    if (ends <= 0.0) {
        discard;
    }
    let x = c.s + p2.x * 17.0;
    var r = vnoise(x * 1.7 + drift) * 0.5 + vnoise(x * 4.3 - drift * 1.7 + 7.0) * 0.33 + vnoise(x * 11.0 + drift * 2.9 + 3.0) * 0.17;
    r = ss(0.18, 0.82, r) * (0.82 + 0.36 * vnoise(x * 27.0 + drift * 4.0));
    let sharp = 1.5 + 2.0 * rays;
    let ray = mix(0.8, pow(max(r, 0.0), sharp) * (0.6 + sharp), min(rays, 1.0));
    let top = 0.4 + 0.6 * vnoise(x * 0.8 + drift * 0.4 + 11.0);
    let border = ss(0.0, 0.025, v);
    let body = exp(-v * 1.5 / top) * (0.45 + 0.55 * exp(-v * 5.0));
    let upper = ss(0.4, 0.75, v) * ss(top + 0.3, top - 0.1, v);
    let fray = 0.55 + 0.45 * vnoise(x * 6.0 + v * 9.0 - drift * 3.0);
    var col = body_c * body * (0.2 + 0.8 * ray) + top_c * upper * (0.15 + 0.85 * ray) * fray * 0.07;
    col = col * border + fringe_c * exp(-v * v * 1800.0) * fringe * (0.5 + ray) * 0.6;
    let cell = floor(x * 0.55);
    let puls = 0.78 + 0.22 * sin(time() * (1.2 + 2.2 * hash11(cell)) + hash11(cell + 5.0) * 6.283);
    let nv = abs(dot(c.normal, normalize(view.world_position - c.world)));
    let edge = clamp(0.32 / sqrt(nv * nv + 0.03), 0.35, 1.8);
    let soft = soft_fade(c.clip, c.view_z, 0.6);
    let e = col * (E * ends * puls * edge * scale) * soft;
    let a = clamp(veil * min(E, 1.0) * ends * ss(-0.15, 0.06, v) * ss(0.95, 0.3, v) * soft * (0.3 + 0.7 * min(body * (0.4 + ray), 1.0)), 0.0, 0.999);
    return vec4<f32>(emit(vec3<f32>(0.006, 0.01, 0.03) * a + e), a);
}
