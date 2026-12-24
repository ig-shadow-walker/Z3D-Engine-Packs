// Undertow (the reference's abilities/tide/UndertowAbility.js): a whirlpool opens on the floor
// and drags everything into its eye. A pool of water spins up into a vortex: a free vortex with
// a sink, whose flow is `drain / r` inward and `swirl / r` around, and every moving part reads
// that one field. The pool's foam is advected by it, the caustic net on the floor is bound to
// the pool's height field, and a flock of debris rides the spiral the field draws, sinking as it
// nears the eye.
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
import { Caustics, CausticShape, CausticSource, causticsParams } from "../../vfx/caustics";
import { LiquidMode, LiquidSurface, liquidParams } from "../../vfx/liquid_surface";
import { LeadPath, Silhouette, Swarm, swarmParams } from "../../vfx/swarm";

const TAU = Math.PI * 2;

/** The most bits of debris in the flock (`debrisCount` is held to it). */
const MAX_DEBRIS = 320;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _vel = new THREE.Vector3();
const _lead = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _anchor = new THREE.Vector3();
const _netCentre = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
/** The vortex's velocity at a radius: inward (negative) and around, metres a second. */
const _flow = { radial: 0, tangential: 0, speed: 0 };

// What the shared modules read, refilled every frame.
const _liquid = liquidParams();
const _net = causticsParams();
const _drops = swarmParams();
_net.centre = _netCentre;

export default class Undertow extends Ability {
  private debris!: Swarm;
  private net!: Caustics;
  private surface!: LiquidSurface;
  private spume!: ParticleSystem;
  private mist!: ParticleSystem;
  private grit!: ParticleSystem;
  private spumeEmitter!: RateEmitter;
  private mistEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;
  private rippleEmitter!: RateEmitter;
  private rimEmitter!: RateEmitter;
  /** Rolled for each cast so no two pools open the same way. */
  private seed = 0;
  /** Debris drawn last frame. */
  private live = 0;

