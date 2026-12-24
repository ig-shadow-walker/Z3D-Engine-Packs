// Water's droplets and ligaments torn off a stream and thrown from where it lands, after Ultra
// Elements' water.js beads: stateless (each one a function of the stream and its number), ballistic
// with drag, drawn as little lenses (the world behind them upside down, the sun glinting).
//
// The mesh holds one quad per bead: position (corner x, corner y, bead number). params: 0..3 the
// stream (A, B, C, D as water_stream.wesl), 4 (keep min, keep max of the stream's speed, radial max
// m/s, size max m), 5 (fan axis xyz, fan fraction), 6 (fan speed max m/s, target plane on, beads
// drawn, -).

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

fn stream_at(st: Stream, tau: f32, clock: f32) -> vec3<f32> {
    let te = max(clock - tau, 0.0);
    let amp = st.c.w * (0.004 + 0.03 * exp(-te / 0.25));
    let sway = st.s * amp * sin(te * 9.0 + st.a.w * 6.28) + st.u * 0.5 * amp * cos(te * 6.3 + st.a.w * 6.28);
    return st.a.xyz + (st.b.xyz + sway * st.sp) * tau - vec3<f32>(0.0, G * 0.5 * tau * tau, 0.0);
}

fn stream_r(st: Stream, tau: f32) -> f32 {
    let k = st.sp / max(length(stream_vel(st, tau)), 0.1 * st.sp);
    return st.b.w * sqrt(k);
}

struct VertexIn {
    @location(0) position: vec3<f32>,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec3<f32>,
    @location(2) @interpolate(flat) ax: vec2<f32>,
    @location(3) @interpolate(flat) stretch: f32,
    @location(4) @interpolate(flat) alpha: f32,
    @location(5) @interpolate(flat) rad: f32,
}

fn hidden() -> VertexOut {
    var o: VertexOut;
    o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.alpha = 0.0;
    return o;
}

fn place(corner: vec2<f32>, p: vec3<f32>, vel: vec3<f32>, size: f32, amt: f32, lig: f32) -> VertexOut {
    var o: VertexOut;
    let cv = (view.view_from_world * vec4<f32>(p, 1.0)).xyz;
    let view_z = -cv.z;
    if (view_z < 0.3) {
        return hidden();
    }
    let px = 2.0 * view_z / (view.clip_from_view[1][1] * view.viewport.w);
    let w = max(size, 0.8 * px);
    let aa = size / w;
    // a fast shutter (1/400 s): beads, not matchsticks
    let vv = (view.view_from_world * vec4<f32>(vel * 0.0025, 0.0)).xyz;
    let lv = length(vv.xy);
    let len = min(lv + lig, 16.0 * w);
    var ax = vec2<f32>(1.0, 0.0);
    if (lv > 1e-6) {
        ax = vv.xy / lv;
    }
    let q = ax * corner.x * (w + 0.5 * len) + vec2<f32>(-ax.y, ax.x) * corner.y * w;
    o.clip = view.clip_from_view * vec4<f32>(cv + vec3<f32>(q, 0.0), 1.0);
    o.uv = corner;
    o.world = p;
    o.ax = ax;
    o.stretch = len / (len + 2.0 * w);
    o.rad = w / px;
    let near = clamp((view_z - 0.3) / 0.5, 0.0, 1.0);
    o.alpha = amt * mix(0.3, 1.0, aa) * near * near * (3.0 - 2.0 * near);
    return o;
}

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

