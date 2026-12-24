// Dust Devils' columns, the medium spliced into the capsule march (after Ultra Elements'
// dust-devils.js DEVIL_GLSL). Cylindrical coordinates round the snaking axis: dust in a wall round a
// clearer core, thickest low down; noise indexed by the twisted azimuth (three tiles per turn) minus
// the spin, so streaks wind up the column and turn with it while their texture climbs; a squat
// skirt with a torn edge at the foot; the top flares, tears and thins out.
//   param(0): foot x, z, height m, seed
//   param(1): lean x, z (top offset), bend x, z (mid offset)
//   param(2): foot radius, top radius, spin rad, density
//   param(3): sand albedo (rgb)

fn devil_ss(e0: f32, e1: f32, x: f32) -> f32 {
    let k = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return k * k * (3.0 - 2.0 * k);
}

fn volume_sample(pw: vec3<f32>, pl: vec3<f32>) -> VolumeSample {
    var out = VolumeSample(0.0, vec3<f32>(0.0), vec3<f32>(0.0));
    let dev = param(0);
    let dev2 = param(1);
    let dev3 = param(2);
    let hh = dev.z;
    let t = pw.y / hh;
    if (t < 0.0 || t > 1.2) {
        return out;
    }
    let tc = min(t, 1.0);
    let s = dev3.y;
    let q = pw.xz - (dev.xy + dev2.xy * tc * tc + dev2.zw * sin(PI * tc));
    let r = length(q);
    let rad = mix(dev3.x, s, pow(tc, 1.35));
    let rk = 1.5 * s;
    let hk = 0.4 * s + 0.12;
    if (r > max(1.9 * rad, 1.5 * rk)) {
        return out;
    }
    let tw = atan2(q.y, q.x) + dev3.z + pw.y * 1.3 / max(s, 0.3);
    let np = vec3<f32>(r * 0.6 / s + dev.w, tw * (3.0 / 6.2831853), pw.y * 0.2 / s - time() * 0.45);
    let n1 = noise3(np);
    let n2 = noise3(np * vec3<f32>(2.3, 2.0, 2.6) + vec3<f32>(0.21, 0.0, 0.43));
    let detail = 1.0 - devil_ss(0.15, 0.5, vol_dt / s);
    let n = n1 * 0.65 + (0.35 * n2 - 0.175) * detail + 0.0875 * (1.0 - detail);
    let streak = devil_ss(0.38, 0.7, n);
    let e = (r - 0.72 * rad) / (0.32 * rad);
    let wall = exp(-e * e) + 0.15 * exp(-r * r / (0.15 * rad * rad));
    let top = 1.0 - devil_ss(0.65, 1.1, t + (n1 - 0.5) * 0.4);
    let skirt = exp(-pw.y / hk) * (1.0 - devil_ss(0.35 * rk, rk, r + (n1 - 0.5) * 0.8 * rk));
    out.sigma = dev3.w * ((wall * (1.25 - 0.7 * tc) * top) * mix(0.1, 1.0, streak) + 0.9 * skirt * (0.4 + n2)) / s;
    out.albedo = param(3).rgb * (0.8 + 0.35 * n2);
    return out;
}
