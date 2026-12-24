// Fissure for three.js games: a hairline crack races to the target, then the ground splits open
// over magma (an interior-mapped trench), lips heave up as hot slabs, a curtain of fire fountains
// along the cut, vents steam and spit, then it crusts over and closes. See the Z3D engine's
// fissure.rs for the full description; the two are kept alike. Ported from Ultra Elements'
// earth/fissure.js (MIT, see the pack's LICENSE-ultra-elements).

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { blackbodyRGB, shapeMaterial, type Expr } from "../fx";
import type { Emitter, ParticlePool } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import { sceneLight } from "../volumes";
import { cone, em, Flash, lcg, shock, smooth, splat } from "./earth";

const { abs, Break, clamp, Discard, dot, exp, float, Fn, fwidth, If, Loop, max, min, mix, normalize, positionWorld, cameraPosition, pow, select, sign, sin, smoothstep, texture, texture3D, uniform, vec2, vec3, vec4 } = TSL as Expr;

const MAX_CRACKS = 3, MAX_LIPS = 8, SEGS = 8, VENTS = 6, PROFILE_N = 512, PERIOD = 12, CLOSE = 1.4;
const UP = new THREE.Vector3(0, 1, 0);

/** The 1D crack profile (periodic): r meander, g left jag, b right jag, a ledge phase. */
export function buildProfile(): Uint8Array {
  const rnd = lcg(9127), data = new Uint8Array(PROFILE_N * 4);
  const lat = (n: number) => Float32Array.from({ length: n }, rnd);
  const oct = (L: Float32Array, x: number) => {
    const n = L.length, f = x * n, i = Math.floor(f), t = f - i, s = t * t * (3 - 2 * t);
    return L[i % n] * (1 - s) + L[(i + 1) % n] * s;
  };
  const M = [lat(3), lat(7)], JL = [lat(17), lat(41), lat(97), lat(223)], JR = [lat(19), lat(43), lat(101), lat(227)], LG = [lat(23), lat(59)];
  const jag = (J: Float32Array[], x: number) => oct(J[0], x) * 0.42 + oct(J[1], x) * 0.28 + oct(J[2], x) * 0.18 + oct(J[3], x) * 0.12;
  const st = (v: number) => Math.round(255 * Math.min(1, Math.max(0, (v - 0.5) * 1.9 + 0.5)));
  for (let i = 0; i < PROFILE_N; i++) {
    const x = (i + 0.5) / PROFILE_N;
    data[i * 4] = st(oct(M[0], x) * 0.65 + oct(M[1], x) * 0.35);
    data[i * 4 + 1] = st(jag(JL, x));
    data[i * 4 + 2] = st(jag(JR, x));
    data[i * 4 + 3] = st(oct(LG[0], x) * 0.6 + oct(LG[1], x) * 0.4);
  }
  return data;
}

/** Magma radiance at T: blackbody colour, brightness ~ (T / 1300 K)^4, no glow below ~650 K. */
export function magmaL(fx: Fx, T: Expr): Expr {
  const k = T.div(1300);
  const k2 = k.mul(k);
  return fx.shared.blackbody(T).mul(k2.mul(k2).mul(smoothstep(620, 950, T)));
}

/** The sun and sky in the original's units, as the shaders' lit parts want them. */
export interface SceneLight {
  sunDir: Expr;
  sunColor: Expr;
  ambient: Expr;
  update(scene: THREE.Scene): void;
}
export function sceneLightUniforms(): SceneLight {
  const sunDir = uniform(new THREE.Vector3(0, 1, 0)), sunColor = uniform(new THREE.Vector3(1, 1, 1)), ambient = uniform(new THREE.Vector3(0.1, 0.1, 0.12));
  return { sunDir, sunColor, ambient, update: (scene) => sceneLight(scene, sunDir.value, sunColor.value, ambient.value) };
}

interface CrackU {
  A: Expr; T: Expr; a: Expr; b: Expr; c: Expr; d: Expr; tint: Expr;
}

