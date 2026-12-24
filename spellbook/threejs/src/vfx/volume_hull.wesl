// A medium raymarched inside a simple hull (after threejs-vfx's VolumeHull.js): flame, smoke,
// ash, spores, sand, mist, boiling gas or a void, in a box, cylinder, cone, dome or sphere. The
// hull's back faces are drawn with no depth test; each pixel finds where its ray enters and
// leaves the hull analytically, marches the medium between, and stops at the scene's depth
// itself, so the volume fades into what it touches instead of being sliced by it.
//
// Lines starting `//#if NAME`, `//#else` and `//#endif` pick the hull's and the medium's code:
// the volume hull's own code (vfx/volume_hull.rs, .ts) keeps the blocks whose name it asked for
// before the file is compiled. Names: BOX CYLINDER CONE DOME SPHERE, FLAME SMOKE ASH SPORE SAND
// MIST GAS_BOIL VOID, and SHADOW (the taps towards the sun).
//
// Per vertex: the unit hull's position (sized here by `size`, so the hull's own frame is metres).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::scene_view_z;
import z3d_pack_spellbook::shaders::noise::{hash13, hash31, rot2};
import z3d_pack_spellbook::shaders::common::{glow, light_dir, gradient4};

// The most samples a ray takes (the volume hull writes its own count here).
const VH_MAX_STEPS: i32 = 48;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // In cast space (the floor at height 0).
    @location(0) world: vec3<f32>,
}

// GLSL's smoothstep, edges either way round.
fn vh_ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// A vector turned by a unit quaternion.
fn vh_turn(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.world = u_anchor() + vh_turn(u_turn(), v.position * u_size());
    o.clip = view.clip_from_world * vec4<f32>(o.world + vec3<f32>(0.0, floor_height(), 0.0), 1.0);
    return o;
}

// Value noise on a hashed lattice: about a third of the cost of simplex noise, and called up to
// the step count times (1 + taps) per pixel.
fn vh_noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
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

// A turn between octaves, so their lattices don't line up into a grid.
const VH_OCTAVE_ROT: mat3x3<f32> = mat3x3<f32>(0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);

fn vh_fbm(p_in: vec3<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var a = 0.5;
    var norm = 0.0;
    for (var i = 0; i < 5; i++) {
        if (f32(i) >= u_octaves()) {
            break;
        }
        let n = vh_noise(p);
        v += a * n;
        norm += a;
        // Each octave is warped by the one before: the billow.
        p = VH_OCTAVE_ROT * p * 2.13 + (n - 0.5) * u_noise_warp() * vec3<f32>(1.7, 0.9, 1.3);
        a *= 0.55;
    }
    return v / max(norm, 1e-4);
}

// One sparse point per lattice cell (embers, glints, stars): x how bright, y the cell's own number.
fn vh_speck(p: vec3<f32>, density: f32, size: f32) -> vec2<f32> {
    let cell = floor(p);
    let id = hash13(cell + 5.1);
    if (id > clamp(density, 0.0, 1.0)) {
        return vec2<f32>(0.0, id);
    }
    let centre = vec3<f32>(0.5) + (hash31(id * 77.0) - 0.5) * (1.0 - size);
    return vec2<f32>(1.0 - vh_ss(size * 0.3, size * 0.5, length(fract(p) - centre)), id);
}

// Henyey-Greenstein: how much light a medium throws towards the eye.
fn vh_phase_hg(cos_theta: f32, g_in: f32) -> f32 {
    let g = clamp(g_in, -0.92, 0.92);
    let gg = g * g;
    let d = 1.0 + gg - 2.0 * g * cos_theta;
    return (1.0 - gg) / (12.566370614 * max(d * sqrt(max(d, 1e-4)), 1e-4));
}

// A stretch of the ray, in metres along it.
struct VhSpan {
    lo: f32,
    hi: f32,
    ok: bool,
}

// Clips the stretch to the slab a <= o + d t <= b.
fn vh_clip_slab(o: f32, d: f32, a: f32, b: f32, s: VhSpan) -> VhSpan {
    if (abs(d) < 1e-6) {
        return VhSpan(s.lo, s.hi, o >= a && o <= b);
    }
    var ta = (a - o) / d;
    var tb = (b - o) / d;
    if (ta > tb) {
        let swap = ta;
        ta = tb;
        tb = swap;
    }
    let lo = max(s.lo, ta);
    let hi = min(s.hi, tb);
    return VhSpan(lo, hi, hi > lo);
}

