// Ice's Glacial Spike shard (after Ultra Elements' ice.js): a faceted crystal that grows behind a
// glowing front, then flies. Refracting body (IOR from the settings, analytic ellipsoid thickness,
// Beer-Lambert tint), a fake interior of veils, bubbles and cracks from three noise taps along
// the refracted ray, rime on the crystal edges and a frosty rim, twinkling glints.
//
// params: 0 growth, front glow, seed, inner glow; 1 ior, frost, interior, glints;
// 2 lens, metres per local unit, rim frost, -; 3 absorption (1/m); 4 in-scatter colour;
// 5 glow colour; 6..8 the shard's rotation (columns, local to world).

import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, param, time, emit, hash33, noise3v, PI};
import z3d_engine::vfx::scene::{scene_refract, fresnel, env_reflect, beer_lambert};

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    // crystal base (local), crystal length
    @location(2) grow_a: vec4<f32>,
    // crystal axis (local), growth start 0..1
    @location(3) grow_b: vec4<f32>,
    // distance to the triangle's 3 edges (+8 on edges that aren't crystal edges)
    @location(4) edge: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) local: vec3<f32>,
    @location(2) rest: vec3<f32>,
    @location(3) edge: vec3<f32>,
    @location(4) front: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var out: Out;
    let shard = param(0u);
    var p = v.position;
    let g = clamp((shard.x - v.grow_b.w) / max(1.0 - v.grow_b.w, 1e-3), 0.0, 1.0);
    // vertices past the front are clamped onto it: the tip triangles fold into a flat cap
    let h = dot(p - v.grow_a.xyz, v.grow_b.xyz);
    let hmax = g * v.grow_a.w;
    p -= v.grow_b.xyz * max(h - hmax, 0.0);
    let rad = p - v.grow_a.xyz - v.grow_b.xyz * min(h, hmax);
    p -= rad * (1.0 - mix(0.3, 1.0, sqrt(g)));   // thin while young
    out.front = hmax - min(h, hmax);
    out.local = p;
    out.rest = v.position;
    out.edge = v.edge.xyz;
    let w = get_world_from_local(v.instance) * vec4<f32>(p, 1.0);
    out.world = w.xyz;
    out.clip = view.clip_from_world * w;
    return out;
}

// Lit colour in the original's units, as light in the scene (as the engine's spikes and volumes).
fn lit(c: vec3<f32>) -> vec3<f32> {
    return c * view.exposure * 370.0;
}

