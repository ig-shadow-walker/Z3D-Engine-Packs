//! Phoenix: a firebird.
//!
//! Embers spiral into the focus where a firebird forms with its wings wrapped round it. It snaps
//! its wings open and launches up and out on an arcing Bézier, beating hard; it glides wide-winged
//! over the apex and stoops into the target with its wings raised in a V. The bird is 41 analytic
//! ribbons per layer posed from five vec4s per bird (a glow layer with soot, and thin bright
//! cores), with flames shed off the trailing edges, wingtip wisps, a hot path trail and burning
//! feathers that peel off and flutter down. Impact: the bird bursts into a storm of burning
//! feathers, a flame blast, sparks, a pressure shell that shoves loose particles, shock rings, and
//! its spread-wing silhouette scorched into the floor. Aftermath: smoke, light dying with the
//! flames, and a spiral of embers rising from the ashes.
//!
//! Ported from Ultra Elements' phoenix.js (MIT, see the pack's LICENSE-ultra-elements). Its
//! settings, presets, timings and particle kinds are in `phoenix.spell.toml`.

use std::f32::consts::TAU;
use std::sync::OnceLock;

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::trails::{RibbonSetId, RibbonsDesc, TrailId};
use z3d_engine::vfx::{EffectLight, Emitter, Force, Shape, ShapeId};

use super::fire::{flash, mul, retint, smooth};
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

/// Flight feathers per wing.
const NF: usize = 9;
/// Coverts per wing (short, broad, hot: they fill the inner wing).
const NCV: usize = 6;
/// Tail streamers.
const NT: usize = 5;
/// Crest plumes.
const NCR: usize = 3;
/// Birds alive at once (each takes five of a ribbon set's shape numbers).
const SLOTS: usize = 3;
/// Burning-feather ribbons per layer.
const NFB: usize = 128;
const SX: f32 = 0.12;
const HOT_KINDS: [(&str, f32, f32); 4] = [("flame", 1.25, 0.38), ("ember", 1.1, 0.5), ("spark", 1.45, 0.6), ("wisp", 1.35, 0.55)];

const BIRD_PATH: &str = "embedded://z3d_pack_elements/spells/phoenix_bird.wesl";
const BIRD_FIRE: &str = "embedded://z3d_pack_elements/spells/phoenix_bird_fire.wesl";
const BIRD_SOOT: &str = "embedded://z3d_pack_elements/spells/phoenix_bird_soot.wesl";
const FEATHER_PATH: &str = "embedded://z3d_pack_elements/spells/phoenix_feather.wesl";
const FEATHER_FIRE: &str = "embedded://z3d_pack_elements/spells/phoenix_feather_fire.wesl";
const FEATHER_SOOT: &str = "embedded://z3d_pack_elements/spells/phoenix_feather_soot.wesl";

pub fn plugin(app: &mut App) {
    bevy::shader::load_shader_library!(app, "phoenix_common.wesl");
    embedded_asset!(app, "phoenix_bird.wesl");
    embedded_asset!(app, "phoenix_bird_fire.wesl");
    embedded_asset!(app, "phoenix_bird_soot.wesl");
    embedded_asset!(app, "phoenix_feather.wesl");
    embedded_asset!(app, "phoenix_feather_fire.wesl");
    embedded_asset!(app, "phoenix_feather_soot.wesl");
}

/// One ribbon of a bird: mode (0 body, 1 wing edge, 2 feather, 3 tail, 4 crest), side, its four
/// shape numbers (span | lateral, length, width, splay | phase), seed and heat.
#[derive(Clone, Copy)]
struct Rib {
    mode: f32,
    side: f32,
    p1: [f32; 4],
    seed: f32,
    heat: f32,
}

/// The flight feathers' (span, length, splay), mirrored by `feather_point`.
fn feat() -> &'static [[f32; 3]; NF] {
    static FEAT: OnceLock<[[f32; 3]; NF]> = OnceLock::new();
    FEAT.get_or_init(|| {
        std::array::from_fn(|k| {
            let s = (k as f32 + 0.5) / NF as f32;
            [s, 0.6 + 0.5 * smooth(0.3, 0.85, s) - 0.12 * smooth(0.9, 1.0, s), 0.06 + 1.05 * s.powf(1.6)]
        })
    })
}

fn ribs() -> &'static [Rib] {
    static RIBS: OnceLock<Vec<Rib>> = OnceLock::new();
    RIBS.get_or_init(|| {
        let f = feat();
        let mut r = vec![Rib { mode: 0.0, side: 1.0, p1: [0.0; 4], seed: 0.1, heat: 1.0 }];
        for side in [1.0f32, -1.0] {
            r.push(Rib { mode: 1.0, side, p1: [0.0, 0.0, 0.14, 0.0], seed: 0.3 + side * 0.1, heat: 1.0 });
            for (k, fk) in f.iter().enumerate() {
                r.push(Rib { mode: 2.0, side, p1: [fk[0], fk[1], 0.28 - 0.06 * fk[0], fk[2]], seed: 0.7 + k as f32 * 0.53 + side * 0.21, heat: 1.0 - 0.1 * fk[0] });
            }
            for k in 0..NCV {
                let s = (k as f32 + 0.3) / NCV as f32 * 0.8;
                r.push(Rib { mode: 2.0, side, p1: [s, 0.34 + 0.08 * s, 0.32, 0.12 + 0.5 * s], seed: 4.1 + k as f32 * 0.61 + side * 0.33, heat: 1.05 });
            }
        }
        for i in 0..NT {
            let o = (i as f32 - (NT as f32 - 1.0) / 2.0) / ((NT as f32 - 1.0) / 2.0);
            r.push(Rib { mode: 3.0, side: 1.0, p1: [o * 0.17, 2.6 - 0.9 * o.abs().powf(1.2), 0.14 - 0.035 * o.abs(), i as f32 * 1.3], seed: 1.1 + i as f32 * 0.7, heat: 1.0 });
        }
        for i in 0..NCR {
            let d = i as f32 - 1.0;
            r.push(Rib { mode: 4.0, side: 1.0, p1: [d * 0.07, 0.42 + 0.12 * (1.0 - d.abs()), 0.09, i as f32 * 2.1], seed: 2.3 + i as f32 * 0.4, heat: 1.0 });
        }
        r
    })
}

