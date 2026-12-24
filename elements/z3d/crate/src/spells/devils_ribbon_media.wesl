// Dust Devils' dust sheets, the dust: lit like the media particles (sun phase plus sky).
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, noise3v, hg_phase, PI, lit, sun_light, sky_light};
import z3d_engine::vfx::ribbon::RibbonOut;

fn devil_ss(e0: f32, e1: f32, x: f32) -> f32 {
    let k = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return k * k * (3.0 - 2.0 * k);
}

// Streaky dust flowing up the helix. x: alpha, y: the light's variation, z: distortion (m).
fn devil_shade(r: RibbonOut) -> vec3<f32> {
    let u = r.uv.x;
    let v = r.uv.y;
    let ends = devil_ss(0.0, 0.07, u) * (1.0 - devil_ss(0.7, 1.0, u)) * (1.0 - devil_ss(r.p3.z - 0.15, r.p3.z, u));
    let n = noise3v(vec3<f32>(u * 1.3 - time() * 0.42 + r.p0.w, v * 0.11 + r.p0.w * 0.7, u * 0.2 + r.p0.w * 0.31));
    let edge = exp(-2.2 * v * v);
    let body = 0.3 + 0.7 * devil_ss(0.3, 0.7, n.r + 0.25 * (edge - 0.5));
    let alpha = r.p3.w * edge * body * ends * (1.0 - 0.5 * u);
    let distortion = r.p0.y * v * exp(-3.0 * v * v) * 2.33 * ends * min(r.p3.w * 3.0, 1.0);
    return vec3<f32>(alpha, n.g, distortion);
}

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    let s = devil_shade(r);
    let foot = vec3<f32>(r.p0.x, 0.02, r.p0.z);
    let vd = normalize(view.world_position - foot - vec3<f32>(0.0, r.p1.x * r.uv.x, 0.0));
    let light = lit(sun_light() * hg_phase(dot(fx.sun_dir.xyz, -vd), 0.35) * 4.0 * PI * 0.6 + sky_light() * 1.4);
    let alpha = clamp(s.x * r.aa, 0.0, 1.0);
    return vec4<f32>(r.color * light * (0.8 + 0.3 * s.y) * alpha, alpha);
}
