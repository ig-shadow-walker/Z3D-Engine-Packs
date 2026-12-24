// Thunderstorm's rain and cloud deck (after Ultra Elements' thunderstorm.glsl.js STORM_FRAG): one
// cylinder drawn from inside, marching the rain below the deck (sheets, distance fog, floor mist)
// and the deck itself, lit by the sky from above and the flash slots from inside. Nothing here
// glows. params[11]: wall cloud drop, outer rise, underside relief, plate relief (m).
// params[12]: sigma 1/m, base ambient, seed, proxy radius. params[13]: sheets, background, far fog,
// floor mist (1/m). params[14]: cloud steps, rain taps, fog start (m), camera-above fade.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;
import z3d_engine::vfx::scene;
import super::thunderstorm_sky;

struct March {
    scat: vec3<f32>,
    t: f32,
    z: f32,
    w: f32,
}

var<private> g: March;
var<private> g_h: f32 = 0.0;
var<private> g_n: f32 = 0.5;
var<private> g_plate: f32 = 0.0;

fn shape() -> vec4<f32> { return fx::param(11u); }
fn look() -> vec4<f32> { return fx::param(12u); }
fn fog() -> vec4<f32> { return fx::param(13u); }
fn march() -> vec4<f32> { return fx::param(14u); }

fn deck_sigma(p: vec3<f32>) -> f32 {
    let c = thunderstorm_sky::cell();
    let d4 = thunderstorm_sky::deck();
    let q = p.xz - c.xy;
    let r = length(q) + 1e-3;
    let rn = r / c.z;
    let a = c.w / (1.0 + rn * rn) * 6.2831853;
    let ca = cos(a);
    let sa = sin(a);
    let qr = vec2<f32>(ca * q.x - sa * q.y, sa * q.x + ca * q.y);
    let n = fx::noise3v(vec3<f32>(qr.x, (p.y - d4.x) * 1.4, qr.y) * 0.047 + look().z);
    g_n = n.b;
    var base = d4.x - shape().x * exp(-rn * rn * 1.3) + shape().y * thunderstorm_sky::ss(1.2, 3.4, rn) + (n.r - 0.5) * shape().z;
    base += g_plate;
    let top = d4.y + (n.g - 0.5) * 5.0;
    var d = thunderstorm_sky::ss(base - 0.3, base + 2.2, p.y) * (1.0 - thunderstorm_sky::ss(top - 3.0, top, p.y));
    if (d <= 0.0) {
        return 0.0;
    }
    // It spreads from the cell outwards in billows, and dies eroding billow by billow.
    d *= thunderstorm_sky::ss(-6.0, 6.0, d4.z - r + (n.r - 0.5) * 18.0);
    d *= thunderstorm_sky::ss(d4.w - 0.1, d4.w + 0.3, 0.25 + n.r * 0.75 + (1.0 - d4.w) * 0.35) * (1.0 - d4.w * d4.w);
    g_h = (p.y - base) / max(top - base, 1.0);
    return d * look().x * (0.75 + 0.5 * n.b) * march().w;
}

fn cloud_light(p: vec3<f32>, s: f32) -> vec3<f32> {
    let h = clamp(g_h, 0.0, 1.0);
    var l = thunderstorm_sky::amb0() * mix(look().y * (0.3 + 1.8 * g_n * g_n), 1.05, h * h);
    let sun_dir = fx::fx.sun_dir.xyz;
    if (sun_dir.y > 0.0) {
        l += thunderstorm_sky::sun0() * exp(-(1.0 - h) * 1.8 / max(sun_dir.y, 0.15)) * 0.7;
    }
    var fl = thunderstorm_sky::flash_at(p);
    if (dot(fl, fl) > 1e-4) {
        let d = thunderstorm_sky::flash_slot(0u).xyz - p;
        let dl = length(d) + 1e-3;
        let st = min(2.6, dl * 0.5);
        let s2 = deck_sigma(p + d / dl * st);
        let od = (s + s2) * st * 0.5;
        fl *= exp(-od) + 0.4 * exp(-0.2 * od);
    }
    return thunderstorm_sky::cloud_col() * (l + fl);
}

