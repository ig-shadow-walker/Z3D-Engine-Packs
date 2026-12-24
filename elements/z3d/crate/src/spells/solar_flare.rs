//! Solar Flare (the light element's hero spell), ported from Ultra Elements' light/solar-flare.js
//! (MIT, see the pack's LICENSE-ultra-elements). References: SDO/AIA 171 and 304 movies of
//! active-region flares and prominence eruptions, Hinode SOT granulation.
//!
//! A miniature sun ignites in front of a holy sigil at the focus: motes pour in, it swells,
//! breathes in, and launches. In flight it is a ray-traced photosphere (boiling granulation, plage,
//! filaments, spots, limb darkening) inside a spicule rim and a faint corona; bundles of fine
//! plasma strands arch off its limb, brighten and drain. It sheds a plasma wake and lights the
//! floor as it passes. On impact the sun bursts and the flare erupts, as in the standard (CSHKP)
//! flare picture: the prominence (a twisted flux rope) lifts off and accelerates away; beneath it
//! an arcade of post-flare loops forms along the polarity line, one after another, hot and
//! white-gold, then cooling, coronal rain dripping off their tops; two flare ribbons burn on the
//! floor under the footpoints and spread apart; footpoints spit sparks, a shock runs out, then an
//! updraft lifts motes through it.
//!
//! Settings, presets, timings and particle kinds: solar-flare.spell.toml.

use std::sync::Mutex;

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::sigils::{SigilId, SigilStyle};
use z3d_engine::vfx::trails::{RibbonSetId, RibbonsDesc};
use z3d_engine::vfx::volumes::{VolumeDesc, VolumeId, VolumeShape};
use z3d_engine::vfx::{Emitter, Force, Shape};

use super::star::{StarLook, Stars};
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const MAX_SUNS: usize = 3;
/// Surface loops on the star, strands per loop.
const SURF: usize = 4;
const SS: usize = 5;
/// Arcade loops, strands per arcade loop (1 haze + 9 threads), flux-rope strands.
const ARC: usize = 9;
const AS: usize = 10;
const RS: usize = 20;
/// The flux rope's loop index.
const ROPE: usize = ARC;
const NL: usize = ARC + 1;
const MAXSTR: usize = ARC * AS + RS;
const LOOP: &str = "embedded://z3d_pack_elements/spells/solar_loop.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "solar_loop.wesl");
}

fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn ease_out_back(x: f32) -> f32 {
    1.0 + 2.70158 * (x - 1.0).powi(3) + 1.70158 * (x - 1.0).powi(2)
}

fn lerp(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    a * (1.0 - t) + b * t
}

/// The settings, read from the file (with the cast's preset).
struct Look {
    size: f32,
    speed: f32,
    intensity: f32,
    pulse: f32,
    loops: f32,
    flare: f32,
    granules: f32,
    corona: f32,
    sparks: f32,
    glow: f32,
    haze: f32,
    core: LinearRgba,
    glow_col: LinearRgba,
    loop_col: LinearRgba,
    light_col: LinearRgba,
    prom_col: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        let core = colour(s, "core", "#ffd27a");
        let glow_col = colour(s, "color", "#ff560c");
        Look {
            size: number(s, "size", 1.0),
            speed: number(s, "speed", 8.0),
            intensity: number(s, "intensity", 1.0),
            pulse: number(s, "pulse", 1.0),
            loops: number(s, "loops", 1.0),
            flare: number(s, "flare", 1.0),
            granules: number(s, "granules", 8.0),
            corona: number(s, "corona", 1.0),
            sparks: number(s, "sparks", 1.0),
            glow: number(s, "glow", 1.0),
            haze: number(s, "haze", 1.0),
            core,
            glow_col,
            loop_col: lerp(glow_col, core, 0.45),
            light_col: lerp(glow_col, core, 0.5),
            prom_col: lerp(glow_col, core, 0.2),
        }
    }
}

/// The spell's emitters (each cast works on its own copy, which keeps its rates' fractions).
#[derive(Clone)]
struct Emitters {
    gather: Emitter,
    motes: Emitter,
    spark: Emitter,
    foot_spark: Emitter,
    plasma: Emitter,
    ember: Emitter,
    rain: Emitter,
}

