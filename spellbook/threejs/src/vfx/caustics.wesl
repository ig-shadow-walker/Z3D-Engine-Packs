// The net of light a water surface throws on the floor (after threejs-vfx's Caustics.js): one
// quad on the ground whose shader works the pattern out from a height field. Light entering the
// surface at xz lands at xz - k·D·∇h (k = 1 - 1/ior, D the water's depth), and the brightness
// there is 1 / |det J| of that map: where it folds, the filament. Six height taps give the
// Hessian; three channels refract a little differently, so the fringes are separate filaments.
//
// Lines starting `//#if NAME` and `//#endif` pick the code: the caustics' own code
// (vfx/caustics.rs, .ts) keeps the blocks whose names it asked for before the file is compiled.
// The height field: SCROLL (two counter-drifting worley lattices, differenced), WAVE (the swell,
// crest and ripple packets a LiquidSurface draws, from the same numbers) or CUSTOM (the caller's
// `fn caustic_height(xz: vec2<f32>) -> f32` and `fn caustic_ridge(xz: vec2<f32>) -> f32`).
// The projector's falloff: DISC, CONE or LANE.
//
// Per vertex: the unit quad's position (x across, z downrange).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::{scene_view_z, view_z};
import z3d_pack_spellbook::shaders::noise::{hash11, hash21, snoise, fbm3};
import z3d_pack_spellbook::shaders::common::glow;

const CS_TAU: f32 = 6.283185307179586;
// Ripple packets the WAVE source carries: (u, v, born, strength).
const CS_RIPPLES: u32 = 8u;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Metres from the anchor in the quad's frame: x across, y downrange.
    @location(0) p: vec2<f32>,
    // Where it is in the cast's space (the floor at 0).
    @location(1) place: vec3<f32>,
    @location(2) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    // The quad carries the cast's yaw: local +z is downrange.
    let c = cos(u_yaw());
    let s = sin(u_yaw());
    let ax = vec3<f32>(c, 0.0, -s);
    let az = vec3<f32>(s, 0.0, c);
    let local = vec2<f32>(v.position.x, v.position.z) * u_quad_size();
    let place = u_anchor() + ax * local.x + az * local.y;
    let world = place + vec3<f32>(0.0, floor_height(), 0.0);

    var o: Out;
    o.p = local;
    o.place = place;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

//#if SCROLL
// F1 distance to an animated feature-point lattice.
fn caustic_cell(p: vec2<f32>, phase: f32, jitter: f32) -> f32 {
    let n = floor(p);
    let f = fract(p);
    var best = 8.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let g = vec2<f32>(f32(i), f32(j));
            var o = hash21(dot(n + g, vec2<f32>(7.13, 113.17)));
            o = 0.5 + jitter * 0.5 * sin(phase + 6.283185307 * o);
            let r = g + o - f;
            best = min(best, dot(r, r));
        }
    }
    return sqrt(best);
}

fn caustic_height(xz: vec2<f32>) -> f32 {
    let p = xz * u_cell_scale();
    let drift = u_drift() * time();
    let a = caustic_cell(p + drift, time() * u_boil() + u_seed(), u_cell_jitter());
    let b = caustic_cell(p * u_cell_ratio() - drift * 0.6, -time() * u_boil() * 0.83 + u_seed() * 1.7, u_cell_jitter());
    return u_source_amp() * (a - b);
}

// The direct worley-difference net: a little of it keeps a shallow floor from going empty.
fn caustic_ridge(xz: vec2<f32>) -> f32 {
    if (u_ridge_mix() <= 0.0) {
        return 0.0;
    }
    let p = xz * u_cell_scale();
    let drift = u_drift() * time();
    let a = caustic_cell(p + drift, time() * u_boil() + u_seed(), u_cell_jitter());
    let b = caustic_cell(p * u_cell_ratio() - drift * 0.6, -time() * u_boil() * 0.83 + u_seed() * 1.7, u_cell_jitter());
    let vein = clamp(1.0 - abs(a - b) * max(u_ridge_scale(), 0.01), 0.0, 1.0);
    return pow(vein, max(u_ridge_power(), 0.1)) * u_ridge_mix();
}
//#endif

