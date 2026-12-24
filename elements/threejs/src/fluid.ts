// Gas-grid fluids for three.js games: fire balls, smoke, lava steam, toxic clouds (the engine's
// vfx::fluid; after Ultra Elements' FluidVolume.js). A domain is a box of cubic voxels holding
// velocity, temperature, fuel and soot, simulated on the CPU with the original's passes (advect,
// MacCormack, curl, react, diverge, Jacobi, project, a half-resolution light volume) and
// raymarched in TSL through a tiled half-float atlas.
//
//   const d = fx.fluid.acquire({ size: [8.5, 10, 8.5] });       // null when every domain is busy
//   if (d) {
//     d.position.set(x, 0.5 * d.size.y - d.h, z);
//     d.emission = 6.5;
//     d.emit({ pos, radius: 1.3, fuel: 2, temp: 1.05, burst: true, radial: 7, coupling: 400 });
//   }
//   // every frame for a continuous source; d.heat drives lights; d.release() when done.
//
// The fields and look settings are the original's (camelCase). The CPU sim costs grow with the
// cube of `res` (24 by default here; the engine's CPU sim, multi-threaded, runs 40).

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { shapeMaterial, type Expr, type FxShared } from "./fx";
import type { ParticlePool } from "./pool";
import { sceneViewZ } from "./scene";
import { sceneLight } from "./volumes";

// TSL's own types fight mixed float/vector maths (see fx.ts `Expr`).
const { cameraPosition, clamp, dot, exp, float, floor, Discard, Fn, If, int, Loop, Break, max, min, mix, normalize, positionWorld, select, smoothstep, texture, uniform, vec2, vec3, vec4 } = TSL as Expr;

/** Sources a domain takes in a frame. */
export const MAX_SRC = 8;

/** A sphere of fuel, heat, soot and motion poured into a domain this frame. */
export interface FluidSource {
  pos: THREE.Vector3;
  radius?: number;
  fuel?: number;
  /** 1 = the flame temperature. */
  temp?: number;
  soot?: number;
  vel?: THREE.Vector3;
  /** Outward speed added to vel. */
  radial?: number;
  /** 0..1: lumpy, flickering (noise scrolling up through it). */
  noise?: number;
  noiseScale?: number;
  seed?: number;
  /** 1/s pull of the velocity towards vel + radial (large: set). */
  coupling?: number;
  /** Values are "at least" this (one-shot fill); otherwise per second. */
  burst?: boolean;
}

interface Src {
  x: number; y: number; z: number; r: number;
  fuel: number; temp: number; soot: number; noise: number;
  vx: number; vy: number; vz: number; radial: number;
  burst: boolean; noiseScale: number; seed: number; coupling: number;
}

const DEFAULTS = {
  ignition: 0.3, burnRate: 3, heatPerFuel: 0.8, sootYield: 0.5, expansion: 1,
  cooling: 0.5, radiative: 0.25, sootDecay: 0.12, fuelDecay: 0.3,
  buoyancy: 5, sootWeight: 0.4, vorticity: 6, forceCoupling: 1, damping: 0.15,
  emission: 4, temperature: 1900, sootDensity: 3, flameDensity: 0.35, fuelDensity: 0, absorb: 0,
  g: 0.45, sun: 1, sky: 1, fireLight: 0.5, upres: 1.4, upresScale: 4, edgeFade: 5, visible: true,
  turbulence: 0, turbulenceFreq: 0.5, sootCool: 0, sootErode: 0, detailFreq: 0, detailErode: 0, detailHeat: 0, nearFade: 0.4,
  emptyBelow: 0, stepScale: 1, chroma: 0,
};

const smooth = (e0: number, e1: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};

/** The tiles a grid of n voxels takes in a W x H atlas, or null if it doesn't fit. */
function tileLayout(nx: number, ny: number, nz: number, W: number, H: number): [number, number] | null {
  const tx = Math.floor(W / nx), ty = Math.floor(H / ny);
  if (tx < 1 || ty < 1) return null;
  const tilesX = Math.min(tx, nz), tilesY = Math.ceil(nz / tilesX);
  return tilesY <= ty ? [tilesX, tilesY] : null;
}
const atlasSize = (n: number): [number, number] => {
  const t = Math.ceil(Math.sqrt(n));
  return [t * n, Math.ceil(n / t) * n];
};

function atlasTexture(w: number, h: number): THREE.DataTexture {
  const t = new THREE.DataTexture(new Uint16Array(w * h * 4), w, h, THREE.RGBAFormat, THREE.HalfFloatType);
  t.minFilter = t.magFilter = THREE.LinearFilter;
  t.wrapS = t.wrapT = THREE.ClampToEdgeWrapping;
  t.generateMipmaps = false;
  t.needsUpdate = true;
  return t;
}

/** A grid's shape and its trilinear lookups (clamped inside, voxel centres at i + 0.5). */
class Grid {
  nx = 8; ny = 8; nz = 8;
  set(nx: number, ny: number, nz: number): void {
    this.nx = nx; this.ny = ny; this.nz = nz;
  }
  /** Writes the value at p into out[o..o+4]. */
  sample(g: Float32Array, px: number, py: number, pz: number, out: Float32Array, o = 0): void {
    const nx = this.nx, ny = this.ny, nz = this.nz;
    const qx = Math.min(Math.max(px, 0.5), nx - 0.5) - 0.5, qy = Math.min(Math.max(py, 0.5), ny - 0.5) - 0.5, qz = Math.min(Math.max(pz, 0.5), nz - 0.5) - 0.5;
    const ix = Math.floor(qx), iy = Math.floor(qy), iz = Math.floor(qz);
    const fx = qx - ix, fy = qy - iy, fz = qz - iz;
    const jx = Math.min(ix + 1, nx - 1), jy = Math.min(iy + 1, ny - 1), jz = Math.min(iz + 1, nz - 1);
    const a = (iz * ny + iy) * nx, b = (iz * ny + jy) * nx, c = (jz * ny + iy) * nx, d = (jz * ny + jy) * nx;
    for (let k = 0; k < 4; k++) {
      const c00 = g[(a + ix) * 4 + k] + (g[(a + jx) * 4 + k] - g[(a + ix) * 4 + k]) * fx;
      const c10 = g[(b + ix) * 4 + k] + (g[(b + jx) * 4 + k] - g[(b + ix) * 4 + k]) * fx;
      const c01 = g[(c + ix) * 4 + k] + (g[(c + jx) * 4 + k] - g[(c + ix) * 4 + k]) * fx;
      const c11 = g[(d + ix) * 4 + k] + (g[(d + jx) * 4 + k] - g[(d + ix) * 4 + k]) * fx;
      const y0 = c00 + (c10 - c00) * fy, y1 = c01 + (c11 - c01) * fy;
      out[o + k] = y0 + (y1 - y0) * fz;
    }
  }
  /** Open boundary: still air outside the box (a one-voxel fade). */
  sampleOpen(g: Float32Array, px: number, py: number, pz: number, out: Float32Array, o = 0): void {
    const ox = Math.max(-px, px - this.nx, 0), oy = Math.max(-py, py - this.ny, 0), oz = Math.max(-pz, pz - this.nz, 0);
    const w = Math.min(1, Math.max(0, 1 - Math.max(ox, oy, oz)));
    if (w <= 0) {
      out[o] = out[o + 1] = out[o + 2] = out[o + 3] = 0;
      return;
    }
    this.sample(g, px, py, pz, out, o);
    if (w < 1) for (let k = 0; k < 4; k++) out[o + k] *= w;
  }
  /** The voxel's index, clamped to the grid. */
  at(x: number, y: number, z: number): number {
    x = x < 0 ? 0 : x >= this.nx ? this.nx - 1 : x;
    y = y < 0 ? 0 : y >= this.ny ? this.ny - 1 : y;
    z = z < 0 ? 0 : z >= this.nz ? this.nz - 1 : z;
    return (z * this.ny + y) * this.nx + x;
  }
  outside(x: number, y: number, z: number): boolean {
    return x < 0 || y < 0 || z < 0 || x >= this.nx || y >= this.ny || z >= this.nz;
  }
}

