// Crimson Tide (the reference's abilities/blood/CrimsonTideAbility.js): a wave of blood surges
// down the aimed line, curls, breaks and soaks away.
//
// The sheet is re-cut every frame to the run the surge has covered, and `waveFront` solved so
// the crest lands on the travelled distance: the crest is a fixed point the sheet is stretched
// around, with only `sheetLead` of water ahead of it. A flock of droplets rides the lip, FOAM
// marks are dropped under the crest per metre of travel, and a wet patch is left at the break.
//
// A cast keeps one dice roll, the seed.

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
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { LiquidMode, LiquidSurface, liquidParams } from "../../vfx/liquid_surface";
import { LeadPath, Silhouette, Swarm, swarmParams } from "../../vfx/swarm";

/** How many points along the lip one frame's spray is split between: a breaking wave sheds
 * along its whole lip. */
const SPRAY_BATCHES = 5;

/** The most droplets in the flock (`dropCount` is held to it). */
const MAX_DROPLETS = 256;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _lip = new THREE.Vector3();
const _anchor = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

// What the shared modules read, refilled every frame.
const _liquid = liquidParams();
const _wet = groundFieldParams();
const _drops = swarmParams();
_wet.centre = _centre;

export default class Crimsontide extends Ability {
  private surface!: LiquidSurface;
  private wet!: GroundField;
  private droplets!: Swarm;
  private spray!: ParticleSystem;
  private mist!: ParticleSystem;
  private clots!: ParticleSystem;
  private sprayEmitter!: RateEmitter;
  private mistEmitter!: RateEmitter;
  private clotEmitter!: RateEmitter;
  /** Rolled for each cast so no two tides break the same way. */
  private seed = 0;
  /** Metres of front travel already paid out in floor marks. */
  private slickDistance = 0;
  /** Droplets drawn last frame. */
  private live = 0;

