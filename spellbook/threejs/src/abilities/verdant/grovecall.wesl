// Grovecall's trees (after threejs-vfx's GrovecallAbility.js, createGroveMaterial): one lit,
// flat-shaded material split by height. Below `split` up the unit tree it is furrowed bark, above
// it mottled leaf. A leaf lets light through, so the canopy glows where the sun is behind it; a
// tree just out of the ground carries a flash of sap.
//
// Per vertex: a growth field's inputs (see vfx/growth_field.wesl).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow_units, light_dir, flat_normal, view_dir};
import z3d_pack_spellbook::vfx::growth_field::{grow_place, grow_disrupt};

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
    // On the unit tree: y is 0 at the foot, 1 at the top.
    @location(1) local: vec3<f32>,
    // In cast space (the floor at 0), as the reference's bark reads it.
    @location(2) grow_world: vec3<f32>,
    @location(3) seed: f32,
    @location(4) birth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let placed = grow_place(v.l.xyz, v.a, v.q, v.b);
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
    // The reference's normal is in view space; its backlight term dots it with the world's sun.
    let n_view = normalize((view.view_from_world * vec4<f32>(n, 0.0)).xyz);
    let ndv = clamp(dot(n, view_dir(in.world)), 0.0, 1.0);
    let y = clamp(in.local.y, 0.0, 1.0);

    let leafy = smoothstep(u_split() - max(u_split_soft(), 1e-3), u_split() + max(u_split_soft(), 1e-3), y);

    // Furrows run up the trunk: squashed in y, and in the world so neighbouring trunks share
    // one grain.
    var furrow = fbm3(vec3<f32>(in.grow_world.xz * u_bark_scale(), in.grow_world.y * u_bark_scale() * 0.18) + in.seed * 3.0);
    furrow = furrow * 0.5 + 0.5;
    let bark = mix(u_color_bark_deep(), u_color_bark(), mix(1.0, furrow, u_bark_grain()));

    // The canopy's mottle on the tree's own axes.
    let clump = fbm3(in.local * u_leaf_scale() * 3.0 + in.seed * 17.0) * 0.5 + 0.5;
    let leaf = mix(u_color_leaf_deep(), u_color_leaf(), mix(1.0, smoothstep(0.3, 0.85, clump), u_leaf_mottle()));

    var body = mix(bark, leaf, leafy);
    body *= 0.66 + 0.5 * ndv;

    // Light through a leaf: brighter with the sun behind it.
    let through = pow(clamp(dot(-n_view, light_dir()), 0.0, 1.0), max(u_backlight_sharp(), 0.05));
    var glow = u_color_leaf_glow() * through * u_backlight() * leafy;
    glow += u_color_sap() * in.birth * u_sap_glow();
    glow *= u_glow();
    glow /= 1.0 + glow * 0.35;

    var s = surface_new();
    s.color = body;
    s.alpha = clamp(u_opacity(), 0.0, 1.0);
    s.normal = n;
    s.roughness = u_roughness();
    s.metallic = 0.0;
    s.emissive = glow;
    s = grow_disrupt(s, in.world, in.clip.xy, u_disrupt_region(), u_disrupt_power(), u_disrupt_shard());
    s.emissive = glow_units(s.emissive);
    return shade(s, in.world, in.clip);
}
