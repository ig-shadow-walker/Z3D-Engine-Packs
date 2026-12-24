// The spellbook's particles (after threejs-vfx's ParticleSystem.js): each particle is one quad
// whose whole path is worked out here from where and when it was born, so the CPU only writes a
// particle once.
//
// Per vertex: position.xy the quad's corner (-0.5..0.5); a = where it started, when it was born
// (seconds); b = its swirl anchor, its life (seconds); c = its velocity, its size (metres);
// d = its tint, its seed (0..1); e.x = its spin (radians a second). Positions are in the world
// (the real floor's height is added when a particle is born: one system serves many casts).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time};
import z3d_engine::vfx::scene::screen_uv;
import z3d_pack_spellbook::shaders::noise::{curl_noise, fbm3, rot2};
import z3d_pack_spellbook::shaders::common::{gradient4, glow, soft, time_region_falloff, time_region_clock, MAX_TIME_REGIONS};
import z3d_pack_spellbook::vfx::hook_fields::{grade_light, grade_picture};

// The system's options (set when it's made).
const SHAPE: i32 = 0;
const USE_CURL: bool = false;
const USE_STRETCH: bool = false;
const USE_SWIRL: bool = false;
const USE_LIT: bool = false;
const ADDITIVE: bool = true;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
    @location(4) c: vec4<f32>,
    @location(5) d: vec4<f32>,
    @location(6) e: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) t: f32,
    @location(2) seed: f32,
    @location(3) tint: vec3<f32>,
    @location(4) view_depth: f32,
    @location(5) normalish: vec3<f32>,
    @location(6) clock: f32,
}

fn particle_path(v: Vertex, age: f32, t: f32, clock: f32) -> vec3<f32> {
    let vel = v.c.xyz * u_speed_scale();
    let k = max(u_drag(), 1e-3);
    let travel = (1.0 - exp(-k * age)) / k;
    var pos = v.a.xyz + vel * travel + 0.5 * u_gravity() * age * age;
    if (USE_SWIRL) {
        let anchor = v.b.xyz + vel * travel;
        let rel = v.a.xyz - v.b.xyz;
        let ang = u_swirl() * age + v.d.w * 6.2831;
        let c = cos(ang);
        let s = sin(ang);
        var rotated = vec3<f32>(rel.x * c - rel.z * s, rel.y, rel.x * s + rel.z * c);
        rotated *= 1.0 + u_swirl_expand() * t;
        pos = anchor + rotated + vec3<f32>(0.0, 0.5 * u_gravity().y * age * age, 0.0);
    }
    if (USE_CURL) {
        pos += curl_noise(v.a.xyz * u_turb_frequency() + vec3<f32>(0.0, clock * u_turb_speed(), 0.0) + v.d.w * 4.0) * u_turbulence() * age;
    } else {
        let wobble = vec3<f32>(sin(age * 3.1 + v.d.w * 41.0), cos(age * 2.3 + v.d.w * 17.0), sin(age * 2.7 + v.d.w * 73.0));
        pos += wobble * u_turbulence() * age * 0.55;
    }
    return pos;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.uv = v.position.xy + 0.5;
    o.seed = v.d.w;
    o.tint = v.d.xyz;
    o.view_depth = 0.0;
    o.normalish = vec3<f32>(0.0, 0.0, 1.0);
    let life = v.b.w * u_life_scale();
    let raw_age = time() - v.a.w;

    // Which clock is this particle on? Each region of bent time is asked about the place the
    // particle had when that region locked (never where it is now: a held particle would thaw
    // itself a frame later).
    var clock = time();
    if (u_time_region_count() > 0.5 && raw_age > 0.0) {
        for (var i = 0u; i < MAX_TIME_REGIONS; i++) {
            if (f32(i) >= u_time_region_count()) {
                break;
            }
            let region = u_time_region(i);
            let warp = u_time_region_warp(i);
            let probe_age = clamp(warp.z - v.a.w, 0.0, min(raw_age, life));
            let probe = particle_path(v, probe_age, probe_age / max(life, 1e-4), warp.z);
            clock = time_region_clock(clock, warp, time_region_falloff(probe, region, warp));
        }
    }
    o.clock = clock;

    let age = clock - v.a.w;
    let t = age / max(life, 1e-4);
    o.t = t;
    if (age < 0.0 || t > 1.0 || life <= 0.0) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }

    let vel = v.c.xyz * u_speed_scale();
    let pos = particle_path(v, age, t, clock);
    var mv = view.view_from_world * vec4<f32>(pos, 1.0);
    o.view_depth = -mv.z;

    let grow = smoothstep(0.0, max(u_size_in(), 1e-3), t);
    let size = v.c.w * u_size_scale() * mix(1.0, u_end_size(), t) * grow;
    var corner = v.position.xy * size;
    if (USE_STRETCH) {
        let vel_view = (view.view_from_world * vec4<f32>(vel, 0.0)).xyz;
        let dir = normalize(vel_view.xy + vec2<f32>(1e-5));
        let perp = vec2<f32>(-dir.y, dir.x);
        let stretch = 1.0 + u_stretch() * length(vel);
        corner = dir * (v.position.y * size * stretch) + perp * (v.position.x * size);
        o.normalish = vec3<f32>(dir, 0.0);
    } else {
        let rot = v.e.x * age + v.d.w * 6.2831;
        corner = rot2(rot) * corner;
        o.normalish = normalize(vec3<f32>(v.position.xy, 0.75));
    }
    mv = vec4<f32>(mv.xy + corner, mv.z, mv.w);
    o.clip = view.clip_from_view * mv;
    return o;
}

