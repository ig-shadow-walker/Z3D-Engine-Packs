// The spellbook's particles (the reference's ParticleSystem.js and ParticleEngine.js): named
// systems of camera-facing quads. A particle is written once when it's born; the shader works
// out its whole path from its age.

import * as THREE from "three/webgpu";
import { fx, frame, MAX_TIME_REGIONS } from "./frame";
import { rand } from "./random";
import { settings } from "./settings";
import particlesWesl from "./particles.wesl?raw";
import { makeShape, type Shape } from "./wesl";
import { gradeUniforms, hookFieldsWesl } from "./vfx/hook_fields";

export const ParticleShape = Object.freeze({ SOFT: 0, SMOKE: 1, STREAK: 2, LEAF: 3, CHIP: 4, RING: 5 });

export interface ParticleOptions {
  name: string;
  capacity?: number;
  shape?: number;
  additive?: boolean;
  curl?: boolean;
  stretch?: boolean;
  swirl?: boolean;
  lit?: boolean;
  softFade?: number;
}

export interface Emit {
  position: THREE.Vector3;
  radius?: number;
  direction?: THREE.Vector3 | null;
  speed?: number;
  speedVariance?: number;
  spread?: number;
  inherit?: THREE.Vector3 | null;
  anchor?: THREE.Vector3 | null;
  size?: number;
  sizeVariance?: number;
  life?: number;
  lifeVariance?: number;
  spin?: number;
  tint?: THREE.Color | null;
  /** When (default: now). */
  time?: number;
}

const _v = new THREE.Vector3();

export class ParticleSystem {
  readonly name: string;
  readonly capacity: number;
  cursor = 0;
  // Per particle: a = start, born; b = anchor, life; c = velocity, size; d = tint, seed; e = spin.
  private readonly data: Float32Array[];
  private readonly attributes: THREE.InstancedBufferAttribute[];
  private readonly geometry: THREE.InstancedBufferGeometry;
  private readonly shape: Shape;
  private ranges: [number, number][] = [];
  private dirty = false;
  private liveUntil = -1;

