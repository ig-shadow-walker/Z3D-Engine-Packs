// Ember Swarm (the Z3D engine's spells/ember_swarm.rs, the same spell): thousands of homing embers
// flocking for real on the CPU swarm (swarm.ts: particle-in-cell boids, a goal field, curl
// turbulence). Embers lift off the floor and out of the focus into a folding murmuration, unwind
// into a living ribbon, wind round the target into a dense orbiting shell of hot streaks, cling and
// burn, shed into cooling flakes, then burst and drift down as ash. Every ember has its own
// blackbody temperature, flicker and long-exposure streak.
//
// Ported from Ultra Elements' ember-swarm.js (MIT, see the pack's LICENSE-ultra-elements).

import * as THREE from "three/webgpu";
import { blackbodyRGB } from "../fx";
import { Emitter, type ExternalDrawn, type Force } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import { curl3, hash31, hash41, noise3, randomOnSphere, smoothstep, Swarm, swarmHash, swarmHash2, swarmHash3, type Agent, type SwarmBehaviour } from "../swarm";
import type { Table } from "../toml";

/** Embers (the original's high tier is 128²; JavaScript runs a quarter of it). */
export const COUNT = 4096;
const CHARGE = 2.6, IMPACT = 1.6, SWOOP = 1.3, DELAY = 0.9, AFTER = 4.4;
const OWNER = "ember-swarm";
/** The usual camera's vertical projection scale (50 degrees) and picture height, for widths in pixels. */
const PROJ_Y = 2.144, VIEW_PX = 720;
const TAU = Math.PI * 2;
const ease = (x: number) => (x <= 0 ? 0 : x >= 1 ? 1 : x * x * (3 - 2 * x));
const fract = (x: number) => x - Math.floor(x);

interface U {
  time: number;
  leader: THREE.Vector4;
  leaderV: THREE.Vector3;
  target: THREE.Vector4;
  mode: THREE.Vector4;
  flock: THREE.Vector4;
  mov: THREE.Vector4;
  spawnP: THREE.Vector4;
  spawnF: THREE.Vector4;
  clock: THREE.Vector4;
  pathA: THREE.Vector4;
  pathM: THREE.Vector4;
  pathB: THREE.Vector4;
  stream: THREE.Vector4;
  dummy: THREE.Vector4;
  dummyTop: number;
  heat: THREE.Vector4;
}

const V4 = () => new THREE.Vector4();
const _eh = new THREE.Vector4();
const emberHash = (idx: number, out = _eh) => hash41(idx * 0.5772157 + 2.9, out);

function emberKelvin(u: U, idx: number, v: THREE.Vector3, st: number, age: number): number {
  const e = emberHash(idx);
  const T0 = u.heat.x * (0.74 + 0.56 * e.x * e.x), tc = 0.14 + 0.41 * e.y;
  if (st === 4) return v.x * Math.pow(1 + age / (tc * 10), -1 / 3);
  if (st === 3) return T0 * 1.12 * Math.pow(1 + age / tc, -1 / 3);
  if (st === 2) return T0 * 1.12 * Math.pow(1 + age / (tc * 3), -1 / 3);
  return T0 * u.heat.z * (1 + u.heat.y * smoothstep(1.5, 9, v.length()));
}
const restLife = (h: THREE.Vector4) => 2 + 2.2 * h.w;
function emberI(T: number): number {
  const r = T / 1500, r2 = r * r;
  return r2 * r2 * smoothstep(760, 980, T);
}

const _da = new THREE.Vector3(), _db = new THREE.Vector3();
function dummySdf(u: U, p: THREE.Vector3): number {
  const ax = u.dummy.x, ay = u.dummy.y + 0.35, az = u.dummy.z;
  const by = Math.max(u.dummyTop - 0.35, ay);
  const pa = _da.set(p.x - ax, p.y - ay, p.z - az);
  const ba = _db.set(0, by - ay, 0);
  const h = Math.min(1, Math.max(0, pa.dot(ba) / Math.max(ba.lengthSq(), 1e-6)));
  return pa.addScaledVector(ba, -h).length() - 0.35;
}
const _dp = new THREE.Vector3();
function dummyNormal(u: U, p: THREE.Vector3, out: THREE.Vector3): THREE.Vector3 {
  const e = 0.01;
  const f = (x: number, y: number, z: number) => dummySdf(u, _dp.set(p.x + x, p.y + y, p.z + z));
  out.set(f(e, 0, 0) - f(-e, 0, 0), f(0, e, 0) - f(0, -e, 0), f(0, 0, e) - f(0, 0, -e));
  return out.lengthSq() > 1e-12 ? out.normalize() : out.set(0, 1, 0);
}
function pathAt(u: U, s: number, out: THREE.Vector3): THREE.Vector3 {
  s = Math.min(1, Math.max(0, s));
  const k = s * s * (3 - 2 * s) * 0.6 + s * s * 0.4, i = 1 - k;
  return out.set(0, 0, 0).addScaledVector(_v3(u.pathA), i * i).addScaledVector(_v3b(u.pathM), 2 * i * k).addScaledVector(_v3c(u.pathB), k * k);
}
const _t1 = new THREE.Vector3(), _t2 = new THREE.Vector3(), _t3 = new THREE.Vector3();
const _v3 = (v: THREE.Vector4) => _t1.set(v.x, v.y, v.z);
const _v3b = (v: THREE.Vector4) => _t2.set(v.x, v.y, v.z);
const _v3c = (v: THREE.Vector4) => _t3.set(v.x, v.y, v.z);

