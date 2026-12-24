//! Ember Swarm (fire and arcane), after Ultra Elements' ember-swarm.js: thousands of homing embers
//! flocking for real (the engine's `vfx::swarm`: particle-in-cell boids, a goal field and curl
//! turbulence; on the CPU here where the original ran on the GPU).
//!
//! - Anticipation: embers lift off the floor and out of the focus into a slowly folding murmuration.
//! - Release: the sheet unwinds, in order, into one living ribbon: flat, twisting, undulating, its
//!   line light sweeping the floor, the airflow fanning each ember hotter.
//! - Impact: the ribbon winds round the target into a dense orbiting shell of hot streaks; a share
//!   sticks to the target and burns; the rest shed one by one, cooling into dark flakes that fall.
//! - Aftermath: the shell bursts, everything cools by the radiative law and drifts down as ash,
//!   leaving scorch and glowing specks.
//!
//! Every ember has its own blackbody temperature (T⁴ brightness), flicker and long-exposure
//! streak; the arcane is only magenta in the hottest cores. Its settings, presets and kinds are in
//! `ember-swarm.spell.toml`.

use std::f32::consts::TAU;
use std::sync::Mutex;

use z3d_engine::prelude::*;
use z3d_engine::vfx::bake::blackbody;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::pool::Drawn;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::swarm::{Agent, Swarm, SwarmBehaviour, SwarmGrid, curl3, hash31, hash41, noise3, random_on_sphere, smoothstep, swarm_hash, swarm_hash2, swarm_hash3};
use z3d_engine::vfx::{Emitter, Force, Shape, Style};

use super::fire::flash;
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

/// Embers (the original's high tier is 128²; the CPU runs half of it).
pub const COUNT: usize = 8192;
const CHARGE: f32 = 2.6;
const IMPACT: f32 = 1.6;
const SWOOP: f32 = 1.3;
const DELAY: f32 = 0.9;
const AFTER: f32 = 4.4;
const OWNER: &str = "ember-swarm";
/// The usual camera's vertical projection scale (a 50 degree field of view) and picture height,
/// for streak widths in pixels (the original reads them from the view).
const PROJ_Y: f32 = 2.144;
const VIEW_PX: f32 = 720.0;

fn ease(x: f32) -> f32 {
    if x <= 0.0 {
        0.0
    } else if x >= 1.0 {
        1.0
    } else {
        x * x * (3.0 - 2.0 * x)
    }
}

fn fract(x: f32) -> f32 {
    x - x.floor()
}

/// What the sim and the look read each step (the original's uniforms).
#[derive(Clone, Copy, Default)]
struct Uniforms {
    time: f32,
    leader: Vec4,
    leader_v: Vec3,
    target: Vec4,
    /// shell on, disperse, landing share, attrition share
    mode: Vec4,
    flock: Vec4,
    /// cruise, orbit speed, steering gain, rest density
    mov: Vec4,
    spawn_p: Vec4,
    /// floor spawn centre x, z, radius, share of the swarm
    spawn_f: Vec4,
    /// s since dispersal (-1 before), force response, s since the shell closed (-1 before), hold
    clock: Vec4,
    path_a: Vec4,
    path_m: Vec4,
    path_b: Vec4,
    stream: Vec4,
    dummy: Vec4,
    dummy_top: f32,
    /// base temperature, airflow fan share, global heat
    heat: Vec4,
}

fn ember_hash(idx: usize) -> Vec4 {
    hash41(idx as f32 * std::f32::consts::EULER_GAMMA + 2.9)
}

/// Each ember's temperature: most dull, a few far hotter; flying, airflow fans it; falling,
/// radiative cooling gives T = T0 / cbrt(1 + t / tc).
fn ember_kelvin(u: &Uniforms, idx: usize, v: Vec3, st: u8, age: f32) -> f32 {
    let e = ember_hash(idx);
    let t0 = u.heat.x * (0.74 + (1.3 - 0.74) * e.x * e.x);
    let tc = 0.14 + (0.55 - 0.14) * e.y;
    match st {
        4 => v.x * (1.0 + age / (tc * 10.0)).powf(-1.0 / 3.0),
        3 => t0 * 1.12 * (1.0 + age / tc).powf(-1.0 / 3.0),
        2 => t0 * 1.12 * (1.0 + age / (tc * 3.0)).powf(-1.0 / 3.0),
        _ => t0 * u.heat.z * (1.0 + u.heat.y * smoothstep(1.5, 9.0, v.length())),
    }
}

fn rest_life(h: Vec4) -> f32 {
    2.0 + 2.2 * h.w
}

