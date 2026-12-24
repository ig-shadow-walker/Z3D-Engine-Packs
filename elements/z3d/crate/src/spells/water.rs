//! Water: Tidal Lance and Geyser, after Ultra Elements' water.js.
//!
//! What footage of a fire hose, a water cannon, Old Faithful and a blowhole shows is three
//! different things, so each gets the tool that can draw it:
//! - the coherent stream is a ballistic tube (`water_stream.wesl`, one shape per instance): every
//!   ring is the water after tau seconds of free flight, so the arc, the hose whip, the geyser
//!   flaring as it slows and the tail flying on after letting go are one function;
//! - what water does when it hits something is simulated: the engine's particle fluid
//!   (`fx.water`) takes over where the water lands (sheets round the target, the flood on the
//!   floor, the chunks falling back round the geyser);
//! - droplets and ligaments are little lenses (`water_bead.wesl`), stateless, torn off the stream
//!   and thrown from the hit.
//!
//! Charge: a wobbling ball of water gathers at the focus, droplets arcing into it off the floor.
//! Around it: mist and spray at the torn edges, Cauchy-Poisson ripple rings on the wet floor
//! (`water_ring.wesl`), soaked targets.

use std::sync::Mutex;

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::water::{FluidHandle, WaterAcquire};
use z3d_engine::vfx::{EffectLight, Emitter, Force, FxBlend, ShapeDesc, ShapeId, Shape};

use super::arcane::{scene_dist, target_capsule};
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const STREAM_SHADER: &str = "embedded://z3d_pack_elements/spells/water_stream.wesl";
const BEAD_SHADER: &str = "embedded://z3d_pack_elements/spells/water_bead.wesl";
const RING_SHADER: &str = "embedded://z3d_pack_elements/spells/water_ring.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "water_stream.wesl");
    embedded_asset!(app, "water_bead.wesl");
    embedded_asset!(app, "water_ring.wesl");
}

const G: f32 = 9.81;
const MAX_RINGS: usize = 8;
const MAX_STREAMS: usize = 12;
/// Stream instances a cast holds (a geyser: a bundle of five, plus its ball or dome).
const PER_CAST: usize = 6;
const BEAD_STREAMS: usize = 4;
const BEAD_N: usize = 3600;
const DOME: f32 = 0.26;
/// main.js's ambient wind direction (the breeze carries the geyser's mist off this way).
const DOWNWIND: Vec3 = Vec3::new(0.957_826_3, 0.0, 0.287_347_9);
/// The drag the charge's droplets fly with (the drop kind's 0.1 plus the ambient wind's 0.25).
const DRAG: f32 = 0.35;

fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

/// Tint to absorption (1/m), as Tsunami: the default gives a clear blue.
fn absorb(x: f32) -> f32 {
    0.048 + 0.104 * -(x.max(0.03)).ln()
}

/// The launch velocity that lands in `t` seconds under gravity and linear drag.
fn launch(from: Vec3, to: Vec3, t: f32) -> Vec3 {
    let e = (1.0 - (-DRAG * t).exp()) / DRAG;
    let mut v = (to - from) / e;
    v.y += (G / DRAG) * (t - e) / e;
    v
}

/// The same for the stream (gravity only).
fn lob(from: Vec3, to: Vec3, t: f32) -> Vec3 {
    (to - from) / t + Vec3::Y * (0.5 * G * t)
}

