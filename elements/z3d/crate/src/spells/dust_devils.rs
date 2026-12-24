//! Dust Devils (wind): three small twisters spin up round the target and dance. Each is a point
//! vortex in the floor plane with its own circulation (1 : 0.8 : 0.62), so every devil is carried
//! round by the others' induced flow on top of a soft tether and a slow wander: they weave and
//! braid instead of orbiting rigidly. Each devil is a Rankine vortex in the pool's forces (every
//! loose particle is caught), a raymarched dust column (a capsule volume: dust in a wall round a
//! clear core, helical streaks wound up it, a squat skirt at the foot, the top flaring and
//! thinning), sunlit dust sheets peeling off it, a skirt of particles rolling at its foot, leaves,
//! grit and glints, and it scours a dark track into the floor as it goes.
//!
//! Anticipation: three whorls stir on the floor while the caster's focus gathers wind. Release:
//! the whorls shoot up into funnels. Climax: the tether tightens and the devils spiral into one
//! another over the target, each merge pumping the survivor up, until the merged column blows out
//! in a rolling dust ring with a shock through every particle. Aftermath: leaves rain down, the
//! dust settles, the braided tracks stay on the floor.
//!
//! Ported from Ultra Elements' dust-devils.js (MIT, see the pack's LICENSE-ultra-elements). Its
//! settings, presets, timings and particle kinds are in `dust-devils.spell.toml`.

use std::f32::consts::{PI, TAU};
use std::sync::Mutex;

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::trails::{RibbonSetId, RibbonsDesc};
use z3d_engine::vfx::volumes::{VolumeDesc, VolumeId, VolumeShape};
use z3d_engine::vfx::{Emitter, Force, ParticlePool, Shape};

use super::wind::srgb_scaled;
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

/// Devils.
const N: usize = 3;
/// Dust-sheet ribbons per devil.
const NH: usize = 5;
/// Column volumes (two live casts).
const NV: usize = 6;
/// Relative circulation (and size).
const GAM: [f32; N] = [1.0, 0.8, 0.62];
/// Funnel height at size 1 (m).
const H0: f32 = 5.2;
/// The longest merge spiral (s).
const MERGE: f32 = 1.6;
/// After the blow-out (s).
const TAIL: f32 = 1.6;

const PATH: &str = "embedded://z3d_pack_elements/spells/devils_ribbon.wesl";
const MEDIA: &str = "embedded://z3d_pack_elements/spells/devils_ribbon_media.wesl";
const DISTORT: &str = "embedded://z3d_pack_elements/spells/devils_ribbon_distort.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "devils_ribbon.wesl");
    embedded_asset!(app, "devils_ribbon_media.wesl");
    embedded_asset!(app, "devils_ribbon_distort.wesl");
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn back_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let c = 1.7;
    1.0 + (c + 1.0) * (x - 1.0).powi(3) + c * (x - 1.0).powi(2)
}

struct Look {
    size: f32,
    strength: f32,
    weave: f32,
    spread: f32,
    duration: f32,
    dust: f32,
    debris: f32,
    streaks: f32,
    grit: f32,
    refraction: f32,
    tracks: f32,
    sand: LinearRgba,
    air: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        Look {
            size: number(s, "size", 1.0),
            strength: number(s, "strength", 1.0),
            weave: number(s, "weave", 1.0),
            spread: number(s, "spread", 1.0),
            duration: number(s, "duration", 4.4),
            dust: number(s, "dust", 1.0),
            debris: number(s, "debris", 1.0),
            streaks: number(s, "streaks", 1.0),
            grit: number(s, "grit", 1.0),
            refraction: number(s, "refraction", 1.0),
            tracks: number(s, "tracks", 1.0),
            sand: colour(s, "sand", "#a28b6c"),
            air: colour(s, "air", "#fff1dc"),
        }
    }
}

#[derive(Clone)]
struct Emitters {
    gather: Emitter,
    gust: Emitter,
    dust: Emitter,
    skirt: Emitter,
    stir: Emitter,
    kick: Emitter,
    burst: Emitter,
    plume: Emitter,
    leaf: Emitter,
    leaf_burst: Emitter,
    pebble: Emitter,
    mote: Emitter,
    haze: Emitter,
}

