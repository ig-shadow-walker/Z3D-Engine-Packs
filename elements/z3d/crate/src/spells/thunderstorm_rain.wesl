// Thunderstorm's rain (after Ultra Elements' thunderstorm.glsl.js RAIN_VERT/RAIN_FRAG): three
// camera-centred cascades of streaks plus splash crowns, one quad per drop. Their light is what
// they catch (the sky and the flashes), added: they vanish in the dark and go white in a flash.
// Each vertex: position.xy its corner, ATTRIBUTE_FX[0] its four random numbers, ATTRIBUTE_FX[1].x
// its drop's number. params[11]: shutter (s), width (m), streak coverage, splash coverage.
// params[12]: carried round the cell (rad), downburst spread, sheet floor. params[13].x: drops.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;
import super::thunderstorm_sky;

struct RainVertex {
    @location(0) position: vec3<f32>,
    @location(2) seed: vec4<f32>,
    @location(3) index: vec4<f32>,
}

struct RainOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) col: vec3<f32>,
    @location(2) @interpolate(flat) kind: f32,
}

fn rain_shape() -> vec4<f32> { return fx::param(11u); }
fn burst() -> vec4<f32> { return fx::param(12u); }

// A drop on its way down: k = 1 at the deck, 0 at the floor.
fn drop_at(xz: vec2<f32>, k: f32) -> vec3<f32> {
    let fall = 1.0 - k;
    let c = thunderstorm_sky::cell();
    var q = xz - c.xy;
    let rn = length(q) / c.z;
    let a = -burst().x * fall / (1.0 + rn * rn);
    let ca = cos(a);
    let sa = sin(a);
    q = vec2<f32>(ca * q.x - sa * q.y, sa * q.x + ca * q.y) * (1.0 + burst().y * fall * fall * fall);
    let w = q + c.xy + thunderstorm_sky::rain().yz * fall;
    return vec3<f32>(w.x, k * thunderstorm_sky::deck().x, w.y);
}

fn wmod(x: vec2<f32>, y: f32) -> vec2<f32> {
    return x - y * floor(x / y);
}

fn view_z(p: vec3<f32>) -> f32 {
    return -(view.view_from_world * vec4<f32>(p, 1.0)).z;
}

