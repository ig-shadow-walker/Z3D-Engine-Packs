// Dry bone (after threejs-vfx's BoneRibMaterial.js): chalk, not plastic. No sheen; the surface
// gets lighter at a grazing angle instead of shinier; a warm scatter shows where the bone is
// thin, held under a ceiling so it never glows; and a rib breaks the surface dirty and cleans
// off, where other growths flash.
//
// Per vertex: a growth field's inputs with normals (see vfx/growth_field.wesl).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{fbm3, snoise01};
import z3d_pack_spellbook::shaders::common::{glow_units, light_dir, view_dir};
import z3d_pack_spellbook::vfx::growth_field::{grow_place, grow_normal, grow_disrupt};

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
    // On the unit rib: y is 0 at the buried head, 1 at the tip.
    @location(1) local: vec3<f32>,
    // In cast space (the floor at 0), as the reference's pitting reads it.
    @location(2) grow_world: vec3<f32>,
    @location(3) birth: f32,
    @location(4) normal: vec3<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let placed = grow_place(v.l.xyz, v.a, v.q, v.b);
    var o: Out;
    o.local = v.l.xyz;
    o.grow_world = placed;
    o.birth = v.b.z;
    o.normal = grow_normal(v.n.xyz, v.q, v.b);
    o.world = placed + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

// The open cells inside the bone, read at the surface as pitting: 0 on solid bone, 1 in a pit.
// Sampled in the world, so two ribs side by side look like they came out of one animal.
fn bone_pit(p: vec3<f32>) -> f32 {
    return smoothstep(u_pit_cut(), 1.0, snoise01(p * u_pit_scale()));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let up = clamp(in.local.y, 0.0, 1.0);
    let pit = bone_pit(in.grow_world);

    // The grain runs up the bone: sampled on the rib, much finer along it than around it.
    let grain = fbm3(vec3<f32>(in.local.xz * u_grain_bands(), up * u_grain_scale())) * 0.5 + 0.5;

    var body = u_color_bone();
    body = mix(body, u_color_shade(), grain * u_grain());
    body = mix(body, u_color_shade(), pit * u_pit());
    // Earth staining where it came out of the floor, and never above the stain height.
    body = mix(body, u_color_stain(), (1.0 - smoothstep(0.0, u_stain_height(), up)) * u_stain());

    // Chalk gets lighter at a grazing angle.
    let n = normalize(in.normal);
    let v = view_dir(in.world);
    let facing = abs(dot(n, v));
    let grazing = pow(1.0 - facing, max(u_chalk_power(), 0.1));
    body *= 1.0 + u_chalk() * grazing;

    // A rib breaks the surface caked in the floor, and cleans off.
    let fresh = clamp(in.birth, 0.0, 1.0);
    body = mix(body, u_color_grime(), fresh * clamp(u_grime(), 0.0, 1.0));

    // Warm light through the bone from behind.
    let leak = normalize(light_dir() + n * u_sss_distort());
    let back = pow(clamp(dot(v, -leak), 0.0, 1.0), max(u_sss_power(), 0.1));

    // Thin at the tip, thin on the silhouette, thin where the pitting says the inside is open.
    var thin = mix(u_thin_base(), 1.0, up * up);
    thin = mix(thin, 1.0, (1.0 - facing) * u_thin_edge());
    thin = clamp(thin * (0.75 + 0.5 * pit), 0.0, 1.0);

    var scatter = u_color_marrow() * ((back + u_sss_ambient()) * thin * u_sss());
    // Bone is lit; bone doesn't glow.
    scatter = min(scatter, vec3<f32>(max(u_sss_ceiling(), 0.0)));
    scatter *= 1.0 - clamp(u_wither(), 0.0, 1.0);

    var s = surface_new();
    s.color = body;
    s.alpha = clamp(u_opacity(), 0.0, 1.0);
    s.normal = n;
    // The pits are rougher than the bone around them.
    s.roughness = clamp(u_rough() + pit * u_rough_pit(), 0.04, 1.0);
    s.metallic = 0.0;
    s.emissive = scatter;
    s = grow_disrupt(s, in.world, in.clip.xy, u_disrupt_region(), u_disrupt_power(), u_disrupt_shard());
    s.emissive = glow_units(s.emissive);
    return shade(s, in.world, in.clip);
}
