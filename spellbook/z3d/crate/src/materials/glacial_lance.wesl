// The glacial lance (after threejs-vfx's GlacialLanceMaterial.js, createLanceMaterial): faceted
// clear ice, lit by the scene, darker where it is thick, with veins inside, cracks through it,
// glowing seams down its flutes, glints, and a charge that welds it from the tail to the tip.
//
// Per vertex: a growth field's inputs (see vfx/growth_field.wesl). Shaded flat, as the reference.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{snoise, fbm3, ridged};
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
    // On the unit lance: y is 0 at the tail, 1 at the tip.
    @location(1) local: vec3<f32>,
    // In cast space (the floor at 0), where the reference reads its cracks and glints.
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
    // Flat facets, always facing the camera (both sides are drawn).
    let v = view_dir(in.world);
    var n = flat_normal(in.world);
    if (dot(n, v) < 0.0) {
        n = -n;
    }
    let ndv = clamp(dot(n, v), 0.0, 1.0);

    // Thick ice reads deep; thin edges stay pale.
    let thick = clamp(ndv * u_depth_tint(), 0.0, 1.0);
    let fres = pow(1.0 - ndv, u_fresnel_power()) * u_fresnel();

    let cracks = smoothstep(0.58, 0.98, ridged(in.grow_world * u_fracture_scale() + in.seed * 31.0));
    let veins = smoothstep(0.45, 0.92, fbm3(in.local * u_vein_scale() * 4.0 + in.seed * 9.0) * 0.5 + 0.5);

    var body = mix(u_color_ice(), u_color_deep(), thick);
    body = mix(body, u_color_rim(), veins * u_veins() * 0.5);
    body = mix(body, u_color_rim(), cracks * u_fracture() * 0.35);
    body *= mix(1.0, 0.55 + 0.9 * ndv, u_facet_sharp());

    // The seams down the flutes, twisting with them.
    let bearing = atan2(in.local.z, in.local.x);
    let flute = abs(sin(bearing * u_seam_count() + in.local.y * u_seam_twist() * 6.2831853));
    let seam = pow(1.0 - clamp(flute, 0.0, 1.0), max(1.0, 1.0 / max(u_seam_width(), 0.02)));

    // The charge: filled below it, a hot weld line at it (gone once it is whole).
    let charge = u_charge();
    let fill = 1.0 - smoothstep(charge - 0.05, charge + 0.18, in.local.y);
    let weld = (1.0 - smoothstep(0.0, 0.16, abs(in.local.y - charge))) * (1.0 - step(0.999, charge));

    var glint = snoise(in.grow_world * u_glint_scale() + vec3<f32>(0.0, time() * u_glint_speed(), 0.0) + in.seed * 13.0);
    glint = pow(clamp(glint, 0.0, 1.0), 13.0);

    var glow = u_color_seam() * seam * u_seam_glow() * mix(0.35, 1.0, fill);
    glow += u_color_rim() * pow(1.0 - ndv, u_fresnel_power()) * u_fresnel() * 0.5;
    glow += u_color_seam() * (weld + in.birth) * u_charge_glow();
    glow += u_color_rim() * glint * u_glint();
    glow += u_color_seam() * cracks * u_fracture() * 0.4;
    glow *= u_glow();
    glow /= 1.0 + glow * 0.22;

    var s = surface_new();
    s.color = body;
    s.alpha = clamp(u_opacity() * (0.66 + 0.5 * fres) + seam * 0.1, 0.0, 1.0);
    s.normal = n;
    s.roughness = u_roughness();
    s.metallic = 0.0;
    s.emissive = glow;
    s = grow_disrupt(s, in.world, in.clip.xy, u_disrupt_region(), u_disrupt_power(), u_disrupt_shard());
    s.emissive = glow_units(s.emissive);
    return shade(s, in.world, in.clip);
}
