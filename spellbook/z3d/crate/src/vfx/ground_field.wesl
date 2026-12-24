// A ground mark that works in metres from its anchor (after threejs-vfx's GroundField.js): one
// quad on the floor whose shader draws one of ten substances, picked when the shape is made.
// Every mode shares a ragged growth front (wandering in the plane, never on a bearing), a fake
// normal off a height field in metres, and one lighting model.
//
// Lines starting `//#if NAME`, `//#else` and `//#endif` pick the mode's code: the ground field's
// own code (vfx/ground_field.rs, .ts) keeps the blocks whose name it asked for before the file is
// compiled. Names: PLATE RUNE POCK RUT WET PUSTULE FUNNEL SCOUR LATTICE POOL.
//
// Per vertex: the unit quad's position (x across, z downrange).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::{scene_view_z, view_z};
import z3d_pack_spellbook::shaders::noise::{hash11, hash21, snoise, snoise01, fbm3};
import z3d_pack_spellbook::shaders::common::{glow, light_dir, aastep, glsl_mod};

const GF_PI: f32 = 3.141592653589793;
const GF_TAU: f32 = 6.283185307179586;
// How many events POCK and RUT carry (the ground field writes its own count here).
const GF_MARKS: i32 = 12;
const GF_RINGS: i32 = 4;
const GF_GLYPHS: i32 = 24;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Metres from the anchor in the quad's frame: x across, y downrange.
    @location(0) p: vec2<f32>,
    // Towards the sun, and towards the camera, in the quad's frame.
    @location(1) light: vec3<f32>,
    @location(2) eye: vec3<f32>,
    @location(3) view_depth: f32,
    // The disruption field at this corner (scene hooks).
    @location(4) disrupt: f32,
}

// GLSL's smoothstep, edges either way round.
fn gf_ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn gf_disrupt_hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// The disruption field's strength at a point of the world, 0..1. A radius of 0 is off.
fn gf_disrupt_at(pos: vec3<f32>) -> f32 {
    let r = u_disrupt_region().w;
    if (r <= 0.0) {
        return 0.0;
    }
    let d = distance(pos, u_disrupt_region().xyz);
    let edge = clamp(u_disrupt_power().w, 0.001, 1.0);
    return 1.0 - gf_ss(r * (1.0 - edge), r, d);
}

@vertex
fn vertex(v: Vertex) -> Out {
    // The quad carries the cast's yaw: local +z is downrange.
    let c = cos(u_yaw());
    let s = sin(u_yaw());
    let ax = vec3<f32>(c, 0.0, -s);
    let ay = vec3<f32>(0.0, 1.0, 0.0);
    let az = vec3<f32>(s, 0.0, c);
    let local = vec2<f32>(v.position.x, v.position.z) * u_quad_size();
    let place = u_anchor() + ax * local.x + az * local.y;
    let world = place + vec3<f32>(0.0, floor_height(), 0.0);

    var o: Out;
    o.p = local;
    let l = light_dir();
    o.light = normalize(vec3<f32>(dot(l, ax), dot(l, ay), dot(l, az)));
    let to_camera = view.world_position - world;
    o.eye = normalize(vec3<f32>(dot(to_camera, ax), dot(to_camera, ay), dot(to_camera, az)));
    o.disrupt = gf_disrupt_at(world);
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

// Voronoi that also says how far it is to the cell's wall (half the gap between the two nearest
// sites).
struct GfCells {
    d1: f32,
    wall: f32,
    site: vec2<f32>,
    id: f32,
}

fn gf_cells(p: vec2<f32>, jitter: f32) -> GfCells {
    let n = floor(p);
    let f = fract(p);
    var d1 = 8.0;
    var d2 = 8.0;
    var site = n;
    var id = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let g = vec2<f32>(f32(i), f32(j));
            let o = mix(vec2<f32>(0.5), hash21(dot(n + g, vec2<f32>(7.13, 113.17))), jitter);
            let r = g + o - f;
            let d = dot(r, r);
            if (d < d1) {
                d2 = d1;
                d1 = d;
                site = n + g + o;
                id = hash11(dot(n + g, vec2<f32>(31.7, 57.1)));
            } else if (d < d2) {
                d2 = d;
            }
        }
    }
    d1 = sqrt(d1);
    return GfCells(d1, (sqrt(d2) - d1) * 0.5, site, id);
}

// A hex lattice: xy the offset from the nearest cell's centre, zw that centre, in cell units.
fn gf_hex(p: vec2<f32>) -> vec4<f32> {
    let s = vec2<f32>(1.7320508, 3.0);
    let h = vec2<f32>(0.8660254, 1.5);
    let ca = (floor(p / s) + 0.5) * s;
    let cb = (floor((p - h) / s) + 0.5) * s + h;
    let a = p - ca;
    let b = p - cb;
    if (dot(a, a) < dot(b, b)) {
        return vec4<f32>(a, ca);
    }
    return vec4<f32>(b, cb);
}

// 0 at a hex's centre, 0.8660254 on its six flats.
fn gf_hex_radius(q: vec2<f32>) -> f32 {
    let p = abs(q);
    return max(p.x, dot(p, vec2<f32>(0.5, 0.8660254)));
}

// The growth front, folded into the distance: the wander is sampled in the plane and warped, and
// scales with the radius.
fn gf_reach(q: vec2<f32>, d: f32) -> f32 {
    let w = vec2<f32>(
        fbm3(vec3<f32>(q * u_ragged_scale() * 0.5, u_seed())),
        fbm3(vec3<f32>(q * u_ragged_scale() * 0.5, u_seed() + 5.7))
    ) * u_warp();
    let lobes = fbm3(vec3<f32>((q + w) * u_ragged_scale(), u_seed() + 13.0));
    return d - lobes * u_ragged() * u_radius();
}

//#if PLATE
// Sheet ice: interlocking plates whose downwind edges lift and curl. Metres of relief.
fn gf_height(q: vec2<f32>) -> f32 {
    let cells = gf_cells(q / max(u_cell(), 0.02), u_cell_jitter());
    let wall_m = cells.wall * u_cell();
    let along = dot(q - cells.site * u_cell(), u_wind());

    let body = u_thickness() * gf_ss(0.0, max(u_seam(), 0.001), wall_m);
    let downwind = gf_ss(-u_cell() * 0.15, u_cell() * 0.75, along);
    let lipness = 1.0 - gf_ss(0.0, max(u_cell() * 0.45, 0.01), wall_m);
    let curl = u_lift() * downwind * lipness * lipness * (0.55 + 0.9 * cells.id);

    let grain = snoise(vec3<f32>(q * 6.0, u_seed())) * u_detail() * u_thickness() * 0.6;
    return body + curl * gf_ss(0.0, max(u_seam() * 0.4, 0.001), wall_m) + grain;
}
//#endif