// Clips the stretch to A t^2 + 2 B t + C <= 0.
fn vh_clip_quadric(a: f32, b: f32, c: f32, s: VhSpan) -> VhSpan {
    var lo = s.lo;
    var hi = s.hi;
    if (abs(a) < 1e-7) {
        if (abs(b) < 1e-9) {
            return VhSpan(lo, hi, c <= 0.0);
        }
        let r = -c / (2.0 * b);
        if (b > 0.0) {
            hi = min(hi, r);
        } else {
            lo = max(lo, r);
        }
        return VhSpan(lo, hi, hi > lo);
    }
    let disc = b * b - a * c;
    if (disc < 0.0) {
        return VhSpan(lo, hi, a < 0.0);
    }
    let root = sqrt(disc);
    var r0 = (-b - root) / a;
    var r1 = (-b + root) / a;
    if (r0 > r1) {
        let swap = r0;
        r0 = r1;
        r1 = swap;
    }
    if (a > 0.0) {
        lo = max(lo, r0);
        hi = min(hi, r1);
    } else {
        // Outside the roots: two stretches, and the longer one is kept.
        let lo_a = max(lo, r1);
        let hi_a = hi;
        let lo_b = lo;
        let hi_b = min(hi, r0);
        if (hi_a - lo_a >= hi_b - lo_b) {
            lo = lo_a;
            hi = hi_a;
        } else {
            lo = lo_b;
            hi = hi_b;
        }
    }
    return VhSpan(lo, hi, hi > lo);
}

// Where the ray is inside the hull, in the hull's own frame.
fn vh_hull_span(ro: vec3<f32>, rd: vec3<f32>) -> VhSpan {
    var s = VhSpan(0.0, 1e6, true);
    let size = u_size();
//#if BOX
    s = vh_clip_slab(ro.x, rd.x, -size.x, size.x, s);
    if (!s.ok) {
        return s;
    }
    s = vh_clip_slab(ro.y, rd.y, 0.0, size.y, s);
    if (!s.ok) {
        return s;
    }
    s = vh_clip_slab(ro.z, rd.z, -size.z, size.z, s);
    if (!s.ok) {
        return s;
    }
//#endif
//#if CYLINDER
    s = vh_clip_slab(ro.y, rd.y, 0.0, size.y, s);
    if (!s.ok) {
        return s;
    }
    let o = ro.xz / size.xz;
    let d = rd.xz / size.xz;
    s = vh_clip_quadric(dot(d, d), dot(o, d), dot(o, o) - 1.0, s);
    if (!s.ok) {
        return s;
    }
//#endif
//#if CONE
    // Apex at the origin, opening along +z.
    s = vh_clip_slab(ro.z, rd.z, 0.0, size.z, s);
    if (!s.ok) {
        return s;
    }
    let o = ro / size;
    let d = rd / size;
    s = vh_clip_quadric(d.x * d.x + d.y * d.y - d.z * d.z, o.x * d.x + o.y * d.y - o.z * d.z, o.x * o.x + o.y * o.y - o.z * o.z, s);
    if (!s.ok) {
        return s;
    }
//#endif
//#if DOME
    s = vh_clip_slab(ro.y, rd.y, 0.0, size.y, s);
    if (!s.ok) {
        return s;
    }
    let o = ro / size;
    let d = rd / size;
    s = vh_clip_quadric(dot(d, d), dot(o, d), dot(o, o) - 1.0, s);
    if (!s.ok) {
        return s;
    }
//#endif
//#if SPHERE
    let o = ro / size;
    let d = rd / size;
    s = vh_clip_quadric(dot(d, d), dot(o, d), dot(o, o) - 1.0, s);
    if (!s.ok) {
        return s;
    }
//#endif
    s.lo = max(s.lo, 0.0);
    s.ok = s.hi > s.lo;
    return s;
}

