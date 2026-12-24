//! Fire: Fireball and Inferno.
//!
//! Fireball: a raymarched teardrop whose flames stream back past the ball into licking tongues,
//! a white-yellow core through a thinner orange body with a sooty fringe; small fast-cooling
//! licks, curling smoke, embers and a short hot trail follow it. Impact: a simulated fireball
//! (the gas fluid) that boils, rolls into a vortex ring and cools from white through orange into
//! dark smoke, with sparks, glowing debris, a dust ring, a shockwave, and heat in the ground that
//! keeps burning.
//!
//! Inferno: the ground heats in a ring, then a roaring column of simulated fire erupts, swirled by
//! a vortex, under heat haze, with embers and a scorched ring.
//!
//! Ported from Ultra Elements' fire.js (MIT, see the pack's LICENSE-ultra-elements). Its
//! settings, presets, timings and particle kinds are in `fire.spell.toml`.

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::bake::blackbody;
use z3d_engine::vfx::fluid::{FluidAcquire, FluidDomain, FluidId, FluidSource};
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::trails::TrailId;
use z3d_engine::vfx::volumes::{VolumeDesc, VolumeId, VolumeShape};
use z3d_engine::vfx::{EffectLight, Emitter, Force, FxBlend, ParticlePool, Shape, ShapeDesc, ShapeId};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const HAZE_SHADER: &str = "embedded://z3d_pack_elements/spells/fire_haze.wesl";
const BALL_MEDIUM: &str = include_str!("fire_ball.wesl");
/// Flame-ish kinds follow temperature and tint: (kind, hot × T, cold × T).
const HOT_KINDS: [(&str, f32, f32); 3] = [("flame", 1.25, 0.38), ("ember", 1.1, 0.5), ("spark", 1.45, 0.6)];

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "fire_haze.wesl");
}

pub(crate) fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn mul(a: LinearRgba, b: LinearRgba) -> LinearRgba {
    LinearRgba::rgb(a.red * b.red, a.green * b.green, a.blue * b.blue)
}

pub(crate) fn scaled(a: LinearRgba, k: f32) -> LinearRgba {
    LinearRgba::rgb(a.red * k, a.green * k, a.blue * k)
}

/// The spell's settings, read from the file (with the cast's preset).
pub(crate) struct Look {
    size: f32,
    temperature: f32,
    intensity: f32,
    soot: f32,
    embers: f32,
    smoke: f32,
    haze: f32,
    scorch: f32,
    height: f32,
    tint: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        Look {
            size: number(s, "size", 1.0),
            temperature: number(s, "temperature", 1900.0),
            intensity: number(s, "intensity", 1.0),
            soot: number(s, "soot", 1.0),
            embers: number(s, "embers", 1.0),
            smoke: number(s, "smoke", 1.0),
            haze: number(s, "haze", 1.0),
            scorch: number(s, "scorch", 1.0),
            height: number(s, "height", 1.0),
            tint: colour(s, "tint", "#ffffff"),
        }
    }

    /// A blackbody's colour at `t` kelvin, tinted.
    fn light(&self, t: f32) -> LinearRgba {
        mul(blackbody(t), self.tint)
    }
}

/// Recolours flame-ish kinds for a temperature and tint: blackbody ramps when untinted, tinted
/// blackbody colours otherwise (fire.js, phoenix.js).
pub(crate) fn retint(pool: &mut ParticlePool, prefix: &str, kinds: &[(&str, f32, f32)], temperature: f32, tint: LinearRgba) {
    let white = tint.red > 0.97 && tint.green > 0.97 && tint.blue > 0.97;
    for &(name, a, b) in kinds {
        let Some(id) = pool.kind(&format!("{prefix}.{name}")) else { continue };
        let Some(k) = pool.kind_data_mut(id) else { continue };
        if white {
            k.kind.temp = Some([temperature * a, temperature * b]);
        } else {
            k.kind.temp = None;
            k.colors = [mul(blackbody(temperature * a), tint), scaled(mul(blackbody(temperature * b), tint), (b / a).powi(3))];
        }
    }
}

