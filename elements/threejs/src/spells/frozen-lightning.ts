// Frozen Lightning for three.js games (hybrid, ice + lightning): a bolt that freezes into a
// crystal lattice with its light trapped inside, then shatters. See the Z3D engine's
// frozen_lightning.rs for the description; the two are kept alike. Ported from Ultra Elements'
// frozen-lightning.js (MIT, see the pack's LICENSE-ultra-elements). Settings, presets, timings and
// kinds are in frozen-lightning.spell.toml.

import * as THREE from "three/webgpu";
import {
  abs, attribute, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, cos, cross, dFdx, dFdy, dot, exp, float, floor, fract, fwidth, length,
  max, mix, normalize, pow, reflect, refract, select, sin, smoothstep, step, uniform, varying, vec2, vec3, vec4, viewportSharedTexture,
} from "three/tsl";
import type { Bolt } from "../bolts";
import type { Expr } from "../fx";
import { lnoise, pcg, urand } from "../noise";
import { Emitter, type ParticlePool } from "../pool";
import { beerLambert, fresnel } from "../scene";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import { sceneLight } from "../volumes";

const MAIN_SEG = 28, BR_SEG = 8, SUB_SEG = 4, MAX_BR = 8, MAX_SUB = 6, MAX_SPUR = 44;
const MAX_CRYSTALS = MAIN_SEG + MAX_BR * BR_SEG + MAX_SUB * SUB_SEG + MAX_SPUR;
const VPC = 72;
const LATTICES = 2, N_CHARGE = 3, MAX_CRAWL = 6;
const STRIKE = 0.16;
const TAU = Math.PI * 2;
const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
/** smoothstep that tolerates reversed edges. */
const ss = (e0: number, e1: number, x: Expr): Expr => {
  const k = clamp(x.sub(e0).div(e1 - e0), 0, 1);
  return k.mul(k).mul(float(3).sub(k.mul(2)));
};

// Hash without Sine (Dave Hoskins, MIT), as fx.wesl's.
const hash31 = (p: Expr): Expr => {
  const a: Expr = fract(vec3(p).mul(vec3(0.1031, 0.103, 0.0973)));
  const p3: Expr = a.add(dot(a, a.yzx.add(33.33)));
  return fract(p3.xxy.add(p3.yzz).mul(p3.zyx));
};
const hash33 = (q: Expr): Expr => {
  const a: Expr = fract(q.mul(vec3(0.1031, 0.103, 0.0973)));
  const p3: Expr = a.add(dot(a, a.yxz.add(33.33)));
  return fract(p3.xxy.add(p3.yxx).mul(p3.zyx));
};

// --- a mirror of the bolt's path (PCG hashes, piecewise-linear lattice noise) ----------------
const _T = new THREE.Vector3(), _Ub = new THREE.Vector3(), _Vb = new THREE.Vector3();
const UP = new THREE.Vector3(0, 1, 0), RIGHT = new THREE.Vector3(1, 0, 0);
function frame(T: THREE.Vector3): void {
  _Ub.crossVectors(T, Math.abs(T.y) < 0.99 ? UP : RIGHT).normalize();
  _Vb.crossVectors(T, _Ub);
}
function boltPath(A: THREE.Vector3, B: THREE.Vector3, t: number, seed: number, jag: number, freq: number, octaves: number, freeEnd: number, out: THREE.Vector3): THREE.Vector3 {
  _T.subVectors(B, A);
  const L = _T.length();
  _T.multiplyScalar(1 / Math.max(L, 1e-6));
  frame(_T);
  let n1 = 0, n2 = 0, amp = 1, f = freq;
  for (let k = 0; k < octaves; k++) {
    const s = pcg((seed + Math.imul(k, 0x9e3779b9)) >>> 0);
    n1 += amp * lnoise(t * f, s);
    n2 += amp * lnoise(t * f, (s ^ 0x5bd1e995) >>> 0);
    amp *= 0.5;
    f *= 2;
  }
  const env = L * jag * Math.sqrt(Math.max(Math.sin(Math.PI * t * (1 - 0.5 * freeEnd)), 0));
  return out.lerpVectors(A, B, t).addScaledVector(_Ub, n1 * env).addScaledVector(_Vb, n2 * env);
}
function deviate(T: THREE.Vector3, h: number, out: THREE.Vector3): THREE.Vector3 {
  const th = ((25 + 25 * urand(h + 1)) * Math.PI) / 180, ph = TAU * urand(h + 2);
  frame(T);
  return out.copy(T).multiplyScalar(Math.cos(th)).addScaledVector(_Ub, Math.sin(th) * Math.cos(ph)).addScaledVector(_Vb, Math.sin(th) * Math.sin(ph));
}

interface Lattice {
  mesh: THREE.Mesh;
  geo: THREE.BufferGeometry;
  attrs: THREE.BufferAttribute[];
  pos: THREE.BufferAttribute; chunk: THREE.BufferAttribute; axis: THREE.BufferAttribute; info: THREE.BufferAttribute; vel: THREE.BufferAttribute;
  n: number;
  maxFront: number;
  free: boolean;
  freeze: THREE.UniformNode<"vec4", THREE.Vector4>;
  trap: THREE.UniformNode<"vec4", THREE.Vector4>;
}

class Emitters {
  mote!: Emitter; eMote!: Emitter; tMote!: Emitter; mist!: Emitter; lineMist!: Emitter; glint!: Emitter; lineGlint!: Emitter; shard!: Emitter; chip!: Emitter; spark!: Emitter; lineSpark!: Emitter;
  constructor(pool: ParticlePool | null, from?: Emitters) {
    const names = ["mote", "eMote", "tMote", "mist", "lineMist", "glint", "lineGlint", "shard", "chip", "spark", "lineSpark"] as const;
    if (from) {
      for (const n of names) this[n] = from[n].clone();
      return;
    }
    const k = (n: string) => pool!.kind(`frozen-lightning.${n}`) ?? 0;
    this.mote = new Emitter(k("ice_mote"), "shell", 1.3, 0.1, -2.2);
    this.eMote = new Emitter(k("lightning_mote"), "shell", 1.8, 0.2, 0);
    this.tMote = new Emitter(k("ice_mote"), "shell", 1.6, 0.3, -1.2);
    this.mist = new Emitter(k("mist"), "sphere", 0.3, 0.3, 0);
    this.lineMist = new Emitter(k("mist"), "line", 0.12, 0.25, 0);
    this.glint = new Emitter(k("glint"), "sphere", 0.2, 3.5, 2);
    this.lineGlint = new Emitter(k("glint"), "line", 0.15, 2.5, 0);
    this.shard = new Emitter(k("shard"), "line", 0.12, 1.8, 2.5);
    this.chip = new Emitter(k("chip"), "line", 0.1, 2.2, 2);
    this.spark = new Emitter(k("spark"), "sphere", 0.15, 6, 3);
    this.lineSpark = new Emitter(k("spark"), "line", 0.05, 2.5, 0);
  }
}

