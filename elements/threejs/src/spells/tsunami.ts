// Tsunami for three.js games, after Ultra Elements' tsunami.js (the Z3D engine's version is
// spells/tsunami.rs): a swell rears into a wall of water, pitches its lip into a barrel over the
// target, plunges and runs on as a foaming bore that thins into a laced sheet. The sheet (a
// Catmull-Rom spline through 12 control points, each blended across 7 key poses) is built on the
// CPU each frame and shaded in TSL; the original's curtain, mane and plume meshes are drawn with
// the particle pool.

import * as THREE from "three/webgpu";
import { abs, attribute, cameraPosition, clamp, exp, float, floor, fract, frontFacing, fwidth, max, min, mix, normalize, positionWorld, refract, sqrt, vec2, vec3, vec4, viewportSharedTexture, uniform } from "three/tsl";
import type { Expr, FxShared } from "../fx";
import { Emitter } from "../pool";
import { premultipliedBlend } from "../scene";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import { bump, foamPattern, foamSurface, foamTexture, skyUp, waterLight, WaterLook, waterSurface, worldUV } from "../water";
import { noiseSampler } from "./water";

const NP = 12, NK = 7, NU = 64, NV = 88, MAX_WAVES = 4, G = 9.81, BACK = 1.35, NSEG = 4, S_CRASH = 3.55, DRAG = 0.35;
const TH = [0.02, 0.1, 0.25, 0.4, 0.45, 0.2, 0.03, 0.12, 0.25, 0.45, 0.35, 0.05];
const FO = [0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.1, 0.0, 0.0, 0.1, 0.7];
const POSES = [
  [[-1.4, 0], [-1.0, 0.02], [-0.65, 0.065], [-0.3, 0.115], [0, 0.14], [0.18, 0.137], [0.34, 0.128], [0.48, 0.115], [0.62, 0.095], [0.8, 0.065], [1.05, 0.03], [1.4, 0]],
  [[-1.15, 0], [-0.85, 0.13], [-0.55, 0.42], [-0.26, 0.76], [-0.04, 0.97], [0.12, 1.0], [0.24, 0.95], [0.27, 0.86], [0.26, 0.7], [0.22, 0.45], [0.3, 0.16], [0.62, 0]],
  [[-1.15, 0], [-0.85, 0.14], [-0.55, 0.45], [-0.24, 0.82], [0.04, 1.04], [0.4, 1.06], [0.66, 0.86], [0.52, 0.9], [0.3, 0.84], [0.16, 0.55], [0.22, 0.18], [0.55, 0]],
  [[-1.1, 0], [-0.8, 0.14], [-0.5, 0.45], [-0.2, 0.8], [0.1, 1.0], [0.58, 0.92], [0.86, 0.36], [0.74, 0.5], [0.5, 0.8], [0.2, 0.6], [0.22, 0.2], [0.5, 0]],
  [[-1.15, 0], [-0.85, 0.08], [-0.5, 0.22], [-0.15, 0.38], [0.25, 0.47], [0.8, 0.38], [1.12, 0.03], [1.0, 0.08], [0.75, 0.18], [0.5, 0.18], [0.45, 0.06], [0.6, -0.05]],
  [[-1.8, 0], [-1.3, 0.025], [-0.8, 0.055], [-0.3, 0.1], [0.3, 0.17], [0.9, 0.2], [1.3, 0.04], [1.18, 0.0], [1.0, -0.04], [0.85, -0.06], [0.75, -0.08], [0.95, -0.1]],
  [[-2.2, 0], [-1.7, 0.012], [-1.1, 0.022], [-0.5, 0.03], [0.2, 0.04], [0.9, 0.045], [1.45, 0.005], [1.3, -0.02], [1.1, -0.05], [0.9, -0.06], [0.75, -0.08], [0.95, -0.1]],
];
const TK = [-1.0, 0.0, 0.6, 1.1, 1.45, 1.7, 2.35, 6.0], SK = [0, 0.3, 1, 2, 3, 4, 5, 6], DK = [0, 0.04, 0.3, 0.6, 0.85, 1.0, 1.25, 1.35];

