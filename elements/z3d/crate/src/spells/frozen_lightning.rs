//! Frozen Lightning (hybrid, ice + lightning), from Ultra Elements' frozen-lightning.js: a bolt
//! that freezes into a crystal lattice, then shatters.
//!
//! Charge: micro-arcs and ice motes gather on the focus while a frost ring creeps in at the target.
//! Strike: a stepped leader runs from the focus to the target, a return stroke and one restrike on
//! the same branches (sparks, shock, Lichtenberg burn). Freeze: a front races back from the target
//! along the channel and out along every branch; behind it each bolt segment becomes a faceted ice
//! crystal (rime spurs sprout off it), so the exact bolt hangs in the air as ice with its light
//! trapped inside, pulses running through it, mist pouring off it, frost on the floor and ice spikes
//! caging the target. Shatter: stress cracks flare, the lattice bursts from the target back to the
//! caster into tumbling crystals, shards and mist, and the trapped charge escapes as crawl arcs.
//!
//! The lattice is built on the CPU once per cast from the bolt's own path maths (the same hashes
//! and lattice noise as the bolt shader), so the ice lands on the bolt's branches.

use std::sync::Mutex;

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::mesh::PrimitiveTopology;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::noise::{pcg, urand};
use z3d_engine::vfx::shapes::{ATTRIBUTE_FX, FxBlend, ShapeDesc, ShapeId};
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::spikes::{Spike, SpikeMaterial};
use z3d_engine::vfx::{Emitter, Shape};

use super::hybrid::{TAU, emitter, lerp, punch, scale, smooth};
use crate::bolts::Bolt;
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const MAIN_SEG: usize = 28;
const BR_SEG: usize = 8;
const SUB_SEG: usize = 4;
const MAX_BR: usize = 8;
const MAX_SUB: usize = 6;
const MAX_SPUR: usize = 44;
const MAX_CRYSTALS: usize = MAIN_SEG + MAX_BR * BR_SEG + MAX_SUB * SUB_SEG + MAX_SPUR;
const LATTICES: usize = 2;
const N_CHARGE: usize = 3;
const MAX_CRAWL: usize = 6;
/// Leader, return stroke and restrike; then the freeze starts.
const STRIKE: f32 = 0.16;

const SHADER: &str = "embedded://z3d_pack_elements/spells/frozen_lightning.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "frozen_lightning.wesl");
}

// --- a mirror of the bolt's path (PCG hashes, piecewise-linear lattice noise) ----------------

fn lnoise(x: f32, salt: u32) -> f32 {
    let i = x.floor();
    let k = (i as i32 as u32).wrapping_add(salt);
    let (a, b) = (urand(k), urand(k.wrapping_add(1)));
    (a + (b - a) * (x - i)) * 2.0 - 1.0
}

fn frame(t: Vec3) -> (Vec3, Vec3) {
    let up = if t.y.abs() < 0.99 { Vec3::Y } else { Vec3::X };
    let u = t.cross(up).normalize();
    (u, t.cross(u))
}

#[allow(clippy::too_many_arguments)]
fn bolt_path(a: Vec3, b: Vec3, t: f32, seed: u32, jag: f32, freq: f32, octaves: u32, free_end: f32) -> Vec3 {
    let d = b - a;
    let len = d.length();
    let dir = d / len.max(1e-6);
    let (u, v) = frame(dir);
    let (mut n1, mut n2, mut amp, mut f) = (0.0, 0.0, 1.0, freq);
    for k in 0..octaves {
        let s = pcg(seed.wrapping_add(k.wrapping_mul(0x9E37_79B9)));
        n1 += amp * lnoise(t * f, s);
        n2 += amp * lnoise(t * f, s ^ 0x5bd1_e995);
        amp *= 0.5;
        f *= 2.0;
    }
    let env = len * jag * (std::f32::consts::PI * t * (1.0 - 0.5 * free_end)).sin().max(0.0).sqrt();
    a.lerp(b, t) + u * n1 * env + v * n2 * env
}

/// 25 to 50 degrees off `t`, at a random azimuth.
fn deviate(t: Vec3, h: u32) -> Vec3 {
    let th = (25.0 + 25.0 * urand(h.wrapping_add(1))).to_radians();
    let ph = TAU * urand(h.wrapping_add(2));
    let (u, v) = frame(t);
    t * th.cos() + u * (th.sin() * ph.cos()) + v * (th.sin() * ph.sin())
}

/// The lattice's own stream (keyed to the cast's seed, so a picture rebuilds the same ice).
struct Rnd(u32);

impl Rnd {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0 as f32 / 4_294_967_296.0
    }
}

/// The lattice's vertices, written once per cast.
#[derive(Default)]
struct Lattice {
    pos: Vec<[f32; 3]>,
    chunk: Vec<[f32; 4]>,
    axis: Vec<[f32; 4]>,
    info: Vec<[f32; 4]>,
    vel: Vec<[f32; 4]>,
    n: usize,
    max_front: f32,
}

struct Writer {
    c: Vec3,
    u: Vec3,
    tf: f32,
    seed: f32,
    kind: f32,
    r: f32,
    hl: f32,
    vel: Vec3,
}

impl Lattice {
    fn clear(&mut self) {
        self.pos.clear();
        self.chunk.clear();
        self.axis.clear();
        self.info.clear();
        self.vel.clear();
        self.n = 0;
        self.max_front = 0.0;
    }

    fn vert(&mut self, w: &Writer, p: Vec3) {
        self.pos.push(p.to_array());
        self.chunk.push([w.c.x, w.c.y, w.c.z, w.tf]);
        self.axis.push([w.u.x, w.u.y, w.u.z, w.r]);
        self.info.push([w.seed, w.hl, w.kind, 0.0]);
        self.vel.push([w.vel.x, w.vel.y, w.vel.z, 0.0]);
    }

