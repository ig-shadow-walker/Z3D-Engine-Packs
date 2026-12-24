//! Fire Tornado (hybrid, fire + wind), from Ultra Elements' fire-tornado.js.
//!
//! Anticipation: a two-armed spiral burns inward across the floor at the target like a fuse (heat
//! and char), hot air spirals in at floor level and embers lift. Eruption: the funnel bursts up out
//! of the spiral's eye with a ground shock. Sustain: a vortex joins the pool's forces (every loose
//! particle of every spell is dragged round and up), 12 flame-shaded helix ribbons wind up the
//! funnel (licking tongues racing upward, cooling to soot at the top, with heat haze; 6 crisp
//! cores), flames are flung round and up it, embers spiral up and rain out of the top, smoke rolls
//! off the crown, haze spirals round it and a dust skirt churns at its foot. It wanders, scorches a
//! ring under itself and sets targets burning. Death: the spin winds down, the flame fails from the
//! top, the crown turns to smoke and the embers fall.

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::bake::blackbody;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::trails::{RibbonSetId, RibbonsDesc};
use z3d_engine::vfx::{Emitter, Force, Shape};

use super::hybrid::{TAU, emitter, mul, punch, scale, smooth, vec};
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

/// Helix flame ribbons per tornado, and of those, crisp cores.
const NH: usize = 12;
const NC: usize = 6;
/// Spiral arms scorched into the floor, and the spiral's sweep (radians).
const NA: usize = 2;
const TH: f32 = 3.3 * std::f32::consts::PI;
/// Flame-ish kinds retinted from the temperature and tint: (kind, hot x T, cold x T).
const HOT_KINDS: [(&str, f32, f32); 4] = [("flame", 1.25, 0.38), ("ember", 1.1, 0.5), ("draft", 1.2, 0.55), ("spark", 1.45, 0.6)];

const PATH: &str = "embedded://z3d_pack_elements/spells/fire_tornado_path.wesl";
/// The flames' glow and soot together (premultiplied, as the original's FX pass).
const SOOT: &str = "embedded://z3d_pack_elements/spells/fire_tornado_soot.wesl";
const HAZE: &str = "embedded://z3d_pack_elements/spells/fire_tornado_haze.wesl";
const CORE: &str = "embedded://z3d_pack_elements/spells/fire_tornado_core.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "fire_tornado_path.wesl");
    embedded_asset!(app, "fire_tornado_soot.wesl");
    embedded_asset!(app, "fire_tornado_haze.wesl");
    embedded_asset!(app, "fire_tornado_core.wesl");
}

#[derive(Clone)]
struct Emitters {
    draft: Emitter,
    lift: Emitter,
    flame: Emitter,
    foot: Emitter,
    ember: Emitter,
    burst: Emitter,
    spark: Emitter,
    smoke: Emitter,
    haze: Emitter,
    skirt: Emitter,
}

pub struct Kit {
    emitters: Emitters,
    ribs: RibbonSetId,
    cores: RibbonSetId,
    hot: [u16; 4],
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let p = &*fx.pool;
    let emitters = Emitters {
        draft: emitter(p, "fire-tornado.draft", Shape::Ring, 3.0, 0.4, -3.0),
        lift: emitter(p, "fire-tornado.ember", Shape::Disk, 2.5, 0.6, 0.0),
        flame: emitter(p, "fire-tornado.flame", Shape::Ring, 1.0, 0.6, 0.3),
        foot: emitter(p, "fire-tornado.flame", Shape::Ring, 0.7, 0.8, -0.4),
        ember: emitter(p, "fire-tornado.ember", Shape::Ring, 1.0, 0.8, 0.0),
        burst: emitter(p, "fire-tornado.flame", Shape::Disk, 0.8, 1.6, 2.0),
        spark: emitter(p, "fire-tornado.spark", Shape::Sphere, 0.4, 6.0, 4.0),
        smoke: emitter(p, "fire-tornado.smoke", Shape::Ring, 1.5, 0.6, 0.8),
        haze: emitter(p, "fire-tornado.haze", Shape::Ring, 1.0, 0.4, 0.0),
        skirt: emitter(p, "fire-tornado.dust", Shape::Ring, 1.6, 0.5, 1.2),
    };
    let hot = HOT_KINDS.map(|(k, _, _)| p.kind(&format!("fire-tornado.{k}")).unwrap_or(0));
    let ribs = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Fire tornado flames", PATH).max(NH * 3).segments(64).no_emission().media(SOOT).distortion(HAZE));
    let cores = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Fire tornado cores", PATH).max(NC * 3).segments(64).emission(CORE));
    Kit { emitters, ribs, cores, hot }
}

