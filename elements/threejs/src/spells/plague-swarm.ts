// Plague Swarm (the acid hero), after Ultra Elements' plague-swarm.js - the three.js twin of the
// Z3D engine's spells/plague_swarm.rs (the same spell file). Thousands of glowing insects flocking
// (particle-in-cell boids, swarm.ts, on the CPU): they boil out of the caster's focus into a
// murmuration overhead, pour off it in a river onto the target, wrap it in a spinning ball while a
// share lands and crawls on it and the lanterns sync into flash waves, corrode it, then scatter.

import * as THREE from "three/webgpu";
import type { ExternalDrawn } from "../pool";
import { Emitter } from "../pool";
import { colour, number, type CastCtx, type Fx, type Phase, type Spell, type SpellFile, type TargetInfo } from "../spell";
import { curl3, hash12, hash31, hash41, noise3, randomInSphere, randomOnSphere, smoothstep, Swarm, swarmHash, swarmHash2, swarmHash3, type Agent, type SwarmBehaviour } from "../swarm";
import type { Table } from "../toml";

/** Insects in three.js games (a quarter of the original's high tier). */
export const COUNT = 4096;
const CHARGE = 2.0, IMPACT = 1.8, SWOOP = 1.2, DELAY = 0.85, OWNER = "plague-swarm";
const ease = (x: number) => (x <= 0 ? 0 : x >= 1 ? 1 : x * x * (3 - 2 * x));

interface U {
  time: number;
  leader: THREE.Vector4; leaderV: THREE.Vector3; target: THREE.Vector4; mode: THREE.Vector4; flock: THREE.Vector4; move: THREE.Vector4;
  spawn: THREE.Vector4; dummy: THREE.Vector4; dummyTop: number; clock: THREE.Vector4; pathA: THREE.Vector4; pathM: THREE.Vector4; pathB: THREE.Vector4; stream: THREE.Vector4;
}
const newU = (): U => ({
  time: 0, leader: new THREE.Vector4(), leaderV: new THREE.Vector3(), target: new THREE.Vector4(), mode: new THREE.Vector4(), flock: new THREE.Vector4(), move: new THREE.Vector4(),
  spawn: new THREE.Vector4(), dummy: new THREE.Vector4(), dummyTop: 2, clock: new THREE.Vector4(), pathA: new THREE.Vector4(), pathM: new THREE.Vector4(), pathB: new THREE.Vector4(), stream: new THREE.Vector4(),
});

const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _ba = new THREE.Vector3();
function dummySDF(u: U, p: THREE.Vector3): number {
  const ay = u.dummy.y + 0.35, by = Math.max(u.dummyTop - 0.35, ay);
  _a.set(p.x - u.dummy.x, p.y - ay, p.z - u.dummy.z);
  _ba.set(0, by - ay, 0);
  const h = Math.min(1, Math.max(0, _a.dot(_ba) / Math.max(_ba.lengthSq(), 1e-6)));
  return _a.sub(_ba.multiplyScalar(h)).length() - 0.35;
}
function dummyNormal(u: U, p: THREE.Vector3, out: THREE.Vector3): THREE.Vector3 {
  const e = 0.01, q = _b;
  const d = (x: number, y: number, z: number) => dummySDF(u, q.set(p.x + x, p.y + y, p.z + z));
  return out.set(d(e, 0, 0) - d(-e, 0, 0), d(0, e, 0) - d(0, -e, 0), d(0, 0, e) - d(0, 0, -e)).normalize();
}
function pathAt(u: U, s: number, out: THREE.Vector3): THREE.Vector3 {
  s = Math.min(1, Math.max(0, s));
  const k = s * s * (3 - 2 * s) * 0.6 + s * s * 0.4, i = 1 - k;
  return out.set(i * i * u.pathA.x + 2 * i * k * u.pathM.x + k * k * u.pathB.x, i * i * u.pathA.y + 2 * i * k * u.pathM.y + k * k * u.pathB.y, i * i * u.pathA.z + 2 * i * k * u.pathM.z + k * k * u.pathB.z);
}

