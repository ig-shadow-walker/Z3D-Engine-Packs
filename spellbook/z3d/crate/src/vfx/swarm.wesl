// A flock (after threejs-vfx's Swarm.js): up to a few hundred agents, each a three-column card
// placed, turned and banked entirely here from one seed and one slot number. Nothing about an
// agent is kept between frames: where it is comes from the lead point's path and the clock.
//
//   cohesion    every agent's home is the lead point as it was `lag` seconds ago;
//   separation  every agent owns one cell of a lattice (across, up, back), decoded from its slot
//               and shifted per cast, so two agents never share a cell; the third axis is lag;
//   banking     position is sampled at t, t-h and t-2h: the sideways part of the acceleration
//               rolls the card.
//
// The silhouettes (bird, leaf, glyph card, droplet, mote) are distance fields in the card's own
// -1..1 space.
//
// The same flock can settle onto a shape (a ball, wall, spear, fist, ring or column), carry a
// travelling density wave and crawl on the floor: the colony part below.
//
// Per vertex: position.xy the card's corner (-1..1, three columns), uv, a = the agent's seed
// (0..1) and its slot.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::noise::{hash11, hash31, curl_noise, rot2};
import z3d_pack_spellbook::shaders::common::{glow, soft, light_dir, gradient4};
import z3d_pack_spellbook::vfx::hook_fields::{disrupt_at, disrupt_shade};

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
// The step of the finite differences, in seconds: not the frame's, so the bank doesn't change
// with the frame rate.
const H: f32 = 0.06;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) seed: f32,
    // |n · v|: 0 when the card is edge-on.
    @location(2) facing: f32,
    @location(3) ndl: f32,
    @location(4) alpha: f32,
    @location(5) view_depth: f32,
    // The disruption field at this corner (scene hooks).
    @location(6) disrupt: f32,
}

// A zero-length basis vector would be a NaN silhouette.
fn safe_normalize(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let l2 = dot(v, v);
    if (l2 > 1e-8) {
        return v * inverseSqrt(l2);
    }
    return fallback;
}

fn mod3(x: vec3<f32>, y: vec3<f32>) -> vec3<f32> {
    return x - y * floor(x / y);
}

// The lead point at path parameter s.
fn lead_at(s: f32) -> vec3<f32> {
    let mode = i32(u_lead_mode() + 0.5);
    if (mode == 2) {
        let a = s * TAU * u_orbit_turns();
        return u_lead_b() + vec3<f32>(cos(a), 0.0, sin(a)) * u_orbit_radius() + vec3<f32>(0.0, u_orbit_height(), 0.0);
    }
    if (mode == 1) {
        // It may run behind the start, so the tail of the flock is still leaving the hand while
        // the head is downrange; never past the target, where the impact is.
        let t = clamp(s, -0.5, 1.0);
        var p = mix(u_lead_a(), u_lead_b(), t);
        p.y += u_lead_rise() * sin(PI * clamp(t, 0.0, 1.0));
        return p;
    }
    return u_lead_b();
}

// Which cell of the lattice this agent owns: decoded from its slot, so unique, then shifted per
// cast by a wrap-around offset (still one agent a cell).
fn cell_of(idx: f32, l: vec3<f32>) -> vec3<f32> {
    let cell = mod3(vec3<f32>(idx, floor(idx / l.x), floor(idx / (l.x * l.y))), l);
    let shift = floor(hash31(u_seed() * 13.0 + 0.7) * l);
    return mod3(cell + shift, l);
}

