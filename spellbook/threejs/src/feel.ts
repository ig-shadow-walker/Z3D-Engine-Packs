// Camera shake and the screen flash (the reference's CameraShake.js and ScreenFlash.js).

import * as THREE from "three/webgpu";
import { fx } from "./frame";
import { damp } from "./math";
import { settings } from "./settings";
import flashWesl from "./shaders/flash.wesl?raw";
import { makeShape, type Shape } from "./wesl";

/** Shakes the game's camera (its `Shake`). */
export class CameraShake {
  constructor(private readonly shake: { add(trauma: number): void }) {}

  add(amount: number): void {
    this.shake.add(amount * settings.global.cameraShake);
  }

  /** A steady shake while something goes on: call it every frame. */
  rumble(amount: number, dt: number): void {
    this.shake.add(amount * settings.global.cameraShake * dt * 3);
  }
}

/** The frame mixed towards a colour for a moment. */
export class ScreenFlash {
  readonly color = new THREE.Color(1, 1, 1);
  strength = 0;
  private decay = 0.0004;
  private readonly shape: Shape;

  constructor(scene: THREE.Object3D) {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3));
    geometry.setAttribute("fx0", new THREE.BufferAttribute(new Float32Array(12), 4));
    this.shape = makeShape(fx, { name: "Spell flash", source: flashWesl, geometry, blend: "blend", depthTest: false, uniforms: { uColor: new THREE.Color(1, 1, 1), uStrength: 0 } });
    this.shape.mesh.renderOrder = 1000;
    this.shape.mesh.visible = false;
    scene.add(this.shape.mesh);
  }

  trigger(color: THREE.Color, strength: number, decay = 0.0004): void {
    const scaled = strength * settings.global.flash;
    if (scaled <= this.strength) return;
    this.color.copy(color);
    this.strength = Math.min(1, scaled);
    this.decay = decay;
  }

  update(dt: number): void {
    if (this.strength <= 0.0005) this.strength = 0;
    this.shape.mesh.visible = this.strength > 0;
    this.shape.u.uColor.value.copy(this.color);
    this.shape.u.uStrength.value = this.strength;
    if (this.strength > 0) this.strength = damp(this.strength, 0, this.decay, dt);
  }
}
