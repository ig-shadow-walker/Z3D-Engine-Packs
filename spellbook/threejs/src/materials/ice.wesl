// Ice (after threejs-vfx's IceMaterial.js): crystals lit by the scene, with the stylisation on
// top. A facet seen head-on is the longest path through the crystal, so it darkens toward the
// deep colour; cracks are sampled in the world so they keep one physical size across a field;
// veining and the rime creeping up from the base follow each crystal's own axis; glints sit at
// grazing angles; and a crystal is lit from within for the moment it erupts.
//
// Per vertex: position on the unit crystal (base on y = 0, tip at y = 1);
// a = (where the crystal stands, its seed); q = its lean and turn, a quaternion;
// b = (its radius, its height, its birth flash 1..0, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{snoise, fbm3, ridged};
import z3d_pack_spellbook::shaders::common::{glow_units, flat_normal, view_dir};
import z3d_pack_spellbook::vfx::hook_fields::{disrupt_at, disrupt_shade};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) q: vec4<f32>,
    @location(4) b: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // On the unit crystal.
    @location(1) local: vec3<f32>,
    // In cast space (the floor at 0), as the reference's noise reads it.
    @location(2) ice_world: vec3<f32>,
    @location(3) seed: f32,
    @location(4) birth: f32,
}

fn quat_turn(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

@vertex
fn vertex(v: Vertex) -> Out {
    let placed = v.a.xyz + quat_turn(v.q, v.position * vec3<f32>(v.b.x, v.b.y, v.b.x));

    var o: Out;
    o.local = v.position;
    o.ice_world = placed;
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

    // Facing a facet you look down the crystal's long axis; at a grazing angle you only clip
    // its edge.
    let thickness = clamp(ndv * u_density(), 0.0, 1.0);
    let fres = pow(1.0 - ndv, u_fresnel_power()) * u_fresnel();

    // World space: crack planes keep a fixed physical scale.
    let fp = in.ice_world * u_fracture_scale() + in.seed * 37.0;
    let cracks = smoothstep(0.55, 0.98, ridged(fp));

    // The crystal's own space: veining follows its axis.
    var veins = fbm3(in.local * u_vein_scale() * 4.0 + in.seed * 11.0) * 0.5 + 0.5;
    veins = smoothstep(0.45, 0.92, veins);

    var body = mix(u_color_ice(), u_color_deep(), thickness);
    body = mix(body, u_color_rim(), veins * u_veins() * 0.55);
    body = mix(body, u_color_rim(), cracks * u_fracture() * 0.4);

    // Rime gathers where the crystal left the floor.
    let rime = smoothstep(0.55, 0.0, in.local.y) * (0.5 + 0.5 * fbm3(in.local * 9.0 + in.seed * 5.0));
    body = mix(body, u_color_rim(), clamp(rime, 0.0, 1.0) * u_frost_line());

    // Facets that point at the camera are lifted, so the silhouette reads as a bundle of planes.
    body *= mix(1.0, 0.55 + 0.9 * ndv, u_facet_sharp());

    // Pinpoint glints, biased to the grazing angles where ice catches.
    var sp = snoise(in.ice_world * u_sparkle_scale() + vec3<f32>(0.0, time() * u_sparkle_speed(), 0.0) + in.seed * 23.0);
    sp = pow(clamp(sp, 0.0, 1.0), 14.0) * smoothstep(0.0, 0.7, fres + 0.3);

    // The rim's glow rides a 0..1 fresnel, not `fres` (which carries the fresnel gain for the
    // opacity).
    let rim_amount = pow(1.0 - ndv, u_fresnel_power());

    var light = u_color_rim() * rim_amount * u_edge_glow();
    light += u_color_core() * (cracks * u_fracture() * 0.8 + veins * u_veins() * 0.35) * u_translucency();
    light += u_color_rim() * sp * u_sparkle() * 1.5;
    light += u_color_core() * in.birth * u_birth_glow();
    light *= u_glow();

    // A soft ceiling: the terms all peak at a grazing angle and stack. This leaves everything
    // under about 1 alone and levels off at 1 / 0.22.
    light = light / (1.0 + light * 0.22);

    // Thin at the edges, denser through the body and along the cracks.
    var alpha = clamp(u_opacity() * (0.62 + 0.5 * fres) + cracks * 0.12, 0.0, 1.0);

    // The scene hooks' disruption field, last, on the finished fragment: the body and the glow
    // are drained and dimmed on the same shards, and a shard that's gone takes both with it.
    let disrupt = disrupt_at(in.world, u_disrupt_region(), u_disrupt_power());
    if (disrupt > 0.0) {
        let drained = disrupt_shade(body, alpha, disrupt, in.clip.xy, u_disrupt_power(), u_disrupt_shard());
        body = drained.rgb;
        alpha = drained.a;
        let lit = disrupt_shade(light, 1.0, disrupt, in.clip.xy, u_disrupt_power(), u_disrupt_shard());
        light = lit.rgb * lit.a;
    }

    var s = surface_new();
    s.color = body;
    s.alpha = alpha;
    s.normal = n;
    s.roughness = 0.16;
    s.metallic = 0.0;
    s.emissive = glow_units(light);
    return shade(s, in.world, in.clip);
}
