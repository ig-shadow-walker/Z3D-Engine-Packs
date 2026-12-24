// Arcane Volley: seven bolts, seven paths, one hit.
//
// The bolts gather at the hand and circle it while the cast winds up, leave together and weave
// apart, crossing each other all the way down the line, and arrive at one point on one frame.
// Each bolt is a Lissajous figure whose weave is multiplied by (1 - tau)^weaveDecay, zero at the
// target, so nothing steers: they land together because the maths leaves them nowhere else.
// The wind-up is the same figure at tau = 0 with its phase turning, so the release has no seam.
// Trails and heads are two draws for the whole volley, and both work out the flight in the
// shader (`materials/volley.wesl`); a cast keeps only a seed and when the volley landed.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createBoltRibbonGeometry } from "../../geometry";
import { MAX_BOLTS, VolleyPass, boltPointJS, createHeadQuadGeometry, syncVolley, volleyShape, type VolleyState } from "../../materials/volley";
import { Easing, clamp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import type { Shape } from "../../wesl";

/** Samples along one trail: enough for a figure of three turns to stay smooth. */
const TRAIL_NODES = 48;

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hand = new THREE.Vector3();
const _target = new THREE.Vector3();
const _n1 = new THREE.Vector3();
const _n2 = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

export default class Arcanevolley extends Ability {
  private trailGeometry!: THREE.InstancedBufferGeometry;
  private headGeometry!: THREE.InstancedBufferGeometry;
  private trails!: Shape;
  private heads!: Shape;

  /** The one roll a cast makes. */
  private seed = 0;
  /** Bolts drawn this frame. */
  private boltCount = 1;
  /** When the volley landed, on the cast's clock; -1: not yet. */
  private landedAt = -1;
  private state!: VolleyState;

  private motes!: ParticleSystem;
  private sparks!: ParticleSystem;
  private dust!: ParticleSystem;
  private intakeEmitter!: RateEmitter;
  private shedEmitter!: RateEmitter;

  createShaders(): void {
    this.trailGeometry = createBoltRibbonGeometry(TRAIL_NODES, MAX_BOLTS);
    this.trails = this.shape(volleyShape(this.trailGeometry, VolleyPass.TRAIL));
    this.trails.mesh.renderOrder = 11;

    this.headGeometry = createHeadQuadGeometry(MAX_BOLTS);
    this.heads = this.shape(volleyShape(this.headGeometry, VolleyPass.HEAD));
    this.heads.mesh.renderOrder = 13;

    this.state = { hand: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), seed: 0, count: 7, qHead: 0, qTail: 0, fade: 1 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // The gather: swirling motes whose orbit walks inward as they age.
    this.motes = particles.get("arcanevolley.motes", { capacity: 2400, shape: ParticleShape.SOFT, additive: true, swirl: true, softFade: 0.35 });
    this.motes.uniforms.uDrag.value = 1.4;
    this.motes.uniforms.uEndSize.value = 0.1;
    this.motes.uniforms.uSizeIn.value = 0.05;
    this.motes.uniforms.uFadeIn.value = 0.08;
    this.motes.uniforms.uFadeOut.value = 0.5;

    // The combined impact.
    this.sparks = particles.get("arcanevolley.sparks", { capacity: 2400, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.5;
    this.sparks.uniforms.uEndSize.value = 0.25;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    // Floor dust under it: not added, so it hides what's behind.
    this.dust = particles.get("arcanevolley.dust", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.dust.uniforms.uDrag.value = 1.8;
    this.dust.uniforms.uEndSize.value = 2.4;
    this.dust.uniforms.uSizeIn.value = 0.12;
    this.dust.uniforms.uFadeIn.value = 0.16;
    this.dust.uniforms.uFadeOut.value = 0.32;

    this.intakeEmitter = new RateEmitter();
    this.shedEmitter = new RateEmitter();
  }

  /** Two draws over the same bolts. */
  get instanceCount(): number {
    return this.boltCount * 2;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.arcanevolley.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.arcanevolley.fadeTime);
  }

  /** How far the gather has wound up, 0..1. */
  private get charge(): number {
    return saturate(this.age / Math.max(0.01, settings.arcanevolley.charge));
  }

  /** Seconds one bolt spends in the air. */
  private get flightTime(): number {
    return this.length / Math.max(0.01, settings.arcanevolley.speed * settings.global.speed);
  }

  /** A slow breath, not a stutter. */
  lightShimmer(): number {
    const c = settings.arcanevolley;
    return 1 - c.lightPulse * (0.5 - 0.5 * Math.cos(this.age * c.lightPulseSpeed * TAU));
  }

  /** Holds the volley at the hand until the gather is up to power. */
  advance(dt: number): boolean {
    const c = this.config;
    const charge = Math.max(0, c.charge);
    if (this.age < charge) return false;

    const speed = c.speed * settings.global.speed;
    const since = this.age - charge;
    this.front += speed * Easing.outQuad(saturate(since / 0.05)) * dt;

    const previousU = this.u;
    this.u = saturate(this.front / this.length);
    this.pointAt(this.u, this.position);
    return this.u >= 1 && previousU < 1;
  }

  /** Where the bolts gather. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.arcanevolley;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** Where all of them arrive. */
  private impactPoint(out: THREE.Vector3): THREE.Vector3 {
    this.pointAt(1, out);
    out.y = settings.arcanevolley.endHeight;
    return out;
  }

  /** The plane across the flight the weave lives in: the cast's side made square to it. */
  private frame(hand: THREE.Vector3, target: THREE.Vector3): void {
    _dir.copy(target).sub(hand);
    const span = Math.max(_dir.length(), 0.01);
    _dir.multiplyScalar(1 / span);
    _n1.copy(this.side).addScaledVector(_dir, -this.side.dot(_dir));
    if (_n1.lengthSq() > 1e-8) _n1.normalize();
    else _n1.crossVectors(_dir, _up).normalize();
    _n2.crossVectors(_dir, _n1).normalize();
  }

  /** The heads' place on their own clock: -1 the start of the gather, 0 the release, 1 the target. */
  private get q(): number {
    if (this.phase === AbilityPhase.TRAVEL) return this.u > 0 ? this.u : -(1 - this.charge);
    return 1;
  }

  private boltPoint(index: number, q: number, out: THREE.Vector3): THREE.Vector3 {
    this.handPoint(_hand);
    this.impactPoint(_target);
    this.frame(_hand, _target);
    return boltPointJS(settings.arcanevolley, this.seed, index, this.boltCount, q, _hand, _target, _n1, _n2, out);
  }

  onSpawn(): void {
    this.intakeEmitter.reset();
    this.shedEmitter.reset();
    this.landedAt = -1;
    this.seed = rand() * 100;

    this.syncUniforms(1);
    this.muzzleFx();
  }

  /** Pushes the settings and the cast's state into both draws and the particle systems. The
   * trail's length is in seconds, turned into a span of `q` by whichever clock the head is on. */
  private syncUniforms(fade: number): void {
    const c = settings.arcanevolley;
    const g = settings.global;

    const state = this.state;
    this.handPoint(state.hand);
    this.impactPoint(state.target);
    state.side.copy(this.side);
    state.seed = this.seed;
    this.boltCount = Math.max(1, Math.min(MAX_BOLTS, Math.round(c.bolts)));
    state.count = this.boltCount;
    state.fade = fade;

    const qHead = this.q;
    state.qHead = qHead;

    const clock = qHead <= 0 ? Math.max(0.01, c.charge) : Math.max(0.01, this.flightTime);
    let spanQ = c.trailSpan / clock;
    // Once landed, the tail walks forward to meet the stopped head: it shortens, not dims.
    if (this.landedAt >= 0) {
      const burn = saturate((this.age - this.landedAt) / Math.max(0.02, c.trailBurn));
      spanQ *= 1 - Easing.outQuad(burn);
    }
    state.qTail = clamp(qHead - spanQ, -1, 1);

    this.trailGeometry.instanceCount = this.boltCount;
    this.headGeometry.instanceCount = this.boltCount;
    syncVolley(this.trails, VolleyPass.TRAIL, state);
    syncVolley(this.heads, VolleyPass.HEAD, state);

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = c.trailGlow * 0.5 * g.glow;
    this.motes.uniforms.uSwirl.value = c.moteSwirl * g.animationSpeed;
    this.motes.uniforms.uSwirlExpand.value = c.moteSwirlExpand;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.headGlow * 0.5 * g.glow;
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

  /** The flash at the hand as the bolts let go of it. */
  private muzzleFx(): void {
    const c = settings.arcanevolley;
    const g = settings.global;

    this.handPoint(_pos);
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.muzzleSize * 0.2,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.34,
      intensity: c.muzzleIntensity,
      opacity: 0.85,
      fresnel: 1.7,
      displace: 0.4,
      colorA: getColor(c.colorMuzzleA),
      colorB: getColor(c.colorMuzzleB),
      colorC: getColor(c.colorMuzzleC),
    });

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  /** The gather: motes born on a shell round the hand, swirling in on a shrinking orbit. */
  private intakeFx(dt: number): void {
    const c = settings.arcanevolley;
    const g = settings.global;

    const count = Math.round(this.intakeEmitter.tick(dt, c.intakeRate * this.charge) * g.particleCount);
    if (count <= 0) return;

    this.handPoint(_pos);
    _emit.position = _pos;
    _emit.radius = c.moteShell;
    // A drift of the orbit's centre; the approach is moteSwirlExpand.
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.moteSpeed * 0.3;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.6;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.6;
    _emit.life = c.moteLifetime;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.motes.emit(count, _emit);
  }

  /** Motes shed off every bolt in flight. */
  private shedFx(dt: number, scale: number): void {
    const c = settings.arcanevolley;
    const g = settings.global;

    const count = Math.round(this.shedEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (count <= 0) return;

    const q = this.q;
    const per = Math.max(1, Math.ceil(count / this.boltCount));
    for (let i = 0; i < this.boltCount; i++) {
      this.boltPoint(i, q, _pos);
      _emit.position = _pos;
      _emit.radius = 0.06;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = _pos;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.5;
      _emit.life = c.moteLifetime * 0.7;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.motes.emit(per, _emit);
    }
  }

  onTravel(dt: number): void {
    const c = settings.arcanevolley;
    const g = settings.global;

    this.syncUniforms(1);

    // The light rides the middle of the volley, not the floor under it.
    this.boltPoint(0, this.q, _pos);
    this.position.copy(_pos);

    if (this.u <= 0) {
      this.intakeFx(dt);
      this.ctx.shake.rumble(c.chargeShake * this.charge * g.cameraShake, dt);
    } else {
      this.shedFx(dt, 1);
      this.ctx.shake.rumble(c.rumble * g.cameraShake, dt);
    }
  }

  onImpact(): void {
    const c = settings.arcanevolley;
    const g = settings.global;
    const time = frame.uTime.value;

    this.landedAt = this.age;

    this.impactPoint(_pos);
    this.pointAt(1, _target);

    // One shell: seven bolts landing together are one hit.
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.burstSize * 0.18,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.6,
      displace: 0.55,
      squash: 0.9,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _target, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.5,
      width: 0.05,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });
    this.ctx.decals.spawn(DecalType.SCORCH, _target, {
      radius: c.scorchRadius * 2.2,
      life: c.scorchLife,
      intensity: c.scorchIntensity,
      colorA: getColor(c.colorScorch),
      colorB: getColor(c.colorEmber),
      height: 0.015,
    });

    _emit.position = _pos;
    _emit.radius = 0.25;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.4).setY(0.75).normalize();
    _emit.speed = c.sparkSpeed * 2.1;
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
    this.lightBoost = c.lightIntensity * 1.3 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // t runs 0..1 while the spent trails hang, then 1..2 while they blow out.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.syncUniforms(fade);

    this.impactPoint(this.position);
    this.shedFx(dt, fade * 0.25);
  }

  onDestroy(): void {
    this.boltCount = 1;
    this.landedAt = -1;
    this.trailGeometry.instanceCount = 1;
    this.headGeometry.instanceCount = 1;
    this.trails.u.uFade.value = 0;
    this.heads.u.uFade.value = 0;
  }

  dispose(): void {
    this.trailGeometry.dispose();
    this.headGeometry.dispose();
    super.dispose();
  }
}
