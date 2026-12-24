// Cauchy-Poisson rings on a puddle, after Ultra Elements' water.js: a floor decal that tilts what
// the floor already shows. Stationary phase of the impulse response with deep-water dispersion,
// phase = g t^2 / (4 r), so the rings run outward accelerating, tight inside and wide at the front.
// Only where the ground field is wet. params: 0 (x, z, age s, amplitude), 1 the ground field's
// rect, 2.x its texels across. The shape's second texture is the ground field.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;
import z3d_engine::vfx::scene;
import z3d_engine::vfx::ground_field as gf;
import z3d_engine::vfx::water_shade as ws;

const G: f32 = 9.81;

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let ring = fx::fx.params[0];
    let pw = mesh.world_position.xyz;
    let guv = gf::ground_uv(pw.xz, fx::fx.params[1]);
    let wet = textureSampleLevel(fx::shape_texture2, fx::shape_sampler2, gf::field_uv_a(guv, fx::fx.params[2].x), 0.0).z;
    let mask = ss(0.22, 0.6, wet);
    if (mask <= 0.0) {
        discard;
    }
    let d = pw.xz - ring.xy;
    let r = max(length(d), 0.03);
    // one time scale stands in for mm-deep capillary-gravity dispersion
    let t = ring.z * 0.62;
    let ph = G * t * t / (4.0 * r);
    let k = ph / r;
    let view_z = scene::view_z(pw);
    let px = 2.0 * view_z / (view.clip_from_view[1][1] * view.viewport.w);
    let lam = 6.2831853 / max(k, 1e-3);
    // drop the short inner waves (alias and damp first) and everything ahead of the front
    let keep = ss(3.0 * px, 8.0 * px, lam) * ss(0.015, 0.05, lam) * ss(0.4, 2.2, ph);
    let slope = ring.w * exp(-ring.z / 1.1) * keep * sin(ph);
    if (abs(slope) * mask < 0.003) {
        discard;
    }
    let rd = d / r;
    let n = normalize(vec3<f32>(-rd.x * slope, 1.0, -rd.y * slope));
    let v = normalize(fx::camera_position() - pw);
    // the tilted film moves what the floor shows
    let uv = scene::world_to_uv(pw + vec3<f32>(rd.x, 0.0, rd.y) * slope * 0.35);
    var col = scene::scene_color(clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999)));
    // crests catch the sky and the sun
    let f = scene::fresnel(max(dot(n, v), 0.0), 0.02);
    col += fx::emit(max(ws::env(reflect(-v, n), 0.05) - ws::env(reflect(-v, vec3<f32>(0.0, 1.0, 0.0)), 0.05), vec3<f32>(0.0)) * f * 2.0);
    let nh = max(dot(n, normalize(ws::sun_dir() + v)), 0.0);
    col += fx::emit(ws::sun_color() * pow(nh, 600.0) * 4.0 * step(0.0, ws::sun_dir().y));
    let a = mask * clamp(abs(slope) * 40.0, 0.0, 1.0);
    return vec4<f32>(col * a, a);
}
