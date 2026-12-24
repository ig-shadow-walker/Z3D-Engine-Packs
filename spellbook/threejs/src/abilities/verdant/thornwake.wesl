// Thornwake's thorns (after threejs-vfx's ThornwakeAbility.js, createBarkMaterial): lit,
// flat-shaded bark with a world-space fibre and a lichen mottle on each thorn's own axes. The
// points glow: the tip from the height up the thorn, and the barbs found by reconstructing the
// shaft's profile, 0.5 (1 - y)^taper: anything further from the axis than that is a barb. A thorn
// just out of the ground carries a flash of sap.
//
// Per vertex: a growth field's inputs (see vfx/growth_field.wesl).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::fbm3;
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
    // On the unit thorn: y is 0 at the foot, 1 at the point.
    @location(1) local: vec3<f32>,
    // In cast space (the floor at 0), as the reference's fibre reads it.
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
    let ndv = clamp(dot(n, view_dir(in.world)), 0.0, 1.0);
    let y = clamp(in.local.y, 0.0, 1.0);

    // The fibre in the world, so short and tall thorns look cut from the same wood.
    let fibre = fbm3(vec3<f32>(in.grow_world.xz * u_grain_scale(), in.grow_world.y * u_grain_scale() * 0.35) + in.seed * 7.0);
    let grain = fibre * 0.5 + 0.5;

    // The lichen on each thorn's own axes.
    var mottle = fbm3(in.local * u_moss_scale() * 3.0 + in.seed * 13.0) * 0.5 + 0.5;
    mottle = smoothstep(0.42, 0.86, mottle);

    var body = mix(u_color_heart(), u_color_bark(), mix(1.0, grain, u_grain()));
    body = mix(body, u_color_moss(), mottle * u_moss());

    // On a point: the tip, or a barb (off the axis further than the shaft is thick there).
    let shaft = 0.5 * pow(max(1.0 - y, 0.0), max(u_taper(), 0.2));
    let off_axis = length(in.local.xz);
    let barb = smoothstep(shaft + u_barb_edge(), shaft + u_barb_edge() + max(u_barb_span(), 1e-3), off_axis);
    let point = pow(smoothstep(clamp(u_tip_start(), 0.0, 0.99), 1.0, y), max(u_tip_sharp(), 0.05));
    let sharp = clamp(max(point, barb), 0.0, 1.0);

    body = mix(body, u_color_tip(), sharp * 0.75);
    // Facets turned to the camera lift, so the field reads as a bundle of planes.
    body *= 0.62 + 0.55 * ndv;

    var glow = u_color_tip() * sharp * u_tip_glow() * (0.35 + 0.65 * pow(1.0 - ndv, 2.0));
    glow += u_color_sap() * in.birth * u_sap_glow();
    glow *= u_glow();
    // A ceiling: both terms peak at a grazing angle.
    glow /= 1.0 + glow * 0.3;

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