/// Stefan-Boltzmann with the Draper point: nothing visible below ~800 K.
fn ember_i(t: f32) -> f32 {
    let r = t / 1500.0;
    let r2 = r * r;
    r2 * r2 * smoothstep(760.0, 980.0, t)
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
    Vec3::new(dummy_sdf(u, p + Vec3::X * e) - dummy_sdf(u, p - Vec3::X * e), dummy_sdf(u, p + Vec3::Y * e) - dummy_sdf(u, p - Vec3::Y * e), dummy_sdf(u, p + Vec3::Z * e) - dummy_sdf(u, p - Vec3::Z * e))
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
        if h.z < u.spawn_f.w {
            // lifting off the floor around the caster
            let a = r.x * TAU;
            let rad = u.spawn_f.z * (0.04 + 0.96 * r.y).sqrt();
            *p = Vec3::new(u.spawn_f.x + a.cos() * rad, 0.03, u.spawn_f.y + a.sin() * rad);
            *v = Vec3::new(0.0, 1.4 + 2.2 * r.z, 0.0) + (u.leader.truncate() - *p).normalize_or_zero() * (0.5 + r.y) + Vec3::new(-a.sin(), 0.0, a.cos()) * 1.1;
        } else {
            // boiling out of the focus
            let d = random_on_sphere(Vec2::new(r.x, r.y));
            *p = u.spawn_p.truncate() + d * u.spawn_p.w * (0.4 + 0.6 * r.z);
            *v = ((Vec3::Y.cross(d) + 1e-4).normalize() * 2.4 + Vec3::new(0.0, 1.8, 0.0) + d * 1.2 + (u.leader.truncate() - *p).normalize_or_zero()) * (0.7 + 0.6 * h.y);
        }
    }

    fn step(&mut self, grid: &SwarmGrid, idx: usize, h: Vec4, a: &mut Agent, dt: f32) {
        let u = self.u;
        let (h2, h3) = (swarm_hash2(idx), swarm_hash3(idx));
        let t = u.time;
        if a.state == 4 {
            // on the floor: smoulders out (vel.x = its temperature on landing)
            if a.age > rest_life(h) {
                a.state = 5;
            }
            return;
        }
        if a.state == 3 {
            // a cooling flake: hot ash rides its own draught, cold ash flutters down
            let hot = smoothstep(800.0, 1500.0, ember_kelvin(&u, idx, a.vel, 3, a.age));
            let wind = curl3(a.pos * 0.22 + Vec3::new(0.0, t * 0.03, 0.4)) * 1.1 + curl3(a.pos * 1.3 + h.truncate() * 5.0 + Vec3::splat(t * 0.25)) * 0.7;
            let drift = Vec3::new(0.0, 1.3 * hot - (0.55 + 0.7 * h.y), 0.0) + wind;
            a.vel += (drift - a.vel) * (1.0 - (-(1.6 + 1.8 * h.z) * dt).exp());
            let mut kill = false;
            a.vel += self.pool.force_accel(a.pos, a.vel, &mut kill) * u.clock.y * dt;
            a.pos += a.vel * dt;
            if a.pos.y < 0.006 {
                a.pos.y = 0.006;
                a.vel = Vec3::new(ember_kelvin(&u, idx, a.vel, 3, a.age), 0.0, 0.0);
                a.state = 4;
                a.age = 0.0;
            } else if a.age > 14.0 {
                a.state = 5;
            }
            return;
        }
        if a.state == 2 {
            // stuck to the target, burning into it
            let n = dummy_normal(&u, a.pos);
            a.pos -= n * (dummy_sdf(&u, a.pos) - 0.006);
            a.vel = Vec3::ZERO;
            if u.dummy.w < 0.5 || a.age > 1.2 + 2.2 * h3.y {
                a.state = 3;
                a.age = 0.0;
                a.vel = n * 0.7;
            }
            return;
        }
        // --- flying ---
        let p = a.pos;
        let v = a.vel;
        let rr = p - u.target.truncate();
        if u.clock.x >= 0.0 && u.clock.x > h2.z * 0.25 {
            // the burst: the flock flies apart and cools
            a.state = 3;
            a.age = 0.0;
            let dir = (rr * Vec3::new(1.0, 0.75, 1.0) + (h.truncate() - 0.5) * 0.6 + Vec3::new(0.0, 0.3, 0.0) + 1e-3).normalize();
            a.vel = dir * (3.5 + 8.5 * h3.y * h3.y) + v * 0.35;
            a.pos += a.vel * dt;
            return;
        }
        // each ember leaves on its own delay: the sheet unwinds in delay order, into the ribbon
        let s_path = (u.path_m.w - h2.z * u.stream.x - u.path_b.w) / u.path_a.w;
        let env = smoothstep(0.82, 1.1, s_path) * u.mode.x;
        let in_stream = (1.0 - env) * if s_path >= 0.0 { 1.0 } else { 0.0 };
        let cruise = u.mov.x * (0.75 + 0.5 * h.y);
        let mut acc = grid.boids(p, v, u.flock, u.mov.w) * (1.0 - 0.75 * in_stream);

        // goal 1: a slot on a slowly folding, precessing sheet (the murmuration)
        let ts = t * 0.62;
        let r0 = h3.x.sqrt();
        let th = h2.z * TAU;
        let mut o = Vec3::new(r0 * th.cos(), (h3.z - 0.5) * 0.16, r0 * th.sin());
        o.y += 0.6 * (2.1 * o.x + 1.3 * ts).sin() + 0.42 * (1.7 * o.z - 0.9 * ts + 1.7).sin() + 0.3 * o.x * o.z * (0.7 * ts).sin();
        let ys = 0.5 * ts;
        let tilt = 0.55 * (0.42 * ts).sin() + 0.45;
        let xz = Vec2::new(o.x * (1.0 + 0.4 * (0.6 * ts).sin()), o.z * (1.0 - 0.3 * (0.6 * ts).sin()));
        // GLSL mat2(cos, -sin, sin, cos) * v (column-major)
        let xz = Vec2::new(ys.cos() * xz.x + ys.sin() * xz.y, -ys.sin() * xz.x + ys.cos() * xz.y);
        o.x = xz.x;
        o.z = xz.y;
        let xy = Vec2::new(tilt.cos() * o.x + tilt.sin() * o.y, -tilt.sin() * o.x + tilt.cos() * o.y);
        o.x = xy.x;
        o.y = xy.y;
        o += curl3(o * 0.3 + Vec3::new(0.13, ts * 0.04, 0.71)) * 0.2;
        let mut goal = u.leader.truncate() + o * u.leader.w;
        let mut lv = u.leader_v;
        if s_path > 0.0 {
            // in the ribbon: a flat, twisting cross-section that undulates down its length
            let mut pp = path_at(&u, s_path);
            lv = (pp - path_at(&u, s_path - 0.02 / u.path_a.w)) / 0.02;
            let tt = (lv + Vec3::new(1e-4, 0.0, 0.0)).normalize();
            let ss = (tt.cross(Vec3::Y) + 1e-4).normalize();
            let nn = ss.cross(tt);
            let bell = (std::f32::consts::PI * s_path.clamp(0.0, 1.0)).sin();
            let tw = s_path * 5.5 + t * 1.3;
            let w = u.stream.y * (0.12 + (4.0 * h2.z * (1.0 - h2.z)).max(0.0).sqrt());
            pp += (ss * (s_path * 7.0 - t * 3.1).sin() * 0.5 + nn * (s_path * 4.3 - t * 2.2).sin() * 0.4) * bell;
            goal = pp + (ss * tw.cos() + nn * tw.sin()) * (h3.x * 2.0 - 1.0) * w + (nn * tw.cos() - ss * tw.sin()) * (h3.z - 0.5) * w * 0.22;
        }
        let mut dc = (goal - p) * (3.0 + 2.0 * in_stream);
        let dl = dc.length();
        let cap = cruise * (1.7 + 1.3 * in_stream);
        if dl > cap {
            dc *= cap / dl;
        }
        let d_cloud = dc + lv;

        // goal 2: the shell. Three wound bands on precessing axes and a diffuse share, and a loose
        // halo of long strays outside it
        let r = u.target.w;
        let rs = rr / Vec3::new(1.0, 1.25, 1.0);
        let dist = rs.length().max(1e-3);
        let ax_a = (h3.w * 3.0).floor() * 2.0944 + t * 0.23;
        let mut ax = (Vec3::new(ax_a.cos() * 0.62, 1.0, ax_a.sin() * 0.62).normalize() + (Vec3::new(h2.x, h.w, h3.y) - 0.5) * 0.5).normalize();
        if h3.z < 0.08 {
            ax = -ax;
        }
        let lump = noise3(rs / dist * 0.35 + Vec3::new(t * 0.06, 0.0, 0.31)) - 0.5;
        let stray = h2.x > 0.88;
        let shell_r = r * (1.0 + 0.05 * (t * 1.9 + h.x * 0.8).sin()) * (1.0 + 0.8 * lump) * if stray { 1.3 + h3.x } else { 0.9 + 0.2 * h3.x };
        let la = rr.dot(ax);
        let lat_goal = (h3.x - 0.5) * r * if fract(h3.w * 3.0) < 0.7 { 0.7 } else { 1.9 };
        let tang = (ax.cross(rr) + 1e-4).normalize();
        let vt = u.mov.y * (0.7 + 0.55 * h.w) * if stray { 0.75 } else { 1.0 };
        let mut d_env = tang * vt + (rs / dist) * (shell_r - dist) * 5.0 + ax * (lat_goal - la) * 2.2;
        // centripetal feed-forward: hold the circle about the ember's own axis
        let q = rr - ax * la;
        let qr = q.length().max(0.25);
        acc -= q / qr * (vt * vt / qr) * env;
        // landers make for the target and stick there, burning
        let lander = h2.w < u.mode.z && u.dummy.w > 0.5;
        let mut dd = 1e3;
        if lander {
            dd = dummy_sdf(&u, p);
            d_env = d_env.lerp(-dummy_normal(&u, p) * (dd * 4.0).clamp(0.5, cruise.max(0.5)) + tang * 0.6, smoothstep(1.4, 0.35, dd));
            if dd < 0.025 && env > 0.9 {
                a.state = 2;
                a.age = 0.0;
                a.vel = Vec3::ZERO;
                return;
            }
        }
        let steer = (1.0 + 2.2 * in_stream) + (2.6 - (1.0 + 2.2 * in_stream)) * env;
        acc += (d_cloud.lerp(d_env, env) - v) * (u.mov.z * steer);
        // turbulence: swarm-scale eddies, each ember's own wander, sudden darts in the shell
        acc += curl3(p * 0.06 + Vec3::new(0.0, t * 0.025, 0.0)) * u.flock.w * 2.4;
        acc += curl3(p * 0.85 + h.truncate() * 7.0 + Vec3::splat(t * 0.37)) * u.flock.w * (1.0 + 2.2 * env);
        acc += curl3(p * 2.2 + Vec3::new(h.z, h.x, h.y) * 13.0 + Vec3::splat(t * 1.3)) * u.flock.w * 4.0 * env;
        let sp = v.length();
        acc += (v / sp.max(1e-3)) * (cruise - sp) * 1.3 * (1.0 - in_stream);
        // the floor and other spells' forces
        let near = lander && dd < 1.0;
        let dw = p.y;
        if dw < 0.6 {
            acc += Vec3::Y * (0.6 - dw) * 26.0;
        }
        let mut kill = false;
        acc += self.pool.force_accel(p, v, &mut kill) * u.clock.y;
        let mut v = v + acc * dt;
        let sp = v.length();
        let v_max = cruise * (2.3 + 1.3 * in_stream);
        if sp > v_max {
            v *= v_max / sp;
        }
        let mut p = p + v * dt;
        let d2 = p.y - 0.02;
        if d2 < 0.0 {
            p.y -= d2;
            v.y -= v.y.min(0.0) * 1.3;
        }
        let _ = near;
        a.pos = p;
        a.vel = v;
        // the shell sheds: its own moment for each, it stops flying, cools and falls
        if u.clock.z >= 0.0 && h2.y < u.mode.w && u.clock.z > fract(h2.y * 7.31) * u.clock.w {
            a.state = 3;
            a.age = 0.0;
            a.vel *= 0.45;
        }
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
    smoke: Emitter,
    burst: Emitter,
    haze: Emitter,
    spark: Emitter,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let kind = |name: &str| fx.pool.kind(&format!("ember-swarm.{name}")).unwrap_or(0);
    Kit {
        state: Mutex::new(State { swarm: Swarm::new(COUNT), owner: 0, next: 1, drawn: Vec::new() }),
        smoke: Emitter::new(kind("smoke"), Shape::Line, 0.2, 0.3, 0.0),
        burst: Emitter::new(kind("smoke"), Shape::Sphere, 0.8, 0.8, 1.6),
        haze: Emitter::new(kind("haze"), Shape::Sphere, 1.0, 0.3, 0.0),
        spark: Emitter::new(kind("spark"), Shape::Sphere, 0.4, 3.0, 2.0),
    }
}