// Smoothstep that allows reversed edges (WGSL leaves them undefined).
fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// Exit distance from o (on or inside) along d through an axis-aligned ellipsoid.
fn ellipsoid_exit(o: vec3<f32>, d: vec3<f32>, c: vec3<f32>, ax: vec3<f32>) -> f32 {
    let oo = (o - c) / ax;
    let dd = d / ax;
    let a = dot(dd, dd);
    let b = dot(oo, dd);
    let cc = dot(oo, oo) - 1.0;
    return max((-b + sqrt(max(b * b - a * cc, 0.0))) / a, 0.0);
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
    let shard = param(0u);
    let look = param(1u);
    let look2 = param(2u);
    let absorb = param(3u).xyz;
    let inscat = param(4u).xyz;
    let glow = param(5u).xyz;
    var n = normalize(cross(dpdx(f.world), dpdy(f.world)));   // flat facets
    let v = normalize(view.world_position - f.world);
    if (dot(n, v) < 0.0) {
        n = -n;
    }
    let nov = max(dot(n, v), 1e-3);
    let ior = look.x;
    let s = look2.y;
    let g = clamp(shard.x, 0.05, 1.0);
    let seed = shard.z;
    let sun_dir = fx.sun_dir.xyz;
    // the original's units: our sun as its sun, our ambient as its sky
    let sun = fx.sun_color.rgb * 16.0;
    let ambient = fx.ambient.rgb * 2.4;

    // through the body: the analytic thickness of the main crystal's ellipsoid (grown with it)
    let r = refract(-v, n, 1.0 / ior);
    let ld = vec3<f32>(dot(param(6u).xyz, r), dot(param(7u).xyz, r), dot(param(8u).xyz, r));
    let sg = mix(0.3, 1.0, sqrt(g));
    let tl = max(ellipsoid_exit(f.local, ld, vec3<f32>(0.0, 0.0, -1.0 + 0.5 * g), vec3<f32>(0.1 * sg, 0.1 * sg, 0.5 * g)), 0.03);
    let thick = tl * s;
    let bg = scene_refract(f.clip, f.world, n, v, ior, thick * look2.x).rgb;
    let tr = beer_lambert(absorb, thick);

    // light: the sun (sharp GGX on the flat facet) and the sky
    let nol = max(dot(n, sun_dir), 0.0);
    let hh = normalize(sun_dir + v);
    let sun_spec = d_ggx(max(dot(n, hh), 0.0), 0.0009) * v_smith(nov, nol, 0.0009) * nol * PI;
    let irr = ambient + sun * nol;
    let irr_omni = ambient + sun * 0.5;

    // fake interior: 3 taps along the refracted ray read as bubbles, veils and cracks
    var scat = 0.0;
    for (var i = 1; i <= 3; i++) {
        let k = f32(i) * 0.25;
        let q = (f.rest + ld * tl * k) * s + seed;
        let nn = noise3v(q * 1.1);
        let b = noise3v(q * 4.5 + 0.37).a;
        let veil = ss(0.62, 0.9, nn.r) * 0.25;
        let bubble = ss(0.9, 0.97, b) * 2.2;
        let crack = ss(0.025, 0.0, abs(nn.g - 0.55)) * ss(0.35, 0.6, nn.r) * 1.6;
        scat += (veil + bubble + crack) * exp(-absorb.g * thick * k);
    }
    scat *= look.z / 3.0;

    // frost coat: rime on the crystal edges, a rough white rim at grazing angles, a frosted tail
    let fp = f.rest * s;
    let fe = noise3v(fp * 2.6 + seed * 1.7);
    let ed = min(min(f.edge.x, f.edge.y), f.edge.z) * s;
    let ew = 0.014 * (0.25 + 1.75 * fe.r * fe.r);
    var frost = ss(ew, ew * 0.1, ed - (fe.g - 0.5) * 0.008);
    frost = max(frost, pow(1.0 - nov, 2.5) * ss(0.35, 0.75, fe.b + 0.15) * look2.z);
    frost = max(frost, ss(-0.6, -0.95, f.rest.z + (fe.a - 0.5) * 0.25) * 0.9);
    frost = clamp(frost * look.y, 0.0, 1.0);

    // compose: the transmitted scene (already light in the scene) plus the ice's own light (in the
    // original's units, through emit)
    let ff = fresnel(nov, 0.018);
    let refl = env_reflect(reflect(-v, n), 0.03) * 2.4;
    let own_body = inscat * irr_omni * 0.5 * (1.0 - dot(tr, vec3<f32>(0.3333))) + vec3<f32>(0.8, 0.92, 1.0) * irr_omni * scat * 0.25;
    let surface = (refl * ff + sun * ff * sun_spec) * (1.0 - frost * 0.8);
    var col = (bg * tr) * (1.0 - ff) + lit(own_body * (1.0 - ff) + surface);
    col = mix(col, lit(vec3<f32>(0.85, 0.93, 1.0) * irr), frost * 0.85);

    // glints: random micro-facets whose hash changes with the view, twinkling; faded when sub-pixel
    let gq = fp * 42.0;
    let gh = hash33(floor(gq) + floor(v * 5.0) * 17.0 + seed);
    let tw = pow(0.5 + 0.5 * sin(time() * 7.0 + gh.y * 60.0), 6.0);
    let spot = ss(0.35, 0.0, length(fract(gq) - 0.5 - (gh - 0.5) * 0.4));
    let glint = step(0.9, gh.x) * spot * tw * ss(1.2, 0.4, length(fwidth(gq))) * (0.35 + frost);
    col += lit(glint * irr * 6.0 * look.w);

    // growth front: the forming cap and a band under it glow; a faint cold core in flight
    let band = exp(-f.front * 45.0) * shard.y;
    col += emit(glow * (band * 5.0 + shard.w * (0.35 * scat + 0.6 * pow(1.0 - nov, 3.0) + 0.04)));
    return vec4<f32>(col, 1.0);
}
