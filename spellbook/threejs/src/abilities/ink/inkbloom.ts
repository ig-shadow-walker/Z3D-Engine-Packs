// Inkbloom: a bead of ink is carried out to the cast's point, a wash of water soaks the floor
// there, and pigment blooms through it in fingers.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { InkDiffusion, InkMode, inkDiffusionParams } from "../../vfx/ink_diffusion";

const TAU = Math.PI * 2;

const _wash = inkDiffusionParams();
const _bloom = inkDiffusionParams();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _nucleus = new THREE.Vector3();
const _centre = new THREE.Vector3();

export default class Inkbloom extends Ability {
  /** The water under the pigment, and the pigment. */
  private wash!: InkDiffusion;
  private pigment!: InkDiffusion;
  private grains!: ParticleSystem;
  private veil!: ParticleSystem;
  private grainEmitter!: RateEmitter;
  private veilEmitter!: RateEmitter;
  private seed = 0;
  private landed = false;
  private landAt = 0;
  private beadDistance = 0;
  private live = 2;

  createShaders(): void {
    this.wash = new InkDiffusion(this.group, { mode: InkMode.WASH, sources: 1, satellites: 1, renderOrder: 5, name: "inkbloom.wash" });
    this.pigment = new InkDiffusion(this.group, { mode: InkMode.BLOOM, sources: 4, satellites: 1, renderOrder: 6, name: "inkbloom.pigment" });
    this.shapes.push(this.wash.shape, this.pigment.shape);
  }

