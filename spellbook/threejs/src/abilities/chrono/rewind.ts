// Rewind: a gouge torn down the line with rubble thrown out of it, and then untorn. Nothing
// here is written twice: the rut, the rubble and the dust are each worked out from a clock, and
// all three are given the same one, which runs forward, holds, and then runs back. The cast keeps
// a seed, the instant it started and seven gates.
//
// What doesn't run backwards: the emitters (they only emit while the clock goes forward), and the
// shell, flash and shake at the turn, which say which way time is about to go.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { hash11, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { ShatterField, ShatterLayout, shatterParams, type ShatterLook } from "../../vfx/shatter_field";
import { RewindGate, reverseParams, reverseRate, reverseTime, timeField, timeRegionParams, type TimeRegion } from "../../vfx/time_control";

/** Places along the line where the floor gives way: `breakGap` sets how far apart in time they
 * go, so a cast can use from one to all six. */
const BREAK_STATIONS = 6;
/** Fragment shapes: a wedge and a block. */
const SHARD_VARIANTS = 2;
/** The most rubble in the air: six stations of about 13 fragments, with room to spare. */
const SHARD_CAPACITY = 128;

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _origin = new THREE.Vector3();
const _ground = groundFieldParams();
const _shatter = shatterParams();
const _warp = timeRegionParams();
const _beat = reverseParams();
const _look: ShatterLook = {
  colorA: new THREE.Color(),
  colorB: new THREE.Color(),
  colorEdge: new THREE.Color(),
  colorScene: new THREE.Color(),
  opacity: 1,
  glow: 0,
  rim: 0,
  rimPower: 2,
  shade: 1,
  ambient: 0.3,
  fadeStart: 0.8,
  soft: 0.3,
  sceneMix: 0,
  refract: 0,
  saturation: 1,
};

/**
 * One lump of floor, unit size: two rings between a bottom and a top point, the cheapest closed
 * solid that still has a silhouette. Chunky rather than a flat flake, which reads as glass.
 * `variant` 0 is a wedge, 1 a block.
 */
