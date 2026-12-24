// Photon beams (after threejs-vfx's PhotonBeamMaterial.js): a lattice of thin gaussian beams in
// one draw. A beam isn't a surface: what a pixel shows is the closed-form line integral of a
// gaussian tube along the view ray (an error function), so where two beams cross the two sharp
// maxima add into a point of light with nothing drawn at the node. The hull is only a bound,
// drawn from its back faces with no depth test; the integral stops at the scene's depth itself.
//
// Per vertex: position on a capped unit cylinder (radius 1, height 1, centred);
// a.x = the beam's index. Every beam is placed here from three node counts.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::scene_view_z;
import z3d_pack_spellbook::shaders::noise::hash11;
import z3d_pack_spellbook::shaders::common::glow;

const TAU: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // The beam's start, in the world.
    @location(1) origin: vec3<f32>,
    // Along the beam.
    @location(2) dir: vec3<f32>,
    // Metres along the beam that are drawn: (from, to).
    @location(3) span: vec2<f32>,
    // x: its amplitude 0..1, y: its full length.
    @location(4) beam: vec2<f32>,
}

// Node i of n, -1..1 across the lattice; a single node sits in the middle.
fn lat_coord(i: f32, n: f32) -> f32 {
    if (n > 1.5) {
        return (i / (n - 1.0)) * 2.0 - 1.0;
    }
    return 0.0;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let index = v.a.x;
    let gx = max(floor(u_grid().x + 0.5), 1.0);
    let gy = max(floor(u_grid().y + 0.5), 1.0);
    let gz = max(floor(u_grid().z + 0.5), 1.0);
    let n_across = gy * gz;
    let n_up = gx * gz;
    let n_down = gx * gy;

    // Past the lattice's beams: off screen.
    if (index > n_across + n_up + n_down - 0.5) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }

    // The lattice's own frame.
    let cs = cos(u_spin());
    let sn = sin(u_spin());
    let ex = normalize(u_side() * cs + u_along() * sn);
    let ez = normalize(u_along() * cs - u_side() * sn);
    let ey = u_up();
    let mid = u_anchor() + ey * u_lift() + vec3<f32>(0.0, floor_height(), 0.0);

    // Which beam this is: three families of plane-grids back to back.
    var dir_v: vec3<f32>;
    var off: vec3<f32>;
    var reach: f32;
    if (index < n_across - 0.5) {
        let j = floor(index / gz);
        let k = index - j * gz;
        dir_v = ex;
        reach = u_span().x + u_overhang();
        off = ey * (lat_coord(j, gy) * u_span().y) + ez * (lat_coord(k, gz) * u_span().z);
    } else if (index < n_across + n_up - 0.5) {
        let slot = index - n_across;
        let i = floor(slot / gz);
        let k = slot - i * gz;
        dir_v = ey;
        reach = u_span().y + u_overhang();
        off = ex * (lat_coord(i, gx) * u_span().x) + ez * (lat_coord(k, gz) * u_span().z);
    } else {
        let slot = index - n_across - n_up;
        let i = floor(slot / gy);
        let j = slot - i * gy;
        dir_v = ez;
        reach = u_span().z + u_overhang();
        off = ex * (lat_coord(i, gx) * u_span().x) + ey * (lat_coord(j, gy) * u_span().y);
    }

    let len = max(2.0 * reach, 0.02);
    let origin = mid + off - dir_v * reach;

    // How much of it is drawn (from its middle out), and how bright.
    let dice = hash11(index * 1.7 + u_seed());
    let threshold = dice * u_stagger();
    let grow = clamp((u_assemble() - threshold) / max(1.0 - u_stagger(), 1e-3), 0.0, 1.0);
    let near_end = (0.5 - 0.5 * grow) * len;
    let far_end = (0.5 + 0.5 * grow) * len;

    let breath = 1.0 - u_flicker() * 0.5 * (1.0 - cos(time() * u_flicker_speed() * TAU + dice * TAU));
    let amp = u_fade() * breath * grow;

    if (amp <= 0.002 || far_end - near_end < 1e-4) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }

    o.origin = origin;
    o.dir = dir_v;
    o.span = vec2<f32>(near_end, far_end);
    o.beam = vec2<f32>(amp, len);

    // The bound: enough of the gaussian's tail that clipping it can't be seen.
    let rad = u_radius() * max(u_halo_scale(), 1.0) * u_hull_pad();
    let h = v.position.y + 0.5;
    let along = mix(near_end, far_end, h);
    var up_ref = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(dot(dir_v, vec3<f32>(0.0, 1.0, 0.0))) > 0.95) {
        up_ref = vec3<f32>(1.0, 0.0, 0.0);
    }
    let perp_a = normalize(cross(up_ref, dir_v));
    let perp_b = cross(dir_v, perp_a);
    let world = origin + dir_v * along + (perp_a * v.position.x + perp_b * v.position.z) * rad;

    o.world = world;
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

