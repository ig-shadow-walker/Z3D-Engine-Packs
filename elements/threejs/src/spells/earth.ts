// Earth for three.js games: Upheaval and Meteor. See the Z3D engine's earth.rs for the full
// description; the two are kept alike. Ported from Ultra Elements' earth.js (MIT, see the pack's
// LICENSE-ultra-elements). Settings, presets, timings and particle kinds are in earth.spell.toml.
//
// Upheaval: a crack races to the target, then a line of rock spikes erupts in sequence, the last
// and biggest ramming the target. Meteor: rock chunks tear out of the floor and fly in to build a
// boulder, lobbed on a heavy arc, seams heating in flight, landing in a crater with a dust cloud.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { blackbodyRGB, type Expr } from "../fx";
import { Emitter, type ParticlePool, type Shape } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { FluidDomain, FluidSource } from "../fluid";

const { attribute, bumpMap, clamp, float, fwidth, max, mix, positionLocal, normalWorld, smoothstep, texture3D, uniform, vec3, abs, pow } = TSL as Expr;

const MAX_SPIKES = 12, MAX_RIM = 10, CHUNKS = 15, BOULDERS = 3;
const CORE_R = 0.62, FRAG = 0.3, GRAVITY = 16;
const UP = new THREE.Vector3(0, 1, 0);
const TAU = Math.PI * 2;

export const smooth = (x: number) => {
  x = Math.min(1, Math.max(0, x));
  return x * x * (3 - 2 * x);
};
export const smoothstepJs = (e0: number, e1: number, x: number) => smooth((x - e0) / (e1 - e0));