class Behaviour implements SwarmBehaviour {
  u = newU();
  pool: Fx["pool"] | null = null;
  private readonly h2 = new THREE.Vector4();
  private readonly h3 = new THREE.Vector4();
  private readonly t0 = new THREE.Vector3();
  private readonly t1 = new THREE.Vector3();
  private readonly t2 = new THREE.Vector3();
  private readonly t3 = new THREE.Vector3();
  private readonly acc = new THREE.Vector3();
  private readonly o = new THREE.Vector3();
  private readonly goal = new THREE.Vector3();
  private readonly lv = new THREE.Vector3();
  private readonly dEnv = new THREE.Vector3();
  private readonly n = new THREE.Vector3();

  spawn(idx: number, h: THREE.Vector4, p: THREE.Vector3, v: THREE.Vector3): void {
    const u = this.u;
    const r = hash31(idx * 1.37 + u.time * 13.1);
    const d = randomOnSphere(r.x, r.y);
    p.set(u.spawn.x, u.spawn.y, u.spawn.z).addScaledVector(d, u.spawn.w * (0.4 + 0.6 * r.z));
    const tang = new THREE.Vector3(0, 1, 0).cross(d).addScalar(1e-4).normalize();
    const toLead = new THREE.Vector3(u.leader.x, u.leader.y, u.leader.z).sub(p).normalize();
    v.copy(tang).multiplyScalar(3.2).add(new THREE.Vector3(0, 2.2, 0)).addScaledVector(d, 1.4).addScaledVector(toLead, 1.5).multiplyScalar(0.7 + 0.6 * h.y);
  }

