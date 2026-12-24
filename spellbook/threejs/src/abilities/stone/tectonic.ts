// Tectonic Slam: the ground is hit once, and then it tears.
//
// A shock front runs out along the floor to the aimed circle; at the slam five fissures whip out
// from that point to the boundary at different speeds, each with a wave of dust riding just
// behind its own tip. The floor of every crack opens white and cools to basalt on its own clock,
// blocks of crust are shouldered up along the lips as each tip passes, and a pressure ring goes
// out with the fastest crack and reaches the boundary on the same frame it does.
//
// A cast keeps only dice and a timestamp: a seed, a spin, each arm's unitless walk and the moment
// of the slam. Every metre, radian and second is read from the settings each frame.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createAsteroidGeometry } from "../../geometry";
import { FissurePass, MAX_FISSURE_ARMS, fissureShape, syncFissure, type FissureState } from "../../materials/tectonic";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { Shell, ShellMode, shellDefaults, type ShellState } from "../../vfx/shell";
import type { Shape } from "../../wesl";

/** Samples along one main arm, centre to boundary. */
const ARM_NODES = 64;
/** Samples along one fork. */
const FORK_NODES = 18;
/** Forks hung off each arm (the `forks` setting culls them). */
const FORKS_PER_ARM = 2;
const NODES_PER_ARM = ARM_NODES + FORKS_PER_ARM * FORK_NODES;
const MAX_NODES = MAX_FISSURE_ARMS * NODES_PER_ARM;
/** Blocks of crust shouldered up along the lips. */
const MAX_LIPS = 40;
/** Where an arm leaves the middle, as a share of the footprint. */
const START_REACH = 0.05;
const TAU = Math.PI * 2;

/** Which arm gets which speed, as a 0..1 dice: index 0 is always the fastest and index 1 the
 * slowest, so the network always has an arm at each end of the spread (the ring is timed against
 * the fastest). The rest are a low-discrepancy spread, not an even ramp. */
const SPEED_ORDER = [1, 0, 0.62, 0.28, 0.85, 0.14, 0.46, 0.74];

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _tip = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _tangent = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _dummy = new THREE.Object3D();

interface LipRecord {
  arm: number;
  /** 0..1 out along its arm. */
  reach: number;
  /** Which lip it was levered onto. */
  side: number;
  /** 0..1 of a turn. */
  yaw: number;
  size: number;
  flat: number;
  /** 0..1 how far outside the crack's edge. */
  offset: number;
}

export default class Tectonic extends Ability {
  private geometry!: THREE.BufferGeometry;
  private positions!: Float32Array;
  private shapeAttr!: Float32Array;
  private roles!: Float32Array;
  private edges!: Float32Array;
  private indices!: Uint16Array;
  /** The underglow first, then the gash. */
  private fissures: { shape: Shape; pass: number }[] = [];

  private lipGeometry!: THREE.BufferGeometry;
  private lipMaterial!: THREE.MeshStandardMaterial;
  private lips!: THREE.InstancedMesh;
  private lipRecords: LipRecord[] = [];

  private ring!: Shell;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private ringConfig: any;

  private spin = 0;
  private seed = 0;
  /** When the slam landed (the cast's age), or -1 while the front is on its way. */
  private slamTime = -1;
  private lipsDrawn = 0;
  private lipCount = 0;
  private markArm = 0;
  private bearJitter = new Float32Array(MAX_FISSURE_ARMS);
  private wander = new Float32Array(MAX_FISSURE_ARMS * ARM_NODES);
  private wanderRate = new Float32Array(MAX_FISSURE_ARMS * ARM_NODES);

  private state: FissureState = { centre: new THREE.Vector3(), age: 0, fade: 1, seed: 0, spin: 0 };
  private ringState!: ShellState & { origin: THREE.Vector3; axis: THREE.Vector3; side: THREE.Vector3 };

  private dust!: ParticleSystem;
  private grit!: ParticleSystem;
  private embers!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;
  private emberEmitter!: RateEmitter;
  private markEmitter!: RateEmitter;

