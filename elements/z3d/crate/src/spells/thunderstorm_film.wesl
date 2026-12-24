// Thunderstorm's wet film (after Ultra Elements' thunderstorm.glsl.js FILM_FRAG): a disc over the
// floor showing what the rained-on floor shows. The bright sky's reflection comes out (the deck
// is in the way), the deck goes in, and rain rings shake everything the wet floor shows.
// params[11]: amount, ripple strength, reflection gain. params[12]: the ground field's rect.
// params[13]: its resolution, the disc's centre x, z and radius. Texture: the ground field.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;
import z3d_engine::vfx::scene;
import z3d_engine::vfx::ground_field;
import super::thunderstorm_sky;

// One drop per cell at a time, each on its own clock: a ring and two crests behind it.
fn ripple_layer(p: vec2<f32>, cell: f32, seed: f32) -> vec2<f32> {
    let g = p / cell;
    let id = floor(g);
    let q = g - id - 0.5;
    let h = fx::hash33(vec3<f32>(id, seed));
    let ph = fract(fx::time() * (0.8 + 0.8 * h.z) + h.x * 7.0);
    let size = 0.45 + 0.55 * h.y * h.y;
    let d = q - (h.xy - 0.5) * 0.36;
    let r = length(d);
    let e = (r - ph * 0.44 * size) * 30.0 / size;
    return d / max(r, 1e-3) * sin(e) * exp(-e * e * 0.13) * (1.0 - ph) * (1.0 - ph) * step(0.3, h.z) * size;
}

// The deck overhead, as a mirror sees it: dark, the flashes glowing through its billows.
fn deck_mirror(p: vec3<f32>, r: vec3<f32>) -> vec3<f32> {
    let d4 = thunderstorm_sky::deck();
    let c = thunderstorm_sky::cell();
    let h = p + r * ((d4.x - p.y) / max(r.y, 0.05));
    let n = fx::noise3(vec3<f32>(h.x - c.x, 0.3, h.z - c.y) * 0.03);
    let all = thunderstorm_sky::flash_slot(0u).w + thunderstorm_sky::flash_slot(1u).w + thunderstorm_sky::flash_slot(2u).w + thunderstorm_sky::flash_slot(3u).w;
    return thunderstorm_sky::cloud_col() * (thunderstorm_sky::amb0() * mix(0.03, 0.16, n) + (thunderstorm_sky::flash_at(h) + thunderstorm_sky::flash_col() * all * 0.05) * (0.3 + 1.4 * n));
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let film = fx::param(11u);
    let disc = fx::param(13u);
    // Fades out towards the disc's rim, so the film has no edge.
    let mask = film.x * (1.0 - thunderstorm_sky::ss(0.6, 1.0, length(mesh.world_position.xz - disc.yz) / max(disc.w, 1.0)));
    if (mask < 0.004 || !scene::has_scene_color()) {
        discard;
    }
    let w = mesh.world_position.xyz;
    let p = w.xz;
    let rect = fx::param(12u);
    let gn = max(fx::param(13u).x, 1.0);
    let wet = fx::texture_at(ground_field::field_uv_a(ground_field::ground_uv(p, rect), gn)).z;
    let soak = thunderstorm_sky::ss(0.02, 0.25, wet);
    let vz = scene::view_z(w);
    let px = 2.0 * vz / (view.clip_from_view[1][1] * view.viewport.w);
    let nl = fx::noise3(vec3<f32>(p.x, 0.17, p.y) * 0.05);
    let puddle = thunderstorm_sky::ss(0.34, 0.62, wet * 0.55 + nl * 0.75 - 0.05);
    // Ripples, each layer gone before its rings shrink under the pixel grid.
    var sl = ripple_layer(p, 0.46, 3.0) * (1.0 - thunderstorm_sky::ss(0.01, 0.024, px));
    sl += ripple_layer(p + 0.31, 0.29, 11.0) * (1.0 - thunderstorm_sky::ss(0.006, 0.014, px));
    sl *= film.y * thunderstorm_sky::rain().x * mix(0.35, 1.0, puddle) * soak;
    let n = normalize(vec3<f32>(-sl.x, 1.0, -sl.y));
    let v = normalize(view.world_position - w);
    // The floor shown through the shaking film, checked against depth at object edges.
    let uv0 = scene::screen_uv(mesh.position);
    var uv = uv0 + sl * 0.012;
    if (scene::has_scene_depth()) {
        let z1 = scene::scene_view_z(vec4<f32>(uv * view.viewport.zw + view.viewport.xy, mesh.position.zw));
        uv = mix(uv0, uv, thunderstorm_sky::ss(vz - 0.3, vz + 0.3, z1));
    }
    var col = scene::scene_color(uv);
    // Take the bright sky reflection out and put the deck in.
    let rough = mix(0.22, mix(0.2, 0.05, puddle), soak);
    let nv0 = max(v.y, 1e-3);
    let f0 = scene::fresnel_rough(nv0, 0.04, rough);
    let r0 = reflect(-v, vec3<f32>(0.0, 1.0, 0.0));
    let sky = scene::env_reflect(r0, 0.12) * f0;
    col = max(col - sky * 1.5, col * 0.05);
    col = mix(col, vec3<f32>(dot(col, vec3<f32>(0.3, 0.6, 0.1))) * vec3<f32>(0.92, 0.98, 1.1), 0.75);
    let r = reflect(-v, n);
    let f = scene::fresnel_rough(max(dot(n, v), 0.0), 0.03, rough) * mix(0.25, mix(0.55, 1.0, puddle), soak);
    if (f * film.z > 0.004) {
        col += deck_mirror(w, r) * f * film.z * thunderstorm_sky::lit_scale() * view.exposure;
    }
    return vec4<f32>(col * mask, mask);
}