    /// Outward winding (front faces face away from the crystal's centre).
    fn tri(&mut self, w: &Writer, a: Vec3, b: Vec3, c: Vec3) {
        let n = (b - a).cross(c - a);
        let cv = (a + b + c) / 3.0 - w.c;
        if n.dot(cv) >= 0.0 {
            self.vert(w, a);
            self.vert(w, b);
            self.vert(w, c);
        } else {
            self.vert(w, a);
            self.vert(w, c);
            self.vert(w, b);
        }
    }

    /// A hexagonal bipyramid from a to b, radius r, front time tf; its burst velocity is away from
    /// the lattice line.
    #[allow(clippy::too_many_arguments)]
    fn crystal(&mut self, a: Vec3, b: Vec3, r: f32, tf: f32, kind: u32, rnd: &mut Rnd, line_a: Vec3, line_b: Vec3, force: f32) {
        if self.n >= MAX_CRYSTALS {
            return;
        }
        let d = b - a;
        let len = d.length().max(1e-3);
        let u = d / len;
        let c = (a + b) * 0.5;
        let hl = len * 0.5;
        let tl = r * if kind == 2 { 2.5 } else { 1.1 };
        let tw = rnd.next() * TAU;
        let (e1, e2) = frame(u);
        let mut ring0 = [Vec3::ZERO; 6];
        let mut ring1 = [Vec3::ZERO; 6];
        let top = if kind == 2 { 0.6 } else { 0.92 };
        for k in 0..6 {
            let ang = tw + k as f32 * std::f32::consts::PI / 3.0;
            let rr = r * (0.88 + 0.24 * rnd.next());
            ring0[k] = c - u * hl + e1 * (ang.cos() * rr) + e2 * (ang.sin() * rr);
            ring1[k] = c + u * hl + e1 * (ang.cos() * rr * top) + e2 * (ang.sin() * rr * top);
        }
        let t0 = c - u * (hl + tl * (0.5 + 0.5 * rnd.next()));
        let t1 = c + u * (hl + tl * (0.7 + 0.6 * rnd.next()));
        // Burst: away from the lattice line, a kick up, some scatter.
        let ab = line_b - line_a;
        let h = ((c - line_a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let mut vel = c - (line_a + ab * h);
        vel.y = 0.0;
        if vel.length_squared() < 1e-4 {
            let x = rnd.next() - 0.5;
            let z = rnd.next() - 0.5;
            vel = Vec3::new(x, 0.0, z);
        }
        vel = vel.normalize() * (1.2 + 2.4 * rnd.next());
        vel.x += (rnd.next() - 0.5) * 1.6;
        vel.z += (rnd.next() - 0.5) * 1.6;
        vel.y = 0.8 + 2.2 * rnd.next();
        vel *= force;
        let w = Writer { c, u, tf, seed: rnd.next(), kind: kind as f32, r, hl: hl + tl, vel };
        for k in 0..6 {
            let j = (k + 1) % 6;
            self.tri(&w, ring0[k], ring0[j], ring1[j]);
            self.tri(&w, ring0[k], ring1[j], ring1[k]);
            self.tri(&w, ring1[k], ring1[j], t1);
            self.tri(&w, ring0[j], ring0[k], t0);
        }
        self.n += 1;
        self.max_front = self.max_front.max(tf);
    }

    /// A rime spur growing off a crystal at 35 to 70 degrees.
    #[allow(clippy::too_many_arguments)]
    fn spur(&mut self, a: Vec3, b: Vec3, r: f32, tf: f32, rnd: &mut Rnd, line_a: Vec3, line_b: Vec3, force: f32) {
        let u = (b - a).normalize();
        let (ub, vb) = frame(u);
        let ph = rnd.next() * TAU;
        let el = 0.6 + 0.6 * rnd.next();
        let dir = (ub * ph.cos() + vb * ph.sin()) * el.sin() + u * el.cos();
        let p = a.lerp(b, 0.2 + 0.6 * rnd.next());
        let q = p + dir * ((2.2 + 3.0 * rnd.next()) * r);
        let rr = r * (0.3 + 0.15 * rnd.next());
        self.crystal(p, q, rr, tf, 2, rnd, line_a, line_b, force);
    }

    fn mesh(&self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
        let degenerate = self.pos.is_empty();
        let one = |v: &Vec<[f32; 4]>| if degenerate { vec![[0.0; 4]; 3] } else { v.clone() };
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, if degenerate { vec![[0.0; 3]; 3] } else { self.pos.clone() });
        mesh.insert_attribute(ATTRIBUTE_FX[0], one(&self.chunk));
        mesh.insert_attribute(ATTRIBUTE_FX[1], one(&self.axis));
        mesh.insert_attribute(ATTRIBUTE_FX[2], one(&self.info));
        mesh.insert_attribute(ATTRIBUTE_FX[3], one(&self.vel));
        mesh
    }
}

#[derive(Clone)]
struct Emitters {
    mote: Emitter,
    e_mote: Emitter,
    t_mote: Emitter,
    mist: Emitter,
    line_mist: Emitter,
    glint: Emitter,
    line_glint: Emitter,
    shard: Emitter,
    chip: Emitter,
    spark: Emitter,
    line_spark: Emitter,
}

pub struct Kit {
    emitters: Emitters,
    lattices: [ShapeId; LATTICES],
    busy: Mutex<[bool; LATTICES]>,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let p = &*fx.pool;
    let k = |n: &str| format!("frozen-lightning.{n}");
    let emitters = Emitters {
        mote: emitter(p, &k("ice_mote"), Shape::Shell, 1.3, 0.1, -2.2),
        e_mote: emitter(p, &k("lightning_mote"), Shape::Shell, 1.8, 0.2, 0.0),
        t_mote: emitter(p, &k("ice_mote"), Shape::Shell, 1.6, 0.3, -1.2),
        mist: emitter(p, &k("mist"), Shape::Sphere, 0.3, 0.3, 0.0),
        line_mist: emitter(p, &k("mist"), Shape::Line, 0.12, 0.25, 0.0),
        glint: emitter(p, &k("glint"), Shape::Sphere, 0.2, 3.5, 2.0),
        line_glint: emitter(p, &k("glint"), Shape::Line, 0.15, 2.5, 0.0),
        shard: emitter(p, &k("shard"), Shape::Line, 0.12, 1.8, 2.5),
        chip: emitter(p, &k("chip"), Shape::Line, 0.1, 2.2, 2.0),
        spark: emitter(p, &k("spark"), Shape::Sphere, 0.15, 6.0, 3.0),
        line_spark: emitter(p, &k("spark"), Shape::Line, 0.05, 2.5, 0.0),
    };
    let lattices = [0, 1].map(|i| {
        let mut desc = ShapeDesc::new(format!("Frozen lightning lattice {i}"), Lattice::default().mesh(), SHADER, FxBlend::Refract);
        desc.vertex = Some(SHADER.into());
        desc.double_sided = false;
        fx.shapes.add(desc)
    });
    Kit { emitters, lattices, busy: Mutex::new([false; LATTICES]) }
}

struct Look {
    intensity: f32,
    branches: f32,
    jag: f32,
    thickness: f32,
    spurs: f32,
    freeze: f32,
    hold: f32,
    shatter: f32,
    mist: f32,
    glints: f32,
    frost: f32,
    core: LinearRgba,
    glow: LinearRgba,
    tint: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        Look {
            intensity: number(s, "intensity", 1.0),
            branches: number(s, "branches", 6.0),
            jag: number(s, "jag", 0.12),
            thickness: number(s, "thickness", 1.0),
            spurs: number(s, "spurs", 1.0),
            freeze: number(s, "freeze", 1.0),
            hold: number(s, "hold", 1.0),
            shatter: number(s, "shatter", 1.0),
            mist: number(s, "mist", 1.0),
            glints: number(s, "glints", 1.0),
            frost: number(s, "frost", 1.0),
            core: colour(s, "core", "#e6f4ff"),
            glow: colour(s, "glow", "#4fc8ff"),
            tint: colour(s, "tint", "#a8dcff"),
        }
    }