// --- mirrors of the shaders' wing (phoenix_common.wesl): emitters placed on the wing ---

fn arm_flat(s: f32, k: f32) -> Vec3 {
    Vec3::new(SX + 1.4 * s * (0.3 + 0.7 * k), 0.02 * s, 0.1 + 0.2 * (std::f32::consts::PI * (s * 1.15).min(1.0)).sin() - 0.45 * s * s * s)
}

fn fold_w(p: Vec3, beta: f32) -> Vec3 {
    let (dx, dz, c, s) = (p.x - SX, p.z - 0.1, beta.cos(), beta.sin());
    Vec3::new(SX + dx * c + dz * s, p.y, 0.1 - dx * s + dz * c)
}

fn flap_w(p: Vec3, lag: f32, ph: f32, amp: f32, dih: f32) -> Vec3 {
    let dx = p.x - SX;
    let se = (dx / 1.7).clamp(0.0, 1.0);
    let x = ph - 1.1 * se - 1.6 * lag;
    let th = dih * (0.6 + 0.4 * se) + amp * (x.sin() + 0.22 * (2.0 * x).sin()) * (0.45 + 0.75 * se);
    let (c, s) = (th.cos(), th.sin());
    Vec3::new(SX + dx * c - p.y * s, dx * s + p.y * c, p.z)
}

struct Look {
    size: f32,
    speed: f32,
    arc: f32,
    swing: f32,
    flap: f32,
    temperature: f32,
    intensity: f32,
    flames: f32,
    feathers: f32,
    embers: f32,
    tail: f32,
    smoke: f32,
    haze: f32,
    scorch: f32,
    tint: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        Look {
            size: number(s, "size", 1.0),
            speed: number(s, "speed", 9.0),
            arc: number(s, "arc", 1.0),
            swing: number(s, "swing", 1.0),
            flap: number(s, "flap", 1.0),
            temperature: number(s, "temperature", 1900.0),
            intensity: number(s, "intensity", 1.0),
            flames: number(s, "flames", 1.0),
            feathers: number(s, "feathers", 1.0),
            embers: number(s, "embers", 1.0),
            tail: number(s, "tail", 1.0),
            smoke: number(s, "smoke", 1.0),
            haze: number(s, "haze", 1.0),
            scorch: number(s, "scorch", 1.0),
            tint: colour(s, "tint", "#ffffff"),
        }
    }

    fn light(&self, t: f32) -> LinearRgba {
        mul(z3d_engine::vfx::bake::blackbody(t), self.tint)
    }
}

/// The spell's emitters and ribbon sets (each cast works on its own copy of the emitters).
#[derive(Clone)]
pub struct Kit {
    gather: Emitter,
    orb: Emitter,
    launch: Emitter,
    edge: Emitter,
    tip: Emitter,
    shed: Emitter,
    ember: Emitter,
    blast: Emitter,
    spark: Emitter,
    smoke: Emitter,
    dust: Emitter,
    rise: Emitter,
    bird_fx: RibbonSetId,
    bird_ln: RibbonSetId,
    feat_fx: RibbonSetId,
    feat_ln: RibbonSetId,
    /// Every shape of both bird sets: the birds' slots are their shared numbers.
    bird_shapes: Vec<ShapeId>,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let kind = |name: &str| fx.pool.kind(&format!("phoenix.{name}")).unwrap_or(0);
    let em = |k: &str, shape: Shape, radius: f32, spread: f32, radial: f32| Emitter::new(kind(k), shape, radius, spread, radial);
    let mut blast = em("flame", Shape::Sphere, 0.5, 2.0, 5.5);
    blast.life_scale = 2.4;
    let nr = ribs().len();
    let mut set = |name: &str, path: &str, max: usize, segments: usize, fire: &str, soot: Option<&str>, width: f32, layer: f32| {
        let mut d = RibbonsDesc::new(name, path).max(max).segments(segments).emission(fire);
        if let Some(s) = soot {
            d = d.media(s);
        }
        let id = fx.trails.add_ribbons(fx.shapes, d);
        let shapes = fx.trails.ribbons(id).shapes().to_vec();
        for s in &shapes {
            let p = &mut fx.shapes.get_mut(*s).params[0];
            p.y = width;
            p.z = layer;
            p.w = 0.04;
        }
        (id, shapes)
    };
    let (bird_fx, mut bird_shapes) = set("Phoenix (glow)", BIRD_PATH, nr * SLOTS, 40, BIRD_FIRE, Some(BIRD_SOOT), 1.6, 1.0);
    let (bird_ln, more) = set("Phoenix (cores)", BIRD_PATH, nr * SLOTS, 40, BIRD_FIRE, None, 0.12, 0.0);
    bird_shapes.extend(more);
    let (feat_fx, _) = set("Phoenix feathers (glow)", FEATHER_PATH, NFB, 12, FEATHER_FIRE, Some(FEATHER_SOOT), 1.25, 1.0);
    let (feat_ln, _) = set("Phoenix feathers (cores)", FEATHER_PATH, NFB, 12, FEATHER_FIRE, None, 0.12, 0.0);
    Kit {
        gather: em("ember", Shape::Sphere, 0.2, 0.6, 0.0),
        orb: em("flame", Shape::Sphere, 0.35, 0.5, 0.0),
        launch: em("flame", Shape::Shell, 0.5, 1.0, 4.0),
        edge: em("flame", Shape::Line, 0.06, 0.5, 0.0),
        tip: em("wisp", Shape::Sphere, 0.08, 0.6, 0.0),
        shed: em("wisp", Shape::Line, 0.12, 1.6, 0.0),
        ember: em("ember", Shape::Sphere, 0.25, 1.0, 0.0),
        blast,
        spark: em("spark", Shape::Sphere, 0.3, 7.0, 4.0),
        smoke: em("smoke", Shape::Sphere, 0.6, 0.6, 0.0),
        dust: em("dust", Shape::Ring, 0.8, 0.6, 5.0),
        rise: em("wisp", Shape::Sphere, 0.06, 0.25, 0.0),
        bird_fx,
        bird_ln,
        feat_fx,
        feat_ln,
        bird_shapes,
    }
}

