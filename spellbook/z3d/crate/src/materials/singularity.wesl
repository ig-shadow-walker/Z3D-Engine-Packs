// Singularity's infall (after threejs-vfx's SingularityMaterial.js): a ribbon per stream on an
// angular-momentum in-spiral. Angular momentum is conserved (r² dθ/dt constant) while the radius
// closes linearly on the horizon over the fall, so θ has a closed form: the inside laps the
// outside. A stream's tail samples the same orbit a fixed time behind its head, so tails stretch
// as they fall in.
//
// Per vertex: position (t 0 at the tail to 1 at the head, side -1 or 1, 0); a = (the stream's
// index, 0, 0, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::{hash11, hash31};
import z3d_pack_spellbook::shaders::common::{glow, soft};

const TAU: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) t: f32,
    @location(1) side: f32,
    @location(2) tau: f32,
    @location(3) alpha: f32,
    @location(4) view_depth: f32,
}

// Where one stream is at fall parameter `tau`; a negative tau is the tail, further out than the
// stream has been yet.
fn orbit_at(tau: f32, bearing: f32, r_dice: f32, tilt: f32) -> vec3<f32> {
    let r0 = mix(u_radius_inner(), u_radius_outer(), r_dice);
    let rh = max(min(u_horizon(), r0), 0.02);
    let r = mix(r0, rh, tau);
    let theta = bearing + u_orbit_rate() * u_fall_time() * tau * (r0 / max(r, 1e-3));

    let span = max(r + u_eject(), 0.0);
    let c = cos(tilt);
    let s = sin(tilt);

    var p = u_centre();
    p.x += cos(theta) * span * c;
    p.z += sin(theta) * span * c;
    p.y += s * span * u_flatten();

    // Locked to the orbit, not the clock: a fixed corrugation the stream travels through.
    let w = theta * u_wobble_turns();
    p += vec3<f32>(sin(w + u_seed()), cos(w * 1.31 + bearing * 7.0), sin(w * 0.87 + r_dice * 13.0)) * u_wobble();
    return p;
}

@vertex
fn vertex(v: Vertex) -> Out {
    let t = v.position.x;
    let side = v.position.y;
    let strand = v.a.x;
    // Streams past the count are folded away.
    let live = step(strand, u_count() - 0.5);

    let dice = hash31(strand * 3.77 + u_seed() * 1.31 + 0.5);
    let bearing = dice.x * TAU;
    let r_dice = dice.y;
    let tilt = (dice.z - 0.5) * 2.0 * u_inclination();
    let phase = hash11(strand * 9.13 + u_seed() + 4.7);

    // Each stream runs its own loop of the fall on the cast's age, so the disc starts populated.
    let fall = max(u_fall_time(), 0.05);
    let head = fract(u_age() / fall + phase);
    let tau = head - (1.0 - t) * (u_trail_time() / fall);

    let lift = vec3<f32>(0.0, floor_height(), 0.0);
    let here = orbit_at(tau, bearing, r_dice, tilt) + lift;
    let back = orbit_at(tau - 0.015, bearing, r_dice, tilt) + lift;
    var tangent = here - back;
    if (length(tangent) > 1e-6) {
        tangent = normalize(tangent);
    } else {
        tangent = vec3<f32>(0.0, 1.0, 0.0);
    }

    // The ribbon turned edge-on to the eye.
    let to_camera = normalize(view.world_position - here);
    var binormal = cross(tangent, to_camera);
    let bl = length(binormal);
    if (bl > 1e-4) {
        binormal = binormal / bl;
    } else {
        binormal = vec3<f32>(1.0, 0.0, 0.0);
    }

    let taper = pow(clamp(t, 0.0, 1.0), max(u_width_curve(), 0.01));
    var half_width = u_width() * mix(u_width_tail(), 1.0, taper);
    half_width *= mix(1.0, u_width_near(), clamp(head, 0.0, 1.0));

    let appear = smoothstep(0.0, max(u_enter(), 1e-3), head);
    let vanish = 1.0 - smoothstep(1.0 - max(u_exit(), 1e-3), 1.0, head);

    let world = here + binormal * side * half_width * live;

    var o: Out;
    o.alpha = appear * vanish * u_fade() * clamp(u_open(), 0.0, 1.0) * live;
    o.t = t;
    o.side = side;
    o.tau = head;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.alpha < 0.003) {
        discard;
    }

    let v = clamp(abs(in.side), 0.0, 1.0);
    let profile = pow(1.0 - v, max(u_core_sharp(), 0.05));

    // How far down the well the stream is, and how near the head of its own tail, weighted by heat.
    let heat = clamp(mix(in.t, in.tau, clamp(u_heat(), 0.0, 1.0)), 0.0, 1.0);
    let body = mix(u_color_tail(), u_color_head(), heat);

    var colour = mix(u_color_halo(), body, profile);
    colour = mix(colour, u_color_core(), smoothstep(0.55, 1.0, profile) * heat);

    var alpha = profile * in.alpha * u_opacity();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.003) {
        discard;
    }

    colour *= u_glow() * u_global_glow();
    return vec4<f32>(glow(colour) * alpha, 0.0);
}
