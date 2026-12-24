// Spikes: rock and ice spikes that erupt from the ground (the engine's vfx::spikes; after Ultra
// Elements' Spikes.js). 48 at a time; 4 variants of each, all in one buffer per material, where
// every instance collapses the other three variants, so each material is one instanced draw.
//
// Rock: lit PBR (MeshStandardNodeMaterial) with the original's strata, fractures, dust, bump and
// heat (blackbody glow in the fractures and on the broken face). Ice: refracts the scene behind it
// through each crystal's exact convex exit, with absorption, frost, interior veils, glints and a
// glowing growth front.
//
//   const id = fx.spikes.spawn({ pos, dir: new THREE.Vector3(0, 1, 0), height: 2, material: "ice" });
//   const s = fx.spikes.get(id); if (s) s.heat = 0.5;

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import type { Expr, FxShared } from "./fx";
import { sceneLight } from "./volumes";

// TSL's own types fight mixed float/vector maths (see fx.ts `Expr`).
const {
  abs, attribute, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, cos, cross, dFdx, dFdy, dot, exp, float, floor, Discard, Fn, fract, fwidth,
  If, inverseSqrt, Loop, length, max, mix, normalize, normalView, normalWorld, positionGeometry, positionLocal, positionView, positionWorld, pow, reflect, refract,
  screenCoordinate, select, sign, sin, smoothstep, step, uniform, vec2, vec3, vec4, viewportSharedTexture } = TSL as Expr;

export const MAX_SPIKES = 48;

export type SpikeMaterial = "rock" | "ice";

export interface Spike {
  /** Its base on the ground. */
  pos: THREE.Vector3;
  /** Which way it grows (normalised for you). */
  dir: THREE.Vector3;
  height: number;
  radius: number;
  material: SpikeMaterial;
  delay: number;
  rise: number;
  life: number;
  crumble: number;
  /** 0..1: rock glowing hot. */
  heat: number;
  seed: number;
}

export type SpikeStage = "waiting" | "rising" | "standing" | "crumbling";

export interface SpikeState extends Spike {
  active: boolean;
  age: number;
  stage: SpikeStage;
  emerge: number;
  fade: number;
  /** The unit spike to the world, now. */
  matrix: THREE.Matrix4;
  /** Its body as a capsule. */
  capsule: { a: THREE.Vector3; b: THREE.Vector3; radius: number };
  /** Its tip in the world, now. */
  top(out: THREE.Vector3): THREE.Vector3;
}

const DEFAULTS = { height: 2, radius: 0.4, material: "rock" as SpikeMaterial, delay: 0, rise: 0.15, life: 4, crumble: 0.6, heat: 0, seed: 0 };

/** How every spike looks (the original's `fx.spikes.uniforms`; spells set these). */
export interface SpikeLook {
  /** Strata contrast, vein width, heat glow, bump. */
  rockLook: THREE.Vector4;
  rockDust: THREE.Color;
  /** Absorption per metre. */
  iceAbsorb: THREE.Vector3;
  /** IOR, frost, interior, glints. */
  iceLook: THREE.Vector4;
  /** The growth front's glow. */
  iceGlow: THREE.Vector3;
}

const UP = new THREE.Vector3(0, 1, 0);

