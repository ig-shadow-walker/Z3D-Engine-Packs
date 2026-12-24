// What the spellbook's shaders share (`z3d_pack_spellbook::shaders::common`), after threejs-vfx's
// shaders/lib/common.glsl.js and timewarp.glsl.js, plus how a ported shader's colour becomes
// light in this engine.
//
// Porting a reference shader:
//   - `uFoo` is `u_foo()` (the shape's `fx_uniforms!` struct writes the accessors); `uTime` is
//     `time()` from z3d_engine::vfx::fx.
//   - What it wrote to gl_FragColor is in the reference's units. Additive materials return
//     `vec4(glow(color) * alpha, 0.0)`; ordinary transparent ones `vec4(glow(color), alpha)`.
//   - Its soft fade against the scene's depth is `soft(frag, view_depth, distance)`, with
//     `view_depth` positive (`-mvPosition.z`); the shape sets `reads_depth`.
//   - A material that patched MeshStandardMaterial is a lit surface: fill a `Surface`
//     (z3d_engine::vfx::lit) with what it did to diffuseColor, roughness and the normal, put what
//     it added to totalEmissiveRadiance in `emissive` through `glow_units`, and return `shade`.
//     `uLightDir` is `light_dir()`.
//   - Positions are in cast space (the floor at height 0). A vertex shader that places vertices
//     itself adds `floor_height()` (z3d_engine::vfx::fx) to the world height at the end; one
//     that uses the model matrix gets it from the shape's transform. Uniforms holding positions
//     stay in cast space; a fragment shader that compares them with a world position takes
//     `floor_height()` off the world height first.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, emit};
import z3d_engine::vfx::scene::soft_fade;

// How bright a unit of the reference's colour is in the native engine's effect units: set by
// comparing spells side by side with the reference (its ACES tone mapping at exposure 1.05).
// three.js draws the reference's units as they are and divides this back out.
const GLOW_GAIN: f32 = 5.0;

// A colour in the reference's units as light in the scene.
fn glow(c: vec3<f32>) -> vec3<f32> {
    return emit(max(c, vec3<f32>(0.0)) * GLOW_GAIN);
}

// A colour in the reference's units as a lit surface's own glow (`Surface::emissive` of
// z3d_engine::vfx::lit).
fn glow_units(c: vec3<f32>) -> vec3<f32> {
    return max(c, vec3<f32>(0.0)) * GLOW_GAIN;
}

// Towards the sun (the reference's uLightDir), length 1.
fn light_dir() -> vec3<f32> {
    return normalize(fx.sun_dir.xyz);
}

// A flat-shaded face's normal from its world position (three.js's flatShading), turned towards
// the camera as a double-sided material's is. Fragment shaders only.
fn flat_normal(world: vec3<f32>) -> vec3<f32> {
    let n = normalize(cross(dpdx(world), dpdy(world)));
    return n * sign(dot(n, view.world_position - world) + 1e-9);
}

// 0 where a fragment `view_depth` metres from the camera touches the scene behind it, 1 at
// `dist` metres in front of it.
fn soft(frag: vec4<f32>, view_depth: f32, dist: f32) -> f32 {
    return soft_fade(frag, view_depth, max(dist, 1e-4));
}

fn fresnel_term(view_dir: vec3<f32>, normal: vec3<f32>, power: f32, scale: f32) -> f32 {
    return clamp(scale * pow(1.0 - abs(dot(normalize(view_dir), normalize(normal))), power), 0.0, 4.0);
}

// x: 1 where the noise is over the threshold, y: the burning edge just over it.
fn dissolve_mask(noise_value: f32, threshold: f32, edge_width: f32) -> vec2<f32> {
    let mask = step(threshold, noise_value);
    let edge = smoothstep(threshold, threshold + edge_width, noise_value) - mask;
    return vec2<f32>(mask, clamp(edge, 0.0, 1.0));
}

fn gradient4(c0: vec3<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>, t_in: f32) -> vec3<f32> {
    let t = clamp(t_in, 0.0, 1.0);
    let a = mix(c0, c1, smoothstep(0.0, 0.34, t));
    let b = mix(a, c2, smoothstep(0.30, 0.68, t));
    return mix(b, c3, smoothstep(0.64, 1.0, t));
}

// GLSL's screen uv from a clip position (0..1, y up).
fn screen_uv_from_clip(clip: vec4<f32>) -> vec2<f32> {
    return (clip.xy / clip.w) * 0.5 + 0.5;
}

fn equirect_uv(dir: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(atan2(dir.z, dir.x) * 0.15915494 + 0.5, asin(clamp(dir.y, -1.0, 1.0)) * 0.31830989 + 0.5);
}

// A step with a pixel-wide edge (fragment shaders only).
fn aastep(threshold: f32, value: f32) -> f32 {
    let afwidth = fwidth(value) * 0.7;
    return smoothstep(threshold - afwidth, threshold + afwidth, value);
}

// GLSL's mod (the sign follows the divisor).
fn glsl_mod(x: f32, y: f32) -> f32 {
    return x - y * floor(x / y);
}

// The camera's position, and the unit vector from a world point to it.
fn camera_position() -> vec3<f32> {
    return view.world_position;
}
fn view_dir(world: vec3<f32>) -> vec3<f32> {
    return normalize(view.world_position - world);
}

// Regions of bent time (chrono spells). `region`: xyz centre, w outer radius; `warp`: x strength,
// y inner/outer, z the moment it locked (seconds), w the rate time runs at inside. A shape that
// follows them has `time_region_count`, `time_region: [Vec4; 4]` and `time_region_warp: [Vec4; 4]`
// in its uniforms (TimeField::write fills them) and loops over them as the reference does.
const MAX_TIME_REGIONS: u32 = 4u;

fn time_region_falloff(world: vec3<f32>, region: vec4<f32>, warp: vec4<f32>) -> f32 {
    let outer = max(region.w, 1e-4);
    let inner = min(clamp(warp.y, 0.0, 1.0) * outer, outer - 1e-3);
    let d = distance(world, region.xyz);
    return clamp(warp.x, 0.0, 1.0) * (1.0 - smoothstep(inner, outer, d));
}

fn time_region_clock(clock: f32, warp: vec4<f32>, weight: f32) -> f32 {
    return mix(clock, warp.z + (clock - warp.z) * warp.w, weight);
}
