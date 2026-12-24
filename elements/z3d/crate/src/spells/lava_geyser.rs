//! Lava Geyser (after Ultra Elements' lava-geyser.js): a Hawaiian lava fountain. The ground
//! bulges and cracks radially, a spatter rampart heaves up round a mouth that opens over rising
//! magma (an interior-mapped throat, `lava_vent.wesl`), steam and embers seep, a throat-clearing
//! spurt. Then the fountain bursts out with a pressure shock, rock and bombs, fire; it surges and
//! sags, bombs arc out trailing light and land as glowing cinders, a gas plume builds and the
//! column lights the scene like a vertical lamp. Then it dies back, drains, crusts over and the
//! rampart crumbles.

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::bake::blackbody;
use z3d_engine::vfx::ground::Pattern;
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::spikes::{Spike, SpikeId, SpikeMaterial};
use z3d_engine::vfx::trails::TrailId;
use z3d_engine::vfx::{Emitter, Force, FxBlend, ParticlePool, Shape, ShapeDesc, ShapeId};

use super::earth::{cone, em, shock, smooth, splat};
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const MAX_VENTS: usize = 3;
const MAX_RIM: usize = 10;
const BOMBS: usize = 6;
/// Seconds at the end of `duration` while the fountain dies back.
const SUBSIDE: f32 = 1.6;
/// Seconds after that: drains, crusts, crumbles.
const COOL: f32 = 2.4;
const VENT_SHADER: &str = "embedded://z3d_pack_elements/spells/lava_vent.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "lava_vent.wesl");
}

