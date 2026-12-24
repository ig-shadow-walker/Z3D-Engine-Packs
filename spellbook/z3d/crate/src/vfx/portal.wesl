// A hole, not a decal (after threejs-vfx's vfx/Portal.js): a disc or a slit with a starfield
// behind it, drawn premultiplied so one fragment can be opaque black (the void covers the floor)
// or pure added light (the fracture rim) depending only on what it writes.
//
// The interior's three star shells and nebula are sampled where the view ray, carried on through
// the portal plane, lands at a depth behind it; u_parallax() scales that shift away from the
// honest 1. The aperture tears instead of scaling: u_open() is a threshold on the distance to the
// seam times a world-space noise, so the boundary is ragged, and ragged in the same places when
// it closes.
//
// The quad is built from u_anchor(), the plane's two axes (u_billboard() 1: the camera's) and
// u_size() in metres, all in cast space. u_write_depth() 1 keeps only the solid part of the hole
// (the shape then writes depth).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::noise::{hash11, hash21, hash13, fbm3, fbm4};
import z3d_pack_spellbook::shaders::common::glow;

const TAU: f32 = 6.28318530718;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Metres from the centre, in the portal plane.
    @location(1) local: vec2<f32>,
    // In cast space (the floor at 0).
    @location(2) world: vec3<f32>,
    @location(3) t: vec3<f32>,
    @location(4) b: vec3<f32>,
    @location(5) n: vec3<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var ax: vec3<f32>;
    var ay: vec3<f32>;
    if (u_billboard() > 0.5) {
        // The view matrix's rows are the camera's basis in the world.
        ax = vec3<f32>(view.view_from_world[0][0], view.view_from_world[1][0], view.view_from_world[2][0]);
        ay = vec3<f32>(view.view_from_world[0][1], view.view_from_world[1][1], view.view_from_world[2][1]);
    } else {
        ax = u_axis_x();
        ay = u_axis_y();
    }

    let ext = (v.uv - 0.5) * u_size();
    let world = u_anchor() + ax * ext.x + ay * ext.y;

    var o: Out;
    o.uv = v.uv;
    o.local = ext;
    o.world = world;
    o.t = ax;
    o.b = ay;
    o.n = normalize(cross(ax, ay));
    o.clip = view.clip_from_world * vec4<f32>(world + vec3<f32>(0.0, floor_height(), 0.0), 1.0);
    return o;
}

fn portal_rot2(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c);
}

// Where the view ray lands on a plane `depth` metres behind the portal. The difference from
// `base` (where it already is on the portal plane) is the honest parallax shift; u_parallax()
// scales that, not the depth, so the stars keep their size.
fn shell_coord(world: vec3<f32>, t: vec3<f32>, b: vec3<f32>, view_ray: vec3<f32>, n: vec3<f32>, base: vec2<f32>, depth: f32) -> vec2<f32> {
    // A grazing view would shoot to infinity.
    let vn = max(abs(dot(view_ray, n)), 0.18);
    let hit = world + view_ray * (depth / vn);
    let rel = hit - u_anchor();
    let there = vec2<f32>(dot(rel, t), dot(rel, b));
    return base + (there - base) * u_parallax();
}

