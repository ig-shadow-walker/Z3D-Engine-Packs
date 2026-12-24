// Hemolance's needles (the reference's HemolanceAbility.js, NEEDLE_VERTEX and NEEDLE_FRAGMENT):
// three-sided lances of dark blood, bright along the rim and toward the tip. Ordinary
// transparency: blood hides what's behind it.
//
// Per vertex: a Projectile body's inputs (see vfx/projectile.rs).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_pack_spellbook::shaders::common::{glow, fresnel_term};

struct Vertex {
    @location(0) position: vec3<f32>,
    // xyz: the vertex on the unit needle (the tip at y = 1), w: the needle's seed.
    @location(2) local: vec4<f32>,
    // xyz: its normal in the world, w: the needle's flight.
    @location(3) normal: vec4<f32>,
    // x: the birth flash.
    @location(4) life: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // 0 at the tail, 1 at the tip.
    @location(2) along: f32,
    @location(3) flash: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.along = v.local.y * 0.5 + 0.5;
    o.normal = v.normal.xyz;
    o.flash = v.life.x;
    o.world = v.position + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let fres = fresnel_term(view.world_position - in.world, in.normal, u_rim(), 1.0);
    let tip = u_tip() * pow(clamp(in.along, 0.0, 1.0), 3.0);
    let flash = in.flash * 1.5;

    let body = mix(u_color_deep(), u_color_edge(), clamp(fres * 0.9 + 0.25, 0.0, 1.0));
    var color = mix(body, u_color_core(), clamp(tip * 0.4 + flash, 0.0, 1.0));
    color *= u_glow() * u_global_glow() * u_shader_intensity() * (1.0 + tip * 0.35 + flash);

    let alpha = clamp(u_opacity() * (0.6 + 0.4 * fres), 0.0, 1.0);
    return vec4<f32>(glow(color), alpha * fx.globals.z);
}
