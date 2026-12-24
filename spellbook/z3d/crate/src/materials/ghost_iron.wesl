// Ghost iron, the metal a soul chain is forged from (after threejs-vfx's GhostIronMaterial.js):
// pitted cast iron under the scene's lights, a cold rim, and a glow that lives on the inside wall
// of each ring. A link that has broken free burns hot, then fades over the back half of its fall.
//
// Per vertex: position = the vertex on one link (its own frame), a = (its normal there, the
// cosine of its angle round the bar against the ring's outward direction), b, c, d = the link's
// three axes with its position in w (cast space), e = (station 0..1 along the chain, the link's
// dice, its break: -1 while threaded, else 0..1 through its fall, -).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::ridged;
import z3d_pack_spellbook::shaders::common::glow_units;

const PI2: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
    @location(4) c: vec4<f32>,
    @location(5) d: vec4<f32>,
    @location(6) e: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) local: vec3<f32>,
    @location(3) section: f32,
    @location(4) station: f32,
    @location(5) seed: f32,
    @location(6) broke: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let p = v.position;
    let placed = v.b.xyz * p.x + v.c.xyz * p.y + v.d.xyz * p.z + vec3<f32>(v.b.w, v.c.w, v.d.w);
    let n = v.b.xyz * v.a.x + v.c.xyz * v.a.y + v.d.xyz * v.a.z;

    var o: Out;
    o.normal = n / max(length(n), 1e-6);
    o.local = p;
    o.section = v.a.w;
    o.station = v.e.x;
    o.seed = v.e.y;
    o.broke = v.e.z;
    o.world = placed + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

// Casting pits, in the link's own space and offset by its dice, so neither swims as it moves.
fn iron_pit(local: vec3<f32>, seed: f32) -> f32 {
    return clamp(smoothstep(0.4, 0.95, ridged(local * u_pit_scale() + seed * 31.0)), 0.0, 1.0);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let pit = iron_pit(in.local, in.seed);
    let v = normalize(view.world_position - in.world);
    // Both faces are drawn; the back faces get the turned normal, as a double-sided material's.
    var n = normalize(in.normal);
    if (dot(n, v) < 0.0) {
        n = -n;
    }
    let ndv = clamp(dot(n, v), 0.0, 1.0);

    // Inside the hole, not on the silhouette.
    let inner = pow(clamp(-in.section, 0.0, 1.0), max(u_soul_inner(), 0.05));
    let pulse = 0.5 + 0.5 * sin((in.station * u_pulse_scale() - time() * u_pulse_speed()) * PI2);
    let soul = inner * mix(1.0, pulse, clamp(u_soul_pulse(), 0.0, 1.0));

    let rim = pow(1.0 - ndv, max(u_rim_power(), 0.05)) * u_rim();

    // -1 while threaded; hottest the frame a link lets go, cooling as it falls.
    let broken = step(0.0, in.broke);
    let hot = broken * exp(-5.0 * max(in.broke, 0.0));

    var glow = u_color_soul() * soul * u_soul_glow();
    glow += u_color_ghost() * rim;
    glow += u_color_break() * hot * u_break_glow();
    glow /= 1.0 + glow * 0.26;

    var s = surface_new();
    s.color = mix(u_color_iron(), u_color_iron_deep(), pit * u_pit());
    s.alpha = clamp(u_opacity() * (1.0 - broken * smoothstep(0.55, 1.0, max(in.broke, 0.0))), 0.0, 1.0);
    s.normal = n;
    s.roughness = clamp(u_roughness() + pit * u_pit() * 0.45, 0.03, 1.0);
    s.metallic = u_metalness();
    s.emissive = glow_units(glow);
    return shade(s, in.world, in.clip);
}