  createShaders(): void {
    // The debris: a wet chip is a dark body, not a spark.
    this.debris = new Swarm(this, { capacity: MAX_DEBRIS, silhouette: Silhouette.DROPLET, additive: false, renderOrder: 7 });

    // The net: a DISC, sized off the rim.
    this.net = new Caustics(this.group, {
      source: CausticSource.WAVE,
      shape: CausticShape.DISC,
      additive: true,
      depthTest: true,
      renderOrder: 6,
      name: "Undertow:net",
    });

    this.surface = new LiquidSurface({
      segments: 96,
      mode: LiquidMode.POOL,
      depthWrite: true,
      doubleSide: true,
      renderOrder: 9,
      name: "Undertow:pool",
    });
    this.group.add(this.surface.object3D);

    // One height field, two consumers: the bound numbers belong to the pool.
    this.net.bindSource(this.surface.uniforms);

    this.seed = 0;
    this.live = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Spume: the froth thrown off the rim.
    this.spume = particles.get("undertow.spume", { capacity: 1600, shape: ParticleShape.SOFT, additive: false, lit: true, softFade: 0.3 });
    this.spume.uniforms.uDrag.value = 1.1;
    this.spume.uniforms.uEndSize.value = 0.55;
    this.spume.uniforms.uSizeIn.value = 0.03;
    this.spume.uniforms.uFadeIn.value = 0.05;
    this.spume.uniforms.uFadeOut.value = 0.5;

    // The haze over the eye.
    this.mist = particles.get("undertow.mist", { capacity: 1100, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.mist.uniforms.uDrag.value = 1.9;
    this.mist.uniforms.uEndSize.value = 2.5;
    this.mist.uniforms.uSizeIn.value = 0.14;
    this.mist.uniforms.uFadeIn.value = 0.2;
    this.mist.uniforms.uFadeOut.value = 0.35;

    // Grit: what the flow drags along the bottom.
    this.grit = particles.get("undertow.grit", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.9;
    this.grit.uniforms.uEndSize.value = 0.7;
    this.grit.uniforms.uFadeOut.value = 0.6;

    this.spumeEmitter = new RateEmitter();
    this.mistEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
    this.rippleEmitter = new RateEmitter();
    this.rimEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  /** The vortex turns. */
  get impactDuration(): number {
    return Math.max(0.05, settings.undertow.pullTime * settings.global.lifetime);
  }

  /** Then the pool closes. */
  get fadeDuration(): number {
    return Math.max(0.05, settings.undertow.closeTime);
  }

  lightShimmer(): number {
    return 0.86 + 0.14 * Math.sin(this.age * 2.1);
  }

  /** The free vortex at `radius`, held flat inside the core. */
  private flowAt(radius: number, out: typeof _flow): typeof _flow {
    const c = settings.undertow;
    const r = Math.max(radius, Math.max(c.coreRadius, 0.01));
    out.radial = -c.drain / r;
    out.tangential = c.swirl / r;
    out.speed = Math.hypot(out.radial, out.tangential);
    return out;
  }

  /** The vortex's velocity at a world point, scaled by how far it has spun up. */
  private flowVectorAt(point: THREE.Vector3, centre: THREE.Vector3, out: THREE.Vector3): THREE.Vector3 {
    let dx = point.x - centre.x;
    let dz = point.z - centre.z;
    const r = Math.hypot(dx, dz);
    if (r < 1e-4) {
      dx = 1;
      dz = 0;
    } else {
      dx /= r;
      dz /= r;
    }
    this.flowAt(r, _flow);
    const k = this.spin();
    out.set((dx * _flow.radial - dz * _flow.tangential) * k, 0, (dz * _flow.radial + dx * _flow.tangential) * k);
    return out;
  }

  /** Seconds since the vortex began to turn (it turns from the impact on). */
  private vortexClock(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.IMPACT) return this.impactTime;
    return this.impactDuration + this.fadeTime;
  }

  /** 0..1 how far the vortex has spun up. */
  private spin(): number {
    const c = settings.undertow;
    const ramp = Math.max(c.spinUp, 1e-3) * this.impactDuration;
    return saturate(this.vortexClock() / ramp);
  }

  /** The integral of `spin` over the vortex clock: how far a body carried by the field has
   * travelled in "full-speed seconds". */
  private flowTime(): number {
    const c = settings.undertow;
    const t = this.vortexClock();
    const T = Math.max(c.spinUp, 1e-3) * this.impactDuration;
    return t < T ? (t * t) / (2 * T) : t - T * 0.5;
  }

  /** The pool's edge in metres now. */
  private rimRadius(): number {
    const c = settings.undertow;
    return Math.max(c.zoneRadius * this.fillNow(), Math.max(c.coreRadius, 0.01) * 1.5);
  }

  /** Seconds for a body released at the rim to reach the core. */
  private fallTime(): number {
    const c = settings.undertow;
    const r0 = this.rimRadius();
    return Math.max((r0 * r0) / (2 * Math.max(c.drain, 1e-3)), 0.05);
  }

  /** The radius of a body released at the rim `t` seconds ago (`r dr/dt = -drain`). */
  private radiusAt(t: number): number {
    const c = settings.undertow;
    const r0 = this.rimRadius();
    const core = Math.max(c.coreRadius, 0.01);
    return Math.sqrt(Math.max(r0 * r0 - 2 * Math.max(c.drain, 1e-3) * t, core * core));
  }

  /** The angle it has turned through by then (a logarithmic spiral). */
  private angleAt(t: number): number {
    const c = settings.undertow;
    const b = c.swirl / Math.max(c.drain, 1e-3);
    return b * Math.log(this.rimRadius() / this.radiusAt(t));
  }

  /** 0..1 how far the pool has opened. */
  private openNow(): number {
    const c = settings.undertow;
    if (this.phase === AbilityPhase.TRAVEL) return Math.pow(saturate(this.u), Math.max(c.openCurve, 0.05));
    return 1;
  }

  /** 0..1 through the closing. */
  private closeNow(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / this.fadeDuration);
  }

  private fillNow(): number {
    const c = settings.undertow;
    return saturate(c.poolFill * this.openNow() * (1 - Easing.inQuad(this.closeNow())));
  }

  /** The eye: it runs out to the target with the cast, then stays. */
  private eyePoint(out: THREE.Vector3): THREE.Vector3 {
    const s = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    return this.pointAt(s, out);
  }

  onSpawn(): void {
    this.spumeEmitter.reset();
    this.mistEmitter.reset();
    this.gritEmitter.reset();
    this.rippleEmitter.reset();
    this.rimEmitter.reset();
    this.live = 0;

    this.surface.clearRipples();
    this.net.reset();

    this.seed = rand() * 100;
    this.debris.roll(this.seed);

    this.sync(1);
  }

  /** Reads the pool, the net and the debris from the settings and gives them to their modules.
   * The pool is updated before the net, which reads the pool's numbers. `fade` is 1 while the
   * vortex turns, going to 0 as it closes. */
  private sync(fade: number): void {
    const c = settings.undertow;
    const g = settings.global;
    const fill = this.fillNow();
    const rim = this.rimRadius();
    const gate = this.spin();

    this.eyePoint(_anchor);
    _anchor.y = c.poolHeight;
    this.surface.setPlacement(_anchor, this.direction, _up);

    _liquid.sizeX = Math.max(0.4, c.zoneRadius * 2);
    _liquid.sizeZ = _liquid.sizeX;
    _liquid.fill = fill;
    _liquid.round = c.poolRound;
    _liquid.edgeSoft = c.poolEdge;
    _liquid.edgeNoise = c.poolRagged;
    _liquid.edgeScale = c.poolRaggedScale;
    _liquid.seed = this.seed;
    _liquid.opacity = c.poolOpacity * fade * g.opacity;
    _liquid.contactFade = c.contactFade;
    _liquid.crestHeight = 0;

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

    // The flow the foam is advected by, sampled at a fraction of the rim.
    this.flowAt(rim * c.flowSampleAt, _flow);
    _liquid.flowAngle = Math.atan2(-_flow.tangential, _flow.radial);
    _liquid.flowSpeed = _flow.speed * gate;
    _liquid.flowRadial = _flow.radial * gate;
    _liquid.flowRadialFall = c.radialFall;
    _liquid.flowEddy = Math.abs(_flow.tangential) * c.eddyShare * gate;
    _liquid.flowEddyScale = g.noiseFrequency / Math.max(rim, 0.2);
    _liquid.flowEddySpeed = (Math.abs(_flow.tangential) / Math.max(rim * c.flowSampleAt, 0.05) / TAU) * gate * g.noiseSpeed;
    // A pool has no slope to run down; the vortex is the flow.
    _liquid.flowGravity = 0;

    _liquid.foam = c.foam * gate;
    _liquid.foamScale = c.foamScale * g.noiseFrequency;
    _liquid.foamSharp = c.foamSharp;
    _liquid.foamCrest = c.foamCrest;
    _liquid.foamSpeed = c.foamSpeed;
    // The froth's speed gate (these are the crust's numbers too; the crust is off).
    _liquid.crustForm = c.foamGateLow;
    _liquid.crustBreak = Math.max(c.foamGateHigh, c.foamGateLow + 0.01);
    // Not gated by `crust`: water is not lit from inside.
    _liquid.meltGlow = 0;
    _liquid.seamGlow = 0;

    _liquid.poolDepth = c.poolDepth;
    _liquid.depthTint = c.depthTint;
    _liquid.translucency = c.translucency;
    _liquid.ambient = c.ambient;
    _liquid.specular = c.specular;
    _liquid.shininess = c.shininess;
    _liquid.fresnel = c.fresnel * g.fresnel;
    _liquid.envIntensity = c.envIntensity;
    _liquid.skyIntensity = c.skyIntensity;
    _liquid.glow = c.glow * g.glow;
    _liquid.normalEps = c.normalEps;
    _liquid.colorDeep = c.colorDeep;
    _liquid.colorShallow = c.colorShallow;
    _liquid.colorFoam = c.colorFoam;
    _liquid.colorSpec = c.colorSpec;
    _liquid.colorSky = c.colorSky;

    this.surface.visible = _liquid.opacity > 0.002 && fill > 0.002;
    this.surface.update(this.age, _liquid);

    // The net, centred on the pool in the pool's own frame.
    _netCentre.copy(_anchor).setY(0);
    _net.yaw = Math.atan2(-this.direction.z, this.direction.x);
    _net.height = c.netHeight;
    _net.radius = Math.max(0.2, rim * c.netReach);
    _net.fade = fade;
    _net.depth = Math.max(0, c.poolHeight + c.netDepthBias);
    _net.ior = c.netIor;
    _net.dispersion = c.netDispersion;
    _net.sampleStep = c.netStep;
    _net.absorb = c.netAbsorb;
    _net.foldFloor = c.netFoldFloor;
    _net.threshold = c.netThreshold;
    _net.gain = c.netGain;
    _net.sharpness = c.netSharp;
    _net.rolloff = c.netRolloff;
    _net.penumbra = c.netPenumbra;
    _net.wash = c.netWash;
    _net.fringeAt = c.netFringeAt;
    _net.emissive = c.netEmissive;
    _net.opacity = c.netOpacity;
    _net.depthFade = c.netDepthFade;
    _net.additive = true;
    _net.colorNet = c.colorNet;
    _net.colorFringe = c.colorFringe;
    _net.colorWash = c.colorWash;
    _net.noiseStrength = g.noiseStrength;
    _net.noiseFrequency = g.noiseFrequency;
    _net.noiseSpeed = g.noiseSpeed;
    _net.opacityScale = g.opacity;
    this.net.setVisible(fade > 0.002 && fill > 0.002);
    this.net.update(_net);

    // The debris: one body's trip from the rim to the core, looped every `fallTime`; the
    // flock's lattice spreads it along the spiral.
    const fall = this.fallTime();
    const phase = this.flowTime() % fall;
    const along = saturate(phase / fall);
    const radius = this.radiusAt(phase);
    const angle = this.angleAt(phase);
    this.flowAt(radius, _flow);
    const omega = _flow.tangential / Math.max(radius, 0.01);

    this.debris.setBasis(this.origin, this.direction, this.side, Math.max(0.2, this.length));
    _drops.count = Math.min(MAX_DEBRIS, Math.round(c.debrisCount * g.particleCount));
    _drops.leadMode = LeadPath.ORBIT;
    // One turn per unit of `leadS`, so `leadS` is the angle in turns.
    _drops.orbitTurns = 1;
    _drops.leadS = angle / TAU;
    _drops.leadRate = (omega / TAU) * gate;
    _drops.orbitRadius = radius;
    _drops.endHeight = c.poolHeight;
    _drops.orbitHeight = -lerp(c.debrisSinkRim, c.debrisSinkCore, saturate(1 - radius / Math.max(rim, 0.05)));
    _drops.handForward = 0;
    _drops.handSide = 0;
    _drops.handHeight = c.poolHeight;
    _drops.leadRise = 0;
    _drops.latticeX = c.debrisLatticeX;
    _drops.latticeY = c.debrisLatticeY;
    _drops.latticeZ = c.debrisLatticeZ;
    _drops.spacingSide = c.debrisSpacingSide;
    _drops.spacingUp = c.debrisSpacingUp;
    _drops.lag = c.debrisLag;
    _drops.jitter = c.debrisJitter * g.randomness;
    _drops.churn = c.debrisChurn;
    _drops.breathe = c.debrisBreathe;
    _drops.breatheRate = c.debrisBreatheRate;
    _drops.wander = c.debrisWander * g.noiseStrength;
    _drops.wanderScale = c.debrisWanderScale * g.noiseFrequency;
    _drops.wanderSpeed = c.debrisWanderSpeed * g.noiseSpeed;
    _drops.gather = c.debrisGather;
    _drops.size = c.debrisSize * g.particleSize;
    _drops.aspect = c.debrisAspect;
    _drops.sizeJitter = c.debrisSizeJitter * g.randomness;
    _drops.billboard = c.debrisBillboard;
    _drops.bank = c.debrisBank;
    _drops.bankMax = c.debrisBankMax;
    _drops.dihedral = 0;
    _drops.flapRate = 0;
    _drops.curl = c.debrisCurl;
    _drops.edgeStretch = c.debrisEdgeStretch;
    _drops.edgeGain = c.debrisEdgeGain;
    _drops.reveal =
      saturate(along / Math.max(c.debrisFadeIn, 0.01)) *
      (1 - saturate((along - (1 - c.debrisFadeOut)) / Math.max(c.debrisFadeOut, 0.01))) *
      fade *
      gate;
    _drops.revealSpread = c.debrisRevealSpread;
    _drops.silhouette = Silhouette.DROPLET;
    _drops.lit = c.debrisLit;
    _drops.tint = c.debrisTint;
    _drops.tintJitter = c.debrisTintJitter;
    _drops.tintAlong = c.debrisTintAlong;
    _drops.opacity = c.debrisOpacity * g.opacity;
    _drops.glow = c.debrisGlow * g.glow;
    _drops.softFade = c.debrisSoftFade;
    this.debris.setColors(c.colorDebrisA, c.colorDebrisB, c.colorDebrisC, c.colorDebrisD);
    this.debris.update(this.age, _drops);
    this.live = this.debris.count;

    this.spume.setGradient(getColor(c.colorSpumeA), getColor(c.colorSpumeB), getColor(c.colorSpumeC), getColor(c.colorSpumeD));
    this.spume.uniforms.uGravity.value.set(0, c.spumeGravity, 0);
    this.spume.uniforms.uSizeScale.value = c.spumeSize * g.particleSize * 7;
    this.spume.uniforms.uLifeScale.value = c.spumeLifetime * 0.5 * g.particleLifetime;
    this.spume.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spume.uniforms.uOpacity.value = g.opacity;
    this.spume.uniforms.uGlow.value = 0.45 * g.glow;
    this.spume.uniforms.uTurbulence.value = 0.25 * g.turbulence;

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = c.mistTurbulence * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = c.gritLifetime * 0.5 * g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;
  }

  /** Spume thrown off the rim and carried by the flow, grit dragged along the bottom, mist over
   * the eye, ripples where the debris is and foam marks round the rim. `scale` thins them out
   * while the pool opens and closes. */
  private vortexFx(dt: number, scale: number): void {
    const c = settings.undertow;
    const g = settings.global;
    const time = frame.uTime.value;
    const rim = this.rimRadius();

    this.eyePoint(_centre).setY(c.poolHeight);
    const eyeX = _centre.x;
    const eyeZ = _centre.z;

    let spumeCount = Math.round(this.spumeEmitter.tick(dt, c.spumeRate * scale) * g.particleCount);
    if (spumeCount > 0) {
      _emit.speedVariance = 0.6;
      _emit.spread = 0.35;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.spumeLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      _emit.radius = 0.25;

      const batches = Math.min(spumeCount, 4);
      const per = Math.ceil(spumeCount / batches);
      while (spumeCount > 0) {
        const a = rand() * TAU;
        const r = rim * c.spumeAt * randRange(0.85, 1.05);
        _pos.set(eyeX + Math.cos(a) * r, c.poolHeight + 0.05, eyeZ + Math.sin(a) * r);
        _emit.position = _pos;
        this.flowVectorAt(_pos, _centre, _vel);
        const carried = _vel.length();
        _emit.direction = _dir.copy(_vel).setY(carried * 0.25 + 0.4).normalize();
        _emit.speed = carried + c.spumeSpeed;
        this.spume.emit(Math.min(per, spumeCount), _emit);
        spumeCount -= per;
      }
    }

    const gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate * scale) * g.particleCount);
    if (gritCount > 0) {
      const a = rand() * TAU;
      const r = lerp(c.coreRadius, rim, rand());
      _pos.set(eyeX + Math.cos(a) * r, c.poolHeight - c.debrisSinkRim, eyeZ + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = 0.3;
      this.flowVectorAt(_pos, _centre, _vel);
      const carried = _vel.length();
      _emit.direction = _dir.copy(_vel).setY(-0.15).normalize();
      _emit.speed = carried + c.gritSpeed;
      _emit.speedVariance = 0.5;
      _emit.spread = 0.3;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.08;
      _emit.sizeVariance = 0.7;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 5;
      _emit.tint = null;
      _emit.time = time;
      this.grit.emit(gritCount, _emit);
    }

    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale) * g.particleCount);
    if (mistCount > 0) {
      this.eyePoint(_pos).setY(c.poolHeight + 0.1);
      _emit.position = _pos;
      _emit.radius = rim * 0.45;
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

    // The water rings where the debris is: the net has bound the same packets.
    const packets = this.rippleEmitter.tick(dt, c.rippleRate * scale);
    if (packets > 0) {
      this.debris.leadPoint(_lead);
      for (let i = 0; i < packets; i++) {
        this.surface.rippleAtWorld(_lead, randRange(0.5, 1.1), this.age);
      }
    }

    // Foam left round the rim.
    const marks = this.rimEmitter.tick(dt, c.rimRate * scale);
    for (let i = 0; i < marks; i++) {
      const a = rand() * TAU;
      const r = rim * randRange(0.9, 1.12);
      _pos.set(eyeX + Math.cos(a) * r, 0, eyeZ + Math.sin(a) * r);
      this.ctx.decals.spawn(DecalType.FOAM, _pos, {
        radius: c.rimRadius * randRange(0.7, 1.3),
        life: c.rimLife,
        intensity: c.rimIntensity,
        colorA: getColor(c.colorRimA),
        colorB: getColor(c.colorRimB),
        height: 0.012,
      });
    }
  }

