// The umbra (after threejs-vfx's UmbraMaterial.js): the moon's disc over Eclipse's sun. A dark
// body on a floor quad, a thin bright limb at its edge and, for a moment at second contact, a
// handful of beads of light strung round it.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::screen_uv;
import z3d_pack_spellbook::shaders::noise::hash11;
import z3d_pack_spellbook::shaders::common::glow;
import z3d_pack_spellbook::vfx::hook_fields::grade_picture;

const TAU: f32 = 6.283185307179586;

struct Vertex {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // In disc radii: 1 is the limb.
    @location(0) plane: vec2<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let q = vec2<f32>(v.position.x, v.position.z) * 2.0 * u_reach();
    o.plane = q;

    let here = u_centre() + vec3<f32>(q.x, 0.0, q.y) * u_radius() + vec3<f32>(0.0, floor_height(), 0.0);
    o.clip = view.clip_from_world * vec4<f32>(here, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let r = length(in.plane);

    // The body.
    let edge = clamp(u_edge(), 0.002, 0.9);
    let body = 1.0 - smoothstep(1.0 - edge, 1.0, r);

    // The limb: a thin line of light at the disc's edge.
    let band = max(u_rim_width(), 1e-3);
    let ring = exp(-pow((r - 1.0) / band, 2.0));

    // The beads: one to a cell round the limb, each off-centre and of its own brightness.
    let turn = atan2(in.plane.y, in.plane.x) / TAU + 0.5 + time() * u_bead_spin();
    let count = max(floor(u_bead_count() + 0.5), 1.0);
    let cell = turn * count;
    let index = floor(cell);
    let within = cell - index;
    let place = 0.5 + (hash11(index + u_seed()) - 0.5) * 0.6;
    let bright = mix(0.3, 1.0, hash11(index + 31.7 + u_seed()));
    let da = abs(within - place);
    var bead = exp(-pow(da / max(u_bead_size(), 1e-3), 2.0)) * bright;
    bead *= exp(-pow((r - 1.0) / max(u_bead_width(), 1e-3), 2.0));

    let lit = ring * u_rim() + bead * u_bead();

    var color = u_color_umbra() * clamp(u_shade(), 0.0, 1.0) * body;
    let gain = u_global_glow() * mix(0.7, 1.0, u_shader_intensity());
    color += (u_color_limb() * ring * u_rim() + u_color_bead() * bead * u_bead()) * gain;

    let alpha = clamp(body * u_opacity() + lit * 0.85, 0.0, 1.0) * u_fade();
    if (alpha < 0.003) {
        discard;
    }

    // Graded with the picture while the spell holds the grade hook.
    let shown = grade_picture(glow(clamp(color, vec3<f32>(0.0), vec3<f32>(64.0))), screen_uv(in.clip), u_grade_mix(), u_grade_vignette());
    return vec4<f32>(shown, alpha * fx.globals.z);
}
