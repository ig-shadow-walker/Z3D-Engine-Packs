// Magma Fount (the reference's abilities/flame/MagmaAbility.js): a molten pool torn open in the
// floor with a fount playing out of the middle of it. The floor swells and splits, the fount runs
// for a long hold, then it cools: the crust closes over, the seams dim, and the last thing left
// is the heat coming off a black slab.
//
// The pool is a live LiquidSurface whose crust is a function of how fast its skin moves: a blob
// landing puts a ripple in it, the ripple steepens the slope, the slope feeds the flow, and the
// skin tears open along the ripple front. The cool takes the flow away and the crust closes on
// its own. The fount is one Projectile, the shimmer one HEAT DistortionField.
//
// A cast keeps a seed and the moment the floor split.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createAsteroidGeometry } from "../../geometry";
import { magmaBlobShape, syncMagmaBlob } from "../../materials/magma_blob";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { LiquidMode, LiquidSurface, liquidParams } from "../../vfx/liquid_surface";
import { FlightMode, Projectile, Stagger, projectileParams } from "../../vfx/projectile";

/** The most blobs (`blobs` is held to it). */
const MAX_BLOBS = 48;
/** The pool's grid resolution. */
const POOL_SEGMENTS = 108;

const _liq = liquidParams();
const _proj = projectileParams();
const _haze: DistortionParams = {};
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _hit = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

export default class Magma extends Ability {
  private pool!: LiquidSurface;
  private blobs!: Projectile;
  private haze!: DistortionField;
  private spatter!: ParticleSystem;
  private cinders!: ParticleSystem;
  private smoke!: ParticleSystem;
  private spatterEmitter!: RateEmitter;
  private cinderEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  /** Rolled for each cast: the pool's noise and the fount's dice. */
  private seed = 0;
  /** The cast's age when the floor split. */
  private foundAt = 0;
  /** Blobs drawn last frame. */
  private live = 0;
  /** 0..1 how hard the fount plays, worked out once a frame in `sync`. */
  private fountGate = 0;

