// Metaballs: raymarched liquid blobs (an acid orb, a water whip) over the refracted scene, after
// Ultra Elements' Metaballs.js - the three.js twin of the engine's vfx::metaballs. A handle is up to
// 10 smooth-unioned spheres the effect moves each frame, sphere-traced inside a bounding sphere:
// smooth union, a travelling wobble and acid blisters, Fresnel sky and sun over the scene behind
// (Beer-Lambert tinted), plus the acid's inner glow.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { type Expr, type FxShared } from "./fx";
import { sceneLight } from "./volumes";
import { fresnel, premultipliedBlend, sceneColor } from "./scene";

// TSL untyped: its types fight mixed float/vector maths (see fx.ts `Expr`).
const {abs, cameraPosition, clamp, cos, dot, exp, float, floor, Fn, fract, If, int, Loop, Break, max, min, mix, normalize, positionWorld, pow, reflect,
  refract, screenUV, sin, smoothstep, sqrt, uniform, uniformArray, vec2, vec3, vec4} = TSL as Expr;

export const MAX_SPHERES = 10;
const MAX_BALLS = 4;
const BUBBLE_CELL = 0.12;
const BUBBLE_H = BUBBLE_CELL * 0.33 * 0.35;

export type MetaballPreset = "water" | "acid";

export class Metaball {
  active = false;
  readonly spheres = Array.from({ length: MAX_SPHERES }, () => new THREE.Vector4());
  count = 0;
  readonly absorption = new THREE.Vector3();
  turbidity = 0;
  readonly scatterColor = new THREE.Vector3();
  readonly emission = new THREE.Vector3();
  k = 0.25;
  wobble = 0.02;
  bubbles = 0;
  corrosion = 0;
  ior = 1.33;
  roughness = 0.03;
  refraction = 1.6;
  rim = 0.5;

  set(i: number, x: number, y: number, z: number, r: number): void {
    if (i < MAX_SPHERES) this.spheres[i].set(x, y, z, r);
  }

  apply(preset: MetaballPreset): void {
    if (preset === "acid") {
      const c = 0.04;
      this.absorption.set(0.45 / c, 0.1 / c, 1.1 / c);
      this.turbidity = 0.08 / c;
      this.scatterColor.set(0.05, 0.1, 0.004);
      this.emission.set(0.14, 1.0, 0.05);
      [this.k, this.wobble, this.bubbles, this.corrosion, this.ior, this.roughness, this.refraction, this.rim] = [0.3, 0.025, 1, 1, 1.36, 0.07, 1.2, 0.4];
    } else {
      const c = 0.12;
      this.absorption.set(0.36 / c, 0.045 / c, 0.06 / c);
      this.turbidity = 0.02 / c;
      this.scatterColor.set(0, 0.085, 0.085);
      this.emission.set(0, 0, 0);
      [this.k, this.wobble, this.bubbles, this.corrosion, this.ior, this.roughness, this.refraction, this.rim] = [0.25, 0.02, 0, 0, 1.33, 0.03, 1.6, 0.5];
    }
  }
}

interface Slot {
  ball: Metaball;
  mesh: THREE.Mesh;
  spheres: Expr;
  shape: Expr;
  optics: Expr;
  absorb: Expr;
  scatter: Expr;
  emission: Expr;
}

export class Metaballs {
  private readonly slots: Slot[] = [];
  private readonly sunDir = uniform(new THREE.Vector3(0.3, 0.9, 0.2));
  private readonly sunColor = uniform(new THREE.Vector3(1, 1, 1));
  private readonly ambient = uniform(new THREE.Vector3(0.25, 0.27, 0.32));

  constructor(
    readonly scene: THREE.Scene,
    readonly shared: FxShared,
  ) {}