/** One domain: its settings (the original's fields) and its grids. */
export class FluidDomain {
  ignition = 0; burnRate = 0; heatPerFuel = 0; sootYield = 0; expansion = 0;
  cooling = 0; radiative = 0; sootDecay = 0; fuelDecay = 0;
  buoyancy = 0; sootWeight = 0; vorticity = 0; forceCoupling = 0; damping = 0;
  turbulence = 0; turbulenceFreq = 0; sootCool = 0; sootErode = 0;
  emission = 0; temperature = 0; sootDensity = 0; flameDensity = 0; fuelDensity = 0; absorb = 0;
  g = 0; sun = 0; sky = 0; fireLight = 0; upres = 0; upresScale = 0; edgeFade = 0; visible = true;
  detailFreq = 0; detailErode = 0; detailHeat = 0; nearFade = 0; emptyBelow = 0; stepScale = 1; chroma = 0;
  readonly tint = new THREE.Color(1, 1, 1);
  /** Soot's albedo. */
  readonly sootColor = new THREE.Color(0.13, 0.12, 0.11);
  /** Where the cell pattern is centred (it should ride the gas). */
  readonly detailCenter = new THREE.Vector3();
  /** World centre: move it to follow a source (advection compensates). */
  readonly position = new THREE.Vector3();
  /** A solid sphere in the sim: world centre and radius (w = 0: none). */
  readonly obstacle = new THREE.Vector4();
  /** The box's size in metres (whole voxels). */
  readonly size = new THREE.Vector3(1, 1, 1);
  /** A voxel's size in metres. */
  h = 0.1;
  /** An estimate of the heat (temperature · m³), for driving lights. */
  heat = 0;
  active = false;

  readonly dim = new THREE.Vector3(8, 8, 8);
  readonly tiles = new THREE.Vector2(1, 1);
  readonly cdim = new THREE.Vector3(4, 4, 4);
  readonly ctiles = new THREE.Vector2(1, 1);
  readonly origin = new THREE.Vector3();
  readonly lastOrigin = new THREE.Vector3();
  fresh = true;
  fuelPool = 0;
  dt = 1 / 60;
  readonly sources: Src[] = Array.from({ length: MAX_SRC }, () => ({ x: 0, y: 0, z: 0, r: 0.5, fuel: 0, temp: 0, soot: 0, noise: 0, vx: 0, vy: 0, vz: 0, radial: 0, burst: false, noiseScale: 1, seed: 0, coupling: 0 }));
  nSrc = 0;
  v = new Float32Array(0); s = new Float32Array(0); v2 = new Float32Array(0); s2 = new Float32Array(0);
  tv = new Float32Array(0); ts = new Float32Array(0); curl = new Float32Array(0);
  p = new Float32Array(0); p2 = new Float32Array(0); rhs = new Float32Array(0); light = new Float32Array(0);
  mesh!: THREE.Mesh;
  u!: Record<string, Expr>;
  atlasS!: THREE.DataTexture;
  atlasL!: THREE.DataTexture;

  constructor() {
    this.defaults();
  }

  defaults(): void {
    Object.assign(this, DEFAULTS);
    this.tint.setRGB(1, 1, 1);
    this.sootColor.setRGB(0.13, 0.12, 0.11);
    this.detailCenter.set(0, 0, 0);
    this.obstacle.set(0, 0, 0, 0);
  }

  /** Pours a source in this frame (call every frame for a continuous one; up to 8 a frame). */
  emit(src: FluidSource): void {
    if (!this.active || this.nSrc >= MAX_SRC) return;
    const s = this.sources[this.nSrc++];
    s.x = src.pos.x; s.y = src.pos.y; s.z = src.pos.z; s.r = src.radius ?? 0.5;
    s.fuel = src.fuel ?? 0; s.temp = src.temp ?? 0; s.soot = src.soot ?? 0; s.noise = src.noise ?? 0;
    s.vx = src.vel?.x ?? 0; s.vy = src.vel?.y ?? 0; s.vz = src.vel?.z ?? 0; s.radial = src.radial ?? 0;
    s.burst = !!src.burst; s.noiseScale = src.noiseScale ?? 1; s.seed = src.seed ?? 0; s.coupling = src.coupling ?? 0;
    // The CPU mirror of the heat budget (drives lights): the soft sphere's effective volume.
    const vol = 1.6 * s.r * s.r * s.r * (1 - 0.5 * s.noise), k = s.burst ? 1 : this.dt;
    this.fuelPool += s.fuel * vol * k;
    this.heat += s.temp * vol * k * 0.5;
  }

  /** Empties the fields (next frame). */
  clear(): void {
    this.fresh = true;
  }

  /** Back to the pool. */
  release(): void {
    this.active = false;
    this.nSrc = 0;
    if (this.mesh) this.mesh.visible = false;
  }

