// Glacier (after threejs-vfx's GlacierMaterial.js): ice you look through, lit from inside. Almost
// nothing is diffuse: a dispersive edge (the fresnel taken at three exponents, one a colour
// channel), light piped up the long faces to an incandescent tip, flow lines running the blade's
// length, and a reflection of the sky with a tight sun lobe. A blade crystallises upward behind a
// ragged freeze front, and dies by losing plates and wedges one at a time.
//
// Per vertex: position on the unit crystal (base on y = 0, tip at y = 1);
// a = (where the blade stands, its seed); q = its lean and turn, a quaternion;
// b = (its radius, its height, its birth flash 1..0, how far it has frozen 0..1);
// c.x = how far it has broken up 0..1.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::env_reflect;
import z3d_pack_spellbook::shaders::noise::{snoise01, ridged, voronoi2, hash13};
import z3d_pack_spellbook::shaders::common::{glow, flat_normal, view_dir, light_dir};

const TAU: f32 = 6.28318530718;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) q: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) c: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // On the unit crystal.
    @location(1) local: vec3<f32>,
    // The blade's own axis, in the world.
    @location(2) axis: vec3<f32>,
    @location(3) seed: f32,
    @location(4) birth: f32,
    @location(5) grow: f32,
    @location(6) shatter: f32,
}

fn quat_turn(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

@vertex
fn vertex(v: Vertex) -> Out {
    let placed = v.a.xyz + quat_turn(v.q, v.position * vec3<f32>(v.b.x, v.b.y, v.b.x));

    var o: Out;
    o.local = v.position;
    o.axis = normalize(quat_turn(v.q, vec3<f32>(0.0, 1.0, 0.0)));
    o.seed = v.a.w;
    o.birth = v.b.z;
    o.grow = v.b.w;
    o.shatter = v.c.x;
    o.world = placed + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // The facet's own normal, turned to the camera: the far wall of a blade is half of what is
    // seen through the near one.
    let n = flat_normal(in.world);
    let v = view_dir(in.world);
    let axis = normalize(in.axis);

    let ndv = clamp(dot(n, v), 0.0, 1.0);
    let h = clamp(in.local.y, 0.0, 1.0);

    // The freeze front: everything above it doesn't exist yet. The roughness is added back on
    // before the noise is taken off, so a fully grown blade never cuts into itself.
    let ragged = snoise01(in.local * 5.0 + in.seed * 7.0) * u_front_rough();
    let front = in.grow * (1.0 + u_front_rough()) - ragged;
    if (h > front) {
        discard;
    }
    let freezing = smoothstep(front - u_front_width(), front, h) * (1.0 - smoothstep(0.985, 1.0, in.grow));

    // The shatter: plates and wedges leaving one at a time. Half a voronoi cell in the blade's
    // own space, half a hash of its flat face.
    var breaking = 0.0;
    if (in.shatter > 0.001) {
        let cell = voronoi2(in.local.xz * u_shatter_scale() + in.local.y * 4.0 + in.seed * 13.0);
        let facet = hash13(floor(n * 6.0) + in.seed * 3.0);
        let chunk = 0.55 * cell.y + 0.45 * facet;
        if (chunk < in.shatter) {
            discard;
        }
        breaking = smoothstep(in.shatter + u_shatter_edge(), in.shatter, chunk);
    }

    // The dispersive edge.
    let fres = pow(vec3<f32>(1.0 - ndv), vec3<f32>(u_edge_power() * (1.0 - u_dispersion() * 0.4), u_edge_power(), u_edge_power() * (1.0 + u_dispersion() * 0.55)));
    // Each facet takes its own place in the split.
    let prism = mix(u_color_prism_a(), u_color_prism_b(), hash13(floor(n * 7.0) + in.seed * 5.0));

    // Light piped up the blade to the point: the long faces, not the caps.
    let along = 1.0 - abs(dot(n, axis));
    var pipe = along * pow(h, u_tip_bias());
    let band = 0.5 + 0.5 * sin((h * u_bands() - time() * u_pulse_speed()) * TAU + in.seed * 5.0);
    pipe *= mix(0.6, 1.0, band * band);
    let tip = smoothstep(u_tip_start(), 1.0, h);

    // Flow lines running its length.
    var stria = ridged(vec3<f32>(in.local.xz * u_stria_scale(), in.local.y * u_stria_scale() * 0.3 + in.seed * 9.0));
    stria = smoothstep(0.7, 0.97, stria) * along;

    // The room it's standing in.
    let refl = reflect(-v, n);
    let env = env_reflect(refl, 0.0) * u_env_intensity();
    let sun = pow(max(dot(refl, light_dir()), 0.0), 90.0) * u_specular();

    var color = u_color_glass() * u_body() * (0.25 + 0.75 * ndv);
    color += prism * fres * u_edge_gain();
    color += u_color_edge() * fres.g * fres.g * u_edge_gain() * 0.5;
    color += u_color_core() * pipe * u_pipe();
    color += u_color_edge() * stria * u_stria();
    color += u_color_tip() * tip * u_tip_glow();
    color += env * (0.35 + 0.65 * fres.g) + u_color_edge() * sun;
    color += u_color_edge() * freezing * u_front_glow();
    color += u_color_core() * breaking * u_shatter_glow();
    color += u_color_core() * in.birth * u_birth_glow();
    color *= u_glow();

    // A soft ceiling: every term peaks at a grazing angle and they stack. This leaves anything
    // under about 1 alone and levels off at 1 / 0.16.
    color = color / (1.0 + color * 0.16);

    // Glass: thin and clear through the body, solid at the silhouette, the tip and any edge
    // that is freezing or breaking.
    var alpha = u_body() * 0.4 + fres.g * 1.25 + pipe * 0.45 + stria * 0.3 + tip * 0.55 + freezing + breaking;
    alpha = clamp(alpha, 0.0, 1.0) * u_opacity();
    if (alpha < 0.004) {
        discard;
    }

    return vec4<f32>(glow(color * u_global_glow()), alpha * fx.globals.z);
}
