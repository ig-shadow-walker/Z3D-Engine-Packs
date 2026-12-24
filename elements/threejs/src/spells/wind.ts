// Wind: Cyclone and Wind Slash (the Z3D engine's spells/wind.rs, the same spell). Air is invisible:
// it shows by what it carries and by how it bends the light.
//
// Cyclone: the focus gathers air while dust whirls where the funnel will touch down; then a
// raymarched dust funnel (helical dust sheets round and up the wall, a churning debris cloud at its
// foot) spins up and walks to the target, a vortex in the pool's forces dragging every loose
// particle in, gravel, rocks and leaves flung out, the floor scoured in cycloids. It ropes out at the
// end. Wind Slash: a pressure blade thrown low, mostly invisible: a refraction edge with a faint
// vapour sheet, floor dust dragged behind it, a rooster tail where its lower tip cuts the ground.
//
// Ported from Ultra Elements' wind.js (MIT, see the pack's LICENSE-ultra-elements).

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import type { Expr } from "../fx";
import { Emitter, type Force, type ParticlePool } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { AnalyticRibbons, Ribbon, RibbonFrag } from "../trails";
import { sceneLight, type Volume } from "../volumes";

// TSL's own types fight mixed float/vector maths (see fx.ts `Expr`).
const { atan, clamp, cos, exp, float, fract, length, max, min, mix, pow, select, sin, uniform, vec2, vec3, vec4 } = TSL as Expr;

const NH = 10;
const NS = 3;
const NB = 3;
const NV = 2;
const TAU = Math.PI * 2;

export const smooth = (a: number, b: number, x: number): number => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/** A smoothstep in TSL defined for either order of edges. */
export function sstep(e0: Expr, e1: Expr, x: Expr): Expr {
  const t = clamp(float(x).sub(e0).div(float(e1).sub(e0)), 0, 1);
  return t.mul(t).mul(float(3).sub(t.mul(2)));
}

/** Funnel radius (before size) at normalised height. */
const rAt = (hn: number) => 0.4 + 1.5 * Math.pow(Math.max(hn, 0), 1.8);

/** A colour with its sRGB channels scaled (the original scales hex colours). */
export function srgbScaled(c: THREE.Color, k: number, out = new THREE.Color()): THREE.Color {
  out.copy(c).convertLinearToSRGB();
  out.setRGB(Math.min(out.r * k, 1), Math.min(out.g * k, 1), Math.min(out.b * k, 1), THREE.SRGBColorSpace);
  return out;
}

interface Look {
  strength: number;
  size: number;
  drift: number;
  duration: number;
  dust: number;
  debris: number;
  streaks: number;
  refraction: number;
  slashSpeed: number;
  slashSize: number;
  tilt: number;
  scratch: number;
  air: THREE.Color;
  dustColor: THREE.Color;
}

function look(s: Table): Look {
  return {
    strength: number(s, "strength", 1),
    size: number(s, "size", 1),
    drift: number(s, "drift", 3.5),
    duration: number(s, "duration", 3.5),
    dust: number(s, "dust", 1),
    debris: number(s, "debris", 1),
    streaks: number(s, "streaks", 1),
    refraction: number(s, "refraction", 1),
    slashSpeed: number(s, "slash_speed", 24),
    slashSize: number(s, "slash_size", 1),
    tilt: number(s, "tilt", 50),
    scratch: number(s, "scratch", 1),
    air: colour(s, "air", "#dff4ff"),
    dustColor: colour(s, "dust_color", "#7d6a55"),
  };
}

type EmitterName =
  | "gather" | "motes" | "focusHaze" | "stir" | "dust" | "inflow" | "haze" | "skirt" | "leaf" | "pebble" | "grit" | "chunk" | "burst" | "sheet" | "wake" | "kick" | "tail" | "chip";
type Emitters = Record<EmitterName, Emitter>;

function emitters(pool: ParticlePool): Emitters {
  const e = (name: string, shape: Emitter["shape"], radius: number, spread: number, radial: number) => new Emitter(pool.kind(`wind.${name}`) ?? 0, shape, radius, spread, radial);
  return {
    gather: e("streak", "shell", 1.8, 0.4, -3.5),
    motes: e("mote", "disk", 2.2, 0.5, 0),
    focusHaze: e("haze", "sphere", 0.4, 0.5, 0),
    stir: e("skirt", "ring", 1.6, 0.3, -0.8),
    dust: e("dust", "ring", 1, 0.5, 0.4),
    inflow: e("dust", "ring", 3.5, 0.4, -2.2),
    haze: e("haze", "ring", 1, 0.4, 0),
    skirt: e("skirt", "ring", 1.8, 0.5, 1.2),
    leaf: e("leaf", "ring", 1.5, 1.2, -0.5),
    pebble: e("pebble", "ring", 1.5, 1.0, 0),
    grit: e("pebble", "ring", 1.2, 1.2, 0.5),
    chunk: e("chunk", "ring", 1.1, 1.4, 2.5),
    burst: e("streak", "sphere", 0.3, 2, 6),
    sheet: e("sheet", "line", 0.12, 0.5, 0),
    wake: e("haze", "line", 0.1, 0.3, 0),
    kick: e("kick", "sphere", 0.15, 1.2, 0),
    tail: e("sheet", "sphere", 0.12, 0.6, 0),
    chip: e("pebble", "sphere", 0.1, 1.5, 0),
  };
}

function cloneEmitters(e: Emitters): Emitters {
  const out = {} as Emitters;
  for (const k of Object.keys(e) as EmitterName[]) out[k] = e[k].clone();
  return out;
}