struct P {
    count: f32,
    size: f32,
    speed: f32,
    temperature: f32,
    glow: f32,
    exposure: f32,
    arcane: f32,
    flock: f32,
    turbulence: f32,
    radius: f32,
    hold: f32,
    shed: f32,
    cling: f32,
    haze: f32,
    smoke: f32,
    scorch: f32,
    arcane_color: LinearRgba,
    ash: LinearRgba,
}

impl P {
    fn read(s: &toml::Table) -> P {
        let a = colour(s, "arcane_color", "#ff2fb4");
        let lum = (0.2126 * a.red + 0.7152 * a.green + 0.0722 * a.blue).max(1e-3);
        P {
            count: number(s, "count", 1.0),
            size: number(s, "size", 1.0),
            speed: number(s, "speed", 1.0),
            temperature: number(s, "temperature", 1500.0),
            glow: number(s, "glow", 1.0),
            exposure: number(s, "exposure", 1.0),
            arcane: number(s, "arcane", 0.2),
            flock: number(s, "flock", 1.0),
            turbulence: number(s, "turbulence", 1.0),
            radius: number(s, "radius", 1.05),
            hold: number(s, "hold", 2.4),
            shed: number(s, "shed", 0.3),
            cling: number(s, "cling", 0.1),
            haze: number(s, "haze", 1.0),
            smoke: number(s, "smoke", 1.0),
            scorch: number(s, "scorch", 1.0),
            arcane_color: LinearRgba::rgb(a.red / lum, a.green / lum, a.blue / lum),
            ash: colour(s, "ash", "#2a2623"),
        }
    }
}

