// A lightning bolt (after threejs-vfx's LightningMaterial.js): a bundle of filaments from a hand
// to an impact point, the whole of it placed here. A vertex arrives as (t, side): how far along
// the bolt it is and which edge of the ribbon it's on. Three things stack to make the shape: the
// axis (a straight line bowed by the sag), the fan (each filament's own offset in the plane
// across the axis, opening toward the target and rolling about it) and the kinks (octaves of
// value noise with a linear ramp: the corners are what make it lightning). The ribbon is turned
// to face the camera. It's drawn twice (`u_pass()`): 1 the wide halo, 0 the hot core.
//
// Per vertex: position (t, side -1 or 1, 0); a = (the filament's index, 0, 0, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::hash11;
import z3d_pack_spellbook::shaders::common::{glow, soft};

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) t: f32,
    @location(1) side: f32,
    @location(2) strand: f32,
    @location(3) flash: f32,
    @location(4) view_depth: f32,
}

// Value noise with a linear ramp: sharp corners.
fn vnoise(x: f32, seed: f32) -> f32 {
    let i = floor(x);
    let f = x - i;
    return mix(hash11(i + seed), hash11(i + 1.0 + seed), f) * 2.0 - 1.0;
}

// One filament's offset from the axis, in the plane across it. `span` is the cast's length, so
// the jitter scale stays kinks a metre however far the bolt reaches.
fn kink(t: f32, seed: f32, span: f32) -> vec2<f32> {
    var o = vec2<f32>(0.0);
    var amp = 1.0;
    var freq = max(u_jitter_scale(), 0.01) * span;
    var scroll = time() * u_crawl();
    for (var i = 0; i < 5; i++) {
        let on = step(f32(i), u_octaves() - 1.0);
        o.x += on * amp * vnoise(t * freq + scroll, seed + 13.0 * f32(i));
        o.y += on * amp * vnoise(t * freq + scroll * 1.17, seed + 71.3 + 13.0 * f32(i));
        amp *= u_jitter_falloff();
        freq *= 2.0;
        scroll *= 1.63;
    }
    return o;
}

fn bolt_point(t: f32, seed: f32, radial: f32, n1: vec3<f32>, n2: vec3<f32>, span: f32) -> vec3<f32> {
    var axis = mix(u_origin(), u_target(), t);
    axis.y += u_sag() * sin(t * PI);

    // Pinned at the hand always, and at the target as hard as the converge setting asks.
    let pinch = max(u_pinch(), 1e-3);
    let ends = smoothstep(0.0, pinch, t) * mix(1.0, smoothstep(0.0, pinch, 1.0 - t), clamp(u_converge(), 0.0, 1.0));

    var offset = kink(t, seed, span) * u_jitter() * ends;

    let angle = seed * TAU + (t * u_twist() + time() * u_twist_speed()) * TAU;
    let reach = mix(u_spread_near(), u_spread(), pow(clamp(t, 0.0, 1.0), max(u_spread_curve(), 0.01)));
    offset += vec2<f32>(cos(angle), sin(angle)) * reach * radial;

    return axis + n1 * offset.x + n2 * offset.y;
}

@vertex
fn vertex(v: Vertex) -> Out {
    let t = v.position.x;
    let side = v.position.y;
    let strand = v.a.x;

    // The frame the offsets live in. The axis tilts down from the hand, so the cast's side is
    // only nearly at right angles to it.
    let delta = u_target() - u_origin();
    let span = max(length(delta), 0.01);
    let dir = delta / span;
    var n1 = u_side() - dir * dot(u_side(), dir);
    if (length(n1) > 1e-4) {
        n1 = normalize(n1);
    } else {
        n1 = normalize(cross(dir, vec3<f32>(0.0, 1.0, 0.0)));
    }
    let n2 = normalize(cross(dir, n1));

    // Which filament this is, and the shape it's wearing: the strike number snaps every filament
    // onto a new shape, and the crawl slides it in between.
    let strike = floor(time() * max(u_restrike(), 0.01));
    let seed = hash11(strand * 7.13 + u_seed() + strike * 3.77) * 97.0;
    var radial = 0.0;
    if (u_strands() > 1.0) {
        radial = strand / (u_strands() - 1.0);
    }

    let here = bolt_point(t, seed, radial, n1, n2, span);

    // The tangent by a finite difference, mirrored at the far end.
    let step_ = 0.02;
    var ahead = t + step_;
    var flip = 1.0;
    if (ahead > 1.0) {
        ahead = t - step_;
        flip = -1.0;
    }
    let next = bolt_point(ahead, seed, radial, n1, n2, span);
    var tangent = (next - here) * flip;
    if (length(tangent) > 1e-5) {
        tangent = normalize(tangent);
    } else {
        tangent = dir;
    }

    // The ribbon is turned to face the camera (the bolt is in cast space: the floor at 0).
    let lifted = here + vec3<f32>(0.0, floor_height(), 0.0);
    let to_camera = normalize(view.world_position - lifted);
    var binormal = cross(tangent, to_camera);
    let bl = length(binormal);
    if (bl > 1e-4) {
        binormal = binormal / bl;
    } else {
        binormal = n1;
    }

    // A stuttering blink a filament, on the flicker's clock.
    let flash = mix(1.0, hash11(floor(time() * u_flicker_speed()) + strand * 3.7 + u_seed()), u_strand_flash());

    var half_width = u_width() * u_width_scale();
    half_width *= mix(1.0, u_width_tip(), pow(clamp(t, 0.0, 1.0), max(u_width_curve(), 0.01)));
    half_width *= mix(u_core_width(), 1.0, radial);
    half_width *= flash * u_fade();
    // Filaments past the count are folded away.
    half_width *= step(strand, u_strands() - 0.5);

    let world = lifted + binormal * side * half_width;

    var o: Out;
    o.t = t;
    o.side = side;
    o.strand = radial;
    o.flash = flash;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // Ahead of the strike front there's no bolt yet: the ribbon is drawn whole and clipped here,
    // so its shape never changes as the front travels.
    let tip = max(u_tip_length(), 1e-3);
    let drawn = smoothstep(u_progress(), u_progress() - tip, in.t);
    if (drawn <= 0.002) {
        discard;
    }

    let v = clamp(abs(in.side), 0.0, 1.0);

    var color: vec3<f32>;
    var profile: f32;
    if (u_pass() > 0.5) {
        profile = pow(1.0 - v, max(u_glow_falloff(), 0.05));
        color = mix(u_color_halo(), u_color_outer(), profile);
    } else {
        profile = pow(1.0 - v, max(u_core_sharp(), 0.05));
        color = mix(u_color_outer(), u_color_inner(), smoothstep(0.0, 0.5, profile));
        color = mix(color, u_color_core(), smoothstep(0.45, 1.0, profile));
    }
    var alpha = profile;

    // The leading edge is where the air is breaking down.
    color += u_color_core() * smoothstep(u_progress() - tip * 2.0, u_progress(), in.t) * u_tip_glow();

    // Quantised: lightning stutters between brightnesses.
    let flicker = 1.0 - u_flicker() * hash11(floor(time() * u_flicker_speed()) + u_seed());

    alpha *= drawn * flicker * in.flash * u_fade() * u_pass_opacity() * u_opacity();
    alpha *= mix(1.0, clamp(u_branch_dim(), 0.0, 1.0), in.strand);
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.003) {
        discard;
    }

    color *= u_glow() * u_global_glow();
    return vec4<f32>(glow(color) * alpha, 0.0);
}