/** The rift: a flat quad that shows a trench below it (fissure_crack.wesl's twin). */
function crackMaterial(fx: Fx, profile: THREE.DataTexture, u: CrackU, light: SceneLight): THREE.MeshBasicNodeMaterial {
  const noise = (p: Expr) => texture3D(fx.shared.noiseTexture, p, float(0));
  const prof = (x: Expr) => texture(profile, vec2(x.mul(1 / 12).add(u.c.x), 0.5)).level(0);
  const openAt = Fn(([x]: [Expr]) => {
    const t = u.b.x.sub(x.mul(u.b.y));
    const k = clamp(t.div(0.24), 0, 1).sub(1);
    return select(t.greaterThan(0), k.mul(k).mul(k).mul(2.70158).add(k.mul(k).mul(1.70158)).add(1), float(0));
  });
  // centre, left and right half widths, ledge phase
  const edges = Fn(([q]: [Expr]) => {
    const p = prof(q);
    const x = clamp(q.div(u.a.x), 0, 1);
    const env = pow(max(sin(x.mul(Math.PI)), 0), 0.55);
    const front = float(1).sub(smoothstep(u.a.w.sub(0.03), u.a.w.add(0.03), x));
    const w = max(u.c.z.mul(front), u.a.y.mul(openAt(x))).mul(env).mul(u.b.z);
    return vec4(p.r.sub(0.5).mul(2).mul(u.c.y).mul(env), w.mul(p.g.add(0.5)), w.mul(p.b.add(0.5)), p.a);
  });
  const hwAt = (hw0: Expr, z: Expr, side: number | Expr, ledge: Expr) => {
    const s = clamp(z.div(u.a.z), 0, 1);
    const l = sin(z.mul(23).add(ledge.mul(31)).add(float(side).mul(1.7))).mul(0.11).add(sin(z.mul(57).add(ledge.mul(13)).sub(float(side))).mul(0.06)).mul(smoothstep(0, 0.07, z));
    return hw0.mul(pow(float(1).sub(s), 0.8)).mul(l.add(1));
  };
  const inside = Fn(([q]: [Expr]) => {
    const e = edges(q.x);
    const d = q.y.sub(e.x);
    return min(hwAt(e.z, q.z, 1, e.w).sub(d), hwAt(e.y, q.z, -1, e.w).add(d));
  });
  const wallG = (q: Expr, side: Expr) => {
    const e = edges(q.x);
    return side.mul(q.y.sub(e.x)).sub(hwAt(select(side.greaterThan(0), e.z, e.y), q.z, side, e.w));
  };
  const color = Fn(() => {
    const w = positionWorld;
    const t2 = u.T, n2 = vec2(t2.y.negate(), t2.x);
    const rel = w.xz.sub(u.A.xz);
    const u0 = dot(rel, t2), v0 = dot(rel, n2);
    const e0 = edges(u0);
    const d0 = v0.sub(e0.x);
    const edge = min(e0.z.sub(d0), e0.y.add(d0));
    const cov = clamp(edge.div(max(fwidth(v0), 1e-4)).add(0.5), 0, 1);
    If(cov.lessThanEqual(0), () => {
      Discard();
    });
    const rd = normalize(w.sub(cameraPosition));
    const dq = vec3(dot(rd.xz, t2), dot(rd.xz, n2), max(rd.y.negate(), 0.02));
    const q0 = vec3(u0, v0, 0);
    const Dm = u.a.z.mul(0.72);
    const tEnd = Dm.div(dq.z);
    const tPrev = float(0).toVar(), tHit = tEnd.toVar(), wall = float(0).toVar();
    Loop({ start: 1, end: 15 }, ({ i }: { i: Expr }) => {
      const t = tEnd.mul(pow(float(i).div(14), 1.6));
      If(inside(q0.add(dq.mul(t))).lessThan(0), () => {
        const lo = tPrev.toVar(), hi = t.toVar();
        Loop(5, () => {
          const m = lo.add(hi).mul(0.5);
          If(inside(q0.add(dq.mul(m))).lessThan(0), () => {
            hi.assign(m);
          }).Else(() => {
            lo.assign(m);
          });
        });
        tHit.assign(hi);
        wall.assign(1);
        Break();
      });
      tPrev.assign(t);
    });
    const q = q0.add(dq.mul(tHit));
    const heat = u.b.w, I = u.d.x, tint = u.tint, seed = u.c.w, time = u.d.w;
    const Tm = mix(560, u.d.y, heat);
    const T3 = vec3(t2.x, 0, t2.y), N3 = vec3(n2.x, 0, n2.y);
    const s = clamp(q.z.div(Dm), 0, 1);
    // wall: dark basalt lit from below by the magma, red-hot near the bottom, glowing veins
    const e = edges(q.x);
    const side = select(q.y.sub(e.x).greaterThan(0), float(1), float(-1));
    const de = 0.03;
    const gu = wallG(q.add(vec3(de, 0, 0)), side).sub(wallG(q.sub(vec3(de, 0, 0)), side)).div(2 * de);
    const gz = wallG(q.add(vec3(0, 0, de)), side).sub(wallG(q.sub(vec3(0, 0, de)), side)).div(2 * de);
    const gN = normalize(vec3(gu, side, gz)).negate();
    const nW = normalize(T3.mul(gN.x).add(N3.mul(gN.y)).sub(vec3(0, gN.z, 0)));
    const nz = noise(vec3(q.x.mul(0.31), q.z.mul(0.9), side.mul(0.37).add(seed)));
    const nf = noise(vec3(q.x.mul(1.3), q.z.mul(2.6), side.mul(0.61).add(seed).add(0.5)));
    const strata = nz.r.mul(0.9).mul(sin(q.z.mul(40).add(nz.g.mul(9))).mul(0.5).add(0.75)).add(0.55);
    const albedo = vec3(0.05, 0.043, 0.038).mul(strata);
    const Lm = magmaL(fx, Tm).mul(tint).mul(I).mul(pow(s, 1.3).mul(0.78).add(0.22)).mul(max(nW.y.negate(), 0).mul(0.35).add(0.65).add(max(dot(nW, N3.mul(side).negate()), 0).mul(0.3)));
    const vein = float(1).sub(smoothstep(0, 0.035, abs(nf.r.sub(0.5)))).mul(smoothstep(0.15, 0.6, nz.g));
    const Tr = mix(450, Tm.mul(0.95), pow(s, 1.4).mul(nf.g.mul(0.55).add(0.62)).mul(float(1).sub(smoothstep(0.45, 0.7, nz.b).mul(0.3)))).add(vein.mul(380).mul(heat).mul(s.mul(0.7).add(0.3)));
    const wallGlow = albedo.mul(Lm).mul(5).add(magmaL(fx, Tr).mul(tint).mul(I).mul(0.6));
    const wallLit = albedo.mul(light.ambient.mul(float(1).sub(s)).mul(1.4).add(light.sunColor.mul(max(dot(nW, light.sunDir), 0)).mul(float(1).sub(smoothstep(0, 0.3, s)))));
    // magma: a dark skin of drifting crust plates, torn by thin glowing cracks, opening mid-channel
    const mq = vec3(q.x.mul(0.42).sub(time.mul(0.025)), q.y.mul(0.9), time.mul(0.018).add(seed));
    const n1 = noise(mq), n2v = noise(mq.mul(2.3).add(0.41));
    const dc = q.y.sub(e.x);
    const bank = smoothstep(0.35, 0.95, abs(dc).div(max(hwAt(select(dc.greaterThan(0), e.z, e.y), q.z, sign(dc), e.w), 1e-3)));
    const seam = float(1).sub(smoothstep(0.02, heat.mul(0.08).add(0.1), n1.g.mul(0.75).add(n2v.g.mul(0.25))));
    const feed = sin(time.mul(0.9).add(q.x.mul(1.3)).add(n1.b.mul(4))).mul(0.45).add(0.55).mul(heat).mul(float(1).sub(bank));
    const open = smoothstep(0.66, 0.8, n2v.r.add(feed.mul(0.35)).sub(bank.mul(0.2)));
    const skin = float(1).sub(max(open, seam.mul(float(1).sub(bank.mul(0.5)))));
    const Tc = Tm.mul(mix(0.66, 0.4, clamp(bank.add(float(1).sub(heat)).add(n1.r.sub(0.4).mul(0.6)), 0, 1)));
    const Tmag = mix(Tm.mul(open.mul(0.12).add(0.88)), Tc, skin);
    const magGlow = magmaL(fx, Tmag).mul(tint).mul(I).mul(sin(time.mul(3).add(n1.b.mul(12))).mul(0.25).mul(float(1).sub(skin)).add(1));
    const crustA = vec3(0.045, 0.04, 0.037).mul(n2v.b.mul(0.6).add(0.7));
    const magLit = skin.mul(crustA.mul(light.ambient.mul(1.2).add(light.sunColor.mul(max(light.sunDir.y, 0))))).add(light.ambient.mul(0.05).mul(float(1).sub(n1.r)));
    const isWall = wall.greaterThan(0.5);
    const path = float(1).sub(exp(tHit.mul(-1.4)));
    const haze = magmaL(fx, Tm).mul(tint).mul(I).mul(u.d.z).mul(0.7).mul(path).mul(s.mul(0.5).add(0.5));
    const glow = select(isWall, wallGlow, magGlow).add(haze);
    const rgb = select(isWall, wallLit, magLit).add(fx.shared.emit(glow));
    return vec4(rgb.mul(cov), cov);
  });
  const m = shapeMaterial("premultiplied", color());
  m.depthWrite = false;
  return m;
}