/// One cast's state.
#[derive(Default)]
pub struct Cast {
    id: u64,
    kit: Option<(Emitter, Emitter, Emitter, Emitter)>,
    ph: f32,
    side: f32,
    hold: f32,
    next_splat: f32,
    next_hit: f32,
    arrived: bool,
    dispersed: bool,
    t_shock: f32,
    l0: Option<usize>,
    l1: Option<usize>,
    l2: Option<usize>,
    vortex: Option<usize>,
    shock: Option<usize>,
    lead: Vec3,
    centroid: Vec3,
    cloud0: Vec3,
    mid: Vec3,
    tc: Vec3,
    pa: Vec3,
}

fn release_all(fx: &mut Fx, d: &mut Cast) {
    for l in [d.l0.take(), d.l1.take(), d.l2.take()].into_iter().flatten() {
        fx.lights.release(l);
    }
    for f in [d.vortex.take(), d.shock.take()].into_iter().flatten() {
        fx.pool.remove_force(f);
    }
}

/// The cloud's centre: up off the caster, wandering until the ribbon starts.
fn cloud_at(c: &CastCtx, d: &Cast, t: f32) -> Vec3 {
    let t = t.min(CHARGE);
    let k = ease(t / 1.5);
    let mut out = c.from.lerp(d.cloud0, k);
    out.x += (t * 1.1 + d.ph).sin() * 0.5 * k;
    out.y += (t * 0.8).sin() * 0.25 * k;
    out
}