const clamp01 = (x: number) => (x < 0 ? 0 : x > 1 ? 1 : x);
const sstep = (a: number, b: number, x: number) => { const t = clamp01((x - a) / (b - a)); return t * t * (3 - 2 * t); };
const cr = (a: number, b: number, c: number, d: number, g: number) => 0.5 * (2 * b + (c - a) * g + (2 * a - 5 * b + 4 * c - d) * g * g + (3 * b - a - 3 * c + d) * g * g * g);
const taper = (u: number) => { const e = Math.abs(2 * u - 1); return Math.pow(Math.max(1 - e * e * e, 0), 0.6); };
const absorb = (x: number) => 0.048 + 0.104 * -Math.log(Math.max(x, 0.03));
function lerpKeys(keys: number[], vals: number[], t: number): number {
  if (t <= keys[0]) return vals[0];
  for (let i = 1; i < keys.length; i++) if (t < keys[i]) return vals[i - 1] + ((vals[i] - vals[i - 1]) * (t - keys[i - 1])) / (keys[i] - keys[i - 1]);
  return vals[vals.length - 1];
}
function launch(out: THREE.Vector3, from: THREE.Vector3, to: THREE.Vector3, t: number): THREE.Vector3 {
  const e = (1 - Math.exp(-DRAG * t)) / DRAG;
  out.subVectors(to, from).divideScalar(e);
  out.y += ((G / DRAG) * (t - e)) / e;
  return out;
}
function poses(curl: number): number[][][] {
  return POSES.map((pose, j) => {
    const cx = pose[4][0];
    return pose.map((q, i) => [i >= 5 && i <= 9 && j >= 1 && j <= 4 ? cx + (q[0] - cx) * curl : q[0], q[1]]);
  });
}
function pt(ps: number[][][], i: number, s: number): [number, number] {
  const sc = Math.min(Math.max(s, 0), NK - 1), k = Math.min(Math.floor(sc), NK - 2), f = sc - k;
  const a = ps[Math.max(k - 1, 0)][i], b = ps[k][i], c = ps[k + 1][i], d = ps[Math.min(k + 2, NK - 1)][i];
  return [cr(a[0], b[0], c[0], d[0], f), cr(a[1], b[1], c[1], d[1], f)];
}

interface Wave { O: THREE.Vector3; F: THREE.Vector3; S: THREE.Vector3; H: number; W: number; s: number; d: number; grow: number; fade: number; age: number; seedF: number }

const sst = (e0: number | Expr, e1: number | Expr, x: Expr) => {
  const t = clamp(x.sub(e0).div(float(e1).sub(e0)), 0, 1);
  return t.mul(t).mul(float(3).sub(t.mul(2)));
};

