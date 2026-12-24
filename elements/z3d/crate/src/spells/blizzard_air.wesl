// Blizzard's whiteout (after Ultra Elements' blizzard.js): an analytic medium in a cylinder round
// the storm (8 taps): a plume stretched downwind and banded by gusts carried with the wind, plus
// the drift layer, an exponential sheet on the floor torn into snaking streams. Drawn from inside
// (back faces, no depth test), premultiplied over the scene.
//
// params: 0 centre x, z, radius, clock; 1 wind x, z, advection, envelope; 2 air density, drift
// density, scale height, gust; 3 -, top, plume stretch, seed; 4 the proxy's centre x, z, radius,
// top; 5 snow albedo; 6 sun gain, sky gain.

import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, param, noise3, hg_phase, PI};
import z3d_engine::vfx::scene::scene_view_z;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var out: Out;
    let w = get_world_from_local(v.instance) * vec4<f32>(v.position, 1.0);
    out.world = w.xyz;
    out.clip = view.clip_from_world * w;
    return out;
}

const LUM: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);

// Lit colour in the original's units, as light in the scene (as the engine's spikes and volumes).
fn lit(c: vec3<f32>) -> vec3<f32> {
    return c * view.exposure * 370.0;
}

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn bz_frame(p: vec3<f32>) -> vec2<f32> {
    let q = p.xz - param(0u).xy;
    let w = param(1u);
    return vec2<f32>(dot(q, w.xy), q.x * w.y - q.y * w.x);
}

fn bz_shape(f: vec2<f32>, r: f32) -> f32 {
    var x = f.x;
    if (f.x > 0.0) {
        x = f.x / param(3u).z;
    }
    return 1.0 - ss(0.4, 1.0, length(vec2<f32>(x, f.y)) / r);
}

fn bz_air(p: vec3<f32>) -> f32 {
    let bz0 = param(0u);
    let bz1 = param(1u);
    let bz2 = param(2u);
    let bz3 = param(3u);
    let f = bz_frame(p);
    let s = bz_shape(f, 1.7 * bz0.z);
    if (s <= 0.0) {
        return 0.0;
    }
    let y = max(p.y, 0.0);
    // gust bands: dense and thin sheets of driven snow streaming downwind
    let n = noise3(vec3<f32>((f.x - bz1.z) * 0.035, y * 0.22 - bz0.w * 0.02, f.y * 0.16) + bz3.w);
    let gust = mix(1.0, 0.1 + 3.6 * n * n, bz2.w);
    return bz2.x * bz1.w * s * gust * exp(-y / bz2.z) * (1.0 - ss(0.5 * bz3.y, bz3.y, y));
}

// drift streams on the floor, 0..1
fn bz_drift(xz: vec2<f32>) -> f32 {
    let bz0 = param(0u);
    let bz1 = param(1u);
    let bz3 = param(3u);
    let f = bz_frame(vec3<f32>(xz.x, 0.0, xz.y));
    let s = bz_shape(f, 2.0 * bz0.z);
    if (s <= 0.0) {
        return 0.0;
    }
    let b = f.y + 0.6 * sin(f.x * 0.3 + bz0.w * 0.9 + bz3.w * 5.0);
    let n = noise3(vec3<f32>((f.x - 1.6 * bz1.z) * 0.07, bz0.w * 0.05, b * 0.28) + bz3.w * 1.7);
    return s * ss(0.3, 0.75, n);
}

@fragment
fn fragment(f: Out) -> @location(0) vec4<f32> {
    let cyl = param(4u);
    let bz1 = param(1u);
    let bz2 = param(2u);
    let light = param(6u);
    let o = view.world_position;
    let rd = normalize(f.world - o);
    let fwd = -vec3<f32>(view.view_from_world[0][2], view.view_from_world[1][2], view.view_from_world[2][2]);
    let cos_v = max(dot(rd, fwd), 1e-3);
    // the scene's depth, and the floor (y = 0) when there's no depth prepass to say where it is
    var ts = scene_view_z(f.clip) / cos_v;
    if (rd.y < -1e-4) {
        ts = min(ts, -o.y / rd.y);
    }
    var t0 = 0.0;
    var t1 = ts;
    let oc = o.xz - cyl.xy;
    let a = dot(rd.xz, rd.xz);
    let b = dot(oc, rd.xz);
    let c = dot(oc, oc) - cyl.z * cyl.z;
    if (a > 1e-6) {
        let disc = b * b - a * c;
        if (disc <= 0.0) {
            discard;
        }
        let sq = sqrt(disc);
        t0 = max((-b - sq) / a, 0.0);
        t1 = min(t1, (-b + sq) / a);
    } else if (c > 0.0) {
        discard;
    }
    if (rd.y > 1e-4) {
        t1 = min(t1, (cyl.w - o.y) / rd.y);
    } else if (rd.y < -1e-4) {
        t0 = max(t0, (cyl.w - o.y) / rd.y);
    } else if (o.y > cyl.w) {
        discard;
    }
    if (t1 <= t0) {
        discard;
    }
    // an overcast storm: the low sun comes through greyed, the sky light is cold
    let sun16 = fx.sun_color.rgb * 16.0;
    let sun_c = mix(sun16, vec3<f32>(dot(sun16, LUM)), 0.85);
    let sun_l = sun_c * (hg_phase(dot(fx.sun_dir.xyz, rd), 0.4) * 4.0 * PI * light.x);
    let sky = vec3<f32>(dot(fx.ambient.rgb * 2.4, LUM)) * vec3<f32>(0.88, 0.95, 1.1) * light.y;
    var col = vec3<f32>(0.0);
    var tr = 1.0;
    let dt = (t1 - t0) / 8.0;
    var sp = bz_air(o + rd * t0);
    for (var i = 1; i <= 8; i++) {
        let t = t0 + dt * f32(i);
        let s = bz_air(o + rd * t);
        let sg = 0.5 * (s + sp);
        sp = s;
        if (sg < 1e-5) {
            continue;
        }
        let aa = tr * (1.0 - exp(-sg * dt));
        col += aa * (sun_l * exp(-sg * 7.0) + sky * (0.55 + 0.45 * exp(-sg * 4.0)));
        tr *= exp(-sg * dt);
    }
    // the drift sheet where the ray lands on the floor inside the storm
    if (ts <= t1 + 0.05 && rd.y < -0.01 && o.y + rd.y * ts < 0.1) {
        let l = min(0.25 / -rd.y, 2.5);
        let d = 0.6 * bz_drift((o + rd * ts).xz) + 0.4 * bz_drift((o + rd * (ts - l)).xz);
        let aa = tr * (1.0 - exp(-bz2.y * bz1.w * d * l));
        col += aa * (sun_l * 0.5 + sky * 1.35);
        tr *= 1.0 - aa / max(tr, 1e-4);
    }
    let alpha = 1.0 - tr;
    if (alpha < 0.003) {
        discard;
    }
    return vec4<f32>(lit(param(5u).xyz * col), alpha);
}
