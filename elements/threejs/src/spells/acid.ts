// Acid: Toxic Bloom and Corrosion Cloud, after Ultra Elements' acid.js - the three.js twin of the
// Z3D engine's spells/acid.rs (the same spell file). Toxic Bloom: a lobbed blob of glowing acid (a
// metaball blob) splashes onto the target; the liquid stands on the floor (the ground field's acid,
// a refracting pool with veins and froth), froth domes pop into spits and vapour. Corrosion Cloud:
// the blob bursts into a dense pale gas (the gas-grid fluid's soot channel) that slumps and runs
// along the floor, raining acid; without a free fluid, a raymarched cloud.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { type Expr } from "../fx";
import type { Metaball } from "../metaballs";
import { Emitter } from "../pool";
import { fresnel, premultipliedBlend, sceneColor } from "../scene";
import { colour, number, type CastCtx, type Fx, type Phase, type Spell, type SpellFile } from "../spell";
import type { Table } from "../toml";
import type { Volume } from "../volumes";
import type { FluidDomain } from "../fluid";

// TSL untyped: its types fight mixed float/vector maths (see fx.ts `Expr`).
const {attribute, cameraPosition, cameraViewMatrix, clamp, cos, dot, exp, float, Fn, fract, floor, max, mix, normalize, positionWorld, pow, screenUV,
  sin, smoothstep, sqrt, texture, uniform, vec2, vec3, vec4} = TSL as Expr;

const N_BUB = 768;
const POP = 0.08;
const SURF = 0.011;
const MAX_POOLS = 3;
const TAU = Math.PI * 2;

const clamp01 = (x: number) => (x < 0 ? 0 : x > 1 ? 1 : x);
const sstep = (a: number, b: number, x: number) => {
  const t = clamp01((x - a) / (b - a));
  return t * t * (3 - 2 * t);
};

interface Look {
  size: number; speed: number; glow: number; drips: number; fog: number; bubbles: number; iridescence: number; corrosion: number; cloudTime: number;
  color: THREE.Color; fogColor: THREE.Color; cloudColor: THREE.Color; key: string;
}
function look(s: Table): Look {
  return {
    size: number(s, "size", 1), speed: number(s, "speed", 10), glow: number(s, "glow", 1), drips: number(s, "drips", 1), fog: number(s, "fog", 1),
    bubbles: number(s, "bubbles", 1), iridescence: number(s, "iridescence", 0.35), corrosion: number(s, "corrosion", 1), cloudTime: number(s, "cloud_time", 8),
    color: colour(s, "color", "#7cff2a"), fogColor: colour(s, "fog_color", "#bfd895"), cloudColor: colour(s, "cloud_color", "#bfe08a"),
    key: `${s.color}${s.fog_color}`,
  };
}

class Emitters {
  constructor(
    public drip: Emitter, public splash: Emitter, public rain: Emitter, public run: Emitter, public sizzle: Emitter, public spit: Emitter,
    public pop: Emitter, public mote: Emitter, public fog: Emitter, public miasma: Emitter, public vapor: Emitter, public steam: Emitter,
    public puff: Emitter, public cloud: Emitter, public sink: Emitter, public glow: Emitter,
  ) {}
  clone(): Emitters {
    const c = (e: Emitter) => Object.assign(Object.create(Object.getPrototypeOf(e)), e, { pos: e.pos.clone(), vel: e.vel.clone() }) as Emitter;
    return new Emitters(c(this.drip), c(this.splash), c(this.rain), c(this.run), c(this.sizzle), c(this.spit), c(this.pop), c(this.mote), c(this.fog), c(this.miasma), c(this.vapor), c(this.steam), c(this.puff), c(this.cloud), c(this.sink), c(this.glow));
  }
}

export class Cast {
  e: Emitters | null = null;
  orb: Metaball | null = null;
  light: number | null = null;
  vortex: number | null = null;
  cloud: Volume | null = null;
  gas: FluidDomain | null = null;
  pool: number | null = null;
  blob = new Float32Array(64);
  splashT = -1;
  splashFall = true;
  nextSplat = 0;
  froth = 0;
  flash = 0;
}

interface PoolSlot {
  mesh: THREE.Mesh;
  a: Expr; b: Expr; glow: Expr; hot: Expr; absorb: Expr; rect: Expr; contact: Expr;
  busy: boolean;
}

