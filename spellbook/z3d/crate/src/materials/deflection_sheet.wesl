// The sheet a jet throws where it lands (after threejs-vfx's DeflectionSheetMaterial.js). The
// jet's in-plane momentum spreads round the contact point by the Poisson kernel
// q(phi) = (1 - k²) / (1 + k² - 2k cos phi), which keeps mass and in-plane momentum: uniform at
// k = 0 (straight down), a narrow forward sheet as k nears 1. The reversed normal momentum lifts
// a crown. The sheet thins as q / r, the same flux over a growing circumference, and its edge
// collects into a bright rim that breaks into ligaments.
//
// The mesh is the beam tube's grid: position.x is the distance out as a share of that
// bearing's reach, position.y the bearing (the seam directly upstream, at phi = pi).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::snoise;
import z3d_pack_spellbook::shaders::common::{glow, soft, light_dir};

const SHEET_TAU: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // 0 at the contact point, 1 at the rim.
    @location(0) s: f32,
    // The density at this bearing, mean 1.
    @location(1) q: f32,
    // Metres from the contact point.
    @location(2) r: f32,
    @location(3) normal: vec3<f32>,
    @location(4) view_w: vec3<f32>,
    @location(5) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let s = v.position.x;
    let phi = (v.position.y - 0.5) * SHEET_TAU;

    // The Poisson kernel, mean 1, so u_reach() is the average bearing's reach at any k.
    let k = clamp(u_k(), 0.0, 0.985);
    let q = (1.0 - k * k) / max(1.0 + k * k - 2.0 * k * cos(phi), 1e-4);
    o.q = q;

    // Ligaments on the rim: one periodic term and one hashed.
    var fingers = sin(phi * max(u_fingers(), 1.0) + u_age() * u_finger_speed() + u_seed() * 7.0) * 0.5 + 0.5;
    fingers = mix(fingers, snoise(vec3<f32>(cos(phi), sin(phi), u_age() * 0.35) * u_finger_scale() + u_seed()), 0.55);
    let reach = u_reach() * pow(max(q, 1e-4), u_fan_power()) * (1.0 - u_finger_depth() * fingers) * u_open();

    let r = reach * s;
    let in_plane = u_axis() * cos(phi) + u_binormal() * sin(phi);

    // The crown: zero at the contact point and where the rim lands, scaled by the normal
    // momentum the reflection handed back.
    let fall = max(u_crown_fall(), 0.05);
    let shoulder = pow(max(1.0 - s, 0.0), fall);
    var lift = 4.0 * u_crown() * reach * s * shoulder;
    lift += u_ripple() * snoise(vec3<f32>(r * u_ripple_scale(), phi * 2.0, u_age() * u_ripple_speed())) * s;

    let local = u_contact() + in_plane * r + u_normal() * lift;
    let world = local + vec3<f32>(0.0, floor_height(), 0.0);

    // The crown's slope, so the sheet is lit as a surface.
    let slope = 4.0 * u_crown() * (shoulder - fall * s * pow(max(1.0 - s, 1e-3), fall - 1.0));
    o.normal = normalize(u_normal() - in_plane * slope);

    o.s = s;
    o.r = r;
    o.view_w = view.world_position - world;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let v = normalize(in.view_w);
    let ndv = clamp(abs(dot(n, v)), 0.0, 1.0);

    // Mass conservation: the same flux over a circumference that grows with r.
    let thickness = in.q / (1.0 + in.r / max(u_thin(), 0.02));

    let rim = smoothstep(1.0 - clamp(u_rim_width(), 0.01, 1.0), 1.0, in.s);
    let fres = pow(1.0 - ndv, max(u_fresnel(), 0.1));

    var colour = mix(u_color_thin(), u_color_sheet(), clamp(thickness, 0.0, 1.0));
    colour = mix(colour, u_color_rim(), rim);
    colour += u_color_spray() * fres * 0.35;

    let h = normalize(light_dir() + v);
    colour += u_color_spray() * pow(max(dot(n, h), 0.0), max(u_gloss(), 1.0)) * u_specular();

    var alpha = clamp(thickness * u_body() + rim * u_rim_gain() + fres * 0.2, 0.0, 1.0);
    // No hard disc at the contact point, where the jet's own barrel stands.
    alpha *= smoothstep(0.0, 0.08, in.s);
    alpha *= u_opacity() * u_fade();
    if (alpha < 0.004) {
        discard;
    }

    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    colour *= u_glow() * u_global_glow();
    return vec4<f32>(glow(clamp(colour, vec3<f32>(0.0), vec3<f32>(32.0))) * alpha * fx.globals.z, 0.0);
}