function lcg(seed: number): () => number {
  let s = seed >>> 0 || 1;
  return () => (s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296;
}

// --- geometry (the original's, unchanged) --------------------------------------------------

function rockVariant(seed: number): { pos: number[]; rock: number[] } {
  const rand = lcg(seed * 7919 + 13);
  const sides = 7 + ((rand() * 3) | 0);
  const layers = 7 + ((rand() * 2) | 0);
  const tipY = 0.84 + rand() * 0.08;
  const ang = Array.from({ length: sides }, (_, i) => ((i + (rand() - 0.5) * 0.55) / sides) * Math.PI * 2);
  const bulge = Array.from({ length: sides }, () => 0.86 + rand() * 0.26);
  const prof = (y: number) => 0.1 + 0.9 * Math.pow(Math.max(1 - Math.max(y, 0) / 1.02, 0), 0.9);
  const bounds = [-0.25];
  for (let l = 1; l < layers; l++) bounds.push(tipY * Math.pow(l / layers, 0.85) + (rand() - 0.5) * 0.03);
  bounds.push(tipY);
  const rings: { pts: number[][]; layer: number; seam: boolean }[] = [];
  for (let l = 0; l < layers; l++) {
    const ox = (rand() - 0.5) * 0.12, oz = (rand() - 0.5) * 0.12, k = 0.9 + rand() * 0.2, tw = (rand() - 0.5) * 0.12;
    const lr = rand();
    const y0 = bounds[l] + (l ? 0.006 : 0), y1 = bounds[l + 1];
    for (const [f, jit] of [[0, 0.04], [0.5, 0.1], [1, 0.04]]) {
      const y = y0 + (y1 - y0) * f;
      const r = prof(y) * k;
      rings.push({
        layer: lr,
        seam: f === 0 && l > 0,
        pts: ang.map((a, i) => {
          const rr = r * bulge[i] * (1 + (rand() - 0.5) * jit * 2);
          return [Math.cos(a + tw) * rr + ox * r, y, Math.sin(a + tw) * rr + oz * r];
        }),
      });
    }
  }
  const top = rings[rings.length - 1];
  const apex = [top.pts[0][0] * 0.2 + (rand() - 0.5) * 0.08, tipY + 0.08 + rand() * 0.1, top.pts[0][2] * 0.2 + (rand() - 0.5) * 0.08];
  const cn = new THREE.Vector3((rand() - 0.5) * 1.2, 1, (rand() - 0.5) * 1.2).normalize();
  const cut = tipY + 0.02 + rand() * 0.04;
  const flatten = (p: number[]) => {
    const d = p[0] * cn.x + (p[1] - cut) * cn.y + p[2] * cn.z;
    return d > 0 ? [p[0] - cn.x * d, p[1] - cn.y * d, p[2] - cn.z * d] : p;
  };
  const pos: number[] = [], rock: number[] = [];
  const tri = (a: number[], b: number[], c: number[], layer: number, seam: number) => {
    pos.push(...flatten(a), ...flatten(b), ...flatten(c));
    for (let i = 0; i < 3; i++) rock.push(layer, seam);
  };
  for (let r = 0; r < rings.length - 1; r++) {
    const A = rings[r], B = rings[r + 1];
    const seam = B.seam ? 1 : 0, layer = seam ? A.layer : B.layer;
    for (let i = 0; i < sides; i++) {
      const j = (i + 1) % sides;
      tri(A.pts[i], B.pts[j], A.pts[j], layer, seam);
      tri(A.pts[i], B.pts[i], B.pts[j], layer, seam);
    }
  }
  for (let i = 0; i < sides; i++) tri(top.pts[i], apex, top.pts[(i + 1) % sides], top.layer, 0);
  return { pos, rock };
}

function iceVariant(seed: number): { pos: number[]; c0: number[]; c1: number[]; c2: number[] } {
  const rand = lcg(seed * 104729 + 7);
  const crystals: { b: THREE.Vector3; a: THREE.Vector3; w: number; L: number; T: number }[] = [];
  const tiltMain = new THREE.Vector3((rand() - 0.5) * 0.18, 1, (rand() - 0.5) * 0.18).normalize();
  crystals.push({ b: new THREE.Vector3(0, -0.25, 0), a: tiltMain, w: 0.3 + rand() * 0.06, L: 0.98 - rand() * 0.06, T: 0.24 + rand() * 0.1 });
  const n = 4 + ((rand() * 3) | 0);
  for (let i = 0; i < n; i++) {
    const az = ((i + rand() * 0.6) / n) * Math.PI * 2, tilt = 0.35 + rand() * 0.45;
    const a = new THREE.Vector3(Math.cos(az) * Math.sin(tilt), Math.cos(tilt), Math.sin(az) * Math.sin(tilt));
    const r0 = 0.25 + rand() * 0.25;
    const w = 0.1 + rand() * 0.12;
    crystals.push({ b: new THREE.Vector3(Math.cos(az) * r0, -0.25, Math.sin(az) * r0), a, w, L: 0.25 + rand() * 0.4 + w, T: w * (0.9 + rand() * 0.9) });
  }
  const pos: number[] = [], c0: number[] = [], c1: number[] = [], c2: number[] = [];
  const s = new THREE.Vector3(), u = new THREE.Vector3(), v = new THREE.Vector3();
  for (const c of crystals) {
    s.set(rand() - 0.5, rand() - 0.5, rand() - 0.5).cross(c.a).normalize();
    u.crossVectors(c.a, s);
    const R = c.w / Math.cos(Math.PI / 6);
    const ring = (h: number) =>
      Array.from({ length: 6 }, (_, k) => {
        const t = ((k - 0.5) * Math.PI) / 3;
        return v.copy(c.b).addScaledVector(c.a, h).addScaledVector(s, Math.cos(t) * R).addScaledVector(u, Math.sin(t) * R).toArray();
      });
    const lo = ring(0), hi = ring(c.L), apex = v.copy(c.b).addScaledVector(c.a, c.L + c.T).toArray();
    const tri = (p: number[], q: number[], r: number[]) => {
      pos.push(...p, ...q, ...r);
      for (let i = 0; i < 3; i++) {
        c0.push(c.b.x, c.b.y, c.b.z, c.w);
        c1.push(c.a.x, c.a.y, c.a.z, c.L);
        c2.push(s.x, s.y, s.z, c.T);
      }
    };
    for (let k = 0; k < 6; k++) {
      const j = (k + 1) % 6;
      tri(lo[k], lo[j], hi[j]);
      tri(lo[k], hi[j], hi[k]);
      tri(hi[k], hi[j], apex);
    }
  }
  return { pos, c0, c1, c2 };
}

// WebGPU allows 8 vertex buffers: the per-vertex extras share one interleaved buffer (with the
// variant), the per-instance data another.
function merged(variants: Record<string, number[]>[], extra: [string, number][], instanced: [string, number][]): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(variants.flatMap((v) => v.pos), 3));
  const count = g.attributes.position.count;
  const vstride = 1 + extra.reduce((n, [, size]) => n + size, 0);
  const vdata = new Float32Array(count * vstride);
  let row = 0;
  variants.forEach((v, vi) => {
    for (let k = 0; k < v.pos.length / 3; k++, row++) {
      let o = row * vstride;
      vdata[o++] = vi;
      for (const [name, size] of extra) for (let c = 0; c < size; c++) vdata[o++] = v[name][k * size + c];
    }
  });
  const vbuf = new THREE.InterleavedBuffer(vdata, vstride);
  g.setAttribute("aVariant", new THREE.InterleavedBufferAttribute(vbuf, 1, 0));
  let off = 1;
  for (const [name, size] of extra) {
    g.setAttribute(name, new THREE.InterleavedBufferAttribute(vbuf, size, off));
    off += size;
  }
  const istride = instanced.reduce((n, [, size]) => n + size, 0);
  const ibuf = new THREE.InstancedInterleavedBuffer(new Float32Array(MAX_SPIKES * istride), istride);
  ibuf.setUsage(THREE.DynamicDrawUsage);
  off = 0;
  for (const [name, size] of instanced) {
    g.setAttribute(name, new THREE.InterleavedBufferAttribute(ibuf, size, off));
    off += size;
  }
  g.computeVertexNormals();
  return g;
}

