// Silence's rim (after threejs-vfx's SilenceAbility.js, createRimMaterial): the edge of the hole.
// One camera-facing quad around the hole's centre; a thin dark band that wanders round the
// sphere's outline, with a faint lip of light on its outer side. The hole itself covers the
// band's inner half, so the edge reads as a cut.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::common::glow;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // -1..1 across the quad, so its length is the radius.
    @location(0) rim_uv: vec2<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let right = vec3<f32>(view.view_from_world[0][0], view.view_from_world[1][0], view.view_from_world[2][0]);
    let up = vec3<f32>(view.view_from_world[0][1], view.view_from_world[1][1], view.view_from_world[2][1]);
    let q = v.position.xy;
    o.rim_uv = q * 2.0;
    var offset = (right * q.x + up * q.y) * (u_extent() * 2.0);
    offset.y *= u_squash();
    let world = u_anchor() + offset + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (u_fade() <= 0.001) {
        discard;
    }
    let r = length(in.rim_uv);
    let bearing = atan2(in.rim_uv.y, in.rim_uv.x);
    let wander = (sin(bearing * 3.0 + u_seed() + time() * u_waver_speed()) * 0.6 + sin(bearing * 5.0 - u_seed() - time() * u_waver_speed() * 0.7) * 0.4) * u_waver();
    let ring = u_ring_at() + wander;
    let w = max(u_rim_width(), 1e-4);
    let offset = r - ring;

    let band = 1.0 - smoothstep(0.0, w, abs(offset));
    if (band <= 0.002) {
        discard;
    }

    // The lip: light on the band's outer side only, rolled off so it never burns.
    var lip = band * smoothstep(0.0, w * 0.9, offset) * u_lip_gain();
    lip = lip / (1.0 + lip / max(u_lip_ceiling(), 1e-3));
    let inner = 1.0 - smoothstep(-w, 0.0, offset);

    let colour = u_color_rim() + u_color_lip() * lip;
    let alpha = band * u_rim_opacity() * u_fade() * (1.0 + u_inner_bias() * inner);
    return vec4<f32>(glow(colour), clamp(alpha, 0.0, 1.0) * fx.globals.z);
}
