// Shockwaves: expanding shock shells and ground rings that bend the scene behind them (a radial
// screen-space distortion proportional to how much shell the view ray crosses, so the rim reads as
// a lens) and may glow at their front (the engine's vfx::shocks; after Ultra Elements'
// Shockwaves.js). Fire and forget: `spawn`; a pool of 16 ages them out, and a new one replaces the
// most advanced when it's full. Radius `r0 + (r1 - r0) x^0.4`, emission `(1 - x)^3`, distortion
// `(1 - x)^1.5` after a 5% attack; `distortion` is metres of apparent displacement.

import * as THREE from "three/webgpu";
import { cameraPosition, clamp, Discard, dot, exp, float, Fn, If, length, max, normalize, positionWorld, screenSize, screenUV, select, sqrt, step, uniform, vec2, vec4 } from "three/tsl";
import type { Expr, FxShared } from "./fx";
import { fragmentViewZ, premultipliedBlend, sceneColor, softFade, worldToScreenUV } from "./scene";

export const MAX = 16;

/** A shockwave to spawn (the original's options; left out: its defaults). */
export interface Shock {
  pos: THREE.Vector3;
  radius0?: number;
  radius1?: number;
  duration?: number;
  thickness?: number;
  distortion?: number;
  /** The glow's colour (linear), times `intensity`. */
  color?: THREE.Color;
  /** 0: no glow, only the bend. */
  intensity?: number;
  /** A ring on the floor instead of a sphere. */
  ground?: boolean;
}

export interface ShockSlot {
  index: number;
  active: boolean;
  age: number;
  pos: THREE.Vector3;
  radius0: number;
  radius1: number;
  duration: number;
  thickness: number;
  distortion: number;
  color: THREE.Color;
  intensity: number;
  ground: boolean;
}

/** Where a slot is through its life: radius, thickness, emission and displacement now. */
export function shockNow(s: ShockSlot): { x: number; radius: number; thickness: number; emission: number; distortion: number } {
  const x = Math.min(1, Math.max(0, s.age / Math.max(s.duration, 1e-4)));
  const k = 1 - x;
  return {
    x,
    radius: s.radius0 + (s.radius1 - s.radius0) * Math.pow(x, 0.4),
    thickness: s.thickness * (0.5 + 0.5 * x),
    emission: s.intensity * k * k * k,
    distortion: s.distortion * Math.pow(k, 1.5) * Math.min(1, x / 0.05),
  };
}

interface Drawn {
  mesh: THREE.Mesh;
  s0: THREE.UniformNode<"vec4", THREE.Vector4>;
  s1: THREE.UniformNode<"vec4", THREE.Vector4>;
  s2: THREE.UniformNode<"vec4", THREE.Vector4>;
  centre: THREE.UniformNode<"vec2", THREE.Vector2>;
  p11: THREE.UniformNode<"float", number>;
}

export class Shockwaves {
  readonly slots: ShockSlot[] = Array.from({ length: MAX }, (_, index) => ({
    index,
    active: false,
    age: 0,
    pos: new THREE.Vector3(),
    radius0: 0.2,
    radius1: 6,
    duration: 0.6,
    thickness: 0.6,
    distortion: 0.12,
    color: new THREE.Color(1, 1, 1),
    intensity: 0,
    ground: false,
  }));
  private drawn: Drawn[] = [];

  constructor(
    readonly scene: THREE.Scene,
    readonly shared: FxShared,
  ) {}

  /** Starts a shockwave (pos and color are copied); returns its slot. */
  spawn({ pos, radius0 = 0.2, radius1 = 6, duration = 0.6, thickness = 0.6, distortion = 0.12, color, intensity = 0, ground = false }: Shock): ShockSlot {
    let s = this.slots[0];
    for (const x of this.slots) {
      if (!x.active) {
        s = x;
        break;
      }
      if (x.age / x.duration > s.age / s.duration) s = x;
    }
    s.pos.copy(pos);
    Object.assign(s, { active: true, age: 0, radius0, radius1, duration, thickness, distortion, intensity, ground });
    if (color) s.color.copy(color);
    else s.color.setRGB(1, 1, 1);
    if (!this.drawn.length) this.build();
    return s;
  }

  clear(): void {
    for (const s of this.slots) s.active = false;
  }

