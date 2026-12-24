// Filaments on parametric paths (after threejs-vfx's vfx/FilamentPaths.js): a strip of ribbons
// whose every vertex arrives as (t, side), how far along its filament it is and which edge of
// the ribbon it's on, and leaves as a world position. A filament's role is found by testing its
// index against the live counts of four role slots, and the role picks the path it's threaded
// along: a bolt, a coil, an orbit, a crawling tendril, an arc round a rim, a chain through
// scattered nodes, a hanging catenary, a collapsing spiral or a branching crack.
//
// Three stages: the path (the role's centreline), the frame (a tangent by finite difference and
// two normals off it) and the kinks (octaves of value noise with a linear ramp: the corners are
// what make it lightning). The ribbon is turned to face the camera. It's drawn twice
// (`u_pass()`): 1 the wide halo, 0 the hot core.
//
// Per vertex: position (t, side -1 or 1, 0); a = (the filament's index, 0, 0, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::hash11;
import z3d_pack_spellbook::shaders::common::{glow, soft, glsl_mod};
import z3d_pack_spellbook::vfx::hook_fields::{disrupt_at, disrupt_shade};

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
const ROLES: i32 = 4;
const NODES: i32 = 12;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) side: f32,
    @location(1) dim: f32,
    @location(2) flash: f32,
    @location(3) lit: f32,
    @location(4) drawn: f32,
    @location(5) tip: f32,
    @location(6) end_fade: f32,
    @location(7) view_depth: f32,
    // The disruption field here (scene hooks).
    @location(8) disrupt: f32,
}

// One role slot as a filament wears it.
struct Role {
    mode: f32,
    // The two anchors, metres: start and end, or centre and axis reference.
    a: vec3<f32>,
    b: vec3<f32>,
    // The mode's own numbers (listed at each path below).
    shape: vec4<f32>,
    shape2: vec4<f32>,
    // Kink amplitude, width multiplier, dim, ground damp.
    style: vec4<f32>,
    // Fade start, fade end, taper start, taper end.
    ends: vec4<f32>,
    // Progress, tip length, floor height (m), tip glow.
    draw: vec4<f32>,
    // This filament's place in its role, 0..1, half-open.
    f: f32,
    // Its own dice, re-rolled on every strike.
    seed: f32,
}

struct Frame {
    dir: vec3<f32>,
    n1: vec3<f32>,
    n2: vec3<f32>,
}

fn read_role(i: i32) -> Role {
    let n = u32(i);
    var modes = u_mode();
    var r: Role;
    r.mode = modes[i];
    r.a = u_from(n).xyz;
    r.b = u_to(n).xyz;
    r.shape = u_shape(n);
    r.shape2 = u_shape2(n);
    r.style = u_style(n);
    r.ends = u_ends(n);
    r.draw = u_draw(n);
    r.f = 0.0;
    r.seed = 0.0;
    return r;
}

// Value noise with a linear ramp: piecewise-linear output, sharp corners.
fn vnoise(x: f32, seed: f32) -> f32 {
    let i = floor(x);
    let f = x - i;
    return mix(hash11(i + seed), hash11(i + 1.0 + seed), f) * 2.0 - 1.0;
}

fn coshf(x: f32) -> f32 {
    return 0.5 * (exp(x) + exp(-x));
}

// One filament's offset from its path, in the plane across it. `span` is the path's length, so
// the jitter scale stays kinks a metre whether the filament is a 20 m whip or a 1 m hop.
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

// The unit tangent and two normals of the segment from a to b. The world's up is swapped for
// its side on paths that run nearly vertical, where it would give no frame.
fn axis_frame(a: vec3<f32>, b: vec3<f32>) -> Frame {
    let d = b - a;
    let len = length(d);
    var fr: Frame;
    fr.dir = vec3<f32>(0.0, 1.0, 0.0);
    if (len > 1e-4) {
        fr.dir = d / len;
    }
    var up = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(fr.dir.y) > 0.9) {
        up = vec3<f32>(1.0, 0.0, 0.0);
    }
    fr.n1 = normalize(cross(fr.dir, up));
    fr.n2 = normalize(cross(fr.dir, fr.n1));
    return fr;
}