fn tube_mesh(nu: usize, nv: usize) -> Mesh {
    let mut pos = Vec::new();
    for j in 0..=nv {
        for i in 0..=nu {
            pos.push([i as f32 / nu as f32, j as f32 / nv as f32, 0.0]);
        }
    }
    let mut idx = Vec::new();
    for j in 0..nv {
        for i in 0..nu {
            let a = (j * (nu + 1) + i) as u32;
            let c = a + nu as u32 + 1;
            idx.extend_from_slice(&[a, c + 1, a + 1, a, c, c + 1]);
        }
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_indices(Indices::U32(idx));
    m
}

fn bead_mesh(n: usize) -> Mesh {
    let mut pos = Vec::with_capacity(n * 4);
    let mut idx = Vec::with_capacity(n * 6);
    for k in 0..n {
        for c in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
            pos.push([c[0], c[1], k as f32]);
        }
        let b = (k * 4) as u32;
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_indices(Indices::U32(idx));
    m
}

#[derive(Clone, Copy, Default)]
struct Ring {
    live: bool,
    x: f32,
    z: f32,
    age: f32,
    amp: f32,
}

#[derive(Default)]
struct Shared {
    stream_busy: [bool; MAX_STREAMS / PER_CAST],
    bead_busy: [bool; BEAD_STREAMS],
    rings: [Ring; MAX_RINGS],
    ring_time: f32,
    live_casts: usize,
}

/// The emitters, copied into each cast (they keep their rates' fractions).
#[derive(Clone)]
struct Emitters {
    drip: Emitter,
    bead: Emitter,
    drop_cone: Emitter,
    mist: Emitter,
    spray: Emitter,
    spray_ring: Emitter,
    spray_cone: Emitter,
    spray_line: Emitter,
}

pub struct Kit {
    e: Emitters,
    streams: Vec<ShapeId>,
    beads: Vec<ShapeId>,
    rings: Vec<ShapeId>,
    spray_kind: Option<u16>,
    shared: Mutex<Shared>,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let kind = |n: &str| fx.pool.kind(&format!("water.{n}")).unwrap_or(0);
    let mut drop_cone = Emitter::new(kind("drop"), Shape::Cone, 0.12, 0.8, 0.0);
    drop_cone.angle = 1.1;
    let mut spray_cone = Emitter::new(kind("spray"), Shape::Cone, 0.15, 0.6, 0.0);
    spray_cone.angle = 1.1;
    let e = Emitters {
        drip: Emitter::new(kind("drop"), Shape::Line, 0.36, 0.15, 0.0),
        bead: Emitter::new(kind("drop"), Shape::Disk, 1.0, 0.1, 0.0),
        drop_cone,
        mist: Emitter::new(kind("mist"), Shape::Sphere, 0.4, 0.5, 0.0),
        spray: Emitter::new(kind("spray"), Shape::Sphere, 0.2, 1.2, 0.0),
        spray_ring: Emitter::new(kind("spray"), Shape::Ring, 0.4, 0.5, 0.0),
        spray_cone,
        spray_line: Emitter::new(kind("spray"), Shape::Line, 0.2, 0.8, 0.0),
    };
    let foam = fx.water.foam_texture.clone();
    let tube = tube_mesh(30, 200);
    let streams = (0..MAX_STREAMS)
        .map(|i| {
            let mut d = ShapeDesc::new(format!("Water stream {i}"), tube.clone(), STREAM_SHADER, FxBlend::Refract);
            d.vertex = Some(STREAM_SHADER.into());
            d.double_sided = false;
            d.texture = foam.clone();
            fx.shapes.add(d)
        })
        .collect();
    let beads_mesh = bead_mesh(BEAD_N);
    let beads = (0..BEAD_STREAMS)
        .map(|i| {
            let mut d = ShapeDesc::new(format!("Water beads {i}"), beads_mesh.clone(), BEAD_SHADER, FxBlend::Refract);
            d.vertex = Some(BEAD_SHADER.into());
            d.depth_bias = 3.0;
            fx.shapes.add(d)
        })
        .collect();
    let plane: Mesh = Plane3d::default().mesh().size(2.0, 2.0).into();
    let rings = (0..MAX_RINGS)
        .map(|i| {
            let mut d = ShapeDesc::new(format!("Water ring {i}"), plane.clone(), RING_SHADER, FxBlend::Refract);
            d.texture2 = fx.ground.texture().cloned();
            d.depth_bias = -1.0;
            fx.shapes.add(d)
        })
        .collect();
    Kit { e, streams, beads, rings, spray_kind: fx.pool.kind("water.splash"), shared: Mutex::new(Shared::default()) }
}

/// The settings, read from the file (with the cast's preset).
struct Look {
    size: f32,
    speed: f32,
    whip: f32,
    height: f32,
    droplets: f32,
    mist: f32,
    splash: f32,
    wetness: f32,
    clarity: f32,
    tint: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        Look {
            size: number(s, "size", 1.0),
            speed: number(s, "speed", 32.0),
            whip: number(s, "whip", 1.0),
            height: number(s, "height", 4.5),
            droplets: number(s, "droplets", 1.0),
            mist: number(s, "mist", 1.0),
            splash: number(s, "splash", 1.0),
            wetness: number(s, "wetness", 1.0),
            clarity: number(s, "clarity", 1.0),
            tint: colour(s, "tint", "#2fa8ff"),
        }
    }

    /// The water look as stream params (5..10), from tint and clarity.
    fn optics(&self, out: &mut [Vec4; 16]) {
        let t = self.tint;
        let absorption = Vec3::new(absorb(t.red), absorb(t.green), absorb(t.blue)) / self.clarity;
        let tv = Vec3::new(t.red, t.green, t.blue);
        let scatter = tv.lerp(Vec3::ONE, 0.15) * 0.06;
        let foam_tint = tv * 0.25 + 0.58;
        out[5] = absorption.extend(0.02);
        out[6] = scatter.extend(0.6);
        out[7] = Vec3::ZERO.extend(1.0);
        out[8] = foam_tint.extend(1.0);
        out[9] = Vec3::new(0.949, 0.965, 0.969).extend(0.0);
        out[10] = Vec4::new(3.5, 0.0, 0.0, 0.0);
    }
}

/// One cast's state (the original's per-cast record).
#[derive(Default)]
pub struct Cast {
    e: Option<Emitters>,
    slot: Option<usize>,
    bead_slot: Option<usize>,
    h: Option<FluidHandle>,
    light: Option<usize>,
    attract: Option<usize>,
    breeze: Option<usize>,
    a: Vec3,
    dir: Vec3,
    hit: Vec3,
    hit_n: Vec3,
    foot: Vec3,
    axis: Vec3,
    gp: Vec3,
    v0: Vec3,
    l: f32,
    r_ball: f32,
    rj: f32,
    rc: f32,
    floor_hit: bool,
    phase: f32,
    seed_f: f32,
    t0: f32,
    t_imp: f32,
    t: f32,
    contact: bool,
    landed: bool,
    erupt: f32,
    t_top: f32,
    h_now: f32,
    h_max: f32,
    wet_target: Option<usize>,
    speed: f32,
    splat: f32,
    rip: f32,
    ball: f32,
    dome: f32,
    burst: bool,
    on: bool,
    tail: f32,
    head: f32,
    clock: f32,
    t_end: f32,
    tb: f32,
    aer: f32,
    r: f32,
    dissolve: f32,
    neck: f32,
    spread_k: f32,
    turb: f32,
    whip: f32,
    keep0: f32,
    keep1: f32,
    radial: f32,
    bead: f32,
    fan: f32,
    fan_sp: f32,
    plane: f32,
    pool_src: Vec3,
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

fn emit(fx: &mut Fx, e: &mut Emitter, rate: f32, dt: f32) {
    fx.pool.rate(e, rate, dt);
}

fn wet_splat(fx: &mut Fx, x: f32, z: f32, radius: f32, wet: f32, seed: f32) {
    fx.ground.splat(Splat { x, z, radius, wet, pattern: Pattern::Noise, seed: seed % 1000.0, ..default() });
}

impl Kit {
    fn spawn_ring(&self, x: f32, z: f32, amp: f32, delay: f32) {
        let mut sh = self.shared.lock().unwrap();
        let k = match sh.rings.iter().position(|r| !r.live) {
            Some(i) => i,
            None => (0..MAX_RINGS).max_by(|a, b| sh.rings[*a].age.total_cmp(&sh.rings[*b].age)).unwrap_or(0),
        };
        sh.rings[k] = Ring { live: true, x, z, age: -delay, amp };
    }

