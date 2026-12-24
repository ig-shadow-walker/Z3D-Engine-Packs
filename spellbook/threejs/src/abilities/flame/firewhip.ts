// Ashen Lash: a burning lash thrown along the aimed line in four beats: it winds up (a loop forms
// in the leather at the handle), it goes, it cracks, then it falls and burns out, dropping embers
// along its own curve and shedding ash.
//
// The crack is an event in the geometry, not a timer: the WHIP tube's travelling loop hauls the
// tip back and lets it go, and the frame its tip breaks the wave speed the tube reports
// `crack.fired`; the spell polls it straight after every sync and fires the shock ring there. A
// cast captures a seed, the crack's time and its place as fractions of the cast's length.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { Shell, ShellMode, type ShellState } from "../../vfx/shell";
import { Tube, TubePath, type TubeState } from "../../vfx/tube";

/** Samples along the lash: the loop is a tight lobe, and fewer nodes facet its shoulders. */
const LASH_NODES = 128;
/** Facets round the barrel. */
const LASH_SIDES = 14;
/** Points along the lash one frame's embers are split between. */
const EMBER_BATCHES = 5;

const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _rel = new THREE.Vector3();
const _emit = {} as Emit;

export default class Firewhip extends Ability {
  private lash!: Tube;
  private ring!: Shell;
  private embers!: ParticleSystem;
  private ash!: ParticleSystem;
  private smoke!: ParticleSystem;
  private emberEmitter!: RateEmitter;
  private ashEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  private scorchEmitter!: RateEmitter;
  /** Re-rolled per cast so two lashes do not kink identically. */
  private seed = 0;
  /** Seconds since spawn at which the crack fired; < 0 for "not yet". */
  private crackAt = -1;
  /** Where it fired, as fractions of `length` in the cast's own frame. */
  private crackAlong = 0;
  private crackSide = 0;
  private crackLift = 0;
  /** `crack.speed / waveSpeed`: unitless, and how hard everything hits. */
  private crackPower = 1;
  /** How far the lash has fallen, 0..1. Rewritten every frame. */
  private fall = 0;
  private state = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 0, fade: 1, widthFade: 1, seed: 0, time: 0 } satisfies TubeState;
  private ringState = { origin: new THREE.Vector3(), axis: new THREE.Vector3(0, 0, 1), side: new THREE.Vector3(1, 0, 0), span: 1, t: 0, fade: 1, seed: 0 } satisfies ShellState;

  createShaders(): void {
    // Halo, sheath and core.
    this.lash = new Tube({ path: TubePath.WHIP, prefix: "lash", nodes: LASH_NODES, sides: LASH_SIDES, renderOrder: 11 });
    this.group.add(this.lash.group);
    this.shapes.push(...this.lash.shapes);
    this.lash.visible = false;

    // The shock ring: a PRESSURE shell squashed along its axis is a lens standing across the
    // whip, in the air.
    this.ring = new Shell({ mode: ShellMode.PRESSURE, prefix: "crack", nodes: 28, sides: 44, renderOrder: 14 });
    this.ring.visible = false;
    this.group.add(this.ring.group);
    this.shapes.push(...this.ring.shapes);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Embers: slow, big streaks under a light gravity.
    this.embers = particles.get("firewhip.embers", { capacity: 2600, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.3 });
    this.embers.uniforms.uDrag.value = 1.1;
    this.embers.uniforms.uEndSize.value = 0.15;
    this.embers.uniforms.uSizeIn.value = 0.05;
    this.embers.uniforms.uFadeIn.value = 0.06;
    this.embers.uniforms.uFadeOut.value = 0.5;

    // Ash flakes: lit, darker than what is behind them.
    this.ash = particles.get("firewhip.ash", { capacity: 1800, shape: ParticleShape.LEAF, additive: false, lit: true, curl: true, softFade: 0.35 });
    this.ash.uniforms.uDrag.value = 2.2;
    this.ash.uniforms.uEndSize.value = 0.9;
    this.ash.uniforms.uSizeIn.value = 0.1;
    this.ash.uniforms.uFadeIn.value = 0.12;
    this.ash.uniforms.uFadeOut.value = 0.45;

    // Thin haze off the burn.
    this.smoke = particles.get("firewhip.smoke", { capacity: 1400, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.smoke.uniforms.uDrag.value = 1.7;
    this.smoke.uniforms.uEndSize.value = 3.2;
    this.smoke.uniforms.uSizeIn.value = 0.14;
    this.smoke.uniforms.uFadeIn.value = 0.2;
    this.smoke.uniforms.uFadeOut.value = 0.35;

    this.emberEmitter = new RateEmitter();
    this.ashEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
    this.scorchEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.lash.drawCalls + (this.ring.visible ? this.ring.drawCalls : 0);
  }

  /** The lash hangs at full extension; the crack lands inside this beat. */
  get impactDuration(): number {
    return Math.max(0.05, settings.firewhip.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.firewhip.fadeTime);
  }

  /** Firelight on two clocks: a slow breath and a quantised stutter. */
  lightShimmer(): number {
    const c = settings.firewhip;
    const depth = saturate(c.lightFlicker);
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const stutter = Math.abs(Math.sin(step * 91.7) * 43758.5453) % 1;
    const breath = 0.5 - 0.5 * Math.cos(this.age * 6.1);
    return 1 - depth * (0.65 * stutter + 0.35 * breath);
  }

  /** The handle: a whip comes out of a hand, not off the floor. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.firewhip;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** The far end of the lash, which comes down as it falls. */
  private endPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.firewhip;
    this.pointAt(1, out);
    out.y = lerp(c.tipHeight, c.fallHeight, this.fall);
    return out;
  }

  /** How far the lash has come down, 0..1, measured from the crack (the phase is only a floor
   * under it, so a whip too slack to crack still comes down). */
  private fallAmount(phaseT: number): number {
    const c = settings.firewhip;
    let k = 0;
    if (this.crackAt >= 0) k = saturate((this.age - this.crackAt) / Math.max(0.05, c.fallTime));
    if (phaseT > 1) k = Math.max(k, saturate(phaseT - 1));
    return Math.pow(k, Math.max(0.05, c.fallCurve));
  }

  /** How much of the lash exists, 0..1: during the wind-up only the loop near the hand; after
   * release the front, never below the wind-up's reach. */
  private progress(): number {
    const c = settings.firewhip;
    const wind = Math.max(0, c.windUp);
    if (this.phase !== AbilityPhase.TRAVEL) return 1;
    if (this.age < wind) return saturate(c.windUpReach * Easing.outQuad(saturate(this.age / Math.max(0.01, wind))));
    return Math.max(this.u, saturate(c.windUpReach));
  }

  /** Where the crack happened, rebuilt from the captured fractions against the live cast. */
  private crackPoint(out: THREE.Vector3): THREE.Vector3 {
    out.copy(this.origin).addScaledVector(this.direction, this.crackAlong * this.length).addScaledVector(this.side, this.crackSide * this.length);
    out.y = this.crackLift * this.length;
    return out;
  }

  /** Holds the front at the hand while the loop forms; the ease off the standstill is keyed off
   * the release. */
  advance(dt: number): boolean {
    const c = this.config;
    const wind = Math.max(0, c.windUp);
    if (this.age < wind) {
      this.front = 0;
      this.u = 0;
      this.pointAt(0, this.position);
      return false;
    }

    const speed = c.speed * settings.global.speed;
    const since = this.age - wind;
    this.front += speed * Easing.outQuad(saturate(since / 0.06)) * dt;

    const previousU = this.u;
    this.u = saturate(this.front / this.length);
    this.pointAt(this.u, this.position);
    return this.u >= 1 && previousU < 1;
  }

  onSpawn(): void {
    this.emberEmitter.reset();
    this.ashEmitter.reset();
    this.smokeEmitter.reset();
    this.scorchEmitter.reset();

    this.seed = rand() * 100;
    this.crackAt = -1;
    this.crackAlong = 1;
    this.crackSide = 0;
    this.crackLift = 0;
    this.crackPower = 1;
    this.fall = 0;
    this.ring.visible = false;
    this.lash.visible = true;

    // One sync first, so the tube's crack detector is disarmed at wave phase zero.
    this.syncLash(1, 1, 0);
    this.muzzleFx();
  }

  /** The live settings and the cast into the lash, and the crack polled on the very next line. */
  private syncLash(fade: number, widthFade: number, phaseT: number): void {
    const c = settings.firewhip;
    const state = this.state;

    this.fall = this.fallAmount(phaseT);

    this.handPoint(state.origin);
    this.endPoint(state.target);
    state.side.copy(this.side);
    state.progress = this.progress();
    state.fade = fade;
    state.widthFade = widthFade;
    state.seed = this.seed;
    // Seconds since the lash was released: the clock the loop runs on.
    state.time = Math.max(0, this.age - Math.max(0, c.windUp));

    this.lash.sync(c, state);

    // THE POLL. One cast, one crack.
    if (this.lash.crack.fired && this.crackAt < 0) this.fireCrack();

    this.syncRing();
    this.syncParticleLook();
  }

  /** The shock ring, standing at the crack for `crackLife` seconds. */
  private syncRing(): void {
    const c = settings.firewhip;
    if (this.crackAt < 0) {
      this.ring.visible = false;
      return;
    }
    const t = (this.age - this.crackAt) / Math.max(0.02, c.crackLife);
    if (t > 1) {
      this.ring.visible = false;
      return;
    }

    // Across the lash: its axis is the heading.
    const state = this.ringState;
    this.crackPoint(state.origin);
    state.axis.copy(this.direction);
    state.side.copy(this.side);
    state.span = this.length;
    state.t = saturate(t);
    state.fade = (1 - saturate(t)) * Math.min(1.8, this.crackPower);
    state.seed = this.seed;

    this.ring.visible = true;
    this.ring.sync(c, state);
  }

  /** The three particle systems, re-resolved every frame. */
  private syncParticleLook(): void {
    const c = settings.firewhip;
    const g = settings.global;

    this.embers.setGradient(getColor(c.colorEmberA), getColor(c.colorEmberB), getColor(c.colorEmberC), getColor(c.colorEmberD));
    this.embers.uniforms.uGravity.value.set(0, c.emberGravity, 0);
    this.embers.uniforms.uSizeScale.value = c.emberSize * g.particleSize * 7;
    this.embers.uniforms.uLifeScale.value = c.emberLifetime * 0.5 * g.particleLifetime;
    this.embers.uniforms.uSpeedScale.value = g.particleSpeed;
    this.embers.uniforms.uOpacity.value = g.opacity;
    this.embers.uniforms.uGlow.value = 1.4 * g.glow;
    this.embers.uniforms.uStretch.value = c.emberStretch;
    this.embers.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.ash.setGradient(getColor(c.colorAshA), getColor(c.colorAshB), getColor(c.colorAshC), getColor(c.colorAshD));
    this.ash.uniforms.uGravity.value.set(0, c.ashGravity, 0);
    this.ash.uniforms.uSizeScale.value = c.ashSize * g.particleSize * 7;
    this.ash.uniforms.uLifeScale.value = c.ashLifetime * 0.5 * g.particleLifetime;
    this.ash.uniforms.uSpeedScale.value = g.particleSpeed;
    this.ash.uniforms.uOpacity.value = g.opacity;
    this.ash.uniforms.uTurbulence.value = c.ashTurbulence * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.4 * g.turbulence;
  }

  /** The flare at the handle as the lash goes. */
  private muzzleFx(): void {
    const c = settings.firewhip;
    const g = settings.global;

    this.handPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.muzzleSize * 0.25,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.35,
      intensity: c.muzzleIntensity,
      opacity: 0.85,
      fresnel: 1.3,
      displace: 0.7,
      colorA: getColor(c.colorMuzzleA),
      colorB: getColor(c.colorMuzzleB),
      colorC: getColor(c.colorMuzzleC),
    });

    _emit.position = _pos;
    _emit.radius = 0.16;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.6).setY(0.5).normalize();
    _emit.speed = c.emberSpeed * 2.2;
    _emit.speedVariance = 0.8;
    _emit.spread = c.emberSpread;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.2;
    _emit.sizeVariance = 0.7;
    _emit.life = c.emberLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.embers.emit(Math.round(c.releaseSparks * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  /** The crack, on the frame the tip broke the wave speed, where the tube says it did. */
  private fireCrack(): void {
    const c = settings.firewhip;
    const g = settings.global;
    const crack = this.lash.crack;

    // Capture: a timestamp, three fractions and a unitless ratio.
    const inv = 1 / Math.max(this.length, 0.01);
    _rel.subVectors(crack.point, this.origin);
    this.crackAlong = _rel.dot(this.direction) * inv;
    this.crackSide = _rel.dot(this.side) * inv;
    this.crackLift = crack.point.y * inv;
    this.crackPower = this.lash.waveSpeed > 0 ? crack.speed / this.lash.waveSpeed : 1;
    this.crackAt = this.age;

    const power = Math.min(3, this.crackPower);
    this.crackPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.crackBurstSize * 0.2,
      endRadius: c.crackBurstSize * power * g.explosionIntensity,
      life: 0.45,
      intensity: c.crackBurstIntensity,
      opacity: 0.9,
      fresnel: 1.5,
      displace: 0.8,
      colorA: getColor(c.colorCrackBurstA),
      colorB: getColor(c.colorCrackBurstB),
      colorC: getColor(c.colorCrackBurstC),
    });

    const time = frame.uTime.value;
    _emit.position = _pos;
    _emit.radius = 0.2;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.35).setY(0.6).normalize();
    _emit.speed = c.emberSpeed * 3.4 * power;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.22;
    _emit.sizeVariance = 0.8;
    _emit.life = c.emberLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.embers.emit(Math.round(c.crackSparks * g.particleCount), _emit);

    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.ashSpeed * 2.6 * power;
    _emit.spread = 1.0;
    _emit.size = 0.16;
    _emit.life = c.ashLifetime;
    _emit.spin = c.ashSpin;
    this.ash.emit(Math.round(c.crackAshBurst * g.particleCount), _emit);

    this.ctx.shake.add(c.crackShake * power * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorCrackFlash), c.crackFlash * power * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * c.crackLight * power * g.explosionIntensity;
  }

  /** Embers, ash and smoke shed along the lash, placed on the tube's own curve. `scale`: 0..1,
   * thinned as the lash dies. */
  private lashFx(dt: number, scale: number): void {
    const c = settings.firewhip;
    const g = settings.global;
    const time = frame.uTime.value;
    const reach = Math.max(0.05, this.progress());
    // Once it is down and burning, the embers pour rather than shed.
    const emberRate = lerp(c.emberRate, c.emberFallRate, this.fall) * scale;

    let emberCount = Math.round(this.emberEmitter.tick(dt, emberRate) * g.particleCount);
    if (emberCount > 0) {
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.emberSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = c.emberSpread;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.14;
      _emit.sizeVariance = 0.7;
      _emit.life = c.emberLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      const batches = Math.min(emberCount, EMBER_BATCHES);
      const per = Math.ceil(emberCount / batches);
      while (emberCount > 0) {
        const s = randRange(0.04, 1) * reach;
        this.lash.pointAt(s, _pos);
        _emit.position = _pos;
        _emit.radius = this.lash.radiusAt(s) * 1.6;
        this.embers.emit(Math.min(per, emberCount), _emit);
        emberCount -= per;
      }
    }

    const ashCount = Math.round(this.ashEmitter.tick(dt, c.ashRate * scale) * g.particleCount);
    if (ashCount > 0) {
      const s = rand() * reach;
      this.lash.pointAt(s, _pos);
      _emit.position = _pos;
      _emit.radius = this.lash.radiusAt(s) * 2.4;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.ashSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = c.ashSpread;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.8;
      _emit.life = c.ashLifetime;
      _emit.lifeVariance = 0.6;
      _emit.spin = c.ashSpin;
      _emit.tint = null;
      _emit.time = time;
      this.ash.emit(ashCount, _emit);
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale) * g.particleCount);
    if (smokeCount > 0) {
      const s = rand() * reach;
      this.lash.pointAt(s, _pos);
      _emit.position = _pos;
      _emit.radius = this.lash.radiusAt(s) * 3.5;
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
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }
  }

  /** Burn marks laid under the lash while it lies on the floor burning out. */
  private groundFx(dt: number): void {
    const c = settings.firewhip;
    if (this.fall <= 0.02) return;

    const marks = this.scorchEmitter.tick(dt, c.scorchRate * this.fall);
    for (let i = 0; i < marks; i++) {
      this.lash.pointAt(rand(), _pos);
      _pos.y = 0.015;
      this.ctx.decals.spawn(DecalType.SCORCH, _pos, {
        radius: c.scorchRadius * randRange(0.7, 1.35),
        life: c.scorchLife,
        intensity: c.scorchIntensity,
        colorA: getColor(c.colorScorch),
        colorB: getColor(c.colorScorchEmber),
        height: 0.015,
      });
    }
  }

  onTravel(dt: number): void {
    this.syncLash(1, 1, 0);

    // The light rides the tip of the lash.
    this.position.copy(this.lash.tipPoint);

    // Nothing sheds off a lash that is still coiled in the hand.
    const out = this.age < Math.max(0, settings.firewhip.windUp) ? 0.35 : 1;
    this.lashFx(dt, out);

    this.ctx.shake.rumble(settings.firewhip.rumble * settings.global.cameraShake, dt);
  }

  /** Full extension: a thump and a handful of embers, nothing to upstage the crack. */
  onImpact(): void {
    const c = settings.firewhip;
    const g = settings.global;

    this.lash.pointAt(1, _pos);

    _emit.position = _pos;
    _emit.radius = this.lash.radiusAt(1) * 2.5;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.5).setY(0.45).normalize();
    _emit.speed = c.emberSpeed * 2.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.18;
    _emit.sizeVariance = 0.8;
    _emit.life = c.emberLifetime * 1.2;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.embers.emit(Math.round(c.snapSparks * g.particleCount), _emit);

    this.ctx.shake.add(c.snapShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // `t` runs 0..1 while the lash hangs, then 1..2 while it burns out: brightness goes
    // cubically, the width collapses on a gentler curve to a thin burning thread.
    const dying = saturate(t - 1);
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(dying);
    const widthFade = lerp(1, 0.22, Easing.outQuad(dying));

    this.syncLash(fade, widthFade, t);
    this.position.copy(this.lash.tipPoint);

    this.lashFx(dt, fade * (t <= 1 ? 0.85 : 0.5));
    this.groundFx(dt);
  }

  onDestroy(): void {
    this.ring.visible = false;
    this.lash.visible = false;
    this.crackAt = -1;
    this.fall = 0;
  }

  dispose(): void {
    this.lash.dispose();
    this.ring.dispose();
    super.dispose();
  }
}