//#if RUNE
// The nearest stroke so far: metres to it, and the unit direction away from it.
struct GfStroke {
    sd: f32,
    grad: vec2<f32>,
}

// Bit i of a glyph's stroke set (codes stay under 2^24, exact in a float).
fn gf_bit(code: f32, i: f32) -> f32 {
    return glsl_mod(floor(code / exp2(i)), 2.0);
}

// One stroke of the nib: swelling towards its middle and tapering into its ends.
fn gf_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, w: f32, best: GfStroke) -> GfStroke {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-7), 0.0, 1.0);
    let r = pa - ba * h;
    let len = length(r);
    let d = len - w * (0.62 + 0.38 * sqrt(max(sin(h * GF_PI), 0.0)));
    if (d < best.sd) {
        var grad = vec2<f32>(0.0, 1.0);
        if (len > 1e-5) {
            grad = r / len;
        }
        return GfStroke(d, grad);
    }
    return best;
}

// The same on an arc (bowls and counters). `span` is already scaled by the ink.
fn gf_arc(p: vec2<f32>, c: vec2<f32>, r: f32, a0: f32, span: f32, w: f32, best: GfStroke) -> GfStroke {
    let q = p - c;
    let a = atan2(q.y, q.x);
    let rel = glsl_mod(a - a0 + GF_TAU * 2.0, GF_TAU);
    let len = length(q);

    var d: f32;
    var dir: vec2<f32>;
    if (rel <= span) {
        dir = vec2<f32>(1.0, 0.0);
        if (len > 1e-5) {
            dir = q / len;
        }
        let side = len - r;
        d = abs(side) - w;
        dir *= sign(side + 1e-6);
    } else {
        // Outside the wedge the nearest point is an end, capped round as a segment's is.
        let e0 = c + vec2<f32>(cos(a0), sin(a0)) * r;
        let e1 = c + vec2<f32>(cos(a0 + span), sin(a0 + span)) * r;
        let r0 = p - e0;
        let r1 = p - e1;
        var rn = r1;
        if (dot(r0, r0) < dot(r1, r1)) {
            rn = r0;
        }
        let ln = length(rn);
        d = ln - w;
        dir = vec2<f32>(0.0, 1.0);
        if (ln > 1e-5) {
            dir = rn / ln;
        }
    }

    if (d < best.sd) {
        return GfStroke(d, dir);
    }
    return best;
}

