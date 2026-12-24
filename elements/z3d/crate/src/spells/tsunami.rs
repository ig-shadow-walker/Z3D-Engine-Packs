//! Tsunami, after Ultra Elements' tsunami.js (water's hero spell).
//!
//! The charge draws water off the floor into a swell welling up behind the target, dragging loose
//! particles towards it. On release the swell rears into a wall of water; the lip pitches forward
//! (torn into jets, shedding droplets), curls into a barrel over the target and plunges: spray,
//! drops and mist peel outward along the crest as each section lands, the camera kicks and the
//! targets are soaked. The wave collapses into a foaming bore that runs on, painting a wet swath
//! and pushing every loose particle ahead of it, then thins into a laced sheet that dissolves.
//!
//! The sheet is a uniform Catmull-Rom spline through 12 control points, each itself a Catmull-Rom
//! blend across 7 key poses (swell, wall, pitching lip, barrel, crash, bore, spent sheet), so the
//! phase morphs the shape smoothly; the break peels from one end and the crest bows back at the
//! ends. The original computes it in its vertex shader; here it's built on the CPU each frame (its
//! 84 pose points don't fit a shape's uniforms) and shaded by `tsunami_wave.wesl`. The original's
//! splash-up curtain, crest mane and spray plume meshes are drawn here with the particle pool.

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::bake::{bake_curl, bake_noise};
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{EffectLight, Emitter, Force, FxBlend, Shape, ShapeDesc, ShapeId};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const WAVE_SHADER: &str = "embedded://z3d_pack_elements/spells/tsunami_wave.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "tsunami_wave.wesl");
}

const NP: usize = 12;
const NK: usize = 7;
const NU: usize = 96;
const NV: usize = 132;
const MAX_WAVES: usize = 4;
const G: f32 = 9.81;
/// The rise behind the target (x H): the target sits in the barrel.
const BACK: f32 = 1.35;
/// Emission walks the crest in segments, one per frame.
const NSEG: usize = 4;
/// The centre of the lip lands at this phase.
const S_CRASH: f32 = 3.55;
const DRAG: f32 = 0.35;

/// Water thickness behind the surface (x H) and base whitewater, per control point.
const TH: [f32; NP] = [0.02, 0.1, 0.25, 0.4, 0.45, 0.2, 0.03, 0.12, 0.25, 0.45, 0.35, 0.05];
const FO: [f32; NP] = [0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.1, 0.0, 0.0, 0.1, 0.7];

/// Key poses (x forward, y up, in units of the wave height): rear base, back slope (3), crest top,
/// outer lip, lip tip, inner lip, barrel roof, face (2), toe.
const POSES: [[[f32; 2]; NP]; NK] = [
    // swell
    [[-1.4, 0.0], [-1.0, 0.02], [-0.65, 0.065], [-0.3, 0.115], [0.0, 0.14], [0.18, 0.137], [0.34, 0.128], [0.48, 0.115], [0.62, 0.095], [0.8, 0.065], [1.05, 0.03], [1.4, 0.0]],
    // rising wall
    [[-1.15, 0.0], [-0.85, 0.13], [-0.55, 0.42], [-0.26, 0.76], [-0.04, 0.97], [0.12, 1.0], [0.24, 0.95], [0.27, 0.86], [0.26, 0.7], [0.22, 0.45], [0.3, 0.16], [0.62, 0.0]],
    // pitching lip
    [[-1.15, 0.0], [-0.85, 0.14], [-0.55, 0.45], [-0.24, 0.82], [0.04, 1.04], [0.4, 1.06], [0.66, 0.86], [0.52, 0.9], [0.3, 0.84], [0.16, 0.55], [0.22, 0.18], [0.55, 0.0]],
    // barrel
    [[-1.1, 0.0], [-0.8, 0.14], [-0.5, 0.45], [-0.2, 0.8], [0.1, 1.0], [0.58, 0.92], [0.86, 0.36], [0.74, 0.5], [0.5, 0.8], [0.2, 0.6], [0.22, 0.2], [0.5, 0.0]],
    // crash
    [[-1.15, 0.0], [-0.85, 0.08], [-0.5, 0.22], [-0.15, 0.38], [0.25, 0.47], [0.8, 0.38], [1.12, 0.03], [1.0, 0.08], [0.75, 0.18], [0.5, 0.18], [0.45, 0.06], [0.6, -0.05]],
    // bore
    [[-1.8, 0.0], [-1.3, 0.025], [-0.8, 0.055], [-0.3, 0.1], [0.3, 0.17], [0.9, 0.2], [1.3, 0.04], [1.18, 0.0], [1.0, -0.04], [0.85, -0.06], [0.75, -0.08], [0.95, -0.1]],
    // spent sheet
    [[-2.2, 0.0], [-1.7, 0.012], [-1.1, 0.022], [-0.5, 0.03], [0.2, 0.04], [0.9, 0.045], [1.45, 0.005], [1.3, -0.02], [1.1, -0.05], [0.9, -0.06], [0.75, -0.08], [0.95, -0.1]],
];

