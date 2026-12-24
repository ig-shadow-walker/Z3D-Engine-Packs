// A flat reflector (after threejs-vfx's vfx/Mirror.js): a quad built from u_anchor(), two in-plane
// axes and u_size() in metres (cast space), showing what lies along the reflected view ray.
//
// The reference renders the scene again from a camera mirrored about the plane and looks that
// picture up projectively. Here the mirrored camera is only worked out per fragment: every lookup
// the reference makes in its reflection picture (the ripple's shift, each blur tap) becomes the
// mirrored camera's ray through that point of its picture, and the ray reads the stand-in sky
// (`env_reflect`). Ripple, blur kernel, fresnel, tint, base colour and the silhouette are the
// reference's.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::env_reflect;
import z3d_pack_spellbook::shaders::noise::{hash13, fbm3};
import z3d_pack_spellbook::shaders::common::glow;

const TAU: f32 = 6.28318530718;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Metres from the centre, in the plane.
    @location(0) local: vec2<f32>,
    // -1..1 across the quad.
    @location(1) norm: vec2<f32>,
    // In cast space (the floor at 0).
    @location(2) world: vec3<f32>,
    @location(3) normal: vec3<f32>,
    // The screen direction of the surface normal, the same over the whole quad.
    @location(4) stretch: vec2<f32>,
}

fn mirror_screen(p: vec3<f32>) -> vec2<f32> {
    let c = view.clip_from_world * vec4<f32>(p + vec3<f32>(0.0, floor_height(), 0.0), 1.0);
    return c.xy / max(c.w, 0.001);
}

@vertex
fn vertex(v: Vertex) -> Out {
    let ext = (v.uv - 0.5) * u_size();
    let world = u_anchor() + u_axis_x() * ext.x + u_axis_y() * ext.y;
    let n = normalize(cross(u_axis_x(), u_axis_y()));

    var o: Out;
    o.local = ext;
    o.norm = (v.uv - 0.5) * 2.0;
    o.world = world;
    o.normal = n;
    o.clip = view.clip_from_world * vec4<f32>(world + vec3<f32>(0.0, floor_height(), 0.0), 1.0);

    // The screen image of the anchor and of one metre of surface normal.
    let d = mirror_screen(u_anchor() + n) - mirror_screen(u_anchor());
    o.stretch = select(vec2<f32>(0.0, 1.0), normalize(d), length(d) > 1e-5);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let lift = vec3<f32>(0.0, floor_height(), 0.0);
    let cam = view.world_position;
    let v = normalize(cam - (in.world + lift));
    let n0 = normalize(in.normal);

    // The plane faces the eye: a double-sided mirror flips it, a single-sided one seen from
    // behind has no reflection (the reference skips its render).
    var n = n0;
    var has = 1.0;
    if (dot(cam - (u_anchor() + lift), n0) < 0.0) {
        if (u_double_sided() > 0.5) {
            n = -n0;
        } else {
            has = 0.0;
        }
    }

    // The mirrored camera: the real camera's axes reflected about the plane (its right turns
    // round, as a mirrored look-at makes it).
    let right = vec3<f32>(view.view_from_world[0][0], view.view_from_world[1][0], view.view_from_world[2][0]);
    let up = vec3<f32>(view.view_from_world[0][1], view.view_from_world[1][1], view.view_from_world[2][1]);
    let forward = -vec3<f32>(view.view_from_world[0][2], view.view_from_world[1][2], view.view_from_world[2][2]);
    let m_right = -reflect(right, n);
    let m_up = reflect(up, n);
    let m_forward = reflect(forward, n);
    // The mirrored camera's ray through this fragment, scaled to one metre ahead.
    let r = reflect(-v, n);
    let base = r / max(dot(r, m_forward), 1e-4);
    let tan_half = 1.0 / view.clip_from_view[1][1];
    let aspect = max(view.viewport.z, 1.0) / max(view.viewport.w, 1.0);

    // The disturbance, in world metres so orbiting doesn't drag it.
    let rp = vec3<f32>(in.world.xz * u_ripple_scale(), in.world.y * u_ripple_scale() - time() * u_ripple_speed());
    let ripple = vec2<f32>(fbm3(rp), fbm3(rp + vec3<f32>(19.3, 7.1, 41.7))) * u_ripple();

    let radius = clamp(u_roughness(), 0.0, 1.0) * u_blur_radius();
    let taps = clamp(u_blur_taps(), 1.0, 12.0);
    // Static per-pixel jitter: a temporal hash here boils.
    let jitter = hash13(vec3<f32>(in.clip.xy, u_seed())) * TAU;

    var refl = vec3<f32>(0.0);
    var wsum = 0.0;
    for (var i = 0; i < 12; i++) {
        let fi = f32(i);
        if (fi >= taps) {
            break;
        }
        let ang = fi * 2.39996323 + jitter;
        let rad = sqrt((fi + 0.5) / taps) * radius;
        let dir = vec2<f32>(cos(ang), sin(ang));
        // Elongated along the normal's screen direction: a rough plane smears its reflection
        // along the view-vertical.
        var off = dir * rad + in.stretch * dot(dir, in.stretch) * rad * u_rough_stretch();
        off.x = off.x / aspect;
        // A shift in the reference's reflection picture, as a turn of the mirrored ray.
        let o = ripple + off;
        let ray = normalize(base + (m_right * (o.x * aspect) + m_up * o.y) * (2.0 * tan_half));
        refl += env_reflect(ray, 0.0);
        wsum += 1.0;
    }
    refl = refl / max(wsum, 1.0);
    refl *= u_color_tint();

    // How much of it survives.
    let grazing = 1.0 - abs(dot(v, n0));
    let fres = mix(1.0, pow(clamp(grazing, 0.0, 1.0), max(u_fresnel_power(), 0.01)), clamp(u_fresnel(), 0.0, 1.0));
    let k = clamp(u_reflectivity() * fres, 0.0, 1.0) * has;

    let rgb = mix(u_color_base(), refl, k);

    // The silhouette.
    let d = mix(max(abs(in.norm.x), abs(in.norm.y)), length(in.norm), clamp(u_corner(), 0.0, 1.0));
    let edge = 1.0 - smoothstep(1.0 - clamp(u_edge_fade(), 0.001, 1.0), 1.0, d);
    let alpha = clamp(u_opacity(), 0.0, 1.0) * edge;

    if (alpha < 0.002) {
        discard;
    }
    return vec4<f32>(glow(rgb), alpha * fx.globals.z);
}