    /// Soaks (and returns) the targets within `radius` of `pos`.
    fn soak(&self, fx: &mut Fx, pos: Vec3, radius: f32) -> Option<usize> {
        let mut best = None;
        for i in 0..fx.targets.len() {
            let t = fx.targets[i];
            let dist = Vec2::new(t.pos.x - pos.x, t.pos.z - pos.z).length();
            if dist > radius {
                continue;
            }
            let w = 1.0 - dist / radius;
            fx.mark(t.entity, |s| s.wet = s.wet.max((w + 0.5).min(1.0)));
            best = Some(i);
        }
        best
    }
}

/// Where the water lands: the first surface on the line from the focus (a target or the floor).
fn aim(fx: &Fx, c: &CastCtx, d: &mut Cast) {
    d.a = c.from;
    let to = c.to - c.from;
    let len = to.length().max(1e-3);
    d.dir = to / len;
    // march the line against the floor and the targets
    let mut t = 0.0;
    let mut hit = None;
    while t < len + 2.0 {
        let p = c.from + d.dir * t;
        let dist = scene_dist(p, fx.targets);
        if dist < 0.01 {
            hit = Some(t);
            break;
        }
        t += dist.max(0.02);
    }
    d.hit = match hit {
        Some(t) if t < len + 1.5 => c.from + d.dir * t,
        _ => c.to,
    };
    let e = 0.02;
    let sd = |p: Vec3| scene_dist(p, fx.targets);
    let p = d.hit;
    let n = Vec3::new(sd(p + Vec3::X * e) - sd(p - Vec3::X * e), sd(p + Vec3::Y * e) - sd(p - Vec3::Y * e), sd(p + Vec3::Z * e) - sd(p - Vec3::Z * e));
    d.hit_n = n.normalize_or(Vec3::Y);
    d.floor_hit = d.hit_n.y > 0.7;
    if d.floor_hit {
        d.hit_n = Vec3::Y;
        d.hit.y = 0.0;
    }
    // the spray leaves along the surface normal, thrown forward by the jet's momentum
    let flat = Vec3::new(d.dir.x, 0.0, d.dir.z).normalize_or_zero();
    d.axis = if d.floor_hit { (Vec3::Y + flat * 0.55).normalize() } else { (d.hit_n + Vec3::Y * 0.35).normalize() };
    d.foot = d.hit + d.hit_n * if d.floor_hit { 0.0 } else { 0.35 };
    d.foot.y = 0.0;
}

fn frame(d: &mut Cast, b: Vec3) {
    d.l = d.a.distance(b).max(0.5);
}

impl Kit {
    /// The cast's fluid domain stands where the water lands.
    fn acquire(&self, fx: &mut Fx, c: &CastCtx, d: &Cast, l: &Look) -> Option<FluidHandle> {
        let geyser = c.form == "Geyser";
        let w = if geyser { 6.0 } else { 5.4 } * l.size.sqrt();
        let top = if geyser { d.h_max + 1.4 } else { d.hit.y.max(0.0) + 1.8 };
        let flat = d.hit - c.from;
        let at = if geyser { d.gp } else { d.foot };
        let h = fx.water.acquire(WaterAcquire { size: Vec3::new(w, top, w), position: Vec3::new(at.x, 0.0, at.z), yaw: flat.z.atan2(flat.x), margin: 1.5, life: 4.2, acid: false })?;
        let dm = fx.water.get_mut(h)?;
        dm.tint = l.tint;
        dm.clarity = l.clarity;
        dm.tint_water();
        dm.foam = l.droplets;
        dm.paint_a = Vec4::new(0.0, 0.0, 0.03 * l.wetness, 0.0);
        dm.sss = 0.5;
        dm.drain = 0.22;
        // the flood is clear water with lace on it, not a white pillow
        dm.aeration = if geyser { 0.8 } else { 0.4 };
        dm.spray_kind = self.spray_kind;
        Some(h)
    }

    /// What a hit does round the fluid: mist and spray, the wet floor, rings, the target soaked;
    /// s = 1 is the full slug.
    fn hit_fx(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, at: Vec3, s: f32, l: &Look) {
        let sz = l.size;
        let e = d.e.as_mut().unwrap();
        e.spray.pos = at;
        e.spray.vel = d.axis * 2.5;
        e.spray.size_scale = sz;
        fx.pool.burst(&e.spray, 14.0 * s * l.mist);
        e.mist.pos = at;
        e.mist.vel = d.axis * 0.8;
        e.mist.size_scale = sz;
        fx.pool.burst(&e.mist, 10.0 * s * l.mist);
        e.drop_cone.pos = at;
        e.drop_cone.axis = d.axis;
        e.drop_cone.angle = 1.1;
        e.drop_cone.radial = 5.0 * l.splash;
        e.drop_cone.vel = Vec3::new(0.0, 0.5, 0.0);
        e.drop_cone.spread = 1.0;
        fx.pool.burst(&e.drop_cone, 180.0 * s * l.droplets);
        wet_splat(fx, d.foot.x, d.foot.z, (1.5 + s) * sz, 0.6 * l.wetness, c.seed as f32 + c.age * 13.0);
        fx.impacts.add_named("wet", at, 1.6 * sz, 1.0, 8.0, None);
        self.spawn_ring(d.foot.x, d.foot.z, 0.22 * (0.5 + 0.5 * s), if d.floor_hit { 0.05 } else { 0.35 });
        if let Some(k) = self.soak(fx, at, 1.6 * sz) {
            d.wet_target = Some(k);
        }
        fx.shake += 0.12 + 0.2 * s;
        if s > 0.9 && !fx.reduced {
            fx.punch.add(1.2, 0.08);
        }
        let foot = d.foot;
        if let Some(li) = light(fx, d.light) {
            li.pos = foot + Vec3::Y * 1.3;
            li.intensity = li.intensity.max(22.0 * s);
            li.range = 7.0 * sz;
        }
    }

    fn feed(&self, fx: &mut Fx, d: &Cast, dt: f32, l: &Look) {
        let Some(h) = d.h else { return };
        let v = d.v0 - Vec3::Y * (G * d.t);
        let sp = v.length().max(1e-3);
        let vn = v / sp;
        let p = d.hit - vn * 0.45;
        if let Some(dm) = fx.water.get_mut(h) {
            // a jet on a wall spends its momentum spreading out round the hit
            dm.jet(p, vn, 0.4 * sp, 1.15 * d.rj, dt, 0.05, 0.0, 1.3 * l.splash, 3.4 * l.splash);
        }
    }

