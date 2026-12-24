//! Light: Judgment and Radiant Lance, after Ultra Elements' light.js.
//!
//! Judgment: a storm deck races out from over the target and the sun goes (a raymarched slab of
//! cloud dimming the scene's sun and sky light); it spins, a hole tears open and blazes, a thin
//! ray drops through, then the shaft slams open: a wide sheath of dust lit through the cloud gaps,
//! a kernel of braided plasma lanes, helical threads. The light hits the scene from the axis.
//! Impact: an air and a ground shock, a force shell, a rolling dust ring, rock and molten spatter,
//! the floor fractured and glowing.
//!
//! Radiant Lance: a held beam from the focus: a core ribbon, a soft volume sheath, motes streaming
//! along it, a contact flare, glow splats where it lands, a line light.

use std::sync::Mutex;

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::sigils::{SigilId, SigilStyle};
use z3d_engine::vfx::trails::{RibbonSetId, RibbonsDesc};
use z3d_engine::vfx::volumes::{VolumeDesc, VolumeId, VolumeShape};
use z3d_engine::vfx::{Emitter, Force, FxBlend, ShapeDesc, ShapeId, Shape};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, TargetInfo, colour, number};

const HALO: f32 = 1.6;
/// The shaft's source (above the deck), metres.
const SKY: f32 = 22.0;
/// The storm deck's base and thickness.
const DECK_Y: f32 = 13.0;
const DECK_H: f32 = 8.0;

const BEAM: &str = include_str!("light_beam.wesl");
const KERNEL: &str = include_str!("light_kernel.wesl");
const SHEATH: &str = include_str!("light_sheath.wesl");
const CORE_SHADER: &str = "embedded://z3d_pack_elements/spells/light_core.wesl";
const THREAD_SHADER: &str = "embedded://z3d_pack_elements/spells/light_thread.wesl";
const DECK_SHADER: &str = "embedded://z3d_pack_elements/spells/light_deck.wesl";

/// The light spell's shaders, and the storm's hold on the scene's sun and sky light.
pub fn plugin(app: &mut App) {
    embedded_asset!(app, "light_core.wesl");
    embedded_asset!(app, "light_thread.wesl");
    embedded_asset!(app, "light_deck.wesl");
    app.add_systems(Update, apply_storm.after(crate::spell::run_casts));
}

fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn ease_out_back(x: f32) -> f32 {
    1.0 + 2.70158 * (x - 1.0).powi(3) + 1.70158 * (x - 1.0).powi(2)
}

fn rgb(c: LinearRgba) -> Vec4 {
    Vec4::new(c.red, c.green, c.blue, 0.0)
}

fn mix(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::rgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

/// How far the storm takes the sun and sky light (dim) and how much sky the deck hides (cover),
/// this frame; read by [`apply_storm`].
static STORM: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));

/// What the sun and sky light were before the storm, and what it last wrote.
#[derive(Default)]
struct StormBase {
    dimmed: bool,
    sun: Vec<f32>,
    ambient: f32,
    sun_written: Vec<f32>,
    ambient_written: f32,
}

/// The deck takes the sun and most of the sky light; written back as the storm clears. Whoever
/// sets the sun while it's dimmed (a time-of-day change) wins: the new values become the base.
fn apply_storm(mut suns: Query<&mut DirectionalLight>, ambient: Option<ResMut<GlobalAmbientLight>>, mut base: Local<StormBase>) {
    let (x, cv) = *STORM.lock().unwrap();
    let e = x.max(0.9 * cv);
    let mut ambient = ambient;
    let now: Vec<f32> = suns.iter().map(|s| s.illuminance).collect();
    let amb_now = ambient.as_ref().map_or(0.0, |a| a.brightness);
    if !base.dimmed {
        if e <= 0.0 {
            return;
        }
        base.sun = now.clone();
        base.ambient = amb_now;
        base.dimmed = true;
    } else if now != base.sun_written || (amb_now - base.ambient_written).abs() > 1e-3 {
        base.sun = now.clone();
        base.ambient = amb_now;
    }
    let mut written = Vec::new();
    for (i, mut s) in suns.iter_mut().enumerate() {
        let b = base.sun.get(i).copied().unwrap_or(s.illuminance);
        s.illuminance = b * (1.0 - 0.9 * x);
        written.push(s.illuminance);
    }
    base.sun_written = written;
    if let Some(a) = ambient.as_mut() {
        a.brightness = base.ambient * (1.0 - 0.72 * x);
        base.ambient_written = a.brightness;
    }
    if e <= 0.0 {
        base.dimmed = false;
    }
}

#[derive(Clone)]
struct Emitters {
    mote: Emitter,
    ring_mote: Emitter,
    gather: Emitter,
    feather: Emitter,
    stream: Emitter,
    spark: Emitter,
    fleck: Emitter,
    dust: Emitter,
    rock: Emitter,
    molten: Emitter,
}

/// What every cast shares: the deck, the holes in it, the beam handles.
#[derive(Default)]
struct Shared {
    beam_busy: [bool; 4],
    kernel_busy: [bool; 2],
    hole_busy: [bool; 2],
    holes: [Vec4; 2],
    deck_c: Vec2,
    cover: f32,
    front: f32,
    dim: f32,
    spin: f32,
}