fn march_cloud(o: vec3<f32>, rd: vec3<f32>, a0: f32, b: f32, frag: vec2<f32>) {
    var a = a0;
    if (b <= a) {
        return;
    }
    let c = thunderstorm_sky::cell();
    let d4 = thunderstorm_sky::deck();
    // Stacked plates wound round the cell: one tap per ray where it meets the base.
    var dyr = rd.y;
    if (abs(rd.y) < 1e-3) {
        dyr = 1e-3;
    }
    let q = o.xz + rd.xz * clamp((d4.x - o.y) / dyr, a, b) - c.xy;
    let r = length(q) + 1e-3;
    let rn = r / c.z;
    let turn = atan2(q.y, q.x) / 6.2831853 + c.w * 0.75 / (1.0 + rn * rn);
    g_plate = (fx::noise3(vec3<f32>(turn * 2.0, r * 0.11 - turn, 0.37)) - 0.5) * shape().w * thunderstorm_sky::ss(1.0, 5.0, r);
    let y_start = d4.x - shape().x * exp(-rn * rn * 1.3) + shape().y * thunderstorm_sky::ss(1.2, 3.4, rn) + g_plate - 0.6 * shape().z - 0.5;
    if (o.y < y_start && dyr > 0.0) {
        a = max(a, (y_start - o.y) / dyr);
    }
    let len_all = min(b - a, 22.0);
    if (len_all <= 0.0) {
        return;
    }
    let n = i32(march().x);
    let dt = len_all / f32(n);
    var t = a + dt * fract(52.9829189 * fract(dot(frag, vec2<f32>(0.06711056, 0.00583715))));
    var len = 0.5 * dt;
    var s_prev = 0.0;
    var lin = thunderstorm_sky::cloud_col() * (thunderstorm_sky::amb0() * look().y + thunderstorm_sky::flash_at(o + rd * (a + len_all)));
    var lit = 0;
    for (var i = 0; i <= 16; i++) {
        if (i > n || g.t < 0.015) {
            break;
        }
        var s = s_prev;
        if (i < n) {
            let p = o + rd * t;
            s = deck_sigma(p);
            if (s > 1e-3) {
                if ((lit & 1) == 0) {
                    lin = cloud_light(p, s);
                }
                lit++;
            }
        } else {
            len = 0.5 * dt;
        }
        var sg = 0.5 * (s + s_prev);
        if (i == 0) {
            sg = s;
        }
        s_prev = s;
        if (sg > 1e-4) {
            let aa = g.t * (1.0 - exp(-sg * len));
            g.scat += aa * lin;
            g.z += aa * (t - 0.5 * len);
            g.w += aa;
            g.t -= aa;
        }
        t += dt;
        len = dt;
    }
    // Past the march the deck just carries on to the horizon.
    if (b - a > len_all) {
        let aa = g.t * (1.0 - exp(-(b - a - len_all) * 0.25 * look().x * thunderstorm_sky::ss(0.0, 8.0, d4.z - length(o.xz + rd.xz * b - c.xy))));
        g.scat += aa * lin;
        g.z += aa * b;
        g.w += aa;
        g.t -= aa;
    }
}

fn add_slab(p: vec3<f32>, t: f32, od: f32, light_k: f32) {
    if (od < 1e-4) {
        return;
    }
    let aa = g.t * (1.0 - exp(-od));
    let a0 = thunderstorm_sky::amb0();
    g.scat += aa * thunderstorm_sky::cloud_col() * (mix(a0, vec3<f32>(dot(a0, vec3<f32>(0.3, 0.6, 0.1))), 0.6) * light_k + thunderstorm_sky::flash_at(p) * 0.5);
    g.z += aa * t;
    g.w += aa;
    g.t -= aa;
}

