//! Lightning: Thunderstrike and Chain Arc, timed against high-speed strike footage.
//!
//! Thunderstrike: a charge (micro-arcs over the focus, ionisation motes falling in, a storm cloud
//! gathering over the target, the light dimming); a dim stepped leader feeling its way down in
//! pulses, upward streamers rising to meet it; the blinding return stroke climbing the channel;
//! restrikes, each after a dart leader down the same channel; then the channel cooling from
//! blue-white to rose and breaking into beads. A line light hangs on the channel, sparks and
//! molten spatter burst off the strike, ionised air glows round it, arcs crawl over the floor, and
//! the thunder arrives distance / 343 m/s after the stroke.
//!
//! Chain Arc: a thick channelled arc jumping from target to target.
//!
//! Ported from Ultra Elements' lightning.js (MIT, see the pack's LICENSE-ultra-elements). Its
//! settings, presets, timings and particle kinds are in `lightning.spell.toml`.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{EffectLight, Emitter, Force, ParticlePool, Shape};

use crate::bolts::Bolt;
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const SOUND_SPEED: f32 = 343.0;
const LEADER: f32 = 0.26;
const LEADER_STEPS: usize = 16;
const RISE: f32 = 1.0 / 30.0;
const DART: f32 = 1.0 / 30.0;
/// Later strokes are weaker.
const PEAK: [f32; 5] = [1.0, 0.62, 0.42, 0.3, 0.22];
const CORE_WIDTH: [f32; 5] = [0.16, 0.1, 0.075, 0.06, 0.05];
const BOLT_INTENSITY: f32 = 38.0;
const LIGHT_GAIN: f32 = 60.0;
const MAX_CRAWL: usize = 6;
const MAX_CHAIN: usize = 3;
const MAX_STREAMERS: usize = 3;
const CHARGE_ARCS: usize = 4;
/// Storm light: exposure the strike takes away, so a bright sky doesn't wash the bolt out.
const GLOOM: f32 = 0.45;
/// A struck target's crackle.
const SHOCK: f32 = 0.15;
const WARM: LinearRgba = LinearRgba::rgb(1.0, 0.371, 0.238);
const EMBER: LinearRgba = LinearRgba::rgb(1.0, 0.195, 0.027);

fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn lerp(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::rgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

fn scale(a: LinearRgba, k: f32) -> LinearRgba {
    LinearRgba::rgb(a.red * k, a.green * k, a.blue * k)
}

/// The spell's emitters, made once its file is in (each cast works on its own copy, which
/// keeps its rates' fractions from frame to frame).
#[derive(Clone)]
pub struct Kit {
    spark: Emitter,
    ember: Emitter,
    mote: Emitter,
    ozone: Emitter,
    ion: Emitter,
    cloud: Emitter,
    smoke: Emitter,
}

impl Kit {
    pub fn new(pool: &ParticlePool) -> Kit {
        let kind = |name: &str| pool.kind(&format!("lightning.{name}")).unwrap_or(0);
        Kit {
            spark: Emitter::new(kind("spark"), Shape::Sphere, 0.06, 7.0, 2.0),
            ember: Emitter::new(kind("ember"), Shape::Sphere, 0.08, 3.6, 2.4),
            mote: Emitter::new(kind("mote"), Shape::Shell, 2.2, 0.2, 0.0),
            ozone: Emitter::new(kind("ozone"), Shape::Sphere, 1.4, 0.3, 0.0),
            ion: Emitter::new(kind("ion"), Shape::Sphere, 0.45, 0.7, 0.0),
            cloud: Emitter::new(kind("cloud"), Shape::Disk, 4.0, 0.3, 0.0),
            smoke: Emitter::new(kind("smoke"), Shape::Disk, 1.2, 0.4, 0.0),
        }
    }
}

/// The settings, read from the file (with the cast's preset).
struct Look {
    intensity: f32,
    branches: u32,
    jag: f32,
    restrikes: usize,
    sparks: f32,
    crawl: f32,
    cloud: f32,
    damp: f32,
    core: LinearRgba,
    glow_dim: LinearRgba,
    light: LinearRgba,
    leader: LinearRgba,
    warm_glow: LinearRgba,
}

impl Look {
    fn read(settings: &toml::Table) -> Look {
        let core = colour(settings, "core", "#d6e6ff");
        let glow = colour(settings, "glow", "#5b78ff");
        Look {
            intensity: number(settings, "intensity", 1.0),
            branches: number(settings, "branches", 8.0).round().max(0.0) as u32,
            jag: number(settings, "jag", 0.085),
            restrikes: number(settings, "restrikes", 3.0).round().clamp(1.0, PEAK.len() as f32) as usize,
            sparks: number(settings, "sparks", 1.0),
            crawl: number(settings, "crawl", 1.0),
            cloud: number(settings, "cloud", 1.0),
            damp: number(settings, "damp", 1.0),
            core,
            glow_dim: scale(glow, 0.11),
            light: lerp(core, glow, 0.35),
            leader: lerp(core, glow, 0.6),
            warm_glow: scale(lerp(WARM, glow, 0.5), 0.05),
        }
    }
}

/// One cast's state.
#[derive(Default)]
pub struct Cast {
    kit: Option<Kit>,
    arcs: [Option<usize>; CHARGE_ARCS],
    crawl: [Option<usize>; MAX_CRAWL],
    nc: usize,
    streamers: [Option<usize>; MAX_STREAMERS],
    ns: usize,
    tips: [Vec3; MAX_STREAMERS],
    main: Option<usize>,
    light: Option<usize>,
    hot: Option<usize>,
    attract: Option<usize>,
    sky: Vec3,
    g: Vec3,
    f: Vec3,
    at: [f32; 5],
    rev: [f32; LEADER_STEPS],
    strikes: usize,
    n: usize,
    hp: Vec3,
    order: [usize; MAX_CHAIN],
    hops: usize,
    reseed: f32,
    damp: f32,
    thunder_at: f32,
    thunder: bool,
    punched: bool,
    flash: f32,
}

fn seeded(c: &CastCtx, k: u32) -> u32 {
    c.seed.wrapping_mul(2_654_435_761).wrapping_add(k.wrapping_mul(40_503)) & 0xff_ffff
}

#[allow(clippy::too_many_arguments)]
fn bolt(fx: &mut Fx, l: &Look, a: Vec3, b: Vec3, branches: u32, sub: u32, jag: f32, width: f32, glow_width: f32, reveal: f32, snap: bool, seed: u32, branch_seed: u32, branch_level: f32) -> Option<usize> {
    fx.bolts.acquire(Bolt {
        a,
        b,
        branches,
        sub_branches: sub,
        jag,
        width,
        glow_width,
        reveal,
        snap_to_floor: snap,
        seed,
        branch_seed,
        branch_level,
        color: l.core,
        glow_color: l.glow_dim,
        intensity: 0.0,
        rough: 0.62,
        fine: true,
        vary: 1.0,
        ..Bolt::default()
    })
}

fn release_all(fx: &mut Fx, d: &mut Cast) {
    for slot in d.arcs.iter_mut().chain(d.crawl.iter_mut()).chain(d.streamers.iter_mut()) {
        if let Some(i) = slot.take() {
            fx.bolts.release(i);
        }
    }
    d.nc = 0;
    d.ns = 0;
    if let Some(i) = d.main.take() {
        fx.bolts.release(i);
    }
    for slot in [&mut d.light, &mut d.hot] {
        if let Some(i) = slot.take() {
            fx.lights.release(i);
        }
    }
    if let Some(i) = d.attract.take() {
        fx.pool.remove_force(i);
    }
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

/// The line light hangs on the channel, ending above the target.
fn hang_light(fx: &mut Fx, d: &Cast) {
    let Some(m) = d.main else { return };
    let (Some(a), Some(mut end)) = (fx.bolts.get(m).map(|b| b.a), fx.bolts.point(m, 0.85)) else { return };
    end.y = end.y.max(2.8);
    if let Some(l) = light(fx, d.light) {
        l.end = Some(end);
        l.pos = (a - end) * 1.8 + end;
    }
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    Kit::new(fx.pool)
}

impl Spell for Kit {
    type Cast = Cast;
    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, p: CastPhase) {
        phase(self, s, fx, c, d, p);
    }
    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        update(self, s, fx, c, d, dt);
    }
}

