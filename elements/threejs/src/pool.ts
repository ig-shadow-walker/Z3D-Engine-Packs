// The effect particle pool for three.js games: one pool for every spell, steered from code,
// behaviour in particle kinds (from the spell files). The same rules as the engine's Rust pool
// (drag, gravity, buoyancy, curl, floor bounce, morph, forces), drawn as two meshes: glow (added
// light, stretched along the motion) and media (soft lit puffs). On the game's clock: pictures
// and playtests repeat.

import * as THREE from "three/webgpu";
import { attribute, cameraPosition, cameraViewMatrix, exp, float, max, mix, normalize, pow, positionWorld, smoothstep, sqrt, texture3D, uniform, uv, vec3, vec4 } from "three/tsl";
import { blackbodyRGB, volume } from "./fx";
import { sceneLight } from "./volumes";
import { curl3, pcg, urand } from "./noise";
import type { EffectLights } from "./lights";
import type { Table } from "./toml";

export type Style = "glow" | "media" | "debris";

export interface Kind {
  style: Style;
  drag: number;
  gravity: number;
  buoyancy: number;
  curl: number;
  curl_scale: number;
  force_response: number;
  restitution: number;
  friction: number;
  life: [number, number];
  size: [number, number];
  size_pow: number;
  stretch: number;
  emissive: number;
  color: [string, string];
  alpha: [number, number];
  fade_in: number;
  fade_out: number;
  density: number;
  erosion: number;
  light_response: number;
  flicker: number;
  morph: string | null;
  kill_on_collide: boolean;
  /** A blackbody's temperature at birth and death (kelvin), instead of `color`. */
  temp: [number, number] | null;
  /** Media: share of its life from which a flame turns to smoke (0: never). */
  to_smoke_at: number;
  /** Media: its smoke's (soot's) albedo. */
  smoke_albedo: number;
  /** Media: drinks light instead of glowing or scattering it. */
  absorbing: boolean;
  /** Not drawn yet: heat-haze bending. */
  distortion: number;
  /** Not painted yet: the ground channel it paints on touching the floor. */
  paints: string | null;
  paint_amount: number;
  spin: number;
  softness: number;
  mesh: string | null;
  orbit: boolean;
}

const DEFAULT_KIND: Kind = {
  style: "glow", drag: 0.5, gravity: 0, buoyancy: 0, curl: 0, curl_scale: 0.15, force_response: 1, restitution: -1, friction: 0.2,
  life: [1, 1], size: [0.05, 0.05], size_pow: 1, stretch: 0, emissive: 1, color: ["#ffffff", "#ffffff"], alpha: [1, 0], fade_in: 0.05,
  fade_out: 0.3, density: 3, erosion: 0.5, light_response: 1, flicker: 0, morph: null, kill_on_collide: false,
  temp: null, to_smoke_at: 0, smoke_albedo: 0.12, absorbing: false, distortion: 0, paints: null, paint_amount: 0.3, spin: 0,
  softness: 1, mesh: null, orbit: false,
};

/** A kind from a spell file's table. A media kind that names no emissive is lit, not glowing
 * (unless it's a blackbody flame or absorbs). */
export function kindFromTable(table: Table): Kind {
  const kind = { ...DEFAULT_KIND, ...(table as unknown as Partial<Kind>) } as Kind;
  if (kind.style === "media" && !("emissive" in table) && !kind.temp && !kind.absorbing) kind.emissive = 0;
  return kind;
}

export type Shape = "sphere" | "shell" | "disk" | "ring" | "line" | "cone";

/** Emits particles of one kind: change its fields, then `pool.burst` or `pool.rate`. */
export class Emitter {
  pos = new THREE.Vector3();
  vel = new THREE.Vector3();
  end = new THREE.Vector3();
  axis = new THREE.Vector3(0, 1, 0);
  angle = 0.5;
  lifeScale = 1;
  sizeScale = 1;
  carry = 0;
  constructor(public kind: number, public shape: Shape, public radius: number, public spread: number, public radial: number) {}
  clone(): Emitter {
    const e = new Emitter(this.kind, this.shape, this.radius, this.spread, this.radial);
    e.pos.copy(this.pos);
    e.vel.copy(this.vel);
    e.end.copy(this.end);
    e.axis.copy(this.axis);
    e.angle = this.angle;
    e.lifeScale = this.lifeScale;
    e.sizeScale = this.sizeScale;
    return e;
  }
}

export type Force =
  | { type: "wind"; velocity: THREE.Vector3; gust: number; grip: number }
  | { type: "attract"; pos: THREE.Vector3; strength: number; softening: number; swallow: number; reach: number }
  | { type: "shell"; pos: THREE.Vector3; radius: number; width: number; strength: number }
  /** A spinning column round `axis` (unit) from `pos`. */
  | { type: "vortex"; pos: THREE.Vector3; axis: THREE.Vector3; radius: number; circulation: number; lift: number; inflow: number; height: number }
  /** A Kepler disk round `axis` (unit): orbits at sqrt(gm / r) between inner and outer; inside inner they die. */
  | { type: "orbit"; pos: THREE.Vector3; axis: THREE.Vector3; gm: number; inner: number; outer: number; grip: number }
  /** A cone-shaped gust from `pos` along `dir` (unit). */
  | { type: "push"; pos: THREE.Vector3; dir: THREE.Vector3; speed: number; radius: number; length: number; grip: number };

