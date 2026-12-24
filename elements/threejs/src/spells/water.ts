// Water: Tidal Lance and Geyser for three.js games, after Ultra Elements' water.js (the Z3D
// engine's version is spells/water.rs). The stream is a ballistic tube (built on the CPU here with
// the original's own maths: every ring is the water after tau seconds of free flight), the fluid
// (fx.water) takes over where it lands, droplets are little lenses torn off it, and ripple rings
// run across the wet floor.

import * as THREE from "three/webgpu";
import {
  attribute, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, cross, dot, exp, float, fwidth, max, mix, normalize, pow, refract,
  reflect, screenSize, sqrt, texture, uniform, varying, vec2, vec3, vec4, viewportSharedTexture, positionWorld, normalWorld,
} from "three/tsl";
import type { Expr, FxShared } from "../fx";
import { Emitter } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import { premultipliedBlend } from "../scene";
import type { Table } from "../toml";
import { bump, env, foamPattern, foamSurface, foamTexture, skyUp, waterLight, WaterLook, waterSurface, worldUV, type WaterDomain } from "../water";

const G = 9.81;
const MAX_RINGS = 8;
const PER_CAST = 6;
const SLOTS = 2;
const BEAD_SLOTS = 4;
const BEAD_N = 1200;
const NU = 16, NV = 96;
const DOME = 0.26;
const DOWNWIND = new THREE.Vector3(1, 0, 0.3).normalize();
const DRAG = 0.35;

const clamp01 = (x: number) => (x < 0 ? 0 : x > 1 ? 1 : x);
const sstep = (a: number, b: number, x: number) => { const t = clamp01((x - a) / (b - a)); return t * t * (3 - 2 * t); };
const absorb = (x: number) => 0.048 + 0.104 * -Math.log(Math.max(x, 0.03));

function launch(out: THREE.Vector3, from: THREE.Vector3, to: THREE.Vector3, t: number): THREE.Vector3 {
  const e = (1 - Math.exp(-DRAG * t)) / DRAG;
  out.subVectors(to, from).divideScalar(e);
  out.y += ((G / DRAG) * (t - e)) / e;
  return out;
}
const lob = (out: THREE.Vector3, from: THREE.Vector3, to: THREE.Vector3, t: number) => out.subVectors(to, from).divideScalar(t).add(_y.set(0, 0.5 * G * t, 0));
const _y = new THREE.Vector3();

// --- the baked noise, sampled on the CPU (the same field the shaders' noise3 reads) ---------------

export function noiseSampler(shared: FxShared, curl = false): (x: number, y: number, z: number, ch?: number) => number {
  const img = (curl ? shared.curlTexture : shared.noiseTexture).image as { data: Uint8Array; width: number };
  return (x, y, z, ch = 0) => {
    const n = img.width, d = img.data;
    const fx = x * n - 0.5, fy = y * n - 0.5, fz = z * n - 0.5;
    const ix = Math.floor(fx), iy = Math.floor(fy), iz = Math.floor(fz), tx = fx - ix, ty = fy - iy, tz = fz - iz;
    let s = 0;
    for (let c = 0; c < 8; c++) {
      const ox = c & 1, oy = (c >> 1) & 1, oz = c >> 2;
      const xx = (((ix + ox) % n) + n) % n, yy = (((iy + oy) % n) + n) % n, zz = (((iz + oz) % n) + n) % n;
      s += d[((zz * n + yy) * n + xx) * 4 + ch] * (ox ? tx : 1 - tx) * (oy ? ty : 1 - ty) * (oz ? tz : 1 - tz);
    }
    return s / 255;
  };
}

// --- one stream instance: the original's STREAM_FUNCS and surf() on the CPU -------------------

interface Inst { a: THREE.Vector4; b: THREE.Vector4; c: THREE.Vector4; d: THREE.Vector4; e: THREE.Vector4 }

class StreamMesh {
  readonly mesh: THREE.Mesh;
  readonly look = new WaterLook();
  private readonly pos = new Float32Array((NU + 1) * (NV + 1) * 3);
  private readonly nrm = new Float32Array((NU + 1) * (NV + 1) * 3);
  private readonly loc = new Float32Array((NU + 1) * (NV + 1) * 3);
  private readonly side = new Float32Array((NU + 1) * (NV + 1) * 3);
  private readonly tan = new Float32Array((NU + 1) * (NV + 1) * 3);
  private readonly info = new Float32Array((NU + 1) * (NV + 1) * 4);
  private readonly mode = new Float32Array((NU + 1) * (NV + 1) * 2);
  private readonly geo = new THREE.BufferGeometry();

  constructor(scene: THREE.Scene, shared: FxShared, readonly noise3: (x: number, y: number, z: number) => number) {
    const idx: number[] = [];
    for (let j = 0; j < NV; j++) for (let i = 0; i < NU; i++) {
      const a = j * (NU + 1) + i, c = a + NU + 1;
      idx.push(a, c + 1, a + 1, a, c, c + 1);
    }
    this.geo.setIndex(idx);
    for (const [name, arr, k] of [["position", this.pos, 3], ["normal", this.nrm, 3], ["aLocal", this.loc, 3], ["aSide", this.side, 3], ["aTangent", this.tan, 3], ["aInfo", this.info, 4], ["aMode", this.mode, 2]] as const) {
      const at = new THREE.BufferAttribute(arr, k);
      at.setUsage(THREE.DynamicDrawUsage);
      this.geo.setAttribute(name, at);
    }
    this.mesh = new THREE.Mesh(this.geo, streamMaterial(this.look, shared));
    this.mesh.frustumCulled = false;
    this.mesh.visible = false;
    this.mesh.renderOrder = 5;
    scene.add(this.mesh);
  }