class Behaviour implements SwarmBehaviour {
  u!: U;
  pool!: Fx["pool"];
  private readonly r = new THREE.Vector3();
  private readonly d = new THREE.Vector3();
  private readonly h2 = new THREE.Vector4();
  private readonly h3 = new THREE.Vector4();
  private readonly acc = new THREE.Vector3();
  private readonly w = new THREE.Vector3();
  private readonly q = new THREE.Vector3();
  private readonly o = new THREE.Vector3();
  private readonly goal = new THREE.Vector3();
  private readonly lv = new THREE.Vector3();
  private readonly P = new THREE.Vector3();
  private readonly T = new THREE.Vector3();
  private readonly S = new THREE.Vector3();
  private readonly N = new THREE.Vector3();
  private readonly dc = new THREE.Vector3();
  private readonly dEnv = new THREE.Vector3();
  private readonly rr = new THREE.Vector3();
  private readonly rs = new THREE.Vector3();
  private readonly ax = new THREE.Vector3();
  private readonly tang = new THREE.Vector3();
  private readonly n = new THREE.Vector3();
  private readonly f = new THREE.Vector3();
  private readonly b = new THREE.Vector3();

  spawn(idx: number, h: THREE.Vector4, p: THREE.Vector3, v: THREE.Vector3): void {
    const u = this.u;
    const r = hash31(idx * 1.37 + u.time * 13.1, this.r);
    const lead = _v3(u.leader);
    if (h.z < u.spawnF.w) {
      const a = r.x * TAU, R = u.spawnF.z * Math.sqrt(0.04 + 0.96 * r.y);
      p.set(u.spawnF.x + Math.cos(a) * R, 0.03, u.spawnF.y + Math.sin(a) * R);
      v.set(0, 1.4 + 2.2 * r.z, 0).addScaledVector(this.w.subVectors(lead, p).normalize(), 0.5 + r.y).add(this.q.set(-Math.sin(a) * 1.1, 0, Math.cos(a) * 1.1));
    } else {
      const d = randomOnSphere(r.x, r.y, this.d);
      p.set(u.spawnP.x, u.spawnP.y, u.spawnP.z).addScaledVector(d, u.spawnP.w * (0.4 + 0.6 * r.z));
      this.w.set(0, 1, 0).cross(d).addScalar(1e-4).normalize().multiplyScalar(2.4);
      v.copy(this.w).add(this.q.set(0, 1.8, 0)).addScaledVector(d, 1.2).add(this.o.subVectors(lead, p).normalize()).multiplyScalar(0.7 + 0.6 * h.y);
    }
  }

