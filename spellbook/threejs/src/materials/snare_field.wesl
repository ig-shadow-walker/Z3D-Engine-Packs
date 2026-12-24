// The snare's field (after threejs-vfx's SnareMaterial.js, the floor): the circle the aim drew,
// charged. A hard glowing boundary, an interior full of crawling ridged veins, pressure rings
// travelling outward, spokes inside the boundary where the charge is trying to bridge it, and a
// white core under the column: a field that's on, not a painted disc.
//
// Per vertex: position on a flat unit square about the origin (x and z from -0.5 to 0.5).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::noise::{fbm3, ridged};
import z3d_pack_spellbook::shaders::common::glow;

const TAU: f32 = 6.28318530718;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Metres from the centre of the footprint, in the field's own turned frame.
    @location(0) p: vec2<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let p = v.position.xz * u_quad_size();
    let c = cos(u_turn());
    let s = sin(u_turn());
    let world = vec3<f32>(u_centre().x + p.x * c + p.y * s, u_centre().y + floor_height(), u_centre().z - p.x * s + p.y * c);

    var o: Out;
    o.p = p;
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let p = in.p;
    let d = length(p);

    let outer = u_radius() + u_boundary() * 0.4;
    let inner = max(0.01, u_radius() - u_boundary() * 0.6);

    let aa = fwidth(d) + 0.02;
    if (d > outer + aa * 4.0) {
        discard;
    }

    let band = smoothstep(outer + aa, outer - aa, d) * smoothstep(inner - aa, inner + aa, d);
    let interior = smoothstep(inner + aa, inner - aa, d);
    let radial = clamp(d / inner, 0.0, 1.0);

    // Veins: warped ridged noise, so they crawl and don't slide.
    let warp = fbm3(vec3<f32>(p * 0.5, time() * 0.2 + u_seed())) * u_warp();
    let fil = ridged(vec3<f32>(p * u_vein_scale() + warp, u_seed() * 11.0 + time() * u_crawl()));
    let veins = smoothstep(mix(0.55, 0.86, u_vein_sharp()), 0.98, fil) * interior * u_veins();

    // Pressure rings travelling outward.
    var ring = 0.5 + 0.5 * cos((radial * u_rings() - time() * u_ring_speed()) * TAU);
    ring = pow(ring, 8.0) * interior;

    // Spokes inside the boundary, where the charge is trying to bridge it.
    let ang = atan2(p.y, p.x) / TAU + 0.5;
    let spoke_phase = fract(ang * u_spokes() + time() * u_spin() * u_spokes());
    var spoke = 1.0 - smoothstep(0.22, 0.3, spoke_phase);
    spoke *= smoothstep(inner - u_spoke_length(), inner, d) * smoothstep(outer, inner, d);

    // The white core under the column.
    let core = smoothstep(u_core_size() * u_radius(), 0.0, d) * u_core();

    let breathe = 1.0 + u_pulse() * sin(time() * u_pulse_speed() * TAU);

    let wash = interior * pow(radial, u_falloff()) * u_fill();
    let lines = (band * u_boundary_glow() + spoke + core + ring * 0.35) * breathe;
    let body = (wash + veins * 0.9) * breathe;

    let alpha = clamp(body + lines, 0.0, 1.0) * u_fade() * u_opacity();
    if (alpha < 0.004) {
        discard;
    }

    let color = u_color_field() * body + u_color_edge() * lines;
    return vec4<f32>(glow(color * u_global_glow()) * alpha * fx.globals.z, 0.0);
}
