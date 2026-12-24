// Cyclone's funnel, the medium spliced into the volume march (after Ultra Elements' wind.js
// FUNNEL_GLSL). Cylindrical coordinates about the swaying axis: a wall of dust round a thinner core,
// broken into helical sheets advected round and up the wall (noise in angle + spin, height - rise),
// thick and dark at the foot, thinning aloft, with a churning debris cloud at the foot.
//   param(0): foot x, z, height H (m), spin (turns)
//   param(1): lean x, z at the top (m), size, rise (m)
//   param(2): seed, density 1/m, sway (m), time (s)
//   param(3): debris cloud 0..1, column reveal (fraction of H), detail, rope-out 0..1
//   param(4): dust albedo (rgb)

fn funnel_sq(x: f32) -> f32 {
    return x * x;
}

fn funnel_ss(e0: f32, e1: f32, x: f32) -> f32 {
    let k = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return k * k * (3.0 - 2.0 * k);
}

fn volume_sample(pw: vec3<f32>, pl: vec3<f32>) -> VolumeSample {
    var out = VolumeSample(0.0, vec3<f32>(0.0), vec3<f32>(0.0));
    let tw0 = param(0);
    let tw1 = param(1);
    let tw2 = param(2);
    let tw3 = param(3);
    let hh = tw0.z;
    let sz = tw1.z;
    let y = pw.y;
    let hn = y / hh;
    if (y < 0.0 || hn > 1.15) {
        return out;
    }
    let tt = tw2.w;
    let seed = tw2.x;
    let rope = tw3.w;
    let hc = min(hn, 1.0);
    // the axis lags its motion (lean) and sways like a rope, more as it ropes out
    let sway = vec2<f32>(sin(hn * 4.7 - tt * 1.9 + seed * 6.0), cos(hn * 3.9 - tt * 1.6 + seed * 4.0));
    let q = pw.xz - tw0.xy - tw1.xy * (hn * hn) - sway * (tw2.z * hn * (1.0 + 2.5 * rope));
    let r = length(q);
    let wr = sz * (0.4 + 1.5 * pow(hc, 1.8)) * (1.0 - 0.6 * rope);
    let cloud_r = sz * 2.0 * tw3.x;
    let reach = max(wr * 1.5 + 0.2 * sz, cloud_r * 1.4 * (1.0 - funnel_ss(1.0 * sz, 2.2 * sz, y)));
    if (r > reach) {
        return out;
    }
    let a = atan2(q.y, q.x) * 0.15915494;
    let spin = tw0.w * (1.0 - 0.4 * hc);
    // big lumps riding round with the wall and rising; they also roughen every edge
    let n2 = noise3(vec3<f32>((a + spin) * 2.0, (y - 0.5 * tw1.w) * 0.08, r * 0.1 + seed));
    // helical sheets: across the streamlines, stretched along them
    let n1 = noise3(vec3<f32>((a + spin) * 4.0 + hn * 6.5, (y - tw1.w) * 0.07, r * 0.12 + seed * 0.7));
    let lump = n2 - 0.5;
    // column: a wall of dust round a thinner core, broken into sheets, thick at the foot
    let rr = r + lump * wr * 0.7;
    let ww = wr * (0.2 + 0.1 * hc) + 0.1 * sz;
    let wall = exp(-funnel_sq((rr - 0.72 * wr) / ww)) + 0.25 * (1.0 - funnel_ss(0.1 * wr, 0.8 * wr, rr));
    let sheets = funnel_ss(0.32, 0.7, n1 + lump * 0.35);
    let reveal = 1.0 - funnel_ss(tw3.y * hh - 0.8, tw3.y * hh + 0.3, y + lump * 2.0);
    let top = 1.0 - funnel_ss(0.7, 1.08, hn + lump * 0.3);
    let column = wall * mix(0.1, 1.4, sheets) * mix(1.6, 0.45, hc) * top * reveal;
    // debris cloud: a squat, churning sheath round the foot, cauliflower edged
    let hb = y / (1.6 * sz);
    let cr = cloud_r * (0.7 + 0.45 * hb) + lump * 1.5 * sz;
    let cloud = funnel_ss(cr, cr * 0.35, r) * (1.0 - funnel_ss(0.3, 1.0, hb + lump * 0.8));
    var d = column + 2.2 * cloud;
    if (d < 0.01) {
        return out;
    }
    // fine billows, faded where the march can't resolve them
    let detail = tw3.z * (1.0 - funnel_ss(0.1, 0.3, vol_dt));
    if (detail > 0.01) {
        let n3 = noise3(vec3<f32>((a + spin * 1.15) * 6.0, (y - 0.4 * tw1.w) * 0.2, r * 0.3 + seed * 1.3));
        d *= mix(1.0, 0.35 + 1.2 * n3, detail);
    }
    // dirtier and darker low down, paler where the wall thins aloft
    out.albedo = param(4).rgb * (0.8 + 0.4 * n1) * mix(0.45, 1.05, funnel_ss(0.0, 0.6, hn));
    out.sigma = tw2.y * d * (1.0 - 0.6 * rope);
    return out;
}