struct Look {
    size: f32,
    height: f32,
    spin: f32,
    duration: f32,
    wander: f32,
    temperature: f32,
    intensity: f32,
    flames: f32,
    embers: f32,
    smoke: f32,
    dust: f32,
    haze: f32,
    scorch: f32,
    tint: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        Look {
            size: number(s, "size", 1.0),
            height: number(s, "height", 1.0),
            spin: number(s, "spin", 1.0),
            duration: number(s, "duration", 4.5),
            wander: number(s, "wander", 1.0),
            temperature: number(s, "temperature", 1900.0),
            intensity: number(s, "intensity", 1.0),
            flames: number(s, "flames", 1.0),
            embers: number(s, "embers", 1.0),
            smoke: number(s, "smoke", 1.0),
            dust: number(s, "dust", 1.0),
            haze: number(s, "haze", 1.0),
            scorch: number(s, "scorch", 1.0),
            tint: colour(s, "tint", "#ffffff"),
        }
    }

    fn light_color(&self, kelvin: f32) -> LinearRgba {
        mul(blackbody(kelvin), self.tint)
    }
}

#[derive(Default)]
pub struct Cast {
    em: Option<Emitters>,
    helix: [Option<usize>; NH],
    cores: [Option<usize>; NC],
    vortex: Option<usize>,
    light: Option<usize>,
    hp: Vec<f32>,
    centre: Vec3,
    base: Vec3,
    prev: Vec3,
    vel: Vec3,
    lean: Vec3,
    env: f32,
    age: f32,
    th: f32,
    next_splat: f32,
    hit_t: f32,
    seed_f: f32,
    phase0: f32,
    h: f32,
}

/// The funnel's radius at a normalised height (before size).
fn r_at(hn: f32) -> f32 {
    0.4 + 0.85 * hn.powf(1.5)
}

/// The spiral scorch: its radius at angle th (0 = the eye).
fn spiral_r(th: f32, sz: f32) -> f32 {
    (0.3 + 0.9 * th / std::f32::consts::PI) * sz
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, heat: f32, char: f32, pattern: Pattern, seed: f32, x2: f32, z2: f32, width: f32) {
    fx.ground.splat(Splat { x, z, radius, heat, char, pattern, seed, x2, z2, width, ..default() });
}

impl Kit {
    /// The flame kinds and the ribbons' fire ramp follow the temperature and tint.
    fn retint(&self, fx: &mut Fx, l: &Look) {
        let t = l.temperature;
        let tint = l.tint;
        let hot = scale(mul(blackbody(t * 1.45), tint), 0.95);
        let mid = scale(mul(blackbody(t), tint), 0.5);
        let cool = scale(mul(blackbody(t * 0.7), tint), 0.2);
        for set in [self.ribs, self.cores] {
            for &id in fx.trails.ribbons(set).shapes() {
                let shape = fx.shapes.get_mut(id);
                shape.params[1] = vec(hot);
                shape.params[2] = vec(mid);
                shape.params[3] = vec(cool);
            }
        }
        let white = tint.red > 0.97 && tint.green > 0.97 && tint.blue > 0.97;
        for (i, &(_, a, b)) in HOT_KINDS.iter().enumerate() {
            let id = self.hot[i];
            if white {
                fx.pool.set_temp(id, Some([t * a, t * b]));
            } else {
                fx.pool.set_temp(id, None);
                fx.pool.set_colors(id, mul(blackbody(t * a), tint), scale(mul(blackbody(t * b), tint), (b / a).powi(3)));
            }
        }
    }

