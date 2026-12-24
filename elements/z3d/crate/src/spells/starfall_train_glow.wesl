// Starfall's soft train glows (after Ultra Elements' starfall.js TRAIN_GLOW): the spell's colour
// fading to its glow and out down the train. Added light.

import z3d_engine::vfx::fx::emit;
import z3d_engine::vfx::ribbon::RibbonOut;

fn unpack(x: f32) -> vec3<f32> {
    let b = floor(x / 65536.0);
    let g = floor((x - b * 65536.0) / 256.0);
    return vec3<f32>(x - b * 65536.0 - g * 256.0, g, b) / 255.0;
}

fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    let colour = unpack(r.p3.y);
    let glow = unpack(r.p3.z);
    let t = r.uv.x;
    let y = r.uv.y;
    let c = mix(colour, glow, sstep(0.05, 0.8, t));
    let g = max(exp(-y * y * 3.5) - 0.03, 0.0);
    let k = 1.0 - t;
    return vec4<f32>(emit(r.color * c * g * k * k * k * r.aa), 1.0);
}
