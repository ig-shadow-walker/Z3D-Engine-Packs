//! Portal (void), after Ultra Elements' void/portal.js. Two linked portals: A opens between the
//! caster and the target, facing the caster; B opens behind the target, facing it. Each opens as
//! a vertical slit of light that tears wide, then its membrane clears into a view out of the other
//! portal (`portal_surface.wesl`). A stream of motes pours from the focus into A (each dies on its
//! plane) and out of B one flight time later into the target's back, splashing on what it hits.
//! Round each rim an orbit force spins sparks; loose particles are pulled into A and blown out of
//! B; violet lights, void sigils on the floor, corruption. Then the rims go unstable and each
//! squeezes shut into a slit and pops.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::sigils::{SigilId, SigilStyle};
use z3d_engine::vfx::{EffectLight, Emitter, Force, FxBlend, ParticlePool, Shape, ShapeDesc, ShapeId};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const SURFACE: &str = "embedded://z3d_pack_elements/spells/portal_surface.wesl";
const RING: &str = "embedded://z3d_pack_elements/spells/portal_ring.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "portal_surface.wesl");
    embedded_asset!(app, "portal_ring.wesl");
}

/// Casts at once, two portals each.
const MAX: usize = 2;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The stream window.
fn win(x: f32, ti: f32) -> f32 {
    smooth(0.0, 0.12, x) * (1.0 - smooth(ti - 0.5, ti - 0.3, x))
}

fn back_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.4 * x * x * x + 1.4 * x * x
}

fn lerp(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::rgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

fn hex(c: LinearRgba) -> String {
    let s = Srgba::from(c);
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(s.red), b(s.green), b(s.blue))
}

/// The settings, read from the file (with the cast's preset).
struct P {
    size: f32,
    reach: f32,
    speed: f32,
    stream: f32,
    sparks: f32,
    clarity: f32,
    swirl: f32,
    ripple: f32,
    corruption: f32,
    rim: LinearRgba,
    core: LinearRgba,
}

impl P {
    fn read(s: &toml::Table) -> P {
        P {
            size: number(s, "size", 1.0),
            reach: number(s, "reach", 1.0),
            speed: number(s, "speed", 16.0),
            stream: number(s, "stream", 1.0),
            sparks: number(s, "sparks", 1.0),
            clarity: number(s, "clarity", 1.0),
            swirl: number(s, "swirl", 1.0),
            ripple: number(s, "ripple", 1.0),
            corruption: number(s, "corruption", 1.0),
            rim: colour(s, "rim", "#9a4dff"),
            core: colour(s, "core", "#efe4ff"),
        }
    }
}

/// The spell, set up once: a surface and a glow ring for each of the four portals.
pub struct Kit {
    shapes: [(ShapeId, ShapeId); MAX * 2],
    busy: AtomicU32,
    tinted: Mutex<String>,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let shapes = [0, 1, 2, 3].map(|i| {
        let surface = fx.shapes.add(ShapeDesc::new(format!("Portal {i}"), Rectangle::new(2.0, 2.0).into(), SURFACE, FxBlend::Refract));
        let ring = fx.shapes.add(ShapeDesc::new(format!("Portal {i} glow"), Rectangle::new(2.0, 2.0).into(), RING, FxBlend::Refract));
        (surface, ring)
    });
    Kit { shapes, busy: AtomicU32::new(0), tinted: Mutex::new(String::new()) }
}

impl Kit {
    fn take_slot(&self) -> Option<usize> {
        let mut cur = self.busy.load(Ordering::Relaxed);
        loop {
            let i = (0..MAX).find(|i| cur & (1 << i) == 0)?;
            match self.busy.compare_exchange(cur, cur | (1 << i), Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => return Some(i),
                Err(now) => cur = now,
            }
        }
    }

    fn free_slot(&self, i: usize) {
        self.busy.fetch_and(!(1 << i), Ordering::Relaxed);
    }

