// Lightning bolts, evaluated per vertex from a handful of numbers per bolt (after Reed & Wyvill
// 1994): P(t) = mix(A,B,t) + (U n1(t) + V n2(t)) L jag sum_k rough^k noise(t f 2^k + seed_k)
// sqrt(sin(pi t)), with piecewise-linear lattice noise (each octave is one level of midpoint
// displacement). One bolt: a main channel (256 segments), 8 branches (32) and 12 sub-branches
// (12). The core draws the hot filament; the glow, the wide halo around it.
//
// Ported from Ultra Elements' Bolts.js (MIT, see the pack's LICENSE-ultra-elements). The hashes
// are integer PCG, so the CPU's copy of the main channel (bolts.rs) matches bit for bit.

import bevy_pbr::render::mesh_view_bindings::view;

const PI: f32 = 3.14159265359;

struct Bolt {
    // xyz: start; w: seed.
    a: vec4<f32>,
    // xyz: end; w: branch seed.
    b: vec4<f32>,
    // branches, sub-branches, jag, core width (m).
    shape: vec4<f32>,
    // core rgb * intensity; w: reveal.
    core: vec4<f32>,
    // glow rgb * intensity; w: glow width multiplier.
    glow: vec4<f32>,
    // snap to the floor, octave gain, extra octave, variation along the strand.
    misc: vec4<f32>,
    // return-stroke reach, dart head, branch level, residual.
    fx: vec4<f32>,
    // x: 0 core, 1 glow; y: the floor's height; z: effects' brightness (nits per unit).
    mode: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> bolt: Bolt;

struct Vertex {
    // t along the strand, side (-1..1), strand number.
    @location(0) position: vec3<f32>,
}

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec3<f32>,
    @location(2) edge: vec3<f32>,
    @location(3) s: f32,
}

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn urand(v: u32) -> f32 {
    return f32(pcg(v)) * (1.0 / 4294967296.0);
}

// Piecewise-linear value noise on the integer lattice, -1..1.
fn lnoise(x: f32, salt: u32) -> f32 {
    let i = floor(x);
    let k = u32(i32(i)) + salt;
    return mix(urand(k), urand(k + 1u), x - i) * 2.0 - 1.0;
}

fn perp(t: vec3<f32>) -> vec3<f32> {
    var up = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(t.y) >= 0.99) {
        up = vec3<f32>(1.0, 0.0, 0.0);
    }
    return normalize(cross(t, up));
}

// free_end 1: the envelope pins only the start, so branch tips wander.
fn bolt_path(A: vec3<f32>, B: vec3<f32>, t: f32, seed: u32, jag: f32, freq: f32, octaves: i32, free_end: f32, gain: f32) -> vec3<f32> {
    let d = B - A;
    let L = length(d);
    let T = d / max(L, 1e-6);
    let Ub = perp(T);
    let Vb = cross(T, Ub);
    var n1 = 0.0;
    var n2 = 0.0;
    var amp = 1.0;
    var f = freq;
    for (var k = 0; k < 8; k++) {
        if (k >= octaves) {
            break;
        }
        let s = pcg(seed + u32(k) * 0x9E3779B9u);
        n1 += amp * lnoise(t * f, s);
        n2 += amp * lnoise(t * f, s ^ 0x5bd1e995u);
        amp *= gain;
        f *= 2.0;
    }
    let env = sqrt(max(sin(PI * t * (1.0 - 0.5 * free_end)), 0.0));
    return mix(A, B, t) + (Ub * n1 + Vb * n2) * (L * jag * env);
}

// 25-50 degrees off the parent tangent, random azimuth.
fn deviate(T: vec3<f32>, h: u32) -> vec3<f32> {
    let th = radians(mix(25.0, 50.0, urand(h + 1u)));
    let ph = 2.0 * PI * urand(h + 2u);
    let Ub = perp(T);
    let Vb = cross(T, Ub);
    return cos(th) * T + sin(th) * (cos(ph) * Ub + sin(ph) * Vb);
}

// Width that never drops below 1.5 pixels (keeping its energy when clamped).
fn wire_half_width(width: f32, view_z: f32, px_per_m: f32, aa: ptr<function, f32>) -> f32 {
    let px = width * px_per_m / max(view_z, 1e-3);
    let clamped = max(px, 1.5);
    *aa = px / clamped;
    return 0.5 * width * clamped / max(px, 1e-6);
}

fn strip_side(p: vec3<f32>, t: vec3<f32>) -> vec3<f32> {
    let camera = view.world_from_view[3].xyz;
    let s = cross(t, p - camera);
    let l = length(s);
    if (l > 1e-7) {
        return s / l;
    }
    return vec3<f32>(1.0, 0.0, 0.0);
}