  step(swarm: Swarm, idx: number, h: THREE.Vector4, a: Agent, dt: number): void {
    const u = this.u, p = a.pos, v = a.vel;
    const h2 = swarmHash2(idx, this.h2), h3 = swarmHash3(idx, this.h3);
    if (a.state >= 4) {
      v.set(0, 0, 0);
      if (a.age > 2.6) a.state = 5;
      return;
    }
    if (a.state === 3) {
      const c = curl3(this.t0.copy(p).multiplyScalar(0.9).add(this.t1.set(h.x, h.y, h.z)), this.t2);
      v.x += c.x * 3 * dt;
      v.y += (-9.81 + c.y * 3) * dt;
      v.z += c.z * 3 * dt;
      v.multiplyScalar(Math.exp(-1.4 * dt));
      p.addScaledVector(v, dt);
      if (p.y < 0.006) {
        p.y = 0.006;
        v.set(0, 0, 0);
        a.state = 4;
        a.age = 0;
      }
      return;
    }
    const lift = u.mode.y > 0.05 || u.dummy.w < 0.5;
    if (a.state === 2) {
      const n = dummyNormal(u, p, this.n);
      const w = curl3(this.t0.copy(p).multiplyScalar(1.7).add(this.t1.set(h.y, h.z, h.w).multiplyScalar(9)).addScalar(u.time * 0.12), this.t2);
      v.copy(w).addScaledVector(n, -w.dot(n)).multiplyScalar(0.09);
      p.addScaledVector(v, dt);
      p.addScaledVector(n, -(dummySDF(u, p) - 0.008));
      const hop = hash12(idx, Math.floor(u.time * 3));
      if (lift || hop < 0.004 || dummySDF(u, p) > 0.1) {
        a.state = 1;
        v.copy(n).multiplyScalar(2 + 2 * h.z).addScaledVector(w, 0.5);
      }
      return;
    }
    const ti = u.pathM.w - h2.z * u.stream.x;
    const sPath = (ti - u.pathB.w) / u.pathA.w;
    const env = smoothstep(0.78, 1.12, sPath) * u.mode.x, dis = u.mode.y;
    const cruise = u.move.x * (0.75 + 0.5 * h.y);
    const acc = swarm.boids(p, v, u.flock, u.move.w, this.acc);
    const t = u.time, r0 = Math.sqrt(h3.x), th = h3.y * Math.PI * 2;
    const o = this.o.set(r0 * Math.cos(th), (h3.z - 0.5) * 0.2, r0 * Math.sin(th));
    o.y += 0.42 * Math.sin(2.1 * o.x + 1.3 * t) + 0.3 * Math.sin(1.7 * o.z - 0.9 * t + 1.7) + 0.3 * o.x * o.z * Math.sin(0.7 * t);
    const ys = 0.5 * t, tilt = 0.55 * Math.sin(0.42 * t) + 0.3;
    const sx = o.x * (1 + 0.4 * Math.sin(0.6 * t)), sz = o.z * (1 - 0.3 * Math.sin(0.6 * t));
    o.x = Math.cos(ys) * sx + Math.sin(ys) * sz;
    o.z = -Math.sin(ys) * sx + Math.cos(ys) * sz;
    const ox = o.x, oy = o.y;
    o.x = Math.cos(tilt) * ox + Math.sin(tilt) * oy;
    o.y = -Math.sin(tilt) * ox + Math.cos(tilt) * oy;
    o.addScaledVector(curl3(this.t0.copy(o).multiplyScalar(0.3).add(this.t1.set(0.13, t * 0.04, 0.71)), this.t2), 0.22);
    const goal = this.goal.set(u.leader.x, u.leader.y, u.leader.z).addScaledVector(o, u.leader.w);
    const lv = this.lv.copy(u.leaderV);
    if (sPath > 0) {
      const e = 0.02 / u.pathA.w;
      const P = pathAt(u, sPath, this.t0);
      lv.copy(P).sub(pathAt(u, sPath - e, this.t1)).divideScalar(0.02);
      goal.copy(P).addScaledVector(randomInSphere(this.t2.set(h3.x, h3.z, h3.w), this.t3), u.stream.y * (0.6 + 0.4 * Math.sin(sPath * 9 + h.z * 6)));
    }
    const dc = this.t0.copy(goal).sub(p).multiplyScalar(2);
    const dl = dc.length();
    if (dl > cruise * 1.7) dc.multiplyScalar((cruise * 1.7) / dl);
    const dCloud = dc.add(lv);
    const rr = this.t1.set(p.x - u.target.x, p.y - u.target.y, p.z - u.target.z);
    const rs = this.t2.set(rr.x, rr.y / 1.3, rr.z);
    const dist = Math.max(rs.length(), 1e-3);
    const ax = this.t3.set((h2.x - 0.5) * 2.4, 0.45 + h.w, (h3.w - 0.5) * 2.4).normalize();
    if (h3.z < 0.12) ax.negate();
    const lump = noise3(new THREE.Vector3(rs.x / dist * 0.35 + t * 0.05, rs.y / dist * 0.35, rs.z / dist * 0.35 + 0.31)) - 0.5;
    const stray = h2.x > 0.84;
    const shellR = u.target.w * (1 + 0.1 * Math.sin(t * 1.6 + h.x * 0.8)) * (1 + 1.6 * lump) * (stray ? 1.5 + 1.1 * h3.x : 0.42 + 0.73 * Math.pow(h3.x, 0.7));
    const tang = new THREE.Vector3().crossVectors(ax, rr).addScalar(1e-4).normalize();
    const vt = u.move.y * (0.6 + 0.6 * h.w) * (stray ? 0.7 : 1);
    const dEnv = this.dEnv.copy(tang).multiplyScalar(vt).addScaledVector(rs, ((shellR - dist) * 4) / dist);
    const q = new THREE.Vector3().copy(rr).addScaledVector(ax, -rr.dot(ax));
    const qr = Math.max(q.length(), 0.25);
    acc.addScaledVector(q, -((vt * vt) / qr) * env * (1 - dis) / qr);
    acc.addScaledVector(curl3(new THREE.Vector3(p.x * 2.2 + h.z * 13 + t * 1.3, p.y * 2.2 + h.x * 13 + t * 1.3, p.z * 2.2 + h.y * 13 + t * 1.3)), u.flock.w * 7 * env);
    const lander = h2.w < u.mode.z && u.dummy.w > 0.5 && dis < 0.05;
    if (lander) {
      const dd = dummySDF(u, p);
      const nn = dummyNormal(u, p, this.n);
      const toward = nn.clone().multiplyScalar(-Math.min(Math.max(dd * 4, 0.5), Math.max(cruise, 0.5))).addScaledVector(tang, 0.6);
      dEnv.lerp(toward, smoothstep(1.4, 0.35, dd));
      if (dd < 0.025 && env > 0.9) {
        a.state = 2;
        v.multiplyScalar(0.05);
        return;
      }
    }
    const dOut = new THREE.Vector3(rr.x, rr.y * 0.3 + 0.7 + h.x, rr.z).addScalar(1e-3).normalize().multiplyScalar(cruise * 1.5);
    const desired = dCloud.clone().lerp(dEnv, env).lerp(dOut, dis);
    acc.addScaledVector(desired.sub(v), u.move.z * (1 + 1.3 * env));
    acc.addScaledVector(curl3(new THREE.Vector3(p.x * 0.06, p.y * 0.06 + t * 0.025, p.z * 0.06)), u.flock.w * 3);
    acc.addScaledVector(curl3(new THREE.Vector3(p.x * 0.85 + h.x * 7 + t * 0.37, p.y * 0.85 + h.y * 7 + t * 0.37, p.z * 0.85 + h.z * 7 + t * 0.37)), u.flock.w * 4.5);
    let sp = v.length();
    acc.addScaledVector(v, ((cruise - sp) * 1.5) / Math.max(sp, 1e-3));
    if (p.y < 0.7) acc.y += (0.7 - p.y) * 28;
    if (this.pool) {
      const f = this.pool.forceAt(p.x, p.y, p.z, v.x, v.y, v.z, this.t3);
      acc.addScaledVector(f, u.clock.y);
    }
    v.addScaledVector(acc, dt);
    sp = v.length();
    if (sp > cruise * 2.3) v.multiplyScalar((cruise * 2.3) / sp);
    p.addScaledVector(v, dt);
    if (p.y < 0.02) {
      p.y = 0.02;
      v.y -= Math.min(v.y, 0) * 1.3;
    }
    if (dis > 0 && h2.y < u.mode.w && u.clock.x > h2.z * 1.5) {
      a.state = 3;
      a.age = 0;
      v.multiplyScalar(0.5);
    }
  }
}