// --- shared TSL ------------------------------------------------------------------------------

const hash33 = (q: Expr) => {
  const p = fract(q.mul(vec3(0.1031, 0.103, 0.0973)));
  const p3 = p.add(dot(p, p.yxz.add(33.33)));
  return fract(p3.xxy.add(p3.yxx).mul(p3.zyx));
};

const ign = (px: Expr) => fract(float(52.9829189).mul(fract(dot(px, vec2(0.06711056, 0.00583715)))));

/** The crumble's dither: false where the pixel is gone. */
const faded = (fade: Expr) => fade.lessThan(1).and(fade.add(ign(screenCoordinate.xy).sub(0.5).mul(0.25)).lessThan(ign(screenCoordinate.yx.add(17))));

const vein = (n: Expr, w: Expr) => {
  const fw = fwidth(n);
  return float(1).sub(smoothstep(w, w.add(fw.mul(1.5)), abs(n.sub(0.5)))).mul(w).div(w.add(fw.mul(0.75)));
};

function fracture(o: Expr, h: Expr, h2: Expr, jag: Expr, R: Expr, H: Expr): Expr {
  const th = h2.x.mul(6.2831853);
  const n = normalize(vec3(cos(th), h2.y.sub(0.5).mul(0.7), sin(th)));
  const q = o.sub(vec3(h.x.sub(0.5).mul(0.9).mul(R), h.y.mul(0.55).add(0.2).mul(H), h.z.sub(0.5).mul(0.9).mul(R)));
  const d = dot(q, n).add(jag);
  const L = h2.z.mul(0.33).add(0.22).mul(H);
  const qp = q.sub(n.mul(dot(q, n)));
  const taper = clamp(float(1).sub(dot(qp, qp).div(L.mul(L))), 0, 1);
  const w = taper.mul(taper).mul(0.012).add(0.004);
  const fw = fwidth(d);
  const cover = float(1).sub(smoothstep(w.mul(0.3), w.add(fw), abs(d))).mul(w).div(w.add(fw.mul(0.75))).mul(step(0, taper.sub(0.02)));
  return vec3(cover, abs(d), taper);
}

export class Spikes {
  /** How spikes look; spells set these. */
  readonly look: SpikeLook = {
    rockLook: new THREE.Vector4(1, 0.022, 1, 1),
    rockDust: new THREE.Color(0.15, 0.13, 0.11),
    iceAbsorb: new THREE.Vector3(2.6, 0.75, 0.3),
    iceLook: new THREE.Vector4(1.31, 1, 1, 1),
    iceGlow: new THREE.Vector3(0.6, 1.6, 2.6),
  };
  readonly spikes: SpikeState[];
  private readonly rock: THREE.InstancedMesh;
  private readonly ice: THREE.InstancedMesh;
  private readonly u = {
    rockLook: uniform(new THREE.Vector4(1, 0.022, 1, 1)),
    rockDust: uniform(new THREE.Vector3(0.15, 0.13, 0.11)),
    iceAbsorb: uniform(new THREE.Vector3(2.6, 0.75, 0.3)),
    iceLook: uniform(new THREE.Vector4(1.31, 1, 1, 1)),
    iceGlow: uniform(new THREE.Vector3(0.6, 1.6, 2.6)),
    sunDir: uniform(new THREE.Vector3(0.3, 0.9, 0.2)),
    sunColor: uniform(new THREE.Vector3(9.7, 9.7, 9.7)),
    ambient: uniform(new THREE.Vector3(0.56, 0.62, 0.74)),
  };
  private nextSeed = 0x2545f491;

