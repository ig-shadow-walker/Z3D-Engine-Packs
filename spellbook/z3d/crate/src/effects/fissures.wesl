// Molten fissures (after threejs-vfx's GroundFissures.js): a network of cracks racing outward
// from an impact, drawn as ribbons that hug the floor. Every ribbon is drawn twice (`u_pass()`):
// 1 a wide underglow that paints orange onto the stone around it, 0 a narrow white-hot core.
// The network is baked in a disc of radius 1; `u_radius()` scales it, so the crater's reach is live.
//
// Per vertex: position the ribbon's centreline (x, 0, z in the unit disc);
// a = (side.x, side.z, across -1 or 1, how far along the crack from the impact 0..1);
// b = (width jitter, metres walked along a branch, the branch's length, rank: 0 a main arm).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::common::glow;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) across: f32,
    @location(1) dist: f32,
    @location(2) taper: f32,
    @location(3) sel: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let side = vec3<f32>(v.a.x, 0.0, v.a.y);
    let across = v.a.z;
    let jit = v.b.x;
    let walk = v.b.y;
    let max_walk = v.b.z;
    let rank = v.b.w;

    // A branch survives while its rank sits under the density fraction; the main arms are rank
    // 0, so they're never culled.
    let sel = step(rank, u_branch_frac());
    // ... and is pinched to a point wherever the length setting ends it.
    let taper = pow(clamp(1.0 - walk / (max_walk * u_len_frac() + 1e-4), 0.0, 1.0), 0.7);

    let centre = vec3<f32>(v.position.x * u_radius(), v.position.y, v.position.z * u_radius());
    let pos = centre + side * (u_width() * 0.5 * across * jit * taper * sel);

    // The network is turned about the vertical where it lies.
    let c = cos(u_yaw());
    let s = sin(u_yaw());
    var world = u_centre() + vec3<f32>(pos.x * c + pos.z * s, pos.y, -pos.x * s + pos.z * c);
    world.y += floor_height();

    var o: Out;
    o.across = across;
    o.dist = v.a.w;
    o.taper = taper;
    o.sel = sel;
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // The crack is only open behind the racing front.
    let openness = smoothstep(0.0, 0.08, u_grown() - in.dist);
    if (openness <= 0.001 || in.sel < 0.5) {
        discard;
    }

    var color: vec3<f32>;
    var alpha: f32;
    if (u_pass() < 0.5) {
        // The core.
        let centre = 1.0 - smoothstep(0.12, 1.0, abs(in.across));
        let pulse = sin(in.dist * 22.0 - time() * u_pulse() * 2.6) * 0.28 + 0.72;
        let flicker = sin(time() * 9.0 + in.dist * 120.0) * 0.08 + 0.94;
        // A white flash rides the crack's front.
        let flash = (1.0 - smoothstep(0.0, 0.14, abs(u_grown() - in.dist))) * 1.6;

        let heat = centre * pulse * flicker * u_heat() * (in.taper * 0.35 + 0.65) + flash;

        color = mix(u_color_seam(), u_color_red(), smoothstep(0.0, 0.55, heat));
        color = mix(color, u_color_orange(), smoothstep(0.55, 1.15, heat));
        color = mix(color, u_color_white(), smoothstep(1.15, 2.1, heat));

        let edge = 1.0 - smoothstep(0.82, 1.0, abs(in.across));
        alpha = openness * edge * u_fade();
    } else {
        // The underglow.
        let falloff = pow(max(1.0 - abs(in.across), 0.0), 1.6);
        let pulse = sin(in.dist * 22.0 - time() * u_pulse() * 2.6) * 0.22 + 0.78;
        let strength = falloff * pulse * u_heat() * (in.taper * 0.5 + 0.5) * 0.34;
        color = u_color_orange() * strength;
        alpha = openness * u_fade() * clamp(strength * 2.2, 0.0, 1.0);
    }

    if (alpha < 0.004) {
        discard;
    }
    return vec4<f32>(glow(color * u_global_glow()) * alpha, 0.0);
}
