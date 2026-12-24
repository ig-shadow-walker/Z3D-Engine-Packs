// The trails of a Projectile (the reference's vfx/Projectile.js, TRAIL_VERTEX and TRAIL_FRAGMENT):
// one strip of ribbons, a ribbon a flying body. A vertex is `(v, side)`, how far along its own
// trail it is (0 tail, 1 head) and which edge it sits on, with its body's flight beside it: two
// endpoints, two timings and four dice. The ribbon is the flight sampled backwards in the body's
// own clock, so nothing about a trail is kept between frames.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow, soft, gradient4};

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
// The step in flight used to find the heading.
const EPSILON: f32 = 0.004;

struct Vertex {
    // x: 0 at the tail to 1 at the head, y: -1 or 1 across the ribbon.
    @location(0) position: vec3<f32>,
    // xyz: where the body leaves from (cast space), w: its launch delay in seconds.
    @location(2) launch: vec4<f32>,
    // xyz: where it lands, w: its flight time in seconds.
    @location(3) land: vec4<f32>,
    // seed, phase, weave sign, spin.
    @location(4) dice: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) along: f32,
    @location(2) side: f32,
    @location(3) seed: f32,
    @location(4) burn: f32,
    @location(5) view_depth: f32,
}

// The flight: the same curve Projectile::path_point flies the body along.
fn path_at(tau: f32, launch: vec3<f32>, land: vec3<f32>, dice: vec4<f32>) -> vec3<f32> {
    let t = clamp(tau, 0.0, 1.0);
    let s = pow(t, max(u_path_curve(), 0.01));
    var p = mix(launch, land, s);

    p.y += u_apex() * pow(max(sin(PI * t), 0.0), max(u_apex_curve(), 0.05));

    let decay = pow(1.0 - t, max(u_weave_decay(), 0.0));
    let phase = dice.y * TAU;
    p += u_side_axis() * (u_weave_side() * dice.z * decay * sin(TAU * u_weave_turns() * t + phase));
    p.y += u_weave_up() * dice.z * decay * sin(TAU * u_weave_turns_up() * t + phase + u_weave_phase());
    return p;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let flight = max(v.land.w, 1e-3);
    let raw = (u_clock() - v.launch.w) / flight;

    // Before the body leaves the hand there's nothing to trail: the whole ribbon goes outside
    // the picture.
    if (raw < 0.0) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }

    let head = min(raw, 1.0);
    // Seconds since landing.
    let over = max(0.0, raw - 1.0) * flight;
    let burn = clamp(over / max(u_trail_burn(), 1e-3), 0.0, 1.0);
    // The tail catches the head up rather than the whole ribbon fading: a trail that shortens
    // reads as something that stopped being made.
    let span = (u_trail_span() / flight) * (1.0 - burn);
    let tail = max(0.0, head - span);

    let along = v.position.x;
    let tau = mix(tail, head, along);

    let centre = path_at(tau, v.launch.xyz, v.land.xyz, v.dice);
    let ahead = path_at(tau + EPSILON, v.launch.xyz, v.land.xyz, v.dice);
    var tangent = ahead - centre;
    if (dot(tangent, tangent) < 1e-10) {
        tangent = vec3<f32>(0.0, 0.0, 1.0);
    }
    tangent = normalize(tangent);

    let lift = vec3<f32>(0.0, floor_height(), 0.0);
    let to_camera = view.world_position - (centre + lift);
    var side = cross(tangent, to_camera);
    if (dot(side, side) < 1e-10) {
        side = vec3<f32>(1.0, 0.0, 0.0);
    }
    side = normalize(side);

    let profile = pow(clamp(along, 0.0, 1.0), max(u_trail_taper(), 0.01));
    let placed = centre + side * (v.position.y * 0.5 * u_trail_width() * profile) + vec3<f32>(0.0, u_trail_lift() * (1.0 - along), 0.0);

    o.along = along;
    o.side = v.position.y;
    o.seed = v.dice.x;
    o.burn = burn;
    o.world = placed + lift;
    o.view_depth = view_z(o.world);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // Across the ribbon: a hot filament in a soft sheath.
    let across = 1.0 - abs(in.side);
    var body = pow(clamp(across, 0.0, 1.0), max(u_core(), 0.05));

    // Along it: grain sampled where the ribbon is (cast space), so it stays in the air the body
    // flew through instead of sliding along the ribbon.
    let at = in.world - vec3<f32>(0.0, floor_height(), 0.0);
    let grain = fbm3(at * u_noise_scale() + vec3<f32>(0.0, time() * u_noise_speed(), in.seed * 31.0));
    body *= 1.0 - u_noise() * (0.5 - 0.5 * grain);

    let head = mix(1.0, pow(clamp(in.along, 0.0, 1.0), 1.6), clamp(u_head_bias(), 0.0, 1.0));
    var alpha = body * head * u_opacity() * (1.0 - in.burn);
    if (alpha < 0.004) {
        discard;
    }

    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    var colour = gradient4(u_color_a(), u_color_b(), u_color_c(), u_color_d(), 1.0 - in.along);
    colour *= u_glow() * u_global_glow();
    alpha = clamp(alpha, 0.0, 1.0);

    // Added light, or ordinary transparency (a trail made with `trail_additive` off).
    if (u_additive() > 0.5) {
        return vec4<f32>(glow(colour) * alpha, 0.0);
    }
    return vec4<f32>(glow(colour), alpha * fx.globals.z);
}
