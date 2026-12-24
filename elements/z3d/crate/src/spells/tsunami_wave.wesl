// Tsunami's wave sheet, after Ultra Elements' tsunami.glsl.js (WAVE_FRAG). The sheet is built on
// the CPU each frame (tsunami.rs: the key poses morphing through swell, wall, pitching lip, barrel,
// crash, bore and spent sheet); this shades it: the lip tearing into jets, holes opening late on, a
// deep body of water (the column's own blue, not the floor) except at the thin lip, the toe and
// the spent sheet, Ultra Water's look, and whitewater (crest, the bore, the jets) with the churned
// soup torn by a flow-advected mask.
//
// Attributes: position (world), uv (u across the crest, profile parameter t 0..11), fx0 the normal,
// fx1 (thickness m, local phase, local height m, seed), fx2 (base foam, dissolve, width m, age s).
// params 0..4: the water look (water_shade::look_at(0)); 5 (foam amount, chop m, -, -).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;
import z3d_engine::vfx::scene;
import z3d_engine::vfx::water_shade as ws;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) normal: vec4<f32>,
    @location(3) info: vec4<f32>,
    @location(4) misc: vec4<f32>,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) info: vec4<f32>,
    @location(4) misc: vec4<f32>,
}

@vertex
fn vertex(v: VertexIn) -> VertexOut {
    var o: VertexOut;
    o.clip = view.clip_from_world * vec4<f32>(v.position, 1.0);
    o.world = v.position;
    o.normal = v.normal.xyz;
    o.uv = v.uv;
    o.info = v.info;
    o.misc = v.misc;
    return o;
}

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

