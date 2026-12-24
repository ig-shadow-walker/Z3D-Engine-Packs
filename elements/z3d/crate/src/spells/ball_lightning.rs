//! Ball Lightning. Charge: micro-arcs converge on the focus and a plasma sphere swells out of them
//! (overshoot), motes streaming in. Travel: a slow, wandering drift (a two-sine weave across the
//! line, a bob, jitter, speed surges). The sphere is an analytic shell of added light (a hot white
//! core, a chord-weighted body, noise-pushed arcs crawling over the front and back of the shell, a
//! soft sheath, wobble) inside a corona whose air shimmers. Three bolt filaments churn inside it.
//! It throws short snapped arcs at whatever is near: targets (shock) or the floor (a small
//! Lichtenberg burn), with a light at the strike end. Close to the target it destabilises: wobble,
//! flicker and arc rate climb, it shudders and swells. Impact: it collapses for 0.1 s, then
//! detonates: a stepped leader of branching bolts out from the centre (to the floor, the air and
//! any target in reach), a restrike, an expanding flash shell, a ground shock ring, a shock force
//! on loose particles, sparks and molten plasma beads, a Lichtenberg scorch and floor crawl arcs
//! (much longer over wet ground) that flicker out over the aftermath.
//!
//! Ported from Ultra Elements' ball-lightning.js (MIT, see the pack's LICENSE-ultra-elements).
//! Its settings, presets, timings and particle kinds are in `ball-lightning.spell.toml`.

use std::sync::Mutex;

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::trails::TrailId;
use z3d_engine::vfx::{Emitter, Force, FxBlend, ShapeDesc, ShapeId, Shape};

use crate::bolts::Bolt;
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const MAX_BALLS: usize = 3;
const N_FIL: usize = 3;
const N_ARC: usize = 2;
const MAX_BLAST: usize = 14;
const MAX_CRAWL: usize = 8;
const COLLAPSE: f32 = 0.1;
const TAU: f32 = std::f32::consts::TAU;
const BODY: &str = "embedded://z3d_pack_elements/spells/ball_lightning_body.wesl";
const HALO: &str = "embedded://z3d_pack_elements/spells/ball_lightning_halo.wesl";
/// The default colour impacts get when given none (the original's scorch).
const SCORCH: LinearRgba = LinearRgba::rgb(1.0, 0.4, 0.1);

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "ball_lightning_body.wesl");
    embedded_asset!(app, "ball_lightning_halo.wesl");
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn back_out(x: f32) -> f32 {
    let u = x - 1.0;
    1.0 + 2.70158 * u * u * u + 1.70158 * u * u
}

fn flicker(t: f32, s: f32) -> f32 {
    0.8 + 0.2 * (t * 31.0 + s).sin() * (t * 13.7 + s * 0.3).sin() + 0.07 * (t * 71.0 + s).sin()
}

fn lerp(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::rgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

fn scale(a: LinearRgba, k: f32) -> LinearRgba {
    LinearRgba::rgb(a.red * k, a.green * k, a.blue * k)
}

fn rgb(c: LinearRgba) -> Vec4 {
    Vec4::new(c.red, c.green, c.blue, 0.0)
}

/// The settings, read from the file (with the cast's preset).
struct Look {
    size: f32,
    speed: f32,
    wander: f32,
    intensity: f32,
    arcs: f32,
    reach: f32,
    instability: f32,
    blast: f32,
    bolts: usize,
    sparks: f32,
    core: LinearRgba,
    glow: LinearRgba,
    plasma: LinearRgba,
    glow_dim: LinearRgba,
    light: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        let core = colour(s, "core", "#eef3ff");
        let glow = colour(s, "glow", "#5b78ff");
        Look {
            size: number(s, "size", 1.0),
            speed: number(s, "speed", 3.6),
            wander: number(s, "wander", 1.0),
            intensity: number(s, "intensity", 1.0),
            arcs: number(s, "arcs", 1.0),
            reach: number(s, "reach", 5.5),
            instability: number(s, "instability", 1.0),
            blast: number(s, "blast", 1.0),
            bolts: number(s, "bolts", 12.0).round().clamp(0.0, MAX_BLAST as f32) as usize,
            sparks: number(s, "sparks", 1.0),
            core,
            glow,
            plasma: colour(s, "plasma", "#a48dff"),
            glow_dim: scale(glow, 0.08),
            light: lerp(core, glow, 0.55),
        }
    }
}

/// The spell's emitters (each cast works on its own copy) and its three plasma balls.
pub struct BallLightning {
    kit: Kit,
    bodies: [ShapeId; MAX_BALLS],
    halos: [ShapeId; MAX_BALLS],
    free: Mutex<[bool; MAX_BALLS]>,
}

#[derive(Clone)]
struct Kit {
    spark: Emitter,
    drip: Emitter,
    bead: Emitter,
    mote: Emitter,
    ozone: Emitter,
    smoke: Emitter,
    line_spark: Emitter,
}

#[derive(Default, Clone, Copy)]
struct Arc {
    h: Option<usize>,
    age: f32,
    life: f32,
    dir: Vec3,
}

