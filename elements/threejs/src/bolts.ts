// Lightning bolts for three.js games: a pool of 32, each a main channel (256 segments), 8 branches
// (32) and 12 sub-branches (12), after Reed & Wyvill 1994. Each frame the strips are built from a
// handful of numbers per bolt with the original's own path maths (boltPathJS), then shaded in TSL:
// the hot filament (core) and the wide halo (glow). The same picture on WebGPU and WebGL2.
//
// Ported from Ultra Elements' Bolts.js (MIT, see the pack's LICENSE-ultra-elements).

import * as THREE from "three/webgpu";
import { attribute, exp, float, sin, uv, vec4 } from "three/tsl";
import { lnoise, pcg, urand } from "./noise";

export const MAX = 32;
const STRANDS: [number, number][] = [[256, 1], [32, 8], [12, 12]];
const VERTS = STRANDS.reduce((s, [seg, n]) => s + (seg + 1) * 2 * n, 0);

export interface Bolt {
  a: THREE.Vector3;
  b: THREE.Vector3;
  seed: number;
  branchSeed: number;
  branches: number;
  subBranches: number;
  jag: number;
  width: number;
  color: THREE.Color;
  glowColor: THREE.Color;
  intensity: number;
  glowWidth: number;
  reveal: number;
  snapToFloor: boolean;
  rough: number;
  fine: boolean;
  vary: number;
  stroke: number;
  dart: number;
  branchLevel: number;
  residual: number;
}

export function defaultBolt(): Bolt {
  return {
    a: new THREE.Vector3(), b: new THREE.Vector3(0, 1, 0), seed: 1, branchSeed: 1, branches: 8, subBranches: 12, jag: 0.11, width: 0.03,
    color: new THREE.Color(0.82, 0.9, 1.0), glowColor: new THREE.Color(0.05, 0.075, 0.2), intensity: 60, glowWidth: 12, reveal: 1,
    snapToFloor: false, rough: 0.5, fine: false, vary: 0, stroke: 1, dart: -1, branchLevel: 1, residual: 0,
  };
}

const _u = new THREE.Vector3(), _v = new THREE.Vector3(), _d = new THREE.Vector3();
const UP = new THREE.Vector3(0, 1, 0), RIGHT = new THREE.Vector3(1, 0, 0);

function boltPath(A: THREE.Vector3, B: THREE.Vector3, t: number, seed: number, jag: number, freq: number, octaves: number, freeEnd: number, gain: number, out: THREE.Vector3): THREE.Vector3 {
  _d.subVectors(B, A);
  const L = _d.length();
  _d.multiplyScalar(1 / Math.max(L, 1e-6));
  _u.crossVectors(_d, Math.abs(_d.y) < 0.99 ? UP : RIGHT).normalize();
  _v.crossVectors(_d, _u);
  let n1 = 0, n2 = 0, amp = 1, f = freq;
  for (let k = 0; k < octaves; k++) {
    const s = pcg((seed + Math.imul(k, 0x9e3779b9)) >>> 0);
    n1 += amp * lnoise(t * f, s);
    n2 += amp * lnoise(t * f, (s ^ 0x5bd1e995) >>> 0);
    amp *= gain;
    f *= 2;
  }
  const env = Math.sqrt(Math.max(Math.sin(Math.PI * t * (1 - 0.5 * freeEnd)), 0));
  const k = L * jag * env;
  return out.lerpVectors(A, B, t).addScaledVector(_u, n1 * k).addScaledVector(_v, n2 * k);
}

function deviate(T: THREE.Vector3, h: number, out: THREE.Vector3): THREE.Vector3 {
  const th = THREE.MathUtils.degToRad(25 + 25 * urand(h + 1)), ph = 2 * Math.PI * urand(h + 2);
  const ub = new THREE.Vector3().crossVectors(T, Math.abs(T.y) < 0.99 ? UP : RIGHT).normalize();
  const vb = new THREE.Vector3().crossVectors(T, ub);
  return out.copy(T).multiplyScalar(Math.cos(th)).addScaledVector(ub, Math.sin(th) * Math.cos(ph)).addScaledVector(vb, Math.sin(th) * Math.sin(ph));
}

