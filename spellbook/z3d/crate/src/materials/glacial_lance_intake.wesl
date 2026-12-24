// The converging shards (after threejs-vfx's GlacialLanceMaterial.js, createIntakeMaterial): ice
// that starts on a stretched shell around the lance and is pulled into it while it forms, each
// shard tumbling, accelerating in late and shrinking away as it arrives. Every place is worked out
// here from the shard's seed and the wind-up clock: nothing moves on the CPU.
//
// Per vertex: the shard's own corner (position), xyz of `shard` its normal and w the shard's seed.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::common::{glow, light_dir};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) shard: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) view_dir: vec3<f32>,
    @location(2) shard_t: f32,
}

fn ihash(p: f32) -> f32 {
    return fract(sin(p * 127.1) * 43758.5453);
}

@vertex
fn vertex(v: Vertex) -> Out {
    let s0 = v.shard.w + u_seed();
    let h1 = ihash(s0 * 1.7);
    let h2 = ihash(s0 * 3.3 + 4.1);
    let h3 = ihash(s0 * 5.9 + 8.7);
    let h4 = ihash(s0 * 7.1 + 12.3);
    let h5 = ihash(s0 * 11.3 + 19.9);

    // Where it starts: even over a sphere, stretched along the lance.
    let cos_t = h1 * 2.0 - 1.0;
    let sin_t = sqrt(max(0.0, 1.0 - cos_t * cos_t));
    let phi = h2 * 6.2831853;
    let start = u_hub() + u_side() * (sin_t * cos(phi) * u_sphere()) + u_up() * (cos_t * u_sphere()) + u_axis() * (sin_t * sin(phi) * u_spread());

    // Where it lands: somewhere on the lance's surface.
    let along = (h3 * 2.0 - 1.0) * u_lance_half();
    let bearing = h4 * 6.2831853;
    let target_point = u_hub() + u_axis() * along + (u_side() * cos(bearing) + u_up() * sin(bearing)) * (u_lance_radius() * (0.45 + 0.55 * h5));

    // Its own share of the wind-up, eased so it arrives fast.
    let t = clamp((u_assembly() - h5 * u_stagger()) / max(1e-3, 1.0 - u_stagger()), 0.0, 1.0);
    let e = 1.0 - pow(1.0 - t, max(1.0, u_ease()));
    let hub = mix(start, target_point, e);
    let scale = u_size() * (1.0 - smoothstep(0.62, 1.0, t));

    // The tumble (Rodrigues about a hashed axis).
    let spin_axis = normalize(vec3<f32>(h4 - 0.5, h1 - 0.5, h2 - 0.5) + vec3<f32>(1e-4));
    let ang = time() * u_spin() * (0.6 + h3) + h1 * 6.2831853;
    let ca = cos(ang);
    let sa = sin(ang);
    let p = v.position * scale;
    let rotated = p * ca + cross(spin_axis, p) * sa + spin_axis * dot(spin_axis, p) * (1.0 - ca);
    let nrm = v.shard.xyz;
    let n = nrm * ca + cross(spin_axis, nrm) * sa + spin_axis * dot(spin_axis, nrm) * (1.0 - ca);

    let world = hub + rotated + vec3<f32>(0.0, floor_height(), 0.0);
    var o: Out;
    o.shard_t = t;
    o.normal = normalize(n);
    o.view_dir = view.world_position - world;
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let v = normalize(in.view_dir);
    var lambert = max(dot(n, light_dir()), 0.0);
    if (dot(n, v) < 0.0) {
        lambert = max(dot(-n, light_dir()), 0.0);
    }
    let shade = mix(1.0, u_ambient() + (1.0 - u_ambient()) * lambert, u_shade());
    let fres = pow(1.0 - clamp(abs(dot(n, v)), 0.0, 1.0), u_rim_power());
    var color = mix(u_color_a(), u_color_b(), clamp(in.shard_t, 0.0, 1.0)) * shade;
    color += u_color_edge() * fres * u_rim() * u_glow() * u_global_glow();
    let alpha = u_opacity() * u_fade() * (1.0 - smoothstep(0.62, 1.0, in.shard_t));
    if (alpha < 0.004) {
        discard;
    }
    return vec4<f32>(glow(color), alpha);
}
