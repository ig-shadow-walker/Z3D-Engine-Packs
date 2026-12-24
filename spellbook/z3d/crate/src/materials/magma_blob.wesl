// A lump of the pool in the air (the reference's MagmaBlobMaterial.js): raw melt at the muzzle
// that chills over its flight into black plates with glowing seams between them. The skin is the
// zero crossing of a signed noise in the blob's own space, its coverage closing with the flight.
//
// Per vertex: a Projectile body's inputs (see vfx/projectile.rs).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::noise::snoise;
import z3d_pack_spellbook::shaders::common::{glow, soft, light_dir};

struct Vertex {
    @location(0) position: vec3<f32>,
    // xyz: the vertex on the unit blob, w: the blob's seed.
    @location(2) local: vec4<f32>,
    // xyz: its normal in the world, w: the blob's flight (0 at the muzzle, 1 landed).
    @location(3) normal: vec4<f32>,
    // x: the birth flash.
    @location(4) life: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) local: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) seed: f32,
    @location(4) flight: f32,
    @location(5) flash: f32,
    @location(6) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.local = v.local.xyz;
    o.seed = v.local.w;
    o.normal = v.normal.xyz;
    o.flight = v.normal.w;
    o.flash = v.life.x;
    o.world = v.position + vec3<f32>(0.0, floor_height(), 0.0);
    o.view_depth = view_z(o.world);
    o.clip = view.clip_from_world * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let v = normalize(view.world_position - in.world);
    let facing = clamp(dot(n, v), 0.0, 1.0);

    // The skin: a signed field, the seam its zero crossing.
    let field = snoise(in.local * max(u_crack_scale(), 0.01) + in.seed * 37.0);
    let seam = 1.0 - smoothstep(0.0, max(u_crack_width(), 1e-3), abs(field));

    // Coverage closes over the flight.
    let chill = clamp(u_crust() * pow(clamp(in.flight, 0.0, 1.0), max(u_crust_grow(), 0.01)), 0.0, 1.0);
    let plate = chill * (1.0 - seam);

    // The melt.
    let rim = pow(1.0 - facing, max(u_rim_power(), 0.1));
    var melt = mix(u_color_hot(), u_color_melt(), rim);
    melt = mix(melt, u_color_seam(), seam * u_seam_glow() * chill);

    // Only the crust takes the key light.
    let ndl = clamp(dot(n, light_dir()), 0.0, 1.0);
    let crust = u_color_crust() * (u_ambient() + u_shade() * ndl);

    var colour = mix(melt, crust, plate);
    colour += u_color_melt() * (rim * u_rim() * (1.0 - plate));
    colour += u_color_hot() * (in.flash * u_flash_gain());
    colour *= u_glow() * u_global_glow();

    var alpha = u_opacity();
    alpha *= soft(in.clip, in.view_depth, u_soft_fade());
    if (alpha < 0.004) {
        discard;
    }
    return vec4<f32>(glow(colour), clamp(alpha, 0.0, 1.0) * fx.globals.z);
}
