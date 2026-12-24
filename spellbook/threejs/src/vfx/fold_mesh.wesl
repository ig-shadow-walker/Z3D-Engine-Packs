// Paper that folds without stretching (after threejs-vfx's FoldMesh.js). A flat sheet with a
// crease pattern, folded from one number: every vertex is moved by a product of rigid motions,
// one for each crease, so every distance on the sheet is kept at every stage of the fold. Or, in
// its other mode, a scroll: the sheet placed by arc length from its free end, an arc of constant
// curvature where it's paid out and an Archimedean spiral where it's still wound.
// The shading is paper: thin, matte, a little translucent, with a fibre grain, laid lines,
// creases that catch the light, and writing that shows through from the back.
//
// Per vertex: uv = the place on the unfolded sheet, -0.5..0.5 on both axes; dice = the sheet's
// rolls (lateral, along, lift, size); dice_b = (bearing, phase, tint, stagger); slot.x = which
// sheet. The position isn't used.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_pack_spellbook::shaders::noise::{fbm3, hash13};
import z3d_pack_spellbook::shaders::common::{glow, light_dir, view_dir};

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
const MAX_CREASES: i32 = 12;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) dice: vec4<f32>,
    @location(3) dice_b: vec4<f32>,
    @location(4) slot: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) sheet: vec2<f32>,
    @location(1) world: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) crease: f32,
    @location(4) layers: f32,
    @location(5) tint: f32,
    @location(6) fade: f32,
    @location(7) wound: f32,
}

// A folded sheet's vertex in the sheet's own frame: metres, its normal, the signed hinge term
// (-1..1, for the crease highlight) and how many flaps are stacked under it.
struct Folded {
    pos: vec3<f32>,
    nrm: vec3<f32>,
    crease: f32,
    layers: f32,
}

// An unrolling sheet's vertex: `wound` is 0 on the flat run, 1 where the paper is on the roll.
struct Unrolled {
    pos: vec3<f32>,
    nrm: vec3<f32>,
    wound: f32,
}

// Rodrigues, with the cosine and sine already taken.
fn spin_about(v: vec3<f32>, axis: vec3<f32>, c: f32, s: f32) -> vec3<f32> {
    return v * c + cross(axis, v) * s + axis * dot(axis, v) * (1.0 - c);
}

fn turn_about(v: vec3<f32>, axis: vec3<f32>, a: f32) -> vec3<f32> {
    return spin_about(v, axis, cos(a), sin(a));
}