#[derive(Clone, Copy, Default)]
struct Feather {
    fx: Option<usize>,
    ln: Option<usize>,
    birth: f32,
    life: f32,
}

/// One cast's state: the bird it flies.
pub struct Cast {
    kit: Option<Kit>,
    slot: Option<usize>,
    fx_rib: Vec<Option<usize>>,
    ln_rib: Vec<Option<usize>>,
    feathers: Vec<Feather>,
    light: Option<usize>,
    trail: Option<TrailId>,
    shock: Option<usize>,
    p: [Vec3; 4],
    pos: Vec3,
    f: Vec3,
    u: Vec3,
    vel: Vec3,
    acc: Vec3,
    dive: Vec3,
    s: f32,
    ph: f32,
    amp: f32,
    spread: f32,
    sweep: f32,
    dih: f32,
    bx: f32,
    by: f32,
    scale: f32,
    glow: f32,
    shed: f32,
    fly_t: f32,
    age: f32,
}

impl Default for Cast {
    fn default() -> Self {
        Cast {
            kit: None,
            slot: None,
            fx_rib: Vec::new(),
            ln_rib: Vec::new(),
            feathers: Vec::new(),
            light: None,
            trail: None,
            shock: None,
            p: [Vec3::ZERO; 4],
            pos: Vec3::ZERO,
            f: Vec3::Z,
            u: Vec3::Y,
            vel: Vec3::ZERO,
            acc: Vec3::ZERO,
            dive: Vec3::NEG_Z,
            s: 0.0,
            ph: 0.0,
            amp: 0.0,
            spread: 0.0,
            sweep: 0.0,
            dih: 0.0,
            bx: 0.0,
            by: 0.0,
            scale: 1.0,
            glow: 0.0,
            shed: 0.0,
            fly_t: 0.0,
            age: 0.0,
        }
    }
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

impl Kit {
    /// The bird's pose into its slot, and its ribbons' brightness.
    fn write_bird(&self, fx: &mut Fx, st: &Cast, l: &Look) {
        let Some(b) = st.slot else { return };
        let vals = [st.pos.extend(st.scale), st.f.extend(st.ph), st.u.extend(st.amp), Vec4::new(st.spread, st.sweep, st.dih, 0.0), Vec4::new(st.bx, st.by, 0.0, 0.0)];
        for &id in &self.bird_shapes {
            let params = &mut fx.shapes.get_mut(id).params;
            for (k, v) in vals.iter().enumerate() {
                params[1 + 5 * b + k] = *v;
            }
        }
        let i = st.glow * l.intensity;
        let rib = ribs();
        for (r, slot) in st.fx_rib.iter().enumerate() {
            if let Some(h) = slot.and_then(|h| fx.trails.ribbons(self.bird_fx).get_mut(h)) {
                h.intensity = i * if rib[r].mode == 3.0 { 0.9 } else { 1.0 };
            }
        }
        for slot in &st.ln_rib {
            if let Some(h) = slot.and_then(|h| fx.trails.ribbons(self.bird_ln).get_mut(h)) {
                h.intensity = i * 1.3;
            }
        }
    }

    fn acquire_bird(&self, fx: &mut Fx, st: &mut Cast, l: &Look) {
        let first = self.bird_shapes[0];
        st.slot = (0..SLOTS).find(|&b| fx.shapes.get(first).params[1 + 5 * b].w == 0.0);
        let Some(b) = st.slot else { return };
        // claim it at once (the pose follows)
        for &id in &self.bird_shapes {
            fx.shapes.get_mut(id).params[1 + 5 * b] = Vec4::new(0.0, -100.0, 0.0, 1.0);
        }
        let rib = ribs();
        st.fx_rib = rib.iter().map(|r| self.set_rib(fx, self.bird_fx, r, b, l)).collect();
        st.ln_rib = rib.iter().map(|r| self.set_rib(fx, self.bird_ln, r, b, l)).collect();
    }

