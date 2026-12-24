// The meteor's burning wake, raymarched as a black-body volume (after threejs-vfx's
// VolumetricFireMaterial.js). The mesh is only a camera-facing proxy hull around the flight path:
// each fragment rebuilds the path's local frame from the hull's centre and tangent, fires a ray
// from the camera and integrates emission and soot absorption through a field built in four
// layers: a capsule silhouette with metre-scale lobes, vortex roll-up, warped turbulence, and a
// shredded fringe. Shaded by temperature (a Planckian radiator), with single scatter in the
// sooty fringe; premultiplied, so it both glows and blocks.
//
// Per vertex (a RibbonGeometry with its frame): position in cast space, fx0 = (normal, dist),
// fx1 = (side, random, 0, 0), fx2 = (centre, 0), fx3 = (tangent, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::scene_view_z;
import z3d_pack_spellbook::shaders::noise::{hash13, rot2};
import z3d_pack_spellbook::shaders::common::{glow, gradient4};

// Where the fringe shred starts and stops; the hull's width follows the outer one.
const REACH_LO: f32 = 1.15;
const REACH_HI: f32 = 1.55;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) nd: vec4<f32>,
    @location(3) edge: vec4<f32>,
    @location(4) centre: vec4<f32>,
    @location(5) tangent: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) centre: vec3<f32>,
    @location(2) tangent: vec3<f32>,
    @location(3) s: f32,
    @location(4) radius: f32,
}