    /// The stream's, jet's, splash's and sparks' colours follow the rim and core settings.
    fn retint(&self, pool: &mut ParticlePool, p: &P) {
        let key = format!("{}{}", hex(p.rim), hex(p.core));
        let mut last = self.tinted.lock().unwrap();
        if *last == key {
            return;
        }
        *last = key;
        let white = LinearRgba::WHITE;
        let colors = [
            ("stream", p.core, lerp(p.core, p.rim, 0.8)),
            ("jet", p.core, p.rim),
            ("splash", lerp(p.core, white, 0.5), p.rim),
            ("spark", p.core, p.rim),
        ];
        for (name, c0, c1) in colors {
            let name = format!("portal.{name}");
            let Some(mut kind) = pool.kind(&name).and_then(|id| pool.kind_data(id)).map(|k| k.kind.clone()) else { continue };
            kind.color = [hex(c0), hex(c1)];
            let _ = pool.register(&name, kind);
        }
    }
}

/// The cast's emitters (made when it starts, so kinds loaded later are found).
struct Emitters {
    stream: Emitter,
    jet: Emitter,
    spark: Emitter,
    splash: Emitter,
    mote_in: Emitter,
    mote_out: Emitter,
    pop: Emitter,
    smoke: Emitter,
}

impl Emitters {
    fn new(pool: &ParticlePool) -> Emitters {
        let kind = |name: &str| pool.kind(name).unwrap_or(0);
        let mut mote_out = Emitter::new(kind("void.mote"), Shape::Cone, 0.15, 0.4, 2.6);
        mote_out.angle = 0.9;
        Emitters {
            stream: Emitter::new(kind("portal.stream"), Shape::Line, 0.05, 0.0, 0.0),
            jet: Emitter::new(kind("portal.jet"), Shape::Line, 0.05, 0.7, 0.0),
            spark: Emitter::new(kind("portal.spark"), Shape::Line, 0.03, 0.5, 0.0),
            splash: Emitter::new(kind("portal.splash"), Shape::Sphere, 0.15, 3.0, 3.0),
            mote_in: Emitter::new(kind("void.mote"), Shape::Shell, 2.2, 0.3, -1.6),
            mote_out,
            pop: Emitter::new(kind("void.spark"), Shape::Shell, 0.25, 2.0, 7.0),
            smoke: Emitter::new(kind("void.smoke"), Shape::Sphere, 0.4, 0.6, 1.5),
        }
    }
}

/// One portal.
#[derive(Default, Clone)]
struct Portal {
    c: Vec3,
    n: Vec3,
    u: Vec3,
    radius: f32,
    ox: f32,
    clarity: f32,
    ripple: f32,
    gain: f32,
    instab: f32,
    seed: f32,
    light: Option<usize>,
    sigil: Option<SigilId>,
    orbit: Option<usize>,
    /// How far the view out of it looks.
    look: f32,
}

impl Portal {
    fn v(&self) -> Vec3 {
        self.n.cross(self.u)
    }
}

