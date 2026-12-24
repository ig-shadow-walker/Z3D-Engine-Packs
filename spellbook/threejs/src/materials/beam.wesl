// A beam (after threejs-vfx's BeamMaterial.js): a sustained column of light from a pair of hands
// to the point it burns into, drawn in six passes (`BEAM_PASS`, set a shape):
//   0 the core: narrow, brightest where the view runs down the barrel (a solid white rod);
//   1 the shell: the sheath, weighted to its rim so it reads as hollow;
//   2 the halo: widest, nothing but a rim;
//   3 the coils: ribbons spiralling around the column;
//   4 the shock discs racing downrange;
//   5 the charge held in the caster's hands.
// Rim-weighted outside, axis-weighted inside, both faces adding: a volume integral, cheaply.
// The column's radius and axis are worked out here a vertex, so the tube, the coils and the
// discs stay welded to each other whatever the settings.
//
// Per vertex: the column (0..2): position (t along, a once around, 0). The coils: position
// (t, side -1 or 1, 0), a.x the ribbon's index. The discs: position (band 0 inner or 1 outer,
// a once around, 0), a.x the disc's index. The charge: position on the unit sphere.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::{hash11, snoise, fbm4, ridged};
import z3d_pack_spellbook::shaders::common::{glow, soft};

const BEAM_PASS: i32 = 0;

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) t: f32,
    @location(1) view_depth: f32,
    // The column: (a, facing). The coils: (side, 0). The discs: (band, phase). The charge:
    // (displacement, 0).
    @location(2) v: vec2<f32>,
    // The charge's normal and the way to the camera, in the world.
    @location(3) normal: vec3<f32>,
    @location(4) view_dir: vec3<f32>,
}

// The half-width of the column at t, in metres.
fn beam_radius(t: f32) -> f32 {
    let u = clamp(t, 0.0, 1.0);
    var r = mix(u_radius_near(), u_radius(), pow(u, max(u_radius_curve(), 0.01)));
    // Pressure waves travelling out along it.
    r *= 1.0 + u_throb() * sin((u * u_throb_scale() - time() * u_throb_speed()) * TAU);
    // The cone opening out where it lands.
    r *= 1.0 + u_flare() * smoothstep(1.0 - max(u_flare_width(), 1e-3), 1.0, u);
    return max(r * u_radius_scale() * u_width_fade(), 1e-4);
}

struct Frame {
    dir: vec3<f32>,
    n1: vec3<f32>,
    n2: vec3<f32>,
}

// The column's own frame: n1 and n2 span the plane across it.
fn beam_frame() -> Frame {
    let delta = u_target() - u_origin();
    let span = max(length(delta), 0.01);
    var f: Frame;
    f.dir = delta / span;
    // The axis tilts down from the hands, so the side is only nearly square to it.
    let lateral = u_side() - f.dir * dot(u_side(), f.dir);
    if (length(lateral) > 1e-4) {
        f.n1 = normalize(lateral);
    } else {
        f.n1 = normalize(cross(f.dir, vec3<f32>(0.0, 1.0, 0.0)));
    }
    f.n2 = normalize(cross(f.dir, f.n1));
    return f;
}

// A point on the column's axis at t: a smooth slow drift, pinned at both ends.
fn beam_axis(t: f32, n1: vec3<f32>, n2: vec3<f32>) -> vec3<f32> {
    let p = mix(u_origin(), u_target(), t);
    let ends = sin(clamp(t, 0.0, 1.0) * PI);
    let dx = snoise(vec3<f32>(t * u_wander_scale(), time() * u_wander_speed(), u_seed()));
    let dy = snoise(vec3<f32>(t * u_wander_scale() + 31.7, time() * u_wander_speed(), u_seed() + 7.3));
    return p + (n1 * dx + n2 * dy) * u_wander() * ends;
}

