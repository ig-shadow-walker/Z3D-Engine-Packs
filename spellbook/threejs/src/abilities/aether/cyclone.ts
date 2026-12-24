// Cyclone (the reference's abilities/aether/CycloneAbility.js): a vortex touching down on the
// aimed circle.
//
// Four beats over three phases. Travel: a whorl of dust turns over on the target circle while
// the cast goes out; the scour inks itself and the ground ribbons crawl in. Touchdown, the first
// `spinUp` seconds of the impact phase: the column stands up out of the whorl, from a thread to
// its full profile. Hold: it grinds, throws debris up the wall and drags grit in across the
// floor. Rope-out, `fadeTime`: the foot lifts to `ropeLift` of the height while the column thins
// to a thread, so it dies from the bottom upward.
//
// The funnel's profile is one function, the tube's radiusAt. Nothing here writes down a radius:
// the wall ribbons, the flock's orbit, the dust ring, the debris and the scour all ask the tube.
// The one measurement that isn't the profile is `zoneRadius`, the aim circle: the floor the
// vortex draws air off, wider than the foot.
//
// A cast keeps two dice rolls: the seed, and a 0..1 turn for the scour's grooves.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { FilamentPaths, filamentLook } from "../../vfx/filament_paths";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { LeadPath, Silhouette, Swarm, swarmParams } from "../../vfx/swarm";
import { Tube, TubePath, type TubeState } from "../../vfx/tube";

/** The most filaments a ribbon role holds. */
const MAX_WALL = 18;
const MAX_INTAKE = 12;
/** Samples along one ribbon. */
const RIBBON_NODES = 64;
/** Agents the flock is built with; `swarmCount` stops here. */
const SWARM_CAPACITY = 192;
/** How many bearings one frame's dust is split between: a vortex sheds off its whole
 * circumference, and a frame's worth from one bearing reads as a puff thrown sideways. */
const RING_BATCHES = 4;

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _a = new THREE.Vector3();
const _b = new THREE.Vector3();
// Filled from the settings every frame.
const _look = filamentLook();
const _flock = swarmParams();
const _ground = groundFieldParams();

export default class Cyclone extends Ability {
  /** The column, and the profile everything reads. */
  private funnel!: Tube;
  /** The wall ribbons and the intake. */
  private paths!: FilamentPaths;
  /** Leaves, not birds: torn debris tumbles and curls. */
  private swarm!: Swarm;
  private scour!: GroundField;
  private seed = 0;
  private yawRoll = 0;
  private state!: TubeState & { origin: THREE.Vector3; target: THREE.Vector3; side: THREE.Vector3; fade: number };

  private dust!: ParticleSystem;
  private debris!: ParticleSystem;
  private grit!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private debrisEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;

  createShaders(): void {
    // Smooth along its length and detailed around it: the barrel needs facets or the silhouette
    // shows its sides up close.
    this.funnel = new Tube({ path: TubePath.FUNNEL, prefix: "funnel", nodes: 72, sides: 34, renderOrder: 10 });
    this.group.add(this.funnel.group);
    this.shapes.push(...this.funnel.shapes);

    this.paths = new FilamentPaths(this.group, { samples: RIBBON_NODES, capacity: MAX_WALL + MAX_INTAKE, renderOrder: 12 });

    this.swarm = new Swarm(this, { capacity: SWARM_CAPACITY, silhouette: Silhouette.LEAF, additive: false, renderOrder: 13, name: "cyclone.swarm" });

    this.scour = new GroundField(this.group, { mode: GroundMode.SCOUR, additive: false, depthTest: true, name: "CycloneScour" });

    this.seed = 0;
    this.yawRoll = 0;

    this.state = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 1, fade: 1, widthFade: 1, seed: 0, time: 0 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // The skirt. Not additive, so the vortex hides the floor behind it; swirling, so the skirt
    // turns with the funnel.
    this.dust = particles.get("cyclone.dust", { capacity: 2400, shape: ParticleShape.SMOKE, additive: false, curl: true, swirl: true, softFade: 1.1 });
    this.dust.uniforms.uDrag.value = 0.7;
    this.dust.uniforms.uEndSize.value = 2.6;
    this.dust.uniforms.uSizeIn.value = 0.14;
    this.dust.uniforms.uFadeIn.value = 0.18;
    this.dust.uniforms.uFadeOut.value = 0.42;

    // Chips carried up the wall: lit, they are rock.
    this.debris = particles.get("cyclone.debris", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, swirl: true, softFade: 0.3 });
    this.debris.uniforms.uDrag.value = 0.35;
    this.debris.uniforms.uEndSize.value = 0.9;
    this.debris.uniforms.uFadeOut.value = 0.7;

