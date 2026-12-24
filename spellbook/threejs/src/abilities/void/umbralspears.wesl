// Umbral Spears' blades (after threejs-vfx's UmbralSpearsAbility.js, createUmbralMaterial): no
// diffuse, no specular and no glow except a rim. A black metal scatters nothing and reflects
// nothing, so the rim carries the whole read: a thin line at the silhouette (a tight fresnel
// with a wider copy of itself taken back off), stronger on the face turned from the sun and
// toward the tip, pitted by grain, and rolled off under a ceiling so bloom can't smear it.
//
// Per vertex: a growth field's inputs (see vfx/growth_field.wesl).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow_units, light_dir, flat_normal, view_dir};
import z3d_pack_spellbook::vfx::growth_field::{grow_place, grow_front, grow_disrupt};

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
    // On the unit spear: y is 0 at the base, 1 at the tip.
    @location(1) local: vec3<f32>,
    // In cast space (the floor at 0), as the reference's grain reads it.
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
    o.clip = view.clip_from_world * vec4<f32>(grow_front(o.world, view.world_position), 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = flat_normal(in.world);
    let ndv = clamp(dot(n, view_dir(in.world)), 0.0, 1.0);

    // A line, not a wash: taking a wider, softer copy of the same fresnel back off pushes the
    // band out to the very edge of the silhouette.
    let wide = pow(1.0 - ndv, max(u_rim_power() * 0.45, 0.05));
    var rim = clamp(pow(1.0 - ndv, u_rim_power()) - u_rim_inner() * wide, 0.0, 1.0);

    // Brightest on the side the sun is not: the lit face is the one that stays black.
    let away = clamp(0.5 - 0.5 * dot(n, light_dir()), 0.0, 1.0);
    rim *= mix(1.0, away, u_rim_shadow_bias());

    // Toward the tip, along each spear's own axis.
    rim *= mix(1.0, clamp(in.local.y, 0.0, 1.0), u_rim_tip());

    // Pitted in the world, so neighbouring spears are cut from one block of darkness.
    let pit = fbm3(in.grow_world * u_rim_grain_scale() + in.seed * 7.0) * 0.5 + 0.5;
    rim *= mix(1.0, pit, u_rim_grain());

    var light = u_color_rim() * rim * (u_rim_gain() + u_impact_rim());
    light += u_color_birth() * in.birth * u_birth_rim() * (0.25 + 0.75 * rim);

    // The ceiling: it levels off at `rim_ceiling` and leaves the bottom of the range alone.
    light = light / (1.0 + light / max(u_rim_ceiling(), 1e-3));

    var s = surface_new();
    // A metal's colour is all it reflects: almost nothing.
    s.color = u_color_body();
    s.normal = n;
    s.roughness = 0.95;
    s.metallic = 1.0;
    s.emissive = light;
    s = grow_disrupt(s, in.world, in.clip.xy, u_disrupt_region(), u_disrupt_power(), u_disrupt_shard());
    s.emissive = glow_units(s.emissive);
    return shade(s, in.world, in.clip);
}
