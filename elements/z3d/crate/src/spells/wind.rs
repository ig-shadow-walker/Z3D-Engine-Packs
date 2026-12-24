//! Wind: Cyclone and Wind Slash. Air is invisible: it shows by what it carries and by how it bends
//! the light.
//!
//! Cyclone: the caster's focus gathers air while dust starts to whirl on the floor where the funnel
//! will touch down; then a raymarched dust funnel (helical dust sheets round and up the wall, a
//! churning debris cloud at its foot) spins up from the ground and walks to the target. A Rankine
//! vortex joins the pool's forces (every loose particle of every spell is dragged in); gravel,
//! rocks and leaves are lifted and flung out of it; lit dust rolls along the floor and is sucked
//! back in; the floor is scoured in cycloidal streaks; refraction sheets ride the wall. It ropes
//! out at the end: narrows, sways, thins and drops its load.
//!
//! Wind Slash: a pressure blade thrown low. Mostly invisible: a refraction edge with a faint vapour
//! sheet, a shear line of floor dust dragged behind it, a rooster tail of dust and chips where its
//! lower tip scores a cut into the ground, shimmer left in its wake.
//!
//! Ported from Ultra Elements' wind.js (MIT, see the pack's LICENSE-ultra-elements). Its settings,
//! presets, timings and particle kinds are in `wind.spell.toml`.

use std::f32::consts::{PI, TAU};
use std::sync::Mutex;

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::trails::{RibbonSetId, RibbonsDesc};
use z3d_engine::vfx::volumes::{VolumeDesc, VolumeId, VolumeShape};
use z3d_engine::vfx::{Emitter, Force, ParticlePool, Shape};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

/// Refraction helix ribbons per cyclone.
const NH: usize = 10;
/// Charge swirl arms.
const NS: usize = 3;
/// Blade layers (main and two echoes).
const NB: usize = 3;
/// Funnels alive at once.
const NV: usize = 2;

const PATH: &str = "embedded://z3d_pack_elements/spells/wind_ribbon.wesl";
const EMIT: &str = "embedded://z3d_pack_elements/spells/wind_ribbon_emit.wesl";
const MEDIA: &str = "embedded://z3d_pack_elements/spells/wind_ribbon_media.wesl";
const DISTORT: &str = "embedded://z3d_pack_elements/spells/wind_ribbon_distort.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "wind_ribbon.wesl");
    embedded_asset!(app, "wind_ribbon_emit.wesl");
    embedded_asset!(app, "wind_ribbon_media.wesl");
    embedded_asset!(app, "wind_ribbon_distort.wesl");
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Funnel radius (before size) at normalised height: a narrow foot, a flared top.
fn r_at(hn: f32) -> f32 {
    0.4 + 1.5 * hn.max(0.0).powf(1.8)
}

/// A colour with its sRGB channels scaled (the original scales hex colours).
pub(crate) fn srgb_scaled(c: LinearRgba, k: f32) -> LinearRgba {
    let s = Srgba::from(c);
    LinearRgba::from(Srgba::new((s.red * k).min(1.0), (s.green * k).min(1.0), (s.blue * k).min(1.0), 1.0))
}

/// The settings, read from the file (with the cast's preset).
struct Look {
    strength: f32,
    size: f32,
    drift: f32,
    duration: f32,
    dust: f32,
    debris: f32,
    streaks: f32,
    refraction: f32,
    slash_speed: f32,
    slash_size: f32,
    tilt: f32,
    scratch: f32,
    air: LinearRgba,
    dust_color: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        Look {
            strength: number(s, "strength", 1.0),
            size: number(s, "size", 1.0),
            drift: number(s, "drift", 3.5),
            duration: number(s, "duration", 3.5),
            dust: number(s, "dust", 1.0),
            debris: number(s, "debris", 1.0),
            streaks: number(s, "streaks", 1.0),
            refraction: number(s, "refraction", 1.0),
            slash_speed: number(s, "slash_speed", 24.0),
            slash_size: number(s, "slash_size", 1.0),
            tilt: number(s, "tilt", 50.0),
            scratch: number(s, "scratch", 1.0),
            air: colour(s, "air", "#dff4ff"),
            dust_color: colour(s, "dust_color", "#7d6a55"),
        }
    }
}

/// The spell's emitters (each cast works on its own copy, which keeps its rates' fractions).
#[derive(Clone)]
struct Emitters {
    gather: Emitter,
    motes: Emitter,
    focus_haze: Emitter,
    stir: Emitter,
    dust: Emitter,
    inflow: Emitter,
    haze: Emitter,
    skirt: Emitter,
    leaf: Emitter,
    pebble: Emitter,
    grit: Emitter,
    chunk: Emitter,
    burst: Emitter,
    sheet: Emitter,
    wake: Emitter,
    kick: Emitter,
    tail: Emitter,
    chip: Emitter,
}