/// One cast's state.
#[derive(Default)]
pub struct Cast {
    kit: Option<Kit>,
    ball: Option<usize>,
    fil: [Option<usize>; N_FIL],
    arcs: [Arc; N_ARC],
    blast: [Option<usize>; MAX_BLAST],
    nb: usize,
    crawl: [Option<usize>; MAX_CRAWL],
    nc: usize,
    l1: Option<usize>,
    l2: Option<usize>,
    force: Option<usize>,
    trail: Option<TrailId>,
    perp: Vec3,
    g: Vec3,
    arc_end: Vec3,
    s: f32,
    dist: f32,
    amp: f32,
    ph1: f32,
    ph2: f32,
    ph3: f32,
    next_arc: f32,
    reseed: f32,
    inst: f32,
    r: f32,
    kick: f32,
    arc_light: f32,
    det: bool,
    boom: f32,
    restrike: bool,
    wet: bool,
    bseed: f32,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> BallLightning {
    let kind = |name: &str| fx.pool.kind(&format!("ball-lightning.{name}")).unwrap_or(0);
    let kit = Kit {
        spark: Emitter::new(kind("spark"), Shape::Sphere, 0.12, 5.0, 3.0),
        drip: Emitter::new(kind("spark"), Shape::Sphere, 0.25, 1.2, 0.0),
        bead: Emitter::new(kind("bead"), Shape::Sphere, 0.2, 3.5, 2.5),
        mote: Emitter::new(kind("mote"), Shape::Shell, 1.5, 0.15, 0.0),
        ozone: Emitter::new(kind("ozone"), Shape::Sphere, 0.35, 0.3, 0.0),
        smoke: Emitter::new(kind("smoke"), Shape::Disk, 1.1, 0.4, 0.0),
        line_spark: Emitter::new(kind("spark"), Shape::Line, 0.04, 2.0, 0.0),
    };
    let mut sphere: Mesh = Sphere::new(1.0).mesh().ico(4).unwrap_or_else(|_| Sphere::new(1.0).mesh().uv(32, 16));
    let n = sphere.count_vertices();
    sphere.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; n]);
    let quad: Mesh = Rectangle::new(2.0, 2.0).into();
    let bodies = std::array::from_fn(|i| {
        let mut d = ShapeDesc::new(format!("Ball lightning {i}"), sphere.clone(), BODY, FxBlend::Add);
        d.vertex = Some(BODY.into());
        d.double_sided = false;
        fx.shapes.add(d)
    });
    let halos = std::array::from_fn(|i| {
        let mut d = ShapeDesc::new(format!("Ball lightning corona {i}"), quad.clone(), HALO, FxBlend::Refract);
        d.reads_depth = true;
        fx.shapes.add(d)
    });
    BallLightning { kit, bodies, halos, free: Mutex::new([true; MAX_BALLS]) }
}

impl BallLightning {
    fn take_ball(&self) -> Option<usize> {
        let mut free = self.free.lock().unwrap();
        let i = free.iter().position(|f| *f)?;
        free[i] = false;
        Some(i)
    }

    fn drop_ball(&self, fx: &mut Fx, b: Option<usize>) {
        if let Some(i) = b {
            fx.shapes.get_mut(self.bodies[i]).visible = false;
            fx.shapes.get_mut(self.halos[i]).visible = false;
            self.free.lock().unwrap()[i] = true;
        }
    }

    /// Shows ball `b`: centre, radius, intensity, wobble, instability, veins, flash, halo extent
    /// (radii) / intensity / shimmer (metres).
    #[allow(clippy::too_many_arguments)]
    fn pose(&self, fx: &mut Fx, l: &Look, b: usize, c: Vec3, r: f32, i: f32, wob: f32, inst: f32, veins: f32, flash: f32, hx: f32, hi: f32, hd: f32, seed: f32) {
        let t = fx.time;
        let body = fx.shapes.get_mut(self.bodies[b]);
        body.visible = true;
        body.params[0] = c.extend(r);
        body.params[1] = Vec4::new(t, wob, seed, inst);
        body.params[2] = Vec4::new(i, 0.36 + 0.14 * inst, veins, flash);
        body.params[3] = rgb(l.core);
        body.params[4] = rgb(l.glow);
        body.params[5] = rgb(l.plasma);
        let camera = fx.camera;
        let halo = fx.shapes.get_mut(self.halos[b]);
        halo.visible = true;
        halo.transform = Transform::from_translation(c).looking_at(camera, Vec3::Y).with_scale(Vec3::splat(r * hx));
        // The quad faces the camera along +z: looking_at turns -z towards it, so flip.
        halo.transform.rotate_local_y(std::f32::consts::PI);
        halo.params[0] = c.extend(r);
        halo.params[1] = Vec4::new(hx, hi, hd, t);
        halo.params[3] = rgb(l.core);
        halo.params[4] = rgb(l.glow);
    }

