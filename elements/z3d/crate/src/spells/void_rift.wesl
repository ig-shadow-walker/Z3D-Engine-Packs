// Void's Rift (after Ultra Elements' RIFT_FRAG): a jagged tear drawn over the scene. Around it the
// scene behind is sheared, pushed aside and shattered into glass-like shards; its edge burns with a
// thin white line; inside, a funnel of burning wall narrows with depth to a throat of stars.
// One quad in the tear's plane (its transform: centre, right, up, towards the camera's side).
//
// params[0]: centre, open. params[1]: right, half height. params[2]: up, half width.
// params[3]: towards the camera's side, seed. params[4]: reach, shear, flare, -.
// params[5]: rim colour. params[6]: hot edge colour.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;
import z3d_engine::vfx::scene;

const JAG_M: f32 = 12.0;
const FUNNEL: i32 = 10;
const STARS: i32 = 3;

// One octave of the torn edge: random values per segment, joined by straight lines (so torn),
// repeating every `segs` segments.
fn oct(t: f32, segs: f32, salt: f32) -> f32 {
    let x = t * segs;
    let i = floor(x);
    let f = x - i;
    let i0 = i - segs * floor(i / segs);
    let i1 = (i0 + 1.0) - segs * floor((i0 + 1.0) / segs);
    return mix(fx::hash12(vec2<f32>(i0, salt)), fx::hash12(vec2<f32>(i1, salt)), f);
}

// r: centre line, g and b: left and right edge, a: edge burn (the original's jag texture).
fn jag(x: f32) -> vec4<f32> {
    let t = fract(x);
    let r = oct(t, 22.0, 1.0) * 0.62 + oct(t, 70.0, 2.0) * 0.27 + oct(t, 220.0, 3.0) * 0.11;
    let g = oct(t, 30.0, 4.0) * 0.5 + oct(t, 90.0, 5.0) * 0.32 + oct(t, 270.0, 6.0) * 0.18;
    let b = oct(t, 26.0, 7.0) * 0.5 + oct(t, 84.0, 8.0) * 0.32 + oct(t, 250.0, 9.0) * 0.18;
    let a = oct(t, 40.0, 10.0) * 0.55 + oct(t, 170.0, 11.0) * 0.45;
    return vec4<f32>(r, g, b, a);
}

// Signed distance across the torn outline at q (metres in the tear's plane), negative inside.
// grow narrows it: the walls of the wound, further in. x: distance, y: centre line, z: burn.
fn tear(q: vec2<f32>, grow: f32) -> vec3<f32> {
    let rift = fx::param(1u).w;
    let half_w = fx::param(2u).w;
    let seed = fx::param(3u).w;
    let open = fx::param(0u).w;
    let reach = fx::param(4u).x;
    let h = rift * reach;
    let y = q.y / max(h, 1e-3);
    let o = jag(q.y / JAG_M + seed);
    let cx = (o.r - 0.5) * 0.62;
    let env = pow(max(1.0 - y * y, 0.0), 0.6) * (1.0 + 0.3 * sin(y * 2.3 + seed * 40.0));
    let w = half_w * open * grow * env;
    let d = max(cx - w * (0.35 + 1.3 * o.g) - q.x, q.x - cx - w * (0.35 + 1.3 * o.b));
    return vec3<f32>(d + max(abs(y) - 1.0, 0.0) * h, cx, o.a);
}

// Inside: a funnel of burning wall closing on a throat, then stars at their own depths.
fn wound(q: vec2<f32>, rd: vec3<f32>, d_start: f32) -> vec3<f32> {
    let rr = fx::param(1u).xyz;
    let up = fx::param(2u).xyz;
    let n = fx::param(3u).xyz;
    let seed = fx::param(3u).w * 50.0;
    let flare = fx::param(4u).z;
    let rim = fx::param(5u).rgb;
    let hot = fx::param(6u).rgb;
    let t = fx::time();
    let rp = vec3<f32>(dot(rd, rr), dot(rd, up), max(-dot(rd, n), 0.3));
    let sl = rp.xy / rp.z;
    var z_prev = 0.0;
    var d_prev = d_start;
    for (var i = 1; i <= FUNNEL; i++) {
        let f = f32(i) / f32(FUNNEL);
        let z = 2.4 * f * f;
        let p = q + sl * z;
        let dd = tear(p, mix(1.0, 0.3, 1.0 - exp(-z / 0.9))).x;
        if (dd > 0.0) {
            let zh = mix(z_prev, z, clamp(-d_prev / (dd - d_prev), 0.0, 1.0));
            let ph = q + sl * zh;
            // The torn wall, streaked along the depth it falls into.
            let n1 = fx::noise3(vec3<f32>(ph.y * 3.1, zh * 1.3 - t * 0.8, seed));
            let n2 = fx::noise3(vec3<f32>(ph.y * 11.0, zh * 2.6 - t * 1.4, seed + 3.0));
            let st = n1 * n1 * n1 * (0.2 + 2.4 * n2 * n2);
            return rim * ((exp(-zh * 4.5) * (0.02 + 1.3 * st) + 0.006 * exp(-zh * 0.8)) * flare) + hot * (exp(-zh / 0.025) * 0.5 * flare);
        }
        z_prev = z;
        d_prev = dd;
    }
    var sky = vec3<f32>(0.0);
    for (var k = 0; k < 3; k++) {
        let fk = f32(k);
        let dk = 4.0 + 6.0 * fk;
        let uv = (q / dk + sl) * (1.9 + fk * 0.7) + seed;
        let nn = fx::noise3(vec3<f32>(uv, fk * 3.7 + t * 0.03));
        let m = nn * (0.35 + 1.1 * fx::noise3(vec3<f32>(uv * 2.7, fk * 5.1)));
        var tint = rim * 0.4;
        if (k == 1) {
            tint = vec3<f32>(0.07, 0.02, 0.2);
        } else if (k == 2) {
            tint = vec3<f32>(0.2, 0.015, 0.09);
        }
        sky += tint * (m * m);
    }
    for (var j = 0; j < STARS; j++) {
        let fj = f32(j);
        let dj = 5.0 * pow(2.4, fj);
        let uv = (q / dj + sl) * (60.0 + 45.0 * fj) + fj * 37.0 + seed;
        let ic = floor(uv);
        let fr = uv - ic - 0.5;
        let h = fx::hash12(ic + fj * 13.0);
        if (h < 0.76) {
            continue;
        }
        let o = vec2<f32>(fx::hash12(ic + 3.1), fx::hash12(ic + 7.7)) - 0.5;
        let e = fr - o * 0.7;
        let g = fract(h * 57.0);
        sky += mix(vec3<f32>(0.72, 0.8, 1.0), vec3<f32>(1.0, 0.68, 0.6), fract(h * 19.0)) * ((0.5 + 11.0 * g * g * g * g) * exp(-dot(e, e) * 110.0));
    }
    return sky;
}

