// Chronofracture's panes (after threejs-vfx's ChronofractureAbility.js, the pane shader): sheets
// of stopped time. A pane opens outward from its own centre line, carries a cold grain with its
// red and blue pulled apart, a hairline round its edge, and, just before it breaks, a fracture
// star. Everything is measured in metres from the pane's own centre, so a wider pane carries
// more frost, not bigger frost.
//
// The mesh is one quad a pane, already placed: `uv` is the corner in metres from the pane's
// centre, `facing` is its normal and its seed, `size` is its half width, half height and how
// far open it is.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::{fbm3, snoise, hash11, hash21};
import z3d_pack_spellbook::shaders::common::{glow, soft};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) facing: vec4<f32>,
    @location(3) size: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) extent: vec2<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) to_eye: vec3<f32>,
    @location(4) seed: f32,
    @location(5) open: f32,
    @location(6) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.seed = v.facing.w;
    o.open = v.size.z;
    o.extent = v.size.xy;
    o.local = v.uv;
    let world = v.position + vec3<f32>(0.0, floor_height(), 0.0);
    o.normal = v.facing.xyz;
    o.to_eye = view.world_position - world;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // The slit: a pane opens outward from its own centre line.
    let open_x = in.open * in.extent.x;
    let dx = abs(in.local.x);
    if (dx > open_x) {
        discard;
    }

    // The hot edge of the opening dies as the pane finishes opening.
    let seam = (1.0 - smoothstep(0.0, max(u_seam_width(), 1e-4), open_x - dx)) * (1.0 - smoothstep(0.985, 1.0, in.open));

    // The frozen image: one grain in the pane's metres, its red and blue taps pulled apart.
    let drift = time() * u_still_speed() * u_still();
    let np = vec3<f32>(in.local * u_frost_scale(), in.seed + drift);
    let tap = vec3<f32>(u_fringe_offset() * u_frost_scale(), 0.0, 0.0);
    let g0 = fbm3(np);
    let gr = fbm3(np + tap);
    let gb = fbm3(np - tap);
    var ghost = mix(vec3<f32>(g0), vec3<f32>(gr, g0, gb), clamp(u_fringe(), 0.0, 2.0)) * 0.5 + 0.5;

    let dust = snoise(vec3<f32>(in.local * u_frost_scale() * 9.0, in.seed * 3.1)) * 0.5 + 0.5;
    ghost *= mix(1.0, dust, clamp(u_grain(), 0.0, 1.0));

    // The hairline round the edge.
    let border = 1.0 - smoothstep(0.0, max(u_border(), 1e-4), min(in.extent.x - dx, in.extent.y - abs(in.local.y)));

    // The fractures: radial arms out of one stress point, and a ring or two around it.
    let stress = (hash21(in.seed * 17.3) - 0.5) * in.extent * 1.2;
    let rel = in.local - stress;
    let rd = length(rel);
    let arms = max(u_crack_arms(), 1.0);
    let spoke = abs(fract(atan2(rel.y, rel.x) / 6.283185 * arms + hash11(in.seed * 5.7)) - 0.5) * 6.283185 / arms * rd;
    let ring = abs(fract(rd * u_crack_rings() + hash11(in.seed * 9.1)) - 0.5) / max(u_crack_rings(), 1e-3);
    let crack = (1.0 - smoothstep(0.0, max(u_crack_width(), 1e-4), min(spoke, ring))) * clamp(u_crack(), 0.0, 1.0) * smoothstep(0.0, max(in.extent.x * 0.15, 1e-3), rd);

    let n = normalize(in.normal);
    let v = normalize(in.to_eye);
    let fres = pow(1.0 - clamp(abs(dot(n, v)), 0.0, 1.0), u_rim_power());

    // The wash isn't scaled by the glow: it is what makes the scene behind colder.
    let light = u_color_ghost() * ghost * clamp(u_frost(), 0.0, 2.0) + u_color_rim() * fres * u_rim() + u_color_seam() * (seam * u_seam_glow() + border) + u_color_crack() * crack * u_crack_glow();
    let color = u_color_glass() + light * u_glow() * u_global_glow() * mix(0.75, 1.0, u_shader_intensity());

    var alpha = u_opacity() + ghost.g * clamp(u_frost(), 0.0, 2.0) * 0.16 + seam * 0.9 + border * 0.7 + crack * 0.8;
    alpha = clamp(alpha, 0.0, 1.0) * u_fade();
    alpha *= soft(in.clip, in.view_depth, u_soft());

    if (alpha < 0.004) {
        discard;
    }
    return vec4<f32>(glow(color), alpha * fx.globals.z);
}