    fn release_all(&self, fx: &mut Fx, d: &mut Cast) {
        for h in d.fil.iter_mut().chain(d.blast.iter_mut()).chain(d.crawl.iter_mut()) {
            if let Some(i) = h.take() {
                fx.bolts.release(i);
            }
        }
        for a in &mut d.arcs {
            if let Some(i) = a.h.take() {
                fx.bolts.release(i);
            }
        }
        d.nb = 0;
        d.nc = 0;
        for l in [d.l1.take(), d.l2.take()].into_iter().flatten() {
            fx.lights.release(l);
        }
        if let Some(f) = d.force.take() {
            fx.pool.remove_force(f);
        }
        if let Some(t) = d.trail.take() {
            fx.trails.release(t);
        }
        self.drop_ball(fx, d.ball.take());
    }
}

#[allow(clippy::too_many_arguments)]
fn bolt(fx: &mut Fx, l: &Look, a: Vec3, b: Vec3, branches: u32, sub: u32, jag: f32, width: f32, glow_width: f32, reveal: f32, snap: bool) -> Option<usize> {
    let (seed, branch_seed) = (fx.seed_int(), fx.seed_int());
    fx.bolts.acquire(Bolt { a, b, branches, sub_branches: sub, jag, width, color: l.core, glow_color: l.glow_dim, intensity: 0.0, glow_width, reveal, snap_to_floor: snap, seed, branch_seed, ..Bolt::default() })
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, heat: f32, char: f32, glow: f32, seed: u32) {
    fx.ground.splat(Splat { x, z, radius, heat, char, glow, pattern: Pattern::Lichtenberg, seed: (seed % 1000) as f32, ..default() });
}

#[allow(clippy::too_many_arguments)]
fn shock(fx: &mut Fx, l: &Look, pos: Vec3, r0: f32, r1: f32, dur: f32, thick: f32, dist: f32, intensity: f32, ground: bool) {
    fx.shocks.spawn(Shock { pos, radius0: r0, radius1: r1, duration: dur, thickness: thick, distortion: dist, color: l.glow, intensity, ground });
}

fn light(fx: &mut Fx, slot: Option<usize>, f: impl FnOnce(&mut z3d_engine::vfx::EffectLight)) {
    if let Some(l) = slot.and_then(|i| fx.lights.get_mut(i)) {
        f(l);
    }
}

fn set_bolt(fx: &mut Fx, slot: Option<usize>, f: impl FnOnce(&mut Bolt)) {
    if let Some(b) = slot.and_then(|i| fx.bolts.get_mut(i)) {
        f(b);
    }
}

/// The drift: a two-sine weave across the line and a bob, both pinned at the ends.
fn path_at(c: &CastCtx, d: &Cast, l: &Look, s: f32) -> Vec3 {
    let env = (std::f32::consts::PI * s.min(1.0)).sin();
    let w = l.wander;
    let lat = d.amp * w * env * (0.65 * (TAU * 1.15 * s + d.ph1).sin() + 0.35 * (TAU * 2.6 * s + d.ph2).sin());
    let mut out = c.from.lerp(c.to, s.min(1.0)) + d.perp * lat;
    out.y += 0.35 * w * env * (TAU * 1.7 * s + d.ph3).sin();
    out
}

impl Spell for BallLightning {
    type Cast = Cast;