// Where an agent is, dt seconds from now (dt <= 0 for the finite differences).
fn agent_at(dice: vec3<f32>, idx: f32, dt: f32) -> vec3<f32> {
    let l = max(vec3<f32>(1.0), floor(u_lattice()));
    let cell = cell_of(idx, l);
    let centred = cell - (l - 1.0) * 0.5;

    // The third lattice axis is time, not distance: rank 0 rides the lead, the back rank is
    // `lag` seconds behind it.
    var lag_n = 0.0;
    if (l.z > 1.0) {
        lag_n = cell.z / (l.z - 1.0);
    }
    let lag = u_lag() * lag_n;

    let t = time() + dt;
    let home = lead_at(u_lead_s() + (dt - lag) * u_lead_rate());

    var plane = vec2<f32>(centred.x * u_spacing_side(), centred.y * u_spacing_up());
    plane += (dice.xy - 0.5) * (2.0 * u_jitter());
    // The formation rolls as a whole, so the flock's outline keeps changing without any agent
    // leaving its cell.
    plane = rot2(t * u_churn() + dice.z * TAU * 0.15 + u_seed()) * plane;
    plane *= 1.0 + u_breathe() * sin(t * u_breathe_rate() + dice.y * TAU);

    var pos = home + u_side_axis() * plane.x + vec3<f32>(0.0, plane.y, 0.0);
    pos += curl_noise(pos * u_wander_scale() + vec3<f32>(0.0, t * u_wander_speed(), 0.0) + dice.z * 17.0) * u_wander();

    return mix(home, pos, clamp(u_gather(), 0.0, 1.0));
}

// ---- A flock that settles onto a shape (the reference's ColonySwarm) ----
//
// Every agent rolls one point in the unit cube, once, and walks it onto the blended distance
// field by its gradient: no agent ever changes place within the shape, so a morph between two
// shapes flows. The fields are blended, not the points, so the half-way state is a shape too.
// Shapes live in a unit space (x across, y up, z downrange); `shape_size` brings the metres.
// A plain flock leaves `condense`, `wave_amp` and `cling` at 0 and none of this moves it.

// A smooth union: a hard one creases.
fn colony_smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / max(k, 1e-4), 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

fn colony_box(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return min(max(q.x, max(q.y, q.z)), 0.0) + length(max(q, vec3<f32>(0.0)));
}

fn colony_capsule(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0);
    return length(pa - ba * h) - r;
}

// A torus about +z, so the hoop faces downrange.
fn colony_torus(p: vec3<f32>, big_r: f32, small_r: f32) -> f32 {
    let q = vec2<f32>(length(p.xy) - big_r, p.z);
    return length(q) - small_r;
}

fn colony_cylinder_y(p: vec3<f32>, r: f32, h: f32) -> f32 {
    let d = vec2<f32>(length(p.xz) - r, abs(p.y) - h);
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0)));
}

// A closed fist: palm, four knuckles along its top front edge, and a thumb across the front
// (without it the outline is symmetric and reads as a rock).
fn colony_fist(p: vec3<f32>) -> f32 {
    var d = colony_box(p, vec3<f32>(0.52, 0.44, 0.34)) - 0.20;
    for (var i = 0; i < 4; i++) {
        let u = (f32(i) - 1.5) / 1.5;
        let knuckle = vec3<f32>(u * 0.46, 0.40, 0.34 - abs(u) * 0.08);
        d = colony_smin(d, length(p - knuckle) - 0.23, 0.14);
    }
    d = colony_smin(d, colony_capsule(p, vec3<f32>(-0.44, -0.22, 0.10), vec3<f32>(0.06, -0.08, 0.46), 0.19), 0.12);
    return d;
}

// A thin shaft and a fatter, shorter capsule at the front: a spindle head.
fn colony_spear(p: vec3<f32>) -> f32 {
    let shaft = colony_capsule(p, vec3<f32>(0.0, 0.0, -0.95), vec3<f32>(0.0, 0.0, 0.42), 0.085);
    let head = colony_capsule(p, vec3<f32>(0.0, 0.0, 0.40), vec3<f32>(0.0, 0.0, 0.86), 0.21);
    return colony_smin(shaft, head, 0.16);
}

// 0 ball, 1 wall, 2 spear, 3 fist, 4 ring, 5 column.
fn colony_shape_field(which: i32, p: vec3<f32>) -> f32 {
    if (which == 1) { return colony_box(p, vec3<f32>(0.92, 0.90, 0.10)) - 0.06; }
    if (which == 2) { return colony_spear(p); }
    if (which == 3) { return colony_fist(p); }
    if (which == 4) { return colony_torus(p, 0.70, 0.22); }
    if (which == 5) { return colony_cylinder_y(p, 0.40, 0.90) - 0.06; }
    return length(p) - 0.90;
}

// The blended field: this is what morphs.
fn colony_field(p: vec3<f32>) -> f32 {
    let k = clamp(u_shape_blend(), 0.0, 1.0);
    return mix(colony_shape_field(i32(u_shape_a() + 0.5), p), colony_shape_field(i32(u_shape_b() + 0.5), p), k);
}

