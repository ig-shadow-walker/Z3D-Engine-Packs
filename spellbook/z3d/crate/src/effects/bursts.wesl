// Bursts (after threejs-vfx's BurstSphere.js): an expanding shell at an impact, its surface
// billowing with noise and dissolving away over its life. One shader, six looks (`u_mode()`):
// 0 fire, 1 water, 2 air, 3 earth, 4 frost, 5 storm.
//
// Per vertex: position on the unit sphere (its normal too).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::{fbm4, ridged, voronoi2};
import z3d_pack_spellbook::shaders::common::{glow, soft, fresnel_term, dissolve_mask, gradient4};

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal_w: vec3<f32>,
    @location(1) view_dir: vec3<f32>,
    @location(2) disp: f32,
    @location(3) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let normal = normalize(v.position);

    // Billowing surface: noise pushed along the normal, scrolling outward as the burst expands.
    let np = normal * (1.6 + u_age() * 1.4) + vec3<f32>(u_seed() * 13.0) - vec3<f32>(0.0, time() * 0.6, 0.0);
    let n = fbm4(np) * 0.6 + ridged(np * 1.3) * 0.4;
    let amount = u_displace() * (0.35 + u_age() * 0.9) * u_turbulence();
    let pos = v.position + normal * n * amount;

    var world = u_centre() + pos * u_scale();
    world.y += floor_height();

    var o: Out;
    o.disp = n;
    o.normal_w = normalize(normal * u_scale());
    o.view_dir = view.world_position - world;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let age = u_age();
    let seed = u_seed();
    let color_a = u_color_a();
    let color_b = u_color_b();
    let color_c = u_color_c();
    let normal_w = in.normal_w;

    let fres = fresnel_term(in.view_dir, normal_w, 2.2, 1.0) * u_fresnel();
    let heat = clamp(in.disp * 0.5 + 0.5, 0.0, 1.0);

    // The shell dissolves away over the burst's life.
    let dis = dissolve_mask(heat, age * 1.15 - 0.15, 0.3);

    var alpha = u_opacity();
    var color: vec3<f32>;
    let mode = u_mode();

    if (mode < 0.5) {
        // Fire.
        color = gradient4(color_a, color_b, color_c, color_c * 0.15, 1.0 - heat);
        color += dis.y * color_a * 3.0;
        alpha *= (1.0 - age) * (0.55 + fres * 0.8) * dis.x;
    } else if (mode < 1.5) {
        // Water: a splash dome with foam on its crests (the billowing noise is the foam mask).
        let crest_foam = smoothstep(0.5, 0.95, heat);
        let bubbles = smoothstep(0.55, 0.05, voronoi2(normal_w.xy * 11.0 + normal_w.z * 4.0 + seed).x);
        color = mix(color_a, color_b, heat * 0.85);
        color = mix(color, color_c * (0.75 + 0.5 * bubbles), crest_foam);
        color += color_c * fres * 0.9;
        alpha *= (1.0 - age) * (0.2 + fres * 0.85 + crest_foam * 0.8) * dis.x;
    } else if (mode < 2.5) {
        // Air: a thin pressure shell.
        color = mix(color_a, color_b, fres);
        alpha *= (1.0 - age) * fres * 0.85 * dis.x;
    } else if (mode < 3.5) {
        // Earth: a dense ball of dust.
        color = mix(color_a, color_b, heat * 0.8);
        alpha *= (1.0 - age) * (0.5 + heat * 0.4) * dis.x;
    } else if (mode < 4.5) {
        // Frost: freezing vapour that goes glassy in plates and stays clear between them, so
        // the shell tears apart as it expands.
        let plates = smoothstep(0.42, 0.95, heat);
        let rime = smoothstep(0.55, 0.05, voronoi2(normal_w.xy * 9.0 + normal_w.z * 3.0 + seed).x);
        color = mix(color_a, color_b, heat * 0.9);
        color = mix(color, color_c * (0.7 + 0.6 * rime), plates);
        color += color_c * fres * 1.3;
        alpha *= (1.0 - age) * (0.16 + fres * 0.95 + plates * 0.7) * dis.x;
    } else {
        // Storm: ionised air. The shell stays empty; thin filaments race over it, plus the rim.
        let fil = ridged(normal_w * (5.0 + age * 7.0) + vec3<f32>(seed * 9.0) + vec3<f32>(0.0, time() * 3.4, 0.0));
        let arcs = smoothstep(0.80, 0.97, fil) * (1.0 - age * 0.6);
        let rim = pow(fres, 1.6);
        color = mix(color_a, color_b, heat * 0.5);
        color = mix(color, color_c, arcs);
        color += color_c * rim * 1.2 + color_c * arcs * 2.4;
        alpha *= (1.0 - age) * (rim * 0.55 + arcs * 0.9) * dis.x;
    }

    alpha = clamp(alpha, 0.0, 1.0);
    alpha *= soft(in.clip, in.view_depth, 0.6);
    if (alpha < 0.004) {
        discard;
    }

    color *= u_intensity() * u_global_glow() * mix(0.7, 1.0, u_shader_intensity());
    return vec4<f32>(glow(color) * alpha, 0.0);
}
