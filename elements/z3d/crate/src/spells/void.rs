//! Void: Singularity and Rift, after Ultra Elements' void.js.
//!
//! Singularity: the charge drains the light round the focus (absorbing puffs, motes falling in)
//! and a horizon forms inside it, its disk igniting. It drifts out at its speed, wobbling. The
//! hole and its disk are traced per pixel by the engine's lens (`fx.lens`, slot = the void's
//! slot): Schwarzschild photon paths through a banded Kepler disk, so the near side crosses in
//! front of the shadow and the far side arches over it, and the scene behind bends into the
//! Einstein ring. Matter streams in on plunging orbits under the void's attractor; six dark
//! tendrils; corruption seeps along the floor. Collapse: a 0.3 s implosion, then the hole lets
//! go: a photographic-negative shell, the disk blown out as a white-hot ring, the attractor
//! flipped into a shock shell, sparks, dark smoke, heavy distortion rings.
//!
//! Rift: a jagged tear (`void_rift.wesl`, a Refract shape): the scene round it sheared and
//! shattered into shards, its edge burning white, a funnel of burning wall inside narrowing to
//! stars. Rocks and dust are torn off the floor and dragged in, corruption spreads beneath it, and
//! it zips shut with spatter, a burning scar and a shock.

use std::sync::atomic::{AtomicU32, Ordering};

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::bake::blackbody;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::trails::{RibbonSetId, RibbonsDesc};
use z3d_engine::vfx::{EffectLight, Emitter, Force, FxBlend, ParticlePool, Shape, ShapeDesc, ShapeId};

use crate::bolts::Bolt;
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const RIFT: &str = "embedded://z3d_pack_elements/spells/void_rift.wesl";
const TENDRIL_PATH: &str = "embedded://z3d_pack_elements/spells/void_tendril_path.wesl";
const TENDRIL_EMIT: &str = "embedded://z3d_pack_elements/spells/void_tendril_emit.wesl";
const TENDRIL_MEDIA: &str = "embedded://z3d_pack_elements/spells/void_tendril_media.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "void_rift.wesl");
    embedded_asset!(app, "void_tendril_path.wesl");
    embedded_asset!(app, "void_tendril_emit.wesl");
    embedded_asset!(app, "void_tendril_media.wesl");
}

