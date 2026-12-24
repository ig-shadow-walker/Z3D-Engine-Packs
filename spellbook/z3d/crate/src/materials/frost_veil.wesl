// Frost veil (after threejs-vfx's FrostFieldMaterial.js, the curtain): cold air standing on the
// ring. A cylinder in parameter space, flared outward with height and pushed off round by noise,
// then eroded by ridged noise stretched vertically and scrolled, harder the higher it goes, so
// the curtain tears into separate falls of vapour toward the top.
//
// Per vertex: position on an open unit cylinder (radius 1, y from -0.5 to 0.5); uv.x once
// around, uv.y 0 at the floor and 1 at the top.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::{snoise, ridged};
import z3d_pack_spellbook::shaders::common::{glow, soft};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // In cast space (the floor at 0), as the reference's noise reads it.
    @location(1) veil_world: vec3<f32>,
    @location(2) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var pos = v.position;
    let outward = normalize(pos.xz + vec2<f32>(1e-5));

    // Cold air spills outward as it falls off the rim, so the curtain leans out with height.
    let flared = pos.xz * (1.0 + u_flare() * pow(clamp(v.uv.y, 0.0, 1.0), 1.6));

    // Metre-scale lobes, so the silhouette bulges and pinches around the ring.
    let lobe = snoise(vec3<f32>(outward * u_scale() * 1.4, time() * u_flow() * 0.35 + u_seed()));
    let xz = flared + outward * lobe * u_billow() * (0.25 + 0.75 * v.uv.y);
    pos = vec3<f32>(xz.x, pos.y, xz.y);

    // Sized, turned about the ring's middle and stood on the floor.
    let c = cos(u_turn());
    let s = sin(u_turn());
    let scaled = vec3<f32>(pos.x * u_radius(), pos.y * u_height(), pos.z * u_radius());
    let placed = u_centre() + vec3<f32>(scaled.x * c + scaled.z * s, scaled.y, scaled.z * c - scaled.x * s);
    let world = placed + vec3<f32>(0.0, floor_height(), 0.0);

    var o: Out;
    o.uv = v.uv;
    o.veil_world = placed;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let up = clamp(in.uv.y, 0.0, 1.0);

    // Sampled in the world so the curtain doesn't swim when the ring is re-sized, and squashed
    // on the height so the structures are falls, not clouds.
    let sp = vec3<f32>(in.veil_world.xz * u_scale(), in.veil_world.y * u_scale() * u_stretch() + time() * u_flow() + u_seed() * 7.0);
    let fil = ridged(sp);

    // Eroded harder with height: the top of the curtain is mostly gaps.
    let threshold = mix(0.52, 0.95, up * u_erode());
    let veil = smoothstep(threshold, threshold + 0.22, fil);

    // Weighted to the floor, and pinched off right at it.
    let profile = pow(1.0 - up, u_falloff()) * smoothstep(0.0, 0.08, up);

    var alpha = veil * profile * u_fade() * u_opacity();
    if (alpha < 0.004) {
        discard;
    }

    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    let color = mix(u_color_veil(), u_color_crest(), clamp(veil * 1.3 * (1.0 - up), 0.0, 1.0));
    return vec4<f32>(glow(color * u_global_glow()) * clamp(alpha, 0.0, 1.0) * fx.globals.z, 0.0);
}