// The flame's radius along the stream (0 tail, 1 head), in units of the tube radius: the burn
// grows toward the head while the spent gas behind it balloons.
fn flame_profile(u: f32) -> f32 {
    return (0.34 + 0.66 * pow(u, 0.55)) * (1.0 + u_wake_spread() * pow(1.0 - u, 1.8));
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let lift = vec3<f32>(0.0, floor_height(), 0.0);
    o.centre = v.centre.xyz + lift;
    o.tangent = normalize(v.tangent.xyz);
    // Metres from the tail of the stream (the hull is padded at both ends).
    o.s = v.nd.w * u_arc_length() - u_tail_pad();
    let u = clamp(o.s / max(u_stream_length(), 0.01), 0.0, 1.0);
    o.radius = u_radius() * flame_profile(u) * (1.0 + (u_head_size() - 1.0) * smoothstep(0.62, 1.0, u));
    o.world = v.position + lift;
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

// Trilinear value noise on a hashed lattice: cheap enough for a march.
fn vnoise(q: vec3<f32>) -> f32 {
    let i = floor(q);
    var f = fract(q);
    f = f * f * (3.0 - 2.0 * f);
    let a = hash13(i);
    let b = hash13(i + vec3<f32>(1.0, 0.0, 0.0));
    let c = hash13(i + vec3<f32>(0.0, 1.0, 0.0));
    let d = hash13(i + vec3<f32>(1.0, 1.0, 0.0));
    let e = hash13(i + vec3<f32>(0.0, 0.0, 1.0));
    let g = hash13(i + vec3<f32>(1.0, 0.0, 1.0));
    let h = hash13(i + vec3<f32>(0.0, 1.0, 1.0));
    let k = hash13(i + vec3<f32>(1.0, 1.0, 1.0));
    return mix(mix(mix(a, b, f.x), mix(c, d, f.x), f.y), mix(mix(e, g, f.x), mix(h, k, f.x), f.y), f.z);
}

// A unit-determinant rotation between octaves, so the lattice doesn't line up into a grid.
fn octave_rot() -> mat3x3<f32> {
    return mat3x3<f32>(0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);
}

// Turbulent flame field: x = the field 0..1, y = ridged filaments from the two finest octaves,
// z = the field cut to its two largest scales (temperature reads this).
fn flame_fbm(q: vec3<f32>, rise: f32) -> vec3<f32> {
    var p = q;
    var v = 0.0;
    var a = 0.5;
    var norm = 0.0;
    var scale = 1.0;
    var ridge = 0.0;
    var coarse = 0.5;
    for (var i = 0; i < 5; i++) {
        if (f32(i) >= u_octaves()) {
            break;
        }
        let n = vnoise(p);
        v += a * n;
        norm += a;
        if (i == 1) {
            coarse = v / norm;
        }
        if (i >= 3) {
            ridge = max(ridge, 1.0 - abs(n * 2.0 - 1.0));
        }
        // Each octave warped by the one before it, and drifting upward faster than the last.
        p = octave_rot() * p * 2.17 + (n - 0.5) * u_warp() * vec3<f32>(1.7, 0.9, 1.3);
        scale *= 2.17;
        p.y -= rise * scale * (1.0 + 0.6 * f32(i));
        a *= 0.55;
    }
    return vec3<f32>(v / max(norm, 1e-4), ridge, coarse);
}

// A Planckian radiator's colour in linear light (Tanner Helland's fit, 1000-40000 K).
fn blackbody(kelvin: f32) -> vec3<f32> {
    let t = clamp(kelvin, 1000.0, 12000.0) * 0.01;
    var c = vec3<f32>(0.0);
    if (t <= 66.0) {
        c.x = 1.0;
        c.y = 0.3900816 * log(t) - 0.6318414;
        if (t <= 19.0) {
            c.z = 0.0;
        } else {
            c.z = 0.5432068 * log(t - 10.0) - 1.1962540;
        }
    } else {
        c.x = 1.2929362 * pow(t - 60.0, -0.1332047);
        c.y = 1.1298909 * pow(t - 60.0, -0.0755148);
        c.z = 1.0;
    }
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return c * c * (0.6 + 0.4 * c);
}

// The flame at a world point: x = density, y = heat (0 at the perturbed surface, 1 in the core),
// z = how strongly the flame around it lights it (single scatter).
fn flame_sample(p: vec3<f32>, centre: vec3<f32>, tangent: vec3<f32>, vs: f32) -> vec3<f32> {
    let rel = p - centre;
    let ax = dot(rel, tangent);
    let perp = rel - tangent * ax;

    let s = vs + ax;
    let u = clamp(s / max(u_stream_length(), 0.01), 0.0, 1.0);
    let age = 1.0 - u;

    // A billowing wake behind a fireball at the nose.
    var radius = u_radius() * flame_profile(u) * (1.0 + (u_head_size() - 1.0) * smoothstep(0.62, 1.0, u));

    // A local frame whose up is world up, so buoyancy pulls the way gravity does.
    var up_axis = vec3<f32>(0.0, 1.0, 0.0) - tangent * tangent.y;
    let up_len = length(up_axis);
    up_axis = select(vec3<f32>(1.0, 0.0, 0.0), up_axis / max(up_len, 1e-6), up_len > 1e-3);
    let side_axis = cross(tangent, up_axis);

    let py = dot(perp, up_axis);
    let px = dot(perp, side_axis);

    // Buoyant stretch, mostly upward: a teardrop cross-section that drapes underneath.
    let plume = max(u_plume(), 0.05);
    let shaped_y = select(py / (1.0 + (plume - 1.0) * 0.25), py / plume, py > 0.0);
    var rad = length(vec2<f32>(px, shaped_y));

    // Round caps past either end.
    let over = s - clamp(s, 0.0, u_stream_length());
    rad = sqrt(rad * rad + over * over);

    // Nothing reaches past this, even with the lobes pushed fully out.
    let q_nominal = rad / max(radius, 1e-3);
    if (q_nominal > REACH_HI * (1.0 + u_bulge())) {
        return vec3<f32>(0.0);
    }

    let s_flow = s - time() * u_flow();

    // 1. Silhouette: lobes about as big as the flame is wide.
    let lobe = vnoise(vec3<f32>(px, py * 0.8, s_flow * 0.7) * u_bulge_scale() + vec3<f32>(u_seed(), time() * 0.25, 0.0)) * 2.0 - 1.0;
    radius *= 1.0 + u_bulge() * lobe;

    let q = rad / max(radius, 1e-3);
    let edge = 1.0 - q;
    if (edge < -1.2) {
        return vec3<f32>(0.0);
    }

    // 2. Vortex roll-up: the noise domain folded over by rings travelling back down the wake.
    let rp = rot2(s * u_swirl() * 0.3 + time() * u_swirl_speed() + u_seed()) * vec2<f32>(px, py);
    let phase = s * u_ring_freq() - time() * u_ring_speed() + u_seed();
    let roll = u_vortex() * sin(phase * 6.2831853) * smoothstep(0.0, 0.32, age) * exp(-q * q * 0.7);
    let rolled = rot2(roll) * vec2<f32>(s_flow * u_stream_stretch(), rp.y * u_tongue());

    // 3. Turbulence, drawn out into tall streamwise tongues, the fringe sheared up and back.
    var np = vec3<f32>(rp.x, rolled.y, rolled.x) * u_noise_frequency();
    np.y -= time() * u_buoyancy();
    np.y -= u_lick() * q * q;
    np.z += u_lick() * 0.45 * q * q;

    let fbm = flame_fbm(np, time() * u_buoyancy() * 0.06);
    let n = fbm.x * 2.0 - 1.0;
    let ridge = fbm.y;
    let coarse = fbm.z * 2.0 - 1.0;

    // Filaments belong to the fringe; subtracted, so they deepen the gaps between lobes.
    let fringe = smoothstep(0.3, 1.05, q);
    let turbulent = n * 0.75 + (0.5 - ridge) * u_wisp() * fringe;

    // 4. Shred: a solid core, a fringe torn apart, bounded past REACH_LO; the wake churns more.
    let shred = mix(mix(0.26, 1.0, age), 1.8 * u_shred(), smoothstep(0.06, 1.05, q)) * (1.0 - smoothstep(REACH_LO, REACH_HI, q));
    let erosion = u_noise_strength() * shred * (1.0 + 1.3 * age);
    var field = edge + turbulent * erosion;
    field -= u_detachment() * age * 0.55;

    // Temperature has its own blunter field: the capsule falloff, nudged by the coarse octaves.
    let heat_field = edge + coarse * u_heat_follow() * u_noise_strength() * shred - u_detachment() * age * 0.55;

    var d = smoothstep(0.0, clamp(u_softness(), 0.05, 1.0), field);
    if (d <= 0.0) {
        return vec3<f32>(0.0);
    }

    d *= smoothstep(0.0, max(u_tail_fade(), 0.01), u);
    d *= 1.0 - select(0.0, smoothstep(1.0 - u_head_fade(), 1.0, u), u_head_fade() >= 0.001);

    var interior = clamp(heat_field * u_heat_focus(), 0.0, 1.0);
    // Spent gas has mixed: roughly one temperature, dimming.
    interior = mix(interior, 0.55, age * age * 0.65);
    let cool = mix(u_tail_heat(), 1.0, pow(u, 0.55));
    let heat = clamp(pow(interior, max(u_heat_falloff(), 0.05)) * cool, 0.0, 1.0);

    // Cool gas close to the burning core is bathed in its light.
    let bath = exp(-max(q - 0.5, 0.0) * u_scatter_falloff()) * (1.0 - heat);

    return vec3<f32>(d * u_density(), heat, bath);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let ro = view.world_position;
    let rd = normalize(in.world - ro);

    // Bound the march with the ellipsoid the volume occupies (lifted off the axis, since the
    // plume only stretches upward), solved as a unit sphere in the squashed frame.
    let reach = REACH_HI * (1.0 + u_bulge());
    var up = vec3<f32>(0.0, 1.0, 0.0) - in.tangent * in.tangent.y;
    let up_len = length(up);
    up = select(vec3<f32>(1.0, 0.0, 0.0), up / max(up_len, 1e-6), up_len > 1e-3);
    let side = cross(in.tangent, up);

    let r_perp = max(in.radius * reach, u_radius() * 0.2);
    let r_up = r_perp * max(u_plume(), 1.0);
    let r_down = r_perp * (1.0 + (max(u_plume(), 1.0) - 1.0) * 0.25);
    let r_vert = (r_up + r_down) * 0.5;
    let origin = in.centre + up * (r_up - r_down) * 0.5;
    // Down the barrel of the stream a ray stays inside for its whole length.
    let axial = abs(dot(rd, in.tangent));
    let r_long = mix(r_perp, max(u_stream_length() * 0.6, r_perp), axial * axial);

    let o = ro - origin;
    let eo = vec3<f32>(dot(o, side) / r_perp, dot(o, up) / r_vert, dot(o, in.tangent) / r_long);
    let ed = vec3<f32>(dot(rd, side) / r_perp, dot(rd, up) / r_vert, dot(rd, in.tangent) / r_long);
    let ea = dot(ed, ed);
    let eb = dot(eo, ed);
    let ec = dot(eo, eo) - 1.0;
    let disc = eb * eb - ea * ec;
    if (disc <= 0.0) {
        discard;
    }
    let esq = sqrt(disc);
    let max_radius = r_perp;
    let t0 = max((-eb - esq) / ea, 0.02);
    var t1 = (-eb + esq) / ea;

    // Clip the march on the opaque scene.
    let dzdt = (view.view_from_world * vec4<f32>(rd, 0.0)).z;
    let t_scene = select(1e6, scene_view_z(in.clip) / -dzdt, dzdt < -1e-5);
    t1 = min(t1, t_scene);
    if (t1 <= t0) {
        discard;
    }

    let steps = clamp(u_steps(), 6.0, 72.0);
    let base_step = (t1 - t0) / steps;
    // A per-pixel start, so the slices turn into grain instead of onion rings.
    var t = t0 + base_step * hash13(vec3<f32>(in.clip.xy, fract(time()) * 64.0));

    // One flicker for the whole ray: a slow roll and a fast tremor, clamped.
    let flick_n = vnoise(vec3<f32>(time() * 5.3, u_seed(), 0.0)) * 0.7 + vnoise(vec3<f32>(time() * 13.1, u_seed() * 2.0, 5.0)) * 0.3;
    let flick = clamp(1.0 + u_flicker() * 0.6 * (flick_n * 2.0 - 1.0), 0.4, 1.7);

    var acc = vec3<f32>(0.0);
    var transmittance = 1.0;
    // Coast through empty space at a coarser stride, back to the fine one on a hit.
    var stride = 1.0;

    for (var i = 0; i < 72; i++) {
        if (t >= t1 || transmittance < 0.012) {
            break;
        }
        let hit = flame_sample(ro + rd * t, in.centre, in.tangent, in.s);
        var d = hit.x;
        let heat = hit.y;
        let bath = hit.z;
        var step_size = base_step * stride;

        if (d > 0.002) {
            stride = 1.0;
            step_size = base_step;
            // Soften the contact with whatever the march ran into.
            d *= clamp((t_scene - t) / max(max_radius * 0.6, 1e-3), 0.0, 1.0);

            let kelvin = mix(u_temp_edge(), u_temp_core(), heat);
            let artistic = gradient4(u_color_core(), u_color_mid(), u_color_edge(), u_color_smoke(), pow(1.0 - heat, 0.85));
            let tint = mix(blackbody(kelvin), artistic, clamp(u_palette(), 0.0, 1.0));

            // Radiated power as a high power of temperature.
            let power = pow(kelvin / max(u_temp_core(), 1.0), u_emission_curve());
            var emission = tint * power;
            // Single scatter: the sooty gas around the burn reflects it.
            emission += mix(u_color_edge(), u_color_mid(), bath) * u_scatter() * bath * bath * 0.06;

            acc += emission * u_emission() * flick * d * transmittance * step_size;

            // Soot extinction, with a floor even in the hottest gas.
            transmittance *= exp(-d * u_soot() * mix(1.0, u_core_clarity(), heat * heat) * step_size);
        } else {
            stride = min(stride * 1.6, 2.2);
        }

        t += step_size;
    }

    let alpha = clamp((1.0 - transmittance) * u_opacity(), 0.0, 1.0);
    let color = acc * u_opacity() * u_global_glow() * mix(0.65, 1.0, u_shader_intensity());
    if (alpha < 0.002 && max(color.r, max(color.g, color.b)) < 0.002) {
        discard;
    }

    return vec4<f32>(glow(color) * fx.globals.z, alpha * fx.globals.z);
}