impl Emitters {
    fn new(pool: &ParticlePool) -> Emitters {
        let kind = |name: &str| pool.kind(&format!("wind.{name}")).unwrap_or(0);
        let e = |name: &str, shape, radius, spread, radial| Emitter::new(kind(name), shape, radius, spread, radial);
        Emitters {
            gather: e("streak", Shape::Shell, 1.8, 0.4, -3.5),
            motes: e("mote", Shape::Disk, 2.2, 0.5, 0.0),
            focus_haze: e("haze", Shape::Sphere, 0.4, 0.5, 0.0),
            stir: e("skirt", Shape::Ring, 1.6, 0.3, -0.8),
            dust: e("dust", Shape::Ring, 1.0, 0.5, 0.4),
            inflow: e("dust", Shape::Ring, 3.5, 0.4, -2.2),
            haze: e("haze", Shape::Ring, 1.0, 0.4, 0.0),
            skirt: e("skirt", Shape::Ring, 1.8, 0.5, 1.2),
            leaf: e("leaf", Shape::Ring, 1.5, 1.2, -0.5),
            pebble: e("pebble", Shape::Ring, 1.5, 1.0, 0.0),
            grit: e("pebble", Shape::Ring, 1.2, 1.2, 0.5),
            chunk: e("chunk", Shape::Ring, 1.1, 1.4, 2.5),
            burst: e("streak", Shape::Sphere, 0.3, 2.0, 6.0),
            sheet: e("sheet", Shape::Line, 0.12, 0.5, 0.0),
            wake: e("haze", Shape::Line, 0.1, 0.3, 0.0),
            kick: e("kick", Shape::Sphere, 0.15, 1.2, 0.0),
            tail: e("sheet", Shape::Sphere, 0.12, 0.6, 0.0),
            chip: e("pebble", Shape::Sphere, 0.1, 1.5, 0.0),
        }
    }
}

/// What the spell sets up once: its emitters, its ribbons and its funnel volumes.
pub struct Wind {
    e: Emitters,
    /// Refraction sheets and vapour.
    ribs: RibbonSetId,
    /// The blade's crisp edge.
    cores: RibbonSetId,
    vols: [VolumeId; NV],
    used: Mutex<[bool; NV]>,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Wind {
    let ribs = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Wind sheets", PATH).max(48).segments(64).emission(EMIT).media(MEDIA).distortion(DISTORT));
    let cores = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Wind edges", PATH).max(24).segments(64).emission(EMIT));
    let vols = std::array::from_fn(|i| {
        let mut desc = VolumeDesc::new(format!("Cyclone funnel {}", i + 1), VolumeShape::Box, include_str!("wind_funnel.wesl"));
        desc.max_steps = 48;
        let id = fx.volumes.add(desc);
        let v = fx.volumes.get_mut(id);
        v.g = 0.35;
        v.step_cap = 48;
        id
    });
    Wind { e: Emitters::new(fx.pool), ribs, cores, vols, used: Mutex::new([false; NV]) }
}

/// What one cast keeps between frames.
#[derive(Default)]
pub struct Cast {
    e: Option<Emitters>,
    helix: [Option<usize>; NH],
    swirl: [Option<usize>; NS],
    blades: [Option<usize>; NB],
    blade: Option<usize>,
    vortex: Option<usize>,
    gather: Option<usize>,
    light: Option<usize>,
    vol: Option<usize>,
    /// Per helix: turns, foot radius, top radius, height, angle.
    hp: [[f32; 5]; NH],
    sx: [f32; 2],
    sz: [f32; 2],
    start: Vec3,
    end: Vec3,
    base: Vec3,
    prev: Vec3,
    vel: Vec3,
    lean: Vec3,
    /// Forward (flat), sideways, and the blade's transverse axis.
    f: Vec3,
    sd: Vec3,
    tr: Vec3,
    tip: Vec3,
    top: Vec3,
    last_tip: Vec3,
    dust_albedo: Vec3,
    s: f32,
    dist: f32,
    env: f32,
    age: f32,
    mask: u32,
    range: f32,
    travelled: f32,
    cy: f32,
    sign: f32,
    scratching: bool,
    seed_f: f32,
    t_impact: f32,
    spin: f32,
    rise: f32,
    scour_t: f32,
    scour_on: bool,
    stain_t: f32,
    fling_t: f32,
}

/// Recolours the kinds for the air and dust colours (as the original's applyColors), and gives
/// the funnel its albedo.
fn apply_colors(fx: &mut Fx, l: &Look, d: &mut Cast) {
    if let Some(id) = fx.pool.kind("wind.streak") {
        fx.pool.set_colors(id, l.air, srgb_scaled(l.air, 0.72));
    }
    let dark = srgb_scaled(l.dust_color, 1.12);
    for k in ["wind.dust", "wind.skirt", "wind.kick", "wind.sheet"] {
        if let Some(id) = fx.pool.kind(k) {
            fx.pool.set_colors(id, l.dust_color, dark);
        }
    }
    let c = Vec3::new(l.dust_color.red, l.dust_color.green, l.dust_color.blue);
    let grey = Vec3::splat((c.x + c.y + c.z) / 3.0);
    d.dust_albedo = c.lerp(grey, 0.3) * 1.6;
}

fn air_color(l: &Look) -> LinearRgba {
    LinearRgba::rgb(l.air.red, l.air.green, l.air.blue)
}

impl Wind {
    fn release_all(&self, fx: &mut Fx, d: &mut Cast) {
        let ribs = fx.trails.ribbons(self.ribs);
        for slot in d.helix.iter_mut().chain(d.swirl.iter_mut()).chain(d.blades.iter_mut()) {
            if let Some(i) = slot.take() {
                ribs.release(i);
            }
        }
        if let Some(i) = d.blade.take() {
            fx.trails.ribbons(self.cores).release(i);
        }
        for slot in [&mut d.vortex, &mut d.gather] {
            if let Some(i) = slot.take() {
                fx.pool.remove_force(i);
            }
        }
        if let Some(i) = d.light.take() {
            fx.lights.release(i);
        }
        if let Some(i) = d.vol.take() {
            self.used.lock().unwrap()[i] = false;
            fx.volumes.get_mut(self.vols[i]).visible = false;
        }
    }

