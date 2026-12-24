// A spell's code (the reference's Ability.js). A spell is a class that extends Ability: it makes
// its shapes and particle systems once (`createShaders`, `createParticles`), and is then run
// through travel, impact and fade each time it's cast. Spells work with the floor at height 0;
// the runtime lifts everything they draw to the real floor under the cast.

import * as THREE from "three/webgpu";
import { getColor } from "./color";
import type { BurstSystem } from "./effects/bursts";
import type { DecalSystem } from "./effects/decals";
import type { FissureSystem } from "./effects/fissures";
import type { Environment } from "./environment";
import type { ScreenFlash, CameraShake } from "./feel";
import { fx } from "./frame";
import type { LightEntry, LightPool } from "./lights";
import { Easing, saturate } from "./math";
import type { ParticleEngine } from "./particles";
import { settings } from "./settings";
import { makeShape, type Shape, type ShapeOptions } from "./wesl";

export const AbilityPhase = Object.freeze({ IDLE: "idle", TRAVEL: "travel", IMPACT: "impact", FADE: "fade", DONE: "done" });
export type Phase = (typeof AbilityPhase)[keyof typeof AbilityPhase];

/** What every spell shares. */
export interface Context {
  scene: THREE.Object3D;
  camera: THREE.PerspectiveCamera;
  particles: ParticleEngine;
  lights: LightPool;
  shake: CameraShake;
  flash: ScreenFlash;
  bursts: BurstSystem;
  decals: DecalSystem;
  fissures: FissureSystem;
  /** What spells read of the scene around them (the reference's Environment). */
  environment: Environment;
}

const _up = new THREE.Vector3(0, 1, 0);

export class Ability {
  /** Shapes drawn where the spell's code puts them, in the spell's own space (floor at 0). */
  readonly group = new THREE.Group();
  /** For things three.js places by their own position (plain meshes, shapes whose shader has no
   * `@vertex`): lifted to the real floor. */
  readonly lifted = new THREE.Group();
  phase: Phase = AbilityPhase.IDLE;
  readonly origin = new THREE.Vector3();
  readonly direction = new THREE.Vector3(0, 0, 1);
  readonly side = new THREE.Vector3(1, 0, 0);
  length = 1;
  front = 0;
  u = 0;
  readonly position = new THREE.Vector3();
  age = 0;
  impactTime = 0;
  fadeTime = 0;
  light: LightEntry | null = null;
  readonly lightColor = new THREE.Color();
  lightBoost = 0;
  /** The real floor's height under this cast. */
  floor = 0;
  readonly shapes: Shape[] = [];
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  borrowed: any[] = [];
  /** The caster this cast was given (`cast({ ..., caster })`), for spells that echo it; else null. */
  caster: THREE.Object3D | null = null;

  constructor(readonly element: string, readonly ctx: Context) {
    this.group.name = `Ability:${element}`;
    this.group.matrixAutoUpdate = false;
    this.lifted.name = "Lifted";
    this.lifted.matrixAutoUpdate = false;
    this.group.add(this.lifted);
  }