// The gradient from four taps on a tetrahedron.
fn colony_grad(p: vec3<f32>) -> vec3<f32> {
    let h = 0.055;
    let e0 = vec3<f32>(1.0, -1.0, -1.0);
    let e1 = vec3<f32>(-1.0, -1.0, 1.0);
    let e2 = vec3<f32>(-1.0, 1.0, -1.0);
    let e3 = vec3<f32>(1.0, 1.0, 1.0);
    let g = e0 * colony_field(p + e0 * h) + e1 * colony_field(p + e1 * h) + e2 * colony_field(p + e2 * h) + e3 * colony_field(p + e3 * h);
    return g * inverseSqrt(max(dot(g, g), 1e-8));
}

// Where this agent belongs in the shape, in metres. Its dice and slot never change, so this
// depends on the shape's settings alone.
fn colony_target(dice: vec3<f32>, idx: f32) -> vec3<f32> {
    // One draw from the unit cube; the descent does the shaping, and a cube start is what gets
    // agents into a hollow (a ring, the gap under the thumb).
    var q = (hash31(dot(dice, vec3<f32>(11.3, 27.7, 53.1)) + idx * 0.0137 + 4.19) - 0.5) * 2.0;

    // Each agent aims at its own level inside the surface, so the body is filled and not a shell.
    let iso = -max(u_shape_fill(), 0.0) * hash11(idx * 0.771 + 3.31);
    let steps = clamp(u_shape_steps(), 1.0, 4.0);
    let relax = clamp(u_shape_slack(), 0.05, 1.0);
    for (var i = 0; i < 4; i++) {
        let on = step(f32(i), steps - 1.0);
        let d = colony_field(q) - iso;
        let g = colony_grad(q);
        q -= g * (d * relax * on);
    }

    // A little slop off the surface: a crowd in a shape, not a membrane.
    q += (hash31(idx * 1.913 + 17.7) - 0.5) * (2.0 * u_shape_rough());

    // The shape turns about its own up axis, after the descent, so every agent turns with it.
    let turned = rot2(u_shape_spin() * time()) * q.xz;
    q = vec3<f32>(turned.x, q.y, turned.y);

    let up = vec3<f32>(0.0, 1.0, 0.0);
    let offset = u_shape_offset();
    let centre = lead_at(u_lead_s()) + u_forward() * offset.x + u_side_axis() * offset.y + up * offset.z;
    let local = q * u_shape_size();
    return centre + u_side_axis() * local.x + up * local.y + u_forward() * local.z;
}

// The density wave and the floor. The wave pushes agents along its axis by a sine of where
// they are on it, which crowds them at the crossings: a band of density that travels.
fn colony_surge(p_in: vec3<f32>, t: f32) -> vec3<f32> {
    var p = p_in;
    let len = max(u_wave_length(), 0.05);
    let phase = TAU * (dot(p, u_wave_axis()) - u_wave_speed() * t) / len;
    p += u_wave_axis() * (u_wave_amp() * sin(phase));
    p.y = mix(p.y, u_floor_y() + u_crawl_height(), clamp(u_cling(), 0.0, 1.0));
    return p;
}