// A hashed lattice of points: one star a cell, jittered inside it, with an exponential falloff.
fn star_layer(s: vec2<f32>, scale: f32, seed: f32) -> f32 {
    let g = s * scale;
    let id = floor(g);
    let fr = fract(g) - 0.5;
    let h = hash13(vec3<f32>(id, seed));
    let off = (hash21(h * 91.7 + seed) - 0.5) * 0.72;
    let d = length(fr - off);
    let lit = smoothstep(0.52, 0.98, h);
    let tw = 1.0 + u_star_twinkle() * sin(time() * (1.7 + h * 6.1) + h * 37.0);
    return lit * max(tw, 0.0) * exp(-d / max(u_star_size(), 1e-3));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // The aperture.
    let p = in.local;
    let q = p / max(u_radii(), vec2<f32>(1e-3));
    let rn = length(q);

    // Which bearings open first: a disc unzips from the middle, a slit from its long centreline.
    let seam_field = mix(rn, abs(q.y), clamp(u_seam(), 0.0, 1.0));

    // In metres, so the crack grain is the same size on any portal.
    let jag = fbm3(vec3<f32>(p * u_tear_scale(), u_seed() + time() * u_tear_crawl())) * 0.5 + 0.5;
    let factor = mix(1.0, 0.72 + 0.56 * jag, clamp(u_tear_jag(), 0.0, 1.0));
    let f = seam_field * factor;

    // Signed distance to the nearer of the tear front and the aperture's ellipse; positive
    // inside the hole.
    let edge = min(u_open() - f, 1.0 - rn);
    let born = smoothstep(0.0, 0.02, u_open());

    let aperture = smoothstep(0.0, max(u_edge_soft(), 1e-3), edge) * born;

    // The interior.
    let lifted = in.world + vec3<f32>(0.0, floor_height(), 0.0);
    let view_ray = normalize(lifted - view.world_position);
    // (The reference flips the normal for back faces; it is only read through abs(dot).)
    let n = in.n;
    let rel0 = in.world - u_anchor();
    let base = vec2<f32>(dot(rel0, in.t), dot(rel0, in.b));

    let spin = time() * u_swirl();
    let depths = u_star_depth();
    let drifts = u_star_drift();
    let scales = u_star_scale();

    let s_a = portal_rot2(shell_coord(in.world, in.t, in.b, view_ray, n, base, depths.x), spin + time() * drifts.x);
    let s_b = portal_rot2(shell_coord(in.world, in.t, in.b, view_ray, n, base, depths.y), spin + time() * drifts.y);
    let s_c = portal_rot2(shell_coord(in.world, in.t, in.b, view_ray, n, base, depths.z), spin + time() * drifts.z);

    var stars = u_color_star_a() * star_layer(s_a, scales.x, u_seed() + 1.0)
        + u_color_star_b() * star_layer(s_b, scales.y, u_seed() + 2.0)
        + u_color_star_c() * star_layer(s_c, scales.z, u_seed() + 3.0);
    stars *= u_star_gain();

    let s_n = portal_rot2(shell_coord(in.world, in.t, in.b, view_ray, n, base, u_nebula_depth()), spin * 0.4);
    var neb = fbm4(vec3<f32>(s_n * u_nebula_scale(), time() * u_nebula_speed() + u_seed())) * 0.5 + 0.5;
    neb = pow(clamp(neb, 0.0, 1.0), 2.0) * u_nebula_gain();
    let nebula = mix(u_color_nebula_a(), u_color_nebula_b(), clamp(neb, 0.0, 1.0)) * neb;

    var interior = u_color_void() + stars + nebula;
    // Deepest in the middle: the starfield falls off towards the rim.
    interior *= mix(1.0, smoothstep(0.0, 0.5, edge), clamp(u_interior_fade(), 0.0, 1.0));

    // The fracture.
    let rim = exp(-abs(edge) / max(u_rim(), 1e-4));
    let core = exp(-abs(edge) / max(u_core(), 1e-4));
    let throat = exp(-max(edge, 0.0) / max(u_throat(), 1e-4)) * aperture;

    // Radial cracks past the boundary: one an angular cell, at a hashed bearing inside it with a
    // hashed reach. The angular distance wraps, and the term is kept strictly outside the hole.
    let cells = max(u_crack_count(), 1.0);
    let ang = atan2(q.y, q.x) / TAU + 0.5;
    let cell = floor(ang * cells);
    let within = fract(ang * cells);
    let bearing = hash11(cell + u_seed() * 13.0);
    let reach = u_crack_length() * (0.35 + 0.9 * hash11(cell + u_seed() * 13.0 + 7.7));
    var sweep = abs(within - bearing);
    sweep = min(sweep, 1.0 - sweep);
    let spike = 1.0 - smoothstep(0.0, max(u_crack_width(), 1e-3), sweep);
    let outside = max(-edge, 0.0);
    let crack = spike * exp(-outside / max(reach, 1e-3)) * smoothstep(0.0, max(u_rim(), 1e-4), outside) * born;

    var emissive = u_color_rim() * rim * u_rim_glow()
        + u_color_core() * core * u_core_glow()
        + u_color_throat() * throat * u_throat_glow()
        + u_color_crack() * crack * u_crack_glow();
    emissive *= born * u_global_glow() * u_shader_intensity();

    // Premultiplied output.
    let a = clamp(aperture * u_opacity(), 0.0, 1.0);
    let rgb = interior * a + emissive;

    if (a < 0.001 && max(rgb.r, max(rgb.g, rgb.b)) < 0.002) {
        discard;
    }
    // Only the solid part of the hole may own depth.
    if (u_write_depth() > 0.5 && a < 0.5) {
        discard;
    }

    return vec4<f32>(glow(rgb), a);
}