/// The spell's emitters and shapes, made once its file is in (each cast works on its own copy of
/// the emitters, which keeps their rates' fractions from frame to frame).
#[derive(Clone)]
pub struct Kit {
    lick: Emitter,
    flame: Emitter,
    muzzle: Emitter,
    pillar: Emitter,
    blast: Emitter,
    ember: Emitter,
    spark: Emitter,
    smoke: Emitter,
    dust: Emitter,
    debris: Emitter,
    ground_flame: Emitter,
    /// One raymarched fireball per live cast (a free one is hidden).
    balls: [VolumeId; 3],
    /// Heat-haze sheets.
    hazes: [ShapeId; 3],
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let kind = |name: &str| fx.pool.kind(&format!("fire.{name}")).unwrap_or(0);
    let em = |k: &str, shape: Shape, radius: f32, spread: f32, radial: f32| Emitter::new(kind(k), shape, radius, spread, radial);
    let mut muzzle = em("flame", Shape::Cone, 0.15, 0.6, 7.0);
    muzzle.angle = 0.5;
    let mut blast = em("flame", Shape::Sphere, 0.6, 2.2, 5.0);
    blast.life_scale = 2.6;
    let mut ground_flame = em("flame", Shape::Sphere, 0.15, 0.3, 0.0);
    ground_flame.life_scale = 1.8;
    ground_flame.size_scale = 1.4;
    let balls = std::array::from_fn(|i| {
        let mut desc = VolumeDesc::new(format!("Fireball {}", i + 1), VolumeShape::Capsule, BALL_MEDIUM);
        desc.max_steps = 32;
        let id = fx.volumes.add(desc);
        fx.volumes.get_mut(id).g = 0.35;
        id
    });
    let hazes = std::array::from_fn(|i| fx.shapes.add(ShapeDesc::new(format!("Fire haze {}", i + 1), Rectangle::new(2.0, 2.0).into(), HAZE_SHADER, FxBlend::Refract)));
    Kit {
        lick: em("flame", Shape::Shell, 0.32, 0.9, 1.3),
        flame: em("flame", Shape::Sphere, 0.2, 0.5, 0.0),
        muzzle,
        pillar: em("flame", Shape::Disk, 1.0, 0.7, -0.6),
        blast,
        ember: em("ember", Shape::Sphere, 0.25, 1.2, 0.0),
        spark: em("spark", Shape::Sphere, 0.3, 8.0, 4.0),
        smoke: em("smoke", Shape::Sphere, 0.5, 0.6, 0.0),
        dust: em("dust", Shape::Ring, 0.8, 0.3, 7.0),
        debris: em("debris", Shape::Sphere, 0.4, 4.0, 6.0),
        ground_flame,
        balls,
        hazes,
    }
}