function waveMaterial(l: WaterLook, shared: FxShared, foamAmt: Expr): THREE.MeshBasicNodeMaterial {
  const info = attribute("aInfo", "vec4"), misc = attribute("aMisc", "vec4"), uvA = attribute("aUv", "vec2");
  const n3 = (p: Expr) => shared.noise3(p);
  const pw = positionWorld;
  const u = uvA.x, t = uvA.y, thick = info.x, s = info.y, hm = info.z, seed = info.w, fo0 = misc.x, diss = misc.y, wm = misc.z, age = misc.w;
  const sc = vec2(u.sub(0.5).mul(wm), t.mul(hm).mul(0.3));
  const vz = cameraPosition.sub(pw).length();
  const lip = sst(1.2, 2, s).mul(float(1).sub(sst(4, 4.8, s)));
  const dTip = abs(t.sub(6));
  const x = sc.x.div(0.3).add(n3(vec3(sc.x.mul(0.3), seed, 0.5)).mul(1.6));
  const cx = fract(x).sub(0.5);
  const hp = vec2(floor(x), seed.mul(31));
  // hash12 (Hoskins)
  const p3a = fract(vec3(hp.x, hp.y, hp.x).mul(0.1031));
  const p3 = p3a.add(p3a.dot(p3a.yzx.add(33.33)));
  const hl = fract(p3.x.add(p3.y).mul(p3.z));
  const len = hl.mul(hl).mul(0.16).add(0.03).mul(lip).mul(float(1).sub(sst(3, 3.5, s)));
  const q = clamp(dTip.div(max(len, 1e-3)), 0, 1);
  const fing = dTip.lessThan(len).select(mix(0.12, 0.5, sqrt(q)).mul(hl.mul(0.4).add(0.6)).sub(abs(cx)).mul(3), float(1));
  const nb = n3(vec3(sc.mul(0.07), seed.mul(0.37).add(age.mul(0.012))));
  const thr = mix(-0.2, 1.05, max(sst(4.9, 6, s).mul(0.55), diss));
  const m = min(fing, nb.sub(thr).mul(3));
  const cov0 = clamp(m.div(max(fwidth(m), 1e-4)).add(0.5), 0, 1).mul(sst(0, 0.03, min(u, float(1).sub(u))));
  const vd = normalize(cameraPosition.sub(pw));
  const nA = normalize(attribute("normal", "vec3"));
  const n0 = frontFacing.select(nA, nA.negate());
  const faceK = sst(7, 8.5, t).mul(float(1).sub(sst(3.2, 3.8, s)));
  const h = n3(vec3(sc.x.mul(0.1), sc.y.mul(mix(0.05, 0.1, faceK)).sub(age.mul(0.08)), seed.mul(0.21))).mul(0.6)
    .add(n3(vec3(sc.x.mul(0.3), sc.y.mul(mix(0.12, 0.3, faceK)).sub(age.mul(0.25)), seed.mul(0.21).add(0.5))).mul(0.3))
    .add(n3(vec3(sc.x.mul(1.1), sc.y.mul(mix(0.35, 1.1, faceK)).sub(age.mul(0.6)), seed.mul(0.21).add(0.25))).mul(0.12));
  const n = bump(pw, n0, h.mul(0.2).mul(float(1).sub(sst(3, 4, s).mul(0.85))).mul(float(1).sub(faceK.mul(0.7))).mul(sst(1.5, 6, vz)));
  const rd = refract(vd.negate(), n, 1 / 1.33);
  let refr: Expr = viewportSharedTexture(clamp(worldUV(pw.add(rd.mul(thick.mul(0.4).add(0.25)))), 0.001, 0.999)).rgb;
  const cov = cov0.mul(sst(0.4, 1.5, vz));
  const tipThin = float(1).sub(sst(0, 0.35, dTip)).mul(lip);
  const bodyPath = float(1).sub(sst(4.3, 5.4, s)).mul(sst(0.2, 1.4, t)).mul(float(1).sub(sst(9.6, 10.8, t))).mul(float(1).sub(tipThin));
  const lipGlow = float(1).sub(sst(0, 0.8, abs(t.sub(6)))).mul(lip).mul(float(1).sub(sst(3.3, 3.8, s))).mul(exp(thick.mul(-1.5)));
  const luma = (c: Expr) => c.dot(vec3(0.2126, 0.7152, 0.0722));
  refr = mix(refr, vec3(luma(refr)), tipThin.mul(0.6));
  const soup = sst(3.4, 4, s).mul(float(1).sub(sst(5.2, 6, s))).mul(float(1).sub(sst(10, 18, vz)));
  const gain = shared.gain;
  refr = refr.mul(float(1).sub(bodyPath)).mul(float(1).sub(soup.mul(0.85))).mul(min(1, gain.mul(4).div(max(luma(refr), 1e-6))));
  let col: Expr = waterSurface(pw, n, vd, refr, thick.mul(2).add(bodyPath.mul(hm).mul(3)).add(soup.mul(3)), max(pw.y, 0).mul(0.25).mul(float(1).sub(bodyPath.mul(0.95))), lipGlow, soup.mul(0.2).add(0.03), l, gain);
  const brk = sst(0.9, 2.6, s), bore = sst(3.3, 4.5, s);
  const crestD = fo0.mul(mix(0.25, 1, brk));
  const sx = sc.x.add(n3(vec3(sc.x.mul(0.05), sc.y.mul(0.02), seed.mul(0.3))).mul(1.6));
  const l1 = float(1).sub(abs(n3(vec3(sx.mul(0.2), sc.y.mul(0.012).sub(age.mul(0.01)), seed.mul(0.5).add(0.25))).mul(2).sub(1)));
  const scuff = sst(0.52, 0.66, n3(vec3(sc.x.mul(0.05), sc.y.mul(0.04), seed.mul(0.7).add(0.4))));
  const face = sst(6.6, 8.2, t).mul(float(1).sub(sst(10.6, 11, t))).mul(float(1).sub(sst(2.7, 3.4, s))).mul(sst(2, 6, vz));
  const streakD = sst(0.86, 0.97, l1).mul(scuff).mul(face).mul(0.45).mul(mix(0.5, 1, brk));
  const boreD = bore.mul(mix(0.8, 1.7, sst(2, 5, t))).mul(mix(1, 0.45, sst(4.8, 6, s)));
  const tipD = max(float(1).sub(sst(0, 0.3, dTip)).mul(1.2), float(1).sub(sst(0, 0.8, dTip)).mul(sst(2.6, 3.3, s)).mul(1.3)).mul(lip);
  const dens = max(max(crestD, boreD), tipD).add(streakD).mul(foamAmt);
  const fp = foamPattern(sc, vec2(0, bore.mul(-2.5).sub(1)), shared.time);
  const water = mix(col, l.foamTint.mul(0.25).mul(luma(skyUp().add(waterLight.sunColor.mul(max(waterLight.sunDir.y, 0))))).mul(gain), soup.mul(0.8));
  col = foamSurface(col, pw, n, vd, dens, fp.x, fp.y, l, gain).rgb;
  const a = vec3(sc.x.mul(0.3), sc.y.add(age.mul(bore.mul(2.5).add(1))).mul(0.09), seed.mul(0.7).add(age.mul(0.04)));
  const m2 = n3(a.mul(vec3(3.1, 3.1, 2)).add(vec3(0.31, 0.17, age.mul(0.1))));
  const mm = clamp(n3(a).mul(0.6).add(m2.mul(0.4)).sub(0.6).mul(2.5).add(0.5), 0, 1);
  const th0 = mix(0.25, 0.5, sst(3.9, 5.2, s));
  const cs = min(float(0.1).add(sst(0.62, 0.8, m2).mul(0.3)).add(sst(th0, th0.add(0.04), mm).mul(0.25)).add(sst(th0.add(0.06), th0.add(0.22), mm).mul(0.45)), 1);
  col = mix(water, col, mix(1, cs, soup));
  const mat = new THREE.MeshBasicNodeMaterial();
  mat.colorNode = vec4(col.mul(cov), cov);
  mat.side = THREE.DoubleSide;
  mat.fog = false;
  mat.lights = false;
  premultipliedBlend(mat);
  return mat;
}

