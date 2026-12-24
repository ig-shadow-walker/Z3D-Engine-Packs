// Hailwrath: a column of freezing air stands over a far circle, and then it comes down.
// Irregular stones stretched along their fall punch white pocks into the floor, throw chips,
// bounce once and are gone; the pocks rime over during the hold and thaw back from the rim.
//
// A stone's launch delay is a hash of where it lands (the Projectile's Stagger.HASH), so the
// circle fills in patches. The storm gathers, hammers and tails off: that envelope isn't put on
// the stones but on the clock they are read against (`stormClock`), the integral of the rate
// curve `stormRamp` / `stormPeak` / `stormTail` / `stormFloor`.
//
// A cast keeps one seed and the moment the storm started. The craters are posted as fractions
// of the radius, so the pattern grows with `zoneRadius`.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { createAsteroidGeometry } from "../../geometry";
import { hailShape, syncHail } from "../../materials/hail";
import { Easing, clamp, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { FlightMode, Projectile, Stagger, projectileParams } from "../../vfx/projectile";

/** How many craters the floor carries: one stone posts one, so this is also the most stones. */
const POCK_SLOTS = 32;
/** The most stones in the air. */
const MAX_STONES = POCK_SLOTS;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _land = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _heading = new THREE.Vector3();

/** Filled from `settings.hail` every frame and handed to the modules. */
const _flight = projectileParams();
const _floor = groundFieldParams();

export default class Hail extends Ability {
  private stones!: Projectile;
  /** The pocked floor: craters from a list of hits. */
  private pocks!: GroundField;
  /** The freezing column, and the fog that pools in the crater field. */
  private mist!: ParticleSystem;
  /** Ice knocked off a stone, and the stone's own single bounce. */
  private chips!: ParticleSystem;
  /** The bright shatter at the moment of contact. */
  private spray!: ParticleSystem;
  /** What lifts off the rime while it closes over. */
  private glitter!: ParticleSystem;
  private mistEmitter!: RateEmitter;
  private glitterEmitter!: RateEmitter;
  /** Rolled per cast, so no two storms fill the circle in the same order. */
  private seed = 0;
  /** The moment the storm was let go (the cast's age then). */
  private stormAt = 0;

  createShaders(): void {
    // The geometry is a factory: the Projectile rebuilds it whenever `shapeKey()` moves.
    this.stones = new Projectile(this, {
      geometry: () => this.buildStone(),
      shapeKey: () => this.shapeKey(),
      shape: hailShape,
      capacity: MAX_STONES,
      trail: true,
      trailNodes: 18,
      trailAdditive: true,
      renderOrder: 2,
      castShadow: true,
      name: "Hail",
    });

    // Craters from a list of hits: the bowls join and the lips add up.
    this.pocks = new GroundField(this.group, { mode: GroundMode.POCK, marks: POCK_SLOTS, additive: false, depthTest: true, name: "hail.pocks" });
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Not additive: cold air that adds light is a spotlight.
    this.mist = particles.get("hail.mist", { capacity: 900, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.mist.uniforms.uDrag.value = 1.6;
    this.mist.uniforms.uEndSize.value = 2.6;
    this.mist.uniforms.uSizeIn.value = 0.14;
    this.mist.uniforms.uFadeIn.value = 0.2;
    this.mist.uniforms.uFadeOut.value = 0.35;

    this.chips = particles.get("hail.chips", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.35;
    this.chips.uniforms.uEndSize.value = 0.7;
    this.chips.uniforms.uFadeOut.value = 0.65;

    this.spray = particles.get("hail.spray", { capacity: 1400, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.2 });
    this.spray.uniforms.uDrag.value = 2.2;
    this.spray.uniforms.uEndSize.value = 0.2;
    this.spray.uniforms.uSizeIn.value = 0.02;
    this.spray.uniforms.uFadeIn.value = 0.02;
    this.spray.uniforms.uFadeOut.value = 0.5;

    this.glitter = particles.get("hail.glitter", { capacity: 700, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.glitter.uniforms.uDrag.value = 1.8;
    this.glitter.uniforms.uEndSize.value = 0.12;
    this.glitter.uniforms.uSizeIn.value = 0.05;
    this.glitter.uniforms.uFadeIn.value = 0.1;
    this.glitter.uniforms.uFadeOut.value = 0.45;

    this.mistEmitter = new RateEmitter();
    this.glitterEmitter = new RateEmitter();
  }

  /** One stone in unit space (the Projectile scales it by the body radius): an icosphere at one
   * subdivision, lumped, chipped and cut. The cut faces are what make it read as hail. */
  private buildStone(): THREE.BufferGeometry {
    const c = settings.hail;
    return createAsteroidGeometry({
      seed: 7.3,
      detail: clamp(Math.round(c.stoneFacets), 0, 2),
      lumpiness: c.stoneLumps,
      noiseScale: c.stoneLumpScale,
      roughness: c.stoneChip,
      cuts: Math.max(0, Math.round(c.stoneCuts)),
      cutDepth: c.stoneCutDepth,
      craters: 0,
      craterDepth: 0,
      craterSize: 0.4,
    });
  }

  /** Everything `buildStone` reads: a change rebuilds the stone. */
  private shapeKey(): string {
    const c = settings.hail;
    return `${Math.round(c.stoneFacets)}|${c.stoneLumps}|${c.stoneLumpScale}|${c.stoneChip}|${Math.round(c.stoneCuts)}|${c.stoneCutDepth}`;
  }

  get instanceCount(): number {
    return this.stones.count;
  }

  /** The storm: the lead-in, the launches, and the last stone's fall. */
  get impactDuration(): number {
    const c = settings.hail;
    return Math.max(0.2, (c.stormLead + c.stormTime + c.fallTime) * settings.global.lifetime);
  }

  /** The hold: the pocks rime over, then the field thaws back from the rim. */
  get fadeDuration(): number {
    return Math.max(0.2, settings.hail.holdTime);
  }

  /** The live footprint, metres. */
  get radius(): number {
    return Math.max(0.2, settings.hail.zoneRadius);
  }

  /** The rate envelope's integral, 0..1 over the storm. The rate is a floor plus two power arms
   * meeting at the peak; both integrate in closed form. */
  private envelopeCdf(x: number): number {
    const c = settings.hail;
    const p = clamp(c.stormPeak, 0.02, 0.98);
    const ramp = Math.max(0.05, c.stormRamp);
    const tail = Math.max(0.05, c.stormTail);
    const floor = saturate(c.stormFloor);
    const gain = 1 - floor;

    // The area under the rising arm, and the falling one.
    const rise = (gain * p) / (ramp + 1);
    const fall = (gain * (1 - p)) / (tail + 1);
    const total = floor + rise + fall;

    const t = saturate(x);
    const area = t <= p ? floor * t + rise * Math.pow(t / p, ramp + 1) : floor * t + rise + fall * (1 - Math.pow((1 - t) / (1 - p), tail + 1));

    return area / Math.max(total, 1e-4);
  }

  /** Seconds on the storm's own clock. Only the launch window is warped: a stone still in the
   * air when the storm ends finishes its fall in real time. */
  private stormClock(): number {
    const c = settings.hail;
    if (this.phase === AbilityPhase.TRAVEL) return 0;

    const lead = Math.max(0, c.stormLead);
    const span = Math.max(0.05, c.stormTime);
    const since = this.age - this.stormAt - lead;

    if (since <= 0) return Math.max(0, this.age - this.stormAt);
    if (since >= span) return lead + since;
    return lead + span * this.envelopeCdf(since / span);
  }

  /** The middle of the storm: the far end of the aimed line, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  onSpawn(): void {
    this.mistEmitter.reset();
    this.glitterEmitter.reset();
    this.pocks.clearMarks();
    this.stones.reset();

    this.seed = rand() * 100;
    this.stormAt = 0;
    this.stones.roll(this.seed);

    this.syncStones(0);
    this.syncFloor(0, 0);
  }

  /** Flies every stone again against the live settings. `clock`: seconds on the storm's clock. */
  private syncStones(clock: number): void {
    const c = settings.hail;
    const g = settings.global;
    const p = _flight;

    p.mode = FlightMode.FALL;
    p.stagger = Stagger.HASH;
    p.count = Math.min(MAX_STONES, Math.round(c.stones));
    p.radius = c.stoneRadius;
    p.sizeJitter = c.stoneJitter;
    p.stretch = c.stoneStretch;
    p.align = c.stoneAlign;
    p.spin = c.stoneSpin * g.randomness;
    p.flash = c.stoneFlash;

    // One point, high and behind: the trails converge in the sky and spread on the ground.
    p.skyBack = c.skyBack;
    p.skyHeight = c.skyHeight;
    p.skyScatter = c.skySpread;

    // On the far disc.
    p.landInZone = true;
    p.zoneRadius = this.radius;
    p.zoneBias = c.rimCrowd;
    p.landHeight = 0;

    p.pathCurve = c.fallCurve;
    // A fall has no loft.
    p.apex = 0;
    p.apexCurve = 1;
    p.weaveSide = c.driftSide;
    p.weaveUp = 0;
    p.weaveTurns = c.driftTurns;
    p.weaveTurnsUp = 1;
    p.weaveDecay = c.driftDecay;

    p.flightTime = c.fallTime;
    p.speedJitter = c.speedJitter;
    p.lead = c.stormLead;
    p.window = Math.max(0.05, c.stormTime);
    p.fillBias = c.fillBias;
    p.fillScatter = c.fillScatter;
    p.hashCell = c.hashCell;
    // A hailstone doesn't lie about on the floor: it shatters.
    p.linger = 0;
    p.sink = 0;

    p.trailSpan = c.trailSpan;
    p.trailBurn = c.trailBurn;
    p.trailWidth = c.trailWidth;
    p.trailTaper = c.trailTaper;
    p.trailLift = c.trailLift;
    p.trailOpacity = c.trailOpacity * g.opacity;
    p.trailGlow = c.trailGlow * g.glow;
    p.trailCore = c.trailCore;
    p.trailHeadBias = c.trailHeadBias;
    p.trailNoise = c.trailNoise * g.noiseStrength;
    p.trailNoiseScale = c.trailNoiseScale * g.noiseFrequency;
    p.trailNoiseSpeed = c.trailNoiseSpeed * g.noiseSpeed;
    p.trailSoftFade = c.trailSoftFade;

    this.stones.setBasis(this.origin, this.direction, this.side, this.length);
    this.stones.setTrailColors(c.colorTrailA, c.colorTrailB, c.colorTrailC, c.colorTrailD);
    this.stones.update(clock, p);

    // The mean heading of the fall, for the light on the stones' leading faces: the cloud point
    // to the middle of the circle.
    this.centrePoint(_centre);
    _heading.copy(_centre).sub(this.origin).addScaledVector(this.direction, c.skyBack);
    _heading.y = -Math.max(0.1, c.skyHeight);
    _heading.normalize();
    syncHail(this.stones.shape!, _heading);
  }

  /** Everything a stone does the instant it arrives (read straight after `update()`). */
  private strikes(): void {
    const c = settings.hail;
    const g = settings.global;
    const time = frame.uTime.value;
    const count = this.stones.arrivalCount;
    if (count <= 0) return;

    this.centrePoint(_centre);
    const radius = this.radius;

    for (let i = 0; i < count; i++) {
      const index = this.stones.arrivals[i];
      this.stones.landPoint(index, _land);

      // The pock, in fractions of the radius. The field's own +Z is downrange and its +X is
      // `-side`, so the pattern turns with a re-aimed cast.
      _pos.copy(_land).sub(_centre);
      const strength = 0.55 + 0.45 * hash11(index * 3.7 + this.seed);
      this.pocks.mark(-_pos.dot(this.side) / radius, _pos.dot(this.direction) / radius, time, strength);

      // Chips off the floor.
      _land.y = 0.04;
      _emit.position = _land;
      _emit.radius = c.stoneRadius * 1.4;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.chipSpeed * strength;
      _emit.speedVariance = 0.8;
      _emit.spread = c.chipSpread;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = c.chipSize;
      _emit.sizeVariance = 0.7;
      _emit.life = c.chipLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = c.chipSpin;
      _emit.tint = null;
      _emit.time = time;
      this.chips.emit(Math.round(c.chipCount * g.particleCount), _emit);

      // The bounce: one chip the size of the stone, thrown back up.
      _emit.radius = 0.02;
      _emit.speed = c.bounceSpeed * strength;
      _emit.speedVariance = 0.3;
      _emit.spread = c.bounceSpread;
      _emit.size = c.bounceSize;
      _emit.sizeVariance = 0.35;
      _emit.life = c.bounceLifetime;
      _emit.lifeVariance = 0.3;
      _emit.spin = c.bounceSpin;
      this.chips.emit(1, _emit);

      // The shatter.
      _emit.radius = c.stoneRadius;
      const x = randRange(-1, 1);
      const z = randRange(-1, 1);
      _emit.direction = _dir.set(x, c.sprayRise * 2.2, z).normalize();
      _emit.speed = c.spraySpeed * strength;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.size = c.spraySize;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sprayLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      this.spray.emit(Math.round(c.sprayCount * g.particleCount), _emit);

      // (The reference also passes the shake's decay, 1 / strikeShakeDecay, and frequency 24; the
      // pack's shake has one of each.)
      this.ctx.shake.add(c.strikeShake * strength * g.explosionIntensity * g.cameraShake);
      this.lightBoost += c.strikeLight * strength * g.explosionIntensity;
      // The light rides the freshest crater.
      this.position.copy(_land).setY(0.4);
    }
  }

  /**
   * The floor, and the frost closing over it. All 0..1.
   * @param grow how far the chill has spread across the circle
   * @param rime how far the frost has closed over the craters
   * @param thaw how far the field is eaten back from the rim
   * @param fade the whole of it
   */
  private syncFloor(grow: number, rime: number, thaw = 0, fade = 1): void {
    const c = settings.hail;
    const g = settings.global;
    const p = _floor;

    p.centre = this.centrePoint(_centre);
    // The field's own +Z downrange, so a re-aimed cast turns the whole crater field.
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.pockHeight;
    p.radius = this.radius;
    p.length = this.length;

    p.grow = grow;
    p.recede = thaw;
    p.fade = fade;
    p.seed = this.seed;

    p.edge = c.pockEdge;
    p.ragged = c.pockRagged;
    p.raggedScale = c.pockRaggedScale;
    p.warp = c.pockWarp;

    p.relief = c.pockRelief;
    p.normalStep = c.pockNormalStep;
    p.ambient = c.pockAmbient;
    p.wrap = c.pockWrap;
    // Frost is glossier than the bruised stone under it.
    p.specular = lerp(c.pockSpecular, c.rimeSpecular, rime);
    p.gloss = lerp(c.pockGloss, c.rimeGloss, rime);
    p.parallax = c.pockParallax;

    // The lip's half-width and its height, walked up over the hold: the white rim spreads
    // inward until it closes over the bowl.
    p.thickness = lerp(c.pockRim, c.rimeRim, rime);
    p.lift = lerp(c.pockLift, c.rimeLift, rime);
    p.depth = c.pockDepth;
    p.detail = lerp(c.pockGrain, c.rimeGrain, rime);
    p.speed = c.pockDig;
    p.markLife = c.pockLife;
    p.markRadius = c.pockRadius;

    p.additive = false;
    p.emissive = c.pockEmissive * g.shaderIntensity;
    p.opacity = c.pockOpacity;
    p.depthFade = c.pockDepthFade;
    p.colorBase = c.colorPock;
    p.colorEdge = c.colorPockRim;
    p.colorGlow = c.colorPockGlow;
    p.colorDeep = c.colorPockDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;

    this.pocks.update(p);
  }

  /** The four particle systems. */
  private syncParticles(): void {
    const c = settings.hail;
    const g = settings.global;

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = c.mistTurbulence * g.turbulence;

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;

    this.spray.setGradient(getColor(c.colorSprayA), getColor(c.colorSprayB), getColor(c.colorSprayC), getColor(c.colorSprayD));
    this.spray.uniforms.uGravity.value.set(0, c.sprayGravity, 0);
    this.spray.uniforms.uSizeScale.value = c.spraySize * g.particleSize * 7;
    this.spray.uniforms.uLifeScale.value = c.sprayLifetime * 0.5 * g.particleLifetime;
    this.spray.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spray.uniforms.uOpacity.value = g.opacity;
    this.spray.uniforms.uGlow.value = c.iceGlow * 0.9 * g.glow;
    this.spray.uniforms.uStretch.value = c.sprayStretch;

    this.glitter.setGradient(getColor(c.colorGlitterA), getColor(c.colorGlitterB), getColor(c.colorGlitterC), getColor(c.colorGlitterD));
    this.glitter.uniforms.uGravity.value.set(0, c.glitterRise, 0);
    this.glitter.uniforms.uSizeScale.value = c.glitterSize * g.particleSize * 7;
    this.glitter.uniforms.uLifeScale.value = c.glitterLifetime * 0.5 * g.particleLifetime;
    this.glitter.uniforms.uSpeedScale.value = c.glitterSpeed * g.particleSpeed;
    this.glitter.uniforms.uOpacity.value = g.opacity;
    this.glitter.uniforms.uGlow.value = 1.1 * g.glow;
    this.glitter.uniforms.uTurbulence.value = c.glitterTurbulence * g.turbulence;
  }

  /** The column of freezing air standing over the circle. `scale` (0..1) thins it as the storm
   * dies. */
  private mistFx(dt: number, scale: number): void {
    const c = settings.hail;
    const g = settings.global;
    const count = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale) * g.particleCount);
    if (count <= 0) return;

    this.centrePoint(_pos);
    // Fog pools in the middle and pours off the rim: the disc is a share of the footprint.
    _pos.y = randRange(0.1, Math.max(0.2, c.mistHeight));
    _emit.position = _pos;
    _emit.radius = this.radius * c.mistSpread;
    _emit.direction = _dir.set(0, -1, 0);
    _emit.speed = c.mistSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 1.0;
    _emit.sizeVariance = 0.5;
    _emit.life = c.mistLifetime;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.25;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.mist.emit(count, _emit);
  }

  /** Glitter lifting off the rime while it closes. */
  private glitterFx(dt: number, rime: number): void {
    const c = settings.hail;
    const g = settings.global;
    const count = Math.round(this.glitterEmitter.tick(dt, c.glitterRate * rime) * g.particleCount);
    if (count <= 0) return;

    this.centrePoint(_pos);
    _pos.y = 0.08;
    _emit.position = _pos;
    _emit.radius = this.radius;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.glitterSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.06;
    _emit.sizeVariance = 0.6;
    _emit.life = c.glitterLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.glitter.emit(count, _emit);
  }

  /** The chill runs out to the circle. */
  onTravel(dt: number): void {
    this.syncParticles();
    this.syncStones(this.stormClock());
    this.syncFloor(Easing.outCubic(this.u), 0);
    this.mistFx(dt, this.u);

    // The light waits over the circle.
    this.centrePoint(this.position);
    this.position.y = 1.2;
  }

  onImpact(): void {
    const c = settings.hail;
    const g = settings.global;

    this.stormAt = this.age;

    this.centrePoint(_pos);
    _pos.y = 0.6;
    this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
      radius: c.chillBurst * 0.3,
      endRadius: c.chillBurst * g.explosionIntensity,
      life: 0.8,
      intensity: c.chillIntensity,
      opacity: 0.7,
      fresnel: 1.5,
      displace: 0.5,
      squash: 0.5,
      colorA: getColor(c.colorChillA),
      colorB: getColor(c.colorChillB),
      colorC: getColor(c.colorChillC),
    });

    this.ctx.flash.trigger(getColor(c.colorChillFlash), c.chillFlash * g.explosionIntensity);
  }

  /** `t` runs 0..1 through the storm, then 1..2 through the hold. Both halves fly the stones:
   * the last one of a storm lands a frame or two into the hold. */
  onFade(dt: number, t: number): void {
    const c = settings.hail;

    if (t <= 1) {
      // The storm.
      this.syncParticles();
      this.syncStones(this.stormClock());
      this.strikes();
      this.syncFloor(1, 0);

      // The mist thins as the cloud empties, on the envelope the stones arrive on.
      const rate = this.envelopeRate();
      this.mistFx(dt, 0.35 + 0.65 * rate);
      this.ctx.shake.rumble(c.rumble * rate * settings.global.cameraShake, dt);
      return;
    }

    // The hold: the frost closes, then the field thaws back.
    const k = saturate(t - 1);
    const rime = Easing.outCubic(saturate(k / Math.max(0.05, c.rimeShare)));
    const thawStart = saturate(c.thawStart);
    const thaw = Easing.inQuad(saturate((k - thawStart) / Math.max(0.05, 1 - thawStart)));

    this.syncParticles();
    this.syncStones(this.stormClock());
    this.strikes();
    this.syncFloor(1, rime, thaw, 1 - Easing.inCubic(thaw));

    this.mistFx(dt, 0.3 * (1 - thaw));
    this.glitterFx(dt, rime * (1 - thaw));
  }

  /** The envelope's rate now, 0..1 of its own peak: the mist and the rumble follow the stones. */
  private envelopeRate(): number {
    const c = settings.hail;
    const span = Math.max(0.05, c.stormTime);
    const x = saturate((this.age - this.stormAt - Math.max(0, c.stormLead)) / span);
    const p = clamp(c.stormPeak, 0.02, 0.98);
    const floor = saturate(c.stormFloor);
    const shape = x <= p ? Math.pow(x / p, Math.max(0.05, c.stormRamp)) : Math.pow((1 - x) / (1 - p), Math.max(0.05, c.stormTail));
    return floor + (1 - floor) * saturate(shape);
  }

  onDestroy(): void {
    this.stones.reset();
    this.pocks.clearMarks();
  }

  dispose(): void {
    this.stones.dispose();
    this.pocks.dispose();
    super.dispose();
  }
}