  createParticles(): void {
    const particles = this.ctx.particles;
    this.grains = particles.get("inkbloom.grains", { capacity: 1400, shape: ParticleShape.SOFT, additive: false, curl: true, softFade: 0.3 });
    // Water, not air.
    this.grains.uniforms.uDrag.value = 2.4;
    this.grains.uniforms.uEndSize.value = 0.55;
    this.grains.uniforms.uSizeIn.value = 0.08;
    this.grains.uniforms.uFadeIn.value = 0.12;
    this.grains.uniforms.uFadeOut.value = 0.5;

    this.veil = particles.get("inkbloom.veil", { capacity: 700, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.veil.uniforms.uDrag.value = 2.1;
    this.veil.uniforms.uEndSize.value = 2.4;
    this.veil.uniforms.uSizeIn.value = 0.2;
    this.veil.uniforms.uFadeIn.value = 0.25;
    this.veil.uniforms.uFadeOut.value = 0.4;

    this.grainEmitter = new RateEmitter();
    this.veilEmitter = new RateEmitter();
  }

  /** Seconds of the spell's own, stretched by the lifetime setting over every spell. */
  private span(seconds: number): number {
    return Math.max(0.005, seconds * settings.global.lifetime);
  }

  get impactDuration(): number {
    return this.span(settings.inkbloom.holdTime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.inkbloom.fadeTime);
  }

  /** The wash, and each nucleus of pigment. */
  get instanceCount(): number {
    return this.live;
  }

  lightShimmer(): number {
    const c = settings.inkbloom;
    return 1 - saturate(c.lightPulse) * 0.5 * (1 - Math.cos(this.age * c.lightPulseSpeed));
  }

  get radius(): number {
    return Math.max(0.2, settings.inkbloom.zoneRadius);
  }

  /** The middle of the pool, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** Where the bead is, `s` of the way from the hand to the pool. */
  private beadPoint(s: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.inkbloom;
    const t = saturate(s);
    out.copy(this.origin).addScaledVector(this.direction, lerp(c.handForward, this.length, t)).addScaledVector(this.side, c.handSide * (1 - t));
    out.y = lerp(c.handHeight, c.dropLift, t);
    return out;
  }

  /** Seconds since the bead landed. */
  private soak(): number {
    return this.landed ? Math.max(0, this.age - this.landAt) : 0;
  }

  /** Seconds since the pigment began to bloom (negative: the wash is still alone). */
  private pigmentAge(): number {
    return this.soak() - this.span(settings.inkbloom.pigmentDelay);
  }

  onSpawn(): void {
    this.grainEmitter.reset();
    this.veilEmitter.reset();
    this.landed = false;
    this.landAt = 0;
    this.beadDistance = 0;
    this.seed = rand() * 100;
    this.wash.roll(this.seed);
    this.pigment.roll(this.seed);
    this.sync(0);
  }

  private sync(fade: number): void {
    const c = settings.inkbloom;
    const g = settings.global;
    this.centrePoint(_centre);
    const radius = this.radius;
    const soak = this.soak();

    const w = _wash;
    w.radius = radius;
    w.height = c.washHeight;
    w.spread = c.washSpread;
    w.spreadPower = c.washSpreadPower;
    w.edge = c.washEdge;
    w.clipSoft = c.washClipSoft;
    w.sources = 1;
    w.sourceScatter = 0;
    w.sourceDelay = 0;
    w.finger = 0;
    w.fingerMax = 0;
    w.core = c.washCore;
    w.falloff = c.washFalloff;
    w.film = c.washFilm;
    w.granulation = c.washGranulation;
    w.granScale = c.washGranScale;
    w.ring = c.washRing;
    w.ringWidth = c.washRingWidth;
    w.dryTime = c.washDryTime;
    w.wetDarken = c.washWetDarken;
    w.gloss = c.washGloss;
    w.glossPower = c.washGlossPower;
    w.meniscus = c.washMeniscus;
    w.opacity = c.washOpacity * g.opacity;
    w.fade = fade;
    w.ceiling = c.washCeiling;
    w.softFade = c.washSoftFade;
    w.tint = c.washTint;
    w.tintDensity = c.washTintDensity;
    w.colorWash = c.washColorThin;
    w.colorBody = c.washColorBody;
    w.colorDeep = c.washColorDeep;
    w.colorPool = c.washColorPool;
    w.colorRing = c.washColorRing;
    w.colorWet = c.washColorWet;
    w.colorGloss = c.washColorGloss;
    this.wash.setPlacement(_centre, this.direction);
    this.wash.update(soak, w);

    const b = _bloom;
    b.radius = radius;
    b.height = c.bloomHeight;
    b.spread = c.bloomSpread;
    b.spreadPower = c.bloomSpreadPower;
    b.edge = c.bloomEdge;
    b.clipSoft = c.bloomClipSoft;
    b.sources = c.bloomSources;
    b.sourceScatter = c.bloomSourceScatter;
    b.sourceDelay = c.bloomSourceDelay;
    b.finger = c.bloomFinger;
    b.fingerMax = c.bloomFingerMax;
    b.coarse = c.bloomCoarse;
    b.onset = c.bloomOnset;
    b.growth = c.bloomGrowth;
    b.growthMax = c.bloomGrowthMax;
    b.core = c.bloomCore;
    b.falloff = c.bloomFalloff;
    b.film = c.bloomFilm;
    b.granulation = c.bloomGranulation;
    b.granScale = c.bloomGranScale;
    b.ring = c.bloomRing;
    b.ringWidth = c.bloomRingWidth;
    b.dryTime = c.bloomDryTime;
    b.wetDarken = c.bloomWetDarken;
    b.gloss = c.bloomGloss;
    b.glossPower = c.bloomGlossPower;
    b.meniscus = c.bloomMeniscus;
    b.opacity = c.bloomOpacity * g.opacity;
    b.fade = fade;
    b.ceiling = c.bloomCeiling;
    b.softFade = c.bloomSoftFade;
    b.tint = c.bloomTint;
    b.tintDensity = c.bloomTintDensity;
    b.colorWash = c.bloomColorThin;
    b.colorBody = c.bloomColorBody;
    b.colorDeep = c.bloomColorDeep;
    b.colorPool = c.bloomColorPool;
    b.colorRing = c.bloomColorRing;
    b.colorWet = c.bloomColorWet;
    b.colorGloss = c.bloomColorGloss;
    this.pigment.setPlacement(_centre, this.direction);
    this.pigment.update(Math.max(0, this.pigmentAge()), b);

    this.live = 1 + Math.max(1, Math.round(c.bloomSources));

    this.grains.setGradient(getColor(c.colorGrainA), getColor(c.colorGrainB), getColor(c.colorGrainC), getColor(c.colorGrainD));
    this.grains.uniforms.uGravity.value.set(0, c.grainSink, 0);
    this.grains.uniforms.uSizeScale.value = c.grainSize * g.particleSize * 7;
    this.grains.uniforms.uLifeScale.value = c.grainLifetime * 0.5 * g.particleLifetime;
    this.grains.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grains.uniforms.uOpacity.value = g.opacity;
    this.grains.uniforms.uTurbulence.value = c.grainTurbulence * g.turbulence;

    this.veil.setGradient(getColor(c.colorVeilA), getColor(c.colorVeilB), getColor(c.colorVeilC), getColor(c.colorVeilD));
    this.veil.uniforms.uGravity.value.set(0, c.veilRise, 0);
    this.veil.uniforms.uSizeScale.value = c.veilSize * g.particleSize;
    this.veil.uniforms.uLifeScale.value = c.veilLifetime * 0.5 * g.particleLifetime;
    this.veil.uniforms.uSpeedScale.value = c.veilSpeed * g.particleSpeed;
    this.veil.uniforms.uOpacity.value = c.veilOpacity * g.opacity;
    this.veil.uniforms.uTurbulence.value = 0.5 * g.turbulence;
  }

  /** Grains shed along the bead's path: so many a metre, whatever the frame rate. */
  private beadFx(): void {
    const c = settings.inkbloom;
    const step = 1 / Math.max(0.05, c.dropRate);
    const time = frame.uTime.value;
    while (this.front - this.beadDistance >= step) {
      this.beadDistance += step;
      const s = saturate(this.beadDistance / this.length);
      this.beadPoint(s, _pos);
      _emit.position = _pos;
      _emit.radius = 0.05;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.grainSpeed * 0.5;
      _emit.speedVariance = 0.6;
      _emit.spread = 0.7;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.grainLifetime * 0.5;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.grains.emit(2, _emit);
    }
  }

  /** Grains carried on the pigment's front, and a low veil over the pool. */
  private bloomFx(dt: number, scale: number): void {
    const c = settings.inkbloom;
    const g = settings.global;
    const time = frame.uTime.value;
    const sources = Math.max(1, Math.round(c.bloomSources));

    const grainCount = Math.round(this.grainEmitter.tick(dt, c.grainRate * scale) * g.particleCount);
    if (grainCount > 0) {
      // On the front of one nucleus, picked afresh each time.
      const which = Math.min(sources - 1, Math.floor(rand() * sources));
      this.pigment.sourcePoint(which, _nucleus);
      const front = this.pigment.frontRadius(which);
      const band = front * saturate(c.grainBand);
      const angle = rand() * TAU;
      const r = Math.max(0, front + randRange(-band, band));
      _pos.set(_nucleus.x + Math.cos(angle) * r, c.bloomHeight + 0.02, _nucleus.z + Math.sin(angle) * r);
      _emit.position = _pos;
      _emit.radius = band * 0.5 + 0.04;
      _emit.direction = _dir.set(Math.cos(angle), 0.25, Math.sin(angle)).normalize();
      _emit.speed = c.grainSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.55;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 1;
      _emit.sizeVariance = 0.65;
      _emit.life = c.grainLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.grains.emit(grainCount, _emit);
    }

    const veilCount = Math.round(this.veilEmitter.tick(dt, c.veilRate * scale) * g.particleCount);
    if (veilCount > 0) {
      const front = Math.max(0.05, this.pigment.frontRadius(0));
      const angle = rand() * TAU;
      const r = front * Math.sqrt(rand()) * 0.7;
      this.pigment.sourcePoint(0, _nucleus);
      _pos.set(_nucleus.x + Math.cos(angle) * r, randRange(0.05, 0.35), _nucleus.z + Math.sin(angle) * r);
      _emit.position = _pos;
      _emit.radius = front * 0.12 + 0.05;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.veilSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 1;
      _emit.sizeVariance = 0.5;
      _emit.life = c.veilLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0.2;
      _emit.tint = null;
      _emit.time = time;
      this.veil.emit(veilCount, _emit);
    }
  }

  onTravel(dt: number): void {
    this.sync(0);
    this.beadPoint(this.u, this.position);
    this.beadFx();
    this.ctx.shake.rumble(settings.inkbloom.rumble * settings.global.cameraShake * 0.5, dt);
  }

  onImpact(): void {
    const c = settings.inkbloom;
    const g = settings.global;
    this.landed = true;
    this.landAt = this.age;
    this.centrePoint(this.position);
    this.position.y = 0.15;
    this.ctx.shake.add(c.dropShake * g.explosionIntensity * g.cameraShake);
    this.sync(1);
  }

  onFade(dt: number, t: number): void {
    const fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));
    this.sync(fade);
    this.centrePoint(this.position);
    this.position.y = 0.15;

    // The grains ride the front while it's still spreading, and thin out as it arrives.
    const front = this.pigment.frontRadius(0);
    const spreading = 1 - saturate(front / Math.max(0.2, this.radius));
    this.bloomFx(dt, fade * (0.25 + 0.75 * spreading));
    this.ctx.shake.rumble(settings.inkbloom.rumble * fade * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.live = 2;
    this.landed = false;
    this.landAt = 0;
    this.wash.reset();
    this.pigment.reset();
  }
}
