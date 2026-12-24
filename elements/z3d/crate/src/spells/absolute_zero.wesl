// Absolute Zero's bell of freezing fog (after Ultra Elements' absolute-zero.js): a short march
// through a noise density inside a proxy ellipsoid, never a surface. Thickest and whitest at the
// base, near clear at the crown, its outline eroded and drifting; once down a skirt of it rolls
// out over the floor. Inside, the scene drains to a cold monochrome by how much frozen air the view
// ray crosses (a photo-negative flash before it bursts), and diamond dust twinkles.
//
// Drawn from inside (back faces, no depth test) in two passes with premultiplied blending: the
// grade (a refracting shape, which can read the scene) and the fog (drawn after every transparent
// effect, as the original draws it last).
//
// params: 0 centre (y = base height), radius; 1 grade, roll-out, agitation, fog amount;
// 2 desaturate, negative, -, seed; 3 haze, glints, pass (0 grade, 1 fog), march steps; 4 tint (cold grade);
// 5 glow (the bell's cold light).

import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, param, time, emit, hash33, noise3v, PI};
import z3d_engine::vfx::scene::{scene_color, scene_view_z, screen_uv};

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
}


struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var out: Out;
    let w = get_world_from_local(v.instance) * vec4<f32>(v.position, 1.0);
    out.world = w.xyz;
    out.clip = view.clip_from_world * w;
    return out;
}

const LUM: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);
// the proxy's extent in bell radii
const BOX: vec3<f32> = vec3<f32>(1.75, 1.2, 1.75);

// Lit colour in the original's units, as light in the scene (as the engine's spikes and volumes).
fn lit(c: vec3<f32>) -> vec3<f32> {
    return c * view.exposure * 370.0;
}

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// Freezing fog in bell space (q = (p - C) / R).
fn fog_d(q: vec3<f32>, drift: vec3<f32>) -> f32 {
    let a = param(1u);
    let n = noise3v(q * 0.55 + drift);
    let wf = n.g * 0.625 + n.b * 0.25 + n.a * 0.125;
    let h = max(q.y, 0.0);
    let r = length(q);
    let edge = 0.84 + (n.r - 0.5) * 0.4;
    let bell = ss(edge + 0.14, edge - 0.3, r) * mix(1.0, 0.07, ss(0.0, 0.9, h));
    let skirt = exp(-h * 7.0) * ss(1.0 + 0.6 * a.y, 0.8, length(q.xz) + (n.r - 0.5) * 0.6) * a.y;
    let d = max(bell, skirt);
    return clamp((d - (1.0 - wf) * 0.5 * (1.0 - 0.6 * d)) * 1.6, 0.0, 1.0);
}

