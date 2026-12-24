// Wasp Funnel: a nest opens on the aimed circle and a funnel of wasps stands up out of it.
//
// Four beats: the mouth chews itself open in the floor while the cast is still going out, the
// column stands up over `standTime`, it holds and surges for `lifetime`, and then it sinks: the
// mouth dropping and the column thinning while the carpet of crawlers swells.
//
// The surge is a density wave: each agent is pushed along the wave axis by a sine of its own
// place on that axis, so bands of crowded wasps climb the funnel. The same wave is read here
// twice more, for the pollen thrown from the mouth on each crest and for the light. Every radius
// is asked of the funnel tube (`radiusAt`): the barrel of agents, the crawlers' disc, the pit and
// the pollen ring. The agents fill only the funnel's cylindrical section (`barrelFrom` to
// `barrelTo`); the two flares are the tube's haze, the pit and the pollen.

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
import { Tube, TubePath, type TubeState } from "../../vfx/tube";

const TAU = Math.PI * 2;

/** The most agents: `wasps` and `crawlers` are held to these. */
const MAX_WASPS = 760;
const MAX_CRAWLERS = 260;

// The colony's column and ball in its shape field's own units (they mirror `colony_shape_field`
// in the flock's shader): dividing by them makes `columnHug = 1` exactly the tube's radius.
const COLUMN_UNIT_RADIUS = 0.46;
const COLUMN_UNIT_HALF = 0.96;
const BALL_UNIT_RADIUS = 0.9;

/** How many bearings one frame's grit is split between: a nest is disturbed all round its
 * mouth. */
const GRIT_BATCHES = 3;

const _column = colonySwarmParams();
const _crawl = colonySwarmParams();
const _pit = groundFieldParams();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _mouth = new THREE.Vector3();
const _axis = new THREE.Vector3();
const _flat = new THREE.Vector3();
const _ride = new THREE.Vector3();

export default class Waspfunnel extends Ability {
  /** The haze column, and the profile everything else reads. */
  private funnel!: Tube;
  /** The colony in the barrel. */
  private colony!: ColonySwarm;
  /** The carpet on the mouth. */
  private crawlers!: ColonySwarm;
  /** The mouth itself. */
  private pit!: GroundField;
  private motes!: ParticleSystem;
  private grit!: ParticleSystem;
  private haze!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;
  private hazeEmitter!: RateEmitter;
  /** Dice, rolled every cast. */
  private seed = 0;
  private yawRoll = 0;
  /** Agents drawn last frame, both colonies. */
  private live = 0;
  /** 0 while travelling, then `t` out of `onFade`: 0..1 hold, 1..2 collapse. */
  private beat = 0;
  /** Set on the frame the collapse begins. */
  private sank = false;
  private state!: TubeState & { origin: THREE.Vector3; target: THREE.Vector3; side: THREE.Vector3 };

