// A web's strands (after WebGraph in threejs-vfx's Colony.js): one ribbon for every radial and
// chord, facing the camera, hanging by a share of its own span, and shaded as a fibre: the
// highlight depends on the thread's tangent, so a band of light runs across the web and slides
// along the threads as the camera moves.
//
// Per vertex: position.x how far along the strand (0..1), position.y the side (-1 or 1); uv;
// a = the two nodes it joins (ring, spoke each; ring -1 is the hub); b.x where it comes in
// the spinning (0..1), b.y its kind (0 a radial, 1 a chord).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::common::{glow, light_dir};
import z3d_pack_spellbook::vfx::colony::{WebField, web_edge_dice, web_node, web_edge, web_safe_normalize};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tangent: vec3<f32>,
    @location(2) world: vec3<f32>,
    @location(3) alpha: f32,
    @location(4) dice: f32,
}

fn web() -> WebField {
    var f: WebField;
    f.anchor = u_anchor();
    f.axis_x = u_axis_x();
    f.axis_y = u_axis_y();
    f.normal_axis = u_normal_axis();
    f.rings = u_rings();
    f.spokes = u_spokes();
    f.radius = u_radius();
    f.squash = u_squash();
    f.ring_curve = u_ring_curve();
    f.ring_jitter = u_ring_jitter();
    f.spoke_jitter = u_spoke_jitter();
    f.twist = u_twist();
    f.droop = u_droop();
    f.depth = u_depth();
    f.slack = u_slack();
    f.sway = u_sway();
    f.sway_rate = u_sway_rate();
    f.seed = u_seed();
    f.time = time();
    return f;
}

@vertex
fn vertex(v: Vertex) -> Out {
    let f = web();
    let order = v.b.x;
    let drawn = smoothstep(order, order + max(u_grow_feather(), 1e-3), clamp(u_grow(), 0.0, 1.0));
    let u = min(v.position.x, drawn);

    let a = web_node(f, v.a.xy);
    let b = web_node(f, v.a.zw);
    let dice = web_edge_dice(f, v.a.xy, v.a.zw);

    let p = web_edge(f, a, b, u, dice);
    // The tangent from the curve itself, not from (b - a): the strand sags, and a ribbon turned
    // off the chord twists at the belly.
    let du = 0.03;
    let ahead = web_edge(f, a, b, min(u + du, 1.0), dice);
    let behind = web_edge(f, a, b, max(u - du, 0.0), dice);
    let tangent = web_safe_normalize(ahead - behind, vec3<f32>(0.0, 1.0, 0.0));

    let lifted = vec3<f32>(0.0, floor_height(), 0.0);
    let to_eye = web_safe_normalize(view.world_position - (p + lifted), vec3<f32>(0.0, 0.0, 1.0));
    let across = web_safe_normalize(cross(tangent, to_eye), vec3<f32>(1.0, 0.0, 0.0));

    let w = u_strand_width() * (1.0 + u_width_jitter() * (dice - 0.5) * 2.0) * mix(1.0, u_chord_width(), v.b.y);
    let world = p + across * (v.position.y * w * 0.5) + lifted;

    var o: Out;
    o.uv = v.uv;
    o.tangent = tangent;
    o.world = world;
    o.dice = dice;
    o.alpha = step(0.002, drawn);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.alpha < 0.004) {
        discard;
    }

    // The ribbon is flat; reading its across-coordinate as a cylinder's section stops it
    // looking like tape.
    let across = in.uv.y * 2.0 - 1.0;
    let rounded = sqrt(max(1.0 - across * across, 0.0));
    let alpha = in.alpha * u_strand_opacity() * rounded;
    if (alpha < 0.004) {
        discard;
    }

    let v = normalize(view.world_position - in.world);
    let l = light_dir();
    let t = normalize(in.tangent);

    // A fibre's highlight (Kajiya-Kay): from the angles the tangent makes with the light and
    // the eye, and nothing else.
    let tl = dot(t, l);
    let tv = dot(t, v);
    let sin_tl = sqrt(max(1.0 - tl * tl, 0.0));
    let sin_tv = sqrt(max(1.0 - tv * tv, 0.0));
    let spec = pow(max(sin_tl * sin_tv - tl * tv, 0.0), max(u_silk_power(), 1.0));

    var colour = u_strand_color() * (0.35 + 0.65 * sin_tl);
    colour += u_silk_color() * (spec * u_silk_gain() * (0.7 + 0.6 * in.dice));
    colour *= mix(1.0, 1.0 + u_core_bias(), rounded);
    colour *= u_strand_glow() * u_global_glow();

    let a = clamp(alpha, 0.0, 1.0);
    if (u_additive() > 0.5) {
        return vec4<f32>(glow(colour) * a * fx.globals.z, 0.0);
    }
    return vec4<f32>(glow(colour), a * fx.globals.z);
}