fn path_cpu(d: &Cast, s: f32) -> Vec3 {
    let s = s.clamp(0.0, 1.0);
    let k = s * s * (3.0 - 2.0 * s) * 0.6 + s * s * 0.4;
    let i = 1.0 - k;
    d.pa * (i * i) + d.mid * (2.0 * i * k) + d.tc * (k * k)
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, heat: f32, char: f32, glow: f32, seed: f32) {
    fx.ground.splat(Splat { x, z, radius, heat, char, glow, pattern: Pattern::Noise, seed, ..default() });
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
                d.kit = Some((self.smoke.clone(), self.burst.clone(), self.haze.clone(), self.spark.clone()));
                d.ph = (c.seed % 100) as f32 * 0.0628;
                d.side = if c.seed % 2 == 1 { 1.0 } else { -1.0 };
                d.hold = p.hold;
                c.durations.linger = p.hold + AFTER;
                d.next_splat = 0.0;
                d.next_hit = 0.0;
                d.arrived = false;
                d.dispersed = false;
                d.t_shock = 0.0;
                d.l0 = fx.lights.acquire();
                if let Some(l) = d.l0.and_then(|i| fx.lights.get_mut(i)) {
                    l.range = 8.0;
                    l.intensity = 0.0;
                    l.shadows = true;
                }
                // the sheet forms over the caster, leaning at the target; the ribbon bends out to one side
                let mut a = c.to - c.from;
                a.y = 0.0;
                let a = a.try_normalize().unwrap_or(Vec3::NEG_Z);
                d.cloud0 = c.from + a * 3.6 + Vec3::Y * 2.1;
                d.tc = Vec3::new(c.to.x, if c.target.is_some() { 1.0 } else { c.to.y.max(0.9) }, c.to.z);
                d.mid = d.cloud0.lerp(d.tc, 0.5) + Vec3::new(-a.z * d.side * 5.0, 1.2, a.x * d.side * 5.0);
                d.lead = cloud_at(c, d, 0.0);
                d.centroid = d.lead;
                d.pa = cloud_at(c, d, CHARGE);
                // the floor starts to smoulder where they will lift from
                splat(fx, c.from.x, c.from.z, 3.4, 0.08, 0.1, 0.5, (c.seed % 97) as f32);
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
        let t_end = t_dis + AFTER;
        let target = c.target.map(|i| fx.targets[i]);
        let r = p.radius * (0.8 + 0.2 * p.count.cbrt());
        let nk = (16384.0 / COUNT as f32).sqrt();

        // --- leader, cloud, phase weights ---
        let prev = d.lead;
        d.lead = cloud_at(c, d, t);
        let lv = if dt > 0.0 { (d.lead - prev) / dt } else { Vec3::ZERO };
        let env = ease((t - (t_env - 0.2)) / (DELAY + 0.4));
        let dis = ease((t - t_dis) / 0.5);
        let shut = ease((t - t_dis - 0.1) / 0.3);
        let cloud_r = 0.7 + 2.5 * ease(t / 1.8);
        let heat = 0.94 + 0.06 * ease(t / CHARGE) + 0.02 * (t * 3.1).sin() + 0.06 * ease((t - t_env) / 1.0) * (1.0 - dis);
        let mut u = Uniforms {
            time: fx.time,
            leader: d.lead.extend(cloud_r * p.count.cbrt()),
            leader_v: lv,
            target: d.tc.extend(r),
            mode: Vec4::new(if t > CHARGE { 1.0 } else { 0.0 }, dis, if target.is_some() { p.cling * ease((t - t_env) / 1.2) } else { 0.0 }, p.shed),
            flock: Vec4::new(1.5 * p.flock, 6.0 * p.flock, 2.2 * p.flock, p.turbulence),
            mov: Vec4::new(if t < CHARGE { 3.4 } else { 6.5 } * p.speed, 7.0 * p.speed, 2.8, if t < CHARGE { 80.0 } else { 30.0 } * COUNT as f32 / 16384.0),
            spawn_p: c.from.extend(0.22),
            spawn_f: Vec4::new(c.from.x, c.from.z, 3.4, 0.62),
            clock: Vec4::new(if t > t_dis { t - t_dis } else { -1.0 }, 0.15, if t > t_env + DELAY { t - t_env - DELAY } else { -1.0 }, d.hold + IMPACT - swoop - DELAY),
            path_a: d.pa.extend(swoop),
            path_m: d.mid.extend(t),
            path_b: d.tc.extend(CHARGE),
            stream: Vec4::new(DELAY, 0.8 * p.count.cbrt(), 0.0, 0.0),
            heat: Vec4::new(p.temperature, 0.16, heat, 0.0),
            ..default()
        };
        if let Some(tg) = target {
            u.dummy = Vec4::new(tg.pos.x, tg.pos.y, tg.pos.z, if dis > 0.05 { 0.0 } else { 1.0 });
            u.dummy_top = tg.top;
        }
        let look = Vec4::new(p.size, 6.5 * p.glow * nk, 0.085 * p.exposure * (0.5 + 0.5 * ease((t - CHARGE + 0.3) / 0.5)), p.arcane);
        let shape = Vec4::new(1.0 - ease((t - t_end + 0.9) / 0.9), env * (1.0 - shut), if t < CHARGE { 2.6 } else { 0.25 + 0.75 * env }, 0.35);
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
        let gs = if t < CHARGE { (5.0 + cloud_r * 3.0).min(14.0) } else { 16.0 - 9.5 * env };
        *st.swarm.grid_box() = Vec4::new(d.centroid.x - gs / 2.0, (d.centroid.y - gs * 0.42).max(-0.3), d.centroid.z - gs / 2.0, gs / 32.0);
        st.swarm.spawn_frac = p.count * ease(t / 1.0);
        let st = &mut *st;
        st.swarm.step(&mut Behaviour { u, pool: fx.pool }, dt.min(1.0 / 30.0));

        // --- draw: a long-exposure streak per ember, a charred flake for what's left ---
        let mut drawn = std::mem::take(&mut st.drawn);
        drawn.clear();
        for (idx, a) in st.swarm.agents.iter().enumerate() {
            if a.state == 0 || a.state == 5 {
                continue;
            }
            let h = swarm_hash(idx);
            let e = ember_hash(idx);
            let temp = ember_kelvin(&u, idx, a.vel, a.state, a.age);
            let fade = shape.x * if a.state == 1 { smoothstep(0.0, 0.5, a.age) } else { 1.0 };
            let i = ember_i(temp) * fade;
            let breath = 0.78 + 0.22 * (u.time * (2.0 + 5.0 * e.z) + e.w * 40.0).sin();
            if i > 1e-3 {
                let moving = a.state == 1 || a.state == 3;
                let v = if moving { a.vel } else { Vec3::ZERO };
                let tau = look.z * (0.6 + 0.8 * e.y);
                let dens = if a.state == 1 {
                    shape.z * (1.0 + (0.14 - 1.0) * shape.y * (1.0 - smoothstep(1.15, 1.7, (a.pos - d.tc).length() / r)))
                } else {
                    0.35 + 0.65 * smoothstep(0.0, 0.5, a.age)
                };
                let big = e.z * e.z * e.z;
                let size = look.x * 0.0052 * (0.55 + 1.65 * big) * (0.7 + 0.3 * breath);
                let len = v.length() * tau;
                // The original holds a long streak's energy back less than a plain spread (power
                // 0.55 of it, and 0.4 of the thin-wire share, so long streaks still read); the pool's
                // glow spreads it plainly (widths at least 1.5 pixels), so that is divided out.
                let dist = (a.pos - fx.camera).length();
                let px = 2.0 * dist / (PROJ_Y * VIEW_PX);
                let w = size.max(1.05 * px);
                let k = (2.0 * w / (len + 2.0 * w)).powf(0.55) * (size / w).powf(0.4) * smoothstep(0.25, 0.8, dist) * breath * look.y * i * dens;
                let w_pool = size.max(1.5 * px);
                let k = k / ((size / w_pool) * (2.0 * w_pool / (len + 2.0 * w_pool))).max(1e-4);
                let hot = smoothstep(u.heat.x * 1.1, u.heat.x * 1.4, temp);
                let arc = (look.w * 1.5 * if e.w >= 0.875 { 1.0 } else { 0.0 } * smoothstep(1050.0, 1350.0, temp)).min(0.9);
                let body = blackbody(temp);
                let col = LinearRgba::rgb(body.red + (p.arcane_color.red - body.red) * arc, body.green + (p.arcane_color.green - body.green) * arc, body.blue + (p.arcane_color.blue - body.blue) * arc);
                let core = 1.0 + 0.4 * hot;
                drawn.push(Drawn { pos: a.pos, tail: -v * tau, size, color: LinearRgba::rgb(col.red * k * core, col.green * k * core, col.blue * k * core), alpha: 1.0, emissive: 1.0, style: Style::Glow, seed: h.x, density: 0.0, erosion: 0.0, light_response: 0.0, smoke: 0.0, smoke_albedo: 0.0 });
            }
            if a.state >= 2 {
                // what is left: charred scraps (most sparks burn out to nothing as they cool)
                let keep = if e.w <= shape.w { 1.0 } else { smoothstep(850.0, 1050.0, temp) };
                let rest = if a.state == 4 { 1.0 - smoothstep(rest_life(h) - 1.2, rest_life(h), a.age) } else { 1.0 };
                let fa = shape.x * rest * keep;
                if fa > 0.04 {
                    let l = 0.012 * look.x * (0.45 + 1.55 * e.z.powi(4));
                    let ash = p.ash;
                    let m = 0.5 + 1.1 * e.x;
                    drawn.push(Drawn {
                        pos: a.pos + Vec3::Y * 0.004,
                        tail: Vec3::ZERO,
                        size: l * 2.0,
                        color: LinearRgba::rgb(ash.red * m, ash.green * m, ash.blue * m),
                        alpha: fa,
                        emissive: 0.0,
                        style: Style::Media,
                        seed: h.z,
                        density: 40.0,
                        erosion: 0.2,
                        light_response: 1.0,
                        smoke: 0.0,
                        smoke_albedo: 0.0,
                    });
                }
            }
        }
        fx.pool.set_external(OWNER, drawn);

        // --- light: the murmuration's glow, the ribbon as a line light, three lights on the shell ---
        let alive = (st.swarm.spawn_frac / p.count.max(1e-3)).min(1.0) * (1.0 - ease((t - t_dis - 0.15) / 1.3));
        let base = 12.0 * p.glow * p.count.sqrt() * alive * (0.85 + 0.15 * (t * 13.7 + d.ph).sin());
        let kelvin = p.temperature * heat * 0.95;
        let burst = 1.0 + 1.5 * (1.0 - (t - t_dis - 0.12).abs() / 0.25).max(0.0);
        let (tc, centroid) = (d.tc, d.centroid);
        let l0_at = if t < CHARGE {
            None
        } else if env < 0.5 {
            Some((path_cpu(d, (t - CHARGE) / swoop), path_cpu(d, (t - CHARGE - DELAY) / swoop)))
        } else {
            None
        };
        if let Some(l) = d.l0.and_then(|i| fx.lights.get_mut(i)) {
            if t < CHARGE {
                l.end = None;
                l.pos = centroid;
                l.range = 7.0 + cloud_r;
                l.intensity = base * 0.9;
            } else if let Some((a, b)) = l0_at {
                l.range = 9.0;
                l.intensity = base * 1.1;
                l.pos = a;
                l.end = Some(b);
            } else {
                let a = t * 2.7 + d.ph;
                l.end = None;
                l.range = 8.0;
                l.intensity = base * 0.75 * burst;
                l.pos = Vec3::new(tc.x + a.cos() * r * 0.75, tc.y + 0.5 + 0.3 * (t * 1.3).sin(), tc.z + a.sin() * r * 0.75);
            }
            l.color = blackbody(kelvin);
        }
        if env > 0.5 && d.l1.is_none() && !d.dispersed {
            d.l1 = fx.lights.acquire();
            if let Some(l) = d.l1.and_then(|i| fx.lights.get_mut(i)) {
                l.range = 8.0;
                l.shadows = true;
            }
            d.l2 = fx.lights.acquire();
            if let Some(l) = d.l2.and_then(|i| fx.lights.get_mut(i)) {
                l.range = 6.0;
            }
        }
        if let Some(l) = d.l1.and_then(|i| fx.lights.get_mut(i)) {
            let a = t * 2.7 + d.ph + 2.09;
            l.pos = Vec3::new(tc.x + a.cos() * r * 0.75, tc.y + 0.1, tc.z + a.sin() * r * 0.75);
            l.intensity = base * 0.75 * env * burst;
            l.color = blackbody(kelvin);
        }
        if let Some(l) = d.l2.and_then(|i| fx.lights.get_mut(i)) {
            let a = t * 2.7 + d.ph + 4.19;
            l.pos = Vec3::new(tc.x + a.cos() * r * 0.75, tc.y - 0.5, tc.z + a.sin() * r * 0.75);
            l.intensity = base * 0.5 * env * burst;
            l.color = blackbody(kelvin * 1.1);
        }

        let Some((mut smoke, mut burst_em, mut haze, mut spark)) = d.kit.take() else { return };
        // --- arrival: the shell closes, the scorching starts ---
        if !d.arrived && t > t_env - 0.1 {
            d.arrived = true;
            fx.shake += 0.1;
            fx.impacts.add(ImpactKind::Scorch, tc, 1.5 * r, 0.8 * p.scorch, d.hold + AFTER, Some(blackbody(kelvin)));
            d.vortex = Some(fx.pool.add_force(Force::Vortex { pos: Vec3::new(tc.x, 0.0, tc.z), axis: Vec3::Y, radius: 0.9 * r, circulation: 5.0 * p.speed, lift: 0.7, inflow: 0.2, height: 3.0 }));
        }
        let burning = env > 0.5 && dis < 0.5;
        if burning {
            let k = ((t - t_env) / d.hold).min(1.0);
            d.next_splat -= dt;
            if d.next_splat <= 0.0 {
                d.next_splat = 0.3;
                splat(fx, tc.x, tc.z, (0.8 + 0.7 * k) * r, 0.1 * p.scorch, 0.14 * p.scorch, 0.2 * p.scorch, (c.seed as f32 + t * 31.0) % 97.0);
            }
            if let Some(tg) = target {
                let b = (0.35 + 0.65 * k).min(1.0) * p.scorch;
                fx.mark(tg.entity, |s| s.burn = s.burn.max(b));
                smoke.pos = Vec3::new(tg.pos.x, 0.7, tg.pos.z);
                smoke.end = Vec3::new(tg.pos.x, 1.6, tg.pos.z);
                smoke.vel = Vec3::new(0.0, 0.5, 0.0);
                fx.pool.rate(&mut smoke, 26.0 * p.smoke * (0.3 + 0.7 * k), dt);
                spark.pos = Vec3::new(tg.pos.x, 1.1, tg.pos.z);
                spark.vel = Vec3::new(0.0, 0.6, 0.0);
                fx.pool.rate(&mut spark, 55.0 * k, dt);
            }
            haze.pos = tc;
            haze.radius = r * 1.2;
            haze.vel = Vec3::Y;
            haze.size_scale = r;
            fx.pool.rate(&mut haze, 30.0 * p.haze, dt);
        }
        if let Some(tg) = target {
            if t > t_dis {
                let b = 0.85 * p.scorch;
                fx.mark(tg.entity, |s| s.burn = s.burn.max(b));
            }
            if t > t_dis && t < t_dis + 3.0 {
                smoke.pos = Vec3::new(tg.pos.x, 0.8, tg.pos.z);
                smoke.end = Vec3::new(tg.pos.x, 1.7, tg.pos.z);
                smoke.vel = Vec3::new(0.0, 0.4, 0.0);
                fx.pool.rate(&mut smoke, 18.0 * p.smoke * (1.0 - (t - t_dis) / 3.0), dt);
            }
        }
        if let Some(v) = d.vortex {
            fx.pool.set_force(v, Force::Vortex { pos: Vec3::new(tc.x, 0.0, tc.z), axis: Vec3::Y, radius: 0.9 * r, circulation: 5.0 * p.speed * env * (1.0 - dis), lift: 0.7, inflow: 0.2, height: 3.0 });
        }
        // --- the burst ---
        if dis > 0.02 && !d.dispersed {
            d.dispersed = true;
            if let Some(v) = d.vortex.take() {
                fx.pool.remove_force(v);
            }
            flash(fx, 0.035);
            fx.shake += 0.22;
            fx.shocks.spawn(Shock { pos: tc, radius0: 0.5, radius1: 4.5 * r, duration: 0.45, thickness: 0.7, distortion: 0.015 * p.haze, intensity: 0.0, ground: false, ..default() });
            d.shock = Some(fx.pool.add_force(Force::Shell { pos: tc, radius: 0.3, width: 1.2, strength: 40.0 }));
            d.t_shock = 0.0;
            burst_em.pos = tc;
            burst_em.vel = Vec3::new(0.0, 0.7, 0.0);
            fx.pool.burst(&burst_em, 50.0 * p.smoke);
            // char lasts on the target; the floor mark is ragged lobes, not a disc
            fx.impacts.add(ImpactKind::Scorch, tc, 1.8 * r, p.scorch, AFTER + 4.0, Some(blackbody(kelvin)));
            splat(fx, tc.x, tc.z, 1.5 * r, 0.12 * p.scorch, 0.7 * p.scorch, 0.35 * p.scorch, (c.seed % 89) as f32);
            for i in 0..4 {
                let a = fx.rand() * TAU;
                let rr = (0.7 + 0.9 * fx.rand()) * r;
                let rad = (0.5 + 0.6 * fx.rand()) * r;
                splat(fx, tc.x + a.cos() * rr, tc.z + a.sin() * rr, rad, 0.05 * p.scorch, 0.5 * p.scorch, 0.15 * p.scorch, ((c.seed + i * 13) % 89) as f32);
            }
            if let Some(tg) = target {
                let b = p.scorch;
                fx.mark(tg.entity, |s| s.burn = s.burn.max(b));
            }
        }
        if let Some(sh) = d.shock {
            d.t_shock += dt;
            let a = d.t_shock;
            if a > 0.5 {
                fx.pool.remove_force(sh);
                d.shock = None;
            } else {
                fx.pool.set_force(sh, Force::Shell { pos: tc, radius: 0.3 + 9.0 * a, width: 1.2, strength: 40.0 * (1.0 - a / 0.5) });
            }
        }
        if t > t_dis && alive <= 0.01 {
            for l in [d.l0.take(), d.l1.take(), d.l2.take()].into_iter().flatten() {
                fx.lights.release(l);
            }
        }
        d.kit = Some((smoke, burst_em, haze, spark));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embers_glow_by_their_temperature_and_cool_as_flakes() {
        assert_eq!(ember_i(700.0), 0.0, "nothing visible below the Draper point");
        assert!(ember_i(1500.0) > ember_i(1200.0));
        let u = Uniforms { heat: Vec4::new(1500.0, 0.16, 1.0, 0.0), ..default() };
        let hot = ember_kelvin(&u, 7, Vec3::ZERO, 3, 0.0);
        let cooled = ember_kelvin(&u, 7, Vec3::ZERO, 3, 2.0);
        assert!(cooled < hot * 0.7, "flakes cool: {hot} -> {cooled}");
    }

    #[test]
    fn embers_are_born_and_fly_in_a_murmuration() {
        let pool = z3d_engine::vfx::ParticlePool::default();
        let mut swarm = Swarm::new(512);
        let from = Vec3::new(0.0, 1.6, 12.0);
        let mut u = Uniforms {
            leader: Vec4::new(0.0, 3.5, 9.0, 2.0),
            target: Vec4::new(0.0, 1.0, 2.0, 1.0),
            flock: Vec4::new(1.5, 6.0, 2.2, 1.0),
            mov: Vec4::new(3.4, 7.0, 2.8, 80.0 * 512.0 / 16384.0),
            spawn_p: from.extend(0.22),
            spawn_f: Vec4::new(from.x, from.z, 3.4, 0.62),
            clock: Vec4::new(-1.0, 0.15, -1.0, 2.0),
            path_a: Vec4::new(0.0, 3.5, 9.0, 1.3),
            path_m: Vec4::new(5.0, 4.0, 6.0, 0.0),
            path_b: Vec4::new(0.0, 1.0, 2.0, CHARGE),
            stream: Vec4::new(DELAY, 0.8, 0.0, 0.0),
            heat: Vec4::new(1500.0, 0.16, 1.0, 0.0),
            ..default()
        };
        swarm.spawn_frac = 1.0;
        *swarm.grid_box() = Vec4::new(-7.0, -0.3, 2.0, 0.44);
        for i in 0..90 {
            u.time = i as f32 / 60.0;
            u.path_m.w = u.time;
            swarm.step(&mut Behaviour { u, pool: &pool }, 1.0 / 60.0);
        }
        let flying = swarm.agents.iter().filter(|a| a.state == 1).count();
        assert!(flying > 400, "flying: {flying}");
        let lit = swarm.agents.iter().enumerate().filter(|(i, a)| ember_i(ember_kelvin(&u, *i, a.vel, a.state, a.age)) > 0.1).count();
        assert!(lit > 200, "glowing: {lit}");
    }
}
