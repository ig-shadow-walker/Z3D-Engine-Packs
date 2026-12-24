// Stormwall (the reference's abilities/storm/StormwallAbility.js): a rain curtain stands across
// the heading at the target point. It comes up out of the floor, stands while lightning restrikes
// inside its own plane and current crawls along its soaked foot, then drains back into the floor.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { clamp, Easing, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { Curtain, CurtainLayout, CurtainMode, curtainParams } from "../../vfx/curtain";
import { FilamentPaths, type FilamentRole, filamentLook } from "../../vfx/filament_paths";
import { GroundField, GroundMode, type GroundParams } from "../../vfx/ground_field";

/** Role slots on the one filament strip. */
const ROLE_BOLT = 0;
const ROLE_FOOT = 1;

/** The most filaments of each; their sum is the strip's capacity. */
const MAX_BOLT = 20;
const MAX_FOOT = 12;

/** Nodes along one filament. */
const NODES = 64;

const UP = new THREE.Vector3(0, 1, 0);

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _anchor = new THREE.Vector3();
const _from = new THREE.Vector3();
const _to = new THREE.Vector3();
const _wetCentre = new THREE.Vector3();

const _cloth = curtainParams();
const _wet: GroundParams = {};
const _look = filamentLook();

export default class Stormwall extends Ability {
  private cloth!: Curtain;
  private paths!: FilamentPaths;
  private bolt!: FilamentRole;
  private foot!: FilamentRole;
  private wet!: GroundField;
  private seed = 0;
  /** When the last strike fired, seconds into the cast. */
  private strikeAt = -1e4;
  /** Where the strike's two ends sit across the wall, -1..1. */
  private strikeX0 = 0;
  private strikeX1 = 0;
  /** Sets the strike's kinks apart from the last one's. */
  private strikeSeed = 0;
  private boltCount = 0;
  private spray!: ParticleSystem;
  private mist!: ParticleSystem;
  private sparks!: ParticleSystem;
  private sprayEmitter!: RateEmitter;
  private mistEmitter!: RateEmitter;

  createShaders(): void {
    // The water. The floor is a wet ground field instead of the curtain's own.
    this.cloth = new Curtain({ capacity: 16, segmentsX: 40, segmentsY: 18, mode: CurtainMode.RAIN, layout: CurtainLayout.LINE, floor: false, renderOrder: 9, name: "stormwall.cloth" });
    this.group.add(this.cloth.object3D);
    this.shapes.push(...this.cloth.shapes);

    // The lightning: two roles, one strip, two draws.
    this.paths = new FilamentPaths(this.group, { samples: NODES, capacity: MAX_BOLT + MAX_FOOT, renderOrder: 11 });
    this.bolt = this.paths.role(ROLE_BOLT);
    this.foot = this.paths.role(ROLE_FOOT);

    // The floor: one soaked patch that spreads while the squall runs out and dries from the
    // edges in while the wall drains.
    this.wet = new GroundField(this.group, { mode: GroundMode.WET, additive: false, depthTest: true, name: "stormwall.wet" });

    this.seed = 0;
    this.strikeAt = -1e4;
    this.strikeX0 = 0;
    this.strikeX1 = 0;
    this.strikeSeed = 0;
    this.boltCount = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Droplets bouncing off the foot of the wall.
    this.spray = particles.get("stormwall.spray", { capacity: 1200, shape: ParticleShape.SOFT, additive: false, softFade: 0.2 });
    this.spray.uniforms.uDrag.value = 1.1;
    this.spray.uniforms.uEndSize.value = 0.4;
    this.spray.uniforms.uSizeIn.value = 0.05;
    this.spray.uniforms.uFadeIn.value = 0.05;
    this.spray.uniforms.uFadeOut.value = 0.5;

    // The haze rolling off the face and out along the floor.
    this.mist = particles.get("stormwall.mist", { capacity: 1400, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.mist.uniforms.uDrag.value = 1.7;
    this.mist.uniforms.uEndSize.value = 2.6;
    this.mist.uniforms.uSizeIn.value = 0.14;
    this.mist.uniforms.uFadeIn.value = 0.2;
    this.mist.uniforms.uFadeOut.value = 0.35;

    // Sparks off a strike.
    this.sparks = particles.get("stormwall.sparks", { capacity: 1400, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.5;
    this.sparks.uniforms.uEndSize.value = 0.25;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    this.sprayEmitter = new RateEmitter();
    this.mistEmitter = new RateEmitter();
  }

  private riseSpan(): number {
    return Math.max(0.02, settings.stormwall.riseTime * settings.global.lifetime);
  }

  /** Rise plus hold: the wall stands for the whole impact. */
  get impactDuration(): number {
    const c = settings.stormwall;
    return this.riseSpan() + Math.max(0.05, c.holdTime * settings.global.lifetime);
  }

  /** The drain. */
  get fadeDuration(): number {
    return Math.max(0.05, settings.stormwall.fallTime);
  }

  get instanceCount(): number {
    return this.cloth.instanceCount + this.paths.liveCount;
  }

  /** How far into the drain, 0..1. Zero until the fade starts. */
  private drain(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / this.fadeDuration);
  }

  /** How far up the wall is, 0..1. */
  private rise(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.FADE) {
      // The drain speeds up: water lets go slowly and then all at once.
      return 1 - Easing.inQuad(this.drain());
    }
    return saturate(this.impactTime / this.riseSpan());
  }

  /** A gutter with a strike punched into it. */
  lightShimmer(): number {
    return 0.82 + 0.18 * Math.sin(this.age * 2.7) * Math.sin(this.age * 1.1) + this.strikeLit();
  }

  /** Where the wall stands, on the floor. */
  private wallPoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out);
  }