fn shape_mask(uv: vec2<f32>, seed: f32, clock: f32) -> f32 {
    let c = (uv - 0.5) * 2.0;
    let d = length(c);
    if (SHAPE == 0) {
        // Soft: round and feathered (embers, droplets, dust).
        return smoothstep(1.0, 0.0, d);
    } else if (SHAPE == 1) {
        // Smoke: a puff eaten by noise.
        let n = fbm3(vec3<f32>(c * 1.6, seed * 21.0 + clock * 0.25));
        return smoothstep(1.0, 0.05, d + n * 0.42) * 0.9;
    } else if (SHAPE == 2) {
        // Streak: a spark along its velocity.
        let core = smoothstep(1.0, 0.0, abs(c.x) * 3.4);
        let len = smoothstep(1.0, 0.0, abs(c.y));
        return core * len;
    } else if (SHAPE == 3) {
        // Leaf.
        let w = max(0.0, 1.0 - c.y * c.y);
        let body = smoothstep(w * 0.62, w * 0.30, abs(c.x));
        let vein = smoothstep(0.06, 0.0, abs(c.x)) * 0.35;
        return clamp(body - vein * 0.4, 0.0, 1.0);
    } else if (SHAPE == 4) {
        // Chip: an angular fragment.
        let ang = atan2(c.y, c.x);
        let r = 0.62 + 0.24 * sin(ang * 5.0 + seed * 30.0) + 0.1 * sin(ang * 9.0 - seed * 11.0);
        return smoothstep(r, r - 0.14, d);
    }
    // Ring.
    return smoothstep(0.14, 0.0, abs(d - 0.82));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.t < 0.0 || in.t > 1.0) {
        discard;
    }
    let mask = shape_mask(in.uv, in.seed, in.clock);
    if (mask <= 0.004) {
        discard;
    }
    let fade = smoothstep(0.0, max(u_fade_in(), 1e-3), in.t) * (1.0 - smoothstep(clamp(u_fade_out(), 0.0, 0.999), 1.0, in.t));
    var alpha = mask * fade * u_opacity() * fx.globals.z;
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }
    var color = gradient4(u_color0(), u_color1(), u_color2(), u_color3(), in.t) * in.tint;
    if (USE_LIT) {
        let ndl = dot(normalize(in.normalish), u_light_dir()) * 0.5 + 0.5;
        color *= mix(0.45, 1.25, ndl);
    }
    color *= u_glow();
    // Graded with the picture while a spell holds the grade hook.
    let uv = screen_uv(in.clip);
    if (ADDITIVE) {
        return vec4<f32>(grade_light(glow(color) * alpha, uv, u_grade_mix(), u_grade_vignette()), 0.0);
    }
    return vec4<f32>(grade_picture(glow(color), uv, u_grade_mix(), u_grade_vignette()), alpha);
}
