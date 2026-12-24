// Shatterlance: ice shards converge over the caster and weld into a fluted lance, which hangs,
// bobbing, while it charges, then flies down the line and bursts at the end into a spray of shards
// across a sheet of ice that spreads over the floor.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { MAX_INTAKE, createIntakeGeometry, createLanceFragmentGeometry, createLanceGeometry, intakeShape, lanceMaterial, syncIntake, syncLance, type LanceShape } from "../../materials/glacial_lance";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { GrowthEmerge, GrowthField, GrowthLayout, type GrowthParams } from "../../vfx/growth_field";
import { ShatterField, ShatterLayout, shatterParams, type ShatterLook } from "../../vfx/shatter_field";
import type { Shape } from "../../wesl";

const TAU = Math.PI * 2;
const MAX_FRAGMENTS = 256;
const FRAGMENT_VARIANTS = 2;
/** The break is thrown in this many batches down the lance's length. */
const BREAK_BATCHES = 12;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hub = new THREE.Vector3();
const _target = new THREE.Vector3();
const _centre = new THREE.Vector3();

export default class Shatterlance extends Ability {
  private lance!: GrowthField;
  private intakeGeometry!: THREE.BufferGeometry;
  private intake!: Shape;
  private intakeCount = 0;
  private frags!: ShatterField;
  private sheet!: GroundField;
  private motes!: ParticleSystem;
  private chips!: ParticleSystem;
  private mist!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private mistEmitter!: RateEmitter;
  private lanceShape: LanceShape = { facets: 7, swell: 0.26, tailWidth: 0.22, tipCurve: 1.35, flute: 0.28, fluteTwist: 0.5, bodyJitter: 0.12 };
  private growth: GrowthParams = {};
  private shatter = shatterParams();
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private ground: any = groundFieldParams();
  private look: ShatterLook = {};
  private seed = 0;
  private sheetTime = -1;