/** The light the vapour sheets catch (the scene's sun and sky, in the original's units). */
class Light {
  readonly sunDir = new THREE.Vector3(0.3, 0.9, 0.2);
  readonly sunColor = new THREE.Vector3(1, 1, 1);
  readonly ambient = new THREE.Vector3(0.3, 0.3, 0.35);
  readonly sun = uniform(new THREE.Vector3(1, 1, 1));
  readonly sky = uniform(new THREE.Vector3(0.1, 0.1, 0.12));
  readonly dir = uniform(new THREE.Vector3(0.3, 0.9, 0.2));
  read(scene: THREE.Scene): void {
    sceneLight(scene, this.sunDir, this.sunColor, this.ambient);
    (this.sun.value as THREE.Vector3).copy(this.sunColor);
    (this.sky.value as THREE.Vector3).copy(this.ambient).multiplyScalar(1 / Math.PI);
    (this.dir.value as THREE.Vector3).copy(this.sunDir);
  }
}

/** Wind's ribbon path: helix (p0.w 0), crescent (1), swirl into the focus (2). */
function windPath(time: Expr) {
  return (t: Expr, r: { p0: Expr; p1: Expr; p2: Expr; p3: Expr }): Expr => {
    const { p0, p1, p2, p3 } = r;
    const mode = p0.w;
    // crescent
    const A = p3.y, thC = t.mul(2).sub(1).mul(A);
    const wC = p2.w.mul(pow(max(cos(thC.div(A).mul(1.5707963)), 1e-6), 0.7));
    const pC = p0.xyz.add(p1.xyz.mul(p1.w.mul(cos(thC).sub(1)))).add(p2.xyz.mul(p1.w.mul(sin(thC))));
    // swirl
    const thS = p2.x.sub(t.mul(p1.z).mul(TAU)), rS = mix(p1.x, p1.y, t);
    const pS = p0.xyz.add(vec3(cos(thS).mul(rS), t.sub(0.5).mul(p1.w), sin(thS).mul(rS)));
    const wS = p2.w.mul(float(1).sub(t.mul(0.6)));
    // helix
    const rH = mix(p1.y, p1.z, pow(t, 1.6)).mul(float(1).add(sin(t.mul(6).add(p3.x.mul(TAU)).add(time.mul(2.3))).mul(0.07)));
    const thH = p2.x.add(t.mul(p1.w).mul(TAU));
    const pH = p0.xyz.add(vec3(p2.y, 0, p2.z).mul(t.mul(t))).add(vec3(cos(thH).mul(rH), t.mul(p1.x), sin(thH).mul(rH)));
    const wH = p2.w.mul(mix(0.6, 1.6, t));
    const isC = mode.greaterThan(0.5).and(mode.lessThan(1.5));
    const isS = mode.greaterThan(1.5);
    const p = select(isC, pC, select(isS, pS, pH));
    const w = select(isC, wC, select(isS, wS, wH));
    return vec4(p, w);
  };
}

/** The shade every wind ribbon gets: [core, along, distortion metres]. */
function windShade(f: RibbonFrag, time: Expr): [Expr, Expr, Expr] {
  const mode = f.p0.w;
  const u = f.uv.x, v = f.uv.y;
  const core = max(exp(v.mul(v).mul(-4)).sub(0.0183), 0);
  const isC = mode.greaterThan(0.5).and(mode.lessThan(1.5));
  const isH = mode.lessThan(0.5);
  const shear = float(0.7).add(sin(u.mul(37).sub(time.mul(23)).add(f.p3.x.mul(TAU))).mul(sin(u.mul(11).add(time.mul(9)))).mul(0.3));
  const s = fract(u.mul(select(isH, 3, 2)).sub(time.mul(select(isH, 0.5, 1.4))).add(f.p3.x));
  const ends = sstep(0, 0.1, u).mul(float(1).sub(sstep(0.8, 1, u))).mul(float(1).sub(sstep(f.p3.y.sub(0.15), f.p3.y, u)));
  const gust = sstep(0.5, 0.95, s).mul(float(1).sub(sstep(0.95, 1, s))).mul(ends);
  const body = float(0.35).add(gust.div(max(ends, 1e-3)).mul(0.65)).mul(ends);
  const along = select(isC, shear, gust);
  const bodyAll = select(isC, float(1), body);
  const distortion = f.p3.z.mul(v).mul(exp(v.mul(v).mul(-3))).mul(2.33).mul(bodyAll);
  return [core, along, distortion];
}

