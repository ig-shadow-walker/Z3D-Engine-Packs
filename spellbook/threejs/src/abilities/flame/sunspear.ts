// Sunspear: a white-fire javelin is thrown on an arc and the air behind it bends: a heat
// DistortionField rides the spear, so the floor and whatever stands behind the flight path warp
// as it goes past. On landing the spear is gone and a sun disc opens flat on the floor with
// corona filaments licking off its rim: a hard flash, then a long slow bloom-out over `discFade`.
//
// The wake is one emitter with two jobs: in flight it rides the spear, on landing it walks
// (over `discWakeSettle`) out to the disc's width and stays, so the floor keeps boiling round
// the sun. The javelin's clock is the cast's own front, so it lands on the frame the impact
// fires. The corona is placed against the radius the disc worked out this frame.
//
// A cast keeps one seed and the moment of landing.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { createCrystalGeometry } from "../../geometry";
import { sunspearShape, syncSunspear } from "../../materials/sunspear";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { DistortionFacing, DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { FilamentPaths, filamentLook } from "../../vfx/filament_paths";
import { FlightMode, Projectile, Stagger, projectileParams } from "../../vfx/projectile";
import { Shell, ShellMode, type ShellState } from "../../vfx/shell";

/** Samples along one corona filament. */
const CORONA_SAMPLES = 48;
/** The most corona filaments across both roles. */
const CORONA_CAPACITY = 48;

/** The crowd of short arcs travelling round the rim. */
const ROLE_FLARE = 0;
/** The handful of long ones going the other way. */
const ROLE_LICK = 1;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _axis = new THREE.Vector3();
const _heading = new THREE.Vector3();
const _turn = new THREE.Quaternion();
const _aligned = new THREE.Quaternion();

/** Filled every frame and handed to the modules. */
const _flight = projectileParams();
const _warp: DistortionParams = {};
const _look = filamentLook();
const _state: ShellState & { origin: THREE.Vector3; axis: THREE.Vector3; side: THREE.Vector3 } = {
  origin: new THREE.Vector3(),
  axis: new THREE.Vector3(0, 1, 0),
  side: new THREE.Vector3(1, 0, 0),
  span: 1,
  t: 0,
  fade: 1,
  seed: 0,
};

export default class Sunspear extends Ability {
  /** The javelin: one body, one trail. */
  private spear!: Projectile;
  /** The bent air: it rides the spear, then stands over the disc. */
  private wake!: DistortionField;
  /** The sun on the floor. */
  private disc!: Shell;
  /** The corona: two roles. */
  private corona!: FilamentPaths;
  /** White fire shed off the shaft, and thrown out of the landing. */
  private embers!: ParticleSystem;
  /** Haze off the scorched disc. */
  private smoke!: ParticleSystem;
  /** What drifts up out of the disc while it blooms out. */
  private motes!: ParticleSystem;
  private emberEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;
  /** Rolled per cast, so two throws don't draw the same corona. */
  private seed = 0;
  /** The moment the spear landed (the cast's age then). */
  private impactAt = 0;

  createShaders(): void {
    this.spear = new Projectile(this, {
      geometry: () => this.buildSpear(),
      shapeKey: () => this.shapeKey(),
      shape: sunspearShape,
      capacity: 1,
      trail: true,
      trailNodes: 32,
      trailAdditive: true,
      renderOrder: 12,
      castShadow: false,
      name: "Sunspear",
    });

    // Upright, not a full billboard: heat rises whatever the camera does.
    this.wake = new DistortionField({ mode: DistortionMode.HEAT, facing: DistortionFacing.UPRIGHT, name: "sunspear.wake" });
    this.group.add(this.wake.object3D);
    this.shapes.push(...this.wake.shapes);

    this.disc = new Shell({ mode: ShellMode.SUNDISC, prefix: "disc", segments: 128, renderOrder: 14 });
    this.disc.visible = false;
    this.group.add(this.disc.group);
    this.shapes.push(...this.disc.shapes);

    this.corona = new FilamentPaths(this.group, { samples: CORONA_SAMPLES, capacity: CORONA_CAPACITY, renderOrder: 13 });
    this.corona.visible = false;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.embers = particles.get("sunspear.embers", { capacity: 4000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.embers.uniforms.uDrag.value = 1.5;
    this.embers.uniforms.uEndSize.value = 0.2;
    this.embers.uniforms.uSizeIn.value = 0.02;
    this.embers.uniforms.uFadeIn.value = 0.03;
    this.embers.uniforms.uFadeOut.value = 0.4;

    // Not additive, so it hides what is behind it.
    this.smoke = particles.get("sunspear.smoke", { capacity: 1600, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.smoke.uniforms.uDrag.value = 1.7;
    this.smoke.uniforms.uEndSize.value = 3.2;
    this.smoke.uniforms.uSizeIn.value = 0.12;
    this.smoke.uniforms.uFadeIn.value = 0.18;
    this.smoke.uniforms.uFadeOut.value = 0.32;

    this.motes = particles.get("sunspear.motes", { capacity: 1800, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.5;
    this.motes.uniforms.uEndSize.value = 0.18;
    this.motes.uniforms.uSizeIn.value = 0.06;
    this.motes.uniforms.uFadeIn.value = 0.09;
    this.motes.uniforms.uFadeOut.value = 0.42;

    this.emberEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
  }

  /** The javelin in unit space: a tapered faceted prism slid down half a unit and doubled in
   * height, so the butt is at y = -1 and the point at +1, about the middle the Projectile
   * scales and aligns from. */
  private buildSpear(): THREE.BufferGeometry {
    const c = settings.sunspear;
    const geometry = createCrystalGeometry({
      seed: 3.1,
      sides: clamp(Math.round(c.spearSides), 3, 9),
      taper: c.spearTaper,
      roughness: c.spearRough,
      bend: c.spearBend,
    });
    geometry.translate(0, -0.5, 0);
    geometry.scale(1, 2, 1);
    return geometry;
  }

  /** Everything `buildSpear` reads: a change rebuilds the spear. */
  private shapeKey(): string {
    const c = settings.sunspear;
    return `${Math.round(c.spearSides)}|${c.spearTaper}|${c.spearRough}|${c.spearBend}`;
  }

  get instanceCount(): number {
    return this.spear.count + this.corona.liveCount;
  }

  /** The disc holds at full brightness. */
  get impactDuration(): number {
    return Math.max(0.1, settings.sunspear.discHold * settings.global.lifetime);
  }

  /** Then the long slow bloom-out. */
  get fadeDuration(): number {
    return Math.max(0.1, settings.sunspear.discFade);
  }

  /** The spear's clock: the cast's own front while it is in the air, so it lands on the beat.
   * Afterwards it runs on in units of `wakeBurn` seconds, which pulls the trail's tail up to
   * its head. */
  private spearClock(): number {
    const c = settings.sunspear;
    if (this.phase === AbilityPhase.TRAVEL) return this.u * Math.max(0.05, c.spearFlight);
    const since = this.age - this.impactAt;
    return Math.max(0.05, c.spearFlight) * (1 + since / Math.max(0.05, c.wakeBurn));
  }

  /** 0..1 through the disc's whole life: what the Shell expands against. */
  private discLife(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    const total = this.impactDuration + this.fadeDuration;
    return saturate((this.age - this.impactAt) / Math.max(0.05, total));
  }

  /** Where the spear lands, and where the sun opens. */
  private impactPoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  onSpawn(): void {
    this.emberEmitter.reset();
    this.smokeEmitter.reset();
    this.moteEmitter.reset();
    this.spear.reset();
    this.corona.clear();

    this.seed = rand() * 100;
    this.impactAt = 0;
    this.spear.roll(this.seed);

    this.disc.visible = false;
    this.corona.visible = false;
    this.wake.visible = true;

    this.syncSpear();
    this.syncWake(0);
    this.syncParticles();
    this.muzzleFx();
  }

  /** Flies the javelin again against the live settings. */
  private syncSpear(): void {
    const c = settings.sunspear;
    const g = settings.global;
    const p = _flight;

    p.mode = FlightMode.ARC;
    p.stagger = Stagger.NONE;
    p.count = 1;
    p.radius = c.spearRadius;
    p.sizeJitter = 0;
    p.stretch = c.spearStretch;
    p.align = c.spearAlign;
    p.spin = c.spearSpin * g.randomness;
    p.flash = c.spearFlash;

    p.handForward = c.handForward;
    p.handSide = c.handSide;
    p.handHeight = c.handHeight;
    // The spear is scaled about its middle, so the landing point is its centre: lifting it by
    // about its own half-length puts the point on the floor.
    p.landHeight = c.landHeight;
    p.landInZone = false;
    p.spreadSide = 0;
    p.spreadForward = 0;

    p.pathCurve = c.arcCurve;
    p.apex = c.arcApex;
    p.apexCurve = c.arcApexCurve;
    p.weaveSide = 0;
    p.weaveUp = 0;

    // Not seconds: the clock handed to `update()` is the cast's own front (see `spearClock`).
    p.flightTime = Math.max(0.05, c.spearFlight);
    p.speedJitter = 0;
    p.lead = 0;
    p.window = 0;
    p.linger = 0;
    p.sink = 0;

    p.trailSpan = c.wakeSpan * Math.max(0.05, c.spearFlight);
    p.trailBurn = Math.max(0.05, c.spearFlight);
    p.trailWidth = c.wakeTrailWidth;
    p.trailTaper = c.wakeTrailTaper;
    p.trailLift = c.wakeTrailLift;
    p.trailOpacity = c.wakeTrailOpacity * g.opacity;
    p.trailGlow = c.wakeTrailGlow * g.glow;
    p.trailCore = c.wakeTrailCore;
    p.trailHeadBias = c.wakeTrailHeadBias;
    p.trailNoise = c.wakeTrailNoise * g.noiseStrength;
    p.trailNoiseScale = c.wakeTrailNoiseScale * g.noiseFrequency;
    p.trailNoiseSpeed = c.wakeTrailNoiseSpeed * g.noiseSpeed;
    p.trailSoftFade = c.wakeTrailSoftFade;

    this.spear.setBasis(this.origin, this.direction, this.side, this.length);
    this.spear.setTrailColors(c.colorWakeA, c.colorWakeB, c.colorWakeC, c.colorWakeD);
    const clock = this.spearClock();
    this.spear.update(clock, p);

    // The spear itself goes out the instant it lands; what is left is the disc.
    syncSunspear(this.spear.shape!, this.phase === AbilityPhase.TRAVEL ? 1 : 0, this.bodyAxis(clock, _axis));
  }

  /** The javelin's long axis in the world this frame: its +Y turned the way the Projectile turned
   * it (the tumble, laid along the heading by `align`). The shader needs it to lean the normals as
   * the reference's instance matrix does. */
  private bodyAxis(clock: number, out: THREE.Vector3): THREE.Vector3 {
    const p = _flight;
    const d = this.spear.dice[0];
    // One body, no launch delay and no speed jitter: the clock is the seconds since it left.
    const flight = Math.max(0.02, p.flightTime);
    _turn.setFromAxisAngle(d.axis, p.spin * d.spin * Math.max(0, clock));
    const align = saturate(p.align);
    if (align > 0) {
      this.spear.headingAt(0, Math.min(clock / flight, 1), _heading);
      _aligned.setFromUnitVectors(_up, _heading);
      _turn.slerp(_aligned, align);
    }
    return out.set(0, 1, 0).applyQuaternion(_turn);
  }

  /** The wake. `settle`: 0 while it rides the spear, 1 once it stands over the disc. */
  private syncWake(settle: number): void {
    const c = settings.sunspear;
    const p = _warp;
    const k = saturate(settle);

    if (k < 1) {
      // On the spear: where the body was drawn this frame, which on a lofted arc is not the
      // flat cast line.
      this.spear.slotPosition(0, _pos);
    } else {
      this.impactPoint(_pos);
    }
    if (k > 0) {
      this.impactPoint(_centre);
      _pos.lerp(_centre, k);
    }
    // A heat column stands on its base, so the anchor goes under the spear and the column
    // stands up through it.
    this.wake.setAnchorXYZ(_pos.x, Math.max(0, _pos.y - c.wakeHeight * 0.5), _pos.z);

    p.width = lerp(c.wakeWidth, c.discWakeWidth, k);
    p.height = lerp(c.wakeHeight, c.discWakeHeight, k);
    // The wake cools behind the spear.
    const cooled = 1 - c.wakeFall * (this.phase === AbilityPhase.TRAVEL ? this.u : 1);
    p.strength = lerp(c.wakeStrength * cooled, c.discWakeStrength, k);
    p.opacity = c.wakeOpacity;
    p.seed = this.seed;
    p.frequency = c.wakeFrequency * settings.global.noiseFrequency;
    p.speed = c.wakeSpeed * settings.global.noiseSpeed;
    p.sourceBias = c.wakeSourceBias;
    p.spread = c.wakeSpread;
    p.vertical = c.wakeVertical;
    p.flicker = c.wakeFlicker;
    p.depthReject = c.wakeDepthReject;
    p.depthFade = c.wakeDepthFade;
    p.perspective = c.wakePerspective;
    p.perspectiveRef = c.wakePerspectiveRef;

    this.wake.update(p);
  }

  /** The disc and the corona standing on its rim. `fade`: 1 while it holds, falling to 0
   * through the bloom-out. */
  private syncDisc(fade: number): void {
    const c = settings.sunspear;

    this.impactPoint(_centre);
    _state.origin.copy(_centre);
    _state.axis.set(0, 1, 0);
    _state.side.copy(this.side);
    _state.span = this.length;
    _state.t = this.discLife();
    _state.fade = fade;
    _state.seed = this.seed;
    this.disc.sync(c, _state, settings.global);

    // The corona, placed against the radius the disc worked out.
    const radius = Math.max(0.05, this.disc.radius);
    _centre.y = c.discLift;

    const flare = this.corona.role(ROLE_FLARE);
    flare.count = Math.round(c.flareCount) * (fade > 0.001 ? 1 : 0);
    flare
      .rim(_centre, _up, radius * c.flareRadius, c.flareSpan, c.flareSpeed, c.flareLift, c.flareJitter, c.flareHug, 0)
      // A kink free to go down buries half of every filament that runs flat.
      .style(1, 1, 1, 0.3)
      .ends(1, 1, 1, 1)
      .draw(2, 0.12, 0.0, 0.6);

    const lick = this.corona.role(ROLE_LICK);
    lick.count = Math.round(c.lickCount) * (fade > 0.001 ? 1 : 0);
    lick
      .rim(_centre, _up, radius * c.lickRadius, c.lickSpan, c.lickSpeed, c.lickLift, c.lickJitter, c.lickHug, c.lickPhase)
      .style(1.4, 1.5, 0.85, 0.45)
      .ends(1, 1, 1, 1)
      .draw(2, 0.2, 0.0, 1.1);

    this.syncCoronaLook(fade);
  }

  /** The look both corona roles are drawn with. */
  private syncCoronaLook(fade: number): void {
    const c = settings.sunspear;
    const g = settings.global;
    const look = _look;

    look.width = c.flareWidth;
    look.glowWidth = c.flareGlowWidth;
    look.glowOpacity = c.flareGlowOpacity;
    look.jitter = c.flareKink;
    look.jitterScale = c.flareKinkScale;
    look.octaves = c.flareOctaves;
    look.jitterFalloff = c.flareKinkFalloff;
    look.crawl = c.flareCrawl;
    look.pinch = c.flarePinch;
    look.restrike = c.flareRestrike;
    look.flicker = c.flareFlicker;
    look.flickerSpeed = c.flareFlickerSpeed;
    look.strandFlash = c.flareStrandFlash;
    look.coreSharp = c.flareCoreSharp;
    look.glowFalloff = c.flareFalloff;
    look.softFade = c.flareSoftFade;
    look.opacity = c.flareOpacity;
    look.glow = c.flareGlow;
    look.colorCore = c.colorFlareCore;
    look.colorInner = c.colorFlareInner;
    look.colorOuter = c.colorFlareOuter;
    look.colorHalo = c.colorFlareHalo;

    look.randomness = g.randomness;
    look.noiseStrength = g.noiseStrength;
    look.noiseFrequency = g.noiseFrequency;
    look.noiseSpeed = g.noiseSpeed;
    look.opacityScale = g.opacity;
    look.glowScale = g.glow;

    // The roles above have to be filled first, every frame: `sync` reads the counts from them.
    this.corona.sync(look, fade, this.seed);
  }

  /** The three particle systems. */
  private syncParticles(): void {
    const c = settings.sunspear;
    const g = settings.global;

    this.embers.setGradient(getColor(c.colorEmberA), getColor(c.colorEmberB), getColor(c.colorEmberC), getColor(c.colorEmberD));
    this.embers.uniforms.uGravity.value.set(0, c.emberGravity, 0);
    this.embers.uniforms.uSizeScale.value = c.emberSize * g.particleSize * 7;
    this.embers.uniforms.uLifeScale.value = c.emberLifetime * 0.5 * g.particleLifetime;
    this.embers.uniforms.uSpeedScale.value = g.particleSpeed;
    this.embers.uniforms.uOpacity.value = g.opacity;
    this.embers.uniforms.uGlow.value = c.spearGlow * 0.4 * g.glow;
    this.embers.uniforms.uStretch.value = c.emberStretch;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = c.moteSpeed * g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 1.2 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;
  }

  /** The flash at the hand as the javelin leaves it. */
  private muzzleFx(): void {
    const c = settings.sunspear;
    const g = settings.global;

    _pos.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    _pos.y = c.handHeight;

    _emit.position = _pos;
    _emit.radius = 0.2;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.emberSpeed * 1.4;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.emberSize * 1.2;
    _emit.sizeVariance = 0.7;
    _emit.life = c.emberLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.embers.emit(Math.round(50 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
  }

  /** White fire coming off the shaft in flight. */
  private flightFx(dt: number): void {
    const c = settings.sunspear;
    const g = settings.global;
    const count = Math.round(this.emberEmitter.tick(dt, c.emberRate) * g.particleCount);
    if (count <= 0) return;

    this.spear.slotPosition(0, _pos);
    _emit.position = _pos;
    // Along the shaft's half-length, so a longer spear sheds along more of the air it passes.
    _emit.radius = c.spearRadius * c.spearStretch * 0.6;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.6).setY(0.5).normalize();
    _emit.speed = c.emberSpeed;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.emberSize;
    _emit.sizeVariance = 0.7;
    _emit.life = c.emberLifetime;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.embers.emit(count, _emit);
  }

  /** Smoke and motes off the standing disc. */
  private discFx(dt: number, scale: number): void {
    const c = settings.sunspear;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = Math.max(0.05, this.disc.radius);

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale) * g.particleCount);
    if (smokeCount > 0) {
      this.impactPoint(_pos);
      _pos.y = 0.2;
      _emit.position = _pos;
      _emit.radius = radius * 0.9;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 1.0;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      this.impactPoint(_pos);
      _pos.y = 0.12;
      _emit.position = _pos;
      // Off the rim, not the face.
      _emit.radius = radius * 0.95;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.85;
      _emit.size = c.moteSize;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }
  }

  onTravel(dt: number): void {
    this.syncParticles();
    this.syncSpear();
    this.syncWake(0);
    this.flightFx(dt);

    // The light rides the javelin, not the floor under it.
    this.spear.slotPosition(0, this.position);

    this.ctx.shake.rumble(settings.sunspear.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.sunspear;
    const g = settings.global;
    const time = frame.uTime.value;

    this.impactAt = this.age;
    this.disc.visible = true;
    this.corona.visible = true;

    this.impactPoint(_pos);
    _pos.y = 0.45;

    // The shell of white fire.
    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.8,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.6,
      displace: 0.55,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // Embers thrown out of it.
    _emit.position = _pos;
    _emit.radius = 0.4;
    const x = randRange(-0.3, 0.3);
    const z = randRange(-0.3, 0.3);
    _emit.direction = _dir.set(x, 1, z).normalize();
    _emit.speed = c.emberSpeed * 2.4;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.emberSize * 1.4;
    _emit.sizeVariance = 0.8;
    _emit.life = c.emberLifetime * 1.6;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.embers.emit(Math.round(c.emberBurst * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.6 * g.explosionIntensity;
  }

  /** `t` runs 0..1 while the disc holds, then 1..2 through the bloom-out, which stays bright
   * and then is suddenly gone. */
  onFade(dt: number, t: number): void {
    const c = settings.sunspear;
    const fade = t <= 1 ? 1 : 1 - Easing.outQuint(saturate(t - 1));

    this.syncParticles();
    this.syncSpear();
    this.syncDisc(fade);

    // The emitter walks off the spear and onto the disc over `discWakeSettle`.
    const settle = saturate((this.age - this.impactAt) / Math.max(0.02, c.discWakeSettle));
    this.syncWake(settle);

    this.discFx(dt, fade);

    this.impactPoint(this.position);
    this.position.y = 0.5;
  }

  onDestroy(): void {
    this.spear.reset();
    this.corona.clear();
    this.corona.visible = false;
    this.disc.visible = false;
    this.wake.visible = false;
  }

  dispose(): void {
    this.spear.dispose();
    this.corona.dispose();
    this.disc.dispose();
    this.wake.dispose();
    super.dispose();
  }
}