  onTravel(dt: number): void {
    this.sync(1);
    this.eyePoint(this.position).setY(settings.undertow.poolHeight + settings.undertow.lightHeight);
    this.vortexFx(dt, this.openNow());
  }

  onImpact(): void {
    const c = settings.undertow;
    const g = settings.global;
    const time = frame.uTime.value;

    // The water heaving up as the eye opens.
    this.eyePoint(_pos).setY(c.poolHeight);
    this.ctx.bursts.spawn(BurstMode.WATER, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.5,
      displace: 0.7,
      squash: 0.5,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.eyePoint(_pos);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.55,
      width: 0.06,
      intensity: 0.9,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    this.ctx.shake.add(c.openShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.openFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;

    // Spume up out of the eye, grit down into it.
    _emit.position = _pos;
    _emit.radius = this.rimRadius() * 0.5;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.spumeSpeed * 3.5;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.8;
    _emit.life = c.spumeLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.spume.emit(Math.round(c.burstSpume * g.particleCount), _emit);

    _emit.direction = _dir.set(0, -0.4, 0).normalize();
    _emit.speed = c.gritSpeed * 3;
    _emit.spread = 1.0;
    _emit.size = 0.09;
    _emit.life = c.gritLifetime * 1.2;
    _emit.spin = 6;
    this.grit.emit(Math.round(c.burstGrit * g.particleCount), _emit);

    // A ring of packets round the eye.
    const packets = Math.max(0, Math.round(c.burstRipples));
    for (let i = 0; i < packets; i++) {
      const a = (i / Math.max(packets, 1)) * TAU;
      const r = randRange(0.25, 0.7);
      this.surface.ripple(Math.cos(a) * r, Math.sin(a) * r, randRange(0.7, 1.2), this.age);
    }
  }

  onFade(dt: number, t: number): void {
    // `t` runs 0..1 while the vortex turns, then 1..2 while the pool closes.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.sync(fade);
    this.eyePoint(this.position).setY(settings.undertow.poolHeight + settings.undertow.lightHeight);
    this.vortexFx(dt, t <= 1 ? 1 : fade * 0.5);
    if (t <= 1) {
      this.ctx.shake.rumble(settings.undertow.rumble * settings.global.cameraShake, dt);
    }
  }

  onDestroy(): void {
    this.live = 0;
    this.surface.reset();
    this.debris.reset();
    this.net.setVisible(false);
  }

  dispose(): void {
    this.surface.dispose();
    this.net.dispose();
    this.debris.dispose();
    super.dispose();
  }
}