    /// The stream pounding the target while held: the fluid does the water; this is the air round it.
    fn sustain(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, dt: f32, l: &Look) {
        let sz = l.size;
        let hit = d.hit;
        let axis = d.axis;
        {
            let e = d.e.as_mut().unwrap();
            e.spray_cone.pos = hit;
            e.spray_cone.axis = axis;
            e.spray_cone.radial = 3.0;
            e.spray_cone.size_scale = sz;
            emit(fx, &mut e.spray_cone, 14.0 * l.mist, dt);
            e.mist.pos = hit;
            e.mist.vel = axis;
            e.mist.size_scale = sz;
            emit(fx, &mut e.mist, 6.0 * l.mist, dt);
            e.drop_cone.pos = hit;
            e.drop_cone.axis = axis;
            e.drop_cone.angle = 1.1;
            e.drop_cone.radial = 6.0 * l.splash;
            e.drop_cone.vel = Vec3::new(0.0, 0.8, 0.0);
            e.drop_cone.spread = 1.0;
            emit(fx, &mut e.drop_cone, 160.0 * l.droplets, dt);
        }
        d.splat -= dt;
        if d.splat <= 0.0 {
            d.splat = 0.25;
            wet_splat(fx, d.foot.x, d.foot.z, 1.3 * sz, 0.35 * l.wetness, c.seed as f32 + c.age * 101.0);
            self.soak(fx, hit, 1.3 * sz);
        }
        d.rip -= dt;
        if d.rip <= 0.0 {
            d.rip = 0.55;
            self.spawn_ring(d.foot.x, d.foot.z, 0.12, if d.floor_hit { 0.0 } else { 0.3 });
        }
    }

    fn update_lance(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, dt: f32, l: &Look, sustain_t: f32) {
        let tw = c.age - d.t0;
        d.clock = tw;
        if c.phase == CastPhase::Travel {
            d.on = true;
            d.tail = 0.0;
            d.head = tw.min(d.t);
            d.ball = d.r_ball * (1.0 - 0.8 * tw / sustain_t).max(0.05).cbrt();
            if !d.contact && tw >= d.t {
                d.contact = true;
                let hit = d.hit;
                self.hit_fx(fx, c, d, hit, 0.55, l);
            }
            if d.contact {
                self.feed(fx, d, dt, l);
                self.sustain(fx, c, d, dt, l);
            }
            // spray only where the stream has started to tear
            let p = d.a.lerp(d.hit, 0.4);
            let (hit, dir) = (d.hit, d.dir);
            let e = d.e.as_mut().unwrap();
            e.spray_line.pos = p;
            e.spray_line.end = hit;
            e.spray_line.vel = dir * 6.0;
            e.spray_line.radial = 0.0;
            e.spray_line.size_scale = 0.8 * l.size;
            emit(fx, &mut e.spray_line, 32.0 * l.mist * (tw / d.t).min(1.0), dt);
            let (foot, contact) = (d.foot, d.contact);
            if let Some(li) = light(fx, d.light) {
                li.pos = foot + Vec3::Y * 1.6;
                li.intensity = if contact { (li.intensity * (-dt / 0.3).exp()).max(6.0) } else { 0.0 };
                li.range = 6.0 * l.size;
            }
            return;
        }
        // the source stops: the tail flies the same arc, and lands
        let td = c.age - d.t_imp;
        d.tail = td;
        d.head = tw.min(d.t);
        d.on = td < d.t;
        d.ball = d.r_ball * 0.2f32.cbrt() * (1.0 - sstep(0.0, 0.16, td));
        if d.on {
            self.feed(fx, d, dt, l);
        }
        if !d.landed && td >= d.t {
            d.landed = true;
            let hit = d.hit;
            self.hit_fx(fx, c, d, hit, 1.0, l);
        }
        if c.phase == CastPhase::Impact {
            decay_light(fx, d, dt);
        } else {
            self.linger(fx, c, d, dt, l);
        }
    }

    fn erupt_start(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, l: &Look) {
        let g = d.gp;
        wet_splat(fx, g.x, g.z, 1.6 * l.size, 0.5 * l.wetness, c.seed as f32 + 13.0);
        self.spawn_ring(g.x, g.z, 0.18, 0.0);
        fx.shake += 0.15;
        if let Some(li) = light(fx, d.light) {
            li.intensity = 10.0;
        }
    }

    fn burst_start(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, l: &Look) {
        let sz = l.size;
        let g = d.gp;
        // the dome tears open: churned water heaves out round the column's foot
        if let Some(dm) = d.h.and_then(|h| fx.water.get_mut(h)) {
            dm.burst(g + Vec3::Y * 0.25 * sz, 0.3 * sz, Vec3::Y * 5.5 * sz.sqrt(), 0.1 * sz.powi(3) * l.splash, 1.2, 2.6, 0.5);
        }
        {
            let e = d.e.as_mut().unwrap();
            e.spray.pos = g + Vec3::Y * 0.3;
            e.spray.vel = Vec3::Y * 4.0;
            e.spray.size_scale = 1.2 * sz;
            fx.pool.burst(&e.spray, 22.0 * l.mist);
            e.drop_cone.pos = g + Vec3::Y * 0.1;
            e.drop_cone.axis = Vec3::Y;
            e.drop_cone.angle = 0.9;
            e.drop_cone.radial = 7.0 * l.splash;
            e.drop_cone.vel = Vec3::Y;
            e.drop_cone.spread = 1.5;
            fx.pool.burst(&e.drop_cone, 260.0 * l.droplets);
        }
        wet_splat(fx, g.x, g.z, 2.5 * sz, 0.7 * l.wetness, c.seed as f32 + 17.0);
        fx.impacts.add_named("wet", g + Vec3::Y, 2.0 * sz, 1.0, 8.0, None);
        self.spawn_ring(g.x, g.z, 0.25, 0.0);
        if let Some(k) = self.soak(fx, g, 1.4 * sz) {
            d.wet_target = Some(k);
        }
        fx.shake += 0.45;
        if !fx.reduced {
            fx.punch.add(1.5, 0.1);
        }
        if let Some(li) = light(fx, d.light) {
            li.intensity = 24.0;
        }
        // the breeze over the top carries its mist and spray off downwind
        d.breeze = Some(fx.pool.add_force(Force::Push { pos: g + Vec3::Y * d.h_max, dir: DOWNWIND, speed: 2.6, radius: 1.9 * sz, length: 8.0, grip: 0.9 }));
    }

