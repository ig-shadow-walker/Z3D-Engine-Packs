//! Fissure (after Ultra Elements' fissure.js). A hairline crack races from the caster's side to
//! the target and through it, glowing faintly, while the floor rumbles, pebbles hop and dust and
//! embers seep. Then the ground splits: the cut unzips along the line (an interior-mapped trench,
//! `fissure_crack.wesl`, its walls lit from below by magma deep in the crack), its lips heave up
//! as broken slabs with magma in their veins, each stretch throws rock, glowing clots and
//! spatter, jets steam and rolls dust; a curtain of fire fountains along the cut; shock rings, a
//! pressure push, burning targets. Then vents puff steam and spit magma, the magma crusts over,
//! the cut closes, the lips crumble, and the floor keeps the crack, the char and a fading glow.

use bevy::asset::{RenderAssetUsages, embedded_asset, uuid_handle};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use z3d_engine::prelude::*;
use z3d_engine::vfx::bake::blackbody;
use z3d_engine::vfx::ground::Pattern;
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::spikes::{Spike, SpikeId, SpikeMaterial};
use z3d_engine::vfx::{Emitter, Force, FxBlend, ParticlePool, Shape, ShapeDesc, ShapeId};

use super::earth::{cone, em, lcg, shock, smooth, splat};
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const MAX_CRACKS: usize = 3;
const MAX_LIPS: usize = 8;
const SEGS: usize = 8;
const VENTS: usize = 6;
const PROFILE_N: usize = 512;
/// The profile repeats every 12 m of crack.
const PERIOD: f32 = 12.0;
/// Seconds at the end of `hold`: cools, closes, crumbles.
const CLOSE: f32 = 1.4;
const CRACK_SHADER: &str = "embedded://z3d_pack_elements/spells/fissure_crack.wesl";
/// The baked crack profile (made at start-up).
pub const PROFILE: Handle<Image> = uuid_handle!("4f0f6a3e-9d1b-4f43-8a73-6b1c2a5e9d21");

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "fissure_crack.wesl");
    app.add_systems(Startup, add_profile);
}

