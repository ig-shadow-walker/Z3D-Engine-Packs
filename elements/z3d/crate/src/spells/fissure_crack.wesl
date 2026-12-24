// Fissure's rift (after Ultra Elements' fissure.glsl.js): a flat quad on the floor that shows a
// trench below it (interior mapping). Each pixel inside the opening marches its view ray down a
// V-shaped cut whose walls are jagged along the line (a baked profile: meander, left and right
// jag, ledges) and stepped with depth; it lands on a wall (dark basalt lit from below by the
// magma, red-hot near the bottom, glowing veins) or on the magma (crust plates over bright
// seams). Hot air in the cut scatters the glow. Outside the opening: discarded.
//
// Local frame: u along the line from A (metres), v across it, z depth below the floor.
// param(0): A (x, -, z); param(1): T (x, z)
// param(2): length L, max half width W, depth D, hairline front 0..1
// param(3): s since the split (< 0 before), unzip s, close 1 -> 0, heat 0..1
// param(4): profile offset, meander m, hairline half width m, seed
// param(5): intensity, magma temperature K, glow haze, time s
// param(6): rgb tint
// The shape's texture: the profile (512 x 1, repeating every 12 m).

import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::forward_io::VertexOutput;
import z3d_engine::vfx::fx::{fx, param, emit, noise3v, blackbody, shape_texture, shape_sampler};

fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// Magma radiance at T: blackbody colour, brightness ~ (T / 1300 K)^4, no glow below ~650 K.
fn magma_l(t: f32) -> vec3<f32> {
    var k = t / 1300.0;
    k = k * k;
    return blackbody(t) * (k * k * sstep(620.0, 950.0, t));
}

fn sun_lit(n: vec3<f32>) -> vec3<f32> {
    return fx.sun_color.rgb * 3183.0 * max(dot(n, normalize(fx.sun_dir.xyz)), 0.0) * view.exposure;
}

fn sky_lit() -> vec3<f32> {
    return fx.ambient.rgb * 500.0 * view.exposure;
}

fn prof(u: f32) -> vec4<f32> {
    return textureSampleLevel(shape_texture, shape_sampler, vec2<f32>(u * (1.0 / 12.0) + param(4u).x, 0.5), 0.0);
}

// Opening at x = u / L: unzips from the start, ease-out-back.
fn open_at(x: f32) -> f32 {
    let b = param(3u);
    let k = clamp((b.x - x * b.y) / 0.24, 0.0, 1.0) - 1.0;
    if (b.x - x * b.y > 0.0) {
        return 1.0 + 2.70158 * k * k * k + 1.70158 * k * k;
    }
    return 0.0;
}

struct Edges {
    c: f32,
    hl: f32,
    hr: f32,
    ledge: f32,
}

// The centre line and the two surface half widths at u.
fn edges(u: f32) -> Edges {
    let p = prof(u);
    let a = param(2u);
    let x = clamp(u / a.x, 0.0, 1.0);
    let env = pow(max(sin(3.14159265 * x), 0.0), 0.55);
    let front = 1.0 - sstep(a.w - 0.03, a.w + 0.03, x);
    let w = max(param(4u).z * front, a.y * open_at(x)) * env * param(3u).z;
    return Edges((p.r - 0.5) * 2.0 * param(4u).y * env, w * (0.5 + p.g), w * (0.5 + p.b), p.a);
}

// Wall half width at depth z: a V narrowing to the bottom, stepped into ledges.
fn hw_at(hw0: f32, z: f32, side: f32, ledge: f32) -> f32 {
    let s = clamp(z / param(2u).z, 0.0, 1.0);
    let l = (0.11 * sin(z * 23.0 + ledge * 31.0 + side * 1.7) + 0.06 * sin(z * 57.0 + ledge * 13.0 - side)) * sstep(0.0, 0.07, z);
    return hw0 * pow(1.0 - s, 0.8) * (1.0 + l);
}

// > 0 inside the cut.
fn inside(q: vec3<f32>) -> f32 {
    let e = edges(q.x);
    let d = q.y - e.c;
    return min(hw_at(e.hr, q.z, 1.0, e.ledge) - d, hw_at(e.hl, q.z, -1.0, e.ledge) + d);
}

