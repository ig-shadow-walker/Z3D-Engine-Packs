// Gearlock: a train of meshing gears rises out of the floor at the far end of the cast line,
// spins up grinding sparks and swarf where the teeth meet, then seizes.
//
// The gears are hard-surface bodies in three tooth counts, one mesh a count. The train's clock
// is worked out in closed form from the cast's age, so the gears turn the same whatever the
// frame rate: spinning up after they land, and ringing to a stop once they lock.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { GearTrain, GrindContact, HardAxis, HardMesh, HardShape, ShapeCache, createHardSurfaceMaterial, gearPitchFraction, gearShape, gearTrainParams, grindParams, hardSurfaceParams, syncHardSurfaceMaterial, type HardSurfaceMaterial } from "../../vfx/hard_surface";

const MAX_GEARS = 12;
/** One mesh for each tooth count. */
const SLOTS = 3;

const _up = new THREE.Vector3(0, 1, 0);
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _bedCentre = new THREE.Vector3();
const _contact = new THREE.Vector3();
const _hubA = new THREE.Vector3();
const _hubB = new THREE.Vector3();
const _tangent = new THREE.Vector3();
const _velA = new THREE.Vector3();
const _velB = new THREE.Vector3();
const _slide = new THREE.Vector3();
const _dummy = new THREE.Object3D();
const _teeth = [11, 17, 26];
const _slideSpeed = new Float64Array(MAX_GEARS);
const _slotCount = new Int32Array(SLOTS);
const _shape = gearShape();

export default class Gearlock extends Ability {
  private metal!: HardSurfaceMaterial;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private look!: any;
  private cache!: ShapeCache;
  private pitchFraction = new Float64Array(SLOTS);
  private slotTeeth = new Int32Array(SLOTS);
  private train!: GearTrain;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private trainParams!: any;
  private grind!: GrindContact;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private grindParams!: any;
  private meshes: HardMesh[] = [];
  /** The plate the gears stand in. */
  private bed!: GroundField;
  private bedParams = groundFieldParams();
  private sparks!: ParticleSystem;
  private swarf!: ParticleSystem;
  private dust!: ParticleSystem;
  private sparkEmitter!: RateEmitter;
  private swarfEmitter!: RateEmitter;
  private dustEmitter!: RateEmitter;
  /** Rolled per cast. */
  private seed = 0;
  private landed = false;
  private landAge = 0;
  private locked = false;
  private lockAge = 0;
  private live = 0;
  /** How much of its full rate the train turns at, 0..1. */
  private rateScale = 0;
  private handed = -1;
  /** Moves the train so its middle is the zone's. */
  private offX = 0;
  private offZ = 0;
  private fade = 1;