//#if WAVE
// The liquid surface's height field (no Gerstner pull, no curl, no detail octave: the light
// only needs the height).
fn caustic_wave(xz: vec2<f32>, amp: f32, len: f32, spd: f32, ang: f32) -> f32 {
    if (amp <= 0.0) {
        return 0.0;
    }
    let d = vec2<f32>(cos(ang), sin(ang));
    let k = CS_TAU / max(len, 0.05);
    return amp * sin(dot(d, xz) * k - time() * spd * k);
}

fn caustic_crest(xz: vec2<f32>) -> f32 {
    if (u_crest_height() <= 0.0) {
        return 0.0;
    }
    let front = (u_wave_front() - 0.5) * u_half().x * 2.0;
    let s = xz.x - front;
    var prof = exp(-s / max(u_crest_face(), 0.01));
    if (s < 0.0) {
        prof = exp(s / max(u_crest_back(), 0.02));
    }
    let rag = fbm3(vec3<f32>(xz.y * u_crest_break_scale(), u_seed(), u_now() * 0.6)) * 0.5 + 0.5;
    prof *= mix(1.0, rag, clamp(u_crest_break(), 0.0, 1.0));
    let a = abs(xz.y) / max(u_half().y, 1e-3);
    let w = clamp(u_crest_width(), 0.0, 1.0);
    let lateral = 1.0 - smoothstep(max(w - max(u_crest_feather(), 1e-3), 0.0), w, a);
    return u_crest_height() * prof * lateral;
}

fn caustic_ripples(xz: vec2<f32>) -> f32 {
    var sum = 0.0;
    for (var i = 0u; i < CS_RIPPLES; i++) {
        let r = u_ripples(i);
        if (r.w <= 0.0) {
            continue;
        }
        let age = u_now() - r.z;
        if (age < 0.0) {
            continue;
        }
        let c = r.xy * u_half();
        let d = length(xz - c);
        let x = d - age * u_ripple_speed();
        let env = exp(-(x * x) / max(u_ripple_width() * u_ripple_width(), 1e-4));
        let decay = exp(-age / max(u_ripple_decay(), 0.02)) / (1.0 + d / max(u_ripple_spread(), 0.05));
        sum += r.w * u_ripple_amp() * env * decay * cos(x * CS_TAU / max(u_ripple_length(), 0.05));
    }
    return sum;
}

fn caustic_height(xz: vec2<f32>) -> f32 {
    var h = 0.0;
    h += caustic_wave(xz, u_wave_amp().x, u_wave_length().x, u_wave_speed().x, u_wave_angle().x);
    h += caustic_wave(xz, u_wave_amp().y, u_wave_length().y, u_wave_speed().y, u_wave_angle().y);
    h += caustic_wave(xz, u_wave_amp().z, u_wave_length().z, u_wave_speed().z, u_wave_angle().z);
    h += caustic_wave(xz, u_wave_amp().w, u_wave_length().w, u_wave_speed().w, u_wave_angle().w);
    if (u_chop() > 0.0) {
        h += u_chop() * fbm3(vec3<f32>(xz * u_chop_scale(), time() * u_chop_speed() + u_seed()));
    }
    h += caustic_ripples(xz);
    h += caustic_crest(xz);
    return h;
}

fn caustic_ridge(xz: vec2<f32>) -> f32 {
    return 0.0;
}
//#endif

//#if CUSTOM
// CAUSTIC_CUSTOM_SOURCE
//#endif

// det J of the refraction map A(xz) = xz - a·∇h, from the height field's Hessian.
fn caustic_det(a: f32, hxx: f32, hzz: f32, hxz: f32) -> f32 {
    let jxx = 1.0 - a * hxx;
    let jzz = 1.0 - a * hzz;
    let jxz = a * hxz;
    return jxx * jzz - jxz * jxz;
}

// Compression to light. Everything under the threshold is water, and black.
fn caustic_fold(det: f32) -> f32 {
    let comp = 1.0 / (abs(det) + max(u_fold_floor(), 1e-3));
    var lit = max(comp - u_threshold(), 0.0) * u_gain();
    lit = pow(lit, max(u_sharpness(), 0.05));
    return lit / (1.0 + lit * max(u_rolloff(), 0.0));
}

