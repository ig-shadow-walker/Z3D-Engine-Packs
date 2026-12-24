//! Supernova (light + fire + void), ported from Ultra Elements' light/supernova.js (MIT, see the
//! pack's LICENSE-ultra-elements).
//!
//! Over the target a red giant is born: motes pour into a seed of light over a holy sigil and it
//! swells into a ray-traced star (giant convection cells, spots, deep limb darkening, a
//! streamered corona) shedding a stellar wind, then pulsates, faster and harder. It implodes: the
//! core falls in with an accelerating collapse and heats from red to white-blue, a contracting
//! distortion shell and an attractor pull the wind and void motes in, the sigil is dragged inwards,
//! the lights die, the gravitational lens bends the scene round it and for an instant it is a black
//! hole. Then it explodes, matched to high-speed explosion film: hitstop and a flash, a white-hot
//! fireball that boils into lobes and cools outside-in into sunlit soot as it climbs, a
//! condensation dome riding the shock front for a fraction of a second, a misty condensation ring
//! racing out, a refracting blast sphere, a dust skirt across the floor, blackbody ejecta arcing
//! down and scorching, sparks that bounce. In the smoke the remnant pulsar sweeps two searchlight
//! beams round. Targets are tainted by the pull and burnt as the front reaches them.
//!
//! Settings, presets, timings and particle kinds: supernova.spell.toml.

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

use super::star::{StarLook, Stars, quad};
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

/// Live supernovae at once (each holds a star, a fireball, a shell and four arcs).
const MAX_N: usize = 2;
/// The implosion's length (s) at the start of the impact phase; then the bang.
const TI: f32 = 0.55;
const SHELL: &str = "embedded://z3d_pack_elements/spells/supernova_shell.wesl";
const ARC: &str = "embedded://z3d_pack_elements/spells/supernova_arc.wesl";
const ARC_MEDIA: &str = "embedded://z3d_pack_elements/spells/supernova_arc_media.wesl";
const FIRE: LinearRgba = LinearRgba::rgb(1.0, 0.42, 0.13);

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "supernova_shell.wesl");
    embedded_asset!(app, "supernova_arc.wesl");
    embedded_asset!(app, "supernova_arc_media.wesl");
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
    intensity: f32,
    collapse: f32,
    blast: f32,
    fireball: f32,
    soot: f32,
    rays: f32,
    lensing: f32,
    pulsar: f32,
    sparks: f32,
    smoke: f32,
    granules: f32,
    star: LinearRgba,
    limb: LinearRgba,
    shock: LinearRgba,
    filament: LinearRgba,
    void: LinearRgba,
    giant_light: LinearRgba,
    core: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        let star = colour(s, "star", "#ffb468");
        let limb = colour(s, "limb", "#d42a08");
        let shock = colour(s, "shock", "#bfe9ff");
        let void = colour(s, "void", "#8a3dff");
        Look {
            size: number(s, "size", 1.0),
            intensity: number(s, "intensity", 1.0),
            collapse: number(s, "collapse", 1.0),
            blast: number(s, "blast", 1.0),
            fireball: number(s, "fireball", 1.0),
            soot: number(s, "soot", 1.0),
            rays: number(s, "rays", 1.0),
            lensing: number(s, "lensing", 1.0),
            pulsar: number(s, "pulsar", 1.0),
            sparks: number(s, "sparks", 1.0),
            smoke: number(s, "smoke", 1.0),
            granules: number(s, "granules", 3.0),
            star,
            limb,
            shock,
            filament: colour(s, "filament", "#ff4a2a"),
            void,
            giant_light: lerp(limb, star, 0.5),
            core: lerp(shock, void, 0.35),
        }
    }
}

#[derive(Clone)]
struct Emitters {
    gather: Emitter,
    wind: Emitter,
    in_mote: Emitter,
    spark: Emitter,
    ejecta: Emitter,
    flame: Emitter,
    dust: Emitter,
    smoke: Emitter,
    mote: Emitter,
}

