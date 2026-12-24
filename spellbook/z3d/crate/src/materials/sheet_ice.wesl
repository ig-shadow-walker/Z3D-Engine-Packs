// Sheet ice (after threejs-vfx's SheetIceMaterial.js): the thin, curling plates of Rimewalker.
// A sheet, not a solid: face-on the ray crosses a few centimetres of ice and it is nearly clear,
// edge-on it runs the length of the plate and deepens toward the body tint. The rolled lip
// catches the light once a plate has peeled, the plate behind shows through the one in front,
// and a sublimation front measured downrange of the caster takes the ice away in the fade.
//
// The curl is a constant-curvature roll in the vertex stage, clocked per plate off the growth
// field's birth flash read backwards (the spell sets the flash's fade to the curl time), so a
// staggered field peels in a wave.
//
// Per vertex: a growth field's inputs (see vfx/growth_field.wesl). Shaded flat.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{fbm3, snoise};
import z3d_pack_spellbook::shaders::common::{glow_units, flat_normal, view_dir};
import z3d_pack_spellbook::vfx::growth_field::{grow_place, grow_turn};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) q: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) l: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // In cast space (the floor at 0), as the reference's grain and front read it.
    @location(1) sheet_world: vec3<f32>,
    @location(2) seed: f32,
    @location(3) birth: f32,
    // 0 at the hinge, 1 at the rolled rim, times how far the plate has peeled.
    @location(4) roll: f32,
    @location(5) peel: f32,
}

// A unit direction on the floor, or `fallback` when there is none.
fn flat_unit(v: vec2<f32>, fallback: vec2<f32>) -> vec2<f32> {
    let n = length(v);
    return select(fallback, v / max(n, 1e-6), n > 1e-5);
}

@vertex
fn vertex(v: Vertex) -> Out {
    var transformed = v.l.xyz;

    // The birth flash read backwards: 0 the instant this plate locked, 1 once its curl clock
    // has run out.
    let locked = 1.0 - v.b.z;
    let peel = smoothstep(u_curl_delay(), 1.0, locked);

    // The wind is a world direction and the plate is authored around its own axes: bring it
    // into the plate's frame through the instance's yaw (its own X and Z, flattened).
    let ex = flat_unit(grow_turn(v.q, vec3<f32>(1.0, 0.0, 0.0)).xz, vec2<f32>(1.0, 0.0));
    let ez = flat_unit(grow_turn(v.q, vec3<f32>(0.0, 0.0, 1.0)).xz, vec2<f32>(0.0, 1.0));
    var wind = flat_unit(vec2<f32>(dot(u_curl_dir(), ex), dot(u_curl_dir(), ez)), vec2<f32>(0.0, 1.0));

    // A small per-plate bearing jitter, so the field doesn't read as combed.
    let bearing = (v.a.w - 5.0) * u_curl_spread() * 0.2;
    let cb = cos(bearing);
    let sb = sin(bearing);
    wind = vec2<f32>(wind.x * cb - wind.y * sb, wind.x * sb + wind.y * cb);

    // Constant-curvature roll about the hinge line: downwind of it the sheet wraps onto a
    // cylinder whose radius shrinks as the plate peels.
    let along = dot(transformed.xz, wind);
    let reach = max(0.5 - u_curl_hinge(), 0.05);
    let roll_t = clamp(max(0.0, along - u_curl_hinge()) / reach, 0.0, 1.0);

    let bend = u_curl() * peel;
    if (bend > 1.0e-3) {
        let radius = reach / bend;
        // A roll tighter than the sheet is thick would turn it inside out.
        let body = min(transformed.y, radius * 0.85);
        let theta = bend * roll_t;
        let perp = vec2<f32>(-wind.y, wind.x);
        let across = dot(transformed.xz, perp);
        let lifted = radius - (radius - body) * cos(theta);
        let slid = u_curl_hinge() + (radius - body) * sin(theta);
        let xz = wind * slid + perp * across;
        transformed = vec3<f32>(xz.x, lifted, xz.y);
    }

    let placed = grow_place(transformed, v.a, v.q, v.b);
    var o: Out;
    o.sheet_world = placed;
    o.seed = v.a.w;
    o.birth = v.b.z;
    o.roll = roll_t * peel;
    o.peel = peel;
    o.world = placed + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = flat_normal(in.world);
    let ndv = clamp(dot(n, view_dir(in.world)), 0.0, 1.0);

    // Face-on the ray crosses the thickness; edge-on it runs the length of the plate.
    let depth = clamp(pow(1.0 - ndv, u_depth_power()) * u_depth_tint(), 0.0, 1.0);
    let fres = pow(1.0 - ndv, u_fresnel_power()) * u_fresnel();

    var body = mix(u_color_sheet(), u_color_deep(), depth);

    // The lip: the outer band of the roll, only once the plate has peeled.
    let lip = pow(smoothstep(1.0 - u_lip_width(), 1.0, in.roll), u_lip_power()) * in.peel;
    body = mix(body, u_color_lip(), clamp(lip * 0.8, 0.0, 1.0));

    // Rime grain in the world, so plates that interlock look frozen out of one film.
    let grain = fbm3(in.sheet_world * u_grain_scale() + in.seed * 3.7) * 0.5 + 0.5;
    let frost = smoothstep(0.52, 1.0, grain);
    body = mix(body, u_color_lip(), frost * u_grain());

    // Pinpoint glints, scrolling slowly.
    var glint = snoise(in.sheet_world * u_glint_scale() + vec3<f32>(0.0, time() * u_glint_speed(), 0.0) + in.seed * 17.0);
    glint = pow(clamp(glint, 0.0, 1.0), 12.0);

    // The sublimation front: behind it the plate has gone, and the band is brightest.
    let reach = dot(in.sheet_world - u_sublime_origin(), u_sublime_dir());
    let gone = 1.0 - smoothstep(u_sublime_front() - u_sublime_edge(), u_sublime_front() + u_sublime_edge(), reach);
    let band = clamp(gone * (1.0 - gone) * 4.0, 0.0, 1.0);

    var glow = u_color_glow() * lip * u_lip_glow();
    glow += u_color_lip() * fres * 0.45;
    glow += u_color_glow() * frost * u_translucency() * 0.5;
    glow += u_color_lip() * glint * u_glint();
    glow += u_color_glow() * pow(clamp(in.birth, 0.0, 1.0), u_birth_power()) * u_birth_glow();
    glow += u_color_sublime() * band * u_sublime_glow();
    glow *= u_glow();
    glow /= 1.0 + glow * 0.22;

    // Thin face-on so the plate behind shows through, denser along the roll and at the lip.
    var alpha = clamp(u_opacity() * (0.4 + 0.6 * clamp(depth + lip, 0.0, 1.0)), 0.0, 1.0);
    alpha *= 1.0 - gone;

    var s = surface_new();
    s.color = body;
    s.alpha = alpha;
    s.normal = n;
    s.roughness = u_roughness();
    s.metallic = 0.0;
    s.emissive = glow_units(glow);
    return shade(s, in.world, in.clip);
}