/// One cast's state.
#[derive(Default)]
pub struct Cast {
    kit: Option<Kit>,
    light: Option<usize>,
    ball: Option<VolumeId>,
    home: Vec3,
    fluid: Option<FluidId>,
    trail: Option<TrailId>,
    vortex: Option<usize>,
    haze: Option<ShapeId>,
    age: f32,
    next_splat: f32,
    /// Ground flames' rate carry.
    ground: f32,
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        retint_all(fx, &l);
        match phase {
            CastPhase::Charge => {
                release(fx, d);
                d.kit = Some(self.clone());
                d.light = fx.lights.acquire();
                if let Some(li) = light(fx, d.light) {
                    *li = EffectLight { range: 9.0, intensity: 0.0, shadows: true, color: l.light(l.temperature), ..default() };
                }
                d.ball = if c.form == "Fireball" { self.balls.iter().copied().find(|&b| !fx.volumes.get(b).visible) } else { None };
                d.home = c.from + c.dir * (0.6 * l.size);
                d.home.y = c.from.y + 0.12 * l.size;
                if let Some(b) = d.ball {
                    fx.volumes.get_mut(b).visible = true;
                    place_ball(fx, b, &l, d.home, Vec3::NEG_Y, 0.01, 0.0, 0.0, 0.02, 2.0, (c.seed % 89) as f32);
                }
                d.age = 0.0;
                d.next_splat = 0.0;
                d.ground = 0.0;
            }
            CastPhase::Release => {
                fx.shake += 0.12;
                if c.form == "Fireball" {
                    // it leaves from where it formed
                    c.pos = d.home;
                    d.trail = fx.trails.acquire();
                    if let Some(t) = d.trail.and_then(|t| fx.trails.get_mut(t)) {
                        t.width = 0.09 * l.size;
                        t.intensity = 2.5 * l.intensity;
                        t.glow = 3.0;
                        t.glow_intensity = 0.22;
                        t.fade_time = 0.14;
                        t.distortion = 0.1 * l.haze;
                        t.color = l.light(l.temperature * 1.15);
                    }
                    if let Some(k) = d.kit.as_mut() {
                        k.muzzle.pos = c.pos;
                        k.muzzle.axis = c.dir;
                        k.muzzle.vel = c.dir * 3.0;
                        k.muzzle.size_scale = l.size;
                        fx.pool.burst(&k.muzzle, 70.0 * l.size);
                    }
                }
            }
            CastPhase::Impact => {
                if let Some(b) = d.ball.take() {
                    fx.volumes.get_mut(b).visible = false;
                }
                if let Some(t) = d.trail.take() {
                    fx.trails.release(t);
                }
                let mut kit = d.kit.take().unwrap_or_else(|| self.clone());
                if c.form == "Fireball" {
                    explode(fx, c, &l, d, &mut kit);
                } else {
                    erupt(fx, c, &l, d, &mut kit);
                }
                d.kit = Some(kit);
            }
            CastPhase::Done => release(fx, d),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let l = Look::read(s);
        let mut kit = d.kit.take().unwrap_or_else(|| self.clone());
        let flick = 0.8 + 0.2 * (c.age * 31.0 + c.seed as f32).sin() * (c.age * 13.7).sin() + 0.06 * (c.age * 71.0).sin();
        match c.phase {
            CastPhase::Charge => {
                let k = c.t / c.durations.charge;
                let at = if c.form == "Fireball" { d.home } else { c.pos };
                if let Some(b) = d.ball {
                    // the ball boils up out of nothing in front of the focus
                    let e = smooth(0.0, 0.8, k);
                    place_ball(fx, b, &l, at, Vec3::NEG_Y, 0.4 * l.size * (0.15 + 0.85 * e), 6.0 * l.intensity * (0.4 + 0.6 * e), c.age, 0.42 * l.size * (0.5 + e), 2.8, (c.seed % 89) as f32);
                }
                kit.flame.pos = at;
                kit.flame.vel = Vec3::new(0.0, 0.6, 0.0);
                kit.flame.size_scale = l.size * 0.5;
                fx.pool.rate(&mut kit.flame, 140.0 * l.size, dt);
                // embers spiral in from a ring around the focus
                let a = c.age * 9.0;
                kit.ember.pos = at + Vec3::new(a.sin(), 0.3, a.cos()) * 0.9;
                kit.ember.vel = (at - kit.ember.pos) * 2.5 + Vec3::new(a.cos(), 0.0, -a.sin()) * 2.0;
                fx.pool.rate(&mut kit.ember, 180.0 * l.embers, dt);
                if let Some(li) = light(fx, d.light) {
                    li.pos = at;
                    li.intensity = 14.0 * k * flick * l.intensity;
                }
                if c.form == "Inferno" {
                    // the ground at the target heats up in a ring before the eruption
                    if c.t >= d.next_splat {
                        d.next_splat = c.t + 0.15;
                        splat(fx, c.to.x, c.to.z, 1.7 * l.size * (0.6 + 0.4 * k), 0.3 * l.scorch, 0.2, Pattern::Ring, c.seed as f32 + c.t, 0.35 * l.size);
                    }
                    kit.ember.pos = Vec3::new(c.to.x, 0.15, c.to.z);
                    kit.ember.vel = Vec3::new(0.0, 1.5, 0.0);
                    fx.pool.rate(&mut kit.ember, 90.0 * l.embers * k, dt);
                }
            }
            CastPhase::Travel => {
                let r = 0.4 * l.size;
                let sp = c.vel.length();
                if let Some(b) = d.ball {
                    place_ball(fx, b, &l, c.pos, c.vel, r, 4.5 * l.intensity, c.age, r * 2.8, 3.0 + 0.4 * sp, (c.seed % 89) as f32);
                }
                kit.lick.pos = c.pos;
                kit.lick.radius = 0.8 * r;
                kit.lick.vel = c.vel * 0.42;
                kit.lick.size_scale = l.size;
                fx.pool.rate(&mut kit.lick, 1600.0 * l.size, dt);
                kit.smoke.pos = c.pos - c.dir * (1.2 * r);
                kit.smoke.radius = 0.3 * l.size;
                kit.smoke.vel = Vec3::new(0.0, 0.7, 0.0) + c.vel * 0.04;
                kit.smoke.size_scale = 0.6 * l.size;
                fx.pool.rate(&mut kit.smoke, 75.0 * l.smoke, dt);
                kit.ember.pos = c.pos;
                kit.ember.vel = c.vel * 0.2;
                fx.pool.rate(&mut kit.ember, 200.0 * l.embers, dt);
                if let Some(t) = d.trail {
                    fx.trails.push(t, c.pos);
                }
                if let Some(li) = light(fx, d.light) {
                    li.pos = c.pos;
                    li.intensity = 18.0 * flick * l.intensity;
                }
            }
            _ if c.form == "Fireball" => update_explosion(fx, c, &l, d, &mut kit, dt, flick),
            _ => update_inferno(fx, c, &l, d, &mut kit, dt, flick),
        }
        if matches!(c.phase, CastPhase::Impact | CastPhase::Linger) {
            ground_flames(fx, c, &l, d, &mut kit, dt);
        }
        place_hazes(fx, &self.hazes);
        d.kit = Some(kit);
    }

    /// Fireball flies like any projectile; Inferno erupts at the target with no flight.
    fn travel(&self, _s: &toml::Table, _fx: &mut Fx, c: &mut CastCtx, _d: &mut Cast, _dt: f32) -> Option<bool> {
        if c.form == "Inferno" {
            c.pos = c.to;
            return Some(true);
        }
        None
    }
}