/// Time since release (s, at speed 1) -> phase, and travel of the anchor (x H).
const TK: [f32; 8] = [-1.0, 0.0, 0.6, 1.1, 1.45, 1.7, 2.35, 6.0];
const SK: [f32; 8] = [0.0, 0.3, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
const DK: [f32; 8] = [0.0, 0.04, 0.3, 0.6, 0.85, 1.0, 1.25, 1.35];

fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

fn cr(a: f32, b: f32, c: f32, d: f32, g: f32) -> f32 {
    0.5 * (2.0 * b + (c - a) * g + (2.0 * a - 5.0 * b + 4.0 * c - d) * g * g + (3.0 * b - a - 3.0 * c + d) * g * g * g)
}

fn cr2(a: Vec2, b: Vec2, c: Vec2, d: Vec2, g: f32) -> Vec2 {
    Vec2::new(cr(a.x, b.x, c.x, d.x, g), cr(a.y, b.y, c.y, d.y, g))
}

fn lerp_keys(keys: &[f32], vals: &[f32], t: f32) -> f32 {
    if t <= keys[0] {
        return vals[0];
    }
    for i in 1..keys.len() {
        if t < keys[i] {
            return vals[i - 1] + (vals[i] - vals[i - 1]) * (t - keys[i - 1]) / (keys[i] - keys[i - 1]);
        }
    }
    vals[vals.len() - 1]
}

/// The crest-line height: a plateau dropping off towards the ends.
fn taper(u: f32) -> f32 {
    let e = (2.0 * u - 1.0).abs();
    (1.0 - e * e * e).max(0.0).powf(0.6)
}

fn absorb(x: f32) -> f32 {
    0.048 + 0.104 * -(x.max(0.03)).ln()
}

fn launch(from: Vec3, to: Vec3, t: f32) -> Vec3 {
    let e = (1.0 - (-DRAG * t).exp()) / DRAG;
    let mut v = (to - from) / e;
    v.y += (G / DRAG) * (t - e) / e;
    v
}

/// The baked noise on the CPU (the same fields as the shaders' noise3 and curl3).
struct CpuNoise {
    noise: Vec<u8>,
    curl: Vec<u8>,
    n: usize,
}

impl CpuNoise {
    fn sample(data: &[u8], n: usize, p: Vec3, ch: usize) -> f32 {
        let f = p * n as f32 - 0.5;
        let i = f.floor();
        let t = f - i;
        let (ix, iy, iz) = (i.x as i64, i.y as i64, i.z as i64);
        let w = |v: i64| v.rem_euclid(n as i64) as usize;
        let mut s = 0.0;
        for c in 0..8 {
            let (ox, oy, oz) = (c & 1, (c >> 1) & 1, c >> 2);
            let idx = ((w(iz + oz) * n + w(iy + oy)) * n + w(ix + ox)) * 4 + ch;
            let wt = if ox == 1 { t.x } else { 1.0 - t.x } * if oy == 1 { t.y } else { 1.0 - t.y } * if oz == 1 { t.z } else { 1.0 - t.z };
            s += data[idx] as f32 * wt;
        }
        s / 255.0
    }

    fn noise3(&self, p: Vec3) -> f32 {
        Self::sample(&self.noise, self.n, p, 0)
    }

    fn curl3(&self, p: Vec3) -> Vec3 {
        Vec3::new(Self::sample(&self.curl, self.n, p, 0), Self::sample(&self.curl, self.n, p, 1), Self::sample(&self.curl, self.n, p, 2)) * 2.0 - 1.0
    }
}

/// One wave's state (the original's per-cast record) that the sheet needs.
#[derive(Clone, Copy, Default)]
struct WaveState {
    o: Vec3,
    f: Vec3,
    s_axis: Vec3,
    h: f32,
    w: f32,
    s: f32,
    d: f32,
    grow: f32,
    fade: f32,
    age: f32,
    seed_f: f32,
}

pub struct Kit {
    drops: Emitter,
    spray: Emitter,
    mist: Emitter,
    beads: Emitter,
    welling: Emitter,
    drip: Emitter,
    waves: Vec<ShapeId>,
    busy: std::sync::Mutex<[bool; MAX_WAVES]>,
    noise: CpuNoise,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let kind = |n: &str| fx.pool.kind(&format!("water.{n}")).unwrap_or(0);
    let foam = fx.water.foam_texture.clone();
    let waves = (0..MAX_WAVES)
        .map(|i| {
            let mut d = ShapeDesc::new(format!("Tsunami {i}"), empty_sheet(), WAVE_SHADER, FxBlend::Refract);
            d.vertex = Some(WAVE_SHADER.into());
            d.texture = foam.clone();
            fx.shapes.add(d)
        })
        .collect();
    Kit {
        drops: Emitter::new(kind("drop"), Shape::Line, 0.15, 1.2, 0.0),
        spray: Emitter::new(kind("spray"), Shape::Line, 0.3, 0.8, 0.0),
        mist: Emitter::new(kind("mist"), Shape::Line, 0.4, 0.5, 0.0),
        beads: Emitter::new(kind("drop"), Shape::Disk, 1.0, 0.12, 0.0),
        welling: Emitter::new(kind("spray"), Shape::Ring, 1.5, 0.4, 0.0),
        drip: Emitter::new(kind("drop"), Shape::Line, 0.3, 0.15, 0.0),
        waves,
        busy: std::sync::Mutex::new([false; MAX_WAVES]),
        noise: CpuNoise { noise: bake_noise(64), curl: bake_curl(64), n: 64 },
    }
}

fn sheet_mesh(pos: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, nrm: Vec<[f32; 4]>, info: Vec<[f32; 4]>, misc: Vec<[f32; 4]>) -> Mesh {
    let mut idx = Vec::with_capacity(NU * NV * 6);
    for j in 0..NV {
        for i in 0..NU {
            let a = (j * (NU + 1) + i) as u32;
            let c = a + NU as u32 + 1;
            idx.extend_from_slice(&[a, a + 1, c + 1, a, c + 1, c]);
        }
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_attribute(ATTRIBUTE_FX[0], nrm);
    m.insert_attribute(ATTRIBUTE_FX[1], info);
    m.insert_attribute(ATTRIBUTE_FX[2], misc);
    m.insert_indices(Indices::U32(idx));
    m
}

fn empty_sheet() -> Mesh {
    let n = (NU + 1) * (NV + 1);
    sheet_mesh(vec![[0.0; 3]; n], vec![[0.0; 2]; n], vec![[0.0, 1.0, 0.0, 0.0]; n], vec![[0.0; 4]; n], vec![[0.0; 4]; n])
}

/// The poses with the curl applied (the lip stretched away from the crest).
fn poses(curl: f32) -> [[Vec2; NP]; NK] {
    let mut ps = [[Vec2::ZERO; NP]; NK];
    for j in 0..NK {
        let cx = POSES[j][4][0];
        for i in 0..NP {
            let q = POSES[j][i];
            let lip = (5..=9).contains(&i) && (1..=4).contains(&j);
            ps[j][i] = Vec2::new(if lip { cx + (q[0] - cx) * curl } else { q[0] }, q[1]);
        }
    }
    ps
}

/// Control point i at phase s.
fn pt(ps: &[[Vec2; NP]; NK], i: usize, s: f32) -> Vec2 {
    let sc = s.clamp(0.0, (NK - 1) as f32);
    let k = (sc.floor() as usize).min(NK - 2);
    let f = sc - k as f32;
    cr2(ps[k.saturating_sub(1)][i], ps[k][i], ps[k + 1][i], ps[(k + 2).min(NK - 1)][i], f)
}

struct Sheet<'a> {
    ps: &'a [[Vec2; NP]; NK],
    st: WaveState,
    peel: f32,
    noise: &'a CpuNoise,
}

impl Sheet<'_> {
    fn phase_at(&self, u: f32, s: f32) -> f32 {
        let seed = self.st.seed_f;
        let brk = sstep(0.8, 2.0, s) * (1.0 - sstep(4.5, 5.5, s));
        let jit = (0.07 * (u * 7.3 + seed * std::f32::consts::TAU).sin() + 0.05 * (u * 17.9 + seed * 11.0).sin() + 0.03 * (u * 31.1 + seed * 4.0).sin()) * brk;
        (s + self.peel * (u - 0.5) + jit).max(0.0)
    }

    fn width(&self) -> f32 {
        self.st.w * (1.0 + 0.25 * sstep(3.0, 6.0, self.st.s))
    }

    /// A point of the sheet (the vertex shader's wavePos), with its thickness, base foam, local
    /// phase and local height.
    fn pos(&self, u: f32, v: f32) -> (Vec3, f32, f32, f32, f32) {
        let st = self.st;
        let e = 2.0 * u - 1.0;
        let su = self.phase_at(u, st.s);
        let hu = st.h * st.grow * taper(u) * (1.0 + 0.07 * (u * 7.0 + st.seed_f * std::f32::consts::TAU).sin());
        let t = clamp01(v) * (NP - 1) as f32;
        let i = (t.floor() as usize).min(NP - 2);
        let g = t - i as f32;
        let p = |k: usize| pt(self.ps, k, su);
        let mut xy = cr2(p(i.saturating_sub(1)), p(i), p(i + 1), p((i + 2).min(NP - 1)), g);
        let th = TH[i] + (TH[i + 1] - TH[i]) * g;
        let fo = FO[i] + (FO[i + 1] - FO[i]) * g;
        let w = self.width();
        // lumps riding the surface: the crest and lip are never a clean line (the face below the
        // barrel smooth while it stands)
        let nq = Vec3::new(u * w * 0.11, t * 0.09 - st.age * 0.12, st.seed_f);
        let n = self.noise;
        let step_y = if xy.y <= 2.0 { 1.0 } else { 0.0 };
        let mut lump = (Vec2::new(n.noise3(nq), n.noise3(nq + Vec3::new(0.37, 0.0, 0.53))) - 0.5) * 0.09 * sstep(0.3, 1.0, su) * step_y * (1.0 - 0.7 * sstep(7.8, 9.3, t) * (1.0 - sstep(3.2, 3.8, su)));
        // once the lip has landed the mass churns and heaves
        let nc = Vec3::new(u * w * 0.16, t * 0.15 - st.age * 0.3, st.seed_f + 0.5);
        let churn = sstep(3.3, 4.3, su) * (1.0 - sstep(5.0, 6.0, su));
        if churn > 0.0 {
            let c = n.curl3(nc);
            lump += Vec2::new(c.x, c.y) * 0.05 * churn;
            lump.y += n.curl3(Vec3::new(u * w * 0.15, t * 0.2, st.seed_f * 3.0 + st.age * 0.3)).x * 0.05 * churn;
        }
        xy += lump * sstep(-0.02, 0.06, xy.y);
        let pos = st.o + st.f * (st.d - 0.35 * st.h * e * e + xy.x * hu) + st.s_axis * (e * 0.5 * w) + Vec3::Y * (xy.y * hu);
        (pos, th, fo, su, hu)
    }

    /// The same at an integer control point without the lumps (tsunami.js's waveAt).
    fn at(&self, u: f32, i: usize) -> (Vec3, f32) {
        let st = self.st;
        let e = 2.0 * u - 1.0;
        let su = self.phase_at(u, st.s);
        let hu = st.h * st.grow * taper(u) * (1.0 + 0.07 * (u * 7.0 + st.seed_f * std::f32::consts::TAU).sin());
        let q = pt(self.ps, i, su);
        let w = self.width();
        let p = st.o + st.f * (st.d - 0.35 * st.h * e * e + q.x * hu) + st.s_axis * (e * 0.5 * w);
        (Vec3::new(p.x, st.o.y + q.y * hu, p.z), su)
    }

    fn mesh(&self, diss: f32) -> Mesh {
        let n = (NU + 1) * (NV + 1);
        let mut pts = Vec::with_capacity(n);
        let mut extra = Vec::with_capacity(n);
        for j in 0..=NV {
            for i in 0..=NU {
                let (p, th, fo, su, hu) = self.pos(i as f32 / NU as f32, j as f32 / NV as f32);
                pts.push(p);
                extra.push((th, fo, su, hu));
            }
        }
        let w = self.width();
        let mut pos = Vec::with_capacity(n);
        let mut uv = Vec::with_capacity(n);
        let mut nrm = Vec::with_capacity(n);
        let mut info = Vec::with_capacity(n);
        let mut misc = Vec::with_capacity(n);
        for j in 0..=NV {
            for i in 0..=NU {
                let o = j * (NU + 1) + i;
                let p = pts[o];
                let pu = if i < NU { pts[o + 1] - p } else { p - pts[o - 1] };
                let pv = if j < NV { pts[o + NU + 1] - p } else { p - pts[o - NU - 1] };
                let nn = pu.cross(pv);
                let nn = if nn.length_squared() > 1e-14 { nn.normalize() } else { Vec3::Y };
                let (th, fo, su, hu) = extra[o];
                pos.push(p.to_array());
                uv.push([i as f32 / NU as f32, j as f32 / NV as f32 * (NP - 1) as f32]);
                nrm.push([nn.x, nn.y, nn.z, 0.0]);
                info.push([th * hu * (1.0 + (0.35 - 1.0) * sstep(4.0, 5.5, su)), su, hu.max(0.05), self.st.seed_f]);
                misc.push([fo, diss, w, self.st.age]);
            }
        }
        sheet_mesh(pos, uv, nrm, info, misc)
    }
}

