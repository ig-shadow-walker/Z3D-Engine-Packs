// Singularity's event horizon (after threejs-vfx's SingularityMaterial.js): a camera-facing disc,
// darker than what it covers, with a photon ring set out past its edge, brighter on one side, and
// a halo. The quad is built here from the centre and a half-size in metres.
//
// Per vertex: position (unused), uv (the quad's corner, 0..1).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::snoise;
import z3d_pack_spellbook::shaders::common::{glow, soft};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Metres from the centre, in the quad's plane.
    @location(0) local: vec2<f32>,
    @location(1) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    // The rows of view_from_world are the camera's axes in the world.
    let m = view.view_from_world;
    let ax = vec3<f32>(m[0][0], m[1][0], m[2][0]);
    let ay = vec3<f32>(m[0][1], m[1][1], m[2][1]);

    let ext = (v.uv - 0.5) * 2.0 * u_size();
    let centre = u_centre() + vec3<f32>(0.0, floor_height(), 0.0);
    let world = centre + ax * ext.x + ay * ext.y;

    var o: Out;
    o.local = ext;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let d = length(in.local);
    let rr = max(u_radius(), 1e-3);

    // Sampled in the plane, not by angle, so the ring doesn't break into spokes.
    let wobble = snoise(vec3<f32>(in.local * 2.7, time() * u_shimmer_rate()));
    let ring_r = rr * u_ring() * (1.0 + u_shimmer() * wobble);

    let inside = 1.0 - smoothstep(rr - u_edge(), rr + u_edge(), d);
    var ring = exp(-abs(d - ring_r) / max(u_ring_width(), 1e-3));
    let halo = exp(-max(d - ring_r, 0.0) / max(u_halo(), 1e-3)) * (1.0 - inside);

    // The side turning towards the eye is brighter.
    var side = 0.0;
    if (d > 1e-4) {
        side = in.local.x / d;
    }
    ring *= clamp(1.0 + u_doppler() * side, 0.0, 2.0);

    var colour = u_color_void() * inside;
    colour += u_color_rim() * inside * smoothstep(rr * 0.3, rr, d) * u_rim();
    colour += u_color_ring() * ring * u_ring_glow();
    colour += u_color_halo() * halo * u_halo_glow();

    var alpha = clamp(max(inside, max(ring, halo * 0.8)), 0.0, 1.0) * u_opacity() * u_fade();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.003) {
        discard;
    }

    // The interior stays out of the global glow: a near-black times a gain turns grey.
    colour = u_color_void() * inside + (colour - u_color_void() * inside) * u_global_glow();
    return vec4<f32>(glow(colour), alpha * fx.globals.z);
}
