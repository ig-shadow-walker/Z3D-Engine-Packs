// Volumes: raymarched media - fire balls, smoke, gas, dust columns, light shafts - inside a sphere,
// box or capsule (the engine's vfx::volumes; after Ultra Elements' Volumes.js).
//
// A spell brings the medium as a function that builds TSL (called a few times per step):
//
//   const heat = uniform(0);
//   const v = fx.volumes.add({ shape: "capsule", sample: (pw, pl, { dt, time }) => ({
//     sigma: ..., albedo: ..., emission: ... }) });     // 1/m, single-scattering albedo, glow per metre
//   v.visible = true; v.position.copy(at); v.scale.set(0.6, 1, 0.6);   // half extents
//
// pw is the world position, pl -1..1 over the half extents, dt this ray's step (fade noise the
// march can't resolve). The march is the original's: trapezoid slabs, the sun (Henyey-Greenstein,
// one shadow tap, a wide lobe for multiple scattering), the ambient light, and the brightest effect
// light with its own tap; lighting on every second occupied sample; steps from the size on screen.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { shapeMaterial, type Expr, type FxShared } from "./fx";

// TSL's own types fight mixed float/vector maths (see fx.ts `Expr`).
const { abs, cameraPosition, clamp, dot, exp, float, frontFacing, Discard, Fn, If, int, Loop, Break, length, max, min, mix, normalize, positionWorld, select, sqrt, uniform, vec2, vec3, vec4 } = TSL as Expr;

export type VolumeShape = "sphere" | "box" | "capsule";

export interface VolumeSample {
  /** Extinction, 1/m. */
  sigma: Expr;
  /** Single-scattering albedo (vec3). */
  albedo: Expr;
  /** Glow per metre (vec3), in the original's units. */
  emission: Expr;
}

export interface VolumeDesc {
  name?: string;
  shape?: VolumeShape;
  sample: (pw: Expr, pl: Expr, ctx: { dt: Expr; time: Expr }) => VolumeSample;
  /** The most steps a ray takes (default 32). */
  maxSteps?: number;
}

/** A volume, steered each frame. */
export interface Volume {
  readonly mesh: THREE.Mesh;
  /** Its centre (the mesh's). */
  readonly position: THREE.Vector3;
  /** Half extents in metres (capsule: radius, half length). */
  readonly scale: THREE.Vector3;
  readonly quaternion: THREE.Quaternion;
  visible: boolean;
  maxSteps: number;
  /** The highest step count whatever maxSteps says (24; up to 64 for fine structure). */
  stepCap: number;
  /** Henyey-Greenstein asymmetry. */
  g: number;
  /** The sun-shadow tap, as a share of the smallest half extent. */
  shadowTap: number;
  ambient: number;
  sun: number;
  /** Rays stop at this height (null: they don't). */
  floor: number | null;
}

interface Inner extends Volume {
  shape: VolumeShape;
  u: {
    center: Expr;
    rot: Expr;
    scale: Expr;
    steps: Expr;
    light: Expr;
    floor: Expr;
    inside: Expr;
  };
}

/** The highest step count (the original's high quality `volumeSteps`). */
const STEP_CAP = 24;
const PI = Math.PI;

const hgPhase = (mu: Expr, g: Expr) => {
  const g2 = g.mul(g);
  return float(1).sub(g2).div(float(4 * PI).mul(float(1).add(g2).sub(g.mul(mu).mul(2)).pow(1.5)));
};

const lightFalloff = (d: Expr, range: Expr) => {
  const x = d.div(range).toVar();
  x.assign(x.mul(x));
  x.assign(x.mul(x));
  const w = clamp(float(1).sub(x), 0, 1);
  return w.mul(w).div(d.mul(d).add(1));
};

