// Thunderclap: a far cast read by its delay. The light and the pressure arrive at different
// times, so it is three beats and the middle one is empty:
//
//  1. `clapTime`: a hard white flash and a dome that is fully out within a tenth of a second and
//     then gone. No dust, no debris, no shake.
//  2. `gapTime`: nothing. The dome is not drawn, both refraction emitters are off, no emitter
//     ticks and the light drops to `gapGlow`.
//  3. `frontTime`: the pressure front arrives. `frontRings` shock fronts cross out to
//     `zoneRadius` through two refraction emitters, one facing the camera for the air and one
//     lying flat for the stone; the shake, the dust and the grit are all on this beat.
//
// The beats' ends are read from the settings every frame; a cast keeps one seed.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { DistortionFacing, DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { Shell, ShellMode, type ShellState } from "../../vfx/shell";

const TAU = Math.PI * 2;

/** How many points round the wavefront one frame's dust is split between: from one bearing the
 * ring of dust came out as a hose sweeping round the circle. */
const RING_BATCHES = 6;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _anchor = new THREE.Vector3();
const _air: DistortionParams = {};
const _floorParams: DistortionParams = {};

export default class Thunderclap extends Ability {
  /** Beat 1: the dome, and the knot that carries it downrange. */
  private dome!: Shell;
  /** Beat 3: the same wavefront written twice, in the air and in the floor. */
  private air!: DistortionField;
  private ground!: DistortionField;
  private seed = 0;
  private boomed = false;
  /** Metres of the front's travel already paid out in dust rings. */
  private frontDistance = 0;
  private state!: ShellState & { origin: THREE.Vector3; axis: THREE.Vector3; side: THREE.Vector3 };

  private dust!: ParticleSystem;
  private grit!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;

