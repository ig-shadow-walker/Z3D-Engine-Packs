// The snare's cage (after threejs-vfx's SnareMaterial.js): a tower of lightning standing on a
// point. One mesh of ribbons, every one placed here by its role: the leash (hand to target, hugging
// the floor, while the cast travels), the column (helical strands climbing from a pinched throat
// and opening as they rise), the tendrils (arcs crawling outward over the floor from the column's
// foot) and the rim (short arcs skittering around the trap's edge). A ribbon's role is decided
// from its index and the four counts, so one mesh and two draws cover the whole spell; the path
// is kinked by octaves of value noise with a linear ramp, and the ribbon is turned to face the
// camera. It's drawn twice (`CAGE_GLOW`): the wide halo, then the hot core.
//
// Per vertex: position (t, side -1 or 1, 0); a = (the ribbon's index, 0, 0, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::hash11;
import z3d_pack_spellbook::shaders::common::{glow, soft};

const CAGE_GLOW: bool = false;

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
    @location(2) dim: f32,
    @location(3) flash: f32,
    @location(4) view_depth: f32,
}

// Value noise with a linear ramp: sharp corners.
fn vnoise(x: f32, seed: f32) -> f32 {
    let i = floor(x);
    let f = x - i;
    return mix(hash11(i + seed), hash11(i + 1.0 + seed), f) * 2.0 - 1.0;
}

// `span` is the path's length in metres, so the jitter scale stays kinks a metre whatever the
// ribbon's role.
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

// A point on a ribbon's unkinked path. `f` is its place among its role's ribbons (0 to 1), `t`
// how far along it.
fn path_at(role: f32, f: f32, seed: f32, t: f32) -> vec3<f32> {
    if (role < 0.5) {
        // The leash: the hand to the travelling tip, dragged down onto the floor.
        var p = mix(u_hand(), u_front(), t);
        p.y += u_leash_sag() * sin(t * PI);
        p.y = max(p.y, u_leash_cling());
        return p;
    }

    if (role < 1.5) {
        // The column: a helix about the vertical axis, a pinched throat at the floor opening as
        // it climbs, flaring into a crown at the top.
        let a = f * TAU + (t * u_column_twist() + time() * u_column_spin()) * TAU;
        let r = u_radius() * (mix(u_throat(), u_column_spread(), pow(t, max(u_column_curve(), 0.01))) + u_column_flare() * smoothstep(0.72, 1.0, t));
        var p = u_centre() + vec3<f32>(cos(a), 0.0, sin(a)) * r;
        p.y = pow(t, max(u_height_curve(), 0.01)) * u_height();
        return p;
    }

    if (role < 2.5) {
        // A tendril: outward from the column's foot, its bearing veering as it goes so it reads
        // as a searching arc and not a spoke.
        let veer = (hash11(seed + 5.0) - 0.5) * 2.0 * u_tendril_wander();
        let a = f * TAU + time() * u_tendril_spin() * TAU + hash11(seed) * 0.4 + veer * pow(t, 1.4);
        let r = u_radius() * mix(u_tendril_inner(), u_tendril_reach(), pow(t, max(u_tendril_curve(), 0.01)));
        var p = u_centre() + vec3<f32>(cos(a), 0.0, sin(a)) * r;
        p.y = u_tendril_hug() + u_tendril_arch() * sin(t * PI);
        return p;
    }

    // The rim: a short arc of the boundary circle, travelling around it.
    let a = (f + time() * u_rim_speed()) * TAU + hash11(seed) * 0.3 + t * u_rim_span() * TAU;
    let r = u_radius() * (1.0 + u_rim_jitter() * 0.25 * sin(t * 6.0 + seed));
    var p = u_centre() + vec3<f32>(cos(a), 0.0, sin(a)) * r;
    p.y = u_tendril_hug() + u_rim_height() * sin(t * PI);
    return p;
}

