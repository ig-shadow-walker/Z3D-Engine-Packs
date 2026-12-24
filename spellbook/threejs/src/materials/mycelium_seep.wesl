// The mycelium seep (after threejs-vfx's MyceliumSeepMaterial.js): light arriving from under the
// floor. A buried hyphal network gives a radiance, and that radiance only gets out where the stone
// lets it: through the mortar courses (a level set of the reference floor's own macro field,
// measured in metres by its gradient) and the open pores, and never through polished patches.
// Depth blurs, dims and parallaxes the buried strands. One additive floor quad.
//
// Per vertex: the unit quad's position (x across, z downrange). The quad is centred on the
// middle of the mat (`centre`, cast space), turned by `yaw` and `quad_size` metres big.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::{scene_view_z, view_z};
import z3d_pack_spellbook::shaders::noise::{hash11, hash21, snoise01, fbm3};
import z3d_pack_spellbook::shaders::common::{glow, light_dir};
import z3d_pack_spellbook::vfx::hook_fields::{disrupt_at, disrupt_shade};

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Metres in the lane's frame: x across, y downrange from the quad's middle.
    @location(0) p: vec2<f32>,
    // World metres on the floor (x, z): the stone fields are sampled here.
    @location(1) world_xz: vec2<f32>,
    // Towards the sun, and towards the camera, in the quad's frame.
    @location(2) light: vec3<f32>,
    @location(3) eye: vec3<f32>,
    // Towards the camera in the world, for the crevice term.
    @location(4) eye_world: vec3<f32>,
    @location(5) view_depth: f32,
    // The disruption field here (scene hooks).
    @location(6) disrupt: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let c = cos(u_yaw());
    let s = sin(u_yaw());
    let ax = vec3<f32>(c, 0.0, -s);
    let ay = vec3<f32>(0.0, 1.0, 0.0);
    let az = vec3<f32>(s, 0.0, c);
    let local = vec2<f32>(v.position.x, v.position.z) * u_quad_size();
    let world = u_centre() + ax * local.x + az * local.y + vec3<f32>(0.0, floor_height(), 0.0);

    var o: Out;
    o.p = local;
    o.world_xz = world.xz;
    let l = light_dir();
    o.light = normalize(vec3<f32>(dot(l, ax), dot(l, ay), dot(l, az)));
    let to_camera = view.world_position - world;
    o.eye_world = normalize(to_camera);
    o.eye = normalize(vec3<f32>(dot(to_camera, ax), dot(to_camera, ay), dot(to_camera, az)));
    o.disrupt = disrupt_at(world, u_disrupt_region(), u_disrupt_power());
    o.view_depth = view_z(world);
    o.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return o;
}

