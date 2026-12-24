// Stone Spine's plates (after threejs-vfx's StonespineAbility.js, createSlabMaterial): dusty
// quarried stone with a dirty underside. Three terms carry it: the soil line (the plate's local
// y runs from the torn underside to the dressed top face, so "was this underground" is one
// smoothstep), the quarry mottle (read in the world, so neighbours are cut from one block) and
// the dust film (on whatever faces the sky, so a plate past vertical loses it).
//
// Per vertex: a growth field's inputs (see vfx/growth_field.wesl), placed by the spell itself:
// the plate has a size on each axis (reach, thickness, width), the third in b.w.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{fbm3, snoise01};
import z3d_pack_spellbook::shaders::common::{glow_units, flat_normal, view_dir};
import z3d_pack_spellbook::vfx::growth_field::{grow_turn, grow_front, grow_disrupt};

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
    // On the unit plate: x is 0 on the hinge and 1 at the far edge, y 0 on the torn underside
    // and 1 on the dressed top face.
    @location(1) local: vec3<f32>,
    // In cast space (the floor at 0), as the reference's mottle reads it.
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
    o.clip = view.clip_from_world * vec4<f32>(grow_front(o.world, view.world_position), 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = flat_normal(in.world);
    let ndv = clamp(dot(n, view_dir(in.world)), 0.0, 1.0);

    // The soil line.
    let blur = max(u_soil_blur(), 0.002);
    var dressed = smoothstep(u_soil_line() - blur, u_soil_line() + blur, in.local.y);

    // Earth slopped over the hinge and onto the top face as the plate swung.
    let smear = (1.0 - smoothstep(0.0, max(u_soil_smear(), 0.001), in.local.x)) * smoothstep(0.3, 0.8, snoise01(in.local * 7.0 + in.seed * 4.0));
    dressed *= 1.0 - clamp(smear, 0.0, 1.0);

    let mottle = fbm3(in.grow_world * u_grain_scale() + in.seed * 13.0) * 0.5 + 0.5;
    let crevice = smoothstep(0.6, 0.0, in.local.y) * (0.35 + 0.65 * (1.0 - mottle));

    var body = mix(u_color_soil(), u_color_face(), dressed);
    body = mix(body, u_color_flank(), (1.0 - dressed) * smoothstep(0.2, 0.85, in.local.y));
    body = mix(body, u_color_soil_deep(), clamp(crevice * u_damp(), 0.0, 1.0));
    body *= mix(1.0, 0.62 + 0.76 * mottle, clamp(u_grain(), 0.0, 2.0));

    let sky = clamp(n.y, 0.0, 1.0);
    body = mix(body, u_color_dust(), sky * sky * clamp(u_dust_film(), 0.0, 1.0) * 0.6);

    var fleck = snoise01(in.grow_world * u_speckle_scale() + in.seed * 29.0);
    fleck = pow(clamp(fleck, 0.0, 1.0), 16.0);

    var light = u_color_dust() * fleck * u_speckle() * sky;
    light += u_color_dust() * pow(1.0 - ndv, u_rim_power()) * u_rim() * dressed;
    light += u_color_dust() * in.birth * u_birth_dust();
    light *= u_glow();
    // A ceiling: the three terms all peak on the silhouette, and a corner facet would sum past
    // white without it.
    light = light / (1.0 + light * 0.3);

    var s = surface_new();
    s.color = body;
    s.normal = n;
    s.roughness = mix(u_rough_soil(), u_rough_face(), dressed);
    s.metallic = 0.0;
    s.emissive = light;
    s = grow_disrupt(s, in.world, in.clip.xy, u_disrupt_region(), u_disrupt_power(), u_disrupt_shard());
    s.emissive = glow_units(s.emissive);
    return shade(s, in.world, in.clip);
}
