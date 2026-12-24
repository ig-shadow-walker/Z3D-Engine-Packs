// A comb (after LatticeGrowth in threejs-vfx's Colony.js): cells with a rim, a recess and a
// floor down in it, each standing where the growth put it (lattice units; the metres come from
// the settings here) and landing on its own staggered clock. Only the recess glows.
//
// Per vertex: position the cell's own shape (circumradius 1, height 1); a.xyz its normal, a.w
// the face's kind (0 outer wall, 1 rim, 2 inner wall, 3 the recess's floor, 4 underside);
// b.xy the cell's place in lattice units, b.z its layer; c = its turn (a share of a turn), its
// number in the build order, its dice, and its distance from the seed in lattice units.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_pack_spellbook::shaders::noise::{hash11, rot2};
import z3d_pack_spellbook::shaders::common::{glow, light_dir, gradient4};
import z3d_pack_spellbook::vfx::colony::chitin;

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
    @location(4) c: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) kind: f32,
    @location(3) dice: f32,
    @location(4) radius: f32,
    @location(5) flash: f32,
    @location(6) emerge: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let dice = v.c.z;
    let birth = v.c.y * u_stagger();
    let e = clamp((u_now() - birth) / max(u_grow_time(), 1e-3), 0.0, 1.0);
    // Ease out, then an overshoot that is zero at both ends, so the cell punches past its
    // height and settles exactly on it.
    let ease = 1.0 - pow(1.0 - e, 3.0);
    var grow = ease * (1.0 + u_overshoot() * sin(PI * e) * (1.0 - e));
    grow *= clamp(u_retract(), 0.0, 1.0);

    let far = clamp(v.c.w / max(u_height_falloff(), 0.01), 0.0, 1.0);
    let h = mix(u_height_peak(), u_height_base(), far) * (1.0 + u_size_jitter() * (dice - 0.5) * 2.0);
    let radius = u_cell_radius() * (1.0 + u_size_jitter() * (hash11(dice * 31.7) - 0.5) * 2.0);

    let spin = rot2(v.c.x * TAU);
    let local = spin * v.position.xz * radius;
    let nrm_xz = spin * v.a.xz;
    let nrm = vec3<f32>(nrm_xz.x, v.a.y, nrm_xz.y);

    let centre = v.b.xy * u_cell_pitch();
    let y = u_base_y() + v.b.z * u_layer_height() + v.position.y * h * grow - (1.0 - ease) * u_rise();

    var world = u_anchor() + u_axis_x() * (centre.x + local.x) + u_axis_z() * (centre.y + local.y);
    world.y = y + floor_height();

    var o: Out;
    o.normal = normalize(u_axis_x() * nrm.x + vec3<f32>(0.0, 1.0, 0.0) * nrm.y + u_axis_z() * nrm.z);
    o.world = world;
    o.kind = v.a.w;
    o.dice = dice;
    o.radius = v.c.w;
    o.emerge = e;
    // The flash is the moment of landing: a cell not reached yet has never flashed.
    o.flash = pow(1.0 - e, 3.0) * step(0.001, e);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.emerge < 0.001) {
        discard;
    }

    let n = normalize(in.normal);
    let v = normalize(view.world_position - in.world);
    let l = light_dir();

    let t = clamp(in.radius / max(u_tint_radius(), 0.01) + (in.dice - 0.5) * 2.0 * u_tint_jitter(), 0.0, 1.0);
    let body = gradient4(u_comb_a(), u_comb_b(), u_comb_c(), u_comb_d(), t);

    var colour = chitin(n, v, l, body, u_rim_color(), u_sheen_color(), u_wrap(), u_rim_pow(), u_rim_gain(), u_sheen_pow(), u_sheen_gain());

    // Only the recess glows: a hot hole with a dark rim against it.
    let core = step(1.5, in.kind);
    colour += u_core_color() * (core * u_core_glow() * (0.55 + 0.45 * in.dice));
    colour += u_flash_color() * (in.flash * u_flash_gain());
    colour *= u_glow() * u_global_glow();

    return vec4<f32>(glow(colour), 1.0);
}
