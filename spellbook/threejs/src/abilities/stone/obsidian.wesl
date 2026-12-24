// Obsidian Bloom's blades (after threejs-vfx's ObsidianAbility.js, createObsidianMaterial):
// near-black glass with one very tight highlight. Four added terms, three of them reflections
// rather than light: the fresnel at a grazing angle (the edge of a black bottle is white), the
// tight highlight against the sun, and the red-brown light through the thin end; the fourth is
// the heat of a blade that came out of the ground molten. The flow banding is read in the world,
// so neighbouring blades look poured from one flow.
//
// Per vertex: a growth field's inputs with normals (see vfx/growth_field.wesl): the faces are
// curved shells, smooth inside and hard at every arris.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::fbm3;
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
    // On the unit blade: y is 0 at the base, 1 at the point.
    @location(1) local: vec3<f32>,
    // In cast space (the floor at 0), as the reference's banding reads it.
    @location(2) grow_world: vec3<f32>,
    @location(3) seed: f32,
    @location(4) birth: f32,
    @location(5) normal: vec3<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let placed = grow_place(v.l.xyz, v.a, v.q, v.b);
    var o: Out;
    o.local = v.l.xyz;
    o.grow_world = placed;
    o.seed = v.a.w;
    o.birth = v.b.z;
    o.normal = grow_normal(v.n.xyz, v.q, v.b);
    o.world = placed + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let v = view_dir(in.world);
    let ndv = clamp(dot(n, v), 0.0, 1.0);
    let up = clamp(in.local.y, 0.0, 1.0);

    // Flow banding, in the world.
    let band = fbm3(in.grow_world * u_band_scale() + in.seed * 5.0) * 0.5 + 0.5;
    let body = mix(u_color_glass(), u_color_deep(), clamp(band * u_banding(), 0.0, 1.0));

    // Glass at a grazing angle reflects everything: the edge is the brightest part.
    let rim = pow(1.0 - ndv, u_fresnel_power());
    var light = u_color_sheen() * rim * u_fresnel();

    // One tight lobe against the sun.
    let h = normalize(light_dir() + v);
    let spec = pow(max(dot(n, h), 0.0), max(1.0, u_glint_sharp()));
    light += u_color_sheen() * spec * u_glint();

    // Light through the thin end, when the sun is behind the blade.
    let thin = pow(up, u_bleed_power());
    let back = clamp(dot(-n, light_dir()), 0.0, 1.0);
    light += u_color_bleed() * u_bleed() * thin * back;

    // Molten on the way out of the ground, low down and going fast.
    let hot = in.birth * pow(1.0 - up, u_heat_band());
    light += u_color_heat() * u_heat() * hot;

    // The standing glow: almost nothing, glass doesn't emit.
    light += u_color_sheen() * u_emission();

    var s = surface_new();
    s.color = body;
    s.alpha = clamp(u_opacity(), 0.0, 1.0);
    s.normal = n;
    s.roughness = clamp(u_glass_rough(), 0.04, 1.0);
    s.metallic = clamp(u_glass_metal(), 0.0, 1.0);
    s.emissive = light;
    s = grow_disrupt(s, in.world, in.clip.xy, u_disrupt_region(), u_disrupt_power(), u_disrupt_shard());
    s.emissive = glow_units(s.emissive);
    return shade(s, in.world, in.clip);
}
