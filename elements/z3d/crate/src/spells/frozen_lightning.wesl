// Frozen Lightning's ice lattice (after Ultra Elements' frozen-lightning.glsl.js): one crystal (a
// hexagonal bipyramid) per bolt segment, built on the CPU once per cast in world space. The vertex
// stage grows each crystal when the freeze front reaches it (ease-out-back about its centre) and
// later throws it off the lattice (ballistic, tumbling, shrinking, resting on the floor). The
// fragment stage is the ice look kept cheap (flat facets, refraction, Beer-Lambert tint, Fresnel
// sky, rime, glints) plus the lightning trapped inside: a filament along each crystal's axis,
// pulses running along the lattice, the freshly frozen front, and stress cracks before it shatters.
//
// params: 0 freeze (front time now, grow time, shatter age (< 0: whole), shatter delay per front
// second); 1 shatter (spin rad/s, gravity, -, -); 2 trap (core glow, pulse position, crack glow,
// front glow); 3 look (ior, frost, glints, lens); 4 absorption (1/m); 5 in-scatter; 6 trapped
// light; 7 the filament's white-hot core.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, param, time, emit, hash31, hash33, noise3v, PI, sun_light, sky_light};
import z3d_engine::vfx::scene::{scene_refract, fresnel, env_reflect, beer_lambert};

struct Vertex {
    @location(0) position: vec3<f32>,
    // crystal centre xyz, freeze-front time (s)
    @location(2) chunk: vec4<f32>,
    // crystal axis xyz, radius m
    @location(3) axis: vec4<f32>,
    // seed 0..1, half length m, kind (0 channel, 1 branch, 2 spur), -
    @location(4) info: vec4<f32>,
    // shatter velocity m/s, -
    @location(5) vel: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // undeformed, relative to the crystal centre (noise lives here)
    @location(1) rest: vec3<f32>,
    // seconds since the front passed this crystal
    @location(2) front: f32,
    @location(3) radius: f32,
    @location(4) seed: f32,
    // the crystal centre and axis after the shatter motion (the trapped filament)
    @location(5) @interpolate(flat) centre: vec3<f32>,
    @location(6) @interpolate(flat) axis: vec3<f32>,
    @location(7) @interpolate(flat) kind: f32,
}

fn rotate_axis(p: vec3<f32>, k: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return p * c + cross(k, p) * s + k * dot(k, p) * (1.0 - c);
}

@vertex
fn vertex(v: Vertex) -> Out {
    var out: Out;
    let freeze = param(0u);
    let shatter = param(1u);
    var c = v.chunk.xyz;
    var p = v.position - c;
    out.rest = p;
    out.radius = v.axis.w;
    out.seed = v.info.x;
    out.kind = v.info.z;
    var ax = v.axis.xyz;
    out.front = freeze.x - v.chunk.w;
    let g = clamp(out.front / freeze.y, 0.0, 1.0);
    let u = g - 1.0;
    p *= max(1.0 + 2.70158 * u * u * u + 1.70158 * u * u, 0.0);   // ease-out-back
    let s = freeze.z - v.chunk.w * freeze.w;
    if (freeze.z >= 0.0 && s > 0.0) {
        let h = hash31(v.info.x * 917.0 + 3.1);
        let k = normalize(h - 0.5 + vec3<f32>(1e-3));
        let ang = shatter.x * s * (0.4 + h.x);
        p = rotate_axis(p, k, ang);
        ax = rotate_axis(ax, k, ang);
        p *= 1.0 - smoothstep(0.45, 1.25, s + 0.35 * h.y);
        c += v.vel.xyz * s;
        c.y -= 0.5 * shatter.y * s * s;
        c.y = max(c.y, v.axis.w * 0.5);
    }
    out.world = c + p;
    out.centre = c;
    out.axis = ax;
    out.clip = view.clip_from_world * vec4<f32>(out.world, 1.0);
    return out;
}

