// Bark on the vine (after threejs-vfx's VineBarkMaterial.js): a lit solid swept along the tube's
// curve on the CPU each frame. The surface is painted in stem coordinates, not world space, so
// it doesn't slide when the vine recoils: metres from the root along the stem, and (cos, sin) of
// the angle round the section (an angle would wrap and leave a seam). Ridges run the stem's
// length because the noise's frequency round it is an order above the one along it.
//
// Sap glows in the grooves, pulsing up the stem; a wet highlight lies along the top of the
// curve (the world normal's y, not a fresnel rim), broken up by a crawling speck field.
//
// Per vertex: position = where it is in cast space, a = (outward normal, metres from the root),
// b = (cos, sin of the angle round the section, 0, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{snoise, fbm3, ridged};
import z3d_pack_spellbook::shaders::common::glow_units;

const BARK_PI2: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) along: f32,
    @location(3) ring: vec2<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.world = v.position + vec3<f32>(0.0, floor_height(), 0.0);
    o.normal = v.a.xyz;
    o.along = v.a.w;
    o.ring = v.b.xy;
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

// 0 on a ridge, 1 at the bottom of a groove.
fn bark_groove(ring: vec2<f32>, along: f32) -> f32 {
    let r = ridged(vec3<f32>(ring * u_ridge_bands(), along * u_ridge_scale()));
    return clamp(smoothstep(0.42, 0.92, r), 0.0, 1.0);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let groove = bark_groove(in.ring, in.along);

    // Fibrous grain over the grooves, at a higher frequency.
    let grain = fbm3(vec3<f32>(in.ring * u_grain_bands(), in.along * u_grain_scale())) * 0.5 + 0.5;

    var body = mix(u_color_bark(), u_color_deep(), groove * u_depth());
    body = mix(body, u_color_deep(), grain * u_grain() * 0.5);
    body = mix(body, u_color_wither(), clamp(u_wither(), 0.0, 1.0));

    // Sap in the grooves, a travelling wave pushed towards the tip.
    let wave = 0.5 + 0.5 * sin((in.along * u_sap_pulse_scale() - time() * u_sap_pulse_speed() * u_sap_pulse_scale()) * BARK_PI2);
    let sap = groove * mix(1.0, wave, clamp(u_sap_pulse(), 0.0, 1.0));

    // The wet highlight: the top of the curve, not the silhouette.
    let up = clamp(n.y, 0.0, 1.0);
    var wet = pow(up, max(u_sheen_power(), 0.05));
    let speck = snoise(vec3<f32>(in.ring * u_glisten_scale(), in.along * u_glisten_scale() - time() * u_glisten_speed() * u_glisten_scale()));
    wet *= mix(1.0, smoothstep(0.15, 0.85, speck * 0.5 + 0.5), clamp(u_glisten(), 0.0, 1.0));

    var glow = u_color_sap() * sap * u_sap_glow();
    glow += u_color_sheen() * wet * u_sheen();
    // Withered bark stops glowing before it goes.
    glow *= 1.0 - clamp(u_wither(), 0.0, 1.0);
    glow /= 1.0 + glow * 0.3;

    var s = surface_new();
    s.color = body;
    s.alpha = u_opacity();
    s.normal = n;
    s.roughness = mix(u_rough(), u_rough_wet(), groove);
    s.metallic = 0.0;
    s.emissive = glow_units(glow);
    return shade(s, in.world, in.clip);
}
