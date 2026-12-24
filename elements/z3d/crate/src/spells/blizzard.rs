//! Blizzard (after Ultra Elements' blizzard.js): snow driven sideways in dense streaks at every
//! depth, drift snow snaking along the floor, gusts thickening and thinning the air, visibility
//! collapsing to a bright cold grey, frost building on the floor and the targets, and a
//! flash-freeze as it dies. Nothing glows: it's all lit by the low sun and the sky.

use bevy::asset::RenderAssetUsages;
use bevy::asset::embedded_asset;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{Emitter, Force, FxBlend, Shape, ShapeDesc, ShapeId};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

pub const SNOW_SHADER: &str = "embedded://z3d_pack_elements/spells/blizzard_snow.wesl";
pub const AIR_SHADER: &str = "embedded://z3d_pack_elements/spells/blizzard_air.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "blizzard_snow.wesl");
    embedded_asset!(app, "blizzard_air.wesl");
}

/// Storms that can run at once (each owns an air cylinder and a streak field).
const STORMS: usize = 2;
/// The storm's ceiling (metres).
const TOP: f32 = 7.5;
/// Flakes a streak field can draw.
const MAX_FLAKES: u32 = 20_000;
const TAU: f32 = std::f32::consts::TAU;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `n` quads, each with its flake's number (the vertex shader places them).
pub fn streak_mesh(n: u32) -> Mesh {
    let mut pos = Vec::with_capacity(n as usize * 4);
    let mut data = Vec::with_capacity(n as usize * 4);
    let mut idx = Vec::with_capacity(n as usize * 6);
    for i in 0..n {
        for c in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
            pos.push([c[0], c[1], 0.0]);
            data.push([i as f32, 0.0, 0.0, 0.0]);
        }
        let b = i * 4;
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(ATTRIBUTE_FX[0], data);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

#[derive(Clone)]
pub struct Emitters {
    gather: Emitter,
    mote: Emitter,
    snow: Emitter,
    drift: Emitter,
    hail: Emitter,
    glint: Emitter,
}

#[derive(Clone, Copy)]
struct Storm {
    air: ShapeId,
    snow: ShapeId,
}

pub struct Kit {
    emitters: Emitters,
    storms: [Storm; STORMS],
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let pool = &*fx.pool;
    let kind = |name: &str| pool.kind(&format!("blizzard.{name}")).unwrap_or(0);
    let emitters = Emitters {
        gather: Emitter::new(kind("streak"), Shape::Shell, 1.7, 0.4, -3.5),
        mote: Emitter::new(kind("mote"), Shape::Shell, 1.3, 0.1, -2.2),
        snow: Emitter::new(kind("flake"), Shape::Disk, 3.0, 0.9, 0.0),
        drift: Emitter::new(kind("drift"), Shape::Line, 0.3, 0.5, 0.0),
        hail: Emitter::new(kind("chip"), Shape::Disk, 3.0, 1.2, 0.0),
        glint: Emitter::new(kind("glint"), Shape::Disk, 3.0, 1.5, 0.0),
    };
    // the proxy: a unit cylinder, y 0..1
    let cylinder: Mesh = Cylinder::new(1.0, 1.0).mesh().resolution(40).segments(1).build().translated_by(Vec3::Y * 0.5);
    let streaks = streak_mesh(MAX_FLAKES);
    let storms = std::array::from_fn(|i| {
        let mut air = ShapeDesc::new(format!("Blizzard air {i}"), cylinder.clone(), AIR_SHADER, FxBlend::Premultiplied);
        air.vertex = Some(AIR_SHADER.into());
        air.inside = true;
        let mut snow = ShapeDesc::new(format!("Blizzard snow {i}"), streaks.clone(), SNOW_SHADER, FxBlend::Premultiplied);
        snow.vertex = Some(SNOW_SHADER.into());
        Storm { air: fx.shapes.add(air), snow: fx.shapes.add(snow) }
    });
    Kit { emitters, storms }
}

struct Look {
    radius: f32,
    duration: f32,
    strength: f32,
    wind: f32,
    angle: f32,
    snow: f32,
    visibility: f32,
    spindrift: f32,
    streaks: f32,
    hail: f32,
    refraction: f32,
    frost: f32,
    freeze: f32,
    air: LinearRgba,
    glow: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        Look {
            radius: number(s, "radius", 4.0),
            duration: number(s, "duration", 6.0),
            strength: number(s, "strength", 1.0),
            wind: number(s, "wind", 10.0),
            angle: number(s, "angle", 25.0),
            snow: number(s, "snow", 1.0),
            visibility: number(s, "visibility", 1.0),
            spindrift: number(s, "spindrift", 1.0),
            streaks: number(s, "streaks", 1.0),
            hail: number(s, "hail", 1.0),
            refraction: number(s, "refraction", 1.0),
            frost: number(s, "frost", 1.0),
            freeze: number(s, "freeze", 1.0),
            air: colour(s, "air", "#dcecff"),
            glow: colour(s, "glow", "#86d2ff"),
        }
    }
}