    /// The column itself: straight up with a small wander, the source surging.
    fn column_state(&self, d: &mut Cast, te: f32, stop: f32, l: &Look) {
        let v0 = (2.0 * G * d.h_max).sqrt();
        let surge = 1.0 + 0.04 * (te * 7.3 + d.phase).sin() + 0.018 * (te * 17.0 + 2.0 * d.phase).sin();
        d.v0 = Vec3::new(0.022 * v0 * (te * 1.9 + d.phase).sin(), v0 * surge * (1.0 - 0.35 * (-te * 9.0).exp()), 0.022 * v0 * (te * 1.6 + d.phase).cos());
        d.t_top = 0.9 * v0 / G;
        d.t_end = d.t_top;
        d.tb = d.t_top * 1.02;
        d.r = d.rc * (1.0 + 0.5 * (-te * 4.0).exp());
        d.clock = te;
        d.head = te.min(d.t_top);
        d.tail = stop;
        d.on = stop < d.t_top;
        d.dissolve = sstep(0.0, 0.75, stop);
        d.aer = 0.7;
        d.neck = 0.8;
        d.spread_k = 0.15;
        d.turb = 0.22;
        d.whip = 0.0;
        d.keep0 = 0.75;
        d.keep1 = 1.05;
        d.radial = 3.6 * l.splash * l.size.sqrt();
        d.bead = 0.026;
        d.fan = 0.45;
        d.fan_sp = 4.2 * l.splash;
        d.plane = 0.0;
        d.axis = Vec3::Y;
        d.h_now = v0 * d.head - 0.5 * G * d.head * d.head;
    }

    /// The head breaks into chunks that arc out and fall back round the column; what falls and
    /// what spills pools at the foot.
    fn feed_column(&self, fx: &mut Fx, d: &Cast, dt: f32, l: &Look) {
        let Some(h) = d.h else { return };
        let sz = l.size;
        let g = d.gp;
        let fr = 60.0 * dt;
        if d.head > 0.25 {
            let tau = d.head * (0.72 + 0.28 * fx.rand());
            let a = fx.rand() * std::f32::consts::TAU;
            let rr = 0.8 * d.rc;
            let p = Vec3::new(g.x + rr * a.cos() + d.v0.x * tau, g.y + d.v0.y * tau - 0.5 * G * tau * tau, g.z + rr * a.sin() + d.v0.z * tau);
            let mut v = Vec3::new(a.cos(), 0.0, a.sin()) * (0.9 + 1.5 * fx.rand());
            v.y = d.v0.y - G * tau;
            if let Some(dm) = fx.water.get_mut(h) {
                dm.burst(p, 0.1 * sz * (1.0 + 2.0 * tau).sqrt(), v, 0.016 * fr * sz * sz, 0.4, 1.0, 0.25);
            }
        }
        if let Some(dm) = fx.water.get_mut(h) {
            dm.burst(g + Vec3::Y * 0.1, 0.2 * sz, Vec3::Y * 1.8, 0.006 * fr * sz * sz, 0.5, 3.0, 0.3);
        }
    }

    fn update_geyser(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, dt: f32, l: &Look) {
        let sz = l.size;
        let g = d.gp;
        let tw = c.age - d.t0;
        if d.erupt < 0.0 {
            // the ball dives into the floor at the target: a short slug on an arc
            d.on = true;
            d.clock = tw;
            d.head = tw.min(d.t);
            d.tail = (tw - 0.14).max(0.0);
            d.ball = d.r_ball * (1.0 - sstep(0.0, 0.14, tw));
            let (a, t) = (d.a, d.t);
            if let Some(li) = light(fx, d.light) {
                let p = a.lerp(g, (tw / t).min(1.0));
                li.pos = Vec3::new(p.x, p.y.max(li.pos.y.min(p.y).max(0.6)), p.z);
                li.intensity = 6.0;
            }
            if tw < d.t {
                return;
            }
            d.erupt = tw;
            self.erupt_start(fx, c, d, l);
        }
        let te = tw - d.erupt - DOME;
        d.dome = if te < 0.0 { sstep(0.0, DOME, te + DOME) } else { 0.0 };
        if te < 0.0 {
            d.on = false;
            d.clock = tw;
            if let Some(li) = light(fx, d.light) {
                li.pos = g + Vec3::Y * 0.8;
                li.intensity = (li.intensity * (-dt / 0.3).exp()).max(8.0);
            }
            return;
        }
        if !d.burst {
            d.burst = true;
            self.burst_start(fx, c, d, l);
        }
        // the source outlives the beam phase a little: a geyser runs on after the cast is let go
        let stop = if c.phase == CastPhase::Travel { 0.0 } else { (c.age - d.t_imp - 0.55).max(0.0) };
        self.column_state(d, te, stop, l);
        if stop == 0.0 {
            self.feed_column(fx, d, dt, l);
        }
        let hn = d.h_now;
        if d.on {
            let e = d.e.as_mut().unwrap();
            e.spray_cone.pos = g + Vec3::Y * hn;
            e.spray_cone.axis = Vec3::Y;
            e.spray_cone.radial = 3.0;
            e.spray_cone.size_scale = 1.3 * sz;
            emit(fx, &mut e.spray_cone, 45.0 * l.mist, dt);
        }
        if stop == 0.0 {
            {
                let e = d.e.as_mut().unwrap();
                e.spray_ring.pos = g;
                e.spray_ring.radius = 0.5 * sz;
                e.spray_ring.vel = Vec3::Y * 1.2;
                e.spray_ring.radial = 2.2;
                e.spray_ring.size_scale = 0.9 * sz;
                emit(fx, &mut e.spray_ring, 16.0 * l.mist, dt);
                // spray shed off the sides, arcing out and falling back; mist off the top, carried downwind
                e.spray_line.pos = g + Vec3::Y * 0.3 * hn;
                e.spray_line.end = g + Vec3::Y * 0.95 * hn;
                e.spray_line.vel = Vec3::Y * 1.2;
                e.spray_line.radial = 2.8 * sz.sqrt();
                e.spray_line.size_scale = 0.8 * sz;
                emit(fx, &mut e.spray_line, 28.0 * l.mist, dt);
                e.mist.pos = g + Vec3::Y * 0.92 * hn;
                e.mist.vel = Vec3::new(DOWNWIND.x * 1.6, 0.5, DOWNWIND.z * 1.6);
                e.mist.size_scale = 1.4 * sz;
                emit(fx, &mut e.mist, 13.0 * l.mist, dt);
            }
            d.splat -= dt;
            if d.splat <= 0.0 {
                d.splat = 0.3;
                wet_splat(fx, g.x, g.z, 2.2 * sz, 0.4 * l.wetness, c.seed as f32 + c.age * 101.0);
                self.soak(fx, g, 1.4 * sz);
            }
            d.rip -= dt;
            if d.rip <= 0.0 {
                d.rip = 0.5;
                self.spawn_ring(g.x, g.z, 0.15, 0.0);
            }
        }
        if let Some(b) = d.breeze {
            fx.pool.set_force(b, Force::Push { pos: g - DOWNWIND * 0.6 + Vec3::Y * (hn.max(1.5) + 0.3), dir: DOWNWIND, speed: 2.6, radius: 1.9 * sz, length: 8.0, grip: 0.9 });
        }
        if c.phase == CastPhase::Travel {
            if let Some(li) = light(fx, d.light) {
                li.pos = g + Vec3::Y * hn * 0.5;
                li.intensity = (li.intensity * (-dt / 0.3).exp()).max(10.0);
                li.range = 9.0 * sz;
            }
            return;
        }
        // the column's top lands back round its foot
        if !d.landed && c.age - d.t_imp >= d.t + 0.55 {
            d.landed = true;
            {
                let e = d.e.as_mut().unwrap();
                e.spray.pos = g + Vec3::Y * 0.4;
                e.spray.vel = Vec3::Y * 2.0;
                e.spray.size_scale = 1.4 * sz;
                fx.pool.burst(&e.spray, 26.0 * l.mist);
            }
            wet_splat(fx, g.x, g.z, 3.0 * sz, 0.6 * l.wetness, c.seed as f32 + 23.0);
            self.spawn_ring(g.x, g.z, 0.25, 0.0);
            fx.shake += 0.25;
        }
        if c.phase == CastPhase::Impact {
            decay_light(fx, d, dt);
        } else {
            self.linger(fx, c, d, dt, l);
        }
    }