/// What one cast keeps between frames.
#[derive(Default)]
pub struct Cast {
    em: Option<Emitters>,
    slot: Option<usize>,
    q: [Portal; 2],
    hit: Option<usize>,
    attr: Option<usize>,
    push: Option<usize>,
    hit_t: f32,
    popped: u8,
    released: bool,
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

fn flash(fx: &mut Fx, amount: f32) {
    let a = if fx.reduced && amount > 0.3 { amount.min(0.15) } else { amount };
    fx.flash.add(a);
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, amount: f32, pattern: Pattern, seed: f32, width: f32) {
    fx.ground.splat(Splat { x, z, radius, corruption: amount, pattern, seed: seed % 100.0, width, ..default() });
}

fn shock(fx: &mut Fx, pos: Vec3, r1: f32, distortion: f32) {
    fx.shocks.spawn(Shock { pos, radius0: 0.15, radius1: r1, duration: 0.45, thickness: 0.5, distortion, ground: false, ..default() });
}

/// A between the caster and the target facing the caster; B behind the target on the camera's
/// side, facing the target's torso.
fn place(d: &mut Cast, c: &CastCtx, p: &P, camera: Vec3) {
    let r0 = p.size;
    let mut h = Vec3::new(c.to.x - c.from.x, 0.0, c.to.z - c.from.z);
    if h.length_squared() < 1e-4 {
        h = Vec3::NEG_Z;
    }
    let h = h.normalize();
    let side = h.cross(Vec3::Y);
    let dist = Vec2::new(c.to.x - c.from.x, c.to.z - c.from.z).length();
    let a = &mut d.q[0];
    a.c = c.from + h * (2.8f32.min(dist * 0.35));
    a.c.y = c.from.y.max(r0 + 0.45);
    a.n = -h;
    let sg = {
        let s = (camera - c.to).dot(side).signum();
        if s == 0.0 { 1.0 } else { s }
    };
    let b = &mut d.q[1];
    b.c = c.to + h * (2.8 * p.reach) + side * (sg * 1.5 * p.reach);
    b.c.y = r0 + 0.55;
    let aim = Vec3::new(c.to.x, c.to.y.clamp(0.9, 1.4), c.to.z);
    b.n = (aim - b.c).normalize_or(-h);
    for (i, q) in d.q.iter_mut().enumerate() {
        q.u = Vec3::Y.cross(q.n).normalize_or(Vec3::X);
        q.seed = (c.seed % 997) as f32 * 0.37 + i as f32 * 13.1;
    }
    // How far each view looks: out of B at the target, out of A back at the caster.
    d.q[0].look = d.q[1].c.distance(aim).max(0.5);
    d.q[1].look = d.q[0].c.distance(c.from).max(0.5);
}

/// A portal's look over the cast's own clock (lag: B trails A a little); the collapse's time.
fn animate(q: &mut Portal, c: &CastCtx, p: &P, lag: f32) -> f32 {
    let t = c.age - lag;
    let tc = c.durations.charge;
    let te = tc + c.durations.impact;
    let slit = smooth(0.15, 0.38, t);
    let open = back_out((t - 0.4) / 0.55);
    q.radius = p.size * slit;
    q.ox = 0.03 + 0.97 * open.max(0.0);
    q.clarity = p.clarity * smooth(0.75, 1.25, t);
    q.gain = slit * (1.9 - 0.9 * smooth(0.4, 0.9, t)) * (0.9 + 0.1 * (c.age * 37.0 + lag * 10.0).sin());
    q.ripple = 0.0;
    q.instab = 0.0;
    let rel = c.age - tc - lag;
    if rel > 0.0 && t < te + 0.1 {
        q.ripple = p.ripple * smooth(0.0, 0.2, rel) * (1.0 - smooth(c.durations.impact - 0.45, c.durations.impact, rel));
    }
    let tl = t - te;
    if tl > 0.0 {
        q.instab = smooth(0.0, 0.5, tl);
        q.clarity *= 1.0 - smooth(0.2, 0.55, tl);
        let close = smooth(0.5, 0.88, tl);
        q.ox = (q.ox * (1.0 - close)).max(0.03);
        q.radius *= 1.0 - 0.25 * close;
        q.gain *= 1.0 + 1.6 * q.instab + 2.0 * close;
        if tl >= 0.9 {
            q.radius = 0.0;
        }
    }
    tl
}

/// A line of emission across portal q's face through `o` at angle `f`.
fn comb(q: &Portal, o: Vec3, f: f32, half: f32, em: &mut Emitter) {
    let a = q.u * (f.cos() * half) + q.v() * (f.sin() * half);
    em.pos = o + a;
    em.end = o - a;
}

fn pop(fx: &mut Fx, em: &mut Emitters, q: &Portal, c: &CastCtx, p: &P, i: usize) {
    em.pop.pos = q.c;
    em.pop.radial = 7.0 * p.size;
    fx.pool.burst(&em.pop, 500.0 * p.sparks + 150.0);
    em.smoke.pos = q.c;
    em.smoke.size_scale = 0.6 * p.size;
    fx.pool.burst(&em.smoke, 14.0);
    shock(fx, q.c, 3.2 * p.size, 0.07);
    splat(fx, q.c.x, q.c.z, 1.4 * p.size, 1.6 * p.corruption, Pattern::Radial, (c.seed as usize + i) as f32, 0.0);
    if let Some(l) = light(fx, q.light) {
        l.intensity = 40.0;
        l.range = 9.0;
    }
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let p = P::read(s);
        self.retint(fx.pool, &p);
        match phase {
            CastPhase::Charge => {
                d.em = Some(Emitters::new(fx.pool));
                d.slot = self.take_slot();
                d.hit = fx.lights.acquire();
                d.attr = Some(fx.pool.add_force(Force::Attract { pos: c.from, strength: 0.0, softening: 0.4, swallow: 0.2, reach: 5.0 }));
                d.push = Some(fx.pool.add_force(Force::Push { pos: c.to, dir: Vec3::Y, speed: 0.0, radius: 1.0, length: 4.0, grip: 0.0 }));
                d.hit_t = 0.0;
                d.popped = 0;
                d.released = false;
                if let Some(l) = light(fx, d.hit) {
                    l.range = 6.0;
                    l.intensity = 0.0;
                    l.color = p.rim;
                }
                if d.slot.is_none() {
                    return;
                }
                place(d, c, &p, fx.camera);
                for (i, q) in d.q.iter_mut().enumerate() {
                    q.radius = 0.0;
                    q.light = fx.lights.acquire();
                    if let Some(l) = q.light.and_then(|k| fx.lights.get_mut(k)) {
                        l.range = 7.5;
                        l.intensity = 0.0;
                        l.shadows = true;
                        l.color = p.rim;
                    }
                    q.sigil = fx.sigils.acquire(SigilStyle::Void);
                    if let Some(sg) = q.sigil.and_then(|id| fx.sigils.get_mut(id)) {
                        sg.pos = Vec3::new(q.c.x, 0.03, q.c.z);
                        sg.normal = Vec3::Y;
                        sg.radius = 1.3 * p.size;
                        sg.seed = q.seed.floor();
                        sg.color = p.rim;
                        sg.intensity = 0.0;
                        sg.reveal = 0.0;
                    }
                    let axis = q.n * if i == 0 { 1.0 } else { -1.0 };
                    q.orbit = Some(fx.pool.add_force(Force::Orbit { pos: q.c, axis, gm: 0.0, inner: 0.25, outer: 1.9 * p.size, grip: 0.0 }));
                }
            }
            CastPhase::Release => {
                fx.shake += 0.18;
                flash(fx, 0.08);
                if d.slot.is_none() {
                    return;
                }
                let Some(mut em) = d.em.take() else { return };
                for (i, q) in d.q.clone().iter().enumerate() {
                    shock(fx, q.c, 3.0 * p.size, 0.06);
                    splat(fx, q.c.x, q.c.z, 1.5 * p.size, 1.2 * p.corruption, Pattern::Ring, (c.seed as usize + i) as f32, 0.35);
                    fx.impacts.add(ImpactKind::Corruption, Vec3::new(q.c.x, 0.3, q.c.z), 1.8 * p.size, 0.7, 6.0, Some(p.rim));
                    em.pop.pos = q.c;
                    em.pop.radial = 4.0;
                    fx.pool.burst(&em.pop, 120.0 * p.sparks);
                }
                d.em = Some(em);
            }
            CastPhase::Done => {
                for f in [d.attr.take(), d.push.take()].into_iter().flatten() {
                    fx.pool.remove_force(f);
                }
                if let Some(l) = d.hit.take() {
                    fx.lights.release(l);
                }
                for q in &mut d.q {
                    if let Some(l) = q.light.take() {
                        fx.lights.release(l);
                    }
                    if let Some(sg) = q.sigil.take() {
                        fx.sigils.release(sg);
                    }
                    if let Some(f) = q.orbit.take() {
                        fx.pool.remove_force(f);
                    }
                    q.radius = 0.0;
                }
                if let Some(i) = d.slot.take() {
                    self.draw(fx, &p, d, i);
                    self.free_slot(i);
                }
            }
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let p = P::read(s);
        let Some(slot) = d.slot else { return };
        let Some(mut em) = d.em.take() else { return };
        update(&p, fx, c, d, &mut em, dt);
        d.em = Some(em);
        self.draw(fx, &p, d, slot);
    }
}

impl Kit {
    /// The cast's two portals out to their shapes (the original's per-frame tick).
    fn draw(&self, fx: &mut Fx, p: &P, d: &Cast, slot: usize) {
        for k in 0..2 {
            let q = &d.q[k];
            let partner = &d.q[k ^ 1];
            let (surface, ring) = self.shapes[slot * 2 + k];
            let on = q.radius > 0.002;
            let v = q.v();
            let rotation = Quat::from_mat3(&Mat3::from_cols(q.u, v, q.n));
            let mut params = [Vec4::ZERO; 16];
            params[0] = q.c.extend(q.radius);
            params[1] = q.n.extend(q.ox);
            params[2] = q.u.extend(0.0);
            params[3] = Vec4::new(q.clarity, q.ripple, q.gain, q.seed);
            params[4] = Vec4::new(0.05 * p.swirl * (0.6 + q.instab), 0.35 * p.swirl, 0.0, q.instab);
            params[5] = Vec4::new(p.rim.red, p.rim.green, p.rim.blue, 0.0);
            params[6] = partner.c.extend(q.look);
            params[7] = partner.n.extend(partner.radius.max(q.radius));
            params[8] = partner.u.extend(0.0);
            let ox = q.ox.max(0.03);
            let toward = (fx.camera - q.c).normalize_or(q.n) * 0.05;
            for (id, sx, sy, offset) in [(surface, ox * 1.15, 1.15, Vec3::ZERO), (ring, ox * 1.1 + 0.6, 1.75, toward)] {
                let shape = fx.shapes.get_mut(id);
                shape.visible = on;
                if on {
                    shape.transform = Transform { translation: q.c + offset, rotation, scale: Vec3::new(sx * q.radius, sy * q.radius, 1.0) };
                    shape.params = params;
                }
            }
        }
    }
}

fn update(p: &P, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, em: &mut Emitters, dt: f32) {
    let tc = c.durations.charge;
    let ti = c.durations.impact;
    let tl_a = animate(&mut d.q[0], c, p, 0.0);
    let tl_b = animate(&mut d.q[1], c, p, 0.1);
    let v = p.speed;
    // The entry plane's distance from A.
    let start = 2.8 * (d.q[0].c.distance(c.from) / 2.8).min(1.0);
    let tau = start / v;
    let rel = c.age - tc;
    let tdone = c.age - tc - ti;

    #[allow(clippy::needless_range_loop)]
    for k in 0..2 {
        let q = d.q[k].clone();
        let open = if q.radius > 0.0 { smooth(0.3, 1.0, q.ox) * q.radius / p.size } else { 0.0 };
        if let Some(l) = light(fx, q.light) {
            l.pos = q.c + q.n * 0.45;
            l.color = p.rim;
            l.intensity = (l.intensity * (-dt * 6.0).exp()).max(10.0 * q.gain * if q.radius > 0.0 { 1.0 } else { 0.0 });
        }
        if let Some(id) = q.sigil {
            let mut gone = false;
            if let Some(sg) = fx.sigils.get_mut(id) {
                sg.reveal = smooth(0.0, 0.95, c.age);
                sg.intensity = 2.4 * (1.0 - smooth(0.6, 1.8, tdone));
                sg.rotation += dt * if k == 0 { 0.4 } else { -0.4 };
                gone = sg.intensity <= 0.0;
            }
            if gone {
                fx.sigils.release(id);
                d.q[k].sigil = None;
            }
        }
        if let Some(f) = q.orbit {
            let axis = q.n * if k == 0 { 1.0 } else { -1.0 };
            fx.pool.set_force(f, Force::Orbit { pos: q.c, axis, gm: 22.0 * q.radius * open, inner: 0.25, outer: 1.9 * p.size, grip: 1.4 * open });
        }
        // Rim sparks: a chord of the rim per frame, flung along the spin.
        if open > 0.2 && p.sparks > 0.0 {
            let ang = fx.rand() * std::f32::consts::TAU;
            let a2 = ang + 0.4;
            let sp = if k == 0 { 1.0 } else { -1.0 };
            let rr = q.radius * 1.02;
            let b = q.v();
            em.spark.pos = q.c + q.u * (ang.cos() * rr * q.ox) + b * (ang.sin() * rr);
            em.spark.end = q.c + q.u * (a2.cos() * rr * q.ox) + b * (a2.sin() * rr);
            let along = (em.spark.end - em.spark.pos).normalize_or_zero();
            em.spark.vel = along * (4.5 * sp) + (em.spark.pos - q.c).normalize_or_zero() * 0.8;
            fx.pool.rate(&mut em.spark, 700.0 * p.sparks * (0.4 + q.gain * 0.5 + q.instab * 1.5), dt);
        }
    }
    let (a, b) = (d.q[0].clone(), d.q[1].clone());
    if c.phase == CastPhase::Charge {
        // A inhales, B exhales: motes stream into A's heart, out of B's face.
        let k = smooth(0.35, 1.0, c.t / tc);
        em.mote_in.pos = a.c;
        em.mote_in.radius = 2.2 * p.size;
        fx.pool.rate(&mut em.mote_in, 900.0 * k, dt);
        em.mote_out.pos = b.c - b.n * 0.1;
        em.mote_out.axis = b.n;
        em.mote_out.vel = b.n * 1.2;
        fx.pool.rate(&mut em.mote_out, 500.0 * k, dt);
    }

    // The stream: in through A (dying on its plane), out of B one flight time later. A twisting
    // cross of two combs: B re-emits the comb that reached A, its angle mirrored.
    let in_rate = 4800.0 * p.stream * win(rel, ti);
    let out_rate = 4800.0 * p.stream * win(rel - tau, ti);
    if in_rate > 0.0 && a.radius > 0.0 {
        let o = a.c + a.n * start;
        for j in 0..2 {
            comb(&a, o, 18.0 * rel + j as f32 * std::f32::consts::FRAC_PI_2, 0.24 * p.size, &mut em.stream);
            em.stream.vel = a.n * -v;
            em.stream.life_scale = (start + 0.1) / v;
            fx.pool.rate(&mut em.stream, in_rate * 0.5, dt);
        }
    }
    if out_rate > 0.0 && b.radius > 0.0 {
        let o = b.c - b.n * 0.08;
        for j in 0..2 {
            comb(&b, o, std::f32::consts::PI - 18.0 * (rel - tau) - j as f32 * std::f32::consts::FRAC_PI_2, 0.24 * p.size, &mut em.jet);
            em.jet.vel = b.n * v;
            // They splash on the target in the original (pool particles collide with it): here
            // they live their flight to it.
            em.jet.life_scale = b.c.distance(Vec3::new(c.to.x, 1.1, c.to.z)).max(0.5) / v / 0.6;
            fx.pool.rate(&mut em.jet, out_rate * 0.5, dt);
        }
        // The hit: light the target from behind, corrupt it and the floor under it.
        let k = out_rate / (4800.0 * p.stream.max(1e-3));
        let hit_pos = c.to - b.n * 0.5;
        let age = c.age;
        if let Some(l) = light(fx, d.hit) {
            l.pos = hit_pos;
            l.color = p.rim;
            l.intensity = 22.0 * k * (0.8 + 0.2 * (age * 47.0).sin());
        }
        d.hit_t -= dt;
        if d.hit_t <= 0.0 {
            d.hit_t = 0.2;
            if let Some(t) = c.target.and_then(|i| fx.targets.get(i)).copied()
                && t.pos.distance(Vec3::new(b.c.x, 0.0, b.c.z)) < 5.0
            {
                fx.mark(t.entity, |st| st.corrupt = st.corrupt.max(0.9));
            }
            splat(fx, c.to.x, c.to.z, 0.9 * p.size, 0.9 * p.corruption * k, Pattern::Noise, c.seed as f32 + c.age * 31.0, 0.0);
            em.splash.pos = c.to - b.n * 0.3;
            em.splash.vel = b.n * -2.0;
            fx.pool.burst(&em.splash, 40.0 * p.stream * k);
        }
    } else if let Some(l) = light(fx, d.hit) {
        l.intensity *= (-dt * 8.0).exp();
    }
    if !d.released && rel > ti - 0.3 + tau && c.target.is_some() {
        // The last of the stream lands: one heavy blow.
        d.released = true;
        fx.impacts.add(ImpactKind::Corruption, c.to, 1.6 * p.size, 1.0, 8.0, Some(p.rim));
        fx.shake += 0.22;
    }

    // Forces on loose particles: pulled into A, blown out of B, while open.
    let o_a = if a.radius > 0.0 { smooth(0.3, 1.0, a.ox) } else { 0.0 };
    let o_b = if b.radius > 0.0 { smooth(0.3, 1.0, b.ox) } else { 0.0 };
    if let Some(f) = d.attr {
        fx.pool.set_force(f, Force::Attract { pos: a.c, strength: 9.0 * o_a, softening: 0.4, swallow: 0.2, reach: 5.0 });
    }
    if let Some(f) = d.push {
        fx.pool.set_force(f, Force::Push { pos: b.c, dir: b.n, speed: 7.0 * o_b, radius: b.radius.max(0.01), length: 4.0, grip: 2.0 * o_b });
    }

    // Collapse pops.
    if tl_a >= 0.9 && d.popped & 1 == 0 {
        d.popped |= 1;
        pop(fx, em, &a, c, p, 0);
        flash(fx, 0.1);
        fx.shake += 0.3;
    }
    if tl_b >= 0.9 && d.popped & 2 == 0 {
        d.popped |= 2;
        pop(fx, em, &b, c, p, 1);
        fx.shake += 0.25;
        if !fx.reduced {
            fx.punch.add(1.5, 0.08);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell::Timing;

    fn ctx(age: f32) -> CastCtx {
        CastCtx {
            form: String::new(),
            from: Vec3::new(0.0, 1.6, 12.0),
            to: Vec3::new(0.0, 0.0, 2.0),
            target: None,
            seed: 7,
            phase: CastPhase::Impact,
            t: 0.0,
            durations: Timing { charge: 1.2, impact: 2.4, linger: 2.0, sustain: 4.0 },
            shape: "area".into(),
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            dir: Vec3::NEG_Z,
            travelled: 0.0,
            age,
        }
    }

    #[test]
    fn a_portal_opens_as_a_slit_tears_wide_and_pops_shut() {
        let p = P::read(&toml::Table::new());
        let mut q = Portal::default();
        animate(&mut q, &ctx(0.1), &p, 0.0);
        assert_eq!(q.radius, 0.0, "nothing before the slit");
        animate(&mut q, &ctx(0.3), &p, 0.0);
        assert!(q.radius > 0.0 && q.ox < 0.2, "a slit first: {} {}", q.radius, q.ox);
        animate(&mut q, &ctx(2.0), &p, 0.0);
        assert!((q.radius - p.size).abs() < 1e-4 && q.ox > 0.95 && q.clarity > 0.99, "open and clear");
        let tl = animate(&mut q, &ctx(1.2 + 2.4 + 0.95), &p, 0.0);
        assert!(tl >= 0.9 && q.radius == 0.0, "popped");
        assert!((back_out(1.0) - 1.0).abs() < 1e-6 && back_out(0.6) > 1.0, "it overshoots as it opens");
    }

    #[test]
    fn the_two_portals_face_each_other_across_the_target() {
        let p = P::read(&toml::Table::new());
        let mut d = Cast::default();
        let c = ctx(0.0);
        place(&mut d, &c, &p, Vec3::new(-4.5, 1.9, 7.5));
        let (a, b) = (&d.q[0], &d.q[1]);
        assert!(a.n.dot(c.from - a.c) > 0.0, "A faces the caster");
        assert!(b.n.dot(Vec3::new(c.to.x, 1.0, c.to.z) - b.c) > 0.9 * b.c.distance(Vec3::new(c.to.x, 1.0, c.to.z)), "B faces the target");
        assert!((a.u.length() - 1.0).abs() < 1e-5 && a.u.dot(a.n).abs() < 1e-5);
        let kit = Kit { shapes: [(ShapeId(0), ShapeId(0)); 4], busy: AtomicU32::new(0), tinted: Mutex::new(String::new()) };
        assert_eq!((kit.take_slot(), kit.take_slot(), kit.take_slot()), (Some(0), Some(1), None));
        kit.free_slot(0);
        assert_eq!(kit.take_slot(), Some(0));
    }
}