/// What Solar Flare sets up once: emitters, star impostors, burst volumes and the loop ribbons.
pub struct SolarFlare {
    emitters: Emitters,
    stars: Stars,
    bursts: [VolumeId; MAX_SUNS],
    burst_busy: Mutex<[bool; MAX_SUNS]>,
    loops: RibbonSetId,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> SolarFlare {
    let kind = |name: &str| fx.pool.kind(&format!("solar-flare.{name}")).unwrap_or(0);
    let mut gather = Emitter::new(kind("mote"), Shape::Shell, 1.6, 0.2, -2.8);
    // the original's emitter life (0.32 s): the motes die as they arrive
    gather.life_scale = 0.32 / 2.5;
    let emitters = Emitters {
        gather,
        motes: Emitter::new(kind("mote"), Shape::Disk, 1.5, 0.6, 0.0),
        spark: Emitter::new(kind("spark"), Shape::Sphere, 0.25, 3.0, 5.0),
        foot_spark: Emitter::new(kind("spark"), Shape::Sphere, 0.08, 2.2, 2.5),
        plasma: Emitter::new(kind("plasma"), Shape::Shell, 0.4, 0.5, 0.3),
        ember: Emitter::new(kind("ember"), Shape::Disk, 1.2, 0.6, 0.0),
        rain: Emitter::new(kind("rain"), Shape::Sphere, 0.05, 0.3, 0.0),
    };
    let stars = Stars::new(fx.shapes, "Solar Flare", MAX_SUNS);
    let bursts = std::array::from_fn(|i| {
        let mut desc = VolumeDesc::new(format!("Solar Flare burst {i}"), VolumeShape::Sphere, include_str!("solar_burst.volume.wesl"));
        desc.max_steps = 16;
        fx.volumes.add(desc)
    });
    let loops = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Solar Flare loops", LOOP).max(224).segments(40).emission(LOOP));
    SolarFlare { emitters, stars, bursts, burst_busy: Mutex::new([false; MAX_SUNS]), loops }
}

/// What one cast keeps between frames.
pub struct Cast {
    em: Option<Emitters>,
    star: Option<usize>,
    burst: Option<usize>,
    light: Option<usize>,
    sigil: Option<SigilId>,
    force: Option<usize>,
    /// The force is the shock shell (else the updraft).
    force_shell: bool,
    rib: [Option<usize>; 2],
    strands: Vec<Option<usize>>,
    sl: [usize; MAXSTR],
    ss: [f32; MAXSTR],
    la: [Vec3; SURF],
    lb: [Vec3; SURF],
    lt0: [f32; SURF],
    llife: [f32; SURF],
    lh: [f32; SURF],
    fa: [Vec3; NL],
    fb: [Vec3; NL],
    fu: [Vec3; NL],
    fh: [f32; NL],
    fw: [f32; NL],
    fdelay: [f32; NL],
    g: Vec3,
    p: Vec3,
    q: Vec3,
    r0: f32,
    dist: f32,
    total: f32,
    ph: f32,
    pulse: f32,
    splat_t: f32,
    frame: u32,
    age: f32,
    shock_r: f32,
    rot: f32,
    rib_t: f32,
    flash: f32,
    star_seed: f32,
}

impl Default for Cast {
    fn default() -> Self {
        Cast {
            em: None,
            star: None,
            burst: None,
            light: None,
            sigil: None,
            force: None,
            force_shell: false,
            rib: [None; 2],
            strands: Vec::new(),
            sl: [0; MAXSTR],
            ss: [0.0; MAXSTR],
            la: [Vec3::ZERO; SURF],
            lb: [Vec3::ZERO; SURF],
            lt0: [-99.0; SURF],
            llife: [1.0; SURF],
            lh: [0.0; SURF],
            fa: [Vec3::ZERO; NL],
            fb: [Vec3::ZERO; NL],
            fu: [Vec3::Y; NL],
            fh: [0.0; NL],
            fw: [0.0; NL],
            fdelay: [0.0; NL],
            g: Vec3::ZERO,
            p: Vec3::NEG_Z,
            q: Vec3::X,
            r0: 0.5,
            dist: 0.0,
            total: 1.0,
            ph: 0.0,
            pulse: 0.0,
            splat_t: 0.0,
            frame: 0,
            age: 0.0,
            shock_r: 0.0,
            rot: 0.0,
            rib_t: 0.0,
            flash: 0.0,
            star_seed: 0.0,
        }
    }
}

impl SolarFlare {
    fn place_star(&self, fx: &mut Fx, d: &Cast, pos: Vec3, r: f32, i: f32, l: &Look) {
        let Some(s) = d.star else { return };
        let look = StarLook {
            a: pos.extend(r),
            b: Vec4::new(l.granules, 0.3, d.pulse * l.pulse * 0.35, i),
            c: Vec4::new(0.9 * l.corona, 2.6, 0.3, 0.06 * l.haze),
            d: Vec4::new(d.star_seed, 0.66, 0.5, 0.0),
            core: l.core,
            limb: l.glow_col,
        };
        self.stars.place(fx.shapes, s, &look);
    }

    fn drop_star(&self, fx: &mut Fx, d: &mut Cast) {
        if let Some(s) = d.star.take() {
            self.stars.release(fx.shapes, s);
        }
    }

    fn drop_burst(&self, fx: &mut Fx, d: &mut Cast) {
        if let Some(b) = d.burst.take() {
            fx.volumes.get_mut(self.bursts[b]).visible = false;
            self.burst_busy.lock().unwrap()[b] = false;
        }
    }

    fn drop_strands(&self, fx: &mut Fx, d: &mut Cast) {
        let set = fx.trails.ribbons(self.loops);
        for h in d.strands.drain(..).flatten() {
            set.release(h);
        }
    }

