// Sanguine Pact (the reference's abilities/blood/SanguinePactAbility.js): a bargain sealed on a
// circle. The pool draws itself, a column of mist rises, beads of blood climb on real inclined
// orbits round it, and the seal flattens every orbit into one ring.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { beadOrbitShape, createBeadGeometry, MAX_BEADS, syncBeadOrbit, type BeadState } from "../../materials/bead_orbit";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { FilamentPaths, filamentLook } from "../../vfx/filament_paths";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";
import type { Shape } from "../../wesl";

/** Samples along one filament. */
const NODES = 64;
/** The most filaments across all three roles. */
const MAX_FILAMENTS = 44;

const ROLE_THREADS = 0;
const ROLE_RIM = 1;
const ROLE_LEASH = 2;

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _hand = new THREE.Vector3();
const _a = new THREE.Vector3();
const _b = new THREE.Vector3();

const _pool = groundFieldParams();
const _look = filamentLook();
const _bead: BeadState = { centre: new THREE.Vector3(), age: 0, seed: 0, count: 0, climb: 0, seal: 0, reveal: 0, fade: 1 };
_pool.centre = _centre;

export default class Sanguinepact extends Ability {
  private pool!: GroundField;
  private column!: VolumeHull;
  private beadGeometry!: THREE.InstancedBufferGeometry;
  private beads!: Shape;
  private paths!: FilamentPaths;
  private motes!: ParticleSystem;
  private drips!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private dripEmitter!: RateEmitter;
  /** The cast's one dice roll. */
  private seed = 0;
  /** Filaments and beads drawn last frame. */
  private live = 0;
  /** The stain is laid once a cast, at the seal. */
  private stained = false;

  createShaders(): void {
    // Not additive: a pool of blood is darker than the floor it lies on.
    this.pool = new GroundField(this.group, { mode: GroundMode.POOL, additive: false, depthTest: true, renderOrder: 5, name: "SanguinePact:pool" });

    // A cylinder standing on the floor; place() only turns it about the vertical.
    this.column = new VolumeHull({ hull: HullShape.CYLINDER, medium: Medium.MIST, prefix: "mist", maxSteps: 40, renderOrder: 12, seed: rand() * 97 });
    this.group.add(this.column.mesh);

    this.beadGeometry = createBeadGeometry(MAX_BEADS, 1);
    this.beads = this.shape(beadOrbitShape(this.beadGeometry));
    this.beads.mesh.frustumCulled = false;
    this.beads.mesh.renderOrder = 10;

    this.paths = new FilamentPaths(this.group, { samples: NODES, capacity: MAX_FILAMENTS, renderOrder: 11 });

    this.seed = 0;
    this.live = 0;
    this.stained = false;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Hard flecks of blood carried up by the column; not additive, so no pink sparks.
    this.motes = particles.get("sanguinepact.motes", { capacity: 2000, shape: ParticleShape.SOFT, additive: false, curl: true, lit: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.1;
    this.motes.uniforms.uEndSize.value = 0.3;
    this.motes.uniforms.uSizeIn.value = 0.08;
    this.motes.uniforms.uFadeIn.value = 0.12;
    this.motes.uniforms.uFadeOut.value = 0.4;

    // What the beads shed on the way round: falls back into the pool.
    this.drips = particles.get("sanguinepact.drips", { capacity: 1200, shape: ParticleShape.SOFT, additive: false, lit: true, softFade: 0.25 });
    this.drips.uniforms.uDrag.value = 0.5;
    this.drips.uniforms.uEndSize.value = 0.5;
    this.drips.uniforms.uSizeIn.value = 0.03;
    this.drips.uniforms.uFadeIn.value = 0.05;
    this.drips.uniforms.uFadeOut.value = 0.45;

    this.moteEmitter = new RateEmitter();
    this.dripEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  /** The column stands and the beads climb. */
  get impactDuration(): number {
    return Math.max(0.05, settings.sanguinepact.holdTime * settings.global.lifetime);
  }

  /** Then the pact seals and goes out. */
  get fadeDuration(): number {
    return Math.max(0.05, settings.sanguinepact.sealTime);
  }

  /** Two slow beats, so the light breathes. */
  lightShimmer(): number {
    return 0.85 + 0.15 * Math.sin(this.age * 1.9) * Math.sin(this.age * 0.7);
  }

  /** 0..1 how far the pact has run out to the circle. */
  private draw(): number {
    return this.phase === AbilityPhase.TRAVEL ? this.u : 1;
  }

  /** 0..1 through the hold. */
  private hold(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.IMPACT) return saturate(this.impactTime / this.impactDuration);
    return 1;
  }

  /** 0..1 through the seal phase. */
  private sealPhase(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / this.fadeDuration);
  }

  /** 0..1 how flat the orbits are: snaps over the first `sealSnap` of the seal phase. */
  private seal(): number {
    const c = settings.sanguinepact;
    return Easing.outCubic(saturate(this.sealPhase() / Math.max(0.02, c.sealSnap)));
  }

  /** 0..1 how far the beads have climbed the column. */
  private climb(): number {
    const c = settings.sanguinepact;
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.IMPACT) return Easing.outCubic(saturate(this.hold() / Math.max(0.02, c.climbTime)));
    return 1;
  }

