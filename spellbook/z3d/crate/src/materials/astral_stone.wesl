// Astral stone (after threejs-vfx's AstralStoneMaterial.js): obelisks of dark stone with a
// starfield inside them, cut off by the gate's plane. Anything on the far side of the plane
// (the point u_gate_point(), normal u_gate_normal(), in cast space) is discarded, and the same
// signed distance lights a hot band where a body crosses the plane, which travels down the shaft
// as it climbs.
//
// On top of a lit, flat-shaded surface: dark at the base opening out towards the tip (along each
// body's own axis), ridged starlight veins in world space so neighbours look cut from one block,
// specks on a hashed lattice (the portal's stars), grain and a fresnel.
//
// Per vertex: a growth field's inputs (see vfx/growth_field.wesl).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{hash13, fbm3, ridged};
import z3d_pack_spellbook::shaders::common::{glow_units, flat_normal, view_dir};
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
    // On the unit body: y is 0 at the base, 1 at the tip.
    @location(1) local: vec3<f32>,
    // In cast space (the floor at 0): the reference's vGrowWorld.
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
    // The clip, before anything pays for noise.
    let side = dot(in.grow_world - u_gate_point(), u_gate_normal());
    if (side < 0.0) {
        discard;
    }

    let up = clamp(in.local.y, 0.0, 1.0);
    let n = flat_normal(in.world);
    let v = view_dir(in.world);

    // The body: dark at the base, opening out toward the tip.
    var body = mix(u_color_deep(), u_color_face(), pow(up, max(u_face_curve(), 0.05)));

    // Starlight veins, in world space.
    var vein = ridged(in.grow_world * u_vein_scale() + u_seed_offset() * in.seed);
    vein = smoothstep(u_vein_sharp(), 1.0, vein) * u_veins();

    // The specks, on the lattice the portal draws its stars on.
    let cell = floor(in.grow_world * u_speck_scale());
    let pick = hash13(cell + in.seed);
    let speck = smoothstep(0.86, 0.995, pick) * u_specks();

    // Grain, so the faces aren't flat washes.
    let grain = fbm3(in.grow_world * u_grain_scale()) * 0.5 + 0.5;
    body *= 1.0 - u_grain() * (0.5 - grain);

    let fres = pow(1.0 - clamp(abs(dot(n, v)), 0.0, 1.0), max(u_fresnel_power(), 0.05));

    var emissive = u_color_vein() * (vein + speck) * u_glow()
        + u_color_face() * fres * u_fresnel()
        // The growth field's birth flash: 1 when a body is set off, 0 a moment later.
        + u_color_birth() * in.birth * u_birth_glow();

    // The emergence lip: the visible half of the clip.
    let lip = exp(-max(side, 0.0) / max(u_lip_width(), 1e-3));
    emissive += u_color_lip() * lip * u_lip_glow();

    var s = surface_new();
    s.color = body;
    s.normal = n;
    s.roughness = u_roughness();
    s.metallic = u_metalness();
    s.emissive = emissive;
    s = grow_disrupt(s, in.world, in.clip.xy, u_disrupt_region(), u_disrupt_power(), u_disrupt_shard());
    s.emissive = glow_units(s.emissive);
    return shade(s, in.world, in.clip);
}