    fn acquire_vol(&self) -> Option<usize> {
        let mut used = self.used.lock().unwrap();
        let i = used.iter().position(|u| !u)?;
        used[i] = true;
        Some(i)
    }

    /// The funnel's frame and look from the cast. cloud: the debris cloud 0..1, reveal: the column's
    /// height fraction, rope: dying 0..1, dens: density scale.
    #[allow(clippy::too_many_arguments)]
    fn place_volume(&self, fx: &mut Fx, d: &Cast, l: &Look, cloud: f32, reveal: f32, rope: f32, dens: f32) {
        let Some(i) = d.vol else { return };
        let sz = l.size;
        let hh = 7.0 * sz;
        let (b, ln) = (d.base, d.lean);
        let sway = 0.35 * sz;
        let half = (r_at(1.0) * 1.5 + 0.2).max(2.0 * 1.4) * sz + sway * 2.0;
        let (hx, hz) = (half + ln.x.abs() * 0.5, half + ln.z.abs() * 0.5);
        let (cx, cz) = (b.x + ln.x * 0.5, b.z + ln.z * 0.5);
        let top = hh * 1.15;
        let v = fx.volumes.get_mut(self.vols[i]);
        v.params[0] = Vec4::new(b.x, b.z, hh, d.spin / TAU);
        v.params[1] = Vec4::new(ln.x, ln.z, sz, d.rise);
        v.params[2] = Vec4::new(d.seed_f * 7.0, 3.6 * dens * l.dust, sway, d.age);
        v.params[3] = Vec4::new(cloud, reveal, 1.0, rope);
        v.params[4] = d.dust_albedo.extend(0.0);
        v.position = Vec3::new(cx, top * 0.5, cz);
        v.scale = Vec3::new(hx, top * 0.5, hz);
        v.shadow_tap = 0.8 * sz / hx.min(hz).min(top * 0.5);
        v.visible = dens > 1e-3;
    }

    /// Charge: air gathers into the focus; dust starts to whirl where the funnel will touch down.
    fn charge(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, e: &mut Emitters, l: &Look, dt: f32) {
        let k = (c.t / c.durations.charge).min(1.0);
        let f = c.from;
        let slash = c.form != "Cyclone";
        e.gather.pos = f;
        e.gather.radius = if slash { 1.4 } else { 1.9 };
        fx.pool.rate(&mut e.gather, if slash { 700.0 } else { 260.0 } * l.streaks * (0.3 + 0.7 * k), dt);
        if !slash {
            e.motes.pos = Vec3::new(f.x, 0.1, f.z);
            e.motes.vel = Vec3::new(0.0, 1.7, 0.0);
            fx.pool.rate(&mut e.motes, 250.0 / c.durations.charge, dt);
        }
        e.focus_haze.pos = f;
        e.focus_haze.size_scale = 0.55;
        fx.pool.rate(&mut e.focus_haze, 12.0 * l.refraction * k, dt);
        if let Some(g) = d.gather {
            let force = if slash {
                Force::Vortex { pos: Vec3::new(f.x, 0.0, f.z), axis: Vec3::Y, radius: 0.6, circulation: 4.0 + 8.0 * k, lift: 2.5, inflow: 1.0, height: 3.5 }
            } else {
                Force::Vortex { pos: d.start, axis: Vec3::Y, radius: 0.8 * l.size, circulation: (6.0 + 16.0 * k) * l.size, lift: 1.5 * k, inflow: 1.2 * k, height: 2.0 }
            };
            fx.pool.set_force(g, force);
        }
        let ribs = fx.trails.ribbons(self.ribs);
        for (i, slot) in d.swirl.iter().enumerate() {
            let Some(r) = slot.and_then(|s| ribs.get_mut(s)) else { continue };
            r.p0 = Vec4::new(f.x, f.y, f.z, 2.0);
            r.p1 = Vec4::new(1.1 - 0.3 * k, 0.12, 1.25, 0.35);
            r.p2 = Vec4::new(i as f32 * TAU / NS as f32 - d.age * 5.0, 0.0, 0.0, 0.14);
            r.p3 = Vec4::new(i as f32 * 0.37 + d.seed_f, 0.25 + 1.0 * k, 0.05 * k * l.refraction, 0.06);
            r.color = air_color(l);
            r.intensity = 0.5 * k * l.streaks;
        }
        if let Some(li) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            li.pos = f;
            li.intensity = 3.0 * k;
        }
        if slash {
            self.blades(fx, c, d, l, f, 0.25 + 0.75 * k, k);
            return;
        }
        // the touchdown point: a ground whirl spinning up
        e.stir.pos = Vec3::new(d.start.x, 0.12, d.start.z);
        e.stir.radius = 1.8 * l.size;
        e.stir.size_scale = 0.8 * l.size;
        fx.pool.rate(&mut e.stir, 70.0 * l.dust * k, dt);
        d.spin += dt * 3.4 * l.strength * k;
        d.rise += dt * 1.5 * k;
        d.base = d.start;
        d.lean = Vec3::ZERO;
        self.place_volume(fx, d, l, 0.35 * k * k, 0.06 * k, 0.5 * (1.0 - k), 0.6 * k);
    }