  /** Half the wall's length, metres, across the heading. */
  private halfWidth(): number {
    return Math.max(0.05, settings.stormwall.wallWidth) * 0.5;
  }

  /** Metres between sheets, read off the wall's width. */
  private pitch(): number {
    const c = settings.stormwall;
    return Math.max(0.05, c.wallWidth) / Math.max(1, Math.round(c.sheets));
  }

  /** 0..1 how much of the strike is left. */
  private strikeLit(): number {
    const c = settings.stormwall;
    const since = this.age - this.strikeAt;
    if (since < 0) return 0;
    return saturate(1 - since / Math.max(0.02, c.strikeHold));
  }

  onSpawn(): void {
    this.sprayEmitter.reset();
    this.mistEmitter.reset();

    this.seed = rand() * 100;
    this.strikeAt = -1e4;
    this.strikeX0 = 0;
    this.strikeX1 = 0;
    this.strikeSeed = 0;
    this.boltCount = 0;

    this.cloth.reset();
    this.cloth.roll(this.seed);
    // The wall isn't there until the squall lands.
    this.cloth.visible = false;
    this.wet.setVisible(true);
    this.paths.clear();
    this.paths.visible = true;

    this.syncCloth(0, 0);
    this.syncWet(0, 0, 0);
    this.syncBolt(0, 0);
  }

  /** The curtain: the rank, the cloth, the two curves and the rain. `rise`: 0..1 how far up it
   * is; `live`: 0..1 the cast's own life, on its opacity. */
  private syncCloth(rise: number, live: number): void {
    const c = settings.stormwall;
    const g = settings.global;

    this.wallPoint(_anchor);
    // Along the cast's side, not its direction: a wall across the heading.
    this.cloth.setPlacement(_anchor, this.side, UP);

    const pitch = this.pitch();

    _cloth.count = Math.round(c.sheets);
    _cloth.spacing = pitch;
    _cloth.scatter = c.sheetScatter;
    _cloth.seed = this.seed;

    _cloth.width = pitch * Math.max(0.05, c.sheetOverlap);
    _cloth.widthJitter = c.sheetWidthJitter;
    _cloth.height = Math.max(0.05, c.wallHeight);
    _cloth.heightJitter = c.sheetHeightJitter;
    _cloth.base = -c.fallSink * this.drain();
    _cloth.taper = c.sheetTaper;
    _cloth.lean = c.sheetLean;
    _cloth.leanJitter = c.sheetLeanJitter;
    _cloth.rise = rise;
    _cloth.riseSpread = c.riseSpread;

    _cloth.rippleAmp = c.rippleAmp * g.turbulence;
    _cloth.rippleLength = c.rippleLength;
    _cloth.rippleSpeed = c.rippleSpeed * g.speed;
    _cloth.rippleCurve = c.rippleCurve;
    _cloth.foldAmp = c.foldAmp * g.turbulence;
    _cloth.foldLength = c.foldLength;
    _cloth.foldSpeed = c.foldSpeed * g.speed;
    _cloth.rippleNoise = c.rippleNoise * g.noiseStrength;
    _cloth.rippleNoiseScale = c.rippleNoiseScale * g.noiseFrequency;
    _cloth.rippleNoiseSpeed = c.rippleNoiseSpeed * g.noiseSpeed;
    _cloth.phaseSpread = c.phaseSpread;

    _cloth.alphaBase = c.alphaBase;
    _cloth.alphaTop = c.alphaTop;
    _cloth.alphaCurve = c.alphaCurve;
    _cloth.emissionBase = c.emissionBase;
    _cloth.emissionTop = c.emissionTop;
    _cloth.emissionCurve = c.emissionCurve;

    _cloth.body = c.body;
    _cloth.footFade = c.footFade;
    _cloth.headFade = c.headFade;
    _cloth.edgeFade = c.edgeFade;
    _cloth.graze = c.graze;
    _cloth.grazeFloor = c.grazeFloor;
    _cloth.softFade = c.curtainSoftFade;
    _cloth.opacity = c.curtainOpacity * g.opacity * live;
    _cloth.glow = c.curtainGlow * g.glow;
    _cloth.tintSpread = c.tintSpread;

    _cloth.streakDensity = c.streakDensity;
    _cloth.streakRepeat = c.streakRepeat;
    _cloth.streakSpeed = c.streakSpeed * g.speed;
    _cloth.streakSpeedJitter = c.streakSpeedJitter;
    _cloth.streakWidth = c.streakWidth;
    _cloth.streakTail = c.streakTail;
    _cloth.streakDuty = c.streakDuty;
    _cloth.haze = c.haze;

    _cloth.colorA = c.colorRainTail;
    _cloth.colorB = c.colorRainHead;
    _cloth.colorBody = c.colorRainBody;

    this.cloth.update(this.age, _cloth);
  }