class WaveMesh {
  readonly mesh: THREE.Mesh;
  readonly look = new WaterLook();
  readonly foam = uniform(1);
  private readonly geo = new THREE.BufferGeometry();
  private readonly pos = new Float32Array((NU + 1) * (NV + 1) * 3);
  private readonly nrm = new Float32Array((NU + 1) * (NV + 1) * 3);
  private readonly uv = new Float32Array((NU + 1) * (NV + 1) * 2);
  private readonly info = new Float32Array((NU + 1) * (NV + 1) * 4);
  private readonly misc = new Float32Array((NU + 1) * (NV + 1) * 4);

  constructor(scene: THREE.Scene, shared: FxShared) {
    const idx: number[] = [];
    for (let j = 0; j < NV; j++) for (let i = 0; i < NU; i++) { const a = j * (NU + 1) + i, c = a + NU + 1; idx.push(a, a + 1, c + 1, a, c + 1, c); }
    this.geo.setIndex(idx);
    for (const [n, a, k] of [["position", this.pos, 3], ["normal", this.nrm, 3], ["aUv", this.uv, 2], ["aInfo", this.info, 4], ["aMisc", this.misc, 4]] as const) {
      const at = new THREE.BufferAttribute(a, k);
      at.setUsage(THREE.DynamicDrawUsage);
      this.geo.setAttribute(n, at);
    }
    this.mesh = new THREE.Mesh(this.geo, waveMaterial(this.look, shared, this.foam));
    this.mesh.frustumCulled = false;
    this.mesh.visible = false;
    this.mesh.renderOrder = 5;
    scene.add(this.mesh);
  }

  build(sh: Sheet, diss: number): void {
    const P: THREE.Vector3[] = [];
    const E: number[][] = [];
    for (let j = 0; j <= NV; j++) for (let i = 0; i <= NU; i++) { const r = sh.pos(i / NU, j / NV); P.push(r.p); E.push([r.th, r.fo, r.su, r.hu]); }
    const w = sh.width(), pu = new THREE.Vector3(), pv = new THREE.Vector3(), n = new THREE.Vector3();
    for (let j = 0; j <= NV; j++) for (let i = 0; i <= NU; i++) {
      const o = j * (NU + 1) + i, p = P[o];
      if (i < NU) pu.subVectors(P[o + 1], p); else pu.subVectors(p, P[o - 1]);
      if (j < NV) pv.subVectors(P[o + NU + 1], p); else pv.subVectors(p, P[o - NU - 1]);
      n.crossVectors(pu, pv);
      if (n.lengthSq() > 1e-14) n.normalize(); else n.set(0, 1, 0);
      const [th, fo, su, hu] = E[o];
      this.pos.set([p.x, p.y, p.z], o * 3);
      this.nrm.set([n.x, n.y, n.z], o * 3);
      this.uv.set([i / NU, (j / NV) * (NP - 1)], o * 2);
      this.info.set([th * hu * (1 - 0.65 * sstep(4, 5.5, su)), su, Math.max(hu, 0.05), sh.w.seedF], o * 4);
      this.misc.set([fo, diss, w, sh.w.age], o * 4);
    }
    for (const nm of ["position", "normal", "aUv", "aInfo", "aMisc"]) (this.geo.getAttribute(nm) as THREE.BufferAttribute).needsUpdate = true;
  }
}

