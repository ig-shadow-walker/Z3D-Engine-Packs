// Acid's froth domes (acid.rs, after Ultra Elements' acid.js): sphere impostors half sunk in the
// liquid, swelling up, sitting as domes, then popping into a ring of spray. Motion is analytic
// (surface point + drift + wobble), mirrored on the CPU for the pops. A thin acid film: near-white
// while thick, interference colours as it drains, lit through by the pool's glow.
// Per vertex: corner (position.xy), b0 = surface point xyz + birth (s, the game's clock),
// b1 = radius, life, -, seed; b2 = drift x, z (m/s), wobble amplitude (m), wobble rad/s.
// params[0]: tint rgb (the pool's glow under it), reflection gain. [1]: hot rgb (spray), interference.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;
import z3d_engine::vfx::scene;

const POP: f32 = 0.08;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) b0: vec4<f32>,
    @location(3) b1: vec4<f32>,
    @location(4) b2: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) vc: vec3<f32>,
    @location(2) @interpolate(flat) b: vec4<f32>,
    @location(3) @interpolate(flat) surf: f32,
    @location(4) gain: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.b = vec4<f32>(0.0);
    o.vc = vec3<f32>(0.0);
    o.uv = vec2<f32>(0.0);
    o.gain = 0.0;
    o.surf = 0.0;
    let tau = fx::time() - v.b0.w;
    let life = v.b1.y;
    if (tau < 0.0 || tau > life + POP || life <= 0.0) {
        return o;
    }
    let ph = v.b1.w * 6.2832;
    let k = clamp(tau / life, 0.0, 1.0);
    var c = v.b0.xyz + vec3<f32>(v.b2.x * tau + v.b2.z * sin(v.b2.w * tau + ph), 0.0, v.b2.y * tau + v.b2.z * cos(v.b2.w * 0.83 * tau + v.b1.w * 11.0));
    let r = v.b1.x * (0.4 + 0.6 * sqrt(min(k * 3.0, 1.0)));
    c.y += r * mix(-0.9, -0.3, smoothstep(0.0, 0.3, k));
    let pop = clamp((tau - life) / POP, 0.0, 1.0);
    let cv = (view.view_from_world * vec4<f32>(c, 1.0)).xyz;
    let view_z = -cv.z;
    if (view_z < 0.25) {
        return o;
    }
    let px_w = 2.0 * view_z / (view.clip_from_view[1][1] * view.viewport.w);
    let rr = max(r, px_w);
    o.gain = (r / rr) * (r / rr) * smoothstep(0.25, 1.0, view_z);
    let ext = (1.0 + 1.3 * pop) * 1.08;
    o.clip = view.clip_from_view * vec4<f32>(cv + vec3<f32>(v.position.xy * rr * ext, 0.0), 1.0);
    o.uv = v.position.xy * ext;
    o.vc = cv;
    o.b = vec4<f32>(rr, k, pop, v.b1.w);
    o.surf = v.b0.y;
    return o;
}

const XYZ2RGB: mat3x3<f32> = mat3x3<f32>(3.2404542, -0.9692660, 0.0556434, -1.5371385, 1.8760108, -0.2040259, -0.4985314, 0.0415560, 1.0572252);

fn film_cos(opd: f32) -> vec3<f32> {
    let ph = 6.2831853e-9 * opd;
    let var_ = vec3<f32>(4.3278e9, 9.3046e9, 6.6121e9);
    var xyz = vec3<f32>(5.4856e-13, 4.4201e-13, 5.2481e-13) * sqrt(6.2831853 * var_) * cos(vec3<f32>(1.6810e6, 1.7953e6, 2.2084e6) * ph) * exp(-var_ * ph * ph);
    xyz.x += 9.7470e-14 * sqrt(6.2831853 * 4.5282e9) * cos(2.2399e6 * ph) * exp(-4.5282e9 * ph * ph);
    return XYZ2RGB * (xyz / 1.0685e-7) / vec3<f32>(1.2048, 0.9483, 0.9088);
}