// How far inside the silhouette a point is: 1 at the core, 0 on the surface, negative outside
// (the hull is drawn `margin` larger than the silhouette, so noise can push past it).
fn vh_hull_shape(p: vec3<f32>) -> f32 {
    let inv = 1.0 / max(1.0 - u_margin(), 0.05);
    let size = u_size();
//#if BOX
    let lat = abs(p.xz) / size.xz * inv;
    // Between a rectangular footprint and the ellipse inside it.
    let side = 1.0 - mix(max(lat.x, lat.y), length(lat), clamp(u_round(), 0.0, 1.0));
    let yn = clamp(p.y / max(size.y, 1e-4) * inv, 0.0, 1.0);
    return side * mix(1.0, 1.0 - yn, u_height_bias()) * (1.0 - vh_ss(1.0 - u_feather(), 1.0, yn));
//#endif
//#if CYLINDER
    let r = length(p.xz / size.xz) * inv;
    let yn = clamp(p.y / max(size.y, 1e-4) * inv, 0.0, 1.0);
    return (1.0 - r) * mix(1.0, 1.0 - yn, u_height_bias()) * (1.0 - vh_ss(1.0 - u_feather(), 1.0, yn));
//#endif
//#if CONE
    let zn = clamp(p.z / max(size.z, 1e-4) * inv, 0.0, 1.0);
    // By the local radius: 0 on the axis and 1 on the side at every station along the cone.
    let w = max(zn, 0.02);
    let r = length(vec2<f32>(p.x / (size.x * w), p.y / (size.y * w))) * inv;
    // Hollow moves the density's peak off the axis: a sheath.
    let core = 1.0 - abs(r - u_hollow()) / max(1.0 - u_hollow(), 1e-3);
    return core * vh_ss(0.0, max(u_throat(), 1e-3), zn) * (1.0 - vh_ss(1.0 - u_feather(), 1.0, zn));
//#endif
//#if DOME
    let r = length(p / size) * inv;
    let yn = clamp(p.y / max(size.y, 1e-4) * inv, 0.0, 1.0);
    return (1.0 - r) * mix(1.0, 1.0 - yn, u_height_bias());
//#endif
//#if SPHERE
    let r = length(p / size) * inv;
    let yn = clamp(p.y / max(size.y, 1e-4) * 0.5 + 0.5, 0.0, 1.0);
    return (1.0 - r) * mix(1.0, 1.0 - yn, u_height_bias());
//#endif
}

// Where the noise is read: in the scene's frame (the grain stays put as the hull moves)...
fn vh_world_domain(wp: vec3<f32>) -> vec3<f32> {
    var p = wp - u_flow() * time();
    p.y -= u_rise() * time();
    p.y *= mix(1.0, 5.0, clamp(u_flatten(), 0.0, 1.0));
    return p * u_noise_frequency() + u_seed();
}

// ...or in the hull's own (the grain follows it), streaming along its axis.
fn vh_local_domain(lp: vec3<f32>) -> vec3<f32> {
    var p = lp;
//#if CONE
    p.z -= u_jet() * time();
    let turned = rot2(u_swirl() * time()) * p.xy;
    p = vec3<f32>(turned, p.z);
//#else
    p.y -= u_jet() * time();
    let turned = rot2(u_swirl() * time()) * p.xz;
    p = vec3<f32>(turned.x, p.y, turned.y);
    p.y *= mix(1.0, 5.0, clamp(u_flatten(), 0.0, 1.0));
//#endif
    return p * u_noise_frequency() + u_seed();
}

//#if GAS_BOIL
// Bubbles that swell and pop, each cell on its own clock: x the bubble's shell, y its pop.
fn vh_boil_field(p: vec3<f32>) -> vec2<f32> {
    let w = vh_noise(p * 0.4) - 0.5;
    let warped = p + w * u_boil_warp() * vec3<f32>(1.7, 0.9, 1.3);
    let cell = floor(warped);
    let f = warped - cell;

    let seed = hash13(cell + u_seed());
    let phase = fract(time() * u_boil_rate() * (0.55 + 0.9 * seed) + seed * 7.31);

    let grow = vh_ss(0.0, 0.55, phase);
    let pop = vh_ss(0.80, 1.0, phase);
    let event = pop * (1.0 - vh_ss(0.96, 1.0, phase));

    let size = clamp(u_boil_size(), 0.05, 1.0);
    let radius = size * 0.5 * min(grow * (1.0 + u_boil_pop() * pop), 1.0);
    let centre = vec3<f32>(0.5) + (hash31(seed * 91.7) - 0.5) * (1.0 - size);
    let shell = 1.0 - vh_ss(radius * 0.45, radius, length(f - centre));
    return vec2<f32>(shell * (1.0 - pop * 0.85), event);
}
//#endif