/** The froth domes: sphere impostors on the liquid (analytic motion on the game's clock). */
function frothMesh(fx: Fx, tint: Expr, hot: Expr, iri: Expr): { mesh: THREE.Mesh; a0: THREE.BufferAttribute; a1: THREE.BufferAttribute; a2: THREE.BufferAttribute } {
  const g = new THREE.BufferGeometry();
  const corner = new Float32Array(N_BUB * 4 * 3);
  const idx: number[] = [];
  for (let i = 0; i < N_BUB; i++) {
    [[-1, -1], [1, -1], [1, 1], [-1, 1]].forEach(([x, y], k) => corner.set([x, y, 0], (i * 4 + k) * 3));
    const o = i * 4;
    idx.push(o, o + 1, o + 2, o, o + 2, o + 3);
  }
  g.setAttribute("position", new THREE.BufferAttribute(corner, 3));
  g.setIndex(idx);
  const mk = (name: string) => {
    const a = new THREE.BufferAttribute(new Float32Array(N_BUB * 16), 4);
    a.setUsage(THREE.DynamicDrawUsage);
    g.setAttribute(name, a);
    return a;
  };
  const a0 = mk("aB0"), a1 = mk("aB1"), a2 = mk("aB2");
  const sh = fx.shared;
  const b0 = attribute("aB0", "vec4"), b1 = attribute("aB1", "vec4"), b2 = attribute("aB2", "vec4");
  const cornerXY = attribute("position", "vec3").xy;
  const tau = sh.time.sub(b0.w), life = b1.y;
  const k = clamp(tau.div(max(life, 1e-3)), 0, 1);
  const ph = b1.w.mul(TAU);
  const live = tau.greaterThanEqual(0).and(tau.lessThanEqual(life.add(POP))).and(life.greaterThan(0));
  const c = b0.xyz.add(vec3(b2.x.mul(tau).add(b2.z.mul(sin(b2.w.mul(tau).add(ph)))), 0, b2.y.mul(tau).add(b2.z.mul(cos(b2.w.mul(0.83).mul(tau).add(b1.w.mul(11)))))));
  const r = b1.x.mul(float(0.4).add(sqrt(k.mul(3).min(1)).mul(0.6)));
  const centre = c.add(vec3(0, r.mul(mix(-0.9, -0.3, smoothstep(0, 0.3, k))), 0));
  const pop = clamp(tau.sub(life).div(POP), 0, 1);
  const ext = pop.mul(1.3).add(1).mul(1.08);
  const right = vec3(cameraViewMatrix.element(0).x, cameraViewMatrix.element(1).x, cameraViewMatrix.element(2).x);
  const up = vec3(cameraViewMatrix.element(0).y, cameraViewMatrix.element(1).y, cameraViewMatrix.element(2).y);
  const m = new THREE.MeshBasicNodeMaterial();
  m.positionNode = live.select(centre.add(right.mul(cornerXY.x).add(up.mul(cornerXY.y)).mul(r).mul(ext)), vec3(0, -1000, 0));
  m.colorNode = Fn(() => {
    const uv = cornerXY.mul(ext);
    const r2 = dot(uv, uv);
    // the burst: a ring of fine spray off the rim
    const x = sqrt(r2).sub(pop.mul(1.2).add(1)).div(0.16);
    const ring = exp(x.mul(x).negate()).mul(float(1).sub(pop));
    const spray = vec4(sh.emit(hot.mul(ring).mul(0.5)), 0);
    // the dome: a thin film, white while thick, interference colours as it drains
    const z = sqrt(max(float(1).sub(r2), 0));
    const toCam = normalize(cameraPosition.sub(centre));
    const n = normalize(right.mul(uv.x).add(up.mul(uv.y)).add(toCam.mul(z)));
    const nov = clamp(dot(n, toCam), 0, 1);
    const sw = sh.noise3(n.mul(0.23).add(vec3(b1.w.mul(7.1), sh.time.mul(0.045).add(b1.w), b1.w.mul(3.7))));
    const thick = mix(2400, 30, k.mul(k).mul(k)).mul(mix(1.4, 0.5, n.y.mul(0.5).add(0.5))).mul(sw.mul(1.2).add(0.4));
    const hue = vec3(cos(thick.mul(0.0105)), cos(thick.mul(0.0118).add(2.1)), cos(thick.mul(0.0142).add(4.2))).mul(0.5).add(0.5);
    const R = mix(vec3(0.5), hue, iri).mul(fresnel(nov, 0.05).mul(0.8).add(0.2));
    const rf = normalize(n.mul(dot(n, toCam).mul(2)).sub(toCam));
    const env = vec3(0.35).add(vec3(0.6).mul(clamp(rf.y.mul(0.5).add(0.5), 0, 1))).add(tint.mul(float(1).sub(smoothstep(-0.5, 0.15, rf.y))));
    const rim = pow(float(1).sub(nov), 2);
    const above = smoothstep(b0.y.sub(0.002), b0.y.add(0.002), positionWorld.y);
    const a = clamp(R.x.add(R.y).add(R.z).div(3).add(0.06).add(rim.mul(0.4)), 0, 0.85).mul(above).mul(float(1).sub(smoothstep(0.92, 1, r2)));
    const dome = vec4(sh.emit(env.mul(R).add(tint.mul(rim.mul(1.1).add(0.2)))).mul(a), a);
    return pop.greaterThan(0).select(spray, r2.lessThan(1).select(dome, vec4(0)));
  })();
  premultipliedBlend(m);
  m.side = THREE.DoubleSide;
  m.lights = false;
  m.fog = false;
  const mesh = new THREE.Mesh(g, m);
  mesh.frustumCulled = false;
  mesh.visible = false;
  mesh.renderOrder = 6;
  mesh.name = "Acid froth";
  return { mesh, a0, a1, a2 };
}