  createShaders(): void {
    // 96 segments a side: below about 48 the cusps facet and the curl turns into a chamfer.
    this.surface = new LiquidSurface({
      segments: 96,
      mode: LiquidMode.WAVE,
      depthWrite: true, // a heightfield is a solid: its crest must hide its own back
      doubleSide: true, // needed once `crestCurl` folds the sheet over
      renderOrder: 8,
      name: "CrimsonTide:sheet",
    });
    this.group.add(this.surface.object3D);

    // The puddle is laid over the floor: soaked stone is darker than dry stone.
    this.wet = new GroundField(this.group, { mode: GroundMode.WET, additive: false, depthTest: true, renderOrder: 5, name: "CrimsonTide:wet" });

    // The spray flock: dark wet bodies, not lights.
    this.droplets = new Swarm(this, { capacity: MAX_DROPLETS, silhouette: Silhouette.DROPLET, additive: false, renderOrder: 12 });

    this.seed = 0;
    this.slickDistance = 0;
    this.live = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Spray: the droplets that leave the lip and fall. Beads, not sparks.
    this.spray = particles.get("crimsontide.spray", { capacity: 2400, shape: ParticleShape.SOFT, additive: false, lit: true, softFade: 0.3 });
    this.spray.uniforms.uDrag.value = 0.6;
    this.spray.uniforms.uEndSize.value = 0.55;
    this.spray.uniforms.uSizeIn.value = 0.03;
    this.spray.uniforms.uFadeIn.value = 0.04;
    this.spray.uniforms.uFadeOut.value = 0.5;

    // The fine red haze standing over the wave.
    this.mist = particles.get("crimsontide.mist", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.mist.uniforms.uDrag.value = 1.9;
    this.mist.uniforms.uEndSize.value = 2.6;
    this.mist.uniforms.uSizeIn.value = 0.14;
    this.mist.uniforms.uFadeIn.value = 0.2;
    this.mist.uniforms.uFadeOut.value = 0.35;

    // Clots: the heavy gobbets that roll off the back of the wave and land.
    this.clots = particles.get("crimsontide.clots", { capacity: 900, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.clots.uniforms.uDrag.value = 0.2;
    this.clots.uniforms.uEndSize.value = 0.7;
    this.clots.uniforms.uFadeOut.value = 0.65;

    this.sprayEmitter = new RateEmitter();
    this.mistEmitter = new RateEmitter();
    this.clotEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  /** The crest curls over and collapses. */
  get impactDuration(): number {
    return Math.max(0.05, settings.crimsontide.breakTime * settings.global.lifetime);
  }

  /** Then it soaks away. */
  get fadeDuration(): number {
    return Math.max(0.05, settings.crimsontide.drainTime);
  }

  /** A slow swell on the light, so the wet floor breathes. */
  lightShimmer(): number {
    return 0.88 + 0.12 * Math.sin(this.age * 2.6);
  }

  /** 0..1 how far the crest has run down the line. */
  private surge(): number {
    return this.phase === AbilityPhase.TRAVEL ? this.u : 1;
  }

  /** 0..1 through the break. */
  private breakAmount(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.IMPACT) return saturate(this.impactTime / this.impactDuration);
    return 1;
  }

  /** 0..1 through the drain. */
  private drainAmount(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / this.fadeDuration);
  }

  /** The crest's height in metres now: it grows over the first of the run, swells as it breaks
   * and falls away as it dumps, and is a low dying swell through the drain. */
  private crestHeightNow(): number {
    const c = settings.crimsontide;
    const brk = this.breakAmount();
    const drain = this.drainAmount();
    if (drain > 0) return c.crestHeight * 0.28 * (1 - Easing.outQuad(drain));
    if (brk > 0) {
      // Fast rise, slow dump: the lip is highest just as it pitches forward.
      const bump = Math.sin(Math.PI * Math.pow(brk, 0.8));
      return c.crestHeight * lerp(1, c.crestPeak, bump) * (1 - Easing.inQuad(brk) * 0.72);
    }
    const rise = saturate(this.surge() / Math.max(0.02, c.crestRise));
    return c.crestHeight * Easing.outCubic(rise);
  }

  /** Metres of forward throw per metre of height: the overhang. */
  private crestCurlNow(): number {
    const c = settings.crimsontide;
    return c.crestCurl * lerp(1, c.crestCurlPeak, Easing.outCubic(this.breakAmount()));
  }

  /** 0..1 how ragged the lip is: it tears itself apart as it breaks. */
  private crestBreakNow(): number {
    const c = settings.crimsontide;
    return Math.min(1, c.crestBreak * lerp(1, c.crestBreakPeak, Easing.outCubic(this.breakAmount())));
  }

  /** Metres down the line the crest stands, with its throw past the end. */
  private crestDistance(): number {
    const c = settings.crimsontide;
    return this.surge() * this.length + c.crestOvershoot * Easing.outCubic(this.breakAmount());
  }

  onSpawn(): void {
    this.sprayEmitter.reset();
    this.mistEmitter.reset();
    this.clotEmitter.reset();
    this.slickDistance = 0;

    this.surface.clearRipples();

    this.seed = rand() * 100;
    this.droplets.roll(this.seed);

    this.sync(1);
  }

  /** Reads the sheet, the puddle and the flock from the settings and gives them to their
   * modules. `fade` is 1 while the tide stands, going to 0 as it drains. */
  private sync(fade: number): void {
    const c = settings.crimsontide;
    const g = settings.global;

    // The sheet, re-cut around the crest. `tail` is negative: it starts behind the caster.
    const crest = this.crestDistance();
    const tail = -c.sheetTail;
    const head = crest + c.sheetLead;
    const span = Math.max(0.2, head - tail);

    _anchor
      .copy(this.origin)
      .addScaledVector(this.direction, (head + tail) * 0.5)
      .setY(c.sheetHeight);
    this.surface.setPlacement(_anchor, this.direction, _up);

    _liquid.sizeX = span;
    _liquid.sizeZ = Math.max(0.2, c.sheetWidth);
    // Solved, not swept: the crest lands on the distance the surge has covered.
    _liquid.waveFront = saturate((crest - tail) / span);
    _liquid.fill = c.sheetFill * lerp(1, 0.04, Easing.inQuad(this.drainAmount()));
    _liquid.round = c.sheetRound;
    _liquid.edgeSoft = c.sheetEdge;
    _liquid.edgeNoise = c.sheetRagged;
    _liquid.edgeScale = c.sheetRaggedScale;
    _liquid.seed = this.seed;
    _liquid.opacity = c.sheetOpacity * fade * g.opacity;
    _liquid.contactFade = c.contactFade;

    _liquid.waveAmpA = c.swellAmpA;
    _liquid.waveAmpB = c.swellAmpB;
    _liquid.waveAmpC = c.swellAmpC;
    _liquid.waveAmpD = c.swellAmpD;
    _liquid.waveLengthA = c.swellLengthA;
    _liquid.waveLengthB = c.swellLengthB;
    _liquid.waveLengthC = c.swellLengthC;
    _liquid.waveLengthD = c.swellLengthD;
    _liquid.waveSpeedA = c.swellSpeedA;
    _liquid.waveSpeedB = c.swellSpeedB;
    _liquid.waveSpeedC = c.swellSpeedC;
    _liquid.waveSpeedD = c.swellSpeedD;
    _liquid.waveAngleA = c.swellAngleA;
    _liquid.waveAngleB = c.swellAngleB;
    _liquid.waveAngleC = c.swellAngleC;
    _liquid.waveAngleD = c.swellAngleD;
    _liquid.steepness = c.steepness;

    _liquid.chop = c.chop * g.noiseStrength;
    _liquid.chopScale = c.chopScale * g.noiseFrequency;
    _liquid.chopSpeed = c.chopSpeed * g.noiseSpeed;
    _liquid.detail = c.detail * g.noiseStrength;
    _liquid.detailScale = c.detailScale * g.noiseFrequency;
    _liquid.detailSpeed = c.detailSpeed * g.noiseSpeed;

    _liquid.rippleAmp = c.rippleAmp;
    _liquid.rippleSpeed = c.rippleSpeed;
    _liquid.rippleLength = c.rippleLength;
    _liquid.rippleWidth = c.rippleWidth;
    _liquid.rippleDecay = c.rippleDecay;
    _liquid.rippleSpread = c.rippleSpread;

    _liquid.flowAngle = c.flowAngle;
    _liquid.flowSpeed = c.flowSpeed;
    _liquid.flowRadial = c.flowRadial;
    _liquid.flowRadialFall = c.flowRadialFall;
    _liquid.flowEddy = c.flowEddy;
    _liquid.flowEddyScale = c.flowEddyScale;
    _liquid.flowEddySpeed = c.flowEddySpeed;
    _liquid.flowGravity = c.flowGravity;

    // The skin only matters once the sheet slows down: it comes in with the break.
    _liquid.crust = c.crust * Easing.outQuad(this.breakAmount());
    _liquid.crustForm = c.crustForm;
    _liquid.crustBreak = c.crustBreak;
    _liquid.crustFormTime = c.crustFormTime;
    _liquid.crackScale = c.crackScale * g.noiseFrequency;
    _liquid.crackStretch = c.crackStretch;
    _liquid.crackWidth = c.crackWidth;
    _liquid.crustAdvect = c.crustAdvect;
    _liquid.crustPeriod = c.crustPeriod;
    _liquid.crustBump = c.crustBump;
    _liquid.seamGlow = c.seamGlow;
    _liquid.meltGlow = c.meltGlow;

    _liquid.foam = c.foam;
    _liquid.foamScale = c.foamScale * g.noiseFrequency;
    _liquid.foamSharp = c.foamSharp;
    _liquid.foamCrest = c.foamCrest;
    _liquid.foamSpeed = c.foamSpeed;

    _liquid.crestHeight = this.crestHeightNow();
    _liquid.crestBack = c.crestBack;
    _liquid.crestFace = c.crestFace;
    _liquid.crestCurl = this.crestCurlNow();
    _liquid.crestWidth = c.crestWidth;
    _liquid.crestFeather = c.crestFeather;
    _liquid.crestBreak = this.crestBreakNow();
    _liquid.crestBreakScale = c.crestBreakScale * g.noiseFrequency;

    _liquid.poolDepth = c.poolDepth;
    _liquid.depthTint = c.depthTint;
    _liquid.translucency = c.translucency;
    _liquid.ambient = c.ambient;
    _liquid.specular = c.specular;
    _liquid.shininess = c.shininess;
    _liquid.fresnel = c.fresnel * g.fresnel;
    _liquid.envIntensity = c.envIntensity;
    _liquid.skyIntensity = c.skyIntensity;
    _liquid.emissive = c.emissive;
    _liquid.glow = c.glow * g.glow;
    _liquid.normalEps = c.normalEps;

    _liquid.colorDeep = c.colorDeep;
    _liquid.colorShallow = c.colorShallow;
    _liquid.colorCrust = c.colorCrust;
    _liquid.colorSeam = c.colorSeam;
    _liquid.colorHot = c.colorHot;
    _liquid.colorFoam = c.colorFoam;
    _liquid.colorSpec = c.colorSpec;
    _liquid.colorSky = c.colorSky;

    this.surface.visible = _liquid.opacity > 0.002;
    this.surface.update(this.age, _liquid);

    // The puddle: it fills as the surge reaches its middle, then holds; drying eats it back
    // from the outside once the sheet is draining.
    _centre.copy(this.origin).addScaledVector(this.direction, c.wetAlong * this.length);
    _wet.yaw = Math.atan2(this.direction.x, this.direction.z);
    _wet.height = c.wetHeight;
    _wet.radius = c.wetRadius;
    _wet.grow = saturate(this.surge() / Math.max(0.05, c.wetAlong));
    const dry = saturate((this.drainAmount() - c.wetDryDelay) / Math.max(0.02, c.wetDryTime));
    _wet.recede = Easing.inQuad(dry);
    _wet.fade = 1;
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
    _wet.lift = c.wetLift;
    _wet.depth = c.wetDepth;
    _wet.detail = c.wetDetail;
    _wet.speed = c.wetSpeed;
    _wet.flow = c.wetFlow;
    _wet.windAngle = c.wetWindAngle;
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
    this.wet.setVisible(_wet.grow > 0.002 && _wet.recede < 0.999);
    this.wet.update(_wet);

    // The droplet flock: its lead is the lip (the crest's profile only, a clean line).
    this.surface.lipPosition(_liquid, _lip, 0);

    this.droplets.setBasis(this.origin, this.direction, this.side, Math.max(0.2, this.length));
    _drops.count = Math.min(MAX_DROPLETS, Math.round(c.dropCount * g.particleCount));
    _drops.leadMode = LeadPath.LINE;
    _drops.leadS = saturate(this.crestDistance() / Math.max(0.2, this.length));
    _drops.leadRate = 0;
    _drops.leadRise = c.dropRise;
    _drops.handForward = 0;
    _drops.handSide = 0;
    _drops.handHeight = _lip.y + c.dropLift;
    _drops.endHeight = _lip.y + c.dropLift;
    _drops.latticeX = c.dropLatticeX;
    _drops.latticeY = c.dropLatticeY;
    _drops.latticeZ = c.dropLatticeZ;
    _drops.spacingSide = c.dropSpacingSide;
    _drops.spacingUp = c.dropSpacingUp;
    _drops.lag = c.dropLag;
    _drops.jitter = c.dropJitter * g.randomness;
    _drops.churn = c.dropChurn;
    _drops.breathe = c.dropBreathe;
    _drops.breatheRate = c.dropBreatheRate;
    _drops.wander = c.dropWander * g.noiseStrength;
    _drops.wanderScale = c.dropWanderScale * g.noiseFrequency;
    _drops.wanderSpeed = c.dropWanderSpeed * g.noiseSpeed;
    _drops.gather = c.dropGather;
    _drops.size = c.dropSize * g.particleSize;
    _drops.aspect = c.dropAspect;
    _drops.sizeJitter = c.dropSizeJitter * g.randomness;
    _drops.billboard = c.dropBillboard;
    _drops.bank = c.dropBank;
    _drops.bankMax = c.dropBankMax;
    _drops.dihedral = 0;
    _drops.flapRate = 0;
    _drops.curl = c.dropCurl;
    _drops.edgeStretch = c.dropEdgeStretch;
    _drops.edgeGain = c.dropEdgeGain;
    // The reveal takes the droplets out from the back of the flock forward as the sheet
    // drains: spray falling out of the air.
    _drops.reveal = fade;
    _drops.revealSpread = c.dropRevealSpread;
    _drops.silhouette = Silhouette.DROPLET;
    _drops.lit = c.dropLit;
    _drops.tint = c.dropTint;
    _drops.tintJitter = c.dropTintJitter;
    _drops.tintAlong = c.dropTintAlong;
    _drops.opacity = c.dropOpacity * g.opacity;
    _drops.glow = c.dropGlow * g.glow;
    _drops.softFade = c.dropSoftFade;
    this.droplets.setColors(c.colorDropA, c.colorDropB, c.colorDropC, c.colorDropD);
    this.droplets.update(this.age, _drops);
    this.live = this.droplets.count;

    this.spray.setGradient(getColor(c.colorSprayA), getColor(c.colorSprayB), getColor(c.colorSprayC), getColor(c.colorSprayD));
    this.spray.uniforms.uGravity.value.set(0, c.sprayGravity, 0);
    this.spray.uniforms.uSizeScale.value = c.spraySize * g.particleSize * 7;
    this.spray.uniforms.uLifeScale.value = c.sprayLifetime * 0.5 * g.particleLifetime;
    this.spray.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spray.uniforms.uOpacity.value = g.opacity;
    this.spray.uniforms.uGlow.value = 0.5 * g.glow;
    this.spray.uniforms.uTurbulence.value = 0.2 * g.turbulence;

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = c.mistTurbulence * g.turbulence;

    this.clots.setGradient(getColor(c.colorClotA), getColor(c.colorClotB), getColor(c.colorClotC), getColor(c.colorClotD));
    this.clots.uniforms.uGravity.value.set(0, c.clotGravity, 0);
    this.clots.uniforms.uSizeScale.value = c.clotSize * g.particleSize * 7;
    this.clots.uniforms.uLifeScale.value = c.clotLifetime * 0.5 * g.particleLifetime;
    this.clots.uniforms.uSpeedScale.value = g.particleSpeed;
    this.clots.uniforms.uOpacity.value = g.opacity;
  }

  /** Spray, mist and clots shed off the breaking lip. `scale` thins them out once the wave is
   * only draining. */
  private tideFx(dt: number, scale: number): void {
    const c = settings.crimsontide;
    const g = settings.global;
    const time = frame.uTime.value;

    let sprayCount = Math.round(this.sprayEmitter.tick(dt, c.sprayRate * scale) * g.particleCount);
    if (sprayCount > 0) {
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.7).setY(0.7).normalize();
      _emit.speed = c.spraySpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.7;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.75;
      _emit.life = c.sprayLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      // Split across the lip, never all from one point.
      const batches = Math.min(sprayCount, SPRAY_BATCHES);
      const per = Math.ceil(sprayCount / batches);
      while (sprayCount > 0) {
        this.surface.lipPosition(_liquid, _pos, randRange(-1, 1));
        _emit.position = _pos;
        _emit.radius = c.spraySize * 2.5 + 0.08;
        this.spray.emit(Math.min(per, sprayCount), _emit);
        sprayCount -= per;
      }
    }

    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale) * g.particleCount);
    if (mistCount > 0) {
      this.surface.lipPosition(_liquid, _pos, randRange(-0.8, 0.8));
      _emit.position = _pos;
      _emit.radius = c.sheetWidth * 0.22;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.mistSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;
      this.mist.emit(mistCount, _emit);
    }

