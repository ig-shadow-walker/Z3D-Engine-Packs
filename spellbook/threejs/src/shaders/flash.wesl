// The spells' screen flash (after threejs-vfx's GradeShader): the frame mixed towards the flash's
// colour, at most three quarters of the way (in display values). One triangle over the screen, in front of everything.

import z3d_engine::vfx::fx::fx;
import z3d_pack_spellbook::shaders::common::glow;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(2) a: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    // Just inside the near plane (depth runs 1 near to 0 far).
    o.clip = vec4<f32>(v.position.xy, 0.999, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // The reference mixes the flash in after tone mapping, in display values, and its colour's
    // numbers are used there as they are. This is drawn before tone mapping, in light: the
    // colour is taken to light, and the mix is lowered so a dark or a mid-bright frame comes
    // out as the reference's (a display-space mix of a is about a light-space mix of a^1.6).
    let a = clamp(u_strength(), 0.0, 1.0) * 0.75;
    let colour = pow(max(u_color(), vec3<f32>(0.0)), vec3<f32>(2.2));
    return vec4<f32>(glow(colour), pow(a, 1.6));
}