    fn take_strands(&self, fx: &mut Fx, d: &mut Cast, n: usize) {
        self.drop_strands(fx, d);
        for k in 0..n {
            let Some(h) = fx.trails.ribbons(self.loops).acquire() else { break };
            if let Some(r) = fx.trails.ribbons(self.loops).get_mut(h) {
                r.intensity = 0.0;
            }
            d.strands.push(Some(h));
            d.ss[k] = fx.rand();
        }
    }
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut z3d_engine::vfx::EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

/// The star's slow flicker: brightenings every half second or so, never a strobe.
fn pulse_clock(c: &CastCtx, d: &mut Cast) {
    let t = 0.55;
    let n = (c.age / t).floor();
    let tp = c.age - n * t;
    d.pulse = if tp < 0.08 { tp / 0.08 } else { (-(tp - 0.08) / 0.2).exp() };
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, heat: f32, char: f32, glow: f32, pattern: Pattern, seed: u32) {
    fx.ground.splat(Splat { x, z, radius, heat, char, glow, pattern, seed: (seed % 100) as f32, ..default() });
}

/// A surface loop in the star's turning frame, biased to the limb so it reads in silhouette.
fn spawn_loop(fx: &mut Fx, c: &CastCtx, d: &mut Cast, i: usize) {
    let z = 2.0 * fx.rand() - 1.0;
    let az = fx.rand() * std::f32::consts::TAU;
    let s = (1.0 - z * z).sqrt();
    let mut m = Vec3::new(s * az.cos(), z, s * az.sin());
    let v = (c.pos - fx.camera).normalize_or_zero();
    m = (m - v * (v.dot(m) * 0.7)).normalize_or(Vec3::Y);
    // world -> star frame
    let a = 0.3 * fx.time;
    let (sa, ca) = a.sin_cos();
    m = Vec3::new(ca * m.x - sa * m.z, m.y, sa * m.x + ca * m.z);
    let mut e = Vec3::new(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).cross(m);
    if e.length_squared() < 1e-6 {
        e = Vec3::X.cross(m);
    }
    e = e.normalize_or(Vec3::X);
    let ang = 0.14 + 0.22 * fx.rand();
    d.la[i] = m * ang.cos() - e * ang.sin();
    d.lb[i] = m * ang.cos() + e * ang.sin();
    d.lt0[i] = c.age;
    d.llife[i] = 0.8 + 0.7 * fx.rand();
    d.lh[i] = 0.3 + 0.5 * fx.rand();
}

impl SolarFlare {
    fn surface_loops(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, l: &Look, r: f32, gate: f32) {
        let a = 0.3 * fx.time;
        let (sa, ca) = a.sin_cos();
        let center = c.pos;
        for i in 0..SURF {
            let mut x = (c.age - d.lt0[i]) / d.llife[i];
            if !(0.0..1.0).contains(&x) {
                spawn_loop(fx, c, d, i);
                x = 0.0;
            }
            // rises, holds while it brightens and drains, sags a little as it fades
            let h = d.lh[i] * (1.0 - (1.0 - (x / 0.3).min(1.0)).powi(3)) * (1.0 - 0.2 * sstep(0.6, 1.0, x));
            let vis = sstep(0.0, 0.18, x) * (1.0 - sstep(0.65, 1.0, x));
            let heat = 1.0 - sstep(0.2, 0.9, x);
            // star frame -> world (the inverse of the shader's spin)
            let (pa, pb) = (d.la[i], d.lb[i]);
            let wa = Vec3::new(ca * pa.x + sa * pa.z, pa.y, -sa * pa.x + ca * pa.z);
            let wb = Vec3::new(ca * pb.x + sa * pb.z, pb.y, -sa * pb.x + ca * pb.z);
            let mid = wa + wb;
            let sag = r * (1.0 - 0.5 * mid.length());
            let mid = mid.normalize_or(Vec3::Y);
            for s in 0..SS {
                let Some(Some(hd)) = d.strands.get(i * SS + s).copied() else { continue };
                let seed = d.ss[i * SS + s];
                let Some(rb) = fx.trails.ribbons(self.loops).get_mut(hd) else { continue };
                rb.p0 = (center + wa * r).extend(0.014 * r);
                rb.p1 = (center + wb * r).extend(sag + h * r);
                rb.p2 = mid.extend(0.07 * r);
                rb.p3 = Vec4::new(seed, 0.6, 0.35, heat);
                rb.color = lerp(l.glow_col, l.core, heat);
                rb.intensity = 5.0 * l.loops * l.intensity * vis * gate * (0.75 + 0.25 * (c.age * (5.0 + s as f32) + s as f32 * 2.1).sin());
            }
        }
    }
}

impl Spell for SolarFlare {
    type Cast = Cast;

