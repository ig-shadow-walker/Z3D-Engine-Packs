// Sinkhole's funnel (the reference's SinkholeAbility.js, FUNNEL_VERTEX and FUNNEL_FRAGMENT): the
// hole itself, a bowl of real geometry sunk below the floor with a raised lip, wedges of rim
// that calve in, strata down the wall and a black throat.
//
// A vertex is `(angle, u)`: the angle round the hole as a fraction of a turn, and u from 0 at the
// centre to 1 at the edge of the apron.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_pack_spellbook::shaders::noise::{hash11, snoise, snoise01};
import z3d_pack_spellbook::shaders::common::{glow, light_dir};

const FUNNEL_TAU: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Distance from the centre over the hole's radius.
    @location(2) radial: f32,
    // Metres below the floor.
    @location(3) drop: f32,
}

// The floor's height `r` metres from the centre at angle `ang`.
fn hole_height(r: f32, ang: f32) -> f32 {
    let x = r / max(u_radius(), 0.05);
    let bowl = pow(max(0.0, 1.0 - min(x, 1.0)), max(u_wall_curve(), 0.05));
    var h = -u_depth() * bowl;

    // Wedges of the rim, each with its own roll.
    let wedge = floor(ang / FUNNEL_TAU * max(u_calve_cells(), 1.0) + u_seed() * 7.0);
    let roll = hash11(wedge * 1.37 + u_seed());

    // The lip thrown up just outside the edge.
    let apron_band = smoothstep(1.0, 1.1, x) * (1.0 - smoothstep(1.1, 1.55, x));
    h += u_lip() * apron_band * (0.45 + 1.1 * roll);

    // The wedges that calve in, one after another.
    let band = (1.0 - smoothstep(0.86, 1.12, x)) * smoothstep(0.5, 0.82, x);
    h -= u_calve_drop() * band * (0.4 + 0.9 * roll) * smoothstep(roll * 0.7, roll * 0.7 + 0.3, u_calve());

    let q = vec2<f32>(cos(ang), sin(ang)) * r;
    h += snoise(vec3<f32>(q * u_rough_scale(), u_seed() * 3.1)) * u_rough() * u_depth() * 0.075 * (1.0 - min(x, 1.0));

    return h * u_drop();
}

fn hole_point(u: f32, ang_frac: f32) -> vec3<f32> {
    let ang = ang_frac * FUNNEL_TAU;
    let r = u_radius() * u_apron() * clamp(u, 0.0, 1.0);
    return vec3<f32>(cos(ang) * r, hole_height(r, ang), sin(ang) * r);
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let u = v.position.y;
    let a = v.position.x;
    let p = hole_point(u, a);

    // The normal from neighbours (never at the very centre, where the ring collapses).
    let du = 1.2 / max(u_rings(), 2.0);
    let da = 1.2 / max(u_spokes(), 3.0);
    let uu = max(u, du);
    let p0 = hole_point(uu, a);
    let pa = hole_point(uu, a + da);
    let pu = hole_point(uu + du, a);
    let n = cross(pa - p0, pu - p0);
    o.normal = vec3<f32>(0.0, 1.0, 0.0);
    if (dot(n, n) > 1e-10) {
        o.normal = normalize(n);
    }

    o.world = p + u_centre() + vec3<f32>(0.0, floor_height(), 0.0);
    o.radial = length(p.xz) / max(u_radius(), 0.05);
    o.drop = -p.y;
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let l = light_dir();
    let ndl = dot(n, l);
    let shade = u_ambient() + (1.0 - u_ambient()) * clamp((ndl + u_wrap()) / (1.0 + u_wrap()), 0.0, 1.0);

    let v = normalize(view.world_position - in.world);
    let h = normalize(l + v);
    let spec = pow(max(dot(n, h), 0.0), max(u_gloss(), 1.0)) * u_specular() * step(0.0, ndl);

    // The wall is read in cast space, as the reference reads the world.
    let w = in.world - vec3<f32>(0.0, floor_height(), 0.0);
    let deep = clamp(in.drop / max(u_depth(), 0.05), 0.0, 1.0);

    // Strata: beds down the wall, bent by noise.
    let bed = 0.5 + 0.5 * sin(w.y * u_strata_scale() * FUNNEL_TAU + snoise(vec3<f32>(w.xz * 0.35, u_seed())) * 1.6);
    let scree = snoise01(vec3<f32>(w.xz * u_grit_scale(), w.y * u_grit_scale() * 0.5 + u_seed()));

    var body = mix(u_color_ground(), u_color_wall(), smoothstep(0.0, 0.18, deep));
    body = mix(body, u_color_deep(), pow(deep, max(u_depth_tint(), 0.05)));
    body *= mix(1.0, 0.72 + 0.56 * bed, clamp(u_strata(), 0.0, 1.0));
    body *= mix(1.0, 0.7 + 0.6 * scree, clamp(u_grit(), 0.0, 2.0));

    var col = body * shade + u_color_lip() * spec;

    // Light caught on the lip.
    let lip_band = (1.0 - smoothstep(0.94, 1.14, in.radial)) * smoothstep(0.7, 0.95, in.radial);
    col += u_color_lip() * u_rim_light() * lip_band * clamp(n.y, 0.0, 1.0);

    // The throat goes to black.
    col = mix(col, u_color_void(), (1.0 - smoothstep(u_throat() * 0.25, u_throat() * 1.8, in.radial)));

    let alpha = u_opacity() * u_fade() * (1.0 - smoothstep(u_apron_fade(), max(u_apron(), u_apron_fade() + 0.01), in.radial));
    if (alpha < 0.004) {
        discard;
    }
    return vec4<f32>(glow(col), alpha * fx.globals.z);
}