/// What Supernova sets up once.
pub struct Supernova {
    emitters: Emitters,
    stars: Stars,
    balls: [VolumeId; MAX_N],
    shells: [ShapeId; MAX_N],
    busy: Mutex<[[bool; MAX_N]; 2]>,
    arcs: RibbonSetId,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Supernova {
    let kind = |name: &str| fx.pool.kind(&format!("supernova.{name}")).unwrap_or(0);
    let mut gather = Emitter::new(kind("mote"), Shape::Shell, 2.2, 0.2, -3.2);
    gather.life_scale = 0.45 / 2.5;
    let emitters = Emitters {
        gather,
        wind: Emitter::new(kind("wind"), Shape::Shell, 1.0, 0.3, 1.4),
        in_mote: Emitter::new(kind("void_mote"), Shape::Shell, 3.2, 0.3, -7.0),
        spark: Emitter::new(kind("spark"), Shape::Shell, 0.4, 3.0, 12.0),
        ejecta: Emitter::new(kind("ejecta"), Shape::Shell, 0.5, 2.5, 10.0),
        flame: Emitter::new(kind("flame"), Shape::Shell, 0.5, 1.2, 8.0),
        dust: Emitter::new(kind("dust"), Shape::Ring, 1.2, 0.9, 11.0),
        smoke: Emitter::new(kind("smoke"), Shape::Sphere, 1.0, 0.4, 0.0),
        mote: Emitter::new(kind("mote"), Shape::Disk, 2.5, 0.5, 0.0),
    };
    let stars = Stars::new(fx.shapes, "Supernova", MAX_N);
    let balls = std::array::from_fn(|i| {
        let mut desc = VolumeDesc::new(format!("Supernova fireball {i}"), VolumeShape::Sphere, include_str!("supernova_fireball.volume.wesl"));
        desc.max_steps = 28;
        let id = fx.volumes.add(desc);
        let v = fx.volumes.get_mut(id);
        v.visible = false;
        v.g = 0.3;
        id
    });
    let shells = std::array::from_fn(|i| {
        let mut desc = ShapeDesc::new(format!("Supernova shell {i}"), quad(), SHELL, FxBlend::Premultiplied);
        desc.vertex = Some(SHELL.into());
        fx.shapes.add(desc)
    });
    let arcs = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Supernova arcs", ARC).max(MAX_N * 4).segments(96).emission(ARC).media(ARC_MEDIA));
    Supernova { emitters, stars, balls, shells, busy: Mutex::new([[false; MAX_N]; 2]), arcs }
}

/// What one cast keeps between frames.
#[derive(Default)]
pub struct Cast {
    em: Option<Emitters>,
    star: Option<usize>,
    fb: Option<usize>,
    sh: Option<usize>,
    light: Option<usize>,
    force: Option<usize>,
    /// The force is the blast shell (else the attractor).
    force_shell: bool,
    sigil: Option<SigilId>,
    arcs: [Option<usize>; 4],
    s: Vec3,
    g: Vec3,
    e1: Vec3,
    e2: Vec3,
    ax: Vec3,
    rg: f32,
    ph: f32,
    ring: f32,
    last_peak: f32,
    rot: f32,
    banged: bool,
    shock_r: f32,
    hit: Vec<Entity>,
    pulled: Vec<Entity>,
    lens: f32,
    einstein: f32,
    horizon: f32,
    seed: f32,
    star_seed: f32,
    sigil_col: LinearRgba,
    flash: f32,
    /// The lens slot this cast wrote, and what it wrote (it clears it only while it still holds that).
    lens_slot: Option<usize>,
    lens_wrote: (Vec3, f32),
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut z3d_engine::vfx::EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, heat: f32, char: f32, glow: f32, pattern: Pattern, seed: u32, width: f32) {
    fx.ground.splat(Splat { x, z, radius, heat, char, glow, pattern, seed: (seed % 100) as f32, width, ..default() });
}

/// A target's middle (its base raised half its height).
fn middle(t: &crate::spell::TargetInfo) -> Vec3 {
    t.pos + Vec3::Y * ((t.top - t.pos.y) * 0.5)
}

impl Supernova {
    #[allow(clippy::too_many_arguments)]
    fn place_star(&self, fx: &mut Fx, d: &Cast, pos: Vec3, r: f32, i: f32, l: &Look, pulse: f32, ring: f32, ext: f32, spots: f32, core: LinearRgba, limb: LinearRgba, cor: f32) {
        let Some(s) = d.star else { return };
        let look = StarLook { a: pos.extend(r), b: Vec4::new(l.granules, 0.12, pulse, i), c: Vec4::new(cor, ext, 0.9, 0.05), d: Vec4::new(d.star_seed, 0.78, spots, ring), core, limb };
        self.stars.place(fx.shapes, s, &look);
    }