/** The standing liquid: a pool where the ground field holds acid. */
function poolMesh(fx: Fx, i: number): PoolSlot {
  const sh = fx.shared;
  const a = uniform(new THREE.Vector4()), b = uniform(new THREE.Vector4());
  const glow = uniform(new THREE.Vector3()), hot = uniform(new THREE.Vector3()), absorb = uniform(new THREE.Vector3());
  const rect = uniform(new THREE.Vector4(-20, -20, 40, 1 / 40));
  const contact = uniform(new THREE.Vector4());
  const m = new THREE.MeshBasicNodeMaterial();
  m.colorNode = Fn(() => {
    const xz = positionWorld.xz;
    const n = float(fx.ground.resolution);
    const fieldUv = xz.sub(rect.xy).mul(rect.w);
    const cl = clamp(fieldUv, float(0.5).div(n), float(1).sub(float(0.5).div(n)));
    const ac = texture(fx.ground.texture, vec2(cl.x, cl.y.mul(0.5).add(0.5))).y.min(1.6);
    const sd = vec2(b.w, b.w.mul(1.7));
    const big = sh.noise3(vec3(xz.mul(0.19).add(sd), 0.3));
    const fine = sh.noise3(vec3(xz.mul(0.8).add(sd.yx), 0.7));
    const rad = xz.sub(a.xy).length().div(a.z);
    const h = ac.mul(1.3).mul(a.w).sub(0.45).add(big.sub(0.5).mul(1.1)).add(fine.sub(0.5).mul(0.15)).sub(smoothstep(0.7, 1, rad).mul(2));
    const depth = float(0.004).add(smoothstep(0, 0.5, h).mul(0.016));
    const cov = smoothstep(-0.02, 0.02, h);
    const etch = smoothstep(-0.5, -0.03, h).mul(smoothstep(0.03, 0.15, ac)).mul(b.z.min(1));
    const under = sceneColor(screenUV);
    const damp = etch.mul(smoothstep(-0.55, -0.05, h.add(big.sub(0.5).mul(0.3))));
    const v = normalize(cameraPosition.sub(positionWorld));
    const etched = under.mul(mix(vec3(1), vec3(0.5, 0.45, 0.36), damp));
    // the liquid: the stone through a murky body, drifting luminous veins, froth where it reacts
    const react = b.x;
    const near = xz.sub(contact.xy).length();
    const boil = clamp(float(1).sub(smoothstep(0.3, 0.7, near)).mul(contact.w).mul(1.3).add(smoothstep(0.5, 1.2, ac).mul(0.3)).sub(0.1), 0, 1).mul(react);
    const nov = clamp(v.y, 0.001, 1);
    const F = fresnel(nov, 0.025);
    const path = depth.mul(float(1).div(max(nov, 0.2)).add(1));
    const T = exp(absorb.add(50).negate().mul(path));
    const body = under.mul(T).add(sh.emit(vec3(0.06, 0.075, 0.025).mul(0.5)).mul(float(1).sub(T)));
    const sw = sh.noise3(vec3(xz.mul(0.45).add(sd), sh.time.mul(0.035))).mul(0.6).add(sh.noise3(vec3(xz.mul(1.3).add(sd.yx), sh.time.mul(0.06).add(0.5))).mul(0.4));
    const vein = smoothstep(0.3, 0.8, sw);
    const deep = float(1).sub(exp(depth.mul(-110)));
    const own = mix(glow, hot, boil.mul(0.5).add(0.2)).mul(deep).mul(vein.mul(vein).mul(0.85).add(0.15)).mul(react.mul(0.6).add(0.4).add(boil.mul(0.8))).mul(0.7);
    const sky = vec3(0.5, 0.55, 0.6);
    const liq = mix(body, sh.emit(sky), F).add(sh.emit(own)).toVar();
    // froth: a jittered grid of swelling, popping bubbles where it boils
    const cell = float(0.034);
    const gq = xz.div(cell);
    const ci = floor(gq);
    const hh = fract(sin(vec3(dot(ci, vec2(127.1, 311.7)), dot(ci, vec2(269.5, 183.3)), dot(ci, vec2(419.2, 371.9)))).mul(43758.5453));
    const lifeB = fract(hh.x.mul(7.31).add(sh.time.mul(0.8).mul(hh.y.add(0.5))));
    const o = gq.sub(ci).sub(0.5).sub(hh.yx.sub(0.5).mul(0.6));
    const dB = o.length().div(max(hh.y.mul(0.45).add(0.3).mul(sqrt(lifeB)), 1e-3));
    const foamW = clamp(boil.mul(1.3), 0, 1);
    const fc = float(1).sub(smoothstep(0.8, 1, dB)).mul(hh.z.lessThan(foamW.mul(0.6)).select(1, 0)).max(foamW.mul(0.3));
    const milk = sh.emit(vec3(0.6, 0.64, 0.48).mul(0.5)).add(sh.emit(hot.mul(boil.mul(0.4).add(0.15))));
    liq.assign(mix(liq, mix(liq.mul(0.9), milk, 0.45), fc));
    const col = mix(etched, liq, cov);
    const alpha = max(etch.mul(0.92), cov);
    return vec4(col.mul(alpha), alpha);
  })();
  premultipliedBlend(m);
  m.lights = false;
  m.fog = false;
  m.depthWrite = false;
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(2, 2).rotateX(-Math.PI / 2), m);
  mesh.visible = false;
  mesh.renderOrder = 2;
  mesh.name = `Acid pool ${i}`;
  fx.scene.add(mesh);
  return { mesh, a, b, glow, hot, absorb, rect, contact, busy: false };
}

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const P = fx.pool;
  const kind = (n: string) => P.kind(`acid.${n}`) ?? 0;
  const em = (k: string, shape: "sphere" | "shell" | "disk" | "ring" | "line" | "cone", radius: number, spread: number, radial = 0) => new Emitter(kind(k), shape, radius, spread, radial);
  const vapor = em("fume", "sphere", 0.25, 0.4);
  vapor.sizeScale = 0.7;
  vapor.lifeScale = 0.6;
  const puff = em("fume", "sphere", 0.02, 0.15);
  puff.sizeScale = 0.35;
  puff.lifeScale = 0.6;
  const cloudE = em("fog", "sphere", 2.2, 0.3);
  cloudE.lifeScale = 0.6;
  const base = new Emitters(
    em("drip", "sphere", 0.22, 0.3), em("drip", "sphere", 0.3, 1.5, 3.2), em("drip", "disk", 2, 0.15), em("drip", "ring", 0.3, 0.05),
    em("sizzle", "disk", 1.6, 1.2), em("sizzle", "ring", 0.36, 0.9), em("sizzle", "sphere", 0.02, 0.7), em("bead", "shell", 1.1, 0.15, -2.2),
    em("fog", "disk", 0.6, 0.6, 3.6), em("miasma", "disk", 0.8, 0.5, 2.4), vapor, em("fume", "ring", 0.32, 0.25), puff, cloudE,
    em("fog", "disk", 1.8, 0.3), em("miasma", "sphere", 1.6, 0.3),
  );
  const popE = base.pop.clone(), puffE = base.puff.clone();

  const tint = uniform(new THREE.Vector3()), hotU = uniform(new THREE.Vector3()), iri = uniform(0.35);
  const froth = frothMesh(fx, tint, hotU, iri);
  fx.scene.add(froth.mesh);
  const B0 = froth.a0.array as Float32Array, B1 = froth.a1.array as Float32Array, B2 = froth.a2.array as Float32Array;
  let ring = 0, until = -1, dirty = false, last = -1;
  const pools: PoolSlot[] = [];
  const glowLin = new THREE.Color(), hotLin = new THREE.Color();
  let synced = "";

  const clouds: Volume[] = [];
  type CloudU = { c: Expr; shape: Expr; glow: Expr; alb: Expr; scale: Expr };
  const cloudOf = new Map<Volume, CloudU>();
  for (let i = 0; i < 2; i++) {
    const u = { c: uniform(new THREE.Vector4()), shape: uniform(new THREE.Vector4()), glow: uniform(new THREE.Vector3()), alb: uniform(new THREE.Vector3()), scale: uniform(new THREE.Vector3(1, 1, 1)) };
    const sh = fx.shared;
    const v = fx.volumes.add({
      shape: "sphere",
      maxSteps: 12,
      sample: (_pw: Expr, pl: Expr) => {
        const age = u.c.y, rr = pl.xz.length(), slump = u.shape.x;
        const ang = age.mul(float(1).sub(rr).mul(0.2).add(0.12)), ca = cos(ang), sa = sin(ang);
        const q = vec3(ca.mul(pl.x).sub(sa.mul(pl.z)), pl.y, sa.mul(pl.x).add(ca.mul(pl.z))).mul(u.scale).add(vec3(0, age.mul(0.16), 0)).mul(0.3).add(u.c.w);
        const nc = sh.noise3v(q), nv = sh.noise3v(q.mul(2.3).add(vec3(0.37, age.mul(0.02), 0)));
        const n = nc.r.mul(0.7).add(nv.r.mul(0.3));
        const ky = pl.y.greaterThan(0).select(slump.mul(0.45).add(1.15), float(0.9).sub(slump.mul(0.15)));
        const body = float(1).sub(pl.mul(vec3(1, ky, 1)).length());
        const lobes = float(1).sub(smoothstep(-0.6, 0.1, pl.y)).mul(nc.g.sub(0.5)).mul(0.9);
        const d = body.add(n.sub(0.5).mul(1.2)).add(nv.g.sub(0.5).mul(0.35)).add(lobes);
        const sigma = smoothstep(0, 0.3, d).mul(1.5).mul(u.c.z).mul(float(1).sub(smoothstep(0.55, 1, pl.length())));
        const core = smoothstep(0.12, 0.7, d), pocket = smoothstep(0.52, 0.85, nv.r).mul(4), pulse = sin(age.mul(1.7).add(n.mul(11))).mul(0.4).add(0.6);
        return { sigma, albedo: u.alb, emission: u.glow.mul(u.c.x).mul(core.mul(core).mul(pocket.mul(0.2).add(0.01)).mul(pulse)).mul(sigma) };
      },
    });
    v.g = 0.35;
    v.ambient = 1.1;
    v.sun = 1;
    v.visible = false;
    clouds.push(v);
    cloudOf.set(v, u);
  }

  function syncColors(p: Look): void {
    glowLin.copy(p.color);
    hotLin.copy(glowLin).lerp(new THREE.Color(1, 1, 0.72), 0.45);
    if (synced === p.key) return;
    synced = p.key;
    const w = new THREE.Color(1, 1, 1), g = glowLin, f = p.fogColor;
    P.setColors(kind("drip"), g.clone().lerp(w, 0.3), g.clone().multiplyScalar(0.3));
    P.setColors(kind("sizzle"), g.clone().lerp(w, 0.7), g.clone());
    P.setColors(kind("bead"), g.clone().lerp(w, 0.7), g.clone());
    const mi = f.clone().lerp(g, 0.2);
    P.setColors(kind("miasma"), mi, mi.clone().multiplyScalar(0.55));
    P.setColors(kind("fog"), f.clone(), f.clone().multiplyScalar(0.6));
    P.setColors(kind("fume"), f.clone().lerp(w, 0.7), f.clone().lerp(w, 0.25).multiplyScalar(0.85));
  }

  function spawnBubble(x: number, z: number, r: number, life: number, delay: number, drift: number): void {
    const i = ring++ % N_BUB, a = fx.rand() * TAU, now = fx.shared.time.value as number;
    const o = i * 16;
    for (let k = 0; k < 4; k++) {
      B0.set([x, SURF, z, now + delay], o + k * 4);
      B1.set([r, life, 0, 0], o + k * 4);
      B2.set([Math.cos(a) * drift, Math.sin(a) * drift, 0, 0], o + k * 4);
    }
    const seed = fx.rand(), amp = r * (0.1 + 0.3 * fx.rand()), w = 2 + 4 * fx.rand();
    for (let k = 0; k < 4; k++) {
      B1[o + k * 4 + 3] = seed;
      B2[o + k * 4 + 2] = amp;
      B2[o + k * 4 + 3] = w;
    }
    until = Math.max(until, now + delay + life + POP);
    dirty = true;
  }
  function frothAt(x: number, z: number, spread: number, n: number, big: number, delay: number): void {
    n = Math.floor(n + fx.rand());
    for (let k = 0; k < n; k++) {
      const a = fx.rand() * TAU, d = Math.sqrt(fx.rand()) * spread, u = fx.rand();
      const boil = fx.rand() < big;
      const r = boil ? 0.02 + 0.035 * fx.rand() : 0.004 + 0.016 * u * u;
      const life = boil ? 0.25 + 0.4 * fx.rand() : 0.4 + 1.5 * fx.rand();
      spawnBubble(x + Math.cos(a) * d, z + Math.sin(a) * d, r, life, delay * fx.rand(), 0.005 + 0.025 * fx.rand());
    }
  }
  function tick(p: Look): void {
    const now = fx.shared.time.value as number;
    if (last === now) return;
    const prev = last < 0 || last > now ? now : last;
    last = now;
    if (until < now - 0.5) {
      froth.mesh.visible = false;
      return;
    }
    froth.mesh.visible = true;
    (tint.value as THREE.Vector3).set(glowLin.r, glowLin.g, glowLin.b).multiplyScalar(0.35 * p.glow);
    (hotU.value as THREE.Vector3).set(hotLin.r, hotLin.g, hotLin.b).multiplyScalar(p.glow);
    iri.value = p.iridescence;
    if (dirty) {
      froth.a0.needsUpdate = froth.a1.needsUpdate = froth.a2.needsUpdate = true;
      dirty = false;
    }
    let pops = 0;
    for (let i = 0; i < N_BUB && pops < 4; i++) {
      const o = i * 16, life = B1[o + 1], born = B0[o + 3], tau = now - born;
      if (life <= 0 || tau < life || prev - born >= life) continue;
      const r = B1[o];
      if (r < 0.006 && fx.rand() < 0.7) continue;
      const ph = B1[o + 3] * TAU;
      popE.pos.set(B0[o] + B2[o] * life + B2[o + 2] * Math.sin(B2[o + 3] * life + ph), B0[o + 1], B0[o + 2] + B2[o + 1] * life + B2[o + 2] * Math.cos(B2[o + 3] * 0.83 * life + B1[o + 3] * 11));
      popE.radius = r;
      popE.vel.set(0, 0.8 + 30 * r, 0);
      P.burst(popE, 1 + r * 140);
      if (r > 0.014) {
        puffE.pos.copy(popE.pos);
        puffE.sizeScale = 0.25 + 6 * r;
        P.burst(puffE, 1);
      }
      pops++;
    }
  }

  function poolAcquire(x: number, z: number, R: number, seed: number): number | null {
    if (!pools.length) for (let i = 0; i < MAX_POOLS; i++) pools.push(poolMesh(fx, i));
    const i = pools.findIndex((p) => !p.busy);
    if (i < 0) return null;
    const pl = pools[i];
    pl.busy = true;
    pl.mesh.visible = true;
    pl.mesh.position.set(x, 0.005, z);
    pl.mesh.scale.set(R, 1, R);
    (pl.a.value as THREE.Vector4).set(x, z, R, 0);
    (pl.b.value as THREE.Vector4).set(0, 0, 0, (seed % 97) * 0.0731);
    return i;
  }
  function poolStyle(i: number, p: Look, liquid: number, react: number, f: Fx): void {
    const pl = pools[i];
    (pl.a.value as THREE.Vector4).w = liquid;
    (pl.b.value as THREE.Vector4).x = react;
    (pl.b.value as THREE.Vector4).z = p.corrosion;
    (pl.glow.value as THREE.Vector3).set(glowLin.r, glowLin.g, glowLin.b).multiplyScalar(1.1 * p.glow);
    (pl.hot.value as THREE.Vector3).set(hotLin.r, hotLin.g, hotLin.b).multiplyScalar(1.4 * p.glow);
    const ab = (c: number) => 6 + 30 * Math.max(1 - c, 0) ** 1.5;
    (pl.absorb.value as THREE.Vector3).set(ab(glowLin.r), ab(glowLin.g), ab(glowLin.b));
    (pl.rect.value as THREE.Vector4).copy(f.ground.rect());
    const t = f.targets[0];
    (pl.contact.value as THREE.Vector4).set(t ? t.pos.x : 0, t ? t.pos.z : 0, 0.35, t ? 1 : 0);
  }
  function poolRelease(i: number | null): void {
    if (i === null) return;
    pools[i].busy = false;
    pools[i].mesh.visible = false;
  }

  const splat = (x: number, z: number, radius: number, acid: number, pattern: "noise" | "radial", seed: number) => fx.ground.splat({ x, z, radius, acid, pattern, seed });

  // --- the blob ---
  function blobStyle(h: Metaball | null, p: Look): void {
    if (!h) return;
    const g = glowLin;
    h.emission.set(g.r, g.g, g.b).lerp(new THREE.Vector3(hotLin.r, hotLin.g, hotLin.b), 0.3).multiplyScalar(4.5 * p.glow);
    h.scatterColor.set(g.r, g.g, g.b).multiplyScalar(0.05);
    const a = (c: number) => 2.5 + 25 * Math.max(1 - c, 0) ** 2;
    h.absorption.set(a(g.r), a(g.g), a(g.b));
    h.wobble = 0.03;
    h.turbidity = 14;
    h.bubbles = 0.5;
  }
  const _a = new THREE.Vector3();
  function blobShape(h: Metaball | null, pos: THREE.Vector3, R: number, t: number, vel: THREE.Vector3 | null, spiral: number): void {
    if (!h) return;
    h.set(0, pos.x, pos.y, pos.z, R * 0.3 * (1 + 0.07 * Math.sin(t * 7.3)));
    for (let i = 1; i <= 4; i++) {
      const a = t * (1.9 + i * 0.37) + i * 2.4, b = t * 1.3 + i * 1.7;
      const d = R * (0.19 + 0.05 * Math.sin(t * 3.1 + i)) + spiral;
      h.set(i, pos.x + d * Math.cos(a) * Math.cos(b), pos.y + d * Math.sin(b), pos.z + d * Math.sin(a) * Math.cos(b), R * (0.15 + 0.04 * Math.sin(t * 4.7 + i * 2.1)));
    }
    if (!vel) {
      h.count = 5;
      return;
    }
    _a.copy(vel).normalize();
    for (let j = 0; j < 2; j++) {
      const back = R * (0.3 + 0.18 * j);
      h.set(5 + j, pos.x - _a.x * back, pos.y - _a.y * back - 0.03 * j, pos.z - _a.z * back, R * (0.17 - 0.06 * j));
    }
    const u = (t * 1.7) % 1, back = R * (0.42 + 0.9 * u);
    h.set(7, pos.x - _a.x * back, pos.y - _a.y * back - 0.5 * u * u * R, pos.z - _a.z * back, R * 0.1 * (1 - u * u));
    h.count = 8;
  }
  function blobSplash(d: Cast, pos: THREE.Vector3, size: number, fall: boolean): void {
    const B = d.blob;
    for (let i = 0; i < 8; i++) {
      const o = i * 8, a = fx.rand() * TAU, sp = i === 0 ? 0.3 : fall ? 1.2 + 2.4 * fx.rand() : 2.5 + 2 * fx.rand();
      const up = i === 0 ? -0.5 : fall ? 0.4 + 1.8 * fx.rand() : (fx.rand() - 0.3) * 3;
      B.set([pos.x, pos.y, pos.z, Math.cos(a) * sp, up, Math.sin(a) * sp, size * (i === 0 ? 0.26 : 0.07 + 0.08 * fx.rand()), 0], o);
    }
    d.splashT = 0;
    d.splashFall = fall;
    if (d.orb) d.orb.bubbles = 0.15;
  }
  function blobRelease(d: Cast): void {
    fx.metaballs.release(d.orb);
    d.orb = null;
    d.splashT = -1;
  }
  function blobUpdate(d: Cast, dt: number, target: { pos: THREE.Vector3; top: number } | null): void {
    const h = d.orb, B = d.blob;
    d.splashT += dt;
    const u = d.splashT / (d.splashFall ? 1.8 : 0.45);
    if (u >= 1 || !h) {
      blobRelease(d);
      return;
    }
    for (let i = 0; i < 8; i++) {
      const o = i * 8;
      if (d.splashFall) B[o + 4] -= 9.81 * dt;
      else {
        B[o + 3] *= 0.9;
        B[o + 4] *= 0.9;
        B[o + 5] *= 0.9;
      }
      B[o] += B[o + 3] * dt;
      B[o + 1] += B[o + 4] * dt;
      B[o + 2] += B[o + 5] * dt;
      const r = d.splashFall ? B[o + 6] * (1 - sstep(0.3, 1, u)) ** 0.7 : B[o + 6] * (1 - u) ** 0.6;
      if (d.splashFall && target) {
        const dx = B[o] - target.pos.x, dz = B[o + 2] - target.pos.z, dist = Math.hypot(dx, dz), lim = 0.3 + r * 0.35;
        if (dist < lim && B[o + 1] > target.pos.y + 0.25 && B[o + 1] < target.top - 0.1) {
          const k = lim / Math.max(dist, 1e-3);
          B[o] = target.pos.x + dx * k;
          B[o + 2] = target.pos.z + dz * k;
          B[o + 3] = 0;
          B[o + 5] = 0;
          B[o + 4] = Math.max(B[o + 4], -0.35);
        }
      }
      const fy = -0.45 * r;
      if (d.splashFall && B[o + 1] < fy) {
        B[o + 1] = fy;
        B[o + 4] = 0;
        const f = Math.exp(-dt * 6);
        B[o + 3] *= f;
        B[o + 5] *= f;
      }
      h.set(i, B[o], B[o + 1], B[o + 2], r);
    }
    h.count = 8;
  }

  function eat(e: Emitters, base: THREE.Vector3, top: number, k: number, p: Look, dt: number): void {
    const j = Math.floor(fx.rand() * 6), a = base.x * 1.7 + base.z * 2.3 + j * 2.1, hgt = Math.max(top - base.y, 0.5);
    if (j < 4) e.run.pos.set(base.x + Math.cos(a) * 0.27, base.y + 0.43 * hgt, base.z + Math.sin(a) * 0.22);
    else e.run.pos.set(base.x + (j === 4 ? -0.38 : 0.38), base.y + 0.68 * hgt, base.z);
    e.run.radius = 0.01;
    e.run.vel.set(0, -0.1, 0);
    P.rate(e.run, 14 * k * p.drips, dt);
    e.steam.pos.set(base.x, base.y + 0.15 + 0.72 * hgt * fx.rand(), base.z);
    e.steam.radius = 0.32;
    e.steam.vel.set(0, 0.25, 0);
    e.steam.sizeScale = 0.7;
    P.rate(e.steam, 45 * k * p.fog, dt);
    e.spit.pos.set(base.x, 0.03, base.z);
    e.spit.radius = 0.38;
    e.spit.vel.set(0, 1.4, 0);
    P.rate(e.spit, 90 * k * p.glow, dt);
  }

  const shake = (f: Fx, a: number) => {
    if (!f.reduced) f.shake += a;
  };

  function bloom(f: Fx, c: CastCtx, d: Cast, p: Look): void {
    const e = d.e!;
    const pos = c.pos, size = p.size;
    e.splash.pos.copy(pos);
    e.splash.vel.set(0, 1.2, 0);
    e.splash.radius = 0.3 * size;
    P.burst(e.splash, 180 * p.drips);
    e.sizzle.pos.copy(pos).setY(0.05);
    e.sizzle.radius = 0.9 * size;
    e.sizzle.vel.set(0, 1.6, 0);
    P.burst(e.sizzle, 160 * p.glow);
    e.fog.pos.copy(pos).setY(0.25);
    e.fog.radius = 0.8 * size;
    e.fog.radial = 4.2 * size;
    e.fog.sizeScale = size;
    P.burst(e.fog, 150 * p.fog);
    e.vapor.pos.copy(pos).setY(0.4);
    e.vapor.vel.set(0, 0.8, 0);
    e.vapor.radius = 0.5 * size;
    e.vapor.sizeScale = 1.2 * size;
    P.burst(e.vapor, 50 * p.fog);
    e.miasma.pos.copy(pos).setY(0.2);
    e.miasma.radius = 0.7 * size;
    e.miasma.sizeScale = 0.8 * size;
    P.burst(e.miasma, 30 * p.fog);
    splat(pos.x, pos.z, 1.4 * size, 0.85 * p.corrosion, "noise", c.seed % 97);
    splat(pos.x, pos.z, 0.7 * size, 0.6 * p.corrosion, "radial", c.seed % 89);
    f.shocks.spawn({ pos: new THREE.Vector3(pos.x, 0.05, pos.z), radius0: 0.3, radius1: 3.2 * size, duration: 0.45, thickness: 0.5, distortion: 0.025, ground: true, intensity: 0 });
    d.pool = poolAcquire(pos.x, pos.z, 3.4 * size, c.seed);
    for (let k = 0; k < 14; k++) {
      const a = fx.rand() * TAU, dist = 0.3 + 1.2 * Math.sqrt(fx.rand()) * size;
      frothAt(pos.x + Math.cos(a) * dist, pos.z + Math.sin(a) * dist, 0.12, 9 * p.bubbles, 0.12, 0.5);
    }
    for (const t of f.targets) {
      const dist = Math.hypot(t.pos.x - pos.x, t.pos.z - pos.z), R = 2.6 * size;
      if (dist < R) f.mark(t.object, (s) => (s.dissolve = Math.max(s.dissolve, 0.45 * p.corrosion * (1 - dist / R) + 0.2 * p.corrosion)));
    }
    if (c.target !== null) f.mark(f.targets[c.target].object, (s) => (s.dissolve = Math.max(s.dissolve, 0.6 * p.corrosion)));
    const L = f.lights.get(d.light);
    if (L) {
      L.intensity = 12 * p.glow;
      L.range = 9 * size;
      L.pos.copy(pos).setY(Math.max(pos.y, 0.5));
    }
    d.flash += f.reduced ? Math.min(0.06 * p.glow, 0.15) : 0.06 * p.glow;
    shake(f, 0.25);
    if (!f.reduced) f.kick.addPunch(1.2, 0.06);
    d.nextSplat = 0.1;
  }

  function updatePool(f: Fx, c: CastCtx, d: Cast, p: Look, dt: number, flick: number): void {
    const e = d.e!, size = p.size, pos = c.pos;
    const T = c.phase === "impact" ? c.t : c.durations.impact + c.t;
    const left = c.durations.impact + c.durations.linger - T;
    const fade = clamp01(left / 2.5), react = (0.25 + 0.75 * Math.exp(-T / 2.2)) * fade;
    if (d.pool !== null) poolStyle(d.pool, p, sstep(0, 0.35, T) * (0.35 + 0.65 * fade), react, f);
    d.nextSplat -= dt;
    if (T < 1.3 && d.nextSplat <= 0) {
      d.nextSplat = 0.12;
      splat(pos.x, pos.z, (1.4 + 1.3 * T) * size, 0.13 * p.corrosion, "noise", (c.seed + T * 37) % 97);
    }
    if (T < 1.6) {
      e.fog.pos.copy(pos).setY(0.25);
      e.fog.radius = size;
      e.fog.radial = 2.4 * size;
      e.fog.sizeScale = size;
      P.rate(e.fog, 240 * p.fog * (1 - T / 1.6), dt);
    }
    e.fog.pos.copy(pos).setY(0.15);
    e.fog.radius = 1.4 * size;
    e.fog.radial = 0.9 * size;
    e.fog.sizeScale = 0.8 * size;
    P.rate(e.fog, 30 * p.fog * fade, dt);
    e.vapor.pos.copy(pos).setY(0.05);
    e.vapor.vel.set(0, 0.4, 0);
    e.vapor.radius = 1.1 * size;
    e.vapor.sizeScale = 0.9 * size;
    P.rate(e.vapor, 30 * p.fog * react, dt);
    d.froth += 34 * react * p.bubbles * dt;
    const tp = c.target !== null ? f.targets[c.target].pos : null;
    while (d.froth >= 1) {
      d.froth -= 1;
      let x: number, z: number;
      if (tp && fx.rand() < 0.55 && Math.hypot(tp.x - pos.x, tp.z - pos.z) < 2 * size) {
        const a = fx.rand() * TAU, r = 0.36 + 0.12 * fx.rand();
        x = tp.x + Math.cos(a) * r;
        z = tp.z + Math.sin(a) * r;
      } else {
        const a = fx.rand() * TAU, r = 1.5 * size * Math.sqrt(fx.rand());
        x = pos.x + Math.cos(a) * r;
        z = pos.z + Math.sin(a) * r;
      }
      frothAt(x, z, 0.08, 6, 0.08, 0.05);
    }
    for (const t of f.targets) {
      if (Math.hypot(t.pos.x - pos.x, t.pos.z - pos.z) > 1.8 * size) continue;
      if (c.phase === "linger" && left > 1) f.mark(t.object, (s) => (s.dissolve = Math.min(0.85, s.dissolve + (0.08 + 0.05 * p.corrosion) * dt)));
      eat(e, t.pos, t.top, react, p, dt);
    }
    const L = f.lights.get(d.light);
    if (L) {
      const g = 4.5 * flick * p.glow * (0.4 + 0.6 * react) * Math.min(1, left / 2);
      L.intensity = Math.max(L.intensity * Math.exp(-dt / 0.25), g);
      L.pos.y += (0.6 - L.pos.y) * Math.min(1, dt * 4);
    }
  }

  const SRC = { pos: new THREE.Vector3(), vel: new THREE.Vector3(), radius: 1, fuel: 0, temp: 0, soot: 0, radial: 0, noise: 1, noiseScale: 1, seed: 0, coupling: 0, burst: false };
  function gas(g: FluidDomain, x: number, y: number, z: number, radius: number, soot: number, burst: boolean, noiseScale: number, seed: number, vx: number, vy: number, vz: number, radial: number, coupling: number): void {
    SRC.pos.set(x, y, z);
    SRC.vel.set(vx, vy, vz);
    Object.assign(SRC, { radius, soot, burst, noiseScale, seed, radial, coupling });
    g.emit(SRC);
  }

  function bloomCloud(f: Fx, c: CastCtx, d: Cast, p: Look): void {
    const e = d.e!, size = p.size, to = c.to;
    d.cloud = null;
    const g = (d.gas = f.fluid.acquire({ size: [15 * size, 3 * size, 15 * size], res: Math.round(f.fluid.res * 1.3) }));
    if (g) {
      const h = g.size.x / Math.max(g.dim.x, 1);
      g.position.set(to.x, 0.5 * g.size.y - h, to.z);
      Object.assign(g, {
        ignition: 10, burnRate: 0, heatPerFuel: 0, sootYield: 0, expansion: 0, cooling: 1.6, radiative: 0, sootDecay: 0.03, fuelDecay: 2,
        buoyancy: 0, sootWeight: 6, vorticity: 6, damping: 0.04, forceCoupling: 0.6,
        emission: 0, temperature: 2400, sootDensity: 6, flameDensity: 0, fuelDensity: 0, g: 0.3, sun: 1.6, sky: 1.0, fireLight: 0,
        upres: 2.8, upresScale: 2.2, edgeFade: 4, detailFreq: 0.3 / size, detailErode: 0.12, detailHeat: 0, nearFade: 2.6 * size, emptyBelow: 0.05, stepScale: 1.4,
      });
      g.detailCenter.set(to.x, 0, to.z);
      g.sootColor.copy(p.cloudColor);
      g.sootColor.r *= 0.72;
      g.sootColor.b *= 1.25;
      g.sootColor.lerp(new THREE.Color(1, 1, 1), 0.25);
      g.chroma = 1.4;
      g.tint.copy(glowLin);
      const sd = c.seed % 97;
      gas(g, to.x, 0.9 * size, to.z, 1.2 * size, 1.9, true, 1.8, sd, 0, -2.6, 0, 2.8, 6);
      for (let i = 0; i < 5; i++) {
        const a = sd + i * 1.2566 + 0.4 * Math.sin(i * 2.3 + sd), r = (0.95 + 0.25 * Math.sin(i * 1.7 + sd)) * size, ca = Math.cos(a), sa = Math.sin(a);
        gas(g, to.x + ca * r, (0.45 + 0.2 * Math.sin(i * 2.9 + sd)) * size, to.z + sa * r, (0.65 + 0.2 * Math.cos(i * 1.3 + sd)) * size, 1.7, true, 2.4, sd + i * 3.1, ca * 3, -1.6, sa * 3, 1.2, 6);
      }
    } else {
      d.cloud = clouds.find((v) => !v.visible) ?? null;
      if (d.cloud) {
        d.cloud.visible = true;
        const u = cloudOf.get(d.cloud)!;
        (u.c.value as THREE.Vector4).set(0, 0, 0, (c.seed % 97) * 0.173);
        (u.alb.value as THREE.Vector3).set(p.cloudColor.r, p.cloudColor.g, p.cloudColor.b);
      }
      e.cloud.pos.set(to.x, 1.6 * size, to.z);
      e.cloud.radius = 1.2 * size;
      e.cloud.sizeScale = 1.4 * size;
      P.burst(e.cloud, 120 * p.fog);
      e.miasma.pos.copy(c.pos);
      e.miasma.radius = 0.6 * size;
      e.miasma.sizeScale = size;
      P.burst(e.miasma, 90 * p.fog);
    }
    d.vortex = P.addForce({ type: "vortex", pos: new THREE.Vector3(to.x, 0, to.z), axis: new THREE.Vector3(0, 1, 0), radius: 0.6 * size, circulation: 2.6 * size, lift: -0.1, inflow: 0, height: 4 * size });
    d.pool = poolAcquire(to.x, to.z, 3.6 * size, c.seed);
    e.sizzle.pos.copy(c.pos);
    e.sizzle.radius = 0.4 * size;
    e.sizzle.vel.set(0, 0.5, 0);
    P.burst(e.sizzle, 160 * p.glow);
    const L = f.lights.get(d.light);
    if (L) {
      L.intensity = 3 * p.glow;
      L.range = 8 * size;
    }
    splat(to.x, to.z, 1.6 * size, 0.3 * p.corrosion, "noise", c.seed % 91);
    d.flash += f.reduced ? Math.min(0.05 * p.glow, 0.15) : 0.05 * p.glow;
    shake(f, 0.18);
    d.nextSplat = 0.5;
  }

  function updateCloud(f: Fx, c: CastCtx, d: Cast, p: Look, dt: number, flick: number): void {
    const e = d.e!, size = p.size, to = c.to;
    const T = c.phase === "impact" ? c.t : c.durations.impact + c.t;
    const total = c.durations.impact + c.durations.linger, left = total - T;
    const grow = 1 - Math.exp(-T * 2.2), fade = clamp01(left / 2);
    const sink = sstep(0.3, 0.85 * total, T);
    const g = d.gas;
    const cy = size * (1.75 - 0.8 * sink), R = (g ? 4.6 : 2.5) * size * (0.45 + 0.55 * grow) * (1 + 0.3 * sink);
    const hy = 1.25 * size * (0.5 + 0.5 * grow) * (1 - 0.3 * sink), base = g ? 2.2 * size : cy - 0.65 * hy;
    if (g) {
      const seed = c.seed % 97, k = Math.max(0, 1 - T / 1.1);
      if (k > 0) gas(g, to.x, size, to.z, 1.1 * size, 3.2 * k * p.fog, false, 2.2, seed + T * 0.5, 0, -2, 0, 2.4, 1.5);
      const k2 = sstep(0.3, 0.8, T) * clamp01((p.cloudTime - 3.5 - T) / 1.5);
      if (k2 > 0) {
        gas(g, to.x, 0.4 * size, to.z, 1.2 * size, 1.2 * k2 * p.fog, false, 1.4, seed + 11 + T * 0.3, 0, -0.1, 0, 2.2, 1.5);
        const front = (1.2 + 2.6 * (1 - Math.exp(-T / 2.2))) * size;
        for (let i = 0; i < 5; i++) {
          const a = i * 1.2566 + seed + 0.5 * Math.sin(T * 0.37 + i * 2.1), w = 0.75 + 0.25 * Math.sin(i * 3.7 + seed), r = front * w;
          const ca = Math.cos(a), sa = Math.sin(a), pulse = Math.sin(T * 1.6 + i * 2.4);
          if (pulse <= 0) continue;
          gas(g, to.x + ca * r, 0.32, to.z + sa * r, (0.55 + 0.35 * w) * size, 1.8 * pulse * pulse * k2 * p.fog, false, 2.6, seed + i * 3 + T * 0.6, ca * 1.5, -0.05, sa * 1.5, 0, 1.8);
        }
      }
      g.sootDecay = 0.2 + 0.3 * sstep(2.5, 5, T) + 1.5 * (1 - fade) * (1 - fade);
      g.sootWeight = 4.2 - 2.4 * sstep(1.2, 3.5, T);
    } else {
      if (d.cloud) {
        const u = cloudOf.get(d.cloud)!;
        d.cloud.position.set(to.x, cy, to.z);
        d.cloud.scale.set(R, hy, R);
        const cv = u.c.value as THREE.Vector4;
        cv.set(0.7 * p.glow, T, grow * fade, cv.w);
        (u.shape.value as THREE.Vector4).x = sink;
        (u.glow.value as THREE.Vector3).set(glowLin.r, glowLin.g, glowLin.b).lerp(new THREE.Vector3(hotLin.r, hotLin.g, hotLin.b), 0.3);
        (u.scale.value as THREE.Vector3).set(R, hy, R);
      }
      e.cloud.pos.set(to.x, cy, to.z);
      e.cloud.radius = 0.75 * R;
      e.cloud.sizeScale = 1.3 * size;
      P.rate(e.cloud, 70 * p.fog * fade, dt);
      e.glow.pos.set(to.x, cy, to.z);
      e.glow.radius = 0.5 * R;
      e.glow.sizeScale = size;
      P.rate(e.glow, 40 * p.fog * fade, dt);
      e.sink.pos.set(to.x, base, to.z);
      e.sink.radius = 0.55 * R;
      e.sink.vel.set(0, -0.7, 0);
      e.sink.sizeScale = size;
      P.rate(e.sink, 70 * p.fog * fade * grow, dt);
      e.fog.pos.set(to.x, 0.2, to.z);
      e.fog.radius = 0.5 * R;
      e.fog.radial = 1.3 * size;
      e.fog.sizeScale = 0.9 * size;
      P.rate(e.fog, 45 * p.fog * fade * grow, dt);
    }
    if (d.pool !== null) poolStyle(d.pool, p, 0.42 * fade, 0.2 * fade, f);
    if (T > 0.4) {
      e.rain.pos.set(to.x, base, to.z);
      e.rain.radius = 0.7 * R;
      e.rain.vel.set(0, -1.5, 0);
      P.rate(e.rain, 170 * p.drips * fade, dt);
    }
    d.nextSplat -= dt;
    if (d.nextSplat <= 0 && fade > 0.2) {
      d.nextSplat = 0.45;
      splat(to.x, to.z, 0.85 * R, 0.11 * p.corrosion, "noise", (c.seed + T * 13) % 97);
    }
    d.froth += 14 * fade * grow * p.bubbles * dt;
    while (d.froth >= 1) {
      d.froth -= 1;
      const a = fx.rand() * TAU, r = 0.7 * R * Math.sqrt(fx.rand());
      frothAt(to.x + Math.cos(a) * r, to.z + Math.sin(a) * r, 0.05, 4, 0.05, 0.05);
    }
    if (fade > 0.2)
      for (const t of f.targets) {
        if (Math.hypot(t.pos.x - to.x, t.pos.z - to.z) > R * 0.85) continue;
        f.mark(t.object, (s) => (s.dissolve = Math.min(0.97, s.dissolve + (0.1 + 0.11 * p.corrosion) * dt)));
        eat(e, t.pos, t.top, 0.5 * grow * fade, p, dt);
      }
    const L = f.lights.get(d.light);
    if (L) {
      const pulse = (g ? 0.5 : 1) * (2.6 + 1.1 * Math.sin(T * 2.1) + 0.6 * Math.sin(T * 5.3)) * flick * p.glow * fade * grow;
      L.intensity = Math.max(L.intensity * Math.exp(-dt / 0.3), pulse);
      L.pos.set(to.x, g ? 0.5 : cy * 0.8, to.z);
    }
  }

  return {
    newCast: () => new Cast(),
    phase(s: Table, f: Fx, c: CastCtx, d: Cast, phase: Phase): void {
      const p = look(s), cloud = c.form === "Corrosion Cloud";
      if (phase === "charge") {
        syncColors(p);
        Object.assign(d, new Cast());
        d.e = base.clone();
        if (cloud) c.durations.linger = p.cloudTime;
        d.orb = f.metaballs.acquire("acid");
        blobStyle(d.orb, p);
        d.light = f.lights.acquire();
        const L = f.lights.get(d.light);
        if (L) {
          L.range = 7;
          L.intensity = 0;
          L.color.copy(glowLin);
          L.shadows = true;
        }
      } else if (phase === "release") shake(f, 0.08);
      else if (phase === "travel") {
        const D = Math.hypot(c.to.x - c.pos.x, c.to.z - c.pos.z), T = Math.max(0.35, D / Math.max(p.speed, 1));
        c.vel.subVectors(c.to, c.pos).multiplyScalar(1 / T);
        c.vel.y += 0.5 * 9.81 * T;
      } else if (phase === "impact") {
        if (d.orb) blobSplash(d, c.pos, p.size, !cloud);
        if (cloud) bloomCloud(f, c, d, p);
        else bloom(f, c, d, p);
      } else if (phase === "done") {
        blobRelease(d);
        f.lights.release(d.light);
        d.light = null;
        if (d.vortex !== null) P.removeForce(d.vortex);
        d.vortex = null;
        if (d.cloud) d.cloud.visible = false;
        d.cloud = null;
        d.gas?.release();
        d.gas = null;
        poolRelease(d.pool);
        d.pool = null;
      }
    },
    update(s: Table, f: Fx, c: CastCtx, d: Cast, dt: number): void {
      const p = look(s), cloud = c.form === "Corrosion Cloud";
      tick(p);
      if (!d.e) return;
      const e = d.e;
      const flick = 0.85 + 0.15 * Math.sin(c.age * 23 + c.seed) * Math.sin(c.age * 9.1);
      const L = f.lights.get(d.light);
      if (c.phase === "charge") {
        const k = c.t / c.durations.charge;
        blobStyle(d.orb, p);
        blobShape(d.orb, c.pos, p.size * (0.15 + 0.85 * (1 - (1 - k) ** 2)), c.age, null, (1 - k) * 0.5 * p.size);
        e.mote.pos.copy(c.pos);
        P.rate(e.mote, 260 * k * p.glow, dt);
        e.vapor.pos.copy(c.pos);
        e.vapor.vel.set(0, 0, 0);
        e.vapor.radius = 0.3 * p.size;
        e.vapor.sizeScale = 0.5 * p.size;
        P.rate(e.vapor, 20 * k * p.fog, dt);
        if (L) {
          L.pos.copy(c.pos);
          L.intensity = 6 * k * flick * p.glow;
        }
      } else if (c.phase === "travel") {
        blobShape(d.orb, c.pos, p.size, c.age, c.vel, 0);
        e.drip.pos.copy(c.pos);
        e.drip.vel.copy(c.vel).multiplyScalar(0.25);
        e.drip.radius = 0.22 * p.size;
        P.rate(e.drip, 110 * p.drips, dt);
        e.vapor.pos.copy(c.pos);
        e.vapor.vel.copy(c.vel).multiplyScalar(0.1);
        e.vapor.radius = 0.25 * p.size;
        e.vapor.sizeScale = 0.7 * p.size;
        P.rate(e.vapor, 60 * p.fog, dt);
        if (L) {
          L.pos.copy(c.pos);
          L.intensity = 9 * flick * p.glow;
        }
      } else {
        if (d.splashT >= 0) blobUpdate(d, dt, c.target !== null ? f.targets[c.target] : null);
        if (cloud) updateCloud(f, c, d, p, dt, flick);
        else updatePool(f, c, d, p, dt, flick);
      }
      d.flash *= Math.exp(-dt * 6);
      f.kick.level += d.flash;
    },
  };
}