interface P {
  width: number; depth: number; reach: number; overshoot: number; hold: number; temperature: number; intensity: number; lips: number; lipHeight: number;
  unzip: number; debris: number; steam: number; dust: number; haze: number; shake: number; tint: THREE.Color;
}
function read(s: Table): P {
  return {
    width: number(s, "width", 0.42), depth: number(s, "depth", 1.1), reach: number(s, "reach", 9), overshoot: number(s, "overshoot", 1.6), hold: number(s, "hold", 4.2),
    temperature: number(s, "temperature", 1350), intensity: number(s, "intensity", 1), lips: number(s, "lips", 5), lipHeight: number(s, "lipHeight", 0.4),
    unzip: number(s, "unzip", 0.2), debris: number(s, "debris", 1), steam: number(s, "steam", 1), dust: number(s, "dust", 1), haze: number(s, "haze", 1),
    shake: number(s, "shake", 1), tint: colour(s, "tint", "#ffffff"),
  };
}

function emitters(pool: ParticlePool) {
  const line = (kind: string, spread: number, radius = 0.12) => em(pool, kind, "line", radius, spread);
  return {
    pebbleLine: line("earth.pebble", 0.9), seepLine: line("earth.seep", 0.25, 0.1), emberLine: line("earth.ember", 1.2, 0.08),
    rockSeg: line("earth.rock", 1.3), chunkSeg: line("earth.chunk", 0.9), magmaSeg: line("earth.magma", 1.4),
    spatterSeg: line("fissure.spatter", 1.8, 0.08), globSeg: line("fissure.glob", 2.2, 0.1), steamSeg: line("fissure.steam", 0.8, 0.15), steamLine: line("fissure.steam", 0.35, 0.1),
    dustSeg: line("fissure.dust", 0.7, 0.2), plumeSeg: line("fissure.dust", 0.9, 0.2), hazeLine: line("fissure.haze", 0.3, 0.15),
    fountainSeg: line("fissure.fountain", 0.75, 0.07), gasLine: line("fissure.gas", 0.5, 0.25),
    ventSteam: cone(pool, "fissure.steam", 0.12, 0.6, 4, 0.25), ventSpatter: cone(pool, "fissure.spatter", 0.08, 1.2, 5.5, 0.35), ventMagma: cone(pool, "earth.magma", 0.1, 0.8, 4.5, 0.4),
  };
}