// The chain's lateral, taken flat so its lift is straight up.
fn chain_lateral(r: Role) -> vec3<f32> {
    let d = r.b - r.a;
    let ground = vec3<f32>(d.x, 0.0, d.z);
    if (length(ground) > 1e-4) {
        return normalize(cross(vec3<f32>(0.0, 1.0, 0.0), normalize(ground)));
    }
    return vec3<f32>(1.0, 0.0, 0.0);
}

// One chain node from its fractions (along, lateral, lift). The same line runs on the CPU.
fn node_world(f: vec4<f32>, r: Role, lat: vec3<f32>) -> vec3<f32> {
    return mix(r.a, r.b, f.x) + lat * (f.y * r.shape.x) + vec3<f32>(0.0, 1.0, 0.0) * (f.z * r.shape.y);
}

// The role's centreline at t, before any kink.
fn path_at(t: f32, r: Role) -> vec3<f32> {
    if (r.mode < 0.5) {
        // LINE: the bolt.
        // shape  = (sag m, spread near m, spread m, spread curve)
        // shape2 = (twist turns, twist speed turns/s, converge, -)
        let fr = axis_frame(r.a, r.b);
        var p = mix(r.a, r.b, t);
        p.y += r.shape.x * sin(t * PI);
        // Each filament's own offset in the plane across the axis, opening from the near spread
        // to the far one and rolling with the twist: this is what tells one filament from the next.
        let a = r.seed * TAU + (t * r.shape2.x + time() * r.shape2.y) * TAU;
        let reach = mix(r.shape.y, r.shape.z, pow(clamp(t, 0.0, 1.0), max(r.shape.w, 0.01)));
        return p + (fr.n1 * cos(a) + fr.n2 * sin(a)) * reach * r.f;
    }

    if (r.mode < 1.5) {
        // HELIX: a coil round the axis.
        // shape  = (radius m, radius end m, turns, spin turns/s)
        // shape2 = (sag m, phase spread, taper curve, -)
        let fr = axis_frame(r.a, r.b);
        var p = mix(r.a, r.b, t);
        p.y += r.shape2.x * sin(t * PI);
        let a = (r.f * r.shape2.y + t * r.shape.z + time() * r.shape.w) * TAU;
        let rad = mix(r.shape.x, r.shape.y, pow(clamp(t, 0.0, 1.0), max(r.shape2.z, 0.01)));
        return p + (fr.n1 * cos(a) + fr.n2 * sin(a)) * rad;
    }

    if (r.mode < 2.5) {
        // ORBIT: great slow loops round a point.
        // shape  = (radius m, arc turns, spin turns/s, wobble)
        // shape2 = (tilt rad, tilt spread rad, radius jitter, -)
        // Each filament tips its plane and turns its ascending node by its own dice, so the cage
        // doesn't read as one flat ring; the wobble keeps any of them from a clean circle.
        let fr = axis_frame(r.a, r.b);
        let tilt = r.shape2.x + (hash11(r.seed + 2.7) - 0.5) * r.shape2.y;
        let u = fr.n1;
        let v = fr.n2 * cos(tilt) + fr.dir * sin(tilt);
        let node = hash11(r.seed + 8.3) * TAU;
        let uu = u * cos(node) + v * sin(node);
        let vv = -u * sin(node) + v * cos(node);

        let theta = (r.f + t * r.shape.y + time() * r.shape.z) * TAU;
        var rad = r.shape.x * (1.0 + (hash11(r.seed + 5.1) - 0.5) * r.shape2.z);
        rad *= 1.0 + r.shape.w * sin(theta * 3.0 + r.seed);
        return r.a + (uu * cos(theta) + vv * sin(theta)) * rad;
    }

    if (r.mode < 3.5) {
        // MEANDER: a committed veer running outward.
        // shape  = (inner m, reach m, curve, wander rad)
        // shape2 = (arch m, hug m, spin turns/s, -)
        // The veer is one number a filament, so the tendril curves the same way all along.
        let fr = axis_frame(r.a, r.b);
        let veer = (hash11(r.seed + 5.0) - 0.5) * 2.0 * r.shape.w;
        let a = r.f * TAU + time() * r.shape2.z * TAU + hash11(r.seed) * 0.4 + veer * pow(t, 1.4);
        let rad = mix(r.shape.x, r.shape.y, pow(clamp(t, 0.0, 1.0), max(r.shape.z, 0.01)));
        return r.a + (fr.n1 * cos(a) + fr.n2 * sin(a)) * rad + fr.dir * (r.shape2.y + r.shape2.x * sin(t * PI));
    }

    if (r.mode < 4.5) {
        // RIM: an arc travelling round a boundary.
        // shape  = (radius m, span turns, speed turns/s, lift m)
        // shape2 = (jitter, hug m, phase turns, -)
        let fr = axis_frame(r.a, r.b);
        let a = (r.f + time() * r.shape.z + r.shape2.z) * TAU + hash11(r.seed) * 0.3 + t * r.shape.y * TAU;
        let rad = r.shape.x * (1.0 + r.shape2.x * 0.25 * sin(t * 6.0 + r.seed));
        return r.a + (fr.n1 * cos(a) + fr.n2 * sin(a)) * rad + fr.dir * (r.shape2.y + r.shape.w * sin(t * PI));
    }

    if (r.mode < 5.5) {
        // CHAIN: a polyline through the scattered nodes.
        // shape  = (scatter m, lift m, sag m, bow m)
        // shape2 = (lit cursor in hops, hold hops, overlap hops, tip hops)
        let lat = chain_lateral(r);

        let segs = max(u_node_count() - 1.0, 1.0);
        let x = clamp(t, 0.0, 1.0) * segs;
        let s = min(floor(x), segs - 1.0);
        let u = x - s;

        let n = u32(clamp(s, 0.0, f32(NODES - 2)));
        let fa = u_nodes(n);
        let fb = u_nodes(n + 1u);

        // Straight between nodes: the corners are what say it jumped.
        var p = mix(node_world(fa, r, lat), node_world(fb, r, lat), u);
        let bow_sign = select(-1.0, 1.0, glsl_mod(s, 2.0) < 0.5);
        p += lat * (r.shape.w * bow_sign * sin(u * PI));
        p.y += r.shape.z * sin(u * PI);
        return p;
    }

    if (r.mode < 6.5) {
        // LINK: a sagging catenary.
        // shape  = (slack m, curve, swing m, swing speed rad/s)
        // shape2 = (taut 0..1, spread m, -, -)
        // A true catenary: it leaves its anchors steeper than a parabola does, which reads as weight.
        let fr = axis_frame(r.a, r.b);
        var p = mix(r.a, r.b, t);
        let k = max(r.shape.y, 0.01);
        let bow = (coshf(k) - coshf(k * (2.0 * t - 1.0))) / max(coshf(k) - 1.0, 1e-4);
        p.y -= r.shape.x * (1.0 - clamp(r.shape2.x, 0.0, 1.0)) * bow;
        let swing = sin(time() * r.shape.w + r.seed) * r.shape.z * sin(t * PI);
        return p + fr.n1 * (swing + (r.f - 0.5) * 2.0 * r.shape2.y);
    }

    if (r.mode < 7.5) {
        // SPIRAL_IN: a spiral collapsing as it travels.
        // shape  = (radius m, radius end m, turns, spin turns/s)
        // shape2 = (curve, phase spread, wobble, -)
        let fr = axis_frame(r.a, r.b);
        let e = pow(clamp(t, 0.0, 1.0), max(r.shape2.x, 0.01));
        let p = mix(r.a, r.b, e);
        let theta = (r.f * r.shape2.y + t * r.shape.z + time() * r.shape.w) * TAU;
        let rad = mix(r.shape.x, r.shape.y, e) * (1.0 + r.shape2.z * sin(theta * 2.0 + r.seed));
        return p + (fr.n1 * cos(theta) + fr.n2 * sin(theta)) * rad;
    }

    // CRACK: a branching fracture.
    // shape  = (angle rad, length fraction, depth falloff, spread)
    // shape2 = (start 0..1, sag m, fork bias 0..1, -)
    // Three generations, walked forward: each pass moves the segment onto the child before the
    // next reads it. Filament 0 is always the trunk.
    var a = r.a;
    var b = r.b;
    var depth = 0.0;
    if (r.f > 0.0001) {
        depth = 1.0 + step(mix(0.75, 0.35, clamp(r.shape2.z, 0.0, 1.0)), r.f);
    }

    for (var gen = 0; gen < 2; gen++) {
        if (f32(gen) < depth) {
            let d = b - a;
            let len = length(d);
            var fd = vec3<f32>(0.0, -1.0, 0.0);
            if (len > 1e-4) {
                fd = d / len;
            }
            var up = vec3<f32>(0.0, 1.0, 0.0);
            if (abs(fd.y) > 0.9) {
                up = vec3<f32>(1.0, 0.0, 0.0);
            }
            let m1 = normalize(cross(fd, up));
            let m2 = normalize(cross(fd, m1));

            let at = mix(clamp(r.shape2.x, 0.0, 1.0), 1.0, hash11(r.seed + f32(gen) * 17.0));
            let roll = hash11(r.seed + f32(gen) * 7.3 + 3.1) * TAU;
            let sgn = select(1.0, -1.0, hash11(r.seed + f32(gen) * 5.5) < 0.5);
            let ang = r.shape.x * (1.0 + (hash11(r.seed + f32(gen) * 2.9) - 0.5) * r.shape.w);

            let off = m1 * cos(roll) + m2 * sin(roll);
            let nd = normalize(fd * cos(ang) + off * sin(ang) * sgn);

            let root = mix(a, b, at);
            a = root;
            b = root + nd * len * r.shape.y * pow(max(r.shape.z, 0.01), f32(gen));
        }
    }

    var p = mix(a, b, t);
    p.y += r.shape2.y * sin(t * PI);
    return p;
}

