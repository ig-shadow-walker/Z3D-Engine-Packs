// Machined metal (the reference's HardSurface material, a patched MeshStandardMaterial): brushed
// steel with its grain drawn along the cut, mill scale, pits, bright worn edges, a stretched
// highlight off the sun and a black-body glow when it's hot. Lit by the scene's own lights.
//
// Per vertex: `position` is where the vertex is in cast space (bodies arrive already placed),
// `uv.x` the wear its edge takes (0 a flat face, 1 a sharp corner), `uv.y` heat added to this
// body's own, `a.xyz` the vertex on the unit body, `b.xyz` its normal in the world.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::lit::{Surface, surface_new, shade};
import z3d_pack_spellbook::shaders::noise::{fbm3, ridged};
import z3d_pack_spellbook::shaders::common::{glow_units, light_dir, view_dir};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) a: vec4<f32>,
    @location(3) b: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) body: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) wear: vec2<f32>,
}

const HARD_PI: f32 = 3.14159265;

// Which way the tool ran over the unit body at `p`: along the axis (linear), round it (a lathe)
// or out from it (a face cut).
fn hard_brush_dir(p: vec3<f32>) -> vec3<f32> {
    var axis = u_brush_axis();
    let len = length(axis);
    if (len > 1e-5) {
        axis = axis / len;
    } else {
        axis = vec3<f32>(0.0, 1.0, 0.0);
    }
    var t = axis;
    if (u_brush_mode() >= 1.5) {
        t = p - axis * dot(p, axis);
    } else if (u_brush_mode() >= 0.5) {
        t = cross(axis, p);
    }
    let tl = length(t);
    if (tl > 1e-5) {
        return t / tl;
    }
    return normalize(cross(axis, vec3<f32>(0.371, 0.629, 0.812)));
}