  /** The soaked floor. `grow`: 0..1 how far the patch has spread; `recede`: 0..1 how far it has
   * dried in from the edge; `fade`: 0..1 its opacity. */
  private syncWet(grow: number, recede: number, fade: number): void {
    const c = settings.stormwall;
    const g = settings.global;

    this.wallPoint(_anchor);
    // Pushed downrange a little, so it reads as run-off from the face.
    _wetCentre.copy(_anchor).addScaledVector(this.direction, c.wetForward);

    _wet.centre = _wetCentre;
    _wet.yaw = Math.atan2(this.direction.x, this.direction.z);
    _wet.height = c.wetHeight;
    _wet.radius = Math.max(0.1, c.wetRadius);

    _wet.grow = grow;
    _wet.recede = recede;
    _wet.fade = fade;
    _wet.seed = this.seed;

    _wet.edge = c.wetEdge;
    _wet.ragged = c.wetRagged;
    _wet.raggedScale = c.wetRaggedScale;
    _wet.warp = c.wetWarp;

    _wet.relief = c.wetRelief;
    _wet.normalStep = c.wetNormalStep;
    _wet.ambient = c.wetAmbient;
    _wet.wrap = c.wetWrap;
    _wet.specular = c.wetSpecular;
    _wet.gloss = c.wetGloss;
    _wet.parallax = c.wetParallax;

    _wet.cell = c.wetCell;
    _wet.cellJitter = c.wetCellJitter;
    _wet.lift = c.wetLift;
    _wet.depth = c.wetDepth;
    _wet.sharp = c.wetSharp;
    _wet.detail = c.wetDetail;
    _wet.speed = c.wetSpeed;
    _wet.flow = c.wetFlow;
    _wet.windAngle = c.wetWind;

    _wet.additive = false;
    _wet.emissive = c.wetEmissive;
    _wet.opacity = c.wetOpacity;
    _wet.depthFade = c.wetDepthFade;
    _wet.colorBase = c.colorWetBase;
    _wet.colorEdge = c.colorWetEdge;
    _wet.colorGlow = c.colorWetGlow;
    _wet.colorDeep = c.colorWetDeep;

    _wet.noiseStrength = g.noiseStrength;
    _wet.noiseFrequency = g.noiseFrequency;
    _wet.noiseSpeed = g.noiseSpeed;
    _wet.opacityScale = g.opacity;

    this.wet.update(_wet);
  }

