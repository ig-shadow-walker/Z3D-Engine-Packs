// A portal's outer glow (after Ultra Elements' Portal RING_FRAG): plasma filaments off the rim and
// space dragged round it. params[0..5] as the surface's.

import bevy_pbr::render::forward_io::VertexOutput;
import z3d_engine::vfx::fx;
import z3d_engine::vfx::scene;

// The portal's rim (after Ultra Elements' EDGE_GLSL; the same in the surface and the ring).

// The rim's radius at angle a (radius units).
fn portal_edge(a: f32, seed: f32, instab: f32) -> f32 {
    let t = fx::time();
    let e = 1.0 + 0.022 * sin(a * 5.0 + t * 3.7 + seed) + 0.016 * sin(a * 11.0 - t * 6.1 + seed * 2.0)
        + 0.05 * (fx::noise3(vec3<f32>(cos(a) * 0.3, sin(a) * 0.3, t * 0.22 + seed * 0.013)) - 0.5);
    return e + instab * (0.07 * sin(a * 3.0 + t * 23.0) + 0.05 * sin(a * 7.0 - t * 31.0));
}

// Approximate signed distance (radius units) to the rim; x: distance, y: angle, z: ellipse radius.
fn portal_dist(q: vec2<f32>, ox: f32, seed: f32, instab: f32) -> vec3<f32> {
    let qe = vec2<f32>(q.x / ox, q.y);
    let re = length(qe);
    let a = atan2(qe.y, qe.x);
    let g = length(vec2<f32>(q.x / (ox * ox), q.y)) / max(re, 1e-4);
    return vec3<f32>((re - portal_edge(a, seed, instab)) / max(g, 1e-4), a, re);
}

// A world point in the portal's plane, in radius units along its right and up axes.
fn portal_q(w: vec3<f32>) -> vec2<f32> {
    let c = fx::param(0u);
    let n = fx::param(1u).xyz;
    let u = fx::param(2u).xyz;
    let v = cross(n, u);
    return vec2<f32>(dot(w - c.xyz, u), dot(w - c.xyz, v)) / max(c.w, 1e-4);
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let c = fx::param(0u);
    let n4 = fx::param(1u);
    let u = fx::param(2u).xyz;
    let look = fx::param(3u);
    let look2 = fx::param(4u);
    let rim = fx::param(5u).rgb;
    let t = fx::time();
    let w = mesh.world_position.xyz;
    let vq = portal_q(w);
    let ox = max(n4.w, 0.03);
    let pd = portal_dist(vq, ox, look.w, look2.w);
    let dm = pd.x * c.w;
    let a = pd.y;
    let re = pd.z;
    let ad = abs(dm);
    let out_ = step(0.0, dm);
    var fil = fx::noise3(vec3<f32>(cos(a) * 0.4 + t * 0.03, sin(a) * 0.4, dm * 0.5 - t * 0.5 + look.w * 0.01));
    fil = pow(clamp(fil * 1.7 - 0.45, 0.0, 1.0), 3.0);
    let e = rim * look.z * (exp(-ad / 0.035) * 2.2 + out_ * (exp(-dm / 0.16) * 0.7 + fil * exp(-dm / 0.25) * 4.0));
    // Space dragged round the rim.
    let n = n4.xyz;
    let v = cross(n, u);
    let qe = vec2<f32>(vq.x / ox, vq.y);
    let tg = vec2<f32>(-qe.y, qe.x) / max(re, 1e-3);
    let reach = exp(-ad / 0.35) * smoothstep(-0.25, 0.0, dm);
    let amt = look2.x * reach * c.w;
    let o = scene::world_to_uv(c.xyz);
    let ju = (scene::world_to_uv(c.xyz + u * 0.1) - o) * 10.0;
    let jv = (scene::world_to_uv(c.xyz + v * 0.1) - o) * 10.0;
    let dist = (ju * tg.x + jv * tg.y) * amt;
    let s = scene::soft_fade(mesh.position, scene::view_z(w), 0.15);
    // The scene this reads was taken before the portal's surface drew (both read it), so the bend
    // stays outside the rim; the glow adds everywhere.
    let cover = clamp(reach * 3.0, 0.0, 1.0) * s * smoothstep(0.0, 0.02, dm);
    let uv0 = scene::screen_uv(mesh.position);
    let behind = scene::scene_color(clamp(uv0 + dist * s, vec2<f32>(0.0), vec2<f32>(1.0)));
    return vec4<f32>(behind * cover + fx::emit(e * s), cover);
}