@vertex
fn vertex(v: Vertex) -> Out {
    let seed = v.a.x;
    let idx = v.a.y;
    let dice = hash31(seed * 91.7 + 3.1);

    // Three samples: position, velocity, acceleration.
    var p0 = agent_at(dice, idx, 0.0);
    var p1 = agent_at(dice, idx, -H);
    var p2 = agent_at(dice, idx, -2.0 * H);

    // Settling onto the shape: one target for all three samples, so an agent holding its place
    // in the shape stops banking.
    let cnd = clamp(u_condense(), 0.0, 1.0);
    if (cnd > 0.002) {
        let tgt = colony_target(dice, idx);
        p0 = mix(p0, tgt, cnd);
        p1 = mix(p1, tgt, cnd);
        p2 = mix(p2, tgt, cnd);
    }
    p0 = colony_surge(p0, time());
    p1 = colony_surge(p1, time() - H);
    p2 = colony_surge(p2, time() - 2.0 * H);

    let vel = (p0 - p1) / H;
    let acc = (p0 - 2.0 * p1 + p2) / (H * H);

    let forward = safe_normalize(vel, u_forward());
    let right = safe_normalize(cross(forward, vec3<f32>(0.0, 1.0, 0.0)), u_side_axis());
    let lift0 = cross(right, forward);

    // Bank into the turn: a bird turning to its right drops its right wing.
    let bank = clamp(-atan(dot(acc, right) * u_bank()), -u_bank_max(), u_bank_max());
    // Only the wing axis is rolled; the normal follows from the cross product below.
    let wing = right * cos(bank) + lift0 * sin(bank);

    // The camera's right and up, off the view matrix's rows.
    let vm = view.view_from_world;
    let cam_right = vec3<f32>(vm[0][0], vm[1][0], vm[2][0]);
    let cam_up = vec3<f32>(vm[0][1], vm[1][1], vm[2][1]);

    let bb = clamp(u_billboard(), 0.0, 1.0);
    let axis_x = safe_normalize(mix(wing, cam_right, bb), cam_right);
    var axis_y = mix(forward, cam_up, bb);
    axis_y = safe_normalize(axis_y - axis_x * dot(axis_x, axis_y), cam_up);
    let normal = safe_normalize(cross(axis_x, axis_y), vec3<f32>(0.0, 1.0, 0.0));

    let lifted = vec3<f32>(0.0, floor_height(), 0.0);
    let view_dir = safe_normalize(view.world_position - (p0 + lifted), vec3<f32>(0.0, 0.0, 1.0));
    let facing = abs(dot(normal, view_dir));

    var size = u_size() * (1.0 + u_size_jitter() * (dice.x - 0.5) * 2.0);
    // An edge-on card is thinner than a pixel and disappears; growing it as it turns makes the
    // vanishing a bright line.
    size *= mix(max(u_edge_stretch(), 1.0), 1.0, facing);

    let corner = v.position.xy;
    var world = p0 + axis_x * (corner.x * size * u_aspect() * 0.5) + axis_y * (corner.y * size * 0.5);

    // A real fold: the middle column stays on the plane and the wing columns swing out of it, so
    // the bird goes edge-on at the top of its stroke.
    let flap = sin(TAU * (u_flap_rate() * time() + dice.y));
    world += normal * (u_dihedral() * abs(corner.x) * flap * size);
    world += normal * (u_curl() * corner.x * corner.x * size);

    let threshold = dice.z * (1.0 - clamp(u_reveal_spread(), 0.0, 1.0));

    var o: Out;
    o.alpha = smoothstep(threshold, threshold + max(u_reveal_spread(), 1e-3), clamp(u_reveal(), 0.0, 1.0));
    o.uv = v.uv;
    o.seed = seed;
    o.facing = facing;
    o.ndl = abs(dot(normal, light_dir()));

    world += lifted;
    o.disrupt = disrupt_at(world, u_disrupt_region(), u_disrupt_power());
    o.view_depth = -(view.view_from_world * vec4<f32>(world, 1.0)).z;
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

fn seg_dist(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0);
    return length(pa - ba * h);
}

// Bird: leading and trailing edges both rake back with the span, so a two-triangle card reads
// as a wing and not a lozenge.
fn bird_mask(c: vec2<f32>) -> f32 {
    let x = abs(c.x);
    let y = c.y;
    let lead = 0.62 - u_sweep() * x + 0.22 * x * x;
    let trail = -0.10 - (u_sweep() + 0.35) * x;
    let wing = smoothstep(0.0, 0.07, y - trail) * smoothstep(0.0, 0.07, lead - y);
    let body = 1.0 - smoothstep(0.14, 0.34, length(vec2<f32>(c.x * 3.4, (y - 0.08) * 0.8)));
    return clamp(max(wing, body), 0.0, 1.0);
}

// Leaf: a tapered lens with a midrib.
fn leaf_mask(c: vec2<f32>) -> f32 {
    let w = max(0.0, 1.0 - c.y * c.y);
    // (GLSL's smoothstep(w * 0.66, w * 0.30, |x|), edges the falling way round.)
    let body = 1.0 - clamp((abs(c.x) - w * 0.30) / max(w * 0.36, 1e-6), 0.0, 1.0);
    let body_s = body * body * (3.0 - 2.0 * body);
    let rib = (1.0 - smoothstep(0.0, 0.05, abs(c.x))) * 0.5;
    return clamp(body_s - rib * 0.35, 0.0, 1.0);
}

