// Fire Tornado's helix flame ribbons (the crisp cores), after Ultra Elements' fire-tornado.js SHADE_GLSL.
import z3d_engine::vfx::fx::{param, time, emit, noise3};
import z3d_engine::vfx::ribbon::{RibbonOut};

fn ft_ss(e0: f32, e1: f32, x: f32) -> f32 {
    let k = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return k * k * (3.0 - 2.0 * k);
}

// param(1..3): the fire ramp's hot, mid and cool colours (shared by every ribbon).
fn fire_ramp(h: f32) -> vec3<f32> {
    if (h < 0.5) {
        return mix(param(3).rgb, param(2).rgb, h * 2.0);
    }
    return mix(param(2).rgb, param(1).rgb, h * 2.0 - 1.0);
}

struct Flame {
    fl: f32,
    n: f32,
    ends: f32,
    h: f32,
}

// Tongues of flame racing up the ribbon. p3: seed, reveal, distortion (m), heat.
fn flame(r: RibbonOut) -> Flame {
    let u = r.uv.x;
    let v = r.uv.y;
    let av = abs(v);
    let seed = r.p3.x;
    let tm = time();
    let n = noise3(vec3<f32>(u * 0.8 - tm * 0.7 + seed, av * 0.08 + seed * 0.3, tm * 0.05));
    let n2 = noise3(vec3<f32>(u * 2.1 - tm * 1.6 + seed * 1.9, v * 0.12, 0.4 + seed));
    let fl = n * 0.6 + n2 * 0.4;
    let ends = ft_ss(0.0, 0.04, u) * (1.0 - ft_ss(r.p3.y - 0.25, r.p3.y, u));
    let h = clamp(((1.0 - u) * 1.05 + (fl - 0.5) * 0.6 - av * 0.35) * r.p3.w, 0.0, 1.0);
    return Flame(fl, n, ends, h);
}

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    let f = flame(r);
    let u = r.uv.x;
    let v = r.uv.y;
    let core = exp(-5.0 * v * v) * ft_ss(0.38, 0.8, f.fl + (1.0 - u) * 0.2) * f.ends;
    return vec4<f32>(emit(fire_ramp(clamp(f.h + 0.2, 0.0, 1.0)) * r.color * core * r.aa), 1.0);
}
