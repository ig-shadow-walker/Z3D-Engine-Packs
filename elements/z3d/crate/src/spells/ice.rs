//! Ice (after Ultra Elements' ice.js). Glacial Spike: a faceted crystal grows at the focus behind a
//! glowing front, cold mist sinks off it and motes stream in; it flies as a refracting shard
//! shedding mist and chips, and lands as a frost nova: shard debris, a ring of ice spikes, frost
//! crawling out over the floor, a nova shock and hoarfrost ring, cold mist, frozen targets. Ice
//! Wall: a frost line races along the floor and a curved, staggered row of big ice spikes erupts
//! across the caster-target line.

use bevy::asset::RenderAssetUsages;
use bevy::asset::embedded_asset;
use bevy::mesh::PrimitiveTopology;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::spikes::{Spike, SpikeMaterial};
use z3d_engine::vfx::trails::TrailId;
use z3d_engine::vfx::{Emitter, FxBlend, ParticlePool, Shape, ShapeDesc, ShapeId};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

/// The shard's shader (vertex and fragment).
pub const SHARD_SHADER: &str = "embedded://z3d_pack_elements/spells/ice_shard.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "ice_shard.wesl");
}

const MAX_SHARDS: usize = 3;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The original's little LCG (shard shapes are the same for the same seed).
struct Lcg(u32);

impl Lcg {
    fn new(seed: u32) -> Lcg {
        Lcg(if seed == 0 { 1 } else { seed })
    }
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0 as f32 / 4_294_967_296.0
    }
}

struct Crystal {
    base: Vec3,
    axis: Vec3,
    len: f32,
    start: f32,
}

#[derive(Default)]
struct ShardBuilder {
    pos: Vec<[f32; 3]>,
    grow_a: Vec<[f32; 4]>,
    grow_b: Vec<[f32; 4]>,
    edge: Vec<[f32; 4]>,
}

impl ShardBuilder {
    // fk: the edge opposite vertex k is a crystal edge
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, cr: &Crystal, f: [bool; 3]) {
        self.pos.extend([a.to_array(), b.to_array(), c.to_array()]);
        let area2 = (b - a).cross(c - a).length();
        let h = [area2 / (b - c).length().max(1e-6), area2 / (a - c).length().max(1e-6), area2 / (a - b).length().max(1e-6)];
        let off = f.map(|x| if x { 0.0 } else { 8.0 });
        for v in 0..3 {
            self.edge.push([
                if v == 0 { h[0] } else { 0.0 } + off[0],
                if v == 1 { h[1] } else { 0.0 } + off[1],
                if v == 2 { h[2] } else { 0.0 } + off[2],
                0.0,
            ]);
            self.grow_a.push([cr.base.x, cr.base.y, cr.base.z, cr.len]);
            self.grow_b.push([cr.axis.x, cr.axis.y, cr.axis.z, cr.start]);
        }
    }

    // rings: [height along the axis, radius]; back: close the base with a point
    #[allow(clippy::too_many_arguments)]
    fn crystal(&mut self, rand: &mut Lcg, base: Vec3, axis: Vec3, rings: &[[f32; 2]], tip: f32, start: f32, back: bool) {
        let s = Vec3::new(rand.next() - 0.5, rand.next() - 0.5, rand.next() - 0.5).cross(axis).normalize();
        let u = axis.cross(s);
        let tw = rand.next() * std::f32::consts::TAU;
        let r: Vec<[Vec3; 6]> = rings
            .iter()
            .map(|&[hh, rr]| {
                let mut ring = [Vec3::ZERO; 6];
                for (k, point) in ring.iter_mut().enumerate() {
                    let t = tw + k as f32 * std::f32::consts::FRAC_PI_3 + (rand.next() - 0.5) * 0.1;
                    let radius = rr * (0.92 + rand.next() * 0.16);
                    *point = base + axis * hh + s * (t.cos() * radius) + u * (t.sin() * radius);
                }
                ring
            })
            .collect();
        let cr = Crystal { base, axis, len: tip, start };
        let last = r.len() - 1;
        for i in 0..last {
            let (a, b) = (r[i], r[i + 1]);
            let (ring_a, ring_b) = (i == 0, i + 1 == last);
            for k in 0..6 {
                let j = (k + 1) % 6;
                self.tri(a[k], a[j], b[j], &cr, [true, false, ring_a]);
                self.tri(a[k], b[j], b[k], &cr, [ring_b, true, false]);
            }
        }
        let apex = base + axis * tip;
        for k in 0..6 {
            self.tri(r[last][k], r[last][(k + 1) % 6], apex, &cr, [true; 3]);
        }
        if back {
            for k in 0..6 {
                self.tri(base, r[0][(k + 1) % 6], r[0][k], &cr, [true; 3]);
            }
        }
    }
}

