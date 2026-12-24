// Judgment's sheath (spliced into the engine's volume march): dust in the light that gets
// through the cloud gaps, a fan of god-ray blades diverging from the hole, after Ultra Elements'
// SHEATH_GLSL. param(1).z: dust boil at the floor 0..1.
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
    var out = VolumeSample(1e-6 * b2.x, vec3<f32>(0.0), vec3<f32>(0.0));
    let R = b2.x * HALO;
    let L = b2.y;
    let s = dot(pw - src, dir);
    let k = clamp(s / L, 0.0, 1.0);
    let Rz = R * (0.42 + 0.58 * k);
    let q = pl.xz * S / Rz;
    let r = length(q);
    if (r >= 1.0) {
        return out;
    }
    let along = ss(0.0, 0.05, k) * ss(b.w, b.w - 1.0, s) * ss(L + 0.5, L, s);
    if (along <= 0.0) {
        return out;
    }
    let n = noise3v(vec3<f32>(q * 0.34 + seed, time() * 0.03));
    var blades = ss(0.32, 0.72, n.r * 0.7 + n.g * 0.3);
    blades = mix(1.0, 0.03 + 1.7 * blades * blades, b.y);
    let dp = pw * 0.2 + vec3<f32>(0.13 * sin(pw.y * 0.4 + time() * 0.5), time() * 0.2, 0.0) + seed;
    var dust = noise3(dp);
    dust = 0.12 + 2.5 * dust * dust + b2.z * 1.8 * exp(-(L - s) * 0.5) * ss(0.25, 0.7, dust);
    let body = ss(1.0, 0.62, r) * (0.3 + 0.7 * exp(-r * r * 2.6));
    let mu = dot(dir, normalize(view.world_position - pw));
    let g = b.z;
    let g2 = g * g;
    let phase = pow((1.0 + g2) / max(1.0 + g2 - 2.0 * g * mu, 1e-3), 1.5) / (1.0 + 3.0 * mu * mu * mu * mu);
    out.emission = mix(param(5u).rgb, param(4u).rgb, exp(-r * r * 5.0) * 0.55) * (body * blades * dust * along * phase * b.x);
    return out;
}