export function lcg(seed: number): () => number {
  let s = seed >>> 0 || 1;
  return () => (s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296;
}

/** An emitter of `kind` (looked up when a cast starts: kinds load with their files). */
export function em(pool: ParticlePool, kind: string, shape: Shape, radius: number, spread: number, radial = 0): Emitter {
  return new Emitter(pool.kind(kind) ?? 0, shape, radius, spread, radial);
}
export function cone(pool: ParticlePool, kind: string, radius: number, spread: number, radial: number, angle: number): Emitter {
  const e = em(pool, kind, "cone", radius, spread, radial);
  e.angle = angle;
  return e;
}

export function splat(fx: Fx, x: number, z: number, radius: number, pattern: string, crack: number, heat: number, char: number, seed: number, x2 = x, z2 = z, width = 0): void {
  fx.ground.splat({ x, z, radius, pattern, crack, heat, char, seed, x2, z2, width });
}

/** A floor shock ring at `pos`. */
export function shock(fx: Fx, pos: THREE.Vector3, radius0: number, r1: number, duration: number, distortion: number): void {
  fx.shocks.spawn({ pos: new THREE.Vector3(pos.x, 0.04, pos.z), radius0, radius1: r1, duration, thickness: 0.35 + r1 * 0.08, distortion, ground: true });
}

export function burnNear(fx: Fx, at: THREE.Vector3, reach: number, amount: number): void {
  for (const t of fx.targets) if (Math.hypot(t.pos.x - at.x, t.pos.z - at.z) < reach) fx.mark(t.object, (s) => (s.burn = Math.max(s.burn, amount)));
}

/** A decaying exposure kick (the engine's ScreenFlash.add). */
export class Flash {
  level = 0;
  add(x: number): void {
    this.level = Math.min(2, Math.max(this.level, x));
  }
  apply(fx: Fx, dt: number): void {
    if (this.level > 1e-3) fx.kick.level += this.level;
    this.level *= Math.exp(-dt * 7);
  }
}

// --- the boulder's geometry (the same as earth.rs) ----------------------------------------------

function hash3i(x: number, y: number, z: number, s: number): number {
  let h = (Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(z, 1440662683) + Math.imul(s, 1274126177)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}
function vnoise(x: number, y: number, z: number, s: number): number {
  const xi = Math.floor(x), yi = Math.floor(y), zi = Math.floor(z);
  const u = smooth(x - xi), v = smooth(y - yi), w = smooth(z - zi);
  const c = (i: number, j: number, k: number) => hash3i(xi + i, yi + j, zi + k, s);
  const L = (a: number, b: number, t: number) => a + (b - a) * t;
  return L(L(L(c(0, 0, 0), c(1, 0, 0), u), L(c(0, 1, 0), c(1, 1, 0), u), v), L(L(c(0, 0, 1), c(1, 0, 1), u), L(c(0, 1, 1), c(1, 1, 1), u), v), w);
}
function fbm(x: number, y: number, z: number, s: number, oct: number): number {
  let sum = 0, a = 0.5, n = 0;
  for (let o = 0; o < oct; o++) {
    sum += a * vnoise(x, y, z, s + o * 17);
    n += a;
    a *= 0.5;
    x *= 2.03;
    y *= 2.03;
    z *= 2.03;
  }
  return sum / n;
}
const smin = (a: number, b: number, k: number) => {
  const h = Math.max(k - Math.abs(a - b), 0) / k;
  return Math.min(a, b) - h * h * k * 0.25;
};

/** A volcanic bomb: lumps, fracture planes, crust plates split by grooves, crags and grain.
 * aCrack = seam (0..1), aAO = cavity occlusion. */
function boulderGeometry(detail: number, seed: number, plates: number, grain: number): THREE.BufferGeometry {
  const rand = lcg(seed);
  const g0 = new THREE.IcosahedronGeometry(1, detail);
  g0.deleteAttribute("normal");
  g0.deleteAttribute("uv");
  // merge the polyhedron's duplicated vertices so the normals come out smooth
  const src = g0.attributes.position;
  const map = new Map<string, number>();
  const verts: number[] = [];
  const index: number[] = [];
  for (let i = 0; i < src.count; i++) {
    const x = src.getX(i), y = src.getY(i), z = src.getZ(i);
    const key = `${x.toFixed(5)},${y.toFixed(5)},${z.toFixed(5)}`;
    let j = map.get(key);
    if (j === undefined) {
      j = verts.length / 3;
      verts.push(x, y, z);
      map.set(key, j);
    }
    index.push(j);
  }
  const g = new THREE.BufferGeometry();
  const p = new THREE.BufferAttribute(new Float32Array(verts), 3);
  g.setAttribute("position", p);
  g.setIndex(index);
  const planes: [number, number, number, number][] = [];
  for (let k = 0; k < 7; k++) {
    const v = new THREE.Vector3(rand() - 0.5, rand() - 0.5, rand() - 0.5).normalize();
    planes.push([v.x, v.y, v.z, 0.7 + rand() * 0.16]);
  }
  const pts: number[] = [];
  for (let k = 0; k < plates; k++) {
    const v = new THREE.Vector3(rand() - 0.5, rand() - 0.5, rand() - 0.5).normalize();
    pts.push(v.x, v.y, v.z);
  }
  const sy = 0.74 + rand() * 0.1, sz = 0.84 + rand() * 0.1;
  const n = p.count;
  const crack = new Float32Array(n), ao = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    let x = p.getX(i), y = p.getY(i), z = p.getZ(i);
    const l = Math.hypot(x, y, z);
    x /= l;
    y /= l;
    z /= l;
    let r = (0.92 + 0.5 * (fbm(x * 1.1 + 3.1, y * 1.1, z * 1.1, seed, 3) - 0.5)) * (1 + 0.12 * x);
    for (const [a, b, c, o] of planes) {
      const d = x * a + y * b + z * c;
      if (d > 0.05) r = smin(r, o / d, 0.07);
    }
    const env = r;
    let f1 = 9, f2 = 9;
    for (let k = 0; k < pts.length; k += 3) {
      const dx = x - pts[k], dy = y - pts[k + 1], dz = z - pts[k + 2], d = dx * dx + dy * dy + dz * dz;
      if (d < f1) {
        f2 = f1;
        f1 = d;
      } else if (d < f2) f2 = d;
    }
    const seam = 1 - smooth((Math.sqrt(f2) - Math.sqrt(f1)) / (0.05 + 0.06 * vnoise(x * 4, y * 4, z * 4, seed + 3)));
    r -= 0.05 * seam * seam;
    const ridge = 1 - Math.abs(2 * fbm(x * 3.3, y * 3.3 + 7.7, z * 3.3, seed + 5, 3) - 1);
    r += 0.04 * ridge * ridge - 0.018;
    r += grain * (fbm(x * 11, y * 11, z * 11 + 1.3, seed + 9, 2) - 0.5);
    p.setXYZ(i, x * r, y * r * sy, z * r * sz);
    crack[i] = seam;
    ao[i] = 1 - 0.8 * smooth((env - r - 0.008) / 0.06);
  }
  g.setAttribute("aCrack", new THREE.BufferAttribute(crack, 1));
  g.setAttribute("aAO", new THREE.BufferAttribute(ao, 1));
  g.computeVertexNormals();
  g.computeBoundingSphere();
  return g;
}

interface BoulderLook {
  rock: Expr;
  heat: Expr;
  vel: Expr;
}

/** Molten-crusted rock: a dark basalt crust, a paler ash skin, darker cavities, a bump; the seams
 * and a finer crazing glow at the blackbody colour of the heat, the leading face hottest. */
function boulderMaterial(fx: Fx, u: BoulderLook): THREE.MeshStandardNodeMaterial {
  const sh = fx.shared;
  const m = new THREE.MeshStandardNodeMaterial({ color: 0xffffff, roughness: 0.9, metalness: 0 });
  const noise = (p: Expr) => texture3D(sh.noiseTexture, p, float(0));
  const o = positionLocal;
  const nA = noise(o.mul(0.55));
  const nB = noise(o.mul(2.1).add(0.37));
  const vCrack = attribute("aCrack", "float");
  const vAO = attribute("aAO", "float");
  const fv = fwidth(nB.r), w = 0.016;
  const craze = float(1).sub(smoothstep(w, fv.mul(1.5).add(w), abs(nB.r.sub(0.5)))).mul(w).div(fv.mul(0.75).add(w)).mul(smoothstep(0.4, 0.65, nA.g));
  const seam = smoothstep(0.25, 0.9, vCrack).mul(smoothstep(0.3, 0.62, nA.g.add(nB.b.mul(0.25))));
  const glow = max(seam, craze.mul(0.3));
  const halo = smoothstep(0, 0.75, vCrack);
  let crust = u.rock.mul(nB.g.mul(0.8).add(0.6)).mul(nA.r.mul(0.4).add(0.8));
  crust = mix(crust, vec3(0.15, 0.14, 0.13).mul(nB.b.mul(0.5).add(0.75)), smoothstep(0.5, 0.8, nA.b).mul(0.5));
  crust = crust.mul(mix(0.4, 1, vAO));
  m.colorNode = crust.mul(float(1).sub(glow.mul(0.85)));
  m.roughnessNode = clamp(mix(0.94, 0.45, glow).sub(nB.b.mul(0.12)), 0.3, 1);
  const bump = nB.r.mul(0.5).add(nB.a.mul(0.3)).add(nA.r.mul(0.2)).sub(glow.mul(0.3));
  m.normalNode = bumpMap(bump, 0.035);
  m.aoNode = vAO;
  const lead = normalWorld.dot(u.vel);
  const hh = clamp(u.heat.mul(float(1).add(max(lead, 0).mul(0.55)).sub(max(lead.negate(), 0).mul(0.3))), 0, 1.2);
  const T = mix(800, 1420, hh), Th = T.mul(0.78);
  const R = pow(T.div(1500), 4).mul(smoothstep(800, 1050, T));
  const Rh = pow(Th.div(1500), 4).mul(smoothstep(720, 1050, Th));
  const e = sh.blackbody(T).mul(R.mul(7).mul(glow)).add(sh.blackbody(Th).mul(Rh.mul(0.3).mul(halo)));
  m.emissiveNode = sh.emit(e).mul(u.heat.greaterThan(0.001).select(float(1), float(0)));
  return m;
}

interface BoulderSet {
  core: THREE.Mesh;
  frags: THREE.Mesh[];
  u: BoulderLook;
  chunks: { slot: THREE.Vector3; q: THREE.Quaternion; scale: THREE.Vector3 }[];
  busy: boolean;
}

interface P {
  size: number; height: number; spikes: number; stagger: number; hold: number; debris: number; dust: number; crack: number; shake: number;
  heat: number; glow: number; meteorSize: number; arc: number; meteorHeat: number; rim: number; rock: THREE.Color; dust_: THREE.Color;
}
function read(s: Table): P {
  return {
    size: number(s, "size", 1), height: number(s, "height", 2.4), spikes: number(s, "spikes", 7), stagger: number(s, "stagger", 0.03), hold: number(s, "hold", 3),
    debris: number(s, "debris", 1), dust: number(s, "dust", 1), crack: number(s, "crack", 1), shake: number(s, "shake", 1), heat: number(s, "heat", 0),
    glow: number(s, "glow", 0), meteorSize: number(s, "meteorSize", 1), arc: number(s, "arc", 3.5), meteorHeat: number(s, "meteorHeat", 0.6), rim: number(s, "rim", 6),
    rock: colour(s, "rockColor", "#3b342d"), dust_: colour(s, "dustColor", "#696159"),
  };
}

function emitters(pool: ParticlePool) {
  return {
    pebbleLine: em(pool, "earth.pebble", "line", 0.12, 0.9), seepLine: em(pool, "earth.seep", "line", 0.1, 0.25),
    rockCone: cone(pool, "earth.rock", 0.3, 1.2, 6, 0.8), rockRing: em(pool, "earth.rock", "ring", 0.5, 1.7, 2.6),
    chunkRing: em(pool, "earth.chunk", "ring", 0.5, 0.8, 2.5), dustRing: em(pool, "earth.dust", "ring", 0.6, 0.8, 6.5),
    plume: em(pool, "earth.plume", "sphere", 0.4, 1.0), upRing: em(pool, "earth.updust", "ring", 0.6, 0.8, 6.5),
    upPlume: em(pool, "earth.upplume", "sphere", 0.4, 1.0), upPuff: em(pool, "earth.updust", "sphere", 0.4, 0.8, 1.5),
    rockLine: em(pool, "earth.rock", "line", 0.15, 1.0), chunkLine: em(pool, "earth.chunk", "line", 0.15, 0.7),
    magmaLine: em(pool, "earth.magma", "line", 0.15, 1.0), magmaBurst: em(pool, "earth.magma", "sphere", 0.4, 2, 5),
    puff: em(pool, "earth.dust", "sphere", 0.4, 0.8, 1.5), gather: em(pool, "earth.gather", "ring", 2.6, 0.5, -4),
    gatherDust: em(pool, "earth.seep", "ring", 2.6, 0.4), trailDust: em(pool, "earth.trail", "sphere", 0.4, 0.4),
    trailPebble: em(pool, "earth.pebble", "sphere", 0.4, 0.6), ember: em(pool, "earth.ember", "sphere", 0.45, 1.2),
    tear: em(pool, "earth.pebble", "sphere", 0.25, 1.6), bigChunk: em(pool, "earth.chunk", "sphere", 0.4, 1.5, 4),
    smoke: em(pool, "earth.smoke", "sphere", 0.35, 0.5), haze: em(pool, "earth.haze", "sphere", 0.4, 0.3),
    spatter: em(pool, "earth.spatter", "shell", 0.45, 1.6, 2.5), blast: em(pool, "earth.blast", "sphere", 0.6, 1.2, 3),
  };
}
type Em = ReturnType<typeof emitters>;

interface SpikeSlot {
  h: number | null; seed: number; pos: THREE.Vector3; dir: THREE.Vector3; height: number; radius: number; delay: number; life: number; u: number;
  erupted: boolean; crumbled: boolean; ground: number; heat: number; magma: boolean;
}
const spikeSlot = (): SpikeSlot => ({ h: null, seed: 0, pos: new THREE.Vector3(), dir: new THREE.Vector3(), height: 1, radius: 0.4, delay: 0, life: 3, u: 0, erupted: false, crumbled: false, ground: 0, heat: 0, magma: false });

export class Cast {
  em: Em | null = null;
  spikes: SpikeSlot[] = [];
  n = 0;
  rimN = 0;
  start = new THREE.Vector3(); end = new THREE.Vector3(); fwd = new THREE.Vector3(); perp = new THREE.Vector3();
  cStart = new THREE.Vector3(); cEnd = new THREE.Vector3(); head = new THREE.Vector3();
  splatT = 0; impactAge = 0;
  light: number | null = null;
  attract: number | null = null;
  boulder: BoulderSet | null = null;
  center = new THREE.Vector3(); rot = new THREE.Quaternion(); axis = new THREE.Vector3();
  heat = 0; magmaCount = 0; size = 1;
  fl: FluidDomain | null = null;
  flAge = 0;
  chunks = Array.from({ length: CHUNKS }, () => ({ from: new THREE.Vector3(), t0: 0, launched: false, arrived: false }));
  flash = new Flash();
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _c = new THREE.Vector3(), _s = new THREE.Vector3();
const _q = new THREE.Quaternion(), _q2 = new THREE.Quaternion();

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  // --- the boulders: the finished rock and the fragments that fly in to build it ---
  const rockGeo = boulderGeometry(31, 7, 26, 0.012);
  const fragGeo = boulderGeometry(6, 13, 9, 0.02).scale(FRAG, FRAG, FRAG);
  const slotDirs: THREE.Vector3[] = [];
  for (let j = 0; j < CHUNKS; j++) {
    const y = 1 - ((j + 0.5) / CHUNKS) * 2, r = Math.sqrt(1 - y * y), a = j * 2.39996;
    slotDirs.push(new THREE.Vector3(Math.cos(a) * r, y, Math.sin(a) * r));
  }
  const boulders: BoulderSet[] = [];
  for (let b = 0; b < BOULDERS; b++) {
    const u: BoulderLook = { rock: uniform(new THREE.Color()), heat: uniform(0), vel: uniform(new THREE.Vector3()) };
    const mat = boulderMaterial(fx, u);
    const core = new THREE.Mesh(rockGeo, mat);
    const frags = Array.from({ length: CHUNKS }, () => new THREE.Mesh(fragGeo, mat));
    for (const m of [core, ...frags]) {
      m.visible = false;
      m.frustumCulled = false;
      m.castShadow = true;
      fx.scene.add(m);
    }
    core.name = `Meteor boulder ${b + 1}`;
    const rnd = lcg(b * 977 + 3);
    const chunks = Array.from({ length: CHUNKS }, (_, j) => ({
      slot: slotDirs[j].clone(),
      q: new THREE.Quaternion().setFromEuler(new THREE.Euler(rnd() * 6.3, rnd() * 6.3, rnd() * 6.3)),
      scale: new THREE.Vector3(1, 0.7 + rnd() * 0.4, 0.8 + rnd() * 0.35).multiplyScalar((0.17 + rnd() * 0.09) / FRAG),
    }));
    boulders.push({ core, frags, u, chunks, busy: false });
  }
  const magmaCol = blackbodyRGB(1300, new THREE.Color());

  const setColors = (p: P) => {
    const a = p.dust_, b = a.clone().multiplyScalar(0.82);
    for (const k of ["dust", "plume", "seep", "trail", "updust", "upplume"]) {
      const id = fx.pool.kind(`earth.${k}`);
      if (id !== undefined) fx.pool.setColors(id, a, b);
    }
    for (const k of ["rock", "chunk", "gather"]) {
      const id = fx.pool.kind(`earth.${k}`);
      if (id !== undefined) fx.pool.setColors(id, p.rock, new THREE.Color(0, 0, 0));
    }
    const id = fx.pool.kind("earth.pebble");
    if (id !== undefined) fx.pool.setColors(id, p.rock.clone().multiplyScalar(1.25), new THREE.Color(0, 0, 0));
  };
  const owns = (fx: Fx, s: SpikeSlot) => {
    const st = fx.spikes.get(s.h);
    return !!st && st.seed === s.seed;
  };
  const spawnSpike = (fx: Fx, s: SpikeSlot, delay: number, life: number, heat: number) => {
    s.h = fx.spikes.spawn({ pos: s.pos.clone(), dir: s.dir.clone(), height: s.height, radius: s.radius, material: "rock", delay, rise: 0.15, life, crumble: 0.9, heat, seed: s.seed });
    s.delay = delay;
    s.life = life;
    s.erupted = s.crumbled = s.magma = false;
    s.ground = 0;
    s.heat = heat;
  };

  // --- Upheaval ---
  const layoutLine = (fx: Fx, c: CastCtx, p: P, d: Cast) => {
    const n = Math.min(MAX_SPIKES, Math.max(1, Math.round(p.spikes)));
    d.n = n;
    d.fwd.set(c.to.x - c.from.x, 0, c.to.z - c.from.z);
    const dist = d.fwd.length();
    if (dist < 1e-3) d.fwd.set(0, 0, -1);
    else d.fwd.multiplyScalar(1 / dist);
    d.perp.set(-d.fwd.z, 0, d.fwd.x);
    const endD = Math.max(dist - (c.target !== null ? 1.0 : 0), 1.2);
    const startD = Math.min(Math.max(dist - 10, 1.8), endD - 0.6);
    d.start.set(c.from.x, 0, c.from.z).addScaledVector(d.fwd, startD);
    d.end.set(c.from.x, 0, c.from.z).addScaledVector(d.fwd, endD);
    d.cStart.copy(d.start).addScaledVector(d.fwd, -0.7);
    d.cEnd.copy(d.end).addScaledVector(d.fwd, 0.5);
    for (let k = 0; k < n; k++) {
      const s = d.spikes[k], u = n > 1 ? k / (n - 1) : 1, side = k % 2 ? 1 : -1;
      s.u = u;
      s.pos.lerpVectors(d.start, d.end, u).addScaledVector(d.perp, side * (0.15 + 0.22 * fx.rand()) * p.size * (k === n - 1 ? 0.3 : 1));
      s.height = p.height * p.size * (0.42 + 0.58 * Math.pow(u, 0.8)) * (0.85 + 0.3 * fx.rand());
      s.radius = p.size * (0.3 + 0.25 * u) * (0.9 + 0.2 * fx.rand());
      const lean = k === n - 1 ? 0.16 : 0.2 + 0.18 * fx.rand();
      const away = side * (0.1 + 0.12 * fx.rand());
      s.dir.copy(UP).addScaledVector(d.fwd, lean).addScaledVector(d.perp, away).normalize();
      s.seed = ((c.seed * 31 + k * 7919) >>> 0) & 0xffffff || 1;
      s.h = null;
    }
  };
  const erupt = (fx: Fx, p: P, d: Cast, s: SpikeSlot, last: boolean) => {
    const e = d.em!, b = s.pos, k = 0.6 + 0.8 * s.u, R = s.radius, sq = Math.sqrt(p.size);
    splat(fx, b.x, b.z, R * 2.6, "radial", 1.7 * p.crack, 0.6 * p.heat, 0.15, s.seed % 89);
    e.rockRing.pos.copy(b).setY(0.2); e.rockRing.radius = R * 1.05; e.rockRing.radial = 2.6 * sq;
    e.rockRing.vel.copy(d.fwd).multiplyScalar(0.8).setY((4.5 + 2 * s.u) * sq); e.rockRing.sizeScale = p.size; fx.pool.burst(e.rockRing, 74 * p.debris * k);
    e.chunkRing.pos.copy(b).setY(0.2); e.chunkRing.radius = R * 0.9; e.chunkRing.vel.set(0, 2.6, 0); e.chunkRing.sizeScale = p.size; fx.pool.burst(e.chunkRing, 8 * p.debris * k);
    const st = fx.spikes.get(s.h);
    if (st && st.heat > 0.3) { e.magmaBurst.pos.copy(b).setY(0.3); e.magmaBurst.radius = R * 0.6; e.magmaBurst.vel.set(0, 3, 0); fx.pool.burst(e.magmaBurst, 20 * p.debris * k); }
    e.upRing.pos.copy(b).setY(0.25); e.upRing.radius = R * 1.1; e.upRing.vel.set(0, 0.3, 0); e.upRing.radial = 6.5 * sq; e.upRing.sizeScale = p.size; fx.pool.burst(e.upRing, 70 * p.dust * k);
    e.upPlume.pos.copy(b).setY(0.6); e.upPlume.vel.copy(s.dir).multiplyScalar(4.2 * sq); e.upPlume.radius = R; e.upPlume.sizeScale = p.size; fx.pool.burst(e.upPlume, 30 * p.dust * k);
    fx.shake += 0.09 * p.shake * (0.5 + s.u);
    if (last) {
      shock(fx, b, 0.2, 7 * p.size, 0.55, 0.06);
      fx.shake += 0.35 * p.shake;
      if (!fx.reduced) { fx.kick.addPunch(2.5, 0.12); fx.hitstop(0.04); }
      const L = fx.lights.get(d.light);
      if (L) { L.intensity = 30 * p.glow; L.pos.copy(b).setY(0.6); }
    } else if (s.u > 0.3 && Math.round(s.u * 6) % 2 === 0) shock(fx, b, 0.2, 2.6 * p.size, 0.4, 0.03);
    s.erupted = true;
  };
  const crumble = (fx: Fx, p: P, d: Cast, s: SpikeSlot) => {
    const st = fx.spikes.get(s.h);
    if (!st) return;
    const e = d.em!, b = s.pos, top = st.top(_a), hot = st.heat > 0.3, R = s.radius;
    const line = hot ? e.magmaLine : e.rockLine;
    line.pos.copy(b).setY(0.3); line.end.copy(top); line.radius = R * 0.45; line.vel.set(0, 0.3, 0); line.sizeScale = p.size;
    fx.pool.burst(line, 34 * p.debris * (0.5 + s.u));
    if (hot) { e.rockLine.pos.copy(b).setY(0.3); e.rockLine.end.copy(top); e.rockLine.radius = R * 0.45; e.rockLine.vel.set(0, 0.3, 0); fx.pool.burst(e.rockLine, 14 * p.debris); }
    e.chunkLine.pos.copy(b).setY(0.3); e.chunkLine.end.copy(top); e.chunkLine.radius = R * 0.4; e.chunkLine.vel.set(0, 0.2, 0); e.chunkLine.sizeScale = p.size;
    fx.pool.burst(e.chunkLine, 7 * p.debris * (0.5 + s.u));
    e.upPuff.pos.copy(b).setY(0.4); e.upPuff.radius = R; e.upPuff.vel.set(0, 0.2, 0); e.upPuff.radial = 2; e.upPuff.sizeScale = p.size * 0.8; fx.pool.burst(e.upPuff, 14 * p.dust);
    s.crumbled = true;
  };
  const heatSpikes = (fx: Fx, d: Cast, dt: number, heat0: number) => {
    const total = d.n + d.rimN;
    for (let i = 0; i < total; i++) {
      const s = d.spikes[i];
      if (!owns(fx, s)) continue;
      s.ground = fx.ground.at(s.pos.x, s.pos.z)[0];
      s.heat = Math.max(s.heat * Math.exp(-dt / 6), Math.min(1, s.ground * 1.3), heat0);
      fx.spikes.get(s.h)!.heat = s.heat;
      if (!s.magma && s.heat > 0.3 && d.magmaCount < 3) {
        fx.impacts.add("magma", _a.copy(s.pos).setY(0.3), s.radius * 2.6, Math.min(1, s.heat), 6, magmaCol);
        s.magma = true;
        d.magmaCount++;
      }
    }
  };

  // --- Meteor ---
  const setupBoulder = (fx: Fx, c: CastCtx, p: P, d: Cast) => {
    d.size = p.meteorSize;
    d.center.copy(c.from).setY(c.from.y + 0.75 * p.meteorSize);
    d.rot.identity();
    const B = boulders.find((x) => !x.busy) ?? null;
    d.boulder = B;
    if (!B) return;
    B.busy = true;
    B.core.visible = true;
    for (const f of B.frags) f.visible = true;
    (B.u.rock.value as THREE.Color).copy(p.rock);
    B.u.heat.value = 0;
    (B.u.vel.value as THREE.Vector3).set(0, 0, 0);
    const T = c.durations.charge;
    for (let j = 0; j < CHUNKS; j++) {
      const ch = d.chunks[j], a = j * 2.39996 + c.seed * 0.001, r = 2.1 + fx.rand() * 1.1;
      ch.from.set(d.center.x + Math.cos(a) * r, 0.05, d.center.z + Math.sin(a) * r);
      ch.t0 = 0.04 * T + (j / (CHUNKS - 1)) * 0.6 * T + fx.rand() * 0.04;
      ch.launched = ch.arrived = false;
    }
  };
  const poseBoulder = (fx: Fx, c: CastCtx, p: P, d: Cast, charging: boolean) => {
    const B = d.boulder;
    if (!B) return;
    const S = d.size, T = c.durations.charge, center = c.phase === "charge" ? d.center : c.pos;
    const grow = charging ? 0.35 + 0.65 * smooth(c.t / (0.88 * T)) : 1, R = CORE_R * S * grow;
    B.core.position.copy(center);
    B.core.quaternion.copy(d.rot);
    B.core.scale.setScalar(R);
    for (let j = 0; j < CHUNKS; j++) {
      const m = B.frags[j];
      m.visible = charging;
      if (!charging) continue;
      const ch = B.chunks[j], st = d.chunks[j], fl = 0.32, u = (c.t - st.t0) / fl;
      _a.copy(ch.slot).multiplyScalar(R * 0.95).applyQuaternion(d.rot).add(center);
      _q.copy(d.rot).multiply(ch.q);
      _s.copy(ch.scale).multiplyScalar(S);
      const e = d.em!;
      if (u < 0) _s.setScalar(0);
      else if (u < 1) {
        if (!st.launched) {
          st.launched = true;
          e.tear.pos.copy(st.from); e.tear.vel.set(0, 2.5, 0); e.tear.sizeScale = S; fx.pool.burst(e.tear, 10 * p.debris);
          e.puff.pos.copy(st.from).setY(0.3); e.puff.radius = 0.3; e.puff.vel.set(0, 0.6, 0); e.puff.radial = 1.2; e.puff.sizeScale = 0.6; fx.pool.burst(e.puff, 5 * p.dust);
          splat(fx, st.from.x, st.from.z, 0.5 * S, "radial", 1.3 * p.crack, 0, 0.1, j * 7);
        }
        const ee = u * u;
        _b.copy(st.from).lerp(_a, ee);
        _b.y += 1.1 * 4 * ee * (1 - ee);
        _a.copy(_b);
        _q2.setFromAxisAngle(UP, (1 - ee) * 5);
        _q.multiply(_q2);
      } else {
        if (!st.arrived) {
          st.arrived = true;
          fx.shake += 0.035 * p.shake;
          e.tear.pos.copy(_a); e.tear.vel.set(0, 0.5, 0); e.tear.sizeScale = 0.6 * S; fx.pool.burst(e.tear, 4 * p.debris);
        }
        const v = Math.min(1, ((u - 1) * fl) / 0.2);
        _a.lerp(center, 0.45 * v);
        _s.multiplyScalar(1 - v * v);
      }
      m.visible = _s.x > 1e-4;
      m.position.copy(_a);
      m.quaternion.copy(_q);
      m.scale.copy(_s);
    }
  };
  const freeBoulder = (d: Cast) => {
    if (!d.boulder) return;
    d.boulder.core.visible = false;
    for (const f of d.boulder.frags) f.visible = false;
    d.boulder.busy = false;
    d.boulder = null;
  };
  const src = (f: FluidDomain, x: number, y: number, z: number, radius: number, fuel: number, temp: number, soot: number, burst: boolean, noise: number, noiseScale: number, seed: number, vx: number, vy: number, vz: number, radial: number, coupling: number) => {
    const s: FluidSource = { pos: new THREE.Vector3(x, y, z), radius, fuel, temp, soot, burst, noise, noiseScale, seed, vel: new THREE.Vector3(vx, vy, vz), radial, coupling };
    f.emit(s);
  };
  const impactCloud = (fx: Fx, c: CastCtx, p: P, d: Cast, g: THREE.Vector3, S: number, hot: number): boolean => {
    const f = fx.fluid.acquire({ size: [11 * S, 7 * S, 11 * S] });
    if (!f) return false;
    d.fl = f;
    d.flAge = 0;
    f.position.set(g.x, 0.5 * f.size.y - f.h, g.z);
    Object.assign(f, {
      ignition: 0.25, burnRate: 6, heatPerFuel: 0.4, sootYield: 1.2, expansion: 1.3, cooling: 2.4, radiative: 1.6,
      sootDecay: 0.05, fuelDecay: 0.5, buoyancy: 4.5, sootWeight: 0.8, vorticity: 9, damping: 0.4, forceCoupling: 0.5,
      turbulence: 12, turbulenceFreq: 0.5 / S, sootCool: 2, sootErode: 0,
      emission: 5.5, temperature: 1750, sootDensity: 2.8, flameDensity: 2.5, fuelDensity: 0, absorb: 0,
      g: 0.4, sun: 1.25, sky: 1.2, fireLight: 0.9, upres: 1.4, upresScale: 4, edgeFade: 5,
      detailFreq: 0.5 / S, detailErode: 0.3, detailHeat: 0.35, nearFade: 0.4,
    });
    f.sootColor.copy(p.dust_).multiplyScalar(1.5);
    f.tint.setRGB(1, 1, 1);
    f.detailCenter.copy(g);
    const sd = (c.seed % 89) * 0.31;
    src(f, g.x, 0.35 * S, g.z, 0.9 * S, 0.25 + 0.6 * hot, 0.3 + 0.7 * hot, 1.6, true, 0.85, 2.4 / S, sd, 0, 2, 0, 6 * S, 400);
    for (let i = 0; i < 6; i++) {
      const a = sd + i * 1.0472 + 0.3 * Math.sin(i * 2.7 + sd), ca = Math.cos(a), sa = Math.sin(a), up = 7 + 2 * Math.sin(i * 1.9 + sd);
      src(f, g.x + ca * 0.75 * S, 0.5 * S, g.z + sa * 0.75 * S, 0.7 * S, 0.3 * hot, 0.25 + 0.3 * hot, 2.4, true, 0.9, 2.8 / S, sd + i * 1.7, ca * 6.5 * S, up * Math.sqrt(S), sa * 6.5 * S, 1.5 * S, 300);
    }
    return true;
  };
  const updateImpactCloud = (c: CastCtx, d: Cast, dt: number) => {
    const f = d.fl;
    if (!f) return;
    const a = (d.flAge += dt), S = d.size, hot = d.heat, g = c.pos, sd = (c.seed % 89) * 0.31;
    if (a <= 1.5 * dt) {
      for (let i = 0; i < 6; i++) {
        const ang = sd + 0.52 + i * 1.0472, ca = Math.cos(ang), sa = Math.sin(ang);
        src(f, g.x + ca * 1.3 * S, 0.3, g.z + sa * 1.3 * S, 0.55 * S, 0, 0.1 + 0.15 * hot, 1.3, true, 0.9, 3 / S, sd + 9 + i, ca * 10 * S, 0.6, sa * 10 * S, 0, 300);
      }
    } else if (a < 0.45) {
      const k = 1 - a / 0.45;
      src(f, g.x, 0.3, g.z, 0.75 * S, 0.8 * hot * k, 0.6 * hot * k, 5 * k, false, 0.8, 2 / S, sd + 4 + a, 0, 5 * Math.sqrt(S), 0, 2 * S, 8);
    }
    f.detailCenter.set(g.x, 0.9 * S * Math.min(a, 3), g.z);
    f.detailFreq = 0.5 / (S * (0.8 + 0.5 * (1 - Math.exp(-a / 0.6))));
    f.sootErode = 1.4 * smoothstepJs(1.6, 3.6, a);
    f.emission = (3.5 + 4 * Math.exp(-a / 0.08)) * Math.max(hot, 0.2);
    if (a > 3.85) {
      f.release();
      d.fl = null;
    }
  };
  const land = (fx: Fx, c: CastCtx, p: P, d: Cast) => {
    const S = d.size, g = new THREE.Vector3(c.pos.x, 0, c.pos.z), hot = d.heat, sq = Math.sqrt(S), e = d.em!;
    freeBoulder(d);
    splat(fx, g.x, g.z, 2.1 * S, "radial", 2.4 * p.crack, 1.0 * hot, 0.45, c.seed % 97);
    splat(fx, g.x, g.z, 2.5 * S, "ring", 2.0 * p.crack, 0.4 * hot, 0.2, (c.seed + 31) % 97, g.x, g.z, 0.45 * S);
    e.rockCone.pos.copy(g).setY(0.2); e.rockCone.axis.set(0, 1, 0); e.rockCone.angle = 1.1; e.rockCone.radius = 0.6 * S; e.rockCone.radial = 7.5 * sq; e.rockCone.sizeScale = S;
    fx.pool.burst(e.rockCone, 450 * p.debris);
    e.rockCone.angle = 0.8;
    e.chunkRing.pos.copy(g).setY(0.25); e.chunkRing.radius = 0.9 * S; e.chunkRing.vel.set(0, 3.5, 0); e.chunkRing.radial = 4; e.chunkRing.sizeScale = S; fx.pool.burst(e.chunkRing, 30 * p.debris);
    e.chunkRing.radial = 2.5;
    e.bigChunk.pos.copy(c.pos); e.bigChunk.vel.copy(c.vel).multiplyScalar(0.12).setY(3); e.bigChunk.sizeScale = 1.4 * S; fx.pool.burst(e.bigChunk, 8);
    if (hot > 0.25) { e.magmaBurst.pos.copy(g).setY(0.4); e.magmaBurst.radius = 0.6 * S; e.magmaBurst.vel.set(0, 4, 0); e.magmaBurst.sizeScale = S; fx.pool.burst(e.magmaBurst, 35 * hot * p.debris); }
    const cloud = impactCloud(fx, c, p, d, g, S, hot);
    if (hot > 0.05) {
      if (!cloud) { e.blast.pos.copy(g).setY(0.5 * S); e.blast.radius = 0.6 * S; e.blast.vel.copy(c.vel).multiplyScalar(0.08).setY(2.2); e.blast.radial = 3 * sq; e.blast.sizeScale = S; fx.pool.burst(e.blast, 28 * Math.min(1, hot * 1.6) * p.dust); }
      e.spatter.pos.copy(g).setY(0.3); e.spatter.radius = 0.5 * S; e.spatter.vel.set(0, 3.5, 0); e.spatter.radial = 6; fx.pool.burst(e.spatter, 260 * hot);
      e.spatter.radial = 2.5;
    }
    e.dustRing.pos.copy(g).setY(0.3); e.dustRing.radius = 1.0 * S; e.dustRing.vel.set(0, 0.4, 0); e.dustRing.radial = 8.5 * sq; e.dustRing.sizeScale = 1.2 * S;
    fx.pool.burst(e.dustRing, (cloud ? 110 : 950) * p.dust);
    e.plume.pos.copy(g).setY(0.7); e.plume.radius = 0.9 * S; e.plume.vel.set(0, 3.5 * sq, 0); e.plume.sizeScale = 1.2 * S; fx.pool.burst(e.plume, (cloud ? 40 : 320) * p.dust);
    shock(fx, g, 0.2, 9 * S, 0.6, 0.075);
    fx.shocks.spawn({ pos: g.clone().setY(0.6), radius0: 0.2, radius1: 4 * S, thickness: 0.6, duration: 0.35, distortion: 0.04, ground: false });
    const rn = Math.min(MAX_RIM, Math.round(p.rim));
    d.rimN = rn;
    d.n = 0;
    for (let k = 0; k < rn; k++) {
      const s = d.spikes[k], a = (k / rn) * TAU + fx.rand() * 0.5, out = _c.set(Math.cos(a), 0, Math.sin(a));
      s.u = 0.5;
      s.pos.copy(g).addScaledVector(out, 1.45 * S * (0.9 + 0.2 * fx.rand()));
      s.dir.copy(out).multiplyScalar(1.0 + 0.4 * fx.rand()).add(UP).normalize();
      s.height = (0.55 + 0.45 * fx.rand()) * S;
      s.radius = (0.32 + 0.12 * fx.rand()) * S;
      s.seed = ((c.seed * 131 + k * 4099) >>> 0) & 0xffffff || 1;
      spawnSpike(fx, s, fx.rand() * 0.05, 2.4 + fx.rand() * 0.4, 0.45 * hot);
      s.erupted = true;
    }
    fx.shake += 1.4 * p.shake;
    if (!fx.reduced) { fx.kick.addPunch(3.5, 0.14); fx.hitstop(0.06); }
    if (hot > 0.25) {
      fx.impacts.add("magma", g, 2.4 * S, hot, 6, magmaCol);
      d.flash.add(0.15 * hot);
    }
    const L = fx.lights.get(d.light);
    if (L) { L.intensity = (cloud ? 22 : 30) * hot; L.range = 12 * S; L.pos.copy(g).setY(cloud ? 0.4 : 0.8); }
    if (hot > 0.25) burnNear(fx, g, 2.5 * S, 0.5 * hot);
  };

  return {
    newCast: () => new Cast(),

    travel(_s, fx, c, d, dt) {
      if (c.form !== "Meteor") {
        c.pos.copy(c.to);
        return true;
      }
      c.vel.y -= GRAVITY * dt;
      c.pos.addScaledVector(c.vel, dt);
      c.travelled += c.vel.length() * dt;
      const r = 0.5 * d.size;
      const struck = c.pos.y < r || fx.targets.some((t) => Math.hypot(c.pos.x - t.pos.x, c.pos.z - t.pos.z) < 0.35 + r && c.pos.y > t.pos.y - r && c.pos.y < t.top + r);
      return (c.travelled > 1 && struck) || c.t > 5;
    },

    phase(s, fx, c, d, name: Phase) {
      const p = read(s);
      if (name === "charge") {
        setColors(p);
        Object.assign(d, new Cast());
        d.em = emitters(fx.pool);
        d.spikes = Array.from({ length: MAX_SPIKES + MAX_RIM }, spikeSlot);
        d.size = p.meteorSize;
        const meteor = c.form === "Meteor";
        d.light = (meteor ? p.meteorHeat : p.glow) > 0 ? fx.lights.acquire() : null;
        const L = fx.lights.get(d.light);
        if (L) { L.intensity = 0; L.range = 5; L.shadows = false; blackbodyRGB(1500, L.color); }
        if (meteor) {
          c.durations.charge = 1.0;
          c.durations.impact = 0.3;
          c.durations.linger = 3.6;
          setupBoulder(fx, c, p, d);
          d.attract = fx.pool.addForce({ type: "attract", pos: d.center.clone(), strength: 45, softening: 0.45, swallow: 0.5 * p.meteorSize, reach: 3.2 });
          splat(fx, d.center.x, d.center.z, 2.6, "ring", 1.4 * p.crack, 0, 0.1, c.seed % 53, d.center.x, d.center.z, 0.5);
        } else {
          layoutLine(fx, c, p, d);
          d.head.copy(d.cStart);
        }
      } else if (name === "travel") {
        if (c.form === "Meteor") {
          if (d.attract !== null) fx.pool.removeForce(d.attract);
          d.attract = null;
          c.pos.copy(d.center);
          const vy = Math.sqrt(2 * GRAVITY * p.arc), dy = c.to.y - c.pos.y;
          const T = (vy + Math.sqrt(Math.max(vy * vy - 2 * GRAVITY * dy, 0))) / GRAVITY;
          c.vel.set((c.to.x - c.pos.x) / T, vy, (c.to.z - c.pos.z) / T);
          d.axis.set(c.vel.z, 0, -c.vel.x).normalize();
          fx.shake += 0.18 * p.shake;
          const e = d.em!;
          e.puff.pos.copy(c.pos); e.puff.radius = 0.5 * d.size; e.puff.vel.set(0, -0.5, 0); e.puff.radial = 2.5; e.puff.sizeScale = d.size; fx.pool.burst(e.puff, 30 * p.dust);
        }
      } else if (name === "impact") {
        d.impactAge = c.age;
        if (c.form === "Meteor") land(fx, c, p, d);
        else {
          splat(fx, d.cStart.x, d.cStart.z, 0.3, "line", 1.9 * p.crack, 0.8 * p.heat, 0.1, c.seed % 97, d.cEnd.x, d.cEnd.z, 0.6 * p.size);
          let tail = 0;
          for (let k = 0; k < d.n; k++) {
            const sl = d.spikes[k];
            spawnSpike(fx, sl, k * p.stagger, p.hold + 0.25 * sl.u, p.heat);
            tail = Math.max(tail, sl.delay + sl.life + 0.9);
          }
          c.durations.linger = Math.max(tail - c.durations.impact + 0.3, 1);
          fx.shake += 0.3 * p.shake;
          const L = fx.lights.get(d.light);
          if (L) L.pos.copy(d.start).setY(0.5);
        }
      } else if (name === "done") {
        for (const sl of d.spikes) {
          if (owns(fx, sl)) fx.spikes.release(sl.h);
          sl.h = null;
        }
        fx.lights.release(d.light);
        d.light = null;
        if (d.attract !== null) fx.pool.removeForce(d.attract);
        d.attract = null;
        d.fl?.release();
        d.fl = null;
        freeBoulder(d);
      }
    },

    update(s, fx, c, d, dt) {
      const p = read(s), L = fx.lights.get(d.light), e = d.em;
      if (!e) return;
      d.flash.apply(fx, dt);
      if (c.form === "Meteor") {
        if (c.phase === "charge") {
          const k = c.t / c.durations.charge;
          d.rot.multiply(_q.setFromAxisAngle(UP, dt * (0.6 + 2.5 * k)));
          poseBoulder(fx, c, p, d, true);
          d.heat = p.meteorHeat * 0.25 * smooth((k - 0.55) / 0.45);
          if (d.boulder) d.boulder.u.heat.value = d.heat;
          e.gather.pos.copy(d.center).setY(0.12); e.gather.radius = 2.5; e.gather.vel.set(0, 4.6 + 0.6 * p.meteorSize, 0); e.gather.sizeScale = p.meteorSize;
          if (k < 0.85) fx.pool.rate(e.gather, 420 * p.debris, dt);
          e.gatherDust.pos.copy(d.center).setY(0.15); e.gatherDust.radius = 2.5; e.gatherDust.vel.set(0, 0.7, 0); fx.pool.rate(e.gatherDust, 110 * p.dust * (1 - k), dt);
          if (d.attract !== null) fx.pool.setForce(d.attract, { type: "attract", pos: d.center.clone(), strength: 45, softening: 0.45, swallow: 0.45 * p.meteorSize * (0.5 + 0.5 * k), reach: 3.2 });
          fx.shake += dt * 1.9 * p.shake;
          if (L) { L.pos.copy(d.center); L.pos.y -= 0.9 * d.size; L.intensity = 6 * d.heat * (0.85 + 0.15 * Math.sin(c.age * 23)); }
        } else if (c.phase === "travel") {
          d.rot.premultiply(_q.setFromAxisAngle(d.axis, (dt * 5) / d.size));
          poseBoulder(fx, c, p, d, false);
          d.heat = p.meteorHeat * Math.min(1, 0.5 + c.t * 0.9);
          _c.copy(c.vel).normalize();
          if (d.boulder) { d.boulder.u.heat.value = d.heat; (d.boulder.u.vel.value as THREE.Vector3).copy(_c); }
          const R = CORE_R * d.size, h = Math.max(d.heat, 0.15);
          _a.copy(c.pos).addScaledVector(_c, -0.45 * R);
          e.smoke.pos.copy(_a); e.smoke.vel.copy(c.vel).multiplyScalar(0.1); e.smoke.radius = 0.55 * R; e.smoke.sizeScale = d.size; fx.pool.rate(e.smoke, 200 * p.dust * h, dt);
          e.haze.pos.copy(_a); e.haze.vel.copy(c.vel).multiplyScalar(0.04); e.haze.radius = 0.6 * R; e.haze.sizeScale = d.size; fx.pool.rate(e.haze, 70 * h, dt);
          e.trailDust.pos.copy(_a); e.trailDust.vel.copy(c.vel).multiplyScalar(0.1); e.trailDust.radius = 0.5 * R; e.trailDust.sizeScale = d.size; fx.pool.rate(e.trailDust, 45 * p.dust, dt);
          e.trailPebble.pos.copy(c.pos); e.trailPebble.vel.copy(c.vel).multiplyScalar(0.35); e.trailPebble.radius = 0.7 * R; fx.pool.rate(e.trailPebble, 35 * p.debris, dt);
          if (d.heat > 0.05) {
            e.ember.pos.copy(c.pos); e.ember.vel.copy(c.vel).multiplyScalar(0.15); e.ember.radius = 0.8 * R; fx.pool.rate(e.ember, 260 * d.heat, dt);
            e.spatter.pos.copy(c.pos); e.spatter.vel.copy(c.vel).multiplyScalar(0.55); e.spatter.radius = 0.85 * R; fx.pool.rate(e.spatter, 70 * d.heat, dt);
          }
          if (L) { L.pos.copy(c.vel).setLength(-1.1 * d.size).add(c.pos); L.range = 7; L.intensity = 8 * d.heat * (0.85 + 0.15 * Math.sin(c.age * 29)); }
        } else {
          updateImpactCloud(c, d, dt);
          if (L) L.intensity = Math.max(L.intensity * Math.exp(-dt / 0.35), 3 * d.heat * Math.max(0, 1 - c.t / 2.5) * (c.phase === "linger" ? 1 : 0));
          heatSpikes(fx, d, dt, 0);
        }
        return;
      }
      // Upheaval
      if (c.phase === "charge") {
        const k = c.t / c.durations.charge, u = smooth(k / 0.85);
        d.head.lerpVectors(d.cStart, d.cEnd, u);
        d.splatT -= dt;
        if (d.splatT <= 0) {
          d.splatT = 0.035;
          splat(fx, d.cStart.x, d.cStart.z, 0.3, "line", 1.6 * p.crack, 0, 0, c.seed % 97, d.head.x, d.head.z, 0.45 * p.size);
        }
        e.pebbleLine.pos.copy(d.cStart); e.pebbleLine.end.copy(d.head); e.pebbleLine.vel.set(0, 2.2, 0); e.pebbleLine.sizeScale = p.size; fx.pool.rate(e.pebbleLine, 650 * p.debris, dt);
        e.seepLine.pos.copy(d.cStart); e.seepLine.end.copy(d.head); e.seepLine.vel.set(0, 0.6, 0); e.seepLine.sizeScale = p.size; fx.pool.rate(e.seepLine, 360 * p.dust, dt);
        fx.shake += dt * 2.2 * p.shake;
        if (L) { L.pos.copy(d.head).setY(0.35); L.range = 4; L.intensity = 8 * p.glow * k; }
        return;
      }
      if (c.phase === "travel") return;
      const te = c.age - d.impactAge;
      for (let i = 0; i < d.n; i++) {
        const sl = d.spikes[i];
        if (!sl.erupted && te >= sl.delay) erupt(fx, p, d, sl, i === d.n - 1);
        if (sl.erupted && !sl.crumbled && owns(fx, sl) && te >= sl.delay + sl.life) crumble(fx, p, d, sl);
      }
      heatSpikes(fx, d, dt, p.heat);
      if (L) {
        if (te < 0.25 && d.n) L.pos.lerpVectors(d.start, d.end, Math.min(1, te / Math.max(d.n * p.stagger, 0.01))).setY(0.5);
        L.intensity *= Math.exp(-dt / 0.3);
      }
    },
  };
}

