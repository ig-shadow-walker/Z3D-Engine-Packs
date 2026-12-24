// The daystar (after threejs-vfx's DaystarMaterial.js): the sun Dawnbreak sweeps across the sky,
// one camera-facing quad far along the borrowed light's direction. A limb-darkened disc with
// slow granulation, an aureole around it and a flat streak through it.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::noise::fbm4;
import z3d_pack_spellbook::shaders::common::glow;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // In disc radii: 1 is the limb.
    @location(0) plane: vec2<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    // The quad is built around the centre in view space, so it faces the camera.
    let world = u_centre() + vec3<f32>(0.0, floor_height(), 0.0);
    let centre = view.view_from_world * vec4<f32>(world, 1.0);
    o.plane = v.position.xy * 2.0 * u_span();
    let corner = centre.xy + v.position.xy * (2.0 * u_span() * u_size());
    o.clip = view.clip_from_view * vec4<f32>(corner, centre.z, centre.w);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let r = length(in.plane);

    // The body, limb-darkened.
    var body = 1.0 - smoothstep(1.0 - clamp(u_soft(), 0.001, 0.999), 1.0, r);
    let limb = pow(clamp(1.0 - r * r, 0.0, 1.0), max(u_limb(), 0.01));
    let cells = fbm4(vec3<f32>(in.plane * u_granule_scale(), time() * u_granule_speed() + u_seed()));
    body *= mix(1.0, 0.55 + 0.45 * (cells * 0.5 + 0.5), clamp(u_granule(), 0.0, 1.0));

    // The aureole.
    let reach = max(u_halo(), 1.001);
    let halo = pow(clamp(1.0 - r / reach, 0.0, 1.0), max(u_halo_falloff(), 0.05));

    // The streak: wide in x and tight in y.
    let streak = exp(-abs(in.plane.x) / max(u_flare_length() * reach, 1e-3)) * exp(-abs(in.plane.y) / max(u_flare_width(), 1e-3));

    let face = mix(u_color_low(), u_color_core(), clamp(u_warm(), 0.0, 1.0));
    var color = face * (body * (0.35 + 0.65 * limb));
    color += u_color_halo() * halo * halo;
    color += u_color_halo() * streak * u_flare();

    var alpha = clamp(body + halo * 0.55 + streak * u_flare() * 0.5, 0.0, 1.0);
    alpha *= u_fade() * u_opacity();
    if (alpha < 0.003) {
        discard;
    }

    color *= u_glow() * mix(0.7, 1.0, u_shader_intensity());
    return vec4<f32>(glow(clamp(color, vec3<f32>(0.0), vec3<f32>(64.0))) * alpha, 0.0);
}