/** A particle simulated elsewhere (a swarm's agent), drawn with the pool's. */
export interface ExternalDrawn {
  x: number; y: number; z: number;
  /** Glow: the streak's tail, as an offset from the head. */
  tx: number; ty: number; tz: number;
  size: number;
  r: number; g: number; b: number;
  alpha: number;
  emissive: number;
  media: boolean;
  density: number;
  erosion: number;
  lightResponse: number;
}

export interface Particle {
  x: number; y: number; z: number;
  vx: number; vy: number; vz: number;
  age: number; life: number; kind: number; sizeScale: number; seed: number;
}

interface KindData {
  name: string;
  kind: Kind;
  c0: THREE.Color;
  c1: THREE.Color;
  morph: number | null;
}

const smooth = (e0: number, e1: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};

const MAX_DRAWN = 16384;

export class ParticlePool {
  private kinds: KindData[] = [];
  private readonly external = new Map<string, ExternalDrawn[]>();

  /** Particles simulated elsewhere (a swarm's agents), drawn with the pool's from now on in place
   * of what `owner` gave before. An empty list stops drawing them. */
  setExternal(owner: string, drawn: ExternalDrawn[]): void {
    if (drawn.length) this.external.set(owner, drawn);
    else this.external.delete(owner);
  }
  private byName = new Map<string, number>();
  private particles: Particle[] = [];
  private forces: (Force | null)[] = [];
  private rng = 0x9e3779b9;
  private time = 0;
  private ring = 0;
  /** The floor's height (particles that bounce, bounce off it). */
  floor = 0;
  readonly glow: THREE.Mesh;
  readonly media: THREE.Mesh;
  /** How bright glowing particles are (the brightness of every effect, from `Elements`). */
  readonly brightness = uniform(1);
  private readonly sunDir = uniform(new THREE.Vector3(0.3, 0.9, 0.2));
  /** The sun and the sky in the original's units (from the scene's lights). */
  private readonly sunColor = uniform(new THREE.Vector3(9.7, 9.7, 9.7));
  private readonly ambient = uniform(new THREE.Vector3(0.56, 0.62, 0.74));

  /** The baked 3D noise media puffs are eroded by (filled by FxShared.load, which shares it). */
  readonly noiseTexture = volume(64);

  constructor(readonly capacity = 32768) {
    this.glow = this.makeMesh(false);
    this.media = this.makeMesh(true);
  }