// Card: one point of a 3 by 5 grid inside the card. Strokes that end on a coarse grid share
// their ends and angles across every card, which is what reads as writing.
fn glyph_node(h: f32) -> vec2<f32> {
    let ix = floor(hash11(h) * 3.0);
    let iy = floor(hash11(h + 11.7) * 5.0);
    return vec2<f32>((ix - 1.0) * 0.40, (iy - 2.0) * 0.27);
}

fn glyph_mask(p: vec2<f32>, seed: f32) -> f32 {
    var d = 1e3;
    var prev = glyph_node(seed);
    let strokes = clamp(u_glyph_strokes(), 1.0, 6.0);
    for (var i = 1; i <= 6; i++) {
        var next = glyph_node(seed + f32(i) * 3.77);
        // A zero-length stroke is a blot: nudged sideways.
        if (dot(next - prev, next - prev) < 1e-4) {
            next += vec2<f32>(0.40, 0.0);
        }
        let on = step(f32(i), strokes);
        d = min(d, mix(1e3, seg_dist(p, prev, next), on));
        prev = mix(prev, next, on);
    }
    d = min(d, length(p - prev) - 0.03);
    let weight = max(u_glyph_weight(), 1e-3);
    return 1.0 - smoothstep(weight * 0.35, weight, d);
}

fn card_mask(c: vec2<f32>, seed: f32) -> f32 {
    let q = abs(c) - vec2<f32>(0.74, 0.92);
    let plate = min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - 0.08;
    let frame = (1.0 - smoothstep(0.0, 0.035, abs(plate) - 0.014)) * u_card_frame();
    let mark = glyph_mask(c * vec2<f32>(1.0, 0.86), seed * 37.0 + 1.3);
    return clamp(max(frame, mark), 0.0, 1.0);
}

// Droplet: a bulb and a tail, the tail towards the back.
fn droplet_mask(c: vec2<f32>) -> f32 {
    let bulb = length(c - vec2<f32>(0.0, -0.34)) - 0.54;
    let t = clamp((c.y + 0.34) / 1.34, 0.0, 1.0);
    let taper = abs(c.x) - 0.54 * pow(1.0 - t, 1.5);
    let d = min(bulb, max(taper, -(c.y + 0.34)));
    return 1.0 - smoothstep(-0.02, 0.07, d);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.alpha < 0.004) {
        discard;
    }

    let c = (in.uv - 0.5) * 2.0;
    let shape = i32(u_shape() + 0.5);

    var mask = 0.0;
    if (shape == 0) {
        mask = bird_mask(c);
    } else if (shape == 1) {
        mask = leaf_mask(c);
    } else if (shape == 2) {
        mask = card_mask(c, in.seed);
    } else if (shape == 3) {
        mask = droplet_mask(c);
    } else {
        mask = 1.0 - smoothstep(0.0, 1.0, length(c));
    }

    if (mask <= 0.004) {
        discard;
    }

    var alpha = mask * in.alpha * u_opacity();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }

    let t = clamp(u_tint() + u_tint_jitter() * (in.seed - 0.5) * 2.0 + (1.0 - in.uv.y) * u_tint_along(), 0.0, 1.0);
    var colour = gradient4(u_color_a(), u_color_b(), u_color_c(), u_color_d(), t);

    // Wrapped, two-sided diffuse: a leaf lit from behind is still a leaf.
    colour *= mix(1.0, mix(0.42, 1.3, in.ndl), clamp(u_lit(), 0.0, 1.0));
    // Edge-on, the card is a line, and the line has to be brighter than the plate was or it
    // reads as a gap.
    colour *= mix(max(u_edge_gain(), 0.0), 1.0, in.facing);
    colour *= u_glow() * u_global_glow();

    let shaded = disrupt_shade(colour, alpha, in.disrupt, in.clip.xy, u_disrupt_power(), u_disrupt_shard());
    let a = clamp(shaded.a, 0.0, 1.0);
    if (u_additive() > 0.5) {
        return vec4<f32>(glow(shaded.rgb) * a * fx.globals.z, 0.0);
    }
    return vec4<f32>(glow(shaded.rgb), a * fx.globals.z);
}