    fn set_rib(&self, fx: &mut Fx, set: RibbonSetId, r: &Rib, slot: usize, l: &Look) -> Option<usize> {
        let set = fx.trails.ribbons(set);
        let h = set.acquire()?;
        let rb = set.get_mut(h)?;
        rb.p0 = Vec4::new(r.mode, slot as f32, r.side, 0.0);
        rb.p1 = Vec4::new(r.p1[0], r.p1[1] * if r.mode == 3.0 { l.tail } else { 1.0 }, r.p1[2], r.p1[3]);
        rb.p2 = Vec4::new(r.seed, r.heat, l.temperature, 0.0);
        rb.color = l.tint;
        rb.intensity = 0.0;
        Some(h)
    }

    fn release_bird(&self, fx: &mut Fx, st: &mut Cast) {
        for h in st.fx_rib.drain(..).flatten() {
            fx.trails.ribbons(self.bird_fx).release(h);
        }
        for h in st.ln_rib.drain(..).flatten() {
            fx.trails.ribbons(self.bird_ln).release(h);
        }
        if let Some(b) = st.slot.take() {
            for &id in &self.bird_shapes {
                fx.shapes.get_mut(id).params[1 + 5 * b] = Vec4::new(0.0, -100.0, 0.0, 0.0);
            }
        }
    }

    fn release_feather(&self, fx: &mut Fx, f: &Feather) {
        if let Some(h) = f.fx {
            fx.trails.ribbons(self.feat_fx).release(h);
        }
        if let Some(h) = f.ln {
            fx.trails.ribbons(self.feat_ln).release(h);
        }
    }