  createShaders(): void {
    this.metal = createHardSurfaceMaterial({ environment: this.ctx.environment });
    this.look = hardSurfaceParams();

    this.cache = new ShapeCache({ capacity: SLOTS });
    this.train = new GearTrain({ capacity: MAX_GEARS });
    this.trainParams = gearTrainParams();
    this.grind = new GrindContact();
    this.grindParams = grindParams();

    for (let slot = 0; slot < SLOTS; slot++) {
      _shape.teeth = 10 + slot * 6;
      const geometry = this.cache.get(slot, HardShape.GEAR, _shape);
      const mesh = new HardMesh(this, geometry, this.metal, MAX_GEARS);
      mesh.castShadow = true;
      mesh.receiveShadow = true;
      mesh.renderOrder = 2;
      mesh.count = 0;
      mesh.visible = false;
      mesh.name = `Gearlock:gears${slot}`;
      this.meshes.push(mesh);
      this.pitchFraction[slot] = gearPitchFraction(_shape);
      this.slotTeeth[slot] = _shape.teeth;
    }

    this.bed = new GroundField(this.group, { mode: GroundMode.LATTICE, name: "Gearlock:bed" });
    this.bed.setVisible(false);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.sparks = particles.get("gearlock.sparks", { capacity: 2600, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.3;
    this.sparks.uniforms.uEndSize.value = 0.22;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.5;

    this.swarf = particles.get("gearlock.swarf", { capacity: 900, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.swarf.uniforms.uDrag.value = 0.3;
    this.swarf.uniforms.uEndSize.value = 0.75;
    this.swarf.uniforms.uFadeOut.value = 0.7;

    this.dust = particles.get("gearlock.dust", { capacity: 1100, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.dust.uniforms.uDrag.value = 1.9;
    this.dust.uniforms.uEndSize.value = 2.6;
    this.dust.uniforms.uSizeIn.value = 0.12;
    this.dust.uniforms.uFadeIn.value = 0.18;
    this.dust.uniforms.uFadeOut.value = 0.32;

    this.sparkEmitter = new RateEmitter();
    this.swarfEmitter = new RateEmitter();
    this.dustEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.gearlock.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.gearlock.fadeTime);
  }

  lightShimmer(): number {
    return 0.92 + 0.08 * Math.sin(this.age * 5.1);
  }

  /** The train's clock, in seconds of full-rate turning: it spins up after landing, and once
   *  locked it runs down and rings. */
  private resolveClock(): number {
    const c = settings.gearlock;
    if (!this.landed) {
      this.rateScale = 0;
      return 0;
    }
    const up = Math.max(0.01, c.spinUp);
    const t = Math.max(0, this.age - this.landAge);
    if (!this.locked) {
      const ramp = Math.exp(-t / up);
      this.rateScale = 1 - ramp;
      return t - up * (1 - ramp);
    }
    const runFor = Math.max(0, this.lockAge - this.landAge);
    const since = Math.max(0, this.age - this.lockAge);
    const seize = Math.max(0.01, c.seizeTime);
    const rateAtLock = 1 - Math.exp(-runFor / up);
    const decay = Math.exp(-since / seize);
    const ring = Math.exp(-since / Math.max(0.01, c.shudderDecay));
    const omega = Math.PI * 2 * Math.max(0.01, c.shudderRate);
    this.rateScale = rateAtLock * decay;
    return runFor - up * (1 - Math.exp(-runFor / up)) + rateAtLock * seize * (1 - decay) + c.shudder * ring * Math.sin(omega * since);
  }

  /** How far gear `index` has risen out of the floor, 0..1. */
  private emergenceOf(index: number): number {
    if (!this.landed) return 0;
    const c = settings.gearlock;
    const t = this.age - this.landAge - index * c.riseStagger;
    return Easing.outCubic(saturate(t / Math.max(0.01, c.riseTime)));
  }

  /** How far the seized train has sunk back, 0..1. */
  private sink(): number {
    if (!this.locked) return 0;
    const c = settings.gearlock;
    const after = this.age - this.lockAge - c.seizeTime;
    const span = Math.max(0.05, c.fadeTime - c.seizeTime);
    return Easing.inCubic(saturate(after / span));
  }

  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out);
  }

  private solveTrain(): void {
    const c = settings.gearlock;
    const p = this.trainParams;
    _teeth[0] = Math.max(4, Math.round(c.teethA));
    _teeth[1] = Math.max(4, Math.round(c.teethB));
    _teeth[2] = Math.max(4, Math.round(c.teethC));

    this.centrePoint(_centre);
    p.origin = _centre;
    p.direction = this.direction;
    p.side = this.side;
    p.module = Math.max(1e-3, c.moduleFrac * Math.max(0.2, c.zoneRadius));
    p.addendum = c.addendum;
    p.teeth = _teeth;
    p.spin = c.spin;
    p.time = this.resolveClock();
    p.phase = c.phase;
    p.bearingSpread = c.bearingSpread;
    p.bearingBias = c.bearingBias;
    p.lift = c.lift;
    p.reverse = false;

    this.train.plant(c.gearCount, this.seed);
    this.train.solve(p);

    // The train is laid out from its first gear: move it so its middle is the zone's.
    const count = this.train.count;
    let sumX = 0;
    let sumZ = 0;
    for (let i = 0; i < count; i++) {
      this.train.positionOf(i, p, _pos);
      sumX += _pos.x;
      sumZ += _pos.z;
    }
    if (count > 0) {
      this.offX = _centre.x - sumX / count;
      this.offZ = _centre.z - sumZ / count;
    } else {
      this.offX = 0;
      this.offZ = 0;
    }
    this.handed = Math.sign(this.direction.z * this.side.x - this.direction.x * this.side.z) || -1;
  }

  private hubOf(index: number, out: THREE.Vector3): THREE.Vector3 {
    this.train.positionOf(index, this.trainParams, out);
    out.x += this.offX;
    out.z += this.offZ;
    return out;
  }

  private syncGears(): void {
    const c = settings.gearlock;

    _shape.pressureAngle = c.pressureAngle;
    _shape.addendum = c.addendum;
    _shape.dedendum = c.dedendum;
    _shape.backlash = c.backlash;
    _shape.rootFillet = c.rootFillet;
    _shape.flankSteps = Math.round(c.flankSteps);
    _shape.tipSteps = Math.round(c.tipSteps);
    _shape.rootSteps = Math.round(c.rootSteps);
    _shape.thickness = c.thickness;
    _shape.chamfer = c.chamfer;
    _shape.bore = c.bore;
    _shape.boreSegments = Math.round(c.boreSegments);
    _shape.boreChamfer = c.boreChamfer;
    _shape.lightenHoles = Math.round(c.lightenHoles);
    _shape.lightenRadius = c.lightenRadius;
    _shape.lightenRing = c.lightenRing;
    _shape.lightenSegments = Math.round(c.lightenSegments);
    _shape.creaseAngle = c.creaseAngle;
    _shape.axis = HardAxis.Y;

    // A slot's body is cut again only when a number it is made from changes.
    for (let slot = 0; slot < SLOTS; slot++) {
      _shape.teeth = _teeth[slot];
      const geometry = this.cache.get(slot, HardShape.GEAR, _shape);
      if (this.cache.changed || this.meshes[slot].geometry !== geometry) {
        this.meshes[slot].geometry = geometry;
        this.pitchFraction[slot] = gearPitchFraction(_shape);
        this.slotTeeth[slot] = _shape.teeth;
      }
    }

    const count = this.train.count;
    const sink = this.sink();
    const since = this.locked ? this.age - this.lockAge : 0;
    const seizeHeat = this.locked ? c.seizeHeat * Math.exp(-since / Math.max(0.01, c.seizeHeatDecay)) : 0;

    for (let slot = 0; slot < SLOTS; slot++) _slotCount[slot] = 0;
    for (let i = 0; i < count; i++) {
      const teeth = this.train.teethOf(i);
      let slot = 0;
      for (let s = 0; s < SLOTS; s++) {
        if (this.slotTeeth[s] === teeth) {
          slot = s;
          break;
        }
      }
      const at = _slotCount[slot];
      if (at >= MAX_GEARS) continue;

      const diameter = this.train.scaleOf(i, this.pitchFraction[slot]);
      const emerge = this.emergenceOf(i);
      // Buried by its own thickness, then lifted clear; sunk again as it goes.
      const buried = diameter * c.thickness + c.riseDepth;
      this.hubOf(i, _pos);
      _pos.y = c.lift + lerp(-buried, 0, emerge) - sink * (buried + c.lift);
      _dummy.position.copy(_pos);
      _dummy.rotation.set(0, this.train.yawOf(i), 0);
      _dummy.scale.setScalar(diameter);
      _dummy.updateMatrix();
      this.meshes[slot].setMatrixAt(at, _dummy.matrix);

      // Its rim speed heats it, and the seizure flashes every gear at once.
      const rim = Math.abs(this.train.rateOf(i) * this.rateScale) * diameter * 0.5;
      const heat = (c.heatGain * saturate(rim / Math.max(0.05, c.heatSpeed)) + seizeHeat) * emerge;
      this.meshes[slot].setHeatAt(at, saturate(heat));
      _slotCount[slot]++;
    }

    this.live = 0;
    for (let slot = 0; slot < SLOTS; slot++) {
      const mesh = this.meshes[slot];
      mesh.count = _slotCount[slot];
      mesh.visible = _slotCount[slot] > 0;
      mesh.update();
      this.live += _slotCount[slot];
    }
  }

  private syncMetal(): void {
    const c = settings.gearlock;
    const g = settings.global;
    const p = this.look;
    p.colorMetal = c.colorMetal;
    p.colorDeep = c.colorDeep;
    p.colorScale = c.colorScale;
    p.colorPolish = c.colorPolish;
    p.colorSpec = c.colorSpec;
    p.roughness = c.roughness;
    p.metalness = c.metalness;
    p.envIntensity = c.envIntensity;
    p.brush = Math.round(clamp(c.brush, 0, 2));
    p.brushAxisX = 0;
    p.brushAxisY = 1;
    p.brushAxisZ = 0;
    p.anisotropy = c.anisotropy;
    p.specular = c.specular;
    p.grain = c.grain;
    p.grainScale = c.grainScale;
    p.grainStretch = c.grainStretch;
    p.scale = c.scale;
    p.scaleScale = c.scaleScale;
    p.scaleSharp = c.scaleSharp;
    p.pit = c.pit;
    p.pitScale = c.pitScale;
    p.wear = c.wear;
    p.wearGrain = c.wearGrain;
    // Each gear carries its own heat.
    p.heat = 0;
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
    syncHardSurfaceMaterial(this.metal, p);
  }

  private syncBed(grow: number, fade: number): void {
    const c = settings.gearlock;
    const g = settings.global;
    const p = this.bedParams;
    p.centre = this.centrePoint(_bedCentre);
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = 0.015;
    p.radius = Math.max(0.2, c.zoneRadius);
    p.grow = grow;
    p.fade = fade;
    p.seed = this.seed;

    p.edge = c.fieldEdge;
    p.ragged = c.fieldRagged;
    p.raggedScale = c.fieldRaggedScale;
    p.warp = c.fieldWarp;
    p.relief = c.fieldRelief;

    p.cell = c.fieldCell;
    p.cellJitter = c.fieldCellJitter;
    p.seam = c.fieldSeam;
    p.thickness = c.fieldThickness;
    p.lift = c.fieldLift;
    p.depth = c.fieldDepth;
    p.sharp = c.fieldSharp;
    p.detail = c.fieldDetail;
    p.speed = c.fieldSpeed;
    p.parallax = c.fieldParallax;

    p.opacity = c.fieldOpacity;
    p.emissive = c.fieldEmissive;
    p.colorBase = c.colorFieldBase;
    p.colorEdge = c.colorFieldEdge;
    p.colorGlow = c.colorFieldGlow;
    p.colorDeep = c.colorFieldDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;

    this.bed.setVisible(fade > 0.001);
    this.bed.update(p);
  }

  /** Where gears `index - 1` and `index` mesh (`_contact`), and how fast their rims slide past
   *  each other there (`_slide`): returns that speed. */
  private contactSolve(index: number): number {
    const c = settings.gearlock;
    const p = this.trainParams;
    this.hubOf(index - 1, _hubA);
    this.hubOf(index, _hubB);
    this.train.contactOf(index, p, _contact);
    _contact.x += this.offX;
    _contact.z += this.offZ;

    _dir.copy(_hubB).sub(_hubA).setY(0);
    if (_dir.lengthSq() < 1e-10) _dir.copy(this.direction);
    _dir.normalize();
    _tangent.set(_dir.z, 0, -_dir.x);
    // The teeth meet a little off the line of centres.
    _contact.addScaledVector(_tangent, c.slideOffset);

    const rateA = this.handed * this.train.rateOf(index - 1) * this.rateScale;
    const rateB = this.handed * this.train.rateOf(index) * this.rateScale;
    GrindContact.rimVelocity(_velA, _up, rateA, _contact, _hubA);
    GrindContact.rimVelocity(_velB, _up, rateB, _contact, _hubB);
    _slide.copy(_velA).sub(_velB);
    return _slide.length();
  }

  /** Sparks and swarf off every meshing pair, by how fast it slides. */
  private grindFx(dt: number, scale: number): void {
    const c = settings.gearlock;
    const g = settings.global;
    const count = this.train.count;
    if (count < 2) return;

    const reference = Math.max(0.05, c.slideRef);
    let duty = 0;
    for (let i = 1; i < count; i++) {
      _slideSpeed[i] = this.contactSolve(i) * Math.min(this.emergenceOf(i - 1), this.emergenceOf(i));
      duty += saturate(_slideSpeed[i] / reference);
    }
    const contacts = count - 1;
    duty /= contacts;
    if (duty <= 1e-4) return;

    const time = frame.uTime.value;
    const jets = Math.max(1, Math.round(c.grindJets));
    const sparkTotal = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * duty * scale) * g.particleCount);
    const swarfTotal = Math.round(this.swarfEmitter.tick(dt, c.swarfRate * duty * scale) * g.particleCount);

    const gp = this.grindParams;
    gp.lift = c.grindLift;
    gp.bounce = c.grindBounce;
    gp.rise = c.grindRise;
    gp.speedGain = c.grindSpeedGain;
    gp.speedFloor = c.grindSpeedFloor;
    gp.speedCeiling = c.grindSpeedCeiling;
    gp.fan = c.grindFan;
    gp.swing = c.grindSwing;
    gp.graze = c.grindGraze;
    gp.jets = jets;
    gp.spread = c.grindSpread;
    gp.speedVariance = c.grindVariance;
    gp.drift = c.grindDrift;

    for (let i = 1; i < count; i++) {
      const share = saturate(_slideSpeed[i] / reference);
      if (share <= 1e-4) continue;
      const perContact = Math.round((sparkTotal * share) / Math.max(1e-4, duty * contacts));
      if (perContact <= 0 && swarfTotal <= 0) continue;

      this.contactSolve(i);
      this.grind.solve(_contact, _up, _slide, gp);

      if (perContact > 0) {
        const perJet = Math.max(1, Math.round(perContact / jets));
        for (let j = 0; j < jets; j++) {
          this.grind.jet(j, _emit);
          _emit.radius = 0.05;
          _emit.anchor = null;
          _emit.size = 0.16;
          _emit.sizeVariance = 0.7;
          _emit.life = c.sparkLifetime;
          _emit.lifeVariance = 0.5;
          _emit.spin = 0;
          _emit.tint = null;
          _emit.time = time;
          this.sparks.emit(perJet, _emit);
        }
      }

      const swarfHere = Math.round((swarfTotal * share) / Math.max(1e-4, duty * contacts));
      if (swarfHere > 0) {
        _emit.position = _contact;
        _emit.radius = 0.09;
        _emit.direction = _dir.copy(_slide).normalize().multiplyScalar(0.6).setY(0.5).normalize();
        _emit.speed = c.swarfSpeed;
        _emit.speedVariance = 0.7;
        _emit.spread = 0.7;
        _emit.inherit = null;
        _emit.anchor = null;
        _emit.size = 0.1;
        _emit.sizeVariance = 0.7;
        _emit.life = c.swarfLifetime;
        _emit.lifeVariance = 0.5;
        _emit.spin = 9;
        _emit.tint = null;
        _emit.time = time;
        this.swarf.emit(swarfHere, _emit);
      }
    }
  }

  /** Dust where a gear is breaking through the floor. */
  private dustFx(dt: number): void {
    const c = settings.gearlock;
    const g = settings.global;
    const count = this.train.count;
    let breaking = 0;
    for (let i = 0; i < count; i++) {
      const e = this.emergenceOf(i);
      if (e > 0.001 && e < 0.999) breaking++;
    }
    if (breaking === 0) return;

    const total = Math.round(this.dustEmitter.tick(dt, c.dustRate * breaking) * g.particleCount);
    if (total <= 0) return;
    const per = Math.max(1, Math.round(total / breaking));
    const time = frame.uTime.value;

    for (let i = 0; i < count; i++) {
      const e = this.emergenceOf(i);
      if (e <= 0.001 || e >= 0.999) continue;
      this.hubOf(i, _pos);
      _pos.y = 0.08;
      _emit.position = _pos;
      _emit.radius = this.train.tipRadiusOf(i) * 1.1;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(per, _emit);
    }
  }

  private syncParticles(): void {
    const c = settings.gearlock;
    const g = settings.global;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.heatGlow * 0.5 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
    this.sparks.uniforms.uTurbulence.value = 0.2 * g.turbulence;

    this.swarf.setGradient(getColor(c.colorSwarfA), getColor(c.colorSwarfB), getColor(c.colorSwarfC), getColor(c.colorSwarfD));
    this.swarf.uniforms.uGravity.value.set(0, c.swarfGravity, 0);
    this.swarf.uniforms.uSizeScale.value = c.swarfSize * g.particleSize * 7;
    this.swarf.uniforms.uLifeScale.value = c.swarfLifetime * 0.5 * g.particleLifetime;
    this.swarf.uniforms.uSpeedScale.value = g.particleSpeed;
    this.swarf.uniforms.uOpacity.value = g.opacity;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;
  }

  onSpawn(): void {
    this.sparkEmitter.reset();
    this.swarfEmitter.reset();
    this.dustEmitter.reset();
    this.seed = rand() * 100;
    this.landed = false;
    this.landAge = 0;
    this.locked = false;
    this.lockAge = 0;
    this.fade = 1;
    this.live = 0;
    this.solveTrain();
    this.syncMetal();
    this.syncParticles();
    this.syncGears();
    this.syncBed(0, 1);
  }

  onTravel(): void {
    this.fade = 1;
    this.solveTrain();
    this.syncMetal();
    this.syncParticles();
    this.syncGears();
    // The bed spreads as the cast lands.
    this.syncBed(this.u, 1);
    this.centrePoint(this.position);
    this.position.y = settings.gearlock.lift + 0.4;
  }

  onImpact(): void {
    const c = settings.gearlock;
    const g = settings.global;
    this.landed = true;
    this.landAge = this.age;
    this.centrePoint(_centre);

    this.ctx.bursts.spawn(BurstMode.EARTH, _centre, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.55,
      intensity: c.burstIntensity * 0.7,
      opacity: 0.8,
      fresnel: 1.2,
      displace: 0.5,
      squash: 0.5,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });
    this.ctx.shake.add(c.lockShake * 0.4 * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.gearlock;

    // `t` runs 0 to 1 while the train turns, then 1 to 2 once it has seized.
    if (t >= 1 && !this.locked) {
      this.locked = true;
      this.lockAge = this.age;
      this.lockFx();
    }
    this.fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));

