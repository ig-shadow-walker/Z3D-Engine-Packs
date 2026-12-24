// Blizzard's driven snow (after Ultra Elements' createStreakField): many flakes and no simulation.
// Each quad's flake starts at a hashed point in a box, is carried by the wind analytically and
// wrapped into the box, and is drawn stretched over an exposure (long faint streaks near the lens,
// short sharp ones far off), lit like a medium by the low sun and the sky. Premultiplied.
//
// params: 0..3 the storm (as blizzard_air.wesl); 4 box centre xyz, clock; 5 box size xyz,
// advection; 6 wind direction xyz (y = fall), streak length; 7 diameter, opacity, flutter, speed
// spread; 8 sun gain, sky gain, near blur, near fade; 9 desaturation; 10 colour; 11 x: flakes drawn.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, param, hash31, hg_phase, PI};

struct Vertex {
    @location(0) position: vec3<f32>,
    // x: the flake's number
    @location(2) data: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec3<f32>,
    @location(2) alpha: f32,
    @location(3) soft: f32,
}

// Lit colour in the original's units, as light in the scene (as the engine's spikes and volumes).
fn lit(c: vec3<f32>) -> vec3<f32> {
    return c * view.exposure * 370.0;
}

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// storm frame: x along the wind, y across it, from the centre
fn bz_frame(p: vec3<f32>) -> vec2<f32> {
    let q = p.xz - param(0u).xy;
    let w = param(1u);
    return vec2<f32>(dot(q, w.xy), q.x * w.y - q.y * w.x);
}

// a round heart with a plume streaming downwind, 0..1
fn bz_shape(f: vec2<f32>, r: f32) -> f32 {
    var x = f.x;
    if (f.x > 0.0) {
        x = f.x / param(3u).z;
    }
    return 1.0 - ss(0.4, 1.0, length(vec2<f32>(x, f.y)) / r);
}

fn streak_gate(p: vec3<f32>) -> f32 {
    let bz0 = param(0u);
    let bz1 = param(1u);
    let bz2 = param(2u);
    let bz3 = param(3u);
    let s = sqrt(max(bz_shape(bz_frame(p), 2.6 * bz0.z), 0.0));   // blown snow reaches past the heart
    return bz1.w * s * (0.35 + 0.65 * exp(-p.y / (1.6 * bz2.z))) * (1.0 - ss(0.6 * bz3.y, bz3.y, p.y));
}

fn streak_sun(p: vec3<f32>) -> f32 {
    return 1.0 - 0.45 * param(1u).w * bz_shape(bz_frame(p), 1.6 * param(0u).z);
}

fn flutter(t: f32, ph: vec3<f32>) -> vec3<f32> {
    let tau = 6.283;
    return param(7u).z * vec3<f32>(sin(t * 2.3 + ph.x * tau), 0.6 * sin(t * 3.7 + ph.y * tau), sin(t * 1.9 + ph.z * tau));
}

fn hidden() -> Out {
    var out: Out;
    out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    out.uv = vec2<f32>(0.0);
    out.color = vec3<f32>(0.0);
    out.alpha = 0.0;
    out.soft = 0.0;
    return out;
}

@vertex
fn vertex(v: Vertex) -> Out {
    let id = v.data.x;
    if (id >= param(11u).x) {
        return hidden();
    }
    let sf0 = param(4u);
    let sf1 = param(5u);
    let sf2 = param(6u);
    let sf3 = param(7u);
    let sf4 = param(8u);
    let h = hash31(id * 0.7131 + 0.5);
    let g = hash31(id * 1.731 + 19.19);
    let k = 1.0 - sf3.w + 2.0 * sf3.w * g.x;          // this flake's share of the wind
    let p0 = h * sf1.xyz + sf2.xyz * (sf1.w * k) + flutter(sf0.w, g);
    let lo = sf0.xyz - 0.5 * sf1.xyz;
    let m = p0 - lo;
    let p = lo + m - sf1.xyz * floor(m / sf1.xyz);      // wrapped into the (moving) box
    let q = abs(p - sf0.xyz) / (0.5 * sf1.xyz);
    let gate = (1.0 - ss(0.7, 1.0, max(q.x, max(q.y, q.z)))) * streak_gate(p);
    if (gate < 0.004 || p.y < 0.01) {
        return hidden();
    }
    let tail = p - sf2.xyz * (sf2.w * k);
    let hv = (view.view_from_world * vec4<f32>(p, 1.0)).xyz;
    let tv = (view.view_from_world * vec4<f32>(tail, 1.0)).xyz;
    let view_z = -hv.z;
    if (view_z < sf4.w * 0.3 || -tv.z < 0.05) {
        return hidden();
    }
    let px_w = 2.0 * view_z / (view.clip_from_view[1][1] * view.viewport.w);   // metres per pixel
    let r = 0.5 * sf3.x * (0.55 + 0.9 * g.y);
    let w = max(r + sf4.z * max(0.0, 1.6 - view_z), 0.7 * px_w);           // defocus near the lens
    let aa = r / w;
    let axis = tv.xy - hv.xy;
    let len = length(axis);
    var dir = vec2<f32>(1.0, 0.0);
    if (len > 1e-5) {
        dir = axis / len;
    }
    let perp = vec2<f32>(-dir.y, dir.x);
    var along = len + w;
    if (v.position.x < 0.0) {
        along = -w;
    }
    let off = dir * along + perp * v.position.y * w;
    var out: Out;
    out.clip = view.clip_from_view * vec4<f32>(hv + vec3<f32>(off, 0.0), 1.0);
    out.uv = vec2<f32>(select(1.0, -1.0, v.position.x < 0.0), v.position.y);
    out.soft = len / (len + 2.0 * w);
    // the streak spreads the flake's coverage along its length (sqrt: long near streaks stay visible)
    out.alpha = sf3.y * gate * aa * sqrt(2.0 * w / (len + 2.0 * w)) * ss(sf4.w * 0.3, sf4.w, view_z);
    let vv = normalize(view.world_position - p);
    let l = fx.sun_color.rgb * 16.0 * (hg_phase(dot(fx.sun_dir.xyz, -vv), 0.6) * 4.0 * PI * sf4.x * streak_sun(p)) + fx.ambient.rgb * 2.4 * sf4.y;
    out.color = param(10u).xyz * mix(l, vec3<f32>(dot(l, vec3<f32>(0.2126, 0.7152, 0.0722))), param(9u).x);
    return out;
}

@fragment
fn fragment(f: Out) -> @location(0) vec4<f32> {
    if (f.alpha <= 0.002) {
        discard;
    }
    let x = f.uv.x * 0.5 + 0.5;
    let e = 0.5 * (1.0 - f.soft);
    var dx = 0.0;
    if (x < e) {
        dx = (e - x) / max(e, 1e-3);
    } else if (x > 1.0 - e) {
        dx = (x - 1.0 + e) / max(e, 1e-3);
    }
    let a = clamp(f.alpha * exp(-(dx * dx + f.uv.y * f.uv.y) * 3.0) * mix(1.0, 0.45, x), 0.0, 1.0);
    return vec4<f32>(lit(f.color) * a, a);
}