  constructor(
    readonly scene: THREE.Scene,
    readonly shared: FxShared,
  ) {
    const rockGeo = merged([0, 1, 2, 3].map(rockVariant), [["rock", 2]], [["aSpike", 4], ["aSize", 4], ["aLean", 4]]);
    const iceGeo = merged([0, 1, 2, 3].map(iceVariant), [["c0", 4], ["c1", 4], ["c2", 4]], [["aSpike", 4], ["aSize", 4], ["aInv0", 4], ["aInv1", 4], ["aInv2", 4]]);
    this.rock = new THREE.InstancedMesh(rockGeo, this.rockMaterial(), MAX_SPIKES);
    this.ice = new THREE.InstancedMesh(iceGeo, this.iceMaterial(), MAX_SPIKES);
    for (const [m, name] of [[this.rock, "Spikes (rock)"], [this.ice, "Spikes (ice)"]] as const) {
      m.name = name;
      m.count = 0;
      m.frustumCulled = false;
      m.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      scene.add(m);
    }
    this.rock.castShadow = true;
    this.rock.receiveShadow = true;
    this.spikes = Array.from({ length: MAX_SPIKES }, () => {
      const s: SpikeState = {
        ...DEFAULTS,
        pos: new THREE.Vector3(),
        dir: new THREE.Vector3(0, 1, 0),
        active: false,
        age: 0,
        stage: "waiting",
        emerge: 0,
        fade: 1,
        matrix: new THREE.Matrix4(),
        capsule: { a: new THREE.Vector3(), b: new THREE.Vector3(), radius: 0 },
        top(out) {
          return out.set(0, 1.02, 0).applyMatrix4(this.matrix);
        },
      };
      return s;
    });
  }