    fn travel(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) -> Option<bool> {
        let l = Look::read(s);
        d.dist += l.speed * dt;
        let prev = c.pos;
        c.pos = c.from + c.dir * d.dist.min(d.total) + Vec3::Y * ((c.t * 5.3 + d.ph).sin() * 0.06 * d.dist.min(1.0));
        if dt > 0.0 {
            c.vel = (c.pos - prev) / dt;
        }
        c.travelled = d.dist;
        let near_target = fx.targets.iter().any(|t| {
            let flat = Vec2::new(c.pos.x - t.pos.x, c.pos.z - t.pos.z).length();
            flat < 0.35 + 0.8 * d.r0 && c.pos.y < t.top + 0.8 * d.r0
        });
        Some(d.dist >= d.total || (d.dist > 1.0 && (c.pos.y < 0.8 * d.r0 || near_target)) || c.t > 10.0)
    }

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        match phase {
            CastPhase::Charge => {
                self.release_all(fx, d);
                *d = Cast { em: Some(self.emitters.clone()), ..Cast::default() };
                d.r0 = 0.5 * l.size;
                d.total = c.from.distance(c.to);
                d.ph = fx.rand() * std::f32::consts::TAU;
                d.rot = (c.seed % 628) as f32 / 100.0;
                d.star_seed = (c.seed % 97) as f32 * 0.173;
                d.star = self.stars.acquire();
                self.place_star(fx, d, c.from, 0.0, 0.0, &l);
                d.light = fx.lights.acquire();
                if let Some(li) = light(fx, d.light) {
                    li.range = 7.0;
                    li.intensity = 0.0;
                    li.shadows = true;
                    li.color = l.light_col;
                    li.pos = c.from;
                }
                d.sigil = fx.sigils.acquire(SigilStyle::Holy);
                if let Some(sg) = d.sigil.and_then(|id| fx.sigils.get_mut(id)) {
                    sg.pos = c.from + c.dir * 0.05;
                    sg.normal = c.dir;
                    sg.radius = 0.95 * l.size;
                    sg.seed = (c.seed % 1000) as f32;
                    sg.rotation = d.rot;
                    sg.color = l.loop_col;
                    sg.reveal = 0.0;
                    sg.intensity = 0.0;
                }
                self.take_strands(fx, d, SURF * SS);
            }
            CastPhase::Release => {
                d.flash = d.flash.max(0.08 * l.intensity);
                fx.shake += 0.15;
                if let Some(em) = d.em.as_mut() {
                    em.spark.pos = c.from;
                    em.spark.radius = d.r0;
                    em.spark.vel = c.dir * 4.0;
                    fx.pool.burst(&em.spark, 120.0 * l.sparks);
                }
            }
            CastPhase::Impact => self.slam(fx, c, d, &l),
            CastPhase::Done => self.release_all(fx, d),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let l = Look::read(s);
        let i = l.intensity;
        d.frame += 1;
        d.rot += dt * if c.phase == CastPhase::Charge { 1.4 } else { 3.0 };
        d.flash *= (-dt * 7.0).exp();
        fx.flash.level += d.flash;
        if let Some(sg) = d.sigil.and_then(|id| fx.sigils.get_mut(id)) {
            sg.rotation = d.rot;
        }
        let Some(mut em) = d.em.take() else { return };
        match c.phase {
            CastPhase::Charge => {
                let k = c.t / c.durations.charge;
                // ignite, swell with an overshoot, then breathe in before the launch
                let r = d.r0 * ease_out_back(sstep(0.12, 0.72, k)) * (1.0 - 0.12 * sstep(0.82, 1.0, k)) * (1.0 + 0.03 * (c.age * 31.0).sin() * k);
                pulse_clock(c, d);
                d.pulse *= sstep(0.4, 0.8, k);
                self.place_star(fx, d, c.from, r, (2.0 + 3.0 * k) * i, &l);
                self.surface_loops(fx, c, d, &l, r, sstep(0.4, 0.85, k));
                em.gather.pos = c.from;
                fx.pool.rate(&mut em.gather, 700.0 * (1.0 - k) * l.sparks, dt);
                if let Some(li) = light(fx, d.light) {
                    li.pos = c.from;
                    li.intensity = 16.0 * k * k * i;
                }
                if let Some(sg) = d.sigil.and_then(|id| fx.sigils.get_mut(id)) {
                    sg.reveal = sstep(0.0, 0.8, k);
                    sg.intensity = (1.0 + 2.5 * k) * i;
                }
            }
            CastPhase::Travel => {
                pulse_clock(c, d);
                let r = d.r0 * (0.88 + 0.12 * ease_out_back((c.t / 0.18).min(1.0))) * (1.0 + 0.03 * d.pulse * l.pulse);
                self.place_star(fx, d, c.pos, r, 4.0 * i, &l);
                self.surface_loops(fx, c, d, &l, r, 1.0);
                // a wake of plasma shed behind it, not a halo round it
                em.plasma.pos = c.pos;
                em.plasma.radius = r * 0.9;
                em.plasma.vel = c.vel * 0.45;
                fx.pool.rate(&mut em.plasma, 70.0 * l.sparks, dt);
                em.spark.pos = c.pos;
                em.spark.radius = r * 0.8;
                em.spark.vel = c.vel * 0.3;
                fx.pool.rate(&mut em.spark, 18.0 * l.sparks * (1.0 + 2.0 * d.pulse), dt);
                if let Some(li) = light(fx, d.light) {
                    li.pos = c.pos;
                    li.range = 9.0;
                    li.intensity = (18.0 + 8.0 * d.pulse * l.pulse) * i;
                }
                // the sigil unwinds behind the launch
                if let Some(id) = d.sigil {
                    let x = c.t / 0.5;
                    if let Some(sg) = fx.sigils.get_mut(id) {
                        sg.reveal = 1.0 - sstep(0.0, 1.0, x);
                        sg.intensity = 3.0 * i * (1.0 - x);
                    }
                    if x >= 1.0 {
                        fx.sigils.release(id);
                        d.sigil = None;
                    }
                }
                // the floor glows under the sun as it passes
                d.splat_t -= dt;
                if d.splat_t <= 0.0 && c.pos.y < 3.2 {
                    d.splat_t = 0.1;
                    splat(fx, c.pos.x, c.pos.z, 0.75 * l.size, 0.08, 0.0, 0.35 * l.glow * (1.0 - c.pos.y / 3.2), Pattern::Radial, c.seed.wrapping_add(d.frame));
                }
                let reach = 1.6 * l.size;
                let hits: Vec<(Entity, f32)> = fx.targets.iter().map(|t| (t.entity, Vec2::new(t.pos.x - c.pos.x, t.pos.z - c.pos.z).length())).filter(|(_, dist)| *dist < reach).collect();
                for (e, dist) in hits {
                    fx.mark(e, |st| st.burn = st.burn.max(0.35 * (1.0 - dist / reach)));
                }
            }
            CastPhase::Impact | CastPhase::Linger => self.aftermath(fx, c, d, &mut em, &l, dt),
            _ => {}
        }
        d.em = Some(em);
    }
}

impl SolarFlare {
    fn release_all(&self, fx: &mut Fx, d: &mut Cast) {
        self.drop_star(fx, d);
        self.drop_burst(fx, d);
        self.drop_strands(fx, d);
        for slot in [d.light.take(), d.rib[0].take(), d.rib[1].take()].into_iter().flatten() {
            fx.lights.release(slot);
        }
        if let Some(id) = d.sigil.take() {
            fx.sigils.release(id);
        }
        if let Some(f) = d.force.take() {
            fx.pool.remove_force(f);
        }
    }