const MAX_VOIDS: usize = 2;
const TENDRILS: usize = 8;
/// The hole's scale: shadow radius (m) at size 1, b_c = 3 sqrt(3) / 2 r_s, Einstein ring over
/// shadow, the disk's outer edge (r_s; the ISCO is 3), the disk's emission scale.
const SHADOW: f32 = 0.34;
const B_CRIT: f32 = 2.598;
const EINSTEIN: f32 = 2.0;
const DISK_OUT: f32 = 13.0;
const DISK_I: f32 = 10.0;
/// The rift's half height and half width (at size 1).
const RIFT_H: f32 = 1.7;
const RIFT_W: f32 = 0.5;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The settings, read from the file (with the cast's preset).
struct P {
    size: f32,
    speed: f32,
    gravity: f32,
    lensing: f32,
    disk: f32,
    temperature: f32,
    beaming: f32,
    tendrils: f32,
    corruption: f32,
    collapse: f32,
    hold: f32,
    tint: LinearRgba,
    edge: LinearRgba,
}

impl P {
    fn read(s: &toml::Table) -> P {
        P {
            size: number(s, "size", 1.0),
            speed: number(s, "speed", 6.0),
            gravity: number(s, "gravity", 1.0),
            lensing: number(s, "lensing", 1.0),
            disk: number(s, "disk", 1.0),
            temperature: number(s, "temperature", 4800.0),
            beaming: number(s, "beaming", 0.35),
            tendrils: number(s, "tendrils", 1.0),
            corruption: number(s, "corruption", 1.0),
            collapse: number(s, "collapse", 1.0),
            hold: number(s, "hold", 2.6),
            tint: colour(s, "tint", "#ffffff"),
            edge: colour(s, "edge", "#9a4dff"),
        }
    }

    fn gm(&self) -> f32 {
        45.0 * self.size * self.gravity
    }

    /// The disk's light: a blackbody at its temperature, tinted.
    fn disk_color(&self, k: f32) -> LinearRgba {
        let c = blackbody(self.temperature * 0.85 * k);
        LinearRgba::rgb(c.red * self.tint.red, c.green * self.tint.green, c.blue * self.tint.blue)
    }
}

fn scale(c: LinearRgba, k: f32) -> LinearRgba {
    LinearRgba::rgb(c.red * k, c.green * k, c.blue * k)
}

fn lerp(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::rgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

fn seeded(seed: u32, k: u32) -> u32 {
    (seed.wrapping_mul(2_654_435_761) ^ k.wrapping_mul(40503)) % 1000
}

/// The spell, set up once: a rift shape per void slot and the tendrils' ribbons.
pub struct Kit {
    rifts: [ShapeId; MAX_VOIDS],
    ribbons: RibbonSetId,
    busy: AtomicU32,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let rifts = [0, 1].map(|i| {
        let mut d = ShapeDesc::new(format!("Void rift {i}"), Rectangle::new(2.0, 2.0).into(), RIFT, FxBlend::Refract);
        d.double_sided = true;
        fx.shapes.add(d)
    });
    let ribbons = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Void tendrils", TENDRIL_PATH).max(MAX_VOIDS * TENDRILS).segments(40).emission(TENDRIL_EMIT).media(TENDRIL_MEDIA));
    Kit { rifts, ribbons, busy: AtomicU32::new(0) }
}

impl Kit {
    fn take_slot(&self) -> Option<usize> {
        let mut cur = self.busy.load(Ordering::Relaxed);
        loop {
            let i = (0..MAX_VOIDS).find(|i| cur & (1 << i) == 0)?;
            match self.busy.compare_exchange(cur, cur | (1 << i), Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => return Some(i),
                Err(now) => cur = now,
            }
        }
    }

    fn free_slot(&self, i: usize) {
        self.busy.fetch_and(!(1 << i), Ordering::Relaxed);
    }
}

/// The cast's emitters (made when it starts, so kinds loaded later are found).
struct Emitters {
    disk: Emitter,
    mote: Emitter,
    drain: Emitter,
    spark: Emitter,
    smoke: Emitter,
    ash: Emitter,
    debris: Emitter,
    dust: Emitter,
    zip: Emitter,
    seam: Emitter,
    seam_smoke: Emitter,
}

impl Emitters {
    fn new(pool: &ParticlePool) -> Emitters {
        let kind = |name: &str| pool.kind(&format!("void.{name}")).unwrap_or(0);
        Emitters {
            disk: Emitter::new(kind("disk"), Shape::Sphere, 0.05, 0.2, 0.0),
            mote: Emitter::new(kind("mote"), Shape::Shell, 2.4, 0.3, -1.5),
            drain: Emitter::new(kind("drain"), Shape::Shell, 1.8, 0.2, -0.8),
            spark: Emitter::new(kind("spark"), Shape::Shell, 0.3, 3.0, 14.0),
            smoke: Emitter::new(kind("smoke"), Shape::Sphere, 0.6, 1.0, 5.0),
            ash: Emitter::new(kind("ash"), Shape::Line, 0.05, 0.4, 1.6),
            debris: Emitter::new(kind("debris"), Shape::Sphere, 0.12, 0.7, 0.0),
            dust: Emitter::new(kind("dust"), Shape::Sphere, 0.25, 0.3, 0.0),
            zip: Emitter::new(kind("spatter"), Shape::Sphere, 0.05, 1.2, 2.6),
            seam: Emitter::new(kind("spatter"), Shape::Line, 0.03, 1.0, 4.5),
            seam_smoke: Emitter::new(kind("smoke"), Shape::Line, 0.12, 0.5, 1.4),
        }
    }
}

/// The void's pull: an attractor while it lives, a shock shell after it lets go.
#[derive(Clone, Copy, PartialEq)]
enum Grav {
    Attract { pos: Vec3, strength: f32, softening: f32, swallow: f32, reach: f32 },
    Shell { pos: Vec3, radius: f32, width: f32, strength: f32 },
}

impl Grav {
    fn force(self) -> Force {
        match self {
            Grav::Attract { pos, strength, softening, swallow, reach } => Force::Attract { pos, strength, softening, swallow, reach },
            Grav::Shell { pos, radius, width, strength } => Force::Shell { pos, radius, width, strength },
        }
    }
}

/// What one cast keeps between frames: its slot's hole, rift and tendrils, and its own pull.
pub struct Cast {
    em: Option<Emitters>,
    slot: Option<usize>,
    light: Option<usize>,
    force: Option<usize>,
    grav: Option<Grav>,
    scar: Option<usize>,
    banged: bool,
    splat_t: f32,
    dist: f32,
    total: f32,
    ph: f32,
    shock_r: f32,
    side: Vec3,
    base: Vec3,
    // the hole (Singularity)
    radius: f32,
    einstein: f32,
    lens: f32,
    rs: f32,
    din: f32,
    dout: f32,
    di: f32,
    dt: f32,
    phase: f32,
    bend: f32,
    shad: f32,
    twist: f32,
    d_on: bool,
    pos: Vec3,
    vel: Vec3,
    axis: Vec3,
    e1: Vec3,
    e2: Vec3,
    held: bool,
    wrote: Vec3,
    // tendrils
    tend: Vec<usize>,
    tdir: [Vec3; TENDRILS],
    tcyc: [i32; TENDRILS],
    trate: [f32; TENDRILS],
    toff: [f32; TENDRILS],
    tlen: [f32; TENDRILS],
    tlash: [bool; TENDRILS],
    // the rift
    r_on: bool,
    open: f32,
    reach: f32,
    shear: f32,
    flare: f32,
    lean: f32,
    face: Vec3,
    rift_seed: f32,
    // the collapse's negative shell (-1: off)
    inv_t: f32,
    inv_amt: f32,
}

impl Default for Cast {
    fn default() -> Self {
        Cast {
            em: None,
            slot: None,
            light: None,
            force: None,
            grav: None,
            scar: None,
            banged: false,
            splat_t: 0.0,
            dist: 0.0,
            total: 0.0,
            ph: 0.0,
            shock_r: 0.0,
            side: Vec3::X,
            base: Vec3::ZERO,
            radius: 0.0,
            einstein: 0.0,
            lens: 0.0,
            rs: 0.1,
            din: 3.0,
            dout: DISK_OUT,
            di: 0.0,
            dt: 1.0,
            phase: 0.0,
            bend: 1.0,
            shad: 1.0,
            twist: 0.0,
            d_on: false,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            axis: Vec3::Y,
            e1: Vec3::X,
            e2: Vec3::Z,
            held: false,
            wrote: Vec3::ZERO,
            tend: Vec::new(),
            tdir: [Vec3::X; TENDRILS],
            tcyc: [0; TENDRILS],
            trate: [1.0; TENDRILS],
            toff: [0.0; TENDRILS],
            tlen: [1.0; TENDRILS],
            tlash: [false; TENDRILS],
            r_on: false,
            open: 0.0,
            reach: 0.3,
            shear: 0.0,
            flare: 0.3,
            lean: 0.0,
            face: Vec3::Z,
            rift_seed: 0.0,
            inv_t: -1.0,
            inv_amt: 1.0,
        }
    }
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

/// A flash, as the original's reduced-motion aware `fx.flash`.
fn flash(fx: &mut Fx, amount: f32) {
    let a = if fx.reduced && amount > 0.3 { amount.min(0.15) } else { amount };
    fx.flash.add(a);
}

fn corrupt(fx: &mut Fx, c: &CastCtx, pos: Vec3, radius: f32, amount: f32, pattern: Pattern, crack: f32) {
    fx.ground.splat(Splat { x: pos.x, z: pos.z, radius, corruption: amount, crack, pattern, seed: (c.seed as f32 + c.age * 37.0) % 100.0, ..default() });
}

#[allow(clippy::too_many_arguments)]
fn shock(fx: &mut Fx, pos: Vec3, radius0: f32, radius1: f32, duration: f32, thickness: f32, distortion: f32, ground: bool) {
    fx.shocks.spawn(Shock { pos, radius0, radius1, duration, thickness, distortion, ground, ..default() });
}

/// Whether a point is inside the floor or a target (the original's arena SDF, near enough).
fn solid(fx: &Fx, p: Vec3, r: f32) -> bool {
    p.y < r || fx.targets.iter().any(|t| Vec2::new(p.x - t.pos.x, p.z - t.pos.z).length() < 0.35 + r && p.y > t.pos.y - r && p.y < t.top + r)
}

impl Spell for Kit {
    type Cast = Cast;

    fn travel(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) -> Option<bool> {
        let p = P::read(s);
        if c.form == "Rift" {
            c.pos = if d.slot.is_some() { d.pos } else { c.to };
            c.vel = Vec3::ZERO;
            return Some(c.t >= p.hold);
        }
        d.dist += p.speed * dt;
        d.base = c.from + c.dir * d.dist.min(d.total);
        let w = 0.2 * p.size * (d.dist / 1.2).min(1.0);
        let prev = c.pos;
        c.pos = d.base + d.side * ((c.t * 3.7 + d.ph).sin() * w) + Vec3::Y * ((c.t * 2.6 + d.ph * 1.7).sin() * w * 0.6);
        if dt > 0.0 {
            c.vel = (c.pos - prev) / dt;
        }
        c.travelled = d.dist;
        Some(d.dist >= d.total || (d.dist > 1.0 && solid(fx, c.pos, 0.35 * p.size)) || c.t > 10.0)
    }

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let p = P::read(s);
        match phase {
            CastPhase::Charge => {
                if c.form == "Rift" {
                    c.durations.charge = 0.6;
                }
                d.em = Some(Emitters::new(fx.pool));
                d.slot = self.take_slot();
                d.light = fx.lights.acquire();
                d.banged = false;
                d.splat_t = 0.0;
                d.dist = 0.0;
                d.shock_r = 0.0;
                d.ph = fx.rand() * std::f32::consts::TAU;
                d.scar = None;
                d.inv_t = -1.0;
                d.total = c.from.distance(c.to);
                if let Some(l) = light(fx, d.light) {
                    l.range = 9.0;
                    l.intensity = 0.0;
                    l.shadows = true;
                }
                d.grav = Some(Grav::Attract { pos: c.from, strength: 0.0, softening: 0.3, swallow: 0.15, reach: 6.0 });
                d.force = d.grav.map(|g| fx.pool.add_force(g.force()));
                d.radius = 0.0;
                d.einstein = 0.0;
                d.lens = 0.0;
                d.di = 0.0;
                d.d_on = false;
                d.tend.clear();
                d.pos = c.from;
                d.vel = Vec3::ZERO;
                if c.form == "Rift" {
                    // The tear hangs in front of the target (between it and the caster), its low tip
                    // just off the floor.
                    let a = Vec3::new(c.to.x - c.from.x, 0.0, c.to.z - c.from.z).normalize_or(Vec3::Z);
                    d.pos = c.to + a * if c.target.is_some() { -1.15 } else { 0.0 };
                    d.pos.y = RIFT_H * p.size + 0.15;
                    d.face = -a;
                    d.lean = (fx.rand() - 0.5) * 0.3;
                    d.rift_seed = seeded(c.seed, 3) as f32 / 1000.0;
                    d.r_on = d.slot.is_some();
                    d.open = 0.0;
                    d.reach = 0.3;
                    d.shear = 0.0;
                    d.flare = 0.3;
                    d.grav = Some(Grav::Attract { pos: d.pos, strength: 0.0, softening: 0.4, swallow: 0.5, reach: 9.0 });
                } else {
                    // The disk tilted ~13 degrees towards the camera: Gargantua's near edge-on view.
                    let a = Vec3::new(fx.camera.x - c.from.x, 0.0, fx.camera.z - c.from.z).normalize_or(Vec3::Z);
                    d.axis = (Vec3::Y + a * 0.23).normalize();
                    d.e1 = d.axis.cross(c.dir).normalize_or_zero();
                    if d.e1.length_squared() < 0.5 {
                        d.e1 = Vec3::X;
                    }
                    d.e2 = d.axis.cross(d.e1);
                    d.phase = fx.rand() * 30.0;
                    d.bend = 1.0;
                    d.shad = 1.0;
                    d.dt = 1.0;
                    d.din = 3.0;
                    d.dout = DISK_OUT;
                }
                d.side = c.dir.cross(Vec3::Y).normalize_or(Vec3::X);
                sync_force(fx, d);
            }
            CastPhase::Release => {
                fx.shake += 0.15;
                if d.slot.is_none() {
                    return;
                }
                if c.form == "Singularity" {
                    for i in 0..6 {
                        let Some(h) = fx.trails.ribbons(self.ribbons).acquire() else { break };
                        d.tend.push(h);
                        d.toff[i] = fx.rand() * std::f32::consts::TAU;
                        d.tlen[i] = (1.6 + 0.8 * fx.rand()) * p.size;
                    }
                } else {
                    // Thin dark whips, fewer than the wound has room for: the tear is the subject.
                    for i in 0..3 {
                        let Some(h) = fx.trails.ribbons(self.ribbons).acquire() else { break };
                        d.tend.push(h);
                        d.trate[i] = 1.0 / (1.1 + 0.6 * fx.rand());
                        d.toff[i] = -0.35 - 0.7 * fx.rand();
                        d.tcyc[i] = -99;
                    }
                    corrupt(fx, c, d.pos, 1.5 * p.size, 0.7 * p.corruption, Pattern::Radial, 0.0);
                    corrupt(fx, c, d.pos, 3.2 * p.size, 0.22 * p.corruption, Pattern::Lichtenberg, 1.5);
                    fx.impacts.add(ImpactKind::Corruption, d.pos, 3.0 * p.size, 0.8, p.hold + 4.0, Some(p.edge));
                }
            }
            CastPhase::Impact => d.banged = false,
            CastPhase::Done => {
                if let Some(i) = d.light.take() {
                    fx.lights.release(i);
                }
                if let Some(i) = d.force.take() {
                    fx.pool.remove_force(i);
                }
                d.grav = None;
                if let Some(i) = d.scar.take() {
                    fx.bolts.release(i);
                }
                release_tendrils(fx, self.ribbons, d);
                if let Some(i) = d.slot.take() {
                    d.lens = 0.0;
                    d.d_on = false;
                    d.r_on = false;
                    sync_slot(self, fx, &p, d, i);
                    if d.inv_t >= 0.0 {
                        fx.lens.shell.amount = 0.0;
                    }
                    self.free_slot(i);
                }
            }
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let p = P::read(s);
        let Some(mut em) = d.em.take() else { return };
        update(self, &p, fx, c, d, &mut em, dt);
        d.em = Some(em);
        if let Some(i) = d.slot {
            sync_slot(self, fx, &p, d, i);
        }
        sync_force(fx, d);
    }
}

/// The pull in the pool follows the cast's.
fn sync_force(fx: &mut Fx, d: &mut Cast) {
    match (d.grav, d.force) {
        (Some(g), Some(i)) => fx.pool.set_force(i, g.force()),
        (None, Some(i)) => {
            fx.pool.remove_force(i);
            d.force = None;
        }
        _ => {}
    }
}

fn release_tendrils(fx: &mut Fx, ribbons: RibbonSetId, d: &mut Cast) {
    let set = fx.trails.ribbons(ribbons);
    for h in d.tend.drain(..) {
        set.release(h);
    }
}

/// The cast's hole, rift and negative shell, out to the lens and the rift's shape (the original's
/// per-frame tick).
fn sync_slot(kit: &Kit, fx: &mut Fx, p: &P, d: &mut Cast, i: usize) {
    let on = d.lens > 0.0 || d.d_on;
    if on {
        fx.lens.set(i, d.pos, d.einstein.max(1e-3), d.radius.max(1e-4), d.lens.max(1e-3));
        if d.d_on {
            let disk = &mut fx.lens.lenses[i].disk;
            disk.on = true;
            disk.axis = d.axis;
            disk.rs = d.rs;
            disk.inner = d.din;
            disk.outer = d.dout;
            disk.temperature = p.temperature * d.dt;
            disk.beaming = 0.5 + 1.5 * p.beaming;
            disk.intensity = d.di;
            disk.tint = p.tint;
            disk.phase = d.phase;
            disk.spin = 2.4;
            disk.bend = d.bend;
            disk.shadow = d.shad;
            disk.twist = d.twist;
        }
        d.wrote = d.pos;
        d.held = true;
    } else if d.held {
        // Only clear the slot if it still holds what we wrote (Supernova may have taken it).
        let l = &mut fx.lens.lenses[i];
        if l.pos == d.wrote {
            l.strength = 0.0;
            l.disk.on = false;
        }
        d.held = false;
    }
    let shell_on = d.inv_t >= 0.0;
    if on || shell_on {
        fx.lens.active = true;
    } else if !fx.lens.lenses.iter().any(|l| l.strength > 1e-4) && fx.lens.shell.amount <= 0.0 {
        fx.lens.active = false;
    }
    let shape = fx.shapes.get_mut(kit.rifts[i]);
    shape.visible = d.r_on;
    if d.r_on {
        rift_pose(fx.camera, p, d, shape);
    }
}

/// The tear turns part way to the camera (it faces it where the caster's line is edge-on), so
/// orbiting still swings the funnel across the opening and it never goes edge-on.
fn rift_pose(camera: Vec3, p: &P, d: &Cast, shape: &mut z3d_engine::vfx::FxShape) {
    let (sa, ca) = d.lean.sin_cos();
    let a = Vec3::new(camera.x - d.pos.x, 0.0, camera.z - d.pos.z).normalize_or(Vec3::Z);
    let k = (d.face.dot(a) * 4.0).clamp(-1.0, 1.0);
    let n = (a + d.face * (0.7 * k)).normalize();
    let r0 = Vec3::Y.cross(n).normalize();
    let right = r0 * ca - Vec3::Y * sa;
    let up = Vec3::Y * ca + r0 * sa;
    let half = Vec2::new((RIFT_W + 2.0) * p.size + 0.4, (RIFT_H + 2.0) * p.size + 0.2);
    shape.transform = Transform { translation: d.pos, rotation: Quat::from_mat3(&Mat3::from_cols(right, up, n)), scale: Vec3::new(half.x, half.y, 1.0) };
    let rim = scale(p.edge, 2.2);
    let hot = scale(lerp(p.edge, LinearRgba::WHITE, 0.82), 3.4);
    shape.params[0] = d.pos.extend(d.open);
    shape.params[1] = right.extend(RIFT_H * p.size);
    shape.params[2] = up.extend(RIFT_W * p.size);
    shape.params[3] = n.extend(d.rift_seed);
    shape.params[4] = Vec4::new(d.reach, d.shear, d.flare, 0.0);
    shape.params[5] = Vec4::new(rim.red, rim.green, rim.blue, 0.0);
    shape.params[6] = Vec4::new(hot.red, hot.green, hot.blue, 0.0);
}

fn update(kit: &Kit, p: &P, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, em: &mut Emitters, dt: f32) {
    let r0 = SHADOW * p.size;
    let rs0 = r0 / B_CRIT;
    let i0 = DISK_I * p.disk;
    if c.phase == CastPhase::Charge {
        let k = c.t / c.durations.charge;
        if c.form == "Rift" {
            // A hairline first, the air round it starting to slide.
            d.open = 0.03 * k;
            d.reach = 0.3 + 0.55 * k * k;
            d.shear = 0.14 * k * k;
            d.flare = 0.3 + 0.8 * k;
            if let Some(Grav::Attract { strength, .. }) = d.grav.as_mut() {
                *strength = 12.0 * k * p.gravity;
            }
            return;
        }
        em.mote.pos = c.from;
        em.mote.radius = 2.4;
        fx.pool.rate(&mut em.mote, 1800.0 * k, dt);
        em.drain.pos = c.from;
        em.drain.radius = 1.8;
        fx.pool.rate(&mut em.drain, 90.0, dt);
        if let Some(Grav::Attract { strength, .. }) = d.grav.as_mut() {
            *strength = 4.0 + 30.0 * k;
        }
        if d.slot.is_some() {
            // The horizon condenses, then the disk ignites from the inside out as the infall arrives.
            let g = smooth(0.4, 1.0, k);
            let ig = smooth(0.55, 1.0, k);
            d.radius = r0 * g;
            d.einstein = EINSTEIN * d.radius;
            d.lens = p.lensing * g;
            d.rs = (rs0 * g).max(1e-3);
            d.shad = (g * 4.0).min(1.0);
            d.din = 3.0;
            d.dout = 3.0 + 4.0 * ig;
            d.di = i0 * ig * ig;
            d.d_on = p.disk > 0.0 && g > 0.01;
            d.twist = 0.0;
            d.phase += dt * (1.0 + 2.0 * (1.0 - ig));
            d.pos = c.from;
            if let Some(l) = light(fx, d.light) {
                l.pos = c.from;
                l.color = p.disk_color(1.0);
                l.intensity = 6.0 * p.disk * ig;
            }
        }
        return;
    }
    if c.form == "Rift" {
        rift(kit, p, fx, c, d, em, dt);
        return;
    }

    // --- Singularity
    if c.phase == CastPhase::Travel {
        let gm = p.gm();
        d.grav = Some(Grav::Attract { pos: c.pos, strength: gm, softening: 0.12, swallow: rs0 * 1.6, reach: 30.0 });
        if d.slot.is_some() {
            d.pos = c.pos;
            d.vel = c.vel;
            d.radius = r0;
            d.einstein = EINSTEIN * r0;
            d.lens = p.lensing;
            d.rs = rs0;
            d.shad = 1.0;
            d.bend = 1.0;
            d.din = 3.0;
            d.dout = 7.0 + (DISK_OUT - 7.0) * smooth(0.0, 0.45, c.t);
            d.di = i0 * (1.0 + 0.06 * (c.age * 5.3).sin() * (c.age * 3.1).sin());
            d.dt = 1.0;
            d.d_on = p.disk > 0.0;
            d.twist = 0.25 * p.lensing;
            d.phase += dt;
            if p.disk > 0.0 {
                infall(fx, d, em, dt, gm, 1500.0 * p.disk);
            }
            tendrils(fx, kit.ribbons, c, p, d, (c.t / 0.35).min(1.0));
        }
        d.splat_t -= dt;
        if d.splat_t <= 0.0 && p.corruption > 0.0 {
            d.splat_t = 0.2;
            corrupt(fx, c, c.pos, 0.8 * p.size, 1.25 * p.corruption, Pattern::Noise, 0.0);
        }
        let pos = c.pos;
        if let Some(l) = light(fx, d.light) {
            l.pos = pos;
            l.color = p.disk_color(1.0);
            l.intensity = 16.0 * p.disk;
        }
        let targets = fx.targets;
        for t in targets {
            let dist = Vec2::new(t.pos.x - pos.x, t.pos.z - pos.z).length();
            if dist < 2.5 * p.size {
                let v = 0.6 * (1.0 - dist / (2.5 * p.size));
                fx.mark(t.entity, |st| st.corrupt = st.corrupt.max(v));
            }
        }
        return;
    }

    if c.phase == CastPhase::Impact {
        let t = c.t;
        if t < 0.3 {
            // Implosion: the disk plunges, spins up and heats, the horizon shrinks, the lens spikes.
            let k = t / 0.3;
            let gm = p.gm();
            let cp = p.collapse.min(1.5);
            d.grav = Some(Grav::Attract { pos: c.pos, strength: gm * (1.0 + 10.0 * k * p.collapse), softening: 0.12, swallow: rs0 * 1.6, reach: 30.0 });
            if d.slot.is_some() {
                d.vel = Vec3::ZERO;
                d.rs = rs0 * (1.0 - 0.55 * k * k * cp / 1.5);
                d.radius = d.rs * B_CRIT;
                d.einstein = EINSTEIN * r0;
                d.lens = p.lensing * (1.0 + 0.5 * k * k);
                d.twist = p.lensing * (0.25 + 1.2 * k * k * cp);
                d.din = 3.0 - 1.3 * k;
                d.dout = DISK_OUT * (1.0 - 0.55 * k) * rs0 / d.rs;
                d.di = i0 * (1.0 + 3.0 * k * k * cp);
                d.dt = 1.0 + 0.7 * k * cp;
                d.phase += dt * (1.0 + 6.0 * k * k);
                if p.disk > 0.0 {
                    infall(fx, d, em, dt, gm * (1.0 + 4.0 * k), 4000.0 * p.disk * (1.0 - k));
                }
                tendrils(fx, kit.ribbons, c, p, d, 1.0 - k);
            }
            if let Some(l) = light(fx, d.light) {
                l.intensity = 16.0 * p.disk * (1.0 + 1.5 * k * k);
                l.color = p.disk_color(1.0 + 0.7 * k);
            }
            return;
        }
        if !d.banged {
            bang(kit, p, fx, c, d, em, r0);
        }
        let k = (t - 0.3) / 0.12;
        let kr = (t - 0.3) / 0.4;
        if d.slot.is_some() {
            d.lens = (p.lensing * 1.5 * (1.0 - k)).max(0.0);
            d.twist = p.lensing * 1.4 * (1.0 - k).max(0.0);
            // The disk, let go, flies out as a white-hot ring.
            if kr < 1.0 && p.disk > 0.0 {
                let rw = 0.5 + 6.0 * p.size * (1.0 - (1.0 - kr).powf(2.5));
                d.din = 0.85 * rw / d.rs;
                d.dout = 1.25 * rw / d.rs;
                d.di = i0 * 0.9 * p.collapse.max(0.3) * (1.0 - kr).powi(3);
                d.dt = 1.5 - 0.7 * kr;
                d.phase += dt * 3.0;
            } else {
                d.d_on = false;
            }
        }
    }
    // After the bang: the shock shell runs out and lets go.
    if let Some(Grav::Shell { radius, strength, .. }) = d.grav.as_mut() {
        d.shock_r += dt * 16.0;
        *radius = d.shock_r;
        *strength = 170.0 * p.collapse * (1.0 - d.shock_r / 14.0).max(0.0);
        if d.shock_r > 14.0 {
            d.grav = None;
        }
    }
    if let Some(l) = light(fx, d.light) {
        l.intensity *= (-dt * 5.0).exp();
    }
    if c.phase == CastPhase::Linger {
        d.lens = 0.0;
        d.d_on = false;
    }
    // The collapse's photographic-negative shell, about 0.2 s.
    if d.inv_t >= 0.0 {
        d.inv_t += dt;
        let k = d.inv_t / 0.2;
        let sh = &mut fx.lens.shell;
        if k >= 1.0 {
            sh.amount = 0.0;
            d.inv_t = -1.0;
        } else {
            sh.radius = 0.25 + 6.0 * p.size * (1.0 - (1.0 - k) * (1.0 - k));
            sh.thickness = 0.08 + 0.2 * sh.radius;
            sh.amount = d.inv_amt * (1.0 - k).powf(1.5);
        }
    }
}

/// Infall: gas peeled in from beyond the disk's rim on plunging, sub-Keplerian orbits round the
/// moving centre, streaking in under real 1/r^2 gravity.
fn infall(fx: &mut Fx, d: &Cast, em: &mut Emitters, dt: f32, gm: f32, rate: f32) {
    let rim = d.dout * d.rs;
    for _ in 0..4 {
        let rr = rim * (0.8 + 0.7 * fx.rand());
        let a = fx.rand() * std::f32::consts::TAU;
        let el = (fx.rand() - 0.5) * 0.7;
        let r = d.e1 * a.cos() + d.e2 * a.sin();
        let t = d.axis.cross(r);
        let v = (gm / rr).sqrt();
        em.disk.pos = d.pos + r * (rr * el.cos()) + d.axis * (rr * el.sin());
        let slow = 0.35 + 0.35 * fx.rand();
        em.disk.vel = d.vel + t * (v * slow) - r * (0.3 * v) - d.axis * (v * el.sin() * 0.8);
        em.disk.radius = 0.05 * rr;
        em.disk.spread = 0.05 * v;
        fx.pool.rate(&mut em.disk, rate / 4.0, dt);
    }
}

/// Singularity's tendrils: six arms leaving the horizon above and below the disk, dragged round
/// with it.
fn tendrils(fx: &mut Fx, ribbons: RibbonSetId, c: &CastCtx, p: &P, d: &Cast, ext: f32) {
    let set = fx.trails.ribbons(ribbons);
    for (i, &h) in d.tend.iter().enumerate() {
        let a = d.toff[i] + i as f32 * 1.047 + c.age * 1.1;
        let el = (if i % 2 == 1 { 1.0 } else { -1.0 }) * (0.45 + 0.2 * (c.age * 1.3 + i as f32).sin());
        let dir = (d.e1 * a.cos() + d.e2 * a.sin() + d.axis * el).normalize();
        let base = d.pos + dir * (d.radius * 1.1);
        if let Some(r) = set.get_mut(h) {
            r.p0 = base.extend(d.toff[i]);
            r.p1 = dir.extend(d.tlen[i]);
            r.p2 = Vec4::new(0.08 * p.size, 0.12, -2.2, ext);
            r.p3 = Vec4::new(5.0, 7.0, 0.0, 0.85);
            r.color = p.edge;
            r.intensity = 1.2 * p.tendrils;
        }
    }
}

fn bang(kit: &Kit, p: &P, fx: &mut Fx, c: &CastCtx, d: &mut Cast, em: &mut Emitters, r0: f32) {
    d.banged = true;
    let pos = c.pos;
    let cp = p.collapse;
    if d.slot.is_some() {
        d.radius = 0.0;
        d.einstein = 2.6 * r0;
        d.shad = 0.0;
        d.bend = 0.0;
        release_tendrils(fx, kit.ribbons, d);
    }
    d.grav = Some(Grav::Shell { pos, radius: 0.3, width: 1.4, strength: 170.0 * cp });
    d.shock_r = 0.3;
    d.inv_t = 0.0;
    fx.lens.shell.pos = pos;
    fx.lens.shell.radius = 0.25;
    fx.lens.shell.amount = 0.0;
    d.inv_amt = if fx.reduced { 0.35 } else { (0.6 + 0.4 * cp).min(1.0) };
    em.spark.pos = pos;
    em.spark.radial = 14.0 * cp.sqrt();
    fx.pool.burst(&em.spark, 3000.0 * cp);
    em.smoke.pos = pos;
    em.smoke.size_scale = p.size;
    fx.pool.burst(&em.smoke, 50.0 * cp.max(0.3));
    shock(fx, pos, 0.2, 9.0 * p.size, 0.7, 1.4, 0.18 * cp, false);
    shock(fx, Vec3::new(pos.x, 0.05, pos.z), 0.2, 7.0 * p.size, 0.55, 0.7, 0.08 * cp, true);
    corrupt(fx, c, pos, 2.2 * p.size, 2.3 * p.corruption, Pattern::Radial, 0.0);
    fx.impacts.add(ImpactKind::Corruption, pos, 4.0 * p.size, 1.0, 10.0, Some(p.edge));
    let lit = lerp(p.edge, p.disk_color(2.0), 0.5);
    if let Some(l) = light(fx, d.light) {
        l.color = lit;
        l.intensity = 50.0 * cp;
        l.range = 14.0;
        l.pos = pos;
    }
    flash(fx, 0.3 * cp);
    fx.shake += 0.65 * cp;
    if !fx.reduced {
        fx.punch.add(3.5, 0.09);
        fx.hitstop.start(0.07);
    }
    let targets = fx.targets;
        for t in targets {
        let dist = Vec2::new(t.pos.x - pos.x, t.pos.z - pos.z).length();
        let reach = 4.0 * p.size;
        if dist < reach {
            let v = 1.0 - dist / reach + 0.4;
            fx.mark(t.entity, |st| st.corrupt = st.corrupt.max(v));
        }
    }
}

fn rift(kit: &Kit, p: &P, fx: &mut Fx, c: &CastCtx, d: &mut Cast, em: &mut Emitters, dt: f32) {
    let pos = if d.slot.is_some() { d.pos } else { c.to };
    let sz = p.size;
    let h = RIFT_H * sz;
    if c.phase == CastPhase::Travel {
        // It tears open from the middle to the tips, then the wound breathes.
        let open = smooth(0.0, 0.5, c.t);
        let reach = 0.85 + 0.15 * smooth(0.0, 0.25, c.t);
        if d.slot.is_some() {
            d.open = (0.03 + 0.97 * open) * (1.0 + 0.05 * (c.age * 3.1).sin() * (c.age * 7.3).sin());
            d.reach = reach;
            d.shear = p.lensing * (0.14 + 0.86 * smooth(0.0, 0.35, c.t));
            d.flare = 1.1 + 1.2 * (1.0 - open);
            rift_tendrils(fx, kit.ribbons, c, p, d, em, 1.0);
        }
        d.grav = Some(Grav::Attract { pos, strength: 34.0 * sz * p.gravity, softening: 0.4, swallow: 0.5, reach: 9.0 });
        // The floor comes apart and is dragged in: rocks flung up off a ring, dust peeled along it.
        for _ in 0..2 {
            let a = fx.rand() * std::f32::consts::TAU;
            let r = (1.6 + 4.2 * fx.rand()) * sz;
            em.debris.pos = Vec3::new(pos.x + a.cos() * r, 0.1, pos.z + a.sin() * r);
            em.debris.vel = Vec3::new(0.0, 1.4 + 2.2 * fx.rand(), 0.0);
            fx.pool.rate(&mut em.debris, 26.0 * open, dt);
            let a2 = fx.rand() * std::f32::consts::TAU;
            let r2 = (2.0 + 3.6 * fx.rand()) * sz;
            em.dust.pos = Vec3::new(pos.x + a2.cos() * r2, 0.18, pos.z + a2.sin() * r2);
            em.dust.vel = Vec3::new(0.0, 0.5, 0.0);
            fx.pool.rate(&mut em.dust, 11.0 * open, dt);
        }
        // A few sparks and motes spat off the burning edge, a thin dark ash where it tears.
        em.spark.pos = pos + Vec3::Y * ((fx.rand() - 0.5) * 1.7 * h);
        em.spark.radial = 2.2;
        fx.pool.rate(&mut em.spark, 18.0 * open, dt);
        em.mote.pos = pos;
        em.mote.radius = 2.6 * sz;
        fx.pool.rate(&mut em.mote, 45.0 * open, dt);
        em.ash.pos = pos - Vec3::Y * (0.9 * h);
        em.ash.end = pos + Vec3::Y * (0.9 * h);
        fx.pool.rate(&mut em.ash, 50.0 * open, dt);
        // Corruption spreads out from under it, in patches.
        d.splat_t -= dt;
        if d.splat_t <= 0.0 && p.corruption > 0.0 {
            d.splat_t = 0.3;
            let a = fx.rand() * std::f32::consts::TAU;
            let r = (0.8 + 2.8 * smooth(0.0, p.hold, c.t) * (0.5 + 0.5 * fx.rand())) * sz;
            let at = Vec3::new(pos.x + a.cos() * r, 0.0, pos.z + a.sin() * r);
            let radius = (0.9 + 0.5 * fx.rand()) * sz;
            corrupt(fx, c, at, radius, 0.42 * p.corruption, Pattern::Noise, 0.0);
        }
        if let Some(l) = light(fx, d.light) {
            l.pos = pos;
            l.color = p.edge;
            l.intensity = 11.0 * open * (0.8 + 0.2 * (c.age * 31.0).sin() * (c.age * 13.0).sin());
        }
        let targets = fx.targets;
        for t in targets {
            let dist = Vec2::new(t.pos.x - pos.x, t.pos.z - pos.z).length();
            if dist < 3.2 * sz {
                let v = 1.2 - dist / (3.2 * sz);
                fx.mark(t.entity, |st| st.corrupt = st.corrupt.max(v));
            }
        }
        return;
    }
    if c.phase == CastPhase::Impact {
        // It snaps shut, the edge flaring, the shear whipping back.
        let k = (c.t / 0.16).min(1.0);
        let up = Vec3::Y;
        if d.slot.is_some() && d.r_on {
            d.open = (1.0 - k) * (1.0 - k);
            d.shear = p.lensing * (1.0 + 0.8 * (k * std::f32::consts::PI).sin()) * (1.0 - k * k);
            d.flare = 2.0 + 7.0 * k;
            rift_tendrils(fx, kit.ribbons, c, p, d, em, 1.0 - k);
            // It zips shut from both tips towards the middle, spitting at the closing points.
            let yz = 0.92 * h * (1.0 - k);
            em.zip.pos = pos + up * yz;
            fx.pool.burst(&em.zip, 16.0 * p.collapse);
            em.zip.pos = pos - up * yz;
            fx.pool.burst(&em.zip, 16.0 * p.collapse);
            if k >= 1.0 {
                d.r_on = false;
            }
        }
        if k >= 1.0 && !d.banged {
            d.banged = true;
            em.seam.pos = pos - up * (0.55 * h);
            em.seam.end = pos + up * (0.55 * h);
            em.seam.vel = Vec3::new(0.0, 0.8, 0.0);
            fx.pool.burst(&em.seam, 240.0 * p.collapse);
            em.ash.pos = em.seam.pos;
            em.ash.end = em.seam.end;
            fx.pool.burst(&em.ash, 90.0);
            // The scar: the closed seam still burning, a thin jagged line cooling in half a second.
            let (a, b) = (pos - up * (0.85 * h), pos + up * (0.85 * h));
            d.scar = fx.bolts.acquire(Bolt {
                a,
                b,
                branches: 2,
                sub_branches: 2,
                jag: 0.06,
                width: 0.014,
                color: lerp(p.edge, LinearRgba::WHITE, 0.6),
                glow_color: scale(p.edge, 0.12),
                intensity: 26.0 * p.collapse,
                glow_width: 7.0,
                reveal: 1.0,
                snap_to_floor: false,
                seed: c.seed.wrapping_mul(7).wrapping_add(3) & 0xff_ffff,
                branch_seed: c.seed.wrapping_mul(13).wrapping_add(5) & 0xff_ffff,
                ..default()
            });
            // A thin sheet of smoke breathed out along the seam, not a ball at its middle.
            em.seam_smoke.pos = a;
            em.seam_smoke.end = b;
            em.seam_smoke.size_scale = 0.4 * sz;
            fx.pool.burst(&em.seam_smoke, 22.0);
            shock(fx, pos, 0.1, 5.0 * sz, 0.5, 0.9, 0.12 * p.collapse, false);
            d.grav = Some(Grav::Shell { pos, radius: 0.2, width: 1.0, strength: 60.0 * p.collapse });
            d.shock_r = 0.2;
            if let Some(l) = light(fx, d.light) {
                l.intensity = 12.0 * p.collapse;
            }
            flash(fx, 0.12 * p.collapse);
            fx.shake += 0.3 * p.collapse;
            release_tendrils(fx, kit.ribbons, d);
        }
    }
    if let Some(Grav::Shell { radius, strength, .. }) = d.grav.as_mut() {
        d.shock_r += dt * 12.0;
        *radius = d.shock_r;
        *strength = 60.0 * p.collapse * (1.0 - d.shock_r / 6.0).max(0.0);
        if d.shock_r > 6.0 {
            d.grav = None;
        }
    }
    if let Some(i) = d.scar {
        let gone = fx.bolts.get_mut(i).map(|b| {
            b.intensity *= (-dt * 6.0).exp();
            b.intensity < 0.3
        });
        if gone.unwrap_or(true) {
            fx.bolts.release(i);
            d.scar = None;
        }
    }
    if let Some(l) = light(fx, d.light) {
        l.intensity *= (-dt * 6.0).exp();
    }
}

/// Rift's tendrils: each lashes out (fast), thrashes, retracts, then picks a new direction.
fn rift_tendrils(fx: &mut Fx, ribbons: RibbonSetId, c: &CastCtx, p: &P, d: &mut Cast, em: &mut Emitters, gate: f32) {
    let n = d.tend.len();
    let tgt = c.target.and_then(|i| fx.targets.get(i)).map(|t| (t.entity, t.pos));
    for i in 0..n {
        let h = d.tend[i];
        let ph = c.t * d.trate[i] + d.toff[i];
        let cyc = ph.floor() as i32;
        let f = ph - ph.floor();
        if cyc != d.tcyc[i] {
            d.tcyc[i] = cyc;
            d.tlash[i] = false;
            let mut dir = Vec3::new(fx.rand() - 0.5, (fx.rand() - 0.35) * 0.9, fx.rand() - 0.5).normalize_or(Vec3::Y);
            if let Some((_, tp)) = tgt
                && fx.rand() < 0.6
            {
                let aim = (Vec3::new(tp.x, 0.5 + 1.2 * fx.rand(), tp.z) - d.pos).normalize_or_zero();
                dir = (dir + aim * 1.4).normalize_or(dir);
            }
            d.tdir[i] = dir;
            d.tlen[i] = (2.4 + 1.1 * fx.rand()) * p.size;
        }
        let e = gate
            * if ph < 0.0 {
                0.0
            } else if f < 0.2 {
                1.0 - (1.0 - f / 0.2).powi(3)
            } else if f < 0.7 {
                1.0
            } else {
                1.0 - smooth(0.7, 1.0, f)
            };
        let dir = d.tdir[i];
        let y = ((i as f32 + 0.5) / n as f32 - 0.5) * 2.2 * p.size;
        let base = d.pos + Vec3::Y * y;
        if let Some(r) = fx.trails.ribbons(ribbons).get_mut(h) {
            r.p0 = base.extend(i as f32 * 0.37 + 0.1);
            r.p1 = dir.extend(d.tlen[i]);
            r.p2 = Vec4::new(0.055 * p.size, 0.16, 1.2, e);
            r.p3 = Vec4::new(10.0, 9.0, 0.0, 0.85);
            r.color = p.edge;
            r.intensity = 0.55 * p.tendrils;
        }
        // The lash lands: spit sparks at the tip, corrupt the target.
        if gate >= 1.0 && ph > 0.0 && f >= 0.2 && !d.tlash[i] {
            d.tlash[i] = true;
            let tip = base + dir * d.tlen[i];
            em.spark.pos = tip;
            em.spark.radial = 4.0;
            fx.pool.burst(&em.spark, 40.0);
            if let Some((entity, tp)) = tgt
                && tip.distance(Vec3::new(tp.x, 1.1, tp.z)) < 1.4
            {
                fx.mark(entity, |st| st.corrupt = 1.0);
            }
        }
    }
}