function capsuleNear(ro: Expr, rd: Expr, hy: Expr, ra: Expr): Expr {
  const ba = vec3(0, hy.mul(2), 0);
  const oa = ro.sub(vec3(0, hy.negate(), 0));
  const baba = dot(ba, ba), bard = dot(ba, rd), baoa = dot(ba, oa), rdoa = dot(rd, oa), oaoa = dot(oa, oa);
  const a = baba.sub(bard.mul(bard));
  const b = baba.mul(rdoa).sub(baoa.mul(bard));
  const c = baba.mul(oaoa).sub(baoa.mul(baoa)).sub(ra.mul(ra).mul(baba));
  const h = b.mul(b).sub(a.mul(c));
  const result = float(-1).toVar();
  If(h.greaterThanEqual(0), () => {
    const t = b.negate().sub(sqrt(h)).div(a);
    const y = baoa.add(t.mul(bard));
    If(y.greaterThan(0).and(y.lessThan(baba)), () => {
      result.assign(t);
    }).Else(() => {
      const oc = select(y.lessThanEqual(0), oa, ro.sub(vec3(0, hy, 0)));
      const b2 = dot(rd, oc);
      const h2 = b2.mul(b2).sub(dot(oc, oc).sub(ra.mul(ra)));
      If(h2.greaterThan(0), () => {
        result.assign(b2.negate().sub(sqrt(h2)));
      });
    });
  });
  return result;
}

function volumeHit(shape: VolumeShape, o: Expr, d: Expr, s: Expr): Expr {
  if (shape === "sphere") {
    const oc = o.div(s), rd = d.div(s);
    const a = dot(rd, rd), b = dot(oc, rd), c = dot(oc, oc).sub(1);
    const h = b.mul(b).sub(a.mul(c));
    const hs = sqrt(max(h, 0));
    return select(h.lessThan(0), vec2(1, -1), vec2(b.negate().sub(hs), b.negate().add(hs)).div(a));
  }
  if (shape === "box") {
    const dd = select(abs(d).lessThan(vec3(1e-6)), vec3(1e-6), d);
    const m = vec3(1).div(dd);
    const n = m.mul(o);
    const k = abs(m).mul(s);
    const t1 = n.negate().sub(k), t2 = n.negate().add(k);
    return vec2(max(max(t1.x, t1.y), t1.z), min(min(t2.x, t2.y), t2.z));
  }
  const ra = s.x, hy = max(s.y.sub(ra), 1e-4);
  const far = length(o).add(s.y.add(ra).mul(2));
  const tb = capsuleNear(o.add(d.mul(far)), d.negate(), hy, ra);
  const q = vec3(o.x, o.y.sub(clamp(o.y, hy.negate(), hy)), o.z);
  const near = select(dot(q, q).lessThan(ra.mul(ra)), float(0), capsuleNear(o, d, hy, ra));
  return select(tb.lessThan(0), vec2(1, -1), vec2(near, far.sub(tb)));
}

function sphereProxy(): THREE.BufferGeometry {
  const g = new THREE.IcosahedronGeometry(1, 2);
  const p = g.attributes.position;
  const a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3(), n = new THREE.Vector3();
  let inner = 1;
  for (let i = 0; i < p.count; i += 3) {
    a.fromBufferAttribute(p, i);
    b.fromBufferAttribute(p, i + 1);
    c.fromBufferAttribute(p, i + 2);
    n.subVectors(c, b).cross(a.clone().sub(b)).normalize();
    inner = Math.min(inner, Math.abs(n.dot(a)));
  }
  return g.scale(1.01 / inner, 1.01 / inner, 1.01 / inner);
}

/** The scene's sun and sky in the original's units, as effect shaders light media with them: the
 * first directional light (its intensity over 3 as the sun's share of 9.7, like the pool) and the
 * hemisphere and ambient lights (their average colour times intensity). */
