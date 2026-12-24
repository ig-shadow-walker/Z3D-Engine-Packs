// A hailstone (the reference's HailMaterial.js): clear ice with a cloudy core, lit by the scene.
// On top of the standard shading: the milk welded into the stone (sampled in its own space, so
// it tumbles with it), a fresnel edge, hashed glints, and light on the facets that face the fall.
//
// Per vertex: a Projectile body's inputs (see vfx/projectile.rs).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{fbm3, hash13};
import z3d_pack_spellbook::shaders::common::{glow_units, flat_normal, view_dir};

struct Vertex {
    @location(0) position: vec3<f32>,
    // xyz: the vertex on the unit stone, w: the stone's seed.
    @location(2) local: vec4<f32>,
    // xyz: its normal in the world, w: the stone's flight.
    @location(3) normal: vec4<f32>,
    // x: the birth flash.
    @location(4) life: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) local: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) seed: f32,
    @location(4) flash: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.local = v.local.xyz;
    o.seed = v.local.w;
    o.normal = v.normal.xyz;
    o.flash = v.life.x;
    o.world = v.position + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // Faceted, like the crystals.
    let n = flat_normal(in.world);
    let ndv = clamp(dot(n, view_dir(in.world)), 0.0, 1.0);
    let rim = pow(1.0 - ndv, max(u_rim_power(), 0.05));

    // The cloudy core, welded into the stone.
    let cloud = fbm3(in.local * u_milk_scale() + in.seed * 23.0) * 0.5 + 0.5;
    var body = mix(u_color_ice(), u_color_milk(), smoothstep(0.35, 0.85, cloud) * u_milk());

    // Every flat face its own shade: its normal on the unit stone is constant across it.
    let face_n = normalize(cross(dpdx(in.local), dpdy(in.local)));
    body *= 1.0 + (hash13(face_n * 41.0 + in.seed) - 0.5) * u_facet_tint();

    // Cut faces sit closer to the centre than the lumps do: radius doubles as a cavity term.
    body *= mix(0.82, 1.06, smoothstep(0.55, 1.0, length(in.local)));

    // What glows: edges and specks, nothing else.
    var light = u_color_rim() * rim * u_rim();

    // Specks hashed on the stone, not smoothed: it catches the sun on a few facets at a time.
    var speck = hash13(floor(in.local * u_glint_scale()) + in.seed * 7.0);
    speck = pow(clamp(speck, 0.0, 1.0), 9.0) * (0.6 + 0.4 * sin(time() * 11.0 + in.seed * 30.0));
    light += u_color_glint() * speck * u_glint() * ndv;

    // The facets that point down the fall. The reference turns the normal by the stone's whole
    // matrix, stretch included, which leans it towards the long axis; the body's normal here is
    // the true one (divided by the stretch), so it is leaned back by stretch squared along the
    // long axis, taken as the mean heading (the stones lie on it at the shipped stoneAlign).
    let k = max(u_stretch(), 0.01);
    let n0 = normalize(in.normal);
    let lean = normalize(n0 + (k * k - 1.0) * dot(n0, u_heading()) * u_heading());
    let lead = pow(clamp(dot(lean, -u_heading()), 0.0, 1.0), max(u_lead_sharp(), 0.05));
    light += u_color_glint() * lead * u_lead();

    // The birth pop, so a stone entering the frame is not a hard cut.
    light += u_color_glint() * in.flash * 1.5;

    light *= u_glow();
    // A soft ceiling: the terms stack.
    light = light / (1.0 + light * 0.25);

    var s = surface_new();
    s.color = body;
    s.normal = n;
    s.roughness = u_roughness();
    s.metallic = 0.0;
    s.emissive = glow_units(light);
    return shade(s, in.world, in.clip);
}