    fn glow_dim(&self) -> LinearRgba {
        scale(self.glow, 0.08)
    }

    fn light(&self) -> LinearRgba {
        lerp(self.glow, self.core, 0.4)
    }

    /// The shader's absorption, in-scatter, trapped light and core colours.
    fn uniforms(&self) -> [Vec4; 5] {
        let t = self.tint;
        let absorb = Vec3::new(-t.red.max(0.01).ln(), -t.green.max(0.01).ln(), -t.blue.max(0.01).ln()) * 6.0;
        let inscat = Vec3::new(t.red * t.red, t.green * t.green, t.blue * t.blue) * 0.6;
        let glow = Vec3::new(self.glow.red, self.glow.green, self.glow.blue) * 3.0;
        let core = Vec3::new(self.core.red, self.core.green, self.core.blue) * 4.0;
        [Vec4::new(1.31, self.frost, self.glints, 3.0), absorb.extend(0.0), inscat.extend(0.0), glow.extend(0.0), core.extend(0.0)]
    }
}

#[derive(Default)]
pub struct Cast {
    em: Option<Emitters>,
    lattice: Option<usize>,
    max_front: f32,
    bolt: Option<usize>,
    charge: [Option<usize>; N_CHARGE],
    crawl: Vec<usize>,
    l1: Option<usize>,
    l2: Option<usize>,
    /// L1 is a line light (during the strike).
    l1_line: bool,
    a: Vec3,
    b: Vec3,
    g: Vec3,
    front: Vec3,
    speed: f32,
    main_len: f32,
    strikes: u32,
    frozen: bool,
    reseed: f32,
    next_splat: f32,
    pulse_t: f32,
    /// The lattice shader's freeze, shatter and trap numbers.
    freeze: Vec4,
    trap: Vec4,
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, frost: f32, glow: f32, char: f32, pattern: Pattern, seed: f32, x2: f32, z2: f32, width: f32) {
    fx.ground.splat(Splat { x, z, radius, frost, glow, char, pattern, seed: seed % 1000.0, x2, z2, width, ..default() });
}

#[allow(clippy::too_many_arguments)]
fn shock(fx: &mut Fx, pos: Vec3, r0: f32, r1: f32, duration: f32, thickness: f32, distortion: f32, intensity: f32, ground: bool, color: LinearRgba) {
    fx.shocks.spawn(Shock { pos, radius0: r0, radius1: r1, duration, thickness, distortion, color, intensity, ground });
}

impl Kit {
    #[allow(clippy::too_many_arguments)]
    fn bolt(fx: &mut Fx, l: &Look, a: Vec3, b: Vec3, branches: u32, sub: u32, jag: f32, width: f32, glow_width: f32, reveal: f32, snap: bool) -> Option<usize> {
        let (seed, branch_seed) = (fx.seed_int(), fx.seed_int());
        fx.bolts.acquire(Bolt {
            a,
            b,
            branches,
            sub_branches: sub,
            jag,
            width,
            color: l.core,
            glow_color: l.glow_dim(),
            intensity: 0.0,
            glow_width,
            reveal,
            snap_to_floor: snap,
            seed,
            branch_seed,
            ..default()
        })
    }

