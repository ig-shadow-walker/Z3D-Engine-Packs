// A tube of light along a path (after threejs-vfx's vfx/Tube.js): a rod drawn three times, as a
// core weighted towards its axis, a sheath weighted towards its silhouette and a wide halo that
// is only silhouette. u_layer(): 0 core, 1 sheath, 2 halo. u_path() is the shape of its axis:
//   0 STRAIGHT a chord from the origin to the target
//   1 WHIP     a loop travelling from the handle to the tip, eating length as it goes
//   2 FUNNEL   a vortex profile standing on its origin, leaning and precessing
//   3 VINE     grows from its base, tapers to nothing, recoils on a spring
//   4 ARC      a bow with an apex that can sit anywhere along the chord
//
// The mesh is a tube in parameter space: position.x runs 0..1 from the origin to the target
// and position.y 0..1 once around. The column is built whole and clipped to u_progress(), so
// its shape never changes as its front travels.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::{snoise, ridged};
import z3d_pack_spellbook::shaders::common::{glow, soft};
import z3d_pack_spellbook::vfx::hook_fields::{disrupt_at, disrupt_shade};

const TUBE_PI: f32 = 3.141592653589793;
const TUBE_TAU: f32 = 6.283185307179586;
// The length a whip's loop eats, per (amplitude² / width): the integral of the loop's slope².
const WHIP_EATEN: f32 = 0.6266571;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // 0 at the origin, 1 at the target.
    @location(0) t: f32,
    // The angle round the barrel, with the vortex's spin.
    @location(1) spin: f32,
    // 1 looking down the barrel, 0 at the silhouette.
    @location(2) facing: f32,
    // Metres in front of the camera.
    @location(3) view_depth: f32,
    // The disruption field here (scene hooks).
    @location(4) disrupt: f32,
}

// The half-width at t along the column, in metres.
fn tube_radius(t: f32) -> f32 {
    let u = clamp(t, 0.0, 1.0);
    let path = u_path();
    var r: f32;
    if (path > 1.5 && path < 2.5) {
        let skirt = u_skirt_flare() * pow(1.0 - smoothstep(0.0, max(u_skirt_height(), 1e-3), u), max(u_skirt_curve(), 0.05));
        let mouth = u_mouth_flare() * pow(smoothstep(min(u_mouth_start(), 0.99), 1.0, u), max(u_mouth_curve(), 0.05));
        r = u_throat() + skirt + mouth;
    } else if (path > 2.5 && path < 3.5) {
        // The front is the length: the taper is measured from the growing tip.
        let s = clamp(u / max(u_grow(), 1e-3), 0.0, 1.0);
        r = u_radius() * pow(1.0 - s, max(u_tip_taper(), 0.01));
    } else {
        r = mix(u_radius_near(), u_radius(), pow(u, max(u_radius_curve(), 0.01)));
        r *= 1.0 + u_flare() * smoothstep(1.0 - max(u_flare_width(), 1e-3), 1.0, u);
    }
    // Pressure waves travelling along it.
    r *= 1.0 + u_throb() * sin((u * u_throb_scale() - time() * u_throb_speed()) * TUBE_TAU);
    return max(r * u_radius_scale() * u_width_fade(), 1e-4);
}

// The column's frame: its direction and length, two normals round it, and the world's up and
// side made square to it.
struct TubeFrame {
    dir: vec3<f32>,
    span: f32,
    n1: vec3<f32>,
    n2: vec3<f32>,
    up: vec3<f32>,
    side: vec3<f32>,
}

