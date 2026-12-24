// The floor under a curtain (after the floor companion of threejs-vfx's Curtain.js): one quad
// that goes wet and reflective, takes a pool under each sheet (the wet patch under rain, the
// disc of light a shaft lands in) and expanding impact rings. Premultiplied, so one pass can
// darken the floor and add light to it.
//
// Per vertex: uv the quad (its extent is `floor_size` metres about the curtain's anchor).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::env_reflect;
import z3d_pack_spellbook::shaders::noise::{fbm3, hash13, hash21};
import z3d_pack_spellbook::shaders::common::{glow, soft, light_dir};
import z3d_pack_spellbook::vfx::curtain_layout::sheet_frame;

// The most sheets the floor lays pools under.
const FLOOR_SHEETS: i32 = 32;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // Metres from the anchor, in the floor's plane.
    @location(1) local: vec2<f32>,
    @location(2) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let ext = (v.uv - 0.5) * u_floor_size();
    var o: Out;
    o.local = ext;
    // A hair above the ground.
    o.world = u_anchor() + u_axis_x() * ext.x + u_axis_z() * ext.y + u_axis_y() * 0.012 + vec3<f32>(0.0, floor_height(), 0.0);
    let mv = view.view_from_world * vec4<f32>(o.world, 1.0);
    o.view_depth = -mv.z;
    o.clip = view.clip_from_view * mv;
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // In cast space, as the sheets' layout is.
    let here = in.world - vec3<f32>(0.0, floor_height(), 0.0);

    // The sheen: a fresnel reflection on a surface rippled by slow noise.
    let sc = max(u_sheen_rough(), 0.02);
    let e = 0.4 / sc;
    let t = time() * u_sheen_speed();
    let n0 = fbm3(vec3<f32>(in.local * sc, t));
    let nx = fbm3(vec3<f32>((in.local + vec2<f32>(e, 0.0)) * sc, t));
    let nz = fbm3(vec3<f32>((in.local + vec2<f32>(0.0, e)) * sc, t));
    let n_local = normalize(vec3<f32>(-(nx - n0) / e, 1.0, -(nz - n0) / e) * vec3<f32>(u_wet(), 1.0, u_wet()));
    let n = normalize(u_axis_x() * n_local.x + u_axis_y() * n_local.y + u_axis_z() * n_local.z);

    let v = normalize(view.world_position - in.world);
    let ndv = clamp(dot(n, v), 0.0, 1.0);
    let fres = clamp((0.02 + 0.98 * pow(1.0 - ndv, 5.0)) * u_fresnel(), 0.0, 1.0);

    let refl = reflect(-v, n);
    // The reference's sky picture: the stand-in sky, soft (the sun's glint is the next line).
    let sky = env_reflect(refl, 1.0);
    let glint = pow(max(dot(refl, light_dir()), 0.0), 90.0);

    // The pools: a falloff around each sheet's footprint, a segment as long as the sheet.
    var pool = 0.0;
    if (u_pool() > 0.001) {
        for (var i = 0; i < FLOOR_SHEETS; i++) {
            if (f32(i) >= u_count()) {
                break;
            }
            var jitter = u_sheet_jitter(u32(i / 4));
            let frame = sheet_frame(f32(i), u_sheet_dice(u32(i)), jitter[i % 4], u_anchor(), u_axis_x(), u_axis_y(), u_axis_z(), u_layout(), u_count(), u_spacing(), u_radius(), u_scatter());
            let rel = here - frame[0];
            var a = dot(rel, frame[1]);
            let half_len = u_sheet_half() * clamp(u_pool_length(), 0.0, 2.0);
            a -= clamp(a, -half_len, half_len);
            let b = dot(rel, frame[2]);
            let d = length(vec2<f32>(a, b));
            pool = max(pool, 1.0 - smoothstep(max(u_pool_width() - u_pool_soft(), 0.0), u_pool_width(), d));
        }
        pool *= clamp(u_pool(), 0.0, 1.0);
    }

    // The rings: each cell of a hashed lattice holds one expanding ring at its own age.
    var ring = 0.0;
    if (u_rings() > 0.001) {
        let g = in.local * max(u_ring_scale(), 0.05);
        let id = floor(g);
        let fr = fract(g) - 0.5;
        let cell_size = 1.0 / max(u_ring_scale(), 0.05);
        let hcell = hash13(vec3<f32>(id, 3.7));
        let off = (hash21(hcell * 71.3) - 0.5) * 0.7;
        let d = length(fr - off) * cell_size;
        let age = fract(time() / max(u_ring_period(), 0.05) + hcell);
        let r = age * u_ring_radius();
        ring = exp(-abs(d - r) / max(u_ring_width(), 1e-3)) * (1.0 - age) * u_rings();
    }

    let edge = 1.0 - smoothstep(1.0 - max(u_floor_fade(), 1e-3), 1.0, length(in.local) / max(u_floor_size() * 0.5, 1e-3));

    // Wet stone is darker: a dark colour with real coverage takes light away from the floor.
    let wet = clamp(u_wet() * (0.35 + 0.65 * pool), 0.0, 1.0) * edge;
    var alpha = clamp(wet * u_wet_dark(), 0.0, 1.0) * u_floor_opacity();

    var emissive = (sky * u_sheen() + u_color_wet() * glint * u_sheen()) * fres * wet;
    emissive += u_color_pool() * pool * edge * u_floor_opacity();
    emissive += u_color_ring() * ring * edge * u_floor_opacity();
    emissive *= u_global_glow() * mix(0.7, 1.0, u_shader_intensity());

    let fade = soft(in.clip, in.view_depth, 0.25) * fx.globals.z;
    alpha *= fade;
    emissive *= fade;

    if (alpha < 0.002 && max(emissive.r, max(emissive.g, emissive.b)) < 0.002) {
        discard;
    }
    return vec4<f32>(glow(u_color_wet() * alpha + emissive), alpha);
}
