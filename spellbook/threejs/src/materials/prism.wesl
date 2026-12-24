// The prism (after threejs-vfx's PrismMaterial.js, the solid): a faceted bipyramid that disperses
// what it sees. Three refracted probes at three indices, one colour channel from each, so the
// fringes swing round with the room behind it; veins inside, in the solid's own space; a glow
// from inside while the lance strikes it; and a world-space fracture field that eats it.
//
// Per vertex: position on the unit bipyramid (equator radius 1 at y = 0, apexes at y = ±1).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::env_reflect;
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow, flat_normal, fresnel_term, dissolve_mask};

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // In cast space (the floor at 0), as the reference's fracture field reads it.
    @location(1) cast_world: vec3<f32>,
    @location(2) local: vec3<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    // The reference's model matrix: rotation times scale, then the solid's place.
    let p = v.position * u_scale();
    let placed = u_centre() + u_axis_x() * p.x + u_axis_y() * p.y + u_axis_z() * p.z;

    var o: Out;
    o.local = v.position;
    o.cast_world = placed;
    o.world = placed + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

// The two-picker room, under the probe.
fn sky(d: vec3<f32>) -> vec3<f32> {
    return mix(u_color_sky_down(), u_color_sky_up(), clamp(d.y * 0.5 + 0.5, 0.0, 1.0));
}

// What the prism sees down a ray.
fn probe(d: vec3<f32>) -> vec3<f32> {
    let lit = env_reflect(d, 0.0) * u_env_intensity();
    return mix(sky(d), lit, clamp(u_env_mix(), 0.0, 1.0));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // The face normal, turned towards the camera (the reference flips back faces).
    let n = flat_normal(in.world);
    let v = normalize(in.world - view.world_position);

    // The crack: a hole, cut before anything is shaded.
    let grain = fbm3(in.cast_world * max(u_crack_scale(), 0.01) + vec3<f32>(u_seed()));
    let broken = dissolve_mask(grain, u_crack(), max(u_crack_edge(), 1e-3));
    if (u_crack() > 0.001 && broken.x < 0.5) {
        discard;
    }

    // Three rays, three indices; total internal reflection falls back to the mirror ray.
    let eta = 1.0 / max(u_ior(), 1.0001);
    let mirror = reflect(v, n);
    var rr = refract(v, n, eta * (1.0 + u_dispersion()));
    var rg = refract(v, n, eta);
    var rb = refract(v, n, eta * (1.0 - u_dispersion()));
    if (dot(rr, rr) < 0.25) {
        rr = mirror;
    }
    if (dot(rg, rg) < 0.25) {
        rg = mirror;
    }
    if (dot(rb, rb) < 0.25) {
        rb = mirror;
    }

    let through = vec3<f32>(probe(rr).r, probe(rg).g, probe(rb).b);
    let reflected = probe(mirror);

    // Veins inside the body, in its own space so they tumble with it.
    let veins = fbm3(in.local * max(u_facet_scale(), 0.01) + vec3<f32>(0.0, time() * 0.15, u_seed()));
    let fres = fresnel_term(v, n, u_fresnel_power(), u_fresnel_scale());

    var color = through * u_color_body();
    color += reflected * fres;
    color += u_color_rim() * fres * fres;
    color += u_color_fire() * veins * u_facet();
    color += u_color_fire() * u_load() * u_load_glow();
    color += u_color_fire() * broken.y * u_crack_glow();
    color *= u_glow() * u_global_glow();

    // A soft ceiling: the terms all peak at grazing angles and stack.
    color = color / (1.0 + color * 0.16);

    var alpha = mix(u_opacity(), 1.0, clamp(fres, 0.0, 1.0)) * u_fade();
    alpha = max(alpha, broken.y * u_fade());
    if (alpha < 0.004) {
        discard;
    }
    return vec4<f32>(glow(color), alpha * fx.globals.z);
}
