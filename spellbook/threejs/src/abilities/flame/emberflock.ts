// Emberflight: a flock of burning birds thrown down the aimed line (the reference's
// EmberflockAbility). Each bird draws a ribbon of embers behind it, the same closed-form flock
// path run backwards in its own clock (materials/ember_trail), so a trail always passes through
// its bird. At the far end the flock collapses into a fireball, rises as a column of embers and
// burns out; the trails outlast the birds a little.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { copyFlockPath, copyFlockSeeds, emberTrailGeometry, emberTrailShape, setTrailGradient } from "../../materials/ember_trail";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { LeadPath, Silhouette, Swarm, swarmParams } from "../../vfx/swarm";
import type { Shape } from "../../wesl";

const MAX_BIRDS = 48;
const TRAIL_NODES = 32;

const _flock = swarmParams();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _lead = new THREE.Vector3();
const _ground = new THREE.Vector3();

export default class Emberflock extends Ability {
  private flock!: Swarm;
  private trailGeometry!: THREE.InstancedBufferGeometry;
  private trail!: Shape;
  private embers!: ParticleSystem;
  private sparks!: ParticleSystem;
  private smoke!: ParticleSystem;
  private emberEmitter!: RateEmitter;
  private sparkEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  private columnEmitter!: RateEmitter;
  private seed = 0;
  private live = 0;
  private charDistance = 0;
  /** The fade phase's t (0 while travelling): past 1 everything dims out. */
  private beat = 0;

