// A live liquid heightfield (after threejs-vfx's LiquidSurface.js): lava, blood, water. One
// subdivided sheet displaced in the vertex stage by four directional waves, chop, ripple packets
// and (WAVE mode) one travelling crest that curls over. The fragment stage takes its normal from
// the same field, works out how fast the skin is moving (drift, radial outflow, curl eddies and
// downhill gravity) and from that speed draws a crust that cracks along the flow, and foam.
//
// Per vertex: the unit sheet's uv (every metre comes from u_half()).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::{view_z, env_reflect};
import z3d_pack_spellbook::shaders::noise::{snoise, fbm3};
import z3d_pack_spellbook::shaders::common::{glow, light_dir, soft};

const LQ_TAU: f32 = 6.283185307179586;
// Ripple packets the sheet carries: (u, v, born, strength).
const LQ_RIPPLES: u32 = 8u;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // Metres from the sheet's centre, before displacement.
    @location(1) param: vec2<f32>,
    // Metres above the mean plane.
    @location(2) height: f32,
    // 0..1 on the crest's front face.
    @location(3) face: f32,
    @location(4) view_depth: f32,
}

// 0 at the trailing edge of the sheet, 2 * half.x at the leading edge.
fn lq_crest_front_x() -> f32 {
    return (u_wave_front() - 0.5) * u_half().x * 2.0;
}

// How much of the crest survives this far off the wave's centreline.
fn lq_crest_lateral(z: f32) -> f32 {
    let a = abs(z) / max(u_half().y, 1e-3);
    let w = clamp(u_crest_width(), 0.0, 1.0);
    return 1.0 - smoothstep(max(w - max(u_crest_feather(), 1e-3), 0.0), w, a);
}

// The crest's height in metres: a long exponential back and a short exponential face meeting
// at the front.
fn lq_crest_height_at(xz: vec2<f32>) -> f32 {
    if (u_mode() < 0.5) {
        return 0.0;
    }
    let s = xz.x - lq_crest_front_x();
    var prof = exp(-s / max(u_crest_face(), 0.01));
    if (s < 0.0) {
        prof = exp(s / max(u_crest_back(), 0.02));
    }
    // The lip breaks unevenly along its length (sampled on z alone, so a gap runs the whole
    // depth of the wave).
    let rag = fbm3(vec3<f32>(xz.y * u_crest_break_scale(), u_seed(), u_now() * 0.6)) * 0.5 + 0.5;
    prof *= mix(1.0, rag, clamp(u_crest_break(), 0.0, 1.0));
    return u_crest_height() * prof * lq_crest_lateral(xz.y);
}

// 0..1: how much this point is on the front face of the crest (the thin overhanging lip).
fn lq_crest_face_at(xz: vec2<f32>) -> f32 {
    if (u_mode() < 0.5) {
        return 0.0;
    }
    let s = xz.x - lq_crest_front_x();
    let ahead = smoothstep(0.0, max(u_crest_face(), 0.01) * 1.5, s);
    let h = lq_crest_height_at(xz) / max(u_crest_height(), 1e-3);
    return clamp(ahead * h * 2.2, 0.0, 1.0);
}

// One directional wave: height, and Gerstner's pull towards the crest.
fn lq_add_wave(acc: vec3<f32>, xz: vec2<f32>, amp: f32, len: f32, spd: f32, ang: f32) -> vec3<f32> {
    if (amp <= 0.0) {
        return acc;
    }
    let d = vec2<f32>(cos(ang), sin(ang));
    let k = LQ_TAU / max(len, 0.05);
    let phase = dot(d, xz) * k - time() * spd * k;
    let pull = d * (amp * u_steepness() * cos(phase));
    return vec3<f32>(acc.x - pull.x, acc.y + amp * sin(phase), acc.z - pull.y);
}

