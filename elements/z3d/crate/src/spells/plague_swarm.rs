//! Plague Swarm (the acid hero), after Ultra Elements' plague-swarm.js: thousands of
//! bioluminescent insects flocking for real (particle-in-cell boids on a 32³ grid, a goal field and
//! curl turbulence; the engine's `vfx::swarm`, on the CPU here where the original ran on the GPU).
//!
//! - Anticipation: the swarm boils out of the caster's focus and churns into a murmuration overhead.
//! - Release: it pours off the cloud in a river that swoops over onto the target.
//! - Impact: it wraps the target in a spinning ball, a share lands and crawls on it, the lanterns
//!   sync into flash waves, and the target corrodes: dissolve, acid pooling under it, sizzle,
//!   drips and fumes, two orbiting green lights throwing its shadow round the floor.
//! - Aftermath: the swarm lifts off and scatters; a share die and drop, their lights going out.

use std::sync::Mutex;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::pool::Drawn;
use z3d_engine::vfx::swarm::{Agent, Swarm, SwarmBehaviour, SwarmGrid, curl3, hash12, hash31, hash41, noise3, random_in_sphere, random_on_sphere, smoothstep, swarm_hash2, swarm_hash3};
use z3d_engine::vfx::{Emitter, Force, Shape, Style};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

/// Insects (the original's high tier is 128²; the CPU runs half of it).
pub const COUNT: usize = 8192;
const CHARGE: f32 = 2.0;
const IMPACT: f32 = 1.8;
const SWOOP: f32 = 1.2;
const DELAY: f32 = 0.85;
const OWNER: &str = "plague-swarm";

fn ease(x: f32) -> f32 {
    if x <= 0.0 {
        0.0
    } else if x >= 1.0 {
        1.0
    } else {
        x * x * (3.0 - 2.0 * x)
    }
}

/// What the sim reads each step (the original's uniforms).
#[derive(Clone, Copy, Default)]
struct Uniforms {
    time: f32,
    leader: Vec4,
    leader_v: Vec3,
    target: Vec4,
    mode: Vec4,
    flock: Vec4,
    mov: Vec4,
    spawn: Vec4,
    dummy: Vec4,
    dummy_top: f32,
    clock: Vec4,
    path_a: Vec4,
    path_m: Vec4,
    path_b: Vec4,
    stream: Vec4,
}

/// The target as a capsule (a game's own mesh stands in for the original's dummy).
fn dummy_sdf(u: &Uniforms, p: Vec3) -> f32 {
    let a = u.dummy.truncate() + Vec3::Y * 0.35;
    let b = Vec3::new(u.dummy.x, (u.dummy_top - 0.35).max(a.y), u.dummy.z);
    let pa = p - a;
    let ba = b - a;
    let h = (pa.dot(ba) / ba.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (pa - ba * h).length() - 0.35
}

fn dummy_normal(u: &Uniforms, p: Vec3) -> Vec3 {
    let e = 0.01;
    Vec3::new(
        dummy_sdf(u, p + Vec3::X * e) - dummy_sdf(u, p - Vec3::X * e),
        dummy_sdf(u, p + Vec3::Y * e) - dummy_sdf(u, p - Vec3::Y * e),
        dummy_sdf(u, p + Vec3::Z * e) - dummy_sdf(u, p - Vec3::Z * e),
    )
    .normalize_or(Vec3::Y)
}

fn path_at(u: &Uniforms, s: f32) -> Vec3 {
    let s = s.clamp(0.0, 1.0);
    let k = s * s * (3.0 - 2.0 * s) * 0.6 + s * s * 0.4;
    let i = 1.0 - k;
    u.path_a.truncate() * (i * i) + u.path_m.truncate() * (2.0 * i * k) + u.path_b.truncate() * (k * k)
}

struct Behaviour<'a> {
    u: Uniforms,
    pool: &'a z3d_engine::vfx::ParticlePool,
}