  set(st: Inst): void {
    const n3 = this.noise3;
    const sp = Math.max(Math.hypot(st.b.x, st.b.y, st.b.z), 1e-3);
    const t0 = new THREE.Vector3(st.b.x, st.b.y, st.b.z).divideScalar(sp);
    const S = new THREE.Vector3().crossVectors(t0, Math.abs(t0.y) > 0.9 ? _X : _Y).normalize();
    const U = new THREE.Vector3().crossVectors(S, t0);
    const vel = (tau: number, o: THREE.Vector3) => o.set(st.b.x, st.b.y - G * tau, st.b.z);
    const at = (tau: number, clock: number, o: THREE.Vector3) => {
      const te = Math.max(clock - tau, 0), amp = st.c.w * (0.004 + 0.03 * Math.exp(-te / 0.25));
      const s1 = amp * Math.sin(te * 9 + st.a.w * 6.28), u1 = 0.5 * amp * Math.cos(te * 6.3 + st.a.w * 6.28);
      return o.set(st.a.x + (st.b.x + (S.x * s1 + U.x * u1) * sp) * tau, st.a.y + (st.b.y + (S.y * s1 + U.y * u1) * sp) * tau - 0.5 * G * tau * tau, st.a.z + (st.b.z + (S.z * s1 + U.z * u1) * sp) * tau);
    };
    const r = (tau: number) => {
      const k = sp / Math.max(vel(tau, _v1).length(), 0.1 * sp);
      return st.b.w * Math.sqrt(k) * (1 + (st.e.z * tau) / Math.max(st.d.y, 1e-3));
    };
    const col = st.d.x <= -0.5 ? 1 : 0;
    const surf = (u: number, v: number, out: THREE.Vector3, L?: number[], I?: number[], SF?: THREE.Vector3, TF?: THREE.Vector3) => {
      const a = u * Math.PI * 2, ca = Math.cos(a), sa = Math.sin(a), seed = st.a.w;
      if (st.d.x > 0.5) {
        const ph = v * Math.PI, t = st.c.z;
        const dx = Math.sin(ph) * ca, dy = -Math.cos(ph), dz = Math.sin(ph) * sa;
        const w = 1 + 0.07 * Math.sin((dx * 2.3 + dy * 3.1 + dz * 1.7) * 2 + t * 6.3) + 0.04 * Math.sin((-dx * 3.7 + dy * 1.3 + dz * 2.9) * 3 - t * 9.1) + 0.05 * (n3(dx * 0.05 + seed, dy * 0.05 + t * 0.04, dz * 0.05) - 0.5);
        if (L) { const c = Math.cos(t * 2.2), s = Math.sin(t * 2.2); L.splice(0, 3, (dx * c - dz * s) * st.b.w, dy * st.b.w, (dx * s + dz * c) * st.b.w * 6); }
        if (I) I.splice(0, 4, st.d.w, st.b.w, seed, st.d.w);
        SF?.set(1, 0, 0); TF?.set(0, 0, 1);
        return out.set(st.a.x + dx * st.b.w * w, st.a.y + dy * st.b.w * w, st.a.z + dz * st.b.w * w);
      }
      const tail = st.c.x, head = st.c.y, clock = st.c.z, tau = tail + (head - tail) * v;
      const c = at(tau, clock, _c1);
      const vv = vel(tau, _v2), spd = Math.max(vv.length(), 0.5);
      const T = _t1.copy(vv).add(_e3).normalize(), Sx = _s1.crossVectors(T, U).normalize(), Ux = _u1.crossVectors(Sx, T);
      const b = clamp01(tau / st.d.y), rr0 = r(tau);
      let cap = 1;
      const dh = (head - tau) * spd, dtt = (tau - tail) * spd;
      if (head < st.d.z - 1e-3) cap *= Math.sqrt(clamp01(dh / (2 * rr0)));
      if (tail > 1e-3) cap *= Math.sqrt(clamp01(dtt / (2 * rr0)));
      else cap *= 1 + st.e.y * Math.exp(-dtt / (1.6 * rr0));
      const z = (clock - tau) * sp, zc = z * 0.06 + seed * 3.1, zf = z * 0.21 + seed * 1.7;
      const k1 = col ? 1.1 : 0.14, k2 = col ? 2.2 : 0.36;
      const n1 = n3(ca * k1 + seed, sa * k1, zc) - 0.5, n2 = n3(ca * k2, sa * k2 + seed, zf) - 0.5;
      const grow = st.e.w + b * b, varic = Math.sin((z * Math.PI * 2) / Math.max(10 * st.b.w, 0.1) + seed * 9);
      let R = rr0 * cap * (1 + grow * (1.5 * n1 + 1.2 * n2) + 0.12 * b * varic);
      const fw = Math.max(col, sstep(0.5, 1, b));
      if (fw > 0) {
        const f = clamp01((n3(ca * 3.4 + seed * 2.3, sa * 3.4 + 0.4, z * 0.13) - 0.5) * 3.2 + 0.5);
        R *= 1 + fw * (0.12 + 1.5 * b) * (f * f - 0.3);
      }
      const w1 = n3(seed * 0.7, 0.21, zc * 0.8) - 0.5, w2 = n3(0.63, seed * 0.7, zc * 0.8) - 0.5;
      c.addScaledVector(Sx, w1 * rr0 * 2.4 * b).addScaledVector(Ux, w2 * rr0 * 2.4 * b);
      R = Math.max(R, 0.002);
      if (L) L.splice(0, 3, ca * R, sa * R, z);
      if (I) I.splice(0, 4, Math.max(b, st.e.x), Math.max(rr0 * cap, 0.01), seed, st.d.w);
      SF?.copy(Sx); TF?.copy(T);
      return out.set(c.x + (Sx.x * ca + Ux.x * sa) * R, c.y + (Sx.y * ca + Ux.y * sa) * R, c.z + (Sx.z * ca + Ux.z * sa) * R);
    };
    const L = [0, 0, 0], I = [0, 0, 0, 0], p = new THREE.Vector3(), pu = new THREE.Vector3(), pv = new THREE.Vector3(), n = new THREE.Vector3();
    const sf = new THREE.Vector3(), tf = new THREE.Vector3();
    for (let j = 0; j <= NV; j++) for (let i = 0; i <= NU; i++) {
      const u = i / NU, v = j / NV, o = j * (NU + 1) + i;
      surf(u, v, p, L, I, sf, tf);
      const dv = v < 0.995 ? 0.005 : -0.005;
      surf(u + 0.01, v, pu).sub(p);
      surf(u, v + dv, pv).sub(p).multiplyScalar(Math.sign(dv));
      n.crossVectors(pv, pu);
      if (n.lengthSq() > 1e-14) n.normalize();
      else n.set(p.x - st.a.x, p.y - st.a.y, p.z - st.a.z).normalize();
      this.pos.set([p.x, p.y, p.z], o * 3);
      this.nrm.set([n.x, n.y, n.z], o * 3);
      this.loc.set(L, o * 3);
      this.side.set([sf.x, sf.y, sf.z], o * 3);
      this.tan.set([tf.x, tf.y, tf.z], o * 3);
      this.info.set(I, o * 4);
      this.mode.set([Math.max(st.d.x, 0), col], o * 2);
    }
    for (const name of ["position", "normal", "aLocal", "aSide", "aTangent", "aInfo", "aMode"]) (this.geo.getAttribute(name) as THREE.BufferAttribute).needsUpdate = true;
    this.mesh.visible = true;
  }
}

const _X = new THREE.Vector3(1, 0, 0), _Y = new THREE.Vector3(0, 1, 0), _e3 = new THREE.Vector3(0, 1e-3, 0);
const _v1 = new THREE.Vector3(), _v2 = new THREE.Vector3(), _c1 = new THREE.Vector3(), _t1 = new THREE.Vector3(), _s1 = new THREE.Vector3(), _u1 = new THREE.Vector3();

const sst = (e0: number | Expr, e1: number | Expr, x: Expr) => {
  const t = clamp(x.sub(e0).div(float(e1).sub(e0)), 0, 1);
  return t.mul(t).mul(float(3).sub(t.mul(2)));
};

function streamMaterial(l: WaterLook, shared: FxShared): THREE.MeshBasicNodeMaterial {
  const local = attribute("aLocal", "vec3"), side = attribute("aSide", "vec3"), tangent = attribute("aTangent", "vec3"), info = attribute("aInfo", "vec4"), mode = attribute("aMode", "vec2");
  const pw = positionWorld, n3 = (p: Expr) => shared.noise3(p);
  const colm = mode.y, ball = mode.x, b = info.x, r = info.y, seed = info.z, aer = info.w;
  const vd = normalize(cameraPosition.sub(pw));
  const n0 = normalize(normalWorld);
  const nov0 = clamp(dot(n0, vd), 1e-3, 1);
  const so = vec3(0.13, 0.29, 0.37).mul(seed);
  const rr = max(r, 0.02);
  const tx = local.xy.div(rr).mul(1.4);
  const tz = mix(vec2(0.045, 0.17), vec2(0.09, 0.3), colm);
  const tn = n3(vec3(tx.mul(0.7), local.z.mul(tz.x)).add(so)).mul(0.6).add(n3(vec3(tx.mul(2.6), local.z.mul(tz.y)).add(so.zxy)).mul(0.4));
  const tear = sst(mix(0.45, 0.3, colm), 1, b);
  const rim = float(1).sub(nov0);
  const m = tn.sub(float(-0.15).add(tear.mul(0.78)).add(mix(rim.mul(rim).mul(b).mul(0.32).add(rim.mul(0.5).mul(sst(0.45, 0.95, b))), rim.mul(0.62).mul(sst(0.03, 0.3, b)), colm))).mul(4);
  const cov = clamp(m.div(max(fwidth(m), 1e-4)).add(0.5), 0, 1);
  const h = n3(vec3(local.xy.mul(5), local.z.mul(0.035)).add(so)).mul(mix(0.75, 0.35, b)).add(n3(vec3(local.xy.mul(12), local.z.mul(0.3)).add(so.yzx)).mul(mix(0.25, 0.65, b)));
  const aerB = mix(clamp(aer.add(b.mul(b).mul(0.75)), 0, 1), sst(0.015, 0.13, b), colm);
  const n = bump(pw, n0, h.mul(mix(0.006, 0.035, b)).mul(float(1).sub(ball.mul(0.8))).mul(float(1).sub(aer.mul(0.5))).mul(float(1).add(colm.mul(1.5).mul(aerB))));
  const rd = refract(vd.negate(), n, 1 / 1.33);
  const chord = max(r.mul(-2).mul(dot(rd, n0)), 0.01);
  const p2 = pw.add(rd.mul(chord));
  const n2 = normalize(n0.add(rd.mul(chord).div(r)));
  const od = refract(rd, n2.negate(), 1.33);
  const behind = viewportSharedTexture(clamp(worldUV(p2.add(od.mul(1.5))), 0.001, 0.999)).rgb;
  const gain = shared.gain;
  let col = waterSurface(pw, n, vd, behind, chord.mul(l.turbidity.add(3.5)), r.mul(2), float(1).sub(sst(0.1, 0.5, chord)), mix(mix(0.02, 0.12, b), mix(0.04, 0.45, aerB), colm), l, gain);
  const th = mix(0.78, 0.3, aerB);
  const rl = vec3(dot(rd, side), dot(rd, cross(side, tangent)), dot(rd, tangent));
  let d: Expr = float(0);
  for (let k = 0; k < 3; k++) {
    const q = local.add(rl.mul(chord).mul(0.2 + 0.3 * k));
    d = d.add(sst(th, th.add(0.2), n3(vec3(q.xy.div(rr).mul(0.35), q.z.mul(0.12)).add(so.yxz))));
  }
  const core = sst(0.15, 0.6, nov0);
  const milk = float(1).sub(exp(d.negate().mul(aerB.mul(2.4).add(0.35)))).mul(mix(aerB.mul(0.5).add(0.3), 1, core)).mul(float(1).sub(ball.mul(0.6)));
  const wrap = clamp(dot(n0, waterLight.sunDir).mul(0.55).add(0.45), 0, 1);
  const into = pow(clamp(dot(waterLight.sunDir, vd.negate()), 0, 1), 4);
  const wl = l.foamColor.mul(0.85).mul(waterLight.sunColor.mul(wrap.mul(0.85).add(0.15).add(into.mul(0.6))).add(skyUp().mul(1.3))).mul(gain);
  col = mix(col, wl, milk.mul(0.95));
  const fp = foamPattern(vec2(local.x.add(local.y.mul(0.6)).div(rr).mul(1.1).add(seed.mul(5)), local.z.mul(2)), vec2(0, 0), shared.time);
  const f = foamSurface(col, pw, n, vd, mix(aerB.mul(aerB).mul(0.55).add(tear.mul(0.45)), aerB.mul(1.4), colm), fp.x, fp.y, l, gain);
  const mat = new THREE.MeshBasicNodeMaterial();
  mat.colorNode = vec4(f.rgb.mul(cov), cov);
  mat.side = THREE.FrontSide;
  mat.fog = false;
  mat.lights = false;
  premultipliedBlend(mat);
  void reflect;
  void env;
  return mat;
}

