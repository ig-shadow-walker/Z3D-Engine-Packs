// What Phoenix's ribbon shaders share (z3d_pack_elements::spells::phoenix_common), ported from
// Ultra Elements' phoenix.glsl.js.
//
// Every ribbon of a bird is posed in the bird's own frame (x right, y up, z forward; metres = local
// units x scale) from its slot in the ribbon set's shape numbers, so the CPU writes five vec4s per
// bird per frame and nothing per ribbon. A flat wing is folded (spread), swept back and flapped (a
// rotation about the body axis that grows and lags towards the tip and the trailing edge), then
// mirrored for the left wing. phoenix.rs mirrors arm_flat, fold_w and flap_w to place emitters.
//
// Shape numbers: param(0) = (segments, width factor, layer: 1 glow / 0 core, haze); bird b's slot is
// param(1 + 5b) = (pos xyz, scale), param(2 + 5b) = (forward xyz, flap phase), param(3 + 5b) = (up xyz,
// flap amplitude), param(4 + 5b) = (spread, sweep, dihedral, -), param(5 + 5b) = (tail bend x, y, -, -).

import z3d_engine::vfx::fx::{param, blackbody};

const SX: f32 = 0.12;

fn arm_flat(s: f32, k: f32) -> vec3<f32> {
    return vec3<f32>(SX + 1.4 * s * mix(0.3, 1.0, k), 0.02 * s, 0.1 + 0.2 * sin(3.14159265 * min(s * 1.15, 1.0)) - 0.45 * s * s * s);
}

// Folds back in the wing plane about the shoulder (beta > 0 moves the tip backwards).
fn fold_w(p: vec3<f32>, beta: f32) -> vec3<f32> {
    let dx = p.x - SX;
    let dz = p.z - 0.1;
    let c = cos(beta);
    let s = sin(beta);
    return vec3<f32>(SX + dx * c + dz * s, p.y, 0.1 - dx * s + dz * c);
}

// Flaps about the body axis through the shoulder; the amplitude grows to the tip and the phase
// lags along the span and behind the leading edge (lag = metres behind it).
fn flap_w(p: vec3<f32>, lag: f32, ph: f32, amp: f32, dih: f32) -> vec3<f32> {
    let dx = p.x - SX;
    let se = clamp(dx / 1.7, 0.0, 1.0);
    let x = ph - 1.1 * se - 1.6 * lag;
    let th = dih * (0.6 + 0.4 * se) + amp * (sin(x) + 0.22 * sin(2.0 * x)) * (0.45 + 0.75 * se);
    let c = cos(th);
    let s = sin(th);
    return vec3<f32>(SX + dx * c - p.y * s, dx * s + p.y * c, p.z);
}

fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn gauss(x: f32, c: f32, w: f32) -> f32 {
    let u = (x - c) / w;
    return exp(-(u * u));
}

// The fire ramp at heat h (0 cool .. 1 hot) for a flame at `temp` kelvin (times the ribbon's tint).
fn hot_colour(temp: f32) -> vec3<f32> {
    return blackbody(temp * 1.45) * 0.95;
}

fn fire_ramp(h: f32, temp: f32) -> vec3<f32> {
    let hot = hot_colour(temp);
    let mid = blackbody(temp) * 0.5;
    let cool = blackbody(temp * 0.7) * 0.2;
    if (h < 0.5) {
        return mix(cool, mid, h * 2.0);
    }
    return mix(mid, hot, h * 2.0 - 1.0);
}

// The layer this shape draws: true for the glow (with soot and haze), false for the thin cores.
fn glow_layer() -> bool {
    return param(0u).z > 0.5;
}