pub struct Kit {
    em: Emitters,
    beams: [VolumeId; 4],
    kernels: [VolumeId; 2],
    sheaths: [VolumeId; 2],
    cores: RibbonSetId,
    threads: RibbonSetId,
    deck: ShapeId,
    shared: Mutex<Shared>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Vol {
    Beam(usize),
    Kernel(usize),
}

#[derive(Default)]
pub struct Cast {
    em: Option<Emitters>,
    src: Vec3,
    end: Vec3,
    g: Vec3,
    dir: Vec3,
    vol: Option<Vol>,
    core: Option<usize>,
    sigil: Option<SigilId>,
    light: Option<usize>,
    vortex: Option<usize>,
    holy: Option<usize>,
    fill: Option<usize>,
    blast: Option<usize>,
    thr: [Option<usize>; 4],
    hole: Option<usize>,
    blast_r: f32,
    r1: f32,
    l: f32,
    splat_t: f32,
    rot: f32,
}

/// The settings, read from the file (with the cast's preset).
struct Look {
    intensity: f32,
    width: f32,
    sigil: f32,
    tilt: f32,
    rays: f32,
    scatter: f32,
    motes: f32,
    feathers: f32,
    glow: f32,
    storm: f32,
    dust: f32,
    molten: f32,
    lance: f32,
    core: LinearRgba,
    color: LinearRgba,
    light: LinearRgba,
    sig: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        let core = colour(s, "core", "#fff4dc");
        let color = colour(s, "color", "#ffb84a");
        Look {
            intensity: number(s, "intensity", 1.0),
            width: number(s, "width", 2.0),
            sigil: number(s, "sigil", 1.5),
            tilt: number(s, "tilt", 18.0),
            rays: number(s, "rays", 0.85),
            scatter: number(s, "scatter", 0.35),
            motes: number(s, "motes", 1.0),
            feathers: number(s, "feathers", 1.0),
            glow: number(s, "glow", 1.0),
            storm: number(s, "storm", 1.0),
            dust: number(s, "dust", 1.0),
            molten: number(s, "molten", 1.0),
            lance: number(s, "lance", 0.6),
            core,
            color,
            light: mix(color, core, 0.4),
            sig: mix(color, core, 0.25),
        }
    }
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let kind = |name: &str| fx.pool.kind(&format!("light.{name}")).unwrap_or(0);
    let mut gather = Emitter::new(kind("mote"), Shape::Shell, 1.0, 0.2, -2.4);
    gather.life_scale = 0.25;
    let em = Emitters {
        mote: Emitter::new(kind("mote"), Shape::Disk, 1.0, 0.6, 0.0),
        ring_mote: Emitter::new(kind("mote"), Shape::Ring, 1.5, 0.25, 0.0),
        gather,
        feather: Emitter::new(kind("feather"), Shape::Line, 0.8, 0.6, 0.0),
        stream: Emitter::new(kind("stream"), Shape::Line, 0.12, 0.6, 0.0),
        spark: Emitter::new(kind("spark"), Shape::Sphere, 0.25, 3.0, 4.0),
        fleck: Emitter::new(kind("fleck"), Shape::Line, 1.5, 0.25, 0.0),
        dust: Emitter::new(kind("dust"), Shape::Ring, 1.0, 0.4, 11.0),
        rock: Emitter::new(kind("rock"), Shape::Disk, 1.0, 2.0, 4.5),
        molten: Emitter::new(kind("molten"), Shape::Disk, 0.8, 3.0, 3.5),
    };
    let volume = |fx: &mut Fx, name: &str, wesl: &str, steps: u32| {
        let mut d = VolumeDesc::new(name, VolumeShape::Capsule, wesl);
        d.max_steps = steps;
        fx.volumes.add(d)
    };
    let beams = [0, 1, 2, 3].map(|_| volume(fx, "Light beam", BEAM, 16));
    let kernels = [0, 1].map(|_| volume(fx, "Judgment kernel", KERNEL, 16));
    let sheaths = [0, 1].map(|_| volume(fx, "Judgment sheath", SHEATH, 12));
    let cores = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Radiant Lance core", CORE_SHADER).max(6).segments(12).emission(CORE_SHADER));
    let threads = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Judgment threads", THREAD_SHADER).max(8).segments(48).emission(THREAD_SHADER));
    let mut desc = ShapeDesc::new("Judgment storm deck", Plane3d::new(Vec3::Y, Vec2::ONE).mesh().build(), DECK_SHADER, FxBlend::Premultiplied);
    desc.double_sided = true;
    let deck = fx.shapes.add(desc);
    {
        let s = fx.shapes.get_mut(deck);
        s.transform = Transform::from_xyz(0.0, DECK_Y, 0.0).with_scale(Vec3::new(170.0, 1.0, 170.0));
    }
    Kit { em, beams, kernels, sheaths, cores, threads, deck, shared: Mutex::new(Shared::default()) }
}

impl Kit {
    fn volume(&self, v: Vol) -> VolumeId {
        match v {
            Vol::Beam(i) => self.beams[i],
            Vol::Kernel(i) => self.kernels[i],
        }
    }
}