class Sheet {
  constructor(readonly ps: number[][][], readonly w: Wave, readonly peel: number, readonly n3: (x: number, y: number, z: number, ch?: number) => number, readonly c3: (x: number, y: number, z: number, ch?: number) => number) {}
  phaseAt(u: number, s: number): number {
    const seed = this.w.seedF, brk = sstep(0.8, 2, s) * (1 - sstep(4.5, 5.5, s));
    const jit = (0.07 * Math.sin(u * 7.3 + seed * Math.PI * 2) + 0.05 * Math.sin(u * 17.9 + seed * 11) + 0.03 * Math.sin(u * 31.1 + seed * 4)) * brk;
    return Math.max(s + this.peel * (u - 0.5) + jit, 0);
  }
  width(): number {
    return this.w.W * (1 + 0.25 * sstep(3, 6, this.w.s));
  }
  hu(u: number): number {
    return this.w.H * this.w.grow * taper(u) * (1 + 0.07 * Math.sin(u * 7 + this.w.seedF * Math.PI * 2));
  }
  pos(u: number, v: number): { p: THREE.Vector3; th: number; fo: number; su: number; hu: number } {
    const w = this.w, e = 2 * u - 1, su = this.phaseAt(u, w.s), hu = this.hu(u);
    const t = clamp01(v) * (NP - 1), i = Math.min(Math.floor(t), NP - 2), g = t - i;
    const a = pt(this.ps, Math.max(i - 1, 0), su), b = pt(this.ps, i, su), c = pt(this.ps, i + 1, su), d = pt(this.ps, Math.min(i + 2, NP - 1), su);
    let x = cr(a[0], b[0], c[0], d[0], g), y = cr(a[1], b[1], c[1], d[1], g);
    const W = this.width();
    const k = sstep(0.3, 1, su) * (y <= 2 ? 1 : 0) * (1 - 0.7 * sstep(7.8, 9.3, t) * (1 - sstep(3.2, 3.8, su)));
    const nq = [u * W * 0.11, t * 0.09 - w.age * 0.12, w.seedF];
    let lx = (this.n3(nq[0], nq[1], nq[2]) - 0.5) * 0.09 * k, ly = (this.n3(nq[0] + 0.37, nq[1], nq[2] + 0.53) - 0.5) * 0.09 * k;
    const churn = sstep(3.3, 4.3, su) * (1 - sstep(5, 6, su));
    if (churn > 0) {
      const ncx = u * W * 0.16, ncy = t * 0.15 - w.age * 0.3, ncz = w.seedF + 0.5;
      lx += (this.c3(ncx, ncy, ncz, 0) * 2 - 1) * 0.05 * churn;
      ly += (this.c3(ncx, ncy, ncz, 1) * 2 - 1) * 0.05 * churn;
      ly += (this.c3(u * W * 0.15, t * 0.2, w.seedF * 3 + w.age * 0.3, 0) * 2 - 1) * 0.05 * churn;
    }
    const lk = sstep(-0.02, 0.06, y);
    x += lx * lk; y += ly * lk;
    const along = w.d - 0.35 * w.H * e * e + x * hu, side = e * 0.5 * W;
    const p = new THREE.Vector3(w.O.x + w.F.x * along + w.S.x * side, w.O.y + y * hu, w.O.z + w.F.z * along + w.S.z * side);
    return { p, th: TH[i] + (TH[i + 1] - TH[i]) * g, fo: FO[i] + (FO[i + 1] - FO[i]) * g, su, hu };
  }
  at(u: number, i: number, out: THREE.Vector3): number {
    const w = this.w, e = 2 * u - 1, su = this.phaseAt(u, w.s), hu = this.hu(u), q = pt(this.ps, i, su), W = this.width();
    const along = w.d - 0.35 * w.H * e * e + q[0] * hu, side = e * 0.5 * W;
    out.set(w.O.x + w.F.x * along + w.S.x * side, w.O.y + q[1] * hu, w.O.z + w.F.z * along + w.S.z * side);
    return su;
  }
}

interface Look { height: number; width: number; speed: number; curl: number; peel: number; angle: number; foam: number; spray: number; mist: number; wetness: number; clarity: number; tint: THREE.Color; foamColor: THREE.Color }
function look(s: Table): Look {
  return {
    height: number(s, "height", 6), width: number(s, "width", 13), speed: number(s, "speed", 1), curl: number(s, "curl", 1), peel: number(s, "peel", 1), angle: number(s, "angle", -60),
    foam: number(s, "foam", 1), spray: number(s, "spray", 1), mist: number(s, "mist", 1), wetness: number(s, "wetness", 1), clarity: number(s, "clarity", 1),
    tint: colour(s, "tint", "#2fe4ff"), foamColor: colour(s, "foam_color", "#f2f6f7"),
  };
}

class Cast {
  slot: number | null = null;
  w: Wave = { O: new THREE.Vector3(), F: new THREE.Vector3(), S: new THREE.Vector3(), H: 6, W: 13, s: 0, d: 0, grow: 0, fade: 0, age: 0, seedF: 0 };
  src = new THREE.Vector3();
  tau = 0; crashed = false; seg = 0; splat = 0; mask = 0; wetTarget: number | null = null;
  light: number | null = null; force: number | null = null;
  e: { drops: Emitter; spray: Emitter; mist: Emitter; beads: Emitter; welling: Emitter; drip: Emitter } | null = null;
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _c = new THREE.Vector3();

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const k = (n: string) => fx.pool.kind(`water.${n}`) ?? 0;
  const proto = {
    drops: new Emitter(k("drop"), "line", 0.15, 1.2, 0), spray: new Emitter(k("spray"), "line", 0.3, 0.8, 0), mist: new Emitter(k("mist"), "line", 0.4, 0.5, 0),
    beads: new Emitter(k("drop"), "disk", 1, 0.12, 0), welling: new Emitter(k("spray"), "ring", 1.5, 0.4, 0), drip: new Emitter(k("drop"), "line", 0.3, 0.15, 0),
  };
  const n3 = noiseSampler(fx.shared), c3 = noiseSampler(fx.shared, true);
  foamTexture();
  const waves = Array.from({ length: MAX_WAVES }, () => new WaveMesh(fx.scene, fx.shared));
  const busy = waves.map(() => false);
  const sheet = (d: Cast, l: Look) => new Sheet(poses(l.curl), d.w, l.peel, n3, c3);