  private rockMaterial(): THREE.MeshStandardNodeMaterial {
    const u = this.u, shared = this.shared;
    const spike = attribute("aSpike", "vec4");
    const size = attribute("aSize", "vec4");
    const lean = attribute("aLean", "vec4");
    const vRock = attribute("rock", "vec2");
    const other = abs(attribute("aVariant", "float").sub(spike.x)).greaterThan(0.5);
    const m = new THREE.MeshStandardNodeMaterial({ roughness: 0.85, metalness: 0 });
    m.positionNode = select(other, vec3(0), positionLocal);
    const obj = positionGeometry.mul(vec3(size.x, size.y, size.x));
    const o = obj.add(spike.w.mul(vec3(3.7, 1.3, 5.1)));
    const nA = shared.noise3v(o.mul(0.33));
    const nB = shared.noise3v(o.mul(1.1).add(0.37));
    const nC = shared.noise3v(o.mul(3.4).add(0.71));
    const b = obj.y.mul(4.5).add(nA.r.sub(0.5).mul(0.7)).add(vRock.x.mul(2));
    const s = fract(b);
    const strata = smoothstep(0.62, 0.68, s).mul(float(1).sub(smoothstep(0.84, 0.9, s))).mul(smoothstep(0.3, 0.55, nA.b));
    const lam = smoothstep(0.8, 0.92, fract(obj.y.mul(17).add(nB.r.mul(0.8)))).mul(0.35);
    const wN = normalWorld;
    const hu = obj.y.div(max(size.y, 0.01));
    const heat = clamp(spike.y, 0, 1);
    const warm = float(1).sub(smoothstep(0.1, 0.9, hu).mul(0.65));
    const jag = nB.r.sub(0.5).mul(0.016).add(nC.g.sub(0.5).mul(0.006));
    const crack = vein(nB.r, u.rockLook.y.mul(0.35));
    const f0 = fracture(obj, hash33(vec3(spike.w, 0, 3.1)), hash33(vec3(spike.w, 0, 8.7)), jag, size.x, size.y);
    const f1 = fracture(obj, hash33(vec3(spike.w, 1, 3.1)), hash33(vec3(spike.w, 1, 8.7)), jag, size.x, size.y);
    const h2k = hash33(vec3(spike.w, 2, 3.1));
    const f2 = fracture(obj, h2k, hash33(vec3(spike.w, 2, 8.7)), jag, size.x, size.y).mul(step(0.5, h2k.y));
    const leanXZ = lean.xz.div(max(length(lean.xyz), 1e-4));
    const face = smoothstep(0.2, 0.75, dot(normalize(wN.xz.add(1e-5)), leanXZ.negate().div(max(length(leanXZ), 1e-4))))
      .mul(smoothstep(0.1, 0.35, length(leanXZ)))
      .mul(smoothstep(0.15, 0.5, length(wN.xz)));
    const gFace = face.mul(float(1).sub(smoothstep(0, 0.22, hu.add(nB.g.sub(0.5).mul(0.15))))).mul(smoothstep(0.45, 0.75, nB.r.add(nC.r.sub(0.5).mul(0.3))));
    const seam = vRock.y.mul(smoothstep(0.45, 0.7, nA.g));
    const gVein = max(max(max(f0.x, f1.x), f2.x), seam.mul(face));
    const gGlow = max(max(max(f0.x.mul(f0.z), f1.x.mul(f1.z)), f2.x.mul(f2.z)).mul(warm), seam.mul(face).mul(warm).mul(0.6));
    const gHalo = max(max(exp(f0.y.div(-0.02)).mul(f0.z), exp(f1.y.div(-0.02)).mul(f1.z)), exp(f2.y.div(-0.02)).mul(f2.z)).mul(warm);
    const dirt = max(float(1).sub(smoothstep(0.02, nA.b.mul(0.2).add(0.18), hu)), smoothstep(0.45, 0.85, wN.y).mul(smoothstep(0.4, 0.62, nB.g.add(nC.r.mul(0.1)))).mul(0.75)).mul(
      float(1).sub(smoothstep(0.05, 0.35, spike.y).mul(0.85)),
    );
    m.colorNode = Fn(() => {
      If(faded(spike.z), () => {
        Discard();
      });
      const basalt = vec3(0.04, 0.038, 0.036).mul(nB.r.mul(0.6).add(0.7)).mul(vRock.x.mul(0.3).add(0.85)).mul(nC.g.mul(0.4).add(0.8));
      const strataC = vec3(0.12, 0.1, 0.08).mul(nA.g.mul(0.4).add(0.8)).mul(nC.b.mul(0.3).add(0.85));
      const albedo = mix(basalt, strataC, clamp(strata.add(lam).mul(u.rockLook.x), 0, 1)).toVar();
      albedo.mulAssign(float(1).sub(smoothstep(0.1, 0.6, spike.y).mul(0.55)));
      albedo.assign(mix(albedo, u.rockDust.mul(nC.r.mul(0.6).add(0.7)), dirt));
      albedo.mulAssign(smoothstep(0.25, 0.6, nC.a).mul(0.25).add(0.75));
      albedo.mulAssign(float(1).sub(face.mul(smoothstep(0.1, 0.5, spike.y)).mul(0.6)));
      albedo.mulAssign(float(1).sub(max(max(gVein, seam).mul(0.75), max(crack.mul(0.3), gHalo.mul(0.25)))));
      return vec4(albedo, 1);
    })();
    m.roughnessNode = mix(mix(0.88, 0.62, strata).sub(gVein.mul(0.25)), 0.97, dirt);
    const bump = nB.r.mul(0.45).add(nA.r.mul(0.3)).add(nC.r.mul(0.25)).sub(gVein.mul(0.6)).sub(crack.mul(0.2)).add(strata.mul(0.15));
    m.normalNode = Fn(() => {
      const dpdx = dFdx(positionView), dpdy = dFdy(positionView);
      const dhx = dFdx(bump), dhy = dFdy(bump);
      const n = normalView;
      const r1 = cross(dpdy, n), r2 = cross(n, dpdx);
      const det = dot(dpdx, r1);
      const grad = sign(det).mul(r1.mul(dhx).add(r2.mul(dhy))).mul(u.rockLook.w.mul(0.02));
      return normalize(n.mul(abs(det)).sub(grad));
    })();
    const T = mix(800, 1500, heat);
    const h2 = heat.mul(heat);
    m.emissiveNode = shared.emit(
      shared
        .blackbody(T)
        .mul(gGlow)
        .mul(h2)
        .mul(10)
        .add(shared.blackbody(T.mul(0.7)).mul(gHalo.mul(h2).mul(0.9).add(gFace.mul(h2).mul(0.35)).add(smoothstep(0.85, 1, heat).mul(0.05))))
        .mul(u.rockLook.z),
    );
    return m;
  }