impl SwarmBehaviour for Behaviour<'_> {
    fn spawn(&mut self, idx: usize, h: Vec4, p: &mut Vec3, v: &mut Vec3) {
        let u = &self.u;
        let r = hash31(idx as f32 * 1.37 + u.time * 13.1);
        let d = random_on_sphere(Vec2::new(r.x, r.y));
        *p = u.spawn.truncate() + d * u.spawn.w * (0.4 + 0.6 * r.z);
        let tang = (Vec3::Y.cross(d) + 1e-4).normalize();
        *v = (tang * 3.2 + Vec3::Y * 2.2 + d * 1.4 + (u.leader.truncate() - *p).normalize_or_zero() * 1.5) * (0.7 + 0.6 * h.y);
    }

    fn step(&mut self, grid: &SwarmGrid, idx: usize, h: Vec4, a: &mut Agent, dt: f32) {
        let u = self.u;
        let (h2, h3) = (swarm_hash2(idx), swarm_hash3(idx));
        let (p, v) = (&mut a.pos, &mut a.vel);
        if a.state >= 4 {
            *v = Vec3::ZERO;
            if a.age > 2.6 {
                a.state = 5;
            }
            return;
        }
        if a.state == 3 {
            *v += (Vec3::new(0.0, -9.81, 0.0) + curl3(*p * 0.9 + h.truncate()) * 3.0) * dt;
            *v *= (-1.4 * dt).exp();
            *p += *v * dt;
            if p.y < 0.006 {
                p.y = 0.006;
                *v = Vec3::ZERO;
                a.state = 4;
                a.age = 0.0;
            }
            return;
        }
        let lift = u.mode.y > 0.05 || u.dummy.w < 0.5;
        if a.state == 2 {
            let n = dummy_normal(&u, *p);
            let w = curl3(*p * 1.7 + Vec3::new(h.y, h.z, h.w) * 9.0 + u.time * 0.12);
            *v = (w - n * w.dot(n)) * 0.09;
            *p += *v * dt;
            *p -= n * (dummy_sdf(&u, *p) - 0.008);
            let hop = hash12(Vec2::new(idx as f32, (u.time * 3.0).floor()));
            if lift || hop < 0.004 || dummy_sdf(&u, *p) > 0.1 {
                a.state = 1;
                *v = n * (2.0 + 2.0 * h.z) + w * 0.5;
            }
            return;
        }
        // flying: each insect runs late along the river by its own delay
        let ti = u.path_m.w - h2.z * u.stream.x;
        let s_path = (ti - u.path_b.w) / u.path_a.w;
        let env = smoothstep(0.78, 1.12, s_path) * u.mode.x;
        let dis = u.mode.y;
        let cruise = u.mov.x * (0.75 + 0.5 * h.y);
        let mut acc = grid.boids(*p, *v, u.flock, u.mov.w);
        // goal 1: a slot on a folding, precessing membrane (a murmuration is a sheet)
        let t = u.time;
        let r0 = h3.x.sqrt();
        let th = h3.y * std::f32::consts::TAU;
        let mut o = Vec3::new(r0 * th.cos(), (h3.z - 0.5) * 0.2, r0 * th.sin());
        o.y += 0.42 * (2.1 * o.x + 1.3 * t).sin() + 0.3 * (1.7 * o.z - 0.9 * t + 1.7).sin() + 0.3 * o.x * o.z * (0.7 * t).sin();
        let (ys, tilt) = (0.5 * t, 0.55 * (0.42 * t).sin() + 0.3);
        let (sx, sz) = (o.x * (1.0 + 0.4 * (0.6 * t).sin()), o.z * (1.0 - 0.3 * (0.6 * t).sin()));
        o.x = ys.cos() * sx + ys.sin() * sz;
        o.z = -ys.sin() * sx + ys.cos() * sz;
        let (ox, oy) = (o.x, o.y);
        o.x = tilt.cos() * ox + tilt.sin() * oy;
        o.y = -tilt.sin() * ox + tilt.cos() * oy;
        o += 0.22 * curl3(o * 0.3 + Vec3::new(0.13, t * 0.04, 0.71));
        let mut goal = u.leader.truncate() + o * u.leader.w;
        let mut lv = u.leader_v;
        if s_path > 0.0 {
            let e = 0.02 / u.path_a.w;
            let pp = path_at(&u, s_path);
            lv = (pp - path_at(&u, s_path - e)) / 0.02;
            goal = pp + random_in_sphere(Vec3::new(h3.x, h3.z, h3.w)) * u.stream.y * (0.6 + 0.4 * (s_path * 9.0 + h.z * 6.0).sin());
        }
        let mut dc = (goal - *p) * 2.0;
        let dl = dc.length();
        if dl > cruise * 1.7 {
            dc *= cruise * 1.7 / dl;
        }
        let d_cloud = dc + lv;
        // goal 2: a lumpy, breathing ball round the target, each insect on its own tilted orbit
        let rr = *p - u.target.truncate();
        let rs = rr / Vec3::new(1.0, 1.3, 1.0);
        let dist = rs.length().max(1e-3);
        let mut ax = (Vec3::new(h2.x - 0.5, 0.45 + h.w, h3.w - 0.5) * Vec3::new(2.4, 1.0, 2.4)).normalize();
        if h3.z < 0.12 {
            ax = -ax;
        }
        let lump = noise3(rs / dist * 0.35 + Vec3::new(t * 0.05, 0.0, 0.31)) - 0.5;
        let stray = h2.x > 0.84;
        let shell_r = u.target.w * (1.0 + 0.1 * (t * 1.6 + h.x * 0.8).sin()) * (1.0 + 1.6 * lump) * if stray { 1.5 + 1.1 * h3.x } else { 0.42 + 0.73 * h3.x.powf(0.7) };
        let tang = (ax.cross(rr) + 1e-4).normalize();
        let vt = u.mov.y * (0.6 + 0.6 * h.w) * if stray { 0.7 } else { 1.0 };
        let mut d_env = tang * vt + (rs / dist) * (shell_r - dist) * 4.0;
        let q = rr - ax * rr.dot(ax);
        let qr = q.length().max(0.25);
        acc -= q / qr * (vt * vt / qr) * env * (1.0 - dis);
        acc += curl3(*p * 2.2 + Vec3::new(h.z, h.x, h.y) * 13.0 + Vec3::splat(t * 1.3)) * u.flock.w * 7.0 * env;
        let lander = h2.w < u.mode.z && u.dummy.w > 0.5 && dis < 0.05;
        if lander {
            let dd = dummy_sdf(&u, *p);
            let nn = dummy_normal(&u, *p);
            d_env = d_env.lerp(-nn * (dd * 4.0).clamp(0.5, cruise.max(0.5)) + tang * 0.6, smoothstep(1.4, 0.35, dd));
            if dd < 0.025 && env > 0.9 {
                a.state = 2;
                *v *= 0.05;
                return;
            }
        }
        // goal 3: dispersal, up and away from the target
        let d_out = (rr * Vec3::new(1.0, 0.3, 1.0) + Vec3::new(0.0, 0.7 + h.x, 0.0) + 1e-3).normalize() * cruise * 1.5;
        let desired = d_cloud.lerp(d_env, env).lerp(d_out, dis);
        acc += u.mov.z * (1.0 + 1.3 * env) * (desired - *v);
        acc += curl3(*p * 0.06 + Vec3::new(0.0, t * 0.025, 0.0)) * u.flock.w * 3.0;
        acc += curl3(*p * 0.85 + h.truncate() * 7.0 + Vec3::splat(t * 0.37)) * u.flock.w * 4.5;
        let sp = v.length();
        acc += (*v / sp.max(1e-3)) * (cruise - sp) * 1.5;
        // the world: the floor; other effects' forces
        let dw = p.y;
        if dw < 0.7 {
            acc += Vec3::Y * (0.7 - dw) * 28.0;
        }
        let mut kill = false;
        acc += self.pool.force_accel(*p, *v, &mut kill) * u.clock.y;
        *v += acc * dt;
        let sp = v.length();
        if sp > cruise * 2.3 {
            *v *= cruise * 2.3 / sp;
        }
        *p += *v * dt;
        if p.y < 0.02 {
            p.y = 0.02;
            v.y -= v.y.min(0.0) * 1.3;
        }
        if dis > 0.0 && h2.y < u.mode.w && u.clock.x > h2.z * 1.5 {
            a.state = 3;
            a.age = 0.0;
            *v *= 0.5;
        }
    }
}