  constructor({ name, capacity = 2000, shape = ParticleShape.SOFT, additive = true, curl = false, stretch = false, swirl = false, lit = false, softFade = 0.6 }: ParticleOptions) {
    this.name = name;
    this.capacity = capacity;
    const geometry = new THREE.InstancedBufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array([-0.5, -0.5, 0, 0.5, -0.5, 0, 0.5, 0.5, 0, -0.5, 0.5, 0]), 3));
    geometry.setIndex(new THREE.BufferAttribute(new Uint16Array([0, 1, 2, 0, 2, 3]), 1));
    this.data = [];
    this.attributes = [];
    for (let i = 0; i < 5; i++) {
      const array = new Float32Array(capacity * 4);
      const attribute = new THREE.InstancedBufferAttribute(array, 4).setUsage(THREE.DynamicDrawUsage);
      this.data.push(array);
      this.attributes.push(attribute);
      geometry.setAttribute(`fx${i}`, attribute);
    }
    for (let i = 0; i < capacity; i++) this.data[0][i * 4 + 3] = -1e4;
    geometry.instanceCount = capacity;
    geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    this.geometry = geometry;
    this.shape = makeShape(fx, {
      name: `Particles:${name}`,
      source: particlesWesl,
      includes: [hookFieldsWesl],
      geometry,
      blend: additive ? "add" : "blend",
      readsDepth: true,
      replace: [
        ["const SHAPE: i32 = 0;", `const SHAPE: i32 = ${shape};`],
        ["const USE_CURL: bool = false;", `const USE_CURL: bool = ${curl};`],
        ["const USE_STRETCH: bool = false;", `const USE_STRETCH: bool = ${stretch};`],
        ["const USE_SWIRL: bool = false;", `const USE_SWIRL: bool = ${swirl};`],
        ["const USE_LIT: bool = false;", `const USE_LIT: bool = ${lit};`],
        ["const ADDITIVE: bool = true;", `const ADDITIVE: bool = ${additive};`],
      ],
      uniforms: {
        uGravity: new THREE.Vector3(0, -4.5, 0), uDrag: 0.9, uTurbulence: 0.6, uTurbFrequency: 0.45, uTurbSpeed: 0.35, uSwirl: 0, uSwirlExpand: 0.4,
        uSpeedScale: 1, uSizeScale: 1, uLifeScale: 1, uEndSize: 0.4, uSizeIn: 0.08, uFadeIn: 0.08, uFadeOut: 0.55, uOpacity: 1, uGlow: 1, uStretch: 0.15, uSoftFade: softFade,
        uColor0: new THREE.Color(1, 1, 1), uColor1: new THREE.Color(1, 0.7, 0.3), uColor2: new THREE.Color(0.6, 0.15, 0.05), uColor3: new THREE.Color(0.08, 0.06, 0.06),
        uLightDir: new THREE.Vector3(0.4, 0.8, 0.35).normalize(), uSoftness: 1,
        uTimeRegionCount: 0, uTimeRegion: frame.uTimeRegion, uTimeRegionWarp: frame.uTimeRegionWarp,
        // Graded with the picture while a spell holds the grade hook.
        ...gradeUniforms(),
      },
    });
    this.shape.mesh.renderOrder = additive ? 12 : 10;
    this.shape.mesh.visible = false;
  }

  get object3D(): THREE.Mesh {
    return this.shape.mesh;
  }

  /** Its settings: `system.uniforms.uDrag.value = 2`. */
  get uniforms(): Shape["u"] {
    return this.shape.u;
  }

  emit(count: number, p: Emit): void {
    if (count <= 0) return;
    count = Math.min(count, this.capacity);
    const { position, radius = 0, direction = null, speed = 1, speedVariance = 0.35, spread = 0.5, inherit = null, anchor = null, size = 0.2, sizeVariance = 0.4, life = 1, lifeVariance = 0.3, spin = 0, tint = null, time = frame.uTime.value } = p;
    const [a, b, c, d, e] = this.data;
    const floor = frame.castFloor;
    for (let n = 0; n < count; n++) {
      const i = this.cursor;
      this.cursor = (this.cursor + 1) % this.capacity;
      this.markDirty(i);
      const i4 = i * 4;
      let ox = 0;
      let oy = 0;
      let oz = 0;
      if (radius > 0) {
        const r = radius * Math.cbrt(rand());
        const theta = rand() * Math.PI * 2;
        const phi = Math.acos(2 * rand() - 1);
        const s = Math.sin(phi);
        ox = r * s * Math.cos(theta);
        oy = r * Math.cos(phi);
        oz = r * s * Math.sin(theta);
      }
      a[i4] = position.x + ox;
      a[i4 + 1] = position.y + oy + floor;
      a[i4 + 2] = position.z + oz;
      const an = anchor ?? position;
      b[i4] = an.x;
      b[i4 + 1] = an.y + floor;
      b[i4 + 2] = an.z;
      if (direction) _v.copy(direction);
      else _v.set(0, 1, 0);
      if (spread > 0) {
        _v.x += (rand() - 0.5) * 2 * spread;
        _v.y += (rand() - 0.5) * 2 * spread;
        _v.z += (rand() - 0.5) * 2 * spread;
      }
      _v.normalize().multiplyScalar(speed * (1 + (rand() - 0.5) * 2 * speedVariance));
      if (inherit) _v.add(inherit);
      c[i4] = _v.x;
      c[i4 + 1] = _v.y;
      c[i4 + 2] = _v.z;
      a[i4 + 3] = time;
      const lived = Math.max(0.05, life * (1 + (rand() - 0.5) * 2 * lifeVariance));
      b[i4 + 3] = lived;
      c[i4 + 3] = Math.max(0.001, size * (1 + (rand() - 0.5) * 2 * sizeVariance));
      d[i4 + 3] = rand();
      e[i4] = (rand() - 0.5) * 2 * spin;
      d[i4] = tint ? tint.r : 1;
      d[i4 + 1] = tint ? tint.g : 1;
      d[i4 + 2] = tint ? tint.b : 1;
      this.liveUntil = Math.max(this.liveUntil, time + lived * Math.max(1, this.uniforms.uLifeScale.value));
    }
  }

  countLive(time: number): number {
    const lifeScale = this.uniforms.uLifeScale.value;
    let live = 0;
    for (let i = 0; i < this.capacity; i++) {
      const age = time - this.data[0][i * 4 + 3];
      if (age >= 0 && age <= this.data[1][i * 4 + 3] * lifeScale) live++;
    }
    return live;
  }

  private markDirty(index: number): void {
    this.dirty = true;
    const last = this.ranges[this.ranges.length - 1];
    if (last && index === last[0] + last[1]) last[1]++;
    else this.ranges.push([index, 1]);
  }

  /** Before a frame is drawn: sends what was born since the last one to the GPU, and hides the
   * system once nothing's alive. */
  flush(time: number): void {
    // In a region of bent time particles outlive their lives: nothing's hidden while one stands.
    this.shape.mesh.visible = time <= this.liveUntil || (frame.uTimeRegionCount.value > 0.5 && this.liveUntil >= 0);
    this.uniforms.uTimeRegionCount.value = frame.uTimeRegionCount.value;
    if (!this.dirty) return;
    for (const attribute of this.attributes) {
      attribute.needsUpdate = true;
      // (The renderer clears the ranges once it has sent them.) Many pending ranges: send it all.
      if (attribute.updateRanges.length > 24) attribute.clearUpdateRanges();
      else for (const [start, count] of this.ranges) attribute.addUpdateRange(start * 4, count * 4);
    }
    this.ranges.length = 0;
    this.dirty = false;
  }

  setGradient(c0: THREE.Color, c1: THREE.Color, c2: THREE.Color, c3?: THREE.Color): void {
    const u = this.uniforms;
    u.uColor0.value.copy(c0);
    u.uColor1.value.copy(c1);
    u.uColor2.value.copy(c2);
    u.uColor3.value.copy(c3 ?? c2);
  }

  reset(): void {
    for (let i = 0; i < this.capacity; i++) {
      this.data[0][i * 4 + 3] = -1e4;
      this.data[1][i * 4 + 3] = 0;
    }
    for (const attribute of this.attributes) {
      attribute.clearUpdateRanges();
      attribute.needsUpdate = true;
    }
    this.ranges.length = 0;
    this.dirty = false;
    this.cursor = 0;
    this.liveUntil = -1;
  }

  dispose(): void {
    this.geometry.dispose();
    this.shape.material.dispose();
  }
}

