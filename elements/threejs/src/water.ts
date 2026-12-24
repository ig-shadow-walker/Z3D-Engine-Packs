// Particle fluid for three.js games (the engine's vfx::water): water and acid that splash, sheet
// round what they hit and flood the floor, after Ultra Elements' ParticleFluid.js. FLIP on the CPU
// in yaw-rotated box domains (a ring buffer of particles for every domain, a MAC grid per domain:
// P2G, gravity, a density drift, Jacobi pressure, G2P with the FLIP/PIC blend, the floor and the
// target capsules solid), drawn as a surface mesh rebuilt each step (surface nets on the smoothed
// particle density) with Ultra Water's look. Also the shared water look in TSL (`WaterLook`,
// `waterSurface`, `foamPattern`, `foamSurface`) and Ultra Water's baked foam texture.

import * as THREE from "three/webgpu";
import {
  abs, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, dFdx, dFdy, dot, exp, float, fract, fwidth, length, max, min, mix,
  normalize, normalWorld, pow, positionView, positionWorld, reflect, refract, select, sqrt, texture, uniform, uv, vec2, vec3, vec4, viewportSharedTexture,
} from "three/tsl";
import type { Expr, FxShared } from "./fx";
import type { GroundField } from "./ground";
import { pcg } from "./noise";
import { Emitter, type ParticlePool } from "./pool";
import { premultipliedBlend } from "./scene";

export const MAXD = 4;
const PPC = 8;
const G = 9.81;

// --- the foam texture --------------------------------------------------------------------------

function hash22(x: number, y: number): [number, number] {
  let p3x = (x * 0.1031) % 1, p3y = (y * 0.103) % 1, p3z = (x * 0.0973) % 1;
  if (p3x < 0) p3x += 1;
  if (p3y < 0) p3y += 1;
  if (p3z < 0) p3z += 1;
  const d = p3x * (p3y + 33.33) + p3y * (p3z + 33.33) + p3z * (p3x + 33.33);
  p3x += d; p3y += d; p3z += d;
  const fx = ((p3x + p3y) * p3z) % 1, fy = ((p3x + p3z) * p3y) % 1;
  return [fx < 0 ? fx + 1 : fx, fy < 0 ? fy + 1 : fy];
}

function voronoi(px: number, py: number, period: number): [number, number] {
  const ix = Math.floor(px), iy = Math.floor(py), fx = px - ix, fy = py - iy;
  let f1 = 8, f2 = 8;
  for (let y = -1; y <= 1; y++) for (let x = -1; x <= 1; x++) {
    const mx = (((ix + x) % period) + period) % period, my = (((iy + y) % period) + period) % period;
    const o = hash22(mx, my);
    const d = Math.hypot(x + o[0] - fx, y + o[1] - fy);
    if (d < f1) { f2 = f1; f1 = d; } else if (d < f2) f2 = d;
  }
  return [f1, f2];
}

const ss = (e0: number, e1: number, x: number) => { const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0))); return t * t * (3 - 2 * t); };

function billow(u: number, v: number): number {
  const a = voronoi(u * 7 + 0.3, v * 7 + 0.3, 7), b = voronoi(u * 17 + 0.7, v * 17 + 0.7, 17), c = voronoi(u * 41 + 0.1, v * 41 + 0.1, 41);
  const k = (p: [number, number]) => Math.sqrt(Math.min(1, Math.max(0, (p[1] - p[0]) * 2.2)));
  return 0.5 * k(a) + 0.32 * k(b) + 0.18 * k(c);
}

let foamTex: THREE.DataTexture | null = null;

/** Ultra Water's foam texture (R lace, G billow height, BA its gradient), baked once (256²). */
export function foamTexture(): THREE.DataTexture {
  if (foamTex) return foamTex;
  const size = 256, e = 1 / size, data = new Uint8Array(size * size * 4);
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
    const u = (x + 0.5) * e, v = (y + 0.5) * e;
    const a = voronoi(u * 9, v * 9, 9), b = voronoi(u * 23 + 0.5, v * 23 + 0.5, 23), c = voronoi(u * 61, v * 61, 61);
    const lace = 1 - ss(0, 0.22, a[1] - a[0]), fine = 1 - ss(0, 0.16, b[1] - b[0]), bubbles = ss(0.55, 0.15, c[0]);
    const val = lace * 0.55 + fine * 0.3 + bubbles * 0.25 + (1 - a[0]) * 0.25;
    const gx = (billow(u + e, v) - billow(u - e, v)) / (2 * e), gy = (billow(u, v + e) - billow(u, v - e)) / (2 * e);
    const o = (y * size + x) * 4;
    data[o] = Math.round(Math.min(1, Math.max(0, val * 0.85)) * 255);
    data[o + 1] = Math.round(billow(u, v) * 255);
    data[o + 2] = Math.round(Math.min(1, Math.max(0, 0.5 + gx / 64)) * 255);
    data[o + 3] = Math.round(Math.min(1, Math.max(0, 0.5 + gy / 64)) * 255);
  }
  const t = new THREE.DataTexture(data, size, size, THREE.RGBAFormat, THREE.UnsignedByteType);
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.minFilter = t.magFilter = THREE.LinearFilter;
  t.needsUpdate = true;
  foamTex = t;
  return t;
}

// --- the shared water look (TSL) ---------------------------------------------------------------

/** The light water is shaded with, in the original's units (set each frame by ParticleFluid). */
export const waterLight = {
  sunDir: uniform(new THREE.Vector3(0, 1, 0)),
  sunColor: uniform(new THREE.Vector3(9.7, 9.7, 9.7)),
  sky: uniform(new THREE.Vector3(1, 1, 1.1)),
};

/** A water look's uniforms (the engine's look_params). */
export class WaterLook {
  readonly absorption = uniform(new THREE.Vector3(0.4, 0.07, 0.05));
  readonly roughness = uniform(0.035);
  readonly scatter = uniform(new THREE.Vector3(0.03, 0.05, 0.07));
  readonly refraction = uniform(0.6);
  readonly emission = uniform(new THREE.Vector3());
  readonly aeration = uniform(1);
  readonly foamTint = uniform(new THREE.Vector3(0.62, 0.78, 0.82));
  readonly sss = uniform(1);
  readonly foamColor = uniform(new THREE.Vector3(0.95, 0.96, 0.97));
  readonly turbidity = uniform(0);

  copyFrom(d: WaterDomain): void {
    (this.absorption.value as THREE.Vector3).copy(d.absorption);
    this.roughness.value = d.roughness;
    (this.scatter.value as THREE.Vector3).copy(d.scatter);
    this.refraction.value = d.refraction;
    (this.emission.value as THREE.Vector3).copy(d.emission);
    this.aeration.value = d.aeration;
    (this.foamTint.value as THREE.Vector3).set(d.foamTint.r, d.foamTint.g, d.foamTint.b);
    this.sss.value = d.sss;
  }
}

