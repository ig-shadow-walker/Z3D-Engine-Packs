// Growth fields (after threejs-vfx's vfx/GrowthField.js): what the shaders of a field's
// materials share. A field places instances of a unit shape (footprint within 0.5 of the axis on
// y = 0, tip at y = 1); the material belongs to the spell, and its shader starts from these
// vertex inputs (the reference's patchGrowthMaterial):
//
//   a          (where the instance stands, its seed 0..10)
//   q          its lean and turn, a quaternion
//   b          (its radius, its height, its birth flash 1..0, 0)
//   l          (position on the unit shape, 0)
//   n          (the unit shape's normal, 0): only shapes that bring normals
//   e          the shape's own numbers: only shapes that bring them
//
// A shader places a vertex with `grow_place(l.xyz, a, q, b)`. It doesn't read `position`: in
// three.js that is the unit shape again, and in the Z3D engine (where a field is one mesh) it
// is the vertex already placed, for the engine's own shadow and depth passes.

import z3d_engine::vfx::lit::Surface;
import z3d_pack_spellbook::vfx::hook_fields::{disrupt_at, disrupt_shade};

fn grow_turn(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// Where a vertex stands, in cast space (the reference's vGrowWorld, before the floor's height).
fn grow_place(local: vec3<f32>, a: vec4<f32>, q: vec4<f32>, b: vec4<f32>) -> vec3<f32> {
    return a.xyz + grow_turn(q, local * vec3<f32>(b.x, b.y, b.x));
}

// The unit shape's normal as the instance stands (for shapes shaded smooth).
fn grow_normal(normal: vec3<f32>, q: vec4<f32>, b: vec4<f32>) -> vec3<f32> {
    return normalize(grow_turn(q, normal / max(vec3<f32>(b.x, b.y, b.x), vec3<f32>(1e-6))));
}

// The point to project for a vertex standing at `world`: the same point a hair toward the eye
// (`eye`: the camera, `view.world_position`). It lands on the same pixel. An opaque field in the
// Z3D engine needs it: the engine lays the mesh's depth down first with its own vertex shader,
// and the last bit of this shader's depth can differ from that, which would stripe the surface.
fn grow_front(world: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    return mix(world, eye, 0.0002);
}

// The scene hooks' disruption on a standing thing (the reference's GROWTH_DISRUPT): its colour
// and its glow are drained on the same shards, and a shard that's gone is cut out of the
// silhouette (an opaque surface ignores its alpha). `world`: the fragment in the world;
// `cell`: its pixel (`in.clip.xy`).
fn grow_disrupt(surface: Surface, world: vec3<f32>, cell: vec2<f32>, region: vec4<f32>, power: vec4<f32>, shard: vec4<f32>) -> Surface {
    var s = surface;
    let k = disrupt_at(world, region, power);
    if (k > 0.0) {
        let body = disrupt_shade(s.color, s.alpha, k, cell, power, shard);
        let light = disrupt_shade(s.emissive, 1.0, k, cell, power, shard);
        if (body.a < s.alpha * 0.5) {
            discard;
        }
        s.color = body.rgb;
        s.alpha = body.a;
        s.emissive = light.rgb;
    }
    return s;
}
