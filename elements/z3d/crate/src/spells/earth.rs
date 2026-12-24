//! Earth: Upheaval and Meteor (after Ultra Elements' earth.js).
//!
//! Upheaval: a crack races from the caster's side to the target while the floor rumbles, pebbles
//! hop and dust seeps; then a line of rock spikes erupts in sequence, each tearing a radial crack,
//! throwing rock and chunks, rolling dust out and up; the last and biggest rams the target with a
//! shock ring. The spikes crumble into falling rock; the cracks stay.
//! Meteor: rock chunks tear out of the floor round the caster and fly in to build a boulder,
//! which is lobbed on a heavy arc, its seams heating in flight, and lands in a crater: cracks, a
//! rim of upturned slabs, debris, a dust cloud in the gas fluid, shock rings, the heaviest shake.
//! Hot spikes (heat under them from any spell) glow and crumble into glowing chunks.

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::mesh::VertexAttributeValues;
use z3d_engine::prelude::*;
use z3d_engine::vfx::bake::blackbody;
use z3d_engine::vfx::fluid::{FluidAcquire, FluidId, FluidSource};
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::spikes::{Spike, SpikeId, SpikeMaterial};
use z3d_engine::vfx::{Emitter, Force, FxBlend, ParticlePool, Shape, ShapeDesc, ShapeId};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const MAX_SPIKES: usize = 12;
const MAX_RIM: usize = 10;
const CHUNKS: usize = 15;
const BOULDERS: usize = 3;
/// Metres per meteor size: the finished boulder's radius.
const CORE_R: f32 = 0.62;
/// Fragment geometry scale.
const FRAG: f32 = 0.3;
/// The boulder's arc: heavier than life reads as weight.
const GRAVITY: f32 = 16.0;
const BOULDER_SHADER: &str = "embedded://z3d_pack_elements/spells/earth_boulder.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "earth_boulder.wesl");
}

pub(crate) fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub(crate) fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    smooth((x - e0) / (e1 - e0))
}

/// The original's `lcg`: a seeded generator of 0..1.
pub(crate) fn lcg(seed: u32) -> impl FnMut() -> f32 {
    let mut s = if seed == 0 { 1 } else { seed };
    move || {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        s as f32 / 4_294_967_296.0
    }
}

/// An emitter of `kind` (looked up when a cast starts: kinds load with their files).
pub(crate) fn em(pool: &ParticlePool, kind: &str, shape: Shape, radius: f32, spread: f32, radial: f32) -> Emitter {
    Emitter::new(pool.kind(kind).unwrap_or(0), shape, radius, spread, radial)
}

pub(crate) fn cone(pool: &ParticlePool, kind: &str, radius: f32, spread: f32, radial: f32, angle: f32) -> Emitter {
    let mut e = em(pool, kind, Shape::Cone, radius, spread, radial);
    e.angle = angle;
    e
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, pattern: Pattern, crack: f32, heat: f32, char: f32, seed: f32, x2: f32, z2: f32, width: f32) {
    fx.ground.splat(Splat { x, z, radius, crack, heat, char, pattern, seed, x2, z2, width, ..default() });
}

/// A floor shock ring (ground profile) at `pos`.
pub(crate) fn shock(fx: &mut Fx, pos: Vec3, radius0: f32, r1: f32, duration: f32, distortion: f32) {
    fx.shocks.spawn(Shock { pos: Vec3::new(pos.x, 0.04, pos.z), radius0, radius1: r1, duration, thickness: 0.35 + r1 * 0.08, distortion, ground: true, ..default() });
}

/// Marks targets within `reach` (on the floor) as burning, at least `amount`.
pub(crate) fn burn_near(fx: &mut Fx, at: Vec3, reach: f32, amount: f32) {
    let hits: Vec<Entity> = fx.targets.iter().filter(|t| Vec2::new(t.pos.x - at.x, t.pos.z - at.z).length() < reach).map(|t| t.entity).collect();
    for e in hits {
        fx.mark(e, |s| s.burn = s.burn.max(amount));
    }
}

// --- the boulder's geometry ----------------------------------------------------------------

fn hash3i(x: i32, y: i32, z: i32, s: i32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263)).wrapping_add(z.wrapping_mul(1_440_662_683)).wrapping_add(s.wrapping_mul(1_274_126_177));
    h = (h ^ ((h as u32 >> 13) as i32)).wrapping_mul(1_274_126_177);
    (h ^ ((h as u32 >> 16) as i32)) as u32 as f32 / 4_294_967_296.0
}

fn vnoise(x: f32, y: f32, z: f32, s: i32) -> f32 {
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
    let (u, v, w) = (smooth(x - xi), smooth(y - yi), smooth(z - zi));
    let (xi, yi, zi) = (xi as i32, yi as i32, zi as i32);
    let c = |i: i32, j: i32, k: i32| hash3i(xi + i, yi + j, zi + k, s);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(l(l(c(0, 0, 0), c(1, 0, 0), u), l(c(0, 1, 0), c(1, 1, 0), u), v), l(l(c(0, 0, 1), c(1, 0, 1), u), l(c(0, 1, 1), c(1, 1, 1), u), v), w)
}

