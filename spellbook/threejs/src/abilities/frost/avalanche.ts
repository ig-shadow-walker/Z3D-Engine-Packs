// Avalanche: the slope lets go down the cast's line (the reference's AvalancheAbility.js). A
// granular heap runs out along it lobe by lobe, broken slabs of wind crust shoulder up through
// the flow, powder boils off the crest, and the pile-up at the end throws a wall of snow. Once it
// lands the flow runs out, slows, and the heap settles flat and sinks away.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { snowSlabMaterial, syncSnowSlab } from "../../materials/snow_slab";
import { clamp, hash11, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { DissolveField, type HeapParams } from "../../vfx/dissolve";
import { GrowthEmerge, GrowthField, GrowthLayout, type GrowthParams } from "../../vfx/growth_field";

const TAU = Math.PI * 2;
const HALF_PI = Math.PI * 0.5;

const MAX_SLABS = 96;
const SLAB_VARIANTS = 3;
const HEAP_ALONG = 96;
const HEAP_ACROSS = 44;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _target = new THREE.Vector3();

interface SlabShape {
  facets?: number;
  shear?: number;
  taper?: number;
  rough?: number;
  notch?: number;
}

/** A block broken off a slab, on a growth field's unit shape: a ragged prism, narrower on top,
 * its top sheared off along one plane (the break) and notched on the high side. Shaded flat. */
function createSnowSlabGeometry(variant: number, shape: SlabShape | null): THREE.BufferGeometry {
  const seed = 7.3 + variant * 21.7;
  const sides = clamp(Math.round(shape?.facets ?? 6), 4, 10);
  const shear = clamp(shape?.shear ?? 0.55, 0, 1);
  const taper = clamp(shape?.taper ?? 0.78, 0.15, 1.2);
  const rough = clamp(shape?.rough ?? 0.3, 0, 0.95);
  const notch = clamp(shape?.notch ?? 0.22, 0, 0.7);

  const planeAngle = hash11(seed * 1.7) * TAU;
  const nx = Math.cos(planeAngle);
  const nz = Math.sin(planeAngle);

  const bottom: number[][] = [];
  const top: number[][] = [];
  for (let i = 0; i < sides; i++) {
    const angle = (i / sides) * TAU;
    const radius = 0.5 * (1 - rough * hash11(seed * 3.1 + i * 5.9));
    const bx = Math.cos(angle) * radius;
    const bz = Math.sin(angle) * radius;
    const tx = bx * taper;
    const tz = bz * taper;
    let ty = 1 - shear * (tx * nx + tz * nz) * 2;
    const high = saturate((tx * nx + tz * nz) * 2 + 0.5);
    ty -= notch * high * hash11(seed * 5.3 + i * 2.7);
    bottom.push([bx, 0, bz]);
    top.push([tx, clamp(ty, 0.18, 1), tz]);
  }

  let capY = 0;
  for (const point of top) capY += point[1];
  capY /= sides;
  const centreTop = [0, capY, 0];
  const centreBottom = [0, 0, 0];

  const positions: number[] = [];
  const tri = (p: number[], q: number[], r: number[]) => {
    positions.push(p[0], p[1], p[2], q[0], q[1], q[2], r[0], r[1], r[2]);
  };
  for (let i = 0; i < sides; i++) {
    const j = (i + 1) % sides;
    tri(centreTop, top[j], top[i]);
    tri(centreBottom, bottom[i], bottom[j]);
    tri(top[i], top[j], bottom[j]);
    tri(top[i], bottom[j], bottom[i]);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
  return geometry;
}

export default class Avalanche extends Ability {
  private heap!: DissolveField;
  private slabs!: GrowthField;
  private slabShape: Required<SlabShape> = { facets: 6, shear: 0.55, taper: 0.78, rough: 0.3, notch: 0.22 };
  private heapPar = {} as HeapParams;
  private growth: GrowthParams = {};
  private powder!: ParticleSystem;
  private drift!: ParticleSystem;
  private chunks!: ParticleSystem;
  private powderEmitter!: RateEmitter;
  private driftEmitter!: RateEmitter;
  private seed = 0;
  /** The heap's own clock: it runs slower as the flow runs out. */
  private heapNow = 0;
  /** The cast's age when it landed; negative before. */
  private landedAt = -1;

  createShaders(): void {
    this.heap = new DissolveField(this.group, { along: HEAP_ALONG, across: HEAP_ACROSS, renderOrder: 3, name: "Avalanche:heap" });

    this.fillShape();
    this.slabs = new GrowthField(this.group, {
      geometry: createSnowSlabGeometry,
      material: snowSlabMaterial(),
      shape: this.slabShape,
      variants: SLAB_VARIANTS,
      capacity: MAX_SLABS,
      renderOrder: 2,
      castShadow: true,
      receiveShadow: true,
    });
    this.slabs.onBreach = (_index, position, radius) => this.breachFx(position, radius);

    this.growth = {
      layout: GrowthLayout.LINE,
      emerge: GrowthEmerge.PUSH,
      origin: new THREE.Vector3(),
      direction: new THREE.Vector3(0, 0, 1),
      side: new THREE.Vector3(1, 0, 0),
      length: 1,
    };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.powder = particles.get("avalanche.powder", { capacity: 2600, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.powder.uniforms.uDrag.value = 1.7;
    this.powder.uniforms.uEndSize.value = 3.4;
    this.powder.uniforms.uSizeIn.value = 0.1;
    this.powder.uniforms.uFadeIn.value = 0.14;
    this.powder.uniforms.uFadeOut.value = 0.36;

    this.drift = particles.get("avalanche.drift", { capacity: 2200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.drift.uniforms.uDrag.value = 1.5;
    this.drift.uniforms.uEndSize.value = 0.2;
    this.drift.uniforms.uSizeIn.value = 0.05;
    this.drift.uniforms.uFadeIn.value = 0.08;
    this.drift.uniforms.uFadeOut.value = 0.36;

    this.chunks = particles.get("avalanche.chunks", { capacity: 1400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chunks.uniforms.uDrag.value = 0.28;
    this.chunks.uniforms.uEndSize.value = 0.8;
    this.chunks.uniforms.uFadeOut.value = 0.7;

    this.powderEmitter = new RateEmitter();
    this.driftEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.slabs.count;
  }
  get impactDuration(): number {
    return Math.max(0.1, settings.avalanche.lifetime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.1, settings.avalanche.settleTime);
  }
  lightShimmer(): number {
    const c = settings.avalanche;
    return 1 - c.lightPulse * (0.5 - 0.5 * Math.cos(this.age * c.lightPulseSpeed * TAU));
  }

  private fillShape(): Required<SlabShape> {
    const c = settings.avalanche;
    const shape = this.slabShape;
    shape.facets = c.facets;
    shape.shear = c.shear;
    shape.taper = c.taper;
    shape.rough = c.rough;
    shape.notch = c.notch;
    return shape;
  }

  /** 1 until it lands, then down to 0 over the runout. */
  private throttle(): number {
    const c = settings.avalanche;
    if (this.landedAt < 0) return 1;
    const k = saturate((this.age - this.landedAt) / Math.max(0.05, c.runout));
    return Math.pow(1 - k, Math.max(0.2, c.runoutCurve));
  }

  /** 0..1 through the fade: the heap flattening and sinking. */
  private settle(): number {
    const c = settings.avalanche;
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / Math.max(0.05, c.settleTime));
  }

  private fillHeap(): HeapParams {
    const c = settings.avalanche;
    const g = settings.global;
    const p = this.heapPar;
    const settle = this.settle();

    p.halfWidth = c.heapWidth;
    p.floor = c.heapFloor - settle * c.settleSink;
    p.heightGain = c.heapHeight * (1 - settle * c.settleFlatten);

    p.lobes = c.lobes;
    p.rate = c.lobeRate;
    p.frontSpeed = c.speed * g.speed * c.heapLead;
    p.volume = c.lobeVolume;
    p.volumeJitter = c.lobeJitter * g.randomness;
    p.repose = c.repose;
    p.excess = c.excess;
    p.slump = c.slump;
    p.creep = c.creep;
    p.scatter = c.lobeScatter;
    p.widen = c.widen;

    p.bed = c.bed;
    p.bedRamp = c.bedRamp;
    p.bedWidth = c.bedWidth;
    p.bedCurve = c.bedCurve;

    p.ambient = c.snowAmbient;
    p.wrap = c.snowWrap;
    p.fresh = c.snowFresh;
    p.grain = c.snowGrain * g.randomness;
    p.grainScale = c.snowGrainScale * g.noiseFrequency;
    p.glint = c.snowGlint * g.shaderIntensity;
    p.glintScale = c.snowGlintScale * g.noiseFrequency;
    p.toe = c.heapToe;
    p.opacity = c.heapOpacity * g.opacity * (1 - settle * settle);
    return p;
  }

  /** The slabs' numbers: a partial set, the rest the field's own fallbacks. */
  private fillGrowth(): GrowthParams {
    const c = settings.avalanche;
    const g = settings.global;
    const p = this.growth;

    p.origin!.copy(this.origin);
    p.direction!.copy(this.direction);
    p.side!.copy(this.side);
    p.length = this.length;

    p.widthNear = c.slabWidthNear;
    p.width = c.slabWidth;
    p.widthCurve = c.slabWidthCurve;
    p.frontBias = c.slabBias;
    p.clumping = c.slabClump;
    p.scatter = c.slabScatter;
    p.clusterRadius = c.slabClusterRadius;

    p.heightNear = c.slabHeightNear;
    p.height = c.slabHeight;
    p.heightCurve = c.slabHeightCurve;
    p.heightJitter = c.slabHeightJitter;
    p.crown = c.slabCrown;
    p.crownPower = c.slabCrownPower;
    p.rubble = c.slabRubble;
    p.rubbleScale = c.slabRubbleScale;

    p.radiusNear = c.slabRadiusNear;
    p.radius2 = c.slabRadius;
    p.radiusCurve = c.slabRadiusCurve;
    p.radiusJitter = c.slabRadiusJitter;

    // Steeper than the snow's angle of repose: the blocks lean back up the slope.
    p.lean = c.slabLean + (HALF_PI - c.repose) * c.slabRepose;
    p.leanRamp = c.slabLeanRamp;
    p.twist = c.slabTwist;
    p.tilt = c.slabTilt;

    p.riseTime = c.slabRise;
    p.riseOvershoot = c.slabOvershoot;
    p.settle = c.slabSettle;
    p.springRate = c.slabSpring;
    p.emergeSink = c.slabSink;
    p.birthScale = c.slabBirthScale;
    p.birthFade = c.slabBirthFade;
    p.breachAt = c.slabBreach;
    p.sinkDepth = c.slabRetractSink;
    p.randomness = g.randomness;
    return p;
  }

  onSpawn(): void {
    const c = settings.avalanche;

    this.powderEmitter.reset();
    this.driftEmitter.reset();
    this.heapNow = 0;
    this.landedAt = -1;
    this.seed = rand() * 100;

    this.heap.roll(this.seed);
    this.slabs.plant(Math.min(MAX_SLABS, Math.round(c.slabCount)), c.slabCluster);

    this.syncUniforms();
    this.syncFields();
    this.muzzleFx();
  }

  private syncUniforms(): void {
    const c = settings.avalanche;
    const g = settings.global;

    syncSnowSlab(this.slabs.u, this.direction);

    this.powder.setGradient(getColor(c.colorPowderA), getColor(c.colorPowderB), getColor(c.colorPowderC), getColor(c.colorPowderD));
    this.powder.uniforms.uGravity.value.set(0, c.powderRise, 0);
    this.powder.uniforms.uSizeScale.value = c.powderSize * g.particleSize;
    this.powder.uniforms.uLifeScale.value = c.powderLifetime * 0.5 * g.particleLifetime;
    this.powder.uniforms.uSpeedScale.value = c.powderSpeed * g.particleSpeed;
    this.powder.uniforms.uOpacity.value = c.powderOpacity * g.opacity;
    this.powder.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.drift.setGradient(getColor(c.colorDriftA), getColor(c.colorDriftB), getColor(c.colorDriftC), getColor(c.colorDriftD));
    this.drift.uniforms.uGravity.value.set(0, c.driftRise, 0);
    this.drift.uniforms.uSizeScale.value = c.driftSize * g.particleSize * 7;
    this.drift.uniforms.uLifeScale.value = c.driftLifetime * 0.5 * g.particleLifetime;
    this.drift.uniforms.uSpeedScale.value = c.driftSpeed * g.particleSpeed;
    this.drift.uniforms.uOpacity.value = g.opacity;
    this.drift.uniforms.uGlow.value = 0.55 * g.glow;
    this.drift.uniforms.uTurbulence.value = c.driftTurbulence * g.turbulence;

    this.chunks.setGradient(getColor(c.colorChunkA), getColor(c.colorChunkB), getColor(c.colorChunkC), getColor(c.colorChunkD));
    this.chunks.uniforms.uGravity.value.set(0, c.chunkGravity, 0);
    this.chunks.uniforms.uSizeScale.value = c.chunkSize * g.particleSize * 7;
    this.chunks.uniforms.uLifeScale.value = c.chunkLifetime * 0.5 * g.particleLifetime;
    this.chunks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chunks.uniforms.uOpacity.value = g.opacity;
  }

  private syncFields(): void {
    const c = settings.avalanche;

    this.heap.setBasis(this.origin, this.direction, this.side, this.length);
    this.heap.setColors(c.colorFresh, c.colorSettled, c.colorFace, c.colorDeep);
    this.heap.update(this.heapNow, this.fillHeap());

    this.slabs.syncGeometry(this.fillShape());
    this.slabs.update(this.age, this.fillGrowth(), this.settle());
  }

  /** The top of the youngest lobe, a little under it. */
  private crestPoint(out: THREE.Vector3): THREE.Vector3 {
    const p = this.heapPar;
    this.heap.frontPoint(this.heapNow, p, out);
    out.y += this.heap.crestHeight(this.heapNow, p) * 0.6;
    return out;
  }

  /** The cast: a cold puff in front of the hand. */
  private muzzleFx(): void {
    const c = settings.avalanche;
    const g = settings.global;

    _pos.copy(this.origin).addScaledVector(this.direction, 0.6).setY(0.3);
    this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
      radius: c.burstSize * 0.15,
      endRadius: c.burstSize * 0.5 * g.explosionIntensity,
      life: 0.55,
      intensity: c.burstIntensity * 0.6,
      opacity: 0.75,
      fresnel: 1.2,
      displace: 0.55,
      squash: 0.55,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.lightBoost = c.lightIntensity * 0.35 * g.explosionIntensity;
  }

  /** Chunks of crust thrown where a slab breaks the surface. */
  private breachFx(position: THREE.Vector3, radius: number): void {
    const c = settings.avalanche;
    const g = settings.global;

    _emit.position = _pos.copy(position).setY(0.08);
    _emit.radius = radius * 0.7;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.6).setY(1).normalize();
    _emit.speed = c.chunkSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.7;
    _emit.life = c.chunkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 7;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.chunks.emit(Math.round(c.breachChunks * g.particleCount), _emit);
  }

  /** Powder boiling off the crest, and fine drift sifting up along the run behind it. */
  private flowFx(dt: number, scale: number): void {
    const c = settings.avalanche;
    const g = settings.global;
    const time = frame.uTime.value;

    const powderCount = Math.round(this.powderEmitter.tick(dt, c.powderRate * scale) * g.particleCount);
    if (powderCount > 0) {
      _emit.position = this.crestPoint(_pos);
      _emit.radius = c.heapWidth * 0.55;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.65).setY(1).normalize();
      _emit.speed = c.powderSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.5;
      _emit.life = c.powderLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.powder.emit(powderCount, _emit);
    }

    const driftCount = Math.round(this.driftEmitter.tick(dt, c.driftRate * scale) * g.particleCount);
    if (driftCount > 0) {
      const s = randRange(0.15, 1);
      this.crestPoint(_pos).addScaledVector(this.direction, -(1 - s) * this.length * 0.35);
      _emit.position = _pos;
      _emit.radius = c.heapWidth * 0.7;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.35).setY(1).normalize();
      _emit.speed = c.driftSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.6;
      _emit.life = c.driftLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.drift.emit(driftCount, _emit);
    }
  }

  onTravel(dt: number): void {
    const c = settings.avalanche;

    this.heapNow += dt * this.throttle();

    this.syncUniforms();
    this.slabs.triggerUpTo(this.age, this.u, c.slabStagger, c.slabBias, false);
    this.syncFields();
    this.flowFx(dt, 1);

    this.crestPoint(this.position);

    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.avalanche;
    const g = settings.global;
    const time = frame.uTime.value;

    this.landedAt = this.age;
    this.slabs.triggerUpTo(this.age, 1, c.slabStagger, c.slabBias, true);

    this.pointAt(1, _target);
    _pos.copy(_target).setY(0.5);

    // The wall of thrown powder where the flow piles into itself.
    this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
      radius: c.burstSize * 0.3,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.95,
      intensity: c.burstIntensity,
      opacity: 0.8,
      fresnel: 1.2,
      displace: 0.65,
      squash: 0.6,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring of blown snow across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _target, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.8,
      width: 0.06,
      intensity: 0.7,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // Powder and blocks off the pile-up.
    _emit.position = _pos;
    _emit.radius = c.heapWidth * 0.7;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.4).setY(1).normalize();
    _emit.speed = c.powderSpeed * 2.4;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 1.5;
    _emit.sizeVariance = 0.55;
    _emit.life = c.powderLifetime * 1.35;
    _emit.lifeVariance = 0.45;
    _emit.spin = 0.45;
    _emit.tint = null;
    _emit.time = time;
    this.powder.emit(Math.round(c.impactPowder * g.particleCount), _emit);

    _emit.radius = c.heapWidth * 0.45;
    _emit.speed = c.chunkSpeed * 2.1;
    _emit.size = 0.16;
    _emit.life = c.chunkLifetime * 1.3;
    _emit.spin = 10;
    this.chunks.emit(Math.round(c.impactChunks * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.8 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.avalanche;

    this.heapNow += dt * this.throttle();

    this.syncUniforms();
    this.syncFields();
    this.crestPoint(this.position);

    const moving = this.throttle();
    this.flowFx(dt, moving * 0.85 + (t <= 1 ? 0.15 : 0.05));
    this.ctx.shake.rumble(c.rumble * moving * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.slabs.clear();
    this.heap.reset();
    this.heapNow = 0;
    this.landedAt = -1;
  }

  dispose(): void {
    this.slabs.dispose();
    this.heap.dispose();
    super.dispose();
  }
}
