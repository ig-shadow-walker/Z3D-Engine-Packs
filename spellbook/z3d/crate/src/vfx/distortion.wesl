// Refraction emitters (after threejs-vfx's vfx/Distortion.js): a quad, or a hull, that shifts
// the scene seen through it. Five kinds, picked by u_mode():
//   0 HEAT    shimmer rising off something hot, strongest at its base
//   1 LENS    a gravity well: the shift goes as 1/r² inside a falloff
//   2 SHOCK   a travelling ring of compression then rarefaction, up to four fronts
//   3 BLADE   a razor-thin plane, strongest seen edge-on, with a hairline at its cutting edge
//   4 REFRACT a hull that bends what is behind it along its own normal
//
// The reference writes a direction, a magnitude and a coverage into an offset buffer that a
// later pass resamples the frame by. Here the frame behind the shape is read directly, so the
// emitter's maths and that pass's decode both happen in this fragment stage.
//
// Magnitudes are fractions of the screen's width, not metres. A quad is built here from
// u_anchor(), two world axes (u_facing(): 0 facing the camera, 1 upright, 2 flat on the floor,
// 3 the axes given) and u_size() in metres. A hull (u_hull() is 1) is the mesh itself, placed by
// the matrix in u_hull_c0..3, with its normals in the mesh's first extra attribute.

import bevy_pbr::render::mesh_view_bindings::view;
import z3d_engine::vfx::fx::{fx, time, floor_height};
import z3d_engine::vfx::scene::{scene_color, screen_uv, view_z};
import z3d_pack_spellbook::shaders::noise::fbm3;
import z3d_pack_spellbook::shaders::common::soft;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    // A hull's normal (unread for a quad).
    @location(2) normal: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // In cast space (the floor at 0), as the reference's noise reads it.
    @location(0) world: vec3<f32>,
    @location(1) uv: vec2<f32>,
    // Metres from the anchor, in the emitter's plane.
    @location(2) local: vec2<f32>,
    // The surface's normal, in the world.
    @location(3) normal: vec3<f32>,
    // Metres in front of the camera.
    @location(4) view_depth: f32,
}