  private iceMaterial(): THREE.MeshBasicNodeMaterial {
    const u = this.u, shared = this.shared;
    const spike = attribute("aSpike", "vec4");
    const size4 = attribute("aSize", "vec4");
    const inv0 = attribute("aInv0", "vec4"), inv1 = attribute("aInv1", "vec4"), inv2 = attribute("aInv2", "vec4");
    const c0 = attribute("c0", "vec4"), c1 = attribute("c1", "vec4"), c2 = attribute("c2", "vec4");
    const other = abs(attribute("aVariant", "float").sub(spike.x)).greaterThan(0.5);
    const m = new THREE.MeshBasicNodeMaterial();
    m.transparent = true;
    m.depthWrite = true;
    m.side = THREE.FrontSide;
    m.positionNode = select(other, vec3(0), positionLocal);
    m.colorNode = Fn(() => {
      If(faded(spike.z), () => {
        Discard();
      });
      const local = positionGeometry;
      const N = normalize(normalWorld);
      const V = normalize(cameraPosition.sub(positionWorld));
      const NoV = max(dot(N, V), 1e-3);
      const ior = u.iceLook.x;
      const size = vec3(size4.x, size4.y, size4.x);
      const hf = local.y;
      const R = refract(V.negate(), N, float(1).div(ior));
      const ld = vec3(dot(inv0.xyz, R), dot(inv1.xyz, R), dot(inv2.xyz, R));
      // The exact convex exit through this crystal's 13 planes.
      const b = c0.xyz, a = c1.xyz, s = c2.xyz, uu = cross(a, s);
      const w = c0.w, L = c1.w, Tt = c2.w;
      const apex = b.add(a.mul(L.add(Tt)));
      const il = inverseSqrt(Tt.mul(Tt).add(w.mul(w)));
      const tMin = float(1e3).toVar(), nExit = a.toVar(), s1 = float(-1e3).toVar(), s2 = float(-1e3).toVar();
      const plane = (n: Expr, off: Expr) => {
        const dn = dot(ld, n), sd = dot(local, n).sub(off);
        If(dn.greaterThan(1e-5), () => {
          const t = sd.negate().div(dn);
          If(t.lessThan(tMin), () => {
            tMin.assign(t);
            nExit.assign(n);
          });
        });
        If(sd.greaterThan(s1), () => {
          s2.assign(s1);
          s1.assign(sd);
        }).ElseIf(sd.greaterThan(s2), () => {
          s2.assign(sd);
        });
      };
      const cs = vec2(1, 0).toVar();
      Loop(6, () => {
        const n = s.mul(cs.x).add(uu.mul(cs.y));
        plane(n, dot(b, n).add(w));
        const mm = n.mul(Tt).add(a.mul(w)).mul(il);
        plane(mm, dot(apex, mm));
        cs.assign(vec2(cs.x.mul(0.5).sub(cs.y.mul(0.8660254)), cs.y.mul(0.5).add(cs.x.mul(0.8660254))));
      });
      plane(a.negate(), dot(b, a).negate());
      const edge = s2.negate();
      const thick = clamp(tMin, 0, 4);
      const nX = normalize(inv0.xyz.mul(nExit.x).add(inv1.xyz.mul(nExit.y)).add(inv2.xyz.mul(nExit.z)));
      const R2 = refract(R, nX.negate(), ior).toVar();
      const tir = select(dot(R2, R2).lessThan(1e-4), float(1), float(0));
      If(tir.greaterThan(0.5), () => {
        R2.assign(reflect(R, nX));
      });
      const pExit = positionWorld.add(R.mul(thick));
      const clip = cameraProjectionMatrix.mul(cameraViewMatrix).mul(vec4(pExit.add(R2.mul(0.5)), 1));
      const ndc = clip.xy.div(clip.w);
      const ruv = clamp(vec2(ndc.x.mul(0.5).add(0.5), float(0.5).sub(ndc.y.mul(0.5))), 0.002, 0.998);
      const bg = viewportSharedTexture(ruv).rgb;
      const path = thick.add(tir.mul(size4.x).mul(0.6));
      const Tr = exp(u.iceAbsorb.negate().mul(path));
      const sunDir = u.sunDir, sunColor = u.sunColor, ambient = u.ambient;
      const NoL = max(dot(N, sunDir), 0);
      const H = normalize(sunDir.add(V));
      const ga = 0.0016;
      const nh = max(dot(N, H), 0);
      const dd = nh.mul(nh).mul(ga * ga - 1).add(1);
      const D = float(ga * ga).div(dd.mul(dd).mul(Math.PI));
      const Vs = float(0.5).div(mix(NoV.mul(NoL).mul(2), NoL.add(NoV), ga));
      const sunSpec = D.mul(Vs).mul(NoL).mul(Math.PI);
      const irr = ambient.add(sunColor.mul(NoL));
      const irrOmni = ambient.add(sunColor.mul(0.5));
      const seedOff = spike.w.mul(0.13);
      const scat = float(0).toVar();
      const ldS = ld.mul(size);
      for (let i = 1; i <= 3; i++) {
        const f = i * 0.25;
        const q = local.mul(size).add(ldS.mul(thick).mul(f));
        const nn = shared.noise3v(q.mul(0.42).add(seedOff));
        const veil = smoothstep(0.6, 0.95, nn.r).mul(0.35);
        const bubble = smoothstep(0.84, 0.95, nn.a).mul(1.6);
        const crack = smoothstep(0.03, 0, abs(nn.g.sub(0.55))).mul(smoothstep(0.3, 0.6, nn.r)).mul(1.4);
        scat.addAssign(veil.add(bubble).add(crack).mul(exp(u.iceAbsorb.x.negate().mul(thick).mul(f))));
      }
      scat.mulAssign(u.iceLook.z.div(3));
      const fn = shared.noise3v(local.mul(size).mul(1.7).add(seedOff));
      const ew = c0.w.mul(0.07);
      const fe = shared.noise3v(local.mul(size).mul(5).add(seedOff));
      const ewl = ew.mul(fe.r.mul(fe.r).mul(1.8).add(0.2));
      const frost = smoothstep(ewl, ewl.mul(0.15), edge.sub(fe.g.sub(0.5).mul(ew).mul(0.8))).toVar();
      frost.assign(max(frost, smoothstep(0.12, 0, hf.add(fn.g.sub(0.5).mul(0.12)))));
      frost.assign(max(frost, smoothstep(0.84, 0.97, fn.b).mul(0.3)));
      const front = size4.z, glow = size4.w;
      const above = smoothstep(front.sub(0.02), front.add(0.02), hf).mul(glow);
      frost.assign(clamp(max(frost, above).mul(u.iceLook.y), 0, 1));
      const F = pow(float(1).sub(NoV), 5).mul(0.982).add(0.018);
      const up = reflect(V.negate(), N).y;
      const refl = ambient.mul(mix(0.8, 1.4, clamp(up.mul(0.5).add(0.5), 0, 1)));
      const inscat = vec3(0.04, 0.34, 0.62).mul(irrOmni).mul(0.5);
      const body = bg.mul(Tr).add(inscat.mul(vec3(1).sub(Tr))).add(vec3(0.8, 0.92, 1).mul(irrOmni).mul(scat).mul(0.2)).add(inscat.mul(tir).mul(0.4));
      const col = body.mul(float(1).sub(F)).add(refl.mul(F).add(sunColor.mul(F).mul(sunSpec)).mul(float(1).sub(frost.mul(0.8)))).toVar();
      col.assign(mix(col, vec3(0.82, 0.9, 1).mul(irr), frost.mul(0.85)));
      const gq = local.mul(size).mul(26);
      const gh = hash33(floor(gq).add(floor(V.mul(5)).mul(17)));
      const tw = pow(sin(shared.time.mul(7).add(gh.y.mul(60))).mul(0.5).add(0.5), 6);
      const spot = smoothstep(0.35, 0, length(fract(gq).sub(0.5).sub(gh.sub(0.5).mul(0.4))));
      const px = length(fwidth(gq));
      const glint = step(0.93, gh.x).mul(spot).mul(tw).mul(smoothstep(1.2, 0.4, px)).mul(frost.add(0.4));
      col.addAssign(irr.mul(6).mul(glint).mul(u.iceLook.w));
      const band = exp(abs(hf.sub(front)).mul(-26)).mul(glow);
      col.addAssign(shared.emit(u.iceGlow.mul(band.mul(3).add(above.mul(0.35)))));
      return vec4(col, 1);
    })();
    return m;
  }