impl Emitters {
    fn new(pool: &ParticlePool) -> Emitters {
        let kind = |name: &str| pool.kind(&format!("dust-devils.{name}")).unwrap_or(0);
        let e = |name: &str, shape, radius, spread, radial| Emitter::new(kind(name), shape, radius, spread, radial);
        Emitters {
            gather: e("streak", Shape::Shell, 1.5, 0.4, -3.5),
            gust: e("streak", Shape::Sphere, 0.3, 2.0, 5.0),
            dust: e("dust", Shape::Ring, 0.5, 0.35, 0.15),
            skirt: e("skirt", Shape::Ring, 0.9, 0.4, 1.1),
            stir: e("skirt", Shape::Disk, 0.8, 0.3, 0.4),
            kick: e("skirt", Shape::Sphere, 0.3, 1.2, 0.0),
            burst: e("burst", Shape::Ring, 0.8, 0.7, 6.5),
            plume: e("burst", Shape::Sphere, 0.7, 0.8, 0.0),
            leaf: e("leaf", Shape::Ring, 0.9, 0.9, -0.4),
            leaf_burst: e("leaf", Shape::Ring, 0.6, 1.6, 4.0),
            pebble: e("pebble", Shape::Ring, 0.6, 0.8, 0.0),
            mote: e("mote", Shape::Ring, 0.6, 0.6, 0.0),
            haze: e("haze", Shape::Ring, 0.5, 0.3, 0.0),
        }
    }
}

