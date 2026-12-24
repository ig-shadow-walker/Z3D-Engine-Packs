// Water's stream, ball and dome (one shape per instance), after Ultra Elements' water.js: a
// ballistic tube where every ring is the water after tau seconds of free flight, so the arc, the
// hose whip running down it, the geyser flaring as it slows and the tail flying on after letting
// go are one function. A real rod lens at the nozzle (refraction over the chord, Beer-Lambert,
// Ultra Water's Fresnel and sun); downstream it roughens, clouds with bubbles and tears into holes.
//
// params: 0 A (nozzle xyz or ball centre, seed), 1 B (launch velocity, nozzle radius or ball
// radius), 2 C (tail flow time, head flow time, clock, whip), 3 D (mode: 0 stream, 1 ball, -1
// geyser column; breakup time; landing time; aeration), 4 E (dissolve, neck flare, spreading,
// turbulence), 5..9 the water look (water_shade::look_at(5)), 10.x the absorption gain (uAbsK).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;
import z3d_engine::vfx::scene;
import z3d_engine::vfx::water_shade as ws;

const G: f32 = 9.81;

struct Stream {
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
    d: vec4<f32>,
    e: vec4<f32>,
    s: vec3<f32>,
    u: vec3<f32>,
    sp: f32,
}

fn stream() -> Stream {
    var st: Stream;
    st.a = fx::fx.params[0];
    st.b = fx::fx.params[1];
    st.c = fx::fx.params[2];
    st.d = fx::fx.params[3];
    st.e = fx::fx.params[4];
    st.sp = max(length(st.b.xyz), 1e-3);
    let t0 = st.b.xyz / st.sp;
    var other = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(t0.y) > 0.9) {
        other = vec3<f32>(1.0, 0.0, 0.0);
    }
    st.s = normalize(cross(t0, other));
    st.u = cross(st.s, t0);
    return st;
}

fn stream_vel(st: Stream, tau: f32) -> vec3<f32> {
    return st.b.xyz - vec3<f32>(0.0, G * tau, 0.0);
}

// The hose's aim when this water left is carried down the stream: the whip runs to the tip.
fn stream_at(st: Stream, tau: f32, clock: f32) -> vec3<f32> {
    let te = max(clock - tau, 0.0);
    let amp = st.c.w * (0.004 + 0.03 * exp(-te / 0.25));
    let sway = st.s * amp * sin(te * 9.0 + st.a.w * 6.28) + st.u * 0.5 * amp * cos(te * 6.3 + st.a.w * 6.28);
    return st.a.xyz + (st.b.xyz + sway * st.sp) * tau - vec3<f32>(0.0, G * 0.5 * tau * tau, 0.0);
}

// Continuity: slower water is fatter; turbulent streams entrain air and spread with travel.
fn stream_r(st: Stream, tau: f32) -> f32 {
    let k = st.sp / max(length(stream_vel(st, tau)), 0.1 * st.sp);
    return st.b.w * sqrt(k) * (1.0 + st.e.z * tau / max(st.d.y, 1e-3));
}

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

struct Surf {
    p: vec3<f32>,
    info: vec4<f32>,
    l: vec3<f32>,
    sf: vec3<f32>,
    tf: vec3<f32>,
}

