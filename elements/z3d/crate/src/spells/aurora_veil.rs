//! Aurora Veil (light and arcane), after Ultra Elements' aurora-veil.js.
//!
//! A holy circle draws itself under the target and motes rise from it along the field lines; high
//! above, a faint quiet arc of aurora forms. Then the substorm breaks: the arc brightens, folds
//! deepen and travel along it, rays race sideways, more curtains unroll from the middle out, and a
//! fringe flares along the razor-sharp lower border. A line light along every lower border slides
//! with the brightest folds and breathes with the pulsating patches; a dim light glows up high.
//! Faint precipitation drifts down; a gentle vortex lifts loose particles; the ground under each
//! curtain is cleansed of corruption.

use std::sync::Mutex;

use bevy::asset::RenderAssetUsages;
use bevy::asset::embedded_asset;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::sigils::{SigilId, SigilStyle};
use z3d_engine::vfx::{Emitter, Force, FxBlend, ParticlePool, Shape, ShapeDesc, ShapeId};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const MAX_CURTAINS: usize = 4;
const MAX_INST: usize = 16;
const COLS: usize = 112;
const ROWS: usize = 9;
/// The strip's height range in curtain heights: the veil's skirt below the border, a margin above
/// the tops.
const V0: f32 = -0.15;
const V1: f32 = 1.2;
const SHADER: &str = "embedded://z3d_pack_elements/spells/aurora_curtain.wesl";