    fn release_all(&self, fx: &mut Fx, d: &mut Cast) {
        if let Some(i) = d.bolt.take() {
            fx.bolts.release(i);
        }
        for h in d.charge.iter_mut() {
            if let Some(i) = h.take() {
                fx.bolts.release(i);
            }
        }
        for i in d.crawl.drain(..) {
            fx.bolts.release(i);
        }
        if let Some(i) = d.l1.take() {
            fx.lights.release(i);
        }
        if let Some(i) = d.l2.take() {
            fx.lights.release(i);
        }
        self.drop_lattice(fx, d);
    }

    fn drop_lattice(&self, fx: &mut Fx, d: &mut Cast) {
        if let Some(slot) = d.lattice.take() {
            fx.shapes.get_mut(self.lattices[slot]).visible = false;
            self.busy.lock().unwrap()[slot] = false;
        }
    }

    /// The frozen lattice of the bolt: main channel, branches, sub-branches, rime spurs.
    fn build_lattice(lat: &mut Lattice, h: &Bolt, a: Vec3, b: Vec3, l: &Look, d: &mut Cast, rnd: &mut Rnd) {
        lat.clear();
        let jag = h.jag;
        let l0 = a.distance(b);
        let seed = pcg(h.seed);
        let bseed = h.branch_seed;
        let nb = (h.branches as usize).min(MAX_BR);
        let ns = if nb > 0 { (h.sub_branches as usize).min(MAX_SUB) } else { 0 };
        let th = l.thickness;
        let force = l.shatter;
        let mp: Vec<Vec3> = (0..=MAIN_SEG).map(|i| bolt_path(a, b, i as f32 / MAIN_SEG as f32, seed, jag, 2.0, 7, 0.0)).collect();
        let len: f32 = (0..MAIN_SEG).map(|i| mp[i].distance(mp[i + 1])).sum();
        d.main_len = len;
        // The main channel freezes in 0.55 s whatever its length.
        d.speed = len / (0.55 / l.freeze);
        let mut from_b = len;
        let mut spurs = 0usize;
        for i in 0..MAIN_SEG {
            let sl = mp[i].distance(mp[i + 1]);
            from_b -= sl;
            let taper = 0.7 + 0.3 * (i as f32 / 6.0).min(1.0);
            let r = 0.11 * th * taper * (0.85 + 0.3 * rnd.next());
            let tf = (from_b + 0.5 * sl) / d.speed;
            lat.crystal(mp[i], mp[i + 1], r, tf, 0, rnd, a, b, force);
            if (spurs as f32) < MAX_SPUR as f32 * 0.6 && rnd.next() < 0.75 * l.spurs {
                lat.spur(mp[i], mp[i + 1], 0.1 * th, tf + 0.03, rnd, a, b, force);
                spurs += 1;
            }
        }
        // Branches, exactly where the bolt draws them.
        let mut br = [(Vec3::ZERO, Vec3::ZERO, 0u32, 0.0f32, 0.0f32); MAX_BR];
        for (bi, slot) in br.iter_mut().enumerate().take(nb) {
            let bh = pcg(bseed.wrapping_add((bi as u32).wrapping_mul(0x632B_E5AB)));
            let tb = 0.05 + 0.7 * urand(bh);
            let ba = bolt_path(a, b, tb, seed, jag, 2.0, 7, 0.0);
            let dir = (bolt_path(a, b, tb + 0.05, seed, jag, 2.0, 7, 0.0) - ba).normalize();
            let bl = (0.15 + 0.25 * urand(bh.wrapping_add(3))) * l0;
            let bb = ba + deviate(dir, bh) * bl;
            let bs = pcg(bh.wrapping_add(4));
            let btf = (1.0 - tb) * len / d.speed;
            *slot = (ba, bb, bs, bl, btf);
            let bp: Vec<Vec3> = (0..=BR_SEG).map(|k| bolt_path(ba, bb, k as f32 / BR_SEG as f32, bs, jag * 1.3, 2.0, 5, 1.0)).collect();
            for k in 0..BR_SEG {
                let tf = btf + (k as f32 + 0.5) / BR_SEG as f32 * bl / d.speed;
                let r = 0.065 * th * (1.0 - 0.55 * k as f32 / BR_SEG as f32);
                lat.crystal(bp[k], bp[k + 1], r, tf, 1, rnd, a, b, force);
                if spurs < MAX_SPUR && rnd.next() < 0.35 * l.spurs {
                    lat.spur(bp[k], bp[k + 1], 0.06 * th, tf + 0.03, rnd, a, b, force);
                    spurs += 1;
                }
            }
        }
        // Sub-branches off the branches.
        for j in 0..ns {
            let strand = 9 + j as u32;
            let (ba, bb, bs, bl, btf) = br[j % nb];
            let sh = pcg(bseed.wrapping_add(strand.wrapping_mul(0x2C1B_3C6D)));
            let ts = 0.1 + 0.6 * urand(sh);
            let q0 = bolt_path(ba, bb, ts, bs, jag * 1.3, 2.0, 5, 1.0);
            let dir = (bolt_path(ba, bb, ts + 0.1, bs, jag * 1.3, 2.0, 5, 1.0) - q0).normalize();
            let l2 = (0.3 + 0.3 * urand(sh.wrapping_add(3))) * bl;
            let sb = q0 + deviate(dir, sh) * l2;
            let s2 = pcg(sh.wrapping_add(4));
            let tf0 = btf + ts * bl / d.speed;
            let bp: Vec<Vec3> = (0..=SUB_SEG).map(|k| bolt_path(q0, sb, k as f32 / SUB_SEG as f32, s2, jag * 1.3, 1.5, 3, 1.0)).collect();
            for k in 0..SUB_SEG {
                let r = 0.042 * th * (1.0 - 0.5 * k as f32 / SUB_SEG as f32);
                lat.crystal(bp[k], bp[k + 1], r, tf0 + (k as f32 + 0.5) / SUB_SEG as f32 * l2 / d.speed, 1, rnd, a, b, force);
            }
        }
    }

