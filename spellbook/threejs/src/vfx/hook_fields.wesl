// What the scene hooks publish, for shaders (after threejs-vfx's vfx/hookFields.js): how
// disrupted, how heavy, how aged and how lit a point is, and how the picture is graded. Shape
// shaders can't share numbers, so a shape that reads a hook has the hook's numbers among its own
// (`disrupt_region`, `disrupt_power`, `disrupt_shard`; `gravity_well`, `gravity_mix`; `key_dir`,
// `key_color`; `grade_mix`, `grade_vignette`), filled from the hooks, and passes them in here.
// Points are in the world: a position in cast space plus `floor_height()`. With nothing holding a
// hook its numbers leave everything as it is.

fn disrupt_hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// 0..1: how far inside the disrupted region a point is. region: centre and radius;
// power: drain, fracture, dim and the edge's softness.
fn disrupt_at(world: vec3<f32>, region: vec4<f32>, power: vec4<f32>) -> f32 {
    let r = region.w;
    if (r <= 0.0) {
        return 0.0;
    }
    let d = distance(world, region.xyz);
    let edge = clamp(power.w, 0.001, 1.0);
    return 1.0 - smoothstep(r * (1.0 - edge), r, d);
}

// A fragment's colour (rgb) and alpha (a) inside the region: drained of colour, dimmed, and
// broken into shards that drop out. k: `disrupt_at` at its vertex; cell: the fragment's pixel
// (`in.clip.xy`); shard.x: a shard's size in pixels.
fn disrupt_shade(colour: vec3<f32>, alpha: f32, k: f32, cell: vec2<f32>, power: vec4<f32>, shard: vec4<f32>) -> vec4<f32> {
    if (k <= 0.0) {
        return vec4<f32>(colour, alpha);
    }
    let drain = clamp(power.x * k, 0.0, 1.0);
    let luma = dot(colour, vec3<f32>(0.2126, 0.7152, 0.0722));
    var c = mix(colour, vec3<f32>(luma), drain);
    c *= 1.0 - clamp(power.z * k, 0.0, 0.95);
    let dice = disrupt_hash(floor(cell / max(shard.x, 1.0)));
    return vec4<f32>(c, alpha * step(clamp(power.y * k, 0.0, 1.0), dice));
}

// How strong gravity is at a point: 1 outside every well. well: centre and radius;
// blend: the scale inside, the scale outside and the edge's softness.
fn gravity_scale_at(world: vec3<f32>, well: vec4<f32>, blend: vec4<f32>) -> f32 {
    let r = well.w;
    if (r <= 0.0) {
        return 1.0;
    }
    let d = distance(world, well.xyz);
    let edge = clamp(blend.z, 0.001, 1.0);
    let k = 1.0 - smoothstep(r * (1.0 - edge), r, d);
    return mix(blend.y, blend.x, k);
}

// 0..1: how aged the ground is at a point (a disc on the floor, hollow inside `inner`).
// field: centre and radius; form: the edge's softness, the amount and the hollow's share.
fn age_field_at(world: vec3<f32>, field: vec4<f32>, form: vec4<f32>) -> f32 {
    let r = field.w;
    if (r <= 0.0) {
        return 0.0;
    }
    let d = length(world.xz - field.xz);
    let edge = clamp(form.x, 0.001, 1.0);
    let inner = clamp(form.z, 0.0, 0.999) * r;
    let rise = smoothstep(inner * (1.0 - edge), inner + 1e-3, d);
    let fall = 1.0 - smoothstep(r * (1.0 - edge), r, d);
    return rise * fall * clamp(form.y, 0.0, 1.0);
}

// Towards the sun for a shape that shades by it: the game's own (`own`, as `light_dir()`), or
// the borrowed one while a spell aims the key light (key_dir.w is 1 then).
fn key_light_dir(own: vec3<f32>, key_dir: vec4<f32>) -> vec3<f32> {
    return normalize(mix(own, key_dir.xyz, clamp(key_dir.w, 0.0, 1.0)));
}

// The sun's colour times strength under the key light hook (`own`: `fx.sun_color.rgb`).
fn key_light_color(own: vec3<f32>, key_color: vec4<f32>) -> vec3<f32> {
    return own * key_color.rgb;
}

// The grade hook (the reference's GradeShader grades the whole finished picture, effects
// included). grade: what saturation is multiplied by, what's added to temperature and to lift,
// and 1 while a spell holds the hook (else 0); vignette: the corners' darkening before and now.
// All are changes from the reference's own stage grade, so with nothing held a colour is left
// as it is. uv: the fragment's place on the screen (`screen_uv(in.clip)`).

