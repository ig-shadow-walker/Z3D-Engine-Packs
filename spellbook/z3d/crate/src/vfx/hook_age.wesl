// The scene hooks' aged ground (after threejs-vfx's SceneHooks.js: the age hook's floor patch).
// The reference rewrites its own floor's material: rust, dust, moss, pitting and bleaching
// change the floor's colour, roughness and metalness inside the field. A game's floor isn't the
// pack's to rewrite, so the same wear is laid over it as a lit sheet a little above the floor,
// as thick as the wear is strong.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{fbm3, snoise01};
import z3d_pack_spellbook::vfx::hook_fields::age_field_at;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    // The field's centre is already in the world (its floor is in its height).
    let field = u_field();
    let span = field.w * 2.0;
    o.world = vec3<f32>(field.x + v.position.x * span, field.y + u_lift(), field.z + v.position.z * span);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

// One layer laid over what's there: rgb is colour times cover, a is cover.
fn age_over(under: vec4<f32>, color: vec3<f32>, cover: f32) -> vec4<f32> {
    return vec4<f32>(under.rgb * (1.0 - cover) + color * cover, under.a * (1.0 - cover) + cover);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let age = age_field_at(in.world, u_field(), u_form());
    if (age <= 0.0005) {
        discard;
    }
    // The patches are measured in the cast's space, as the reference's are.
    let wp = vec3<f32>(in.world.x, 0.0, in.world.z);
    let grain = max(u_grain(), 0.05);
    let wear = u_wear();

    let mottle = fbm3(wp / grain) * 0.5 + 0.5;
    let hollow = fbm3(wp / (grain * 2.7) + vec3<f32>(41.0)) * 0.5 + 0.5;
    let speck = snoise01(wp / (grain * 0.16) + vec3<f32>(7.0));

    let rust = clamp(wear.x, 0.0, 1.0) * age * smoothstep(0.42, 0.78, mottle);
    let dust = clamp(wear.y, 0.0, 1.0) * age * (0.65 + 0.35 * speck);
    let moss = clamp(wear.z, 0.0, 1.0) * age * (1.0 - smoothstep(0.30, 0.62, hollow));
    let pit = clamp(wear.w, 0.0, 1.0) * age * smoothstep(0.74, 0.94, speck);

    // The reference's order: pits darken, rust, then moss, then dust lie over them.
    var sheet = vec4<f32>(0.0);
    var roughness = 0.9;
    var metallic = 0.0;
    sheet = age_over(sheet, vec3<f32>(0.0), 0.62 * pit);
    roughness = mix(roughness, 1.0, pit * 0.8);
    sheet = age_over(sheet, u_rust_color(), rust * 0.85);
    roughness = mix(roughness, 0.82, rust);
    metallic = mix(metallic, 0.55, rust * 0.9);
    sheet = age_over(sheet, u_moss_color(), moss * 0.8);
    roughness = mix(roughness, 0.97, moss);
    metallic *= 1.0 - moss * 0.9;
    sheet = age_over(sheet, u_dust_color(), dust * 0.55);
    roughness = mix(roughness, 1.0, dust * 0.9);
    metallic *= 1.0 - dust * 0.7;

    // Bleaching greys what the wear left and lifts it. (The floor under the sheet keeps its own
    // colour: only the sheet is greyed.)
    let bleach = clamp(u_bleach(), 0.0, 1.0) * age;
    var color = sheet.rgb / max(sheet.a, 1e-4);
    let grey = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    color = mix(color, vec3<f32>(grey), bleach * 0.75);
    sheet = age_over(vec4<f32>(color * sheet.a, sheet.a), vec3<f32>(1.0), bleach * 0.10);
    if (sheet.a <= 0.002) {
        discard;
    }

    var s = surface_new();
    s.color = sheet.rgb / sheet.a;
    s.alpha = sheet.a;
    s.normal = vec3<f32>(0.0, 1.0, 0.0);
    s.roughness = roughness;
    s.metallic = metallic;
    return shade(s, in.world, in.clip);
}