function createRubbleGeometry(variant: number): THREE.BufferGeometry {
  const sides = 5 + variant * 2;
  const rings = 2;
  const count = sides * rings + 2;
  const positions = new Float32Array(count * 3);
  const indices: number[] = [];

  const write = (i: number, x: number, y: number, z: number): void => {
    positions[i * 3 + 0] = x;
    positions[i * 3 + 1] = y;
    positions[i * 3 + 2] = z;
  };

  for (let r = 0; r < rings; r++) {
    const v = (r + 1) / (rings + 1);
    const y = (v - 0.5) * (0.7 + 0.5 * hash11(variant * 3.1 + r * 7.7));
    for (let i = 0; i < sides; i++) {
      const angle = (i / sides) * TAU + r * 0.4 + variant * 1.13;
      const radius = 0.32 + 0.5 * hash11(i * 5.19 + r * 11.7 + variant * 2.3);
      write(r * sides + i, Math.cos(angle) * radius, y, Math.sin(angle) * radius);
    }
  }
  const bottom = sides * rings;
  const top = bottom + 1;
  write(bottom, 0, -0.55 - 0.2 * hash11(variant * 9.7), 0);
  write(top, 0, 0.5 + 0.25 * hash11(variant * 13.3), 0);

  for (let i = 0; i < sides; i++) {
    const j = (i + 1) % sides;
    indices.push(bottom, j, i);
    indices.push(i, j, sides + j);
    indices.push(i, sides + j, sides + i);
    indices.push(sides + i, sides + j, top);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  return geometry;
}

export default class Rewind extends Ability {
  /** The gouge. */
  private rut!: GroundField;
  /** What comes out of it. */
  private shards!: ShatterField;
  /** The bent time around the line (null when the field's four slots are taken). */
  private region: TimeRegion | null = null;
  /** One crossing latch a station: each holds only which side of its mark the clock is on, so
   * where the marks are stays a live setting. */
  private readonly gates: RewindGate[] = [];
  /** The turn itself, watched the same way. */
  private readonly turnGate = new RewindGate();
  /** Rolled per cast, so two gouges don't tear alike. */
  private seed = 0;
  /** The instant the cast started, on the game's clock. */
  private spawnClock = 0;
  /** Live fragments. */
  private live = 0;
  /** The dust off the head of the gouge: it's what visibly gathers when the clock turns. */
  private dust!: ParticleSystem;
  /** Chips flicked out of the trough. */
  private grit!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;

  createShaders(): void {
    this.rut = new GroundField(this.group, { mode: GroundMode.RUT, additive: false, renderOrder: 3, name: "rewind.rut" });
    this.rut.setVisible(false);

    this.shards = new ShatterField(this, { geometry: createRubbleGeometry, variants: SHARD_VARIANTS, capacity: SHARD_CAPACITY, additive: false, depthWrite: true, renderOrder: 5, name: "rewind.shards" });

    for (let i = 0; i < BREAK_STATIONS; i++) this.gates.push(new RewindGate());
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Not additive, so it really hides what's behind it.
    this.dust = particles.get("rewind.dust", { capacity: 2000, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.dust.uniforms.uDrag.value = 1.9;
    this.dust.uniforms.uEndSize.value = 3.0;
    this.dust.uniforms.uSizeIn.value = 0.12;
    this.dust.uniforms.uFadeIn.value = 0.14;
    this.dust.uniforms.uFadeOut.value = 0.34;

    // Lit rather than additive: rock.
    this.grit = particles.get("rewind.grit", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.35;
    this.grit.uniforms.uEndSize.value = 0.8;
    this.grit.uniforms.uFadeOut.value = 0.65;

    this.dustEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live + 1;
  }

  /** Seconds of the cast's age at which the clock stops going forward. */
  private get turnAt(): number {
    return Math.max(0.05, settings.rewind.turnAt * settings.global.lifetime);
  }

  /** Seconds it's held there. */
  private get holdSpan(): number {
    return Math.max(0, settings.rewind.holdTime * settings.global.lifetime);
  }

  /** Seconds the way back takes: the clock has `turnAt × forwardRate − reachBack` seconds to give
   * back and gives them at `backRate`, so this is when it comes to rest on its floor. */
  private get rewindSpan(): number {
    const c = settings.rewind;
    const peak = this.turnAt * c.forwardRate;
    return Math.max(0, peak - c.reachBack) / Math.max(0.05, c.backRate);
  }

  /** The impact carries what's left of the forward leg after the front has landed, plus the
   * hold. `turnAt` is an age, so the travel time comes out of it. */
  get impactDuration(): number {
    const c = settings.rewind;
    const travel = this.length / Math.max(1e-3, c.speed * settings.global.speed);
    return Math.max(0.05, this.turnAt + this.holdSpan - travel);
  }

  /** The fade is the way back plus the settle after it. */
  get fadeDuration(): number {
    return Math.max(0.05, this.rewindSpan + settings.rewind.settleTime);
  }

  /** The light dips once the clock has turned over: a step, because the turn is a beat. */
  lightShimmer(): number {
    const c = settings.rewind;
    const rate = reverseRate(this.age, this.fillBeat());
    return rate < 0 ? 1 - saturate(c.lightSag) : 1;
  }

  /** The beat from the live settings. */
  private fillBeat(): typeof _beat {
    const c = settings.rewind;
    _beat.rate = c.forwardRate;
    _beat.turnAt = this.turnAt;
    _beat.hold = this.holdSpan;
    _beat.back = c.backRate;
    _beat.floor = c.reachBack;
    return _beat;
  }

  /** The bent clock, in seconds of the cast's age. It can go negative. */
  private bentAge(): number {
    return reverseTime(this.age, this.fillBeat());
  }

  /** How far the head of the gouge has got, 0..1. While the front still travels the tear can't
   * outrun it; after that the clock has the head to itself, forwards and back. */
  private head(bent: number): number {
    const c = settings.rewind;
    const drawn = saturate(bent / Math.max(0.02, c.rutTime));
    return this.phase === AbilityPhase.TRAVEL ? Math.min(drawn, this.u) : drawn;
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.gritEmitter.reset();
    this.shards.clear();
    this.rut.clearMarks();
    this.rut.setVisible(true);

    this.seed = rand() * 100;
    this.spawnClock = frame.uTime.value;
    this.live = 0;
    for (const gate of this.gates) gate.reset();
    this.turnGate.reset();

    // Locked at the cast, so the region's clock minus its hold is the cast's own age.
    this.region = this.borrow(timeField.acquire(this.spawnClock));
    this.region?.lock(this.spawnClock);

    this.sync(0);
    this.castFx();
  }

  /** The live settings and the bent clock, into the region, the rut and the rubble. */
  private sync(bent: number): void {
    this.syncRegion();
    this.syncRut(bent);
    this.syncShardLook();
    this.syncShardFlight();
    this.live = this.shards.update(bent, _shatter);
    this.syncParticles();

    // The light rides the head of the gouge, on the way home too.
    this.pointAt(this.head(bent), this.position);
    this.position.y = 0.5;
  }

  /** The region everybody else's effects follow. Its rate is `reverseTime(age) / age`, not
   * `reverseRate(age)`: a region is a straight line about the instant it locked, not a speed, and
   * with that instant the cast's start this makes its inside the same bent clock. */
  private syncRegion(): void {
    const c = settings.rewind;
    const region = this.region;
    if (!region) return;

    this.pointAt(saturate(c.fieldAlong), _centre);
    _centre.y = c.fieldHeight;
    region.place(_centre);

    const age = this.age;
    _warp.radius = Math.max(0.05, c.fieldRadius);
    _warp.core = saturate(c.fieldCore);
    _warp.strength = saturate(c.fieldStrength);
    // Under a frame's worth of age the quotient is 0/0; the answer there is the forward rate.
    _warp.rate = age > 1e-4 ? reverseTime(age, this.fillBeat()) / age : c.forwardRate;
    region.sync(_warp);
  }

  /** The gouge. Its whole beat is `progress`, and `progress` is the clock. */
  private syncRut(bent: number): void {
    const c = settings.rewind;
    const g = settings.global;
    const head = this.head(bent);

    _ground.centre = _origin.copy(this.origin);
    _ground.yaw = Math.atan2(this.direction.x, this.direction.z);
    _ground.height = c.rutHeight;
    // For a rut the radius only sizes the quad; the track's own width is `width`.
    _ground.radius = Math.max(0.2, c.rutWidth * 3);
    _ground.length = Math.max(0.5, this.length);
    _ground.progress = head;
    _ground.grow = 1;
    _ground.recede = 0;
    _ground.inscribe = 1;
    _ground.ignite = 0;
    // The track doesn't dim as it closes: it shortens, and then the last of it goes.
    _ground.fade = head > 0.001 ? 1 : 0;
    _ground.seed = this.seed;

    _ground.edge = c.rutEdge;
    _ground.ragged = c.rutRagged;
    _ground.raggedScale = c.rutRaggedScale;
    _ground.warp = c.rutWarp;

    _ground.relief = c.rutRelief;
    _ground.normalStep = c.rutNormalStep;
    _ground.ambient = c.rutAmbient;
    _ground.wrap = c.rutWrap;
    _ground.specular = c.rutSpecular;
    _ground.gloss = c.rutGloss;
    _ground.parallax = c.rutParallax;

    _ground.width = c.rutWidth;
    _ground.depth = c.rutDepth;
    _ground.sharp = c.rutSharp;
    _ground.cell = Math.max(0.05, c.rutChatter);
    _ground.detail = c.rutChatterDepth;
    _ground.lift = c.rutSpoil;
    _ground.thickness = c.rutSpoilWidth;
    _ground.seam = 0.05;
    _ground.swirl = c.rutDrift;
    _ground.speed = 1;
    _ground.flow = 0;
    _ground.windAngle = 0;

    _ground.additive = false;
    _ground.emissive = c.rutEmissive;
    _ground.opacity = c.rutOpacity;
    _ground.depthFade = c.rutDepthFade;
    _ground.colorBase = c.colorRutBase;
    _ground.colorEdge = c.colorRutEdge;
    _ground.colorGlow = c.colorRutChurn;
    _ground.colorDeep = c.colorRutDeep;

    _ground.noiseStrength = g.noiseStrength;
    _ground.noiseFrequency = g.noiseFrequency;
    _ground.noiseSpeed = g.noiseSpeed;
    _ground.opacityScale = g.opacity;

    this.rut.update(_ground);
  }

  /** The rubble's colours and shading. */
  private syncShardLook(): void {
    const c = settings.rewind;
    const g = settings.global;

    _look.colorA!.copy(getColor(c.colorShardA));
    _look.colorB!.copy(getColor(c.colorShardB));
    _look.colorEdge!.copy(getColor(c.colorShardEdge));
    _look.colorScene!.copy(getColor(c.colorShardScene));
    _look.opacity = c.shardOpacity * g.opacity;
    _look.glow = c.shardGlow * g.glow;
    _look.rim = c.shardRim * g.fresnel;
    _look.rimPower = c.shardRimPower;
    _look.shade = c.shardShade;
    _look.ambient = c.shardAmbient;
    _look.fadeStart = c.shardFadeStart;
    _look.soft = c.shardSoft;
    _look.sceneMix = c.shardSceneMix;
    _look.refract = c.shardRefract;
    _look.saturation = c.shardSaturation;
    this.shards.sync(_look);
  }

  /** The rubble's line and flight. */
  private syncShardFlight(): void {
    const c = settings.rewind;
    const g = settings.global;

    _shatter.layout = ShatterLayout.LINE;
    _shatter.origin = _origin.copy(this.origin);
    _shatter.direction = this.direction;
    _shatter.side = this.side;
    _shatter.length = this.length;
    _shatter.width = Math.max(0.05, c.rutWidth);
    _shatter.centre = null;
    _shatter.radius = Math.max(0.05, c.rutWidth);

    _shatter.spawnRadius = c.shardScatter;
    _shatter.spawnHeight = c.shardHeight;

    _shatter.speed = c.shardSpeed;
    _shatter.speedJitter = c.shardSpeedJitter;
    _shatter.spread = c.shardSpread;
    _shatter.upBias = c.shardUp;
    _shatter.inherit = null;
    _shatter.inheritScale = 1;

    _shatter.gravity = c.shardGravity;
    _shatter.drag = c.shardDrag;

    _shatter.size = c.shardSize * g.particleSize;
    _shatter.sizeJitter = c.shardSizeJitter;
    _shatter.shrink = c.shardShrink;
    _shatter.shrinkPower = c.shardShrinkPower;
    _shatter.spin = c.shardSpin;
    _shatter.spinJitter = c.shardSpinJitter;

    _shatter.lifetime = Math.max(0.05, c.shardLife);
    _shatter.floor = c.shardFloor;
    _shatter.floorSpin = c.shardFloorSpin;
    _shatter.randomness = g.randomness;
  }

  /** Both particle systems, coloured and scaled again every frame. */
  private syncParticles(): void {
    const c = settings.rewind;
    const g = settings.global;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLife * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = c.gritLife * 0.5 * g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;
  }

  /** The front leaving the caster. */
  private castFx(): void {
    const c = settings.rewind;
    const g = settings.global;
    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.3 * g.explosionIntensity;
  }

  /** Dust and grit off the head of the gouge. The caller only asks while the clock goes forward. */
  private wakeFx(dt: number, head: number): void {
    const c = settings.rewind;
    const g = settings.global;
    const time = frame.uTime.value;

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate) * g.particleCount);
    if (dustCount > 0) {
      this.pointAt(Math.max(0, head - rand() * 0.12), _pos);
      _pos.x += this.side.x * randRange(-c.rutWidth, c.rutWidth);
      _pos.z += this.side.z * randRange(-c.rutWidth, c.rutWidth);
      _pos.y = 0.15;

      _emit.position = _pos;
      _emit.radius = c.rutWidth * 0.8;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.35).setY(1).normalize();
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = c.dustSpread;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLife;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }

    const gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate) * g.particleCount);
    if (gritCount > 0) {
      this.pointAt(Math.max(0, head - rand() * 0.08), _pos);
      _pos.y = 0.08;

      _emit.position = _pos;
      _emit.radius = c.rutWidth * 0.9;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.45).setY(1).normalize();
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = c.gritSpread;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.gritLife;
      _emit.lifeVariance = 0.45;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = time;
      this.grit.emit(gritCount, _emit);
    }
  }

  /**
   * Polls the six stations against the bent clock. A forward crossing throws a handful of
   * fragments. A backward crossing does nothing: the fragments thrown there have flown themselves
   * back into the floor by the time the clock reaches the mark. The gate is still polled, so it
   * arms again.
   */
  private pollStations(bent: number): void {
    const c = settings.rewind;
    const g = settings.global;
    const count = Math.max(0, Math.round(c.breakShards * g.particleCount));

    for (let i = 0; i < BREAK_STATIONS; i++) {
      const mark = c.breakAt + i * c.breakGap;
      if (this.gates[i].poll(bent, mark) <= 0) continue;
      // Where the head was when this station gave way: the rubble comes out of the trough.
      const along = this.head(mark);
      this.shards.burst(bent, count, along, randRange(-0.7, 0.7));
    }
  }

  onTravel(dt: number): void {
    const bent = this.bentAge();
    this.pollStations(bent);
    this.sync(bent);
    this.wakeFx(dt, this.head(bent));
    this.ctx.shake.rumble(settings.rewind.rumble * settings.global.cameraShake, dt);
  }

  // The front reaching the end of the line isn't a beat here: the turn is, and it's an instant
  // on the clock, watched in `onFade`.
  onImpact(): void {}

  onFade(dt: number, _t: number): void {
    const c = settings.rewind;
    const g = settings.global;
    const bent = this.bentAge();
    const rate = reverseRate(this.age, this.fillBeat());

    // The turn, watched as a crossing of the peak: on the way up the clock crosses it forward
    // and nothing happens; a moment later it crosses back, and that frame the shell goes off.
    if (this.turnGate.poll(bent, this.turnAt * c.forwardRate) < 0) this.turnFx();

    this.pollStations(bent);
    this.sync(bent);

    // Emission only while the clock goes forward.
    if (rate > 0) this.wakeFx(dt, this.head(bent));

    if (rate > 0) {
      this.ctx.shake.rumble(c.rumble * g.cameraShake, dt);
    } else if (rate < 0) {
      // A finer rumble on the way home: the floor closing isn't the floor opening.
      this.ctx.shake.rumble(c.rumble * 0.45 * g.cameraShake, dt);
    }
  }

  /** The turn: the one beat in the cast that only runs one way. */
  private turnFx(): void {
    const c = settings.rewind;
    const g = settings.global;

    this.pointAt(saturate(c.fieldAlong), _pos);
    _pos.y = c.fieldHeight;

    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.turnBurstSize * 0.2,
      endRadius: c.turnBurstSize * g.explosionIntensity,
      life: 0.5,
      intensity: c.turnBurstIntensity,
      opacity: 0.75,
      fresnel: 2.4,
      displace: 0.3,
      squash: 0.85,
      colorA: getColor(c.colorTurnA),
      colorB: getColor(c.colorTurnB),
      colorC: getColor(c.colorTurnC),
    });

    this.ctx.shake.add(c.turnShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorTurnFlash), c.turnFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.7 * g.explosionIntensity;
  }

  onDestroy(): void {
    this.region = this.region?.release() ?? null;
    this.shards.clear();
    this.rut.clearMarks();
    this.rut.setVisible(false);
    for (const gate of this.gates) gate.reset();
    this.turnGate.reset();
    this.live = 0;
  }

  dispose(): void {
    this.rut.dispose();
    this.shards.dispose();
    super.dispose();
  }
}
