// A star's photosphere (Solar Flare's sun, Supernova's giant), after Ultra Elements'
// solar-flare.glsl.js: a camera-facing quad ray-traced against the true sphere. Turbulent
// granulation (inverted Worley cells warped by larger flows, two generations cross-fading so it
// boils, a finer octave), active regions (plage and faculae brightest towards the limb, spots with
// a penumbra, thin dark filaments), limb darkening that runs redder at the limb. Alpha is the
// limb's coverage.
//
// params: 0 centre xyz, photosphere radius (0: hidden); 1 granule cells per radius, spin rad/s,
// pulse 0..1, intensity; 2 corona gain, corona extent (radii), streamer contrast, heat haze (m);
// 3 seed, limb darkening 0..1, spots 0..1, pulse ring radius (radii, 0: none); 4 core colour;
// 5 limb colour.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{param, time, emit, noise3v};

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
}

// The quad at the centre plane, sized to the silhouette cone of a sphere `ext` times the
// photosphere.
@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.world = vec3<f32>(0.0);
    let a = param(0u);
    let r = a.w * 1.04;
    let c = a.xyz;
    let to_c = c - view.world_position;
    let d = length(to_c);
    if (a.w <= 0.0 || d < r * 1.05) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }
    let f = to_c / d;
    var up = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(f.y) >= 0.99) {
        up = vec3<f32>(1.0, 0.0, 0.0);
    }
    let side = normalize(cross(f, up));
    let u = cross(side, f);
    let p = c + (side * v.position.x + u * v.position.y) * (r / sqrt(1.0 - (r / d) * (r / d)));
    o.world = p;
    o.clip = view.clip_from_world * vec4<f32>(p, 1.0);
    return o;
}

fn tex_a(p: vec3<f32>) -> f32 {
    return noise3v(p).a;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let sa = param(0u);
    let sb = param(1u);
    let sd = param(3u);
    let c = sa.xyz;
    let r = sa.w;
    let cam = view.world_position;
    let rd = normalize(in.world - cam);
    let oc = cam - c;
    let b = dot(oc, rd);
    let rho = sqrt(max(dot(oc, oc) - b * b, 0.0));
    // analytic limb antialiasing
    let cover = clamp((r - rho) / max(fwidth(rho), 1e-5) + 0.5, 0.0, 1.0);
    if (cover <= 0.0) {
        discard;
    }
    let h = sqrt(max(r * r - rho * rho, 0.0));
    let mu = h / r;
    let p = cam + rd * (-b - h);
    let n = (p - c) / r;
    let t = time();
    // the star turns about its local y, so the granules drift across the disk
    let ang = sb.y * t;
    let ca = cos(ang);
    let sn = sin(ang);
    let q = vec3<f32>(ca * n.x - sn * n.z, n.y, sn * n.x + ca * n.z);
    // turbulent granulation (Hinode SOT): bright convection cells, dark lanes, warped by the
    // larger flows, boiling, with a finer octave on top
    let wq = q * 0.8 + vec3<f32>(sd.x, t * 0.02, 0.0);
    let warp = vec2<f32>(noise3v(wq).r, noise3v(wq + vec3<f32>(0.37, 0.19, 0.53)).r) - 0.5;
    let gp = (q + vec3<f32>(warp, -warp.x) * 0.3) * (sb.x * 1.6 / 8.0) + vec3<f32>(sd.x, 0.0, sd.x * 0.7);
    let gen = t * 0.6;
    let gf = smoothstep(0.0, 1.0, fract(gen));
    let g1 = tex_a(gp + vec3<f32>(0.0, floor(gen) * 0.413, 0.0));
    let g2 = tex_a(gp + vec3<f32>(0.0, floor(gen + 1.0) * 0.413, 0.0));
    let g3 = tex_a(gp * 2.2 + vec3<f32>(0.31, -t * 0.03, 0.17));
    let gran = mix(g1, g2, gf) * 0.78 + g3 * 0.22;
    // active regions: plage and faculae, spots with a penumbra, thin dark filaments
    let sup = noise3v(q * 0.32 + vec3<f32>(sd.x * 0.37, t * 0.006, 0.0)).r;
    let fil = noise3v(q * 0.5 + vec3<f32>(0.71, sd.x * 0.53, t * 0.004)).r;
    let plage = smoothstep(0.56, 0.7, sup);
    let filament = (1.0 - smoothstep(0.012, 0.04, abs(fil - 0.5))) * smoothstep(0.42, 0.58, sup) * (1.0 - plage * 0.6);
    let pen = smoothstep(0.69, 0.73, sup) * sd.z;
    let umb = smoothstep(0.735, 0.76, sup) * sd.z;
    let heat = (0.3 + 1.05 * gran * gran) * (1.0 + plage * (0.18 + 0.55 * (1.0 - mu))) * (1.0 - 0.5 * filament) * (1.0 - 0.45 * pen - 0.4 * umb);
    // limb darkening, I ~ 1 - u (1 - sqrt(mu)), redder at the limb
    let limb = 1.0 - sd.y * (1.0 - sqrt(mu));
    var col = mix(param(5u).rgb, param(4u).rgb, clamp(0.25 + 0.75 * mu + 0.25 * (heat - 0.6), 0.0, 1.0)) * heat * limb;
    col *= sb.w * (1.0 + sb.z * (0.5 + mu));
    return vec4<f32>(emit(col), cover);
}
