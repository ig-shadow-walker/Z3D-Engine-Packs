// A lens flare (after threejs-vfx's vfx/LensFlare.js): what a bright point does to the glass in
// front of the sensor, drawn over everything and dimmed by hand where the scene hides its source.
//
// One mesh of quads, one per element (fx0 = role, ghost slot): role 0 the core with its starburst
// and halo, 1 the anamorphic streak, 2 the iris ring, 3 the ghosts. The vertex stage places each
// quad in NDC from the projected anchor, so sizes are fractions of the frame; the fragment stage
// shades the unrotated quad. Every chromatic term is one shape evaluated at three scales, one per
// channel.
//
// The occlusion test reads the depth prepass at the source's own screen point with an
// area-uniform disc of taps, and scales the whole flare by the share that is showing. It runs in
// the fragment stage (the reference's runs per vertex): the source is one point, so every
// fragment gets the same answer.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::scene::{scene_view_z, view_z};
import z3d_pack_spellbook::shaders::noise::hash11;
import z3d_pack_spellbook::shaders::common::{glow, gradient4, glsl_mod};

const TAU: f32 = 6.28318530718;
// The kernel's ceiling: u_occ_taps() clamps into it.
const MAX_OCC_TAPS: i32 = 9;

struct Vertex {
    @location(0) position: vec3<f32>,
    // x: role (0 core, 1 streak, 2 ring, 3 ghost), y: the ghost's ordinal.
    @location(2) role: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // The unrotated quad, -1..1.
    @location(0) local: vec2<f32>,
    @location(1) tint: vec3<f32>,
    // Intensity x glow x edge fade x opacity.
    @location(2) amp: f32,
    // x extent (frame heights), y roundness, z chroma, w polarity.
    @location(3) shape: vec4<f32>,
    @location(4) role: f32,
}

fn flare_aspect() -> f32 {
    return max(view.viewport.z, 1.0) / max(view.viewport.w, 1.0);
}

// The anchor in the world (it is given in cast space, the floor at 0).
fn flare_anchor() -> vec3<f32> {
    return u_anchor() + vec3<f32>(0.0, floor_height(), 0.0);
}

@vertex
fn vertex(v: Vertex) -> Out {
    let aspect = flare_aspect();
    let role = v.role.x;

    // The source, in NDC.
    let clip = view.clip_from_world * vec4<f32>(flare_anchor(), 1.0);
    let behind = step(clip.w, 0.0001);
    let src = clip.xy / max(clip.w, 0.0001);

    // Out of frame it fades rather than snapping off.
    var dim = 1.0;
    let outside = max(abs(src.x), abs(src.y));
    dim *= 1.0 - smoothstep(u_edge_start(), max(u_edge_end(), u_edge_start() + 0.001), outside);
    dim *= 1.0 - behind;
    dim *= clamp(u_opacity(), 0.0, 1.0) * max(u_intensity(), 0.0);

    var centre = src;
    var half2 = vec2<f32>(0.0);
    var spin = 0.0;
    // Isotropic half-extent, in frame heights.
    var extent = 0.0;
    var gain = 1.0;
    var tint = u_color_core();
    var roundness = 0.0;
    var chroma = 0.0;
    var polarity = 0.0;

    if (role < 0.5) {
        // Core: the quad covers the longest spike and the halo.
        extent = max(u_core_size() * 3.0, max(u_burst_length() * 1.7, u_halo_size() * (1.0 + u_halo_width() * 2.5)));
        half2 = vec2<f32>(extent * 2.0 / aspect, extent * 2.0);
        spin = u_burst_spin();
        gain = u_core_glow();
        tint = u_color_core();
    } else if (role < 1.5) {
        // Streak: length in frame widths, thickness in frame heights.
        half2 = vec2<f32>(u_streak_length() * 2.0, u_streak_thickness() * 2.0);
        spin = u_streak_tilt();
        gain = u_streak_glow();
        tint = u_color_streak();
        extent = 1.0;
    } else if (role < 2.5) {
        // Ring: the wide dim halo across the frame.
        centre = src * (1.0 - u_ring_spacing());
        extent = u_ring_size() * (1.0 + u_ring_width() * 2.0) + 0.01;
        half2 = vec2<f32>(extent * 2.0 / aspect, extent * 2.0);
        gain = u_ring_glow() * step(0.5, u_ring());
        tint = u_color_ring();
    } else {
        // Ghost n, along the line from the source through the centre (past 1 is the far side).
        let n = v.role.y;
        let h = hash11(n * 13.31 + u_seed() * 7.77);
        let h2 = hash11(n * 5.17 + u_seed() * 3.11 + 41.0);
        let t = u_ghost_spacing() + u_ghost_stride() * n + (h - 0.5) * 2.0 * u_ghost_scatter();
        centre = src * (1.0 - t);

        var size = u_ghost_size() * pow(max(u_ghost_size_step(), 0.01), n);
        size *= 1.0 + (h2 - 0.5) * 2.0 * u_ghost_size_scatter();
        extent = max(size, 0.0005);
        half2 = vec2<f32>(extent * 2.0 / aspect, extent * 2.0);

        spin = u_ghost_spin() * n;
        gain = u_ghost_glow();
        roundness = clamp(u_ghost_round() + u_ghost_round_step() * n, 0.0, 1.0);
        chroma = u_ghost_chroma();
        // Alternate ghosts arrive inverted: bright rim, hollow middle.
        polarity = glsl_mod(n, 2.0);

        let span = max(u_ghost_count() - 1.0, 1.0);
        tint = gradient4(u_color_ghost_a(), u_color_ghost_b(), u_color_ghost_c(), u_color_ghost_d(), n / span);
        dim *= step(n, u_ghost_count() - 0.5);
    }

    // The quad, rotated in pixel space so a spun polygon isn't sheared on a wide frame.
    let local = v.position.xy;
    let cs = cos(spin);
    let sn = sin(spin);
    let pix = vec2<f32>(local.x * half2.x * aspect, local.y * half2.y);
    let rot = vec2<f32>(pix.x * cs - pix.y * sn, pix.x * sn + pix.y * cs);
    let ndc = centre + vec2<f32>(rot.x / aspect, rot.y);

    var o: Out;
    o.local = local;
    o.role = role;
    o.tint = tint;
    o.amp = dim * gain;
    o.shape = vec4<f32>(extent, roundness, chroma, polarity);
    // An element that is off collapses to a point.
    o.clip = vec4<f32>(select(centre, ndc, o.amp > 0.0001), 0.0, 1.0);
    return o;
}

