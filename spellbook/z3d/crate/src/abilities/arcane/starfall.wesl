// Starfall's stars (the reference's StarfallAbility.js, STAR_VERTEX and STAR_FRAGMENT): faceted
// spindles of cold light that brighten as they come down. Additive.
//
// Per vertex: a Projectile body's inputs (see vfx/projectile.rs).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_pack_spellbook::shaders::noise::snoise;
import z3d_pack_spellbook::shaders::common::{glow, fresnel_term};

struct Vertex {
    @location(0) position: vec3<f32>,
    // xyz: the vertex on the unit star, w: the star's seed.
    @location(2) local: vec4<f32>,
    // xyz: its normal in the world, w: the star's flight (0 at the sky, 1 at the floor).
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
    @location(4) flight: f32,
    @location(5) flash: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.local = v.local.xyz;
    o.seed = v.local.w;
    o.normal = v.normal.xyz;
    o.flight = v.normal.w;
    o.flash = v.life.x;
    o.world = v.position + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let fres = fresnel_term(view.world_position - in.world, in.normal, u_rim(), 1.0);

    // The facet grain is sampled in the star's own space, so it stays on the star; the seed
    // keeps two stars from wearing the same one.
    let grain = snoise(in.local * u_facet_scale() + in.seed * 37.0) * 0.5 + 0.5;
    let facet = mix(1.0, grain, clamp(u_facet(), 0.0, 1.0));

    // A star brightens as it comes down.
    let heat = u_heat() * pow(clamp(in.flight, 0.0, 1.0), 2.5) + in.flash * 2.0;

    let body = mix(u_color_deep(), u_color_edge(), facet);
    var color = mix(body, u_color_core(), clamp(fres * 0.8 + heat * 0.35, 0.0, 1.0));
    color *= u_glow() * u_global_glow() * u_shader_intensity() * (1.0 + heat);

    let alpha = clamp(u_opacity() * (0.45 + 0.55 * fres + heat * 0.25), 0.0, 1.0);
    return vec4<f32>(glow(color) * alpha, 0.0);
}
