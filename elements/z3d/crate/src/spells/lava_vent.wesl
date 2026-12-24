// Lava Geyser's vent (after Ultra Elements' lava-geyser.glsl.js): a flat disc on the floor that
// shows the throat below it (interior mapping, as the fissure's rift). Each pixel inside the
// jagged mouth marches its view ray down a funnel (radius jagged by angle, stepped into ledges)
// and lands on a wall (dark basalt lit from below, red-hot near the magma, glowing veins) or on
// the magma: crust plates carried outward from the upwelling over bright seams.
//
// param(0): centre x, z
// param(1): mouth radius, throat depth, magma depth below the floor, jag
// param(2): heat 0..1, magma temperature K, intensity, time s
// param(3): upwelling 0..1, seed, crust 0..1, glow haze
// param(4): rgb tint

import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::forward_io::VertexOutput;
import z3d_engine::vfx::fx::{fx, param, emit, noise3v, blackbody};

fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn magma_l(t: f32) -> vec3<f32> {
    var k = t / 1300.0;
    k = k * k;
    return blackbody(t) * (k * k * sstep(620.0, 950.0, t));
}

fn jag_a(a: f32) -> f32 {
    let s = param(3u).y;
    return 0.5 * sin(3.0 * a + s * 6.1) + 0.3 * sin(7.0 * a + s * 11.3) + 0.2 * sin(13.0 * a + s * 3.7);
}

// Funnel radius at angle a, depth z (down): jagged mouth, narrowing throat, ledges.
fn rad_at(a: f32, z: f32) -> f32 {
    let v = param(1u);
    let r = v.x * (1.0 + v.w * jag_a(a));
    let s = clamp(z / v.y, 0.0, 1.0);
    let l = (0.09 * sin(z * 19.0 + a * 3.0 + param(3u).y * 5.0) + 0.05 * sin(z * 47.0 - a * 5.0)) * sstep(0.0, 0.06, z);
    return r * (1.0 - 0.6 * pow(s, 0.8)) * (1.0 + l);
}

fn inside(q: vec3<f32>) -> f32 {
    return rad_at(atan2(q.z, q.x), q.y) - length(q.xz);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let w = in.world_position.xyz;
    let c = param(0u);
    let q0 = vec3<f32>(w.x - c.x, 0.0, w.z - c.y);
    let r0 = length(q0.xz);
    let edge = rad_at(atan2(q0.z, q0.x), 0.0) - r0;
    let cov = clamp(edge / max(fwidth(r0), 1e-4) + 0.5, 0.0, 1.0);
    if (cov <= 0.0) {
        discard;
    }
    let rd = normalize(w - view.world_position);
    let dq = vec3<f32>(rd.x, max(-rd.y, 0.02), rd.z);
    let dm = param(1u).z;
    let t_end = dm / dq.y;
    var t_prev = 0.0;
    var t_hit = t_end;
    var wall = false;
    for (var i = 1; i <= 12; i++) {
        let t = t_end * pow(f32(i) / 12.0, 1.5);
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
    let b = param(2u);
    let vc = param(3u);
    let heat = b.x;
    let intensity = b.z;
    let time = b.w;
    let tint = param(4u).rgb;
    let tm = mix(560.0, b.y, heat);
    let s = clamp(q.y / dm, 0.0, 1.0);
    var glow = vec3<f32>(0.0);
    var col = vec3<f32>(0.0);
    if (wall) {
        let a = atan2(q.z, q.x);
        let r = length(q.xz);
        let e = 0.02;
        let ga = (rad_at(a + e, q.y) - rad_at(a - e, q.y)) / (2.0 * e * max(r, 0.05));
        let gz = (rad_at(a, q.y + e) - rad_at(a, q.y - e)) / (2.0 * e);
        let rad = q.xz / max(r, 1e-4);
        let tan2 = vec2<f32>(-rad.y, rad.x);
        let n_w = normalize(vec3<f32>(-rad.x + tan2.x * ga, -gz, -rad.y + tan2.y * ga));
        let nz = noise3v(vec3<f32>(a * 1.3, q.y * 1.4, vc.y));
        let nf = noise3v(vec3<f32>(a * 4.1, q.y * 4.0, vc.y + 0.5));
        let strata = 0.55 + 0.9 * nz.r * (0.75 + 0.5 * sin(q.y * 45.0 + nz.g * 9.0));
        let albedo = vec3<f32>(0.05, 0.043, 0.038) * strata;
        let lm = magma_l(tm) * tint * intensity * (0.25 + 0.75 * pow(s, 1.3)) * (0.7 + 0.3 * max(-n_w.y, 0.0));
        glow = albedo * lm * 5.0;
        let vein = (1.0 - sstep(0.0, 0.035, abs(nf.r - 0.5))) * sstep(0.15, 0.6, nz.g);
        let tr = mix(450.0, tm * 0.95, pow(s, 1.3) * (0.85 + 0.3 * nf.g)) + vein * 380.0 * heat * (0.3 + 0.7 * s);
        glow += magma_l(tr) * tint * intensity * 0.6;
        let sun = fx.sun_color.rgb * 3183.0 * max(dot(n_w, normalize(fx.sun_dir.xyz)), 0.0);
        col = albedo * (fx.ambient.rgb * 500.0 * (1.0 - s) * 1.4 + sun * (1.0 - sstep(0.0, 0.3, s))) * view.exposure;
    } else {
        // magma: plates carried outward from the upwelling, bright seams between, churning
        let r = length(q.xz);
        let mq = vec3<f32>(q.xz * 2.4 - (q.xz / max(r, 1e-3)) * time * 0.22, time * 0.05 + vc.y);
        let n1 = noise3v(mq);
        let n2 = noise3v(mq * 2.3 + 0.41);
        let seam = 1.0 - sstep(0.08, 0.3, n1.g * 0.75 + n2.g * 0.25);
        let crust = sstep(0.45, 0.62, n1.r + 0.2 * (n2.r - 0.5)) * (0.6 + 0.4 * vc.z);
        let up = vc.x * exp(-r * r / max(param(1u).x * param(1u).x * 0.18, 1e-4));
        var t = tm * mix(1.0, 0.7, crust * (1.0 - seam) * (1.0 - up)) * (1.0 + 0.12 * seam + 0.1 * up);
        t *= mix(1.0, 0.78, vc.z * (1.0 - seam));
        glow = magma_l(t) * tint * intensity * (1.1 + 0.4 * sin(time * 3.0 + n1.b * 12.0) * seam);
    }
    let path = 1.0 - exp(-t_hit * 1.6);
    glow += magma_l(tm) * tint * intensity * vc.w * 0.7 * path * (0.5 + 0.5 * s);
    let rgb = col + emit(glow);
    return vec4<f32>(rgb * cov, cov);
}
