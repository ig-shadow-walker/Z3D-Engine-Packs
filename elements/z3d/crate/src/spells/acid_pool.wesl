// Acid's standing liquid (acid.rs, after Ultra Elements' acid.js POOL_FRAG): a layer over the floor
// where the ground field holds acid, shaped by noise into a pool with rounded fingers and stranded
// beads. A meniscus, a murky Beer-Lambert body over the refracted floor, drifting luminous veins, a
// two-scale froth where it touches what stands in it and along its eating front, a damp dark etch
// round it.
// params[0]: centre x, z, radius (m), liquid 0..1. [1]: reaction 0..1, -, corrosion 0..2, seed.
// [2]: glow rgb. [3]: reaction glow rgb. [4]: absorption rgb (1/m). [5]: the ground field's rect.
// [6]: x the field's texels across. [7..10]: what stands in it (x, z, radius, on).
// Textures: the ground field (A over B) and the stone noise.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;
import z3d_engine::vfx::scene;
import z3d_engine::vfx::ground_field;

fn acid_at(xz: vec2<f32>) -> f32 {
    let n = fx::param(6u).x;
    let uv = ground_field::field_uv_b(ground_field::ground_uv(xz, fx::param(5u)), n);
    return textureSampleLevel(fx::shape_texture, fx::shape_sampler, uv, 0.0).y;
}

struct Froth {
    cov: f32,
    nb: vec3<f32>,
}

fn froth(p: vec2<f32>, cell: f32, dens: f32, rate: f32) -> Froth {
    let g = p / cell;
    let i0 = floor(g);
    var best = 9.0;
    var f: Froth;
    f.cov = 0.0;
    f.nb = vec3<f32>(0.0, 1.0, 0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = i0 + vec2<f32>(f32(x), f32(y));
            let hh = fx::hash33(vec3<f32>(c, cell * 97.0));
            if (hh.z > dens) {
                continue;
            }
            let life = fract(hh.x * 7.31 + fx::time() * rate * (0.5 + hh.y));
            let rad = max((0.3 + 0.45 * hh.y) * sqrt(life), 1e-4);
            let o = g - c - 0.5 - (hh.yx - 0.5) * 0.6;
            let l = length(o);
            let d = l / rad;
            if (d < 1.0 && l < best) {
                best = l;
                f.nb = vec3<f32>(o.x / rad, sqrt(1.0 - d * d), o.y / rad);
                f.cov = 1.0 - smoothstep(0.8, 1.0, d);
            }
        }
    }
    return f;
}

fn d_ggx(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (fx::PI * d * d);
}

fn v_smith(nv: f32, nl: f32, a: f32) -> f32 {
    return 0.5 / max(mix(2.0 * nl * nv, nl + nv, a), 1e-5);
}

