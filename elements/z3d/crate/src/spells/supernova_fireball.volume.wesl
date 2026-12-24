// Supernova's explosion mass (spliced into the engine's volume march), after Ultra Elements'
// FIREBALL_GLSL: a pyroclastic fireball, white-hot, its surface boiling into lobes, optically thick
// (you see the surface temperature), cooling outside-in white -> yellow -> orange -> dull red and
// swallowed by soot as it climbs; as it climbs it rolls into a vortex ring. Emission = sigma *
// blackbody(T) (T / Tref)^4. params: 0 radius m, age s, intensity, seed; 1 core temperature K,
// soot, fade, vortex ring 0..1; 2 centre; 3 the ionised filaments' late glow.
fn fire_l(t: f32, tref: f32) -> vec3<f32> {
    var k = t / tref;
    k *= k;
    return blackbody(t) * (k * k * smoothstep(700.0, 1000.0, t));
}

fn volume_sample(pw: vec3<f32>, pl: vec3<f32>) -> VolumeSample {
    var o = VolumeSample(0.0, vec3<f32>(0.0), vec3<f32>(0.0));
    let fb = param(0u);
    let fb2 = param(1u);
    let r0 = fb.x;
    let age = fb.y;
    let sd = fb.w;
    let m = fb2.w;
    let q = pw - param(2u).xyz;
    // the vortex ring: distance from the ring's core circle in the poloidal plane, the noise rolled
    // around that core
    let rh = length(q.xz);
    let a = 0.55 * r0 * m;
    let b = r0 * (1.0 - 0.4 * m);
    let w = vec2<f32>(rh - a, q.y * (1.0 + 0.35 * m));
    let r = length(w) / b;
    if (r > 1.45) {
        return o;
    }
    let ang = -age * 1.7 * m;
    let ca = cos(ang);
    let sa = sin(ang);
    let wr = vec2<f32>(ca * w.x - sa * w.y, sa * w.x + ca * w.y);
    var hd = vec3<f32>(1.0, 0.0, 0.0);
    if (rh > 1e-4) {
        hd = vec3<f32>(q.x, 0.0, q.z) / rh;
    }
    let qr = hd * (wr.x + a) + vec3<f32>(0.0, wr.y, 0.0);
    // the noise rides the expanding body; it boils by drifting through a slow curl field
    var np = qr / r0 * 0.4 + vec3<f32>(sd, -0.1 * age, sd * 0.61);
    np += curl3(np * 0.5 + vec3<f32>(0.0, 0.05 * age, sd)) * 0.16;
    let n1 = noise3(np);
    let detail = 1.0 - smoothstep(0.25, 0.7, vol_dt / r0);
    let n2 = noise3(np * 2.1 + vec3<f32>(0.37, 0.11, 0.73));
    var d = (1.0 - r) + 0.8 * (n1 - 0.5) + 0.22 * (n2 - 0.5) * detail;
    // squashes onto the floor rather than cutting through it
    d *= smoothstep(-0.2, 0.6, pw.y);
    if (d <= 0.0) {
        return o;
    }
    let body = smoothstep(0.0, 0.25, d);
    // temperature: deep is hot; the surface cools first; lobes stay hotter than the lanes
    let heat = clamp(d * 2.5 + 0.6 * (n2 - 0.5) + 0.4 * (n1 - 0.5), 0.0, 1.0);
    let ts = 1000.0 + 2000.0 * exp(-age / 0.5);
    let tc = 1500.0 + (fb2.x - 1500.0) * exp(-age / 0.7);
    let t = mix(ts, tc, heat * heat);
    let sf = body * 3.5 / r0;
    // soot: where it has cooled, thickening with age
    let cold = 1.0 - smoothstep(1100.0, 1700.0, t);
    let soot = body * cold * smoothstep(0.7, 2.0, age) * fb2.y;
    let ss = soot * 7.0 / r0;
    o.sigma = (sf * (1.0 - 0.75 * cold) + ss) * fb2.z;
    o.emission = sf * fb2.z * fire_l(t, 2500.0) * fb.z;
    // ionised filaments that glow on, thin and sparse, in the cooling cloud
    var ridge = 1.0 - abs(2.0 * n2 - 1.0);
    ridge *= ridge;
    ridge *= ridge;
    ridge *= ridge;
    o.emission += param(3u).rgb * (ridge * body * smoothstep(0.6, 1.6, age) * fb2.z * fb.z * 0.35 / r0);
    o.albedo = vec3<f32>(0.028, 0.025, 0.023) * (ss / max(o.sigma, 1e-4));
    return o;
}
