// Afterimage's body (after threejs-vfx's AfterimageMaterial.js): a fan of slivers flying the
// line, and up to eight copies of it left standing behind, each held at the age it was taken.
// Which instant a copy shows is worked out here from the cast's age and the gap between
// snapshots, never stored: changing the gap moves every frozen copy.
//
// The mesh is one sliver (a turned shape along +y, 0 to 1, radius 1 at its widest) for each fin
// of each copy; `uv` is the cosine and sine of the angle round it, `fx` is (copy, fin, dice).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow, soft, dissolve_mask, view_dir};

const AI_PI: f32 = 3.141592653589793;
const AI_TAU: f32 = 6.283185307185;
// The sliver's profile: its radius is sin(pi y) to this power.
const AI_PROFILE: f32 = 0.62;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) fx: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // 0..1 base to tip of this blade.
    @location(2) along: f32,
    // 0..1 how far through its hold this copy is.
    @location(3) held: f32,
    // 0..1 how far the fan had opened.
    @location(4) open: f32,
    @location(5) seed: f32,
    @location(6) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let a_copy = v.fx.x;
    let a_fin = v.fx.y;

    // Which instant this copy is showing: the live body's is now, a snapshot's comes from the
    // gap, so it grows with the cast and then holds.
    var target_age = a_copy * u_snap_gap();
    if (a_copy < 0.5) {
        target_age = u_age();
    }
    let shown = min(u_age(), target_age);
    let held = max(u_age() - target_age, 0.0);
    o.held = clamp(held / max(u_hold_life(), 1e-3), 0.0, 1.0);
    o.seed = v.fx.z;

    // Where the body was at that instant.
    let travel = u_length() / max(u_speed(), 0.01);
    let s = pow(clamp(shown / max(travel, 1e-4), 0.0, 1.0), max(u_flight_curve(), 0.05));
    let open = pow(s, max(u_open_curve(), 0.05));
    o.open = open;

    var centre = u_origin() + u_dir() * (s * u_length());
    centre += u_side() * (sin((s * u_sway_waves() + u_seed()) * AI_TAU) * u_sway());
    centre.y += mix(u_lift_near(), u_lift(), s) + u_arc() * sin(s * AI_PI) - held * u_hold_sink();

    // The blade. A fin past the live count collapses to a point.
    let fin_on = step(a_fin + 0.5, u_fins());
    let shrink = max(1.0 - held * u_hold_shrink(), 0.0) * fin_on;
    let len = mix(u_len_near(), u_len(), open) * shrink;
    let rad = mix(u_rad_near(), u_rad(), open) * shrink;
    let rad_z = rad * max(u_flatten(), 0.02);

    o.along = v.position.y;

    // The sliver's own normal, from its profile's slope: (cos, -r', sin).
    let rise = sin(AI_PI * v.position.y);
    let dr = AI_PROFILE * pow(max(rise, 1e-4), AI_PROFILE - 1.0) * cos(AI_PI * v.position.y) * AI_PI;
    let normal = vec3<f32>(v.uv.x, -dr, v.uv.y) / sqrt(1.0 + dr * dr);

    var q = vec3<f32>(v.position.x * rad, (v.position.y - 0.5) * len, v.position.z * rad_z);
    var n = normal * vec3<f32>(1.0 / max(rad, 1e-4), 1.0 / max(len, 1e-4), 1.0 / max(rad_z, 1e-4));

    // Splay: the blade tilts off the travel axis, steps outward, and then the whole fan is rolled
    // about that axis. Tilting first is what makes the fan a cone.
    let sp = u_splay() * open;
    let cs = cos(sp);
    let sn = sin(sp);
    q = vec3<f32>(q.x * cs - q.y * sn, q.x * sn + q.y * cs, q.z);
    n = vec3<f32>(n.x * cs - n.y * sn, n.x * sn + n.y * cs, n.z);
    q.x += u_fin_gap() * open;

    let phi = (a_fin + 0.5) / max(u_fins(), 1.0) * AI_TAU + u_roll() + u_roll_speed() * shown + u_hold_spin() * held;
    let cp = cos(phi);
    let sq = sin(phi);
    q = vec3<f32>(q.x * cp + q.z * sq, q.y, -q.x * sq + q.z * cp);
    n = vec3<f32>(n.x * cp + n.z * sq, n.y, -n.x * sq + n.z * cp);

    // The cast's own frame: x is sideways, y is down the line, z is up.
    let up = cross(u_side(), u_dir());
    let cast_world = centre + u_side() * q.x + u_dir() * q.y + up * q.z;
    o.normal = normalize(u_side() * n.x + u_dir() * n.y + up * n.z);
    o.world = cast_world + vec3<f32>(0.0, floor_height(), 0.0);
    o.view_depth = view_z(o.world);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // In cast space (the floor at 0), as the reference's bands and noise read it.
    let cast_world = in.world - vec3<f32>(0.0, floor_height(), 0.0);
    let ndv = clamp(dot(normalize(in.normal), view_dir(in.world)), 0.0, 1.0);
    let rim = pow(1.0 - ndv, max(u_rim_power(), 0.05));

    // Both tips are points, so the core is weighted to the middle.
    let spine = pow(max(sin(in.along * 3.14159265), 0.0), 1.4);

    // Bands measured in metres of the world, not along the blade: a copy that froze between two
    // of them sits between them for good.
    let band = 0.5 + 0.5 * sin((cast_world.y * u_band_scale() - time() * u_band_speed()) * AI_TAU);

    // Ageing: a held copy comes apart from the inside.
    let aged = clamp(in.held, 0.0, 1.0);
    let body = mix(u_color_live(), u_color_held(), aged);
    let grain = clamp(fbm3(cast_world * max(u_erode_scale(), 1e-3) + in.seed * 37.0) * 0.5 + 0.5, 0.0, 1.0);
    let cut = dissolve_mask(grain, aged * u_erode() * 1.2 - 0.1, max(u_edge(), 1e-3));

    let shade = u_core() * spine * (0.35 + 0.65 * in.open) + u_rim() * rim + u_band_glow() * band * spine;
    var color = body * shade + u_color_rim() * rim * u_rim() * 0.6 + u_color_core() * u_core() * spine * 0.5;
    color += u_color_rim() * cut.y * u_edge_glow();
    // Rim, core and burn all peak on a dissolving copy's outline at once.
    color /= 1.0 + color * 0.22;
    color *= u_glow() * u_global_glow() * mix(1.0, 1.0 - u_hold_dim(), aged);

    var alpha = (rim * 0.75 + spine * 0.55 + band * 0.15) * u_opacity() * u_fade() * cut.x * (1.0 - aged * u_hold_dim());
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.003) {
        discard;
    }
    return vec4<f32>(glow(color) * alpha, 0.0);
}