/// The glacial spike: a main hexagonal crystal along +z (back at z = -1, tip at the origin, so
/// the shape's position is the tip) and 7 small crystals sprouting off its back half.
pub fn shard_mesh(seed: u32) -> Mesh {
    let mut rand = Lcg::new(seed);
    let mut b = ShardBuilder::default();
    let z = Vec3::Z;
    b.crystal(&mut rand, Vec3::new(0.0, 0.0, -1.0), z, &[[0.1, 0.06], [0.28, 0.095], [0.48, 0.1], [0.66, 0.085], [0.8, 0.06]], 1.0, 0.0, true);
    for i in 0..7 {
        let phi = (i as f32 / 7.0) * std::f32::consts::TAU + rand.next() * 0.6;
        let radial = Vec3::new(phi.cos(), phi.sin(), 0.0);
        let fwd = i % 3 == 2;
        let axis = (radial * if fwd { 0.4 } else { 0.8 } + Vec3::new(0.0, 0.0, if fwd { 0.9 } else { -0.35 - rand.next() * 0.4 })).normalize();
        let base = (radial * 0.04).with_z(-0.92 + rand.next() * 0.38);
        let w = 0.022 + rand.next() * 0.024;
        let l = if fwd { 0.22 } else { 0.1 } + rand.next() * 0.12;
        let tip = l + w * (1.3 + rand.next() * 0.9);
        let start = 0.3 + rand.next() * 0.4;
        b.crystal(&mut rand, base, axis, &[[0.0, w * 1.1], [l, w]], tip, start, false);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, b.pos);
    mesh.insert_attribute(ATTRIBUTE_FX[0], b.grow_a);
    mesh.insert_attribute(ATTRIBUTE_FX[1], b.grow_b);
    mesh.insert_attribute(ATTRIBUTE_FX[2], b.edge);
    mesh
}

/// The emitters each cast works on (its own copy keeps its rates' fractions).
#[derive(Clone)]
pub struct Emitters {
    mist: Emitter,
    trail_mist: Emitter,
    nova_mist: Emitter,
    line_mist: Emitter,
    mote: Emitter,
    glint: Emitter,
    line_glint: Emitter,
    shard: Emitter,
    chip: Emitter,
    ground_mist: Emitter,
}

pub struct Kit {
    emitters: Emitters,
    shards: [ShapeId; MAX_SHARDS],
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let pool: &ParticlePool = fx.pool;
    let kind = |name: &str| pool.kind(&format!("ice.{name}")).unwrap_or(0);
    let emitters = Emitters {
        mist: Emitter::new(kind("mist"), Shape::Sphere, 0.25, 0.25, 0.0),
        trail_mist: Emitter::new(kind("mist"), Shape::Sphere, 0.1, 0.35, 0.0),
        nova_mist: Emitter::new(kind("mist"), Shape::Ring, 0.7, 0.35, 2.4),
        line_mist: Emitter::new(kind("mist"), Shape::Line, 0.35, 0.6, 0.0),
        mote: Emitter::new(kind("mote"), Shape::Shell, 1.3, 0.1, -2.2),
        glint: Emitter::new(kind("glint"), Shape::Sphere, 0.25, 4.5, 3.0),
        line_glint: Emitter::new(kind("glint"), Shape::Line, 0.3, 2.5, 0.0),
        shard: Emitter::new(kind("shard"), Shape::Sphere, 0.25, 2.0, 4.0),
        chip: Emitter::new(kind("chip"), Shape::Sphere, 0.05, 1.4, 0.0),
        ground_mist: Emitter::new(kind("groundmist"), Shape::Sphere, 0.2, 0.15, 0.0),
    };
    let mesh = shard_mesh(4242);
    let shards = std::array::from_fn(|i| {
        let mut desc = ShapeDesc::new(format!("Ice shard {i}"), mesh.clone(), SHARD_SHADER, FxBlend::Refract);
        desc.vertex = Some(SHARD_SHADER.into());
        desc.double_sided = false;
        fx.shapes.add(desc)
    });
    Kit { emitters, shards }
}

