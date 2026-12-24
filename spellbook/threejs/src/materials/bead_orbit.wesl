// Beads of blood on real inclined orbits (after threejs-vfx's BeadOrbitMaterial.js): solid
// spheres, each on its own tipped ellipse round the pool, that climb the column and, as the pact
// seals, flatten into the ring plane and run together into a rim. Everything is worked out here
// from two numbers a bead.
//
// Per vertex: position = a point on the unit icosphere (also its normal), a = (the bead's dice,
// its index, -, -).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_pack_spellbook::shaders::common::{glow, light_dir};

const TAU: f32 = 6.283185307179586;
// The golden angle in radians.
const GOLDEN: f32 = 2.399963229728653;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // How far up the column the bead is, 0..1.
    @location(2) climb: f32,
    // 0..1 revealed.
    @location(3) alive: f32,
    // The bead's own dice, for the tint walk.
    @location(4) dice: f32,
}

fn bead_hash(n: f32) -> f32 {
    return fract(sin(n * 127.1) * 43758.5453123);
}

@vertex
fn vertex(v: Vertex) -> Out {
    let index = v.a.y;
    let s0 = v.a.x;
    let s1 = bead_hash(index * 3.17 + u_seed());
    let s2 = bead_hash(index * 7.31 + u_seed() + 11.0);
    let s3 = bead_hash(index * 11.71 + u_seed() + 23.0);
    let normal = normalize(v.position);

    // Has it climbed out of the pool yet. Beads past the live count are not drawn.
    let spread = max(u_reveal_spread(), 1e-3);
    let appear = clamp((u_reveal() - s0 * (1.0 - spread)) / spread, 0.0, 1.0);
    let live = select(0.0, 1.0, index < u_count() - 0.5);

    // The plane: nodes on the golden angle, jittered, so no two planes line up.
    let node = index * GOLDEN + s1 * TAU * u_node_jitter() + u_seed();
    let tilt = (u_tilt() + (s2 - 0.5) * 2.0 * u_tilt_spread()) * (1.0 - u_seal());
    let n_axis = vec3<f32>(cos(node), 0.0, sin(node));
    let m_axis = vec3<f32>(sin(node), 0.0, -cos(node));
    let t_axis = m_axis * cos(tilt) + vec3<f32>(0.0, 1.0, 0.0) * sin(tilt);

    // The ellipse.
    let a = mix(u_radius() * (1.0 + (s3 - 0.5) * 2.0 * u_radius_jitter()), u_rim_radius(), u_seal());
    let ecc = clamp(u_eccentric(), 0.0, 0.95) * (1.0 - u_seal());
    let b = a * sqrt(max(1.0 - ecc * ecc, 0.02));

    // Where on it: against the cast's own age, so the seal's slew into the slots is bounded.
    let rate = u_spin() + u_spin() * (s2 - 0.5) * 2.0 * u_spin_jitter() * (1.0 - u_seal());
    let slot = index / max(u_count(), 1.0) * TAU;
    let theta = u_age() * rate * TAU + mix(s0 * TAU, slot, u_seal());

    // How high.
    let lane = s1;
    var y = mix(u_climb_base(), u_climb_base() + u_climb_top() * lane, clamp(u_climb(), 0.0, 1.0));
    y += u_wobble() * sin(u_age() * u_wobble_rate() + s2 * TAU);
    y = mix(y, u_rim_height(), u_seal());

    let centre = u_centre() + vec3<f32>(0.0, y, 0.0);
    let ct = cos(theta);
    let st = sin(theta);
    let orbit = centre + n_axis * (a * ct) + t_axis * (b * st);

    // The body, stretched along the orbit as the rim closes: the normal is the ellipsoid's.
    let tangent = normalize(n_axis * (-a * st) + t_axis * (b * ct) + vec3<f32>(1e-5));
    let stretch = 1.0 + u_merge() * u_seal() * u_merge_stretch();
    let size = u_bead_size() * (1.0 + (s3 - 0.5) * 2.0 * u_size_jitter()) * appear * live;

    let along = dot(v.position, tangent);
    let local = v.position + tangent * (along * (stretch - 1.0));
    let world = orbit + local * size;

    var o: Out;
    o.normal = normalize(normal - tangent * (dot(normal, tangent) * (1.0 - 1.0 / (stretch * stretch))));
    o.climb = clamp((y - u_climb_base()) / max(u_climb_top(), 0.01), 0.0, 1.0);
    o.alive = appear;
    o.dice = s0;
    o.world = world + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let v = normalize(view.world_position - in.world);
    let l = light_dir();

    // Wrapped diffuse, so the dark side isn't a hole in the mist.
    let ndl = dot(n, l);
    let lam = clamp((ndl + u_wrap()) / (1.0 + u_wrap()), 0.0, 1.0);
    let lit = u_ambient() + (1.0 - u_ambient()) * lam;

    // Higher beads are thinner, and each differs a little from its neighbour.
    let walk = clamp(in.climb * u_tint_along() + (in.dice - 0.5) * 2.0 * u_tint_jitter(), 0.0, 1.0);
    let body = mix(u_color_body(), u_color_deep(), walk) * lit;

    let h = normalize(l + v);
    let spec = pow(max(dot(n, h), 0.0), max(u_gloss(), 1.0)) * u_specular();
    let fres = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 3.0) * u_fresnel();

    var color = body + u_color_sheen() * spec + u_color_rim() * fres;
    color *= u_glow() * u_global_glow();

    let alpha = u_opacity() * u_fade() * in.alive;
    if (alpha < 0.004) {
        discard;
    }
    return vec4<f32>(glow(color), alpha * fx.globals.z);
}
