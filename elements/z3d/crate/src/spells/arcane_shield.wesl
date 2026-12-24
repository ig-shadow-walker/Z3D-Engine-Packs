// Aegis, the energy dome (after Ultra Elements' arcane.js SHIELD_VERT/FRAG): soap-film optics and
// plasma emission on one sphere, shaded per pixel as two walls (the far wall from an analytic
// ray-sphere exit). Thin-film interference on the sky reflection, plasma filaments, refraction with
// dispersion where the membrane bends, ripple packets with hex cells lit in the attacker's colour,
// a ragged incandescent rise front while forming and burn-through holes while dissolving, a hot
// contact line where it cuts the scene (needs the depth prepass). A Refract shape: premultiplied
// over the scene.
//
// params: 0 sphere (centre, radius); 1 form (rise 0..1.25, dissolve 0..1, intensity, seed);
// 2 look (filaments, distortion, ripple speed rad/s, thin film); 3 colour, w wobble;
// 4 core, w inside (1: the camera is inside); 5 glow, w live ripples; 6..13 ripples (dir *
// strength, age s); 14, 15 the ripples' colours, packed r + 256 g + 65536 b (bytes), four each.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, emit, time, noise3, noise3v, curl3, hash12, PI};
import z3d_engine::vfx::scene::{scene_color, scene_view_z, screen_uv, env_reflect, fresnel};

const MAX_HITS: u32 = 8u;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) view_z: f32,
}

fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let s = fx.params[0];
    let n = normalize(v.position);
    o.world = s.xyz + n * s.w * (1.0 + fx.params[3].w * (1.5 * n.y * n.y - 0.5));
    let vp = view.view_from_world * vec4<f32>(o.world, 1.0);
    o.view_z = -vp.z;
    if (s.w > 0.0) {
        o.clip = view.clip_from_view * vp;
    } else {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    return o;
}

var<private> g_field: f32;

// plasma filaments crawling over the membrane: ridged fbm, domain-warped by curl noise
fn filaments(n: vec3<f32>) -> f32 {
    let t = time();
    let seed = fx.params[1].w;
    let w = curl3(n * 0.31 + vec3<f32>(seed, t * 0.05, 0.0));
    let p = n * 0.83 + w * 0.12 + vec3<f32>(t * 0.025, -t * 0.06, seed);
    let a = noise3v(p);
    let b = noise3(p * 2.17 + w * 0.1 + vec3<f32>(0.37, 0.37 - t * 0.22, 0.37));
    g_field = a.r;
    let ra = 1.0 - abs(a.r * 2.0 - 1.0);
    let rb = 1.0 - abs(b * 2.0 - 1.0);
    var r4 = ra * ra;
    r4 *= r4;
    var r16 = r4 * r4;
    r16 *= r16;
    var f4 = rb * rb;
    f4 *= f4;
    var f16 = f4 * f4;
    f16 *= f16;
    let mask = sstep(0.3, 0.75, a.g);
    return (r16 * 1.5 + r4 * 0.06 + f16 * 0.45) * (0.15 + 0.85 * mask);
}

// hexagonal lattice: xy = offset from the cell centre (edge at |.| ~ 0.5), zw = cell id
fn hex_cell(p: vec2<f32>) -> vec4<f32> {
    let k = vec2<f32>(1.0, 1.7320508);
    let hc = floor(vec4<f32>(p, p - vec2<f32>(0.5, 1.0)) / k.xyxy) + 0.5;
    let h = vec4<f32>(p - hc.xy * k, p - (hc.zw + 0.5) * k);
    if (dot(h.xy, h.xy) < dot(h.zw, h.zw)) {
        return vec4<f32>(h.xy, hc.xy);
    }
    return vec4<f32>(h.zw, hc.zw + 0.5);
}

fn hit_colour(i: u32) -> vec3<f32> {
    let packed = fx.params[14u + i / 4u][i % 4u];
    let b = floor(packed / 65536.0);
    let g = floor((packed - b * 65536.0) / 256.0);
    let r = packed - b * 65536.0 - g * 256.0;
    return vec3<f32>(r, g, b) / 255.0;
}

struct Ripples {
    tilt: vec3<f32>,
    crest: vec3<f32>,
    spot: f32,
    ink: vec3<f32>,
}

