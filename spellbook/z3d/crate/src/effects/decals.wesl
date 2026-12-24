// Marks on the ground (after threejs-vfx's GroundDecals.js): one quad lying on the floor with a
// fully procedural fragment shader, so there are no decal textures and no projection. One shader,
// eight marks (`u_kind()`): 0 scorch, 1 ripple, 2 crack, 3 shockwave, 4 dust ring, 5 foam,
// 6 frost, 7 arc. Ripple, shockwave and arc are added light; the rest cover the floor.
//
// Per vertex: position a unit quad on the floor (x, 0, z in -0.5..0.5), uv.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::noise::{snoise, snoise01, fbm3, ridged, voronoi2};
import z3d_pack_spellbook::shaders::common::{glow, light_dir};

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Towards the sun, in the quad's own frame.
    @location(1) light: vec3<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    // Decals are turned about the vertical by a random angle to decorrelate their noise, so the
    // sun's direction is turned into the quad's frame here: the fragment stage's c.x runs along
    // the quad's +X and c.y along its -Z.
    let yaw = u_yaw();
    let ax = vec3<f32>(cos(yaw), 0.0, -sin(yaw));
    let az = vec3<f32>(sin(yaw), 0.0, cos(yaw));
    let l = light_dir();

    var world = u_centre() + (ax * v.position.x + az * v.position.z) * u_size();
    world.y += floor_height();

    var o: Out;
    o.uv = v.uv;
    o.light = normalize(vec3<f32>(dot(l, ax), l.y, -dot(l, az)));
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