    /// The sun lands: the burst, the eruption and the arcade, the shock, the world's response.
    fn slam(&self, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, l: &Look) {
        let i = l.intensity;
        let fl = l.flare * l.size;
        let pos = c.pos;
        d.g = Vec3::new(pos.x, 0.0, pos.z);
        d.age = 0.0;
        d.rib_t = 0.0;
        let g = d.g;
        d.flash = d.flash.max(0.35 * i);
        fx.shake += 0.5;
        if !fx.reduced {
            fx.punch.add(2.5, 0.08);
            fx.hitstop.start(0.06);
        }
        // the polarity line runs along the flight; the arcade's loops span across it
        let mut p = Vec3::new(c.dir.x, 0.0, c.dir.z);
        if p.length_squared() < 1e-6 {
            p = Vec3::NEG_Z;
        }
        d.p = p.normalize();
        d.q = Vec3::new(-d.p.z, 0.0, d.p.x);
        layout(fx, d, fl);
        self.take_strands(fx, d, MAXSTR);
        for k in 0..d.strands.len() {
            d.sl[k] = if k < ARC * AS { k / AS } else { ROPE };
        }
        // each arcade thread's place across its flux tube, stratified core -> rim (strand 0: haze)
        for k in 0..d.strands.len().min(ARC * AS) {
            if k % AS != 0 {
                d.ss[k] = ((k % AS - 1) as f32 + fx.rand()) / (AS - 1) as f32;
            }
        }
        // the sun bursts
        d.burst = {
            let mut busy = self.burst_busy.lock().unwrap();
            busy.iter().position(|b| !b).inspect(|&b| busy[b] = true)
        };
        if let Some(b) = d.burst {
            let v = fx.volumes.get_mut(self.bursts[b]);
            v.visible = true;
            v.position = pos;
            v.scale = Vec3::splat(0.4);
            v.params[0] = Vec4::new(0.35, 0.0, 0.0, 0.0);
            v.params[1] = pos.extend(0.0);
            v.floor = None;
        }
        if let Some(em) = d.em.as_mut() {
            em.spark.pos = pos;
            em.spark.radius = 0.3;
            em.spark.vel = Vec3::new(0.0, 2.0, 0.0);
            fx.pool.burst(&em.spark, 30.0 * l.sparks);
            em.plasma.pos = pos;
            em.plasma.radius = 0.5;
            em.plasma.vel = Vec3::new(0.0, 1.5, 0.0);
            em.plasma.radial = 2.5;
            fx.pool.burst(&em.plasma, 160.0 * l.sparks);
            em.plasma.radial = 0.3;
            em.motes.pos = g + Vec3::Y * 0.05;
            em.motes.radius = 1.6 * fl;
            em.motes.vel = Vec3::new(0.0, 3.0, 0.0);
            em.motes.spread = 1.4;
            fx.pool.burst(&em.motes, 90.0 * l.sparks);
            em.motes.spread = 0.6;
        }
        fx.shocks.spawn(Shock { pos: g + Vec3::Y * 0.02, radius0: 0.5, radius1: 7.0 * fl, duration: 0.7, thickness: 0.7, distortion: 0.04 * l.haze, color: l.glow_col, intensity: 0.25 * i, ground: true });
        fx.shocks.spawn(Shock { pos, radius0: 0.3, radius1: 4.5 * fl, duration: 0.45, thickness: 0.9, distortion: 0.09 * l.haze, color: l.glow_col, intensity: 0.0, ground: false });
        // the floor: a scorched, glowing kernel where it landed
        splat(fx, g.x, g.z, 1.2 * fl, 0.9, 0.35, 0.0, Pattern::Noise, c.seed);
        splat(fx, g.x, g.z, 0.9 * fl, 0.0, 0.0, 1.6 * l.glow, Pattern::Radial, c.seed.wrapping_add(2));
        fx.impacts.add(ImpactKind::Holy, g + Vec3::Y * 0.8, 3.2 * fl, 1.3 * l.glow, 4.0, Some(l.light_col));
        fx.impacts.add(ImpactKind::Scorch, g, 1.6 * fl, 0.6, 6.0, Some(l.glow_col));
        d.shock_r = 0.3;
        d.force = Some(fx.pool.add_force(Force::Shell { pos, radius: 0.3, width: 1.2, strength: 60.0 * l.flare }));
        d.force_shell = true;
        if let Some(li) = light(fx, d.light) {
            li.range = 12.0 * fl.sqrt();
            li.pos = g + Vec3::Y * 1.4;
        }
        // the two flare ribbons light the arena from the floor (point lights)
        for rib in d.rib.iter_mut() {
            *rib = fx.lights.acquire();
            if let Some(li) = light(fx, *rib) {
                li.range = 6.0 * fl.sqrt();
                li.intensity = 0.0;
                li.shadows = false;
                li.color = l.light_col;
            }
        }
        let reach = 3.2 * fl;
        let hits: Vec<(Entity, f32)> = fx.targets.iter().map(|t| (t.entity, Vec2::new(t.pos.x - pos.x, t.pos.z - pos.z).length())).filter(|(_, dist)| *dist <= reach).collect();
        for (e, dist) in hits {
            fx.mark(e, |st| st.burn = st.burn.max(1.0 - dist / reach + 0.3));
        }
    }

