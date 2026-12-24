// Abyssal Cage's soap film (after threejs-vfx's ThinFilmMaterial.js): a cage of bubbles placed
// entirely here from four dice each, coloured by thin-film interference. The hue is worked out
// from the film's thickness against the view angle: the two reflections differ in optical path
// by 2 n d cos(theta_t), plus the half-wave of the front reflection, and that spectrum is
// integrated over 400-700 nm against a fit of the CIE 1931 matching functions and turned into
// linear sRGB. A burst cuts a growing hole around a rupture point instead of fading.
//
// Per vertex: position = a unit sphere (its normal too), a = (the bubble's direction on the
// cage xyz, its decorrelation seed), b = (its size fraction, its pop roll, 0, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::{snoise, fbm3, hash11};
import z3d_pack_spellbook::shaders::common::{glow, soft, light_dir};

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
// Wavelength taps across 400-700 nm: a sampling rate, not a look.
const FILM_SAMPLES: i32 = 14;
const FILM_LAMBDA_MIN: f32 = 400.0;
const FILM_LAMBDA_SPAN: f32 = 300.0;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal_w: vec3<f32>,
    @location(1) view_w: vec3<f32>,
    // The point on the film, in the bubble's frame.
    @location(2) local_n: vec3<f32>,
    // Where the film gives way, same frame.
    @location(3) rupture: vec3<f32>,
    @location(4) seed: f32,
    // 0 at birth, 1 at the pop.
    @location(5) life: f32,
    // 0 before the pop, then 0..1 through it.
    @location(6) burst: f32,
    @location(7) born: f32,
    @location(8) view_depth: f32,
}

// A Gaussian with a different width either side of its peak.
fn lobe(w: f32, mu: f32, s_low: f32, s_high: f32) -> f32 {
    let s = select(s_high, s_low, w < mu);
    let t = (w - mu) / max(s, 1e-3);
    return exp(-0.5 * t * t);
}

// A multi-lobe piecewise-Gaussian fit of the CIE 1931 2-degree observer.
fn cie_fit(w: f32) -> vec3<f32> {
    let cx = 1.056 * lobe(w, 599.8, 37.9, 31.0) + 0.362 * lobe(w, 442.0, 16.0, 26.7) - 0.065 * lobe(w, 501.1, 20.4, 26.2);
    let cy = 0.821 * lobe(w, 568.8, 46.9, 40.5) + 0.286 * lobe(w, 530.9, 16.3, 31.1);
    let cz = 1.217 * lobe(w, 437.0, 11.8, 36.0) + 0.681 * lobe(w, 459.0, 26.0, 13.8);
    return vec3<f32>(cx, cy, cz);
}

// CIE XYZ (D65) to linear sRGB.
fn xyz_to_linear(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        3.2406 * c.x - 1.5372 * c.y - 0.4986 * c.z,
        -0.9689 * c.x + 1.8758 * c.y + 0.0415 * c.z,
        0.0557 * c.x - 0.2040 * c.y + 1.0570 * c.z,
    );
}

// The interference colour of a film `d` nanometres thick, seen at `cos_i` to its normal:
// its hue and saturation, normalised to about unit luminance.
fn film_colour(d: f32, cos_i: f32, ior: f32) -> vec3<f32> {
    let n = max(ior, 1.001);
    let sin2 = max(0.0, 1.0 - cos_i * cos_i);
    // Snell inside the film: grazing rays travel further, so the bands crowd the silhouette.
    let cos_t = sqrt(max(0.0, 1.0 - sin2 / (n * n)));
    let opd = 2.0 * n * d * cos_t;

    var xyz = vec3<f32>(0.0);
    var weight = 0.0;
    for (var i = 0; i < FILM_SAMPLES; i++) {
        let lambda = FILM_LAMBDA_MIN + FILM_LAMBDA_SPAN * (f32(i) + 0.5) / f32(FILM_SAMPLES);
        // The front reflection's half-wave folded into the sign.
        let intensity = 0.5 - 0.5 * cos(TAU * opd / lambda);
        let bar = cie_fit(lambda);
        xyz += bar * intensity;
        weight += bar.y;
    }
    xyz /= max(weight, 1e-4);
    return max(xyz_to_linear(xyz), vec3<f32>(0.0));
}

// Film thickness here, nanometres: drained thin at the crown, thinning over its life, marbled.
fn thickness_at(nl: vec3<f32>, seed: f32, life: f32) -> f32 {
    let crown = 0.5 + 0.5 * nl.y;
    let drain = clamp(u_drain(), 0.0, 1.0) * (u_drain_seed() + (1.0 - u_drain_seed()) * life);
    var d = u_thickness() * (1.0 - drain * crown);
    d *= 1.0 - clamp(u_thin_rate(), 0.0, 1.0) * life;
    // Sampled on the surface direction, so the swirls ride their own bubble.
    let swirl = fbm3(nl * u_marble_scale() + vec3<f32>(0.0, -u_flow() * u_age(), seed * 27.0));
    d *= 1.0 + u_marble() * swirl;
    return max(d, 0.0);
}

