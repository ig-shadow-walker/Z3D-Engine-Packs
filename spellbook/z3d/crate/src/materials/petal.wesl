// Flowers posed in the vertex stage (after threejs-vfx's PetalMaterial.js), for Bloomburst.
// Every petal is stored once, unbent, as (along, across, bearing, dice); the shader bends it
// from a closed bud to an open flower on the instance's own clock (the growth field's birth
// flash read backwards). The centreline is a quadratic Bezier in the blade's (radial, up) plane
// whose two free control points lerp from the bud pose to the open pose. In the release every
// petal tumbles about its hinge and is thrown outward and up, and the stalk wilts.
//
// Shaded as the reference's standard material: a base-to-tip gradient, a vein fan off the
// midrib, a world-space grain, backlit translucency and a heart glow. Shaded flat.
//
// Per vertex: a growth field's inputs with the extra `e` = (along, across, bearing, dice); a
// stalk vertex has dice -1 (and `across` is its radial scale, 0 for the cap's centre).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::{glow_units, light_dir, flat_normal, view_dir};
import z3d_pack_spellbook::vfx::growth_field::grow_place;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) q: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) l: vec4<f32>,
    @location(7) e: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // In cast space (the floor at 0), as the reference's grain reads it.
    @location(1) petal_world: vec3<f32>,
    // 0 stalk, 1 petal.
    @location(2) part: f32,
    @location(3) along: f32,
    @location(4) across: f32,
    @location(5) bloom: f32,
    @location(6) birth: f32,
    @location(7) seed: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let along = v.e.x;
    let across = v.e.y;
    let bearing = v.e.z;
    let part = step(0.0, v.e.w);
    let dice = max(v.e.w, 0.0);

    // The unfurl clock: 1 - birth runs over the rise and the opening; the first share of it
    // (open delay) the stalk is still climbing.
    var bloom = clamp(1.0 - v.b.z, 0.0, 1.0);
    let delay = clamp(u_open_delay(), 0.0, 0.95);
    bloom = clamp((bloom - delay) / max(1e-3, 1.0 - delay), 0.0, 1.0);
    // A small ripple inside each flower, so its petals don't all let go on one frame.
    let stagger = clamp(u_petal_stagger(), 0.0, 0.9);
    bloom = clamp((bloom - dice * stagger) / max(1e-3, 1.0 - stagger), 0.0, 1.0);
    bloom = pow(bloom, max(0.05, u_unfurl_curve()));

    let outward = vec3<f32>(cos(bearing), 0.0, sin(bearing));
    let lateral = vec3<f32>(-sin(bearing), 0.0, cos(bearing));

    var transformed: vec3<f32>;
    if (part < 0.5) {
        // The stalk: a unit prism given its real proportions here.
        let grip = mix(u_stem_radius(), u_heart_radius(), along) * across;
        let wilt = 1.0 - u_wilt() * u_release();
        transformed = outward * grip * wilt + vec3<f32>(0.0, u_stem_top() * along * wilt, 0.0);
    } else {
        // The centreline, a quadratic Bezier from the hinge on the heart's rim to the tip.
        let hinge = vec2<f32>(u_heart_radius(), 0.0);
        let mid = mix(u_bud().xy, u_open().xy, bloom);
        let tip = mix(u_bud().zw, u_open().zw, bloom);

        let s = along;
        let ms = 1.0 - s;
        let centre = ms * ms * hinge + 2.0 * ms * s * mid + s * s * tip;
        let slope = 2.0 * ms * (mid - hinge) + 2.0 * s * (tip - mid);
        let tangent_plane = normalize(slope + vec2<f32>(1e-5, 1e-5));
        // In-plane normal: for a blade standing up, radially outward (the petal's face).
        let face_plane = vec2<f32>(tangent_plane.y, -tangent_plane.x);

        // Half-width: zero at the hinge, widest a little past the middle.
        var half_width = u_width() * pow(max(sin(3.14159265 * pow(clamp(along, 0.0, 1.0), u_width_bias())), 0.0), u_taper());
        half_width *= 1.0 - u_shrink() * u_release();

        // The lengthwise crease (a tent fold about the midrib) and the cup.
        let fold = u_crease() * half_width * (1.0 - abs(across));
        let curl = -u_cup() * half_width * (1.0 - across * across);
        var planar = centre + face_plane * (fold + curl);

        // The release: tumbling about its own hinge, thrown outward and up.
        if (u_release() > 0.0) {
            let turn = u_spin() * u_release() * (0.35 + dice);
            let arm = planar - hinge;
            let cs = cos(turn);
            let sn = sin(turn);
            planar = hinge + vec2<f32>(arm.x * cs - arm.y * sn, arm.x * sn + arm.y * cs);
            planar += vec2<f32>(u_release_throw(), u_lift()) * u_release() * (0.55 + 0.9 * dice);
        }

        transformed = outward * planar.x + lateral * (across * half_width) + vec3<f32>(0.0, u_stem_top() + planar.y, 0.0);
    }

    let placed = grow_place(transformed, v.a, v.q, v.b);
    var o: Out;
    o.petal_world = placed;
    o.part = part;
    o.along = along;
    o.across = across;
    o.bloom = bloom;
    o.birth = v.b.z;
    o.seed = v.a.w;
    o.world = placed + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = flat_normal(in.world);
    let v = view_dir(in.world);
    let ndv = clamp(dot(n, v), 0.0, 1.0);
    let rim = pow(1.0 - ndv, u_fresnel_power());

    var body: vec3<f32>;
    var emissive_mask = 0.0;
    if (in.part < 0.5) {
        // A little sap-green variation up the stalk.
        body = u_color_stem() * (0.86 + 0.28 * fbm3(in.petal_world * 3.1 + in.seed * 9.0));
    } else {
        body = mix(u_color_base(), u_color_mid(), smoothstep(0.0, 0.55, in.along));
        body = mix(body, u_color_tip(), smoothstep(0.42, 1.0, in.along));

        // Veins: a hard midrib and a fan swept back along the blade, converging on the hinge.
        let across = abs(in.across);
        let midrib = pow(1.0 - across, 7.0);
        let fan = cos(in.across * u_vein_count() * 3.14159265 - in.along * 2.6);
        let vein = midrib + 0.4 * smoothstep(0.72, 1.0, abs(fan)) * (1.0 - across);
        body = mix(body, u_color_vein(), clamp(vein * u_veins(), 0.0, 1.0));

        // A fibrous grain in the world, so neighbouring petals look cut from one tissue.
        body *= 1.0 + u_grain() * (fbm3(in.petal_world * u_grain_scale() + in.seed * 13.0) - 0.5);

        // The heart: bright, tight to the hinge.
        emissive_mask = smoothstep(0.24, 0.0, in.along) * in.bloom;
    }

    // Backlit translucency: a petal is thin, and in a low sun the light comes through it.
    let through = pow(clamp(dot(v, -light_dir()), 0.0, 1.0), u_translucency_power());
    let thin = step(0.5, in.part) * (0.35 + 0.65 * smoothstep(0.1, 0.9, in.along));

    var glow = u_color_tip() * through * thin * u_translucency();
    glow += u_color_vein() * rim * u_fresnel() * u_edge_glow();
    glow += u_color_heart() * emissive_mask * u_heart_glow();
    glow += u_color_heart() * in.birth * u_birth_glow() * step(0.5, in.part);
    glow *= u_glow();
    glow /= 1.0 + glow * 0.3;

    // Petals thin out as they are thrown; the stalk doesn't.
    let shed = step(0.5, in.part) * u_release();

    var s = surface_new();
    s.color = body;
    s.alpha = clamp(u_opacity() * (1.0 - shed * shed), 0.0, 1.0);
    s.normal = n;
    s.roughness = u_roughness();
    s.metallic = 0.0;
    s.emissive = glow_units(glow);
    return shade(s, in.world, in.clip);
}
