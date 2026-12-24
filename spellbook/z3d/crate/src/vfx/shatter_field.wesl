// The fragments of a ShatterField (the reference's vfx/ShatterField.js): faceted debris lit off
// the sun, with a glowing rim, that can show the scene behind it bent and drained of colour.
// Each fragment's life (0 thrown, 1 gone) is in its `uv.x` and its seed (0..10) in `uv.y`.

import bevy_pbr::render::forward_io::VertexOutput;
import z3d_engine::vfx::fx::fx;
import z3d_engine::vfx::scene::{view_z, screen_uv, scene_color};
import z3d_pack_spellbook::shaders::common::{glow, light_dir, soft, view_dir};

// The scene behind a fragment. A field made with `scene` reads it here.
fn behind_at(uv: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(0.0); // SHATTER_SCENE
}
const SHATTER_SCENE: bool = false;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let world = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let v = view_dir(world);
    let life = clamp(in.uv.x, 0.0, 1.0);

    // Lit off the same sun the stage uses, so the fragments don't read as stickers against the
    // shadowed floor. Two-sided: a shard is thin enough that its back face shows constantly.
    var lambert = max(dot(n, light_dir()), 0.0);
    if (dot(n, v) < 0.0) {
        lambert = max(dot(-n, light_dir()), 0.0);
    }
    let shade = mix(1.0, u_ambient() + (1.0 - u_ambient()) * lambert, u_shade());

    let fres = pow(1.0 - clamp(abs(dot(n, v)), 0.0, 1.0), u_rim_power());

    var body = mix(u_color_a(), u_color_b(), life) * shade;

    if (SHATTER_SCENE) {
        // The lookup is pushed along the surface normal, so a fragment turned edge-on to the
        // camera moves what's behind it most (y runs down here). It isn't corrected for depth.
        let uv = screen_uv(in.position) + vec2<f32>(n.x, -n.y) * u_refract();
        var behind = behind_at(clamp(uv, vec2<f32>(0.002), vec2<f32>(0.998)));
        let grey = dot(behind, vec3<f32>(0.2126, 0.7152, 0.0722));
        behind = mix(vec3<f32>(grey), behind, u_saturation()) * u_color_scene();
        body = mix(body, behind, clamp(u_scene_mix(), 0.0, 1.0));
    }

    // The rim is the only glowing term: debris whose body glows reads as confetti.
    var color = body;
    color += u_color_edge() * fres * u_rim() * u_glow() * u_global_glow() * mix(0.7, 1.0, u_shader_intensity());

    var alpha = u_opacity() * (1.0 - smoothstep(u_fade_start(), 1.0, life));

    if (u_soft() > 0.0) {
        alpha *= soft(in.position, view_z(world), u_soft());
    }

    if (alpha < 0.004) {
        discard;
    }
    // 0: ordinary transparency, 1: added light, 2: premultiplied (a field that reads the scene).
    if (u_blend() > 1.5) {
        return vec4<f32>(glow(color) * alpha, alpha);
    }
    if (u_blend() > 0.5) {
        return vec4<f32>(glow(color) * alpha, 0.0);
    }
    return vec4<f32>(glow(color), alpha);
}