const SUN = () => waterLight.sunDir;

/** The sky along r (a stand-in for the original's sky cube). */
export function env(r: Expr, rough: number | Expr): Expr {
  const up = clamp(r.y.mul(0.5).add(0.5), 0, 1);
  const sky = waterLight.sky.mul(mix(0.3, 1.5, up));
  const sharp = pow(max(float(1).sub(rough), 0), 2);
  const lobe = pow(max(dot(r, SUN()), 0), mix(8, 1200, sharp));
  return sky.add(waterLight.sunColor.mul(lobe).mul(mix(0.02, 1.5, sharp)));
}

export function skyUp(): Expr {
  return env(vec3(0, 1, 0), 1);
}

/** A bump from a height field h (m), by screen derivatives. */
export function bump(pw: Expr, n: Expr, h: Expr): Expr {
  const dpx: Expr = dFdx(pw), dpy: Expr = dFdy(pw);
  const r1 = dpy.cross(n), r2 = n.cross(dpx);
  const det = dot(dpx, r1);
  const hx: Expr = dFdx(h), hy: Expr = dFdy(h);
  const grad = det.sign().mul(hx.mul(r1).add(hy.mul(r2)));
  return normalize(abs(det).mul(n).sub(grad).add(n.mul(1e-6)));
}

const luma = (c: Expr) => dot(c, vec3(0.2126, 0.7152, 0.0722));

/** The screen uv (0..1, y down) of a world point. */
export function worldUV(p: Expr): Expr {
  const c = cameraProjectionMatrix.mul(cameraViewMatrix.mul(vec4(p, 1)));
  const ndc = c.xy.div(c.w);
  return vec2(ndc.x.mul(0.5).add(0.5), float(0.5).sub(ndc.y.mul(0.5)));
}

/** Ultra Water's surface model; refr: the scene behind, gain: the effects' brightness. */
export function waterSurface(_pw: Expr, n: Expr, v: Expr, refr: Expr, dep: Expr, hs: Expr, lip: Expr, rough: Expr, l: WaterLook, gain: Expr): Expr {
  const nov = max(dot(n, v), 1e-4), nol = dot(n, SUN()), nl = max(nol, 0);
  const dndx: Expr = dFdx(n), dndy: Expr = dFdy(n);
  const geoVar = min(dot(dndx, dndx).add(dot(dndy, dndy)).mul(0.25), 0.18);
  const alpha = sqrt(rough.mul(rough).add(geoVar));
  const t = exp(l.absorption.add(l.turbidity).negate().mul(dep));
  const sun = waterLight.sunColor;
  const back = clamp(dot(SUN(), v.negate()), 0, 1);
  const inscatter = l.scatter.mul(skyUp().add(sun.mul(max(SUN().y, 0))));
  const k1 = l.sss.mul(hs).mul(pow(back, 4)).mul(pow(float(0.5).sub(nol.mul(0.5)), 3));
  const k2 = nov.mul(nov).mul(0.06);
  const sunW = mix(sun, vec3(luma(sun)), 0.8);
  const sss = k1.add(k2).mul(l.scatter).mul(sunW).add(nl.mul(0.05).mul(l.scatter).mul(sun))
    .add(sunW.mul(lip).mul(exp(l.absorption.mul(-2))).mul(0.06).mul(pow(back, 3).mul(2.5).add(0.3)));
  const body = refr.mul(t).add(inscatter.add(sss).mul(float(1).sub(t)).mul(gain));
  const f90 = max(float(1).sub(sqrt(alpha).mul(0.7)), 0.02);
  const f = float(0.02).add(f90.sub(0.02).mul(pow(float(1).sub(nov), 5)));
  const refl = env(reflect(v.negate(), n), sqrt(alpha)).mul(gain);
  const aS = max(alpha, 0.015), a2 = aS.mul(aS);
  const hv = normalize(SUN().add(v));
  const noh = max(dot(n, hv), 0);
  const dd = noh.mul(noh).mul(a2.sub(1)).add(1);
  const D = a2.div(dd.mul(dd).mul(Math.PI));
  const vis = float(0.5).div(nl.mul(sqrt(nov.mul(nov).mul(float(1).sub(a2)).add(a2))).add(nov.mul(sqrt(nl.mul(nl).mul(float(1).sub(a2)).add(a2)))).add(1e-5));
  const fs = float(0.02).add(pow(float(1).sub(max(dot(v, hv), 0)), 5).mul(0.98));
  return mix(body, refl, f).add(sun.mul(D.mul(vis).mul(fs).mul(nl).mul(Math.PI)).mul(gain));
}

/** Lace and billow height from the foam texture riding a flow (p metres, vel m/s): vec2. */
export function foamPattern(p: Expr, vel: Expr, time: Expr): Expr {
  const tex = foamTexture();
  const ft = 2.5;
  const f0 = fract(time.div(ft)), f1 = fract(time.div(ft).add(0.5)), wb = abs(f0.mul(2).sub(1));
  const b0 = texture(tex, p.sub(vel.mul(f0.mul(ft))).mul(0.15));
  const b1 = texture(tex, p.sub(vel.mul(f1.mul(ft))).mul(0.15).add(0.43));
  const b2 = texture(tex, p.sub(vel.mul(f0.mul(ft))).mul(0.55).add(0.21));
  const b3 = texture(tex, p.mul(0.023).add(0.5));
  const fh = mix(b0.g, b1.g, wb);
  const pat = mix(b0.r, b1.r, wb).mul(0.3).add(b2.r.add(b2.g).sub(1).mul(0.2).mul(float(1).sub(wb))).add(fh.mul(0.45)).add(b3.r.mul(0.25));
  return vec2(pat, fh);
}

const sst = (e0: number, e1: number, x: Expr) => {
  const t = clamp(x.sub(e0).div(e1 - e0), 0, 1);
  return t.mul(t).mul(float(3).sub(t.mul(2)));
};

