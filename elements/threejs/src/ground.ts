// The ground field: what effects leave on the floor - heat, char, wet, frost (A) and crack, acid,
// corruption, glow (B) - the three.js twin of the engine's vfx::ground, after Ultra Elements'
// GroundField.js. The same CPU field (heat diffuses, chars and dries; frost grows in dendrites;
// cracks run along a vein network; corruption spreads; acid creeps; glow fades) and the same
// floor overlay (ground.wesl, here in TSL), drawn over the game's own floor.
//
//   fx.ground.splat({ x, z, radius: 1.5, heat: 0.6, char: 0.4 });
//   fx.ground.splat({ pattern: "line", x, z, x2, z2, width: 0.3, crack: 2, heat: 0.8 });
//   const [heat, char, wet, frost, crack, acid, corruption, glow] = fx.ground.at(x, z);

import * as THREE from "three/webgpu";
import { abs, atan, cameraPosition, clamp, dFdx, dFdy, Discard, dot, exp, float, floor, fract, Fn, fwidth, If, length, max, min, mix, normalize, positionWorld, pow, sin, step, texture, uniform, vec2, vec3, vec4 } from "three/tsl";
import type { Expr, FxShared } from "./fx";

export type Pattern = "radial" | "lichtenberg" | "ring" | "noise" | "line";

/** What a splat leaves (amounts add; frost, crack and corruption raise a front's potential). */
export interface Splat {
  x?: number;
  z?: number;
  radius?: number;
  heat?: number;
  char?: number;
  wet?: number;
  frost?: number;
  crack?: number;
  acid?: number;
  corruption?: number;
  glow?: number;
  /** Anything but these is radial (as the original). */
  pattern?: Pattern | string;
  seed?: number;
  angle?: number;
  /** A line's far end. */
  x2?: number;
  z2?: number;
  /** A line's half width or a ring's width (0: radius for a line, 0.18 x radius for a ring). */
  width?: number;
  /** How much a ring wanders and breaks. */
  lobe?: number;
}

const PATTERNS: Record<string, number> = { radial: 0, lichtenberg: 1, ring: 2, noise: 3, line: 4 };
export const MAX_SPLATS = 16;
const MAX_REGIONS = 32, MAX_BOXES = 4, BANDS = 32;

/** The field's rates (world units, seconds), as the original's tuning. */
export const GROUND_PARAMS = {
  heatTau: 2.5, heatDiffusion: 0.012, charRate: 1.4, charTau: 25,
  evaporation: 0.9, wetTau: 45, melt: 1.2, frostTau: 7,
  frostSpeed: 1.6, frostDrop: 0.4, frostThreshold: 0.88, frostWaterDrop: 0.2,
  crackSpeed: 4, crackDrop: 0.6, crackTau: 9,
  corruptionSpeed: 1.1, corruptionDrop: 0.4, corruptionTau: 14,
  acidTau: 14, acidSpread: 0.0015, glowTau: 1, cleanse: 1.5,
};

interface Rect { x0: number; y0: number; x1: number; y1: number }
interface Queued { x: number; z: number; radius: number; pat: number; a: number[]; b: number[]; seed: number; angle: number; x2: number; z2: number; width: number; lobe: number }

const area = (r: Rect) => Math.max(0, r.x1 - r.x0) * Math.max(0, r.y1 - r.y0);
const union = (a: Rect, b: Rect): Rect => ({ x0: Math.min(a.x0, b.x0), y0: Math.min(a.y0, b.y0), x1: Math.max(a.x1, b.x1), y1: Math.max(a.y1, b.y1) });
const sm = (e0: number, e1: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};
const stp = (edge: number, x: number) => (x >= edge ? 1 : 0);
const mx = (a: number, b: number, t: number) => a + (b - a) * t;
const fr = (x: number) => x - Math.floor(x);
const glmod = (x: number, y: number) => x - y * Math.floor(x / y);

// Hash without Sine (Dave Hoskins, MIT), in f32 like the shaders.
const f = Math.fround;
function hash12(px: number, py: number): number {
  let x = fr(f(px * 0.1031)), y = fr(f(py * 0.1031)), z = fr(f(px * 0.1031));
  const d = f(x * f(y + 33.33) + f(y * f(z + 33.33)) + f(z * f(x + 33.33)));
  x = f(x + d); y = f(y + d); z = f(z + d);
  return fr(f(f(x + y) * z));
}
function hash33(qx: number, qy: number, qz: number, out: number[]): number[] {
  let x = fr(f(qx * 0.1031)), y = fr(f(qy * 0.103)), z = fr(f(qz * 0.0973));
  const d = f(x * f(y + 33.33) + f(y * f(x + 33.33)) + f(z * f(z + 33.33)));
  x = f(x + d); y = f(y + d); z = f(z + d);
  out[0] = fr(f(f(x + y) * z));
  out[1] = fr(f(f(x + x) * y));
  out[2] = fr(f(f(y + x) * x));
  return out;
}
function vnoise(x: number, y: number): number {
  const ix = Math.floor(x), iy = Math.floor(y), fx = x - ix, fy = y - iy;
  const ux = fx * fx * (3 - 2 * fx), uy = fy * fy * (3 - 2 * fy);
  return mx(mx(hash12(ix, iy), hash12(ix + 1, iy), ux), mx(hash12(ix, iy + 1), hash12(ix + 1, iy + 1), ux), uy);
}
const fbm2 = (x: number, y: number) => vnoise(x, y) * 0.5 + vnoise(x * 2.03 + 17.1, y * 2.03 + 17.1) * 0.3 + vnoise(x * 4.11 + 3.7, y * 4.11 + 3.7) * 0.2;
function vnoiseP(x: number, y: number, per: number, perY: number): number {
  const ix = Math.floor(x), iy = Math.floor(y), fx = x - ix, fy = y - iy;
  const ux = fx * fx * (3 - 2 * fx), uy = fy * fy * (3 - 2 * fy);
  const i0x = glmod(ix, per), i0y = perY > 0 ? glmod(iy, perY) : iy;
  const i1x = glmod(ix + 1, per), i1y = perY > 0 ? glmod(iy + 1, perY) : iy + 1;
  return mx(mx(hash12(i0x, i0y), hash12(i1x, i0y), ux), mx(hash12(i0x, i1y), hash12(i1x, i1y), ux), uy);
}
const _h = [0, 0, 0];
function voronoiEdge(x: number, y: number, seed: number): number {
  const ix = Math.floor(x), iy = Math.floor(y), fx = x - ix, fy = y - iy;
  let md = 8, mrx = 0, mry = 0, mgx = 0, mgy = 0;
  for (let j = -1; j <= 1; j++) for (let k = -1; k <= 1; k++) {
    hash33(ix + k, iy + j, seed, _h);
    const rx = k + _h[0] - fx, ry = j + _h[1] - fy, d = rx * rx + ry * ry;
    if (d < md) { md = d; mrx = rx; mry = ry; mgx = k; mgy = j; }
  }
  md = 8;
  for (let j = -2; j <= 2; j++) for (let k = -2; k <= 2; k++) {
    const gx = mgx + k, gy = mgy + j;
    hash33(ix + gx, iy + gy, seed, _h);
    const rx = gx + _h[0] - fx, ry = gy + _h[1] - fy;
    const dx = mrx - rx, dy = mry - ry;
    if (dx * dx + dy * dy > 1e-5) {
      const l = Math.hypot(rx - mrx, ry - mry);
      md = Math.min(md, (0.5 * (mrx + rx) * (rx - mrx) + 0.5 * (mry + ry) * (ry - mry)) / l);
    }
  }
  return md;
}

