// Origami: a flock of paper cranes flies down the aimed line with its offcuts, and over the
// target every bird unfolds back into a flat written sheet, which then sinks and goes.
//
// The cranes are one FoldMesh (CRANE pattern, LINE layout) folded by `progress`; the scraps are a
// Swarm of leaves leading down the same line. A cast keeps one seed.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { FoldLayout, FoldMesh, FoldPattern, foldMeshParams } from "../../vfx/fold_mesh";
import { LeadPath, Silhouette, Swarm, swarmParams } from "../../vfx/swarm";

/** The most cranes, and the most scraps flying with them. */
const MAX_SHEETS = 28;
const MAX_SCRAPS = 192;
/** The grid on each sheet: enough for the crane's creases. */
const SEGMENTS = 26;

const _paper = foldMeshParams();
const _flock = swarmParams();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _basis = new THREE.Vector3();

export default class Origami extends Ability {
  private paper!: FoldMesh;
  private scraps!: Swarm;
  private dust!: ParticleSystem;
  private chaff!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private chaffEmitter!: RateEmitter;
  /** The one thing a cast keeps. */
  private seed = 0;
  /** The cast's beats, all without units: fly 0..1 down the line, open 0..1 the cranes unfold,
   * coast 0..1 past the target, fall 0..1 the sheets sinking, appear 0..1, fade 1..0. */
  private readonly b = { fly: 0, open: 0, coast: 0, fall: 0, appear: 0, fade: 1 };

  createShaders(): void {
    // The flock: one draw, every bird folded in the vertex stage.
    this.paper = new FoldMesh(this, {
      pattern: FoldPattern.CRANE,
      layout: FoldLayout.LINE,
      capacity: MAX_SHEETS,
      segments: SEGMENTS,
      renderOrder: 4,
      name: "Origami:cranes",
    });
    // The offcuts flying with it.
    this.scraps = new Swarm(this, { capacity: MAX_SCRAPS, silhouette: Silhouette.LEAF, additive: false, renderOrder: 5, name: "Origami:scraps" });
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.dust = particles.get("origami.dust", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 0.6 });
    this.dust.uniforms.uDrag.value = 2.4;
    this.dust.uniforms.uEndSize.value = 2.2;
    this.dust.uniforms.uSizeIn.value = 0.14;
    this.dust.uniforms.uFadeIn.value = 0.18;
    this.dust.uniforms.uFadeOut.value = 0.45;

    this.chaff = particles.get("origami.chaff", { capacity: 1400, shape: ParticleShape.LEAF, additive: false, lit: true, softFade: 0.3 });
    this.chaff.uniforms.uDrag.value = 1.9;
    this.chaff.uniforms.uEndSize.value = 1.0;
    this.chaff.uniforms.uSizeIn.value = 0.06;
    this.chaff.uniforms.uFadeIn.value = 0.05;
    this.chaff.uniforms.uFadeOut.value = 0.55;