// Smoothstep that allows reversed edges (WGSL leaves them undefined).
fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn d_ggx(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

fn v_smith(nv: f32, nl: f32, a: f32) -> f32 {
    return 0.5 / mix(2.0 * nl * nv, nl + nv, a);
}

@fragment
fn fragment(f: Out) -> @location(0) vec4<f32> {
    let trap_u = param(2u);
    let look = param(3u);
    let absorb = param(4u).xyz;
    let inscat = param(5u).xyz;
    let glow = param(6u).xyz;
    let core_col = param(7u).xyz;
    var n = normalize(cross(dpdx(f.world), dpdy(f.world)));   // flat facets
    let cam = view.world_position;
    let v = normalize(cam - f.world);
    if (dot(n, v) < 0.0) {
        n = -n;
    }
    let nov = max(dot(n, v), 1e-3);
    // thickness of a thin prism: about a diameter seen face on, less at grazing
    let thick = 2.0 * f.radius * (0.35 + 0.65 * nov);
    let bg = scene_refract(f.clip, f.world, n, v, look.x, thick * look.w).rgb;
    let tr = beer_lambert(absorb, thick);

    let sun_dir = fx.sun_dir.xyz;
    let sun = sun_light();
    let ambient = sky_light();
    let nol = max(dot(n, sun_dir), 0.0);
    let hh = normalize(sun_dir + v);
    let sun_spec = d_ggx(max(dot(n, hh), 0.0), 0.0016) * v_smith(nov, nol, 0.0016) * nol * PI;
    let irr = ambient + sun * nol;
    let irr_omni = ambient + sun * 0.5;

    // the lightning trapped inside: a filament along each crystal's axis (they join end to end, so
    // the filaments trace the frozen bolt); widths keep a one-pixel floor (energy kept)
    let rd = -v;
    let w = f.centre - cam;
    let cx = cross(rd, f.axis);
    let lc = length(cx);
    var dist = length(cross(w, rd));
    if (lc > 1e-4) {
        dist = abs(dot(w, cx)) / lc;
    }
    let pix = length(fwidth(f.world));
    let is_fil = step(f.kind, 1.5);
    var fw0 = f.radius * 0.32;
    if (f.kind > 0.5) {
        fw0 = f.radius * 0.24;
    }
    let fw = max(fw0, pix);
    let hw0 = fw0 * 0.3;
    let hw = max(hw0, pix * 0.7);
    let fil = exp(-dist * dist / (fw * fw)) * (fw0 / fw) * is_fil;
    let hot = exp(-dist * dist / (hw * hw)) * (hw0 / hw) * is_fil;
    let pd = (f.front - trap_u.y) * 6.0;
    let pulse = exp(-pd * pd);
    let fresh = exp(-max(f.front, 0.0) * 7.0) * trap_u.w;
    let trap = trap_u.x + 4.0 * pulse;

    // rime: fine patches, heavier at grazing angles; it scatters the trapped light, so it glows
    let nn = noise3v(f.rest * 8.0 + f.seed * 7.0);
    let g1 = 1.0 - nov;
    var frost = smoothstep(0.55, 0.85, nn.r + 0.25 * g1 * g1) * look.y;
    frost = clamp(frost + g1 * g1 * g1 * g1 * 0.4 * look.y, 0.0, 1.0);

    let ff = fresnel(nov, 0.02);
    let refl = env_reflect(reflect(-v, n), 0.04);
    // the transmitted scene is already light in the scene; the ice's own light goes through emit
    let body = bg * tr;
    let own = inscat * irr_omni * 0.5 * (1.0 - dot(tr, vec3<f32>(0.3333)));
    var col = (body + emit(own)) * (1.0 - ff) + emit(refl * ff + sun * ff * sun_spec) * (1.0 - frost * 0.7);
    let rime = vec3<f32>(0.86, 0.94, 1.0) * irr * 0.8 + glow * (0.35 * trap + fresh);
    col = mix(col, emit(rime), frost * 0.7);

    // glints: view-dependent micro-facets, faded when sub-pixel
    let gq = f.rest * 60.0;
    let gh = hash33(floor(gq) + floor(v * 5.0) * 17.0 + f.seed * 31.0);
    let tw = pow(0.5 + 0.5 * sin(time() * 7.0 + gh.y * 60.0), 6.0);
    let spot = ss(0.35, 0.0, length(fract(gq) - 0.5 - (gh - 0.5) * 0.4));
    col += emit(step(0.9, gh.x) * spot * tw * ss(1.2, 0.4, length(fwidth(gq))) * irr * 6.0 * look.z);

    let crack = ss(0.035, 0.0, abs(nn.g - 0.5)) * smoothstep(0.3, 0.6, nn.r) * trap_u.z;
    let inner = nov * nov * nov * 0.3;
    col += emit(glow * ((fil + inner) * trap + fresh * (1.5 + 4.0 * fil) + crack * 9.0) + core_col * hot * (trap_u.x * 2.0 + 6.0 * pulse + 3.0 * fresh));
    return vec4<f32>(col, 1.0);
}