    /// The funnel's foot: walking from start to end, swaying across, wobbling once parked.
    fn place_cyclone(&self, c: &mut CastCtx, d: &mut Cast, l: &Look, dt: f32) {
        d.prev = d.base;
        let mut b = d.start.lerp(d.end, d.s);
        let w = (PI * d.s).sin() * 0.7 * l.size * (d.age * 1.6 + d.seed_f * 6.0).sin();
        b += d.sd * w;
        if c.phase != CastPhase::Travel {
            let m = smooth(0.0, 1.0, if c.phase == CastPhase::Linger { c.t + c.durations.impact } else { c.t });
            b.x += (d.age * 0.8 + d.seed_f * 5.0).sin() * 0.4 * l.size * m;
            b.z += (d.age * 0.65 + d.seed_f * 3.0).cos() * 0.4 * l.size * m;
        }
        b.y = 0.0;
        d.base = b;
        if dt > 0.0 {
            d.vel = d.vel.lerp((b - d.prev) / dt, 1.0 - (-dt * 4.0).exp());
        }
        c.pos = b;
    }

    fn cyclone(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, e: &mut Emitters, l: &Look, dt: f32) {
        let sz = l.size;
        let env = d.env;
        let b = d.base;
        let hh = 7.0 * sz;
        if let Some(v) = d.vortex {
            fx.pool.set_force(
                v,
                Force::Vortex { pos: b, axis: Vec3::Y, radius: 1.1 * sz, circulation: 32.0 * l.strength * sz * env, lift: 6.5 * l.strength * env, inflow: 0.9 * l.strength * env, height: hh * 1.1 },
            );
        }
        // the wall turns and the dust climbs; spun up at touchdown, wound down as it dies
        d.spin += dt * 3.4 * l.strength * (0.3 + 0.7 * env);
        d.rise += dt * 3.6 * l.strength * (0.3 + 0.7 * env);
        // the top lags its motion and sways
        d.lean = Vec3::new(
            -d.vel.x * 0.35 + (d.age * 0.9 + d.seed_f * 4.0).sin() * 0.5 * sz,
            0.0,
            -d.vel.z * 0.35 + (d.age * 0.7 + d.seed_f * 2.0).cos() * 0.5 * sz,
        );
        let grow = smooth(0.0, 0.7, d.age);
        let dying = if c.phase == CastPhase::Linger { smooth(c.durations.linger - 2.2, c.durations.linger, c.t) } else { 0.0 };
        self.place_volume(fx, d, l, (0.35 + 0.65 * smooth(0.0, 0.45, d.age)) * (1.0 - dying * dying), 0.06 + 1.1 * grow, dying, grow.max(0.6) * (1.0 - dying * 0.85));
        // refraction sheets: the helix ribbons, distortion only
        let reveal = 1.15 * smooth(0.0, 0.9, d.age);
        let unwind = 1.0 + (1.0 - env) * 0.9;
        let omega = 3.0 * l.strength;
        let ribs = fx.trails.ribbons(self.ribs);
        for (i, slot) in d.helix.iter().enumerate() {
            let Some(h) = slot.and_then(|s| ribs.get_mut(s)) else { continue };
            let hp = d.hp[i];
            h.p0 = Vec4::new(b.x, 0.02, b.z, 0.0);
            h.p1 = Vec4::new(hp[3] * sz * (0.7 + 0.3 * env), hp[1] * sz, hp[2] * sz * unwind, -hp[0]);
            h.p2 = Vec4::new(hp[4] - d.age * omega * (0.8 + 0.25 * hp[0]), d.lean.x, d.lean.z, 0.45 * sz);
            h.p3 = Vec4::new(hp[4] / TAU, reveal, 0.14 * l.refraction * env, 0.0);
            h.color = air_color(l);
            h.intensity = 1e-4;
        }
        // what the wind carries
        let lean = d.lean;
        let k = env * grow;
        for j in 0..2 {
            let hn = if j == 0 { fx.rand() * 0.25 } else { fx.rand() * 0.8 };
            e.dust.pos = Vec3::new(b.x + lean.x * hn * hn, hn * hh, b.z + lean.z * hn * hn);
            e.dust.radius = r_at(hn) * sz * (0.8 + 0.4 * fx.rand());
            e.dust.vel = Vec3::new(0.0, 1.2, 0.0);
            e.dust.size_scale = sz * (0.8 + 0.6 * hn);
            fx.pool.rate(&mut e.dust, 150.0 * l.dust * k, dt);
        }
        // floor dust drawn in along the ground from all round
        e.inflow.pos = Vec3::new(b.x, 0.1, b.z);
        e.inflow.radius = 3.6 * sz;
        e.inflow.size_scale = 0.9 * sz;
        fx.pool.rate(&mut e.inflow, 90.0 * l.dust * k, dt);
        let hn = 0.1 + 0.8 * fx.rand();
        e.haze.pos = Vec3::new(b.x + lean.x * hn * hn, hn * hh, b.z + lean.z * hn * hn);
        e.haze.radius = r_at(hn) * sz * 1.05;
        e.haze.size_scale = sz;
        e.haze.vel = Vec3::new(0.0, 1.0, 0.0);
        fx.pool.rate(&mut e.haze, 45.0 * l.refraction * env, dt);
        e.skirt.pos = Vec3::new(b.x, 0.15, b.z);
        e.skirt.radius = 2.0 * sz;
        e.skirt.size_scale = sz;
        fx.pool.rate(&mut e.skirt, 150.0 * l.dust * k, dt);
        // the load: leaves, gravel and rubble lifted round the foot, flung out higher up
        e.leaf.pos = Vec3::new(b.x, 0.3, b.z);
        e.leaf.radius = 1.6 * sz;
        e.leaf.vel = Vec3::new(0.0, 3.5, 0.0);
        fx.pool.rate(&mut e.leaf, 40.0 * l.debris * k, dt);
        e.pebble.pos = Vec3::new(b.x, 0.2, b.z);
        e.pebble.radius = 0.9 * sz;
        e.pebble.vel = Vec3::new(0.0, 5.0, 0.0);
        e.pebble.size_scale = 0.7 + 0.8 * fx.rand();
        fx.pool.rate(&mut e.pebble, 40.0 * l.debris * k, dt);
        e.grit.pos = Vec3::new(b.x, 0.1, b.z);
        e.grit.radius = 1.3 * sz;
        e.grit.vel = Vec3::new(0.0, 3.0, 0.0);
        e.grit.size_scale = 0.3;
        fx.pool.rate(&mut e.grit, 110.0 * l.debris * k, dt);
        d.fling_t -= dt;
        if d.fling_t <= 0.0 && k > 0.2 {
            // rubble ripped off the floor in clumps, thrown out of the debris cloud
            d.fling_t = 0.12 + 0.2 * fx.rand();
            e.chunk.pos = Vec3::new(b.x, 0.25, b.z);
            e.chunk.radius = 1.2 * sz;
            e.chunk.vel = Vec3::new(0.0, 4.0 + 3.0 * fx.rand(), 0.0);
            e.chunk.size_scale = 0.6 + 1.8 * fx.rand() * fx.rand();
            let n = ((2.0 + 3.0 * fx.rand()) * l.debris * k).round();
            fx.pool.burst(&e.chunk, n);
        }
        // the floor is scoured: two points on the debris ring trace cycloids as the funnel walks
        d.scour_t -= dt;
        if d.scour_t <= 0.0 {
            d.scour_t = 0.05;
            let on = k > 0.3 && l.dust > 0.0;
            if on {
                for i in 0..2 {
                    let ang = -d.spin + i as f32 * PI + d.seed_f * TAU;
                    let rr = (1.0 + 0.25 * i as f32) * sz;
                    let (x, z) = (b.x + ang.cos() * rr, b.z + ang.sin() * rr);
                    if d.scour_on {
                        fx.ground.splat(Splat {
                            x: d.sx[i],
                            z: d.sz[i],
                            x2: x,
                            z2: z,
                            radius: 0.1,
                            width: (0.05 + 0.04 * i as f32) * sz,
                            char: 0.16 * l.dust.min(1.5) * k,
                            pattern: Pattern::Line,
                            seed: (c.seed as f32 + d.age * 37.0) % 100.0,
                            ..default()
                        });
                    }
                    d.sx[i] = x;
                    d.sz[i] = z;
                }
            }
            d.scour_on = on;
        }
        d.stain_t -= dt;
        if d.stain_t <= 0.0 && k > 0.3 {
            d.stain_t = 0.35;
            fx.ground.splat(Splat { x: b.x, z: b.z, radius: 1.7 * sz, char: 0.035 * l.dust.min(1.5), pattern: Pattern::Noise, seed: (c.seed as f32 + d.age * 11.0) % 100.0, ..default() });
        }
    }

