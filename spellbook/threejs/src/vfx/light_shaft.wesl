// Light in air (after threejs-vfx's vfx/LightShaft.js): volumetric shafts, each pixel a real
// in-scattering integral along the view ray through a cone of lit air, clamped by the scene's
// depth, landing in a bright band on the ground that comes from the same integral.
//
// The hull is only a bound. Every shaft's primitive (mouth, axis, length, the two radii) reaches
// the fragment stage and the fragment solves against that, not against the triangles. It is
// drawn from its back faces with no depth test, so every view ray into it gets exactly one
// fragment, and occlusion is part of the integral: the march stops at the scene's depth.
//
// The brightness is multiplied by the Henyey-Greenstein phase of the angle between the view ray
// and the shaft's own axis, so a shaft seen nearly end-on is several times brighter than one seen
// across.
//
// Per vertex: position on a capped unit cylinder (radius 1, height 1, centred, +0.5 at the
// mouth); a.x = the shaft's index; dice = its four unitless rolls. Every metre is worked out
// here from the numbers each frame.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::scene_view_z;
import z3d_pack_spellbook::shaders::noise::{hash13, hash31, snoise};
import z3d_pack_spellbook::shaders::common::glow;

const SL_TAU: f32 = 6.283185307179586;

const SL_SINGLE: i32 = 0;
const SL_LINE: i32 = 1;
const SL_RING: i32 = 2;
const SL_SCATTER: i32 = 3;

// A hard ceiling on the march; u_max_steps() is the shaft's own cap.
const SL_STEP_CAP: i32 = 256;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) dice: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) mouth: vec3<f32>,
    // Unit, pointing down the shaft.
    @location(2) axis: vec3<f32>,
    // x: radius at the mouth, y: at the foot, z: length.
    @location(3) radii: vec3<f32>,
    // x: the shaft's amplitude, y: its seed.
    @location(4) shaft: vec2<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let index = v.a.x;
    let dice = v.dice;
    let count = u_count();

    // Past the count: off screen.
    if (index > count - 0.5) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }

    var slot = 0.5;
    if (count > 1.5) {
        slot = index / (count - 1.0);
    }

    // Where this shaft stands.
    var offset = vec3<f32>(0.0);
    let rank = i32(u_layout() + 0.5);
    if (rank == SL_LINE) {
        offset = u_along() * ((index - (count - 1.0) * 0.5) * u_spacing());
    } else if (rank == SL_RING) {
        let bearing = SL_TAU * (index / max(count, 1.0)) + u_seed();
        offset = (u_side() * cos(bearing) + u_along() * sin(bearing)) * u_ring();
    } else if (rank == SL_SCATTER) {
        let bearing = SL_TAU * dice.x;
        let reach = sqrt(dice.y) * u_ring();
        offset = (u_side() * cos(bearing) + u_along() * sin(bearing)) * reach;
    }
    offset += (u_side() * (dice.z - 0.5) + u_along() * (dice.w - 0.5)) * u_scatter();

    // How big it is.
    let len = max(u_length() * (1.0 + (dice.x - 0.5) * u_length_jitter()), 0.05);
    let jr = 1.0 + (dice.y - 0.5) * u_radius_jitter();
    let r_mouth = max(u_radius_mouth() * jr, 0.01);
    let r_foot = max(u_radius_foot() * jr, 0.01);

    let axis = normalize(-u_up());
    let foot = u_anchor() + offset + vec3<f32>(0.0, floor_height(), 0.0);
    let mouth = foot - axis * len;

    // The sweep: a window travelling down the rank.
    var window = 1.0;
    if (u_sweep_width() < 0.999) {
        let d = abs(slot - u_sweep()) / max(u_sweep_width(), 1e-3);
        window = 1.0 - smoothstep(0.6, 1.0, d);
    }

    o.mouth = mouth;
    o.axis = axis;
    o.radii = vec3<f32>(r_mouth, r_foot, len);
    o.shaft = vec2<f32>(u_fade() * window, dice.z * 37.0 + index * 11.7 + u_seed());

    // The bound: position.y is +0.5 at the mouth and -0.5 at the foot, so one expression places
    // the wall and the caps. The basis is the one the fragment stage derives.
    let k = 0.5 - v.position.y;
    let rad = mix(r_mouth, r_foot, k) * u_hull_pad();
    var up_ref = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(axis.y) > 0.95) {
        up_ref = vec3<f32>(1.0, 0.0, 0.0);
    }
    let perp_a = normalize(cross(up_ref, axis));
    let perp_b = cross(axis, perp_a);
    let world = mouth + axis * (k * len) + (perp_a * v.position.x + perp_b * v.position.z) * rad;

    o.world = world;
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