// One glyph in its own em box, inked as far as `draw`. The alphabet is 24 marks, each a set of
// the 24 skeleton strokes below (uprights, bars, stem, diagonals, bowls, counters, barbs, arms),
// drawn in that order; the nib spends the same time on each stroke a glyph has.
fn gf_glyph(g: vec2<f32>, index: f32, draw: f32, w: f32) -> GfStroke {
    var code = 0.0;
    code += 51.0 * step(abs(index - 0.0), 0.5);
    code += 32771.0 * step(abs(index - 1.0), 0.5);
    code += 6544.0 * step(abs(index - 2.0), 0.5);
    code += 131104.0 * step(abs(index - 3.0), 0.5);
    code += 155648.0 * step(abs(index - 4.0), 0.5);
    code += 4640.0 * step(abs(index - 5.0), 0.5);
    code += 31.0 * step(abs(index - 6.0), 0.5);
    code += 138752.0 * step(abs(index - 7.0), 0.5);
    code += 65728.0 * step(abs(index - 8.0), 0.5);
    code += 4624.0 * step(abs(index - 9.0), 0.5);
    code += 98336.0 * step(abs(index - 10.0), 0.5);
    code += 65548.0 * step(abs(index - 11.0), 0.5);
    code += 83.0 * step(abs(index - 12.0), 0.5);
    code += 8512.0 * step(abs(index - 13.0), 0.5);
    code += 1920.0 * step(abs(index - 14.0), 0.5);
    code += 6192.0 * step(abs(index - 15.0), 0.5);
    code += 5242883.0 * step(abs(index - 16.0), 0.5);
    code += 2621824.0 * step(abs(index - 17.0), 0.5);
    code += 262172.0 * step(abs(index - 18.0), 0.5);
    code += 12582944.0 * step(abs(index - 19.0), 0.5);
    code += 24832.0 * step(abs(index - 20.0), 0.5);
    code += 8392707.0 * step(abs(index - 21.0), 0.5);
    code += 464.0 * step(abs(index - 22.0), 0.5);
    code += 1114176.0 * step(abs(index - 23.0), 0.5);

    var count = 0.0;
    count += gf_bit(code, 0.0);
    count += gf_bit(code, 1.0);
    count += gf_bit(code, 2.0);
    count += gf_bit(code, 3.0);
    count += gf_bit(code, 4.0);
    count += gf_bit(code, 5.0);
    count += gf_bit(code, 6.0);
    count += gf_bit(code, 7.0);
    count += gf_bit(code, 8.0);
    count += gf_bit(code, 9.0);
    count += gf_bit(code, 10.0);
    count += gf_bit(code, 11.0);
    count += gf_bit(code, 12.0);
    count += gf_bit(code, 13.0);
    count += gf_bit(code, 14.0);
    count += gf_bit(code, 15.0);
    count += gf_bit(code, 16.0);
    count += gf_bit(code, 17.0);
    count += gf_bit(code, 18.0);
    count += gf_bit(code, 19.0);
    count += gf_bit(code, 20.0);
    count += gf_bit(code, 21.0);
    count += gf_bit(code, 22.0);
    count += gf_bit(code, 23.0);
    count = max(count, 1.0);

    var st = GfStroke(1e4, vec2<f32>(0.0, 1.0));
    var order = 0.0;
    var part = 0.0;

    if (gf_bit(code, 0.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(-0.34, 0.0), mix(vec2<f32>(-0.34, 0.0), vec2<f32>(-0.34, 0.55), part), w, st);
        }
    }
    if (gf_bit(code, 1.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(-0.34, -0.55), mix(vec2<f32>(-0.34, -0.55), vec2<f32>(-0.34, 0.0), part), w, st);
        }
    }
    if (gf_bit(code, 2.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(0.34, 0.0), mix(vec2<f32>(0.34, 0.0), vec2<f32>(0.34, 0.55), part), w, st);
        }
    }
    if (gf_bit(code, 3.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(0.34, -0.55), mix(vec2<f32>(0.34, -0.55), vec2<f32>(0.34, 0.0), part), w, st);
        }
    }
    if (gf_bit(code, 4.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(-0.34, 0.55), mix(vec2<f32>(-0.34, 0.55), vec2<f32>(0.34, 0.55), part), w, st);
        }
    }
    if (gf_bit(code, 5.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(-0.34, 0.0), mix(vec2<f32>(-0.34, 0.0), vec2<f32>(0.34, 0.0), part), w, st);
        }
    }
    if (gf_bit(code, 6.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(-0.34, -0.55), mix(vec2<f32>(-0.34, -0.55), vec2<f32>(0.34, -0.55), part), w, st);
        }
    }
    if (gf_bit(code, 7.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(0.0, 0.0), mix(vec2<f32>(0.0, 0.0), vec2<f32>(0.0, 0.55), part), w, st);
        }
    }
    if (gf_bit(code, 8.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(0.0, -0.55), mix(vec2<f32>(0.0, -0.55), vec2<f32>(0.0, 0.0), part), w, st);
        }
    }
    if (gf_bit(code, 9.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(-0.34, 0.55), mix(vec2<f32>(-0.34, 0.55), vec2<f32>(0.0, 0.0), part), w, st);
        }
    }
    if (gf_bit(code, 10.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(0.34, 0.55), mix(vec2<f32>(0.34, 0.55), vec2<f32>(0.0, 0.0), part), w, st);
        }
    }
    if (gf_bit(code, 11.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(0.0, 0.0), mix(vec2<f32>(0.0, 0.0), vec2<f32>(-0.34, -0.55), part), w, st);
        }
    }
    if (gf_bit(code, 12.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(0.0, 0.0), mix(vec2<f32>(0.0, 0.0), vec2<f32>(0.34, -0.55), part), w, st);
        }
    }
    if (gf_bit(code, 13.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_arc(g, vec2<f32>(0.0, 0.24), 0.3, 0.0, 3.141592653589793 * part, w, st);
        }
    }
    if (gf_bit(code, 14.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_arc(g, vec2<f32>(0.0, -0.24), 0.3, 3.141592653589793, 3.141592653589793 * part, w, st);
        }
    }
    if (gf_bit(code, 15.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_arc(g, vec2<f32>(0.0, 0.0), 0.36, -1.5707963267948966, 3.141592653589793 * part, w, st);
        }
    }
    if (gf_bit(code, 16.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_arc(g, vec2<f32>(0.0, 0.0), 0.36, 1.5707963267948966, 3.141592653589793 * part, w, st);
        }
    }
    if (gf_bit(code, 17.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_arc(g, vec2<f32>(0.0, 0.0), 0.15, 0.0, 6.283185307179586 * part, w, st);
        }
    }
    if (gf_bit(code, 18.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(-0.34, 0.55), mix(vec2<f32>(-0.34, 0.55), vec2<f32>(-0.1, 0.28), part), w, st);
        }
    }
    if (gf_bit(code, 19.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(0.34, -0.55), mix(vec2<f32>(0.34, -0.55), vec2<f32>(0.1, -0.28), part), w, st);
        }
    }
    if (gf_bit(code, 20.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(0.0, 0.0), mix(vec2<f32>(0.0, 0.0), vec2<f32>(0.34, 0.0), part), w, st);
        }
    }
    if (gf_bit(code, 21.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_seg(g, vec2<f32>(-0.34, 0.55), mix(vec2<f32>(-0.34, 0.55), vec2<f32>(0.0, 0.55), part), w, st);
        }
    }
    if (gf_bit(code, 22.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_arc(g, vec2<f32>(0.0, 0.3), 0.12, 0.0, 6.283185307179586 * part, w, st);
        }
    }
    if (gf_bit(code, 23.0) > 0.5) {
        part = clamp(draw * count - order, 0.0, 1.0);
        order += 1.0;
        if (part > 0.002) {
            st = gf_arc(g, vec2<f32>(0.0, -0.3), 0.12, 0.0, 6.283185307179586 * part, w, st);
        }
    }
    return st;
}
//#endif

//#if POCK
// Craters, accumulated: depth combines with min and rims add, so two hits on one spot dig one
// hole and pile two lips.
fn gf_height(q: vec2<f32>) -> f32 {
    var h = 0.0;
    var rims = 0.0;
    for (var i = 0; i < GF_MARKS; i++) {
        let on = step(f32(i), u_mark_count() - 1.0);
        let m = u_marks(u32(i));

        let c = m.xy * u_radius();
        let age = max(time() - m.z, 0.0);
        let dig = 1.0 - exp(-age * max(u_speed(), 0.1));
        let weather = 1.0 - gf_ss(u_mark_life() * 0.4, u_mark_life(), age);

        let rad = max(u_mark_radius() * (0.35 + 0.65 * m.w) * dig, 0.02);
        let r = length(q - c) / rad;

        let bowl = -u_depth() * m.w * max(0.0, 1.0 - r * r) * weather;
        let lip = (r - 1.0) / max(u_thickness() / rad, 1e-3);
        let rim = u_lift() * m.w * exp(-lip * lip) * weather;

        h = mix(h, min(h, bowl), on);
        rims += on * rim;
    }
    let grain = snoise(vec3<f32>(q * (2.0 + u_detail() * 8.0), u_seed())) * u_detail() * u_thickness() * 0.5;
    return h + rims + grain;
}

// The craters' union, 0..1: the mask the colour rides on.
fn gf_pock_cover(q: vec2<f32>) -> f32 {
    var cover = 0.0;
    for (var i = 0; i < GF_MARKS; i++) {
        let on = step(f32(i), u_mark_count() - 1.0);
        let m = u_marks(u32(i));
        let age = max(time() - m.z, 0.0);
        let dig = 1.0 - exp(-age * max(u_speed(), 0.1));
        let rad = max(u_mark_radius() * (0.35 + 0.65 * m.w) * dig, 0.02);
        let r = length(q - m.xy * u_radius()) / rad;
        let weather = 1.0 - gf_ss(u_mark_life() * 0.5, u_mark_life(), age);
        cover = max(cover, on * gf_ss(1.25, 0.85, r) * weather);
    }
    return cover;
}