const smoothstep = (e0: number, e1: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};

export class Bolts {
  private slots: (Bolt | null)[] = new Array(MAX).fill(null);
  private rng = 0x2545f491;
  /** The floor's height (crawl arcs hug it). */
  floor = 0;
  readonly cores: THREE.Mesh;
  readonly glows: THREE.Mesh;

  constructor(brightness: THREE.UniformNode<"float", number>) {
    this.cores = this.mesh(false, brightness);
    this.glows = this.mesh(true, brightness);
  }

  private mesh(glow: boolean, brightness: THREE.UniformNode<"float", number>): THREE.Mesh {
    const geometry = new THREE.BufferGeometry();
    const n = VERTS * MAX;
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(n * 3), 3).setUsage(THREE.DynamicDrawUsage));
    geometry.setAttribute("uv", new THREE.BufferAttribute(new Float32Array(n * 2), 2).setUsage(THREE.DynamicDrawUsage));
    geometry.setAttribute("boltColor", new THREE.BufferAttribute(new Float32Array(n * 3), 3).setUsage(THREE.DynamicDrawUsage));
    geometry.setAttribute("boltEdge", new THREE.BufferAttribute(new Float32Array(n * 4), 4).setUsage(THREE.DynamicDrawUsage));
    geometry.setIndex(new THREE.BufferAttribute(new Uint32Array(n * 3), 1).setUsage(THREE.DynamicDrawUsage));
    geometry.setDrawRange(0, 0);
    const material = new THREE.MeshBasicNodeMaterial({ transparent: true, depthWrite: false, side: THREE.DoubleSide });
    material.blending = THREE.AdditiveBlending;
    const color = attribute("boltColor", "vec3");
    const edge = attribute("boltEdge", "vec4");
    const y = uv().y.mul(2).sub(1);
    const r2 = y.mul(y);
    if (glow) {
      // A tight halo hugging the core plus the wide glow; both reach 0 at the edge.
      const g = exp(r2.mul(-3)).sub(0.0498).mul(0.55).add(exp(r2.mul(-18)).mul(0.45)).max(0);
      material.colorNode = vec4(color.mul(g).mul(brightness), 1);
    } else {
      // A hot filament twisting inside a softer body inside a saturated sheath (edge.w: metres along).
      const env = float(1).sub(r2);
      const o = y.sub(sin(edge.w.mul(9).add(sin(edge.w.mul(3.7)).mul(2.1))).mul(0.3));
      const body = exp(r2.mul(-5));
      const rgb = color.mul(exp(o.mul(o).mul(-26)).mul(0.62).add(body.mul(0.38))).add(edge.xyz.mul(2).mul(float(1).sub(body))).mul(env.mul(env));
      material.colorNode = vec4(rgb.mul(brightness), 1);
    }
    const mesh = new THREE.Mesh(geometry, material);
    mesh.frustumCulled = false;
    mesh.name = glow ? "Bolts (glow)" : "Bolts (core)";
    mesh.renderOrder = glow ? 4 : 5;
    return mesh;
  }

  acquire(bolt: Partial<Bolt>): number | null {
    const i = this.slots.indexOf(null);
    if (i < 0) return null;
    const b = defaultBolt();
    for (const [k, v] of Object.entries(bolt)) {
      const key = k as keyof Bolt;
      if (v instanceof THREE.Vector3) (b[key] as THREE.Vector3).copy(v);
      else if (v instanceof THREE.Color) (b[key] as THREE.Color).copy(v);
      else (b as unknown as Record<string, unknown>)[key] = v;
    }
    this.slots[i] = b;
    return i;
  }

  get(i: number | null): Bolt | null {
    return i === null ? null : (this.slots[i] ?? null);
  }

  release(i: number | null): void {
    if (i !== null && i >= 0 && i < MAX) this.slots[i] = null;
  }

  /** A point `t` along a bolt's main channel, as drawn. */
  point(i: number | null, t: number, out: THREE.Vector3): THREE.Vector3 | null {
    const b = this.get(i);
    if (!b) return null;
    boltPath(b.a, b.b, t, pcg(b.seed >>> 0), b.jag, 2, 7 + (b.fine ? 1 : 0), 0, b.rough, out);
    if (b.snapToFloor) out.y = this.floor + 0.03;
    return out;
  }

  seed(): number {
    this.rng = pcg(this.rng);
    return this.rng & 0xffffff;
  }

  private readonly _p = new THREE.Vector3();
  private readonly _pp = new THREE.Vector3();
  private readonly _pn = new THREE.Vector3();
  private readonly _sA = new THREE.Vector3();
  private readonly _sB = new THREE.Vector3();
  private readonly _T = new THREE.Vector3();
  private readonly _side = new THREE.Vector3();
  private readonly _eye = new THREE.Vector3();
  private readonly _cam = new THREE.Vector3();
  private readonly _view = new THREE.Vector3();

  /** Builds both meshes for this frame, as `camera` sees them (`resolutionY`: the canvas's height in pixels). */
  draw(camera: THREE.PerspectiveCamera, resolutionY: number): void {
    camera.updateMatrixWorld();
    this._cam.setFromMatrixPosition(camera.matrixWorld);
    const pxPerMetre = (0.5 * resolutionY) / Math.tan(THREE.MathUtils.degToRad(camera.fov) / 2);
    for (const glow of [false, true]) {
      const mesh = glow ? this.glows : this.cores;
      const g = mesh.geometry;
      const P = (g.getAttribute("position") as THREE.BufferAttribute).array as Float32Array;
      const U = (g.getAttribute("uv") as THREE.BufferAttribute).array as Float32Array;
      const C = (g.getAttribute("boltColor") as THREE.BufferAttribute).array as Float32Array;
      const E = (g.getAttribute("boltEdge") as THREE.BufferAttribute).array as Float32Array;
      const I = (g.index as THREE.BufferAttribute).array as Uint32Array;
      let v = 0, idx = 0;
      for (const b of this.slots) {
        if (!b || b.intensity <= 0 || b.reveal <= 0) continue;
        for (let strand = 0, s = 0; s < STRANDS.length; s++) {
          for (let j = 0; j < STRANDS[s][1]; j++, strand++) {
            const written = this.strand(b, strand, STRANDS[s][0], glow, pxPerMetre, camera, P, U, C, E, v);
            for (let i = 0; i + 1 < written / 2; i++) {
              const a = v + i * 2;
              I.set([a, a + 1, a + 2, a + 1, a + 3, a + 2], idx);
              idx += 6;
            }
            v += written;
          }
        }
      }
      g.setDrawRange(0, idx);
      for (const name of ["position", "uv", "boltColor", "boltEdge"]) (g.getAttribute(name) as THREE.BufferAttribute).needsUpdate = true;
      (g.index as THREE.BufferAttribute).needsUpdate = true;
    }
  }

  // One strand's vertices (the shader's work in the original); returns how many it wrote.
  private strand(b: Bolt, strand: number, segments: number, glow: boolean, pxPerMetre: number, camera: THREE.PerspectiveCamera, P: Float32Array, U: Float32Array, C: Float32Array, E: Float32Array, v0: number): number {
    const nb = b.branches, ns = b.subBranches;
    const seed = pcg(b.seed >>> 0), bseed = b.branchSeed >>> 0;
    const L = b.a.distanceTo(b.b), jag = b.jag, reveal = b.reveal, gain = b.rough, vary = b.vary, res = b.residual;
    const sA = this._sA.copy(b.a), sB = this._sB.copy(b.b);
    let sSeed = seed, freq = 2, freeEnd = 0, vis = reveal, wMul = 1, iMulBase = 1, sJag = jag, len = L, tm = 0;
    let oct = 7 + (b.fine ? 1 : 0);
    let branchTm = -1;
    if (strand > 0) {
      const sub = strand > 8;
      const bi = sub ? (strand - 9) % Math.max(nb, 1) : strand - 1;
      if (sub ? strand - 9 >= ns || nb === 0 : bi >= nb) return 0;
      const bh = pcg((bseed + Math.imul(bi, 0x632be5ab)) >>> 0);
      const tb = 0.05 + 0.7 * urand(bh);
      branchTm = tb;
      boltPath(b.a, b.b, tb, seed, jag, freq, oct, 0, gain, sA);
      const Tm = boltPath(b.a, b.b, tb + 0.05, seed, jag, freq, oct, 0, gain, this._T).sub(sA).normalize();
      len = (0.15 + 0.25 * urand(bh + 3)) * L;
      sB.copy(sA).add(deviate(Tm, bh, this._p).multiplyScalar(len));
      sSeed = pcg(bh + 4);
      freq = 2;
      oct = 5;
      freeEnd = 1;
      sJag = jag * 1.3;
      vis = ((reveal - tb) * L) / len;
      wMul = 0.55;
      iMulBase = 0.45;
      if (sub) {
        const sh = pcg((bseed + Math.imul(strand, 0x2c1b3c6d)) >>> 0);
        const ts = 0.1 + 0.6 * urand(sh);
        const q0 = boltPath(sA, sB, ts, sSeed, sJag, freq, oct, 1, gain, this._pp).clone();
        const Tq = boltPath(sA, sB, ts + 0.1, sSeed, sJag, freq, oct, 1, gain, this._pn).sub(q0).normalize();
        const len2 = (0.3 + 0.3 * urand(sh + 3)) * len;
        vis = ((vis - ts) * len) / len2;
        sA.copy(q0);
        sB.copy(q0).add(deviate(Tq, sh, this._p).multiplyScalar(len2));
        len = len2;
        sSeed = pcg(sh + 4);
        freq = 1.5;
        oct = 3;
        wMul = 0.35;
        iMulBase = 0.25;
      }
    }
    if (vis <= 0) return 0;
    const soft = glow ? 1.5 : 0.25;
    let hs = strand === 0 ? 4 : strand <= 8 ? 2 : 1;
    if (glow) {
      oct = Math.max(oct - 2, 2);
      hs *= 2;
    }
    const h = hs / segments;
    let w = v0;
    for (let i = 0; i <= segments; i++) {
      const t = i / segments;
      tm = strand > 0 ? branchTm : t;
      let wm = wMul, iMul = iMulBase;
      if (strand > 0) {
        wm *= (1 - 0.6 * t) * (0.6 + 0.4 * b.branchLevel);
        iMul *= (1 - 0.7 * t) * b.branchLevel * (1 - res) * (1 - res);
      }
      if (b.stroke < 1) {
        const below = (tm - (1 - b.stroke)) * L;
        const f = smoothstep(-soft, 0, below);
        iMul *= 0.1 + (1 + 3 * Math.exp(-Math.max(below, 0) / 1.5) - 0.1) * f;
      }
      if (b.dart >= 0) {
        const behind = (b.dart - tm) * L;
        const f = smoothstep(-soft, 0, behind);
        iMul *= 0.12 + (1 + 7 * Math.exp(-Math.max(behind, 0) / 2) - 0.12) * f;
      }
      let wVar = 1;
      const x = t * len;
      if (vary > 0) {
        const hv = (sSeed ^ 0x3c6ef372) >>> 0;
        const n2 = lnoise(x * 1.9, hv + 97);
        iMul *= Math.exp(vary * (0.75 * lnoise(x * 0.45, hv) + 0.45 * n2 + 0.25 * lnoise(x * 5.3, hv + 311)));
        wVar = 1 + vary * (0.4 * lnoise(x * 0.8, hv + 191) + 0.2 * n2);
        if (strand === 0) {
          wVar *= 1 + vary * 0.7 * t * t;
          iMul *= 1 + vary * 0.6 * t * t;
        }
      }
      if (res > 0) {
        const bead = 0.5 + 0.35 * lnoise(x * 1.3, sSeed + 733) + 0.15 * lnoise(x * 4.1, sSeed + 1009);
        iMul *= smoothstep(res * 1.15 - 0.3, res * 1.15 + 0.05, bead);
        wVar *= 1 + 1.2 * res;
      }
      const tt = Math.min(t, vis);
      const p = boltPath(sA, sB, tt, sSeed, sJag, freq, oct, freeEnd, gain, this._p);
      const pP = boltPath(sA, sB, Math.max(tt - h, 0), sSeed, sJag, freq, oct, freeEnd, gain, this._pp);
      const pN = boltPath(sA, sB, Math.min(tt + h, 1), sSeed, sJag, freq, oct, freeEnd, gain, this._pn);
      if (b.snapToFloor) p.y = pP.y = pN.y = this.floor + 0.03;
      if (vis < 1) iMul *= 1 + 3 * Math.exp((-(vis - tt) * len) / 0.3);
      const Ts = this._T.subVectors(pN, pP);
      const eye = this._eye.subVectors(p, this._cam);
      let mu = Ts.dot(eye);
      mu *= mu / Math.max(Ts.lengthSq() * eye.lengthSq(), 1e-6);
      iMul *= 1 + vary * 2 * mu * mu;
      const viewZ = Math.max(-this._view.copy(p).applyMatrix4(camera.matrixWorldInverse).z, 1e-3);
      const side = this._side.crossVectors(Ts, eye);
      if (side.lengthSq() > 1e-14) side.normalize();
      else side.set(1, 0, 0);
      // The original draws glows at half resolution: their 1.5-pixel floor is in those pixels.
      const pxPerM = glow ? pxPerMetre * 0.5 : pxPerMetre;
      const width = b.width * wm * wVar * (glow ? b.glowWidth : 1);
      const px = (width * pxPerM) / viewZ;
      const clamped = Math.max(px, 1.5);
      const aa = px / clamped;
      let hw = (0.5 * width * clamped) / Math.max(px, 1e-6);
      let r = 0, gg = 0, bb = 0;
      if (glow) {
        hw = Math.min(hw * smoothstep(0, 0.25, 1 - mu), 0.07 * viewZ);
        const cap = smoothstep(0, Math.min(1.5 * hw, 0.3 * len), Math.min(t, Math.min(vis, 1) - t) * len);
        const k = b.intensity * iMul * aa * cap;
        r = b.glowColor.r * k;
        gg = b.glowColor.g * k;
        bb = b.glowColor.b * k;
      } else {
        hw = Math.min(hw, 0.012 * viewZ);
        const k = b.intensity * iMul * aa;
        r = b.color.r * k;
        gg = b.color.g * k;
        bb = b.color.b * k;
      }
      for (const sgn of [-1, 1]) {
        P.set([p.x + side.x * sgn * hw, p.y + side.y * sgn * hw, p.z + side.z * sgn * hw], w * 3);
        U.set([t, (sgn + 1) / 2], w * 2);
        C.set([r, gg, bb], w * 3);
        const ek = glow ? 0 : b.intensity * iMul * aa;
        E.set([b.glowColor.r * ek, b.glowColor.g * ek, b.glowColor.b * ek, x], w * 4);
        w++;
      }
    }
    return w - v0;
  }
}