pub struct LavaGeyser {
    vents: [ShapeId; MAX_VENTS],
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> LavaGeyser {
    let vents = std::array::from_fn(|i| {
        let mut d = ShapeDesc::new(format!("Lava vent {}", i + 1), Plane3d::default().mesh().size(2.0, 2.0).build(), VENT_SHADER, FxBlend::Premultiplied);
        d.depth_bias = 2.0;
        fx.shapes.add(d)
    });
    LavaGeyser { vents }
}

struct P {
    height: f32,
    width: f32,
    duration: f32,
    temperature: f32,
    intensity: f32,
    surge: f32,
    bombs: f32,
    spatter: f32,
    plume: f32,
    haze: f32,
    rim: f32,
    rim_height: f32,
    shake: f32,
    tint: LinearRgba,
    charge: f32,
}

impl P {
    fn read(s: &toml::Table, charge: f32) -> P {
        P {
            height: number(s, "height", 6.0),
            width: number(s, "width", 0.4),
            duration: number(s, "duration", 4.0),
            temperature: number(s, "temperature", 1400.0),
            intensity: number(s, "intensity", 1.0),
            surge: number(s, "surge", 1.0),
            bombs: number(s, "bombs", 1.0),
            spatter: number(s, "spatter", 1.0),
            plume: number(s, "plume", 1.0),
            haze: number(s, "haze", 1.0),
            rim: number(s, "rim", 7.0),
            rim_height: number(s, "rimHeight", 0.55),
            shake: number(s, "shake", 1.0),
            tint: colour(s, "tint", "#ffffff"),
            charge,
        }
    }
}

struct Em {
    jet: Emitter,
    fan: Emitter,
    core: Emitter,
    mass: Emitter,
    spray: Emitter,
    clot: Emitter,
    rock: Emitter,
    chunk: Emitter,
    ember: Emitter,
    pebble: Emitter,
    seep: Emitter,
    dust: Emitter,
    bomb: Emitter,
    smoke: Emitter,
    puff: Emitter,
    gas: Emitter,
    ash: Emitter,
    haze: Emitter,
}

impl Em {
    fn new(pool: &ParticlePool) -> Em {
        Em {
            jet: cone(pool, "lava-geyser.jet", 0.2, 0.5, 10.0, 0.13),
            fan: cone(pool, "lava-geyser.jet", 0.2, 0.7, 9.0, 0.24),
            core: cone(pool, "lava-geyser.core", 0.16, 0.4, 3.0, 0.15),
            mass: cone(pool, "lava-geyser.mass", 0.14, 0.4, 6.0, 0.08),
            spray: cone(pool, "lava-geyser.spray", 0.15, 1.2, 4.0, 0.75),
            clot: cone(pool, "lava-geyser.clot", 0.15, 0.8, 8.0, 0.38),
            rock: cone(pool, "earth.rock", 0.3, 1.4, 6.0, 0.6),
            chunk: cone(pool, "earth.chunk", 0.3, 1.0, 5.0, 0.5),
            ember: em(pool, "lava-geyser.ember", Shape::Disk, 0.5, 1.2, 0.0),
            pebble: em(pool, "earth.pebble", Shape::Disk, 1.4, 0.8, 0.0),
            seep: em(pool, "lava-geyser.steam", Shape::Ring, 1.0, 0.3, 0.0),
            dust: em(pool, "lava-geyser.dust", Shape::Ring, 0.7, 0.6, 4.5),
            bomb: em(pool, "lava-geyser.clot", Shape::Sphere, 0.0, 0.0, 0.0),
            smoke: em(pool, "lava-geyser.ash", Shape::Sphere, 0.05, 0.25, 0.0),
            puff: em(pool, "lava-geyser.dust", Shape::Sphere, 0.1, 0.8, 1.0),
            gas: em(pool, "lava-geyser.gas", Shape::Disk, 0.35, 0.7, 0.0),
            ash: em(pool, "lava-geyser.ash", Shape::Sphere, 0.35, 1.4, 1.8),
            haze: em(pool, "lava-geyser.haze", Shape::Disk, 0.35, 0.3, 0.0),
        }
    }
}

#[derive(Default, Clone)]
struct Rim {
    h: Option<SpikeId>,
    seed: u32,
    pos: Vec3,
    dir: Vec3,
    height: f32,
    radius: f32,
    delay: f32,
}

#[derive(Default, Clone, Copy)]
struct Bomb {
    trail: Option<TrailId>,
    alive: bool,
    pos: Vec3,
    vel: Vec3,
    t: f32,
}

#[derive(Default)]
pub struct Cast {
    em: Option<Em>,
    vent: Option<usize>,
    pos: Vec3,
    r: f32,
    seed_f: f32,
    erupted: bool,
    te: f32,
    spurt: bool,
    heat: f32,
    level: f32,
    up: f32,
    crust: f32,
    h: f32,
    env: f32,
    surge_v: f32,
    surge_t: f32,
    bomb_t: f32,
    splat_t: f32,
    rim: Vec<Rim>,
    bombs: [Bomb; BOMBS],
    light: Option<usize>,
    shock: Option<usize>,
    draft: Option<usize>,
    shock_t: f32,
}

/// Jet speed for a fountain `h` metres tall (a little extra for drag).
fn v0_for(h: f32) -> f32 {
    (2.0 * 9.8 * h.max(0.1)).sqrt() * (1.0 + 0.02 * h)
}

fn tinted(c: LinearRgba, t: LinearRgba) -> LinearRgba {
    LinearRgba::rgb(c.red * t.red, c.green * t.green, c.blue * t.blue)
}

/// The light's colour: blackbody chromaticity at unit brightness.
fn light_color(t: f32, tint: LinearRgba) -> LinearRgba {
    let c = tinted(blackbody(t), tint);
    let m = c.red.max(c.green).max(c.blue).max(1e-4);
    LinearRgba::rgb(c.red / m, c.green / m, c.blue / m)
}

/// The glow kinds at the magma's temperature (tinted: colours instead), and the clots' glow.
fn retint(fx: &mut Fx, p: &P) {
    let white = p.tint.red > 0.97 && p.tint.green > 0.97 && p.tint.blue > 0.97;
    for (name, a, b) in [("jet", 1.06, 0.76), ("core", 1.1, 0.93), ("spray", 1.04, 0.6), ("ember", 1.2, 0.6), ("mass", 1.07, 0.82)] {
        let Some(id) = fx.pool.kind(&format!("lava-geyser.{name}")) else { continue };
        let t = p.temperature;
        if white {
            fx.pool.set_temp(id, Some([t * a, t * b]));
        } else {
            fx.pool.set_temp(id, None);
            let k = (b / a).powi(3);
            let c1 = tinted(blackbody(t * b), p.tint);
            fx.pool.set_colors(id, tinted(blackbody(t * a), p.tint), LinearRgba::rgb(c1.red * k, c1.green * k, c1.blue * k));
        }
    }
    if let Some(id) = fx.pool.kind("lava-geyser.clot") {
        let e = fx.pool.kind_data(id).map_or(1.0, |d| d.kind.emissive.max(1e-3));
        let g = tinted(blackbody(p.temperature), p.tint);
        let k = 1.4 * (p.temperature / 1400.0).powi(4) / e;
        fx.pool.set_colors(id, z3d_engine::vfx::pool::parse_color("#15100c").unwrap_or(LinearRgba::BLACK), LinearRgba::rgb(g.red * k, g.green * k, g.blue * k));
    }
}

impl LavaGeyser {
    fn set_vent(&self, fx: &mut Fx, d: &Cast, p: &P) {
        let Some(i) = d.vent else { return };
        let depth = 0.9 + 1.6 * p.width;
        let half = d.r * 1.35 + 0.05;
        let time = fx.time;
        let sh = fx.shapes.get_mut(self.vents[i]);
        sh.visible = true;
        sh.transform = Transform::from_translation(d.pos.with_y(0.004)).with_scale(Vec3::new(half, 1.0, half));
        sh.params[0] = Vec4::new(d.pos.x, d.pos.z, 0.0, 0.0);
        sh.params[1] = Vec4::new(d.r, depth, depth * d.level, 0.16);
        sh.params[2] = Vec4::new(d.heat, p.temperature, p.intensity, time);
        sh.params[3] = Vec4::new(d.up, d.seed_f, d.crust, p.haze);
        sh.params[4] = Vec4::new(p.tint.red, p.tint.green, p.tint.blue, 0.0);
    }