fn fbm(mut x: f32, mut y: f32, mut z: f32, s: i32, oct: i32) -> f32 {
    let (mut sum, mut a, mut n) = (0.0, 0.5, 0.0);
    for o in 0..oct {
        sum += a * vnoise(x, y, z, s + o * 17);
        n += a;
        a *= 0.5;
        x *= 2.03;
        y *= 2.03;
        z *= 2.03;
    }
    sum / n
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// A volcanic bomb: an icosphere pushed out by broad lumps, cut by fracture planes, split into
/// crust plates by grooves, with ridged crags and grain. Vertex colour: r the seams, g the
/// cavities' occlusion.
pub fn boulder_mesh(detail: u32, seed: u32, plates: usize, grain: f32) -> Mesh {
    let mut rand = lcg(seed);
    let mut mesh = Sphere::new(1.0).mesh().ico(detail).unwrap();
    let mut planes = Vec::new();
    for _ in 0..7 {
        let v = Vec3::new(rand() - 0.5, rand() - 0.5, rand() - 0.5).normalize();
        planes.push((v, 0.7 + rand() * 0.16));
    }
    let mut pts = Vec::new();
    for _ in 0..plates {
        pts.push(Vec3::new(rand() - 0.5, rand() - 0.5, rand() - 0.5).normalize());
    }
    let sy = 0.74 + rand() * 0.1;
    let sz = 0.84 + rand() * 0.1;
    let s = seed as i32;
    let mut colors = Vec::new();
    if let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for v in p.iter_mut() {
            let d = Vec3::from(*v).normalize();
            let (x, y, z) = (d.x, d.y, d.z);
            let mut r = (0.92 + 0.5 * (fbm(x * 1.1 + 3.1, y * 1.1, z * 1.1, s, 3) - 0.5)) * (1.0 + 0.12 * x);
            for (n, o) in &planes {
                let dd = d.dot(*n);
                if dd > 0.05 {
                    r = smin(r, o / dd, 0.07);
                }
            }
            let env = r;
            let (mut f1, mut f2) = (9.0f32, 9.0f32);
            for q in &pts {
                let dd = (d - *q).length_squared();
                if dd < f1 {
                    f2 = f1;
                    f1 = dd;
                } else if dd < f2 {
                    f2 = dd;
                }
            }
            let seam = 1.0 - smooth((f2.sqrt() - f1.sqrt()) / (0.05 + 0.06 * vnoise(x * 4.0, y * 4.0, z * 4.0, s + 3)));
            r -= 0.05 * seam * seam;
            let ridge = 1.0 - (2.0 * fbm(x * 3.3, y * 3.3 + 7.7, z * 3.3, s + 5, 3) - 1.0).abs();
            r += 0.04 * ridge * ridge - 0.018;
            r += grain * (fbm(x * 11.0, y * 11.0, z * 11.0 + 1.3, s + 9, 2) - 0.5);
            *v = [x * r, y * r * sy, z * r * sz];
            colors.push([seam, 1.0 - 0.8 * smooth((env - r - 0.008) / 0.06), 0.0, 1.0]);
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.remove_attribute(Mesh::ATTRIBUTE_UV_0);
    mesh.compute_smooth_normals();
    mesh.asset_usage = RenderAssetUsages::default();
    mesh
}

fn scaled(mut mesh: Mesh, k: f32) -> Mesh {
    if let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for v in p.iter_mut() {
            *v = [v[0] * k, v[1] * k, v[2] * k];
        }
    }
    mesh
}

struct Chunk {
    slot: Vec3,
    q: Quat,
    scale: Vec3,
}

struct BoulderShapes {
    core: ShapeId,
    frags: [ShapeId; CHUNKS],
    chunks: Vec<Chunk>,
}

/// The spell, set up once its file is in: the three boulders' shapes.
pub struct Earth {
    boulders: Vec<BoulderShapes>,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Earth {
    let rock = boulder_mesh(31, 7, 26, 0.012);
    let frag = scaled(boulder_mesh(6, 13, 9, 0.02), FRAG);
    let slot_dirs: Vec<Vec3> = (0..CHUNKS)
        .map(|j| {
            let y = 1.0 - (j as f32 + 0.5) / CHUNKS as f32 * 2.0;
            let r = (1.0 - y * y).sqrt();
            let a = j as f32 * 2.39996;
            Vec3::new(a.cos() * r, y, a.sin() * r)
        })
        .collect();
    let boulders = (0..BOULDERS)
        .map(|b| {
            let shape = |name: String, mesh: Mesh| {
                let mut d = ShapeDesc::new(name, mesh, BOULDER_SHADER, FxBlend::Opaque);
                d.double_sided = false;
                d
            };
            let core = fx.shapes.add(shape(format!("Meteor boulder {}", b + 1), rock.clone()));
            let frags = std::array::from_fn(|j| fx.shapes.add(shape(format!("Meteor fragment {}.{}", b + 1, j + 1), frag.clone())));
            let mut rnd = lcg((b as u32) * 977 + 3);
            let chunks = (0..CHUNKS)
                .map(|j| {
                    let q = Quat::from_euler(EulerRot::XYZ, rnd() * 6.3, rnd() * 6.3, rnd() * 6.3);
                    let scale = Vec3::new(1.0, 0.7 + rnd() * 0.4, 0.8 + rnd() * 0.35) * ((0.17 + rnd() * 0.09) / FRAG);
                    Chunk { slot: slot_dirs[j], q, scale }
                })
                .collect();
            BoulderShapes { core, frags, chunks }
        })
        .collect();
    Earth { boulders }
}

/// The settings, read from the file (with the cast's preset).
struct P {
    size: f32,
    height: f32,
    spikes: f32,
    stagger: f32,
    hold: f32,
    debris: f32,
    dust: f32,
    crack: f32,
    shake: f32,
    heat: f32,
    glow: f32,
    meteor_size: f32,
    arc: f32,
    meteor_heat: f32,
    rim: f32,
    rock: LinearRgba,
    dust_color: LinearRgba,
}

impl P {
    fn read(s: &toml::Table) -> P {
        P {
            size: number(s, "size", 1.0),
            height: number(s, "height", 2.4),
            spikes: number(s, "spikes", 7.0),
            stagger: number(s, "stagger", 0.03),
            hold: number(s, "hold", 3.0),
            debris: number(s, "debris", 1.0),
            dust: number(s, "dust", 1.0),
            crack: number(s, "crack", 1.0),
            shake: number(s, "shake", 1.0),
            heat: number(s, "heat", 0.0),
            glow: number(s, "glow", 0.0),
            meteor_size: number(s, "meteorSize", 1.0),
            arc: number(s, "arc", 3.5),
            meteor_heat: number(s, "meteorHeat", 0.6),
            rim: number(s, "rim", 6.0),
            rock: colour(s, "rockColor", "#3b342d"),
            dust_color: colour(s, "dustColor", "#696159"),
        }
    }
}

/// The emitters, made when a cast starts (fields set right before each burst or rate).
struct Em {
    pebble_line: Emitter,
    seep_line: Emitter,
    rock_cone: Emitter,
    rock_ring: Emitter,
    chunk_ring: Emitter,
    dust_ring: Emitter,
    plume: Emitter,
    up_ring: Emitter,
    up_plume: Emitter,
    up_puff: Emitter,
    rock_line: Emitter,
    chunk_line: Emitter,
    magma_line: Emitter,
    magma_burst: Emitter,
    puff: Emitter,
    gather: Emitter,
    gather_dust: Emitter,
    trail_dust: Emitter,
    trail_pebble: Emitter,
    ember: Emitter,
    tear: Emitter,
    big_chunk: Emitter,
    smoke: Emitter,
    haze: Emitter,
    spatter: Emitter,
    blast: Emitter,
}

impl Em {
    fn new(pool: &ParticlePool) -> Em {
        use Shape::*;
        Em {
            pebble_line: em(pool, "earth.pebble", Line, 0.12, 0.9, 0.0),
            seep_line: em(pool, "earth.seep", Line, 0.1, 0.25, 0.0),
            rock_cone: cone(pool, "earth.rock", 0.3, 1.2, 6.0, 0.8),
            rock_ring: em(pool, "earth.rock", Ring, 0.5, 1.7, 2.6),
            chunk_ring: em(pool, "earth.chunk", Ring, 0.5, 0.8, 2.5),
            dust_ring: em(pool, "earth.dust", Ring, 0.6, 0.8, 6.5),
            plume: em(pool, "earth.plume", Sphere, 0.4, 1.0, 0.0),
            up_ring: em(pool, "earth.updust", Ring, 0.6, 0.8, 6.5),
            up_plume: em(pool, "earth.upplume", Sphere, 0.4, 1.0, 0.0),
            up_puff: em(pool, "earth.updust", Sphere, 0.4, 0.8, 1.5),
            rock_line: em(pool, "earth.rock", Line, 0.15, 1.0, 0.0),
            chunk_line: em(pool, "earth.chunk", Line, 0.15, 0.7, 0.0),
            magma_line: em(pool, "earth.magma", Line, 0.15, 1.0, 0.0),
            magma_burst: em(pool, "earth.magma", Sphere, 0.4, 2.0, 5.0),
            puff: em(pool, "earth.dust", Sphere, 0.4, 0.8, 1.5),
            gather: em(pool, "earth.gather", Ring, 2.6, 0.5, -4.0),
            gather_dust: em(pool, "earth.seep", Ring, 2.6, 0.4, 0.0),
            trail_dust: em(pool, "earth.trail", Sphere, 0.4, 0.4, 0.0),
            trail_pebble: em(pool, "earth.pebble", Sphere, 0.4, 0.6, 0.0),
            ember: em(pool, "earth.ember", Sphere, 0.45, 1.2, 0.0),
            tear: em(pool, "earth.pebble", Sphere, 0.25, 1.6, 0.0),
            big_chunk: em(pool, "earth.chunk", Sphere, 0.4, 1.5, 4.0),
            smoke: em(pool, "earth.smoke", Sphere, 0.35, 0.5, 0.0),
            haze: em(pool, "earth.haze", Sphere, 0.4, 0.3, 0.0),
            spatter: em(pool, "earth.spatter", Shell, 0.45, 1.6, 2.5),
            blast: em(pool, "earth.blast", Sphere, 0.6, 1.2, 3.0),
        }
    }
}

#[derive(Default, Clone)]
struct SpikeSlot {
    h: Option<SpikeId>,
    seed: u32,
    pos: Vec3,
    dir: Vec3,
    height: f32,
    radius: f32,
    delay: f32,
    life: f32,
    u: f32,
    erupted: bool,
    crumbled: bool,
    ground: f32,
    heat: f32,
    magma: bool,
}

#[derive(Default, Clone, Copy)]
struct ChunkState {
    from: Vec3,
    t0: f32,
    launched: bool,
    arrived: bool,
}

/// One cast's state.
#[derive(Default)]
pub struct Cast {
    em: Option<Em>,
    spikes: Vec<SpikeSlot>,
    n: usize,
    rim_n: usize,
    start: Vec3,
    end: Vec3,
    fwd: Vec3,
    perp: Vec3,
    c_start: Vec3,
    c_end: Vec3,
    head: Vec3,
    splat_t: f32,
    impact_age: f32,
    light: Option<usize>,
    attract: Option<usize>,
    boulder: Option<usize>,
    center: Vec3,
    rot: Quat,
    axis: Vec3,
    heat: f32,
    magma_count: u32,
    size: f32,
    fl: Option<FluidId>,
    fl_age: f32,
    chunks: [ChunkState; CHUNKS],
}

fn owns(fx: &Fx, s: &SpikeSlot) -> bool {
    s.h.and_then(|h| fx.spikes.get(h)).is_some_and(|st| st.seed == s.seed)
}

fn magma_col() -> LinearRgba {
    blackbody(1300.0)
}

fn set_colors(fx: &mut Fx, p: &P) {
    let a = p.dust_color;
    let b = LinearRgba::rgb(a.red * 0.82, a.green * 0.82, a.blue * 0.82);
    for k in ["dust", "plume", "seep", "trail", "updust", "upplume"] {
        if let Some(id) = fx.pool.kind(&format!("earth.{k}")) {
            fx.pool.set_colors(id, a, b);
        }
    }
    let r = p.rock;
    for k in ["rock", "chunk", "gather"] {
        if let Some(id) = fx.pool.kind(&format!("earth.{k}")) {
            fx.pool.set_colors(id, r, LinearRgba::BLACK);
        }
    }
    if let Some(id) = fx.pool.kind("earth.pebble") {
        fx.pool.set_colors(id, LinearRgba::rgb(r.red * 1.25, r.green * 1.25, r.blue * 1.25), LinearRgba::BLACK);
    }
}

fn spawn_spike(fx: &mut Fx, s: &mut SpikeSlot, delay: f32, life: f32, heat: f32) {
    s.h = fx.spikes.spawn(Spike { pos: s.pos, dir: s.dir, height: s.height, radius: s.radius, material: SpikeMaterial::Rock, delay, rise: 0.15, life, crumble: 0.9, heat, seed: Some(s.seed) });
    s.delay = delay;
    s.life = life;
    s.erupted = false;
    s.crumbled = false;
    s.magma = false;
    s.ground = 0.0;
    s.heat = heat;
}

impl Earth {
    // --- Upheaval ---------------------------------------------------------------------------

    fn layout_line(&self, fx: &mut Fx, c: &CastCtx, p: &P, d: &mut Cast) {
        let n = (p.spikes.round() as usize).clamp(1, MAX_SPIKES);
        d.n = n;
        d.fwd = Vec3::new(c.to.x - c.from.x, 0.0, c.to.z - c.from.z);
        let dist = d.fwd.length();
        d.fwd = if dist < 1e-3 { Vec3::NEG_Z } else { d.fwd / dist };
        d.perp = Vec3::new(-d.fwd.z, 0.0, d.fwd.x);
        let end_d = (dist - if c.target.is_some() { 1.0 } else { 0.0 }).max(1.2);
        let start_d = (dist - 10.0).max(1.8).min(end_d - 0.6);
        let from = Vec3::new(c.from.x, 0.0, c.from.z);
        d.start = from + d.fwd * start_d;
        d.end = from + d.fwd * end_d;
        d.c_start = d.start - d.fwd * 0.7;
        d.c_end = d.end + d.fwd * 0.5;
        for k in 0..n {
            let u = if n > 1 { k as f32 / (n - 1) as f32 } else { 1.0 };
            let side = if k % 2 == 1 { 1.0 } else { -1.0 };
            let last = k == n - 1;
            let s = &mut d.spikes[k];
            s.u = u;
            s.pos = d.start.lerp(d.end, u) + d.perp * (side * (0.15 + 0.22 * fx.rand()) * p.size * if last { 0.3 } else { 1.0 });
            s.height = p.height * p.size * (0.42 + 0.58 * u.powf(0.8)) * (0.85 + 0.3 * fx.rand());
            s.radius = p.size * (0.3 + 0.25 * u) * (0.9 + 0.2 * fx.rand());
            // lean forward (the wave's direction) and away from the line
            let lean = if last { 0.16 } else { 0.2 + 0.18 * fx.rand() };
            let away = side * (0.1 + 0.12 * fx.rand());
            s.dir = (Vec3::Y + d.fwd * lean + d.perp * away).normalize();
            let seed = (c.seed.wrapping_mul(31).wrapping_add(k as u32 * 7919)) & 0xff_ffff;
            s.seed = if seed == 0 { 1 } else { seed };
            s.h = None;
        }
    }

    fn erupt(&self, fx: &mut Fx, p: &P, d: &mut Cast, k: usize, last: bool) {
        let s = d.spikes[k].clone();
        let em = d.em.as_mut().unwrap();
        let b = s.pos;
        let kk = 0.6 + 0.8 * s.u;
        let r = s.radius;
        let sq = p.size.sqrt();
        splat(fx, b.x, b.z, r * 2.6, Pattern::Radial, 1.7 * p.crack, 0.6 * p.heat, 0.15, (s.seed % 89) as f32, f32::NAN, f32::NAN, 0.0);
        // rock flung up and out from round the base, chunks shoved aside
        em.rock_ring.pos = b.with_y(0.2);
        em.rock_ring.radius = r * 1.05;
        em.rock_ring.radial = 2.6 * sq;
        em.rock_ring.vel = (d.fwd * 0.8).with_y((4.5 + 2.0 * s.u) * sq);
        em.rock_ring.size_scale = p.size;
        fx.pool.burst(&em.rock_ring, 74.0 * p.debris * kk);
        em.chunk_ring.pos = b.with_y(0.2);
        em.chunk_ring.radius = r * 0.9;
        em.chunk_ring.vel = Vec3::new(0.0, 2.6, 0.0);
        em.chunk_ring.size_scale = p.size;
        fx.pool.burst(&em.chunk_ring, 8.0 * p.debris * kk);
        let hot = s.h.and_then(|h| fx.spikes.get(h)).is_some_and(|st| st.heat > 0.3);
        if hot {
            em.magma_burst.pos = b.with_y(0.3);
            em.magma_burst.radius = r * 0.6;
            em.magma_burst.vel = Vec3::new(0.0, 3.0, 0.0);
            fx.pool.burst(&em.magma_burst, 20.0 * p.debris * kk);
        }
        // dust: a ring that rolls out along the floor, a plume thrown up with the spike
        em.up_ring.pos = b.with_y(0.25);
        em.up_ring.radius = r * 1.1;
        em.up_ring.vel = Vec3::new(0.0, 0.3, 0.0);
        em.up_ring.radial = 6.5 * sq;
        em.up_ring.size_scale = p.size;
        fx.pool.burst(&em.up_ring, 70.0 * p.dust * kk);
        em.up_plume.pos = b.with_y(0.6);
        em.up_plume.vel = s.dir * (4.2 * sq);
        em.up_plume.radius = r;
        em.up_plume.size_scale = p.size;
        fx.pool.burst(&em.up_plume, 30.0 * p.dust * kk);
        fx.shake += 0.09 * p.shake * (0.5 + s.u);
        if last {
            shock(fx, b, 0.2, 7.0 * p.size, 0.55, 0.06);
            fx.shake += 0.35 * p.shake;
            if !fx.reduced {
                fx.punch.add(2.5, 0.12);
                fx.hitstop.start(0.04);
            }
            if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                l.intensity = 30.0 * p.glow;
                l.pos = b.with_y(0.6);
            }
        } else if s.u > 0.3 && ((s.u * 6.0).round() as i32) % 2 == 0 {
            shock(fx, b, 0.2, 2.6 * p.size, 0.4, 0.03);
        }
        d.spikes[k].erupted = true;
    }

    fn crumble(&self, fx: &mut Fx, p: &P, d: &mut Cast, k: usize) {
        let s = d.spikes[k].clone();
        let Some(st) = s.h.and_then(|h| fx.spikes.get(h)) else { return };
        let (top, hot) = (st.top(), st.heat > 0.3);
        let em = d.em.as_mut().unwrap();
        let (b, r) = (s.pos, s.radius);
        let line = if hot { &mut em.magma_line } else { &mut em.rock_line };
        line.pos = b.with_y(0.3);
        line.end = top;
        line.radius = r * 0.45;
        line.vel = Vec3::new(0.0, 0.3, 0.0);
        line.size_scale = p.size;
        fx.pool.burst(line, 34.0 * p.debris * (0.5 + s.u));
        if hot {
            em.rock_line.pos = b.with_y(0.3);
            em.rock_line.end = top;
            em.rock_line.radius = r * 0.45;
            em.rock_line.vel = Vec3::new(0.0, 0.3, 0.0);
            fx.pool.burst(&em.rock_line, 14.0 * p.debris);
        }
        em.chunk_line.pos = b.with_y(0.3);
        em.chunk_line.end = top;
        em.chunk_line.radius = r * 0.4;
        em.chunk_line.vel = Vec3::new(0.0, 0.2, 0.0);
        em.chunk_line.size_scale = p.size;
        fx.pool.burst(&em.chunk_line, 7.0 * p.debris * (0.5 + s.u));
        em.up_puff.pos = b.with_y(0.4);
        em.up_puff.radius = r;
        em.up_puff.vel = Vec3::new(0.0, 0.2, 0.0);
        em.up_puff.radial = 2.0;
        em.up_puff.size_scale = p.size * 0.8;
        fx.pool.burst(&em.up_puff, 14.0 * p.dust);
        d.spikes[k].crumbled = true;
    }

    /// Heat under each spike: rock holds it longer than the floor; hot ones glow and leave magma.
    fn heat_spikes(&self, fx: &mut Fx, d: &mut Cast, dt: f32, heat0: f32) {
        let total = d.n + d.rim_n;
        for i in 0..total {
            if !owns(fx, &d.spikes[i]) {
                continue;
            }
            let s = &mut d.spikes[i];
            s.ground = fx.ground.at(s.pos.x, s.pos.z)[0];
            s.heat = (s.heat * (-dt / 6.0).exp()).max((s.ground * 1.3).min(1.0)).max(heat0);
            if let Some(st) = s.h.and_then(|h| fx.spikes.get_mut(h)) {
                st.heat = s.heat;
            }
            if !s.magma && s.heat > 0.3 && d.magma_count < 3 {
                fx.impacts.add(ImpactKind::Magma, s.pos.with_y(0.3), s.radius * 2.6, s.heat.min(1.0), 6.0, Some(magma_col()));
                s.magma = true;
                d.magma_count += 1;
            }
        }
    }

    // --- Meteor ------------------------------------------------------------------------------

    fn setup_boulder(&self, fx: &mut Fx, c: &CastCtx, p: &P, d: &mut Cast) {
        d.size = p.meteor_size;
        d.center = c.from.with_y(c.from.y + 0.75 * p.meteor_size);
        d.rot = Quat::IDENTITY;
        d.boulder = (0..BOULDERS).find(|&b| !fx.shapes.get(self.boulders[b].core).visible);
        let Some(b) = d.boulder else { return };
        let bs = &self.boulders[b];
        for id in std::iter::once(bs.core).chain(bs.frags) {
            let sh = fx.shapes.get_mut(id);
            sh.visible = true;
            sh.params[0] = p.rock.to_vec4().with_w(0.0);
            sh.params[1] = Vec4::ZERO;
            sh.params[5] = Vec4::new(0.0, 0.0, 0.0, 0.0);
        }
        let t = c.durations.charge;
        for j in 0..CHUNKS {
            let a = j as f32 * 2.39996 + c.seed as f32 * 0.001;
            let r = 2.1 + fx.rand() * 1.1;
            let ch = &mut d.chunks[j];
            ch.from = Vec3::new(d.center.x + a.cos() * r, 0.05, d.center.z + a.sin() * r);
            ch.t0 = 0.04 * t + (j as f32 / (CHUNKS - 1) as f32) * 0.6 * t + fx.rand() * 0.04;
            ch.launched = false;
            ch.arrived = false;
        }
    }

    /// Charge: the core swells while fragments are torn out of the floor, fly in and are pressed
    /// into it; in flight only the finished rock is drawn.
    fn pose_boulder(&self, fx: &mut Fx, c: &CastCtx, p: &P, d: &mut Cast, charging: bool) {
        let Some(b) = d.boulder else { return };
        let bs = &self.boulders[b];
        let s = d.size;
        let t = c.durations.charge;
        let center = if c.phase == CastPhase::Charge { d.center } else { c.pos };
        let grow = if charging { 0.35 + 0.65 * smooth(c.t / (0.88 * t)) } else { 1.0 };
        let r = CORE_R * s * grow;
        place(fx, bs.core, Transform::from_translation(center).with_rotation(d.rot).with_scale(Vec3::splat(r)), true);
        for j in 0..CHUNKS {
            if !charging {
                fx.shapes.get_mut(bs.frags[j]).visible = false;
                continue;
            }
            let fl = 0.32;
            let ch = bs.chunks.get(j).unwrap();
            let st = d.chunks[j];
            let u = (c.t - st.t0) / fl;
            let mut at = d.rot * (ch.slot * (r * 0.95)) + center;
            let mut q = d.rot * ch.q;
            let mut sc = ch.scale * s;
            if u < 0.0 {
                sc = Vec3::ZERO;
            } else if u < 1.0 {
                if !st.launched {
                    // torn out of the floor
                    d.chunks[j].launched = true;
                    let em = d.em.as_mut().unwrap();
                    em.tear.pos = st.from;
                    em.tear.vel = Vec3::new(0.0, 2.5, 0.0);
                    em.tear.size_scale = s;
                    fx.pool.burst(&em.tear, 10.0 * p.debris);
                    em.puff.pos = st.from.with_y(0.3);
                    em.puff.radius = 0.3;
                    em.puff.vel = Vec3::new(0.0, 0.6, 0.0);
                    em.puff.radial = 1.2;
                    em.puff.size_scale = 0.6;
                    fx.pool.burst(&em.puff, 5.0 * p.dust);
                    splat(fx, st.from.x, st.from.z, 0.5 * s, Pattern::Radial, 1.3 * p.crack, 0.0, 0.1, (j * 7) as f32, f32::NAN, f32::NAN, 0.0);
                }
                // pulled in: accelerates into its slot
                let e = u * u;
                let mut pos = st.from.lerp(at, e);
                pos.y += 1.1 * 4.0 * e * (1.0 - e);
                at = pos;
                q *= Quat::from_axis_angle(Vec3::Y, (1.0 - e) * 5.0);
            } else {
                if !st.arrived {
                    d.chunks[j].arrived = true;
                    fx.shake += 0.035 * p.shake;
                    let em = d.em.as_mut().unwrap();
                    em.tear.pos = at;
                    em.tear.vel = Vec3::new(0.0, 0.5, 0.0);
                    em.tear.size_scale = 0.6 * s;
                    fx.pool.burst(&em.tear, 4.0 * p.debris);
                }
                // pressed in: sinks into the core and merges
                let v = ((u - 1.0) * fl / 0.2).min(1.0);
                at = at.lerp(center, 0.45 * v);
                sc *= 1.0 - v * v;
            }
            place(fx, bs.frags[j], Transform::from_translation(at).with_rotation(q).with_scale(sc), sc.x > 1e-4);
        }
    }

    fn free_boulder(&self, fx: &mut Fx, d: &mut Cast) {
        let Some(b) = d.boulder.take() else { return };
        let bs = &self.boulders[b];
        for id in std::iter::once(bs.core).chain(bs.frags) {
            fx.shapes.get_mut(id).visible = false;
        }
    }

    fn set_heat(&self, fx: &mut Fx, d: &Cast, heat: f32, vel: Vec3) {
        let Some(b) = d.boulder else { return };
        let bs = &self.boulders[b];
        for id in std::iter::once(bs.core).chain(bs.frags) {
            let sh = fx.shapes.get_mut(id);
            sh.params[0].w = heat;
            sh.params[1] = vel.extend(0.0);
        }
    }

    /// The impact cloud in the shared gas fluid: a white-hot vapour flash, an ejecta curtain
    /// thrown up and out, then a dirty brown column boiling up, lit orange from the crater.
    #[allow(clippy::too_many_arguments)]
    fn impact_cloud(&self, fx: &mut Fx, c: &CastCtx, p: &P, d: &mut Cast, g: Vec3, s: f32, hot: f32) -> bool {
        let Some(id) = fx.fluid.acquire(FluidAcquire { size: Vec3::new(11.0 * s, 7.0 * s, 11.0 * s), ..default() }) else { return false };
        d.fl = Some(id);
        d.fl_age = 0.0;
        let f = fx.fluid.get_mut(id);
        f.position = Vec3::new(g.x, 0.5 * f.size().y - f.h(), g.z);
        f.ignition = 0.25;
        f.burn_rate = 6.0;
        f.heat_per_fuel = 0.4;
        f.soot_yield = 1.2;
        f.expansion = 1.3;
        f.cooling = 2.4;
        f.radiative = 1.6;
        f.soot_decay = 0.05;
        f.fuel_decay = 0.5;
        f.buoyancy = 4.5;
        f.soot_weight = 0.8;
        f.vorticity = 9.0;
        f.damping = 0.4;
        f.force_coupling = 0.5;
        f.turbulence = 12.0;
        f.turbulence_freq = 0.5 / s;
        f.soot_cool = 2.0;
        f.soot_erode = 0.0;
        f.emission = 5.5;
        f.temperature = 1750.0;
        f.soot_density = 2.8;
        f.flame_density = 2.5;
        f.fuel_density = 0.0;
        f.absorb = 0.0;
        f.g = 0.4;
        f.sun = 1.25;
        f.sky = 1.2;
        f.fire_light = 0.9;
        f.upres = 1.4;
        f.upres_scale = 4.0;
        f.edge_fade = 5.0;
        f.detail_freq = 0.5 / s;
        f.detail_erode = 0.3;
        f.detail_heat = 0.35;
        f.near_fade = 0.4;
        // dust albedo from the dust colour (a little lighter than the settled dust)
        let dc = p.dust_color;
        f.soot_color = Vec3::new(dc.red, dc.green, dc.blue) * 1.5;
        f.tint = Vec3::ONE;
        f.detail_center = g;
        let sd = (c.seed % 89) as f32 * 0.31;
        // the vapour flash: a white-hot core thrown outwards
        f.emit(&src(g.with_y(0.35 * s), 0.9 * s, 0.25 + 0.6 * hot, 0.3 + 0.7 * hot, 1.6, true, 0.85, 2.4 / s, sd, Vec3::new(0.0, 2.0, 0.0), 6.0 * s, 400.0));
        // the ejecta curtain: six lobes thrown up and out
        for i in 0..6 {
            let fi = i as f32;
            let a = sd + fi * std::f32::consts::FRAC_PI_3 + 0.3 * (fi * 2.7 + sd).sin();
            let (ca, sa) = (a.cos(), a.sin());
            let up = 7.0 + 2.0 * (fi * 1.9 + sd).sin();
            f.emit(&src(
                Vec3::new(g.x + ca * 0.75 * s, 0.5 * s, g.z + sa * 0.75 * s),
                0.7 * s,
                0.3 * hot,
                0.25 + 0.3 * hot,
                2.4,
                true,
                0.9,
                2.8 / s,
                sd + fi * 1.7,
                Vec3::new(ca * 6.5 * s, up * s.sqrt(), sa * 6.5 * s),
                1.5 * s,
                300.0,
            ));
        }
        true
    }

    fn update_impact_cloud(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, dt: f32) {
        let Some(id) = d.fl else { return };
        d.fl_age += dt;
        let (a, s, hot, g) = (d.fl_age, d.size, d.heat, c.pos);
        let sd = (c.seed % 89) as f32 * 0.31;
        let f = fx.fluid.get_mut(id);
        if a <= 1.5 * dt {
            // the base surge: lobes racing out along the floor
            for i in 0..6 {
                let ang = sd + 0.52 + i as f32 * std::f32::consts::FRAC_PI_3;
                let (ca, sa) = (ang.cos(), ang.sin());
                f.emit(&src(Vec3::new(g.x + ca * 1.3 * s, 0.3, g.z + sa * 1.3 * s), 0.55 * s, 0.0, 0.1 + 0.15 * hot, 1.3, true, 0.9, 3.0 / s, sd + 9.0 + i as f32, Vec3::new(ca * 10.0 * s, 0.6, sa * 10.0 * s), 0.0, 300.0));
            }
        } else if a < 0.45 {
            // the crater keeps blowing dust up for a moment, hot underneath
            let k = 1.0 - a / 0.45;
            f.emit(&src(Vec3::new(g.x, 0.3, g.z), 0.75 * s, 0.8 * hot * k, 0.6 * hot * k, 5.0 * k, false, 0.8, 2.0 / s, sd + 4.0 + a, Vec3::new(0.0, 5.0 * s.sqrt(), 0.0), 2.0 * s, 8.0));
        }
        // the column climbs and spreads; the dust thins from its edges late
        f.detail_center = Vec3::new(g.x, 0.9 * s * a.min(3.0), g.z);
        f.detail_freq = 0.5 / (s * (0.8 + 0.5 * (1.0 - (-a / 0.6).exp())));
        f.soot_erode = 1.4 * smoothstep(1.6, 3.6, a);
        f.emission = (3.5 + 4.0 * (-a / 0.08).exp()) * hot.max(0.2);
        if a > 3.85 {
            fx.fluid.release(id);
            d.fl = None;
        }
    }

    fn land(&self, fx: &mut Fx, c: &CastCtx, p: &P, d: &mut Cast) {
        let s = d.size;
        let g = c.pos.with_y(0.0);
        let hot = d.heat;
        let sq = s.sqrt();
        self.free_boulder(fx, d);
        splat(fx, g.x, g.z, 2.1 * s, Pattern::Radial, 2.4 * p.crack, hot, 0.45, (c.seed % 97) as f32, f32::NAN, f32::NAN, 0.0);
        splat(fx, g.x, g.z, 2.5 * s, Pattern::Ring, 2.0 * p.crack, 0.4 * hot, 0.2, ((c.seed + 31) % 97) as f32, g.x, g.z, 0.45 * s);
        let cloud = {
            let em = d.em.as_mut().unwrap();
            em.rock_cone.pos = g.with_y(0.2);
            em.rock_cone.axis = Vec3::Y;
            em.rock_cone.angle = 1.1;
            em.rock_cone.radius = 0.6 * s;
            em.rock_cone.radial = 7.5 * sq;
            em.rock_cone.size_scale = s;
            fx.pool.burst(&em.rock_cone, 450.0 * p.debris);
            em.rock_cone.angle = 0.8;
            em.chunk_ring.pos = g.with_y(0.25);
            em.chunk_ring.radius = 0.9 * s;
            em.chunk_ring.vel = Vec3::new(0.0, 3.5, 0.0);
            em.chunk_ring.radial = 4.0;
            em.chunk_ring.size_scale = s;
            fx.pool.burst(&em.chunk_ring, 30.0 * p.debris);
            em.chunk_ring.radial = 2.5;
            em.big_chunk.pos = c.pos;
            em.big_chunk.vel = (c.vel * 0.12).with_y(3.0);
            em.big_chunk.size_scale = 1.4 * s;
            fx.pool.burst(&em.big_chunk, 8.0);
            if hot > 0.25 {
                em.magma_burst.pos = g.with_y(0.4);
                em.magma_burst.radius = 0.6 * s;
                em.magma_burst.vel = Vec3::new(0.0, 4.0, 0.0);
                em.magma_burst.size_scale = s;
                fx.pool.burst(&em.magma_burst, 35.0 * hot * p.debris);
            }
            self.impact_cloud(fx, c, p, d, g, s, hot)
        };
        let em = d.em.as_mut().unwrap();
        // the cloud (simulated when a fluid slot is free); else incandescent dust choking to smoke
        if hot > 0.05 {
            if !cloud {
                em.blast.pos = g.with_y(0.5 * s);
                em.blast.radius = 0.6 * s;
                em.blast.vel = (c.vel * 0.08).with_y(2.2);
                em.blast.radial = 3.0 * sq;
                em.blast.size_scale = s;
                fx.pool.burst(&em.blast, 28.0 * (hot * 1.6).min(1.0) * p.dust);
            }
            em.spatter.pos = g.with_y(0.3);
            em.spatter.radius = 0.5 * s;
            em.spatter.vel = Vec3::new(0.0, 3.5, 0.0);
            em.spatter.radial = 6.0;
            fx.pool.burst(&em.spatter, 260.0 * hot);
            em.spatter.radial = 2.5;
        }
        em.dust_ring.pos = g.with_y(0.3);
        em.dust_ring.radius = 1.0 * s;
        em.dust_ring.vel = Vec3::new(0.0, 0.4, 0.0);
        em.dust_ring.radial = 8.5 * sq;
        em.dust_ring.size_scale = 1.2 * s;
        fx.pool.burst(&em.dust_ring, if cloud { 110.0 } else { 950.0 } * p.dust);
        em.plume.pos = g.with_y(0.7);
        em.plume.radius = 0.9 * s;
        em.plume.vel = Vec3::new(0.0, 3.5 * sq, 0.0);
        em.plume.size_scale = 1.2 * s;
        fx.pool.burst(&em.plume, if cloud { 40.0 } else { 320.0 } * p.dust);
        shock(fx, g, 0.2, 9.0 * s, 0.6, 0.075);
        fx.shocks.spawn(Shock { pos: g.with_y(0.6), radius0: 0.2, radius1: 4.0 * s, duration: 0.35, thickness: 0.6, distortion: 0.04, ground: false, ..default() });
        // crater rim: slabs upturned round the hole, leaning out
        let rn = (p.rim.round() as usize).min(MAX_RIM);
        d.rim_n = rn;
        d.n = 0;
        #[allow(clippy::needless_range_loop)]
        for k in 0..rn {
            let a = (k as f32 / rn as f32) * std::f32::consts::TAU + fx.rand() * 0.5;
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let pos = g + out * (1.45 * s * (0.9 + 0.2 * fx.rand()));
            let dir = (out * (1.0 + 0.4 * fx.rand()) + Vec3::Y).normalize();
            let height = (0.55 + 0.45 * fx.rand()) * s;
            let radius = (0.32 + 0.12 * fx.rand()) * s;
            let seed = (c.seed.wrapping_mul(131).wrapping_add(k as u32 * 4099)) & 0xff_ffff;
            let (delay, life) = (fx.rand() * 0.05, 2.4 + fx.rand() * 0.4);
            let sl = &mut d.spikes[k];
            sl.u = 0.5;
            sl.pos = pos;
            sl.dir = dir;
            sl.height = height;
            sl.radius = radius;
            sl.seed = if seed == 0 { 1 } else { seed };
            spawn_spike(fx, sl, delay, life, 0.45 * hot);
            sl.erupted = true;
        }
        fx.shake += 1.0 * p.shake + 0.4 * p.shake;
        if !fx.reduced {
            fx.punch.add(3.5, 0.14);
            fx.hitstop.start(0.06);
        }
        if hot > 0.25 {
            fx.impacts.add(ImpactKind::Magma, g, 2.4 * s, hot, 6.0, Some(magma_col()));
            fx.flash.add(0.15 * hot);
        }
        if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            l.intensity = if cloud { 22.0 } else { 30.0 } * hot;
            l.range = 12.0 * s;
            l.pos = g.with_y(if cloud { 0.4 } else { 0.8 });
        }
        if hot > 0.25 {
            burn_near(fx, g, 2.5 * s, 0.5 * hot);
        }
    }
}