    /// The crescent's frame at centre m with scale k (0..1 while forming): tip is the lower tip,
    /// top the upper one. Returns its radius.
    fn frame(d: &mut Cast, l: &Look, m: Vec3, k: f32) -> f32 {
        let r = 1.2 * l.slash_size * k;
        let a = 1.2f32;
        let tip = m + d.f * (r * (a.cos() - 1.0));
        d.top = tip + d.tr * (r * a.sin());
        d.tip = tip - d.tr * (r * a.sin());
        r
    }

    /// The blade itself is air: a lens edge with a faint vapour sheet, and a thin glint.
    #[allow(clippy::too_many_arguments)]
    fn blades(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, l: &Look, m: Vec3, k: f32, glow: f32) {
        let r = Self::frame(d, l, m, k);
        let sp = l.slash_speed / 24.0;
        let ribs = fx.trails.ribbons(self.ribs);
        for (i, slot) in d.blades.iter().enumerate() {
            let Some(rb) = slot.and_then(|s| ribs.get_mut(s)) else { continue };
            let fi = i as f32;
            let back = if c.phase == CastPhase::Travel { fi * 0.3 * sp } else { fi * 0.12 };
            rb.p0 = (m - d.f * back).extend(1.0);
            rb.p1 = d.f.extend(r * (1.0 + 0.08 * fi));
            rb.p2 = d.tr.extend(0.5 * l.slash_size * (1.0 + 0.6 * fi) * k);
            rb.p3 = Vec4::new(d.seed_f + fi * 0.3, 1.2, 0.3 * l.refraction * (1.0 - 0.25 * fi) * glow, 0.07 * 0.5f32.powi(i as i32) * glow);
            rb.color = air_color(l);
            rb.intensity = 0.1 * glow * 0.45f32.powi(i as i32) * l.streaks;
        }
        if let Some(q) = d.blade.and_then(|s| fx.trails.ribbons(self.cores).get_mut(s)) {
            q.p0 = m.extend(1.0);
            q.p1 = d.f.extend(r);
            q.p2 = d.tr.extend(0.03 * l.slash_size * k);
            q.p3 = Vec4::new(d.seed_f, 1.2, 0.0, 0.0);
            q.color = air_color(l);
            q.intensity = 0.7 * glow * l.streaks;
        }
    }