fn ripples(n: vec3<f32>, fil: f32) -> Ripples {
    var r: Ripples;
    r.tilt = vec3<f32>(0.0);
    r.crest = vec3<f32>(0.0);
    r.spot = 0.0;
    r.ink = vec3<f32>(0.0);
    let count = u32(fx.params[5].w);
    let look = fx.params[2];
    for (var i = 0u; i < MAX_HITS; i++) {
        if (i >= count) {
            break;
        }
        let hh = fx.params[6u + i];
        let s = length(hh.xyz);
        let hd = hh.xyz / s;
        let c = clamp(dot(n, hd), -1.0, 1.0);
        let ang = acos(c);
        let fr = hh.w * look.z;
        let x = (ang - fr) / 0.15;
        let a = s * exp(-1.4 * hh.w - x * x) * inverseSqrt(max(sin(ang), 0.15));
        let ph = x * 4.2 + vec3<f32>(-0.22, 0.0, 0.22);
        var cr = max(cos(ph), vec3<f32>(0.0));
        cr *= cr;
        cr *= cr;
        r.crest += a * cr;
        let away = n * c - hd;
        let al = sqrt(dot(away, away));
        r.tilt += away * (a * sin(ph.y) / max(al, 1e-3));
        r.spot += s * exp(-ang * ang * 45.0 - hh.w * 6.0);
        // splash: spreads like a thrown liquid (radius ~ sqrt t), thinning and tearing as it goes
        let sp = 0.12 + 0.95 * sqrt(hh.w);
        let splash = s * exp(-2.2 * hh.w) * (1.0 - sstep(sp * 0.35, sp, ang)) * (0.25 + 2.5 * fil + 0.6 * (1.0 - sstep(0.0, 0.3, ang)));
        // hex cells in the impact's own azimuthal-equidistant frame
        var up = vec3<f32>(1.0, 0.0, 0.0);
        if (abs(hd.y) < 0.9) {
            up = vec3<f32>(0.0, 1.0, 0.0);
        }
        let t1 = normalize(cross(hd, up));
        let t2 = cross(hd, t1);
        let q = vec2<f32>(dot(away, t1), dot(away, t2)) * (ang / max(al, 1e-4)) / 0.11;
        let hx = hex_cell(q);
        let he = max(dot(abs(hx.xy), vec2<f32>(0.5, 0.8660254)), abs(hx.x));
        let ca = length(q - hx.xy) * 0.11;
        let d = fr - ca;
        let lit = sstep(-0.04, 0.02, d) * exp(-max(d, 0.0) * 4.5) * (1.0 - sstep(0.5, 1.7, ca));
        let hex_e = s * exp(-1.2 * hh.w) * lit * (sstep(0.38, 0.49, he) + 0.1) * (0.4 + hash12(hx.zw + f32(i) * 7.3));
        r.ink += hit_colour(i) * (splash * 2.2 + hex_e * 2.5 * look.x);
    }
    return r;
}

struct Wall {
    emit: vec3<f32>,
    alive: f32,
    edge: f32,
    tilt: vec3<f32>,
}

// emission of the membrane at unit normal n; lb = 1 - |cos| (0 face-on, 1 grazing)
fn wall(n: vec3<f32>, lb: f32) -> Wall {
    var w: Wall;
    let sphere = fx.params[0];
    let form = fx.params[1];
    let look = fx.params[2];
    let colour = fx.params[3].rgb;
    let core = fx.params[4].rgb;
    let glow = fx.params[5].rgb;
    let fil = filaments(n);
    // u: arc length up the dome, 0 on the floor ring, 1 at the crown
    let phi0 = acos(clamp(-sphere.y / sphere.w, -1.0, 1.0));
    let u = clamp(1.0 - acos(clamp(n.y, -1.0, 1.0)) / phi0, 0.0, 1.0);
    let f = form.x - u - 0.2 * (g_field - 0.5);
    let g = g_field * 0.9 + (1.0 - u) * 0.45 + 0.05 - form.y * 1.45;
    w.alive = step(0.0, f) * step(0.0, g);
    w.edge = exp(-f * f * 5000.0) + 0.15 * exp(-f * f * 500.0);
    if (form.y > 0.0) {
        w.edge += exp(-g * g * 6000.0) + 0.15 * exp(-g * g * 600.0);
    }
    let rp = ripples(n, fil);
    w.tilt = rp.tilt;
    let rim = lb * lb * lb;
    let wave = rp.crest.g;
    let e = glow * (0.012 + 0.55 * rim)
        + mix(colour, core, 0.3) * fil * look.x * (0.3 + 1.4 * rim + 2.5 * wave)
        + (core * 1.5 + colour) * rp.crest * 1.1
        + rp.ink + (core * 4.0 + rp.ink * 0.5) * rp.spot;
    w.emit = e * w.alive + (core * 3.0 + colour * 2.0) * w.edge;
    return w;
}