/** Whitewater over the colour: vec4(rgb, cover). */
export function foamSurface(col: Expr, pw: Expr, n: Expr, v: Expr, dens: Expr, pat: Expr, fh: Expr, l: WaterLook, gain: Expr): Expr {
  const c0 = clamp(pat.sub(float(1.05).sub(dens)).div(0.25), 0, 1);
  const cover = c0.mul(c0).mul(float(3).sub(c0.mul(2))).mul(sqrt(clamp(dens, 0, 1)));
  const fN = bump(pw, n, fh.mul(min(dens, 1).mul(0.05).add(0.03)));
  const fl = dot(fN, SUN());
  const ao = mix(0.45, 1, sst(0.15, 0.75, fh));
  const solid = sst(0.2, 0.9, dens.mul(fh.mul(0.7).add(0.55)));
  const alb = mix(l.foamTint, l.foamColor, max(solid, sst(0.3, 0.9, pat).mul(0.6)));
  const back = clamp(dot(SUN(), v.negate()), 0, 1);
  const sl = clamp(fl.mul(mix(0.75, 0.6, solid)).add(mix(0.25, 0.3, solid)), 0, 1);
  let lit = waterLight.sunColor.mul(sl.mul(sl).mul(0.92).add(0.08)).mul(ao).mul(ao).add(mix(env(fN, 1), skyUp(), 0.5).mul(1.6).mul(mix(ao, 1, 0.4)));
  lit = lit.add(waterLight.sunColor.mul(pow(back, 3)).mul(float(1).sub(solid).mul(0.4).add(solid.mul(0.35).mul(pow(float(1).sub(max(dot(n, v), 0)), 2)))));
  lit = mix(vec3(luma(lit)), lit, mix(0.4, 1, ao));
  const c = mix(col, alb.mul(lit).mul(0.85).mul(gain), cover.mul(mix(0.8, 1, solid)));
  return vec4(c, cover);
}

// --- the simulation ----------------------------------------------------------------------------

export interface WaterAcquire {
  size?: [number, number, number];
  position?: THREE.Vector3;
  yaw?: number;
  acid?: boolean;
  margin?: number;
  life?: number;
}

type Rec = { kind: 0; n: number; pos: THREE.Vector3; dir: THREE.Vector3; speed: number; radius: number; len: number; spread: number; radial: number; air: number; swirl: number }
  | { kind: 1; n: number; pos: THREE.Vector3; radius: number; vel: THREE.Vector3; spread: number; radial: number; air: number };

const absorb = (x: number) => -Math.log(Math.max(x, 0.03)) * 0.4 + 0.02;

/** One domain (the original's handle). */
export class WaterDomain {
  active = false;
  generation = 0;
  readonly position = new THREE.Vector3();
  yaw = 0;
  readonly size = new THREE.Vector3(4, 4, 4);
  h = 0.1;
  spacing = 0.05;
  n: [number, number, number] = [8, 8, 8];
  readonly tint = new THREE.Color();
  clarity = 1;
  readonly absorption = new THREE.Vector3();
  readonly scatter = new THREE.Vector3();
  readonly emission = new THREE.Vector3();
  readonly foamTint = new THREE.Color();
  roughness = 0.035;
  refraction = 0.6;
  aeration = 1;
  sss = 1;
  flip = 0.96;
  wind = 1;
  drain = 0;
  foam = 1;
  life = 9;
  margin = 1.5;
  readonly paintA = new THREE.Vector4();
  readonly paintB = new THREE.Vector4();
  /** The pool kind its spray is thrown as. */
  sprayKind: number | null = null;
  hold: { pos: THREE.Vector3; radius: number; pull: number; swirl: number } | null = null;
  launchVel: THREE.Vector3 | null = null;
  acc = 0;
  recs: Rec[] = [];
  paintT = 0;
  count = 0;

  constructor(private readonly sys: ParticleFluid) {
    this.reset(false);
  }

  reset(acid: boolean): void {
    this.flip = 0.96; this.wind = 1; this.drain = 0; this.foam = 1; this.life = 9; this.margin = 1.5;
    this.roughness = 0.035; this.refraction = 0.6; this.aeration = 1; this.sss = 1;
    this.emission.set(0, 0, 0); this.paintA.set(0, 0, 0.035, 0); this.paintB.set(0, 0, 0, 0);
    this.hold = null; this.launchVel = null; this.acc = 0; this.recs.length = 0;
    if (acid) {
      this.tint.set("#7dff3a"); this.clarity = 1;
      this.absorption.set(11, 2.5, 27); this.scatter.set(0.05, 0.1, 0.004);
      this.emission.set(0.06, 0.45, 0.02); this.foamTint.setRGB(0.7, 0.95, 0.4);
      this.paintA.set(0, 0, 0.01, 0); this.paintB.set(0, 0.03, 0, 0); this.roughness = 0.07;
    } else {
      this.tint.set("#2fa8ff"); this.clarity = 1; this.foamTint.setRGB(0.62, 0.78, 0.82);
      this.tintWater();
    }
  }

  /** Absorption and scatter from tint and clarity. */
  tintWater(): this {
    const t = this.tint;
    this.absorption.set(absorb(t.r), absorb(t.g), absorb(t.b)).multiplyScalar(1 / Math.max(this.clarity, 0.05));
    this.scatter.set(t.r, t.g, t.b).lerp(_one, 0.5).multiplyScalar(0.03 + 0.04 / Math.max(this.clarity, 0.2));
    return this;
  }

  /** This frame's slice of a continuous jet (call every frame). */
  jet(pos: THREE.Vector3, dir: THREE.Vector3, speed: number, radius: number, dt: number, air = 0, swirl = 0, spread = 0.03, radial = 0): void {
    if (!this.active || dt <= 0) return;
    const s = this.spacing;
    this.acc += (Math.PI * radius * radius * speed * dt) / (s * s * s);
    const n = Math.floor(this.acc);
    if (n <= 0) return;
    this.acc -= n;
    if (this.recs.length < 96) this.recs.push({ kind: 0, n, pos: pos.clone(), dir: dir.clone().normalize(), speed, radius, len: speed * dt, spread, radial, air, swirl });
  }

  /** A ball of water. */
  burst(pos: THREE.Vector3, radius: number, vel: THREE.Vector3, volume: number, spread = 0.3, radial = 0, air = 0): void {
    if (!this.active) return;
    const s = this.spacing, n = Math.round(volume / (s * s * s));
    if (n <= 0 || this.recs.length >= 96) return;
    this.recs.push({ kind: 1, n, pos: pos.clone(), radius, vel: vel.clone(), spread, radial, air });
  }

  setHold(pos: THREE.Vector3 | null, radius = 0.3, pull = 6, swirl = 4): void {
    this.hold = pos ? { pos: pos.clone(), radius, pull, swirl } : null;
  }

  launch(vel: THREE.Vector3): void {
    this.launchVel = vel.clone();
  }

  release(): void {
    this.sys.release(this);
  }
}

const _one = new THREE.Vector3(1, 1, 1);