// The share of the source's disc the scene leaves showing, 0..1.
fn flare_visibility() -> f32 {
    let occlusion = clamp(u_occlusion(), 0.0, 1.0);
    if (occlusion <= 0.0) {
        return 1.0;
    }
    let aspect = flare_aspect();
    let anchor = flare_anchor();
    let clip = view.clip_from_world * vec4<f32>(anchor, 1.0);
    let src = clip.xy / max(clip.w, 0.0001);
    // Screen uv, y down.
    let src_uv = vec2<f32>(src.x * 0.5 + 0.5, 0.5 - src.y * 0.5);
    let src_z = view_z(anchor);
    let size = view.viewport.zw;

    // Area-uniform, not weighted: sqrt on the radius spreads the golden-angle spiral evenly.
    let taps = clamp(u_occ_taps(), 1.0, f32(MAX_OCC_TAPS));
    var vis = 0.0;
    for (var i = 0; i < MAX_OCC_TAPS; i++) {
        let fi = f32(i);
        if (fi >= taps) {
            break;
        }
        let ang = fi * 2.39996323 + u_occ_spin();
        let rad = sqrt((fi + 0.5) / taps) * u_occ_radius();
        let off = vec2<f32>(cos(ang) / aspect, -sin(ang)) * rad;
        let px = clamp((src_uv + off) * size, vec2<f32>(0.0), size - vec2<f32>(1.0)) + view.viewport.xy;
        vis += clamp((scene_view_z(vec4<f32>(px, 0.0, 1.0)) - src_z) / max(u_occ_fade(), 1e-4), 0.0, 1.0);
    }
    vis /= taps;
    return mix(1.0, vis, occlusion);
}

// Distance to a regular polygon of apothem 1, blended towards a circle.
fn flare_iris_distance(p: vec2<f32>, blades: f32, roundness: f32) -> f32 {
    let r = length(p);
    if (r < 1e-6) {
        return 0.0;
    }
    let a = atan2(p.y, p.x);
    let seg = TAU / max(blades, 3.0);
    let poly = cos(floor(0.5 + a / seg) * seg - a) * r;
    return mix(poly, r, clamp(roundness, 0.0, 1.0));
}

// A filled iris with a bright rim; `scale` is the dispersion.
fn flare_iris(p: vec2<f32>, blades: f32, roundness: f32, scale: f32, fill: f32, rim: f32) -> f32 {
    let d = flare_iris_distance(p * scale, blades, roundness);
    let body = 1.0 - smoothstep(1.0 - clamp(u_ghost_soft(), 0.001, 0.999), 1.0, d);
    let edge = exp(-abs(d - 1.0) / max(u_ghost_rim_width(), 0.001));
    return body * fill + edge * rim;
}

