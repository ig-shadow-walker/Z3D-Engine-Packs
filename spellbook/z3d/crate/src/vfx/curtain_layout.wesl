// Where a curtain's sheets stand (`z3d_pack_spellbook::vfx::curtain_layout`, after the layout
// chunk of threejs-vfx's Curtain.js): written once for the sheets and for the floor under them,
// so a pool on the floor can't drift out from under its sheet.

const CURTAIN_TAU: f32 = 6.283185307179586;

// Where sheet `slot` stands and which way it runs, in metres: the columns are its centre, the
// direction along it, and its normal. `dice` is (disc radius, disc angle, bearing, jitter along),
// all 0..1; `jitter_across` a fifth roll. `kind`: 0 a rank along axis_x, 1 a ring, 2 scattered
// over a disc.
fn sheet_frame(slot: f32, dice: vec4<f32>, jitter_across: f32, anchor: vec3<f32>, axis_x: vec3<f32>, axis_y: vec3<f32>, axis_z: vec3<f32>, kind: f32, count: f32, spacing: f32, radius: f32, scatter: f32) -> mat3x3<f32> {
    let n = max(count, 1.0);
    var centre: vec3<f32>;
    var along: vec3<f32>;
    var norm: vec3<f32>;

    if (kind > 0.5 && kind < 1.5) {
        let a = (slot + 0.5) / n * CURTAIN_TAU;
        let dir = axis_x * cos(a) + axis_z * sin(a);
        centre = anchor + dir * radius;
        along = -axis_x * sin(a) + axis_z * cos(a);
        norm = dir;
    } else if (kind >= 1.5) {
        // The square root spreads a uniform roll evenly over the disc.
        let rr = radius * sqrt(clamp(dice.x, 0.0, 1.0));
        let aa = dice.y * CURTAIN_TAU;
        centre = anchor + (axis_x * cos(aa) + axis_z * sin(aa)) * rr;
        let b = dice.z * CURTAIN_TAU;
        along = axis_x * cos(b) + axis_z * sin(b);
        norm = normalize(cross(along, axis_y) + vec3<f32>(1e-5));
    } else {
        centre = anchor + axis_x * ((slot - (n - 1.0) * 0.5) * spacing);
        along = axis_x;
        norm = axis_z;
    }

    // A little slop off the nominal place, so a rank of sheets doesn't read as a fence.
    centre += (along * (dice.w - 0.5) + norm * (jitter_across - 0.5)) * scatter * 2.0;
    return mat3x3<f32>(centre, along, norm);
}
