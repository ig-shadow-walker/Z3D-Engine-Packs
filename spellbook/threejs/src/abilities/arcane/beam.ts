// Nova Beam: a charge gathered in the hands, then a column of light let out along the aimed
// line that holds there burning. The wind-up pulls motes inward into the charge; the release
// shoves the air out of the way; the column sheds sparks dragged downrange, burns the floor
// under it, and keeps drilling its far end (sparks thrown back up the line, pressure shells,
// dust and shock rings) until it pinches to a thread and blinks out.
//
// The whole column is in the shader: a cast keeps one number, its seed, and every metre, radian
// and second comes from the settings each frame.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createBeamRingGeometry, createBeamTubeGeometry, createBoltRibbonGeometry } from "../../geometry";
import type { LightEntry } from "../../lights";
import { BeamPass, beamShape, createBeamOrbGeometry, syncBeam, type BeamState } from "../../materials/beam";
import { Easing, lerp, saturate, smoothstep } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import type { Shape } from "../../wesl";

const TAU = Math.PI * 2;

/** The most ribbons spiralling around a column, and the most shock discs. */
const MAX_COILS = 8;
const MAX_RINGS = 12;
/** Samples along the column and facets around it. */
const TUBE_NODES = 96;
const TUBE_SIDES = 26;
/** Samples along one coil: enough to keep a tight spiral round. */
const COIL_NODES = 128;
const RING_SEGMENTS = 44;
/** How many points along the column one frame's sparks are split between. */
const SPARK_BATCHES = 5;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _target = new THREE.Vector3();
const _radial = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