fn phase(kit: &Kit, settings: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
    let l = Look::read(settings);
    match phase {
        CastPhase::Charge => {
            release_all(fx, d);
            d.kit = Some(kit.clone());
            for arc in d.arcs.iter_mut() {
                let (s1, s2) = (fx.seed_int(), fx.seed_int());
                *arc = bolt(fx, &l, c.from, Vec3::new(c.from.x, 2.0, c.from.z), 0, 0, 0.25, 0.012, 8.0, 1.0, false, s1, s2, 1.0);
            }
            d.light = fx.lights.acquire();
            if let Some(li) = light(fx, d.light) {
                li.range = 7.0;
                li.color = l.light;
                li.intensity = 0.0;
            }
            d.hot = fx.lights.acquire();
            if let Some(li) = light(fx, d.hot) {
                li.range = 9.0;
            }
            d.attract = Some(fx.pool.add_force(Force::Attract { pos: c.from, strength: 30.0, softening: 0.6, swallow: 0.12, reach: 3.5 }));
            let (rx, rz) = (fx.rand() - 0.5, fx.rand() - 0.5);
            d.sky = Vec3::new(c.to.x + rx * 5.0, 18.0, c.to.z + rz * 5.0);
            d.strikes = 0;
            d.reseed = 0.0;
            d.damp = 0.0;
            d.thunder = false;
            d.punched = false;
            d.flash = 0.0;
        }
        CastPhase::Impact => {
            for slot in d.arcs.iter_mut() {
                if let Some(i) = slot.take() {
                    fx.bolts.release(i);
                }
            }
            if let Some(i) = d.attract.take() {
                fx.pool.remove_force(i);
            }
            if c.form == "Thunderstrike" {
                start_strike(fx, c, &l, d);
            } else {
                start_chain(fx, c, &l, d);
            }
        }
        CastPhase::Done => release_all(fx, d),
        _ => {}
    }
}

fn update(kit: &Kit, settings: &toml::Table, fx: &mut Fx, c: &CastCtx, d: &mut Cast, dt: f32) {
    let l = Look::read(settings);
    let mut kit = d.kit.take().unwrap_or_else(|| kit.clone());
    if c.phase == CastPhase::Charge {
        update_charge(fx, c, &l, d, &mut kit, dt);
    } else if c.form == "Thunderstrike" {
        update_strike(fx, c, &l, d, &mut kit, dt);
    } else {
        update_chain(fx, c, &l, d, &mut kit, dt);
    }
    // Storm light: the frame dims with the charge and comes back through the aftermath; the
    // flash decays on top of it.
    let amount = match c.phase {
        CastPhase::Charge => c.t / c.durations.charge,
        CastPhase::Linger => 1.0 - c.t / c.durations.linger,
        _ => 1.0,
    };
    d.flash *= (-dt * 7.0).exp();
    let gloom = GLOOM * if c.form == "Thunderstrike" { 1.0 } else { 0.5 } * amount;
    fx.flash.level += d.flash - gloom;
    d.kit = Some(kit);
}

