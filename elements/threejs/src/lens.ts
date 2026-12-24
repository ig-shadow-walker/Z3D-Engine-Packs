// Gravitational lensing for black holes and the void (the engine's vfx::lens; a port of Ultra
// Elements' Lens.js): a point-mass thin lens (James, von Tunzelmann, Franklin & Thorne 2015), an
// optional accretion disk traced along Schwarzschild null geodesics, and one photographic-negative
// shell. Up to two lenses and the shell are drawn by one camera-facing plane filling the view at
// the nearest lens's depth, reading the scene drawn before it (so things in front stay sharp).
// Steer it every frame: `set` (clears the disk; write the disk after it), `shell`, `active`.

import * as THREE from "three/webgpu";
import {
  abs, atan, Break, cameraPosition, clamp, cos, cross, dot, exp, float, Fn, fract, If, inverseSqrt, length, Loop, max, min, mix, normalize, positionWorld, pow,
  screenSize, screenUV, select, sin, smoothstep, sqrt, uniform, vec2, vec3, vec4,
} from "three/tsl";
import type { Expr, FxShared } from "./fx";
import { luminance, premultipliedBlend, sceneColor, sceneViewZ } from "./scene";

export const MAX = 2;
const STEPS = 72;

export interface LensDisk {
  on: boolean;
  axis: THREE.Vector3;
  rs: number;
  inner: number;
  outer: number;
  temperature: number;
  beaming: number;
  intensity: number;
  tint: THREE.Color;
  phase: number;
  spin: number;
  bend: number;
  shadow: number;
  twist: number;
}

export interface LensSlot {
  pos: THREE.Vector3;
  einstein: number;
  horizon: number;
  strength: number;
  disk: LensDisk;
}

export interface LensShell {
  pos: THREE.Vector3;
  radius: number;
  thickness: number;
  amount: number;
}

type V4 = THREE.UniformNode<"vec4", THREE.Vector4>;

const newDisk = (): LensDisk => ({
  on: false, axis: new THREE.Vector3(0, 1, 0), rs: 0.12, inner: 3, outer: 14, temperature: 4800, beaming: 0.6,
  intensity: 6, tint: new THREE.Color(1, 1, 1), phase: 0, spin: 2.2, bend: 1, shadow: 1, twist: 0,
});

export class Lens {
  /** Off: nothing is drawn, whatever the lenses say. */
  active = false;
  readonly lenses: LensSlot[] = Array.from({ length: MAX }, () => ({ pos: new THREE.Vector3(), einstein: 1, horizon: 0.4, strength: 0, disk: newDisk() }));
  readonly shell: LensShell = { pos: new THREE.Vector3(), radius: 1, thickness: 0.3, amount: 0 };
  private mesh: THREE.Mesh | null = null;
  private readonly u: V4[] = Array.from({ length: 16 }, () => uniform(new THREE.Vector4()));

  constructor(
    readonly scene: THREE.Scene,
    readonly shared: FxShared,
  ) {}

  /** Sets lens `i` (0 or 1): radii in metres; `strength` 0 switches it off. Clears its disk. */
  set(i: number, pos: THREE.Vector3, einstein: number, horizon: number, strength = 1): void {
    const l = this.lenses[i];
    l.pos.copy(pos);
    l.einstein = einstein;
    l.horizon = horizon;
    l.strength = strength;
    l.disk.on = false;
  }

  /** Whether anything would show. */
  showing(): boolean {
    return this.active && (this.lenses.some((l) => l.strength > 0) || this.shell.amount > 0);
  }

