// Frost field (after threejs-vfx's FrostFieldMaterial.js, the floor): the circle the aim drew,
// frozen into the ground as a sheet of ice. Plates with rime piled bright in their seams, frost
// fingers of warped ridged noise weighted to the rim, and a front that freezes outward and thaws
// back inward, dragged out of round so it reaches instead of growing as a circle.
//
// Per vertex: position on a flat unit square about the origin (x and z from -0.5 to 0.5).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::noise::{snoise, fbm3, ridged, voronoi2};
import z3d_pack_spellbook::shaders::common::glow;

const TAU: f32 = 6.28318530718;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Metres from the centre of the footprint.
    @location(0) p: vec2<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let p = v.position.xz * u_quad_size();
    let world = vec3<f32>(u_centre().x + p.x, u_centre().y + floor_height(), u_centre().z + p.y);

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

    // How far the ice has got: the front is dragged out of round by its bearing.
    let bearing = select(vec2<f32>(1.0, 0.0), p / max(d, 1e-4), d > 1e-4);
    let fingers = 0.78 + 0.3 * snoise(vec3<f32>(bearing * 3.1, u_seed() * 6.0));
    let reach = u_freeze() * outer * fingers;
    let frozen = smoothstep(reach, reach - u_boundary() * 1.6, d);
    if (frozen < 0.004) {
        discard;
    }

    let band = smoothstep(outer + aa, outer - aa, d) * smoothstep(inner - aa, inner + aa, d);
    let interior = smoothstep(inner + aa, inner - aa, d);
    let radial = clamp(d / inner, 0.0, 1.0);

    // The sheet: plates, and the rime piled in their seams.
    let cell = voronoi2(p * u_plate_scale() + u_seed() * 20.0);
    let seams = smoothstep(0.28, 0.02, cell.x) * u_seam();
    let plate = mix(0.55, 1.0, cell.y) * u_plates();

    // Frost fingers crawling over it.
    let warp = fbm3(vec3<f32>(p * 0.5, time() * 0.12 + u_seed())) * u_warp();
    let fil = ridged(vec3<f32>(p * u_finger_scale() + warp, u_seed() * 11.0 + time() * u_crawl()));
    let frost = smoothstep(0.66, 0.95, fil) * u_fingers() * (0.35 + 0.65 * radial);

    // Pressure rings travelling inward.
    var ring = 0.5 + 0.5 * cos((radial * u_rings() + time() * u_ring_speed()) * TAU);
    ring = pow(ring, 8.0) * interior;

    // A slow cold sweep, so a standing field is never quite still.
    let ang = atan2(p.y, p.x) / TAU + 0.5;
    let sweep_phase = fract(ang - time() * u_sweep_speed());
    let sweep = pow(1.0 - sweep_phase, 6.0) * smoothstep(0.0, 0.05, sweep_phase) * u_sweep() * interior;

    // The pool the spire stands in.
    let core = smoothstep(u_core_size() * u_radius(), 0.0, d) * u_core();

    let breathe = 1.0 + u_pulse() * sin(time() * u_pulse_speed() * TAU);
    let wash = interior * pow(radial, u_falloff()) * u_fill() * plate;
    let body = (wash + frost * 0.8) * breathe;
    let lines = (band * u_boundary_glow() + seams * interior * 0.9 + ring * 0.4 + sweep + core) * breathe;

    let alpha = clamp(body + lines, 0.0, 1.0) * frozen * u_fade() * u_opacity();
    if (alpha < 0.004) {
        discard;
    }

    var color = u_color_field() * body + u_color_edge() * lines;
    // The advancing lip is still freezing, so it stays lit while it travels.
    color += u_color_edge() * smoothstep(u_boundary() * 1.2, 0.0, abs(d - reach)) * 0.9 * step(0.02, u_freeze()) * step(u_freeze(), 0.985);

    return vec4<f32>(glow(color * u_global_glow()) * alpha * fx.globals.z, 0.0);
}