    /// Slow wandering flight; it detonates on reaching the target or touching anything solid.
    fn travel(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) -> Option<bool> {
        let l = Look::read(s);
        let surge = (c.t / 0.6).min(1.0) * (1.0 + 0.28 * (c.t * 2.3 + d.ph2).sin());
        d.s += l.speed * surge * dt / d.dist;
        let before = c.pos;
        c.pos = path_at(c, d, &l, d.s);
        let j = 0.035 * l.size * (1.0 + 2.5 * d.inst * l.instability);
        c.pos += Vec3::new((c.age * 7.3).sin(), (c.age * 9.1 + 1.0).sin(), (c.age * 6.7 + 2.0).sin()) * j;
        if dt > 0.0 {
            c.vel = (c.pos - before) / dt;
        }
        c.travelled += before.distance(c.pos);
        d.inst = smooth(0.0, 1.0, 1.0 - (1.0 - d.s) * d.dist / 3.2);
        let r = d.r * 0.7;
        let solid = c.pos.y < r
            || fx.targets.iter().any(|t| {
                let flat = Vec2::new(c.pos.x - t.pos.x, c.pos.z - t.pos.z).length();
                flat < 0.35 + r && c.pos.y > t.pos.y - r && c.pos.y < t.top + r
            });
        Some(d.s >= 1.0 || (c.travelled > 1.0 && solid) || c.t > c.durations.sustain)
    }

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        match phase {
            CastPhase::Charge => {
                self.release_all(fx, d);
                // Tint the spell's sparks and beads to the look.
                if let Some(id) = fx.pool.kind("ball-lightning.spark") {
                    fx.pool.set_colors(id, lerp(l.core, l.glow, 0.15), lerp(l.glow, l.core, 0.25));
                }
                if let Some(id) = fx.pool.kind("ball-lightning.bead") {
                    fx.pool.set_colors(id, l.core, lerp(l.plasma, l.glow, 0.4));
                }
                d.kit = Some(self.kit.clone());
                d.ball = self.take_ball();
                for slot in d.fil.iter_mut() {
                    *slot = bolt(fx, &l, c.from, c.from, 0, 0, 0.25, 0.008 * l.size, 7.0, 1.0, false);
                }
                d.l1 = fx.lights.acquire();
                light(fx, d.l1, |li| {
                    li.range = 9.0;
                    li.intensity = 0.0;
                    li.color = l.light;
                    li.shadows = true;
                });
                d.l2 = fx.lights.acquire();
                light(fx, d.l2, |li| {
                    li.range = 8.0;
                    li.intensity = 0.0;
                    li.color = lerp(l.core, l.glow, 0.3);
                });
                d.force = Some(fx.pool.add_force(Force::Attract { pos: c.from, strength: 20.0, softening: 0.5, swallow: 0.15, reach: 3.0 }));
                d.s = 0.0;
                d.inst = 0.0;
                d.r = 0.0;
                d.kick = 0.0;
                d.arc_light = 0.0;
                d.reseed = 0.0;
                d.det = false;
                d.boom = 0.0;
                d.restrike = false;
                d.next_arc = 0.25;
                d.ph1 = fx.rand() * TAU;
                d.ph2 = fx.rand() * TAU;
                d.ph3 = fx.rand() * TAU;
                d.bseed = (c.seed % 97) as f32 * 0.37;
            }
            CastPhase::Release => {
                d.dist = c.from.distance(c.to).max(1.0);
                d.perp = c.dir.cross(Vec3::Y);
                if d.perp.length_squared() < 1e-6 {
                    d.perp = Vec3::X;
                }
                d.perp = d.perp.normalize();
                d.amp = (0.16 * d.dist).min(1.7);
                fx.shake += 0.1;
                if let Some(k) = d.kit.as_mut() {
                    k.spark.pos = c.from;
                    k.spark.vel = c.dir * 2.0;
                    fx.pool.burst(&k.spark, 80.0 * l.sparks);
                }
                if let Some(f) = d.force {
                    fx.pool.set_force(f, Force::Attract { pos: c.from, strength: 6.0, softening: 0.5, swallow: 0.0, reach: 1.6 });
                }
                // A faint ionised wake that draws the meander.
                d.trail = fx.trails.acquire();
                if let Some(t) = d.trail.and_then(|t| fx.trails.get_mut(t)) {
                    t.width = 0.2 * l.size;
                    t.intensity = 2.2 * l.intensity;
                    t.glow = 4.0;
                    t.glow_intensity = 0.4;
                    t.fade_time = 0.5;
                    t.distortion = 0.04;
                    t.color = lerp(l.glow, l.core, 0.3);
                }
            }
            CastPhase::Impact => {
                for a in &mut d.arcs {
                    if let Some(i) = a.h.take() {
                        fx.bolts.release(i);
                    }
                }
                if let Some(t) = d.trail.take() {
                    fx.trails.release(t);
                }
            }
            CastPhase::Done => self.release_all(fx, d),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let l = Look::read(s);
        let Some(mut kit) = d.kit.take() else { return };
        self.update_with(&l, fx, c, d, &mut kit, dt);
        d.kit = Some(kit);
    }
}

