// Petrify's plates (after threejs-vfx's PetrifyAbility.js, createPetrifyMaterial): grey stone,
// shaded to be quiet. Everything on top of the scene's light takes away: a term that darkens the
// faces turned from the sun, grain read in the world (so neighbouring plates look quarried from
// one block), a darker rim in the plate's own space, and a pale dust film on a plate that has
// just landed. There is no fresnel rim, and almost no light of its own.
//
// Per vertex: a growth field's inputs (see vfx/growth_field.wesl), placed by the spell itself:
// the plate's +y is its normal, and it has a size on each axis, the third in b.w.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow_units, flat_normal, light_dir, view_dir};
import z3d_pack_spellbook::vfx::growth_field::{grow_turn, grow_disrupt};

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
    // On the unit plate: y is 0 against the column, 1 on the face turned away from it.
    @location(1) local: vec3<f32>,
    // In cast space (the floor at 0), as the reference's grain reads it.
    @location(2) grow_world: vec3<f32>,
    @location(3) seed: f32,
    @location(4) birth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let placed = v.a.xyz + grow_turn(v.q, v.l.xyz * vec3<f32>(v.b.x, v.b.y, v.b.w));
    var o: Out;
    o.local = v.l.xyz;
    o.grow_world = placed;
    o.seed = v.a.w;
    o.birth = v.b.z;
    o.world = placed + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = flat_normal(in.world);
    let ndv = clamp(dot(n, view_dir(in.world)), 0.0, 1.0);

    // The same sun the lit meshes use.
    let key = clamp(dot(n, light_dir()) * 0.5 + 0.5, 0.0, 1.0);
    var body = mix(u_color_shade(), u_color_stone(), key);

    // Grain in the world, so two plates side by side look cut from one block.
    let grain = fbm3(in.grow_world * u_grain_scale() + in.seed * 13.0) * 0.5 + 0.5;
    body = mix(body, u_color_shade(), (1.0 - grain) * u_grain() * 0.55);

    // The seam is the plate's own rim, however the plate is scaled.
    let rim = smoothstep(0.30, 0.5, length(in.local.xz));
    body = mix(body, u_color_seam(), clamp(rim * u_seam_depth(), 0.0, 1.0));

    // The faces pointing at the camera are lifted: a bundle of planes, not one smooth log.
    body *= mix(1.0, 0.58 + 0.85 * ndv, u_facet_sharp());

    // Rock dust on a plate that has just arrived: its colour, not light.
    body = mix(body, u_color_pale(), clamp(in.birth * u_birth_pale(), 0.0, 1.0));

    var s = surface_new();
    s.color = body;
    s.alpha = clamp(u_opacity(), 0.0, 1.0);
    s.normal = n;
    s.roughness = clamp(u_stone_roughness(), 0.04, 1.0);
    s.metallic = 0.0;
    // The only light the spell makes: tiny, and mostly on the arrival.
    s.emissive = u_color_pale() * u_emission() * (0.2 + 0.8 * in.birth);
    s = grow_disrupt(s, in.world, in.clip.xy, u_disrupt_region(), u_disrupt_power(), u_disrupt_shard());
    s.emissive = glow_units(s.emissive);
    return shade(s, in.world, in.clip);
}