  private makeMesh(media: boolean): THREE.Mesh {
    const geometry = new THREE.BufferGeometry();
    const n = MAX_DRAWN * 4;
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(n * 3), 3).setUsage(THREE.DynamicDrawUsage));
    geometry.setAttribute("uv", new THREE.BufferAttribute(new Float32Array(n * 2), 2).setUsage(THREE.DynamicDrawUsage));
    geometry.setAttribute("fxColor", new THREE.BufferAttribute(new Float32Array(n * 4), 4).setUsage(THREE.DynamicDrawUsage));
    geometry.setAttribute("fxData", new THREE.BufferAttribute(new Float32Array(n * 4), 4).setUsage(THREE.DynamicDrawUsage));
    if (media) geometry.setAttribute("fxSmoke", new THREE.BufferAttribute(new Float32Array(n * 2), 2).setUsage(THREE.DynamicDrawUsage));
    // Media: where in the baked noise the puff sits (its place * 0.35 + its seed), as the original.
    // Media: the effect lights' in-scatter at the puff (the original's spellLightScatter).
    if (media) geometry.setAttribute("fxScatter", new THREE.BufferAttribute(new Float32Array(n * 3), 3).setUsage(THREE.DynamicDrawUsage));
    if (media) geometry.setAttribute("fxNoise", new THREE.BufferAttribute(new Float32Array(n * 3), 3).setUsage(THREE.DynamicDrawUsage));
    const index = new Uint32Array(MAX_DRAWN * 6);
    for (let i = 0; i < MAX_DRAWN; i++) index.set([i * 4, i * 4 + 1, i * 4 + 2, i * 4, i * 4 + 2, i * 4 + 3], i * 6);
    geometry.setIndex(new THREE.BufferAttribute(index, 1));
    geometry.setDrawRange(0, 0);
    const material = new THREE.MeshBasicNodeMaterial({ transparent: true, depthWrite: false, side: THREE.DoubleSide });
    const color = attribute("fxColor", "vec4");
    const data = attribute("fxData", "vec4");
    const q = uv().mul(2).sub(1);
    if (!media) {
      // Glow: a capsule's falloff across, brighter at the head; data.x is the streak's share.
      material.blending = THREE.AdditiveBlending;
      const x = uv().x;
      const ends = float(1).sub(data.x);
      const half = max(ends.mul(0.5), 0.001);
      const dx = max(half.sub(x), x.sub(float(1).sub(half))).max(0).div(half);
      const d2 = dx.mul(dx).add(q.y.mul(q.y));
      const tail = float(1).sub(x.mul(0.65));
      material.colorNode = vec4(color.rgb.mul(exp(d2.mul(-4))).mul(tail).mul(this.brightness), 1);
    } else {
      // Media: a ball's thickness eaten away by noise, lit by the sun; data: emissive, density, erosion, light.
      material.blending = THREE.NormalBlending;
      const r2 = q.dot(q);
      const inside = float(1).sub(smoothstep(0.96, 1, r2));
      const thick = sqrt(max(float(1).sub(r2), 0)).mul(2);
      // Lumpy, as the original: the baked Perlin-Worley noise at the puff's place eats the edge
      // away and a finer octave rags it (its thresholds are for that noise's whole 0..1 range).
      const nq = attribute("fxNoise", "vec3");
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      const noise3 = (p: any) => texture3D(this.noiseTexture, p, float(0)).r;
      const uv2 = q;
      const n = noise3(nq.add(vec3(uv2.mul(0.42), 0))).mul(0.72).add(noise3(nq.mul(2.7).add(vec3(uv2.mul(1.1), 0))).mul(0.28));
      const er = smoothstep(data.z, data.z.add(0.35), n.mul(float(1.15).sub(r2.mul(0.6))));
      const billow = smoothstep(0.22, 0.62, n);
      const a = float(1).sub(exp(data.y.negate().mul(thick).mul(billow.mul(0.65).add(0.35)))).mul(er).mul(color.w).mul(inside);
      // Shading, as the original's media: a dense puff is a lit sphere with a dark side and
      // billows that shadow each other; thin wisps scatter evenly. The sun scatters forward
      // (Henyey-Greenstein, g = 0.35), so dust and smoke glow against it.
      const normal = vec3(q.x, q.y, sqrt(max(float(1).sub(r2), 0)));
      const sunL = normalize(cameraViewMatrix.mul(vec4(this.sunDir, 0)).xyz);
      const upL = normalize(cameraViewMatrix.mul(vec4(0, 1, 0, 0)).xyz);
      const dense = float(1).sub(exp(data.y.negate().mul(2)));
      const sunV = normalize(cameraViewMatrix.mul(vec4(this.sunDir, 0)).xyz);
      const ns = noise3(nq.add(vec3(uv2.add(sunV.xy.mul(0.3)).mul(0.42), 0)));
      const self = n.sub(ns).mul(4.5).add(0.5).clamp(0, 1);
      const lam = normal.dot(sunL).add(0.35).div(1.35).clamp(0, 1);
      const through = exp(data.y.negate().mul(thick));
      const sunShade = mix(through, lam, sunL.z.mul(0.5).add(0.5).clamp(0, 1)).mul(mix(float(1), self, 0.85)).mul(2.2);
      const ambShade = normal.dot(upL).mul(0.35).add(0.65).mul(sqrt(r2).mul(0.5).add(0.5)).mul(1.7);
      const smoke = attribute("fxSmoke", "vec2");
      const isFlame = smoke.x.greaterThan(0);
      // Flames glow; what scatters light is their soot (grey, smoke.y), never their own colour.
      const albedo = isFlame.select(vec3(smoke.y), color.rgb);
      const g = 0.35;
      const mu = this.sunDir.dot(normalize(positionWorld.sub(cameraPosition)));
      const phase = float((1 - g * g) * 0.6).div(pow(max(float(1 + g * g).sub(mu.mul(2 * g)), 1e-4), 1.5));
      const sunLight = albedo.mul(this.sunColor).mul(phase);
      // The sky, and what the effect lights scatter (an acid pool tints its haze, a fire lights its
      // smoke), as the original's ambient term.
      const skyLight = albedo.mul(this.ambient.mul(1.4).add(attribute("fxScatter", "vec3")));
      const lit = sunLight.mul(mix(float(1), sunShade, dense)).add(skyLight.mul(mix(float(1), ambShade, dense)));
      // A pure emitter is mostly glow, little occlusion; its coverage grows as it turns to smoke.
      const cover = isFlame.select(a.mul(smoke.x.mul(0.75).add(0.25)), a);
      // Fire is hottest deep in a billow: thin edges and gaps run redder and much dimmer.
      const core = smoothstep(0.22, 0.62, n).mul(float(1).sub(r2));
      const heat = mix(vec3(0.5, 0.2, 0.08), vec3(1.5, 1.35, 1.2), core.mul(core));
      const glow = color.rgb.mul(data.x).mul(heat).mul(2).mul(this.brightness);
      material.colorNode = lit.add(glow);
      material.opacityNode = cover;
    }
    const mesh = new THREE.Mesh(geometry, material);
    mesh.frustumCulled = false;
    mesh.name = media ? "Effect particles (media)" : "Effect particles (glow)";
    mesh.renderOrder = media ? 2 : 3;
    return mesh;
  }

  /** Adds (or replaces) a kind; returns its number for emitters. */
  register(name: string, kind: Kind): number {
    const data: KindData = { name, kind, c0: new THREE.Color(kind.color[0]), c1: new THREE.Color(kind.color[1]), morph: null };
    let id = this.byName.get(name);
    if (id === undefined) {
      id = this.kinds.length;
      this.kinds.push(data);
      this.byName.set(name, id);
    } else this.kinds[id] = data;
    for (const k of this.kinds) k.morph = k.kind.morph ? (this.byName.get(k.kind.morph) ?? null) : null;
    return id;
  }

  /** Sets a kind's blackbody temperatures (kelvin, at birth and death), or null for its colours. */
  setTemp(id: number, temp: [number, number] | null): void {
    const k = this.kinds[id];
    if (k) k.kind = { ...k.kind, temp };
  }

  /** Recolours a kind (a spell's preset or colour setting): its start and end colours. */
  setColors(id: number, start: THREE.Color, end: THREE.Color): void {
    const k = this.kinds[id];
    if (k) {
      k.c0.copy(start);
      k.c1.copy(end);
    }
  }

  kind(name: string): number | undefined {
    return this.byName.get(name);
  }

  reseed(seed: number): void {
    this.rng = pcg((seed ^ 0x5bd1e995) >>> 0);
  }

  clear(): void {
    this.particles.length = 0;
  }

  get alive(): number {
    return this.particles.length;
  }

  private rand(): number {
    this.rng = pcg(this.rng);
    return this.rng / 4294967296;
  }

  private inSphere(out: THREE.Vector3): THREE.Vector3 {
    const z = this.rand() * 2 - 1, a = this.rand() * Math.PI * 2, s = Math.sqrt(Math.max(1 - z * z, 0));
    return out.set(s * Math.cos(a), z, s * Math.sin(a)).multiplyScalar(Math.cbrt(this.rand()));
  }

  private onSphere(out: THREE.Vector3): THREE.Vector3 {
    const z = this.rand() * 2 - 1, a = this.rand() * Math.PI * 2, s = Math.sqrt(Math.max(1 - z * z, 0));
    return out.set(s * Math.cos(a), z, s * Math.sin(a));
  }

  burst(e: Emitter, count: number): void {
    const n = Math.round(Math.max(0, count));
    for (let i = 0; i < n; i++) this.emitOne(e);
  }

  rate(e: Emitter, perSecond: number, dt: number): void {
    e.carry += Math.max(0, perSecond) * dt;
    const n = Math.floor(e.carry);
    e.carry -= n;
    for (let i = 0; i < n; i++) this.emitOne(e);
  }

  private readonly _d = new THREE.Vector3();
  private readonly _r = new THREE.Vector3();
  private readonly _p = new THREE.Vector3();
  private readonly _j = new THREE.Vector3();

  private emitOne(e: Emitter): void {
    const data = this.kinds[e.kind];
    if (!data) return;
    const p = this._p, radial = this._r, d = this._d;
    switch (e.shape) {
      case "sphere":
        this.inSphere(d);
        p.copy(e.pos).addScaledVector(d, e.radius);
        radial.copy(d).addScalar(1e-5).normalize();
        break;
      case "shell":
        this.onSphere(d);
        p.copy(e.pos).addScaledVector(d, e.radius);
        radial.copy(d);
        break;
      case "disk":
      case "ring": {
        const a = this.rand() * Math.PI * 2, r = e.shape === "disk" ? Math.sqrt(this.rand()) : 1;
        radial.set(Math.cos(a), 0, Math.sin(a));
        p.copy(e.pos).addScaledVector(radial, r * e.radius);
        break;
      }
      case "line": {
        const t = this.rand();
        this.inSphere(d);
        p.lerpVectors(e.pos, e.end, t).addScaledVector(d, e.radius);
        radial.copy(d).addScalar(1e-5).normalize();
        break;
      }
      case "cone": {
        this.inSphere(d);
        p.copy(e.pos).addScaledVector(d, e.radius);
        const ax = this._j.copy(e.axis).normalize();
        const ct = 1 + (Math.cos(e.angle) - 1) * this.rand(), st = Math.sqrt(Math.max(1 - ct * ct, 0)), ph = this.rand() * Math.PI * 2;
        const t = Math.abs(ax.y) < 0.99 ? new THREE.Vector3().crossVectors(ax, new THREE.Vector3(0, 1, 0)).normalize() : new THREE.Vector3(1, 0, 0);
        const b = new THREE.Vector3().crossVectors(t, ax);
        radial.copy(t).multiplyScalar(st * Math.cos(ph)).addScaledVector(b, st * Math.sin(ph)).addScaledVector(ax, ct);
        break;
      }
    }
    this.inSphere(this._j);
    const speed = e.radial * (0.6 + 0.4 * this.rand());
    const life = (data.kind.life[0] + (data.kind.life[1] - data.kind.life[0]) * this.rand()) * e.lifeScale;
    const particle: Particle = {
      x: p.x, y: p.y, z: p.z,
      vx: e.vel.x + this._j.x * e.spread + radial.x * speed,
      vy: e.vel.y + this._j.y * e.spread + radial.y * speed,
      vz: e.vel.z + this._j.z * e.spread + radial.z * speed,
      age: 0, life: Math.max(life, 1e-3), kind: e.kind, sizeScale: e.sizeScale, seed: this.rand() * 1000,
    };
    if (this.particles.length < this.capacity) this.particles.push(particle);
    else {
      this.particles[this.ring] = particle;
      this.ring = (this.ring + 1) % this.capacity;
    }
  }

  addForce(force: Force): number {
    const i = this.forces.indexOf(null);
    if (i >= 0) {
      this.forces[i] = force;
      return i;
    }
    this.forces.push(force);
    return this.forces.length - 1;
  }

  removeForce(slot: number): void {
    if (slot >= 0 && slot < this.forces.length) this.forces[slot] = null;
  }

  /** Replaces a force (the slot `addForce` gave), as the engine's pool's `set_force`. */
  setForce(slot: number, force: Force): void {
    if (slot >= 0 && slot < this.forces.length) this.forces[slot] = force;
  }

  private readonly _c: [number, number, number] = [0, 0, 0];

  private readonly _fa = { x: 0, y: 0, z: 0, kill: false };
  private readonly _fd = new THREE.Vector3();
  private readonly _fr = new THREE.Vector3();
  private readonly _ft = new THREE.Vector3();

  private readonly _fp: Particle = { x: 0, y: 0, z: 0, vx: 0, vy: 0, vz: 0, age: 0, life: 1, kind: 0, sizeScale: 1, seed: 0 };

  /** The forces' acceleration at a point for a velocity, before a kind's response (the engine's
   * `force_accel`): gas-grid fluids feel the same field. */
  forceAt(x: number, y: number, z: number, vx: number, vy: number, vz: number, out: THREE.Vector3): THREE.Vector3 {
    out.set(0, 0, 0);
    const p = this._fp;
    p.x = x; p.y = y; p.z = z; p.vx = vx; p.vy = vy; p.vz = vz;
    for (const f of this.forces) {
      if (!f) continue;
      if (f.type === "attract") {
        const dx = x - f.pos.x, dy = y - f.pos.y, dz = z - f.pos.z, r2 = dx * dx + dy * dy + dz * dz;
        if (r2 < f.reach * f.reach) {
          const r = Math.sqrt(r2) || 1, s = f.strength / (r2 + f.softening * f.softening);
          out.x -= (dx / r) * s;
          out.y -= (dy / r) * s;
          out.z -= (dz / r) * s;
        }
      } else if (f.type === "wind") {
        const g = 1 + f.gust * Math.sin(this.time * 1.7 + x * 0.13 + y * 0.05 + z * 0.11) * Math.sin(this.time * 0.53 + x * 0.07);
        out.x += (f.velocity.x * g - vx) * f.grip;
        out.y += (f.velocity.y * g - vy) * f.grip;
        out.z += (f.velocity.z * g - vz) * f.grip;
      } else if (f.type === "shell") {
        const dx = x - f.pos.x, dy = y - f.pos.y, dz = z - f.pos.z, r = Math.sqrt(dx * dx + dy * dy + dz * dz) || 1e-3;
        const shell = (1 - Math.min(1, Math.abs(r - f.radius) / Math.max(f.width, 1e-3))) * f.strength;
        out.x += (dx / r) * shell;
        out.y += (dy / r) * shell;
        out.z += (dz / r) * shell;
      } else {
        const a = this.otherForce(f, p, false);
        out.x += a.x;
        out.y += a.y;
        out.z += a.z;
      }
    }
    return out;
  }

  /** Whether any force is in the field. */
  get hasForces(): boolean {
    return this.forces.some((f) => f !== null);
  }

  /** Vortex, orbit and push forces (the same maths as the engine's pool). */
  private otherForce(f: Force, p: Particle, kill: boolean): { x: number; y: number; z: number; kill: boolean } {
    const out = this._fa;
    out.x = out.y = out.z = 0;
    out.kill = kill;
    const d = this._fd.set(p.x, p.y, p.z);
    if (f.type === "vortex") {
      d.sub(f.pos);
      const h = d.dot(f.axis);
      const radial = this._fr.copy(d).addScaledVector(f.axis, -h);
      const r = radial.length();
      if (h > -0.5 && h < f.height && r < f.radius * 6) {
        radial.divideScalar(Math.max(r, 1e-3));
        const et = this._ft.crossVectors(f.axis, radial);
        const vt = r < f.radius ? ((f.circulation / (2 * Math.PI)) * r) / (f.radius * f.radius) : f.circulation / (2 * Math.PI * r);
        const up = f.lift * Math.exp((-r * r) / (f.radius * f.radius * 2));
        const pull = f.inflow * smooth(f.radius * 6, f.radius, r) * (1 - smooth(0, 2, h) * 0.6);
        const w = 3 * smooth(f.radius * 6, f.radius * 3, r);
        out.x = (et.x * vt + f.axis.x * up - radial.x * pull - p.vx) * w;
        out.y = (et.y * vt + f.axis.y * up - radial.y * pull - p.vy) * w;
        out.z = (et.z * vt + f.axis.z * up - radial.z * pull - p.vz) * w;
      }
    } else if (f.type === "orbit") {
      d.sub(f.pos);
      const h = d.dot(f.axis);
      const radial = this._fr.copy(d).addScaledVector(f.axis, -h);
      const r = radial.length();
      if (r > f.inner * 0.5 && r < f.outer) {
        const et = this._ft.crossVectors(f.axis, radial.divideScalar(r)).multiplyScalar(Math.sqrt(f.gm / r));
        out.x = (et.x - f.axis.x * h * 4 - p.vx) * f.grip;
        out.y = (et.y - f.axis.y * h * 4 - p.vy) * f.grip;
        out.z = (et.z - f.axis.z * h * 4 - p.vz) * f.grip;
      }
      if (r < f.inner && Math.abs(h) <= 0.5) out.kill = true;
    } else if (f.type === "push") {
      d.sub(f.pos);
      const along = d.dot(f.dir);
      const off = this._fr.copy(d).addScaledVector(f.dir, -along).length();
      if (along > -0.5 && along < f.length && off < f.radius) {
        const w = f.grip * (1 - off / f.radius);
        out.x = (f.dir.x * f.speed - p.vx) * w;
        out.y = (f.dir.y * f.speed - p.vy) * w;
        out.z = (f.dir.z * f.speed - p.vz) * w;
      }
    }
    return out;
  }

  /** Calls `f` for each debris particle (drawn as meshes by debris.ts). */
  eachDebris(f: (p: Readonly<Particle>, kind: Kind, c0: THREE.Color, c1: THREE.Color) => void): void {
    for (const p of this.particles) {
      const d = this.kinds[p.kind];
      if (d.kind.style === "debris") f(p, d.kind, d.c0, d.c1);
    }
  }

  /** Moves every particle on by `dt` seconds. */
  step(dt: number): void {
    if (dt <= 0) return;
    this.time += dt;
    const floor = this.floor;
    for (const p of this.particles) {
      const data = this.kinds[p.kind];
      const k = data.kind;
      p.age += dt;
      const t = Math.min(p.age / p.life, 1);
      let kill = false;
      let ax = 0, ay = k.buoyancy * (1 - 0.6 * t) - k.gravity, az = 0;
      if (k.curl !== 0) {
        const s = k.curl_scale, o = p.seed * 0.01;
        const c = curl3(p.x * s + o, p.y * s + this.time * 0.05 + o, p.z * s + o, this._c);
        ax += c[0] * k.curl;
        ay += c[1] * k.curl;
        az += c[2] * k.curl;
      }
      if (k.force_response !== 0) {
        for (const f of this.forces) {
          if (!f) continue;
          if (f.type === "attract") {
            const dx = p.x - f.pos.x, dy = p.y - f.pos.y, dz = p.z - f.pos.z, r2 = dx * dx + dy * dy + dz * dz;
            if (r2 < f.reach * f.reach) {
              const r = Math.sqrt(r2) || 1, s = (f.strength / (r2 + f.softening * f.softening)) * k.force_response;
              ax -= (dx / r) * s;
              ay -= (dy / r) * s;
              az -= (dz / r) * s;
              if (r2 < f.swallow * f.swallow) kill = true;
            }
          } else if (f.type === "wind") {
            const g = 1 + f.gust * Math.sin(this.time * 1.7 + p.x * 0.13 + p.y * 0.05 + p.z * 0.11) * Math.sin(this.time * 0.53 + p.x * 0.07);
            ax += (f.velocity.x * g - p.vx) * f.grip * k.force_response;
            ay += (f.velocity.y * g - p.vy) * f.grip * k.force_response;
            az += (f.velocity.z * g - p.vz) * f.grip * k.force_response;
          } else if (f.type === "shell") {
            const dx = p.x - f.pos.x, dy = p.y - f.pos.y, dz = p.z - f.pos.z, r = Math.sqrt(dx * dx + dy * dy + dz * dz) || 1e-3;
            const shell = (1 - Math.min(1, Math.abs(r - f.radius) / Math.max(f.width, 1e-3))) * f.strength * k.force_response;
            ax += (dx / r) * shell;
            ay += (dy / r) * shell;
            az += (dz / r) * shell;
          } else {
            const a = this.otherForce(f, p, kill);
            kill = a.kill;
            ax += a.x * k.force_response;
            ay += a.y * k.force_response;
            az += a.z * k.force_response;
          }
        }
      }
      const drag = Math.exp(-k.drag * dt);
      p.vx = (p.vx + ax * dt) * drag;
      p.vy = (p.vy + ay * dt) * drag;
      p.vz = (p.vz + az * dt) * drag;
      let ny = p.y + p.vy * dt;
      if (k.restitution >= 0) {
        const radius = Math.max(((k.size[0] + (k.size[1] - k.size[0]) * t) * p.sizeScale) / 2, 0.01);
        if (ny - floor < radius) {
          ny += radius - (ny - floor);
          if (p.vy < 0) {
            p.vx *= 1 - k.friction;
            p.vz *= 1 - k.friction;
            p.vy = -p.vy * k.restitution;
          }
          if (k.kill_on_collide) kill = true;
          if (data.morph !== null) {
            const m = this.kinds[data.morph].kind;
            p.kind = data.morph;
            p.age = 0;
            p.life = Math.max(m.life[0] + (m.life[1] - m.life[0]) * urand((p.seed * 3.7) >>> 0), 1e-3);
          }
        }
      }
      p.x += p.vx * dt;
      p.y = ny;
      p.z += p.vz * dt;
      if (kill) p.age = p.life;
    }
    this.particles = this.particles.filter((p) => p.age < p.life);
    this.ring = Math.min(this.ring, Math.max(this.particles.length - 1, 0));
  }

  private readonly _cam = new THREE.Vector3();
  private readonly _right = new THREE.Vector3();
  private readonly _up = new THREE.Vector3();
  private readonly _col = new THREE.Color();

  /** Fills the two meshes for this frame, as `camera` sees them. */
  /** The effect lights media puffs scatter (set by Elements). */
  effectLights: EffectLights | null = null;
  private readonly _sc = new THREE.Vector3();
  private readonly _sl = new THREE.Vector3();

  /** The effect lights' in-scatter at (x, y, z) towards the camera, in the original's units: its
   * spellLightScatter (g = 0.35), the brightest 8 lights. */
  private scatterAt(x: number, y: number, z: number, cam: THREE.Vector3, lights: { pos: THREE.Vector3; end: THREE.Vector3 | null; color: THREE.Color; intensity: number; range: number }[], gain: number): THREE.Vector3 {
    const out = this._sc.set(0, 0, 0);
    const g = 0.35, g2 = g * g;
    let vx = cam.x - x, vy = cam.y - y, vz = cam.z - z;
    const vl = Math.hypot(vx, vy, vz) || 1;
    vx /= vl; vy /= vl; vz /= vl;
    for (const L of lights) {
      const lp = this._sl.copy(L.pos);
      if (L.end) {
        const ax = L.end.x - L.pos.x, ay = L.end.y - L.pos.y, az = L.end.z - L.pos.z;
        const t = Math.min(1, Math.max(0, ((x - L.pos.x) * ax + (y - L.pos.y) * ay + (z - L.pos.z) * az) / Math.max(ax * ax + ay * ay + az * az, 1e-6)));
        lp.set(L.pos.x + ax * t, L.pos.y + ay * t, L.pos.z + az * t);
      }
      const dx = lp.x - x, dy = lp.y - y, dz = lp.z - z, d = Math.hypot(dx, dy, dz);
      let q = d / L.range;
      q *= q;
      q *= q;
      const w = Math.min(1, Math.max(0, 1 - q));
      const fall = (w * w) / (d * d + 1);
      if (fall <= 0) continue;
      const mu = -(dx * vx + dy * vy + dz * vz) / Math.max(d, 1e-4);
      const phase = (1 - g2) / Math.pow(Math.max(1 + g2 - 2 * g * mu, 1e-4), 1.5);
      const k = L.intensity * gain * fall * phase;
      out.x += L.color.r * k;
      out.y += L.color.g * k;
      out.z += L.color.b * k;
    }
    return out;
  }

  draw(camera: THREE.PerspectiveCamera, resolutionY: number, scene: THREE.Scene): void {
    const effectLights = this.effectLights ? this.effectLights.active().sort((a, b) => b.intensity - a.intensity).slice(0, 8) : [];
    const lightGain = this.effectLights?.gain ?? 1;
    camera.updateMatrixWorld();
    const cam = this._cam.setFromMatrixPosition(camera.matrixWorld);
    this._right.setFromMatrixColumn(camera.matrixWorld, 0);
    this._up.setFromMatrixColumn(camera.matrixWorld, 1);
    const pxPerUnit = (0.5 * resolutionY) / Math.tan(THREE.MathUtils.degToRad(camera.fov) / 2);
    sceneLight(scene, this.sunDir.value, this.sunColor.value, this.ambient.value);
    const fill = (mesh: THREE.Mesh, media: boolean) => {
      const g = mesh.geometry;
      const pos = g.getAttribute("position") as THREE.BufferAttribute;
      const uvs = g.getAttribute("uv") as THREE.BufferAttribute;
      const col = g.getAttribute("fxColor") as THREE.BufferAttribute;
      const dat = g.getAttribute("fxData") as THREE.BufferAttribute;
      const P = pos.array as Float32Array, U = uvs.array as Float32Array, C = col.array as Float32Array, D = dat.array as Float32Array;
      const smk = g.getAttribute("fxSmoke") as THREE.BufferAttribute | undefined;
      const S = (smk?.array as Float32Array | undefined) ?? new Float32Array(8);
      const scA = g.getAttribute("fxScatter") as THREE.BufferAttribute | undefined;
      const SC = (scA?.array as Float32Array | undefined) ?? new Float32Array(12);
      const nzA = g.getAttribute("fxNoise") as THREE.BufferAttribute | undefined;
      const NZ = (nzA?.array as Float32Array | undefined) ?? new Float32Array(12);
      let n = 0;
      for (const p of this.particles) {
        if (n >= MAX_DRAWN) break;
        const data = this.kinds[p.kind];
        const k = data.kind;
        if (k.style === "debris" || (k.style === "media") !== media) continue;
        const t = Math.min(Math.max(p.age / p.life, 0), 1);
        const size = (k.size[0] + (k.size[1] - k.size[0]) * Math.pow(t, k.size_pow)) * p.sizeScale;
        const fade = smooth(0, Math.max(k.fade_in, 1e-3), t) * (1 - smooth(1 - Math.max(k.fade_out, 1e-3), 1, t));
        let alpha = (k.alpha[0] + (k.alpha[1] - k.alpha[0]) * t) * fade;
        if (k.flicker > 0) {
          const ph = p.age * 40 + p.seed;
          alpha *= 1 - k.flicker * (0.5 + 0.5 * Math.sin(ph) * Math.sin(ph * 0.37 + 1.3));
        }
        const c = this._col;
        if (k.temp) {
          const T = k.temp[0] + (k.temp[1] - k.temp[0]) * t;
          blackbodyRGB(T, c).multiplyScalar(Math.pow(T / Math.max(k.temp[0], 1), 3));
        } else c.copy(data.c0).lerp(data.c1, t);
        const smokeK = k.absorbing ? 1 : k.to_smoke_at > 0 ? smooth(k.to_smoke_at, Math.min(k.to_smoke_at + 0.25, 1), t) : 0;
        const emissive = k.absorbing ? 0 : k.emissive * (1 - smokeK);
        const dist = Math.max(cam.distanceTo(this._p.set(p.x, p.y, p.z)), 0.05);
        const pxWorld = dist / pxPerUnit;
        const o = n * 4;
        if (!media) {
          // A streak from the head back along the motion, never thinner than 1.5 pixels.
          const w = Math.max(size, 1.5 * pxWorld), aa = size / w;
          const tx = -p.vx * k.stretch, ty = -p.vy * k.stretch, tz = -p.vz * k.stretch;
          const len = Math.hypot(tx, ty, tz);
          const dir = len > 1e-5 ? this._d.set(tx / len, ty / len, tz / len) : this._d.copy(this._right);
          const side = this._r.crossVectors(dir, this._j.set(p.x - cam.x, p.y - cam.y, p.z - cam.z)).normalize();
          if (side.lengthSq() < 1e-8) side.copy(this._up);
          const h = w / 2;
          const corners: [number, number][] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
          for (let i = 0; i < 4; i++) {
            const [cx, cy] = corners[i];
            const along = (cx + 1) / 2;
            const bx = p.x + tx * along + dir.x * cx * h + side.x * cy * h;
            const by = p.y + ty * along + dir.y * cx * h + side.y * cy * h;
            const bz = p.z + tz * along + dir.z * cx * h + side.z * cy * h;
            P.set([bx, by, bz], (o + i) * 3);
            U.set([(cx + 1) / 2, (cy + 1) / 2], (o + i) * 2);
          }
          // Sparks right at the lens fade out instead of filling the frame (as the engine's). Built in
          // world space, a streak crossing the camera is clipped by the near plane on its own.
          const near = Math.min(Math.max((dist - 0.25) / 0.5, 0), 1);
          const energy = emissive * alpha * aa * ((2 * w) / (len + 2 * w)) * near * near * (3 - 2 * near);
          for (let i = 0; i < 4; i++) {
            C.set([c.r * energy, c.g * energy, c.b * energy, 1], (o + i) * 4);
            D.set([len / (len + w), 0, 0, 0], (o + i) * 4);
          }
        } else {
          const r = Math.max(size / 2, pxWorld);
          const sc = effectLights.length && k.light_response > 0 ? this.scatterAt(p.x, p.y, p.z, cam, effectLights, lightGain * k.light_response) : this._sc.set(0, 0, 0);
          const corners: [number, number][] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
          for (let i = 0; i < 4; i++) {
            const [cx, cy] = corners[i];
            P.set([p.x + (this._right.x * cx + this._up.x * cy) * r, p.y + (this._right.y * cx + this._up.y * cy) * r, p.z + (this._right.z * cx + this._up.z * cy) * r], (o + i) * 3);
            U.set([(cx + 1) / 2, (cy + 1) / 2], (o + i) * 2);
            C.set([c.r, c.g, c.b, alpha], (o + i) * 4);
            D.set([emissive, k.density * r, k.erosion * t, k.light_response], (o + i) * 4);
            S.set([k.emissive > 0 && !k.absorbing ? Math.max(smokeK, 1e-4) : 0, k.smoke_albedo], (o + i) * 2);
            SC.set([sc.x, sc.y, sc.z], (o + i) * 3);
            const sd = (p.seed * 0.618) % 1;
            NZ.set([p.x * 0.35 + sd, p.y * 0.35 + sd, p.z * 0.35 + sd], (o + i) * 3);
          }
        }
        n++;
      }
      for (const list of this.external.values()) {
        for (const e of list) {
          if (n >= MAX_DRAWN || e.media !== media) continue;
          const dist = Math.max(cam.distanceTo(this._p.set(e.x, e.y, e.z)), 0.05);
          const pxWorld = dist / pxPerUnit;
          const o = n * 4;
          const corners: [number, number][] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
          if (!media) {
            const w = Math.max(e.size, 1.5 * pxWorld), aa = e.size / w;
            const len = Math.hypot(e.tx, e.ty, e.tz);
            const dir = len > 1e-5 ? this._d.set(e.tx / len, e.ty / len, e.tz / len) : this._d.copy(this._right);
            const side = this._r.crossVectors(dir, this._j.set(e.x - cam.x, e.y - cam.y, e.z - cam.z)).normalize();
            if (side.lengthSq() < 1e-8) side.copy(this._up);
            const h = w / 2;
            for (let i = 0; i < 4; i++) {
              const [cx, cy] = corners[i];
              const along = (cx + 1) / 2;
              P.set([e.x + e.tx * along + dir.x * cx * h + side.x * cy * h, e.y + e.ty * along + dir.y * cx * h + side.y * cy * h, e.z + e.tz * along + dir.z * cx * h + side.z * cy * h], (o + i) * 3);
              U.set([(cx + 1) / 2, (cy + 1) / 2], (o + i) * 2);
            }
            const near = Math.min(Math.max((dist - 0.25) / 0.5, 0), 1);
            const energy = e.emissive * e.alpha * aa * ((2 * w) / (len + 2 * w)) * near * near * (3 - 2 * near);
            for (let i = 0; i < 4; i++) {
              C.set([e.r * energy, e.g * energy, e.b * energy, 1], (o + i) * 4);
              D.set([len / (len + w), 0, 0, 0], (o + i) * 4);
            }
          } else {
            const r = Math.max(e.size / 2, pxWorld);
            for (let i = 0; i < 4; i++) {
              const [cx, cy] = corners[i];
              P.set([e.x + (this._right.x * cx + this._up.x * cy) * r, e.y + (this._right.y * cx + this._up.y * cy) * r, e.z + (this._right.z * cx + this._up.z * cy) * r], (o + i) * 3);
              U.set([(cx + 1) / 2, (cy + 1) / 2], (o + i) * 2);
              C.set([e.r, e.g, e.b, e.alpha], (o + i) * 4);
              D.set([e.emissive, e.density * r, e.erosion, e.lightResponse], (o + i) * 4);
              S.set([0, 0], (o + i) * 2);
              NZ.set([e.x * 0.35, e.y * 0.35, e.z * 0.35], (o + i) * 3);
              SC.set([0, 0, 0], (o + i) * 3);
            }
          }
          n++;
        }
      }
      g.setDrawRange(0, n * 6);
      pos.needsUpdate = uvs.needsUpdate = col.needsUpdate = dat.needsUpdate = true;
      if (smk) smk.needsUpdate = true;
      if (nzA) nzA.needsUpdate = true;
      if (scA) scA.needsUpdate = true;
    };
    fill(this.glow, false);
    fill(this.media, true);
  }
}
