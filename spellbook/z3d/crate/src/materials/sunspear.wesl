// Sunspear's javelin (the reference's SunspearMaterial.js): one additive pass over a faceted
// spindle. A white core on the axis, a hotter head, and one octave of noise crawling down the
// shaft, all in the spindle's own space so they hold still while it rolls.
//
// Per vertex: a Projectile body's inputs (see vfx/projectile.rs).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::snoise;
import z3d_pack_spellbook::shaders::common::{glow, soft};

struct Vertex {
    @location(0) position: vec3<f32>,
    // xyz: the vertex on the unit spindle (y -1 at the butt, 1 at the point), w: the seed.
    @location(2) local: vec4<f32>,
    // xyz: its normal in the world (the true one, through the inverse of the body's scale).
    @location(3) normal: vec4<f32>,
    // x: the birth flash.
    @location(4) life: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) local: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) seed: f32,
    @location(4) flash: f32,
    @location(5) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.local = v.local.xyz;
    o.seed = v.local.w;
    // The reference turns the normal by the instance matrix itself, stretch included, rather than
    // by its inverse: that leans every normal towards the spear's long axis. The mesh carries the
    // true normal, so stretch it along the axis twice over to get the reference's.
    let k = max(u_stretch(), 0.01);
    let axis = normalize(u_axis());
    o.normal = normalize(v.normal.xyz + (k * k - 1.0) * dot(axis, v.normal.xyz) * axis);
    o.flash = v.life.x;
    o.world = v.position + vec3<f32>(0.0, floor_height(), 0.0);
    o.view_depth = view_z(o.world);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let v = normalize(view.world_position - in.world);

    // The spindle's half-width is 0.5, so `across` is 0 on the axis and 1 at the surface.
    let along = clamp(in.local.y * 0.5 + 0.5, 0.0, 1.0);
    let across = clamp(length(in.local.xz) * 2.0, 0.0, 1.0);

    // The shaft, hottest on the axis.
    let body = pow(1.0 - across, max(u_falloff(), 0.05));
    let core = 1.0 - smoothstep(u_core() * 0.35, u_core(), across);

    // Everything past `head` along the shaft runs hotter.
    let head = smoothstep(u_head(), 1.0, along);

    // One octave, carried down the shaft. The seed keeps two casts apart.
    let crawl = snoise(vec3<f32>(in.local.xz * u_noise_scale(), along * u_noise_scale() - time() * u_noise_speed()) + in.seed * 13.0);
    let fire = body * (1.0 + u_noise() * crawl * 0.5);

    let fres = pow(1.0 - clamp(abs(dot(n, v)), 0.0, 1.0), max(u_fresnel_power(), 0.05));

    var color = u_color_fire() * fire;
    color += u_color_core() * (core + head * u_head_gain() * 0.35 + in.flash);
    color += u_color_edge() * fres * u_fresnel();

    // A soft ceiling: the terms stack.
    color *= u_glow() * u_global_glow();
    color = color / (1.0 + color * 0.14);

    var alpha = clamp(fire + core * 0.8 + fres * 0.6, 0.0, 1.0) * u_opacity() * u_fade();
    alpha *= soft(in.clip, in.view_depth, u_soft());
    if (alpha < 0.004) {
        discard;
    }

    return vec4<f32>(glow(color) * alpha, 0.0);
}