  private build(): void {
    const geo = new THREE.IcosahedronGeometry(1, 3);
    for (let i = 0; i < MAX_BALLS; i++) {
      const spheres = uniformArray(Array.from({ length: MAX_SPHERES }, () => new THREE.Vector4()), "vec4");
      const shape = uniform(new THREE.Vector4());
      const optics = uniform(new THREE.Vector4());
      const absorb = uniform(new THREE.Vector4());
      const scatter = uniform(new THREE.Vector4());
      const emission = uniform(new THREE.Vector4());
      const m = new THREE.MeshBasicNodeMaterial();
      m.colorNode = this.shader(spheres, shape, optics, absorb, scatter, emission);
      premultipliedBlend(m);
      m.side = THREE.FrontSide;
      m.lights = false;
      m.fog = false;
      const mesh = new THREE.Mesh(geo, m);
      mesh.frustumCulled = false;
      mesh.visible = false;
      mesh.renderOrder = 5;
      mesh.name = `Metaball ${i}`;
      this.scene.add(mesh);
      this.slots.push({ ball: new Metaball(), mesh, spheres, shape, optics, absorb, scatter, emission });
    }
  }

  acquire(preset: MetaballPreset): Metaball | null {
    if (!this.slots.length) this.build();
    const s = this.slots.find((x) => !x.ball.active);
    if (!s) return null;
    const b = new Metaball();
    b.apply(preset);
    b.active = true;
    s.ball = b;
    return b;
  }

  release(b: Metaball | null): void {
    if (b) {
      b.active = false;
      b.count = 0;
    }
  }