// The reference's exposure (its settings.post.exposure).
const GRADE_EXPOSURE: f32 = 1.05;

fn grade_srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let low = c * 12.92;
    let high = 1.055 * pow(max(c, vec3<f32>(0.0031308)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3<f32>(0.0031308));
}

fn grade_srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((max(c, vec3<f32>(0.04045)) + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

// Light as the reference shows it, where its grading pass works: after its tone mapping
// (three.js's ACES filmic) and the sRGB encoding.
fn grade_to_shown(color: vec3<f32>) -> vec3<f32> {
    let aces_in = mat3x3<f32>(vec3<f32>(0.59719, 0.07600, 0.02840), vec3<f32>(0.35458, 0.90834, 0.13383), vec3<f32>(0.04823, 0.01566, 0.83777));
    let aces_out = mat3x3<f32>(vec3<f32>(1.60475, -0.10208, -0.00327), vec3<f32>(-0.53108, 1.10813, -0.07276), vec3<f32>(-0.07367, -0.00605, 1.07602));
    let v = aces_in * (max(color, vec3<f32>(0.0)) * (GRADE_EXPOSURE / 0.6));
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    return grade_srgb_encode(clamp(aces_out * (a / b), vec3<f32>(0.0), vec3<f32>(1.0)));
}

// Back from shown to light: `grade_to_shown` undone (exactly, where it didn't clip).
fn grade_from_shown(shown: vec3<f32>) -> vec3<f32> {
    let out_inv = mat3x3<f32>(vec3<f32>(0.643038, 0.059269, 0.005962), vec3<f32>(0.311187, 0.931436, 0.063929), vec3<f32>(0.045775, 0.009295, 0.930118));
    let in_inv = mat3x3<f32>(vec3<f32>(1.764741, -0.147028, -0.036337), vec3<f32>(-0.675778, 1.160252, -0.162436), vec3<f32>(-0.088963, -0.013224, 1.198773));
    // The tone curve's fit solved for its input (the root above zero), up to where it tops out.
    let v = min(out_inv * grade_srgb_decode(clamp(shown, vec3<f32>(0.0), vec3<f32>(1.0))), vec3<f32>(1.0));
    let qa = 1.0 - 0.983729 * v;
    let qb = 0.0245786 - 0.4329510 * v;
    let qc = -(0.000090537 + 0.238081 * v);
    let u = (-qb + sqrt(max(qb * qb - 4.0 * qa * qc, vec3<f32>(0.0)))) / (2.0 * qa);
    return max(in_inv * u * (0.6 / GRADE_EXPOSURE), vec3<f32>(0.0));
}

// The grade on a colour as shown, in the order of the reference's GradeShader: lift,
// saturation, temperature, vignette.
fn grade_shown(shown: vec3<f32>, uv: vec2<f32>, grade: vec4<f32>, vignette: vec4<f32>) -> vec3<f32> {
    var c = shown + vec3<f32>(grade.z);
    let luma = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c = mix(vec3<f32>(luma), c, grade.x);
    c.r += grade.y * 0.12;
    c.b -= grade.y * 0.12;
    let centered = uv - vec2<f32>(0.5);
    let corner = smoothstep(0.15, 0.72, dot(centered, centered) * 1.9);
    c *= (1.0 - vignette.y * corner) / max(1.0 - vignette.x * corner, 1e-3);
    return c;
}

// The grade on a colour of the picture (light, before the game's tone mapping): what the stage
// and an ordinarily blended effect's colour become.
fn grade_picture(color: vec3<f32>, uv: vec2<f32>, grade: vec4<f32>, vignette: vec4<f32>) -> vec3<f32> {
    if (grade.w <= 0.0) {
        return color;
    }
    return grade_from_shown(grade_shown(grade_to_shown(color), uv, grade, vignette));
}

// The grade on light an effect adds to the picture: graded as if over black, less what the
// grade makes of black, so where it adds nothing it still adds nothing.
fn grade_light(light: vec3<f32>, uv: vec2<f32>, grade: vec4<f32>, vignette: vec4<f32>) -> vec3<f32> {
    if (grade.w <= 0.0) {
        return light;
    }
    let black = grade_picture(vec3<f32>(0.0), uv, grade, vignette);
    return max(grade_picture(light, uv, grade, vignette) - black, vec3<f32>(0.0));
}