/// Places a beam volume along src -> end (the contact), radius `r`.
fn place_beam(fx: &mut Fx, id: VolumeId, src: Vec3, end: Vec3, r: f32) {
    let ax = end - src;
    let l = ax.length().max(1e-3);
    let dir = ax / l;
    let v = fx.volumes.get_mut(id);
    v.rotation = Quat::from_rotation_arc(Vec3::Y, dir);
    v.position = src + dir * (0.5 * l);
    v.scale = Vec3::new(r * HALO, 0.5 * l + r * HALO, r * HALO);
    v.params[1].x = r;
    v.params[1].y = l;
    v.params[2] = src.extend(v.params[2].w);
    v.params[3] = dir.extend(r * HALO);
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, glow: f32, pattern: Pattern, seed: f32, heat: f32, char: f32, crack: f32) {
    fx.ground.splat(Splat { x, z, radius, glow, pattern, seed: seed % 100.0, heat, char, crack, ..default() });
}

/// The point on the pillar's axis at height y.
fn axis_at(d: &Cast, y: f32) -> Vec3 {
    d.g.lerp(d.src, (y - d.g.y) / (d.src.y - d.g.y))
}

/// The first surface along a ray (the floor or a target's body), within `max`; 0 if none.
fn raycast(targets: &[TargetInfo], from: Vec3, dir: Vec3, max: f32) -> f32 {
    let mut best = max + 1.0;
    if dir.y < -1e-4 {
        let t = from.y / -dir.y;
        if t > 0.0 {
            best = best.min(t);
        }
    }
    for t in targets {
        // a vertical cylinder of radius 0.35 from the target's base to its crown
        let o = Vec2::new(from.x - t.pos.x, from.z - t.pos.z);
        let d = Vec2::new(dir.x, dir.z);
        let a = d.dot(d);
        if a < 1e-8 {
            continue;
        }
        let b = o.dot(d);
        let c = o.dot(o) - 0.35 * 0.35;
        let h = b * b - a * c;
        if h < 0.0 {
            continue;
        }
        let s = (-b - h.sqrt()) / a;
        let y = from.y + dir.y * s;
        if s > 0.0 && y > t.pos.y && y < t.top {
            best = best.min(s);
        }
    }
    if best <= max { best } else { 0.0 }
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let p = Look::read(s);
        let judgment = c.form != "Radiant Lance";
        match phase {
            CastPhase::Charge => {
                let t = &mut c.durations;
                if judgment {
                    (t.charge, t.impact, t.linger) = (1.3, 0.55, 3.4);
                } else {
                    (t.charge, t.impact, t.linger) = (0.45, 0.3, 1.4);
                }
                *d = Cast { em: Some(self.em.clone()), rot: (c.seed % 628) as f32 / 100.0, ..default() };
                let mut sh = self.shared.lock().unwrap();
                if judgment {
                    if let Some(i) = (0..2).find(|&i| !sh.kernel_busy[i]) {
                        sh.kernel_busy[i] = true;
                        d.vol = Some(Vol::Kernel(i));
                        let ke = fx.volumes.get_mut(self.kernels[i]);
                        ke.visible = false;
                        ke.params[2].w = (c.seed % 997) as f32 / 97.0;
                        let shv = fx.volumes.get_mut(self.sheaths[i]);
                        shv.visible = false;
                        shv.params[2].w = (c.seed % 389) as f32 / 41.0;
                    }
                    for slot in d.thr.iter_mut() {
                        *slot = fx.trails.ribbons(self.threads).acquire();
                        if let Some(h) = slot.and_then(|h| fx.trails.ribbons(self.threads).get_mut(h)) {
                            h.intensity = 0.0;
                        }
                    }
                    if let Some(i) = (0..2).find(|&i| !sh.hole_busy[i]) {
                        sh.hole_busy[i] = true;
                        sh.holes[i] = Vec4::ZERO;
                        d.hole = Some(i);
                    }
                    d.fill = fx.lights.acquire();
                    if let Some(l) = d.fill.and_then(|i| fx.lights.get_mut(i)) {
                        l.color = LinearRgba::rgb(1.0, 0.42, 0.12);
                        l.intensity = 0.0;
                        l.range = 13.0;
                        l.end = None;
                    }
                } else {
                    if let Some(i) = (0..4).find(|&i| !sh.beam_busy[i]) {
                        sh.beam_busy[i] = true;
                        d.vol = Some(Vol::Beam(i));
                        let v = fx.volumes.get_mut(self.beams[i]);
                        v.visible = false;
                        v.params[2].w = (c.seed % 997) as f32 / 97.0;
                    }
                    d.core = fx.trails.ribbons(self.cores).acquire();
                    if let Some(h) = d.core.and_then(|h| fx.trails.ribbons(self.cores).get_mut(h)) {
                        h.intensity = 0.0;
                    }
                }
                drop(sh);
                d.light = fx.lights.acquire();
                if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.color = p.light;
                    l.intensity = 0.0;
                    l.shadows = true;
                    l.end = None;
                }
                if judgment {
                    // the ground point under the target, and a sky source leaning away from the
                    // caster and a little sideways: the hole stays in frame
                    d.g = Vec3::new(c.to.x, 0.0, c.to.z);
                    let side = if c.seed & 1 == 1 { 1.0 } else { -1.0 };
                    let tan = p.tilt.to_radians().tan() * SKY;
                    let flat = Vec3::new(-c.dir.z, 0.0, c.dir.x).normalize_or_zero() * (side * tan * 0.35);
                    d.src = Vec3::new(d.g.x + flat.x + c.dir.x * tan, d.g.y + SKY, d.g.z + flat.z + c.dir.z * tan);
                    d.dir = (d.g - d.src).normalize();
                    d.end = d.g;
                    d.l = d.src.distance(d.g);
                    d.r1 = 0.5 * p.width;
                    d.sigil = fx.sigils.acquire(SigilStyle::Holy);
                    if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
                        sg.pos = d.g;
                        sg.normal = Vec3::Y;
                        sg.radius = p.sigil;
                        sg.color = p.sig;
                        sg.seed = (c.seed % 1000) as f32;
                        sg.rotation = d.rot;
                        sg.reveal = 0.0;
                        sg.intensity = 0.0;
                    }
                    if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                        l.range = 11.0;
                        l.pos = d.g + Vec3::Y * 2.8;
                    }
                } else {
                    d.src = c.from;
                    d.dir = (c.to - c.from).normalize_or(Vec3::NEG_Z);
                    d.sigil = fx.sigils.acquire(SigilStyle::Holy);
                    if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
                        sg.pos = c.from + d.dir * 0.32;
                        sg.normal = d.dir;
                        sg.radius = 0.5;
                        sg.color = p.sig;
                        sg.seed = (c.seed % 1000) as f32;
                        sg.rotation = d.rot;
                        sg.reveal = 0.0;
                        sg.intensity = 0.0;
                    }
                    if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                        l.range = 6.0;
                        l.pos = c.from;
                    }
                }
            }
            CastPhase::Travel => {
                // the lance lands on the first surface between the focus and the target
                let dist = c.from.distance(c.to);
                let hit = raycast(fx.targets, c.from, d.dir, dist + 0.6);
                d.end = if hit > 0.3 { c.from + d.dir * hit } else { c.to };
                d.l = c.from.distance(d.end);
                d.r1 = 0.5 * p.lance;
                if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.range = 9.0;
                    l.pos = c.from;
                    l.end = Some(d.end);
                }
                d.holy = Some(fx.impacts.add(ImpactKind::Holy, d.end, 1.1, 1.2 * p.glow, 1.2, Some(p.light)));
                fx.flash.add(0.12 * p.intensity);
                fx.shake += 0.15;
            }
            CastPhase::Impact => {
                if judgment {
                    self.slam(fx, c, &p, d);
                } else if let Some(em) = d.em.as_mut() {
                    // the lance lets go: a last burst where it landed
                    em.spark.pos = d.end;
                    em.spark.vel = Vec3::new(0.0, 1.5, 0.0);
                    fx.pool.burst(&em.spark, 260.0 * p.motes);
                    em.mote.pos = d.end;
                    em.mote.radius = 0.3;
                    em.mote.vel = Vec3::new(0.0, 2.2, 0.0);
                    fx.pool.burst(&em.mote, 200.0 * p.motes);
                    splat(fx, d.end.x, d.end.z, 1.4, 0.8 * p.glow, Pattern::Ring, c.seed as f32 + 3.0, 0.0, 0.0, 0.0);
                    fx.shake += 0.18;
                }
            }
            CastPhase::Done => self.release(fx, d),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let p = Look::read(s);
        d.rot += dt * if c.form == "Radiant Lance" { 2.6 } else { 0.35 };
        if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
            sg.rotation = d.rot;
            sg.color = p.sig;
        }
        let Some(mut em) = d.em.take() else { return };
        if c.form == "Radiant Lance" {
            self.lance(fx, c, &p, d, &mut em, dt);
        } else {
            self.judgment(fx, c, &p, d, &mut em, dt);
        }
        d.em = Some(em);
    }

    fn tick(&self, fx: &mut Fx, dt: f32) {
        let mut sh = self.shared.lock().unwrap();
        // the deck follows the strongest live Judgment; nothing to draw once it has cleared
        let cam_y = fx.camera.y;
        let seen = sh.cover * (1.0 - ss(DECK_Y - 3.0, DECK_Y - 1.0, cam_y));
        let deck = fx.shapes.get_mut(self.deck);
        deck.visible = seen > 0.002;
        if deck.visible {
            sh.spin += dt * (0.14 + 0.45 * sh.dim);
            deck.params[0] = Vec4::new(DECK_Y, DECK_H, seen, sh.front);
            deck.params[1] = Vec4::new(sh.spin, 0.37 + sh.spin * 0.012, 9.0, 0.0);
            deck.params[2] = sh.deck_c.extend(0.0).extend(0.0);
            deck.params[3] = sh.holes[0];
            deck.params[4] = sh.holes[1];
        }
        *STORM.lock().unwrap() = (sh.dim, seen);
        sh.cover = 0.0;
        sh.dim = 0.0;
        sh.front = 0.0;
    }
}