// The medium at a point: its density, and what its colour is made from.
struct VhSample {
    d: f32,
    shape: f32,
    detail: f32,
    event: f32,
}

fn vh_medium_density(lp: vec3<f32>, wp: vec3<f32>) -> VhSample {
    var m = VhSample(0.0, vh_hull_shape(lp), 0.5, 0.0);

    // Nothing the noise could reach: most of a tight hull's samples stop here.
    var reachable = -3.34 * u_noise_strength();
//#if GAS_BOIL
    reachable -= 0.75 * u_boil_depth();
//#endif
    if (m.shape < reachable) {
        return m;
    }

//#if FLAME
    // Flame follows the hull.
    var domain = vh_local_domain(lp);
    domain.y -= u_rise() * time() * u_noise_frequency();
//#else
    let domain = vh_world_domain(wp);
//#endif

    m.detail = vh_fbm(domain);
    let n = m.detail * 2.0 - 1.0;

    // The noise eats harder towards the surface: a solid core with a ragged edge.
    let fringe = clamp(1.0 - m.shape, 0.0, 2.0);
    let erosion = u_noise_strength() * (0.22 + 0.78 * fringe * fringe);
    var field = m.shape + n * erosion;

//#if GAS_BOIL
    let boil = vh_boil_field(wp * u_boil_scale());
    field += (boil.x - 0.25) * u_boil_depth();
    m.event = boil.y * boil.x;
//#endif

    var d = vh_ss(0.0, max(u_softness(), 0.02), field);
    if (d <= 0.0) {
        return m;
    }
    d = pow(d, max(u_density_curve(), 0.05));

//#if SAND
    d *= mix(1.0, vh_ss(0.42, 0.72, m.detail), clamp(u_detail(), 0.0, 1.0));
//#endif
//#if SPORE
    d *= mix(1.0, 0.3 + 0.7 * m.detail, clamp(u_detail(), 0.0, 1.0));
//#endif

    m.d = d * u_density();
    return m;
}

// What a sample gives off, and what it scatters.
struct VhLook {
    emit: vec3<f32>,
    albedo: vec3<f32>,
}