fn update_charge(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, kit: &mut Kit, dt: f32) {
    let k = c.t / c.durations.charge;
    // Micro-arcs over the orb, reseeded every 50 ms.
    d.reseed -= dt;
    let reseed = d.reseed <= 0.0;
    for arc in d.arcs {
        let Some(h) = arc else { continue };
        if reseed {
            let r1 = Vec3::new(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize_or(Vec3::Y);
            let r2 = Vec3::new(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize_or(Vec3::X);
            let reach = 0.28 + 0.5 * k * fx.rand();
            let seed = fx.seed_int();
            if let Some(b) = fx.bolts.get_mut(h) {
                b.a = c.from + r1 * 0.28;
                b.b = c.from + r2 * reach;
                b.seed = seed;
            }
        }
        let on = if fx.rand() < 0.75 { 1.0 } else { 0.0 };
        if let Some(b) = fx.bolts.get_mut(h) {
            b.intensity = 25.0 * l.intensity * (0.4 + 0.6 * k) * on;
        }
    }
    if reseed {
        d.reseed = 0.05;
    }
    kit.mote.pos = c.from;
    kit.mote.vel = Vec3::ZERO;
    fx.pool.rate(&mut kit.mote, 2400.0 * l.sparks * k, dt);
    if l.cloud > 0.0 {
        kit.cloud.pos = Vec3::new(c.to.x, 15.0, c.to.z);
        kit.cloud.radius = 5.0;
        fx.pool.rate(&mut kit.cloud, 110.0 * l.cloud, dt);
    }
    let flicker = 0.6 + 0.4 * fx.rand();
    if let Some(li) = light(fx, d.light) {
        li.pos = c.from;
        li.end = None;
        li.intensity = 10.0 * l.intensity * k * flicker;
    }
    let _ = (l.damp, &mut d.damp);
}

fn start_strike(fx: &mut Fx, c: &mut CastCtx, l: &Look, d: &mut Cast) {
    // It strikes the highest thing there: the crown of a target, then the current runs down to
    // the floor.
    d.g = c.to;
    match c.target {
        Some(t) => d.g.y = fx.targets[t].top + 0.02,
        None => d.g.y = d.g.y.max(0.0),
    }
    d.f = Vec3::new(d.g.x, 0.0, d.g.z);
    let g = d.g;
    d.main = bolt(fx, l, d.sky, g, l.branches, (l.branches as f32 * 1.5).round() as u32, l.jag, 0.028, 9.0, 0.0, false, seeded(c, 1), seeded(c, 2), 0.8);
    // Leader: uneven steps, the pauses and lunges of the real thing.
    let mut s = 0.0;
    for r in d.rev.iter_mut().take(LEADER_STEPS) {
        s += 0.35 + 1.3 * fx.rand();
        *r = s;
    }
    for r in d.rev.iter_mut() {
        *r *= 0.9 / s;
    }
    d.n = l.restrikes.min(PEAK.len());
    let mut t = LEADER;
    for i in 0..d.n {
        d.at[i] = t;
        t += if i == 0 { 0.12 } else { 0.09 } + 0.05 * fx.rand();
    }
    if let Some(li) = light(fx, d.light) {
        li.range = 28.0;
        li.shadows = true;
    }
    hang_light(fx, d);
    // The strike point is a point source low down, off the struck target's axis.
    let mut away = d.sky - d.f;
    away.y = 0.0;
    if away.length_squared() < 1e-6 {
        away = Vec3::X;
    }
    d.hp = d.f + away.normalize() * 0.7;
    d.hp.y = 0.5;
    if let Some(li) = light(fx, d.hot) {
        li.end = None;
        li.shadows = true;
    }
    d.thunder_at = LEADER + c.to.distance(fx.camera) / SOUND_SPEED;
    // Upward streamers: from the strike point to the leader's tip, and failed ones off the
    // nearest other targets.
    d.ns = 0;
    if let Some(m) = d.main {
        d.tips[0] = fx.bolts.point(m, 0.86).unwrap_or(g);
        d.streamers[0] = bolt(fx, l, g, d.tips[0], 1, 1, 0.13, 0.012, 7.0, 0.0, false, seeded(c, 3), seeded(c, 4), 0.6);
        d.ns = 1;
        for j in 0..fx.targets.len() {
            if d.ns >= MAX_STREAMERS {
                break;
            }
            let other = fx.targets[j];
            if Some(j) == c.target || Vec3::new(other.pos.x, 0.0, other.pos.z).distance(Vec3::new(g.x, 0.0, g.z)) > 9.0 {
                continue;
            }
            let base = Vec3::new(other.pos.x, other.top, other.pos.z);
            let tip = base + Vec3::new((fx.rand() - 0.5) * 0.8, 1.1 + 0.9 * fx.rand(), (fx.rand() - 0.5) * 0.8);
            d.tips[d.ns] = tip;
            d.streamers[d.ns] = bolt(fx, l, base, tip, 0, 0, 0.14, 0.009, 7.0, 0.0, false, seeded(c, 5 + j as u32), seeded(c, 8 + j as u32), 0.0);
            d.ns += 1;
        }
    }
}

fn update_strike(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, kit: &mut Kit, dt: f32) {
    let Some(m) = d.main else { return };
    let tt = if c.phase == CastPhase::Impact { c.t } else { c.durations.impact + c.t };
    let dim = if fx.reduced { 0.35 } else { 1.0 };
    if tt < LEADER {
        // Stepped leader: dim and violet, every step a pulse at the tip.
        let x = tt / LEADER * LEADER_STEPS as f32;
        let k = (x as usize).min(LEADER_STEPS - 1);
        let len = d.rev[k] - if k > 0 { d.rev[k - 1] } else { 0.0 };
        let pulse = (-(x - k as f32) * 2.2).exp();
        let intensity = (2.5 + 130.0 * len * pulse) * l.intensity;
        let reveal = d.rev[k];
        if let Some(b) = fx.bolts.get_mut(m) {
            b.reveal = reveal;
            b.intensity = intensity;
            b.color = l.leader;
        }
        let mut end = fx.bolts.point(m, reveal).unwrap_or(d.g);
        end.y = end.y.max(2.8);
        if let Some(li) = light(fx, d.light) {
            li.end = Some(end);
            li.color = l.leader;
            li.intensity = intensity * 7.0 * dim;
        }
        let u = clamp01((tt - (LEADER - 0.075)) / 0.075);
        for (i, streamer) in d.streamers.iter().enumerate().take(d.ns) {
            if let Some(b) = streamer.and_then(|h| fx.bolts.get_mut(h)) {
                b.reveal = u * if i > 0 { 0.75 } else { 1.0 };
                b.intensity = 5.0 * l.intensity * (0.6 + 0.4 * pulse);
                b.color = l.leader;
            }
        }
        return;
    }
    for slot in d.streamers.iter_mut() {
        if let Some(h) = slot.take() {
            fx.bolts.release(h);
        }
    }
    d.ns = 0;
    while d.strikes < d.n && tt >= d.at[d.strikes] {
        d.strikes += 1;
        strike_burst(fx, c, l, d, kit);
    }
    let i = d.strikes.saturating_sub(1);
    let since = tt - d.at[i];
    let next = if d.strikes < d.n { d.at[d.strikes] - tt } else { 1e9 };
    let last = d.strikes == d.n;
    let peak = PEAK[i];
    let env = 0.75 * (-since / 0.028).exp() + 0.25 * (-since / 0.1).exp();
    // The channel keeps glowing between strokes: the residual, cooling.
    let glowing = 8.0 * (-since / if last { 0.5 } else { 0.3 }).exp();
    let cool = if last { clamp01((since - 0.08) / 0.55) } else { 0.0 };
    let (mut stroke_intensity, mut dart_on) = (0.0, false);
    if let Some(b) = fx.bolts.get_mut(m) {
        b.reveal = 1.0;
        b.color = lerp(l.core, WARM, cool);
        b.glow_color = lerp(l.glow_dim, l.warm_glow, cool);
        b.residual = if last { clamp01((since - 0.12) / 1.25) } else { 0.0 };
        if next < DART {
            // Dart leader: a bright head running down the same channel, no branches.
            b.dart = 1.0 - next / DART;
            b.stroke = 1.0;
            b.branch_level = 0.0;
            b.intensity = (glowing + 4.0) * l.intensity;
            b.width = 0.04;
            b.glow_width = 9.0;
            dart_on = true;
        } else {
            b.dart = -1.0;
            b.stroke = (since / RISE).min(1.0);
            b.branch_level = if i == 0 { 0.05 + 0.5 * (-since / 0.07).exp() } else { 0.1 * (-since / 0.03).exp() };
            b.intensity = (BOLT_INTENSITY * peak * env + glowing) * l.intensity;
            b.width = 0.04 + (CORE_WIDTH[i] - 0.04) * env + 0.035 * cool;
            // The air around the stroke glows metres wide, for a frame or two.
            b.glow_width = 9.0 + if i == 0 { 18.0 } else { 11.0 } * env;
        }
        if b.intensity < 0.03 {
            b.intensity = 0.0;
        }
        stroke_intensity = b.intensity;
    }
    let stroke = fx.bolts.get(m).map_or(1.0, |b| b.stroke);
    if !d.punched && since >= RISE {
        d.punched = true;
        if !fx.reduced {
            fx.punch.add(2.0, 0.06);
            fx.hitstop.start(0.03);
        }
    }
    if let Some(li) = light(fx, d.light) {
        // Never quite black between strokes: the channel still glows.
        li.color = lerp(l.light, WARM, cool);
        li.intensity = if dart_on { stroke_intensity * 3.0 } else { stroke_intensity * LIGHT_GAIN * (stroke + 0.25).min(1.0) } * dim;
    }
    let ember = 5.0 * (-since / 0.25).exp();
    let hp = d.hp;
    if let Some(li) = light(fx, d.hot) {
        li.pos = hp;
        li.color = lerp(l.light, EMBER, clamp01(since / 0.12));
        li.intensity = (BOLT_INTENSITY * peak * env * 1.5 + ember) * l.intensity * dim;
    }
    if !d.thunder && tt >= d.thunder_at {
        d.thunder = true;
        fx.shake += 0.55;
    }
    // Crawl arcs flicker and fade.
    let fade = (1.0 - (tt - LEADER) / (c.durations.impact + c.durations.linger - LEADER)).max(0.0);
    for &crawl in d.crawl.iter().take(d.nc) {
        let Some(h) = crawl else { continue };
        let on = tt - LEADER < 0.1 || fx.rand() < 0.35 * fade + 0.1;
        let reseed = fx.rand() < 0.2;
        let (s1, s2) = (fx.seed_int(), fx.seed_int());
        if let Some(b) = fx.bolts.get_mut(h) {
            b.intensity = if on { 11.0 * l.intensity * fade } else { 0.0 };
            if reseed {
                b.branch_seed = s1;
                b.seed = s2;
            }
        }
    }
    if c.phase == CastPhase::Linger {
        kit.ozone.pos = Vec3::new(d.f.x, 0.6, d.f.z);
        fx.pool.rate(&mut kit.ozone, 60.0 * fade, dt);
        kit.smoke.pos = Vec3::new(d.f.x, 0.15, d.f.z);
        kit.smoke.radius = 0.5;
        fx.pool.rate(&mut kit.smoke, 26.0 * fade * fade, dt);
    }
}

fn strike_burst(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, kit: &mut Kit) {
    let (g, f) = (d.g, d.f);
    let first = d.strikes == 1;
    let floor = g.y > 0.5;
    // Three flashes at most, whatever the settings say (WCAG 2.3.1).
    if d.strikes <= 3 {
        d.flash += if first { 1.1 } else if d.strikes == 2 { 0.6 } else { 0.35 } * l.intensity;
    }
    let low = Vec3::new(g.x, g.y.max(0.05), g.z);
    kit.spark.pos = low;
    fx.pool.burst(&kit.spark, if first { 130.0 } else { 40.0 } * l.sparks);
    kit.ember.pos = low;
    fx.pool.burst(&kit.ember, if first { 90.0 } else { 16.0 } * l.sparks);
    if floor {
        kit.spark.pos = Vec3::new(f.x, 0.05, f.z);
        fx.pool.burst(&kit.spark, if first { 90.0 } else { 20.0 } * l.sparks);
        kit.ember.pos = Vec3::new(f.x, 0.05, f.z);
        fx.pool.burst(&kit.ember, if first { 60.0 } else { 10.0 } * l.sparks);
    }
    // Ionised air round the contacts and the lower channel: the halo has body.
    kit.ion.pos = Vec3::new(g.x, g.y.max(0.3), g.z);
    fx.pool.burst(&kit.ion, if first { 18.0 } else { 7.0 });
    if let Some(m) = d.main {
        for k in 0..6 {
            if let Some(p) = fx.bolts.point(m, 0.62 + 0.06 * k as f32) {
                kit.ion.pos = p;
                fx.pool.burst(&kit.ion, if first { 3.0 } else { 1.0 });
            }
        }
    }
    if floor {
        kit.ion.pos = Vec3::new(f.x, 0.35, f.z);
        fx.pool.burst(&kit.ion, if first { 18.0 } else { 7.0 });
    }
    if !first {
        return;
    }
    // The strike blasts a dust or steam puff up off the floor: a rising column.
    kit.smoke.pos = Vec3::new(f.x, 0.25, f.z);
    kit.smoke.radius = 0.4;
    kit.smoke.vel = Vec3::new(0.0, 2.2, 0.0);
    fx.pool.burst(&kit.smoke, 55.0);
    kit.smoke.radius = 0.9;
    kit.smoke.vel = Vec3::new(0.0, 0.6, 0.0);
    fx.pool.burst(&kit.smoke, 25.0);
    kit.smoke.vel = Vec3::ZERO;
    // Floor crawl: short snapped arcs.
    let n = MAX_CRAWL.min((6.0 * l.crawl).round() as usize);
    d.nc = 0;
    let mut i = 0;
    while d.nc < n {
        let ang = i as f32 / n.max(1) as f32 * std::f32::consts::TAU + fx.rand();
        let len = (1.0 + 1.6 * fx.rand()) * l.crawl;
        let b = Vec3::new(f.x + ang.cos() * len, 0.02, f.z + ang.sin() * len);
        let Some(h) = bolt(fx, l, Vec3::new(f.x, 0.05, f.z), b, 2, 2, 0.16, 0.01, 7.0, 1.0, true, seeded(c, 40 + i as u32), seeded(c, 60 + i as u32), 0.7) else { break };
        d.crawl[d.nc] = Some(h);
        d.nc += 1;
        i += 1;
    }
    let targets = fx.targets;
    for t in targets {
        let dist = Vec2::new(t.pos.x - f.x, t.pos.z - f.z).length();
        if dist < 2.5 {
            fx.mark(t.entity, |s| {
                s.shock = SHOCK;
                s.burn = s.burn.max(0.4);
            });
        }
    }
}

// --- Chain Arc: focus -> target -> nearest targets -------------------------------------------

fn chain(fx: &Fx, c: &CastCtx, d: &mut Cast) {
    let mut cur = c.to;
    let mut used: u64 = 0;
    d.hops = 0;
    if let Some(t) = c.target {
        d.order[d.hops] = t;
        d.hops += 1;
        used = 1 << t;
        cur = fx.targets[t].pos;
    }
    while d.hops < MAX_CHAIN {
        let mut best = None;
        let mut bd = 9.0;
        for (j, t) in fx.targets.iter().enumerate().take(64) {
            if used & (1 << j) != 0 {
                continue;
            }
            let dd = t.pos.distance(cur);
            if dd < bd {
                bd = dd;
                best = Some(j);
            }
        }
        let Some(b) = best else { break };
        used |= 1 << b;
        d.order[d.hops] = b;
        d.hops += 1;
        cur = fx.targets[b].pos;
    }
}

fn start_chain(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast) {
    chain(fx, c, d);
    d.nc = 0;
    let mut a = c.from;
    for i in 0..d.hops {
        let t = fx.targets[d.order[i]];
        let b = Vec3::new(t.pos.x, t.pos.y + 1.1, t.pos.z);
        if let Some(h) = bolt(fx, l, a, b, 3, 4, l.jag * 1.25, 0.03, 8.0, 0.0, false, seeded(c, 10 + i as u32), seeded(c, 20 + i as u32), 0.5) {
            d.crawl[d.nc] = Some(h);
            d.nc += 1;
        }
        a = b;
    }
    if d.nc == 0 {
        return;
    }
    let first = d.crawl[0].and_then(|h| fx.bolts.get(h)).map(|b| (b.a, b.b));
    let last = d.crawl[d.nc - 1].and_then(|h| fx.bolts.get(h)).map(|b| b.b);
    if let (Some((fa, fb)), Some(li)) = (first, light(fx, d.light)) {
        li.range = 20.0;
        li.shadows = true;
        li.pos = fa;
        let mut end = fa.lerp(fb, 0.86);
        end.y = fa.y.max(2.2);
        li.end = Some(end);
    }
    if let (Some((_, fb)), Some(lb)) = (first, last)
        && let Some(li) = light(fx, d.hot) {
            li.range = 14.0;
            li.shadows = false;
            li.pos = Vec3::new(fb.x, 2.2, fb.z);
            li.end = Some(Vec3::new(lb.x, 2.2, lb.z));
        }
}

fn update_chain(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, kit: &mut Kit, dt: f32) {
    let on = c.phase == CastPhase::Impact;
    let dim = if fx.reduced { 0.35 } else { 1.0 };
    if d.nc == 0 {
        return;
    }
    d.reseed -= dt;
    let reseed = d.reseed <= 0.0;
    if reseed {
        d.reseed = 0.06;
    }
    let flick = if on { 0.6 + 0.4 * fx.rand() } else { 0.0 };
    let decay = if on { 0.0 } else { clamp01(c.t / 0.45) };
    for i in 0..d.nc {
        let Some(h) = d.crawl[i] else { continue };
        let (s1, s2) = (fx.seed_int(), fx.seed_int());
        let mut hit = false;
        if let Some(b) = fx.bolts.get_mut(h) {
            // The arc jumps on from target to target.
            b.reveal = if on { clamp01((c.t - i as f32 * 0.07) / 0.034) } else { 1.0 };
            if reseed && on {
                b.seed = s1;
                b.branch_seed = s2;
            }
            b.width = if on { 0.026 + 0.018 * flick } else { 0.026 };
            b.residual = decay;
            b.color = lerp(l.core, WARM, decay);
            b.glow_color = lerp(l.glow_dim, l.warm_glow, decay);
            b.intensity = if on { 30.0 * flick * l.intensity } else { (b.intensity * (-dt * 9.0).exp()).max(0.0) };
            hit = reseed && on && b.reveal >= 1.0;
        }
        if hit && i < d.hops {
            let t = fx.targets[d.order[i]];
            let at = Vec3::new(t.pos.x, t.pos.y + 1.1, t.pos.z);
            kit.spark.pos = at;
            fx.pool.burst(&kit.spark, 26.0 * l.sparks);
            kit.ember.pos = at;
            fx.pool.burst(&kit.ember, 6.0 * l.sparks);
            kit.ion.pos = at;
            fx.pool.burst(&kit.ion, 3.0);
            fx.mark(t.entity, |s| s.shock = SHOCK);
        }
    }
    let intensity = d.crawl[0].and_then(|h| fx.bolts.get(h)).map_or(0.0, |b| b.intensity);
    // An arc is a thin channel: it lights the floor around it, not the whole scene.
    if let Some(li) = light(fx, d.light) {
        li.intensity = intensity * 15.0 * dim;
    }
    if let Some(li) = light(fx, d.hot) {
        li.color = l.light;
        li.intensity = intensity * 8.0 * dim;
    }
}