interface Look {
  intensity: number; branches: number; jag: number; thickness: number; spurs: number; freeze: number; hold: number; shatter: number;
  mist: number; glints: number; frost: number; core: THREE.Color; glow: THREE.Color; tint: THREE.Color;
}

function look(s: Table): Look {
  return {
    intensity: number(s, "intensity", 1), branches: number(s, "branches", 6), jag: number(s, "jag", 0.12), thickness: number(s, "thickness", 1),
    spurs: number(s, "spurs", 1), freeze: number(s, "freeze", 1), hold: number(s, "hold", 1), shatter: number(s, "shatter", 1),
    mist: number(s, "mist", 1), glints: number(s, "glints", 1), frost: number(s, "frost", 1),
    core: colour(s, "core", "#e6f4ff"), glow: colour(s, "glow", "#4fc8ff"), tint: colour(s, "tint", "#a8dcff"),
  };
}

export class Cast {
  em: Emitters | null = null;
  lattice: Lattice | null = null;
  bolt: number | null = null;
  charge: (number | null)[] = [null, null, null];
  crawl: number[] = [];
  L1: number | null = null;
  L2: number | null = null;
  l1Line = false;
  A = new THREE.Vector3();
  B = new THREE.Vector3();
  g = new THREE.Vector3();
  front = new THREE.Vector3();
  speed = 10;
  mainLen = 1;
  strikes = 0;
  frozen = false;
  reseed = 0;
  nextSplat = 0;
  pulseT = 0;
  flash = 0;
}

