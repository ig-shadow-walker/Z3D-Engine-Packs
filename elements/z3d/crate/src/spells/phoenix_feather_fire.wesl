// Phoenix's burning feathers: their fire. They burn from the tip down to the quill with a glowing
// ember front (glow layer: a vane with diagonal barbs; core layer: the bright rachis).

import z3d_engine::vfx::fx::{emit, noise3, time};
import z3d_engine::vfx::ribbon::RibbonOut;
import z3d_pack_elements::spells::phoenix_common::{fire_ramp, hot_colour, glow_layer, sstep, gauss};

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    let age = (time() - r.p0.w + 3600.0) % 3600.0;
    let b = clamp(age / r.p1.w, 0.0, 1.0);
    let u = r.uv.x;
    let v = r.uv.y;
    let av = abs(v);
    let temp = r.p2.z;
    let n = noise3(vec3<f32>(u * 0.35 + r.p3.z, v * 0.05, age * 0.08));
    let front = 1.08 - 1.3 * b + (n - 0.5) * 0.35;
    let vis = sstep(front + 0.03, front - 0.08, u) * sstep(0.0, 0.06, age);
    let ember = gauss(u, front, 0.05) * sstep(0.0, 0.15, b) * (1.0 - sstep(0.85, 1.0, b));
    let heat = clamp(r.p3.w * (0.62 - 0.4 * b) + (n - 0.5) * 0.3, 0.0, 1.0);
    var c = vec3<f32>(0.0);
    if (glow_layer()) {
        let barbs = 0.62 + 0.38 * sin((u * 9.0 - av * 1.6) * 6.2831853 + r.p3.z * 3.0);
        let vane = exp(-1.6 * v * v) * mix(1.0, barbs, sstep(0.08, 0.3, av));
        c = (fire_ramp(heat, temp) * vane * vis * 0.8 + hot_colour(temp) * ember * 0.9) * r.color;
    } else {
        c = (fire_ramp(clamp(heat + 0.2, 0.0, 1.0), temp) * vis + hot_colour(temp) * ember * 2.0) * r.color * exp(-4.0 * v * v);
    }
    return vec4<f32>(emit(c * r.aa), 0.0);
}
