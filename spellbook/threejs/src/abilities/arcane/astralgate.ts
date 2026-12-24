// Astral Gate: a ring gate tears open in the air over the zone and obelisks of astral stone climb
// out of it (the reference's AstralgateAbility.js).
//
// The gate is a flat Portal disc at `gateHeight`, its plane's normal straight up. The obelisks are
// a growth field whose bases sit on that plane; every fragment of every body is tested against the
// plane in materials/astral_stone.wesl and what is still on the far side is discarded, with a hot
// lip where a body crosses it. A lens at the same anchor bends the air round the rim.
//
// The beats: the summoning front runs out; the aperture tears open over `openTime`; a front walks
// outward from the middle and the bodies come through in order over `pourTime`, each throwing grit
// and star-stuff as it breaks the plane; they hold, then sink back on `retractCurve` while the hole
// shuts on the slower `shutCurve`. A cast keeps one seed and one clock; every metre is worked out
// from the settings each frame.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createCrystalGeometry } from "../../geometry";
import { astralStoneMaterial, syncAstralStone } from "../../materials/astral_stone";
import { clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { DistortionFacing, DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { GrowthEmerge, GrowthField, GrowthLayout, growthParams } from "../../vfx/growth_field";
import { Portal, type PortalParams } from "../../vfx/portal";

const TAU = Math.PI * 2;

/** Distinct obelisk silhouettes. */
const BODY_VARIANTS = 3;

/** The most bodies a cast. `bodyCount` clamps here. */
const MAX_BODIES = 96;

const _growth = growthParams();
const _shape = { sides: 0, taper: 0, roughness: 0, bend: 0 };
const _gate: PortalParams = {};
const _lens: DistortionParams = {};
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hit = new THREE.Vector3();
const _normal = new THREE.Vector3(0, 1, 0);
const _axisY = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

export default class Astralgate extends Ability {
  private gate!: Portal;
  private bodies!: GrowthField;
  private lens!: DistortionField;
  private motes!: ParticleSystem;
  private grit!: ParticleSystem;
  private haze!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;
  private hazeEmitter!: RateEmitter;
  /** Rolled per cast: the tear, the starfield and the lens. */
  private seed = 0;
  /** Seconds since the summoning front landed. */
  private land = 0;
  /** One-way: the tear completes once. */
  private opened = false;
  private live = 1;
  /** The gate's anchor and normal, rewritten every frame. */
  private anchor = new THREE.Vector3();
  private planeNormal = new THREE.Vector3(0, 1, 0);

  createShaders(): void {
    // A real plane in the world, not billboarded and not writing depth.
    this.gate = new Portal({ renderOrder: 6, name: "AstralGate" });
    this.group.add(this.gate.object3D);
    this.shapes.push(...this.gate.shapes);

    this.readShape();
    this.bodies = new GrowthField(this.group, {
      geometry: (variant, shape) => createCrystalGeometry({ seed: 8.1 + variant * 27.3, sides: shape.sides, taper: shape.taper, roughness: shape.roughness, bend: shape.bend }),
      material: astralStoneMaterial(),
      shape: _shape,
      variants: BODY_VARIANTS,
      capacity: MAX_BODIES,
      renderOrder: 2,
    });
    this.bodies.onBreach = (_index, position, radius, height) => this.breachFx(position, radius, height);

    // LENS rather than SHOCK: this one doesn't travel, it sits.
    this.lens = new DistortionField({ mode: DistortionMode.LENS, facing: DistortionFacing.BILLBOARD, name: "AstralGate:lens" });
    this.group.add(this.lens.object3D);
    this.shapes.push(...this.lens.shapes);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Star-stuff coming up out of the hole: additive and curled.
    this.motes = particles.get("astralgate.motes", { capacity: 2600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.5;
    this.motes.uniforms.uEndSize.value = 0.16;
    this.motes.uniforms.uSizeIn.value = 0.07;
    this.motes.uniforms.uFadeIn.value = 0.1;
    this.motes.uniforms.uFadeOut.value = 0.4;

    // Chips shaken off a body as it comes through: lit rock, not additive.
    this.grit = particles.get("astralgate.grit", { capacity: 1600, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.3;
    this.grit.uniforms.uEndSize.value = 0.75;
    this.grit.uniforms.uFadeOut.value = 0.65;

    // Cold haze spilling off the underside.
    this.haze = particles.get("astralgate.haze", { capacity: 1600, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.haze.uniforms.uDrag.value = 2.1;
    this.haze.uniforms.uEndSize.value = 2.8;
    this.haze.uniforms.uSizeIn.value = 0.14;
    this.haze.uniforms.uFadeIn.value = 0.2;
    this.haze.uniforms.uFadeOut.value = 0.32;

    this.moteEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
    this.hazeEmitter = new RateEmitter();
  }

  /** A beat's length in seconds, under the global lifetime knob. */
  private span(seconds: number): number {
    return Math.max(0.01, seconds * settings.global.lifetime);
  }

  /** The tear, the pour and the hold. */
  get impactDuration(): number {
    const c = settings.astralgate;
    return this.span(c.openTime) + this.span(c.pourTime) + this.span(c.holdTime);
  }

  /** The withdrawal: the bodies sink back and the hole shuts. */
  get fadeDuration(): number {
    return Math.max(0.05, settings.astralgate.fadeTime);
  }

  get instanceCount(): number {
    return this.live;
  }

  /** A gate breathes. */
  lightShimmer(): number {
    const c = settings.astralgate;
    return 1 - saturate(c.lightPulse) * 0.5 * (1 - Math.cos(this.age * c.lightPulseSpeed));
  }

  /** The zone's footprint, metres. */
  get radius(): number {
    return Math.max(0.2, settings.astralgate.zoneRadius);
  }

  /** The aperture's radius, metres. The growth field reads this too: nothing may come out of a
   * hole it doesn't fit through. */
  get apertureRadius(): number {
    return Math.max(0.1, this.radius * settings.astralgate.gateSpan);
  }

  /** Where the gate hangs: over the far end of the aimed line. */
  private anchorPoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(settings.astralgate.gateHeight);
  }

  /** 0..1: how far the aperture has torn open. */
  private openAmount(): number {
    return saturate(this.land / this.span(settings.astralgate.openTime));
  }

  /** 0..1: how far the pour front has crossed the aperture. */
  private pourAmount(): number {
    const c = settings.astralgate;
    return saturate((this.land - this.span(c.openTime)) / this.span(c.pourTime));
  }

  /** The obelisk silhouette, into module scratch. */
  private readShape(): typeof _shape {
    const c = settings.astralgate;
    _shape.sides = clamp(Math.round(c.bodySides), 3, 8);
    _shape.taper = c.bodyTaper;
    _shape.roughness = c.bodyRough;
    _shape.bend = c.bodyBend;
    return _shape;
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.gritEmitter.reset();
    this.hazeEmitter.reset();
    this.land = 0;
    this.opened = false;
    this.seed = rand() * 100;

    const c = settings.astralgate;
    this.bodies.clear();
    this.bodies.plant(Math.min(MAX_BODIES, Math.round(c.bodyCount)), c.bodyCluster);

    this.sync(1, 0);
    this.castFx();
  }

  /** The live settings and the cast's state into the gate, the bodies, the lens and the three
   * particle systems. `fade`: 1 while the gate stands, down to 0 as it shuts; `retract`: 0..1, how
   * far the bodies have sunk back through. */
  private sync(fade: number, retract: number): void {
    const c = settings.astralgate;
    const g = settings.global;

    const travelling = this.phase === AbilityPhase.TRAVEL;
    const aperture = this.apertureRadius;
    this.anchorPoint(this.anchor);
    const open = travelling ? 0 : this.openAmount();
    const pour = travelling ? 0 : this.pourAmount();

    // The plane: the portal's placement and the stone's clip take it from here. The portal builds
    // its normal as along × up, so with the side as along, up is normal × side.
    this.planeNormal.copy(_up);
    _normal.copy(this.planeNormal);
    _axisY.crossVectors(_normal, this.side).normalize();
    if (_axisY.lengthSq() < 1e-8) _axisY.copy(this.direction);
    this.gate.setPlacement(this.anchor, this.side, _axisY);
    syncAstralStone(this.bodies.u, this.anchor, this.planeNormal);

    // The aperture. It shuts on `shutCurve`, slower than the withdrawal, so the hole doesn't close
    // on something still half in it.
    const p = _gate;
    p.radiusX = aperture;
    p.radiusY = aperture;
    p.margin = c.gateMargin;
    p.open = fade >= 1 ? open : open * (1 - Math.pow(1 - fade, Math.max(0.05, c.shutCurve)));
    p.seam = c.tearSeam;
    p.tearJag = c.tearJag;
    p.tearScale = c.tearScale;
    p.tearCrawl = c.tearCrawl;
    p.edgeSoft = c.edgeSoft;
    p.seed = this.seed;
    p.opacity = c.gateOpacity * g.opacity;

    p.rim = c.rim;
    p.rimGlow = c.rimGlow * g.glow;
    p.core = c.core;
    p.coreGlow = c.coreGlow * g.glow;
    p.throat = c.throat;
    p.throatGlow = c.throatGlow * g.glow;
    p.crackCount = c.crackCount;
    p.crackWidth = c.crackWidth;
    p.crackLength = c.crackLength;
    p.crackGlow = c.crackGlow * g.glow;

    p.parallax = c.parallax;
    p.swirl = c.swirl;
    p.interiorFade = c.interiorFade;

    p.starSize = c.starSize;
    p.starTwinkle = c.starTwinkle;
    p.starGain = c.starGain;
    p.starScaleA = c.starScaleA;
    p.starScaleB = c.starScaleB;
    p.starScaleC = c.starScaleC;
    p.starDepthA = c.starDepthA;
    p.starDepthB = c.starDepthB;
    p.starDepthC = c.starDepthC;
    p.starDriftA = c.starDriftA;
    p.starDriftB = c.starDriftB;
    p.starDriftC = c.starDriftC;
    p.nebulaScale = c.nebulaScale;
    p.nebulaSpeed = c.nebulaSpeed;
    p.nebulaGain = c.nebulaGain;
    p.nebulaDepth = c.nebulaDepth;

    p.colorVoid = c.colorVoid;
    p.colorRim = c.colorGateRim;
    p.colorCore = c.colorGateCore;
    p.colorCrack = c.colorGateCrack;
    p.colorThroat = c.colorGateThroat;
    p.colorStarA = c.colorStarA;
    p.colorStarB = c.colorStarB;
    p.colorStarC = c.colorStarC;
    p.colorNebulaA = c.colorNebulaA;
    p.colorNebulaB = c.colorNebulaB;
    this.gate.update(p);
    this.gate.visible = p.open! > 0.002;

    // What comes through. PUSH, not SCALE: the clip only has something to say about a body moving
    // through the plane. The field's footprint is the aperture's.
    this.bodies.syncGeometry(this.readShape());

    const f = _growth;
    f.layout = GrowthLayout.ZONE;
    f.emerge = GrowthEmerge.PUSH;
    f.origin = this.origin;
    f.direction = this.direction;
    f.side = this.side;
    f.length = this.length;
    f.centre = this.anchor;
    f.radius = aperture;
    f.innerRadius = aperture * saturate(c.bodyInner);
    f.radialCurve = c.bodyRadialCurve;
    f.radialJitter = c.bodyRadialJitter;
    f.angleJitter = c.bodyAngleJitter;
    f.clusterRadius = -1;

    f.heightNear = c.bodyHeightNear;
    f.height = c.bodyHeight;
    f.heightCurve = c.bodyHeightCurve;
    f.heightJitter = c.bodyHeightJitter;
    f.crown = c.bodyCrown;
    f.crownPower = c.bodyCrownPower;
    f.peak = c.bodyPeak;
    f.peakWidth = c.bodyPeakWidth;
    f.rubble = c.bodyRubble;
    f.rubbleScale = c.bodyRubbleScale;
    f.rubbleSpread = c.bodyRubbleSpread;

    f.radiusNear = c.bodyRadiusNear;
    f.radius2 = c.bodyRadius;
    f.radiusCurve = c.bodyRadiusCurve;
    f.radiusJitter = c.bodyRadiusJitter;

    f.lean = c.bodyLean;
    f.leanJitter = c.bodyLeanJitter;
    f.leanRamp = c.bodyLeanRamp;
    f.leanForward = c.bodyLeanForward;
    f.leanOutward = c.bodyLeanOutward;
    f.twist = c.bodyTwist;
    f.tilt = c.bodyTilt;

    // The field in the air: a body's base is on the clip plane.
    f.baseHeight = c.gateHeight;
    f.baseJitter = 0;

    f.riseTime = c.riseTime;
    f.riseOvershoot = c.riseOvershoot;
    f.settle = c.settle;
    f.springRate = c.springRate;
    f.emergeSink = c.emergeSink;
    f.birthScale = c.birthScale;
    f.birthFade = c.birthFade;
    f.breachAt = c.breachAt;
    f.sinkDepth = c.sinkDepth;
    f.randomness = g.randomness;

    if (!travelling) {
      // A front walking outward from the middle; the group under the centre goes first.
      this.bodies.triggerRadial(this.age, pour, c.riseStagger * this.span(c.pourTime), false, true);
    }
    this.bodies.update(this.age, f, retract);
    this.live = this.bodies.count;

    // The bent air at the rim. (The global distortion gain is applied once, by the emitter.)
    const lensRadius = Math.max(0.05, aperture * c.lensSpan);
    this.lens.setAnchorXYZ(this.anchor.x, this.anchor.y, this.anchor.z);
    _lens.width = lensRadius * 2;
    _lens.height = lensRadius * 2;
    _lens.radius = lensRadius;
    _lens.core = c.lensCore;
    _lens.window = c.lensWindow;
    _lens.maxOffset = c.lensMaxOffset;
    _lens.fold = c.lensFold;
    _lens.swirl = c.lensSwirl;
    _lens.depthFade = c.lensDepthFade;
    _lens.seed = this.seed;
    _lens.strength = c.lensStrength * p.open! * fade;
    _lens.opacity = c.lensOpacity;
    this.lens.update(_lens);
    this.lens.visible = p.open! > 0.01 && fade > 0.01;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 1.0 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;

    this.haze.setGradient(getColor(c.colorHazeA), getColor(c.colorHazeB), getColor(c.colorHazeC), getColor(c.colorHazeD));
    this.haze.uniforms.uGravity.value.set(0, c.hazeFall, 0);
    this.haze.uniforms.uSizeScale.value = c.hazeSize * g.particleSize;
    this.haze.uniforms.uLifeScale.value = c.hazeLifetime * 0.5 * g.particleLifetime;
    this.haze.uniforms.uSpeedScale.value = c.hazeSpeed * g.particleSpeed;
    this.haze.uniforms.uOpacity.value = c.hazeOpacity * g.opacity;
    this.haze.uniforms.uTurbulence.value = 0.3 * g.turbulence;
  }

  /** A small flare at the hand as the summoning front leaves it. */
  private castFx(): void {
    const c = settings.astralgate;
    const g = settings.global;

    _pos.copy(this.origin).addScaledVector(this.direction, 0.6).setY(1.3);

    _emit.position = _pos;
    _emit.radius = 0.15;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.moteSpeed * 3.2;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.6;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.6;
    _emit.life = c.moteLifetime * 0.6;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.motes.emit(Math.round(20 * g.particleCount), _emit);

    this.lightBoost = c.lightIntensity * 0.3 * g.explosionIntensity;
  }

  /** One body breaks the plane: grit thrown off the plane, and a puff of star-stuff scaled by the
   * body's height. */
  private breachFx(position: THREE.Vector3, radius: number, height: number): void {
    const c = settings.astralgate;
    const g = settings.global;

    // On the plane, not at the body's buried base.
    _pos.copy(position);
    _pos.y = c.gateHeight;

    _emit.position = _pos;
    _emit.radius = radius * 1.2 + 0.05;
    _emit.direction = _dir.set(position.x - this.anchor.x, 0, position.z - this.anchor.z);
    if (_emit.direction.lengthSq() < 1e-6) _emit.direction.set(0, 1, 0);
    _emit.direction.normalize().multiplyScalar(0.55).setY(1).normalize();
    _emit.speed = c.gritSpeed;
    _emit.speedVariance = 0.75;
    _emit.spread = 0.8;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.08;
    _emit.sizeVariance = 0.7;
    _emit.life = c.gritLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 9;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.grit.emit(Math.round(c.gritBreach * g.particleCount), _emit);

    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.moteSpeed * 1.6;
    _emit.size = 0.07;
    _emit.life = c.moteLifetime * 0.8;
    _emit.spin = 0;
    this.motes.emit(Math.round(4 * height * g.particleCount), _emit);
  }

  /** Everything the standing gate sheds. `open` 0..1: how far the aperture is open; `scale` 0..1:
   * thinned as the cast withdraws. */
  private gateFx(dt: number, open: number, scale: number): void {
    const c = settings.astralgate;
    const g = settings.global;
    const time = frame.uTime.value;
    const aperture = this.apertureRadius;
    const anchor = this.anchor;

    if (open <= 0.01) return;

    // Motes up out of the aperture, evenly over the opened disc.
    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * open * scale) * g.particleCount);
    if (moteCount > 0) {
      const a = rand() * TAU;
      const r = aperture * open * Math.sqrt(rand());
      _pos.set(anchor.x + Math.cos(a) * r, anchor.y + 0.05, anchor.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = aperture * 0.08;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.06;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    // Haze down off the underside.
    const hazeCount = Math.round(this.hazeEmitter.tick(dt, c.hazeRate * open * scale) * g.particleCount);
    if (hazeCount > 0) {
      const a = rand() * TAU;
      const r = aperture * (0.5 + 0.5 * rand());
      _pos.set(anchor.x + Math.cos(a) * r, anchor.y - 0.1, anchor.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = aperture * 0.2;
      _emit.direction = _dir.set(Math.cos(a) * 0.4, -1, Math.sin(a) * 0.4).normalize();
      _emit.speed = c.hazeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.75;
      _emit.size = 0.8;
      _emit.sizeVariance = 0.5;
      _emit.life = c.hazeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.time = time;
      this.haze.emit(hazeCount, _emit);
    }

    // Grit shaken off whatever already stands.
    if (this.bodies.count === 0) return;
    const gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate * scale) * g.particleCount);
    if (gritCount > 0) {
      const index = (rand() * this.bodies.count) | 0;
      this.bodies.positionOf(index, _growth, _pos);
      _pos.y = Math.max(_pos.y, c.gateHeight);
      _emit.position = _pos;
      _emit.radius = 0.2;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.gritSpeed * 0.4;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.6;
      _emit.size = 0.06;
      _emit.sizeVariance = 0.7;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 7;
      _emit.time = time;
      this.grit.emit(gritCount, _emit);
    }
  }

  /** The tear completes once, tested against the live beat length every frame. */
  private checkBeats(): void {
    if (this.opened) return;
    if (this.land < this.span(settings.astralgate.openTime)) return;
    this.opened = true;
    this.openFx();
  }

  /** The hole finishes tearing: the shell, the floor ring, the flash. */
  private openFx(): void {
    const c = settings.astralgate;
    const g = settings.global;
    const time = frame.uTime.value;

    this.anchorPoint(_hit);

    this.ctx.bursts.spawn(BurstMode.AIR, _hit, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.7,
      fresnel: 1.7,
      displace: 0.4,
      squash: 0.55,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // On the floor under the gate, not at it.
    this.pointAt(1, _pos).setY(0);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: this.radius * c.ringSpan * g.explosionIntensity,
      life: 0.75,
      width: 0.05,
      intensity: 1.0,
      colorA: getColor(c.colorRingA),
      colorB: getColor(c.colorRingB),
    });

    _emit.position = _hit;
    _emit.radius = this.apertureRadius * 0.8;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.moteSpeed * 2.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.75;
    _emit.life = c.moteLifetime * 1.3;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.motes.emit(Math.round(c.moteOpen * g.particleCount), _emit);

    this.ctx.shake.add(c.openShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.openFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.1 * g.explosionIntensity;
  }

  onTravel(dt: number): void {
    this.sync(1, 0);

    // The light rides the summoning front out, then climbs.
    this.pointAt(this.u, this.position).setY(lerp(1.2, settings.astralgate.gateHeight, this.u));

    this.ctx.shake.rumble(settings.astralgate.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    // Nothing fires here: the tear runs on its own clock from the landing.
    this.land = 0;
    this.anchorPoint(this.position);
  }

  onFade(dt: number, t: number): void {
    const c = settings.astralgate;
    this.land += dt;
    this.checkBeats();

    // `t` 0..1 while the gate stands, 1..2 while it withdraws. The bodies sink on their own curve,
    // ahead of the hole shutting.
    const out = saturate(t - 1);
    const fade = t <= 1 ? 1 : 1 - out;
    const retract = t <= 1 ? 0 : Math.pow(out, Math.max(0.05, c.retractCurve));

    this.sync(fade, retract);

    // The light climbs out of the hole with the obelisks and sinks with them.
    this.anchorPoint(this.position);
    this.position.y += c.bodyHeight * saturate(c.lightHeight) * this.pourAmount() * (1 - retract);

    this.gateFx(dt, this.openAmount() * (t <= 1 ? 1 : 1 - out), fade);
    this.ctx.shake.rumble(c.rumble * fade * 0.6 * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.live = 1;
    this.land = 0;
    this.opened = false;
    this.bodies.clear();
    this.gate.visible = false;
    this.lens.visible = false;
  }

  dispose(): void {
    this.bodies.dispose();
    this.gate.dispose();
    this.lens.dispose();
    super.dispose();
  }
}
