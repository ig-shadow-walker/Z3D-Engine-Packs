// A standing shell (after threejs-vfx's vfx/Shell.js): one surface a spell owns and drives with
// a life of 0..1, drawn once. u_mode():
//   0 DOME       a hemisphere standing on the floor, with a bright seal where it meets it
//   1 CONE       an open blast cone from an apex along an axis, rim-weighted and hollow
//   2 RING_TRAIN rings travelling out along an axis at a fixed spacing, reflecting off the far end
//   3 SUNDISC    a low disc lying on the ground with corona filaments licking off its rim
//   4 PRESSURE   a near-invisible ball that is almost entirely its rim
//
// Two meshes in parameter space cover them. The dome, the cone and the ball use a grid:
// position.x is t (the polar sweep, or the distance along the axis) and position.y once around.
// The rings and the disc use flat rings: position.x is 0 at the inner lip and 1 at the outer,
// position.y once around, and fx0.x is the ring's index.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::{view_z, screen_uv};
import z3d_pack_spellbook::shaders::noise::{snoise, fbm4, ridged, voronoi2};
import z3d_pack_spellbook::shaders::common::{glow, soft, fresnel_term, dissolve_mask, glsl_mod};
import z3d_pack_spellbook::vfx::hook_fields::grade_light;

const SHELL_PI: f32 = 3.141592653589793;
const SHELL_TAU: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) ring: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // The grid's t, or the band across a ring.
    @location(0) t: f32,
    // Metres in front of the camera.
    @location(1) view_depth: f32,
    // Dome, cone and ball: the surface's normal, where it is, and its billow.
    @location(2) normal: vec3<f32>,
    @location(3) world: vec3<f32>,
    @location(4) disp: f32,
    // Rings: x the standing wave's amplitude here, y metres along the run.
    @location(5) wave: vec2<f32>,
    // Disc: x the radius in units of the disc (1 is the rim), y the angle.
    @location(6) polar: vec2<f32>,
    // Disc: the plane the corona is sampled in.
    @location(7) plane: vec2<f32>,
}

struct ShellFrame {
    ax: vec3<f32>,
    e1: vec3<f32>,
    e2: vec3<f32>,
}

// The shell's own frame: its axis and two vectors spanning across it.
fn shell_frame() -> ShellFrame {
    var f: ShellFrame;
    f.ax = normalize(u_axis());
    let lateral = u_side() - f.ax * dot(u_side(), f.ax);
    if (length(lateral) > 1e-4) {
        f.e1 = normalize(lateral);
    } else {
        f.e1 = normalize(cross(f.ax, vec3<f32>(0.0, 0.0, 1.0)));
    }
    f.e2 = normalize(cross(f.ax, f.e1));
    return f;
}

