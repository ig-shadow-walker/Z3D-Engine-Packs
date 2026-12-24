// Starfall's trains (after Ultra Elements' starfall.js TRAIN_PATH): straight analytic ribbons from
// the falling star's head (t = 0) back along its path, tapering. p0 = head, width; p1 = tail;
// p2 = seed, length m; p3 = the spell's core, colour and glow, packed r + 256 g + 65536 b (bytes).

import z3d_engine::vfx::ribbon::{RibbonVertex, RibbonOut, place, path_step};

fn path(t: f32, v: RibbonVertex) -> vec4<f32> {
    return vec4<f32>(mix(v.p0.xyz, v.p1.xyz, t), v.p0.w * pow(max(1.0 - t, 0.0), 1.1));
}

@vertex
fn vertex(v: RibbonVertex) -> RibbonOut {
    let t = v.uv.x;
    let h = path_step();
    let c = path(t, v);
    return place(v, c.xyz, path(min(t + h, 1.0), v).xyz - path(max(t - h, 0.0), v).xyz, c.w);
}