  private shader(spheres: Expr, shape: Expr, optics: Expr, absorb: Expr, scatter: Expr, emission: Expr): Expr {
    const sh = this.shared;
    const time = sh.time;
    const count = scatter.w.toInt();
    const sph = (j: Expr) => spheres.element(j);
    const base = (p: Expr) => {
      const d = float(1e4).toVar();
      const k = max(shape.x, 1e-4);
      Loop({ start: int(0), end: int(MAX_SPHERES), type: "int", condition: "<" }, ({ i }: { i: Expr }) => {
        If(i.greaterThanEqual(count), () => {
          Break();
        });
        const s = sph(i);
        const a = p.sub(s.xyz).length().sub(s.w);
        const h = max(k.sub(abs(a.sub(d))), 0).div(k);
        d.assign(min(a, d).sub(h.mul(h).mul(k).mul(0.25)));
      });
      return d;
    };
    const baseGrad = (p: Expr) => {
      const d = float(1e4).toVar();
      const g = vec3(0, 1, 0).toVar();
      const k = max(shape.x, 1e-4);
      Loop({ start: int(0), end: int(MAX_SPHERES), type: "int", condition: "<" }, ({ i }: { i: Expr }) => {
        If(i.greaterThanEqual(count), () => {
          Break();
        });
        const s = sph(i);
        const dp = p.sub(s.xyz);
        const l = dp.length();
        const a = l.sub(s.w);
        const h = max(k.sub(abs(a.sub(d))), 0).div(k);
        const ga = dp.div(max(l, 1e-6));
        If(a.lessThan(d), () => {
          g.assign(mix(ga, g, h.mul(0.5)));
        }).Else(() => {
          g.assign(mix(g, ga, h.mul(0.5)));
        });
        d.assign(min(a, d).sub(h.mul(h).mul(k).mul(0.25)));
      });
      return g;
    };
    const W1 = vec3(5.1, 3.3, -2.7), W2 = vec3(-2.2, 6.3, 3.9), W3 = vec3(3.7, -1.9, 5.8);
    const wobble = (q: Expr) => sin(dot(q, W1).add(time.mul(3.1))).add(sin(dot(q, W2).sub(time.mul(2.3)))).add(sin(dot(q, W3).add(time.mul(4.2)))).div(3);
    const wobbleGrad = (q: Expr) =>
      W1.mul(cos(dot(q, W1).add(time.mul(3.1)))).add(W2.mul(cos(dot(q, W2).sub(time.mul(2.3))))).add(W3.mul(cos(dot(q, W3).add(time.mul(4.2))))).div(3);
    const hash33 = (c: Expr) => {
      const p3 = fract(c.mul(vec3(0.1031, 0.103, 0.0973))).toVar();
      p3.addAssign(dot(p3, p3.yxz.add(33.33)));
      return fract(p3.xxy.add(p3.yxx).mul(p3.zyx));
    };
    // blister: x height, yzw gradient (and glow through a second call)
    const blister = (q: Expr) => {
      const c = floor(q.div(BUBBLE_CELL));
      const h = hash33(c);
      const life = fract(h.x.mul(7).add(time.mul(h.y.mul(0.5).add(0.25))));
      const o = q.sub(c.add(0.5).add(h.sub(0.5).mul(0.3)).mul(BUBBLE_CELL));
      const rad = max(sqrt(life).mul(BUBBLE_CELL * 0.33), 1e-4);
      const s = max(float(1).sub(dot(o, o).div(rad.mul(rad))), 0);
      return { h: rad.mul(0.35).mul(s).mul(s), g: o.mul(s).mul(-1.4).div(rad), glow: s.mul(s).mul(smoothstep(0.7, 1.0, life)) };
    };

    return Fn(() => {
      const ro = cameraPosition;
      const rd = normalize(positionWorld.sub(ro)).toVar();
      const k = shape.x, pad = shape.y.add(shape.z.mul(BUBBLE_H));
      const anchor = sph(int(0)).xyz;
      // Bound: the mesh is the bounding sphere, so the march runs from this front face across it.
      const t0 = positionWorld.sub(ro).length().toVar();
      const t1 = t0.add(emission.w.mul(2));
      const tExit = float(0).toVar();
      Loop({ start: int(0), end: int(MAX_SPHERES), type: "int", condition: "<" }, ({ i }: { i: Expr }) => {
        If(i.greaterThanEqual(count), () => {
          Break();
        });
        const s = sph(i);
        const oc = s.xyz.sub(ro);
        const b = dot(oc, rd);
        const c = dot(oc, oc).sub(b.mul(b));
        const r = s.w.add(k.mul(0.25));
        const h = r.mul(r).sub(c);
        If(h.greaterThan(0), () => {
          tExit.assign(max(tExit, b.add(sqrt(h))));
        });
      });
      const t = t0.toVar(), best = float(1e9).toVar(), tBest = t0.toVar();
      const hit = float(0).toVar();
      const relax = float(1).div(shape.y.mul(7.2).add(shape.z.mul(0.55)).add(1));
      Loop({ start: int(0), end: int(32), type: "int", condition: "<" }, ({ i }: { i: Expr }) => {
        const p = ro.add(rd.mul(t));
        const b = base(p);
        const px = t.mul(0.0015);
        const q = p.sub(anchor);
        const dd = shape.y.mul(wobble(q)).add(shape.z.mul(blister(q).h));
        const d = b.sub(dd);
        If(d.lessThan(best.mul(px)), () => {
          best.assign(d.div(px));
          tBest.assign(t);
        });
        const bar = px.mul(float(i).mul(0.03125).add(0.5));
        If(d.lessThan(bar), () => {
          hit.assign(1);
          Break();
        });
        t.addAssign(max(d.mul(relax), b.sub(pad)).max(px.mul(0.25)));
        If(t.greaterThan(t1), () => {
          Break();
        });
      });
      const cov = mix(float(1).sub(smoothstep(0.5, 1.5, best)), float(1), hit).toVar();
      If(cov.lessThan(0.01), () => {
        cov.assign(0);
      });
      const tHit = mix(tBest, t, hit);
      const p = ro.add(rd.mul(tHit));
      const q = p.sub(anchor);
      const bl = blister(q);
      const n = normalize(baseGrad(p).sub(wobbleGrad(q).mul(shape.y)).sub(bl.g.mul(shape.z))).toVar();
      const thick = max(tExit.sub(tHit), 0);
      const v = rd.negate();
      const nov = max(dot(n, v), 0);
      const F = fresnel(nov, 0.02);
      const r = reflect(rd, n);
      const up = clamp(r.y.mul(0.5).add(0.5), 0, 1);
      const refl = this.ambient.mul(mix(0.35, 1.6, up)).add(this.sunColor.mul(pow(max(dot(r, this.sunDir), 0), 300)).mul(8));
      const hv = normalize(this.sunDir.add(v));
      const spec = this.sunColor.mul(pow(max(dot(n, hv), 0), 400)).mul(max(dot(n, this.sunDir), 0)).mul(6);
      const rr = refract(rd, n, float(1).div(optics.x));
      const uv = screenUV.add(rr.sub(rd).xy.mul(vec2(1, -1)).mul(thick).mul(optics.z).mul(0.15));
      const refr = sceneColor(clamp(uv, 0.001, 0.999));
      const T = exp(absorb.xyz.add(absorb.w).negate().mul(thick));
      const fwd = pow(clamp(dot(rd, this.sunDir), 0, 1), 12);
      const inscatter = scatter.xyz.mul(this.ambient.add(this.sunColor.mul(max(this.sunDir.y, 0).add(fwd.mul(1.5)))));
      const body = refr.mul(T).add(sh.emit(inscatter).mul(float(1).sub(T))).toVar();
      const edge = smoothstep(0.05, 0.6, nov);
      const qs = q.add(vec3(0, time.mul(0.06), 0));
      const swirl = sh.noise3(qs.add(rd.mul(thick).mul(0.3)).mul(0.7)).mul(0.6).add(sh.noise3(qs.add(rd.mul(thick).mul(0.7)).mul(1.3).add(0.5)).mul(0.4));
      const core = float(1).sub(exp(thick.mul(-2)));
      const own = emission.xyz.mul(core.mul(core).mul(swirl.mul(swirl).mul(2.5).add(0.1)).mul(mix(float(1), edge.mul(edge), shape.w)).add(bl.glow.mul(shape.z).mul(4)));
      body.mulAssign(mix(float(1), edge.mul(0.75).add(0.25), shape.w));
      const rim = pow(float(1).sub(nov), 5).mul(optics.w);
      const lit = mix(body, sh.emit(refl), F).add(sh.emit(spec.add(own).add(mix(this.ambient.add(this.sunColor.mul(0.3)), emission.xyz.mul(0.8), shape.w).mul(rim))));
      return vec4(lit.mul(cov), cov);
    })();
  }

