// Phoenix: a firebird (the Z3D engine's spells/phoenix.rs, the same spell).
//
// Embers spiral into the focus where a firebird forms with its wings wrapped round it; it snaps
// its wings open, launches up and out on an arcing Bezier, glides over the apex and stoops into
// the target with its wings raised, shedding flames, wisps and burning feathers. It bursts into a
// storm of burning feathers, a flame blast and sparks, its spread-wing silhouette scorched into
// the floor; then smoke, and a spiral of embers rising from the ashes. The bird is 41 analytic
// ribbons per layer, posed in TSL from five vec4s per bird.
//
// Ported from Ultra Elements' phoenix.js (MIT, see the pack's LICENSE-ultra-elements).

import * as THREE from "three/webgpu";
import { abs, clamp, cos, cross, dot, exp, float, fract, int, max, min, mix, mod, normalize, pow, select, sin, step, uniformArray, vec3, vec4 } from "three/tsl";
import type { Expr } from "../fx";
import { blackbodyRGB } from "../fx";
import type { EffectLight } from "../lights";
import { Emitter, type Force, type ParticlePool } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { AnalyticRibbons, Ribbon, RibbonFrag, Trail } from "../trails";
import { retint, smooth, sstep } from "./fire";

const NF = 9, NCV = 6, NT = 5, NCR = 3, SLOTS = 3, NFB = 128, SX = 0.12, TAU = Math.PI * 2;
const HOT_KINDS: [string, number, number][] = [["flame", 1.25, 0.38], ["ember", 1.1, 0.5], ["spark", 1.45, 0.6], ["wisp", 1.35, 0.55]];

// [mode, side, p1 (s|lateral, length, width, splay|phase), seed, heat]
type Rib = [number, number, [number, number, number, number], number, number];
const FEAT: [number, number, number][] = [];
for (let k = 0; k < NF; k++) {
  const s = (k + 0.5) / NF;
  FEAT.push([s, 0.6 + 0.5 * smooth(0.3, 0.85, s) - 0.12 * smooth(0.9, 1, s), 0.06 + 1.05 * s ** 1.6]);
}
const RIBS: Rib[] = [[0, 1, [0, 0, 0, 0], 0.1, 1]];
for (const side of [1, -1]) {
  RIBS.push([1, side, [0, 0, 0.14, 0], 0.3 + side * 0.1, 1]);
  for (let k = 0; k < NF; k++) RIBS.push([2, side, [FEAT[k][0], FEAT[k][1], 0.28 - 0.06 * FEAT[k][0], FEAT[k][2]], 0.7 + k * 0.53 + side * 0.21, 1 - 0.1 * FEAT[k][0]]);
  for (let k = 0; k < NCV; k++) {
    const s = ((k + 0.3) / NCV) * 0.8;
    RIBS.push([2, side, [s, 0.34 + 0.08 * s, 0.32, 0.12 + 0.5 * s], 4.1 + k * 0.61 + side * 0.33, 1.05]);
  }
}
for (let i = 0; i < NT; i++) {
  const o = (i - (NT - 1) / 2) / ((NT - 1) / 2);
  RIBS.push([3, 1, [o * 0.17, 2.6 - 0.9 * Math.abs(o) ** 1.2, 0.14 - 0.035 * Math.abs(o), i * 1.3], 1.1 + i * 0.7, 1]);
}
for (let i = 0; i < NCR; i++) RIBS.push([4, 1, [(i - 1) * 0.07, 0.42 + 0.12 * (1 - Math.abs(i - 1)), 0.09, i * 2.1], 2.3 + i * 0.4, 1]);
const NR = RIBS.length;

// --- CPU mirrors of the wing (to place emitters) ---
const clamp01 = (x: number) => Math.min(1, Math.max(0, x));
function armFlat(s: number, k: number, out: THREE.Vector3): THREE.Vector3 {
  return out.set(SX + 1.4 * s * (0.3 + 0.7 * k), 0.02 * s, 0.1 + 0.2 * Math.sin(Math.PI * Math.min(s * 1.15, 1)) - 0.45 * s * s * s);
}
function foldW(p: THREE.Vector3, beta: number): THREE.Vector3 {
  const dx = p.x - SX, dz = p.z - 0.1, c = Math.cos(beta), s = Math.sin(beta);
  p.x = SX + dx * c + dz * s;
  p.z = 0.1 - dx * s + dz * c;
  return p;
}
function flapW(p: THREE.Vector3, lag: number, ph: number, amp: number, dih: number): THREE.Vector3 {
  const dx = p.x - SX, se = clamp01(dx / 1.7), x = ph - 1.1 * se - 1.6 * lag;
  const th = dih * (0.6 + 0.4 * se) + amp * (Math.sin(x) + 0.22 * Math.sin(2 * x)) * (0.45 + 0.75 * se);
  const c = Math.cos(th), s = Math.sin(th), y = p.y;
  p.x = SX + dx * c - y * s;
  p.y = dx * s + y * c;
  return p;
}

// --- TSL: the wing, the fire ramp ---
const tArm = (s: Expr, k: Expr): Expr => vec3(float(SX).add(s.mul(1.4).mul(mix(0.3, 1, k))), s.mul(0.02), float(0.1).add(sin(min(s.mul(1.15), 1).mul(Math.PI)).mul(0.2)).sub(s.mul(s).mul(s).mul(0.45)));
function tFold(p: Expr, beta: Expr): Expr {
  const dx = p.x.sub(SX), dz = p.z.sub(0.1), c = cos(beta), s = sin(beta);
  return vec3(dx.mul(c).add(dz.mul(s)).add(SX), p.y, float(0.1).sub(dx.mul(s)).add(dz.mul(c)));
}
function tFlap(p: Expr, lag: Expr, ph: Expr, amp: Expr, dih: Expr): Expr {
  const dx = p.x.sub(SX), se = clamp(dx.div(1.7), 0, 1);
  const x = ph.sub(se.mul(1.1)).sub(lag.mul(1.6));
  const th = dih.mul(se.mul(0.4).add(0.6)).add(amp.mul(sin(x).add(sin(x.mul(2)).mul(0.22))).mul(se.mul(0.75).add(0.45)));
  const c = cos(th), s = sin(th);
  return vec3(dx.mul(c).sub(p.y.mul(s)).add(SX), dx.mul(s).add(p.y.mul(c)), p.z);
}
/** Hash without Sine (Dave Hoskins, MIT), as fx.wesl's hash31. */
function hash31(p: Expr): Expr {
  let p3: Expr = fract(vec3(p).mul(vec3(0.1031, 0.103, 0.0973)));
  p3 = p3.add(dot(p3, p3.yzx.add(33.33)));
  return fract(p3.xxy.add(p3.yzz).mul(p3.zyx));
}
const gauss = (x: Expr, c: number, w: number): Expr => {
  const u = float(x).sub(c).div(w);
  return exp(u.mul(u).negate());
};

