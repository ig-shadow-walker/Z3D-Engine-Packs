// A curtain's sheets (after threejs-vfx's Curtain.js): vertical sheets of light in air, placed and
// rippled here from a few dice each. Coverage and brightness fall off up the sheet on two curves
// of their own (light keeps shining where it has stopped hiding anything), and both grow where
// the sheet is seen edge-on, so the folds flare like a volume. Three looks: rain streaks, aurora
// rays with a coloured hem, and shafts of light with dust in them.
//
// Per vertex: uv the sheet (x across, y up); a = (disc radius, disc angle, bearing, jitter along),
// b = (jitter across, width, height, lean), c.x = the sheet's phase/hue/reveal roll, c.y = its slot.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::noise::{fbm3, hash11, hash13, hash31};
import z3d_pack_spellbook::shaders::common::{glow, soft};
import z3d_pack_spellbook::vfx::curtain_layout::{sheet_frame, CURTAIN_TAU};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
    @location(4) c: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // 0 at the foot, 1 at the head.
    @location(1) h: f32,
    // Metres along the sheet from its centre, and its half-width at this height.
    @location(2) s: f32,
    @location(3) half: f32,
    @location(4) seed: f32,
    // 0..1: this sheet's own reveal.
    @location(5) grow: f32,
    @location(6) normal: vec3<f32>,
    @location(7) view_depth: f32,
}

// How far the sheet is pushed sideways at `s` metres along it: a ripple travelling along its
// length, a longer slower fold and a little noise, pinned at the foot by the height curve.
fn sheet_ripple(s: f32, h: f32, phase: f32) -> f32 {
    let amp = pow(clamp(h, 0.0, 1.0), max(u_ripple_curve(), 0.0));
    let k1 = CURTAIN_TAU / max(u_ripple_length(), 0.05);
    let k2 = CURTAIN_TAU / max(u_fold_length(), 0.05);
    var r = sin(s * k1 - time() * u_ripple_speed() * k1 + phase) * u_ripple_amp();
    r += sin(s * k2 - time() * u_fold_speed() * k2 + phase * 1.7) * u_fold_amp();
    if (u_ripple_noise() > 0.0) {
        r += fbm3(vec3<f32>(s * u_ripple_noise_scale(), h * 0.6, time() * u_ripple_noise_speed() + phase * 3.0)) * u_ripple_noise();
    }
    return r * amp;
}