/// 0..1: a firefly flash (40 ms rise, ~150 ms decay) over a dim glow, phase-locked into waves.
fn lantern(u: &Uniforms, look: Vec4, idx: usize, p: Vec3, st: u8, age: f32) -> f32 {
    let h3 = hash41(idx as f32 * 0.271_828_1 + 5.1);
    let mut ph = (h3.y + u.time * (0.55 + 0.6 * h3.x)).fract();
    let wave = ((p - u.target.truncate()).dot(Vec3::new(0.31, 0.62, 0.17)) * 0.55 - u.time * 0.8 + h3.w * 0.08).rem_euclid(1.0);
    let sync = look.w * if h3.z >= 0.25 { 1.0 } else { 0.0 };
    ph += (wave - ph) * sync;
    let flash = smoothstep(0.0, 0.035, ph) * (-(ph - 0.035).max(0.0) * 13.0).exp();
    let l = 0.018 + flash;
    match st {
        4 => l * 0.5 * (-age * 1.6).exp(),
        3 => l * (-age * 2.2).exp(),
        _ => l * look.z,
    }
}

struct State {
    swarm: Swarm,
    owner: u64,
    next: u64,
    drawn: Vec<Drawn>,
}

pub struct Kit {
    state: Mutex<State>,
}

#[derive(Default)]
pub struct Cast {
    id: u64,
    ph: f32,
    side: f32,
    hold: f32,
    next_splat: f32,
    next_hit: f32,
    arrived: bool,
    dispersed: bool,
    l0: Option<usize>,
    l1: Option<usize>,
    vortex: Option<usize>,
    lead: Vec3,
    centroid: Vec3,
    cloud0: Vec3,
    mid: Vec3,
    tc: Vec3,
    pa: Vec3,
    sizzle: Option<Emitter>,
    drip: Option<Emitter>,
    fume: Option<Emitter>,
    stain: Option<Emitter>,
}