@vertex
fn vertex(vin: VertexIn) -> VertexOut {
    let st = stream();
    let k = vin.position.z;
    let kk = fx::fx.params[4];
    let fan_v = fx::fx.params[5];
    let bg = fx::fx.params[6];
    if (st.b.w <= 0.0 || k >= bg.z) {
        return hidden();
    }
    let h = fx::hash41(k * 1.37 + 0.11);
    let fan = h.w < fan_v.w;
    let life = select(mix(0.25, 0.9, h.y), mix(0.3, 1.1, h.y), fan);
    let cyc = st.c.z / life + h.x;
    let age = fract(cyc) * life;
    let born = st.c.z - age;
    let r = fx::hash41(k * 0.73 + floor(cyc) * 3.17);
    let stopped = st.c.z - st.c.x;
    let t_end = st.d.z;
    let tb = select(t_end * mix(0.12, 1.0, pow(r.x, 0.55)), t_end, fan);
    let te = born - tb;
    if (te < 0.0 || te > stopped || st.c.y < tb) {
        return hidden();
    }
    var p0: vec3<f32>;
    var v0: vec3<f32>;
    var kd: f32;
    let rnd = fx::random_on_sphere(r.yz);
    var lig_k = 9.0;
    var lig_t = 0.07;
    if (fan && bg.y > 0.5) {
        // the splash crown: the jet spreads into a sheet round the hit, thrown back towards the
        // nozzle as a cone; its rim tears into fingers that neck into droplets
        p0 = stream_at(st, t_end, born);
        let pulse = floor(born * 12.0);
        let nn = normalize(fan_v.xyz);
        var other = vec3<f32>(0.0, 1.0, 0.0);
        if (abs(nn.y) > 0.9) {
            other = vec3<f32>(1.0, 0.0, 0.0);
        }
        let e1 = normalize(cross(nn, other));
        let e2 = cross(nn, e1);
        let fi = floor(r.y * 13.0);
        let fh = fx::hash41(fi * 7.31 + pulse * 1.93 + st.a.w * 17.0);
        let sheet = r.z < 0.3;
        let az = select((fi + 0.5 + (r.z - 0.65) * 0.18) / 13.0 * 6.2831853 + (fh.x - 0.5) * 0.3 + st.a.w * 6.28, r.y * 6.2831853, sheet);
        let el = mix(0.12, 0.85, fh.y) + (r.x - 0.5) * 0.12;
        let dir_c = (e1 * cos(az) + e2 * sin(az)) * cos(el) + nn * sin(el);
        p0 += dir_c * 0.06;
        let reach = select(mix(0.3, 1.0, sqrt(r.w)) * mix(0.55, 1.0, fh.z), mix(0.12, 0.35, r.w), sheet);
        v0 = (dir_c + rnd * 0.06) * reach * bg.x;
        kd = select(1.0, 2.5, sheet);
        lig_k = select(22.0, 5.0, sheet);
        lig_t = select(0.14, 0.05, sheet);
    } else if (fan) {
        p0 = stream_at(st, t_end, born);
        v0 = normalize(fan_v.xyz + rnd * 0.95) * mix(0.15, 1.0, r.w * r.w) * bg.x;
        kd = 1.0;
    } else {
        let tt = normalize(stream_vel(st, tb) + vec3<f32>(0.0, 1e-3, 0.0));
        let side = normalize(rnd - tt * dot(rnd, tt) + vec3<f32>(1e-3, 0.0, 0.0));
        p0 = stream_at(st, tb, born) + side * stream_r(st, tb) * 0.9;
        v0 = stream_vel(st, tb) * mix(kk.x, kk.y, r.w) + side * kk.z * mix(0.15, 1.0, r.x);
        kd = 0.9 + 2.2 * r.w;
    }
    let e = exp(-kd * age);
    let ex = (1.0 - e) / kd;
    var p = p0 + v0 * ex;
    p.y -= (G / kd) * (age - ex);
    if (p.y < 0.0) {
        return hidden();
    }
    if (bg.y > 0.5) {
        // nothing flies on through what the stream is hitting
        let end = stream_at(st, t_end, st.c.z);
        let te_ = normalize(stream_vel(st, t_end));
        if (dot(p - end, te_) > 0.2) {
            return hidden();
        }
    }
    let vel = v0 * e - vec3<f32>(0.0, G * ex, 0.0);
    let size = mix(0.0022, kk.w, pow(h.z, 3.0));
    let lig = size * lig_k * exp(-age / lig_t);
    return place(vin.position.xy, p, vel, size, ss(0.0, 0.015, age) * (1.0 - ss(0.85, 1.0, age / life)), lig);
}

@fragment
fn fragment(i: VertexOut) -> @location(0) vec4<f32> {
    if (i.alpha <= 0.002) {
        discard;
    }
    // the capsule's cross section: x beyond the stretched body are the round ends
    let qx = sign(i.uv.x) * max(abs(i.uv.x) - i.stretch, 0.0) / max(1.0 - i.stretch, 1e-3);
    let r2 = qx * qx + i.uv.y * i.uv.y;
    if (r2 >= 1.0) {
        discard;
    }
    let nv = vec3<f32>(i.ax * qx + vec2<f32>(-i.ax.y, i.ax.x) * i.uv.y, sqrt(1.0 - r2));
    let n = normalize((view.world_from_view * vec4<f32>(nv, 0.0)).xyz);
    let v = normalize(fx::camera_position() - i.world);
    let f = scene::fresnel(nv.z, 0.02);
    let refl = fx::emit(ws::env(reflect(-v, n), 0.08));
    let rd = refract(-v, n, 1.0 / 1.33);
    let n2 = normalize(n - 2.0 * rd * dot(rd, n));
    var od = refract(rd, -n2, 1.33);
    if (dot(od, od) < 1e-4) {
        od = reflect(rd, -n2);
    }
    // what is behind it, upside down (in texture space y runs down)
    let uv = (i.clip.xy - vec2<f32>(nv.x, -nv.y) * i.rad * 5.0 - view.viewport.xy) / view.viewport.zw;
    let through = mix(scene::scene_color(clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999))), fx::emit(ws::env(od, 0.14)), 0.2);
    let hv = normalize(ws::sun_dir() + v);
    let glint = pow(max(dot(n, hv), 0.0), 700.0) * 26.0 * step(0.0, ws::sun_dir().y);
    // a drop scatters the sun strongly forward and the sky all round: spray reads as bright points
    let ph = fx::hg_phase(dot(ws::sun_dir(), -v), 0.75);
    let lit = fx::emit(ws::sun_color() * (0.1 + 1.4 * ph) + fx::fx.ambient.rgb * ws::SKY_K * 0.35 + ws::sun_color() * glint);
    let a = i.alpha * (1.0 - ss(0.75, 1.0, r2));
    return vec4<f32>((mix(through, refl, f) * 0.8 + lit) * a, a);
}