    fn strike(&self, fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast) {
        d.a = c.from;
        d.b = c.to;
        if c.target.is_none() {
            d.b.y = d.b.y.max(0.02);
        }
        d.g = Vec3::new(d.b.x, 0.0, d.b.z);
        let nb = l.branches.round().max(0.0) as u32;
        d.bolt = Self::bolt(fx, l, d.a, d.b, nb, nb.min(MAX_SUB as u32), l.jag, 0.03, 12.0, 0.0, false);
        if let Some(li) = d.l1.and_then(|i| fx.lights.get_mut(i)) {
            li.pos = d.a;
            li.end = Some(d.b);
            li.range = 14.0;
            li.color = l.light();
        }
        d.l1_line = true;
        let slot = {
            let mut busy = self.busy.lock().unwrap();
            let s = busy.iter().position(|b| !b);
            if let Some(s) = s {
                busy[s] = true;
            }
            s
        };
        d.lattice = slot;
        let bolt = d.bolt.and_then(|i| fx.bolts.get(i)).cloned();
        match (bolt, slot) {
            (Some(h), Some(slot)) => {
                let mut rnd = Rnd((c.seed as i32 as u32).wrapping_mul(2_654_435_761).wrapping_add(12_345));
                let mut lat = Lattice::default();
                let (a, b) = (d.a, d.b);
                Self::build_lattice(&mut lat, &h, a, b, l, d, &mut rnd);
                d.max_front = lat.max_front;
                let shape = fx.shapes.get_mut(self.lattices[slot]);
                shape.set_mesh(lat.mesh());
                d.freeze = Vec4::new(-1.0, 0.12 / l.freeze, -1.0, 0.22);
                d.trap = Vec4::new(0.0, -9.0, 0.0, 0.0);
            }
            _ => {
                // The bolt pool was full: no ice.
                self.drop_lattice(fx, d);
                d.speed = 10.0;
                d.main_len = d.a.distance(d.b);
            }
        }
    }

    fn strike_burst(&self, fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, em: &mut Emitters) {
        let (b, g) = (d.b, d.g);
        fx.flash.add(0.4 * l.intensity);
        em.spark.pos = b;
        em.spark.vel = Vec3::Y;
        fx.pool.burst(&em.spark, 1400.0 * l.intensity);
        if let Some(p) = d.bolt.and_then(|i| fx.bolts.point(i, 0.75)) {
            em.line_spark.pos = p;
            em.line_spark.end = b;
            fx.pool.burst(&em.line_spark, 300.0);
        }
        splat(fx, g.x, g.z, 2.2, 1.6 * l.frost, 0.9, 0.4, Pattern::Lichtenberg, c.seed as f32, f32::NAN, f32::NAN, 0.0);
        splat(fx, g.x, g.z, 1.3, 1.8 * l.frost, 0.0, 0.0, Pattern::Radial, (c.seed + 11) as f32, f32::NAN, f32::NAN, 0.0);
        fx.impacts.add(ImpactKind::Electric, b, 2.2, 1.0, 2.0, Some(l.core));
        fx.impacts.add(ImpactKind::Frost, g, 3.4, 1.0, 7.0, Some(l.glow));
        shock(fx, g + Vec3::Y * 0.04, 0.3, 4.5, 0.45, 0.5, 0.05, 1.1, true, l.glow);
        fx.shake += 0.45;
        if !fx.reduced {
            punch(fx, 2.0, 0.06);
            fx.hitstop.start(0.05);
        }
        if let Some(li) = d.l2.and_then(|i| fx.lights.get_mut(i)) {
            li.pos = Vec3::new(b.x, b.y.max(0.5) + 0.3, b.z);
            li.range = 7.0;
            li.intensity = 40.0 * l.intensity;
        }
        // An ice cage: spikes erupt round the target as the front arrives there.
        let n = 5;
        let a0 = fx.rand() * TAU;
        for i in 0..n {
            let ang = a0 + i as f32 * TAU / n as f32 + (fx.rand() - 0.5) * 0.4;
            let r = 0.75 + 0.25 * fx.rand();
            let height = 0.9 + 0.6 * fx.rand();
            let radius = 0.24 + 0.08 * fx.rand();
            let delay = STRIKE + 0.04 * i as f32;
            fx.spikes.spawn(Spike {
                pos: Vec3::new(g.x + ang.cos() * r, 0.0, g.z + ang.sin() * r),
                dir: Vec3::new(-ang.cos() * 0.35, 1.0, -ang.sin() * 0.35),
                height,
                radius,
                material: SpikeMaterial::Ice,
                delay,
                rise: 0.16,
                life: c.durations.impact - delay + 0.08,
                crumble: 0.6,
                heat: 0.0,
                seed: Some((c.seed.wrapping_mul(31).wrapping_add(i * 7919)) & 0xff_ffff),
            });
        }
        let targets = fx.targets;
        for (i, t) in targets.iter().enumerate() {
            let dist = (t.pos.x - g.x).hypot(t.pos.z - g.z);
            if Some(i) == c.target || dist < 2.2 {
                fx.mark(t.entity, |s| {
                    s.shock = 1.0;
                    s.freeze = s.freeze.max(1.0 - 0.3 * dist / 2.2);
                });
            }
        }
    }