// Every live ripple, summed: a gaussian-enveloped cosine packet riding out from where it was
// posted, a closed-form function of its age.
fn lq_ripples_at(xz: vec2<f32>) -> f32 {
    var sum = 0.0;
    for (var i = 0u; i < LQ_RIPPLES; i++) {
        let r = u_ripples(i);
        if (r.w <= 0.0) {
            continue;
        }
        let age = u_now() - r.z;
        if (age < 0.0) {
            continue;
        }
        // The fraction becomes metres here, against this frame's half-extents.
        let c = r.xy * u_half();
        let d = length(xz - c);
        let x = d - age * u_ripple_speed();
        let env = exp(-(x * x) / max(u_ripple_width() * u_ripple_width(), 1e-4));
        let decay = exp(-age / max(u_ripple_decay(), 0.02)) / (1.0 + d / max(u_ripple_spread(), 0.05));
        sum += r.w * u_ripple_amp() * env * decay * cos(x * LQ_TAU / max(u_ripple_length(), 0.05));
    }
    return sum;
}

// The surface's displacement from the flat plane, in the sheet's own metres. `detail` is 0 in
// the vertex stage and 1 in the fragment stage (an octave finer than the grid).
fn lq_offset(xz: vec2<f32>, detail: f32) -> vec3<f32> {
    var acc = vec3<f32>(0.0);
    let amp = u_wave_amp();
    let len = u_wave_length();
    let spd = u_wave_speed();
    let ang = u_wave_angle();
    acc = lq_add_wave(acc, xz, amp.x, len.x, spd.x, ang.x);
    acc = lq_add_wave(acc, xz, amp.y, len.y, spd.y, ang.y);
    acc = lq_add_wave(acc, xz, amp.z, len.z, spd.z, ang.z);
    acc = lq_add_wave(acc, xz, amp.w, len.w, spd.w, ang.w);

    if (u_chop() > 0.0) {
        acc.y += u_chop() * fbm3(vec3<f32>(xz * u_chop_scale(), time() * u_chop_speed() + u_seed()));
    }
    if (detail > 0.0 && u_detail() > 0.0) {
        acc.y += u_detail() * detail * snoise(vec3<f32>(xz * u_detail_scale(), time() * u_detail_speed() + u_seed() * 3.1));
    }

    acc.y += lq_ripples_at(xz);

    // The curl: a throw forward in proportion to height, so the crest outruns its foot.
    let ch = lq_crest_height_at(xz);
    acc.y += ch;
    acc.x += ch * u_crest_curl();
    return acc;
}

// The surface point in the sheet's space.
fn lq_point(xz: vec2<f32>, detail: f32) -> vec3<f32> {
    let d = lq_offset(xz, detail);
    return vec3<f32>(xz.x + d.x, d.y, xz.y + d.z);
}