    // Grit streaming in across the floor, stretched along its velocity.
    this.grit = particles.get("cyclone.grit", { capacity: 2000, shape: ParticleShape.STREAK, additive: false, stretch: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 1.1;
    this.grit.uniforms.uEndSize.value = 0.4;
    this.grit.uniforms.uSizeIn.value = 0.04;
    this.grit.uniforms.uFadeIn.value = 0.05;
    this.grit.uniforms.uFadeOut.value = 0.45;

    this.dustEmitter = new RateEmitter();
    this.debrisEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.paths.liveCount + this.swarm.count;
  }

  /** The funnel stands for `lifetime`, then ropes out over `fadeTime`. */
  get impactDuration(): number {
    return Math.max(0.05, settings.cyclone.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.cyclone.fadeTime);
  }

  /** Dust breathes: one slow raised cosine, not a beat of two sines. */
  lightShimmer(): number {
    const c = settings.cyclone;
    return 1 - c.lightShimmer * 0.5 * (1 - Math.cos(this.age * c.lightShimmerSpeed * TAU));
  }

  /** Where the vortex stands: the far end of the aimed line, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** 0 while the cast travels, 1 once the column is fully up. */
  private standAmount(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.FADE) return 1;
    return Easing.outCubic(saturate(this.impactTime / Math.max(0.01, settings.cyclone.spinUp)));
  }