fn sdf_capsule_y(p: vec3<f32>, base: vec3<f32>, r: f32) -> f32 {
    let a = base;
    let b = base + vec3<f32>(0.0, 1.6, 0.0);
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - r;
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let w = mesh.world_position.xyz;
    let xz = w.xz;
    let pa = fx::param(0u);
    let pb = fx::param(1u);
    let e = vec2<f32>(0.07, -0.07);
    let ac = min(0.25 * (acid_at(xz + e.xx) + acid_at(xz + e.xy) + acid_at(xz + e.yx) + acid_at(xz + e.yy)), 1.6);
    let sd = vec2<f32>(pb.w, pb.w * 1.7);
    let big = textureSample(fx::shape_texture2, fx::shape_sampler2, xz * 0.19 + sd).r;
    let fine = textureSample(fx::shape_texture2, fx::shape_sampler2, xz * 0.8 + sd.yx).a;
    let clump_n = textureSample(fx::shape_texture2, fx::shape_sampler2, xz * 0.6 + sd * 1.3).g;
    let rad = length(xz - pa.xy) / pa.z;
    let h = ac * 1.3 * pa.w - 0.45 + (big - 0.5) * 1.1 + (fine - 0.5) * 0.15 - smoothstep(0.7, 1.0, rad) * 2.0;
    let depth = 0.004 + 0.016 * smoothstep(0.0, 0.5, h);
    let fw = max(fwidth(h), 1e-4);
    let dx = dpdx(xz);
    let dy = dpdy(xz);
    let hx = dpdx(depth);
    let hy = dpdy(depth);
    let det = dx.x * dy.y - dx.y * dy.x;
    var g = vec2<f32>(0.0);
    if (abs(det) > 1e-14) {
        g = vec2<f32>(hx * dy.y - hy * dx.y, hy * dx.x - hx * dy.x) / det;
    }
    let pxw = max(length(dx), length(dy));
    let cov = smoothstep(-fw, fw, h);
    let etch = smoothstep(-0.5, -0.03, h) * smoothstep(0.03, 0.15, ac) * min(pb.z, 1.0);
    if (cov <= 0.0 && etch <= 0.004) {
        discard;
    }

    let v = normalize(view.world_position - w);
    let under = scene::scene_color(scene::screen_uv(mesh.position));
    let damp = etch * smoothstep(-0.55, -0.05, h + (big - 0.5) * 0.3);
    var col = under * mix(vec3<f32>(1.0), vec3<f32>(0.5, 0.45, 0.36), damp);
    let wet = smoothstep(-0.15, 0.0, h);
    col += fx::emit(scene::env_reflect(reflect(-v, vec3<f32>(0.0, 1.0, 0.0)), 0.15)) * scene::fresnel(v.y, 0.03) * wet * 0.8;
    var alpha = etch * 0.92;

    if (cov > 0.0) {
        var contact = 0.0;
        for (var i = 7u; i < 11u; i++) {
            let o = fx::param(i);
            if (o.w > 0.5) {
                let d = sdf_capsule_y(vec3<f32>(xz.x, 0.0, xz.y), vec3<f32>(o.x, o.z, o.y), o.z);
                contact = max(contact, 1.0 - smoothstep(-0.05, 0.35, d));
            }
        }
        let react = pb.x;
        let boil = clamp(contact * 1.3 + 0.3 * smoothstep(0.5, 1.2, ac) - 0.1, 0.0, 1.0) * react;
        let rq = vec3<f32>(xz * 1.1, fx::time() * 0.3);
        let rip = vec2<f32>(fx::noise3(rq), fx::noise3(rq + vec3<f32>(0.37, 0.61, 0.0))) - 0.5;
        g = clamp(g * 3.0, vec2<f32>(-2.5), vec2<f32>(2.5)) + rip * (0.08 + 0.9 * boil) * (1.0 - smoothstep(0.004, 0.03, pxw));
        let n = normalize(vec3<f32>(-g.x, 1.0, -g.y));
        let nov = max(dot(n, v), 1e-3);
        let f = scene::fresnel(nov, 0.025);
        let refl = scene::env_reflect(reflect(-v, n), 0.05);
        let sun = fx::fx.sun_dir.xyz;
        let hv = normalize(sun + v);
        let nol = max(dot(n, sun), 0.0);
        let spec = fx::sun_light() * (fx::PI * d_ggx(max(dot(n, hv), 0.0), 0.02) * v_smith(nov, nol, 0.02) * nol * scene::fresnel(dot(v, hv), 0.025));
        let floor_c = scene::scene_refract(mesh.position, w, n, v, 1.36, depth * 8.0).rgb;
        let path = depth * (1.0 + 1.0 / max(nov, 0.2));
        let tr = exp(-(fx::param(4u).rgb + 50.0) * path);
        let ambient = fx::sky_light();
        let murk = (ambient * 1.2 + fx::sun_light() * max(sun.y, 0.0) * 0.2) * vec3<f32>(0.06, 0.075, 0.025);
        let body = floor_c * tr + fx::emit(murk) * (1.0 - tr);
        let fine_flow = (fx::noise3(vec3<f32>(xz * 3.4 + sd, fx::time() * 0.12)) - 0.5) * (1.0 - smoothstep(0.003, 0.012, pxw));
        let sw = fx::noise3(vec3<f32>(xz * 0.45 + sd, fx::time() * 0.035)) * 0.6 + fx::noise3(vec3<f32>(xz * 1.3 + sd.yx, fx::time() * 0.06 + 0.5)) * 0.4 + fine_flow * 0.3;
        let vein = smoothstep(0.3, 0.8, sw);
        let deep = 1.0 - exp(-depth * 110.0);
        let glow = fx::param(2u).rgb;
        let hot = fx::param(3u).rgb;
        let own = mix(glow, hot, 0.2 + 0.5 * boil) * deep * (0.15 + 0.85 * vein * vein) * (0.4 + 0.6 * react + 0.8 * boil) * 0.7;
        var liq = mix(body, fx::emit(refl), f) + fx::emit(spec + own);

        let clump = smoothstep(0.38, 0.62, clump_n);
        let foam_w = clamp(boil * 1.3 * (0.35 + 0.65 * clump) + (1.0 - smoothstep(0.0, 0.08, h)) * 0.3 * react * clump, 0.0, 1.0);
        if (foam_w > 0.02) {
            let f1 = froth(xz, 0.034, foam_w * 0.6, 0.8);
            let f2 = froth(xz + 0.37, 0.012, foam_w * 0.9, 1.5);
            let s1 = smoothstep(1.5, 4.0, 0.034 / pxw);
            let s2 = smoothstep(1.5, 4.0, 0.012 / pxw);
            let one = f1.cov * s1 > 0.0;
            var fc = max(mix(foam_w * 0.3, f1.cov, s1), mix(foam_w * 0.45, f2.cov, s2));
            var sharp = s2;
            var nbm = f2.nb;
            var milk = mix(0.75, 0.45, s2);
            if (one) {
                fc = f1.cov;
                sharp = s1;
                nbm = f1.nb;
                milk = 0.12;
            }
            let nf = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), nbm, sharp * 0.9));
            let novf = max(dot(nf, v), 0.0);
            let rf = reflect(-v, nf);
            let milk_col = (ambient * 1.5 + fx::sun_light() * max(dot(nf, sun), 0.0) * 0.5) * vec3<f32>(0.6, 0.64, 0.48) + hot * (0.15 + 0.4 * boil);
            let ff = scene::fresnel(novf, 0.03);
            let foam = mix(liq * 0.9 + fx::emit(hot * 0.06), fx::emit(milk_col), milk) * (1.0 - ff) + fx::emit(scene::env_reflect(rf, 0.04)) * ff
                + fx::emit(fx::sun_light() * pow(max(dot(rf, sun), 0.0), 500.0) * 8.0 * sharp + hot * 0.35 * pow(1.0 - novf, 3.0) * sharp);
            liq = mix(liq, foam, fc);
        }
        col = mix(col, liq, cov);
        alpha = max(alpha, cov);
    }
    return vec4<f32>(col * alpha, alpha);
}