impl Kit {
    fn release(&self, fx: &mut Fx, d: &mut Cast) {
        let mut sh = self.shared.lock().unwrap();
        match d.vol.take() {
            Some(Vol::Beam(i)) => {
                fx.volumes.get_mut(self.beams[i]).visible = false;
                sh.beam_busy[i] = false;
            }
            Some(Vol::Kernel(i)) => {
                fx.volumes.get_mut(self.kernels[i]).visible = false;
                fx.volumes.get_mut(self.sheaths[i]).visible = false;
                sh.kernel_busy[i] = false;
            }
            None => {}
        }
        for slot in d.thr.iter_mut() {
            if let Some(h) = slot.take() {
                fx.trails.ribbons(self.threads).release(h);
            }
        }
        if let Some(i) = d.hole.take() {
            sh.hole_busy[i] = false;
            sh.holes[i] = Vec4::ZERO;
        }
        drop(sh);
        if let Some(h) = d.core.take() {
            fx.trails.ribbons(self.cores).release(h);
        }
        if let Some(i) = d.sigil.take() {
            fx.sigils.release(i);
        }
        for l in [d.light.take(), d.fill.take()].into_iter().flatten() {
            fx.lights.release(l);
        }
        for f in [d.vortex.take(), d.blast.take()].into_iter().flatten() {
            fx.pool.remove_force(f);
        }
        d.holy = None;
    }