  const optics = (l: Look, wl: WaterLook, foam: Expr) => {
    const t = l.tint;
    (wl.absorption.value as THREE.Vector3).set(absorb(t.r), absorb(t.g), absorb(t.b)).multiplyScalar(1 / l.clarity);
    wl.roughness.value = 0.03;
    (wl.scatter.value as THREE.Vector3).set(t.r * 0.02, t.g * 0.056, t.b * 0.085);
    (wl.foamTint.value as THREE.Vector3).set(t.r * 0.25 + 0.58, t.g * 0.25 + 0.58, t.b * 0.25 + 0.58);
    (wl.foamColor.value as THREE.Vector3).set(l.foamColor.r, l.foamColor.g, l.foamColor.b);
    wl.sss.value = 1.6;
    wl.turbidity.value = 0.3 / l.clarity;
    foam.value = l.foam;
  };

  const step = (fx: Fx, c: CastCtx, d: Cast, dt: number, l: Look) => {
    const w = d.w, H = w.H, tau = d.tau, sp = l.speed;
    w.s = lerpKeys(TK, SK, tau * sp);
    w.d = lerpKeys(TK, DK, tau * sp) * H;
    w.grow = tau < 0 ? sstep(-1, -0.15, tau * sp) : 1;
    w.fade = sstep(4.6, 6, tau * sp);
    const s = w.s, sh = sheet(d, l), e = d.e!;
    const j = d.seg, u0 = 0.06 + (0.88 * j) / NSEG, u1 = 0.06 + (0.88 * (j + 1)) / NSEG, um = 0.5 * (u0 + u1);
    d.seg = (d.seg + 1) % NSEG;
    const sdt = dt * NSEG, wgt = taper(um);
    const su = sh.at(um, 6, _c);
    if (tau >= 0) {
      if (su > 1.3 && su < 3.4) {
        sh.at(u0, 6, e.drops.pos); sh.at(u1, 6, e.drops.end);
        e.drops.vel.copy(w.F).multiplyScalar(3 + 2 * sp).y += su < 2.5 ? 1.5 : -1;
        e.drops.radial = 1.2; e.drops.sizeScale = 2.2; e.drops.spread = 1.6;
        fx.pool.rate(e.drops, 900 * l.spray * wgt, sdt);
        e.spray.pos.copy(e.drops.pos); e.spray.end.copy(e.drops.end); e.spray.vel.copy(w.F).multiplyScalar(2.5).y += 0.6; e.spray.sizeScale = 1.6; e.spray.radial = 0.8;
        fx.pool.rate(e.spray, 45 * l.spray * wgt, sdt);
      }
      if (su > 3.3 && su < 4.4) {
        const kk = clamp01(1 - Math.abs(su - 3.75) / 0.6);
        sh.at(u0, 6, e.drops.pos); sh.at(u1, 6, e.drops.end);
        e.drops.pos.y = e.drops.end.y = 0.15;
        e.drops.vel.copy(w.F).multiplyScalar(3).y += 6.5; e.drops.radial = 2.5; e.drops.sizeScale = 2.4; e.drops.spread = 2.4;
        fx.pool.rate(e.drops, 3200 * l.spray * wgt * kk, sdt);
        e.spray.pos.copy(e.drops.pos).y += 0.4; e.spray.end.copy(e.drops.end).y += 0.4; e.spray.vel.copy(w.F).multiplyScalar(2).y += 4.6; e.spray.sizeScale = 2.4; e.spray.radial = 1.2;
        fx.pool.rate(e.spray, 120 * l.spray * wgt * kk, sdt);
      }
      if (su > 4.2 && s < 5.6) {
        const kk = 1 - sstep(4.8, 5.6, su);
        sh.at(u0, 5, e.drops.pos); sh.at(u1, 5, e.drops.end);
        e.drops.vel.copy(w.F).multiplyScalar(4.5 * sp).y += 2.5; e.drops.radial = 1.5; e.drops.sizeScale = 1.8; e.drops.spread = 1.5;
        fx.pool.rate(e.drops, 500 * l.spray * wgt * kk, sdt);
      }
      if (su > 3.6 && su < 5.2) {
        sh.at(u0, 4, e.spray.pos); sh.at(u1, 4, e.spray.end);
        e.spray.vel.copy(w.F).multiplyScalar(-1.2).y += 1.4; e.spray.sizeScale = 2; e.spray.radial = 0.7;
        fx.pool.rate(e.spray, 30 * l.spray * wgt * (1 - sstep(4.6, 5.2, su)), sdt);
      } else if (su > 1 && su < 3.6) {
        sh.at(u0, 4, e.mist.pos); sh.at(u1, 4, e.mist.end);
        e.mist.vel.copy(w.F).multiplyScalar(-0.8).y += 1.2; e.mist.sizeScale = 1.4;
        fx.pool.rate(e.mist, 10 * l.mist * wgt, sdt);
      }
      if (su > 4.8) {
        sh.at(u0, 3, e.mist.pos); sh.at(u1, 3, e.mist.end);
        e.mist.pos.y = e.mist.end.y = 0.25;
        e.mist.vel.copy(w.F).multiplyScalar(0.8).y += 0.15; e.mist.sizeScale = 1.6;
        fx.pool.rate(e.mist, 14 * l.mist * wgt * (1 - w.fade), sdt);
      }
    }
    if (!d.crashed && s >= S_CRASH) {
      d.crashed = true;
      sh.at(0.5, 6, _a);
      _a.y = 0;
      fx.ground.splat({ x: _a.x, z: _a.z, radius: 0.8 * H, wet: l.wetness, pattern: "noise", seed: (c.seed + 7) % 1000 });
      fx.impacts.add("wet", _a, 0.9 * H, 1, 8, l.tint.clone().lerp(new THREE.Color(1, 1, 1), 0.55));
      fx.shake += 0.7;
      if (!fx.reduced) { fx.kick.addPunch(2.2, 0.12); fx.hitstop(0.05); }
      const L = fx.lights.get(d.light);
      if (L) L.intensity = Math.max(L.intensity, 30);
    }
    if (tau > 0.1 && s < 5.8) {
      const fr = s < 3.5 ? 11 : 6;
      d.splat -= dt;
      if (d.splat <= 0) {
        d.splat = 0.1;
        sh.at(0.1, fr, _a); sh.at(0.9, fr, _b);
        fx.ground.splat({ x: _a.x, z: _a.z, x2: _b.x, z2: _b.z, width: 0.12 * H, radius: 0.12 * H, wet: 0.45 * l.wetness, pattern: "line", seed: (c.seed + tau * 97) % 1000 });
      }
      fx.targets.forEach((t, i) => {
        const v = _b.subVectors(t.pos, w.O), lat = v.dot(w.S) / (0.5 * w.W);
        if (Math.abs(lat) > 0.9) return;
        sh.at(0.5 + 0.5 * lat, fr, _a);
        if (v.dot(w.F) - _c.subVectors(_a, w.O).dot(w.F) > 0.3) return;
        fx.mark(t.object, (st) => (st.wet = 1));
        if (!(d.mask & (1 << i)) && s > 0.6) { d.mask |= 1 << i; d.wetTarget = i; }
      });
    }
    if (d.force !== null) {
      if (tau < 0) fx.pool.setForce(d.force, { type: "attract", pos: new THREE.Vector3(w.O.x, 0.6, w.O.z), strength: 35 * w.grow, softening: 1.2, swallow: 0.35, reach: 1.6 * H });
      else {
        sh.at(0.5, s < 3.5 ? 10 : 5, _a);
        _a.addScaledVector(w.F, -1.5).y = 0.4;
        fx.pool.setForce(d.force, { type: "push", pos: _a.clone(), dir: w.F.clone(), speed: 7 * sp * (1 - w.fade), radius: 0.45 * w.W, length: 3.5, grip: 2.5 });
      }
    }
    const L = fx.lights.get(d.light);
    if (L) {
      sh.at(0.5, 8, L.pos);
      L.pos.y = Math.max(L.pos.y, 0.6 * H * w.grow) + 0.4;
      const target = tau < 0 ? 6 * w.grow : s < 3.3 ? 6 + 10 * sstep(0.3, 2.8, s) : 16 * (1 - sstep(3.3, 3.8, s)) + 3 * (1 - w.fade) * sstep(4.8, 5.5, s);
      L.intensity += (target - L.intensity) * (1 - Math.exp(-dt * 6));
      L.range = 2.4 * H;
    }
  };