    /// Impact and linger: the burst, the eruption, the arcade.
    fn aftermath(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, em: &mut Emitters, l: &Look, dt: f32) {
        let i = l.intensity;
        d.age += dt;
        let tt = d.age;
        let lx = if c.phase == CastPhase::Linger { c.t / c.durations.linger } else { 0.0 };
        if d.star.is_some() {
            let r = d.r0 * (1.0 + 0.5 * sstep(0.0, 0.04, tt)) * (1.0 - sstep(0.03, 0.14, tt));
            self.place_star(fx, d, c.pos, r, 6.0 * i * (1.0 + 3.0 * sstep(0.0, 0.05, tt)), l);
            if r <= 1e-3 {
                self.drop_star(fx, d);
            }
        }
        if let Some(b) = d.burst {
            if tt > 0.6 {
                self.drop_burst(fx, d);
            } else {
                let fl = l.flare * l.size;
                let r = 0.3 + 0.65 * fl * (1.0 - (-tt * 9.0).exp());
                let v = fx.volumes.get_mut(self.bursts[b]);
                v.position = c.pos;
                v.scale = Vec3::splat(r * 1.02);
                v.params[0] = Vec4::new(r, tt, 1.5 * i * (1.0 - sstep(0.08, 0.45, tt)), (c.seed % 89) as f32 * 0.37);
                v.params[1] = c.pos.extend(0.0);
                v.params[2] = l.core.to_vec4();
                v.params[3] = l.glow_col.to_vec4();
            }
        }
        self.flare(fx, c, d, em, l, tt, lx, dt);
        let g = d.g;
        let fl = l.flare * l.size;
        // the shock shell runs out and lets go, then the handle becomes an updraft over the arcade
        if let Some(f) = d.force {
            if d.force_shell {
                d.shock_r += dt * 14.0;
                fx.pool.set_force(f, Force::Shell { pos: c.pos, radius: d.shock_r, width: 1.2, strength: 60.0 * l.flare * (1.0 - d.shock_r / 8.0).max(0.0) });
                if d.shock_r > 8.0 {
                    d.force_shell = false;
                }
            }
            if !d.force_shell {
                fx.pool.set_force(f, Force::Vortex { pos: g, axis: Vec3::Y, radius: 1.1 * fl, circulation: 3.0, lift: 2.4 * (1.0 - lx), inflow: 0.6, height: 4.0 * fl });
            }
        }
        if let Some(li) = light(fx, d.light) {
            li.pos = g + Vec3::Y * (1.4 * fl + 1.5 * sstep(0.0, 1.2, tt));
            let flick = 0.85 + 0.15 * (c.age * 29.0 + c.seed as f32).sin() * (c.age * 11.3).sin();
            li.intensity = (100.0 * (-tt / 0.14).exp() + 34.0 * (1.0 - lx).powf(1.5) * flick) * i;
        }
        if lx < 0.8 {
            em.motes.pos = g + Vec3::Y * 0.05;
            em.motes.radius = 1.4 * fl;
            em.motes.vel = Vec3::new(0.0, 1.4, 0.0);
            fx.pool.rate(&mut em.motes, 60.0 * l.sparks * (1.0 - lx), dt);
            em.ember.pos = g + Vec3::Y * 0.1;
            em.ember.radius = 1.2 * fl;
            em.ember.vel = Vec3::new(0.0, 1.2, 0.0);
            fx.pool.rate(&mut em.ember, 60.0 * l.sparks * (1.0 - lx), dt);
        }
        let hits: Vec<Entity> = fx.targets.iter().filter(|t| Vec2::new(t.pos.x - g.x, t.pos.z - g.z).length() < 2.0 * fl).map(|t| t.entity).collect();
        for e in hits {
            fx.mark(e, |st| st.burn = st.burn.max(0.6 * (1.0 - lx)));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn flare(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, em: &mut Emitters, l: &Look, tt: f32, lx: f32, dt: f32) {
        let fl = l.flare * l.size;
        let fade = 1.0 - sstep(0.55, 1.0, lx);
        let i = l.intensity;
        let xr = tt / 1.5; // the eruption's clock
        let hot = l.core;
        for k in 0..d.strands.len() {
            let Some(h) = d.strands[k] else { continue };
            let j = d.sl[k];
            let sd = d.ss[k];
            let (a, b, uv) = (d.fa[j], d.fb[j], d.fu[j]);
            let Some(rb) = fx.trails.ribbons(self.loops).get_mut(h) else { continue };
            if j == ROPE {
                // lifts off, swells, accelerates away and fades: a twisted prominence
                let hgt = fl * (0.6 + 7.5 * xr.min(1.3).powf(1.8));
                rb.p0 = a.extend(0.06 * fl * (1.0 + xr) * (1.4 - 0.8 * sd));
                rb.p1 = b.extend(hgt);
                rb.p2 = uv.extend(fl * (0.18 + 0.5 * xr));
                rb.p3 = Vec4::new(sd, 1.6, 0.55, 0.55);
                rb.color = lerp(l.prom_col, l.core, 0.6 * (1.0 - sd * sd));
                rb.intensity = 1.3 * (1.0 - 0.5 * sd * sd) * l.loops * i * sstep(0.0, 0.08, tt) * (1.0 - sstep(0.4, 0.9, xr)) * (0.7 + 0.3 * (tt * 9.0 + sd * 20.0).sin());
                continue;
            }
            // an arcade loop: a bundle of fine threads braided round its flux tube and a faint haze
            // strand; it forms, rises, burns golden-white, then cools and drains
            let x = tt - d.fdelay[j];
            let g = ease_out_back((x / 0.45).clamp(0.0, 1.0));
            let on = sstep(0.0, 0.1, x);
            let heat = 1.0 - sstep(0.8, 2.6, x);
            let haze = k % AS == 0;
            rb.p0 = a.extend(if haze { 0.42 } else { 0.009 + 0.016 * (1.0 - sd) } * fl);
            rb.p1 = b.extend(d.fh[j] * g * (1.0 + 0.06 * lx));
            rb.p2 = uv.extend(if haze { 0.0 } else { d.fw[j] * (1.0 + 0.5 * lx) });
            rb.p3 = Vec4::new(sd, if k % 7 == 3 { -1.0 } else { 1.0 } * (0.7 + 0.9 * ((k as f32 * 0.618) % 1.0)), 0.25, heat);
            rb.color = lerp(l.glow_col, hot, heat * (1.0 - 0.8 * sd * sd));
            rb.intensity = if haze { 3.0 } else { 0.75 * (1.0 - 0.75 * sd * sd) } * l.loops * i * on * fade * (1.0 + 1.5 * (-x.max(0.0) / 0.2).exp()) * (0.75 + 0.25 * (tt * (3.0 + 4.0 * sd) + k as f32 * 1.7).sin());
        }
        // the ribbons: burning lines on the floor under the footpoints, spreading apart
        let (g, pv, qv) = (d.g, d.p, d.q);
        let w = fl * (0.45 + 0.55 * sstep(0.1, 2.6, tt));
        let lr = 1.6 * fl;
        for (r, slot) in d.rib.into_iter().enumerate() {
            let sgn = if r == 1 { 1.0 } else { -1.0 };
            if let Some(li) = light(fx, slot) {
                li.pos = g + qv * (sgn * w) + Vec3::Y * 0.5;
                li.intensity = 18.0 * i * l.glow * sstep(0.05, 0.3, tt) * (1.0 - sstep(0.35, 0.95, lx)) * (0.85 + 0.15 * (tt * 13.0 + r as f32 * 2.0).sin());
            }
        }
        d.rib_t -= dt;
        if d.rib_t <= 0.0 && lx < 0.6 {
            d.rib_t = 0.12;
            // each ribbon burns in ragged, wandering kernels (a few short dashes along it)
            for r in 0..2 {
                let sgn = if r == 1 { 1.0 } else { -1.0 };
                let u0 = (fx.rand() - 0.65) * 2.0 * lr;
                let len = (0.25 + 0.5 * fx.rand()) * lr;
                let q0 = sgn * w + 0.12 * fl * (fx.rand() - 0.5);
                let q1 = sgn * w + 0.12 * fl * (fx.rand() - 0.5);
                let a = g + pv * u0 + qv * q0;
                let b = g + pv * (u0 + len) + qv * q1;
                let glow = (0.5 + 0.9 * fx.rand()) * l.glow * (1.0 - lx);
                let width = (0.05 + 0.07 * fx.rand()) * fl;
                let seed = c.seed.wrapping_add(40 + r as u32 + (d.frame & 31));
                fx.ground.splat(Splat { x: a.x, z: a.z, x2: b.x, z2: b.z, radius: 0.3, heat: 0.12, char: 0.04, glow, pattern: Pattern::Line, seed: (seed % 100) as f32, width, ..default() });
            }
        }
        if lx < 0.6 {
            // footpoint kernels spit sparks, two feet a frame
            for s in 0..2 {
                let f = ((d.frame * 2 + s) % (ARC as u32 * 2)) as usize;
                let j = f >> 1;
                if tt < d.fdelay[j] {
                    continue;
                }
                let foot = if f & 1 == 1 { d.fb[j] } else { d.fa[j] };
                em.foot_spark.pos = Vec3::new(foot.x, d.g.y + 0.05, foot.z);
                em.foot_spark.vel = Vec3::new(0.0, 2.2, 0.0);
                fx.pool.rate(&mut em.foot_spark, 160.0 * l.sparks * (1.0 - lx / 0.6), dt);
            }
        }
        if tt > 0.6 && lx < 0.85 && !d.strands.is_empty() {
            // coronal rain: drips from near the top of a cooling arcade loop
            let k = ((fx.rand() * d.strands.len().min(ARC * AS) as f32) as usize).min(d.strands.len() - 1);
            let t = 0.3 + 0.4 * fx.rand();
            if let Some(h) = d.strands[k]
                && tt > d.fdelay[d.sl[k]] + 0.5
                && let Some(rb) = fx.trails.ribbons(self.loops).get_mut(h)
            {
                em.rain.pos = loop_point(rb.p0, rb.p1, rb.p2, rb.p3, t);
                em.rain.vel = Vec3::new(0.0, -0.5, 0.0);
                fx.pool.rate(&mut em.rain, 110.0 * l.loops * (1.0 - lx), dt);
            }
        }
    }
}

/// The loop path's centreline without the strand offset (for coronal rain), as the shader's.
pub fn loop_point(p0: Vec4, p1: Vec4, p2: Vec4, p3: Vec4, t: f32) -> Vec3 {
    let s = (std::f32::consts::PI * t).sin();
    let lift = s.max(0.0).powf(0.6);
    let k = t + p3.z * (t - 0.5) * lift;
    p0.truncate() + (p1.truncate() - p0.truncate()) * k + p2.truncate() * (p1.w * lift)
}

/// Feet, apex direction, height, tube radius and onset of every loop (the arcade by order of
/// formation, then the flux rope).
fn layout(fx: &mut Fx, d: &mut Cast, fl: f32) {
    let (g, pv, qv) = (d.g, d.p, d.q);
    // a packed row of loops leaning one way out of their planes, each with its own height, span
    // and a little in-plane asymmetry; they form one after another along the row
    let lean = 0.2 + 0.25 * fx.rand();
    for j in 0..ARC {
        let u = j as f32 / (ARC - 1) as f32;
        let along = (u - 0.5) * 2.8 * fl + 0.06 * fl * (fx.rand() - 0.5);
        let w = fl * (0.4 + 0.14 * fx.rand() + 0.1 * u);
        let sh = 0.18 * fl * (1.0 - u);
        d.fa[j] = g + pv * (along + sh) - qv * w;
        d.fb[j] = g + pv * (along - sh) + qv * w;
        d.fu[j] = (Vec3::Y + pv * (lean + 0.1 * (fx.rand() - 0.5)) + qv * (0.16 * (fx.rand() - 0.5))).normalize();
        d.fh[j] = fl * (0.9 + 0.3 * u + 0.45 * fx.rand());
        d.fw[j] = 0.06 * fl;
        d.fdelay[j] = 0.1 + 0.11 * j as f32;
    }
    // the flux rope: anchored at both ends of the line, lying along it above the arcade
    d.fa[ROPE] = g - pv * (2.1 * fl) + qv * (0.15 * fl);
    d.fb[ROPE] = g + pv * (2.1 * fl) - qv * (0.15 * fl);
    d.fu[ROPE] = (Vec3::Y + qv * 0.12).normalize();
    d.fdelay[ROPE] = 0.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loop_centreline_runs_foot_to_foot_over_its_apex() {
        let (a, b) = (Vec4::new(-1.0, 0.0, 0.0, 0.01), Vec4::new(1.0, 0.0, 0.0, 2.0));
        let up = Vec4::new(0.0, 1.0, 0.0, 0.1);
        let p3 = Vec4::new(0.3, 1.0, 0.0, 1.0);
        assert!(loop_point(a, b, up, p3, 0.0).distance(Vec3::new(-1.0, 0.0, 0.0)) < 1e-5);
        assert!(loop_point(a, b, up, p3, 1.0).distance(Vec3::new(1.0, 0.0, 0.0)) < 1e-3);
        let top = loop_point(a, b, up, p3, 0.5);
        assert!((top.y - 2.0).abs() < 1e-4 && top.x.abs() < 1e-4, "{top:?}");
    }

    #[test]
    fn the_overshoot_ends_where_it_should() {
        assert!(ease_out_back(0.0).abs() < 1e-5);
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-6);
        assert!(ease_out_back(0.7) > 1.0);
    }
}