  createShaders(): void {
    // Smooth along its length, detailed round it: the barrel needs facets or its outline shows
    // its polygons when the camera comes near.
    this.funnel = new Tube({ path: TubePath.FUNNEL, prefix: "funnel", nodes: 64, sides: 30, renderOrder: 10 });
    this.group.add(this.funnel.group);
    this.shapes.push(...this.funnel.shapes);

    // Not additive: wasps cover wasps, so a crest reads as thicker.
    this.colony = new ColonySwarm(this, { capacity: MAX_WASPS, silhouette: Silhouette.BIRD, additive: false, renderOrder: 13, name: "waspfunnel.colony" });
    this.crawlers = new ColonySwarm(this, { capacity: MAX_CRAWLERS, silhouette: Silhouette.BIRD, additive: false, renderOrder: 12, name: "waspfunnel.crawlers" });

    this.pit = new GroundField(this.group, { mode: GroundMode.FUNNEL, additive: false, depthTest: true, name: "WaspNestMouth" });

    this.seed = 0;
    this.yawRoll = 0;
    this.live = 0;
    this.beat = 0;
    this.sank = false;

    this.state = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 1, fade: 1, widthFade: 1, seed: 0, time: 0 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Pollen and wing-dust thrown out of the mouth: the one bright thing in the spell, and it
    // fires on the crest of the surge.
    this.motes = particles.get("waspfunnel.motes", { capacity: 2200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.35 });
    this.motes.uniforms.uDrag.value = 1.6;
    this.motes.uniforms.uEndSize.value = 0.2;
    this.motes.uniforms.uSizeIn.value = 0.05;
    this.motes.uniforms.uFadeIn.value = 0.06;
    this.motes.uniforms.uFadeOut.value = 0.45;

    // Chips of chewed ground whipped off the skirt: lit, so it reads as matter.
    this.grit = particles.get("waspfunnel.grit", { capacity: 1800, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 1.0;
    this.grit.uniforms.uEndSize.value = 0.6;
    this.grit.uniforms.uSizeIn.value = 0.04;
    this.grit.uniforms.uFadeIn.value = 0.05;
    this.grit.uniforms.uFadeOut.value = 0.5;

    // Dry haze standing round the foot.
    this.haze = particles.get("waspfunnel.haze", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.haze.uniforms.uDrag.value = 2.1;
    this.haze.uniforms.uEndSize.value = 2.6;
    this.haze.uniforms.uSizeIn.value = 0.18;
    this.haze.uniforms.uFadeIn.value = 0.24;
    this.haze.uniforms.uFadeOut.value = 0.3;

    this.moteEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
    this.hazeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.waspfunnel.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.waspfunnel.fadeTime);
  }

  /** The light carries the wingbeat and the surge: a shallow, fast, stepped flutter, and brighter
   * as a crest climbs past the height it sits at. */
  lightShimmer(): number {
    const c = settings.waspfunnel;
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const noise = Math.abs(Math.sin(step * 127.1) * 43758.5453) % 1;
    const wing = 1 - saturate(c.lightFlicker) * noise;
    this.funnel.pointAt(saturate(c.lightRide), _ride);
    return Math.max(0, wing * (1 + saturate(c.lightSurge) * this.surgeAt(_ride)));
  }

  /** Seconds since the nest opened: zero while the cast is still going out. */
  private sinceArrival(): number {
    return this.phase === AbilityPhase.TRAVEL ? 0 : this.impactTime + this.fadeTime;
  }

  /** 0..1: how far the column has stood up out of the mouth. */
  private stand(): number {
    const c = settings.waspfunnel;
    return Easing.outCubic(saturate(this.sinceArrival() / Math.max(0.02, c.standTime)));
  }

  /** 0..1: how far it has sunk back into the mouth. `beat` runs 1..2 through the collapse. */
  private sink(): number {
    return Easing.inQuad(saturate(this.beat - 1));
  }

  /** 0..1: how far the mouth has chewed itself open. Runs from the cast, not the arrival. */
  private mouthOpen(): number {
    const c = settings.waspfunnel;
    return Easing.outCubic(saturate(this.age / Math.max(0.02, c.pitGrowTime)));
  }

  /** The wave axis, as `ColonySwarm` works it out: world up leant towards the flattened cast
   * heading by `waveAlong`. */
  private surgeAxis(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.waspfunnel;
    out.set(0, 1, 0).lerp(_flat.copy(this.direction).setY(0.0001), saturate(c.waveAlong));
    if (out.lengthSq() < 1e-8) out.set(0, 1, 0);
    return out.normalize();
  }

  /** The surge at a point, -1..1: the colony's wave phase, on the shaders' clock, so an emitter
   * and a light can fire on the crest the eye is watching. */
  private surgeAt(point: THREE.Vector3): number {
    const c = settings.waspfunnel;
    const len = Math.max(0.05, c.waveLength);
    this.surgeAxis(_axis);
    const along = point.dot(_axis);
    return Math.sin((TAU * (along - c.waveSpeed * frame.uTime.value)) / len);
  }

  /** Where the nest is: a far cast lands on its circle, so this is the target. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out);
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.gritEmitter.reset();
    this.hazeEmitter.reset();

    this.beat = 0;
    this.sank = false;

    this.seed = rand() * 100;
    this.yawRoll = rand();

    this.colony.roll(this.seed);
    this.crawlers.roll(this.seed + 41.7);
    this.pit.setVisible(true);

    this.sync(1);
  }

  /** The four modules and the three particle systems from the settings. The tube goes first:
   * every `radiusAt` and `pointAt` below reads what that sync worked out. `fade`: 1 while the
   * funnel stands, down to 0 as it sinks. */
  private sync(fade: number): void {
    const c = settings.waspfunnel;
    const g = settings.global;
    const stand = this.stand();
    const sink = this.sink();
    const base = c.baseHeight;

    this.centrePoint(_centre);

    // The haze column.
    const state = this.state;
    state.origin.set(_centre.x, base, _centre.z);
    // The mouth drops as the nest takes the colony back in: the column dies downward.
    state.target.set(_centre.x, Math.max(base + 0.3, c.height * lerp(1, c.sinkDrop, sink)), _centre.z);
    state.side.copy(this.side);
    state.progress = 1;
    state.fade = fade * stand;
    // Two collapses on one number: the thread the column stands up out of, and the thread it
    // sinks back to.
    state.widthFade = lerp(c.standTaper, 1, stand) * lerp(1, c.sinkTaper, sink);
    state.seed = this.seed;
    state.time = this.age;
    this.funnel.sync(c, state, g);
    this.funnel.visible = (state.fade as number) > 0.002;

    // The colony, placed against the profile.
    const from = saturate(Math.min(c.barrelFrom, c.barrelTo));
    const to = Math.max(from + 1e-3, saturate(Math.max(c.barrelFrom, c.barrelTo)));
    const mid = (from + to) * 0.5;
    this.funnel.pointAt(from, _pos);
    const barrelBottom = _pos.y;
    this.funnel.pointAt(to, _pos);
    const barrelTop = _pos.y;
    const barrelMid = (barrelBottom + barrelTop) * 0.5;
    const barrelRadius = this.funnel.radiusAt(mid) * c.columnHug;

    const p = _column;
    const wasps = clamp(Math.round(c.wasps), 0, MAX_WASPS);
    p.count = wasps;
    // The lead doesn't travel, it stands at the nest. The barrel's mid height goes to the lead,
    // not to `shapeUp`, so the flock the agents fall back into as `condense` drops is centred
    // where the shape is.
    p.leadMode = LeadPath.POINT;
    p.leadS = 0;
    p.leadRate = 0;
    p.endHeight = barrelMid;

    p.latticeX = c.latticeX;
    p.latticeY = c.latticeY;
    p.latticeZ = c.latticeZ;
    p.spacingSide = c.spacingSide;
    p.spacingUp = c.spacingUp;
    p.lag = c.lag;
    p.jitter = c.jitter * g.randomness;
    p.churn = c.churn;
    p.breathe = c.breathe;
    p.breatheRate = c.breatheRate;
    p.wander = c.wander * g.turbulence;
    p.wanderScale = c.wanderScale * g.noiseFrequency;
    p.wanderSpeed = c.wanderSpeed * g.noiseSpeed;
    p.gather = c.gather;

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
    // Filled on its own clock and emptied as the column sinks, agent by agent against their own
    // dice. `revealTime` isn't `standTime`: the shape standing up and the funnel filling with
    // wasps are two beats.
    const appear = saturate(this.sinceArrival() / Math.max(0.02, c.revealTime));
    p.reveal = saturate(Math.min(appear, 1 - sink));
    p.revealSpread = c.revealSpread;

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

    // The barrel. Both shapes are the column and the blend is 0: this spell doesn't morph, it
    // surges.
    p.shapeA = ColonyShape.COLUMN;
    p.shapeB = ColonyShape.COLUMN;
    p.shapeBlend = 0;
    p.condense = saturate(c.condense) * stand;
    p.shapeWidth = barrelRadius / COLUMN_UNIT_RADIUS;
    p.shapeDepth = barrelRadius / COLUMN_UNIT_RADIUS;
    p.shapeHeight = Math.max(0.05, (barrelTop - barrelBottom) * 0.5) / COLUMN_UNIT_HALF;
    p.shapeForward = 0;
    p.shapeSide = 0;
    p.shapeUp = 0;
    p.shapeSpin = c.shapeSpin;
    p.shapeFill = c.shapeFill;
    p.shapeSteps = c.shapeSteps;
    p.shapeSlack = c.shapeSlack;
    p.shapeRough = c.shapeRough * g.randomness;

    // The density wave.
    p.waveAmp = c.waveAmp;
    p.waveLength = c.waveLength;
    p.waveSpeed = c.waveSpeed;
    p.waveAlong = c.waveAlong;

    p.cling = 0;
    p.floorY = 0;
    p.crawlHeight = 0;

    this.colony.setBasis(this.origin, this.direction, this.side, this.length);
    this.colony.setColors(c.colorWaspA, c.colorWaspB, c.colorWaspC, c.colorWaspD);
    this.colony.update(this.age, p);

    // The carpet, also placed against the profile.
    const skirt = this.funnel.radiusAt(0);
    const q = _crawl;
    const carpetRadius = skirt * c.crawlReach;
    const crawlers = clamp(Math.round(c.crawlers * lerp(1, c.crawlSwell, sink)), 0, MAX_CRAWLERS);
    q.count = crawlers;
    q.leadMode = LeadPath.POINT;
    q.leadS = 0;
    q.leadRate = 0;
    q.endHeight = c.crawlHeight;

    q.latticeX = c.crawlLatticeX;
    q.latticeY = 1;
    q.latticeZ = c.crawlLatticeZ;
    q.spacingSide = c.crawlSpacing;
    q.spacingUp = c.crawlSpacing;
    q.lag = 0;
    q.jitter = c.crawlJitter * g.randomness;
    q.churn = c.crawlChurn;
    q.breathe = 0;
    q.breatheRate = c.breatheRate;
    q.wander = c.wander * 0.5 * g.turbulence;
    q.wanderScale = c.wanderScale * g.noiseFrequency;
    q.wanderSpeed = c.wanderSpeed * g.noiseSpeed;
    q.gather = c.gather;

    q.size = c.size * c.crawlSize;
    q.aspect = c.aspect;
    q.sizeJitter = c.sizeJitter * g.randomness;
    q.billboard = c.billboard;
    q.bank = c.bank;
    q.bankMax = c.bankMax;
    q.dihedral = c.dihedral;
    q.flapRate = c.flapRate;
    q.curl = c.wingCurl;
    q.edgeStretch = c.edgeStretch;
    // The carpet arrives with the mouth, not with the column: these are the wasps that never
    // left.
    q.reveal = this.mouthOpen();
    q.revealSpread = c.revealSpread;

    q.silhouette = Silhouette.BIRD;
    q.sweep = c.sweep;
    q.edgeGain = c.edgeGain;
    q.lit = c.lit;
    q.tint = c.tint;
    q.tintJitter = c.tintJitter;
    q.tintAlong = c.tintAlong;
    q.opacity = c.crawlOpacity * g.opacity * fade;
    q.glow = c.glow * g.glow;
    q.softFade = c.softFade;

    // A ball squashed flat is a disc; `cling` then pins the agents to the floor.
    q.shapeA = ColonyShape.BALL;
    q.shapeB = ColonyShape.BALL;
    q.shapeBlend = 0;
    q.condense = saturate(c.crawlCondense);
    q.shapeWidth = carpetRadius / BALL_UNIT_RADIUS;
    q.shapeDepth = carpetRadius / BALL_UNIT_RADIUS;
    q.shapeHeight = c.crawlThickness / BALL_UNIT_RADIUS;
    q.shapeForward = 0;
    q.shapeSide = 0;
    q.shapeUp = 0;
    q.shapeSpin = c.crawlChurn * 0.3;
    q.shapeFill = 1;
    q.shapeSteps = c.shapeSteps;
    q.shapeSlack = c.shapeSlack;
    q.shapeRough = c.shapeRough * g.randomness;

    // The same wave runs through the carpet, and `cling` flattens it back onto the floor: the
    // crawlers bunch and thin in step with the column above them.
    q.waveAmp = c.waveAmp;
    q.waveLength = c.waveLength;
    q.waveSpeed = c.waveSpeed;
    q.waveAlong = c.waveAlong;

    q.cling = saturate(c.crawlCling);
    q.floorY = 0;
    q.crawlHeight = c.crawlHeight;

    this.crawlers.setBasis(this.origin, this.direction, this.side, this.length);
    this.crawlers.setColors(c.colorWaspA, c.colorWaspB, c.colorWaspC, c.colorWaspD);
    this.crawlers.update(this.age, q);

    this.live = wasps + crawlers;

    // The mouth, the last reader of the same radius.
    _pit.centre = _centre;
    _pit.yaw = this.yawRoll * TAU;
    _pit.height = c.pitHeight;
    _pit.radius = Math.max(0.2, skirt * c.pitReach);
    _pit.length = 1;
    _pit.grow = this.mouthOpen();
    _pit.recede = 0;
    _pit.progress = 1;
    _pit.fade = fade;
    _pit.seed = this.seed;

    _pit.edge = c.pitEdge;
    _pit.ragged = c.pitRagged;
    _pit.raggedScale = c.pitRaggedScale * g.noiseFrequency;
    _pit.warp = c.pitWarp * g.noiseStrength;

    _pit.relief = c.pitRelief;
    _pit.normalStep = c.pitNormalStep;
    _pit.ambient = c.pitAmbient;
    _pit.wrap = c.pitWrap;
    _pit.specular = c.pitSpecular;
    _pit.gloss = c.pitGloss;
    _pit.parallax = c.pitParallax;

    _pit.cell = c.pitCell;
    _pit.cellJitter = c.pitCellJitter;
    _pit.seam = c.pitSeam;
    _pit.thickness = c.pitLipDrop;
    _pit.lift = c.pitSpoil;
    _pit.depth = c.pitDepth;
    _pit.sharp = c.pitSharp;
    _pit.detail = c.pitDetail;
    // A funnel reads none of these.
    _pit.swirl = 0;
    _pit.arms = 0;
    _pit.speed = 0;
    _pit.flow = 0;
    _pit.windAngle = 0;

    _pit.additive = false;
    _pit.emissive = c.pitEmissive;
    _pit.opacity = c.pitOpacity;
    _pit.depthFade = c.pitDepthFade;
    _pit.colorBase = c.colorPitBase;
    _pit.colorEdge = c.colorPitEdge;
    _pit.colorGlow = c.colorPitGlow;
    _pit.colorDeep = c.colorPitDeep;

    _pit.noiseStrength = g.noiseStrength;
    _pit.noiseFrequency = g.noiseFrequency;
    _pit.noiseSpeed = g.noiseSpeed;
    _pit.opacityScale = g.opacity;

    this.pit.update(_pit);
    this.pit.setVisible(fade > 0.001);

    this.syncParticles();
  }

  /** The three particle systems' colours and scales, every frame. */
  private syncParticles(): void {
    const c = settings.waspfunnel;
    const g = settings.global;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = c.moteGlow * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = c.gritLifetime * 0.5 * g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;
    this.grit.uniforms.uTurbulence.value = 0.3 * g.turbulence;

    this.haze.setGradient(getColor(c.colorHazeA), getColor(c.colorHazeB), getColor(c.colorHazeC), getColor(c.colorHazeD));
    this.haze.uniforms.uGravity.value.set(0, c.hazeRise, 0);
    this.haze.uniforms.uSizeScale.value = c.hazeSize * g.particleSize;
    this.haze.uniforms.uLifeScale.value = c.hazeLifetime * 0.5 * g.particleLifetime;
    this.haze.uniforms.uSpeedScale.value = c.hazeSpeed * g.particleSpeed;
    this.haze.uniforms.uOpacity.value = c.hazeOpacity * g.opacity;
    this.haze.uniforms.uTurbulence.value = c.hazeTurbulence * g.turbulence;
  }

  /** Everything the nest sheds while it is up. The pollen's rate follows the surge at the mouth,
   * so a puff leaves the top each time a crest arrives there. `scale`: 0..1, thinned as the
   * column sinks. */
  private nestFx(dt: number, scale: number): void {
    const c = settings.waspfunnel;
    const g = settings.global;
    const time = frame.uTime.value;

    this.centrePoint(_centre);
    this.funnel.pointAt(1, _mouth);
    const skirt = this.funnel.radiusAt(0);
    const mouthRadius = this.funnel.radiusAt(1);

    // 0 in the trough, 2 on the crest, and never under 0.
    const crest = Math.max(0, 1 + saturate(c.surgeGain) * this.surgeAt(_mouth));

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale * crest) * g.particleCount);
    if (moteCount > 0) {
      _emit.position = _mouth;
      _emit.radius = mouthRadius;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.08;
      _emit.sizeVariance = 0.7;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    let gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate * scale) * g.particleCount);
    if (gritCount > 0) {
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.75;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = c.gritSpin;
      _emit.tint = null;
      _emit.time = time;

      // Round the mouth, not out of the middle of it.
      const batches = Math.min(gritCount, GRIT_BATCHES);
      const per = Math.ceil(gritCount / batches);
      while (gritCount > 0) {
        const a = rand() * TAU;
        // Between the skirt the funnel has and the circle the aim promised.
        const r = randRange(skirt, Math.max(skirt, c.zoneRadius));
        _pos.set(_centre.x + Math.cos(a) * r, 0.06, _centre.z + Math.sin(a) * r);
        _emit.position = _pos;
        _emit.radius = skirt * 0.25;
        this.grit.emit(Math.min(per, gritCount), _emit);
        gritCount -= per;
      }
    }