export class Cast {
  kit: Kit | null = null;
  slot = -1;
  fxRib: (Ribbon | null)[] = [];
  lnRib: (Ribbon | null)[] = [];
  feathers: { fx: Ribbon | null; ln: Ribbon | null; birth: number; life: number }[] = [];
  light: number | null = null;
  trail: Trail | null = null;
  shock: (Force & { type: "shell" }) | null = null;
  shockSlot: number | null = null;
  readonly P = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
  readonly pos = new THREE.Vector3();
  readonly F = new THREE.Vector3(0, 0, 1);
  readonly U = new THREE.Vector3(0, 1, 0);
  readonly vel = new THREE.Vector3();
  readonly acc = new THREE.Vector3();
  readonly dive = new THREE.Vector3(0, 0, -1);
  s = 0; ph = 0; amp = 0; spread = 0; sweep = 0; dih = 0; bx = 0; by = 0; scale = 1; I = 0; shed = 0; flyT = 0; age = 0; flashK = 0;
}

class Kit {
  constructor(
    readonly gather: Emitter, readonly orb: Emitter, readonly launch: Emitter, readonly edge: Emitter, readonly tip: Emitter, readonly shed: Emitter,
    readonly ember: Emitter, readonly blast: Emitter, readonly spark: Emitter, readonly smoke: Emitter, readonly dust: Emitter, readonly rise: Emitter,
  ) {}
  static make(pool: ParticlePool): Kit {
    const k = (name: string) => pool.kind(`phoenix.${name}`) ?? 0;
    const blast = new Emitter(k("flame"), "sphere", 0.5, 2.0, 5.5);
    blast.lifeScale = 2.4;
    return new Kit(
      new Emitter(k("ember"), "sphere", 0.2, 0.6, 0), new Emitter(k("flame"), "sphere", 0.35, 0.5, 0), new Emitter(k("flame"), "shell", 0.5, 1.0, 4),
      new Emitter(k("flame"), "line", 0.06, 0.5, 0), new Emitter(k("wisp"), "sphere", 0.08, 0.6, 0), new Emitter(k("wisp"), "line", 0.12, 1.6, 0),
      new Emitter(k("ember"), "sphere", 0.25, 1.0, 0), blast, new Emitter(k("spark"), "sphere", 0.3, 7, 4), new Emitter(k("smoke"), "sphere", 0.6, 0.6, 0),
      new Emitter(k("dust"), "ring", 0.8, 0.6, 5), new Emitter(k("wisp"), "sphere", 0.06, 0.25, 0),
    );
  }
  clone(): Kit {
    const e = Object.values(this).map((x: Emitter) => x.clone()) as [Emitter, Emitter, Emitter, Emitter, Emitter, Emitter, Emitter, Emitter, Emitter, Emitter, Emitter, Emitter];
    return new Kit(...e);
  }
}

