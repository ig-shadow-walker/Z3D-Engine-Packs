// Dissolving (after threejs-vfx's vfx/Dissolve.js): the two ways of taking away something that
// is already drawn, for the shader of whatever is drawing it (the reference's
// patchDissolveMaterial). The heap of the third way is its own shape: vfx/dissolve_heap.wesl.
//
// CUBES: matter comes apart into cubes that drift and wink out, and the cubes get bigger as it
// goes. A ladder of lattices, each twice the last, is walked once a vertex: the finest rung that
// wants the vertex's cell claims it for good, so nothing reshuffles as the dissolve runs. The
// lattice is in the mesh's own space.
//
// EROSION: a threshold on a noise field with a bright band above it, sampled on the object or in
// the world (several meshes given the same numbers then dissolve as one event).
//
// A shader reads the nine numbers of a dissolve from its uniforms with `dissolve_read`, then:
//
//   vertex:    let cell = dissolve_resolve(d, rest);            // rest: the vertex before it moves
//              p = dissolve_vertex(d, cell, rest, time());      // and dissolve_normal for normals
//              out.dis_k = cell.k;
//   fragment:  let edge = dissolve_cut(d, local, world, in.dis_k);   // discards what is gone
//              emissive += dissolve_glow(d, in.dis_k, edge);         // in the reference's units

import z3d_pack_spellbook::shaders::noise::{hash13, snoise, fbm3};

// Rungs of the ladder at most: six doublings is 64 times the cell.
const DISSOLVE_RUNGS: i32 = 6;

struct Dissolve {
    // 0 intact, 1 gone.
    progress: f32,
    seed: f32,
    // 0: the erosion field is on the object; 1: in the world.
    space: f32,

    // 0..1: how much of the cube behaviour is on.
    voxel: f32,
    // Metres: the finest rung.
    cell: f32,
    // Doublings the ladder walks.
    rungs: f32,
    // The share of cells a rung claims.
    take: f32,
    // Progress one cell takes to let go.
    span: f32,
    // 0..1: how far a chunk snaps to the lattice.
    block: f32,
    // The sub-lattice's size, as a share of the cell.
    facet: f32,
    // 0..1 of a cell's life before it starts shrinking.
    hold: f32,
    // Metres a chunk travels, and which way it prefers.
    drift: f32,
    drift_bias: vec3<f32>,
    // Metres up, and metres of fall (on k squared).
    lift: f32,
    gravity: f32,
    // Radians a chunk turns.
    tumble: f32,
    // Metres of wander, and its radians a second.
    wobble: f32,
    wobble_rate: f32,

    // 0..1: how much of the threshold behaviour is on.
    erode: f32,
    // Features a metre.
    noise_scale: f32,
    // Metres the field is warped by.
    warp: f32,
    // The burning band's width, in noise units.
    edge: f32,
    // Turns the rash into a front: the threshold shifts by `bias_amount` a metre along it.
    bias_dir: vec3<f32>,
    bias_amount: f32,

    // The burning edge, and a chunk lighting up as it lets go.
    color_edge: vec3<f32>,
    color_ember: vec3<f32>,
    glow: f32,
}

// A dissolve from the nine vec4s the CPU packs it into (`u_dis(0u)` .. `u_dis(8u)`).
fn dissolve_read(d0: vec4<f32>, d1: vec4<f32>, d2: vec4<f32>, d3: vec4<f32>, d4: vec4<f32>, d5: vec4<f32>, d6: vec4<f32>, d7: vec4<f32>, d8: vec4<f32>) -> Dissolve {
    var d: Dissolve;
    d.progress = d0.x;
    d.seed = d0.y;
    d.space = d0.z;
    d.voxel = d0.w;
    d.cell = d1.x;
    d.rungs = d1.y;
    d.take = d1.z;
    d.span = d1.w;
    d.block = d2.x;
    d.facet = d2.y;
    d.hold = d2.z;
    d.drift = d2.w;
    d.drift_bias = d3.xyz;
    d.lift = d3.w;
    d.gravity = d4.x;
    d.tumble = d4.y;
    d.wobble = d4.z;
    d.wobble_rate = d4.w;
    d.erode = d5.x;
    d.noise_scale = d5.y;
    d.warp = d5.z;
    d.edge = d5.w;
    d.bias_dir = d6.xyz;
    d.bias_amount = d6.w;
    d.color_edge = d7.xyz;
    d.glow = d7.w;
    d.color_ember = d8.xyz;
    return d;
}

// The cell that owns a vertex.
struct DissolveCell {
    centre: vec3<f32>,
    axis: vec3<f32>,
    angle: f32,
    // 0..1: how far through letting go the chunk is.
    k: f32,
    // Its size, metres.
    cell: f32,
    // Which rung claimed it, and its own die.
    rung: f32,
    rand: f32,
}

fn dis_spin(v: vec3<f32>, axis: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return v * c + cross(axis, v) * s + axis * dot(axis, v) * (1.0 - c);
}

