// Thunderstorm's sky (after Ultra Elements' thunderstorm.glsl.js DOME_FRAG): a sphere round the
// camera behind everything, so the deck closes over the horizon and no bright sky gets past.
// params[11]: flash glow, alpha.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx;
import super::thunderstorm_sky;

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let dome = fx::param(11u);
    let up = normalize(mesh.world_position.xyz - view.world_position).y;
    let horizon = thunderstorm_sky::amb0() * mix(0.05, 0.02, thunderstorm_sky::ss(-0.05, 0.4, abs(up)));
    let c = thunderstorm_sky::cloud_col() * (horizon + thunderstorm_sky::flash_col() * dome.x) * thunderstorm_sky::lit_scale() * view.exposure;
    return vec4<f32>(c, dome.y);
}