// Metres of path, so the kink frequency means the same thing in every mode.
fn path_span(r: Role) -> f32 {
    let len = length(r.b - r.a);
    if (r.mode < 1.5) {
        // LINE, HELIX
        return max(len, 0.01);
    }
    if (r.mode < 2.5) {
        // ORBIT
        return max(r.shape.x * r.shape.y * TAU, 0.01);
    }
    if (r.mode < 3.5) {
        // MEANDER
        return max(abs(r.shape.y - r.shape.x), 0.05);
    }
    if (r.mode < 4.5) {
        // RIM
        return max(r.shape.x * r.shape.y * TAU, 0.01);
    }
    // CHAIN, LINK, SPIRAL_IN, CRACK
    return max(len, 0.01);
}

// How lit this point of a chain is. The clock is a cursor in hops: a hop is dark until the
// cursor reaches it, holds for `hold` hops, then decays over `overlap` hops.
fn chain_lit(t: f32, r: Role) -> f32 {
    let segs = max(u_node_count() - 1.0, 1.0);
    let x = clamp(t, 0.0, 1.0) * segs;
    let s = min(floor(x), segs - 1.0);
    let u = x - s;

    let d = r.shape2.x - s;
    let hold = max(r.shape2.y, 0.0);
    let over = max(r.shape2.z, 1e-3);
    let tip = max(r.shape2.w, 1e-3);

    let lum = step(0.0, d) * (1.0 - smoothstep(hold, hold + over, d));
    // Inside the hop the front is crossing, only the part behind it exists.
    let drawn = mix(smoothstep(d, d - tip, u), 1.0, step(1.0, d));
    return lum * drawn;
}

