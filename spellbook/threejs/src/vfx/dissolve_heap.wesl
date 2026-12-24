// The heap of a granular dissolve (after threejs-vfx's vfx/Dissolve.js, DissolveField): a grid
// laid down the cast's line and raised to the height of a train of collapsing piles. A lobe is
// released every 1/rate seconds at the front, over-steep, and relaxes toward the angle of repose;
// with its volume held that makes it get shorter and wider. The surface is the highest lobe at
// each point (a new slide runs over old deposit, it doesn't sink into it).
//
// Per vertex: `grid` = (along the cast 0..1, across it -0.5..0.5, 0, 0).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_pack_spellbook::shaders::noise::{hash11, hash13};
import z3d_pack_spellbook::shaders::common::{glow, light_dir, view_dir};

// Lobes alive at once, at most.
const HEAP_LOBES: i32 = 24;
const HEAP_PI: f32 = 3.141592653589793;

struct Heap {
    // Metres.
    height: f32,
    // Seconds since the winning lobe was released, and the angle of its face.
    age: f32,
    slope: f32,
}

// The height of the heap at q = (metres along the cast, metres across it). A lobe is known by
// its release ordinal, not by its place in the loop, so nothing changes hands as lobes age out.
fn heap_at(q: vec2<f32>) -> Heap {
    var o: Heap;
    var best = 0.0;
    o.age = 0.0;
    o.slope = u_repose();

    let rate = max(u_rate(), 1e-3);
    let ord_now = u_now() * rate;
    for (var k = 0; k < HEAP_LOBES; k++) {
        let kf = f32(k);
        if (kf >= u_lobes()) {
            break;
        }
        // The release ordinal: this lobe's identity.
        let m = floor(ord_now) - kf;
        if (m < 0.0) {
            continue;
        }
        let birth = m / rate;
        let a = u_now() - birth;
        if (a < 0.0) {
            continue;
        }

        let d1 = hash11(m * 1.71 + u_seed());
        let d2 = hash11(m * 3.19 + u_seed() + 11.0);

        // Over-steep at release, relaxing back toward repose.
        let s = clamp(u_repose() + u_excess() * exp(-u_slump() * a), 0.06, 1.45);
        let tn = tan(s);
        let vol = max(u_volume() * (1.0 + (d1 - 0.5) * 2.0 * u_volume_jitter()), 1e-5);
        let top = pow(3.0 * vol * tn * tn / HEAP_PI, 1.0 / 3.0);

        let centre = vec2<f32>(birth * u_front_speed() + u_creep() * a, (d2 - 0.5) * 2.0 * u_scatter());
        let off = (q - centre) * vec2<f32>(1.0, 1.0 / max(u_widen(), 0.05));
        let h = max(0.0, top - tn * length(off));
        if (h > best) {
            best = h;
            o.age = a;
            o.slope = s;
        }
    }

    // The settled deposit the train leaves behind it.
    let front = u_now() * u_front_speed();
    let behind = smoothstep(0.0, max(u_bed_ramp(), 1e-3), front - q.x);
    let across = 1.0 - clamp(abs(q.y) / max(u_bed_width(), 1e-3), 0.0, 1.0);
    let bed = u_bed() * behind * pow(across, max(u_bed_curve(), 0.05));
    o.height = max(best, bed);
    return o;
}

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) grid: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) height: f32,
    @location(3) age: f32,
    // 0..1: how far above repose the face is.
    @location(4) flow: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let q = vec2<f32>(v.grid.x * u_length(), v.grid.y * 2.0 * u_half_width());
    let heap = heap_at(q);
    let h = heap.height * u_height_gain();

    // A heap has ridges, so the normal is a forward difference at the grid's own scale: a ridge
    // shades as the crease it is.
    let eps = max(u_length() / 96.0, 0.02);
    let hx = heap_at(q + vec2<f32>(eps, 0.0)).height * u_height_gain();
    let hz = heap_at(q + vec2<f32>(0.0, eps)).height * u_height_gain();
    let n = normalize(vec3<f32>(-(hx - h) / eps, 1.0, -(hz - h) / eps));

    var world = u_origin() + u_forward() * q.x + u_side() * q.y;
    world.y = floor_height() + u_floor() + h;

    var o: Out;
    o.world = world;
    o.normal = normalize(u_forward() * n.x + vec3<f32>(0.0, n.y, 0.0) + u_side() * n.z);
    o.height = h;
    o.age = heap.age;
    o.flow = clamp((heap.slope - u_repose()) / max(u_excess(), 1e-3), 0.0, 1.0);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.height <= 0.0005) {
        discard;
    }
    let n = normalize(in.normal);
    let l = light_dir();
    let v = view_dir(in.world);
    let diffuse = clamp((dot(n, l) + u_wrap()) / (1.0 + u_wrap()), 0.0, 1.0);

    // Grains on a hashed lattice, in cast space (the floor at 0).
    let at = in.world - vec3<f32>(0.0, floor_height(), 0.0);
    let grain = hash13(floor(at * max(u_grain_scale(), 1.0)));

    // The glint sits on its own, finer lattice: a different physical scale.
    let glint_cell = floor(at * max(u_glint_scale(), 1.0));
    let glint = step(0.9955, hash13(glint_cell * 1.37 + 3.0)) * step(0.55, pow(clamp(dot(n, normalize(l + v)), 0.0, 1.0), 40.0)) * u_glint();

    let fresh = 1.0 - clamp(in.age / max(u_fresh(), 1e-3), 0.0, 1.0);
    var body = mix(u_color_settled(), u_color_fresh(), fresh);
    // The slip face is the part still above repose: the moving surface.
    body = mix(body, u_color_face(), in.flow);
    body = mix(u_color_deep(), body, diffuse);
    body *= 1.0 + (grain - 0.5) * 2.0 * u_grain();
    body += vec3<f32>(glint);
    body *= u_ambient() + (1.0 - u_ambient()) * u_shader_intensity();

    // The toe: a heap thins out, it doesn't end at a line on the floor.
    let alpha = u_opacity() * smoothstep(0.0, max(u_toe(), 1e-4), in.height);
    return vec4<f32>(glow(max(body, vec3<f32>(0.0))), clamp(alpha, 0.0, 1.0) * fx.globals.z);
}