    fn release_all(&self, fx: &mut Fx, st: &mut Cast) {
        self.release_bird(fx, st);
        if let Some(i) = st.light.take() {
            fx.lights.release(i);
        }
        if let Some(t) = st.trail.take() {
            fx.trails.release(t);
        }
        if let Some(s) = st.shock.take() {
            fx.pool.remove_force(s);
        }
        for f in std::mem::take(&mut st.feathers) {
            self.release_feather(fx, &f);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_feather(&self, fx: &mut Fx, st: &mut Cast, l: &Look, pos: Vec3, vel: Vec3, life: f32, len: f32, width: f32, heat: f32) {
        let birth = fx.time;
        let (seed, fall, spin, drag) = (fx.rand() * 100.0, 0.5 + 0.7 * fx.rand(), (fx.rand() - 0.5) * 9.0, 2.2 + 1.6 * fx.rand());
        let mut set = |set: RibbonSetId, gain: f32| -> Option<usize> {
            let s = fx.trails.ribbons(set);
            let h = s.acquire()?;
            let r = s.get_mut(h)?;
            r.p0 = pos.extend(birth);
            r.p1 = vel.extend(life);
            r.p2 = Vec4::new(fall, spin, l.temperature, drag);
            r.p3 = Vec4::new(len, width, seed, heat);
            r.color = l.tint;
            r.intensity = l.intensity * gain;
            Some(h)
        };
        let f = Feather { fx: set(self.feat_fx, 1.0), ln: set(self.feat_ln, 1.4), birth, life };
        if f.fx.is_some() || f.ln.is_some() {
            st.feathers.push(f);
        }
    }
}

fn to_world(st: &Cast, q: Vec3) -> Vec3 {
    let r = st.u.cross(st.f);
    st.pos + r * (q.x * st.scale) + st.u * (q.y * st.scale) + st.f * (q.z * st.scale)
}

/// A point on wing feather k (side ±1) at fraction t along it, in the world.
fn feather_point(st: &Cast, side: f32, k: usize, t: f32) -> Vec3 {
    let fk = feat()[k];
    let len = fk[1] * (0.55 + 0.45 * st.spread);
    let an = fk[2] * (0.15 + 0.85 * st.spread) + 0.18 * t;
    let mut q = arm_flat(fk[0], st.spread);
    q.x += an.sin() * len * t;
    q.y += -0.01 - 0.05 * t * len * t;
    q.z += -0.02 - an.cos() * len * t;
    let mut q = flap_w(fold_w(q, (1.0 - st.spread) * 1.3 + st.sweep * 0.6), len * t, st.ph, st.amp, st.dih);
    q.x *= side;
    to_world(st, q)
}

fn tail_point(st: &Cast, l: &Look, t: f32) -> Vec3 {
    let len = 2.6 * l.tail;
    to_world(st, Vec3::new(st.bx * t * t * len, -0.05 * t + st.by * t * t * len, -0.45 - len * t))
}

fn bezier(st: &Cast, s: f32) -> Vec3 {
    let u = 1.0 - s;
    st.p[0] * (u * u * u) + st.p[1] * (3.0 * u * u * s) + st.p[2] * (3.0 * u * s * s) + st.p[3] * (s * s * s)
}

fn bezier_d(st: &Cast, s: f32) -> Vec3 {
    let u = 1.0 - s;
    (st.p[1] - st.p[0]) * (3.0 * u * u) + (st.p[2] - st.p[1]) * (6.0 * u * s) + (st.p[3] - st.p[2]) * (3.0 * s * s)
}

/// Forward follows the velocity; up banks into the turn; the tail lags the turn.
fn orient(st: &mut Cast, dt: f32, rate: f32) {
    let df0 = st.f;
    if st.vel.length_squared() > 1e-6 {
        st.f = st.f.lerp(st.vel.normalize(), 1.0 - (-dt * 14.0).exp()).normalize();
    }
    let mut b = Vec3::Y - st.f * st.f.y;
    if b.length_squared() < 0.04 {
        b = st.u - st.f * st.u.dot(st.f);
    }
    let b = b.normalize();
    let r = b.cross(st.f);
    let roll = ((st.acc.dot(r)).atan2(9.8) * 0.8).clamp(-0.9, 0.9);
    let b = b * roll.cos() + r * roll.sin();
    st.u = st.u.lerp(b, 1.0 - (-dt * rate).exp());
    st.u = (st.u - st.f * st.u.dot(st.f)).normalize();
    if dt > 0.0 {
        let df = (st.f - df0) / dt;
        let r = st.u.cross(st.f);
        let k = 1.0 - (-dt * 5.0).exp();
        st.bx += ((-df.dot(r) * 0.18).clamp(-0.4, 0.4) - st.bx) * k;
        st.by += ((-df.dot(st.u) * 0.18).clamp(-0.4, 0.4) - st.by) * k;
    }
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, st: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        retint(fx.pool, "phoenix", &HOT_KINDS, l.temperature, l.tint);
        match phase {
            CastPhase::Charge => {
                self.release_all(fx, st);
                *st = Cast { kit: Some(self.clone()), ..Cast::default() };
                // the arc: up and out to one side, sweeping past the target and hooking round
                // behind it, so it strikes coming back towards the caster
                let dist = c.from.distance(c.to).max(2.0);
                let mut a = c.to - c.from;
                a.y = 0.0;
                let a = a.try_normalize().unwrap_or(Vec3::NEG_Z);
                st.dive = -a;
                let r = a.cross(Vec3::Y).normalize();
                st.p = [
                    c.from,
                    c.from + Vec3::Y * (3.0 * l.arc) + r * (3.6 * l.swing) + a * (0.85 * dist),
                    c.to + Vec3::Y * (2.8 * l.arc) + r * (1.6 * l.swing) + a * 5.5,
                    c.to,
                ];
                st.pos = c.from;
                self.acquire_bird(fx, st, &l);
                st.light = fx.lights.acquire();
                if let Some(li) = light(fx, st.light) {
                    *li = EffectLight { range: 10.0, intensity: 0.0, shadows: true, color: l.light(l.temperature), ..default() };
                }
            }
            CastPhase::Release => {
                fx.shake += 0.14;
                if let Some(k) = st.kit.as_mut() {
                    k.launch.pos = c.from;
                    k.launch.size_scale = l.size;
                    k.launch.vel = Vec3::new(0.0, 1.5, 0.0);
                    fx.pool.burst(&k.launch, 90.0 * l.flames);
                    k.ember.pos = c.from;
                    k.ember.vel = Vec3::new(0.0, 2.0, 0.0);
                    fx.pool.burst(&k.ember, 120.0 * l.embers);
                }
                st.trail = fx.trails.acquire();
                if let Some(t) = st.trail.and_then(|t| fx.trails.get_mut(t)) {
                    t.width = 0.16 * l.size;
                    t.intensity = 2.2 * l.intensity;
                    t.glow = 3.5;
                    t.glow_intensity = 0.25;
                    t.fade_time = 0.45;
                    t.spacing = 0.15;
                    t.distortion = 0.08 * l.haze;
                    t.color = l.light(l.temperature * 1.2);
                }
            }
            CastPhase::Impact => {
                if let Some(t) = st.trail.take() {
                    fx.trails.release(t);
                }
                st.age = 0.0;
                let mut kit = st.kit.take().unwrap_or_else(|| self.clone());
                explode(fx, c, st, &l, &mut kit);
                st.kit = Some(kit);
            }
            CastPhase::Linger => self.release_bird(fx, st),
            CastPhase::Done => self.release_all(fx, st),
            _ => {}
        }
    }

    /// Its own flight along the arc, faster as it stoops.
    fn travel(&self, s: &toml::Table, _fx: &mut Fx, c: &mut CastCtx, st: &mut Cast, dt: f32) -> Option<bool> {
        let l = Look::read(s);
        let ds = bezier_d(st, st.s).length();
        let v = l.speed * (0.8 + 0.6 * st.s * st.s) * (0.55 + 0.45 * smooth(0.0, 0.35, c.t)) * (1.0 - 0.35 * smooth(0.85, 1.0, st.s));
        st.s = (st.s + v * dt / ds.max(1e-3)).min(1.0);
        let before = st.pos;
        st.pos = bezier(st, st.s);
        let vel = (st.pos - before) / dt.max(1e-4);
        if dt > 0.0 {
            st.acc = st.acc.lerp((vel - st.vel) / dt, 1.0 - (-dt * 6.0).exp());
        }
        st.vel = vel;
        c.pos = st.pos;
        c.vel = st.vel;
        Some(st.s >= 1.0 || c.t > c.durations.sustain)
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, st: &mut Cast, dt: f32) {
        let l = Look::read(s);
        let mut kit = st.kit.take().unwrap_or_else(|| self.clone());
        // burnt-out feathers go back
        let now = fx.time;
        let (spent, live): (Vec<Feather>, Vec<Feather>) = st.feathers.iter().partition(|f| (now - f.birth + 3600.0) % 3600.0 > f.life);
        for f in &spent {
            self.release_feather(fx, f);
        }
        st.feathers = live;
        match c.phase {
            CastPhase::Charge => charge(self, fx, c, st, &l, &mut kit, dt),
            CastPhase::Travel => fly(self, fx, c, st, &l, &mut kit, dt),
            _ => after(self, fx, c, st, &l, &mut kit, dt),
        }
        st.kit = Some(kit);
    }
}

fn charge(k: &Kit, fx: &mut Fx, c: &CastCtx, st: &mut Cast, l: &Look, e: &mut Kit, dt: f32) {
    let t = (c.t / c.durations.charge).clamp(0.0, 1.0);
    let f = c.from;
    // embers spiral into the focus
    let a = c.age * 8.0;
    e.gather.pos = f + Vec3::new(a.sin(), 0.25 * (a * 0.5).sin(), a.cos()) * (1.2 - 0.5 * t);
    e.gather.vel = (f - e.gather.pos) * 2.8 + Vec3::new(a.cos(), 0.0, -a.sin()) * 2.4;
    fx.pool.rate(&mut e.gather, 220.0 * l.embers, dt);
    e.orb.pos = f;
    e.orb.radius = 0.15 + 0.3 * t;
    e.orb.vel = Vec3::new(0.0, 0.5, 0.0);
    e.orb.size_scale = 0.6 * l.size * (0.4 + t);
    fx.pool.rate(&mut e.orb, 160.0 * l.flames * (0.3 + t), dt);
    // the bird forms in the fire, wings wrapped about it, rocking with its first slow beats
    st.pos = f + Vec3::Y * (0.1 * t);
    st.f = bezier_d(st, 0.0).normalize_or(Vec3::Z).lerp(Vec3::Y, 0.55).normalize();
    st.u = (Vec3::Y - st.f * Vec3::Y.dot(st.f)).normalize();
    st.scale = 1.2 * l.size * (0.55 + 0.45 * smooth(0.0, 1.0, t));
    st.spread = 0.1 * t;
    st.sweep = 0.0;
    st.dih = 1.15;
    st.amp = 0.12 * t;
    st.ph += TAU * 1.2 * dt;
    st.glow = 1.1 * smooth(0.05, 1.0, t).powf(1.5);
    k.write_bird(fx, st, l);
    if let Some(li) = light(fx, st.light) {
        li.pos = f;
        li.intensity = 14.0 * t * l.intensity;
    }
}

fn fly(k: &Kit, fx: &mut Fx, c: &CastCtx, st: &mut Cast, l: &Look, e: &mut Kit, dt: f32) {
    let s = st.s;
    st.fly_t += dt;
    // beat hard on the climb, soar past the target, beat round the hook with the wings raised,
    // then strike with them thrown wide and forward (a raptor's flare)
    let climb = 1.0 - smooth(0.24, 0.36, s);
    let hook = smooth(0.56, 0.66, s) * (1.0 - smooth(0.78, 0.86, s));
    let strike = smooth(0.8, 0.9, s);
    let open = smooth(0.0, 0.3, st.fly_t);
    st.spread = (open * 1.12 - 0.08 * smooth(0.25, 0.45, st.fly_t)).min(1.08) + 0.06 * strike;
    st.sweep = 0.35 * hook - 0.8 * strike;
    st.dih = (1.15 * (1.0 - open) + 0.12) + 0.35 * hook + 0.12 * strike;
    st.amp = l.flap * (0.95 * climb + 0.14 * (1.0 - climb) * (1.0 - hook) * (1.0 - strike) + 0.55 * hook) * open * (1.0 - strike);
    st.ph += TAU * dt * (2.4 * climb + (1.0 - climb) + 1.2 * hook) * l.flap.max(0.3);
    st.glow = 1.1;
    st.scale = 1.2 * l.size;
    orient(st, dt, 7.0);
    k.write_bird(fx, st, l);
    // shed flame off the trailing edges, wisps off the tips, embers off the tail
    for side in [-1.0, 1.0] {
        e.shed.pos = feather_point(st, side, 0, 0.95);
        e.shed.end = feather_point(st, side, NF - 1, 0.95);
        e.shed.vel = st.vel * 0.12;
        fx.pool.rate(&mut e.shed, 150.0 * l.flames, dt);
        e.tip.pos = feather_point(st, side, NF - 1, 1.0);
        e.tip.vel = st.vel * 0.35;
        fx.pool.rate(&mut e.tip, 70.0 * l.embers, dt);
    }
    e.ember.pos = tail_point(st, l, 0.85);
    e.ember.radius = 0.35 * l.size;
    e.ember.vel = st.vel * 0.2;
    fx.pool.rate(&mut e.ember, 120.0 * l.embers, dt);
    // the body burns: a dense stream of small flames from the chest back along the tail root
    e.edge.pos = to_world(st, Vec3::new(0.0, 0.02, 0.2));
    e.edge.end = to_world(st, Vec3::new(0.0, 0.0, -0.5));
    e.edge.vel = st.vel * 0.7;
    e.edge.size_scale = 0.9 * l.size;
    fx.pool.rate(&mut e.edge, 420.0 * l.flames, dt);
    // burning feathers peel off and flutter down
    st.shed -= dt * 7.0 * l.feathers;
    if st.shed <= 0.0 {
        st.shed += 1.0;
        let side = if fx.rand() < 0.5 { -1.0 } else { 1.0 };
        let fk = ((fx.rand() * NF as f32) as usize).min(NF - 1);
        let p = feather_point(st, side, fk, 0.6);
        let v = st.vel * 0.2 + Vec3::new(fx.rand() - 0.5, 0.6 + fx.rand(), fx.rand() - 0.5);
        let life = 1.1 + 0.6 * fx.rand();
        k.spawn_feather(fx, st, l, p, v, life, 0.32 * l.size, 0.09 * l.size, 0.85);
    }
    if let Some(t) = st.trail {
        fx.trails.push(t, st.pos);
    }
    if let Some(li) = light(fx, st.light) {
        li.pos = st.pos;
        li.intensity = 18.0 * l.intensity * (0.85 + 0.15 * (c.age * 23.0).sin());
    }
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, heat: f32, char: f32, pattern: Pattern, seed: f32, x2: f32, z2: f32, width: f32) {
    fx.ground.splat(Splat { x, z, radius, heat, char, pattern, seed, x2, z2, width, ..default() });
}

fn explode(fx: &mut Fx, c: &CastCtx, st: &mut Cast, l: &Look, e: &mut Kit) {
    let k = e.clone();
    let pos = c.pos;
    let (x, z) = (pos.x, pos.z);
    e.blast.pos = pos;
    e.blast.radius = 0.6 * l.size;
    e.blast.vel = Vec3::new(0.0, 1.8, 0.0);
    e.blast.size_scale = 1.7 * l.size;
    fx.pool.burst(&e.blast, 150.0 * l.flames * l.size);
    e.spark.pos = pos;
    e.spark.vel = Vec3::new(0.0, 1.5, 0.0);
    fx.pool.burst(&e.spark, 600.0 * l.embers);
    e.ember.pos = pos;
    e.ember.radius = 0.6 * l.size;
    e.ember.vel = Vec3::new(0.0, 2.5, 0.0);
    fx.pool.burst(&e.ember, 350.0 * l.embers);
    e.smoke.pos = pos + Vec3::Y * (0.6 * l.size);
    e.smoke.radius = l.size;
    e.smoke.vel = Vec3::new(0.0, 0.9, 0.0);
    e.smoke.size_scale = l.size;
    fx.pool.burst(&e.smoke, 110.0 * l.smoke);
    e.dust.pos = Vec3::new(x, 0.15, z);
    e.dust.size_scale = l.size;
    fx.pool.burst(&e.dust, 110.0 * l.size);
    // the bird bursts into burning feathers
    let n = (44.0 * l.feathers).round() as usize;
    for _ in 0..n {
        let a = fx.rand() * TAU;
        let y = 0.15 + 0.85 * fx.rand();
        let ring = (1.0 - y * y).max(0.0).sqrt();
        let v = Vec3::new(a.cos() * ring, y, a.sin() * ring) * ((5.0 + 7.0 * fx.rand()) * l.size.sqrt()) + st.dive * 3.0;
        let life = 1.7 + 1.5 * fx.rand();
        let len = (0.38 + 0.25 * fx.rand()) * l.size;
        let width = (0.1 + 0.06 * fx.rand()) * l.size;
        let heat = 0.8 + 0.2 * fx.rand();
        k.spawn_feather(fx, st, l, pos + v * 0.03, v, life, len, width, heat);
    }
    // pressure shell: shoves loose particles outwards
    st.shock = Some(fx.pool.add_force(Force::Shell { pos, radius: 0.3, width: 1.2, strength: 60.0 * l.size }));
    st.age = 0.0;
    fx.shocks.spawn(Shock { pos: Vec3::new(x, 0.05, z), radius0: 0.4, radius1: 7.0 * l.size, duration: 0.55, thickness: 0.8, distortion: 0.04 * l.haze, intensity: 0.0, ground: true, ..default() });
    fx.shocks.spawn(Shock { pos, radius0: 0.4, radius1: 5.0 * l.size, duration: 0.4, thickness: 0.8, distortion: 0.03 * l.haze, intensity: 0.0, ground: false, ..default() });
    // the spread-wing silhouette scorched into the floor, along the dive
    let sc = l.scorch * l.size;
    let fwd = st.dive;
    let (rx, rz) = (fwd.z, -fwd.x);
    splat(fx, x, z, 1.6 * sc, 1.1, 0.9, Pattern::Noise, (c.seed % 97) as f32, f32::NAN, f32::NAN, 0.0);
    for side in [-1.0f32, 1.0] {
        for i in 0..5 {
            let ang = -0.2 + i as f32 * 0.28;
            let len = (3.1 - 0.35 * i as f32) * sc;
            let ax = rx * side * ang.cos() - fwd.x * ang.sin();
            let az = rz * side * ang.cos() - fwd.z * ang.sin();
            let seed = ((c.seed as i64 + i as i64 * 7 + side as i64).rem_euclid(89)) as f32;
            splat(fx, x + ax * 0.4 * sc, z + az * 0.4 * sc, 0.2 * sc, 0.75, 1.0, Pattern::Line, seed, x + ax * len, z + az * len, (0.26 - 0.03 * i as f32) * sc);
        }
    }
    splat(fx, x - fwd.x * 0.3, z - fwd.z * 0.3, 0.2 * sc, 0.6, 0.9, Pattern::Line, (c.seed % 61) as f32, x - fwd.x * 2.6 * sc, z - fwd.z * 2.6 * sc, 0.22 * sc);
    let col = l.light(l.temperature);
    fx.impacts.add(ImpactKind::Scorch, pos, 3.2 * l.size, 1.0, 9.0, Some(col));
    if let Some(li) = light(fx, st.light) {
        li.intensity = 45.0 * l.intensity;
        li.range = 15.0 * l.size;
        li.pos = pos + Vec3::Y * 0.5;
    }
    flash(fx, 0.08 * l.intensity);
    fx.shake += 0.55;
    if !fx.reduced {
        fx.punch.add(3.5, 0.09);
        fx.hitstop.start(0.06);
    }
    let reach = 3.2 * l.size;
    for t in fx.targets {
        let d = Vec2::new(t.pos.x - x, t.pos.z - z).length();
        if d < reach {
            let burn = 1.3 - d / reach;
            let ent = t.entity;
            fx.mark(ent, |s| s.burn = s.burn.max(burn));
        }
    }
}

fn after(k: &Kit, fx: &mut Fx, c: &CastCtx, st: &mut Cast, l: &Look, e: &mut Kit, dt: f32) {
    st.age += dt;
    let a = st.age;
    if c.phase == CastPhase::Impact && st.slot.is_some() {
        // the bird flies apart: its silhouette flares out huge, wings flung wide, and burns away
        let t = (a / c.durations.impact).clamp(0.0, 1.0);
        let g = 1.0 - (1.0 - t) * (1.0 - t);
        st.scale = 1.2 * l.size * (1.0 + 1.5 * g);
        st.spread = 1.12;
        st.sweep = -0.95 * (1.0 - g) - 0.2 * g;
        st.dih = 0.3 + 0.25 * g;
        st.amp = 0.0;
        st.pos += Vec3::Y * (dt * 2.5 * (1.0 - t));
        st.glow = 1.5 * (1.0 - t * t) * (1.0 - t);
        k.write_bird(fx, st, l);
    }
    if let Some(sh) = st.shock {
        if a > 0.6 {
            fx.pool.remove_force(sh);
            st.shock = None;
        } else {
            fx.pool.set_force(sh, Force::Shell { pos: c.pos, radius: 0.3 + 11.0 * l.size * a, width: 1.2, strength: 60.0 * l.size * (1.0 - a / 0.6) });
        }
    }
    let linger = c.phase == CastPhase::Linger;
    if let Some(li) = light(fx, st.light) {
        li.intensity *= (-dt / 0.32).exp();
        if linger {
            li.intensity = li.intensity.max(4.0 * l.intensity * (0.85 + 0.15 * (c.age * 17.0).sin()) * (1.0 - c.t / c.durations.linger).max(0.0));
        }
    }
    if !linger {
        return;
    }
    let t = c.t;
    if t < 2.2 {
        e.smoke.pos = Vec3::new(c.pos.x, c.pos.y + 1.2 * l.size + 0.8 * t, c.pos.z);
        e.smoke.radius = 0.6 * l.size;
        e.smoke.vel = Vec3::new(0.0, 0.8, 0.0);
        e.smoke.size_scale = l.size;
        fx.pool.rate(&mut e.smoke, 12.0 * l.smoke, dt);
    }
    // the ashes stir: a spiral of embers lifts from the centre
    if t > 0.6 && t < 2.4 {
        let kk = smooth(0.6, 1.2, t) * (1.0 - smooth(1.8, 2.4, t));
        let ang = t * 9.0;
        let r = 0.5 * l.size * (1.0 - 0.4 * (t - 0.6));
        e.rise.pos = Vec3::new(c.pos.x + ang.cos() * r, 0.15 + 0.9 * (t - 0.6), c.pos.z + ang.sin() * r);
        e.rise.vel = Vec3::new(-ang.sin() * 1.5, 2.2, ang.cos() * 1.5);
        fx.pool.rate(&mut e.rise, 140.0 * l.embers * kk, dt);
        e.ember.pos = Vec3::new(c.pos.x, 0.2, c.pos.z);
        e.ember.radius = 0.5 * l.size;
        e.ember.vel = Vec3::new(0.0, 1.4, 0.0);
        fx.pool.rate(&mut e.ember, 60.0 * l.embers * kk, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bird_has_its_41_ribbons() {
        assert_eq!(ribs().len(), 41);
        let wing = ribs().iter().filter(|r| r.mode == 2.0).count();
        assert_eq!(wing, 2 * (NF + NCV));
    }

    #[test]
    fn the_wing_mirrors_fold_back_and_flap_up() {
        let flat = arm_flat(1.0, 1.0);
        assert!(flat.x > 1.4, "a spread wing reaches out: {flat:?}");
        let folded = fold_w(flat, 1.0);
        assert!(folded.z < flat.z, "folding moves the tip back");
        let up = flap_w(flat, 0.0, std::f32::consts::FRAC_PI_2, 0.8, 0.0);
        assert!(up.y > 0.5, "a beat lifts the tip: {up:?}");
    }
}