    this.dustEmitter = new RateEmitter();
    this.chaffEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.paper.count + this.scraps.count;
  }

  get impactDuration(): number {
    const c = settings.origami;
    return Math.max(0.05, (c.openTime + c.holdTime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.origami.sinkTime);
  }

  lightShimmer(): number {
    return 1 + 0.06 * Math.sin(this.age * settings.origami.bobRate);
  }

  /** `t`: 0 to 1 through the impact phase, then 1 to 2 through the fade. */
  private resolveBeats(t: number): void {
    const c = settings.origami;
    const b = this.b;

    if (this.phase === AbilityPhase.TRAVEL) {
      b.fly = this.u;
      b.open = 0;
      b.coast = 0;
      b.fall = 0;
      b.appear = Easing.outQuad(this.u);
      b.fade = 1;
      return;
    }

    b.fly = 1;
    b.appear = 1;
    b.coast = saturate(t * 0.5);

    if (t <= 1) {
      const openFrac = saturate(c.openTime / Math.max(c.openTime + c.holdTime, 1e-3));
      b.open = saturate(t / Math.max(openFrac, 1e-3));
      b.fall = 0;
      b.fade = 1;
      return;
    }

    b.open = 1;
    const s = saturate(t - 1);
    b.fall = s;
    b.fade = 1 - Easing.inCubic(s);
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.chaffEmitter.reset();

    this.seed = rand() * 100;
    this.paper.roll(this.seed);
    this.scraps.roll(this.seed);
    this.paper.visible = true;

    this.resolveBeats(0);
    this.sync();
  }

  private sync(): void {
    this.syncPaper();
    this.syncScraps();
    this.syncParticles();

    this.pointAt(this.travelFraction(), this.position);
    this.position.y = this.altitude();
  }

  /** How far down the line the flock is, with the overrun it coasts on. */
  private travelFraction(): number {
    const c = settings.origami;
    return this.b.fly + (c.overrun * this.b.coast) / Math.max(this.length, 1e-3);
  }

  /** The flock's height: it lifts as it opens and sinks as it goes. */
  private altitude(): number {
    const c = settings.origami;
    const b = this.b;
    return c.lift + c.openLift * Easing.outCubic(b.open) - c.sink * c.sinkTime * Easing.inQuad(b.fall);
  }

  private syncPaper(): void {
    const c = settings.origami;
    const g = settings.global;
    const b = this.b;
    const p = _paper;

    p.count = Math.max(0, Math.min(MAX_SHEETS, Math.round(c.sheets)));

    p.sheetWidth = c.sheetWidth;
    p.sheetLength = c.sheetLength;
    p.aspect = c.aspect;
    p.sizeJitter = c.sizeJitter * g.randomness;
    p.thickness = c.thickness;

    // The one number: folded (past 1, so the last of the stagger is folded too) to flat.
    p.progress = lerp(1 + c.foldStagger, 0, Easing.inOutCubic(b.open));
    p.foldGain = c.foldGain;
    p.hinge = c.hinge;
    p.stageEase = c.stageEase;
    p.foldStagger = c.foldStagger;

    p.travel = this.travelFraction();
    p.spread = c.spread;
    p.stretch = c.stretch;
    p.lift = this.altitude();
    p.liftJitter = c.liftJitter * g.randomness;
    p.bob = c.bob;
    p.bobRate = c.bobRate;

    // Both open terms are angles, not rates.
    const open = Easing.inOutCubic(b.open);
    p.pitch = c.flyPitch + c.openPitch * open;
    p.yaw = 0;
    p.yawJitter = c.yawJitter * g.randomness;
    p.roll = c.openRoll * open;
    p.rollJitter = c.rollJitter * g.randomness;
    p.tumble = c.tumble;

    p.reveal = b.appear;
    p.revealSpread = c.revealSpread;

    p.ambient = c.ambient;
    p.wrap = c.wrap;
    p.transmit = c.transmit;
    p.transmitPower = c.transmitPower;
    p.sheen = c.sheen;
    p.gloss = c.gloss;

    p.grain = c.grain;
    p.grainScale = c.grainScale;
    p.grainAngle = c.grainAngle;
    p.grainAniso = c.grainAniso;
    p.fleck = c.fleck;
    p.laid = c.laid;
    p.laidPitch = c.laidPitch;
    p.chainPitch = c.chainPitch;

    p.creaseGlow = c.creaseGlow;
    p.creaseDark = c.creaseDark;
    p.creaseSharp = c.creaseSharp;

    p.ink = c.ink;
    p.inkRows = c.inkRows;
    p.inkCols = c.inkCols;
    p.inkFill = c.inkFill;
    p.inkWeight = c.inkWeight;
    p.inkMargin = c.inkMargin;
    p.inkSeed = c.inkSeed;
    p.inkGhost = c.inkGhost;

    p.edge = c.edge;
    p.tintSpread = c.tintSpread;
    p.opacity = c.paperOpacity * g.opacity * b.fade;

    this.paper.setColors(c.colorPaper, c.colorShade, c.colorTransmit, c.colorInk, c.colorCrease);
    _basis.copy(this.side).negate();
    this.paper.setBasis(this.origin, this.direction, _basis, this.length);
    this.paper.update(this.age, p);
  }

  private syncScraps(): void {
    const c = settings.origami;
    const g = settings.global;
    const b = this.b;
    const p = _flock;

    p.count = Math.round(Math.min(MAX_SCRAPS, c.scraps) * g.particleCount);
    p.leadMode = LeadPath.LINE;
    p.leadS = this.travelFraction();
    p.leadRate = (c.speed * g.speed) / Math.max(this.length, 1e-3);
    p.leadRise = c.scrapRise;
    p.handForward = 0;
    p.handSide = 0;
    p.handHeight = c.lift;
    p.endHeight = c.scrapEnd;
    p.latticeX = c.scrapLatticeX;
    p.latticeY = c.scrapLatticeY;
    p.latticeZ = c.scrapLatticeZ;
    p.spacingSide = c.scrapSpacing;
    p.spacingUp = c.scrapSpacingUp;
    p.jitter = c.scrapJitter * g.randomness;
    p.lag = c.scrapLag;
    p.churn = c.scrapChurn;
    p.breathe = c.scrapBreathe;
    p.breatheRate = c.scrapBreatheRate;
    p.wander = c.scrapWander * g.turbulence;
    p.wanderScale = c.scrapWanderScale * g.noiseFrequency;
    p.wanderSpeed = c.scrapWanderSpeed * g.noiseSpeed;
    p.gather = c.scrapGather;
    p.size = c.scrapSize * g.particleSize;
    p.aspect = c.scrapAspect;
    p.sizeJitter = c.scrapSizeJitter * g.randomness;
    p.billboard = 0;
    p.bank = c.scrapBank;
    p.bankMax = c.scrapBankMax;
    p.dihedral = 0;
    p.flapRate = 0;
    p.curl = c.scrapCurl;
    p.edgeStretch = c.scrapEdgeStretch;
    p.reveal = Easing.outQuad(b.open);
    p.revealSpread = c.scrapRevealSpread;
    p.silhouette = Silhouette.LEAF;
    p.edgeGain = 1;
    p.lit = 1;
    p.tint = c.scrapTint;
    p.tintJitter = c.scrapTintJitter * g.randomness;
    p.tintAlong = c.scrapTintAlong;
    p.opacity = c.scrapOpacity * g.opacity * b.fade;
    p.glow = c.scrapGlow * g.glow;
    p.softFade = c.scrapSoftFade;

    this.scraps.setColors(c.colorScrapA, c.colorScrapB, c.colorScrapC, c.colorScrapD);
    _basis.copy(this.side).negate();
    this.scraps.setBasis(this.origin, this.direction, _basis, this.length);
    this.scraps.update(this.age, p);
  }

  private syncParticles(): void {
    const c = settings.origami;
    const g = settings.global;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.chaff.setGradient(getColor(c.colorChaffA), getColor(c.colorChaffB), getColor(c.colorChaffC), getColor(c.colorChaffD));
    this.chaff.uniforms.uGravity.value.set(0, c.chaffGravity, 0);
    this.chaff.uniforms.uSizeScale.value = c.chaffSize * g.particleSize * 7;
    this.chaff.uniforms.uLifeScale.value = c.chaffLifetime * 0.5 * g.particleLifetime;
    this.chaff.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chaff.uniforms.uOpacity.value = g.opacity;
  }

  /** Where a random live sheet is. */
  private sheetPoint(out: THREE.Vector3): THREE.Vector3 {
    const count = Math.max(1, Math.round(_paper.count));
    return this.paper.sheetPoint(Math.floor(rand() * count), _paper, out);
  }

  /** Dust and chaff off the flock. `scale`: the emission ramp, 0 to 1. */
  private flockFx(dt: number, scale: number): void {
    const c = settings.origami;
    const g = settings.global;
    const time = frame.uTime.value;
    if (scale <= 0) return;

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (dustCount > 0) {
      this.sheetPoint(_pos);
      _emit.position = _pos;
      _emit.radius = c.sheetWidth * 0.9;
      _emit.anchor = null;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = c.dustSpread;
      _emit.inherit = null;
      _emit.size = 0.5;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }

    const chaffCount = Math.round(this.chaffEmitter.tick(dt, c.chaffRate * scale) * g.particleCount);
    if (chaffCount > 0) {
      this.sheetPoint(_pos);
      _emit.position = _pos;
      _emit.radius = c.sheetWidth * 0.7;
      _emit.anchor = null;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.5).setY(0.7).normalize();
      _emit.speed = c.chaffSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = c.chaffSpread;
      _emit.inherit = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.65;
      _emit.life = c.chaffLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = c.chaffSpin;
      _emit.tint = null;
      _emit.time = time;
      this.chaff.emit(chaffCount, _emit);
    }
  }

  onTravel(dt: number): void {
    this.resolveBeats(0);
    this.sync();
    this.flockFx(dt, this.b.fly * 0.15);
    this.ctx.shake.rumble(settings.origami.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.origami;
    const g = settings.global;
    const time = frame.uTime.value;

    this.resolveBeats(0);
    this.sync();

    // The ring of dust the flock knocks off the floor beneath it.
    this.pointAt(1, _pos);
    this.ctx.decals.spawn(DecalType.DUSTRING, _pos, {
      radius: c.ringRadius * g.explosionIntensity,
      life: c.ringLife,
      intensity: c.ringIntensity,
      growth: 0.6,
      colorA: getColor(c.colorRingA),
      colorB: getColor(c.colorRingB),
      height: 0.012,
    });

    // The torn corners, thrown from the flock rather than from the floor.
    this.sheetPoint(_pos);
    _emit.position = _pos;
    _emit.radius = c.stretch * 0.5;
    _emit.anchor = null;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.35).setY(0.85).normalize();
    _emit.speed = c.chaffSpeed * 1.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.size = 0.14;
    _emit.sizeVariance = 0.75;
    _emit.life = c.chaffLifetime * 1.2;
    _emit.lifeVariance = 0.5;
    _emit.spin = c.chaffSpin * 1.3;
    _emit.tint = null;
    _emit.time = time;
    this.chaff.emit(Math.round(c.chaffBurst * g.particleCount), _emit);

    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed * 1.6;
    _emit.spread = 1.0;
    _emit.size = 0.6;
    _emit.life = c.dustLifetime * 1.15;
    _emit.spin = 0.4;
    this.dust.emit(Math.round(c.dustBurst * g.particleCount), _emit);

    this.ctx.shake.add(c.openShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.25 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    this.resolveBeats(t);
    this.sync();

    const opening = t <= 1 ? 1 - Easing.inQuad(this.b.open) : 0;
    this.flockFx(dt, opening);

    if (t <= 1) {
      this.ctx.shake.rumble(settings.origami.rumble * settings.global.cameraShake, dt);
    }
  }

  onDestroy(): void {
    this.paper.reset();
    this.scraps.reset();
  }

  dispose(): void {
    this.paper.dispose();
    this.scraps.dispose();
    super.dispose();
  }
}
