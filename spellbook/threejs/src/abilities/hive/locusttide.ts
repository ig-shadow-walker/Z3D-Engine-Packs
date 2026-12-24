// Locust Tide: a colony thrown down the aimed line that forms shapes as it travels.
//
// The colony boils out of the caster's hand as a loose cloud, closes into a fist, opens into a
// wall broadside to the line, draws itself into a spear as it reaches the target, drives that
// spear into the floor, and comes apart. Behind it the ground is stripped in a ragged swathe.
//
// The colony is a ColonySwarm: the two shapes' fields are blended (never the agents' points), and
// each agent keeps its own place in the field. This file owns the schedule, in fractions of the
// cast line (`fistAt`, `wallAt`, `spearAt`), so short and long casts both show all three shapes.
// The size triple morphs on the same fraction as the field. The swathe is a GroundField in rut
// mode whose contact strength comes from how far the bottom of the current shape is off the
// floor: the wall scours it, the spear barely marks it.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { ColonyShape, ColonySwarm, colonySwarmParams } from "../../vfx/colony";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { LeadPath, Silhouette } from "../../vfx/swarm";

/** The most agents: `locusts` is held to it. */
const MAX_LOCUSTS = 640;

/** Contact samples the stripped track carries. */
const TRACK_MARKS = 16;

/** How many points along the mass one frame's chaff is split between: a tide sheds from its whole
 * width. */
const CHAFF_BATCHES = 3;

// The half-extents of the three silhouettes in the colony's shape field, in its own units: the
// shapes aren't unit cubes, and the ground bite has to know where the bottom of each really is.
// They mirror `colony_shape_field` in the flock's shader.
const FIST_UNIT_HALF = 0.64;
const FIST_UNIT_WIDE = 0.72;
const WALL_UNIT_HALF = 0.96;
const WALL_UNIT_WIDE = 0.98;
const SPEAR_UNIT_HALF = 0.21;
const SPEAR_UNIT_WIDE = 0.21;

const _colony = colonySwarmParams();
const _rut = groundFieldParams();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _ground = new THREE.Vector3();

/** Which pair of shapes the morph is between, and how far across it is: written by `stageAt` and
 * read straight away by its caller. */
const _stage = { index: 0, blend: 0 };

export default class Locusttide extends Ability {
  private colony!: ColonySwarm;
  /** The stripped swathe. */
  private track!: GroundField;
  private chaff!: ParticleSystem;
  private dust!: ParticleSystem;
  private glints!: ParticleSystem;
  private chaffEmitter!: RateEmitter;
  private dustEmitter!: RateEmitter;
  private glintEmitter!: RateEmitter;
  /** Rolled every cast. */
  private seed = 0;
  /** Agents drawn last frame. */
  private live = 0;
  /** The contact samples: the slot in the field that carries each, and the fraction of the cast
   * it was taken at. How hard the colony pressed there is worked out every frame. */
  private markSlots: (THREE.Vector4 | null)[] = new Array(TRACK_MARKS).fill(null);
  private markU = new Float32Array(TRACK_MARKS);
  private markCount = 0;

