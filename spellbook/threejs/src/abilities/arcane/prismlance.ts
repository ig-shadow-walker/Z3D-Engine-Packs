// Prism Lance (the reference's abilities/arcane/PrismLanceAbility.js): white light in, spectrum
// out. A lance of white light winds up in the hand, is let out along the aimed line, stops
// part-way at a refracting solid hanging in the air, and goes on from there as a fan of coloured
// child beams that bow apart and meet again where the lance was aimed. It holds; then the solid
// cracks into chips and the fan whitens as it dies.
//
// A cast keeps one seed and two timestamps (the split and the crack); every metre is worked out
// from the settings each frame.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createBoltRibbonGeometry } from "../../geometry";
import { clamp, Easing, hash11, lerp, saturate } from "../../math";
import { MAX_CHILDREN, createBipyramidGeometry, prismFanShape, prismShape, syncPrism, syncPrismFan, type FanState, type PrismState } from "../../materials/prism";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { ShatterField, ShatterLayout, shatterParams, type ShatterLook, type ShatterParams } from "../../vfx/shatter_field";
import { Tube, TubePath, type TubeState } from "../../vfx/tube";
import type { Shape } from "../../wesl";

/** Samples along one child beam. */
const FAN_NODES = 56;
/** Distinct chip shapes. */
const CHIP_VARIANTS = 2;
/** The most chips in the air at once. */
const CHIP_CAPACITY = 192;
/** How many points along the light one frame's motes are split between. */
const SPARK_BATCHES = 4;

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hand = new THREE.Vector3();
const _prism = new THREE.Vector3();
const _target = new THREE.Vector3();
const _euler = new THREE.Euler();

/** One prism chip: a thin triangular plate centred on its own origin, the same for a variant
 * every time. */
