// The prism's fan (after threejs-vfx's PrismMaterial.js, the fan): up to eight coloured child
// beams in one draw. A child's index picks its bearing around the axis, its colour and how hard
// it bends: the throw ramps from the first child to the last, so the fan opens in spectral order.
// The bow is sin(pi t^b), zero at the prism and at the target, so every child leaves at an angle
// and lands where the white lance was aimed. A camera-facing ribbon with a hot core and a halo
// summed in one fragment.
//
// Per vertex: position = (t along the child 0..1, side -1 or 1, 0); a.x = the child's index.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::hash11;
import z3d_pack_spellbook::shaders::common::{glow, soft};

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
const MAX_CHILDREN: f32 = 8.0;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) t: f32,
    @location(1) side: f32,
    @location(2) flash: f32,
    @location(3) view_depth: f32,
    @location(4) tint: vec3<f32>,
}

// One child's axis point at t (0 at the prism, 1 at the target). `order` is its place in the
// spectrum, 0..1.
fn child_point(t: f32, order: f32, bearing: f32, n1: vec3<f32>, n2: vec3<f32>) -> vec3<f32> {
    let axis = mix(u_prism(), u_target(), t);

    let bow = pow(max(sin(PI * pow(clamp(t, 0.0, 1.0), max(u_bow_bias(), 0.05))), 0.0), max(u_bow_curve(), 0.05));
    var amp = u_spread() * mix(1.0, u_dispersion(), order);
    // A slow ripple travelling down the beam.
    amp *= 1.0 + u_wave() * sin(TAU * (t * u_wave_scale() - time() * u_wave_speed()) + order * 4.0);

    let angle = bearing + time() * u_spin() * TAU;
    let offset = vec2<f32>(cos(angle), sin(angle)) * amp * bow;
    return axis + n1 * offset.x + n2 * offset.y;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let strand = v.a.x;
    let count = max(u_count(), 1.0);
    // Children past the count are not drawn.
    if (strand > min(count, MAX_CHILDREN) - 0.5) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }

    let t = v.position.x;
    o.t = t;
    o.side = v.position.y;

    // The frame the fan opens in.
    let delta = u_target() - u_prism();
    let span = max(length(delta), 0.01);
    let dir = delta / span;
    var n1 = u_side() - dir * dot(u_side(), dir);
    if (length(n1) > 1e-4) {
        n1 = normalize(n1);
    } else {
        n1 = normalize(cross(dir, vec3<f32>(0.0, 1.0, 0.0)));
    }
    let n2 = normalize(cross(dir, n1));

    // Which child this is.
    var order = 0.0;
    if (count > 1.0) {
        order = strand / (count - 1.0);
    }
    let bearing = (strand / count) * TAU + u_seed();

    let tint = u_child_color(u32(clamp(strand, 0.0, MAX_CHILDREN - 1.0))).xyz;
    o.tint = mix(tint, u_color_collapse(), clamp(u_white(), 0.0, 1.0));

    let here = child_point(t, order, bearing, n1, n2);

    // A camera-facing ribbon.
    let step_size = 0.02;
    var ahead = t + step_size;
    var flip = 1.0;
    if (ahead > 1.0) {
        ahead = t - step_size;
        flip = -1.0;
    }
    let next = child_point(ahead, order, bearing, n1, n2);
    var tangent = (next - here) * flip;
    if (length(tangent) > 1e-5) {
        tangent = normalize(tangent);
    } else {
        tangent = dir;
    }

    let floor_lift = vec3<f32>(0.0, floor_height(), 0.0);
    let to_camera = normalize(view.world_position - (here + floor_lift));
    var binormal = cross(tangent, to_camera);
    let bl = length(binormal);
    if (bl > 1e-4) {
        binormal = binormal / bl;
    } else {
        binormal = n1;
    }

    // Width, with a per-child blink.
    let flash = mix(1.0, hash11(floor(time() * u_flicker_speed()) + strand * 3.7 + u_seed()), u_flicker());
    o.flash = flash;
    let half_width = u_width() * mix(1.0, u_width_tip(), t) * flash * u_fade();

    let world = here + binormal * o.side * half_width + floor_lift;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

// smoothstep with its edges either way round.
fn ramp(e0: f32, e1: f32, x: f32) -> f32 {
    let k = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return k * k * (3.0 - 2.0 * k);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // Ahead of the front there is no child yet: clipped, never scaled.
    let tip = max(u_tip_length(), 1e-3);
    let drawn = ramp(u_progress(), u_progress() - tip, in.t);
    if (drawn <= 0.002) {
        discard;
    }

    let v = clamp(abs(in.side), 0.0, 1.0);

    // Two profiles in one fragment: the core in the first core_width of the ribbon, the halo
    // over all of it.
    let core = pow(clamp(1.0 - v / max(u_core_width(), 1e-3), 0.0, 1.0), max(u_core_sharp(), 0.05));
    let halo = pow(1.0 - v, max(u_halo_falloff(), 0.05)) * u_halo_opacity();

    var color = in.tint * (core * 0.35 + halo);
    color += u_color_core() * core * core;
    color += u_color_core() * ramp(u_progress() - tip * 2.0, u_progress(), in.t) * u_tip_glow();

    var alpha = (core + halo) * drawn * in.flash * u_fade() * u_opacity();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.003) {
        discard;
    }

    color *= u_glow() * u_global_glow();
    return vec4<f32>(glow(color) * alpha, 0.0);
}