// GLSL's smoothstep, edges either way round.
fn ms_ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// Voronoi reporting the distance to the cell wall (half the F1/F2 gap), because the hyphae are
// the walls of the partition, not its sites. x: the wall distance, y: the nearest cell's id.
fn myc_wall(pt: vec2<f32>, jitter: f32) -> vec2<f32> {
    let n = floor(pt);
    let f = fract(pt);
    var d1 = 8.0;
    var d2 = 8.0;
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
                id = hash11(dot(n + g, vec2<f32>(31.7, 57.1)));
            } else if (d < d2) {
                d2 = d;
            }
        }
    }
    return vec2<f32>(0.5 * (sqrt(d2) - sqrt(d1)), id);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let p = in.p;

    // Metres per pixel, taken before the first discard.
    let pd = fwidth(p);
    let px = max(max(pd.x, pd.y), 1e-5);

    // Metres downrange of the caster and sideways off the spine.
    let dz = p.y + u_length() * 0.5;
    let dx = p.x;

    // The footprint, warped in the plane.
    let warped = p + vec2<f32>(
        fbm3(vec3<f32>(p * u_ragged_scale(), u_seed())),
        fbm3(vec3<f32>(p.yx * u_ragged_scale(), u_seed() + 5.0))
    ) * u_warp();
    let lobe = fbm3(vec3<f32>(warped * u_ragged_scale(), u_seed() + 11.0));

    let edge = max(u_edge(), 1e-3);
    let along = clamp(dz / max(u_length(), 0.01), 0.0, 1.0);
    let half_w = max(u_half_width() * (1.0 - clamp(u_taper(), 0.0, 1.0) * along), 0.02);
    let rim = half_w + lobe * u_ragged();
    let band = ms_ss(rim, rim - edge, abs(dx));

    let front = u_grow() * (u_length() + u_edge()) + lobe * u_ragged();
    let head = ms_ss(front, front - edge, dz);
    // The die-back runs from the caster outward.
    let heel = -u_back() + u_retreat() * (u_length() + u_back()) + lobe * u_ragged();
    let tail = ms_ss(heel - edge, heel, dz);

    let cover = band * head * tail;
    if (cover < 0.002) {
        discard;
    }

    // The floor's own detail: the reference floor's expressions, at its frequencies and phases.
    let wp = vec3<f32>(in.world_xz.x, 0.0, in.world_xz.y);

    let macro_v = fbm3(wp * 0.018);
    let step2 = max(u_stone_step(), 0.01);
    let macro_x = fbm3((wp + vec3<f32>(step2, 0.0, 0.0)) * 0.018);
    let macro_z = fbm3((wp + vec3<f32>(0.0, 0.0, step2)) * 0.018);

    // Field units per metre: the contour distance divided by it is in metres.
    let grad = vec2<f32>(macro_x - macro_v, macro_z - macro_v) / step2;
    let slope = max(length(grad), 1e-4);
    let seam_metres = abs(macro_v - u_seam_level()) / slope;
    let seam = 1.0 - ms_ss(u_seam_width() * 0.5, u_seam_width() * 0.5 + px * 1.5, seam_metres);

    // The floor's sheen patches: polished stone is closed stone.
    let polish = ms_ss(0.3, 0.85, fbm3(wp * 0.06 + 3.0) * 0.5 + 0.5);

    // The pores, re-synthesised, biased by the floor's procedural grain.
    let grain = snoise01(wp * 0.7);
    let pore = ms_ss(u_pore_cut(), 1.0, snoise01(wp * u_pore_pitch()) * (0.65 + 0.35 * grain));

    var openness = seam * u_seam_weight() + pore * u_pore_weight();
    openness *= 1.0 - clamp(u_polish_seal(), 0.0, 1.0) * polish;
    openness = clamp(max(openness, u_bleed()), 0.0, 1.0);

    // The buried network.
    let burial = mix(u_depth_min(), u_depth_max(), snoise01(vec3<f32>(in.world_xz.x, u_seed(), in.world_xz.y) * u_depth_pitch()));

    let eye = normalize(in.eye);
    // Seen through a crack, a strand `burial` metres down sits burial * tan(theta) away from it.
    let lane = vec2<f32>(dx, dz) - vec2<f32>(eye.x, eye.z) * (burial * u_parallax() / max(eye.y, 0.2));

    let cell_size = max(u_cell(), 0.03);
    let web = vec2<f32>(lane.x / max(u_stretch(), 0.05), lane.y) / cell_size + u_seed();

    let jitter = clamp(u_jitter(), 0.0, 1.0);
    let w1 = myc_wall(web, jitter);
    let id = w1.y;
    let strand = w1.x * cell_size;

    let fine = max(u_branch_scale(), 1.0);
    let w2 = myc_wall(web * fine + 7.31, jitter);
    let strand2 = w2.x * cell_size / fine;

    // Depth blurs: one Gaussian whose width grows with the burial depth.
    let sigma = max(u_core() + burial * u_spread(), 0.002);
    let inv2 = 1.0 / (2.0 * sigma * sigma);
    var lit = exp(-strand * strand * inv2);
    lit = max(lit, exp(-strand2 * strand2 * inv2) * clamp(u_branch(), 0.0, 1.0));
    lit *= exp(-burial * max(u_absorb(), 0.0));

    // Nutrient pulses, running outward from the caster.
    let phase = fract((dz - time() * u_pulse_speed()) / max(u_pulse_spacing(), 0.05) + id);
    let pulse = pow(1.0 - phase, max(u_pulse_sharp(), 1.0));

    // A crack is a slot: looking along it you see its wall (elevation), and its two walls face
    // the viewer differently (facing).
    let seam_across = grad / slope;
    let view_flat = normalize(vec2<f32>(in.eye_world.x, in.eye_world.z) + 1e-5);
    let facing = dot(seam_across, view_flat);
    let elevation = clamp(in.eye_world.y, 0.0, 1.0);
    let slotted = mix(1.0, elevation * (0.55 + 0.45 * facing), clamp(u_seam_relief(), 0.0, 1.0));

    // Assemble.
    let deepness = clamp((burial - u_depth_min()) / max(u_depth_max() - u_depth_min(), 1e-3), 0.0, 1.0);
    var color = mix(u_color_shallow(), u_color_deep(), deepness);
    color += u_color_pulse() * (pulse * u_pulse_gain());
    color += u_color_seam() * (seam * u_seam_glow());
    color *= u_emissive();

    // A fragment facing away from the key sits in the floor's own shadow and reads brighter.
    color *= 1.0 + 0.12 * (1.0 - max(in.light.y, 0.0));

    var alpha = cover * openness * lit * slotted * u_fade() * u_opacity();

    alpha *= ms_ss(-max(u_depth_fade(), 1e-3), 0.0, scene_view_z(in.clip) - in.view_depth);

    if (alpha < 0.004) {
        discard;
    }
    color *= u_global_glow();

    // The disruption field: drained, dimmed and shattered.
    let shaded = disrupt_shade(color, alpha, in.disrupt, in.clip.xy, u_disrupt_power(), u_disrupt_shard());

    return vec4<f32>(glow(shaded.rgb) * clamp(shaded.a, 0.0, 1.0) * fx.globals.z, 0.0);
}
