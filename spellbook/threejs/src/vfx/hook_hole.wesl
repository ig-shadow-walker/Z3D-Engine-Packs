// The scene hooks' hole (after threejs-vfx's SceneHooks.js: the hole hook). The reference draws
// a sphere into the depth buffer alone before anything else, so nothing behind its front face is
// drawn and the cleared background shows. A game's own drawing can't be put behind a shape of
// the pack's, so the sphere is drawn solid in the background's colour instead: the stage behind
// it and inside it is hidden, things in front of it still cover it, and effects test their depth
// against it.

import bevy_pbr::render::forward_io::VertexOutput;
import z3d_engine::vfx::fx::fx;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(u_color(), 1.0);
}
