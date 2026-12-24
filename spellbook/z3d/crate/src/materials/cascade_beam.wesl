// The cascade's beam (after threejs-vfx's CascadeBeamMaterial.js): every leg between the panes in
// one draw. Each vertex is (t along the leg, a once around it) plus the leg's index in fx0.x; the
// vertex stage turns that into a tube between the leg's two points, narrowing with each bounce
// and collapsing to its axis where the light hasn't reached yet.
//
// The fragment shades the tube's wall with two opposite terms: a core that peaks where the wall
// faces the camera (a beam of light, not a pipe) and a rim at the grazing edge (the glass). Each
// bounce keeps u_loss() of the width and the brightness.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::snoise;
import z3d_pack_spellbook::shaders::common::{glow, soft};

const TAU: f32 = 6.2831853;
const SEGMENTS: i32 = 5;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Where along the whole path, 0..1.
    @location(0) gt: f32,
    @location(1) seg: f32,
    // 0..1: has the light reached here yet.
    @location(2) grow: f32,
    // What is left after the bounces so far.
    @location(3) energy: f32,
    @location(4) normal: vec3<f32>,
    @location(5) view_dir: vec3<f32>,
    @location(6) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let seg = v.a.x;

    // This leg's ends.
    var head = u_from(0u).xyz;
    var tail = u_to(0u).xyz;
    var reach = u_span(0u).xy;
    for (var i = 0; i < SEGMENTS; i++) {
        if (f32(i) == seg) {
            head = u_from(u32(i)).xyz;
            tail = u_to(u32(i)).xyz;
            reach = u_span(u32(i)).xy;
        }
    }

    let t = v.position.x;
    let ang = v.position.y * TAU;

    var o: Out;
    // Where this ring sits along the cascade as a whole.
    o.gt = mix(reach.x, reach.y, t);
    o.seg = seg;
    // The drawn tip: 1 well behind the front, 0 ahead of it.
    o.grow = 1.0 - smoothstep(max(u_progress() - u_tip_soft(), 0.0), u_progress(), o.gt);
    o.energy = pow(max(u_loss(), 0.001), seg);

    // The tube's own frame, from the leg.
    var axis = tail - head;
    let span = max(length(axis), 1e-4);
    axis = axis / span;
    let ref_axis = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(axis.y) < 0.9);
    let n1 = normalize(cross(axis, ref_axis));
    let n2 = cross(axis, n1);
    let outward = cos(ang) * n1 + sin(ang) * n2;

    var radius = mix(u_radius_near(), u_radius_far(), pow(clamp(o.gt, 0.0, 1.0), max(u_radius_curve(), 0.05)));
    radius *= o.energy;
    radius *= 1.0 + u_throb() * sin(o.gt * u_throb_bands() * TAU - time() * u_throb_speed() + u_seed());
    // Collapsed to the axis where the light hasn't arrived, and for legs past the live count.
    radius *= o.grow * step(seg, u_count() - 0.5);

    let world = mix(head, tail, t) + outward * max(radius, 0.0) + vec3<f32>(0.0, floor_height(), 0.0);

    o.normal = outward;
    o.view_dir = view.world_position - world;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let v = normalize(in.view_dir);
    let ndv = clamp(abs(dot(n, v)), 0.0, 1.0);

    let core = pow(ndv, max(u_core_sharp(), 0.05));
    let rim = pow(1.0 - ndv, max(u_rim_power(), 0.05));

    let bands = 0.5 + 0.5 * sin(in.gt * u_bands() * 6.2831853 - time() * u_band_speed() + in.seg * u_band_stagger());
    let grain = snoise(vec3<f32>(in.gt * u_grain_scale(), in.seg * 7.3 + u_seed(), time() * u_grain_speed()));
    let body = core * (1.0 + u_band_depth() * (bands - 0.5)) * (1.0 + u_grain() * grain * 0.5);

    // The head of the light while it travels; none once the cascade is complete.
    let behind = max(u_progress() - in.gt, 0.0);
    let tip = (1.0 - smoothstep(0.0, max(u_tip_length(), 1e-4), behind)) * u_tip_glow() * step(u_progress(), 0.999);

    let cc = clamp(core, 0.0, 1.0);
    var color = mix(u_color_outer(), u_color_inner(), cc);
    color = mix(color, u_color_core(), pow(cc, max(u_core_tight(), 0.05)));
    color *= max(body, 0.0);
    color += u_color_halo() * rim * u_rim();
    color += u_color_core() * tip * core;
    color *= in.energy;

    // A soft ceiling: the terms above stack.
    color *= u_glow() * u_global_glow();
    color = color / (1.0 + color * 0.14);

    var alpha = clamp(body + rim * u_rim() * 0.5 + tip * 0.4, 0.0, 1.0) * u_opacity() * u_fade() * in.grow;
    alpha *= soft(in.clip, in.view_depth, u_soft());
    if (alpha < 0.004) {
        discard;
    }
    return vec4<f32>(glow(color) * alpha, 0.0);
}