class Grid {
  n: [number, number, number] = [0, 0, 0];
  h = 0;
  u = new Float32Array(0); v = new Float32Array(0); w = new Float32Array(0);
  uo = new Float32Array(0); vo = new Float32Array(0); wo = new Float32Array(0);
  uw = new Float32Array(0); vw = new Float32Array(0); ww = new Float32Array(0);
  count = new Float32Array(0); solid = new Uint8Array(0); p = new Float32Array(0); p2 = new Float32Array(0); div = new Float32Array(0);
  dens = new Float32Array(0); aer = new Float32Array(0); tmp = new Float32Array(0);

  resize(n: [number, number, number], h: number): void {
    this.n = n; this.h = h;
    const [x, y, z] = n;
    this.u = new Float32Array((x + 1) * y * z); this.uo = new Float32Array(this.u.length); this.uw = new Float32Array(this.u.length);
    this.v = new Float32Array(x * (y + 1) * z); this.vo = new Float32Array(this.v.length); this.vw = new Float32Array(this.v.length);
    this.w = new Float32Array(x * y * (z + 1)); this.wo = new Float32Array(this.w.length); this.ww = new Float32Array(this.w.length);
    const c = x * y * z;
    this.count = new Float32Array(c); this.solid = new Uint8Array(c); this.p = new Float32Array(c); this.p2 = new Float32Array(c); this.div = new Float32Array(c);
  }
}

/** Trilinear weights of grid point (gx, gy, gz) on an array of dims d. */
function trilinear(gx: number, gy: number, gz: number, dx: number, dy: number, dz: number, f: (i: number, w: number) => void): void {
  gx = Math.min(Math.max(gx, 0), dx - 1.001); gy = Math.min(Math.max(gy, 0), dy - 1.001); gz = Math.min(Math.max(gz, 0), dz - 1.001);
  const i = Math.floor(gx), j = Math.floor(gy), k = Math.floor(gz), fx = gx - i, fy = gy - j, fz = gz - k;
  for (let c = 0; c < 8; c++) {
    const ox = c & 1, oy = (c >> 1) & 1, oz = c >> 2;
    const w = (ox ? fx : 1 - fx) * (oy ? fy : 1 - fy) * (oz ? fz : 1 - fz);
    f(Math.min(i + ox, dx - 1) + dx * (Math.min(j + oy, dy - 1) + dy * Math.min(k + oz, dz - 1)), w);
  }
}

function sample(a: Float32Array, gx: number, gy: number, gz: number, dx: number, dy: number, dz: number): number {
  let s = 0;
  trilinear(gx, gy, gz, dx, dy, dz, (i, w) => (s += a[i] * w));
  return s;
}

function closestOnSegment(p: THREE.Vector3, a: THREE.Vector3, b: THREE.Vector3, out: THREE.Vector3): THREE.Vector3 {
  const ab = _ab.subVectors(b, a);
  const t = Math.min(1, Math.max(0, _ap.subVectors(p, a).dot(ab) / Math.max(ab.lengthSq(), 1e-8)));
  return out.copy(a).addScaledVector(ab, t);
}
const _ab = new THREE.Vector3(), _ap = new THREE.Vector3();

/** Every particle fluid domain (`fx.water`). */
export class ParticleFluid {
  readonly domains: WaterDomain[];
  private readonly N = 4096;
  private readonly P = new Float32Array(4096 * 6); // pos xyz, vel xyz
  private readonly A = new Float32Array(4096 * 3); // age, life, aer
  private readonly D = new Uint8Array(4096); // domain + 1
  private readonly Gen = new Uint32Array(4096);
  private readonly C = new Uint8Array(4096); // contact
  private cursor = 0;
  private rng = 0x2fa8ff01;
  private readonly grids: Grid[] = [];
  /** Capsules particles can't enter (targets): set by spells each frame. */
  capsules: Array<[THREE.Vector3, THREE.Vector3, number]> = [];
  cells = 20000;
  iterations = 8;
  /** The particle pool (forces, spray); set by Elements. */
  pool: ParticlePool | null = null;
  ground: GroundField | null = null;
  private readonly meshes: THREE.Mesh[] = [];
  private readonly looks: WaterLook[] = [];
  private sprayEmitter: Emitter | null = null;

  constructor(readonly scene: THREE.Scene, readonly shared: FxShared) {
    this.domains = Array.from({ length: MAXD }, () => new WaterDomain(this));
    for (let i = 0; i < MAXD; i++) {
      this.grids.push(new Grid());
      const look = new WaterLook();
      this.looks.push(look);
      const geo = new THREE.BufferGeometry();
      const m = new THREE.Mesh(geo, fluidMaterial(look, shared));
      m.frustumCulled = false;
      m.visible = false;
      m.renderOrder = 4;
      m.name = `Water ${i}`;
      scene.add(m);
      this.meshes.push(m);
    }
  }

  acquire(a: WaterAcquire = {}): WaterDomain | null {
    const d = this.domains.find((x) => !x.active);
    if (!d) return null;
    d.reset(!!a.acid);
    d.active = true;
    d.generation = (d.generation + 1) >>> 0;
    const s = a.size ?? [4, 4, 4];
    d.size.set(Math.max(s[0], 0.5), Math.max(s[1], 0.5), Math.max(s[2], 0.5));
    d.position.copy(a.position ?? _zero);
    d.yaw = a.yaw ?? 0;
    d.margin = a.margin ?? 1.5;
    d.life = a.life ?? 9;
    d.h = Math.max(Math.cbrt((d.size.x * d.size.y * d.size.z) / this.cells), 0.06);
    d.spacing = d.h * 0.5;
    d.n = [d.size.x, d.size.y, d.size.z].map((v) => Math.min(96, Math.max(4, Math.ceil(v / d.h)))) as [number, number, number];
    d.count = 0;
    return d;
  }

  release(d: WaterDomain): void {
    d.active = false;
    d.hold = null;
    d.recs.length = 0;
    const dom = this.domains.indexOf(d) + 1;
    for (let i = 0; i < this.N; i++) if (this.D[i] === dom) this.D[i] = 0;
  }

  private rand(): number {
    this.rng = pcg(this.rng);
    return this.rng / 4294967296;
  }

  private sphere(out: THREE.Vector3): THREE.Vector3 {
    do out.set(this.rand() * 2 - 1, this.rand() * 2 - 1, this.rand() * 2 - 1);
    while (out.lengthSq() > 1);
    return out;
  }