  /** Spawns a spike; null when all 48 are live. */
  spawn(opts: Partial<Spike> = {}): number | null {
    const i = this.spikes.findIndex((s) => !s.active);
    if (i < 0) return null;
    const h = this.spikes[i];
    Object.assign(h, DEFAULTS);
    h.dir.set(0, 1, 0);
    this.nextSeed = (Math.imul(this.nextSeed, 1664525) + 1013904223) >>> 0;
    h.seed = this.nextSeed >>> 8;
    for (const [k, v] of Object.entries(opts)) {
      if (v instanceof THREE.Vector3) (h[k as "pos" | "dir"] as THREE.Vector3).copy(v);
      else if (v !== undefined) (h as unknown as Record<string, unknown>)[k] = v;
    }
    h.dir.normalize();
    h.age = 0;
    h.stage = "waiting";
    h.emerge = 0;
    h.fade = 1;
    h.active = true;
    this.pose(h, -h.height, 0.75, 1, 0);
    return i;
  }

  get(id: number | null): SpikeState | null {
    if (id === null) return null;
    const s = this.spikes[id];
    return s && s.active ? s : null;
  }

  release(id: number | null): void {
    if (id !== null && this.spikes[id]) this.spikes[id].active = false;
  }

  /** Spikes up (rising, standing or crumbling) now. */
  get live(): number {
    return this.rock.count + this.ice.count;
  }

  private readonly _q = new THREE.Quaternion();
  private readonly _qt = new THREE.Quaternion();
  private readonly _qy = new THREE.Quaternion();
  private readonly _ax = new THREE.Vector3();
  private readonly _p = new THREE.Vector3();
  private readonly _s = new THREE.Vector3();
  private readonly _inv = new THREE.Matrix4();