impl BallLightning {
    fn update_with(&self, l: &Look, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, k: &mut Kit, dt: f32) {
        let fl = flicker(c.age, (c.seed % 17) as f32);
        let r0 = 0.32 * l.size;
        let cpos = c.pos;
        d.kick *= (-dt * 22.0).exp();
        d.arc_light *= (-dt * 30.0).exp();
        if c.phase == CastPhase::Charge {
            let kk = c.t / c.durations.charge;
            let grow = back_out(smooth(0.08, 0.85, kk));
            d.r = r0 * grow.max(0.02);
            if let Some(b) = d.ball {
                self.pose(fx, l, b, cpos, d.r, (0.35 + 0.75 * kk) * fl * l.intensity, 0.08, 0.0, 0.4 + 0.6 * kk, 0.0, 3.4, 1.6 * kk * l.intensity, 0.02 * kk, d.bseed);
            }
            // Micro-arcs converge from a shrinking shell into the forming ball, reseeded at 20 Hz.
            d.reseed -= dt;
            let reseed = d.reseed <= 0.0;
            for h in d.fil {
                let Some(h) = h else { continue };
                let dir = Vec3::new(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize_or(Vec3::Y);
                let seed = fx.seed_int();
                let on = if fx.rand() < 0.75 { 1.0 } else { 0.0 };
                set_bolt(fx, Some(h), |b| {
                    if reseed {
                        b.a = cpos + dir * (1.1 - 0.75 * kk) * l.size;
                        b.b = cpos;
                        b.seed = seed;
                        b.branches = 1;
                        b.sub_branches = 1;
                    }
                    b.intensity = 26.0 * l.intensity * (0.3 + 0.7 * kk) * on;
                });
            }
            if reseed {
                d.reseed = 0.05;
            }
            k.mote.pos = cpos;
            k.mote.vel = Vec3::ZERO;
            fx.pool.rate(&mut k.mote, 1700.0 * l.sparks * kk, dt);
            light(fx, d.l1, |li| {
                li.pos = cpos;
                li.intensity = 12.0 * kk * fl * l.intensity;
            });
            if let Some(f) = d.force {
                fx.pool.set_force(f, Force::Attract { pos: cpos, strength: 20.0, softening: 0.5, swallow: 0.15, reach: 3.0 });
            }
            return;
        }

        if c.phase == CastPhase::Travel {
            let inst = d.inst * l.instability;
            // Shudders, pulses and swells as it destabilises.
            let r = r0 * (1.0 + 0.04 * (c.age * 11.0).sin() + 0.1 * inst * (c.age * 37.0).sin() * (c.age * 5.3).sin() + 0.12 * inst);
            d.r = r;
            let i = (0.9 + 0.35 * inst) * (fl + 0.35 * d.kick) * l.intensity;
            if let Some(b) = d.ball {
                self.pose(fx, l, b, cpos, r, i, 0.06 + 0.2 * inst, inst, 1.0 + 1.3 * inst, 0.25 * d.kick, 3.4, (1.5 + 0.8 * d.kick + inst) * l.intensity, 0.03 * l.size, d.bseed);
            }
            // Filaments churn inside the shell.
            d.reseed -= dt;
            let reseed = d.reseed <= 0.0;
            for (n, h) in d.fil.iter().enumerate() {
                let Some(h) = *h else { continue };
                let fi = n as f32;
                let th = c.age * (1.3 + 0.45 * fi) * (1.0 + inst) + fi * 2.1;
                let ph = (c.age * (0.9 + 0.3 * fi) + fi).sin() * 1.2;
                let dir = Vec3::new(ph.cos() * th.cos(), ph.sin(), ph.cos() * th.sin());
                let (s1, s2) = (fx.seed_int(), fx.seed_int());
                let jitter = 0.6 + 0.4 * fx.rand();
                set_bolt(fx, Some(h), |b| {
                    b.a = cpos - dir * 0.25 * r;
                    b.b = cpos + dir * 0.95 * r;
                    if reseed {
                        b.seed = s1;
                        b.branch_seed = s2;
                        b.branches = 2;
                        b.sub_branches = 0;
                        b.jag = 0.3;
                    }
                    b.intensity = (30.0 + 20.0 * inst) * l.intensity * jitter;
                });
            }
            if reseed {
                d.reseed = 0.06 - 0.03 * inst;
            }
            // Snapped arcs.
            d.next_arc -= dt;
            if d.next_arc <= 0.0 && l.arcs > 0.0 {
                if let Some(slot) = d.arcs.iter().position(|a| a.h.is_none()) {
                    spawn_arc(fx, c, l, d, k, slot);
                }
                d.next_arc = (0.36 - 0.24 * inst.min(1.0)) * (0.6 + 0.8 * fx.rand()) / l.arcs;
            }
            update_arcs(fx, c, l, d, dt);
            // Sheds sparks, beads and ozone along the way.
            k.drip.pos = cpos;
            k.drip.radius = r;
            k.drip.vel = c.vel * 0.3;
            fx.pool.rate(&mut k.drip, (30.0 + 90.0 * inst) * l.sparks, dt);
            k.bead.pos = cpos;
            k.bead.radius = 0.8 * r;
            k.bead.vel = c.vel * 0.2;
            fx.pool.rate(&mut k.bead, (5.0 + 20.0 * inst) * l.sparks, dt);
            k.ozone.pos = cpos;
            k.ozone.vel = Vec3::new(0.0, 0.2, 0.0);
            fx.pool.rate(&mut k.ozone, 45.0, dt);
            if let Some(t) = d.trail {
                fx.trails.push(t, cpos);
            }
            let (kick, arc_light, arc_end) = (d.kick, d.arc_light, d.arc_end);
            light(fx, d.l1, |li| {
                li.pos = cpos;
                li.intensity = (13.0 + 8.0 * inst + 22.0 * kick) * fl * l.intensity;
            });
            light(fx, d.l2, |li| {
                li.pos = cpos.lerp(arc_end, 0.7);
                li.intensity = 22.0 * arc_light * l.intensity;
            });
            if let Some(f) = d.force {
                fx.pool.set_force(f, Force::Attract { pos: cpos, strength: 6.0, softening: 0.5, swallow: 0.0, reach: 1.6 });
            }
            return;
        }

        // Impact: collapse, then detonate; impact and linger: the blast plays out.
        if !d.det {
            let kk = (c.t / COLLAPSE).min(1.0);
            let r = d.r * (1.0 - 0.55 * kk * kk * kk);
            if let Some(b) = d.ball {
                self.pose(fx, l, b, cpos, r, (1.3 + 3.0 * kk * kk) * l.intensity, 0.25 * (1.0 - kk), 1.0, 2.4 * (1.0 - kk), 0.6 * kk, 3.4, (2.5 + 4.0 * kk) * l.intensity, 0.05 * l.size, d.bseed);
            }
            for h in d.fil {
                let on = if fx.rand() < 0.8 { 1.0 } else { 0.0 };
                let seed = fx.seed_int();
                set_bolt(fx, h, |b| {
                    b.b = cpos;
                    b.intensity = 30.0 * l.intensity * on;
                    b.seed = seed;
                });
            }
            light(fx, d.l1, |li| li.intensity = (20.0 + 40.0 * kk) * l.intensity);
            if let Some(f) = d.force {
                fx.pool.set_force(f, Force::Attract { pos: cpos, strength: 40.0, softening: 0.5, swallow: 0.0, reach: 3.0 });
            }
            if c.t >= COLLAPSE {
                self.detonate(fx, c, l, d, k);
            }
            return;
        }
        d.boom += dt;
        let a = d.boom;
        let bl = l.blast;
        let fade = if c.phase == CastPhase::Linger { (1.0 - c.t / c.durations.linger).max(0.0) } else { 1.0 };
        // The flash shell: swells fast, burns out eased.
        if let Some(b) = d.ball {
            if a > 0.55 {
                self.drop_ball(fx, Some(b));
                d.ball = None;
            } else {
                let out = 1.0 - smooth(0.12, 0.55, a);
                self.pose(
                    fx,
                    l,
                    b,
                    cpos,
                    d.r * (0.45 + 2.6 * bl * (1.0 - (-a * 13.0).exp())),
                    (0.5 + 2.2 * (-a / 0.05).exp()) * out * l.intensity,
                    0.3,
                    1.0,
                    2.2 * out,
                    0.06 * (-a / 0.04).exp(),
                    2.6,
                    3.2 * out * out * l.intensity,
                    0.06 * out * l.size,
                    d.bseed,
                );
            }
        }
        // Stepped leader out from the centre, then return stroke, one restrike, decay.
        let restriking = !d.restrike && a >= 0.16;
        for i in 0..d.nb {
            let Some(h) = d.blast[i] else { continue };
            let seed = fx.seed_int();
            let mut dead = false;
            set_bolt(fx, Some(h), |b| {
                if a < 0.07 {
                    b.reveal = a / 0.07;
                    b.intensity = 10.0 * l.intensity;
                } else {
                    b.reveal = 1.0;
                    if restriking {
                        b.branch_seed = seed;
                        b.intensity = 55.0 * l.intensity;
                    } else if a < 0.07 + dt * 1.5 {
                        b.intensity = 75.0 * l.intensity;
                    } else {
                        b.intensity *= (-dt * 13.0).exp();
                    }
                    dead = b.intensity < 0.2;
                }
            });
            if dead {
                fx.bolts.release(h);
                d.blast[i] = None;
            }
        }
        if restriking {
            d.restrike = true;
            fx.flash.add(if fx.reduced { (0.18 * l.intensity).min(0.15) } else { 0.18 * l.intensity });
            k.spark.pos = cpos;
            k.spark.vel = Vec3::Y;
            fx.pool.burst(&k.spark, 500.0 * l.sparks);
            light(fx, d.l1, |li| li.intensity = 130.0 * l.intensity);
        }
        // Floor crawl flickers out over the aftermath.
        for h in d.crawl.into_iter().take(d.nc) {
            let on = fx.rand() < 0.4 * fade + 0.1;
            let reseed = fx.rand() < 0.2;
            let seed = fx.seed_int();
            set_bolt(fx, h, |b| {
                b.intensity = if on { 32.0 * l.intensity * fade } else { 0.0 };
                if reseed {
                    b.branch_seed = seed;
                }
            });
        }
        if let Some(f) = d.force {
            if a < 0.45 {
                fx.pool.set_force(f, Force::Shell { pos: cpos, radius: 0.5 + 9.0 * bl * (a / 0.45).powf(0.4), width: 1.2, strength: 45.0 * (1.0 - a / 0.45) });
            } else {
                fx.pool.remove_force(f);
                d.force = None;
            }
        }
        let linger = c.phase == CastPhase::Linger;
        light(fx, d.l1, |li| {
            li.intensity *= (-dt / 0.13).exp();
            if linger {
                li.intensity = li.intensity.max(3.0 * fl * fade * l.intensity);
            }
        });
        light(fx, d.l2, |li| li.intensity *= (-dt / 0.09).exp());
        if linger && fade > 0.3 {
            k.ozone.pos = d.g.with_y(0.4);
            k.ozone.radius = 1.2;
            k.ozone.vel = Vec3::new(0.0, 0.3, 0.0);
            fx.pool.rate(&mut k.ozone, 70.0 * fade, dt);
        }
    }

    fn detonate(&self, fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, k: &mut Kit) {
        d.det = true;
        d.boom = 0.0;
        let cp = c.pos;
        d.g = Vec3::new(cp.x, 0.0, cp.z);
        let g = d.g;
        let (bl, s) = (l.blast, l.size);
        for h in d.fil.iter_mut() {
            if let Some(i) = h.take() {
                fx.bolts.release(i);
            }
        }
        d.wet = fx.ground.at(g.x, g.z)[2] > 0.3;
        // Radial bolts: to every target in reach first, then the floor and the air.
        let n = l.bolts.min(MAX_BLAST);
        d.nb = 0;
        let mut splats = 0;
        let targets: Vec<Vec3> = fx.targets.iter().map(|t| t.pos).collect();
        for t in &targets {
            if d.nb >= n {
                break;
            }
            if Vec2::new(t.x - cp.x, t.z - cp.z).length() < 5.5 * bl {
                let end = Vec3::new(t.x, t.y + 0.6 + 0.9 * fx.rand(), t.z);
                add_blast(fx, l, d, k, cp, end, 0.024);
            }
        }
        let a0 = fx.rand() * TAU;
        let mut kk = 0;
        while d.nb < n {
            let ang = a0 + kk as f32 * 2.4 + (fx.rand() - 0.5) * 0.5;
            let end = if kk % 5 < 3 {
                // Grounded.
                let r = (2.2 + 3.0 * fx.rand()) * bl;
                let e = Vec3::new(cp.x + ang.cos() * r, 0.01, cp.z + ang.sin() * r);
                if splats < 6 {
                    let seed = fx.seed_int();
                    splat(fx, e.x, e.z, 0.9 * s, 0.3, 0.7, 0.3, seed);
                    splats += 1;
                }
                e
            } else {
                // Into the air.
                let el = 0.1 + 0.55 * fx.rand();
                let r = (2.4 + 2.0 * fx.rand()) * bl;
                Vec3::new(cp.x + ang.cos() * el.cos() * r, cp.y + el.sin() * r, cp.z + ang.sin() * el.cos() * r)
            };
            let before = d.nb;
            add_blast(fx, l, d, k, cp, end, 0.02);
            kk += 1;
            if d.nb == before {
                break;
            }
        }
        // Floor crawl, much further over wet ground.
        d.nc = 0;
        let n_crawl = MAX_CRAWL.min(6);
        for i in 0..n_crawl {
            let ang = (i as f32 / n_crawl as f32) * TAU + fx.rand();
            let len = if d.wet { 4.0 + 5.0 * fx.rand() } else { 1.2 + 1.8 * fx.rand() } * bl;
            let a = g.with_y(0.05);
            let b = Vec3::new(g.x + ang.cos() * len, 0.02, g.z + ang.sin() * len);
            if let Some(h) = bolt(fx, l, a, b, 2, 2, 0.18, 0.012, 8.0, 1.0, true) {
                d.crawl[d.nc] = Some(h);
                d.nc += 1;
            }
        }
        // A burn, not a neon decal: real Lichtenberg marks glow for milliseconds, then stay as char.
        splat(fx, g.x, g.z, 3.2 * bl, 0.8, 1.0, 0.3, c.seed);
        if d.wet {
            splat(fx, g.x, g.z, 6.0 * bl, 0.0, 0.0, 0.7, c.seed + 777);
        }
        fx.impacts.add(ImpactKind::Electric, g, 3.4 * bl, 0.25, 0.7, Some(l.core));
        fx.impacts.add(ImpactKind::Scorch, g, 2.4 * bl, 0.9, 9.0, Some(SCORCH));
        shock(fx, l, g.with_y(0.04), 0.3, 6.0 * bl, 0.45, 0.5, 0.05, 1.3, true);
        shock(fx, l, cp, 0.2, 3.4 * bl, 0.32, 0.5, 0.07, 0.0, false);
        k.spark.pos = cp;
        k.spark.vel = Vec3::new(0.0, 1.5, 0.0);
        fx.pool.burst(&k.spark, 2000.0 * l.sparks);
        k.bead.pos = cp;
        k.bead.vel = Vec3::new(0.0, 2.5, 0.0);
        fx.pool.burst(&k.bead, 140.0 * l.sparks);
        k.smoke.pos = g.with_y(0.3);
        fx.pool.burst(&k.smoke, 150.0);
        k.ozone.pos = cp;
        k.ozone.radius = 0.8;
        k.ozone.vel = Vec3::new(0.0, 0.5, 0.0);
        fx.pool.burst(&k.ozone, 120.0);
        light(fx, d.l1, |li| {
            li.pos = cp;
            li.range = 18.0 * bl;
            li.intensity = 220.0 * l.intensity;
        });
        light(fx, d.l2, |li| {
            li.pos = g.with_y(0.3);
            li.range = 9.0 * bl;
            li.intensity = 50.0 * l.intensity;
        });
        if let Some(f) = d.force {
            fx.pool.set_force(f, Force::Shell { pos: cp, radius: 0.5, width: 1.2, strength: 45.0 });
        }
        fx.flash.add(if fx.reduced { (0.42 * l.intensity).min(0.15) } else { 0.42 * l.intensity });
        fx.shake += 0.6;
        if !fx.reduced {
            fx.punch.add(2.5, 0.07);
            fx.hitstop.start(0.06);
        }
        let rd = 4.5 * bl;
        let target = c.target;
        let hits: Vec<(Entity, f32)> = fx
            .targets
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                let dist = Vec2::new(t.pos.x - cp.x, t.pos.z - cp.z).length();
                (Some(i) == target || dist < rd).then(|| (t.entity, (1.0 - dist / rd).max(0.0)))
            })
            .collect();
        for (e, kk) in hits {
            fx.mark(e, |st| {
                st.shock = 1.0;
                st.burn = st.burn.max(0.35 * kk);
            });
        }
    }
}

