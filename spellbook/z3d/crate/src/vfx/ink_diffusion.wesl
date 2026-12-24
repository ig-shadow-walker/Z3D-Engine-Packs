// Ink spreading on the floor (after threejs-vfx's InkDiffusion.js): one ground quad of ink that
// spreads through a fingering front, glossy where it's still wet and matte behind, with a wash
// mode (a clean disc) and a splatter mode (a mass thrown one way, a crown of teeth on its rim
// and droplets flung ahead of it). Nothing is simulated and nothing is stored: the front's
// radius is worked out from the cast's age, so every point knows when its ink arrived.
//
// Per vertex: position.xz the quad (-0.5..0.5), sized by `quad_size` metres about the anchor,
// its +z along the cast.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_pack_spellbook::shaders::noise::snoise;
import z3d_pack_spellbook::shaders::common::{glow, soft, light_dir, gradient4};

// The field's options (set when it's made): 0 bloom, 1 splatter, 2 wash; how many nuclei and
// droplets its loops run over.
const INK_MODE: i32 = 0;
const INK_SOURCES: i32 = 4;
const INK_SATELLITES: i32 = 16;

const INK_TAU: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // Metres from the anchor, in the field's own frame (y: along the cast).
    @location(1) metres: vec2<f32>,
    @location(2) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.metres = v.position.xz * u_quad_size();
    o.world = u_anchor() + u_axis_across() * o.metres.x + u_axis_along() * o.metres.y + vec3<f32>(0.0, floor_height(), 0.0);
    let mv = view.view_from_world * vec4<f32>(o.world, 1.0);
    o.view_depth = -mv.z;
    o.clip = view.clip_from_view * mv;
    return o;
}

// The front's radius at time t, before the fingers.
fn front_at(t: f32) -> f32 {
    return u_spread() * pow(max(t, 0.0), max(u_spread_power(), 0.05));
}

// Its inverse: when the front reached distance d.
fn arrival_of(d: f32) -> f32 {
    return pow(max(d, 0.0) / max(u_spread(), 1e-4), 1.0 / max(u_spread_power(), 0.05));
}

