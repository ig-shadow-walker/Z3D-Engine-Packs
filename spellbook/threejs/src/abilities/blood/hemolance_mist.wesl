// Hemolance's mist threads (the reference's HemolanceAbility.js, MIST_VERTEX and MIST_FRAGMENT):
// the red hair each needle leaves in the air behind it, which swells, lifts and wanders as it
// ages. A ribbon a needle, laid along the needle's own straight flight: a point of it is as old
// as the time since the needle passed, so nothing is kept between frames.
//
// A vertex is `(v, side)`: v from 0 at the tail of the thread to 1 at its head, side -1 or 1
// across it, with its needle's flight beside it.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::snoise;
import z3d_pack_spellbook::shaders::common::{glow, soft, gradient4};

struct Vertex {
    @location(0) position: vec3<f32>,
    // xyz: where the needle leaves from (cast space), w: its launch delay in seconds.
    @location(2) launch: vec4<f32>,
    // xyz: where it lands, w: its flight time in seconds.
    @location(3) land: vec4<f32>,
    // x: seed, y: which side its width goes to (-1 or 1).
    @location(4) dice: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // 0 just laid, 1 gone.
    @location(1) age: f32,
    @location(2) side: f32,
    @location(3) seed: f32,
    @location(4) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let along = v.position.x;
    let side = v.position.y;

    let delay = v.launch.w;
    let flight = max(v.land.w, 1e-4);
    let curve = max(u_path_curve(), 0.05);

    // How far down its line the needle has got, and this vertex's share of that.
    let tau_head = clamp((u_clock() - delay) / flight, 0.0, 1.0);
    let s_head = pow(tau_head, curve);
    let s = along * s_head;

    // When the needle passed this point, and so how old the mist here is.
    let passed_at = delay + flight * pow(max(s, 0.0), 1.0 / curve);
    let age = max(u_clock() - passed_at, 0.0);
    o.age = clamp(age / max(u_life(), 1e-3), 0.0, 1.0);
    o.side = side;
    o.seed = v.dice.x;

    var p = mix(v.launch.xyz, v.land.xyz, s);
    p.y += u_drift() * age;

    let wob = u_wander() * o.age;
    let ws = u_wander_scale();
    let wt = u_clock() * u_wander_speed();
    p.x += snoise(vec3<f32>(s * ws, v.dice.x * 19.0, wt)) * wob;
    p.y += snoise(vec3<f32>(s * ws + 13.0, v.dice.x * 19.0, wt)) * wob * 0.6;
    p.z += snoise(vec3<f32>(s * ws + 27.0, v.dice.x * 19.0, wt)) * wob;

    var axis = v.land.xyz - v.launch.xyz;
    let axis_len = length(axis);
    if (axis_len > 1e-4) {
        axis = axis / axis_len;
    } else {
        axis = vec3<f32>(0.0, 0.0, 1.0);
    }

    let lift = vec3<f32>(0.0, floor_height(), 0.0);
    let to_cam = normalize(view.world_position - (p + lift));
    var across = cross(axis, to_cam);
    let across_len = length(across);
    if (across_len > 1e-4) {
        across = across / across_len;
    } else {
        across = vec3<f32>(1.0, 0.0, 0.0);
    }

    let half_width = (u_width() + u_spread() * o.age) * v.dice.y;
    p += across * side * half_width;

    o.world = p + lift;
    o.view_depth = view_z(o.world);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let across = abs(in.side);

    // A hair when it's laid, a soft lump once it has swollen.
    let hair = pow(max(1.0 - across, 0.0), max(u_core(), 0.05));
    let lump = (1.0 - across * across) * 0.55;
    let profile = mix(hair, lump, in.age);

    let alive = pow(max(1.0 - in.age, 0.0), max(u_falloff(), 0.05));
    let alpha = u_opacity() * profile * alive * (0.82 + 0.36 * in.seed);
    if (alpha < 0.002) {
        discard;
    }

    let color = gradient4(u_color_a(), u_color_b(), u_color_c(), u_color_d(), in.age) * u_shader_intensity();
    let fade = soft(in.clip, in.view_depth, u_soft_fade());
    return vec4<f32>(glow(color), clamp(alpha, 0.0, 1.0) * fade * fx.globals.z);
}