    fn take(&self, which: usize) -> Option<usize> {
        let mut busy = self.busy.lock().unwrap();
        let i = busy[which].iter().position(|b| !b)?;
        busy[which][i] = true;
        Some(i)
    }

    fn give(&self, which: usize, i: usize) {
        self.busy.lock().unwrap()[which][i] = false;
    }

    fn arcs_off(&self, fx: &mut Fx, d: &mut Cast) {
        let set = fx.trails.ribbons(self.arcs);
        for h in d.arcs.iter_mut().filter_map(Option::take) {
            set.release(h);
        }
    }

    fn release_all(&self, fx: &mut Fx, d: &mut Cast) {
        if let Some(s) = d.star.take() {
            self.stars.release(fx.shapes, s);
        }
        if let Some(f) = d.fb.take() {
            fx.volumes.get_mut(self.balls[f]).visible = false;
            self.give(0, f);
        }
        if let Some(s) = d.sh.take() {
            let shape = fx.shapes.get_mut(self.shells[s]);
            shape.visible = false;
            shape.params[0].w = 0.0;
            shape.params[2].z = 0.0;
            self.give(1, s);
        }
        self.arcs_off(fx, d);
        if let Some(li) = d.light.take() {
            fx.lights.release(li);
        }
        if let Some(id) = d.sigil.take() {
            fx.sigils.release(id);
        }
        if let Some(f) = d.force.take() {
            fx.pool.remove_force(f);
        }
        d.lens = 0.0;
        lens_update(fx, d);
    }
}

/// The lens: ours prefers slot 1, takes slot 0 only when 1 is held by someone else, and only ever
/// clears a slot still holding what we wrote.
fn lens_update(fx: &mut Fx, d: &mut Cast) {
    let mine = |fx: &Fx, d: &Cast, i: usize| d.lens_slot == Some(i) && fx.lens.lenses[i].strength == d.lens_wrote.1 && fx.lens.lenses[i].pos == d.lens_wrote.0;
    if d.lens > 1e-3 {
        let free = |fx: &Fx, d: &Cast, i: usize| fx.lens.lenses[i].strength <= 1e-4 || mine(fx, d, i);
        let slot = if free(fx, d, 1) {
            Some(1)
        } else if free(fx, d, 0) {
            Some(0)
        } else {
            None
        };
        if let Some(old) = d.lens_slot
            && slot != Some(old)
            && mine(fx, d, old)
        {
            fx.lens.lenses[old].strength = 0.0;
        }
        d.lens_slot = slot;
        if let Some(i) = slot {
            fx.lens.set(i, d.s, d.einstein.max(1e-3), d.horizon, d.lens);
            d.lens_wrote = (fx.lens.lenses[i].pos, fx.lens.lenses[i].strength);
            fx.lens.active = true;
        }
    } else if let Some(i) = d.lens_slot {
        if mine(fx, d, i) {
            fx.lens.lenses[i].strength = 0.0;
        }
        d.lens_slot = None;
        if fx.lens.lenses.iter().all(|s| s.strength <= 1e-4) && fx.lens.shell.amount <= 1e-4 {
            fx.lens.active = false;
        }
    }
}

impl Spell for Supernova {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        match phase {
            CastPhase::Charge => {
                self.release_all(fx, d);
                *d = Cast { em: Some(self.emitters.clone()), ..Cast::default() };
                d.g = Vec3::new(c.to.x, 0.0, c.to.z);
                d.rg = 0.9 * l.size;
                d.s = Vec3::new(c.to.x, d.g.y + 2.0 + d.rg, c.to.z);
                d.last_peak = -9.0;
                d.rot = (c.seed % 628) as f32 / 100.0;
                d.seed = (c.seed % 89) as f32 * 0.37;
                d.star_seed = (c.seed % 97) as f32 * 0.173;
                d.star = self.stars.acquire();
                self.place_star(fx, d, d.s, 0.0, 0.0, &l, 0.0, 0.0, 2.6, 0.6, l.star, l.limb, 1.2);
                d.light = fx.lights.acquire();
                if let Some(li) = light(fx, d.light) {
                    li.range = 10.0;
                    li.intensity = 0.0;
                    li.shadows = true;
                    li.color = l.giant_light;
                    li.pos = d.s;
                }
                d.sigil_col = l.star;
                d.sigil = fx.sigils.acquire(SigilStyle::Holy);
                if let Some(sg) = d.sigil.and_then(|id| fx.sigils.get_mut(id)) {
                    sg.pos = d.g + Vec3::Y * 0.03;
                    sg.normal = Vec3::Y;
                    sg.radius = 2.3 * l.size;
                    sg.color = l.star;
                    sg.seed = (c.seed % 1000) as f32;
                    sg.rotation = d.rot;
                    sg.reveal = 0.0;
                    sg.intensity = 0.0;
                }
                // the ring's plane leans towards the camera so it opens into an ellipse from any view
                let mut a = (fx.camera - d.s).with_y(0.0);
                if a.length_squared() < 1e-4 {
                    a = Vec3::Z;
                }
                let a = a.normalize();
                let b = (Vec3::Y + a * 0.3).normalize();
                d.e1 = b.cross(a).normalize();
                d.e2 = b.cross(d.e1);
            }
            CastPhase::Impact => {
                // the collapse begins: the pull and the contracting shell
                d.force = Some(fx.pool.add_force(Force::Attract { pos: d.s, strength: 0.0, softening: 0.4, swallow: 0.15, reach: 9.0 }));
                d.force_shell = false;
                fx.shocks.spawn(Shock { pos: d.s, radius0: 4.0 * l.size, radius1: 0.3, duration: TI, thickness: 1.0, distortion: 0.035 * l.collapse, color: l.shock, intensity: 0.0, ground: false });
                fx.shake += 0.2;
            }
            CastPhase::Done => self.release_all(fx, d),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let l = Look::read(s);
        let i = l.intensity;
        d.rot += dt * if c.phase == CastPhase::Charge { 0.8 } else { 6.0 };
        d.flash *= (-dt * 7.0).exp();
        fx.flash.level += d.flash;
        if let Some(sg) = d.sigil.and_then(|id| fx.sigils.get_mut(id)) {
            sg.rotation = d.rot;
        }
        let Some(mut em) = d.em.take() else { return };
        if c.phase == CastPhase::Charge {
            let k = c.t / c.durations.charge;
            // a seed of light, then the giant swells; then it pulsates, faster and harder
            let grow = ease_out_back(sstep(0.08, 0.5, k));
            let amp = 0.06 * sstep(0.45, 1.0, k);
            d.ph += dt * (4.0 + 22.0 * k * k);
            let wob = d.ph.sin();
            if wob > 0.97 && c.age - d.last_peak > 0.2 {
                d.last_peak = c.age;
            }
            let since = c.age - d.last_peak;
            d.ring = if k > 0.45 && since < 0.7 { 1.0 + since * 3.0 } else { 0.0 };
            let r = (d.rg * grow * (1.0 + amp * wob)).max(0.04 * sstep(0.0, 0.08, k));
            let pulse = amp * 8.0 * wob.max(0.0);
            self.place_star(fx, d, d.s, r, (1.1 + 1.2 * k) * i * (1.0 + 0.5 * pulse), &l, pulse, d.ring, 2.6, 0.6, l.star, l.limb, 1.2);
            em.gather.pos = d.s;
            fx.pool.rate(&mut em.gather, 700.0 * (1.0 - sstep(0.2, 0.6, k)) * l.sparks, dt);
            em.wind.pos = d.s;
            em.wind.radius = r;
            fx.pool.rate(&mut em.wind, 140.0 * l.sparks * sstep(0.3, 0.6, k), dt);
            if let Some(li) = light(fx, d.light) {
                li.pos = d.s;
                li.range = 10.0;
                li.color = l.giant_light;
                li.intensity = 26.0 * grow * (1.0 + 0.6 * pulse) * i;
            }
            if let Some(sg) = d.sigil.and_then(|id| fx.sigils.get_mut(id)) {
                sg.reveal = sstep(0.0, 0.6, k);
                sg.intensity = (1.5 + 2.5 * k) * i;
                sg.radius = 2.3 * l.size;
            }
        } else {
            let t = if c.phase == CastPhase::Impact { c.t } else { c.durations.impact + c.t };
            let lx = if c.phase == CastPhase::Linger { c.t / c.durations.linger } else { 0.0 };
            if t < TI {
                self.implode(fx, d, &mut em, &l, t / TI, dt);
            } else {
                if !d.banged {
                    self.bang(fx, c, d, &mut em, &l);
                }
                self.afterglow(fx, c, d, &mut em, &l, t - TI, lx, dt);
            }
        }
        d.em = Some(em);
        lens_update(fx, d);
    }
}

impl Supernova {
    /// The collapse.
    fn implode(&self, fx: &mut Fx, d: &mut Cast, em: &mut Emitters, l: &Look, x: f32, dt: f32) {
        let i = l.intensity;
        let cl = l.collapse;
        let r = d.rg * (1.0 - x.powf(2.2)).max(0.06);
        let core = lerp(l.star, LinearRgba::WHITE, sstep(0.2, 0.9, x));
        let limb = lerp(l.limb, l.shock, sstep(0.3, 1.0, x));
        self.place_star(fx, d, d.s, r, (2.0 + 10.0 * x * x * x) * i, l, 0.4 * x, 0.0, 2.6 + 1.5 * x, 0.6 * (1.0 - x), core, limb, 1.2);
        // the lens grows as the mass gets compact; at the very end, an instant of black hole
        d.einstein = (0.25 + 0.4 * x) * l.size;
        d.horizon = 0.2 * l.size * sstep(0.85, 1.0, x) * cl.min(1.0);
        d.lens = l.lensing * cl * (0.1 + 0.7 * x * x);
        if let Some(f) = d.force {
            fx.pool.set_force(f, Force::Attract { pos: d.s, strength: 80.0 * cl * x * x, softening: 0.4, swallow: 0.15, reach: 9.0 });
        }
        // everything falls in: the wind and the void's motes
        em.wind.pos = d.s;
        em.wind.radius = r;
        fx.pool.rate(&mut em.wind, 100.0 * l.sparks * (1.0 - x), dt);
        em.in_mote.pos = d.s;
        em.in_mote.radius = 3.2 * l.size;
        fx.pool.rate(&mut em.in_mote, 1400.0 * x * cl * l.sparks, dt);
        if let Some(li) = light(fx, d.light) {
            li.pos = d.s;
            li.color = lerp(l.giant_light, l.void, x);
            li.intensity = 26.0 * i * (1.0 - sstep(0.0, 0.8, x)) + 1.0;
        }
        if let Some(sg) = d.sigil.and_then(|id| fx.sigils.get_mut(id)) {
            sg.radius = 2.3 * l.size * (1.0 - 0.85 * x.powf(1.5));
            sg.intensity = (4.0 + 10.0 * x) * i;
            sg.color = lerp(d.sigil_col, l.void, x);
        }
        fx.shake += (0.04 + 0.2 * x * x) * dt * 6.0;
        // the targets are tainted by the pull
        let reach = 7.0 * l.size;
        let near: Vec<(Entity, f32)> = fx.targets.iter().map(|t| (t.entity, middle(t).distance(d.s))).filter(|(_, dist)| *dist <= reach).collect();
        for (e, dist) in near {
            fx.mark(e, |st| st.corrupt = st.corrupt.max(0.5 * x * (1.0 - dist / reach)));
            if x > 0.35 && !d.pulled.contains(&e) {
                d.pulled.push(e);
            }
        }
    }

