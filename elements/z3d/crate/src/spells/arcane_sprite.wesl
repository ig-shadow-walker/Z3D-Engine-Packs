// Arcane's sprites (after Ultra Elements' arcane.js SPRITE_VERT/FRAG): the missiles' plasma knots,
// motion-streaked along their screen velocity, and the impact bursts (white flash, a shock ring
// split per channel, spark rays). Added light, one quad per sprite.
//
// Per vertex: position.xy the quad corner (-1..1); a = centre, size m (0 = dead); b = rgb times
// intensity, type ([0, 1) missile (seed), [1, 2] pop (1 + age 0..1)); v = world velocity, seed.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{emit, time, hash11};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
    @location(4) v: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // sprite units: head at the origin, +x along the screen velocity
    @location(0) q: vec2<f32>,
    // streak length (sprite units, trailing to -x)
    @location(1) l: f32,
    @location(2) col: vec3<f32>,
    // type, seed
    @location(3) t: vec2<f32>,
}

fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

@vertex
fn vertex(vin: Vertex) -> Out {
    var o: Out;
    o.q = vec2<f32>(0.0);
    o.col = vec3<f32>(0.0);
    o.t = vec2<f32>(0.0);
    o.l = 0.0;
    if (vin.a.w <= 0.0) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }
    var vp = view.view_from_world * vec4<f32>(vin.a.xyz, 1.0);
    let view_z = max(-vp.z, 0.05);
    let px_w = 2.0 * view_z / (view.clip_from_view[1][1] * view.viewport.w);
    let s = max(vin.a.w, 4.0 * px_w);
    let aa = vin.a.w / s;
    let vel = (view.view_from_world * vec4<f32>(vin.v.xyz, 0.0)).xy;
    let sp = length(vel);
    var dir = vec2<f32>(1.0, 0.0);
    if (sp > 1e-3) {
        dir = vel / sp;
    }
    var l = 0.0;
    if (vin.b.w < 1.0) {
        l = min(sp * 0.016 / s, 2.0);
    } else {
        dir = vec2<f32>(cos(vin.v.w), sin(vin.v.w));
    }
    var x = 1.0;
    if (vin.position.x < 0.0) {
        x = -1.0 - l;
    }
    let off = (dir * x + vec2<f32>(-dir.y, dir.x) * vin.position.y) * s;
    vp = vec4<f32>(vp.xy + off, vp.z, vp.w);
    o.clip = view.clip_from_view * vp;
    o.q = vec2<f32>(x, vin.position.y);
    o.l = l;
    // a streak spreads the same energy over a longer quad (motion-blur conservation)
    o.col = vin.b.rgb * aa * aa * sstep(0.15, 0.6, view_z) / (1.0 + 0.6 * l);
    o.t = vec2<f32>(vin.b.w, vin.v.w);
    return o;
}

// smooth periodic value noise
fn pnoise(x: f32, period: f32) -> f32 {
    let i = floor(x);
    var f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(hash11((i - period * floor(i / period)) + 0.37), hash11(((i + 1.0) - period * floor((i + 1.0) / period)) + 0.37), f);
}

@fragment
fn fragment(i: Out) -> @location(0) vec4<f32> {
    let peak = max(i.col.r, max(i.col.g, i.col.b));
    let ang = atan2(i.q.y, i.q.x) / 6.2832 + 0.5;
    let tm = time();
    var col: vec3<f32>;
    if (i.t.x < 1.0) {
        // plasma knot: capsule from the head back along the streak
        let tf = clamp(-i.q.x / max(i.l, 1e-3), 0.0, 1.0);
        let p = vec2<f32>(i.q.x - clamp(i.q.x, -i.l, 0.0), i.q.y);
        let r2 = dot(p, p);
        let r = sqrt(r2);
        if (r >= 1.0) {
            discard;
        }
        let sd = i.t.y * 37.0;
        let tail = mix(1.0, 0.3, tf);
        let flick = 0.8 + 0.4 * pnoise(tm * 31.0 + sd, 4096.0);
        let core = exp(-r2 * 110.0) * tail * flick;
        let sheath = exp(-r2 * 22.0) * tail;
        // filaments crawling round the knot (two periodic octaves over the angle, counter-rotating)
        var fil = pnoise(ang * 9.0 + tm * 2.3 + sd, 9.0) * 0.6 + pnoise(ang * 17.0 - tm * 3.9 + sd * 2.0, 17.0) * 0.4;
        fil *= fil;
        fil *= fil * fil;
        let tend = fil * exp(-r * 6.0) * sstep(0.03, 0.14, r) * mix(1.0, 0.4, tf);
        // halo: inverse-square scatter round the knot, red reaching further than blue (dispersion)
        let halo = (0.012 / (r2 * vec3<f32>(0.8, 1.0, 1.3) + 0.012) - 0.012) * 0.45 * mix(1.0, 0.4, tf);
        var edge = 1.0 - r2;
        edge *= edge;
        col = (vec3<f32>(peak) * (core * 2.6 + sheath * 0.25) + i.col * (core * 0.6 + sheath * 0.6 + tend * 2.0 + halo)) * edge;
    } else {
        // plasma burst: white flash, a shock ring split per channel, thin spark rays flying out
        let r2 = dot(i.q, i.q);
        let r = sqrt(r2);
        if (r >= 1.0) {
            discard;
        }
        let x = clamp(i.t.x - 1.0, 0.0, 1.0);
        let k = 1.0 - x;
        let y = (vec3<f32>(r) - (0.06 + 0.8 * sqrt(x)) * vec3<f32>(1.035, 1.0, 0.965)) / (0.14 + 0.22 * x);
        let ring = exp(-y * y) * k * k * sstep(0.0, 0.5, r);
        let fl = exp(-r2 * 30.0) * k * k * k;
        let slot = floor(ang * 32.0);
        let h = hash11(slot * 1.31 + i.t.y);
        let head = 0.12 + (0.5 + 0.5 * h) * 0.9 * x;
        let u = (fract(ang * 32.0) - 0.5) * 6.2832 * r / 32.0;
        let along = clamp(r - head, -0.22, 0.0);
        let ray = step(0.45, h) * exp(-u * u / 0.0001) * exp(along * 12.0) * step(r, head) * k * k;
        var edge = 1.0 - r2;
        edge *= edge;
        col = (vec3<f32>(peak) * (fl * 2.4 + ray * 1.2) + i.col * (ring * 0.45 + fl * 1.5 + ray * 0.7)) * edge;
    }
    return vec4<f32>(emit(col), 1.0);
}
