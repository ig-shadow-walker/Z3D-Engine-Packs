// A portal's surface (after Ultra Elements' Portal SURF_FRAG): a dark spiral nebula while it opens
// and closes, clearing from the centre into a view out of its partner, a violet-black rim with a
// white-hot inner edge. The original renders the scene from the camera carried through the pair;
// here the view follows the camera's ray out of the partner and reads the frame where it lands.
//
// params[0..2]: this portal's frame (centre, radius; normal, opening; right axis).
// params[3]: clarity, ripple, rim gain, seed. params[4]: swirl, view twist, -, instability.
// params[5]: rim colour.
// params[6]: the partner's centre, how far its view looks. params[7]: its normal, radius.
// params[8]: its right axis.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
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
    let d = pd.x;
    let a = pd.y;
    let re = pd.z;
    if (d > 0.0) {
        discard;
    }
    let e = -d;
    let edge = re - d;

    // The membrane: a dark spiral nebula with a few stars.
    let rn = clamp(re / max(edge, 1e-3), 0.0, 1.0);
    let sw = a + 2.2 / (rn + 0.3) - t * 1.1;
    let neb = fx::fbm3(vec3<f32>(cos(sw) * rn * 0.45, sin(sw) * rn * 0.45, t * 0.06 + look.w * 0.01));
    var glow = rim * (0.05 * pow(neb, 2.2) + 0.12 * pow(neb, 6.0)) + vec3<f32>(0.002, 0.0, 0.004);
    glow += vec3<f32>(0.8, 0.85, 1.0) * step(0.993, fx::hash12(floor(vq * 70.0) + look.w)) * (0.4 + 0.4 * sin(t * 4.0 + vq.x * 30.0));
    var col = vec3<f32>(0.0);

    // The view: clears from the centre outwards with clarity. Space twists towards the rim and
    // rings ripple out from the stream's entry point.
    let reveal = smoothstep(0.0, 0.35, look.x * 1.35 - rn);
    if (reveal > 0.0) {
        let tw = look2.y * rn * rn * rn;
        let ct = cos(tw);
        let st = sin(tw);
        // GLSL's mat2(c, s, -s, c) * vq, column-major.
        var q = vec2<f32>(ct * vq.x - st * vq.y, st * vq.x + ct * vq.y);
        let rl = length(q);
        q += q / max(rl, 1e-3) * (look.y * 0.022 * sin(rl * 24.0 - t * 13.0) * exp(-rl * 2.2));
        // The camera's ray, carried through the pair (half a turn about the up axis) and on out
        // of the partner to what it looks at.
        let n = n4.xyz;
        let v = cross(n, u);
        let rd = normalize(w - view.world_position);
        let pc = fx::param(6u);
        let pn4 = fx::param(7u);
        let pu = fx::param(8u).xyz;
        let pn = pn4.xyz;
        let pv = cross(pn, pu);
        let at = pc.xyz + (pu * -q.x + pv * q.y) * pn4.w;
        let dir = pu * -dot(rd, u) + pv * dot(rd, v) + pn * -dot(rd, n);
        let uv = scene::world_to_uv(at + dir * pc.w);
        let inside = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);
        // Where that lands off the screen, the scene straight behind the surface instead.
        let seen = scene::scene_color(clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)));
        let through = scene::scene_color(scene::screen_uv(mesh.position));
        col = mix(through, seen, inside) * reveal;
        glow *= 1.0 - reveal;
    }
    // Rim: darkens to violet-black, then the white-hot inner edge.
    let em = e * c.w;
    let dark = smoothstep(0.02, 0.16, em);
    col *= dark;
    glow = mix(rim * 0.01, glow, dark);
    let crackle = 0.55 + 0.9 * fx::noise3(vec3<f32>(a * 0.5, t * 1.4, look.w * 0.02));
    glow += (rim * (exp(-em / 0.12) * 1.2) + mix(rim, vec3<f32>(1.0), 0.6) * exp(-em / 0.022) * 5.0) * crackle * look.z;
    return vec4<f32>(col + fx::emit(glow), 1.0);
}
