// What the colony's shaders share (`z3d_pack_spellbook::vfx::colony`, after threejs-vfx's
// Colony.js): chitin's shading for the comb and the plates, and the web's field, written once
// for the strands and for the film between them so the film can't drift off its own threads.

import z3d_pack_spellbook::shaders::noise::{hash11, hash31};

const COLONY_TAU: f32 = 6.283185307179586;

// Chitin: a wrapped diffuse (a thin shell bleeds light to its far side), a fresnel rim (its
// shine is nearly all at grazing angles) and a narrow sheen on the half vector (the oily
// highlight that slides across a carapace). n, v (to the eye) and l (to the light) are unit
// vectors in the world; wrap: 0 a hard terminator, 1 fully wrapped.
fn chitin(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, body: vec3<f32>, rim_colour: vec3<f32>, sheen_colour: vec3<f32>, wrap: f32, rim_pow: f32, rim_gain: f32, sheen_pow: f32, sheen_gain: f32) -> vec3<f32> {
    let ndl = dot(n, l);
    let diffuse = mix(max(ndl, 0.0), ndl * 0.5 + 0.5, clamp(wrap, 0.0, 1.0));
    let ndv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let rim = pow(1.0 - ndv, max(rim_pow, 0.1));
    let h = normalize(l + v);
    let sheen = pow(clamp(dot(n, h), 0.0, 1.0), max(sheen_pow, 1.0));
    return body * (0.18 + 0.82 * diffuse) + rim_colour * (rim * rim_gain) + sheen_colour * (sheen * sheen_gain);
}

// An orb web's numbers, the same for its strands and its film: where the hub is and the web's
// own right, up and out-of-plane axes; rings and spokes (whole numbers); metres to the outer
// ring; the ellipse's squash; how the rings crowd the rim; the jitters (shares of a ring's
// radius and of a spoke's spacing); radians of shear per unit of radius; metres the disc sags
// at the rim and of out-of-plane scatter; a strand's sag as a share of its own span; the
// breeze (metres, radians a second); the cast's seed and the clock.
struct WebField {
    anchor: vec3<f32>,
    axis_x: vec3<f32>,
    axis_y: vec3<f32>,
    normal_axis: vec3<f32>,
    rings: f32,
    spokes: f32,
    radius: f32,
    squash: f32,
    ring_curve: f32,
    ring_jitter: f32,
    spoke_jitter: f32,
    twist: f32,
    droop: f32,
    depth: f32,
    slack: f32,
    sway: f32,
    sway_rate: f32,
    seed: f32,
    time: f32,
}

// The roll for the strand between two nodes (ring, spoke). The order of the two matters: the
// film's four edges are the strands' own, and only agree if they roll the same number.
fn web_edge_dice(f: WebField, a: vec2<f32>, b: vec2<f32>) -> f32 {
    return hash11(dot(a, vec2<f32>(17.31, 5.77)) + dot(b, vec2<f32>(3.13, 29.71)) + f.seed * 1.7);
}

// Node (ring, spoke) in metres. Ring -1 is the hub: its radius is zero and every jitter is
// multiplied by the radius, so all its spokes meet at one point.
fn web_node(f: WebField, rs: vec2<f32>) -> vec3<f32> {
    let rings = max(f.rings, 1.0);
    let spokes = max(f.spokes, 1.0);
    let dice = hash31(f.seed * 3.11 + rs.x * 37.13 + rs.y * 7.31 + 5.77);

    var rho = clamp((rs.x + 1.0) / rings, 0.0, 1.0);
    rho = pow(rho, max(f.ring_curve, 0.05));
    rho *= 1.0 + (dice.x - 0.5) * 2.0 * f.ring_jitter;

    let turn = rs.y / spokes + (dice.y - 0.5) * 2.0 * f.spoke_jitter / spokes;
    let a = turn * COLONY_TAU + f.twist * rho;

    var pl = vec2<f32>(cos(a), sin(a)) * (rho * f.radius);
    pl.y *= f.squash;
    pl.y -= f.droop * rho * rho;
    let off = (dice.z - 0.5) * 2.0 * f.depth * rho;

    return f.anchor + f.axis_x * pl.x + f.axis_y * pl.y + f.normal_axis * (off * rho);
}

// A point at u (0..1) along the strand between two nodes. The sag is a share of the strand's
// own span: a short chord by the hub hangs nearly straight, a long outer one bellies.
fn web_edge(f: WebField, a: vec3<f32>, b: vec3<f32>, u: f32, dice: f32) -> vec3<f32> {
    var p = mix(a, b, u);
    let span = length(b - a);
    let bow = 4.0 * u * (1.0 - u);
    p.y -= f.slack * span * bow * (0.55 + 0.9 * dice);
    p += f.normal_axis * (f.sway * bow * sin(f.time * f.sway_rate + dice * COLONY_TAU + span * 1.7));
    return p;
}

fn web_safe_normalize(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let l2 = dot(v, v);
    if (l2 > 1e-10) {
        return v * inverseSqrt(l2);
    }
    return fallback;
}
