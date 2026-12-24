// Firewalk's pillars (after threejs-vfx's FirewalkMaterial.js, the pillar): the short column of
// flame each print throws as it lights. A cylindrical billboard (it only turns about the vertical
// to face the camera), rising, swaying and guttering on the print's own clock, its silhouette
// eaten by noise climbing in metres.
//
// Per vertex: the unit upright quad's position (x and y from -0.5 to 0.5) and the print's numbers
// in fx0, as the sole's: x its footfall number, y and z its dice rolls, w when it was stepped on.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow, soft, glsl_mod, gradient4};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) print: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // x: -1..1 across, y: 0..1 up.
    @location(0) quad: vec2<f32>,
    // Cast space.
    @location(1) place: vec3<f32>,
    // 0..1: how hard this pillar is burning.
    @location(2) heat: f32,
    @location(3) seed: f32,
    @location(4) view_depth: f32,
}

// -1 for a left print, +1 for a right one.
fn print_side(index: f32) -> f32 {
    return select(1.0, -1.0, glsl_mod(index, 2.0) < 0.5);
}

fn print_centre(index: f32, wander: f32) -> vec3<f32> {
    let lateral = print_side(index) * u_stride() + wander * u_wander();
    return u_origin() + u_forward() * (u_start() + index * u_step()) + u_side() * lateral;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    if (v.print.w < 0.0) {
        o.quad = vec2<f32>(0.0);
        o.place = vec3<f32>(0.0);
        o.heat = 0.0;
        o.seed = 0.0;
        o.view_depth = -1.0;
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }

    let age = u_now() - v.print.w;
    // Rise, then gutter.
    let rise = smoothstep(0.0, max(u_rise_time(), 1e-3), age);
    let fall = exp(-max(age - u_rise_time(), 0.0) / max(u_fall_time(), 0.05));
    let heat = rise * fall;

    var base = print_centre(v.print.x, v.print.z);
    base.y = u_lift();

    // The camera's right, flattened into the floor.
    let vm = view.view_from_world;
    let cam_right = normalize(vec3<f32>(vm[0][0], 0.0, vm[2][0]) + vec3<f32>(1e-5, 0.0, 0.0));

    let h = v.position.y + 0.5;
    let across = v.position.x * 2.0;

    let wave = sin(u_now() * u_waver_rate() + v.print.y * 6.2831) * u_waver() * h * h;
    let world = base
        + cam_right * (across * u_width() * heat)
        + vec3<f32>(0.0, h * u_height() * heat, 0.0)
        + u_forward() * (u_lean() * h * h * heat)
        + u_side() * wave;

    o.quad = vec2<f32>(across, h);
    o.place = world;
    o.heat = heat;
    o.seed = v.print.y;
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
    // Swells just off the floor, then tapers to nothing.
    let profile = pow(1.0 - h, max(u_taper(), 0.05)) * (1.0 + u_bulge() * sin(h * 3.14159265));
    let body = 1.0 - abs(in.quad.x) / max(profile, 1e-3);
    if (body <= 0.0) {
        discard;
    }

    // The field climbs in metres, so pillars side by side don't flicker in step.
    let n = fbm3(vec3<f32>(in.place.xz * u_noise_scale(), in.place.y * u_noise_scale() - time() * u_noise_speed()) + in.seed * 13.0);
    let shape = body - u_erosion() * (0.5 + 0.5 * n) * h;

    var alpha = smoothstep(0.0, 0.35, shape) * in.heat * u_opacity() * u_fade();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    let t = clamp(h * 0.85 + (1.0 - shape) * 0.3, 0.0, 1.0);
    var colour = gradient4(u_color_a(), u_color_b(), u_color_c(), u_color_d(), t);
    colour *= u_glow() * u_global_glow() * mix(0.6, 1.0, in.heat);

    return vec4<f32>(glow(colour) * clamp(alpha, 0.0, 1.0), 0.0);
}