  createShaders(): void {
    // The pool: a heightfield is a solid, so its crests hide its far side.
    this.pool = new LiquidSurface({ segments: POOL_SEGMENTS, mode: LiquidMode.POOL, depthWrite: true, doubleSide: true, renderOrder: 3, name: "magma.pool" });
    this.group.add(this.pool.object3D);

    // The fount. The geometry is a factory: the Projectile rebuilds it whenever `shapeKey()` moves.
    this.blobs = new Projectile(this, {
      capacity: MAX_BLOBS,
      geometry: () => {
        const c = settings.magma;
        // No cuts and no craters: a blob of melt has no flat faces.
        return createAsteroidGeometry({ seed: 7, detail: c.blobDetail, lumpiness: c.blobLumpiness, noiseScale: c.blobNoiseScale, roughness: c.blobRoughness, cuts: 0, craters: 0 });
      },
      shapeKey: () => {
        const c = settings.magma;
        return `${Math.round(c.blobDetail)}|${c.blobLumpiness}|${c.blobNoiseScale}|${c.blobRoughness}`;
      },
      shape: magmaBlobShape,
      trail: true,
      trailNodes: 26,
      trailAdditive: true,
      renderOrder: 6,
      castShadow: false,
    });

    // The shimmer (HEAT stands upright).
    this.haze = new DistortionField({ mode: DistortionMode.HEAT, name: "magma.haze" });
    this.group.add(this.haze.object3D);
    this.shapes.push(...this.haze.shapes);

    this.seed = 0;
    this.foundAt = 0;
    this.live = 0;
    this.fountGate = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Droplets thrown off the fount and every landing: the melt in the air, as light.
    this.spatter = particles.get("magma.spatter", { capacity: 3000, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.35 });
    this.spatter.uniforms.uDrag.value = 1.2;
    this.spatter.uniforms.uEndSize.value = 0.25;
    this.spatter.uniforms.uSizeIn.value = 0.05;
    this.spatter.uniforms.uFadeIn.value = 0.05;
    this.spatter.uniforms.uFadeOut.value = 0.5;

    // Chips that have already chilled: solid rock against the glow.
    this.cinders = particles.get("magma.cinders", { capacity: 1400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.cinders.uniforms.uDrag.value = 0.35;
    this.cinders.uniforms.uEndSize.value = 0.7;
    this.cinders.uniforms.uFadeOut.value = 0.65;

    this.smoke = particles.get("magma.smoke", { capacity: 1800, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.smoke.uniforms.uDrag.value = 2.0;
    this.smoke.uniforms.uEndSize.value = 3.4;
    this.smoke.uniforms.uSizeIn.value = 0.16;
    this.smoke.uniforms.uFadeIn.value = 0.22;
    this.smoke.uniforms.uFadeOut.value = 0.3;

    this.spatterEmitter = new RateEmitter();
    this.cinderEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  /** The long hold: the fount runs for the whole of it. */
  get impactDuration(): number {
    return Math.max(0.1, settings.magma.lifetime * settings.global.lifetime);
  }

  /** The cool. */
  get fadeDuration(): number {
    return Math.max(0.1, settings.magma.fadeTime);
  }

  /** A slow, heavy gutter. */
  lightShimmer(): number {
    const c = settings.magma;
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const noise = Math.abs(Math.sin(step * 127.1) * 43758.5453) % 1;
    return 1 - saturate(c.lightFlicker) * noise;
  }

  /** The centre of the footprint, the far end of the aimed line. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** 0..1 how far the pool has opened: only the swelling while the cast travels. */
  private fill(): number {
    const c = settings.magma;
    if (this.phase === AbilityPhase.TRAVEL) return saturate(c.preFill) * this.u;
    const open = Easing.outCubic(saturate(this.impactTime / Math.max(0.02, c.swellTime)));
    return lerp(saturate(c.preFill), 1, open);
  }

  /** 0..1 how far the flow has died: zero until the fade. */
  private cool(): number {
    const c = settings.magma;
    return Easing.inOutCubic(saturate(this.fadeTime / Math.max(0.05, c.coolTime)));
  }

  /** 0..1 how hard the fount plays. */
  private fount(): number {
    const c = settings.magma;
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    const ramp = saturate((this.age - this.foundAt) / Math.max(0.02, c.fountRamp));
    return ramp * (1 - this.cool());
  }

  onSpawn(): void {
    this.spatterEmitter.reset();
    this.cinderEmitter.reset();
    this.smokeEmitter.reset();
    this.foundAt = 0;
    this.live = 0;

    this.seed = rand() * 100;
    this.blobs.reset();
    this.blobs.roll(this.seed);
    this.pool.reset();
    this.pool.visible = true;
    this.haze.visible = true;

    this.sync();
  }

  /** The pool, the fount and the shimmer from the live settings. The order (pool, then blobs,
   * then the ripples the landings raise) matters: a ripple is measured against this frame's pool. */
  private sync(): void {
    const c = settings.magma;
    const g = settings.global;

    const cool = this.cool();
    const fount = this.fount();
    const flowing = 1 - cool;

    this.centrePoint(_centre);

    // The pool.
    _centre.y = c.poolHeight;
    this.pool.setPlacement(_centre, this.direction, _up);
    _centre.y = 0;

    _liq.sizeX = c.zoneRadius * 2;
    _liq.sizeZ = c.zoneRadius * 2;
    _liq.fill = this.fill();
    _liq.round = c.round;
    _liq.edgeSoft = c.edgeSoft;
    _liq.edgeNoise = c.edgeNoise;
    _liq.edgeScale = c.edgeScale;
    _liq.seed = this.seed;
    _liq.opacity = c.poolOpacity * g.opacity;
    _liq.contactFade = c.contactFade;

    // The swell dies with the flow but never entirely.
    const swell = lerp(1, 0.35, cool);
    _liq.waveAmpA = c.waveAmpA * swell;
    _liq.waveAmpB = c.waveAmpB * swell;
    _liq.waveAmpC = c.waveAmpC * swell;
    _liq.waveAmpD = c.waveAmpD * swell;
    _liq.waveLengthA = c.waveLengthA;
    _liq.waveLengthB = c.waveLengthB;
    _liq.waveLengthC = c.waveLengthC;
    _liq.waveLengthD = c.waveLengthD;
    _liq.waveSpeedA = c.waveSpeedA * flowing;
    _liq.waveSpeedB = c.waveSpeedB * flowing;
    _liq.waveSpeedC = c.waveSpeedC * flowing;
    _liq.waveSpeedD = c.waveSpeedD * flowing;
    _liq.waveAngleA = c.waveAngleA;
    _liq.waveAngleB = c.waveAngleB;
    _liq.waveAngleC = c.waveAngleC;
    _liq.waveAngleD = c.waveAngleD;
    _liq.steepness = c.steepness;

    _liq.chop = c.chop * swell;
    _liq.chopScale = c.chopScale * g.noiseFrequency;
    _liq.chopSpeed = c.chopSpeed * g.noiseSpeed * flowing;
    _liq.detail = c.detail;
    _liq.detailScale = c.detailScale * g.noiseFrequency;
    _liq.detailSpeed = c.detailSpeed * g.noiseSpeed;

    _liq.rippleAmp = c.rippleAmp;
    _liq.rippleSpeed = c.rippleSpeed;
    _liq.rippleLength = c.rippleLength;
    _liq.rippleWidth = c.rippleWidth;
    _liq.rippleDecay = c.rippleDecay;
    _liq.rippleSpread = c.rippleSpread;

    _liq.flowAngle = c.flowAngle;
    _liq.flowSpeed = c.flowSpeed * flowing;
    _liq.flowRadial = c.flowRadial * flowing;
    _liq.flowRadialFall = c.flowRadialFall;
    _liq.flowEddy = c.flowEddy * flowing;
    _liq.flowEddyScale = c.flowEddyScale * g.noiseFrequency;
    _liq.flowEddySpeed = c.flowEddySpeed * g.noiseSpeed;
    // Left alone by the cool: a landing blob's ripple tears the skin until the surface stops.
    _liq.flowGravity = c.flowGravity;

    _liq.crust = c.crust;
    _liq.crustForm = c.crustForm;
    _liq.crustBreak = c.crustBreak;
    _liq.crustFormTime = c.crustFormTime;
    _liq.crackScale = c.crackScale * g.noiseFrequency;
    _liq.crackStretch = c.crackStretch;
    _liq.crackWidth = c.crackWidth;
    _liq.crustAdvect = c.crustAdvect;
    _liq.crustPeriod = c.crustPeriod;
    _liq.crustBump = c.crustBump;
    _liq.seamGlow = c.seamGlow * flowing * g.glow;
    _liq.meltGlow = c.meltGlow * flowing * g.glow;

    _liq.poolDepth = c.poolDepth;
    _liq.depthTint = c.depthTint;
    _liq.translucency = c.translucency;
    _liq.ambient = c.ambient;
    _liq.specular = c.specular;
    _liq.shininess = c.shininess;
    _liq.fresnel = c.fresnel * g.fresnel;
    _liq.envIntensity = c.envIntensity;
    _liq.skyIntensity = c.skyIntensity;
    _liq.emissive = c.emissive * flowing;
    _liq.glow = c.poolGlow * g.glow;
    _liq.normalEps = c.normalEps;

    _liq.colorDeep = c.colorDeep;
    _liq.colorShallow = c.colorShallow;
    _liq.colorCrust = c.colorCrust;
    _liq.colorSeam = c.colorSeam;
    _liq.colorHot = c.colorHot;
    _liq.colorSpec = c.colorSpec;
    _liq.colorSky = c.colorSky;

    this.pool.update(this.age, _liq);

    // The fount: launched from the middle of the pool (a centimetre of line, the least the
    // module takes).
    this.blobs.setBasis(_centre, this.direction, this.side, 0.01);

    _proj.mode = FlightMode.ARC;
    _proj.stagger = Stagger.HASH;
    _proj.count = this.phase === AbilityPhase.TRAVEL ? 0 : Math.min(MAX_BLOBS, Math.round(c.blobs));
    _proj.radius = c.blobRadius;
    _proj.sizeJitter = c.blobSizeJitter * g.randomness;
    _proj.stretch = c.blobStretch;
    _proj.align = c.blobAlign;
    _proj.spin = c.blobSpin;
    _proj.flash = c.blobFlash;

    _proj.handForward = c.fountForward;
    _proj.handSide = c.fountSide;
    _proj.handHeight = c.fountHeight;

    _proj.landHeight = c.poolHeight;
    _proj.landInZone = true;
    _proj.zoneRadius = c.zoneRadius * c.blobReach;
    _proj.zoneBias = c.blobBias;

    _proj.pathCurve = c.blobPathCurve;
    _proj.apex = c.blobApex;
    _proj.apexCurve = c.blobApexCurve;
    _proj.weaveSide = c.blobWeaveSide;
    _proj.weaveUp = c.blobWeaveUp;
    _proj.weaveTurns = c.blobWeaveTurns;
    _proj.weaveTurnsUp = c.blobWeaveTurns;
    _proj.weaveDecay = c.blobWeaveDecay;

    _proj.flightTime = c.blobFlight;
    _proj.speedJitter = c.blobSpeedJitter;
    _proj.lead = c.blobLead;
    _proj.window = c.blobWindow;
    _proj.fillBias = c.blobFillBias;
    _proj.fillScatter = c.blobFillScatter;
    _proj.hashCell = c.blobHashCell;
    _proj.linger = c.blobLinger;
    _proj.sink = c.blobSink;

    _proj.trailSpan = c.blobTrailSpan;
    _proj.trailBurn = c.blobTrailBurn;
    _proj.trailWidth = c.blobTrailWidth;
    _proj.trailTaper = c.blobTrailTaper;
    _proj.trailLift = c.blobTrailLift;
    _proj.trailOpacity = c.blobTrailOpacity * g.opacity * flowing;
    _proj.trailGlow = c.blobTrailGlow * g.glow;
    _proj.trailCore = c.blobTrailCore;
    _proj.trailHeadBias = c.blobTrailHeadBias;
    _proj.trailNoise = c.blobTrailNoise * g.turbulence;
    _proj.trailNoiseScale = c.blobTrailNoiseScale * g.noiseFrequency;
    _proj.trailNoiseSpeed = c.blobTrailNoiseSpeed * g.noiseSpeed;
    _proj.trailSoftFade = c.blobTrailSoftFade;

    syncMagmaBlob(this.blobs.shape!);
    this.blobs.setTrailColors(c.colorBlobTrailA, c.colorBlobTrailB, c.colorBlobTrailC, c.colorBlobTrailD);
    this.blobs.syncGeometry();
    // Blob time starts when the floor splits.
    this.blobs.update(Math.max(0, this.age - this.foundAt), _proj);
    this.live = this.blobs.count;

    // The ripples the fount punches, straight after both updates.
    for (let i = 0; i < this.blobs.arrivalCount; i++) {
      const index = this.blobs.arrivals[i];
      this.blobs.landPoint(index, _hit);
      this.pool.rippleAtWorld(_hit, c.rippleStrength, this.age);
      this.splashFx(_hit);
    }

    // The shimmer: held through the first part of the cool, then let go.
    _pos.copy(_centre);
    _pos.y = c.poolHeight;
    this.haze.setAnchor(_pos);
    const hazeOut = saturate((this.fadeTime - c.hazeHold) / Math.max(0.02, c.hazeFade));
    _haze.width = c.zoneRadius * 2 * c.hazeWidth;
    _haze.height = c.hazeHeight;
    _haze.strength = c.hazeStrength * (1 - hazeOut) * this.fill();
    _haze.opacity = c.hazeOpacity;
    _haze.frequency = c.hazeFrequency * g.noiseFrequency;
    _haze.speed = c.hazeSpeed * g.noiseSpeed;
    _haze.sourceBias = c.hazeSourceBias;
    _haze.spread = c.hazeSpread;
    _haze.vertical = c.hazeVertical;
    _haze.flicker = c.hazeFlicker;
    _haze.depthReject = c.hazeDepthReject;
    _haze.depthFade = c.hazeDepthFade;
    _haze.perspective = c.hazePerspective;
    _haze.perspectiveRef = c.hazePerspectiveRef;
    _haze.seed = this.seed;
    this.haze.update(_haze);

    // The particle systems.
    this.spatter.setGradient(getColor(c.colorSpatterA), getColor(c.colorSpatterB), getColor(c.colorSpatterC), getColor(c.colorSpatterD));
    this.spatter.uniforms.uGravity.value.set(0, c.spatterGravity, 0);
    this.spatter.uniforms.uSizeScale.value = c.spatterSize * g.particleSize * 7;
    this.spatter.uniforms.uLifeScale.value = c.spatterLifetime * 0.5 * g.particleLifetime;
    this.spatter.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spatter.uniforms.uOpacity.value = g.opacity;
    this.spatter.uniforms.uGlow.value = c.meltGlow * 0.8 * g.glow;
    this.spatter.uniforms.uTurbulence.value = c.spatterTurbulence * g.turbulence;

    this.cinders.setGradient(getColor(c.colorCinderA), getColor(c.colorCinderB), getColor(c.colorCinderC), getColor(c.colorCinderD));
    this.cinders.uniforms.uGravity.value.set(0, c.cinderGravity, 0);
    this.cinders.uniforms.uSizeScale.value = c.cinderSize * g.particleSize * 7;
    this.cinders.uniforms.uLifeScale.value = c.cinderLifetime * 0.5 * g.particleLifetime;
    this.cinders.uniforms.uSpeedScale.value = g.particleSpeed;
    this.cinders.uniforms.uOpacity.value = g.opacity;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.45 * g.turbulence;

    // The light, sitting on the surface.
    this.position.copy(_centre);
    this.position.y = c.poolHeight + c.lightHeight;

    // Kept in step with the swell, so a pool that hasn't opened isn't drawn.
    this.pool.visible = _liq.fill > 0.001 && _liq.opacity > 0.001;

    this.fountGate = fount;
  }

  /** A point on the pool's surface, `r` a 0..1 share of the radius. */
  private surfacePoint(r: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.magma;
    const angle = rand() * Math.PI * 2;
    const radius = c.zoneRadius * this.fill() * r;
    return out.set(_centre.x + Math.cos(angle) * radius, c.poolHeight, _centre.z + Math.sin(angle) * radius);
  }

  /** Spatter, cinders and smoke coming off the surface while the fount runs. */
  private surfaceFx(dt: number): void {
    const c = settings.magma;
    const g = settings.global;
    const time = frame.uTime.value;
    const gate = this.fountGate;

    const spatterCount = Math.round(this.spatterEmitter.tick(dt, c.spatterRate * gate) * g.particleCount);
    if (spatterCount > 0) {
      // Crowded towards the middle, where the feed is.
      this.surfacePoint(rand() * rand(), _pos);
      _emit.position = _pos;
      _emit.radius = c.zoneRadius * 0.12;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.spatterSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 0.6;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.14;
      _emit.sizeVariance = 0.7;
      _emit.life = c.spatterLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.spatter.emit(spatterCount, _emit);
    }

    const cinderCount = Math.round(this.cinderEmitter.tick(dt, c.cinderRate * gate) * g.particleCount);
    if (cinderCount > 0) {
      this.surfacePoint(randRange(0.4, 1), _pos);
      _emit.position = _pos;
      _emit.radius = c.zoneRadius * 0.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.cinderSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.cinderLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = time;
      this.cinders.emit(cinderCount, _emit);
    }

    // Smoke keeps coming off a cooling slab: gated on the pool being open.
    const smokeGate = this.fill();
    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * smokeGate) * g.particleCount);
    if (smokeCount > 0) {
      this.surfacePoint(Math.sqrt(rand()), _pos);
      _emit.position = _pos;
      _emit.radius = c.zoneRadius * 0.35;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 1.0;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }
  }

  /** The little crown of droplets a blob throws where it goes back in. */
  private splashFx(point: THREE.Vector3): void {
    const c = settings.magma;
    const g = settings.global;
    const count = Math.round(c.spatterOnLanding * g.particleCount);
    if (count <= 0) return;
    _emit.position = point;
    _emit.radius = c.blobRadius * 1.4;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.spatterSpeed * 0.85;
    _emit.speedVariance = 0.9;
    // Wide and shallow: a splash crown leaves sideways.
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.8;
    _emit.life = c.spatterLifetime * 0.7;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.spatter.emit(count, _emit);
  }

  onTravel(dt: number): void {
    this.sync();
    this.surfaceFx(dt);
  }

  onImpact(): void {
    const c = settings.magma;
    const g = settings.global;
    const time = frame.uTime.value;

    // Everything the fount does is measured from here.
    this.foundAt = this.age;

    this.centrePoint(_centre);
    _pos.copy(_centre);
    _pos.y = c.poolHeight;

    // The shell of burning gas as the floor gives way.
    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.8,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.3,
      displace: 0.85,
      squash: 0.65,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _centre, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.7,
      width: 0.07,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // Scorched rock outside the waterline: evenly spaced with a jittered bearing.
    const marks = Math.max(0, Math.round(c.scorchMarks));
    for (let i = 0; i < marks; i++) {
      const angle = ((i + randRange(-0.35, 0.35)) / marks) * Math.PI * 2;
      const radius = c.zoneRadius * randRange(0.85, 1.25);
      _pos.set(_centre.x + Math.cos(angle) * radius, 0, _centre.z + Math.sin(angle) * radius);
      this.ctx.decals.spawn(DecalType.SCORCH, _pos, {
        radius: c.scorchRadius * randRange(0.7, 1.3),
        life: c.scorchLife,
        intensity: c.scorchIntensity,
        colorA: getColor(c.colorScorch),
        colorB: getColor(c.colorScorchEmber),
        height: 0.014,
      });
    }

    // The first throw.
    _pos.copy(_centre);
    _pos.y = c.poolHeight + c.fountHeight;
    _emit.position = _pos;
    _emit.radius = c.zoneRadius * 0.2;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.spatterSpeed * 1.8;
    _emit.speedVariance = 0.9;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.8;
    _emit.life = c.spatterLifetime * 1.3;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.spatter.emit(Math.round(c.burstSpatter * g.particleCount), _emit);

    _emit.speed = c.cinderSpeed * 1.6;
    _emit.spread = 0.95;
    _emit.size = 0.12;
    _emit.life = c.cinderLifetime;
    _emit.spin = 11;
    this.cinders.emit(Math.round(c.burstCinders * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.1 * g.explosionIntensity;
  }

  onFade(dt: number, _t: number): void {
    this.sync();
    this.surfaceFx(dt);
    // The ground shakes while the fount plays.
    this.ctx.shake.rumble(settings.magma.rumble * this.fountGate * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.live = 0;
    this.fountGate = 0;
    this.blobs.reset();
    this.pool.reset();
    this.pool.visible = false;
    this.haze.visible = false;
  }

  dispose(): void {
    this.pool.dispose();
    this.blobs.dispose();
    this.haze.dispose();
    super.dispose();
  }
}