// Henyey-Greenstein, normalised so g = 0 gives exactly 1. `c` is the cosine between the way the
// light travels and the way back to the eye.
fn shaft_phase(g: f32, c: f32) -> f32 {
    let gg = clamp(g, -0.95, 0.95);
    let d = 1.0 + gg * gg - 2.0 * gg * c;
    return (1.0 - gg * gg) / pow(max(d, 1e-4), 1.5);
}

// The canopy the light came through: fixed across the shaft, so gaps are gaps.
fn shaft_gobo(cross2: vec2<f32>, seed: f32) -> f32 {
    if (u_gobo() <= 0.0) {
        return 1.0;
    }
    let n = snoise(vec3<f32>(cross2 * u_gobo_scale(), seed + time() * u_gobo_drift()));
    return mix(1.0, smoothstep(-u_gobo_bias(), u_gobo_bias() + 0.4, n), u_gobo());
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let amp = in.shaft.x;
    if (amp <= 0.002) {
        discard;
    }

    let ro = view.world_position;
    let rd = normalize(in.world - ro);

    let o_m = in.mouth;
    let d_ax = in.axis;
    let len = in.radii.z;
    let r_mouth = in.radii.x;
    let r_foot = in.radii.y;
    let r_max = max(r_mouth, r_foot);

    // How far the ray may go before something opaque stops it.
    let ahead = -(view.view_from_world * vec4<f32>(rd, 0.0)).z;
    var s_scene = 1e6;
    if (abs(ahead) > 1e-4) {
        s_scene = scene_view_z(in.clip) / ahead;
    }
    if (s_scene < 0.0) {
        s_scene = 1e6;
    }

    // The axial slab: 0 <= a <= len.
    let w = ro - o_m;
    let a0 = dot(w, d_ax);
    let ad = dot(rd, d_ax);
    var s_near = 0.0;
    var s_far = 1e6;
    if (abs(ad) > 1e-5) {
        let s1 = -a0 / ad;
        let s2 = (len - a0) / ad;
        s_near = min(s1, s2);
        s_far = max(s1, s2);
    } else if (a0 < 0.0 || a0 > len) {
        discard;
    }

    // The enclosing cylinder.
    let wp = w - d_ax * a0;
    let rp = rd - d_ax * ad;
    let qa = dot(rp, rp);
    let qb = 2.0 * dot(wp, rp);
    let qc = dot(wp, wp) - r_max * r_max;
    if (qa > 1e-6) {
        let disc = qb * qb - 4.0 * qa * qc;
        if (disc < 0.0) {
            discard;
        }
        let sq = sqrt(disc);
        s_near = max(s_near, (-qb - sq) / (2.0 * qa));
        s_far = min(s_far, (-qb + sq) / (2.0 * qa));
    } else if (qc > 0.0) {
        discard;
    }

    s_near = max(s_near, 0.0);
    // Past the scene's surface and the contact feather there's nothing left to integrate.
    s_far = min(s_far, s_scene + u_contact());
    if (s_far <= s_near) {
        discard;
    }

    // March.
    let steps = clamp(u_steps(), 4.0, u_max_steps());
    let ds = (s_far - s_near) / steps;
    let dither = u_jitter() * (hash13(vec3<f32>(in.clip.xy, time() * 60.0)) - 0.5);
    var s = s_near + ds * (0.5 + dither);

    // A basis across the shaft.
    var up_ref = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(d_ax.y) > 0.95) {
        up_ref = vec3<f32>(1.0, 0.0, 0.0);
    }
    let side_a = normalize(cross(up_ref, d_ax));
    let side_b = cross(d_ax, side_a);

    var acc_mouth = 0.0;
    var acc_foot = 0.0;
    var acc_mote = 0.0;

    for (var i = 0; i < SL_STEP_CAP; i++) {
        if (f32(i) >= steps) {
            break;
        }

        let p = ro + rd * s;
        let a = dot(p - o_m, d_ax);
        let k = clamp(a / len, 0.0, 1.0);

        let off = (p - o_m) - d_ax * a;
        let rad = mix(r_mouth, r_foot, k);
        let r2 = dot(off, off);
        // A gaussian falloff, not an edge.
        let fall = exp(-r2 / max(rad * rad * u_soft(), 1e-6));

        if (fall > 0.0015) {
            let cross2 = vec2<f32>(dot(off, side_a), dot(off, side_b));
            let gate = shaft_gobo(cross2, in.shaft.y);
            // Thinner near the mouth, never zero there.
            let axial = mix(u_axial_mouth(), 1.0, pow(k, max(u_axial_curve(), 0.001)));
            // The soft intersection: the medium stops over `contact` metres before the scene.
            let feather = smoothstep(0.0, max(u_contact(), 1e-3), s_scene - s);
            let dens = fall * gate * axial * feather;
            let trans = exp(-max(u_extinct(), 0.0) * a);
            let lit = dens * trans;

            acc_mouth += lit * (1.0 - k);
            acc_foot += lit * k;

            if (u_mote() > 0.0) {
                let q = p * u_mote_scale() + vec3<f32>(0.0, time() * u_mote_fall(), 0.0);
                let ci = floor(q);
                let cf = fract(q);
                let mo = hash31(dot(ci, vec3<f32>(7.13, 113.17, 31.71)));
                let md = length(cf - mo);
                acc_mote += smoothstep(max(u_mote_size(), 1e-3), 0.0, md) * lit;
            }
        }

        s += ds;
    }

    let scale = ds * u_density();
    acc_mouth *= scale;
    acc_foot *= scale;
    acc_mote *= scale;

    // Anisotropy: looking up the shaft towards its mouth is the forward lobe.
    let phase = shaft_phase(u_anisotropy(), dot(d_ax, -rd));

    // The band on the ground: where the ray stopped inside the shaft's footprint near its foot
    // plane, the landed light bounces back with the same falloff, gaps and extinction.
    var pool = 0.0;
    if (u_bounce() > 0.0 && s_scene < 1e5) {
        let hit = ro + rd * s_scene;
        let ha = dot(hit - o_m, d_ax);
        let hoff = (hit - o_m) - d_ax * ha;
        let hk = clamp(ha / len, 0.0, 1.0);
        let hrad = mix(r_mouth, r_foot, hk);
        let hfall = exp(-dot(hoff, hoff) / max(hrad * hrad * u_pool_soft(), 1e-6));
        let band = 1.0 - smoothstep(0.0, max(u_land_band(), 1e-3), abs(ha - len));
        let hcross = vec2<f32>(dot(hoff, side_a), dot(hoff, side_b));
        // Lambert against a level receiver.
        let lambert = clamp(-d_ax.y, 0.0, 1.0);
        pool = hfall * band * shaft_gobo(hcross, in.shaft.y) * exp(-max(u_extinct(), 0.0) * ha) * lambert;
    }

    let gain = amp * u_intensity() * u_shader_intensity();
    var rgb = (u_color_mouth() * acc_mouth + u_color_foot() * acc_foot) * phase;
    rgb += u_color_mote() * (acc_mote * u_mote());
    rgb += u_color_pool() * (pool * u_bounce());
    rgb *= gain;

    let lum = max(max(rgb.r, rgb.g), rgb.b);
    if (lum < 0.003) {
        discard;
    }

    // Added once.
    return vec4<f32>(glow(rgb * u_global_glow()), 0.0);
}
