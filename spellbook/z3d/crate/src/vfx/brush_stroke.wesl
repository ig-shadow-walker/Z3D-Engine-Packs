// A loaded brush (after threejs-vfx's BrushStroke.js): every bristle of every stroke is a strip
// swept along a cubic Bézier, an ellipse in cross-section. Each bristle holds its own ink, spends
// it along the stroke (more where the brush presses or dwells) and, once nearly dry, only touches
// the paper now and then: the dry tail comes apart into separate streaks. Pigment, not light:
// wrapped diffuse, no highlight, and its brightness is held under a ceiling.
//
// Per vertex: position.x along the spine (0..1), position.y around the ellipse (0..1);
// p0..p3 = the spine's control points (cast space), their w the pressure curve's four points
// (entry, swell, hold, exit); stroke = draw start, draw span, the stroke's seed, its ink load;
// brush = the bristle across the ferrule (-1..1), through it (-1..1), its load die, its seed.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_pack_spellbook::shaders::noise::hash11;
import z3d_pack_spellbook::shaders::common::{glow, soft, light_dir, gradient4};

const TAU: f32 = 6.283185307179586;
const INK_QUAD: i32 = 12;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) p0: vec4<f32>,
    @location(3) p1: vec4<f32>,
    @location(4) p2: vec4<f32>,
    @location(5) p3: vec4<f32>,
    @location(6) stroke: vec4<f32>,
    @location(7) brush: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) pigment: f32,
    @location(1) across: f32,
    @location(2) dry: f32,
    @location(3) contact: f32,
    @location(4) wet: f32,
    @location(5) along: f32,
    @location(6) seed: f32,
    @location(7) normal: vec3<f32>,
    @location(8) view_depth: f32,
}

// One stroke's spine and pressure curve.
struct Spine {
    p0: vec3<f32>,
    p1: vec3<f32>,
    p2: vec3<f32>,
    p3: vec3<f32>,
    press: vec4<f32>,
}

// Value noise along a line, 0..1.
fn vnoise1(x: f32) -> f32 {
    let i = floor(x);
    var f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(hash11(i), hash11(i + 1.0), f);
}

fn safe_normalize(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let l2 = dot(v, v);
    if (l2 > 1e-10) {
        return v * inverseSqrt(l2);
    }
    return fallback;
}

fn bezier(s: Spine, t: f32) -> vec3<f32> {
    let m = 1.0 - t;
    return m * m * m * s.p0 + 3.0 * m * m * t * s.p1 + 3.0 * m * t * t * s.p2 + t * t * t * s.p3;
}

fn bezier_d(s: Spine, t: f32) -> vec3<f32> {
    let m = 1.0 - t;
    return 3.0 * (m * m * (s.p1 - s.p0) + 2.0 * m * t * (s.p2 - s.p1) + t * t * (s.p3 - s.p2));
}

fn bezier_dd(s: Spine, t: f32) -> vec3<f32> {
    let m = 1.0 - t;
    return 6.0 * (m * (s.p2 - 2.0 * s.p1 + s.p0) + t * (s.p3 - 2.0 * s.p2 + s.p1));
}

// Pressure on the same cubic basis as the spine: entry and exit are met exactly, swell and hold
// pull at the body.
fn pressure_at(s: Spine, t: f32) -> f32 {
    let m = 1.0 - t;
    return m * m * m * s.press.x + 3.0 * m * m * t * s.press.y + 3.0 * m * t * t * s.press.z + t * t * t * s.press.w;
}

// Pigment laid per metre of travel (1 is a full-pressure stroke): for the distance covered, and
// for the time in contact, which grows where the spine's control points bunch and the brush slows.
fn pigment_at(s: Spine, t: f32) -> f32 {
    let sp = max(length(bezier_d(s, t)), 1e-3);
    let pr = max(pressure_at(s, t), 0.0);
    let dwell = u_flow_dwell() * (u_speed_ref() / sp);
    return pr * (u_flow_length() + dwell) * u_pigment();
}

