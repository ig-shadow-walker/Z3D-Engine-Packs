// Heat haze over fire (fire.js): a vertical camera-facing sheet that only bends the scene behind
// it. param(0): base xyz, half width m; param(1): height m, strength m (apparent displacement).
// The sheet is a 2 x 2 rectangle placed and turned towards the camera by the spell.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{param, time, noise3};
import z3d_engine::vfx::scene::{scene_color, has_scene_color, screen_uv, view_z};

fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let x = mesh.uv.x * 2.0 - 1.0;
    let h = 1.0 - mesh.uv.y;
    let m = (1.0 - x * x) * sstep(0.0, 0.08, h) * (1.0 - sstep(0.5, 1.0, h));
    let w = mesh.world_position.xyz;
    let np = vec3<f32>(w.x * 0.8, w.y * 0.28 - time() * 0.9, w.z * 0.8);
    let n = vec2<f32>(noise3(np), noise3(np.zxy * 1.3 + 0.37)) - 0.5;
    // screen uv per metre at this depth
    let per_m = 0.5 * vec2<f32>(view.clip_from_view[0][0], view.clip_from_view[1][1]) / max(view_z(w), 0.1);
    let off = n * (param(1u).y * m * m) * per_m;
    let a = clamp(m * 4.0, 0.0, 1.0);
    if (a <= 0.001 || !has_scene_color()) {
        discard;
    }
    let c = scene_color(screen_uv(mesh.position) + vec2<f32>(off.x, -off.y));
    return vec4<f32>(c * a, a);
}