pub fn kit(_file: &SpellFile, _fx: &mut Fx) -> Kit {
    Kit { state: Mutex::new(State { swarm: Swarm::new(COUNT), owner: 0, next: 1, drawn: Vec::new() }) }
}

struct P {
    count: f32,
    size: f32,
    speed: f32,
    glow: f32,
    sync: f32,
    flock: f32,
    turbulence: f32,
    radius: f32,
    landing: f32,
    hold: f32,
    corrosion: f32,
    color: LinearRgba,
    color2: LinearRgba,
    chitin: LinearRgba,
}

impl P {
    fn read(s: &toml::Table) -> P {
        P {
            count: number(s, "count", 1.0),
            size: number(s, "size", 1.0),
            speed: number(s, "speed", 1.0),
            glow: number(s, "glow", 1.0),
            sync: number(s, "sync", 0.6),
            flock: number(s, "flock", 1.0),
            turbulence: number(s, "turbulence", 1.0),
            radius: number(s, "radius", 1.15),
            landing: number(s, "landing", 0.32),
            hold: number(s, "hold", 3.0),
            corrosion: number(s, "corrosion", 1.0),
            color: colour(s, "color", "#a8ff2a"),
            color2: colour(s, "color2", "#f0ff58"),
            chitin: colour(s, "chitin", "#262619"),
        }
    }
}

fn cloud_at(c: &CastCtx, d: &Cast, t: f32) -> Vec3 {
    let t = t.min(CHARGE);
    let k = ease(t / 1.3);
    let mut out = c.from.lerp(d.cloud0, k);
    out.x += (t * 1.3 + d.ph).sin() * 0.6 * k;
    out.y += (t * 0.9).sin() * 0.3 * k;
    out
}

fn path_cpu(d: &Cast, s: f32) -> Vec3 {
    let s = s.clamp(0.0, 1.0);
    let k = s * s * (3.0 - 2.0 * s) * 0.6 + s * s * 0.4;
    let i = 1.0 - k;
    d.pa * (i * i) + d.mid * (2.0 * i * k) + d.tc * (k * k)
}

fn emitter(fx: &Fx, kind: &str, shape: Shape, radius: f32, spread: f32) -> Option<Emitter> {
    fx.pool.kind(kind).map(|k| Emitter::new(k, shape, radius, spread, 0.0))
}

