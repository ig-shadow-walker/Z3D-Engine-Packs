// Judgment's storm deck: a slab of cloud raymarched from its underside in stacked horizontal
// slices, lit from the holes torn in it, the blaze above showing through them (after Ultra
// Elements' DECK_FRAG). Drawn on a big plane at the deck's base, premultiplied over the scene.
// param(0): base y, thickness, cover 0..1, front radius m
// param(1): spin angle (integrated), drift, steps, -
// param(2): swirl centre xz
// param(3), param(4): holes (x, z, radius m, light)
// param(5): lit colour; param(6): hot colour

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, param, time, emit, noise3, noise3v};

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn deck_d(p: vec3<f32>) -> f32 {
    let deck = param(0u);
    let deck2 = param(1u);
    let c = param(2u).xy;
    let dv = p.xz - c;
    let rc = length(dv);
    let a = deck2.x / (1.0 + rc * 0.085);
    let ca = cos(a);
    let sa = sin(a);
    let q = vec2<f32>(ca * dv.x - sa * dv.y, sa * dv.x + ca * dv.y) + c;
    let h = (p.y - deck.x) / deck.y;
    let n = noise3v(vec3<f32>(q * 0.011, deck2.y));
    let m = noise3(vec3<f32>(q * 0.03, h * 0.12 + deck2.y * 1.7));
    var d = n.r * 0.5 + m * 0.62 - 0.56 + (h - 0.5) * 1.05;
    d += (ss(deck.w, deck.w - 24.0, rc) * deck.z - 1.0) * 1.3;
    for (var i = 0u; i < 2u; i++) {
        let hole = param(3u + i);
        let R = hole.z;
        if (R <= 0.01) {
            continue;
        }
        let r = distance(p.xz, hole.xy);
        let rim = R * (0.72 + 0.6 * n.g);
        d -= (1.0 - ss(rim, rim + 3.5 + 0.35 * R, r)) * 1.4;
    }
    return d;
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let deck = param(0u);
    let deck2 = param(1u);
    let lit_c = param(5u).rgb;
    let hot_c = param(6u).rgb;
    let am = fx.ambient.rgb * 1.5;
    let dark = vec3<f32>(am.x * 0.45 + 0.012, am.y * 0.5 + 0.014, am.z * 0.6 + 0.02);
    let cam = view.world_position;
    let vw = mesh.world_position.xyz;
    let rd = normalize(vw - cam);
    if (rd.y < 0.012) {
        discard;
    }
    let n_steps = i32(deck2.z);
    let t_all = deck.y / rd.y;
    let dt = t_all / f32(n_steps);
    var p = vw + rd * (dt * 0.5);
    var T = 1.0;
    var scat = vec3<f32>(0.0);
    let fine = noise3(vec3<f32>(vw.xz * 0.11, deck2.y * 3.0));
    let big = noise3(vec3<f32>(vw.xz * 0.007 + 0.3, deck2.y * 0.5));
    for (var i = 0; i < 16; i++) {
        if (i >= n_steps || T < 0.03) {
            break;
        }
        let d = deck_d(p);
        if (d > 0.0) {
            let sg = 2.2 * clamp(d * 4.0, 0.0, 1.0);
            let h = clamp((p.y - deck.x) / deck.y, 0.0, 1.0);
            var lit = vec3<f32>(0.0);
            for (var k = 0u; k < 2u; k++) {
                let hole = param(3u + k);
                let I = hole.w;
                if (I <= 0.0) {
                    continue;
                }
                let v = vec3<f32>(hole.x, deck.x + 0.35 * deck.y, hole.y) - p;
                let l = length(v);
                let tau = max(deck_d(p + v / max(l, 1e-3) * min(2.6, l)), 0.0) * 2.4;
                lit += lit_c * (I * (exp(-l / 5.0) * 1.1 + 0.12 * exp(-l / 14.0)) * (exp(-tau) * 0.85 + 0.15));
            }
            let c = (dark * (1.2 - 1.05 * h) * (0.3 + 1.6 * big) + lit) * (0.7 + 0.6 * fine);
            let tr = exp(-sg * min(dt, 5.0));
            let a = T * (1.0 - tr);
            scat += a * c;
            T *= tr;
        }
        p += rd * dt;
    }
    var em = vec3<f32>(0.0);
    let pt = vw + rd * t_all;
    for (var k = 0u; k < 2u; k++) {
        let hole = param(3u + k);
        let R = hole.z;
        if (R <= 0.01) {
            continue;
        }
        let dv = pt.xz - hole.xy;
        let l = length(dv);
        let r = l / R;
        let st = noise3(vec3<f32>(dv / max(l, 1e-3) * 0.6, time() * 0.05));
        em += hot_c * (hole.w * ss(1.3, 0.15, r) * (0.3 + 1.7 * st * st));
    }
    let far = ss(150.0, 70.0, distance(vw.xz, cam.xz));
    let alpha = clamp((1.0 - T) * far, 0.0, 0.999);
    if (alpha < 0.002 && dot(em, em) < 1e-6) {
        discard;
    }
    let col = scat / max(1.0 - T, 1e-3);
    return vec4<f32>(emit(col * alpha + em * T * far), alpha);
}