    fn linger(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, dt: f32, l: &Look) {
        let k = 1.0 - c.t / c.durations.linger;
        if let Some(li) = light(fx, d.light) {
            li.intensity = (li.intensity * (-dt / 0.4).exp()).max(2.5 * k);
        }
        // the flood soaks away (each particle at its own pace: the sheet thins, it doesn't pop)
        if let Some(dm) = d.h.and_then(|h| fx.water.get_mut(h)) {
            dm.drain = 0.22 + 2.6 * sstep(0.35, 0.9, 1.0 - k);
        }
        // a soaked target drips; the last of the mist settles
        let wet = d.wet_target.and_then(|i| fx.targets.get(i)).map(|t| (t.pos, t.top));
        let foot = d.foot;
        let e = d.e.as_mut().unwrap();
        if let Some((p, top)) = wet {
            e.drip.pos = Vec3::new(p.x, top - 0.25, p.z);
            e.drip.end = Vec3::new(p.x, p.y + 0.5, p.z);
            e.drip.vel = Vec3::new(0.0, -0.3, 0.0);
            e.drip.life_scale = 0.8;
            emit(fx, &mut e.drip, 40.0 * k * l.droplets, dt);
        }
        e.mist.pos = foot + Vec3::Y * 0.3;
        e.mist.vel = Vec3::Y * 0.2;
        emit(fx, &mut e.mist, 6.0 * k * l.mist, dt);
    }

    /// Once per frame per cast: its stream instances and beads take their numbers; the rings age.
    fn draw(&self, fx: &mut Fx, d: &Cast, l: &Look) {
        let mut look = [Vec4::ZERO; 16];
        l.optics(&mut look);
        let mut used = 0;
        let base = d.slot.map(|s| s * PER_CAST);
        let mut put = |fx: &mut Fx, a: Vec4, b: Vec4, cc: Vec4, dd: Vec4, ee: Vec4| -> bool {
            let Some(base) = base else { return false };
            if used >= PER_CAST {
                return false;
            }
            let shape = fx.shapes.get_mut(self.streams[base + used]);
            used += 1;
            let mut p = look;
            p[0] = a;
            p[1] = b;
            p[2] = cc;
            p[3] = dd;
            p[4] = ee;
            shape.params = p;
            shape.visible = true;
            true
        };
        if d.ball > 0.004 {
            put(fx, d.a.extend(d.seed_f), Vec4::new(0.0, 1.0, 0.0, d.ball), Vec4::new(0.0, 0.0, d.clock, 0.0), Vec4::new(1.0, 1.0, 1.0, 0.0), Vec4::ZERO);
        }
        if d.dome > 0.01 {
            // the dome: a ball of clear water mostly under the floor, its cap swelling up
            let r = 1.1 * l.size * d.dome.cbrt();
            put(fx, Vec4::new(d.gp.x, d.gp.y - r * (0.78 - 0.38 * d.dome), d.gp.z, d.seed_f), Vec4::new(0.0, 1.0, 0.0, r), Vec4::new(0.0, 0.0, d.clock, 0.0), Vec4::new(1.0, 1.0, 1.0, 0.03), Vec4::ZERO);
        }
        let mut beads = None;
        if d.on && d.head > d.tail {
            // a geyser is a bundle of jets that separate as they slow, not one tube
            let col = d.erupt >= 0.0;
            let nt = if col { 5 } else { 1 };
            for i in 0..nt {
                let fi = i as f32;
                let a = fi * 2.399 + d.phase;
                let off = if col && i > 0 { 0.55 * d.rc * (0.7 + 0.3 * (fi * 1.7).sin()) } else { 0.0 };
                let sc = if col { if i > 0 { 1.0 - 0.05 * (i % 3) as f32 } else { 1.02 } } else { 1.0 };
                let tilt = if col && i > 0 { 0.055 * d.v0.y } else { 0.0 };
                let origin = if col { d.gp } else { d.a };
                let av = Vec4::new(origin.x + off * a.cos(), origin.y, origin.z + off * a.sin(), (d.seed_f + fi * 0.137) % 1.0);
                let r = if col { d.r * if i > 0 { 0.46 + 0.12 * (fi * 2.3).sin() } else { 0.72 } } else { d.r };
                let bv = Vec4::new(d.v0.x * sc + tilt * a.cos(), d.v0.y * sc, d.v0.z * sc + tilt * a.sin(), r);
                let cv = Vec4::new(d.tail, d.head * if col { 0.92 + 0.08 * (fi * 3.1 + d.phase).sin() } else { 1.0 }, d.clock + fi * 0.31, d.whip);
                let dv = Vec4::new(if col { -1.0 } else { 0.0 }, d.tb, d.t_end, d.aer);
                let ev = Vec4::new(d.dissolve, d.neck, d.spread_k, d.turb);
                if !put(fx, av, bv, cv, dv, ev) {
                    break;
                }
                if i == 0 {
                    beads = Some((av, Vec4::new(bv.x, bv.y, bv.z, d.r), Vec4::new(cv.x, d.head, d.clock, cv.w), dv));
                }
            }
        }
        if let Some(base) = base {
            for i in used..PER_CAST {
                fx.shapes.get_mut(self.streams[base + i]).visible = false;
            }
        }
        if let Some(bs) = d.bead_slot {
            let shape = fx.shapes.get_mut(self.beads[bs]);
            let dens = l.droplets.min(1.0);
            match beads {
                Some((a, b, cc, dd)) if dens > 0.0 => {
                    let mut p = [Vec4::ZERO; 16];
                    p[0] = a;
                    p[1] = b;
                    p[2] = cc;
                    p[3] = dd;
                    p[4] = Vec4::new(d.keep0, d.keep1, d.radial, d.bead * l.size.sqrt());
                    p[5] = d.axis.extend(d.fan);
                    p[6] = Vec4::new(d.fan_sp, d.plane, (BEAD_N as f32 * dens).round(), 0.0);
                    shape.params = p;
                    shape.visible = true;
                }
                _ => shape.visible = false,
            }
        }
        self.draw_rings(fx);
    }