    fn release_all(&self, fx: &mut Fx, d: &mut Cast) {
        for h in d.helix.iter_mut() {
            if let Some(i) = h.take() {
                fx.trails.ribbons(self.ribs).release(i);
            }
        }
        for h in d.cores.iter_mut() {
            if let Some(i) = h.take() {
                fx.trails.ribbons(self.cores).release(i);
            }
        }
        if let Some(i) = d.vortex.take() {
            fx.pool.remove_force(i);
        }
        if let Some(i) = d.light.take() {
            fx.lights.release(i);
        }
    }

    /// Anticipation: the spiral burns inward like a fuse; hot air and embers are drawn in.
    fn gather(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, em: &mut Emitters, l: &Look, dt: f32) {
        let k = (c.t / c.durations.charge).min(1.0);
        let sz = l.size;
        let (cx, cz) = (d.centre.x, d.centre.z);
        let th = TH * (1.0 - smooth(0.0, 0.95, k));
        // One segment per arm every ~50 ms, overlapping the last so the joins don't bead.
        if d.th - th > 0.32 || (k >= 1.0 && d.th > 0.0) {
            for a in 0..NA {
                let o = d.phase0 + a as f32 * std::f32::consts::PI;
                let t0 = TH.min(d.th + 0.12);
                let (r0, r1) = (spiral_r(t0, sz), spiral_r(th, sz));
                let seed = (c.seed as f32 + a as f32 * 13.0 + th * 7.0) % 97.0;
                splat(fx, cx + (t0 + o).cos() * r0, cz + (t0 + o).sin() * r0, 0.3, 0.95 * l.scorch, 0.85 * l.scorch, Pattern::Line, seed, cx + (th + o).cos() * r1, cz + (th + o).sin() * r1, (0.12 + 0.1 * th / TH) * sz);
                // Sparks spit where the fuse burns.
                em.spark.pos = Vec3::new(cx + (th + o).cos() * r1, 0.1, cz + (th + o).sin() * r1);
                em.spark.vel = Vec3::new(0.0, 2.0, 0.0);
                fx.pool.burst(&em.spark, 14.0 * l.embers);
            }
            d.th = th;
        }
        em.draft.pos = Vec3::new(cx, 0.15, cz);
        em.draft.radius = 3.2 * sz;
        fx.pool.rate(&mut em.draft, 500.0 * l.flames * (0.3 + 0.7 * k), dt);
        em.lift.pos = Vec3::new(cx, 0.1, cz);
        em.lift.radius = 2.4 * sz;
        em.lift.vel = Vec3::new(0.0, 1.4, 0.0);
        fx.pool.rate(&mut em.lift, 160.0 * l.embers * k, dt);
        if let Some(i) = d.vortex {
            fx.pool.set_force(i, Force::Vortex { pos: Vec3::new(cx, 0.0, cz), axis: Vec3::Y, radius: sz, circulation: 10.0 * sz * k * l.spin, lift: 1.5 * k, inflow: 1.5 * k, height: 3.0 });
        }
        if let Some(li) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            li.pos = Vec3::new(cx, 0.4, cz);
            li.end = Some(Vec3::new(cx, 0.6, cz));
            li.intensity = 10.0 * k * l.intensity;
        }
    }

    /// Where the funnel's foot is: it wanders a little round where it was cast.
    fn place(c: &mut CastCtx, d: &mut Cast, l: &Look, dt: f32) {
        let w = l.wander * l.size;
        let a = d.age;
        d.prev = d.base;
        let e = smooth(0.0, 1.5, a);
        d.base = Vec3::new(d.centre.x + (a * 0.9 + d.seed_f * 6.0).sin() * 0.45 * w * e, 0.0, d.centre.z + (a * 0.7 + d.seed_f * 4.0 + 1.3).sin() * 0.45 * w * e);
        if dt > 0.0 {
            let v = (d.base - d.prev) / dt;
            d.vel = d.vel.lerp(v, 1.0 - (-dt * 4.0).exp());
        }
        c.pos = d.base;
    }

    fn funnel(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, em: &mut Emitters, l: &Look, dt: f32) {
        let sz = l.size;
        let e = d.env;
        let b = d.base;
        let a = d.age;
        let h = (7.0 * sz * l.height * (1.0 - (-a * 4.0).exp()) * (0.6 + 0.4 * e)).max(0.4);
        d.h = h;
        if let Some(i) = d.vortex {
            fx.pool.set_force(i, Force::Vortex { pos: b, axis: Vec3::Y, radius: 0.85 * sz, circulation: 30.0 * l.spin * sz * e, lift: 7.0 * e, inflow: e, height: h * 1.1 });
        }
        // The top lags its motion and sways.
        d.lean = Vec3::new(-d.vel.x * 0.35 + (a * 1.1 + d.seed_f * 4.0).sin() * 0.45 * sz, 0.0, -d.vel.z * 0.35 + (a * 0.8 + d.seed_f * 2.0).cos() * 0.45 * sz);
        let reveal = 1.15 * smooth(0.0, 0.6, a) * (1.0 - 0.45 * (1.0 - e));
        let unwind = 1.0 + (1.0 - e) * 0.7;
        let omega = 3.4 * l.spin * (0.4 + 0.6 * e);
        for i in 0..NH {
            let o = i * 5;
            let hp = &d.hp;
            if hp.len() < o + 5 {
                continue;
            }
            let ang = hp[o + 4] - a * omega * (0.8 + 0.25 * hp[o]);
            let p0 = Vec4::new(b.x, 0.02, b.z, 0.0);
            let p1 = Vec4::new(h * hp[o + 3], hp[o + 1] * sz, hp[o + 2] * sz * unwind, -hp[o]);
            let p2 = Vec4::new(ang, d.lean.x, d.lean.z, 0.45 * sz);
            let p3 = Vec4::new(hp[o + 4] / TAU, reveal, 0.06 * l.haze * e, 0.6 + 0.4 * e);
            let on = (e * 1.4).min(1.0);
            let has = d.helix[i].is_some();
            if let Some(r) = d.helix[i].and_then(|k| fx.trails.ribbons(self.ribs).get_mut(k)) {
                (r.p0, r.p1, r.p2, r.p3) = (p0, p1, p2, p3);
                r.intensity = 1.1 * l.intensity * on;
            }
            if i < NC
                && has
                && let Some(r) = d.cores[i].and_then(|k| fx.trails.ribbons(self.cores).get_mut(k))
            {
                (r.p0, r.p1, r.p2, r.p3) = (p0, p1, Vec4::new(p2.x, p2.y, p2.z, 0.05 * sz), p3);
                r.intensity = 0.55 * l.intensity * on;
            }
        }
        // What the vortex carries: flames round the funnel, a roaring foot, embers, smoke, haze, dust.
        let lean = d.lean;
        for j in 0..3 {
            let hn = if j == 0 { fx.rand() * 0.25 } else { fx.rand() * 0.85 };
            em.flame.pos = Vec3::new(b.x + lean.x * hn * hn, hn * h, b.z + lean.z * hn * hn);
            em.flame.radius = r_at(hn) * sz * 0.6;
            em.flame.vel = Vec3::new(0.0, 2.5, 0.0);
            em.flame.size_scale = sz * (0.7 + 0.8 * hn);
            fx.pool.rate(&mut em.flame, 260.0 * l.flames * e, dt);
        }
        em.foot.pos = Vec3::new(b.x, 0.15, b.z);
        em.foot.radius = 0.75 * sz;
        em.foot.vel = Vec3::new(0.0, 3.5, 0.0);
        em.foot.size_scale = sz;
        fx.pool.rate(&mut em.foot, 300.0 * l.flames * e, dt);
        let hn = fx.rand();
        em.ember.pos = Vec3::new(b.x + lean.x * hn * hn, hn * h * 0.7, b.z + lean.z * hn * hn);
        em.ember.radius = r_at(hn) * sz;
        em.ember.vel = Vec3::new(0.0, 2.5, 0.0);
        fx.pool.rate(&mut em.ember, 380.0 * l.embers * e, dt);
        em.lift.pos = Vec3::new(b.x, 0.1, b.z);
        em.lift.radius = 2.2 * sz;
        em.lift.vel = Vec3::new(0.0, 1.2, 0.0);
        fx.pool.rate(&mut em.lift, 160.0 * l.embers * e, dt);
        // The flame sheds a sheath of soot over its upper half that keeps turning as it rises.
        let hs = 0.55 + 0.45 * fx.rand();
        em.smoke.pos = Vec3::new(b.x + lean.x * hs * hs, h * hs, b.z + lean.z * hs * hs);
        em.smoke.radius = r_at(hs) * sz * 0.85;
        em.smoke.vel = Vec3::new(0.0, 1.6, 0.0);
        em.smoke.size_scale = sz * (0.6 + 0.7 * hs);
        let ending = c.phase == CastPhase::Linger && c.t > c.durations.linger - 0.5;
        fx.pool.rate(&mut em.smoke, (34.0 + 30.0 * (1.0 - e)) * l.smoke * (a * 2.0).min(1.0) * if ending { 0.0 } else { 1.0 }, dt);
        let hh = 0.1 + 0.7 * fx.rand();
        em.haze.pos = Vec3::new(b.x + lean.x * hh * hh, hh * h, b.z + lean.z * hh * hh);
        em.haze.radius = r_at(hh) * sz * 0.8;
        em.haze.size_scale = sz;
        em.haze.vel = Vec3::new(0.0, 1.5, 0.0);
        fx.pool.rate(&mut em.haze, 40.0 * l.haze * e, dt);
        em.skirt.pos = Vec3::new(b.x, 0.15, b.z);
        em.skirt.radius = 1.7 * sz;
        em.skirt.size_scale = sz;
        fx.pool.rate(&mut em.skirt, 70.0 * l.dust * e, dt);
        // A scorched ring under it, and its wandering track: little heat per splat, they pile up.
        if a >= d.next_splat && e > 0.3 {
            d.next_splat = a + 0.25;
            splat(fx, b.x, b.z, 1.3 * sz, 0.03 * l.scorch, 0.35 * l.scorch, Pattern::Ring, (c.seed as f32 + a * 11.0) % 97.0, b.x, b.z, 0.5 * sz);
        }
        // Targets in reach burn (the original also drags them round the funnel).
        d.hit_t -= dt;
        if d.hit_t <= 0.0 {
            d.hit_t = 0.25;
            let reach = 2.4 * sz;
            let targets = fx.targets;
            for t in targets {
                let dist = (t.pos.x - b.x).hypot(t.pos.z - b.z);
                if dist < reach {
                    fx.mark(t.entity, |s| s.burn = s.burn.max((1.2 - dist / reach) * e));
                }
            }
        }
        if let Some(li) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            let age = c.age;
            let flick = 0.8 + 0.2 * (age * 29.0 + c.seed as f32).sin() * (age * 11.3).sin() + 0.06 * (age * 67.0).sin();
            li.pos = Vec3::new(b.x, 0.3, b.z);
            li.end = Some(Vec3::new(b.x + lean.x * 0.4, (h * 0.6).max(0.6), b.z + lean.z * 0.4));
            let fade = if c.phase == CastPhase::Linger { (1.0 - c.t / c.durations.linger).max(0.0) } else { 1.0 };
            li.intensity = 34.0 * l.intensity * flick * e + 2.5 * l.intensity * (1.0 - e) * fade;
        }
    }
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        self.retint(fx, &l);
        match phase {
            CastPhase::Charge => {
                self.release_all(fx, d);
                c.durations.linger = l.duration;
                d.em = Some(self.emitters.clone());
                d.centre = Vec3::new(c.to.x, 0.0, c.to.z);
                d.base = d.centre;
                d.prev = d.centre;
                d.vel = Vec3::ZERO;
                d.env = 0.0;
                d.age = 0.0;
                d.th = TH;
                d.next_splat = 0.0;
                d.hit_t = 0.0;
                d.h = 0.0;
                d.seed_f = (c.seed % 997) as f32 / 997.0;
                d.phase0 = d.seed_f * TAU;
                d.vortex = Some(fx.pool.add_force(Force::Vortex { pos: d.centre, axis: Vec3::Y, radius: l.size, circulation: 0.0, lift: 0.0, inflow: 0.0, height: 3.0 }));
                d.light = fx.lights.acquire();
                let color = l.light_color(l.temperature);
                if let Some(li) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    li.pos = d.centre;
                    li.end = Some(d.centre + Vec3::Y * 0.2);
                    li.range = 12.0 * l.size;
                    li.shadows = true;
                    li.intensity = 0.0;
                    li.color = color;
                }
            }
            CastPhase::Impact => {
                // The eruption out of the spiral's eye.
                let Some(mut em) = d.em.take() else { return };
                let (x, z, sz) = (d.centre.x, d.centre.z, l.size);
                d.age = 0.0;
                d.hp.resize(NH * 5, 0.0);
                for i in 0..NH {
                    let o = i * 5;
                    d.hp[o] = 2.2 + 1.1 * fx.rand();
                    d.hp[o + 1] = 0.22 + 0.28 * fx.rand();
                    d.hp[o + 2] = 0.95 + 0.55 * fx.rand();
                    d.hp[o + 3] = 0.75 + 0.3 * fx.rand();
                    d.hp[o + 4] = (i as f32 + 0.35 * fx.rand()) * TAU / NH as f32;
                    d.helix[i] = fx.trails.ribbons(self.ribs).acquire();
                    if let Some(r) = d.helix[i].and_then(|k| fx.trails.ribbons(self.ribs).get_mut(k)) {
                        r.intensity = 0.0;
                    }
                    if i < NC {
                        d.cores[i] = fx.trails.ribbons(self.cores).acquire();
                        if let Some(r) = d.cores[i].and_then(|k| fx.trails.ribbons(self.cores).get_mut(k)) {
                            r.intensity = 0.0;
                        }
                    }
                }
                em.burst.pos = Vec3::new(x, 0.3, z);
                em.burst.radius = 0.6 * sz;
                em.burst.vel = Vec3::new(0.0, 7.0, 0.0);
                em.burst.size_scale = sz;
                fx.pool.burst(&em.burst, 220.0 * l.flames);
                em.spark.pos = Vec3::new(x, 0.4, z);
                em.spark.vel = Vec3::new(0.0, 4.0, 0.0);
                fx.pool.burst(&em.spark, 500.0 * l.embers);
                em.skirt.pos = Vec3::new(x, 0.15, z);
                em.skirt.radius = 1.2 * sz;
                fx.pool.burst(&em.skirt, 40.0 * l.dust);
                fx.shocks.spawn(Shock { pos: Vec3::new(x, 0.05, z), radius0: 0.4, radius1: 6.0 * sz, duration: 0.6, thickness: 0.7, distortion: 0.05 * l.haze, intensity: 0.0, ground: true, ..default() });
                splat(fx, x, z, 1.6 * sz, 0.45 * l.scorch, 0.7 * l.scorch, Pattern::Noise, (c.seed % 89) as f32, f32::NAN, f32::NAN, 0.0);
                let color = l.light_color(l.temperature);
                fx.impacts.add(ImpactKind::Scorch, Vec3::new(x, 1.0, z), 2.8 * sz, 1.0, l.duration + 3.0, Some(color));
                fx.flash.add(0.12 * l.intensity);
                fx.shake += 0.4;
                punch(fx, 1.5, 0.1);
                d.em = Some(em);
            }
            CastPhase::Done => self.release_all(fx, d),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let Some(mut em) = d.em.take() else { return };
        let l = Look::read(s);
        if c.phase == CastPhase::Charge {
            self.gather(fx, c, d, &mut em, &l, dt);
        } else {
            d.age += dt;
            d.env = if c.phase == CastPhase::Linger { 1.0 - smooth(c.durations.linger - 1.4, c.durations.linger, c.t) } else { smooth(0.0, c.durations.impact, c.t) };
            Self::place(c, d, &l, dt);
            self.funnel(fx, c, d, &mut em, &l, dt);
        }
        d.em = Some(em);
    }
}