fn add_profile(mut images: ResMut<Assets<Image>>) {
    let mut image = Image::new(Extent3d { width: PROFILE_N as u32, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, profile(), TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    let _ = images.insert(&PROFILE, image);
}

/// The 1D crack profile (periodic): r meander, g left jag, b right jag, a ledge phase.
pub fn profile() -> Vec<u8> {
    let mut rnd = lcg(9127);
    let mut lat = |n: usize| (0..n).map(|_| rnd()).collect::<Vec<f32>>();
    let oct = |l: &[f32], x: f32| {
        let n = l.len();
        let f = x * n as f32;
        let i = f.floor() as usize;
        let t = f - i as f32;
        let s = t * t * (3.0 - 2.0 * t);
        l[i % n] * (1.0 - s) + l[(i + 1) % n] * s
    };
    let m = [lat(3), lat(7)];
    let jl = [lat(17), lat(41), lat(97), lat(223)];
    let jr = [lat(19), lat(43), lat(101), lat(227)];
    let lg = [lat(23), lat(59)];
    let jag = |j: &[Vec<f32>; 4], x: f32| oct(&j[0], x) * 0.42 + oct(&j[1], x) * 0.28 + oct(&j[2], x) * 0.18 + oct(&j[3], x) * 0.12;
    let st = |v: f32| (255.0 * ((v - 0.5) * 1.9 + 0.5).clamp(0.0, 1.0)).round() as u8;
    let mut data = vec![0u8; PROFILE_N * 4];
    for i in 0..PROFILE_N {
        let x = (i as f32 + 0.5) / PROFILE_N as f32;
        data[i * 4] = st(oct(&m[0], x) * 0.65 + oct(&m[1], x) * 0.35);
        data[i * 4 + 1] = st(jag(&jl, x));
        data[i * 4 + 2] = st(jag(&jr, x));
        data[i * 4 + 3] = st(oct(&lg[0], x) * 0.6 + oct(&lg[1], x) * 0.4);
    }
    data
}

pub struct Fissure {
    cracks: [ShapeId; MAX_CRACKS],
    profile: Vec<u8>,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Fissure {
    let cracks = std::array::from_fn(|i| {
        let mut d = ShapeDesc::new(format!("Fissure rift {}", i + 1), Plane3d::default().mesh().size(2.0, 2.0).build(), CRACK_SHADER, FxBlend::Premultiplied);
        d.texture = Some(PROFILE);
        d.depth_bias = 2.0;
        fx.shapes.add(d)
    });
    Fissure { cracks, profile: profile() }
}

struct P {
    width: f32,
    depth: f32,
    reach: f32,
    overshoot: f32,
    hold: f32,
    temperature: f32,
    intensity: f32,
    lips: f32,
    lip_height: f32,
    unzip: f32,
    debris: f32,
    steam: f32,
    dust: f32,
    haze: f32,
    shake: f32,
    tint: LinearRgba,
}

impl P {
    fn read(s: &toml::Table) -> P {
        P {
            width: number(s, "width", 0.42),
            depth: number(s, "depth", 1.1),
            reach: number(s, "reach", 9.0),
            overshoot: number(s, "overshoot", 1.6),
            hold: number(s, "hold", 4.2),
            temperature: number(s, "temperature", 1350.0),
            intensity: number(s, "intensity", 1.0),
            lips: number(s, "lips", 5.0),
            lip_height: number(s, "lipHeight", 0.4),
            unzip: number(s, "unzip", 0.2),
            debris: number(s, "debris", 1.0),
            steam: number(s, "steam", 1.0),
            dust: number(s, "dust", 1.0),
            haze: number(s, "haze", 1.0),
            shake: number(s, "shake", 1.0),
            tint: colour(s, "tint", "#ffffff"),
        }
    }
}

struct Em {
    pebble_line: Emitter,
    seep_line: Emitter,
    ember_line: Emitter,
    rock_seg: Emitter,
    chunk_seg: Emitter,
    magma_seg: Emitter,
    spatter_seg: Emitter,
    glob_seg: Emitter,
    steam_seg: Emitter,
    steam_line: Emitter,
    dust_seg: Emitter,
    plume_seg: Emitter,
    haze_line: Emitter,
    fountain_seg: Emitter,
    gas_line: Emitter,
    vent_steam: Emitter,
    vent_spatter: Emitter,
    vent_magma: Emitter,
}

impl Em {
    fn new(pool: &ParticlePool) -> Em {
        let line = |kind: &str, spread: f32, radius: f32| em(pool, kind, Shape::Line, radius, spread, 0.0);
        Em {
            pebble_line: line("earth.pebble", 0.9, 0.12),
            seep_line: line("earth.seep", 0.25, 0.1),
            ember_line: line("earth.ember", 1.2, 0.08),
            rock_seg: line("earth.rock", 1.3, 0.12),
            chunk_seg: line("earth.chunk", 0.9, 0.12),
            magma_seg: line("earth.magma", 1.4, 0.12),
            spatter_seg: line("fissure.spatter", 1.8, 0.08),
            glob_seg: line("fissure.glob", 2.2, 0.1),
            steam_seg: line("fissure.steam", 0.8, 0.15),
            steam_line: line("fissure.steam", 0.35, 0.1),
            dust_seg: line("fissure.dust", 0.7, 0.2),
            plume_seg: line("fissure.dust", 0.9, 0.2),
            haze_line: line("fissure.haze", 0.3, 0.15),
            fountain_seg: line("fissure.fountain", 0.75, 0.07),
            gas_line: line("fissure.gas", 0.5, 0.25),
            vent_steam: cone(pool, "fissure.steam", 0.12, 0.6, 4.0, 0.25),
            vent_spatter: cone(pool, "fissure.spatter", 0.08, 1.2, 5.5, 0.35),
            vent_magma: cone(pool, "earth.magma", 0.1, 0.8, 4.5, 0.4),
        }
    }
}

#[derive(Default, Clone)]
struct Lip {
    h: Option<SpikeId>,
    seed: u32,
    pos: Vec3,
    dir: Vec3,
    height: f32,
    radius: f32,
    delay: f32,
}

#[derive(Default, Clone, Copy)]
struct Vent {
    u: f32,
    next: f32,
}

#[derive(Default)]
pub struct Cast {
    em: Option<Em>,
    crack: Option<usize>,
    a: Vec3,
    b: Vec3,
    t: Vec3,
    n: Vec3,
    head: Vec3,
    l: f32,
    w: f32,
    offs: f32,
    split: bool,
    te: f32,
    splat_t: f32,
    heat_t: f32,
    heat: f32,
    close: f32,
    lips: Vec<Lip>,
    seg: [bool; SEGS],
    vents: [Vent; VENTS],
    light: Option<usize>,
    shock: Option<usize>,
    up: [Option<usize>; 2],
    shock_t: f32,
    tint: LinearRgba,
}

struct Edge {
    c: f32,
    hl: f32,
    hr: f32,
}

fn meander(d: &Cast) -> f32 {
    0.35 * d.w + 0.08
}

fn magma_col(p: &P) -> LinearRgba {
    let b = blackbody(p.temperature);
    LinearRgba::rgb(b.red * p.tint.red, b.green * p.tint.green, b.blue * p.tint.blue)
}

impl Fissure {
    fn edge_at(&self, d: &Cast, u: f32, open: f32) -> Edge {
        let x = (u / PERIOD + d.offs).rem_euclid(1.0);
        let f = x * PROFILE_N as f32 - 0.5;
        let i0f = f.floor();
        let t = f - i0f;
        let i0 = (i0f as i32).rem_euclid(PROFILE_N as i32) as usize;
        let (a, b) = (i0 * 4, ((i0 + 1) % PROFILE_N) * 4);
        let pr = &self.profile;
        let (t1, t2) = ((1.0 - t) / 255.0, t / 255.0);
        let xx = (u / d.l).clamp(0.0, 1.0);
        let env = (std::f32::consts::PI * xx).sin().max(0.0).powf(0.55);
        let w = d.w * open * env;
        Edge {
            c: ((pr[a] as f32 * t1 + pr[b] as f32 * t2) - 0.5) * 2.0 * meander(d) * env,
            hl: w * (0.5 + pr[a + 1] as f32 * t1 + pr[b + 1] as f32 * t2),
            hr: w * (0.5 + pr[a + 2] as f32 * t1 + pr[b + 2] as f32 * t2),
        }
    }

    fn layout(&self, fx: &mut Fx, c: &CastCtx, p: &P, d: &mut Cast) {
        d.t = Vec3::new(c.to.x - c.from.x, 0.0, c.to.z - c.from.z);
        let dist = d.t.length();
        d.t = if dist < 1e-3 { Vec3::NEG_Z } else { d.t / dist };
        d.n = Vec3::new(-d.t.z, 0.0, d.t.x);
        let start_d = (dist - p.reach).max(1.6).min((dist - 1.5).max(0.5));
        d.a = Vec3::new(c.from.x, 0.0, c.from.z) + d.t * start_d;
        d.b = Vec3::new(c.to.x, 0.0, c.to.z) + d.t * p.overshoot;
        d.l = d.b.distance(d.a).max(1.5);
        d.w = p.width;
        d.offs = (c.seed % 997) as f32 / 997.0;
        d.head = d.a;
        // lips: broken slabs along both edges, heaved up and leaning away from the cut
        let n = (p.lips.round() as usize).min(MAX_LIPS);
        d.lips.clear();
        for side in [-1.0f32, 1.0] {
            for k in 0..n {
                let u = d.l * ((k as f32 + 0.25 + 0.5 * fx.rand() + if side > 0.0 { 0.35 } else { 0.0 }) / (n as f32 + 0.35)).clamp(0.04, 0.96);
                let e = self.edge_at(d, u, 1.0);
                let x = u / d.l;
                let env = (std::f32::consts::PI * x).sin().max(0.0).powf(0.5);
                let radius = p.width * (0.7 + 0.35 * fx.rand()) * (0.6 + 0.4 * env) + 0.12;
                let height = p.lip_height * (0.5 + 0.5 * env) * (0.7 + 0.5 * fx.rand());
                let v = e.c + side * (if side > 0.0 { e.hr } else { e.hl } + radius * 0.55);
                let pos = (d.a + d.t * u + d.n * v).with_y(0.0);
                let dir = (Vec3::Y + d.n * (side * (1.4 + 0.6 * fx.rand())) + d.t * ((fx.rand() - 0.5) * 0.6)).normalize();
                let delay = x * p.unzip + 0.02 + 0.03 * fx.rand();
                let seed = (c.seed.wrapping_mul(31).wrapping_add((d.lips.len() as u32 + 1) * 7919)) & 0xff_ffff;
                d.lips.push(Lip { h: None, seed: if seed == 0 { 1 } else { seed }, pos, dir, height, radius, delay });
            }
        }
        for k in 0..VENTS {
            d.vents[k].u = d.l * (0.08 + 0.84 * (k as f32 + fx.rand()) / VENTS as f32);
            d.vents[k].next = 0.25 + fx.rand() * 0.8;
        }
        d.seg = [false; SEGS];
    }

    #[allow(clippy::too_many_arguments)]
    fn set_crack(&self, fx: &mut Fx, d: &Cast, p: &P, front: f32, te: f32, close: f32, heat: f32) {
        let Some(i) = d.crack else { return };
        let half_w = d.w * 1.5 + meander(d) + 0.05;
        let (u0, u1) = (-0.1, d.l + 0.1);
        let center = (d.a + d.t * ((u0 + u1) * 0.5)).with_y(0.004);
        let rot = Quat::from_mat3(&Mat3::from_cols(d.t, Vec3::Y, d.n));
        let time = fx.time;
        let sh = fx.shapes.get_mut(self.cracks[i]);
        sh.visible = true;
        sh.transform = Transform::from_translation(center).with_rotation(rot).with_scale(Vec3::new((u1 - u0) * 0.5, 1.0, half_w));
        sh.params[0] = d.a.extend(0.0);
        sh.params[1] = Vec4::new(d.t.x, d.t.z, 0.0, 0.0);
        sh.params[2] = Vec4::new(d.l, d.w, p.depth, front);
        sh.params[3] = Vec4::new(te, p.unzip, close, heat);
        sh.params[4] = Vec4::new(d.offs, meander(d), 0.022, (d.offs * 37.0).rem_euclid(1.0));
        sh.params[5] = Vec4::new(p.intensity, p.temperature, p.haze, time);
        sh.params[6] = Vec4::new(d.tint.red, d.tint.green, d.tint.blue, 0.0);
    }

    /// One stretch of the cut tears open: rock, magma, spatter, steam, dust.
    fn tear(&self, fx: &mut Fx, p: &P, d: &mut Cast, k: usize) {
        let u0 = (k as f32 / SEGS as f32) * d.l;
        let u1 = ((k + 1) as f32 / SEGS as f32) * d.l;
        let w = p.width;
        let sz = (w / 0.42).sqrt();
        let a = (d.a + d.t * u0 + d.n * self.edge_at(d, u0, 1.0).c).with_y(0.15);
        let b = (d.a + d.t * u1 + d.n * self.edge_at(d, u1, 1.0).c).with_y(0.15);
        let n = d.n;
        let em = d.em.as_mut().unwrap();
        let ab = |fx: &mut Fx, e: &mut Emitter, count: f32, vy: f32, size: f32| {
            e.pos = a;
            e.end = b;
            e.vel = Vec3::new(0.0, vy, 0.0);
            e.size_scale = size;
            fx.pool.burst(e, count);
        };
        ab(fx, &mut em.spatter_seg, 45.0 * p.debris, 6.2, 1.0);
        ab(fx, &mut em.glob_seg, 14.0 * p.debris, 8.0, 1.0);
        ab(fx, &mut em.steam_seg, 14.0 * p.steam, 3.5, 1.1 * sz);
        ab(fx, &mut em.plume_seg, 6.0 * p.dust, 2.6, sz);
        // solids torn off the lips and thrown outward; dust rolls out along the floor
        for side in [-1.0f32, 1.0] {
            let sd = |fx: &mut Fx, e: &mut Emitter, count: f32, off: f32, out: f32, vy: f32, size: f32| {
                e.pos = a + n * (side * off);
                e.end = b + n * (side * off);
                e.vel = (n * (side * out)).with_y(vy);
                e.size_scale = size;
                fx.pool.burst(e, count);
            };
            sd(fx, &mut em.rock_seg, 10.0 * p.debris, w * 1.2, 1.8 * sz, 3.4 * sz, sz);
            sd(fx, &mut em.chunk_seg, 3.0 * p.debris, w * 1.3, 1.8 * sz, 2.8 * sz, sz);
            sd(fx, &mut em.magma_seg, 6.0 * p.debris, w * 1.1, 2.4 * sz, 4.2 * sz, 1.0);
            sd(fx, &mut em.dust_seg, 12.0 * p.dust, w * 2.4, 4.5 * sz, 0.35, sz);
        }
        if k == 1 || k == 4 || k == SEGS - 1 {
            shock(fx, a.lerp(b, 0.5), 0.3, if k == SEGS - 1 { 5.0 } else { 3.2 } * sz, 0.45, 0.05);
        }
        fx.shake += 0.06 * p.shake;
    }

    fn split(&self, fx: &mut Fx, c: &CastCtx, p: &P, d: &mut Cast) {
        d.split = true;
        d.te = 0.0;
        let sz = (p.width / 0.42).sqrt();
        for s in d.lips.iter_mut() {
            s.h = fx.spikes.spawn(Spike { pos: s.pos, dir: s.dir, height: s.height, radius: s.radius, material: SpikeMaterial::Rock, delay: s.delay, rise: 0.16, life: (p.hold - s.delay + 0.2).max(0.6), crumble: 1.0, heat: 0.45, seed: Some(s.seed) });
        }
        // the floor: the cut cracks the vein network round it, heat and char along it
        splat(fx, d.a.x, d.a.z, 0.3, Pattern::Line, 2.1, 0.2, 0.5, (c.seed % 97) as f32, d.b.x, d.b.z, p.width * 1.8);
        splat(fx, d.a.x, d.a.z, 1.3 * sz, Pattern::Radial, 1.7, 0.2, 0.2, ((c.seed + 13) % 97) as f32, f32::NAN, f32::NAN, 0.0);
        splat(fx, d.b.x, d.b.z, 1.5 * sz, Pattern::Radial, 1.8, 0.2, 0.2, ((c.seed + 29) % 97) as f32, f32::NAN, f32::NAN, 0.0);
        for k in 0..3 {
            let at = (d.a + d.t * (d.l * (0.2 + 0.3 * k as f32))).with_y(0.2);
            fx.impacts.add(ImpactKind::Magma, at, 1.4 * sz + 0.4, 0.55, p.hold + 1.5, Some(magma_col(p)));
        }
        // a pressure push on everything loose, then a thermal over the crack
        let mid = (d.a + d.t * (d.l * 0.5)).with_y(0.4);
        d.shock = Some(fx.pool.add_force(Force::Shell { pos: mid, radius: 0.5, width: 1.5, strength: 28.0 }));
        d.shock_t = 0.0;
        for k in 0..2 {
            let pos = (d.a + d.t * (d.l * (0.25 + 0.5 * k as f32))).with_y(-0.3);
            d.up[k] = Some(fx.pool.add_force(Force::Push { pos, dir: Vec3::Y, speed: 2.6, radius: d.l * 0.27 + 0.4, length: 4.5, grip: 0.0 }));
        }
        // the nearest catch fire
        let reach = 1.4 + p.width * 2.0;
        let hits: Vec<Entity> = fx.targets.iter().filter(|t| line_dist(d, t.pos) < reach * 0.6).map(|t| t.entity).collect();
        for e in hits {
            fx.mark(e, |s| s.burn = s.burn.max(0.8));
        }
        fx.shake += 0.55 * p.shake + 0.25 * p.shake;
        if !fx.reduced {
            fx.punch.add(2.2, 0.12);
            fx.hitstop.start(0.05);
        }
        fx.flash.add(0.12 * p.intensity);
        let (a, b) = ((d.a + d.t * 0.3).with_y(0.05), (d.a + d.t * (d.l - 0.3)).with_y(0.05));
        if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            l.range = 6.0 + 3.0 * p.width;
            l.shadows = true;
            l.intensity = 9.0 * p.intensity;
            l.pos = a;
            l.end = Some(b);
        }
    }
}

/// Distance on the floor from `p` to the crack's segment.
fn line_dist(d: &Cast, p: Vec3) -> f32 {
    let rel = Vec3::new(p.x - d.a.x, 0.0, p.z - d.a.z);
    let u = rel.dot(d.t).clamp(0.0, d.l);
    Vec2::new(p.x - (d.a.x + d.t.x * u), p.z - (d.a.z + d.t.z * u)).length()
}

/// The spatter and fountain glow at the magma's temperature (tinted: colours instead), and the
/// clots' glow.
fn retint(fx: &mut Fx, p: &P) {
    let tt = p.temperature * 1.1;
    let white = p.tint.red > 0.97 && p.tint.green > 0.97 && p.tint.blue > 0.97;
    for name in ["fissure.spatter", "fissure.fountain"] {
        let Some(id) = fx.pool.kind(name) else { continue };
        if white {
            fx.pool.set_temp(id, Some([tt, tt * 0.55]));
        } else {
            fx.pool.set_temp(id, None);
            let (a, b) = (blackbody(tt), blackbody(tt * 0.55));
            let k = 0.55f32.powi(3);
            fx.pool.set_colors(id, LinearRgba::rgb(a.red * p.tint.red, a.green * p.tint.green, a.blue * p.tint.blue), LinearRgba::rgb(b.red * p.tint.red * k, b.green * p.tint.green * k, b.blue * p.tint.blue * k));
        }
    }
    if let Some(id) = fx.pool.kind("fissure.glob") {
        let e = fx.pool.kind_data(id).map_or(1.0, |d| d.kind.emissive.max(1e-3));
        let g = magma_col(p);
        let k = 1.5 * (p.temperature / 1300.0).powi(4) / e;
        fx.pool.set_colors(id, z3d_engine::vfx::pool::parse_color("#17100c").unwrap_or(LinearRgba::BLACK), LinearRgba::rgb(g.red * k, g.green * k, g.blue * k));
    }
}

impl Spell for Fissure {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let p = P::read(s);
        match phase {
            CastPhase::Charge => {
                retint(fx, &p);
                *d = Cast { em: Some(Em::new(fx.pool)), close: 1.0, tint: p.tint, ..default() };
                self.layout(fx, c, &p, d);
                c.durations.linger = p.hold + CLOSE + 0.8;
                d.crack = (0..MAX_CRACKS).find(|&i| !fx.shapes.get(self.cracks[i]).visible);
                self.set_crack(fx, d, &p, 0.0, -1.0, 1.0, 0.3);
                d.light = fx.lights.acquire();
                if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.range = 4.0;
                    l.intensity = 0.0;
                    l.shadows = false;
                    l.color = magma_col(&p);
                }
            }
            CastPhase::Impact => self.split(fx, c, &p, d),
            CastPhase::Done => {
                for s in d.lips.iter_mut() {
                    if let Some(h) = s.h.take()
                        && fx.spikes.get(h).is_some_and(|st| st.seed == s.seed)
                    {
                        fx.spikes.release(h);
                    }
                }
                if let Some(i) = d.crack.take() {
                    fx.shapes.get_mut(self.cracks[i]).visible = false;
                }
                if let Some(i) = d.light.take() {
                    fx.lights.release(i);
                }
                for f in [d.shock.take(), d.up[0].take(), d.up[1].take()].into_iter().flatten() {
                    fx.pool.remove_force(f);
                }
            }
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let p = P::read(s);
        if d.em.is_none() {
            return;
        }
        if !d.split {
            // the hairline races to the target and past it
            let k = c.t / c.durations.charge;
            let front = smooth(k / 0.85);
            d.head = d.a.lerp(d.b, front);
            self.set_crack(fx, d, &p, front, -1.0, 1.0, 0.25 + 0.35 * k);
            d.splat_t -= dt;
            if d.splat_t <= 0.0 {
                d.splat_t = 0.035;
                splat(fx, d.a.x, d.a.z, 0.3, Pattern::Line, 1.5, 0.25 * k, 0.0, (c.seed % 97) as f32, d.head.x, d.head.z, 0.35);
            }
            let (a, head) = (d.a.with_y(0.05), d.head.with_y(0.05));
            let em = d.em.as_mut().unwrap();
            for (e, n, vy) in [(&mut em.pebble_line, 520.0 * p.debris, 2.2), (&mut em.seep_line, 300.0 * p.dust, 0.6), (&mut em.ember_line, 160.0 * k, 1.2)] {
                e.pos = a;
                e.end = head;
                e.vel = Vec3::new(0.0, vy, 0.0);
                fx.pool.rate(e, n, dt);
            }
            fx.shake += dt * 2.2 * p.shake * (0.4 + k);
            if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                l.pos = head.with_y(0.25);
                l.intensity = 7.0 * p.intensity * k * (0.8 + 0.2 * (c.age * 37.0).sin());
            }
            return;
        }

        d.te += dt;
        let te = d.te;
        let hold = p.hold;
        // tear each stretch as the unzip passes it
        for k in 0..SEGS {
            if !d.seg[k] && te >= ((k as f32 + 0.5) / SEGS as f32) * p.unzip {
                d.seg[k] = true;
                self.tear(fx, &p, d, k);
            }
        }
        // cooling: full heat for a moment, sags over the hold, then crusts over and closes
        let cl = smooth((te - hold) / CLOSE);
        d.close = 1.0 - smooth((te - hold - 0.25 * CLOSE) / (0.75 * CLOSE));
        d.heat = (1.0 - 0.4 * smooth((te - 0.8) / (hold - 0.8).max(0.1))) * (1.0 - cl);
        let flick = 0.82 + 0.12 * (c.age * 23.0 + c.seed as f32).sin() * (c.age * 9.7).sin() + 0.06 * (c.age * 61.0).sin();
        self.set_crack(fx, d, &p, 1.0, te, d.close, d.heat * (0.94 + 0.06 * flick));
        if d.close <= 0.0
            && let Some(i) = d.crack.take()
        {
            fx.shapes.get_mut(self.cracks[i]).visible = false;
        }
        for s in &d.lips {
            if let Some(st) = s.h.and_then(|h| fx.spikes.get_mut(h))
                && st.seed == s.seed
            {
                st.heat = 0.45 * d.heat;
            }
        }
        // the floor stays hot along the crack while it's open
        d.heat_t -= dt;
        if d.heat_t <= 0.0 && d.heat > 0.05 {
            d.heat_t = 0.3;
            splat(fx, d.a.x, d.a.z, 0.3, Pattern::Line, 0.0, 0.12 * d.heat, 0.05, (c.seed % 97) as f32, d.b.x, d.b.z, p.width * 1.4);
        }
        // vents: steam puffs, magma spurts
        let on = d.heat * (1.0 - cl);
        for k in 0..VENTS {
            d.vents[k].next -= dt;
            if d.vents[k].next > 0.0 || on < 0.05 {
                continue;
            }
            d.vents[k].next = 0.35 + fx.rand() * 0.9;
            let u = d.vents[k].u;
            let e = self.edge_at(d, u, d.close);
            let at = (d.a + d.t * u + d.n * e.c).with_y(0.08);
            let axis = Vec3::new((fx.rand() - 0.5) * 0.3, 1.0, (fx.rand() - 0.5) * 0.3);
            let (r1, r2, r3) = (fx.rand(), fx.rand(), fx.rand());
            let n = d.n;
            let em = d.em.as_mut().unwrap();
            em.vent_steam.pos = at;
            em.vent_steam.axis = axis;
            em.vent_steam.size_scale = 1.0 + 0.5 * on;
            fx.pool.burst(&em.vent_steam, 14.0 * p.steam * on);
            if r1 < 0.45 {
                em.vent_spatter.pos = at;
                em.vent_spatter.axis = axis;
                fx.pool.burst(&em.vent_spatter, 26.0 * p.debris * on);
                if r2 < 0.5 {
                    em.vent_magma.pos = at;
                    em.vent_magma.axis = Vec3::Y + n * if r3 < 0.5 { -0.9 } else { 0.9 };
                    fx.pool.burst(&em.vent_magma, 3.0 * p.debris);
                }
            }
        }
        // the curtain of fire: fountains along the whole cut, strongest just after the split
        let fz = smooth(te / 0.1) * (1.0 - smooth((te - 0.5) / 1.5)) * (1.0 - cl);
        let (dl, offs) = (d.l, d.offs);
        if fz > 0.01 {
            for k in 0..4 {
                let kf = k as f32;
                let pulse = 0.5 + 0.5 * (c.age * (5.3 + 1.7 * kf) + kf * 2.1 + offs * 20.0).sin() * (c.age * (2.9 + 0.8 * kf) + kf).sin();
                let u0 = dl * (0.06 + 0.22 * kf);
                let u1 = u0 + dl * 0.22;
                let a = (d.a + d.t * u0 + d.n * self.edge_at(d, u0, 1.0).c).with_y(0.05);
                let b = (d.a + d.t * u1 + d.n * self.edge_at(d, u1, 1.0).c).with_y(0.05);
                let em = d.em.as_mut().unwrap();
                let e = &mut em.fountain_seg;
                e.pos = a;
                e.end = b;
                e.vel = Vec3::new(0.0, (3.2 + 4.2 * pulse) * fz.sqrt() * (0.8 + 0.4 * p.intensity), 0.0);
                fx.pool.rate(e, 520.0 * p.debris * fz * (0.5 + 0.5 * pulse), dt);
                e.vel.y *= 0.3;
                fx.pool.rate(e, 260.0 * p.debris * fz, dt);
            }
            let (a, b) = ((d.a + d.t * 0.4).with_y(0.9), (d.b - d.t * 0.4).with_y(0.9));
            let em = d.em.as_mut().unwrap();
            em.gas_line.pos = a;
            em.gas_line.end = b;
            em.gas_line.vel = Vec3::new(0.0, 2.2, 0.0);
            fx.pool.rate(&mut em.gas_line, 70.0 * p.steam * fz, dt);
        }
        // a steady breath of steam, embers and heat haze along the whole cut
        if on > 0.02 {
            let cut = |y: f32| ((d.a + d.t * 0.4).with_y(y), (d.b - d.t * 0.4).with_y(y));
            let ((a6, b6), (a35, b35)) = (cut(0.06), cut(0.35));
            let em = d.em.as_mut().unwrap();
            for (e, n, vy, a, b) in [(&mut em.steam_line, 26.0 * p.steam * on, 1.4, a6, b6), (&mut em.ember_line, 90.0 * on, 1.6, a6, b6)] {
                e.pos = a;
                e.end = b;
                e.vel = Vec3::new(0.0, vy, 0.0);
                fx.pool.rate(e, n, dt);
            }
            if p.haze > 0.0 {
                em.haze_line.pos = a35;
                em.haze_line.end = b35;
                em.haze_line.vel = Vec3::new(0.0, 0.8, 0.0);
                fx.pool.rate(&mut em.haze_line, 70.0 * p.haze * on, dt);
            }
        }
        // forces: the pressure shell expands and goes; the thermal follows the heat
        if let Some(f) = d.shock {
            d.shock_t += dt;
            let mid = (d.a + d.t * (d.l * 0.5)).with_y(0.4);
            fx.pool.set_force(f, Force::Shell { pos: mid, radius: 0.5 + 9.0 * (d.shock_t / 0.7).min(1.0).powf(0.6), width: 1.5, strength: 28.0 * (1.0 - d.shock_t / 0.7) });
            if d.shock_t > 0.7 {
                fx.pool.remove_force(f);
                d.shock = None;
            }
        }
        for k in 0..2 {
            if let Some(f) = d.up[k] {
                let pos = (d.a + d.t * (d.l * (0.25 + 0.5 * k as f32))).with_y(-0.3);
                fx.pool.set_force(f, Force::Push { pos, dir: Vec3::Y, speed: 2.6, radius: d.l * 0.27 + 0.4, length: 4.5, grip: 0.9 * on });
            }
        }
        // targets standing on it keep burning
        if on > 0.3 {
            let hits: Vec<Entity> = fx.targets.iter().filter(|t| line_dist(d, t.pos) < p.width + 0.45).map(|t| t.entity).collect();
            for e in hits {
                fx.mark(e, |s| s.burn = s.burn.max(0.7 * on));
            }
        }
        if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            l.intensity = (l.intensity * (-dt / 0.25).exp()).max(3.5 * p.intensity * on * flick);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_spans_and_repeats() {
        let p = profile();
        assert_eq!(p.len(), PROFILE_N * 4);
        for ch in 0..4 {
            let v: Vec<u8> = p.iter().skip(ch).step_by(4).copied().collect();
            let (lo, hi) = (*v.iter().min().unwrap(), *v.iter().max().unwrap());
            assert!(hi - lo > 100, "channel {ch} spans {lo}..{hi}");
        }
        assert_eq!(profile(), p, "the same every time");
    }
}
