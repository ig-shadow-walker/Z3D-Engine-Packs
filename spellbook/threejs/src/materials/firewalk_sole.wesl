// Firewalk's footprints (after threejs-vfx's FirewalkMaterial.js, the sole): one ground quad a
// print carrying a signed distance field of a right foot (heel, a waist pushed to the outer edge,
// a ball, five separate toes), mirrored for a left print. Each print ignites heel to toe on its
// own clock, flashes, cools to ember veins and chars.
//
// Per vertex: the unit quad's position (x and z from -0.5 to 0.5) and the print's numbers in fx0:
// x its footfall number (the parity is the foot), y a dice roll, z a second one (-1..1, in units
// of `wander`), w when it was stepped on (negative: not yet).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::snoise;
import z3d_pack_spellbook::shaders::common::{glow, soft, glsl_mod};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) print: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Metres in the print's own frame, right-footed.
    @location(0) sole: vec2<f32>,
    // Cast space.
    @location(1) ground: vec3<f32>,
    // Seconds since it was stepped on.
    @location(2) age: f32,
    @location(3) seed: f32,
    @location(4) view_depth: f32,
}

// -1 for a left print, +1 for a right one.
fn print_side(index: f32) -> f32 {
    return select(1.0, -1.0, glsl_mod(index, 2.0) < 0.5);
}

// Where footfall `index` is: two lines of prints either side of the middle, taken in turn.
fn print_centre(index: f32, wander: f32) -> vec3<f32> {
    let lateral = print_side(index) * u_stride() + wander * u_wander();
    return u_origin() + u_forward() * (u_start() + index * u_step()) + u_side() * lateral;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    // Not stepped on yet: the whole quad goes outside the view.
    if (v.print.w < 0.0) {
        o.sole = vec2<f32>(0.0);
        o.ground = vec3<f32>(0.0);
        o.age = -1.0;
        o.seed = 0.0;
        o.view_depth = -1.0;
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }

    let side = print_side(v.print.x);
    let local = vec2<f32>(v.position.x * (u_foot_width() + 2.0 * u_pad()), v.position.z * (u_foot_length() + 2.0 * u_pad()));

    // Toe-out, against the side so both feet splay away from the line of travel.
    let a = -u_toe_out() * side;
    let ca = cos(a);
    let sa = sin(a);
    let turned = vec2<f32>(local.x * ca - local.y * sa, local.x * sa + local.y * ca);

    var world = print_centre(v.print.x, v.print.z) + u_side() * turned.x + u_forward() * turned.y;
    world.y = u_lift();

    // Mirrored into the right-footed frame the field is drawn in.
    o.sole = vec2<f32>(local.x * side, local.y);
    o.ground = world;
    o.age = u_now() - v.print.w;
    o.seed = v.print.y;
    let lifted = world + vec3<f32>(0.0, floor_height(), 0.0);
    o.view_depth = view_z(lifted);
    o.clip = view.clip_from_world * vec4<f32>(lifted, 1.0);
    return o;
}

fn sd_ellipse(p: vec2<f32>, r: vec2<f32>) -> f32 {
    let rr = max(r, vec2<f32>(1e-4));
    return (length(p / rr) - 1.0) * min(rr.x, rr.y);
}

fn smooth_union(a: f32, b: f32, k: f32) -> f32 {
    let kk = max(k, 1e-4);
    let h = clamp(0.5 + 0.5 * (b - a) / kk, 0.0, 1.0);
    return mix(b, a, h) - kk * h * (1.0 - h);
}

// Heel, waist and ball, in metres; +x is lateral, +y the toe.
fn sole_sd(p: vec2<f32>) -> f32 {
    let l = max(u_foot_length(), 0.02);
    let w = max(u_foot_width(), 0.01);
    let heel = sd_ellipse(p - vec2<f32>(0.0, -0.30 * l), vec2<f32>(0.5 * w * u_heel_width(), 0.21 * l));
    let ball = sd_ellipse(p - vec2<f32>(0.0, 0.17 * l), vec2<f32>(0.5 * w * u_ball_width(), 0.23 * l));
    // Narrowed and shifted outward: the medial arch is what's missing.
    let waist = sd_ellipse(p - vec2<f32>(0.25 * w * u_arch_cut(), -0.05 * l), vec2<f32>(0.5 * w * max(1.0 - u_arch_cut(), 0.12), 0.22 * l));
    return smooth_union(smooth_union(heel, waist, u_sole_round()), ball, u_sole_round());
}

// Five toes, biggest on the medial side, the row raked back to the outside.
fn toes_sd(p: vec2<f32>) -> f32 {
    let l = max(u_foot_length(), 0.02);
    let w = max(u_foot_width(), 0.01);
    var d = 1e3;
    for (var i = 0; i < 5; i++) {
        let t = f32(i) * 0.25;
        let x = mix(-0.34, 0.34, t) * w * u_toe_spread();
        let y = l * (0.41 - 0.10 * t * t) + u_toe_gap();
        let r = u_toe_size() * (1.0 - 0.38 * t);
        d = min(d, sd_ellipse(p - vec2<f32>(x, y), vec2<f32>(r, r * 1.15)));
    }
    return d;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.age < 0.0 || u_fade() < 0.004) {
        discard;
    }

    let l = max(u_foot_length(), 0.02);
    let sd = min(sole_sd(in.sole), toes_sd(in.sole));
    // Before the ignition's discard below.
    let px = fwidth(sd) + 1e-5;

    // The ignition runs heel (0) to toe (1) over the roll time.
    let u = clamp(in.sole.y / l + 0.5, 0.0, 1.0);
    let local = in.age - u * u_roll_time();
    if (local < 0.0) {
        discard;
    }

    let flash = smoothstep(0.0, max(u_flash_time(), 1e-3), local);
    let heat = flash * exp(-local / max(u_cool_time(), 0.05));
    let soot = 1.0 - exp(-local / max(u_char_time(), 0.05));

    // Ember veins, in metres on the floor so overlapping prints share them.
    let grain = snoise(vec3<f32>(in.ground.xz * max(u_grain(), 0.01), in.seed * 3.7)) * 0.5 + 0.5;
    let vein = smoothstep(0.52 - u_vein() * 0.4, 0.78, grain);

    let inside = 1.0 - smoothstep(-u_edge(), max(u_edge(), px), sd);
    let rim_x = max(sd + u_rim() * 0.5, -u_halo()) / max(u_rim(), 1e-3);
    let rim_band = exp(-(rim_x * rim_x));

    // The scorch past the sole, ragged in the plane.
    let wobble = snoise(vec3<f32>(in.ground.xz * 2.6, in.seed * 11.0)) * u_ragged();
    let halo = exp(-max(sd + wobble, 0.0) / max(u_halo(), 1e-3));

    var alpha = max(inside, halo * 0.55) * u_opacity() * u_fade();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    // Cold first, then everything hot added on top.
    var colour = mix(u_color_ash(), u_color_char(), soot);
    colour = mix(colour, u_color_halo(), clamp(halo * (1.0 - inside), 0.0, 1.0));

    let ember = heat * mix(0.25, 1.0, vein) * inside;
    let front_x = local / max(u_flash_time() * 1.6, 1e-3);
    let front = exp(-(front_x * front_x)) * inside;
    colour += u_color_ember() * ember * u_glow() * u_global_glow();
    colour += u_color_flash() * (front * 0.9 + rim_band * heat * 0.7) * u_glow() * u_global_glow();

    return vec4<f32>(glow(colour), clamp(alpha, 0.0, 1.0) * fx.globals.z);
}