  private build(): void {
    const u = this.u;
    const sh = this.shared;
    const lp = (i: number, k: number) => u[i * 7 + k];
    const twist = (i: number) => (i === 0 ? u[15].z : u[15].w);
    const critB = (k: Expr) => select(k.greaterThanEqual(0.6667), k.mul(2.598076), inverseSqrt(max(float(1).sub(k), 1e-3)));
    const bands = (a: Expr, rho: Expr, seed: number, stretch: Expr) => {
      const cs: Expr = vec2(cos(a), sin(a)).mul(stretch);
      const n0 = sh.noise3(vec3(cs.mul(0.05).add(0.5), rho.mul(0.06).add(seed * 0.3)));
      const n1 = sh.noise3(vec3(cs.mul(0.16), rho.mul(0.15).add(seed)));
      const n2 = sh.noise3(vec3(cs.mul(0.4).add(0.31), rho.mul(0.45).add(seed * 1.7 + 0.17)));
      const n3 = sh.noise3(vec3(cs.mul(1.1).add(0.63), rho.mul(1.4).add(seed * 2.3 + 0.41)));
      return n1.mul(0.55).add(n2.mul(0.3)).add(n3.mul(0.15)).mul(n0.mul(0.9).add(0.55));
    };
    // One pass of the ray (direction v) through the disk plane at xc (rs units).
    const diskHit = (i: number, xc: Expr, v: Expr, n: Expr, e1: Expr, e2: Expr, em: Expr, tr: Expr) => {
      const D = lp(i, 3), E = lp(i, 4), F = lp(i, 5), G = lp(i, 6);
      const rho = length(xc);
      const rin = E.x, rout = E.y;
      If(rho.greaterThanEqual(rin.mul(0.8)).and(rho.lessThanEqual(rout)), () => {
        const eR = xc.div(rho);
        const eT = cross(n, eR);
        const vd = normalize(v);
        const x = rho.div(rin);
        const beta = min(E.w.mul(sqrt(float(0.5).div(max(rho.sub(1), 0.6)))), 0.95);
        const dop = sqrt(float(1).sub(beta.mul(beta))).div(float(1).sub(beta.mul(dot(eT, vd.negate()))));
        const g = dop.mul(sqrt(max(float(1).sub(F.x.div(rho)), 0.04)));
        const a0 = atan(dot(eR, e2), dot(eR, e1));
        const om = G.w.mul(pow(x, -1.5));
        const P = 3;
        const f0 = fract(F.z.div(P)), f1 = fract(F.z.div(P).add(0.5));
        const w0 = float(1).sub(abs(f0.mul(2).sub(1)));
        const stretch = select(F.x.lessThan(1e-3), float(5), float(1));
        const dn0 = smoothstep(0.3, 0.75, mix(bands(a0.sub(om.mul(f1).mul(P)), x.mul(3), 0.53, stretch), bands(a0.sub(om.mul(f0).mul(P)), x.mul(3), 0, stretch), w0));
        const dn = select(stretch.greaterThan(1), dn0.mul(dn0), dn0);
        const edge = smoothstep(rin.mul(0.8), rin.mul(1.25), rho).mul(float(1).sub(smoothstep(mix(rin, rout, 0.3), rout, rho)));
        const dens = edge.mul(dn.mul(dn).mul(1.8).add(0.35));
        const cosI = abs(dot(vd, n));
        const a = float(1).sub(exp(dens.mul(-2.2).div(max(cosI, 0.05))));
        const T = E.z.mul(pow(x, -0.75)).mul(pow(max(float(1).sub(inverseSqrt(max(x, 1)).mul(0.9)), 0.02), 0.25)).mul(1.6).mul(dn.mul(0.3).add(0.85)).mul(g);
        const I = D.w.mul(pow(x, -1.8)).mul(g).mul(g).mul(g).mul(dn.mul(1.4).add(0.15));
        em.addAssign(tr.mul(a).mul(sh.blackbody(T)).mul(G.xyz).mul(I));
        tr.mulAssign(float(1).sub(a));
      });
    };

    const color = Fn(() => {
      const res = screenSize;
      const aspect = res.x.div(res.y);
      const px = float(1).div(res.y);
      const vUv = vec2(screenUV.x, float(1).sub(screenUV.y));
      const asp = vec2(aspect, 1);
      const p = vUv.mul(asp);
      const zp = sceneViewZ();
      const rd = normalize(positionWorld.sub(cameraPosition));
      const fwd = normalize(this._fwd);
      const cosV = dot(rd, fwd);
      const q = p.toVar();
      const shadow = float(1).toVar();
      const ring = float(0).toVar();
      const em = vec3(0).toVar();
      const tr = float(1).toVar();
      for (let i = 0; i < MAX; i++) {
        const A = lp(i, 0), B = lp(i, 1), C = lp(i, 2), D = lp(i, 3), E = lp(i, 4), F = lp(i, 5), G = lp(i, 6);
        const t = p.sub(A.xy);
        const r2 = max(dot(t, t), 1e-10);
        const r = sqrt(r2);
        const w1 = clamp(zp.sub(B.x).mul(B.w), 0, 1);
        const w = w1.mul(w1).mul(float(3).sub(w1.mul(2)));
        q.subAssign(t.mul(A.z.mul(w).div(r2)));
        If(twist(i).notEqual(0), () => {
          const ang = twist(i).mul(w).mul(A.z).div(r2.add(A.z.mul(0.3)));
          const cs = cos(ang), sn = sin(ang);
          const tq = q.sub(A.xy);
          q.assign(A.xy.add(vec2(cs.mul(tq.x).sub(sn.mul(tq.y)), sn.mul(tq.x).add(cs.mul(tq.y)))));
        });
        const rs = C.w;
        If(rs.lessThanEqual(0), () => {
          If(zp.greaterThanEqual(B.x.sub(B.y.mul(1.05))), () => {
            shadow.mulAssign(smoothstep(A.w.sub(px), A.w.add(px), r));
            const te = sqrt(A.z.mul(w));
            const x = r.sub(te).div(te.mul(0.1).add(px.mul(2)));
            ring.addAssign(B.z.mul(exp(x.mul(x).negate())));
          });
        }).Else(() => {
          const rb = E.y.mul(1.08).add(3);
          If(zp.greaterThanEqual(B.x.sub(rb.mul(rs))), () => {
            const o = cameraPosition.sub(C.xyz).div(rs);
            const bo = dot(o, rd);
            const disc = bo.mul(bo).sub(dot(o, o)).add(rb.mul(rb));
            const lm = cross(o, rd);
            const h2 = dot(lm, lm);
            const b = sqrt(h2);
            const k = F.x;
            const bc = critB(k);
            const aa = F.w;
            const n = D.xyz;
            const e1 = normalize(cross(n, select(abs(n.y).lessThan(0.9), vec3(0, 1, 0), vec3(1, 0, 0))));
            const e2 = cross(n, e1);
            If(disc.greaterThan(0).and(bo.negate().add(sqrt(disc)).greaterThan(0)), () => {
              const t0 = max(bo.negate().sub(sqrt(max(disc, 0))), 0);
              const zs = zp.div(cosV).div(rs);
              const front = zp.lessThan(B.x.sub(rs.mul(2)));
              If(k.lessThan(1e-3), () => {
                const den = dot(rd, n);
                const tc = select(abs(den).greaterThan(1e-5), dot(o, n).negate().div(den), float(-1));
                If(tc.greaterThan(0).and(tc.lessThan(zs.add(float(0.3).div(rs)))), () => {
                  diskHit(i, o.add(rd.mul(tc)), rd, n, e1, e2, em, tr);
                });
              }).Else(() => {
                const x = o.add(rd.mul(t0)).toVar();
                const v = rd.toVar();
                const kb = k.mul(1.5).mul(h2);
                const y0 = dot(x, n).toVar();
                const travelled = float(0).toVar();
                const rr = dot(x, x).toVar();
                const acc = x.mul(kb.negate()).div(rr.mul(rr).mul(sqrt(rr))).toVar();
                Loop(STEPS, () => {
                  const dt = clamp(sqrt(rr).mul(0.11), 0.03, 2.5);
                  v.addAssign(acc.mul(dt.mul(0.5)));
                  const xn = x.add(v.mul(dt)).toVar();
                  rr.assign(dot(xn, xn));
                  acc.assign(xn.mul(kb.negate()).div(rr.mul(rr).mul(sqrt(rr))));
                  v.addAssign(acc.mul(dt.mul(0.5)));
                  const y1 = dot(xn, n);
                  If(y0.mul(y1).lessThan(0), () => {
                    const xc = mix(x, xn, y0.div(y0.sub(y1)));
                    const straight = dot(normalize(v), rd).greaterThan(0.985);
                    const seen = select(straight, t0.add(travelled).add(length(xc.sub(x))).lessThan(zs.add(float(0.3).div(rs))), front.not());
                    If(seen, () => {
                      diskHit(i, xc, v, n, e1, e2, em, tr);
                    });
                  });
                  travelled.addAssign(dt.mul(length(v)));
                  y0.assign(y1);
                  x.assign(xn);
                  If(rr.lessThan(1).or(tr.lessThan(0.01)).or(rr.greaterThan(rb.mul(rb)).and(dot(x, v).greaterThan(0))), () => {
                    Break();
                  });
                });
              });
            });
            const shAmt = F.y;
            If(shAmt.greaterThan(0).and(zp.greaterThan(B.x.sub(bc.mul(1.5).mul(rs)).sub(0.35))), () => {
              shadow.mulAssign(float(1).sub(shAmt.mul(float(1).sub(smoothstep(bc.sub(aa), bc.add(aa), b)))));
              const rw = max(aa.mul(0.9), bc.mul(0.006));
              const xr = b.sub(bc).sub(rw.mul(1.6)).div(rw);
              const c = o.sub(rd.mul(bo));
              const ce = c.sub(n.mul(dot(c, n)));
              const beta = min(E.w, 1.9).mul(0.5);
              const dop = sqrt(float(1).sub(beta.mul(beta))).div(float(1).sub(beta.mul(dot(cross(n, normalize(ce.add(1e-5))), rd.negate()))));
              em.addAssign(tr.mul(shAmt).mul(exp(xr.mul(xr).negate())).mul(sh.blackbody(E.z.mul(1.3).mul(dop))).mul(G.xyz).mul(D.w.mul(0.7).mul(dop).mul(dop).mul(dop)));
            });
          });
        });
      }
      // Keep lookups out of the hole's own image.
      for (let i = 0; i < MAX; i++) {
        const A = lp(i, 0), B = lp(i, 1), C = lp(i, 2);
        If(C.w.lessThanEqual(0).and(zp.greaterThanEqual(B.x.sub(B.y.mul(1.05)))), () => {
          const t = q.sub(A.xy);
          const r = length(t);
          const rmin = A.w.mul(1.08).add(px.mul(2));
          If(r.lessThan(rmin), () => {
            q.assign(A.xy.add(select(r.greaterThan(1e-6), t.div(r), vec2(0, 1)).mul(rmin)));
          });
        });
      }
      const uv0 = q.div(asp);
      const e = min(uv0, vec2(1).sub(uv0));
      const fade = smoothstep(0, 0.06, min(e.x, e.y));
      const uv = mix(vUv, uv0, fade);
      const col = sceneColor(vec2(uv.x, float(1).sub(uv.y))).mul(ring.mul(fade).add(1).mul(shadow).mul(tr)).add(sh.emit(em)).toVar();
      // The photographic-negative shell: path length through it, brightest at its limb.
      const s1 = u[14], s2 = u[15];
      If(s2.y.greaterThan(0), () => {
        const c = s1.xyz.sub(cameraPosition);
        const tc = dot(c, rd);
        const d2 = dot(c, c).sub(tc.mul(tc));
        const R = s1.w;
        const Ri = max(R.sub(s2.x), 0);
        const chord = sqrt(max(R.mul(R).sub(d2), 0)).sub(sqrt(max(Ri.mul(Ri).sub(d2), 0)));
        const m = chord.div(max(sqrt(R.mul(R).sub(Ri.mul(Ri))), 1e-4)).mul(smoothstep(-0.2, 0.2, zp.div(cosV).sub(tc.sub(sqrt(max(R.mul(R).sub(d2), 0))))));
        const l = luminance(col.div(max(sh.gain, 1e-6)));
        const neg = vec3(0.55, 0.42, 1).mul(float(2.2).div(l.mul(3).add(1))).add(vec3(0.9, 0.95, 1).mul(0.6).mul(exp(float(-24).mul(float(1).sub(m)).mul(float(1).sub(m)))));
        col.assign(mix(col, sh.emit(neg), clamp(m.mul(s2.y), 0, 1)));
      });
      return vec4(col, 1);
    })();
    const material = new THREE.MeshBasicNodeMaterial();
    material.colorNode = color;
    material.side = THREE.DoubleSide;
    material.fog = false;
    material.lights = false;
    premultipliedBlend(material);
    const mesh = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), material);
    mesh.name = "Lens";
    mesh.frustumCulled = false;
    mesh.renderOrder = 1000;
    mesh.visible = false;
    this.scene.add(mesh);
    this.mesh = mesh;
  }

  private readonly _fwd = uniform(new THREE.Vector3(0, 0, -1));
  private readonly _v = new THREE.Vector3();
  private readonly _cam = new THREE.Vector3();
  private readonly _q = new THREE.Quaternion();

  /** Packs the lenses into the plane's uniforms; returns the plane's view depth (or null). */
  private pack(camera: THREE.PerspectiveCamera, heightPx: number): number | null {
    const u = this.u.map((x) => x.value);
    const k = camera.projectionMatrix.elements[5] * 0.5;
    const px = 1 / Math.max(heightPx, 1);
    const near = camera.near;
    const aspect = camera.aspect;
    let plane = Infinity;
    const twist = [0, 0];
    let n = 0;
    for (const l of this.lenses) {
      if (!(l.strength > 0)) continue;
      const v = this._v.copy(l.pos).applyMatrix4(camera.matrixWorldInverse);
      const z = -v.z;
      const D = l.disk;
      const dk = D.on && D.rs > 0;
      if (z <= near && !dk) continue;
      v.applyMatrix4(camera.projectionMatrix);
      const zz = Math.max(z, near);
      const te = (l.einstein * k) / zz;
      const b = n * 7;
      u[b].set((v.x * 0.5 + 0.5) * aspect, v.y * 0.5 + 0.5, z > near ? te * te * l.strength : 0, (l.horizon * k) / zz);
      u[b + 1].set(z, l.horizon, dk ? 0 : 1.5 * Math.min(l.strength, 2), 1 / Math.max(2 * l.einstein, 0.1));
      u[b + 2].set(l.pos.x, l.pos.y, l.pos.z, dk ? D.rs : 0);
      twist[n] = dk ? D.twist : 0;
      if (dk) {
        const a = this._v.copy(D.axis).normalize();
        u[b + 3].set(a.x, a.y, a.z, D.intensity);
        u[b + 4].set(D.inner, D.outer, D.temperature, D.beaming);
        u[b + 5].set(D.bend, D.shadow, D.phase, (px * zz) / (k * D.rs));
        u[b + 6].set(D.tint.r, D.tint.g, D.tint.b, D.spin);
        plane = Math.min(plane, z - (D.outer * 1.08 + 3) * D.rs);
      } else plane = Math.min(plane, z - l.horizon * 1.05);
      n++;
    }
    for (let i = n; i < MAX; i++) {
      u[i * 7].set(-100, -100, 0, 0);
      u[i * 7 + 1].set(1e9, 0, 0, 1);
      u[i * 7 + 2].set(0, 0, 0, 0);
    }
    const s = this.shell;
    u[14].set(s.pos.x, s.pos.y, s.pos.z, s.radius);
    u[15].set(s.thickness, Math.max(s.amount, 0), twist[0], twist[1]);
    if (s.amount > 0) plane = Math.min(plane, -this._v.copy(s.pos).applyMatrix4(camera.matrixWorldInverse).z - s.radius);
    return Number.isFinite(plane) ? Math.max(plane, near * 1.5) : null;
  }

  /** Places the plane in front of the camera and passes the lenses to it. */
  update(_dt: number, camera: THREE.Camera): void {
    const showing = this.showing();
    if (!this.mesh) {
      if (!showing) return;
      this.build();
    }
    const mesh = this.mesh!;
    mesh.visible = false;
    const cam = camera as THREE.PerspectiveCamera;
    if (!showing || !cam.isPerspectiveCamera) return;
    camera.updateMatrixWorld();
    const height = innerHeight * (globalThis.devicePixelRatio || 1);
    const depth = this.pack(cam, height);
    if (depth === null) return;
    camera.getWorldDirection(this._fwd.value);
    camera.getWorldPosition(this._cam);
    camera.getWorldQuaternion(this._q);
    const halfH = depth * Math.tan(THREE.MathUtils.degToRad(cam.fov) / 2) * 1.05;
    mesh.position.copy(this._cam).addScaledVector(this._fwd.value, depth);
    mesh.quaternion.copy(this._q);
    mesh.scale.set(halfH * cam.aspect, halfH, 1);
    mesh.visible = true;
  }
}