/// The settings, read from the file (with the cast's preset).
struct Look {
    size: f32,
    frost: f32,
    glints: f32,
    mist: f32,
    motes: f32,
    shards: f32,
    nova: f32,
    spikes: f32,
    wall_spikes: f32,
    wall_height: f32,
    wall_width: f32,
    wall_curve: f32,
    absorb: Vec3,
    inscat: Vec3,
    glow3: Vec3,
    look: Vec4,
    glow: LinearRgba,
    light: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        let tint = colour(s, "tint", "#a8dcff");
        let glow = colour(s, "glow", "#5fd0ff");
        let k = 6.0 * number(s, "clarity", 1.0);
        let absorb = Vec3::new(-tint.red.max(0.01).ln(), -tint.green.max(0.01).ln(), -tint.blue.max(0.01).ln()) * k;
        let inscat = Vec3::new(tint.red * tint.red, tint.green * tint.green, tint.blue * tint.blue) * 0.6;
        let white = LinearRgba::WHITE;
        let light = LinearRgba::rgb(glow.red + (white.red - glow.red) * 0.35, glow.green + (white.green - glow.green) * 0.35, glow.blue + (white.blue - glow.blue) * 0.35);
        Look {
            size: number(s, "size", 1.0),
            frost: number(s, "frost", 1.0),
            glints: number(s, "glints", 1.0),
            mist: number(s, "mist", 1.0),
            motes: number(s, "motes", 1.0),
            shards: number(s, "shards", 1.0),
            nova: number(s, "nova", 1.0),
            spikes: number(s, "spikes", 8.0),
            wall_spikes: number(s, "wall_spikes", 11.0),
            wall_height: number(s, "wall_height", 3.0),
            wall_width: number(s, "wall_width", 7.5),
            wall_curve: number(s, "wall_curve", 1.0),
            absorb,
            inscat,
            glow3: Vec3::new(glow.red, glow.green, glow.blue) * 3.0,
            look: Vec4::new(number(s, "ior", 1.31), number(s, "frost", 1.0), number(s, "interior", 1.0), number(s, "glints", 1.0)),
            glow,
            light,
        }
    }

    /// Pushes the look to the ice spikes (a much thicker body).
    fn apply_to_spikes(&self, fx: &mut Fx) {
        fx.spikes.look.ice_absorb = self.absorb * 0.35;
        fx.spikes.look.ice_look = self.look;
        fx.spikes.look.ice_glow = self.glow3 * 0.87;
    }
}

/// What one cast keeps between frames.
#[derive(Default)]
pub struct Cast {
    emitters: Option<Emitters>,
    shard: Option<ShapeId>,
    light: Option<usize>,
    trail: Option<TrailId>,
    spin: f32,
    boom: f32,
    ring: bool,
    front: f32,
    ground: Vec3,
    last: Vec3,
    wall_c: Vec3,
    wall_a: Vec3,
    wall_b: Vec3,
    dir_h: Vec3,
    next_mist: f32,
}

fn drop_shard(fx: &mut Fx, d: &mut Cast) {
    if let Some(id) = d.shard.take() {
        fx.shapes.get_mut(id).visible = false;
    }
}

#[allow(clippy::too_many_arguments)]
fn pose_shard(fx: &mut Fx, l: &Look, id: ShapeId, pos: Vec3, dir: Vec3, spin: f32, growth: f32, front: f32, seed: f32, inner: f32) {
    let q = Quat::from_rotation_arc(Vec3::Z, dir.normalize_or(Vec3::Z)) * Quat::from_axis_angle(Vec3::Z, spin);
    let m = Mat3::from_quat(q);
    let s = fx.shapes.get_mut(id);
    s.visible = true;
    s.transform = Transform { translation: pos, rotation: q, scale: Vec3::splat(l.size) };
    s.params[0] = Vec4::new(growth, front, seed, inner);
    s.params[1] = l.look;
    s.params[2] = Vec4::new(3.0, l.size, 1.0, 0.0);
    s.params[3] = l.absorb.extend(0.0);
    s.params[4] = l.inscat.extend(0.0);
    s.params[5] = l.glow3.extend(0.0);
    s.params[6] = m.x_axis.extend(0.0);
    s.params[7] = m.y_axis.extend(0.0);
    s.params[8] = m.z_axis.extend(0.0);
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, frost: f32, pattern: Pattern, seed: u32, x2: f32, z2: f32, width: f32, lobe: f32) {
    fx.ground.splat(Splat { x, z, radius, frost, pattern, seed: seed as f32, x2, z2, width, lobe, ..default() });
}