// The emitter's local +X in the world.
fn distort_axis_x() -> vec3<f32> {
    if (u_hull() > 0.5) {
        return normalize(u_hull_c0());
    }
    let facing = u_facing();
    if (facing < 0.5) {
        // The view matrix's rows are the camera's basis in the world.
        return vec3<f32>(view.view_from_world[0][0], view.view_from_world[1][0], view.view_from_world[2][0]);
    }
    if (facing < 1.5) {
        // Heat rises along the world's up whatever the camera does; only the column's roll
        // follows the eye.
        let cam_right = vec3<f32>(view.view_from_world[0][0], view.view_from_world[1][0], view.view_from_world[2][0]);
        let up = vec3<f32>(0.0, 1.0, 0.0);
        let planar = cam_right - up * dot(cam_right, up);
        if (length(planar) > 1e-4) {
            return normalize(planar);
        }
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    if (facing < 2.5) {
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    return u_axis_x();
}

// The emitter's local +Y in the world.
fn distort_axis_y() -> vec3<f32> {
    if (u_hull() > 0.5) {
        return normalize(u_hull_c1());
    }
    let facing = u_facing();
    if (facing < 0.5) {
        return vec3<f32>(view.view_from_world[0][1], view.view_from_world[1][1], view.view_from_world[2][1]);
    }
    if (facing < 1.5) {
        return vec3<f32>(0.0, 1.0, 0.0);
    }
    if (facing < 2.5) {
        return vec3<f32>(0.0, 0.0, 1.0);
    }
    return u_axis_y();
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    o.uv = v.uv;
    let ax = distort_axis_x();
    let ay = distort_axis_y();
    var world: vec3<f32>;
    if (u_hull() > 0.5) {
        // A real mesh with real normals, placed by its own matrix.
        world = u_hull_c0() * v.position.x + u_hull_c1() * v.position.y + u_hull_c2() * v.position.z + u_hull_c3();
        o.local = v.position.xy;
        o.normal = normalize(u_hull_c0() * v.normal.x + u_hull_c1() * v.normal.y + u_hull_c2() * v.normal.z);
    } else {
        let ext = (v.uv - u_pivot()) * u_size();
        world = u_anchor() + ax * ext.x + ay * ext.y;
        o.local = ext;
        o.normal = normalize(cross(ax, ay));
    }
    o.world = world;
    let lifted = world + vec3<f32>(0.0, floor_height(), 0.0);
    o.view_depth = view_z(lifted);
    o.clip = view.clip_from_world * vec4<f32>(lifted, 1.0);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let screen = screen_uv(in.clip);
    let ndc = vec2<f32>(screen.x * 2.0 - 1.0, 1.0 - screen.y * 2.0);

    // The anchor and its two unit axes on the screen. They are the same for every fragment, so
    // the offset from the anchor is exact everywhere on the quad.
    let ax = distort_axis_x();
    let ay = distort_axis_y();
    let anchor = u_anchor() + vec3<f32>(0.0, floor_height(), 0.0);
    let c0 = view.clip_from_world * vec4<f32>(anchor, 1.0);
    let cx = view.clip_from_world * vec4<f32>(anchor + ax, 1.0);
    let cy = view.clip_from_world * vec4<f32>(anchor + ay, 1.0);
    // 0 when the anchor is behind the eye.
    let on_screen = step(0.001, c0.w);
    let centre = c0.xy / max(c0.w, 0.001);
    // The screen image of one metre along each axis.
    let ax_s = (cx.xy / max(cx.w, 0.001) - centre) * 0.5;
    let ay_s = (cy.xy / max(cy.w, 0.001) - centre) * 0.5;

    let from_centre = (ndc - centre) * 0.5;
    let screen_r = length(from_centre);
    var radial = vec2<f32>(1.0, 0.0);
    if (screen_r > 1e-5) {
        radial = from_centre / screen_r;
    }

    // The surface's normal as the camera sees it.
    let normal_v = normalize((view.view_from_world * vec4<f32>(in.normal, 0.0)).xyz);

    var dir = vec2<f32>(0.0);
    var mag = 0.0;
    var mask = 1.0;
    let mode = u_mode();

    if (mode < 0.5) {
        // HEAT. The noise is sampled in the world and scrolled down through it, so the shimmer
        // climbs a column that stands still when the camera orbits. The column widens with
        // height and is biased hard towards its base.
        let h = in.uv.y;
        let half_w = 0.5 * (1.0 + u_spread() * h);
        let lateral = (in.uv.x - 0.5) / max(half_w, 1e-3);
        mask = (1.0 - smoothstep(0.5, 1.0, abs(lateral))) * (1.0 - smoothstep(0.35, 1.0, h));

        let np = vec3<f32>(in.world.xz * u_frequency(), in.world.y * u_frequency() * 0.55 - time() * u_speed() * u_frequency() + u_seed());
        let wob = vec2<f32>(fbm3(np), fbm3(np + vec3<f32>(31.7, 11.3, 5.9)) * u_vertical());

        // Its direction from the plane's image on the screen, its size from the slider.
        let screen_off = wob.x * ax_s + wob.y * ay_s;
        let sl = length(screen_off);
        if (sl > 1e-7) {
            dir = screen_off / sl;
        }
        mag = u_strength() * min(length(wob), 1.5);
        mag *= pow(max(1.0 - h, 1e-4), u_source_bias());
        mag *= 1.0 + u_flicker() * sin(time() * 7.3 + in.world.y * 2.1 + u_seed() * 6.0);
    } else if (mode < 1.5) {
        // LENS. 1/r² in the emitter's own plane, in metres, so the well keeps its size as the
        // camera moves. The core clamps the middle to a finite smear; the fold guard stops an
        // inward-sampling lens from running the image through the centre and flipping it.
        let rm = length(in.local);
        let rn = rm / max(u_radius(), 1e-3);
        mask = 1.0 - smoothstep(u_window(), 1.0, rn);

        let denom = max(rn * rn, u_core() * u_core());
        mag = min(u_strength() / denom, u_max_offset());

        let tangent = vec2<f32>(-radial.y, radial.x);
        dir = normalize(radial + tangent * u_swirl());
        if (u_invert() > 0.5) {
            dir = -dir;
        }

        let inward = max(-dot(dir, radial), 1e-3);
        let fold_limit = screen_r * 0.98 / max(u_post_scale() * inward, 1e-4);
        mag = mix(min(mag, fold_limit), mag, clamp(u_fold(), 0.0, 1.0));
    } else if (mode < 2.5) {
        // SHOCK. The profile is a Gaussian's derivative, d·exp(0.5 − d²): compression just
        // inside the front, rarefaction just outside, crossing zero exactly on it.
        let rm = length(in.local);
        let rn = rm / max(u_radius(), 1e-3);
        mask = 1.0 - smoothstep(u_window(), 1.0, rn);

        var acc = 0.0;
        for (var i = 0; i < 4; i++) {
            if (f32(i) >= u_rings()) {
                break;
            }
            let r0 = u_wave() - f32(i) * u_ring_gap();
            if (r0 <= 0.0) {
                continue;
            }
            let d = (rm - r0) / max(u_thickness(), 1e-3);
            let g = d * exp(0.5 - d * d);
            var lobe = u_rarefaction();
            if (g < 0.0) {
                lobe = u_compression();
            }
            acc += g * lobe / (1.0 + f32(i) * u_ring_decay());
        }

        mag = min(abs(u_strength() * acc), u_max_offset());
        dir = radial;
        if (acc < 0.0) {
            dir = -radial;
        }
    } else if (mode < 3.5) {
        // BLADE. A thin slab shifts what is behind it along its own normal, more the further
        // the view runs along it. It is drawn further along its length as it cuts (not scaled),
        // so the wake it has opened stays where it was.
        let along = in.uv.x;
        // 0 at the cutting edge, 1 at the trailing edge.
        let across = 1.0 - in.uv.y;

        mask = smoothstep(0.0, 0.05, along) * (1.0 - smoothstep(u_cut() - 0.06, u_cut() + 0.01, along));
        mask *= 1.0 - smoothstep(u_wake() * 0.55, u_wake(), across);

        var n_screen = normal_v.xy;
        let rp = vec3<f32>(in.world.xz * u_ripple_scale(), in.world.y * u_ripple_scale() - time() * u_ripple_speed());
        n_screen += vec2<f32>(fbm3(rp), fbm3(rp + vec3<f32>(7.3, 19.7, 2.9))) * u_ripple();

        let nl = length(n_screen);
        if (nl > 1e-6) {
            dir = n_screen / nl;
        }

        let graze = pow(clamp(1.0 - abs(normal_v.z), 0.0, 1.0), u_grazing());
        let hairline = exp(-across / max(u_edge(), 1e-3));
        mag = u_strength() * graze * (1.0 + u_edge_gain() * hairline);
    } else {
        // REFRACT. The normal in view space is the direction the bent ray leaves in on the
        // screen, weighted by a rim term so the silhouette bends hardest. A power of 0 makes
        // the hull a flat pane.
        var hn = normal_v;
        if (dot(in.normal, view.world_position - (in.world + vec3<f32>(0.0, floor_height(), 0.0))) < 0.0) {
            hn = -normal_v;
        }

        let wp = vec3<f32>(in.world.xz * u_ripple_scale(), in.world.y * u_ripple_scale() - time() * u_ripple_speed());
        let raw = hn.xy + vec2<f32>(fbm3(wp), fbm3(wp + vec3<f32>(23.1, 4.7, 17.5))) * u_ripple();

        let rl = length(raw);
        if (rl > 1e-6) {
            dir = raw / rl;
        }

        let rim = pow(clamp(1.0 - abs(hn.z), 0.0, 1.0), u_power());
        mag = u_strength() * rim * min(rl, 2.0);
    }

    // Opaque things in front cut the emitter, feathered over u_depth_fade() metres.
    let occluded = soft(in.clip, in.view_depth, u_depth_fade());
    mask *= mix(1.0, occluded, clamp(u_depth_reject(), 0.0, 1.0));

    mag *= mix(1.0, clamp(u_perspective_ref() / max(in.view_depth, 0.05), 0.0, 4.0), u_perspective());
    mag = clamp(mag * u_shader_intensity(), 0.0, 8.0);

    let alpha = clamp(mask * u_opacity(), 0.0, 1.0) * on_screen;
    if (alpha * mag < 0.0004) {
        discard;
    }

    // What the reference's distortion pass does with its buffer: the encoded direction and the
    // magnitude each arrive weighted by the coverage, over a buffer cleared to zero, so where
    // the coverage is partial the offset also leans down and left by (1 - coverage).
    if (alpha < 0.002 || mag * alpha < 0.0005) {
        discard;
    }
    let encoded = (clamp(dir, vec2<f32>(-1.0), vec2<f32>(1.0)) * 0.5 + 0.5) * alpha;
    var offset = (encoded - 0.5) * 2.0 * (mag * alpha * u_post_scale());

    // Faded out against the frame's border, so nothing smears along the screen's edge.
    let border = min(screen, vec2<f32>(1.0) - screen);
    offset *= smoothstep(0.0, 0.03, min(border.x, border.y));

    // (The screen's y runs down here, the offset's up.)
    let uv = clamp(screen + vec2<f32>(offset.x, -offset.y), vec2<f32>(0.0), vec2<f32>(1.0));
    // Covers the scene only where it moves it (whole from a third of a pixel), so the quad's
    // untouched parts leave what is drawn behind them alone.
    let cover = clamp(length(offset * view.viewport.zw) * 3.0, 0.0, 1.0);
    return vec4<f32>(scene_color(uv) * cover, cover);
}