@vertex
fn vertex(v: Vertex) -> Out {
    let slot = v.c.y;
    let seed = v.c.x;
    let frame = sheet_frame(slot, v.a, v.b.x, u_anchor(), u_axis_x(), u_axis_y(), u_axis_z(), u_layout(), u_count(), u_spacing(), u_radius(), u_scatter());
    let centre = frame[0];
    let along = frame[1];
    let norm = frame[2];

    // The sheets come up one after another.
    var g = clamp((u_rise() - seed * u_rise_spread()) / max(1.0 - u_rise_spread(), 1e-3), 0.0, 1.0);
    g = g * g * (3.0 - 2.0 * g);

    let h = v.uv.y;
    let hh = h * g;

    var w = u_width() * (1.0 + (v.b.y - 0.5) * 2.0 * u_width_jitter());
    w *= mix(1.0, u_taper(), hh);
    let s = (v.uv.x - 0.5) * w;

    let phase = seed * u_phase_spread() * CURTAIN_TAU;
    let r = sheet_ripple(s, hh, phase);

    let pos = centre
        + along * s
        + u_axis_y() * (u_base() + hh * u_height() * (1.0 + (v.b.z - 0.5) * 2.0 * u_height_jitter()))
        + norm * (r + u_lean() * hh * (1.0 + (v.b.w - 0.5) * 2.0 * u_lean_jitter()));

    // The rippled sheet's own normal, from the ripple's slope along it.
    let ds = 0.05;
    let dr = (sheet_ripple(s + ds, hh, phase) - r) / ds;

    var o: Out;
    o.h = h;
    o.s = s;
    o.half = w * 0.5;
    o.seed = seed;
    o.grow = g;
    o.normal = normalize(norm - along * dr);
    o.world = pos + vec3<f32>(0.0, floor_height(), 0.0);
    let mv = view.view_from_world * vec4<f32>(o.world, 1.0);
    o.view_depth = -mv.z;
    o.clip = view.clip_from_view * mv;
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let h = clamp(in.h, 0.0, 1.0);
    let across = clamp(abs(in.s) / max(in.half, 1e-4), 0.0, 1.0);
    let mode = u_mode();

    // The rain's lanes, and how many of them a pixel covers.
    let lane = in.s * max(u_streak_density(), 0.1);
    let aa = fwidth(lane);

    // The two curves: coverage and brightness up the sheet.
    let a_fall = mix(u_alpha_top(), u_alpha_base(), pow(1.0 - h, max(u_alpha_curve(), 0.01)));
    let e_fall = mix(u_emission_top(), u_emission_base(), pow(1.0 - h, max(u_emission_curve(), 0.01)));

    // Feathered at the foot, the head and the sides.
    let env = smoothstep(0.0, max(u_foot_fade(), 1e-3), h)
        * (1.0 - smoothstep(1.0 - max(u_head_fade(), 1e-3), 1.0, h))
        * (1.0 - smoothstep(1.0 - max(u_edge_fade(), 1e-3), 1.0, across))
        * in.grow;

    // A sheet seen edge-on is a longer path through it.
    let n = normalize(in.normal);
    let v = normalize(view.world_position - in.world);
    var path = 1.0 / max(abs(dot(n, v)), max(u_graze_floor(), 0.02));
    path = mix(1.0, path, clamp(u_graze(), 0.0, 1.0));

    // What covers, what shines, and in which colour.
    var cov = 0.0;
    var shine = 0.0;
    var tint = u_color_a();

    if (mode < 0.5) {
        // Rain: streaks scrolling down hashed lanes, their bright heads leading.
        let id = floor(lane);
        let r1 = hash11(id * 1.37 + in.seed * 91.0);
        let r2 = hash11(id * 4.11 + in.seed * 17.0);
        let spd = mix(1.0 - u_streak_speed_jitter(), 1.0 + u_streak_speed_jitter(), r2);
        let q = fract(h * max(u_streak_repeat(), 0.1) + time() * u_streak_speed() * spd + r1);
        let head = exp(-q / max(u_streak_tail(), 1e-3));

        // A lane is never thinner than a pixel, and melts into its own average once the lanes
        // are too fine to tell apart: a far curtain is a haze, not a stipple.
        let d = abs(fract(lane) - 0.5) * 2.0;
        let w0 = max(u_streak_width(), 0.02);
        let w = max(w0, aa * 2.0);
        var core = 1.0 - smoothstep(0.0, w, d);
        let resolve = 1.0 - smoothstep(w0 * 0.35, w0 * 1.5, aa);
        core = mix(clamp(w, 0.0, 1.0) * 0.5, core, resolve);

        var lit = step(1.0 - clamp(u_streak_duty(), 0.0, 1.0), hash11(id * 7.71 + in.seed * 5.0));
        lit = mix(clamp(u_streak_duty(), 0.0, 1.0), lit, resolve);

        let streak = core * head * lit;
        cov = streak + u_haze() * 0.35;
        shine = streak * 0.6 + u_haze() * 0.1;
        tint = mix(u_color_a(), u_color_b(), clamp(head, 0.0, 1.0));
    } else if (mode < 1.5) {
        // Aurora: rays from noise along the sheet's length only (a ray doesn't change up its
        // own height), a slow band through three colours, and a hem of a fourth.
        var ray = fbm3(vec3<f32>(in.s * u_ray_scale(), time() * u_ray_speed() + in.seed * 13.0, 0.0));
        ray = smoothstep(-0.15, max(u_ray_sharp(), 0.05), ray);
        let fine = fbm3(vec3<f32>(in.s * u_ray_scale() * 3.7, time() * u_ray_speed() * 1.6 + in.seed * 3.0, 9.0));
        ray *= 0.6 + 0.6 * (fine * 0.5 + 0.5);

        var band = fbm3(vec3<f32>(in.s * u_band_scale(), time() * u_band_speed() + in.seed * 7.0, 5.0)) * 0.5 + 0.5;
        band = clamp(band + (in.seed - 0.5) * u_tint_spread(), 0.0, 1.0);
        if (band < 0.5) {
            tint = mix(u_color_a(), u_color_b(), band * 2.0);
        } else {
            tint = mix(u_color_b(), u_color_c(), (band - 0.5) * 2.0);
        }

        let hem = 1.0 - smoothstep(0.0, max(u_hem(), 1e-3), h);
        tint = mix(tint, u_color_hem(), hem);

        cov = ray * 0.5;
        shine = ray + hem * 0.35;
    } else {
        // Shaft: a soft core across the sheet, gaps in the canopy along it (each shaft its
        // own), and dust motes on a lattice in space.
        let core = exp(-(across * across) / max(u_core_width() * u_core_width(), 1e-4));
        let leaf = fbm3(vec3<f32>(in.s * u_canopy_scale(), in.seed * 23.0, 0.0)) * 0.5 + 0.5;
        let gate = smoothstep(u_canopy(), u_canopy() + max(u_canopy_soft(), 1e-3), leaf);

        var motes = 0.0;
        if (u_mote() > 0.0) {
            let here = in.world - vec3<f32>(0.0, floor_height(), 0.0);
            let mp = here * max(u_mote_scale(), 0.05) + vec3<f32>(0.0, time() * u_mote_drift(), 0.0);
            let cell = floor(mp);
            let fr = fract(mp) - 0.5;
            let hh = hash13(cell);
            let off = (hash31(hh * 37.1) - 0.5) * 0.6;
            let dd = length(fr - off);
            motes = smoothstep(0.62, 0.97, hh) * exp(-dd / max(u_mote_size(), 1e-3)) * u_mote();
        }

        tint = mix(u_color_core(), u_color_a(), clamp(across, 0.0, 1.0));
        cov = core * gate * 0.4;
        shine = core * gate + motes;
        tint = mix(tint, u_color_mote(), clamp(motes, 0.0, 1.0));
    }

    // Put together premultiplied: the sheet's substance covers, its light is added on top.
    var alpha = clamp(cov * a_fall * env * path * u_body() * u_opacity(), 0.0, 1.0);
    var emissive = tint * (shine * e_fall * env * path * u_glow() * u_opacity()) * u_global_glow() * mix(0.7, 1.0, u_shader_intensity());

    let fade = soft(in.clip, in.view_depth, max(u_soft_fade(), 1e-3)) * fx.globals.z;
    alpha *= fade;
    emissive *= fade;

    if (alpha < 0.002 && max(emissive.r, max(emissive.g, emissive.b)) < 0.002) {
        discard;
    }
    return vec4<f32>(glow(u_color_body() * alpha + emissive), alpha);
}