// How hot the freshest crater under this fragment still is, 0..1.
fn gf_pock_heat(q: vec2<f32>) -> f32 {
    var heat = 0.0;
    for (var i = 0; i < GF_MARKS; i++) {
        let on = step(f32(i), u_mark_count() - 1.0);
        let m = u_marks(u32(i));
        let age = max(time() - m.z, 0.0);
        let rad = max(u_mark_radius() * (0.35 + 0.65 * m.w), 0.02);
        let r = length(q - m.xy * u_radius()) / rad;
        heat = max(heat, on * gf_ss(1.0, 0.2, r) * exp(-age * max(u_speed(), 0.1) * 0.6));
    }
    return heat;
}
//#endif

//#if RUT
// Where the track is, to the side, `s` of the way down it: noise sampled along it in metres.
fn gf_track(s: f32) -> f32 {
    return fbm3(vec3<f32>(17.0, s * u_length() * max(u_ragged_scale(), 0.01) * 0.35, u_seed())) * u_swirl();
}

// The contact force at `s`, from the samples posted (1 with none).
fn gf_force(s: f32) -> f32 {
    var acc = 0.0;
    var wsum = 0.0;
    for (var i = 0; i < GF_MARKS; i++) {
        let on = step(f32(i), u_mark_count() - 1.0);
        let m = u_marks(u32(i));
        let dz = (s - m.y) * u_length() / max(u_seam(), 0.05);
        let k = on * exp(-dz * dz);
        acc += k * m.w;
        wsum += k;
    }
    if (wsum > 1e-4) {
        return acc / wsum;
    }
    return 1.0;
}

// A gouge, two spoil ridges and the body's own chatter. Metres of relief.
fn gf_height(q: vec2<f32>) -> f32 {
    let s = clamp((q.y + u_length() * 0.5) / max(u_length(), 0.01), 0.0, 1.0);
    let off = abs(q.x - gf_track(s));
    let force = gf_force(s);

    let floor_profile = gf_ss(u_width(), u_width() * mix(0.9, 0.1, u_sharp()), off);
    var gouge = -u_depth() * force * floor_profile;

    let chatter = 0.5 + 0.5 * sin(s * u_length() / max(u_cell(), 0.05) * GF_TAU);
    gouge *= 1.0 - u_detail() * 0.35 * chatter;

    let sp = (off - u_width()) / max(u_thickness(), 0.02);
    let spoil = u_lift() * force * exp(-sp * sp) * (0.7 + 0.6 * snoise01(vec3<f32>(q * 3.0, u_seed())));

    let behind = gf_ss(u_progress() + 0.01, u_progress() - 0.01, s);
    return (gouge + spoil) * behind;
}
//#endif

//#if WET
// Soaked stone: almost flat, the relief only bends the sheen.
fn gf_height(q: vec2<f32>) -> f32 {
    let pool = fbm3(vec3<f32>(q * max(u_cell(), 0.05), u_seed())) * 0.5 + 0.5;
    let ripple = snoise(vec3<f32>((q - u_wind() * u_flow() * time()) * 9.0, time() * u_speed() * 0.2));
    return -u_depth() * pool + u_lift() * ripple * u_detail();
}
//#endif

//#if PUSTULE
// Where a blister is in its own cycle: 0 flat, about 0.8 taut, then it goes.
fn gf_phase(id: f32) -> f32 {
    return fract(time() * u_speed() * (0.55 + 0.9 * id) + id * 7.13 + u_seed());
}

// A dome that inflates on its cell's own clock, and the crater that replaces it.
fn gf_height(q: vec2<f32>) -> f32 {
    let cells = gf_cells(q / max(u_cell(), 0.02), u_cell_jitter());
    let f1 = cells.d1;

    let phase = gf_phase(cells.id);
    let inflate = gf_ss(0.0, 0.72, phase);
    let burst = gf_ss(0.76, 0.84, phase);

    let profile = max(0.0, 1.0 - f1 * f1 / 0.36);
    let dome = u_lift() * (0.35 + 0.75 * cells.id) * inflate * (1.0 - burst) * sqrt(profile);
    let crater = u_depth() * burst * (1.0 - gf_ss(0.0, 0.5, f1)) * (1.0 - gf_ss(0.9, 1.0, phase));

    let skin = snoise(vec3<f32>(q * 5.0, u_seed())) * u_detail() * u_lift() * 0.25;
    return dome - crater + skin * gf_ss(0.0, max(u_seam(), 0.001), cells.wall * u_cell());
}
//#endif

//#if FUNNEL
// An inverted cone with its lip calved into blocks: read as depth off the normal.
fn gf_height(q: vec2<f32>) -> f32 {
    let d = length(q);
    let t = clamp(d / max(u_radius(), 0.05), 0.0, 1.0);

    let wall = pow(1.0 - t, mix(0.7, 3.5, u_sharp()));
    var h = -u_depth() * wall;

    let cells = gf_cells(q / max(u_cell(), 0.02), u_cell_jitter());
    let lip_band = gf_ss(u_radius() * 1.15, u_radius() * 0.82, d) * gf_ss(u_radius() * 0.55, u_radius() * 0.9, d);
    h -= u_thickness() * lip_band * cells.id * gf_ss(0.0, max(u_seam(), 0.001), cells.wall * u_cell());

    let outside = gf_ss(u_radius(), u_radius() * 1.25, d) * (1.0 - gf_ss(u_radius() * 1.3, u_radius() * 1.7, d));
    h += u_lift() * outside * (0.5 + 0.9 * cells.id);
    h += snoise(vec3<f32>(q * 3.5, u_seed())) * u_detail() * u_depth() * 0.06 * (1.0 - t);
    return h;
}
//#endif

//#if SCOUR
// Log-spiral grooves under a vortex (the one mode whose marks are rotational), still warped in
// the plane. The arm count is a whole number.
fn gf_height(q: vec2<f32>) -> f32 {
    let d = max(length(q), 1e-3);
    let w = vec2<f32>(fbm3(vec3<f32>(q * 0.6, u_seed())), fbm3(vec3<f32>(q * 0.6, u_seed() + 3.3))) * u_warp();
    let qw = q + w;

    let a = atan2(qw.y, qw.x);
    // Folded before the cosine, so the angle stays small however long the clock has run.
    var phase = a / GF_TAU * max(u_arms(), 1.0)
        + log(max(length(qw), 1e-3) / max(u_radius(), 0.05)) * u_swirl()
        + time() * u_speed();
    phase = fract(phase);

    var groove = 0.5 + 0.5 * cos(phase * GF_TAU);
    groove = pow(max(groove, 0.0), mix(1.0, 9.0, u_sharp()));

    let bite = gf_ss(u_radius(), u_radius() * 0.1, d);
    var h = -u_depth() * groove * bite;

    h += u_lift() * (1.0 - groove) * bite * 0.6;
    h += snoise(vec3<f32>(q * 7.0, u_seed())) * u_detail() * u_depth() * 0.08;
    return h;
}
//#endif