// The projector's own falloff, never worked out from the pattern.
fn caustic_envelope(lp: vec2<f32>, place: vec3<f32>) -> f32 {
    let pen = clamp(u_penumbra(), 0.02, 1.0);
//#if CONE
    // A cone from an apex up the light's axis: an ellipse on the floor when the axis leans.
    let apex = u_anchor() - u_light_axis() * u_proj_height();
    let d = place - apex;
    let len = max(length(d), 1e-4);
    let c = dot(d / len, u_light_axis());
    let ci = cos(clamp(u_cone_angle(), 0.0, 1.5));
    let co = cos(clamp(u_cone_angle(), 0.0, 1.5) * (1.0 + pen));
    return smoothstep(co, ci, c);
//#endif
//#if LANE
    let across = 1.0 - smoothstep(max(u_lane_width() - u_lane_feather(), 0.0), u_lane_width() + u_lane_feather(), abs(lp.x));
    let front = u_front() * u_length();
    let feather = max(u_lane_feather(), 0.02);
    let behind = smoothstep(front - u_span_back() - feather, front - u_span_back(), lp.y);
    let ahead = 1.0 - smoothstep(front + u_span_front(), front + u_span_front() + feather, lp.y);
    return across * behind * ahead;
//#endif
//#if DISC
    let r = length(lp) / max(u_radius(), 1e-3);
    return 1.0 - smoothstep(1.0 - pen, 1.0, r);
//#endif
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let lp = in.p;

    let env = caustic_envelope(lp, in.place);
    if (env <= 0.0015) {
        discard;
    }

    // Six taps, one Hessian.
    let s = max(u_step(), 0.005);
    let inv = 1.0 / (s * s);
    let h0 = caustic_height(lp);
    let hpx = caustic_height(lp + vec2<f32>(s, 0.0));
    let hmx = caustic_height(lp - vec2<f32>(s, 0.0));
    let hpz = caustic_height(lp + vec2<f32>(0.0, s));
    let hmz = caustic_height(lp - vec2<f32>(0.0, s));
    let hd = caustic_height(lp + vec2<f32>(s, s));

    let hxx = (hpx - 2.0 * h0 + hmx) * inv;
    let hzz = (hpz - 2.0 * h0 + hmz) * inv;
    let hxz = (hd - hpx - hpz + h0) * inv;

    let a = u_bend() * u_depth();
    let spread = clamp(u_dispersion(), 0.0, 1.0);
    var lit = vec3<f32>(
        caustic_fold(caustic_det(a * (1.0 - spread), hxx, hzz, hxz)),
        caustic_fold(caustic_det(a, hxx, hzz, hxz)),
        caustic_fold(caustic_det(a * (1.0 + spread), hxx, hzz, hxz)),
    );

    lit += vec3<f32>(caustic_ridge(lp));

    // The water above is not clear: a deeper column passes less light.
    let column = max(u_depth() + h0, 0.0);
    lit *= exp(-max(u_absorb(), 0.0) * column);

    let strength = u_fade() * u_opacity() * u_emissive() * u_shader_intensity();
    let peak = max(max(lit.r, lit.g), lit.b);
    let tint = mix(u_color_net(), u_color_fringe(), clamp(peak * u_fringe_at(), 0.0, 1.0));
    var rgb = tint * lit + u_color_wash() * (u_wash() * env);

    rgb *= env * strength;

    // Don't paint what stands on the floor: the net dies out as it nears it.
    rgb *= smoothstep(-max(u_depth_fade(), 1e-3), 0.0, scene_view_z(in.clip) - in.view_depth);

    let alpha = clamp(max(max(rgb.r, rgb.g), rgb.b), 0.0, 1.0);
    if (alpha < 0.003) {
        discard;
    }

    // Premultiplied, so the net can be added to the floor or laid over it (`additive`).
    return vec4<f32>(glow(rgb * u_global_glow()) * fx.globals.z, alpha * fx.globals.z * (1.0 - u_additive()));
}
