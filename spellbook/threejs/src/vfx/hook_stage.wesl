// The scene hooks' wash over the stage (after threejs-vfx's SceneHooks.js: the key light and
// grade hooks). The reference moves its own sun and its own grading pass; a game's sun and
// grading aren't the pack's to change, so the same numbers are applied to the picture of the
// game's stage instead: one triangle over the screen, drawn before every other effect, that
// reads the scene and gives it back relit and regraded.

import z3d_engine::vfx::fx::fx;
import z3d_engine::vfx::scene::screen_uv;
import z3d_engine::vfx::scene::scene_color;
import z3d_engine::vfx::scene::scene_view_z;
import z3d_pack_spellbook::vfx::hook_fields::grade_picture;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    // Just inside the near plane (depth runs 1 near to 0 far).
    o.clip = vec4<f32>(v.position.xy, 0.999, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let uv = screen_uv(in.clip);
    var color = scene_color(uv);

    // The key light: what the borrowed sun's colour, strength and height do to a lit floor.
    // The sky isn't lit by it.
    let lit = step(scene_view_z(in.clip), u_sky());
    color *= mix(vec3<f32>(1.0), u_key_gain(), lit);

    // The grade, as spell shapes drawn later apply it to their own colours (`grade_picture`).
    // Each number is the change from the reference's own stage grade, so a hook at weight 0
    // leaves the picture alone. The reference grades the finished picture, after its tone
    // mapping; this comes before the game's, so it maps the light through the reference's tone
    // curve, grades it and maps it back.
    // (Left out while only the key light is held.)
    let grade = u_grade().xyz;
    let graded = any(abs(grade - vec3<f32>(1.0, 0.0, 0.0)) > vec3<f32>(1e-4)) || abs(u_vignette().x - u_vignette().y) > 1e-4;
    color = grade_picture(color, uv, vec4<f32>(grade, select(0.0, 1.0, graded)), vec4<f32>(u_vignette(), 0.0, 0.0));

    return vec4<f32>(max(color, vec3<f32>(0.0)), 1.0);
}
