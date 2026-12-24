// A ghost of the caster (after threejs-vfx's TimeControl.js, createGhostMaterial): the body lit
// as a body, with three things done to it. Its colour is washed towards a tint by its own
// brightness, so its light and shade survive; a fresnel edge glows and the ghost is thinner
// head-on than edge-on; bands travel down it and a dissolve eats it, both measured in metres of
// the world, so they stay put as the figure moves through them.
//
// Drawn on the mesh's own vertices (a figure, or a copy of the caster's skinned meshes).

import bevy_pbr::render::forward_io::VertexOutput;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow_units, view_dir};

const GHOST_PI2: f32 = 6.283185307179586;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let world = in.world_position.xyz;
    // In cast space (the floor at 0), as the reference's bands and noise read it.
    let ghost_world = world - vec3<f32>(0.0, floor_height(), 0.0);

    // Washed by brightness, so the body's light and shade survive.
    // (awaiting textures) the reference starts from the caster's skin map; this is its plain colour.
    var diffuse = u_ghost_base();
    let luma = dot(diffuse, vec3<f32>(0.2126, 0.7152, 0.0722));
    let wash = mix(u_ghost_deep(), u_ghost_tint(), clamp(luma, 0.0, 1.0));
    diffuse = mix(diffuse, wash, clamp(u_ghost_bleach(), 0.0, 1.0));

    // The edge is where a ghost is.
    let n = normalize(in.world_normal);
    let ndv = clamp(dot(n, view_dir(world)), 0.0, 1.0);
    let rim = pow(1.0 - ndv, max(u_ghost_rim_power(), 0.05));

    // Bands travelling down the body.
    let band = 0.5 + 0.5 * sin((ghost_world.y - time() * u_ghost_band_speed()) * u_ghost_band_scale() * GHOST_PI2);

    // The dissolve. Its threshold is stretched past both ends, so 0 leaves the whole body and 1
    // takes all of it.
    let grain = clamp(fbm3(ghost_world * u_ghost_erode_scale() + u_ghost_seed()) * 0.5 + 0.5, 0.0, 1.0);
    let cut = clamp(u_ghost_erode(), 0.0, 1.0);
    let threshold = cut * 1.2 - 0.1;
    let keep = step(threshold, grain);
    let burn = clamp(smoothstep(threshold, threshold + max(u_ghost_edge(), 1e-3), grain) - keep, 0.0, 1.0);
    let presence = clamp(u_ghost_fade(), 0.0, 1.0);
    if (keep * presence < 0.001) {
        discard;
    }

    var glow = u_ghost_rim_color() * rim * u_ghost_rim();
    glow += u_ghost_tint() * band * u_ghost_glow();
    glow += u_ghost_rim_color() * burn * u_ghost_edge_glow();
    // Rim, band and burn all peak on a dissolving ghost's outline at once.
    glow /= 1.0 + glow * 0.3;

    var s = surface_new();
    s.color = diffuse;
    s.alpha = presence * keep * mix(1.0, rim, clamp(u_ghost_facing(), 0.0, 1.0));
    s.normal = n;
    s.roughness = u_ghost_roughness();
    s.metallic = 0.0;
    s.emissive = glow_units(glow * presence);
    return shade(s, world, in.position);
}