// A point on one spiralling ribbon.
fn coil_point(t: f32, phase: f32, n1: vec3<f32>, n2: vec3<f32>) -> vec3<f32> {
    let angle = (t * u_coil_turns() + time() * u_coil_speed() + phase) * TAU;
    let r = beam_radius(t) * u_coil_radius() * (1.0 + u_coil_flare() * pow(clamp(t, 0.0, 1.0), 3.0));
    return beam_axis(t, n1, n2) + (n1 * cos(angle) + n2 * sin(angle)) * r;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.v = vec2<f32>(0.0);
    o.normal = vec3<f32>(0.0, 1.0, 0.0);
    o.view_dir = vec3<f32>(0.0, 0.0, 1.0);

    let lift = vec3<f32>(0.0, floor_height(), 0.0);
    var here: vec3<f32>;

    if (BEAM_PASS <= 2) {
        // The column.
        let f = beam_frame();
        let t = v.position.x;
        let a = v.position.y;
        let angle = a * TAU;
        let nrm = f.n1 * cos(angle) + f.n2 * sin(angle);

        // The barrel is broken up, so it's a column of gas and not a machined pipe; the noise
        // crawls downrange with the flow.
        let rip = snoise(vec3<f32>(cos(angle) * u_ripple_bands(), sin(angle) * u_ripple_bands(), t * u_ripple_scale() - time() * u_ripple_speed() + u_seed()));
        let r = beam_radius(t) * (1.0 + u_ripple() * rip);

        here = beam_axis(t, f.n1, f.n2) + nrm * r;
        o.t = t;
        // 1 looking down the barrel, 0 at the silhouette.
        o.v = vec2<f32>(a, abs(dot(normalize(view.world_position - (here + lift)), nrm)));
    } else if (BEAM_PASS == 3) {
        // The coils.
        let f = beam_frame();
        let t = v.position.x;
        o.v = vec2<f32>(v.position.y, 0.0);
        o.t = t;

        var phase = 0.0;
        if (u_coils() > 1.0) {
            phase = v.a.x / u_coils();
        }
        phase += hash11(v.a.x * 5.31 + u_seed()) * 0.12;

        here = coil_point(t, phase, f.n1, f.n2);

        // The tangent by a finite difference, mirrored at the far end so the last node still
        // has a neighbour.
        let step_ = 0.015;
        var ahead = t + step_;
        var flip = 1.0;
        if (ahead > 1.0) {
            ahead = t - step_;
            flip = -1.0;
        }
        var tangent = (coil_point(ahead, phase, f.n1, f.n2) - here) * flip;
        if (length(tangent) > 1e-5) {
            tangent = normalize(tangent);
        } else {
            tangent = f.dir;
        }

        var binormal = cross(tangent, normalize(view.world_position - (here + lift)));
        let bl = length(binormal);
        if (bl > 1e-4) {
            binormal = binormal / bl;
        } else {
            binormal = f.n1;
        }

        var half_width = u_coil_width() * mix(1.0, u_coil_width_tip(), clamp(t, 0.0, 1.0));
        // Drawn to a point at the muzzle, so the ribbons grow out of the charge.
        half_width *= smoothstep(0.0, 0.05, t) * u_width_fade() * u_fade();
        here += binormal * v.position.y * half_width;
    } else if (BEAM_PASS == 4) {
        // The shock discs: evenly spaced along the column and slid downrange by the clock.
        let f = beam_frame();
        let phase = fract(v.a.x / max(u_ring_count(), 1.0) + time() * u_ring_speed() + u_seed() * 0.37);
        let t = phase;
        let angle = v.position.y * TAU;
        let r = beam_radius(t) * mix(u_ring_inner(), u_ring_outer(), v.position.x) * (1.0 + u_ring_swell() * phase);

        here = beam_axis(t, f.n1, f.n2) + (f.n1 * cos(angle) + f.n2 * sin(angle)) * r;
        o.t = t;
        o.v = vec2<f32>(v.position.x, phase);
    } else {
        // The charge: a sphere eroded by noise, placed and sized by the spell.
        let nrm = normalize(v.position);
        let np = nrm * u_orb_scale() + vec3<f32>(u_seed() * 3.1) - vec3<f32>(0.0, time() * u_orb_flow(), 0.0);
        let n = fbm4(np) * 0.6 + ridged(np * 1.4) * 0.4;

        here = u_orb_centre() + (v.position + nrm * n * u_orb_turbulence()) * u_orb_size();
        o.normal = nrm;
        o.view_dir = view.world_position - (here + lift);
        o.t = 0.0;
        o.v = vec2<f32>(n, 0.0);
    }

    let world = here + lift;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    var color = vec3<f32>(0.0);
    var alpha = 0.0;

    if (BEAM_PASS == 5) {
        // The charge.
        let n = normalize(in.normal);
        let facing = abs(dot(normalize(in.view_dir), n));
        let rim = pow(1.0 - facing, max(u_orb_rim(), 0.05));
        let heat = clamp(in.v.x * 0.5 + 0.5, 0.0, 1.0);
        // Filaments crawling over the surface, cut hard: a wide band fills the charge in and it
        // stops reading as held energy.
        let fil = smoothstep(0.74, 0.98, ridged(n * u_orb_bands() + vec3<f32>(0.0, time() * u_orb_flow() * 2.0, 0.0) + u_seed()));

        color = mix(u_color_outer(), u_color_inner(), heat);
        color = mix(color, u_color_core(), clamp(fil + rim * 0.35, 0.0, 1.0));
        color += u_color_core() * fil * 1.6;
        alpha = (0.2 + rim * 0.9 + fil * 0.75) * u_charge();
    } else {
        // Ahead of the leading edge there's no beam yet: the column is made whole and cut here,
        // so its shape never changes as the front travels.
        let tip = max(u_tip_length(), 1e-3);
        let drawn = smoothstep(u_progress(), u_progress() - tip, in.t);
        if (drawn <= 0.002) {
            discard;
        }

        if (BEAM_PASS <= 2) {
            // The column.
            let angle = in.v.x * TAU;
            // Filaments streaming downrange, stretched hard along the axis.
            let flow = ridged(vec3<f32>(in.t * u_streak_scale() - time() * u_flow_speed(), cos(angle) * u_streak_bands(), sin(angle) * u_streak_bands() + u_seed()));
            let streak = smoothstep(mix(0.42, 0.86, clamp(u_streak_sharp(), 0.0, 1.0)), 0.99, flow) * u_streak();

            let facing = clamp(in.v.y, 0.0, 1.0);
            let axisward = pow(facing, max(u_core_sharp(), 0.05));
            let rim = pow(1.0 - facing, max(u_edge_power(), 0.05));

            if (BEAM_PASS == 0) {
                color = mix(u_color_inner(), u_color_core(), clamp(0.35 + streak, 0.0, 1.0));
                alpha = u_core_fill() * mix(0.28, 1.0, axisward) + streak * 0.35;
            } else if (BEAM_PASS == 1) {
                color = mix(u_color_outer(), u_color_inner(), clamp(rim * 0.55 + streak, 0.0, 1.0));
                color += u_color_core() * streak * u_streak_glow();
                alpha = rim * u_shell_rim() + u_shell_fill() * mix(0.12, 1.0, axisward) + streak * 0.4;
            } else {
                let wide = pow(1.0 - facing, max(u_halo_rim(), 0.05));
                color = mix(u_color_halo(), u_color_outer(), wide);
                alpha = wide;
            }

            // The mouth, where the column is still being fed out of the charge.
            let mouth = smoothstep(u_mouth_length(), 0.0, in.t);
            color += u_color_core() * mouth * u_mouth_glow();
            alpha += mouth * u_mouth_glow() * 0.2;

            // The leading edge while it travels, and once it has landed the white-hot end
            // where it's still burning into the floor.
            let lead = smoothstep(u_progress() - tip * 2.0, u_progress(), in.t);
            color += u_color_core() * lead * u_tip_glow();
            alpha += lead * u_tip_glow() * 0.18;
        } else if (BEAM_PASS == 3) {
            // The coils.
            let across = clamp(abs(in.v.x), 0.0, 1.0);
            let profile = pow(1.0 - across, max(u_coil_sharp(), 0.05));
            // A charge running out along the ribbon, so the coils don't read as still piping.
            let pulse = 0.5 + 0.5 * sin((in.t * u_coil_pulse_freq() - time() * u_coil_pulse_speed()) * TAU);
            color = mix(u_color_coil_edge(), u_color_coil(), profile);
            color += u_color_core() * pulse * profile * u_coil_pulse();
            alpha = profile * mix(1.0 - clamp(u_coil_pulse(), 0.0, 0.9) * 0.5, 1.0, pulse);
        } else {
            // The shock discs: they thin out as they run downrange.
            let band = 1.0 - abs(in.v.x * 2.0 - 1.0);
            let profile = pow(clamp(band, 0.0, 1.0), max(u_ring_sharp(), 0.05));
            color = mix(u_color_ring(), u_color_core(), profile);
            alpha = profile * mix(1.0, u_ring_fade(), in.v.y);
        }

        alpha *= drawn;
    }

    alpha *= u_fade() * u_opacity() * u_pass_opacity();
    if (alpha < 0.003) {
        discard;
    }

    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.003) {
        discard;
    }

    color *= u_glow() * u_global_glow();
    return vec4<f32>(glow(color) * alpha * fx.globals.z, 0.0);
}