  private emit(di: number): void {
    const d = this.domains[di];
    const off = new THREE.Vector3(), side = new THREE.Vector3(), up = new THREE.Vector3(), rnd = new THREE.Vector3(), p = new THREE.Vector3(), v = new THREE.Vector3();
    for (const r of d.recs) {
      for (let k = 0; k < Math.min(r.n, this.N / 4); k++) {
        let air = 0;
        if (r.kind === 0) {
          side.copy(Math.abs(r.dir.y) < 0.9 ? _up : _x).cross(r.dir).normalize();
          up.crossVectors(r.dir, side);
          const a = this.rand() * Math.PI * 2, rr = Math.sqrt(this.rand());
          off.copy(side).multiplyScalar(Math.cos(a) * rr).addScaledVector(up, Math.sin(a) * rr);
          p.copy(r.pos).addScaledVector(off, r.radius).addScaledVector(r.dir, -this.rand() * r.len);
          v.copy(r.dir).multiplyScalar(r.speed).add(this.sphere(rnd).multiplyScalar(r.spread)).addScaledVector(off, r.radial);
          v.add(rnd.copy(r.dir).cross(off).multiplyScalar(r.swirl * r.radius));
          air = r.air;
        } else {
          this.sphere(off);
          p.copy(r.pos).addScaledVector(off, r.radius);
          v.copy(r.vel).add(this.sphere(rnd).multiplyScalar(r.spread)).addScaledVector(off, r.radial);
          air = r.air;
        }
        const i = this.cursor;
        this.cursor = (this.cursor + 1) % this.N;
        this.P.set([p.x, p.y, p.z, v.x, v.y, v.z], i * 6);
        this.A[i * 3] = 0;
        this.A[i * 3 + 1] = d.life * (0.8 + 0.4 * this.rand());
        this.A[i * 3 + 2] = air;
        this.D[i] = di + 1;
        this.Gen[i] = d.generation;
        this.C[i] = 0;
      }
    }
    d.recs.length = 0;
  }

  /** Each frame, after the spells. */
  update(dt: number, _camera: THREE.Camera): void {
    this.readLight();
    const any = this.domains.some((d) => d.active);
    if (!any) {
      for (const m of this.meshes) m.visible = false;
      return;
    }
    dt = Math.min(dt, 1 / 30);
    for (let di = 0; di < MAXD; di++) {
      const d = this.domains[di];
      if (!d.active) {
        this.meshes[di].visible = false;
        continue;
      }
      if (dt > 0) {
        this.emit(di);
        this.step(di, dt);
      }
      this.looks[di].copyFrom(d);
      this.surface(di);
    }
  }

  private readLight(): void {
    let sun: THREE.DirectionalLight | null = null;
    const sky = new THREE.Vector3();
    let n = 0;
    this.scene.traverse((o) => {
      if (!o.visible) return;
      if (!sun && (o as THREE.DirectionalLight).isDirectionalLight) sun = o as THREE.DirectionalLight;
      const h = o as THREE.HemisphereLight;
      if (h.isHemisphereLight) { sky.x += h.color.r * h.intensity; sky.y += h.color.g * h.intensity; sky.z += h.color.b * h.intensity; n++; }
      const a = o as THREE.AmbientLight;
      if (a.isAmbientLight) { sky.x += a.color.r * a.intensity; sky.y += a.color.g * a.intensity; sky.z += a.color.b * a.intensity; n++; }
    });
    if (sun) {
      const s = sun as THREE.DirectionalLight;
      (waterLight.sunDir.value as THREE.Vector3).copy(s.position).sub(s.target.position).normalize();
      (waterLight.sunColor.value as THREE.Vector3).set(s.color.r, s.color.g, s.color.b).multiplyScalar(s.intensity);
    }
    if (n) (waterLight.sky.value as THREE.Vector3).copy(sky);
  }