/** Cyclone's funnel medium (wind.rs's wind_funnel.wesl). */
function funnelSample(u: { tw0: Expr; tw1: Expr; tw2: Expr; tw3: Expr; dust: Expr }, fx: Fx) {
  const sh = fx.shared;
  return (pw: Expr, _pl: Expr, ctx: { dt: Expr; time: Expr }) => {
    const { tw0, tw1, tw2, tw3 } = u;
    const H = tw0.z, sz = tw1.z, y = pw.y, hn = y.div(H);
    const t = tw2.w, seed = tw2.x, rope = tw3.w, hc = min(hn, 1);
    const sway = vec2(sin(hn.mul(4.7).sub(t.mul(1.9)).add(seed.mul(6))), cos(hn.mul(3.9).sub(t.mul(1.6)).add(seed.mul(4))));
    const q = pw.xz.sub(tw0.xy).sub(tw1.xy.mul(hn.mul(hn))).sub(sway.mul(tw2.z.mul(hn).mul(rope.mul(2.5).add(1))));
    const r = length(q);
    const R = sz.mul(float(0.4).add(pow(max(hc, 0), 1.8).mul(1.5))).mul(float(1).sub(rope.mul(0.6)));
    const cloudR = sz.mul(2).mul(tw3.x);
    const reach = max(R.mul(1.5).add(sz.mul(0.2)), cloudR.mul(1.4).mul(float(1).sub(sstep(sz, sz.mul(2.2), y))));
    const a = atan(q.y, q.x).mul(0.15915494);
    const spin = tw0.w.mul(float(1).sub(hc.mul(0.4)));
    const n2 = sh.noise3(vec3(a.add(spin).mul(2), y.sub(tw1.w.mul(0.5)).mul(0.08), r.mul(0.1).add(seed)));
    const n1 = sh.noise3(vec3(a.add(spin).mul(4).add(hn.mul(6.5)), y.sub(tw1.w).mul(0.07), r.mul(0.12).add(seed.mul(0.7))));
    const lump = n2.sub(0.5);
    const rr = r.add(lump.mul(R).mul(0.7));
    const W = R.mul(hc.mul(0.1).add(0.2)).add(sz.mul(0.1));
    const e = rr.sub(R.mul(0.72)).div(W);
    const wall = exp(e.mul(e).negate()).add(float(1).sub(sstep(R.mul(0.1), R.mul(0.8), rr)).mul(0.25));
    const sheets = sstep(0.32, 0.7, n1.add(lump.mul(0.35)));
    const reveal = float(1).sub(sstep(tw3.y.mul(H).sub(0.8), tw3.y.mul(H).add(0.3), y.add(lump.mul(2))));
    const top = float(1).sub(sstep(0.7, 1.08, hn.add(lump.mul(0.3))));
    const column = wall.mul(mix(0.1, 1.4, sheets)).mul(mix(1.6, 0.45, hc)).mul(top).mul(reveal);
    const hb = y.div(sz.mul(1.6));
    const cr = cloudR.mul(hb.mul(0.45).add(0.7)).add(lump.mul(1.5).mul(sz));
    const cloud = sstep(cr, cr.mul(0.35), r).mul(float(1).sub(sstep(0.3, 1, hb.add(lump.mul(0.8)))));
    const d0 = column.add(cloud.mul(2.2));
    const detail = tw3.z.mul(float(1).sub(sstep(0.1, 0.3, ctx.dt)));
    const n3 = sh.noise3(vec3(a.add(spin.mul(1.15)).mul(6), y.sub(tw1.w.mul(0.4)).mul(0.2), r.mul(0.3).add(seed.mul(1.3))));
    const d = d0.mul(mix(1, n3.mul(1.2).add(0.35), detail));
    const inside = y.greaterThanEqual(0).and(hn.lessThanEqual(1.15)).and(r.lessThanEqual(reach)).and(d0.greaterThan(0.01));
    const sigma = select(inside, tw2.y.mul(d).mul(float(1).sub(rope.mul(0.6))), float(0));
    const albedo = u.dust.mul(n1.mul(0.4).add(0.8)).mul(mix(0.45, 1.05, sstep(0, 0.6, hn)));
    return { sigma, albedo, emission: vec3(0) };
  };
}

interface Funnel {
  v: Volume;
  u: { tw0: Expr; tw1: Expr; tw2: Expr; tw3: Expr; dust: Expr };
  used: boolean;
}

export class Cast {
  e: Emitters | null = null;
  helix: (Ribbon | null)[] = new Array(NH).fill(null);
  swirl: (Ribbon | null)[] = new Array(NS).fill(null);
  blades: (Ribbon | null)[] = new Array(NB).fill(null);
  blade: Ribbon | null = null;
  vortex: number | null = null;
  vortexForce: Force | null = null;
  gather: number | null = null;
  gatherForce: Force | null = null;
  light: number | null = null;
  vol: Funnel | null = null;
  hp = new Float32Array(NH * 5);
  sx = new Float32Array(2);
  sz = new Float32Array(2);
  start = new THREE.Vector3();
  end = new THREE.Vector3();
  base = new THREE.Vector3();
  prev = new THREE.Vector3();
  vel = new THREE.Vector3();
  lean = new THREE.Vector3();
  F = new THREE.Vector3();
  Sd = new THREE.Vector3();
  T = new THREE.Vector3();
  tip = new THREE.Vector3();
  top = new THREE.Vector3();
  lastTip = new THREE.Vector3();
  dustAlbedo = new THREE.Vector3();
  s = 0;
  dist = 0;
  env = 0;
  age = 0;
  mask = 0;
  range = 0;
  travelled = 0;
  cy = 0;
  sign = 1;
  scratching = false;
  seedF = 0;
  tImpact = 0;
  spin = 0;
  rise = 0;
  scourT = 0;
  scourOn = false;
  stainT = 0;
  flingT = 0;
}

