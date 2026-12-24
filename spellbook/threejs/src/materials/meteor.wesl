// Burning rock, the meteor and the chunks it breaks into (after threejs-vfx's MeteorMaterial.js,
// a patched flat-shaded MeshStandardMaterial): lava seams at the zero crossings of an fbm field
// in the rock's own space, charred lips either side, a heat sheath and leading-face heat that
// grow with the charge, and per-rock cooling.
//
// Per vertex: position = where it is in cast space (the rocks are placed on the CPU), a = (the
// vertex on the unit rock xyz, the rock's seed), b = (the rock's heat, 0, 0, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{fbm3, snoise, hash13};
import z3d_pack_spellbook::shaders::common::{glow_units, flat_normal};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) local: vec3<f32>,
    @location(2) seed: f32,
    @location(3) heat: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.local = v.a.xyz;
    o.seed = v.a.w;
    o.heat = v.b.x;
    o.world = v.position + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = flat_normal(in.world);
    let ndv = clamp(dot(n, normalize(view.world_position - in.world)), 0.0, 1.0);
    let rim = pow(1.0 - ndv, 2.2);

    // The seam as a cross-section: the open gap, a wider charred lip, and the white-hot core.
    let p = in.local * u_crack_scale() + in.seed * 19.0;
    let f1 = fbm3(p);
    let f2 = fbm3(p * 2.7 + 11.3);

    // The charge prises the seams open as the meteor heats up.
    let width = max(0.004, u_crack_width() * (1.0 + u_charge() * 0.8));
    let dist = min(abs(f1), abs(f2) / max(u_crack_branches(), 0.05));

    let fissure = 1.0 - smoothstep(width * 0.35, width, dist);
    let lip = 1.0 - smoothstep(width, width * 2.0, dist);
    let core = 1.0 - smoothstep(0.0, width * 0.45, dist);

    // Brightness crawls along the inside of a seam.
    let pulse = snoise(in.local * 4.0 + vec3<f32>(0.0, time() * u_flow_speed(), 0.0) + in.seed * 7.0);
    let flow = mix(1.0, 0.45 + 0.75 * (pulse * 0.5 + 0.5), u_flow());

    // The rock itself.
    let mottle = fbm3(in.local * u_rock_scale() + in.seed * 31.0) * 0.5 + 0.5;
    var rock = mix(u_color_rock(), u_color_char(), smoothstep(0.3, 0.85, mottle));

    // Each flat face its own shade: the face's normal in the rock's own space, hashed.
    let face_n = normalize(cross(dpdx(in.local), dpdy(in.local)));
    let facet = hash13(face_n * 37.0 + in.seed + 0.5);
    rock *= 1.0 + (facet - 0.5) * u_facet_tint();

    // Craters and cut faces sit closer to the centre: radius doubles as a cavity term.
    let cavity = smoothstep(0.55, 1.0, length(in.local));
    rock *= mix(1.0 - u_cavity(), 1.0, cavity);

    // Charred around every seam, and gone inside one.
    rock = mix(rock, u_color_char(), lip * u_soot());
    rock *= 1.0 - fissure * 0.92;

    // Hard lighting contrast across the facets.
    rock *= mix(0.55, 1.15, ndv);

    // Only the gap emits, and only its middle runs white.
    let heat = fissure * flow * in.heat;
    var light = mix(u_color_crack(), u_color_hot(), core * core) * heat * u_crack_glow();

    // A heat sheath around the silhouette and compression heat on the leading facets, both
    // squared against the charge.
    let charge2 = u_charge() * u_charge();
    light += u_color_crack() * rim * u_rim_heat() * in.heat * charge2;
    let lead = pow(clamp(dot(n, u_heading()), 0.0, 1.0), u_lead_sharp());
    light += u_color_hot() * lead * u_lead() * in.heat * charge2;

    light *= u_glow();
    // The reference's soft ceiling, so stacked terms don't run away.
    light /= 1.0 + light * 0.22;

    var s = surface_new();
    s.color = rock;
    s.normal = n;
    s.roughness = 0.94;
    s.metallic = 0.0;
    s.emissive = glow_units(light);
    return shade(s, in.world, in.clip);
}
