// Fireball's medium (spliced into the engine's volume march; see z3d_engine::vfx::volumes): a
// teardrop whose noise streams backwards past the ball and stretches into licking tongues down
// the tail. Fire is emission = sigma * L(T), so a white-yellow core shows through a thinner orange
// body, with a dark sooty fringe heaviest on the tail. Ported from Ultra Elements' fire.js.
//
// param(0): radius m, core temperature K, intensity, time s
// param(1): tail length m, flow m/s, soot, seed
// param(2): xyz the ball's centre (the capsule also covers the tail behind it)
// param(3): rgb tint

// Fire radiance at T: blackbody colour, brightness ~ (T / Tref)^4, nothing below ~700 K.
fn fire_l(t: f32, tref: f32) -> vec3<f32> {
    var k = t / tref;
    k = k * k;
    return blackbody(t) * (k * k * smoothstep(700.0, 1000.0, t));
}

fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn volume_sample(pw: vec3<f32>, pl: vec3<f32>) -> VolumeSample {
    var out = VolumeSample(0.0, vec3<f32>(0.0), vec3<f32>(0.0));
    let ball = param(0u);
    let ball2 = param(1u);
    let r = ball.x;
    let t_now = ball.w;
    let len = ball2.x;
    // y = the flight direction, metres
    let q = vol_rot(pw - param(2u).xyz);
    let u = -q.y / len;
    let uc = clamp(u, 0.0, 1.0);
    // a sphere ahead, a tapering tail behind
    let d0 = r * sqrt(max(1.0 - 0.9 * uc, 0.0)) - length(vec3<f32>(q.x, max(q.y, 0.0), q.z));
    let amp = r * (0.32 + 0.7 * uc);
    if (d0 < -amp || u > 1.3) {
        return out;
    }
    // flames stream backwards past the ball, band-limited to the march step
    let s = 0.34 / r;
    var np = vec3<f32>(q.x, q.y * mix(1.0, 0.6, uc) + ball2.y * t_now, q.z) * s;
    np += curl3(np * 0.4 + vec3<f32>(0.0, 0.1 * t_now, ball2.w)) * 0.3 + ball2.w;
    let n1 = noise3(np);
    let n2 = noise3(np * 1.9 + vec3<f32>(0.37, 0.5 * s * t_now, 0.11));
    let detail = 1.0 - sstep(0.35, 0.9, vol_dt / r);
    let d = d0 + (n1 - 0.5) * 2.0 * amp + (n2 - 0.5) * 0.7 * amp * detail - 0.3 * r * uc;
    let tail = 1.0 - sstep(0.8, 1.25, u);
    let body = sstep(0.0, 0.5 * r, d) * tail;
    // boiling cells riding the flow: dense hot cells, thin cooler sooty folds between them
    let cell = mix(0.5, noise3v(np * 1.5 + vec3<f32>(0.0, 0.35 * s * t_now, 0.0)).b, detail);
    let fold = 1.0 - cell;
    let heat = clamp(pow(clamp(d / r, 0.0, 1.0), 1.15) * 1.9 * (1.0 - 0.55 * uc) + 0.2 * (n2 - 0.5) + 0.45 * (cell - 0.5), 0.0, 1.0);
    let temp = mix(760.0, ball.y * 1.45, heat);
    let sf = body * (1.0 + 4.0 * cell * cell) / r;
    // soot where the tongues cool on the trailing side and in the folds, nothing ahead
    let soot = sstep(-0.3 * r, 0.2 * r, d) * (1.0 - sstep(0.0, 0.45, heat)) * max(sstep(0.42, 0.75, n2), 0.7 * fold * fold) * sstep(-0.25, 0.7, u) * tail;
    let ss = soot * ball2.z * 8.0 / r;
    out.sigma = sf + ss;
    out.emission = sf * fire_l(temp, ball.y) * param(3u).xyz * ball.z;
    out.albedo = vec3<f32>(0.02, 0.018, 0.016) * (ss / max(out.sigma, 1e-4));
    return out;
}