    const hazeCount = Math.round(this.hazeEmitter.tick(dt, c.hazeRate * scale) * g.particleCount);
    if (hazeCount > 0) {
      _pos.set(_centre.x, 0.15, _centre.z);
      _emit.position = _pos;
      _emit.radius = Math.max(skirt, c.zoneRadius) * 0.9;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.hazeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.5;
      _emit.life = c.hazeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;
      this.haze.emit(hazeCount, _emit);
    }
  }

  /** The one-shot as the mouth tears open and the column comes out of it. */
  private openFx(): void {
    const c = settings.waspfunnel;
    const g = settings.global;
    const time = frame.uTime.value;

    this.centrePoint(_centre);
    _pos.copy(_centre);
    _pos.y = c.baseHeight + this.funnel.radiusAt(0) * 0.4;

    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.openSize * 0.25,
      endRadius: c.openSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.openIntensity,
      opacity: 0.9,
      fresnel: 1.3,
      displace: 0.75,
      squash: 0.7,
      colorA: getColor(c.colorOpenA),
      colorB: getColor(c.colorOpenB),
      colorC: getColor(c.colorOpenC),
    });

    this.ctx.decals.spawn(DecalType.DUSTRING, _centre, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.9,
      width: 0.07,
      intensity: 0.8,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
      height: 0.02,
    });

    _emit.position = _centre;
    _emit.radius = this.funnel.radiusAt(0);
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.gritSpeed * 2.2;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.8;
    _emit.life = c.gritLifetime * 1.3;
    _emit.lifeVariance = 0.6;
    _emit.spin = c.gritSpin * 1.4;
    _emit.tint = null;
    _emit.time = time;
    this.grit.emit(Math.round(c.openGrit * g.particleCount), _emit);

    _emit.speed = c.moteSpeed * 2.6;
    _emit.spread = 0.9;
    _emit.size = 0.08;
    _emit.life = c.moteLifetime;
    _emit.spin = 0;
    this.motes.emit(Math.round(c.openMotes * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.1 * g.explosionIntensity;
  }

  /** The one-shot on the frame the column starts to sink. */
  private collapseFx(): void {
    const c = settings.waspfunnel;
    const g = settings.global;

    this.centrePoint(_centre);

    _emit.position = _centre;
    _emit.radius = this.funnel.radiusAt(0) * 1.2;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.gritSpeed * 1.4;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.8;
    _emit.life = c.gritLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = c.gritSpin;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.grit.emit(Math.round(c.collapseGrit * g.particleCount), _emit);
  }

  onTravel(dt: number): void {
    this.beat = 0;
    this.sync(1);

    // The light sits at the nest from the moment the cast leaves: what the player watches is the
    // circle, not the throw.
    this.funnel.pointAt(saturate(settings.waspfunnel.lightRide), this.position);

    // Only the ground is doing anything while the cast is still out: the mouth is chewing itself
    // open and throwing grit, and there is no column yet.
    this.nestFx(dt, this.mouthOpen() * 0.5);
  }

  onImpact(): void {
    this.sync(1);
    this.openFx();
  }

  onFade(dt: number, t: number): void {
    this.beat = t;

    // 1 through the stand, easing to 0 through the collapse. Cubic, so the last of the colony
    // hangs on and then goes.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.sync(fade);

    if (t > 1 && !this.sank) {
      this.sank = true;
      this.collapseFx();
    }

    this.funnel.pointAt(saturate(settings.waspfunnel.lightRide), this.position);
    this.nestFx(dt, fade * (t <= 1 ? 1 : 0.4));
    this.ctx.shake.rumble(settings.waspfunnel.rumble * settings.global.cameraShake * fade, dt);
  }

  onDestroy(): void {
    this.live = 0;
    this.beat = 0;
    this.sank = false;
    this.colony.reset();
    this.crawlers.reset();
    this.funnel.visible = false;
    this.pit.setVisible(false);
  }

  dispose(): void {
    this.colony.dispose();
    this.crawlers.dispose();
    this.funnel.dispose();
    this.pit.dispose();
    super.dispose();
  }
}