// Winitzki's approximation to erf.
fn erf_approx(x: f32) -> f32 {
    let ax = abs(x);
    let x2 = ax * ax;
    let t = (1.2732395447 + 0.147 * x2) / (1.0 + 0.147 * x2);
    return sign(x) * sqrt(1.0 - exp(-x2 * t));
}

// The integral of a gaussian tube of width sigma along the ray from s0 to s1, where the squared
// distance to the axis is qa s^2 + 2 qb s + qc. 0.8862269255 is sqrt(pi) / 2. qa -> 0 is the eye
// looking straight down the beam.
fn gauss_line(qa: f32, qb: f32, qc: f32, s0: f32, s1: f32, sigma: f32) -> f32 {
    let inv = 1.0 / max(sigma, 1e-4);
    if (qa < 1e-8) {
        return (s1 - s0) * exp(-qc * inv * inv);
    }
    let root_a = sqrt(qa);
    let sm = -qb / qa;
    let floor_sq = max(qc - qb * qb / qa, 0.0);
    let scale = sigma * 0.8862269255 / root_a;
    let hi = erf_approx(root_a * (s1 - sm) * inv);
    let lo = erf_approx(root_a * (s0 - sm) * inv);
    return exp(-floor_sq * inv * inv) * scale * (hi - lo);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let amp = in.beam.x;
    let len = in.beam.y;
    if (amp <= 0.002) {
        discard;
    }

    let ro = view.world_position;
    let rd = normalize(in.world - ro);

    let axis = in.dir;
    let rel = ro - in.origin;
    let a0 = dot(rel, axis);
    let ad = dot(rd, axis);

    // The drawn part of the beam, as a range along the ray.
    var s_near = 0.0;
    var s_far = 1e6;
    if (abs(ad) > 1e-5) {
        let s1 = (in.span.x - a0) / ad;
        let s2 = (in.span.y - a0) / ad;
        s_near = min(s1, s2);
        s_far = max(s1, s2);
    } else if (a0 < in.span.x || a0 > in.span.y) {
        discard;
    }

    // And how far the ray may go before something opaque stops it.
    let ahead = -(view.view_from_world * vec4<f32>(rd, 0.0)).z;
    var s_scene = 1e6;
    if (abs(ahead) > 1e-4) {
        s_scene = scene_view_z(in.clip) / ahead;
    }
    if (s_scene < 0.0) {
        s_scene = 1e6;
    }

    s_near = max(s_near, 0.0);
    s_far = min(s_far, s_scene);
    if (s_far <= s_near) {
        discard;
    }

    // The quadratic.
    let perp_rel = rel - axis * a0;
    let perp_ray = rd - axis * ad;
    let qa = dot(perp_ray, perp_ray);
    let qb = dot(perp_ray, perp_rel);
    let qc = dot(perp_rel, perp_rel);

    let sigma_core = max(u_radius(), 1e-3);
    let sigma_halo = sigma_core * max(u_halo_scale(), 1.0);
    let core = gauss_line(qa, qb, qc, s_near, s_far, sigma_core);
    let halo = gauss_line(qa, qb, qc, s_near, s_far, sigma_halo);
    if (core + halo < 1e-5) {
        discard;
    }

    // Where along the beam this pixel looks: the closest approach, kept in the drawn range.
    var s_mid = (s_near + s_far) * 0.5;
    if (qa > 1e-8) {
        s_mid = clamp(-qb / qa, s_near, s_far);
    }
    let an = clamp((a0 + s_mid * ad) / max(len, 1e-4), 0.0, 1.0);

    let taper = smoothstep(0.0, max(u_end_taper(), 1e-3), an) * smoothstep(0.0, max(u_end_taper(), 1e-3), 1.0 - an);
    let dp = (an - u_pulse_at()) / max(u_pulse_width(), 1e-3);
    let pulse = 1.0 + u_pulse() * exp(-dp * dp);

    let end_mix = clamp(abs(an - 0.5) * 2.0, 0.0, 1.0) * clamp(u_end_tint(), 0.0, 1.0);
    let tint = mix(u_color_core(), u_color_end(), end_mix);

    var rgb = tint * (core * u_core_gain()) + u_color_halo() * (halo * u_halo_gain());
    rgb *= u_density() * taper * pulse * amp * u_intensity() * u_shader_intensity();

    if (max(max(rgb.r, rgb.g), rgb.b) < 0.003) {
        discard;
    }

    // Added once: two beams crossing are exactly the sum of two beams.
    return vec4<f32>(glow(rgb * u_global_glow()), 0.0);
}