fn hidden() -> VertexOutput {
    var out: VertexOutput;
    out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    out.uv = vec2<f32>(0.0);
    out.color = vec3<f32>(0.0);
    out.edge = vec3<f32>(0.0);
    out.s = 0.0;
    return out;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let glow = bolt.mode.x > 0.5;
    let t = v.position.x;
    let strand = i32(v.position.z);
    let nb = i32(bolt.shape.x);
    let ns = i32(bolt.shape.y);
    let A = bolt.a.xyz;
    let B = bolt.b.xyz;
    let seed = pcg(u32(bolt.a.w));
    let bseed = u32(bolt.b.w);
    let L = length(B - A);
    let jag = bolt.shape.z;
    let reveal = bolt.core.w;
    let gain = bolt.misc.y;
    let vary = bolt.misc.w;
    let stroke = bolt.fx.x;
    let dart = bolt.fx.y;
    let res = bolt.fx.w;

    // The strand's frame: the main channel, a branch off it, or a sub-branch off a branch.
    var sA = A;
    var sB = B;
    var sSeed = seed;
    var freq = 2.0;
    var free_end = 0.0;
    var vis = reveal;
    var wMul = 1.0;
    var iMul = 1.0;
    var sJag = jag;
    var len = L;
    var tm = t;
    var oct = 7 + i32(bolt.misc.z);
    if (strand > 0) {
        let sub = strand > 8;
        var bi = strand - 1;
        if (sub) {
            bi = (strand - 9) % max(nb, 1);
        }
        if ((sub && (strand - 9 >= ns || nb == 0)) || (!sub && bi >= nb)) {
            return hidden();
        }
        let bh = pcg(bseed + u32(bi) * 0x632BE5ABu);
        let tb = mix(0.05, 0.75, urand(bh));
        tm = tb;
        sA = bolt_path(A, B, tb, seed, jag, freq, oct, 0.0, gain);
        // The smoothed parent tangent (the per-segment one is as jagged as the bolt).
        let Tm = normalize(bolt_path(A, B, tb + 0.05, seed, jag, freq, oct, 0.0, gain) - sA);
        len = mix(0.15, 0.4, urand(bh + 3u)) * L;
        sB = sA + deviate(Tm, bh) * len;
        sSeed = pcg(bh + 4u);
        freq = 2.0;
        oct = 5;
        free_end = 1.0;
        sJag = jag * 1.3;
        // The leader runs on along the branch at the same speed.
        vis = (reveal - tb) * L / len;
        wMul = 0.55;
        iMul = 0.45;
        if (sub) {
            let sh = pcg(bseed + u32(strand) * 0x2C1B3C6Du);
            let ts = mix(0.1, 0.7, urand(sh));
            let q0 = bolt_path(sA, sB, ts, sSeed, sJag, freq, oct, 1.0, gain);
            let Tq = normalize(bolt_path(sA, sB, ts + 0.1, sSeed, sJag, freq, oct, 1.0, gain) - q0);
            let len2 = mix(0.3, 0.6, urand(sh + 3u)) * len;
            vis = (vis - ts) * len / len2;
            sA = q0;
            sB = q0 + deviate(Tq, sh) * len2;
            len = len2;
            sSeed = pcg(sh + 4u);
            freq = 1.5;
            oct = 3;
            wMul = 0.35;
            iMul = 0.25;
        }
        // Branches thin and dim towards their tips, and carry far less current.
        wMul *= (1.0 - 0.6 * t) * (0.6 + 0.4 * bolt.fx.z);
        iMul *= (1.0 - 0.7 * t) * bolt.fx.z * (1.0 - res) * (1.0 - res);
    }
    if (vis <= 0.0) {
        return hidden();
    }

    var soft = 0.25;
    if (glow) {
        soft = 1.5;
    }
    // Return stroke: lit from the ground end, its front hottest; a dim leader above it.
    if (stroke < 1.0) {
        let below = (tm - (1.0 - stroke)) * L;
        iMul *= mix(0.1, 1.0 + 3.0 * exp(-max(below, 0.0) / 1.5), smoothstep(-soft, 0.0, below));
    }
    // Dart leader: a bright head running down the old channel.
    if (dart >= 0.0) {
        let behind = (dart - tm) * L;
        iMul *= mix(0.12, 1.0 + 7.0 * exp(-max(behind, 0.0) / 2.0), smoothstep(-soft, 0.0, behind));
    }
    // Never uniform: brightness knots, a wandering width, swelling towards the ground.
    var wVar = 1.0;
    let x = t * len;
    if (vary > 0.0) {
        let hv = sSeed ^ 0x3C6EF372u;
        let n2 = lnoise(x * 1.9, hv + 97u);
        iMul *= exp(vary * (0.75 * lnoise(x * 0.45, hv) + 0.45 * n2 + 0.25 * lnoise(x * 5.3, hv + 311u)));
        wVar = 1.0 + vary * (0.4 * lnoise(x * 0.8, hv + 191u) + 0.2 * n2);
        if (strand == 0) {
            wVar *= 1.0 + vary * 0.7 * t * t;
            iMul *= 1.0 + vary * 0.6 * t * t;
        }
    }
    // The cooling channel widens and breaks into beads.
    if (res > 0.0) {
        let bead = 0.5 + 0.35 * lnoise(x * 1.3, sSeed + 733u) + 0.15 * lnoise(x * 4.1, sSeed + 1009u);
        iMul *= smoothstep(res * 1.15 - 0.3, res * 1.15 + 0.05, bead);
        wVar *= 1.0 + 1.2 * res;
    }
    var hs = 4.0;
    if (strand > 0 && strand <= 8) {
        hs = 2.0;
    } else if (strand > 8) {
        hs = 1.0;
    }
    if (glow) {
        // The wide glow follows the big kinks only.
        oct = max(oct - 2, 2);
        hs *= 2.0;
    }
    var segs = 256.0;
    if (strand > 0 && strand <= 8) {
        segs = 32.0;
    } else if (strand > 8) {
        segs = 12.0;
    }
    // Stepped leader: vertices past the tip fold onto it.
    let tt = min(t, vis);
    let h = hs / segs;
    var p = bolt_path(sA, sB, tt, sSeed, sJag, freq, oct, free_end, gain);
    var pP = bolt_path(sA, sB, max(tt - h, 0.0), sSeed, sJag, freq, oct, free_end, gain);
    var pN = bolt_path(sA, sB, min(tt + h, 1.0), sSeed, sJag, freq, oct, free_end, gain);
    if (bolt.misc.x > 0.5) {
        // Crawl arcs hug the floor.
        let floor = bolt.mode.y + 0.03;
        p.y = floor;
        pP.y = floor;
        pN.y = floor;
    }
    // The growing leader's tip burns brighter over its last 30 cm.
    if (vis < 1.0) {
        iMul *= 1.0 + 3.0 * exp(-(vis - tt) * len / 0.3);
    }
    let Ts = pN - pP;
    let camera = view.world_from_view[3].xyz;
    let eye = p - camera;
    var mu = dot(Ts, eye);
    mu *= mu / max(dot(Ts, Ts) * dot(eye, eye), 1e-6);
    // Looking down a stretch of channel integrates more of it.
    iMul *= 1.0 + vary * 2.0 * mu * mu;

    let view_z = -(view.view_from_world * vec4<f32>(p, 1.0)).z;
    let side = strip_side(p, Ts);
    var aa = 1.0;
    var out: VertexOutput;
    out.s = x;
    out.uv = vec2<f32>(t, v.position.y);
    out.edge = vec3<f32>(0.0);
    var hw = 0.0;
    if (glow) {
        let px_per_m = 0.5 * (view.viewport.w * 0.5) * view.clip_from_view[1][1];
        hw = wire_half_width(bolt.shape.w * wMul * wVar * bolt.glow.w, view_z, px_per_m, &aa);
        // A wide ribbon seen end-on is a fan: narrowed there, and never wider than the view.
        hw = min(hw * smoothstep(0.0, 0.25, 1.0 - mu), 0.07 * view_z);
        // No flat end caps: it fades out over about its own width.
        out.color = bolt.glow.rgb * iMul * aa * smoothstep(0.0, min(1.5 * hw, 0.3 * len), min(t, min(vis, 1.0) - t) * len);
    } else {
        let px_per_m = 0.5 * view.viewport.w * view.clip_from_view[1][1];
        hw = min(wire_half_width(bolt.shape.w * wMul * wVar, view_z, px_per_m, &aa), 0.012 * view_z);
        out.color = bolt.core.rgb * iMul * aa;
        out.edge = bolt.glow.rgb * iMul * aa;
    }
    out.clip = view.clip_from_world * vec4<f32>(p + side * v.position.y * hw, 1.0);
    return out;
}

// A hot filament twisting inside a softer body inside a saturated sheath.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let y = in.uv.y;
    let r2 = y * y;
    let env = 1.0 - r2;
    if (bolt.mode.x > 0.5) {
        // A tight halo hugging the core plus the wide glow; both reach 0 at the edge.
        let g = 0.55 * (exp(-r2 * 3.0) - 0.0498) + 0.45 * exp(-r2 * 18.0);
        return vec4<f32>(in.color * max(g, 0.0) * bolt.mode.z * view.exposure, 0.0);
    }
    let o = y - 0.3 * sin(in.s * 9.0 + 2.1 * sin(in.s * 3.7));
    let body = exp(-r2 * 5.0);
    let rgb = (in.color * (0.62 * exp(-o * o * 26.0) + 0.38 * body) + in.edge * 2.0 * (1.0 - body)) * env * env;
    return vec4<f32>(rgb * bolt.mode.z * view.exposure, 0.0);
}