fn add_blast(fx: &mut Fx, l: &Look, d: &mut Cast, k: &mut Kit, c: Vec3, end: Vec3, width: f32) {
    if d.nb >= MAX_BLAST {
        return;
    }
    let dir = (end - c).normalize_or(Vec3::Y);
    let a = c + dir * d.r * 0.4;
    let Some(h) = bolt(fx, l, a, end, 5, 7, 0.13, width * l.size, 11.0, 0.0, false) else { return };
    d.blast[d.nb] = Some(h);
    d.nb += 1;
    // Sparks shed down the outer half of each bolt.
    if d.nb <= 6
        && let Some(mid) = fx.bolts.point(h, 0.5)
    {
        k.line_spark.pos = mid;
        k.line_spark.end = end;
        fx.pool.burst(&k.line_spark, 120.0 * l.sparks);
    }
}

/// A snapped arc to the nearest target in reach, else the floor.
fn spawn_arc(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, k: &mut Kit, slot: usize) {
    let cp = c.pos;
    let r = d.r;
    let mut best = l.reach * l.size;
    let mut hit: Option<(Entity, Vec3)> = None;
    let targets: Vec<(Entity, Vec3)> = fx.targets.iter().map(|t| (t.entity, t.pos)).collect();
    for (e, p) in targets {
        let dist = Vec2::new(p.x - cp.x, p.z - cp.z).length() - 0.35;
        if dist < best && fx.rand() < 0.8 {
            best = dist;
            hit = Some((e, Vec3::new(p.x, p.y + 0.7 + 0.8 * fx.rand(), p.z)));
        }
    }
    let end = match hit {
        Some((_, p)) => p,
        None => {
            let ang = fx.rand() * TAU;
            let rr = (0.3 + 1.1 * fx.rand()) * l.size + 0.25 * cp.y;
            Vec3::new(cp.x + ang.cos() * rr, 0.01, cp.z + ang.sin() * rr)
        }
    };
    let dir = (end - cp).normalize_or(Vec3::NEG_Y);
    let a = cp + dir * r * 0.9;
    let len = a.distance(end);
    let jag = 0.15 + 0.04 * fx.rand();
    let Some(h) = bolt(fx, l, a, end, if len > 2.5 { 5 } else { 2 }, if len > 2.5 { 6 } else { 2 }, jag, (0.012 + 0.003 * len.min(5.0)) * l.size, 10.0, 1.0, false) else { return };
    let life = 0.1 + 0.08 * fx.rand();
    d.arcs[slot] = Arc { h: Some(h), age: 0.0, life, dir };
    // Contact: sparks, a burn, a shocked target.
    k.spark.pos = end;
    k.spark.vel = -dir * 1.5;
    fx.pool.burst(&k.spark, 110.0 * l.sparks);
    d.kick = 1.0;
    d.arc_light = 1.0;
    d.arc_end = end;
    match hit {
        None => {
            let seed = fx.seed_int();
            splat(fx, end.x, end.z, 0.55 * l.size, 0.25, 0.55, 0.35, seed);
        }
        Some((e, _)) => fx.mark(e, |st| st.shock = 1.0),
    }
}