#[allow(clippy::too_many_arguments)]
fn shock(fx: &mut Fx, l: &Look, pos: Vec3, r0: f32, r1: f32, duration: f32, thickness: f32, distortion: f32, intensity: f32, ground: bool) {
    fx.shocks.spawn(Shock { pos, radius0: r0, radius1: r1, duration, thickness, distortion, color: l.glow, intensity, ground });
}

#[allow(clippy::too_many_arguments)]
fn spike(fx: &mut Fx, pos: Vec3, dir: Vec3, height: f32, radius: f32, delay: f32, rise: f32, life: f32, crumble: f32, seed: u32) {
    fx.spikes.spawn(Spike { pos, dir, height, radius, material: SpikeMaterial::Ice, delay, rise, life, crumble, heat: 0.0, seed: Some(seed & 0xff_ffff) });
}

/// A point of the wall: a parabolic arc through C (bowing towards the target for curve > 0).
fn wall_point(c: Vec3, perp: Vec3, dir_h: Vec3, s: f32, curve: f32, d: f32) -> Vec3 {
    c + perp * s - dir_h * (curve * s * s / (2.0 * d.max(1.0)))
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut z3d_engine::vfx::EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

fn freeze(fx: &mut Fx, target: Entity, amount: f32) {
    fx.mark(target, |s| s.freeze = s.freeze.max(amount));
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        match phase {
            CastPhase::Charge => {
                l.apply_to_spikes(fx);
                d.emitters = Some(self.emitters.clone());
                d.shard = self.shards.iter().copied().find(|&id| !fx.shapes.get(id).visible);
                d.front = 1.0;
                if let Some(id) = d.shard {
                    fx.shapes.get_mut(id).visible = true;
                }
                d.light = fx.lights.acquire();
                if let Some(li) = light(fx, d.light) {
                    li.range = 7.0;
                    li.intensity = 0.0;
                    li.color = l.light;
                    li.shadows = true;
                }
                d.trail = None;
                d.boom = 0.0;
                d.ring = false;
                d.next_mist = 0.0;
                d.spin = (c.seed % 628) as f32 / 100.0;
            }
            CastPhase::Release => {
                fx.shake += 0.1;
                let Some(e) = d.emitters.as_mut() else { return };
                if c.form == "Ice Wall" {
                    // the crystal dives into the floor: a puff of glints and mist where it was
                    let at = c.from + c.dir * (0.6 * l.size);
                    e.glint.pos = at;
                    e.glint.vel = Vec3::new(0.0, -1.0, 0.0);
                    fx.pool.burst(&e.glint, 120.0 * l.glints);
                    e.mist.pos = at;
                    e.mist.vel = Vec3::new(0.0, -1.5, 0.0);
                    e.mist.size_scale = l.size;
                    fx.pool.burst(&e.mist, 30.0 * l.mist);
                    drop_shard(fx, d);
                } else {
                    d.trail = fx.trails.acquire();
                    if let Some(t) = d.trail.and_then(|id| fx.trails.get_mut(id)) {
                        t.width = 0.05 * l.size;
                        t.intensity = 1.2;
                        t.glow = 5.0;
                        t.glow_intensity = 0.2;
                        t.distortion = 0.0;
                        t.fade_time = 0.35;
                        t.color = l.light;
                    }
                    e.mist.pos = c.from;
                    e.mist.vel = c.dir * 2.0;
                    e.mist.size_scale = l.size;
                    fx.pool.burst(&e.mist, 25.0 * l.mist);
                }
            }
            CastPhase::Travel => {
                if c.form == "Ice Wall" {
                    // the frost line runs from under the focus to the wall's centre
                    let flat = Vec3::new(c.to.x - c.from.x, 0.0, c.to.z - c.from.z);
                    let dist = flat.length();
                    d.dir_h = flat / dist.max(1e-3);
                    let wd = (dist - 2.5).max(3.0).min(dist * 0.85);
                    d.wall_c = Vec3::new(c.from.x, 0.0, c.from.z) + d.dir_h * wd;
                    c.pos = Vec3::new(c.from.x, 0.05, c.from.z) + d.dir_h * 0.8;
                    d.last = c.pos;
                } else {
                    c.pos += c.dir * (1.15 * l.size);   // the grown crystal's tip
                }
            }
            CastPhase::Impact => {
                if let Some(id) = d.trail.take() {
                    fx.trails.release(id);
                }
                drop_shard(fx, d);
                if c.form == "Ice Wall" {
                    wall(fx, c, &l, d);
                } else {
                    nova(fx, c, &l, d);
                }
            }
            CastPhase::Done => {
                if let Some(i) = d.light.take() {
                    fx.lights.release(i);
                }
                if let Some(id) = d.trail.take() {
                    fx.trails.release(id);
                }
                drop_shard(fx, d);
            }
            _ => {}
        }
    }

    fn travel(&self, _s: &toml::Table, _fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) -> Option<bool> {
        if c.form != "Ice Wall" {
            return None;
        }
        d.last = c.pos;
        let step = 30.0 * dt;
        let rem = Vec2::new(d.wall_c.x - c.pos.x, d.wall_c.z - c.pos.z).length();
        if rem <= step {
            c.pos = Vec3::new(d.wall_c.x, 0.05, d.wall_c.z);
            return Some(true);
        }
        c.pos += d.dir_h * step;
        Some(false)
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let l = Look::read(s);
        let Some(mut e) = d.emitters.take() else { return };
        let seed_f = (c.seed % 97) as f32 * 0.37;
        match c.phase {
            CastPhase::Charge => {
                let k = c.t / c.durations.charge;
                let grow = smooth(0.04, 0.92, k);
                d.spin += dt * 0.8;
                let tip = c.from + c.dir * (1.15 * l.size);   // the crystal grows back to front
                if let Some(id) = d.shard {
                    pose_shard(fx, &l, id, tip, c.dir, d.spin, grow, 1.0, seed_f, 1.6 * k);
                }
                let mid = c.from + c.dir * (0.6 * l.size);
                e.mist.pos = mid;
                e.mist.vel = Vec3::new(0.0, -0.5, 0.0);
                e.mist.size_scale = 0.7 * l.size;
                fx.pool.rate(&mut e.mist, 150.0 * l.mist, dt);
                e.mote.pos = mid;
                e.mote.vel = Vec3::ZERO;
                fx.pool.rate(&mut e.mote, 1300.0 * l.motes, dt);
                let age = c.age;
                if let Some(li) = light(fx, d.light) {
                    li.pos = mid;
                    li.intensity = 9.0 * k * (0.85 + 0.15 * (age * 23.0).sin());
                }
            }
            CastPhase::Travel => {
                if c.form == "Ice Wall" {
                    // the frost line: a jagged line splat per frame behind the runner, mist and glints off it
                    splat(fx, d.last.x, d.last.z, 0.3, 0.5 * l.frost, Pattern::Line, c.seed % 100, c.pos.x, c.pos.z, 0.2, 0.0);
                    e.line_mist.pos = d.last.with_y(0.2);
                    e.line_mist.end = c.pos.with_y(0.2);
                    e.line_mist.vel = Vec3::new(0.0, 0.3, 0.0);
                    e.line_mist.size_scale = 0.8;
                    fx.pool.rate(&mut e.line_mist, 260.0 * l.mist, dt);
                    e.glint.pos = c.pos;
                    e.glint.vel = Vec3::new(0.0, 2.5, 0.0);
                    fx.pool.rate(&mut e.glint, 500.0 * l.glints, dt);
                    let at = c.pos.with_y(0.5);
                    if let Some(li) = light(fx, d.light) {
                        li.pos = at;
                        li.intensity = 10.0;
                    }
                } else {
                    d.spin += dt * 9.0;
                    let dir = c.vel.normalize_or(c.dir);
                    d.front = (d.front - dt * 6.0).max(0.0);
                    if let Some(id) = d.shard {
                        pose_shard(fx, &l, id, c.pos, dir, d.spin, 1.0, d.front, seed_f, 0.6);
                    }
                    let tail = c.pos - dir * (0.75 * l.size);   // the frosted tail
                    if let Some(id) = d.trail {
                        fx.trails.push(id, tail);
                    }
                    e.trail_mist.pos = tail;
                    e.trail_mist.vel = c.vel * 0.06;
                    e.trail_mist.size_scale = 0.55 * l.size;
                    fx.pool.rate(&mut e.trail_mist, 130.0 * l.mist, dt);
                    e.chip.pos = tail;
                    e.chip.vel = c.vel * 0.5;
                    fx.pool.rate(&mut e.chip, 30.0 * l.shards, dt);
                    e.glint.pos = tail;
                    e.glint.vel = c.vel * 0.25;
                    fx.pool.rate(&mut e.glint, 160.0 * l.glints, dt);
                    let at = c.pos;
                    if let Some(li) = light(fx, d.light) {
                        li.pos = at;
                        li.intensity = 8.0;
                    }
                }
            }
            _ => {
                // impact + linger
                d.boom += dt;
                let g = d.ground;
                let linger = c.phase == CastPhase::Linger;
                let t = c.t;
                if let Some(li) = light(fx, d.light) {
                    li.intensity *= (-dt / 0.25).exp();
                    if linger {
                        li.intensity = li.intensity.max(1.5 * (1.0 - t / 2.0).max(0.0));
                    }
                }
                if c.form == "Ice Wall" {
                    // cold air pours off the wall for a while
                    if d.boom < 3.0 {
                        e.line_mist.pos = d.wall_a.with_y(1.2);
                        e.line_mist.end = d.wall_b.with_y(1.2);
                        e.line_mist.vel = Vec3::new(0.0, -0.4, 0.0);
                        e.line_mist.size_scale = 1.0;
                        fx.pool.rate(&mut e.line_mist, 70.0 * l.mist * (1.0 - d.boom / 3.0), dt);
                    }
                } else {
                    // the hoarfrost ring lands where the nova's shell passes (lobed and broken)
                    if !d.ring && d.boom > 0.12 {
                        d.ring = true;
                        splat(fx, g.x, g.z, 3.4 * l.nova, 0.45 * l.frost, Pattern::Ring, (c.seed + 7) % 100, g.x, g.z, 0.32 * l.nova, 0.22);
                    }
                    if d.boom < 2.5 {
                        e.mist.pos = g.with_y(0.35);
                        e.mist.vel = Vec3::ZERO;
                        e.mist.size_scale = 1.2;
                        fx.pool.rate(&mut e.mist, 45.0 * l.mist * (1.0 - d.boom / 2.5), dt);
                    }
                }
                ground_mist(fx, &mut e, d, &l, c, dt);
            }
        }
        d.emitters = Some(e);
    }
}

