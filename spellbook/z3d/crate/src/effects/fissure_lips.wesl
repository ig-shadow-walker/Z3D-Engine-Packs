// The basalt heaved up along a fissure's lips (after threejs-vfx's GroundFissures.js): charred
// blocks of crust, lit by the scene. The mesh is placed by its transform.

import bevy_pbr::render::forward_io::VertexOutput;
import z3d_engine::vfx::fx::fx;
import z3d_engine::vfx::lit::{surface_new, shade};

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var s = surface_new();
    s.color = u_color();
    s.normal = normalize(in.world_normal);
    s.roughness = 0.95;
    s.metallic = 0.02;
    return shade(s, in.world_position.xyz, in.position);
}
