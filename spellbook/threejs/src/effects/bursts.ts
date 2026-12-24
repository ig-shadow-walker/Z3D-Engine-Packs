// Bursts: expanding shells of light at impacts (the reference's BurstSphere.js). One unit
// sphere, one shader with six looks, and a pool of shapes (each with its own numbers).

import * as THREE from "three/webgpu";
import { frame, fx } from "../frame";
import { Easing } from "../math";
import { rand } from "../random";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import burstsWesl from "./bursts.wesl?raw";

export const BurstMode = Object.freeze({
  FIRE: 0, // billowing fireball
  WATER: 1, // splash dome, bright at its rim
  AIR: 2, // thin pressure shell
  EARTH: 3, // dense dust ball
  FROST: 4, // shell of freezing vapour tearing into plates
  STORM: 5, // ionised air, filaments racing over a near-invisible shell
});

export interface BurstOptions {
  radius?: number;
  endRadius?: number;
  life?: number;
  intensity?: number;
  opacity?: number;
  fresnel?: number;
  displace?: number;
  turbulence?: number;
  colorA?: THREE.Color | null;
  colorB?: THREE.Color | null;
  colorC?: THREE.Color | null;
  squash?: number;
}

interface Burst {
  shape: Shape;
  mesh: THREE.Mesh;
  mode: number;
  age: number;
  life: number;
  radius: number;
  endRadius: number;
  squash: number;
}

const DEFAULT_A = new THREE.Color(1, 0.9, 0.6);
const DEFAULT_B = new THREE.Color(1, 0.45, 0.1);
const DEFAULT_C = new THREE.Color(0.4, 0.08, 0.03);

export class BurstSystem {
  readonly group = new THREE.Group();
  readonly geometry = new THREE.IcosahedronGeometry(1, 4);
  readonly active: Burst[] = [];
  private readonly pool: Burst[] = [];

  constructor(readonly scene: THREE.Object3D) {
    this.group.name = "Bursts";
    scene.add(this.group);
  }

  private create(): Burst {
    const shape = makeShape(fx, {
      name: "Burst",
      source: burstsWesl,
      geometry: this.geometry,
      blend: "add",
      readsDepth: true,
      uniforms: {
        uMode: 0, uAge: 0, uSeed: 0, uDisplace: 0.45, uTurbulence: 1, uIntensity: 1, uFresnel: 1, uOpacity: 1,
        uColorA: DEFAULT_A.clone(), uColorB: DEFAULT_B.clone(), uColorC: DEFAULT_C.clone(),
        uCentre: new THREE.Vector3(), uScale: new THREE.Vector3(1, 1, 1), uGlobalGlow: 1, uShaderIntensity: 1,
      },
    });
    shape.mesh.renderOrder = 14;
    return { shape, mesh: shape.mesh, mode: 0, age: 0, life: 1, radius: 1, endRadius: 2, squash: 1 };
  }

  /**
   * @param mode     BurstMode.*
   * @param position in the cast's space (the floor at 0)
   */
  spawn(mode: number, position: THREE.Vector3, options: BurstOptions = {}): Burst {
    const { radius = 0.4, endRadius = 3, life = 0.9, intensity = 1, opacity = 1, fresnel = 1, displace = 0.45, turbulence = 1, colorA = null, colorB = null, colorC = null, squash = 1 } = options;

    const burst = this.pool.pop() ?? this.create();
    const u = burst.shape.u;

    burst.mode = mode;
    burst.age = 0;
    burst.life = Math.max(0.05, life);
    burst.radius = radius;
    burst.endRadius = endRadius;
    burst.squash = squash;

    u.uMode.value = mode;
    u.uAge.value = 0;
    u.uSeed.value = rand() * 10;
    u.uIntensity.value = intensity;
    u.uOpacity.value = opacity;
    u.uFresnel.value = fresnel;
    u.uDisplace.value = displace;
    u.uTurbulence.value = turbulence;
    u.uColorA.value.copy(colorA ?? DEFAULT_A);
    u.uColorB.value.copy(colorB ?? DEFAULT_B);
    u.uColorC.value.copy(colorC ?? DEFAULT_C);
    u.uCentre.value.copy(position);
    // The shader places the shell; the mesh's own place is where it sorts.
    burst.mesh.position.copy(position);
    burst.mesh.updateMatrix();
    u.uScale.value.set(radius, radius * squash, radius);
    u.uGlobalGlow.value = settings.global.glow;
    u.uShaderIntensity.value = settings.global.shaderIntensity;
    burst.shape.floor.value = frame.castFloor;

    burst.mesh.visible = true;
    this.group.add(burst.mesh);
    this.active.push(burst);
    return burst;
  }

  private release(burst: Burst): void {
    burst.mesh.visible = false;
    this.group.remove(burst.mesh);
    this.pool.push(burst);
  }

  update(dt: number): void {
    for (let i = this.active.length - 1; i >= 0; i--) {
      const burst = this.active[i];
      burst.age += dt;
      const t = Math.min(1, burst.age / burst.life);
      const u = burst.shape.u;
      u.uAge.value = t;
      u.uGlobalGlow.value = settings.global.glow;
      u.uShaderIntensity.value = settings.global.shaderIntensity;

      // Fast expansion that eases out.
      const scale = burst.radius + (burst.endRadius - burst.radius) * Easing.outQuint(t);
      u.uScale.value.set(scale, scale * burst.squash, scale);

      if (t >= 1) {
        this.active.splice(i, 1);
        this.release(burst);
      }
    }
  }

  clear(): void {
    for (const burst of this.active) this.release(burst);
    this.active.length = 0;
  }

  reset(): void {
    this.clear();
  }

  dispose(): void {
    this.clear();
    for (const burst of this.pool) burst.shape.material.dispose();
    this.pool.length = 0;
    this.geometry.dispose();
    this.group.parent?.remove(this.group);
  }
}