interface Look {
  size: number; speed: number; arc: number; swing: number; flap: number; temperature: number; intensity: number;
  flames: number; feathers: number; embers: number; tail: number; smoke: number; haze: number; scorch: number; tint: THREE.Color;
}
function look(s: Table): Look {
  return {
    size: number(s, "size", 1), speed: number(s, "speed", 9), arc: number(s, "arc", 1), swing: number(s, "swing", 1), flap: number(s, "flap", 1),
    temperature: number(s, "temperature", 1900), intensity: number(s, "intensity", 1), flames: number(s, "flames", 1), feathers: number(s, "feathers", 1),
    embers: number(s, "embers", 1), tail: number(s, "tail", 1), smoke: number(s, "smoke", 1), haze: number(s, "haze", 1), scorch: number(s, "scorch", 1),
    tint: colour(s, "tint", "#ffffff"),
  };
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _c = new THREE.Vector3(), _q = new THREE.Vector3(), _R = new THREE.Vector3();
const _v = new THREE.Vector3(), _dF = new THREE.Vector3();
const UP = new THREE.Vector3(0, 1, 0);

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const base = Kit.make(fx.pool);
  const S = fx.shared;
  // bird slots: 5 vec4s each
  const slotV = () => Array.from({ length: SLOTS }, () => new THREE.Vector4(0, -100, 0, 0));
  const UA = slotV(), UF = slotV(), UU = slotV(), UW = slotV(), UT = slotV();
  const nA = uniformArray(UA, "vec4"), nF = uniformArray(UF, "vec4"), nU = uniformArray(UU, "vec4"), nW = uniformArray(UW, "vec4"), nT = uniformArray(UT, "vec4");
  const owner: (Cast | null)[] = new Array(SLOTS).fill(null);

  const hotC = (temp: Expr): Expr => S.blackbody(temp.mul(1.45)).mul(0.95);
  const ramp = (h: Expr, temp: Expr): Expr => {
    const hot = hotC(temp), mid = S.blackbody(temp).mul(0.5), cool = S.blackbody(temp.mul(0.7)).mul(0.2);
    return select(h.lessThan(0.5), mix(cool, mid, h.mul(2)), mix(mid, hot, h.mul(2).sub(1)));
  };

  const birdPath = (widthK: number) => (t: Expr, r: { p0: Expr; p1: Expr; p2: Expr; p3: Expr }): Expr => {
    const mode: Expr = int(r.p0.x.add(0.5));
    const b: Expr = int(r.p0.y.add(0.5));
    const A: Expr = nA.element(b), F: Expr = nF.element(b), Uu: Expr = nU.element(b), W: Expr = nW.element(b), T: Expr = nT.element(b);
    const p1 = r.p1;
    const k = W.x, beta = float(1).sub(k).mul(1.3).add(W.y.mul(0.6));
    const bob = sin(F.w.add(1.7)).mul(0.035);
    // body
    const q0 = vec3(0, sstep(0.5, 0.82, t).mul(0.2).sub(sstep(0.84, 1, t).mul(0.06)).sub(gauss(t, 0.35, 0.2).mul(0.04)).add(bob.mul(sstep(0.4, 1, t))), t.mul(1.34).sub(0.5));
    const w0 = float(1).sub(t).mul(0.09).add(gauss(t, 0.36, 0.17).mul(0.26)).add(gauss(t, 0.8, 0.075).mul(0.19)).mul(float(1).sub(sstep(0.86, 1, t)));
    // wing edge (1) and feather (2)
    const len = p1.y.mul(mix(0.55, 1, k)), an = p1.w.mul(mix(0.15, 1, k)).add(t.mul(0.18));
    const fEdge = tArm(t, k);
    const fFeat = tArm(p1.x, k).add(vec3(0, -0.01, -0.02)).add(vec3(sin(an), t.mul(-0.05), cos(an).negate()).mul(len.mul(t)));
    const isEdge = mode.equal(1);
    const fl = select(isEdge, fEdge, fFeat), lag = select(isEdge, float(0), len.mul(t));
    const qw = tFlap(tFold(fl, beta), lag, F.w, Uu.w, W.z);
    const q12 = vec3(qw.x.mul(r.p0.z), qw.y.add(bob.mul(0.3)), qw.z);
    const w12 = select(isEdge, p1.z.mul(float(1).sub(t.mul(0.6))), p1.z.mul(sstep(0, 0.2, t)).mul(float(1).sub(t.mul(t).mul(0.75))));
    // tail (3)
    const ph3 = p1.w.add(S.time.mul(5));
    const q3x = p1.x.mul(t).mul(1.3).add(sin(t.mul(4.5).sub(ph3)).mul(0.16).mul(t).mul(t).mul(abs(p1.x).mul(4).add(1))).add(T.x.mul(t.mul(t).mul(p1.y)));
    const q3y = t.mul(-0.05).add(cos(t.mul(3.5).sub(ph3.mul(0.8))).mul(0.12).mul(t).mul(t)).add(T.y.mul(t.mul(t).mul(p1.y)));
    const q3 = vec3(q3x, q3y, float(-0.45).sub(p1.y.mul(t)));
    const w3 = p1.z.mul(float(1).sub(t).mul(0.45).add(gauss(t, 0.8, 0.12).mul(1.25))).mul(float(1).sub(sstep(0.92, 1, t)));
    // crest (4)
    const ph4 = p1.w.add(S.time.mul(9));
    const q4 = vec3(0, bob.add(0.21), 0.56).add(vec3(p1.x.mul(t), t.mul(0.07).add(t.mul(t).mul(0.14)).add(sin(t.mul(6).sub(ph4)).mul(0.035).mul(t)), p1.y.negate().mul(t)));
    const w4 = p1.z.mul(pow(max(float(1).sub(t), 0), 0.8)).mul(sstep(0, 0.12, t));
    const q = select(mode.equal(0), q0, select(mode.lessThanEqual(2), q12, select(mode.equal(3), q3, q4)));
    const w = select(mode.equal(0), w0, select(mode.lessThanEqual(2), w12, select(mode.equal(3), w3, w4))).mul(widthK).mul(A.w);
    const Rw = cross(Uu.xyz, F.xyz);
    return vec4(A.xyz.add(Rw.mul(q.x).add(Uu.xyz.mul(q.y)).add(F.xyz.mul(q.z)).mul(A.w)), w);
  };

  const birdHeat = (f: RibbonFrag): Expr => {
    const mode: Expr = int(f.p0.x.add(0.5)), u = f.uv.x;
    return select(mode.equal(0), float(0.97).sub(sstep(0.85, 1, u).mul(0.3)),
      select(mode.equal(1), float(0.95).sub(u.mul(0.3)),
        select(mode.equal(2), mix(0.78, 0.12, pow(u, 0.8)).mul(f.p2.y),
          select(mode.equal(3), mix(0.75, 0.1, u).add(gauss(u, 0.8, 0.08).mul(0.35)), float(0.8).sub(u.mul(0.65))))));
  };
  const birdFlame = (f: RibbonFrag): Expr => {
    const u = f.uv.x, v = f.uv.y, seed = f.p2.x;
    const n = S.noise3(vec3(u.mul(0.45).sub(S.time.mul(0.42)).add(seed), abs(v).mul(0.06).add(seed.mul(0.37)), S.time.mul(0.03)));
    const n2 = S.noise3(vec3(u.mul(1.1).sub(S.time.mul(0.9)).add(seed.mul(1.7)), v.mul(0.09), seed.add(0.5)));
    return n.mul(0.6).add(n2.mul(0.4));
  };
  const birdG = (f: RibbonFrag, fl: Expr): Expr => {
    const v = f.uv.y, av = abs(v);
    const edge = sstep(0, 0.45, float(1).sub(av).sub(fl.sub(0.45).mul(1.2)));
    return edge.mul(fl.mul(1.1).add(0.45)).mul(exp(v.mul(v).mul(-1.4)));
  };

  const ribbons = (name: string, path: (t: Expr, r: { p0: Expr; p1: Expr; p2: Expr; p3: Expr }) => Expr, max: number, segments: number, emission: (f: RibbonFrag) => Expr, media?: (f: RibbonFrag) => Expr): AnalyticRibbons =>
    fx.trails.ribbons({ name, path, max, segments, emission, media });

  const birdFx = ribbons("Phoenix (glow)", birdPath(1.6), NR * SLOTS, 40,
    (f) => {
      const fl = birdFlame(f), g = birdG(f, fl);
      const h = clamp(birdHeat(f).add(fl.sub(0.5).mul(0.45)).sub(abs(f.uv.y).mul(0.45)), 0, 1);
      return ramp(h, f.p2.z).mul(f.color).mul(g).mul(f.aa);
    },
    (f) => {
      const a = min(birdG(f, birdFlame(f)).mul(0.42), 0.7).mul(f.aa);
      return vec4(S.emit(vec3(0.05, 0.032, 0.02)).mul(a), a);
    });
  const birdLn = ribbons("Phoenix (cores)", birdPath(0.12), NR * SLOTS, 40, (f) => {
    const v = f.uv.y, core = exp(v.mul(v).mul(-5)).mul(birdFlame(f).mul(0.7).add(0.55));
    return ramp(clamp(birdHeat(f).add(0.1), 0, 1), f.p2.z).mul(f.color).mul(core).mul(f.aa);
  });

  const featherPath = (widthK: number) => (t: Expr, r: { p0: Expr; p1: Expr; p2: Expr; p3: Expr }): Expr => {
    const age = mod(S.time.sub(r.p0.w).add(3600), 3600), kd = r.p2.w;
    const e = float(1).sub(exp(kd.negate().mul(age))).div(kd);
    const s = r.p3.z;
    const fl = float(1).sub(exp(age.mul(-1.5)));
    const cx = r.p0.x.add(r.p1.x.mul(e)).add(sin(age.mul(3.1).add(s.mul(7))).mul(0.25).mul(fl));
    const cz = r.p0.z.add(r.p1.z.mul(e)).add(cos(age.mul(2.7).add(s.mul(5))).mul(0.25).mul(fl));
    const cy = max(r.p0.y.add(r.p1.y.mul(e)).sub(r.p2.x.mul(age.sub(e))), 0.06);
    const sp: Expr = normalize(hash31(s.mul(17).add(3.1)).sub(0.5).add(1e-3));
    const k0: Expr = normalize(r.p1.xyz.add(vec3(0, 1e-3, 0)));
    const ang = r.p2.y.mul(e).add(sin(age.mul(2.3).add(s.mul(3))).mul(0.7).mul(fl));
    const c = cos(ang), sn = sin(ang);
    const ax: Expr = k0.mul(c).add(cross(sp, k0).mul(sn)).add(sp.mul(sp.dot(k0)).mul(float(1).sub(c)));
    const bend = normalize(cross(ax, sp).add(1e-4));
    const L = r.p3.x;
    const w = r.p3.y.mul(sstep(0, 0.25, t)).mul(float(1).sub(t.mul(t).mul(t))).mul(widthK);
    return vec4(vec3(cx, cy, cz).add(ax.mul(t.sub(0.55).mul(L))).add(bend.mul(t.sub(0.5).mul(t.sub(0.5)).mul(L).mul(0.35))), w);
  };
  const featherParts = (f: RibbonFrag) => {
    const age = mod(S.time.sub(f.p0.w).add(3600), 3600), b = clamp(age.div(f.p1.w), 0, 1);
    const u = f.uv.x, v = f.uv.y, av = abs(v);
    const n = S.noise3(vec3(u.mul(0.35).add(f.p3.z), v.mul(0.05), age.mul(0.08)));
    const front = float(1.08).sub(b.mul(1.3)).add(n.sub(0.5).mul(0.35));
    const vis = sstep(front.add(0.03), front.sub(0.08), u).mul(sstep(0, 0.06, age));
    const ember = gauss(u.sub(front), 0, 0.05).mul(sstep(0, 0.15, b)).mul(float(1).sub(sstep(0.85, 1, b)));
    const heat = clamp(f.p3.w.mul(float(0.62).sub(b.mul(0.4))).add(n.sub(0.5).mul(0.3)), 0, 1);
    const barbs = sin(u.mul(9).sub(av.mul(1.6)).mul(6.2831853).add(f.p3.z.mul(3))).mul(0.38).add(0.62);
    const vane = exp(v.mul(v).mul(-1.6)).mul(mix(1, barbs, sstep(0.08, 0.3, av)));
    return { age, u, v, n, front, vis, ember, heat, vane };
  };
  const featFx = ribbons("Phoenix feathers (glow)", featherPath(1.25), NFB, 12,
    (f) => {
      const p = featherParts(f);
      return ramp(p.heat, f.p2.z).mul(p.vane).mul(p.vis).mul(0.8).add(hotC(f.p2.z).mul(p.ember).mul(0.9)).mul(f.color).mul(f.aa);
    },
    (f) => {
      const p = featherParts(f);
      const charB = sstep(p.front.sub(0.02), p.front.add(0.04), p.u).mul(float(1).sub(sstep(p.front.add(0.06), p.front.add(0.3).add(p.n.mul(0.2)), p.u)));
      const flake = step(0.38, S.noise3(vec3(p.u.mul(3).add(f.p3.z), p.v.mul(0.25), 0)));
      const a = clamp(p.vane.mul(p.vis).mul(0.4).add(p.vane.mul(charB).mul(flake).mul(0.75)).mul(sstep(0, 0.06, p.age)).mul(f.aa), 0, 1);
      return vec4(S.emit(vec3(0.035, 0.028, 0.024)).mul(a), a);
    });
  const featLn = ribbons("Phoenix feathers (cores)", featherPath(0.12), NFB, 12, (f) => {
    const p = featherParts(f);
    return ramp(clamp(p.heat.add(0.2), 0, 1), f.p2.z).mul(p.vis).add(hotC(f.p2.z).mul(p.ember).mul(2)).mul(f.color).mul(exp(p.v.mul(p.v).mul(-4))).mul(f.aa);
  });

  const L = (fx: Fx, st: Cast): EffectLight | null => (st.light === null ? null : fx.lights.get(st.light));
  const lightColor = (l: Look, t: number, out = new THREE.Color()) => blackbodyRGB(t, out).multiply(l.tint);

  function writeBird(st: Cast, l: Look): void {
    const i = st.slot;
    if (i < 0) return;
    UA[i].set(st.pos.x, st.pos.y, st.pos.z, st.scale);
    UF[i].set(st.F.x, st.F.y, st.F.z, st.ph);
    UU[i].set(st.U.x, st.U.y, st.U.z, st.amp);
    UW[i].set(st.spread, st.sweep, st.dih, 0);
    UT[i].set(st.bx, st.by, 0, 0);
    const I = st.I * l.intensity;
    for (let r = 0; r < NR; r++) {
      const a = st.fxRib[r], b = st.lnRib[r];
      if (a) a.intensity = I * (RIBS[r][0] === 3 ? 0.9 : 1);
      if (b) b.intensity = I * 1.3;
    }
  }
  function setRib(h: Ribbon | null, R: Rib, slot: number, l: Look): Ribbon | null {
    if (!h) return null;
    const p1 = R[2];
    h.p0.set(R[0], slot, R[1], 0);
    h.p1.set(p1[0], p1[1] * (R[0] === 3 ? l.tail : 1), p1[2], p1[3]);
    h.p2.set(R[3], R[4], l.temperature, 0);
    h.color.copy(l.tint);
    h.intensity = 0;
    return h;
  }
  function acquireBird(st: Cast, l: Look): void {
    st.slot = owner.indexOf(null);
    if (st.slot < 0) return;
    owner[st.slot] = st;
    st.fxRib = RIBS.map((r) => setRib(birdFx.acquire(), r, st.slot, l));
    st.lnRib = RIBS.map((r) => setRib(birdLn.acquire(), r, st.slot, l));
  }
  function releaseBird(st: Cast): void {
    for (const r of st.fxRib) r?.release();
    for (const r of st.lnRib) r?.release();
    st.fxRib = [];
    st.lnRib = [];
    if (st.slot >= 0) {
      owner[st.slot] = null;
      UA[st.slot].set(0, -100, 0, 0);
    }
    st.slot = -1;
  }
  function toWorld(st: Cast, q: THREE.Vector3, out: THREE.Vector3): THREE.Vector3 {
    _R.crossVectors(st.U, st.F);
    return out.copy(st.pos).addScaledVector(_R, q.x * st.scale).addScaledVector(st.U, q.y * st.scale).addScaledVector(st.F, q.z * st.scale);
  }
  function featherPoint(st: Cast, side: number, k: number, t: number, out: THREE.Vector3): THREE.Vector3 {
    const s = FEAT[k][0], len = FEAT[k][1] * (0.55 + 0.45 * st.spread), an = FEAT[k][2] * (0.15 + 0.85 * st.spread) + 0.18 * t;
    armFlat(s, st.spread, _q);
    _q.x += Math.sin(an) * len * t;
    _q.y += -0.01 - 0.05 * t * len * t;
    _q.z += -0.02 - Math.cos(an) * len * t;
    flapW(foldW(_q, (1 - st.spread) * 1.3 + st.sweep * 0.6), len * t, st.ph, st.amp, st.dih);
    _q.x *= side;
    return toWorld(st, _q, out);
  }
  function tailPoint(st: Cast, l: Look, t: number, out: THREE.Vector3): THREE.Vector3 {
    const len = 2.6 * l.tail;
    _q.set(st.bx * t * t * len, -0.05 * t + st.by * t * t * len, -0.45 - len * t);
    return toWorld(st, _q, out);
  }
  function spawnFeather(fx: Fx, st: Cast, l: Look, pos: THREE.Vector3, vel: THREE.Vector3, life: number, len: number, width: number, heat: number): void {
    const birth = S.time.value as number;
    const seed = fx.rand() * 100, fall = 0.5 + 0.7 * fx.rand(), spin = (fx.rand() - 0.5) * 9, drag = 2.2 + 1.6 * fx.rand();
    const set = (h: Ribbon | null, gain: number) => {
      if (!h) return null;
      h.p0.set(pos.x, pos.y, pos.z, birth);
      h.p1.set(vel.x, vel.y, vel.z, life);
      h.p2.set(fall, spin, l.temperature, drag);
      h.p3.set(len, width, seed, heat);
      h.color.copy(l.tint);
      h.intensity = l.intensity * gain;
      return h;
    };
    const f = { fx: set(featFx.acquire(), 1), ln: set(featLn.acquire(), 1.4), birth, life };
    if (f.fx || f.ln) st.feathers.push(f);
  }
  function releaseAll(fx: Fx, st: Cast): void {
    releaseBird(st);
    if (st.light !== null) fx.lights.release(st.light);
    st.light = null;
    st.trail?.release();
    st.trail = null;
    if (st.shockSlot !== null) fx.pool.removeForce(st.shockSlot);
    st.shockSlot = null;
    st.shock = null;
    for (const f of st.feathers) { f.fx?.release(); f.ln?.release(); }
    st.feathers = [];
  }
  function bezier(st: Cast, s: number, out: THREE.Vector3): THREE.Vector3 {
    const u = 1 - s;
    return out.copy(st.P[0]).multiplyScalar(u * u * u).addScaledVector(st.P[1], 3 * u * u * s).addScaledVector(st.P[2], 3 * u * s * s).addScaledVector(st.P[3], s * s * s);
  }
  function bezierD(st: Cast, s: number, out: THREE.Vector3): THREE.Vector3 {
    const u = 1 - s;
    out.subVectors(st.P[1], st.P[0]).multiplyScalar(3 * u * u);
    out.addScaledVector(_c.subVectors(st.P[2], st.P[1]), 6 * u * s);
    return out.addScaledVector(_c.subVectors(st.P[3], st.P[2]), 3 * s * s);
  }
  function orient(st: Cast, dt: number, rate: number): void {
    _dF.copy(st.F);
    if (st.vel.lengthSq() > 1e-6) st.F.lerp(_a.copy(st.vel).normalize(), 1 - Math.exp(-dt * 14)).normalize();
    _b.copy(UP).addScaledVector(st.F, -st.F.y);
    if (_b.lengthSq() < 0.04) _b.copy(st.U).addScaledVector(st.F, -st.U.dot(st.F));
    _b.normalize();
    _R.crossVectors(_b, st.F);
    const roll = THREE.MathUtils.clamp(Math.atan2(st.acc.dot(_R), 9.8) * 0.8, -0.9, 0.9);
    _b.multiplyScalar(Math.cos(roll)).addScaledVector(_R, Math.sin(roll));
    st.U.lerp(_b, 1 - Math.exp(-dt * rate));
    st.U.addScaledVector(st.F, -st.U.dot(st.F)).normalize();
    if (dt > 0) {
      _dF.subVectors(st.F, _dF).divideScalar(dt);
      _R.crossVectors(st.U, st.F);
      const k = 1 - Math.exp(-dt * 5);
      st.bx += (THREE.MathUtils.clamp(-_dF.dot(_R) * 0.18, -0.4, 0.4) - st.bx) * k;
      st.by += (THREE.MathUtils.clamp(-_dF.dot(st.U) * 0.18, -0.4, 0.4) - st.by) * k;
    }
  }
  function splat(fx: Fx, x: number, z: number, radius: number, heat: number, char: number, pattern: string, seed: number, x2 = x, z2 = z, width = 0): void {
    fx.ground.splat({ x, z, radius, heat, char, pattern, seed, x2, z2, width });
  }

  function charge(fx: Fx, c: CastCtx, st: Cast, l: Look, e: Kit, dt: number): void {
    const k = clamp01(c.t / c.durations.charge), f = c.from;
    const a = c.age * 8;
    e.gather.pos.copy(f).addScaledVector(_a.set(Math.sin(a), 0.25 * Math.sin(a * 0.5), Math.cos(a)), 1.2 - 0.5 * k);
    e.gather.vel.subVectors(f, e.gather.pos).multiplyScalar(2.8).addScaledVector(_a.set(Math.cos(a), 0, -Math.sin(a)), 2.4);
    fx.pool.rate(e.gather, 220 * l.embers, dt);
    e.orb.pos.copy(f); e.orb.radius = 0.15 + 0.3 * k; e.orb.vel.set(0, 0.5, 0); e.orb.sizeScale = 0.6 * l.size * (0.4 + k);
    fx.pool.rate(e.orb, 160 * l.flames * (0.3 + k), dt);
    st.pos.copy(f).addScaledVector(UP, 0.1 * k);
    bezierD(st, 0, st.F).normalize().lerp(UP, 0.55).normalize();
    st.U.copy(UP).addScaledVector(st.F, -UP.dot(st.F)).normalize();
    st.scale = 1.2 * l.size * (0.55 + 0.45 * smooth(0, 1, k));
    st.spread = 0.1 * k; st.sweep = 0; st.dih = 1.15; st.amp = 0.12 * k; st.ph += TAU * 1.2 * dt;
    st.I = 1.1 * smooth(0.05, 1, k) ** 1.5;
    writeBird(st, l);
    const li = L(fx, st);
    if (li) { li.pos.copy(f); li.intensity = 14 * k * l.intensity; }
  }

  function fly(fx: Fx, c: CastCtx, st: Cast, l: Look, e: Kit, dt: number): void {
    const s = st.s;
    st.flyT += dt;
    const climb = 1 - smooth(0.24, 0.36, s), hook = smooth(0.56, 0.66, s) * (1 - smooth(0.78, 0.86, s)), strike = smooth(0.8, 0.9, s);
    const open = smooth(0, 0.3, st.flyT);
    st.spread = Math.min(1.08, open * 1.12 - 0.08 * smooth(0.25, 0.45, st.flyT)) + 0.06 * strike;
    st.sweep = 0.35 * hook - 0.8 * strike;
    st.dih = 1.15 * (1 - open) + 0.12 + 0.35 * hook + 0.12 * strike;
    st.amp = l.flap * (0.95 * climb + 0.14 * (1 - climb) * (1 - hook) * (1 - strike) + 0.55 * hook) * open * (1 - strike);
    st.ph += TAU * dt * (2.4 * climb + 1.0 * (1 - climb) + 1.2 * hook) * Math.max(0.3, l.flap);
    st.I = 1.1;
    st.scale = 1.2 * l.size;
    orient(st, dt, 7);
    writeBird(st, l);
    for (let side = -1; side <= 1; side += 2) {
      featherPoint(st, side, 0, 0.95, e.shed.pos); featherPoint(st, side, NF - 1, 0.95, e.shed.end);
      e.shed.vel.copy(st.vel).multiplyScalar(0.12); fx.pool.rate(e.shed, 150 * l.flames, dt);
      featherPoint(st, side, NF - 1, 1, e.tip.pos);
      e.tip.vel.copy(st.vel).multiplyScalar(0.35); fx.pool.rate(e.tip, 70 * l.embers, dt);
    }
    tailPoint(st, l, 0.85, e.ember.pos);
    e.ember.radius = 0.35 * l.size; e.ember.vel.copy(st.vel).multiplyScalar(0.2); fx.pool.rate(e.ember, 120 * l.embers, dt);
    toWorld(st, _q.set(0, 0.02, 0.2), e.edge.pos); toWorld(st, _q.set(0, 0, -0.5), e.edge.end);
    e.edge.vel.copy(st.vel).multiplyScalar(0.7); e.edge.sizeScale = 0.9 * l.size; fx.pool.rate(e.edge, 420 * l.flames, dt);
    st.shed -= dt * 7 * l.feathers;
    if (st.shed <= 0) {
      st.shed += 1;
      const side = fx.rand() < 0.5 ? -1 : 1, k = Math.min(NF - 1, Math.floor(fx.rand() * NF));
      featherPoint(st, side, k, 0.6, _b);
      _v.copy(st.vel).multiplyScalar(0.2).add(_a.set(fx.rand() - 0.5, 0.6 + fx.rand(), fx.rand() - 0.5));
      spawnFeather(fx, st, l, _b, _v, 1.1 + 0.6 * fx.rand(), 0.32 * l.size, 0.09 * l.size, 0.85);
    }
    st.trail?.push(st.pos);
    const li = L(fx, st);
    if (li) { li.pos.copy(st.pos); li.intensity = 18 * l.intensity * (0.85 + 0.15 * Math.sin(c.age * 23)); }
  }

  function explode(fx: Fx, c: CastCtx, st: Cast, l: Look, e: Kit): void {
    const pos = c.pos, x = pos.x, z = pos.z;
    e.blast.pos.copy(pos); e.blast.radius = 0.6 * l.size; e.blast.vel.set(0, 1.8, 0); e.blast.sizeScale = 1.7 * l.size; fx.pool.burst(e.blast, 150 * l.flames * l.size);
    e.spark.pos.copy(pos); e.spark.vel.set(0, 1.5, 0); fx.pool.burst(e.spark, 600 * l.embers);
    e.ember.pos.copy(pos); e.ember.radius = 0.6 * l.size; e.ember.vel.set(0, 2.5, 0); fx.pool.burst(e.ember, 350 * l.embers);
    e.smoke.pos.copy(pos).setY(pos.y + 0.6 * l.size); e.smoke.radius = l.size; e.smoke.vel.set(0, 0.9, 0); e.smoke.sizeScale = l.size; fx.pool.burst(e.smoke, 110 * l.smoke);
    e.dust.pos.set(x, 0.15, z); e.dust.sizeScale = l.size; fx.pool.burst(e.dust, 110 * l.size);
    const n = Math.round(44 * l.feathers);
    for (let i = 0; i < n; i++) {
      const a = fx.rand() * TAU, y = 0.15 + 0.85 * fx.rand(), ring = Math.sqrt(Math.max(0, 1 - y * y));
      _v.set(Math.cos(a) * ring, y, Math.sin(a) * ring).multiplyScalar((5 + 7 * fx.rand()) * Math.sqrt(l.size)).addScaledVector(st.dive, 3);
      spawnFeather(fx, st, l, _b.copy(pos).addScaledVector(_v, 0.03), _v, 1.7 + 1.5 * fx.rand(), (0.38 + 0.25 * fx.rand()) * l.size, (0.1 + 0.06 * fx.rand()) * l.size, 0.8 + 0.2 * fx.rand());
    }
    st.shock = { type: "shell", pos: pos.clone(), radius: 0.3, width: 1.2, strength: 60 * l.size };
    st.shockSlot = fx.pool.addForce(st.shock);
    st.age = 0;
    fx.shocks.spawn({ pos: new THREE.Vector3(x, 0.05, z), radius0: 0.4, radius1: 7 * l.size, duration: 0.55, thickness: 0.8, distortion: 0.04 * l.haze, intensity: 0, ground: true });
    fx.shocks.spawn({ pos: pos.clone(), radius0: 0.4, radius1: 5 * l.size, duration: 0.4, thickness: 0.8, distortion: 0.03 * l.haze, intensity: 0, ground: false });
    const sc = l.scorch * l.size, fwd = st.dive, rx = fwd.z, rz = -fwd.x;
    splat(fx, x, z, 1.6 * sc, 1.1, 0.9, "noise", c.seed % 97);
    for (let side = -1; side <= 1; side += 2) {
      for (let i = 0; i < 5; i++) {
        const ang = -0.2 + i * 0.28, len = (3.1 - 0.35 * i) * sc;
        const ax = rx * side * Math.cos(ang) - fwd.x * Math.sin(ang), az = rz * side * Math.cos(ang) - fwd.z * Math.sin(ang);
        splat(fx, x + ax * 0.4 * sc, z + az * 0.4 * sc, 0.2 * sc, 0.75, 1.0, "line", (((c.seed + i * 7 + side) % 89) + 89) % 89, x + ax * len, z + az * len, (0.26 - 0.03 * i) * sc);
      }
    }
    splat(fx, x - fwd.x * 0.3, z - fwd.z * 0.3, 0.2 * sc, 0.6, 0.9, "line", c.seed % 61, x - fwd.x * 2.6 * sc, z - fwd.z * 2.6 * sc, 0.22 * sc);
    fx.impacts.add("scorch", pos.clone(), 3.2 * l.size, 1, 9, lightColor(l, l.temperature));
    const li = L(fx, st);
    if (li) { li.intensity = 45 * l.intensity; li.range = 15 * l.size; li.pos.copy(pos).setY(pos.y + 0.5); }
    st.flashK = Math.max(st.flashK, fx.reduced ? Math.min(0.08 * l.intensity, 0.15) : 0.08 * l.intensity);
    fx.shake += 0.55;
    if (!fx.reduced) { fx.kick.addPunch(3.5, 0.09); fx.hitstop(0.06); }
    for (const t of fx.targets) {
      const d = Math.hypot(t.pos.x - x, t.pos.z - z), R = 3.2 * l.size;
      if (d < R) fx.mark(t.object, (s) => (s.burn = Math.max(s.burn, 1.3 - d / R)));
    }
  }

  function after(fx: Fx, c: CastCtx, st: Cast, l: Look, e: Kit, dt: number): void {
    st.age += dt;
    const a = st.age;
    if (c.phase === "impact" && st.slot >= 0) {
      const k = clamp01(a / c.durations.impact), g = 1 - (1 - k) * (1 - k);
      st.scale = 1.2 * l.size * (1 + 1.5 * g);
      st.spread = 1.12; st.sweep = -0.95 * (1 - g) - 0.2 * g; st.dih = 0.3 + 0.25 * g; st.amp = 0;
      st.pos.addScaledVector(UP, dt * 2.5 * (1 - k));
      st.I = 1.5 * (1 - k * k) * (1 - k);
      writeBird(st, l);
    }
    if (st.shock) {
      if (a > 0.6) {
        if (st.shockSlot !== null) fx.pool.removeForce(st.shockSlot);
        st.shock = null;
        st.shockSlot = null;
      } else {
        st.shock.radius = 0.3 + 11 * l.size * a;
        st.shock.strength = 60 * l.size * (1 - a / 0.6);
      }
    }
    const li = L(fx, st);
    if (li) {
      li.intensity *= Math.exp(-dt / 0.32);
      if (c.phase === "linger") li.intensity = Math.max(li.intensity, 4 * l.intensity * (0.85 + 0.15 * Math.sin(c.age * 17)) * Math.max(0, 1 - c.t / c.durations.linger));
    }
    if (c.phase !== "linger") return;
    const t = c.t;
    if (t < 2.2) {
      e.smoke.pos.set(c.pos.x, c.pos.y + 1.2 * l.size + 0.8 * t, c.pos.z); e.smoke.radius = 0.6 * l.size; e.smoke.vel.set(0, 0.8, 0); e.smoke.sizeScale = l.size; fx.pool.rate(e.smoke, 12 * l.smoke, dt);
    }
    if (t > 0.6 && t < 2.4) {
      const k = smooth(0.6, 1.2, t) * (1 - smooth(1.8, 2.4, t)), ang = t * 9, r = 0.5 * l.size * (1 - 0.4 * (t - 0.6));
      e.rise.pos.set(c.pos.x + Math.cos(ang) * r, 0.15 + 0.9 * (t - 0.6), c.pos.z + Math.sin(ang) * r);
      e.rise.vel.set(-Math.sin(ang) * 1.5, 2.2, Math.cos(ang) * 1.5);
      fx.pool.rate(e.rise, 140 * l.embers * k, dt);
      e.ember.pos.set(c.pos.x, 0.2, c.pos.z); e.ember.radius = 0.5 * l.size; e.ember.vel.set(0, 1.4, 0); fx.pool.rate(e.ember, 60 * l.embers * k, dt);
    }
  }

  return {
    newCast: () => new Cast(),

    phase(s, fx, c, st, p: Phase) {
      const l = look(s);
      retint(fx.pool, "phoenix", HOT_KINDS, l.temperature, l.tint);
      if (p === "charge") {
        releaseAll(fx, st);
        st.kit = base.clone();
        st.s = 0; st.ph = 0; st.flyT = 0; st.bx = st.by = 0; st.shed = 0; st.age = 0; st.flashK = 0;
        st.vel.set(0, 0, 0); st.acc.set(0, 0, 0);
        st.F.set(0, 0, 1); st.U.set(0, 1, 0);
        const D = Math.max(2, c.from.distanceTo(c.to));
        _a.subVectors(c.to, c.from).setY(0);
        if (_a.lengthSq() < 1e-4) _a.set(0, 0, -1);
        _a.normalize();
        st.dive.copy(_a).negate();
        _R.crossVectors(_a, UP).normalize();
        st.P[0].copy(c.from);
        st.P[1].copy(c.from).addScaledVector(UP, 3 * l.arc).addScaledVector(_R, 3.6 * l.swing).addScaledVector(_a, 0.85 * D);
        st.P[2].copy(c.to).addScaledVector(UP, 2.8 * l.arc).addScaledVector(_R, 1.6 * l.swing).addScaledVector(_a, 5.5);
        st.P[3].copy(c.to);
        st.pos.copy(c.from);
        acquireBird(st, l);
        st.light = fx.lights.acquire();
        const li = L(fx, st);
        if (li) { li.range = 10; li.intensity = 0; li.shadows = true; lightColor(l, l.temperature, li.color); }
      } else if (p === "release") {
        fx.shake += 0.14;
        const e = st.kit ?? base;
        e.launch.pos.copy(c.from); e.launch.sizeScale = l.size; e.launch.vel.set(0, 1.5, 0); fx.pool.burst(e.launch, 90 * l.flames);
        e.ember.pos.copy(c.from); e.ember.vel.set(0, 2, 0); fx.pool.burst(e.ember, 120 * l.embers);
        st.trail = fx.trails.acquire();
        const t = st.trail;
        if (t) { t.width = 0.16 * l.size; t.intensity = 2.2 * l.intensity; t.glow = 3.5; t.glowIntensity = 0.25; t.fadeTime = 0.45; t.spacing = 0.15; t.distortion = 0.08 * l.haze; lightColor(l, l.temperature * 1.2, t.color); }
      } else if (p === "impact") {
        st.trail?.release();
        st.trail = null;
        st.age = 0;
        explode(fx, c, st, l, st.kit ?? (st.kit = base.clone()));
      } else if (p === "linger") releaseBird(st);
      else if (p === "done") releaseAll(fx, st);
    },

    travel(s, _fx, c, st, dt) {
      const l = look(s);
      const ds = bezierD(st, st.s, _b).length();
      const v = l.speed * (0.8 + 0.6 * st.s * st.s) * (0.55 + 0.45 * smooth(0, 0.35, c.t)) * (1 - 0.35 * smooth(0.85, 1, st.s));
      st.s = Math.min(1, st.s + (v * dt) / Math.max(ds, 1e-3));
      _a.copy(st.pos);
      bezier(st, st.s, st.pos);
      _v.subVectors(st.pos, _a).divideScalar(Math.max(dt, 1e-4));
      if (dt > 0) st.acc.lerp(_c.subVectors(_v, st.vel).divideScalar(dt), 1 - Math.exp(-dt * 6));
      st.vel.copy(_v);
      c.pos.copy(st.pos);
      c.vel.copy(st.vel);
      return st.s >= 1 || c.t > c.durations.sustain;
    },

    update(s, fx, c, st, dt) {
      const l = look(s);
      const e = st.kit ?? (st.kit = base.clone());
      const now = S.time.value as number;
      st.feathers = st.feathers.filter((f) => {
        if ((now - f.birth + 3600) % 3600 <= f.life) return true;
        f.fx?.release();
        f.ln?.release();
        return false;
      });
      if (c.phase === "charge") charge(fx, c, st, l, e, dt);
      else if (c.phase === "travel") fly(fx, c, st, l, e, dt);
      else after(fx, c, st, l, e, dt);
      st.flashK *= Math.exp(-dt * 7);
      fx.kick.level += st.flashK;
    },
  };
}