@vertex
fn vertex(v: RainVertex) -> RainOut {
    var out: RainOut;
    out.uv = v.position.xy;
    out.col = vec3<f32>(0.0);
    out.kind = 0.0;
    out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    let id = i32(v.index.x + 0.5);
    if (f32(id) >= fx::param(13u).x) {
        return out;
    }
    let ki = id % 16;
    var cas = 3.0;
    if (ki < 5) {
        cas = 0.0;
    } else if (ki < 10) {
        cas = 1.0;
    } else if (ki < 14) {
        cas = 2.0;
    }
    let cam = view.world_position;
    let fw = -normalize(view.world_from_view[2].xyz);
    let fh = normalize(fw.xz + vec2<f32>(1e-4, 0.0));
    let t = fx::time();
    let seed = v.seed;
    let rain = thunderstorm_sky::rain();
    let c = thunderstorm_sky::cell();
    let d4 = thunderstorm_sky::deck();
    if (cas > 2.5) {
        // A splash crown: a short life on the floor where the camera is looking.
        let ph = seed.y + t * (1.0 + 0.5 * seed.w);
        let cyc = floor(ph);
        let k = (ph - cyc) / 0.16;
        if (k > 1.0) {
            return out;
        }
        let dd = 26.0;
        let ctr = cam.xz + fh * min(cam.y / max(-fw.y, 0.06), 20.0);
        let h = fx::hash33(vec3<f32>(seed.xz * 57.0, cyc)).xy;
        let cc = ctr - 0.5 * dd + wmod(h * dd - (ctr - 0.5 * dd), dd);
        let cr = length(cc - c.xy);
        let fade = thunderstorm_sky::ss(d4.z, d4.z - 8.0, cr) * thunderstorm_sky::ss(1.0, 0.8, length(cc - ctr) / (0.5 * dd)) * rain.x * (1.0 - k * k);
        if (fade < 0.01) {
            return out;
        }
        let p = vec3<f32>(cc.x, 0.0, cc.y);
        let s = (0.025 + 0.075 * k) * (0.7 + 0.6 * seed.w);
        let side = normalize(view.world_from_view[0].xyz);
        out.kind = 1.0;
        out.col = (thunderstorm_sky::amb0() * 0.8 + thunderstorm_sky::flash_at(p + vec3<f32>(0.0, 0.5, 0.0))) * fade * rain_shape().w;
        out.clip = view.clip_from_world * vec4<f32>(p + side * v.position.x * s + vec3<f32>(0.0, v.position.y * s * 0.9 + 0.01, 0.0), 1.0);
        return out;
    }
    let dd = 12.0 * pow(2.0, cas);
    let ctr = cam.xz + fh * dd * 0.4;
    let vel = rain.w * (0.85 + 0.3 * seed.w);
    let hh = d4.x;
    let ph = seed.y - t * vel / hh;
    let cyc = floor(ph);
    let k = ph - cyc;
    let h = fx::hash33(vec3<f32>(seed.xz * 91.0, cyc)).xy;
    let cc = ctr - 0.5 * dd + wmod(h * dd - (ctr - 0.5 * dd), dd);
    let p0 = drop_at(cc, k);
    let p1 = drop_at(cc, k + rain_shape().x * vel / hh);
    let de = abs(cc - ctr) / (0.5 * dd);
    var fade = thunderstorm_sky::ss(1.0, 0.8, max(de.x, de.y)) * thunderstorm_sky::ss(d4.z, d4.z - 8.0, length(p0.xz - c.xy)) * rain.x;
    fade *= mix(burst().z, 1.0, thunderstorm_sky::ss(0.42, 0.66, thunderstorm_sky::curtain(p0)));
    fade *= thunderstorm_sky::ss(0.8, 5.0, view_z(0.5 * (p0 + p1)));
    if (fade < 0.012) {
        return out;
    }
    var p = p0;
    if (v.position.y > 0.5) {
        p = p1;
    }
    let vz = max(view_z(p), 0.05);
    // Never thinner than 1.5 pixels; the width it lacks comes back as fainter light.
    let width = rain_shape().y * (1.0 + 1.1 * cas);
    let px_per_m = 0.5 * view.viewport.w * view.clip_from_view[1][1];
    let px = width * px_per_m / vz;
    let clamped = max(px, 1.5);
    let aa = px / clamped;
    let hw = 0.5 * width * clamped / max(px, 1e-6);
    let tan = p1 - p0;
    var side = cross(tan, p - cam);
    let sl = length(side);
    if (sl > 1e-7) {
        side = side / sl;
    } else {
        side = vec3<f32>(1.0, 0.0, 0.0);
    }
    out.col = (thunderstorm_sky::amb0() * 0.24 + thunderstorm_sky::flash_at(p0) * 0.3) * fade * aa * rain_shape().z;
    out.clip = view.clip_from_world * vec4<f32>(p + side * v.position.x * hw, 1.0);
    return out;
}

@fragment
fn fragment(in: RainOut) -> @location(0) vec4<f32> {
    var a = 0.0;
    if (in.kind < 0.5) {
        // A motion-blurred drop: soft across, brightest mid-streak, no hard ends.
        let x = 1.0 - in.uv.x * in.uv.x;
        let y = sin(in.uv.y * 3.14159265);
        a = x * x * y;
    } else {
        // A crown from the side: a flat rim on the floor and one jet flung up off it.
        let rim = 1.0 - thunderstorm_sky::ss(0.0, 0.22, abs(length(vec2<f32>(in.uv.x, (in.uv.y - 0.1) * 4.0)) - 0.7));
        let jet = (1.0 - thunderstorm_sky::ss(0.0, 0.2, abs(in.uv.x))) * (1.0 - in.uv.y);
        a = rim * 0.7 + jet;
    }
    return vec4<f32>(in.col * a * thunderstorm_sky::lit_scale() * view.exposure, 0.0);
}