  createShaders(): void {
    this.buildFissureGeometry();
    // The underglow is drawn under the gash.
    for (const pass of [FissurePass.UNDERGLOW, FissurePass.GASH]) {
      const shape = this.shape(fissureShape(pass, this.geometry));
      shape.mesh.frustumCulled = false;
      shape.mesh.renderOrder = pass === FissurePass.UNDERGLOW ? 7 : 9;
      shape.mesh.visible = false;
      this.fissures.push({ shape, pass });
    }

    // Few cuts: heavily sliced rock rounds off into pebbles, and these are blocks of crust.
    this.lipGeometry = createAsteroidGeometry({ seed: 8.3, detail: 1, lumpiness: 0.3, noiseScale: 1.7, roughness: 0.2, cuts: 4, cutDepth: 0.22, craters: 2 });
    this.lipMaterial = new THREE.MeshStandardMaterial({ color: 0x8a7f6b, roughness: 0.96, metalness: 0.02, flatShading: true });
    this.lips = new THREE.InstancedMesh(this.lipGeometry, this.lipMaterial, MAX_LIPS);
    this.lips.castShadow = true;
    this.lips.receiveShadow = true;
    this.lips.frustumCulled = false;
    this.lips.count = 0;
    this.lifted.add(this.lips);

    // A dome squashed almost flat: a ring standing on the floor with a bright seal.
    this.ring = new Shell({ mode: ShellMode.DOME, prefix: "ring", nodes: 36, sides: 72, renderOrder: 13 });
    this.ring.visible = false;
    this.group.add(this.ring.group);
    this.shapes.push(...this.ring.shapes);

    // What the ring reads: the live block, with the end radius worked out each frame and the
    // shell's fields the block doesn't have filled in.
    this.ringConfig = Object.create(settings.tectonic);
    const fallback = shellDefaults("ring", ShellMode.DOME);
    for (const key of Object.keys(fallback)) {
      if (!(key in settings.tectonic)) this.ringConfig[key] = fallback[key];
    }

    for (let i = 0; i < MAX_LIPS; i++) this.lipRecords.push({ arm: 0, reach: 0, side: 1, yaw: 0, size: 0, flat: 0, offset: 0 });
    this.ringState = { origin: new THREE.Vector3(), axis: new THREE.Vector3(0, 1, 0), side: new THREE.Vector3(1, 0, 0), span: 0, t: 0, fade: 1, seed: 0 };
  }