pub struct DustDevils {
    e: Emitters,
    ribs: RibbonSetId,
    vols: [VolumeId; NV],
    used: Mutex<[bool; NV]>,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> DustDevils {
    let ribs = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Dust devil sheets", PATH).max(48).segments(48).no_emission().media(MEDIA).distortion(DISTORT));
    let vols = std::array::from_fn(|i| {
        let mut desc = VolumeDesc::new(format!("Dust devil {}", i + 1), VolumeShape::Capsule, include_str!("devils_column.wesl"));
        desc.max_steps = 24;
        let id = fx.volumes.add(desc);
        let v = fx.volumes.get_mut(id);
        v.g = 0.4;
        v.shadow_tap = 0.5;
        id
    });
    DustDevils { e: Emitters::new(fx.pool), ribs, vols, used: Mutex::new([false; NV]) }
}

#[derive(Default, Clone)]
struct Devil {
    x: f32,
    z: f32,
    vx: f32,
    vz: f32,
    sx: f32,
    sz: f32,
    scale: f32,
    env: f32,
    fade: f32,
    boost: f32,
    spin: f32,
    ph: f32,
    absorbed: bool,
    force: Option<usize>,
    vol: Option<usize>,
    helix: [Option<usize>; NH],
    /// Per sheet: turns, foot radius, top radius, height, angle.
    hp: [[f32; 5]; NH],
    mx: f32,
    mz: f32,
    lx: f32,
    lz: f32,
    bx: f32,
    bz: f32,
}

#[derive(Default)]
pub struct Cast {
    e: Option<Emitters>,
    d: [Devil; N],
    cx: f32,
    cz: f32,
    /// Seconds since release.
    ll: f32,
    hit_t: f32,
    merging: bool,
    collapsed: bool,
    tc: f32,
    merge_at: f32,
    merged: Option<f32>,
    light: Option<usize>,
    shock: Option<usize>,
    shock_t: f32,
    shock_pos: Vec3,
    seed_f: f32,
    a0: f32,
    ph0: f32,
    contact: [f32; N * 3],
    sand: Vec3,
}

impl DustDevils {
    fn release_all(&self, fx: &mut Fx, st: &mut Cast) {
        for dv in st.d.iter_mut() {
            if let Some(i) = dv.vol.take() {
                self.used.lock().unwrap()[i] = false;
                fx.volumes.get_mut(self.vols[i]).visible = false;
            }
            let ribs = fx.trails.ribbons(self.ribs);
            for slot in dv.helix.iter_mut() {
                if let Some(i) = slot.take() {
                    ribs.release(i);
                }
            }
            if let Some(i) = dv.force.take() {
                fx.pool.remove_force(i);
            }
        }
        if let Some(i) = st.light.take() {
            fx.lights.release(i);
        }
        if let Some(i) = st.shock.take() {
            fx.pool.remove_force(i);
        }
    }
}

/// The braid: each devil's track circles the target while its radius swings in and out, 120
/// degrees apart, so the tracks cross over and under one another.
fn braid(st: &Cast, l: &Look, i: usize, ll: f32) -> (f32, f32) {
    let fi = i as f32;
    let r = 2.0 * l.spread * (1.0 + 0.45 * (1.6 * l.weave * ll + fi * TAU / N as f32 + st.ph0).sin());
    let a = st.a0 + 0.75 * l.weave * ll + fi * TAU / N as f32;
    (st.cx + a.cos() * r, st.cz + a.sin() * r)
}

/// The dance: the braid plus the point-vortex flow each devil induces on the others (passing
/// close, two swing round each other and are flung apart). Substepped; the tether tightens to
/// merge them at the end.
fn dance(st: &mut Cast, l: &Look, dt: f32) {
    let steps = (dt * 90.0).ceil().max(1.0) as usize;
    let h = dt / steps as f32;
    let mk = if st.merging { smooth(0.0, 0.8, st.ll - st.merge_at) } else { 0.0 };
    let k = 1.6 + 2.4 * mk;
    let lag = 1.0 - (-h * (3.0 + 3.0 * mk)).exp();
    let delta2 = 0.3;
    for n in 0..steps {
        let ll = st.ll - dt + (n + 1) as f32 * h;
        for i in 0..N {
            if st.d[i].absorbed {
                continue;
            }
            let (ax, az) = (st.d[i].x, st.d[i].z);
            let (mut ux, mut uz) = (0.0, 0.0);
            for (j, b) in st.d.iter().enumerate() {
                if j == i || b.absorbed {
                    continue;
                }
                let (dx, dz) = (ax - b.x, az - b.z);
                let g = 13.0 * l.strength * b.scale * b.env / (TAU * (dx * dx + dz * dz + delta2));
                ux += g * dz;
                uz -= g * dx;
            }
            // tether: the braid while dancing; merging, the others home on the biggest, which
            // spirals into the target
            let (bx, bz) = braid(st, l, i, ll);
            let mut tx = bx + (st.cx - bx) * mk;
            let mut tz = bz + (st.cz - bz) * mk;
            if i > 0 && mk > 0.0 {
                tx += (st.d[0].x - tx) * mk;
                tz += (st.d[0].z - tz) * mk;
            }
            ux -= k * (ax - tx);
            uz -= k * (az - tz);
            let sp = (ux * ux + uz * uz).sqrt();
            let cap = 6.0;
            if sp > cap {
                ux *= cap / sp;
                uz *= cap / sp;
            }
            let a = &mut st.d[i];
            a.vx += (ux - a.vx) * lag;
            a.vz += (uz - a.vz) * lag;
        }
        for a in st.d.iter_mut() {
            if !a.absorbed {
                a.x += a.vx * h;
                a.z += a.vz * h;
            }
        }
    }
}

impl DustDevils {
    /// Ribbons, force, emission and the floor's response for one devil. grow: height fraction.
    #[allow(clippy::too_many_arguments)]
    fn devil_frame(&self, fx: &mut Fx, c: &CastCtx, st: &mut Cast, e: &mut Emitters, l: &Look, i: usize, dt: f32, grow: f32, unwind: f32, charging: bool) {
        let (ll, seed_f, sand) = (st.ll, st.seed_f, st.sand);
        let dv = &mut st.d[i];
        let en = dv.env * dv.fade;
        let s = dv.scale * (1.0 + dv.boost);
        let hh = H0 * s * grow;
        let sm = 1.0 - (-dt * 3.0).exp();
        dv.sx += (dv.vx - dv.sx) * sm;
        dv.sz += (dv.vz - dv.sz) * sm;
        dv.spin += dt * 3.4 * l.strength / s.sqrt() * (0.4 + 0.6 * en) * (1.0 + 2.0 * dv.boost);
        // the top lags the walk and sways; the middle bends across it
        dv.lx = -dv.sx * 0.45 * s + (ll * 1.1 + dv.ph * 3.0).sin() * 0.3 * s;
        dv.lz = -dv.sz * 0.45 * s + (ll * 0.9 + dv.ph * 2.0).cos() * 0.3 * s;
        dv.bx = (ll * 1.7 + dv.ph).sin() * 0.28 * s;
        dv.bz = (ll * 1.4 + dv.ph * 1.3).cos() * 0.28 * s;
        if let Some(f) = dv.force {
            fx.pool.set_force(
                f,
                Force::Vortex {
                    pos: Vec3::new(dv.x, 0.0, dv.z),
                    axis: Vec3::Y,
                    radius: 0.45 * s,
                    circulation: 13.0 * s * l.strength * en,
                    lift: 3.6 * l.strength * en,
                    inflow: 0.6 * l.strength * en,
                    height: hh.max(1.0) * 1.05,
                },
            );
        }
        let on = if en > 0.01 { 1.0 } else { 0.0 };
        if let Some(vi) = dv.vol {
            let rt = 0.78 * s * unwind;
            let ra = (1.9 * rt).max(2.25 * rt) + 0.5 * dv.lx.hypot(dv.lz) + dv.bx.hypot(dv.bz) + 0.1;
            let v = fx.volumes.get_mut(self.vols[vi]);
            v.params[0] = Vec4::new(dv.x, dv.z, hh.max(0.3), seed_f * 5.0 + i as f32 * 0.37);
            v.params[1] = Vec4::new(dv.lx, dv.lz, dv.bx, dv.bz);
            v.params[2] = Vec4::new(0.24 * s * unwind, rt, -dv.spin, 1.6 * en * l.dust);
            v.params[3] = sand.extend(0.0);
            v.position = Vec3::new(dv.x + 0.5 * dv.lx, 0.5 * hh, dv.z + 0.5 * dv.lz);
            v.scale = Vec3::new(ra, 0.5 * hh + 0.3, ra);
            v.visible = on > 0.0;
        }
        let ribs = fx.trails.ribbons(self.ribs);
        for (j, slot) in dv.helix.iter().enumerate() {
            let Some(r) = slot.and_then(|s| ribs.get_mut(s)) else { continue };
            let hp = dv.hp[j];
            r.p0 = Vec4::new(dv.x, 0.03 * l.refraction, dv.z, hp[4] / TAU + seed_f + i as f32 * 0.31);
            r.p1 = Vec4::new(hh * hp[3], hp[1] * s * unwind, hp[2] * s * unwind, -hp[0]);
            r.p2 = Vec4::new(hp[4] - dv.spin * (0.85 + 0.1 * hp[0]), dv.lx, dv.lz, 0.5 * s);
            r.p3 = Vec4::new(dv.bx, dv.bz, 1.15, 0.38 * en * l.dust);
            r.color = LinearRgba::rgb(l.sand.red, l.sand.green, l.sand.blue);
            r.intensity = on;
        }
        if en < 0.02 {
            return;
        }
        // what the wind carries
        if charging {
            e.stir.pos = Vec3::new(dv.x, 0.1, dv.z);
            e.stir.radius = 0.7 * s;
            e.stir.size_scale = 0.5 * s;
            e.stir.vel = Vec3::new(0.0, 0.3, 0.0);
            fx.pool.rate(&mut e.stir, 170.0 * l.dust * en, dt);
            e.leaf.pos = Vec3::new(dv.x, 0.15, dv.z);
            e.leaf.radius = 0.8 * s;
            e.leaf.vel = Vec3::new(0.0, 1.6, 0.0);
            fx.pool.rate(&mut e.leaf, 30.0 * l.debris * en, dt);
            return;
        }
        let hn = fx.rand().powf(1.3);
        let bend = (PI * hn).sin();
        e.dust.pos = Vec3::new(dv.x + dv.lx * hn * hn + dv.bx * bend, hn * hh, dv.z + dv.lz * hn * hn + dv.bz * bend);
        e.dust.radius = (0.25 + 0.6 * hn.powf(1.35)) * s;
        e.dust.size_scale = s * (0.45 + 0.5 * hn);
        e.dust.vel = Vec3::new(dv.sx * 0.3, 0.9, dv.sz * 0.3);
        fx.pool.rate(&mut e.dust, 90.0 * l.dust * en, dt);
        e.skirt.pos = Vec3::new(dv.x, 0.12, dv.z);
        e.skirt.radius = 0.75 * s;
        e.skirt.size_scale = s;
        e.skirt.vel = Vec3::new(dv.sx * 0.4, 0.25, dv.sz * 0.4);
        fx.pool.rate(&mut e.skirt, 100.0 * l.dust * en, dt);
        e.mote.pos = Vec3::new(dv.x, 0.3 + 1.2 * fx.rand() * s, dv.z);
        e.mote.radius = 0.6 * s;
        e.mote.vel = Vec3::new(0.0, 1.4, 0.0);
        fx.pool.rate(&mut e.mote, 70.0 * l.grit * en, dt);
        e.leaf.pos = Vec3::new(dv.x, 0.2, dv.z);
        e.leaf.radius = 0.9 * s;
        e.leaf.vel = Vec3::new(0.0, 2.6, 0.0);
        fx.pool.rate(&mut e.leaf, 7.0 * l.debris * en, dt);
        e.pebble.pos = Vec3::new(dv.x, 0.15, dv.z);
        e.pebble.radius = 0.55 * s;
        e.pebble.vel = Vec3::new(0.0, 3.8, 0.0);
        fx.pool.rate(&mut e.pebble, 9.0 * l.debris * en, dt);
        let hz = 0.15 + 0.6 * fx.rand();
        e.haze.pos = Vec3::new(dv.x + dv.lx * hz * hz, hz * hh, dv.z + dv.lz * hz * hz);
        e.haze.radius = 0.5 * s;
        e.haze.size_scale = 0.5 * s;
        e.haze.vel = Vec3::new(0.0, 0.8, 0.0);
        fx.pool.rate(&mut e.haze, 6.0 * l.refraction * en, dt);
        // a dark scoured track behind it
        let (mdx, mdz) = (dv.x - dv.mx, dv.z - dv.mz);
        if mdx * mdx + mdz * mdz > 0.36 && l.tracks > 0.0 && en > 0.4 {
            fx.ground.splat(Splat {
                x: dv.mx,
                z: dv.mz,
                x2: dv.x,
                z2: dv.z,
                width: 0.26 * s,
                radius: 0.26 * s,
                char: 0.45 * l.tracks * en,
                pattern: Pattern::Line,
                seed: ((c.seed as f32 + i as f32 * 17.0 + (ll * 10.0).floor()) % 100.0),
                ..default()
            });
            dv.mx = dv.x;
            dv.mz = dv.z;
        }
    }