@fragment
fn fragment(f: Out) -> @location(0) vec4<f32> {
    let dome = param(0u);
    let a = param(1u);
    let b = param(2u);
    let cc = param(3u);
    let tint = param(4u).xyz;
    let glow = param(5u).xyz;
    let c = dome.xyz;
    let r = dome.w;
    let ro = view.world_position;
    let rd = normalize(f.world - ro);
    // the ray through the proxy's ellipsoid, above the base plane
    let o = (ro - c) / (BOX * r);
    let dv = rd / (BOX * r);
    let qa = dot(dv, dv);
    let qb = dot(o, dv);
    var h = qb * qb - qa * (dot(o, o) - 1.0);
    if (h <= 0.0) {
        discard;
    }
    h = sqrt(h);
    var t0 = (-qb - h) / qa;
    var t1 = (-qb + h) / qa;
    let ry = select(1e-6, rd.y, abs(rd.y) > 1e-6);
    let tp = (c.y - ro.y) / ry;
    if (rd.y > 0.0) {
        t0 = max(t0, tp);
    } else {
        t1 = min(t1, tp);
    }
    let fwd = -vec3<f32>(view.view_from_world[0][2], view.view_from_world[1][2], view.view_from_world[2][2]);
    let cos_v = dot(rd, fwd);
    let t_scene = scene_view_z(f.clip) / max(cos_v, 1e-3);
    // tighten to where fog can be: the bell's sphere (r < 1.2) and the skirt's slab (0 < h < 0.5)
    let oq = (ro - c) / r;
    let bq = dot(oq, rd);
    var hq = bq * bq - dot(oq, oq) + 1.44;
    var sa = 1e9;
    var sb = -1e9;
    if (hq > 0.0) {
        hq = sqrt(hq);
        sa = (-bq - hq) * r;
        sb = (-bq + hq) * r;
    }
    let ty = (c.y + 0.5 * r - ro.y) / ry;
    let t_in = max(max(t0, 0.0), min(sa, min(tp, ty)));
    let t_out = min(min(t1, t_scene), max(sb, max(tp, ty)));
    if (t_out <= t_in) {
        discard;
    }

    // march: optical depth for the grade, lit fog for the colour
    let steps = i32(cc.w);
    let dt = (t_out - t_in) / f32(steps);
    var t = t_in + dt * hash33(vec3<f32>(f.clip.xy, 17.0)).x;
    let tt = time();
    let drift = vec3<f32>(b.w, -tt * 0.07, tt * 0.03) + vec3<f32>(0.0, -tt * 0.25, 0.0) * a.z;
    let sigma = 0.75 * cc.x * a.w;
    var tr = 1.0;
    var tau = 0.0;
    var scat = 0.0;
    var hs = 0.0;
    var tm = 0.0;
    for (var i = 0; i < 16; i++) {
        if (i >= steps || tr < 0.02) {
            break;
        }
        let q = (ro + rd * t - c) / r;
        let s = fog_d(q, drift) * sigma * dt;
        let aa = tr * (1.0 - exp(-s));
        scat += aa;
        hs += aa * clamp(q.y, 0.0, 1.0);
        tm += aa * t;
        tau += s;
        tr -= aa;
        t += dt;
    }
    let ws = max(scat, 1e-4);
    // light on the fog: sky and low sun (forward-scattered a little); cold even at sunset
    let sun_dir = fx.sun_dir.xyz;
    // the original's units: our sun as its sun, our ambient as its sky
    let sun = fx.sun_color.rgb * 16.0;
    let ambient = fx.ambient.rgb * 2.4;
    let mu = dot(rd, sun_dir);
    let hg = 0.08 * (1.0 - 0.09) / pow(1.09 - 0.6 * mu, 1.5);
    var irr = ambient * 1.15 + sun * (0.18 + hg);
    irr = mix(irr, vec3<f32>(dot(irr, LUM)) * vec3<f32>(0.86, 0.95, 1.1), 0.7) * (0.8 + 0.3 * hs / ws);
    let fog = lit(vec3<f32>(0.84, 0.91, 0.97) * irr * scat) + emit(glow * (0.03 + 0.35 * a.z * a.z) * scat);

    // grade: a cold monochrome by how much frozen air the ray crossed, and a log-space negative
    // about the scene's mean level for the burst (the scene is already light in the scene: the
    // original's levels go through emit)
    let spix = scene_color(screen_uv(f.clip));
    let lum = dot(spix, LUM);
    let lm = max(dot(lit(ambient + sun * 0.25), LUM) * 0.35, 1e-6);
    let lneg = min(lm * lm / max(lum, lm * 0.15), lm * 6.0);
    let mono = tint * mix(lum, lneg, b.y) * 1.1;
    let dmin = length(cross(oq, rd));
    let gd = a.x * (1.0 - exp(-tau * 1.5 - 0.5 * a.w * ss(1.15, 0.3, dmin))) * max(b.x, b.y);

    // diamond dust: three nested shells of 4 cm cells, one facet in twelve catching the light
    var dust = vec3<f32>(0.0);
    let pix = length(fwidth(rd));
    for (var k = 0; k < 3; k++) {
        let rr = (0.3 + 0.27 * f32(k)) * r;
        let oc = ro - c - vec3<f32>(0.0, 0.15 * r, 0.0);
        let bb = dot(oc, rd);
        let hh = bb * bb - dot(oc, oc) + rr * rr;
        if (hh <= 0.0) {
            continue;
        }
        var tk = -bb - sqrt(hh);
        if (tk < t_in || tk > t_out) {
            tk = -bb + sqrt(hh);
        }
        if (tk < t_in || tk > t_out) {
            continue;
        }
        let p = ro + rd * tk;
        let gq = (p - c) * 25.0 + f32(k) * 7.31 + b.w;
        let gh = hash33(floor(gq));
        let nf = normalize(gh * 2.0 - 1.0);
        let spec = pow(max(dot(nf, normalize(sun_dir - rd)), 0.0), 300.0);
        let tw = pow(0.5 + 0.5 * sin(tt * (4.0 + 6.0 * gh.z) + gh.y * 60.0), 8.0);
        let spot = ss(0.3, 0.0, length(fract(gq) - 0.5 - (gh - 0.5) * 0.4));
        let fade = ss(1.2, 0.4, 25.0 * tk * pix);
        dust += step(0.92, gh.x) * spot * fade * (lit(sun * spec * 40.0 + irr * 2.0 * tw) + emit(glow * 0.5 * tw));
    }
    dust *= cc.y * a.w * ss(0.0, 0.15, a.x + a.w * 0.1);

    // The original's out = fog + dust + scene * T * (1 - gd) + T * mono * gd, in two passes: the
    // grade (a refracting shape, before transparent effects: scene' = scene (1 - gd) + mono gd), then
    // the fog over everything (a transparent shape drawn last: fog + dust + scene' T).
    if (cc.z < 0.5) {
        return vec4<f32>(mono * gd, gd);
    }
    return vec4<f32>(fog + dust * mix(1.0, tr, 0.5), 1.0 - tr);
}