const _a = new THREE.Vector3();
const UP = new THREE.Vector3(0, 1, 0);

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const E = emitters(fx.pool);
  const time = fx.shared.time;
  const light = new Light();
  const path = windPath(time);
  const ribs: AnalyticRibbons = fx.trails.ribbons({
    name: "Wind sheets",
    max: 48,
    segments: 64,
    path,
    emission: (f) => {
      const [core, along] = windShade(f, time);
      return f.color.mul(core).mul(along).mul(f.aa);
    },
    media: (f) => {
      const [core, along] = windShade(f, time);
      const alpha = clamp(f.p3.w.mul(core).mul(along).mul(f.aa), 0, 1);
      const lit = fx.shared.emit(light.sun.mul(0.12).add(light.sky.mul(1.6)));
      return vec4(lit.mul(alpha), alpha);
    },
    distortion: (f) => windShade(f, time)[2],
  });
  const cores: AnalyticRibbons = fx.trails.ribbons({
    name: "Wind edges",
    max: 24,
    segments: 64,
    path,
    emission: (f) => {
      const [core, along] = windShade(f, time);
      return f.color.mul(core).mul(along).mul(f.aa);
    },
  });
  const funnels: Funnel[] = Array.from({ length: NV }, (_, i) => {
    const u = { tw0: uniform(new THREE.Vector4()), tw1: uniform(new THREE.Vector4()), tw2: uniform(new THREE.Vector4()), tw3: uniform(new THREE.Vector4()), dust: uniform(new THREE.Vector3()) };
    const v = fx.volumes.add({ name: `Cyclone funnel ${i + 1}`, shape: "box", sample: funnelSample(u, fx), maxSteps: 48 });
    v.g = 0.35;
    v.stepCap = 48;
    v.visible = false;
    return { v, u, used: false };
  });

  function applyColors(l: Look, d: Cast): void {
    const streak = fx.pool.kind("wind.streak");
    if (streak !== undefined) fx.pool.setColors(streak, l.air, srgbScaled(l.air, 0.72));
    const dark = srgbScaled(l.dustColor, 1.12);
    for (const k of ["wind.dust", "wind.skirt", "wind.kick", "wind.sheet"]) {
      const id = fx.pool.kind(k);
      if (id !== undefined) fx.pool.setColors(id, l.dustColor, dark);
    }
    const c = l.dustColor, grey = (c.r + c.g + c.b) / 3;
    d.dustAlbedo.set(c.r + (grey - c.r) * 0.3, c.g + (grey - c.g) * 0.3, c.b + (grey - c.b) * 0.3).multiplyScalar(1.6);
  }

  function releaseAll(fx: Fx, d: Cast): void {
    for (const list of [d.helix, d.swirl, d.blades]) {
      for (let i = 0; i < list.length; i++) {
        list[i]?.release();
        list[i] = null;
      }
    }
    d.blade?.release();
    d.blade = null;
    if (d.vortex !== null) fx.pool.removeForce(d.vortex);
    if (d.gather !== null) fx.pool.removeForce(d.gather);
    d.vortex = d.gather = null;
    d.vortexForce = d.gatherForce = null;
    fx.lights.release(d.light);
    d.light = null;
    if (d.vol) {
      d.vol.used = false;
      d.vol.v.visible = false;
      d.vol = null;
    }
  }

  function placeVolume(_fx: Fx, d: Cast, l: Look, cloud: number, reveal: number, rope: number, dens: number): void {
    const f = d.vol;
    if (!f) return;
    const sz = l.size, H = 7 * sz, b = d.base, L = d.lean, sway = 0.35 * sz;
    const half = Math.max(rAt(1) * 1.5 + 0.2, 2.0 * 1.4) * sz + sway * 2;
    const hx = half + Math.abs(L.x) * 0.5, hz = half + Math.abs(L.z) * 0.5, cx = b.x + L.x * 0.5, cz = b.z + L.z * 0.5, top = H * 1.15;
    (f.u.tw0.value as THREE.Vector4).set(b.x, b.z, H, d.spin / TAU);
    (f.u.tw1.value as THREE.Vector4).set(L.x, L.z, sz, d.rise);
    (f.u.tw2.value as THREE.Vector4).set(d.seedF * 7, 3.6 * dens * l.dust, sway, d.age);
    (f.u.tw3.value as THREE.Vector4).set(cloud, reveal, 1, rope);
    (f.u.dust.value as THREE.Vector3).copy(d.dustAlbedo);
    f.v.position.set(cx, top * 0.5, cz);
    f.v.scale.set(hx, top * 0.5, hz);
    f.v.shadowTap = (0.8 * sz) / Math.min(hx, hz, top * 0.5);
    f.v.visible = dens > 1e-3;
  }

  function frame(d: Cast, l: Look, m: THREE.Vector3, k: number): number {
    const R = 1.2 * l.slashSize * k, A = 1.2;
    d.tip.copy(m).addScaledVector(d.F, R * (Math.cos(A) - 1));
    d.top.copy(d.tip).addScaledVector(d.T, R * Math.sin(A));
    d.tip.addScaledVector(d.T, -R * Math.sin(A));
    return R;
  }

  function blades(c: CastCtx, d: Cast, l: Look, m: THREE.Vector3, k: number, glow: number): void {
    const R = frame(d, l, m, k), sp = l.slashSpeed / 24;
    for (let i = 0; i < NB; i++) {
      const r = d.blades[i];
      if (!r) continue;
      const back = c.phase === "travel" ? i * 0.3 * sp : i * 0.12;
      r.p0.set(m.x - d.F.x * back, m.y - d.F.y * back, m.z - d.F.z * back, 1);
      r.p1.set(d.F.x, d.F.y, d.F.z, R * (1 + 0.08 * i));
      r.p2.set(d.T.x, d.T.y, d.T.z, 0.5 * l.slashSize * (1 + 0.6 * i) * k);
      r.p3.set(d.seedF + i * 0.3, 1.2, 0.3 * l.refraction * (1 - 0.25 * i) * glow, 0.07 * Math.pow(0.5, i) * glow);
      r.color.copy(l.air);
      r.intensity = 0.1 * glow * Math.pow(0.45, i) * l.streaks;
    }
    const q = d.blade;
    if (q) {
      q.p0.set(m.x, m.y, m.z, 1);
      q.p1.set(d.F.x, d.F.y, d.F.z, R);
      q.p2.set(d.T.x, d.T.y, d.T.z, 0.03 * l.slashSize * k);
      q.p3.set(d.seedF, 1.2, 0, 0);
      q.color.copy(l.air);
      q.intensity = 0.7 * glow * l.streaks;
    }
  }

  function charge(fx: Fx, c: CastCtx, d: Cast, e: Emitters, l: Look, dt: number): void {
    const k = Math.min(1, c.t / c.durations.charge), f = c.from, slash = c.form !== "Cyclone";
    e.gather.pos.copy(f);
    e.gather.radius = slash ? 1.4 : 1.9;
    fx.pool.rate(e.gather, (slash ? 700 : 260) * l.streaks * (0.3 + 0.7 * k), dt);
    if (!slash) {
      e.motes.pos.set(f.x, 0.1, f.z);
      e.motes.vel.set(0, 1.7, 0);
      fx.pool.rate(e.motes, 250 / c.durations.charge, dt);
    }
    e.focusHaze.pos.copy(f);
    e.focusHaze.sizeScale = 0.55;
    fx.pool.rate(e.focusHaze, 12 * l.refraction * k, dt);
    const G = d.gatherForce;
    if (G && G.type === "vortex") {
      if (slash) {
        G.pos.set(f.x, 0, f.z);
        G.radius = 0.6;
        G.circulation = 4 + 8 * k;
        G.lift = 2.5;
        G.inflow = 1;
        G.height = 3.5;
      } else {
        G.pos.copy(d.start);
        G.radius = 0.8 * l.size;
        G.circulation = (6 + 16 * k) * l.size;
        G.lift = 1.5 * k;
        G.inflow = 1.2 * k;
        G.height = 2;
      }
    }
    for (let i = 0; i < NS; i++) {
      const r = d.swirl[i];
      if (!r) continue;
      r.p0.set(f.x, f.y, f.z, 2);
      r.p1.set(1.1 - 0.3 * k, 0.12, 1.25, 0.35);
      r.p2.set((i * TAU) / NS - d.age * 5, 0, 0, 0.14);
      r.p3.set(i * 0.37 + d.seedF, 0.25 + 1.0 * k, 0.05 * k * l.refraction, 0.06);
      r.color.copy(l.air);
      r.intensity = 0.5 * k * l.streaks;
    }
    const L = fx.lights.get(d.light);
    if (L) {
      L.pos.copy(f);
      L.intensity = 3 * k;
    }
    if (slash) {
      blades(c, d, l, f, 0.25 + 0.75 * k, k);
      return;
    }
    e.stir.pos.set(d.start.x, 0.12, d.start.z);
    e.stir.radius = 1.8 * l.size;
    e.stir.sizeScale = 0.8 * l.size;
    fx.pool.rate(e.stir, 70 * l.dust * k, dt);
    d.spin += dt * 3.4 * l.strength * k;
    d.rise += dt * 1.5 * k;
    d.base.copy(d.start);
    d.lean.set(0, 0, 0);
    placeVolume(fx, d, l, 0.35 * k * k, 0.06 * k, 0.5 * (1 - k), 0.6 * k);
  }

  function placeCyclone(c: CastCtx, d: Cast, l: Look, dt: number): void {
    const b = d.base;
    d.prev.copy(b);
    b.lerpVectors(d.start, d.end, d.s);
    const w = Math.sin(Math.PI * d.s) * 0.7 * l.size * Math.sin(d.age * 1.6 + d.seedF * 6);
    b.addScaledVector(d.Sd, w);
    if (c.phase !== "travel") {
      const m = smooth(0, 1, c.phase === "linger" ? c.t + c.durations.impact : c.t);
      b.x += Math.sin(d.age * 0.8 + d.seedF * 5) * 0.4 * l.size * m;
      b.z += Math.cos(d.age * 0.65 + d.seedF * 3) * 0.4 * l.size * m;
    }
    b.y = 0;
    if (dt > 0) d.vel.lerp(_a.subVectors(b, d.prev).divideScalar(dt), 1 - Math.exp(-dt * 4));
    c.pos.copy(b);
  }

  function cyclone(fx: Fx, c: CastCtx, d: Cast, e: Emitters, l: Look, dt: number): void {
    const sz = l.size, env = d.env, b = d.base, H = 7 * sz;
    const V = d.vortexForce;
    if (V && V.type === "vortex") {
      V.pos.copy(b);
      V.radius = 1.1 * sz;
      V.circulation = 32 * l.strength * sz * env;
      V.lift = 6.5 * l.strength * env;
      V.inflow = 0.9 * l.strength * env;
      V.height = H * 1.1;
    }
    d.spin += dt * 3.4 * l.strength * (0.3 + 0.7 * env);
    d.rise += dt * 3.6 * l.strength * (0.3 + 0.7 * env);
    d.lean.set(-d.vel.x * 0.35 + Math.sin(d.age * 0.9 + d.seedF * 4) * 0.5 * sz, 0, -d.vel.z * 0.35 + Math.cos(d.age * 0.7 + d.seedF * 2) * 0.5 * sz);
    const grow = smooth(0, 0.7, d.age);
    const dying = c.phase === "linger" ? smooth(c.durations.linger - 2.2, c.durations.linger, c.t) : 0;
    placeVolume(fx, d, l, (0.35 + 0.65 * smooth(0, 0.45, d.age)) * (1 - dying * dying), 0.06 + 1.1 * grow, dying, Math.max(0.6, grow) * (1 - dying * 0.85));
    const reveal = 1.15 * smooth(0, 0.9, d.age), unwind = 1 + (1 - env) * 0.9, omega = 3 * l.strength;
    for (let i = 0; i < NH; i++) {
      const o = i * 5, hp = d.hp, h = d.helix[i];
      if (!h) continue;
      h.p0.set(b.x, 0.02, b.z, 0);
      h.p1.set(hp[o + 3] * sz * (0.7 + 0.3 * env), hp[o + 1] * sz, hp[o + 2] * sz * unwind, -hp[o]);
      h.p2.set(hp[o + 4] - d.age * omega * (0.8 + 0.25 * hp[o]), d.lean.x, d.lean.z, 0.45 * sz);
      h.p3.set(hp[o + 4] / TAU, reveal, 0.14 * l.refraction * env, 0);
      h.color.copy(l.air);
      h.intensity = 1e-4;
    }
    const lean = d.lean, k = env * grow;
    for (let j = 0; j < 2; j++) {
      const hn = j === 0 ? fx.rand() * 0.25 : fx.rand() * 0.8;
      e.dust.pos.set(b.x + lean.x * hn * hn, hn * H, b.z + lean.z * hn * hn);
      e.dust.radius = rAt(hn) * sz * (0.8 + 0.4 * fx.rand());
      e.dust.vel.set(0, 1.2, 0);
      e.dust.sizeScale = sz * (0.8 + 0.6 * hn);
      fx.pool.rate(e.dust, 150 * l.dust * k, dt);
    }
    e.inflow.pos.set(b.x, 0.1, b.z);
    e.inflow.radius = 3.6 * sz;
    e.inflow.sizeScale = 0.9 * sz;
    fx.pool.rate(e.inflow, 90 * l.dust * k, dt);
    const hn = 0.1 + 0.8 * fx.rand();
    e.haze.pos.set(b.x + lean.x * hn * hn, hn * H, b.z + lean.z * hn * hn);
    e.haze.radius = rAt(hn) * sz * 1.05;
    e.haze.sizeScale = sz;
    e.haze.vel.set(0, 1, 0);
    fx.pool.rate(e.haze, 45 * l.refraction * env, dt);
    e.skirt.pos.set(b.x, 0.15, b.z);
    e.skirt.radius = 2 * sz;
    e.skirt.sizeScale = sz;
    fx.pool.rate(e.skirt, 150 * l.dust * k, dt);
    e.leaf.pos.set(b.x, 0.3, b.z);
    e.leaf.radius = 1.6 * sz;
    e.leaf.vel.set(0, 3.5, 0);
    fx.pool.rate(e.leaf, 40 * l.debris * k, dt);
    e.pebble.pos.set(b.x, 0.2, b.z);
    e.pebble.radius = 0.9 * sz;
    e.pebble.vel.set(0, 5, 0);
    e.pebble.sizeScale = 0.7 + 0.8 * fx.rand();
    fx.pool.rate(e.pebble, 40 * l.debris * k, dt);
    e.grit.pos.set(b.x, 0.1, b.z);
    e.grit.radius = 1.3 * sz;
    e.grit.vel.set(0, 3, 0);
    e.grit.sizeScale = 0.3;
    fx.pool.rate(e.grit, 110 * l.debris * k, dt);
    d.flingT -= dt;
    if (d.flingT <= 0 && k > 0.2) {
      d.flingT = 0.12 + 0.2 * fx.rand();
      e.chunk.pos.set(b.x, 0.25, b.z);
      e.chunk.radius = 1.2 * sz;
      e.chunk.vel.set(0, 4 + 3 * fx.rand(), 0);
      e.chunk.sizeScale = 0.6 + 1.8 * fx.rand() * fx.rand();
      fx.pool.burst(e.chunk, Math.round((2 + 3 * fx.rand()) * l.debris * k));
    }
    d.scourT -= dt;
    if (d.scourT <= 0) {
      d.scourT = 0.05;
      const on = k > 0.3 && l.dust > 0;
      for (let i = 0; i < 2 && on; i++) {
        const ang = -d.spin + i * Math.PI + d.seedF * TAU, rr = (1.0 + 0.25 * i) * sz;
        const x = b.x + Math.cos(ang) * rr, z = b.z + Math.sin(ang) * rr;
        if (d.scourOn) {
          fx.ground.splat({ pattern: "line", x: d.sx[i], z: d.sz[i], x2: x, z2: z, radius: 0.1, width: (0.05 + 0.04 * i) * sz, char: 0.16 * Math.min(l.dust, 1.5) * k, seed: (c.seed + d.age * 37) % 100 });
        }
        d.sx[i] = x;
        d.sz[i] = z;
      }
      d.scourOn = on;
    }
    d.stainT -= dt;
    if (d.stainT <= 0 && k > 0.3) {
      d.stainT = 0.35;
      fx.ground.splat({ pattern: "noise", x: b.x, z: b.z, radius: 1.7 * sz, char: 0.035 * Math.min(l.dust, 1.5), seed: (c.seed + d.age * 11) % 100 });
    }
  }

  function scratchTo(fx: Fx, c: CastCtx, d: Cast, l: Look): void {
    const seed = (c.seed + d.travelled * 13) % 100;
    const a = d.lastTip, b = d.tip;
    fx.ground.splat({ pattern: "line", x: a.x, z: a.z, x2: b.x, z2: b.z, radius: 0.1, width: 0.07 * l.slashSize, crack: 1.6 * l.scratch, char: 0.65 * l.scratch, seed });
    fx.ground.splat({ pattern: "line", x: a.x, z: a.z, x2: b.x, z2: b.z, radius: 0.1, width: 0.4 * l.slashSize, char: 0.1 * l.scratch, seed });
    d.lastTip.copy(d.tip);
  }

  function slashFly(fx: Fx, c: CastCtx, d: Cast, e: Emitters, l: Look, dt: number): void {
    const sp = l.slashSpeed;
    frame(d, l, c.pos, 1);
    e.sheet.vel.copy(d.F).multiplyScalar(sp * 0.35).setY(0.6);
    e.sheet.pos.copy(d.tip);
    e.sheet.end.lerpVectors(d.tip, c.pos, 0.8);
    e.sheet.sizeScale = l.slashSize;
    fx.pool.rate(e.sheet, 260 * l.dust, dt);
    e.sheet.pos.copy(c.pos);
    e.sheet.end.copy(d.top);
    e.sheet.sizeScale = 0.6 * l.slashSize;
    fx.pool.rate(e.sheet, 50 * l.dust, dt);
    e.wake.vel.copy(d.F).multiplyScalar(sp * 0.15);
    e.wake.pos.copy(d.tip);
    e.wake.end.copy(d.top);
    e.wake.sizeScale = 0.45 * l.slashSize;
    fx.pool.rate(e.wake, 70 * l.refraction, dt);
    if (d.tip.y < 0.2) {
      e.tail.pos.copy(d.tip).setY(0.06);
      e.tail.vel.copy(d.F).multiplyScalar(sp * 0.12).addScaledVector(d.Sd, -1.6 * d.sign).setY(2.2);
      e.tail.sizeScale = 0.9 * l.slashSize;
      fx.pool.rate(e.tail, 220 * l.dust, dt);
      e.kick.pos.copy(d.tip).setY(0.08);
      e.kick.vel.copy(d.F).multiplyScalar(sp * 0.05).addScaledVector(d.Sd, 1.4 * d.sign).setY(0.8);
      e.kick.sizeScale = l.slashSize;
      fx.pool.rate(e.kick, 140 * l.dust, dt);
      e.chip.pos.copy(e.tail.pos);
      e.chip.vel.copy(d.F).multiplyScalar(sp * 0.2).setY(3.6);
      e.chip.sizeScale = 0.5 + fx.rand();
      fx.pool.rate(e.chip, 70 * l.debris, dt);
      if (!d.scratching) {
        d.scratching = true;
        d.lastTip.copy(d.tip);
      } else if (d.lastTip.distanceToSquared(d.tip) > 0.49) scratchTo(fx, c, d, l);
    }
    fx.targets.forEach((t, i) => {
      if (i >= 32 || d.mask & (1 << i)) return;
      if (Math.hypot(t.pos.x - c.pos.x, t.pos.z - c.pos.z) < 0.7) {
        d.mask |= 1 << i;
        e.tail.pos.copy(t.pos).setY(0.7);
        e.tail.vel.copy(d.F).multiplyScalar(4);
        e.tail.sizeScale = l.slashSize;
        fx.pool.burst(e.tail, 50 * l.dust);
        e.chip.pos.copy(t.pos).setY(0.8);
        e.chip.vel.copy(d.F).multiplyScalar(6).setY(2);
        e.chip.sizeScale = 0.8;
        fx.pool.burst(e.chip, 18 * l.debris);
        e.burst.pos.copy(t.pos).setY(c.pos.y);
        e.burst.vel.copy(d.F).multiplyScalar(5);
        fx.pool.burst(e.burst, 30 * l.streaks);
        fx.shocks.spawn({ pos: _a.copy(t.pos).setY(0.9), radius0: 0.1, radius1: 1.6 * l.slashSize, duration: 0.3, thickness: 0.4, distortion: 0.06 * l.refraction, intensity: 0 });
        fx.shake += 0.2;
        if (!fx.reduced) fx.hitstop(0.03);
      }
    });
  }

  return {
    newCast: () => new Cast(),

    phase(s: Table, fx: Fx, c: CastCtx, d: Cast, p: Phase): void {
      const l = look(s);
      applyColors(l, d);
      const cyclone = c.form === "Cyclone";
      if (p === "charge") {
        releaseAll(fx, d);
        light.read(fx.scene);
        d.e = cloneEmitters(E);
        c.durations.charge = cyclone ? 0.9 : 0.35;
        c.durations.impact = cyclone ? 0.3 : 0.15;
        c.durations.linger = cyclone ? l.duration : 1.0;
        c.durations.sustain = 8;
        d.age = d.env = d.s = d.mask = d.travelled = 0;
        d.scratching = d.scourOn = false;
        d.spin = d.rise = d.scourT = d.stainT = d.flingT = 0;
        d.seedF = (c.seed % 997) / 997;
        d.sign = c.seed & 1 ? 1 : -1;
        d.F.set(c.to.x - c.from.x, 0, c.to.z - c.from.z);
        d.dist = d.F.length();
        if (d.dist < 1e-3) d.F.set(0, 0, -1);
        else d.F.divideScalar(d.dist);
        d.Sd.crossVectors(d.F, UP).normalize();
        const tl = THREE.MathUtils.degToRad(l.tilt);
        d.T.copy(UP).multiplyScalar(Math.cos(tl)).addScaledVector(d.Sd, Math.sin(tl) * d.sign);
        d.gatherForce = { type: "vortex", pos: c.from.clone(), axis: UP.clone(), radius: 1, circulation: 0, lift: 0, inflow: 0, height: 1 };
        d.gather = fx.pool.addForce(d.gatherForce);
        for (let i = 0; i < NS; i++) d.swirl[i] = ribs.acquire();
        if (!cyclone) {
          for (let i = 0; i < NB; i++) d.blades[i] = ribs.acquire();
          d.blade = cores.acquire();
        } else {
          const lead = Math.min(2, d.dist * 0.3);
          d.start.set(c.from.x + d.F.x * lead, 0, c.from.z + d.F.z * lead);
          d.end.set(c.to.x, 0, c.to.z);
          d.base.copy(d.start);
          d.vol = funnels.find((f) => !f.used) ?? null;
          if (d.vol) d.vol.used = true;
        }
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) {
          L.range = cyclone ? 5 : 6;
          L.intensity = 0;
          L.color.copy(l.air);
        }
      } else if (p === "release") {
        if (d.gather !== null) fx.pool.removeForce(d.gather);
        d.gather = null;
        d.gatherForce = null;
        for (let i = 0; i < NS; i++) {
          d.swirl[i]?.release();
          d.swirl[i] = null;
        }
        d.age = 0;
        fx.shake += 0.12;
        const e = d.e;
        if (!e) return;
        if (cyclone) {
          fx.lights.release(d.light);
          d.light = null;
          d.dist = d.start.distanceTo(d.end);
          d.base.copy(d.start);
          d.prev.copy(d.start);
          d.vel.set(0, 0, 0);
          c.pos.copy(d.start);
          d.vortexForce = { type: "vortex", pos: d.start.clone(), axis: UP.clone(), radius: 1, circulation: 0, lift: 0, inflow: 0, height: 1 };
          d.vortex = fx.pool.addForce(d.vortexForce);
          for (let i = 0; i < NH; i++) {
            const o = i * 5;
            d.hp[o] = 2.6 + 1.0 * fx.rand();
            d.hp[o + 1] = 0.35 + 0.25 * fx.rand();
            d.hp[o + 2] = 1.9 + 0.9 * fx.rand();
            d.hp[o + 3] = 5.5 + 2.0 * fx.rand();
            d.hp[o + 4] = ((i + 0.3 * fx.rand()) * TAU) / NH;
            d.helix[i] = ribs.acquire();
          }
          const st = d.start;
          e.skirt.pos.set(st.x, 0.15, st.z);
          e.skirt.radius = 1.4 * l.size;
          e.skirt.sizeScale = l.size;
          fx.pool.burst(e.skirt, 140 * l.dust);
          e.chunk.pos.set(st.x, 0.2, st.z);
          e.chunk.radius = 0.8 * l.size;
          e.chunk.vel.set(0, 5, 0);
          e.chunk.sizeScale = 1;
          fx.pool.burst(e.chunk, 10 * l.debris);
          e.grit.pos.set(st.x, 0.1, st.z);
          e.grit.vel.set(0, 4, 0);
          e.grit.sizeScale = 0.35;
          fx.pool.burst(e.grit, 60 * l.debris);
          fx.shocks.spawn({ pos: _a.set(st.x, 0.05, st.z), radius0: 0.3, radius1: 4.5 * l.size, duration: 0.6, thickness: 0.6, distortion: 0.05 * l.refraction, ground: true, intensity: 0 });
        } else {
          c.pos.copy(c.from);
          d.cy = 1.2 * l.slashSize * Math.sin(1.2) * Math.cos(THREE.MathUtils.degToRad(l.tilt)) - 0.06;
          d.range = d.dist + 6;
          e.kick.pos.set(c.from.x, 0.1, c.from.z);
          e.kick.vel.copy(d.F).multiplyScalar(6).setY(0.6);
          e.kick.sizeScale = 1.2;
          fx.pool.burst(e.kick, 50 * l.dust);
          e.burst.pos.copy(c.from);
          e.burst.vel.copy(d.F).multiplyScalar(9);
          fx.pool.burst(e.burst, 30 * l.streaks);
          fx.shocks.spawn({ pos: c.from.clone(), radius0: 0.2, radius1: 2.2, duration: 0.3, thickness: 0.5, distortion: 0.05 * l.refraction, intensity: 0 });
          if (!fx.reduced) fx.kick.addPunch(1.5, 0.08);
        }
      } else if (p === "impact") {
        d.tImpact = 0;
        const e = d.e;
        if (!e) return;
        if (cyclone) {
          const b = d.base;
          e.skirt.pos.set(b.x, 0.15, b.z);
          e.skirt.radius = 1.8 * l.size;
          e.skirt.sizeScale = l.size;
          fx.pool.burst(e.skirt, 160 * l.dust);
          e.pebble.pos.set(b.x, 0.05, b.z);
          e.pebble.sizeScale = 1;
          fx.pool.burst(e.pebble, 24 * l.debris);
          fx.shocks.spawn({ pos: _a.set(b.x, 0.05, b.z), radius0: 0.5, radius1: 5.5 * l.size, duration: 0.7, thickness: 0.7, distortion: 0.05 * l.refraction, ground: true, intensity: 0 });
          fx.shake += 0.25;
        } else {
          frame(d, l, c.pos, 1);
          if (d.scratching) scratchTo(fx, c, d, l);
          e.tail.pos.copy(c.pos);
          e.tail.vel.copy(d.F).multiplyScalar(5);
          e.tail.sizeScale = 1.3 * l.slashSize;
          fx.pool.burst(e.tail, 90 * l.dust);
          e.kick.pos.copy(d.tip).setY(0.2);
          e.kick.vel.set(0, 1, 0);
          fx.pool.burst(e.kick, 50 * l.dust);
          e.burst.pos.copy(c.pos);
          e.burst.vel.copy(d.F).multiplyScalar(4);
          fx.pool.burst(e.burst, 50 * l.streaks);
          fx.shocks.spawn({ pos: c.pos.clone(), radius0: 0.2, radius1: 2.6 * l.slashSize, duration: 0.35, thickness: 0.5, distortion: 0.08 * l.refraction, intensity: 0 });
          fx.shake += 0.18;
        }
      } else if (p === "done") releaseAll(fx, d);
    },

    travel(s: Table, _fx: Fx, c: CastCtx, d: Cast, dt: number): boolean {
      const l = look(s);
      d.age += dt;
      if (c.form === "Cyclone") {
        d.s = Math.min(1, d.s + (l.drift * dt) / Math.max(d.dist, 0.1));
        placeCyclone(c, d, l, dt);
        return d.s >= 1 || c.t > c.durations.sustain;
      }
      const step = l.slashSpeed * dt;
      c.vel.copy(d.F).multiplyScalar(l.slashSpeed);
      c.pos.addScaledVector(d.F, step);
      c.pos.y += (d.cy - c.pos.y) * (1 - Math.exp(-dt * 14));
      d.travelled += step;
      return d.travelled >= d.range || c.t > c.durations.sustain;
    },

    update(s: Table, fx: Fx, c: CastCtx, d: Cast, dt: number): void {
      const l = look(s);
      const e = d.e ?? (d.e = cloneEmitters(E));
      if (c.phase === "charge") {
        d.age += dt;
        charge(fx, c, d, e, l, dt);
        return;
      }
      if (c.form === "Cyclone") {
        if (c.phase !== "travel") {
          d.age += dt;
          placeCyclone(c, d, l, dt);
        }
        d.env = c.phase === "linger" ? 1 - smooth(c.durations.linger - 1.3, c.durations.linger, c.t) : smooth(0, 0.8, d.age);
        cyclone(fx, c, d, e, l, dt);
        return;
      }
      if (c.phase === "travel") {
        blades(c, d, l, c.pos, 1, 1);
        slashFly(fx, c, d, e, l, dt);
        const L = fx.lights.get(d.light);
        if (L) {
          L.pos.copy(c.pos);
          L.intensity = 0.8;
        }
      } else {
        d.tImpact += dt;
        const t = d.tImpact;
        c.pos.addScaledVector(d.F, l.slashSpeed * Math.exp(-t * 7) * dt);
        blades(c, d, l, c.pos, 1 + 1.4 * t, Math.exp(-t * 5));
        const L = fx.lights.get(d.light);
        if (L) {
          L.pos.copy(c.pos);
          L.intensity = 0.8 * Math.exp(-t * 6);
        }
      }
    },
  };
}
