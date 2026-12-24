//! Acid: Toxic Bloom and Corrosion Cloud, after Ultra Elements' acid.js (matched there against
//! film acid eating through a deck and the Jack Rabbit II chlorine trials).
//!
//! - Toxic Bloom: a lobbed blob of glowing acid (a metaball blob) splashes onto the target: beads
//!   slap the floor and flatten, some cling to the target and ooze down it. The liquid then stands
//!   on the floor (the ground field's acid, drawn as a refracting pool with froth and veins), froth
//!   domes cluster on it and pop into spits and vapour, pale heavy vapour rolls out along the
//!   floor, white fumes rise where it reacts.
//! - Corrosion Cloud: the blob bursts into a dense gas over the target (the gas-grid fluid, its soot
//!   channel used as a heavy gas that carries no heat) that slumps and runs out along the floor as
//!   a low pale carpet, raining acid. Without a free fluid: a raymarched cloud.

use std::sync::Mutex;

use bevy::asset::RenderAssetUsages;
use bevy::asset::embedded_asset;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::fluid::{FluidAcquire, FluidId, FluidSource};
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::volumes::{VolumeDesc, VolumeId, VolumeShape};
use z3d_engine::vfx::{Emitter, Force, FxBlend, MetaballPreset, ShapeDesc, ShapeId, Shape};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const FROTH_SHADER: &str = "embedded://z3d_pack_elements/spells/acid_froth.wesl";
const POOL_SHADER: &str = "embedded://z3d_pack_elements/spells/acid_pool.wesl";
const N_BUB: usize = 768;
const POP: f32 = 0.08;
const SURF: f32 = 0.011;
const MAX_POOLS: usize = 3;

/// The corrosion cloud's medium when no fluid is free (the original's CLOUD_GLSL).
const CLOUD: &str = r#"
fn volume_sample(pw: vec3<f32>, pl: vec3<f32>) -> VolumeSample {
    let c = param(0);
    let age = c.y;
    let rr = length(pl.xz);
    let slump = param(1).x;
    let ang = age * (0.12 + 0.2 * (1.0 - rr));
    let ca = cos(ang);
    let sa = sin(ang);
    var q = vec3<f32>(ca * pl.x - sa * pl.z, pl.y, sa * pl.x + ca * pl.z) * param(4).xyz;
    q.y += age * 0.16;
    q = q * 0.3 + c.w;
    let nc = noise3v(q);
    let nv = noise3v(q * 2.3 + vec3<f32>(0.37, age * 0.02, 0.0));
    let n = nc.r * 0.7 + nv.r * 0.3;
    var ky = 0.9 - 0.15 * slump;
    if (pl.y > 0.0) {
        ky = 1.15 + 0.45 * slump;
    }
    let body = 1.0 - length(pl * vec3<f32>(1.0, ky, 1.0));
    let lobes = (1.0 - smoothstep(-0.6, 0.1, pl.y)) * (nc.g - 0.5) * 0.9;
    let d = body + (n - 0.5) * 1.2 + (nv.g - 0.5) * 0.35 + lobes;
    let sigma = smoothstep(0.0, 0.3, d) * 1.5 * c.z * (1.0 - smoothstep(0.55, 1.0, length(pl)));
    let core = smoothstep(0.12, 0.7, d);
    let pocket = smoothstep(0.52, 0.85, nv.r) * 4.0;
    let pulse = 0.6 + 0.4 * sin(age * 1.7 + n * 11.0);
    return VolumeSample(sigma, param(3).xyz, param(2).xyz * c.x * (core * core * (0.01 + 0.2 * pocket) * pulse) * sigma);
}
"#;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "acid_froth.wesl");
    embedded_asset!(app, "acid_pool.wesl");
}

fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

fn v3(c: LinearRgba) -> Vec3 {
    Vec3::new(c.red, c.green, c.blue)
}

fn rgba(v: Vec3) -> LinearRgba {
    LinearRgba::rgb(v.x, v.y, v.z)
}

/// The emitters (each cast works on its own copy, which keeps its rates' fractions).
#[derive(Clone)]
struct Emitters {
    drip: Emitter,
    splash: Emitter,
    rain: Emitter,
    run: Emitter,
    sizzle: Emitter,
    spit: Emitter,
    pop: Emitter,
    mote: Emitter,
    fog: Emitter,
    miasma: Emitter,
    vapor: Emitter,
    steam: Emitter,
    puff: Emitter,
    cloud: Emitter,
    sink: Emitter,
    glow: Emitter,
}

/// The froth domes and colours every cast shares.
struct Shared {
    b: Vec<[Vec4; 3]>,
    ring: usize,
    until: f32,
    dirty: bool,
    last: f32,
    pops: Emitter,
    puffs: Emitter,
    glow: Vec3,
    hot: Vec3,
    synced: String,
}

pub struct Kit {
    e: Emitters,
    kinds: [u16; 6],
    froth: ShapeId,
    pools: Vec<ShapeId>,
    clouds: Vec<VolumeId>,
    shared: Mutex<Shared>,
}

#[derive(Default)]
pub struct Cast {
    e: Option<Emitters>,
    orb: Option<usize>,
    light: Option<usize>,
    vortex: Option<usize>,
    cloud: Option<usize>,
    gas: Option<FluidId>,
    pool: Option<usize>,
    blob: Vec<f32>,
    splash_t: f32,
    splash_fall: bool,
    next_splat: f32,
    froth: f32,
    cloud_seed: f32,
}

