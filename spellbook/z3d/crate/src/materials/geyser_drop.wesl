// One drop of the geyser's column on its way back down (the reference's GeyserDropMaterial.js).
// A drop is a lens: the view ray bent on the way in and dotted with the key light puts the hot
// spot on the far side. The froth (air in the water) clears as the drop falls.
//
// Per vertex: a Projectile body's inputs (see vfx/projectile.rs).

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, floor_height};
import z3d_engine::vfx::scene::view_z;
import z3d_pack_spellbook::shaders::common::{glow, soft, light_dir};

struct Vertex {
    @location(0) position: vec3<f32>,
    // xyz: the vertex on the unit drop, w: the drop's seed.
    @location(2) local: vec4<f32>,
    // xyz: its normal in the world, w: the drop's flight (0 torn off, 1 landed).
    @location(3) normal: vec4<f32>,
    // x: the birth flash.
    @location(4) life: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) seed: f32,
    @location(3) flight: f32,
    @location(4) flash: f32,
    @location(5) view_depth: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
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
    let l = light_dir();
    let facing = clamp(dot(n, v), 0.0, 1.0);

    // The lens: where the bent view ray points at the key light is the hot spot.
    let bent = refract(-v, n, 1.0 / max(u_ior(), 1.001));
    // Total internal reflection gives a zero vector.
    var spot = 0.0;
    if (dot(bent, bent) > 1e-6) {
        spot = pow(clamp(dot(normalize(bent), l), 0.0, 1.0), max(u_spot_power(), 1.0)) * u_spot();
    }

    let rim = pow(1.0 - facing, max(u_rim_power(), 0.1));

    // The air comes out of it as it falls.
    let froth = u_froth() * (1.0 - pow(clamp(in.flight, 0.0, 1.0), max(u_froth_fade(), 0.05)));
    let ndl = clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0);

    var body = mix(u_color_clear(), u_color_froth(), clamp(froth, 0.0, 1.0));
    body *= u_ambient() + u_shade() * ndl;

    var colour = body;
    colour += u_color_spot() * spot;
    colour += u_color_rim() * rim * u_rim();
    colour += u_color_froth() * (in.flash * u_flash_gain());
    colour *= u_glow() * u_global_glow();

    // Clear water hides almost nothing face on: the froth and the silhouette are what show.
    var alpha = u_opacity() * clamp(0.2 + 0.55 * froth + 0.8 * rim + spot * 0.4, 0.0, 1.0);
    alpha *= soft(in.clip, in.view_depth, max(u_soft_fade(), 1e-3));
    if (alpha < 0.004) {
        discard;
    }
    return vec4<f32>(glow(colour), clamp(alpha, 0.0, 1.0) * fx.globals.z);
}