  private step(di: number, dt: number): void {
    const d = this.domains[di];
    const grid = this.grids[di];
    const [nx, ny, nz] = d.n, h = d.h;
    if (grid.n[0] !== nx || grid.n[1] !== ny || grid.n[2] !== nz || grid.h !== h) grid.resize(d.n, h);
    const cy = Math.cos(d.yaw), sy = Math.sin(d.yaw);
    // local x = (cos, 0, sin), local z = (-sin, 0, cos)
    const ox = d.position.x - (cy * d.size.x * 0.5 - sy * d.size.z * 0.5), oz = d.position.z - (sy * d.size.x * 0.5 + cy * d.size.z * 0.5), oy = d.position.y;
    const toLx = (x: number, z: number) => (x - ox) * cy + (z - oz) * sy;
    const toLz = (x: number, z: number) => -(x - ox) * sy + (z - oz) * cy;
    grid.u.fill(0); grid.v.fill(0); grid.w.fill(0); grid.uw.fill(0); grid.vw.fill(0); grid.ww.fill(0); grid.count.fill(0); grid.solid.fill(0);
    const caps = this.capsules.map(([a, b, r]) => [new THREE.Vector3(toLx(a.x, a.z) / h, (a.y - oy) / h, toLz(a.x, a.z) / h), new THREE.Vector3(toLx(b.x, b.z) / h, (b.y - oy) / h, toLz(b.x, b.z) / h), r / h] as const);
    if (caps.length) {
      const c = new THREE.Vector3(), q = new THREE.Vector3();
      for (let k = 0; k < nz; k++) for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
        c.set(i + 0.5, j + 0.5, k + 0.5);
        for (const [a, b, r] of caps) if (closestOnSegment(c, a, b, q).distanceTo(c) < r) { grid.solid[i + nx * (j + ny * k)] = 1; break; }
      }
    }
    const dom = di + 1, P = this.P, A = this.A;
    let count = 0;
    for (let i = 0; i < this.N; i++) {
      if (this.D[i] !== dom || this.Gen[i] !== d.generation) continue;
      count++;
      const x = P[i * 6], y = P[i * 6 + 1], z = P[i * 6 + 2];
      const gx = toLx(x, z) / h, gy = (y - oy) / h, gz = toLz(x, z) / h;
      if (gx < 0 || gy < 0 || gz < 0 || gx >= nx || gy >= ny || gz >= nz) continue;
      const vx = P[i * 6 + 3], vz = P[i * 6 + 5];
      const lu = vx * cy + vz * sy, lw = -vx * sy + vz * cy, lv = P[i * 6 + 4];
      trilinear(gx, gy - 0.5, gz - 0.5, nx + 1, ny, nz, (k, w) => { grid.u[k] += lu * w; grid.uw[k] += w; });
      trilinear(gx - 0.5, gy, gz - 0.5, nx, ny + 1, nz, (k, w) => { grid.v[k] += lv * w; grid.vw[k] += w; });
      trilinear(gx - 0.5, gy - 0.5, gz, nx, ny, nz + 1, (k, w) => { grid.w[k] += lw * w; grid.ww[k] += w; });
      grid.count[Math.floor(gx) + nx * (Math.floor(gy) + ny * Math.floor(gz))] += 1;
    }
    d.count = count;
    if (!count) return;
    const norm = (a: Float32Array, w: Float32Array) => { for (let i = 0; i < a.length; i++) if (w[i] > 1e-6) a[i] /= w[i]; };
    norm(grid.u, grid.uw); norm(grid.v, grid.vw); norm(grid.w, grid.ww);
    grid.uo.set(grid.u); grid.vo.set(grid.v); grid.wo.set(grid.w);
    for (let i = 0; i < grid.v.length; i++) if (grid.vw[i] > 1e-6) grid.v[i] -= G * dt;
    for (let k = 0; k < nz; k++) for (let i = 0; i < nx; i++) { const o = i + nx * (ny + 1) * k; grid.v[o] = Math.max(grid.v[o], 0); }
    const fluid = (c: number) => !grid.solid[c] && grid.count[c] > 0.3;
    const ui = (i: number, j: number, k: number) => i + (nx + 1) * (j + ny * k);
    const vi = (i: number, j: number, k: number) => i + nx * (j + (ny + 1) * k);
    const wi = (i: number, j: number, k: number) => i + nx * (j + ny * k);
    for (let k = 0; k < nz; k++) for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
      const c = i + nx * (j + ny * k);
      if (!fluid(c)) { grid.div[c] = 0; continue; }
      const div = grid.u[ui(i + 1, j, k)] - grid.u[ui(i, j, k)] + grid.v[vi(i, j + 1, k)] - grid.v[vi(i, j, k)] + grid.w[wi(i, j, k + 1)] - grid.w[wi(i, j, k)];
      grid.div[c] = div - Math.min(Math.max(grid.count[c] / PPC - 1, 0), 2) * 0.6;
    }
    grid.p.fill(0);
    for (let it = 0; it < this.iterations; it++) {
      for (let k = 0; k < nz; k++) for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
        const c = i + nx * (j + ny * k);
        if (!fluid(c)) { grid.p2[c] = 0; continue; }
        let sum = 0, nb = 0;
        const add = (ii: number, jj: number, kk: number) => {
          if (jj < 0) return;
          if (ii < 0 || kk < 0 || ii >= nx || jj >= ny || kk >= nz) { nb++; return; }
          const o = ii + nx * (jj + ny * kk);
          if (grid.solid[o]) return;
          sum += grid.p[o]; nb++;
        };
        add(i - 1, j, k); add(i + 1, j, k); add(i, j - 1, k); add(i, j + 1, k); add(i, j, k - 1); add(i, j, k + 1);
        grid.p2[c] = nb > 0 ? (sum - grid.div[c]) / nb : 0;
      }
      const t = grid.p; grid.p = grid.p2; grid.p2 = t;
    }
    const pc = (i: number, j: number, k: number): number | null => {
      if (i < 0 || j < 0 || k < 0 || i >= nx || j >= ny || k >= nz) return 0;
      const o = i + nx * (j + ny * k);
      return grid.solid[o] ? null : grid.p[o];
    };
    for (let k = 0; k < nz; k++) for (let j = 0; j < ny; j++) for (let i = 0; i <= nx; i++) {
      const a = pc(i - 1, j, k), b = pc(i, j, k), o = ui(i, j, k);
      grid.u[o] = a !== null && b !== null ? grid.u[o] - (b - a) : 0;
    }
    for (let k = 0; k < nz; k++) for (let j = 0; j <= ny; j++) for (let i = 0; i < nx; i++) {
      const o = vi(i, j, k);
      if (j === 0) { grid.v[o] = Math.max(grid.v[o], 0); continue; }
      const a = pc(i, j - 1, k), b = pc(i, j, k);
      grid.v[o] = a !== null && b !== null ? grid.v[o] - (b - a) : 0;
    }
    for (let k = 0; k <= nz; k++) for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
      const a = pc(i, j, k - 1), b = pc(i, j, k), o = wi(i, j, k);
      grid.w[o] = a !== null && b !== null ? grid.w[o] - (b - a) : 0;
    }
    // G2P, advection, collision, death
    const flip = d.flip, r = d.spacing * 0.5, floorY = d.position.y;
    const lo = [-d.margin, -1, -d.margin], hi = [d.size.x + d.margin, d.size.y + d.margin + 2, d.size.z + d.margin];
    let cx = 0, cz = 0, cn = 0;
    const q = new THREE.Vector3(), acc = new THREE.Vector3(), pp = new THREE.Vector3();
    const spray: Array<[number, number, number, number, number, number]> = [];
    for (let i = 0; i < this.N; i++) {
      if (this.D[i] !== dom || this.Gen[i] !== d.generation) continue;
      let x = P[i * 6], y = P[i * 6 + 1], z = P[i * 6 + 2], vx = P[i * 6 + 3], vy = P[i * 6 + 4], vz = P[i * 6 + 5];
      let aer = A[i * 3 + 2];
      const lx = toLx(x, z), lz = toLz(x, z), gx = lx / h, gy = (y - oy) / h, gz = lz / h;
      if (gx >= 0 && gy >= 0 && gz >= 0 && gx < nx && gy < ny && gz < nz) {
        const pu = sample(grid.u, gx, gy - 0.5, gz - 0.5, nx + 1, ny, nz), pvv = sample(grid.v, gx - 0.5, gy, gz - 0.5, nx, ny + 1, nz), pw = sample(grid.w, gx - 0.5, gy - 0.5, gz, nx, ny, nz + 1);
        const ou = sample(grid.uo, gx, gy - 0.5, gz - 0.5, nx + 1, ny, nz), ov = sample(grid.vo, gx - 0.5, gy, gz - 0.5, nx, ny + 1, nz), ow = sample(grid.wo, gx - 0.5, gy - 0.5, gz, nx, ny, nz + 1);
        const lu = vx * cy + vz * sy, lw = -vx * sy + vz * cy;
        const fu = lu + pu - ou, fv = vy + pvv - ov, fw = lw + pw - ow;
        aer = Math.max(aer * Math.exp(-dt * 1.2), Math.min(Math.hypot(fu - pu, fv - pvv, fw - pw) * 0.06, 1.5));
        const nu = fu * flip + pu * (1 - flip), nv = fv * flip + pvv * (1 - flip), nw = fw * flip + pw * (1 - flip);
        vx = nu * cy - nw * sy; vz = nu * sy + nw * cy; vy = nv;
      } else {
        vy -= G * dt;
        const k = Math.exp(-0.1 * dt);
        vx *= k; vy *= k; vz *= k;
      }
      if (d.wind && this.pool?.hasForces) {
        this.pool.forceAt(x, y, z, vx, vy, vz, acc);
        vx += acc.x * d.wind * dt * 0.5; vy += acc.y * d.wind * dt * 0.5; vz += acc.z * d.wind * dt * 0.5;
      }
      if (d.hold) {
        const hp = d.hold.pos, offx = hp.x - x, offy = hp.y - y, offz = hp.z - z, dist = Math.hypot(offx, offy, offz);
        if (dist < d.hold.radius * 4) {
          vy += G * dt;
          const tl = Math.hypot(offz, offx) || 1, tx = offz / tl, tz = -offx / tl;
          const k = (d.hold.pull * Math.min(dist / d.hold.radius, 2)) / Math.max(dist, 1e-3);
          vx += (offx * k + tx * d.hold.swirl - vx * 2) * dt; vy += (offy * k - vy * 2) * dt; vz += (offz * k + tz * d.hold.swirl - vz * 2) * dt;
          if (d.launchVel) { vx = d.launchVel.x - offx * 2; vy = d.launchVel.y - offy * 2; vz = d.launchVel.z - offz * 2; }
        }
      }
      x += vx * dt; y += vy * dt; z += vz * dt;
      let contact = 0;
      if (y < floorY + r) {
        y = floorY + r;
        if (vy < 0) { if (vy < -3) aer = Math.max(aer, 0.6); vy = 0; }
        const k = Math.exp(-dt * 1.5);
        vx *= k; vz *= k;
        contact = 1; cx += x; cz += z; cn++;
      }
      for (const [a, b, cr] of this.capsules) {
        pp.set(x, y, z);
        closestOnSegment(pp, a, b, q);
        const dx = x - q.x, dy = y - q.y, dz = z - q.z, dist = Math.hypot(dx, dy, dz);
        if (dist < cr + r) {
          const nx_ = dist > 1e-4 ? dx / dist : 0, ny_ = dist > 1e-4 ? dy / dist : 1, nz_ = dist > 1e-4 ? dz / dist : 0;
          x = q.x + nx_ * (cr + r); y = q.y + ny_ * (cr + r); z = q.z + nz_ * (cr + r);
          const vn = vx * nx_ + vy * ny_ + vz * nz_;
          if (vn < 0) { vx -= nx_ * vn; vy -= ny_ * vn; vz -= nz_ * vn; if (vn < -3) aer = Math.max(aer, 0.8); }
          const k = Math.exp(-dt * 2);
          vx *= k; vy *= k; vz *= k;
        }
      }
      const age = A[i * 3] + dt;
      const plx = toLx(x, z), plz = toLz(x, z), ply = y - oy;
      const out = plx < lo[0] || ply < lo[1] || plz < lo[2] || plx > hi[0] || ply > hi[1] || plz > hi[2];
      const rnd = this.rand();
      if (age > A[i * 3 + 1] || out || (contact && rnd < d.drain * dt)) { this.D[i] = 0; continue; }
      if (d.foam > 0 && aer > 0.5 && vx * vx + vy * vy + vz * vz > 4 && rnd > 1 - 0.02 * d.foam * aer && spray.length < 64) spray.push([x, y, z, vx, vy, vz]);
      P[i * 6] = x; P[i * 6 + 1] = y; P[i * 6 + 2] = z; P[i * 6 + 3] = vx; P[i * 6 + 4] = vy; P[i * 6 + 5] = vz;
      A[i * 3] = age; A[i * 3 + 2] = aer; this.C[i] = contact;
    }
    d.launchVel = null;
    if (d.sprayKind !== null && this.pool) {
      const e = (this.sprayEmitter ??= new Emitter(d.sprayKind, "sphere", 0.02, 0.3, 0));
      e.kind = d.sprayKind;
      for (const s of spray) {
        e.pos.set(s[0], s[1], s[2]);
        e.vel.set(s[3], s[4], s[5]).multiplyScalar(0.8);
        this.pool.burst(e, 1);
      }
    }
    d.paintT -= dt;
    if (cn > 4 && d.paintT <= 0 && this.ground) {
      d.paintT = 0.25;
      const k = 0.25 / 0.035;
      const spread = Math.min(Math.max(Math.sqrt(cn * d.spacing * d.spacing * 4), 0.4), d.size.x * 0.6);
      this.ground.splat({ x: cx / cn, z: cz / cn, radius: spread, heat: d.paintA.x * k, char: d.paintA.y * k, wet: d.paintA.z * k, frost: d.paintA.w * k, crack: d.paintB.x * k, acid: d.paintB.y * k, corruption: d.paintB.z * k, glow: d.paintB.w * k, pattern: "noise", seed: Math.abs(cx * 13 + cz * 7) % 997 });
    }
  }

  /** The domain's surface (surface nets on the smoothed density). */
  private surface(di: number): void {
    const d = this.domains[di], mesh = this.meshes[di];
    if (d.count < 8) { mesh.visible = false; return; }
    const grid = this.grids[di], h = d.h;
    const m = Math.ceil(Math.min(d.margin, 0.6) / h);
    const n = [d.n[0] + 2 * m, d.n[1] + m, d.n[2] + 2 * m];
    const nd = [n[0] + 1, n[1] + 1, n[2] + 1], total = nd[0] * nd[1] * nd[2];
    if (grid.dens.length !== total) { grid.dens = new Float32Array(total); grid.aer = new Float32Array(total); grid.tmp = new Float32Array(total); }
    grid.dens.fill(0); grid.aer.fill(0);
    const cy = Math.cos(d.yaw), sy = Math.sin(d.yaw);
    const ex = d.size.x * 0.5 + m * h, ez = d.size.z * 0.5 + m * h;
    const ox = d.position.x - (cy * ex - sy * ez), oz = d.position.z - (sy * ex + cy * ez), oy = d.position.y;
    const dom = di + 1, P = this.P;
    for (let i = 0; i < this.N; i++) {
      if (this.D[i] !== dom || this.Gen[i] !== d.generation) continue;
      const x = P[i * 6] - ox, z = P[i * 6 + 2] - oz;
      const gx = (x * cy + z * sy) / h, gy = (P[i * 6 + 1] - oy) / h, gz = (-x * sy + z * cy) / h;
      if (gx < 0 || gy < 0 || gz < 0 || gx >= nd[0] - 1 || gy >= nd[1] - 1 || gz >= nd[2] - 1) continue;
      const a = this.A[i * 3 + 2];
      trilinear(gx, gy, gz, nd[0], nd[1], nd[2], (k, w) => { grid.dens[k] += w; grid.aer[k] += w * a; });
    }
    for (let axis = 0; axis < 3; axis++) {
      const stride = [1, nd[0], nd[0] * nd[1]][axis], len = nd[axis];
      for (let i = 0; i < total; i++) {
        const c = Math.floor(i / stride) % len;
        grid.tmp[i] = 0.25 * (c > 0 ? grid.dens[i - stride] : 0) + 0.5 * grid.dens[i] + 0.25 * (c + 1 < len ? grid.dens[i + stride] : 0);
      }
      const t = grid.dens; grid.dens = grid.tmp; grid.tmp = t;
    }
    const iso = 0.4, D = grid.dens;
    const at = (i: number, j: number, k: number) => D[i + nd[0] * (j + nd[1] * k)];
    const vid = new Int32Array(n[0] * n[1] * n[2]).fill(-1);
    const pos: number[] = [], nrm: number[] = [], uvs: number[] = [];
    const corners = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]];
    const edges = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];
    const v = new Float32Array(8);
    for (let k = 0; k < n[2]; k++) for (let j = 0; j < n[1]; j++) for (let i = 0; i < n[0]; i++) {
      let inside = 0;
      for (let c = 0; c < 8; c++) { v[c] = at(i + corners[c][0], j + corners[c][1], k + corners[c][2]); if (v[c] > iso) inside++; }
      if (inside === 0 || inside === 8) continue;
      let sx = 0, syy = 0, sz = 0, cnt = 0;
      for (const [a, b] of edges) {
        if (v[a] > iso === v[b] > iso) continue;
        const t = (iso - v[a]) / (v[b] - v[a]);
        sx += corners[a][0] + (corners[b][0] - corners[a][0]) * t;
        syy += corners[a][1] + (corners[b][1] - corners[a][1]) * t;
        sz += corners[a][2] + (corners[b][2] - corners[a][2]) * t;
        cnt++;
      }
      const lx = (i + sx / cnt) * h, ly = (j + syy / cnt) * h, lz = (k + sz / cnt) * h;
      const gxx = -(v[1] + v[3] + v[5] + v[7] - v[0] - v[2] - v[4] - v[6]), gyy = -(v[2] + v[3] + v[6] + v[7] - v[0] - v[1] - v[4] - v[5]), gzz = -(v[4] + v[5] + v[6] + v[7] - v[0] - v[1] - v[2] - v[3]);
      const gl = Math.hypot(gxx, gyy, gzz) || 1;
      const ci = i + nd[0] * (j + nd[1] * k);
      let depth = 0;
      for (let jj = j; jj >= 0; jj--) if (at(i, jj, k) > iso) depth += h;
      vid[i + n[0] * (j + n[1] * k)] = pos.length / 3;
      pos.push(ox + lx * cy - lz * sy, oy + ly, oz + lx * sy + lz * cy);
      nrm.push((gxx * cy - gzz * sy) / gl, gyy / gl, (gxx * sy + gzz * cy) / gl);
      uvs.push(grid.aer[ci] / Math.max(D[ci], 0.5), Math.max(depth, h));
    }
    if (!pos.length) { mesh.visible = false; return; }
    const idx: number[] = [];
    const cell = (i: number, j: number, k: number) => vid[i + n[0] * (j + n[1] * k)];
    const quad = (q: number[], first: boolean) => {
      if (q.some((x) => x < 0)) return;
      if (first) idx.push(q[0], q[1], q[2], q[0], q[2], q[3]);
      else idx.push(q[0], q[2], q[1], q[0], q[3], q[2]);
    };
    for (let k = 1; k < n[2]; k++) for (let j = 1; j < n[1]; j++) for (let i = 0; i < n[0]; i++) {
      const c0 = at(i, j, k) > iso;
      if (c0 !== at(i + 1, j, k) > iso) quad([cell(i, j - 1, k - 1), cell(i, j, k - 1), cell(i, j, k), cell(i, j - 1, k)], c0);
    }
    for (let k = 1; k < n[2]; k++) for (let j = 0; j < n[1]; j++) for (let i = 1; i < n[0]; i++) {
      const c0 = at(i, j, k) > iso;
      if (c0 !== at(i, j + 1, k) > iso) quad([cell(i - 1, j, k - 1), cell(i - 1, j, k), cell(i, j, k), cell(i, j, k - 1)], c0);
    }
    for (let k = 0; k < n[2]; k++) for (let j = 1; j < n[1]; j++) for (let i = 1; i < n[0]; i++) {
      const c0 = at(i, j, k) > iso;
      if (c0 !== at(i, j, k + 1) > iso) quad([cell(i - 1, j - 1, k), cell(i, j - 1, k), cell(i, j, k), cell(i - 1, j, k)], c0);
    }
    const geo = mesh.geometry;
    geo.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    geo.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
    geo.setAttribute("uv", new THREE.Float32BufferAttribute(uvs, 2));
    geo.setIndex(idx);
    mesh.visible = idx.length > 0;
  }
}

