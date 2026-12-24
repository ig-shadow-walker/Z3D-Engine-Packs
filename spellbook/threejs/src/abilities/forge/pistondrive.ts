// Pistondrive: two rails of pistons punch up through deck plates along the cast line, one after
// another, each on the same cam.
//
// A piston's height is read off a cam profile at its own phase: dwell low, rise, dwell high
// (ringing as it stops), fall. The profile also gives its heat, which bleeds off after each
// stroke. Nothing is integrated, so the line runs the same at any frame rate.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { BrushMode, HardAxis, HardMesh, HardShape, ShapeCache, blackbodyColor, createHardSurfaceMaterial, hardSurfaceParams, heatToKelvin, pistonShape, plateShape, type HardSurfaceMaterial } from "../../vfx/hard_surface";

const TAU = Math.PI * 2;
const MAX_PISTONS = 16;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _station = new THREE.Vector3();
const _crown = new THREE.Vector3();
const _dummy = new THREE.Object3D();
const _tint = new THREE.Color();
const _bb = new THREE.Color();
const _hard = hardSurfaceParams();
const _ground = groundFieldParams();
const _piston = pistonShape({ axis: HardAxis.Y });
const _deck = plateShape({ axis: HardAxis.Y });
/** What the cam gives at a phase: how far up the stroke, and how hot. */
const _cam = { lift: 0, heat: 0 };

export default class Pistondrive extends Ability {
  private cache!: ShapeCache;
  private metal!: HardSurfaceMaterial;
  private deckMetal!: HardSurfaceMaterial;
  private pistons!: HardMesh;
  /** The plates the pistons come up through. */
  private decks!: HardMesh;
  /** The holes in the floor under the plates. */
  private ports!: GroundField;
  private dust!: ParticleSystem;
  private chips!: ParticleSystem;
  private sparks!: ParticleSystem;
  private ventEmitter!: RateEmitter;
  /** Two rolls a piston: its port's strength, and its size. */
  private dice = new Float32Array(MAX_PISTONS * 2);
  private up = new Uint8Array(MAX_PISTONS);
  private ported = 0;
  private lastStrike = 0;
  private seed = 0;
  /** Where the cast is in its beats: how far down the line the pistons have armed, how hard
   *  they are driven, and the fade. */
  private b = { arm: 0, drive: 0, fade: 1 };

  createShaders(): void {
    const environment = this.ctx.environment;
    this.cache = new ShapeCache({ capacity: 4 });
    this.metal = createHardSurfaceMaterial({ environment });
    this.pistons = new HardMesh(this, this.cache.get(0, HardShape.PISTON, this.pistonShape()), this.metal, MAX_PISTONS);
    this.pistons.name = "Pistondrive:pistons";
    this.pistons.count = 0;
    this.pistons.receiveShadow = true;
    this.pistons.renderOrder = 2;

    this.deckMetal = createHardSurfaceMaterial({ environment });
    this.decks = new HardMesh(this, this.cache.get(1, HardShape.PLATE, this.deckShape()), this.deckMetal, MAX_PISTONS);
    this.decks.name = "Pistondrive:decks";
    this.decks.count = 0;
    this.decks.receiveShadow = true;
    this.decks.renderOrder = 2;

    this.ports = new GroundField(this.group, { mode: GroundMode.POCK, marks: MAX_PISTONS, additive: false, name: "Pistondrive:ports" });
    this.ports.setVisible(false);
  }

