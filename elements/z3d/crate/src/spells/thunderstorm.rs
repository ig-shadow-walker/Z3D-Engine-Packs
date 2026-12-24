//! Thunderstorm (wind, lightning and water). The caster's focus drinks in wind and charge while a
//! dark deck spreads out overhead from the target and starts to turn, flickering from inside. Then
//! the first strike and the gust front land together, and the rain comes in with it, driven in
//! sheets round the cell. Strikes keep arriving, staggered: a stepped leader, the return stroke,
//! restrikes on the same channel, Lichtenberg burns, crawl arcs, sparks, steam, thunder arriving
//! late. Spider lightning crawls along the base between them. The floor soaks and puddles reflect
//! the flashes; targets are soaked and shocked. Finally the rain thins and the deck erodes away.
//!
//! Nothing here glows but the bolts: rain and cloud are lit media, lit by the sky and the flashes.
//! While the deck is overhead the sun and the sky's light really dim (`ScreenFlash::shade`), so
//! the scene sits in the storm's shadow and flashes stand out. One sky for every cast: overlapping
//! casts share it (the newest sets its centre).
//!
//! Ported from Ultra Elements' thunderstorm.js (MIT, see the pack's LICENSE-ultra-elements). Its
//! settings, presets, timings and particle kinds are in `thunderstorm.spell.toml`.

use std::sync::Mutex;

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::{Emitter, Force, FxBlend, ShapeDesc, ShapeId, Shape};

use crate::bolts::Bolt;
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const TAU: f32 = std::f32::consts::TAU;
const MAX_STRIKES: usize = 4;
const MAX_CRAWL: usize = 3;
const N_ARCS: usize = 3;
/// Seconds the deck takes to erode away at the end.
const FADE: f32 = 3.2;
/// The storm proxy's radius (m).
const RCYL: f32 = 75.0;
const NF: usize = 4;
/// Drops the rain mesh holds (the original's 13000 at rain 1, up to rain 2).
const RAIN_MAX: usize = 26_000;
const RAIN_BASE: f32 = 13_000.0;
/// The original's units from the light effect shaders get: its sun as ours (9.7 against our
/// nominal 0.6), its sky's light as ours (about 0.6 against 0.25).
const SUN_UNITS: f32 = 16.0;
const AMB_UNITS: f32 = 2.4;
/// Lit radiance in the original's units back to the scene's light: nits per unit, as effects'
/// own light (`VfxSettings::NITS_PER_UNIT`); a sunlit floor there and here then match.
const LIT_SCALE: f32 = z3d_engine::vfx::VfxSettings::NITS_PER_UNIT;
/// Speed of sound: thunder arrives late.
const SOUND_SPEED: f32 = 343.0;

const STORM: &str = "embedded://z3d_pack_elements/spells/thunderstorm_storm.wesl";
const RAIN: &str = "embedded://z3d_pack_elements/spells/thunderstorm_rain.wesl";
const FILM: &str = "embedded://z3d_pack_elements/spells/thunderstorm_film.wesl";
const DOME: &str = "embedded://z3d_pack_elements/spells/thunderstorm_dome.wesl";

