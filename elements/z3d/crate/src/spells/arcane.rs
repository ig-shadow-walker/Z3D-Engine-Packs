//! Arcane: Arcane Barrage and Aegis (after Ultra Elements' arcane.js).
//!
//! Arcane Barrage: a runic launch circle opens in front of the caster's focus, then fires its
//! missiles from the rim 60 ms apart. Each is a head steered by true proportional navigation (plus
//! a pursuit term that grows with age, so nothing orbits forever), a corkscrew weave and a thrust
//! to cruise speed; drawn as a white-hot plasma knot motion-streaked along its screen velocity, a
//! ribbon trail with heat shimmer and streaking sparkles. The swarm is one line light from the
//! first missile to the last. Each impact: a plasma burst, sparks and white-hot grit, a distortion
//! shock, a scorch, a ring in the ground field.
//!
//! Aegis: a dome of energy membrane (soap-film optics, plasma filaments, refraction where it
//! bends) rises from a floor circle round the target (or the caster), rings like a struck drum,
//! ripples where missiles hit it, sheds sparks and motes, and burns away crown first at the end.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::sigils::{SigilId, SigilStyle};
use z3d_engine::vfx::trails::TrailId;
use z3d_engine::vfx::{EffectLight, Emitter, FxBlend, ParticlePool, Shape, ShapeDesc, ShapeId};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, TargetInfo, colour, number};

const TAU: f32 = std::f32::consts::TAU;
const MAX_MISSILES: usize = 12;
const LAUNCH_GAP: f32 = 0.06;
const MAX_SHIELDS: usize = 3;
const MAX_HITS: usize = 8;
const MAX_POPS: usize = 48;
/// Sprite drawings, one per cast at a time.
const SPRITE_SLOTS: usize = 6;
const FORM_TIME: f32 = 0.45;
const DISSOLVE_TIME: f32 = 0.8;

pub const SPRITE_SHADER: &str = "embedded://z3d_pack_elements/spells/arcane_sprite.wesl";
pub const SHIELD_SHADER: &str = "embedded://z3d_pack_elements/spells/arcane_shield.wesl";

/// Its shaders, embedded in the pack.
pub fn plugin(app: &mut App) {
    embedded_asset!(app, "arcane_sprite.wesl");
    embedded_asset!(app, "arcane_shield.wesl");
}

// --- sprites (shared with Starfall) ---------------------------------------------------------------

/// One sprite: three vec4s its shader reads (FX0..FX2).
pub type Sprite = [Vec4; 3];