// The standing wave's envelope `s` metres along the run.
//   sin(ks - wt) - sin(k(2L - s) - wt) = 2 cos(kL - wt) sin(k(s - L))
// so the part in space is a fixed pattern of nodes counted back from the far end, and the part
// in time pulses the whole line at once. u_reflect() fades between a plain travelling train and
// the full standing pattern, as a lossy reflection does.
fn standing_amp(s: f32) -> f32 {
    let lambda = max(u_spacing(), 0.05);
    let k = SHELL_TAU / lambda;
    let w = k * u_ring_speed();
    let envelope = abs(sin(k * (s - u_span())));
    let breath = abs(cos(w * time() - k * u_span()));
    return mix(1.0, envelope * breath, clamp(u_reflect() * u_standing(), 0.0, 1.0));
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let f = shell_frame();
    let mode = u_mode();

    let ang = v.position.y * SHELL_TAU;
    let rad = f.e1 * cos(ang) + f.e2 * sin(ang);

    var here = u_origin();
    var hidden = false;
    o.t = v.position.x;
    o.normal = f.ax;
    o.disp = 0.0;
    o.wave = vec2<f32>(0.0);
    o.polar = vec2<f32>(0.0);
    o.plane = vec2<f32>(0.0);

    if (mode < 0.5 || mode > 3.5) {
        // One grid, two silhouettes: sweep the polar angle a quarter turn and it is a dome
        // standing on the floor, a half turn and it is a ball.
        var polar = v.position.x * SHELL_PI;
        if (mode < 0.5) {
            polar = v.position.x * (SHELL_PI * 0.5);
        }
        let n = f.ax * cos(polar) + rad * sin(polar);

        // The billow, scrolling as the shell grows. Sampled on the undisplaced direction so
        // the grain stays welded to the shell.
        let d = fbm4(n * u_noise_scale() * (1.0 + u_age()) + vec3<f32>(u_seed() * 13.0) - vec3<f32>(0.0, time() * u_noise_speed(), 0.0));
        o.disp = d;

        let shape = f.ax * (cos(polar) * u_height()) + rad * sin(polar);
        here = u_origin() + f.ax * u_lift() + (shape + n * d * u_displace()) * u_radius();
        o.normal = normalize(n);
    } else if (mode < 1.5) {
        let t = v.position.x;
        let curve = max(u_cone_curve(), 0.05);
        let rr = u_radius() * pow(clamp(t, 0.0, 1.0), curve);

        let d = fbm4(rad * u_noise_scale() + vec3<f32>(t * 2.7 + u_seed() * 13.0) - vec3<f32>(0.0, time() * u_noise_speed(), 0.0));
        o.disp = d;

        here = u_origin() + f.ax * (u_lift() + u_span() * t) + rad * (rr + d * u_displace() * u_radius());
        // The cone's own normal: the surface leans by dr/dz.
        let slope = u_radius() * curve * pow(max(t, 1e-3), curve - 1.0) / max(u_span(), 1e-3);
        o.normal = normalize(rad - f.ax * slope);
    } else if (mode < 2.5) {
        // Launched a spacing apart and folded off the far end, so one train is both the
        // outbound and the returning wave.
        let lambda = max(u_spacing(), 0.05);
        let cycle = 2.0 * max(u_span(), 0.05);
        let d = glsl_mod(u_ring_speed() * time() + v.ring.x * lambda, cycle);
        let s = u_span() - abs(d - u_span());
        let returning = step(u_span(), d);

        let amp = standing_amp(s);
        var rr = u_radius() * (1.0 + u_swell() * amp) * mix(1.0, amp, clamp(u_standing(), 0.0, 1.0));
        rr += (v.position.x - 0.5) * u_ring_thickness();

        here = u_origin() + f.ax * (u_lift() + s) + rad * max(rr, 0.0);
        o.wave = vec2<f32>(amp * mix(1.0, u_reflect(), returning), s);
        // Only the first u_count() rings are live.
        hidden = v.ring.x > u_count() - 0.5;
    } else {
        let band = v.position.x;
        let reach = max(u_corona_reach(), 1.0);

        here = u_origin() + f.ax * u_lift() + rad * (u_radius() * reach * band);
        // Radius in units of the disc, so 1 is the rim wherever the settings put it.
        o.polar = vec2<f32>(band * reach, ang);
        o.plane = vec2<f32>(cos(ang), sin(ang)) * (band * reach);
    }

    let world = here + vec3<f32>(0.0, floor_height(), 0.0);
    o.world = world;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    if (hidden) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let mode = u_mode();
    var color = vec3<f32>(0.0);
    var alpha = 0.0;

    if (mode > 1.5 && mode < 2.5) {
        // A ring is a band across its own thickness. At a node the amplitude is zero and the
        // ring is not there.
        let band = 1.0 - abs(in.t * 2.0 - 1.0);
        let profile = pow(clamp(band, 0.0, 1.0), max(u_ring_sharp(), 0.05));
        let amp = clamp(in.wave.x, 0.0, 1.0);
        color = mix(u_color_body(), u_color_rim(), profile);
        color += u_color_edge() * profile * amp * amp;
        alpha = profile * mix(0.15, 1.0, amp);
    } else if (mode > 2.5 && mode < 3.5) {
        // 1 is the rim.
        let rn = in.polar.x;

        // The face: convection cells, and a hot band inside the rim.
        let cells = 1.0 - voronoi2(in.plane * u_granule_scale() + u_seed() * 7.0 + vec2<f32>(time() * u_corona_speed() * 0.3)).x;
        let face = 1.0 - smoothstep(1.0 - u_rim_width(), 1.0, rn);
        let ring = smoothstep(1.0 - u_rim_width(), 1.0, rn) * (1.0 - smoothstep(1.0, 1.06, rn));

        // The corona: sampled in the plane and warped (sampled by angle it would be straight
        // spokes).
        var q = in.plane * u_corona_scale();
        q += vec2<f32>(
            snoise(vec3<f32>(q * 0.7, time() * u_corona_speed())),
            snoise(vec3<f32>(q * 0.7 + 11.3, time() * u_corona_speed() + 4.1)),
        ) * u_corona_warp() * u_corona_scale() * 0.25;
        let fil = ridged(vec3<f32>(q, time() * u_corona_speed() * 0.5 + u_seed()));
        var lick = smoothstep(clamp(u_corona_sharp(), 0.0, 0.98), 0.99, fil);
        lick *= smoothstep(0.94, 1.02, rn) * (1.0 - smoothstep(1.0, 1.0 + max(u_corona_length(), 1e-3), rn));

        color = mix(u_color_body(), u_color_rim(), face * (0.35 + u_granule() * cells));
        color += u_color_edge() * ring;
        color += u_color_corona() * lick * u_corona();
        alpha = face * (u_fill() + u_granule() * cells * 0.35) + ring + lick * u_corona() * 0.6;
    } else {
        // The rim. The reference never gives its rim term the direction to the camera, and
        // draws with the rim dark; u_view_rim() is the rim it describes.
        var fres = 0.0;
        if (u_view_rim() > 0.5) {
            fres = fresnel_term(view.world_position - in.world, in.normal, max(u_rim_power(), 0.1), 1.0) * u_rim();
        }
        let heat = clamp(in.disp * 0.5 + 0.5, 0.0, 1.0);
        // The shell dissolves over its life, torn by the billow the vertex stage made.
        let dis = dissolve_mask(heat, u_age() * (0.6 + u_dissolve() * 0.75) - 0.15, 0.3);

        if (mode < 0.5) {
            // The seal: brightening the last of the sweep plants the dome on the floor.
            let seal = smoothstep(1.0 - max(u_seal_width(), 1e-3), 1.0, in.t);
            color = mix(u_color_body(), u_color_rim(), clamp(fres, 0.0, 1.0));
            color += u_color_edge() * seal * u_seal();
            alpha = (u_fill() * (0.35 + heat * 0.5) + fres + seal * u_seal() * 0.35) * dis.x;
        } else if (mode < 1.5) {
            // Hollow: the body gives almost nothing and the silhouette does the work.
            let lip = smoothstep(1.0 - max(u_edge_width(), 1e-3), 1.0, in.t);
            color = mix(u_color_body(), u_color_rim(), clamp(fres, 0.0, 1.0));
            color += u_color_edge() * lip * u_edge();
            alpha = (u_fill() * heat * 0.6 + fres + lip * u_edge() * 0.4) * dis.x;
        } else {
            // Almost nothing is drawn: a front read from the way its rim tightens.
            color = mix(u_color_body(), u_color_rim(), fres);
            color += u_color_edge() * dis.y * 0.6;
            alpha = (u_fill() * 0.15 + fres) * dis.x;
        }
    }

    alpha *= u_fade() * u_opacity();
    if (alpha < 0.004) {
        discard;
    }

    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    color *= u_glow() * u_global_glow() * mix(0.7, 1.0, u_shader_intensity());
    let light = glow(clamp(color, vec3<f32>(0.0), vec3<f32>(64.0))) * clamp(alpha, 0.0, 1.0) * fx.globals.z;
    // Graded with the picture while a spell holds the grade hook.
    return vec4<f32>(grade_light(light, screen_uv(in.clip), u_grade_mix(), u_grade_vignette()), 0.0);
}