fn tube_frame() -> TubeFrame {
    var f: TubeFrame;
    let delta = u_target() - u_origin();
    f.span = max(length(delta), 0.01);
    f.dir = delta / f.span;

    let lateral = u_side() - f.dir * dot(u_side(), f.dir);
    if (length(lateral) > 1e-4) {
        f.n1 = normalize(lateral);
    } else {
        f.n1 = normalize(cross(f.dir, vec3<f32>(0.0, 1.0, 0.0)));
    }
    f.n2 = normalize(cross(f.dir, f.n1));

    // When the axis is vertical (a funnel) n1 is already level, so the precession stays flat.
    let vertical = vec3<f32>(0.0, 1.0, 0.0) - f.dir * f.dir.y;
    if (length(vertical) > 1e-4) {
        f.up = normalize(vertical);
    } else {
        f.up = f.n1;
    }
    f.side = normalize(cross(f.dir, f.up));
    return f;
}

fn whip_cumulative(x: f32) -> f32 {
    return smoothstep(-1.6, 1.6, x);
}

// The point on the axis at t, in cast space. `drive`: the whip's loop position.
fn tube_axis(t: f32, drive: f32, f: TubeFrame) -> vec3<f32> {
    var axial = t;
    var lateral = vec3<f32>(0.0);
    let path = u_path();

    if (path > 0.5 && path < 1.5) {
        let w = max(u_wave_width(), 1e-3);
        let x = (t - drive) / w;
        let lobe = exp(-x * x);
        let amp = u_wave_amp() * mix(1.0, u_wave_gain(), pow(clamp(drive, 0.0, 1.0), max(u_wave_curve(), 0.05)));
        // A whip doesn't stretch: the length the loop eats comes out of the axial extent.
        axial = t - WHIP_EATEN * amp * amp / w * whip_cumulative(x);
        lateral = (f.up * cos(u_wave_roll()) + f.side * sin(u_wave_roll())) * amp * lobe * f.span;
        lateral -= f.up * u_sag() * sin(clamp(t, 0.0, 1.0) * TUBE_PI);
    } else if (path > 1.5 && path < 2.5) {
        // The whole column leans and precesses, weighted to the top so the foot stays planted.
        let ang = (time() * u_sway_speed() + t * u_sway_scale()) * TUBE_TAU + u_seed() * 6.283;
        lateral = (f.side * cos(ang) + f.up * sin(ang)) * u_sway() * pow(clamp(t, 0.0, 1.0), max(u_sway_curve(), 0.05));
    } else if (path > 2.5 && path < 3.5) {
        // u_recoil() is the spring: 1 at rest, under 1 hauled back, over 1 overshooting.
        axial = t * u_recoil();
        let coil = (t * u_meander_turns() + u_seed()) * TUBE_TAU;
        lateral = (f.n1 * cos(coil) + f.n2 * sin(coil)) * u_meander() * t;
        lateral += f.side * u_recoil_sway() * (1.0 - u_recoil()) * sin(clamp(t, 0.0, 1.0) * TUBE_PI);
    } else if (path > 3.5) {
        // A skewed bell, so the apex can sit anywhere along the chord.
        let b = clamp(u_arc_bias(), 0.05, 0.95);
        var k = (1.0 - t) / (1.0 - b);
        if (t < b) {
            k = t / b;
        }
        let bell = pow(smoothstep(0.0, 1.0, clamp(k, 0.0, 1.0)), max(u_arc_curve(), 0.05));
        lateral = f.up * u_arc_height() * bell + f.side * u_arc_lateral() * bell;
    }

    let p = u_origin() + f.dir * (axial * f.span) + lateral;

    // Smooth drift, pinned at both ends.
    let ends = sin(clamp(t, 0.0, 1.0) * TUBE_PI);
    let dx = snoise(vec3<f32>(t * u_wander_scale(), time() * u_wander_speed(), u_seed()));
    let dy = snoise(vec3<f32>(t * u_wander_scale() + 31.7, time() * u_wander_speed(), u_seed() + 7.3));
    return p + (f.n1 * dx + f.n2 * dy) * u_wander() * ends;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let f = tube_frame();

    let t = v.position.x;
    let angle = v.position.y * TUBE_TAU;
    let nrm = f.n1 * cos(angle) + f.n2 * sin(angle);

    // The vortex spins by turning the lookup, not the mesh.
    let sa = angle + (u_spin() * time() + u_spin_twist() * t) * TUBE_TAU;

    let rip = snoise(vec3<f32>(cos(sa) * u_ripple_bands(), sin(sa) * u_ripple_bands(), t * u_ripple_scale() - time() * u_ripple_speed() + u_seed()));
    let r = tube_radius(t) * (1.0 + u_ripple() * rip);

    var drive = 0.0;
    if (u_path() > 0.5 && u_path() < 1.5) {
        drive = u_wave_phase();
    }

    let here = tube_axis(t, drive, f) + nrm * r;
    let world = here + vec3<f32>(0.0, floor_height(), 0.0);

    o.t = t;
    o.spin = sa;
    o.facing = abs(dot(normalize(view.world_position - world), nrm));
    o.disrupt = disrupt_at(world, u_disrupt_region(), u_disrupt_power());
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // Ahead of the leading edge there is no tube yet.
    let tip = max(u_tip_length(), 1e-3);
    let drawn = smoothstep(u_progress(), u_progress() - tip, in.t);
    if (drawn <= 0.002) {
        discard;
    }

    // Filaments stretched hard along the axis and crawling with the flow.
    let flow = ridged(vec3<f32>(in.t * u_streak_scale() - time() * u_flow_speed(), cos(in.spin) * u_streak_bands(), sin(in.spin) * u_streak_bands() + u_seed()));
    let streak = smoothstep(mix(0.42, 0.86, clamp(u_streak_sharp(), 0.0, 1.0)), 0.99, flow) * u_streak();

    let facing = clamp(in.facing, 0.0, 1.0);
    let axisward = pow(facing, max(u_core_sharp(), 0.05));
    let rim = pow(1.0 - facing, max(u_edge_power(), 0.05));

    var color: vec3<f32>;
    var alpha: f32;
    let layer = u_layer();
    if (layer < 0.5) {
        color = mix(u_color_inner(), u_color_core(), clamp(0.35 + streak, 0.0, 1.0));
        alpha = u_core_fill() * mix(0.28, 1.0, axisward) + streak * 0.35;
    } else if (layer < 1.5) {
        color = mix(u_color_outer(), u_color_inner(), clamp(rim * 0.55 + streak, 0.0, 1.0));
        color += u_color_core() * streak * u_streak_glow();
        alpha = rim * u_sheath_rim() + u_sheath_fill() * mix(0.12, 1.0, axisward) + streak * 0.4;
    } else {
        let wide = pow(1.0 - facing, max(u_halo_rim(), 0.05));
        color = mix(u_color_halo(), u_color_outer(), wide);
        alpha = wide;
    }

    // Rings along the length: vine nodes, pressure bands.
    if (u_bands() > 0.0) {
        let b = 0.5 + 0.5 * sin((in.t * u_bands() - time() * u_band_speed()) * TUBE_TAU);
        alpha *= mix(1.0, pow(b, max(u_band_sharp(), 0.05)), clamp(u_band_depth(), 0.0, 1.0));
    }

    let muzzle = smoothstep(u_muzzle_length(), 0.0, in.t);
    color += u_color_core() * muzzle * u_muzzle_glow();
    alpha += muzzle * u_muzzle_glow() * 0.2;

    let lead = smoothstep(u_progress() - tip * 2.0, u_progress(), in.t);
    color += u_color_core() * lead * u_tip_glow();
    alpha += lead * u_tip_glow() * 0.18;

    alpha *= drawn * u_fade() * u_opacity() * u_layer_opacity();
    if (alpha < 0.003) {
        discard;
    }

    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.003) {
        discard;
    }

    color *= u_glow() * u_global_glow();

    // Last, on the finished fragment: the disruption field drains, dims and shatters it.
    let shaded = disrupt_shade(color, alpha, in.disrupt, in.clip.xy, u_disrupt_power(), u_disrupt_shard());
    if (shaded.a < 0.003) {
        discard;
    }

    return vec4<f32>(glow(shaded.rgb) * shaded.a * fx.globals.z, 0.0);
}