export class ParticleEngine {
  readonly systems = new Map<string, ParticleSystem>();

  constructor(private readonly scene: THREE.Object3D) {}

  /** The system with this name, made with `options` if it isn't there yet. */
  get(name: string, options: Omit<ParticleOptions, "name"> = {}): ParticleSystem {
    let system = this.systems.get(name);
    if (!system) {
      system = new ParticleSystem({ name, ...options });
      this.systems.set(name, system);
      this.scene.add(system.object3D);
    }
    return system;
  }

  flush(time: number): void {
    for (const system of this.systems.values()) system.flush(time);
  }

  countLive(time: number): number {
    let total = 0;
    for (const system of this.systems.values()) total += system.countLive(time);
    return total;
  }

  reset(): void {
    for (const system of this.systems.values()) system.reset();
  }

  dispose(): void {
    for (const system of this.systems.values()) {
      this.scene.remove(system.object3D);
      system.dispose();
    }
    this.systems.clear();
  }
}

/** Spreads `rate` particles a second over frames. */
export class RateEmitter {
  private accumulator = 0;

  constructor(public rate = 30) {}

  tick(dt: number, rate = this.rate): number {
    this.accumulator += rate * settings.global.emissionRate * dt;
    const count = Math.floor(this.accumulator);
    this.accumulator -= count;
    return Math.min(count, 240);
  }

  reset(): void {
    this.accumulator = 0;
  }
}

export { MAX_TIME_REGIONS };