@vertex
fn vertex(v: Vertex) -> Out {
    let t = v.position.x;
    let side = v.position.y;
    let strand = v.a.x;

    // Which role this filament is wearing: its index against the live counts, so a role retires
    // the moment its count is zero and the rest close up behind it.
    var role = read_role(0);
    var counts = u_count();
    var local = strand;
    var count = 1.0;
    var acc = 0.0;
    for (var i = 0; i < ROLES; i++) {
        let n = max(counts[i], 0.0);
        if (strand >= acc && strand < acc + n) {
            local = strand - acc;
            count = max(n, 1.0);
            role = read_role(i);
        }
        acc += n;
    }
    // Half-open: 0 and 1 would put two filaments on one bearing in every mode that fans round a circle.
    role.f = local / count;
    // Filaments past every role's count are folded away.
    let live = step(strand, acc - 0.5);

    // The strike number snaps every filament onto a new shape; the crawl in the kinks slides it
    // in between.
    let strike = floor(time() * max(u_restrike(), 0.01));
    role.seed = hash11(strand * 7.13 + u_seed() + strike * 3.77) * 97.0;

    var o: Out;
    o.side = side;
    o.dim = role.style.z;
    o.lit = 1.0;
    if (role.mode > 4.5 && role.mode < 5.5) {
        o.lit = chain_lit(t, role);
    }

    // The frame the offsets live in.
    let step_ = 0.02;
    let here = path_at(t, role);
    let behind = path_at(max(t - step_, 0.0), role);
    let ahead = path_at(min(t + step_, 1.0), role);

    var tangent = ahead - behind;
    if (length(tangent) > 1e-5) {
        tangent = normalize(tangent);
    } else {
        tangent = vec3<f32>(0.0, 1.0, 0.0);
    }
    var up_ref = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(tangent.y) > 0.9) {
        up_ref = vec3<f32>(1.0, 0.0, 0.0);
    }
    let n1 = normalize(cross(tangent, up_ref));
    let n2 = normalize(cross(tangent, n1));

    // The kinks. Only LINE has an end it may leave loose (converge below 1); every other mode is
    // pinched at both ends.
    let pinch = max(u_pinch(), 1e-3);
    var converge = 1.0;
    if (role.mode < 0.5) {
        converge = clamp(role.shape2.z, 0.0, 1.0);
    }
    let ends = smoothstep(0.0, pinch, t) * mix(1.0, smoothstep(0.0, pinch, 1.0 - t), converge);

    let k = kink(t, role.seed, path_span(role)) * role.style.x * u_jitter() * ends;
    var offset = n1 * k.x + n2 * k.y;
    // Ground roles keep their kinks in the floor's plane.
    offset.y *= role.style.w;

    var world = here + offset;
    var next_world = ahead + offset;
    world.y = max(world.y, role.draw.z);
    next_world.y = max(next_world.y, role.draw.z);

    // How much of it exists yet: the ribbon is drawn whole and clipped in the fragment stage, so
    // its shape never changes as the front travels.
    let tip_len = max(role.draw.y, 1e-3);
    o.drawn = smoothstep(role.draw.x, role.draw.x - tip_len, t);
    o.tip = smoothstep(role.draw.x - tip_len * 2.0, role.draw.x, t) * role.draw.w;

    // The ribbon is turned to face the camera (the paths are in cast space: the floor at 0).
    var tan2 = next_world - world;
    if (length(tan2) > 1e-5) {
        tan2 = normalize(tan2);
    } else {
        tan2 = tangent;
    }
    let lifted = world + vec3<f32>(0.0, floor_height(), 0.0);
    let to_camera = normalize(view.world_position - lifted);
    var binormal = cross(tan2, to_camera);
    let bl = length(binormal);
    if (bl > 1e-4) {
        binormal = binormal / bl;
    } else {
        binormal = n1;
    }

    // A stuttering blink a filament, on the flicker's clock so the bundle strobes together.
    let flash = mix(1.0, hash11(floor(time() * u_flicker_speed()) + strand * 3.7 + u_seed()), u_strand_flash());
    o.flash = flash;

    // One-sided tapers, so a filament pinned at the hand keeps its width there while the loose
    // end comes to a point.
    let taper_s = pow(max(sin(min(t, 0.5) * PI), 0.0), 0.35);
    let taper_e = pow(max(sin(max(t, 0.5) * PI), 0.0), 0.35);
    o.end_fade = mix(1.0, taper_s, role.ends.x) * mix(1.0, taper_e, role.ends.y);

    var half_width = u_width() * u_width_scale() * role.style.y;
    half_width *= mix(1.0, taper_s, role.ends.z) * mix(1.0, taper_e, role.ends.w);
    half_width *= flash * u_fade() * live;

    o.disrupt = disrupt_at(lifted, u_disrupt_region(), u_disrupt_power());

    let placed = lifted + binormal * side * half_width;
    o.view_depth = view_z(placed);
    o.clip = view.clip_from_world * vec4<f32>(placed, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // Ahead of the front, and behind a hop that hasn't lit yet, there's no filament.
    let presence = in.drawn * in.lit;
    if (presence <= 0.002) {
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
    color += u_color_core() * in.tip;

    // Quantised: lightning stutters between brightnesses.
    let flicker = 1.0 - u_flicker() * hash11(floor(time() * u_flicker_speed()) + u_seed());

    // A loose end fades as well as thins, or it leaves a hard dot at its tip.
    alpha *= in.end_fade * presence * flicker * in.flash * in.dim * u_fade() * u_pass_opacity() * u_opacity();

    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.003) {
        discard;
    }

    color *= u_glow() * u_global_glow();
    let shaded = disrupt_shade(color, alpha, in.disrupt, in.clip.xy, u_disrupt_power(), u_disrupt_shard());
    return vec4<f32>(glow(shaded.rgb) * shaded.a, 0.0);
}