// --- beads: droplets torn off the stream (computed on the CPU, drawn as little lenses) ---------

class Beads {
  readonly mesh: THREE.Mesh;
  private readonly center = new Float32Array(BEAD_N * 4 * 3);
  private readonly corner = new Float32Array(BEAD_N * 4 * 2);
  private readonly velA = new Float32Array(BEAD_N * 4 * 3);
  private readonly data = new Float32Array(BEAD_N * 4 * 4);
  private readonly geo = new THREE.BufferGeometry();

  constructor(scene: THREE.Scene, shared: FxShared) {
    const idx: number[] = [];
    for (let k = 0; k < BEAD_N; k++) {
      [[-1, -1], [1, -1], [1, 1], [-1, 1]].forEach((c, j) => this.corner.set(c, (k * 4 + j) * 2));
      const b = k * 4;
      idx.push(b, b + 1, b + 2, b, b + 2, b + 3);
    }
    this.geo.setIndex(idx);
    this.geo.setAttribute("position", new THREE.BufferAttribute(this.center, 3));
    this.geo.setAttribute("aCorner", new THREE.BufferAttribute(this.corner, 2));
    this.geo.setAttribute("aVel", new THREE.BufferAttribute(this.velA, 3));
    this.geo.setAttribute("aData", new THREE.BufferAttribute(this.data, 4));
    for (const n of ["position", "aVel", "aData"]) (this.geo.getAttribute(n) as THREE.BufferAttribute).setUsage(THREE.DynamicDrawUsage);
    this.mesh = new THREE.Mesh(this.geo, beadMaterial(shared));
    this.mesh.frustumCulled = false;
    this.mesh.visible = false;
    this.mesh.renderOrder = 6;
    scene.add(this.mesh);
  }

  /** The original's bead vertex shader per bead, on the CPU. */
  set(st: Inst, keep: THREE.Vector4, fan: THREE.Vector4, fanSp: number, plane: number, count: number): void {
    const sp = Math.max(Math.hypot(st.b.x, st.b.y, st.b.z), 1e-3);
    const t0 = new THREE.Vector3(st.b.x, st.b.y, st.b.z).divideScalar(sp);
    const S = new THREE.Vector3().crossVectors(t0, Math.abs(t0.y) > 0.9 ? _X : _Y).normalize(), U = new THREE.Vector3().crossVectors(S, t0);
    const vel = (tau: number, o: THREE.Vector3) => o.set(st.b.x, st.b.y - G * tau, st.b.z);
    const at = (tau: number, clock: number, o: THREE.Vector3) => {
      const te = Math.max(clock - tau, 0), amp = st.c.w * (0.004 + 0.03 * Math.exp(-te / 0.25));
      const s1 = amp * Math.sin(te * 9 + st.a.w * 6.28), u1 = 0.5 * amp * Math.cos(te * 6.3 + st.a.w * 6.28);
      return o.set(st.a.x + (st.b.x + (S.x * s1 + U.x * u1) * sp) * tau, st.a.y + (st.b.y + (S.y * s1 + U.y * u1) * sp) * tau - 0.5 * G * tau * tau, st.a.z + (st.b.z + (S.z * s1 + U.z * u1) * sp) * tau);
    };
    const hash41 = (p: number) => {
      let x = (p * 0.1031) % 1, y = (p * 0.103) % 1, z = (p * 0.0973) % 1, w = (p * 0.1099) % 1;
      [x, y, z, w] = [x, y, z, w].map((q) => (q < 0 ? q + 1 : q));
      const dd = x * (w + 33.33) + y * (z + 33.33) + z * (x + 33.33) + w * (y + 33.33);
      x += dd; y += dd; z += dd; w += dd;
      return [((x + y) * z) % 1, ((x + z) * y) % 1, ((y + z) * w) % 1, ((z + w) * x) % 1].map((q) => (q < 0 ? q + 1 : q));
    };
    const P = new THREE.Vector3(), V = new THREE.Vector3(), rnd = new THREE.Vector3(), tmp = new THREE.Vector3();
    let live = 0;
    for (let k = 0; k < BEAD_N; k++) {
      let ok = false;
      let size = 0, amt = 0, lig = 0;
      const pt = new THREE.Vector3(), vt = new THREE.Vector3();
      if (k < count && st.b.w > 0) {
        const h = hash41(k * 1.37 + 0.11), isFan = h[3] < fan.w;
        const life = isFan ? 0.3 + 0.8 * h[1] : 0.25 + 0.65 * h[1];
        const cyc = st.c.z / life + h[0], age = (cyc % 1) * life, born = st.c.z - age;
        const r = hash41(k * 0.73 + Math.floor(cyc) * 3.17);
        const stopped = st.c.z - st.c.x, tEnd = st.d.z, tb = isFan ? tEnd : tEnd * (0.12 + 0.88 * Math.pow(r[0], 0.55));
        const te = born - tb;
        if (!(te < 0 || te > stopped || st.c.y < tb)) {
          const z = r[1] * 2 - 1, a = r[2] * Math.PI * 2, s = Math.sqrt(1 - z * z);
          rnd.set(s * Math.cos(a), z, s * Math.sin(a));
          let kd = 1, ligK = 9, ligT = 0.07;
          if (isFan && plane > 0.5) {
            at(tEnd, born, P);
            const pulse = Math.floor(born * 12);
            const N = tmp.set(fan.x, fan.y, fan.z).normalize();
            const e1 = new THREE.Vector3().crossVectors(N, Math.abs(N.y) > 0.9 ? _X : _Y).normalize(), e2 = new THREE.Vector3().crossVectors(N, e1);
            const fi = Math.floor(r[1] * 13), fh = hash41(fi * 7.31 + pulse * 1.93 + st.a.w * 17), sheet = r[2] < 0.3;
            const az = sheet ? r[1] * Math.PI * 2 : ((fi + 0.5 + (r[2] - 0.65) * 0.18) / 13) * Math.PI * 2 + (fh[0] - 0.5) * 0.3 + st.a.w * 6.28;
            const el = 0.12 + 0.73 * fh[1] + (r[0] - 0.5) * 0.12;
            const dir = e1.multiplyScalar(Math.cos(az) * Math.cos(el)).addScaledVector(e2, Math.sin(az) * Math.cos(el)).addScaledVector(N, Math.sin(el));
            P.addScaledVector(dir, 0.06);
            const reach = sheet ? 0.12 + 0.23 * r[3] : (0.3 + 0.7 * Math.sqrt(r[3])) * (0.55 + 0.45 * fh[2]);
            V.copy(dir).addScaledVector(rnd, 0.06).multiplyScalar(reach * fanSp);
            kd = sheet ? 2.5 : 1; ligK = sheet ? 5 : 22; ligT = sheet ? 0.05 : 0.14;
          } else if (isFan) {
            at(tEnd, born, P);
            V.set(fan.x, fan.y, fan.z).addScaledVector(rnd, 0.95).normalize().multiplyScalar((0.15 + 0.85 * r[3] * r[3]) * fanSp);
          } else {
            const T = vel(tb, tmp).add(_e3).normalize();
            const side = new THREE.Vector3().copy(rnd).addScaledVector(T, -rnd.dot(T)).add(_x3).normalize();
            const rr = st.b.w * Math.sqrt(sp / Math.max(vel(tb, _v1).length(), 0.1 * sp));
            at(tb, born, P).addScaledVector(side, rr * 0.9);
            vel(tb, V).multiplyScalar(keep.x + (keep.y - keep.x) * r[3]).addScaledVector(side, keep.z * (0.15 + 0.85 * r[0]));
            kd = 0.9 + 2.2 * r[3];
          }
          const e = Math.exp(-kd * age), ex = (1 - e) / kd;
          pt.copy(P).addScaledVector(V, ex);
          pt.y -= (G / kd) * (age - ex);
          let visible = pt.y >= 0;
          if (visible && plane > 0.5) {
            const end = at(tEnd, st.c.z, new THREE.Vector3()), Te = vel(tEnd, new THREE.Vector3()).normalize();
            if (tmp.subVectors(pt, end).dot(Te) > 0.2) visible = false;
          }
          if (visible) {
            vt.copy(V).multiplyScalar(e).y -= G * ex;
            size = 0.0022 + (keep.w - 0.0022) * Math.pow(h[2], 3);
            lig = size * ligK * Math.exp(-age / ligT);
            amt = sstep(0, 0.015, age) * (1 - sstep(0.85, 1, age / life));
            ok = amt > 0.002;
          }
        }
      }
      for (let j = 0; j < 4; j++) {
        const o = k * 4 + j;
        this.center.set(ok ? [pt.x, pt.y, pt.z] : [0, -100, 0], o * 3);
        this.velA.set([vt.x, vt.y, vt.z], o * 3);
        this.data.set([size, ok ? amt : 0, lig, 0], o * 4);
      }
      if (ok) live++;
    }
    for (const n of ["position", "aVel", "aData"]) (this.geo.getAttribute(n) as THREE.BufferAttribute).needsUpdate = true;
    this.mesh.visible = live > 0;
  }
}
const _x3 = new THREE.Vector3(1e-3, 0, 0);

