// Void's tendrils, their burning edges (after Ultra Elements' TENDRIL_SHADE).

import z3d_engine::vfx::fx::{emit, time};
import z3d_engine::vfx::ribbon::RibbonOut;

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    let v = abs(r.uv.y);
    let t = r.uv.x;
    let edge = smoothstep(0.45, 0.85, v) * (1.0 - smoothstep(0.9, 1.0, v));
    let tm = time();
    let flick = 0.75 + 0.25 * sin(t * 11.0 - tm * 9.0 + r.p0.w * 9.0) * sin(t * 4.3 + tm * 3.1);
    return vec4<f32>(emit(r.color * edge * flick * (0.4 + t) * r.aa), 0.0);
}