    /// Targets caught by a devil: first contact kicks dust off them.
    fn buffet(st: &mut Cast, fx: &mut Fx, e: &mut Emitters, l: &Look, dt: f32) {
        st.hit_t -= dt;
        for k in st.contact.iter_mut() {
            *k = (*k - dt).max(0.0);
        }
        if st.hit_t > 0.0 {
            return;
        }
        st.hit_t = 0.15;
        let targets = fx.targets;
        for i in 0..N {
            let dv = &st.d[i];
            let en = dv.env * dv.fade;
            let s = dv.scale * (1.0 + dv.boost);
            let r = 1.3 * s;
            if en < 0.2 {
                continue;
            }
            for (m, t) in targets.iter().enumerate().take(3) {
                let (dx, dz) = (t.pos.x - dv.x, t.pos.z - dv.z);
                if dx.hypot(dz) > r {
                    continue;
                }
                if st.contact[i * 3 + m] <= 0.0 {
                    st.contact[i * 3 + m] = 1.2;
                    e.kick.pos = Vec3::new(t.pos.x, 0.5, t.pos.z);
                    e.kick.vel = Vec3::new(dz * 1.5, 1.2, -dx * 1.5);
                    e.kick.size_scale = 0.8;
                    fx.pool.burst(&e.kick, 40.0 * l.dust);
                }
            }
        }
    }