function lantern(u: U, look: THREE.Vector4, idx: number, p: THREE.Vector3, st: number, age: number): number {
  const h3 = hash41(idx * 0.2718281 + 5.1);
  let ph = (((h3.y + u.time * (0.55 + 0.6 * h3.x)) % 1) + 1) % 1;
  const w = (p.x - u.target.x) * 0.31 + (p.y - u.target.y) * 0.62 + (p.z - u.target.z) * 0.17;
  const wave = (((w * 0.55 - u.time * 0.8 + h3.w * 0.08) % 1) + 1) % 1;
  ph += (wave - ph) * look.w * (h3.z >= 0.25 ? 1 : 0);
  const flash = smoothstep(0, 0.035, ph) * Math.exp(-Math.max(ph - 0.035, 0) * 13);
  const l = 0.018 + flash;
  return st >= 4 ? l * 0.5 * Math.exp(-age * 1.6) : st === 3 ? l * Math.exp(-age * 2.2) : l * look.z;
}

export class Cast {
  id = 0;
  ph = 0;
  side = 1;
  hold = 3;
  nextSplat = 0;
  nextHit = 0;
  arrived = false;
  dispersed = false;
  l0: number | null = null;
  l1: number | null = null;
  vortex: number | null = null;
  readonly lead = new THREE.Vector3();
  readonly centroid = new THREE.Vector3();
  readonly cloud0 = new THREE.Vector3();
  readonly mid = new THREE.Vector3();
  readonly tc = new THREE.Vector3();
  readonly pa = new THREE.Vector3();
  sizzle: Emitter | null = null;
  drip: Emitter | null = null;
  fume: Emitter | null = null;
  stain: Emitter | null = null;
}

