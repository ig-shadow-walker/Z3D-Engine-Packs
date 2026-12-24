// Ball Lightning's plasma body (after Ultra Elements' ball-lightning.glsl.js): an emissive shell,
// added light, wobbling on three travelling sine lobes; a hot white core, a chord-weighted body,
// a bright sheath just inside the limb, and arcs crawling over the front and back of the shell.
// params[0]: centre, radius. params[1]: time, wobble, seed, instability.
// params[2]: intensity, core size, veins, white flash. params[3..5]: core, glow, vein colours.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;

struct BodyVertex {
    @location(0) position: vec3<f32>,
}

struct BodyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
}

@vertex
fn vertex(v: BodyVertex) -> BodyOut {
    let ball = fx::param(0u);
    let b2 = fx::param(1u);
    let n = normalize(v.position);
    let t = b2.x;
    let s = b2.z;
    let w = sin(dot(n, vec3<f32>(2.1, 1.3, -1.7)) * 2.0 + t * 5.3 + s)
        + 0.6 * sin(dot(n, vec3<f32>(-1.1, 2.4, 0.9)) * 3.1 - t * 7.9 + s * 2.0)
        + 0.35 * sin(dot(n, vec3<f32>(1.9, -2.2, 2.6)) * 4.7 + t * 12.3);
    let p = ball.xyz + n * ball.w * (1.0 + b2.y * w * 0.5);
    var out: BodyOut;
    out.world = p;
    out.clip = view.clip_from_world * vec4<f32>(p, 1.0);
    return out;
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// Arcs crawling round the shell: 4 tumbling great circles pushed off their planes by noise; the
// line width follows the screen derivative.
fn shell_arcs(q: vec3<f32>, t: f32, s: f32) -> f32 {
    var acc = 0.0;
    for (var k = 0; k < 4; k++) {
        let fk = f32(k);
        let h = fx::hash31(fk * 7.13 + s * 3.1);
        let a1 = t * (0.6 + 1.1 * h.x) + h.y * 6.2832;
        let a2 = t * (0.4 + 0.7 * h.z) + fk * 1.7;
        let nrm = vec3<f32>(cos(a1) * sin(a2), cos(a2), sin(a1) * sin(a2));
        let jit = fx::noise3(q * 0.42 + vec3<f32>(fk * 0.31, t * 0.35, s)) - 0.5;
        let d = dot(q, nrm) + jit * 0.5;
        let w = max(0.022, 1.2 * fwidth(d));
        let on = ss(-0.2, 0.6, sin(t * (9.0 + 5.0 * h.y) + fk * 2.3));
        acc += exp(-d * d / (w * w)) * on * (0.022 / w);
    }
    return acc;
}

@fragment
fn fragment(in: BodyOut) -> @location(0) vec4<f32> {
    let ball = fx::param(0u);
    let b2 = fx::param(1u);
    let look = fx::param(2u);
    let core_c = fx::param(3u).rgb;
    let glow_c = fx::param(4u).rgb;
    let vein_c = fx::param(5u).rgb;
    let c = ball.xyz;
    let v = normalize(view.world_position - in.world);
    let n = normalize(in.world - c);
    let nov = clamp(dot(n, v), 0.0, 1.0);
    let t = b2.x;
    let s = b2.z;
    let inst = b2.w;
    let nb = n - 2.0 * nov * v;
    let dc2 = 1.0 - nov * nov;
    let sp = 1.0 + 1.5 * inst;
    let ca = cos(t * 0.6 * sp);
    let sa = sin(t * 0.6 * sp);
    // GLSL's mat2(ca, -sa, sa, ca) * v, column-major.
    var qf = n;
    var qb = nb;
    qf = vec3<f32>(ca * n.x + sa * n.z, n.y, -sa * n.x + ca * n.z);
    qb = vec3<f32>(ca * nb.x + sa * nb.z, nb.y, -sa * nb.x + ca * nb.z);
    let vf = shell_arcs(qf, t * sp, s);
    let vb = shell_arcs(qb, t * sp, s);
    let churn = fx::noise3((qf + qb) * 0.3 + vec3<f32>(0.0, -t * 0.25 * sp, s));
    let body = pow(nov, 1.5) * (0.3 + 1.5 * churn);
    let core = exp(-dc2 / (look.y * look.y));
    let edge = ss(0.0, 0.12, nov);
    let sheath = ss(0.0, 0.12, nov) * (1.0 - ss(0.12, 0.5, nov));
    var col = glow_c * (0.4 + 4.5 * body + 2.6 * sheath * (0.6 + 0.8 * churn))
        + core_c * core * (22.0 + 16.0 * inst)
        + mix(vein_c, core_c, 0.35) * (vf * 14.0 + vb * 5.0) * look.z;
    col = (col * look.x + core_c * look.w * 30.0) * edge;
    return vec4<f32>(fx::emit(col), 1.0);
}
