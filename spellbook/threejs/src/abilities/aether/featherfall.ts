// Featherfall: feathers shed over an area, fluttering and tumbling down to rest, with drifting down.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { createFeatherGeometry, featherShape, syncFeathers } from "../../materials/feather";
import { Easing, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import type { Shape } from "../../wesl";

const MAX_FEATHERS = 256;
const TAU = Math.PI * 2;

const _centre = new THREE.Vector3();
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _emit = {} as Emit;

export default class Featherfall extends Ability {
  private geometry!: THREE.InstancedBufferGeometry;
  private feathers!: Shape;
  private seeds!: THREE.InstancedBufferAttribute;
  private live = 0;
  private down!: ParticleSystem;
  private downEmitter!: RateEmitter;

  createShaders(): void {
    this.geometry = createFeatherGeometry(MAX_FEATHERS);
    this.feathers = this.shape(featherShape(this.geometry));
    this.feathers.mesh.renderOrder = 4;
    this.feathers.mesh.receiveShadow = true;
    this.seeds = this.geometry.getAttribute("fx0") as THREE.InstancedBufferAttribute;
  }

  createParticles(): void {
    this.down = this.ctx.particles.get("featherfall.down", { capacity: 900, shape: ParticleShape.SOFT, additive: false, curl: true, softFade: 0.5 });
    this.down.uniforms.uDrag.value = 2.6;
    this.down.uniforms.uEndSize.value = 1.1;
    this.down.uniforms.uSizeIn.value = 0.12;
    this.down.uniforms.uFadeIn.value = 0.2;
    this.down.uniforms.uFadeOut.value = 0.55;
    this.downEmitter = new RateEmitter();
  }

  get impactDuration(): number {
    return Math.max(0.1, settings.featherfall.lifetime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.1, settings.featherfall.fadeTime);
  }
  get instanceCount(): number {
    return this.live;
  }
  lightShimmer(): number {
    return 0.92 + 0.08 * Math.sin(this.age * 1.7);
  }

  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  onSpawn(): void {
    this.downEmitter.reset();
    const count = Math.max(1, Math.min(MAX_FEATHERS, Math.round(settings.featherfall.count)));
    this.live = count;
    const seeds = this.seeds.array;
    for (let i = 0; i < count * 4; i++) seeds[i] = rand();
    this.seeds.needsUpdate = true;
    this.geometry.instanceCount = count;
    this.sync(1);
  }

  private sync(fade: number): void {
    const c = settings.featherfall;
    const g = settings.global;
    this.centrePoint(_centre);
    syncFeathers(this.feathers, _centre, this.age, fade);
    this.geometry.instanceCount = Math.max(1, Math.min(this.live, Math.round(c.count)));

    this.down.setGradient(getColor(c.colorDownA), getColor(c.colorDownB), getColor(c.colorDownC), getColor(c.colorDownD));
    this.down.uniforms.uGravity.value.set(0, c.downRise, 0);
    this.down.uniforms.uSizeScale.value = c.downSize * g.particleSize * 7;
    this.down.uniforms.uLifeScale.value = c.downLifetime * 0.5 * g.particleLifetime;
    this.down.uniforms.uSpeedScale.value = g.particleSpeed;
    this.down.uniforms.uOpacity.value = c.opacity * g.opacity;
    this.down.uniforms.uTurbulence.value = c.downTurbulence * g.turbulence;
  }

  private downFx(dt: number, scale: number): void {
    const c = settings.featherfall;
    const g = settings.global;
    const count = Math.round(this.downEmitter.tick(dt, c.downRate * scale) * g.particleCount);
    if (count <= 0) return;
    this.centrePoint(_centre);
    const bearing = rand() * TAU;
    const radius = c.zoneRadius * Math.sqrt(rand());
    _pos.set(_centre.x + Math.cos(bearing) * radius, c.floorHeight + rand() * c.ceiling, _centre.z + Math.sin(bearing) * radius);
    _emit.position = _pos;
    _emit.radius = c.featherSize;
    _emit.direction = _dir.set(0, -1, 0);
    _emit.speed = c.downSpeed;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.06;
    _emit.sizeVariance = 0.7;
    _emit.life = c.downLifetime;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.down.emit(count, _emit);
  }

  onTravel(dt: number): void {
    this.sync(1);
    this.lightPoint();
    this.downFx(dt, 1);
  }

  onFade(dt: number, t: number): void {
    const fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));
    this.sync(fade);
    this.lightPoint();
    this.downFx(dt, fade * (t <= 1 ? 0.8 : 0.2));
  }

  private lightPoint(): void {
    this.centrePoint(this.position);
    this.position.y = settings.featherfall.ceiling * 0.45;
  }

  onDestroy(): void {
    this.live = 0;
    this.geometry.instanceCount = 0;
    this.feathers.u.uFade.value = 0;
  }
}