  const release = (fx: Fx, d: Cast) => {
    if (d.slot !== null) { busy[d.slot] = false; waves[d.slot].mesh.visible = false; d.slot = null; }
    fx.lights.release(d.light); d.light = null;
    if (d.force !== null) fx.pool.removeForce(d.force);
    d.force = null;
  };

  return {
    newCast: () => new Cast(),
    phase(s: Table, fx: Fx, c: CastCtx, d: Cast, p: Phase): void {
      const l = look(s);
      if (p === "charge") {
        release(fx, d);
        const slot = busy.indexOf(false);
        d.slot = slot >= 0 ? slot : null;
        if (d.slot !== null) busy[d.slot] = true;
        d.e = { drops: proto.drops.clone(), spray: proto.spray.clone(), mist: proto.mist.clone(), beads: proto.beads.clone(), welling: proto.welling.clone(), drip: proto.drip.clone() };
        const w = d.w;
        w.age = 0; d.tau = -c.durations.charge; d.mask = 0; d.crashed = false; d.seg = 0; d.splat = 0; d.wetTarget = null;
        w.seedF = (c.seed % 997) / 997; w.H = l.height; w.W = l.width;
        w.F.set(c.from.x - c.to.x, 0, c.from.z - c.to.z);
        if (w.F.lengthSq() < 1e-6) w.F.set(0, 0, 1);
        w.F.normalize().applyAxisAngle(new THREE.Vector3(0, 1, 0), THREE.MathUtils.degToRad(l.angle));
        w.S.set(-w.F.z, 0, w.F.x);
        w.O.set(c.to.x, 0, c.to.z).addScaledVector(w.F, -BACK * w.H);
        d.src.copy(w.O).addScaledVector(w.S, 0.6 * w.W).addScaledVector(w.F, 1.5);
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) { L.range = 2.4 * w.H; L.intensity = 0; L.color.copy(l.tint).lerp(new THREE.Color(1, 1, 1), 0.55); L.pos.copy(w.O); L.end = null; }
        d.force = fx.pool.addForce({ type: "attract", pos: w.O.clone(), strength: 0, softening: 1.2, swallow: 0, reach: 0.1 });
        fx.ground.splat({ x: w.O.x, z: w.O.z, radius: 0.7 * w.H, wet: 0.35 * l.wetness, pattern: "noise", seed: (c.seed + 3) % 1000 });
        fx.shake += 0.18;
      } else if (p === "release") {
        const sh = sheet(d, l), e = d.e!;
        sh.at(0.2, 4, e.drops.pos); sh.at(0.8, 4, e.drops.end);
        e.drops.vel.set(0, 4, 0).add(d.w.F); e.drops.radial = 2; e.drops.sizeScale = 2; e.drops.spread = 2;
        fx.pool.burst(e.drops, 900 * l.spray);
        e.spray.pos.copy(e.drops.pos); e.spray.end.copy(e.drops.end); e.spray.vel.set(0, 3, 0); e.spray.sizeScale = 2; e.spray.radial = 1;
        fx.pool.burst(e.spray, 50 * l.spray);
        fx.shake += 0.3;
      } else if (p === "done") release(fx, d);
    },
    update(s: Table, fx: Fx, c: CastCtx, d: Cast, dt: number): void {
      const l = look(s), w = d.w, e = d.e!;
      w.age += dt;
      d.tau = c.phase === "charge" ? c.t - c.durations.charge : c.phase === "impact" || c.phase === "release" ? c.t : c.durations.impact + c.t;
      step(fx, c, d, dt, l);
      if (c.phase === "charge") {
        const kk = c.t / c.durations.charge;
        if (kk < 0.8) {
          const T = Math.max(c.durations.charge - c.t + 0.15, 0.25);
          launch(e.beads.vel, d.src, _a.set(w.O.x, 0.3 * w.H * w.grow + 0.2, w.O.z), T);
          e.beads.pos.copy(d.src); e.beads.radius = 1; e.beads.sizeScale = 1.6; e.beads.lifeScale = T / 0.9 / 1.25;
          fx.pool.rate(e.beads, 700 * l.spray, dt);
        }
        e.welling.pos.set(w.O.x, 0.1, w.O.z); e.welling.radius = 0.25 * w.H * (0.4 + kk); e.welling.vel.set(0, 1.6, 0); e.welling.radial = 0.8; e.welling.sizeScale = 1.4;
        fx.pool.rate(e.welling, 40 * l.mist * kk, dt);
      } else if (c.phase === "linger" && d.wetTarget !== null) {
        const t = fx.targets[d.wetTarget];
        if (t) {
          const kk = 1 - c.t / c.durations.linger;
          e.drip.pos.set(t.pos.x, t.top - 0.25, t.pos.z); e.drip.end.set(t.pos.x, t.pos.y + 0.5, t.pos.z); e.drip.vel.set(0, -0.3, 0); e.drip.lifeScale = 0.8;
          fx.pool.rate(e.drip, 60 * kk, dt);
        }
      }
      if (d.slot !== null) {
        const wm = waves[d.slot];
        optics(l, wm.look, wm.foam);
        wm.build(sheet(d, l), w.fade);
        wm.mesh.visible = w.grow > 0.001;
      }
    },
  };
}