pub fn plugin(app: &mut App) {
    bevy::shader::load_shader_library!(app, "thunderstorm_sky.wesl");
    embedded_asset!(app, "thunderstorm_storm.wesl");
    embedded_asset!(app, "thunderstorm_rain.wesl");
    embedded_asset!(app, "thunderstorm_film.wesl");
    embedded_asset!(app, "thunderstorm_dome.wesl");
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::rgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

fn rgb(c: LinearRgba) -> Vec4 {
    Vec4::new(c.red, c.green, c.blue, 0.0)
}

/// The settings, read from the file (with the cast's preset).
struct Look {
    radius: f32,
    duration: f32,
    height: f32,
    strikes: f32,
    intensity: f32,
    branches: u32,
    jag: f32,
    spin: f32,
    rain: f32,
    sheets: f32,
    wind: f32,
    angle: f32,
    gust: f32,
    darkness: f32,
    wetness: f32,
    core: LinearRgba,
    glow: LinearRgba,
    glow_dim: LinearRgba,
    flash_col: LinearRgba,
    cloud: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        let core = colour(s, "core", "#dfe9ff");
        let glow = colour(s, "glow", "#6f80ff");
        Look {
            radius: number(s, "radius", 9.0),
            duration: number(s, "duration", 8.0),
            height: number(s, "height", 9.5),
            strikes: number(s, "strikes", 1.0),
            intensity: number(s, "intensity", 1.0),
            branches: number(s, "branches", 7.0).round().max(0.0) as u32,
            jag: number(s, "jag", 0.12),
            spin: number(s, "spin", 1.0),
            rain: number(s, "rain", 1.0),
            sheets: number(s, "sheets", 1.0),
            wind: number(s, "wind", 1.0),
            angle: number(s, "angle", 195.0),
            gust: number(s, "gust", 1.0),
            darkness: number(s, "darkness", 1.0),
            wetness: number(s, "wetness", 1.0),
            core,
            glow,
            glow_dim: LinearRgba::rgb(glow.red * 0.08, glow.green * 0.08, glow.blue * 0.08),
            flash_col: lerp(glow, core, 0.86),
            cloud: colour(s, "cloud", "#8b8e92"),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Flash {
    pos: Vec3,
    i: f32,
    tau: f32,
}

/// The one sky every cast feeds.
struct Sky {
    cover: f32,
    rain: f32,
    erode: f32,
    dim: f32,
    spin: f32,
    wet: f32,
    x: f32,
    z: f32,
    burst: f32,
    w_cover: f32,
    w_rain: f32,
    w_erode: f32,
    w_dim: f32,
    wx: f32,
    wz: f32,
    live: u32,
    casts: u32,
    time: f32,
    last: f32,
    flashes: [Flash; NF],
}

impl Default for Sky {
    fn default() -> Self {
        Sky { cover: 0.0, rain: 0.0, erode: 0.0, dim: 0.0, spin: 0.0, wet: 0.0, x: 0.0, z: 0.0, burst: 0.0, w_cover: 0.0, w_rain: 0.0, w_erode: 1.0, w_dim: 0.0, wx: 0.0, wz: 0.0, live: 0, casts: 0, time: 0.0, last: -1.0, flashes: [Flash { tau: 0.1, ..default() }; NF] }
    }
}

impl Sky {
    fn flash_add(&mut self, pos: Vec3, i: f32, tau: f32, reduced: bool) {
        let mut best = 0;
        for k in 1..NF {
            if self.flashes[k].i < self.flashes[best].i {
                best = k;
            }
        }
        self.flashes[best] = Flash { pos, i: i * if reduced { 0.45 } else { 1.0 }, tau };
    }

    fn brightest(&self) -> Flash {
        let mut top = self.flashes[0];
        for f in &self.flashes[1..] {
            if f.i > top.i {
                top = *f;
            }
        }
        top
    }
}

#[derive(Clone)]
struct Kit {
    gather: Emitter,
    mote: Emitter,
    spark: Emitter,
    smoke: Emitter,
    spray: Emitter,
    steam: Emitter,
    drop: Emitter,
    scud: Emitter,
    gust: Emitter,
    leaf: Emitter,
}

/// The spell: its emitters, its four shapes and the shared sky.
pub struct Thunderstorm {
    kit: Kit,
    storm: ShapeId,
    rain: ShapeId,
    film: ShapeId,
    dome: ShapeId,
    sky: Mutex<Sky>,
}

#[derive(Default, Clone, Copy)]
struct Strike {
    live: bool,
    hit: bool,
    t: f32,
    leader: f32,
    left: u32,
    next_r: f32,
    bolt: Option<usize>,
    light: Option<usize>,
    crawl: [Option<usize>; MAX_CRAWL],
    nc: usize,
    a: Vec3,
    g: Vec3,
    dist: f32,
    power: f32,
}

/// One cast's state.
#[derive(Default)]
pub struct Cast {
    kit: Option<Kit>,
    strikes: [Strike; MAX_STRIKES],
    arcs: [Option<usize>; N_ARCS],
    spider: Option<usize>,
    spider_t: f32,
    spider_len: f32,
    g: Vec3,
    glow: Option<usize>,
    wind: Option<usize>,
    vortex: Option<usize>,
    shock: Option<usize>,
    age: f32,
    next: f32,
    count: u32,
    last_target: Option<usize>,
    reseed: f32,
    ic_t: f32,
    ic_left: u32,
    icx: f32,
    icz: f32,
    gust_r: f32,
    gust_on: bool,
    gust_hit: u64,
    wet_t: f32,
    last_flash: f32,
    seed_f: f32,
    /// Thunder on its way: seconds left, trauma.
    thunder: [(f32, f32); 6],
    counted: bool,
}

fn rain_mesh() -> Mesh {
    let mut pos = Vec::with_capacity(RAIN_MAX * 4);
    let mut seed = Vec::with_capacity(RAIN_MAX * 4);
    let mut index = Vec::with_capacity(RAIN_MAX * 4);
    let mut ids = Vec::with_capacity(RAIN_MAX * 6);
    // The original's per-drop random numbers: an LCG from 12345.
    let mut s: u32 = 12345;
    let mut next = || {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        s as f32 / 4_294_967_296.0
    };
    for i in 0..RAIN_MAX {
        let r = [next(), next(), next(), next()];
        for corner in [[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]] {
            pos.push(corner);
            seed.push(r);
            index.push([i as f32, 0.0, 0.0, 0.0]);
        }
        let b = (i * 4) as u32;
        ids.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(ATTRIBUTE_FX[0], seed);
    mesh.insert_attribute(ATTRIBUTE_FX[1], index);
    mesh.insert_indices(Indices::U32(ids));
    mesh
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Thunderstorm {
    let kind = |name: &str| fx.pool.kind(&format!("thunderstorm.{name}")).unwrap_or(0);
    let kit = Kit {
        gather: Emitter::new(kind("streak"), Shape::Shell, 1.7, 0.4, -3.5),
        mote: Emitter::new(kind("mote"), Shape::Shell, 2.2, 0.2, 0.0),
        spark: Emitter::new(kind("spark"), Shape::Sphere, 0.15, 6.0, 3.0),
        smoke: Emitter::new(kind("smoke"), Shape::Disk, 0.8, 0.4, 0.0),
        spray: Emitter::new(kind("spray"), Shape::Sphere, 0.3, 2.2, 0.0),
        steam: Emitter::new(kind("mist"), Shape::Disk, 1.2, 0.4, 0.0),
        drop: Emitter::new(kind("drop"), Shape::Sphere, 0.25, 4.0, 2.5),
        scud: Emitter::new(kind("scud"), Shape::Ring, 2.0, 0.5, 0.0),
        gust: Emitter::new(kind("gust"), Shape::Ring, 1.0, 1.2, 8.0),
        leaf: Emitter::new(kind("leaf"), Shape::Ring, 2.0, 1.4, 5.0),
    };
    let cylinder: Mesh = Cylinder::new(RCYL, 62.0).mesh().resolution(32).segments(1).build().translated_by(Vec3::Y * 30.0);
    let mut storm = ShapeDesc::new("Thunderstorm deck", cylinder, STORM, FxBlend::Premultiplied);
    storm.inside = true;
    storm.reads_depth = true;
    storm.depth_bias = -2000.0;
    let mut rain = ShapeDesc::new("Thunderstorm rain", rain_mesh(), RAIN, FxBlend::Add);
    rain.vertex = Some(RAIN.into());
    let disc: Mesh = Circle::new(1.0).mesh().resolution(72).build().rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
    let mut film = ShapeDesc::new("Thunderstorm wet floor", disc, FILM, FxBlend::Refract);
    film.reads_depth = true;
    let ball: Mesh = Sphere::new(340.0).mesh().uv(16, 10);
    let mut dome = ShapeDesc::new("Thunderstorm sky", ball, DOME, FxBlend::Blend);
    dome.depth_bias = -10_000.0;
    Thunderstorm { kit, storm: fx.shapes.add(storm), rain: fx.shapes.add(rain), film: fx.shapes.add(film), dome: fx.shapes.add(dome), sky: Mutex::new(Sky::default()) }
}

#[allow(clippy::too_many_arguments)]
fn bolt(fx: &mut Fx, l: &Look, a: Vec3, b: Vec3, branches: u32, sub: u32, jag: f32, width: f32, glow_width: f32, reveal: f32, snap: bool) -> Option<usize> {
    let (seed, branch_seed) = (fx.seed_int(), fx.seed_int());
    fx.bolts.acquire(Bolt { a, b, branches, sub_branches: sub, jag, width, color: l.core, glow_color: l.glow_dim, intensity: 0.0, glow_width, reveal, snap_to_floor: snap, seed, branch_seed, ..Bolt::default() })
}

fn set_bolt(fx: &mut Fx, slot: Option<usize>, f: impl FnOnce(&mut Bolt)) {
    if let Some(b) = slot.and_then(|i| fx.bolts.get_mut(i)) {
        f(b);
    }
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, pattern: Pattern, seed: u32, wet: f32, heat: f32, char: f32, glow: f32) {
    fx.ground.splat(Splat { x, z, radius, pattern, seed: (seed % 1000) as f32, wet, heat, char, glow, ..default() });
}

#[allow(clippy::too_many_arguments)]
fn shock(fx: &mut Fx, x: f32, z: f32, r0: f32, r1: f32, dur: f32, thick: f32, dist: f32) {
    fx.shocks.spawn(Shock { pos: Vec3::new(x, 0.04, z), radius0: r0, radius1: r1, duration: dur, thickness: thick, distortion: dist, ground: true, intensity: 0.0, ..default() });
}

fn end_strike(fx: &mut Fx, s: &mut Strike) {
    s.live = false;
    if let Some(b) = s.bolt.take() {
        fx.bolts.release(b);
    }
    if let Some(l) = s.light.take() {
        fx.lights.release(l);
    }
    for h in s.crawl.iter_mut() {
        if let Some(b) = h.take() {
            fx.bolts.release(b);
        }
    }
    s.nc = 0;
}

fn release_all(fx: &mut Fx, d: &mut Cast) {
    for s in d.strikes.iter_mut() {
        end_strike(fx, s);
    }
    for h in d.arcs.iter_mut().chain(std::iter::once(&mut d.spider)) {
        if let Some(b) = h.take() {
            fx.bolts.release(b);
        }
    }
    if let Some(l) = d.glow.take() {
        fx.lights.release(l);
    }
    for f in [d.wind.take(), d.vortex.take(), d.shock.take()].into_iter().flatten() {
        fx.pool.remove_force(f);
    }
}

impl Thunderstorm {
    /// The sky follows what the casts asked for last frame, and falls away with none alive.
    fn tick(&self, fx: &mut Fx, l: &Look, sky: &mut Sky, dt: f32) {
        let k = 1.0 - (-dt * 5.0).exp();
        sky.cover += (sky.w_cover - sky.cover) * k;
        sky.rain += (sky.w_rain - sky.rain) * k;
        sky.erode += (sky.w_erode - sky.erode) * k;
        sky.dim += (sky.w_dim - sky.dim) * k;
        sky.burst *= (-dt * 0.9).exp();
        sky.w_cover = 0.0;
        sky.w_rain = 0.0;
        sky.w_dim = 0.0;
        let alive = sky.cover > 0.002 || sky.live > 0;
        if sky.live > 0 {
            if sky.cover < 0.02 {
                sky.x = sky.wx;
                sky.z = sky.wz;
            } else {
                sky.x += (sky.wx - sky.x) * k;
                sky.z += (sky.wz - sky.z) * k;
            }
        }
        sky.live = 0;
        sky.w_erode = 1.0;
        sky.wet = (sky.wet + dt * 0.3 * if sky.rain > 0.1 { sky.rain } else { 0.0 }).min(1.0);
        if !alive {
            sky.wet = (sky.wet - dt * 0.2).max(0.0);
        }
        for f in sky.flashes.iter_mut() {
            f.i *= (-dt / f.tau).exp();
            if f.i < 0.01 {
                f.i = 0.0;
            }
        }
        let dm = sky.dim.min(1.0);
        if dm > 0.003 {
            fx.flash.shade = fx.flash.shade.max(dm);
        }
        for id in [self.storm, self.rain, self.film, self.dome] {
            fx.shapes.get_mut(id).visible = alive;
        }
        if !alive {
            return;
        }
        sky.time += dt;
        sky.spin += dt * 0.075 * l.spin * (sky.cover * 1.5).min(1.0);
        let h = l.height;
        let fall = 12.5;
        let drift = 7.0 * l.wind * h / fall * (1.0 + 0.4 * (sky.time * 0.9).sin() * (sky.time * 0.37 + 1.0).sin());
        let an = l.angle.to_radians();
        // The open sky's light, in the original's units.
        let base_amb = fx.flash.open_ambient.truncate() * AMB_UNITS;
        let base_sun = fx.flash.open_sun.truncate() * SUN_UNITS;
        let lum = 0.3 * base_amb.x + 0.6 * base_amb.y + 0.1 * base_amb.z;
        // Brightest flash first: it casts the deck's relief.
        let mut order = sky.flashes;
        let top = (0..NF).fold(0, |b, i| if order[i].i > order[b].i { i } else { b });
        order.swap(0, top);
        let mut common = [Vec4::ZERO; 16];
        common[0] = Vec4::new(sky.x, sky.z, l.radius, sky.spin);
        common[1] = Vec4::new(h, h + 8.5, 3.0 + (RCYL - 12.0) * sky.cover.powf(1.6), sky.erode);
        common[2] = Vec4::new(sky.rain, an.cos() * drift, an.sin() * drift, fall);
        for (i, f) in order.iter().enumerate() {
            common[3 + i] = f.pos.extend(f.i);
        }
        common[7] = rgb(l.flash_col);
        common[8] = Vec4::new(lum * 0.92, lum * 0.97, lum * 1.05, 0.0);
        common[9] = base_sun.extend(0.0);
        common[10] = rgb(l.cloud);
        common[15] = Vec4::new(LIT_SCALE, 0.0, 0.0, 0.0);
        let max_flash = sky.brightest().i;
        let cam = fx.camera;
        let cam_fade = 1.0 - 0.88 * smooth(h + 6.0, h + 18.0, cam.y);
        let set = |shape: &mut z3d_engine::vfx::FxShape| shape.params[..11].copy_from_slice(&common[..11]);
        {
            let s = fx.shapes.get_mut(self.storm);
            set(s);
            s.params[15] = common[15];
            s.transform = Transform::from_xyz(sky.x, 0.0, sky.z);
            s.params[11] = Vec4::new(1.6, 3.0, 1.7, 1.2);
            s.params[12] = Vec4::new(0.5, 0.11, s.params[12].z, RCYL);
            s.params[13] = Vec4::new(0.042 * l.sheets, 0.001, 0.035 * sky.rain.max(0.85 * smooth(0.5, 1.0, sky.cover) * (1.0 - sky.erode)) * (0.25 + 0.75 * l.rain + 0.3 * l.sheets).min(1.3), 0.012) * cam_fade;
            s.params[14] = Vec4::new(8.0, 4.0, 26.0, cam_fade);
        }
        {
            let s = fx.shapes.get_mut(self.dome);
            set(s);
            s.params[15] = common[15];
            s.transform = Transform::from_translation(cam);
            s.params[11] = Vec4::new(max_flash * 0.012, smooth(0.15, 0.85, sky.cover) * (1.0 - smooth(0.15, 0.8, sky.erode)), 0.0, 0.0);
        }
        {
            let tex = fx.ground.texture().cloned();
            let rect = fx.ground.rect();
            let n = fx.ground.resolution() as f32;
            let s = fx.shapes.get_mut(self.film);
            set(s);
            s.params[15] = common[15];
            // The film covers the deck's reach, centred on the cell.
            let reach = (l.radius + 12.0).max(14.0);
            s.transform = Transform::from_xyz(sky.x, 0.006, sky.z).with_scale(Vec3::new(reach, 1.0, reach));
            s.params[11] = Vec4::new(smooth(0.35, 1.0, sky.cover) * (1.0 - sky.erode * sky.erode), 0.55 * l.rain, 1.0, 0.0);
            s.params[12] = rect;
            s.params[13] = Vec4::new(n, sky.x, sky.z, reach);
            if s.texture != tex {
                s.texture = tex;
            }
            if s.texture.is_none() {
                s.params[11].x = 0.0;
            }
        }
        {
            let count = if sky.rain > 0.01 { (RAIN_BASE * l.rain).round().min(RAIN_MAX as f32) } else { 0.0 };
            let s = fx.shapes.get_mut(self.rain);
            set(s);
            s.params[15] = common[15];
            s.params[11] = Vec4::new(0.042, 0.005, 1.8, 0.65);
            s.params[12] = Vec4::new(0.45 * l.spin, 0.02 + 0.14 * sky.burst * l.gust, (0.55 - 0.4 * l.sheets).max(0.06), 0.0);
            s.params[13] = Vec4::new(count, 0.0, 0.0, 0.0);
            s.visible = count > 0.0;
        }
    }
}

/// Where the next bolt lands: mostly the nearest target, else somewhere under the cell.
fn pick_target(fx: &mut Fx, c: &CastCtx, d: &mut Cast, l: &Look) -> Vec3 {
    let g = d.g;
    if d.count == 0 {
        return Vec3::new(c.to.x, c.to.y.max(0.02), c.to.z);
    }
    let roll = fx.rand();
    if roll < 0.38 {
        let n = fx.targets.len();
        let start = d.last_target.map_or(0, |i| i + 1);
        for k in 0..n {
            let i = (start + k) % n;
            let t = fx.targets[i];
            if Some(i) != d.last_target && Vec2::new(t.pos.x - g.x, t.pos.z - g.z).length() < l.radius + 3.0 {
                d.last_target = Some(i);
                return Vec3::new(t.pos.x, (t.pos.y + 1.2).min(t.top), t.pos.z);
            }
        }
    }
    let a = fx.rand() * TAU;
    let r = l.radius * (0.25 + 0.85 * fx.rand().sqrt());
    Vec3::new(g.x + a.cos() * r, 0.02, g.z + a.sin() * r)
}

fn start_strike(fx: &mut Fx, c: &CastCtx, d: &mut Cast, l: &Look, sky: &mut Sky) {
    let Some(si) = d.strikes.iter().position(|s| !s.live) else { return };
    let g = pick_target(fx, c, d, l);
    let a = Vec3::new(g.x + (fx.rand() - 0.5) * 5.0, l.height + 2.5, g.z + (fx.rand() - 0.5) * 5.0);
    let Some(b) = bolt(fx, l, a, g, l.branches, (l.branches as f32 * 1.5).round() as u32, l.jag, 0.042, 10.0, 0.0, false) else { return };
    let leader = 0.06 + 0.05 * fx.rand();
    let left = 1 + (fx.rand() * 3.0) as u32;
    let power = (0.75 + 0.5 * fx.rand()) * l.intensity;
    let shadow_taken = d.strikes.iter().any(|o| o.live && o.light.is_some());
    let light = fx.lights.acquire();
    if let Some(li) = light.and_then(|i| fx.lights.get_mut(i)) {
        li.pos = g.lerp(a, 0.3);
        li.range = 38.0;
        li.intensity = 0.0;
        li.color = lerp(l.core, l.glow, 0.25);
        li.shadows = !shadow_taken;
    }
    d.strikes[si] = Strike { live: true, hit: false, t: 0.0, leader, left, next_r: 0.0, bolt: Some(b), light, crawl: [None; MAX_CRAWL], nc: 0, a, g, dist: g.distance(fx.camera), power };
    d.count += 1;
    // The charge in the deck lights up just before it comes down.
    sky.flash_add(Vec3::new(a.x, l.height + 1.0, a.z), 7.0 * power, 0.1, fx.reduced);
}

fn return_stroke(fx: &mut Fx, c: &CastCtx, d: &mut Cast, l: &Look, sky: &mut Sky, si: usize, k: &mut Kit) {
    let s = d.strikes[si];
    let (g, x, z) = (s.g, s.g.x, s.g.z);
    let first = d.count == 1;
    let pw = s.power;
    d.strikes[si].hit = true;
    // At most three screen flashes a second, however many strokes land.
    if d.age - d.last_flash > 0.36 {
        let amount = if first { 0.5 } else { 0.32 } * pw.min(1.4);
        fx.flash.add(if fx.reduced { amount.min(0.15) } else { amount });
        d.last_flash = d.age;
    }
    sky.flash_add(Vec3::new(s.a.x, l.height + 0.4, s.a.z), 24.0 * pw, 0.11, fx.reduced);
    sky.flash_add(Vec3::new(x, 3.2, z), 12.0 * pw, 0.09, fx.reduced);
    let y = g.y.max(0.05);
    k.spark.pos = Vec3::new(x, y, z);
    k.spark.vel = Vec3::Y;
    fx.pool.burst(&k.spark, if first { 700.0 } else { 300.0 });
    if g.y < 2.0 {
        k.smoke.pos = Vec3::new(x, 0.2, z);
        fx.pool.burst(&k.smoke, 70.0);
        let wet = sky.wet * l.wetness;
        if wet > 0.05 {
            k.spray.pos = Vec3::new(x, 0.25, z);
            k.spray.vel = Vec3::new(0.0, 3.2, 0.0);
            k.spray.size_scale = 1.1;
            fx.pool.burst(&k.spray, 36.0 * (wet + 0.3).min(1.0));
            k.steam.pos = Vec3::new(x, 0.15, z);
            k.steam.vel = Vec3::new(0.0, 0.6, 0.0);
            k.steam.size_scale = 1.2;
            fx.pool.burst(&k.steam, 14.0);
            k.drop.pos = Vec3::new(x, 0.1, z);
            k.drop.vel = Vec3::new(0.0, 3.4, 0.0);
            fx.pool.burst(&k.drop, 240.0 * (wet + 0.3).min(1.0));
        }
        splat(fx, x, z, 2.4, Pattern::Lichtenberg, c.seed + d.count * 7, 0.0, 0.75, 0.8, 0.8);
        fx.impacts.add(ImpactKind::Electric, Vec3::new(x, 0.3, z), 2.8, 1.0, 1.4, Some(l.core));
        fx.impacts.add(ImpactKind::Scorch, Vec3::new(x, 0.1, z), 1.6, 0.6, 8.0, None);
        shock(fx, x, z, 0.2, 4.2, 0.36, 0.5, 0.045);
        // Crawl arcs run across the wet stone.
        let n_crawl = MAX_CRAWL.min(1 + (sky.wet * 3.0) as usize);
        let len0 = 1.6 + 3.2 * sky.wet.min(1.0);
        for _ in 0..n_crawl {
            let an = fx.rand() * TAU;
            let len = len0 * (0.5 + 0.7 * fx.rand());
            if let Some(h) = bolt(fx, l, Vec3::new(x, 0.05, z), Vec3::new(x + an.cos() * len, 0.02, z + an.sin() * len), 2, 2, 0.18, 0.012, 7.0, 1.0, true) {
                let st = &mut d.strikes[si];
                st.crawl[st.nc] = Some(h);
                st.nc += 1;
            }
        }
    } else {
        fx.impacts.add(ImpactKind::Electric, g, 2.2, 1.0, 1.2, Some(l.core));
    }
    // Everything standing in the wet is on the circuit.
    let reach = 2.6 + 3.4 * sky.wet.min(1.0);
    let hits: Vec<(Entity, f32)> = fx.targets.iter().filter_map(|t| {
        let dist = Vec2::new(t.pos.x - x, t.pos.z - z).length();
        (dist < reach).then_some((t.entity, dist))
    }).collect();
    for (e, dist) in hits {
        fx.mark(e, |st| {
            st.shock = 1.0;
            st.burn = st.burn.max(0.35 * (1.0 - dist / reach));
        });
    }
    // Light first, thunder a sound-speed later.
    fx.shake += 0.08 + 0.08 * pw;
    let delay = (s.dist / SOUND_SPEED).min(0.2);
    if let Some(slot) = d.thunder.iter_mut().find(|t| t.0 <= 0.0) {
        *slot = (delay.max(1e-3), 0.12 + 0.1 * pw);
    }
    if first && !fx.reduced {
        fx.punch.add(1.6, 0.06);
        fx.hitstop.start(0.04);
    }
}

#[allow(clippy::too_many_arguments)]
fn update_strike(fx: &mut Fx, c: &CastCtx, d: &mut Cast, l: &Look, sky: &mut Sky, si: usize, k: &mut Kit, dt: f32) {
    d.strikes[si].t += dt;
    let s = d.strikes[si];
    let Some(m) = s.bolt else { return };
    let intensity;
    if s.t < s.leader {
        // The stepped leader feels its way down.
        set_bolt(fx, Some(m), |b| {
            b.reveal = s.t / s.leader;
            b.intensity = 5.0 * s.power;
        });
        intensity = 5.0 * s.power;
    } else if !s.hit {
        set_bolt(fx, Some(m), |b| b.reveal = 1.0);
        return_stroke(fx, c, d, l, sky, si, k);
        set_bolt(fx, Some(m), |b| b.intensity = 80.0 * s.power);
        d.strikes[si].next_r = 0.035 + 0.04 * fx.rand();
        intensity = 80.0 * s.power;
    } else {
        d.strikes[si].next_r -= dt;
        let st = d.strikes[si];
        if st.left > 0 && st.next_r <= 0.0 {
            // Restrike: the same channel, new branches, dimmer each time.
            d.strikes[si].left -= 1;
            d.strikes[si].next_r = 0.05 + 0.07 * fx.rand();
            let seed = fx.seed_int();
            let i = (34.0 + 26.0 * fx.rand()) * st.power;
            set_bolt(fx, Some(m), |b| {
                b.branch_seed = seed;
                b.intensity = i;
            });
            sky.flash_add(Vec3::new(st.a.x, l.height + 0.6, st.a.z), 16.0 * st.power, 0.08, fx.reduced);
            k.spark.pos = Vec3::new(st.g.x, st.g.y.max(0.05), st.g.z);
            fx.pool.burst(&k.spark, 70.0);
            intensity = i;
        } else {
            // Continuing current: the channel holds a dying glow, then goes out.
            let decay = (-dt * if st.left > 0 { 26.0 } else { 13.0 }).exp();
            let mut now = 0.0;
            set_bolt(fx, Some(m), |b| {
                b.intensity *= decay;
                now = b.intensity;
            });
            if st.left == 0 && now < 0.5 {
                end_strike(fx, &mut d.strikes[si]);
                return;
            }
            intensity = now;
        }
    }
    let st = d.strikes[si];
    if let Some(li) = st.light.and_then(|i| fx.lights.get_mut(i)) {
        li.intensity = intensity * 2.4;
    }
    let fade = (intensity / 40.0).min(1.0);
    for i in 0..st.nc {
        let on = fx.rand() < 0.55;
        let reseed = fx.rand() < 0.2;
        let seed = fx.seed_int();
        set_bolt(fx, st.crawl[i], |b| {
            b.intensity = if on { 30.0 * st.power * fade } else { 0.0 };
            if reseed {
                b.branch_seed = seed;
            }
        });
    }
}

/// Spider lightning: a slow discharge crawling along the base of the deck.
fn start_spider(fx: &mut Fx, d: &mut Cast, l: &Look, sky: &mut Sky) {
    let a0 = fx.rand() * TAU;
    let r0 = 3.0 + 8.0 * fx.rand();
    let a1 = a0 + 1.0 + 1.8 * fx.rand();
    let r1 = 6.0 + 12.0 * fx.rand();
    let y = l.height - 0.4;
    let a = Vec3::new(d.g.x + a0.cos() * r0, y, d.g.z + a0.sin() * r0);
    let b = Vec3::new(d.g.x + a1.cos() * r1, y + 0.8 * fx.rand(), d.g.z + a1.sin() * r1);
    d.spider = bolt(fx, l, a, b, 8, 10, 0.1, 0.018, 8.0, 0.0, false);
    d.spider_t = 0.0;
    d.spider_len = 0.28 + 0.3 * fx.rand();
    sky.flash_add(Vec3::new(b.x, y + 1.0, b.z), 15.0 * l.intensity, 0.2, fx.reduced);
}

fn update_spider(fx: &mut Fx, d: &mut Cast, l: &Look, dt: f32) {
    let Some(h) = d.spider else { return };
    d.spider_t += dt;
    let k = d.spider_t / d.spider_len;
    if k >= 1.5 {
        fx.bolts.release(h);
        d.spider = None;
        return;
    }
    let r = fx.rand();
    let mut end = Vec3::ZERO;
    set_bolt(fx, Some(h), |b| {
        b.reveal = (k * 1.15).min(1.0);
        b.intensity = 26.0 * l.intensity * if k < 1.0 { 0.6 + 0.4 * r } else { (1.5 - k).powi(2) * 4.0 };
        end = b.b;
    });
    if k < 1.0
        && let Some(li) = d.glow.and_then(|i| fx.lights.get_mut(i))
    {
        li.pos = end;
    }
}

/// In-cloud flashes: pulse groups somewhere in the deck; most never reach the ground.
fn cloud_flicker(fx: &mut Fx, d: &mut Cast, l: &Look, sky: &mut Sky, dt: f32, rate: f32, scale: f32) {
    d.ic_t -= dt;
    if d.ic_t > 0.0 {
        return;
    }
    if d.ic_left > 0 {
        d.ic_left -= 1;
        let i = (9.0 + 16.0 * fx.rand()) * l.intensity * scale;
        let tau = 0.05 + 0.08 * fx.rand();
        sky.flash_add(Vec3::new(d.icx, l.height + 1.4, d.icz), i, tau, fx.reduced);
        d.ic_t = 0.03 + 0.09 * fx.rand();
    } else {
        let a = fx.rand() * TAU;
        let r = (l.radius * 1.7) * fx.rand().sqrt();
        d.icx = d.g.x + a.cos() * r;
        d.icz = d.g.z + a.sin() * r;
        d.ic_left = 2 + (fx.rand() * 3.0) as u32;
        d.ic_t = (0.35 + 1.0 * fx.rand()) / rate.max(0.05);
    }
}

fn world_rain(fx: &mut Fx, c: &CastCtx, d: &mut Cast, l: &Look, dt: f32, t_all: f32, rain: f32) {
    let g = d.g;
    // Soaking: patches first, then everything.
    d.wet_t -= dt;
    if d.wet_t <= 0.0 && l.wetness > 0.0 && rain > 0.1 {
        d.wet_t = 0.22;
        let a = fx.rand() * TAU;
        let r = 16.0 * fx.rand().sqrt();
        let radius = 4.0 + 3.0 * fx.rand();
        splat(fx, g.x + a.cos() * r, g.z + a.sin() * r, radius, Pattern::Noise, c.seed + (t_all * 40.0) as u32, 0.3 * l.wetness * rain, 0.0, 0.0, 0.0);
        splat(fx, g.x, g.z, 22.0, Pattern::Radial, c.seed + 1, 0.075 * l.wetness * rain, 0.0, 0.0, 0.0);
    }
    // Soaked.
    let wet = (t_all * 0.33 * l.rain * l.wetness).min(1.0) * rain;
    let targets: Vec<Entity> = fx.targets.iter().map(|t| t.entity).collect();
    for e in targets {
        fx.mark(e, |st| st.wet = st.wet.max(wet));
    }
}

fn update_gust(fx: &mut Fx, d: &mut Cast, l: &Look, k: &mut Kit, dt: f32) {
    if !d.gust_on {
        return;
    }
    let g = d.g;
    let v = 17.0 * (1.0 - d.gust_r / 28.0).max(0.25).powf(0.7);
    let die = 1.0 - smooth(14.0, 22.0, d.gust_r);
    d.gust_r += v * dt;
    if let Some(f) = d.shock {
        fx.pool.set_force(f, Force::Shell { pos: Vec3::new(g.x, 0.5, g.z), radius: d.gust_r, width: 1.8, strength: 26.0 * l.gust });
    }
    // The roller along the front.
    k.scud.pos = Vec3::new(g.x, 0.25, g.z);
    k.scud.radius = d.gust_r;
    k.scud.radial = v * 0.6;
    k.scud.vel = Vec3::new(0.0, 0.5, 0.0);
    k.scud.size_scale = 1.0;
    fx.pool.rate(&mut k.scud, 190.0 * l.gust * die, dt);
    k.gust.pos = Vec3::new(g.x, 0.5, g.z);
    k.gust.radius = d.gust_r;
    k.gust.radial = v;
    k.gust.vel = Vec3::new(0.0, 0.2, 0.0);
    fx.pool.rate(&mut k.gust, 320.0 * l.gust * die, dt);
    if d.gust_r > 22.0 {
        d.gust_on = false;
        if let Some(f) = d.shock.take() {
            fx.pool.remove_force(f);
        }
    }
}

impl Spell for Thunderstorm {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        let mut sky = self.sky.lock().unwrap();
        match phase {
            CastPhase::Charge => {
                release_all(fx, d);
                if !d.counted {
                    sky.casts += 1;
                    d.counted = true;
                }
                d.kit = Some(self.kit.clone());
                c.durations.linger = l.duration + FADE;
                d.g = Vec3::new(c.to.x, 0.0, c.to.z);
                d.age = 0.0;
                d.next = 0.0;
                d.count = 0;
                d.last_target = c.target;
                d.reseed = 0.0;
                d.ic_t = 0.3;
                d.ic_left = 0;
                d.gust_r = 0.0;
                d.gust_on = false;
                d.gust_hit = 0;
                d.wet_t = 0.0;
                d.last_flash = -1.0;
                d.seed_f = (c.seed % 997) as f32 / 997.0;
                fx.shapes.get_mut(self.storm).params[12].z = 0.13 + d.seed_f * 0.5;
                for slot in d.arcs.iter_mut() {
                    *slot = bolt(fx, &l, c.from, c.from, 0, 0, 0.25, 0.012, 8.0, 1.0, false);
                }
                d.glow = fx.lights.acquire();
                if let Some(li) = d.glow.and_then(|i| fx.lights.get_mut(i)) {
                    li.range = 34.0;
                    li.intensity = 0.0;
                    li.color = l.flash_col;
                    li.pos = Vec3::new(d.g.x, l.height - 1.0, d.g.z);
                }
                d.vortex = Some(fx.pool.add_force(Force::Vortex { pos: d.g, axis: Vec3::Y, radius: 0.4 * l.radius, circulation: 0.0, lift: 0.0, inflow: 0.0, height: 6.0 }));
                let an = l.angle.to_radians();
                d.wind = Some(fx.pool.add_force(Force::Wind { velocity: Vec3::new(an.cos(), 0.0, an.sin()) * 0.0, gust: 0.9, grip: 0.5 }));
            }
            CastPhase::Release => fx.shake += 0.12,
            CastPhase::Impact => {
                for h in d.arcs.iter_mut() {
                    if let Some(b) = h.take() {
                        fx.bolts.release(b);
                    }
                }
                d.age = 0.0;
                // The gust front and the first strike land together.
                let g = d.g;
                d.gust_on = l.gust > 0.0;
                d.gust_r = 1.0;
                if d.gust_on {
                    sky.burst = 1.0;
                    d.shock = Some(fx.pool.add_force(Force::Shell { pos: Vec3::new(g.x, 0.5, g.z), radius: 1.0, width: 1.8, strength: 0.0 }));
                    shock(fx, g.x, g.z, 0.5, 15.0 * l.gust.max(0.4), 1.0, 1.0, 0.05 * l.gust);
                    if let Some(k) = d.kit.as_mut() {
                        k.leaf.pos = Vec3::new(g.x, 0.25, g.z);
                        k.leaf.radius = 2.0;
                        k.leaf.vel = Vec3::new(0.0, 2.0, 0.0);
                        fx.pool.burst(&k.leaf, 26.0 * l.gust);
                    }
                    fx.shake += 0.22 * l.gust;
                }
                start_strike(fx, c, d, &l, &mut sky);
                d.next = 0.5 + 0.35 * fx.rand();
            }
            CastPhase::Done => {
                release_all(fx, d);
                if d.counted {
                    d.counted = false;
                    sky.casts = sky.casts.saturating_sub(1);
                }
                if sky.casts == 0 {
                    // The last storm's gone: the sky clears for the next one.
                    for id in [self.storm, self.rain, self.film, self.dome] {
                        fx.shapes.get_mut(id).visible = false;
                    }
                    let wet = sky.wet;
                    *sky = Sky { wet, ..Sky::default() };
                }
            }
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let l = Look::read(s);
        let Some(mut k) = d.kit.take() else { return };
        let mut guard = self.sky.lock().unwrap();
        let sky = &mut *guard;
        // The sky moves on once a frame, whichever cast gets here first.
        if sky.last != fx.time {
            sky.last = fx.time;
            self.tick(fx, &l, sky, dt);
        }
        d.age += dt;
        // Thunder arriving.
        for t in d.thunder.iter_mut() {
            if t.0 > 0.0 {
                t.0 -= dt;
                if t.0 <= 0.0 {
                    fx.shake += t.1;
                }
            }
        }
        let (cover, rain_k, erode);
        if c.phase == CastPhase::Charge {
            let kk = (c.t / c.durations.charge).min(1.0);
            let f = c.from;
            cover = smooth(0.0, 1.0, kk);
            erode = 0.0;
            rain_k = 0.1 * smooth(0.7, 1.0, kk);
            // The focus drinks in wind and charge.
            k.gather.pos = f;
            fx.pool.rate(&mut k.gather, 420.0 * (0.3 + 0.7 * kk), dt);
            k.mote.pos = f;
            k.mote.vel = Vec3::ZERO;
            fx.pool.rate(&mut k.mote, 1500.0 * kk, dt);
            d.reseed -= dt;
            let reseed = d.reseed <= 0.0;
            for h in d.arcs {
                let Some(h) = h else { continue };
                let da = Vec3::new(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize_or(Vec3::Y);
                let db = Vec3::new(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize_or(Vec3::X);
                let rb = 0.28 + 0.5 * kk * fx.rand();
                let seed = fx.seed_int();
                let on = if fx.rand() < 0.75 { 1.0 } else { 0.0 };
                set_bolt(fx, Some(h), |b| {
                    if reseed {
                        b.a = f + da * 0.28;
                        b.b = f + db * rb;
                        b.seed = seed;
                    }
                    b.intensity = 24.0 * l.intensity * (0.4 + 0.6 * kk) * on;
                });
            }
            if reseed {
                d.reseed = 0.05;
            }
            // The air starts to circle under the gathering deck, and it starts to flicker.
            if let Some(v) = d.vortex {
                fx.pool.set_force(v, Force::Vortex { pos: d.g, axis: Vec3::Y, radius: 0.4 * l.radius, circulation: 16.0 * l.radius * l.spin * kk, lift: 0.5 * kk, inflow: 1.2 * kk, height: 6.0 });
            }
            if kk > 0.35 {
                cloud_flicker(fx, d, &l, sky, dt, 1.6, 0.45 + 0.55 * kk);
            }
            let mf = sky.brightest().i;
            if let Some(li) = d.glow.and_then(|i| fx.lights.get_mut(i)) {
                li.intensity = mf * 3.2;
            }
        } else {
            let total = c.durations.impact + c.durations.linger;
            let t_all = if c.phase == CastPhase::Linger { c.durations.impact + c.t } else { c.t };
            let out = smooth(total - FADE, total - 0.1, t_all);
            cover = 1.0;
            erode = out;
            rain_k = smooth(0.0, 0.9, t_all) * (1.0 - smooth(total - FADE, total - FADE + 1.8, t_all));
            // A turning wind, gusting, gone when the rain goes.
            if let Some(v) = d.vortex {
                fx.pool.set_force(v, Force::Vortex { pos: d.g, axis: Vec3::Y, radius: 0.4 * l.radius, circulation: 30.0 * l.radius * l.spin * (1.0 - out), lift: 0.6 * (1.0 - out), inflow: 2.0 * (1.0 - out), height: 6.0 });
            }
            if let Some(w) = d.wind {
                let an = l.angle.to_radians();
                fx.pool.set_force(w, Force::Wind { velocity: Vec3::new(an.cos(), 0.0, an.sin()) * 8.0 * l.wind * (1.0 - out), gust: 0.9, grip: 0.5 * (1.0 - out) });
            }
            update_gust(fx, d, &l, &mut k, dt);
            // Staggered strikes: the storm builds to its middle and wears out.
            if t_all < total - FADE - 0.3 && l.strikes > 0.0 {
                d.next -= dt;
                if d.next <= 0.0 {
                    let build = 0.65 + 0.6 * ((t_all / (total - FADE).max(1.0)).min(1.0) * std::f32::consts::PI).sin();
                    start_strike(fx, c, d, &l, sky);
                    if fx.rand() < 0.22 {
                        start_strike(fx, c, d, &l, sky);
                    }
                    d.next = ((0.5 + fx.rand()) / (l.strikes * build)).max(0.38);
                }
                if d.spider.is_none() && fx.rand() < dt * 0.7 * l.strikes {
                    start_spider(fx, d, &l, sky);
                }
            }
            update_spider(fx, d, &l, dt);
            for si in 0..MAX_STRIKES {
                if d.strikes[si].live {
                    update_strike(fx, c, d, &l, sky, si, &mut k, dt);
                }
            }
            cloud_flicker(fx, d, &l, sky, dt, 1.6 * l.strikes * (1.0 - 0.7 * out), 1.0 - 0.6 * out);
            world_rain(fx, c, d, &l, dt, t_all, rain_k * l.rain);
            let top = sky.brightest();
            let spider = d.spider.is_some();
            if let Some(li) = d.glow.and_then(|i| fx.lights.get_mut(i)) {
                li.intensity = top.i * 2.6;
                if !spider {
                    li.pos = Vec3::new(top.pos.x, top.pos.y.min(l.height - 1.0), top.pos.z);
                }
            }
        }
        // What this cast asks of the sky.
        sky.w_cover = sky.w_cover.max(cover);
        sky.w_rain = sky.w_rain.max(rain_k * l.rain.min(1.2));
        sky.w_erode = sky.w_erode.min(erode);
        sky.w_dim = sky.w_dim.max(cover * (1.0 - erode) * l.darkness.min(1.2));
        sky.wx = d.g.x;
        sky.wz = d.g.z;
        sky.live += 1;
        d.kit = Some(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flashes_fill_the_dimmest_slot_and_the_brightest_leads() {
        let mut sky = Sky::default();
        sky.flash_add(Vec3::X, 5.0, 0.1, false);
        sky.flash_add(Vec3::Y, 9.0, 0.1, false);
        sky.flash_add(Vec3::Z, 2.0, 0.1, false);
        sky.flash_add(Vec3::ONE, 7.0, 0.1, false);
        sky.flash_add(Vec3::NEG_X, 8.0, 0.1, false);
        // The fifth took the dimmest (2.0) slot.
        let mut is: Vec<f32> = sky.flashes.iter().map(|f| f.i).collect();
        is.sort_by(f32::total_cmp);
        assert_eq!(is, vec![5.0, 7.0, 8.0, 9.0]);
        assert_eq!(sky.brightest().pos, Vec3::Y);
        // Less motion: flashes come in dimmer.
        sky.flash_add(Vec3::X, 10.0, 0.1, true);
        assert!(sky.flashes.iter().any(|f| (f.i - 4.5).abs() < 1e-5));
    }

    #[test]
    fn the_rain_mesh_has_one_quad_per_drop_with_its_number() {
        let m = rain_mesh();
        assert_eq!(m.count_vertices(), RAIN_MAX * 4);
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(ids)) = m.attribute(ATTRIBUTE_FX[1]) else { panic!("no drop numbers") };
        assert_eq!(ids[4 * 7][0], 7.0);
    }
}