@vertex
fn vertex(v: Vertex) -> Out {
    let t = v.position.x;
    let side = v.position.y;
    let strand = v.a.x;

    // Role and place within it, from the ribbon's index and the four counts.
    let b1 = u_count_leash();
    let b2 = b1 + u_count_column();
    let b3 = b2 + u_count_tendril();
    var role = 0.0;
    var index = strand;
    var count = max(u_count_leash(), 1.0);
    if (strand >= b3) {
        role = 3.0;
        index = strand - b3;
        count = max(u_count_rim(), 1.0);
    } else if (strand >= b2) {
        role = 2.0;
        index = strand - b2;
        count = max(u_count_tendril(), 1.0);
    } else if (strand >= b1) {
        role = 1.0;
        index = strand - b1;
        count = max(u_count_column(), 1.0);
    }
    let f = index / count;

    // Re-rolled every strike: the whole cage jumps to a new shape.
    let strike = floor(time() * max(u_restrike(), 0.01));
    let seed = hash11(strand * 7.13 + u_seed() + strike * 3.77) * 97.0;

    // The role's kink, width, brightness and length.
    var amp = u_leash_kink();
    var width_mul = u_leash_width();
    var span = max(length(u_front() - u_hand()), 0.01);
    var dim = 1.0;
    if (role > 2.5) {
        amp = u_rim_kink();
        width_mul = u_rim_width();
        dim = u_rim_dim();
        span = max(u_radius() * u_rim_span() * TAU, 0.01);
    } else if (role > 1.5) {
        amp = u_tendril_kink();
        width_mul = u_tendril_width();
        dim = u_tendril_dim();
        span = max(u_radius() * max(u_tendril_reach() - u_tendril_inner(), 0.05), 0.01);
    } else if (role > 0.5) {
        amp = u_column_kink();
        width_mul = u_column_width();
        span = max(u_height(), 0.01);
    }

    // The path and its frame.
    let step_ = 0.02;
    let here = path_at(role, f, seed, t);
    let behind = path_at(role, f, seed, max(t - step_, 0.0));
    let ahead = path_at(role, f, seed, min(t + step_, 1.0));
    var tangent = ahead - behind;
    if (length(tangent) > 1e-5) {
        tangent = normalize(tangent);
    } else {
        tangent = vec3<f32>(0.0, 1.0, 0.0);
    }
    // The column is nearly vertical, so its frame is built from a different axis.
    var up_ref = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(tangent.y) > 0.9) {
        up_ref = vec3<f32>(1.0, 0.0, 0.0);
    }
    let n1 = normalize(cross(tangent, up_ref));
    let n2 = normalize(cross(tangent, n1));

    // The kinks, pinned at both ends so every ribbon is rooted.
    let pinch = max(u_pinch(), 1e-3);
    let ends = smoothstep(0.0, pinch, t) * smoothstep(0.0, pinch, 1.0 - t);
    var k = kink(t, seed, span) * amp * u_jitter() * ends;

    // The leash is a bundle: its strands fan apart in the middle.
    if (role < 0.5) {
        let fan = (f - 0.5) * 2.0 * u_leash_spread();
        k += vec2<f32>(cos(seed), sin(seed)) * fan * ends;
    }

    var offset = n1 * k.x + n2 * k.y;
    // Floor crawlers stay on the floor: most of their vertical kink is flattened.
    if (role > 1.5) {
        offset.y *= 0.3;
    }

    var here_k = here + offset;
    var next_k = ahead + offset;
    if (role > 1.5) {
        here_k.y = max(here_k.y, u_tendril_hug() * 0.4);
        next_k.y = max(next_k.y, u_tendril_hug() * 0.4);
    }

    let lift = vec3<f32>(0.0, floor_height(), 0.0);

    // Turned to face the camera.
    var tan2 = next_k - here_k;
    if (length(tan2) > 1e-5) {
        tan2 = normalize(tan2);
    } else {
        tan2 = tangent;
    }
    let to_camera = normalize(view.world_position - (here_k + lift));
    var binormal = cross(tan2, to_camera);
    let bl = length(binormal);
    if (bl > 1e-4) {
        binormal = binormal / bl;
    } else {
        binormal = n1;
    }

    let flash = mix(1.0, hash11(floor(time() * u_flicker_speed()) + strand * 3.7 + u_seed()), u_strand_flash());

    var half_width = u_width() * u_width_scale() * width_mul;
    // Tapered at both ends.
    half_width *= mix(1.0, pow(max(sin(clamp(t, 0.0, 1.0) * PI), 0.0), 0.35), 0.85);
    if (role > 0.5 && role < 1.5) {
        half_width *= mix(1.0, u_column_taper(), t);
    }
    half_width *= flash * u_fade();

    let world = here_k + binormal * side * half_width + lift;

    var o: Out;
    o.t = t;
    o.side = side;
    o.dim = dim;
    o.flash = flash;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let v = clamp(abs(in.side), 0.0, 1.0);

    var color: vec3<f32>;
    var profile: f32;
    if (CAGE_GLOW) {
        profile = pow(1.0 - v, max(u_glow_falloff(), 0.05));
        color = mix(u_color_halo(), u_color_outer(), profile);
    } else {
        profile = pow(1.0 - v, max(u_core_sharp(), 0.05));
        color = mix(u_color_outer(), u_color_inner(), smoothstep(0.0, 0.5, profile));
        color = mix(color, u_color_core(), smoothstep(0.45, 1.0, profile));
    }
    var alpha = profile;

    // Quantised: lightning stutters between brightnesses.
    let flicker = 1.0 - u_flicker() * hash11(floor(time() * u_flicker_speed()) + u_seed());

    // Faded at both ends, with the width.
    alpha *= pow(max(sin(clamp(in.t, 0.0, 1.0) * PI), 0.0), 0.35);

    alpha *= flicker * in.flash * in.dim * u_fade() * u_pass_opacity() * u_opacity();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.003) {
        discard;
    }

    color *= u_glow() * u_global_glow();
    return vec4<f32>(glow(color) * alpha * fx.globals.z, 0.0);
}