fn vh_medium_shade(m: VhSample, wp: vec3<f32>) -> VhLook {
    let s = clamp(m.shape, 0.0, 1.0);
    var look = VhLook(vec3<f32>(0.0), gradient4(u_color_core(), u_color_mid(), u_color_edge(), u_color_deep(), 1.0 - s));
//#if FLAME
    let heat = clamp(s * 1.35, 0.0, 1.0);
    look.emit = gradient4(u_color_core(), u_color_mid(), u_color_edge(), u_color_deep(), pow(1.0 - heat, 0.85));
    look.albedo *= 0.15;
//#endif
//#if ASH
    var ember = vh_speck(wp * u_speck_scale(), u_speck_density(), u_speck_size());
    ember.x *= 0.35 + 0.65 * sin(time() * 9.0 + ember.y * 61.0);
    look.emit = u_color_speck() * max(ember.x, 0.0) * u_speck_glow() * s;
//#endif
//#if SPORE
    var glint = vh_speck(wp * u_speck_scale(), u_speck_density(), u_speck_size());
    glint.x *= 0.4 + 0.6 * sin(time() * 2.2 + glint.y * 47.0);
    look.emit = u_color_speck() * max(glint.x, 0.0) * u_speck_glow();
//#endif
//#if GAS_BOIL
    look.emit = u_color_event() * m.event * u_boil_flash();
//#endif
//#if VOID
    var star = vh_speck(wp * u_speck_scale(), u_speck_density(), u_speck_size());
    star.x *= 0.55 + 0.45 * sin(time() * 2.6 + star.y * 51.0);
    look.emit = u_color_speck() * star.x * u_speck_glow();
    look.albedo *= 0.06;
//#endif
    return look;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // In cast space.
    let ro_w = view.world_position - vec3<f32>(0.0, floor_height(), 0.0);
    let rd_w = normalize(in.world - ro_w);

    // The hull's frame is a turn and a move, so the ray keeps one parameter, in metres, in both
    // frames: the hull test runs in the hull's, the contact and absorption in the scene's.
    let back = vec4<f32>(-u_turn().xyz, u_turn().w);
    let ro_l = vh_turn(back, ro_w - u_anchor());
    let rd_l = vh_turn(back, rd_w);

    let span = vh_hull_span(ro_l, rd_l);
    if (!span.ok) {
        discard;
        return vec4<f32>(0.0);
    }
    let t0 = max(span.lo, 0.02);

    // The march stops at the opaque scene, so the volume fades into the contact.
    let ahead = -(view.view_from_world * vec4<f32>(rd_w, 0.0)).z;
    var t_scene = 1e6;
    if (ahead > 1e-5) {
        t_scene = scene_view_z(in.clip) / ahead;
    }
    let t1 = min(span.hi, t_scene);
    if (t1 <= t0) {
        discard;
        return vec4<f32>(0.0);
    }

    let steps = clamp(u_steps(), 4.0, f32(VH_MAX_STEPS));
    let base_step = (t1 - t0) / steps;

    // A dithered start turns the slices into grain.
    let dither = hash13(vec3<f32>(in.clip.xy, fract(time()) * 64.0));
    var t = t0 + base_step * mix(0.5, dither, clamp(u_jitter(), 0.0, 1.0));

    let sun = light_dir();
    let light_l = vh_turn(back, sun);
    let phase = vh_phase_hg(dot(rd_w, sun), u_anisotropy()) * 12.566370614;

    var acc = vec3<f32>(0.0);
    var transmittance = 1.0;
    // Empty stretches are crossed at a coarser stride, dropped the moment anything is hit.
    var stride = 1.0;

    for (var i = 0; i < VH_MAX_STEPS; i++) {
        if (t >= t1 || transmittance < 0.012) {
            break;
        }

        let wp = ro_w + rd_w * t;
        let lp = ro_l + rd_l * t;

        let m = vh_medium_density(lp, wp);
        var d = m.d;
        var step_size = base_step * stride;

        if (d > 0.002) {
            stride = 1.0;
            step_size = base_step;

            // Softens the contact with whatever the march ran into.
            d *= clamp((t_scene - t) / max(u_contact(), 1e-3), 0.0, 1.0);

            let look = vh_medium_shade(m, wp);

            var shadow = 1.0;
//#if SHADOW
            // One or two taps towards the sun: what gives an absorbing medium a lit side.
            if (u_shadow_taps() > 0.5) {
                var occ = 0.0;
                var taps = 0.0;
                for (var k = 0; k < 2; k++) {
                    if (f32(k) >= u_shadow_taps()) {
                        break;
                    }
                    let h = u_shadow_length() * (0.45 + f32(k) * 1.1);
                    occ += vh_medium_density(lp + light_l * h, wp + sun * h).d;
                    taps += 1.0;
                }
                // Averaged, then an optical depth over one shadow length.
                shadow = exp(-occ / max(taps, 1.0) * u_absorption() * u_shadow_length() * u_shadow_strength());
            }
//#endif

            // (The ambient term stands in for light scattered more than once.)
            let radiance = look.emit * u_emission() * pow(clamp(d, 0.0, 1.0), max(u_emission_curve(), 0.05))
                + look.albedo * u_color_light() * u_scatter() * (phase * shadow + u_ambient());

            acc += radiance * d * transmittance * step_size;
            transmittance *= exp(-d * u_absorption() * step_size);
        } else {
            stride = min(stride * 1.6, 2.4);
        }

        t += step_size;
    }

    var alpha = clamp((1.0 - transmittance) * u_opacity(), 0.0, 1.0);
//#if VOID
    // Over a near-black colour, covering is subtracting: the bite lets it go to black without
    // being made thick.
    alpha = clamp(alpha * (1.0 + u_void_bite()), 0.0, 1.0);
//#endif

    let color = acc * u_opacity() * u_global_glow() * mix(0.65, 1.0, u_shader_intensity());
    if (alpha < 0.002 && max(color.r, max(color.g, color.b)) < 0.002) {
        discard;
        return vec4<f32>(0.0);
    }

    // Premultiplied: laid over the scene, or added to it (`additive`).
    let shown = fx.globals.z;
    return vec4<f32>(glow(color) * mix(1.0, alpha, u_additive()) * shown, alpha * (1.0 - u_additive()) * shown);
}
