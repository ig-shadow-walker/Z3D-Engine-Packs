// Feathers (after threejs-vfx's FeatherMaterial.js): each one a small sheet shaped, cupped and
// flown entirely here from four dice, so a flock of hundreds costs the CPU nothing a frame. A
// feather flutters (side-slipping as it pitches) or tumbles, catches a gust once, and settles
// flat. Lit as a surface, with light coming through the vane.
//
// Per vertex: position/uv the sheet (uv.y along the shaft), a = the feather's four dice.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow_units, light_dir, flat_normal};

const PI: f32 = 3.141592653589793;
const PI2: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) seed: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) along: f32,
    @location(2) across: f32,
    @location(3) dice: f32,
    @location(4) rest: f32,
    @location(5) alpha: f32,
    // In cast space (the floor at 0), as the reference's noise reads it.
    @location(6) feather_world: vec3<f32>,
}

fn feather_rand(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453123);
}

@vertex
fn vertex(v: Vertex) -> Out {
    let r1 = v.seed.x;
    let r2 = v.seed.y;
    let r3 = v.seed.z;
    let r4 = v.seed.w;
    let r5 = feather_rand(v.seed.xy);
    let r6 = feather_rand(v.seed.yz + 3.71);
    let r7 = feather_rand(v.seed.zw + 11.37);
    let r8 = feather_rand(v.seed.xw + 5.13);

    // Where it's released, and when.
    let bearing = PI2 * r1;
    let radius = u_radius() * sqrt(r2);
    let base = u_origin() + vec3<f32>(cos(bearing) * radius, 0.0, sin(bearing) * radius);
    let y0 = u_ceiling() * (1.0 - u_ceiling_vary() * r3);
    let release = u_stagger() * r4;
    let tau = max(0.0, u_age() - release);

    // 1 = tumbling, 0 = fluttering.
    let mode = step(r5, u_tumble_share());
    let mean_flutter = max(0.02, u_sink() * (1.0 - 0.5 * u_lift()));
    let mean_sink = mix(mean_flutter, max(0.02, u_tumble_sink()), mode);
    let land = max(0.05, (y0 - u_floor()) / mean_sink);
    let te = min(tau, land);

    // Fluttering: a pendulum whose pitch trades height for sideslip.
    let omega = max(0.15, u_flutter_rate() * (1.0 - 0.5 * u_flutter_vary() + u_flutter_vary() * r6));
    let phi0 = PI2 * r7;
    let phi = omega * te + phi0;
    let slip_f = (u_swing() / omega) * (sin(phi) - sin(phi0));
    let drop_f = u_sink() * (1.0 - 0.5 * u_lift()) * te - u_sink() * u_lift() * (sin(2.0 * phi) - sin(2.0 * phi0)) / (4.0 * omega);
    let angle_f = u_pitch() * cos(phi);

    // Tumbling: end over end, drifting the way it spins.
    var spin_dir = 1.0;
    if (r6 < 0.5) {
        spin_dir = -1.0;
    }
    let rate = u_tumble_rate() * (0.7 + 0.6 * r7) * spin_dir;
    let slip_t = u_tumble_drift() * spin_dir * te;
    let drop_t = u_tumble_sink() * te + u_tumble_bob() * (sin(rate * te + phi0) - sin(phi0));
    let angle_t = rate * te;

    let slip = mix(slip_f, slip_t, mode);
    var drop = mix(drop_f, drop_t, mode);
    var angle = mix(angle_f, angle_t, mode);

    // One gust that holds it up for a moment.
    let when = u_catch_window() * r8;
    let gust = exp(-pow((te - when) / max(0.05, u_catch_width()), 2.0));
    drop -= u_catch_gain() * gust * (0.35 + 0.65 * r5);

    // Settling flat on the floor.
    let rest = smoothstep(land - max(0.02, u_settle_time()), land, tau);
    let lying = floor(angle / PI + 0.5) * PI;
    angle = mix(angle, lying, rest);

    let heading = vec3<f32>(cos(bearing), 0.0, sin(bearing));
    let pos = base + heading * slip + vec3<f32>(u_wind().x, 0.0, u_wind().y) * te + vec3<f32>(0.0, max(u_floor(), y0 - drop), 0.0);

    let ca = cos(angle);
    let sa = sin(angle);
    let axis = heading * ca + vec3<f32>(0.0, sa, 0.0);
    let face = heading * -sa + vec3<f32>(0.0, ca, 0.0);
    let vane = normalize(cross(face, axis));
    let roll = u_spin() * te * (r8 * 2.0 - 1.0) * (1.0 - rest);
    let cr = cos(roll);
    let sr = sin(roll);
    let face_r = face * cr + vane * sr;
    let vane_r = vane * cr - face * sr;

    // The feather's own shape: a bare quill, a vane wider on one side, cupped and arched.
    let along = v.uv.y;
    let across = v.uv.x * 2.0 - 1.0;
    let bare = smoothstep(u_quill(), u_quill() + 0.09, along);
    let prof = pow(max(sin(PI * pow(clamp(along, 0.0, 1.0), u_width_bias())), 0.0), u_taper());
    let ripple = 1.0 + u_barb() * sin(along * u_barb_freq() * PI2 + across * 2.7);
    let half_w = u_vane_width() * prof * bare * ripple;
    var wide = 1.0;
    if (across < 0.0) {
        wide = u_lead_frac();
    }
    let lx = across * half_w * wide;
    let ly = along - u_pivot();
    let lz = -u_cup() * half_w * across * across + u_arch() * (along - u_pivot()) * (along - u_pivot());
    let span = u_size() * (1.0 + u_size_vary() * (r3 - 0.5));
    let transformed = pos + (vane_r * lx + axis * ly + face_r * lz) * span;

    var o: Out;
    o.along = along;
    o.across = across;
    o.dice = r5;
    o.rest = rest;
    o.alpha = u_fade() * smoothstep(0.0, max(0.02, u_birth_fade()), tau);
    o.feather_world = transformed;
    o.world = transformed + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = flat_normal(in.world);
    let v = normalize(view.world_position - in.world);
    let rim = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), u_fresnel_power());
    let side = abs(in.across);

    var body = mix(u_color_quill(), u_color_vane(), smoothstep(0.05, 0.45, in.along));
    body = mix(body, u_color_tip(), smoothstep(0.5, 1.0, in.along));
    let shaft = pow(1.0 - side, 9.0);
    let comb = cos(side * u_barb_count() * PI - in.along * 5.5);
    let barbs = smoothstep(0.55, 1.0, abs(comb)) * (1.0 - side * 0.6);
    body *= 1.0 - u_barb_lines() * barbs * 0.5;
    body = mix(body, u_color_quill(), clamp(shaft * u_rachis(), 0.0, 1.0));
    body *= 1.0 + u_grain() * (fbm3(in.feather_world * u_grain_scale() + in.dice * 17.0) - 0.5);

    // Light through the vane, and a rim.
    let through = pow(clamp(dot(v, -light_dir()), 0.0, 1.0), u_translucency_power());
    var glow = u_color_glow() * through * u_translucency() * (0.3 + 0.7 * in.along);
    glow += u_color_tip() * rim * u_fresnel();
    glow *= u_glow();
    glow /= 1.0 + glow * 0.35;

    // The vane's edge splits into barbs.
    let split = smoothstep(0.72, 1.0, side) * (0.35 + 0.65 * abs(comb));
    let alpha = in.alpha * u_opacity() * (1.0 - split * 0.55 * (1.0 - in.rest * 0.5));

    var s = surface_new();
    s.color = body;
    s.alpha = clamp(alpha, 0.0, 1.0);
    s.normal = n;
    s.roughness = 0.74;
    s.metallic = 0.0;
    s.emissive = glow_units(glow);
    return shade(s, in.world, in.clip);
}