/// Per curtain: offset along the cast (m), shift along the curtain (share of its length), border
/// altitude offset (m), height and length scale, energy weight.
const LAYOUT: [[f32; 6]; 4] = [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], [-2.8, 0.12, 0.6, 0.85, 0.8, 0.7], [2.6, -0.14, 1.2, 0.9, 0.72, 0.8], [-5.4, 0.05, 2.3, 0.8, 0.9, 0.55]];

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "aurora_curtain.wesl");
}

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn curtain_mesh() -> Mesh {
    let mut pos = Vec::with_capacity((ROWS + 1) * (COLS + 1));
    for j in 0..=ROWS {
        for i in 0..=COLS {
            pos.push([i as f32 / COLS as f32, V0 + (V1 - V0) * j as f32 / ROWS as f32, 0.0]);
        }
    }
    let mut idx = Vec::with_capacity(ROWS * COLS * 6);
    for j in 0..ROWS {
        for i in 0..COLS {
            let a = (j * (COLS + 1) + i) as u32;
            let b = a + 1;
            let c = a + COLS as u32 + 1;
            let d = c + 1;
            idx.extend_from_slice(&[a, b, d, a, d, c]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// One curtain to draw this frame.
#[derive(Clone, Copy)]
struct Drawn {
    p: [Vec4; 4],
}

pub struct Kit {
    rain: Emitter,
    shapes: [ShapeId; MAX_INST],
    /// The curtains the casts drew this frame (written in update, drawn in tick).
    frame: Mutex<Vec<Drawn>>,
    look: Mutex<[Vec4; 4]>,
}

#[derive(Default, Clone, Copy)]
struct Curtain {
    c: Vec3,
    y0: f32,
    h: f32,
    l: f32,
    w: f32,
    seed: f32,
    reveal: f32,
    light: Option<usize>,
}

#[derive(Default)]
pub struct Cast {
    on: bool,
    centre: Vec3,
    dir: Vec3,
    axis: Vec3,
    n: usize,
    e: f32,
    fold: f32,
    fringe: f32,
    tau: f32,
    drift: f32,
    drift_v: f32,
    rise: f32,
    splat_t: f32,
    sigil: Option<SigilId>,
    top_light: Option<usize>,
    vortex: Option<usize>,
    cur: [Curtain; MAX_CURTAINS],
    motes: Option<Emitter>,
    sparkle: Option<Emitter>,
    rain: Option<Emitter>,
}

struct Look {
    curtains: f32,
    length: f32,
    height: f32,
    base: f32,
    fold: f32,
    rays: f32,
    speed: f32,
    duration: f32,
    intensity: f32,
    light: f32,
    precipitation: f32,
    veil: f32,
    color: LinearRgba,
    top: LinearRgba,
    fringe: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        Look {
            curtains: number(s, "curtains", 3.0),
            length: number(s, "length", 18.0),
            height: number(s, "height", 8.0),
            base: number(s, "base", 3.4),
            fold: number(s, "fold", 1.0),
            rays: number(s, "rays", 1.0),
            speed: number(s, "speed", 1.0),
            duration: number(s, "duration", 5.5),
            intensity: number(s, "intensity", 1.0),
            light: number(s, "light", 1.0),
            precipitation: number(s, "precipitation", 1.0),
            veil: number(s, "veil", 1.0),
            color: colour(s, "color", "#19ff66"),
            top: colour(s, "top", "#b23cff"),
            fringe: colour(s, "fringe", "#ff3fa8"),
        }
    }
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let rain = Emitter::new(fx.pool.kind("aurora-veil.rain").unwrap_or(0), Shape::Line, 0.35, 0.35, 0.0);
    let mesh = curtain_mesh();
    let shapes = [0; MAX_INST].map(|_| {
        let mut d = ShapeDesc::new("Aurora curtain", mesh.clone(), SHADER, FxBlend::Premultiplied);
        d.vertex = Some(SHADER.into());
        d.double_sided = true;
        fx.shapes.add(d)
    });
    Kit { rain, shapes, frame: Mutex::new(Vec::new()), look: Mutex::new([Vec4::ZERO; 4]) }
}

/// A kind another spell's file brings (light's motes, arcane's sparkles), or a stand-in until it
/// has loaded.
fn borrowed(pool: &ParticlePool, name: &str, fallback: u16) -> u16 {
    pool.kind(name).unwrap_or(fallback)
}

/// The ends of a curtain's lower border (fold ignored), at height y.
fn border_ends(d: &Cast, k: &Curtain, y: f32) -> (Vec3, Vec3) {
    let h = k.l * 0.42;
    let mut a = k.c - d.axis * h;
    let mut b = k.c + d.axis * h;
    a.y = y;
    b.y = y;
    (a, b)
}

impl Kit {
    fn release(&self, fx: &mut Fx, d: &mut Cast) {
        for k in d.cur.iter_mut() {
            if let Some(l) = k.light.take() {
                fx.lights.release(l);
            }
            k.reveal = 0.0;
        }
        if let Some(s) = d.sigil.take() {
            fx.sigils.release(s);
        }
        if let Some(l) = d.top_light.take() {
            fx.lights.release(l);
        }
        if let Some(f) = d.vortex.take() {
            fx.pool.remove_force(f);
        }
        d.on = false;
    }
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let p = Look::read(s);
        match phase {
            CastPhase::Charge => {
                c.durations.charge = 1.2;
                c.durations.impact = 1.0;
                c.durations.linger = p.duration;
                *d = Cast { on: true, ..default() };
                d.centre = match c.target.and_then(|i| fx.targets.get(i)) {
                    Some(t) => Vec3::new(t.pos.x, 0.0, t.pos.z),
                    None => Vec3::new(c.to.x, 0.0, c.to.z),
                };
                d.dir = Vec3::new(c.dir.x, 0.0, c.dir.z);
                if d.dir.length_squared() < 1e-6 {
                    d.dir = Vec3::NEG_Z;
                }
                d.dir = d.dir.normalize();
                d.axis = Vec3::new(-d.dir.z, 0.0, d.dir.x);
                d.n = (p.curtains.round() as usize).clamp(1, MAX_CURTAINS);
                d.fold = 0.35;
                d.tau = fx.rand() * 20.0;
                d.drift = fx.rand() * 20.0;
                d.drift_v = 0.3;
                for i in 0..MAX_CURTAINS {
                    let lay = LAYOUT[i];
                    let seed = fx.rand() * 10.0;
                    let mut k = Curtain {
                        l: p.length * lay[4],
                        h: p.height * lay[3],
                        y0: p.base + lay[2],
                        w: lay[5],
                        c: d.centre + d.dir * lay[0] + d.axis * (lay[1] * p.length),
                        seed,
                        reveal: 0.0,
                        light: None,
                    };
                    if i < d.n {
                        k.light = fx.lights.acquire();
                        if let Some(l) = k.light.and_then(|j| fx.lights.get_mut(j)) {
                            l.intensity = 0.0;
                            l.color = p.color;
                            l.range = k.y0 + 6.0;
                            l.shadows = i == 0;
                        }
                    }
                    d.cur[i] = k;
                }
                d.top_light = fx.lights.acquire();
                if let Some(l) = d.top_light.and_then(|j| fx.lights.get_mut(j)) {
                    l.intensity = 0.0;
                    l.color = p.top;
                    l.range = 16.0;
                    l.end = None;
                }
                d.sigil = fx.sigils.acquire(SigilStyle::Holy);
                if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
                    sg.pos = Vec3::new(d.centre.x, 0.02, d.centre.z);
                    sg.normal = Vec3::Y;
                    sg.radius = 2.4;
                    sg.color = p.color;
                    sg.intensity = 0.0;
                    sg.reveal = 0.0;
                    sg.rotation = d.tau;
                    sg.seed = (c.seed % 1000) as f32;
                }
                let mote = borrowed(fx.pool, "light.mote", self.rain.kind);
                let sparkle = borrowed(fx.pool, "arcane.sparkle", self.rain.kind);
                d.motes = Some(Emitter::new(mote, Shape::Ring, 2.4, 0.3, 0.0));
                d.sparkle = Some(Emitter::new(sparkle, Shape::Line, 0.25, 1.2, 0.0));
                d.rain = Some(self.rain.clone());
            }
            CastPhase::Impact => {
                // the substorm breaks
                let i = p.intensity;
                fx.flash.add(0.1 * i);
                fx.shake += 0.16;
                if let Some(mut sp) = d.sparkle.take() {
                    for k in &d.cur[..d.n] {
                        let (a, b) = border_ends(d, k, k.y0);
                        sp.pos = a;
                        sp.end = b;
                        sp.vel = Vec3::new(0.0, -0.6, 0.0);
                        fx.pool.burst(&sp, 220.0 * p.precipitation * k.w);
                    }
                    d.sparkle = Some(sp);
                }
                d.vortex = Some(fx.pool.add_force(Force::Vortex { pos: d.centre, axis: Vec3::Y, radius: 2.0, circulation: 0.0, lift: 0.0, inflow: 0.25, height: p.base + 2.0 }));
            }
            CastPhase::Done => self.release(fx, d),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let p = Look::read(s);
        let i = p.intensity;
        if !d.on {
            return;
        }
        let (et, sig_i): (f32, f32);
        let (mut fold_t, mut fringe_t, mut sig_r) = (0.35, 0.0, 1.0);
        match c.phase {
            CastPhase::Charge => {
                let k = c.t / c.durations.charge;
                et = 0.55 * ss(0.0, 0.9, k);
                d.cur[0].reveal = ss(0.0, 0.85, k);
                d.drift_v = 0.3;
                sig_r = ss(0.0, 0.8, k);
                sig_i = (0.5 + 1.3 * k) * i;
                if let Some(m) = d.motes.as_mut() {
                    m.pos = Vec3::new(d.centre.x, 0.05, d.centre.z);
                    m.vel = Vec3::new(0.0, 2.0 + 3.0 * k, 0.0);
                    fx.pool.rate(m, 380.0 * k * p.precipitation, dt);
                }
            }
            CastPhase::Impact => {
                let t = c.t / c.durations.impact;
                et = if t < 0.3 { 1.8 } else { 1.25 };
                for (n, k) in d.cur[..d.n].iter_mut().enumerate() {
                    k.reveal = k.reveal.max(ss(0.06 * n as f32, 0.45 + 0.13 * n as f32, t));
                }
                fold_t = 1.2 + 0.8 * (1.0 - ss(0.2, 1.0, t));
                fringe_t = 1.0 - 0.6 * t;
                d.drift_v = 0.6 + 4.0 * (1.0 - ss(0.0, 0.8, t));
                sig_i = (1.0 + 1.0 * (1.0 - t)) * i;
            }
            _ => {
                let t = c.t / c.durations.linger;
                for k in d.cur[..d.n].iter_mut() {
                    k.reveal = 1.0;
                }
                et = 1.15 * (1.0 - ss(0.55, 1.0, t));
                fold_t = 1.2;
                fringe_t = 0.35 * (1.0 - t);
                d.drift_v = 0.6;
                d.rise = 1.6 * ss(0.45, 1.0, t);
                sig_r = 1.0 - ss(0.1, 0.6, t);
                sig_i = i * (1.0 - ss(0.0, 0.4, t));
            }
        }
        // eased (never a pop): fast up, slow down
        d.e += (et - d.e) * (1.0 - (-dt / if et > d.e { 0.12 } else { 0.6 }).exp());
        d.fold += (fold_t - d.fold) * (1.0 - (-dt / 0.3).exp());
        d.fringe += (fringe_t - d.fringe) * (1.0 - (-dt / 0.15).exp());
        d.tau += dt * p.speed * (0.5 + 0.6 * d.fold);
        d.drift += dt * p.speed * d.drift_v;
        if let Some(sg) = d.sigil.and_then(|n| fx.sigils.get_mut(n)) {
            sg.reveal = sig_r;
            sg.intensity = sig_i;
            sg.rotation = d.tau * 0.15;
            sg.color = p.color;
        }
        let e = d.e;
        let live = c.phase != CastPhase::Charge;
        // a shorter stretch of each border slides along it with the folds and breathes with the
        // pulsations, so the glow on the floor wanders slowly
        for n in 0..d.n {
            let k = d.cur[n];
            let Some(li) = k.light else { continue };
            let slide = 0.22 * (d.tau * 0.35 + n as f32 * 2.1 + k.seed).sin();
            let breath = 0.7 + 0.3 * (d.tau * 0.9 + n as f32 * 1.7).sin() * (d.tau * 0.37 + k.seed).sin();
            let (mut a, mut b) = border_ends(d, &k, k.y0 + d.rise - 0.2);
            a = a.lerp(b, 0.18 + slide);
            b = b.lerp(a, (0.18 - slide) / (0.82 - slide));
            if let Some(l) = fx.lights.get_mut(li) {
                l.pos = a;
                l.end = Some(b);
                l.color = p.color;
                l.intensity = 4.5 * e * k.w * k.reveal * i * p.light * breath;
            }
        }
        if let Some(l) = d.top_light.and_then(|j| fx.lights.get_mut(j)) {
            l.pos = Vec3::new(d.centre.x, p.base + d.rise + p.height * 0.55, d.centre.z);
            l.intensity = 2.2 * e * i * p.light;
        }
        // the veil burns corruption away under each curtain (a negative splat: nothing painted)
        d.splat_t -= dt;
        if live && d.splat_t <= 0.0 && e > 0.3 {
            d.splat_t = 0.35;
            for n in 0..d.n {
                let k = d.cur[n];
                let (a, b) = border_ends(d, &k, 0.0);
                fx.ground.splat(Splat { x: a.x, z: a.z, x2: b.x, z2: b.z, radius: 1.6, width: 1.6, corruption: -0.25 * e * k.reveal, pattern: Pattern::Line, seed: ((c.seed + n as u32 * 13) % 100) as f32, ..default() });
            }
        }
        // precipitation from the lower borders
        if live && let Some(mut rain) = d.rain.take() {
            for n in 0..d.n {
                let k = d.cur[n];
                let (a, b) = border_ends(d, &k, k.y0 + d.rise);
                rain.pos = a;
                rain.end = b;
                rain.vel = Vec3::new(0.0, -0.9, 0.0);
                fx.pool.rate(&mut rain, 90.0 * p.precipitation * e * k.w * k.reveal, dt);
            }
            d.rain = Some(rain);
        }
        // a gentle updraft lifts loose particles along the field lines
        if let Some(f) = d.vortex {
            fx.pool.set_force(f, Force::Vortex { pos: d.centre, axis: Vec3::Y, radius: 2.0, circulation: 0.0, lift: 5.0 * e, inflow: 1.4 * e, height: p.base + 2.0 });
        }
        // what tick draws
        if e >= 0.002 {
            let mut frame = self.frame.lock().unwrap();
            for n in 0..d.n {
                let k = d.cur[n];
                if k.reveal < 0.002 {
                    continue;
                }
                frame.push(Drawn {
                    p: [
                        Vec4::new(k.c.x, 0.0, k.c.z, k.l),
                        Vec4::new(d.axis.x, d.axis.z, k.y0 + d.rise, k.h),
                        Vec4::new(k.seed, 1.1 * p.fold * d.fold, d.tau + n as f32 * 3.1, d.drift + n as f32 * 5.3),
                        Vec4::new(e * k.w * i, k.reveal, d.fringe, p.rays),
                    ],
                });
            }
            *self.look.lock().unwrap() = [
                Vec4::new(p.color.red, p.color.green, p.color.blue, 0.0),
                Vec4::new(p.top.red, p.top.green, p.top.blue, 0.0),
                Vec4::new(p.fringe.red, p.fringe.green, p.fringe.blue, 0.0),
                Vec4::new(6.0, 0.65 * p.veil, 0.0, 0.0),
            ];
        }
    }

    fn tick(&self, fx: &mut Fx, _dt: f32) {
        let mut frame = self.frame.lock().unwrap();
        let look = *self.look.lock().unwrap();
        for (n, id) in self.shapes.iter().enumerate() {
            let shape = fx.shapes.get_mut(*id);
            match frame.get(n) {
                Some(dr) => {
                    shape.visible = true;
                    shape.params[..4].copy_from_slice(&dr.p);
                    shape.params[4..8].copy_from_slice(&look);
                }
                None => shape.visible = false,
            }
        }
        frame.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curtain_is_one_strip_from_skirt_to_tops() {
        let mesh = curtain_mesh();
        assert_eq!(mesh.count_vertices(), (COLS + 1) * (ROWS + 1));
        assert_eq!(mesh.indices().unwrap().len(), COLS * ROWS * 6);
    }
}