    fn judgment(&self, fx: &mut Fx, c: &CastCtx, p: &Look, d: &mut Cast, em: &mut Emitters, dt: f32) {
        let base = 4.4 * p.intensity;
        let st = p.storm;
        let (mut rk, mut rs, mut ik, mut is) = (0.0, 0.0, 0.0, 0.0);
        let mut head = d.l + 5.0;
        let (mut thr, mut thr_w) = (0.0, 0.035);
        let (hole_r, hole_i, cov, dm): (f32, f32, f32, f32);
        let mut fr = 200.0;
        match c.phase {
            CastPhase::Charge => {
                let k = c.t / c.durations.charge;
                if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
                    sg.reveal = ss(0.0, 0.85, k);
                    sg.intensity = (2.0 + 4.0 * k) * p.intensity;
                }
                if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.intensity = 30.0 * k * k * p.intensity;
                }
                em.ring_mote.pos = d.g + Vec3::Y * 0.05;
                em.ring_mote.radius = p.sigil * 0.92;
                em.ring_mote.vel = Vec3::new(0.0, 0.7, 0.0);
                fx.pool.rate(&mut em.ring_mote, 450.0 * k * p.motes, dt);
                // the air pulled in under it: dust creeping towards the sigil
                em.dust.pos = d.g + Vec3::Y * 0.1;
                em.dust.radius = p.sigil * 2.2;
                em.dust.radial = -2.6;
                em.dust.vel = Vec3::new(0.0, 0.3, 0.0);
                em.dust.size_scale = 0.45;
                fx.pool.rate(&mut em.dust, 40.0 * k * p.dust, dt);
                // the storm races out from over the target; the sun goes; the hole tears open
                cov = st;
                fr = 10.0 + 170.0 * k * k;
                dm = st * ss(0.05, 0.8, k);
                let x = ((k - 0.4) / 0.6).clamp(0.0, 1.0);
                hole_r = 3.4 * x * x;
                hole_i = 9.0 * x * x * x * p.intensity;
                // the pilot ray, descending through the hole over the last 40%
                if k > 0.6 {
                    let y = (k - 0.6) / 0.4;
                    rk = 0.12;
                    ik = base * 3.5;
                    head = d.l * y * y + 0.6;
                    thr = 26.0 * y * p.intensity;
                    thr_w = 0.02;
                }
            }
            CastPhase::Impact => {
                let t = c.t;
                rk = (d.r1 * ease_out_back((t / 0.12).min(1.0))).max(0.12);
                rs = d.r1 * 3.1 * (1.0 - (-t * 14.0).exp());
                ik = base * (1.0 + 2.0 * (-t / 0.07).exp());
                is = 0.42 * p.intensity * (1.0 + 1.3 * (-t / 0.14).exp());
                thr = 16.0 * p.intensity * (1.0 + 1.5 * (-t / 0.07).exp());
                cov = st;
                dm = st;
                hole_r = 3.4 + 4.0 * (1.0 - (-t * 6.0).exp());
                hole_i = 9.0 * p.intensity * (1.0 + 2.0 * (-t / 0.1).exp());
                if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.intensity = 3000.0 * p.intensity * (1.0 + 1.2 * (-t / 0.09).exp());
                }
                if let Some(l) = d.fill.and_then(|i| fx.lights.get_mut(i)) {
                    l.intensity = 70.0 * p.molten * (1.0 + (-t / 0.2).exp());
                }
                if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
                    sg.intensity = 7.0 * p.intensity * (-t / 0.15).exp() + 1.5 * p.intensity;
                }
                if let Some(i) = d.holy {
                    fx.impacts.list[i].age = 0.0;
                }
                beam_particles(fx, d, p, em, rs, dt, 1.0);
            }
            _ => {
                // linger: the shaft holds, collapses to a thread and goes; the hole closes, the
                // storm clears
                let t = c.t;
                let lg = c.durations.linger;
                let y = ((t - 1.0) / 0.5).clamp(0.0, 1.0);
                let q = (1.0 - y) * (1.0 - y);
                rk = if y < 1.0 { d.r1 + (0.04 - d.r1) * y.powf(1.5) } else { 0.0 };
                rs = d.r1 * 3.1 * (1.0 - 0.65 * y);
                ik = base * q;
                is = 0.42 * p.intensity * q;
                thr = 16.0 * p.intensity * q;
                hole_r = (7.4 * (1.0 - ss(0.9, 2.1, t))).max(0.0);
                hole_i = 9.0 * p.intensity * q;
                cov = st * (1.0 - ss(1.5, lg, t));
                dm = st * (1.0 - ss(1.1, lg - 0.8, t));
                if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.intensity = 3000.0 * p.intensity * q + 14.0 * p.intensity * (1.0 - t / 2.0).max(0.0);
                }
                if let Some(l) = d.fill.and_then(|i| fx.lights.get_mut(i)) {
                    l.intensity = 70.0 * p.molten * (-t / 1.1).exp();
                }
                if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
                    sg.intensity = 1.5 * p.intensity * (1.0 - t / lg);
                    sg.reveal = 1.0 - ss(0.3, 0.8, t / lg);
                }
                if t > 1.6
                    && let Some(f) = d.vortex.take()
                {
                    fx.pool.remove_force(f);
                }
                beam_particles(fx, d, p, em, rs.max(0.3), dt, q);
            }
        }
        if let Some(f) = d.blast {
            d.blast_r += dt * 21.0;
            if d.blast_r > 17.0 {
                fx.pool.remove_force(f);
                d.blast = None;
            } else {
                fx.pool.set_force(f, Force::Shell { pos: d.g + Vec3::Y * 0.3, radius: d.blast_r, width: 2.2, strength: 130.0 * (1.0 - d.blast_r / 17.0).max(0.0) });
            }
        }
        // the deck
        {
            let mut sh = self.shared.lock().unwrap();
            sh.cover = sh.cover.max(cov);
            sh.front = sh.front.max(fr);
            sh.dim = sh.dim.max(dm);
            if let Some(h) = d.hole {
                let a = axis_at(d, DECK_Y + 0.4 * DECK_H);
                sh.holes[h] = Vec4::new(a.x, a.z, hole_r, hole_i);
                if h == 0 || !sh.hole_busy[0] {
                    sh.deck_c = Vec2::new(a.x, a.z);
                }
            }
        }
        // the shaft's volumes and threads
        if let Some(Vol::Kernel(i)) = d.vol {
            let (ke, shv) = (self.kernels[i], self.sheaths[i]);
            let on = rk > 0.01 && ik > 0.01;
            fx.volumes.get_mut(ke).visible = on;
            if on {
                place_beam(fx, ke, d.src, d.g, rk);
                let v = fx.volumes.get_mut(ke);
                v.params[0] = Vec4::new(ik, p.rays, p.scatter, head);
                v.params[1].w = 0.18;
                v.params[4] = rgb(p.core);
                v.params[5] = rgb(p.color);
            }
            let on = rs > 0.05 && is > 0.005;
            fx.volumes.get_mut(shv).visible = on;
            if on {
                place_beam(fx, shv, d.src, d.g, rs / HALO);
                let v = fx.volumes.get_mut(shv);
                v.params[0] = Vec4::new(is, p.rays, p.scatter, head);
                v.params[1].z = if c.phase == CastPhase::Charge { 0.0 } else { p.dust.clamp(0.0, 2.0) };
                v.params[4] = rgb(p.core);
                v.params[5] = rgb(p.color);
            }
        }
        for j in 0..4 {
            let Some(h) = d.thr[j] else { continue };
            let Some(r) = fx.trails.ribbons(self.threads).get_mut(h) else { continue };
            r.intensity = thr * (0.6 + 0.4 * ((j as f32 * 2.3) % 1.0));
            if thr <= 0.01 {
                continue;
            }
            r.p0 = d.src.extend(thr_w * if j == 0 { 1.3 } else { 1.0 });
            r.p1 = d.g.extend(((c.seed % 83) as f32 * 0.137 + j as f32 * 0.31) % 1.0);
            r.p2 = Vec4::new(rk.max(0.05) * (0.16 + 0.11 * j as f32), if j & 1 == 1 { -1.0 } else { 1.0 } * (0.5 + 0.13 * j as f32), 0.0, head);
            r.p3 = Vec4::new(1.2 + j as f32 * 0.4, d.l, 0.0, 0.0);
            r.color = p.core;
        }
        if c.phase != CastPhase::Charge && rk > 0.2 {
            d.splat_t -= dt;
            if d.splat_t <= 0.0 {
                d.splat_t = 0.2;
                let m = p.molten;
                splat(fx, d.g.x, d.g.z, rk * 2.2, 0.3 * p.glow, Pattern::Noise, c.seed as f32 + c.age * 10.0, 0.8 * m, 0.3 * m, 0.0);
            }
        }
    }

    /// Judgment lands: the pillar slams open (the rest animates in update).
    fn slam(&self, fx: &mut Fx, c: &CastCtx, p: &Look, d: &mut Cast) {
        let Some(mut em) = d.em.take() else { return };
        let g = d.g;
        let r1 = d.r1;
        let m = p.molten;
        let seed = c.seed as f32;
        fx.flash.add(0.5 * p.intensity);
        fx.shake += 0.6;
        if !fx.reduced {
            fx.punch.add(2.6, 0.08);
            fx.hitstop.start(0.05);
        }
        // the floor: fused and fractured under the contact, a wide scorch and glow round it
        splat(fx, g.x, g.z, r1 * 2.4, 0.9 * p.glow, Pattern::Radial, seed, 1.8 * m, 0.9 * m, 0.0);
        splat(fx, g.x, g.z, r1 * 3.6, 0.3 * p.glow, Pattern::Noise, seed + 7.0, 1.0 * m, 0.8 * m, 0.0);
        splat(fx, g.x, g.z, r1 * 2.0, 0.0, Pattern::Lichtenberg, seed + 3.0, 0.0, 0.2, 3.2 * m);
        splat(fx, g.x, g.z, p.sigil * 1.05, 1.2 * p.glow, Pattern::Ring, seed + 1.0, 0.0, 0.0, 0.0);
        d.holy = Some(fx.impacts.add(ImpactKind::Holy, g - Vec3::Y, 2.4, 0.5 * p.glow, 3.5, Some(p.light)));
        // the shock: one along the floor out to the wall, one in the air
        fx.shocks.spawn(Shock { pos: g + Vec3::Y * 0.02, radius0: r1 * 0.6, radius1: 15.0, duration: 0.75, thickness: 0.9, distortion: 0.05, color: p.color, intensity: 2.6 * p.intensity, ground: true });
        fx.shocks.spawn(Shock { pos: g + Vec3::Y * 1.4, radius0: r1, radius1: 9.0, duration: 0.4, thickness: 1.1, distortion: 0.1, color: p.color, intensity: 0.0, ground: false });
        d.blast_r = r1;
        d.blast = Some(fx.pool.add_force(Force::Shell { pos: g + Vec3::Y * 0.3, radius: r1, width: 2.2, strength: 130.0 }));
        // the dust ring: a fast thin front and a slower heavy bank
        em.dust.pos = g + Vec3::Y * 0.12;
        em.dust.radius = r1 * 1.25;
        em.dust.vel = Vec3::new(0.0, 0.5, 0.0);
        em.dust.radial = 13.0;
        em.dust.size_scale = 1.0;
        fx.pool.burst(&em.dust, 150.0 * p.dust);
        em.dust.radial = 6.0;
        em.dust.size_scale = 1.3;
        fx.pool.burst(&em.dust, 70.0 * p.dust);
        em.rock.pos = g + Vec3::Y * 0.1;
        em.rock.radius = r1 * 1.2;
        em.rock.vel = Vec3::new(0.0, 5.5, 0.0);
        fx.pool.burst(&em.rock, 44.0 * m);
        em.molten.pos = g + Vec3::Y * 0.06;
        em.molten.radius = r1 * 0.9;
        em.molten.vel = Vec3::new(0.0, 3.2, 0.0);
        fx.pool.burst(&em.molten, 420.0 * m);
        em.spark.pos = g + Vec3::Y * 0.1;
        em.spark.radius = r1 * 0.5;
        em.spark.vel = Vec3::new(0.0, 3.0, 0.0);
        fx.pool.burst(&em.spark, 300.0 * p.motes);
        em.mote.pos = g + Vec3::Y * 0.05;
        em.mote.radius = r1;
        em.mote.vel = Vec3::new(0.0, 3.5, 0.0);
        em.mote.spread = 1.6;
        em.mote.radial = 1.2;
        fx.pool.burst(&em.mote, 400.0 * p.motes);
        em.mote.spread = 0.6;
        em.mote.radial = 0.0;
        em.feather.pos = axis_at(d, g.y + 2.0);
        em.feather.end = axis_at(d, g.y + 9.0);
        em.feather.radius = r1 * 0.8;
        em.feather.vel = Vec3::new(0.0, -0.2, 0.0);
        fx.pool.burst(&em.feather, 16.0 * p.feathers);
        // the light stops being a rune projector and hits the whole scene from the axis, hard
        let axis = axis_at(d, g.y + 11.0);
        if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            l.range = 44.0;
            l.pos = axis;
            l.color = p.light;
        }
        if let Some(l) = d.fill.and_then(|i| fx.lights.get_mut(i)) {
            l.pos = g + Vec3::Y * 0.9;
        }
        d.vortex = Some(fx.pool.add_force(Force::Vortex { pos: g, axis: Vec3::Y, radius: r1 * 0.7, circulation: 3.5, lift: 1.4, inflow: 0.4, height: 9.0 }));
        d.em = Some(em);
    }

    fn lance(&self, fx: &mut Fx, c: &CastCtx, p: &Look, d: &mut Cast, em: &mut Emitters, dt: f32) {
        let base = 30.0 * p.intensity;
        let (mut r, mut i, mut core) = (0.0, 0.0, 0.0);
        let mut head = d.l + 1.0;
        match c.phase {
            CastPhase::Charge => {
                let k = c.t / c.durations.charge;
                if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
                    sg.reveal = k.powf(0.7);
                    sg.intensity = 5.0 * k * p.intensity;
                }
                em.gather.pos = c.from;
                fx.pool.rate(&mut em.gather, 900.0 * k * p.motes, dt);
                if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.intensity = 14.0 * k * p.intensity;
                }
            }
            CastPhase::Travel => {
                let t = c.t;
                head = (d.l + 1.0).min(t * 160.0);
                r = d.r1 * (1.0 + 0.05 * (c.age * 47.0).sin() * (c.age * 13.0).sin());
                i = base * (1.0 + 1.2 * (-t / 0.08).exp());
                core = 16.0 * p.intensity * (1.0 + (-t / 0.08).exp());
                if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
                    sg.reveal = 1.0;
                    sg.intensity = 7.0 * p.intensity;
                }
                if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.intensity = 45.0 * p.intensity * (1.0 + (-t / 0.1).exp()) * (0.92 + 0.08 * (c.age * 31.0).sin());
                }
                if let Some(h) = d.holy {
                    fx.impacts.list[h].age = 0.0;
                }
                if head >= d.l {
                    em.stream.pos = c.from;
                    em.stream.end = d.end;
                    em.stream.vel = d.dir * 9.0;
                    fx.pool.rate(&mut em.stream, 1500.0 * p.motes, dt);
                    em.spark.pos = d.end;
                    em.spark.radius = 0.15;
                    em.spark.vel = d.dir * -1.5;
                    fx.pool.rate(&mut em.spark, 350.0 * p.motes, dt);
                    em.mote.pos = d.end;
                    em.mote.radius = 0.25;
                    em.mote.vel = Vec3::new(0.0, 1.4, 0.0);
                    fx.pool.rate(&mut em.mote, 250.0 * p.motes, dt);
                    d.splat_t -= dt;
                    if d.splat_t <= 0.0 {
                        d.splat_t = 0.15;
                        let rad = if d.end.y < 0.4 { 1.1 } else { 0.8 };
                        splat(fx, d.end.x, d.end.z, rad, 0.3 * p.glow, Pattern::Radial, c.seed as f32 + c.age * 10.0, 0.0, 0.0, 0.0);
                    }
                }
            }
            _ => {
                let t = c.t;
                let y = if c.phase == CastPhase::Impact { (t / c.durations.impact).clamp(0.0, 1.0) } else { 1.0 };
                r = if y < 1.0 { d.r1 * (1.0 - y).powi(2) + 0.01 } else { 0.0 };
                i = base * (1.0 - y).powi(2);
                core = 16.0 * p.intensity * (1.0 - y).powi(3);
                if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.intensity *= (-dt / 0.12).exp();
                }
                if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
                    sg.intensity = 7.0 * p.intensity * (1.0 - y * 0.5);
                    sg.reveal = if c.phase == CastPhase::Linger { 1.0 - ss(0.0, 0.7, t / c.durations.linger) } else { 1.0 };
                }
            }
        }
        if let Some(Vol::Beam(b)) = d.vol {
            let id = self.volume(Vol::Beam(b));
            let on = r > 0.01 && i > 0.01;
            fx.volumes.get_mut(id).visible = on;
            if on {
                place_beam(fx, id, c.from, d.end, r);
                let v = fx.volumes.get_mut(id);
                v.params[0] = Vec4::new(i, p.rays * 0.6, p.scatter, head);
                v.params[1].z = (0.35 / d.l.max(1e-3)).min(0.5);
                v.params[1].w = 1.6;
                v.params[4] = rgb(p.core);
                v.params[5] = rgb(p.color);
            }
        }
        // the full-res core: fades when seen end-on (the strip degenerates)
        if let Some(h) = d.core {
            let camera = fx.camera;
            let src = c.from;
            let end = d.end;
            let fade = (0.2 / d.l.max(1e-3)).min(0.5);
            if let Some(rb) = fx.trails.ribbons(self.cores).get_mut(h) {
                rb.p0 = src.extend(0.2 * p.lance);
                rb.p1 = end.extend(0.0);
                rb.p2 = Vec4::new((h as f32 * 7.31) % std::f32::consts::TAU, src.distance(end), fade, head);
                rb.color = p.core;
                let al = (end - src).normalize_or_zero().dot((src - camera).normalize_or_zero()).abs();
                rb.intensity = core * (1.0 - al.powi(6));
            }
        }
    }
}