  private pose(h: SpikeState, offset: number, radial: number, axial: number, tilt: number): void {
    const yaw = ((h.seed * 0.6180339887) % 1) * Math.PI * 2;
    this._qy.setFromAxisAngle(UP, yaw);
    this._q.setFromUnitVectors(UP, h.dir);
    if (tilt) {
      this._ax.set(Math.cos(h.seed), 0, Math.sin(h.seed));
      this._q.multiply(this._qt.setFromAxisAngle(this._ax, tilt));
    }
    this._q.multiply(this._qy);
    this._p.copy(h.pos).addScaledVector(h.dir, offset);
    this._s.set(h.radius * radial, h.height * axial, h.radius * radial);
    h.matrix.compose(this._p, this._q, this._s);
    h.capsule.a.set(0, 0.1, 0).applyMatrix4(h.matrix);
    h.capsule.b.set(0, 0.78, 0).applyMatrix4(h.matrix);
    h.capsule.radius = h.radius * radial * 0.5;
  }

  update(dt: number, _camera: THREE.Camera): void {
    const look = this.look, u = this.u;
    u.rockLook.value.copy(look.rockLook);
    u.rockDust.value.set(look.rockDust.r, look.rockDust.g, look.rockDust.b);
    u.iceAbsorb.value.copy(look.iceAbsorb);
    u.iceLook.value.copy(look.iceLook);
    u.iceGlow.value.copy(look.iceGlow);
    sceneLight(this.scene, u.sunDir.value, u.sunColor.value, u.ambient.value);
    let rocks = 0, ices = 0;
    const smooth = (a: number, b: number, x: number) => {
      const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
      return t * t * (3 - 2 * t);
    };
    const easeOutBack = (x: number) => {
      const y = x - 1;
      return 1 + 2.70158 * y * y * y + 1.70158 * y * y;
    };
    for (const h of this.spikes) {
      if (!h.active) continue;
      h.age += dt;
      const t = h.age - h.delay;
      if (t < 0) {
        h.stage = "waiting";
        continue;
      }
      if (t >= h.life + h.crumble) {
        h.active = false;
        continue;
      }
      const ice = h.material === "ice";
      let offset: number, radial = 1, axial = 1, tilt = 0;
      if (t < h.life) {
        const x = Math.min(1, t / Math.max(h.rise, 1e-3));
        h.stage = x < 1 ? "rising" : "standing";
        h.emerge = easeOutBack(x);
        offset = (h.emerge - 1) * h.height;
        radial = 0.75 + 0.25 * Math.min(h.emerge, 1);
        h.fade = 1;
      } else {
        h.stage = "crumbling";
        const v = (t - h.life) / Math.max(h.crumble, 1e-3);
        offset = -v * v * h.height * (ice ? 0.25 : 0.55);
        radial = 1 - (ice ? 0.45 : 0.3) * v;
        axial = 1 - (ice ? 0.35 : 0.2) * v;
        tilt = (ice ? 0.05 : 0.22) * v * v;
        h.fade = 1 - smooth(ice ? 0.1 : 0.25, 1, v);
      }
      this.pose(h, offset, radial, axial, tilt);
      const mesh = ice ? this.ice : this.rock;
      const n = ice ? ices++ : rocks++;
      mesh.setMatrixAt(n, h.matrix);
      const g = mesh.geometry;
      const fu = ice ? Math.min(1, t / Math.max(h.rise * 4, 0.3)) : 1;
      (g.getAttribute("aSpike") as THREE.InterleavedBufferAttribute).setXYZW(n, h.seed & 3, h.heat, h.fade, (h.seed % 997) / 997);
      (g.getAttribute("aSize") as THREE.InterleavedBufferAttribute).setXYZW(n, h.radius, h.height, fu * 1.3 - 0.05, ice ? 1 - smooth(0.75, 1, fu) : 0);
      if (ice) {
        const e = this._inv.copy(h.matrix).invert().elements;
        (g.getAttribute("aInv0") as THREE.InterleavedBufferAttribute).setXYZW(n, e[0], e[4], e[8], e[12]);
        (g.getAttribute("aInv1") as THREE.InterleavedBufferAttribute).setXYZW(n, e[1], e[5], e[9], e[13]);
        (g.getAttribute("aInv2") as THREE.InterleavedBufferAttribute).setXYZW(n, e[2], e[6], e[10], e[14]);
      } else {
        const e = h.matrix.elements;
        (g.getAttribute("aLean") as THREE.InterleavedBufferAttribute).setXYZW(n, e[4], e[5], e[6], 0);
      }
    }
    for (const [mesh, count] of [[this.rock, rocks], [this.ice, ices]] as const) {
      mesh.count = count;
      mesh.visible = count > 0;
      if (!count) continue;
      mesh.instanceMatrix.needsUpdate = true;
      (mesh.geometry.getAttribute("aSpike") as THREE.InterleavedBufferAttribute).data.needsUpdate = true;
    }
  }
}
