// Wildfire's burnt floor (after threejs-vfx's WildfireMaterial.js, the cells): one ground quad a
// cell of the automaton, culled until the cell has caught, so the scar on the floor is the
// automaton's state and the unburnt islands are holes in the mesh.
//
// Per vertex: the unit quad's position (x and z from -0.5 to 0.5); the cell's numbers in fx0
// (its lattice coordinate, two jitter rolls -1..1) and fx1 (x a dice roll, y the fuel it had when
// it caught, z when it caught, negative if it hasn't).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::snoise;
import z3d_pack_spellbook::shaders::common::{glow, soft};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) lattice: vec4<f32>,
    @location(3) state: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // -1..1 within the cell.
    @location(0) local: vec2<f32>,
    // Cast space.
    @location(1) ground: vec3<f32>,
    // Seconds since this cell caught.
    @location(2) age: f32,
    @location(3) fuel: f32,
    @location(4) seed: f32,
    @location(5) view_depth: f32,
}

// Lattice coordinate to metres in the zone's own frame.
fn cell_centre(cell: vec2<f32>, jitter: vec2<f32>) -> vec3<f32> {
    let o = (cell - (u_grid() - 1.0) * 0.5) * u_pitch() + jitter * u_jitter();
    return u_centre() + u_side_axis() * o.x + u_forward() * o.y;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    if (v.state.z < 0.0) {
        o.local = vec2<f32>(0.0);
        o.ground = vec3<f32>(0.0);
        o.age = -1.0;
        o.fuel = 0.0;
        o.seed = 0.0;
        o.view_depth = -1.0;
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }

    let local = v.position.xz * u_cell_size();
    var world = cell_centre(v.lattice.xy, v.lattice.zw) + u_side_axis() * local.x + u_forward() * local.y;
    world.y = u_lift();

    o.local = v.position.xz * 2.0;
    o.ground = world;
    o.age = u_now() - v.state.z;
    o.fuel = v.state.y;
    o.seed = v.state.x;
    let lifted = world + vec3<f32>(0.0, floor_height(), 0.0);
    o.view_depth = view_z(lifted);
    o.clip = view.clip_from_world * vec4<f32>(lifted, 1.0);
    return o;
}

// Rounded box, in the cell's own -1..1 space.
fn sd_cell(p: vec2<f32>, corner: f32) -> f32 {
    let q = abs(p) - vec2<f32>(1.0) + corner;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - corner;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.age < 0.0 || u_fade() < 0.004) {
        discard;
    }

    let corner = clamp(1.0 - u_block(), 0.0, 1.0);
    var sd = sd_cell(in.local, corner);
    // Chewed in metres, so neighbouring cells erode into each other.
    sd += (snoise(vec3<f32>(in.ground.xz * max(u_rough_scale(), 0.01), in.seed * 5.3)) * 0.5) * u_rough();

    let cover = 1.0 - smoothstep(-0.12, 0.06, sd);
    if (cover < 0.004) {
        discard;
    }

    // How long this cell burns is its own fuel times the setting.
    let burn = max(in.fuel, 0.05) * max(u_burn_time(), 0.05);
    let rise = smoothstep(0.0, max(u_catch_time(), 1e-3), in.age);
    let heat = rise * (1.0 - smoothstep(burn * 0.55, burn, in.age));
    let soot = 1.0 - exp(-in.age / max(u_char_time(), 0.05));
    let ash = smoothstep(burn, burn + max(u_ash_time(), 0.05), in.age);

    let grain = snoise(vec3<f32>(in.ground.xz * max(u_rough_scale(), 0.01) * 2.7, in.seed * 17.0)) * 0.5 + 0.5;
    let vein = mix(1.0, smoothstep(0.45 - u_vein() * 0.35, 0.8, grain), clamp(u_vein(), 0.0, 1.0));

    var colour = mix(u_color_char(), u_color_ash(), ash);
    colour = mix(u_color_char(), colour, soot);
    colour += u_color_ember() * heat * vein * u_glow() * u_global_glow();
    // The catch: a hard flick on the frame a cell takes.
    let flick = in.age / max(u_catch_time() * 1.4, 1e-3);
    colour += u_color_flash() * exp(-(flick * flick)) * u_glow() * u_global_glow();

    var alpha = cover * u_opacity() * u_fade();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    return vec4<f32>(glow(colour), clamp(alpha, 0.0, 1.0) * fx.globals.z);
}
