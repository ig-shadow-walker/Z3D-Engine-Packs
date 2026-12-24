// A block of wind-packed snow broken out of a slab (after threejs-vfx's SnowSlabMaterial.js): a
// solid, lit by the scene and casting into the shadow map, standing out of the heap. Three terms
// carry it: the fracture face (the face pointing back up the slope, against the flow, is raw
// snow and the rest is wind crust), strata level in the world rather than in the block (it has
// been tipped over), and grain hashed on a lattice so it stays a speckle.
//
// Per vertex: a growth field's inputs with normals (see vfx/growth_field.wesl). Shaded flat.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{fbm3, hash13};
import z3d_pack_spellbook::shaders::common::{glow_units, flat_normal, view_dir};
import z3d_pack_spellbook::vfx::growth_field::{grow_place, grow_turn, grow_front};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) q: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) l: vec4<f32>,
    @location(6) n: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // On the unit block: footprint within 0.5 of the axis, y 0 at the floor and about 1 on top.
    @location(1) local: vec3<f32>,
    // In cast space (the floor at 0), as the reference's strata and grain read it.
    @location(2) grow_world: vec3<f32>,
    // The face's normal as the block stands (the reference's vSlabNormalW: the instance's turn
    // and scale, not the inverse transpose).
    @location(3) normal: vec3<f32>,
    @location(4) seed: f32,
    @location(5) birth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let placed = grow_place(v.l.xyz, v.a, v.q, v.b);
    var o: Out;
    o.local = v.l.xyz;
    o.grow_world = placed;
    o.normal = grow_turn(v.q, v.n.xyz * vec3<f32>(v.b.x, v.b.y, v.b.x));
    o.seed = v.a.w;
    o.birth = v.b.z;
    o.world = placed + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(grow_front(o.world, view.world_position), 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = flat_normal(in.world);
    let ndv = clamp(dot(n, view_dir(in.world)), 0.0, 1.0);

    // The crown face: raw snow where the slab broke, wherever that face has tumbled to.
    var crown = clamp(dot(normalize(in.normal), -u_flow()), 0.0, 1.0);
    crown = pow(crown, max(u_fracture_sharp(), 0.05));

    // Strata: horizontal in the room, not in the block.
    let bands = sin(in.grow_world.y * u_strata_scale() * 6.2831853 + in.seed * 5.1 + fbm3(in.grow_world * 0.9 + in.seed) * 2.2);
    let strata = 1.0 + bands * u_strata() * 0.5 * (1.0 - crown);

    // Grain on a hashed lattice, so it stays a speckle.
    let speck = hash13(floor(in.grow_world * max(u_grain_scale(), 1.0)) + in.seed * 13.0);
    let grain = 1.0 + (speck - 0.5) * 2.0 * u_grain();

    var body = mix(u_color_crust(), u_color_fracture(), crown * clamp(u_fracture(), 0.0, 1.5));
    body *= strata * grain;
    // A cheap cavity term: the recesses of a fracture are dark.
    body *= mix(0.74, 1.05, smoothstep(0.15, 0.75, length(in.local.xz) + in.local.y * 0.3));
    // The shade colour is a picker, so a slab in shadow is blue-grey and not merely dimmer.
    body = mix(u_color_shade(), body, clamp(0.35 + 0.65 * ndv, 0.0, 1.0));

    // What emits: a rim and the birth flash, under the soft ceiling.
    var glow = u_color_glow() * pow(1.0 - ndv, max(u_rim_power(), 0.05)) * u_rim();
    glow += u_color_glow() * in.birth * u_birth_glow();
    glow *= u_glow();
    glow = glow / (1.0 + glow * 0.3);

    var s = surface_new();
    s.color = max(body, vec3<f32>(0.0));
    s.normal = n;
    s.roughness = u_rough();
    s.metallic = 0.0;
    s.emissive = glow_units(glow);
    return shade(s, in.world, in.clip);
}