  /** The lightning. `lit`: 0..1 how much of the last strike is left; `live`: 0..1 the cast's own
   * life, on the foot crawl. */
  private syncBolt(lit: number, live: number): void {
    const c = settings.stormwall;
    const g = settings.global;

    this.wallPoint(_anchor);
    const half = this.halfWidth();
    const height = Math.max(0.05, c.wallHeight);

    // The strike, in the plane of the wall.
    _from
      .copy(_anchor)
      .addScaledVector(this.side, this.strikeX0 * half)
      .addScaledVector(UP, c.boltTop * height);
    _to
      .copy(_anchor)
      .addScaledVector(this.side, this.strikeX1 * half)
      .addScaledVector(UP, c.boltBottom * height);

    this.boltCount = lit > 0 ? Math.min(MAX_BOLT, Math.round(c.boltFilaments)) : 0;
    this.bolt.count = this.boltCount;
    this.bolt
      .crack(_from, _to, c.crackAngle, c.crackLength, c.crackFalloff, c.crackSpread, c.crackStart, c.crackSag, c.crackFork)
      .style(1, 1, Math.pow(lit, 0.6), 1)
      .ends(c.boltTaper, c.boltTaper, c.boltTaper, c.boltTaper)
      .draw(2, 0.08, 0, 1.6);

    // And the current crawling along the soaked foot.
    _from.copy(_anchor).addScaledVector(this.side, -half).setY(c.footFloor);
    _to.copy(_anchor).addScaledVector(this.side, half).setY(c.footFloor);

    this.foot.count = Math.min(MAX_FOOT, Math.round(c.footFilaments * live));
    this.foot
      .line(_from, _to, c.footSag, c.footSpread * 0.35, c.footSpread, 1.0, 0.25, 0.35, 0.85)
      .style(c.footKink, 0.7, c.footDim * live, c.footDamp)
      .ends(1, 1, 1, 1)
      .draw(2, 0.06, c.footFloor, 0.4);

    // The look they share.
    _look.width = c.filWidth;
    _look.glowWidth = c.filGlowWidth;
    _look.glowOpacity = c.filGlowOpacity;
    _look.jitter = c.filJitter;
    _look.jitterScale = c.filJitterScale;
    _look.octaves = c.filOctaves;
    _look.jitterFalloff = c.filJitterFalloff;
    _look.crawl = c.filCrawl;
    _look.pinch = c.filPinch;
    _look.restrike = c.filRestrike;
    _look.flicker = c.filFlicker;
    _look.flickerSpeed = c.filFlickerSpeed;
    _look.strandFlash = c.filStrandFlash;
    _look.coreSharp = c.filCoreSharp;
    _look.glowFalloff = c.filGlowFalloff;
    _look.softFade = c.filSoftFade;
    _look.opacity = c.filOpacity;
    _look.glow = c.filGlow;
    _look.colorCore = c.colorBoltCore;
    _look.colorInner = c.colorBoltInner;
    _look.colorOuter = c.colorBoltOuter;
    _look.colorHalo = c.colorBoltHalo;

    _look.randomness = g.randomness;
    _look.noiseStrength = g.noiseStrength;
    _look.noiseFrequency = g.noiseFrequency;
    _look.noiseSpeed = g.noiseSpeed;
    _look.opacityScale = g.opacity;
    _look.glowScale = g.glow;

    // The seed is the cast's plus the strike's, so a restrike re-kinks every filament.
    this.paths.sync(_look, 1, this.seed + this.strikeSeed);
  }

