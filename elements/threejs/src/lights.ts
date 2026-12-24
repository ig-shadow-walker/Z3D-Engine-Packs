// Effect lights and the camera's flash, for three.js games. Lights are borrowed for a moment from
// a small pool (a bolt's channel lighting the floor); a line light is three point lights along it.
// The flash brightens the exposure for a moment (negative amounts only cancel flashes, as in the
// original); the field-of-view punch settles by itself.

import * as THREE from "three/webgpu";

export const MAX_LIGHTS = 12;
const PER_LIGHT = 3;

export interface EffectLight {
  pos: THREE.Vector3;
  /** A line light's other end (null: a point light). */
  end: THREE.Vector3 | null;
  color: THREE.Color;
  /** Candela, in the original's units. */
  intensity: number;
  range: number;
  shadows: boolean;
}

export class EffectLights {
  private lights: (EffectLight | null)[] = new Array(MAX_LIGHTS).fill(null);
  private parts: THREE.PointLight[] = [];
  /** How bright effect lights are on the scene: 1 is as authored. */
  gain = 1;

  constructor(scene: THREE.Scene) {
    for (let i = 0; i < MAX_LIGHTS * PER_LIGHT; i++) {
      const light = new THREE.PointLight(0xffffff, 0, 1, 2);
      light.name = `Effect light ${Math.floor(i / PER_LIGHT)}.${i % PER_LIGHT}`;
      light.visible = false;
      light.castShadow = false;
      scene.add(light);
      this.parts.push(light);
    }
  }

  acquire(): number | null {
    const i = this.lights.indexOf(null);
    if (i < 0) return null;
    this.lights[i] = { pos: new THREE.Vector3(), end: null, color: new THREE.Color(1, 1, 1), intensity: 0, range: 10, shadows: false };
    return i;
  }

  get(i: number | null): EffectLight | null {
    return i === null ? null : (this.lights[i] ?? null);
  }

  /** The lights in use. */
  active(): EffectLight[] {
    return this.lights.filter((l): l is EffectLight => l !== null && l.intensity > 0);
  }

  release(i: number | null): void {
    if (i !== null && i >= 0 && i < MAX_LIGHTS) this.lights[i] = null;
  }

  update(): void {
    this.parts.forEach((point, n) => {
      const light = this.lights[Math.floor(n / PER_LIGHT)];
      const part = n % PER_LIGHT;
      if (!light || light.intensity <= 0 || (!light.end && part > 0)) {
        point.visible = false;
        point.intensity = 0;
        return;
      }
      const share = light.end ? 1 / PER_LIGHT : 1;
      point.visible = true;
      if (light.end) point.position.lerpVectors(light.pos, light.end, (part + 0.5) / PER_LIGHT);
      else point.position.copy(light.pos);
      point.color.copy(light.color);
      point.intensity = light.intensity * share * this.gain;
      point.distance = light.range;
      point.castShadow = light.shadows && part === Math.floor(PER_LIGHT / 2);
    });
  }
}

/** The exposure's flash and gloom, and the field-of-view punch. */
export class CameraKick {
  /** Set each frame by whatever holds it; back to 0 after the frame. */
  level = 0;
  /** Players' less-motion setting, 0 to 1. */
  strength = 1;
  private punch = 0;
  private settle = 0.1;
  private baseExposure: number | null = null;
  private baseFov: number | null = null;

  addPunch(degrees: number, settle: number): void {
    this.punch += degrees;
    this.settle = Math.max(settle, 0.01);
  }

  apply(renderer: THREE.WebGPURenderer, camera: THREE.PerspectiveCamera, dt: number): void {
    this.baseExposure ??= renderer.toneMappingExposure;
    this.baseFov ??= camera.fov;
    renderer.toneMappingExposure = this.baseExposure * (1 + Math.min(Math.max(this.level * this.strength, 0), 2));
    if (this.punch !== 0 || camera.fov !== this.baseFov) {
      camera.fov = this.baseFov + this.punch * this.strength;
      camera.updateProjectionMatrix();
      this.punch *= Math.exp((-dt / this.settle) * 3);
      if (Math.abs(this.punch) < 0.01) this.punch = 0;
    }
    this.level = 0;
  }
}