// Folds the sheet. `sheet`: the material coordinate, which never changes; `prog`: this sheet's
// progress.
fn fold_sheet(sheet: vec2<f32>, prog: f32) -> Folded {
    let scale = u_sheet_size();
    // The unfolded position, metres.
    let rest = sheet * scale;
    var o: Folded;
    o.pos = vec3<f32>(rest.x, 0.0, rest.y);
    o.nrm = vec3<f32>(0.0, 1.0, 0.0);
    o.crease = 0.0;
    o.layers = 0.0;

    for (var k = 0; k < MAX_CREASES; k++) {
        // Backwards: the table is written root first, and the deepest fold has to reach the
        // vertex first.
        let i = MAX_CREASES - 1 - k;
        if (f32(i) >= u_crease_count()) {
            continue;
        }
        let crease_line = u_crease_line(u32(i));
        let fold = u_crease_fold(u32(i));
        let gate = u_crease_gate(u32(i));

        // How far through its own window this crease is.
        let span = max(fold.z - fold.y, 1e-4);
        var w01 = clamp((prog - fold.y) / span, 0.0, 1.0);
        w01 = mix(w01, w01 * w01 * (3.0 - 2.0 * w01), u_stage_ease());
        let theta = fold.x * PI * u_fold_gain() * w01;
        if (abs(theta) < 1e-5) {
            continue;
        }

        // The crease's frame, in metres. The direction is scaled with the sheet before it's
        // normalised, so a diagonal crease on a rectangle stays where the paper put it.
        let t2 = normalize(crease_line.zw * scale + vec2<f32>(1e-8, 0.0));
        // Turn right: the moving flap.
        let n2 = vec2<f32>(t2.y, -t2.x);
        let o2 = crease_line.xy * scale;
        // The unfolded distance: the material's, not the geometry's.
        let d = dot(rest - o2, n2);
        if (d <= 0.0) {
            continue;
        }

        // The gate: a slab through the crease's origin, in sheet units.
        if (dot(gate.xy, gate.xy) > 1e-6) {
            let g2 = normalize(gate.xy);
            let gd = dot(sheet - crease_line.xy, vec2<f32>(g2.y, -g2.x));
            if (gd < gate.z || gd > gate.w) {
                continue;
            }
        }

        // The hinge.
        let hw = max(u_hinge() * max(fold.w, 0.02), 1e-4);
        let dc = min(d, hw);
        // Part of the way across the band, part folded.
        let phi = dc * theta / hw;
        // Signed: mountains curl the other way.
        let radius = hw / theta;
        let axis = vec3<f32>(t2.x, 0.0, t2.y);
        let nrm3 = vec3<f32>(n2.x, 0.0, n2.y);
        let up3 = vec3<f32>(0.0, 1.0, 0.0);
        let axis_point = vec3<f32>(o2.x, 0.0, o2.y) + up3 * radius;

        let c = cos(phi);
        let s = sin(phi);

        // A rigid motion of this point of the material: turned about the hinge's axis by the
        // angle its own distance across the band has earned, then slid back along the turned
        // in-plane direction by that distance. It lands on the cylinder of radius hw/theta
        // without stretching the band; past the band it's a plain rotation and offset, which
        // carries the flap.
        o.pos = axis_point + spin_about(o.pos - axis_point, axis, c, s);
        o.pos -= (nrm3 * c + up3 * s) * dc;
        o.nrm = spin_about(o.nrm, axis, c, s);

        o.layers += 1.0;

        // The highlight lives in the band.
        let band = 1.0 - clamp(abs(d) / hw, 0.0, 1.0);
        let shine = band * clamp(abs(theta) / PI, 0.0, 1.0) * sign(theta);
        if (abs(shine) > abs(o.crease)) {
            o.crease = shine;
        }
    }

    // Flaps folded flat onto the sheet under them aren't in the same plane in real paper, and
    // mustn't be here: one thickness for each fold this vertex is downstream of, along its normal.
    o.pos += o.nrm * o.layers * u_thickness();
    return o;
}

// The scroll: the sheet placed by arc length from its free end.
fn unroll_sheet(sheet: vec2<f32>) -> Unrolled {
    let len = max(u_sheet_size().y, 1e-4);
    // Arc length from the free end.
    let s = (sheet.y + 0.5) * len;
    let payout = clamp(u_payout(), 0.0, 1.0) * len;
    let across = sheet.x * u_sheet_size().x;

    // The paid-out run: an arc of constant curvature (a straight line when there's next to none).
    let kappa = u_curl();
    let curved = abs(kappa) > 1e-3;
    let k = select(1.0, kappa, curved);
    let a_run = min(s, payout);
    let psi = kappa * a_run;
    let run_z = select(a_run, sin(psi) / k, curved);
    let run_y = select(0.5 * kappa * a_run * a_run, (1.0 - cos(psi)) / k, curved);
    let run_pos = vec3<f32>(across, run_y, run_z);
    let run_nrm = vec3<f32>(0.0, cos(psi), -sin(psi));

    // Where the paper leaves the roll, and the frame there.
    let psi_t = kappa * payout;
    let tz = select(payout, sin(psi_t) / k, curved);
    let ty = select(0.5 * kappa * payout * payout, (1.0 - cos(psi_t)) / k, curved);
    let tangent_point = vec3<f32>(across, ty, tz);
    // Along the paper at the tangent, and the paper's own +y there.
    let e1 = vec3<f32>(0.0, sin(psi_t), cos(psi_t));
    let e2 = vec3<f32>(0.0, cos(psi_t), -sin(psi_t));

    // The wound part: an Archimedean spiral.
    // Metres still on the roll.
    let wound_len = max(len - payout, 0.0);
    let t = max(u_paper(), 1e-5);
    let r0 = max(u_core(), 1e-4);
    // Metres in from the tangent point.
    let w = max(s - payout, 0.0);
    let r_outer = sqrt(r0 * r0 + wound_len * t / PI);
    let r = sqrt(r0 * r0 + max(wound_len - w, 0.0) * t / PI);
    let turn = (2.0 * PI / t) * (r_outer - r) + u_spin() * step(1e-6, w);

    let centre = tangent_point + e2 * r_outer;
    let cs = cos(turn);
    let sn = sin(turn);
    let spiral_pos = centre + (-e2 * cs + e1 * sn) * r;
    // The face that pointed at the roll becomes the inside of the roll.
    let spiral_nrm = e2 * cs - e1 * sn;

    var o: Unrolled;
    o.wound = step(payout, s);
    o.pos = mix(run_pos, spiral_pos, o.wound);
    o.nrm = normalize(mix(run_nrm, spiral_nrm, o.wound));

    // Spool climb 0 pins the tangent point and lets the sheet grow downwards; 1 pins the free
    // end on the floor and the spool climbs.
    o.pos -= tangent_point * (1.0 - clamp(u_spool_climb(), 0.0, 1.0));
    return o;
}