  /** Fires a strike: rolls where it stands and throws the sparks and the flash. */
  private strike(): void {
    const c = settings.stormwall;
    const g = settings.global;

    this.strikeAt = this.age;
    this.strikeSeed = rand() * 40;
    this.strikeX0 = randRange(-0.85, 0.85);
    this.strikeX1 = clamp(this.strikeX0 + randRange(-c.boltDrift, c.boltDrift), -1, 1);

    this.wallPoint(_anchor);
    _pos
      .copy(_anchor)
      .addScaledVector(this.side, this.strikeX1 * this.halfWidth())
      .setY(Math.max(0.05, c.wallHeight) * c.boltBottom + 0.1);

    _emit.position = _pos;
    _emit.radius = 0.25;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.sparkSpeed;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.18;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(c.strikeSparks * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorStrikeFlash), c.strikeFlash * g.explosionIntensity);
    this.lightBoost = c.strikeLight * g.explosionIntensity;
  }

  private syncParticles(): void {
    const c = settings.stormwall;
    const g = settings.global;

    this.spray.setGradient(getColor(c.colorSprayA), getColor(c.colorSprayB), getColor(c.colorSprayC), getColor(c.colorSprayD));
    this.spray.uniforms.uGravity.value.set(0, c.sprayGravity, 0);
    this.spray.uniforms.uSizeScale.value = c.spraySize * g.particleSize * 7;
    this.spray.uniforms.uLifeScale.value = c.sprayLifetime * 0.5 * g.particleLifetime;
    this.spray.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spray.uniforms.uOpacity.value = g.opacity;

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.filGlow * 0.5 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
  }

  /** Spray off the foot and mist off the face. */
  private wallFx(dt: number, live: number): void {
    const c = settings.stormwall;
    const g = settings.global;
    const time = frame.uTime.value;
    const count = Math.max(1, Math.round(c.sheets));

    const sprayCount = Math.round(this.sprayEmitter.tick(dt, c.sprayRate * live) * g.particleCount);
    if (sprayCount > 0) {
      // One sheet a frame, at random.
      const sheet = Math.floor(rand() * count);
      this.cloth.sheetPoint(sheet, _cloth, _pos, randRange(-0.9, 0.9), 0);
      _pos.y = 0.04;
      _emit.position = _pos;
      _emit.radius = this.pitch() * 0.5;
      _emit.direction = _dir
        .copy(this.direction)
        .multiplyScalar(randRange(-1, 1) * 0.5)
        .setY(1)
        .normalize();
      _emit.speed = c.spraySpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = saturate(c.spraySpread);
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sprayLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.spray.emit(sprayCount, _emit);
    }

    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * live) * g.particleCount);
    if (mistCount > 0) {
      const sheet = Math.floor(rand() * count);
      this.cloth.sheetPoint(sheet, _cloth, _pos, randRange(-1, 1), randRange(0, 0.35));
      _emit.position = _pos;
      _emit.radius = this.pitch();
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.4).setY(1).normalize();
      _emit.speed = c.mistSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 1.2;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.25;
      _emit.tint = null;
      _emit.time = time;
      this.mist.emit(mistCount, _emit);
    }
  }

  onTravel(dt: number): void {
    const c = settings.stormwall;
    const g = settings.global;

    this.cloth.visible = false;
    this.syncCloth(0, 0);
    // The floor is soaked by the time the squall gets there.
    this.syncWet(this.u, 0, this.u);
    this.syncBolt(0, 0);
    this.syncParticles();

    // The squall running out along the floor: a low front of mist.
    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * 0.6) * g.particleCount);
    if (mistCount > 0) {
      _pos.copy(this.position).setY(0.2);
      _emit.position = _pos;
      _emit.radius = 0.6;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.7).setY(0.5).normalize();
      _emit.speed = c.mistSpeed * 1.6;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime * 0.6;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.2;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.mist.emit(mistCount, _emit);
    }
  }

  onImpact(): void {
    const c = settings.stormwall;
    const g = settings.global;

    this.cloth.visible = true;
    this.ctx.shake.add(c.riseShake * g.explosionIntensity);
    this.strikeAt = -1e4;
  }

  onFade(dt: number, _t: number): void {
    const c = settings.stormwall;

    const drain = this.drain();
    const rise = this.rise();
    const standing = this.phase === AbilityPhase.FADE ? 1 - drain : 1;

    this.wallPoint(_anchor);
    this.position.copy(_anchor);
    this.position.y = Math.max(0.1, c.wallHeight * 0.4);

    // The lightning restrikes on its own clock.
    const period = 1 / Math.max(0.05, c.strikeRate);
    const alive = rise > 0.35 && standing > 0.15;
    if (dt > 0 && alive && this.age - this.strikeAt >= period) this.strike();
    const lit = alive ? this.strikeLit() : 0;

    this.cloth.visible = rise > 0.001;
    this.syncCloth(rise, standing);
    // The floor stays soaked through the hold and dries in from its edge as the wall drains.
    this.syncWet(1, drain * saturate(c.wetDry), 1 - Easing.inQuad(drain));
    this.syncBolt(lit, standing);
    this.syncParticles();

    this.wallFx(dt, rise * standing);
    this.ctx.shake.rumble(c.holdRumble * standing, dt);
  }

  onDestroy(): void {
    this.cloth.reset();
    this.paths.clear();
    this.wet.setVisible(false);
    this.boltCount = 0;
    this.strikeAt = -1e4;
  }

  dispose(): void {
    this.cloth.dispose();
    this.paths.dispose();
    this.wet.dispose();
    super.dispose();
  }
}