function beadMaterial(shared: FxShared): THREE.MeshBasicNodeMaterial {
  const center = attribute("position", "vec3"), corner = attribute("aCorner", "vec2"), velA = attribute("aVel", "vec3"), data = attribute("aData", "vec4");
  const cv = cameraViewMatrix.mul(vec4(center, 1)).xyz;
  const viewZ = cv.z.negate();
  const px = viewZ.mul(2).div((cameraProjectionMatrix as Expr).element(1).y.mul(screenSize.y));
  const w = max(data.x, px.mul(0.8));
  const aa = data.x.div(w);
  const vv = cameraViewMatrix.mul(vec4(velA.mul(0.0025), 0)).xyz;
  const lv = vv.xy.length();
  const len = vv.xy.length().add(data.z).min(w.mul(16));
  const ax = vv.xy.div(max(lv, 1e-6)).mul(lv.greaterThan(1e-6).select(1, 0)).add(vec2(1, 0).mul(lv.greaterThan(1e-6).select(0, 1)));
  const q = ax.mul(corner.x.mul(w.add(len.mul(0.5)))).add(vec2(ax.y.negate(), ax.x).mul(corner.y.mul(w)));
  const mat = new THREE.MeshBasicNodeMaterial();
  mat.vertexNode = cameraProjectionMatrix.mul(vec4(cv.add(vec3(q, 0)), 1));
  const vUv = varying(corner), vAx = varying(ax), vStretch = varying(len.div(len.add(w.mul(2)))), vRad = varying(w.div(px));
  const vAlpha = varying(data.y.mul(mix(0.3, 1, aa)).mul(sst(0.3, 0.8, viewZ)));
  const vP = varying(center);
  const qx = vUv.x.sign().mul(max(vUv.x.abs().sub(vStretch), 0)).div(max(float(1).sub(vStretch), 1e-3));
  const r2 = qx.mul(qx).add(vUv.y.mul(vUv.y));
  const nv = vec3(vAx.mul(qx).add(vec2(vAx.y.negate(), vAx.x).mul(vUv.y)), sqrt(max(float(1).sub(r2), 0)));
  const n = normalize(cameraViewMatrix.transpose().mul(vec4(nv, 0)).xyz);
  const v = normalize(cameraPosition.sub(vP));
  const F = float(0.02).add(pow(float(1).sub(clamp(nv.z, 0, 1)), 5).mul(0.98));
  const gain = shared.gain;
  const refl = env(reflect(v.negate(), n), 0.08).mul(gain);
  const uvS = clamp(screenUVOf().sub(vec2(nv.x, nv.y.negate()).mul(vRad).mul(5).div(screenSize)), 0.001, 0.999);
  const through = viewportSharedTexture(uvS).rgb;
  const hv = normalize(waterLight.sunDir.add(v));
  const glint = pow(max(dot(n, hv), 0), 700).mul(26);
  const g = 0.75, mu = dot(waterLight.sunDir, v.negate());
  const ph = float(1 - g * g).div(pow(float(1 + g * g).sub(mu.mul(2 * g)), 1.5).mul(4 * Math.PI));
  const lit = waterLight.sunColor.mul(ph.mul(1.4).add(0.1)).add(waterLight.sky.mul(0.35)).add(waterLight.sunColor.mul(glint)).mul(gain);
  const a = vAlpha.mul(float(1).sub(sst(0.75, 1, r2))).mul(r2.lessThan(1).select(1, 0));
  mat.colorNode = vec4(mix(through, refl, F).mul(0.8).add(lit).mul(a), a);
  mat.side = THREE.DoubleSide;
  mat.fog = false;
  mat.lights = false;
  premultipliedBlend(mat);
  return mat;
}

/** This fragment's screen uv (0..1, y down). */
function screenUVOf(): Expr {
  const c = cameraProjectionMatrix.mul(cameraViewMatrix.mul(vec4(positionWorld, 1)));
  const ndc = c.xy.div(c.w);
  return vec2(ndc.x.mul(0.5).add(0.5), float(0.5).sub(ndc.y.mul(0.5)));
}

// --- ripple rings on the wet floor --------------------------------------------------------------

function ringMaterial(shared: FxShared, ring: Expr, groundTex: () => THREE.Texture, rect: Expr, res: Expr): THREE.MeshBasicNodeMaterial {
  const pw: Expr = positionWorld;
  const guv = pw.xz.sub(rect.xy).mul(rect.w);
  const c: Expr = clamp(guv, float(0.5).div(res), float(1).sub(float(0.5).div(res)));
  const wet = (texture as Expr)(groundTex(), vec2(c.x, c.y.mul(0.5))).z;
  const mask = sst(0.22, 0.6, wet);
  const d = pw.xz.sub(ring.xy);
  const r = max(d.length(), 0.03);
  const t = ring.z.mul(0.62);
  const ph = t.mul(t).mul(G).div(r.mul(4));
  const k = ph.div(r);
  const viewZ = cameraViewMatrix.mul(vec4(pw, 1)).z.negate();
  const px = viewZ.mul(2).div((cameraProjectionMatrix as Expr).element(1).y.mul(screenSize.y));
  const lam = float(Math.PI * 2).div(max(k, 1e-3));
  const keep = sst(px.mul(3), px.mul(8), lam).mul(sst(0.015, 0.05, lam)).mul(sst(0.4, 2.2, ph));
  const slope = ring.w.mul(exp(ring.z.div(-1.1))).mul(keep).mul(ph.sin());
  const rd = d.div(r);
  const n = normalize(vec3(rd.x.mul(slope).negate(), 1, rd.y.mul(slope).negate()));
  const v = normalize(cameraPosition.sub(pw));
  const uvS = clamp(worldUV(pw.add(vec3(rd.x, 0, rd.y).mul(slope).mul(0.35))), 0.001, 0.999);
  const gain = shared.gain;
  const F = float(0.02).add(pow(float(1).sub(clamp(dot(n, v), 0, 1)), 5).mul(0.98));
  const crest = max(env(reflect(v.negate(), n), 0.05).sub(env(reflect(v.negate(), vec3(0, 1, 0)), 0.05)), vec3(0)).mul(F).mul(2);
  const nh = max(dot(n, normalize(waterLight.sunDir.add(v))), 0);
  const col = viewportSharedTexture(uvS).rgb.add(crest.mul(gain)).add(waterLight.sunColor.mul(pow(nh, 600)).mul(4).mul(gain));
  const a = mask.mul(clamp(slope.abs().mul(40), 0, 1));
  const m = new THREE.MeshBasicNodeMaterial();
  m.colorNode = vec4(col.mul(a), a);
  m.side = THREE.DoubleSide;
  m.fog = false;
  m.lights = false;
  premultipliedBlend(m);
  return m;
}

// --- the spell -----------------------------------------------------------------------------------

interface Look { size: number; speed: number; whip: number; height: number; droplets: number; mist: number; splash: number; wetness: number; clarity: number; tint: THREE.Color }
function look(s: Table): Look {
  return {
    size: number(s, "size", 1), speed: number(s, "speed", 32), whip: number(s, "whip", 1), height: number(s, "height", 4.5), droplets: number(s, "droplets", 1),
    mist: number(s, "mist", 1), splash: number(s, "splash", 1), wetness: number(s, "wetness", 1), clarity: number(s, "clarity", 1), tint: colour(s, "tint", "#2fa8ff"),
  };
}

interface Emitters { drip: Emitter; bead: Emitter; dropCone: Emitter; mist: Emitter; spray: Emitter; sprayRing: Emitter; sprayCone: Emitter; sprayLine: Emitter }

class Kit {
  readonly e: Emitters;
  readonly streams: StreamMesh[] = [];
  readonly beads: Beads[] = [];
  readonly rings: Array<{ mesh: THREE.Mesh; u: Expr; live: boolean; x: number; z: number; age: number; amp: number }> = [];
  readonly busy = [false, false];
  readonly beadBusy = [false, false, false, false];
  live = 0;
  ringTime = -1;
  readonly sprayKind: number | null;