// The colour of a black body at `kelvin` (Kim et al.'s fit to the Planckian locus through XYZ, with
// a quadratic below 1667 K),
// scaled so its brightest channel is 1.
fn hard_blackbody(kelvin: f32) -> vec3<f32> {
    let t = clamp(kelvin, 700.0, 25000.0);
    let i1 = 1.0 / t;
    let i2 = i1 * i1;
    let i3 = i2 * i1;
    var x: f32;
    if (t < 1667.0) {
        let u = 1000.0 * i1;
        x = 0.32933 + 0.495206 * u - 0.171736 * u * u;
    } else if (t < 4000.0) {
        x = -0.2661239e9 * i3 - 0.2343589e6 * i2 + 0.8776956e3 * i1 + 0.179910;
    } else {
        x = -3.0258469e9 * i3 + 2.1070379e6 * i2 + 0.2226347e3 * i1 + 0.240390;
    }
    let x2 = x * x;
    let x3 = x2 * x;
    var y: f32;
    if (t < 2222.0) {
        y = -1.1063814 * x3 - 1.34811020 * x2 + 2.18555832 * x - 0.20219683;
    } else if (t < 4000.0) {
        y = -0.9549476 * x3 - 1.37418593 * x2 + 2.09137015 * x - 0.16748867;
    } else {
        y = 3.0817580 * x3 - 5.87338670 * x2 + 3.75112997 * x - 0.37001483;
    }
    y = max(y, 1e-3);
    let big_y = 1.0;
    let big_x = (x / y) * big_y;
    let big_z = ((1.0 - x - y) / y) * big_y;
    var rgb = vec3<f32>(
        3.2404542 * big_x - 1.5371385 * big_y - 0.4985314 * big_z,
        -0.9692660 * big_x + 1.8760108 * big_y + 0.0415560 * big_z,
        0.0556434 * big_x - 0.2040259 * big_y + 1.0572252 * big_z,
    );
    rgb = max(rgb, vec3<f32>(0.0));
    return rgb / max(max(rgb.r, max(rgb.g, rgb.b)), 1e-4);
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let world = v.position + vec3<f32>(0.0, floor_height(), 0.0);
    o.world = world;
    o.body = v.a.xyz;
    o.normal = v.b.xyz;
    o.wear = v.uv;
    // Drawn a hair towards the camera (the same pixel, 1/50000 of the way): the depth prepass
    // draws the same mesh with the engine's own vertex shader, which rounds differently, and
    // bands of the body would lose to that copy.
    let near = world + (view.world_position - world) * 2e-5;
    o.clip = view.clip_from_world * vec4<f32>(near, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // How the unit body and the world change across the pixel: they carry the brush direction
    // from the body out to the world, whatever placed the body.
    let bx = dpdx(in.body);
    let by = dpdy(in.body);
    let wx = dpdx(in.world);
    let wy = dpdy(in.world);

    let v = view_dir(in.world);
    var n = normalize(in.normal);
    if (u_flat() > 0.5) {
        let face = normalize(cross(wx, wy));
        n = face * sign(dot(face, v) + 1e-9);
    }
    let edge = in.wear.x;

    // The surface's four masks, in the unit body's own space so they ride with it.
    let t = hard_brush_dir(in.body);
    var q = in.body * u_grain_scale();
    let stretch = max(u_grain_stretch(), 1.0);
    q += t * dot(q, t) * (1.0 / stretch - 1.0);
    let grain = fbm3(q);
    let pit = smoothstep(0.42, 0.95, ridged(in.body * u_pit_scale()));
    let flake = fbm3(in.body * u_scale_scale() + vec3<f32>(17.3)) * 0.5 + 0.5;
    let edge_w = mix(0.34, 0.03, clamp(u_scale_sharp(), 0.0, 1.0));
    let scale = smoothstep(0.5 - edge_w, 0.5 + edge_w, flake);
    let wear = clamp(edge * (1.0 - clamp(u_wear_grain(), 0.0, 1.0) * (grain * 0.5 + 0.5)), 0.0, 1.0);

    let roughness = clamp(u_roughness() + grain * u_grain() * 0.22 + pit * u_pit() * 0.4 + scale * u_scale() * 0.4 - wear * u_wear() * 0.28, 0.035, 1.0);
    let metalness = clamp(u_metalness() - scale * u_scale() * 0.6, 0.0, 1.0);

    var body = u_color_metal();
    body = mix(body, u_color_deep(), pit * clamp(u_pit(), 0.0, 1.0));
    body = mix(body, u_color_scale(), scale * clamp(u_scale(), 0.0, 1.0));
    body = mix(body, u_color_polish(), wear * clamp(u_wear(), 0.0, 1.0) * 0.7);

    // The brush direction in the world: the step across the pixel that moves along it on the
    // body, taken in the world instead.
    let a11 = dot(bx, bx);
    let a12 = dot(bx, by);
    let a22 = dot(by, by);
    let det = a11 * a22 - a12 * a12;
    var tangent = vec3<f32>(0.0);
    if (det > 1e-6 * a11 * a22 && det > 0.0) {
        let b1 = dot(bx, t);
        let b2 = dot(by, t);
        tangent = wx * ((b1 * a22 - b2 * a12) / det) + wy * ((b2 * a11 - b1 * a12) / det);
    }
    var x_axis = tangent - n * dot(tangent, n);
    let xl = length(x_axis);
    if (xl > 1e-4 * max(length(tangent), 1e-12) && xl > 0.0) {
        x_axis = x_axis / xl;
    } else {
        // (Towards the camera's back, as the reference's view-space z.)
        let back = vec3<f32>(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z);
        x_axis = normalize(cross(n, back) + vec3<f32>(1e-4));
    }
    let b_axis = cross(n, x_axis);

    // Ward's stretched highlight off the sun: narrow across the grain, long along it.
    let l = light_dir();
    let ndl = dot(n, l);
    var ward = 0.0;
    if (ndl > 0.0) {
        let h = normalize(l + v);
        let ndv = max(dot(n, v), 1e-3);
        let ndh = max(dot(n, h), 1e-3);
        let rough = clamp(roughness, 0.03, 1.0);
        let alpha = rough * rough;
        let aspect = sqrt(1.0 - 0.9 * clamp(u_aniso(), 0.0, 1.0));
        let ax = max(alpha / max(aspect, 1e-3), 2e-3);
        let ay = max(alpha * aspect, 2e-3);
        let hx = dot(h, x_axis) / ax;
        let hy = dot(h, b_axis) / ay;
        ward = exp(-(hx * hx + hy * hy) / (ndh * ndh)) / (4.0 * HARD_PI * ax * ay * sqrt(max(ndl * ndv, 1e-4)));
        ward = min(ward, 24.0) * ndl;
    }
    ward *= (1.0 - scale * clamp(u_scale(), 0.0, 1.0) * 0.85);
    ward *= 1.0 + wear * clamp(u_wear(), 0.0, 1.0) * 0.6;

    // Heat: thin edges run cooler, and the glow climbs steeply with temperature.
    let heat = clamp(u_heat() + in.wear.y - edge * u_heat_edge(), 0.0, 1.0);
    let kelvin = mix(u_heat_cold(), u_heat_hot(), heat);
    let hot = hard_blackbody(kelvin);
    let power = pow(max(kelvin, 1.0) / max(u_heat_ref(), 1.0), max(u_heat_exponent(), 0.1));
    body = mix(body, hot, clamp(power * u_heat_tint(), 0.0, 1.0));

    var light = hot * power * u_heat_glow();
    light += u_color_spec() * ward * u_specular();
    light = light / (vec3<f32>(1.0) + light * 0.2);

    var s = surface_new();
    s.color = body;
    s.normal = n;
    s.roughness = roughness;
    s.metallic = metalness;
    s.emissive = glow_units(light);
    return shade(s, in.world, in.clip);
}