    fn layout(&self, fx: &mut Fx, c: &CastCtx, p: &P, d: &mut Cast) {
        // the vent opens just short of the target, so the column stands beside it and the fan rains on it
        let a = Vec3::new(c.to.x - c.from.x, 0.0, c.to.z - c.from.z);
        let dist = a.length();
        d.pos = Vec3::new(c.to.x, 0.0, c.to.z);
        if dist > 2.5 {
            d.pos -= a * ((dist * 0.2).min(1.1) / dist);
        }
        d.seed_f = (c.seed % 997) as f32 / 997.0;
        // the spatter rampart: broken slabs heaved up round the mouth, leaning out
        let n = (p.rim.round() as usize).min(MAX_RIM);
        let r = p.width * 1.6 + 0.12;
        d.rim.clear();
        for k in 0..n {
            let ang = (k as f32 + 0.3 * fx.rand()) / n.max(1) as f32 * std::f32::consts::TAU;
            let radius = r * (0.55 + 0.35 * fx.rand()) + 0.1;
            let height = p.rim_height * (0.6 + 0.6 * fx.rand());
            let pos = Vec3::new(d.pos.x + ang.cos() * (r + radius * 0.5), 0.0, d.pos.z + ang.sin() * (r + radius * 0.5));
            let dir = (Vec3::new(ang.cos(), 0.0, ang.sin()) * (0.9 + 0.6 * fx.rand()) + Vec3::Y).normalize();
            let delay = 0.08 + 0.25 * fx.rand();
            let seed = (c.seed.wrapping_mul(37).wrapping_add(k as u32 * 7919)) & 0xff_ffff;
            d.rim.push(Rim { h: None, seed: if seed == 0 { 1 } else { seed }, pos, dir, height, radius, delay });
        }
    }

    fn spawn_rim(&self, fx: &mut Fx, p: &P, d: &mut Cast) {
        for s in d.rim.iter_mut() {
            let life = p.charge + 0.3 + p.duration + SUBSIDE * 0.5 + COOL * 0.6 - s.delay;
            s.h = fx.spikes.spawn(Spike { pos: s.pos, dir: s.dir, height: s.height, radius: s.radius, material: SpikeMaterial::Rock, delay: s.delay, rise: 0.7, life, crumble: 1.2, heat: 0.12, seed: Some(s.seed) });
        }
    }