  constructor(fx: Fx) {
    const k = (n: string) => fx.pool.kind(`water.${n}`) ?? 0;
    const cone = (kind: number, r: number, spread: number) => { const e = new Emitter(kind, "cone", r, spread, 0); e.angle = 1.1; return e; };
    this.e = {
      drip: new Emitter(k("drop"), "line", 0.36, 0.15, 0), bead: new Emitter(k("drop"), "disk", 1, 0.1, 0), dropCone: cone(k("drop"), 0.12, 0.8),
      mist: new Emitter(k("mist"), "sphere", 0.4, 0.5, 0), spray: new Emitter(k("spray"), "sphere", 0.2, 1.2, 0), sprayRing: new Emitter(k("spray"), "ring", 0.4, 0.5, 0),
      sprayCone: cone(k("spray"), 0.15, 0.6), sprayLine: new Emitter(k("spray"), "line", 0.2, 0.8, 0),
    };
    this.sprayKind = fx.pool.kind("water.splash") ?? null;
    const n3 = noiseSampler(fx.shared);
    foamTexture();
    for (let i = 0; i < SLOTS * PER_CAST; i++) this.streams.push(new StreamMesh(fx.scene, fx.shared, n3));
    for (let i = 0; i < BEAD_SLOTS; i++) this.beads.push(new Beads(fx.scene, fx.shared));
    const ground = fx.ground;
    const rect = uniform(new THREE.Vector4()), res = uniform(512);
    for (let i = 0; i < MAX_RINGS; i++) {
      const u = uniform(new THREE.Vector4());
      const mesh = new THREE.Mesh(new THREE.PlaneGeometry(2, 2).rotateX(-Math.PI / 2), ringMaterial(fx.shared, u, () => ground.texture, rect, res));
      mesh.frustumCulled = false;
      mesh.visible = false;
      mesh.renderOrder = 3;
      fx.scene.add(mesh);
      this.rings.push({ mesh, u, live: false, x: 0, z: 0, age: 0, amp: 0 });
    }
    this.ringRect = rect;
    this.ringRes = res;
  }
  readonly ringRect: Expr;
  readonly ringRes: Expr;

  spawnRing(x: number, z: number, amp: number, delay: number): void {
    let k = this.rings.find((r) => !r.live);
    if (!k) { k = this.rings[0]; for (const r of this.rings) if (r.age > k.age) k = r; }
    Object.assign(k, { live: true, x, z, age: -delay, amp });
  }

  soak(fx: Fx, pos: THREE.Vector3, radius: number): number | null {
    let best: number | null = null;
    fx.targets.forEach((t, i) => {
      const dist = Math.hypot(t.pos.x - pos.x, t.pos.z - pos.z);
      if (dist > radius) return;
      const w = 1 - dist / radius;
      fx.mark(t.object, (s) => (s.wet = Math.max(s.wet, Math.min(1, w + 0.5))));
      best = i;
    });
    return best;
  }
}

class Cast {
  e: Emitters | null = null;
  slot: number | null = null;
  beadSlot: number | null = null;
  h: WaterDomain | null = null;
  light: number | null = null;
  attract: number | null = null;
  breeze: number | null = null;
  a = new THREE.Vector3(); dir = new THREE.Vector3(); hit = new THREE.Vector3(); hitN = new THREE.Vector3(); foot = new THREE.Vector3(); axis = new THREE.Vector3(); gp = new THREE.Vector3(); v0 = new THREE.Vector3(); poolSrc = new THREE.Vector3();
  L = 1; R = 0.24; rj = 0.14; rc = 0.3; floorHit = true; phase = 0; seedF = 0;
  t0 = 0; tImp = 0; T = 0; contact = false; landed = false; erupt = -1; tTop = 1; H = 0; Hmax = 0; wetTarget: number | null = null; speed = 1;
  splat = 0; rip = 0; ball = 0; dome = 0; burst = false;
  on = false; tail = 0; head = 0; clock = 0; tEnd = 1; tb = 1; aer = 0; r = 0; dissolve = 0; neck = 0; spreadK = 0; turb = 0; whip = 0;
  keep0 = 0.4; keep1 = 0.85; radial = 3; bead = 0.012; fan = 0.3; fanSp = 7; plane = 1;
}

function sceneDist(p: THREE.Vector3, fx: Fx): number {
  let d = p.y;
  for (const t of fx.targets) {
    const r = 0.35, ay = t.pos.y + r, by = Math.max(t.top - r, ay);
    const y = Math.min(Math.max(p.y, ay), by);
    d = Math.min(d, Math.hypot(p.x - t.pos.x, p.y - y, p.z - t.pos.z) - r);
  }
  return d;
}

function aim(fx: Fx, c: CastCtx, d: Cast): void {
  d.a.copy(c.from);
  d.dir.subVectors(c.to, c.from);
  const len = Math.max(d.dir.length(), 1e-3);
  d.dir.divideScalar(len);
  const p = new THREE.Vector3();
  let t = 0, hit = -1;
  while (t < len + 2) {
    p.copy(c.from).addScaledVector(d.dir, t);
    const dist = sceneDist(p, fx);
    if (dist < 0.01) { hit = t; break; }
    t += Math.max(dist, 0.02);
  }
  if (hit >= 0 && hit < len + 1.5) d.hit.copy(c.from).addScaledVector(d.dir, hit);
  else d.hit.copy(c.to);
  const e = 0.02, q = d.hit, sd = (x: number, y: number, z: number) => sceneDist(p.set(x, y, z), fx);
  d.hitN.set(sd(q.x + e, q.y, q.z) - sd(q.x - e, q.y, q.z), sd(q.x, q.y + e, q.z) - sd(q.x, q.y - e, q.z), sd(q.x, q.y, q.z + e) - sd(q.x, q.y, q.z - e));
  if (d.hitN.lengthSq() < 1e-10) d.hitN.set(0, 1, 0);
  d.hitN.normalize();
  d.floorHit = d.hitN.y > 0.7;
  if (d.floorHit) { d.hitN.set(0, 1, 0); d.hit.y = 0; }
  const flat = new THREE.Vector3(d.dir.x, 0, d.dir.z);
  if (flat.lengthSq() > 1e-6) flat.normalize();
  d.axis.copy(d.floorHit ? _Y : d.hitN).addScaledVector(d.floorHit ? flat : _Y, d.floorHit ? 0.55 : 0.35).normalize();
  d.foot.copy(d.hit).addScaledVector(d.hitN, d.floorHit ? 0 : 0.35);
  d.foot.y = 0;
}