  createShaders(): void {
    // Not additive: chitin covers chitin, and a fist that gets darker where it is thick is why
    // the shape reads. A bird's silhouette with the aspect pulled in and the flap rate pushed up
    // is an insect.
    this.colony = new ColonySwarm(this, { capacity: MAX_LOCUSTS, silhouette: Silhouette.BIRD, additive: false, renderOrder: 13, name: "locusttide.colony" });
    this.track = new GroundField(this.group, { mode: GroundMode.RUT, marks: TRACK_MARKS, additive: false, depthTest: true, name: "LocustTrack" });

    this.seed = 0;
    this.live = 0;
    this.markCount = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Shredded stubble kicked up under the mass: lit, so it reads as matter.
    this.chaff = particles.get("locusttide.chaff", { capacity: 2400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chaff.uniforms.uDrag.value = 0.9;
    this.chaff.uniforms.uEndSize.value = 0.7;
    this.chaff.uniforms.uSizeIn.value = 0.04;
    this.chaff.uniforms.uFadeIn.value = 0.05;
    this.chaff.uniforms.uFadeOut.value = 0.55;

    // The dry ground haze the colony drags along with it.
    this.dust = particles.get("locusttide.dust", { capacity: 1400, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.dust.uniforms.uDrag.value = 2.0;
    this.dust.uniforms.uEndSize.value = 2.8;
    this.dust.uniforms.uSizeIn.value = 0.16;
    this.dust.uniforms.uFadeIn.value = 0.22;
    this.dust.uniforms.uFadeOut.value = 0.34;

    // Sunlight caught on a wing: tiny, short and the only bright thing in the spell.
    this.glints = particles.get("locusttide.glints", { capacity: 2200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.3 });
    this.glints.uniforms.uDrag.value = 1.8;
    this.glints.uniforms.uEndSize.value = 0.15;
    this.glints.uniforms.uSizeIn.value = 0.03;
    this.glints.uniforms.uFadeIn.value = 0.04;
    this.glints.uniforms.uFadeOut.value = 0.5;

    this.chaffEmitter = new RateEmitter();
    this.dustEmitter = new RateEmitter();
    this.glintEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.locusttide.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.locusttide.fadeTime);
  }

  /** The light shimmers on the wingbeat: a shallow, fast, stepped flutter. */
  lightShimmer(): number {
    const c = settings.locusttide;
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const noise = Math.abs(Math.sin(step * 127.1) * 43758.5453) % 1;
    return 1 - saturate(c.lightFlicker) * noise;
  }

  /** Where the colony is along the line, 0..1: held at the target after it lands. */
  private leadU(): number {
    return this.phase === AbilityPhase.TRAVEL ? this.u : 1;
  }

  /** Seconds since the spear landed: zero while it is still on its way. */
  private sinceArrival(): number {
    return this.phase === AbilityPhase.TRAVEL ? 0 : this.impactTime + this.fadeTime;
  }

  /** Which two shapes the morph is between at `u`, and how far across it is (in `_stage`). The
   * schedule's fractions are nudged apart so a transition can't divide by zero. The blend is
   * raised to `morphCurve` (above 1 it holds each silhouette and crosses late) and then
   * smoothstepped, so it arrives at each end without a kink. */
  private stageAt(u: number): typeof _stage {
    const c = settings.locusttide;
    const fist = saturate(c.fistAt);
    const wall = Math.max(fist + 1e-3, saturate(c.wallAt));
    const spear = Math.max(wall + 1e-3, saturate(c.spearAt));

    let k;
    if (u <= wall) {
      _stage.index = 0;
      k = saturate((u - fist) / (wall - fist));
    } else {
      _stage.index = 1;
      k = saturate((u - wall) / (spear - wall));
    }
    k = Math.pow(k, Math.max(0.05, c.morphCurve));
    _stage.blend = k * k * (3 - 2 * k);
    return _stage;
  }

  /** One measurement across whichever transition is live, from the three stages' values, so the
   * size triple and the field cross on the same fraction. */
  private stageValue(u: number, fist: number, wall: number, spear: number): number {
    const stage = this.stageAt(u);
    return stage.index === 0 ? lerp(fist, wall, stage.blend) : lerp(wall, spear, stage.blend);
  }

  /** 0..1: how completely the shape has taken the flock over at `u`. */
  private condenseAt(u: number): number {
    const c = settings.locusttide;
    const close = saturate(c.closeAt);
    const fist = Math.max(close + 1e-3, saturate(c.fistAt));
    return Easing.outCubic(saturate((u - close) / (fist - close))) * saturate(c.condenseMax);
  }

  /** 0..1: how far the shape has let the colony go again. */
  private disperse(): number {
    const c = settings.locusttide;
    const since = this.sinceArrival() - c.holdTime;
    return Easing.outCubic(saturate(since / Math.max(0.02, c.disperseTime)));
  }

  /** The reveal wave, 0..1: up as the colony gathers at the hand, down as it scatters. The flock
   * compares it against each agent's own dice, so they appear and wink out one at a time. */
  private reveal(): number {
    const c = settings.locusttide;
    const inWave = saturate(this.age / Math.max(0.02, c.revealTime));
    const dying = this.sinceArrival() - c.holdTime - c.vanishDelay;
    const outWave = 1 - saturate(dying / Math.max(0.02, c.vanishTime));
    return Math.min(inWave, outWave);
  }

  /** How high the shape's centre rides above the floor at `u`, in metres. (The flock measures
   * `shapeUp` from the lead, which lofts over the middle of its throw: `sync` converts.) */
  private shapeCentreY(u: number): number {
    const c = settings.locusttide;
    return this.stageValue(u, c.fistUp, c.wallUp, c.spearUp);
  }

  /** The lead's height at `u`, in metres: what the flock's shader works out for a line. */
  private leadHeight(u: number): number {
    const c = settings.locusttide;
    const t = saturate(u);
    return lerp(c.handHeight, c.endHeight, t) + c.leadRise * Math.sin(Math.PI * t);
  }

  /** How hard the colony is pressing on the floor at `u`, 0..1: the shape's centre height less
   * its real half-height, weakened over `biteReach` metres of clearance. */
  private biteAt(u: number): number {
    const c = settings.locusttide;
    const half = this.stageValue(u, c.fistHeight * FIST_UNIT_HALF, c.wallHeight * WALL_UNIT_HALF, c.spearHeight * SPEAR_UNIT_HALF);
    const clearance = Math.max(0, this.shapeCentreY(u) - half);
    const contact = 1 - saturate(clearance / Math.max(0.05, c.biteReach));
    return saturate(contact * this.condenseAt(u) * c.biteGain);
  }

  /** Half the mass's extent to the side at `u`, in metres: how far off the centre an emitter may
   * throw something and still be inside the colony. */
  private massRadius(u: number): number {
    const c = settings.locusttide;
    return this.stageValue(u, c.fistWidth * FIST_UNIT_WIDE, c.wallWidth * WALL_UNIT_WIDE, c.spearWidth * SPEAR_UNIT_WIDE) + c.size;
  }

  onSpawn(): void {
    this.chaffEmitter.reset();
    this.dustEmitter.reset();
    this.glintEmitter.reset();

    this.markCount = 0;
    for (let i = 0; i < TRACK_MARKS; i++) this.markSlots[i] = null;
    this.track.clearMarks();
    this.track.setVisible(true);

    this.seed = rand() * 100;
    this.colony.roll(this.seed);

    this.sync(1);
    this.releaseFx();
  }

  /** The colony, its swathe and its particle systems from the settings. `fade`: 1 while the
   * colony is up, down to 0 as it blows out. */
  private sync(fade: number): void {
    const c = settings.locusttide;
    const g = settings.global;
    const p = _colony;

    const travelling = this.phase === AbilityPhase.TRAVEL;
    const u = this.leadU();
    const disperse = this.disperse();
    // The shape's grip: what the schedule closed, less what the dispersal has let go of.
    const closed = this.condenseAt(u) * (1 - disperse);

    this.live = clamp(Math.round(c.locusts), 0, MAX_LOCUSTS);

    // The lead.
    p.count = this.live;
    p.leadMode = LeadPath.LINE;
    p.leadS = u;
    // d(s)/dt, so the shader can rewind the lead for the lagged ranks.
    p.leadRate = travelling ? (c.speed * g.speed) / Math.max(0.1, this.length) : 0;
    p.leadRise = c.leadRise;
    p.handForward = c.handForward;
    p.handSide = c.handSide;
    p.handHeight = c.handHeight;
    p.endHeight = c.endHeight;

    // The formation, opening out as the shape lets go.
    p.latticeX = c.latticeX;
    p.latticeY = c.latticeY;
    p.latticeZ = c.latticeZ;
    p.spacingSide = c.spacingSide * lerp(1, c.disperseSpacing, disperse);
    p.spacingUp = c.spacingUp * lerp(1, c.disperseSpacing, disperse);
    p.lag = c.lag * lerp(1, c.disperseLag, disperse);
    p.jitter = c.jitter * g.randomness;
    p.churn = c.churn * lerp(1, c.disperseChurn, disperse);
    p.breathe = c.breathe;
    p.breatheRate = c.breatheRate;
    p.wander = c.wander * lerp(1, c.disperseWander, disperse) * g.turbulence;
    p.wanderScale = c.wanderScale * g.noiseFrequency;
    p.wanderSpeed = c.wanderSpeed * g.noiseSpeed;
    p.gather = c.gather;

    // One locust.
    p.size = c.size;
    p.aspect = c.aspect;
    p.sizeJitter = c.sizeJitter * g.randomness;
    p.billboard = c.billboard;
    p.bank = c.bank;
    p.bankMax = c.bankMax;
    p.dihedral = c.dihedral;
    p.flapRate = c.flapRate;
    p.curl = c.wingCurl;
    p.edgeStretch = c.edgeStretch;
    p.reveal = this.reveal();
    p.revealSpread = c.revealSpread;

    // The silhouette and its colour.
    p.silhouette = Silhouette.BIRD;
    p.sweep = c.sweep;
    p.edgeGain = c.edgeGain;
    p.lit = c.lit;
    p.tint = c.tint;
    p.tintJitter = c.tintJitter;
    p.tintAlong = c.tintAlong;
    p.opacity = c.opacity * g.opacity * fade;
    p.glow = c.glow * g.glow;
    p.softFade = c.softFade;

    // Which two shapes, and how far across.
    const stage = this.stageAt(u);
    p.shapeA = stage.index === 0 ? ColonyShape.FIST : ColonyShape.WALL;
    p.shapeB = stage.index === 0 ? ColonyShape.WALL : ColonyShape.SPEAR;
    p.shapeBlend = stage.blend;
    p.condense = closed;
    // The same fraction the fields are crossing on.
    p.shapeWidth = this.stageValue(u, c.fistWidth, c.wallWidth, c.spearWidth);
    p.shapeHeight = this.stageValue(u, c.fistHeight, c.wallHeight, c.spearHeight);
    p.shapeDepth = this.stageValue(u, c.fistDepth, c.wallDepth, c.spearDepth);
    p.shapeForward = c.shapeForward;
    p.shapeSide = c.shapeSide;
    // Set against the floor, handed over in the lead's frame.
    p.shapeUp = this.shapeCentreY(u) - this.leadHeight(u);
    p.shapeSpin = c.shapeSpin;
    p.shapeFill = c.shapeFill;
    p.shapeSteps = c.shapeSteps;
    p.shapeSlack = c.shapeSlack;
    p.shapeRough = c.shapeRough * g.randomness;

    // The surge running down the mass.
    p.waveAmp = c.waveAmp;
    p.waveLength = c.waveLength;
    p.waveSpeed = c.waveSpeed;
    p.waveAlong = c.waveAlong;

    this.colony.setBasis(this.origin, this.direction, this.side, this.length);
    this.colony.setColors(c.colorLocustA, c.colorLocustB, c.colorLocustC, c.colorLocustD);
    this.colony.update(this.age, p);

    this.syncTrack(fade);
    this.syncParticles();
  }

  /** The stripped swathe. Every sample already in the floor is worked out again here: how hard
   * the colony was pressing on it follows the schedule as it is now. */
  private syncTrack(fade: number): void {
    const c = settings.locusttide;
    const g = settings.global;

    for (let i = 0; i < this.markCount; i++) {
      const slot = this.markSlots[i];
      if (!slot) continue;
      const u = this.markU[i];
      slot.y = u;
      slot.w = this.biteAt(u);
    }

    // The swathe holds at full strength and then weathers away, on its own clock: the insects
    // leave before the damage does.
    const since = this.sinceArrival();
    const weather = 1 - Easing.inQuad(saturate((since - c.rutHold) / Math.max(0.05, c.rutFadeTime)));

    _rut.centre = this.origin;
    _rut.yaw = Math.atan2(this.direction.x, this.direction.z);
    _rut.height = c.rutHeight;
    // A rut reads `radius` only to size its quad; three half-widths across leaves room for the
    // spoil.
    _rut.radius = Math.max(0.2, c.rutWidth * 3);
    _rut.length = Math.max(0.5, this.length);
    _rut.progress = this.leadU();
    _rut.grow = 1;
    _rut.recede = 0;
    _rut.fade = fade * weather;
    _rut.seed = this.seed;

    _rut.edge = c.rutEdge;
    _rut.ragged = c.rutRagged;
    _rut.raggedScale = c.rutRaggedScale * g.noiseFrequency;
    _rut.warp = c.rutWarp * g.noiseStrength;

    _rut.relief = c.rutRelief;
    _rut.normalStep = c.rutNormalStep;
    _rut.ambient = c.rutAmbient;
    _rut.wrap = c.rutWrap;
    _rut.specular = c.rutSpecular;
    _rut.gloss = c.rutGloss;
    _rut.parallax = c.rutParallax;

    _rut.width = c.rutWidth;
    _rut.depth = c.rutDepth;
    _rut.sharp = c.rutSharp;
    _rut.cell = c.rutCell;
    _rut.detail = c.rutBiteDepth;
    _rut.lift = c.rutSpoil;
    _rut.thickness = c.rutSpoilWidth;
    _rut.seam = c.rutSampleBlend;
    // The swathe follows the cast line: no drift to the side.
    _rut.swirl = 0;
    _rut.speed = 1;
    _rut.flow = 0;
    _rut.windAngle = 0;

    _rut.additive = false;
    _rut.emissive = c.rutEmissive;
    _rut.opacity = c.rutOpacity;
    _rut.depthFade = c.rutDepthFade;
    _rut.colorBase = c.colorRutBase;
    _rut.colorEdge = c.colorRutEdge;
    _rut.colorGlow = c.colorRutGlow;
    _rut.colorDeep = c.colorRutDeep;

    _rut.noiseStrength = g.noiseStrength;
    _rut.noiseFrequency = g.noiseFrequency;
    _rut.noiseSpeed = g.noiseSpeed;
    _rut.opacityScale = g.opacity;

    this.track.update(_rut);
    this.track.setVisible(_rut.fade > 0.001);
  }

  /** The three particle systems' colours and scales, every frame. */
  private syncParticles(): void {
    const c = settings.locusttide;
    const g = settings.global;

    this.chaff.setGradient(getColor(c.colorChaffA), getColor(c.colorChaffB), getColor(c.colorChaffC), getColor(c.colorChaffD));
    this.chaff.uniforms.uGravity.value.set(0, c.chaffGravity, 0);
    this.chaff.uniforms.uSizeScale.value = c.chaffSize * g.particleSize * 7;
    this.chaff.uniforms.uLifeScale.value = c.chaffLifetime * 0.5 * g.particleLifetime;
    this.chaff.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chaff.uniforms.uOpacity.value = g.opacity;
    this.chaff.uniforms.uTurbulence.value = 0.3 * g.turbulence;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.glints.setGradient(getColor(c.colorGlintA), getColor(c.colorGlintB), getColor(c.colorGlintC), getColor(c.colorGlintD));
    this.glints.uniforms.uGravity.value.set(0, c.glintRise, 0);
    this.glints.uniforms.uSizeScale.value = c.glintSize * g.particleSize * 7;
    this.glints.uniforms.uLifeScale.value = c.glintLifetime * 0.5 * g.particleLifetime;
    this.glints.uniforms.uSpeedScale.value = g.particleSpeed;
    this.glints.uniforms.uOpacity.value = g.opacity;
    this.glints.uniforms.uGlow.value = c.glintGlow * g.glow;
    this.glints.uniforms.uTurbulence.value = c.glintTurbulence * g.turbulence;
  }

  /** The boil at the caster's hand as the colony comes out of it. */
  private releaseFx(): void {
    const c = settings.locusttide;
    const g = settings.global;

    this.colony.leadPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.muzzleSize * 0.25,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.35,
      intensity: c.muzzleIntensity,
      opacity: 0.85,
      fresnel: 1.3,
      displace: 0.7,
      colorA: getColor(c.colorMuzzleA),
      colorB: getColor(c.colorMuzzleB),
      colorC: getColor(c.colorMuzzleC),
    });

    _emit.position = _pos;
    _emit.radius = this.massRadius(0) * 0.4;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.7).setY(0.4).normalize();
    _emit.speed = c.glintSpeed * 2.2;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.glintLifetime;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.glints.emit(Math.round(c.castGlints * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  /** Everything the tide sheds while it is up. `scale`: 0..1, thinned once the colony is only
   * holding. */
  private colonyFx(dt: number, scale: number): void {
    const c = settings.locusttide;
    const g = settings.global;
    const time = frame.uTime.value;
    const u = this.leadU();
    const radius = this.massRadius(u);
    // The chaff and the dust are the ground answering, so they follow the bite, not the colony:
    // a spear flying overhead lifts nothing.
    const bite = this.biteAt(u);

    this.colony.shapeCentre(_centre);
    this.pointAt(u, _ground);

    let chaffCount = Math.round(this.chaffEmitter.tick(dt, c.chaffRate * scale * bite) * g.particleCount);
    if (chaffCount > 0) {
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.35).setY(1).normalize();
      _emit.speed = c.chaffSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = c.chaffSpread;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.75;
      _emit.life = c.chaffLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = c.chaffSpin;
      _emit.tint = null;
      _emit.time = time;

      // Split along the swathe, not fired from one point.
      const batches = Math.min(chaffCount, CHAFF_BATCHES);
      const per = Math.ceil(chaffCount / batches);
      while (chaffCount > 0) {
        this.pointAt(saturate(u - randRange(0, 0.1)), _pos);
        _pos.y = 0.05;
        _emit.position = _pos;
        _emit.radius = c.rutWidth;
        this.chaff.emit(Math.min(per, chaffCount), _emit);
        chaffCount -= per;
      }
    }

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale * bite) * g.particleCount);
    if (dustCount > 0) {
      _ground.y = 0.12;
      _emit.position = _ground;
      _emit.radius = c.rutWidth * 1.4;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }

    // The glints come off the mass, at whatever height it is flying.
    const glintCount = Math.round(this.glintEmitter.tick(dt, c.glintRate * scale) * g.particleCount);
    if (glintCount > 0) {
      _emit.position = _centre;
      _emit.radius = radius;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.glintSpeed;
      _emit.speedVariance = 0.9;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.8;
      _emit.life = c.glintLifetime;
      _emit.lifeVariance = 0.6;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.glints.emit(glintCount, _emit);
    }
  }