//#if LATTICE
// From the anchor to a cell's centre, jittered per cell.
fn gf_cell_front(centre: vec2<f32>, id: f32) -> f32 {
    return length(centre) + (id - 0.5) * u_cell_jitter() * u_cell() * 2.0;
}

// Traces standing proud of the floor, with a node at each corner.
fn gf_height(q: vec2<f32>) -> f32 {
    let hx = gf_hex(q / max(u_cell(), 0.05));
    let edge = 0.8660254 - gf_hex_radius(hx.xy);
    let trace = gf_ss(u_thickness() / max(u_cell(), 0.05), 0.0, edge);
    let node = gf_ss(u_seam() / max(u_cell(), 0.05), 0.0, abs(length(hx.xy) - 1.0));
    return u_lift() * (trace * 0.7 + node * 0.9) - u_depth() * (1.0 - trace) * 0.15;
}
//#endif

//#if POOL
// A flat surface with a raised rim (the meniscus), and two crossed layers of slow flow.
fn gf_height(q: vec2<f32>) -> f32 {
    let d = length(q);
    let drift = u_wind() * u_flow() * time();

    let w1 = snoise(vec3<f32>((q - drift) * max(u_cell(), 0.05), time() * u_speed() * 0.2));
    let w2 = snoise(vec3<f32>((q - drift * 0.6) * max(u_cell(), 0.05) * 2.3 + 11.0, time() * u_speed() * 0.31));
    let surface = (w1 * 0.65 + w2 * 0.35) * u_lift() * u_detail();

    var men = 0.0;
    if (u_thickness() > 1e-4) {
        men = gf_ss(u_radius() - u_thickness(), u_radius() - u_thickness() * 0.15, d) * (1.0 - gf_ss(u_radius(), u_radius() + u_edge(), d));
    }
    return -u_depth() * gf_ss(u_radius(), 0.0, d) + surface + u_lift() * men * 2.0;
}
//#endif

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let p = in.p;
    let d = length(p);

    // Metres per pixel along the radius, and in the plane (a stroke runs any way it likes). Both
    // are taken before the first discard.
    let px = fwidth(d) + 1e-4;
    let pd = fwidth(p);
    let pxp = max(max(pd.x, pd.y), 1e-5);

    // The growth front.
    let reach = gf_reach(p, d);
    let front = u_grow() * (u_radius() + u_edge()) * (1.0 - u_recede());
    var cover = gf_ss(front, front - max(u_edge(), 1e-3), reach);
    var lip = gf_ss(max(u_edge(), 1e-3), 0.0, abs(reach - front)) * step(0.002, u_grow());

//#if RUT
    // The rut's front runs down the track, not out from a centre.
    let s_raw = (p.y + u_length() * 0.5) / max(u_length(), 0.01);
    let s01 = clamp(s_raw, 0.0, 1.0);
    let lateral = abs(p.x - gf_track(s01));
    // The quad is longer than the track, so the unclamped parameter caps both ends.
    let cap = u_edge() / max(u_length(), 0.01);
    let ends = gf_ss(-cap, 0.0, s_raw) * gf_ss(1.0 + cap, 1.0, s_raw);
    cover = ends
        * gf_ss(u_progress() + 0.006, u_progress() - 0.006, s01)
        * gf_ss(u_width() + u_thickness() * 2.5, u_width() + u_thickness() * 0.5, lateral);
    lip = gf_ss(0.05, 0.0, abs(s01 - u_progress())) * step(0.002, u_progress());
//#endif

    if (cover < 0.002 && lip < 0.002) {
        discard;
    }

    // Relief, and the fake normal that makes it a substance.
    var h = 0.0;
    var nrm = vec3<f32>(0.0, 1.0, 0.0);