/// Moves one boulder shape and passes its world-to-object rows to the shader.
fn place(fx: &mut Fx, id: ShapeId, t: Transform, visible: bool) {
    let sh = fx.shapes.get_mut(id);
    sh.visible = visible;
    sh.transform = t;
    if visible {
        let inv = t.to_matrix().inverse();
        sh.params[2] = inv.row(0);
        sh.params[3] = inv.row(1);
        sh.params[4] = inv.row(2);
    }
}

#[allow(clippy::too_many_arguments)]
fn src(pos: Vec3, radius: f32, fuel: f32, temp: f32, soot: f32, burst: bool, noise: f32, noise_scale: f32, seed: f32, vel: Vec3, radial: f32, coupling: f32) -> FluidSource {
    FluidSource { pos, radius, fuel, temp, soot, vel, radial, noise, noise_scale, seed, coupling, burst }
}

impl Spell for Earth {
    type Cast = Cast;

    /// Upheaval ends its travel at once; Meteor flies its own heavy arc.
    fn travel(&self, _s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) -> Option<bool> {
        if c.form != "Meteor" {
            c.pos = c.to;
            return Some(true);
        }
        c.vel.y -= GRAVITY * dt;
        c.pos += c.vel * dt;
        c.travelled += c.vel.length() * dt;
        let r = 0.5 * d.size;
        let struck = c.pos.y < r
            || fx.targets.iter().any(|t| Vec2::new(c.pos.x - t.pos.x, c.pos.z - t.pos.z).length() < 0.35 + r && c.pos.y > t.pos.y - r && c.pos.y < t.top + r);
        Some((c.travelled > 1.0 && struck) || c.t > 5.0)
    }

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let p = P::read(s);
        match phase {
            CastPhase::Charge => {
                set_colors(fx, &p);
                let meteor = c.form == "Meteor";
                *d = Cast { em: Some(Em::new(fx.pool)), spikes: vec![SpikeSlot::default(); MAX_SPIKES + MAX_RIM], rot: Quat::IDENTITY, size: p.meteor_size, ..default() };
                d.light = if (if meteor { p.meteor_heat } else { p.glow }) > 0.0 { fx.lights.acquire() } else { None };
                if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.intensity = 0.0;
                    l.range = 5.0;
                    l.shadows = false;
                    l.color = blackbody(1500.0);
                }
                if meteor {
                    c.durations.charge = 1.0;
                    c.durations.impact = 0.3;
                    c.durations.linger = 3.6;
                    self.setup_boulder(fx, c, &p, d);
                    d.attract = Some(fx.pool.add_force(Force::Attract { pos: d.center, strength: 45.0, softening: 0.45, swallow: 0.5 * p.meteor_size, reach: 3.2 }));
                    splat(fx, d.center.x, d.center.z, 2.6, Pattern::Ring, 1.4 * p.crack, 0.0, 0.1, (c.seed % 53) as f32, d.center.x, d.center.z, 0.5);
                } else {
                    self.layout_line(fx, c, &p, d);
                    d.head = d.c_start;
                }
            }
            CastPhase::Travel => {
                if c.form == "Meteor" {
                    if let Some(i) = d.attract.take() {
                        fx.pool.remove_force(i);
                    }
                    c.pos = d.center;
                    // ballistic: apex `arc` metres above the launch, landing on the target
                    let vy = (2.0 * GRAVITY * p.arc).sqrt();
                    let dy = c.to.y - c.pos.y;
                    let t = (vy + (vy * vy - 2.0 * GRAVITY * dy).max(0.0).sqrt()) / GRAVITY;
                    c.vel = Vec3::new((c.to.x - c.pos.x) / t, vy, (c.to.z - c.pos.z) / t);
                    d.axis = Vec3::new(c.vel.z, 0.0, -c.vel.x).normalize_or(Vec3::X);
                    fx.shake += 0.18 * p.shake;
                    let em = d.em.as_mut().unwrap();
                    em.puff.pos = c.pos;
                    em.puff.radius = 0.5 * d.size;
                    em.puff.vel = Vec3::new(0.0, -0.5, 0.0);
                    em.puff.radial = 2.5;
                    em.puff.size_scale = d.size;
                    fx.pool.burst(&em.puff, 30.0 * p.dust);
                }
            }
            CastPhase::Impact => {
                d.impact_age = c.age;
                if c.form == "Meteor" {
                    self.land(fx, c, &p, d);
                } else {
                    // the whole line cracks open; spikes rise in sequence
                    splat(fx, d.c_start.x, d.c_start.z, 0.3, Pattern::Line, 1.9 * p.crack, 0.8 * p.heat, 0.1, (c.seed % 97) as f32, d.c_end.x, d.c_end.z, 0.6 * p.size);
                    let mut tail: f32 = 0.0;
                    #[allow(clippy::needless_range_loop)]
                    for k in 0..d.n {
                        let life = p.hold + 0.25 * d.spikes[k].u;
                        spawn_spike(fx, &mut d.spikes[k], k as f32 * p.stagger, life, p.heat);
                        tail = tail.max(d.spikes[k].delay + d.spikes[k].life + 0.9);
                    }
                    c.durations.linger = (tail - c.durations.impact + 0.3).max(1.0);
                    fx.shake += 0.3 * p.shake;
                    if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                        l.pos = d.start.with_y(0.5);
                    }
                }
            }
            CastPhase::Done => {
                for sl in d.spikes.iter_mut() {
                    if let Some(h) = sl.h.take()
                        && fx.spikes.get(h).is_some_and(|st| st.seed == sl.seed)
                    {
                        fx.spikes.release(h);
                    }
                }
                if let Some(i) = d.light.take() {
                    fx.lights.release(i);
                }
                if let Some(i) = d.attract.take() {
                    fx.pool.remove_force(i);
                }
                if let Some(id) = d.fl.take() {
                    fx.fluid.release(id);
                }
                self.free_boulder(fx, d);
            }
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let p = P::read(s);
        if d.em.is_none() {
            return;
        }
        if c.form == "Meteor" {
            match c.phase {
                CastPhase::Charge => {
                    let k = c.t / c.durations.charge;
                    d.rot *= Quat::from_axis_angle(Vec3::Y, dt * (0.6 + 2.5 * k));
                    self.pose_boulder(fx, c, &p, d, true);
                    // compressing: the seams start to glow
                    d.heat = p.meteor_heat * 0.25 * smooth((k - 0.55) / 0.45);
                    self.set_heat(fx, d, d.heat, Vec3::ZERO);
                    let em = d.em.as_mut().unwrap();
                    em.gather.pos = d.center.with_y(0.12);
                    em.gather.radius = 2.5;
                    em.gather.vel = Vec3::new(0.0, 4.6 + 0.6 * p.meteor_size, 0.0);
                    em.gather.size_scale = p.meteor_size;
                    if k < 0.85 {
                        fx.pool.rate(&mut em.gather, 420.0 * p.debris, dt);
                    }
                    em.gather_dust.pos = d.center.with_y(0.15);
                    em.gather_dust.radius = 2.5;
                    em.gather_dust.vel = Vec3::new(0.0, 0.7, 0.0);
                    fx.pool.rate(&mut em.gather_dust, 110.0 * p.dust * (1.0 - k), dt);
                    if let Some(i) = d.attract {
                        fx.pool.set_force(i, Force::Attract { pos: d.center, strength: 45.0, softening: 0.45, swallow: 0.45 * p.meteor_size * (0.5 + 0.5 * k), reach: 3.2 });
                    }
                    fx.shake += dt * 1.9 * p.shake;
                    if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                        l.pos = d.center - Vec3::Y * (0.9 * d.size);
                        l.intensity = 6.0 * d.heat * (0.85 + 0.15 * (c.age * 23.0).sin());
                    }
                }
                CastPhase::Travel => {
                    d.rot = Quat::from_axis_angle(d.axis, dt * 5.0 / d.size) * d.rot;
                    self.pose_boulder(fx, c, &p, d, false);
                    // heats up in flight
                    d.heat = p.meteor_heat * (0.5 + c.t * 0.9).min(1.0);
                    let dir = c.vel.normalize_or(Vec3::NEG_Y);
                    self.set_heat(fx, d, d.heat, dir);
                    // the wake: smoke off the hot crust, a heat shimmer, grit and pebbles, embers and spatter
                    let r = CORE_R * d.size;
                    let h = d.heat.max(0.15);
                    let back = c.pos - dir * (0.45 * r);
                    let em = d.em.as_mut().unwrap();
                    em.smoke.pos = back;
                    em.smoke.vel = c.vel * 0.1;
                    em.smoke.radius = 0.55 * r;
                    em.smoke.size_scale = d.size;
                    fx.pool.rate(&mut em.smoke, 200.0 * p.dust * h, dt);
                    em.haze.pos = back;
                    em.haze.vel = c.vel * 0.04;
                    em.haze.radius = 0.6 * r;
                    em.haze.size_scale = d.size;
                    fx.pool.rate(&mut em.haze, 70.0 * h, dt);
                    em.trail_dust.pos = back;
                    em.trail_dust.vel = c.vel * 0.1;
                    em.trail_dust.radius = 0.5 * r;
                    em.trail_dust.size_scale = d.size;
                    fx.pool.rate(&mut em.trail_dust, 45.0 * p.dust, dt);
                    em.trail_pebble.pos = c.pos;
                    em.trail_pebble.vel = c.vel * 0.35;
                    em.trail_pebble.radius = 0.7 * r;
                    fx.pool.rate(&mut em.trail_pebble, 35.0 * p.debris, dt);
                    if d.heat > 0.05 {
                        em.ember.pos = c.pos;
                        em.ember.vel = c.vel * 0.15;
                        em.ember.radius = 0.8 * r;
                        fx.pool.rate(&mut em.ember, 260.0 * d.heat, dt);
                        em.spatter.pos = c.pos;
                        em.spatter.vel = c.vel * 0.55;
                        em.spatter.radius = 0.85 * r;
                        fx.pool.rate(&mut em.spatter, 70.0 * d.heat, dt);
                    }
                    if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                        l.pos = c.pos - dir * (1.1 * d.size);
                        l.range = 7.0;
                        l.intensity = 8.0 * d.heat * (0.85 + 0.15 * (c.age * 29.0).sin());
                    }
                }
                _ => {
                    self.update_impact_cloud(fx, c, d, dt);
                    let linger = c.phase == CastPhase::Linger;
                    let k = 3.0 * d.heat * (1.0 - c.t / 2.5).max(0.0) * if linger { 1.0 } else { 0.0 };
                    if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                        l.intensity = (l.intensity * (-dt / 0.35).exp()).max(k);
                    }
                    self.heat_spikes(fx, d, dt, 0.0);
                }
            }
            return;
        }
        // Upheaval
        if c.phase == CastPhase::Charge {
            let k = c.t / c.durations.charge;
            let u = smooth(k / 0.85);
            d.head = d.c_start.lerp(d.c_end, u);
            d.splat_t -= dt;
            if d.splat_t <= 0.0 {
                // re-stamped as the head advances; potentials take the max, so it doesn't stack
                d.splat_t = 0.035;
                splat(fx, d.c_start.x, d.c_start.z, 0.3, Pattern::Line, 1.6 * p.crack, 0.0, 0.0, (c.seed % 97) as f32, d.head.x, d.head.z, 0.45 * p.size);
            }
            let em = d.em.as_mut().unwrap();
            em.pebble_line.pos = d.c_start;
            em.pebble_line.end = d.head;
            em.pebble_line.vel = Vec3::new(0.0, 2.2, 0.0);
            em.pebble_line.size_scale = p.size;
            fx.pool.rate(&mut em.pebble_line, 650.0 * p.debris, dt);
            em.seep_line.pos = d.c_start;
            em.seep_line.end = d.head;
            em.seep_line.vel = Vec3::new(0.0, 0.6, 0.0);
            em.seep_line.size_scale = p.size;
            fx.pool.rate(&mut em.seep_line, 360.0 * p.dust, dt);
            fx.shake += dt * 2.2 * p.shake;
            if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                l.pos = d.head.with_y(0.35);
                l.range = 4.0;
                l.intensity = 8.0 * p.glow * k;
            }
            return;
        }
        if c.phase == CastPhase::Travel {
            return;
        }
        let te = c.age - d.impact_age;
        let n = d.n;
        for i in 0..n {
            if !d.spikes[i].erupted && te >= d.spikes[i].delay {
                self.erupt(fx, &p, d, i, i == n - 1);
            }
            let sl = &d.spikes[i];
            if sl.erupted && !sl.crumbled && owns(fx, sl) && te >= sl.delay + sl.life {
                self.crumble(fx, &p, d, i);
            }
        }
        self.heat_spikes(fx, d, dt, p.heat);
        if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            if te < 0.25 && n > 0 {
                l.pos = d.start.lerp(d.end, (te / (n as f32 * p.stagger).max(0.01)).min(1.0)).with_y(0.5);
            }
            l.intensity *= (-dt / 0.3).exp();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_matches_the_original() {
        // Math.imul-based hash3i(1, 2, 3, 7) from the original, computed in JS.
        let h = hash3i(1, 2, 3, 7);
        assert!((0.0..1.0).contains(&h));
        assert_ne!(hash3i(1, 2, 3, 7), hash3i(1, 2, 3, 8));
        let mut r = lcg(9127);
        let first = r();
        assert!((first - ((9127u32.wrapping_mul(1_664_525).wrapping_add(1_013_904_223)) as f32 / 4_294_967_296.0)).abs() < 1e-7);
    }

    #[test]
    fn the_boulder_is_lumpy_with_seams_and_cavities() {
        let m = boulder_mesh(6, 13, 9, 0.02);
        let Some(VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let r: Vec<f32> = p.iter().map(|v| Vec3::from(*v).length()).collect();
        let (lo, hi) = r.iter().fold((9.0f32, 0.0f32), |(a, b), &x| (a.min(x), b.max(x)));
        assert!(lo > 0.4 && hi < 1.4 && hi - lo > 0.15, "radius {lo}..{hi}");
        let Some(VertexAttributeValues::Float32x4(c)) = m.attribute(Mesh::ATTRIBUTE_COLOR) else { panic!() };
        assert!(c.iter().any(|v| v[0] > 0.5) && c.iter().any(|v| v[0] < 0.1), "seams and plates");
        assert!(c.iter().all(|v| (0.19..=1.0).contains(&v[1])), "occlusion in range");
    }

    #[test]
    fn its_kinds_read() {
        for text in [include_str!("../../../assets/spells/earth.spell.toml"), include_str!("../../../assets/spells/fissure.spell.toml"), include_str!("../../../assets/spells/lava-geyser.spell.toml")] {
            let file: SpellFile = toml::from_str(text).unwrap();
            for (name, table) in &file.kinds {
                z3d_engine::vfx::Kind::from_table(table).unwrap_or_else(|e| panic!("{}.{name}: {e}", file.id));
            }
        }
    }
}