  /** Posts contact samples along the track as the front passes them: the fraction of the cast it
   * was taken at, a roll to the side so the swathe isn't a ruled line, and the time. */
  private trackFx(): void {
    const c = settings.locusttide;
    const samples = Math.max(1, Math.min(TRACK_MARKS, Math.round(c.rutSamples)));
    const u = this.leadU();
    while (this.markCount < samples && u >= (this.markCount + 1) / samples) {
      const at = (this.markCount + 1) / samples;
      this.markU[this.markCount] = at;
      this.markSlots[this.markCount] = this.track.mark(randRange(-0.35, 0.35), at, frame.uTime.value, this.biteAt(at));
      this.markCount++;
    }
  }

  onTravel(dt: number): void {
    this.sync(1);

    // The light rides the shape, not the floor under it.
    this.colony.shapeCentre(this.position);

    this.colonyFx(dt, 1);
    this.trackFx();
    this.ctx.shake.rumble(settings.locusttide.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.locusttide;
    const g = settings.global;
    const time = frame.uTime.value;

    this.colony.shapeCentre(_pos);
    this.pointAt(1, _ground);

    // The dust the spear drives out of the floor.
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.7,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.3,
      displace: 0.8,
      squash: 0.85,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring of chaff blown out across the ground.
    this.ctx.decals.spawn(DecalType.DUSTRING, _ground, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.9,
      width: 0.07,
      intensity: 0.8,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
      height: 0.02,
    });

    // And the stubble it throws up.
    _emit.position = _ground;
    _emit.radius = c.rutWidth * 1.6;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.25).setY(1).normalize();
    _emit.speed = c.chaffSpeed * 2.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.13;
    _emit.sizeVariance = 0.8;
    _emit.life = c.chaffLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = c.chaffSpin * 1.5;
    _emit.tint = null;
    _emit.time = time;
    this.chaff.emit(Math.round(c.burstChaff * g.particleCount), _emit);

    _emit.position = _pos;
    _emit.radius = this.massRadius(1);
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.glintSpeed * 3.2;
    _emit.spread = 1.0;
    _emit.size = 0.09;
    _emit.life = c.glintLifetime * 1.3;
    _emit.spin = 0;
    this.glints.emit(Math.round(c.burstGlints * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.1 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // 1 through the hold, easing to 0 through the blow-out. Cubic, so the last of the colony
    // hangs on and then goes.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.sync(fade);

    this.colony.shapeCentre(this.position);

    // Thinned as it dies, but never cut dead: a colony coming apart is still shedding.
    this.colonyFx(dt, fade * (t <= 1 ? 0.7 : 0.3));
  }

  onDestroy(): void {
    this.live = 0;
    this.markCount = 0;
    for (let i = 0; i < TRACK_MARKS; i++) this.markSlots[i] = null;
    this.colony.reset();
    this.track.clearMarks();
    this.track.setVisible(false);
  }

  dispose(): void {
    this.colony.dispose();
    this.track.dispose();
    super.dispose();
  }
}
