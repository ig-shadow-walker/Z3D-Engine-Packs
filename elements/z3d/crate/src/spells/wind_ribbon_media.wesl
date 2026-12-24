// Wind's ribbons, the vapour: a faint sheet lit by the sun and the sky.
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, lit, sun_light, sky_light};
import z3d_engine::vfx::ribbon::RibbonOut;

// The shade wind.js gives every ribbon: core across, gusts (or shear) along, and the
// derivative-of-gaussian lens of moving air.
fn wind_ss(e0: f32, e1: f32, x: f32) -> f32 {
    let k = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return k * k * (3.0 - 2.0 * k);
}

// x: core, y: along, z: distortion (metres), w: unused.
fn wind_shade(r: RibbonOut) -> vec4<f32> {
    let mode = i32(r.p0.w + 0.5);
    let u = r.uv.x;
    let v = r.uv.y;
    let tt = time();
    let core = max(exp(-4.0 * v * v) - 0.0183, 0.0);
    var along = 1.0;
    var body = 1.0;
    if (mode == 1) {
        // turbulent shear along the blade
        along = 0.7 + 0.3 * sin(u * 37.0 - tt * 23.0 + r.p3.x * 6.2831853) * sin(u * 11.0 + tt * 9.0);
    } else {
        // gusts running along the ribbon (up the funnel, into the focus): a bright head, a fading tail
        let rate = select(2.0, 3.0, mode == 0);
        let speed = select(1.4, 0.5, mode == 0);
        let s = fract(u * rate - tt * speed + r.p3.x);
        let ends = wind_ss(0.0, 0.1, u) * (1.0 - wind_ss(0.8, 1.0, u)) * (1.0 - wind_ss(r.p3.y - 0.15, r.p3.y, u));
        along = wind_ss(0.5, 0.95, s) * (1.0 - wind_ss(0.95, 1.0, s)) * ends;
        body = (0.35 + 0.65 * along / max(ends, 1e-3)) * ends;
    }
    let distortion = r.p3.z * v * exp(-3.0 * v * v) * 2.33 * body;
    return vec4<f32>(core, along, distortion, 0.0);
}

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    let s = wind_shade(r);
    let alpha = clamp(r.p3.w * s.x * s.y * r.aa, 0.0, 1.0);
    // lit by the sun and the sky in the original's units (its media = sun * 0.12 + sky * 1.6)
    let light = lit(sun_light() * 0.12 + sky_light() * 1.6);
    return vec4<f32>(light * alpha, alpha);
}