  /** 0..1 how far the mist column has risen. */
  private rise(): number {
    const c = settings.sanguinepact;
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.IMPACT) return Easing.outQuad(saturate(this.hold() / Math.max(0.02, c.columnTime)));
    return 1;
  }

  /** The footprint the indicator measured out, metres. */
  private get radius(): number {
    return Math.max(0.05, settings.sanguinepact.zoneRadius);
  }

  /** The centre of the pact: the far end of the aimed line, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** Where the leash leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.sanguinepact;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.dripEmitter.reset();
    this.stained = false;
    this.seed = rand() * 100;
    this.sync(1);
  }

  /** Works the pool, the column, the beads and the three filament roles out from the live
   * settings. `fade` is 1 while the pact stands, falling to 0 as it goes out. */
  private sync(fade: number): void {
    const c = settings.sanguinepact;
    const g = settings.global;

    const zone = this.radius;
    const draw = this.draw();
    const climb = this.climb();
    const rise = this.rise();
    const seal = this.seal();

    this.centrePoint(_centre);

    // The pool draws itself on the travel clock, and at the end of the seal is pulled back into
    // the rim rather than dimmed.
    _pool.yaw = Math.atan2(this.direction.x, this.direction.z);
    _pool.height = c.poolHeight;
    _pool.radius = zone * c.poolScale;
    _pool.grow = draw;
    _pool.recede = Easing.inQuad(saturate((this.sealPhase() - c.sealHold) / Math.max(0.02, 1 - c.sealHold)));
    _pool.fade = fade;
    _pool.seed = this.seed;
    _pool.edge = c.poolEdge;
    _pool.ragged = c.poolRagged;
    _pool.raggedScale = c.poolRaggedScale;
    _pool.warp = c.poolWarp;
    _pool.relief = c.poolRelief;
    _pool.normalStep = c.poolNormalStep;
    _pool.ambient = c.poolAmbient;
    _pool.wrap = c.poolWrap;
    _pool.specular = c.poolSpecular;
    _pool.gloss = c.poolGloss;
    _pool.parallax = c.poolParallax;
    _pool.cell = c.poolCell;
    _pool.lift = c.poolLift;
    _pool.depth = c.poolDepth;
    _pool.thickness = c.poolThickness;
    _pool.detail = c.poolDetail;
    _pool.speed = c.poolSpeed;
    _pool.flow = c.poolFlow;
    _pool.windAngle = c.poolWindAngle;
    _pool.additive = false;
    _pool.emissive = c.poolEmissive;
    _pool.opacity = c.poolOpacity;
    _pool.depthFade = c.poolDepthFade;
    _pool.colorBase = c.colorPoolBase;
    _pool.colorEdge = c.colorPoolEdge;
    _pool.colorGlow = c.colorPoolGlow;
    _pool.colorDeep = c.colorPoolDeep;
    _pool.noiseStrength = g.noiseStrength;
    _pool.noiseFrequency = g.noiseFrequency;
    _pool.noiseSpeed = g.noiseSpeed;
    _pool.opacityScale = g.opacity;
    this.pool.setVisible(fade > 0.002 && _pool.grow > 0.002);
    this.pool.update(_pool);

    // The column grows with the rise, so the hull is never taller than the mist in it.
    const columnRadius = Math.max(0.05, zone * c.mistScale);
    this.column
      .place(_centre, this.direction)
      .setSize(columnRadius, Math.max(0.05, c.mistHeight * rise), columnRadius)
      .setFade(fade * rise)
      .sync(c, g);

    // The beads climb out of the pool as it draws, and go out with the fade.
    _bead.centre.copy(_centre);
    _bead.age = this.age;
    _bead.seed = this.seed;
    _bead.count = Math.max(0, Math.min(MAX_BEADS, Math.round(c.beadCount * g.particleCount)));
    _bead.climb = climb;
    _bead.seal = seal;
    _bead.reveal = Math.min(draw, fade);
    _bead.fade = fade;
    syncBeadOrbit(this.beads, _bead);
    this.beadGeometry.instanceCount = _bead.count;
    this.beads.mesh.visible = _bead.count > 0 && fade > 0.002;

    const threads = this.paths.role(ROLE_THREADS);
    const rim = this.paths.role(ROLE_RIM);
    const leash = this.paths.role(ROLE_LEASH);

    // Threads climb with the beads and are retired by the seal.
    threads.count = Math.round(c.threadCount * (1 - seal));
    _a.copy(_centre).setY(c.beadClimbBase);
    _b.copy(_a).setY(_a.y + c.threadPoleHeight);
    threads
      .orbit(_a, _b, zone * c.threadRadiusScale, c.threadArc, c.threadSpin, c.threadWobble, c.threadTilt, c.threadTiltSpread, c.threadRadiusJitter)
      .style(c.threadKink, c.threadWidthScale, c.threadDim * climb, 1)
      .ends(1, 1, 1, 1)
      .draw(2, 0.1, -1e4, 0);

    // Rim arcs don't exist until the seal lands. A flat filament keeps its kink low.
    rim.count = Math.round(c.rimArcs * seal);
    _a.copy(_centre).setY(c.rimHeight);
    _b.copy(_a).setY(_a.y + 1);
    rim
      .rim(_a, _b, zone * c.rimScale, c.rimSpan, c.rimSpeed, c.rimArcLift, c.rimArcJitter, c.rimArcHug, this.seed)
      .style(c.rimKink, c.rimWidthScale, c.rimDim, 0.3)
      .ends(1, 1, 1, 1)
      .draw(2, 0.08, c.rimHeight * 0.25, 0.6);

    // The leash exists only while the pact is being offered.
    const offering = this.phase === AbilityPhase.TRAVEL ? 1 : 0;
    leash.count = Math.round(c.leashCount * offering);
    this.handPoint(_hand);
    _a.copy(_centre).setY(c.poolHeight);
    leash
      .line(_hand, _a, c.leashSag, c.leashSpreadNear, c.leashSpread, c.leashSpreadCurve, c.leashTwist, c.leashTwistSpeed, c.leashConverge)
      .style(c.leashKink, c.leashWidthScale, c.leashDim, 0.6)
      .ends(0, 1, 0, 1)
      .draw(draw, 0.12, 0, 1.2);

    _look.width = c.threadWidth;
    _look.glowWidth = c.threadGlowWidth;
    _look.glowOpacity = c.threadGlowOpacity;
    _look.jitter = c.threadJitter;
    _look.jitterScale = c.threadJitterScale;
    _look.octaves = c.threadOctaves;
    _look.jitterFalloff = c.threadJitterFalloff;
    _look.crawl = c.threadCrawl;
    _look.pinch = c.threadPinch;
    _look.restrike = c.threadRestrike;
    _look.flicker = c.threadFlicker;
    _look.flickerSpeed = c.threadFlickerSpeed;
    _look.strandFlash = c.threadStrandFlash;
    _look.coreSharp = c.threadCoreSharp;
    _look.glowFalloff = c.threadGlowFalloff;
    _look.softFade = c.threadSoftFade;
    _look.opacity = c.threadOpacity;
    _look.glow = c.threadGlow;
    _look.colorCore = c.colorThreadCore;
    _look.colorInner = c.colorThreadInner;
    _look.colorOuter = c.colorThreadOuter;
    _look.colorHalo = c.colorThreadHalo;
    _look.randomness = g.randomness;
    _look.noiseStrength = g.noiseStrength;
    _look.noiseFrequency = g.noiseFrequency;
    _look.noiseSpeed = g.noiseSpeed;
    _look.opacityScale = g.opacity;
    _look.glowScale = g.glow;
    this.paths.sync(_look, fade, this.seed);
    this.live = _bead.count + this.paths.liveCount;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.drips.setGradient(getColor(c.colorDripA), getColor(c.colorDripB), getColor(c.colorDripC), getColor(c.colorDripD));
    this.drips.uniforms.uGravity.value.set(0, c.dripGravity, 0);
    this.drips.uniforms.uSizeScale.value = c.dripSize * g.particleSize * 7;
    this.drips.uniforms.uLifeScale.value = c.dripLifetime * 0.5 * g.particleLifetime;
    this.drips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.drips.uniforms.uOpacity.value = g.opacity;

    // The light stands a third of the way up the column.
    this.position.copy(_centre).setY(c.mistHeight * rise * 0.34 + c.poolHeight);
  }

  /** Motes lifted by the column and drips shed by the beads; `scale` thins them. */
  private pactFx(dt: number, scale: number): void {
    const c = settings.sanguinepact;
    const g = settings.global;
    const time = frame.uTime.value;
    const zone = this.radius;

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      // Off the pool's surface: the column carries them, it doesn't make them.
      _pos.copy(_centre).setY(c.poolHeight + 0.05);
      _emit.position = _pos;
      _emit.radius = zone * c.poolScale * 0.85;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.35;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.7;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    const dripCount = Math.round(this.dripEmitter.tick(dt, c.dripRate * scale) * g.particleCount);
    if (dripCount > 0) {
      // From the beads' mean orbit, at a height inside the climbing band.
      const angle = rand() * TAU;
      const orbit = zone * c.orbitScale;
      _pos.copy(_centre);
      _pos.x += Math.cos(angle) * orbit;
      _pos.z += Math.sin(angle) * orbit;
      _pos.y = c.beadClimbBase + c.beadClimbTop * rand() * this.climb();
      _emit.position = _pos;
      _emit.radius = c.beadSize * 3;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.dripSpeed;
      _emit.speedVariance = 0.6;
      _emit.spread = 0.5;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.6;
      _emit.life = c.dripLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.drips.emit(dripCount, _emit);
    }
  }

  onTravel(dt: number): void {
    this.sync(1);
    // The pool is still drawing itself, so it sheds little yet.
    this.pactFx(dt, this.draw() * 0.5);
  }

  /** The pact is offered here, not sealed: the leash lets go and the pool rings. */
  onImpact(): void {
    const c = settings.sanguinepact;
    const g = settings.global;
    this.centrePoint(_pos);
    this.ctx.decals.spawn(DecalType.RIPPLE, _pos, {
      radius: this.radius * c.poolScale * 1.1,
      life: 0.9,
      width: 0.08,
      intensity: 0.55,
      colorA: getColor(c.colorPoolEdge),
      colorB: getColor(c.colorPoolBase),
    });
    this.lightBoost = c.lightIntensity * 0.35 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // Full strength until `sealHold` of the seal phase has gone by, then out.
    const c = settings.sanguinepact;
    const phase = t <= 1 ? 0 : saturate(t - 1);
    const out = saturate((phase - c.sealHold) / Math.max(0.02, 1 - c.sealHold));
    const fade = 1 - Easing.inQuad(out);

    this.sync(fade);

    // The one-shot fires as the flattening completes, not on entry to the phase.
    if (!this.stained && this.seal() > 0.85) {
      this.stained = true;
      this.sealFx();
    }

    this.pactFx(dt, t <= 1 ? lerp(0.5, 1, this.climb()) : fade * 0.3);

    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  /** The snap: the rim arrives and the pact is sealed. */
  private sealFx(): void {
    const c = settings.sanguinepact;
    const g = settings.global;
    const time = frame.uTime.value;

    this.centrePoint(_pos);
    _pos.y = c.rimHeight;
    this.ctx.bursts.spawn(BurstMode.WATER, _pos, {
      radius: c.sealBurstSize * 0.25,
      endRadius: c.sealBurstSize * g.explosionIntensity,
      life: 0.55,
      intensity: c.sealBurstIntensity,
      opacity: 0.8,
      fresnel: 1.5,
      displace: 0.4,
      // Squashed hard: the seal is a ring closing in a plane.
      squash: 0.3,
      colorA: getColor(c.colorSealA),
      colorB: getColor(c.colorSealB),
      colorC: getColor(c.colorSealC),
    });

    this.centrePoint(_pos);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.sealShockRadius * g.explosionIntensity,
      life: 0.5,
      width: 0.06,
      intensity: 0.9,
      colorA: getColor(c.colorSealShockA),
      colorB: getColor(c.colorSealShockB),
    });

    this.ctx.decals.spawn(DecalType.FOAM, _pos, {
      radius: c.stainRadius,
      life: c.stainLife,
      intensity: c.stainIntensity,
      colorA: getColor(c.colorStainA),
      colorB: getColor(c.colorStainB),
      height: 0.013,
    });

    // Drips flung outward off the closing rim, and motes with them.
    _pos.y = c.rimHeight;
    _emit.position = _pos;
    _emit.radius = this.radius * c.rimScale;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dripSpeed * 3.2;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.7;
    _emit.life = c.dripLifetime * 1.4;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.drips.emit(Math.round(c.sealDrips * g.particleCount), _emit);

    _emit.speed = c.moteSpeed * 3.5;
    _emit.size = 0.08;
    _emit.life = c.moteLifetime;
    this.motes.emit(Math.round(c.sealMotes * g.particleCount), _emit);

    this.ctx.shake.add(c.sealShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.sealFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onDestroy(): void {
    this.live = 0;
    this.stained = false;
    this.pool.setVisible(false);
    this.pool.clearMarks();
    this.column.setFade(0);
    this.paths.clear();
    this.beads.mesh.visible = false;
    this.beadGeometry.instanceCount = 0;
  }

  dispose(): void {
    this.pool.dispose();
    this.column.dispose();
    this.paths.dispose();
    super.dispose();
  }
}