/** The static gate mask (frost needles, crack veins, corruption veins, tileable fbm). */
function bakeMask(n: number, minX: number, minZ: number, size: number): Float32Array {
  const out = new Float32Array(n * n * 4), needle = 9 * Math.min(1, n / 1024), nv = [0, 0, 0, 0, 0];
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) {
    const u = (x + 0.5) / n, v = (y + 0.5) / n, wx = minX + u * size, wz = minZ + v * size;
    for (let j = 0; j < 5; j++) { const s = j < 2 ? 0.9 : j < 4 ? 1.7 : 5; nv[j] = fbm2(wx * s + j * 9.1, wz * s + j * 9.1); }
    let frost = 0;
    for (let k = 0; k < 3; k++) {
      const an = k * 1.0472, s = Math.sin(an), c = Math.cos(an);
      const qx = c * wx - s * wz, qy = s * wx + c * wz + (nv[4] - 0.5) * 0.25;
      frost = Math.max(frost, 1 - Math.abs(vnoise(qx * 1.3 + k * 31.7, qy * needle + k * 31.7) * 2 - 1));
    }
    const wcx = wx + (nv[0] - 0.5) * 0.6, wcz = wz + (nv[1] - 0.5) * 0.6;
    const wvx = wx + (nv[2] - 0.5) * 1.4, wvz = wz + (nv[3] - 0.5) * 1.4;
    const e0 = voronoiEdge(wcx / 1.4, wcz / 1.4, 1) * 1.4, e1 = voronoiEdge(wcx / 0.45, wcz / 0.45, 2) * 0.45, e2 = voronoiEdge(wvx / 0.9, wvz / 0.9, 3) * 0.9;
    const gaps = vnoise(wx * 1.6 + 70, wz * 1.6 + 70);
    const crack = Math.max((1 - sm(0.02, 0.08, e0)) * sm(0.25, 0.35, gaps), (1 - sm(0.01, 0.06, e1)) * 0.75 * sm(0.5, 0.6, gaps));
    const corr = 1 - sm(0.02, 0.08, e2);
    let a = 0, amp = 0.5;
    for (let o = 0; o < 3; o++) { const per = 60 * (1 << o); a += vnoiseP(u * per, v * per, per, per) * amp; amp *= o === 0 ? 0.6 : 0.67; }
    out.set([frost, crack, corr, Math.min(1, Math.max(0, (a - 0.5) * 1.6 + 0.5))], (y * n + x) * 4);
  }
  return out;
}

/** The stone noise the overlay reads (the original arena's): 256² RGBA8, repeating, mipmapped. */
function stoneNoise(): THREE.DataTexture {
  const N = 256, data = new Uint8Array(N * N * 4);
  const hashi = (x: number, y: number, s: number) => {
    let h = (Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(s, 1274126177)) | 0;
    h = Math.imul(h ^ (h >>> 13), 1274126177);
    return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
  };
  const vn = (x: number, y: number, P: number, s: number) => {
    const xi = Math.floor(x), yi = Math.floor(y), fx = x - xi, fy = y - yi;
    const ux = fx * fx * (3 - 2 * fx), uy = fy * fy * (3 - 2 * fy);
    const x0 = ((xi % P) + P) % P, y0 = ((yi % P) + P) % P, x1 = (x0 + 1) % P, y1 = (y0 + 1) % P;
    const a = hashi(x0, y0, s), b = hashi(x1, y0, s), c = hashi(x0, y1, s), d = hashi(x1, y1, s);
    return a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy;
  };
  const fbm = (u: number, v: number, base: number, oct: number, s: number) => {
    let sum = 0, amp = 0.5, norm = 0;
    for (let o = 0; o < oct; o++) { const fq = base << o; sum += amp * vn(u * fq, v * fq, fq, s + o * 31); norm += amp; amp *= 0.5; }
    return sum / norm;
  };
  const C = 12, pts: number[] = [];
  for (let j = 0; j < C; j++) for (let i = 0; i < C; i++) pts.push(i + 0.1 + 0.8 * hashi(i, j, 91), j + 0.1 + 0.8 * hashi(i, j, 92));
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    const u = x / N, v = y / N, o = (y * N + x) * 4, cx = u * C, cy = v * C, ix = Math.floor(cx), iy = Math.floor(cy);
    let f1 = 9, f2 = 9;
    for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) {
      const gi = ix + di, gj = iy + dj, wi = ((gi % C) + C) % C, wj = ((gj % C) + C) % C;
      const d = Math.hypot(pts[(wj * C + wi) * 2] + (gi - wi) - cx, pts[(wj * C + wi) * 2 + 1] + (gj - wj) - cy);
      if (d < f1) { f2 = f1; f1 = d; } else if (d < f2) f2 = d;
    }
    data[o] = fbm(u, v, 4, 5, 1) * 255;
    data[o + 1] = fbm(u, v, 4, 5, 7) * 255;
    data[o + 2] = Math.min(f2 - f1, 1) * 255;
    data[o + 3] = fbm(u, v, 32, 2, 13) * 255;
  }
  const t = new THREE.DataTexture(data, N, N, THREE.RGBAFormat);
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.magFilter = THREE.LinearFilter;
  t.generateMipmaps = true;
  t.anisotropy = 4;
  t.needsUpdate = true;
  return t;
}

export class GroundField {
  readonly params = { ...GROUND_PARAMS };
  /** Draw the overlay. */
  visible = true;
  /** The floor's height (the overlay lies just above it). */
  height = 0;
  /** Craters (x, z, radius, strength): where heavy radial cracks landed. */
  readonly craters = [0, 1, 2, 3].map(() => new THREE.Vector4());
  /** Hot line cracks (fissure vents): (x, z, x2, z2) and (half width, strength, seed, -). */
  readonly fissures = [0, 1, 2, 3].map(() => ({ a: new THREE.Vector4(), b: new THREE.Vector4() }));
  /** The field as a texture: n wide, 2n tall, A over B (RGBA half floats). */
  texture!: THREE.DataTexture;
  readonly mesh: THREE.Mesh;

  private n = 0;
  private size = 0;
  private minX = 0;
  private minZ = 0;
  private a: Float32Array = new Float32Array(0);
  private b: Float32Array = new Float32Array(0);
  private sa: Float32Array = new Float32Array(0);
  private sb: Float32Array = new Float32Array(0);
  private mask: Float32Array = new Float32Array(0);
  private stamp = new Uint32Array(0);
  private frame = 0;
  private queued: Queued[] = [];
  private regions = Array.from({ length: MAX_REGIONS }, () => ({ x0: 0, z0: 0, x1: 0, z1: 0, until: -1 }));
  private band = 0;
  private bandDt = new Float32Array(BANDS);
  private time = 0;
  private seed = 0;
  private splatSeed = 1;
  private live: Rect | null = null;
  private liveSeen = false;
  private dirty: [number, number] | null = null;
  private readonly stone = stoneNoise();
  private readonly u = {
    rect: uniform(new THREE.Vector4()),
    n: uniform(512),
    craters: [0, 1, 2, 3].map(() => uniform(new THREE.Vector4())),
    fissA: [0, 1, 2, 3].map(() => uniform(new THREE.Vector4())),
    fissB: [0, 1, 2, 3].map(() => uniform(new THREE.Vector4())),
    sunDir: uniform(new THREE.Vector3(0.3, 0.9, 0.2)),
    sunColor: uniform(new THREE.Vector3(1, 1, 1)),
    ambient: uniform(new THREE.Vector3(0.3, 0.3, 0.35)),
  };
  private fieldNode: Expr;

