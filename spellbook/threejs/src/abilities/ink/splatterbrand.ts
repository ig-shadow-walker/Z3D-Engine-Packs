// Splatterbrand: a lump of ink is thrown on an arc and bursts on the floor into a mark with
// droplets flung on past it. The mark is an InkDiffusion in splatter mode; the lump and the
// droplets are one Projectile.
//
// The mark decides everything: where each droplet lies, how big it is and when it appears. The
// flight is read back out of it every frame (each body's landing point, radius and lateness are
// put on the Projectile's dice), so a droplet lands on its own mark at the moment it shows.
//
// A cast keeps one seed and the moment the lump landed.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { createAsteroidGeometry } from "../../geometry";
import { Easing, clamp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { InkDiffusion, InkMode, inkDiffusionParams } from "../../vfx/ink_diffusion";
import { FlightMode, Projectile, Stagger, projectileParams } from "../../vfx/projectile";

/** The most droplets flung past the mark. */
const MAX_SATELLITES = 16;
/** The lump and its droplets. */
const MAX_BODIES = MAX_SATELLITES + 1;
/** The most nuclei the mark spreads from. */
const MAX_SOURCES = 3;

const _mark = inkDiffusionParams();
const _flight = projectileParams();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hit = new THREE.Vector3();
const _bead = new THREE.Vector3();

export default class Splatterbrand extends Ability {
  /** The mark on the floor. */
  private mark!: InkDiffusion;
  private blobMaterial!: THREE.MeshStandardMaterial;
  /** The lump (body 0) and the droplets. */
  private body!: Projectile;
  /** Ink thrown up where a body lands. */
  private spatter!: ParticleSystem;
  /** The damp haze over the wet mark. */
  private mist!: ParticleSystem;
  private mistEmitter!: RateEmitter;
  private seed = 0;
  private landed = false;
  /** The moment the lump landed (the cast's age then). */
  private landAt = 0;

  createShaders(): void {
    this.mark = new InkDiffusion(this.group, { mode: InkMode.SPLATTER, sources: MAX_SOURCES, satellites: MAX_SATELLITES, renderOrder: 6, name: "splatterbrand.mark" });
    this.shapes.push(this.mark.shape);

    this.blobMaterial = new THREE.MeshStandardMaterial({ color: 0x0e0d13, roughness: 0.36, metalness: 0, flatShading: false });

    this.body = new Projectile(this, {
      geometry: () => this.buildBlob(),
      shapeKey: () => this.shapeKey(),
      material: this.blobMaterial,
      capacity: MAX_BODIES,
      trail: true,
      trailNodes: 20,
      // Not additive: ink is darker than what it crosses.
      trailAdditive: false,
      renderOrder: 3,
      castShadow: true,
      name: "Splatterbrand",
    });
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.spatter = particles.get("splatterbrand.spatter", { capacity: 1200, shape: ParticleShape.SOFT, additive: false, softFade: 0.2 });
    this.spatter.uniforms.uDrag.value = 1.1;
    this.spatter.uniforms.uEndSize.value = 0.4;
    this.spatter.uniforms.uSizeIn.value = 0.03;
    this.spatter.uniforms.uFadeIn.value = 0.04;
    this.spatter.uniforms.uFadeOut.value = 0.55;

    this.mist = particles.get("splatterbrand.mist", { capacity: 700, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.mist.uniforms.uDrag.value = 2.0;
    this.mist.uniforms.uEndSize.value = 2.6;
    this.mist.uniforms.uSizeIn.value = 0.18;
    this.mist.uniforms.uFadeIn.value = 0.22;
    this.mist.uniforms.uFadeOut.value = 0.38;

    this.mistEmitter = new RateEmitter();
  }

  /** One lump in unit space (the Projectile scales it): an icosphere, lumped, with no cuts. */
  private buildBlob(): THREE.BufferGeometry {
    const c = settings.splatterbrand;
    return createAsteroidGeometry({
      seed: 4.1,
      detail: clamp(Math.round(c.blobFacets), 0, 2),
      lumpiness: c.blobLumps,
      noiseScale: c.blobLumpScale,
      roughness: c.blobRough,
      cuts: 0,
      cutDepth: 0,
      craters: 0,
      craterDepth: 0,
      craterSize: 0.4,
    });
  }

  /** Everything `buildBlob` reads: a change rebuilds the lump. */
  private shapeKey(): string {
    const c = settings.splatterbrand;
    return `${Math.round(c.blobFacets)}|${c.blobLumps}|${c.blobLumpScale}|${c.blobRough}`;
  }

  get instanceCount(): number {
    return this.body.count;
  }

  /** A beat's length in seconds, under the global lifetime. */
  private span(seconds: number): number {
    return Math.max(0.005, seconds * settings.global.lifetime);
  }

  /** Long enough for the last droplet to land, then the hold. */
  get impactDuration(): number {
    const c = settings.splatterbrand;
    return this.span(c.satDelay + c.satJitter + c.holdTime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.splatterbrand.fadeTime);
  }

  lightShimmer(): number {
    const c = settings.splatterbrand;
    return 1 - saturate(c.lightPulse) * 0.5 * (1 - Math.cos(this.age * c.lightPulseSpeed));
  }

  /** Seconds the lump is in the air: the aimed length at the spell's speed. */
  private throwTime(): number {
    const c = settings.splatterbrand;
    return Math.max(0.05, this.length / Math.max(0.2, c.speed * settings.global.speed));
  }

  /** The flight's clock: the cast's own front while the lump is in the air, so it lands on the
   * beat, then the soak on top. */
  private flightClock(): number {
    const throwTime = this.throwTime();
    if (this.phase === AbilityPhase.TRAVEL) return this.u * throwTime;
    return throwTime + this.soak();
  }

  /** Seconds since the lump landed. */
  private soak(): number {
    return this.landed ? Math.max(0, this.age - this.landAt) : 0;
  }

  /** Where the lump lands. */
  private impactPoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  private satelliteCount(): number {
    return clamp(Math.round(settings.splatterbrand.satellites), 0, MAX_SATELLITES);
  }

  onSpawn(): void {
    this.mistEmitter.reset();

    this.landed = false;
    this.landAt = 0;

    this.seed = rand() * 100;
    this.mark.roll(this.seed);
    this.body.roll(this.seed);

    this.sync(1);
  }

  /** The mark, the flight read out of it, and the particles, from the live settings. */
  private sync(fade: number): void {
    const c = settings.splatterbrand;
    const g = settings.global;

    this.impactPoint(_hit);
    const satellites = this.satelliteCount();

    const m = _mark;
    m.radius = Math.max(0.2, c.markRadius);
    m.height = c.markHeight;

    m.spread = c.spread;
    m.spreadPower = c.spreadPower;
    m.edge = c.edge;
    m.clipSoft = c.clipSoft;
    m.sources = c.sources;
    m.sourceScatter = c.sourceScatter;
    m.sourceDelay = c.sourceDelay;

    m.finger = c.finger;
    m.fingerMax = c.fingerMax;
    m.coarse = c.coarse;
    m.onset = c.onset;
    m.growth = c.growth;
    m.growthMax = c.growthMax;

    m.core = c.core;
    m.falloff = c.falloff;
    m.film = c.film;
    m.granulation = c.granulation;
    m.granScale = c.granScale;
    m.ring = c.ring;
    m.ringWidth = c.ringWidth;

    m.dryTime = c.dryTime;
    m.wetDarken = c.wetDarken;
    m.gloss = c.gloss;
    m.glossPower = c.glossPower;
    m.meniscus = c.meniscus;

    m.massAlong = c.massAlong;
    m.massAcross = c.massAcross;
    m.massLead = c.massLead;
    m.massRear = c.massRear;
    m.crown = c.crown;
    m.crownSpacing = c.crownSpacing;
    m.crownSharp = c.crownSharp;
    m.crownGate = c.crownGate;

    m.satellites = satellites;
    m.satMin = c.satMin;
    m.satMax = c.satMax;
    m.satAlpha = c.satAlpha;
    m.throwNear = c.throwNear;
    m.throwFar = c.throwFar;
    m.throwCurve = c.throwCurve;
    m.throwSpread = c.throwSpread;
    m.satTail = c.satTail;
    m.satDelay = c.satDelay;
    m.satJitter = c.satJitter;
    m.satPop = c.satPop;

    m.opacity = c.markOpacity * g.opacity;
    m.fade = fade;
    m.ceiling = c.markCeiling;
    m.softFade = c.markSoftFade;
    m.tint = c.markTint;
    m.tintDensity = c.markTintDensity;
    m.colorWash = c.colorMarkThin;
    m.colorBody = c.colorMarkBody;
    m.colorDeep = c.colorMarkDeep;
    m.colorPool = c.colorMarkPool;
    m.colorRing = c.colorMarkRing;
    m.colorWet = c.colorMarkWet;
    m.colorGloss = c.colorMarkGloss;

    // The field's own +z is the way of travel: the axis the mass stretches down, the arc the
    // crown is kept to, and the way the droplets fly.
    this.mark.setPlacement(_hit, this.direction);
    this.mark.update(this.soak(), m);

    this.syncFlight(satellites);

    this.spatter.setGradient(getColor(c.colorSpatterA), getColor(c.colorSpatterB), getColor(c.colorSpatterC), getColor(c.colorSpatterD));
    this.spatter.uniforms.uGravity.value.set(0, c.spatterGravity, 0);
    this.spatter.uniforms.uSizeScale.value = c.spatterSize * g.particleSize * 7;
    this.spatter.uniforms.uLifeScale.value = c.spatterLifetime * 0.5 * g.particleLifetime;
    this.spatter.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spatter.uniforms.uOpacity.value = g.opacity;

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = 0.45 * g.turbulence;
  }

  /** The flight, read out of the mark: body 0 is the lump, the rest land on the droplets. */
  private syncFlight(satellites: number): void {
    const c = settings.splatterbrand;
    const g = settings.global;
    const p = _flight;
    const throwTime = this.throwTime();
    const throwFar = Math.max(0.05, c.throwFar);
    // Half the width of the throw at the furthest droplet; never 0 (a `throwSpread` of 0 is a
    // straight throw).
    const spreadSide = Math.max(1e-3, throwFar * c.throwSpread);

    p.mode = FlightMode.ARC;
    // The order of arrival is the mark's: it comes through each body's flight time.
    p.stagger = Stagger.NONE;
    p.count = 1 + satellites;

    // The size law is switched off, so a body's `size` dice carries its metres.
    p.radius = 1;
    p.sizeJitter = 1;
    p.stretch = c.dropStretch;
    // The long axis along the heading.
    p.align = 1;
    p.spin = c.dropSpin * g.randomness;
    p.flash = c.dropFlash;

    p.handForward = c.handForward;
    p.handSide = c.handSide;
    p.handHeight = c.handHeight;

    p.landInZone = false;
    p.landHeight = c.markHeight;
    p.spreadForward = throwFar;
    p.spreadSide = spreadSide;

    p.pathCurve = c.pathCurve;
    p.apex = c.apex;
    p.apexCurve = c.apexCurve;
    p.weaveSide = 0;
    p.weaveUp = 0;
    p.weaveDecay = 1;

    // The flight-time law is switched off the same way: a body's `speed` dice carries how many
    // throw-times late it is.
    p.flightTime = throwTime;
    p.speedJitter = 1;
    p.lead = 0;
    p.window = 0;
    p.linger = c.dropLinger;
    p.sink = c.dropSink;

    p.trailSpan = c.trailSpan;
    p.trailBurn = c.trailBurn;
    p.trailWidth = c.trailWidth;
    p.trailTaper = c.trailTaper;
    p.trailLift = c.trailLift;
    p.trailOpacity = c.trailOpacity * g.opacity;
    // Not a glow: the trail is not additive here, so this only scales the pigment.
    p.trailGlow = c.trailGlow * g.glow;
    p.trailCore = c.trailCore;
    p.trailHeadBias = c.trailHeadBias;
    p.trailNoise = c.trailNoise * g.noiseStrength;
    p.trailNoiseScale = c.trailNoiseScale * g.noiseFrequency;
    p.trailNoiseSpeed = c.trailNoiseSpeed * g.noiseSpeed;
    p.trailSoftFade = c.trailSoftFade;

    const dice = this.body.dice;

    // The lump: on the aim point, on time, at its own radius.
    const mass = dice[0];
    mass.depth = 0;
    mass.lateral = 0;
    mass.size = Math.max(0.005, c.massRadius) - 1;
    mass.speed = 0;

    for (let i = 0; i < satellites; i++) {
      const d = dice[i + 1];
      this.mark.satellitePoint(i, _bead);
      _pos.copy(_bead).sub(_hit);

      d.depth = _pos.dot(this.direction) / throwFar;
      d.lateral = _pos.dot(this.side) / spreadSide;
      d.size = Math.max(0.005, this.mark.satelliteSize(i) * c.dropScale) - 1;
      // How late the droplet is, in throw-times: its mark appears that long after the lump
      // lands.
      d.speed = (this.soak() - this.mark.satelliteAge(i)) / throwTime;
    }

    this.body.setBasis(this.origin, this.direction, this.side, this.length);
    this.body.setTrailColors(c.colorTrailA, c.colorTrailB, c.colorTrailC, c.colorTrailD);
    this.body.update(this.flightClock(), p);

    this.blobMaterial.color.copy(getColor(c.colorBlob));
    this.blobMaterial.roughness = c.blobRoughness;
    this.blobMaterial.metalness = c.blobMetalness;
  }

  /** Ink thrown up by each body that landed this frame (read straight after `update()`). */
  private landings(): void {
    const c = settings.splatterbrand;
    const g = settings.global;
    const count = this.body.arrivalCount;
    if (count <= 0) return;
    const time = frame.uTime.value;

    for (let i = 0; i < count; i++) {
      const index = this.body.arrivals[i];
      this.body.landPoint(index, _pos);
      _pos.y = c.markHeight + 0.03;

      // The lump throws a lot, a small droplet almost nothing: by the body's radius against
      // the largest a droplet can be.
      const scale = index === 0 ? 1 : saturate(this.mark.satelliteSize(index - 1) / Math.max(0.02, c.satMax));
      const number = index === 0 ? c.spatterMassCount : c.spatterCount * (0.35 + 0.65 * scale);

      _emit.position = _pos;
      _emit.radius = 0.04 + 0.12 * scale;
      // Up and forward: a drop that lands moving forward throws its spatter forward.
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.45).setY(1).normalize();
      _emit.speed = c.spatterSpeed * (0.5 + 0.5 * scale);
      _emit.speedVariance = 0.8;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.4 + 0.6 * scale;
      _emit.sizeVariance = 0.7;
      _emit.life = c.spatterLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.spatter.emit(Math.round(number * g.particleCount), _emit);
    }
  }

  /** The haze over the mark, thinning as it dries. */
  private mistFx(dt: number, scale: number): void {
    const c = settings.splatterbrand;
    const g = settings.global;
    const wet = Math.exp(-this.soak() / Math.max(0.05, c.dryTime));
    const count = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale * wet) * g.particleCount);
    if (count <= 0) return;

    this.impactPoint(_pos);
    const reach = Math.max(0.3, this.mark.frontRadius(0));
    _pos.x += randRange(-reach, reach) * 0.7;
    _pos.z += randRange(-reach, reach) * 0.7;
    _pos.y = randRange(0.08, 0.45);

    _emit.position = _pos;
    _emit.radius = reach * 0.25;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.mistSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 1;
    _emit.sizeVariance = 0.5;
    _emit.life = c.mistLifetime;
    _emit.lifeVariance = 0.45;
    _emit.spin = 0.25;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.mist.emit(count, _emit);
  }

  onTravel(dt: number): void {
    this.sync(1);
    // Nothing has landed yet, but the list is read anyway: a very short cast can land the lump
    // on a frame that is still travel.
    this.landings();

    // The light rides the lump: body 0's flight is the cast's own front.
    this.body.pointAt(0, this.u, this.position);

    this.ctx.shake.rumble(settings.splatterbrand.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.splatterbrand;
    const g = settings.global;

    this.landed = true;
    this.landAt = this.age;

    this.impactPoint(_pos);
    this.position.copy(_pos);
    this.position.y = 0.2;

    // No flash and no burst: a wet slap and a kick.
    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);

    _pos.y = c.markHeight + 0.1;
    _emit.position = _pos;
    _emit.radius = 0.3;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.mistSpeed * 2.4;
    _emit.speedVariance = 0.75;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 1.3;
    _emit.sizeVariance = 0.5;
    _emit.life = c.mistLifetime * 1.2;
    _emit.lifeVariance = 0.45;
    _emit.spin = 0.35;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.mist.emit(Math.round(c.mistCount * g.particleCount), _emit);

    this.sync(1);
    this.landings();
  }

  /** `t` runs 0..1 through the hold, then 1..2 through the fade. */
  onFade(dt: number, t: number): void {
    const fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));
    this.sync(fade);
    this.landings();

    this.impactPoint(this.position);
    this.position.y = 0.2;

    this.mistFx(dt, fade);
    this.ctx.shake.rumble(settings.splatterbrand.rumble * fade * 0.5 * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.landed = false;
    this.landAt = 0;
    this.mark.reset();
    this.body.reset();
  }

  dispose(): void {
    this.mark.dispose();
    this.body.dispose();
    this.blobMaterial.dispose();
    super.dispose();
  }
}