  /** The ribbon's buffers, filled each cast, never grown. */
  private buildFissureGeometry(): void {
    const vertices = MAX_NODES * 2;
    this.positions = new Float32Array(vertices * 3);
    this.shapeAttr = new Float32Array(vertices * 4);
    this.roles = new Float32Array(vertices * 4);
    this.edges = new Float32Array(vertices * 4);
    this.indices = new Uint16Array(MAX_NODES * 6);
    // The two edges of the ribbon never change.
    for (let i = 0; i < vertices; i++) this.edges[i * 4] = i % 2 === 0 ? -1 : 1;

    this.geometry = new THREE.BufferGeometry();
    const attribute = (array: Float32Array, size: number) => new THREE.BufferAttribute(array, size).setUsage(THREE.DynamicDrawUsage);
    this.geometry.setAttribute("position", attribute(this.positions, 3));
    this.geometry.setAttribute("fx0", attribute(this.shapeAttr, 4));
    this.geometry.setAttribute("fx1", attribute(this.roles, 4));
    this.geometry.setAttribute("fx2", attribute(this.edges, 4));
    this.geometry.setIndex(new THREE.BufferAttribute(this.indices, 1));
    this.geometry.setDrawRange(0, 0);
    this.geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // The wave behind each tip: not additive, it has to hide the floor.
    this.dust = particles.get("tectonic.dust", { capacity: 3000, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.dust.uniforms.uDrag.value = 2.2;
    this.dust.uniforms.uEndSize.value = 3.4;
    this.dust.uniforms.uSizeIn.value = 0.1;
    this.dust.uniforms.uFadeIn.value = 0.12;
    this.dust.uniforms.uFadeOut.value = 0.34;

    // Chips of floor thrown up by the tearing tip.
    this.grit = particles.get("tectonic.grit", { capacity: 2000, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.2;
    this.grit.uniforms.uEndSize.value = 0.8;
    this.grit.uniforms.uFadeOut.value = 0.72;

    // Embers lifting out of the open crack.
    this.embers = particles.get("tectonic.embers", { capacity: 2200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.embers.uniforms.uDrag.value = 1.5;
    this.embers.uniforms.uEndSize.value = 0.16;
    this.embers.uniforms.uSizeIn.value = 0.05;
    this.embers.uniforms.uFadeIn.value = 0.07;
    this.embers.uniforms.uFadeOut.value = 0.42;

    this.dustEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
    this.emberEmitter = new RateEmitter();
    this.markEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.lipsDrawn + this.ring.instanceCount;
  }

  /** The live footprint, metres. */
  private get radius(): number {
    return Math.max(0.2, settings.tectonic.zoneRadius);
  }

  /** Metres a second of reach for one arm, given its speed dice. */
  private speedOf(dice: number): number {
    const c = settings.tectonic;
    const base = Math.max(0.2, c.fissureSpeed) * Math.max(0.05, settings.global.speed);
    return base * (1 + Math.max(0, c.speedSpread) * dice);
  }

  /** Seconds the fastest arm, and so the ring, takes to reach the rim. */
  private fastArrival(): number {
    return this.radius / this.speedOf(1);
  }

  /** Seconds the slowest arm takes. */
  private slowArrival(): number {
    return this.radius / this.speedOf(0);
  }

  /** Seconds since the slam. */
  private get slamAge(): number {
    return this.slamTime < 0 ? 0 : Math.max(0, this.age - this.slamTime);
  }

  /** The propagation, 0..1, against the slowest arm. */
  private get propagation(): number {
    return saturate(this.slamAge / Math.max(0.02, this.slowArrival()));
  }

  get impactDuration(): number {
    return Math.max(0.2, this.slowArrival() + settings.tectonic.holdTime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.2, settings.tectonic.settleTime);
  }

  /** One slow breath, cooling with the ground on the cracks' own `emberCool`. */
  lightShimmer(): number {
    const c = settings.tectonic;
    const breathe = 0.86 + 0.14 * Math.sin(this.age * c.lightBreath);
    if (this.slamTime < 0) return breathe;
    return breathe * (c.lightFloor + (1 - c.lightFloor) * Math.exp(-this.slamAge / Math.max(0.05, c.emberCool)));
  }

  /** Rolls a fresh network: everything here is unitless. */
  private generate(): void {
    let node = 0;
    let quad = 0;
    const dr = (1 - START_REACH) / (ARM_NODES - 1);

    for (let arm = 0; arm < MAX_FISSURE_ARMS; arm++) {
      this.bearJitter[arm] = randRange(-1, 1);
      const speed01 = SPEED_ORDER[arm];
      const base = arm * ARM_NODES;

      // The angular walk: a steady curvature plus a smoothed stagger, pulled back towards the
      // launch bearing each step so an arm drives out instead of curling round.
      const curvature = randRange(-1, 1);
      let rate = curvature;
      let walk = 0;
      for (let i = 0; i < ARM_NODES; i++) {
        this.wander[base + i] = walk;
        rate = clamp(rate + randRange(-0.45, 0.45), -3, 3);
        rate = lerp(rate, curvature, 0.08);
        walk = walk * 0.94 + rate * dr;
      }
      // The walk's own derivative, by central difference.
      for (let i = 0; i < ARM_NODES; i++) {
        const a = this.wander[base + Math.max(0, i - 1)];
        const b = this.wander[base + Math.min(ARM_NODES - 1, i + 1)];
        const span = (Math.min(ARM_NODES - 1, i + 1) - Math.max(0, i - 1)) * dr;
        this.wanderRate[base + i] = span > 1e-6 ? (b - a) / span : 0;
      }

      // The arm, pinched where it leaves the middle and needled at the rim.
      let jitter = 1;
      const armFirst = node;
      for (let i = 0; i < ARM_NODES; i++) {
        const reach = START_REACH + i * dr;
        jitter = clamp(jitter + randRange(-0.16, 0.16), 0.6, 1.45);
        const tip = Math.pow(saturate((1 - reach) / 0.16), 0.55);
        const root = Math.pow(saturate((reach - START_REACH) / 0.07), 0.5);
        node = this.pushNode(node, reach, 0, 0, this.wander[base + i], this.wanderRate[base + i], reach, jitter * tip * root, arm, this.bearJitter[arm], 0, speed01, 0);
      }
      quad = this.stitch(armFirst, node, quad);

      // Forks, hung off it in its own frame, 30 to 70 degrees off the parent.
      for (let f = 0; f < FORKS_PER_ARM; f++) {
        const anchorIndex = Math.floor(randRange(ARM_NODES * 0.28, ARM_NODES * 0.82));
        const anchorReach = START_REACH + anchorIndex * dr;
        const phi = (rand() < 0.5 ? 1 : -1) * randRange(0.52, 1.22);
        const cos = Math.cos(phi);
        const sin = Math.sin(phi);
        const span = randRange(0.16, 0.34);
        const rank = (f * MAX_FISSURE_ARMS + arm + 1) / (FORKS_PER_ARM * MAX_FISSURE_ARMS);
        const forkFirst = node;
        for (let j = 0; j < FORK_NODES; j++) {
          const t = j / (FORK_NODES - 1);
          const travelled = t * span;
          node = this.pushNode(
            node,
            anchorReach, cos * travelled, sin * travelled,
            this.wander[base + anchorIndex], this.wanderRate[base + anchorIndex],
            anchorReach + travelled, 0.62 * (1 - t * 0.25) * randRange(0.8, 1.2),
            arm, this.bearJitter[arm], Math.max(t, 1e-3), speed01,
            rank,
          );
        }
        quad = this.stitch(forkFirst, node, quad);
      }
    }

    this.geometry.setDrawRange(0, quad * 6);
    for (const name of ["position", "fx0", "fx1", "fx2"]) this.geometry.getAttribute(name).needsUpdate = true;
    this.geometry.index!.needsUpdate = true;

    // Where the crust gets levered up.
    let lip = 0;
    const stride = Math.max(3, Math.floor((ARM_NODES - 10) / Math.ceil(MAX_LIPS / MAX_FISSURE_ARMS)));
    for (let arm = 0; arm < MAX_FISSURE_ARMS && lip < MAX_LIPS; arm++) {
      for (let i = 6; i < ARM_NODES - 2 && lip < MAX_LIPS; i += stride) {
        const record = this.lipRecords[lip++];
        record.arm = arm;
        record.reach = START_REACH + i * dr;
        record.side = i % (stride * 2) === 6 % (stride * 2) ? 1 : -1;
        record.yaw = rand();
        record.size = rand();
        record.flat = rand();
        record.offset = rand();
      }
    }
    this.lipCount = lip;
  }

  /** Writes one node, both edges of the ribbon; the next node's index. */
  private pushNode(node: number, baseReach: number, along: number, lateral: number, wander: number, rate: number, prop: number, width: number, arm: number, bearJit: number, fork: number, speed01: number, rank: number): number {
    if (node >= MAX_NODES) return node;
    const v = node * 2;
    for (let k = 0; k < 2; k++) {
      const i = v + k;
      this.positions[i * 3 + 0] = baseReach;
      this.positions[i * 3 + 1] = along;
      this.positions[i * 3 + 2] = lateral;
      this.shapeAttr[i * 4 + 0] = wander;
      this.shapeAttr[i * 4 + 1] = rate;
      this.shapeAttr[i * 4 + 2] = prop;
      this.shapeAttr[i * 4 + 3] = width;
      this.roles[i * 4 + 0] = arm;
      this.roles[i * 4 + 1] = bearJit;
      this.roles[i * 4 + 2] = fork;
      this.roles[i * 4 + 3] = speed01;
      this.edges[i * 4 + 1] = rank;
    }
    return node + 1;
  }

  /** Stitches one run of nodes into the index buffer. Runs are never joined. */
  private stitch(first: number, last: number, quad: number): number {
    for (let i = first; i < last - 1; i++) {
      const a = i * 2;
      this.indices[quad * 6 + 0] = a;
      this.indices[quad * 6 + 1] = a + 1;
      this.indices[quad * 6 + 2] = a + 2;
      this.indices[quad * 6 + 3] = a + 1;
      this.indices[quad * 6 + 4] = a + 3;
      this.indices[quad * 6 + 5] = a + 2;
      quad++;
    }
    return quad;
  }

  /** Where arm `arm` is at `reach` (0..1 of the footprint), and which way it heads there: the
   * first half of the fissure shader's vertex stage, so the dust lands on the crack. */
  private armFrame(arm: number, reach: number, out: THREE.Vector3, tangent: THREE.Vector3 | null = null): THREE.Vector3 {
    const c = settings.tectonic;
    const g = settings.global;
    const arms = clamp(Math.round(c.arms), 1, MAX_FISSURE_ARMS);
    const radius = this.radius;

    const f = saturate((reach - START_REACH) / (1 - START_REACH)) * (ARM_NODES - 1);
    const i0 = Math.min(ARM_NODES - 1, Math.floor(f));
    const i1 = Math.min(ARM_NODES - 1, i0 + 1);
    const k = f - i0;
    const base = arm * ARM_NODES;
    const walk = lerp(this.wander[base + i0], this.wander[base + i1], k);
    const rate = lerp(this.wanderRate[base + i0], this.wanderRate[base + i1], k);

    const wander = c.wander * g.randomness;
    const bearing = this.spin * TAU + ((arm + 0.5) / arms) * TAU + this.bearJitter[arm] * c.armJitter;
    const theta = bearing + walk * wander;
    const dTheta = rate * wander;
    const cos = Math.cos(theta);
    const sin = Math.sin(theta);

    out.set(this.state.centre.x + cos * reach * radius, c.fissureHeight, this.state.centre.z + sin * reach * radius);
    if (tangent) {
      tangent.set(cos - reach * dTheta * sin, 0, sin + reach * dTheta * cos);
      if (tangent.lengthSq() < 1e-8) tangent.set(cos, 0, sin);
      tangent.normalize();
    }
    return out;
  }

  /** How far arm `arm`'s tip has got, 0..1 of the footprint. */
  private tipReach(arm: number): number {
    return saturate((this.slamAge * this.speedOf(SPEED_ORDER[arm])) / this.radius);
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.gritEmitter.reset();
    this.emberEmitter.reset();
    this.markEmitter.reset();

    this.seed = rand() * 100;
    this.spin = rand();
    this.slamTime = -1;
    this.markArm = 0;

    this.generate();

    this.lipsDrawn = 0;
    this.lips.count = 0;
    this.ring.visible = false;
    for (const { shape } of this.fissures) shape.mesh.visible = false;

    this.sync(1);
    this.muzzleFx();
  }

  /** Feeds both fissure passes, the rubble, the ring and the particle systems. `fade`: 1 while
   * the ground is open, to 0 as it settles. */
  private sync(fade: number): void {
    const c = settings.tectonic;
    const g = settings.global;
    const state = this.state;

    this.pointAt(1, state.centre).setY(0);
    state.age = this.slamAge;
    state.fade = fade;
    state.seed = this.seed;
    state.spin = this.spin;

    const slammed = this.slamTime >= 0;
    for (const { shape, pass } of this.fissures) {
      syncFissure(shape, pass, state);
      shape.mesh.visible = slammed && fade > 0.002;
    }

    this.poseLips(fade);
    this.syncRing(fade);

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;

    this.embers.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.embers.uniforms.uGravity.value.set(0, c.emberRise, 0);
    this.embers.uniforms.uSizeScale.value = c.emberSize * g.particleSize * 7;
    this.embers.uniforms.uLifeScale.value = c.emberLifetime * 0.5 * g.particleLifetime;
    this.embers.uniforms.uSpeedScale.value = g.particleSpeed;
    this.embers.uniforms.uOpacity.value = g.opacity;
    this.embers.uniforms.uGlow.value = c.emberGlow * g.glow;
    this.embers.uniforms.uTurbulence.value = c.emberTurbulence * g.turbulence;
  }

  /** Places every block of crust from the live settings. */
  private poseLips(fade: number): void {
    const c = settings.tectonic;
    const g = settings.global;
    // The blocks drop back into the lip as the cracks close.
    const sink = Easing.inCubic(saturate(1 - fade));
    let used = 0;

    for (let i = 0; i < this.lipCount; i++) {
      const record = this.lipRecords[i];
      const arm = record.arm;
      // Rubble of an arm the setting has culled isn't drawn.
      const live = arm < clamp(Math.round(c.arms), 1, MAX_FISSURE_ARMS);
      const behind = this.slamAge * this.speedOf(SPEED_ORDER[arm]) - record.reach * this.radius;
      const emerge = live ? saturate(behind / Math.max(0.05, c.rubbleEmerge)) : 0;

      if (emerge <= 0.001) {
        _dummy.position.set(0, -999, 0);
        _dummy.quaternion.identity();
        _dummy.scale.setScalar(0.0001);
      } else {
        const size = c.rubbleSize * lerp(0.55, 1.35, record.size) * (1 + record.flat * 0.2 * g.randomness);
        this.armFrame(arm, record.reach, _pos, _tangent);
        const out = c.fissureWidth * 0.55 + record.offset * c.rubbleSpread + size * 0.15;
        // The crack's lateral is the tangent turned a quarter turn in the floor plane. Sunk well
        // in, so only the top ridge breaks the surface.
        _dummy.position.set(_pos.x - _tangent.z * out * record.side, -size * lerp(0.3, 0.6, record.flat) - sink * (size * 2 + 0.4), _pos.z + _tangent.x * out * record.side);
        _dummy.rotation.set(0, record.yaw * TAU, 0);
        const grow = Easing.outBack(Math.min(1, emerge));
        _dummy.scale.set(size * grow, size * lerp(0.45, 0.85, record.flat) * grow, size * 0.8 * grow);
      }

      _dummy.updateMatrix();
      this.lips.setMatrixAt(i, _dummy.matrix);
      used = i + 1;
    }

    this.lipsDrawn = used;
    this.lips.count = used;
    this.lips.instanceMatrix.needsUpdate = true;
    this.lipMaterial.color.copy(getColor(c.colorRubble));
  }

  /** The pressure ring: its clock is the fastest arm's arrival and its end radius the
   * footprint, so it lands on the rim with the fastest crack whatever the settings. */
  private syncRing(fade: number): void {
    const c = settings.tectonic;
    const arrival = Math.max(0.02, this.fastArrival());
    const t = saturate(this.slamAge / arrival);
    this.ringConfig[this.ring.keys.radiusEnd] = this.radius * c.ringReach;

    const state = this.ringState;
    state.origin.copy(this.state.centre);
    state.side.copy(this.side);
    state.t = t;
    // It dies the moment it lands on the rim.
    state.fade = fade * (1 - saturate((this.slamAge - arrival) / Math.max(0.05, c.ringFade)));
    state.seed = this.seed;

    this.ring.sync(this.ringConfig, state);
    this.ring.visible = this.slamTime >= 0 && state.fade! > 0.004;
  }

  /** The stamp at the caster's feet as the shock front leaves. */
  private muzzleFx(): void {
    const c = settings.tectonic;
    const g = settings.global;

    _pos.copy(this.origin).addScaledVector(this.direction, c.handForward);
    _pos.y = 0.1;

    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.muzzleSize * 0.25,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.5,
      intensity: c.muzzleIntensity,
      opacity: 0.7,
      fresnel: 1.2,
      displace: 0.6,
      squash: 0.45,
      colorA: getColor(c.colorDustB),
      colorB: getColor(c.colorDustA),
      colorC: getColor(c.colorRubble),
    });

    _emit.position = _pos;
    _emit.radius = 0.3;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.5).setY(0.7).normalize();
    _emit.speed = c.gritSpeed * 0.7;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.gritLifetime * 0.7;
    _emit.lifeVariance = 0.5;
    _emit.spin = 8;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.grit.emit(Math.round(14 * g.particleCount), _emit);

    this.lightBoost = c.lightIntensity * 0.35 * g.explosionIntensity;
  }

  /** Dust kicked up under the shock front on its way to the circle. */
  private frontFx(dt: number): void {
    const c = settings.tectonic;
    const g = settings.global;
    const count = Math.round(this.dustEmitter.tick(dt, c.dustRate * 0.25) * g.particleCount);
    if (count <= 0) return;

    _emit.position = _pos.copy(this.position).setY(0.1);
    _emit.radius = 0.45;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed * 0.6;
    _emit.speedVariance = 0.7;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.6;
    _emit.sizeVariance = 0.5;
    _emit.life = c.dustLifetime * 0.7;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.4;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.dust.emit(count, _emit);
  }

  /** The wave riding behind each tip, chips off the tearing edge, embers out of the open crack
   * and dust rings dropped behind the tips. `scale`: thinned once the arms have landed. */
  private tipFx(dt: number, scale: number): void {
    const c = settings.tectonic;
    const g = settings.global;
    const time = frame.uTime.value;
    const arms = clamp(Math.round(c.arms), 1, MAX_FISSURE_ARMS);
    const lag = c.dustLag / this.radius;

    const dustTotal = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    const gritTotal = Math.round(this.gritEmitter.tick(dt, c.gritRate * scale) * g.particleCount);
    const emberTotal = Math.round(this.emberEmitter.tick(dt, c.emberRate * scale) * g.particleCount);

    for (let arm = 0; arm < arms; arm++) {
      const tip = this.tipReach(arm);
      // A tip that has reached the boundary stops throwing anything.
      const running = tip < 1 ? 1 : 0;
      const behind = Math.max(START_REACH, tip - lag);

      const dust = Math.floor(dustTotal / arms) * running;
      if (dust > 0) {
        this.armFrame(arm, behind, _tip, _tangent);
        _tip.y = c.dustHeight;
        _emit.position = _tip;
        _emit.radius = c.fissureWidth * 1.6 + 0.1;
        // Off the lip, with a little lift: a bow wave, not a plume.
        _emit.direction = _dir.set(-_tangent.z * (arm % 2 === 0 ? 1 : -1), c.dustLift, _tangent.x * (arm % 2 === 0 ? 1 : -1)).normalize();
        _emit.speed = c.dustSpeed;
        _emit.speedVariance = 0.75;
        _emit.spread = 0.85;
        _emit.inherit = null;
        _emit.anchor = null;
        _emit.size = 0.7;
        _emit.sizeVariance = 0.5;
        _emit.life = c.dustLifetime;
        _emit.lifeVariance = 0.4;
        _emit.spin = 0.5;
        _emit.tint = null;
        _emit.time = time;
        this.dust.emit(dust, _emit);
      }

      const grit = Math.floor(gritTotal / arms) * running;
      if (grit > 0) {
        this.armFrame(arm, tip, _tip, _tangent);
        _tip.y = 0.05;
        _emit.position = _tip;
        _emit.radius = c.fissureWidth * 0.8;
        _emit.direction = _dir.set(_tangent.x * 0.35, 1, _tangent.z * 0.35).normalize();
        _emit.speed = c.gritSpeed;
        _emit.speedVariance = 0.8;
        _emit.spread = 0.7;
        _emit.size = 0.1;
        _emit.sizeVariance = 0.75;
        _emit.life = c.gritLifetime;
        _emit.lifeVariance = 0.5;
        _emit.spin = 9;
        _emit.time = time;
        this.grit.emit(grit, _emit);
      }

      const ember = Math.floor(emberTotal / arms);
      if (ember > 0) {
        // Off the open crack behind the tip, not the tip itself.
        this.armFrame(arm, Math.max(START_REACH, tip * (0.15 + 0.7 * rand())), _tip, null);
        _tip.y = 0.08;
        _emit.position = _tip;
        _emit.radius = c.fissureWidth * 0.7;
        _emit.direction = _dir.set(0, 1, 0);
        _emit.speed = c.emberSpeed;
        _emit.speedVariance = 0.8;
        _emit.spread = 0.9;
        _emit.size = 0.07;
        _emit.sizeVariance = 0.6;
        _emit.life = c.emberLifetime;
        _emit.lifeVariance = 0.5;
        _emit.spin = 0;
        _emit.time = time;
        this.embers.emit(ember, _emit);
      }
    }

    // Dust rings dropped behind the tips.
    const marks = this.markEmitter.tick(dt, c.markRate * scale);
    for (let i = 0; i < marks; i++) {
      this.markArm = (this.markArm + 1) % arms;
      const tip = this.tipReach(this.markArm);
      if (tip >= 1) continue;
      this.armFrame(this.markArm, Math.max(START_REACH, tip - lag * 0.5), _tip, null);
      this.ctx.decals.spawn(DecalType.DUSTRING, _tip, {
        radius: c.markRadius * randRange(0.7, 1.3),
        life: c.markLife,
        intensity: c.markIntensity,
        colorA: getColor(c.colorDustB),
        colorB: getColor(c.colorDustA),
        height: 0.012,
      });
    }
  }

  onTravel(dt: number): void {
    this.sync(1);
    this.position.y = 0.3;
    this.frontFx(dt);
    this.ctx.shake.rumble(settings.tectonic.travelRumble, dt);
  }

  onImpact(): void {
    // The one timestamp the propagation runs off.
    this.slamTime = this.age;
    this.centreFx();
  }

  /** The slam: one punch, and everything the impact throws. */
  private centreFx(): void {
    const c = settings.tectonic;
    const g = settings.global;
    const time = frame.uTime.value;
    this.pointAt(1, _centre).setY(0);

    // The ball of dust punched out of the floor.
    _pos.copy(_centre).setY(0.3);
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.slamSize * 0.3,
      endRadius: c.slamSize * g.explosionIntensity,
      life: 0.85,
      intensity: c.slamIntensity,
      opacity: 0.85,
      fresnel: 1.1,
      displace: 0.7,
      squash: 0.45,
      colorA: getColor(c.colorDustB),
      colorB: getColor(c.colorDustA),
      colorC: getColor(c.colorEmber),
    });

    // The star of cracks under the point of impact, and the dust it sits in.
    this.ctx.decals.spawn(DecalType.CRACK, _centre, {
      radius: this.radius * c.starRadius,
      life: c.starLife,
      width: c.starWidth,
      intensity: c.starIntensity,
      colorA: getColor(c.colorSeam),
      colorB: getColor(c.colorEmber),
      height: 0.014,
    });
    this.ctx.decals.spawn(DecalType.DUSTRING, _centre, {
      radius: this.radius * c.slamDust,
      life: c.markLife * 1.6,
      intensity: c.markIntensity,
      colorA: getColor(c.colorDustA),
      colorB: getColor(c.colorDustB),
      height: 0.01,
    });

    // Chips and dust thrown straight up out of the middle.
    _emit.position = _pos;
    _emit.radius = this.radius * 0.18;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.gritSpeed * 1.6;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.85;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.14;
    _emit.sizeVariance = 0.8;
    _emit.life = c.gritLifetime * 1.3;
    _emit.lifeVariance = 0.5;
    _emit.spin = 11;
    _emit.tint = null;
    _emit.time = time;
    this.grit.emit(Math.round(c.slamGrit * g.particleCount), _emit);

    _emit.radius = this.radius * 0.3;
    _emit.speed = c.dustSpeed * 1.8;
    _emit.spread = 1.0;
    _emit.size = 1.2;
    _emit.life = c.dustLifetime * 1.2;
    _emit.spin = 0.6;
    this.dust.emit(Math.round(c.slamDustCount * g.particleCount), _emit);

    // A punch, and only a punch: the rest of the shake climbs with the cracks.
    this.ctx.shake.add(c.slamShake * g.explosionIntensity);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.slamFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.tectonic;
    const fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));
    this.sync(fade);

    // The light sits in the middle of the footprint, just off the floor.
    this.pointAt(1, this.position).setY(c.lightHeight);

    this.tipFx(dt, fade * (t <= 1 ? 1 : 0.3));

    // The rumble climbs with the propagation, peaks as the last tip lands, then decays.
    const propagation = this.propagation;
    const ramp = propagation < 1 ? Math.pow(propagation, Math.max(0.05, c.shakeRamp)) : Math.exp(-(this.slamAge - this.slowArrival()) / Math.max(0.05, c.shakeDecay));
    this.ctx.shake.rumble(c.slamRumble * ramp * fade, dt);
  }

  onDestroy(): void {
    this.slamTime = -1;
    this.lipsDrawn = 0;
    this.lips.count = 0;
    this.ring.visible = false;
    for (const { shape } of this.fissures) {
      shape.mesh.visible = false;
      shape.u.uFade.value = 0;
    }
  }

  dispose(): void {
    this.lipGeometry.dispose();
    this.lipMaterial.dispose();
    this.lips.dispose();
    this.ring.dispose();
    super.dispose();
  }
}