    fn launch_bomb(&self, fx: &mut Fx, p: &P, d: &mut Cast, speed: f32) {
        let Some(i) = d.bombs.iter().position(|b| !b.alive) else { return };
        let Some(trail) = fx.trails.acquire() else { return };
        let a = fx.rand() * std::f32::consts::TAU;
        let tilt = 0.25 + 0.4 * fx.rand();
        let pos = d.pos.with_y(0.4);
        let vel = Vec3::new(a.cos() * tilt.sin(), tilt.cos(), a.sin() * tilt.sin()) * (speed * (0.75 + 0.3 * fx.rand()));
        d.bombs[i] = Bomb { trail: Some(trail), alive: true, pos, vel, t: 0.0 };
        if let Some(t) = fx.trails.get_mut(trail) {
            t.width = 0.09;
            t.intensity = 1.4 * p.intensity;
            t.glow = 2.0;
            t.glow_intensity = 0.15;
            t.fade_time = 0.09;
            t.spacing = 0.08;
            t.distortion = 0.0;
            t.color = light_color(p.temperature * 0.95, p.tint);
        }
        fx.trails.push(trail, pos);
        // the bomb itself flies in the pool along the same arc (a clot that crusts where it lands)
        let em = d.em.as_mut().unwrap();
        em.bomb.pos = pos;
        em.bomb.vel = vel;
        em.bomb.size_scale = 2.2;
        fx.pool.burst(&em.bomb, 1.0);
    }

    fn update_bombs(&self, fx: &mut Fx, p: &P, d: &mut Cast, dt: f32) {
        for i in 0..BOMBS {
            let mut b = d.bombs[i];
            if !b.alive {
                continue;
            }
            b.t += dt;
            b.vel.y -= 9.8 * dt;
            b.vel *= 1.0 - 0.04 * dt;
            b.pos += b.vel * dt;
            // it darkens as it flies
            if let Some(t) = b.trail {
                fx.trails.push(t, b.pos);
                if let Some(tr) = fx.trails.get_mut(t) {
                    tr.intensity = 1.4 * p.intensity * (1.0 - b.t * 0.3).max(0.25);
                }
            }
            let em = d.em.as_mut().unwrap();
            if b.t < 1.6 {
                em.smoke.pos = b.pos;
                em.smoke.vel = Vec3::new(0.0, 0.4, 0.0);
                em.smoke.size_scale = 0.22;
                fx.pool.rate(&mut em.smoke, 26.0 * p.plume, dt);
            }
            if b.pos.y <= 0.08 || b.t > 5.0 {
                if b.pos.y <= 0.08 {
                    // landing: a scorch and a puff of dust (the pool's clot crusts into a cinder there)
                    em.puff.pos = b.pos.with_y(0.1);
                    em.puff.vel = Vec3::new(0.0, 0.6, 0.0);
                    fx.pool.burst(&em.puff, 5.0 * p.bombs);
                    splat(fx, b.pos.x, b.pos.z, 0.45, Pattern::Radial, 0.9, 0.35, 0.35, ((i * 13 + 7) % 97) as f32, f32::NAN, f32::NAN, 0.0);
                }
                if let Some(t) = b.trail.take() {
                    fx.trails.release(t);
                }
                b.alive = false;
            }
            d.bombs[i] = b;
        }
    }

    fn fire(fx: &mut Fx, e: &mut Emitter, pos: Vec3, y: f32, speed: f32, n: f32) {
        e.pos = pos.with_y(y);
        e.axis = Vec3::Y;
        e.radial = speed;
        fx.pool.burst(e, n);
    }

    fn stream(fx: &mut Fx, e: &mut Emitter, pos: Vec3, y: f32, speed: f32, n: f32, dt: f32) {
        e.pos = pos.with_y(y);
        e.axis = Vec3::Y;
        e.radial = speed;
        fx.pool.rate(e, n, dt);
    }

