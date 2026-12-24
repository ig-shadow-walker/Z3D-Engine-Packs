// Wildfire's flames (after threejs-vfx's WildfireMaterial.js, the flames): one upright billboard
// a cell, leaning downwind along the same wind the automaton spreads on, collapsed to nothing
// unless that cell is burning now, so the front is wherever the state array says the fire is.
//
// Per vertex: the unit upright quad's position (x and y from -0.5 to 0.5) and the cell's numbers
// in fx0 and fx1, as the cells'.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow, soft, gradient4};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) lattice: vec4<f32>,
    @location(3) state: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // x: -1..1 across, y: 0..1 up.
    @location(0) quad: vec2<f32>,
    // Cast space.
    @location(1) place: vec3<f32>,
    @location(2) heat: f32,
    @location(3) seed: f32,
    @location(4) view_depth: f32,
}

fn cell_centre(cell: vec2<f32>, jitter: vec2<f32>) -> vec3<f32> {
    let o = (cell - (u_grid() - 1.0) * 0.5) * u_pitch() + jitter * u_jitter();
    return u_centre() + u_side_axis() * o.x + u_forward() * o.y;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let fuel = v.state.y;
    let ignite = v.state.z;
    let age = u_now() - ignite;
    let burn = max(fuel, 0.05) * max(u_burn_time(), 0.05);
    let heat = select(smoothstep(0.0, max(u_catch_time(), 1e-3), age) * (1.0 - smoothstep(burn * 0.5, burn, age)), 0.0, ignite < 0.0);

    if (heat < 0.01) {
        o.quad = vec2<f32>(0.0);
        o.place = vec3<f32>(0.0);
        o.heat = 0.0;
        o.seed = 0.0;
        o.view_depth = -1.0;
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }

    var base = cell_centre(v.lattice.xy, v.lattice.zw);
    base.y = u_lift();

    // The camera's right, flattened into the floor.
    let vm = view.view_from_world;
    let cam_right = normalize(vec3<f32>(vm[0][0], 0.0, vm[2][0]) + vec3<f32>(1e-5, 0.0, 0.0));
    let wind_dir = u_side_axis() * u_wind().x + u_forward() * u_wind().y;

    let h = v.position.y + 0.5;
    let across = v.position.x * 2.0;
    let grow = heat * (0.45 + 0.55 * fuel);
    let sway = sin(u_now() * u_waver_rate() + v.state.x * 6.2831) * u_waver() * h * h;

    let world = base
        + cam_right * (across * u_width() * grow + sway)
        + vec3<f32>(0.0, h * u_height() * grow, 0.0)
        + wind_dir * (u_lean() * h * h * grow);

    o.quad = vec2<f32>(across, h);
    o.place = world;
    o.heat = heat;
    o.seed = v.state.x;
    let lifted = world + vec3<f32>(0.0, floor_height(), 0.0);
    o.view_depth = view_z(lifted);
    o.clip = view.clip_from_world * vec4<f32>(lifted, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.heat < 0.01 || u_fade() < 0.004) {
        discard;
    }

    let h = clamp(in.quad.y, 0.0, 1.0);
    let profile = pow(1.0 - h, max(u_taper(), 0.05)) * (1.0 + u_bulge() * sin(h * 3.14159265));
    let body = 1.0 - abs(in.quad.x) / max(profile, 1e-3);
    if (body <= 0.0) {
        discard;
    }

    // In metres: two cells side by side flicker independently.
    let n = fbm3(vec3<f32>(in.place.xz * u_noise_scale(), in.place.y * u_noise_scale() - time() * u_noise_speed()) + in.seed * 7.0);
    let shape = body - u_erosion() * (0.5 + 0.5 * n) * h;

    var alpha = smoothstep(0.0, 0.3, shape) * in.heat * u_opacity() * u_fade();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    var colour = gradient4(u_color_a(), u_color_b(), u_color_c(), u_color_d(), clamp(h * 0.9 + (1.0 - shape) * 0.25, 0.0, 1.0));
    colour *= u_glow() * u_global_glow() * mix(0.55, 1.0, in.heat);

    return vec4<f32>(glow(colour) * clamp(alpha, 0.0, 1.0), 0.0);
}
