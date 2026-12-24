// Void's tendrils, their dark bodies (after Ultra Elements' TENDRIL_SHADE): near-black, eating
// the light behind them.

import z3d_engine::vfx::ribbon::RibbonOut;

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    let v = abs(r.uv.y);
    let v2 = v * v;
    let alpha = clamp((1.0 - v2 * v2) * r.p3.w * r.aa, 0.0, 1.0);
    return vec4<f32>(vec3<f32>(0.003, 0.0, 0.008) * alpha, alpha);
}