    fn erupt(&self, fx: &mut Fx, c: &CastCtx, p: &P, d: &mut Cast) {
        d.erupted = true;
        d.te = 0.0;
        d.surge_v = 0.35 * p.surge;
        d.surge_t = 0.8;
        let hh = p.height;
        let v0 = v0_for(hh * 1.15);
        let pos = d.pos;
        {
            let em = d.em.as_mut().unwrap();
            // the burst: the first column overshoots, rock and bombs fly, a pulse of ash
            Self::fire(fx, &mut em.jet, pos, 0.1, v0, 520.0 * p.spatter);
            Self::fire(fx, &mut em.core, pos, 0.1, v0 * 0.4, 140.0 * p.spatter);
            Self::fire(fx, &mut em.mass, pos, 0.1, v0 * 0.6, 40.0 * p.spatter);
            Self::fire(fx, &mut em.spray, pos, 0.15, 5.0, 220.0 * p.spatter);
            Self::fire(fx, &mut em.clot, pos, 0.3, v0 * 0.7, 30.0 * p.bombs);
            Self::fire(fx, &mut em.rock, pos, 0.3, 6.5, 40.0 * p.bombs);
            Self::fire(fx, &mut em.chunk, pos, 0.3, 5.5, 8.0 * p.bombs);
            em.dust.pos = pos.with_y(0.15);
            em.dust.vel = Vec3::new(0.0, 0.3, 0.0);
            fx.pool.burst(&em.dust, 60.0);
            em.ash.pos = pos.with_y((hh * 0.55).max(0.8));
            em.ash.vel = Vec3::new(0.0, 3.2, 0.0);
            fx.pool.burst(&em.ash, 40.0 * p.plume);
        }
        for _ in 0..3 {
            self.launch_bomb(fx, p, d, v0 * 0.8);
        }
        // the floor: a radial crack network, heat and char, a magma pool glow at the vent
        splat(fx, pos.x, pos.z, 2.6, Pattern::Radial, 2.0, 0.5, 0.45, ((c.seed + 3) % 97) as f32, f32::NAN, f32::NAN, 0.0);
        splat(fx, pos.x, pos.z, 1.2, Pattern::Noise, 0.6, 0.6, 0.6, ((c.seed + 11) % 97) as f32, f32::NAN, f32::NAN, 0.0);
        fx.impacts.add(ImpactKind::Magma, pos.with_y(0.15), 1.5, 0.6, p.duration + SUBSIDE + COOL, Some(light_color(p.temperature, p.tint)));
        shock(fx, pos, 0.3, 5.5, 0.55, 0.06);
        // a pressure shell on everything loose, then the draft the column pulls
        d.shock = Some(fx.pool.add_force(Force::Shell { pos: pos.with_y(0.5), radius: 0.4, width: 1.4, strength: 30.0 }));
        d.shock_t = 0.0;
        d.draft = Some(fx.pool.add_force(Force::Push { pos: pos.with_y(-0.2), dir: Vec3::Y, speed: 3.5, radius: 1.3, length: hh + 3.0, grip: 0.9 }));
        // targets: the close ones catch fire
        let reach = 2.4 + p.width * 2.0;
        let hits: Vec<Entity> = fx.targets.iter().filter(|t| Vec2::new(t.pos.x - pos.x, t.pos.z - pos.z).length() < reach * 0.7).map(|t| t.entity).collect();
        for e in hits {
            fx.mark(e, |s| s.burn = s.burn.max(0.9));
        }
        fx.shake += 0.6 * p.shake + 0.25 * p.shake;
        if !fx.reduced {
            fx.punch.add(2.6, 0.12);
            fx.hitstop.start(0.05);
        }
        fx.flash.add(0.14 * p.intensity);
        if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            l.range = 9.0 + hh * 0.6;
            l.shadows = true;
            l.intensity = 20.0 * p.intensity;
            l.pos = pos.with_y(0.3);
            l.end = Some(pos.with_y(0.3 + hh * 0.5));
        }
    }
}

