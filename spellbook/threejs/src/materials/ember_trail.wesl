// The ember trails (after threejs-vfx's EmberTrailMaterial.js): one camera-facing ribbon per bird
// of a Swarm flock. A trail is not a recording: it is the same closed-form flock path evaluated
// backwards in the bird's own clock, so it always passes through its bird and reshapes with it.
//
// `lead_at`, `cell_of` and `agent_at` are a MIRROR of vfx/swarm.wesl's: if the flock's path
// changes, this changes with it. The path numbers have Swarm's own names and are copied from the
// flock every frame (vfx/swarm.rs `Swarm::path`, swarm.ts `uniforms`).
//
// Per vertex: position = (v, side, 0) with v 0 at the tail and 1 at the head, side -1 or +1;
// a = (the bird's seed, its slot in the flock, 0, 0), the flock's own per-agent numbers.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::noise::{hash11, hash31, curl_noise, rot2};
import z3d_pack_spellbook::shaders::common::{glow, soft, gradient4};

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
// The step back for the tangent, in seconds (not the node spacing, which changes with the span).
const H: f32 = 0.03;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // 0 tail, 1 head; -1..1 across.
    @location(0) along: f32,
    @location(1) across: f32,
    @location(2) seed: f32,
    @location(3) view_depth: f32,
    @location(4) alpha: f32,
}

// A zero-length basis vector would be a NaN ribbon.
fn safe_normalize(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let l2 = dot(v, v);
    if (l2 > 1e-8) {
        return v * inverseSqrt(l2);
    }
    return fallback;
}

fn mod3(x: vec3<f32>, y: vec3<f32>) -> vec3<f32> {
    return x - y * floor(x / y);
}

// ---- Mirror of vfx/swarm.wesl ----

fn lead_at(s: f32) -> vec3<f32> {
    let mode = i32(u_lead_mode() + 0.5);
    if (mode == 2) {
        let a = s * TAU * u_orbit_turns();
        return u_lead_b() + vec3<f32>(cos(a), 0.0, sin(a)) * u_orbit_radius() + vec3<f32>(0.0, u_orbit_height(), 0.0);
    }
    if (mode == 1) {
        let t = clamp(s, -0.5, 1.0);
        var p = mix(u_lead_a(), u_lead_b(), t);
        p.y += u_lead_rise() * sin(PI * clamp(t, 0.0, 1.0));
        return p;
    }
    return u_lead_b();
}

fn cell_of(idx: f32, l: vec3<f32>) -> vec3<f32> {
    let cell = mod3(vec3<f32>(idx, floor(idx / l.x), floor(idx / (l.x * l.y))), l);
    let shift = floor(hash31(u_seed() * 13.0 + 0.7) * l);
    return mod3(cell + shift, l);
}

fn agent_at(dice: vec3<f32>, idx: f32, dt: f32) -> vec3<f32> {
    let l = max(vec3<f32>(1.0), floor(u_lattice()));
    let cell = cell_of(idx, l);
    let centred = cell - (l - 1.0) * 0.5;

    var lag_n = 0.0;
    if (l.z > 1.0) {
        lag_n = cell.z / (l.z - 1.0);
    }
    let lag = u_lag() * lag_n;

    let t = time() + dt;
    let home = lead_at(u_lead_s() + (dt - lag) * u_lead_rate());

    var plane = vec2<f32>(centred.x * u_spacing_side(), centred.y * u_spacing_up());
    plane += (dice.xy - 0.5) * (2.0 * u_jitter());
    plane = rot2(t * u_churn() + dice.z * TAU * 0.15 + u_seed()) * plane;
    plane *= 1.0 + u_breathe() * sin(t * u_breathe_rate() + dice.y * TAU);

    var pos = home + u_side_axis() * plane.x + vec3<f32>(0.0, plane.y, 0.0);
    pos += curl_noise(pos * u_wander_scale() + vec3<f32>(0.0, t * u_wander_speed(), 0.0) + dice.z * 17.0) * u_wander();

    return mix(home, pos, clamp(u_gather(), 0.0, 1.0));
}

// ---- The ribbon ----

@vertex
fn vertex(v: Vertex) -> Out {
    let along = clamp(v.position.x, 0.0, 1.0);
    let side = v.position.y;
    let seed = v.a.x;
    let strand = v.a.y;

    // The flock's own hash off the same seed: this ribbon is threaded through that bird.
    let dice = hash31(seed * 91.7 + 3.1);

    let span = max(u_span(), 0.0);
    let back = -(1.0 - along) * span;
    var p = agent_at(dice, strand, back);

    let behind = agent_at(dice, strand, back - H);
    let tangent = safe_normalize(p - behind, u_forward());

    let lifted = vec3<f32>(0.0, floor_height(), 0.0);
    let view_dir = safe_normalize(view.world_position - (p + lifted), vec3<f32>(0.0, 0.0, 1.0));
    let across = safe_normalize(cross(tangent, view_dir), u_side_axis());

    // Embers slump and drift apart behind the bird, keyed off the sample's age.
    let age = (1.0 - along) * span;
    p.y += u_lift() * age - u_sag() * age * age;
    p += curl_noise(p * u_wobble_scale() + vec3<f32>(0.0, time() * u_wobble_speed(), 0.0) + dice.z * 29.0) * (u_wobble() * age);

    let w = u_width() * pow(along, max(u_width_taper(), 0.01));
    let world = p + across * (side * w) + lifted;

    let spread = clamp(u_reveal_spread(), 0.0, 1.0);
    let threshold = dice.z * (1.0 - spread);
    let r = clamp((clamp(u_reveal(), 0.0, 1.0) - threshold) / max(u_reveal_spread(), 1e-3), 0.0, 1.0);

    var o: Out;
    o.alpha = r * r * (3.0 - 2.0 * r) * u_fade();
    o.along = along;
    o.across = side;
    o.seed = seed;
    o.view_depth = -(view.view_from_world * vec4<f32>(world, 1.0)).z;
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.alpha < 0.004) {
        discard;
    }

    // Triangular across the ribbon, raised to a power.
    let body = pow(max(0.0, 1.0 - abs(in.across)), max(u_core(), 0.05));
    let along = mix(1.0, in.along, clamp(u_head_bias(), 0.0, 1.0));

    var alpha = body * along * in.alpha * u_opacity();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    let t = clamp(u_tint() + (1.0 - in.along) * u_tint_along() + u_tint_jitter() * (hash11(in.seed * 51.3) - 0.5) * 2.0, 0.0, 1.0);
    var colour = gradient4(u_color_a(), u_color_b(), u_color_c(), u_color_d(), t);
    colour *= u_glow() * u_global_glow();

    return vec4<f32>(glow(colour) * clamp(alpha, 0.0, 1.0) * fx.globals.z, 0.0);
}