    /// The lower tip's cut in the floor since the last one, and the dust it ploughed aside.
    fn scratch_to(fx: &mut Fx, c: &CastCtx, d: &mut Cast, l: &Look) {
        let seed = (c.seed as f32 + d.travelled * 13.0) % 100.0;
        let (a, b) = (d.last_tip, d.tip);
        fx.ground.splat(Splat { x: a.x, z: a.z, x2: b.x, z2: b.z, radius: 0.1, width: 0.07 * l.slash_size, crack: 1.6 * l.scratch, char: 0.65 * l.scratch, pattern: Pattern::Line, seed, ..default() });
        fx.ground.splat(Splat { x: a.x, z: a.z, x2: b.x, z2: b.z, radius: 0.1, width: 0.4 * l.slash_size, char: 0.1 * l.scratch, pattern: Pattern::Line, seed, ..default() });
        d.last_tip = d.tip;
    }

    fn slash_fly(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, e: &mut Emitters, l: &Look, dt: f32) {
        let sp = l.slash_speed;
        Self::frame(d, l, c.pos, 1.0);
        // the shear line: floor dust dragged up the blade's lower half and left hanging in its wake
        e.sheet.vel = (d.f * (sp * 0.35)).with_y(0.6);
        e.sheet.pos = d.tip;
        e.sheet.end = d.tip.lerp(c.pos, 0.8);
        e.sheet.size_scale = l.slash_size;
        fx.pool.rate(&mut e.sheet, 260.0 * l.dust, dt);
        e.sheet.pos = c.pos;
        e.sheet.end = d.top;
        e.sheet.size_scale = 0.6 * l.slash_size;
        fx.pool.rate(&mut e.sheet, 50.0 * l.dust, dt);
        // shimmer left along the whole edge
        e.wake.vel = d.f * (sp * 0.15);
        e.wake.pos = d.tip;
        e.wake.end = d.top;
        e.wake.size_scale = 0.45 * l.slash_size;
        fx.pool.rate(&mut e.wake, 70.0 * l.refraction, dt);
        if d.tip.y < 0.2 {
            // the lower tip scores the floor: a rooster tail of dust and chips, a cut in the ground
            e.tail.pos = d.tip.with_y(0.06);
            e.tail.vel = (d.f * (sp * 0.12) - d.sd * (1.6 * d.sign)).with_y(2.2);
            e.tail.size_scale = 0.9 * l.slash_size;
            fx.pool.rate(&mut e.tail, 220.0 * l.dust, dt);
            e.kick.pos = d.tip.with_y(0.08);
            e.kick.vel = (d.f * (sp * 0.05) + d.sd * (1.4 * d.sign)).with_y(0.8);
            e.kick.size_scale = l.slash_size;
            fx.pool.rate(&mut e.kick, 140.0 * l.dust, dt);
            e.chip.pos = e.tail.pos;
            e.chip.vel = (d.f * (sp * 0.2)).with_y(3.6);
            e.chip.size_scale = 0.5 + fx.rand();
            fx.pool.rate(&mut e.chip, 70.0 * l.debris, dt);
            if !d.scratching {
                d.scratching = true;
                d.last_tip = d.tip;
            } else if d.last_tip.distance_squared(d.tip) > 0.49 {
                Self::scratch_to(fx, c, d, l);
            }
        }
        // shear through targets
        let targets = fx.targets;
        for (i, t) in targets.iter().enumerate().take(32) {
            if d.mask & (1 << i) != 0 {
                continue;
            }
            if Vec2::new(t.pos.x - c.pos.x, t.pos.z - c.pos.z).length() < 0.7 {
                d.mask |= 1 << i;
                let at = t.pos;
                e.tail.pos = at.with_y(0.7);
                e.tail.vel = d.f * 4.0;
                e.tail.size_scale = l.slash_size;
                fx.pool.burst(&e.tail, 50.0 * l.dust);
                e.chip.pos = at.with_y(0.8);
                e.chip.vel = (d.f * 6.0).with_y(2.0);
                e.chip.size_scale = 0.8;
                fx.pool.burst(&e.chip, 18.0 * l.debris);
                e.burst.pos = at.with_y(c.pos.y);
                e.burst.vel = d.f * 5.0;
                fx.pool.burst(&e.burst, 30.0 * l.streaks);
                fx.shocks.spawn(Shock { pos: at.with_y(0.9), radius0: 0.1, radius1: 1.6 * l.slash_size, duration: 0.3, thickness: 0.4, distortion: 0.06 * l.refraction, intensity: 0.0, ..default() });
                fx.shake += 0.2;
                if !fx.reduced {
                    fx.hitstop.start(0.03);
                }
            }
        }
    }
}