fn update_arcs(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, dt: f32) {
    let cp = c.pos;
    let r = d.r;
    for a in &mut d.arcs {
        let Some(h) = a.h else { continue };
        a.age += dt;
        if a.age > a.life {
            fx.bolts.release(h);
            a.h = None;
            continue;
        }
        let on = if fx.rand() < 0.8 { 1.0 } else { 0.15 };
        let reseed = fx.rand() < 0.35;
        let seed = fx.seed_int();
        let (dir, age, life) = (a.dir, a.age, a.life);
        set_bolt(fx, Some(h), |b| {
            b.a = cp + dir * r * 0.9;
            b.intensity = on * 70.0 * (1.0 - age / life).sqrt() * l.intensity;
            if reseed {
                b.branch_seed = seed;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ball_swells_past_its_size_and_settles() {
        // The original's back-out ease: overshoots, ends at exactly 1.
        assert!((back_out(1.0) - 1.0).abs() < 1e-6);
        assert!(back_out(0.0).abs() < 1e-6);
        let peak = (0..100).map(|i| back_out(i as f32 / 100.0)).fold(0.0, f32::max);
        assert!(peak > 1.05 && peak < 1.15, "overshoot {peak}");
        // Its flicker stays round 0.8.
        for i in 0..200 {
            let f = flicker(i as f32 * 0.013, 3.0);
            assert!((0.53..=1.07).contains(&f), "{f}");
        }
    }
}