@vertex
fn vertex(v: Vertex) -> Out {
    let slot = v.slot.x;
    let phase = v.dice_b.y;
    let standing = u_layout();
    let up = u_up();

    // Where this sheet stands, and which way it's lying.
    var centre: vec3<f32>;
    // The sheet's +u and +v.
    var ex: vec3<f32>;
    var ez: vec3<f32>;
    if (standing > 0.5 && standing < 1.5) {
        // Zone: upright, facing out of the circle.
        var bearing = u_arc_phase() + (slot + 0.5) / max(u_count(), 1.0) * u_arc();
        bearing += (v.dice_b.x - 0.5) * 0.35 * u_arc() / max(u_count(), 1.0);
        let radial = u_side() * cos(bearing) + u_forward() * sin(bearing);
        let r = u_radius() * (1.0 + (v.dice.x - 0.5) * 2.0 * u_radius_jitter());
        centre = u_origin() + radial * r;
        ex = normalize(cross(up, radial));
        ez = up;
    } else if (standing >= 1.5) {
        // Single: one sheet, carried down the cast by travel.
        centre = u_origin() + u_forward() * (u_travel() * u_length());
        ex = u_side();
        ez = u_forward();
    } else {
        // Line: a flock strung down the cast, lying flat, nose first.
        let along = u_travel() * u_length() + (v.dice.y - 0.5) * 2.0 * u_stretch();
        centre = u_origin() + u_forward() * along + u_side() * ((v.dice.x - 0.5) * 2.0 * u_spread());
        ex = u_side();
        ez = u_forward();
    }
    centre += up * (u_lift() + (v.dice.z - 0.5) * 2.0 * u_lift_jitter());
    centre += up * (u_bob() * sin(time() * u_bob_rate() + phase * TAU));

    var ey = normalize(cross(ez, ex));

    // Attitude: nose up about the sheet's own across axis, then a turn about the world's up,
    // then a bank about what's left of the normal.
    let yaw = u_yaw() + (v.dice_b.x - 0.5) * 2.0 * u_yaw_jitter();
    let roll = u_roll() + (v.dice_b.z - 0.5) * 2.0 * u_roll_jitter() + u_tumble() * time();
    ez = turn_about(ez, ex, u_pitch());
    ey = normalize(cross(ez, ex));
    ex = turn_about(ex, up, yaw);
    ez = turn_about(ez, up, yaw);
    ey = normalize(cross(ez, ex));
    ex = turn_about(ex, ey, roll);
    ez = turn_about(ez, ey, roll);

    // Fold it. Each sheet's stagger is a share of progress, so a flock opens as a ripple.
    let prog = clamp(u_progress() - v.dice_b.w * u_spread_stagger(), -0.5, 1.5);

    var local: vec3<f32>;
    var lnrm: vec3<f32>;
    var crease_term = 0.0;
    var layers = 0.0;
    var wound = 0.0;
    if (u_mode() > 0.5) {
        let rolled = unroll_sheet(v.uv);
        local = rolled.pos;
        lnrm = rolled.nrm;
        wound = rolled.wound;
    } else {
        let folded = fold_sheet(v.uv, prog);
        local = folded.pos;
        lnrm = folded.nrm;
        crease_term = folded.crease;
        layers = folded.layers;
    }

    let size = 1.0 + (v.dice.w - 0.5) * 2.0 * u_size_jitter();
    local *= size;

    var world = centre + ex * local.x + ey * local.y + ez * local.z;
    let normal = normalize(ex * lnrm.x + ey * lnrm.y + ez * lnrm.z);

    // The reveal, on a die of its own mixed out of two of the others.
    let r_die = fract(v.dice.w * 7.13 + v.dice_b.y * 3.71);
    let rs = max(u_reveal_spread(), 1e-3);
    let r_start = r_die * (1.0 - rs);
    let appear = smoothstep(r_start, r_start + rs, u_reveal());

    var o: Out;
    o.sheet = v.uv;
    o.normal = normal;
    o.crease = crease_term;
    o.layers = layers;
    o.tint = v.dice_b.z;
    o.fade = appear;
    o.wound = wound;
    o.world = world + vec3<f32>(0.0, floor_height(), 0.0);

    // A hidden sheet is collapsed to a point.
    world = mix(centre, world, step(0.001, appear));
    world.y += floor_height();
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

// The writing: hashed bars inside a grid of cells, in the sheet's own space, so it folds and
// wraps with the paper. Four strokes a cell.
fn ink_field(sheet: vec2<f32>) -> f32 {
    let g = sheet + 0.5;
    let margin = u_ink_margin();
    let inside = step(margin, g.x) * step(g.x, 1.0 - margin) * step(margin, g.y) * step(g.y, 1.0 - margin);
    if (inside < 0.5) {
        return 0.0;
    }

    let cells = vec2<f32>(max(u_ink_cols(), 1.0), max(u_ink_rows(), 1.0));
    let uv = (g - margin) / max(1.0 - 2.0 * margin, 1e-3) * cells;
    let id = floor(uv);
    let f = fract(uv);

    let live = step(hash13(vec3<f32>(id, u_ink_seed())), u_ink_fill());
    if (live < 0.5) {
        return 0.0;
    }

    var ink = 0.0;
    let weight = max(u_ink_weight(), 0.002);
    for (var b = 0; b < 4; b++) {
        let bi = f32(b);
        let key = vec3<f32>(id, u_ink_seed() + bi * 17.31);
        let y = 0.18 + 0.64 * hash13(key);
        let x0 = 0.12 + 0.4 * hash13(key + 3.7);
        let x1 = x0 + 0.15 + 0.5 * hash13(key + 8.1);
        let vertical = step(0.72, hash13(key + 12.9));
        let q = mix(f, f.yx, vertical);
        let bar = step(x0, q.x) * step(q.x, x1) * (1.0 - smoothstep(weight * 0.6, weight, abs(q.y - y)));
        ink = max(ink, bar);
    }
    return clamp(ink, 0.0, 1.0);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.fade <= 0.001) {
        discard;
    }

    var n = normalize(in.normal);
    let v = view_dir(in.world);
    // The side the sheet's own normal points to is its front.
    let front = dot(n, v) >= 0.0;
    if (!front) {
        n = -n;
    }
    let l = light_dir();

    // The grain, in sheet metres, stretched along the machine direction.
    let metres = in.sheet * u_sheet_size();
    let ca = cos(u_grain_angle());
    let sa = sin(u_grain_angle());
    let grain_uv = vec2<f32>(metres.x * ca + metres.y * sa, (-metres.x * sa + metres.y * ca) / max(u_grain_aniso(), 0.05));
    let fibre = fbm3(vec3<f32>(grain_uv * u_grain_scale(), 0.0)) * 0.5 + 0.5;
    // Flecks are a hashed lattice.
    let fleck_cell = floor(vec3<f32>(grain_uv * u_grain_scale() * 3.0, 0.0));
    let fleck = step(0.972, hash13(fleck_cell)) * u_fleck();

    let laid = (sin(metres.y * u_laid_pitch() * TAU) * 0.5 + 0.5) * u_laid();
    let chain = smoothstep(0.86, 1.0, sin(metres.x * u_chain_pitch() * TAU) * 0.5 + 0.5) * u_laid();

    // The writing. From the back it's a shadow inside the sheet: fainter.
    let ink = ink_field(in.sheet) * u_ink();
    let ink_face = select(ink * u_ink_ghost(), ink, front);

    // Lighting: thin, matte, and lit from both sides.
    let ndl = dot(n, l);
    let diffuse = clamp((ndl + u_wrap()) / (1.0 + u_wrap()), 0.0, 1.0);
    // Light behind a sheet comes through it, around -L, and the ink blocks it.
    var through = pow(clamp(dot(v, -l), 0.0, 1.0), max(u_transmit_power(), 0.5));
    through *= clamp(-ndl * 0.5 + 0.5, 0.0, 1.0) * u_transmit() * (1.0 - ink);

    let h = normalize(l + v);
    var spec = pow(clamp(dot(n, h), 0.0, 1.0), max(u_gloss(), 1.0));
    // Paper's sheen is at grazing angles, and runs along the fibre.
    let graze = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 3.0);
    spec *= u_sheen() * (0.35 + 0.65 * graze) * (0.7 + 0.6 * fibre);

    // The crease.
    let crease_amount = pow(clamp(abs(in.crease), 0.0, 1.0), max(u_crease_sharp(), 0.2));
    let mountain = clamp(-in.crease, 0.0, 1.0);
    let valley = clamp(in.crease, 0.0, 1.0);

    var body = mix(u_color_shade(), u_color_paper(), diffuse);
    body = mix(body, u_color_shade(), (laid + chain) * 0.5);
    body *= 1.0 - fleck * 0.55;
    body = mix(body, u_color_paper() * (0.9 + 0.2 * fibre), u_grain() * 0.5);
    body = mix(body, u_color_shade() * 0.75, in.wound * u_wound_shade());

    // Deckle: the sheet thins at its edges, so it passes more light and holds less pigment.
    let from_edge = 0.5 - abs(in.sheet);
    let deckle = 1.0 - smoothstep(0.0, max(u_edge(), 1e-4), min(from_edge.x, from_edge.y));

    body += u_color_transmit() * (through + deckle * u_transmit() * 0.6);
    body += u_color_crease() * crease_amount * u_crease_glow() * pow(mountain, 0.6);
    body *= 1.0 - crease_amount * u_crease_dark() * pow(valley, 0.6);
    body = mix(body, u_color_ink(), ink_face);
    body += vec3<f32>(spec) * (1.0 - ink);

    // Stacked flaps are more opaque and a little darker: two sheets of paper.
    body *= 1.0 - clamp(in.layers, 0.0, 4.0) * 0.045;
    body *= 1.0 + (in.tint - 0.5) * 2.0 * u_tint_spread();
    body *= u_ambient() + (1.0 - u_ambient()) * u_shader_intensity();

    let coverage = u_opacity() * in.fade;
    // Drawn solid (where a shape can't both blend and write depth): a sheet that's part there
    // is drawn as that share of its pixels.
    if (u_cutout() > 0.5) {
        let share = coverage * fx.globals.z;
        let dither = fract(52.9829189 * fract(dot(floor(in.clip.xy), vec2<f32>(0.06711056, 0.00583715))));
        if (share < 0.999 && share <= dither) {
            discard;
        }
        return vec4<f32>(glow(body), 1.0);
    }

    let alpha = mix(coverage, coverage * 0.82, deckle);
    return vec4<f32>(glow(body), clamp(alpha, 0.0, 1.0) * fx.globals.z);
}