export function spell(_file: SpellFile, fx0: Fx): Spell<Cast> {
  const emitters = new Emitters(fx0.pool);
  const shared = fx0.shared;
  const uLook = uniform(new THREE.Vector4(1.31, 1, 1, 3));
  const uAbsorb = uniform(new THREE.Vector3()), uInscat = uniform(new THREE.Vector3()), uGlow = uniform(new THREE.Vector3()), uCore = uniform(new THREE.Vector3());
  const sunDir = new THREE.Vector3(0, 1, 0), sunColor = new THREE.Vector3(1, 1, 1), ambient = new THREE.Vector3(0.1, 0.1, 0.12);
  const uSunDir = uniform(sunDir), uSunColor = uniform(sunColor), uAmbient = uniform(ambient);

  function applyLook(l: Look): void {
    const t = l.tint;
    uAbsorb.value.set(-Math.log(Math.max(t.r, 0.01)), -Math.log(Math.max(t.g, 0.01)), -Math.log(Math.max(t.b, 0.01))).multiplyScalar(6);
    uInscat.value.set(t.r * t.r, t.g * t.g, t.b * t.b).multiplyScalar(0.6);
    uGlow.value.set(l.glow.r, l.glow.g, l.glow.b).multiplyScalar(3);
    uCore.value.set(l.core.r, l.core.g, l.core.b).multiplyScalar(4);
    uLook.value.set(1.31, l.frost, l.glints, 3);
  }

  function makeLattice(i: number): Lattice {
    const NV = MAX_CRYSTALS * VPC;
    const geo = new THREE.BufferGeometry();
    const attr = (name: string, size: number) => {
      const a = new THREE.BufferAttribute(new Float32Array(NV * size), size);
      a.setUsage(THREE.DynamicDrawUsage);
      geo.setAttribute(name, a);
      return a;
    };
    const pos = attr("position", 3), chunk = attr("aChunk", 4), axis = attr("aAxis", 4), info = attr("aInfo", 4), vel = attr("aVel", 3);
    geo.setDrawRange(0, 0);
    const freeze = uniform(new THREE.Vector4(0, 0.12, -1, 0.25)), trap = uniform(new THREE.Vector4());
    const shatter = vec4(7, 9.8, 0, 0);

    // vertex: grow when the front passes, later fly off the lattice
    const aChunk: Expr = attribute("aChunk", "vec4"), aAxis: Expr = attribute("aAxis", "vec4"), aInfo: Expr = attribute("aInfo", "vec4"), aVel: Expr = attribute("aVel", "vec3");
    const position: Expr = attribute("position", "vec3");
    const rotateAxis = (p: Expr, k: Expr, a: Expr) => p.mul(cos(a)).add(cross(k, p).mul(sin(a))).add(k.mul(dot(k, p)).mul(float(1).sub(cos(a))));
    const front = freeze.x.sub(aChunk.w);
    const g = clamp(front.div(freeze.y), 0, 1), u = g.sub(1);
    const grown = position.sub(aChunk.xyz).mul(max(u.mul(u).mul(u).mul(2.70158).add(u.mul(u).mul(1.70158)).add(1), 0));
    const s = freeze.z.sub(aChunk.w.mul(freeze.w));
    const flying = freeze.z.greaterThanEqual(0).and(s.greaterThan(0));
    const h = hash31(aInfo.x.mul(917).add(3.1));
    const k = normalize(h.sub(0.5).add(1e-3));
    const ang = shatter.x.mul(s).mul(h.x.add(0.4));
    const pFly = rotateAxis(grown, k, ang).mul(float(1).sub(smoothstep(0.45, 1.25, s.add(h.y.mul(0.35)))));
    const axFly = rotateAxis(aAxis.xyz, k, ang);
    const cFly0 = aChunk.xyz.add(aVel.mul(s));
    const cFly = vec3(cFly0.x, max(cFly0.y.sub(shatter.y.mul(0.5).mul(s).mul(s)), aAxis.w.mul(0.5)), cFly0.z);
    const p = select(flying, pFly, grown);
    const c = select(flying, cFly, aChunk.xyz);
    const ax = select(flying, axFly, aAxis.xyz);
    const world = c.add(p);
    const vWorld: Expr = varying(world), vRest: Expr = varying(position.sub(aChunk.xyz)), vFront: Expr = varying(front), vRadius: Expr = varying(aAxis.w), vSeed: Expr = varying(aInfo.x);
    const vCentre: Expr = varying(c), vAxis: Expr = varying(ax), vKind: Expr = varying(aInfo.z);

    const m = new THREE.MeshBasicNodeMaterial();
    m.transparent = true;
    m.depthWrite = true;
    m.side = THREE.FrontSide;
    m.fog = false;
    m.positionNode = world;
    const col = (() => {
      const dx: Expr = dFdx(vWorld), dy: Expr = dFdy(vWorld);
      const N0: Expr = normalize(cross(dx, dy));
      const V: Expr = normalize(cameraPosition.sub(vWorld));
      const N: Expr = select(dot(N0, V).lessThan(0), N0.negate(), N0);
      const NoV: Expr = max(dot(N, V), 1e-3);
      const thick = vRadius.mul(2).mul(NoV.mul(0.65).add(0.35));
      // refraction of the scene: where the refracted ray is after the crystal's thickness
      const R = refract(V.negate(), N, float(1).div(uLook.x));
      const clip = cameraProjectionMatrix.mul(cameraViewMatrix).mul(vec4(vWorld.add(R.mul(thick.mul(uLook.w))), 1));
      const ndc = clip.xy.div(clip.w);
      const ruv = clamp(vec2(ndc.x.mul(0.5).add(0.5), float(0.5).sub(ndc.y.mul(0.5))), 0.002, 0.998);
      const bg = viewportSharedTexture(ruv).rgb;
      const Tr = beerLambert(uAbsorb, thick);
      const NoL = max(dot(N, uSunDir), 0);
      const H: Expr = normalize(uSunDir.add(V));
      const a2 = float(0.0016 * 0.0016);
      const nh = max(dot(N, H), 0);
      const dd = nh.mul(nh).mul(a2.sub(1)).add(1);
      const D = a2.div(dd.mul(dd).mul(Math.PI));
      const Vs = float(0.5).div(mix(NoV.mul(NoL).mul(2), NoL.add(NoV), 0.0016));
      const sunSpec = D.mul(Vs).mul(NoL).mul(Math.PI);
      const irr = uAmbient.add(uSunColor.mul(NoL));
      const irrOmni = uAmbient.add(uSunColor.mul(0.5));
      // the trapped lightning: a filament along each crystal's axis
      const rd = V.negate(), w = vCentre.sub(cameraPosition), cx = cross(rd, vAxis);
      const lc = length(cx);
      const dist = select(lc.greaterThan(1e-4), abs(dot(w, cx)).div(lc), length(cross(w, rd)));
      const pix = length(fwidth(vWorld));
      const isFil = step(vKind, 1.5);
      const fw0 = vRadius.mul(select(vKind.greaterThan(0.5), 0.24, 0.32)), fw = max(fw0, pix);
      const hw0 = fw0.mul(0.3), hw = max(hw0, pix.mul(0.7));
      const fil = exp(dist.mul(dist).div(fw.mul(fw)).negate()).mul(fw0.div(fw)).mul(isFil);
      const hot = exp(dist.mul(dist).div(hw.mul(hw)).negate()).mul(hw0.div(hw)).mul(isFil);
      const pd = vFront.sub(trap.y).mul(6);
      const pulse = exp(pd.mul(pd).negate());
      const fresh = exp(max(vFront, 0).mul(-7)).mul(trap.w);
      const trapped = trap.x.add(pulse.mul(4));
      const nn = shared.noise3v(vRest.mul(8).add(vSeed.mul(7)));
      const g1 = float(1).sub(NoV);
      const frost0 = smoothstep(0.55, 0.85, nn.r.add(g1.mul(g1).mul(0.25))).mul(uLook.y);
      const frost = clamp(frost0.add(g1.mul(g1).mul(g1).mul(g1).mul(0.4).mul(uLook.y)), 0, 1);
      const F = fresnel(NoV, 0.02);
      const r = reflect(V.negate(), N);
      const refl = uAmbient.mul(mix(0.35, 1.2, clamp(r.y.mul(0.5).add(0.5), 0, 1)));
      const own = uInscat.mul(irrOmni).mul(0.5).mul(float(1).sub(dot(Tr, vec3(0.3333))));
      const body = bg.mul(Tr).add(shared.emit(own)).mul(float(1).sub(F));
      const surf = shared.emit(refl.mul(F).add(uSunColor.mul(F).mul(sunSpec))).mul(float(1).sub(frost.mul(0.7)));
      const rime = vec3(0.86, 0.94, 1).mul(irr).mul(0.8).add(uGlow.mul(trapped.mul(0.35).add(fresh)));
      const base = mix(body.add(surf), shared.emit(rime), frost.mul(0.7));
      const gq = vRest.mul(60);
      const gh = hash33(floor(gq).add(floor(V.mul(5)).mul(17)).add(vSeed.mul(31)));
      const tw = pow(sin(shared.time.mul(7).add(gh.y.mul(60))).mul(0.5).add(0.5), 6);
      const spot = ss(0.35, 0, length(fract(gq).sub(0.5).sub(gh.sub(0.5).mul(0.4))));
      const glint = step(0.9, gh.x).mul(spot).mul(tw).mul(ss(1.2, 0.4, length(fwidth(gq)))).mul(uLook.z);
      const crack = ss(0.035, 0, abs(nn.g.sub(0.5))).mul(smoothstep(0.3, 0.6, nn.r)).mul(trap.z);
      const inner = NoV.mul(NoV).mul(NoV).mul(0.3);
      const light = uGlow.mul(fil.add(inner).mul(trapped).add(fresh.mul(fil.mul(4).add(1.5))).add(crack.mul(9))).add(uCore.mul(hot).mul(trap.x.mul(2).add(pulse.mul(6)).add(fresh.mul(3))));
      return base.add(shared.emit(irr.mul(6).mul(glint))).add(shared.emit(light));
    })();
    m.colorNode = vec4(col, 1);
    const mesh = new THREE.Mesh(geo, m);
    mesh.name = `Frozen lightning lattice ${i}`;
    mesh.frustumCulled = false;
    mesh.visible = false;
    mesh.renderOrder = 4;
    fx0.scene.add(mesh);
    return { mesh, geo, attrs: [pos, chunk, axis, info, vel], pos, chunk, axis, info, vel, n: 0, maxFront: 0, free: true, freeze, trap };
  }
  const lattices = Array.from({ length: LATTICES }, (_, i) => makeLattice(i));
  const takeLattice = () => lattices.find((L) => L.free && ((L.free = false), true)) ?? null;
  const dropLattice = (L: Lattice | null) => {
    if (L) {
      L.mesh.visible = false;
      L.free = true;
    }
  };

  // --- the crystal writer ---
  const V3 = () => new THREE.Vector3();
  const ring0 = Array.from({ length: 6 }, V3), ring1 = Array.from({ length: 6 }, V3);
  const _u = V3(), _c = V3(), _e1 = V3(), _e2 = V3(), _t0 = V3(), _t1 = V3(), _n = V3(), _ab = V3(), _ac = V3(), _cv = V3(), _vel = V3();
  let W: Lattice | null = null, Wv = 0, Wtf = 0, Wseed = 0, Wkind = 0, Wr = 0, Whl = 0;
  function vert(p: THREE.Vector3): void {
    const L = W!, i = Wv++;
    (L.pos.array as Float32Array).set([p.x, p.y, p.z], i * 3);
    (L.chunk.array as Float32Array).set([_c.x, _c.y, _c.z, Wtf], i * 4);
    (L.axis.array as Float32Array).set([_u.x, _u.y, _u.z, Wr], i * 4);
    (L.info.array as Float32Array).set([Wseed, Whl, Wkind, 0], i * 4);
    (L.vel.array as Float32Array).set([_vel.x, _vel.y, _vel.z], i * 3);
  }
  function tri(a: THREE.Vector3, b: THREE.Vector3, c: THREE.Vector3): void {
    _n.crossVectors(_ab.subVectors(b, a), _ac.subVectors(c, a));
    _cv.addVectors(a, b).add(c).multiplyScalar(1 / 3).sub(_c);
    if (_n.dot(_cv) >= 0) {
      vert(a); vert(b); vert(c);
    } else {
      vert(a); vert(c); vert(b);
    }
  }
  function crystal(L: Lattice, a: THREE.Vector3, b: THREE.Vector3, r: number, tf: number, kind: number, rnd: () => number, lineA: THREE.Vector3, lineB: THREE.Vector3, force: number): void {
    if (L.n >= MAX_CRYSTALS) return;
    _u.subVectors(b, a);
    const len = Math.max(_u.length(), 1e-3);
    _u.multiplyScalar(1 / len);
    _c.addVectors(a, b).multiplyScalar(0.5);
    const hl = len * 0.5, tl = r * (kind === 2 ? 2.5 : 1.1), tw = rnd() * TAU;
    frame(_u);
    _e1.copy(_Ub);
    _e2.copy(_Vb);
    for (let k = 0; k < 6; k++) {
      const ang = tw + (k * Math.PI) / 3, rr = r * (0.88 + 0.24 * rnd());
      ring0[k].copy(_c).addScaledVector(_u, -hl).addScaledVector(_e1, Math.cos(ang) * rr).addScaledVector(_e2, Math.sin(ang) * rr);
      ring1[k].copy(_c).addScaledVector(_u, hl).addScaledVector(_e1, Math.cos(ang) * rr * (kind === 2 ? 0.6 : 0.92)).addScaledVector(_e2, Math.sin(ang) * rr * (kind === 2 ? 0.6 : 0.92));
    }
    _t0.copy(_c).addScaledVector(_u, -(hl + tl * (0.5 + 0.5 * rnd())));
    _t1.copy(_c).addScaledVector(_u, hl + tl * (0.7 + 0.6 * rnd()));
    _ab.subVectors(lineB, lineA);
    const h = Math.min(1, Math.max(0, _ac.subVectors(_c, lineA).dot(_ab) / Math.max(_ab.lengthSq(), 1e-6)));
    _vel.copy(_c).sub(_ab.multiplyScalar(h).add(lineA)).setY(0);
    if (_vel.lengthSq() < 1e-4) _vel.set(rnd() - 0.5, 0, rnd() - 0.5);
    _vel.normalize().multiplyScalar(1.2 + 2.4 * rnd());
    _vel.x += (rnd() - 0.5) * 1.6;
    _vel.z += (rnd() - 0.5) * 1.6;
    _vel.y = 0.8 + 2.2 * rnd();
    _vel.multiplyScalar(force);
    W = L; Wv = L.n * VPC; Wtf = tf; Wseed = rnd(); Wkind = kind; Wr = r; Whl = hl + tl;
    for (let k = 0; k < 6; k++) {
      const j = (k + 1) % 6;
      tri(ring0[k], ring0[j], ring1[j]);
      tri(ring0[k], ring1[j], ring1[k]);
      tri(ring1[k], ring1[j], _t1);
      tri(ring0[j], ring0[k], _t0);
    }
    L.n++;
    L.maxFront = Math.max(L.maxFront, tf);
  }

  const MP = Array.from({ length: MAIN_SEG + 1 }, V3), BP = Array.from({ length: BR_SEG + 1 }, V3);
  const brA = Array.from({ length: MAX_BR }, V3), brB = Array.from({ length: MAX_BR }, V3), brSeed = new Uint32Array(MAX_BR), brLen = new Float32Array(MAX_BR), brTf = new Float32Array(MAX_BR);
  const _a = V3(), _b = V3(), _d = V3(), _q0 = V3(), _sB = V3(), _dir = V3();
  function spur(L: Lattice, a: THREE.Vector3, b: THREE.Vector3, r: number, tf: number, rnd: () => number, A: THREE.Vector3, B: THREE.Vector3, force: number): void {
    _u.subVectors(b, a).normalize();
    frame(_u);
    const ph = rnd() * TAU, el = 0.6 + 0.6 * rnd();
    _dir.copy(_Ub).multiplyScalar(Math.cos(ph)).addScaledVector(_Vb, Math.sin(ph)).multiplyScalar(Math.sin(el)).addScaledVector(_u, Math.cos(el));
    _a.lerpVectors(a, b, 0.2 + 0.6 * rnd());
    _b.copy(_a).addScaledVector(_dir, (2.2 + 3 * rnd()) * r);
    crystal(L, _a, _b, r * (0.3 + 0.15 * rnd()), tf, 2, rnd, A, B, force);
  }
  function buildLattice(L: Lattice, h: Bolt, A: THREE.Vector3, B: THREE.Vector3, l: Look, d: Cast, rnd: () => number): void {
    L.n = 0;
    L.maxFront = 0;
    const jag = h.jag, L0 = A.distanceTo(B), seed = pcg(h.seed >>> 0), bseed = h.branchSeed >>> 0;
    const nb = Math.min(MAX_BR, h.branches), ns = nb ? Math.min(MAX_SUB, h.subBranches) : 0;
    const th = l.thickness, force = l.shatter;
    for (let i = 0; i <= MAIN_SEG; i++) boltPath(A, B, i / MAIN_SEG, seed, jag, 2, 7, 0, MP[i]);
    let len = 0;
    for (let i = 0; i < MAIN_SEG; i++) len += MP[i].distanceTo(MP[i + 1]);
    d.mainLen = len;
    d.speed = len / (0.55 / l.freeze);
    let fromB = len, spurs = 0;
    for (let i = 0; i < MAIN_SEG; i++) {
      const sl = MP[i].distanceTo(MP[i + 1]);
      fromB -= sl;
      const taper = 0.7 + 0.3 * Math.min(1, i / 6);
      crystal(L, MP[i], MP[i + 1], 0.11 * th * taper * (0.85 + 0.3 * rnd()), (fromB + 0.5 * sl) / d.speed, 0, rnd, A, B, force);
      if (spurs < MAX_SPUR * 0.6 && rnd() < 0.75 * l.spurs) {
        spur(L, MP[i], MP[i + 1], 0.1 * th, (fromB + 0.5 * sl) / d.speed + 0.03, rnd, A, B, force);
        spurs++;
      }
    }
    for (let bi = 0; bi < nb; bi++) {
      const bh = pcg((bseed + Math.imul(bi, 0x632be5ab)) >>> 0);
      const tb = 0.05 + 0.7 * urand(bh);
      boltPath(A, B, tb, seed, jag, 2, 7, 0, brA[bi]);
      boltPath(A, B, tb + 0.05, seed, jag, 2, 7, 0, _dir);
      _dir.sub(brA[bi]).normalize();
      const bl = (0.15 + 0.25 * urand(bh + 3)) * L0;
      brB[bi].copy(brA[bi]).addScaledVector(deviate(_dir, bh, _d), bl);
      brSeed[bi] = pcg(bh + 4); brLen[bi] = bl; brTf[bi] = ((1 - tb) * len) / d.speed;
      for (let k = 0; k <= BR_SEG; k++) boltPath(brA[bi], brB[bi], k / BR_SEG, brSeed[bi], jag * 1.3, 2, 5, 1, BP[k]);
      for (let k = 0; k < BR_SEG; k++) {
        const tf = brTf[bi] + (((k + 0.5) / BR_SEG) * bl) / d.speed;
        crystal(L, BP[k], BP[k + 1], 0.065 * th * (1 - (0.55 * k) / BR_SEG), tf, 1, rnd, A, B, force);
        if (spurs < MAX_SPUR && rnd() < 0.35 * l.spurs) {
          spur(L, BP[k], BP[k + 1], 0.06 * th, tf + 0.03, rnd, A, B, force);
          spurs++;
        }
      }
    }
    for (let j = 0; j < ns; j++) {
      const strand = 9 + j, bi = j % nb;
      const sh = pcg((bseed + Math.imul(strand, 0x2c1b3c6d)) >>> 0);
      const ts = 0.1 + 0.6 * urand(sh);
      boltPath(brA[bi], brB[bi], ts, brSeed[bi], jag * 1.3, 2, 5, 1, _q0);
      boltPath(brA[bi], brB[bi], ts + 0.1, brSeed[bi], jag * 1.3, 2, 5, 1, _dir);
      _dir.sub(_q0).normalize();
      const l2 = (0.3 + 0.3 * urand(sh + 3)) * brLen[bi];
      _sB.copy(_q0).addScaledVector(deviate(_dir, sh, _d), l2);
      const s2 = pcg(sh + 4), tf0 = brTf[bi] + (ts * brLen[bi]) / d.speed;
      for (let k = 0; k <= SUB_SEG; k++) boltPath(_q0, _sB, k / SUB_SEG, s2, jag * 1.3, 1.5, 3, 1, BP[k]);
      for (let k = 0; k < SUB_SEG; k++) crystal(L, BP[k], BP[k + 1], 0.042 * th * (1 - (0.5 * k) / SUB_SEG), tf0 + (((k + 0.5) / SUB_SEG) * l2) / d.speed, 1, rnd, A, B, force);
    }
    for (const a of L.attrs) {
      a.clearUpdateRanges();
      a.addUpdateRange(0, L.n * VPC * a.itemSize);
      a.needsUpdate = true;
    }
    L.geo.setDrawRange(0, L.n * VPC);
  }

  function bolt(fx: Fx, l: Look, a: THREE.Vector3, b: THREE.Vector3, branches: number, sub: number, jag: number, width: number, glowWidth: number, reveal: number, snap: boolean): number | null {
    return fx.bolts.acquire({
      a: a.clone(), b: b.clone(), branches, subBranches: sub, jag, width, color: l.core.clone(), glowColor: l.glow.clone().multiplyScalar(0.08),
      intensity: 0, glowWidth, reveal, snapToFloor: snap, seed: fx.seedInt(), branchSeed: fx.seedInt(),
    });
  }
  function splat(fx: Fx, x: number, z: number, radius: number, frost: number, glow: number, char: number, pattern: string, seed: number, x2 = x, z2 = z, width = 0): void {
    fx.ground.splat({ x, z, radius, frost, glow, char, pattern, seed: seed % 1000, x2, z2, width });
  }
  function shock(fx: Fx, l: Look, pos: THREE.Vector3, r0: number, r1: number, duration: number, thickness: number, distortion: number, intensity: number, ground: boolean): void {
    fx.shocks.spawn({ pos: pos.clone(), radius0: r0, radius1: r1, duration, thickness, distortion, color: l.glow.clone(), intensity, ground });
  }
  function releaseAll(fx: Fx, d: Cast): void {
    fx.bolts.release(d.bolt);
    d.bolt = null;
    for (let i = 0; i < N_CHARGE; i++) {
      fx.bolts.release(d.charge[i]);
      d.charge[i] = null;
    }
    for (const h of d.crawl) fx.bolts.release(h);
    d.crawl.length = 0;
    fx.lights.release(d.L1);
    fx.lights.release(d.L2);
    d.L1 = d.L2 = null;
    dropLattice(d.lattice);
    d.lattice = null;
  }

  function strike(fx: Fx, c: CastCtx, l: Look, d: Cast): void {
    d.A.copy(c.from);
    d.B.copy(c.to);
    if (c.target === null) d.B.y = Math.max(d.B.y, 0.02);
    d.g.set(d.B.x, 0, d.B.z);
    const nb = Math.round(l.branches);
    d.bolt = bolt(fx, l, d.A, d.B, nb, Math.min(nb, MAX_SUB), l.jag, 0.03, 12, 0, false);
    const L1 = fx.lights.get(d.L1);
    if (L1) {
      L1.pos.copy(d.A);
      L1.end = d.B.clone();
      L1.range = 14;
      L1.color.copy(l.glow).lerp(l.core, 0.4);
    }
    d.l1Line = true;
    d.lattice = takeLattice();
    const h = fx.bolts.get(d.bolt);
    if (h && d.lattice) {
      let rs = (Math.imul(c.seed | 0, 2654435761) + 12345) >>> 0;
      const rnd = () => (rs = (Math.imul(rs, 1664525) + 1013904223) >>> 0) / 4294967296;
      buildLattice(d.lattice, h, d.A, d.B, l, d, rnd);
      d.lattice.freeze.value.set(-1, 0.12 / l.freeze, -1, 0.22);
      d.lattice.trap.value.set(0, -9, 0, 0);
    } else {
      dropLattice(d.lattice);
      d.lattice = null;
      d.speed = 10;
      d.mainLen = d.A.distanceTo(d.B);
    }
  }

  function strikeBurst(fx: Fx, c: CastCtx, l: Look, d: Cast, em: Emitters): void {
    const B = d.B, g = d.g;
    d.flash = Math.max(d.flash, 0.4 * l.intensity);
    em.spark.pos.copy(B); em.spark.vel.set(0, 1, 0); fx.pool.burst(em.spark, 1400 * l.intensity);
    if (d.bolt !== null && fx.bolts.point(d.bolt, 0.75, em.lineSpark.pos)) {
      em.lineSpark.end.copy(B);
      fx.pool.burst(em.lineSpark, 300);
    }
    splat(fx, g.x, g.z, 2.2, 1.6 * l.frost, 0.9, 0.4, "lichtenberg", c.seed);
    splat(fx, g.x, g.z, 1.3, 1.8 * l.frost, 0, 0, "radial", c.seed + 11);
    fx.impacts.add("electric", B, 2.2, 1, 2, l.core);
    fx.impacts.add("frost", g, 3.4, 1, 7, l.glow);
    shock(fx, l, _a.copy(g).setY(0.04), 0.3, 4.5, 0.45, 0.5, 0.05, 1.1, true);
    fx.shake += 0.45;
    if (!fx.reduced) {
      fx.kick.addPunch(2, 0.06);
      fx.hitstop(0.05);
    }
    const L2 = fx.lights.get(d.L2);
    if (L2) {
      L2.pos.copy(B).setY(Math.max(B.y, 0.5) + 0.3);
      L2.range = 7;
      L2.intensity = 40 * l.intensity;
    }
    const n = 5, a0 = fx.rand() * TAU;
    for (let i = 0; i < n; i++) {
      const ang = a0 + (i * TAU) / n + (fx.rand() - 0.5) * 0.4, r = 0.75 + 0.25 * fx.rand();
      const height = 0.9 + 0.6 * fx.rand(), radius = 0.24 + 0.08 * fx.rand(), delay = STRIKE + 0.04 * i;
      fx.spikes.spawn({
        pos: new THREE.Vector3(g.x + Math.cos(ang) * r, 0, g.z + Math.sin(ang) * r),
        dir: new THREE.Vector3(-Math.cos(ang) * 0.35, 1, -Math.sin(ang) * 0.35),
        height, radius, material: "ice", delay, rise: 0.16, life: c.durations.impact - delay + 0.08, crumble: 0.6,
        seed: (c.seed * 31 + i * 7919) & 0xffffff,
      });
    }
    fx.targets.forEach((t, i) => {
      const dist = Math.hypot(t.pos.x - g.x, t.pos.z - g.z);
      if (i === c.target || dist < 2.2) {
        fx.mark(t.object, (st) => {
          st.shock = 1;
          st.freeze = Math.max(st.freeze, 1 - (0.3 * dist) / 2.2);
        });
      }
    });
  }

  function shatterLattice(fx: Fx, c: CastCtx, l: Look, d: Cast, em: Emitters): void {
    const A = d.A, B = d.B, g = d.g;
    fx.bolts.release(d.bolt);
    d.bolt = null;
    em.lineGlint.pos.copy(A); em.lineGlint.end.copy(B); em.lineGlint.vel.set(0, 1.5, 0); fx.pool.burst(em.lineGlint, 700 * l.glints);
    em.shard.pos.copy(B); em.shard.end.copy(A); em.shard.vel.set(0, 1.5, 0); em.shard.sizeScale = 0.8; fx.pool.burst(em.shard, 70 * l.shatter);
    em.chip.pos.copy(B); em.chip.end.copy(A); em.chip.vel.set(0, 1, 0); fx.pool.burst(em.chip, 160 * l.shatter);
    em.lineMist.pos.copy(A); em.lineMist.end.copy(B); em.lineMist.vel.set(0, -0.2, 0); em.lineMist.sizeScale = 1.2; fx.pool.burst(em.lineMist, 90 * l.mist);
    em.lineSpark.pos.copy(A); em.lineSpark.end.copy(B); fx.pool.burst(em.lineSpark, 400 * l.intensity);
    em.glint.pos.copy(B); em.glint.vel.set(0, 2, 0); fx.pool.burst(em.glint, 300 * l.glints);
    shock(fx, l, _a.copy(g).setY(0.04), 0.3, 3.6, 0.4, 0.45, 0.04, 0.9, true);
    shock(fx, l, B, 0.2, 2.6, 0.3, 0.4, 0.05, 0, false);
    fx.impacts.add("frost", g, 2.6, 0.8, 5, l.glow);
    const L1 = fx.lights.get(d.L1), L2 = fx.lights.get(d.L2);
    if (L1) L1.intensity = 28 * l.intensity;
    if (L2) {
      L2.pos.copy(B);
      L2.intensity = 25 * l.intensity;
    }
    d.flash = Math.max(d.flash, 0.14 * l.intensity);
    fx.shake += 0.35;
    if (!fx.reduced) fx.kick.addPunch(1.2, 0.06);
    d.crawl.length = 0;
    for (let i = 0; i < MAX_CRAWL; i++) {
      const ang = (i / MAX_CRAWL) * TAU + fx.rand(), len = 1.2 + 1.6 * fx.rand();
      _a.copy(g).setY(0.05);
      _b.set(g.x + Math.cos(ang) * len, 0.02, g.z + Math.sin(ang) * len);
      const h = bolt(fx, l, _a, _b, 2, 2, 0.18, 0.012, 8, 1, true);
      if (h !== null) d.crawl.push(h);
    }
    splat(fx, g.x, g.z, 1.8, 0, 0.7, 0, "lichtenberg", c.seed + 5);
    fx.targets.forEach((t, i) => {
      const dist = Math.hypot(t.pos.x - g.x, t.pos.z - g.z);
      if (i === c.target || dist < 2.5) fx.mark(t.object, (st) => (st.shock = 1));
    });
  }

  return {
    newCast: () => new Cast(),

    phase(s: Table, fx: Fx, c: CastCtx, d: Cast, p: Phase): void {
      const l = look(s);
      if (p === "charge") {
        applyLook(l);
        releaseAll(fx, d);
        d.em = new Emitters(null, emitters);
        c.durations.impact = STRIKE + 0.75 / l.freeze + l.hold;
        for (let i = 0; i < N_CHARGE; i++) d.charge[i] = bolt(fx, l, c.from, c.from, 0, 0, 0.25, 0.012, 8, 1, false);
        d.L1 = fx.lights.acquire();
        const L1 = fx.lights.get(d.L1);
        if (L1) {
          L1.range = 7; L1.intensity = 0; L1.color.copy(l.glow).lerp(l.core, 0.4); L1.end = null; L1.shadows = true;
        }
        d.L2 = fx.lights.acquire();
        const L2 = fx.lights.get(d.L2);
        if (L2) {
          L2.range = 8; L2.intensity = 0; L2.color.copy(l.glow).lerp(l.core, 0.2); L2.end = null;
        }
        d.l1Line = false; d.strikes = 0; d.frozen = false; d.reseed = 0; d.nextSplat = 0; d.pulseT = 0; d.flash = 0;
      } else if (p === "impact") {
        for (let i = 0; i < N_CHARGE; i++) {
          fx.bolts.release(d.charge[i]);
          d.charge[i] = null;
        }
        strike(fx, c, l, d);
      } else if (p === "linger") {
        if (d.em) shatterLattice(fx, c, l, d, d.em);
      } else if (p === "done") releaseAll(fx, d);
    },

    update(s: Table, fx: Fx, c: CastCtx, d: Cast, dt: number): void {
      const em = d.em;
      if (!em) return;
      const l = look(s);
      sceneLight(fx.scene, sunDir, sunColor, ambient);
      d.flash *= Math.exp(-dt * 7);
      fx.kick.level += d.flash;
      const L1 = fx.lights.get(d.L1), L2 = fx.lights.get(d.L2), age = c.age;
      if (c.phase === "charge") {
        const k = c.t / c.durations.charge;
        d.reseed -= dt;
        for (let i = 0; i < N_CHARGE; i++) {
          const h = fx.bolts.get(d.charge[i]);
          if (!h) continue;
          if (d.reseed <= 0) {
            h.a.copy(c.from).add(_a.set(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize().multiplyScalar(0.3));
            h.b.copy(c.from).add(_a.set(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize().multiplyScalar(0.3 + 0.5 * k * fx.rand()));
            h.seed = fx.seedInt();
          }
          h.intensity = 26 * l.intensity * (0.4 + 0.6 * k) * (fx.rand() < 0.75 ? 1 : 0);
        }
        if (d.reseed <= 0) d.reseed = 0.05;
        em.mote.pos.copy(c.from); em.mote.vel.set(0, 0, 0); fx.pool.rate(em.mote, 1100 * l.glints * k, dt);
        em.eMote.pos.copy(c.from); em.eMote.vel.set(0, 0, 0); fx.pool.rate(em.eMote, 900 * k, dt);
        em.mist.pos.copy(c.from); em.mist.vel.set(0, -0.4, 0); em.mist.sizeScale = 0.6; fx.pool.rate(em.mist, 60 * l.mist, dt);
        if (c.t >= d.nextSplat) {
          d.nextSplat = c.t + 0.12;
          splat(fx, c.to.x, c.to.z, 2.4 - 1.5 * k, 0.9 * l.frost * k, 0, 0, "ring", c.seed + c.t * 100, c.to.x, c.to.z, 0.35);
        }
        em.tMote.pos.set(c.to.x, 0.5, c.to.z); em.tMote.vel.set(0, 0.3, 0); fx.pool.rate(em.tMote, 500 * l.glints * k, dt);
        if (L1) {
          L1.pos.copy(c.from);
          L1.intensity = 11 * k * l.intensity * (0.8 + 0.2 * Math.sin(age * 41));
        }
        return;
      }
      const m = fx.bolts.get(d.bolt), Lt = d.lattice;
      if (c.phase === "impact") {
        const t = c.t;
        if (m) {
          if (t < 0.07) {
            m.reveal = t / 0.07;
            m.intensity = 8 * l.intensity;
          } else {
            m.reveal = 1;
            if (d.strikes === 0) {
              d.strikes = 1;
              m.intensity = 75 * l.intensity;
              strikeBurst(fx, c, l, d, em);
            } else if (d.strikes === 1 && t >= 0.12) {
              d.strikes = 2;
              m.intensity = 55 * l.intensity;
              d.flash = Math.max(d.flash, 0.2 * l.intensity);
            } else if (t < STRIKE) m.intensity *= Math.exp(-dt * 18);
            else {
              const fr = ((t - STRIKE) * d.speed) / Math.max(d.mainLen, 1);
              const strain = smooth(c.durations.impact - 0.35, c.durations.impact, t);
              const hold = 2.4 * l.intensity * (0.75 + 0.25 * Math.sin(age * 23) * Math.sin(age * 7.1)) * (1 + 2.5 * strain * fx.rand());
              m.intensity = Math.max(hold, Math.min(m.intensity, 9 * l.intensity * (1 - fr)) * (0.75 + 0.25 * fx.rand()));
            }
          }
        }
        const ft = Math.max(0, t - STRIKE);
        if (Lt) {
          Lt.mesh.visible = true;
          const fz = Lt.freeze.value;
          fz.x = t < STRIKE ? -1 : ft;
          fz.z = -1;
          d.pulseT += dt;
          if (ft > Lt.maxFront + 0.15) d.frozen = true;
          Lt.trap.value.set(
            (0.7 + 0.35 * Math.sin(age * 23) * Math.sin(age * 7.1)) * l.intensity,
            d.frozen ? ((d.pulseT * 1.4) % (Lt.maxFront + 0.8)) - 0.3 : -9,
            smooth(c.durations.impact - 0.35, c.durations.impact, t),
            1.6 * l.intensity,
          );
          const fr = Math.min(1, (ft * d.speed) / Math.max(d.mainLen, 1));
          if (t >= STRIKE && fr < 1) {
            d.front.lerpVectors(d.B, d.A, fr);
            em.glint.pos.copy(d.front); em.glint.vel.set(0, 0.5, 0); fx.pool.rate(em.glint, 900 * l.glints, dt);
            em.mist.pos.copy(d.front); em.mist.vel.set(0, -0.6, 0); em.mist.sizeScale = 0.8; fx.pool.rate(em.mist, 90 * l.mist, dt);
          }
          if (t >= STRIKE) {
            em.lineMist.pos.copy(d.B); em.lineMist.end.copy(d.front); em.lineMist.vel.set(0, -0.35, 0); em.lineMist.sizeScale = 0.9; fx.pool.rate(em.lineMist, 70 * l.mist, dt);
            em.lineGlint.pos.copy(d.B); em.lineGlint.end.copy(d.front); em.lineGlint.vel.set(0, 0.3, 0); fx.pool.rate(em.lineGlint, 140 * l.glints, dt);
          }
        }
        if (t >= STRIKE && t >= d.nextSplat) {
          d.nextSplat = t + 0.1;
          const fr = Math.min(1, (ft * d.speed) / Math.max(d.mainLen, 1));
          _a.lerpVectors(d.B, d.A, fr);
          splat(fx, d.B.x, d.B.z, 0.5, 0.55 * l.frost, 0, 0, "line", c.seed + 3, _a.x, _a.z, 0.5);
        }
        if (L1) {
          if (t < STRIKE) L1.intensity = (m ? m.intensity : 0) * 3;
          else if (d.l1Line) {
            L1.intensity *= Math.exp(-dt / 0.05);
            if (t > STRIKE + 0.2) {
              d.l1Line = false;
              L1.end = null;
              L1.intensity = 0;
              L1.range = 7;
              L1.pos.lerpVectors(d.A, d.B, 0.55).y += 0.2;
            }
          } else {
            const fr = Math.min(1, (ft * d.speed) / Math.max(d.mainLen, 1));
            L1.intensity = 4 * l.intensity * fr * (0.8 + 0.2 * Math.sin(age * 23) * Math.sin(age * 7.1));
          }
        }
        if (L2) L2.intensity = Math.max(L2.intensity * Math.exp(-dt / 0.2), 5 * l.intensity * (0.8 + 0.2 * Math.sin(age * 19) * Math.sin(age * 7.3)));
        const tgt = c.target !== null ? fx.targets[c.target] : undefined;
        if (tgt) fx.mark(tgt.object, (st) => (st.freeze = Math.max(st.freeze, 1)));
        return;
      }
      const fade = Math.max(0, 1 - c.t / c.durations.linger);
      if (Lt) {
        Lt.freeze.value.z = c.t;
        Lt.trap.value.x *= Math.exp(-dt * 6);
        Lt.trap.value.z *= Math.exp(-dt * 10);
        Lt.trap.value.w = 0;
        if (c.t > 1.4 + Lt.maxFront * 0.25) {
          dropLattice(Lt);
          d.lattice = null;
        }
      }
      for (const i of d.crawl) {
        const h = fx.bolts.get(i);
        if (!h) continue;
        h.intensity = fx.rand() < 0.45 * fade + 0.1 ? 30 * l.intensity * fade * fade : 0;
        if (fx.rand() < 0.25) h.branchSeed = fx.seedInt();
      }
      if (c.t < 1.6) {
        em.mist.pos.copy(d.g).setY(0.3); em.mist.vel.set(0, 0, 0); em.mist.sizeScale = 1.1; fx.pool.rate(em.mist, 40 * l.mist * (1 - c.t / 1.6), dt);
      }
      if (L1) L1.intensity = L1.intensity > 0.05 ? L1.intensity * Math.exp(-dt / 0.12) : 0;
      if (L2) L2.intensity = L2.intensity > 0.05 ? L2.intensity * Math.exp(-dt / 0.12) : 0;
    },
  };
}