/// A mesh of camera-facing quads, one per sprite (corners in position.xy, the sprite's numbers in
/// ATTRIBUTE_FX 0..2 on every corner).
pub fn sprite_mesh(sprites: &[Sprite]) -> Mesh {
    let n = sprites.len();
    let mut position = Vec::with_capacity(n * 4);
    let mut a = Vec::with_capacity(n * 4);
    let mut b = Vec::with_capacity(n * 4);
    let mut v = Vec::with_capacity(n * 4);
    let mut indices = Vec::with_capacity(n * 6);
    for (i, s) in sprites.iter().enumerate() {
        for corner in [[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]] {
            position.push(corner);
            a.push(s[0].to_array());
            b.push(s[1].to_array());
            v.push(s[2].to_array());
        }
        let o = (i * 4) as u32;
        indices.extend_from_slice(&[o, o + 1, o + 2, o, o + 2, o + 3]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, position);
    mesh.insert_attribute(ATTRIBUTE_FX[0], a);
    mesh.insert_attribute(ATTRIBUTE_FX[1], b);
    mesh.insert_attribute(ATTRIBUTE_FX[2], v);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// A burst sprite that plays out over its life.
#[derive(Clone, Copy, Default)]
pub struct Pop {
    pub pos: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub color: Vec3,
    pub seed: f32,
}

/// Up to [`MAX_POPS`] bursts, the oldest replaced.
#[derive(Default)]
pub struct Pops {
    list: Vec<Pop>,
    head: usize,
}

impl Pops {
    pub fn add(&mut self, pos: Vec3, size: f32, c: LinearRgba, k: f32, life: f32, seed: f32) {
        let p = Pop { pos, age: 0.0, life, size, color: Vec3::new(c.red, c.green, c.blue) * k, seed };
        if self.list.len() < MAX_POPS {
            self.list.push(p);
        } else {
            self.list[self.head] = p;
            self.head = (self.head + 1) % MAX_POPS;
        }
    }

    /// Ages them and adds the live ones as sprites (type 1 + age/life, seed in v.w).
    pub fn draw(&mut self, dt: f32, out: &mut Vec<Sprite>) {
        for q in &mut self.list {
            if q.age >= q.life {
                continue;
            }
            q.age += dt;
            if q.age >= q.life {
                continue;
            }
            out.push([q.pos.extend(q.size), q.color.extend(1.0 + q.age / q.life), Vec4::new(0.0, 0.0, 0.0, q.seed)]);
        }
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.head = 0;
    }
}

/// Sprite drawings handed out to casts.
pub struct SpriteSlots {
    shapes: Vec<ShapeId>,
    busy: Mutex<Vec<bool>>,
}

impl SpriteSlots {
    /// `mode` goes to the shader as params[0].x.
    pub fn new(fx: &mut Fx, name: &str, shader: &str, mode: f32) -> Self {
        let shapes = (0..SPRITE_SLOTS)
            .map(|i| {
                let mut desc = ShapeDesc::new(format!("{name} {i}"), sprite_mesh(&[]), shader, FxBlend::Add);
                desc.vertex = Some(shader.to_string());
                let id = fx.shapes.add(desc);
                fx.shapes.get_mut(id).params[0].x = mode;
                id
            })
            .collect();
        SpriteSlots { shapes, busy: Mutex::new(vec![false; SPRITE_SLOTS]) }
    }

    pub fn acquire(&self) -> Option<usize> {
        let mut busy = self.busy.lock().unwrap();
        let i = busy.iter().position(|b| !b)?;
        busy[i] = true;
        Some(i)
    }

    pub fn release(&self, fx: &mut Fx, slot: Option<usize>) {
        if let Some(i) = slot {
            self.busy.lock().unwrap()[i] = false;
            fx.shapes.get_mut(self.shapes[i]).visible = false;
        }
    }

    pub fn draw(&self, fx: &mut Fx, slot: Option<usize>, sprites: &[Sprite]) {
        let Some(i) = slot else { return };
        let shape = fx.shapes.get_mut(self.shapes[i]);
        shape.visible = !sprites.is_empty();
        if shape.visible {
            shape.set_mesh(sprite_mesh(sprites));
        }
    }
}

// --- helpers --------------------------------------------------------------------------------------

fn lerp(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::rgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

fn v3(c: LinearRgba) -> Vec3 {
    Vec3::new(c.red, c.green, c.blue)
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

/// Distance from p to a capsule a-b of radius r.
fn capsule_dist(p: Vec3, a: Vec3, b: Vec3, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = (pa.dot(ba) / ba.dot(ba).max(1e-6)).clamp(0.0, 1.0);
    (pa - ba * h).length() - r
}

/// What a target stands as: a capsule from its base to its crown.
pub fn target_capsule(t: &TargetInfo) -> (Vec3, Vec3, f32) {
    let r = 0.35;
    let a = t.pos + Vec3::Y * r;
    let b = Vec3::new(t.pos.x, (t.top - r).max(a.y), t.pos.z);
    (a, b, r)
}

/// Distance to anything solid: the floor and the targets.
pub fn scene_dist(p: Vec3, targets: &[TargetInfo]) -> f32 {
    let mut d = p.y;
    for t in targets {
        let (a, b, r) = target_capsule(t);
        d = d.min(capsule_dist(p, a, b, r));
    }
    d
}

/// The middle of a target (or the cast's aim point).
fn aim_base(c: &CastCtx, fx: &Fx) -> Vec3 {
    match c.target.and_then(|i| fx.targets.get(i)) {
        Some(t) => Vec3::new(t.pos.x, t.pos.y + (t.top - t.pos.y) * 0.55, t.pos.z),
        None => c.to,
    }
}

/// The settings, read from the file (with the cast's preset).
struct P {
    missiles: usize,
    speed: f32,
    homing: f32,
    spread: f32,
    weave: f32,
    sparkles: f32,
    intensity: f32,
    shield: f32,
    duration: f32,
    hex: f32,
    distortion: f32,
    pulse: f32,
    caster: bool,
    color: LinearRgba,
    core: LinearRgba,
    glow: LinearRgba,
}

impl P {
    fn read(s: &toml::Table) -> P {
        P {
            missiles: number(s, "missiles", 8.0).round().clamp(1.0, MAX_MISSILES as f32) as usize,
            speed: number(s, "speed", 24.0),
            homing: number(s, "homing", 4.0),
            spread: number(s, "spread", 1.0),
            weave: number(s, "weave", 0.6),
            sparkles: number(s, "sparkles", 1.0),
            intensity: number(s, "intensity", 1.0),
            shield: number(s, "shield", 1.45),
            duration: number(s, "duration", 6.0),
            hex: number(s, "hex", 1.0),
            distortion: number(s, "distortion", 1.0),
            pulse: number(s, "pulse", 0.6),
            caster: s.get("anchor").and_then(|v| v.as_str()) == Some("caster"),
            color: colour(s, "color", "#ff4fd8"),
            core: colour(s, "core", "#ffe3fb"),
            glow: colour(s, "glow", "#b347ff"),
        }
    }
}

// --- the kit --------------------------------------------------------------------------------------

/// The spell's emitters (each cast works on its own copy, keeping its rates' fractions).
#[derive(Clone)]
struct Emitters {
    spark: Emitter,
    sparkle: Emitter,
    mote: Emitter,
    rise: Emitter,
    shell_mote: Emitter,
    shell_spark: Emitter,
    ring_spark: Emitter,
    wave_spark: Emitter,
    deflect: Emitter,
}

#[derive(Clone, Copy, Default)]
struct Hit {
    dir: Vec3,
    age: f32,
    s: f32,
    col: LinearRgba,
}

#[derive(Default)]
struct Shield {
    active: bool,
    formed: bool,
    owner: u32,
    center: Vec3,
    big_r: f32,
    r: f32,
    t: f32,
    end: f32,
    flash: f32,
    phase: f32,
    burst: bool,
    resplat: f32,
    light: Option<usize>,
    hit_light: Option<usize>,
    hit_k: f32,
    sigil: Option<SigilId>,
    head: usize,
    wob: f32,
    wob_v: f32,
    hits: [Hit; MAX_HITS],
}

/// Arcane, set up once its file is in.
pub struct Arcane {
    em: Emitters,
    kinds: [Option<u16>; 3],
    shapes: [ShapeId; MAX_SHIELDS],
    sprites: SpriteSlots,
    shields: Mutex<Vec<Shield>>,
    tokens: AtomicU32,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Arcane {
    let pool: &ParticlePool = fx.pool;
    let kind = |name: &str| pool.kind(&format!("arcane.{name}")).unwrap_or(0);
    let em = Emitters {
        spark: Emitter::new(kind("spark"), Shape::Sphere, 0.05, 3.5, 3.0),
        sparkle: Emitter::new(kind("sparkle"), Shape::Sphere, 0.05, 1.4, 0.0),
        mote: Emitter::new(kind("mote"), Shape::Shell, 1.2, 0.1, -2.4),
        rise: Emitter::new(kind("mote"), Shape::Ring, 1.0, 0.15, 0.0),
        shell_mote: Emitter::new(kind("mote"), Shape::Shell, 1.45, 0.05, 0.25),
        shell_spark: Emitter::new(kind("spark"), Shape::Shell, 1.45, 0.8, 2.2),
        ring_spark: Emitter::new(kind("spark"), Shape::Ring, 1.0, 1.0, 2.5),
        wave_spark: Emitter::new(kind("spark"), Shape::Sphere, 0.03, 0.6, 0.0),
        deflect: Emitter::new(kind("deflect"), Shape::Sphere, 0.12, 4.5, 0.0),
    };
    let kinds = [pool.kind("arcane.spark"), pool.kind("arcane.sparkle"), pool.kind("arcane.mote")];
    let shapes = std::array::from_fn(|i| {
        let mesh: Mesh = Sphere::new(1.0).mesh().ico(18).unwrap_or_else(|_| Sphere::new(1.0).mesh().uv(64, 32));
        let mut desc = ShapeDesc::new(format!("Aegis {i}"), mesh, SHIELD_SHADER, FxBlend::Refract);
        desc.vertex = Some(SHIELD_SHADER.to_string());
        desc.double_sided = true;
        // the contact line and what stands inside it need the scene's depth
        desc.reads_depth = true;
        fx.shapes.add(desc)
    });
    let sprites = SpriteSlots::new(fx, "Arcane sprites", SPRITE_SHADER, 0.0);
    Arcane { em, kinds, shapes, sprites, shields: Mutex::new((0..MAX_SHIELDS).map(|_| Shield::default()).collect()), tokens: AtomicU32::new(1) }
}

#[derive(Clone, Copy, Default)]
struct Missile {
    pos: Vec3,
    vel: Vec3,
    off: Vec3,
    alive: bool,
    age: f32,
    ph: f32,
    w: f32,
    trail: Option<TrailId>,
}

/// What one cast keeps between frames.
#[derive(Default)]
pub struct Cast {
    token: u32,
    em: Option<Emitters>,
    sprite: Option<usize>,
    ms: [Missile; MAX_MISSILES],
    n: usize,
    launched: usize,
    landed: usize,
    light: Option<usize>,
    sig: Option<SigilId>,
    flash: f32,
    shield: Option<usize>,
    pops: Pops,
    sprites: Vec<Sprite>,
}

fn launch_centre(c: &CastCtx) -> Vec3 {
    c.from + c.dir * 0.45
}

fn shield_near(shields: &[Shield], pos: Vec3) -> Option<usize> {
    let mut best = None;
    let mut bd = 1e9;
    for (i, sh) in shields.iter().enumerate() {
        if !sh.active || !sh.formed {
            continue;
        }
        let dist = pos.distance(sh.center);
        if dist > sh.r + 0.9 {
            continue;
        }
        let k = (dist - sh.r).abs();
        if k < bd {
            bd = k;
            best = Some(i);
        }
    }
    best
}

/// Ripples a shield where `pos` struck it; `tint` is the attacker's colour.
fn ripple(sh: &mut Shield, fx: &mut Fx, pos: Vec3, s: f32, tint: LinearRgba, core: LinearRgba) {
    let mut d = pos - sh.center;
    let l = d.length();
    d = if l < 1e-4 { Vec3::Y } else { d / l };
    let h = &mut sh.hits[sh.head];
    sh.head = (sh.head + 1) % MAX_HITS;
    h.dir = d;
    h.age = 0.0;
    h.s = s;
    h.col = tint;
    sh.flash = (sh.flash + 0.4 * s).min(1.5);
    sh.wob_v += 0.12 * s;
    // caustic light thrown through the struck patch (just inside it): flashes, then fades
    let (center, r) = (sh.center, sh.r);
    if let Some(l) = light(fx, sh.hit_light) {
        l.pos = center + d * (r - 0.25).max(0.1);
        l.color = lerp(tint, core, 0.45);
        sh.hit_k = (sh.hit_k + s).min(2.0);
    }
}

impl Spell for Arcane {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let p = P::read(s);
        match phase {
            CastPhase::Charge => {
                // the kinds take the cast's colours (presets recolour them)
                if let Some(k) = self.kinds[0] {
                    fx.pool.set_colors(k, p.core, p.color);
                }
                if let Some(k) = self.kinds[1] {
                    fx.pool.set_colors(k, p.core, p.glow);
                }
                if let Some(k) = self.kinds[2] {
                    fx.pool.set_colors(k, p.core, p.color);
                }
                d.token = self.tokens.fetch_add(1, Ordering::Relaxed);
                d.em = Some(self.em.clone());
                d.flash = 0.0;
                d.pops.clear();
                d.sprite = self.sprites.acquire();
                if c.form == "Aegis" {
                    self.aegis_charge(c, &p, d, fx);
                    return;
                }
                d.n = p.missiles;
                d.launched = 0;
                d.landed = 0;
                d.ms = [Missile::default(); MAX_MISSILES];
                d.light = fx.lights.acquire();
                let at = launch_centre(c);
                if let Some(l) = light(fx, d.light) {
                    l.range = 9.0;
                    l.intensity = 0.0;
                    l.color = p.color;
                    l.pos = at;
                    l.end = Some(at);
                }
                // the launch circle in front of the focus, facing the target (missiles leave from its rim)
                d.sig = fx.sigils.acquire(SigilStyle::Arcane);
                if let Some(sg) = d.sig.and_then(|id| fx.sigils.get_mut(id)) {
                    sg.pos = at;
                    sg.normal = c.dir;
                    sg.radius = 0.8;
                    sg.color = p.color;
                    sg.intensity = 0.0;
                    sg.reveal = 0.0;
                    sg.rotation = 0.0;
                    sg.seed = (c.seed % 1000) as f32;
                }
            }
            CastPhase::Release => {
                if c.form != "Aegis" {
                    fx.shake += 0.08;
                }
            }
            CastPhase::Impact => {
                if c.form == "Aegis" {
                    self.aegis_form(c, &p, d, fx);
                }
            }
            CastPhase::Done => self.release(fx, d),
            _ => {}
        }
    }

    fn travel(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) -> Option<bool> {
        if c.form == "Aegis" {
            return Some(true);
        }
        let p = P::read(s);
        while d.launched < d.n && c.t >= d.launched as f32 * LAUNCH_GAP {
            let i = d.launched;
            d.launched += 1;
            self.launch(c, d, i, &p, fx);
        }
        for i in 0..d.launched {
            if d.ms[i].alive && (steer(c, &mut d.ms[i], &p, fx, dt) || c.t > 6.0) {
                self.land(c, d, i, &p, fx);
            }
        }
        Some(d.landed >= d.n)
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let p = P::read(s);
        d.sprites.clear();
        if c.form == "Aegis" {
            self.update_aegis(c, &p, d, fx, dt);
        } else {
            self.update_barrage(c, &p, d, fx, dt);
        }
        let mut sprites = std::mem::take(&mut d.sprites);
        d.pops.draw(dt, &mut sprites);
        self.sprites.draw(fx, d.sprite, &sprites);
        d.sprites = sprites;
    }
}

impl Arcane {
    fn release(&self, fx: &mut Fx, d: &mut Cast) {
        for m in &mut d.ms {
            m.alive = false;
            if let Some(t) = m.trail.take() {
                fx.trails.release(t);
            }
        }
        d.n = 0;
        d.launched = 0;
        d.landed = 0;
        if let Some(i) = d.shield.take() {
            let mut shields = self.shields.lock().unwrap();
            let sh = &mut shields[i];
            if sh.owner == d.token {
                for l in [sh.light.take(), sh.hit_light.take()].into_iter().flatten() {
                    fx.lights.release(l);
                }
                if let Some(sg) = sh.sigil.take() {
                    fx.sigils.release(sg);
                }
                sh.active = false;
                sh.formed = false;
                sh.owner = 0;
                fx.shapes.get_mut(self.shapes[i]).visible = false;
            }
        }
        if let Some(l) = d.light.take() {
            fx.lights.release(l);
        }
        if let Some(sg) = d.sig.take() {
            fx.sigils.release(sg);
        }
        self.sprites.release(fx, d.sprite.take());
    }

    // --- barrage ---

    fn launch(&self, c: &CastCtx, d: &mut Cast, i: usize, p: &P, fx: &mut Fx) {
        let mut e1 = c.dir.cross(Vec3::Y);
        if e1.length_squared() < 1e-6 {
            e1 = Vec3::X;
        }
        let e1 = e1.normalize();
        let e2 = e1.cross(c.dir);
        let a = (i as f32 / d.n as f32) * TAU + (c.seed % 628) as f32 * 0.01 + (fx.rand() - 0.5) * 0.5;
        let out = e1 * a.cos() + e2 * a.sin();
        let pos = launch_centre(c) + out * 0.55;
        let r1 = fx.rand();
        let r2 = fx.rand();
        let jitter = Vec3::new(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5) * 1.5;
        let vel = out * (4.0 + 3.0 * r1) * p.spread + c.dir * 4.0 + Vec3::Y * (0.5 + 1.5 * r2) * p.spread + jitter;
        // where on the target this one lands
        let mut off = Vec3::new(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5) * if c.target.is_some() { 0.45 } else { 0.9 };
        if c.target.is_none() {
            off.y = 0.0;
        }
        let ph = fx.rand() * TAU;
        let w = (7.0 + 5.0 * fx.rand()) * if fx.rand() < 0.5 { -1.0 } else { 1.0 };
        let trail = fx.trails.acquire();
        if let Some(tr) = trail.and_then(|t| fx.trails.get_mut(t)) {
            tr.width = 0.016;
            tr.intensity = 2.6 * p.intensity;
            tr.glow = 9.0;
            tr.glow_intensity = 0.12;
            tr.fade_time = 0.13;
            tr.spacing = 0.08;
            // heat shimmer in the wake
            tr.distortion = 0.04 * p.distortion;
            tr.color = lerp(p.color, p.core, 0.35);
        }
        d.ms[i] = Missile { pos, vel, off, alive: true, age: 0.0, ph, w, trail };
        let seed = fx.rand() * TAU;
        d.pops.add(pos, 0.45, p.color, 6.0 * p.intensity, 0.2, seed);
        if let Some(em) = d.em.as_mut() {
            em.spark.pos = pos;
            em.spark.vel = vel * 0.3;
            fx.pool.burst(&em.spark, 14.0 * p.sparkles);
            em.spark.vel = Vec3::ZERO;
        }
        d.flash = d.flash.max(0.5);
    }

    fn land(&self, c: &mut CastCtx, d: &mut Cast, i: usize, p: &P, fx: &mut Fx) {
        let m = &mut d.ms[i];
        m.alive = false;
        d.landed += 1;
        if let Some(t) = m.trail.take() {
            fx.trails.release(t);
        }
        let (pos, vel) = (m.pos, m.vel);
        let shielded = {
            let mut shields = self.shields.lock().unwrap();
            match shield_near(&shields, pos) {
                Some(si) => {
                    ripple(&mut shields[si], fx, pos, 0.9, p.color, p.core);
                    true
                }
                None => false,
            }
        };
        let e1 = vel.normalize_or(c.dir);
        if let Some(em) = d.em.as_mut() {
            em.spark.pos = pos;
            em.spark.vel = e1 * -2.2;
            fx.pool.burst(&em.spark, 30.0 * p.sparkles);
            em.spark.vel = Vec3::ZERO;
            // white-hot spatter off the struck surface, falling and skipping over the floor
            em.deflect.pos = pos;
            em.deflect.vel = e1 * -2.6;
            fx.pool.burst(&em.deflect, 34.0 * p.sparkles);
            em.deflect.vel = Vec3::ZERO;
        }
        let seed = fx.rand() * TAU;
        d.pops.add(pos, 0.7, p.color, 2.2 * p.intensity, 0.28, seed);
        if !shielded {
            fx.impacts.add(ImpactKind::Scorch, pos, 0.32, 0.35, 7.0, Some(LinearRgba::rgb(1.0, 0.4, 0.1)));
        }
        fx.shocks.spawn(Shock { pos, radius0: 0.05, radius1: 1.1, duration: 0.28, thickness: 0.22, distortion: 0.03 * p.distortion, color: p.color, intensity: 1.5 * p.intensity, ground: false });
        if pos.y < 2.2 {
            fx.ground.splat(Splat {
                x: pos.x,
                z: pos.z,
                radius: 0.55,
                glow: 0.12,
                corruption: 0.12,
                heat: 0.35,
                char: 0.3,
                pattern: Pattern::Noise,
                seed: ((c.seed as usize + d.landed * 17) % 100) as f32,
                ..default()
            });
        }
        if d.landed == 1 || d.landed == d.n {
            fx.impacts.add(ImpactKind::Holy, pos, 0.8, 0.6, 1.5, Some(p.color));
        }
        if !shielded && let Some(t) = c.target.and_then(|t| fx.targets.get(t)).map(|t| t.entity) {
            fx.mark(t, |s| s.shock = s.shock.max(0.15));
        }
        fx.shake += 0.05;
        c.pos = pos;
        // the swarm light snaps to the impact and flashes, then slides back along the swarm
        if let Some(l) = light(fx, d.light) {
            l.pos = pos;
            l.end = Some(pos);
            d.flash = 1.0;
        }
    }

    fn update_barrage(&self, c: &mut CastCtx, p: &P, d: &mut Cast, fx: &mut Fx, dt: f32) {
        let k = if c.phase == CastPhase::Charge { c.t / c.durations.charge } else { 1.0 };
        let fade = if c.phase == CastPhase::Linger { (1.0 - c.t / c.durations.linger).max(0.0) } else { 1.0 };
        d.flash = (d.flash - dt * 6.0).max(0.0);
        let at = launch_centre(c);
        if let Some(sg) = d.sig.and_then(|id| fx.sigils.get_mut(id)) {
            // closes 0.35 s after the last launch
            let close = match c.phase {
                CastPhase::Charge => 1.0,
                CastPhase::Travel => (1.0 - (c.t - d.n as f32 * LAUNCH_GAP) / 0.35).clamp(0.0, 1.0),
                _ => 0.0,
            };
            sg.pos = at;
            sg.reveal = (k * 1.25).min(1.0);
            sg.intensity = (2.6 + 2.0 * k + 4.0 * d.flash) * p.intensity * close;
            sg.rotation = c.age * 0.9;
        }
        let Some(em) = d.em.as_mut() else { return };
        if c.phase == CastPhase::Charge {
            em.mote.pos = at;
            fx.pool.rate(&mut em.mote, 500.0 * k * p.sparkles, dt);
            if let Some(l) = light(fx, d.light) {
                l.pos = at;
                l.end = Some(at);
                l.intensity = 6.0 * k * p.intensity;
            }
            return;
        }
        let (mut n, mut first, mut last) = (0, None, None);
        if c.phase == CastPhase::Travel {
            for i in 0..d.launched {
                let m = d.ms[i];
                if !m.alive {
                    continue;
                }
                if let Some(t) = m.trail {
                    fx.trails.push(t, m.pos);
                }
                // sparks shed sideways off the knot
                em.sparkle.pos = m.pos;
                em.sparkle.vel = m.vel * -0.15;
                fx.pool.rate(&mut em.sparkle, 90.0 * p.sparkles, dt);
                if first.is_none() {
                    first = Some(m.pos);
                }
                last = Some(m.pos);
                n += 1;
                // the knot itself
                let i5 = 5.0 * p.intensity;
                d.sprites.push([
                    m.pos.extend(0.42 * (1.0 + 0.15 * (m.age * 40.0 + m.ph).sin())),
                    (v3(p.color) * i5).extend(m.ph / TAU * 0.999),
                    m.vel.extend(m.ph),
                ]);
            }
        }
        let flash = d.flash;
        if let Some(l) = light(fx, d.light) {
            // the swarm is a line light from the first live missile to the last
            if let (true, Some(a), Some(b)) = (n > 0 && flash < 0.3, first, last) {
                let kk = (dt * 12.0).min(1.0);
                l.pos = l.pos.lerp(a, kk);
                l.end = Some(l.end.unwrap_or(l.pos).lerp(b, kk));
            }
            l.intensity = (if n > 0 { 8.0 + 2.4 * n as f32 } else { 2.0 * fade }) * p.intensity + 20.0 * flash * p.intensity;
        }
    }

    // --- aegis ---

    fn aegis_charge(&self, c: &mut CastCtx, p: &P, d: &mut Cast, fx: &mut Fx) {
        c.durations.charge = 0.4;
        c.durations.impact = 0.35;
        c.durations.linger = p.duration + 2.0;
        let mut shields = self.shields.lock().unwrap();
        let Some(si) = shields.iter().position(|s| !s.active) else {
            // all shields up: this cast fizzles
            c.durations.linger = 0.0;
            return;
        };
        d.shield = Some(si);
        let big_r = if p.caster { p.shield.max(1.4) } else { p.shield };
        let base = if p.caster {
            Vec3::new(c.from.x, 0.0, c.from.z)
        } else if let Some(t) = c.target.and_then(|t| fx.targets.get(t)) {
            Vec3::new(t.pos.x, 0.0, t.pos.z)
        } else {
            Vec3::new(c.to.x, 0.0, c.to.z)
        };
        let center = base + Vec3::Y * 0.55 * big_r;
        // renew: a live shield in the same spot dissolves while this one forms
        for (j, s) in shields.iter_mut().enumerate() {
            if j != si && s.active && s.formed && s.center.distance_squared(center) < 0.25 {
                s.end = s.end.min(s.t + 0.6);
            }
        }
        let phase = fx.rand();
        let sh = &mut shields[si];
        *sh = Shield { active: true, owner: d.token, center, big_r, r: big_r, end: FORM_TIME + p.duration, phase, ..Shield::default() };
        c.pos = center;
        sh.sigil = fx.sigils.acquire(SigilStyle::Arcane);
        if let Some(sg) = sh.sigil.and_then(|id| fx.sigils.get_mut(id)) {
            sg.pos = Vec3::new(center.x, 0.02, center.z);
            sg.normal = Vec3::Y;
            sg.radius = 0.835 * big_r * 1.15;
            sg.color = p.color;
            sg.intensity = 0.0;
            sg.reveal = 0.0;
            sg.rotation = 0.0;
            sg.seed = (c.seed % 1000) as f32;
        }
        sh.light = fx.lights.acquire();
        if let Some(l) = sh.light.and_then(|i| fx.lights.get_mut(i)) {
            l.range = 3.2 * big_r;
            l.intensity = 0.0;
            l.color = p.color;
            l.pos = center + Vec3::Y * 0.35 * big_r;
            l.end = None;
        }
    }

    fn aegis_form(&self, c: &mut CastCtx, p: &P, d: &mut Cast, fx: &mut Fx) {
        let Some(si) = d.shield else { return };
        let mut shields = self.shields.lock().unwrap();
        let sh = &mut shields[si];
        if sh.owner != d.token {
            return;
        }
        c.pos = sh.center;
        sh.formed = true;
        sh.t = 0.0;
        sh.flash = 1.2;
        // it snaps up taut and rings
        sh.wob = -0.05;
        sh.wob_v = 0.4;
        sh.hit_light = fx.lights.acquire();
        if let Some(l) = sh.hit_light.and_then(|i| fx.lights.get_mut(i)) {
            l.range = 2.6 * sh.big_r;
            l.shadows = true;
            l.intensity = 0.0;
            l.color = lerp(p.color, p.core, 0.5);
            l.pos = sh.center;
            l.end = None;
        }
        let rf = 0.835 * sh.big_r;
        let center = sh.center;
        drop(shields);
        fx.shocks.spawn(Shock { pos: Vec3::new(center.x, 0.05, center.z), radius0: rf * 0.5, radius1: rf * 3.0, duration: 0.45, thickness: 0.5, distortion: 0.04 * p.distortion, color: p.color, intensity: 2.0 * p.intensity, ground: true });
        if let Some(em) = d.em.as_mut() {
            em.ring_spark.pos = Vec3::new(center.x, 0.08, center.z);
            em.ring_spark.radius = rf;
            em.ring_spark.vel = Vec3::new(0.0, 2.5, 0.0);
            fx.pool.burst(&em.ring_spark, 160.0 * p.sparkles);
        }
        fx.ground.splat(Splat { x: center.x, z: center.z, radius: rf, glow: 0.7, corruption: 0.3, pattern: Pattern::Ring, seed: (c.seed % 100) as f32, ..default() });
        fx.shake += 0.15;
        let a = 0.08 * p.intensity;
        fx.flash.add(if fx.reduced { a.min(0.15) } else { a });
    }

    fn update_aegis(&self, c: &mut CastCtx, p: &P, d: &mut Cast, fx: &mut Fx, dt: f32) {
        let Some(si) = d.shield else { return };
        let mut shields = self.shields.lock().unwrap();
        if shields[si].owner != d.token {
            return;
        }
        let Some(em) = d.em.as_mut() else { return };
        let rf = 0.835 * shields[si].big_r;
        if c.phase == CastPhase::Charge {
            let sh = &mut shields[si];
            let k = c.t / c.durations.charge;
            if let Some(sg) = sh.sigil.and_then(|id| fx.sigils.get_mut(id)) {
                sg.reveal = k;
                sg.intensity = 4.0 * p.intensity;
                sg.rotation = c.age * 0.6;
            }
            em.rise.pos = Vec3::new(sh.center.x, 0.05, sh.center.z);
            em.rise.radius = rf;
            em.rise.vel = Vec3::new(0.0, 1.6 + 2.0 * k, 0.0);
            fx.pool.rate(&mut em.rise, 500.0 * k * p.sparkles, dt);
            if let Some(l) = light(fx, sh.light) {
                l.intensity = 6.0 * k * p.intensity;
            }
            return;
        }
        // other formed shields near enough to their own owner are updated by their casts
        let sh = &mut shields[si];
        if !sh.formed {
            return;
        }
        sh.t += dt;
        sh.flash = (sh.flash - dt * 2.5).max(0.0);
        let t = sh.t;
        // membrane l = 2 mode: a damped spring (2.4 Hz), kicked by forming and by every hit
        let om = TAU * 2.4;
        sh.wob_v += (-om * om * sh.wob - 2.0 * 0.16 * om * sh.wob_v) * dt;
        sh.wob = (sh.wob + sh.wob_v * dt).clamp(-0.08, 0.08);
        let dis = (1.0 - (sh.end - t) / DISSOLVE_TIME).clamp(0.0, 1.0);
        if dis > 0.0 && !sh.burst {
            sh.burst = true;
            em.shell_mote.pos = sh.center;
            em.shell_mote.radius = sh.r;
            em.shell_mote.radial = 1.2;
            fx.pool.burst(&em.shell_mote, 400.0 * p.sparkles);
            em.shell_mote.radial = 0.25;
        }
        if t >= sh.end {
            c.durations.linger = 0.0;
            sh.formed = false;
            fx.shapes.get_mut(self.shapes[si]).visible = false;
            return;
        }
        // forming: the rising front sheds sparks round its ring
        let rise_k = (t / FORM_TIME).min(1.0);
        let u_f = (1.25 * (1.0 - (1.0 - rise_k).powi(2))).min(1.0);
        if u_f < 1.0 {
            let pol = (1.0 - u_f) * (-sh.center.y / sh.r).clamp(-1.0, 1.0).acos();
            let y_f = sh.center.y + sh.r * pol.cos();
            em.ring_spark.pos = Vec3::new(sh.center.x, y_f, sh.center.z);
            em.ring_spark.radius = sh.r * pol.sin();
            em.ring_spark.vel = Vec3::new(0.0, 1.2, 0.0);
            fx.pool.rate(&mut em.ring_spark, 420.0 * p.sparkles, dt);
        }
        // dissolving: sparks spit from the burning holes
        if dis > 0.0 {
            em.shell_spark.pos = sh.center;
            em.shell_spark.radius = sh.r;
            fx.pool.rate(&mut em.shell_spark, 500.0 * p.sparkles * (1.0 - dis), dt);
        }
        // the newest ripple sheds sparks along its travelling ring
        let speed = 2.4;
        let newest = sh.hits.iter().filter(|h| h.s > 0.0 && h.age < 0.9).min_by(|a, b| a.age.total_cmp(&b.age)).copied();
        if let (Some(hb), true) = (newest, dis == 0.0) {
            let th = hb.age * speed;
            if th < 2.8 {
                let up = if hb.dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
                let e1 = hb.dir.cross(up).normalize();
                let e2 = hb.dir.cross(e1);
                let az = fx.rand() * TAU;
                let cdir = e1 * az.cos() + e2 * az.sin();
                let dd = hb.dir * th.cos() + cdir * th.sin();
                let at = sh.center + dd * sh.r;
                if at.y > 0.05 {
                    let along = hb.dir * -th.sin() + cdir * th.cos();
                    em.wave_spark.pos = at;
                    em.wave_spark.vel = along * 3.5 + dd * 1.5;
                    fx.pool.burst(&em.wave_spark, 4.0 * hb.s * p.sparkles * (-2.0 * hb.age).exp());
                }
            }
        }
        // alive: idle ripples, motes on the shell, the floor ring kept glowing
        if dis == 0.0 && fx.rand() < p.pulse * dt {
            let dir = Vec3::new(fx.rand() - 0.5, 0.1 + 0.8 * fx.rand(), fx.rand() - 0.5).normalize();
            let at = dir * sh.r + sh.center;
            ripple(sh, fx, at, 0.45, p.color, p.core);
        }
        em.shell_mote.pos = sh.center;
        em.shell_mote.radius = sh.r * 1.01;
        fx.pool.rate(&mut em.shell_mote, 40.0 * p.sparkles * (1.0 - dis), dt);
        sh.resplat -= dt;
        if sh.resplat <= 0.0 && dis == 0.0 {
            sh.resplat = 1.5;
            fx.ground.splat(Splat { x: sh.center.x, z: sh.center.z, radius: rf, glow: 0.25, pattern: Pattern::Ring, seed: ((c.seed + t as u32) % 100) as f32, ..default() });
        }
        // the floor circle hands over to the shell's own floor-contact line
        if let Some(sg) = sh.sigil.and_then(|id| fx.sigils.get_mut(id)) {
            sg.intensity = 4.0 * p.intensity * (1.0 - t / 0.8).max(0.0);
            sg.rotation = c.age * 0.6;
        }
        let (flash, hit_k) = (sh.flash, sh.hit_k);
        if let Some(l) = light(fx, sh.light) {
            l.intensity = ((9.0 + 22.0 * flash) * rise_k * (1.0 - dis) + 20.0 * dis * (1.0 - dis)) * p.intensity;
        }
        sh.hit_k *= (-dt / 0.14).exp();
        if let Some(l) = light(fx, sh.hit_light) {
            l.intensity = 28.0 * hit_k * p.intensity;
        }
        // the shell's shader numbers
        let rise = 1.25 * (1.0 - (1.0 - rise_k).powi(2));
        let breathe = 0.93 + 0.07 * (t * 5.1 + sh.phase * 9.0).sin() * (t * 2.3).sin();
        let inside = fx.camera.distance_squared(sh.center) < sh.r * sh.r;
        let mut params = [Vec4::ZERO; 16];
        params[0] = sh.center.extend(sh.r);
        params[1] = Vec4::new(rise, dis, p.intensity * (1.0 + 0.35 * sh.flash) * breathe * (1.0 + 0.5 * dis), sh.phase * 7.3);
        params[2] = Vec4::new(p.hex, p.distortion, speed, 2.0);
        params[3] = v3(p.color).extend(sh.wob);
        params[4] = v3(p.core).extend(if inside { 1.0 } else { 0.0 });
        let mut nh = 0;
        for h in &mut sh.hits {
            if h.s > 0.0 {
                h.age += dt;
                if h.age > 3.0 {
                    h.s = 0.0;
                }
            }
            if h.s <= 0.0 {
                continue;
            }
            params[6 + nh] = (h.dir * h.s).extend(h.age);
            let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round();
            params[14 + nh / 4][nh % 4] = byte(h.col.red) + 256.0 * byte(h.col.green) + 65536.0 * byte(h.col.blue);
            nh += 1;
        }
        params[5] = v3(p.glow).extend(nh as f32);
        let shape = fx.shapes.get_mut(self.shapes[si]);
        shape.visible = true;
        shape.params = params;
    }
}

/// Steers a missile one step; true when it reaches its target or strikes something.
fn steer(c: &CastCtx, m: &mut Missile, p: &P, fx: &Fx, dt: f32) -> bool {
    let tgt = aim_base(c, fx) + m.off;
    let r = tgt - m.pos;
    let dist = r.length();
    let speed = m.vel.length();
    if dist < 0.22 + speed * dt * 0.6 {
        return true;
    }
    let rh = r / dist;
    // PN: Omega = (v x r^) / |r| (line-of-sight rate), a = N V (Omega x r^)
    let om = m.vel.cross(rh) / dist;
    let mut acc = om.cross(rh) * p.homing * speed.max(4.0);
    // pursuit: weak at first (PN does the curving), grows so nothing orbits forever
    acc += (rh * p.speed - m.vel) * (1.5 + 4.0 * (m.age - 0.5).max(0.0));
    // corkscrew weave, fading out on the final approach
    let vh = m.vel / speed.max(1e-3);
    let mut e1 = vh.cross(Vec3::Y);
    if e1.length_squared() < 1e-6 {
        e1 = Vec3::X;
    }
    let e1 = e1.normalize();
    let e2 = e1.cross(vh);
    let ph = m.ph + m.age * m.w;
    let wa = p.weave * 28.0 * (dist / 4.0).min(1.0);
    acc += e1 * ph.cos() * wa + e2 * ph.sin() * wa;
    // lateral g limit, then thrust towards cruise speed
    let along = acc.dot(vh);
    acc -= vh * along;
    let lat = acc.length();
    let amax = 220.0;
    if lat > amax {
        acc *= amax / lat;
    }
    let aim_k = vh.dot(rh);
    acc += vh * if aim_k > 0.0 { (p.speed - speed) * 5.0 * aim_k } else { -speed * 1.5 * -aim_k };
    m.vel += acc * dt;
    m.pos += m.vel * dt;
    m.age += dt;
    m.age > 0.05 && scene_dist(m.pos, fx.targets) < 0.06
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pops_play_out_and_the_oldest_is_replaced() {
        let mut pops = Pops::default();
        for i in 0..(MAX_POPS + 3) {
            pops.add(Vec3::splat(i as f32), 1.0, LinearRgba::WHITE, 1.0, 0.5, 0.0);
        }
        let mut out = Vec::new();
        pops.draw(0.1, &mut out);
        assert_eq!(out.len(), MAX_POPS);
        assert!(out.iter().any(|s| s[0].x == (MAX_POPS + 2) as f32));
        out.clear();
        pops.draw(0.5, &mut out);
        assert!(out.is_empty(), "all played out");
    }

    #[test]
    fn a_sprite_mesh_has_a_quad_per_sprite() {
        let mesh = sprite_mesh(&[[Vec4::ONE; 3], [Vec4::ZERO; 3]]);
        assert_eq!(mesh.count_vertices(), 8);
        assert_eq!(mesh.indices().map(|i| i.len()), Some(12));
    }
}