fn froth_mesh(b: &[[Vec4; 3]]) -> Mesh {
    let n = b.len();
    let mut pos = Vec::with_capacity(n * 4);
    let mut uv = Vec::with_capacity(n * 4);
    let mut a0 = Vec::with_capacity(n * 4);
    let mut a1 = Vec::with_capacity(n * 4);
    let mut a2 = Vec::with_capacity(n * 4);
    let mut idx = Vec::with_capacity(n * 6);
    for (i, d) in b.iter().enumerate() {
        for c in [[-1.0f32, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
            pos.push([c[0], c[1], 0.0]);
            uv.push(c);
            a0.push(d[0].to_array());
            a1.push(d[1].to_array());
            a2.push(d[2].to_array());
        }
        let o = (i * 4) as u32;
        idx.extend_from_slice(&[o, o + 1, o + 2, o, o + 2, o + 3]);
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_attribute(ATTRIBUTE_FX[0], a0);
    m.insert_attribute(ATTRIBUTE_FX[1], a1);
    m.insert_attribute(ATTRIBUTE_FX[2], a2);
    m.insert_indices(Indices::U32(idx));
    m
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let kind = |name: &str| fx.pool.kind(&format!("acid.{name}")).unwrap_or(0);
    let em = |k: &str, shape: Shape, radius: f32, spread: f32, radial: f32| Emitter::new(kind(k), shape, radius, spread, radial);
    let mut vapor = em("fume", Shape::Sphere, 0.25, 0.4, 0.0);
    vapor.size_scale = 0.7;
    vapor.life_scale = 0.6;
    let mut puff = em("fume", Shape::Sphere, 0.02, 0.15, 0.0);
    puff.size_scale = 0.35;
    puff.life_scale = 0.6;
    let mut cloud = em("fog", Shape::Sphere, 2.2, 0.3, 0.0);
    cloud.life_scale = 0.6;
    let e = Emitters {
        drip: em("drip", Shape::Sphere, 0.22, 0.3, 0.0),
        splash: em("drip", Shape::Sphere, 0.3, 1.5, 3.2),
        rain: em("drip", Shape::Disk, 2.0, 0.15, 0.0),
        run: em("drip", Shape::Ring, 0.3, 0.05, 0.0),
        sizzle: em("sizzle", Shape::Disk, 1.6, 1.2, 0.0),
        spit: em("sizzle", Shape::Ring, 0.36, 0.9, 0.0),
        pop: em("sizzle", Shape::Sphere, 0.02, 0.7, 0.0),
        mote: em("bead", Shape::Shell, 1.1, 0.15, -2.2),
        fog: em("fog", Shape::Disk, 0.6, 0.6, 3.6),
        miasma: em("miasma", Shape::Disk, 0.8, 0.5, 2.4),
        vapor,
        steam: em("fume", Shape::Ring, 0.32, 0.25, 0.0),
        puff,
        cloud,
        sink: em("fog", Shape::Disk, 1.8, 0.3, 0.0),
        glow: em("miasma", Shape::Sphere, 1.6, 0.3, 0.0),
    };
    let b = vec![[Vec4::ZERO; 3]; N_BUB];
    let mut desc = ShapeDesc::new("Acid froth", froth_mesh(&b), FROTH_SHADER, FxBlend::Premultiplied);
    desc.vertex = Some(FROTH_SHADER.to_string());
    let froth = fx.shapes.add(desc);
    let pools = (0..MAX_POOLS)
        .map(|i| {
            let mut d = ShapeDesc::new(format!("Acid pool {i}"), Plane3d::default().mesh().size(2.0, 2.0).build(), POOL_SHADER, FxBlend::Refract);
            d.double_sided = false;
            d.depth_bias = -1.0;
            fx.shapes.add(d)
        })
        .collect();
    let clouds = (0..2)
        .map(|_| {
            let mut d = VolumeDesc::new("Acid cloud", VolumeShape::Sphere, CLOUD);
            d.max_steps = 12;
            let id = fx.volumes.add(d);
            let v = fx.volumes.get_mut(id);
            v.g = 0.35;
            v.ambient = 1.1;
            v.sun = 1.0;
            id
        })
        .collect();
    Kit {
        kinds: [kind("drip"), kind("sizzle"), kind("bead"), kind("miasma"), kind("fog"), kind("fume")],
        shared: Mutex::new(Shared { b, ring: 0, until: -1.0, dirty: false, last: -1.0, pops: e.pop.clone(), puffs: e.puff.clone(), glow: Vec3::ONE, hot: Vec3::ONE, synced: String::new() }),
        e,
        froth,
        pools,
        clouds,
    }
}

/// The settings, read from the file (with the cast's preset).
struct P {
    size: f32,
    speed: f32,
    glow: f32,
    drips: f32,
    fog: f32,
    bubbles: f32,
    iridescence: f32,
    corrosion: f32,
    cloud_time: f32,
    color: LinearRgba,
    fog_color: LinearRgba,
    cloud_color: LinearRgba,
    key: String,
}

impl P {
    fn read(s: &toml::Table) -> P {
        let key = format!("{:?}{:?}", s.get("color"), s.get("fog_color"));
        P {
            size: number(s, "size", 1.0),
            speed: number(s, "speed", 10.0),
            glow: number(s, "glow", 1.0),
            drips: number(s, "drips", 1.0),
            fog: number(s, "fog", 1.0),
            bubbles: number(s, "bubbles", 1.0),
            iridescence: number(s, "iridescence", 0.35),
            corrosion: number(s, "corrosion", 1.0),
            cloud_time: number(s, "cloud_time", 8.0),
            color: colour(s, "color", "#7cff2a"),
            fog_color: colour(s, "fog_color", "#bfd895"),
            cloud_color: colour(s, "cloud_color", "#bfe08a"),
            key,
        }
    }
}

impl Kit {
    /// Particle colours follow the settings (texels only).
    fn sync_colors(&self, fx: &mut Fx, p: &P) {
        let mut sh = self.shared.lock().unwrap();
        sh.glow = v3(p.color);
        sh.hot = sh.glow.lerp(Vec3::new(1.0, 1.0, 0.72), 0.45);
        if sh.synced == p.key {
            return;
        }
        sh.synced = p.key.clone();
        let g = sh.glow;
        let fogc = v3(p.fog_color);
        let [drip, sizzle, bead, miasma, fog, fume] = self.kinds;
        fx.pool.set_colors(drip, rgba(g.lerp(Vec3::ONE, 0.3)), rgba(g * 0.3));
        fx.pool.set_colors(sizzle, rgba(g.lerp(Vec3::ONE, 0.7)), rgba(g));
        fx.pool.set_colors(bead, rgba(g.lerp(Vec3::ONE, 0.7)), rgba(g));
        let m = fogc.lerp(g, 0.2);
        fx.pool.set_colors(miasma, rgba(m), rgba(m * 0.55));
        fx.pool.set_colors(fog, rgba(fogc), rgba(fogc * 0.6));
        fx.pool.set_colors(fume, rgba(fogc.lerp(Vec3::ONE, 0.7)), rgba(fogc.lerp(Vec3::ONE, 0.25) * 0.85));
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_bubble(&self, sh: &mut Shared, fx: &mut Fx, x: f32, z: f32, r: f32, life: f32, delay: f32, drift: f32) {
        let i = sh.ring % N_BUB;
        sh.ring += 1;
        let a = fx.rand() * std::f32::consts::TAU;
        let now = fx.time;
        sh.b[i] = [Vec4::new(x, SURF, z, now + delay), Vec4::new(r, life, 0.0, fx.rand()), Vec4::new(a.cos() * drift, a.sin() * drift, r * (0.1 + 0.3 * fx.rand()), 2.0 + 4.0 * fx.rand())];
        sh.until = sh.until.max(now + delay + life + POP);
        sh.dirty = true;
    }

    /// A clump of froth round (x, z): mixed sizes, mostly small, a few big boil domes.
    #[allow(clippy::too_many_arguments)]
    fn froth(&self, fx: &mut Fx, x: f32, z: f32, spread: f32, n: f32, big: f32, delay: f32) {
        let mut sh = self.shared.lock().unwrap();
        let n = (n + fx.rand()).floor() as usize;
        for _ in 0..n {
            let a = fx.rand() * std::f32::consts::TAU;
            let d = fx.rand().sqrt() * spread;
            let u = fx.rand();
            let boil = fx.rand() < big;
            let r = if boil { 0.02 + 0.035 * fx.rand() } else { 0.004 + 0.016 * u * u };
            let life = if boil { 0.25 + 0.4 * fx.rand() } else { 0.4 + 1.5 * fx.rand() };
            let (dl, dr) = (delay * fx.rand(), 0.005 + 0.025 * fx.rand());
            self.spawn_bubble(&mut sh, fx, x + a.cos() * d, z + a.sin() * d, r, life, dl, dr);
        }
    }

    /// The froth domes: their shape, pops (spits and a wisp off the big ones), once a frame.
    fn tick(&self, fx: &mut Fx, p: &P) {
        let mut sh = self.shared.lock().unwrap();
        let now = fx.time;
        if sh.last == now {
            return;
        }
        let prev = if sh.last < 0.0 || sh.last > now { now } else { sh.last };
        sh.last = now;
        let shape = fx.shapes.get_mut(self.froth);
        if sh.until < now - 0.5 {
            shape.visible = false;
            return;
        }
        shape.visible = true;
        shape.params[0] = (sh.glow * 0.35 * p.glow).extend(1.0);
        shape.params[1] = (sh.hot * p.glow).extend(p.iridescence);
        if sh.dirty {
            shape.set_mesh(froth_mesh(&sh.b));
            sh.dirty = false;
        }
        let mut pops = 0;
        for i in 0..N_BUB {
            if pops >= 4 {
                break;
            }
            let [b0, b1, b2] = sh.b[i];
            let life = b1.y;
            let tau = now - b0.w;
            if life <= 0.0 || tau < life || prev - b0.w >= life {
                continue;
            }
            let r = b1.x;
            if r < 0.006 && fx.rand() < 0.7 {
                continue;
            }
            let ph = b1.w * std::f32::consts::TAU;
            let at = Vec3::new(b0.x + b2.x * life + b2.z * (b2.w * life + ph).sin(), b0.y, b0.z + b2.y * life + b2.z * (b2.w * 0.83 * life + b1.w * 11.0).cos());
            let sh = &mut *sh;
            sh.pops.pos = at;
            sh.pops.radius = r;
            sh.pops.vel = Vec3::new(0.0, 0.8 + 30.0 * r, 0.0);
            fx.pool.burst(&sh.pops, 1.0 + r * 140.0);
            if r > 0.014 {
                sh.puffs.pos = at;
                sh.puffs.size_scale = 0.25 + 6.0 * r;
                fx.pool.burst(&sh.puffs, 1.0);
            }
            pops += 1;
        }
    }

    fn pool_acquire(&self, fx: &mut Fx, x: f32, z: f32, r: f32, seed: u32) -> Option<usize> {
        for (i, id) in self.pools.iter().enumerate() {
            let s = fx.shapes.get_mut(*id);
            if s.visible {
                continue;
            }
            s.visible = true;
            s.transform = Transform::from_xyz(x, 0.005, z).with_scale(Vec3::new(r, 1.0, r));
            s.params[0] = Vec4::new(x, z, r, 0.0);
            s.params[1] = Vec4::new(0.0, 0.0, 0.0, (seed % 97) as f32 * 0.0731);
            return Some(i);
        }
        None
    }

    fn pool_style(&self, fx: &mut Fx, i: usize, p: &P, liquid: f32, react: f32) {
        let (glow, hot) = {
            let sh = self.shared.lock().unwrap();
            (sh.glow, sh.hot)
        };
        let rect = fx.ground.rect();
        let n = fx.ground.resolution() as f32;
        let texture = fx.ground.texture().cloned();
        let stone = fx.ground.stone().cloned();
        let mut contact = [Vec4::ZERO; 4];
        for (k, t) in fx.targets.iter().take(4).enumerate() {
            contact[k] = Vec4::new(t.pos.x, t.pos.z, 0.35, 1.0);
        }
        let s = fx.shapes.get_mut(self.pools[i]);
        s.params[0].w = liquid;
        s.params[1].x = react;
        s.params[1].z = p.corrosion;
        s.params[2] = (glow * 1.1 * p.glow).extend(0.0);
        s.params[3] = (hot * 1.4 * p.glow).extend(0.0);
        let a = |c: f32| 6.0 + 30.0 * (1.0 - c).max(0.0).powf(1.5);
        s.params[4] = Vec4::new(a(glow.x), a(glow.y), a(glow.z), 0.0);
        s.params[5] = rect;
        s.params[6] = Vec4::new(n, 0.0, 0.0, 0.0);
        s.params[7..11].copy_from_slice(&contact);
        s.texture = texture;
        s.texture2 = stone;
    }

    fn pool_release(&self, fx: &mut Fx, i: Option<usize>) {
        if let Some(i) = i {
            fx.shapes.get_mut(self.pools[i]).visible = false;
        }
    }

    fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, acid: f32, pattern: Pattern, seed: f32) {
        fx.ground.splat(Splat { x, z, radius, acid, pattern, seed, ..default() });
    }
}

// === the liquid body (charge, flight, splash), a metaball blob ===================================

fn blob_style(fx: &mut Fx, orb: Option<usize>, glow: Vec3, hot: Vec3, p: &P) {
    let Some(h) = orb.and_then(|i| fx.metaballs.get_mut(i)) else { return };
    h.emission = glow.lerp(hot, 0.3) * 4.5 * p.glow;
    h.scatter_color = glow * 0.05;
    let a = |c: f32| 2.5 + 25.0 * (1.0 - c).max(0.0).powi(2);
    h.absorption = Vec3::new(a(glow.x), a(glow.y), a(glow.z));
    h.wobble = 0.03;
    h.turbidity = 14.0;
    h.bubbles = 0.5;
}

/// The gathering or flying blob: a core, four churning satellites, a teardrop tail and a drop
/// tearing off it (no velocity while it gathers).
fn blob_shape(fx: &mut Fx, orb: Option<usize>, pos: Vec3, r: f32, t: f32, vel: Option<Vec3>, spiral: f32) {
    let Some(h) = orb.and_then(|i| fx.metaballs.get_mut(i)) else { return };
    h.set(0, pos, r * 0.3 * (1.0 + 0.07 * (t * 7.3).sin()));
    for i in 1..=4 {
        let fi = i as f32;
        let a = t * (1.9 + fi * 0.37) + fi * 2.4;
        let b = t * 1.3 + fi * 1.7;
        let d = r * (0.19 + 0.05 * (t * 3.1 + fi).sin()) + spiral;
        h.set(i, pos + Vec3::new(d * a.cos() * b.cos(), d * b.sin(), d * a.sin() * b.cos()), r * (0.15 + 0.04 * (t * 4.7 + fi * 2.1).sin()));
    }
    let Some(vel) = vel else {
        h.count = 5;
        return;
    };
    let dir = vel.normalize_or_zero();
    for j in 0..2 {
        let back = r * (0.3 + 0.18 * j as f32);
        h.set(5 + j, pos - dir * back - Vec3::Y * 0.03 * j as f32, r * (0.17 - 0.06 * j as f32));
    }
    let u = (t * 1.7) % 1.0;
    let back = r * (0.42 + 0.9 * u);
    h.set(7, pos - dir * back - Vec3::Y * 0.5 * u * u * r, r * 0.1 * (1.0 - u * u));
    h.count = 8;
}

/// Impact: the blob breaks into 8 (fall: they slap the floor and flatten into beads, the ones
/// that hit the target cling and ooze down it; burst: they blow outward and thin out).
fn blob_splash(fx: &mut Fx, d: &mut Cast, pos: Vec3, size: f32, fall: bool) {
    d.blob.resize(64, 0.0);
    for i in 0..8 {
        let o = i * 8;
        let a = fx.rand() * std::f32::consts::TAU;
        let sp = if i == 0 {
            0.3
        } else if fall {
            1.2 + 2.4 * fx.rand()
        } else {
            2.5 + 2.0 * fx.rand()
        };
        let up = if i == 0 {
            -0.5
        } else if fall {
            0.4 + 1.8 * fx.rand()
        } else {
            (fx.rand() - 0.3) * 3.0
        };
        let r0 = size * if i == 0 { 0.26 } else { 0.07 + 0.08 * fx.rand() };
        d.blob[o..o + 8].copy_from_slice(&[pos.x, pos.y, pos.z, a.cos() * sp, up, a.sin() * sp, r0, 0.0]);
    }
    d.splash_t = 0.0;
    d.splash_fall = fall;
    if let Some(h) = d.orb.and_then(|i| fx.metaballs.get_mut(i)) {
        h.bubbles = 0.15;
    }
}

fn blob_update(fx: &mut Fx, d: &mut Cast, dt: f32, target: Option<(Vec3, f32)>) {
    d.splash_t += dt;
    let dur = if d.splash_fall { 1.8 } else { 0.45 };
    let u = d.splash_t / dur;
    if u >= 1.0 || d.orb.is_none() {
        blob_release(fx, d);
        return;
    }
    let b = &mut d.blob;
    let mut spheres = [Vec4::ZERO; 8];
    for (i, s) in spheres.iter_mut().enumerate() {
        let o = i * 8;
        if d.splash_fall {
            b[o + 4] -= 9.81 * dt;
        } else {
            b[o + 3] *= 0.9;
            b[o + 4] *= 0.9;
            b[o + 5] *= 0.9;
        }
        b[o] += b[o + 3] * dt;
        b[o + 1] += b[o + 4] * dt;
        b[o + 2] += b[o + 5] * dt;
        let r = if d.splash_fall { b[o + 6] * (1.0 - sstep(0.3, 1.0, u)).powf(0.7) } else { b[o + 6] * (1.0 - u).powf(0.6) };
        if let (true, Some((base, top))) = (d.splash_fall, target) {
            let (dx, dz) = (b[o] - base.x, b[o + 2] - base.z);
            let dist = (dx * dx + dz * dz).sqrt();
            let lim = 0.3 + r * 0.35;
            if dist < lim && b[o + 1] > base.y + 0.25 && b[o + 1] < top - 0.1 {
                let k = lim / dist.max(1e-3);
                b[o] = base.x + dx * k;
                b[o + 2] = base.z + dz * k;
                b[o + 3] = 0.0;
                b[o + 5] = 0.0;
                b[o + 4] = b[o + 4].max(-0.35);
            }
        }
        let fy = -0.45 * r;
        if d.splash_fall && b[o + 1] < fy {
            b[o + 1] = fy;
            b[o + 4] = 0.0;
            let f = (-dt * 6.0).exp();
            b[o + 3] *= f;
            b[o + 5] *= f;
        }
        *s = Vec4::new(b[o], b[o + 1], b[o + 2], r);
    }
    if let Some(h) = d.orb.and_then(|i| fx.metaballs.get_mut(i)) {
        h.spheres[..8].copy_from_slice(&spheres);
        h.count = 8;
    }
}

fn blob_release(fx: &mut Fx, d: &mut Cast) {
    if let Some(i) = d.orb.take() {
        fx.metaballs.release(i);
    }
    d.splash_t = -1.0;
}

// ================================================================================================

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut z3d_engine::vfx::EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

fn dissolve_near(fx: &mut Fx, x: f32, z: f32, r: f32, base: f32, add: f32) {
    let hits: Vec<(Entity, f32)> = fx.targets.iter().map(|t| (t.entity, Vec2::new(t.pos.x - x, t.pos.z - z).length())).filter(|(_, d)| *d < r).collect();
    for (e, dist) in hits {
        fx.mark(e, |s| s.dissolve = s.dissolve.max(base * (1.0 - dist / r) + add));
    }
}

/// A target being eaten: acid running off it, white fumes off its body, spits round its foot.
fn eat_target(fx: &mut Fx, e: &mut Emitters, base: Vec3, top: f32, k: f32, p: &P, dt: f32) {
    let j = (fx.rand() * 6.0).floor();
    let a = base.x * 1.7 + base.z * 2.3 + j * 2.1;
    let h = (top - base.y).max(0.5);
    e.run.pos = if j < 4.0 { Vec3::new(base.x + a.cos() * 0.27, base.y + 0.43 * h, base.z + a.sin() * 0.22) } else { Vec3::new(base.x + if j == 4.0 { -0.38 } else { 0.38 }, base.y + 0.68 * h, base.z) };
    e.run.radius = 0.01;
    e.run.vel = Vec3::new(0.0, -0.1, 0.0);
    fx.pool.rate(&mut e.run, 14.0 * k * p.drips, dt);
    e.steam.pos = Vec3::new(base.x, base.y + 0.15 + 0.72 * h * fx.rand(), base.z);
    e.steam.radius = 0.32;
    e.steam.vel = Vec3::new(0.0, 0.25, 0.0);
    e.steam.size_scale = 0.7;
    fx.pool.rate(&mut e.steam, 45.0 * k * p.fog, dt);
    e.spit.pos = Vec3::new(base.x, 0.03, base.z);
    e.spit.radius = 0.38;
    e.spit.vel = Vec3::new(0.0, 1.4, 0.0);
    fx.pool.rate(&mut e.spit, 90.0 * k * p.glow, dt);
}

fn shake(fx: &mut Fx, amount: f32) {
    if !fx.reduced {
        fx.shake += amount;
    }
}

fn flash(fx: &mut Fx, amount: f32) {
    let a = if fx.reduced { amount.min(0.15) } else { amount };
    fx.flash.add(a);
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let p = P::read(s);
        let cloud = c.form == "Corrosion Cloud";
        match phase {
            CastPhase::Charge => {
                self.sync_colors(fx, &p);
                *d = Cast { e: Some(self.e.clone()), splash_t: -1.0, blob: vec![0.0; 64], ..default() };
                if cloud {
                    c.durations.linger = p.cloud_time;
                }
                d.orb = fx.metaballs.acquire(MetaballPreset::Acid);
                let (g, h) = {
                    let sh = self.shared.lock().unwrap();
                    (sh.glow, sh.hot)
                };
                blob_style(fx, d.orb, g, h, &p);
                d.light = fx.lights.acquire();
                if let Some(l) = light(fx, d.light) {
                    l.range = 7.0;
                    l.intensity = 0.0;
                    l.color = rgba(g);
                    l.shadows = true;
                }
            }
            CastPhase::Release => shake(fx, 0.08),
            CastPhase::Travel => {
                let dist = Vec2::new(c.to.x - c.pos.x, c.to.z - c.pos.z).length();
                let t = (dist / p.speed.max(1.0)).max(0.35);
                c.vel = (c.to - c.pos) / t;
                c.vel.y += 0.5 * 9.81 * t;
            }
            CastPhase::Impact => {
                if d.orb.is_some() {
                    blob_splash(fx, d, c.pos, p.size, !cloud);
                }
                if cloud {
                    self.bloom_cloud(fx, c, d, &p);
                } else {
                    self.bloom(fx, c, d, &p);
                }
            }
            CastPhase::Done => {
                blob_release(fx, d);
                if let Some(i) = d.light.take() {
                    fx.lights.release(i);
                }
                if let Some(i) = d.vortex.take() {
                    fx.pool.remove_force(i);
                }
                if let Some(i) = d.cloud.take() {
                    fx.volumes.get_mut(self.clouds[i]).visible = false;
                }
                if let Some(g) = d.gas.take() {
                    fx.fluid.release(g);
                }
                self.pool_release(fx, d.pool.take());
            }
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let p = P::read(s);
        self.tick(fx, &p);
        let cloud = c.form == "Corrosion Cloud";
        let flick = 0.85 + 0.15 * (c.age * 23.0 + c.seed as f32).sin() * (c.age * 9.1).sin();
        let Some(mut e) = d.e.take() else { return };
        let (glow, hot) = {
            let sh = self.shared.lock().unwrap();
            (sh.glow, sh.hot)
        };
        match c.phase {
            CastPhase::Charge => {
                let k = c.t / c.durations.charge;
                blob_style(fx, d.orb, glow, hot, &p);
                blob_shape(fx, d.orb, c.pos, p.size * (0.15 + 0.85 * (1.0 - (1.0 - k).powi(2))), c.age, None, (1.0 - k) * 0.5 * p.size);
                e.mote.pos = c.pos;
                fx.pool.rate(&mut e.mote, 260.0 * k * p.glow, dt);
                e.vapor.pos = c.pos;
                e.vapor.vel = Vec3::ZERO;
                e.vapor.radius = 0.3 * p.size;
                e.vapor.size_scale = 0.5 * p.size;
                fx.pool.rate(&mut e.vapor, 20.0 * k * p.fog, dt);
                let pos = c.pos;
                if let Some(l) = light(fx, d.light) {
                    l.pos = pos;
                    l.intensity = 6.0 * k * flick * p.glow;
                }
            }
            CastPhase::Travel => {
                blob_shape(fx, d.orb, c.pos, p.size, c.age, Some(c.vel), 0.0);
                e.drip.pos = c.pos;
                e.drip.vel = c.vel * 0.25;
                e.drip.radius = 0.22 * p.size;
                fx.pool.rate(&mut e.drip, 110.0 * p.drips, dt);
                e.vapor.pos = c.pos;
                e.vapor.vel = c.vel * 0.1;
                e.vapor.radius = 0.25 * p.size;
                e.vapor.size_scale = 0.7 * p.size;
                fx.pool.rate(&mut e.vapor, 60.0 * p.fog, dt);
                let pos = c.pos;
                if let Some(l) = light(fx, d.light) {
                    l.pos = pos;
                    l.intensity = 9.0 * flick * p.glow;
                }
            }
            _ => {
                if d.splash_t >= 0.0 {
                    let target = c.target.map(|i| (fx.targets[i].pos, fx.targets[i].top));
                    blob_update(fx, d, dt, target);
                }
                if cloud {
                    self.update_cloud(fx, c, d, &mut e, &p, dt, flick, glow, hot);
                } else {
                    self.update_pool(fx, c, d, &mut e, &p, dt, flick);
                }
            }
        }
        d.e = Some(e);
    }
}

impl Kit {
    fn bloom(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, p: &P) {
        let Some(e) = d.e.as_mut() else { return };
        let (pos, size) = (c.pos, p.size);
        e.splash.pos = pos;
        e.splash.vel = Vec3::new(0.0, 1.2, 0.0);
        e.splash.radius = 0.3 * size;
        fx.pool.burst(&e.splash, 180.0 * p.drips);
        e.sizzle.pos = pos.with_y(0.05);
        e.sizzle.radius = 0.9 * size;
        e.sizzle.vel = Vec3::new(0.0, 1.6, 0.0);
        fx.pool.burst(&e.sizzle, 160.0 * p.glow);
        e.fog.pos = pos.with_y(0.25);
        e.fog.radius = 0.8 * size;
        e.fog.radial = 4.2 * size;
        e.fog.size_scale = size;
        fx.pool.burst(&e.fog, 150.0 * p.fog);
        e.vapor.pos = pos.with_y(0.4);
        e.vapor.vel = Vec3::new(0.0, 0.8, 0.0);
        e.vapor.radius = 0.5 * size;
        e.vapor.size_scale = 1.2 * size;
        fx.pool.burst(&e.vapor, 50.0 * p.fog);
        e.miasma.pos = pos.with_y(0.2);
        e.miasma.radius = 0.7 * size;
        e.miasma.size_scale = 0.8 * size;
        fx.pool.burst(&e.miasma, 30.0 * p.fog);
        Self::splat(fx, pos.x, pos.z, 1.4 * size, 0.85 * p.corrosion, Pattern::Noise, (c.seed % 97) as f32);
        Self::splat(fx, pos.x, pos.z, 0.7 * size, 0.6 * p.corrosion, Pattern::Radial, (c.seed % 89) as f32);
        fx.shocks.spawn(Shock { pos: pos.with_y(0.05), radius0: 0.3, radius1: 3.2 * size, duration: 0.45, thickness: 0.5, distortion: 0.025, ground: true, intensity: 0.0, ..default() });
        d.pool = self.pool_acquire(fx, pos.x, pos.z, 3.4 * size, c.seed);
        for _ in 0..14 {
            let a = fx.rand() * std::f32::consts::TAU;
            let dist = 0.3 + 1.2 * fx.rand().sqrt() * size;
            self.froth(fx, pos.x + a.cos() * dist, pos.z + a.sin() * dist, 0.12, 9.0 * p.bubbles, 0.12, 0.5);
        }
        dissolve_near(fx, pos.x, pos.z, 2.6 * size, 0.45 * p.corrosion, 0.2 * p.corrosion);
        if let Some(t) = c.target {
            let e = fx.targets[t].entity;
            fx.mark(e, |s| s.dissolve = s.dissolve.max(0.6 * p.corrosion));
        }
        if let Some(l) = light(fx, d.light) {
            l.intensity = 12.0 * p.glow;
            l.range = 9.0 * size;
            l.pos = pos.with_y(pos.y.max(0.5));
        }
        flash(fx, 0.06 * p.glow);
        shake(fx, 0.25);
        if !fx.reduced {
            fx.punch.add(1.2, 0.06);
        }
        d.next_splat = 0.1;
    }

    /// The pool spreads for a second, rolls vapour out, then glows, froths and fumes while it
    /// eats; over the last seconds it soaks in.
    #[allow(clippy::too_many_arguments)]
    fn update_pool(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, e: &mut Emitters, p: &P, dt: f32, flick: f32) {
        let (size, pos) = (p.size, c.pos);
        let t = if c.phase == CastPhase::Impact { c.t } else { c.durations.impact + c.t };
        let left = c.durations.impact + c.durations.linger - t;
        let fade = clamp01(left / 2.5);
        let react = (0.25 + 0.75 * (-t / 2.2).exp()) * fade;
        if let Some(i) = d.pool {
            self.pool_style(fx, i, p, sstep(0.0, 0.35, t) * (0.35 + 0.65 * fade), react);
        }
        d.next_splat -= dt;
        if t < 1.3 && d.next_splat <= 0.0 {
            d.next_splat = 0.12;
            Self::splat(fx, pos.x, pos.z, (1.4 + 1.3 * t) * size, 0.13 * p.corrosion, Pattern::Noise, (c.seed as f32 + t * 37.0) % 97.0);
        }
        if t < 1.6 {
            let k = 1.0 - t / 1.6;
            e.fog.pos = pos.with_y(0.25);
            e.fog.radius = size;
            e.fog.radial = 2.4 * size;
            e.fog.size_scale = size;
            fx.pool.rate(&mut e.fog, 240.0 * p.fog * k, dt);
        }
        e.fog.pos = pos.with_y(0.15);
        e.fog.radius = 1.4 * size;
        e.fog.radial = 0.9 * size;
        e.fog.size_scale = 0.8 * size;
        fx.pool.rate(&mut e.fog, 30.0 * p.fog * fade, dt);
        e.vapor.pos = pos.with_y(0.05);
        e.vapor.vel = Vec3::new(0.0, 0.4, 0.0);
        e.vapor.radius = 1.1 * size;
        e.vapor.size_scale = 0.9 * size;
        fx.pool.rate(&mut e.vapor, 30.0 * p.fog * react, dt);
        d.froth += 34.0 * react * p.bubbles * dt;
        let target = c.target.map(|i| fx.targets[i].pos);
        while d.froth >= 1.0 {
            d.froth -= 1.0;
            let (x, z) = match target {
                Some(tp) if fx.rand() < 0.55 && Vec2::new(tp.x - pos.x, tp.z - pos.z).length() < 2.0 * size => {
                    let a = fx.rand() * std::f32::consts::TAU;
                    let r = 0.36 + 0.12 * fx.rand();
                    (tp.x + a.cos() * r, tp.z + a.sin() * r)
                }
                _ => {
                    let a = fx.rand() * std::f32::consts::TAU;
                    let r = 1.5 * size * fx.rand().sqrt();
                    (pos.x + a.cos() * r, pos.z + a.sin() * r)
                }
            };
            self.froth(fx, x, z, 0.08, 6.0, 0.08, 0.05);
        }
        let near: Vec<(Entity, Vec3, f32)> = fx.targets.iter().filter(|t| Vec2::new(t.pos.x - pos.x, t.pos.z - pos.z).length() <= 1.8 * size).map(|t| (t.entity, t.pos, t.top)).collect();
        for (ent, base, top) in near {
            if c.phase == CastPhase::Linger && left > 1.0 {
                let add = (0.08 + 0.05 * p.corrosion) * dt;
                fx.mark(ent, |s| s.dissolve = (s.dissolve + add).min(0.85));
            }
            eat_target(fx, e, base, top, react, p, dt);
        }
        if let Some(l) = light(fx, d.light) {
            let glow_t = 4.5 * flick * p.glow * (0.4 + 0.6 * react) * (left / 2.0).min(1.0);
            l.intensity = (l.intensity * (-dt / 0.25).exp()).max(glow_t);
            l.pos.y += (0.6 - l.pos.y) * (dt * 4.0).min(1.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn gas_src(fx: &mut Fx, g: FluidId, pos: Vec3, radius: f32, soot: f32, burst: bool, noise_scale: f32, seed: f32, vel: Vec3, radial: f32, coupling: f32) {
        fx.fluid.emit(g, &FluidSource { pos, radius, fuel: 0.0, temp: 0.0, soot, vel, radial, noise: 1.0, noise_scale, seed, coupling, burst });
    }

    fn bloom_cloud(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, p: &P) {
        let (size, to) = (p.size, c.to);
        d.cloud = None;
        let res = (fx.fluid.res as f32 * 1.3).round() as u32;
        d.gas = fx.fluid.acquire(FluidAcquire { size: Vec3::new(15.0 * size, 3.0 * size, 15.0 * size), res: Some(res), position: None });
        let glow = self.shared.lock().unwrap().glow;
        if let Some(g) = d.gas {
            let f = fx.fluid.get_mut(g);
            let h = f.h();
            f.position = Vec3::new(to.x, 0.5 * f.size().y - h, to.z);
            f.ignition = 10.0;
            f.burn_rate = 0.0;
            f.heat_per_fuel = 0.0;
            f.soot_yield = 0.0;
            f.expansion = 0.0;
            f.cooling = 1.6;
            f.radiative = 0.0;
            f.soot_decay = 0.03;
            f.fuel_decay = 2.0;
            f.buoyancy = 0.0;
            f.soot_weight = 6.0;
            f.vorticity = 6.0;
            f.damping = 0.04;
            f.force_coupling = 0.6;
            f.emission = 0.0;
            f.temperature = 2400.0;
            f.soot_density = 6.0;
            f.flame_density = 0.0;
            f.fuel_density = 0.0;
            f.g = 0.3;
            f.sun = 1.6;
            f.sky = 1.0;
            f.fire_light = 0.0;
            f.upres = 2.8;
            f.upres_scale = 2.2;
            f.edge_fade = 4.0;
            f.detail_freq = 0.3 / size;
            f.detail_erode = 0.12;
            f.detail_heat = 0.0;
            f.near_fade = 2.6 * size;
            f.empty_below = 0.05;
            f.step_scale = 1.4;
            f.detail_center = Vec3::new(to.x, 0.0, to.z);
            let mut sc = v3(p.cloud_color);
            sc.x *= 0.72;
            sc.z *= 1.25;
            f.soot_color = sc.lerp(Vec3::ONE, 0.25);
            f.chroma = 1.4;
            f.tint = glow;
            let sd = (c.seed % 97) as f32;
            Self::gas_src(fx, g, Vec3::new(to.x, 0.9 * size, to.z), 1.2 * size, 1.9, true, 1.8, sd, Vec3::new(0.0, -2.6, 0.0), 2.8, 6.0);
            for i in 0..5 {
                let fi = i as f32;
                let a = sd + fi * 1.2566 + 0.4 * (fi * 2.3 + sd).sin();
                let r = (0.95 + 0.25 * (fi * 1.7 + sd).sin()) * size;
                let (ca, sa) = (a.cos(), a.sin());
                let at = Vec3::new(to.x + ca * r, (0.45 + 0.2 * (fi * 2.9 + sd).sin()) * size, to.z + sa * r);
                Self::gas_src(fx, g, at, (0.65 + 0.2 * (fi * 1.3 + sd).cos()) * size, 1.7, true, 2.4, sd + fi * 3.1, Vec3::new(ca * 3.0, -1.6, sa * 3.0), 1.2, 6.0);
            }
        } else if let Some(e) = d.e.as_mut() {
            for (i, id) in self.clouds.iter().enumerate() {
                if !fx.volumes.get(*id).visible {
                    d.cloud = Some(i);
                    break;
                }
            }
            if let Some(i) = d.cloud {
                let v = fx.volumes.get_mut(self.clouds[i]);
                v.visible = true;
                d.cloud_seed = (c.seed % 97) as f32 * 0.173;
                v.params[0] = Vec4::new(0.0, 0.0, 0.0, d.cloud_seed);
                v.params[3] = v3(p.cloud_color).extend(0.0);
            }
            e.cloud.pos = Vec3::new(to.x, 1.6 * size, to.z);
            e.cloud.radius = 1.2 * size;
            e.cloud.size_scale = 1.4 * size;
            fx.pool.burst(&e.cloud, 120.0 * p.fog);
            e.miasma.pos = c.pos;
            e.miasma.radius = 0.6 * size;
            e.miasma.size_scale = size;
            fx.pool.burst(&e.miasma, 90.0 * p.fog);
        }
        d.vortex = Some(fx.pool.add_force(Force::Vortex { pos: Vec3::new(to.x, 0.0, to.z), axis: Vec3::Y, radius: 0.6 * size, circulation: 2.6 * size, lift: -0.1, inflow: 0.0, height: 4.0 * size }));
        d.pool = self.pool_acquire(fx, to.x, to.z, 3.6 * size, c.seed);
        if let Some(e) = d.e.as_mut() {
            e.sizzle.pos = c.pos;
            e.sizzle.radius = 0.4 * size;
            e.sizzle.vel = Vec3::new(0.0, 0.5, 0.0);
            fx.pool.burst(&e.sizzle, 160.0 * p.glow);
        }
        if let Some(l) = light(fx, d.light) {
            l.intensity = 3.0 * p.glow;
            l.range = 8.0 * size;
        }
        Self::splat(fx, to.x, to.z, 1.6 * size, 0.3 * p.corrosion, Pattern::Noise, (c.seed % 91) as f32);
        flash(fx, 0.05 * p.glow);
        shake(fx, 0.18);
        d.next_splat = 0.5;
    }

    #[allow(clippy::too_many_arguments)]
    fn update_cloud(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, e: &mut Emitters, p: &P, dt: f32, flick: f32, glow: Vec3, hot: Vec3) {
        let (size, to) = (p.size, c.to);
        let t = if c.phase == CastPhase::Impact { c.t } else { c.durations.impact + c.t };
        let total = c.durations.impact + c.durations.linger;
        let left = total - t;
        let grow = 1.0 - (-t * 2.2).exp();
        let fade = clamp01(left / 2.0);
        let sink = sstep(0.3, 0.85 * total, t);
        let gas = d.gas;
        let cy = size * (1.75 - 0.8 * sink);
        let r = if gas.is_some() { 4.6 } else { 2.5 } * size * (0.45 + 0.55 * grow) * (1.0 + 0.3 * sink);
        let hy = 1.25 * size * (0.5 + 0.5 * grow) * (1.0 - 0.3 * sink);
        let base = if gas.is_some() { 2.2 * size } else { cy - 0.65 * hy };
        if let Some(g) = gas {
            let seed = (c.seed % 97) as f32;
            let k = (1.0 - t / 1.1).max(0.0);
            if k > 0.0 {
                Self::gas_src(fx, g, Vec3::new(to.x, size, to.z), 1.1 * size, 3.2 * k * p.fog, false, 2.2, seed + t * 0.5, Vec3::new(0.0, -2.0, 0.0), 2.4, 1.5);
            }
            let k2 = sstep(0.3, 0.8, t) * clamp01((p.cloud_time - 3.5 - t) / 1.5);
            if k2 > 0.0 {
                Self::gas_src(fx, g, Vec3::new(to.x, 0.4 * size, to.z), 1.2 * size, 1.2 * k2 * p.fog, false, 1.4, seed + 11.0 + t * 0.3, Vec3::new(0.0, -0.1, 0.0), 2.2, 1.5);
                let front = (1.2 + 2.6 * (1.0 - (-t / 2.2).exp())) * size;
                for i in 0..5 {
                    let fi = i as f32;
                    let a = fi * 1.2566 + seed + 0.5 * (t * 0.37 + fi * 2.1).sin();
                    let w = 0.75 + 0.25 * (fi * 3.7 + seed).sin();
                    let rr = front * w;
                    let (ca, sa) = (a.cos(), a.sin());
                    let pulse = (t * 1.6 + fi * 2.4).sin();
                    if pulse <= 0.0 {
                        continue;
                    }
                    Self::gas_src(fx, g, Vec3::new(to.x + ca * rr, 0.32, to.z + sa * rr), (0.55 + 0.35 * w) * size, 1.8 * pulse * pulse * k2 * p.fog, false, 2.6, seed + fi * 3.0 + t * 0.6, Vec3::new(ca * 1.5, -0.05, sa * 1.5), 0.0, 1.8);
                }
            }
            let f = fx.fluid.get_mut(g);
            f.soot_decay = 0.2 + 0.3 * sstep(2.5, 5.0, t) + 1.5 * (1.0 - fade) * (1.0 - fade);
            f.soot_weight = 4.2 - 2.4 * sstep(1.2, 3.5, t);
        } else {
            if let Some(i) = d.cloud {
                let v = fx.volumes.get_mut(self.clouds[i]);
                v.position = Vec3::new(to.x, cy, to.z);
                v.scale = Vec3::new(r, hy, r);
                v.params[0] = Vec4::new(0.7 * p.glow, t, grow * fade, d.cloud_seed);
                v.params[1].x = sink;
                v.params[2] = glow.lerp(hot, 0.3).extend(0.0);
                v.params[4] = v.scale.extend(0.0);
            }
            e.cloud.pos = Vec3::new(to.x, cy, to.z);
            e.cloud.radius = 0.75 * r;
            e.cloud.size_scale = 1.3 * size;
            fx.pool.rate(&mut e.cloud, 70.0 * p.fog * fade, dt);
            e.glow.pos = Vec3::new(to.x, cy, to.z);
            e.glow.radius = 0.5 * r;
            e.glow.size_scale = size;
            fx.pool.rate(&mut e.glow, 40.0 * p.fog * fade, dt);
            e.sink.pos = Vec3::new(to.x, base, to.z);
            e.sink.radius = 0.55 * r;
            e.sink.vel = Vec3::new(0.0, -0.7, 0.0);
            e.sink.size_scale = size;
            fx.pool.rate(&mut e.sink, 70.0 * p.fog * fade * grow, dt);
            e.fog.pos = Vec3::new(to.x, 0.2, to.z);
            e.fog.radius = 0.5 * r;
            e.fog.radial = 1.3 * size;
            e.fog.size_scale = 0.9 * size;
            fx.pool.rate(&mut e.fog, 45.0 * p.fog * fade * grow, dt);
        }
        if let Some(i) = d.pool {
            self.pool_style(fx, i, p, 0.42 * fade, 0.2 * fade);
        }
        if t > 0.4 {
            e.rain.pos = Vec3::new(to.x, base, to.z);
            e.rain.radius = 0.7 * r;
            e.rain.vel = Vec3::new(0.0, -1.5, 0.0);
            fx.pool.rate(&mut e.rain, 170.0 * p.drips * fade, dt);
        }
        d.next_splat -= dt;
        if d.next_splat <= 0.0 && fade > 0.2 {
            d.next_splat = 0.45;
            Self::splat(fx, to.x, to.z, 0.85 * r, 0.11 * p.corrosion, Pattern::Noise, (c.seed as f32 + t * 13.0) % 97.0);
        }
        d.froth += 14.0 * fade * grow * p.bubbles * dt;
        while d.froth >= 1.0 {
            d.froth -= 1.0;
            let a = fx.rand() * std::f32::consts::TAU;
            let rr = 0.7 * r * fx.rand().sqrt();
            self.froth(fx, to.x + a.cos() * rr, to.z + a.sin() * rr, 0.05, 4.0, 0.05, 0.05);
        }
        if fade > 0.2 {
            let inside: Vec<(Entity, Vec3, f32)> = fx.targets.iter().filter(|tg| Vec2::new(tg.pos.x - to.x, tg.pos.z - to.z).length() <= r * 0.85).map(|tg| (tg.entity, tg.pos, tg.top)).collect();
            for (ent, b, top) in inside {
                let add = (0.1 + 0.11 * p.corrosion) * dt;
                fx.mark(ent, |s| s.dissolve = (s.dissolve + add).min(0.97));
                eat_target(fx, e, b, top, 0.5 * grow * fade, p, dt);
            }
        }
        if let Some(l) = light(fx, d.light) {
            let pulse = if gas.is_some() { 0.5 } else { 1.0 } * (2.6 + 1.1 * (t * 2.1).sin() + 0.6 * (t * 5.3).sin()) * flick * p.glow * fade * grow;
            l.intensity = (l.intensity * (-dt / 0.3).exp()).max(pulse);
            l.pos = Vec3::new(to.x, if gas.is_some() { 0.5 } else { cy * 0.8 }, to.z);
        }
    }
}
