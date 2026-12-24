// Meteor's boulder (after Ultra Elements' earth.js BOULDER_*): molten-crusted rock. A dark basalt
// crust, a paler ash skin on the lumps, cavities darker (baked into the vertex colour's g), a
// derivative bump; the seams (grooves baked into the colour's r) and a finer crazing glow at the
// blackbody colour of its heat, the face ramming the air hottest; a dull red halo round the seams.
// Lit by the sun and the sky here (an opaque effect shape).
//
// param(0): rock rgb (linear), heat 0..1
// param(1): xyz flight direction (0 when not flying)
// param(2..4): the world-to-object rows; param(5).x: seed

import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::forward_io::VertexOutput;
import z3d_engine::vfx::fx::{fx, param, emit, noise3v, blackbody};

fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// Lit like Bevy's PBR would light it: the sun (fx.sun_color is lux / 10 000) and the sky.
fn lit(albedo: vec3<f32>, n: vec3<f32>, v: vec3<f32>, rough: f32, ao: f32) -> vec3<f32> {
    let l = normalize(fx.sun_dir.xyz);
    let ndl = max(dot(n, l), 0.0);
    let h = normalize(l + v);
    let a = rough * rough;
    let nh = max(dot(n, h), 0.0);
    let d = nh * nh * (a * a - 1.0) + 1.0;
    let spec = 0.04 * a * a / (3.14159 * d * d) * 0.25;
    let sun = fx.sun_color.rgb * 3183.0 * ndl * (albedo * mix(0.5, 1.0, ao) + vec3<f32>(spec));
    let sky = fx.ambient.rgb * 500.0 * albedo * ao;
    return (sun + sky) * view.exposure;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let w = in.world_position.xyz;
    let obj = vec3<f32>(dot(param(2u).xyz, w) + param(2u).w, dot(param(3u).xyz, w) + param(3u).w, dot(param(4u).xyz, w) + param(4u).w);
    let v_crack = in.color.r;
    let v_ao = in.color.g;
    let o = obj + vec3<f32>(param(5u).x);
    let n_a = noise3v(o * 0.55);
    let n_b = noise3v(o * 2.1 + 0.37);
    // crazing: the fbm's zero set, about constant width in pixels
    let fv = fwidth(n_b.r);
    let cw = 0.016;
    let craze = (1.0 - smoothstep(cw, cw + fv * 1.5, abs(n_b.r - 0.5))) * cw / (cw + 0.75 * fv) * sstep(0.4, 0.65, n_a.g);
    // seams: open and hot in places, crusted over in others
    let seam = sstep(0.25, 0.9, v_crack) * sstep(0.3, 0.62, n_a.g + 0.25 * n_b.b);
    let g_glow = max(seam, craze * 0.3);
    let g_halo = sstep(0.0, 0.75, v_crack);
    let rock = param(0u).rgb;
    var crust = rock * (0.6 + 0.8 * n_b.g) * (0.8 + 0.4 * n_a.r);
    crust = mix(crust, vec3<f32>(0.15, 0.14, 0.13) * (0.75 + 0.5 * n_b.b), sstep(0.5, 0.8, n_a.b) * 0.5);
    crust *= mix(0.4, 1.0, v_ao);
    let albedo = crust * (1.0 - 0.85 * g_glow);
    let g_bump = n_b.r * 0.5 + n_b.a * 0.3 + n_a.r * 0.2 - g_glow * 0.3;
    let rough = clamp(mix(0.94, 0.45, g_glow) - 0.12 * n_b.b, 0.3, 1.0);

    // surface-gradient bump from screen derivatives
    var n = normalize(in.world_normal);
    let dpdx_p = dpdx(w);
    let dpdy_p = dpdy(w);
    let dhx = dpdx(g_bump);
    let dhy = dpdy(g_bump);
    let r1 = cross(dpdy_p, n);
    let r2 = cross(n, dpdx_p);
    let det = dot(dpdx_p, r1);
    n = normalize(abs(det) * n - sign(det) * (dhx * r1 + dhy * r2) * 0.035);

    let v = normalize(view.world_position - w);
    var col = lit(albedo, n, v, rough, v_ao);
    let h = param(0u).w;
    if (h > 0.001) {
        let lead = dot(n, param(1u).xyz);
        let hh = clamp(h * (1.0 + 0.55 * max(lead, 0.0) - 0.3 * max(-lead, 0.0)), 0.0, 1.2);
        let t = mix(800.0, 1420.0, hh);
        let th = t * 0.78;
        let r = pow(t / 1500.0, 4.0) * sstep(800.0, 1050.0, t);
        let rh = pow(th / 1500.0, 4.0) * sstep(720.0, 1050.0, th);
        col += emit(blackbody(t) * (r * 7.0 * g_glow) + blackbody(th) * (rh * 0.3 * g_halo));
    }
    return vec4<f32>(col, 1.0);
}