// How far the front is pushed out at q (metres), by five octaves of noise sampled in metres
// (never on the bearing: that gives straight spokes). An octave of wavelength L comes in only
// once the front has grown past `onset * L`, grows with the front's travel, and levels off at
// `growth_max`: a young bloom is a small crinkled disc, an old one a few big branching lobes.
fn fingers(q: vec2<f32>, rf: f32, phase: f32) -> f32 {
    var sum = 0.0;
    var wave = max(u_coarse(), 0.05);
    for (var i = 0; i < 5; i++) {
        let onset = u_onset() * wave;
        let e = min(u_growth() * max(rf - onset, 0.0) / wave, 8.0);
        let g = min(exp(e) - 1.0, u_growth_max());
        sum += wave * g * snoise(vec3<f32>(q / wave, phase + f32(i) * 37.0));
        wave *= 0.5;
    }
    return sum;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let q0 = in.metres;

    // How much ink is here at all, how thick, the line at its edge, how wet (1 just laid), the
    // distance to the nearest edge and the way out from its nucleus.
    var cov_best = 0.0;
    var dens_best = 0.0;
    var ring_best = 0.0;
    var wet_best = 0.0;
    var d_best = 1e4;
    var grad_best = vec2<f32>(0.0, 1.0);

    // The nuclei.
    for (var i = 0; i < INK_SOURCES; i++) {
        let live = step(f32(i) + 0.5, u_sources());
        let dice = u_source_dice(u32(i));

        // The first is the anchor itself; the rest scatter.
        let extra = step(0.5, f32(i));
        let nuc = dice.xy * u_source_scatter() * u_radius() * extra;
        let age = u_age() - u_source_delay() * f32(i);
        let rf = front_at(age);

        let q = q0 - nuc;
        var core = q;
        var d: f32;
        if (INK_MODE == 1) {
            // Thrown one way: the stretch is in how distance is measured, and the trailing
            // edge (where the sheet tore away) is blunter than the leading one.
            core = q - vec2<f32>(0.0, u_mass_lead() * rf);
            var s = vec2<f32>(core.x / max(u_mass_across(), 0.05), core.y / max(u_mass_along(), 0.05));
            s.y *= mix(1.0, max(u_mass_rear(), 0.05), step(core.y, 0.0));
            d = length(s);
        } else {
            d = length(core);
        }

        let cl = length(core);
        var radial = vec2<f32>(0.0, 1.0);
        if (cl > 1e-4) {
            radial = core / cl;
        }

        if (INK_MODE != 2) {
            let cap = u_finger_max() * rf;
            d -= clamp(u_finger() * fingers(q, rf, dice.z), -cap, cap);
        }

        // The crown moves the outline only: the film's thickness reads the distance without it.
        let d_shade = d;
        if (INK_MODE == 1) {
            // Teeth round the rim, more of them as it grows, on the leading arc.
            let bearing = atan2(core.x, core.y);
            let gate = pow(max(radial.y, 0.0), max(u_crown_gate(), 0.01));
            let teeth = max(3.0, floor(INK_TAU * max(rf, 0.05) / max(u_crown_spacing(), 0.05)));
            let tooth = pow(max(cos(teeth * bearing + dice.w * INK_TAU), 0.0), max(u_crown_sharp(), 1.0));
            d -= u_crown() * rf * tooth * gate;
        }

        let w = max(u_edge(), 1e-3);
        var cov = smoothstep(rf + w, rf - w, d) * live;

        // The zone's edge, from the anchor, and soft: a front that outgrew its quad would end
        // in a straight line.
        cov *= smoothstep(u_radius(), u_radius() - max(u_clip_soft(), 1e-3), length(q0));

        let wet_age = max(age - arrival_of(d), 0.0);
        let wet = exp(-wet_age / max(u_dry_time(), 1e-3));

        let dens = cov * (u_core() + (1.0 - u_core()) * exp(-max(d_shade, 0.0) / max(u_falloff(), 0.05)));

        let rz = (d_shade - rf) / max(u_ring_width(), 1e-3);
        let ring = exp(-rz * rz) * cov;

        let take = step(dens_best, dens);
        dens_best = max(dens_best, dens);
        cov_best = max(cov_best, cov);
        ring_best = max(ring_best, ring);
        wet_best = mix(wet_best, wet * cov, take);
        grad_best = mix(grad_best, radial, take);
        d_best = mix(d_best, d - rf, take);
    }

    // The droplets.
    if (INK_MODE == 1) {
        for (var i = 0; i < INK_SATELLITES; i++) {
            let live = step(f32(i) + 0.5, u_satellites());
            let dice = u_sat_dice(u32(i));

            // Sizes on a power law (many small, few large).
            let a = max(u_sat_alpha(), 1.05);
            let lo = max(u_sat_min(), 1e-3);
            let hi = max(u_sat_max(), lo * 1.001);
            let lo_a = pow(lo, -a);
            let hi_a = pow(hi, -a);
            let size = pow(dice.x * (hi_a - lo_a) + lo_a, -1.0 / a);

            // Small droplets fly furthest (the same roll drives both).
            let reach = mix(u_throw_near(), u_throw_far(), pow(1.0 - dice.x, max(u_throw_curve(), 0.05)));
            let bead = vec2<f32>((dice.y - 0.5) * 2.0 * u_throw_spread() * reach, reach);

            // A teardrop: a disc at the bead tapering down a tail that points back at the throw.
            let tail = -vec2<f32>(0.0, u_sat_tail() * size);
            let h = clamp(dot(q0 - bead, tail) / max(dot(tail, tail), 1e-6), 0.0, 1.0);
            let sd = length(q0 - (bead + tail * h)) - size * (1.0 - h);

            let w = max(u_edge(), 1e-3) * 0.6;
            let s_age = u_age() - u_sat_delay() * (reach / max(u_throw_far(), 1e-3)) - dice.z * u_sat_jitter();
            let cov = smoothstep(w, -w, sd) * live * smoothstep(0.0, max(u_sat_pop(), 1e-3), s_age);
            let wet = exp(-max(s_age, 0.0) / max(u_dry_time(), 1e-3));

            let gv = q0 - bead;
            let gl2 = dot(gv, gv);
            var radial = vec2<f32>(0.0, 1.0);
            if (gl2 > 1e-8) {
                radial = gv * inverseSqrt(gl2);
            }

            let rz = sd / max(u_ring_width(), 1e-3);
            let take = step(dens_best, cov);
            dens_best = max(dens_best, cov);
            cov_best = max(cov_best, cov);
            ring_best = max(ring_best, exp(-rz * rz) * cov);
            wet_best = mix(wet_best, wet * cov, take);
            grad_best = mix(grad_best, radial, take);
            d_best = mix(d_best, sd, take);
        }
    }

    // The paper: pigment settles into its tooth as the film dries.
    let grain = snoise(vec3<f32>(q0 * u_gran_scale(), u_seed() * 0.37)) * 0.5 + 0.5;
    let gran_amt = u_granulation() * (1.0 - 0.6 * wet_best);
    let mottle = 1.0 - gran_amt * grain;
    let density = clamp(dens_best * mottle, 0.0, 1.0);

    var alpha = clamp(cov_best * (u_film() + (1.0 - u_film()) * density) * u_opacity(), 0.0, 1.0);
    alpha *= clamp(u_fade(), 0.0, 1.0);
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    alpha *= fx.globals.z;
    if (alpha < 0.004) {
        discard;
    }

    let g = clamp(u_tint() + density * u_tint_density(), 0.0, 1.0);
    var colour = gradient4(u_color_wash(), u_color_body(), u_color_deep(), u_color_pool(), g);
    colour = mix(colour, u_color_wet(), clamp(wet_best * u_wet_darken(), 0.0, 1.0));
    colour = mix(colour, u_color_ring(), clamp(ring_best * u_ring(), 0.0, 1.0));

    // The wet gloss: the film is flat in the middle and tips outward at its edge.
    let lz = d_best / max(u_ring_width(), 1e-3);
    let lip = exp(-lz * lz);
    let tilt = u_axis_across() * grad_best.x + u_axis_along() * grad_best.y;
    let nrm = normalize(vec3<f32>(0.0, 1.0, 0.0) - tilt * (u_meniscus() * lip));
    let view_dir = normalize(view.world_position - in.world);
    let halfway = normalize(view_dir + light_dir());
    let spec = pow(max(dot(nrm, halfway), 0.0), max(u_gloss_power(), 1.0));
    colour += u_color_gloss() * (spec * u_gloss() * wet_best);

    // Ink never glows: its brightness is held under a ceiling.
    let lum = dot(colour, vec3<f32>(0.2126, 0.7152, 0.0722));
    if (lum > u_ceiling()) {
        colour *= u_ceiling() / max(lum, 1e-4);
    }
    return vec4<f32>(glow(colour), alpha);
}