/// Mist breathing off frosted floor (the original's field emitter, on the CPU): a few points a
/// frame round where it struck, wherever the field's frost is past 0.3.
fn ground_mist(fx: &mut Fx, e: &mut Emitters, d: &mut Cast, l: &Look, c: &CastCtx, dt: f32) {
    let centre = if c.form == "Ice Wall" { d.wall_c } else { d.ground };
    let reach = if c.form == "Ice Wall" { l.wall_width * 0.6 } else { 3.4 * l.nova };
    d.next_mist += dt * 40.0 * l.mist;
    while d.next_mist >= 1.0 {
        d.next_mist -= 1.0;
        let a = fx.rand() * std::f32::consts::TAU;
        let r = reach * fx.rand().sqrt();
        let (x, z) = (centre.x + a.cos() * r, centre.z + a.sin() * r);
        if fx.ground.at(x, z)[3] > 0.3 {
            e.ground_mist.pos = Vec3::new(x, 0.1, z);
            e.ground_mist.vel = Vec3::new(0.0, 0.15, 0.0);
            fx.pool.burst(&e.ground_mist, 1.0);
        }
    }
}

fn nova(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast) {
    let g = Vec3::new(c.pos.x, 0.0, c.pos.z);
    d.ground = g;
    let s = l.nova;
    let Some(mut e) = d.emitters.take() else { return };
    // the spikes in a ring, leaning out, erupting almost together
    let n = l.spikes.round() as u32;
    let a0 = fx.rand() * std::f32::consts::TAU;
    for i in 0..n {
        let ang = a0 + (i as f32 / n.max(1) as f32) * std::f32::consts::TAU + (fx.rand() - 0.5) * 0.3;
        let r = (1.45 + fx.rand() * 0.4) * s;
        let at = Vec3::new(g.x + ang.cos() * r, 0.0, g.z + ang.sin() * r);
        let lean = (0.35 + fx.rand() * 0.25, 0.35 + fx.rand() * 0.25);
        let dir = Vec3::new(ang.cos() * lean.0, 1.0, ang.sin() * lean.1);
        let height = (1.4 + fx.rand() * 0.9) * s;
        let radius = (0.34 + fx.rand() * 0.14) * s;
        let delay = 0.02 + fx.rand() * 0.07;
        let life = 4.4 + fx.rand() * 0.8;
        spike(fx, at, dir, height, radius, delay, 0.16, life, 0.9, c.seed.wrapping_mul(31).wrapping_add(i * 7919));
    }
    e.shard.pos = c.pos;
    e.shard.vel = Vec3::new(0.0, 2.0, 0.0);
    e.shard.size_scale = l.size;
    fx.pool.burst(&e.shard, 48.0 * l.shards);
    e.glint.pos = c.pos;
    e.glint.vel = Vec3::new(0.0, 2.5, 0.0);
    fx.pool.burst(&e.glint, 280.0 * l.glints);
    e.nova_mist.pos = g.with_y(0.3);
    e.nova_mist.radius = 0.7 * s;
    e.nova_mist.size_scale = 1.2 * s;
    fx.pool.burst(&e.nova_mist, 42.0 * l.mist);
    e.mist.pos = c.pos;
    e.mist.vel = Vec3::new(0.0, -1.0, 0.0);
    e.mist.size_scale = s;
    fx.pool.burst(&e.mist, 18.0 * l.mist);
    // frost potential 1.8: the front crawls out over ~1 s as fern fingers, puddles freeze to a sheet
    splat(fx, g.x, g.z, 1.2 * s, 1.8 * l.frost, Pattern::Radial, c.seed % 100, f32::NAN, f32::NAN, 0.0, 0.0);
    shock(fx, l, g.with_y(0.03), 0.4, 4.4 * s, 0.55, 0.5, 0.05, 1.2, true);
    shock(fx, l, c.pos, 0.2, 2.4 * s, 0.3, 0.4, 0.035, 0.0, false);
    fx.impacts.add(ImpactKind::Frost, g, 3.6 * s, 1.0, 7.0, Some(l.glow));
    let at = c.pos.with_y(c.pos.y.max(0.8));
    if let Some(li) = light(fx, d.light) {
        li.intensity = 28.0;
        li.range = 11.0 * s;
        li.pos = at;
    }
    fx.flash.add(0.16);
    fx.shake += 0.35;
    if !fx.reduced {
        fx.punch.add(1.5, 0.06);
        fx.hitstop.start(0.04);
    }
    let reach = 2.6 * s;
    for (i, t) in { let targets = fx.targets; targets.iter().copied().enumerate() } {
        let dist = Vec2::new(t.pos.x - g.x, t.pos.z - g.z).length();
        if c.target == Some(i) || dist < reach {
            freeze(fx, t.entity, if c.target == Some(i) { 1.0 } else { 1.0 - 0.5 * dist / reach });
        }
    }
    d.emitters = Some(e);
}