fn mix(a: LinearRgba, b: LinearRgba, t: f32) -> Vec3 {
    Vec3::new(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

#[derive(Default)]
pub struct Cast {
    emitters: Option<Emitters>,
    storm: Option<usize>,
    push: Option<usize>,
    vortex: Option<usize>,
    light: Option<usize>,
    g: Vec3,
    w: Vec3,
    age: f32,
    env: f32,
    adv: f32,
    clock: f32,
    gust: f32,
    seed_f: f32,
    next_splat: f32,
    next_hit: f32,
    next_lee: f32,
    froze_all: bool,
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, frost: f32, pattern: Pattern, seed: u32, width: f32, x2: f32, z2: f32) {
    fx.ground.splat(Splat { x, z, radius, frost, pattern, seed: (seed % 100) as f32, width, x2, z2, ..default() });
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut z3d_engine::vfx::EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

impl Kit {
    fn release_all(&self, fx: &mut Fx, d: &mut Cast) {
        if let Some(i) = d.storm.take() {
            let s = self.storms[i];
            fx.shapes.get_mut(s.air).visible = false;
            fx.shapes.get_mut(s.snow).visible = false;
        }
        for f in [d.push.take(), d.vortex.take()].into_iter().flatten() {
            fx.pool.remove_force(f);
        }
        if let Some(i) = d.light.take() {
            fx.lights.release(i);
        }
    }

    /// The storm's shapes for this frame: e = how much storm there is (0..1).
    fn frame(&self, fx: &mut Fx, d: &mut Cast, l: &Look, dt: f32, e: f32) {
        // gusts: the wind surges and slackens (two slow beats and a sharper one)
        d.gust = 0.78 + 0.22 * (d.clock * 1.13 + d.seed_f * 9.0).sin() * (d.clock * 0.41 + 1.0).sin() + 0.18 * (d.clock * 2.7 + d.seed_f * 4.0).sin().max(0.0).powi(6);
        let v = l.wind * l.strength * d.gust * (0.25 + 0.75 * e);
        d.adv += v * dt;
        d.clock += dt;
        let Some(i) = d.storm else { return };
        let storm = self.storms[i];
        let (g, w, r) = (d.g, d.w, l.radius);
        let rh = 3.3 * r + 1.0;   // the proxy: round the heart and the plume downwind
        let shared = [
            Vec4::new(g.x, g.z, r, d.clock),
            Vec4::new(w.x, w.z, d.adv, e),
            Vec4::new(0.09 * l.visibility * (0.7 + 0.5 * d.gust), 1.4 * l.spindrift, 4.5, 1.0),
            Vec4::new(0.0, TOP, 2.2, d.seed_f * 13.0),
        ];
        let centre = Vec3::new(g.x + w.x * 1.2 * r, 0.0, g.z + w.z * 1.2 * r);
        let air = fx.shapes.get_mut(storm.air);
        air.visible = e > 0.01;
        air.transform = Transform::from_translation(centre).with_scale(Vec3::new(rh, TOP, rh));
        air.params[..4].copy_from_slice(&shared);
        air.params[4] = Vec4::new(centre.x, centre.z, rh, TOP);
        air.params[5] = Vec3::new(l.air.red, l.air.green, l.air.blue).extend(0.0);
        air.params[6] = Vec4::new(0.22, 1.3, 0.0, 0.0);
        // the snow: a box reaching from the lens towards the storm (the gate keeps them in it)
        let cam = fx.camera;
        let (cx, cz) = (g.x + w.x * 1.1 * r - cam.x, g.z + w.z * 1.1 * r - cam.z);
        let cd = (cx * cx + cz * cz).sqrt();
        let ck = if cd > 5.0 { 5.0 / cd } else { 1.0 };
        let snow = fx.shapes.get_mut(storm.snow);
        snow.visible = e > 0.01;
        snow.transform = Transform::IDENTITY;
        snow.params[..4].copy_from_slice(&shared);
        snow.params[4] = Vec4::new(cam.x + cx * ck, 0.5 * TOP, cam.z + cz * ck, d.clock);
        snow.params[5] = Vec4::new(20.0, TOP, 20.0, d.adv);
        snow.params[6] = Vec4::new(w.x, -0.16, w.z, v * (1.0 / 40.0) * l.streaks + 0.01);
        snow.params[7] = Vec4::new(0.02, 1.0, 0.12, 0.3);
        snow.params[8] = Vec4::new(0.4, 2.6, 0.03 * l.refraction, 0.3);
        snow.params[9] = Vec4::new(0.85, 0.0, 0.0, 0.0);
        snow.params[10] = mix(l.air, LinearRgba::WHITE, 0.75).extend(0.0);
        snow.params[11] = Vec4::new(if e > 0.01 { (16_000.0 * l.snow).min(MAX_FLAKES as f32) } else { 0.0 }, 0.0, 0.0, 0.0);
    }
}

/// The push gust and the vortex follow the storm.
fn gusts(fx: &mut Fx, d: &Cast, l: &Look, e: f32) {
    let (g, w, r, sp) = (d.g, d.w, l.radius, l.strength);
    if let Some(i) = d.push {
        fx.pool.set_force(i, Force::Push { pos: Vec3::new(g.x - w.x * 2.2 * r, 0.8, g.z - w.z * 2.2 * r), dir: w, speed: l.wind * sp * d.gust, radius: 2.4 * r, length: 6.0 * r, grip: 1.6 * e });
    }
    if let Some(i) = d.vortex {
        fx.pool.set_force(i, Force::Vortex { pos: g, axis: Vec3::Y, radius: 0.45 * r, circulation: 10.0 * r * sp * e, lift: 0.4 * e, inflow: 0.6 * e, height: 5.0 });
    }
}

/// A line across the wind, upwind of the heart, for spindrift.
fn drift_line(e: &mut Emitter, d: &Cast, r: f32, back: f32) {
    let (g, w) = (d.g, d.w);
    let (cx, cz) = (g.x - w.x * r * back, g.z - w.z * r * back);
    e.pos = Vec3::new(cx + w.z * r, 0.12, cz - w.x * r);
    e.end = Vec3::new(cx - w.z * r, 0.12, cz + w.x * r);
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        match phase {
            CastPhase::Charge => {
                self.release_all(fx, d);
                d.emitters = Some(self.emitters.clone());
                c.durations.linger = l.duration + 1.6;
                d.g = Vec3::new(c.to.x, 0.0, c.to.z);
                // the wind blows across the cast, swung towards the caster's side by `angle`
                let (mut dx, mut dz) = (c.to.x - c.from.x, c.to.z - c.from.z);
                let len = (dx * dx + dz * dz).sqrt().max(1e-6);
                let an = l.angle.to_radians();
                dx /= len;
                dz /= len;
                d.w = Vec3::new(-dz * an.cos() - dx * an.sin(), 0.0, dx * an.cos() - dz * an.sin()).normalize_or(Vec3::X);
                d.age = 0.0;
                d.env = 0.0;
                d.adv = 0.0;
                d.clock = 0.0;
                d.gust = 1.0;
                d.next_splat = 0.0;
                d.next_hit = 0.0;
                d.next_lee = 0.6;
                d.froze_all = false;
                d.seed_f = (c.seed % 997) as f32 / 997.0;
                d.storm = (0..STORMS).find(|&i| !fx.shapes.get(self.storms[i].air).visible && !fx.shapes.get(self.storms[i].snow).visible);
                d.push = Some(fx.pool.add_force(Force::Push { pos: d.g, dir: d.w, speed: 0.0, radius: 1.0, length: 1.0, grip: 0.0 }));
                d.vortex = Some(fx.pool.add_force(Force::Vortex { pos: d.g, axis: Vec3::Y, radius: 1.0, circulation: 0.0, lift: 0.0, inflow: 0.0, height: 5.0 }));
                d.light = fx.lights.acquire();
                if let Some(li) = light(fx, d.light) {
                    li.range = 9.0;
                    li.intensity = 0.0;
                    let m = mix(l.glow, LinearRgba::WHITE, 0.55);
                    li.color = LinearRgba::rgb(m.x, m.y, m.z);
                    li.shadows = false;
                }
            }
            CastPhase::Release => fx.shake += 0.08,
            CastPhase::Impact => {
                // the storm hits: a gust front of snow rolls over the target, frost rings the heart
                d.age = 0.0;
                let Some(mut e) = d.emitters.take() else { return };
                let (g, r, w) = (d.g, l.radius, d.w);
                e.snow.pos = Vec3::new(g.x - w.x * r, 1.2, g.z - w.z * r);
                e.snow.radius = r;
                e.snow.vel = Vec3::new(w.x * 9.0, 0.5, w.z * 9.0);
                fx.pool.burst(&e.snow, 500.0 * l.snow);
                drift_line(&mut e.drift, d, r, 1.0);
                e.drift.vel = Vec3::new(w.x * 10.0, 0.6, w.z * 10.0);
                e.drift.size_scale = 1.1;
                fx.pool.burst(&e.drift, 60.0 * l.spindrift);
                if l.frost > 0.0 {
                    splat(fx, g.x, g.z, 0.55 * r, 0.9 * l.frost, Pattern::Noise, c.seed + 5, 0.0, f32::NAN, f32::NAN);
                }
                fx.impacts.add(ImpactKind::Frost, Vec3::new(g.x, 0.8, g.z), r * 1.1, 0.5, l.duration + 3.0, Some(l.glow));
                fx.shake += 0.25;
                if !fx.reduced {
                    fx.punch.add(0.6, 0.12);
                }
                d.emitters = Some(e);
            }
            CastPhase::Done => self.release_all(fx, d),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let l = Look::read(s);
        let Some(mut e) = d.emitters.take() else { return };
        d.age += dt;
        let r = l.radius;
        if c.phase == CastPhase::Charge {
            // the orb drinks in wind and cold; over the target the wind gets up
            let k = (c.t / c.durations.charge).min(1.0);
            e.gather.pos = c.from;
            fx.pool.rate(&mut e.gather, 260.0 * l.streaks * (0.3 + 0.7 * k), dt);
            if k < 0.8 {
                e.mote.pos = c.from;
                e.mote.vel = Vec3::ZERO;
                fx.pool.rate(&mut e.mote, 600.0 * (1.0 - k / 0.8), dt);
            }
            let env = 0.3 * k * k;
            d.env = env;
            gusts(fx, d, &l, env);
            // the first spindrift lifts off the floor upwind
            drift_line(&mut e.drift, d, r, 1.1);
            e.drift.vel = Vec3::new(d.w.x * 4.0, 0.3, d.w.z * 4.0);
            e.drift.size_scale = 0.8;
            fx.pool.rate(&mut e.drift, 30.0 * l.spindrift * k, dt);
            let g = d.g;
            if let Some(li) = light(fx, d.light) {
                li.pos = Vec3::new(g.x, 1.6, g.z);
                li.intensity = 1.5 * k;
            }
            self.frame(fx, d, &l, dt, env);
            d.emitters = Some(e);
            return;
        }
        // the storm comes in hard on impact, holds, and dies over the last 1.6 s
        let lin = c.durations.linger;
        d.env = if c.phase == CastPhase::Linger { 1.0 - smooth(lin - 1.6, lin - 0.1, c.t) } else { 0.3 + 0.7 * smooth(0.0, 0.35, c.t) };
        if c.phase == CastPhase::Linger && !d.froze_all && c.t >= lin - 1.4 {
            flash_freeze(fx, c, &l, d, &mut e);
        }
        storm(fx, c, &l, d, &mut e, dt);
        self.frame(fx, d, &l, dt, d.env);
        d.emitters = Some(e);
    }
}

fn storm(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, e: &mut Emitters, dt: f32) {
    let (g, w, r, env) = (d.g, d.w, l.radius, d.env);
    let k = (d.age / l.duration.max(0.1)).min(1.0);   // how far the freeze has got
    gusts(fx, d, l, env);
    // lit flakes swirling in the heart, spindrift veils racing over the floor, a little hail
    let y = 0.6 + 3.2 * fx.rand();
    e.snow.pos = Vec3::new(g.x - w.x * 0.5 * r, y, g.z - w.z * 0.5 * r);
    e.snow.radius = 0.9 * r;
    e.snow.vel = Vec3::new(w.x * 5.0, -0.8, w.z * 5.0);
    fx.pool.rate(&mut e.snow, 700.0 * l.snow * env, dt);
    drift_line(&mut e.drift, d, r, 0.9);
    e.drift.vel = Vec3::new(w.x * l.wind * 0.8, 0.25, w.z * l.wind * 0.8);
    e.drift.size_scale = 0.7 + 0.4 * fx.rand();
    fx.pool.rate(&mut e.drift, 45.0 * l.spindrift * env * d.gust, dt);
    e.hail.pos = Vec3::new(g.x, 4.2, g.z);
    e.hail.radius = 0.9 * r;
    e.hail.vel = Vec3::new(w.x * 3.0, -7.0, w.z * 3.0);
    e.hail.size_scale = 0.6;
    fx.pool.rate(&mut e.hail, 8.0 * l.hail * env, dt);
    e.glint.pos = Vec3::new(g.x, 3.0, g.z);
    e.glint.radius = 0.9 * r;
    e.glint.vel = Vec3::new(w.x * 4.0, -2.0, w.z * 4.0);
    fx.pool.rate(&mut e.glint, 24.0 * l.hail * env, dt);

    // the floor freezes from the heart outwards, rime lands inside, snow streaks in the lee
    if l.frost > 0.0 && d.age >= d.next_splat && env > 0.2 {
        d.next_splat = d.age + 0.3;
        splat(fx, g.x, g.z, 1.0, (0.3 + 0.4 * (r * (0.25 + 0.75 * k) - 0.6).max(0.0)) * l.frost, Pattern::Radial, c.seed + 3, 0.0, f32::NAN, f32::NAN);
        let a = fx.rand() * TAU;
        let rr = r * fx.rand().sqrt() * (0.3 + 0.7 * k);
        let (x, z) = (g.x + a.cos() * rr, g.z + a.sin() * rr);
        let len = 1.2 + 2.5 * fx.rand();
        let width = 0.12 + 0.12 * fx.rand();
        splat(fx, x, z, 0.9, 1.1 * l.frost * env, Pattern::Line, c.seed + 7 + (d.next_splat * 10.0) as u32, width, x + w.x * len, z + w.z * len);
    }
    // the targets inside ice over (deeper at the heart), and snow drifts in their lee
    for (i, t) in { let targets = fx.targets; targets.iter().copied().enumerate() } {
        let dist = Vec2::new(t.pos.x - g.x, t.pos.z - g.z).length();
        if dist > 1.6 * r {
            continue;
        }
        let near = 1.0 - 0.45 * (dist / r).min(1.0);
        if l.freeze > 0.0 {
            fx.mark(t.entity, |s| s.freeze = s.freeze.max((k * l.freeze * near * 1.2).min(1.0)));
        }
        if l.frost > 0.0 && d.age >= d.next_lee && env > 0.3 {
            splat(fx, t.pos.x + w.x * 0.4, t.pos.z + w.z * 0.4, 0.5, 1.2 * l.frost, Pattern::Line, c.seed + 31 + i as u32, 0.18, t.pos.x + w.x * 2.4, t.pos.z + w.z * 2.4);
        }
    }
    if d.age >= d.next_lee {
        d.next_lee = d.age + 0.9;
    }
    // a faint cold fill inside the storm: sky light bounced round in the snow
    if let Some(li) = light(fx, d.light) {
        li.pos = Vec3::new(g.x, 1.4, g.z);
        li.range = 1.8 * r + 2.0;
        li.intensity = 2.5 * env;
    }
}

/// As the wind dies, everything still inside snaps to ice.
fn flash_freeze(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast, e: &mut Emitters) {
    let (g, r, w) = (d.g, l.radius, d.w);
    d.froze_all = true;
    if l.frost > 0.0 {
        splat(fx, g.x, g.z, r * 0.95, 1.2 * l.frost, Pattern::Noise, c.seed + 19, 0.0, f32::NAN, f32::NAN);
        splat(fx, g.x + w.x * r * 0.5, g.z + w.z * r * 0.5, r * 1.1, l.frost, Pattern::Noise, c.seed + 23, 0.0, f32::NAN, f32::NAN);
    }
    fx.impacts.add(ImpactKind::Frost, Vec3::new(g.x, 0.8, g.z), r * 1.3, 1.0, 7.0, Some(l.glow));
    e.glint.pos = Vec3::new(g.x, 0.15, g.z);
    e.glint.radius = r;
    e.glint.vel = Vec3::new(0.0, 1.6, 0.0);
    fx.pool.burst(&e.glint, 220.0 * l.hail);
    if l.freeze > 0.0 {
        for t in { let targets = fx.targets; targets.iter().copied() } {
            if Vec2::new(t.pos.x - g.x, t.pos.z - g.z).length() < 1.2 * r {
                fx.mark(t.entity, |s| s.freeze = 1.0);
            }
        }
    }
    fx.shake += 0.15;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_quad_knows_its_flake() {
        let mesh = streak_mesh(3);
        assert_eq!(mesh.count_vertices(), 12);
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(data)) = mesh.attribute(ATTRIBUTE_FX[0]) else { panic!() };
        assert_eq!(data[0][0], 0.0);
        assert_eq!(data[11][0], 2.0);
    }
}
