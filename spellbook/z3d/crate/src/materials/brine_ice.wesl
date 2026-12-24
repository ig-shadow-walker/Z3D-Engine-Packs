// Brine ice (the reference's BrineIceMaterial.js): Brinelock's frozen splash. A thin column of
// water caught mid-flight: milky with air at the foot and glass at the tip (keyed off the unit
// shape's own height, so it follows each finger however it is scaled and leaned), bright looking
// down its axis, split along its length by expansion seams taken from one world-space field (so
// a crown looks cracked out of one body of brine), and a hard flash of light as it locks (the
// growth field's birth flash read forwards).
//
// Per vertex: a growth field's inputs (see vfx/growth_field.wesl). Shaded flat.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{fbm3, snoise};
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
    // In cast space (the floor at 0), as the reference's seams and glints read it.
    @location(1) grow_world: vec3<f32>,
    // 0 at the foot, 1 at the tip of the unit finger.
    @location(2) local_y: f32,
    @location(3) seed: f32,
    @location(4) birth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let placed = grow_place(v.l.xyz, v.a, v.q, v.b);
    var o: Out;
    o.grow_world = placed;
    o.local_y = v.l.y;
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

    // Down the barrel: bright where the view runs along the column, nearly gone across it.
    let pipe = pow(ndv, u_pipe_power()) * u_pipe();
    let fres = pow(1.0 - ndv, u_fresnel_power()) * u_fresnel();

    // Base to tip: entrained air at the foot, glass at the bead.
    let clear = pow(clamp(in.local_y, 0.0, 1.0), u_aerate_power());
    let milk = (1.0 - clear) * u_aerate();

    // The expansion seams, in the world and squashed vertically.
    let q = vec3<f32>(in.grow_world.x * u_seam_scale(), in.grow_world.y * u_seam_scale() / max(u_seam_stretch(), 0.05), in.grow_world.z * u_seam_scale());
    let field = fbm3(q + in.seed * 0.31);
    var seam = 1.0 - smoothstep(0.0, max(u_seam_width(), 1e-3), abs(field));
    // Seams only read in the clear part of the body.
    seam *= clear;

    // Pinpoints, crawling slowly in the world.
    var glint = snoise(in.grow_world * u_glint_scale() + vec3<f32>(0.0, time() * u_glint_speed(), 0.0) + in.seed * 13.0);
    glint = pow(clamp(glint, 0.0, 1.0), 12.0);

    var body = mix(u_color_ice(), u_color_aerated(), clamp(milk, 0.0, 1.0));
    body = mix(body, u_color_seam(), clamp(seam * 0.55, 0.0, 1.0));

    var glow = u_color_ice() * pipe * u_translucency();
    glow += u_color_seam() * seam * u_seam_glow();
    glow += u_color_ice() * fres * 0.4;
    glow += u_color_seam() * glint * u_glint();
    // The lock: the birth flash is 1 on the frame this finger was set off.
    glow += u_color_flash() * pow(clamp(in.birth, 0.0, 1.0), u_flash_power()) * u_flash_glow();
    glow *= u_glow();
    // The Reinhard ceiling the other ice materials carry.
    glow /= 1.0 + glow * 0.22;

    // Clear glass hides nothing face on: the milky foot and the seams carry the opacity.
    let solid = clamp(milk + seam * 0.5 + pow(1.0 - ndv, 1.6) * u_depth_tint(), 0.0, 1.0);

    var s = surface_new();
    s.color = body;
    s.alpha = clamp(u_opacity() * (0.22 + 0.78 * solid), 0.0, 1.0);
    s.normal = n;
    s.roughness = u_roughness();
    s.metallic = 0.0;
    s.emissive = glow;
    // The scene hooks' disruption, behind the growth fields' switch (off, as the reference draws it).
    s = grow_disrupt(s, in.world, in.clip.xy, u_disrupt_region(), u_disrupt_power(), u_disrupt_shard());
    s.emissive = glow_units(s.emissive);
    return shade(s, in.world, in.clip);
}