const _zero = new THREE.Vector3(), _up = new THREE.Vector3(0, 1, 0), _x = new THREE.Vector3(1, 0, 0);

/** The fluid surface's material: refraction through its depth, Ultra Water's look, churn white. */
function fluidMaterial(l: WaterLook, shared: FxShared): THREE.MeshBasicNodeMaterial {
  const pw = positionWorld, t = shared.time;
  const n0 = normalize(normalWorld);
  const v = normalize(cameraPosition.sub(pw));
  const hgt = shared.noise3(pw.mul(0.6).add(vec3(0, t.mul(-0.3), 0))).mul(0.6).add(shared.noise3(pw.mul(2.1).add(vec3(t.mul(0.2), 0, 0))).mul(0.4));
  const n = bump(pw, n0, hgt.mul(0.012));
  const thick = max(uv().y, 0.02);
  const rd = refract(v.negate(), n, 1 / 1.33);
  const refr = viewportSharedTexture(clamp(worldUV(pw.add(rd.mul(clamp(thick, 0.05, 1).mul(l.refraction)))), 0.001, 0.999)).rgb;
  const dep = clamp(thick.mul(1.2).add(0.03), 0.02, 4);
  const gain = shared.gain;
  const col = waterSurface(pw, n, v, refr, dep, min(thick, 1.5), float(0), l.roughness, l, gain).add(l.emission.mul(gain).mul(float(1).sub(exp(dep.mul(-2)))));
  const fp = foamPattern(pw.xz, vec2(0, 0), t);
  const dens = clamp(uv().x.mul(l.aeration).mul(1.4), 0, 1.5);
  const f = foamSurface(col, pw, n, v, dens, fp.x, fp.y, l, gain);
  const m = new THREE.MeshBasicNodeMaterial();
  m.colorNode = vec4(f.rgb, 1);
  m.side = THREE.FrontSide;
  m.fog = false;
  m.lights = false;
  premultipliedBlend(m);
  void positionView;
  void select;
  void length;
  void fwidth;
  return m;
}