const _a = new THREE.Vector3(), _v = new THREE.Vector3(), _p = new THREE.Vector3();

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const kit = new Kit(fx);
  const rate = (fx: Fx, e: Emitter, r: number, dt: number) => fx.pool.rate(e, r, dt);
  const wetSplat = (fx: Fx, x: number, z: number, radius: number, wet: number, seed: number) => fx.ground.splat({ x, z, radius, wet, pattern: "noise", seed: seed % 1000 });

  const acquire = (fx: Fx, c: CastCtx, d: Cast, l: Look): WaterDomain | null => {
    const geyser = c.form === "Geyser";
    const w = (geyser ? 6 : 5.4) * Math.sqrt(l.size);
    const top = geyser ? d.Hmax + 1.4 : Math.max(d.hit.y, 0) + 1.8;
    _v.subVectors(d.hit, c.from);
    const at = geyser ? d.gp : d.foot;
    const h = fx.water.acquire({ size: [w, top, w], position: _p.set(at.x, 0, at.z), yaw: Math.atan2(_v.z, _v.x), margin: 1.5, life: 4.2 });
    if (!h) return null;
    h.tint.copy(l.tint); h.clarity = l.clarity; h.tintWater();
    h.foam = l.droplets; h.paintA.set(0, 0, 0.03 * l.wetness, 0); h.sss = 0.5; h.drain = 0.22;
    h.aeration = geyser ? 0.8 : 0.4;
    h.sprayKind = kit.sprayKind;
    return h;
  };

  const hitFx = (fx: Fx, c: CastCtx, d: Cast, at: THREE.Vector3, s: number, l: Look) => {
    const sz = l.size, e = d.e!;
    e.spray.pos.copy(at); e.spray.vel.copy(d.axis).multiplyScalar(2.5); e.spray.sizeScale = sz; fx.pool.burst(e.spray, 14 * s * l.mist);
    e.mist.pos.copy(at); e.mist.vel.copy(d.axis).multiplyScalar(0.8); e.mist.sizeScale = sz; fx.pool.burst(e.mist, 10 * s * l.mist);
    e.dropCone.pos.copy(at); e.dropCone.axis.copy(d.axis); e.dropCone.angle = 1.1; e.dropCone.radial = 5 * l.splash; e.dropCone.vel.set(0, 0.5, 0); e.dropCone.spread = 1; fx.pool.burst(e.dropCone, 180 * s * l.droplets);
    wetSplat(fx, d.foot.x, d.foot.z, (1.5 + s) * sz, 0.6 * l.wetness, c.seed + c.age * 13);
    fx.impacts.add("wet", at, 1.6 * sz, 1, 8);
    kit.spawnRing(d.foot.x, d.foot.z, 0.22 * (0.5 + 0.5 * s), d.floorHit ? 0.05 : 0.35);
    const k = kit.soak(fx, at, 1.6 * sz);
    if (k !== null) d.wetTarget = k;
    fx.shake += 0.12 + 0.2 * s;
    if (s > 0.9 && !fx.reduced) fx.kick.addPunch(1.2, 0.08);
    const L = fx.lights.get(d.light);
    if (L) { L.pos.copy(d.foot).setY(d.foot.y + 1.3); L.intensity = Math.max(L.intensity, 22 * s); L.range = 7 * sz; }
  };

  const feed = (d: Cast, dt: number, l: Look) => {
    if (!d.h) return;
    const v = _v.copy(d.v0).addScaledVector(_Y, -G * d.T), sp = Math.max(v.length(), 1e-3);
    v.divideScalar(sp);
    d.h.jet(_p.copy(d.hit).addScaledVector(v, -0.45), v, 0.4 * sp, 1.15 * d.rj, dt, 0.05, 0, 1.3 * l.splash, 3.4 * l.splash);
  };

  const sustain = (fx: Fx, c: CastCtx, d: Cast, dt: number, l: Look) => {
    const sz = l.size, e = d.e!;
    e.sprayCone.pos.copy(d.hit); e.sprayCone.axis.copy(d.axis); e.sprayCone.radial = 3; e.sprayCone.sizeScale = sz; rate(fx, e.sprayCone, 14 * l.mist, dt);
    e.mist.pos.copy(d.hit); e.mist.vel.copy(d.axis); e.mist.sizeScale = sz; rate(fx, e.mist, 6 * l.mist, dt);
    e.dropCone.pos.copy(d.hit); e.dropCone.axis.copy(d.axis); e.dropCone.angle = 1.1; e.dropCone.radial = 6 * l.splash; e.dropCone.vel.set(0, 0.8, 0); e.dropCone.spread = 1; rate(fx, e.dropCone, 160 * l.droplets, dt);
    d.splat -= dt;
    if (d.splat <= 0) { d.splat = 0.25; wetSplat(fx, d.foot.x, d.foot.z, 1.3 * sz, 0.35 * l.wetness, c.seed + c.age * 101); kit.soak(fx, d.hit, 1.3 * sz); }
    d.rip -= dt;
    if (d.rip <= 0) { d.rip = 0.55; kit.spawnRing(d.foot.x, d.foot.z, 0.12, d.floorHit ? 0 : 0.3); }
  };

  const decayLight = (fx: Fx, d: Cast, dt: number) => { const L = fx.lights.get(d.light); if (L) L.intensity *= Math.exp(-dt / 0.4); };

  const linger = (fx: Fx, c: CastCtx, d: Cast, dt: number, l: Look) => {
    const k = 1 - c.t / c.durations.linger, L = fx.lights.get(d.light), e = d.e!;
    if (L) L.intensity = Math.max(L.intensity * Math.exp(-dt / 0.4), 2.5 * k);
    if (d.h) d.h.drain = 0.22 + 2.6 * sstep(0.35, 0.9, 1 - k);
    const t = d.wetTarget !== null ? fx.targets[d.wetTarget] : null;
    if (t) { e.drip.pos.set(t.pos.x, t.top - 0.25, t.pos.z); e.drip.end.set(t.pos.x, t.pos.y + 0.5, t.pos.z); e.drip.vel.set(0, -0.3, 0); e.drip.lifeScale = 0.8; rate(fx, e.drip, 40 * k * l.droplets, dt); }
    e.mist.pos.copy(d.foot).setY(d.foot.y + 0.3); e.mist.vel.set(0, 0.2, 0); rate(fx, e.mist, 6 * k * l.mist, dt);
  };

  const updateLance = (fx: Fx, c: CastCtx, d: Cast, dt: number, l: Look) => {
    const tw = c.age - d.t0, L = fx.lights.get(d.light), e = d.e!;
    d.clock = tw;
    if (c.phase === "travel") {
      d.on = true; d.tail = 0; d.head = Math.min(tw, d.T);
      d.ball = d.R * Math.cbrt(Math.max(1 - (0.8 * tw) / c.durations.sustain, 0.05));
      if (!d.contact && tw >= d.T) { d.contact = true; hitFx(fx, c, d, d.hit, 0.55, l); }
      if (d.contact) { feed(d, dt, l); sustain(fx, c, d, dt, l); }
      e.sprayLine.pos.copy(d.a).lerp(d.hit, 0.4); e.sprayLine.end.copy(d.hit); e.sprayLine.vel.copy(d.dir).multiplyScalar(6); e.sprayLine.radial = 0; e.sprayLine.sizeScale = 0.8 * l.size;
      rate(fx, e.sprayLine, 32 * l.mist * Math.min(tw / d.T, 1), dt);
      if (L) { L.pos.copy(d.foot).setY(d.foot.y + 1.6); L.intensity = d.contact ? Math.max(L.intensity * Math.exp(-dt / 0.3), 6) : 0; L.range = 6 * l.size; }
      return;
    }
    const td = c.age - d.tImp;
    d.tail = td; d.head = Math.min(tw, d.T); d.on = td < d.T;
    d.ball = d.R * Math.cbrt(0.2) * (1 - sstep(0, 0.16, td));
    if (d.on) feed(d, dt, l);
    if (!d.landed && td >= d.T) { d.landed = true; hitFx(fx, c, d, d.hit, 1, l); }
    if (c.phase === "impact") decayLight(fx, d, dt);
    else linger(fx, c, d, dt, l);
  };

  const eruptStart = (fx: Fx, c: CastCtx, d: Cast, l: Look) => {
    const g = d.gp;
    wetSplat(fx, g.x, g.z, 1.6 * l.size, 0.5 * l.wetness, c.seed + 13);
    kit.spawnRing(g.x, g.z, 0.18, 0);
    fx.shake += 0.15;
    const L = fx.lights.get(d.light);
    if (L) L.intensity = 10;
  };

  const burstStart = (fx: Fx, c: CastCtx, d: Cast, l: Look) => {
    const sz = l.size, g = d.gp, e = d.e!;
    d.h?.burst(_a.copy(g).setY(g.y + 0.25 * sz), 0.3 * sz, _v.set(0, 5.5 * Math.sqrt(sz), 0), 0.1 * sz ** 3 * l.splash, 1.2, 2.6, 0.5);
    e.spray.pos.copy(g).setY(g.y + 0.3); e.spray.vel.set(0, 4, 0); e.spray.sizeScale = 1.2 * sz; fx.pool.burst(e.spray, 22 * l.mist);
    e.dropCone.pos.copy(g).setY(g.y + 0.1); e.dropCone.axis.set(0, 1, 0); e.dropCone.angle = 0.9; e.dropCone.radial = 7 * l.splash; e.dropCone.vel.set(0, 1, 0); e.dropCone.spread = 1.5; fx.pool.burst(e.dropCone, 260 * l.droplets);
    wetSplat(fx, g.x, g.z, 2.5 * sz, 0.7 * l.wetness, c.seed + 17);
    fx.impacts.add("wet", _a.copy(g).setY(g.y + 1), 2 * sz, 1, 8);
    kit.spawnRing(g.x, g.z, 0.25, 0);
    const k = kit.soak(fx, g, 1.4 * sz);
    if (k !== null) d.wetTarget = k;
    fx.shake += 0.45;
    if (!fx.reduced) fx.kick.addPunch(1.5, 0.1);
    const L = fx.lights.get(d.light);
    if (L) L.intensity = 24;
    d.breeze = fx.pool.addForce({ type: "push", pos: g.clone().setY(g.y + d.Hmax), dir: DOWNWIND.clone(), speed: 2.6, radius: 1.9 * sz, length: 8, grip: 0.9 });
  };

  const columnState = (d: Cast, te: number, stop: number, l: Look) => {
    const v0 = Math.sqrt(2 * G * d.Hmax);
    const surge = 1 + 0.04 * Math.sin(te * 7.3 + d.phase) + 0.018 * Math.sin(te * 17 + 2 * d.phase);
    d.v0.set(0.022 * v0 * Math.sin(te * 1.9 + d.phase), v0 * surge * (1 - 0.35 * Math.exp(-te * 9)), 0.022 * v0 * Math.cos(te * 1.6 + d.phase));
    d.tTop = (0.9 * v0) / G; d.tEnd = d.tTop; d.tb = d.tTop * 1.02;
    d.r = d.rc * (1 + 0.5 * Math.exp(-te * 4)); d.clock = te; d.head = Math.min(te, d.tTop);
    d.tail = stop; d.on = stop < d.tTop; d.dissolve = sstep(0, 0.75, stop);
    d.aer = 0.7; d.neck = 0.8; d.spreadK = 0.15; d.turb = 0.22; d.whip = 0;
    d.keep0 = 0.75; d.keep1 = 1.05; d.radial = 3.6 * l.splash * Math.sqrt(l.size); d.bead = 0.026; d.fan = 0.45; d.fanSp = 4.2 * l.splash; d.plane = 0;
    d.axis.set(0, 1, 0);
    d.H = v0 * d.head - 0.5 * G * d.head * d.head;
  };

  const feedColumn = (fx: Fx, d: Cast, dt: number, l: Look) => {
    if (!d.h) return;
    const sz = l.size, g = d.gp, fr = 60 * dt;
    if (d.head > 0.25) {
      const tau = d.head * (0.72 + 0.28 * fx.rand()), a = fx.rand() * Math.PI * 2, R = 0.8 * d.rc;
      _p.set(g.x + R * Math.cos(a) + d.v0.x * tau, g.y + d.v0.y * tau - 0.5 * G * tau * tau, g.z + R * Math.sin(a) + d.v0.z * tau);
      _v.set(Math.cos(a), 0, Math.sin(a)).multiplyScalar(0.9 + 1.5 * fx.rand());
      _v.y = d.v0.y - G * tau;
      d.h.burst(_p, 0.1 * sz * Math.sqrt(1 + 2 * tau), _v, 0.016 * fr * sz * sz, 0.4, 1.0, 0.25);
    }
    d.h.burst(_p.copy(g).setY(g.y + 0.1), 0.2 * sz, _v.set(0, 1.8, 0), 0.006 * fr * sz * sz, 0.5, 3.0, 0.3);
  };

  const updateGeyser = (fx: Fx, c: CastCtx, d: Cast, dt: number, l: Look) => {
    const sz = l.size, g = d.gp, tw = c.age - d.t0, L = fx.lights.get(d.light), e = d.e!;
    if (d.erupt < 0) {
      d.on = true; d.clock = tw; d.head = Math.min(tw, d.T); d.tail = Math.max(tw - 0.14, 0);
      d.ball = d.R * (1 - sstep(0, 0.14, tw));
      if (L) { L.pos.lerpVectors(d.a, g, Math.min(tw / d.T, 1)); L.pos.y = Math.max(L.pos.y, 0.6); L.intensity = 6; }
      if (tw < d.T) return;
      d.erupt = tw;
      eruptStart(fx, c, d, l);
    }
    const te = tw - d.erupt - DOME;
    d.dome = te < 0 ? sstep(0, DOME, te + DOME) : 0;
    if (te < 0) {
      d.on = false; d.clock = tw;
      if (L) { L.pos.copy(g).setY(g.y + 0.8); L.intensity = Math.max(L.intensity * Math.exp(-dt / 0.3), 8); }
      return;
    }
    if (!d.burst) { d.burst = true; burstStart(fx, c, d, l); }
    const stop = c.phase === "travel" ? 0 : Math.max(c.age - d.tImp - 0.55, 0);
    columnState(d, te, stop, l);
    if (stop === 0) feedColumn(fx, d, dt, l);
    if (d.on) { e.sprayCone.pos.copy(g).setY(g.y + d.H); e.sprayCone.axis.set(0, 1, 0); e.sprayCone.radial = 3; e.sprayCone.sizeScale = 1.3 * sz; rate(fx, e.sprayCone, 45 * l.mist, dt); }
    if (stop === 0) {
      e.sprayRing.pos.copy(g); e.sprayRing.radius = 0.5 * sz; e.sprayRing.vel.set(0, 1.2, 0); e.sprayRing.radial = 2.2; e.sprayRing.sizeScale = 0.9 * sz; rate(fx, e.sprayRing, 16 * l.mist, dt);
      e.sprayLine.pos.copy(g).setY(g.y + 0.3 * d.H); e.sprayLine.end.copy(g).setY(g.y + 0.95 * d.H); e.sprayLine.vel.set(0, 1.2, 0); e.sprayLine.radial = 2.8 * Math.sqrt(sz); e.sprayLine.sizeScale = 0.8 * sz; rate(fx, e.sprayLine, 28 * l.mist, dt);
      e.mist.pos.copy(g).setY(g.y + 0.92 * d.H); e.mist.vel.copy(DOWNWIND).multiplyScalar(1.6).setY(0.5); e.mist.sizeScale = 1.4 * sz; rate(fx, e.mist, 13 * l.mist, dt);
      d.splat -= dt;
      if (d.splat <= 0) { d.splat = 0.3; wetSplat(fx, g.x, g.z, 2.2 * sz, 0.4 * l.wetness, c.seed + c.age * 101); kit.soak(fx, g, 1.4 * sz); }
      d.rip -= dt;
      if (d.rip <= 0) { d.rip = 0.5; kit.spawnRing(g.x, g.z, 0.15, 0); }
    }
    if (d.breeze !== null) fx.pool.setForce(d.breeze, { type: "push", pos: g.clone().addScaledVector(DOWNWIND, -0.6).setY(g.y + Math.max(d.H, 1.5) + 0.3), dir: DOWNWIND.clone(), speed: 2.6, radius: 1.9 * sz, length: 8, grip: 0.9 });
    if (c.phase === "travel") {
      if (L) { L.pos.copy(g).setY(g.y + d.H * 0.5); L.intensity = Math.max(L.intensity * Math.exp(-dt / 0.3), 10); L.range = 9 * sz; }
      return;
    }
    if (!d.landed && c.age - d.tImp >= d.T + 0.55) {
      d.landed = true;
      e.spray.pos.copy(g).setY(g.y + 0.4); e.spray.vel.set(0, 2, 0); e.spray.sizeScale = 1.4 * sz; fx.pool.burst(e.spray, 26 * l.mist);
      wetSplat(fx, g.x, g.z, 3 * sz, 0.6 * l.wetness, c.seed + 23);
      kit.spawnRing(g.x, g.z, 0.25, 0);
      fx.shake += 0.25;
    }
    if (c.phase === "impact") decayLight(fx, d, dt);
    else linger(fx, c, d, dt, l);
  };

  const optics = (l: Look, wl: WaterLook) => {
    const t = l.tint;
    (wl.absorption.value as THREE.Vector3).set(absorb(t.r), absorb(t.g), absorb(t.b)).multiplyScalar(1 / l.clarity);
    wl.roughness.value = 0.02;
    (wl.scatter.value as THREE.Vector3).set(t.r, t.g, t.b).lerp(new THREE.Vector3(1, 1, 1), 0.15).multiplyScalar(0.06);
    (wl.foamTint.value as THREE.Vector3).set(t.r * 0.25 + 0.58, t.g * 0.25 + 0.58, t.b * 0.25 + 0.58);
    wl.sss.value = 1;
    wl.turbidity.value = 0;
  };

  const draw = (fx: Fx, d: Cast, l: Look) => {
    let used = 0;
    const base = d.slot !== null ? d.slot * PER_CAST : -1;
    const put = (a: THREE.Vector4, b: THREE.Vector4, cc: THREE.Vector4, dd: THREE.Vector4, ee: THREE.Vector4) => {
      if (base < 0 || used >= PER_CAST) return false;
      const s = kit.streams[base + used++];
      optics(l, s.look);
      s.set({ a, b, c: cc, d: dd, e: ee });
      return true;
    };
    const V4 = (x: number, y: number, z: number, w: number) => new THREE.Vector4(x, y, z, w);
    if (d.ball > 0.004) put(V4(d.a.x, d.a.y, d.a.z, d.seedF), V4(0, 1, 0, d.ball), V4(0, 0, d.clock, 0), V4(1, 1, 1, 0), V4(0, 0, 0, 0));
    if (d.dome > 0.01) {
      const R = 1.1 * l.size * Math.cbrt(d.dome);
      put(V4(d.gp.x, d.gp.y - R * (0.78 - 0.38 * d.dome), d.gp.z, d.seedF), V4(0, 1, 0, R), V4(0, 0, d.clock, 0), V4(1, 1, 1, 0.03), V4(0, 0, 0, 0));
    }
    let bead: Inst | null = null;
    if (d.on && d.head > d.tail) {
      const col = d.erupt >= 0, nt = col ? 5 : 1;
      for (let i = 0; i < nt; i++) {
        const a = i * 2.399 + d.phase, off = col && i ? 0.55 * d.rc * (0.7 + 0.3 * Math.sin(i * 1.7)) : 0;
        const sc = col ? (i ? 1 - 0.05 * (i % 3) : 1.02) : 1, tilt = col && i ? 0.055 * d.v0.y : 0;
        const o = col ? d.gp : d.a;
        const av = V4(o.x + off * Math.cos(a), o.y, o.z + off * Math.sin(a), (d.seedF + i * 0.137) % 1);
        const bv = V4(d.v0.x * sc + tilt * Math.cos(a), d.v0.y * sc, d.v0.z * sc + tilt * Math.sin(a), col ? d.r * (i ? 0.46 + 0.12 * Math.sin(i * 2.3) : 0.72) : d.r);
        const cv = V4(d.tail, d.head * (col ? 0.92 + 0.08 * Math.sin(i * 3.1 + d.phase) : 1), d.clock + i * 0.31, d.whip);
        const dv = V4(col ? -1 : 0, d.tb, d.tEnd, d.aer), ev = V4(d.dissolve, d.neck, d.spreadK, d.turb);
        if (!put(av, bv, cv, dv, ev)) break;
        if (i === 0) bead = { a: av, b: V4(bv.x, bv.y, bv.z, d.r), c: V4(cv.x, d.head, d.clock, cv.w), d: dv, e: ev };
      }
    }
    if (base >= 0) for (let i = used; i < PER_CAST; i++) kit.streams[base + i].mesh.visible = false;
    if (d.beadSlot !== null) {
      const b = kit.beads[d.beadSlot], dens = Math.min(l.droplets, 1);
      if (bead && dens > 0) b.set(bead, new THREE.Vector4(d.keep0, d.keep1, d.radial, d.bead * Math.sqrt(l.size)), new THREE.Vector4(d.axis.x, d.axis.y, d.axis.z, d.fan), d.fanSp, d.plane, Math.round(BEAD_N * dens));
      else b.mesh.visible = false;
    }
    // the rings age once a frame (whichever cast draws first)
    const now = fx.shared.time.value as number;
    let dt = now - kit.ringTime;
    if (!(dt >= 0 && dt < 0.2)) dt = dt < 0 ? 0 : 1 / 60;
    kit.ringTime = now;
    (kit.ringRect.value as THREE.Vector4).copy(fx.ground.rect());
    kit.ringRes.value = fx.ground.resolution;
    for (const r of kit.rings) {
      if (!r.live) { r.mesh.visible = false; continue; }
      r.age += dt;
      if (r.age > 3.6) { r.live = false; r.mesh.visible = false; continue; }
      const t = Math.max(r.age, 0) * 0.62, R = Math.min(Math.max((G * t * t) / (2 * Math.PI) + 0.3, 0.3), 4.5);
      r.mesh.position.set(r.x, 0.006, r.z);
      r.mesh.scale.set(R, 1, R);
      (r.u.value as THREE.Vector4).set(r.x, r.z, r.age, r.amp);
      r.mesh.visible = r.age >= 0;
    }
  };

  const releaseAll = (fx: Fx, d: Cast) => {
    if (d.slot !== null) { kit.busy[d.slot] = false; for (let i = 0; i < PER_CAST; i++) kit.streams[d.slot * PER_CAST + i].mesh.visible = false; d.slot = null; }
    if (d.beadSlot !== null) { kit.beadBusy[d.beadSlot] = false; kit.beads[d.beadSlot].mesh.visible = false; d.beadSlot = null; }
    d.h?.release(); d.h = null;
    fx.lights.release(d.light); d.light = null;
    if (d.attract !== null) fx.pool.removeForce(d.attract);
    if (d.breeze !== null) fx.pool.removeForce(d.breeze);
    d.attract = d.breeze = null;
  };

  return {
    newCast: () => new Cast(),
    phase(s: Table, fx: Fx, c: CastCtx, d: Cast, p: Phase): void {
      const l = look(s), sz = l.size;
      if (p === "charge") {
        releaseAll(fx, d);
        const slot = kit.busy.indexOf(false);
        d.slot = slot >= 0 ? slot : null;
        if (d.slot !== null) kit.busy[d.slot] = true;
        const bs = kit.beadBusy.indexOf(false);
        d.beadSlot = bs >= 0 ? bs : null;
        if (d.beadSlot !== null) kit.beadBusy[d.beadSlot] = true;
        kit.live++;
        const e = kit.e;
        d.e = { drip: e.drip.clone(), bead: e.bead.clone(), dropCone: e.dropCone.clone(), mist: e.mist.clone(), spray: e.spray.clone(), sprayRing: e.sprayRing.clone(), sprayCone: e.sprayCone.clone(), sprayLine: e.sprayLine.clone() };
        d.on = false; d.ball = 0;
        d.phase = (c.seed % 628) / 100; d.seedF = (c.seed % 997) / 997;
        d.contact = d.landed = d.burst = false; d.erupt = -1; d.dome = 0; d.H = 0; d.wetTarget = null; d.clock = 0; d.splat = d.rip = 0; d.dissolve = 0;
        aim(fx, c, d);
        if (c.form === "Geyser") {
          d.gp.set(c.to.x, 0, c.to.z);
          d.foot.copy(d.gp); d.hit.copy(d.gp).setY(0.5); d.hitN.set(0, 1, 0); d.axis.set(0, 1, 0); d.floorHit = true;
          d.L = Math.max(d.a.distanceTo(d.gp), 0.5);
        } else d.L = Math.max(d.a.distanceTo(d.hit), 0.5);
        d.Hmax = l.height * Math.sqrt(sz);
        d.speed = Math.max(l.speed, d.L / (c.durations.sustain * 0.7));
        d.R = 0.24 * sz; d.rc = 0.34 * sz; d.rj = 0.13 * sz;
        d.h = acquire(fx, c, d, l);
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) { L.range = 6; L.intensity = 0; L.color.copy(l.tint).lerp(new THREE.Color(1, 1, 1), 0.55); L.pos.copy(c.from); L.end = null; }
        d.attract = fx.pool.addForce({ type: "attract", pos: c.from.clone(), strength: 60, softening: 0.5, swallow: 0.45, reach: 3.2 });
        const side = new THREE.Vector3().crossVectors(d.dir, _Y);
        if (side.lengthSq() < 1e-6) side.set(1, 0, 0);
        side.normalize();
        d.poolSrc.set(c.from.x + side.x * 3, 0.05, c.from.z + side.z * 3);
      } else if (p === "release") {
        if (d.attract !== null) fx.pool.removeForce(d.attract);
        d.attract = null;
        d.t0 = c.age;
        const e = d.e!;
        e.mist.pos.copy(c.from); e.mist.vel.copy(d.dir).multiplyScalar(2); e.mist.sizeScale = 0.7 * sz; fx.pool.burst(e.mist, 6 * l.mist);
        fx.shake += 0.1;
        if (c.form === "Geyser") {
          d.T = Math.min(Math.max(d.L / 22, 0.25), 0.45);
          lob(d.v0, c.from, _a.copy(d.gp).setY(d.gp.y - 0.1), d.T);
          Object.assign(d, { tEnd: d.T, tb: 1.6 * d.T, aer: 0.02, r: d.R * 0.72, neck: 0, spreadK: 0, turb: 0.12, whip: 0, keep0: 0.5, keep1: 0.9, radial: 2.5, bead: 0.012, fan: 0, fanSp: 0, plane: 0 });
        } else {
          d.T = d.a.distanceTo(d.hit) / d.speed;
          lob(d.v0, d.a, d.hit, d.T);
          Object.assign(d, { tEnd: d.T, tb: 1.04 * d.T, aer: 0.1, r: d.rj, neck: 1.1, spreadK: 0.55, turb: 0.05, whip: l.whip, keep0: 0.35, keep1: 0.85, radial: 3.6 * l.splash, bead: 0.014, fan: 0.5, fanSp: 7.5 * l.splash, plane: 1 });
        }
      } else if (p === "impact") {
        d.tImp = c.age;
        d.landed = false;
        if (c.form === "Geyser" && d.erupt < 0) { d.erupt = c.age - d.t0 - DOME; d.dome = 0; d.burst = true; eruptStart(fx, c, d, l); burstStart(fx, c, d, l); }
      } else if (p === "done") {
        releaseAll(fx, d);
        kit.live = Math.max(0, kit.live - 1);
        if (!kit.live) for (const r of kit.rings) { r.live = false; r.mesh.visible = false; }
      }
    },
    update(s: Table, fx: Fx, c: CastCtx, d: Cast, dt: number): void {
      const l = look(s);
      fx.water.capsules = fx.targets.map((t) => [t.pos.clone().setY(t.pos.y + 0.35), new THREE.Vector3(t.pos.x, Math.max(t.top - 0.35, t.pos.y + 0.35), t.pos.z), 0.35] as [THREE.Vector3, THREE.Vector3, number]);
      if (c.phase === "charge") {
        const k = c.t / c.durations.charge, sz = l.size, e = d.e!;
        d.ball = d.R * Math.max(sstep(0, 0.9, k), 0.02);
        d.clock = c.age;
        if (k < 0.72) {
          const T = Math.max(c.durations.charge - c.t + 0.04, 0.2);
          launch(e.bead.vel, d.poolSrc, c.from, T);
          e.bead.pos.copy(d.poolSrc); e.bead.lifeScale = T / 0.9 / 1.25; rate(fx, e.bead, 240 * l.droplets, dt);
        }
        const L = fx.lights.get(d.light);
        if (L) { L.pos.copy(c.from).setY(c.from.y + 0.5 * sz); L.intensity = 5 * k; }
        if (c.form === "Geyser" && k > 0.45) {
          const g = d.gp;
          d.h?.burst(_p.copy(g).setY(g.y + 0.06), 0.14 * sz, _v.set(0, 1.4, 0), 0.0012 * sz ** 3, 0.5, 0.9, 0.5);
          e.sprayRing.pos.copy(g); e.sprayRing.radius = 0.45 * sz; e.sprayRing.vel.set(0, 1.4, 0); e.sprayRing.radial = 0.6; e.sprayRing.sizeScale = 0.7; rate(fx, e.sprayRing, 14 * l.mist, dt);
          d.splat -= dt;
          if (d.splat <= 0) { d.splat = 0.2; wetSplat(fx, g.x, g.z, 1.2 * sz, 0.3 * l.wetness, c.seed + c.age * 7); }
        }
      } else if (c.form === "Geyser") updateGeyser(fx, c, d, dt, l);
      else updateLance(fx, c, d, dt, l);
      draw(fx, d, l);
    },
  };
}