  /** Each frame: bound each blob and pass its numbers. */
  update(_dt: number, _camera: THREE.Camera): void {
    if (!this.slots.length) return;
    let lit = false;
    for (const s of this.slots) {
      const b = s.ball, n = Math.min(b.count, MAX_SPHERES);
      if (!b.active || n === 0) {
        s.mesh.visible = false;
        continue;
      }
      if (!lit) {
        sceneLight(this.scene, this.sunDir.value as THREE.Vector3, this.sunColor.value as THREE.Vector3, this.ambient.value as THREE.Vector3);
        lit = true;
      }
      let cx = 0, cy = 0, cz = 0;
      for (let i = 0; i < n; i++) {
        cx += b.spheres[i].x / n;
        cy += b.spheres[i].y / n;
        cz += b.spheres[i].z / n;
      }
      let r = 0;
      for (let i = 0; i < n; i++) r = Math.max(r, Math.hypot(b.spheres[i].x - cx, b.spheres[i].y - cy, b.spheres[i].z - cz) + b.spheres[i].w);
      r += b.k + b.wobble + b.bubbles * BUBBLE_H + 0.02;
      s.mesh.visible = true;
      s.mesh.position.set(cx, cy, cz);
      s.mesh.scale.setScalar(r);
      const arr = s.spheres.array as THREE.Vector4[];
      for (let i = 0; i < MAX_SPHERES; i++) arr[i].copy(b.spheres[i]);
      (s.shape.value as THREE.Vector4).set(b.k, b.wobble, b.bubbles, b.corrosion);
      (s.optics.value as THREE.Vector4).set(b.ior, b.roughness, b.refraction, b.rim);
      (s.absorb.value as THREE.Vector4).set(b.absorption.x, b.absorption.y, b.absorption.z, b.turbidity);
      (s.scatter.value as THREE.Vector4).set(b.scatterColor.x, b.scatterColor.y, b.scatterColor.z, n);
      (s.emission.value as THREE.Vector4).set(b.emission.x, b.emission.y, b.emission.z, r);
    }
  }
}
