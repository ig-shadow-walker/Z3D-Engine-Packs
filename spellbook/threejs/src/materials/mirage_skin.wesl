// The mirage's skin (after threejs-vfx's MirageSkinMaterial.js): a body that bends what's behind
// it and gives off no light of its own. The bend follows the surface's normal as the camera sees
// it and is hardest at the outline, as through a solid of glass; a ripple in the world's own
// space crawls up it like heat off a body.
//
// Drawn on the mesh's own vertices (a figure, or a copy of the caster's skinned meshes).

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::{view_z, screen_uv, scene_color};
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{soft, view_dir};

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let world = in.world_position.xyz;
    // In cast space (the floor at 0), as the reference's ripple reads it.
    let cast_world = world - vec3<f32>(0.0, floor_height(), 0.0);
    let view_depth = view_z(world);
    // Behind the camera the bend would be a mirror image of the right one.
    let on_screen = step(0.0, view_depth);

    // The normal as the camera sees it; the far wall's is flipped, or the back of the figure
    // bends the scene the opposite way to the front and the two cancel.
    let normal_w = normalize(in.world_normal);
    var hn = normalize((view.view_from_world * vec4<f32>(normal_w, 0.0)).xyz);
    if (dot(normal_w, view_dir(world)) < 0.0) {
        hn = -hn;
    }

    // Heat coming off a body: it stays put in the world as the double moves through it.
    let wp = vec3<f32>(cast_world.xz * u_ripple_scale(), cast_world.y * u_ripple_scale() - time() * u_ripple_speed());
    let raw = hn.xy + vec2<f32>(fbm3(wp), fbm3(wp + vec3<f32>(23.1, 4.7, 17.5))) * u_ripple();

    let rl = length(raw);
    var dir = vec2<f32>(0.0);
    if (rl > 1e-6) {
        dir = raw / rl;
    }

    // The outline bends hardest.
    let rim = pow(max(1.0 - abs(hn.z), 0.0), u_power());
    var mag = u_strength() * rim * min(rl, 2.0) * u_fade();

    // What stands in front of it hides it.
    let occluded = soft(in.position, view_depth, u_depth_fade());
    let mask = mix(1.0, occluded, clamp(u_depth_reject(), 0.0, 1.0));

    mag *= mix(1.0, clamp(u_perspective_ref() / max(view_depth, 0.05), 0.0, 4.0), u_perspective());
    mag = clamp(mag * u_shader_intensity(), 0.0, 8.0);

    let alpha = clamp(mask * u_opacity() * u_fade(), 0.0, 1.0) * on_screen;
    if (alpha * mag < 0.0004) {
        discard;
    }

    // The reference writes the bend into a buffer its refraction pass reads back: a direction
    // and a size, each weighted by the coverage, moved by `u_distortion()` of the frame. The
    // pass then shows, in place of this pixel, the scene from that far away (y runs down here).
    let bend = clamp(dir, vec2<f32>(-1.0), vec2<f32>(1.0)) * alpha * mag * alpha * u_distortion();
    let uv = screen_uv(in.position);
    // Nothing is pulled in from past the frame's edge.
    let border = min(uv, vec2<f32>(1.0) - uv);
    let inset = smoothstep(0.0, 0.03, min(border.x, border.y));
    let at = clamp(uv + vec2<f32>(bend.x, -bend.y) * inset, vec2<f32>(0.0), vec2<f32>(1.0));
    return vec4<f32>(scene_color(at), 1.0);
}
