// The casts' lights (the reference's LightPool.js): a few point lights, eased in and out.

import * as THREE from "three/webgpu";
import { frame } from "./frame";
import { damp } from "./math";
import { settings } from "./settings";

const POOL_SIZE = 6;

export interface LightEntry {
  light: THREE.PointLight;
  inUse: boolean;
  target: number;
}

export class LightPool {
  readonly lights: LightEntry[] = [];
  /** A point light's brightness for a unit of a spell's `lightIntensity`. */
  gain = 1;

  constructor(scene: THREE.Object3D) {
    for (let i = 0; i < POOL_SIZE; i++) {
      const light = new THREE.PointLight(0xffffff, 0, 10, 2);
      light.name = `Spell light ${i}`;
      light.castShadow = false;
      scene.add(light);
      this.lights.push({ light, inUse: false, target: 0 });
    }
  }

  acquire(): LightEntry | null {
    for (const entry of this.lights) {
      if (!entry.inUse) {
        entry.inUse = true;
        entry.target = 0;
        entry.light.intensity = 0;
        return entry;
      }
    }
    return null;
  }

  set(entry: LightEntry | null, position: THREE.Vector3, color: THREE.Color, intensity: number, distance: number, dt: number): void {
    if (!entry) return;
    entry.light.position.set(position.x, position.y + frame.castFloor, position.z);
    entry.light.color.copy(color);
    entry.target = intensity * settings.global.lightIntensity * this.gain;
    entry.light.intensity = damp(entry.light.intensity, entry.target, 0.0005, dt);
    entry.light.distance = distance * settings.global.lightRadius;
  }

  release(entry: LightEntry | null): void {
    if (!entry) return;
    entry.inUse = false;
    entry.target = 0;
  }

  update(dt: number): void {
    for (const entry of this.lights) {
      if (!entry.inUse && entry.light.intensity > 0.001) entry.light.intensity = damp(entry.light.intensity, 0, 0.0001, dt);
      else if (!entry.inUse) entry.light.intensity = 0;
    }
  }

  dispose(): void {
    for (const entry of this.lights) entry.light.parent?.remove(entry.light);
    this.lights.length = 0;
  }
}