// Signed distance into the rock of one wall (side +-1).
fn wall_g(q: vec3<f32>, side: f32) -> f32 {
    let e = edges(q.x);
    var hw = e.hl;
    if (side > 0.0) {
        hw = e.hr;
    }
    return side * (q.y - e.c) - hw_at(hw, q.z, side, e.ledge);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let w = in.world_position.xyz;
    let a3 = param(0u).xyz;
    let t2 = param(1u).xy;
    let n2 = vec2<f32>(-t2.y, t2.x);
    let rel = w.xz - a3.xz;
    let u0 = dot(rel, t2);
    let v0 = dot(rel, n2);
    let e0 = edges(u0);
    let d0 = v0 - e0.c;
    let edge = min(e0.hr - d0, e0.hl + d0);
    let fw = max(fwidth(v0), 1e-4);
    let cov = clamp(edge / fw + 0.5, 0.0, 1.0);
    if (cov <= 0.0) {
        discard;
    }

    let rd = normalize(w - view.world_position);
    let dq = vec3<f32>(dot(rd.xz, t2), dot(rd.xz, n2), max(-rd.y, 0.02));
    let q0 = vec3<f32>(u0, v0, 0.0);
    let depth = param(2u).z;
    let dm = 0.72 * depth;
    let t_end = dm / dq.z;
    var t_prev = 0.0;
    var t_hit = t_end;
    var wall = false;
    for (var i = 1; i <= 14; i++) {
        let t = t_end * pow(f32(i) / 14.0, 1.6);
        if (inside(q0 + dq * t) < 0.0) {
            var lo = t_prev;
            var hi = t;
            for (var j = 0; j < 5; j++) {
                let m = 0.5 * (lo + hi);
                if (inside(q0 + dq * m) < 0.0) {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            t_hit = hi;
            wall = true;
            break;
        }
        t_prev = t;
    }
    let q = q0 + dq * t_hit;
    let heat = param(3u).w;
    let intensity = param(5u).x;
    let tint = param(6u).rgb;
    let seed = param(4u).w;
    let time = param(5u).w;
    let tm = mix(560.0, param(5u).y, heat);
    let t3 = vec3<f32>(t2.x, 0.0, t2.y);
    let n3 = vec3<f32>(n2.x, 0.0, n2.y);
    var glow = vec3<f32>(0.0);
    var col = vec3<f32>(0.0);
    let s = clamp(q.z / dm, 0.0, 1.0);
    if (wall) {
        let e = edges(q.x);
        var side = -1.0;
        if (q.y - e.c > 0.0) {
            side = 1.0;
        }
        let de = 0.03;
        let gu = (wall_g(q + vec3<f32>(de, 0.0, 0.0), side) - wall_g(q - vec3<f32>(de, 0.0, 0.0), side)) / (2.0 * de);
        let gz = (wall_g(q + vec3<f32>(0.0, 0.0, de), side) - wall_g(q - vec3<f32>(0.0, 0.0, de), side)) / (2.0 * de);
        let g_n = -normalize(vec3<f32>(gu, side, gz));
        let n_w = normalize(t3 * g_n.x + n3 * g_n.y - vec3<f32>(0.0, g_n.z, 0.0));
        let nz = noise3v(vec3<f32>(q.x * 0.31, q.z * 0.9, side * 0.37 + seed));
        let nf = noise3v(vec3<f32>(q.x * 1.3, q.z * 2.6, side * 0.61 + seed + 0.5));
        let strata = 0.55 + 0.9 * nz.r * (0.75 + 0.5 * sin(q.z * 40.0 + nz.g * 9.0));
        let albedo = vec3<f32>(0.05, 0.043, 0.038) * strata;
        // glow from the magma below lights the wall; overhangs catch the most
        let lm = magma_l(tm) * tint * intensity * (0.22 + 0.78 * pow(s, 1.3)) * (0.65 + 0.35 * max(-n_w.y, 0.0) + 0.3 * max(dot(n_w, -n3 * side), 0.0));
        glow = albedo * lm * 5.0;
        // the rock itself red-hot near the bottom; veins glow further up
        let vein = (1.0 - sstep(0.0, 0.035, abs(nf.r - 0.5))) * sstep(0.15, 0.6, nz.g);
        let tr = mix(450.0, tm * 0.95, pow(s, 1.4) * (0.62 + 0.55 * nf.g) * (1.0 - 0.3 * sstep(0.45, 0.7, nz.b))) + vein * 380.0 * heat * (0.3 + 0.7 * s);
        glow += magma_l(tr) * tint * intensity * 0.6;
        // sky and sun on the upper wall
        col = albedo * (sky_lit() * (1.0 - s) * 1.4 + sun_lit(n_w) * (1.0 - sstep(0.0, 0.3, s)));
    } else {
        // magma: a dark skin of drifting crust plates torn by thin glowing cracks; mid-channel it
        // splits open into bright toes, in pulses
        let mq = vec3<f32>(q.x * 0.42 - time * 0.025, q.y * 0.9, time * 0.018 + seed);
        let n1 = noise3v(mq);
        let n2v = noise3v(mq * 2.3 + 0.41);
        let e = edges(q.x);
        let dc = q.y - e.c;
        var hw = e.hl;
        if (dc > 0.0) {
            hw = e.hr;
        }
        let bank = sstep(0.35, 0.95, abs(dc) / max(hw_at(hw, q.z, sign(dc), e.ledge), 1e-3));
        let seam = 1.0 - sstep(0.02, 0.1 + 0.08 * heat, n1.g * 0.75 + n2v.g * 0.25);
        let feed = (0.55 + 0.45 * sin(time * 0.9 + q.x * 1.3 + n1.b * 4.0)) * heat * (1.0 - bank);
        let open = sstep(0.66, 0.8, n2v.r + 0.35 * feed - 0.2 * bank);
        let skin = 1.0 - max(open, seam * (1.0 - 0.5 * bank));
        let tc = tm * mix(0.66, 0.4, clamp(bank + (1.0 - heat) + 0.6 * (n1.r - 0.4), 0.0, 1.0));
        let t = mix(tm * (0.88 + 0.12 * open), tc, skin);
        glow = magma_l(t) * tint * intensity * (1.0 + 0.25 * sin(time * 3.0 + n1.b * 12.0) * (1.0 - skin));
        let crust_a = vec3<f32>(0.045, 0.04, 0.037) * (0.7 + 0.6 * n2v.b);
        col = skin * (crust_a * (sky_lit() * 1.2 + sun_lit(vec3<f32>(0.0, 1.0, 0.0))) + 0.05 * sky_lit() * (1.0 - n1.r));
    }
    // hot air in the cut scatters the glow
    let path = 1.0 - exp(-t_hit * 1.4);
    glow += magma_l(tm) * tint * intensity * param(5u).z * 0.7 * path * (0.5 + 0.5 * s);
    let rgb = col + emit(glow);
    return vec4<f32>(rgb * cov, cov);
}
