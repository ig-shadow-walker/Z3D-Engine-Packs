// Ball Lightning's corona (after Ultra Elements' ball-lightning.glsl.js): a camera-facing quad of
// glow round the ball, and ionised air shimmering just outside the shell (the scene behind it
// bent a little). params[0]: centre, radius. params[1]: extent (ball radii), intensity, shimmer
// (metres), time. params[3], params[4]: core, glow colours.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;
import z3d_engine::vfx::scene;

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let halo = fx::param(1u);
    let core_c = fx::param(3u).rgb;
    let glow_c = fx::param(4u).rgb;
    let uv = mesh.uv * 2.0 - 1.0;
    let r = length(uv);
    let rr = r * halo.x;
    let rim = 1.0 - ss(0.55, 1.0, r);
    let h = exp(-max(rr - 0.8, 0.0) * 2.0) * rim;
    let inner = exp(-rr * rr * 2.0);
    let world = mesh.world_position.xyz;
    let z = scene::view_z(world);
    let e = (glow_c * h + core_c * inner * 0.25) * (halo.y * 2.2) * scene::soft_fade(mesh.position, z, 0.35);
    // Ionised air shimmers just outside the shell.
    let ring = ss(0.8, 1.4, rr) * rim;
    let np = vec3<f32>(uv * 2.2, halo.w * 0.6);
    let dn = vec2<f32>(fx::noise3(np), fx::noise3(np.yxz + 0.37)) - 0.5;
    let per_m = 0.5 * vec2<f32>(view.clip_from_view[0][0], view.clip_from_view[1][1]) / max(z, 0.1);
    var bent = vec3<f32>(0.0);
    var a = 0.0;
    if (scene::has_scene_color() && ring > 0.0) {
        let suv = scene::screen_uv(mesh.position);
        bent = scene::scene_color(suv + dn * (halo.z * ring) * per_m) * ring;
        a = ring;
    }
    return vec4<f32>(bent + fx::emit(e), a);
}