    fn draw_rings(&self, fx: &mut Fx) {
        let mut sh = self.shared.lock().unwrap();
        let mut dt = fx.time - sh.ring_time;
        if !(0.0..0.2).contains(&dt) {
            dt = if dt < 0.0 { 0.0 } else { 1.0 / 60.0 };
        }
        sh.ring_time = fx.time;
        let rect = fx.ground.rect();
        let res = fx.ground.resolution() as f32;
        let tex = fx.ground.texture().cloned();
        for (i, r) in sh.rings.iter_mut().enumerate() {
            let shape = fx.shapes.get_mut(self.rings[i]);
            if !r.live {
                shape.visible = false;
                continue;
            }
            r.age += dt;
            if r.age > 3.6 {
                r.live = false;
                shape.visible = false;
                continue;
            }
            let t = r.age.max(0.0) * 0.62;
            let radius = (G * t * t / std::f32::consts::TAU + 0.3).clamp(0.3, 4.5);
            shape.transform = Transform::from_xyz(r.x, 0.006, r.z).with_scale(Vec3::new(radius, 1.0, radius));
            shape.params[0] = Vec4::new(r.x, r.z, r.age, r.amp);
            shape.params[1] = rect;
            shape.params[2] = Vec4::new(res, 0.0, 0.0, 0.0);
            if shape.texture2.is_none() {
                shape.texture2 = tex.clone();
            }
            shape.visible = r.age >= 0.0;
        }
    }

