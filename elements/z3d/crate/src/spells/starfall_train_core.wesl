// Starfall's white-hot train cores (after Ultra Elements' starfall.js TRAIN_CORE): the spell's
// core colour at the head running to its colour and glow down the train, with glitter cells
// flashing along it. Added light.

import z3d_engine::vfx::fx::{emit, time, hash11};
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
    let core_c = unpack(r.p3.x);
    let colour = unpack(r.p3.y);
    let glow = unpack(r.p3.z);
    let t = r.uv.x;
    let y = r.uv.y;
    let s = t * r.p2.y;
    var c = mix(core_c, colour, sstep(0.02, 0.3, t));
    c = mix(c, glow, sstep(0.4, 1.0, t));
    let core = exp(-y * y * 9.0);
    let soft = exp(-y * y * 2.2) * 0.3;
    let fall = pow(max(1.0 - t, 0.0), 2.4) + 0.25 * exp(-t * 30.0);
    // glitter: sparse cells along the train flash on and off
    let g = s * 6.0 + r.p2.x;
    let cell = floor(g);
    let on = step(0.76, hash11(cell * 1.37 + floor(time() * 18.0 + hash11(cell + 3.1) * 9.0)));
    let gx = (fract(g) - 0.5) * 3.0;
    let sp = on * exp(-gx * gx) * exp(-y * y * 3.0) * (1.0 - t);
    return vec4<f32>(emit(r.color * (c * (core + soft) * fall + core_c * sp * 1.6) * r.aa), 1.0);
}