fn surf(st: Stream, u: f32, v: f32) -> Surf {
    var o: Surf;
    let a = u * 6.2831853;
    let ca = cos(a);
    let sa = sin(a);
    let seed = st.a.w;
    if (st.d.x > 0.5) {
        // a held ball of water: low modes wobbling, as a floating drop does, and it swirls
        let ph = v * 3.14159265;
        let t = st.c.z;
        let dir = vec3<f32>(sin(ph) * ca, -cos(ph), sin(ph) * sa);
        let w = 1.0 + 0.07 * sin(dot(dir, vec3<f32>(2.3, 3.1, 1.7)) * 2.0 + t * 6.3) + 0.04 * sin(dot(dir, vec3<f32>(-3.7, 1.3, 2.9)) * 3.0 - t * 9.1)
            + 0.05 * (fx::noise3(dir * 0.05 + vec3<f32>(seed, t * 0.04, 0.0)) - 0.5);
        let c = cos(t * 2.2);
        let s = sin(t * 2.2);
        o.l = vec3<f32>(dir.x * c - dir.z * s, dir.y, dir.x * s + dir.z * c) * st.b.w * vec3<f32>(1.0, 1.0, 6.0);
        o.sf = vec3<f32>(1.0, 0.0, 0.0);
        o.tf = vec3<f32>(0.0, 0.0, 1.0);
        o.info = vec4<f32>(st.d.w, st.b.w, seed, st.d.w);
        o.p = st.a.xyz + dir * st.b.w * w;
        return o;
    }
    let tail = st.c.x;
    let head = st.c.y;
    let clock = st.c.z;
    let tau = mix(tail, head, v);
    var c = stream_at(st, tau, clock);
    let vel = stream_vel(st, tau);
    let sp = max(length(vel), 0.5);
    let tt = normalize(vel + vec3<f32>(0.0, 1e-3, 0.0));
    let s_ = normalize(cross(tt, st.u));
    let u_ = cross(s_, tt);
    let b = clamp(tau / st.d.y, 0.0, 1.0);
    let r = stream_r(st, tau);
    // a round nose until it lands, a round tail once the source stops, a neck at the source
    var cap = 1.0;
    let dh = (head - tau) * sp;
    let dt = (tau - tail) * sp;
    if (head < st.d.z - 1e-3) {
        cap *= sqrt(clamp(dh / (2.0 * r), 0.0, 1.0));
    }
    if (tail > 1e-3) {
        cap *= sqrt(clamp(dt / (2.0 * r), 0.0, 1.0));
    } else {
        cap *= 1.0 + st.e.y * exp(-dt / (1.6 * r));
    }
    // instabilities frozen in the water, growing with travel: lumps, Rayleigh-Plateau, the core wandering
    let z = (clock - tau) * st.sp;
    let zc = z * 0.06 + seed * 3.1;
    let zf = z * 0.21 + seed * 1.7;
    let q = vec3<f32>(ca, sa, 0.0);
    // a geyser column is not round: lobes round it and fingers drawn out along the flow
    let col = select(0.0, 1.0, st.d.x <= -0.5);
    let n1 = fx::noise3(q * mix(0.14, 1.1, col) + vec3<f32>(seed, 0.0, zc)) - 0.5;
    let n2 = fx::noise3(q * mix(0.36, 2.2, col) + vec3<f32>(0.0, seed, zf)) - 0.5;
    let grow = st.e.w + b * b;
    let varic = sin(z * 6.2831853 / max(10.0 * st.b.w, 0.1) + seed * 9.0);
    var rr = r * cap * (1.0 + grow * (1.5 * n1 + 1.2 * n2) + 0.12 * b * varic);
    // a hose jet's last metres fray the same way before they reach what they hit
    let fw = max(col, ss(0.5, 1.0, b));
    if (fw > 0.0) {
        let f = clamp((fx::noise3(vec3<f32>(q.xy * 3.4, z * 0.13) + vec3<f32>(seed * 2.3, 0.4, 0.0)) - 0.5) * 3.2 + 0.5, 0.0, 1.0);
        rr *= 1.0 + fw * (0.12 + 1.5 * b) * (f * f - 0.3);
    }
    let w1 = fx::noise3(vec3<f32>(seed * 0.7, 0.21, zc * 0.8)) - 0.5;
    let w2 = fx::noise3(vec3<f32>(0.63, seed * 0.7, zc * 0.8)) - 0.5;
    c += (s_ * w1 + u_ * w2) * r * 2.4 * b;
    rr = max(rr, 0.002);
    o.l = vec3<f32>(ca * rr, sa * rr, z);
    o.sf = s_;
    o.tf = tt;
    o.info = vec4<f32>(max(b, st.e.x), max(r * cap, 0.01), seed, st.d.w);
    o.p = c + (s_ * ca + u_ * sa) * rr;
    return o;
}

struct VertexIn {
    @location(0) position: vec3<f32>,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // local: across the section (m) and along the water (m), frozen in it
    @location(2) local: vec3<f32>,
    @location(3) side: vec3<f32>,
    @location(4) tangent: vec3<f32>,
    // breakup 0..1, radius (m), seed, aeration
    @location(5) info: vec4<f32>,
    @location(6) ball: f32,
    @location(7) column: f32,
}

@vertex
fn vertex(vin: VertexIn) -> VertexOut {
    var out: VertexOut;
    let st = stream();
    let u = vin.position.x;
    let v = vin.position.y;
    let s0 = surf(st, u, v);
    var dv = 0.005;
    if (v >= 0.995) {
        dv = -0.005;
    }
    let pu = surf(st, u + 0.01, v).p - s0.p;
    let pv = (surf(st, u, v + dv).p - s0.p) * sign(dv);
    let n = cross(pv, pu);
    if (dot(n, n) > 1e-14) {
        out.normal = normalize(n);
    } else {
        out.normal = normalize(s0.p - st.a.xyz);
    }
    out.world = s0.p;
    out.local = s0.l;
    out.side = s0.sf;
    out.tangent = s0.tf;
    out.info = s0.info;
    out.ball = max(st.d.x, 0.0);
    out.column = select(0.0, 1.0, st.d.x <= -0.5);
    out.clip = view.clip_from_world * vec4<f32>(s0.p, 1.0);
    return out;
}