export default class Beam extends Ability {
  private coilGeometry!: THREE.InstancedBufferGeometry;
  private ringGeometry!: THREE.InstancedBufferGeometry;
  /** The halo, the shell and the core over the tube; then the coils, the discs and the charge. */
  private passes: { shape: Shape; pass: number }[] = [];
  /** Rolled a cast, so no two beams streak alike. */
  private seed = 0;
  private coilCount = 1;
  private ringCount = 1;
  /** The release has happened. */
  private fired = false;
  /** Metres of the front's travel already paid out in ground burns. */
  private burnDistance = 0;
  /** A second light, at the hands. */
  private muzzleLight: LightEntry | null = null;
  private readonly state: BeamState = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 0, fade: 1, widthFade: 1, charge: 0, seed: 0, coils: 1, rings: 1, orbSize: 1 };
  private sparks!: ParticleSystem;
  private motes!: ParticleSystem;
  private smoke!: ParticleSystem;
  private debris!: ParticleSystem;
  private sparkEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;
  private intakeEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  private debrisEmitter!: RateEmitter;
  private splashEmitter!: RateEmitter;
  private pulseEmitter!: RateEmitter;
  private dustEmitter!: RateEmitter;
  private shockEmitter!: RateEmitter;

  createShaders(): void {
    const tubeGeometry = createBeamTubeGeometry(TUBE_NODES, TUBE_SIDES);
    this.coilGeometry = createBoltRibbonGeometry(COIL_NODES, MAX_COILS);
    this.ringGeometry = createBeamRingGeometry(MAX_RINGS, RING_SEGMENTS);
    const orbGeometry = createBeamOrbGeometry();

    // Outermost first, so the bright core adds on top of the bloom around it.
    const passes: [number, THREE.BufferGeometry, number][] = [
      [BeamPass.HALO, tubeGeometry, 11],
      [BeamPass.SHELL, tubeGeometry, 12],
      [BeamPass.CORE, tubeGeometry, 13],
      [BeamPass.COIL, this.coilGeometry, 13],
      [BeamPass.RING, this.ringGeometry, 13],
      [BeamPass.ORB, orbGeometry, 14],
    ];
    for (const [pass, geometry, renderOrder] of passes) {
      const shape = this.shape(beamShape(geometry, pass));
      shape.mesh.frustumCulled = false;
      shape.mesh.renderOrder = renderOrder;
      this.passes.push({ shape, pass });
    }
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Sparks: streaks stretched along their velocity. Less gravity than a bolt's and more
    // drag: they're stripped off a pressurised column and smeared downrange.
    this.sparks = particles.get("beam.sparks", { capacity: 5000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.5;
    this.sparks.uniforms.uEndSize.value = 0.2;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.4;

    // Motes: pulled into the charge during the wind-up, shed by the column afterwards.
    this.motes = particles.get("beam.motes", { capacity: 3600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.1;
    this.motes.uniforms.uEndSize.value = 0.12;
    this.motes.uniforms.uSizeIn.value = 0.05;
    this.motes.uniforms.uFadeIn.value = 0.07;
    this.motes.uniforms.uFadeOut.value = 0.35;

    // Steam off the burnt floor: not added light, so it hides what's behind it.
    this.smoke = particles.get("beam.smoke", { capacity: 2200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.smoke.uniforms.uDrag.value = 1.7;
    this.smoke.uniforms.uEndSize.value = 3.2;
    this.smoke.uniforms.uSizeIn.value = 0.12;
    this.smoke.uniforms.uFadeIn.value = 0.18;
    this.smoke.uniforms.uFadeOut.value = 0.3;

    // Chips blown off the floor under the column.
    this.debris = particles.get("beam.debris", { capacity: 1800, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.debris.uniforms.uDrag.value = 0.25;
    this.debris.uniforms.uEndSize.value = 0.8;
    this.debris.uniforms.uFadeOut.value = 0.7;

    this.sparkEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
    this.intakeEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
    this.debrisEmitter = new RateEmitter();
    this.splashEmitter = new RateEmitter();
    this.pulseEmitter = new RateEmitter();
    this.dustEmitter = new RateEmitter();
    this.shockEmitter = new RateEmitter();
  }

  /** The three tube passes and the charge, a ribbon a coil and a disc a ring. */
  get instanceCount(): number {
    return 4 + this.coilCount + this.ringCount;
  }

  /** The beam is held: it burns for its lifetime after the front lands, then collapses. */
  get impactDuration(): number {
    return Math.max(0.05, settings.beam.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.beam.fadeTime);
  }

  /** The wind-up, 0 to 1. */
  get charge(): number {
    return saturate(this.age / Math.max(0.01, settings.beam.charge));
  }

  /** The light breathes with the column: a steady throb, not a bolt's stutter. */
  lightShimmer(): number {
    const c = settings.beam;
    return 1 - c.lightPulse * (0.5 - 0.5 * Math.cos(this.age * c.lightPulseSpeed * TAU));
  }

  /** The front holds at the caster through the wind-up, then goes. */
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

  /** Where the column leaves the caster: the hands, not the floor the cast is aimed along. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.beam;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** Where it lands. */
  private impactPoint(out: THREE.Vector3): THREE.Vector3 {
    this.pointAt(1, out);
    out.y = settings.beam.endHeight;
    return out;
  }

  /** A point on the column's axis at `s` along it (0 to 1): the shader's, without its drift. */
  private axisPoint(s: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.beam;
    const t = saturate(s);
    out.copy(this.origin).addScaledVector(this.direction, lerp(c.handForward, this.length, t)).addScaledVector(this.side, c.handSide * (1 - t));
    out.y = lerp(c.handHeight, c.endHeight, t);
    return out;
  }

  /** The column's half-width at `s`, in metres: the shader's, without its throb, so what's
   * thrown off it starts on its surface. */
  private beamRadius(s: number): number {
    const c = settings.beam;
    const t = saturate(s);
    const r = lerp(c.radiusNear, c.radius, Math.pow(t, Math.max(0.01, c.radiusCurve)));
    return r * (1 + c.flare * smoothstep(1 - Math.max(1e-3, c.flareWidth), 1, t));
  }

  /** A direction out from the column, `angle` around it. */
  private radialAt(angle: number, out: THREE.Vector3): THREE.Vector3 {
    return out.copy(this.side).multiplyScalar(Math.cos(angle)).addScaledVector(_up, Math.sin(angle)).normalize();
  }

  onSpawn(): void {
    this.sparkEmitter.reset();
    this.moteEmitter.reset();
    this.intakeEmitter.reset();
    this.smokeEmitter.reset();
    this.debrisEmitter.reset();
    this.splashEmitter.reset();
    this.pulseEmitter.reset();
    this.dustEmitter.reset();
    this.shockEmitter.reset();

    this.burnDistance = 0;
    this.fired = false;
    // The one thing a cast keeps.
    this.seed = rand() * 100;

    this.muzzleLight = this.ctx.lights.acquire();
    this.syncUniforms(0, 1, 1);
  }

  /**
   * The settings and the cast's state into all six passes, the hands' light and the particle
   * systems.
   * @param dt seconds, for the hands' light
   * @param fade 1 while the beam is lit, falling to 0 as it dies
   * @param widthFade the same for the column's width, which goes to a thread faster than it dims
   */
  private syncUniforms(dt: number, fade: number, widthFade: number): void {
    const c = settings.beam;
    const g = settings.global;
    const state = this.state;

    this.handPoint(state.origin);
    this.impactPoint(state.target);
    state.side.copy(this.side);
    state.progress = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    state.fade = fade;
    state.widthFade = widthFade;
    state.charge = this.charge;
    state.seed = this.seed;

    this.coilCount = Math.max(1, Math.min(MAX_COILS, Math.round(c.coils)));
    this.ringCount = Math.max(1, Math.min(MAX_RINGS, Math.round(c.rings)));
    state.coils = this.coilCount;
    state.rings = this.ringCount;
    this.coilGeometry.instanceCount = this.coilCount;
    this.ringGeometry.instanceCount = this.ringCount;

    // The charge: placed and sized here, shaded in the shader.
    const swell = 1 + c.orbThrob * Math.sin(this.age * c.orbThrobSpeed * TAU);
    const size = c.orbSize * (0.28 + 0.72 * Easing.outCubic(state.charge)) * swell * widthFade;
    state.orbSize = Math.max(0.01, size);

    for (const { shape, pass } of this.passes) syncBeam(shape, pass, state);

    if (this.muzzleLight) {
      this.ctx.lights.set(this.muzzleLight, state.origin, getColor(c.lightColor), c.muzzleLightIntensity * state.charge * fade, c.muzzleLightRadius, dt);
    }

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.glow * 0.6 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
    this.sparks.uniforms.uTurbulence.value = 0.25 * g.turbulence;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 1.1 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.debris.setGradient(getColor(c.colorDebrisA), getColor(c.colorDebrisB), getColor(c.colorDebrisC), getColor(c.colorDebrisD));
    this.debris.uniforms.uGravity.value.set(0, c.debrisGravity, 0);
    this.debris.uniforms.uSizeScale.value = c.debrisSize * g.particleSize * 7;
    this.debris.uniforms.uLifeScale.value = g.particleLifetime;
    this.debris.uniforms.uSpeedScale.value = g.particleSpeed;
    this.debris.uniforms.uOpacity.value = g.opacity;
  }

  /**
   * The wind-up: light pulled inward out of the air and swallowed by the charge. The motes the
   * column sheds later, thrown the other way: started on a shell around the hands, heading at
   * them, in small batches with headings of their own (one heading a frame reads as a stream).
   */
  private intakeFx(dt: number): void {
    const c = settings.beam;
    const g = settings.global;
    const charge = this.charge;
    const time = frame.uTime.value;

    let count = Math.round(this.intakeEmitter.tick(dt, c.intakeRate * (0.35 + charge)) * g.particleCount);
    if (count <= 0) return;

    this.handPoint(_target);
    _emit.radius = 0.12;
    _emit.speedVariance = 0.35;
    _emit.spread = 0.12;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.6;
    _emit.lifeVariance = 0.3;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;

    // The shell tightens as the charge fills, so the intake closes in.
    const shell = c.intakeRadius * lerp(1, 0.45, charge);
    const per = Math.max(1, Math.round(count / 6));
    while (count > 0) {
      const theta = rand() * TAU;
      const phi = Math.acos(randRange(-1, 1));
      const s = Math.sin(phi);
      _dir.set(s * Math.cos(theta), Math.cos(phi) * 0.7, s * Math.sin(theta)).normalize();
      _pos.copy(_target).addScaledVector(_dir, shell * randRange(0.7, 1.15));

      _emit.position = _pos;
      _emit.direction = _dir.multiplyScalar(-1);
      _emit.speed = c.intakeSpeed;
      _emit.life = (shell / Math.max(0.5, c.intakeSpeed)) * 1.5;
      this.motes.emit(Math.min(per, count), _emit);
      count -= per;
    }
  }

  /** The release: the charge lets go and the column is thrown out of it. */
  private releaseFx(): void {
    const c = settings.beam;
    const g = settings.global;

    this.handPoint(_pos);

    // A pressure shell, not a fireball: nothing burns here, the air is shoved out of the way.
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.muzzleSize * 0.2,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.4,
      intensity: c.muzzleIntensity,
      opacity: 0.9,
      fresnel: 2.0,
      displace: 0.35,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstC),
    });

    // The same shove across the floor at the caster's feet.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, this.origin, { radius: c.muzzleSize * 2.2 * g.explosionIntensity, life: 0.5, width: 0.06, intensity: 0.9, colorA: getColor(c.colorShockA), colorB: getColor(c.colorShockB) });

    _emit.position = _pos;
    _emit.radius = 0.22;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.sparkSpeed * 1.8;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.2;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(70 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.ctx.shake.add(c.impactShake * 0.45 * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.7 * g.explosionIntensity;
  }

  /**
   * What the column sheds along its length.
   * @param scale 0 to 1: thinned out as the beam collapses
   */
  private columnFx(dt: number, scale: number): void {
    const c = settings.beam;
    const g = settings.global;
    const time = frame.uTime.value;
    // Only the drawn part of the column throws anything.
    const reach = this.phase === AbilityPhase.TRAVEL ? Math.max(0.02, this.u) : 1;

    let sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * scale) * g.particleCount);
    if (sparkCount > 0) {
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.35;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.15;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      const per = Math.ceil(sparkCount / Math.min(sparkCount, SPARK_BATCHES));
      while (sparkCount > 0) {
        const s = randRange(0.04, 1) * reach;
        const radius = this.beamRadius(s);
        this.radialAt(rand() * TAU, _radial);
        this.axisPoint(s, _pos).addScaledVector(_radial, radius * randRange(0.8, 1.25));

        _emit.position = _pos;
        _emit.radius = radius * 0.3;
        // Thrown off the surface, then dragged downrange by the flow: pressure, where a
        // bolt's sparks fall.
        _emit.direction = _dir.copy(_radial).addScaledVector(this.direction, c.sparkForward).normalize();
        this.sparks.emit(Math.min(per, sparkCount), _emit);
        sparkCount -= per;
      }
    }

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      const s = rand() * reach;
      this.axisPoint(s, _pos);
      _emit.position = _pos;
      _emit.radius = this.beamRadius(s) * 2.2;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.5).setY(0.7).normalize();
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale) * g.particleCount);
    if (smokeCount > 0) {
      // Steam comes off the floor, not the column, blown out sideways from under it.
      const s = rand() * reach;
      this.pointAt(s, _pos).setY(0.12);
      this.radialAt(randRange(0, TAU), _radial);
      _radial.setY(Math.abs(_radial.y) * 0.35);

      _emit.position = _pos;
      _emit.radius = c.scorchRadius * 1.6;
      _emit.direction = _dir.copy(_radial).normalize();
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.55;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }

    const debrisCount = Math.round(this.debrisEmitter.tick(dt, c.debrisRate * scale) * g.particleCount);
    if (debrisCount > 0) {
      this.pointAt(rand() * reach, _pos).setY(0.06);
      _emit.position = _pos;
      _emit.radius = c.scorchRadius * 1.4;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.35).setY(1).normalize();
      _emit.speed = c.debrisSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.8;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.debrisLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = time;
      this.debris.emit(debrisCount, _emit);
    }
  }

  /** Burns laid on the floor as the leading edge passes over it. */
  private groundFx(): void {
    const c = settings.beam;
    const step = 1 / Math.max(0.05, c.scorchRate);

    while (this.front - this.burnDistance >= step) {
      this.burnDistance += step;
      const s = saturate(this.burnDistance / this.length);
      this.pointAt(s, _pos);
      // Off the axis, so the line doesn't read as a row of stamps.
      const wander = this.beamRadius(s) * 0.5;
      _pos.x += this.side.x * randRange(-wander, wander);
      _pos.z += this.side.z * randRange(-wander, wander);

      this.ctx.decals.spawn(DecalType.SCORCH, _pos, { radius: c.scorchRadius * randRange(0.8, 1.3), life: c.scorchLife, intensity: c.scorchIntensity, colorA: getColor(c.colorScorch), colorB: getColor(c.colorEmber), height: 0.015 });
    }
  }

  /**
   * What the far end does while the beam stands on it: an impact that keeps happening. Sparks
   * thrown back up the beam, pressure shells shed off the burning point, dust and shock rings
   * pushed out across the floor.
   * @param scale 0 to 1: thinned out as the beam collapses
   */
  private burnFx(dt: number, scale: number): void {
    const c = settings.beam;
    const g = settings.global;
    const time = frame.uTime.value;

    this.impactPoint(_pos);
    this.pointAt(1, _target);

    const splash = Math.round(this.splashEmitter.tick(dt, c.splashRate * scale) * g.particleCount);
    if (splash > 0) {
      _emit.position = _pos;
      _emit.radius = this.beamRadius(1) * 0.7;
      // Back up the line and upward: the wash off something being drilled, not an explosion
      // leaving it.
      _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.65).setY(0.75).normalize();
      _emit.speed = c.sparkSpeed * 1.4;
      _emit.speedVariance = 0.9;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.18;
      _emit.sizeVariance = 0.8;
      _emit.life = c.sparkLifetime * 1.2;
      _emit.lifeVariance = 0.6;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.sparks.emit(splash, _emit);
    }

    if (this.pulseEmitter.tick(dt, c.pulseRate * scale) > 0) {
      this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
        radius: c.pulseSize * 0.25,
        endRadius: c.pulseSize * g.explosionIntensity,
        life: 0.45,
        intensity: c.pulseIntensity,
        opacity: 0.8,
        fresnel: 2.2,
        displace: 0.3,
        squash: 0.85,
        colorA: getColor(c.colorBurstA),
        colorB: getColor(c.colorBurstC),
      });
      this.lightBoost = Math.max(this.lightBoost, c.lightIntensity * 0.2 * g.explosionIntensity);
    }

    if (this.dustEmitter.tick(dt, c.dustRate * scale) > 0) {
      this.ctx.decals.spawn(DecalType.DUSTRING, _target, { radius: c.dustRadius * randRange(0.75, 1.15), life: c.dustLife, intensity: 0.7, colorA: getColor(c.colorDustA), colorB: getColor(c.colorDustB), height: 0.02 });
    }

    if (this.shockEmitter.tick(dt, c.shockRate * scale) > 0) {
      this.ctx.decals.spawn(DecalType.SHOCKWAVE, _target, { radius: c.shockRadius * 0.55 * g.explosionIntensity, life: 0.45, width: 0.04, intensity: 0.8, colorA: getColor(c.colorShockA), colorB: getColor(c.colorShockB) });
    }
  }

  onTravel(dt: number): void {
    const c = settings.beam;
    const g = settings.global;

    this.syncUniforms(dt, 1, 1);

    if (this.age < c.charge) {
      // Still winding up: the light is at the caster, not down the empty line.
      this.handPoint(this.position);
      this.intakeFx(dt);
      this.ctx.shake.rumble(c.chargeShake * this.charge * g.cameraShake, dt);
      return;
    }

    if (!this.fired) {
      this.fired = true;
      this.releaseFx();
    }

    // The light rides the leading edge, not the floor under it.
    this.axisPoint(this.u, this.position);
    this.columnFx(dt, 1);
    this.groundFx();
    this.ctx.shake.rumble(c.rumble * g.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.beam;
    const g = settings.global;
    const time = frame.uTime.value;

    this.impactPoint(_pos);
    this.pointAt(1, _target);

    // The shell of compressed air where it grounded out.
    this.ctx.bursts.spawn(BurstMode.STORM, _pos, {
      radius: c.burstSize * 0.18,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.75,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.8,
      displace: 0.5,
      squash: 0.85,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that snaps outward across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _target, { radius: c.shockRadius * g.explosionIntensity, life: 0.65, width: 0.05, intensity: 1.0, colorA: getColor(c.colorShockA), colorB: getColor(c.colorShockB) });

    // A wide scorch under the burning point.
    this.ctx.decals.spawn(DecalType.SCORCH, _target, { radius: c.scorchRadius * 3.2, life: c.scorchLife * 1.4, intensity: c.scorchIntensity * 1.4, colorA: getColor(c.colorScorch), colorB: getColor(c.colorEmber), height: 0.015 });
    this.ctx.decals.spawn(DecalType.DUSTRING, _target, { radius: c.dustRadius * 1.8, life: c.dustLife * 1.6, intensity: 0.85, colorA: getColor(c.colorDustA), colorB: getColor(c.colorDustB), height: 0.02 });

    // Sparks and chips blown out of the strike.
    _emit.position = _pos;
    _emit.radius = 0.35;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.35).setY(0.85).normalize();
    _emit.speed = c.sparkSpeed * 2.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.24;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime * 1.6;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.burstSparks * g.particleCount), _emit);

    _emit.position = _target;
    _emit.radius = c.scorchRadius * 2.2;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.debrisSpeed * 1.9;
    _emit.spread = 0.85;
    _emit.size = 0.14;
    _emit.life = c.debrisLifetime * 1.3;
    _emit.spin = 11;
    this.debris.emit(Math.round(c.burstDebris * g.particleCount), _emit);

    _emit.speed = c.smokeSpeed * 2.4;
    _emit.spread = 1.0;
    _emit.size = 1.4;
    _emit.life = c.smokeLifetime * 1.2;
    _emit.spin = 0.5;
    this.smoke.emit(Math.round(55 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.beam;
    const g = settings.global;

    // `t` runs 0 to 1 while the beam burns, then 1 to 2 while it collapses.
    let fade = 1;
    let widthFade = 1;
    if (t > 1) {
      const k = saturate(t - 1);
      // Brightness hangs on and then goes; the width pinches early: the column snaps back to a
      // thread and blinks out.
      fade = 1 - Easing.inCubic(k);
      widthFade = Math.max(0.04, 1 - Easing.outCubic(k) * 0.94);
    }
    this.syncUniforms(dt, fade, widthFade);

    // The light stays on the burning point once the front has arrived.
    this.axisPoint(1, this.position);

    const scale = t <= 1 ? 1 : fade * 0.5;
    this.columnFx(dt, scale * 0.85);
    this.burnFx(dt, scale);
    if (t <= 1) this.ctx.shake.rumble(c.burnShake * g.cameraShake, dt);
  }

  onDestroy(): void {
    this.ctx.lights.release(this.muzzleLight);
    this.muzzleLight = null;
    this.coilCount = 1;
    this.ringCount = 1;
    this.coilGeometry.instanceCount = 1;
    this.ringGeometry.instanceCount = 1;
    for (const { shape } of this.passes) {
      shape.u.uFade.value = 0;
      shape.u.uCharge.value = 0;
    }
  }
}