    fn shatter_lattice(&self, fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, em: &mut Emitters) {
        let (a, b, g) = (d.a, d.b, d.g);
        if let Some(i) = d.bolt.take() {
            fx.bolts.release(i);
        }
        em.line_glint.pos = a;
        em.line_glint.end = b;
        em.line_glint.vel = Vec3::new(0.0, 1.5, 0.0);
        fx.pool.burst(&em.line_glint, 700.0 * l.glints);
        em.shard.pos = b;
        em.shard.end = a;
        em.shard.vel = Vec3::new(0.0, 1.5, 0.0);
        em.shard.size_scale = 0.8;
        fx.pool.burst(&em.shard, 70.0 * l.shatter);
        em.chip.pos = b;
        em.chip.end = a;
        em.chip.vel = Vec3::Y;
        fx.pool.burst(&em.chip, 160.0 * l.shatter);
        em.line_mist.pos = a;
        em.line_mist.end = b;
        em.line_mist.vel = Vec3::new(0.0, -0.2, 0.0);
        em.line_mist.size_scale = 1.2;
        fx.pool.burst(&em.line_mist, 90.0 * l.mist);
        em.line_spark.pos = a;
        em.line_spark.end = b;
        fx.pool.burst(&em.line_spark, 400.0 * l.intensity);
        em.glint.pos = b;
        em.glint.vel = Vec3::new(0.0, 2.0, 0.0);
        fx.pool.burst(&em.glint, 300.0 * l.glints);
        shock(fx, g + Vec3::Y * 0.04, 0.3, 3.6, 0.4, 0.45, 0.04, 0.9, true, l.glow);
        shock(fx, b, 0.2, 2.6, 0.3, 0.4, 0.05, 0.0, false, l.glow);
        fx.impacts.add(ImpactKind::Frost, g, 2.6, 0.8, 5.0, Some(l.glow));
        if let Some(li) = d.l1.and_then(|i| fx.lights.get_mut(i)) {
            li.intensity = 28.0 * l.intensity;
        }
        if let Some(li) = d.l2.and_then(|i| fx.lights.get_mut(i)) {
            li.pos = b;
            li.intensity = 25.0 * l.intensity;
        }
        fx.flash.add(0.14 * l.intensity);
        fx.shake += 0.35;
        punch(fx, 1.2, 0.06);
        // The trapped charge escapes along the floor.
        d.crawl.clear();
        for i in 0..MAX_CRAWL {
            let ang = (i as f32 / MAX_CRAWL as f32) * TAU + fx.rand();
            let len = 1.2 + 1.6 * fx.rand();
            let from = g + Vec3::Y * 0.05;
            let to = Vec3::new(g.x + ang.cos() * len, 0.02, g.z + ang.sin() * len);
            if let Some(h) = Self::bolt(fx, l, from, to, 2, 2, 0.18, 0.012, 8.0, 1.0, true) {
                d.crawl.push(h);
            }
        }
        splat(fx, g.x, g.z, 1.8, 0.0, 0.7, 0.0, Pattern::Lichtenberg, (c.seed + 5) as f32, f32::NAN, f32::NAN, 0.0);
        let targets = fx.targets;
        for (i, t) in targets.iter().enumerate() {
            let dist = (t.pos.x - g.x).hypot(t.pos.z - g.z);
            if Some(i) == c.target || dist < 2.5 {
                fx.mark(t.entity, |s| s.shock = 1.0);
            }
        }
    }

    fn set_lattice(&self, fx: &mut Fx, l: &Look, d: &Cast) {
        if let Some(slot) = d.lattice {
            let u = l.uniforms();
            let shape = fx.shapes.get_mut(self.lattices[slot]);
            shape.params[0] = d.freeze;
            shape.params[1] = Vec4::new(7.0, 9.8, 0.0, 0.0);
            shape.params[2] = d.trap;
            shape.params[3..8].copy_from_slice(&u);
        }
    }
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        match phase {
            CastPhase::Charge => {
                self.release_all(fx, d);
                d.em = Some(self.emitters.clone());
                // Strike, freeze, hold; the shatter opens the aftermath.
                c.durations.impact = STRIKE + 0.75 / l.freeze + l.hold;
                for slot in d.charge.iter_mut() {
                    *slot = Self::bolt(fx, &l, c.from, c.from, 0, 0, 0.25, 0.012, 8.0, 1.0, false);
                }
                d.l1 = fx.lights.acquire();
                if let Some(li) = d.l1.and_then(|i| fx.lights.get_mut(i)) {
                    li.range = 7.0;
                    li.intensity = 0.0;
                    li.color = l.light();
                    li.end = None;
                    li.shadows = true;
                }
                d.l2 = fx.lights.acquire();
                if let Some(li) = d.l2.and_then(|i| fx.lights.get_mut(i)) {
                    li.range = 8.0;
                    li.intensity = 0.0;
                    li.color = lerp(l.glow, l.core, 0.2);
                    li.end = None;
                }
                d.l1_line = false;
                d.strikes = 0;
                d.frozen = false;
                d.reseed = 0.0;
                d.next_splat = 0.0;
                d.pulse_t = 0.0;
            }
            CastPhase::Impact => {
                for h in d.charge.iter_mut() {
                    if let Some(i) = h.take() {
                        fx.bolts.release(i);
                    }
                }
                self.strike(fx, c, &l, d);
            }
            CastPhase::Linger => {
                let Some(mut em) = d.em.take() else { return };
                self.shatter_lattice(fx, c, &l, d, &mut em);
                d.em = Some(em);
            }
            CastPhase::Done => self.release_all(fx, d),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let Some(mut em) = d.em.take() else { return };
        let l = Look::read(s);
        self.update_with(fx, c, d, &mut em, &l, dt);
        d.em = Some(em);
    }
}