  /** Makes the spell's shapes and particle systems (the spellbook calls it once, after `new`). */
  init(): this {
    this.createShaders();
    this.createParticles();
    return this;
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  get config(): any {
    return settings[this.element];
  }
  get isActive(): boolean {
    return this.phase !== AbilityPhase.IDLE && this.phase !== AbilityPhase.DONE;
  }
  get isFinished(): boolean {
    return this.phase === AbilityPhase.DONE;
  }
  get instanceCount(): number {
    return 0;
  }

  createShaders(): void {}
  createParticles(): void {}
  onSpawn(): void {}
  onTravel(_dt: number): void {}
  onImpact(): void {}
  /** `t` runs 0 to 1 over the impact, then 1 to 2 over the fade. */
  onFade(_dt: number, _t: number): void {}
  onDestroy(): void {}

  get impactDuration(): number {
    return 1.1;
  }
  get fadeDuration(): number {
    return 1.2;
  }
  lightShimmer(): number {
    return 0.9 + 0.1 * Math.sin(this.age * 9.3) * Math.sin(this.age * 3.7);
  }

  /** A mesh drawn with one of the spellbook's shaders, added to the spell's group. */
  shape(options: ShapeOptions): Shape {
    const shape = makeShape(fx, options);
    this.shapes.push(shape);
    (shape.ownVertex ? this.group : this.lifted).add(shape.mesh);
    return shape;
  }

  spawn(origin: THREE.Vector3, direction: THREE.Vector3, distance: number): void {
    this.floor = origin.y;
    this.origin.set(origin.x, 0, origin.z);
    this.direction.copy(direction).setY(0).normalize();
    this.side.crossVectors(this.direction, _up).normalize();
    this.length = Math.max(0.1, distance);
    this.front = 0;
    this.u = 0;
    this.age = 0;
    this.impactTime = 0;
    this.fadeTime = 0;
    this.lightBoost = 0;
    this.phase = AbilityPhase.TRAVEL;
    this.position.copy(this.origin);
    this.light = this.ctx.lights.acquire();
    this.group.visible = true;
    this.lifted.position.y = this.floor;
    this.lifted.updateMatrix();
    for (const shape of this.shapes) shape.floor.value = this.floor;
    this.onSpawn();
  }

  pointAt(s: number, out: THREE.Vector3): THREE.Vector3 {
    return out.copy(this.origin).addScaledVector(this.direction, s * this.length);
  }

  advance(dt: number): boolean {
    const speed = this.config.speed * settings.global.speed;
    const easeIn = Easing.outQuad(saturate(this.age / 0.08));
    this.front += speed * easeIn * dt;
    const previousU = this.u;
    this.u = saturate(this.front / this.length);
    this.pointAt(this.u, this.position);
    return this.u >= 1 && previousU < 1;
  }

  update(dt: number): void {
    if (!this.isActive) return;
    this.age += dt;
    switch (this.phase) {
      case AbilityPhase.TRAVEL: {
        const reachedEnd = this.advance(dt);
        this.onTravel(dt);
        this.updateLight(dt, 1);
        if (reachedEnd) {
          this.phase = AbilityPhase.IMPACT;
          this.impactTime = 0;
          this.onImpact();
        }
        break;
      }
      case AbilityPhase.IMPACT: {
        this.impactTime += dt;
        const t = saturate(this.impactTime / this.impactDuration);
        this.onFade(dt, t);
        this.updateLight(dt, 1 - Easing.inQuad(t) * 0.45);
        if (t >= 1) {
          this.phase = AbilityPhase.FADE;
          this.fadeTime = 0;
        }
        break;
      }
      case AbilityPhase.FADE: {
        this.fadeTime += dt;
        const t = saturate(this.fadeTime / this.fadeDuration);
        this.onFade(dt, 1 + t);
        this.updateLight(dt, (1 - t) * 0.35);
        if (t >= 1) this.phase = AbilityPhase.DONE;
        break;
      }
      default:
        break;
    }
  }

  private updateLight(dt: number, scale: number): void {
    if (!this.light) return;
    const cfg = this.config;
    this.lightColor.copy(getColor(cfg.lightColor));
    const shimmer = this.lightShimmer();
    this.ctx.lights.set(this.light, this.position, this.lightColor, cfg.lightIntensity * scale * shimmer + this.lightBoost, cfg.lightRadius * (1 + this.lightBoost * 0.02), dt);
    this.lightBoost = Math.max(0, this.lightBoost - this.lightBoost * 4.5 * dt - 0.5 * dt);
  }

  /** Keeps something borrowed from a shared system, given back when the cast ends. */
  borrow<T extends { release?: () => void } | null | undefined>(handle: T): T {
    if (handle) this.borrowed.push(handle);
    return handle;
  }

  destroy(): void {
    this.onDestroy();
    this.ctx.lights.release(this.light);
    this.light = null;
    for (let i = this.borrowed.length - 1; i >= 0; i--) this.borrowed[i]?.release?.();
    this.borrowed.length = 0;
    this.group.visible = false;
    this.phase = AbilityPhase.IDLE;
  }

  dispose(): void {
    this.group.parent?.remove(this.group);
    for (const shape of this.shapes) {
      shape.mesh.geometry.dispose();
      shape.material.dispose();
    }
  }
}