    /// The explosion.
    fn bang(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, em: &mut Emitters, l: &Look) {
        d.banged = true;
        let i = l.intensity;
        let (sz, bl, g, sx) = (l.size, l.blast, d.g, d.s);
        d.flash = d.flash.max(0.35 * i);
        fx.shake += 1.0;
        if !fx.reduced {
            fx.punch.add(5.0, 0.25);
            fx.hitstop.start(0.08);
        }
        if let Some(id) = d.sigil.take() {
            fx.sigils.release(id);
        }
        // the explosion mass
        d.fb = self.take(0);
        if d.fb.is_none() {
            em.flame.pos = sx;
            em.flame.vel = Vec3::new(0.0, 0.5, 0.0);
            fx.pool.burst(&em.flame, 160.0 * bl);
        }
        d.sh = self.take(1);
        if let Some(s) = d.sh {
            fx.shapes.get_mut(self.shells[s]).visible = true;
        }
        // the condensation ring (a dense strand and a thin wide one) and the pulsar's beams
        self.arcs_off(fx, d);
        for slot in d.arcs.iter_mut() {
            let set = fx.trails.ribbons(self.arcs);
            let Some(h) = set.acquire() else { break };
            if let Some(r) = set.get_mut(h) {
                r.intensity = 0.0;
            }
            *slot = Some(h);
        }
        d.ax = (Vec3::Y + Vec3::new(d.rot.cos(), 0.0, d.rot.sin()) * 0.55).normalize();
        // blast sphere (refraction) and a ground ring (refraction only)
        fx.shocks.spawn(Shock { pos: sx, radius0: 0.4, radius1: 7.0 * sz * bl, duration: 0.9, thickness: 1.2, distortion: 0.12 * bl, color: l.shock, intensity: 0.0, ground: false });
        fx.shocks.spawn(Shock { pos: g + Vec3::Y * 0.02, radius0: 0.8, radius1: 10.0 * sz * bl, duration: 1.1, thickness: 1.0, distortion: 0.05 * bl, color: l.shock, intensity: 0.0, ground: true });
        // ejecta, sparks, the dust skirt
        em.spark.pos = sx;
        em.spark.vel = Vec3::new(0.0, 2.0, 0.0);
        fx.pool.burst(&em.spark, 120.0 * l.sparks);
        em.ejecta.pos = sx;
        em.ejecta.vel = Vec3::new(0.0, 3.0, 0.0);
        fx.pool.burst(&em.ejecta, 320.0 * l.sparks * bl);
        em.dust.pos = g + Vec3::Y * 0.2;
        em.dust.radius = 1.2 * sz;
        em.dust.vel = Vec3::new(0.0, 0.5, 0.0);
        fx.pool.burst(&em.dust, 260.0 * l.smoke * bl);
        // the floor: a scorched blast pattern and a burnt ring
        splat(fx, g.x, g.z, 3.0 * sz, 0.35, 0.8, 0.0, Pattern::Noise, c.seed, 0.0);
        splat(fx, g.x, g.z, 4.4 * sz * bl, 0.0, 0.45, 0.0, Pattern::Radial, c.seed.wrapping_add(1), 0.0);
        splat(fx, g.x, g.z, 2.6 * sz, 0.25, 0.4, 0.5, Pattern::Ring, c.seed.wrapping_add(2), 0.5 * sz);
        fx.impacts.add(ImpactKind::Scorch, g, 3.5 * sz, 0.8, 6.0, Some(FIRE));
        if let Some(f) = d.force {
            fx.pool.set_force(f, Force::Shell { pos: sx, radius: 0.4, width: 1.4, strength: 0.0 });
            d.force_shell = true;
        }
        d.shock_r = 0.4;
        if let Some(li) = light(fx, d.light) {
            li.range = 14.0;
            li.pos = sx;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn afterglow(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, em: &mut Emitters, l: &Look, tb: f32, lx: f32, dt: f32) {
        let i = l.intensity;
        let (sz, bl) = (l.size, l.blast);
        let fade = 1.0 - sstep(0.55, 1.0, lx);
        let pulsar_on = sstep(0.9, 1.4, tb) * l.pulsar * (1.0 - sstep(0.7, 1.0, lx));
        // the fireball: fast Sedov-like growth, then it climbs as it cools
        let rf = 0.25 + 1.7 * sz * bl.sqrt() * (1.0 - (-tb * 5.5).exp()).powf(0.55) + 0.12 * tb;
        let fp = d.s + Vec3::Y * (0.45 * (tb - 0.3).max(0.0).powf(1.4));
        if let Some(f) = d.fb {
            let v = fx.volumes.get_mut(self.balls[f]);
            v.visible = rf > 1e-3 && fade > 1e-3;
            v.position = fp;
            v.scale = Vec3::splat(rf * 1.45);
            v.params[0] = Vec4::new(rf, tb, l.fireball * i, d.seed);
            v.params[1] = Vec4::new(5500.0, l.soot, fade, sstep(0.8, 2.6, tb));
            v.params[2] = fp.extend(0.0);
            v.params[3] = l.filament.to_vec4();
            if fade <= 0.0 {
                v.visible = false;
                self.give(0, f);
                d.fb = None;
            }
        }
        // the remnant: a flash that shrinks to a pulsar, hidden in the cloud until it thins
        if d.star.is_some() {
            let r = (0.07 + 0.35 * (-tb / 0.05).exp()) * sz * (1.0 - sstep(0.85, 1.0, lx));
            self.place_star(fx, d, d.s, r, (10.0 + 60.0 * (-tb / 0.08).exp()) * i, l, 0.5, 0.0, 8.0, 0.0, LinearRgba::WHITE, l.shock, 1.2 * (-tb / 0.1).exp().max(pulsar_on));
        }
        // the bang releases the lens
        d.lens = 0.0;
        // condensation dome, glare and shafts, wind nebula
        let front = 0.4 + (7.0 * sz * bl - 0.4) * (tb / 0.9).min(1.0).powf(0.4);
        let cond = sstep(0.02, 0.05, tb) * (1.0 - sstep(0.08, 0.22, tb));
        if let Some(sh) = d.sh {
            let glare = 2.5 * (-tb / 0.07).exp();
            let shafts = 1.2 * l.rays * (-tb / 0.15).exp();
            let shape = fx.shapes.get_mut(self.shells[sh]);
            shape.params[0] = d.s.extend(if cond > 0.0 { front } else { 0.0 });
            shape.params[1] = Vec4::new(tb, i, 0.14, d.seed);
            shape.params[2] = Vec4::new(glare, shafts, (1.6 + 4.4 * (-tb / 0.15).exp()) * sz, 0.45 * pulsar_on);
            shape.params[3] = Vec4::new(cond * bl, 2.0 * (-tb / 0.1).exp(), 0.0, 0.0);
            shape.params[4] = lerp(LinearRgba::WHITE, l.shock, 0.3).to_vec4();
            shape.params[5] = l.shock.to_vec4();
            shape.params[6] = l.core.to_vec4();
            shape.visible = cond > 0.0 || glare + shafts > 0.01 || pulsar_on > 0.001;
        }
        // the condensation ring and the pulsar's beams
        let xr = (tb / 1.1).min(1.0);
        let rr = 0.4 + 9.0 * sz * bl * xr.powf(0.45);
        let set = fx.trails.ribbons(self.arcs);
        if let Some(ring) = d.arcs[0].and_then(|h| set.get_mut(h)) {
            ring.p0 = d.s.extend(rr);
            ring.p1 = d.e1.extend(0.22 * sz * (1.0 + 2.5 * xr));
            ring.p2 = d.e2.extend(0.03);
            ring.p3 = Vec4::new(d.seed * 0.1, 1.0, 0.75 * sstep(0.02, 0.08, tb) * (1.0 - xr).powf(1.2), 3.0 * (-tb / 0.08).exp());
            ring.color = l.shock;
            ring.intensity = i;
        }
        if let Some(wide) = d.arcs[1].and_then(|h| set.get_mut(h)) {
            wide.p0 = d.s.extend(rr * 0.9);
            wide.p1 = d.e1.extend(0.6 * sz * (1.0 + 2.0 * xr));
            wide.p2 = d.e2.extend(0.05);
            wide.p3 = Vec4::new(d.seed * 0.1 + 0.3, 1.0, 0.3 * sstep(0.04, 0.12, tb) * (1.0 - xr).powf(1.5), 0.0);
            wide.color = l.shock;
            wide.intensity = i;
        }
        // lighthouse: the spin axis precesses about the vertical
        let om = c.age * 7.5;
        let (sa, ca) = om.sin_cos();
        let axis = Vec3::new(d.ax.x * ca - d.ax.z * sa, d.ax.y, d.ax.x * sa + d.ax.z * ca);
        let len = 5.5 * sz * sstep(0.9, 1.3, tb);
        for k in 0..2 {
            let Some(h) = d.arcs[2 + k].and_then(|h| set.get_mut(h)) else { continue };
            let sg = if k == 1 { -1.0 } else { 1.0 };
            h.p0 = (d.s + axis * (sg * 0.05)).extend(0.03 * sz);
            h.p1 = (d.s + axis * (sg * len)).extend(0.3 * sz);
            h.p2 = Vec4::ZERO;
            h.p3 = Vec4::new(k as f32 * 0.5, 0.0, 0.0, 0.0);
            h.color = lerp(l.shock, l.void, 0.2);
            h.intensity = 1.2 * i * pulsar_on;
        }
        // light: the blast, cooling like the fireball, then the pulsar's beat
        let view = (fx.camera - d.s).normalize_or_zero();
        if let Some(li) = light(fx, d.light) {
            let beat = axis.dot(view).abs();
            li.pos = fp;
            li.color = lerp(l.shock, FIRE, sstep(0.03, 0.6, tb));
            li.intensity = (150.0 * (-tb / 0.08).exp() + 70.0 * (-tb / 0.6).exp() + 14.0 * (-tb / 2.0).exp() * fade + 8.0 * pulsar_on * (0.6 + 0.8 * beat)) * i;
            li.range = 14.0 - 4.0 * sstep(0.3, 1.5, tb);
        }
        // the force shell runs out with the blast and lets go
        if let Some(f) = d.force
            && d.force_shell
        {
            d.shock_r += dt * 16.0;
            fx.pool.set_force(f, Force::Shell { pos: d.s, radius: d.shock_r, width: 1.4, strength: 150.0 * bl * (1.0 - d.shock_r / 14.0).max(0.0) });
            if d.shock_r > 14.0 {
                fx.pool.remove_force(f);
                d.force = None;
            }
        }
        // the front reaches the targets
        let reach = 10.0 * sz * bl;
        let reached: Vec<(Entity, f32)> = fx.targets.iter().map(|t| (t.entity, middle(t).distance(d.s))).filter(|(e, dist)| *dist <= front && !d.hit.contains(e)).collect();
        for (e, dist) in reached {
            d.hit.push(e);
            if dist > reach {
                continue;
            }
            let k = 1.0 - dist / reach;
            fx.mark(e, |st| st.burn = st.burn.max(0.9 * k + 0.2));
        }
        // soot keeps climbing off the top of the cloud; motes rise off the scorch
        if tb > 0.5 && lx < 0.8 {
            em.smoke.pos = fp + Vec3::Y * (0.6 * rf);
            em.smoke.radius = 0.6 * rf;
            em.smoke.vel = Vec3::new(0.0, 1.0, 0.0);
            fx.pool.rate(&mut em.smoke, 14.0 * l.smoke * (1.0 - lx), dt);
        }
        if lx > 0.0 && lx < 0.85 {
            em.mote.pos = d.g + Vec3::Y * 0.05;
            em.mote.radius = 2.6 * sz;
            em.mote.vel = Vec3::new(0.0, 1.2, 0.0);
            fx.pool.rate(&mut em.mote, 80.0 * l.sparks * (1.0 - lx), dt);
        }
    }
}