//#if RUNE
    // The seal: rings of glyphs, an armature, a tick collar, a sigil.
    var sd = 1e4;
    var grad = vec2<f32>(0.0, 1.0);
    // The compass circles.
    var rule = 0.0;
    // 0 innermost, 1 outermost.
    var ring_t = 1.0;
    // How far through its own inking the nearest stroke is.
    var inked = 0.0;

    let rings = clamp(u_rings(), 1.0, f32(GF_RINGS));
    let band = max(u_radius() * (1.0 - u_ring_inner()), 0.001);

    // The inscription has three movements on one clock (inscribe): the rings of glyphs, then the
    // armature and its collar of ticks, then the central sigil.
    let arm_start = clamp(u_arm_start(), 0.02, 1.0);
    let sig_start = clamp(u_sigil_start(), arm_start, 1.0);
    let arm_span = sig_start - arm_start;
    let sig_span = 1.0 - sig_start;
    let ink_run = clamp(u_inscribe() / arm_start, 0.0, 1.0);
    var arm_run = 0.0;
    if (arm_span > 1e-3) {
        arm_run = clamp((u_inscribe() - arm_start) / arm_span, 0.0, 1.0);
    }
    var sig_run = 0.0;
    if (sig_span > 1e-3) {
        sig_run = clamp((u_inscribe() - sig_start) / sig_span, 0.0, 1.0);
    }

    for (var r = 0; r < GF_RINGS; r++) {
        if (f32(r) >= rings) {
            continue;
        }
        let rt = (f32(r) + 0.5) / rings;
        let rr = u_radius() * u_ring_inner() + band * rt;
        // Most fragments are nowhere near a given ring.
        if (abs(d - rr) > u_glyph_size() * 0.9 + u_rule() * 4.0) {
            continue;
        }

        // Rings counter-rotate, and outer ones turn slower.
        var turn = -1.0;
        if (glsl_mod(f32(r), 2.0) < 0.5) {
            turn = 1.0;
        }
        let spin = time() * u_spin() * turn / (1.0 + f32(r) * u_spin_falloff());
        let a = atan2(p.y, p.x) - spin;

        // Slots per ring from the circumference: a glyph is the same size on every ring.
        let n = max(floor(GF_TAU * rr / max(u_glyph_size() * u_glyph_gap(), 0.02)), 3.0);
        let slot = floor(a / GF_TAU * n + 0.5);
        let centre = slot / n * GF_TAU;
        var off = a - centre;
        off -= GF_TAU * floor(off / GF_TAU + 0.5);

        // The glyph's own frame: x along the ring, y outward, in em units.
        let g = vec2<f32>(off * rr, d - rr) / max(u_glyph_size(), 0.02);
        var index = floor(hash11(slot * 3.71 + f32(r) * 17.31 + u_seed() * 41.0) * f32(GF_GLYPHS));
        index = clamp(index, 0.0, f32(GF_GLYPHS) - 1.0);

        // Glyphs ink one after another round the ring, rings from the inside out.
        let k = glsl_mod(slot, n);
        let start = (f32(r) + k / n) / rings;
        let width = 1.0 / (rings * n);
        let draw = clamp((ink_run - start) / width, 0.0, 1.0);

        let st = gf_glyph(g, index, draw, u_glyph_stroke() / max(u_glyph_size(), 0.02));
        let dsd = st.sd * u_glyph_size();
        if (dsd < sd) {
            sd = dsd;
            var rdir = vec2<f32>(1.0, 0.0);
            if (d > 1e-4) {
                rdir = p / d;
            }
            // From the glyph's frame (tangent, radial) back into the plane.
            grad = vec2<f32>(-rdir.y, rdir.x) * st.grad.x + rdir * st.grad.y;
            inked = draw;
            ring_t = rt;
        }

        // The band's two circles, swept round as its glyphs are inked.
        let progress = clamp((ink_run - f32(r) / rings) * rings, 0.0, 1.0);
        let bearing = fract(a / GF_TAU + 0.5);
        let sweep = gf_ss(progress + 0.015, progress - 0.015, bearing);
        let r0 = rr - u_glyph_size() * 0.62;
        let r1 = rr + u_glyph_size() * 0.62;
        let circles = (1.0 - gf_ss(u_rule(), u_rule() + px, abs(d - r0)))
            + (1.0 - gf_ss(u_rule(), u_rule() + px, abs(d - r1)));
        rule = max(rule, min(circles, 1.0) * sweep);
    }

    // The armature: chords struck across the seal, one after another round it.
    var arm = GfStroke(1e4, vec2<f32>(0.0, 1.0));
    let arm_r = u_radius() * clamp(u_arm_radius(), 0.02, 1.0);
    let arm_phase = u_arm_phase() + time() * u_arm_spin();
    if (arm_run > 0.001 && d < arm_r + u_arm_stroke() * 6.0) {
        let sides = max(floor(u_arm_sides() + 0.5), 3.0);
        let sector = GF_TAU / sides;
        let apo = arm_r * clamp(u_arm_tangent(), 0.0, 0.985);
        let half_chord = sqrt(max(arm_r * arm_r - apo * apo, 1e-4));
        let aa = atan2(p.y, p.x) - arm_phase;
        let base = floor(aa / sector + 0.5);
        // The chords that can pass under this fragment are the few whose normals point near it.
        for (var j = -3; j <= 3; j++) {
            let idx = base + f32(j);
            let th = arm_phase + idx * sector;
            let nl = vec2<f32>(cos(th), sin(th));
            let tl = vec2<f32>(-nl.y, nl.x);
            let ea = nl * apo - tl * half_chord;
            let eb = nl * apo + tl * half_chord;
            let slot_a = glsl_mod(idx, sides);
            let part_a = clamp(arm_run * sides - slot_a, 0.0, 1.0);
            if (part_a > 0.002) {
                arm = gf_seg(p, ea, mix(ea, eb, part_a), u_arm_stroke(), arm);
            }
        }
    }

    // The collar of ticks, every so many a long one.
    let tick_r = u_radius() * clamp(u_tick_radius(), 0.02, 1.2);
    let tick_out = u_tick_length() + u_tick_major_len() + u_tick_stroke() * 3.0;
    if (arm_run > 0.001 && d > tick_r - u_tick_stroke() * 3.0 && d < tick_r + tick_out) {
        let ticks = max(floor(u_tick_count() + 0.5), 4.0);
        let ts = GF_TAU / ticks;
        let ta = atan2(p.y, p.x) - arm_phase;
        let ti = floor(ta / ts + 0.5);
        let th = arm_phase + ti * ts;
        let rdir = vec2<f32>(cos(th), sin(th));
        let every = max(floor(u_tick_major() + 0.5), 1.0);
        let major = 1.0 - step(0.5, glsl_mod(ti, every));
        let len = u_tick_length() + u_tick_major_len() * major;
        let part_t = clamp(arm_run * ticks - glsl_mod(ti, ticks), 0.0, 1.0);
        if (part_t > 0.002) {
            arm = gf_seg(p, rdir * tick_r, rdir * (tick_r + len * part_t), u_tick_stroke(), arm);
        }
    }

    if (arm.sd < sd) {
        sd = arm.sd;
        grad = arm.grad;
        inked = arm_run;
        ring_t = clamp(d / max(u_radius(), 0.05), 0.0, 1.0);
    }

    // The central sigil: a circle, and one glyph repeated round it, drawn last.
    var sig = GfStroke(1e4, vec2<f32>(0.0, 1.0));
    let sig_reach = u_sigil_ring() + u_sigil_radius() + u_sigil_size() * 1.4;
    if (sig_run > 0.001 && d < sig_reach) {
        sig = gf_arc(p, vec2<f32>(0.0, 0.0), u_sigil_ring(), -GF_PI * 0.5, GF_TAU * clamp(sig_run * 2.2, 0.0, 1.0), u_sigil_stroke(), sig);

        let arms = max(floor(u_sigil_arms() + 0.5), 1.0);
        let ss = GF_TAU / arms;
        let sa = atan2(p.y, p.x) - time() * u_sigil_spin();
        let mfold = sa - ss * floor(sa / ss + 0.5);
        let q = vec2<f32>(cos(mfold), sin(mfold)) * d;
        // The glyph stands on the spoke: its up is outward.
        let gg = vec2<f32>(q.y, q.x - u_sigil_radius()) / max(u_sigil_size(), 0.02);
        var s_index = floor(hash11(u_seed() * 41.0 + 7.13) * f32(GF_GLYPHS));
        s_index = clamp(s_index, 0.0, f32(GF_GLYPHS) - 1.0);
        let s_draw = clamp(sig_run * 1.7 - 0.35, 0.0, 1.0);
        let sg = gf_glyph(gg, s_index, s_draw, u_sigil_stroke() / max(u_sigil_size(), 0.02));
        let s_glyph = sg.sd * u_sigil_size();
        if (s_glyph < sig.sd) {
            // Back out of the folded frame.
            let rot = atan2(p.y, p.x) - mfold;
            let gp = vec2<f32>(sg.grad.y, sg.grad.x);
            sig = GfStroke(s_glyph, vec2<f32>(gp.x * cos(rot) - gp.y * sin(rot), gp.x * sin(rot) + gp.y * cos(rot)));
        }
    }

    if (sig.sd < sd) {
        sd = sig.sd;
        grad = sig.grad;
        inked = sig_run;
        ring_t = 0.0;
    }

    // A groove cut on the stroke's own distance: its walls face away from its centre line.
    let cut = gf_ss(0.0, -max(u_thickness(), 0.002), sd);
    h = -u_depth() * cut;
    let slope = u_depth() / max(u_thickness(), 0.002) * (1.0 - abs(2.0 * cut - 1.0));
    nrm = normalize(vec3<f32>(-grad.x * slope * u_relief(), 1.0, -grad.y * slope * u_relief()));