    this.solveTrain();
    this.syncMetal();
    this.syncParticles();
    this.syncGears();
    this.syncBed(1, this.fade);
    this.grindFx(dt, t <= 1 ? 1 : this.fade);
    this.dustFx(dt);

    this.centrePoint(this.position);
    this.position.y = c.lift + 0.4;
    if (t <= 1) this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  /** The train seizes: every meshing pair throws its sparks at once. */
  private lockFx(): void {
    const c = settings.gearlock;
    const g = settings.global;
    const count = this.train.count;
    const time = frame.uTime.value;
    const jets = Math.max(1, Math.round(c.grindJets));
    const per = Math.max(1, Math.round((c.lockSparks * g.particleCount) / Math.max(1, (count - 1) * jets)));

    const gp = this.grindParams;
    gp.lift = c.grindLift;
    gp.bounce = c.grindBounce;
    gp.rise = c.grindRise;
    gp.speedGain = c.grindSpeedGain * 1.8;
    gp.speedFloor = c.grindSpeedFloor;
    gp.speedCeiling = c.grindSpeedCeiling;
    gp.fan = c.grindFan * 1.4;
    gp.swing = c.grindSwing * 1.6;
    gp.graze = c.grindGraze;
    gp.jets = jets;
    gp.spread = c.grindSpread * 1.5;
    gp.speedVariance = c.grindVariance;
    gp.drift = c.grindDrift;

    for (let i = 1; i < count; i++) {
      this.contactSolve(i);
      this.grind.solve(_contact, _up, _slide, gp);
      for (let j = 0; j < jets; j++) {
        this.grind.jet(j, _emit);
        _emit.radius = 0.1;
        _emit.anchor = null;
        _emit.size = 0.2;
        _emit.sizeVariance = 0.8;
        _emit.life = c.sparkLifetime * 1.6;
        _emit.lifeVariance = 0.6;
        _emit.spin = 0;
        _emit.tint = null;
        _emit.time = time;
        this.sparks.emit(per, _emit);
      }
    }

    this.centrePoint(_centre);
    this.ctx.bursts.spawn(BurstMode.AIR, _centre, {
      radius: c.burstSize * 0.3,
      endRadius: c.burstSize * 1.6 * g.explosionIntensity,
      life: 0.5,
      intensity: c.burstIntensity,
      opacity: 0.7,
      fresnel: 1.7,
      displace: 0.35,
      squash: 0.45,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });
    this.ctx.shake.add(c.lockShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.lockFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.4 * g.explosionIntensity;
  }

  onDestroy(): void {
    this.train.clear();
    this.live = 0;
    this.landed = false;
    this.locked = false;
    for (let slot = 0; slot < SLOTS; slot++) {
      this.meshes[slot].count = 0;
      this.meshes[slot].visible = false;
      this.meshes[slot].update();
    }
    this.bed.setVisible(false);
  }

  dispose(): void {
    this.bed.dispose();
    for (const mesh of this.meshes) mesh.dispose();
    this.cache.dispose();
    this.metal.dispose();
    super.dispose();
  }
}