impl Kit {
    fn update_with(&self, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, em: &mut Emitters, l: &Look, dt: f32) {
        let age = c.age;
        if c.phase == CastPhase::Charge {
            let k = c.t / c.durations.charge;
            // Micro-arcs over the focus, cold motes streaming in, a frost ring creeping in.
            d.reseed -= dt;
            for i in 0..N_CHARGE {
                let Some(h) = d.charge[i] else { continue };
                if d.reseed <= 0.0 {
                    let u1 = Vec3::new(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize_or(Vec3::Y);
                    let u2 = Vec3::new(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize_or(Vec3::Y);
                    let reach = 0.3 + 0.5 * k * fx.rand();
                    let seed = fx.seed_int();
                    if let Some(b) = fx.bolts.get_mut(h) {
                        b.a = c.from + u1 * 0.3;
                        b.b = c.from + u2 * reach;
                        b.seed = seed;
                    }
                }
                let on = if fx.rand() < 0.75 { 1.0 } else { 0.0 };
                if let Some(b) = fx.bolts.get_mut(h) {
                    b.intensity = 26.0 * l.intensity * (0.4 + 0.6 * k) * on;
                }
            }
            if d.reseed <= 0.0 {
                d.reseed = 0.05;
            }
            em.mote.pos = c.from;
            em.mote.vel = Vec3::ZERO;
            fx.pool.rate(&mut em.mote, 1100.0 * l.glints * k, dt);
            em.e_mote.pos = c.from;
            em.e_mote.vel = Vec3::ZERO;
            fx.pool.rate(&mut em.e_mote, 900.0 * k, dt);
            em.mist.pos = c.from;
            em.mist.vel = Vec3::new(0.0, -0.4, 0.0);
            em.mist.size_scale = 0.6;
            fx.pool.rate(&mut em.mist, 60.0 * l.mist, dt);
            if c.t >= d.next_splat {
                d.next_splat = c.t + 0.12;
                splat(fx, c.to.x, c.to.z, 2.4 - 1.5 * k, 0.9 * l.frost * k, 0.0, 0.0, Pattern::Ring, c.seed as f32 + c.t * 100.0, c.to.x, c.to.z, 0.35);
            }
            em.t_mote.pos = Vec3::new(c.to.x, 0.5, c.to.z);
            em.t_mote.vel = Vec3::new(0.0, 0.3, 0.0);
            fx.pool.rate(&mut em.t_mote, 500.0 * l.glints * k, dt);
            if let Some(li) = d.l1.and_then(|i| fx.lights.get_mut(i)) {
                li.pos = c.from;
                li.intensity = 11.0 * k * l.intensity * (0.8 + 0.2 * (age * 41.0).sin());
            }
            return;
        }
        if c.phase == CastPhase::Impact {
            let t = c.t;
            // The strike: leader, return stroke, one restrike on the same channel and branches.
            let mut bolt_intensity = 0.0;
            if let Some(m) = d.bolt {
                let mut burst = false;
                let mut restrike = false;
                let r1 = fx.rand();
                let r2 = fx.rand();
                if let Some(b) = fx.bolts.get_mut(m) {
                    if t < 0.07 {
                        b.reveal = t / 0.07;
                        b.intensity = 8.0 * l.intensity;
                    } else {
                        b.reveal = 1.0;
                        if d.strikes == 0 {
                            d.strikes = 1;
                            b.intensity = 75.0 * l.intensity;
                            burst = true;
                        } else if d.strikes == 1 && t >= 0.12 {
                            d.strikes = 2;
                            b.intensity = 55.0 * l.intensity;
                            restrike = true;
                        } else if t < STRIKE {
                            b.intensity *= (-dt * 18.0).exp();
                        } else {
                            // The light drains into the ice as the front passes, down to a trapped glow;
                            // it strains before the shatter.
                            let fr = (t - STRIKE) * d.speed / d.main_len.max(1.0);
                            let strain = smooth(c.durations.impact - 0.35, c.durations.impact, t);
                            let hold = 2.4 * l.intensity * (0.75 + 0.25 * (age * 23.0).sin() * (age * 7.1).sin()) * (1.0 + 2.5 * strain * r1);
                            b.intensity = hold.max(b.intensity.min(9.0 * l.intensity * (1.0 - fr)) * (0.75 + 0.25 * r2));
                        }
                    }
                    bolt_intensity = b.intensity;
                }
                if burst {
                    self.strike_burst(fx, c, l, d, em);
                }
                if restrike {
                    fx.flash.add(0.2 * l.intensity);
                }
            }
            let ft = (t - STRIKE).max(0.0);
            if let Some(slot) = d.lattice {
                fx.shapes.get_mut(self.lattices[slot]).visible = true;
                d.freeze.x = if t < STRIKE { -1.0 } else { ft };
                d.freeze.z = -1.0;
                d.pulse_t += dt;
                if ft > d.max_front + 0.15 {
                    d.frozen = true;
                }
                // Trapped light: a slow pulse runs from the target to the caster once frozen.
                let pulse = if d.frozen { (d.pulse_t * 1.4) % (d.max_front + 0.8) - 0.3 } else { -9.0 };
                d.trap = Vec4::new((0.7 + 0.35 * (age * 23.0).sin() * (age * 7.1).sin()) * l.intensity, pulse, smooth(c.durations.impact - 0.35, c.durations.impact, t), 1.6 * l.intensity);
                // Where the front is now: glints burst off it, mist pours off the frozen channel.
                let fr = (ft * d.speed / d.main_len.max(1.0)).min(1.0);
                if t >= STRIKE && fr < 1.0 {
                    d.front = d.b.lerp(d.a, fr);
                    em.glint.pos = d.front;
                    em.glint.vel = Vec3::new(0.0, 0.5, 0.0);
                    fx.pool.rate(&mut em.glint, 900.0 * l.glints, dt);
                    em.mist.pos = d.front;
                    em.mist.vel = Vec3::new(0.0, -0.6, 0.0);
                    em.mist.size_scale = 0.8;
                    fx.pool.rate(&mut em.mist, 90.0 * l.mist, dt);
                }
                if t >= STRIKE {
                    em.line_mist.pos = d.b;
                    em.line_mist.end = d.front;
                    em.line_mist.vel = Vec3::new(0.0, -0.35, 0.0);
                    em.line_mist.size_scale = 0.9;
                    fx.pool.rate(&mut em.line_mist, 70.0 * l.mist, dt);
                    em.line_glint.pos = d.b;
                    em.line_glint.end = d.front;
                    em.line_glint.vel = Vec3::new(0.0, 0.3, 0.0);
                    fx.pool.rate(&mut em.line_glint, 140.0 * l.glints, dt);
                }
                self.set_lattice(fx, l, d);
            }
            // Floor frost follows the front under the channel.
            if t >= STRIKE && t >= d.next_splat {
                d.next_splat = t + 0.1;
                let fr = (ft * d.speed / d.main_len.max(1.0)).min(1.0);
                let p = d.b.lerp(d.a, fr);
                splat(fx, d.b.x, d.b.z, 0.5, 0.55 * l.frost, 0.0, 0.0, Pattern::Line, (c.seed + 3) as f32, p.x, p.z, 0.5);
            }
            let (a, b) = (d.a, d.b);
            if let Some(li) = d.l1.and_then(|i| fx.lights.get_mut(i)) {
                if t < STRIKE {
                    li.intensity = bolt_intensity * 3.0;
                } else if d.l1_line {
                    // A line light this close to a polished floor mirrors as a hard streak: the strike
                    // only, then a point light in the lattice carries its trapped glow.
                    li.intensity *= (-dt / 0.05).exp();
                    if t > STRIKE + 0.2 {
                        d.l1_line = false;
                        li.end = None;
                        li.intensity = 0.0;
                        li.range = 7.0;
                        li.pos = a.lerp(b, 0.55) + Vec3::Y * 0.2;
                    }
                } else {
                    let fr = (ft * d.speed / d.main_len.max(1.0)).min(1.0);
                    li.intensity = 4.0 * l.intensity * fr * (0.8 + 0.2 * (age * 23.0).sin() * (age * 7.1).sin());
                }
            }
            // The cage glows from inside while the lattice holds.
            if let Some(li) = d.l2.and_then(|i| fx.lights.get_mut(i)) {
                li.intensity = (li.intensity * (-dt / 0.2).exp()).max(5.0 * l.intensity * (0.8 + 0.2 * (age * 19.0).sin() * (age * 7.3).sin()));
            }
            // The target stays frozen while caged.
            if let Some(t) = c.target.and_then(|i| fx.targets.get(i)).copied() {
                fx.mark(t.entity, |s| s.freeze = s.freeze.max(1.0));
            }
            return;
        }
        // Aftermath: the lattice bursts and falls; the escaped charge crawls over the floor.
        let fade = (1.0 - c.t / c.durations.linger).max(0.0);
        if d.lattice.is_some() {
            d.freeze.z = c.t;
            d.trap.x *= (-dt * 6.0).exp();
            d.trap.z *= (-dt * 10.0).exp();
            d.trap.w = 0.0;
            self.set_lattice(fx, l, d);
            if c.t > 1.4 + d.max_front * 0.25 {
                self.drop_lattice(fx, d);
            }
        }
        for &h in &d.crawl {
            let on = fx.rand() < 0.45 * fade + 0.1;
            let reseed = fx.rand() < 0.25;
            let seed = fx.seed_int();
            if let Some(b) = fx.bolts.get_mut(h) {
                b.intensity = if on { 30.0 * l.intensity * fade * fade } else { 0.0 };
                if reseed {
                    b.branch_seed = seed;
                }
            }
        }
        if c.t < 1.6 {
            em.mist.pos = Vec3::new(d.g.x, 0.3, d.g.z);
            em.mist.vel = Vec3::ZERO;
            em.mist.size_scale = 1.1;
            fx.pool.rate(&mut em.mist, 40.0 * l.mist * (1.0 - c.t / 1.6), dt);
        }
        for i in [d.l1, d.l2].into_iter().flatten() {
            if let Some(li) = fx.lights.get_mut(i) {
                li.intensity = if li.intensity > 0.05 { li.intensity * (-dt / 0.12).exp() } else { 0.0 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lattice_follows_the_bolt_and_freezes_from_the_target() {
        let h = Bolt { a: Vec3::new(0.0, 1.6, 12.0), b: Vec3::new(0.0, 0.0, 2.0), branches: 6, sub_branches: 6, jag: 0.12, seed: 123, branch_seed: 456, ..default() };
        let l = Look::read(&toml::Table::new());
        let mut d = Cast::default();
        let mut lat = Lattice::default();
        Kit::build_lattice(&mut lat, &h, h.a, h.b, &l, &mut d, &mut Rnd(99));
        assert!(lat.n > MAIN_SEG + 6 * BR_SEG && lat.n <= MAX_CRYSTALS, "{} crystals", lat.n);
        assert_eq!(lat.pos.len(), lat.n * 72);
        // The main channel runs along the bolt's own centreline.
        let mid = h.point(0.5, 0.0);
        assert!(lat.pos.iter().any(|p| Vec3::from(*p).distance(mid) < 0.3), "a crystal sits on the bolt's middle");
        // The front reaches the caster's end last.
        assert!((d.main_len / d.speed - 0.55).abs() < 1e-3);
        assert!(lat.max_front >= 0.5);
    }
}
