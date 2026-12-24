// Arcane Volley's bolts (after threejs-vfx's VolleyMaterial.js): every bolt flies a Lissajous
// figure from the hand to the target, worked out here from `q`, the bolt's whole life in one
// number: -1 the start of the wind-up (circling the hand), 0 the release, 0..1 the flight and
// 1 the target, exactly (the weave is multiplied by (1 - tau)^decay, zero at tau = 1). Each bolt
// has its own frequency ratio, so no two trace the same figure.
// Drawn twice (`u_pass()`): 0 the trails, a ribbon per bolt sampled back along its own flight
// from `q_head` to `q_tail`; 1 the heads, a camera-facing quad per bolt at `q_head`.
//
// Per vertex: trails position (v 0..1 tail to head, side -1 or 1, 0); heads position (corner x,
// corner y, 0); a = (the bolt's index, 0, 0, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::hash11;
import z3d_pack_spellbook::shaders::common::{glow, soft, gradient4};

const TAU: f32 = 6.283185307179586;
const MAX_BOLTS: u32 = 8u;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Trails: (v, side); heads: the quad's corner.
    @location(0) local: vec2<f32>,
    @location(1) flash: f32,
    @location(2) view_depth: f32,
}

struct Frame {
    dir: vec3<f32>,
    n1: vec3<f32>,
    n2: vec3<f32>,
}

// The plane across the flight the weave lives in: the cast's side made square to it.
fn volley_frame() -> Frame {
    let delta = u_target() - u_hand();
    let span = max(length(delta), 0.01);
    var f: Frame;
    f.dir = delta / span;
    var n1 = u_side() - f.dir * dot(u_side(), f.dir);
    if (length(n1) > 1e-4) {
        n1 = normalize(n1);
    } else {
        n1 = normalize(cross(f.dir, vec3<f32>(0.0, 1.0, 0.0)));
    }
    f.n1 = n1;
    f.n2 = normalize(cross(f.dir, n1));
    return f;
}

// This bolt's lateral : vertical frequency pair.
fn bolt_ratio(bolt: f32) -> vec2<f32> {
    var r = u_ratio(0u).xy;
    for (var i = 0u; i < MAX_BOLTS; i++) {
        if (f32(i) == bolt) {
            r = u_ratio(i).xy;
        }
    }
    return r;
}

// Where bolt `bolt` is at `q`, in cast space.
fn bolt_point(bolt: f32, q: f32, f: Frame) -> vec3<f32> {
    let tau = clamp(q, 0.0, 1.0);
    let wind = clamp(q, -1.0, 0.0);

    let ratio = bolt_ratio(bolt);
    var phase = (bolt / max(u_count(), 1.0)) * TAU + u_seed();
    // Turning while it's held, frozen the moment it leaves.
    phase += wind * u_orbit_turns() * TAU;

    // The ring opens from orbit_start to full over the wind-up, and is exactly 1 at release.
    let grow = pow(clamp(1.0 + wind, 0.0, 1.0), max(u_charge_curve(), 0.05));
    let gate = mix(u_orbit_start(), 1.0, grow);
    let decay = pow(1.0 - tau, max(u_weave_decay(), 0.01)) * gate;

    var base = mix(u_hand(), u_target(), pow(tau, max(u_path_curve(), 0.05)));
    base += f.n1 * (u_weave_side() * decay * sin(TAU * ratio.x * u_weave_turns() * tau + phase));
    base += f.n2 * (u_weave_up() * decay * sin(TAU * ratio.y * u_weave_turns() * tau + phase + u_weave_phase()));
    return base;
}

@vertex
fn vertex(v: Vertex) -> Out {
    let strand = v.a.x;
    let f = volley_frame();
    // Bolts past the count are folded away.
    let live = step(strand, u_count() - 0.5);
    let floor_lift = vec3<f32>(0.0, floor_height(), 0.0);

    var o: Out;
    var world: vec3<f32>;
    if (u_pass() > 0.5) {
        o.local = v.position.xy;
        o.flash = 1.0;
        let here = bolt_point(strand, u_q_head(), f) + floor_lift;
        let m = view.view_from_world;
        let right = vec3<f32>(m[0][0], m[1][0], m[2][0]);
        let up = vec3<f32>(m[0][1], m[1][1], m[2][1]);
        let size = u_size() * u_fade() * live;
        world = here + (right * v.position.x + up * v.position.y) * size;
    } else {
        let t = v.position.x;
        let side = v.position.y;
        o.local = vec2<f32>(t, side);

        let q = mix(u_q_tail(), u_q_head(), t);
        let here = bolt_point(strand, q, f);

        // The tangent along the flight, so a ribbon whose ends meet still has a direction.
        let dq = max(abs(u_q_head() - u_q_tail()), 1e-3) * 0.05;
        var flip = 1.0;
        var other = q + dq;
        if (other > 1.0) {
            other = q - dq;
            flip = -1.0;
        }
        let next = bolt_point(strand, other, f);
        var tangent = (next - here) * flip;
        if (length(tangent) > 1e-5) {
            tangent = normalize(tangent);
        } else {
            tangent = f.dir;
        }

        let lifted = here + floor_lift;
        let to_camera = normalize(view.world_position - lifted);
        var binormal = cross(tangent, to_camera);
        let bl = length(binormal);
        if (bl > 1e-4) {
            binormal = binormal / bl;
        } else {
            binormal = f.n1;
        }

        let flash = mix(1.0, hash11(floor(time() * u_flicker_speed()) + strand * 5.1 + u_seed()), u_flicker());
        o.flash = flash;

        // Tapered to a point at the tail; the head keeps its width.
        let half_width = u_width() * pow(clamp(t, 0.0, 1.0), max(u_taper(), 0.05)) * flash * u_fade() * live;
        world = lifted + binormal * side * half_width;
    }
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (u_pass() > 0.5) {
        let r = length(in.local);
        if (r > 1.0) {
            discard;
        }
        let core = pow(clamp(1.0 - r, 0.0, 1.0), max(u_core_sharp(), 0.05));
        let bloom = pow(clamp(1.0 - r, 0.0, 1.0), max(u_soft(), 0.05));
        let color = (u_color_core() * core + u_color_rim() * bloom) * u_glow() * u_global_glow();
        var alpha = clamp(core + bloom * 0.6, 0.0, 1.0) * u_opacity() * u_fade();
        alpha *= soft(in.clip, in.view_depth, u_soft_fade());
        if (alpha < 0.004) {
            discard;
        }
        return vec4<f32>(glow(color) * alpha, 0.0);
    }

    let v = clamp(abs(in.local.y), 0.0, 1.0);
    // Core and halo in one pass: added light is a sum either way.
    let core = pow(clamp(1.0 - v / max(u_core_width(), 1e-3), 0.0, 1.0), max(u_core_sharp(), 0.05));
    let halo = pow(1.0 - v, max(u_halo_falloff(), 0.05)) * u_halo_opacity();

    // Four stops from the tail to the head: the ribbon is the history.
    let tint = gradient4(u_color_a(), u_color_b(), u_color_c(), u_color_d(), clamp(in.local.x, 0.0, 1.0));

    let ends = smoothstep(0.0, 0.12, in.local.x);
    var alpha = (core + halo) * ends * in.flash * u_fade() * u_opacity();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.003) {
        discard;
    }
    let color = tint * (core + halo) * u_glow() * u_global_glow();
    return vec4<f32>(glow(color) * alpha, 0.0);
}