export function sceneLight(scene: THREE.Scene, sunDir: THREE.Vector3, sunColor: THREE.Vector3, ambient: THREE.Vector3): void {
  let sun: THREE.DirectionalLight | null = null;
  const sky = new THREE.Vector3();
  let skies = 0;
  scene.traverse((o) => {
    if (!o.visible) return;
    if (!sun && (o as THREE.DirectionalLight).isDirectionalLight) sun = o as THREE.DirectionalLight;
    const h = o as THREE.HemisphereLight;
    if (h.isHemisphereLight) {
      sky.x += ((h.color.r + h.groundColor.r) / 2) * h.intensity;
      sky.y += ((h.color.g + h.groundColor.g) / 2) * h.intensity;
      sky.z += ((h.color.b + h.groundColor.b) / 2) * h.intensity;
      skies++;
    }
    const a = o as THREE.AmbientLight;
    if (a.isAmbientLight) {
      sky.x += a.color.r * a.intensity;
      sky.y += a.color.g * a.intensity;
      sky.z += a.color.b * a.intensity;
      skies++;
    }
  });
  if (sun) {
    const s = sun as THREE.DirectionalLight;
    sunDir.copy(s.position).sub(s.target.position).normalize();
    // A three.js sun's intensity is already in the original's units (its arena's sun is 9.7).
    const k = s.intensity;
    sunColor.set(s.color.r * k, s.color.g * k, s.color.b * k);
  }
  if (skies) ambient.copy(sky);
}

export class Volumes {
  readonly list: Inner[] = [];
  private readonly proxies: Record<VolumeShape, THREE.BufferGeometry>;
  /** The sun, in the original's units (from the scene's first directional light). */
  private readonly sunDir = uniform(new THREE.Vector3(0.3, 0.9, 0.2));
  private readonly sunColor = uniform(new THREE.Vector3(9.7, 9.7, 9.7));
  private readonly ambient = uniform(new THREE.Vector3(0.56, 0.62, 0.74));
  /** The brightest effect light: position and range; colour times intensity. */
  private readonly lightPos = uniform(new THREE.Vector4(0, 0, 0, 0));
  private readonly lightColor = uniform(new THREE.Vector3(0, 0, 0));

  constructor(
    readonly scene: THREE.Scene,
    readonly shared: FxShared,
  ) {
    const box = new THREE.BoxGeometry(2, 2, 2);
    this.proxies = { sphere: sphereProxy(), box, capsule: box };
  }

