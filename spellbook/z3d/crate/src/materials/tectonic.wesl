// Tectonic Slam's fissure network (after threejs-vfx's TectonicMaterial.js): one ribbon strip,
// drawn twice. Pass 0 is the gash (blended: a dark seam with a hot floor and a white tip), pass 1
// the underglow (added: the ember light thrown onto the stone either side).
//
// A vertex arrives as a unitless walk and leaves as a world position: the bearing, the veer and
// a fork's offset in its parent's frame are all applied here, so the network re-draws from the
// live settings every frame. Each arm opens behind its own front, which runs out at its own
// speed; the crack cools on its own local clock.
//
// Per vertex: position = (base reach, along, lateral) as fractions of the footprint,
// a = (wander, wander rate, propagation, width jitter), b = (arm, bearing jitter, fork
// progress, speed dice), c = (across the ribbon, fork rank, 0, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::noise::snoise01;
import z3d_pack_spellbook::shaders::common::glow;

const TAU: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) shape: vec4<f32>,
    @location(3) role: vec4<f32>,
    @location(4) edge: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) behind: f32,
    @location(1) since: f32,
    @location(2) across: f32,
    @location(3) taper: f32,
    @location(4) prop: f32,
    @location(5) live: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let base_reach = v.position.x;
    let along = v.position.y;
    let lateral = v.position.z;

    let wander = v.shape.x;
    let rate = v.shape.y;
    let prop = v.shape.z;
    let width_jit = v.shape.w;

    let arm = v.role.x;
    let bear_jit = v.role.y;
    let fork = v.role.z;
    let speed01 = v.role.w;

    let across = v.edge.x;
    let rank = v.edge.y;

    // Arms past the live count are culled, and forks ranked above the kept share.
    let live = step(arm, u_arms() - 0.5) * step(rank, u_fork_frac());

    let bearing = u_spin() + (arm + 0.5) / max(u_arms(), 1.0) * TAU + bear_jit * u_arm_jitter();
    let theta = bearing + wander * u_wander();
    let d_theta = rate * u_wander();

    let dir = vec2<f32>(cos(theta), sin(theta));
    // The analytic tangent of r -> r (cos theta(r), sin theta(r)).
    let tangent = normalize(vec2<f32>(dir.x - base_reach * d_theta * dir.y, dir.y + base_reach * d_theta * dir.x));
    let side_dir = vec2<f32>(-tangent.y, tangent.x);

    let unit_point = dir * base_reach + tangent * along + side_dir * lateral;

    // A fork is pinched to a point where the length setting ends it.
    let fork_taper = pow(clamp(1.0 - fork / max(u_fork_length(), 1e-3), 0.0, 1.0), 0.7);
    let taper = mix(1.0, fork_taper, step(1e-4, fork));

    let speed = max(mix(u_speed_min(), u_speed_max(), speed01), 0.01);
    // Metres of reach behind this arm's tip.
    let behind = u_age() * speed - prop * u_radius();

    // A hairline at the tip, opening out behind it.
    let open_width = smoothstep(0.0, max(u_open_lag(), 0.01), behind);
    let half_width = u_width() * 0.5 * u_width_scale() * width_jit * taper * open_width * live;

    let world = u_centre() + vec3<f32>(unit_point.x * u_radius() + side_dir.x * across * half_width, 0.0, unit_point.y * u_radius() + side_dir.y * across * half_width);

    var o: Out;
    o.behind = behind;
    // Seconds this point has been open: the ember's clock.
    o.since = behind / speed;
    o.across = across;
    o.taper = taper;
    o.prop = prop;
    o.live = live;
    o.clip = view.clip_from_world * vec4<f32>(world + vec3<f32>(0.0, floor_height(), 0.0), 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.live < 0.5) {
        discard;
    }

    // Nothing exists in front of the tip.
    let open = smoothstep(0.0, max(u_tip_feather(), 0.005), in.behind);
    if (open < 0.002) {
        discard;
    }

    // Each point cools on its own clock, so the middle is dead basalt while the rim still tears.
    let cool = exp(-max(in.since, 0.0) / max(u_cool(), 0.02));

    let grain = snoise01(vec3<f32>(in.prop * u_radius() * 2.7, in.across * 1.6, u_seed()));
    let pulse = sin(in.prop * u_radius() * 3.1 - time() * u_pulse()) * 0.22 + 0.78;
    let flick = mix(1.0, snoise01(vec3<f32>(in.prop * 7.3, time() * 2.6, u_seed() + 4.1)), u_flicker());

    let across = abs(in.across);
    let centreness = 1.0 - smoothstep(0.1, 1.0, across);
    let lip = 1.0 - smoothstep(0.78, 1.0, across);
    // A white flash rides the tearing tip.
    let flash = (1.0 - smoothstep(0.0, max(u_tip_feather() * 2.5, 0.01), abs(in.behind))) * u_tip_flash();

    let heat = u_heat() * cool * centreness * pulse * flick * (in.taper * 0.4 + 0.6) + flash;

    var color: vec3<f32>;
    var alpha: f32;
    if (u_pass() < 0.5) {
        // The gash.
        color = mix(u_color_seam(), u_color_red(), smoothstep(0.0, 0.5, heat));
        color = mix(color, u_color_ember(), smoothstep(0.5, 1.1, heat));
        color = mix(color, u_color_hot(), smoothstep(1.1, 2.0, heat));
        // Only the hot part answers to the global glow.
        color *= mix(1.0, u_global_glow(), smoothstep(0.2, 1.2, heat));
        alpha = open * lip * u_fade() * u_pass_opacity() * mix(1.0, grain, u_grain());
    } else {
        // The underglow.
        let falloff = pow(max(1.0 - across, 0.0), 1.7);
        let strength = falloff * heat * 0.4;
        color = (u_color_ember() * strength + u_color_hot() * flash * 0.5) * u_global_glow();
        alpha = open * u_fade() * u_pass_opacity() * clamp(strength * 2.0, 0.0, 1.0);
    }

    if (alpha < 0.004) {
        discard;
    }
    let rgb = clamp(color * mix(0.7, 1.0, u_shader_intensity()), vec3<f32>(0.0), vec3<f32>(64.0));
    let a = clamp(alpha, 0.0, 1.0);
    if (u_pass() < 0.5) {
        return vec4<f32>(glow(rgb), a * fx.globals.z);
    }
    return vec4<f32>(glow(rgb) * a * fx.globals.z, 0.0);
}
