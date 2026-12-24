// A brood egg (after threejs-vfx's BroodEggMaterial.js): a two-piece chitin shell that inflates,
// thins and splits. The egg is two half-shells that meet on a torn seam; everything here is one
// pose over that shape, worked per vertex from the egg's own numbers.
//
// The only clock is the field's birth value, 1 to 0 across the whole hatch (the spell hands the
// field the sum of its rise and swell as the birth fade): where the swell starts, where the seam
// gives and where the husk stops being there are thresholds on it. There is no frame clock, so a
// clutch never throbs in unison: the throb's phase is the egg's seed, its clock the egg's ramp.
//
// The split turns each half rigidly about the z axis at its base, so the halves swing apart like
// doors and keep their curvature. Shaded flat, from the posed surface. The veins are drawn in
// shell coordinates (up the egg, and the cosine and sine of the bearing round it), so they hold
// still while the shell inflates.
//
// Per vertex: a growth field's inputs (see vfx/growth_field.wesl), and
// e = (cos bearing, sin bearing, rim weight: 1 on the torn edge, which half: +1 or -1).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{fbm3, ridged};
import z3d_pack_spellbook::shaders::common::{glow_units, light_dir, flat_normal, view_dir};
import z3d_pack_spellbook::vfx::growth_field::grow_place;

const PI2: f32 = 6.283185307179586;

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
    // (0..1 up the egg, cos bearing, sin bearing, rim weight).
    @location(1) shell: vec4<f32>,
    // (0..1 across the whole ramp, how far the inflation has got, how far the seam has opened,
    // the egg's seed).
    @location(2) beat: vec4<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let seed = v.a.w;
    let half = v.e.w;
    let up = v.l.y;
    let hatch = clamp(1.0 - v.b.z, 0.0, 1.0);
    let dice = fract(seed * 0.6180339887 + 0.137);

    let swell_t = clamp((hatch - u_swell_at()) / max(u_split_at() - u_swell_at(), 0.001), 0.0, 1.0);
    let split = pow(clamp((hatch - u_split_at()) / max(u_split_span(), 0.001), 0.0, 1.0), max(u_gape_curve(), 0.05));

    // The inflation. Width and height are separate: an egg under pressure goes fat before it
    // goes long.
    let grow = pow(swell_t, max(u_swell_curve(), 0.05));
    let pulse = u_throb() * sin((grow * u_throb_rate() + dice) * PI2) * swell_t;
    let waist = 1.0 - abs(up * 2.0 - 1.0);
    let wide = 1.0 + (u_swell() + pulse) * grow * (1.0 + u_bulge() * waist);
    let tall = 1.0 + (u_swell() * u_stretch() + pulse * 0.4) * grow;

    var p = v.l.xyz * vec3<f32>(wide, tall, wide);

    // The seam gives: this half turns about the z axis at the base.
    let angle = -half * u_gape() * split;
    let ca = cos(angle);
    let sa = sin(angle);
    p = vec3<f32>(p.x * ca - p.y * sa, p.x * sa + p.y * ca, p.z);
    p.x += half * u_gape_slide() * split;
    p.y += u_gape_lift() * split;

    let placed = grow_place(p, v.a, v.q, v.b);
    var o: Out;
    o.shell = vec4<f32>(up, v.e.xyz);
    o.beat = vec4<f32>(hatch, swell_t, split, seed);
    o.world = placed + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let hatch = in.beat.x;
    let swell_t = in.beat.y;
    let split = in.beat.z;
    let seed = in.beat.w;

    // Shell coordinates, not the world: the shell inflates, and a field in the world would slide
    // across it.
    let shell_coord = vec3<f32>(in.shell.yz * u_vein_scale(), in.shell.x * u_vein_bands() + seed);

    var vein = ridged(shell_coord);
    vein = smoothstep(0.42 + 0.3 * (1.0 - u_vein_sharp()), 0.98, vein);
    let mottle = fbm3(vec3<f32>(in.shell.yz * u_mottle_scale(), in.shell.x * u_mottle_scale() + seed));

    // Belly to crown: an egg is paler where it sits.
    var body = mix(u_color_belly(), u_color_shell(), clamp(in.shell.x, 0.0, 1.0));
    body = mix(body, u_color_shell() * 0.72, mottle * u_mottle());

    // The torn lip: 1 on the seam's edge, 0 a couple of rings in.
    let rim = smoothstep(1.0 - clamp(u_rim_width(), 0.01, 1.0), 1.0, in.shell.w);
    body = mix(body, body * (1.0 - clamp(u_rim_dark(), 0.0, 1.0)), rim);

    // The posed face's normal, towards the eye.
    let n = flat_normal(in.world);
    let facing = clamp(dot(n, view_dir(in.world)), 0.0, 1.0);
    let edge = pow(1.0 - facing, max(u_fresnel_power(), 0.05));

    // The translucency: a shell under pressure thins, and light starts coming through it. A
    // wrapped back-light across the whole belly, not a rim. (The reference reads the light's
    // direction against the normal as the eye sees it.)
    let n_eye = (view.view_from_world * vec4<f32>(n, 0.0)).xyz;
    let back = pow(clamp(dot(-n_eye, light_dir()) * 0.5 + 0.5, 0.0, 1.0), max(u_thin_power(), 0.05));
    let thin = back * u_thin() * swell_t;

    // The brood showing through: late, and through the veins.
    let showing = pow(swell_t, max(u_brood_rise(), 0.05));
    let lumen = showing * (0.35 + 0.65 * vein);

    var light = u_color_vein() * vein * u_veins() * (0.4 + 0.6 * swell_t);
    light += u_color_brood() * lumen * u_brood_glow();
    light += u_color_shell() * thin;
    light += u_color_shell() * edge * u_fresnel();
    light += u_color_rim() * rim * u_rim_glow() * split;

    // (The inside of an opened husk is shaded as the shell: the reference's own colour and glow
    // for it never reach the picture there.)

    // A soft ceiling: veins, brood and back-light can all peak at once on a swollen egg.
    light *= u_glow();
    light /= vec3<f32>(1.0) + light * 0.28;

    // The husk goes last, still catching light while it dissolves.
    let husk = 1.0 - smoothstep(clamp(u_husk_at(), 0.0, 0.999), 1.0, hatch);

    var s = surface_new();
    s.color = body;
    s.alpha = husk * clamp(u_husk_fade(), 0.0, 1.0);
    s.normal = n;
    s.roughness = u_roughness();
    s.metallic = 0.0;
    s.emissive = glow_units(light);
    return shade(s, in.world, in.clip);
}