export function spell(_file: SpellFile, _fx: Fx): Spell<Cast> {
  const swarm = new Swarm(COUNT);
  const behaviour = new Behaviour();
  let owner = 0, next = 1;
  const drawn: ExternalDrawn[] = [];

  const cloudAt = (c: CastCtx, d: Cast, T: number, out: THREE.Vector3) => {
    const t = Math.min(T, CHARGE), k = ease(t / 1.3);
    out.copy(c.from).lerp(d.cloud0, k);
    out.x += Math.sin(t * 1.3 + d.ph) * 0.6 * k;
    out.y += Math.sin(t * 0.9) * 0.3 * k;
    return out;
  };
  const pathCpu = (d: Cast, s: number, out: THREE.Vector3) => {
    s = Math.min(1, Math.max(0, s));
    const k = s * s * (3 - 2 * s) * 0.6 + s * s * 0.4, i = 1 - k;
    return out.set(0, 0, 0).addScaledVector(d.pa, i * i).addScaledVector(d.mid, 2 * i * k).addScaledVector(d.tc, k * k);
  };
  const emitter = (f: Fx, kind: string, shape: "line" | "disk", radius: number, spread: number) => {
    const k = f.pool.kind(kind);
    return k === undefined ? null : new Emitter(k, shape, radius, spread, 0);
  };
  const releaseAll = (f: Fx, d: Cast) => {
    f.lights.release(d.l0);
    f.lights.release(d.l1);
    d.l0 = d.l1 = null;
    if (d.vortex !== null) f.pool.removeForce(d.vortex);
    d.vortex = null;
  };
  const _w = new THREE.Vector3(), _lv = new THREE.Vector3();

  return {
    newCast: () => new Cast(),
    phase(s: Table, f: Fx, c: CastCtx, d: Cast, phase: Phase): void {
      if (phase === "charge") {
        swarm.reset();
        d.id = next++;
        owner = d.id;
        d.ph = (c.seed % 100) * 0.0628;
        d.side = c.seed % 2 ? 1 : -1;
        d.hold = number(s, "hold", 3);
        c.durations.linger = d.hold + 5;
        d.nextSplat = d.nextHit = 0;
        d.arrived = d.dispersed = false;
        d.l0 = f.lights.acquire();
        const L = f.lights.get(d.l0);
        if (L) {
          L.range = 7;
          L.intensity = 0;
          L.shadows = true;
          L.color.copy(colour(s, "color", "#a8ff2a"));
        }
        d.cloud0.copy(c.from).add(_w.set(0, 2.6, -2.4));
        d.tc.set(c.to.x, c.target !== null ? 1 : Math.max(c.to.y, 0.9), c.to.z);
        d.mid.copy(d.cloud0).lerp(d.tc, 0.5).add(_w.set(d.side * 5.5, 1.4, 0));
        cloudAt(c, d, 0, d.lead);
        d.centroid.copy(d.lead);
        cloudAt(c, d, CHARGE, d.pa);
        d.sizzle = emitter(f, "acid.sizzle", "line", 0.26, 0.6);
        d.drip = emitter(f, "acid.drip", "disk", 0.26, 0.15);
        d.fume = emitter(f, "acid.fume", "line", 0.22, 0.3);
        d.stain = emitter(f, "acid.sizzle", "disk", 1, 0.5);
      } else if (phase === "done") {
        releaseAll(f, d);
        if (owner === d.id) {
          owner = 0;
          swarm.reset();
          f.pool.setExternal(OWNER, []);
        }
      }
    },
    update(s: Table, f: Fx, c: CastCtx, d: Cast, dt: number): void {
      if (owner !== d.id) {
        releaseAll(f, d);
        return;
      }
      const p = {
        count: number(s, "count", 1), size: number(s, "size", 1), speed: number(s, "speed", 1), glow: number(s, "glow", 1), sync: number(s, "sync", 0.6),
        flock: number(s, "flock", 1), turbulence: number(s, "turbulence", 1), radius: number(s, "radius", 1.15), landing: number(s, "landing", 0.32),
        corrosion: number(s, "corrosion", 1), color: colour(s, "color", "#a8ff2a"), color2: colour(s, "color2", "#f0ff58"), chitin: colour(s, "chitin", "#262619"),
      };
      const T = c.age, swoop = SWOOP / Math.sqrt(p.speed), tEnv = CHARGE + swoop, tDis = CHARGE + IMPACT + d.hold;
      const tg: TargetInfo | null = c.target !== null ? f.targets[c.target] : null;
      _lv.copy(d.lead);
      cloudAt(c, d, T, d.lead);
      const lv = _lv.subVectors(d.lead, _lv).multiplyScalar(dt > 0 ? 1 / dt : 0);
      const env = ease((T - (tEnv - 0.2)) / (DELAY + 0.4)), dis = ease((T - tDis) / 0.6), cloudR = 0.6 + 2.2 * ease(T / 1.6);
      const R = p.radius * (0.8 + 0.2 * Math.cbrt(p.count));
      const landing = ease((T - tEnv) / 1.2) * p.landing, fadeFly = 1 - ease((T - tDis - 1.2) / 2.2);
      const look = new THREE.Vector4(p.size, p.glow, fadeFly, p.sync * ease((T - tEnv) / 1.5) * (1 - dis));
      const u = behaviour.u;
      u.time = f.shared.time.value as number;
      u.leader.set(d.lead.x, d.lead.y, d.lead.z, cloudR * Math.cbrt(p.count));
      u.leaderV.copy(lv);
      u.target.set(d.tc.x, d.tc.y, d.tc.z, R);
      u.mode.set(T > CHARGE ? 1 : 0, dis, tg ? landing : 0, 0.32);
      u.flock.set(1.6 * p.flock, 7 * p.flock, 2.2 * p.flock, p.turbulence);
      u.move.set(5 * p.speed, 3.4 * p.speed, 2.6, 14);
      u.spawn.set(c.from.x, c.from.y, c.from.z, 0.22);
      u.clock.set(T > tDis ? T - tDis : -1, 0.15, 0, 0);
      u.pathA.set(d.pa.x, d.pa.y, d.pa.z, swoop);
      u.pathM.set(d.mid.x, d.mid.y, d.mid.z, T);
      u.pathB.set(d.tc.x, d.tc.y, d.tc.z, CHARGE);
      u.stream.set(DELAY, 0.75 * Math.cbrt(p.count), 0, 0);
      if (tg) {
        u.dummy.set(tg.pos.x, tg.pos.y, tg.pos.z, dis > 0.05 ? 0 : 1);
        u.dummyTop = tg.top;
      } else u.dummy.w = 0;
      const sMid = (T - DELAY * 0.5 - CHARGE) / swoop;
      const want = T < CHARGE ? d.lead : sMid < 1 ? pathCpu(d, sMid, _w) : d.tc;
      d.centroid.lerp(want, 1 - Math.exp(-dt * 4));
      const gs = T < CHARGE ? Math.min(14, 5 + cloudR * 3.2) : 16 - 9.5 * env;
      swarm.gridBox.set(d.centroid.x - gs / 2, Math.max(d.centroid.y - gs * 0.42, -0.3), d.centroid.z - gs / 2, gs / 32);
      swarm.spawnFrac = p.count * ease(T / 1.1);
      behaviour.pool = f.pool;
      swarm.step(behaviour, Math.min(dt, 1 / 30));

      // draw: a lantern streak and a dark chitin body per insect
      drawn.length = 0;
      const h = new THREE.Vector4();
      swarm.agents.forEach((a, idx) => {
        if (a.state === 0 || a.state === 5) return;
        swarmHash(idx, h);
        const l = lantern(u, look, idx, a.pos, a.state, a.age);
        const sp = a.vel.length();
        const fx_ = sp > 0.02 ? a.vel.x / sp : 0, fy = sp > 0.02 ? a.vel.y / sp : 1, fz = sp > 0.02 ? a.vel.z / sp : 0;
        const L = 0.04 * p.size * (0.75 + 0.5 * h.z);
        const hx = a.pos.x - fx_ * L * 0.3, hy = a.pos.y - fy * L * 0.3, hz = a.pos.z - fz * L * 0.3;
        const tx = -a.vel.x / 120 - fx_ * L * 0.12, ty = -a.vel.y / 120 - fy * L * 0.12, tz = -a.vel.z / 120 - fz * L * 0.12;
        const k = h.w * h.w, g = 18 * l * p.glow;
        if (l > 1e-3)
          drawn.push({ x: hx, y: hy, z: hz, tx, ty, tz, size: L * (0.2 + 0.12 * l), r: (p.color.r + (p.color2.r - p.color.r) * k) * g, g: (p.color.g + (p.color2.g - p.color.g) * k) * g, b: (p.color.b + (p.color2.b - p.color.b) * k) * g, alpha: 1, emissive: 1, media: false, density: 0, erosion: 0, lightResponse: 0 });
        const bodyA = a.state >= 3 ? 1 : fadeFly;
        if (bodyA > 0.02) drawn.push({ x: a.pos.x, y: a.pos.y, z: a.pos.z, tx: 0, ty: 0, tz: 0, size: L * 0.8, r: p.chitin.r, g: p.chitin.g, b: p.chitin.b, alpha: 0.9 * bodyA, emissive: 0, media: true, density: 150, erosion: 0, lightResponse: 1 });
      });
      f.pool.setExternal(OWNER, drawn.slice());

      const alive = Math.min(1, swarm.spawnFrac / Math.max(p.count, 1e-3)) * fadeFly;
      const base = 9 * p.glow * Math.sqrt(p.count) * alive;
      const L0 = f.lights.get(d.l0);
      if (L0) {
        if (env < 0.5) {
          L0.pos.copy(d.centroid);
          L0.range = 6 + cloudR * 1.5;
          L0.intensity = base * 1.25;
        } else {
          const a = T * 2.1 + d.ph;
          L0.pos.set(d.tc.x + Math.cos(a) * R * 1.1, d.tc.y + 0.6 + 0.25 * Math.sin(T * 1.3), d.tc.z + Math.sin(a) * R * 1.1);
          L0.range = 7;
          L0.intensity = base * 0.6;
        }
        L0.color.copy(p.color);
      }
      if (env > 0.5 && d.l1 === null && !d.dispersed) {
        d.l1 = f.lights.acquire();
        const L1 = f.lights.get(d.l1);
        if (L1) {
          L1.range = 7;
          L1.shadows = true;
          L1.color.copy(p.color2).lerp(p.color, 0.5);
        }
      }
      const L1 = f.lights.get(d.l1);
      if (L1) {
        const a = T * 2.1 + d.ph + Math.PI;
        L1.pos.set(d.tc.x + Math.cos(a) * R * 1.1, d.tc.y + 0.35, d.tc.z + Math.sin(a) * R * 1.1);
        L1.intensity = base * 0.6 * env;
      }
      if (!d.arrived && T > tEnv - 0.1) {
        d.arrived = true;
        if (!f.reduced) f.shake += 0.12;
        f.impacts.add("acid", d.tc.clone(), 1.3 * p.radius, 0.9 * p.corrosion, d.hold + 4, p.color);
        d.vortex = f.pool.addForce({ type: "vortex", pos: new THREE.Vector3(d.tc.x, 0, d.tc.z), axis: new THREE.Vector3(0, 1, 0), radius: 0.9 * p.radius, circulation: 6 * p.speed, lift: 0.7, inflow: 0.2, height: 3.2 });
      }
      if (env > 0.6 && dis < 0.5) {
        const k = Math.min(1, (T - tEnv) / d.hold);
        if (tg) f.mark(tg.object, (st) => (st.dissolve = Math.max(st.dissolve, Math.min(0.92, p.corrosion * (0.12 + 0.62 * k)))));
        d.nextSplat -= dt;
        if (d.nextSplat <= 0) {
          d.nextSplat = 0.3;
          f.ground.splat({ x: d.tc.x, z: d.tc.z, radius: (0.55 + 0.9 * k) * p.radius, acid: 0.16 * p.corrosion, pattern: "noise", seed: (c.seed + T * 31) % 97 });
        }
        if (tg) {
          const hgt = tg.pos.y + (tg.top - tg.pos.y) * 0.75 + 0.1 * Math.sin(T * 3);
          if (d.sizzle) {
            d.sizzle.pos.set(tg.pos.x, tg.pos.y + 0.65, tg.pos.z);
            d.sizzle.end.set(tg.pos.x, hgt, tg.pos.z);
            f.pool.rate(d.sizzle, 170 * p.corrosion * k + 30, dt);
          }
          if (d.fume) {
            d.fume.pos.set(tg.pos.x, tg.pos.y + 0.7, tg.pos.z);
            d.fume.end.set(tg.pos.x, hgt, tg.pos.z);
            f.pool.rate(d.fume, 26 * p.corrosion, dt);
          }
          if (d.drip) {
            d.drip.pos.set(tg.pos.x, tg.pos.y + 0.72, tg.pos.z);
            d.drip.vel.set(0, -0.3, 0);
            f.pool.rate(d.drip, 34 * p.corrosion * k, dt);
          }
        }
        if (d.stain) {
          d.stain.pos.set(d.tc.x, 0.03, d.tc.z);
          d.stain.radius = 0.9 * p.radius;
          f.pool.rate(d.stain, 40 * p.corrosion * k, dt);
        }
      }
      if (d.vortex !== null) f.pool.setForce(d.vortex, { type: "vortex", pos: new THREE.Vector3(d.tc.x, 0, d.tc.z), axis: new THREE.Vector3(0, 1, 0), radius: 0.9 * p.radius, circulation: 6 * p.speed * env * (1 - dis), lift: 0.7, inflow: 0.2, height: 3.2 });
      if (dis > 0.05 && !d.dispersed) {
        d.dispersed = true;
        if (d.vortex !== null) f.pool.removeForce(d.vortex);
        d.vortex = null;
        if (!f.reduced) f.shake += 0.06;
      }
      if (d.l1 !== null && fadeFly <= 0.01) {
        f.lights.release(d.l1);
        d.l1 = null;
      }
    },
  };
}