  createShaders(): void {
    this.flock = new Swarm(this, { capacity: MAX_BIRDS, silhouette: Silhouette.BIRD, additive: true, renderOrder: 13, name: "Emberflock:birds" });

    this.trailGeometry = emberTrailGeometry(TRAIL_NODES, MAX_BIRDS);
    this.trail = this.shape(emberTrailShape(this.trailGeometry));
    this.trail.mesh.frustumCulled = false;
    // Drawn under the birds.
    this.trail.mesh.renderOrder = 11;
    this.trail.mesh.visible = false;

    this.seed = 0;
    this.live = 0;
    this.charDistance = 0;
    this.beat = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.embers = particles.get("emberflock.embers", { capacity: 3200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.embers.uniforms.uDrag.value = 1.5;
    this.embers.uniforms.uEndSize.value = 0.2;
    this.embers.uniforms.uSizeIn.value = 0.08;
    this.embers.uniforms.uFadeIn.value = 0.1;
    this.embers.uniforms.uFadeOut.value = 0.45;

    this.sparks = particles.get("emberflock.sparks", { capacity: 2400, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.1;
    this.sparks.uniforms.uEndSize.value = 0.2;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.5;

    this.smoke = particles.get("emberflock.smoke", { capacity: 1600, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.smoke.uniforms.uDrag.value = 1.9;
    this.smoke.uniforms.uEndSize.value = 2.6;
    this.smoke.uniforms.uSizeIn.value = 0.14;
    this.smoke.uniforms.uFadeIn.value = 0.2;
    this.smoke.uniforms.uFadeOut.value = 0.32;

    this.emberEmitter = new RateEmitter();
    this.sparkEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
    this.columnEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live * 2;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.emberflock.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.emberflock.fadeTime);
  }

  lightShimmer(): number {
    const c = settings.emberflock;
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const noise = Math.abs(Math.sin(step * 127.1) * 43758.5453) % 1;
    return 1 - saturate(c.lightFlicker) * noise;
  }

  // ---- The beats, as unitless fractions of live settings ----

  private sinceArrival(): number {
    return this.phase === AbilityPhase.TRAVEL ? 0 : this.impactTime + this.fadeTime;
  }

  private collapse(): number {
    const c = settings.emberflock;
    return Easing.outCubic(saturate(this.sinceArrival() / Math.max(0.02, c.collapseTime)));
  }

  private rise(): number {
    const c = settings.emberflock;
    const since = this.sinceArrival() - c.collapseTime;
    return Easing.outCubic(saturate(since / Math.max(0.02, c.columnTime)));
  }

  private birdReveal(): number {
    const c = settings.emberflock;
    const inWave = saturate(this.age / Math.max(0.02, c.revealTime));
    const dying = this.sinceArrival() - c.collapseTime - c.columnTime;
    const outWave = 1 - saturate(dying / Math.max(0.02, c.birdFade));
    return Math.min(inWave, outWave);
  }

  private trailReveal(): number {
    const c = settings.emberflock;
    const inWave = saturate(this.age / Math.max(0.02, c.revealTime));
    const dying = this.sinceArrival() - c.collapseTime - c.columnTime - c.birdFade - c.trailPersist;
    const outWave = 1 - saturate(dying / Math.max(0.02, c.trailFadeTime));
    return Math.min(inWave, outWave);
  }

  private flockRadius(collapse: number): number {
    const c = settings.emberflock;
    const side = lerp(c.spacingSide, c.columnRadius, collapse);
    const cells = Math.max(1, Math.round(c.latticeX)) - 1;
    return cells * side * 0.5 + c.jitter + c.wander + c.size;
  }

  // ---- Casting ----

  onSpawn(): void {
    this.emberEmitter.reset();
    this.sparkEmitter.reset();
    this.smokeEmitter.reset();
    this.columnEmitter.reset();
    this.charDistance = 0;
    this.beat = 0;

    this.seed = rand() * 100;
    this.flock.roll(this.seed);
    // The ribbons take the flock's new seeds, so each stays threaded through its own bird.
    copyFlockSeeds(this.trailGeometry, this.flock);

    this.sync();
    this.releaseFx();
  }

  // ---- The frame ----

  private sync(): void {
    const c = settings.emberflock;
    const g = settings.global;
    const p = _flock;

    const travelling = this.phase === AbilityPhase.TRAVEL;
    const collapse = this.collapse();
    const rise = this.rise();
    const master = this.beat <= 1 ? 1 : 1 - Easing.inCubic(saturate(this.beat - 1));
    const loose = 1 - collapse * saturate(c.collapseTighten);

    this.live = Math.max(0, Math.min(MAX_BIRDS, Math.round(c.birds)));

    // The lead.
    p.count = this.live;
    p.leadMode = LeadPath.LINE;
    p.leadS = travelling ? this.u : 1;
    p.leadRate = travelling ? (c.speed * g.speed) / Math.max(0.1, this.length) : 0;
    p.leadRise = c.leadRise * (1 - collapse);
    p.handForward = c.handForward;
    p.handSide = c.handSide;
    p.handHeight = c.handHeight;
    p.endHeight = c.endHeight + c.columnHeight * rise;

    // The formation.
    p.latticeX = c.latticeX;
    p.latticeY = c.latticeY;
    p.latticeZ = c.latticeZ;
    p.spacingSide = lerp(c.spacingSide, c.columnRadius, collapse);
    p.spacingUp = lerp(c.spacingUp, c.columnSpacing, collapse);
    p.lag = lerp(c.lag, c.columnLag, collapse);
    p.jitter = c.jitter * loose;
    p.churn = lerp(c.churn, c.columnChurn, collapse);
    p.breathe = c.breathe * loose;
    p.breatheRate = c.breatheRate;
    p.wander = c.wander * loose * g.turbulence;
    p.wanderScale = c.wanderScale * g.noiseFrequency;
    p.wanderSpeed = c.wanderSpeed * g.noiseSpeed;
    p.gather = c.gather;

    // The body.
    p.size = c.size;
    p.aspect = c.aspect;
    p.sizeJitter = c.sizeJitter * g.randomness;
    p.billboard = c.billboard;
    p.bank = c.bank;
    p.bankMax = c.bankMax;
    p.dihedral = c.dihedral;
    p.flapRate = c.flapRate;
    p.curl = c.wingCurl;
    p.edgeStretch = c.edgeStretch;
    p.reveal = this.birdReveal();
    p.revealSpread = c.revealSpread;

    // The silhouette and its colour.
    p.silhouette = Silhouette.BIRD;
    p.sweep = c.sweep;
    p.edgeGain = c.edgeGain;
    p.lit = c.lit;
    p.tint = c.tint;
    p.tintJitter = c.tintJitter;
    p.tintAlong = c.tintAlong;
    p.opacity = c.opacity * g.opacity * master;
    p.glow = c.glow * g.glow;
    p.softFade = c.softFade;

    this.flock.setBasis(this.origin, this.direction, this.side, this.length);
    this.flock.setColors(c.colorBirdA, c.colorBirdB, c.colorBirdC, c.colorBirdD);
    this.flock.update(this.age, p);

    // The trails.
    const t = this.trail.u;
    copyFlockPath(this.trail, this.flock);
    t.uSpan.value = lerp(c.trailSpan, c.columnTrailSpan, collapse);
    t.uWidth.value = c.trailWidth;
    t.uWidthTaper.value = c.trailTaper;
    t.uLift.value = c.trailLift;
    t.uSag.value = c.trailSag;
    t.uWobble.value = c.trailWobble * loose * g.turbulence;
    t.uWobbleScale.value = c.trailWobbleScale * g.noiseFrequency;
    t.uWobbleSpeed.value = c.trailWobbleSpeed * g.noiseSpeed;
    t.uReveal.value = this.trailReveal();
    t.uRevealSpread.value = c.revealSpread;
    t.uFade.value = master;
    t.uTint.value = c.trailTint;
    t.uTintAlong.value = c.trailTintAlong;
    t.uTintJitter.value = c.trailTintJitter;
    t.uCore.value = c.trailCore;
    t.uHeadBias.value = c.trailHeadBias;
    t.uOpacity.value = c.trailOpacity * g.opacity;
    t.uGlow.value = c.trailGlow * g.glow;
    t.uSoftFade.value = c.trailSoftFade;
    t.uGlobalGlow.value = g.glow;
    setTrailGradient(this.trail, c.colorTrailA, c.colorTrailB, c.colorTrailC, c.colorTrailD);
    this.trailGeometry.instanceCount = this.live;
    this.trail.mesh.visible = this.live > 0 && (t.uReveal.value as number) > 0.001;

    // The particle systems.
    this.embers.setGradient(getColor(c.colorEmberA), getColor(c.colorEmberB), getColor(c.colorEmberC), getColor(c.colorEmberD));
    this.embers.uniforms.uGravity.value.set(0, c.emberRise, 0);
    this.embers.uniforms.uSizeScale.value = c.emberSize * g.particleSize * 7;
    this.embers.uniforms.uLifeScale.value = c.emberLifetime * 0.5 * g.particleLifetime;
    this.embers.uniforms.uSpeedScale.value = g.particleSpeed;
    this.embers.uniforms.uOpacity.value = g.opacity;
    this.embers.uniforms.uGlow.value = c.glow * 0.7 * g.glow;
    this.embers.uniforms.uTurbulence.value = c.emberTurbulence * g.turbulence;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.glow * 0.9 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
    this.sparks.uniforms.uTurbulence.value = 0.2 * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.4 * g.turbulence;
  }

  // ---- Feedback ----

  private releaseFx(): void {
    const c = settings.emberflock;
    const g = settings.global;

    this.flock.leadPoint(_pos);

    _emit.position = _pos;
    _emit.radius = this.flockRadius(0) * 0.6;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.6).setY(0.5).normalize();
    _emit.speed = c.sparkSpeed * 1.3;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(c.gatherSparks * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  private flockFx(dt: number, scale: number, collapse: number): void {
    const c = settings.emberflock;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = this.flockRadius(collapse);

    this.flock.leadPoint(_lead);

    const emberCount = Math.round(this.emberEmitter.tick(dt, c.emberRate * scale) * g.particleCount);
    if (emberCount > 0) {
      _pos.copy(_lead).addScaledVector(this.direction, -randRange(0, radius));
      _emit.position = _pos;
      _emit.radius = radius;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.emberSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.emberLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.embers.emit(emberCount, _emit);
    }

    const sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * scale) * g.particleCount);
    if (sparkCount > 0) {
      _emit.position = _lead;
      _emit.radius = radius * 0.9;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.4).setY(0.35).normalize();
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.9;
      _emit.spread = 1.0;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.6;
      _emit.spin = 0;
      _emit.time = time;
      this.sparks.emit(sparkCount, _emit);
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale) * g.particleCount);
    if (smokeCount > 0) {
      _pos.copy(_lead).addScaledVector(this.direction, -randRange(0, radius * 2));
      _emit.position = _pos;
      _emit.radius = radius * 1.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.size = 0.8;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.35;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }
  }

  private groundFx(): void {
    const c = settings.emberflock;
    const step = 1 / Math.max(0.02, c.scorchRate);

    while (this.front - this.charDistance >= step) {
      this.charDistance += step;
      const s = saturate(this.charDistance / this.length);
      this.pointAt(s, _ground);
      const wander = this.flockRadius(0) * 0.7;
      _ground.x += this.side.x * randRange(-wander, wander);
      _ground.z += this.side.z * randRange(-wander, wander);

      this.ctx.decals.spawn(DecalType.SCORCH, _ground, {
        radius: c.scorchRadius * randRange(0.6, 1.3),
        life: c.scorchLife,
        intensity: c.scorchIntensity,
        colorA: getColor(c.colorScorch),
        colorB: getColor(c.colorCharEmber),
        height: 0.012,
      });
    }
  }

  private columnFx(dt: number, rise: number): void {
    const c = settings.emberflock;
    const g = settings.global;
    const gate = rise > 0 ? 1 - rise * rise : 0;
    const count = Math.round(this.columnEmitter.tick(dt, c.columnEmbers * gate) * g.particleCount);
    if (count <= 0) return;

    this.pointAt(1, _pos);
    _pos.y = c.endHeight;
    _emit.position = _pos;
    _emit.radius = this.flockRadius(1) * 1.4;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.columnSpeed;
    _emit.speedVariance = 0.5;
    _emit.spread = 0.16;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.13;
    _emit.sizeVariance = 0.8;
    _emit.life = c.emberLifetime * 1.4;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.embers.emit(count, _emit);
  }

  // ---- Phases ----

  onTravel(dt: number): void {
    this.beat = 0;
    this.sync();

    this.flock.leadPoint(this.position);

    this.flockFx(dt, 1, 0);
    this.groundFx();

    this.ctx.shake.rumble(settings.emberflock.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.emberflock;
    const g = settings.global;
    const time = frame.uTime.value;

    this.pointAt(1, _pos);
    _pos.y = c.endHeight;

    // The fireball the flock collapses into.
    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.65,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.4,
      displace: 0.75,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring across the floor under it.
    this.pointAt(1, _ground);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _ground, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.55,
      width: 0.06,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    this.ctx.decals.spawn(DecalType.SCORCH, _ground, {
      radius: c.scorchRadius * 3.2,
      life: c.scorchLife * 1.4,
      intensity: c.scorchIntensity * 1.4,
      colorA: getColor(c.colorScorch),
      colorB: getColor(c.colorCharEmber),
      height: 0.012,
    });

    // Sparks and embers blown out of the collapse.
    _emit.position = _pos;
    _emit.radius = this.flockRadius(0) * 0.5;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.sparkSpeed * 2.0;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.burstSparks * g.particleCount), _emit);

    _emit.speed = c.emberSpeed * 2.4;
    _emit.spread = 0.85;
    _emit.size = 0.12;
    _emit.life = c.emberLifetime;
    this.embers.emit(Math.round(c.burstEmbers * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    this.beat = t;
    this.sync();

    const rise = this.rise();
    this.flock.leadPoint(this.position);

    const master = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.flockFx(dt, master * (t <= 1 ? 0.7 : 0.35), this.collapse());
    this.columnFx(dt, rise);
  }

  onDestroy(): void {
    this.live = 0;
    this.beat = 0;
    this.flock.reset();
    this.trailGeometry.instanceCount = 0;
    this.trail.mesh.visible = false;
    this.trail.u.uFade.value = 0;
  }

  dispose(): void {
    this.flock.dispose();
    this.trailGeometry.dispose();
    this.trail.material.dispose();
    super.dispose();
  }
}
