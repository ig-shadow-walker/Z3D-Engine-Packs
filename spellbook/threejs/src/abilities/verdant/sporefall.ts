// Sporefall (the reference's abilities/verdant/SporefallAbility.js): a slab of spore haze settling
// over the aimed circle. A raymarched box of spores lands, spreads out low over the ground, holds,
// then creeps outward and sinks as it disperses; a pool of spore-stained ground grows under it,
// motes rise off it and drift rolls out along the floor.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { Easing, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _hand = new THREE.Vector3();

export default class Sporefall extends Ability {
  private slab!: VolumeHull;
  private pool!: GroundField;
  private poolParams = groundFieldParams();
  private motes!: ParticleSystem;
  private drift!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private driftEmitter!: RateEmitter;
  private seed = 0;
  /** Seconds since the slab landed: drives the spread, nothing else. */
  private spreadTime = 0;

  createShaders(): void {
    // Few steps: this volume covers a lot of screen and is nearly uniform inside.
    this.slab = new VolumeHull({ hull: HullShape.BOX, medium: Medium.SPORE, prefix: "spore", maxSteps: 36, renderOrder: 12 });
    this.group.add(this.slab.mesh);

    this.pool = new GroundField(this.group, { mode: GroundMode.POOL, additive: false, depthTest: true, renderOrder: 7, name: "SporePool" });
    this.poolParams.centre = new THREE.Vector3();

    this.seed = 0;
    this.spreadTime = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Unit life and speed: the real ones are rewritten every frame.
    this.motes = particles.get("sporefall.motes", { capacity: 1600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uEndSize.value = 0.35;
    this.motes.uniforms.uSizeIn.value = 0.14;
    this.motes.uniforms.uFadeIn.value = 0.16;
    this.motes.uniforms.uFadeOut.value = 0.55;

    this.drift = particles.get("sporefall.drift", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.drift.uniforms.uDrag.value = 2.4;
    this.drift.uniforms.uEndSize.value = 3.2;
    this.drift.uniforms.uSizeIn.value = 0.16;
    this.drift.uniforms.uFadeIn.value = 0.22;
    this.drift.uniforms.uFadeOut.value = 0.3;

    this.moteEmitter = new RateEmitter();
    this.driftEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return 2;
  }
  get impactDuration(): number {
    const c = settings.sporefall;
    return Math.max(0.2, (c.seepTime + c.holdTime) * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.2, settings.sporefall.disperseTime);
  }
  private get radius(): number {
    return Math.max(0.05, settings.sporefall.zoneRadius);
  }
  lightShimmer(): number {
    const c = settings.sporefall;
    return 1 - saturate(c.lightBreathe) * 0.5 * (1 - Math.cos(this.age * c.lightBreatheRate * TAU));
  }

  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.sporefall;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  private spread(): number {
    const c = settings.sporefall;
    return Easing.outCubic(saturate(this.spreadTime / Math.max(0.05, c.seepTime)));
  }

  private disperse(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    const c = settings.sporefall;
    return saturate(this.fadeTime / Math.max(0.05, c.disperseTime));
  }

  /** How long a mote lives to rise from its birth height to its death height under its drag. */
  private moteLifetime(): number {
    const c = settings.sporefall;
    const g = settings.global;
    const k = Math.max(0.05, c.moteDrag);
    const v = Math.max(0.01, c.moteRise * g.particleSpeed);
    const h = Math.max(0.02, c.moteDeathHeight - c.moteBirthHeight);
    const ratio = Math.min(0.97, (h * k) / v);
    return -Math.log(1 - ratio) / k;
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.driftEmitter.reset();
    this.spreadTime = 0;

    this.seed = rand() * 100;

    this.pool.clearMarks();
    this.slab.setFade(0);
    this.pool.setVisible(false);

    this.sync(0, 0);
    this.muzzleFx();
  }

  private sync(spread: number, disperse: number): void {
    const c = settings.sporefall;
    const g = settings.global;
    const R = this.radius;

    this.centrePoint(_centre);

    // The slab.
    const reach = R * c.sporeRadius * (c.sporeGather + (1 - c.sporeGather) * spread) * (1 + c.sporeCreep * disperse);
    const thickness = Math.max(0.02, c.sporeThickness * (c.sporeHeap + (1 - c.sporeHeap) * spread)) * (1 - saturate(c.sporeSink) * disperse);
    const arrive = saturate(spread * 5);
    const fade = arrive * (1 - Easing.inQuad(disperse));

    _pos.set(_centre.x, c.sporeBase, _centre.z);
    this.slab.place(_pos, this.direction).setSize(reach, thickness, reach).setFade(fade).sync(c, g);

    // The pool.
    const p = this.poolParams;
    (p.centre as THREE.Vector3).copy(_centre);
    p.yaw = 0;
    p.height = c.poolHeight;
    p.radius = R * c.poolRadius;
    p.grow = spread;
    p.recede = disperse;
    p.fade = 1 - Easing.inQuad(disperse);
    p.seed = this.seed;

    p.edge = c.poolEdge;
    p.ragged = c.poolRagged;
    p.raggedScale = c.poolRaggedScale;
    p.warp = c.poolWarp;
    p.relief = c.poolRelief;
    p.ambient = c.poolAmbient;
    p.specular = c.poolSpecular;
    p.gloss = c.poolGloss;
    p.cell = c.poolCell;
    p.depth = c.poolDepth;
    p.flow = c.poolFlow;
    p.swirl = c.poolSwirl;
    p.detail = c.poolDetail;
    p.sharp = c.poolSharp;
    p.speed = c.poolSpeed;
    p.emissive = c.poolEmissive * g.glow;
    p.opacity = c.poolOpacity;
    p.depthFade = c.poolDepthFade;
    p.colorBase = c.colorPoolBase;
    p.colorEdge = c.colorPoolEdge;
    p.colorGlow = c.colorPoolGlow;
    p.colorDeep = c.colorPoolDeep;
    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;

    this.pool.setVisible(spread > 0.001 && p.fade > 0.004);
    this.pool.update(p);

    // The two particle systems.
    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uSpeedScale.value = c.moteRise * g.particleSpeed;
    this.motes.uniforms.uLifeScale.value = this.moteLifetime();
    this.motes.uniforms.uDrag.value = Math.max(0.05, c.moteDrag);
    this.motes.uniforms.uGravity.value.set(0, c.moteSag, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = c.moteGlow * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.drift.setGradient(getColor(c.colorDriftA), getColor(c.colorDriftB), getColor(c.colorDriftC), getColor(c.colorDriftD));
    this.drift.uniforms.uGravity.value.set(0, c.driftRise, 0);
    this.drift.uniforms.uSizeScale.value = c.driftSize * g.particleSize;
    this.drift.uniforms.uLifeScale.value = c.driftLifetime * 0.5 * g.particleLifetime;
    this.drift.uniforms.uSpeedScale.value = c.driftSpeed * g.particleSpeed;
    this.drift.uniforms.uOpacity.value = c.driftOpacity * g.opacity;
    this.drift.uniforms.uTurbulence.value = 0.3 * g.turbulence;
  }

  /** The puff at the hand. */
  private muzzleFx(): void {
    const c = settings.sporefall;
    const g = settings.global;

    this.handPoint(_hand);

    this.ctx.bursts.spawn(BurstMode.EARTH, _hand, {
      radius: c.muzzleSize * 0.3,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.muzzleIntensity,
      opacity: 0.4,
      fresnel: 1.2,
      displace: 0.45,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.emitMotes(Math.round(18 * g.particleCount), _hand, 0.18);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  /** Motes with a unit life and speed: the real ones live in the system's scales. */
  private emitMotes(count: number, at: THREE.Vector3, spread: number): void {
    if (count <= 0) return;
    const c = settings.sporefall;

    _emit.position = at;
    _emit.radius = spread;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = 1;
    _emit.speedVariance = c.moteSpeedVariance;
    _emit.spread = c.moteSpread;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.08;
    _emit.sizeVariance = 0.6;
    _emit.life = 1;
    _emit.lifeVariance = 0;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.motes.emit(count, _emit);
  }

  /** Drift dragged along the floor behind the travelling front. */
  private frontFx(dt: number): void {
    const c = settings.sporefall;
    const g = settings.global;

    const driftCount = Math.round(this.driftEmitter.tick(dt, c.driftRate * 0.5) * g.particleCount);
    if (driftCount <= 0) return;

    _emit.position = _pos.copy(this.position).setY(0.08);
    _emit.radius = 0.4;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.7).setY(0.25).normalize();
    _emit.speed = 1;
    _emit.speedVariance = 0.6;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.6;
    _emit.sizeVariance = 0.5;
    _emit.life = 1;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.3;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.drift.emit(driftCount, _emit);
  }

  /** Motes off the slab and drift rolling out from under it. */
  private fieldFx(dt: number, scale: number, spread: number): void {
    const c = settings.sporefall;
    const g = settings.global;
    const R = this.radius * spread;

    this.centrePoint(_centre);

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      const bearing = rand() * TAU;
      const r = R * c.moteInset * Math.sqrt(rand());
      _pos.set(_centre.x + Math.cos(bearing) * r, c.moteBirthHeight, _centre.z + Math.sin(bearing) * r);
      this.emitMotes(moteCount, _pos, R * 0.06 + 0.05);
    }

    const driftCount = Math.round(this.driftEmitter.tick(dt, c.driftRate * scale) * g.particleCount);
    if (driftCount > 0) {
      const bearing = rand() * TAU;
      const r = R * c.driftInset;
      _pos.set(_centre.x + Math.cos(bearing) * r, Math.max(0.04, c.sporeThickness * 0.35), _centre.z + Math.sin(bearing) * r);
      _emit.position = _pos;
      _emit.radius = R * 0.1;
      _emit.direction = _dir.set(Math.cos(bearing), 0.1, Math.sin(bearing)).normalize();
      _emit.speed = 1;
      _emit.speedVariance = 0.55;
      _emit.spread = 0.4;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.75;
      _emit.sizeVariance = 0.5;
      _emit.life = 1;
      _emit.lifeVariance = 0.35;
      _emit.spin = 0.25;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.drift.emit(driftCount, _emit);
    }
  }

  onTravel(dt: number): void {
    this.sync(0, 0);
    this.position.y = settings.sporefall.lightHeight * 0.4;
    this.frontFx(dt);
    this.ctx.shake.rumble(settings.sporefall.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.sporefall;
    const g = settings.global;

    this.spreadTime = 0;
    this.centrePoint(_centre);

    // The low shell as the slab lands, squashed hard.
    _pos.copy(_centre).setY(c.sporeThickness * 0.5);
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.3,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 1.1,
      intensity: c.burstIntensity,
      opacity: 0.35,
      fresnel: 1.3,
      displace: 0.5,
      squash: 0.25,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _pos.copy(_centre).setY(c.moteBirthHeight);
    this.emitMotes(Math.round(c.burstMotes * g.particleCount), _pos, this.radius * 0.5);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.6 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.sporefall;

    if (t <= 1) this.spreadTime += dt;

    const spread = this.spread();
    const disperse = this.disperse();

    this.sync(spread, disperse);

    this.centrePoint(this.position);
    this.position.y = c.lightHeight * (1 - saturate(c.sporeSink) * disperse);

    this.fieldFx(dt, (1 - disperse) * (t <= 1 ? 1 : 0.6), Math.max(0.05, spread));
  }

  onDestroy(): void {
    this.spreadTime = 0;
    this.slab.setFade(0);
    this.pool.setVisible(false);
    this.pool.clearMarks();
  }
}
