// Unmake's matter (after threejs-vfx's UnmakeAbility.js, createMatterMaterial): dark stone lit by
// the scene, with a lattice of seams glowing through it at the size of the cubes it will come
// apart into, so the eye has been shown where it breaks before it breaks. The seams fade from
// a chunk as it lets go, and the chunk lights up with the dissolve's ember instead.
//
// Per vertex: a growth field's inputs (see vfx/growth_field.wesl).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow_units, flat_normal};
import z3d_pack_spellbook::vfx::growth_field::{grow_place, grow_disrupt};
import z3d_pack_spellbook::vfx::dissolve::{Dissolve, dissolve_read, dissolve_resolve, dissolve_vertex, dissolve_cut, dissolve_glow};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) q: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) l: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // On the unit block, before the dissolve moves it.
    @location(1) local: vec3<f32>,
    // The same point as the block stands, in cast space (the floor at 0).
    @location(2) grow_world: vec3<f32>,
    @location(3) birth: f32,
    // 0..1: how far through letting go this vertex's chunk is.
    @location(4) dis_k: f32,
}

fn dissolve() -> Dissolve {
    return dissolve_read(u_dis(0u), u_dis(1u), u_dis(2u), u_dis(3u), u_dis(4u), u_dis(5u), u_dis(6u), u_dis(7u), u_dis(8u));
}

@vertex
fn vertex(v: Vertex) -> Out {
    let rest = v.l.xyz;
    let d = dissolve();
    let cell = dissolve_resolve(d, rest);
    let moved = dissolve_vertex(d, cell, rest, time());

    var o: Out;
    o.local = rest;
    o.grow_world = grow_place(rest, v.a, v.q, v.b);
    o.birth = v.b.z;
    o.dis_k = cell.k;
    o.world = grow_place(moved, v.a, v.q, v.b) + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let d = dissolve();
    let edge = dissolve_cut(d, in.local, in.grow_world + vec3<f32>(0.0, floor_height(), 0.0), in.dis_k);

    // The seams: the planes of the lattice the dissolve will cut along.
    let cell_q = in.local / max(u_seam_cell(), 1e-3);
    let to_plane = 0.5 - abs(fract(cell_q) - 0.5);
    let nearest = min(min(to_plane.x, to_plane.y), to_plane.z);
    var seam = 1.0 - smoothstep(0.0, max(u_seam_width(), 1e-4), nearest);

    let bed = fbm3(in.grow_world * u_grain_scale()) * 0.5 + 0.5;
    seam *= mix(1.0, bed, u_seam_grain());
    seam *= 1.0 - clamp(in.dis_k, 0.0, 1.0) * u_seam_fade();

    var light = u_color_seam() * seam * u_seam_glow();
    light += u_color_birth() * in.birth * u_birth_flash() * (0.3 + 0.7 * seam);
    // The ceiling: it levels off at `seam_ceiling` and leaves the bottom of the range alone.
    light = light / (1.0 + light / max(u_seam_ceiling(), 1e-3));

    var s = surface_new();
    s.color = u_color_stone() * (0.75 + 0.5 * bed);
    s.normal = flat_normal(in.world);
    s.roughness = u_stone_roughness();
    s.metallic = u_stone_metalness();
    s.emissive = light;
    s = grow_disrupt(s, in.world, in.clip.xy, u_disrupt_region(), u_disrupt_power(), u_disrupt_shard());
    s.emissive = glow_units(s.emissive + dissolve_glow(d, in.dis_k, edge));
    return shade(s, in.world, in.clip);
}