  /** Adds a volume (hidden until shown); at set-up only (each is its own shader). */
  add(desc: VolumeDesc): Volume {
    const shape = desc.shape ?? "sphere";
    const u = {
      center: uniform(new THREE.Vector3()),
      rot: uniform(new THREE.Matrix3()),
      scale: uniform(new THREE.Vector3(1, 1, 1)),
      steps: uniform(8),
      light: uniform(new THREE.Vector4(0.3, 0.3, 1, 1)),
      floor: uniform(0),
      inside: uniform(0),
    };
    const shared = this.shared;
    const sunDir = this.sunDir, sunColor = this.sunColor, ambientU = this.ambient, lightPos = this.lightPos, lightColor = this.lightColor;
    const color = Fn(() => {
      If(frontFacing.equal(u.inside.greaterThan(0.5)), () => {
        Discard();
      });
      const cam = cameraPosition;
      const rd = normalize(positionWorld.sub(cam));
      const o = u.rot.mul(cam.sub(u.center));
      const d = u.rot.mul(rd);
      const s = u.scale;
      const hit = volumeHit(shape, o, d, s);
      const t0 = max(hit.x, 0);
      const t1 = hit.y.toVar();
      If(rd.y.lessThan(-1e-5).and(cam.y.greaterThan(u.floor)), () => {
        t1.assign(min(t1, cam.y.sub(u.floor).div(rd.y.negate())));
      });
      If(t1.lessThanEqual(t0), () => {
        Discard();
      });
      const steps = int(u.steps);
      const dt = t1.sub(t0).div(u.steps);
      const ctx = { dt, time: shared.time };
      const t = t0.add(dt.mul(0.5)).toVar();
      const len = dt.mul(0.5).toVar();
      const tap = u.light.y;
      const tapS = u.rot.mul(sunDir.mul(tap));
      const sun = sunColor.mul(u.light.w).mul(hgPhase(dot(sunDir, rd), u.light.x).mul(4 * PI));
      const amb = ambientU.mul(u.light.z);
      const hasLight = lightPos.w.greaterThan(0);
      const scat = vec3(0).toVar(), emitted = vec3(0).toVar(), lin = vec3(0).toVar();
      const T = float(1).toVar(), odSun = float(0).toVar(), odL = float(0).toVar();
      const sP = float(0).toVar(), aP = vec3(0).toVar(), eP = vec3(0).toVar();
      const lit = int(0).toVar();
      Loop({ start: int(0), end: int(65), type: "int", condition: "<" }, ({ i }: { i: Expr }) => {
        If(i.greaterThan(steps).or(T.lessThan(0.01)), () => {
          Break();
        });
        const sigma = sP.toVar(), albedo = aP.toVar(), e = eP.toVar();
        If(i.lessThan(steps), () => {
          const ps = o.add(d.mul(t));
          const pw = cam.add(rd.mul(t));
          const smp = desc.sample(pw, ps.div(s), ctx);
          sigma.assign(smp.sigma);
          albedo.assign(smp.albedo);
          e.assign(smp.emission);
          If(sigma.greaterThan(1e-4), () => {
            const k = lit.bitAnd(3);
            If(k.bitAnd(1).equal(0).and(max(albedo.r, max(albedo.g, albedo.b)).greaterThan(1e-3)), () => {
              If(k.equal(0), () => {
                const s2 = desc.sample(pw.add(sunDir.mul(tap)), ps.add(tapS).div(s), ctx);
                odSun.assign(sigma.add(s2.sigma).mul(tap));
              });
              const lightIn = vec3(0).toVar();
              If(hasLight, () => {
                const ld = lightPos.xyz.sub(pw);
                const ll = length(ld);
                If(k.equal(2).or(lit.equal(0)), () => {
                  const dl = min(tap, ll.mul(0.5));
                  const stepL = ld.mul(dl.div(max(ll, 1e-4)));
                  const s3 = desc.sample(pw.add(stepL), ps.add(u.rot.mul(stepL)).div(s), ctx);
                  odL.assign(sigma.add(s3.sigma).mul(dl));
                });
                const l = ld.div(max(ll, 1e-4));
                lightIn.assign(lightColor.mul(lightFalloff(ll, lightPos.w)).mul(hgPhase(dot(l, rd), u.light.x).mul(4 * PI)));
              });
              lin.assign(
                sun.mul(exp(odSun.negate()).add(exp(odSun.mul(-0.25)).mul(0.25)))
                  .add(amb.mul(mix(0.35, 1.0, exp(odSun.mul(-0.5)))))
                  .add(lightIn.mul(exp(odL.negate()).add(exp(odL.mul(-0.25)).mul(0.25)))),
              );
            });
            lit.addAssign(1);
          });
        }).Else(() => {
          len.assign(dt.mul(0.5));
        });
        const first = i.equal(0);
        const sg = select(first, sigma, sigma.add(sP).mul(0.5));
        const eg = select(first, e, e.add(eP).mul(0.5));
        const ag = select(first, albedo, albedo.add(aP).mul(0.5));
        sP.assign(sigma);
        aP.assign(albedo);
        eP.assign(e);
        If(sg.greaterThan(1e-4), () => {
          const tr = exp(sg.negate().mul(len));
          const a = T.mul(float(1).sub(tr));
          scat.addAssign(ag.mul(lin).mul(a));
          emitted.addAssign(eg.mul(a).div(sg));
          T.mulAssign(tr);
        }).Else(() => {
          emitted.addAssign(eg.mul(T).mul(len));
        });
        t.addAssign(dt);
        len.assign(dt);
      });
      const alpha = clamp(float(1).sub(T), 0, 0.999);
      If(alpha.lessThan(0.002).and(dot(emitted, emitted).lessThan(1e-6)), () => {
        Discard();
      });
      return vec4(scat.add(shared.emit(emitted)), alpha);
    })();
    const material = shapeMaterial("premultiplied", color, { doubleSided: true });
    const mesh = new THREE.Mesh(this.proxies[shape], material);
    mesh.name = desc.name ?? "Volume";
    mesh.visible = false;
    mesh.frustumCulled = false;
    this.scene.add(mesh);
    const v: Inner = {
      mesh,
      position: mesh.position,
      scale: mesh.scale,
      quaternion: mesh.quaternion,
      visible: false,
      maxSteps: desc.maxSteps ?? 32,
      stepCap: STEP_CAP,
      g: 0.3,
      shadowTap: 0.3,
      ambient: 1,
      sun: 1,
      floor: 0,
      shape,
      u,
    };
    this.list.push(v);
    return v;
  }