    fn release_all(&self, fx: &mut Fx, d: &mut Cast) {
        let mut sh = self.shared.lock().unwrap();
        if let Some(s) = d.slot.take() {
            sh.stream_busy[s] = false;
            for i in 0..PER_CAST {
                fx.shapes.get_mut(self.streams[s * PER_CAST + i]).visible = false;
            }
        }
        if let Some(b) = d.bead_slot.take() {
            sh.bead_busy[b] = false;
            fx.shapes.get_mut(self.beads[b]).visible = false;
        }
        if let Some(h) = d.h.take() {
            fx.water.release(h);
        }
        if let Some(i) = d.light.take() {
            fx.lights.release(i);
        }
        if let Some(i) = d.attract.take() {
            fx.pool.remove_force(i);
        }
        if let Some(i) = d.breeze.take() {
            fx.pool.remove_force(i);
        }
    }
}

fn decay_light(fx: &mut Fx, d: &Cast, dt: f32) {
    if let Some(li) = light(fx, d.light) {
        li.intensity *= (-dt / 0.4).exp();
    }
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        let sz = l.size;
        match phase {
            CastPhase::Charge => {
                self.release_all(fx, d);
                {
                    let mut sh = self.shared.lock().unwrap();
                    d.slot = sh.stream_busy.iter().position(|b| !b);
                    if let Some(i) = d.slot {
                        sh.stream_busy[i] = true;
                    }
                    d.bead_slot = sh.bead_busy.iter().position(|b| !b);
                    if let Some(i) = d.bead_slot {
                        sh.bead_busy[i] = true;
                    }
                    sh.live_casts += 1;
                }
                d.e = Some(self.e.clone());
                d.on = false;
                d.ball = 0.0;
                d.phase = (c.seed % 628) as f32 / 100.0;
                d.seed_f = (c.seed % 997) as f32 / 997.0;
                d.contact = false;
                d.landed = false;
                d.burst = false;
                d.erupt = -1.0;
                d.dome = 0.0;
                d.h_now = 0.0;
                d.wet_target = None;
                d.clock = 0.0;
                d.splat = 0.0;
                d.rip = 0.0;
                d.dissolve = 0.0;
                aim(fx, c, d);
                if c.form == "Geyser" {
                    d.gp = Vec3::new(c.to.x, 0.0, c.to.z);
                    d.foot = d.gp;
                    d.hit = d.gp + Vec3::Y * 0.5;
                    d.hit_n = Vec3::Y;
                    d.axis = Vec3::Y;
                    d.floor_hit = true;
                    let gp = d.gp;
                    frame(d, gp);
                } else {
                    let hit = d.hit;
                    frame(d, hit);
                }
                d.h_max = l.height * sz.sqrt();
                // fast enough that the head always lands within the minimum sustain
                d.speed = l.speed.max(d.l / (c.durations.sustain * 0.7));
                d.r_ball = 0.24 * sz;
                d.rc = 0.34 * sz;
                d.rj = 0.13 * sz;
                d.h = self.acquire(fx, c, d, &l);
                d.light = fx.lights.acquire();
                let t = l.tint;
                let light_col = LinearRgba::rgb(t.red + (1.0 - t.red) * 0.55, t.green + (1.0 - t.green) * 0.55, t.blue + (1.0 - t.blue) * 0.55);
                if let Some(li) = light(fx, d.light) {
                    li.range = 6.0;
                    li.intensity = 0.0;
                    li.color = light_col;
                    li.pos = c.from;
                    li.end = None;
                }
                // the charge's droplets die on arrival in the orb
                d.attract = Some(fx.pool.add_force(Force::Attract { pos: c.from, strength: 60.0, softening: 0.5, swallow: 0.45, reach: 3.2 }));
                // where the charge lifts water from: the floor off to the caster's side
                let side = d.dir.cross(Vec3::Y).normalize_or(Vec3::X);
                d.pool_src = Vec3::new(c.from.x + side.x * 3.0, 0.05, c.from.z + side.z * 3.0);
            }
            CastPhase::Release => {
                if let Some(i) = d.attract.take() {
                    fx.pool.remove_force(i);
                }
                d.t0 = c.age;
                let (from, dir) = (c.from, d.dir);
                {
                    let e = d.e.as_mut().unwrap();
                    e.mist.pos = from;
                    e.mist.vel = dir * 2.0;
                    e.mist.size_scale = 0.7 * sz;
                    fx.pool.burst(&e.mist, 6.0 * l.mist);
                }
                fx.shake += 0.1;
                if c.form == "Geyser" {
                    // the orb dives into the floor at the target
                    d.t = (d.l / 22.0).clamp(0.25, 0.45);
                    d.v0 = lob(c.from, d.gp - Vec3::Y * 0.1, d.t);
                    d.t_end = d.t;
                    d.tb = 1.6 * d.t;
                    d.aer = 0.02;
                    d.r = d.r_ball * 0.72;
                    d.neck = 0.0;
                    d.spread_k = 0.0;
                    d.turb = 0.12;
                    d.whip = 0.0;
                    d.keep0 = 0.5;
                    d.keep1 = 0.9;
                    d.radial = 2.5;
                    d.bead = 0.012;
                    d.fan = 0.0;
                    d.fan_sp = 0.0;
                    d.plane = 0.0;
                } else {
                    d.t = d.a.distance(d.hit) / d.speed;
                    d.v0 = lob(d.a, d.hit, d.t);
                    d.t_end = d.t;
                    d.tb = 1.04 * d.t;
                    d.aer = 0.1;
                    d.r = d.rj;
                    d.neck = 1.1;
                    d.spread_k = 0.55;
                    d.turb = 0.05;
                    d.whip = l.whip;
                    d.keep0 = 0.35;
                    d.keep1 = 0.85;
                    d.radial = 3.6 * l.splash;
                    d.bead = 0.014;
                    d.fan = 0.5;
                    d.fan_sp = 7.5 * l.splash;
                    d.plane = 1.0;
                }
            }
            CastPhase::Impact => {
                d.t_imp = c.age;
                d.landed = false;
                if c.form == "Geyser" && d.erupt < 0.0 {
                    d.erupt = c.age - d.t0 - DOME;
                    d.dome = 0.0;
                    d.burst = true;
                    self.erupt_start(fx, c, d, &l);
                    self.burst_start(fx, c, d, &l);
                }
            }
            CastPhase::Done => {
                self.release_all(fx, d);
                let mut sh = self.shared.lock().unwrap();
                sh.live_casts = sh.live_casts.saturating_sub(1);
                if sh.live_casts == 0 {
                    for (i, r) in sh.rings.iter_mut().enumerate() {
                        r.live = false;
                        fx.shapes.get_mut(self.rings[i]).visible = false;
                    }
                }
            }
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let l = Look::read(s);
        // the targets are solid to the water
        fx.water.capsules.clear();
        for t in fx.targets {
            fx.water.capsules.push(target_capsule(t));
        }
        if c.phase == CastPhase::Charge {
            let k = c.t / c.durations.charge;
            let sz = l.size;
            d.ball = d.r_ball * sstep(0.0, 0.9, k).max(0.02);
            d.clock = c.age;
            // droplets lifted off the floor fly ballistic arcs that all land in the orb at release
            if k < 0.72 {
                let t = (c.durations.charge - c.t + 0.04).max(0.2);
                let (src, from) = (d.pool_src, c.from);
                let e = d.e.as_mut().unwrap();
                e.bead.vel = launch(src, from, t);
                e.bead.pos = src;
                e.bead.life_scale = t / 0.9 / 1.25;
                emit(fx, &mut e.bead, 240.0 * l.droplets, dt);
            }
            if let Some(li) = light(fx, d.light) {
                li.pos = c.from + Vec3::Y * 0.5 * sz;
                li.intensity = 5.0 * k;
            }
            if c.form == "Geyser" && k > 0.45 {
                // the ground at the target starts to bubble
                let g = d.gp;
                if let Some(dm) = d.h.and_then(|h| fx.water.get_mut(h)) {
                    dm.burst(g + Vec3::Y * 0.06, 0.14 * sz, Vec3::Y * 1.4, 0.0012 * sz.powi(3), 0.5, 0.9, 0.5);
                }
                {
                    let e = d.e.as_mut().unwrap();
                    e.spray_ring.pos = g;
                    e.spray_ring.radius = 0.45 * sz;
                    e.spray_ring.vel = Vec3::Y * 1.4;
                    e.spray_ring.radial = 0.6;
                    e.spray_ring.size_scale = 0.7;
                    emit(fx, &mut e.spray_ring, 14.0 * l.mist, dt);
                }
                d.splat -= dt;
                if d.splat <= 0.0 {
                    d.splat = 0.2;
                    wet_splat(fx, g.x, g.z, 1.2 * sz, 0.3 * l.wetness, c.seed as f32 + c.age * 7.0);
                }
            }
        } else if c.form == "Geyser" {
            self.update_geyser(fx, c, d, dt, &l);
        } else {
            let sustain = c.durations.sustain;
            self.update_lance(fx, c, d, dt, &l, sustain);
        }
        self.draw(fx, d, &l);
    }
}
