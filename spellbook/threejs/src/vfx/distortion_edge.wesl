// The bright hairline at a BLADE refraction emitter's cutting edge (after threejs-vfx's
// vfx/Distortion.js): drawn into the scene itself, on the blade's own quad, so the cut reads
// where the scene behind it is flat.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_pack_spellbook::shaders::common::glow;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// The quad's local +X in the world (u_facing(): 0 facing the camera, 1 upright, 2 flat on the
// floor, 3 the axes given).
fn edge_axis_x() -> vec3<f32> {
    let facing = u_facing();
    let cam_right = vec3<f32>(view.view_from_world[0][0], view.view_from_world[1][0], view.view_from_world[2][0]);
    if (facing < 0.5) {
        return cam_right;
    }
    if (facing < 1.5) {
        let up = vec3<f32>(0.0, 1.0, 0.0);
        let planar = cam_right - up * dot(cam_right, up);
        if (length(planar) > 1e-4) {
            return normalize(planar);
        }
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    if (facing < 2.5) {
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    return u_axis_x();
}

fn edge_axis_y() -> vec3<f32> {
    let facing = u_facing();
    if (facing < 0.5) {
        return vec3<f32>(view.view_from_world[0][1], view.view_from_world[1][1], view.view_from_world[2][1]);
    }
    if (facing < 1.5) {
        return vec3<f32>(0.0, 1.0, 0.0);
    }
    if (facing < 2.5) {
        return vec3<f32>(0.0, 0.0, 1.0);
    }
    return u_axis_y();
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.uv = v.uv;
    let ext = (v.uv - u_pivot()) * u_size();
    let world = u_anchor() + edge_axis_x() * ext.x + edge_axis_y() * ext.y + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let along = in.uv.x;
    let across = 1.0 - in.uv.y;
    let line = exp(-across / max(u_edge() * 0.35, 1e-4));
    let ends = smoothstep(0.0, 0.03, along) * (1.0 - smoothstep(u_cut() - 0.05, u_cut(), along));
    let a = line * ends * u_opacity();
    if (a < 0.002) {
        discard;
    }
    return vec4<f32>(glow(u_color_edge() * u_edge_glow() * u_global_glow() * a) * a, 0.0);
}
