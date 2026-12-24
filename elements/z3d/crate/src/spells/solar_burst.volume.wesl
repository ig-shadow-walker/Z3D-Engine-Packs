// Solar Flare's burst (spliced into the engine's volume march), after Ultra Elements' BURST_GLSL:
// a turbulent plasma bubble that hollows out as it grows and cools from the core colour to the
// limb's. Pure emission. params: 0 radius m, age s, intensity, seed; 1 centre; 2 core colour;
// 3 limb colour.
fn volume_sample(pw: vec3<f32>, pl: vec3<f32>) -> VolumeSample {
    let u = param(0u);
    var o = VolumeSample(1e-6 * u.x, vec3<f32>(0.0), vec3<f32>(0.0));
    let r0 = u.x;
    let age = u.y;
    let q = (pw - param(1u).xyz) / r0;
    let r = length(q);
    if (r > 1.0) {
        return o;
    }
    // turbulent plasma: billowy fbm, band-limited to what the march can resolve
    let np = q * 0.45 + vec3<f32>(u.w, -age * 0.25, u.w * 0.61);
    let n1 = noise3(np);
    let n2 = noise3(np * 1.9 + vec3<f32>(0.13, 0.4, 0.7));
    let b = smoothstep(0.3, 0.75, n1 * 0.7 + n2 * 0.3);
    let hollow = smoothstep(0.0, 0.35, age);
    let rr = r + (n2 - 0.5) * 0.3;
    let e0 = 0.05 + 0.55 * hollow;
    let e1 = 0.35 + 0.45 * hollow;
    let t1 = clamp((rr - 1.0) / (0.75 - 1.0), 0.0, 1.0);
    let t2 = clamp((rr - e0) / (e1 - e0), 0.0, 1.0);
    let shell = t1 * t1 * (3.0 - 2.0 * t1) * t2 * t2 * (3.0 - 2.0 * t2);
    let heat = clamp(1.15 - age * 2.6 + 0.45 * b - 0.3 * r, 0.0, 1.0);
    o.emission = mix(param(3u).rgb, param(2u).rgb, heat * heat) * ((0.12 + 0.88 * heat) * shell * (0.15 + 1.6 * b) * u.z / r0);
    return o;
}
