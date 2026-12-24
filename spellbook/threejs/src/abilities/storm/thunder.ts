// Storm Lance: a bolt thrown from the hand along the aimed line. A strike front races out and a
// bundle of lightning filaments is drawn behind it; the bundle holds, guttering and striking
// again, then blows out. Sparks come off it the whole way, the floor under it takes a branching
// burn and a scorch, and the far end gets a shell of ionised air.
//
// The whole path is in the shader: a cast keeps one number, its seed, and every metre, radian
// and second comes from the settings each frame.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createBoltRibbonGeometry } from "../../geometry";
import { BoltPass, lightningShape, syncLightning, type BoltState } from "../../materials/lightning";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import type { Shape } from "../../wesl";

/** The most filaments a bolt. */
const MAX_STRANDS = 24;
/** Samples along one filament: how fine a kink can be. */
const NODES = 72;
/** How many points along the bolt one frame's sparks are split between. */
const SPARK_BATCHES = 6;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _target = new THREE.Vector3();

export default class Thunder extends Ability {
  private geometry!: THREE.InstancedBufferGeometry;
  /** The halo, then the core: two passes over the same filaments. */
  private bolts: { shape: Shape; pass: number }[] = [];
  /** Rolled a cast, so no two bolts draw the same shape. */
  private seed = 0;
  private strandCount = 1;
  /** Metres of the front's travel already paid out in ground burns. */
  private burnDistance = 0;
  private readonly state: BoltState = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 0, fade: 1, seed: 0, strands: 1 };
  private sparks!: ParticleSystem;
  private motes!: ParticleSystem;
  private smoke!: ParticleSystem;
  private debris!: ParticleSystem;
  private sparkEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  private debrisEmitter!: RateEmitter;

  createShaders(): void {
    this.geometry = createBoltRibbonGeometry(NODES, MAX_STRANDS);
    [BoltPass.GLOW, BoltPass.CORE].forEach((pass, index) => {
      const shape = this.shape(lightningShape(this.geometry, pass));
      shape.mesh.frustumCulled = false;
      // The halo first, so the core adds on top of it.
      shape.mesh.renderOrder = 11 + index * 2;
      this.bolts.push({ shape, pass });
    });
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Sparks: streaks stretched along their velocity, under gravity.
    this.sparks = particles.get("thunder.sparks", { capacity: 4000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.4;
    this.sparks.uniforms.uEndSize.value = 0.25;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    // The slow ionised motes that hang in the air around the bolt.
    this.motes = particles.get("thunder.motes", { capacity: 2400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.6;
    this.motes.uniforms.uEndSize.value = 0.15;
    this.motes.uniforms.uSizeIn.value = 0.06;
    this.motes.uniforms.uFadeIn.value = 0.08;
    this.motes.uniforms.uFadeOut.value = 0.4;

    // Haze off the scorched floor: not added light, so it hides what's behind it.
    this.smoke = particles.get("thunder.smoke", { capacity: 2000, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.smoke.uniforms.uDrag.value = 1.8;
    this.smoke.uniforms.uEndSize.value = 3.0;
    this.smoke.uniforms.uSizeIn.value = 0.12;
    this.smoke.uniforms.uFadeIn.value = 0.16;
    this.smoke.uniforms.uFadeOut.value = 0.3;

    // Chips blown off the floor under the strike.
    this.debris = particles.get("thunder.debris", { capacity: 1600, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.debris.uniforms.uDrag.value = 0.25;
    this.debris.uniforms.uEndSize.value = 0.8;
    this.debris.uniforms.uFadeOut.value = 0.7;

    this.sparkEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
    this.debrisEmitter = new RateEmitter();
  }

  /** Two passes over the same filaments. */
  get instanceCount(): number {
    return this.strandCount * this.bolts.length;
  }

  /** The bolt holds after it lands, then blows out. */
  get impactDuration(): number {
    return Math.max(0.05, settings.thunder.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.thunder.fadeTime);
  }

  /** Lightning gutters: a hard stutter, on the clock the bolt's own flicker runs on. */
  lightShimmer(): number {
    const c = settings.thunder;
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const noise = Math.abs(Math.sin(step * 127.1) * 43758.5453) % 1;
    return 1 - saturate(c.lightFlicker) * noise;
  }

  /** Where the bolt leaves the caster: a hand, not the floor the cast is aimed along. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.thunder;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** Where it lands. */
  private impactPoint(out: THREE.Vector3): THREE.Vector3 {
    this.pointAt(1, out);
    out.y = settings.thunder.endHeight;
    return out;
  }

  /** A point on the bolt's axis at `s` along it (0 to 1): the shader's first stage, so what's
   * spawned here sits on the bolt that's drawn. */
  private axisPoint(s: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.thunder;
    const t = saturate(s);
    out.copy(this.origin).addScaledVector(this.direction, lerp(c.handForward, this.length, t)).addScaledVector(this.side, c.handSide * (1 - t));
    out.y = lerp(c.handHeight, c.endHeight, t) + c.sag * Math.sin(t * Math.PI);
    return out;
  }

  /** Half the bundle's width at `s`, in metres: how far sparks may be thrown. */
  private bundleRadius(s: number): number {
    const c = settings.thunder;
    return lerp(c.spreadNear, c.spread, Math.pow(saturate(s), Math.max(0.01, c.spreadCurve)));
  }

  onSpawn(): void {
    this.sparkEmitter.reset();
    this.moteEmitter.reset();
    this.smokeEmitter.reset();
    this.debrisEmitter.reset();
    this.burnDistance = 0;
    // The one thing a cast keeps.
    this.seed = rand() * 100;

    this.syncUniforms(1);
    this.muzzleFx();
  }

  /**
   * The settings and the cast's state into both passes of the bolt and the particle systems.
   * @param fade 1 while the bolt is lit, falling to 0 as it blows out
   */
  private syncUniforms(fade: number): void {
    const c = settings.thunder;
    const g = settings.global;
    const state = this.state;

    this.handPoint(state.origin);
    this.impactPoint(state.target);
    state.side.copy(this.side);
    state.progress = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    state.fade = fade;
    state.seed = this.seed;

    this.strandCount = Math.max(1, Math.min(MAX_STRANDS, Math.round(c.strands)));
    state.strands = this.strandCount;
    this.geometry.instanceCount = this.strandCount;

    for (const { shape, pass } of this.bolts) syncLightning(shape, pass, state);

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
    this.motes.uniforms.uGlow.value = 0.9 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.35 * g.turbulence;

    this.debris.setGradient(getColor(c.colorDebrisA), getColor(c.colorDebrisB), getColor(c.colorDebrisC), getColor(c.colorDebrisD));
    this.debris.uniforms.uGravity.value.set(0, c.debrisGravity, 0);
    this.debris.uniforms.uSizeScale.value = c.debrisSize * g.particleSize * 7;
    this.debris.uniforms.uLifeScale.value = g.particleLifetime;
    this.debris.uniforms.uSpeedScale.value = g.particleSpeed;
    this.debris.uniforms.uOpacity.value = g.opacity;
  }

  /** The flash at the caster's hand as the bolt leaves it. */
  private muzzleFx(): void {
    const c = settings.thunder;
    const g = settings.global;

    this.handPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.STORM, _pos, {
      radius: c.muzzleSize * 0.2,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.3,
      intensity: c.muzzleIntensity,
      opacity: 0.9,
      fresnel: 1.5,
      displace: 0.5,
      colorA: getColor(c.colorMuzzleA),
      colorB: getColor(c.colorMuzzleB),
      colorC: getColor(c.colorMuzzleC),
    });

    _emit.position = _pos;
    _emit.radius = 0.18;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.sparkSpeed * 1.5;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.85;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.2;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(40 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.8 * g.explosionIntensity;
  }

  /**
   * Sparks, motes, smoke and debris shed along the bolt.
   * @param scale 0 to 1: thinned once the bolt is only holding
   */
  private boltFx(dt: number, scale: number): void {
    const c = settings.thunder;
    const g = settings.global;
    const time = frame.uTime.value;
    // Only the drawn part of the bolt throws anything.
    const reach = this.phase === AbilityPhase.TRAVEL ? Math.max(0.02, this.u) : 1;

    let sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * scale) * g.particleCount);
    if (sparkCount > 0) {
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.45).setY(0.55).normalize();
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.16;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      // The frame's sparks are spread over several points along the bolt: one origin makes
      // every batch a starburst.
      const batches = Math.min(sparkCount, SPARK_BATCHES);
      const per = Math.ceil(sparkCount / batches);
      while (sparkCount > 0) {
        const s = randRange(0.05, 1) * reach;
        this.axisPoint(s, _pos);
        _emit.position = _pos;
        _emit.radius = this.bundleRadius(s) * 1.1 + 0.05;
        this.sparks.emit(Math.min(per, sparkCount), _emit);
        sparkCount -= per;
      }
    }

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      const s = rand() * reach;
      this.axisPoint(s, _pos);
      _emit.position = _pos;
      _emit.radius = this.bundleRadius(s) * 1.6 + 0.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.08;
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
      // Smoke comes off the floor, not the bolt: it's the scorch burning.
      this.pointAt(rand() * reach, _pos).setY(0.15);
      _emit.position = _pos;
      _emit.radius = c.scorchRadius * 2.5;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.8;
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
      _emit.radius = c.scorchRadius * 1.8;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.3).setY(1).normalize();
      _emit.speed = c.debrisSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.8;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.debrisLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 8;
      _emit.tint = null;
      _emit.time = time;
      this.debris.emit(debrisCount, _emit);
    }
  }

  /** Burns laid on the floor as the strike front passes over it. */
  private groundFx(): void {
    const c = settings.thunder;
    const step = 1 / Math.max(0.05, c.arcRate);

    while (this.front - this.burnDistance >= step) {
      this.burnDistance += step;
      const s = saturate(this.burnDistance / this.length);
      this.pointAt(s, _pos);
      // Off the axis, so the marks don't read as a dotted line.
      const wander = this.bundleRadius(s) * 0.8;
      _pos.x += this.side.x * randRange(-wander, wander);
      _pos.z += this.side.z * randRange(-wander, wander);

      this.ctx.decals.spawn(DecalType.ARC, _pos, { radius: c.arcRadius * randRange(0.7, 1.2), life: c.arcLife, width: c.arcBranches, intensity: c.arcIntensity, colorA: getColor(c.colorEmber), colorB: getColor(c.colorArc) });
      this.ctx.decals.spawn(DecalType.SCORCH, _pos, { radius: c.scorchRadius * randRange(0.7, 1.3), life: c.scorchLife, intensity: c.scorchIntensity, colorA: getColor(c.colorScorch), colorB: getColor(c.colorEmber), height: 0.015 });
    }
  }

  onTravel(dt: number): void {
    this.syncUniforms(1);
    // The light rides the bolt's tip, not the floor under it.
    this.axisPoint(this.u, this.position);
    this.boltFx(dt, 1);
    this.groundFx();
    this.ctx.shake.rumble(settings.thunder.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.thunder;
    const g = settings.global;
    const time = frame.uTime.value;

    this.impactPoint(_pos);

    // The shell of ionised air.
    this.ctx.bursts.spawn(BurstMode.STORM, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.7,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.6,
      displace: 0.6,
      squash: 0.8,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that snaps outward across the floor.
    this.pointAt(1, _target);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _target, { radius: c.shockRadius * g.explosionIntensity, life: 0.6, width: 0.05, intensity: 1.0, colorA: getColor(c.colorShockA), colorB: getColor(c.colorShockB) });

    // A wide burn where it grounded out.
    this.ctx.decals.spawn(DecalType.ARC, _target, { radius: c.arcRadius * 2.4, life: c.arcLife * 1.6, width: c.arcBranches, intensity: c.arcIntensity, colorA: getColor(c.colorEmber), colorB: getColor(c.colorArc) });
    this.ctx.decals.spawn(DecalType.SCORCH, _target, { radius: c.scorchRadius * 2.6, life: c.scorchLife * 1.4, intensity: c.scorchIntensity * 1.3, colorA: getColor(c.colorScorch), colorB: getColor(c.colorEmber), height: 0.015 });

    // Sparks and chips blown out of the strike.
    _emit.position = _pos;
    _emit.radius = 0.3;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.5).setY(0.7).normalize();
    _emit.speed = c.sparkSpeed * 2.2;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.22;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime * 1.5;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.burstSparks * g.particleCount), _emit);

    _emit.position = _target;
    _emit.radius = c.scorchRadius * 2;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.debrisSpeed * 1.8;
    _emit.spread = 0.85;
    _emit.size = 0.14;
    _emit.life = c.debrisLifetime * 1.3;
    _emit.spin = 10;
    this.debris.emit(Math.round(c.burstDebris * g.particleCount), _emit);

    _emit.speed = c.smokeSpeed * 2.2;
    _emit.spread = 1.0;
    _emit.size = 1.5;
    _emit.life = c.smokeLifetime * 1.3;
    _emit.spin = 0.5;
    this.smoke.emit(Math.round(45 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.5 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // `t` runs 0 to 1 while the bolt holds, then 1 to 2 while it blows out: it hangs on and
    // then goes.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.syncUniforms(fade);

    // The light stays at the impact point once the front has arrived.
    this.axisPoint(1, this.position);

    // Thinned as it dies, but it keeps throwing sparks until it lets go.
    this.boltFx(dt, fade * (t <= 1 ? 0.6 : 0.35));
  }

  onDestroy(): void {
    this.strandCount = 1;
    this.geometry.instanceCount = 1;
    for (const { shape } of this.bolts) shape.u.uFade.value = 0;
  }
}
