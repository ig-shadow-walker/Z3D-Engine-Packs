// The film between a web's strands (after WebGraph in threejs-vfx's Colony.js): each face of
// the graph is a patch that meets its four strands along their whole length. A film this thin
// passes nearly everything head-on and flares at grazing angles, so its alpha is the grazing
// term alone, and its colour walks the gradient with the same angle (the oil-slick bands).
//
// Per vertex: position.xy where on the face (0..1 each); a = the inner ring's two nodes
// (spoke j, spoke j+1), b = the outer ring's (spoke j+1, spoke j); each node (ring, spoke).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::noise::hash31;
import z3d_pack_spellbook::shaders::common::{glow, light_dir, gradient4};
import z3d_pack_spellbook::vfx::colony::{WebField, web_edge_dice, web_node, web_edge, web_safe_normalize};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) dice: vec3<f32>,
    @location(3) rho: f32,
    @location(4) alpha: f32,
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

// A Coons patch over the face's four strands: the surface that follows four given edge curves
// exactly, so the film meets each strand all along it. The bilinear term taken off stops the
// corners being counted twice.
fn film_point(f: WebField, c0: vec3<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>, d: vec4<f32>, st: vec2<f32>, dish: f32) -> vec3<f32> {
    let s = clamp(st.x, 0.0, 1.0);
    let t = clamp(st.y, 0.0, 1.0);
    let inner = web_edge(f, c0, c1, s, d.x);
    let outer = web_edge(f, c3, c2, s, d.y);
    let left = web_edge(f, c0, c3, t, d.z);
    let right = web_edge(f, c1, c2, t, d.w);
    let corners = mix(mix(c0, c1, s), mix(c3, c2, s), t);
    let p = mix(inner, outer, t) + mix(left, right, s) - corners;
    // Zero on all four edges, so the belly can't break the seal.
    let bump = 16.0 * s * (1.0 - s) * t * (1.0 - t);
    return p + f.normal_axis * (dish * bump);
}

@vertex
fn vertex(v: Vertex) -> Out {
    let f = web();
    let n0 = v.a.xy;
    let n1 = v.a.zw;
    let n2 = v.b.xy;
    let n3 = v.b.zw;
    let c0 = web_node(f, n0);
    let c1 = web_node(f, n1);
    let c2 = web_node(f, n2);
    let c3 = web_node(f, n3);
    // The same four rolls the strands make for these four edges.
    let d = vec4<f32>(web_edge_dice(f, n0, n1), web_edge_dice(f, n3, n2), web_edge_dice(f, n0, n3), web_edge_dice(f, n1, n2));

    let dice = hash31(f.seed * 5.13 + n0.x * 31.7 + n0.y * 11.3 + 91.1);
    let dish = u_dish() * ((dice.x - 0.5) * 2.0);

    let st = v.position.xy;
    let p = film_point(f, c0, c1, c2, c3, d, st, dish);

    // The patch's own slopes, so the normal knows about the sag and the belly.
    let h = 0.09;
    let ds = film_point(f, c0, c1, c2, c3, d, st + vec2<f32>(h, 0.0), dish) - film_point(f, c0, c1, c2, c3, d, st - vec2<f32>(h, 0.0), dish);
    let dt = film_point(f, c0, c1, c2, c3, d, st + vec2<f32>(0.0, h), dish) - film_point(f, c0, c1, c2, c3, d, st - vec2<f32>(0.0, h), dish);

    let rho = clamp((n3.x + 1.0) / max(f.rings, 1.0), 0.0, 1.0);
    let order = mix(rho, dice.y, clamp(u_order_scatter(), 0.0, 1.0));

    let world = p + vec3<f32>(0.0, floor_height(), 0.0);

    var o: Out;
    o.normal = web_safe_normalize(cross(ds, dt), f.normal_axis);
    o.alpha = smoothstep(order, order + max(u_grow_feather(), 1e-3), clamp(u_grow(), 0.0, 1.0));
    o.world = world;
    o.dice = dice;
    o.rho = rho;
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.alpha < 0.004) {
        discard;
    }

    // Torn panels: a web with every face filled is a lampshade.
    let keep = u_film_fill() * mix(1.0, 1.0 - in.rho, clamp(u_tear_bias(), 0.0, 1.0));
    if (in.dice.z > keep) {
        discard;
    }

    let n = normalize(in.normal);
    let v = normalize(view.world_position - in.world);
    let graze = 1.0 - clamp(abs(dot(n, v)), 0.0, 1.0);

    let alpha = in.alpha * u_film_opacity() * pow(graze, max(u_graze_power(), 0.1));
    if (alpha < 0.003) {
        discard;
    }

    let band = fract(graze * u_film_bands() + in.dice.y * u_film_shift());
    var colour = gradient4(u_film_a(), u_film_b(), u_film_c(), u_film_d(), band);

    let l = light_dir();
    let sheen = pow(clamp(dot(reflect(-l, n), v), 0.0, 1.0), max(u_film_sheen_power(), 1.0));
    colour += u_film_sheen_color() * (sheen * u_film_sheen());
    colour *= u_film_glow() * u_global_glow();

    let a = clamp(alpha, 0.0, 1.0);
    if (u_additive() > 0.5) {
        return vec4<f32>(glow(colour) * a * fx.globals.z, 0.0);
    }
    return vec4<f32>(glow(colour), a * fx.globals.z);
}