    const clotCount = Math.round(this.clotEmitter.tick(dt, c.clotRate * scale) * g.particleCount);
    if (clotCount > 0) {
      // Clots come off the back of the crest, where the sheet is slowest.
      this.pointAt(saturate(this.surge() - 0.12), _pos).setY(c.sheetHeight + 0.1);
      _emit.position = _pos;
      _emit.radius = c.sheetWidth * 0.3;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.4).setY(1).normalize();
      _emit.speed = c.clotSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.clotLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 6;
      _emit.tint = null;
      _emit.time = time;
      this.clots.emit(clotCount, _emit);
    }
  }

  /** The wet strip under the crest, laid per metre of front travel so its spacing doesn't
   * depend on the speed. */
  private slickFx(): void {
    const c = settings.crimsontide;
    const step = 1 / Math.max(0.05, c.slickRate);

    while (this.front - this.slickDistance >= step) {
      this.slickDistance += step;
      const s = saturate(this.slickDistance / this.length);
      this.pointAt(s, _pos);
      // Jittered across the line so the marks don't read as a row of coins.
      const wander = c.sheetWidth * 0.22;
      _pos.x += this.side.x * randRange(-wander, wander);
      _pos.z += this.side.z * randRange(-wander, wander);

      this.ctx.decals.spawn(DecalType.FOAM, _pos, {
        radius: c.slickRadius * randRange(0.75, 1.25),
        life: c.slickLife,
        intensity: c.slickIntensity,
        colorA: getColor(c.colorSlickA),
        colorB: getColor(c.colorSlickB),
        height: 0.014,
      });
    }
  }

  onTravel(dt: number): void {
    this.sync(1);

    // The light rides the lip, not the floor under it.
    this.surface.lipPosition(_liquid, this.position, 0);

    this.tideFx(dt, 1);
    this.slickFx();

    this.ctx.shake.rumble(settings.crimsontide.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.crimsontide;
    const g = settings.global;
    const time = frame.uTime.value;

    this.surface.lipPosition(_liquid, _lip, 0);
    this.pointAt(1, _pos);

    // The sheet of blood thrown up where it dumps: a splash dome with almost no body.
    this.ctx.bursts.spawn(BurstMode.WATER, _lip, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.4,
      displace: 0.7,
      squash: 0.55,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that runs out across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.55,
      width: 0.07,
      intensity: 0.8,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // A wide slick where the tide dumped.
    this.ctx.decals.spawn(DecalType.FOAM, _pos, {
      radius: c.slickRadius * 2.1,
      life: c.slickLife * 1.5,
      intensity: c.slickIntensity * 1.2,
      colorA: getColor(c.colorSlickA),
      colorB: getColor(c.colorSlickB),
      height: 0.015,
    });

    // Ring the sheet (the packets are fractions of the half-extents and a timestamp).
    const packets = Math.max(0, Math.round(c.burstRipples));
    const frontU = _liquid.waveFront * 2 - 1;
    for (let i = 0; i < packets; i++) {
      this.surface.ripple(frontU, randRange(-0.8, 0.8), randRange(0.6, 1.2), this.age);
    }

    // Spray and clots thrown out of the break.
    _emit.position = _lip;
    _emit.radius = c.sheetWidth * 0.3;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.6).setY(0.8).normalize();
    _emit.speed = c.spraySpeed * 2.1;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.13;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sprayLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.spray.emit(Math.round(c.burstSpray * g.particleCount), _emit);

    _emit.position = _pos;
    _emit.radius = c.sheetWidth * 0.35;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.35).setY(1).normalize();
    _emit.speed = c.clotSpeed * 1.7;
    _emit.size = 0.12;
    _emit.life = c.clotLifetime * 1.3;
    _emit.spin = 9;
    this.clots.emit(Math.round(c.burstClots * g.particleCount), _emit);

    _emit.speed = c.mistSpeed * 2.4;
    _emit.spread = 1.0;
    _emit.size = 1.2;
    _emit.life = c.mistLifetime * 1.2;
    _emit.spin = 0.4;
    this.mist.emit(Math.round(34 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // `t` runs 0..1 while the crest breaks, then 1..2 while the sheet drains: the water hangs
    // and then goes.
    const fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));
    this.sync(fade);

    this.surface.lipPosition(_liquid, this.position, 0);

    // The break is the loudest beat; the drain is nearly silent.
    this.tideFx(dt, t <= 1 ? 1.35 * (1 - 0.4 * t) : fade * 0.22);
  }

  onDestroy(): void {
    this.live = 0;
    this.surface.reset();
    this.droplets.reset();
    this.wet.setVisible(false);
    this.wet.clearMarks();
  }

  dispose(): void {
    this.surface.dispose();
    this.wet.dispose();
    this.droplets.dispose();
    super.dispose();
  }
}