  /** 0 while it stands, 1 when it has roped out entirely. */
  private ropeAmount(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / this.fadeDuration);
  }

  /** Metres the foot floats at. This is the whole of the dissipation: the column keeps its mouth
   * where it was and lifts its base, so the skirt travels up the shaft. */
  private baseHeight(): number {
    const c = settings.cyclone;
    return lerp(c.baseHeight, c.height * c.ropeLift, Easing.inQuad(this.ropeAmount()));
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.debrisEmitter.reset();
    this.gritEmitter.reset();

    this.seed = rand() * 100;
    this.yawRoll = rand();

    this.swarm.roll(this.seed);
    this.scour.setVisible(true);
    this.sync(1);
  }

  /** Every metre from the settings, into the four modules and the three particle systems. The
   * tube goes first: every radiusAt and pointAt below reads what its sync worked out. `fade`: 1
   * while the funnel stands, falling as it ropes out. */
  private sync(fade: number): void {
    const c = settings.cyclone;
    const g = settings.global;
    const stand = this.standAmount();
    const rope = this.ropeAmount();
    const base = this.baseHeight();

    this.centrePoint(_centre);

    // 1. The column.
    const state = this.state;
    state.origin.set(_centre.x, base, _centre.z);
    // The mouth stays where it was put; only the foot climbs.
    state.target.set(_centre.x, Math.max(base + 0.25, c.height), _centre.z);
    state.side.copy(this.side);
    state.progress = 1;
    state.fade = fade * stand;
    // Two collapses on one number: the touchdown thread on the way up and the rope on the way
    // out.
    state.widthFade = lerp(c.touchTaper, 1, stand) * lerp(1, c.ropeTaper, Easing.inQuad(rope));
    state.seed = this.seed;
    state.time = this.age;
    this.funnel.sync(c, state, g);
    this.funnel.visible = state.fade > 0.002;

    // 2. The ribbons, placed against the profile.
    const wallTop = Math.max(0.05, c.ribbonTop);
    const footRadius = this.funnel.radiusAt(0);
    const wall = this.paths.role(0);
    this.funnel.pointAt(0, _a);
    this.funnel.pointAt(wallTop, _b);
    wall.spiralIn(_a, _b, footRadius * c.ribbonHug, this.funnel.radiusAt(wallTop) * c.ribbonHug, c.ribbonTurns, c.ribbonSpin, c.ribbonCurve, c.ribbonPhase, c.ribbonWobble);
    wall.style(1, 1, c.ribbonDim, 1).ends(1, 1, 1, 1).draw(2, 0.12, -1e4, 0);
    wall.count = Math.round(clampCount(c.wallRibbons, MAX_WALL) * stand);

    // The intake crawls in from the aim circle to the foot. It is the one role that touches the
    // floor, so it gets the ground damping and a clamp.
    const intake = this.paths.role(1);
    const floorY = base + c.intakeFloor;
    _a.set(_centre.x, floorY + Math.max(0.05, c.intakeLift), _centre.z);
    _b.set(_centre.x, floorY, _centre.z);
    intake.spiralIn(_a, _b, Math.max(footRadius, c.zoneRadius), footRadius, c.intakeTurns, c.intakeSpin, c.intakeCurve, c.intakePhase, c.intakeWobble);
    intake.style(1, 1, c.intakeDim, c.intakeDamp).ends(1, 1, 1, 1).draw(2, 0.2, floorY, 0);
    // It belongs to the ground: drawn while the whorl gathers and retired as the foot leaves the
    // floor.
    intake.count = Math.round(clampCount(c.intakeArms, MAX_INTAKE) * (1 - Easing.outQuad(rope)));

    _look.width = c.ribbonWidth;
    _look.glowWidth = c.ribbonGlowWidth;
    _look.glowOpacity = c.ribbonGlowOpacity;
    _look.jitter = c.ribbonJitter;
    _look.jitterScale = c.ribbonJitterScale;
    _look.octaves = c.ribbonOctaves;
    _look.jitterFalloff = c.ribbonJitterFalloff;
    _look.crawl = c.ribbonCrawl;
    _look.pinch = c.ribbonPinch;
    _look.restrike = c.ribbonRestrike;
    _look.flicker = c.ribbonFlicker;
    _look.flickerSpeed = c.ribbonFlickerSpeed;
    _look.strandFlash = c.ribbonStrandFlash;
    _look.coreSharp = c.ribbonCoreSharp;
    _look.glowFalloff = c.ribbonGlowFalloff;
    _look.softFade = c.ribbonSoftFade;
    _look.opacity = c.ribbonOpacity;
    _look.glow = c.ribbonGlow;
    _look.colorCore = c.colorRibbonCore;
    _look.colorInner = c.colorRibbonInner;
    _look.colorOuter = c.colorRibbonOuter;
    _look.colorHalo = c.colorRibbonHalo;
    _look.randomness = g.randomness;
    _look.noiseStrength = g.noiseStrength;
    _look.noiseFrequency = g.noiseFrequency;
    _look.noiseSpeed = g.noiseSpeed;
    _look.opacityScale = g.opacity;
    _look.glowScale = g.glow;
    this.paths.sync(_look, fade, this.seed);

    // 3. The flock, also placed against the profile.
    const ride = saturate(c.swarmRide);
    _flock.count = c.swarmCount;
    _flock.leadMode = LeadPath.ORBIT;
    // The cast's own clock times a rate.
    _flock.leadS = this.age * c.swarmRate;
    _flock.leadRate = c.swarmRate;
    _flock.orbitTurns = c.swarmTurns;
    _flock.orbitRadius = this.funnel.radiusAt(ride) * c.swarmHug;
    _flock.orbitHeight = this.funnel.pointAt(ride, _a).y;
    _flock.endHeight = 0;
    _flock.latticeX = c.swarmLatticeX;
    _flock.latticeY = c.swarmLatticeY;
    _flock.latticeZ = c.swarmLatticeZ;
    _flock.spacingSide = c.swarmSpacingSide;
    _flock.spacingUp = c.swarmSpacingUp;
    _flock.lag = c.swarmLag;
    _flock.jitter = c.swarmJitter;
    _flock.churn = c.swarmChurn;
    _flock.breathe = c.swarmBreathe;
    _flock.breatheRate = c.swarmBreatheRate;
    _flock.wander = c.swarmWander;
    _flock.wanderScale = c.swarmWanderScale;
    _flock.wanderSpeed = c.swarmWanderSpeed;
    _flock.gather = c.swarmGather;
    _flock.size = c.swarmSize;
    _flock.aspect = c.swarmAspect;
    _flock.sizeJitter = c.swarmSizeJitter;
    _flock.billboard = c.swarmBillboard;
    _flock.bank = c.swarmBank;
    _flock.bankMax = c.swarmBankMax;
    _flock.dihedral = c.swarmDihedral;
    _flock.flapRate = c.swarmFlapRate;
    _flock.curl = c.swarmCurl;
    _flock.edgeStretch = c.swarmEdgeStretch;
    _flock.edgeGain = c.swarmEdgeGain;
    // Debris is picked up as the column stands and dropped as it lets go.
    _flock.reveal = stand * (1 - Easing.inQuad(rope));
    _flock.revealSpread = c.swarmRevealSpread;
    _flock.silhouette = Silhouette.LEAF;
    _flock.lit = c.swarmLit;
    _flock.tint = c.swarmTint;
    _flock.tintJitter = c.swarmTintJitter;
    _flock.tintAlong = c.swarmTintAlong;
    _flock.opacity = c.swarmOpacity * g.opacity * fade;
    _flock.glow = c.swarmGlow * g.glow;
    _flock.softFade = c.swarmSoftFade;
    this.swarm.setBasis(this.origin, this.direction, this.side, this.length);
    this.swarm.setColors(c.colorSwarmA, c.colorSwarmB, c.colorSwarmC, c.colorSwarmD);
    this.swarm.update(this.age, _flock);

    // 4. The floor, the last reader of the same radius.
    _ground.centre = _centre;
    _ground.yaw = this.yawRoll * TAU;
    _ground.radius = footRadius * c.scourReach;
    _ground.height = c.scourHeight;
    // The grooves are cut as the whorl arrives and weather out from the outside in once the
    // vortex has gone.
    _ground.grow = this.phase === AbilityPhase.TRAVEL ? Easing.outQuad(this.u) : 1;
    _ground.recede = Easing.inQuad(rope) * 0.85;
    _ground.fade = 1;
    _ground.seed = this.seed;
    _ground.edge = c.scourEdge;
    _ground.ragged = c.scourRagged;
    _ground.raggedScale = c.scourRaggedScale;
    _ground.warp = c.scourWarp;
    _ground.relief = c.scourRelief;
    _ground.normalStep = c.scourNormalStep;
    _ground.ambient = c.scourAmbient;
    _ground.wrap = c.scourWrap;
    _ground.specular = c.scourSpecular;
    _ground.gloss = c.scourGloss;
    _ground.parallax = c.scourParallax;
    _ground.depth = c.scourDepth;
    _ground.lift = c.scourLift;
    _ground.sharp = c.scourSharp;
    _ground.detail = c.scourDetail;
    _ground.swirl = c.scourSwirl;
    _ground.arms = c.scourArms;
    _ground.speed = c.scourSpin;
    _ground.additive = c.scourAdditive;
    _ground.emissive = c.scourEmissive;
    _ground.opacity = c.scourOpacity;
    _ground.depthFade = c.scourDepthFade;
    _ground.colorBase = c.colorScourBase;
    _ground.colorEdge = c.colorScourEdge;
    _ground.colorGlow = c.colorScourGlow;
    _ground.colorDeep = c.colorScourDeep;
    _ground.noiseStrength = g.noiseStrength;
    _ground.noiseFrequency = g.noiseFrequency;
    _ground.noiseSpeed = g.noiseSpeed;
    _ground.opacityScale = g.opacity;
    this.scour.update(_ground);

    // 5. The particle systems.
    const whorling = this.phase === AbilityPhase.TRAVEL;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, whorling ? c.whorlRise : c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;
    // The whorl is wound tighter and faster than the standing skirt.
    this.dust.uniforms.uSwirl.value = whorling ? c.whorlSwirl : c.dustSwirl;
    this.dust.uniforms.uSwirlExpand.value = c.dustSwirlExpand;

    this.debris.setGradient(getColor(c.colorDebrisA), getColor(c.colorDebrisB), getColor(c.colorDebrisC), getColor(c.colorDebrisD));
    this.debris.uniforms.uGravity.value.set(0, c.debrisGravity, 0);
    this.debris.uniforms.uSizeScale.value = c.debrisSize * g.particleSize * 7;
    this.debris.uniforms.uLifeScale.value = c.debrisLifetime * 0.5 * g.particleLifetime;
    this.debris.uniforms.uSpeedScale.value = g.particleSpeed;
    this.debris.uniforms.uOpacity.value = g.opacity;
    this.debris.uniforms.uSwirl.value = c.debrisSwirl;
    this.debris.uniforms.uSwirlExpand.value = c.debrisSwirlExpand;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritRise, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = c.gritLifetime * 0.5 * g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;
    this.grit.uniforms.uStretch.value = c.gritStretch;
    this.grit.uniforms.uTurbulence.value = c.gritTurbulence * g.turbulence;
  }

  /** A point on the circle of `radius` about the vortex's axis, at height `y`, on the bearing
   * `angle`. Its two axes are the cast's own side and direction. */
  private ringPoint(radius: number, y: number, angle: number, out: THREE.Vector3): THREE.Vector3 {
    out.copy(_centre);
    out.addScaledVector(this.side, Math.cos(angle) * radius);
    out.addScaledVector(this.direction, Math.sin(angle) * radius);
    out.y = y;
    return out;
  }

  /** Dust, debris and grit, all three emitted onto the profile. `scale`: thinned while the
   * column is still standing up. */
  private vortexFx(dt: number, scale: number): void {
    const c = settings.cyclone;
    const g = settings.global;
    const time = frame.uTime.value;
    const base = this.baseHeight();
    const whorling = this.phase === AbilityPhase.TRAVEL;
    const skirt = this.funnel.radiusAt(0);

    // The skirt, or the whorl while travelling.
    const dustRate = whorling ? c.whorlRate : c.dustRate;
    let dustCount = Math.round(this.dustEmitter.tick(dt, dustRate * scale) * g.particleCount);
    if (dustCount > 0) {
      // The anchor is the point on the axis the grain turns about; it starts out on the skirt.
      _emit.anchor = _a.set(_centre.x, base + 0.05, _centre.z);
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = whorling ? c.dustSpeed * 0.35 : c.dustSpeed;
      _emit.speedVariance = 0.6;
      _emit.spread = 0.35;
      _emit.inherit = null;
      _emit.size = 1;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;

      const batches = Math.min(dustCount, RING_BATCHES);
      const per = Math.ceil(dustCount / batches);
      while (dustCount > 0) {
        // Whorling: the dust is still being gathered, so it comes off the whole disc.
        const r = whorling ? skirt * randRange(0.2, 1.15) : skirt * randRange(0.85, 1.15);
        this.ringPoint(r, base + randRange(0.02, 0.5), randRange(0, TAU), _pos);
        _emit.position = _pos;
        _emit.radius = skirt * 0.12;
        this.dust.emit(Math.min(per, dustCount), _emit);
        dustCount -= per;
      }
    }

    if (whorling) return;

    // Chips torn off and carried up the wall, thrown from the wall at the height they were
    // picked up at.
    const debrisCount = Math.round(this.debrisEmitter.tick(dt, c.debrisRate * scale) * g.particleCount);
    if (debrisCount > 0) {
      const u = saturate(rand() * c.ribbonTop);
      const wallRadius = this.funnel.radiusAt(u);
      this.funnel.pointAt(u, _a);
      this.ringPoint(wallRadius, _a.y, randRange(0, TAU), _pos);
      _emit.position = _pos;
      _emit.anchor = _a;
      _emit.radius = wallRadius * 0.1;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.debrisSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.5;
      _emit.inherit = null;
      _emit.size = 1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.debrisLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = time;
      this.debris.emit(debrisCount, _emit);
    }

    // Grit dragged in across the floor, from the aim circle.
    let gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate * scale) * g.particleCount);
    if (gritCount > 0) {
      _emit.anchor = null;
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.5;
      _emit.spread = 0.22;
      _emit.inherit = null;
      _emit.size = 1;
      _emit.sizeVariance = 0.6;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      const batches = Math.min(gritCount, RING_BATCHES);
      const per = Math.ceil(gritCount / batches);
      while (gritCount > 0) {
        const angle = randRange(0, TAU);
        const r = randRange(skirt, Math.max(skirt + 0.1, c.zoneRadius));
        this.ringPoint(r, c.intakeFloor + randRange(0, 0.15), angle, _pos);
        _emit.position = _pos;
        _emit.radius = 0.2;
        // Inward and slightly across, which gives the intake its curl.
        _dir.copy(_centre).sub(_pos).setY(0.35).normalize();
        _dir.addScaledVector(this.side, -Math.sin(angle) * 0.55);
        _dir.addScaledVector(this.direction, Math.cos(angle) * 0.55);
        _emit.direction = _dir.normalize();
        this.grit.emit(Math.min(per, gritCount), _emit);
        gritCount -= per;
      }
    }
  }

  onTravel(dt: number): void {
    this.sync(1);
    this.vortexFx(dt, 1);
  }

  onImpact(): void {
    const c = settings.cyclone;
    const g = settings.global;

    this.centrePoint(_centre);
    _pos.set(_centre.x, c.baseHeight + this.funnel.radiusAt(0) * 0.35, _centre.z);

    // The ball of dust at touchdown, sized off the foot.
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: this.funnel.radiusAt(0) * 0.5,
      endRadius: c.touchSize * g.explosionIntensity,
      life: 0.9,
      intensity: c.touchIntensity,
      opacity: 0.65,
      fresnel: 1.4,
      displace: 0.7,
      squash: 0.55,
      colorA: getColor(c.colorTouchA),
      colorB: getColor(c.colorTouchB),
      colorC: getColor(c.colorTouchC),
    });

    // A hard slug of grit thrown off the ring the instant the foot bites.
    _emit.position = _pos;
    _emit.anchor = null;
    _emit.radius = this.funnel.radiusAt(0) * 0.8;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.gritSpeed * 1.4;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.size = 1.3;
    _emit.sizeVariance = 0.7;
    _emit.life = c.gritLifetime * 1.6;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.grit.emit(Math.round(140 * g.particleCount), _emit);

    this.ctx.shake.add(c.touchShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorTouchFlash), c.touchFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.cyclone;
    // `t` runs 0..1 while it stands, then 1..2 while it ropes out. The column's own collapse is
    // in the width and the rising foot, so the fade only takes the last of the light out.
    const rope = t <= 1 ? 0 : saturate(t - 1);
    this.sync(1 - Easing.inCubic(rope) * 0.9);

    // The light rides the column and climbs with the foot.
    this.funnel.pointAt(saturate(c.lightRide), this.position);

    this.vortexFx(dt, this.standAmount() * (1 - rope * 0.7));
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake * (1 - rope), dt);
  }

  onDestroy(): void {
    this.paths.clear();
    this.swarm.reset();
    this.scour.setVisible(false);
    this.funnel.visible = false;
  }

  dispose(): void {
    this.funnel.dispose();
    this.paths.dispose();
    this.swarm.dispose();
    this.scour.dispose();
    super.dispose();
  }
}

/** Whole filaments, never more than the role holds. */
function clampCount(value: number, max: number): number {
  return Math.max(0, Math.min(max, Math.round(value)));
}