  resize(): void {
    const n = this.dim.x * this.dim.y * this.dim.z, c = this.cdim.x * this.cdim.y * this.cdim.z;
    if (this.v.length < n * 4) {
      for (const k of ["v", "s", "v2", "s2", "tv", "ts", "curl"] as const) this[k] = new Float32Array(n * 4);
      for (const k of ["p", "p2", "rhs"] as const) this[k] = new Float32Array(n);
    }
    if (this.light.length < c * 4) this.light = new Float32Array(c * 4);
  }

  zero(): void {
    for (const k of ["v", "s", "v2", "s2", "tv", "ts", "curl", "p", "p2", "rhs", "light"] as const) this[k].fill(0);
    this.fresh = false;
  }
}

/** Every gas-grid domain (`fx.fluid`). */
export class FluidVolumes {
  /** Voxels along a domain's longest axis by default. */
  res = 24;
  /** Jacobi pressure iterations a step. */
  iterations = 10;
  /** Render step, in voxels. */
  stepVoxels = 1.15;
  /** Most steps a ray takes. */
  maxSteps = 80;
  readonly domains: FluidDomain[] = [];
  /** The particle pool whose forces push the gas (set by Elements). */
  pool: ParticlePool | null = null;
  private readonly W: number;
  private readonly H: number;
  private readonly cW: number;
  private readonly cH: number;
  private readonly g = new Grid();
  private readonly cg = new Grid();
  private readonly box = new THREE.BoxGeometry(1, 1, 1);
  private readonly sunDir = uniform(new THREE.Vector3(0.3, 0.9, 0.2));
  private readonly sunColor = uniform(new THREE.Vector3(9.7, 9.7, 9.7));
  private readonly ambient = uniform(new THREE.Vector3(0.56, 0.62, 0.74));
  private readonly forward = uniform(new THREE.Vector3(0, 0, -1));
  private time = 0;

  constructor(
    readonly scene: THREE.Scene,
    readonly shared: FxShared,
    slots = 2,
  ) {
    [this.W, this.H] = atlasSize(this.res);
    [this.cW, this.cH] = atlasSize(Math.ceil(this.res / 2));
    for (let i = 0; i < slots; i++) this.domains.push(this.makeDomain());
  }

  get active(): boolean {
    return this.domains.some((d) => d.active);
  }

  /** A free domain of `size` metres (empty, default settings); null when every one is busy. */
  acquire({ size = [4, 4, 4], res = this.res, position = null }: { size?: [number, number, number]; res?: number; position?: THREE.Vector3 | null } = {}): FluidDomain | null {
    const d = this.domains.find((x) => !x.active);
    if (!d || !this.layout(d, size, res)) return null;
    d.defaults();
    if (position) d.position.copy(position);
    d.active = true;
    d.fresh = true;
    d.nSrc = 0;
    d.heat = 0;
    d.fuelPool = 0;
    return d;
  }

  private layout(d: FluidDomain, size: [number, number, number], res: number): boolean {
    const big = Math.max(size[0], size[1], size[2]);
    for (let r = Math.max(8, Math.round(res)); r >= 8; r -= 2) {
      const h = big / r;
      const nx = Math.max(4, Math.round(size[0] / h)), ny = Math.max(4, Math.round(size[1] / h)), nz = Math.max(4, Math.round(size[2] / h));
      const cx = Math.ceil(nx / 2), cy = Math.ceil(ny / 2), cz = Math.ceil(nz / 2);
      const t = tileLayout(nx, ny, nz, this.W, this.H), ct = tileLayout(cx, cy, cz, this.cW, this.cH);
      if (!t || !ct) continue;
      d.dim.set(nx, ny, nz);
      d.tiles.set(t[0], t[1]);
      d.cdim.set(cx, cy, cz);
      d.ctiles.set(ct[0], ct[1]);
      d.h = h;
      d.size.set(nx * h, ny * h, nz * h);
      d.resize();
      return true;
    }
    return false;
  }

  // --- the CPU noise the sim samples: the baked textures' bytes (FxShared loads them) ---
  private table(data: Uint8Array, px: number, py: number, pz: number, ch: number): number {
    const n = 64;
    const qx = px * n - 0.5, qy = py * n - 0.5, qz = pz * n - 0.5;
    const ix = Math.floor(qx), iy = Math.floor(qy), iz = Math.floor(qz);
    const fx = qx - ix, fy = qy - iy, fz = qz - iz;
    const w = (i: number) => ((i % n) + n) % n;
    let out = 0;
    for (let c = 0; c < 8; c++) {
      const ox = c & 1, oy = (c >> 1) & 1, oz = c >> 2;
      const k = (ox ? fx : 1 - fx) * (oy ? fy : 1 - fy) * (oz ? fz : 1 - fz);
      out += data[((w(iz + oz) * n + w(iy + oy)) * n + w(ix + ox)) * 4 + ch] * k;
    }
    return out / 255;
  }

  private readonly _a = new Float32Array(4);
  private readonly _b = new Float32Array(4);
  private readonly _c = new Float32Array(4);
  private readonly _e = new Float32Array(4);
  private readonly _f = new THREE.Vector3();

