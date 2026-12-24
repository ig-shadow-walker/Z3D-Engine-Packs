// Phoenix's burning feathers, glow layer: the vane's body, and burnt-out barbs behind the front (a
// brief curl of black char that crumbles away). Premultiplied.

import z3d_engine::vfx::fx::{emit, noise3, time};
import z3d_engine::vfx::ribbon::RibbonOut;
import z3d_pack_elements::spells::phoenix_common::sstep;

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    let age = (time() - r.p0.w + 3600.0) % 3600.0;
    let b = clamp(age / r.p1.w, 0.0, 1.0);
    let u = r.uv.x;
    let v = r.uv.y;
    let av = abs(v);
    let n = noise3(vec3<f32>(u * 0.35 + r.p3.z, v * 0.05, age * 0.08));
    let front = 1.08 - 1.3 * b + (n - 0.5) * 0.35;
    let vis = sstep(front + 0.03, front - 0.08, u) * sstep(0.0, 0.06, age);
    let barbs = 0.62 + 0.38 * sin((u * 9.0 - av * 1.6) * 6.2831853 + r.p3.z * 3.0);
    let vane = exp(-1.6 * v * v) * mix(1.0, barbs, sstep(0.08, 0.3, av));
    let char_b = sstep(front - 0.02, front + 0.04, u) * (1.0 - sstep(front + 0.06, front + 0.3 + 0.2 * n, u));
    let flake = step(0.38, noise3(vec3<f32>(u * 3.0 + r.p3.z, v * 0.25, 0.0)));
    let alpha = clamp((vane * vis * 0.4 + vane * char_b * flake * 0.75) * sstep(0.0, 0.06, age) * r.aa, 0.0, 1.0);
    return vec4<f32>(emit(vec3<f32>(0.035, 0.028, 0.024)) * alpha, alpha);
}