fn retint_all(fx: &mut Fx, l: &Look) {
    retint(fx.pool, "fire", &HOT_KINDS, l.temperature, l.tint);
    // glowing debris: tinted blackbody at 0.8 T, normalised to a peak channel of 1
    let e = l.light(l.temperature * 0.8);
    let e = scaled(e, 1.0 / e.red.max(e.green).max(e.blue).max(1e-4));
    if let Some(k) = fx.pool.kind("fire.debris").and_then(|id| fx.pool.kind_data_mut(id)) {
        k.colors[1] = e;
    }
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

fn release(fx: &mut Fx, d: &mut Cast) {
    if let Some(i) = d.light.take() {
        fx.lights.release(i);
    }
    if let Some(i) = d.vortex.take() {
        fx.pool.remove_force(i);
    }
    if let Some(t) = d.trail.take() {
        fx.trails.release(t);
    }
    if let Some(f) = d.fluid.take() {
        fx.fluid.release(f);
    }
    if let Some(b) = d.ball.take() {
        fx.volumes.get_mut(b).visible = false;
    }
    if let Some(h) = d.haze.take() {
        fx.shapes.get_mut(h).visible = false;
    }
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, heat: f32, char: f32, pattern: Pattern, seed: f32, width: f32) {
    fx.ground.splat(Splat { x, z, radius, heat, char, pattern, seed, width, ..default() });
}

/// The look both fluid forms share.
fn look_fluid(f: &mut FluidDomain, l: &Look) {
    f.temperature = l.temperature;
    f.tint = Vec3::new(l.tint.red, l.tint.green, l.tint.blue);
    f.emission = 6.5 * l.intensity;
    f.soot_density = 3.2;
    f.flame_density = 0.9;
    f.soot_yield = 0.75 * l.soot;
    f.soot_color = Vec3::new(0.09, 0.085, 0.08);
}

#[allow(clippy::too_many_arguments)]
fn src(f: &mut FluidDomain, pos: Vec3, radius: f32, fuel: f32, temp: f32, soot: f32, burst: bool, noise: f32, noise_scale: f32, seed: f32, vel: Vec3, radial: f32, coupling: f32) {
    f.emit(&FluidSource { pos, radius, fuel, temp, soot, vel, radial, noise, noise_scale, seed, coupling, burst });
}

/// The capsule along the flight: its front cap round the ball, its body over the tail.
#[allow(clippy::too_many_arguments)]
fn place_ball(fx: &mut Fx, b: VolumeId, l: &Look, pos: Vec3, vel: Vec3, r: f32, intensity: f32, time: f32, tail: f32, flow: f32, seed: f32) {
    let sp = vel.length();
    let dir = if sp > 1e-4 { vel / sp } else { Vec3::Y };
    let (front, back, ra) = (r * 1.45, tail + r * 0.35, r * 1.5);
    let v = fx.volumes.get_mut(b);
    v.rotation = Quat::from_rotation_arc(Vec3::Y, dir);
    v.scale = Vec3::new(ra, ((front + back) * 0.5).max(ra), ra);
    v.position = pos + dir * ((front - back) * 0.5);
    v.params[0] = Vec4::new(r, l.temperature, intensity, time);
    v.params[1] = Vec4::new(tail, flow, l.soot, seed);
    v.params[2] = pos.extend(0.0);
    v.params[3] = Vec4::new(l.tint.red, l.tint.green, l.tint.blue, 0.0);
}

fn free_haze(fx: &Fx, hazes: &[ShapeId; 3]) -> Option<ShapeId> {
    hazes.iter().copied().find(|&h| !fx.shapes.get(h).visible)
}

fn set_haze(fx: &mut Fx, h: ShapeId, base: Vec3, half_width: f32, height: f32, strength: f32) {
    let shape = fx.shapes.get_mut(h);
    shape.params[0] = base.extend(half_width);
    shape.params[1] = Vec4::new(height, strength, 0.0, 0.0);
}

/// Turns every shown haze sheet to face the camera (upright).
fn place_hazes(fx: &mut Fx, hazes: &[ShapeId; 3]) {
    let camera = fx.camera;
    for &h in hazes {
        let shape = fx.shapes.get_mut(h);
        if !shape.visible {
            continue;
        }
        let a = shape.params[0];
        let base = a.truncate();
        let height = shape.params[1].x;
        let mut to = camera - base;
        to.y = 0.0;
        let facing = to.try_normalize().unwrap_or(Vec3::Z);
        shape.transform = Transform { translation: base + Vec3::Y * (height * 0.5), rotation: Quat::from_rotation_arc(Vec3::Z, facing), scale: Vec3::new(a.w, height * 0.5, 1.0) };
    }
}

/// Flames growing out of hot ground near the strike (the original's field emitter, sampled).
fn ground_flames(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, kit: &mut Kit, dt: f32) {
    const SAMPLES: usize = 12;
    let reach = 3.0 * l.size;
    let centre = if c.form == "Fireball" { c.pos } else { c.to };
    let mut hot = [Vec3::ZERO; SAMPLES];
    let mut n = 0;
    for _ in 0..SAMPLES {
        let (a, r) = (fx.rand() * std::f32::consts::TAU, reach * fx.rand().sqrt());
        let (x, z) = (centre.x + a.cos() * r, centre.z + a.sin() * r);
        if fx.ground.at(x, z)[0] > 0.35 {
            hot[n] = Vec3::new(x, 0.05, z);
            n += 1;
        }
    }
    if n == 0 {
        return;
    }
    // about five flames a second per hot patch the size of a field texel group
    d.ground += 60.0 * (n as f32 / SAMPLES as f32) * reach * reach * dt;
    while d.ground >= 1.0 {
        d.ground -= 1.0;
        kit.ground_flame.pos = hot[(fx.rand() * n as f32) as usize % n];
        kit.ground_flame.vel = Vec3::new(0.0, 0.8, 0.0);
        fx.pool.burst(&kit.ground_flame, 1.0);
    }
}

// --- Fireball impact: a fluid fireball -----------------------------------------------------
// A fuel cloud ignites and expands violently, its surface boils into turbulent white-yellow lobes,
// buoyancy turns it into a rolling vortex ring that climbs and mushrooms, the burning shell cools
// to orange and red and is swallowed by black soot, which rises lit on top, dark underneath.

fn explode(fx: &mut Fx, c: &mut CastCtx, l: &Look, d: &mut Cast, kit: &mut Kit) {
    let pos = c.pos;
    let s = l.size;
    d.fluid = fx.fluid.acquire(FluidAcquire { size: Vec3::new(8.5 * s, 10.0 * s, 8.5 * s), ..default() });
    if let Some(id) = d.fluid {
        let f = fx.fluid.get_mut(id);
        f.position = Vec3::new(pos.x, 0.5 * f.size().y - f.h(), pos.z);
        look_fluid(f, l);
        f.ignition = 0.25;
        f.burn_rate = 2.6;
        f.heat_per_fuel = 0.5;
        f.expansion = 1.2;
        f.cooling = 0.35;
        f.radiative = 0.5;
        f.soot_yield = 0.7 * l.soot;
        f.soot_density = 3.6;
        f.flame_density = 3.5;
        f.soot_decay = 0.06;
        f.fuel_decay = 0.2;
        f.buoyancy = 8.0;
        f.soot_weight = 0.35;
        f.vorticity = 7.0;
        f.damping = 0.25;
        f.force_coupling = 0.6;
        f.turbulence = 14.0;
        f.turbulence_freq = 0.45 / s;
        f.soot_cool = 0.9;
        f.detail_freq = 0.4 / s;
        f.detail_erode = 0.3;
        f.detail_heat = 0.4;
        f.empty_below = 0.05;
        f.detail_center = pos;
    } else {
        // no free domain: a particle fireball
        kit.blast.pos = pos;
        kit.blast.radius = 0.6 * s;
        kit.blast.vel = Vec3::new(0.0, 1.5, 0.0);
        kit.blast.size_scale = 2.2 * s;
        fx.pool.burst(&kit.blast, 300.0 * s);
        kit.smoke.pos = pos + Vec3::Y * (0.8 * s);
        kit.smoke.radius = s;
        kit.smoke.vel = Vec3::new(0.0, 0.6, 0.0);
        kit.smoke.size_scale = 1.25 * s;
        fx.pool.burst(&kit.smoke, 140.0 * l.smoke);
    }
    kit.spark.pos = pos;
    kit.spark.vel = Vec3::Y;
    fx.pool.burst(&kit.spark, 380.0 * l.embers);
    kit.debris.pos = pos;
    kit.debris.vel = Vec3::new(0.0, 3.0, 0.0);
    kit.debris.size_scale = s;
    fx.pool.burst(&kit.debris, 70.0 * s);
    kit.ember.pos = pos;
    kit.ember.vel = Vec3::new(0.0, 2.0, 0.0);
    fx.pool.burst(&kit.ember, 160.0 * l.embers);
    kit.dust.pos = Vec3::new(pos.x, 0.15, pos.z);
    kit.dust.size_scale = 0.8 * s;
    fx.pool.burst(&kit.dust, 45.0 * s);
    fx.shocks.spawn(Shock { pos, radius0: 0.3, radius1: 7.0 * s, duration: 0.5, thickness: 0.8, distortion: 0.035 * l.haze, intensity: 0.0, ground: false, ..default() });
    splat(fx, pos.x, pos.z, 2.6 * s * l.scorch, 0.45, 0.9, Pattern::Noise, c.seed as f32, 0.0);
    let col = l.light(l.temperature);
    fx.impacts.add(ImpactKind::Scorch, pos, 3.2 * s, 0.6, 9.0, Some(col));
    if let Some(li) = light(fx, d.light) {
        li.intensity = 60.0 * l.intensity;
        li.range = 16.0 * s;
        li.pos = pos + Vec3::Y * 0.6;
    }
    d.haze = free_haze(fx, &kit.hazes);
    if let Some(h) = d.haze {
        fx.shapes.get_mut(h).visible = true;
    }
    flash(fx, 0.2 * l.intensity);
    fx.shake += 0.5;
    if !fx.reduced {
        fx.punch.add(3.0, 0.08);
        fx.hitstop.start(0.05);
    }
    let reach = 3.0 * s;
    for t in fx.targets {
        let dist = Vec2::new(t.pos.x - pos.x, t.pos.z - pos.z).length();
        if dist < reach {
            let burn = 1.0 - dist / reach + 0.3;
            let e = t.entity;
            fx.mark(e, |st| st.burn = st.burn.max(burn));
        }
    }
}

fn update_explosion(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, kit: &mut Kit, dt: f32, flick: f32) {
    d.age += dt;
    let a = d.age;
    let s = l.size;
    let pos = c.pos;
    let sd = (c.seed % 97) as f32 * 0.37;
    let mut heat = 3.0 * (-a * 1.5).exp();
    if let Some(id) = d.fluid {
        let f = fx.fluid.get_mut(id);
        if a <= dt + 1e-4 {
            // the fuel cloud: one lumpy core and three off-centre lobes, all igniting at once and
            // thrown outwards; the noise makes the surface uneven from the first frame
            src(f, pos, 1.3 * s, 2.0, 1.05, 0.05, true, 0.85, 2.2 / s, sd, Vec3::ZERO, 7.0 * s, 400.0);
            for i in 0..3 {
                let ang = sd * 3.0 + i as f32 * 2.1;
                let r = 0.75 * s;
                let b = Vec3::new(ang.cos() * r, (i as f32 - 1.0) * 0.35 * s, ang.sin() * r);
                let p = Vec3::new(pos.x + b.x, (pos.y + b.y).max(0.45 * s), pos.z + b.z);
                src(f, p, 0.85 * s, 1.8, 1.0, 0.05, true, 0.8, 2.6 / s, sd + i as f32 * 1.7, Vec3::new(b.x * 5.5, b.y * 5.5 + 1.5, b.z * 5.5), 3.0 * s, 200.0);
                // a fuel-rich, barely lit pocket outside each lobe: dark soot laced over the fire
                let (r2, a2) = (1.55 * s, ang + 1.05);
                let b = Vec3::new(a2.cos() * r2, (1.0 - i as f32) * 0.45 * s + 0.35 * s, a2.sin() * r2);
                let p = Vec3::new(pos.x + b.x, (pos.y + b.y).max(0.4 * s), pos.z + b.z);
                src(f, p, 0.55 * s, 0.6, 0.45, 0.7, true, 0.9, 3.0 / s, sd + 4.0 + i as f32 * 2.3, Vec3::new(b.x * 3.0, b.y * 3.0 + 1.0, b.z * 3.0), 1.5 * s, 200.0);
            }
        } else if a < 0.16 {
            // fuel keeps pouring out of the core for a few frames: the fireball keeps growing
            src(f, pos, 0.8 * s, 9.0, 0.8, 0.0, false, 0.5, 1.4 / s, sd + 5.0, Vec3::Y, 5.0 * s, 30.0);
        }
        // the soot erodes late, thin edges first
        f.soot_erode = 1.6 * smooth(1.5, 4.4, a);
        // the flash: the first frames run hotter than the settled burn
        f.emission = (3.6 + 4.0 * (-a / 0.18).exp()) * l.intensity;
        // the cell pattern rides the gas: it climbs with the fireball and grows as it expands
        let grow = 1.0 - (-a / 0.45).exp();
        f.detail_center = Vec3::new(pos.x, pos.y + 1.1 * s * a.min(3.0), pos.z);
        f.detail_freq = 0.4 / (s * (0.75 + 0.75 * grow));
        heat = f.heat();
        if a > 5.2 {
            fx.fluid.release(id);
            d.fluid = None;
        }
    }
    if let Some(h) = d.haze {
        fx.shapes.get_mut(h).visible = a < 3.5;
        set_haze(fx, h, Vec3::new(pos.x, (pos.y - 0.5).max(0.0), pos.z), 2.6 * s, 6.0 * s, 0.07 * l.haze * (heat / 2.0).min(1.0));
    }
    if d.fluid.is_none() && c.phase == CastPhase::Linger && c.t < 2.0 {
        kit.smoke.pos = Vec3::new(pos.x, pos.y + 2.4 * s + 1.2 * c.t, pos.z);
        kit.smoke.radius = 0.9 * s;
        kit.smoke.vel = Vec3::new(0.0, 1.2, 0.0);
        kit.smoke.size_scale = 1.4 * s;
        fx.pool.rate(&mut kit.smoke, 4.0 * l.smoke, dt);
    }
    if let Some(li) = light(fx, d.light) {
        li.pos = Vec3::new(pos.x, pos.y + 0.6 + (2.5 * s).min(a * 1.4 * s), pos.z);
        li.intensity = (16.0 * heat).min(70.0) * l.intensity * (0.85 + 0.15 * flick);
        li.range = 16.0 * s;
    }
}

// --- Inferno: a fluid fire column ----------------------------------------------------------
// A large pool fire: a white-yellow base hugging the ground, flames necking in and tearing into
// licking tongues with clear gaps, orange-red tips, and black smoke rolling off the top.

fn erupt(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, kit: &mut Kit) {
    let (x, z, s) = (c.to.x, c.to.z, l.size);
    let height = 8.5 * s * l.height;
    let res = (fx.fluid.res as f32 * 1.25).round() as u32;
    d.fluid = fx.fluid.acquire(FluidAcquire { size: Vec3::new(4.2 * s, height, 4.2 * s), res: Some(res), ..default() });
    if let Some(id) = d.fluid {
        let f = fx.fluid.get_mut(id);
        f.position = Vec3::new(x, 0.5 * f.size().y - f.h(), z);
        look_fluid(f, l);
        f.ignition = 0.2;
        f.burn_rate = 4.5;
        f.heat_per_fuel = 0.85;
        f.expansion = 0.15;
        f.cooling = 1.0;
        f.radiative = 0.6;
        f.soot_decay = 0.18;
        f.fuel_decay = 0.6;
        f.buoyancy = 6.5;
        f.soot_weight = 0.25;
        f.vorticity = 9.0;
        f.damping = 0.2;
        f.force_coupling = 0.15;
        f.turbulence = 9.0;
        f.turbulence_freq = 0.6 / s;
        f.soot_cool = 1.0;
        f.detail_freq = 0.55 / s;
        f.detail_erode = 0.25;
        f.detail_heat = 0.35;
        f.soot_yield = 0.45 * l.soot;
        f.detail_center = Vec3::new(x, 0.0, z);
        // the eruption: a lumpy slug of burning fuel thrown straight up out of the ground
        src(f, Vec3::new(x, 0.6 * s, z), 0.8 * s, 2.0, 1.0, 0.05, true, 0.85, 2.4 / s, (c.seed % 83) as f32 * 0.41 + 7.0, Vec3::new(0.0, 11.0 * s, 0.0), 0.0, 300.0);
    } else {
        kit.pillar.pos = Vec3::new(x, 0.1, z);
        kit.pillar.radius = 0.95 * s;
        kit.pillar.vel = Vec3::new(0.0, 3.5, 0.0);
        kit.pillar.size_scale = 1.3 * s;
        fx.pool.burst(&kit.pillar, 300.0 * s);
    }
    d.haze = free_haze(fx, &kit.hazes);
    if let Some(h) = d.haze {
        fx.shapes.get_mut(h).visible = true;
    }
    d.vortex = Some(fx.pool.add_force(Force::Vortex { pos: Vec3::new(x, 0.0, z), axis: Vec3::Y, radius: 0.9 * s, circulation: 9.0 * s, lift: 5.0, inflow: 1.2, height: 7.0 * s * l.height }));
    splat(fx, x, z, 2.4 * s, 0.5 * l.scorch, 0.7, Pattern::Noise, c.seed as f32, 0.0);
    splat(fx, x, z, 2.1 * s, 0.25 * l.scorch, 1.1 * l.scorch, Pattern::Ring, c.seed as f32 + 1.0, 0.45 * s);
    let col = l.light(l.temperature);
    fx.impacts.add(ImpactKind::Scorch, Vec3::new(x, 0.8, z), 2.6 * s, 0.6, 8.0, Some(col));
    kit.spark.pos = Vec3::new(x, 0.4, z);
    kit.spark.vel = Vec3::new(0.0, 4.0, 0.0);
    fx.pool.burst(&kit.spark, 260.0 * l.embers);
    kit.dust.pos = Vec3::new(x, 0.15, z);
    kit.dust.size_scale = s;
    fx.pool.burst(&kit.dust, 70.0 * s);
    fx.shocks.spawn(Shock { pos: Vec3::new(x, 0.0, z), radius0: 0.5, radius1: 6.0 * s, duration: 0.6, thickness: 0.7, distortion: 0.03 * l.haze, intensity: 0.0, ground: true, ..default() });
    if let Some(li) = light(fx, d.light) {
        li.range = 12.0 * s;
        li.shadows = true;
        li.end = Some(Vec3::new(x, 0.6, z));
    }
    flash(fx, 0.12 * l.intensity);
    fx.shake += 0.35;
}

fn update_inferno(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, kit: &mut Kit, dt: f32, flick: f32) {
    d.age += dt;
    let a = d.age;
    let (x, z, s) = (c.to.x, c.to.z, l.size);
    let sd = (c.seed % 83) as f32 * 0.41;
    let burn = c.durations.sustain;
    let die = smooth(burn, burn + 1.3, a);
    let on = 1.0 - die;
    let r = 0.95 * s;
    let mut heat = 4.0 * on;
    if let Some(id) = d.fluid {
        let f = fx.fluid.get_mut(id);
        if a < 0.3 {
            // the jet keeps feeding the eruption for a moment
            let k = 1.0 - a / 0.3;
            src(f, Vec3::new(x, 0.4, z), 0.75 * r, 10.0 * k, k, 0.0, false, 0.8, 2.0 / s, sd + 5.0 + a, Vec3::new(0.0, 11.0 * s, 0.0), 0.0, 25.0);
        }
        f.detail_center = Vec3::new(x, 2.2 * s * a, z);
        if on > 0.02 {
            let ramp = smooth(0.05, 0.75, a) * on;
            // a flickering pool of burning fuel at the base, its patches drifting up through it
            src(f, Vec3::new(x, 0.2, z), 1.25 * r * (0.45 + 0.55 * ramp), 1.3 * ramp, 0.55 * ramp, 0.0, true, 0.85, 1.6 / s, sd, Vec3::new(0.0, 2.2, 0.0), -0.6, 6.0);
            // a hot core feeding the column
            src(f, Vec3::new(x, 0.35, z), 0.65 * r, 1.6 * ramp, 0.8 * ramp, 0.0, true, 0.5, 2.2 / s, sd + 3.0, Vec3::new(0.0, 4.5, 0.0), 0.0, 10.0);
        }
        f.soot_decay = 0.18 + 0.6 * smooth(burn + 1.5, burn + 4.0, a);
        f.emission = 6.5 * l.intensity;
        heat = f.heat();
        if a > burn + 4.6 {
            fx.fluid.release(id);
            d.fluid = None;
        }
    }
    let h = (6.0 * s * l.height * (heat / 6.0).min(1.0)).max(0.6);
    if let Some(hz) = d.haze {
        fx.shapes.get_mut(hz).visible = a < burn + 2.2;
        set_haze(fx, hz, Vec3::new(x, 0.0, z), 2.2 * s, h * 1.6 + 2.0, 0.09 * l.haze * (1.0 - 0.7 * die));
    }
    if on > 0.01 {
        kit.ember.pos = Vec3::new(x, 0.5, z);
        kit.ember.radius = r;
        kit.ember.vel = Vec3::new(0.0, 2.0, 0.0);
        fx.pool.rate(&mut kit.ember, 260.0 * l.embers * on, dt);
        if (a * 4.0).floor() != ((a - dt) * 4.0).floor() {
            splat(fx, x, z, 2.0 * s, 0.25 * l.scorch, 0.15, Pattern::Noise, c.seed as f32 + a, 0.0);
        }
        let reach = 1.6 * s;
        for t in fx.targets {
            if Vec2::new(t.pos.x - x, t.pos.z - z).length() < reach {
                let e = t.entity;
                fx.mark(e, |st| st.burn = st.burn.max(0.9));
            }
        }
    }
    if let Some(v) = d.vortex {
        fx.pool.set_force(v, Force::Vortex { pos: Vec3::new(x, 0.0, z), axis: Vec3::Y, radius: 0.9 * s, circulation: 9.0 * s, lift: 5.0, inflow: 1.2, height: 7.0 * s * l.height * on });
    }
    let lin = c.phase == CastPhase::Linger;
    if let Some(li) = light(fx, d.light) {
        li.pos = Vec3::new(x, 0.3, z);
        li.end = Some(Vec3::new(x, (h * 0.6).max(0.6), z));
        let after = if lin { 3.0 * l.intensity * (1.0 - c.t / c.durations.linger).max(0.0) * die } else { 0.0 };
        li.intensity = (5.0 * heat).min(40.0) * l.intensity * (0.8 + 0.2 * flick) + after;
    }
}

/// A flash, gentle for players who asked for less (at most 0.15).
pub(crate) fn flash(fx: &mut Fx, amount: f32) {
    let a = if fx.reduced { amount.min(0.15) } else { amount };
    fx.flash.kick = fx.flash.kick.max(a).min(2.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use z3d_engine::vfx::Kind;

    #[test]
    fn untinted_flames_follow_temperature_and_tinted_ones_take_the_tint() {
        let mut pool = ParticlePool::default();
        pool.register("fire.flame", Kind { temp: Some([2375.0, 720.0]), ..Kind::default() }).unwrap();
        retint(&mut pool, "fire", &HOT_KINDS, 2000.0, LinearRgba::WHITE);
        let id = pool.kind("fire.flame").unwrap();
        assert_eq!(pool.kind_data(id).unwrap().kind.temp, Some([2500.0, 760.0]));
        retint(&mut pool, "fire", &HOT_KINDS, 2000.0, LinearRgba::rgb(0.1, 1.0, 0.4));
        let k = pool.kind_data(id).unwrap();
        assert!(k.kind.temp.is_none());
        assert!(k.colors[0].green > k.colors[0].red, "tinted green: {:?}", k.colors[0]);
        assert!(k.colors[1].green < k.colors[0].green, "the cold end is dimmer");
    }
}