  private build(): void {
    const geometry = new THREE.PlaneGeometry(2, 2);
    for (let i = 0; i < MAX; i++) {
      const s0 = uniform(new THREE.Vector4());
      const s1 = uniform(new THREE.Vector4());
      const s2 = uniform(new THREE.Vector4());
      const centre = uniform(new THREE.Vector2());
      const p11 = uniform(1);
      const shared = this.shared;
      const color = Fn(() => {
        const c = s0.xyz;
        const r = s1.x;
        const th = s1.y;
        const world = positionWorld;
        // ground: sharp leading edge, soft wake. sphere: the chord through the shell.
        const x = length(world.xz.sub(c.xz)).sub(r).div(th.mul(0.5));
        const ring = exp(x.mul(x).negate().mul(select(x.greaterThan(0), float(6), float(0.8))));
        const rd = normalize(world.sub(cameraPosition));
        const oc = c.sub(cameraPosition);
        const tc = dot(oc, rd);
        const rho2 = max(dot(oc, oc).sub(tc.mul(tc)), 0);
        const ro = r.add(th.mul(0.5));
        const ri = max(r.sub(th.mul(0.5)), 0);
        const chord = sqrt(max(ro.mul(ro).sub(rho2), 0)).sub(sqrt(max(ri.mul(ri).sub(rho2), 0)));
        const shell = chord.div(sqrt(max(ro.mul(ro).sub(ri.mul(ri)), 1e-6)));
        const prof = select(s0.w.greaterThan(0.5), ring, shell);
        If(prof.lessThan(1e-3), () => {
          Discard();
        });
        const vz = fragmentViewZ();
        const fade = softFade(0.3);
        const px = screenUV.mul(screenSize);
        const d = px.sub(centre.mul(screenSize));
        const dir = select(dot(d, d).greaterThan(1e-6), normalize(d), vec2(0, 0));
        const h = p11.mul(0.5).div(max(vz, 1e-3));
        const offset = dir.negate().mul(vec2(h.mul(screenSize.y).div(screenSize.x), h)).mul(s2.w).mul(fade).mul(prof);
        const p2 = prof.mul(prof);
        const glow: Expr = shared.emit(s2.xyz.mul(p2).mul(p2).mul(fade));
        const scene: Expr = sceneColor(clamp(screenUV.add(offset), 0, 1));
        const cover: Expr = step(1e-9, s2.w);
        return vec4(scene.mul(cover).add(glow), cover);
      })();
      const material = new THREE.MeshBasicNodeMaterial();
      material.colorNode = color;
      material.side = THREE.DoubleSide;
      material.fog = false;
      material.lights = false;
      premultipliedBlend(material);
      const mesh = new THREE.Mesh(geometry, material);
      mesh.name = `Shockwave ${i}`;
      mesh.frustumCulled = false;
      mesh.renderOrder = 900;
      mesh.visible = false;
      this.scene.add(mesh);
      this.drawn.push({ mesh, s0, s1, s2, centre, p11 });
    }
  }

  private readonly _f = new THREE.Vector3();
  private readonly _cam = new THREE.Vector3();

  /** Ages the waves and places their quads (spheres face the camera; rings lie flat). */
  update(dt: number, camera: THREE.Camera): void {
    for (const s of this.slots) {
      if (s.active) {
        s.age += dt;
        if (s.age >= s.duration) s.active = false;
      }
    }
    if (!this.drawn.length) return;
    camera.getWorldPosition(this._cam);
    const p11 = camera.projectionMatrix.elements[5];
    for (const s of this.slots) {
      const d = this.drawn[s.index];
      if (!s.active) {
        d.mesh.visible = false;
        continue;
      }
      const now = shockNow(s);
      const outer = now.radius + 0.75 * now.thickness;
      const toC = this._f.subVectors(s.pos, this._cam);
      const D = toC.length();
      if (!s.ground && D < outer * 1.05) {
        d.mesh.visible = false;
        continue;
      }
      d.mesh.visible = true;
      if (s.ground) {
        d.mesh.position.set(s.pos.x, s.pos.y + 0.03, s.pos.z);
        d.mesh.rotation.set(-Math.PI / 2, 0, 0);
        d.mesh.scale.set(outer, outer, 1);
      } else {
        const size = outer / Math.sqrt(1 - (outer / D) * (outer / D));
        d.mesh.position.copy(s.pos);
        d.mesh.lookAt(this._cam);
        d.mesh.scale.set(size, size, 1);
      }
      const e = now.emission;
      d.s0.value.set(s.pos.x, s.pos.y, s.pos.z, s.ground ? 1 : 0);
      d.s1.value.set(now.radius, now.thickness, now.x, 0);
      d.s2.value.set(s.color.r * e, s.color.g * e, s.color.b * e, now.distortion);
      worldToScreenUV(s.pos, camera, d.centre.value);
      d.p11.value = p11;
    }
  }
}