// Walks the ladder and finds the cell that owns the vertex at `rest`. The claim depends on
// nothing but the rest position and the hashes, so it holds for the whole cast.
fn dissolve_resolve(d: Dissolve, rest: vec3<f32>) -> DissolveCell {
    var o: DissolveCell;
    o.k = 0.0;
    o.cell = d.cell;
    o.centre = rest;
    o.axis = vec3<f32>(0.0, 1.0, 0.0);
    o.angle = 0.0;
    o.rung = 0.0;
    o.rand = 0.0;
    if (d.voxel <= 0.001) {
        return o;
    }

    let rungs = max(d.rungs, 1.0);
    let cell = max(d.cell, 1e-4);

    for (var r = 0; r < DISSOLVE_RUNGS; r++) {
        let rf = f32(r);
        if (rf >= rungs) {
            break;
        }
        let s = cell * exp2(rf);
        let id = floor(rest / s);
        let pick = hash13(id * 0.731 + vec3<f32>(rf * 19.7 + d.seed));
        // The last rung claims whatever is left, or some matter would outlive the dissolve.
        let last = step(rungs - 1.5, rf);
        if (pick < d.take || last > 0.5) {
            let when = (rf + hash13(id * 1.317 + vec3<f32>(rf * 7.3 + d.seed + 31.0))) / rungs;
            o.k = clamp((d.progress - when) / max(d.span, 1e-3), 0.0, 1.0);
            o.cell = s;
            o.centre = (id + 0.5) * s;
            let a0 = hash13(id + vec3<f32>(d.seed + 3.1));
            let a1 = hash13(id + vec3<f32>(d.seed + 8.9));
            o.axis = normalize(vec3<f32>(a0 - 0.5, a1 - 0.5, hash13(id + vec3<f32>(d.seed + 15.7)) - 0.5) + vec3<f32>(1e-4, 1.0, 1e-4) * 0.001);
            o.angle = d.tumble * o.k * o.k;
            o.rung = rf;
            o.rand = a0;
            break;
        }
    }
    return o;
}

// The normal turns with the chunk.
fn dissolve_normal(c: DissolveCell, n: vec3<f32>) -> vec3<f32> {
    if (c.angle == 0.0) {
        return n;
    }
    return dis_spin(n, c.axis, c.angle);
}

// Where the vertex at `p` is now (the same space as `rest`).
fn dissolve_vertex(d: Dissolve, c: DissolveCell, p_in: vec3<f32>, time: f32) -> vec3<f32> {
    if (c.k <= 0.0) {
        return p_in;
    }
    let k = c.k;
    var p = p_in;

    // Snapping to a sub-lattice is what turns a detached chunk into a cube. It comes in over the
    // first sliver of the chunk's life, so the surface doesn't crystallise before it moves.
    let grid = max(c.cell * d.facet, 1e-5);
    let snapped = floor(p / grid + 0.5) * grid;
    p = mix(p, snapped, clamp(d.block, 0.0, 1.0) * smoothstep(0.0, 0.18, k));

    // Turn about its own centre.
    p = c.centre + dis_spin(p - c.centre, c.axis, c.angle);

    // Then let it go: the drift on k (a push), the fall on k squared (gravity).
    let jitter = vec3<f32>(hash13(c.centre * 3.7 + d.seed) - 0.5, hash13(c.centre * 5.1 + d.seed + 4.0) - 0.5, hash13(c.centre * 7.3 + d.seed + 9.0) - 0.5);
    let dir = normalize(jitter + d.drift_bias + vec3<f32>(1e-5, 1e-5, 1e-5));
    p += dir * (d.drift * k);
    p += vec3<f32>(0.0, d.lift * k - d.gravity * k * k, 0.0);
    p += jitter * (d.wobble * k * sin(time * d.wobble_rate + jitter.x * 20.0));

    // Wink out: scaled to nothing about the cell's centre, so the chunk vanishes whole.
    let shrink = 1.0 - smoothstep(clamp(d.hold, 0.0, 0.98), 1.0, k);
    return c.centre + (p - c.centre) * shrink;
}

// The erosion field at a fragment: (the noise, the threshold it's cut at). `local` and `world`:
// the fragment's rest position on the object and in the world.
fn dissolve_field(d: Dissolve, local: vec3<f32>, world: vec3<f32>) -> vec2<f32> {
    let sp = mix(local, world, clamp(d.space, 0.0, 1.0));
    var q = sp * max(d.noise_scale, 1e-3);
    // One warp octave: unwarped, the holes are round and read as a texture.
    q += d.warp * d.noise_scale * vec3<f32>(snoise(q * 0.7 + 11.0), snoise(q * 0.7 + 27.0), 0.0);
    let n = fbm3(q) * 0.5 + 0.5;
    // The threshold sweeps past 1 + edge so the last of the surface goes too, and the bias turns
    // a rash into a front.
    let sweep = d.progress * (1.0 + d.edge * 2.0) - d.edge;
    return vec2<f32>(n, sweep + dot(sp, d.bias_dir) * d.bias_amount);
}

// Cuts away what is gone (a fragment under the threshold, or of a chunk that has let go
// altogether) and gives how far into the burning band what's left is, 0..1. `k`: the chunk's
// `DissolveCell.k`, carried from the vertex.
fn dissolve_cut(d: Dissolve, local: vec3<f32>, world: vec3<f32>, k: f32) -> f32 {
    let erode = clamp(d.erode, 0.0, 1.0);
    var edge = 0.0;
    if (erode > 0.0) {
        let f = dissolve_field(d, local, world);
        let cut = mix(1.0, step(f.y, f.x), erode);
        edge = erode * (1.0 - smoothstep(f.y, f.y + max(d.edge, 1e-4), f.x)) * cut;
        if (cut < 0.5) {
            discard;
        }
    }
    if (k >= 0.999) {
        discard;
    }
    return edge;
}

// The light of a dissolve, in the reference's units: a chunk lights up as it lets go (peaking
// in the middle of its fall, gone by the time it has shrunk away), and the burning edge.
fn dissolve_glow(d: Dissolve, k: f32, edge: f32) -> vec3<f32> {
    let ember = d.voxel * sin(clamp(k, 0.0, 1.0) * 3.1415927);
    return (d.color_ember * ember + d.color_edge * edge) * d.glow;
}