  step(swarm: Swarm, idx: number, h: THREE.Vector4, a: Agent, dt: number): void {
    const u = this.u, t = u.time;
    const h2 = swarmHash2(idx, this.h2), h3 = swarmHash3(idx, this.h3);
    const p = a.pos, v = a.vel;
    if (a.state === 4) {
      if (a.age > restLife(h)) a.state = 5;
      return;
    }
    if (a.state === 3) {
      const hot = smoothstep(800, 1500, emberKelvin(u, idx, v, 3, a.age));
      const wind = curl3(this.w.copy(p).multiplyScalar(0.22).add(this.q.set(0, t * 0.03, 0.4)), this.o).multiplyScalar(1.1);
      wind.add(curl3(this.w.copy(p).multiplyScalar(1.3).add(this.q.set(h.x * 5 + t * 0.25, h.y * 5 + t * 0.25, h.z * 5 + t * 0.25)), this.goal).multiplyScalar(0.7));
      wind.y += 1.3 * hot - (0.55 + 0.7 * h.y);
      v.add(this.w.subVectors(wind, v).multiplyScalar(1 - Math.exp(-(1.6 + 1.8 * h.z) * dt)));
      this.pool.forceAt(p.x, p.y, p.z, v.x, v.y, v.z, this.f);
      v.addScaledVector(this.f, u.clock.y * dt);
      p.addScaledVector(v, dt);
      if (p.y < 0.006) {
        p.y = 0.006;
        const T = emberKelvin(u, idx, v, 3, a.age);
        v.set(T, 0, 0);
        a.state = 4;
        a.age = 0;
      } else if (a.age > 14) a.state = 5;
      return;
    }
    if (a.state === 2) {
      const n = dummyNormal(u, p, this.n);
      p.addScaledVector(n, -(dummySdf(u, p) - 0.006));
      v.set(0, 0, 0);
      if (u.dummy.w < 0.5 || a.age > 1.2 + 2.2 * h3.y) {
        a.state = 3;
        a.age = 0;
        v.copy(n).multiplyScalar(0.7);
      }
      return;
    }
    // --- flying ---
    const rr = this.rr.set(p.x - u.target.x, p.y - u.target.y, p.z - u.target.z);
    if (u.clock.x >= 0 && u.clock.x > h2.z * 0.25) {
      a.state = 3;
      a.age = 0;
      const dir = this.w.set(rr.x + (h.x - 0.5) * 0.6, rr.y * 0.75 + (h.y - 0.5) * 0.6 + 0.3, rr.z + (h.z - 0.5) * 0.6).addScalar(1e-3).normalize();
      v.multiplyScalar(0.35).addScaledVector(dir, 3.5 + 8.5 * h3.y * h3.y);
      p.addScaledVector(v, dt);
      return;
    }
    const sPath = (u.pathM.w - h2.z * u.stream.x - u.pathB.w) / u.pathA.w;
    const env = smoothstep(0.82, 1.1, sPath) * u.mode.x;
    const inStream = (1 - env) * (sPath >= 0 ? 1 : 0);
    const cruise = u.mov.x * (0.75 + 0.5 * h.y);
    const acc = swarm.boids(p, v, u.flock, u.mov.w, this.acc).multiplyScalar(1 - 0.75 * inStream);
    // goal 1: a slot on a slowly folding, precessing sheet
    const tS = t * 0.62, r0 = Math.sqrt(h3.x), th = h2.z * TAU;
    const o = this.o.set(r0 * Math.cos(th), (h3.z - 0.5) * 0.16, r0 * Math.sin(th));
    o.y += 0.6 * Math.sin(2.1 * o.x + 1.3 * tS) + 0.42 * Math.sin(1.7 * o.z - 0.9 * tS + 1.7) + 0.3 * o.x * o.z * Math.sin(0.7 * tS);
    const ys = 0.5 * tS, tilt = 0.55 * Math.sin(0.42 * tS) + 0.45;
    const x0 = o.x * (1 + 0.4 * Math.sin(0.6 * tS)), z0 = o.z * (1 - 0.3 * Math.sin(0.6 * tS));
    o.x = Math.cos(ys) * x0 + Math.sin(ys) * z0;
    o.z = -Math.sin(ys) * x0 + Math.cos(ys) * z0;
    const x1 = o.x, y1 = o.y;
    o.x = Math.cos(tilt) * x1 + Math.sin(tilt) * y1;
    o.y = -Math.sin(tilt) * x1 + Math.cos(tilt) * y1;
    o.add(curl3(this.w.copy(o).multiplyScalar(0.3).add(this.q.set(0.13, tS * 0.04, 0.71)), this.f).multiplyScalar(0.2));
    const goal = this.goal.set(u.leader.x, u.leader.y, u.leader.z).addScaledVector(o, u.leader.w);
    const lv = this.lv.copy(u.leaderV);
    if (sPath > 0) {
      const P = pathAt(u, sPath, this.P);
      lv.copy(P).sub(pathAt(u, sPath - 0.02 / u.pathA.w, this.w)).divideScalar(0.02);
      const T = this.T.copy(lv).add(this.q.set(1e-4, 0, 0)).normalize();
      const S = this.S.crossVectors(T, this.q.set(0, 1, 0)).addScalar(1e-4).normalize();
      const N = this.N.crossVectors(S, T);
      const bell = Math.sin(Math.PI * Math.min(1, Math.max(0, sPath))), tw = sPath * 5.5 + t * 1.3;
      const W = u.stream.y * (0.12 + Math.sqrt(Math.max(4 * h2.z * (1 - h2.z), 0)));
      P.addScaledVector(S, Math.sin(sPath * 7 - t * 3.1) * 0.5 * bell).addScaledVector(N, Math.sin(sPath * 4.3 - t * 2.2) * 0.4 * bell);
      const k1 = (h3.x * 2 - 1) * W, k2 = (h3.z - 0.5) * W * 0.22;
      goal.copy(P).addScaledVector(S, Math.cos(tw) * k1).addScaledVector(N, Math.sin(tw) * k1).addScaledVector(N, Math.cos(tw) * k2).addScaledVector(S, -Math.sin(tw) * k2);
    }
    const dc = this.dc.subVectors(goal, p).multiplyScalar(3 + 2 * inStream);
    const dl = dc.length(), cap = cruise * (1.7 + 1.3 * inStream);
    if (dl > cap) dc.multiplyScalar(cap / dl);
    dc.add(lv);
    // goal 2: the shell
    const R = u.target.w;
    const rs = this.rs.set(rr.x, rr.y / 1.25, rr.z);
    const dist = Math.max(rs.length(), 1e-3);
    const axA = Math.floor(h3.w * 3) * 2.0944 + t * 0.23;
    const ax = this.ax.set(Math.cos(axA) * 0.62, 1, Math.sin(axA) * 0.62).normalize().add(this.q.set((h2.x - 0.5) * 0.5, (h.w - 0.5) * 0.5, (h3.y - 0.5) * 0.5)).normalize();
    if (h3.z < 0.08) ax.negate();
    const lump = noise3(this.w.copy(rs).divideScalar(dist).multiplyScalar(0.35).add(this.q.set(t * 0.06, 0, 0.31))) - 0.5;
    const stray = h2.x > 0.88;
    const shellR = R * (1 + 0.05 * Math.sin(t * 1.9 + h.x * 0.8)) * (1 + 0.8 * lump) * (stray ? 1.3 + h3.x : 0.9 + 0.2 * h3.x);
    const la = rr.dot(ax), latGoal = (h3.x - 0.5) * R * (fract(h3.w * 3) < 0.7 ? 0.7 : 1.9);
    const tang = this.tang.crossVectors(ax, rr).addScalar(1e-4).normalize();
    const vt = u.mov.y * (0.7 + 0.55 * h.w) * (stray ? 0.75 : 1);
    const dEnv = this.dEnv.copy(tang).multiplyScalar(vt).addScaledVector(rs, (shellR - dist) * 5 / dist).addScaledVector(ax, (latGoal - la) * 2.2);
    const q = this.q.copy(rr).addScaledVector(ax, -la), qr = Math.max(q.length(), 0.25);
    acc.addScaledVector(q, -((vt * vt) / qr / qr) * env);
    const lander = h2.w < u.mode.z && u.dummy.w > 0.5;
    if (lander) {
      const dd = dummySdf(u, p);
      const n = dummyNormal(u, p, this.n);
      this.b.copy(n).multiplyScalar(-Math.min(Math.max(dd * 4, 0.5), Math.max(cruise, 0.5))).addScaledVector(tang, 0.6);
      dEnv.lerp(this.b, smoothstep(1.4, 0.35, dd));
      if (dd < 0.025 && env > 0.9) {
        a.state = 2;
        a.age = 0;
        v.set(0, 0, 0);
        return;
      }
    }
    const steer = 1 + 2.2 * inStream + (2.6 - (1 + 2.2 * inStream)) * env;
    acc.add(this.w.copy(dc).lerp(dEnv, env).sub(v).multiplyScalar(u.mov.z * steer));
    acc.addScaledVector(curl3(this.w.copy(p).multiplyScalar(0.06).add(this.q.set(0, t * 0.025, 0)), this.f), u.flock.w * 2.4);
    acc.addScaledVector(curl3(this.w.set(p.x * 0.85 + h.x * 7 + t * 0.37, p.y * 0.85 + h.y * 7 + t * 0.37, p.z * 0.85 + h.z * 7 + t * 0.37), this.f), u.flock.w * (1 + 2.2 * env));
    acc.addScaledVector(curl3(this.w.set(p.x * 2.2 + h.z * 13 + t * 1.3, p.y * 2.2 + h.x * 13 + t * 1.3, p.z * 2.2 + h.y * 13 + t * 1.3), this.f), u.flock.w * 4 * env);
    let sp = v.length();
    acc.addScaledVector(v, ((cruise - sp) * 1.3 * (1 - inStream)) / Math.max(sp, 1e-3));
    if (p.y < 0.6) acc.y += (0.6 - p.y) * 26;
    this.pool.forceAt(p.x, p.y, p.z, v.x, v.y, v.z, this.f);
    acc.addScaledVector(this.f, u.clock.y);
    v.addScaledVector(acc, dt);
    sp = v.length();
    const vMax = cruise * (2.3 + 1.3 * inStream);
    if (sp > vMax) v.multiplyScalar(vMax / sp);
    p.addScaledVector(v, dt);
    if (p.y < 0.02) {
      p.y = 0.02;
      v.y -= Math.min(v.y, 0) * 1.3;
    }
    if (u.clock.z >= 0 && h2.y < u.mode.w && u.clock.z > fract(h2.y * 7.31) * u.clock.w) {
      a.state = 3;
      a.age = 0;
      v.multiplyScalar(0.45);
    }
  }
}