// How deep settled snow lies at q (metres from the middle of the patch), about 0..1: banked
// drifts, the shouldered slabs where the crust has packed and cracked, and a fine grain on top.
// A height field: the frost mark differentiates it for a normal.
fn snow_depth(q: vec2<f32>, seed: f32, sharpness: f32) -> f32 {
    let drift = fbm3(vec3<f32>(q * 0.85, seed)) * 0.5 + 0.5;
    let cell = voronoi2(q * (1.4 + sharpness * 0.9) + seed * 7.0);
    let slabs = smoothstep(0.0, 0.55, cell.x) * 0.30 + cell.y * 0.12;
    let grain = snoise01(vec3<f32>(q * (7.0 + sharpness * 5.0), seed * 3.0)) * 0.15;
    return drift * 0.60 + slabs + grain;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let c = (in.uv - 0.5) * 2.0;
    let d = length(c);
    if (d > 1.0) {
        discard;
    }

    let age = u_age();
    let seed_u = u_seed();
    let width = u_width();
    let color_a = u_color_a();
    let color_b = u_color_b();
    let kind = u_kind();

    var alpha = 0.0;
    var color = color_a;
    let fade_out = 1.0 - smoothstep(0.55, 1.0, age);

    if (kind < 0.5) {
        // Scorch: burnt ground with cooling embers.
        let n = fbm3(vec3<f32>(c * 2.4, seed_u * 13.0));
        let burn = smoothstep(1.0, 0.15, d + n * 0.45);
        let embers = pow(max(0.0, snoise(vec3<f32>(c * 6.0, seed_u * 9.0 + time() * 0.35))), 4.0);
        alpha = burn * (0.85 * fade_out);
        color = mix(color_a, color_b, embers * (1.0 - age));
        color += embers * color_b * 2.5 * (1.0 - smoothstep(0.0, 0.6, age));
    } else if (kind < 1.5) {
        // Ripple: an expanding water ring.
        let radius = mix(0.05, 1.0, sqrt(age));
        let ring = smoothstep(width, 0.0, abs(d - radius));
        let inner = smoothstep(radius, radius - 0.35, d) * 0.22;
        let wobble = 0.75 + 0.25 * snoise(vec3<f32>(c * 5.0, seed_u * 4.0 + time()));
        alpha = (ring * wobble + inner) * fade_out;
        color = mix(color_a, color_b, ring);
    } else if (kind < 2.5) {
        // Crack: radial fractures with a hot glow.
        let ang = atan2(c.y, c.x);
        let branch = ridged(vec3<f32>(cos(ang), sin(ang), seed_u * 5.0) * 2.6);
        let spread = smoothstep(0.0, 0.45, age);
        let radial = smoothstep(spread, spread * 0.35, d);
        let crack = smoothstep(0.55 - width * 0.35, 0.85, branch) * radial;
        let heat = crack * (1.0 - smoothstep(0.1, 0.8, age));
        alpha = clamp(crack * 0.95 * fade_out, 0.0, 1.0);
        color = mix(color_a, color_b, heat);
        color += color_b * heat * 1.8;
    } else if (kind < 3.5) {
        // Shockwave: a thin expanding ring.
        let radius = mix(0.0, 1.0, pow(age, 0.55));
        let ring = smoothstep(width, 0.0, abs(d - radius));
        alpha = ring * (1.0 - age) * 0.9;
        color = mix(color_a, color_b, ring);
    } else if (kind < 4.5) {
        // Dust ring: a soft puff hugging the ground.
        let radius = mix(0.1, 1.0, pow(age, 0.4));
        let n = fbm3(vec3<f32>(c * 3.1, seed_u * 7.0 + time() * 0.2));
        let puff = smoothstep(radius, radius * 0.35, d) * (0.6 + n * 0.5);
        alpha = puff * (1.0 - age) * 0.7;
        color = mix(color_a, color_b, n * 0.5 + 0.5);
    } else if (kind < 5.5) {
        // Foam: a sheet thrown outward by the impact, which drains from the middle and dries
        // back into a ring, over wet stone that darkens and slowly dries.
        let front = mix(0.12, 1.0, pow(age, 0.42));
        let n = fbm3(vec3<f32>(c * 2.6, seed_u * 17.0 + time() * 0.12));
        // Water runs outward in fingers, so the front is never a clean circle.
        let ang = atan2(c.y, c.x);
        let fingers = 0.68 + 0.32 * snoise(vec3<f32>(cos(ang), sin(ang), seed_u * 3.0) * 3.5);
        let edge = d + n * 0.26;
        let reach = front * fingers;

        let sheet = smoothstep(reach, reach - 0.3, edge);
        let drain = smoothstep(reach * age * 0.9 - 0.05, reach * age + 0.3, edge + n * 0.12);
        let foam = sheet * mix(1.0, drain, smoothstep(0.12, 0.85, age));

        // Cell noise turns the sheet into bubbles.
        let cell = voronoi2(c * 9.0 + seed_u * 30.0);
        let bubbles = smoothstep(0.55, 0.04, cell.x);
        let rim = smoothstep(0.09, 0.0, abs(edge - reach)) * (1.0 - age);

        let wet = sheet * (1.0 - smoothstep(0.3, 1.0, age));
        let mask = clamp(foam * (0.5 + 0.65 * bubbles) + rim * 0.9, 0.0, 1.0);
        alpha = clamp(wet * 0.5 + mask, 0.0, 1.0) * fade_out;
        color = mix(color_a, color_b, clamp(mask * 1.3, 0.0, 1.0));
    } else if (kind < 6.5) {
        // Frost: snow driven into the ground where the cold went through it. Sampled in the
        // plane and shaded off a height field, so it banks and catches light like powder.
        // `width` (crystal sharpness) is the grain's frequency.
        let seed = seed_u * 37.0;
        let sharp = clamp(width, 0.05, 4.0);
        // In metres, so a small rime patch and a broad sheet have the same size of grain.
        let q = c * max(0.35, u_radius());

        // The drift: a ragged reach, never a disc.
        let warp = vec2<f32>(fbm3(vec3<f32>(q * 0.55, seed)), fbm3(vec3<f32>(q * 0.55, seed + 5.7))) * 0.45;
        let lobes = fbm3(vec3<f32>(q * 0.8 + warp, seed + 13.0));
        let grow = pow(age, 0.30);
        let reach = d * (1.0 - lobes * 0.40);
        let cover = smoothstep(grow, grow - 0.38, reach);
        if (cover < 0.004) {
            discard;
        }

        // Relief.
        let e = 0.16;
        let h = snow_depth(q, seed, sharp);
        let hx = snow_depth(q + vec2<f32>(e, 0.0), seed, sharp);
        let hy = snow_depth(q + vec2<f32>(0.0, e), seed, sharp);
        // A shallow bump: snow is soft, and a steep normal reads as gravel.
        let nrm = normalize(vec3<f32>((h - hx) / e * 0.30, 1.0, (h - hy) / e * 0.30));

        let lambert = clamp(dot(nrm, normalize(in.light)), 0.0, 1.0);
        // Snow scatters deep, so its own shadow goes blue, not black.
        let shade = 0.36 + 0.64 * pow(lambert, 0.8);

        // Thick in the middle, breaking into scattered grains at the rim.
        let lie = smoothstep(0.10, 0.52, cover * (0.34 + 0.78 * h));

        alpha = lie * fade_out * 0.95;
        color = mix(color_b * 0.55, mix(color_a, vec3<f32>(1.0), 0.45), shade);

        // Ice glints where the crust catches the light, stepped in time so they twinkle.
        let glint = smoothstep(0.90, 1.0, snoise01(vec3<f32>(q * 9.0, floor(time() * 7.0) * 0.37 + seed)));
        color += glint * pow(lambert, 2.0) * 1.5 * (1.0 - smoothstep(0.0, 0.7, age));

        // The advancing lip is still freezing, so it stays lit while it travels.
        let lip = smoothstep(0.10, 0.0, abs(reach - grow)) * (1.0 - smoothstep(0.0, 0.5, age));
        color = mix(color, mix(color_b, vec3<f32>(1.0), 0.6), lip * 0.55);
        alpha = clamp(alpha + lip * cover * 0.25 * fade_out, 0.0, 1.0);
    } else {
        // Arc: the burn a bolt leaves where it earthed itself. The filaments are sampled in the
        // plane with a warped lookup, so they meander and fork. `width` is how finely it splits.
        let warp = fbm3(vec3<f32>(c * 1.7, seed_u * 3.0)) * 0.5;
        let fil = ridged(vec3<f32>(c * (2.4 + width * 4.0) + warp, seed_u * 11.0));
        let veins = smoothstep(0.70, 0.96, fil);

        // A ragged front that opens outward, so the mark spreads from the strike.
        let grow = pow(age, 0.35);
        let edge = d + fbm3(vec3<f32>(c * 2.2, seed_u * 5.0)) * 0.25;
        let front = smoothstep(grow, grow * 0.15, edge);
        let hot = veins * front * (1.0 - smoothstep(0.0, 0.45, age));

        alpha = clamp(veins * front * 1.1, 0.0, 1.0) * fade_out;
        color = mix(color_a, color_b, clamp(veins * 1.4, 0.0, 1.0));
        color += color_b * hot * 1.8;
    }

    alpha *= u_intensity();
    if (alpha < 0.004) {
        discard;
    }

    color *= u_global_glow();
    if (u_additive() > 0.5) {
        return vec4<f32>(glow(color) * alpha, 0.0);
    }
    return vec4<f32>(glow(color), alpha * fx.globals.z);
}