@vertex
fn vertex(v: Vertex) -> Out {
    let dir = normalize(v.a.xyz);
    let a_seed = v.a.w;
    let a_scale = v.b.x;
    let a_pop = v.b.y;

    // This bubble's own clock.
    let local = u_age() - a_seed * max(u_stagger(), 0.0);
    let born = clamp(local / max(u_inflate(), 0.02), 0.0, 1.0);
    let pop_at = max(u_pop_at() + a_pop * u_pop_spread(), 0.05);
    let life = clamp(local / pop_at, 0.0, 1.0);
    let burst = clamp((local - pop_at) / max(u_burst_time(), 0.01), 0.0, 1.0);

    // Inflation with an overshoot, swelling as the film gives out.
    var grow = smoothstep(0.0, 1.0, born);
    grow *= 1.0 + u_overshoot() * sin(born * PI) * (1.0 - born);
    grow *= 1.0 + u_swell() * smoothstep(0.62, 1.0, life);

    // Where it sits on the cage: breathing, and jostled along the cage only.
    let breathe = 1.0 + u_breathe() * sin(u_age() * TAU * u_breathe_speed() + a_seed * TAU + u_seed());
    var wob = vec3<f32>(
        snoise(dir * 1.7 + vec3<f32>(u_age() * u_jostle_speed(), a_seed * 9.1, u_seed())),
        snoise(dir * 1.7 + vec3<f32>(a_seed * 9.1, u_age() * u_jostle_speed() + 4.0, u_seed())),
        snoise(dir * 1.7 + vec3<f32>(u_seed(), a_seed * 9.1, u_age() * u_jostle_speed() + 8.0)),
    );
    wob -= dir * dot(wob, dir);

    // The squash flattens the cage, not the bubbles.
    let offset = vec3<f32>(dir.x, dir.y * u_cage_squash(), dir.z) * (u_cage_radius() * breathe);
    let centre = u_centre() + offset + wob * u_jostle();
    let radius = max(u_bubble_radius(), 0.0) * a_scale * grow;

    let n_local = normalize(v.position);
    let world = centre + n_local * radius + vec3<f32>(0.0, floor_height(), 0.0);

    // The crown, jittered, is where it gives way.
    let ja = hash11(a_seed * 31.7 + u_seed()) * TAU;
    let jb = hash11(a_seed * 13.1 + 5.0) * u_rupture_jitter();

    var o: Out;
    o.rupture = normalize(vec3<f32>(sin(jb) * cos(ja), cos(jb), sin(jb) * sin(ja)));
    o.local_n = n_local;
    o.normal_w = n_local;
    o.view_w = view.world_position - world;
    o.seed = a_seed;
    o.life = life;
    o.burst = burst;
    o.born = born;
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // The hole, cut before anything is shaded.
    let away = acos(clamp(dot(in.local_n, in.rupture), -1.0, 1.0));
    let hole = PI * pow(clamp(in.burst, 0.0, 1.0), 0.65);
    if (away < hole) {
        discard;
    }
    let retract = smoothstep(hole + max(u_burst_width(), 1e-3), hole, away) * step(0.001, in.burst);

    let n = normalize(in.normal_w);
    let v = normalize(in.view_w);
    // Both walls reflect: the far one is seen from behind.
    let cos_i = abs(dot(n, v));

    let d = thickness_at(in.local_n, in.seed, in.life);
    var hue = film_colour(d, cos_i, u_ior());
    hue = mix(vec3<f32>(dot(hue, vec3<f32>(0.2126, 0.7152, 0.0722))), hue, clamp(u_film_sat(), 0.0, 2.0));

    // Below a quarter-wave the interference goes to nothing by itself; the black colour only
    // says what little is left.
    let lum = dot(hue, vec3<f32>(0.2126, 0.7152, 0.0722));
    var colour = mix(u_color_black(), hue * u_color_body(), clamp(lum * 3.0, 0.0, 1.0));

    // The fresnel is amplitude only.
    let schlick = u_reflect() + (1.0 - u_reflect()) * pow(1.0 - cos_i, max(u_fresnel(), 0.1));
    colour *= schlick * u_film_gain();

    // The wash that keeps the silhouette legible.
    let rim = pow(1.0 - cos_i, max(u_rim_power(), 0.1));
    colour += u_color_rim() * rim * u_rim();

    // One glint.
    let h = normalize(light_dir() + v);
    colour += u_color_sheen() * pow(max(dot(n, h), 0.0), max(u_sheen_sharp(), 1.0)) * u_sheen() * schlick;

    // The retracting rim carries the film it has swallowed.
    colour += u_color_sheen() * retract * u_burst_flash();

    var alpha = clamp(schlick * (0.22 + 0.78 * lum) + rim * u_rim() * 0.4 + retract, 0.0, 1.0);
    alpha *= u_opacity() * u_fade() * smoothstep(0.0, 0.35, in.born);
    if (alpha < 0.004) {
        discard;
    }
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    colour *= u_glow() * u_global_glow();
    return vec4<f32>(glow(clamp(colour, vec3<f32>(0.0), vec3<f32>(48.0))) * alpha * fx.globals.z, 0.0);
}