@vertex
fn vertex(v: Vertex) -> Out {
    let xz = (v.uv - 0.5) * (u_half() * 2.0);
    let local = lq_point(xz, 0.0);
    let place = u_anchor() + u_axis_x() * local.x + u_axis_y() * local.y + u_axis_z() * local.z;

    var o: Out;
    o.param = xz;
    o.height = local.y;
    o.face = lq_crest_face_at(xz);
    o.world = place + vec3<f32>(0.0, floor_height(), 0.0);
    o.view_depth = view_z(o.world);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

// A floor under the reflected sky, so something is always reflected.
fn lq_sky_floor(dir: vec3<f32>) -> vec3<f32> {
    let h = clamp(dir.y * 0.5 + 0.5, 0.0, 1.0);
    return mix(u_color_sky() * 0.25, u_color_sky(), pow(h, 0.65)) * u_sky_intensity();
}

// The 2-D flow of the skin at this point, metres per second.
fn lq_flow_at(xz: vec2<f32>, n_local: vec3<f32>) -> vec2<f32> {
    var f = vec2<f32>(cos(u_flow_angle()), sin(u_flow_angle())) * u_flow_speed();

    let d = length(xz) + 1e-4;
    f += (xz / d) * u_flow_radial() * exp(-d / max(u_flow_radial_fall(), 0.05));

    if (u_flow_eddy() > 0.0) {
        // The curl of one scalar field, so the eddies have no sources or sinks.
        let sc = max(u_flow_eddy_scale(), 0.02);
        let e = 0.5 / sc;
        let t = time() * u_flow_eddy_speed();
        let n0 = snoise(vec3<f32>(xz * sc, t));
        let nx = snoise(vec3<f32>((xz + vec2<f32>(e, 0.0)) * sc, t));
        let nz = snoise(vec3<f32>((xz + vec2<f32>(0.0, e)) * sc, t));
        let grad = vec2<f32>(nx - n0, nz - n0) / e;
        f += vec2<f32>(grad.y, -grad.x) * u_flow_eddy();
    }

    // Downhill: n.xz / n.y for a heightfield.
    f += (n_local.xz / max(n_local.y, 0.15)) * u_flow_gravity();
    return f;
}

// The crack field: 0 deep inside a plate of skin, 1 on a seam (the zero crossing of an fbm).
fn lq_crack_field(q: vec2<f32>) -> f32 {
    let n = fbm3(vec3<f32>(q, u_seed() * 7.3));
    return 1.0 - smoothstep(0.0, max(u_crack_width(), 1e-3), abs(n));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // The normal, by differencing the whole displaced point (so an overhang is lit as one).
    let e = max(u_normal_eps(), 1e-3);
    let px = lq_point(in.param + vec2<f32>(e, 0.0), 1.0) - lq_point(in.param - vec2<f32>(e, 0.0), 1.0);
    let pz = lq_point(in.param + vec2<f32>(0.0, e), 1.0) - lq_point(in.param - vec2<f32>(0.0, e), 1.0);
    let n_local = normalize(cross(pz, px) + vec3<f32>(0.0, 1e-6, 0.0));
    var n = normalize(u_axis_x() * n_local.x + u_axis_y() * n_local.y + u_axis_z() * n_local.z);

    let v = normalize(view.world_position - in.world);
    // The curl folds the sheet: light both faces.
    if (dot(n, v) < 0.0) {
        n = -n;
    }

    // The flow, and so the speed.
    var speed = 0.0;
    var flow = vec2<f32>(0.0);
    if (u_crust() > 0.001 || u_foam_speed() > 0.001) {
        flow = lq_flow_at(in.param, n_local);
        speed = length(flow);
    }

    // The crust: skin where the surface is slow, bare melt where it is fast.
    var skin = 0.0;
    var seam = 0.0;
    if (u_crust() > 0.001) {
        var cover = 1.0 - smoothstep(u_crust_form(), max(u_crust_break(), u_crust_form() + 1e-3), speed);
        // The first skin takes a moment to chill.
        cover *= smoothstep(0.0, max(u_crust_form_time(), 1e-3), u_now());
        cover *= clamp(u_crust(), 0.0, 1.0);

        // A frame built from the flow, squashed along it so the seams run with the pour.
        var fdir = vec2<f32>(1.0, 0.0);
        if (speed > 1e-4) {
            fdir = flow / speed;
        }
        let fperp = vec2<f32>(-fdir.y, fdir.x);
        let q = vec2<f32>(dot(in.param, fdir) / max(u_crack_stretch(), 0.05), dot(in.param, fperp)) * u_crack_scale();

        // Two layers advected half a period out of step and cross-faded, so the pattern never
        // smears past half a period.
        let period = max(u_crust_period(), 0.05);
        let ph = time() / period;
        let p0 = fract(ph);
        let p1 = fract(ph + 0.5);
        let fq = vec2<f32>(speed / max(u_crack_stretch(), 0.05), 0.0) * u_crack_scale() * u_crust_advect();
        let w = abs(1.0 - 2.0 * p0);
        let ca = lq_crack_field(q - fq * (p0 * period));
        let cb = lq_crack_field(q - fq * (p1 * period));
        let crack = mix(cb, ca, w);

        seam = crack * cover;
        skin = cover * (1.0 - crack);

        if (u_crust_bump() > 0.001) {
            // The seams are grooves: the skin's normal tilts across them.
            let bump = mix(lq_crack_field(q + vec2<f32>(0.0, 0.35) - fq * (p1 * period)), lq_crack_field(q + vec2<f32>(0.0, 0.35) - fq * (p0 * period)), w);
            let perp_w = normalize(u_axis_x() * fperp.x + u_axis_z() * fperp.y);
            n = normalize(n + perp_w * (bump - crack) * cover * u_crust_bump() * 2.0);
        }
    }

    // Lighting: wrapped diffuse, Blinn-Phong, fresnel reflection of the sky.
    let l = light_dir();
    let ndl = dot(n, l);
    let ndv = clamp(dot(n, v), 0.0, 1.0);
    let lam = clamp(ndl * 0.5 + 0.5, 0.0, 1.0);
    let lit = u_ambient() + (1.0 - u_ambient()) * lam;

    let h = normalize(l + v);
    var spec = pow(max(dot(n, h), 0.0), max(u_shininess(), 1.0)) * u_specular();
    // Skin is matte, melt is glass.
    spec *= mix(1.0, 0.12, skin);

    var fres = clamp((0.02 + 0.98 * pow(1.0 - ndv, 5.0)) * u_fresnel(), 0.0, 1.0);
    fres *= mix(1.0, 0.15, skin);

    let refl = reflect(-v, n);
    var env = env_reflect(refl, 0.0) * u_env_intensity();
    env = max(env, lq_sky_floor(refl));

    // The body: thicker liquid (a crest) is deeper in colour.
    var thick = clamp((in.height + u_pool_depth()) * u_depth_tint(), 0.0, 1.0);
    thick = 1.0 - exp(-thick * 2.0);
    let body = mix(u_color_shallow(), u_color_deep(), thick) * lit;

    // The thin front face of a breaking wave is lit from behind.
    let through = pow(clamp(dot(v, -l), 0.0, 1.0), 2.0);
    let sss = u_color_shallow() * (in.face * u_translucency() * (0.35 + 0.65 * through));

    // Foam: the speckle is sharp, only its density varies smoothly.
    var foam = 0.0;
    if (u_foam() > 0.001) {
        let sp = fbm3(vec3<f32>(in.param * u_foam_scale(), time() * 0.7 + u_seed())) * 0.5 + 0.5;
        let bias = clamp(in.face * u_foam_crest() + smoothstep(u_crust_form(), max(u_crust_break(), u_crust_form() + 1e-3), speed) * u_foam_speed() + clamp(in.height * 2.0, 0.0, 1.0) * 0.25, 0.0, 1.4);
        let threshold = mix(0.95, 0.34, clamp(bias, 0.0, 1.0));
        foam = smoothstep(threshold, threshold + 0.14, sp);
        foam = pow(foam, max(u_foam_sharp(), 0.2)) * clamp(bias * 1.4, 0.0, 1.0) * u_foam();
    }

    var color = mix(body, env + u_color_spec() * spec, fres);
    color += u_color_spec() * spec * (1.0 - fres);
    color += sss;

    // The crust goes over everything the melt was doing: it is opaque rock.
    color = mix(color, u_color_crust() * (u_ambient() + (1.0 - u_ambient()) * lam), skin);

    let emissive = u_color_hot() * (1.0 - skin) * u_emissive()
        + u_color_seam() * seam * u_seam_glow()
        + u_color_hot() * clamp(speed / max(u_crust_break(), 0.01), 0.0, 1.0) * (1.0 - skin) * u_melt_glow();
    color += emissive;

    color = mix(color, u_color_foam() * (0.5 + 0.5 * lit), foam);
    color *= u_glow() * u_global_glow() * mix(0.7, 1.0, u_shader_intensity());

    // The waterline: a ragged edge of a fixed physical size.
    let nq = in.param / max(u_half(), vec2<f32>(1e-3));
    var r = mix(max(abs(nq.x), abs(nq.y)), length(nq), clamp(u_round(), 0.0, 1.0));
    let jag = fbm3(vec3<f32>(in.param * u_edge_scale(), u_seed() * 5.7)) * 0.5 + 0.5;
    r *= mix(1.0, 0.7 + 0.6 * jag, clamp(u_edge_noise(), 0.0, 1.0));
    let mask = 1.0 - smoothstep(max(u_fill() - u_edge_soft(), 0.0), u_fill(), r);

    var alpha = mask * u_opacity();
    // The folded lip is a thin sheet: you can see through it.
    alpha *= 1.0 - in.face * clamp(u_translucency() * 0.4, 0.0, 0.85);
    alpha = clamp(alpha + foam * 0.5, 0.0, 1.0);

    alpha *= soft(in.clip, in.view_depth, max(u_contact_fade(), 1e-3));
    if (alpha < 0.004) {
        discard;
    }
    return vec4<f32>(glow(color), alpha * fx.globals.z);
}