@fragment
fn fragment(i: Out, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let inside = fx.params[4].w > 0.5;
    if (front == inside) {
        discard;
    }
    let sphere = fx.params[0];
    let form = fx.params[1];
    let look = fx.params[2];
    let colour = fx.params[3].rgb;
    let core = fx.params[4].rgb;
    let glow = fx.params[5].rgb;
    let cam = view.world_position;
    let c = sphere.xyz;
    let rr = sphere.w;
    let rd = normalize(i.world - cam);
    let n = normalize(i.world - c);
    let cv = -dot(n, rd);
    let ac = abs(cv);
    let lb = 1.0 - ac;
    let w = wall(n, lb);
    var e = w.emit;
    let alive = w.alive;
    let field = g_field;
    let scene_z = scene_view_z(i.clip);
    // the hot line where the membrane cuts the floor or a dummy
    let dz = max(scene_z - i.view_z, 0.0);
    e += (core * exp(-dz / 0.035) * 2.5 + colour * exp(-dz / 0.18)) * alive;
    if (!inside) {
        // the far wall through this one, then the glowing haze along the chord in between
        let oc = cam - c;
        let b = dot(oc, rd);
        let t_out = -b + sqrt(max(b * b - dot(oc, oc) + rr * rr, 0.0));
        let p_b = cam + rd * t_out;
        let fwd = -vec3<f32>(view.view_from_world[0][2], view.view_from_world[1][2], view.view_from_world[2][2]);
        let kz = max(dot(rd, fwd), 1e-3);
        let z_b = t_out * kz;
        if (z_b < scene_z && p_b.y > 0.0) {
            let wb = wall((p_b - c) / rr, lb);
            e += wb.emit * 0.45;
        }
        let dz_b = abs(scene_z - z_b);
        e += (core * exp(-dz_b / 0.035) * 1.8 + colour * exp(-dz_b / 0.18) * 0.7) * alive * step(-0.2, p_b.y);
        let chord = clamp(min(t_out, scene_z / kz) - i.view_z / kz, 0.0, 2.0 * rr);
        e += glow * chord * 0.02 * alive;
    }
    // optics. Thin film (n = 1.33), swirling with the plasma and draining down
    var nf = n;
    if (cv < 0.0) {
        nf = -n;
    }
    let ff = fresnel(ac, 0.02) * alive;
    let y01 = clamp(i.world.y / max(c.y + rr, 1e-3), 0.0, 1.0);
    let dnm = mix(120.0, 680.0, field) + 280.0 * (1.0 - y01);
    let ct = sqrt(max(1.0 - (1.0 - ac * ac) / 1.769, 0.0));
    let sp = sin(PI * 2.66 * dnm * ct / vec3<f32>(650.0, 532.0, 450.0));
    let film = min(4.0 * ff * sp * sp, vec3<f32>(1.0)) * look.w;
    let refl = env_reflect(reflect(rd, nf), 0.06) * film;
    // refraction where the membrane bends plus a heat-haze wobble there, per channel (dispersion)
    let bend = (w.tilt * 0.05 + nf * (0.03 * lb * lb + 0.05 * w.edge)) * (alive + w.edge);
    let haze = curl3(i.world * 0.45 + vec3<f32>(0.0, -time() * 0.3, form.w)) * 0.006;
    let hh = 0.5 * view.clip_from_view[1][1] / max(i.view_z, 1e-3);
    let res = view.viewport.zw;
    let sc = vec2<f32>(hh * res.y / res.x, hh) * look.y;
    var off = -(view.view_from_world * vec4<f32>(bend, 0.0)).xy * sc;
    let wt = sstep(0.3, 1.5, length(off * res));
    off -= (view.view_from_world * vec4<f32>(haze, 0.0)).xy * sc * wt;
    // view space is y up, the screen y down
    off = vec2<f32>(off.x, -off.y);
    let uv0 = screen_uv(i.clip);
    let refr = vec3<f32>(scene_color(uv0 + off * 0.8).r, scene_color(uv0 + off).g, scene_color(uv0 + off * 1.2).b);
    let col = refr * (1.0 - ff) * wt + emit(refl + e * form.z);
    return vec4<f32>(col, 1.0 - (1.0 - ff) * (1.0 - wt));
}
