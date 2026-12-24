// Swarms: thousands of agents flocking (insects, embers), after Ultra Elements' GPU agent engine
// (plague-swarm.glsl.js), on the CPU - the three.js twin of the engine's vfx::swarm. Agents have a
// position, velocity, age and state (0 unborn, 1 flying, 2 landed, 3 falling, 4 resting, 5 spent);
// agent i is born when its hash is below `spawnFrac`. Flying agents splat (velocity, 1) into a 32³
// grid that follows the swarm; `boids` reads alignment, separation and cohesion from it. The effect
// brings the behaviour and draws the agents (usually through `pool.setExternal`).

import * as THREE from "three/webgpu";
import { curl3 as curl3Raw, noise3 as noise3Raw } from "./noise";

export const GN = 32;

export interface Agent {
  pos: THREE.Vector3;
  vel: THREE.Vector3;
  age: number;
  state: number;
}

const fract = (x: number) => x - Math.floor(x);

/** Dave Hoskins' hash41, as the original's shaders. */
export function hash41(p: number, out = new THREE.Vector4()): THREE.Vector4 {
  let x = fract(p * 0.1031), y = fract(p * 0.103), z = fract(p * 0.0973), w = fract(p * 0.1099);
  const d = x * (w + 33.33) + y * (z + 33.33) + z * (x + 33.33) + w * (y + 33.33);
  x += d; y += d; z += d; w += d;
  return out.set(fract((x + y) * z), fract((x + z) * y), fract((y + z) * w), fract((z + w) * x));
}
export function hash31(p: number, out = new THREE.Vector3()): THREE.Vector3 {
  let x = fract(p * 0.1031), y = fract(p * 0.103), z = fract(p * 0.0973);
  const d = x * (y + 33.33) + y * (z + 33.33) + z * (x + 33.33);
  x += d; y += d; z += d;
  return out.set(fract((x + y) * z), fract((x + z) * y), fract((y + z) * x));
}
export function hash12(px: number, py: number): number {
  let x = fract(px * 0.1031), y = fract(py * 0.1031), z = fract(px * 0.1031);
  const d = x * (y + 33.33) + y * (z + 33.33) + z * (x + 33.33);
  x += d; y += d; z += d;
  return fract((x + y) * z);
}
export const swarmHash = (i: number, out?: THREE.Vector4) => hash41(i * 0.6180339 + 0.37, out);
export const swarmHash2 = (i: number, out?: THREE.Vector4) => hash41(i * 0.4142136 + 11.3, out);
export const swarmHash3 = (i: number, out?: THREE.Vector4) => hash41(i * 0.2718281 + 5.1, out);

export function randomOnSphere(rx: number, ry: number, out = new THREE.Vector3()): THREE.Vector3 {
  const z = rx * 2 - 1, a = ry * Math.PI * 2, s = Math.sqrt(Math.max(1 - z * z, 0));
  return out.set(s * Math.cos(a), z, s * Math.sin(a));
}
export function randomInSphere(r: THREE.Vector3, out = new THREE.Vector3()): THREE.Vector3 {
  return randomOnSphere(r.x, r.y, out).multiplyScalar(Math.cbrt(Math.max(r.z, 0)));
}
const _c: [number, number, number] = [0, 0, 0];
/** The shaders' curl3 on the CPU (4 cells a unit), about -1..1. */
export function curl3(p: THREE.Vector3, out = new THREE.Vector3()): THREE.Vector3 {
  const c = curl3Raw(p.x * 4, p.y * 4, p.z * 4, _c);
  return out.set(c[0], c[1], c[2]);
}
/** The shaders' noise3 on the CPU, 0..1. */
export function noise3(p: THREE.Vector3): number {
  return noise3Raw(p.x * 4, p.y * 4, p.z * 4, 7) * 0.5 + 0.5;
}
export function smoothstep(e0: number, e1: number, x: number): number {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
}

export interface SwarmBehaviour {
  spawn(idx: number, h: THREE.Vector4, p: THREE.Vector3, v: THREE.Vector3): void;
  step(swarm: Swarm, idx: number, h: THREE.Vector4, a: Agent, dt: number): void;
}

export class Swarm {
  readonly agents: Agent[];
  spawnFrac = 0;
  /** Min corner xyz, cell size (m). */
  readonly gridBox = new THREE.Vector4(-8, 0, -8, 0.5);
  private readonly cells = new Float32Array(GN * GN * GN * 4);
  private readonly _h = new THREE.Vector4();
  private readonly _g = new THREE.Vector4();

  constructor(count: number) {
    this.agents = Array.from({ length: count }, () => ({ pos: new THREE.Vector3(), vel: new THREE.Vector3(), age: 0, state: 0 }));
  }

  reset(): void {
    for (const a of this.agents) {
      a.pos.set(0, 0, 0);
      a.vel.set(0, 0, 0);
      a.age = 0;
      a.state = 0;
    }
    this.spawnFrac = 0;
  }