fn march_rain(o: vec3<f32>, rd: vec3<f32>, a: f32, b: f32) {
    let l = b - a;
    if (l <= 0.0) {
        return;
    }
    let n = march().y;
    let rain = thunderstorm_sky::rain().x;
    let c = thunderstorm_sky::cell();
    for (var i = 0.0; i < n; i += 1.0) {
        let s0 = i / n;
        let s1 = (i + 1.0) / n;
        let ta = a + l * s0 * s0;
        let tb = a + l * s1 * s1;
        let tm = 0.5 * (ta + tb);
        let p = o + rd * tm;
        let r = length(p.xz - c.xy);
        let under = thunderstorm_sky::ss(thunderstorm_sky::deck().z, thunderstorm_sky::deck().z - 8.0, r);
        let sheet = mix(0.3, thunderstorm_sky::ss(0.47, 0.7, thunderstorm_sky::curtain(p)), exp(-(tb - ta) * 0.035));
        add_slab(p, tm, (fog().y + fog().x * sheet) * rain * under * (tb - ta), 0.2);
    }
    // Far fog: the storm swallows the horizon.
    let far_l = max(b - max(a, march().z), 0.0);
    add_slab(o + rd * b, b, far_l * fog().z, 0.1);
    // Floor mist: the exact height integral along the ray, one noise tap for the rolling structure.
    let ya = max(o.y + rd.y * a, 0.0);
    let yb = max(o.y + rd.y * b, 0.0);
    let hs = 0.55;
    var od = exp(-ya / hs) * l;
    if (abs(ya - yb) > 1e-3) {
        od = hs * abs(exp(-ya / hs) - exp(-yb / hs)) * l / abs(ya - yb);
    }
    let pe = o + rd * mix(a, b, 0.85);
    let tm = fx::time();
    let np = vec3<f32>(pe.xz * 0.11 - thunderstorm_sky::rain().yz * tm * 0.09, tm * 0.06);
    let nm = fx::noise3(np.xzy);
    add_slab(pe, mix(a, b, 0.85), od * fog().w * rain * thunderstorm_sky::ss(0.3, 0.75, nm), 0.28);
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    g = March(vec3<f32>(0.0), 1.0, 0.0, 0.0);
    let o = view.world_position;
    let rd = normalize(mesh.world_position.xyz - o);
    let fwd = -normalize(vec3<f32>(view.world_from_view[2].xyz));
    let cos_v = max(dot(rd, fwd), 1e-3);
    var t0 = 0.0;
    var t1 = scene::scene_view_z(mesh.position) / cos_v;
    let c = thunderstorm_sky::cell();
    let oc = o.xz - c.xy;
    let qa = dot(rd.xz, rd.xz);
    let qb = dot(oc, rd.xz);
    let qc = dot(oc, oc) - look().w * look().w;
    if (qa > 1e-6) {
        let disc = qb * qb - qa * qc;
        if (disc <= 0.0) {
            discard;
        }
        let sq = sqrt(disc);
        t0 = max((-qb - sq) / qa, 0.0);
        t1 = min(t1, (-qb + sq) / qa);
    } else if (qc > 0.0) {
        discard;
    }
    if (rd.y < -1e-4) {
        t1 = min(t1, -o.y / rd.y);
    }
    if (t1 <= t0) {
        discard;
    }
    var dy = rd.y;
    if (abs(rd.y) < 1e-4) {
        dy = 1e-4;
    }
    let d4 = thunderstorm_sky::deck();
    let y_base = d4.x;
    let y_low = y_base - shape().x - 0.5 * shape().z - 0.5 * shape().w - 0.3;
    let y_top = d4.y + 3.0;
    let ty0 = (y_low - o.y) / dy;
    let ty1 = (y_top - o.y) / dy;
    let tb = (y_base - o.y) / dy;
    let c0 = max(t0, min(ty0, ty1));
    let c1 = min(t1, max(ty0, ty1));
    if (o.y < y_base) {
        // Under the deck: rain, then cloud.
        var end = t1;
        if (dy > 0.0) {
            end = min(t1, tb);
        }
        march_rain(o, rd, t0, end);
        if (dy > 0.0) {
            march_cloud(o, rd, c0, c1, mesh.position.xy);
        }
    } else {
        // In or above it: cloud, then the rain below.
        march_cloud(o, rd, c0, c1, mesh.position.xy);
        if (dy < 0.0) {
            march_rain(o, rd, max(t0, tb), t1);
        }
    }
    let alpha = 1.0 - g.t;
    if (alpha < 0.002) {
        discard;
    }
    return vec4<f32>(g.scat * thunderstorm_sky::lit_scale() * view.exposure, alpha);
}