  constructor(
    readonly scene: THREE.Scene,
    readonly shared: FxShared,
    { center = new THREE.Vector2(0, 0), size = 40, resolution = 512 } = {},
  ) {
    this.alloc(center, size, resolution);
    this.fieldNode = texture(this.texture);
    const material = new THREE.MeshBasicNodeMaterial();
    material.transparent = true;
    material.depthWrite = false;
    material.premultipliedAlpha = true;
    material.blending = THREE.NormalBlending;
    material.polygonOffset = true;
    material.polygonOffsetFactor = -2;
    material.polygonOffsetUnits = -2;
    material.fog = false;
    material.lights = false;
    material.colorNode = this.overlay();
    this.mesh = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), material);
    this.mesh.rotation.x = -Math.PI / 2;
    this.mesh.name = "Ground field";
    this.mesh.renderOrder = -1;
    this.mesh.frustumCulled = false;
    scene.add(this.mesh);
  }

  /** Moves and resizes the field (it starts empty again). */
  setArea(center: THREE.Vector2, size: number, resolution = this.n): void {
    const old = this.texture;
    this.alloc(center, size, resolution);
    this.fieldNode.value = this.texture;
    old?.dispose();
  }

  private alloc(center: THREE.Vector2, size: number, resolution: number): void {
    const n = Math.max(8, Math.round(resolution));
    this.n = n;
    this.size = size;
    this.minX = center.x - size / 2;
    this.minZ = center.y - size / 2;
    this.a = new Float32Array(n * n * 4);
    this.b = new Float32Array(n * n * 4);
    this.stamp = new Uint32Array(n * n);
    this.mask = bakeMask(n, this.minX, this.minZ, size);
    const t = new THREE.DataTexture(new Uint16Array(n * n * 2 * 4), n, 2 * n, THREE.RGBAFormat, THREE.HalfFloatType);
    t.minFilter = t.magFilter = THREE.LinearFilter;
    t.needsUpdate = true;
    this.texture = t;
    this.clear();
  }

  /** (min x, min z, size, 1 / size). */
  rect(): THREE.Vector4 {
    return new THREE.Vector4(this.minX, this.minZ, this.size, 1 / this.size);
  }

  /** Texels across. */
  get resolution(): number {
    return this.n;
  }

  /** Empties the field. */
  clear(): void {
    this.a.fill(0);
    this.b.fill(0);
    this.queued.length = 0;
    for (const c of this.craters) c.set(0, 0, 0, 0);
    for (const fi of this.fissures) { fi.a.set(0, 0, 0, 0); fi.b.set(0, 0, 0, 0); }
    for (const r of this.regions) r.until = -1;
    this.live = null;
    this.dirty = [0, this.n];
  }

  /** Queues a splat for the next step (up to 16 a frame; false when it's dropped). */
  splat(s: Splat): boolean {
    if (this.queued.length >= MAX_SPLATS) return false;
    const x = s.x ?? 0, z = s.z ?? 0, radius = s.radius ?? 1, pattern = s.pattern ?? "radial";
    const heat = s.heat ?? 0, char = s.char ?? 0, wet = s.wet ?? 0, frost = s.frost ?? 0;
    const crack = s.crack ?? 0, acid = s.acid ?? 0, corruption = s.corruption ?? 0, glow = s.glow ?? 0;
    let seed = s.seed;
    if (seed === undefined) {
      this.splatSeed = (Math.imul(this.splatSeed, 1664525) + 1013904223) >>> 0;
      seed = (this.splatSeed % 10000) / 100;
    }
    const x2 = s.x2 ?? x, z2 = s.z2 ?? z;
    const width = s.width || (pattern === "line" ? radius : radius * 0.18);
    const pat = PATTERNS[pattern] ?? 0;
    this.queued.push({ x, z, radius, pat, a: [heat, char, wet, frost], b: [crack, acid, corruption, glow], seed: glmod(seed, 100), angle: s.angle ?? 0, x2, z2, width, lobe: s.lobe ?? 0 });
    if (pat === 0 && crack >= 2) {
      let i = 0;
      for (let j = 1; j < 4; j++) if (this.craters[j].w < this.craters[i].w) i = j;
      this.craters[i].set(x, z, radius, crack);
    }
    if (pat === 4 && crack >= 1.5 && heat > 0.1 && width >= 0.25) {
      let i = -1, m = 0;
      for (let j = 0; j < 4; j++) {
        const fa = this.fissures[j].a;
        if (this.fissures[j].b.y > 0 && Math.abs(fa.x - x) < 0.05 && Math.abs(fa.y - z) < 0.05) i = j;
        if (this.fissures[j].b.y < this.fissures[m].b.y) m = j;
      }
      if (i < 0) { i = m; this.fissures[i].b.set(0, 0, 0, 0); }
      const fb = this.fissures[i].b;
      this.fissures[i].a.set(x, z, x2, z2);
      fb.set(Math.max(width, fb.x), Math.max(crack, fb.y), glmod(seed, 97), 0);
    }
    const p = this.params;
    const ext = pat === 4 ? width * 2.5 : radius * 1.6;
    const reach = Math.max(frost / p.frostDrop, crack / p.crackDrop, corruption / p.corruptionDrop, 0);
    const life = Math.min(20, Math.max(heat > 0 ? 3 * p.heatTau : 0, glow > 0 ? 3 * p.glowTau : 0,
      frost > 0 ? reach / p.frostSpeed * 1.5 + 1 : 0, crack > 0 ? reach / p.crackSpeed * 1.5 + 1 : 0,
      corruption > 0 ? reach / p.corruptionSpeed * 2 + 1 : 0, 0.5));
    const m = ext + reach + (heat > 0 ? 0.6 : 0.1);
    this.region(Math.min(x, x2) - m, Math.min(z, z2) - m, Math.max(x, x2) + m, Math.max(z, z2) + m, life);
    return true;
  }

  /** Keeps an area stepped every frame for `seconds` (where something keeps changing it). */
  touch(x: number, z: number, radius: number, seconds = 1): void {
    this.region(x - radius, z - radius, x + radius, z + radius, seconds);
  }

  private region(x0: number, z0: number, x1: number, z1: number, seconds: number): void {
    let r = this.regions.find((q) => q.until < this.time);
    let until = this.time + seconds;
    if (!r) {
      r = this.regions.reduce((a, b) => (b.until < a.until ? b : a));
      x0 = Math.min(x0, r.x0); z0 = Math.min(z0, r.z0); x1 = Math.max(x1, r.x1); z1 = Math.max(z1, r.z1);
      until = Math.max(until, r.until);
    }
    Object.assign(r, { x0, z0, x1, z1, until });
  }

  /** The field at (x, z): heat, char, wet, frost, crack, acid, corruption, glow (zeros off it). */
  at(x: number, z: number): number[] {
    const n = this.n;
    const fx = (x - this.minX) / this.size * n - 0.5, fz = (z - this.minZ) / this.size * n - 0.5;
    if (fx < -0.5 || fz < -0.5 || fx > n - 0.5 || fz > n - 0.5) return [0, 0, 0, 0, 0, 0, 0, 0];
    const x0 = Math.min(n - 1, Math.max(0, Math.floor(fx))), z0 = Math.min(n - 1, Math.max(0, Math.floor(fz)));
    const x1 = Math.min(n - 1, x0 + 1), z1 = Math.min(n - 1, z0 + 1);
    const tx = Math.min(1, Math.max(0, fx - x0)), tz = Math.min(1, Math.max(0, fz - z0));
    const out: number[] = [];
    for (const field of [this.a, this.b]) for (let c = 0; c < 4; c++) {
      const v = (xx: number, zz: number) => field[(zz * n + xx) * 4 + c];
      out.push(mx(mx(v(x0, z0), v(x1, z0), tx), mx(v(x0, z1), v(x1, z1), tx), tz));
    }
    return out;
  }

  /** Each frame, after the spells: steps the field and draws it. */
  update(dt: number, _camera: THREE.Camera): void {
    this.step(dt);
    this.upload();
    const u = this.u;
    u.rect.value.copy(this.rect());
    u.n.value = this.n;
    for (let i = 0; i < 4; i++) {
      u.craters[i].value.copy(this.craters[i]);
      u.fissA[i].value.copy(this.fissures[i].a);
      u.fissB[i].value.copy(this.fissures[i].b);
    }
    this.mesh.visible = this.visible;
    this.mesh.position.set(this.minX + this.size / 2, this.height + 0.004, this.minZ + this.size / 2);
    this.mesh.scale.set(this.size, this.size, 1);
    this.readLights();
  }

  private readLights(): void {
    let sun: THREE.DirectionalLight | null = null;
    const amb = new THREE.Vector3();
    this.scene.traverseVisible((o) => {
      const l = o as THREE.Light;
      if (!sun && (o as THREE.DirectionalLight).isDirectionalLight) sun = o as THREE.DirectionalLight;
      else if ((o as THREE.HemisphereLight).isHemisphereLight) {
        const h = o as THREE.HemisphereLight;
        // the floor faces up: mostly the sky's colour
        amb.x += (h.color.r * 0.75 + h.groundColor.r * 0.25) * h.intensity;
        amb.y += (h.color.g * 0.75 + h.groundColor.g * 0.25) * h.intensity;
        amb.z += (h.color.b * 0.75 + h.groundColor.b * 0.25) * h.intensity;
      } else if ((o as THREE.AmbientLight).isAmbientLight) {
        amb.x += l.color.r * l.intensity;
        amb.y += l.color.g * l.intensity;
        amb.z += l.color.b * l.intensity;
      }
    });
    this.u.ambient.value.copy(amb);
    if (sun) {
      const s = sun as THREE.DirectionalLight;
      this.u.sunDir.value.copy(s.position).sub(s.target.position).normalize();
      this.u.sunColor.value.set(s.color.r * s.intensity, s.color.g * s.intensity, s.color.b * s.intensity);
    }
  }

  private upload(): void {
    if (!this.dirty) return;
    const [y0, y1] = this.dirty;
    this.dirty = null;
    const n = this.n, data = (this.texture.image as { data: Uint16Array }).data, h = THREE.DataUtils.toHalfFloat;
    for (let y = y0; y < y1; y++) for (let x = 0; x < n * 4; x++) {
      data[y * n * 4 + x] = h(this.a[y * n * 4 + x]);
      data[(n + y) * n * 4 + x] = h(this.b[y * n * 4 + x]);
    }
    this.texture.needsUpdate = true;
  }

  // --- the simulation (the engine's ground.rs, step for step) ---

  private factors(dt: number, band: boolean): number[][] {
    const p = this.params, dx = this.size / this.n, adv = dt / dx, d = (tau: number) => Math.exp(-dt / tau);
    const k1 = [p.evaporation * dt, d(p.wetTau), p.melt * dt, d(p.frostTau)];
    const k3 = [Math.min(1, p.crackSpeed * adv), p.crackDrop * dx, d(p.crackTau), d(p.acidTau)];
    const k4 = [Math.min(1, p.corruptionSpeed * adv), p.corruptionDrop * dx, d(p.corruptionTau), d(p.glowTau)];
    return [
      [d(p.heatTau), Math.min(0.2, p.heatDiffusion * dt / (dx * dx)), p.charRate * dt, d(p.charTau)],
      k1,
      [Math.min(1, p.frostSpeed * adv), p.frostDrop * dx, p.frostThreshold, p.frostWaterDrop],
      k3,
      k4,
      [Math.min(0.2, p.acidSpread * dt / (dx * dx)), 1, p.cleanse * dt, dt],
      band ? [k1[3], k3[2], k4[2], 0] : [1, 1, 1, 0],
    ];
  }

  private cluster(): Rect[] {
    const n = this.n, s = n / this.size, boxes: Rect[] = [];
    const c = (v: number) => Math.min(n, Math.max(0, Math.round(v)));
    for (const r of this.regions) {
      if (r.until < this.time) continue;
      const q = { x0: c((r.x0 - this.minX) * s), y0: c((r.z0 - this.minZ) * s), x1: c((r.x1 - this.minX) * s), y1: c((r.z1 - this.minZ) * s) };
      if (q.x1 <= q.x0 || q.y1 <= q.y0) continue;
      const full = boxes.length === MAX_BOXES;
      let best = -1, extra = Infinity;
      boxes.forEach((b, i) => {
        const e = area(union(b, q)) - area(b) - area(q);
        if ((e < 0 || full) && e < extra) { best = i; extra = e; }
      });
      if (best < 0) boxes.push(q);
      else boxes[best] = union(boxes[best], q);
    }
    for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) {
      const u = union(boxes[i], boxes[j]);
      if (area(u) >= area(boxes[i]) + area(boxes[j])) continue;
      boxes[i] = u;
      boxes[j] = boxes[boxes.length - 1];
      boxes.pop();
      j = i;
    }
    return boxes;
  }

  private maskA(u: number, v: number): number {
    const n = this.n, x = u * n - 0.5, y = v * n - 0.5, xf = Math.floor(x), yf = Math.floor(y), tx = x - xf, ty = y - yf;
    const w = (i: number) => ((i % n) + n) % n;
    const m = this.mask, at = (xx: number, yy: number) => m[(w(yy) * n + w(xx)) * 4 + 3];
    return mx(mx(at(xf, yf), at(xf + 1, yf), tx), mx(at(xf, yf + 1), at(xf + 1, yf + 1), tx), ty);
  }

  private snoise(x: number, y: number): number {
    return this.maskA(x / 60, y / 60);
  }

  private splatShape(s: Queued, wx: number, wz: number): number {
    const R = s.radius, seed = s.seed, ca = Math.cos(s.angle), sa = Math.sin(s.angle);
    const dx = (wx - s.x) / R, dz = (wz - s.z) / R;
    const ndx = ca * dx - sa * dz, ndy = sa * dx + ca * dz, r = Math.hypot(ndx, ndy);
    const n = this.snoise(ndx * 3 + seed * 7.31, ndy * 3 + seed * 7.31);
    let m = 0;
    if (s.pat === 4) {
      const abx = s.x2 - s.x, abz = s.z2 - s.z, qx = wx - s.x, qz = wz - s.z, L = Math.max(Math.hypot(abx, abz), 1e-3);
      const tx = abx / L, tz = abz / L, along = qx * tx + qz * tz;
      const off = qx * -tz + qz * tx + (this.snoise(along * 2.2, seed * 7.31) - 0.5) * s.width * 3;
      const h = Math.min(1, Math.max(0, along / L));
      const hw = s.width * (0.35 + 0.65 * Math.sqrt(Math.min(1, Math.max(0, Math.min(h, 1 - h) * 6))));
      m = sm(hw, hw * 0.2, Math.abs(off)) * (0.7 + 0.3 * this.snoise(wx * 9 + seed, wz * 9 + seed)) * stp(-hw, along) * stp(along, L + hw);
    } else if (r < 1.6) {
      if (s.pat === 0) m = sm(1, 0.35, r + (n - 0.5) * 0.45) * (0.65 + 0.5 * n);
      else if (s.pat === 2) {
        const cx = ndx / Math.max(r, 1e-3), cy = ndy / Math.max(r, 1e-3);
        const lob = (this.snoise(cx * 1.4 + seed * 3.7, cy * 1.4 + seed * 3.7) - 0.5) * 3 * s.lobe;
        const x = (r - 1 - lob) * R / s.width + (n - 0.5) * 1.2;
        m = Math.exp(-x * x * 2) * (0.6 + 0.6 * n) * mx(1, sm(0.3, 0.55, this.snoise(cx * 2.7 + seed * 1.9, cy * 2.7 + seed * 1.9)), Math.min(s.lobe * 3, 1));
      } else if (s.pat === 3) m = sm(1, 0.6, r) * sm(0.45, 0.62, this.snoise(ndx * 2.2 + seed * 3.1 + 0.5, ndy * 2.2 + seed * 3.1 + 0.5) + (1 - r) * 0.15);
      else {
        const th = Math.atan2(ndy, ndx) / (2 * Math.PI) + 0.5, lr = Math.log(Math.max(r, 0.03));
        let near = 1;
        for (let o = 0; o < 4; o++) {
          const k = 7 * (1 << o);
          const warp = (this.snoise(ndx * (1.5 + o) + seed + o * 3.3, ndy * (1.5 + o) + seed + o * 3.3) - 0.5) * (0.25 / k + 0.02);
          const ridge = 1 - Math.abs(vnoiseP((th + warp) * k, lr * 0.6 + seed * 13 + o * 5.1, k, 0) * 2 - 1);
          const reach = sm(0.05 + o * 0.12, 0.15 + o * 0.15, r);
          m = Math.max(m, Math.pow(ridge, (30 + o * 12) * (0.5 + 1.5 * r)) * near * reach * (1 - o * 0.1));
          near *= sm(0.2, 0.6, ridge);
        }
        const core = sm(0.32, 0, r + (n - 0.5) * 0.3);
        m = Math.max(core, m) * sm(1, 0.55, r + (n - 0.5) * 0.3);
      }
    }
    return m;
  }

  /** Moves the field on by `dt` seconds. */
  step(dt: number): void {
    if (dt <= 0) return;
    this.time += dt;
    const cd = Math.exp(-dt / this.params.crackTau);
    for (const c of this.craters) c.w *= cd;
    for (const fi of this.fissures) fi.b.y *= cd;
    const boxes = this.cluster();
    for (const b of boxes) this.live = this.live ? union(this.live, b) : { ...b };
    for (let i = 0; i < BANDS; i++) this.bandDt[i] += dt;
    const fast = this.factors(dt, false);
    const slow = this.factors(this.bandDt[this.band], true);
    this.bandDt[this.band] = 0;
    this.seed = (this.seed + 1) % 4096;
    this.frame = (this.frame + 1) >>> 0;
    if (this.frame === 0) { this.stamp.fill(0); this.frame = 1; }
    const queued = this.queued;
    this.queued = [];
    for (const b of boxes) this.stepRect(b, fast, queued, true);
    const n = this.n, h = Math.floor(n / BANDS);
    const y0 = this.band * h, y1 = this.band === BANDS - 1 ? n : (this.band + 1) * h;
    if (this.band === 0) {
      if (!this.liveSeen && boxes.length === 0) this.live = null;
      this.liveSeen = false;
    }
    if (this.live) {
      const band = { x0: this.live.x0, y0: Math.max(y0, this.live.y0), x1: this.live.x1, y1: Math.min(y1, this.live.y1) };
      if (band.x1 > band.x0 && band.y1 > band.y0) this.stepRect(band, slow, [], false);
    }
    this.band = (this.band + 1) % BANDS;
  }

  private stepRect(rect: Rect, k: number[][], splats: Queued[], fast: boolean): void {
    const n = this.n, hi = n - 1;
    const sx0 = Math.max(0, rect.x0 - 1), sy0 = Math.max(0, rect.y0 - 1), sx1 = Math.min(n, rect.x1 + 1), sy1 = Math.min(n, rect.y1 + 1);
    const sw = sx1 - sx0, need = sw * (sy1 - sy0) * 4;
    if (this.sa.length < need) { this.sa = new Float32Array(need); this.sb = new Float32Array(need); }
    const SA = this.sa, SB = this.sb, A = this.a, B = this.b;
    for (let y = sy0; y < sy1; y++) {
      SA.set(A.subarray((y * n + sx0) * 4, (y * n + sx1) * 4), (y - sy0) * sw * 4);
      SB.set(B.subarray((y * n + sx0) * 4, (y * n + sx1) * 4), (y - sy0) * sw * 4);
    }
    const o = (x: number, y: number) => ((y - sy0) * sw + (x - sx0)) * 4;
    const zero = (x: number, y: number) => {
      const i = o(x, y);
      return SA[i] === 0 && SA[i + 1] === 0 && SA[i + 2] === 0 && SA[i + 3] === 0 && SB[i] === 0 && SB[i + 1] === 0 && SB[i + 2] === 0 && SB[i + 3] === 0;
    };
    const [k0, k1, k2, k3, k4, k5, k6] = k;
    const texel = this.size / n, rnd = [0, 0, 0], frame = this.frame;
    const na = [0, 0, 0, 0], nb = [0, 0, 0, 0], maxA = [2, 1, 1, 4], maxB = [4, 1, 4, 8];
    let any = false;
    for (let y = rect.y0; y < rect.y1; y++) for (let x = rect.x0; x < rect.x1; x++) {
      const ti = y * n + x;
      if (this.stamp[ti] === frame) continue;
      this.stamp[ti] = frame;
      const xl = Math.max(x - 1, 0), xr = Math.min(x + 1, hi), yd = Math.max(y - 1, 0), yu = Math.min(y + 1, hi);
      if (!fast && zero(x, y) && zero(xl, y) && zero(xr, y) && zero(x, yd) && zero(x, yu)) continue;
      const c = o(x, y), l = o(xl, y), r = o(xr, y), d = o(x, yd), u = o(x, yu);
      const fdl = SA[o(xl, yd) + 3], fdr = SA[o(xr, yd) + 3], ful = SA[o(xl, yu) + 3], fur = SA[o(xr, yu) + 3];
      const mi = ti * 4, mask = this.mask;
      const fcx = x + 0.5, fcy = y + 0.5, wx = this.minX + fcx * texel, wz = this.minZ + fcy * texel;
      hash33(fcx, fcy, this.seed, rnd);
      let heat = SA[c], chr = SA[c + 1], wet = SA[c + 2], frost = SA[c + 3];
      let crack = SB[c], acid = SB[c + 1], corr = SB[c + 2], glow = SB[c + 3];
      const fVis = Math.min(frost, 1);
      heat += (SA[l] + SA[r] + SA[d] + SA[u] - 4 * heat) * k0[1];
      heat *= k0[0];
      const evap = Math.min(wet, k1[0] * heat);
      wet -= evap;
      heat -= evap * 0.35;
      if (heat > 0.05) frost = Math.min(frost, 1);
      const melt = Math.min(frost, k1[2] * heat);
      frost -= melt;
      wet += melt;
      heat = Math.max(heat - melt * 0.5, 0);
      chr += k0[2] * sm(0.15, 0.7, heat) * (1 - Math.min(wet, 1));
      chr *= k0[3];
      wet *= k1[1];
      const al = SA[l + 3], ar = SA[r + 3], ad = SA[d + 3], au = SA[u + 3];
      const frozenN = stp(0.2, al) + stp(0.2, ar) + stp(0.2, ad) + stp(0.2, au) + stp(0.2, fdl) + stp(0.2, fdr) + stp(0.2, ful) + stp(0.2, fur);
      const fMax = Math.max(Math.max(Math.max(al, ar), Math.max(ad, au)), Math.max(Math.max(fdl, fdr), Math.max(ful, fur)) - k2[1] * 0.414);
      const onWater = wet > 0.3;
      const fGate = onWater || frost > 0.2 ? 1 : stp(k2[2], mask[mi]) * (frozenN < 1.5 ? 1 : frozenN < 2.5 ? 0.02 : 0.001);
      const fReach = onWater ? k2[3] : 0.55 + 1.05 * this.maskA(wx / 150, wz / 150);
      const fGrow = fMax * k6[0] - k2[1] * fReach;
      frost *= k1[3];
      frost = Math.max(frost, fGrow * stp(rnd[0], k2[0] * fGate) * stp(heat, 0.05));
      wet += Math.max(fVis - Math.min(frost, 1), 0) * 0.8 * stp(heat, 0.05);
      const cMax = Math.max(Math.max(SB[l], SB[r]), Math.max(SB[d], SB[u]));
      crack *= k3[2];
      crack = Math.max(crack, (cMax * k6[1] - k3[1]) * stp(rnd[1], k3[0] * stp(0.45, mask[mi + 1])));
      const vMax = Math.max(Math.max(SB[l + 2], SB[r + 2]), Math.max(SB[d + 2], SB[u + 2]));
      corr *= k4[2];
      const vGate = 0.15 + 0.85 * mask[mi + 3] * mask[mi + 3];
      corr = Math.max(corr, (vMax * k6[2] - k4[1]) * stp(rnd[2], k4[0] * vGate));
      corr = Math.max(corr - k5[2] * glow, 0);
      acid += (SB[l + 1] + SB[r + 1] + SB[d + 1] + SB[u + 1] - 4 * acid) * k5[0];
      acid *= k3[3];
      glow *= k4[3];
      na[0] = heat; na[1] = chr; na[2] = wet; na[3] = frost;
      nb[0] = crack; nb[1] = acid; nb[2] = corr; nb[3] = glow;
      if (fast) for (const s of splats) {
        const m = this.splatShape(s, wx, wz);
        if (m <= 0) continue;
        na[0] += s.a[0] * m; na[1] += s.a[1] * m; na[2] += s.a[2] * m;
        nb[1] += s.b[1] * m; nb[3] += s.b[3] * m;
        na[3] = s.a[3] >= 0 ? Math.max(na[3], s.a[3] * m) : na[3] + s.a[3] * m;
        nb[0] = s.b[0] >= 0 ? Math.max(nb[0], s.b[0] * m) : nb[0] + s.b[0] * m;
        nb[2] = s.b[2] >= 0 ? Math.max(nb[2], s.b[2] * m) : nb[2] + s.b[2] * m;
      }
      let changed = false, nonzero = false;
      for (let ch = 0; ch < 4; ch++) {
        let va = Math.min(maxA[ch], Math.max(0, na[ch])), vb = Math.min(maxB[ch], Math.max(0, nb[ch]));
        if (va < 1 / 1024) va = 0;
        if (vb < 1 / 1024) vb = 0;
        va = f(va);
        vb = f(vb);
        if (va !== SA[c + ch] || vb !== SB[c + ch]) changed = true;
        if (va !== 0 || vb !== 0) nonzero = true;
        A[mi + ch] = va;
        B[mi + ch] = vb;
      }
      if (changed) any = true;
      if (nonzero) this.liveSeen = true;
    }
    if (any) this.dirty = this.dirty ? [Math.min(this.dirty[0], rect.y0), Math.max(this.dirty[1], rect.y1)] : [rect.y0, rect.y1];
  }

  // --- the overlay (ground.wesl in TSL) ---

  private overlay(): Expr {
    const U = this.u, sh = this.shared, field = () => this.fieldNode, stoneTex = this.stone;
    const ss = (e0: Expr, e1: Expr, x: Expr): Expr => {
      const t = clamp(float(x).sub(e0).div(float(e1).sub(e0)), 0, 1);
      return t.mul(t).mul(float(3).sub(t.mul(2)));
    };
    const crackCov = (d: Expr, w: Expr, px: Expr): Expr => float(1).sub(ss(float(w).mul(0.3), float(w).add(px), d)).mul(w).div(float(w).add(float(px).mul(0.75)));
    const hash33n = (q: Expr): Expr => {
      const p3: Expr = (fract(q.mul(vec3(0.1031, 0.103, 0.0973))) as Expr).toVar();
      p3.addAssign(dot(p3, p3.yxz.add(33.33)));
      return fract(p3.xxy.add(p3.yxx).mul(p3.zyx));
    };
    const max4 = (v: Expr): Expr => max(max(v.x, v.y), max(v.z, v.w));
    const fieldAt = (uv: Expr, half: number): Expr => {
      const n = U.n;
      const c = clamp(uv, vec2(float(0.5).div(n)), vec2(float(1).sub(float(0.5).div(n))));
      return texture(field(), vec2(c.x, c.y.mul(0.5).add(half * 0.5))).level(float(0));
    };
    const lightK = float(1 / Math.PI);
    const lit = (albedo: Expr): Expr => albedo.mul(U.sunColor.mul(max(U.sunDir.y, 0)).add(U.ambient)).mul(lightK);

    return Fn(() => {
      const wpos = positionWorld;
      const p = wpos.xz.toVar();
      const gdx = dFdx(p).toVar(), gdy = dFdy(p).toVar();
      const fwp = fwidth(wpos);
      const px = max(max(fwp.x, fwp.y), fwp.z).toVar();
      const stone = (uv: Expr, s: number): Expr => texture(stoneTex, uv).grad(gdx.mul(s), gdy.mul(s));
      const stone0 = (uv: Expr): Expr => texture(stoneTex, uv).level(float(0));
      const rect = U.rect;
      const uv = p.sub(rect.xy).mul(rect.w).toVar();
      const stA = fieldAt(uv, 0).toVar(), stB = fieldAt(uv, 1).toVar();
      const fissOn = U.fissB[0].y.add(U.fissB[1].y).add(U.fissB[2].y).add(U.fissB[3].y).greaterThan(0);
      const fissDist = (i: number) => {
        const a = U.fissA[i];
        const ab = a.zw.sub(a.xy), len = max(length(ab), 1e-3), t = ab.div(len), q = p.sub(a.xy);
        const u = dot(q, t), v = dot(q, vec2(t.y.negate(), t.x));
        return { dist: length(q.sub(t.mul(clamp(u, 0, len)))), u, v, len };
      };
      // how near a crater or fissure vent
      const vent = float(0).toVar();
      for (let i = 0; i < 4; i++) {
        const s = U.craters[i];
        vent.assign(max(vent, ss(2.6, 1.9, length(p.sub(s.xy)).div(max(s.z, 0.1))).mul(min(s.w, 1))));
        vent.assign(max(vent, ss(2.6, 1.8, fissDist(i).dist).mul(min(U.fissB[i].y, 1))));
      }
      If(uv.x.lessThan(0).or(uv.y.lessThan(0)).or(uv.x.greaterThan(1)).or(uv.y.greaterThan(1)), () => { Discard(); });
      If(max4(stA).lessThan(0.004).and(max4(stB).lessThan(0.004)).and(vent.lessThanEqual(0)), () => { Discard(); });

      const K = vec3(1).toVar(), C = vec3(0).toVar(), e = vec3(0).toVar();
      const crevice = float(0).toVar(), gloss = float(0).toVar(), glint = float(0).toVar();
      const mul3 = (k: Expr) => { K.mulAssign(k); C.mulAssign(k); };
      const mul = (k: Expr) => mul3(vec3(k));
      const mixTo = (col: Expr, t: Expr) => { K.mulAssign(float(1).sub(t)); C.assign(C.mul(float(1).sub(t)).add(lit(col).mul(t))); };
      const t = sh.time;

      // cracks, craters, fissures
      const na = stone(p.mul(0.09), 0.09);
      const ck = min(stB.x, 1);
      const cr = ss(float(0.02).add(ck.mul(0.1)).mul(float(0.5).add(na.g)), 0, na.b).mul(step(0.01, ck)).toVar();
      const crHot = cr.toVar();
      If(ck.greaterThan(0.01), () => {
        cr.mulAssign(float(1).sub(vent));
        const nj = stone(p.mul(0.9).add(vec2(0.37, 0.71)), 0.9);
        const jag = nj.r.sub(0.5).mul(0.16).add(nj.g.sub(0.5).mul(0.07));
        const rc = float(0).toVar(), rh = float(0).toVar(), wr = float(0).toVar();
        for (let i = 0; i < 4; i++) {
          const s = U.craters[i];
          const q = p.sub(s.xy), r = length(q), R = max(s.z, 0.1);
          const wi = ss(R.mul(1.9), R.mul(1.35), r).mul(min(s.w, 1));
          If(wi.greaterThan(0), () => {
            const h0 = fract(s.x.mul(0.173).add(s.y.mul(0.311))).mul(13);
            const th = atan(q.y, q.x).div(6.2831853).add(0.5);
            const line = float(0).toVar();
            const hot = ss(R.mul(1.25), R.mul(0.4), r.add(jag.mul(2)));
            for (let o = 0; o < 2; o++) {
              const k = 7 * (1 + o);
              const an = th.mul(k).add(h0).add(o * 0.37).add(jag.mul(k).div(max(r, 0.15).mul(6.2831853)));
              const ci = floor(an.add(0.5));
              const hs = fract(sin(ci.mul(12.9898).add(o * 78.233).add(h0)).mul(43758.5453));
              const len = R.mul(hs.mul(0.75).add(0.95));
              const start = o === 0 ? R.mul(0.12) : hs.mul(0.35).add(0.5).mul(R);
              const keep = o === 0 ? float(1) : step(0.3, hs).mul(0.6);
              const w = clamp(float(1).sub(r.div(len)), 0, 1).mul(0.03).add(0.006).mul(ss(len, len.mul(0.7), r)).mul(ss(start, start.add(0.25), r)).mul(keep);
              line.assign(max(line, crackCov(abs(an.sub(ci)).mul(6.2831853).mul(r).div(k), w, px)));
            }
            for (let j = 0; j < 2; j++) {
              const cell = floor(th.mul(7).add(h0));
              const on = step(0.45, fract(sin(cell.mul(7.77).add(j * 3.3).add(h0)).mul(43758.5453)));
              const wob = sin(th.mul(18.85).add(h0).add(j * 2.1)).mul(0.05).add(sin(th.mul(43.98).add(h0.mul(1.7))).mul(0.025));
              line.assign(max(line, crackCov(abs(r.sub(R.mul(0.5 + 0.4 * j).mul(wob.add(1))).sub(jag.mul(0.5))), on.mul(0.011), px)));
            }
            rc.assign(max(rc, line));
            rh.assign(max(rh, line.mul(hot)));
            wr.assign(max(wr, wi));
          });
        }
        crHot.assign(mix(cr, rh, wr));
        cr.assign(mix(cr, rc, wr));
      });
      If(fissOn, () => {
        const fz = float(0).toVar(), fh = float(0).toVar(), fw = float(0).toVar(), fe = float(0).toVar(), vm = float(9).toVar();
        for (let i = 0; i < 4; i++) {
          const b = U.fissB[i];
          const fd = fissDist(i);
          const wi = ss(2.4, 1.6, fd.dist).mul(min(b.y, 1));
          If(b.y.greaterThan(0).and(wi.greaterThan(0)), () => {
            const nw = stone0(vec2(fd.u.mul(0.11), b.z.mul(0.371).add(0.13)));
            const nw2 = stone0(vec2(fd.u.mul(0.6), b.z.mul(0.533).add(0.71)));
            const v0 = nw.r.sub(0.5).mul(0.45).add(nw2.g.sub(0.5).mul(0.14));
            const ends = clamp(min(fd.u, fd.len.sub(fd.u)).div(0.7), 0, 1);
            const line = crackCov(abs(fd.v.sub(v0)), ends.mul(0.03).add(0.006).mul(nw2.r.mul(1.4).add(0.3)).mul(step(0, ends)), px).toVar();
            const hot = line.mul(ss(0.3, 0.7, nw.g).mul(0.55).add(0.45));
            const k = floor(fd.u.div(1.3));
            const h = hash33n(vec3(k, b.z, 7));
            const side = h.x.lessThan(0.5).select(float(-1), float(1));
            const off = side.mul(h.y.mul(0.45).add(0.45)).mul(clamp(b.x.div(0.75), 0.5, 2));
            const len = h.z.mul(0.7).add(0.5);
            const du = fd.u.sub(k.mul(1.3)).sub(float(1.3).sub(len).mul(fract(h.x.mul(7.3))));
            const su = du.div(len);
            const ve = off.add(du.sub(len.mul(0.5)).mul(0.22).mul(side)).add(v0);
            const we = sin(clamp(su, 0, 1).mul(3.14159)).mul(0.009).mul(step(0, su)).mul(step(su, 1)).mul(step(0.3, fract(h.y.mul(5.1)))).mul(step(0.5, ends.add(0.5)));
            const ech = crackCov(abs(fd.v.sub(ve)), we, px);
            line.assign(max(line, ech));
            fe.assign(max(fe, ech.mul(wi).mul(ss(1, 1.9, b.y)).mul(h.z.mul(0.5).add(0.5))));
            fz.assign(max(fz, line.mul(wi)));
            fh.assign(max(fh, hot.mul(wi)));
            fw.assign(max(fw, wi));
            vm.assign(min(vm, abs(fd.v.sub(v0)).add(float(1).sub(ends).mul(0.5)).add(float(1).sub(wi).mul(2))));
          });
        }
        If(fw.greaterThan(0), () => {
          const nsp = stone(p.mul(2.3).add(vec2(0.53, 0.29)), 2.3);
          const lip = exp(vm.div(-0.45)).mul(fw);
          mul(float(1).sub(lip.mul(0.7)));
          const spatter = ss(0.7, 0.85, nsp.r).mul(ss(0.6, 0.8, nsp.g)).mul(exp(vm.div(-0.14))).mul(fw);
          crHot.assign(max(mix(crHot, fh, fw), spatter.mul(0.4)));
          cr.assign(max(mix(cr, fz, fw), spatter.mul(0.3)));
          e.addAssign(sh.blackbody(float(1250)).mul(fe.mul(2)));
        });
      });
      mul(float(1).sub(cr.mul(0.92)));
      crevice.assign(max(crevice, cr));

      // responses
      const ns = stone(p.mul(0.11).add(0.31), 0.11);
      const ch = clamp(stA.y.mul(ns.r.mul(0.5).add(0.75)), 0, 1);
      mul(float(1).sub(ch.mul(0.85)));
      const wt = clamp(stA.z, 0, 1);
      const puddle = ss(0.35, 0.7, wt.mul(ns.g.mul(0.8).add(0.6)));
      mul(float(1).sub(wt.mul(0.4)));
      gloss.assign(max(wt.mul(0.75), puddle));
      crevice.mulAssign(float(1).sub(puddle));
      If(stA.w.greaterThan(0.004), () => {
        const nf = stone(p.mul(2.3).add(vec2(0.17, 0.61)), 2.3);
        const ng = stone(p.mul(0.6).add(vec2(0.43, 0.09)), 0.6);
        const wq = vec2(ng.g, nf.g).sub(0.5).mul(2.4).div(U.n);
        const frv = clamp(fieldAt(uv.add(wq), 0).w, 0, 1);
        const g = frv.sub(0.45).add(ns.r.sub(0.5).mul(0.34)).add(ng.r.sub(0.5).mul(0.36)).add(nf.r.sub(0.5).mul(0.2)).toVar();
        const lace = max(float(1).sub(ss(0, 0.16, nf.b)), float(0.8).sub(ss(0, 0.09, ng.b).mul(0.8)));
        const needle = pow(float(1).sub(abs(nf.g.mul(2).sub(1))), 6).mul(float(1).sub(ss(0.004, 0.012, px)));
        const gf = max(lace, needle).mul(nf.a.mul(0.6).add(0.7)).sub(1).add(ss(-0.34, 0.04, g).mul(1.25)).toVar();
        const aw = fwidth(g).mul(0.7).add(0.004), af = fwidth(gf).mul(0.7).add(0.01);
        const cover = max(ss(aw.negate(), aw, g), ss(af.negate(), af, gf).mul(ss(-0.36, -0.24, g)));
        const sheet = min(cover, max(puddle, wt));
        const rime = cover.mul(float(1).sub(sheet));
        const thick = ss(0, 0.45, g).mul(ss(0.3, 0.75, ns.g.mul(0.4).add(ng.a.mul(0.6)).add(frv.sub(0.6).mul(0.2))).mul(0.7).add(0.3));
        const rimeCol = mix(vec3(0.3, 0.34, 0.4), vec3(0.68, 0.74, 0.82), thick).mul(nf.a.mul(0.4).add(0.8));
        mixTo(rimeCol, rime.mul(mix(float(0.5), float(0.9), thick)));
        mul3(mix(vec3(1), vec3(0.7, 0.9, 1.1), sheet));
        gloss.assign(max(gloss.mul(float(1).sub(rime)), sheet));
        crevice.mulAssign(float(1).sub(cover.mul(0.8)));
        const gq = p.mul(140);
        const gh = hash33n(vec3(floor(gq), 23));
        const fine = float(1).sub(ss(0.3, 0.75, px.mul(140))).mul(rime).mul(step(0.55, gh.z));
        const nfa = normalize(vec3(gh.x.sub(0.5).mul(2.4), 1, gh.y.sub(0.5).mul(2.4)));
        const hs = normalize(U.sunDir.add(normalize(cameraPosition.sub(wpos))));
        const sd = fract(gq).sub(0.5).sub(gh.yx.sub(0.5).mul(0.35));
        const aa = fwidth(gq.x).add(fwidth(gq.y));
        const spot = float(1).sub(ss(float(0.16).sub(aa), float(0.16).add(aa), length(sd)));
        glint.assign(spot.mul(pow(max(dot(nfa, hs), 0), 900)).mul(fine).mul(60));
      });
      const ht = clamp(stA.x, 0, 1);
      If(ht.greaterThan(0.01), () => {
        const nh = stone(p.mul(0.55).add(vec2(0.71, 0.23)), 0.55);
        const crust = ss(0.04, 0.45, ht);
        mul(float(1).sub(crust.mul(0.8)));
        const hl = clamp(ht.mul(nh.r.mul(0.55).add(0.6)).mul(ns.g.mul(0.3).add(0.85)), 0, 1);
        const bw = hl.mul(0.014).add(0.005).mul(nh.r.mul(1.2).add(0.4)), fb = fwidth(ns.b);
        const big = float(1).sub(ss(bw.mul(0.3), bw.add(fb), ns.b)).mul(bw).div(bw.add(fb.mul(0.75))).mul(ss(0.25, 0.55, hl)).mul(ss(0.42, 0.62, nh.g.add(hl.mul(0.12))));
        const fw = hl.mul(0.012).add(0.006), ff = fwidth(nh.b);
        const fine = float(1).sub(ss(fw.mul(0.3), fw.add(ff), nh.b)).mul(fw).div(fw.add(ff.mul(0.75))).mul(ss(0.72, 0.95, hl)).mul(ss(0.45, 0.6, nh.g));
        const tc = max(big, fine.mul(0.7)).mul(float(1).sub(vent));
        const op = max(tc, crHot);
        mul(float(1).sub(tc.mul(0.7)));
        const pore = ss(0.8, 0.86, nh.a).mul(ss(0.55, 0.9, hl));
        const tcore = hl.mul(1250).add(620), tsurf = tcore.sub(200);
        const rc = pow(tcore.div(1500), 4).mul(ss(760, 1050, tcore));
        const rs = pow(tsurf.div(1500), 4).mul(ss(760, 1100, tsurf));
        e.addAssign(sh.blackbody(tcore).mul(rc.mul(3.2).mul(op)).add(sh.blackbody(tsurf).mul(rs.mul(pore.mul(0.35).add(ss(0.75, 1, hl).mul(0.08)).add(tc.mul(tc).mul(0.12))))));
      });
      const ac = clamp(stB.y, 0, 1);
      If(ac.greaterThan(0.01), () => {
        const nf = stone(p.mul(0.9), 0.9);
        const mott = ns.a.mul(0.6).add(ns.r.mul(0.4)).sub(0.5);
        const stain = ss(0.02, 0.45, ac.add(mott.mul(0.35)));
        const wetA = ss(0.35, 0.9, ac.add(mott.mul(0.5)));
        const grain = nf.a.sub(0.5).mul(float(1).sub(ss(0.004, 0.015, px)));
        const bloom = stain.mul(float(1).sub(ss(0.08, 0.35, ac.add(mott.mul(0.4))))).mul(nf.a.sub(0.5).mul(0.8).add(0.6));
        const ph = fract(t.mul(0.7).add(nf.r.mul(3)));
        const foam = ss(ph.mul(0.2).add(0.1), ph.mul(0.16).add(0.04), nf.b).mul(float(1).sub(ss(0.8, 1, ph))).mul(step(nf.g, ac.mul(1.1).sub(0.3)));
        mul3(mix(vec3(1), vec3(0.78, 0.64, 0.42), stain.mul(0.8)));
        mixTo(vec3(0.58, 0.57, 0.5), bloom.mul(0.45));
        mul(grain.mul(0.3).mul(stain).add(1).mul(float(1).sub(wetA.mul(0.45))));
        mul3(mix(vec3(1), vec3(0.85, 1, 0.6), wetA.mul(0.6)));
        mixTo(vec3(0.4, 0.46, 0.3), foam.mul(ac));
        gloss.assign(max(gloss, max(wetA.mul(0.85), foam.mul(ac))));
        e.addAssign(vec3(0.25, 1, 0.08).mul(ac).mul(foam.mul(0.1).add(0.004)));
      });
      const co = clamp(stB.z, 0, 1);
      If(co.greaterThan(0.01), () => {
        const nc = stone(p.mul(0.23).add(vec2(0.29, 0.83)), 0.23);
        const nj = stone(p.mul(1.7).add(vec2(0.61, 0.17)), 1.7);
        const wv = nj.b.add(0.5);
        const cp = p.add(nc.rg.sub(0.5).mul(0.6)).add(nj.rg.sub(0.5).mul(0.035));
        const cn = this.crackNet(cp, px, co.mul(0.016).add(0.006).mul(wv), co.mul(0.005).add(0.003).mul(wv), hash33n, crackCov);
        const crack = max(cn.x, cn.y.mul(ss(0.1, 0.4, co)));
        const liveP = ss(0.9, 2, stB.z), liveS = ss(1.5, 2.6, stB.z);
        const halo = exp(cn.z.div(-0.03)).mul(liveP);
        const pulse = sin(t.mul(2.3).sub(length(p).mul(1.5)).add(nc.b.mul(6))).mul(0.25).add(0.75);
        mixTo(vec3(0.02, 0, 0.03), co.mul(0.5));
        mul(float(1).sub(crack.mul(0.9)));
        e.addAssign(vec3(0.3, 0.04, 0.8).mul(halo.mul(0.45)).add(vec3(0.7, 0.22, 1).mul(cn.x.mul(cn.x).mul(liveP).add(cn.y.mul(cn.y).mul(liveS).mul(0.6)).mul(3))).mul(co.mul(pulse)));
        crevice.assign(max(crevice, crack.mul(co)));
      });
      const gl = clamp(stB.w, 0, 1);
      e.addAssign(vec3(1, 0.8, 0.48).mul(gl).mul(crevice.mul(3).add(0.35)).mul(2.5));

      // gloss: sky and sun mirrored over whatever the floor does
      const v = normalize(cameraPosition.sub(wpos));
      const nv = max(v.y, 1e-4);
      const fEnv = pow(float(1).sub(nv), 5).mul(0.96).add(0.04);
      const rough = mix(float(0.5), float(0.04), gloss);
      const a = max(rough.mul(rough), 0.002);
      const nl = max(U.sunDir.y, 0);
      const h = normalize(U.sunDir.add(v));
      const fSun = pow(float(1).sub(max(dot(v, h), 0)), 5).mul(0.96).add(0.04);
      const a2 = a.mul(a), dd = max(h.y, 0).mul(max(h.y, 0)).mul(a2.sub(1)).add(1);
      const dGgx = a2.div(dd.mul(dd).mul(Math.PI));
      const vis = float(0.5).div(mix(nl.mul(nv).mul(2), nl.add(nv), a).max(1e-4));
      const spec = U.ambient.mul(fEnv).mul(lightK).add(U.sunColor.mul(nl).mul(fSun).mul(dGgx).mul(vis)).mul(gloss).add(U.sunColor.mul(lightK).mul(glint));
      const alpha = clamp(float(1).sub(dot(K, vec3(0.2126, 0.7152, 0.0722))), 0, 1);
      return vec4(C.add(spec).add(sh.emit(e)), alpha);
    })() as Expr;
  }

  private crackNet(p: Expr, px: Expr, wP: Expr, wS: Expr, hash: (q: Expr) => Expr, cov: (d: Expr, w: Expr, px: Expr) => Expr): Expr {
    // F1, F2, F3 to jittered feature points (3x3), and the nearest cell
    const vor3 = (x: Expr, seed: Expr) => {
      const c: Expr = floor(x).toVar(), frc: Expr = x.sub(c).toVar();
      const d: Expr = vec3(8).toVar(), id: Expr = c.toVar();
      for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) {
        const g = vec2(i, j);
        const ev = length(g.add(hash(vec3(c.add(g), seed)).xy.mul(0.8)).add(0.1).sub(frc)).toVar();
        If(ev.lessThan(d.x), () => { d.assign(vec3(ev, d.x, d.y)); id.assign(c.add(g)); })
          .ElseIf(ev.lessThan(d.y), () => { d.assign(vec3(d.x, ev, d.y)); })
          .Else(() => { d.z.assign(min(d.z, ev)); });
      }
      return { d, id };
    };
    const a = vor3(p.mul(1 / 2.6), float(11));
    const hc: Expr = hash(vec3(a.id, float(5)));
    const sS = mix(float(0.35), float(1.1), hc.x);
    const b = vor3(p.div(sS), floor(hc.y.mul(8)).add(12));
    const eP = a.d.y.sub(a.d.x).mul(1.3), eS = b.d.y.sub(b.d.x).mul(0.5).mul(sS);
    const lin = (e0: number, e1: number, x: Expr) => clamp(x.sub(e0).div(e1 - e0), 0, 1).toVar();
    const sstep = (e0: number, e1: number, x: Expr) => { const tt = lin(e0, e1, x); return tt.mul(tt).mul(float(3).sub(tt.mul(2))); };
    const tP = mix(float(0.2), float(1), sstep(0, 0.25, a.d.z.sub(a.d.y).mul(2.6))), tS = mix(float(0.15), float(1), sstep(0, 0.3, b.d.z.sub(b.d.y)));
    return vec3(cov(eP, wP.mul(tP), px), cov(eS, wS.mul(tS), px).mul(step(0.2, hc.z)), eP);
  }
}