  createShaders(): void {
    this.dome = new Shell({ mode: ShellMode.DOME, prefix: "dome", nodes: 40, sides: 56 });
    this.group.add(this.dome.group);
    this.shapes.push(...this.dome.shapes);

    this.air = new DistortionField({ mode: DistortionMode.SHOCK, facing: DistortionFacing.BILLBOARD, renderOrder: 2, name: "thunderclap.air" });
    this.ground = new DistortionField({ mode: DistortionMode.SHOCK, facing: DistortionFacing.GROUND, renderOrder: 1, name: "thunderclap.floor" });
    this.group.add(this.air.object3D);
    this.group.add(this.ground.object3D);
    this.shapes.push(...this.air.shapes, ...this.ground.shapes);

    this.state = { origin: new THREE.Vector3(), axis: new THREE.Vector3(0, 1, 0), side: new THREE.Vector3(1, 0, 0), span: 0, t: 0, fade: 1, seed: 0 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Dust lifted by the front.
    this.dust = particles.get("thunderclap.dust", { capacity: 2200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.dust.uniforms.uDrag.value = 2.2;
    this.dust.uniforms.uEndSize.value = 3.4;
    this.dust.uniforms.uSizeIn.value = 0.1;
    this.dust.uniforms.uFadeIn.value = 0.12;
    this.dust.uniforms.uFadeOut.value = 0.35;

    // Chips of the floor.
    this.grit = particles.get("thunderclap.grit", { capacity: 1400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.3;
    this.grit.uniforms.uEndSize.value = 0.8;
    this.grit.uniforms.uFadeOut.value = 0.65;

    this.dustEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
  }

  private clapSpan(): number {
    return Math.max(0.01, settings.thunderclap.clapTime * settings.global.lifetime);
  }

  private gapSpan(): number {
    return Math.max(0, settings.thunderclap.gapTime * settings.global.lifetime);
  }

  private frontSpan(): number {
    return Math.max(0.02, settings.thunderclap.frontTime * settings.global.lifetime);
  }

  /** The three beats together. */
  get impactDuration(): number {
    return this.clapSpan() + this.gapSpan() + this.frontSpan();
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.thunderclap.fadeTime);
  }

  get instanceCount(): number {
    return this.dome.visible ? 1 : 0;
  }

  /** Seconds since the front landed, across the impact and the fade. */
  private clock(): number {
    if (this.phase === AbilityPhase.FADE) return this.impactDuration + this.fadeTime;
    return this.impactTime;
  }

  /** The light: the knot's on the way, full for the clap, `gapGlow` through the gap, then the
   * front's decay. */
  lightShimmer(): number {
    const c = settings.thunderclap;
    if (this.phase === AbilityPhase.TRAVEL) return saturate(c.knotFade);

    const local = this.clock();
    const clap = this.clapSpan();
    const boomAt = clap + this.gapSpan();
    const gap = saturate(c.gapGlow);

    if (local < clap) return 1;
    if (local < boomAt) return gap;
    const t3 = saturate((local - boomAt) / this.frontSpan());
    return gap + (1 - gap) * Math.pow(1 - t3, Math.max(0.05, c.frontDecay));
  }

  private impactPoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out);
  }

  /** The front's radius at `t3` of its beat, metres. */
  private wave(t3: number): number {
    const c = settings.thunderclap;
    const eased = 1 - Math.pow(1 - saturate(t3), Math.max(0.05, c.frontExpand));
    return Math.max(0.01, c.zoneRadius) * eased;
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.gritEmitter.reset();
    this.boomed = false;
    this.frontDistance = 0;
    this.seed = rand() * 100;

    this.dome.visible = true;
    this.air.visible = false;
    this.ground.visible = false;
    this.sync(0);
  }

  /** Feeds both refraction emitters and the particles. `t3`: 0..1 through the front's beat;
   * `amp`: how hard the front is still pushing. */
  private sync(t3: number, amp = 0): void {
    const c = settings.thunderclap;
    const g = settings.global;

    this.impactPoint(_anchor);
    const wave = this.wave(t3);
    const radius = Math.max(0.05, c.zoneRadius);

    // The front in the air.
    this.air.setAnchorXYZ(_anchor.x, radius * Math.max(0, c.airHeight) * 0.5, _anchor.z);
    _air.width = radius * Math.max(0.2, c.airSpan) * 2;
    _air.height = radius * Math.max(0.05, c.airHeight);
    _air.strength = c.airStrength * amp;
    _air.radius = radius;
    _air.window = c.airWindow;
    _air.maxOffset = c.airMaxOffset;
    _air.wave = wave;
    _air.thickness = c.airThickness;
    _air.compression = c.airCompression;
    _air.rarefaction = c.airRarefaction;
    _air.rings = c.frontRings;
    _air.ringGap = c.frontRingGap;
    _air.ringDecay = c.frontRingDecay;
    _air.depthReject = c.frontDepthReject;
    _air.depthFade = c.frontDepthFade;
    _air.perspective = c.airPerspective;
    _air.perspectiveRef = c.airPerspectiveRef;
    _air.seed = this.seed;
    this.air.update(_air);

    // And the same front in the floor.
    this.ground.setAnchorXYZ(_anchor.x, Math.max(0.002, c.floorHeight), _anchor.z);
    _floorParams.width = radius * Math.max(0.2, c.floorSpan) * 2;
    _floorParams.height = radius * Math.max(0.2, c.floorSpan) * 2;
    _floorParams.strength = c.floorStrength * amp;
    _floorParams.radius = radius;
    _floorParams.window = c.floorWindow;
    _floorParams.maxOffset = c.floorMaxOffset;
    _floorParams.wave = wave;
    _floorParams.thickness = c.floorThickness;
    _floorParams.compression = c.floorCompression;
    _floorParams.rarefaction = c.floorRarefaction;
    _floorParams.rings = c.frontRings;
    _floorParams.ringGap = c.frontRingGap;
    _floorParams.ringDecay = c.frontRingDecay;
    _floorParams.depthReject = c.frontDepthReject;
    _floorParams.depthFade = c.frontDepthFade;
    _floorParams.seed = this.seed + 11;
    this.ground.update(_floorParams);

    // The particle systems.
    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = c.gritLifetime * 0.5 * g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;
  }

  /** The dome, on the floor under `at`. `t`: 0..1 through the clap. */
  private syncDome(at: THREE.Vector3, t: number, fade: number): void {
    const state = this.state;
    state.origin.copy(at);
    state.origin.y = 0;
    state.axis.set(0, 1, 0);
    state.side.copy(this.side);
    state.t = saturate(t);
    state.fade = saturate(fade);
    state.seed = this.seed;
    this.dome.sync(settings.thunderclap, state, settings.global);
  }

  /** The boom, once: the ring on the floor, the dust and chips it lifts, the shake. */
  private boom(): void {
    const c = settings.thunderclap;
    const g = settings.global;
    const time = frame.uTime.value;

    this.frontDistance = 0;
    this.impactPoint(_anchor);

    // The ring it leaves on the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _anchor, {
      radius: Math.max(0.05, c.zoneRadius),
      life: c.shockLife,
      width: c.shockWidth,
      intensity: c.shockIntensity,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // The dust and the chips it lifts as it goes.
    _emit.position = _anchor;
    _emit.radius = Math.max(0.05, c.zoneRadius) * 0.2;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed * 1.4;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 1.1;
    _emit.sizeVariance = 0.6;
    _emit.life = c.dustLifetime;
    _emit.lifeVariance = 0.45;
    _emit.spin = 0.35;
    _emit.tint = null;
    _emit.time = time;
    this.dust.emit(Math.round(c.boomDust * g.particleCount), _emit);

    _emit.speed = c.gritSpeed * 1.6;
    _emit.size = 0.12;
    _emit.life = c.gritLifetime;
    _emit.spin = 9;
    this.grit.emit(Math.round(c.boomGrit * g.particleCount), _emit);

    this.ctx.shake.add(c.boomShake * g.explosionIntensity);
    this.ctx.flash.trigger(getColor(c.colorBoomFlash), c.boomFlash * g.explosionIntensity);
    this.lightBoost = c.boomLight * g.explosionIntensity;
  }

  /** What the front lifts as it crosses: dust and grit round the wavefront, and a dust ring on
   * the floor for every stretch it travels. */
  private frontFx(dt: number, wave: number, amp: number): void {
    const c = settings.thunderclap;
    const g = settings.global;
    const time = frame.uTime.value;

    this.impactPoint(_anchor);

    let dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * amp) * g.particleCount);
    if (dustCount > 0) {
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = saturate(c.dustSpread);
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.6;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;

      const batches = Math.min(dustCount, RING_BATCHES);
      const per = Math.ceil(dustCount / batches);
      while (dustCount > 0) {
        const bearing = rand() * TAU;
        this.ringPoint(bearing, wave, _pos, _dir);
        _pos.y = 0.12;
        _emit.position = _pos;
        _emit.radius = c.dustSize * 0.6;
        _dir.y = 0.45;
        _dir.normalize();
        _emit.direction = _dir;
        this.dust.emit(Math.min(per, dustCount), _emit);
        dustCount -= per;
      }
    }

    const gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate * amp) * g.particleCount);
    if (gritCount > 0) {
      const bearing = rand() * TAU;
      this.ringPoint(bearing, wave, _pos, _dir);
      _pos.y = 0.05;
      _emit.position = _pos;
      _emit.radius = c.ringRadius * 0.4;
      _dir.y = 1.1;
      _dir.normalize();
      _emit.direction = _dir;
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.7;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 8;
      _emit.tint = null;
      _emit.time = time;
      this.grit.emit(gritCount, _emit);
    }

    // Puffs paid out per metre of the front's travel, not per second.
    const step = 1 / Math.max(0.05, c.ringRate);
    let guard = 24;
    while (wave - this.frontDistance >= step && guard-- > 0) {
      this.frontDistance += step;
      const bearing = rand() * TAU;
      this.ringPoint(bearing, this.frontDistance, _pos, _dir);
      this.ctx.decals.spawn(DecalType.DUSTRING, _pos, {
        radius: c.ringRadius * randRange(0.7, 1.3),
        life: c.ringLife,
        intensity: c.ringIntensity,
        colorA: getColor(c.colorRingA),
        colorB: getColor(c.colorRingB),
      });
    }
  }

  /** A point on the wavefront at a bearing, and the way out from the centre there. */
  private ringPoint(bearing: number, radius: number, outPoint: THREE.Vector3, outNormal: THREE.Vector3): THREE.Vector3 {
    const cos = Math.cos(bearing);
    const sin = Math.sin(bearing);
    outNormal.copy(this.side).multiplyScalar(cos).addScaledVector(this.direction, sin);
    outPoint.copy(_anchor).addScaledVector(outNormal, radius);
    return outPoint;
  }

  onTravel(_dt: number): void {
    const c = settings.thunderclap;
    // The knot: the dome at its smallest, riding the front downrange.
    this.dome.visible = true;
    this.syncDome(this.position, 0, saturate(c.knotFade));
    this.sync(0, 0);
  }

  onImpact(): void {
    const c = settings.thunderclap;
    const g = settings.global;

    this.boomed = false;
    this.frontDistance = 0;

    // Beat 1: the light. No dust, no debris.
    this.ctx.flash.trigger(getColor(c.colorClapFlash), c.clapFlash * g.explosionIntensity);
    this.ctx.shake.add(c.clapShake * g.explosionIntensity);
    this.lightBoost = c.clapLight * g.explosionIntensity;
  }

  onFade(dt: number, _t: number): void {
    const c = settings.thunderclap;

    const local = this.clock();
    const clap = this.clapSpan();
    const boomAt = clap + this.gapSpan();
    const front = this.frontSpan();

    this.impactPoint(_anchor);
    this.position.copy(_anchor);
    this.position.y = Math.max(0.1, c.domeRadiusEnd * 0.35);

    // Beat 1: the dome is out and gone within the clap.
    const t1 = saturate(local / clap);
    const inClap = local <= clap;
    this.dome.visible = inClap;
    this.syncDome(_anchor, t1, inClap ? 1 - t1 * t1 * t1 : 0);

    // Beat 3, and the latch: tested against the live boundary, so it can re-arm.
    const t3 = saturate((local - boomAt) / front);
    if (local < boomAt) {
      this.boomed = false;
    } else if (!this.boomed) {
      this.boomed = true;
      this.boom();
    }

    const crossing = local >= boomAt && t3 < 1;
    const amp = crossing ? Math.pow(1 - t3, Math.max(0.05, c.frontDecay)) : 0;
    this.air.visible = crossing;
    this.ground.visible = crossing;
    this.sync(t3, amp);

    if (crossing) {
      this.frontFx(dt, this.wave(t3), amp);
      this.ctx.shake.rumble(c.frontRumble * amp, dt);
    }
  }

  onDestroy(): void {
    this.air.visible = false;
    this.ground.visible = false;
    this.dome.visible = false;
    this.boomed = false;
    this.frontDistance = 0;
  }

  dispose(): void {
    this.air.visible = false;
    this.ground.visible = false;
    this.dome.dispose();
    this.air.dispose();
    this.ground.dispose();
    super.dispose();
  }
}