// Ink drawn out of the ferrule between the start of the stroke and t (a 13-point trapezoid).
fn ink_spent(s: Spine, t: f32) -> f32 {
    let h = t / f32(INK_QUAD);
    var acc = 0.0;
    for (var i = 0; i <= INK_QUAD; i++) {
        let x = f32(i) * h;
        var w = 1.0;
        if (i == 0 || i == INK_QUAD) {
            w = 0.5;
        }
        acc += w * pigment_at(s, x) * max(length(bezier_d(s, x)), 1e-3);
    }
    return acc * h;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var s: Spine;
    s.p0 = v.p0.xyz;
    s.p1 = v.p1.xyz;
    s.p2 = v.p2.xyz;
    s.p3 = v.p3.xyz;
    s.press = vec4<f32>(v.p0.w, v.p1.w, v.p2.w, v.p3.w);

    // The head: the strip covers only what's been written, so the head is a full cross-section.
    let head = clamp((u_progress() - v.stroke.x) / max(v.stroke.y, 1e-4), 0.0, 1.0);
    let t = v.position.x * head;
    let ring = v.position.y;

    let p = bezier(s, t);
    let tangent = bezier_d(s, t);
    let sp = max(length(tangent), 1e-4);
    let tn = tangent / sp;

    let paper = safe_normalize(u_paper(), vec3<f32>(0.0, 1.0, 0.0));
    // Across the stroke, and through the paper.
    let w_axis = safe_normalize(cross(tn, paper), vec3<f32>(1.0, 0.0, 0.0));
    let d_axis = safe_normalize(cross(w_axis, tn), paper);

    let pr = max(pressure_at(s, t), 0.0);
    var half_w = u_width() * pr;

    // Pooling: more pigment where the spine turns tightly (curvature in 1/metres), and the
    // stroke swells with it.
    let a = bezier_dd(s, t);
    let curv = length(cross(tangent, a)) / (sp * sp * sp);
    let pig = pigment_at(s, t) * (1.0 + u_pool_curve() * curv);
    half_w *= 1.0 + u_pool_swell() * max(pig - 1.0, 0.0);

    // The head tapers while it's still moving; a finished stroke ends as its pressure curve says.
    let drawing = step(head, 0.999);
    let to_head = (head - t) / max(head, 1e-4);
    let head_fade = mix(1.0, smoothstep(0.0, max(u_head_taper(), 1e-4), to_head), drawing);

    // Arclength, approximated by the chord.
    let chord = max(length(s.p3 - s.p0), 1e-3);
    let along = t * chord;
    let wet = 1.0 - smoothstep(0.0, max(u_wet_length(), 1e-3), (head - t) * chord);

    // This bristle's ink: less at the edge of the ferrule, and its own share of luck.
    let load = v.stroke.w * mix(1.0, max(u_edge_starve(), 0.0), abs(v.brush.x)) * (1.0 + u_load_jitter() * (v.brush.z - 0.5) * 2.0);
    let remain = load - ink_spent(s, t);
    let dry = 1.0 - clamp(remain / max(u_dry_band(), 1e-3), 0.0, 1.0);

    let bseed = v.brush.w * 613.0 + v.stroke.z * 37.0;
    var n = vnoise1(along * u_skip_scale() + bseed);
    n = clamp(0.5 + (n - 0.5) * max(u_skip_contrast(), 0.0), 0.0, 1.0);
    let skip_soft = max(u_skip_soft(), 1e-3);
    // Under the threshold the bristle is off the paper; a spent one never touches it again.
    let contact = smoothstep(dry - skip_soft, dry + skip_soft, n) * step(0.0, remain);

    // The cross-section.
    var bw = half_w * (max(u_bristle_width(), 0.0) / max(u_bristles(), 1.0));
    bw *= mix(1.0, max(u_dry_thin(), 0.0), dry);
    let bd = u_depth() * mix(1.0, max(u_dry_thin(), 0.0), dry);

    let across = v.brush.x * (1.0 + u_splay() * pr);
    let wob = (vnoise1(along * u_fibre_scale() + bseed * 1.7) - 0.5) * 2.0 * u_wobble();
    let centre = p + w_axis * (across * half_w + wob) + d_axis * (v.brush.y * u_ferrule_depth());

    let ang = ring * TAU;
    let sect = vec2<f32>(cos(ang), sin(ang));
    // Where contact is lost the section closes onto the spine, so the fray tapers off as fibres.
    let sc = contact * head_fade;
    var world = centre + w_axis * (sect.x * bw * sc) + d_axis * (sect.y * bd * sc);
    world.y += floor_height();

    var o: Out;
    o.pigment = pig;
    o.across = sect.x;
    o.dry = dry;
    o.contact = sc * step(0.0001, head);
    o.wet = wet;
    o.along = along;
    o.seed = bseed;
    // The ellipse's normal (its gradient, so a flat section doesn't divide by zero).
    o.normal = safe_normalize(w_axis * (sect.x * bd) + d_axis * (sect.y * bw), d_axis);
    o.view_depth = -(view.view_from_world * vec4<f32>(world, 1.0)).z;
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.contact < 0.004) {
        discard;
    }

    // In from this bristle's rim (1 on its centreline): the edge wicks, roughly.
    let edge = 1.0 - abs(in.across);
    let fibre = (vnoise1(in.along * u_fibre_scale() * 3.1 + in.seed * 0.37) - 0.5) * u_fibre_edge();
    let ink = smoothstep(0.0, max(u_bleed(), 1e-3), edge + fibre);
    if (ink < 0.004) {
        discard;
    }

    var density = in.pigment * ink * in.contact;
    density *= mix(1.0, max(u_dry_pigment(), 0.0), in.dry);
    density *= 1.0 + u_wet_gain() * in.wet;

    var alpha = clamp(density * u_opacity(), 0.0, 1.0) * clamp(u_fade(), 0.0, 1.0);
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    let jitter = (fract(in.seed * 0.618034) - 0.5) * 2.0 * u_tint_jitter();
    let g = clamp(u_tint() + density * u_tint_density() + jitter, 0.0, 1.0);
    var colour = gradient4(u_color_a(), u_color_b(), u_color_c(), u_color_d(), g);

    // Wrapped diffuse and no highlight.
    let nrm = normalize(in.normal);
    let ndl = dot(nrm, light_dir()) * 0.5 + 0.5;
    colour *= mix(1.0, mix(max(u_back_lit(), 0.0), 1.0, ndl), clamp(u_lit(), 0.0, 1.0));

    // Never brighter than the ceiling.
    let lum = dot(colour, vec3<f32>(0.2126, 0.7152, 0.0722));
    if (lum > u_ceiling()) {
        colour *= u_ceiling() / max(lum, 1e-4);
    }

    return vec4<f32>(glow(colour), clamp(alpha, 0.0, 1.0) * fx.globals.z);
}
