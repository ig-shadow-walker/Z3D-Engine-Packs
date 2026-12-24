// Phoenix's bird ribbons, glow layer: the flame covers the sky behind it instead of only adding
// to it (pure additive orange over blue sky reads pink), with sooty cool fringes. Premultiplied.

import z3d_engine::vfx::fx::{emit, noise3, time};
import z3d_engine::vfx::ribbon::RibbonOut;
import z3d_pack_elements::spells::phoenix_common::sstep;

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    let u = r.uv.x;
    let v = r.uv.y;
    let av = abs(v);
    let seed = r.p2.x;
    let n = noise3(vec3<f32>(u * 0.45 - time() * 0.42 + seed, av * 0.06 + seed * 0.37, time() * 0.03));
    let n2 = noise3(vec3<f32>(u * 1.1 - time() * 0.9 + seed * 1.7, v * 0.09, 0.5 + seed));
    let fl = n * 0.6 + n2 * 0.4;
    let edge = sstep(0.0, 0.45, (1.0 - av) - (fl - 0.45) * 1.2);
    let g = edge * (0.45 + 1.1 * fl) * exp(-1.4 * v * v);
    let alpha = min(g * 0.42, 0.7) * r.aa * min(length(r.color), 1.0);
    return vec4<f32>(emit(vec3<f32>(0.05, 0.032, 0.02)) * alpha, alpha);
}
