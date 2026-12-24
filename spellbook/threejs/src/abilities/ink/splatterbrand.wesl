// Splatterbrand's thrown ink (the reference's SplatterbrandAbility.js, its MeshStandardMaterial):
// a dark wet lump under the scene's own lights.
//
// Per vertex: a Projectile body's inputs (see vfx/projectile.rs); only where it is matters.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::common::flat_normal;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.world = v.position + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    var s = surface_new();
    s.color = u_color();
    // The lump's normals are a face each, as the reference's geometry has them.
    s.normal = flat_normal(in.world);
    s.roughness = u_roughness();
    s.metallic = u_metalness();
    return shade(s, in.world, in.clip);
}