fn scene_at(uv: vec2<f32>) -> vec3<f32> {
    return scene::scene_color(clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)));
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let c = fx::param(0u).xyz;
    let rr = fx::param(1u).xyz;
    let up = fx::param(2u).xyz;
    let seed = fx::param(3u).w * 50.0;
    let shear = fx::param(4u).y;
    let flare = fx::param(4u).z;
    let rim = fx::param(5u).rgb;
    let hot = fx::param(6u).rgb;
    let t = fx::time();
    let w = mesh.world_position.xyz;
    let q = vec2<f32>(dot(w - c, rr), dot(w - c, up));
    let tr = tear(q, 1.0);
    let d = tr.x;
    let cx = tr.y;
    let burn = tr.z;
    if (d > 1.9) {
        discard;
    }
    let zs = scene::view_z(w);
    let px = zs * 2.0 / (view.clip_from_view[1][1] * view.viewport.w);
    let inside = 1.0 - smoothstep(-px, px, d);
    var col = vec3<f32>(0.0);
    let d_out = max(d, 0.0);
    let near = exp(-d_out / 0.2);
    var glow = vec3<f32>(0.0);
    if (inside < 1.0) {
        // Space is pushed aside and slid past itself, opposite ways on the two sides of the tear...
        var side = 1.0;
        if (q.x < cx) {
            side = -1.0;
        }
        let fall = exp(-d_out / 0.5) * (1.0 - smoothstep(1.0, 1.9, d_out));
        var off = vec2<f32>(-side * 0.3, side * 0.5 + 0.05 * sin(t * 1.7 + q.y * 2.0)) * (fall * shear);
        // ...and close in it has shattered like glass: each shard looks somewhere else.
        let g = q * 2.7 + seed;
        let ig = floor(g);
        var id = vec2<f32>(0.0);
        var id2 = vec2<f32>(0.0);
        var f1 = 9.0;
        var f2 = 9.0;
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let cc = ig + vec2<f32>(f32(x), f32(y));
                let hh = vec2<f32>(fx::hash12(cc), fx::hash12(cc + 19.7));
                let l = length(g - cc - hh);
                if (l < f1) {
                    f2 = f1;
                    f1 = l;
                    id2 = id;
                    id = hh;
                } else if (l < f2) {
                    f2 = l;
                    id2 = hh;
                }
            }
        }
        let shard = exp(-d_out / 0.38);
        off += (id - 0.5) * (0.42 * shard * shear);
        let uv0 = scene::screen_uv(mesh.position);
        var duv = scene::world_to_uv(w + rr * off.x + up * off.y) - uv0;
        // A lookup landing on something in front of the tear falls back to straight through.
        if (scene::has_scene_depth()) {
            let at = (uv0 + duv) * view.viewport.zw + view.viewport.xy;
            let behind = fx::linear_depth(scene::scene_depth(vec4<f32>(at, 0.0, 1.0)));
            duv *= smoothstep(zs - 0.3, zs + 0.3, behind);
        }
        let ca = 0.012 + 0.05 * near;
        col = vec3<f32>(scene_at(uv0 + duv * (1.0 + ca)).r, scene_at(uv0 + duv).g, scene_at(uv0 + duv * (1.0 - ca)).b);
        // The wound drinks the light around it.
        col *= 1.0 - min(0.6 * near * shear, 0.8);
        // The shards' broken edges catch the fire.
        let crack = (1.0 - smoothstep(0.0, max(0.035, 2.0 * px), f2 - f1)) * exp(-d_out / 0.16) * step(0.3, id.x * id2.y + id2.x * id.y);
        glow += rim * (crack * (0.08 + 0.8 * burn * burn) * flare * min(shear * 2.0, 1.0));
    }
    if (inside > 0.0) {
        col = col * (1.0 - inside);
        glow = glow * (1.0 - inside) + wound(q, normalize(w - view.world_position), min(d, -1e-3)) * inside;
    }
    // The edge: a thin, broken line of white fire with a violet burn round it.
    let ad = abs(d);
    let rw = max(0.0045, 0.9 * px);
    let cr = smoothstep(0.42, 0.72, burn) * (0.15 + 2.2 * fx::noise3(vec3<f32>(q.y * 4.3, t * 1.9, seed)));
    glow += (hot * (exp(-ad / rw) * (0.1 + 2.6 * cr)) + rim * (exp(-ad / (rw * 3.5)) * (0.03 + 0.9 * cr) + exp(-ad / 0.12) * 0.035)) * flare;
    return vec4<f32>(col + fx::emit(glow), 1.0);
}
