// Supernova's shell, glare and wind nebula, after Ultra Elements' NEB shaders: one camera-facing
// quad per explosion, ray-traced analytically.
// - the condensation dome (a Wilson cloud, as in the Beirut 2020 footage): a thin lit misty shell
//   riding the shock front for a fraction of a second, patchy, both walls sampled once at the
//   middle of their chord (limb-brightened like a real shell of fog);
// - the flash glare and a few soft shafts at the instant of the bang;
// - the pulsar's wind nebula: a wispy blue-white glow around the remnant.
// With the camera inside it becomes a full-screen quad. Premultiplied: lit fog plus added light.
//
// params: 0 centre xyz, condensation shell radius m (0: none); 1 age since the bang s, emission
// intensity, shell thickness (fraction), seed; 2 glare, shafts, glow extent m, wind nebula;
// 3 condensation opacity, blast light on the shell; 4 hot colour; 5 shock colour; 6 core colour.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, param, emit, noise3};
import z3d_engine::vfx::scene::{view_z, scene_view_z};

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
    let r = max(a.w, param(2u).z);
    let c = a.xyz;
    let cam = view.world_position;
    let to_c = c - cam;
    let d = length(to_c);
    if (r <= 0.0) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }
    if (d < r * 1.02) {
        // inside: full screen at the near plane, world rays through the corners
        let w = view.world_from_clip * vec4<f32>(v.position.xy, 0.5, 1.0);
        o.world = w.xyz / w.w;
        o.clip = vec4<f32>(v.position.xy, 0.999, 1.0);
        return o;
    }
    let f = to_c / d;
    var up = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(f.y) >= 0.99) {
        up = vec3<f32>(1.0, 0.0, 0.0);
    }
    let side = normalize(cross(f, up));
    let u = cross(side, f);
    let dn = d - r * 0.98;
    let p = cam + f * dn + (side * v.position.x + u * v.position.y) * (dn * r / sqrt(d * d - r * r) * 1.02);
    o.world = p;
    o.clip = view.clip_from_world * vec4<f32>(p, 1.0);
    return o;
}

// The sun and the sky in the original's radiance units (its sun ~9.7, its sky ~2.4 x ours).
fn sun_rad() -> vec3<f32> {
    return fx.sun_color.rgb * 16.2;
}
fn amb_rad() -> vec3<f32> {
    return fx.ambient.rgb * 2.4;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let na = param(0u);
    let nb = param(1u);
    let nc = param(2u);
    let nd = param(3u);
    let c = na.xyz;
    let r = na.w;
    let age = nb.x;
    let l = nc.z;
    let sd = nb.w;
    let cam = view.world_position;
    let rd = normalize(in.world - cam);
    let tc = dot(c - cam, rd);
    let dv = cam + rd * tc - c;
    let rho = length(dv);
    if (rho > max(r, l)) {
        discard;
    }
    let zs = scene_view_z(in.clip);
    let zc = view_z(c + dv);
    let vis_c = clamp((zs - zc) / 0.6, 0.0, 1.0) * step(0.0, tc);
    var em = vec3<f32>(0.0);
    var media = vec3<f32>(0.0);
    var alpha = 0.0;

    // the condensation dome: front and back walls of a thin patchy shell of lit fog
    let th = nb.z;
    let ri = r * (1.0 - th);
    if (r > 0.0 && rho < r && nd.x > 0.0) {
        let ho = sqrt(r * r - rho * rho);
        var hi = 0.0;
        if (rho < ri) {
            hi = sqrt(ri * ri - rho * rho);
        }
        let tm = 0.5 * (ho + hi);
        let seg = min((ho - hi) / (r * th), 5.0);
        var keep = 1.0;
        for (var k = 0; k < 2; k++) {
            var s = 1.0;
            if (k == 0) {
                s = -1.0;
            }
            if (tc + s * tm < 0.05) {
                continue;
            }
            let pw = c + dv + rd * (s * tm);
            let n = (pw - c) / r;
            let vis = clamp((zs - view_z(pw)) / 0.4, 0.0, 1.0);
            if (vis <= 0.0) {
                continue;
            }
            let np = n * 1.1 + vec3<f32>(sd, age * 0.25, sd * 0.7);
            let f1 = noise3(np);
            let f2 = noise3(np * 2.7 + 0.31);
            var fog = smoothstep(0.45, 0.85, f1 * 0.7 + f2 * 0.45);
            // denser low down, where the dome meets the ground's moist air
            let lowt = clamp((n.y - 0.6) / (-0.4 - 0.6), 0.0, 1.0);
            fog *= 0.55 + 0.45 * lowt * lowt * (3.0 - 2.0 * lowt);
            let a = clamp(seg * 0.1 * fog * nd.x, 0.0, 0.6) * vis;
            let lit = sun_rad() * (0.18 + 0.4 * max(dot(n, fx.sun_dir.xyz), 0.0)) + amb_rad() * 2.2 + param(5u).rgb * nd.y;
            media += lit * a * keep;
            alpha = alpha + a * (1.0 - alpha);
            if (k == 0) {
                keep = 1.0 - a;
            }
        }
    }
    // the flash: glare and a few soft shafts from the centre
    if (nc.x > 0.0 || nc.y > 0.0) {
        let dir = dv / max(rho, 1e-4);
        let a1 = noise3(dir * 2.2 + sd);
        let a2 = noise3(dir * 5.1 + sd * 1.3);
        let x = rho / l;
        let ft = clamp((x - 1.0) / (0.5 - 1.0), 0.0, 1.0);
        let shafts = (1.5 * a1 * a1 * a1 + 2.0 * pow(a2, 5.0)) * (exp(-x / 0.1) + 0.25 * exp(-x / 0.3)) * ft * ft * (3.0 - 2.0 * ft);
        let glare = 2.0 * exp(-x / 0.015) + 0.5 * exp(-x / 0.06) + 0.12 * exp(-x / 0.25);
        em += param(4u).rgb * ((glare * nc.x + shafts * nc.y) * vis_c);
    }
    // the pulsar's wind nebula
    if (nc.w > 0.0) {
        let q = rho / (0.3 * l);
        let wisp = noise3(dv / l * 2.4 + vec3<f32>(sd, -age * 0.15, age * 0.06));
        em += param(6u).rgb * (exp(-q * q) * (0.25 + 1.8 * wisp * wisp) * nc.w * vis_c);
    }
    return vec4<f32>(emit(media + em * nb.y), alpha);
}