    fn blow_out(st: &mut Cast, fx: &mut Fx, c: &mut CastCtx, e: &mut Emitters, l: &Look) {
        let s0 = &st.d[0];
        let s = s0.scale * (1.0 + s0.boost);
        let (x, z) = (s0.x, s0.z);
        st.collapsed = true;
        st.tc = st.ll;
        for dv in st.d.iter_mut().skip(1) {
            dv.absorbed = true;
            dv.fade = 0.0;
            if let Some(f) = dv.force.take() {
                fx.pool.remove_force(f);
            }
        }
        e.burst.pos = Vec3::new(x, 0.3, z);
        e.burst.radius = 0.9 * s;
        e.burst.radial = 6.5 * l.size.sqrt();
        e.burst.size_scale = 1.1 * s;
        e.burst.vel = Vec3::new(0.0, 0.5, 0.0);
        fx.pool.burst(&e.burst, 300.0 * l.dust);
        e.burst.radial = 3.0 * l.size.sqrt();
        e.burst.spread = 1.4;
        fx.pool.burst(&e.burst, 140.0 * l.dust);
        e.burst.spread = 0.7;
        e.plume.pos = Vec3::new(x, 2.2 * s, z);
        e.plume.radius = 1.0 * s;
        e.plume.size_scale = s;
        e.plume.vel = Vec3::new(0.0, 1.6, 0.0);
        fx.pool.burst(&e.plume, 110.0 * l.dust);
        e.leaf_burst.pos = Vec3::new(x, 0.6, z);
        e.leaf_burst.vel = Vec3::new(0.0, 5.5, 0.0);
        fx.pool.burst(&e.leaf_burst, 70.0 * l.debris);
        e.pebble.pos = Vec3::new(x, 0.2, z);
        e.pebble.radius = 0.8;
        e.pebble.vel = Vec3::new(0.0, 4.5, 0.0);
        fx.pool.burst(&e.pebble, 40.0 * l.debris);
        e.gust.pos = Vec3::new(x, 1.2, z);
        e.gust.vel = Vec3::Y;
        fx.pool.burst(&e.gust, 220.0 * l.streaks);
        fx.shocks.spawn(Shock { pos: Vec3::new(x, 0.05, z), radius0: 0.4, radius1: 6.5 * s, duration: 0.7, thickness: 0.8, distortion: 0.06 * l.refraction, ground: true, intensity: 0.0, ..default() });
        fx.shocks.spawn(Shock { pos: Vec3::new(x, 1.4, z), radius0: 0.4, radius1: 3.5 * s, duration: 0.4, thickness: 0.6, distortion: 0.035 * l.refraction, ground: false, intensity: 0.0, ..default() });
        if l.tracks > 0.0 {
            fx.ground.splat(Splat { x, z, radius: 2.4 * s, width: 0.55 * s, char: 0.4 * l.tracks, pattern: Pattern::Ring, seed: (c.seed % 97) as f32, ..default() });
        }
        st.shock_pos = Vec3::new(x, 0.8, z);
        st.shock = Some(fx.pool.add_force(Force::Shell { pos: st.shock_pos, radius: 0.3, width: 1.2, strength: 45.0 * l.strength }));
        st.shock_t = 0.0;
        fx.shake += 0.32;
        if !fx.reduced {
            fx.punch.add(1.6, 0.1);
            fx.hitstop.start(0.035);
        }
        c.durations.linger = c.durations.linger.min(c.t + TAIL);
    }
}

impl Spell for DustDevils {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, st: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        // the sand colour for the kinds and the columns
        let hi = srgb_scaled(l.sand, 1.1);
        for k in ["dust-devils.dust", "dust-devils.skirt", "dust-devils.burst"] {
            if let Some(id) = fx.pool.kind(k) {
                fx.pool.set_colors(id, l.sand, hi);
            }
        }
        st.sand = Vec3::new(l.sand.red, l.sand.green, l.sand.blue);
        match phase {
            CastPhase::Charge => {
                self.release_all(fx, st);
                st.e = Some(self.e.clone());
                st.ll = 0.0;
                st.hit_t = 0.0;
                st.merging = false;
                st.collapsed = false;
                st.shock_t = 0.0;
                st.merged = None;
                st.seed_f = (c.seed % 997) as f32 / 997.0;
                st.contact = [0.0; N * 3];
                st.merge_at = l.duration;
                c.durations.linger = l.duration + MERGE + TAIL - c.durations.impact;
                // centred on the target
                st.cx = c.to.x;
                st.cz = c.to.z;
                st.a0 = (c.to.z - c.from.z).atan2(c.to.x - c.from.x) + PI / 2.0 + fx.rand() * 0.6;
                st.ph0 = fx.rand() * TAU;
                for i in 0..N {
                    let (x, z) = braid(st, &l, i, 0.0);
                    let (spin, ph) = (fx.rand() * TAU, fx.rand() * TAU);
                    let mut hp = [[0.0; 5]; NH];
                    for (j, h) in hp.iter_mut().enumerate() {
                        *h = [2.0 + 1.0 * fx.rand(), 0.22 + 0.1 * fx.rand(), 0.8 + 0.35 * fx.rand(), 0.82 + 0.22 * fx.rand(), (j as f32 + 0.35 * fx.rand()) * TAU / NH as f32];
                    }
                    let ribs = fx.trails.ribbons(self.ribs);
                    let helix = std::array::from_fn(|_| ribs.acquire());
                    let force = Some(fx.pool.add_force(Force::Vortex { pos: Vec3::new(x, 0.0, z), axis: Vec3::Y, radius: 0.5, circulation: 0.0, lift: 0.0, inflow: 0.0, height: 1.0 }));
                    let vol = {
                        let mut used = self.used.lock().unwrap();
                        let free = used.iter().position(|u| !u);
                        if let Some(k) = free {
                            used[k] = true;
                        }
                        free
                    };
                    st.d[i] = Devil { x, z, mx: x, mz: z, scale: l.size * GAM[i], fade: 1.0, spin, ph, force, vol, helix, hp, ..default() };
                }
                st.light = fx.lights.acquire();
                if let Some(li) = st.light.and_then(|i| fx.lights.get_mut(i)) {
                    li.range = 5.0;
                    li.intensity = 0.0;
                    let (a, b) = (l.air, l.sand);
                    li.color = LinearRgba::rgb(a.red + (b.red - a.red) * 0.4, a.green + (b.green - a.green) * 0.4, a.blue + (b.blue - a.blue) * 0.4);
                }
            }
            CastPhase::Release => {
                if let Some(i) = st.light.take() {
                    fx.lights.release(i);
                }
                fx.shake += 0.12;
                let Some(e) = st.e.as_mut() else { return };
                e.gust.pos = c.from;
                let flat = Vec3::new(c.to.x - c.from.x, 0.0, c.to.z - c.from.z);
                e.gust.vel = flat.normalize_or_zero() * 7.0;
                fx.pool.burst(&e.gust, 120.0 * l.streaks);
                for dv in st.d.iter() {
                    let s = dv.scale;
                    e.skirt.pos = Vec3::new(dv.x, 0.12, dv.z);
                    e.skirt.radius = 0.7 * s;
                    e.skirt.size_scale = s;
                    e.skirt.vel = Vec3::new(0.0, 0.6, 0.0);
                    fx.pool.burst(&e.skirt, 70.0 * l.dust);
                    e.leaf_burst.pos = Vec3::new(dv.x, 0.3, dv.z);
                    e.leaf_burst.vel = Vec3::new(0.0, 3.5, 0.0);
                    fx.pool.burst(&e.leaf_burst, 8.0 * l.debris);
                    fx.shocks.spawn(Shock { pos: Vec3::new(dv.x, 0.05, dv.z), radius0: 0.2, radius1: 3.2 * s, duration: 0.5, thickness: 0.5, distortion: 0.04 * l.refraction, ground: true, intensity: 0.0, ..default() });
                }
            }
            CastPhase::Done => self.release_all(fx, st),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, st: &mut Cast, dt: f32) {
        let l = Look::read(s);
        let mut e = st.e.take().unwrap_or_else(|| self.e.clone());
        if c.phase == CastPhase::Charge {
            // the focus gathers wind; three whorls stir on the floor
            let k = (c.t / c.durations.charge).min(1.0);
            e.gather.pos = c.from;
            fx.pool.rate(&mut e.gather, 520.0 * l.streaks * (0.3 + 0.7 * k), dt);
            if let Some(li) = st.light.and_then(|i| fx.lights.get_mut(i)) {
                li.pos = c.from;
                li.intensity = 3.0 * k;
            }
            for i in 0..N {
                st.d[i].env = 0.25 + 0.45 * k;
                self.devil_frame(fx, c, st, &mut e, &l, i, dt, 0.12 + 0.16 * k, 1.25 - 0.25 * k, true);
            }
            st.e = Some(e);
            return;
        }
        st.ll += dt;
        let ll = st.ll;
        if !st.merging && ll >= st.merge_at {
            st.merging = true;
        }
        if !st.collapsed {
            dance(st, &l, dt);
        }
        // merging: a devil that reaches the biggest is swallowed and pumps it up
        if st.merging && !st.collapsed {
            let mut left = 0;
            for i in 1..N {
                if st.d[i].absorbed {
                    continue;
                }
                let (s0x, s0z, s0scale) = (st.d[0].x, st.d[0].z, st.d[0].scale);
                let dv = &mut st.d[i];
                if dv.fade < 1.0 {
                    dv.fade = (dv.fade - dt / 0.3).max(0.0);
                } else if (dv.x - s0x).hypot(dv.z - s0z) < 0.5 * (dv.scale + s0scale) {
                    dv.fade -= 1e-3;
                    st.d[0].boost += 0.2;
                    e.kick.pos = Vec3::new(s0x, 0.6, s0z);
                    e.kick.vel = Vec3::new(0.0, 2.0, 0.0);
                    e.kick.size_scale = 1.2 * s0scale;
                    fx.pool.burst(&e.kick, 70.0 * l.dust);
                    fx.shake += 0.08;
                }
                let dv = &mut st.d[i];
                if dv.fade <= 0.0 {
                    dv.absorbed = true;
                    if let Some(f) = dv.force.take() {
                        fx.pool.remove_force(f);
                    }
                } else {
                    left += 1;
                }
            }
            // all swallowed: the merged devil stands a beat at full height, then blows out
            if left == 0 && st.merged.is_none() {
                st.merged = Some(ll);
            }
            if st.merged.is_some_and(|m| ll > m + 0.5) || ll > st.merge_at + MERGE {
                Self::blow_out(st, fx, c, &mut e, &l);
            }
        }
        // envelopes: spin up after release; the survivor unwinds after the blow-out
        let up = smooth(0.0, 0.6, ll);
        let grow = 0.28 + 0.72 * back_out(ll / 0.55);
        for i in 0..N {
            if st.d[i].absorbed && i > 0 {
                st.d[i].env = 0.0;
                self.devil_frame(fx, c, st, &mut e, &l, i, dt, grow, 1.0, false);
                continue;
            }
            let (mut g, mut unwind) = (grow, 1.0);
            if st.collapsed {
                let x = smooth(0.0, 0.9, ll - st.tc);
                st.d[i].env = 1.0 - x;
                unwind = 1.0 + 1.3 * x;
                g = grow * (1.0 + 0.25 * x);
            } else {
                st.d[i].env = 0.55 + 0.45 * up;
            }
            st.d[i].boost = st.d[i].boost.min(0.5);
            self.devil_frame(fx, c, st, &mut e, &l, i, dt, g, unwind, false);
        }
        Self::buffet(st, fx, &mut e, &l, dt);
        // the blow-out's shock shell runs out through every loose particle
        if let Some(f) = st.shock {
            st.shock_t += dt;
            let x = st.shock_t / 0.7;
            if x >= 1.0 {
                fx.pool.remove_force(f);
                st.shock = None;
            } else {
                fx.pool.set_force(f, Force::Shell { pos: st.shock_pos, radius: 0.3 + 7.0 * x.sqrt(), width: 1.2, strength: 45.0 * l.strength * (1.0 - x) });
            }
        }
        st.e = Some(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look::read(&toml::Table::new())
    }

    #[test]
    fn the_braid_keeps_the_devils_apart_and_round_the_target() {
        let st = Cast { cx: 1.0, cz: -2.0, ..default() };
        let l = look();
        let p: Vec<(f32, f32)> = (0..N).map(|i| braid(&st, &l, i, 0.7)).collect();
        for (i, a) in p.iter().enumerate() {
            let r = (a.0 - 1.0).hypot(a.1 + 2.0);
            assert!(r > 0.9 && r < 3.0, "devil {i} at radius {r}");
            for b in &p[i + 1..] {
                assert!((a.0 - b.0).hypot(a.1 - b.1) > 0.5);
            }
        }
    }

    #[test]
    fn devils_dance_without_flying_off_and_merge_on_the_biggest() {
        let l = look();
        let mut st = Cast { cx: 0.0, cz: 0.0, merge_at: 2.0, ..default() };
        for i in 0..N {
            let (x, z) = braid(&st, &l, i, 0.0);
            st.d[i] = Devil { x, z, scale: GAM[i], env: 1.0, fade: 1.0, ..default() };
        }
        let dt = 1.0 / 60.0;
        for _ in 0..240 {
            st.ll += dt;
            st.merging = st.ll >= st.merge_at;
            dance(&mut st, &l, dt);
        }
        for dv in &st.d {
            assert!(dv.x.hypot(dv.z) < 4.0, "a devil wandered to {}, {}", dv.x, dv.z);
        }
        // merged after 4 s: the others home on the biggest
        let d1 = (st.d[1].x - st.d[0].x).hypot(st.d[1].z - st.d[0].z);
        assert!(d1 < 1.5, "devil 2 is {d1} m from the biggest");
    }

    #[test]
    fn back_out_overshoots_then_settles() {
        assert!(back_out(0.0).abs() < 1e-6);
        assert!(back_out(0.7) > 1.0);
        assert!((back_out(1.0) - 1.0).abs() < 1e-6);
    }
}