  private step(d: FluidDomain, dt: number): void {
    const g = this.g;
    g.set(d.dim.x, d.dim.y, d.dim.z);
    const { nx, ny, nz } = g;
    const h = d.h, k = dt / h;
    d.origin.copy(d.position).addScaledVector(d.size, -0.5);
    const shx = (d.origin.x - d.lastOrigin.x) / h, shy = (d.origin.y - d.lastOrigin.y) / h, shz = (d.origin.z - d.lastOrigin.z) / h;
    d.lastOrigin.copy(d.origin);
    const ox = d.origin.x, oy = d.origin.y, oz = d.origin.z;
    const floorY = -oy / h;
    const ob = d.obstacle;
    const obx = (ob.x - ox) / h - 0.5, oby = (ob.y - oy) / h - 0.5, obz = (ob.z - oz) / h - 0.5, obr = ob.w / h;
    const solid = (x: number, y: number, z: number) => {
      if (y + 0.5 < floorY) return true;
      if (obr <= 0) return false;
      const dx = x - obx, dy = y - oby, dz = z - obz;
      return dx * dx + dy * dy + dz * dz < obr * obr;
    };
    const A = this._a, B = this._b, C = this._c, E = this._e;
    const { v, s, tv, ts, v2, s2, curl } = d;
    // 1. advect (RK2 backtrace) in the moving frame
    for (let z = 0, i = 0; z < nz; z++) for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++, i++) {
      const px = x + 0.5 + shx, py = y + 0.5 + shy, pz = z + 0.5 + shz;
      g.sampleOpen(v, px, py, pz, A);
      g.sampleOpen(v, px - 0.5 * k * A[0], py - 0.5 * k * A[1], pz - 0.5 * k * A[2], B);
      const qx = px - k * B[0], qy = py - k * B[1], qz = pz - k * B[2];
      g.sampleOpen(v, qx, qy, qz, tv, i * 4);
      g.sampleOpen(s, qx, qy, qz, ts, i * 4);
    }
    // 2. MacCormack, clamped to the old field's extremes
    for (let z = 0, i = 0; z < nz; z++) for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++, i++) {
      const o = i * 4;
      const cx = x + 0.5, cy = y + 0.5, cz = z + 0.5;
      g.sample(tv, cx + k * tv[o], cy + k * tv[o + 1], cz + k * tv[o + 2], A);
      g.sample(ts, cx + k * tv[o], cy + k * tv[o + 1], cz + k * tv[o + 2], B);
      g.sampleOpen(v, cx + shx, cy + shy, cz + shz, C);
      g.sampleOpen(s, cx + shx, cy + shy, cz + shz, E);
      const i0x = Math.floor(cx + shx - k * tv[o] - 0.5), i0y = Math.floor(cy + shy - k * tv[o + 1] - 0.5), i0z = Math.floor(cz + shz - k * tv[o + 2] - 0.5);
      for (let c = 0; c < 4; c++) {
        let vlo = 1e4, vhi = -1e4, slo = 1e4, shi = -1e4;
        for (let n = 0; n < 8; n++) {
          const qx = i0x + (n & 1), qy = i0y + ((n >> 1) & 1), qz = i0z + (n >> 2);
          let a = 0, b = 0;
          if (!g.outside(qx, qy, qz)) {
            const j = ((qz * ny + qy) * nx + qx) * 4 + c;
            a = v[j];
            b = s[j];
          }
          vlo = Math.min(vlo, a); vhi = Math.max(vhi, a); slo = Math.min(slo, b); shi = Math.max(shi, b);
        }
        v2[o + c] = Math.min(Math.max(tv[o + c] + 0.5 * (C[c] - A[c]), vlo), vhi);
        s2[o + c] = Math.min(Math.max(ts[o + c] + 0.5 * (E[c] - B[c]), slo), shi);
      }
    }
    // 3. vorticity
    const inv = 0.5 / h;
    for (let z = 0, i = 0; z < nz; z++) for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++, i++) {
      const L = g.at(x - 1, y, z) * 4, R = g.at(x + 1, y, z) * 4, D = g.at(x, y - 1, z) * 4, U = g.at(x, y + 1, z) * 4, Bk = g.at(x, y, z - 1) * 4, F = g.at(x, y, z + 1) * 4;
      const wx = (v2[U + 2] - v2[D + 2] - (v2[F + 1] - v2[Bk + 1])) * inv;
      const wy = (v2[F] - v2[Bk] - (v2[R + 2] - v2[L + 2])) * inv;
      const wz = (v2[R + 1] - v2[L + 1] - (v2[U] - v2[D])) * inv;
      const o = i * 4;
      curl[o] = wx; curl[o + 1] = wy; curl[o + 2] = wz; curl[o + 3] = Math.hypot(wx, wy, wz);
    }
    // 4. sources, combustion, cooling, buoyancy, confinement, turbulence, forces
    const noise = (this.shared.noiseTexture.image as { data: Uint8Array }).data;
    const curlT = (this.shared.curlTexture.image as { data: Uint8Array }).data;
    const pool = this.pool && this.pool.hasForces ? this.pool : null;
    const fo = this._f;
    const time = this.time;
    for (let z = 0, i = 0; z < nz; z++) for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++, i++) {
      const o = i * 4;
      if (solid(x, y, z)) {
        v[o] = v[o + 1] = v[o + 2] = v[o + 3] = 0;
        s[o] = s[o + 1] = s[o + 2] = s[o + 3] = 0;
        continue;
      }
      let vx = v2[o], vy = v2[o + 1], vz = v2[o + 2];
      let th = s2[o], fuel = s2[o + 1], soot = s2[o + 2];
      const pwx = ox + (x + 0.5) * h, pwy = oy + (y + 0.5) * h, pwz = oz + (z + 0.5) * h;
      for (let n = 0; n < d.nSrc; n++) {
        const e = d.sources[n];
        const dx = pwx - e.x, dy = pwy - e.y, dz = pwz - e.z, r = Math.hypot(dx, dy, dz);
        if (r >= e.r) continue;
        let w = 1 - smooth(0.3 * e.r, e.r, r);
        if (e.noise > 0) {
          const nv = this.table(noise, (pwx * e.noiseScale + e.seed) * 0.25, (pwy * e.noiseScale + e.seed * 0.37 - time * 0.8 * e.noiseScale) * 0.25, (pwz * e.noiseScale + e.seed * 0.71) * 0.25, 0);
          w *= 1 + (smooth(0.3, 0.7, nv) - 1) * e.noise;
        }
        if (w <= 0) continue;
        const ir = r > 1e-4 ? e.radial / r : 0;
        const kk = w * (1 - Math.exp(-e.coupling * dt));
        vx += (e.vx + dx * ir - vx) * kk;
        vy += (e.vy + dy * ir - vy) * kk;
        vz += (e.vz + dz * ir - vz) * kk;
        if (e.burst) {
          th = Math.max(th, e.temp * w);
          fuel = Math.max(fuel, e.fuel * w);
          soot = Math.max(soot, e.soot * w);
        } else {
          th += e.temp * w * dt;
          fuel += e.fuel * w * dt;
          soot += e.soot * w * dt;
        }
      }
      th = Math.max(th, 0); fuel = Math.max(fuel, 0); soot = Math.max(soot, 0);
      const burn = fuel * (1 - Math.exp(-d.burnRate * dt)) * smooth(0.5 * d.ignition, d.ignition, th);
      fuel -= burn;
      th += burn * d.heatPerFuel;
      soot += burn * d.sootYield;
      const expand = (burn / Math.max(dt, 1e-4)) * d.expansion;
      th *= Math.exp(-d.cooling * dt);
      th /= Math.pow(1 + 3 * d.radiative * dt * th * th * th * (1 + d.sootCool * soot), 1 / 3);
      soot = Math.max(soot * Math.exp(-d.sootDecay * dt) - d.sootErode * dt, 0);
      fuel *= Math.exp(-d.fuelDecay * dt);
      let ax = 0, ay = d.buoyancy * th - d.sootWeight * soot, az = 0;
      const mag = (xx: number, yy: number, zz: number) => curl[g.at(xx, yy, zz) * 4 + 3];
      const ex = mag(x + 1, y, z) - mag(x - 1, y, z), ey = mag(x, y + 1, z) - mag(x, y - 1, z), ez = mag(x, y, z + 1) - mag(x, y, z - 1);
      const el = Math.hypot(ex, ey, ez);
      if (el > 1e-4) {
        const c = d.vorticity * h / el, wx = curl[o], wy = curl[o + 1], wz = curl[o + 2];
        ax += c * (ey * wz - ez * wy);
        ay += c * (ez * wx - ex * wz);
        az += c * (ex * wy - ey * wx);
      }
      if (d.turbulence > 0) {
        const tf = d.turbulenceFreq, px = pwx * tf, py = pwy * tf - time * 0.6 * tf, pz = pwz * tf, amp = d.turbulence * Math.min(th, 1);
        ax += (this.table(curlT, px, py, pz, 0) * 2 - 1) * amp;
        ay += (this.table(curlT, px, py, pz, 1) * 2 - 1) * amp;
        az += (this.table(curlT, px, py, pz, 2) * 2 - 1) * amp;
      }
      if (pool && d.forceCoupling !== 0) {
        pool.forceAt(pwx, pwy, pwz, vx, vy, vz, fo);
        ax += fo.x * d.forceCoupling; ay += fo.y * d.forceCoupling; az += fo.z * d.forceCoupling;
      }
      const damp = Math.exp(-d.damping * dt);
      v[o] = Math.min(Math.max((vx + ax * dt) * damp, -60), 60);
      v[o + 1] = Math.min(Math.max((vy + ay * dt) * damp, -60), 60);
      v[o + 2] = Math.min(Math.max((vz + az * dt) * damp, -60), 60);
      v[o + 3] = 0;
      s[o] = Math.min(th, 4); s[o + 1] = Math.min(fuel, 4); s[o + 2] = Math.min(soot, 8); s[o + 3] = expand;
    }
    // 5. divergence minus expansion, warm-started pressure
    const { rhs } = d;
    let p = d.p, p2 = d.p2;
    const vel = (xx: number, yy: number, zz: number, c: number) => (solid(xx, yy, zz) ? 0 : v[g.at(xx, yy, zz) * 4 + c]);
    for (let z = 0, i = 0; z < nz; z++) for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++, i++) {
      if (solid(x, y, z)) {
        rhs[i] = 0;
        p[i] = 0;
        continue;
      }
      const div = (vel(x + 1, y, z, 0) - vel(x - 1, y, z, 0) + vel(x, y + 1, z, 1) - vel(x, y - 1, z, 1) + vel(x, y, z + 1, 2) - vel(x, y, z - 1, 2)) * inv;
      rhs[i] = h * h * (div - s[i * 4 + 3]);
      p[i] *= 0.9;
    }
    // 6. Jacobi: open air (0) outside, Neumann at solids
    const pN = (pp: Float32Array, xx: number, yy: number, zz: number, pc: number) => (solid(xx, yy, zz) ? pc : g.outside(xx, yy, zz) ? 0 : pp[(zz * ny + yy) * nx + xx]);
    for (let it = 0; it < this.iterations; it++) {
      for (let z = 0, i = 0; z < nz; z++) for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++, i++) {
        if (solid(x, y, z)) {
          p2[i] = 0;
          continue;
        }
        const pc = p[i];
        p2[i] = (pN(p, x + 1, y, z, pc) + pN(p, x - 1, y, z, pc) + pN(p, x, y + 1, z, pc) + pN(p, x, y - 1, z, pc) + pN(p, x, y, z + 1, pc) + pN(p, x, y, z - 1, pc) - rhs[i]) / 6;
      }
      const t = p;
      p = p2;
      p2 = t;
    }
    d.p = p;
    d.p2 = p2;
    // 7. project; no flow into the floor
    for (let z = 0, i = 0; z < nz; z++) for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++, i++) {
      const o = i * 4;
      if (solid(x, y, z)) {
        v2[o] = v2[o + 1] = v2[o + 2] = v2[o + 3] = 0;
        s2[o] = s2[o + 1] = s2[o + 2] = s2[o + 3] = 0;
        continue;
      }
      const pc = p[i];
      v2[o] = v[o] - (pN(p, x + 1, y, z, pc) - pN(p, x - 1, y, z, pc)) * inv;
      v2[o + 1] = v[o + 1] - (pN(p, x, y + 1, z, pc) - pN(p, x, y - 1, z, pc)) * inv;
      v2[o + 2] = v[o + 2] - (pN(p, x, y, z + 1, pc) - pN(p, x, y, z - 1, pc)) * inv;
      v2[o + 3] = 0;
      if (solid(x, y - 1, z)) v2[o + 1] = Math.max(v2[o + 1], 0);
      s2[o] = s[o]; s2[o + 1] = s[o + 1]; s2[o + 2] = s[o + 2]; s2[o + 3] = 0;
    }
    d.v = v2; d.v2 = v; d.s = s2; d.s2 = s;
    // the CPU heat mirror
    const burned = d.fuelPool * (1 - Math.exp(-d.burnRate * dt));
    d.fuelPool -= burned;
    d.heat = (d.heat + burned * d.heatPerFuel) * Math.exp(-(d.cooling + 0.6 * d.radiative) * dt);
  }

  /** 8. The half-resolution light volume: sun and sky optical depth, occupancy, fire light. */
  private lightPass(d: FluidDomain): void {
    const g = this.g, cg = this.cg;
    g.set(d.dim.x, d.dim.y, d.dim.z);
    cg.set(d.cdim.x, d.cdim.y, d.cdim.z);
    const l0x = d.emission, l0y = d.sootDensity, l0z = d.flameDensity, l0w = d.absorb, l1x = d.temperature, l1y = 300, l1z = d.fuelDensity;
    const kelvin = (th: number) => l1y + (l1x - l1y) * th;
    const flame = (th: number) => smooth(0.12, 0.5, th);
    const glow = (th: number) => {
      const kk = Math.exp(12000 / l1x - 12000 / Math.max(kelvin(th), 400));
      return (kk / (1 + 0.08 * kk)) * smooth(0.08, 0.25, th);
    };
    const S = this._a;
    const sigmaHot = () => l0y * Math.max(S[2], 0) + l0z * flame(S[0]);
    const sigma = () => sigmaHot() * (1 + 6 * l0w * flame(S[0])) + l1z * Math.max(S[1], 0);
    const fire = (l0x * (1 - l0w) * d.fireLight) / 27;
    const empty = Math.max(d.emptyBelow, 1e-3);
    const sd = this.sunDir.value as THREE.Vector3;
    const { nx, ny, nz } = g;
    const { s, curl, light } = d;
    for (let z = 0, i = 0; z < cg.nz; z++) for (let y = 0; y < cg.ny; y++) for (let x = 0; x < cg.nx; x++, i++) {
      const px = (x + 0.5) * 2, py = (y + 0.5) * 2, pz = (z + 0.5) * 2;
      let pw = 0, occ = 0;
      for (let k = 0; k < 27; k++) {
        const ox = (k % 3) - 1, oy = (Math.floor(k / 3) % 3) - 1, oz = Math.floor(k / 9) - 1;
        g.sample(s, px + ox * 2, py + oy * 2, pz + oz * 2, S);
        const th = Math.max(S[0], 0);
        occ = Math.max(occ, sigma() + th + Math.max(S[1], 0));
        pw += (glow(th) * Math.min(sigmaHot(), 4)) / (1 + ox * ox + oy * oy + oz * oz);
      }
      let tau = 0, tauU = 0;
      if (occ <= empty) occ = 0;
      if (occ > 0) {
        const st = 2.5;
        let qx = px + sd.x * 0.5 * st, qy = py + sd.y * 0.5 * st, qz = pz + sd.z * 0.5 * st;
        for (let n = 0; n < 48; n++) {
          if (qx < 0 || qy < 0 || qz < 0 || qx > nx || qy > ny || qz > nz) break;
          g.sample(s, qx, qy, qz, S);
          tau += sigma();
          qx += sd.x * st; qy += sd.y * st; qz += sd.z * st;
        }
        tau *= st * d.h;
        let uy = py + 2;
        for (let n = 0; n < 10; n++) {
          if (uy > ny) break;
          g.sample(s, px, uy, pz, S);
          tauU += sigma() * 4 * d.h;
          uy += 4;
        }
      }
      g.sample(curl, px, py, pz, this._b);
      const o = i * 4;
      light[o] = tau; light[o + 1] = tauU; light[o + 2] = occ > 0 ? 1 + this._b[3] : 0; light[o + 3] = pw * fire;
    }
  }

  private upload(tex: THREE.DataTexture, W: number, n: THREE.Vector3, tiles: THREE.Vector2, grid: Float32Array, alpha: boolean): void {
    const data = (tex.image as { data: Uint16Array }).data;
    const nx = n.x, ny = n.y, nz = n.z, toHalf = THREE.DataUtils.toHalfFloat;
    for (let z = 0; z < nz; z++) {
      const tx = z % tiles.x, ty = Math.floor(z / tiles.x);
      for (let y = 0; y < ny; y++) {
        const row = (ty * ny + y) * W + tx * nx;
        for (let x = 0; x < nx; x++) {
          const i = ((z * ny + y) * nx + x) * 4, o = (row + x) * 4;
          data[o] = toHalf(grid[i]);
          data[o + 1] = toHalf(grid[i + 1]);
          data[o + 2] = toHalf(grid[i + 2]);
          data[o + 3] = alpha ? toHalf(grid[i + 3]) : 0;
        }
      }
    }
    tex.needsUpdate = true;
  }

  private makeDomain(): FluidDomain {
    const d = new FluidDomain();
    d.atlasS = atlasTexture(this.W, this.H);
    d.atlasL = atlasTexture(this.cW, this.cH);
    const u: Record<string, Expr> = {
      origin: uniform(new THREE.Vector4()),
      dim: uniform(new THREE.Vector3(8, 8, 8)),
      tiles: uniform(new THREE.Vector4(1, 1, 1 / this.W, 1 / this.H)),
      cdim: uniform(new THREE.Vector3(4, 4, 4)),
      ctiles: uniform(new THREE.Vector4(1, 1, 1 / this.cW, 1 / this.cH)),
      march: uniform(new THREE.Vector4()),
      march2: uniform(new THREE.Vector4()),
      lit: uniform(new THREE.Vector4()),
      soot: uniform(new THREE.Vector3()),
      detail: uniform(new THREE.Vector4()),
      detailC: uniform(new THREE.Vector3()),
      look0: uniform(new THREE.Vector4()),
      look1: uniform(new THREE.Vector4()),
      tint: uniform(new THREE.Vector3(1, 1, 1)),
    };
    d.u = u;
    const shared = this.shared, sunDir = this.sunDir, sunColor = this.sunColor, ambientU = this.ambient, forward = this.forward;
    const sliceOrigin = (dim: Expr, tiles: Expr, k: Expr) => {
      const row = floor(k.add(0.5).div(tiles.x));
      return vec2(k.sub(row.mul(tiles.x)), row).mul(dim.xy);
    };
    const gridSample = (tex: THREE.DataTexture, dim: Expr, at: Expr, p: Expr) => {
      const q = clamp(p, vec3(0.5), dim.sub(0.5));
      const zz = q.z.sub(0.5), k0 = floor(zz), f = zz.sub(k0), k1 = min(k0.add(1), dim.z.sub(1));
      const a = texture(tex, sliceOrigin(dim, at, k0).add(q.xy).mul(at.zw), float(0));
      const b = texture(tex, sliceOrigin(dim, at, k1).add(q.xy).mul(at.zw), float(0));
      return mix(a, b, f);
    };
    const kelvinOf = (th: Expr) => u.look1.y.add(u.look1.x.sub(u.look1.y).mul(th));
    const flameOf = (th: Expr) => smoothstep(0.12, 0.5, th);
    const glowOf = (th: Expr) => {
      const kk = exp(float(12000).div(u.look1.x).sub(float(12000).div(max(kelvinOf(th), 400))));
      return kk.div(kk.mul(0.08).add(1)).mul(smoothstep(0.08, 0.25, th));
    };
    const sigmaHot = (s: Expr) => u.look0.y.mul(max(s.z, 0)).add(u.look0.z.mul(flameOf(s.x)));
    const sigmaOf = (s: Expr) => sigmaHot(s).mul(u.look0.w.mul(6).mul(flameOf(s.x)).add(1)).add(u.look1.z.mul(max(s.y, 0)));
    const emitOf = (s: Expr) => {
      const th = max(s.x, 0);
      const gg = glowOf(th).mul(sigmaHot(s)).mul(u.look0.x).mul(float(1).sub(u.look0.w));
      return select(gg.greaterThan(1e-4), shared.blackbody(kelvinOf(th)).mul(gg).mul(u.tint), vec3(0));
    };

    const color = Fn(() => {
      // Back faces only, no depth test (as the original): one fragment per pixel whether the
      // camera is inside the box or not; the ray is cut by the scene's depth below.
      const cam = cameraPosition;
      const origin = u.origin.xyz, h = u.origin.w, dim = u.dim;
      const rd = normalize(positionWorld.sub(cam)).toVar();
      const dd = select(rd.abs().lessThan(vec3(1e-6)), vec3(1e-6), rd);
      const ta = origin.sub(cam).div(dd), tb = origin.add(dim.mul(h)).sub(cam).div(dd);
      const lo = min(ta, tb), hi = max(ta, tb);
      const t0 = max(max(max(lo.x, lo.y), lo.z), 0).toVar();
      const t1 = min(min(hi.x, hi.y), hi.z).toVar();
      const cosV = max(dot(rd, forward), 1e-3);
      t1.assign(min(t1, sceneViewZ().div(cosV)));
      If(rd.y.lessThan(0).and(cam.y.greaterThan(0)), () => {
        t1.assign(min(t1, cam.y.negate().div(rd.y)));
      });
      If(t1.lessThanEqual(t0), () => {
        Discard();
      });
      const soot = u.soot;
      const mu = dot(sunDir, rd);
      const hg = (m: Expr, g: Expr) => {
        const g2 = g.mul(g);
        return float(1).sub(g2).div(float(4 * Math.PI).mul(float(1).add(g2).sub(g.mul(m).mul(2)).pow(1.5)));
      };
      const sunPh = mix(hg(mu, u.lit.x), hg(mu, float(-0.25)), 0.25).mul(4 * Math.PI).toVar();
      const fireC = shared.blackbody(kelvinOf(float(0.75))).mul(u.tint).mul(u.lit.w).toVar();
      const ms = clamp(dot(soot, vec3(1)), 0, 1).toVar();
      const kc = vec3(1).add(u.look1.w.mul(vec3(1).sub(soot.div(max(max(soot.x, soot.y), max(soot.z, 1e-3)))))).toVar();
      const sampleAt = (pw: Expr) => {
        const sg = float(0).toVar(), sc = vec3(0).toVar(), em = vec3(0).toVar(), occ = float(0).toVar();
        const p = pw.sub(origin).div(h);
        const l0 = gridSample(d.atlasL, u.cdim, u.ctiles, p.mul(0.5)).toVar();
        If(l0.z.greaterThan(0), () => {
          occ.assign(1);
          const n = shared.curl3(pw.mul(u.march.w).add(vec3(0, shared.time.mul(-0.28), 0))).toVar();
          const s = gridSample(d.atlasS, dim, u.tiles, p.add(n.mul(u.march.z.mul(clamp(max(l0.z.sub(1), 0).mul(0.06).add(0.2), 0.2, 1))))).toVar();
          const e = min(p, dim.sub(p));
          const top = select(u.march2.z.greaterThan(0.5), min(e.y, dim.y.sub(p.y)), dim.y.sub(p.y));
          const ed = min(min(e.x, e.z), top);
          const fade = smoothstep(0.5, u.march2.x, ed.add(n.x.add(n.z).mul(1.6)));
          s.assign(vec4(s.xyz.mul(fade.mul(fade)), s.w));
          If(u.detail.y.greaterThan(0), () => {
            const wv = shared.noise3v(pw.sub(u.detailC).mul(u.detail.y).add(n.mul(0.05))).yzw;
            const crease = float(1).sub(dot(wv, vec3(0.45, 0.35, 0.2)));
            const thin = exp(s.z.negate().div(max(u.detail.x, 1e-3)));
            s.assign(vec4(s.x.mul(float(1).sub(u.detail.z.mul(crease))), s.y, max(s.z.sub(u.detail.x.mul(crease).mul(thin.add(1))), 0), s.w));
          });
          sg.assign(sigmaOf(s));
          em.assign(emitOf(s));
          const ss = u.look0.y.mul(max(s.z, 0));
          If(ss.greaterThanEqual(1e-4), () => {
            const tc = l0.x.mul(kc);
            const sun = sunColor.mul(u.lit.y).mul(exp(tc.negate()).mul(sunPh).add(ms.mul(exp(tc.mul(-0.5)).mul(0.4).add(exp(tc.mul(-0.25)).mul(0.15)))));
            const sky = ambientU.mul(u.lit.z).mul(exp(l0.y.mul(kc).mul(-0.7)).mul(0.96).add(0.04));
            sc.assign(soot.mul(ss).mul(sun.add(sky).add(fireC.mul(l0.w))));
          });
        });
        return { sg, sc, em, occ };
      };
      const tap = (t: Expr) => {
        const o = sampleAt(cam.add(rd.mul(t)));
        const kk = clamp(t.mul(u.march2.w), 0, 1);
        const kf = kk.mul(kk).mul(kk.mul(-2).add(3));
        return { sg: o.sg.mul(kf), sc: o.sc.mul(kf), em: o.em.mul(kf), occ: o.occ };
      };
      const T = float(1).toVar(), zs = float(0).toVar(), ws = float(0).toVar(), scat = vec3(0).toVar(), emitted = vec3(0).toVar();
      type Tap = { sg: Expr; sc: Expr; em: Expr };
      const slab = (ta0: Expr, l: Expr, a: Tap, b: Tap) => {
        const s = a.sg.add(b.sg).mul(0.5), S = a.sc.add(b.sc).mul(0.5), E = a.em.add(b.em).mul(0.5);
        If(s.greaterThan(1e-5), () => {
          const tr = exp(s.negate().mul(l)), w = T.mul(float(1).sub(tr));
          scat.addAssign(S.mul(w.div(s)));
          emitted.addAssign(E.mul(w.div(s)));
          zs.addAssign(w.mul(ta0.add(l.mul(0.5))));
          ws.addAssign(w);
          T.mulAssign(tr);
        }).Else(() => {
          emitted.addAssign(E.mul(T).mul(l));
        });
      };
      const dt = u.march.x;
      const t = t0.toVar();
      const first = tap(t);
      const pSg = first.sg.toVar(), pSc = first.sc.toVar(), pEm = first.em.toVar();
      const empties = select(first.occ.greaterThan(0), float(0), float(1)).toVar();
      Loop({ start: int(0), end: int(256), type: "int", condition: "<" }, () => {
        If(T.lessThan(0.03).or(t.greaterThanEqual(t1)), () => {
          Break();
        });
        const stride = clamp(empties.sub(1), 1, u.detail.w);
        const tn = min(t.add(dt.mul(stride)), t1).toVar();
        const c0 = tap(tn);
        const cSg = c0.sg.toVar(), cSc = c0.sc.toVar(), cEm = c0.em.toVar(), cOcc = c0.occ.toVar();
        If(cOcc.greaterThan(0).and(stride.greaterThan(1)), () => {
          tn.assign(min(t.add(dt), t1));
          const c1 = tap(tn);
          cSg.assign(c1.sg);
          cSc.assign(c1.sc);
          cEm.assign(c1.em);
          cOcc.assign(c1.occ);
          empties.assign(0);
        });
        const l = tn.sub(t).toVar();
        const prev = { sg: pSg, sc: pSc, em: pEm }, cur = { sg: cSg, sc: cSc, em: cEm };
        const w = smoothstep(0.8, 1.6, cSg.add(pSg).mul(0.5).mul(l)).toVar();
        If(w.greaterThan(0), () => {
          // Optically thick: two half slabs through the midpoint too, blended by thickness.
          const T0 = T.toVar(), z0 = zs.toVar(), w0 = ws.toVar(), s0 = scat.toVar(), e0 = emitted.toVar();
          const m = tap(t.add(l.mul(0.5)));
          const mid = { sg: m.sg.toVar(), sc: m.sc.toVar(), em: m.em.toVar() };
          slab(t, l.mul(0.5), prev, mid);
          slab(t.add(l.mul(0.5)), l.mul(0.5), mid, cur);
          const T2 = T.toVar(), z2 = zs.toVar(), w2 = ws.toVar(), s2 = scat.toVar(), e2 = emitted.toVar();
          T.assign(T0); zs.assign(z0); ws.assign(w0); scat.assign(s0); emitted.assign(e0);
          If(w.lessThan(1), () => {
            slab(t, l, prev, cur);
          });
          T.assign(mix(T, T2, w)); zs.assign(mix(zs, z2, w)); ws.assign(mix(ws, w2, w)); scat.assign(mix(scat, s2, w)); emitted.assign(mix(emitted, e2, w));
        }).Else(() => {
          slab(t, l, prev, cur);
        });
        pSg.assign(cSg); pSc.assign(cSc); pEm.assign(cEm);
        t.assign(tn);
        empties.assign(select(cOcc.greaterThan(0), float(0), empties.add(1)));
      });
      If(T.lessThan(0.03), () => {
        const kk = float(1).div(float(1).sub(T));
        scat.mulAssign(kk);
        emitted.mulAssign(kk);
        T.assign(0);
      });
      const alpha = float(1).sub(T);
      If(alpha.lessThan(0.002).and(dot(emitted, emitted).lessThan(1e-6)), () => {
        Discard();
      });
      return vec4(scat.add(shared.emit(emitted)), alpha);
    })();
    const material = shapeMaterial("premultiplied", color, { doubleSided: false, depthTest: false });
    material.side = THREE.BackSide;
    d.mesh = new THREE.Mesh(this.box, material);
    d.mesh.name = "Fluid volume";
    d.mesh.visible = false;
    d.mesh.frustumCulled = false;
    this.scene.add(d.mesh);
    return d;
  }

  private readonly _cam = new THREE.Vector3();

  /** Each frame, after the spells: steps every domain, works out its light, and draws it. */
  update(dt: number, camera: THREE.Camera): void {
    this.time = (this.time + dt) % 3600;
    if (!this.active) {
      for (const d of this.domains) d.mesh.visible = false;
      return;
    }
    // The sun and the sky from the scene's lights, in the original's units (its uAmbient ~0.6).
    sceneLight(this.scene, this.sunDir.value as THREE.Vector3, this.sunColor.value as THREE.Vector3, this.ambient.value as THREE.Vector3);
    camera.updateMatrixWorld();
    camera.getWorldDirection(this.forward.value as THREE.Vector3);
    const camPos = this._cam.setFromMatrixPosition(camera.matrixWorld);
    const cam = camera as THREE.PerspectiveCamera;
    const height = typeof innerHeight === "number" ? innerHeight * Math.min(devicePixelRatio || 1, 2) : 720;
    // The original marches in a half-resolution pass.
    const mPerPx = cam.isPerspectiveCamera ? (2 * Math.tan(THREE.MathUtils.degToRad(cam.fov) / 2)) / (0.5 * height) : 0.002;
    const step = Math.min(dt, 1 / 30);
    for (const d of this.domains) {
      d.dt = step;
      d.mesh.visible = d.active && d.visible;
      if (!d.active) continue;
      if (d.fresh) {
        d.zero();
        d.origin.copy(d.position).addScaledVector(d.size, -0.5);
        d.lastOrigin.copy(d.origin);
      }
      if (dt > 0) this.step(d, step);
      d.nSrc = 0;
      d.origin.copy(d.position).addScaledVector(d.size, -0.5);
      this.lightPass(d);
      if (!d.mesh.visible) continue;
      this.upload(d.atlasS, this.W, d.dim, d.tiles, d.s, false);
      this.upload(d.atlasL, this.cW, d.cdim, d.ctiles, d.light, true);
      const u = d.u, h = d.h;
      const dist = camPos.distanceTo(d.position);
      const steps = Math.max(8, this.maxSteps);
      const dtm = Math.max(this.stepVoxels * d.stepScale * h, dist * mPerPx, d.size.length() / steps);
      u.origin.value.set(d.origin.x, d.origin.y, d.origin.z, h);
      u.dim.value.copy(d.dim);
      u.tiles.value.set(d.tiles.x, d.tiles.y, 1 / this.W, 1 / this.H);
      u.cdim.value.copy(d.cdim);
      u.ctiles.value.set(d.ctiles.x, d.ctiles.y, 1 / this.cW, 1 / this.cH);
      u.march.value.set(dtm, steps, d.upres, Math.min(1 / (4 * d.upresScale * h), 1 / (16 * dtm)));
      u.march2.value.set(d.edgeFade, mPerPx, d.origin.y > -0.5 * h ? 1 : 0, 1 / Math.max(d.nearFade, 0.01));
      u.lit.value.set(d.g, d.sun, d.sky, 1);
      u.soot.value.set(d.sootColor.r, d.sootColor.g, d.sootColor.b);
      u.detail.value.set(d.detailErode, Math.min(d.detailFreq, 1 / (12 * dtm)), d.detailHeat, Math.max(1, Math.floor((3 * h) / dtm)));
      u.detailC.value.copy(d.detailCenter);
      u.look0.value.set(d.emission, d.sootDensity, d.flameDensity, d.absorb);
      u.look1.value.set(d.temperature, 300, d.fuelDensity, d.chroma);
      u.tint.value.set(d.tint.r, d.tint.g, d.tint.b);
      d.mesh.position.copy(d.origin).addScaledVector(d.size, 0.5);
      d.mesh.scale.copy(d.size);
    }
  }
}