impl Spell for Wind {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        apply_colors(fx, &l, d);
        let cyclone = c.form == "Cyclone";
        match phase {
            CastPhase::Charge => {
                self.release_all(fx, d);
                d.e = Some(self.e.clone());
                c.durations.charge = if cyclone { 0.9 } else { 0.35 };
                c.durations.impact = if cyclone { 0.3 } else { 0.15 };
                c.durations.linger = if cyclone { l.duration } else { 1.0 };
                c.durations.sustain = 8.0;
                d.age = 0.0;
                d.env = 0.0;
                d.s = 0.0;
                d.mask = 0;
                d.travelled = 0.0;
                d.scratching = false;
                d.spin = 0.0;
                d.rise = 0.0;
                d.scour_t = 0.0;
                d.scour_on = false;
                d.stain_t = 0.0;
                d.fling_t = 0.0;
                d.seed_f = (c.seed % 997) as f32 / 997.0;
                d.sign = if c.seed & 1 == 1 { 1.0 } else { -1.0 };
                let flat = Vec3::new(c.to.x - c.from.x, 0.0, c.to.z - c.from.z);
                d.dist = flat.length();
                d.f = if d.dist < 1e-3 { Vec3::NEG_Z } else { flat / d.dist };
                d.sd = d.f.cross(Vec3::Y).normalize();
                let tl = l.tilt.to_radians();
                d.tr = Vec3::Y * tl.cos() + d.sd * (tl.sin() * d.sign);
                d.gather = Some(fx.pool.add_force(Force::Vortex { pos: c.from, axis: Vec3::Y, radius: 1.0, circulation: 0.0, lift: 0.0, inflow: 0.0, height: 1.0 }));
                let ribs = fx.trails.ribbons(self.ribs);
                for slot in d.swirl.iter_mut() {
                    *slot = ribs.acquire();
                }
                if !cyclone {
                    for slot in d.blades.iter_mut() {
                        *slot = ribs.acquire();
                    }
                    d.blade = fx.trails.ribbons(self.cores).acquire();
                } else {
                    // where the funnel will touch down: a little in front of the caster
                    let lead = (d.dist * 0.3).min(2.0);
                    d.start = Vec3::new(c.from.x + d.f.x * lead, 0.0, c.from.z + d.f.z * lead);
                    d.end = Vec3::new(c.to.x, 0.0, c.to.z);
                    d.base = d.start;
                    d.vol = self.acquire_vol();
                }
                d.light = fx.lights.acquire();
                if let Some(li) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    li.range = if cyclone { 5.0 } else { 6.0 };
                    li.intensity = 0.0;
                    li.color = air_color(&l);
                }
            }
            CastPhase::Release => {
                if let Some(g) = d.gather.take() {
                    fx.pool.remove_force(g);
                }
                let ribs = fx.trails.ribbons(self.ribs);
                for slot in d.swirl.iter_mut() {
                    if let Some(i) = slot.take() {
                        ribs.release(i);
                    }
                }
                d.age = 0.0;
                fx.shake += 0.12;
                let Some(e) = d.e.as_mut() else { return };
                if cyclone {
                    if let Some(i) = d.light.take() {
                        fx.lights.release(i);
                    }
                    d.dist = d.start.distance(d.end);
                    d.base = d.start;
                    d.prev = d.start;
                    d.vel = Vec3::ZERO;
                    c.pos = d.start;
                    d.vortex = Some(fx.pool.add_force(Force::Vortex { pos: d.start, axis: Vec3::Y, radius: 1.0, circulation: 0.0, lift: 0.0, inflow: 0.0, height: 1.0 }));
                    for i in 0..NH {
                        d.hp[i] = [2.6 + 1.0 * fx.rand(), 0.35 + 0.25 * fx.rand(), 1.9 + 0.9 * fx.rand(), 5.5 + 2.0 * fx.rand(), (i as f32 + 0.3 * fx.rand()) * TAU / NH as f32];
                        d.helix[i] = fx.trails.ribbons(self.ribs).acquire();
                    }
                    // touchdown: the debris cloud erupts off the floor
                    let st = d.start;
                    e.skirt.pos = Vec3::new(st.x, 0.15, st.z);
                    e.skirt.radius = 1.4 * l.size;
                    e.skirt.size_scale = l.size;
                    fx.pool.burst(&e.skirt, 140.0 * l.dust);
                    e.chunk.pos = Vec3::new(st.x, 0.2, st.z);
                    e.chunk.radius = 0.8 * l.size;
                    e.chunk.vel = Vec3::new(0.0, 5.0, 0.0);
                    e.chunk.size_scale = 1.0;
                    fx.pool.burst(&e.chunk, 10.0 * l.debris);
                    e.grit.pos = Vec3::new(st.x, 0.1, st.z);
                    e.grit.vel = Vec3::new(0.0, 4.0, 0.0);
                    e.grit.size_scale = 0.35;
                    fx.pool.burst(&e.grit, 60.0 * l.debris);
                    fx.shocks.spawn(Shock { pos: Vec3::new(st.x, 0.05, st.z), radius0: 0.3, radius1: 4.5 * l.size, duration: 0.6, thickness: 0.6, distortion: 0.05 * l.refraction, ground: true, intensity: 0.0, ..default() });
                } else {
                    c.pos = c.from;
                    d.cy = 1.2 * l.slash_size * 1.2f32.sin() * l.tilt.to_radians().cos() - 0.06;
                    d.range = d.dist + 6.0;
                    // the throw: a pressure pulse off the caster, floor dust blown ahead
                    e.kick.pos = Vec3::new(c.from.x, 0.1, c.from.z);
                    e.kick.vel = (d.f * 6.0).with_y(0.6);
                    e.kick.size_scale = 1.2;
                    fx.pool.burst(&e.kick, 50.0 * l.dust);
                    e.burst.pos = c.from;
                    e.burst.vel = d.f * 9.0;
                    fx.pool.burst(&e.burst, 30.0 * l.streaks);
                    fx.shocks.spawn(Shock { pos: c.from, radius0: 0.2, radius1: 2.2, duration: 0.3, thickness: 0.5, distortion: 0.05 * l.refraction, intensity: 0.0, ..default() });
                    if !fx.reduced {
                        fx.punch.add(1.5, 0.08);
                    }
                }
            }
            CastPhase::Impact => {
                d.t_impact = 0.0;
                if cyclone {
                    let Some(e) = d.e.as_mut() else { return };
                    let b = d.base;
                    e.skirt.pos = Vec3::new(b.x, 0.15, b.z);
                    e.skirt.radius = 1.8 * l.size;
                    e.skirt.size_scale = l.size;
                    fx.pool.burst(&e.skirt, 160.0 * l.dust);
                    e.pebble.pos = Vec3::new(b.x, 0.05, b.z);
                    e.pebble.size_scale = 1.0;
                    fx.pool.burst(&e.pebble, 24.0 * l.debris);
                    fx.shocks.spawn(Shock { pos: Vec3::new(b.x, 0.05, b.z), radius0: 0.5, radius1: 5.5 * l.size, duration: 0.7, thickness: 0.7, distortion: 0.05 * l.refraction, ground: true, intensity: 0.0, ..default() });
                    fx.shake += 0.25;
                } else {
                    Self::frame(d, &l, c.pos, 1.0);
                    if d.scratching {
                        Self::scratch_to(fx, c, d, &l);
                    }
                    let Some(e) = d.e.as_mut() else { return };
                    // the blade bursts: the air it carried slams on, dust blooms
                    e.tail.pos = c.pos;
                    e.tail.vel = d.f * 5.0;
                    e.tail.size_scale = 1.3 * l.slash_size;
                    fx.pool.burst(&e.tail, 90.0 * l.dust);
                    e.kick.pos = d.tip.with_y(0.2);
                    e.kick.vel = Vec3::Y;
                    fx.pool.burst(&e.kick, 50.0 * l.dust);
                    e.burst.pos = c.pos;
                    e.burst.vel = d.f * 4.0;
                    fx.pool.burst(&e.burst, 50.0 * l.streaks);
                    fx.shocks.spawn(Shock { pos: c.pos, radius0: 0.2, radius1: 2.6 * l.slash_size, duration: 0.35, thickness: 0.5, distortion: 0.08 * l.refraction, intensity: 0.0, ..default() });
                    fx.shake += 0.18;
                }
            }
            CastPhase::Done => self.release_all(fx, d),
            _ => {}
        }
    }

    /// Its own flight for both forms: the funnel walks, the crescent skims the floor.
    fn travel(&self, s: &toml::Table, _fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) -> Option<bool> {
        let l = Look::read(s);
        d.age += dt;
        if c.form == "Cyclone" {
            d.s = (d.s + l.drift * dt / d.dist.max(0.1)).min(1.0);
            self.place_cyclone(c, d, &l, dt);
            return Some(d.s >= 1.0 || c.t > c.durations.sustain);
        }
        let step = l.slash_speed * dt;
        c.vel = d.f * l.slash_speed;
        c.pos += d.f * step;
        c.pos.y += (d.cy - c.pos.y) * (1.0 - (-dt * 14.0).exp());
        d.travelled += step;
        Some(d.travelled >= d.range || c.t > c.durations.sustain)
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let l = Look::read(s);
        let mut e = d.e.take().unwrap_or_else(|| self.e.clone());
        if c.phase == CastPhase::Charge {
            d.age += dt;
            self.charge(fx, c, d, &mut e, &l, dt);
        } else if c.form == "Cyclone" {
            if c.phase != CastPhase::Travel {
                d.age += dt;
                self.place_cyclone(c, d, &l, dt);
            }
            d.env = if c.phase == CastPhase::Linger { 1.0 - smooth(c.durations.linger - 1.3, c.durations.linger, c.t) } else { smooth(0.0, 0.8, d.age) };
            self.cyclone(fx, c, d, &mut e, &l, dt);
        } else if c.phase == CastPhase::Travel {
            let at = c.pos;
            self.blades(fx, c, d, &l, at, 1.0, 1.0);
            self.slash_fly(fx, c, d, &mut e, &l, dt);
            if let Some(li) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                li.pos = c.pos;
                li.intensity = 0.8;
            }
        } else {
            // the blade overshoots, spreads and thins out
            d.t_impact += dt;
            let t = d.t_impact;
            c.pos += d.f * (l.slash_speed * (-t * 7.0).exp() * dt);
            let at = c.pos;
            self.blades(fx, c, d, &l, at, 1.0 + 1.4 * t, (-t * 5.0).exp());
            if let Some(li) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                li.pos = c.pos;
                li.intensity = 0.8 * (-t * 6.0).exp();
            }
        }
        d.e = Some(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_funnel_flares_from_a_narrow_foot() {
        assert!((r_at(0.0) - 0.4).abs() < 1e-6);
        assert!((r_at(1.0) - 1.9).abs() < 1e-6);
        assert!(r_at(0.5) < r_at(0.9));
    }

    #[test]
    fn scaled_colours_follow_srgb() {
        let c = LinearRgba::from(Srgba::new(0.5, 0.25, 1.0, 1.0));
        let s = Srgba::from(srgb_scaled(c, 0.5));
        assert!((s.red - 0.25).abs() < 1e-3 && (s.blue - 0.5).abs() < 1e-3);
    }
}
