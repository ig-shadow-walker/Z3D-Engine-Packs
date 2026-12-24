// Marks on the ground: scorches, frost, rings, foam (the reference's GroundDecals.js). Each is
// one quad lying on the floor with a fully procedural shader; shapes are pooled, those that
// cover the floor apart from those of added light.

import * as THREE from "three/webgpu";
import { frame, fx } from "../frame";
import { rand } from "../random";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import decalsWesl from "./decals.wesl?raw";

export const DecalType = Object.freeze({
  SCORCH: 0, // burnt ground with cooling embers
  RIPPLE: 1, // expanding water ring
  CRACK: 2, // radial fractures with a hot glow
  SHOCKWAVE: 3, // thin expanding ring
  DUSTRING: 4, // soft puff of dust hugging the ground
  FOAM: 5, // sea foam spreading over wet stone
  FROST: 6, // rime creeping outward in plates
  ARC: 7, // branching electric burn
});

export interface DecalOptions {
  radius?: number;
  life?: number;
  colorA?: THREE.Color | null;
  colorB?: THREE.Color | null;
  intensity?: number;
  width?: number;
  growth?: number;
  height?: number;
}

interface Decal {
  shape: Shape;
  mesh: THREE.Mesh;
  additive: boolean;
  type: number;
  age: number;
  life: number;
  radius: number;
  growth: number;
}

const DEFAULT_A = new THREE.Color(0.1, 0.06, 0.05);
const DEFAULT_B = new THREE.Color(1, 0.5, 0.15);

const isAdditive = (type: number): boolean => type === DecalType.RIPPLE || type === DecalType.SHOCKWAVE || type === DecalType.ARC;

export class DecalSystem {
  readonly group = new THREE.Group();
  readonly geometry = new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2);
  readonly active: Decal[] = [];
  // Covering marks, and marks of added light.
  private readonly pools: [Decal[], Decal[]] = [[], []];

  constructor(readonly scene: THREE.Object3D) {
    this.group.name = "GroundDecals";
    scene.add(this.group);
  }

  private create(additive: boolean): Decal {
    const shape = makeShape(fx, {
      name: additive ? "Decal (light)" : "Decal",
      source: decalsWesl,
      geometry: this.geometry,
      blend: additive ? "add" : "blend",
      uniforms: {
        uKind: 0, uAdditive: additive ? 1 : 0, uAge: 0, uSeed: 0, uIntensity: 1, uWidth: 0.12, uRadius: 1, uYaw: 0,
        uColorA: DEFAULT_A.clone(), uColorB: DEFAULT_B.clone(), uCentre: new THREE.Vector3(), uSize: 1, uGlobalGlow: 1,
      },
    });
    shape.mesh.renderOrder = additive ? 8 : 6;
    return { shape, mesh: shape.mesh, additive, type: 0, age: 0, life: 1, radius: 1, growth: 0 };
  }

  /**
   * @param type     DecalType.*
   * @param position in the cast's space (only x and z are used)
   */
  spawn(type: number, position: THREE.Vector3, options: DecalOptions = {}): Decal {
    const { radius = 2, life = 2, colorA = null, colorB = null, intensity = 1, width = 0.12, growth = 0, height = 0.02 } = options;

    const additive = isAdditive(type);
    const decal = this.pools[additive ? 1 : 0].pop() ?? this.create(additive);
    const u = decal.shape.u;

    decal.type = type;
    decal.age = 0;
    decal.life = Math.max(0.05, life);
    decal.radius = radius;
    decal.growth = growth;

    u.uKind.value = type;
    u.uAge.value = 0;
    u.uSeed.value = rand();
    u.uIntensity.value = intensity;
    u.uWidth.value = width;
    u.uRadius.value = radius;
    u.uColorA.value.copy(colorA ?? DEFAULT_A);
    u.uColorB.value.copy(colorB ?? DEFAULT_B);
    u.uCentre.value.set(position.x, height, position.z);
    u.uYaw.value = rand() * Math.PI * 2;
    u.uSize.value = radius * 2;
    u.uGlobalGlow.value = settings.global.glow;
    decal.shape.floor.value = frame.castFloor;

    decal.mesh.visible = true;
    this.group.add(decal.mesh);
    this.active.push(decal);
    return decal;
  }

  private release(decal: Decal): void {
    decal.mesh.visible = false;
    this.group.remove(decal.mesh);
    this.pools[decal.additive ? 1 : 0].push(decal);
  }

  update(dt: number): void {
    for (let i = this.active.length - 1; i >= 0; i--) {
      const decal = this.active[i];
      decal.age += dt;
      const t = decal.age / decal.life;
      const u = decal.shape.u;
      u.uAge.value = t;
      u.uGlobalGlow.value = settings.global.glow;

      if (decal.growth !== 0) u.uSize.value = decal.radius * 2 * (1 + decal.growth * t);

      if (t >= 1) {
        this.active.splice(i, 1);
        this.release(decal);
      }
    }
  }

  clear(): void {
    for (const decal of this.active) this.release(decal);
    this.active.length = 0;
  }

  reset(): void {
    this.clear();
  }

  dispose(): void {
    this.clear();
    for (const pool of this.pools) {
      for (const decal of pool) decal.shape.material.dispose();
      pool.length = 0;
    }
    this.geometry.dispose();
    this.group.parent?.remove(this.group);
  }
}