/// Motes rising through the pillar, feathers tumbling down it, dust glinting in the shaft.
fn beam_particles(fx: &mut Fx, d: &Cast, p: &Look, em: &mut Emitters, r: f32, dt: f32, k: f32) {
    if k <= 0.0 {
        return;
    }
    em.mote.pos = d.g + Vec3::Y * 0.05;
    em.mote.radius = r * 0.28;
    em.mote.vel = Vec3::new(0.0, 1.2, 0.0);
    fx.pool.rate(&mut em.mote, 420.0 * p.motes * k, dt);
    em.feather.pos = axis_at(d, d.g.y + 2.0);
    em.feather.end = axis_at(d, d.g.y + 9.0);
    em.feather.radius = r * 0.25;
    em.feather.vel = Vec3::new(0.0, -0.3, 0.0);
    fx.pool.rate(&mut em.feather, 45.0 * p.feathers * k, dt);
    em.fleck.pos = axis_at(d, d.g.y + 0.5);
    em.fleck.end = axis_at(d, d.g.y + 11.0);
    em.fleck.radius = r * 0.62;
    em.fleck.vel = Vec3::new(0.0, -0.12, 0.0);
    fx.pool.rate(&mut em.fleck, 1300.0 * p.dust * k, dt);
    em.dust.pos = d.g + Vec3::Y * 0.1;
    em.dust.radius = (r * 0.32).max(0.4);
    em.dust.radial = 3.0;
    em.dust.vel = Vec3::new(0.0, 0.8, 0.0);
    em.dust.size_scale = 0.8;
    fx.pool.rate(&mut em.dust, 34.0 * p.dust * k, dt);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lance_lands_on_the_floor_or_the_first_target() {
        let target = TargetInfo { entity: Entity::PLACEHOLDER, pos: Vec3::new(0.0, 0.0, -5.0), top: 2.0 };
        let from = Vec3::new(0.0, 1.0, 0.0);
        // straight at the target's body
        let hit = raycast(&[target], from, Vec3::NEG_Z, 10.0);
        assert!((hit - 4.65).abs() < 1e-3, "{hit}");
        // down at the floor
        let dir = Vec3::new(0.0, -1.0, -1.0).normalize();
        let hit = raycast(&[], from, dir, 10.0);
        assert!((hit - 2f32.sqrt()).abs() < 1e-3, "{hit}");
        // nothing within reach
        assert_eq!(raycast(&[], from, Vec3::NEG_Z, 10.0), 0.0);
    }

    #[test]
    fn the_shaft_springs_open_past_its_width_and_settles() {
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-6);
        assert!(ease_out_back(0.0).abs() < 1e-6);
        assert!(ease_out_back(0.75) > 1.0);
    }
}