@fragment
fn fragment(i: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let l = ws::look_at(0u);
    let look = fx::fx.params[5];
    let u = i.uv.x;
    let t = i.uv.y;
    let thick = i.info.x;
    let s = i.info.y;
    let hm = i.info.z;
    let seed = i.info.w;
    let fo0 = i.misc.x;
    let diss = i.misc.y;
    let wm = i.misc.z;
    let age = i.misc.w;
    let sc = vec2<f32>((u - 0.5) * wm, t * hm * 0.3);
    let vz = scene::view_z(i.world);

    // coverage: the lip tears into jets as it throws; late on, holes open until it's gone
    let lip = ss(1.2, 2.0, s) * (1.0 - ss(4.0, 4.8, s));
    let d_tip = abs(t - 6.0);
    let x = sc.x / 0.3 + 1.6 * fx::noise3(vec3<f32>(sc.x * 0.3, seed, 0.5));
    let cx = fract(x) - 0.5;
    let hl = fx::hash12(vec2<f32>(floor(x), seed * 31.0));
    let len = (0.03 + 0.16 * hl * hl) * lip * (1.0 - ss(3.0, 3.5, s));
    let q = clamp(d_tip / max(len, 1e-3), 0.0, 1.0);
    var fing = 1.0;
    if (d_tip < len) {
        fing = (mix(0.12, 0.5, sqrt(q)) * (0.6 + 0.4 * hl) - abs(cx)) * 3.0;
    }
    let nb = fx::noise3(vec3<f32>(sc * 0.07, seed * 0.37 + age * 0.012));
    let thr = mix(-0.2, 1.05, max(ss(4.9, 6.0, s) * 0.55, diss));
    let m = min(fing, (nb - thr) * 3.0);
    var cov = clamp(m / max(fwidth(m), 1e-4) + 0.5, 0.0, 1.0) * ss(0.0, 0.03, min(u, 1.0 - u));
    if (cov < 0.02) {
        discard;
    }

    let vd = normalize(fx::camera_position() - i.world);
    var n = normalize(i.normal);
    if (!front) {
        n = -n;
    }
    // chop: drawn up the face and over the lip; the face below the barrel smooth, dark glass
    let face_k = ss(7.0, 8.5, t) * (1.0 - ss(3.2, 3.8, s));
    let h = fx::noise3(vec3<f32>(sc.x * 0.1, sc.y * mix(0.05, 0.1, face_k) - age * 0.08, seed * 0.21)) * 0.6
        + fx::noise3(vec3<f32>(sc.x * 0.3, sc.y * mix(0.12, 0.3, face_k) - age * 0.25, seed * 0.21 + 0.5)) * 0.3
        + fx::noise3(vec3<f32>(sc.x * 1.1, sc.y * mix(0.35, 1.1, face_k) - age * 0.6, seed * 0.21 + 0.25)) * 0.12;
    n = ws::bump(i.world, n, h * look.y * (1.0 - 0.85 * ss(3.0, 4.0, s)) * (1.0 - 0.7 * face_k) * ss(1.5, 6.0, vz));

    let r = scene::scene_refract(i.clip, i.world, n, vd, 1.33, 0.25 + thick * 0.4);
    var behind = 10.0;
    if (scene::has_scene_depth()) {
        behind = r.a;
    }
    let contact = 1.0 - ss(0.0, 0.35, behind);
    cov *= ss(0.0, 0.07, behind);
    cov *= ss(0.4, 1.5, vz);
    if (cov < 0.02) {
        discard;
    }

    // a wave face is the front of a deep body of water: behind it is more ocean, not the arena
    let tip_thin = (1.0 - ss(0.0, 0.35, d_tip)) * lip;
    let body_path = (1.0 - ss(4.3, 5.4, s)) * ss(0.2, 1.4, t) * (1.0 - ss(9.6, 10.8, t)) * (1.0 - tip_thin);
    let lip_glow = (1.0 - ss(0.0, 0.8, abs(t - 6.0))) * lip * (1.0 - ss(3.3, 3.8, s)) * exp(-1.5 * thick);
    var refr = r.rgb;
    refr = mix(refr, vec3<f32>(ws::luma(refr)), 0.6 * tip_thin);
    let soup = ss(3.4, 4.0, s) * (1.0 - ss(5.2, 6.0, s)) * (1.0 - ss(10.0, 18.0, vz));
    // (the scene behind is scene light: the cap is the original's 4 units in it)
    let cap = fx::emit(vec3<f32>(4.0)).x;
    refr *= (1.0 - body_path) * (1.0 - 0.85 * soup) * min(1.0, cap / max(ws::luma(refr), 1e-6));
    var col = ws::water_surface(i.world, n, vd, refr, thick * 2.0 + body_path * hm * 3.0 + soup * 3.0, max(i.world.y, 0.0) * 0.25 * (1.0 - 0.95 * body_path), lip_glow, 0.03 + 0.2 * soup, l);

    // whitewater density
    let brk = ss(0.9, 2.6, s);
    let bore = ss(3.3, 4.5, s);
    let crest_d = fo0 * mix(0.25, 1.0, brk);
    let sx = sc.x + 1.6 * fx::noise3(vec3<f32>(sc.x * 0.05, sc.y * 0.02, seed * 0.3));
    let l1 = 1.0 - abs(2.0 * fx::noise3(vec3<f32>(sx * 0.2, sc.y * 0.012 - age * 0.01, seed * 0.5 + 0.25)) - 1.0);
    let scuff = ss(0.52, 0.66, fx::noise3(vec3<f32>(sc.x * 0.05, sc.y * 0.04, seed * 0.7 + 0.4)));
    let face = ss(6.6, 8.2, t) * (1.0 - ss(10.6, 11.0, t)) * (1.0 - ss(2.7, 3.4, s)) * ss(2.0, 6.0, vz);
    let streak_d = ss(0.86, 0.97, l1) * scuff * face * 0.45 * mix(0.5, 1.0, brk);
    let bore_d = bore * mix(0.8, 1.7, ss(2.0, 5.0, t)) * mix(1.0, 0.45, ss(4.8, 6.0, s));
    let tip_d = max((1.0 - ss(0.0, 0.3, d_tip)) * 1.2, (1.0 - ss(0.0, 0.8, d_tip)) * ss(2.6, 3.3, s) * 1.3) * lip;
    let dens = (max(max(crest_d, bore_d), max(tip_d, contact * 0.9)) + streak_d) * look.x;
    let fp = ws::foam_pattern(sc, vec2<f32>(0.0, -1.0 - 2.5 * bore));
    let water = mix(col, fx::emit(0.25 * l.foam_tint * ws::luma(ws::sky_up() + ws::sun_color() * max(ws::sun_dir().y, 0.0))), 0.8 * soup);
    col = ws::foam_surface(col, i.world, n, vd, dens, fp.x, fp.y, vz, l).rgb;
    if (soup > 0.0) {
        // the soup is never one white mound: a flow-advected mask tears it
        let a = vec3<f32>(sc.x * 0.3, (sc.y + age * (1.0 + 2.5 * bore)) * 0.09, seed * 0.7 + age * 0.04);
        let m2 = fx::noise3(a * vec3<f32>(3.1, 3.1, 2.0) + vec3<f32>(0.31, 0.17, age * 0.1));
        let mm = clamp((fx::noise3(a) * 0.6 + m2 * 0.4 - 0.6) * 2.5 + 0.5, 0.0, 1.0);
        let th0 = mix(0.25, 0.5, ss(3.9, 5.2, s));
        let c = min(0.1 + 0.3 * ss(0.62, 0.8, m2) + 0.25 * ss(th0, th0 + 0.04, mm) + 0.45 * ss(th0 + 0.06, th0 + 0.22, mm), 1.0);
        col = mix(water, col, mix(1.0, c, soup));
    }
    return vec4<f32>(col * cov, cov);
}