//#endif
//#if !RUNE
    let e = max(u_normal_step(), 0.005);
    h = gf_height(p);
    let hdx = gf_height(p + vec2<f32>(e, 0.0));
    let hdy = gf_height(p + vec2<f32>(0.0, e));
    nrm = normalize(vec3<f32>((h - hdx) / e * u_relief(), 1.0, (h - hdy) / e * u_relief()));
//#endif

    // One lighting model for every mode.
    let l = normalize(in.light);
    let v = normalize(in.eye);
    let lambert = dot(nrm, l);
    let diffuse = mix(max(lambert, 0.0), lambert * 0.5 + 0.5, u_wrap());
    let shading = u_ambient() + (1.0 - u_ambient()) * diffuse;
    let spec = pow(max(dot(nrm, normalize(l + v)), 0.0), max(u_gloss(), 1.0)) * u_specular();
    let fresnel = pow(1.0 - clamp(dot(nrm, v), 0.0, 1.0), 4.0);
    // Interior detail slides against the surface as the eye moves.
    let parallax = vec2<f32>(v.x, v.z) * -h * u_parallax();

    var body = u_color_base();
    var emitted = vec3<f32>(0.0);
    var alpha = 0.0;

//#if PLATE
    let cells = gf_cells(p / max(u_cell(), 0.02), u_cell_jitter());
    let wall_m = cells.wall * u_cell();
    let along = dot(p - cells.site * u_cell(), u_wind());

    let plate = gf_ss(0.0, max(u_seam(), 0.001) + px, wall_m);
    let curled = gf_ss(0.0, max(u_cell() * 0.45, 0.01), wall_m);
    let lifted = (1.0 - curled) * gf_ss(-u_cell() * 0.15, u_cell() * 0.75, along);

    // Thin plates read pale, thick ones deep.
    let thick = mix(0.25, 1.0, cells.id) * plate;
    body = mix(u_color_edge(), u_color_deep(), thick * 0.85);
    body = mix(body, u_color_base(), shading * 0.7);
    body = mix(body, u_color_edge(), lifted * 0.65);

    emitted = u_color_glow() * (spec * (0.4 + lifted) + lip * 0.6);
    alpha = cover * clamp(plate * (0.55 + 0.45 * thick) + lifted * 0.5, 0.0, 1.0);
    alpha = mix(alpha, alpha * 0.25, gf_ss(0.0, 1.0, u_recede()));
//#endif
//#if RUNE
    let sdn = clamp(sd / pxp, -6.0, 6.0);
    let ink = aastep(0.0, -sdn);
    let halo = 1.0 - gf_ss(0.0, max(u_thickness(), 0.002) * 3.0, sd);

    // Ignition runs outward from the inner ring.
    let lit = gf_ss(ring_t + 0.18, ring_t - 0.18, u_ignite());
    let burning = gf_ss(0.14, 0.0, abs(ring_t - u_ignite())) * step(0.002, u_ignite());
    // The nib's wet tip while a stroke is being drawn.
    let nib = inked * (1.0 - inked) * 4.0;

    let scar = clamp(u_scorch(), 0.0, 1.0);
    let wash = cover * gf_ss(u_radius(), u_radius() * 0.2, d);

    body = mix(u_color_deep(), u_color_base(), ink * (0.45 + 0.55 * shading));
    body = mix(body, u_color_deep(), scar * 0.85 * ink);
    emitted = (u_color_glow() * (ink * (0.35 + lit * 1.6 + burning * 2.2 + nib * 1.4) + halo * lit * 0.25)
        + u_color_edge() * (rule * 1.2 + spec * ink)) * (1.0 - scar);
    alpha = clamp(ink * 0.95 + halo * 0.18 * lit * (1.0 - scar) + rule * 0.9 + wash * 0.14 * (1.0 - scar), 0.0, 1.0) * cover;
//#endif
//#if POCK
    let pit = gf_pock_cover(p + parallax);
    let heat = gf_pock_heat(p);
    let rimness = gf_ss(0.0, u_lift() + 1e-4, h);
    let depthness = gf_ss(0.0, -u_depth() * 0.6 - 1e-4, h);

    body = mix(u_color_base(), u_color_deep(), depthness);
    body = mix(body, u_color_edge(), rimness * 0.8);
    body *= shading;
    emitted = u_color_glow() * heat * (0.6 + depthness) + u_color_edge() * spec * 0.4;
    alpha = clamp(pit * (0.7 + 0.3 * rimness), 0.0, 1.0) * cover;
//#endif
//#if RUT
    let force = gf_force(s01);
    let in_rut = gf_ss(u_width(), u_width() * 0.35, lateral);
    let ridge = gf_ss(0.0, u_lift() + 1e-4, h);

    body = mix(u_color_base(), u_color_deep(), in_rut * (0.55 + 0.45 * force));
    body = mix(body, u_color_edge(), ridge * 0.7);
    body *= shading;
    emitted = u_color_glow() * lip * (0.5 + force) + u_color_edge() * spec * 0.3;
    alpha = clamp(cover * (in_rut * (0.55 + 0.45 * force) + ridge * 0.6), 0.0, 1.0);
//#endif
//#if WET
    let damp = cover;
    let sheen = spec * (0.5 + 0.5 * fresnel);

    body = mix(u_color_base(), u_color_deep(), damp * (0.7 + 0.3 * shading));
    emitted = u_color_edge() * sheen + u_color_glow() * lip * 0.4;

    // Receding, the tide line is a bright edge.
    let tide = gf_ss(0.0, max(u_edge(), 1e-3), abs(reach - front));
    body = mix(u_color_glow(), body, clamp(tide + 1.0 - step(0.002, u_recede()), 0.0, 1.0));

    alpha = clamp(damp * (0.55 + 0.45 * (1.0 - shading)) + sheen * 0.5, 0.0, 1.0);