fn film_reflect(nov: f32, dnm: f32) -> vec3<f32> {
    let cos_t = sqrt(max(1.0 - (1.0 - nov * nov) / 1.85, 0.0));
    let r0 = 0.023 + 0.977 * pow(max(1.0 - nov, 0.0), 5.0);
    let s = clamp(0.5 * (1.0 - film_cos(2.72 * dnm * cos_t)), vec3<f32>(0.0), vec3<f32>(1.0));
    let f = 4.0 * r0 / max((1.0 - r0) * (1.0 - r0), 1e-3);
    return f * s / (1.0 + f * s);
}

fn film(n: vec3<f32>, age: f32, seed: f32) -> f32 {
    let sw = fx::noise3(n * 0.23 + vec3<f32>(seed * 7.1, fx::time() * 0.045 + seed, seed * 3.7));
    let drain = mix(1.4, 0.5, n.y * 0.5 + 0.5);
    return mix(2400.0, 30.0, age * age * age) * drain * (0.4 + 1.2 * sw);
}

fn env_at(r: vec3<f32>) -> vec3<f32> {
    return scene::env_reflect(r, 0.3) + fx::param(0u).rgb * (1.0 - smoothstep(-0.5, 0.15, r.y));
}

@fragment
fn fragment(i: Out) -> @location(0) vec4<f32> {
    let r2 = dot(i.uv, i.uv);
    let pop = i.b.z;
    var view_z = -i.vc.z;
    if (pop > 0.0) {
        let x = (sqrt(r2) - (1.0 + 1.2 * pop)) / 0.16;
        let ring = exp(-x * x) * (1.0 - pop);
        if (ring < 0.01) {
            discard;
        }
        return vec4<f32>(fx::emit(fx::param(1u).rgb * ring * i.gain * 0.5), 0.0);
    }
    if (r2 >= 1.0) {
        discard;
    }
    let z = sqrt(1.0 - r2);
    let to_w = transpose(mat3x3<f32>(view.view_from_world[0].xyz, view.view_from_world[1].xyz, view.view_from_world[2].xyz));
    let pv = i.vc + vec3<f32>(i.uv, z) * i.b.x;
    let pw = (view.world_from_view * vec4<f32>(pv, 1.0)).xyz;
    let px = 2.0 * view_z / (view.clip_from_view[1][1] * view.viewport.w);
    let above = clamp((pw.y - i.surf) / px + 0.5, 0.0, 1.0);
    if (above <= 0.0) {
        discard;
    }
    let rd = to_w * normalize(pv);
    let nf = to_w * vec3<f32>(i.uv, z);
    let nb = to_w * vec3<f32>(i.uv, -z);
    let nov = clamp(dot(nf, -rd), 0.0, 1.0);
    var rf_ = film_reflect(nov, film(nf, i.b.y, i.b.w));
    var rb_ = film_reflect(nov, film(nb, i.b.y, i.b.w));
    let mf = dot(rf_, vec3<f32>(0.3333));
    let mb = dot(rb_, vec3<f32>(0.3333));
    let sat = fx::param(1u).w;
    rf_ = mix(vec3<f32>(mf), rf_, sat);
    rb_ = mix(vec3<f32>(mb), rb_, sat);
    let rfl = reflect(rd, nf);
    let rbl = reflect(rd, nb);
    var col = env_at(rfl) * rf_ + env_at(rbl) * rb_ * (1.0 - rf_);
    col += fx::fx.sun_color.rgb * pow(max(dot(rfl, fx::fx.sun_dir.xyz), 0.0), 600.0) * 25.0 * rf_;
    let rim = pow(1.0 - nov, 2.0);
    let edge = clamp((1.0 - sqrt(r2)) * i.b.x / px * 1.5, 0.0, 1.0) * i.gain * above;
    let gain = fx::param(0u).w;
    let a = clamp((mf + mb) * 0.5 * gain + 0.06 + 0.4 * rim, 0.0, 0.85) * edge;
    if (a < 0.002) {
        discard;
    }
    let glow = fx::param(0u).rgb * (0.2 + 1.1 * rim) * edge;
    return vec4<f32>(fx::emit(col * gain * edge + glow), a);
}