// An annulus of unit radius and width w.
fn flare_band(p: vec2<f32>, blades: f32, scale: f32, w: f32) -> f32 {
    let d = flare_iris_distance(p * scale, blades, 0.85);
    return exp(-abs(d - 1.0) * abs(d - 1.0) / max(w * w, 1e-6));
}

// A hue-preserving shoulder: Reinhard on the largest channel, all three scaled alike.
fn flare_shoulder(c: vec3<f32>, headroom: f32) -> vec3<f32> {
    let m = max(max(c.r, c.g), c.b);
    if (m <= 1e-5) {
        return c;
    }
    let h = max(headroom, 0.05);
    let s = m / (1.0 + m / h);
    return c * (s / m);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    var rgb = vec3<f32>(0.0);
    let local = in.local;

    if (in.role < 0.5) {
        // Core: hot point, iris starburst, halo. rf is in frame heights.
        let rf = length(local) * in.shape.x;

        // An odd iris throws twice as many spikes as it has blades.
        let blades = max(u_burst_blades(), 3.0);
        let spikes = select(blades * 2.0, blades, glsl_mod(blades, 2.0) < 0.5);

        let ang = atan2(local.y, local.x);
        let lobe = abs(cos(ang * spikes * 0.5));
        let index = floor((ang + 3.14159265) / (TAU / spikes));
        let jitter = 1.0 + (hash11(index * 3.77 + u_seed() * 9.13) - 0.5) * 2.0 * u_burst_jitter();

        let reach = max(u_burst_length() * jitter, 1e-4);
        let spike = pow(lobe, max(u_burst_sharp(), 1.0)) * exp(-rf / reach);

        let core = exp(-(rf * rf) / max(u_core_size() * u_core_size(), 1e-8));
        let halo = exp(-pow(abs(rf - u_halo_size()) / max(u_halo_width() * u_halo_size(), 1e-5), 2.0));

        rgb = in.tint * (core + spike) + u_color_halo() * halo * u_halo_glow();
    } else if (in.role < 1.5) {
        // Streak: the cylindrical element's smear.
        let x = local.x;
        let y = local.y;

        let body = pow(max(1.0 - abs(x), 0.0), max(u_streak_falloff(), 0.01));
        let thin = exp(-y * y * max(u_streak_tight(), 0.1));
        let hot = exp(-abs(y) * 26.0);

        // Static grain along its length.
        let grain = 1.0 + (hash11(floor(x * 220.0) + u_seed() * 17.0) - 0.5) * u_streak_grain();

        // The ends run towards the edge colour.
        let tint = mix(in.tint, u_color_streak_edge(), pow(abs(x), 0.7) * u_streak_chroma());
        rgb = tint * body * (thin + hot * 0.6) * grain;
    } else if (in.role < 2.5) {
        // Ring: the wide chromatic iris halo.
        let ext = max(in.shape.x, 1e-5);
        let p = local * (ext / max(u_ring_size(), 1e-5));
        let w = max(u_ring_width(), 0.002) / max(u_ring_size(), 1e-5) * ext;
        let c = u_ring_chroma() * 0.06;
        rgb = in.tint * vec3<f32>(
            flare_band(p, u_ring_blades(), 1.0 - c, w),
            flare_band(p, u_ring_blades(), 1.0, w),
            flare_band(p, u_ring_blades(), 1.0 + c, w),
        );
    } else {
        // Ghost: an image of the iris.
        let roundness = in.shape.y;
        let c = in.shape.z * 0.06;
        let fill = mix(u_ghost_fill(), u_ghost_fill() * 0.25, in.shape.w);
        let rim = mix(u_ghost_rim(), u_ghost_rim() * 1.6, in.shape.w);
        rgb = in.tint * vec3<f32>(
            flare_iris(local, u_ghost_blades(), roundness, 1.0 - c, fill, rim),
            flare_iris(local, u_ghost_blades(), roundness, 1.0, fill, rim),
            flare_iris(local, u_ghost_blades(), roundness, 1.0 + c, fill, rim),
        );
    }

    rgb *= in.amp * flare_visibility() * u_global_glow() * u_shader_intensity();
    rgb = flare_shoulder(rgb, u_headroom());

    if (max(max(rgb.r, rgb.g), rgb.b) < 0.0008) {
        discard;
    }
    return vec4<f32>(glow(rgb), 0.0);
}