struct Look {
    height: f32,
    width: f32,
    speed: f32,
    curl: f32,
    peel: f32,
    angle: f32,
    foam: f32,
    spray: f32,
    mist: f32,
    wetness: f32,
    clarity: f32,
    tint: LinearRgba,
    foam_color: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        Look {
            height: number(s, "height", 6.0),
            width: number(s, "width", 13.0),
            speed: number(s, "speed", 1.0),
            curl: number(s, "curl", 1.0),
            peel: number(s, "peel", 1.0),
            angle: number(s, "angle", -60.0),
            foam: number(s, "foam", 1.0),
            spray: number(s, "spray", 1.0),
            mist: number(s, "mist", 1.0),
            wetness: number(s, "wetness", 1.0),
            clarity: number(s, "clarity", 1.0),
            tint: colour(s, "tint", "#2fe4ff"),
            foam_color: colour(s, "foam_color", "#f2f6f7"),
        }
    }

    /// The water look (water_shade::look_at(0)) and the foam amount and chop (params 5).
    fn params(&self) -> [Vec4; 16] {
        let t = self.tint;
        let mut p = [Vec4::ZERO; 16];
        p[0] = (Vec3::new(absorb(t.red), absorb(t.green), absorb(t.blue)) / self.clarity).extend(0.03);
        // Ultra Water's deep in-scatter, weighted to the blue: a deep face reads slate-blue
        p[1] = Vec3::new(t.red * 0.02, t.green * 0.056, t.blue * 0.085).extend(0.6);
        p[2] = Vec3::ZERO.extend(1.0);
        p[3] = (Vec3::new(t.red, t.green, t.blue) * 0.25 + 0.58).extend(1.6);
        p[4] = Vec3::new(self.foam_color.red, self.foam_color.green, self.foam_color.blue).extend(0.3 / self.clarity);
        p[5] = Vec4::new(self.foam, 0.2, 0.0, 0.0);
        p
    }
}

