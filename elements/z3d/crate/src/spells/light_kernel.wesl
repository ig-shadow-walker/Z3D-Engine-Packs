// Judgment's kernel (spliced into the engine's volume march): braided plasma lanes racing down
// the shaft, after Ultra Elements' KERNEL_GLSL. The same numbers as light_beam.wesl.
const HALO: f32 = 1.6;

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn volume_sample(pw: vec3<f32>, pl: vec3<f32>) -> VolumeSample {
    let b = param(0u);
    let b2 = param(1u);
    let src = param(2u).xyz;
    let seed = param(2u).w;
    let dir = param(3u).xyz;
    let S = param(3u).w;
    let R = b2.x;
    let L = b2.y;
    var out = VolumeSample(1e-6 * R, vec3<f32>(0.0), vec3<f32>(0.0));
    let r = length(pl.xz) * S / R;
    if (r >= HALO) {
        return out;
    }
    let s = dot(pw - src, dir);
    let along = ss(0.0, 1.5, s) * ss(b.w, b.w - 0.8, s) * ss(L + 0.6 * R, L, s);
    if (along <= 0.0) {
        return out;
    }
    let a = s * 0.2 + time() * 1.1;
    let ca = cos(a);
    let sa = sin(a);
    let qq = pl.xz * S;
    let q = vec2<f32>(ca * qq.x - sa * qq.y, sa * qq.x + ca * qq.y);
    let n = noise3v(vec3<f32>(q * 0.42, s * 0.022 - time() * 0.7) + seed);
    var lane = 1.0 - abs(2.0 * n.r - 1.0);
    lane = lane * lane * lane;
    let knot = noise3(vec3<f32>(q * 0.16, s * 0.05 - time() * 2.1) + seed * 1.7);
    let lanes = mix(1.0, 0.16 + 3.4 * lane * (0.35 + 1.6 * knot), b.y);
    let env = exp(-r * r * 2.0) * ss(HALO, 0.75, r);
    let hot = exp(-r * r * 7.0);
    let mu = dot(dir, normalize(view.world_position - pw));
    let g = b.z;
    let g2 = g * g;
    let phase = pow((1.0 + g2) / max(1.0 + g2 - 2.0 * g * mu, 1e-3), 1.5) / (1.0 + 5.0 * mu * mu * mu * mu);
    let dc = pw - src - dir * L;
    let flare = b2.w * exp(-dot(dc, dc) / (R * R * 0.5)) * step(s, b.w + 0.01);
    let e = (env * (0.2 + 0.8 * lanes) + hot * lanes * 0.9) * along * phase + flare;
    out.emission = mix(param(5u).rgb, param(4u).rgb, clamp(hot * lanes * 0.75 + flare * 0.4 + 0.15, 0.0, 1.0)) * (e * b.x);
    return out;
}