function createChipGeometry(variant: number): THREE.BufferGeometry {
  const seed = variant * 13.7 + 3.1;
  const corner: number[][] = [];
  for (let i = 0; i < 3; i++) {
    const a = (i / 3) * TAU + hash11(seed + i) * 1.1;
    const r = 0.55 + hash11(seed + i * 3.3) * 0.45;
    corner.push([Math.cos(a) * r, Math.sin(a) * r]);
  }
  const half = 0.07 + hash11(seed + 9.4) * 0.1;

  const positions: number[] = [];
  const v = (i: number, sign: number) => positions.push(corner[i][0], corner[i][1], sign * half);
  // Front and back, wound opposite ways.
  v(0, 1); v(1, 1); v(2, 1);
  v(2, -1); v(1, -1); v(0, -1);
  // The three edges, two triangles each.
  for (let i = 0; i < 3; i++) {
    const j = (i + 1) % 3;
    v(i, 1); v(j, -1); v(j, 1);
    v(i, 1); v(i, -1); v(j, -1);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
  geometry.computeBoundingSphere();
  return geometry;
}

export default class Prismlance extends Ability {
  /** The white lance, hand to prism. */
  private lance!: Tube;
  private prism!: Shape;
  /** Every child beam, one instanced draw. */
  private fan!: Shape;
  private fanGeometry!: THREE.InstancedBufferGeometry;
  private chips!: ShatterField;

  private motes!: ParticleSystem;
  private sparks!: ParticleSystem;
  private dust!: ParticleSystem;
  private moteEmitter!: RateEmitter;

  /** The one roll a cast makes. */
  private seed = 0;
  /** Children drawn this frame. */
  private childCount = 1;
  /** When the lance reached the solid, and when the solid cracked (-1: not yet). */
  private splitAt = -1;
  private crackAt = -1;

  private lanceState!: TubeState & { origin: THREE.Vector3; target: THREE.Vector3; side: THREE.Vector3 };
  private fanState!: FanState;
  private prismState!: PrismState;
  private chipParams!: ShatterParams;
  private chipLook!: ShatterLook;

  createShaders(): void {
    this.lance = new Tube({ path: TubePath.STRAIGHT, prefix: "lance", nodes: 72, sides: 22, renderOrder: 11 });
    this.group.add(this.lance.group);
    this.shapes.push(...this.lance.shapes);

    this.prism = this.shape(prismShape(createBipyramidGeometry()));
    this.prism.mesh.renderOrder = 14;
    this.prism.mesh.frustumCulled = false;

    this.fanGeometry = createBoltRibbonGeometry(FAN_NODES, MAX_CHILDREN);
    this.fan = this.shape(prismFanShape(this.fanGeometry));
    this.fan.mesh.renderOrder = 12;
    this.fan.mesh.frustumCulled = false;

    this.chips = new ShatterField(this, { geometry: createChipGeometry, variants: CHIP_VARIANTS, capacity: CHIP_CAPACITY, additive: false, depthWrite: false, renderOrder: 8, name: "Prismlance:chips" });

    this.lanceState = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 0, fade: 1, widthFade: 1, seed: 0, time: 0 };
    this.fanState = { prism: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 0, fade: 1, seed: 0, count: 6, white: 0 };
    this.prismState = { centre: new THREE.Vector3(), basis: new THREE.Matrix4(), scale: new THREE.Vector3(1, 1, 1), fade: 0, load: 0, crack: 0, seed: 0 };
    this.chipParams = shatterParams();
    this.chipParams.layout = ShatterLayout.LINE;
    this.chipLook = {
      colorA: new THREE.Color(1, 1, 1),
      colorB: new THREE.Color(1, 1, 1),
      colorEdge: new THREE.Color(1, 1, 1),
      colorScene: new THREE.Color(1, 1, 1),
      opacity: 1,
      glow: 1,
      rim: 1,
      rimPower: 2,
      shade: 1,
      ambient: 0.4,
      fadeStart: 0.6,
      soft: 0,
      sceneMix: 0.75,
      refract: 0.05,
      saturation: 0.3,
    };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Spectral motes shed by the solid.
    this.motes = particles.get("prismlance.motes", { capacity: 2000, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.5;
    this.motes.uniforms.uEndSize.value = 0.2;
    this.motes.uniforms.uSizeIn.value = 0.06;
    this.motes.uniforms.uFadeIn.value = 0.1;
    this.motes.uniforms.uFadeOut.value = 0.45;

    // Sparks: the split, the crack and the impact.
    this.sparks = particles.get("prismlance.sparks", { capacity: 2400, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.5;
    this.sparks.uniforms.uEndSize.value = 0.25;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    // Dust off the floor where the fan meets.
    this.dust = particles.get("prismlance.dust", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.dust.uniforms.uDrag.value = 1.8;
    this.dust.uniforms.uEndSize.value = 2.6;
    this.dust.uniforms.uSizeIn.value = 0.12;
    this.dust.uniforms.uFadeIn.value = 0.16;
    this.dust.uniforms.uFadeOut.value = 0.32;

    this.moteEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.childCount + this.chips.count;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.prismlance.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.prismlance.fadeTime);
  }

  /** How far the lance has wound up in the hand, 0..1. */
  private get charge(): number {
    return saturate(this.age / Math.max(0.01, settings.prismlance.charge));
  }

  /** A slow breath, not a stutter. */
  lightShimmer(): number {
    const c = settings.prismlance;
    return 1 - c.lightPulse * (0.5 - 0.5 * Math.cos(this.age * c.lightPulseSpeed * TAU));
  }

  /** The front stays in the hand until the lance has wound up. */
  advance(dt: number): boolean {
    const c = this.config;
    const charge = Math.max(0, c.charge);
    if (this.age < charge) return false;

    const speed = c.speed * settings.global.speed;
    const since = this.age - charge;
    this.front += speed * Easing.outQuad(saturate(since / 0.06)) * dt;

    const previousU = this.u;
    this.u = saturate(this.front / this.length);
    this.pointAt(this.u, this.position);
    return this.u >= 1 && previousU < 1;
  }

  /** Where along the span the solid floats, kept off both ends. */
  private get prismFraction(): number {
    return clamp(settings.prismlance.prismAt, 0.02, 0.98);
  }

  /** Where the lance leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.prismlance;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** Where the solid hangs: its bob is a sine on the cast's clock. */
  private prismPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.prismlance;
    this.pointAt(this.prismFraction, out);
    out.y = c.prismHeight + c.prismBob * Math.sin(this.age * c.prismBobSpeed * TAU);
    return out;
  }

  /** Where the fan meets again. */
  private impactPoint(out: THREE.Vector3): THREE.Vector3 {
    this.pointAt(1, out);
    out.y = settings.prismlance.endHeight;
    return out;
  }

  /** A point on the light's own path at `s`, 0..1: hand, prism, target. */
  private pathPoint(s: number, out: THREE.Vector3): THREE.Vector3 {
    const at = this.prismFraction;
    const t = saturate(s);
    if (t <= at) {
      this.handPoint(_hand);
      this.prismPoint(_prism);
      return out.copy(_hand).lerp(_prism, at <= 1e-4 ? 1 : t / at);
    }
    this.prismPoint(_prism);
    this.impactPoint(_target);
    return out.copy(_prism).lerp(_target, (t - at) / Math.max(1e-4, 1 - at));
  }

  /** Half-width of the fan at `s` along the fan, metres. */
  private fanRadius(s: number): number {
    const c = settings.prismlance;
    const t = saturate(s);
    const bow = Math.pow(Math.sin(Math.PI * Math.pow(t, Math.max(0.05, c.fanBow))), Math.max(0.05, c.fanBowCurve));
    return c.fanSpread * Math.max(1, c.fanDispersion) * bow;
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.chips.clear();
    this.splitAt = -1;
    this.crackAt = -1;
    this.seed = rand() * 100;
    this.lance.visible = true;
    this.prism.mesh.visible = true;
    this.fan.mesh.visible = true;

    this.sync(1);
    this.muzzleFx();
  }

  /** Feeds the settings and the cast's state to the lance, the solid, the fan, the chips and
   * the particles. `fade`: 1 while the cast is lit, down to 0 as it dies. */
  private sync(fade: number): void {
    const c = settings.prismlance;
    const g = settings.global;
    const at = this.prismFraction;
    const charge = this.charge;

    this.handPoint(_hand);
    this.prismPoint(_prism);
    this.impactPoint(_target);

    // How much of each half exists yet: before the release the lance is a stub creeping out of
    // the hand; after it, the front's share of the span is spread over each half.
    const travelling = this.phase === AbilityPhase.TRAVEL;
    const lanceProgress = travelling ? (this.u <= 0 ? Easing.outQuad(charge) * c.chargeStub : saturate(this.u / at)) : 1;
    const fanProgress = travelling ? saturate((this.u - at) / Math.max(1e-4, 1 - at)) : 1;

    // The white lance: thin while it winds up, full width once it goes.
    const lance = this.lanceState;
    lance.origin.copy(_hand);
    lance.target.copy(_prism);
    lance.side.copy(this.side);
    lance.progress = lanceProgress;
    lance.fade = fade;
    lance.widthFade = travelling && this.u <= 0 ? lerp(c.chargeSwell, 1, Easing.inQuad(charge)) : 1;
    lance.seed = this.seed;
    lance.time = this.age;
    this.lance.sync(c, lance, g);

    // The fan: once the solid has cracked nothing separates the children, so they run back to
    // white.
    const fan = this.fanState;
    fan.prism.copy(_prism);
    fan.target.copy(_target);
    fan.side.copy(this.side);
    fan.progress = fanProgress;
    fan.fade = fade;
    fan.seed = this.seed;
    this.childCount = Math.max(1, Math.min(MAX_CHILDREN, Math.round(c.children)));
    fan.count = this.childCount;
    this.fanGeometry.instanceCount = this.childCount;
    fan.white = this.crackAt < 0 ? 0 : Math.pow(saturate((this.age - this.crackAt) / Math.max(0.05, c.prismCrackTime)), Math.max(0.05, c.fanCollapse));
    syncPrismFan(this.fan, fan);

    // The solid: fades in over the wind-up, blazes while the lance is in it, and is eaten by its
    // own fracture field on the way out.
    const prism = this.prismState;
    const crack = this.crackAt < 0 ? 0 : saturate((this.age - this.crackAt) / Math.max(0.05, c.prismCrackTime));
    prism.fade = Easing.outCubic(charge) * fade * (1 - crack);
    prism.load = this.splitAt < 0 ? charge * 0.35 : 1 - crack;
    prism.crack = crack;
    prism.seed = this.seed;
    const swell = lerp(1, c.prismSwell, prism.load);
    const radius = Math.max(0.01, c.prismRadius * swell);
    const length = Math.max(0.01, c.prismLength * swell);
    prism.centre.copy(_prism);
    prism.scale.set(radius, length, radius);
    prism.basis.makeRotationFromEuler(_euler.set(c.prismTilt, this.age * c.prismSpin * TAU + this.seed, 0));
    syncPrism(this.prism, prism);

    // The chips.
    const p = this.chipParams;
    p.origin = this.origin;
    p.direction = this.direction;
    p.side = this.side;
    p.length = this.length;
    p.width = c.fanSpread;
    p.spawnRadius = c.chipScatter;
    p.spawnHeight = c.prismHeight;
    p.speed = c.chipSpeed;
    p.speedJitter = c.chipSpeedJitter;
    p.spread = c.chipSpread;
    p.upBias = c.chipUpBias;
    p.gravity = c.chipGravity;
    p.drag = c.chipDrag;
    p.size = c.chipSize;
    p.sizeJitter = c.chipSizeJitter;
    p.shrink = c.chipShrink;
    p.shrinkPower = c.chipShrinkPower;
    p.spin = c.chipSpin * g.animationSpeed;
    p.spinJitter = c.chipSpinJitter;
    p.lifetime = c.chipLifetime * g.lifetime;
    p.floorSpin = c.chipFloorSpin;
    p.randomness = g.randomness;

    const look = this.chipLook;
    look.colorA!.copy(getColor(c.colorChipA));
    look.colorB!.copy(getColor(c.colorChipB));
    look.colorEdge!.copy(getColor(c.colorChipEdge));
    look.colorScene!.copy(getColor(c.colorChipScene));
    look.opacity = c.chipOpacity * g.opacity * fade;
    look.glow = c.chipGlow * g.glow;
    look.rim = c.chipRim;
    look.rimPower = c.chipRimPower;
    look.shade = c.chipShade;
    look.ambient = c.chipAmbient;
    look.fadeStart = c.chipFadeStart;
    this.chips.sync(look);
    this.chips.update(this.age, p);

    // The three particle systems.
    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 1.1 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.fanGlow * 0.5 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
    this.sparks.uniforms.uTurbulence.value = 0.25 * g.turbulence;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = 0.3 * g.turbulence;
  }

  /** The flash at the hand as the lance leaves it. */
  private muzzleFx(): void {
    const c = settings.prismlance;
    const g = settings.global;
    this.handPoint(_pos);
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.muzzleSize * 0.2,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.32,
      intensity: c.muzzleIntensity,
      opacity: 0.85,
      fresnel: 1.6,
      displace: 0.4,
      colorA: getColor(c.colorMuzzleA),
      colorB: getColor(c.colorMuzzleB),
      colorC: getColor(c.colorMuzzleC),
    });
    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  /** The moment the lance reaches the solid: it fires on the frame the front crosses it. */
  private splitFx(): void {
    const c = settings.prismlance;
    const g = settings.global;
    this.prismPoint(_pos);
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.splitSize * 0.15,
      endRadius: c.splitSize * g.explosionIntensity,
      life: 0.45,
      intensity: c.splitIntensity,
      opacity: 0.8,
      fresnel: 2.0,
      displace: 0.35,
      squash: 0.7,
      colorA: getColor(c.colorSplitA),
      colorB: getColor(c.colorSplitB),
      colorC: getColor(c.colorSplitC),
    });

    _emit.position = _pos;
    _emit.radius = 0.16;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.sparkSpeed * 1.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.18;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(c.splitSparks * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorSplitC), c.splitFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.8 * g.explosionIntensity;
  }

  /** The solid letting go: the chips, and the sparks that come with them. */
  private crackFx(): void {
    const c = settings.prismlance;
    const g = settings.global;
    this.chips.burst(this.age, Math.round(c.chipCount * g.particleCount), this.prismFraction, 0);

    this.prismPoint(_pos);
    _emit.position = _pos;
    _emit.radius = c.chipScatter;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.4).setY(0.6).normalize();
    _emit.speed = c.sparkSpeed;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.75;
    _emit.life = c.sparkLifetime * 1.2;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(c.crackSparks * g.particleCount), _emit);
  }

  /** Motes shed by the solid and along whichever part of the light exists. */
  private shedFx(dt: number, scale: number): void {
    const c = settings.prismlance;
    const g = settings.global;
    const count = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (count <= 0) return;

    // Strung along the light: one origin would read as a puff pinned to the prism.
    const reach = this.phase === AbilityPhase.TRAVEL ? Math.max(0.02, this.u) : 1;
    const batches = Math.min(count, SPARK_BATCHES);
    const per = Math.ceil(count / batches);
    let left = count;
    while (left > 0) {
      const s = randRange(0.02, 1) * reach;
      this.pathPoint(s, _pos);
      _emit.position = _pos;
      _emit.radius = 0.1 + this.fanRadius(saturate((s - this.prismFraction) / Math.max(1e-4, 1 - this.prismFraction))) * 0.6;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.motes.emit(Math.min(per, left), _emit);
      left -= per;
    }
  }

  onTravel(dt: number): void {
    const c = settings.prismlance;
    const g = settings.global;

    // The split is polled against the live fraction, so moving the solid moves the moment.
    if (this.splitAt < 0 && this.u >= this.prismFraction && this.u > 0) {
      this.splitAt = this.age;
      this.splitFx();
    }

    this.sync(1);

    // The light rides the front along the light's own path, turning the corner at the solid.
    if (this.u <= 0) this.handPoint(this.position);
    else this.pathPoint(this.u, this.position);

    this.shedFx(dt, this.u <= 0 ? 0.5 : 1);

    const shake = this.u <= 0 ? c.chargeShake * this.charge : c.rumble;
    this.ctx.shake.rumble(shake * g.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.prismlance;
    const g = settings.global;
    const time = frame.uTime.value;

    this.impactPoint(_pos);
    this.pointAt(1, _target);

    // The shell where the children meet again.
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.65,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.7,
      displace: 0.5,
      squash: 0.85,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring across the floor, and the pale burn under it.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _target, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.55,
      width: 0.045,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });
    this.ctx.decals.spawn(DecalType.SCORCH, _target, {
      radius: c.scorchRadius * randRange(1.6, 2.4),
      life: c.scorchLife,
      intensity: c.scorchIntensity,
      colorA: getColor(c.colorScorch),
      colorB: getColor(c.colorEmber),
      height: 0.015,
    });

    // Sparks out of the meeting point, dust off the floor under it.
    _emit.position = _pos;
    _emit.radius = 0.28;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.45).setY(0.7).normalize();
    _emit.speed = c.sparkSpeed * 2.0;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.2;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.burstSparks * g.particleCount), _emit);

    _emit.position = _target;
    _emit.radius = c.scorchRadius * 2;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed * 2.0;
    _emit.spread = 1.0;
    _emit.size = 1.3;
    _emit.life = c.dustLifetime * 1.2;
    _emit.spin = 0.4;
    this.dust.emit(Math.round(c.burstDust * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // The crack fires on the hold's end, so a longer lifetime keeps the solid whole longer.
    if (t >= 1 && this.crackAt < 0) {
      this.crackAt = this.age;
      this.crackFx();
    }

    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.sync(fade);

    this.pathPoint(1, this.position);
    this.shedFx(dt, fade * (t <= 1 ? 0.7 : 0.25));
  }

  onDestroy(): void {
    this.childCount = 1;
    this.fanGeometry.instanceCount = 1;
    this.chips.clear();
    this.lance.visible = false;
    this.prism.mesh.visible = false;
    this.fan.mesh.visible = false;
  }

  dispose(): void {
    this.lance.dispose();
    this.chips.dispose();
    super.dispose();
  }
}