#[derive(Default)]
pub struct Cast {
    slot: Option<usize>,
    st: WaveState,
    src: Vec3,
    tau: f32,
    crashed: bool,
    seg: usize,
    splat: f32,
    rip: f32,
    mask: u32,
    wet_target: Option<usize>,
    light: Option<usize>,
    force: Option<usize>,
    drops: Option<Emitter>,
    spray: Option<Emitter>,
    mist: Option<Emitter>,
    beads: Option<Emitter>,
    welling: Option<Emitter>,
    drip: Option<Emitter>,
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

impl Kit {
    fn sheet<'a>(&'a self, ps: &'a [[Vec2; NP]; NK], d: &Cast, l: &Look) -> Sheet<'a> {
        Sheet { ps, st: d.st, peel: l.peel, noise: &self.noise }
    }

    /// The swell, the wall, the curl, the crash, the bore: everything keyed off the phase.
    fn step(&self, fx: &mut Fx, c: &CastCtx, d: &mut Cast, dt: f32, l: &Look) {
        let ps = poses(l.curl);
        let h = d.st.h;
        let tau = d.tau;
        let sp = l.speed;
        d.st.s = lerp_keys(&TK, &SK, tau * sp);
        d.st.d = lerp_keys(&TK, &DK, tau * sp) * h;
        d.st.grow = if tau < 0.0 { sstep(-1.0, -0.15, tau * sp) } else { 1.0 };
        d.st.fade = sstep(4.6, 6.0, tau * sp);
        let s = d.st.s;
        let sh = self.sheet(&ps, d, l);
        // emission walks the crest one segment per frame
        let j = d.seg;
        let u0 = 0.06 + 0.88 * j as f32 / NSEG as f32;
        let u1 = 0.06 + 0.88 * (j + 1) as f32 / NSEG as f32;
        let um = 0.5 * (u0 + u1);
        d.seg = (d.seg + 1) % NSEG;
        let sdt = dt * NSEG as f32;
        let wgt = taper(um);
        let (_, su) = sh.at(um, 6);
        let f = d.st.f;
        if tau >= 0.0 {
            let drops = d.drops.as_mut().unwrap();
            let spray = d.spray.as_mut().unwrap();
            let mist = d.mist.as_mut().unwrap();
            // the lip sheds droplets and spray as it throws
            if su > 1.3 && su < 3.4 {
                drops.pos = sh.at(u0, 6).0;
                drops.end = sh.at(u1, 6).0;
                drops.vel = f * (3.0 + 2.0 * sp) + Vec3::Y * if su < 2.5 { 1.5 } else { -1.0 };
                drops.radial = 1.2;
                drops.size_scale = 2.2;
                drops.spread = 1.6;
                fx.pool.rate(drops, 900.0 * l.spray * wgt, sdt);
                spray.pos = drops.pos;
                spray.end = drops.end;
                spray.vel = f * 2.5 + Vec3::Y * 0.6;
                spray.size_scale = 1.6;
                spray.radial = 0.8;
                fx.pool.rate(spray, 45.0 * l.spray * wgt, sdt);
            }
            // the plunge: a splash-up where this section of the lip lands (the original's curtain)
            if su > 3.3 && su < 4.4 {
                let k = clamp01(1.0 - (su - 3.75).abs() / 0.6);
                drops.pos = sh.at(u0, 6).0;
                drops.end = sh.at(u1, 6).0;
                drops.pos.y = 0.15;
                drops.end.y = 0.15;
                drops.vel = f * 3.0 + Vec3::Y * 6.5;
                drops.radial = 2.5;
                drops.size_scale = 2.4;
                drops.spread = 2.4;
                fx.pool.rate(drops, 3200.0 * l.spray * wgt * k, sdt);
                // and the spray plume thrown up with it
                spray.pos = drops.pos + Vec3::Y * 0.4;
                spray.end = drops.end + Vec3::Y * 0.4;
                spray.vel = f * 2.0 + Vec3::Y * 4.6;
                spray.size_scale = 2.4;
                spray.radial = 1.2;
                fx.pool.rate(spray, 120.0 * l.spray * wgt * k, sdt);
            }
            // the bore: droplets kicked off the running front
            if su > 4.2 && s < 5.6 {
                let k = 1.0 - sstep(4.8, 5.6, su);
                drops.pos = sh.at(u0, 5).0;
                drops.end = sh.at(u1, 5).0;
                drops.vel = f * (4.5 * sp) + Vec3::Y * 2.5;
                drops.radial = 1.5;
                drops.size_scale = 1.8;
                drops.spread = 1.5;
                fx.pool.rate(drops, 500.0 * l.spray * wgt * k, sdt);
            }
            // the wind tears spray and mist off the churn's tops, back over it (and off the crest:
            // the original's mane)
            if su > 3.6 && su < 5.2 {
                spray.pos = sh.at(u0, 4).0;
                spray.end = sh.at(u1, 4).0;
                spray.vel = f * -1.2 + Vec3::Y * 1.4;
                spray.size_scale = 2.0;
                spray.radial = 0.7;
                fx.pool.rate(spray, 30.0 * l.spray * wgt * (1.0 - sstep(4.6, 5.2, su)), sdt);
            } else if su > 1.0 && su < 3.6 {
                mist.pos = sh.at(u0, 4).0;
                mist.end = sh.at(u1, 4).0;
                mist.vel = f * -0.8 + Vec3::Y * 1.2;
                mist.size_scale = 1.4;
                fx.pool.rate(mist, 10.0 * l.mist * wgt, sdt);
            }
            // low mist hanging over the spent sheet
            if su > 4.8 {
                mist.pos = sh.at(u0, 3).0;
                mist.end = sh.at(u1, 3).0;
                mist.pos.y = 0.25;
                mist.end.y = 0.25;
                mist.vel = f * 0.8 + Vec3::Y * 0.15;
                mist.size_scale = 1.6;
                fx.pool.rate(mist, 14.0 * l.mist * wgt * (1.0 - d.st.fade), sdt);
            }
        }
        // the centre's plunge: the big hit
        if !d.crashed && s >= S_CRASH {
            d.crashed = true;
            let mut a = sh.at(0.5, 6).0;
            a.y = 0.0;
            fx.ground.splat(Splat { x: a.x, z: a.z, radius: 0.8 * h, wet: l.wetness, pattern: Pattern::Noise, seed: (c.seed as f32 + 7.0) % 1000.0, ..default() });
            let t = l.tint;
            fx.impacts.add_named("wet", a, 0.9 * h, 1.0, 8.0, Some(LinearRgba::rgb(t.red + (1.0 - t.red) * 0.55, t.green + (1.0 - t.green) * 0.55, t.blue + (1.0 - t.blue) * 0.55)));
            fx.shake += 0.7;
            if !fx.reduced {
                fx.punch.add(2.2, 0.12);
                fx.hitstop.start(0.05);
            }
            if let Some(li) = light(fx, d.light) {
                li.intensity = li.intensity.max(30.0);
            }
        }
        // the running front paints a wet swath and drenches whatever it reaches
        if tau > 0.1 && s < 5.8 {
            let fr = if s < 3.5 { 11 } else { 6 };
            d.splat -= dt;
            if d.splat <= 0.0 {
                d.splat = 0.1;
                let (a, b) = (sh.at(0.1, fr).0, sh.at(0.9, fr).0);
                fx.ground.splat(Splat { x: a.x, z: a.z, x2: b.x, z2: b.z, width: 0.12 * h, radius: 0.12 * h, wet: 0.45 * l.wetness, pattern: Pattern::Line, seed: (c.seed as f32 + tau * 97.0) % 1000.0, ..default() });
            }
            for i in 0..fx.targets.len().min(32) {
                let t = fx.targets[i];
                let v = t.pos - d.st.o;
                let lat = v.dot(d.st.s_axis) / (0.5 * d.st.w);
                if lat.abs() > 0.9 {
                    continue;
                }
                let a = sh.at(0.5 + 0.5 * lat, fr).0;
                let ahead = v.dot(d.st.f) - (a - d.st.o).dot(d.st.f);
                if ahead > 0.3 {
                    continue;
                }
                fx.mark(t.entity, |st| st.wet = 1.0);
                if d.mask & (1 << i) == 0 && s > 0.6 {
                    d.mask |= 1 << i;
                    d.wet_target = Some(i);
                }
            }
        }
        // forces: the swell drags loose particles in, the wave front shoves them on
        if let Some(fo) = d.force {
            let force = if tau < 0.0 {
                Force::Attract { pos: Vec3::new(d.st.o.x, 0.6, d.st.o.z), strength: 35.0 * d.st.grow, softening: 1.2, swallow: 0.35, reach: 1.6 * h }
            } else {
                let mut p = sh.at(0.5, if s < 3.5 { 10 } else { 5 }).0 - f * 1.5;
                p.y = 0.4;
                Force::Push { pos: p, dir: f, speed: 7.0 * sp * (1.0 - d.st.fade), radius: 0.45 * d.st.w, length: 3.5, grip: 2.5 }
            };
            fx.pool.set_force(fo, force);
        }
        // a light rides under the barrel
        let (lp, _) = sh.at(0.5, 8);
        let target = if tau < 0.0 {
            6.0 * d.st.grow
        } else if s < 3.3 {
            6.0 + 10.0 * sstep(0.3, 2.8, s)
        } else {
            16.0 * (1.0 - sstep(3.3, 3.8, s)) + 3.0 * (1.0 - d.st.fade) * sstep(4.8, 5.5, s)
        };
        let grow = d.st.grow;
        if let Some(li) = light(fx, d.light) {
            li.pos = Vec3::new(lp.x, lp.y.max(0.6 * h * grow) + 0.4, lp.z);
            li.intensity += (target - li.intensity) * (1.0 - (-dt * 6.0).exp());
            li.range = 2.4 * h;
        }
    }
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        match phase {
            CastPhase::Charge => {
                release(self, fx, d);
                {
                    let mut busy = self.busy.lock().unwrap();
                    d.slot = busy.iter().position(|b| !b);
                    if let Some(i) = d.slot {
                        busy[i] = true;
                    }
                }
                d.drops = Some(self.drops.clone());
                d.spray = Some(self.spray.clone());
                d.mist = Some(self.mist.clone());
                d.beads = Some(self.beads.clone());
                d.welling = Some(self.welling.clone());
                d.drip = Some(self.drip.clone());
                d.st.age = 0.0;
                d.tau = -c.durations.charge;
                d.mask = 0;
                d.crashed = false;
                d.seg = 0;
                d.splat = 0.0;
                d.rip = 0.0;
                d.wet_target = None;
                d.st.seed_f = (c.seed % 997) as f32 / 997.0;
                d.st.h = l.height;
                d.st.w = l.width;
                // sweep: from behind the target towards the caster's side, turned by `angle`
                let mut f = Vec3::new(c.from.x - c.to.x, 0.0, c.from.z - c.to.z);
                if f.length_squared() < 1e-6 {
                    f = Vec3::Z;
                }
                d.st.f = Quat::from_rotation_y(l.angle.to_radians()) * f.normalize();
                d.st.s_axis = Vec3::new(-d.st.f.z, 0.0, d.st.f.x);
                // rise behind the target
                d.st.o = Vec3::new(c.to.x, 0.0, c.to.z) - d.st.f * (BACK * d.st.h);
                // the water it draws comes off the floor at its side
                d.src = d.st.o + d.st.s_axis * (0.6 * d.st.w) + d.st.f * 1.5;
                d.light = fx.lights.acquire();
                let t = l.tint;
                let o = d.st.o;
                let h = d.st.h;
                if let Some(li) = light(fx, d.light) {
                    li.range = 2.4 * h;
                    li.intensity = 0.0;
                    li.color = LinearRgba::rgb(t.red + (1.0 - t.red) * 0.55, t.green + (1.0 - t.green) * 0.55, t.blue + (1.0 - t.blue) * 0.55);
                    li.pos = o;
                    li.end = None;
                }
                d.force = Some(fx.pool.add_force(Force::Attract { pos: o, strength: 0.0, softening: 1.2, swallow: 0.0, reach: 0.1 }));
                fx.ground.splat(Splat { x: o.x, z: o.z, radius: 0.7 * h, wet: 0.35 * l.wetness, pattern: Pattern::Noise, seed: (c.seed as f32 + 3.0) % 1000.0, ..default() });
                fx.shake += 0.18;
            }
            CastPhase::Release => {
                // the swell bursts upward into the wall
                let ps = poses(l.curl);
                let sh = self.sheet(&ps, d, &l);
                let (a, b) = (sh.at(0.2, 4).0, sh.at(0.8, 4).0);
                let f = d.st.f;
                let drops = d.drops.as_mut().unwrap();
                drops.pos = a;
                drops.end = b;
                drops.vel = Vec3::Y * 4.0 + f;
                drops.radial = 2.0;
                drops.size_scale = 2.0;
                drops.spread = 2.0;
                fx.pool.burst(drops, 900.0 * l.spray);
                let spray = d.spray.as_mut().unwrap();
                spray.pos = a;
                spray.end = b;
                spray.vel = Vec3::Y * 3.0;
                spray.size_scale = 2.0;
                spray.radial = 1.0;
                fx.pool.burst(spray, 50.0 * l.spray);
                fx.shake += 0.3;
            }
            CastPhase::Done => release(self, fx, d),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let l = Look::read(s);
        d.st.age += dt;
        d.tau = match c.phase {
            CastPhase::Charge => c.t - c.durations.charge,
            CastPhase::Impact | CastPhase::Release => c.t,
            _ => c.durations.impact + c.t,
        };
        self.step(fx, c, d, dt, &l);
        if c.phase == CastPhase::Charge {
            let k = c.t / c.durations.charge;
            // drawback: streams of water arc off the floor into the swell
            if k < 0.8 {
                let t = (c.durations.charge - c.t + 0.15).max(0.25);
                let to = Vec3::new(d.st.o.x, 0.3 * d.st.h * d.st.grow + 0.2, d.st.o.z);
                let src = d.src;
                let beads = d.beads.as_mut().unwrap();
                beads.vel = launch(src, to, t);
                beads.pos = src;
                beads.radius = 1.0;
                beads.size_scale = 1.6;
                beads.life_scale = t / 0.9 / 1.25;
                fx.pool.rate(beads, 700.0 * l.spray, dt);
            }
            // the ground behind the target wells up
            let (o, h) = (d.st.o, d.st.h);
            let welling = d.welling.as_mut().unwrap();
            welling.pos = Vec3::new(o.x, 0.1, o.z);
            welling.radius = 0.25 * h * (0.4 + k);
            welling.vel = Vec3::Y * 1.6;
            welling.radial = 0.8;
            welling.size_scale = 1.4;
            fx.pool.rate(welling, 40.0 * l.mist * k, dt);
        } else if c.phase == CastPhase::Linger
            && let Some(t) = d.wet_target.and_then(|i| fx.targets.get(i)).copied()
        {
            {
                // a soaked target drips
                let k = 1.0 - c.t / c.durations.linger;
                let drip = d.drip.as_mut().unwrap();
                drip.pos = Vec3::new(t.pos.x, t.top - 0.25, t.pos.z);
                drip.end = Vec3::new(t.pos.x, t.pos.y + 0.5, t.pos.z);
                drip.vel = Vec3::new(0.0, -0.3, 0.0);
                drip.life_scale = 0.8;
                fx.pool.rate(drip, 60.0 * k, dt);
            }
        }
        // the sheet
        if let Some(slot) = d.slot {
            let ps = poses(l.curl);
            let mesh = self.sheet(&ps, d, &l).mesh(d.st.fade);
            let shape = fx.shapes.get_mut(self.waves[slot]);
            shape.params = l.params();
            shape.set_mesh(mesh);
            shape.visible = d.st.grow > 0.001;
        }
    }
}

fn release(kit: &Kit, fx: &mut Fx, d: &mut Cast) {
    if let Some(s) = d.slot.take() {
        kit.busy.lock().unwrap()[s] = false;
        fx.shapes.get_mut(kit.waves[s]).visible = false;
    }
    if let Some(i) = d.light.take() {
        fx.lights.release(i);
    }
    if let Some(i) = d.force.take() {
        fx.pool.remove_force(i);
    }
}