fn wall(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast) {
    let (cc, dir_h) = (d.wall_c, d.dir_h);
    let Some(mut e) = d.emitters.take() else { return };
    let n = l.wall_spikes.round() as u32;
    let half = l.wall_width / 2.0;
    let dist = Vec2::new(cc.x - c.from.x, cc.z - c.from.z).length();
    let perp = Vec3::new(-dir_h.z, 0.0, dir_h.x);
    // a curved, staggered row: alternate spikes stand back and lower
    d.wall_a = wall_point(cc, perp, dir_h, -half, l.wall_curve, dist);
    d.wall_b = wall_point(cc, perp, dir_h, half, l.wall_curve, dist);
    for i in 0..n {
        let u = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
        let s = (u - 0.5) * 2.0 * half;
        let edge = (u - 0.5).abs() * 2.0;
        let back = i % 2 == 1;
        let at = wall_point(cc, perp, dir_h, s, l.wall_curve, dist) + dir_h * if back { -0.45 } else { 0.1 };
        let h = l.wall_height * (1.0 - 0.35 * edge * edge) * if back { 0.78 } else { 1.0 } * (0.9 + 0.2 * fx.rand());
        // lean towards the target and outward along the wall
        let lean = dir_h * (0.18 + 0.1 * fx.rand()) + perp * ((u - 0.5) * 0.5 + (fx.rand() - 0.5) * 0.15);
        let dir = lean.with_y(1.0);
        let radius = (0.42 + 0.12 * fx.rand()) * h / 2.8 + 0.12;
        let delay = 0.04 + edge * 0.22 + fx.rand() * 0.03;
        let life = 5.0 + fx.rand() * 0.4;
        spike(fx, at, dir, h, radius, delay, 0.22, life, 1.0, c.seed.wrapping_mul(17).wrapping_add(i * 104_729));
        if i < 14 {
            splat(fx, at.x, at.z, 0.8, 0.85 * l.frost, Pattern::Radial, (c.seed + i * 13) % 100, f32::NAN, f32::NAN, 0.0, 0.0);
        }
    }
    e.line_mist.pos = d.wall_a.with_y(0.4);
    e.line_mist.end = d.wall_b.with_y(0.4);
    e.line_mist.vel = -dir_h * 0.8;
    e.line_mist.size_scale = 1.3;
    fx.pool.burst(&e.line_mist, 180.0 * l.mist);
    e.line_glint.pos = d.wall_a.with_y(0.6);
    e.line_glint.end = d.wall_b.with_y(0.6);
    e.line_glint.vel = Vec3::new(0.0, 3.0, 0.0);
    fx.pool.burst(&e.line_glint, 500.0 * l.glints);
    e.shard.pos = cc.with_y(0.3);
    e.shard.vel = Vec3::new(0.0, 3.0, 0.0);
    e.shard.size_scale = 0.6 * l.size;
    fx.pool.burst(&e.shard, 20.0 * l.shards);
    shock(fx, l, cc.with_y(0.03), 0.3, 3.2, 0.45, 0.45, 0.035, 0.8, true);
    fx.impacts.add(ImpactKind::Frost, cc, half + 1.0, 1.0, 7.0, Some(l.glow));
    if let Some(li) = light(fx, d.light) {
        li.intensity = 14.0;
        li.range = 9.0;
        li.pos = cc.with_y(1.8);
    }
    fx.shake += 0.4;
    if !fx.reduced {
        fx.punch.add(1.0, 0.08);
    }
    // anything standing in the wall's footprint is caught in it
    for t in { let targets = fx.targets; targets.iter().copied() } {
        let rel = Vec3::new(t.pos.x - cc.x, 0.0, t.pos.z - cc.z);
        let along = rel.dot(perp);
        let across = rel.dot(dir_h);
        if along.abs() < half + 0.5 && (across + l.wall_curve * along * along / (2.0 * dist.max(1.0))).abs() < 1.2 {
            freeze(fx, t.entity, 0.7);
        }
    }
    d.emitters = Some(e);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shard_is_about_190_triangles_with_its_tip_at_the_origin() {
        let mesh = shard_mesh(4242);
        let n = mesh.count_vertices();
        assert_eq!(n % 3, 0);
        let tris = n / 3;
        assert!((170..=230).contains(&tris), "{tris} triangles");
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let max_z = pos.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
        let min_z = pos.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
        assert!((max_z - 0.0).abs() < 1e-5, "tip at z = {max_z}");
        assert!((-1.2..=-0.95).contains(&min_z), "back at z = {min_z}");
    }

    #[test]
    fn the_wall_bows_towards_the_target() {
        let c = Vec3::new(0.0, 0.0, 5.0);
        let p = wall_point(c, Vec3::X, Vec3::Z, 3.0, 1.0, 5.0);
        assert!(p.z < c.z && (p.x - 3.0).abs() < 1e-6);
        assert_eq!(wall_point(c, Vec3::X, Vec3::Z, 0.0, 1.0, 5.0), c);
    }
}
