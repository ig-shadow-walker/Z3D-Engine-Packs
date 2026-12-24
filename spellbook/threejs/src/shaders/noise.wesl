// The spellbook's noise (`z3d_pack_spellbook::shaders::noise`), after threejs-vfx's
// shaders/lib/noise.glsl.js: the same functions giving the same numbers, so a spell's shader
// ported line for line looks as it did. Simplex noise is Ashima Arts' (MIT), the hashes Dave
// Hoskins' (MIT).

fn mod289v3(x: vec3<f32>) -> vec3<f32> {
    return x - floor(x * (1.0 / 289.0)) * 289.0;
}
fn mod289v4(x: vec4<f32>) -> vec4<f32> {
    return x - floor(x * (1.0 / 289.0)) * 289.0;
}
fn permute289(x: vec4<f32>) -> vec4<f32> {
    return mod289v4(((x * 34.0) + 1.0) * x);
}
fn taylor_inv_sqrt4(r: vec4<f32>) -> vec4<f32> {
    return 1.79284291400159 - 0.85373472095314 * r;
}

fn hash11(q: f32) -> f32 {
    var p = fract(q * 0.1031);
    p *= p + 33.33;
    p *= p + p;
    return fract(p);
}
fn hash21(p: f32) -> vec2<f32> {
    var p3 = fract(vec3<f32>(p) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
}
fn hash31(p: f32) -> vec3<f32> {
    var p3 = fract(vec3<f32>(p) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yxz + 33.33);
    return fract((p3.xxy + p3.yzz) * p3.zyx);
}
fn hash13(q: vec3<f32>) -> f32 {
    var p3 = fract(q * 0.1031);
    p3 += dot(p3, p3.zyx + 31.32);
    return fract((p3.x + p3.y) * p3.z);
}

// Simplex noise, -1..1.
fn snoise(v: vec3<f32>) -> f32 {
    let C = vec2<f32>(1.0 / 6.0, 1.0 / 3.0);
    let D = vec4<f32>(0.0, 0.5, 1.0, 2.0);
    var i = floor(v + dot(v, C.yyy));
    let x0 = v - i + dot(i, C.xxx);
    let g = step(x0.yzx, x0.xyz);
    let l = 1.0 - g;
    let i1 = min(g.xyz, l.zxy);
    let i2 = max(g.xyz, l.zxy);
    let x1 = x0 - i1 + C.xxx;
    let x2 = x0 - i2 + C.yyy;
    let x3 = x0 - D.yyy;
    i = mod289v3(i);
    let p = permute289(permute289(permute289(
        i.z + vec4<f32>(0.0, i1.z, i2.z, 1.0))
        + i.y + vec4<f32>(0.0, i1.y, i2.y, 1.0))
        + i.x + vec4<f32>(0.0, i1.x, i2.x, 1.0));
    let n_ = 0.142857142857;
    let ns = n_ * D.wyz - D.xzx;
    let j = p - 49.0 * floor(p * ns.z * ns.z);
    let x_ = floor(j * ns.z);
    let y_ = floor(j - 7.0 * x_);
    let x = x_ * ns.x + ns.yyyy;
    let y = y_ * ns.x + ns.yyyy;
    let h = 1.0 - abs(x) - abs(y);
    let b0 = vec4<f32>(x.xy, y.xy);
    let b1 = vec4<f32>(x.zw, y.zw);
    let s0 = floor(b0) * 2.0 + 1.0;
    let s1 = floor(b1) * 2.0 + 1.0;
    let sh = -step(h, vec4<f32>(0.0));
    let a0 = b0.xzyw + s0.xzyw * sh.xxyy;
    let a1 = b1.xzyw + s1.xzyw * sh.zzww;
    var p0 = vec3<f32>(a0.xy, h.x);
    var p1 = vec3<f32>(a0.zw, h.y);
    var p2 = vec3<f32>(a1.xy, h.z);
    var p3 = vec3<f32>(a1.zw, h.w);
    let norm = taylor_inv_sqrt4(vec4<f32>(dot(p0, p0), dot(p1, p1), dot(p2, p2), dot(p3, p3)));
    p0 *= norm.x;
    p1 *= norm.y;
    p2 *= norm.z;
    p3 *= norm.w;
    var m = max(0.6 - vec4<f32>(dot(x0, x0), dot(x1, x1), dot(x2, x2), dot(x3, x3)), vec4<f32>(0.0));
    m = m * m;
    return 42.0 * dot(m * m, vec4<f32>(dot(p0, x0), dot(p1, x1), dot(p2, x2), dot(p3, x3)));
}

fn snoise01(p: vec3<f32>) -> f32 {
    return snoise(p) * 0.5 + 0.5;
}

// Three octaves, about -0.9..0.9.
fn fbm3(q: vec3<f32>) -> f32 {
    var p = q;
    var v = 0.0;
    var a = 0.5;
    for (var i = 0; i < 3; i++) {
        v += a * snoise(p);
        p *= 2.02;
        a *= 0.5;
    }
    return v;
}

fn fbm4(q: vec3<f32>) -> f32 {
    var p = q;
    var v = 0.0;
    var a = 0.5;
    for (var i = 0; i < 4; i++) {
        v += a * snoise(p);
        p = p * 2.03 + vec3<f32>(17.3, 5.1, 9.7);
        a *= 0.5;
    }
    return v;
}

// Four octaves of ridges, 0..0.94. (The reference's second argument was never read.)
fn ridged(q: vec3<f32>) -> f32 {
    var p = q;
    var v = 0.0;
    var a = 0.5;
    for (var i = 0; i < 4; i++) {
        v += a * (1.0 - abs(snoise(p)));
        p *= 2.06;
        a *= 0.5;
    }
    return v;
}

// A divergence-free direction (length 1): twelve simplex samples.
fn curl_noise(p: vec3<f32>) -> vec3<f32> {
    let e = 0.12;
    let dx = vec3<f32>(e, 0.0, 0.0);
    let dy = vec3<f32>(0.0, e, 0.0);
    let dz = vec3<f32>(0.0, 0.0, e);
    let x0 = snoise(p - dx);
    let x1 = snoise(p + dx);
    let y0 = snoise(p - dy);
    let y1 = snoise(p + dy);
    let z0 = snoise(p - dz);
    let z1 = snoise(p + dz);
    let pb = p + vec3<f32>(31.416, 47.853, 12.793);
    let bx0 = snoise(pb - dx);
    let bx1 = snoise(pb + dx);
    let by0 = snoise(pb - dy);
    let by1 = snoise(pb + dy);
    let bz0 = snoise(pb - dz);
    let bz1 = snoise(pb + dz);
    let inv = 1.0 / (2.0 * e);
    let grad1 = vec3<f32>(x1 - x0, y1 - y0, z1 - z0) * inv;
    let grad2 = vec3<f32>(bx1 - bx0, by1 - by0, bz1 - bz0) * inv;
    return normalize(cross(grad1, grad2) + 1e-5);
}

// x: the distance to the nearest cell point, y: that cell's id (0..1).
fn voronoi2(p: vec2<f32>) -> vec2<f32> {
    let n = floor(p);
    let f = fract(p);
    var min_dist = 8.0;
    var id = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let g = vec2<f32>(f32(i), f32(j));
            let o = hash21(dot(n + g, vec2<f32>(7.13, 113.17)));
            let r = g + o - f;
            let d = dot(r, r);
            if (d < min_dist) {
                min_dist = d;
                id = hash11(dot(n + g, vec2<f32>(31.7, 57.1)));
            }
        }
    }
    return vec2<f32>(sqrt(min_dist), id);
}

// GLSL's mat2(c, -s, s, c): `rot2(a) * v`.
fn rot2(a: f32) -> mat2x2<f32> {
    let s = sin(a);
    let c = cos(a);
    return mat2x2<f32>(c, -s, s, c);
}