//#endif
//#if PUSTULE
    let cells = gf_cells(p / max(u_cell(), 0.02), u_cell_jitter());
    let f1 = cells.d1;
    let phase = gf_phase(cells.id);
    let burst = gf_ss(0.76, 0.84, phase);

    // The splat ring a burst throws, from the cell's own clock.
    let since = max(phase - 0.8, 0.0) / max(u_speed(), 0.01);
    let ring_r = since * u_flow();
    let splat = gf_ss(u_seam(), 0.0, abs(f1 * u_cell() - ring_r)) * (1.0 - gf_ss(0.0, u_cell() * 0.9, ring_r));

    let taut = gf_ss(0.35, 0.95, phase) * (1.0 - burst);
    body = mix(u_color_base(), u_color_edge(), taut * gf_ss(0.5, 0.0, f1));
    body = mix(body, u_color_deep(), burst * gf_ss(0.55, 0.0, f1));
    body *= shading;

    emitted = u_color_glow() * (splat * 1.4 + spec * taut);
    alpha = clamp(cover * (gf_ss(0.95, 0.25, f1) * (0.6 + 0.4 * taut) + splat), 0.0, 1.0);
//#endif
//#if FUNNEL
    let t = clamp(d / max(u_radius(), 0.05), 0.0, 1.0);
    let grit = snoise01(vec3<f32>((p + parallax) * 4.0, u_seed()));
    let depthness = 1.0 - t;

    body = mix(u_color_base(), u_color_deep(), depthness * depthness);
    // The calved lip.
    body = mix(body, u_color_edge(), gf_ss(0.85, 1.0, t) * 0.6);
    body *= shading * (0.65 + 0.5 * grit * u_detail());
    // The throat goes to black whatever the light is doing.
    body = mix(body, u_color_deep() * 0.2, gf_ss(0.28, 0.0, t));

    emitted = u_color_glow() * gf_ss(0.2, 0.0, t) + u_color_edge() * spec * 0.5;
    alpha = clamp(cover * gf_ss(1.35, 0.95, t) * (0.75 + 0.25 * depthness), 0.0, 1.0);
//#endif
//#if SCOUR
    let groove = gf_ss(0.0, -u_depth() * 0.5 - 1e-4, h);
    let ridge = gf_ss(0.0, u_lift() * 0.6 + 1e-4, h);
    let bite = gf_ss(u_radius(), u_radius() * 0.1, d);

    body = mix(u_color_base(), u_color_deep(), groove);
    body = mix(body, u_color_edge(), ridge * 0.7);
    body *= shading;
    emitted = u_color_glow() * groove * bite * 0.5 + u_color_edge() * spec * 0.4;
    alpha = clamp(cover * bite * (0.45 + 0.55 * max(groove, ridge)), 0.0, 1.0);
//#endif
//#if LATTICE
    let hx = gf_hex(p / max(u_cell(), 0.05));
    let centre = hx.zw * max(u_cell(), 0.05);
    let id = hash11(dot(floor(centre / max(u_cell(), 0.05) + 0.5), vec2<f32>(31.7, 57.1)));

    let edge = 0.8660254 - gf_hex_radius(hx.xy);
    let trace = gf_ss((u_thickness() + px) / max(u_cell(), 0.05), u_thickness() / max(u_cell(), 0.05) * 0.4, edge);
    let node = gf_ss((u_seam() + px) / max(u_cell(), 0.05), 0.0, abs(length(hx.xy) - 1.0)) * trace;

    // A cell lights when the front reaches it, from the side facing the anchor first.
    let cell_front = gf_cell_front(centre, id);
    var lit = gf_ss(cell_front + u_cell() * 0.9, cell_front - u_cell() * 0.2, front);
    let entry = dot(normalize(hx.xy + 1e-5), normalize(centre + 1e-5));
    lit *= gf_ss(-1.0, 0.4, entry + (front - cell_front) / max(u_cell(), 0.05));

    // A pulse travelling the traces.
    let run = fract((edge * max(u_cell(), 0.05) + length(centre)) * 0.5 - time() * u_speed() + id);
    let pulse = pow(1.0 - run, 6.0);

    body = mix(u_color_deep(), u_color_base(), trace) * shading;
    emitted = u_color_glow() * (trace * lit * (0.5 + pulse * 1.5)) + u_color_edge() * node * lit * 1.6;
    alpha = clamp(cover * (trace * (0.35 + 0.65 * lit) + node * lit), 0.0, 1.0);
//#endif
//#if POOL
    let deepness = gf_ss(u_radius(), u_radius() * 0.15, d);
    let men = gf_ss(u_radius() - u_thickness(), u_radius(), d) * step(d, u_radius() + u_edge());

    body = mix(u_color_base(), u_color_deep(), deepness);
    body = mix(body, u_color_edge(), clamp(fresnel * 0.8 + men * 0.5, 0.0, 1.0));
    body *= 0.4 + 0.6 * shading;
    emitted = u_color_edge() * spec + u_color_glow() * deepness * 0.25;
    alpha = clamp(cover * (0.35 + 0.65 * deepness + men * 0.4), 0.0, 1.0);
//#endif

    var color = body + emitted * u_emissive();
    // (The fade is already in the opacity.)
    alpha *= u_opacity();

    // Fades where the mark goes behind what's standing on it.
    alpha *= gf_ss(-max(u_depth_fade(), 1e-3), 0.0, scene_view_z(in.clip) - in.view_depth);
    if (alpha < 0.004) {
        discard;
    }

    // The disruption field: drained of colour, dimmed, and broken into shards.
    if (in.disrupt > 0.0) {
        let power = u_disrupt_power();
        let drain = clamp(power.x * in.disrupt, 0.0, 1.0);
        let luma = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
        color = mix(color, vec3<f32>(luma), drain);
        color *= 1.0 - clamp(power.z * in.disrupt, 0.0, 0.95);
        let shard = gf_disrupt_hash(floor(in.clip.xy / max(u_disrupt_grain(), 1.0)));
        alpha *= step(clamp(power.y * in.disrupt, 0.0, 1.0), shard);
    }

    // Premultiplied, so one shape can be laid over the floor or added to it (`additive`).
    alpha *= fx.globals.z;
    return vec4<f32>(glow(color) * alpha, alpha * (1.0 - u_additive()));
}