  createShaders(): void {
    this.fillShape();
    this.lance = new GrowthField(this.group, {
      geometry: createLanceGeometry,
      material: lanceMaterial(),
      shape: this.lanceShape,
      variants: 1,
      capacity: 1,
      renderOrder: 2,
      castShadow: true,
      receiveShadow: true,
    });

    this.intakeGeometry = createIntakeGeometry();
    this.intake = this.shape(intakeShape(this.intakeGeometry));
    this.intake.mesh.frustumCulled = false;
    this.intake.mesh.renderOrder = 7;

    this.frags = new ShatterField(this, { geometry: createLanceFragmentGeometry, variants: FRAGMENT_VARIANTS, capacity: MAX_FRAGMENTS, renderOrder: 6, name: "Shatterlance:frags" });

    this.sheet = new GroundField(this.group, { mode: GroundMode.PLATE, additive: false, name: "Shatterlance:sheet" });
    this.sheet.setVisible(false);

    this.growth = {
      layout: GrowthLayout.LINE,
      emerge: GrowthEmerge.SCALE,
      origin: new THREE.Vector3(),
      direction: new THREE.Vector3(0, 0, 1),
      side: new THREE.Vector3(1, 0, 0),
      length: 0,
      clusterRadius: 0,
      heightJitter: 0,
      radiusJitter: 0,
      leanJitter: 0,
      leanRamp: 1,
      leanForward: 1,
      leanOutward: 0,
      tilt: 0,
      crown: 0,
      peak: 1,
      rubble: 0,
      riseTime: 0.02,
      riseOvershoot: 0,
      birthScale: 1,
    };
    this.shatter.layout = ShatterLayout.LINE;
    this.shatter.origin = new THREE.Vector3();
    this.shatter.direction = new THREE.Vector3(0, 0, 1);
    this.shatter.side = new THREE.Vector3(1, 0, 0);
    this.shatter.length = 1;
    this.shatter.inherit = new THREE.Vector3();
    this.shatter.inheritScale = 1;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.motes = particles.get("shatterlance.motes", { capacity: 2400, shape: ParticleShape.SOFT, additive: true, swirl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 2.2;
    this.motes.uniforms.uEndSize.value = 0.1;
    this.motes.uniforms.uSizeIn.value = 0.05;
    this.motes.uniforms.uFadeIn.value = 0.1;
    this.motes.uniforms.uFadeOut.value = 0.3;

    this.chips = particles.get("shatterlance.chips", { capacity: 2000, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.28;
    this.chips.uniforms.uEndSize.value = 0.75;
    this.chips.uniforms.uFadeOut.value = 0.72;

    this.mist = particles.get("shatterlance.mist", { capacity: 2000, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.mist.uniforms.uDrag.value = 2.0;
    this.mist.uniforms.uEndSize.value = 3.0;
    this.mist.uniforms.uSizeIn.value = 0.12;
    this.mist.uniforms.uFadeIn.value = 0.16;
    this.mist.uniforms.uFadeOut.value = 0.3;

    this.moteEmitter = new RateEmitter();
    this.mistEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.lance.count + this.frags.count + this.intakeCount;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.shatterlance.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.shatterlance.fadeTime);
  }

  lightShimmer(): number {
    const c = settings.shatterlance;
    const charging = 1 - saturate(this.assembly);
    return 1 - c.lightPulse * charging * (0.5 - 0.5 * Math.cos(this.age * c.lightPulseSpeed * TAU));
  }

  /** 0..1 through the wind-up. */
  private get assembly(): number {
    return saturate(this.age / Math.max(0.01, settings.shatterlance.assembly));
  }

  /** The lance holds over the caster until it has formed, then flies. */
  advance(dt: number): boolean {
    const c = this.config;
    const assembly = Math.max(0, c.assembly);
    if (this.age < assembly) return false;
    const speed = c.speed * settings.global.speed;
    const since = this.age - assembly;
    this.front += speed * Easing.outQuad(saturate(since / 0.04)) * dt;
    const previousU = this.u;
    this.u = saturate(this.front / this.length);
    this.pointAt(this.u, this.position);
    return this.u >= 1 && previousU < 1;
  }

  private fillShape(): LanceShape {
    const c = settings.shatterlance;
    const shape = this.lanceShape;
    shape.facets = c.facets;
    shape.swell = c.swell;
    shape.tailWidth = c.tailWidth;
    shape.tipCurve = c.tipCurve;
    shape.flute = c.flute;
    shape.fluteTwist = c.fluteTwist;
    shape.bodyJitter = c.bodyJitter;
    return shape;
  }

  /** How far down the line the lance's point is. */
  private tipDistance(): number {
    return lerp(settings.shatterlance.hoverForward, this.length, this.u);
  }

  /** The lance's height: it bobs while it hovers, and steadies as it flies. */
  private lanceHeight(): number {
    const c = settings.shatterlance;
    return c.lanceHeight + Math.sin(this.age * c.hoverBobSpeed * TAU) * c.hoverBob * (1 - this.u);
  }

  /** The lance's centre. */
  private lanceHub(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.shatterlance;
    out.copy(this.origin).addScaledVector(this.direction, this.tipDistance() - c.lanceLength * this.lengthForm() * 0.5);
    out.y = this.lanceHeight();
    return out;
  }

  /** The lance's length as a share of its full length: it forms from a seed. */
  private lengthForm(): number {
    const c = settings.shatterlance;
    return lerp(c.formSeed, 1, Math.pow(this.assembly, Math.max(0.05, c.formLengthCurve)));
  }

  private radiusForm(): number {
    const c = settings.shatterlance;
    return lerp(c.formSeed, 1, Math.pow(this.assembly, Math.max(0.05, c.formRadiusCurve)));
  }

  private fillGrowth(): GrowthParams {
    const c = settings.shatterlance;
    const g = settings.global;
    const p = this.growth;
    const form = this.lengthForm();
    p.origin!.copy(this.origin);
    p.direction!.copy(this.direction);
    p.side!.copy(this.side);
    p.length = this.tipDistance() - c.lanceLength * form;
    p.heightNear = c.lanceLength * form;
    p.height = c.lanceLength * form;
    p.radiusNear = c.lanceRadius * this.radiusForm();
    p.radius2 = c.lanceRadius * this.radiusForm();
    p.baseHeight = this.lanceHeight();
    p.lean = c.lanceLean;
    p.twist = c.lanceRoll;
    p.birthFade = Math.max(0.05, c.assembly * 0.12);
    p.randomness = g.randomness;
    return p;
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private fillGround(grow: number, recede: number, fade: number): any {
    const c = settings.shatterlance;
    const g = settings.global;
    const p = this.ground;
    p.centre = this.pointAt(1, _centre);
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.sheetHeight;
    p.radius = c.sheetRadius;
    p.seed = this.seed;
    p.grow = grow;
    p.recede = recede;
    p.fade = fade;
    p.edge = c.sheetEdge;
    p.ragged = c.sheetRagged;
    p.raggedScale = c.sheetRaggedScale;
    p.warp = c.sheetWarp;
    p.relief = c.sheetRelief;
    p.normalStep = c.sheetNormalStep;
    p.ambient = c.sheetAmbient;
    p.wrap = c.sheetWrap;
    p.specular = c.sheetSpecular;
    p.gloss = c.sheetGloss;
    p.parallax = c.sheetParallax;
    p.cell = c.sheetCell;
    p.cellJitter = c.sheetCellJitter;
    p.seam = c.sheetSeam;
    p.thickness = c.sheetThickness;
    p.lift = c.sheetLift;
    p.detail = c.sheetDetail;
    p.windAngle = 0;
    p.additive = false;
    p.emissive = c.sheetEmissive;
    p.opacity = c.sheetOpacity;
    p.depthFade = c.sheetDepthFade;
    p.colorBase = c.colorSheetBase;
    p.colorEdge = c.colorSheetEdge;
    p.colorGlow = c.colorSheetGlow;
    p.colorDeep = c.colorSheetDeep;
    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
    return p;
  }

  private fillShatter() {
    const c = settings.shatterlance;
    const g = settings.global;
    const p = this.shatter;
    p.origin!.copy(this.origin);
    p.direction!.copy(this.direction);
    p.side!.copy(this.side);
    p.length = this.length;
    p.width = c.lanceRadius * 2;
    p.inherit!.copy(this.direction).multiplyScalar(c.speed * g.speed * c.fragInherit);
    p.spawnRadius = c.fragSpawnRadius;
    p.spawnHeight = c.fragSpawnHeight;
    p.speed = c.fragSpeed;
    p.speedJitter = c.fragSpeedJitter;
    p.spread = c.fragSpread;
    p.upBias = c.fragUpBias;
    p.gravity = c.fragGravity;
    p.drag = c.fragDrag;
    p.size = c.fragSize;
    p.sizeJitter = c.fragSizeJitter;
    p.shrink = c.fragShrink;
    p.shrinkPower = c.fragShrinkPower;
    p.spin = c.fragSpin;
    p.spinJitter = c.fragSpinJitter;
    p.lifetime = c.fragLifetime;
    p.floor = c.fragFloor;
    p.floorSpin = c.fragFloorSpin;
    p.randomness = g.randomness;
    return p;
  }

  private fillLook(): ShatterLook {
    const c = settings.shatterlance;
    const g = settings.global;
    const look = this.look;
    look.colorA = getColor(c.colorFragA);
    look.colorB = getColor(c.colorFragB);
    look.colorEdge = getColor(c.colorFragEdge);
    look.opacity = c.fragOpacity * g.opacity;
    look.glow = c.fragGlow * g.glow;
    look.rim = c.fragRim;
    look.rimPower = c.fragRimPower;
    look.shade = c.fragShade;
    look.ambient = c.fragAmbient;
    look.fadeStart = c.fragFadeStart;
    look.soft = c.fragSoft;
    return look;
  }

  private sheetGrowth(): number {
    if (this.sheetTime < 0) return 0;
    return saturate((this.age - this.sheetTime) / Math.max(0.02, settings.shatterlance.sheetGrow));
  }

  private sheetRecede(): number {
    const c = settings.shatterlance;
    if (this.phase !== AbilityPhase.FADE) return 0;
    const k = saturate(this.fadeTime / Math.max(0.05, c.fadeTime));
    const hold = Math.min(0.98, c.sheetHold);
    return saturate((k - hold) / (1 - hold));
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.mistEmitter.reset();
    this.sheetTime = -1;
    this.seed = rand() * 100;
    this.frags.clear();
    this.lance.clear();
    this.lance.plant(1, 1);
    this.lance.triggerIndex(0, 0, 0);
    this.syncUniforms();
    this.syncFields();
  }

  private syncUniforms(): void {
    const c = settings.shatterlance;
    const g = settings.global;

    syncLance(this.lance.u, this.assembly);

    const u = this.intake.u;
    syncIntake(u);
    this.lanceHub(_hub);
    u.uHub.value.copy(_hub);
    u.uAxis.value.copy(this.direction);
    u.uSide.value.copy(this.side);
    u.uUp.value.crossVectors(this.direction, this.side).normalize();
    u.uAssembly.value = this.assembly;
    u.uLanceHalf.value = c.lanceLength * this.lengthForm() * 0.5;
    u.uLanceRadius.value = c.lanceRadius * this.radiusForm();
    u.uSeed.value = this.seed;
    u.uFade.value = 1 - saturate((this.assembly - 0.92) / 0.08);
    this.intakeCount = Math.min(MAX_INTAKE, Math.max(0, Math.round(c.intakeCount)));
    this.intakeGeometry.setDrawRange(0, this.intakeCount * this.intakeGeometry.userData.perShard);
    this.intake.mesh.visible = this.intakeCount > 0;

    this.frags.sync(this.fillLook());

    // The three particle systems.
    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 0.95 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;
    this.motes.uniforms.uSwirl.value = c.moteSwirl;
    this.motes.uniforms.uSwirlExpand.value = -Math.min(0.99, c.moteConverge);

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = c.chipLifetime * 0.5 * g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = 0.4 * g.turbulence;
  }

  private syncFields(): void {
    this.lance.syncGeometry(this.fillShape());
    this.lance.update(this.age, this.fillGrowth(), 0);
    this.frags.update(this.age, this.fillShatter());
    const grow = this.sheetGrowth();
    this.sheet.update(this.fillGround(grow, this.sheetRecede(), saturate(grow * 4)));
    this.sheet.setVisible(grow > 0);
  }

  private chargeFx(dt: number): void {
    const c = settings.shatterlance;
    const g = settings.global;
    const count = Math.round(this.moteEmitter.tick(dt, c.moteRate) * g.particleCount);
    if (count > 0) {
      this.lanceHub(_pos);
      _emit.position = _pos;
      _emit.radius = c.moteShell;
      _emit.anchor = _pos;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = 0;
      _emit.speedVariance = 0;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.35;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.motes.emit(count, _emit);
    }
    this.ctx.shake.rumble(c.chargeShake * this.assembly * g.cameraShake, dt);
  }

  private sheetFx(dt: number, scale: number): void {
    const c = settings.shatterlance;
    const g = settings.global;
    const count = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale) * g.particleCount);
    if (count <= 0) return;
    const spread = c.sheetRadius * this.sheetGrowth();
    this.pointAt(1, _pos);
    _pos.y = 0.15;
    _emit.position = _pos;
    _emit.radius = Math.max(0.1, spread);
    _emit.anchor = null;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.mistSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.size = 1.0;
    _emit.sizeVariance = 0.5;
    _emit.life = c.mistLifetime;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.4;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.mist.emit(count, _emit);
  }

  private breakFx(): void {
    const c = settings.shatterlance;
    const g = settings.global;
    const total = Math.min(MAX_FRAGMENTS, Math.round(c.fragmentCount * g.particleCount));
    const per = Math.max(1, Math.round(total / BREAK_BATCHES));
    const span = saturate(c.lanceLength / Math.max(0.5, this.length));
    for (let batch = 0; batch < BREAK_BATCHES; batch++) {
      const along = 1 - span * (1 - (batch + 0.5) / BREAK_BATCHES);
      this.frags.burst(this.age, per, along, randRange(-0.9, 0.9));
    }
  }

  onTravel(dt: number): void {
    const c = settings.shatterlance;
    this.syncUniforms();
    this.syncFields();
    this.lanceHub(this.position);
    if (this.age < c.assembly) {
      this.chargeFx(dt);
      return;
    }
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.shatterlance;
    const g = settings.global;
    const time = frame.uTime.value;

    this.sheetTime = this.age;
    this.breakFx();
    this.lance.clear();

    this.pointAt(1, _target);
    _pos.copy(_target);
    _pos.y = c.fragSpawnHeight;

    // The shell of pulverised ice.
    this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.8,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.5,
      displace: 0.6,
      squash: 0.8,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The cold ring across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _target, { radius: c.shockRadius * g.explosionIntensity, life: 0.75, width: 0.045, intensity: 1.0, colorA: getColor(c.colorShockA), colorB: getColor(c.colorShockB) });

    // Chips and vapour.
    _emit.position = _pos;
    _emit.radius = c.lanceRadius * 2;
    _emit.anchor = null;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.55).setY(0.7).normalize();
    _emit.speed = c.chipSpeed;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.8;
    _emit.life = c.chipLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 11;
    _emit.tint = null;
    _emit.time = time;
    this.chips.emit(Math.round(c.chipCount * g.particleCount), _emit);

    _emit.speed = c.mistSpeed * 3.0;
    _emit.spread = 1.0;
    _emit.size = 1.5;
    _emit.life = c.mistLifetime * 1.2;
    _emit.spin = 0.5;
    this.mist.emit(Math.round(60 * g.particleCount), _emit);

    this.ctx.shake.add(c.breakShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.breakFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.6 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    this.syncUniforms();
    this.syncFields();
    this.pointAt(1, this.position);
    this.position.y = settings.shatterlance.fragSpawnHeight * 0.6;
    this.sheetFx(dt, t <= 1 ? 1 : 1 - saturate((t - 1) * 0.8));
  }

  onDestroy(): void {
    this.lance.clear();
    this.frags.clear();
    this.intakeCount = 0;
    this.intakeGeometry.setDrawRange(0, 0);
    this.intake.mesh.visible = false;
    this.sheetTime = -1;
    this.sheet.update(this.fillGround(0, 0, 0));
    this.sheet.setVisible(false);
  }

  dispose(): void {
    this.lance.dispose();
    this.frags.dispose();
    this.sheet.dispose();
    super.dispose();
  }
}