  createParticles(): void {
    const particles = this.ctx.particles;
    this.dust = particles.get("pistondrive.dust", {
      capacity: 1600,
      shape: ParticleShape.SMOKE,
      additive: false,
      curl: true,
      softFade: 1.0
    });
    this.dust.uniforms.uDrag.value = 2.0;
    this.dust.uniforms.uEndSize.value = 2.8;
    this.dust.uniforms.uSizeIn.value = 0.1;
    this.dust.uniforms.uFadeIn.value = 0.12;
    this.dust.uniforms.uFadeOut.value = 0.35;
    this.chips = particles.get("pistondrive.chips", {
      capacity: 1200,
      shape: ParticleShape.CHIP,
      additive: false,
      lit: true,
      softFade: 0.25
    });
    this.chips.uniforms.uDrag.value = 0.3;
    this.chips.uniforms.uEndSize.value = 0.75;
    this.chips.uniforms.uFadeOut.value = 0.6;
    this.sparks = particles.get("pistondrive.sparks", {
      capacity: 1400,
      shape: ParticleShape.STREAK,
      additive: true,
      stretch: true,
      softFade: 0.25
    });
    this.sparks.uniforms.uDrag.value = 1.3;
    this.sparks.uniforms.uEndSize.value = 0.2;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.02;
    this.sparks.uniforms.uFadeOut.value = 0.45;
    this.ventEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.pistons.count + this.decks.count;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.pistondrive.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.pistondrive.fadeTime);
  }

  lightShimmer(): number {
    const c = settings.pistondrive;
    const phase = this.age * c.lightPulseRate;
    return 1 - saturate(c.lightPulse) * (0.5 - 0.5 * Math.cos(TAU * phase));
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private pistonShape(): any {
    const c = settings.pistondrive;
    _piston.length = c.pistonLength;
    _piston.segments = Math.max(6, Math.round(c.pistonSegments));
    _piston.baseRadius = c.baseRadius;
    _piston.baseHeight = c.baseHeight;
    _piston.baseChamfer = c.baseChamfer;
    _piston.rodRadius = c.rodRadius;
    _piston.collarAt = c.collarAt;
    _piston.collarRadius = c.collarRadius;
    _piston.collarHeight = c.collarHeight;
    _piston.collarChamfer = c.collarChamfer;
    _piston.headAt = c.headAt;
    _piston.headRadius = c.headRadius;
    _piston.headChamfer = c.headChamfer;
    _piston.rings = Math.max(0, Math.round(c.rings));
    _piston.ringDepth = c.ringDepth;
    _piston.ringHeight = c.ringHeight;
    _piston.faceRecess = c.faceRecess;
    _piston.creaseAngle = c.pistonCrease;
    return _piston;
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private deckShape(): any {
    const c = settings.pistondrive;
    _deck.width = c.deckWidth;
    _deck.depth = c.deckDepth;
    _deck.thickness = c.deckThickness;
    _deck.corner = c.deckCorner;
    _deck.bevel = c.deckBevel;
    _deck.bolts = Math.max(0, Math.round(c.deckBolts));
    _deck.boltRadius = c.deckBoltRadius;
    _deck.boltInset = c.deckBoltInset;
    _deck.counterSink = c.deckSink;
    return _deck;
  }

  /** A cam's motion law over one flank, 0..1: cycloidal (no jerk at either end) blended towards
   *  parabolic by `hard`. */
  private camLaw(x: number, hard: number): number {
    const t = saturate(x);
    const cyc = t - Math.sin(TAU * t) / TAU;
    const par = t < 0.5 ? 2 * t * t : 1 - 2 * (1 - t) * (1 - t);
    return lerp(cyc, par, saturate(hard));
  }

  /** The cam at `phase` (turns): dwell low, rise, dwell high, fall. */
  private camSample(phase: number): { lift: number; heat: number } {
    const c = settings.pistondrive;
    const low = Math.max(0, c.camLow);
    const rise = Math.max(1e-4, c.camRise);
    const high = Math.max(0, c.camHigh);
    const fall = Math.max(1e-4, c.camFall);
    const total = low + rise + high + fall;
    let a = (phase - Math.floor(phase)) * total;
    const perUnit = 1 / (Math.max(Math.abs(c.camRate), 1e-3) * total);
    if (a < low) {
      _cam.lift = 0;
      const since = (a + fall + high) * perUnit;
      _cam.heat = Math.exp(-since * Math.max(c.heatBleed, 0.01));
      return _cam;
    }
    a -= low;
    if (a < rise) {
      const x = a / rise;
      _cam.lift = this.camLaw(x, c.camSnap);
      _cam.heat = _cam.lift;
      return _cam;
    }
    a -= rise;
    if (a < high) {
      const since = a * perUnit;
      _cam.lift =
        1 + c.camRing * Math.exp(-since * Math.max(c.camRingDecay, 0.01)) * Math.sin(TAU * c.camRingRate * since);
      _cam.heat = Math.exp(-since * Math.max(c.heatBleed, 0.01));
      return _cam;
    }
    a -= high;
    const x = a / fall;
    _cam.lift = 1 - this.camLaw(x, c.camDrop);
    const since = (a + high) * perUnit;
    _cam.heat = Math.exp(-since * Math.max(c.heatBleed, 0.01));
    return _cam;
  }

  private phaseOf(i: number): number {
    const c = settings.pistondrive;
    return c.camRate * this.age - i * c.camStagger + c.camPhase;
  }

  private count(): number {
    return Math.max(1, Math.min(MAX_PISTONS, Math.round(settings.pistondrive.pistonCount)));
  }

  private stationAt(i: number, count: number): number {
    return (i + 0.5) / Math.max(1, count);
  }

  private railOf(i: number): number {
    return i % 2 === 0 ? -1 : 1;
  }

  private stationPoint(i: number, count: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.pistondrive;
    this.pointAt(this.stationAt(i, count), out);
    out.addScaledVector(this.side, this.railOf(i) * c.railOffset);
    return out;
  }

  private heightOf(i: number): number {
    const c = settings.pistondrive;
    return Math.max(0.05, c.pistonHeight * (1 + this.dice[i * 2 + 1] * c.sizeJitter));
  }

  /** How far piston `i` has come into play, 0..1: the line arms from the caster outwards. */
  private armOf(i: number, count: number): number {
    const c = settings.pistondrive;
    const reach = this.b.arm;
    const s = this.stationAt(i, count);
    return saturate((reach - s) / Math.max(c.armFeather, 1e-3)) * this.b.drive;
  }

  private resolveBeats(t: number): void {
    const b = this.b;
    if (this.phase === AbilityPhase.TRAVEL) {
      b.arm = this.u;
      b.drive = 1;
      b.fade = 1;
      return;
    }
    if (t <= 1) {
      b.arm = 1;
      b.drive = 1;
      b.fade = 1;
      return;
    }
    const s = saturate(t - 1);
    b.arm = 1;
    b.drive = 1 - Easing.inCubic(s);
    b.fade = 1 - Easing.inQuad(s);
  }

  onSpawn(): void {
    this.ventEmitter.reset();
    this.ported = 0;
    this.lastStrike = 0;
    this.up.fill(0);
    this.seed = rand() * 100;
    for (let i = 0; i < MAX_PISTONS; i++) {
      this.dice[i * 2] = rand();
      this.dice[i * 2 + 1] = rand() * 2 - 1;
    }
    this.ports.clearMarks();
    this.ports.setVisible(true);
    this.pistons.visible = true;
    this.decks.visible = true;
    this.resolveBeats(0);
    this.sync(0);
    this.seatFx();
  }

  private sync(dt: number): void {
    const c = settings.pistondrive;
    const count = this.count();
    const pistonGeometry = this.cache.get(0, HardShape.PISTON, this.pistonShape());
    if (this.pistons.geometry !== pistonGeometry) this.pistons.geometry = pistonGeometry;
    const deckGeometry = this.cache.get(1, HardShape.PLATE, this.deckShape());
    if (this.decks.geometry !== deckGeometry) this.decks.geometry = deckGeometry;
    this.pistons.castShadow = c.pistonShadow === true;
    this.decks.castShadow = c.pistonShadow === true;
    const yaw = Math.atan2(this.direction.x, this.direction.z) + c.pistonYaw;
    const strikeAt = clamp(c.strikeAt, 0.02, 0.98);
    let live = 0;
    let deckLive = 0;
    let load = 0;
    for (let i = 0; i < count; i++) {
      const arm = this.armOf(i, count);
      const height = this.heightOf(i);
      this.stationPoint(i, count, _station);
      if (arm > 0.001) {
        const size = Math.max(0.02, c.deckSize);
        const seat = -c.deckLift;
        _dummy.position.set(_station.x, lerp(seat - size * c.deckThickness, seat, arm), _station.z);
        _dummy.rotation.set(0, yaw, 0);
        _dummy.scale.setScalar(size);
        _dummy.updateMatrix();
        this.decks.setMatrixAt(deckLive++, _dummy.matrix);
      }
      if (arm <= 0.001) {
        this.up[i] = 0;
        continue;
      }
      const cam = this.camSample(this.phaseOf(i));
      const lift = cam.lift * arm;
      load += Math.max(0, cam.heat) * arm;
      _dummy.position.set(_station.x, -height + c.stroke * lift, _station.z);
      _dummy.rotation.set(0, yaw, this.railOf(i) * c.pistonSplay);
      _dummy.scale.setScalar(height);
      _dummy.updateMatrix();
      this.pistons.setMatrixAt(live, _dummy.matrix);
      this.pistons.setHeatAt(live, c.pistonHeatDrive * saturate(cam.heat) * arm);
      live++;
      if (i >= this.ported) this.postPort(i, count);
      const up = cam.lift >= strikeAt ? 1 : 0;
      if (up && !this.up[i]) {
        this.lastStrike = i;
        this.strikeFx(i, _station, height, lift);
      }
      this.up[i] = up;
    }
    this.pistons.count = live;
    this.decks.count = deckLive;
    this.syncMaterials();
    this.pistons.update();
    this.decks.update();
    this.syncPorts();
    this.syncParticles();
    this.ventFx(dt, count, load);
    this.crownOf(Math.min(this.lastStrike, count - 1), count, this.position);
  }

  private crownOf(i: number, count: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.pistondrive;
    const index = Math.max(0, i);
    this.stationPoint(index, count, out);
    const cam = this.camSample(this.phaseOf(index));
    out.y = Math.max(0, c.stroke * cam.lift * this.armOf(index, count));
    return out;
  }

  private syncMaterials(): void {
    const c = settings.pistondrive;
    const g = settings.global;
    const p = _hard;
    p.colorMetal = c.colorMetal;
    p.colorDeep = c.colorDeep;
    p.colorScale = c.colorScale;
    p.colorPolish = c.colorPolish;
    p.colorSpec = c.colorSpec;
    p.roughness = c.steelRough;
    p.metalness = c.steelMetalness;
    p.envIntensity = c.steelEnv;
    p.brush = BrushMode.CIRCUMFERENTIAL;
    p.brushAxisX = 0;
    p.brushAxisY = 1;
    p.brushAxisZ = 0;
    p.anisotropy = c.brushAniso;
    p.specular = c.brushSpecular;
    p.grain = c.brushGrain;
    p.grainScale = c.brushGrainScale;
    p.grainStretch = c.brushGrainStretch;
    p.scale = c.millScale;
    p.scaleScale = c.millScalePatch;
    p.scaleSharp = c.millScaleSharp;
    p.pit = c.steelPit;
    p.pitScale = c.steelPitScale;
    p.wear = c.steelWear;
    p.wearGrain = c.steelWearGrain;
    p.heat = c.pistonHeatIdle;
    p.heatCold = c.heatCold;
    p.heatHot = c.heatHot;
    p.heatRef = c.heatRef;
    p.heatExponent = c.heatExponent;
    p.heatGlow = c.heatGlow;
    p.heatTint = c.heatTint;
    p.heatEdge = c.heatEdge;
    p.glow = g.glow;
    p.shaderIntensity = g.shaderIntensity;
    p.noiseFrequency = g.noiseFrequency;
    this.metal.userData.sync(p);
    p.colorMetal = c.colorDeckMetal;
    p.colorDeep = c.colorDeckDeep;
    p.colorScale = c.colorDeckScale;
    p.colorPolish = c.colorDeckPolish;
    p.colorSpec = c.colorDeckSpec;
    p.roughness = c.deckRough;
    p.metalness = c.deckMetalness;
    p.scale = c.deckScale;
    p.pit = c.deckPit;
    p.brush = BrushMode.LINEAR;
    p.brushAxisX = 0;
    p.brushAxisY = 0;
    p.brushAxisZ = 1;
    p.heat = c.deckHeat;
    this.deckMetal.userData.sync(p);
  }

  private syncPorts(): void {
    const c = settings.pistondrive;
    const g = settings.global;
    const p = _ground;
    this.pointAt(0.5, _crown);
    p.centre = _crown;
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.portHeight;
    p.radius = Math.max(0.5, this.length * 0.5);
    p.length = this.length;
    p.grow = 1;
    p.recede = 0;
    p.fade = this.b.fade;
    p.seed = this.seed;
    p.edge = c.portEdge;
    p.ragged = 0;
    p.warp = 0;
    p.relief = c.portRelief;
    p.normalStep = c.portNormalStep;
    p.ambient = c.portAmbient;
    p.wrap = c.portWrap;
    p.specular = c.portSpecular;
    p.gloss = c.portGloss;
    p.parallax = c.portParallax;
    p.depth = c.portDepth;
    p.lift = c.portLift;
    p.thickness = c.portRim;
    p.detail = c.portGrain;
    p.speed = c.portDig;
    p.markLife = c.portLife;
    p.markRadius = c.portRadius;
    p.additive = false;
    p.emissive = c.portEmissive * g.glow;
    p.opacity = c.portOpacity;
    p.depthFade = c.portDepthFade;
    p.colorBase = c.colorPortBase;
    p.colorEdge = c.colorPortEdge;
    p.colorGlow = c.colorPortGlow;
    p.colorDeep = c.colorPortDeep;
    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
    this.ports.update(p);
  }

  /** Opens piston `i`'s port in the floor, once, as it arms. */
  private postPort(i: number, count: number): void {
    const c = settings.pistondrive;
    const radius = Math.max(0.5, this.length * 0.5);
    const z = (this.stationAt(i, count) - 0.5) * this.length;
    const x = this.railOf(i) * c.railOffset;
    this.ports.mark(x / radius, z / radius, frame.uTime.value, 0.6 + 0.4 * this.dice[i * 2]);
    this.ported = i + 1;
  }

  private syncParticles(): void {
    const c = settings.pistondrive;
    const g = settings.global;
    this.dust.setGradient(
      getColor(c.colorDustA),
      getColor(c.colorDustB),
      getColor(c.colorDustC),
      getColor(c.colorDustD)
    );
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = 0.3 * g.turbulence;
    this.chips.setGradient(
      getColor(c.colorChipA),
      getColor(c.colorChipB),
      getColor(c.colorChipC),
      getColor(c.colorChipD)
    );
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = c.chipLifetime * 0.5 * g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;
    this.sparks.setGradient(
      getColor(c.colorSparkA),
      getColor(c.colorSparkB),
      getColor(c.colorSparkC),
      getColor(c.colorSparkD)
    );
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.sparkGlow * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
  }

  /** The colour steel throws sparks at `sparkHeat`, tempered towards white. */
  private sparkTint(): THREE.Color {
    const c = settings.pistondrive;
    const kelvin = heatToKelvin(c.sparkHeat, c);
    _tint.setRGB(1, 1, 1).lerp(blackbodyColor(kelvin, _bb), saturate(c.sparkTemper));
    return _tint;
  }

  /** A piston reaches the top of its stroke. */
  private strikeFx(i: number, point: THREE.Vector3, height: number, lift: number): void {
    const c = settings.pistondrive;
    const g = settings.global;
    const time = frame.uTime.value;
    const rim = Math.max(0.05, c.deckSize * 0.5);
    _pos.copy(point);
    _pos.y = 0.06;
    const dustCount = Math.round(c.strikeDust * g.particleCount);
    if (dustCount > 0) {
      _emit.position = _pos;
      _emit.radius = rim;
      _emit.anchor = null;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }
    const chipCount = Math.round(c.strikeChips * g.particleCount);
    if (chipCount > 0) {
      _emit.position = _pos;
      _emit.radius = rim * 0.8;
      _emit.anchor = null;
      _emit.direction = _dir
        .copy(this.side)
        .multiplyScalar(this.railOf(i) * 0.75)
        .setY(0.9)
        .normalize();
      _emit.speed = c.chipSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.8;
      _emit.inherit = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.7;
      _emit.life = c.chipLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = c.chipSpin;
      _emit.tint = null;
      _emit.time = time;
      this.chips.emit(chipCount, _emit);
    }
    const sparkCount = Math.round(c.strikeSparks * g.particleCount);
    if (sparkCount > 0) {
      _emit.position = _pos;
      _emit.radius = rim * 0.6;
      _emit.anchor = null;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.35).setY(0.2).normalize();
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.size = 0.13;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = this.sparkTint();
      _emit.time = time;
      this.sparks.emit(sparkCount, _emit);
    }
    this.ctx.shake.add(c.strikeShake * saturate(lift) * (height / Math.max(0.05, c.pistonHeight)) * g.explosionIntensity * g.cameraShake);
    if (c.strikeFlash > 0) {
      this.ctx.flash.trigger(getColor(c.colorFlash), c.strikeFlash * g.explosionIntensity);
    }
    this.lightBoost = c.lightIntensity * 0.45 * g.explosionIntensity;
  }

  /** Dust venting off a random station, by how hot the line is running. */
  private ventFx(dt: number, count: number, load: number): void {
    if (dt <= 0) return;
    const c = settings.pistondrive;
    const g = settings.global;
    const share = load / Math.max(1, count);
    const n = Math.round(this.ventEmitter.tick(dt, c.ventRate * share) * g.particleCount);
    if (n <= 0) return;
    const i = Math.min(count - 1, Math.floor(rand() * count));
    this.stationPoint(i, count, _pos);
    _pos.y = 0.08;
    _emit.position = _pos;
    _emit.radius = Math.max(0.05, c.deckSize * 0.6);
    _emit.anchor = null;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed * 0.5;
    _emit.speedVariance = 0.6;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.size = 0.5;
    _emit.sizeVariance = 0.5;
    _emit.life = c.dustLifetime;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.3;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.dust.emit(n, _emit);
  }

  /** The cast seats the line at the caster's end. */
  private seatFx(): void {
    const c = settings.pistondrive;
    const g = settings.global;
    this.pointAt(0, _pos);
    _pos.y = 0.1;
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.seatSize * 0.2,
      endRadius: c.seatSize * g.explosionIntensity,
      life: 0.45,
      intensity: c.seatIntensity,
      opacity: 0.85,
      fresnel: 1.7,
      displace: 0.5,
      squash: 0.55,
      colorA: getColor(c.colorSeatA),
      colorB: getColor(c.colorSeatB),
      colorC: getColor(c.colorSeatC)
    });
    this.ctx.shake.add(c.castShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.6 * g.explosionIntensity;
  }

  onTravel(dt: number): void {
    this.resolveBeats(0);
    this.sync(dt);
    this.ctx.shake.rumble(settings.pistondrive.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    this.resolveBeats(0);
    this.sync(0);
  }

  onFade(dt: number, t: number): void {
    this.resolveBeats(t);
    this.sync(dt);
    if (t <= 1) {
      this.ctx.shake.rumble(settings.pistondrive.rumble * settings.global.cameraShake, dt);
    }
  }

  onDestroy(): void {
    this.pistons.count = 0;
    this.decks.count = 0;
    this.pistons.visible = false;
    this.decks.visible = false;
    this.pistons.update();
    this.decks.update();
    this.ports.clearMarks();
    this.ports.setVisible(false);
    this.up.fill(0);
    this.ported = 0;
    this.lastStrike = 0;
  }

  dispose(): void {
    this.cache.dispose();
    this.metal.dispose();
    this.deckMetal.dispose();
    this.pistons.dispose();
    this.decks.dispose();
    this.ports.dispose();
    super.dispose();
  }
}
