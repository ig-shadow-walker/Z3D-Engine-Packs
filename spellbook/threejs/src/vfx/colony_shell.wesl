// A dome of plates (after PlateShell in threejs-vfx's Colony.js): the cells of one Voronoi
// diagram on a half sphere, each a solid plate with a rim and side walls, flying in from
// outside and locking. Everything the fly-in does is multiplied by k, which is exactly zero
// once a plate has landed, so no plate can end up off the tessellation.
//
// Per vertex: position this corner on the unit sphere; a.xyz the plate's own centre on it;
// b.xyz the face's normal in the sphere's frame; c.x the side (0 outer, 1 inner), c.y the rim,
// c.z the side wall; d = the plate's place in the order from the ground up, its place in a
// random order, and its dice.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_pack_spellbook::shaders::noise::hash11;
import z3d_pack_spellbook::shaders::common::{glow, light_dir, gradient4};
import z3d_pack_spellbook::vfx::colony::chitin;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
    @location(4) c: vec4<f32>,
    @location(5) d: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) wall: f32,
    @location(3) dice: f32,
    @location(4) height: f32,
    @location(5) lock: f32,
}

// Turns v about a unit axis.
fn shell_rotate(v: vec3<f32>, axis: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return v * c + cross(axis, v) * s + axis * (dot(axis, v) * (1.0 - c));
}

@vertex
fn vertex(v: Vertex) -> Out {
    let plate_centre = v.a.xyz;
    let dice = v.d.z;
    let order = mix(v.d.x, v.d.y, clamp(u_order_scatter(), 0.0, 1.0));
    let e = clamp((u_now() - order * u_stagger()) / max(u_lock_time(), 1e-3), 0.0, 1.0);
    let ease = 1.0 - pow(1.0 - e, 3.0);
    let k = 1.0 - ease;

    // The seam is drawn on the unit sphere, before the metres: two neighbours draw in by the
    // same share of their own cell, so the gap between them stays even all the way round.
    var dir = normalize(mix(v.position, plate_centre, clamp(u_seam(), 0.0, 1.0)));
    var nrm = v.b.xyz;
    var centre = plate_centre;

    let tangent = normalize(cross(plate_centre, vec3<f32>(0.0, 1.0, 0.0)) + vec3<f32>(1e-4, 0.0, 1e-4));
    let spin = u_tumble_spin() * k * ((hash11(dice * 17.3) - 0.5) * 2.0);
    let swing = u_tumble_swing() * k * ((dice - 0.5) * 2.0);

    dir = shell_rotate(dir, plate_centre, spin);
    nrm = shell_rotate(nrm, plate_centre, spin);
    dir = shell_rotate(dir, tangent, swing);
    nrm = shell_rotate(nrm, tangent, swing);
    centre = shell_rotate(centre, tangent, swing);

    let rad = max(u_radius() - v.c.x * u_thickness(), vec3<f32>(0.01));
    var local = dir * rad + centre * (u_fly_out() * k);
    local *= clamp(u_retract(), 0.0, 1.0);

    // An ellipsoid's normal isn't its radial direction: without the divide a squashed dome is
    // lit as a sphere.
    let fixed_nrm = normalize(nrm / rad);

    let up = vec3<f32>(0.0, 1.0, 0.0);
    let world = u_anchor() + u_axis_x() * local.x + up * (local.y + floor_height()) + u_axis_z() * local.z;

    var o: Out;
    o.normal = normalize(u_axis_x() * fixed_nrm.x + up * fixed_nrm.y + u_axis_z() * fixed_nrm.z);
    o.world = world;
    o.wall = v.c.z;
    o.dice = dice;
    o.height = clamp(plate_centre.y, 0.0, 1.0);
    o.lock = ease;
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.lock < 0.001) {
        discard;
    }

    let n = normalize(in.normal);
    let v = normalize(view.world_position - in.world);
    let l = light_dir();

    let t = clamp(in.height * u_tint_height() + (in.dice - 0.5) * 2.0 * u_tint_jitter(), 0.0, 1.0);
    let body = gradient4(u_plate_a(), u_plate_b(), u_plate_c(), u_plate_d(), t);

    var colour = chitin(n, v, l, body, u_rim_color(), u_sheen_color(), u_wrap(), u_rim_pow(), u_rim_gain(), u_sheen_pow(), u_sheen_gain());

    // The side walls are the seams: lit from inside, they're what shows the dome is made of
    // separate plates once it has closed.
    colour += u_seam_color() * (in.wall * u_seam_glow());
    colour += u_arrive_color() * (pow(1.0 - in.lock, 3.0) * u_arrive_gain());
    colour *= u_glow() * u_global_glow();

    return vec4<f32>(glow(colour), 1.0);
}