fn release_all(fx: &mut Fx, d: &mut Cast) {
    for l in [d.l0.take(), d.l1.take()].into_iter().flatten() {
        fx.lights.release(l);
    }
    if let Some(v) = d.vortex.take() {
        fx.pool.remove_force(v);
    }
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let p = P::read(s);
        match phase {
            CastPhase::Charge => {
                let mut st = self.state.lock().unwrap();
                st.swarm.reset();
                d.id = st.next;
                st.next += 1;
                st.owner = d.id;
                drop(st);
                d.ph = (c.seed % 100) as f32 * 0.0628;
                d.side = if c.seed % 2 == 1 { 1.0 } else { -1.0 };
                d.hold = p.hold;
                c.durations.linger = p.hold + 5.0;
                d.next_splat = 0.0;
                d.next_hit = 0.0;
                d.arrived = false;
                d.dispersed = false;
                d.l0 = fx.lights.acquire();
                if let Some(l) = d.l0.and_then(|i| fx.lights.get_mut(i)) {
                    l.range = 7.0;
                    l.intensity = 0.0;
                    l.shadows = true;
                    l.color = p.color;
                }
                d.cloud0 = c.from + Vec3::new(0.0, 2.6, -2.4);
                let ty = if c.target.is_some() { 1.0 } else { c.to.y.max(0.9) };
                d.tc = Vec3::new(c.to.x, ty, c.to.z);
                d.mid = d.cloud0.lerp(d.tc, 0.5) + Vec3::new(d.side * 5.5, 1.4, 0.0);
                d.lead = cloud_at(c, d, 0.0);
                d.centroid = d.lead;
                d.pa = cloud_at(c, d, CHARGE);
                d.sizzle = emitter(fx, "acid.sizzle", Shape::Line, 0.26, 0.6);
                d.drip = emitter(fx, "acid.drip", Shape::Disk, 0.26, 0.15);
                d.fume = emitter(fx, "acid.fume", Shape::Line, 0.22, 0.3);
                d.stain = emitter(fx, "acid.sizzle", Shape::Disk, 1.0, 0.5);
            }
            CastPhase::Done => {
                release_all(fx, d);
                let mut st = self.state.lock().unwrap();
                if st.owner == d.id {
                    st.owner = 0;
                    st.swarm.reset();
                    fx.pool.set_external(OWNER, Vec::new());
                }
            }
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let mut st = self.state.lock().unwrap();
        if st.owner != d.id {
            release_all(fx, d);
            return;
        }
        let p = P::read(s);
        let t = c.age;
        let swoop = SWOOP / p.speed.sqrt();
        let t_env = CHARGE + swoop;
        let t_dis = CHARGE + IMPACT + d.hold;
        let target = c.target.map(|i| fx.targets[i]);
        let prev = d.lead;
        d.lead = cloud_at(c, d, t);
        let lv = if dt > 0.0 { (d.lead - prev) / dt } else { Vec3::ZERO };
        let env = ease((t - (t_env - 0.2)) / (DELAY + 0.4));
        let dis = ease((t - t_dis) / 0.6);
        let cloud_r = 0.6 + 2.2 * ease(t / 1.6);
        let r = p.radius * (0.8 + 0.2 * p.count.cbrt());
        let landing = ease((t - t_env) / 1.2) * p.landing;
        let fade_fly = 1.0 - ease((t - t_dis - 1.2) / 2.2);
        let look = Vec4::new(p.size, p.glow, fade_fly, p.sync * ease((t - t_env) / 1.5) * (1.0 - dis));
        let mut u = Uniforms {
            time: fx.time,
            leader: d.lead.extend(cloud_r * p.count.cbrt()),
            leader_v: lv,
            target: d.tc.extend(r),
            mode: Vec4::new(if t > CHARGE { 1.0 } else { 0.0 }, dis, if target.is_some() { landing } else { 0.0 }, 0.32),
            flock: Vec4::new(1.6 * p.flock, 7.0 * p.flock, 2.2 * p.flock, p.turbulence),
            mov: Vec4::new(5.0 * p.speed, 3.4 * p.speed, 2.6, 14.0),
            spawn: c.from.extend(0.22),
            clock: Vec4::new(if t > t_dis { t - t_dis } else { -1.0 }, 0.15, 0.0, 0.0),
            path_a: d.pa.extend(swoop),
            path_m: d.mid.extend(t),
            path_b: d.tc.extend(CHARGE),
            stream: Vec4::new(DELAY, 0.75 * p.count.cbrt(), 0.0, 0.0),
            ..default()
        };
        if let Some(tg) = target {
            u.dummy = Vec4::new(tg.pos.x, tg.pos.y, tg.pos.z, if dis > 0.05 { 0.0 } else { 1.0 });
            u.dummy_top = tg.top;
        }
        // where the swarm is: the grid follows it
        let s_mid = (t - DELAY * 0.5 - CHARGE) / swoop;
        let want = if t < CHARGE {
            d.lead
        } else if s_mid < 1.0 {
            path_cpu(d, s_mid)
        } else {
            d.tc
        };
        d.centroid = d.centroid.lerp(want, 1.0 - (-dt * 4.0).exp());
        let gs = if t < CHARGE { (5.0 + cloud_r * 3.2).min(14.0) } else { 16.0 - 9.5 * env };
        let cell = gs / 32.0;
        *st.swarm.grid_box() = Vec4::new(d.centroid.x - gs / 2.0, (d.centroid.y - gs * 0.42).max(-0.3), d.centroid.z - gs / 2.0, cell);
        st.swarm.spawn_frac = p.count * ease(t / 1.1);
        let st = &mut *st;
        st.swarm.step(&mut Behaviour { u, pool: fx.pool }, dt.min(1.0 / 30.0));

        // draw: a lantern streak and a dark chitin body per insect
        let (glow_a, glow_b) = (Vec3::new(p.color.red, p.color.green, p.color.blue) * 18.0, Vec3::new(p.color2.red, p.color2.green, p.color2.blue) * 18.0);
        let mut drawn = std::mem::take(&mut st.drawn);
        drawn.clear();
        for (idx, a) in st.swarm.agents.iter().enumerate() {
            if a.state == 0 || a.state == 5 {
                continue;
            }
            let h = z3d_engine::vfx::swarm::swarm_hash(idx);
            let l = lantern(&u, look, idx, a.pos, a.state, a.age);
            let sp = a.vel.length();
            let fwd = if sp > 0.02 { a.vel / sp } else { Vec3::Y };
            let len = 0.04 * p.size * (0.75 + 0.5 * h.z);
            let head = a.pos - fwd * len * 0.3;
            let tail = head - a.vel * (1.0 / 120.0) - fwd * len * 0.12;
            let col = glow_a.lerp(glow_b, h.w * h.w) * l * p.glow;
            if l > 1e-3 {
                drawn.push(Drawn { pos: head, tail: tail - head, size: len * (0.2 + 0.12 * l), color: LinearRgba::rgb(col.x, col.y, col.z), alpha: 1.0, emissive: 1.0, style: Style::Glow, seed: h.x, density: 0.0, erosion: 0.0, light_response: 0.0, smoke: 0.0, smoke_albedo: 0.0 });
            }
            let body_a = if a.state >= 3 { 1.0 } else { fade_fly };
            if body_a > 0.02 {
                drawn.push(Drawn { pos: a.pos, tail: Vec3::ZERO, size: len * 0.8, color: p.chitin, alpha: 0.9 * body_a, emissive: 0.0, style: Style::Media, seed: h.y, density: 150.0, erosion: 0.0, light_response: 1.0, smoke: 0.0, smoke_albedo: 0.0 });
            }
        }
        fx.pool.set_external(OWNER, drawn);
        st.drawn = Vec::new();

        // lights: the swarm's glow, then two lights orbiting the target with the ball
        let alive = (st.swarm.spawn_frac / p.count.max(1e-3)).min(1.0) * fade_fly;
        let base = 9.0 * p.glow * p.count.sqrt() * alive;
        let (tc, centroid) = (d.tc, d.centroid);
        if let Some(l) = d.l0.and_then(|i| fx.lights.get_mut(i)) {
            if env < 0.5 {
                l.pos = centroid;
                l.range = 6.0 + cloud_r * 1.5;
                l.intensity = base * 1.25;
            } else {
                let a = t * 2.1 + d.ph;
                l.pos = Vec3::new(tc.x + a.cos() * r * 1.1, tc.y + 0.6 + 0.25 * (t * 1.3).sin(), tc.z + a.sin() * r * 1.1);
                l.range = 7.0;
                l.intensity = base * 0.6;
            }
            l.color = p.color;
        }
        if env > 0.5 && d.l1.is_none() && !d.dispersed {
            d.l1 = fx.lights.acquire();
            if let Some(l) = d.l1.and_then(|i| fx.lights.get_mut(i)) {
                l.range = 7.0;
                l.shadows = true;
                let c2 = Vec3::new(p.color2.red, p.color2.green, p.color2.blue).lerp(Vec3::new(p.color.red, p.color.green, p.color.blue), 0.5);
                l.color = LinearRgba::rgb(c2.x, c2.y, c2.z);
            }
        }
        if let Some(l) = d.l1.and_then(|i| fx.lights.get_mut(i)) {
            let a = t * 2.1 + d.ph + std::f32::consts::PI;
            l.pos = Vec3::new(tc.x + a.cos() * r * 1.1, tc.y + 0.35, tc.z + a.sin() * r * 1.1);
            l.intensity = base * 0.6 * env;
        }

        // arrival: the ball wraps the target, the corrosion starts
        if !d.arrived && t > t_env - 0.1 {
            d.arrived = true;
            if !fx.reduced {
                fx.shake += 0.12;
            }
            fx.impacts.add(ImpactKind::Acid, tc, 1.3 * p.radius, 0.9 * p.corrosion, p.hold + 4.0, Some(p.color));
            d.vortex = Some(fx.pool.add_force(Force::Vortex { pos: Vec3::new(tc.x, 0.0, tc.z), axis: Vec3::Y, radius: 0.9 * p.radius, circulation: 6.0 * p.speed, lift: 0.7, inflow: 0.2, height: 3.2 }));
        }
        let eating = env > 0.6 && dis < 0.5;
        if eating {
            let k = ((t - t_env) / d.hold).min(1.0);
            if let Some(tg) = target {
                let v = (p.corrosion * (0.12 + 0.62 * k)).min(0.92);
                fx.mark(tg.entity, |s| s.dissolve = s.dissolve.max(v));
            }
            d.next_splat -= dt;
            if d.next_splat <= 0.0 {
                d.next_splat = 0.3;
                fx.ground.splat(Splat { x: tc.x, z: tc.z, radius: (0.55 + 0.9 * k) * p.radius, acid: 0.16 * p.corrosion, pattern: Pattern::Noise, seed: (c.seed as f32 + t * 31.0) % 97.0, ..default() });
            }
            if let Some(tg) = target {
                let hgt = tg.pos.y + (tg.top - tg.pos.y) * 0.75 + 0.1 * (t * 3.0).sin();
                if let Some(e) = d.sizzle.as_mut() {
                    e.pos = Vec3::new(tg.pos.x, tg.pos.y + 0.65, tg.pos.z);
                    e.end = Vec3::new(tg.pos.x, hgt, tg.pos.z);
                    fx.pool.rate(e, 170.0 * p.corrosion * k + 30.0, dt);
                }
                if let Some(e) = d.fume.as_mut() {
                    e.pos = Vec3::new(tg.pos.x, tg.pos.y + 0.7, tg.pos.z);
                    e.end = Vec3::new(tg.pos.x, hgt, tg.pos.z);
                    fx.pool.rate(e, 26.0 * p.corrosion, dt);
                }
                if let Some(e) = d.drip.as_mut() {
                    e.pos = Vec3::new(tg.pos.x, tg.pos.y + 0.72, tg.pos.z);
                    e.vel = Vec3::new(0.0, -0.3, 0.0);
                    fx.pool.rate(e, 34.0 * p.corrosion * k, dt);
                }
            }
            if let Some(e) = d.stain.as_mut() {
                e.pos = Vec3::new(tc.x, 0.03, tc.z);
                e.radius = 0.9 * p.radius;
                fx.pool.rate(e, 40.0 * p.corrosion * k, dt);
            }
        }
        if let Some(v) = d.vortex {
            fx.pool.set_force(v, Force::Vortex { pos: Vec3::new(tc.x, 0.0, tc.z), axis: Vec3::Y, radius: 0.9 * p.radius, circulation: 6.0 * p.speed * env * (1.0 - dis), lift: 0.7, inflow: 0.2, height: 3.2 });
        }
        if dis > 0.05 && !d.dispersed {
            d.dispersed = true;
            if let Some(v) = d.vortex.take() {
                fx.pool.remove_force(v);
            }
            if !fx.reduced {
                fx.shake += 0.06;
            }
        }
        if fade_fly <= 0.01
            && let Some(l) = d.l1.take()
        {
            fx.lights.release(l);
        }
    }
}
