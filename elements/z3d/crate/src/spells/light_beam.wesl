// Light's beam medium (spliced into the engine's volume march): pure emission, after Ultra
// Elements' BEAM_GLSL. Radiant Lance's sheath. The shape's +y is the way the light travels.
// param(0): radiance per metre, god-ray contrast, HG g, head (m from the source)
// param(1): radius m, length m (source -> contact), source fade (fraction), contact flare
// param(2): source xyz, seed; param(3): direction xyz, the proxy's radius (m)
// param(4): core colour; param(5): glow colour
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
    let a = time() * 0.13;
    let qq = pl.xz * S;
    let q = vec2<f32>(cos(a) * qq.x - sin(a) * qq.y, sin(a) * qq.x + cos(a) * qq.y);
    let n = noise3v(vec3<f32>(q * 0.42, s * 0.006 - time() * 0.045) + seed);
    var rays = clamp((n.r * 0.6 + n.b * 0.4) * 2.0 - 0.55, 0.0, 1.0);
    rays = mix(1.0, 0.18 + 1.7 * rays * rays, b.y);
    let body = (0.55 + 0.45 * exp(-r * r * 3.0)) * ss(1.0, 0.55, r) + 0.2 * exp(-max(r - 0.6, 0.0) * 3.0) * ss(HALO, HALO - 0.3, r);
    let core = exp(-r * r * 30.0);
    let along = ss(0.0, b2.z, s / L) * ss(b.w, b.w - 0.8, s) * ss(L + 0.6 * R, L, s);
    let mu = dot(dir, normalize(view.world_position - pw));
    let g = b.z;
    let g2 = g * g;
    let phase = pow((1.0 + g2) / max(1.0 + g2 - 2.0 * g * mu, 1e-3), 1.5) / (1.0 + 5.0 * mu * mu * mu * mu);
    let dc = pw - src - dir * L;
    let flare = b2.w * exp(-dot(dc, dc) / (R * R * 0.3)) * step(s, b.w + 0.01);
    let e = (body * rays + core * 1.4) * along * phase + flare;
    out.emission = mix(param(5u).rgb, param(4u).rgb, clamp(core * 1.3 + flare * 0.5, 0.0, 1.0)) * (e * b.x);
    return out;
}