  private readonly _p = new THREE.Vector3();
  private readonly _q = new THREE.Quaternion();
  private readonly _s = new THREE.Vector3();
  private readonly _m = new THREE.Matrix4();
  private readonly _l = new THREE.Vector3();

  update(_dt: number, camera: THREE.Camera): void {
    if (!this.list.length) return;
    sceneLight(this.scene, this.sunDir.value, this.sunColor.value, this.ambient.value);
    let best: THREE.PointLight | null = null;
    this.scene.traverse((o) => {
      const p = o as THREE.PointLight;
      if (p.isPointLight && p.visible && p.intensity > 0 && p.name.startsWith("Effect light") && (!best || p.intensity > best.intensity)) best = p;
    });
    if (best) {
      const b = best as THREE.PointLight;
      b.getWorldPosition(this._l);
      this.lightPos.value.set(this._l.x, this._l.y, this._l.z, Math.max(b.distance, 0.01));
      this.lightColor.value.set(b.color.r * b.intensity, b.color.g * b.intensity, b.color.b * b.intensity);
    } else this.lightPos.value.w = 0;
    const cam = camera as THREE.PerspectiveCamera;
    camera.updateMatrixWorld();
    const camPos = this._l.setFromMatrixPosition(camera.matrixWorld).clone();
    const height = typeof innerHeight === "number" ? innerHeight * Math.min(devicePixelRatio || 1, 2) : 720;
    const pxPerM = 0.5 * (height * 0.5) * (cam.isPerspectiveCamera ? 1 / Math.tan(THREE.MathUtils.degToRad(cam.fov) / 2) : 1);
    for (const v of this.list) {
      const m = v.mesh;
      m.visible = v.visible;
      if (!v.visible) continue;
      m.updateMatrixWorld();
      m.matrixWorld.decompose(this._p, this._q, this._s);
      const s = this._s.max(new THREE.Vector3(1e-4, 1e-4, 1e-4));
      v.u.center.value.copy(this._p);
      v.u.scale.value.copy(s);
      const inv = this._q.clone().invert();
      v.u.rot.value.setFromMatrix4(this._m.makeRotationFromQuaternion(inv));
      v.u.light.value.set(v.g, v.shadowTap * Math.min(s.x, s.y, s.z), v.ambient, v.sun);
      v.u.floor.value = v.floor ?? -1e9;
      const local = camPos.clone().sub(this._p).applyQuaternion(inv);
      let inside: boolean;
      if (v.shape === "sphere") inside = local.clone().divide(s).length() < 1.02;
      else if (v.shape === "box") inside = Math.abs(local.x) < s.x * 1.02 && Math.abs(local.y) < s.y * 1.02 && Math.abs(local.z) < s.z * 1.02;
      else {
        const hy = Math.max(s.y - s.x, 1e-4);
        inside = Math.hypot(local.x, local.y - THREE.MathUtils.clamp(local.y, -hy, hy), local.z) < s.x * 1.02;
      }
      v.u.inside.value = inside ? 1 : 0;
      const r = Math.max(s.x, s.y, s.z), dist = this._p.distanceTo(camPos);
      const px = dist > r ? (r * pxPerM) / dist : Infinity;
      v.u.steps.value = Math.max(4, Math.min(v.maxSteps, v.stepCap, 64, Math.max(8, Math.ceil(px / 5))));
    }
  }
}