impl Spell for LavaGeyser {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let p = P::read(s, c.durations.charge);
        match phase {
            CastPhase::Charge => {
                retint(fx, &p);
                *d = Cast { em: Some(Em::new(fx.pool)), heat: 0.2, level: 1.0, crust: 0.6, bomb_t: 0.4, r: 0.02, ..default() };
                self.layout(fx, c, &p, d);
                c.durations.linger = p.duration + SUBSIDE + COOL;
                d.vent = (0..MAX_VENTS).find(|&i| !fx.shapes.get(self.vents[i]).visible);
                self.set_vent(fx, d, &p);
                self.spawn_rim(fx, &p, d);
                d.light = fx.lights.acquire();
                let pos = d.pos;
                if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.range = 5.0;
                    l.intensity = 0.0;
                    l.shadows = false;
                    l.color = light_color(p.temperature, p.tint);
                    l.pos = pos.with_y(0.35);
                }
            }
            CastPhase::Impact => self.erupt(fx, c, &p, d),
            CastPhase::Done => {
                for s in d.rim.iter_mut() {
                    if let Some(h) = s.h.take()
                        && fx.spikes.get(h).is_some_and(|st| st.seed == s.seed)
                    {
                        fx.spikes.release(h);
                    }
                }
                for b in d.bombs.iter_mut() {
                    if let Some(t) = b.trail.take() {
                        fx.trails.release(t);
                    }
                    b.alive = false;
                }
                if let Some(i) = d.vent.take() {
                    fx.shapes.get_mut(self.vents[i]).visible = false;
                }
                if let Some(i) = d.light.take() {
                    fx.lights.release(i);
                }
                for f in [d.shock.take(), d.draft.take()].into_iter().flatten() {
                    fx.pool.remove_force(f);
                }
            }
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let p = P::read(s, c.durations.charge);
        if d.em.is_none() {
            return;
        }
        let flick = 0.84 + 0.1 * (c.age * 23.0 + d.seed_f * 9.0).sin() * (c.age * 9.7).sin() + 0.06 * (c.age * 61.0).sin();
        let pos = d.pos;
        if !d.erupted {
            // the ground bulges and cracks; the mouth opens over rising magma
            let k = (c.t / c.durations.charge).min(1.0);
            d.r = (p.width * 1.25) * (0.15 + 0.85 * smooth(k / 0.7));
            d.level = 1.0 - 0.6 * smooth(k);
            d.heat = 0.35 + 0.6 * k;
            d.up = 0.5 * k;
            d.crust = 0.6 * (1.0 - k);
            self.set_vent(fx, d, &p);
            for s in &d.rim {
                if let Some(st) = s.h.and_then(|h| fx.spikes.get_mut(h))
                    && st.seed == s.seed
                {
                    st.heat = 0.12 + 0.2 * k;
                }
            }
            d.splat_t -= dt;
            if d.splat_t <= 0.0 {
                d.splat_t = 0.12;
                splat(fx, pos.x, pos.z, 0.6 + 1.8 * k, Pattern::Radial, 1.1 + 0.6 * k, 0.12 + 0.25 * k, 0.1, (c.seed % 97) as f32, f32::NAN, f32::NAN, 0.0);
            }
            let em = d.em.as_mut().unwrap();
            em.pebble.pos = pos.with_y(0.05);
            em.pebble.vel = Vec3::new(0.0, 1.6 + 1.6 * k, 0.0);
            fx.pool.rate(&mut em.pebble, 160.0 * k * p.bombs, dt);
            em.seep.pos = pos.with_y(0.05);
            em.seep.radius = 0.6 + 1.2 * k;
            em.seep.vel = Vec3::new(0.0, 1.2, 0.0);
            em.seep.size_scale = 1.0;
            fx.pool.rate(&mut em.seep, 30.0 * p.plume, dt);
            em.ember.pos = pos.with_y(0.1);
            em.ember.vel = Vec3::new(0.0, 2.0, 0.0);
            fx.pool.rate(&mut em.ember, 70.0 * k, dt);
            fx.shake += dt * 2.4 * p.shake * (0.3 + k);
            // a throat-clearing spurt just before the eruption
            if !d.spurt && k > 0.68 {
                d.spurt = true;
                Self::fire(fx, &mut em.core, pos, 0.1, 4.5, 50.0 * p.spatter);
                Self::fire(fx, &mut em.spray, pos, 0.1, 3.5, 70.0 * p.spatter);
                Self::fire(fx, &mut em.jet, pos, 0.1, v0_for(1.2), 60.0 * p.spatter);
                fx.shake += 0.12 * p.shake;
            }
            if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                l.intensity = 6.0 * p.intensity * k * k * flick;
            }
            return;
        }

        d.te += dt;
        let te = d.te;
        let dur = p.duration;
        // the fountain: full, then dies back over SUBSIDE; surges ride on top
        d.env = 1.0 - smooth((te - dur) / SUBSIDE);
        let cool = smooth((te - dur - SUBSIDE * 0.5) / COOL);
        d.surge_t -= dt;
        if d.surge_t <= 0.0 && d.env > 0.3 {
            d.surge_t = (0.9 + 0.9 * fx.rand()) / p.surge.sqrt().max(0.35);
            d.surge_v = d.surge_v.max((0.15 + 0.3 * fx.rand()) * p.surge);
            if p.surge > 1.4 {
                let em = d.em.as_mut().unwrap();
                em.ash.pos = pos.with_y((d.h * 0.55).max(0.8));
                em.ash.vel = Vec3::new(0.0, 3.2, 0.0);
                fx.pool.burst(&em.ash, 12.0 * p.plume * p.surge);
            }
        }
        d.surge_v *= (-dt / 0.45).exp();
        let wob = 0.86 + 0.08 * (c.age * 3.1 + d.seed_f * 7.0).sin() + 0.06 * (c.age * 7.3).sin();
        d.h = p.height * d.env * wob * (1.0 + d.surge_v);
        let env = d.env;
        let v0 = v0_for(d.h);
        if env > 0.01 {
            let r_mass = fx.rand();
            let em = d.em.as_mut().unwrap();
            em.jet.radius = p.width * 0.75;
            em.fan.radius = p.width * 0.75;
            em.mass.radius = p.width * 0.5;
            em.core.radius = p.width * 0.55;
            Self::stream(fx, &mut em.jet, pos, 0.1, v0, 1300.0 * p.spatter * env * (0.7 + 0.6 * d.surge_v), dt);
            Self::stream(fx, &mut em.jet, pos, 0.1, v0 * 0.72, 300.0 * p.spatter * env, dt);
            // the falling curtain spreads wide
            Self::stream(fx, &mut em.fan, pos, 0.1, v0 * 0.88, 420.0 * p.spatter * env, dt);
            Self::stream(fx, &mut em.mass, pos, 0.1, v0 * (0.55 + 0.15 * r_mass), 70.0 * p.spatter * env, dt);
            Self::stream(fx, &mut em.core, pos, 0.1, v0 * 0.3 + 1.0, 500.0 * p.spatter * env, dt);
            Self::stream(fx, &mut em.spray, pos, 0.15, 3.0 + 2.0 * env, 120.0 * p.spatter * env, dt);
            Self::stream(fx, &mut em.clot, pos, 0.3, v0 * 0.7, 16.0 * p.bombs * env * (1.0 + 2.0 * d.surge_v), dt);
            em.ember.pos = pos.with_y(0.4 + d.h * 0.3);
            em.ember.vel = Vec3::new(0.0, 3.0, 0.0);
            fx.pool.rate(&mut em.ember, 90.0 * env, dt);
            d.bomb_t -= dt;
            if d.bomb_t <= 0.0 && env > 0.4 && p.bombs > 0.0 {
                d.bomb_t = (0.35 + 0.6 * fx.rand()) / p.bombs;
                self.launch_bomb(fx, &p, d, v0 * 0.8);
            }
        } else if cool < 0.8 {
            // last gasps: the vent spits now and then
            d.bomb_t -= dt;
            if d.bomb_t <= 0.0 {
                d.bomb_t = 0.3 + 0.5 * fx.rand();
                let em = d.em.as_mut().unwrap();
                Self::fire(fx, &mut em.spray, pos, 0.1, 2.5, 18.0 * p.spatter * (1.0 - cool));
            }
        }
        // the plume: the sustained gas column over the fountain, and heat haze
        let strength = env.max(0.25 * (1.0 - cool));
        if strength > 0.01 {
            let top = d.h.max(1.2);
            let em = d.em.as_mut().unwrap();
            em.gas.pos = pos.with_y(top * 0.45 + 0.4);
            em.gas.vel = Vec3::new(0.0, 2.4, 0.0);
            em.gas.size_scale = 0.8 + 0.25 * top / 6.0;
            fx.pool.rate(&mut em.gas, 40.0 * p.plume * strength, dt);
            if p.haze > 0.0 {
                em.haze.pos = pos.with_y(0.5);
                em.haze.vel = Vec3::new(0.0, 1.4, 0.0);
                fx.pool.rate(&mut em.haze, 36.0 * p.haze * strength, dt);
            }
        }
        self.update_bombs(fx, &p, d, dt);

        // the vent drains as the fountain dies, then crusts and cools
        d.level = 0.4 + 0.45 * (1.0 - env);
        d.up = env * (0.6 + 0.4 * d.surge_v);
        d.heat = (0.85 + 0.15 * env) * (1.0 - 0.75 * cool) * (0.95 + 0.05 * flick);
        d.crust = 0.35 * (1.0 - env) + 0.65 * cool;
        d.r = p.width * 1.25 * (1.0 - 0.25 * cool);
        self.set_vent(fx, d, &p);
        for s in &d.rim {
            if let Some(st) = s.h.and_then(|h| fx.spikes.get_mut(h))
                && st.seed == s.seed
            {
                st.heat = 0.38 * d.heat * (1.0 - cool);
            }
        }
        d.splat_t -= dt;
        if d.splat_t <= 0.0 && d.heat > 0.1 {
            d.splat_t = 0.3;
            splat(fx, pos.x, pos.z, 1.3, Pattern::Radial, 0.0, 0.35 * d.heat * (1.0 - cool), 0.04, (c.seed % 97) as f32, f32::NAN, f32::NAN, 0.0);
        }
        // forces: the pressure shell expands and goes; the draft follows the column
        if let Some(f) = d.shock {
            d.shock_t += dt;
            fx.pool.set_force(f, Force::Shell { pos: pos.with_y(0.5), radius: 0.4 + 8.0 * (d.shock_t / 0.6).min(1.0).powf(0.6), width: 1.4, strength: 30.0 * (1.0 - d.shock_t / 0.6) });
            if d.shock_t > 0.6 {
                fx.pool.remove_force(f);
                d.shock = None;
            }
        }
        if let Some(f) = d.draft {
            fx.pool.set_force(f, Force::Push { pos: pos.with_y(-0.2), dir: Vec3::Y, speed: 3.5, radius: 1.3, length: d.h + 3.0, grip: 0.9 * env });
        }
        // fallout: whatever stands under the fan burns
        if env > 0.3 {
            let fan = 0.8 + d.h * 0.18;
            let hits: Vec<Entity> = fx.targets.iter().filter(|t| Vec2::new(t.pos.x - pos.x, t.pos.z - pos.z).length() < fan).map(|t| t.entity).collect();
            for e in hits {
                fx.mark(e, |s| s.burn = s.burn.max(0.6 * env));
            }
        }
        fx.shake += dt * 1.2 * p.shake * env * (0.5 + d.surge_v);
        // the column is a vertical lamp: brighter and taller with each surge
        let hh = d.h;
        let (heat, surge) = (d.heat, d.surge_v);
        if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            l.end = Some(pos.with_y(0.3 + hh.max(0.3) * 0.5));
            l.intensity = (l.intensity * (-dt / 0.25).exp()).max((16.0 * env * (1.0 + 0.6 * surge) + 2.5 * heat * (1.0 - cool)) * p.intensity * flick);
        }
    }
}