  /** Velocity sum xyz and count round p, trilinear. */
  at(px: number, py: number, pz: number, out = this._g): THREE.Vector4 {
    const b = this.gridBox;
    let cx = (px - b.x) / b.w - 0.5, cy = (py - b.y) / b.w - 0.5, cz = (pz - b.z) / b.w - 0.5;
    const top = GN - 0.5;
    if (cx < -0.5 || cy < -0.5 || cz < -0.5 || cx > top || cy > top || cz > top) return out.set(0, 0, 0, 0);
    cx = Math.min(Math.max(cx, 0), GN - 1);
    cy = Math.min(Math.max(cy, 0), GN - 1);
    cz = Math.min(Math.max(cz, 0), GN - 1);
    const x0 = Math.floor(cx), y0 = Math.floor(cy), z0 = Math.floor(cz);
    const fx = cx - x0, fy = cy - y0, fz = cz - z0;
    const x1 = Math.min(x0 + 1, GN - 1), y1 = Math.min(y0 + 1, GN - 1), z1 = Math.min(z0 + 1, GN - 1);
    out.set(0, 0, 0, 0);
    const C = this.cells;
    const add = (x: number, y: number, z: number, w: number) => {
      const i = ((z * GN + y) * GN + x) * 4;
      out.x += C[i] * w; out.y += C[i + 1] * w; out.z += C[i + 2] * w; out.w += C[i + 3] * w;
    };
    add(x0, y0, z0, (1 - fx) * (1 - fy) * (1 - fz));
    add(x1, y0, z0, fx * (1 - fy) * (1 - fz));
    add(x0, y1, z0, (1 - fx) * fy * (1 - fz));
    add(x1, y1, z0, fx * fy * (1 - fz));
    add(x0, y0, z1, (1 - fx) * (1 - fy) * fz);
    add(x1, y0, z1, fx * (1 - fy) * fz);
    add(x0, y1, z1, (1 - fx) * fy * fz);
    add(x1, y1, z1, fx * fy * fz);
    return out;
  }

  n(x: number, y: number, z: number): number {
    return this.at(x, y, z, this._h).w;
  }

  /** Boids on the grid: flock = (alignment, separation, cohesion, -), rest density per cell. */
  boids(p: THREE.Vector3, v: THREE.Vector3, flock: THREE.Vector4, rest: number, out: THREE.Vector3): THREE.Vector3 {
    const g = this.at(p.x, p.y, p.z);
    const n = g.w, c = this.gridBox.w;
    const al = flock.x * smoothstep(0.5, 3, n), inv = 1 / Math.max(n, 1e-3);
    out.set((g.x * inv - v.x) * al, (g.y * inv - v.y) * al, (g.z * inv - v.z) * al);
    const grad = (s: number, k: number) => {
      const e = c * s;
      out.x += (this.n(p.x + e, p.y, p.z) - this.n(p.x - e, p.y, p.z)) * 0.5 / rest * k;
      out.y += (this.n(p.x, p.y + e, p.z) - this.n(p.x, p.y - e, p.z)) * 0.5 / rest * k;
      out.z += (this.n(p.x, p.y, p.z + e) - this.n(p.x, p.y, p.z - e)) * 0.5 / rest * k;
    };
    grad(1, -flock.y * smoothstep(0.25 * rest, 1.2 * rest, n));
    grad(2.5, flock.z * (1 - smoothstep(0.4 * rest, 1.5 * rest, n)));
    return out;
  }

  step(behaviour: SwarmBehaviour, dt: number): void {
    const C = this.cells, b = this.gridBox;
    C.fill(0);
    for (const a of this.agents) {
      if (a.state !== 1) continue;
      const x = Math.floor((a.pos.x - b.x) / b.w), y = Math.floor((a.pos.y - b.y) / b.w), z = Math.floor((a.pos.z - b.z) / b.w);
      if (x < 0 || y < 0 || z < 0 || x >= GN || y >= GN || z >= GN) continue;
      const i = ((z * GN + y) * GN + x) * 4;
      C[i] += a.vel.x; C[i + 1] += a.vel.y; C[i + 2] += a.vel.z; C[i + 3] += 1;
    }
    const h = new THREE.Vector4();
    this.agents.forEach((a, idx) => {
      swarmHash(idx, h);
      if (a.state === 0) {
        if (h.x >= this.spawnFrac) return;
        a.state = 1;
        a.age = 0;
        behaviour.spawn(idx, h, a.pos, a.vel);
      } else if (a.state >= 5) return;
      else {
        a.age += dt;
        behaviour.step(this, idx, h, a, dt);
      }
      if (!Number.isFinite(a.pos.x + a.pos.y + a.pos.z + a.vel.x + a.vel.y + a.vel.z) || a.pos.lengthSq() >= 1e12) {
        a.pos.set(0, -100, 0);
        a.vel.set(0, 0, 0);
        a.state = 5;
      }
    });
  }
}