interface Lip { h: number | null; seed: number; pos: THREE.Vector3; dir: THREE.Vector3; height: number; radius: number; delay: number }

interface Crack { mesh: THREE.Mesh; u: CrackU }

export class Cast {
  em: ReturnType<typeof emitters> | null = null;
  crack: Crack | null = null;
  A = new THREE.Vector3(); B = new THREE.Vector3(); T = new THREE.Vector3(); N = new THREE.Vector3(); head = new THREE.Vector3();
  L = 1; W = 0.4; offs = 0; split = false; te = 0; splatT = 0; heatT = 0; heat = 0; close = 1;
  lips: Lip[] = [];
  seg = new Array<boolean>(SEGS).fill(false);
  vents = Array.from({ length: VENTS }, () => ({ u: 0, next: 0 }));
  light: number | null = null;
  shock: number | null = null;
  up: (number | null)[] = [null, null];
  shockT = 0;
  flash = new Flash();
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _c = new THREE.Vector3();

export function spell(file: SpellFile, fx: Fx): Spell<Cast> {
  const profile = buildProfile();
  const profileTex = new THREE.DataTexture(profile, PROFILE_N, 1, THREE.RGBAFormat, THREE.UnsignedByteType);
  profileTex.wrapS = THREE.RepeatWrapping;
  profileTex.magFilter = profileTex.minFilter = THREE.LinearFilter;
  profileTex.needsUpdate = true;
  const light = sceneLightUniforms();
  const quad = new THREE.PlaneGeometry(2, 2).rotateX(-Math.PI / 2);
  const cracks: Crack[] = [];
  for (let i = 0; i < MAX_CRACKS; i++) {
    const u: CrackU = {
      A: uniform(new THREE.Vector3()), T: uniform(new THREE.Vector2(1, 0)), a: uniform(new THREE.Vector4()), b: uniform(new THREE.Vector4()),
      c: uniform(new THREE.Vector4()), d: uniform(new THREE.Vector4()), tint: uniform(new THREE.Vector3(1, 1, 1)),
    };
    const mesh = new THREE.Mesh(quad, crackMaterial(fx, profileTex, u, light));
    mesh.frustumCulled = false;
    mesh.visible = false;
    mesh.renderOrder = 5;
    mesh.name = `Fissure rift ${i + 1}`;
    fx.scene.add(mesh);
    cracks.push({ mesh, u });
  }
  const globEmissive = Number((file.kinds.glob as Table | undefined)?.emissive ?? 1) || 1;

  const meander = (d: Cast) => 0.35 * d.W + 0.08;
  const EDGE = { c: 0, hl: 0, hr: 0 };
  const edgeAt = (d: Cast, u: number, open: number) => {
    const x = (((u / PERIOD + d.offs) % 1) + 1) % 1, f = x * PROFILE_N - 0.5;
    let i0 = Math.floor(f);
    const t = f - i0;
    i0 = (i0 + PROFILE_N) % PROFILE_N;
    const a = i0 * 4, b = ((i0 + 1) % PROFILE_N) * 4, t1 = (1 - t) / 255, t2 = t / 255;
    const xx = Math.min(1, Math.max(0, u / d.L)), env = Math.pow(Math.max(Math.sin(Math.PI * xx), 0), 0.55);
    const w = d.W * open * env;
    EDGE.c = (profile[a] * t1 + profile[b] * t2 - 0.5) * 2 * meander(d) * env;
    EDGE.hl = w * (0.5 + profile[a + 1] * t1 + profile[b + 1] * t2);
    EDGE.hr = w * (0.5 + profile[a + 2] * t1 + profile[b + 2] * t2);
    return EDGE;
  };
  const at = (d: Cast, u: number, v: number, y: number, out: THREE.Vector3) => out.copy(d.A).addScaledVector(d.T, u).addScaledVector(d.N, v).setY(y);
  const lineDist = (d: Cast, p: THREE.Vector3) => {
    _c.set(p.x - d.A.x, 0, p.z - d.A.z);
    const u = Math.min(d.L, Math.max(0, _c.dot(d.T)));
    return Math.hypot(p.x - (d.A.x + d.T.x * u), p.z - (d.A.z + d.T.z * u));
  };
  const magmaCol = (p: P) => blackbodyRGB(p.temperature, new THREE.Color()).multiply(p.tint);

  const retint = (p: P) => {
    const T = p.temperature * 1.1, white = p.tint.r > 0.97 && p.tint.g > 0.97 && p.tint.b > 0.97;
    for (const name of ["fissure.spatter", "fissure.fountain"]) {
      const id = fx.pool.kind(name);
      if (id === undefined) continue;
      if (white) fx.pool.setTemp(id, [T, T * 0.55]);
      else {
        fx.pool.setTemp(id, null);
        fx.pool.setColors(id, blackbodyRGB(T, new THREE.Color()).multiply(p.tint), blackbodyRGB(T * 0.55, new THREE.Color()).multiply(p.tint).multiplyScalar(0.55 ** 3));
      }
    }
    const id = fx.pool.kind("fissure.glob");
    if (id !== undefined) fx.pool.setColors(id, new THREE.Color("#17100c"), magmaCol(p).multiplyScalar((1.5 * Math.pow(p.temperature / 1300, 4)) / globEmissive));
  };

  const layout = (fx: Fx, c: CastCtx, p: P, d: Cast) => {
    d.T.set(c.to.x - c.from.x, 0, c.to.z - c.from.z);
    const dist = d.T.length();
    if (dist < 1e-3) d.T.set(0, 0, -1);
    else d.T.multiplyScalar(1 / dist);
    d.N.set(-d.T.z, 0, d.T.x);
    const startD = Math.min(Math.max(dist - p.reach, 1.6), Math.max(dist - 1.5, 0.5));
    d.A.set(c.from.x, 0, c.from.z).addScaledVector(d.T, startD);
    d.B.set(c.to.x, 0, c.to.z).addScaledVector(d.T, p.overshoot);
    d.L = Math.max(d.B.distanceTo(d.A), 1.5);
    d.W = p.width;
    d.offs = (c.seed % 997) / 997;
    d.head.copy(d.A);
    const n = Math.min(MAX_LIPS, Math.round(p.lips));
    d.lips = [];
    for (let side = -1; side <= 1; side += 2) {
      for (let k = 0; k < n; k++) {
        const u = d.L * Math.min(0.96, Math.max(0.04, (k + 0.25 + 0.5 * fx.rand() + (side > 0 ? 0.35 : 0)) / (n + 0.35)));
        const e = edgeAt(d, u, 1), x = u / d.L, env = Math.pow(Math.max(Math.sin(Math.PI * x), 0), 0.5);
        const radius = p.width * (0.7 + 0.35 * fx.rand()) * (0.6 + 0.4 * env) + 0.12;
        const height = p.lipHeight * (0.5 + 0.5 * env) * (0.7 + 0.5 * fx.rand());
        const pos = at(d, u, e.c + side * ((side > 0 ? e.hr : e.hl) + radius * 0.55), 0, new THREE.Vector3());
        const dir = new THREE.Vector3().copy(UP).addScaledVector(d.N, side * (1.4 + 0.6 * fx.rand())).addScaledVector(d.T, (fx.rand() - 0.5) * 0.6).normalize();
        const delay = x * p.unzip + 0.02 + 0.03 * fx.rand();
        const seed = ((c.seed * 31 + (d.lips.length + 1) * 7919) >>> 0) & 0xffffff || 1;
        d.lips.push({ h: null, seed, pos, dir, height, radius, delay });
      }
    }
    for (let k = 0; k < VENTS; k++) {
      d.vents[k].u = d.L * (0.08 + (0.84 * (k + fx.rand())) / VENTS);
      d.vents[k].next = 0.25 + fx.rand() * 0.8;
    }
    d.seg.fill(false);
  };

  const setCrack = (fx: Fx, d: Cast, p: P, front: number, te: number, close: number, heat: number) => {
    const cr = d.crack;
    if (!cr) return;
    const halfW = d.W * 1.5 + meander(d) + 0.05, u0 = -0.1, u1 = d.L + 0.1;
    cr.mesh.position.copy(d.A).addScaledVector(d.T, (u0 + u1) * 0.5).setY(0.004);
    cr.mesh.quaternion.setFromRotationMatrix(new THREE.Matrix4().makeBasis(d.T, UP, d.N));
    cr.mesh.scale.set((u1 - u0) * 0.5, 1, halfW);
    (cr.u.A.value as THREE.Vector3).copy(d.A);
    (cr.u.T.value as THREE.Vector2).set(d.T.x, d.T.z);
    (cr.u.a.value as THREE.Vector4).set(d.L, d.W, p.depth, front);
    (cr.u.b.value as THREE.Vector4).set(te, p.unzip, close, heat);
    (cr.u.c.value as THREE.Vector4).set(d.offs, meander(d), 0.022, (d.offs * 37) % 1);
    (cr.u.d.value as THREE.Vector4).set(p.intensity, p.temperature, p.haze, fx.shared.time.value as number);
    (cr.u.tint.value as THREE.Vector3).set(p.tint.r, p.tint.g, p.tint.b);
    light.update(fx.scene);
  };

  const tear = (fx: Fx, p: P, d: Cast, k: number) => {
    const e = d.em!;
    const u0 = (k / SEGS) * d.L, u1 = ((k + 1) / SEGS) * d.L, w = p.width, sz = Math.sqrt(w / 0.42);
    at(d, u0, edgeAt(d, u0, 1).c, 0.15, _a);
    at(d, u1, edgeAt(d, u1, 1).c, 0.15, _b);
    const ab = (x: Emitter, n: number, vy: number, size: number) => { x.pos.copy(_a); x.end.copy(_b); x.vel.set(0, vy, 0); x.sizeScale = size; fx.pool.burst(x, n); };
    ab(e.spatterSeg, 45 * p.debris, 6.2, 1);
    ab(e.globSeg, 14 * p.debris, 8, 1);
    ab(e.steamSeg, 14 * p.steam, 3.5, 1.1 * sz);
    ab(e.plumeSeg, 6 * p.dust, 2.6, sz);
    for (let side = -1; side <= 1; side += 2) {
      const sd = (x: Emitter, n: number, off: number, out: number, vy: number, size: number) => {
        x.pos.copy(_a).addScaledVector(d.N, side * off);
        x.end.copy(_b).addScaledVector(d.N, side * off);
        x.vel.copy(d.N).multiplyScalar(side * out).setY(vy);
        x.sizeScale = size;
        fx.pool.burst(x, n);
      };
      sd(e.rockSeg, 10 * p.debris, w * 1.2, 1.8 * sz, 3.4 * sz, sz);
      sd(e.chunkSeg, 3 * p.debris, w * 1.3, 1.8 * sz, 2.8 * sz, sz);
      sd(e.magmaSeg, 6 * p.debris, w * 1.1, 2.4 * sz, 4.2 * sz, 1);
      sd(e.dustSeg, 12 * p.dust, w * 2.4, 4.5 * sz, 0.35, sz);
    }
    if (k === 1 || k === 4 || k === SEGS - 1) shock(fx, _c.lerpVectors(_a, _b, 0.5), 0.3, (k === SEGS - 1 ? 5 : 3.2) * sz, 0.45, 0.05);
    fx.shake += 0.06 * p.shake;
  };

  const split = (fx: Fx, c: CastCtx, p: P, d: Cast) => {
    d.split = true;
    d.te = 0;
    const sz = Math.sqrt(p.width / 0.42);
    for (const s of d.lips) s.h = fx.spikes.spawn({ pos: s.pos.clone(), dir: s.dir.clone(), height: s.height, radius: s.radius, material: "rock", delay: s.delay, rise: 0.16, life: Math.max(0.6, p.hold - s.delay + 0.2), crumble: 1.0, heat: 0.45, seed: s.seed });
    splat(fx, d.A.x, d.A.z, 0.3, "line", 2.1, 0.2, 0.5, c.seed % 97, d.B.x, d.B.z, p.width * 1.8);
    splat(fx, d.A.x, d.A.z, 1.3 * sz, "radial", 1.7, 0.2, 0.2, (c.seed + 13) % 97);
    splat(fx, d.B.x, d.B.z, 1.5 * sz, "radial", 1.8, 0.2, 0.2, (c.seed + 29) % 97);
    for (let k = 0; k < 3; k++) fx.impacts.add("magma", at(d, d.L * (0.2 + 0.3 * k), 0, 0.2, new THREE.Vector3()), 1.4 * sz + 0.4, 0.55, p.hold + 1.5, magmaCol(p));
    d.shock = fx.pool.addForce({ type: "shell", pos: at(d, d.L * 0.5, 0, 0.4, new THREE.Vector3()), radius: 0.5, width: 1.5, strength: 28 });
    d.shockT = 0;
    for (let k = 0; k < 2; k++) d.up[k] = fx.pool.addForce({ type: "push", pos: at(d, d.L * (0.25 + 0.5 * k), 0, -0.3, new THREE.Vector3()), dir: new THREE.Vector3(0, 1, 0), speed: 2.6, radius: d.L * 0.27 + 0.4, length: 4.5, grip: 0 });
    const reach = 1.4 + p.width * 2;
    for (const t of fx.targets) if (lineDist(d, t.pos) < reach * 0.6) fx.mark(t.object, (s) => (s.burn = Math.max(s.burn, 0.8)));
    fx.shake += 0.8 * p.shake;
    if (!fx.reduced) { fx.kick.addPunch(2.2, 0.12); fx.hitstop(0.05); }
    d.flash.add(0.12 * p.intensity);
    const L = fx.lights.get(d.light);
    if (L) { L.range = 6 + 3 * p.width; L.shadows = true; L.intensity = 9 * p.intensity; at(d, 0.3, 0, 0.05, L.pos); L.end = at(d, d.L - 0.3, 0, 0.05, new THREE.Vector3()); }
  };

  return {
    newCast: () => new Cast(),

    phase(s, fx, c, d, name: Phase) {
      const p = read(s);
      if (name === "charge") {
        retint(p);
        Object.assign(d, new Cast());
        d.em = emitters(fx.pool);
        layout(fx, c, p, d);
        c.durations.linger = p.hold + CLOSE + 0.8;
        d.crack = cracks.find((x) => !x.mesh.visible) ?? null;
        if (d.crack) d.crack.mesh.visible = true;
        setCrack(fx, d, p, 0, -1, 1, 0.3);
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) { L.range = 4; L.intensity = 0; L.shadows = false; L.color.copy(magmaCol(p)); }
      } else if (name === "impact") split(fx, c, p, d);
      else if (name === "done") {
        for (const s of d.lips) {
          const st = fx.spikes.get(s.h);
          if (st && st.seed === s.seed) fx.spikes.release(s.h);
          s.h = null;
        }
        if (d.crack) d.crack.mesh.visible = false;
        d.crack = null;
        fx.lights.release(d.light);
        d.light = null;
        for (const f of [d.shock, ...d.up]) if (f !== null) fx.pool.removeForce(f);
        d.shock = null;
        d.up = [null, null];
      }
    },

    update(s, fx, c, d, dt) {
      const p = read(s), L = fx.lights.get(d.light), e = d.em;
      if (!e) return;
      d.flash.apply(fx, dt);
      if (!d.split) {
        const k = c.t / c.durations.charge, front = smooth(k / 0.85);
        d.head.lerpVectors(d.A, d.B, front);
        setCrack(fx, d, p, front, -1, 1, 0.25 + 0.35 * k);
        d.splatT -= dt;
        if (d.splatT <= 0) {
          d.splatT = 0.035;
          splat(fx, d.A.x, d.A.z, 0.3, "line", 1.5, 0.25 * k, 0, c.seed % 97, d.head.x, d.head.z, 0.35);
        }
        for (const [x, n, vy] of [[e.pebbleLine, 520 * p.debris, 2.2], [e.seepLine, 300 * p.dust, 0.6], [e.emberLine, 160 * k, 1.2]] as [Emitter, number, number][]) {
          x.pos.copy(d.A).setY(0.05);
          x.end.copy(d.head).setY(0.05);
          x.vel.set(0, vy, 0);
          fx.pool.rate(x, n, dt);
        }
        fx.shake += dt * 2.2 * p.shake * (0.4 + k);
        if (L) { L.pos.copy(d.head).setY(0.25); L.intensity = 7 * p.intensity * k * (0.8 + 0.2 * Math.sin(c.age * 37)); }
        return;
      }
      d.te += dt;
      const te = d.te, hold = p.hold;
      for (let k = 0; k < SEGS; k++) if (!d.seg[k] && te >= ((k + 0.5) / SEGS) * p.unzip) { d.seg[k] = true; tear(fx, p, d, k); }
      const cl = smooth((te - hold) / CLOSE);
      d.close = 1 - smooth((te - hold - 0.25 * CLOSE) / (0.75 * CLOSE));
      d.heat = (1 - 0.4 * smooth((te - 0.8) / Math.max(hold - 0.8, 0.1))) * (1 - cl);
      const flick = 0.82 + 0.12 * Math.sin(c.age * 23 + c.seed) * Math.sin(c.age * 9.7) + 0.06 * Math.sin(c.age * 61);
      setCrack(fx, d, p, 1, te, d.close, d.heat * (0.94 + 0.06 * flick));
      if (d.crack && d.close <= 0) { d.crack.mesh.visible = false; d.crack = null; }
      for (const sl of d.lips) {
        const st = fx.spikes.get(sl.h);
        if (st && st.seed === sl.seed) st.heat = 0.45 * d.heat;
      }
      d.heatT -= dt;
      if (d.heatT <= 0 && d.heat > 0.05) { d.heatT = 0.3; splat(fx, d.A.x, d.A.z, 0.3, "line", 0, 0.12 * d.heat, 0.05, c.seed % 97, d.B.x, d.B.z, p.width * 1.4); }
      const on = d.heat * (1 - cl);
      for (let k = 0; k < VENTS; k++) {
        const v = d.vents[k];
        v.next -= dt;
        if (v.next > 0 || on < 0.05) continue;
        v.next = 0.35 + fx.rand() * 0.9;
        const ed = edgeAt(d, v.u, d.close);
        at(d, v.u, ed.c, 0.08, _a);
        e.ventSteam.pos.copy(_a); e.ventSteam.axis.set((fx.rand() - 0.5) * 0.3, 1, (fx.rand() - 0.5) * 0.3); e.ventSteam.sizeScale = 1.0 + 0.5 * on; fx.pool.burst(e.ventSteam, 14 * p.steam * on);
        if (fx.rand() < 0.45) {
          e.ventSpatter.pos.copy(_a); e.ventSpatter.axis.copy(e.ventSteam.axis); fx.pool.burst(e.ventSpatter, 26 * p.debris * on);
          if (fx.rand() < 0.5) { e.ventMagma.pos.copy(_a); e.ventMagma.axis.copy(UP).addScaledVector(d.N, fx.rand() < 0.5 ? -0.9 : 0.9); fx.pool.burst(e.ventMagma, 3 * p.debris); }
        }
      }
      const fz = smooth(te / 0.1) * (1 - smooth((te - 0.5) / 1.5)) * (1 - cl);
      if (fz > 0.01) {
        for (let k = 0; k < 4; k++) {
          const pulse = 0.5 + 0.5 * Math.sin(c.age * (5.3 + 1.7 * k) + k * 2.1 + d.offs * 20) * Math.sin(c.age * (2.9 + 0.8 * k) + k);
          const u0 = d.L * (0.06 + 0.22 * k), u1 = u0 + d.L * 0.22;
          at(d, u0, edgeAt(d, u0, 1).c, 0.05, _a);
          at(d, u1, edgeAt(d, u1, 1).c, 0.05, _b);
          e.fountainSeg.pos.copy(_a); e.fountainSeg.end.copy(_b);
          e.fountainSeg.vel.set(0, (3.2 + 4.2 * pulse) * Math.sqrt(fz) * (0.8 + 0.4 * p.intensity), 0);
          fx.pool.rate(e.fountainSeg, 520 * p.debris * fz * (0.5 + 0.5 * pulse), dt);
          e.fountainSeg.vel.y *= 0.3;
          fx.pool.rate(e.fountainSeg, 260 * p.debris * fz, dt);
        }
        e.gasLine.pos.copy(d.A).addScaledVector(d.T, 0.4).setY(0.9); e.gasLine.end.copy(d.B).addScaledVector(d.T, -0.4).setY(0.9); e.gasLine.vel.set(0, 2.2, 0);
        fx.pool.rate(e.gasLine, 70 * p.steam * fz, dt);
      }
      if (on > 0.02) {
        const cut = (x: Emitter, n: number, vy: number, y: number) => {
          x.pos.copy(d.A).addScaledVector(d.T, 0.4).setY(y);
          x.end.copy(d.B).addScaledVector(d.T, -0.4).setY(y);
          x.vel.set(0, vy, 0);
          fx.pool.rate(x, n, dt);
        };
        cut(e.steamLine, 26 * p.steam * on, 1.4, 0.06);
        cut(e.emberLine, 90 * on, 1.6, 0.06);
        if (p.haze > 0) cut(e.hazeLine, 70 * p.haze * on, 0.8, 0.35);
      }
      if (d.shock !== null) {
        d.shockT += dt;
        fx.pool.setForce(d.shock, { type: "shell", pos: at(d, d.L * 0.5, 0, 0.4, new THREE.Vector3()), radius: 0.5 + 9 * Math.pow(Math.min(d.shockT / 0.7, 1), 0.6), width: 1.5, strength: 28 * (1 - d.shockT / 0.7) });
        if (d.shockT > 0.7) { fx.pool.removeForce(d.shock); d.shock = null; }
      }
      for (let k = 0; k < 2; k++) {
        const f = d.up[k];
        if (f !== null) fx.pool.setForce(f, { type: "push", pos: at(d, d.L * (0.25 + 0.5 * k), 0, -0.3, new THREE.Vector3()), dir: new THREE.Vector3(0, 1, 0), speed: 2.6, radius: d.L * 0.27 + 0.4, length: 4.5, grip: 0.9 * on });
      }
      if (on > 0.3) for (const t of fx.targets) if (lineDist(d, t.pos) < p.width + 0.45) fx.mark(t.object, (st) => (st.burn = Math.max(st.burn, 0.7 * on)));
      if (L) L.intensity = Math.max(L.intensity * Math.exp(-dt / 0.25), 3.5 * p.intensity * on * flick);
    },
  };
}
