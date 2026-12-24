// Supernova's condensation ring: patchy lit mist, thicker on its inner side (premultiplied). The
// path is supernova_arc.wesl's; beams carry no mist.

import z3d_engine::vfx::fx::{fx, time, emit, noise3};
import z3d_engine::vfx::ribbon::RibbonOut;

@fragment
fn fragment(r: RibbonOut) -> @location(0) vec4<f32> {
    if (r.p3.y <= 0.5) {
        discard;
    }
    let y = r.uv.y;
    let a = r.uv.x * 6.2831853;
    let d = vec3<f32>(cos(a), sin(a), r.p3.x);
    let n = noise3(d * 1.1 + vec3<f32>(0.0, y * 0.12, time() * 0.05));
    let n2 = noise3(d * 3.1 + vec3<f32>(0.5, y * 0.3, 0.2));
    let clump = smoothstep(0.25, 0.75, 0.75 * n + 0.45 * n2);
    let prof = exp(-y * y * 2.2) * (0.75 + 0.25 * sin(y * 3.0 + n2 * 6.0));
    let alpha = clamp(prof * clump * r.p3.z, 0.0, 0.9);
    // lit by the sun and the sky (in the original's radiance units: sun ~9.7, sky ~2.4 x ours)
    let media = fx.sun_color.rgb * 16.2 * 0.42 + fx.ambient.rgb * 2.4 * 2.2 + r.color * (0.6 * r.p3.w);
    return vec4<f32>(emit(media * alpha), alpha);
}