export class Cast {
  id = 0;
  smoke: Emitter | null = null;
  burst: Emitter | null = null;
  haze: Emitter | null = null;
  spark: Emitter | null = null;
  ph = 0; side = 1; hold = 2.4; nextSplat = 0; nextHit = 0; arrived = false; dispersed = false; tShock = 0; flash = 0;
  l0: number | null = null;
  l1: number | null = null;
  l2: number | null = null;
  vortex: (Force & { type: "vortex" }) | null = null;
  vortexSlot: number | null = null;
  shock: (Force & { type: "shell" }) | null = null;
  shockSlot: number | null = null;
  readonly lead = new THREE.Vector3();
  readonly centroid = new THREE.Vector3();
  readonly cloud0 = new THREE.Vector3();
  readonly mid = new THREE.Vector3();
  readonly tc = new THREE.Vector3();
  readonly pa = new THREE.Vector3();
}

function params(s: Table) {
  const a = colour(s, "arcane_color", "#ff2fb4");
  a.multiplyScalar(1 / Math.max(0.2126 * a.r + 0.7152 * a.g + 0.0722 * a.b, 1e-3));
  return {
    count: number(s, "count", 1), size: number(s, "size", 1), speed: number(s, "speed", 1), temperature: number(s, "temperature", 1500), glow: number(s, "glow", 1),
    exposure: number(s, "exposure", 1), arcane: number(s, "arcane", 0.2), flock: number(s, "flock", 1), turbulence: number(s, "turbulence", 1), radius: number(s, "radius", 1.05),
    hold: number(s, "hold", 2.4), shed: number(s, "shed", 0.3), cling: number(s, "cling", 0.1), haze: number(s, "haze", 1), smoke: number(s, "smoke", 1), scorch: number(s, "scorch", 1),
    arcaneColor: a, ash: colour(s, "ash", "#2a2623"),
  };
}

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const swarm = new Swarm(COUNT);
  const behaviour = new Behaviour();
  let owner = 0, next = 1;
  const drawn: ExternalDrawn[] = [];
  const kind = (name: string) => fx.pool.kind(`ember-swarm.${name}`) ?? 0;
  const u: U = { time: 0, leader: V4(), leaderV: new THREE.Vector3(), target: V4(), mode: V4(), flock: V4(), mov: V4(), spawnP: V4(), spawnF: V4(), clock: V4(), pathA: V4(), pathM: V4(), pathB: V4(), stream: V4(), dummy: V4(), dummyTop: 2, heat: V4() };
  const nK = Math.sqrt(16384 / COUNT);
  const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _h = new THREE.Vector4(), _c = new THREE.Color(), _c2 = new THREE.Color();

  const cloudAt = (c: CastCtx, d: Cast, T: number, out: THREE.Vector3) => {
    const t = Math.min(T, CHARGE), k = ease(t / 1.5);
    out.copy(c.from).lerp(d.cloud0, k);
    out.x += Math.sin(t * 1.1 + d.ph) * 0.5 * k;
    out.y += Math.sin(t * 0.8) * 0.25 * k;
    return out;
  };
  const pathCpu = (d: Cast, s: number, out: THREE.Vector3) => {
    s = Math.min(1, Math.max(0, s));
    const k = s * s * (3 - 2 * s) * 0.6 + s * s * 0.4, i = 1 - k;
    return out.set(0, 0, 0).addScaledVector(d.pa, i * i).addScaledVector(d.mid, 2 * i * k).addScaledVector(d.tc, k * k);
  };
  const releaseAll = (f: Fx, d: Cast) => {
    for (const l of [d.l0, d.l1, d.l2]) if (l !== null) f.lights.release(l);
    d.l0 = d.l1 = d.l2 = null;
    for (const s of [d.vortexSlot, d.shockSlot]) if (s !== null) f.pool.removeForce(s);
    d.vortexSlot = d.shockSlot = null;
    d.vortex = d.shock = null;
  };
  const splat = (f: Fx, x: number, z: number, radius: number, heat: number, char: number, glow: number, seed: number) => f.ground.splat({ x, z, radius, heat, char, glow, pattern: "noise", seed });

  return {
    newCast: () => new Cast(),

    phase(s, f, c, d, phase: Phase) {
      const p = params(s);
      if (phase === "charge") {
        swarm.reset();
        d.id = next++;
        owner = d.id;
        d.smoke = new Emitter(kind("smoke"), "line", 0.2, 0.3, 0);
        d.burst = new Emitter(kind("smoke"), "sphere", 0.8, 0.8, 1.6);
        d.haze = new Emitter(kind("haze"), "sphere", 1, 0.3, 0);
        d.spark = new Emitter(kind("spark"), "sphere", 0.4, 3, 2);
        d.ph = (c.seed % 100) * 0.0628;
        d.side = c.seed % 2 ? 1 : -1;
        d.hold = p.hold;
        c.durations.linger = p.hold + AFTER;
        d.nextSplat = d.nextHit = d.tShock = d.flash = 0;
        d.arrived = d.dispersed = false;
        d.l0 = f.lights.acquire();
        const L = d.l0 === null ? null : f.lights.get(d.l0);
        if (L) { L.range = 8; L.intensity = 0; L.shadows = true; }
        _a.subVectors(c.to, c.from).setY(0);
        if (_a.lengthSq() < 1e-4) _a.set(0, 0, -1);
        _a.normalize();
        d.cloud0.copy(c.from).addScaledVector(_a, 3.6);
        d.cloud0.y += 2.1;
        d.tc.set(c.to.x, c.target !== null ? 1 : Math.max(c.to.y, 0.9), c.to.z);
        d.mid.copy(d.cloud0).lerp(d.tc, 0.5);
        d.mid.x += -_a.z * d.side * 5;
        d.mid.z += _a.x * d.side * 5;
        d.mid.y += 1.2;
        cloudAt(c, d, 0, d.lead);
        d.centroid.copy(d.lead);
        cloudAt(c, d, CHARGE, d.pa);
        splat(f, c.from.x, c.from.z, 3.4, 0.08, 0.1, 0.5, c.seed % 97);
      } else if (phase === "done") {
        releaseAll(f, d);
        if (owner === d.id) {
          owner = 0;
          swarm.reset();
          f.pool.setExternal(OWNER, []);
        }
      }
    },

    update(s, f, c, d, dt) {
      if (owner !== d.id) { releaseAll(f, d); return; }
      const p = params(s), T = c.age;
      const swoop = SWOOP / Math.sqrt(p.speed), tEnv = CHARGE + swoop, tDis = CHARGE + IMPACT + d.hold, tEnd = tDis + AFTER;
      const tg = c.target !== null ? f.targets[c.target] : null;
      const R = p.radius * (0.8 + 0.2 * Math.cbrt(p.count));
      _b.copy(d.lead);
      cloudAt(c, d, T, d.lead);
      const lv = _b.subVectors(d.lead, _b).multiplyScalar(dt > 0 ? 1 / dt : 0);
      const env = ease((T - (tEnv - 0.2)) / (DELAY + 0.4)), dis = ease((T - tDis) / 0.5), shut = ease((T - tDis - 0.1) / 0.3);
      const cloudR = 0.7 + 2.5 * ease(T / 1.8);
      const heat = 0.94 + 0.06 * ease(T / CHARGE) + 0.02 * Math.sin(T * 3.1) + 0.06 * ease((T - tEnv) / 1) * (1 - dis);
      u.time = f.shared.time.value as number;
      u.leader.set(d.lead.x, d.lead.y, d.lead.z, cloudR * Math.cbrt(p.count));
      u.leaderV.copy(lv);
      u.target.set(d.tc.x, d.tc.y, d.tc.z, R);
      u.mode.set(T > CHARGE ? 1 : 0, dis, tg ? p.cling * ease((T - tEnv) / 1.2) : 0, p.shed);
      u.flock.set(1.5 * p.flock, 6 * p.flock, 2.2 * p.flock, p.turbulence);
      u.mov.set((T < CHARGE ? 3.4 : 6.5) * p.speed, 7 * p.speed, 2.8, ((T < CHARGE ? 80 : 30) * COUNT) / 16384);
      u.spawnP.set(c.from.x, c.from.y, c.from.z, 0.22);
      u.spawnF.set(c.from.x, c.from.z, 3.4, 0.62);
      u.clock.set(T > tDis ? T - tDis : -1, 0.15, T > tEnv + DELAY ? T - tEnv - DELAY : -1, d.hold + IMPACT - swoop - DELAY);
      u.pathA.set(d.pa.x, d.pa.y, d.pa.z, swoop);
      u.pathM.set(d.mid.x, d.mid.y, d.mid.z, T);
      u.pathB.set(d.tc.x, d.tc.y, d.tc.z, CHARGE);
      u.stream.set(DELAY, 0.8 * Math.cbrt(p.count), 0, 0);
      u.heat.set(p.temperature, 0.16, heat, 0);
      if (tg) { u.dummy.set(tg.pos.x, tg.pos.y, tg.pos.z, dis > 0.05 ? 0 : 1); u.dummyTop = tg.top; } else u.dummy.w = 0;
      const look = { size: p.size, glow: 6.5 * p.glow * nK, shutter: 0.085 * p.exposure * (0.5 + 0.5 * ease((T - CHARGE + 0.3) / 0.5)), arcane: p.arcane };
      const shape = { fade: 1 - ease((T - tEnd + 0.9) / 0.9), curve: env * (1 - shut), dens: T < CHARGE ? 2.6 : 0.25 + 0.75 * env, flakes: 0.35 };
      const sMid = (T - DELAY * 0.5 - CHARGE) / swoop;
      if (T < CHARGE) _a.copy(d.lead);
      else if (sMid < 1) pathCpu(d, sMid, _a);
      else _a.copy(d.tc);
      d.centroid.lerp(_a, 1 - Math.exp(-dt * 4));
      const gs = T < CHARGE ? Math.min(14, 5 + cloudR * 3) : 16 - 9.5 * env;
      swarm.gridBox.set(d.centroid.x - gs / 2, Math.max(d.centroid.y - gs * 0.42, -0.3), d.centroid.z - gs / 2, gs / 32);
      swarm.spawnFrac = p.count * ease(T / 1);
      behaviour.u = u;
      behaviour.pool = f.pool;
      swarm.step(behaviour, Math.min(dt, 1 / 30));

      // draw: a long-exposure streak per ember, a charred flake for what's left
      drawn.length = 0;
      swarm.agents.forEach((a, idx) => {
        if (a.state === 0 || a.state === 5) return;
        const h = swarmHash(idx, _h), e = emberHash(idx, new THREE.Vector4());
        const temp = emberKelvin(u, idx, a.vel, a.state, a.age);
        const fade = shape.fade * (a.state === 1 ? smoothstep(0, 0.5, a.age) : 1);
        const I = emberI(temp) * fade;
        const breath = 0.78 + 0.22 * Math.sin(u.time * (2 + 5 * e.z) + e.w * 40);
        if (I > 1e-3) {
          const moving = a.state === 1 || a.state === 3;
          const vx = moving ? a.vel.x : 0, vy = moving ? a.vel.y : 0, vz = moving ? a.vel.z : 0;
          const tau = look.shutter * (0.6 + 0.8 * e.y);
          const dens = a.state === 1 ? shape.dens * (1 + (0.14 - 1) * shape.curve * (1 - smoothstep(1.15, 1.7, _a.copy(a.pos).sub(d.tc).length() / R))) : 0.35 + 0.65 * smoothstep(0, 0.5, a.age);
          const big = e.z * e.z * e.z;
          const size = look.size * 0.0052 * (0.55 + 1.65 * big) * (0.7 + 0.3 * breath);
          const len = Math.hypot(vx, vy, vz) * tau;
          // the original's held-back spread (powers 0.55 and 0.4), with the pool's plain spread
          // (widths at least 1.5 pixels) divided out
          const dist = _a.copy(a.pos).sub(f.camera).length();
          const px = (2 * dist) / (PROJ_Y * VIEW_PX);
          const w = Math.max(size, 1.05 * px), wp = Math.max(size, 1.5 * px);
          const k = (Math.pow((2 * w) / (len + 2 * w), 0.55) * Math.pow(size / w, 0.4) * smoothstep(0.25, 0.8, dist) * breath * look.glow * I * dens) / Math.max((size / wp) * ((2 * wp) / (len + 2 * wp)), 1e-4);
          const hot = smoothstep(u.heat.x * 1.1, u.heat.x * 1.4, temp);
          const arc = Math.min(0.9, look.arcane * 1.5 * (e.w >= 0.875 ? 1 : 0) * smoothstep(1050, 1350, temp));
          blackbodyRGB(temp, _c).lerp(_c2.copy(p.arcaneColor), arc).multiplyScalar(k * (1 + 0.4 * hot));
          drawn.push({ x: a.pos.x, y: a.pos.y, z: a.pos.z, tx: -vx * tau, ty: -vy * tau, tz: -vz * tau, size, r: _c.r, g: _c.g, b: _c.b, alpha: 1, emissive: 1, media: false, density: 0, erosion: 0, lightResponse: 0 });
        }
        if (a.state >= 2) {
          const keep = e.w <= shape.flakes ? 1 : smoothstep(850, 1050, temp);
          const rest = a.state === 4 ? 1 - smoothstep(restLife(h) - 1.2, restLife(h), a.age) : 1;
          const fa = shape.fade * rest * keep;
          if (fa > 0.04) {
            const L = 0.012 * look.size * (0.45 + 1.55 * e.z ** 4), m = 0.5 + 1.1 * e.x;
            drawn.push({ x: a.pos.x, y: a.pos.y + 0.004, z: a.pos.z, tx: 0, ty: 0, tz: 0, size: L * 2, r: p.ash.r * m, g: p.ash.g * m, b: p.ash.b * m, alpha: fa, emissive: 0, media: true, density: 40, erosion: 0.2, lightResponse: 1 });
          }
        }
      });
      f.pool.setExternal(OWNER, drawn.slice());

      // light: the murmuration's glow, the ribbon as a line light, three lights on the shell
      const alive = Math.min(1, swarm.spawnFrac / Math.max(p.count, 1e-3)) * (1 - ease((T - tDis - 0.15) / 1.3));
      const base = 12 * p.glow * Math.sqrt(p.count) * alive * (0.85 + 0.15 * Math.sin(T * 13.7 + d.ph));
      const K = p.temperature * heat * 0.95, burst = 1 + 1.5 * Math.max(0, 1 - Math.abs(T - tDis - 0.12) / 0.25);
      const tc = d.tc;
      const L0 = d.l0 === null ? null : f.lights.get(d.l0);
      if (L0) {
        if (T < CHARGE) { L0.end = null; L0.pos.copy(d.centroid); L0.range = 7 + cloudR; L0.intensity = base * 0.9; }
        else if (env < 0.5) {
          L0.range = 9; L0.intensity = base * 1.1;
          pathCpu(d, (T - CHARGE) / swoop, L0.pos);
          L0.end = pathCpu(d, (T - CHARGE - DELAY) / swoop, L0.end ?? new THREE.Vector3());
        } else {
          const a = T * 2.7 + d.ph;
          L0.end = null; L0.range = 8; L0.intensity = base * 0.75 * burst;
          L0.pos.set(tc.x + Math.cos(a) * R * 0.75, tc.y + 0.5 + 0.3 * Math.sin(T * 1.3), tc.z + Math.sin(a) * R * 0.75);
        }
        blackbodyRGB(K, L0.color);
      }
      if (env > 0.5 && d.l1 === null && !d.dispersed) {
        d.l1 = f.lights.acquire();
        const L1 = d.l1 === null ? null : f.lights.get(d.l1);
        if (L1) { L1.range = 8; L1.shadows = true; }
        d.l2 = f.lights.acquire();
        const L2 = d.l2 === null ? null : f.lights.get(d.l2);
        if (L2) L2.range = 6;
      }
      const L1 = d.l1 === null ? null : f.lights.get(d.l1);
      if (L1) {
        const a = T * 2.7 + d.ph + 2.09;
        L1.pos.set(tc.x + Math.cos(a) * R * 0.75, tc.y + 0.1, tc.z + Math.sin(a) * R * 0.75);
        L1.intensity = base * 0.75 * env * burst;
        blackbodyRGB(K, L1.color);
      }
      const L2 = d.l2 === null ? null : f.lights.get(d.l2);
      if (L2) {
        const a = T * 2.7 + d.ph + 4.19;
        L2.pos.set(tc.x + Math.cos(a) * R * 0.75, tc.y - 0.5, tc.z + Math.sin(a) * R * 0.75);
        L2.intensity = base * 0.5 * env * burst;
        blackbodyRGB(K * 1.1, L2.color);
      }

      // arrival: the shell closes, the scorching starts
      if (!d.arrived && T > tEnv - 0.1) {
        d.arrived = true;
        f.shake += 0.1;
        f.impacts.add("scorch", tc.clone(), 1.5 * R, 0.8 * p.scorch, d.hold + AFTER, blackbodyRGB(K));
        d.vortex = { type: "vortex", pos: new THREE.Vector3(tc.x, 0, tc.z), axis: new THREE.Vector3(0, 1, 0), radius: 0.9 * R, circulation: 5 * p.speed, lift: 0.7, inflow: 0.2, height: 3 };
        d.vortexSlot = f.pool.addForce(d.vortex);
      }
      const burning = env > 0.5 && dis < 0.5;
      if (burning) {
        const k = Math.min(1, (T - tEnv) / d.hold);
        d.nextSplat -= dt;
        if (d.nextSplat <= 0) { d.nextSplat = 0.3; splat(f, tc.x, tc.z, (0.8 + 0.7 * k) * R, 0.1 * p.scorch, 0.14 * p.scorch, 0.2 * p.scorch, (c.seed + T * 31) % 97); }
        if (tg) {
          f.mark(tg.object, (st) => (st.burn = Math.max(st.burn, Math.min(1, 0.35 + 0.65 * k) * p.scorch)));
          if (d.smoke) { d.smoke.pos.set(tg.pos.x, 0.7, tg.pos.z); d.smoke.end.set(tg.pos.x, 1.6, tg.pos.z); d.smoke.vel.set(0, 0.5, 0); f.pool.rate(d.smoke, 26 * p.smoke * (0.3 + 0.7 * k), dt); }
          if (d.spark) { d.spark.pos.set(tg.pos.x, 1.1, tg.pos.z); d.spark.vel.set(0, 0.6, 0); f.pool.rate(d.spark, 55 * k, dt); }
        }
        if (d.haze) { d.haze.pos.copy(tc); d.haze.radius = R * 1.2; d.haze.vel.set(0, 1, 0); d.haze.sizeScale = R; f.pool.rate(d.haze, 30 * p.haze, dt); }
      }
      if (tg && T > tDis) f.mark(tg.object, (st) => (st.burn = Math.max(st.burn, 0.85 * p.scorch)));
      if (tg && T > tDis && T < tDis + 3 && d.smoke) {
        d.smoke.pos.set(tg.pos.x, 0.8, tg.pos.z); d.smoke.end.set(tg.pos.x, 1.7, tg.pos.z); d.smoke.vel.set(0, 0.4, 0); f.pool.rate(d.smoke, 18 * p.smoke * (1 - (T - tDis) / 3), dt);
      }
      if (d.vortex) d.vortex.circulation = 5 * p.speed * env * (1 - dis);
      // the burst
      if (dis > 0.02 && !d.dispersed) {
        d.dispersed = true;
        if (d.vortexSlot !== null) f.pool.removeForce(d.vortexSlot);
        d.vortexSlot = null;
        d.vortex = null;
        d.flash = Math.max(d.flash, 0.035);
        f.shake += 0.22;
        f.shocks.spawn({ pos: tc.clone(), radius0: 0.5, radius1: 4.5 * R, duration: 0.45, thickness: 0.7, distortion: 0.015 * p.haze, intensity: 0, ground: false });
        d.shock = { type: "shell", pos: tc.clone(), radius: 0.3, width: 1.2, strength: 40 };
        d.shockSlot = f.pool.addForce(d.shock);
        d.tShock = 0;
        if (d.burst) { d.burst.pos.copy(tc); d.burst.vel.set(0, 0.7, 0); f.pool.burst(d.burst, 50 * p.smoke); }
        f.impacts.add("scorch", tc.clone(), 1.8 * R, p.scorch, AFTER + 4, blackbodyRGB(K));
        splat(f, tc.x, tc.z, 1.5 * R, 0.12 * p.scorch, 0.7 * p.scorch, 0.35 * p.scorch, c.seed % 89);
        for (let i = 0; i < 4; i++) {
          const a = f.rand() * TAU, r = (0.7 + 0.9 * f.rand()) * R;
          splat(f, tc.x + Math.cos(a) * r, tc.z + Math.sin(a) * r, (0.5 + 0.6 * f.rand()) * R, 0.05 * p.scorch, 0.5 * p.scorch, 0.15 * p.scorch, (c.seed + i * 13) % 89);
        }
        if (tg) f.mark(tg.object, (st) => (st.burn = Math.max(st.burn, p.scorch)));
      }
      if (d.shock) {
        d.tShock += dt;
        const a = d.tShock;
        if (a > 0.5) {
          if (d.shockSlot !== null) f.pool.removeForce(d.shockSlot);
          d.shockSlot = null;
          d.shock = null;
        } else {
          d.shock.radius = 0.3 + 9 * a;
          d.shock.strength = 40 * (1 - a / 0.5);
        }
      }
      if (T > tDis && alive <= 0.01) {
        for (const l of [d.l0, d.l1, d.l2]) if (l !== null) f.lights.release(l);
        d.l0 = d.l1 = d.l2 = null;
      }
      d.flash *= Math.exp(-dt * 7);
      f.kick.level += d.flash;
    },
  };
}