@fragment
fn fragment(i: VertexOut) -> @location(0) vec4<f32> {
    let l = ws::look_at(5u);
    let abs_k = fx::fx.params[10].x;
    let colm = i.column;
    let b = i.info.x;
    let r = i.info.y;
    let seed = i.info.z;
    let aer = i.info.w;
    let vd = normalize(fx::camera_position() - i.world);
    let n0 = normalize(i.normal);
    let nov0 = clamp(dot(n0, vd), 1e-3, 1.0);

    // tears: holes along the flow, opening with travel, silhouette first
    let so = seed * vec3<f32>(0.13, 0.29, 0.37);
    let rr = max(r, 0.02);
    let tx = i.local.xy / rr * 1.4;
    let tz = select(vec2<f32>(0.045, 0.17), vec2<f32>(0.09, 0.3), colm > 0.5);
    let tn = fx::noise3(vec3<f32>(tx * 0.7, i.local.z * tz.x) + so) * 0.6 + fx::noise3(vec3<f32>(tx * 2.6, i.local.z * tz.y) + so.zxy) * 0.4;
    let tear = ss(mix(0.45, 0.3, colm), 1.0, b);
    let rim = 1.0 - nov0;
    let m = (tn - (-0.15 + 0.78 * tear + mix(0.32 * rim * rim * b + 0.5 * rim * ss(0.45, 0.95, b), 0.62 * rim * ss(0.03, 0.3, b), colm))) * 4.0;
    let cov = clamp(m / max(fwidth(m), 1e-4) + 0.5, 0.0, 1.0);
    if (cov < 0.02) {
        discard;
    }

    // the surface: striation along the flow, roughening into lumps with travel
    let h = fx::noise3(vec3<f32>(i.local.xy * 5.0, i.local.z * 0.035) + so) * mix(0.75, 0.35, b)
        + fx::noise3(vec3<f32>(i.local.xy * 12.0, i.local.z * 0.3) + so.yzx) * mix(0.25, 0.65, b);
    var aer_b = clamp(aer + b * b * 0.75, 0.0, 1.0);
    if (colm > 0.5) {
        aer_b = ss(0.015, 0.13, b);
    }
    let n = ws::bump(i.world, n0, h * mix(0.006, 0.035, b) * (1.0 - 0.8 * i.ball) * (1.0 - 0.5 * aer) * (1.0 + 1.5 * colm * aer_b));

    // a real rod lens: in at the surface, out the far side, on to what is behind
    let rd = refract(-vd, n, 1.0 / 1.33);
    let chord = max(-2.0 * r * dot(rd, n0), 0.01);
    let p2 = i.world + rd * chord;
    let n2 = normalize(n0 + rd * chord / r);
    var od = refract(rd, -n2, 1.33);
    if (dot(od, od) < 1e-4) {
        od = reflect(rd, -n2);
    }
    let behind = scene::scene_refract(i.clip, p2, -od, -od, 1.0, 1.5);
    var col = ws::water_surface(i.world, n, vd, behind.rgb, chord * abs_k, 2.0 * r, 1.0 - ss(0.1, 0.5, chord), mix(mix(0.02, 0.12, b), mix(0.04, 0.45, aer_b), colm), l);

    // the aerated core: white where the ray crosses it, a clear sheath at the silhouette
    let th = mix(0.78, 0.3, aer_b);
    var d = 0.0;
    let rl = vec3<f32>(dot(rd, i.side), dot(rd, cross(i.side, i.tangent)), dot(rd, i.tangent));
    for (var k = 0; k < 3; k++) {
        let q = i.local + rl * chord * (0.2 + 0.3 * f32(k));
        d += ss(th, th + 0.2, fx::noise3(vec3<f32>(q.xy / rr * 0.35, q.z * 0.12) + so.yxz));
    }
    let core = ss(0.15, 0.6, nov0);
    let milk = (1.0 - exp(-d * (0.35 + 2.4 * aer_b))) * mix(0.3 + 0.5 * aer_b, 1.0, core) * (1.0 - 0.6 * i.ball);
    let wrap = clamp(dot(n0, ws::sun_dir()) * 0.55 + 0.45, 0.0, 1.0);
    let into = pow(clamp(dot(ws::sun_dir(), -vd), 0.0, 1.0), 4.0);
    let wl = fx::emit(l.foam_color * 0.85 * (ws::sun_color() * (0.15 + 0.85 * wrap + 0.6 * into) + ws::sky_up() * 1.3));
    col = mix(col, wl, milk * 0.95);

    // aeration on the skin: foam lace drawn out along the flow
    let fp = ws::foam_pattern(vec2<f32>((i.local.x + 0.6 * i.local.y) / rr * 1.1 + seed * 5.0, i.local.z * 2.0), vec2<f32>(0.0));
    let f = ws::foam_surface(col, i.world, n, vd, mix(aer_b * aer_b * 0.55 + 0.45 * tear, 1.4 * aer_b, colm), fp.x, fp.y, scene::view_z(i.world), l);
    return vec4<f32>(f.rgb * cov, cov);
}
