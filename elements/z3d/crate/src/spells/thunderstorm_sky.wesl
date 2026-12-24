// What Thunderstorm's shapes share (after Ultra Elements' thunderstorm.glsl.js SKY_PARS): the sky
// the module keeps, in every shape's first params, and the flash slots lighting cloud and rain.
// params[0]: cell centre x, z, core radius (m), spin (turns at the core).
// params[1]: deck base y, top y, cover radius (m), erosion 0..1.
// params[2]: rain amount 0..1, wind drift over one fall x, z (m), fall speed (m/s).
// params[3..6]: flash slots, position and radiance (slot 0 the brightest).
// params[7]: flash colour. params[8]: sky light before the storm dimmed it. params[9]: the sun's.
// params[10]: cloud colour. params[15].x: radiance to the scene's light (times the exposure).

import z3d_engine::vfx::fx;

const NF: u32 = 4u;

fn cell() -> vec4<f32> { return fx::param(0u); }
fn deck() -> vec4<f32> { return fx::param(1u); }
fn rain() -> vec4<f32> { return fx::param(2u); }
fn flash_slot(i: u32) -> vec4<f32> { return fx::param(3u + i); }
fn flash_col() -> vec3<f32> { return fx::param(7u).rgb; }
fn amb0() -> vec3<f32> { return fx::param(8u).rgb; }
fn sun0() -> vec3<f32> { return fx::param(9u).rgb; }
fn cloud_col() -> vec3<f32> { return fx::param(10u).rgb; }
fn lit_scale() -> f32 { return fx::param(15u).x; }

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn flash_at(p: vec3<f32>) -> vec3<f32> {
    var s = 0.0;
    for (var i = 0u; i < NF; i++) {
        let f = flash_slot(i);
        let d = f.xyz - p;
        let x = 1.0 + dot(d, d) * 0.035;
        s += f.w / (x * sqrt(x));
    }
    return flash_col() * s;
}

// Rain sheets: long spiral arcs round the cell that lean with the wind, with denser bands falling
// through them.
fn curtain(p: vec3<f32>) -> f32 {
    let k = 1.0 - clamp(p.y / deck().x, 0.0, 1.0);
    let q = p.xz - cell().xy - rain().yz * k;
    let r = length(q) + 1e-3;
    let rn = r / cell().z;
    let turn = atan2(q.y, q.x) / 6.2831853 + cell().w / (1.0 + rn * rn) + 0.3 * k;
    return fx::noise3(vec3<f32>(turn * 3.0, r * 0.075 - turn, p.y * 0.028 + fx::time() * 0.28));
}
