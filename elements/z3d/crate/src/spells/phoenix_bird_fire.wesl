// Phoenix's bird ribbons: their fire (glow layer: a broad flame streaming from root to tip; core
// layer: the thin bright core). Ported from phoenix.glsl.js's BIRD_SHADE.

import z3d_engine::vfx::fx::{emit, noise3, time};
import z3d_engine::vfx::ribbon::RibbonOut;
import z3d_pack_elements::spells::phoenix_common::{fire_ramp, glow_layer, sstep, gauss};

// The ribbon's heat at u, before the flame's noise.
fn bird_heat(r: RibbonOut) -> f32 {
    let mode = i32(r.p0.x + 0.5);
    let u = r.uv.x;
    if (mode == 0) {
        return 0.97 - 0.3 * sstep(0.85, 1.0, u);
    } else if (mode == 1) {
        return 0.95 - 0.3 * u;
    } else if (mode == 2) {
        return mix(0.78, 0.12, pow(u, 0.8)) * r.p2.y;
    } else if (mode == 3) {
        return mix(0.75, 0.1, u) + 0.35 * gauss(u, 0.8, 0.08);
    }
    return 0.8 - 0.65 * u;
}

// The flame streaming from root to tip.
fn bird_flame(r: RibbonOut) -> f32 {
    let u = r.uv.x;
    let v = r.uv.y;
    let seed = r.p2.x;
    let n = noise3(vec3<f32>(u * 0.45 - time() * 0.42 + seed, abs(v) * 0.06 + seed * 0.37, time() * 0.03));
    let n2 = noise3(vec3<f32>(u * 1.1 - time() * 0.9 + seed * 1.7, v * 0.09, 0.5 + seed));
    return n * 0.6 + n2 * 0.4;
}

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    let v = r.uv.y;
    let av = abs(v);
    let fl = bird_flame(r);
    var h = bird_heat(r);
    let temp = r.p2.z;
    if (glow_layer()) {
        let edge = sstep(0.0, 0.45, (1.0 - av) - (fl - 0.45) * 1.2);
        let g = edge * (0.45 + 1.1 * fl) * exp(-1.4 * v * v);
        h = clamp(h + (fl - 0.5) * 0.45 - av * 0.45, 0.0, 1.0);
        return vec4<f32>(emit(fire_ramp(h, temp) * r.color * g * r.aa), 0.0);
    }
    let core = exp(-5.0 * v * v) * (0.55 + 0.7 * fl);
    return vec4<f32>(emit(fire_ramp(clamp(h + 0.1, 0.0, 1.0), temp) * r.color * core * r.aa), 0.0);
}
