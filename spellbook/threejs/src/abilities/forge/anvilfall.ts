// Anvilfall: an anvil drops out of the sky onto the far end of the cast line, dents the floor
// and throws a pressure front, dust, chips and sparks.
//
// The anvil is one hard-surface body, rebuilt only when a shape setting changes. How fast it is
// falling when it lands (its drop height over its travel time) is the load everything else
// reads: how deep the dent is, how fast the shock runs, how hard the dust is thrown.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { HardMesh, HardShape, ShapeCache, anvilShape, blackbodyColor, createHardSurfaceMaterial, heatToKelvin, syncHardSurfaceMaterial, type HardSurfaceMaterial } from "../../vfx/hard_surface";
import { Shell, ShellMode, type ShellState } from "../../vfx/shell";

const TAU = Math.PI * 2;
const HALF_PI = Math.PI * 0.5;

/** Dents along the anvil's foot, from its base to its horn. */
const FOOT_MARKS = 5;
/** Places round the foot the landing's particles are thrown from. */
const CONTACT_BATCHES = 6;

const SECTIONS = 26;
const CORNER_STEPS = 3;
const FILLET_PASSES = 4;
const HORN_SECTIONS = 10;
const HORN_STEPS = 12;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _land = new THREE.Vector3();
const _tint = new THREE.Color();
// eslint-disable-next-line @typescript-eslint/no-explicit-any
const _hard: Record<string, any> = {};
const _dish = groundFieldParams();
const _dishCentre = new THREE.Vector3();
const _shock: ShellState & { origin: THREE.Vector3; axis: THREE.Vector3; side: THREE.Vector3 } = { origin: new THREE.Vector3(), axis: new THREE.Vector3(0, 1, 0), side: new THREE.Vector3() };

export default class Anvilfall extends Ability {
  private anvilMaterial!: HardSurfaceMaterial;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private anvilShape!: any;
  private cache!: ShapeCache;
  private anvil!: HardMesh;
  /** The dent it leaves. */
  private dish!: GroundField;
  /** The pressure front off the landing. */
  private shock!: Shell;
  private dust!: ParticleSystem;
  private chips!: ParticleSystem;
  private sparks!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private landed = false;
  private landedAt = 0;
  /** Rolled per cast. */
  private seed = 0;
  private markSlots: (THREE.Vector4 | null)[] = new Array(FOOT_MARKS).fill(null);

  createShaders(): void {
    this.anvilMaterial = createHardSurfaceMaterial({ environment: this.ctx.environment, flatShading: false });

    this.anvilShape = anvilShape({ sections: SECTIONS, cornerSteps: CORNER_STEPS, filletPasses: FILLET_PASSES, hornSections: HORN_SECTIONS, hornSteps: HORN_STEPS });
    this.cache = new ShapeCache({ capacity: 1 });
    this.anvil = new HardMesh(this, this.cache.get(0, HardShape.ANVIL, this.anvilShape), this.anvilMaterial);
    this.anvil.castShadow = true;
    this.anvil.receiveShadow = true;
    this.anvil.renderOrder = 2;

    // The dent darkens the floor, so it is laid over it.
    this.dish = new GroundField(this.group, { mode: GroundMode.POCK, marks: FOOT_MARKS, additive: false, depthTest: true, name: "AnvilDent" });
    this.dish.setVisible(false);

    this.shock = new Shell({ mode: ShellMode.PRESSURE, prefix: "shock", nodes: 40, sides: 40, renderOrder: 12 });
    this.shock.visible = false;
    this.group.add(this.shock.group);
    this.shapes.push(...this.shock.shapes);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.dust = particles.get("anvilfall.dust", { capacity: 2200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.dust.uniforms.uDrag.value = 2.2;
    this.dust.uniforms.uEndSize.value = 3.2;
    this.dust.uniforms.uSizeIn.value = 0.09;
    this.dust.uniforms.uFadeIn.value = 0.1;
    this.dust.uniforms.uFadeOut.value = 0.34;

    this.chips = particles.get("anvilfall.chips", { capacity: 1400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.24;
    this.chips.uniforms.uEndSize.value = 0.8;
    this.chips.uniforms.uFadeOut.value = 0.72;

    this.sparks = particles.get("anvilfall.sparks", { capacity: 1200, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.5;
    this.sparks.uniforms.uEndSize.value = 0.22;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    this.dustEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return 1;
  }

  get travelTime(): number {
    const c = settings.anvilfall;
    return Math.max(0.05, this.length / Math.max(0.2, c.speed * settings.global.speed));
  }

  /** Metres a second, on the frame it lands. */
  get impactSpeed(): number {
    const c = settings.anvilfall;
    return (Math.max(c.dropHeight, 0) * Math.max(c.fallCurve, 0.05)) / this.travelTime;
  }

  /** How hard it lands, against the reference speed: 0 to 2.5. */
  get impactLoad(): number {
    return clamp(this.impactSpeed / Math.max(settings.anvilfall.refSpeed, 0.5), 0, 2.5);
  }

  get dentDepth(): number {
    const c = settings.anvilfall;
    return c.dishDepth * Math.pow(this.impactLoad, Math.max(c.dishCurve, 0.05));
  }

  get shockTime(): number {
    const c = settings.anvilfall;
    const speed = Math.max(this.impactSpeed * Math.max(c.shockSpeedRatio, 0.01), 0.5);
    return Math.max(0.05, c.shockRadiusEnd / speed);
  }

  get impactDuration(): number {
    const c = settings.anvilfall;
    const busy = Math.max(this.shockTime + c.shockDelay, c.settleTime, c.dustLifetime * 0.6);
    return Math.max(0.3, (busy + c.holdTime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.2, settings.anvilfall.fadeTime);
  }

  lightShimmer(): number {
    return 0.94 + 0.06 * Math.sin(this.age * 2.1);
  }

  private landingPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.anvilfall;
    this.pointAt(1, out);
    out.addScaledVector(this.direction, c.driftForward);
    out.addScaledVector(this.side, c.driftSide);
    out.y = 0;
    return out;
  }

  /** The height of the anvil's foot: falling, then bedding into its dent, then sinking away. */
  private seatHeight(fadePhase: number): number {
    const c = settings.anvilfall;
    if (!this.landed) {
      const u = this.phase === AbilityPhase.TRAVEL ? saturate(this.u) : 1;
      return Math.max(c.dropHeight, 0) * (1 - Math.pow(u, Math.max(c.fallCurve, 0.05)));
    }
    const since = Math.max(0, this.age - this.landedAt);
    const settle = Easing.outCubic(saturate(since / Math.max(c.settleTime, 0.02)));
    const bed = (this.dentDepth * saturate(c.dishSink) + c.settleDrop) * settle;
    const exit = c.exitSink * settings.anvilfall.anvilSize * Easing.inQuad(saturate(fadePhase));
    return -(bed + exit);
  }

  private yaw(): number {
    const c = settings.anvilfall;
    const spinFor = this.landed ? this.landedAt : this.age;
    return this.seed * TAU + c.yawTurns * TAU * spinFor;
  }

  private tilt(): number {
    const c = settings.anvilfall;
    if (this.landed) return 0;
    const u = this.phase === AbilityPhase.TRAVEL ? saturate(this.u) : 1;
    return c.tilt * Math.pow(1 - u, Math.max(c.tiltSettle, 0.05));
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.seed = rand();
    this.landed = false;
    this.landedAt = 0;
    this.markSlots.fill(null);
    this.dish.clearMarks();
    this.dish.setVisible(false);
    this.shock.visible = false;
    this.anvil.visible = true;
    this.sync(0, 1);
  }

  private sync(fade: number, fadePhase: number): void {
    const c = settings.anvilfall;
    const g = settings.global;

    this.syncShape(c);

    this.landingPoint(_land);
    this.anvil.position.set(_land.x, this.seatHeight(fadePhase), _land.z);
    this.anvil.scale.setScalar(Math.max(c.anvilSize, 0.02));
    const tilt = this.tilt();
    this.anvil.rotation.set(tilt, this.yaw(), tilt * 0.4);

    this.syncMetal(c, g);
    this.anvil.update();
    this.syncDent(c, g, fade);
    this.syncShock(c, g, fade);
    this.syncParticles(c, g);
  }

  private syncShape(c: typeof settings.anvilfall): void {
    const s = this.anvilShape;
    s.height = Math.max(c.bodyHeight, 0.15);
    s.faceWidth = Math.max(c.faceWidth, 0.05);
    s.faceDepth = Math.max(c.faceDepth, 0.05);
    s.waistWidth = Math.max(c.waistWidth, 0.03);
    s.waistDepth = Math.max(c.waistWidth * 0.92, 0.03);
    s.waistHeight = Math.max(c.waistHeight, 0.03);
    s.baseWidth = Math.max(c.baseWidth, 0.05);
    s.baseDepth = Math.max(c.baseWidth * 0.79, 0.05);
    s.horn = Math.max(c.hornReach, 0);
    s.hornDroop = c.hornDroop;
    s.fillet = saturate(c.fillet);
    s.corner = clamp(c.corner, 0, 0.9);
    const geometry = this.cache.get(0, HardShape.ANVIL, s);
    if (this.anvil.geometry !== geometry) this.anvil.geometry = geometry;
  }

  /** The steel, every frame. */
  private syncMetal(c: typeof settings.anvilfall, g: typeof settings.global): void {
    _hard.colorMetal = c.colorMetal;
    _hard.colorDeep = c.colorDeep;
    _hard.colorScale = c.colorScale;
    _hard.colorPolish = c.colorPolish;
    _hard.colorSpec = c.colorSpec;
    _hard.roughness = c.roughness;
    _hard.metalness = c.metalness;
    _hard.envIntensity = c.envIntensity;
    _hard.brush = Math.round(clamp(c.brushMode, 0, 2));
    _hard.brushAxisX = c.brushAxisX;
    _hard.brushAxisY = c.brushAxisY;
    _hard.brushAxisZ = c.brushAxisZ;
    _hard.anisotropy = c.anisotropy;
    _hard.specular = c.specular;
    _hard.grain = c.grain;
    _hard.grainScale = c.grainScale;
    _hard.grainStretch = c.grainStretch;
    _hard.scale = c.millScale;
    _hard.scaleScale = c.millScaleSize;
    _hard.scaleSharp = c.millScaleSharp;
    _hard.pit = c.pit;
    _hard.pitScale = c.pitScale;
    _hard.wear = c.wear;
    _hard.wearGrain = c.wearGrain;
    _hard.heat = c.heat;
    _hard.heatCold = c.heatCold;
    _hard.heatHot = c.heatHot;
    _hard.heatRef = c.heatRef;
    _hard.heatExponent = c.heatExponent;
    _hard.heatGlow = c.heatGlow;
    _hard.heatTint = c.heatTint;
    _hard.heatEdge = c.heatEdge;
    _hard.glow = g.glow;
    _hard.shaderIntensity = g.shaderIntensity;
    _hard.noiseFrequency = g.noiseFrequency;
    syncHardSurfaceMaterial(this.anvilMaterial, _hard);
  }

  private syncDent(c: typeof settings.anvilfall, g: typeof settings.global, fade: number): void {
    const radius = Math.max(c.dishRadius, 0.2);
    const depth = this.dentDepth;

    // The dents sit along the anvil's own long axis, loaded from its base to its horn: they are
    // placed again every frame, so they follow the settings.
    if (this.landed) {
      const span = c.anvilSize * c.dishFootprint;
      for (let i = 0; i < FOOT_MARKS; i++) {
        const slot = this.markSlots[i];
        if (!slot) continue;
        const s = FOOT_MARKS > 1 ? i / (FOOT_MARKS - 1) - 0.5 : 0;
        slot.x = 0;
        slot.y = (s * span) / radius;
        slot.w = saturate(lerp(c.dishBaseLoad, c.dishHornLoad, i / Math.max(FOOT_MARKS - 1, 1)));
      }
    }

    _dish.centre = _dishCentre.copy(_land);
    _dish.yaw = this.yaw() + HALF_PI;
    _dish.height = c.dishHeight;
    _dish.radius = radius;
    _dish.length = radius * 2;
    _dish.grow = 1;
    _dish.recede = 0;
    _dish.progress = 1;
    _dish.fade = fade;
    _dish.seed = this.seed * 100;

    _dish.edge = c.dishEdge;
    _dish.ragged = c.dishRagged;
    _dish.raggedScale = c.dishRaggedScale;
    _dish.warp = c.dishWarp;

    _dish.relief = c.dishRelief;
    _dish.normalStep = c.dishNormalStep;
    _dish.ambient = c.dishAmbient;
    _dish.wrap = c.dishWrap;
    _dish.specular = c.dishSpecular;
    _dish.gloss = c.dishGloss;
    _dish.parallax = c.dishParallax;

    _dish.depth = depth;
    _dish.lift = c.dishLift;
    _dish.thickness = c.dishRimWidth;
    _dish.detail = c.dishGrain;
    _dish.speed = c.dishDig;
    _dish.markLife = c.dishLife;
    _dish.markRadius = c.dishMarkRadius;

    _dish.additive = false;
    _dish.emissive = c.dishEmissive;
    _dish.opacity = c.dishOpacity;
    _dish.depthFade = c.dishDepthFade;
    _dish.colorBase = c.colorDishBase;
    _dish.colorEdge = c.colorDishEdge;
    _dish.colorGlow = c.colorDishGlow;
    _dish.colorDeep = c.colorDishDeep;

    _dish.noiseStrength = g.noiseStrength;
    _dish.noiseFrequency = g.noiseFrequency;
    _dish.noiseSpeed = g.noiseSpeed;
    _dish.opacityScale = g.opacity;

    this.dish.update(_dish);
    this.dish.setVisible(this.landed && fade > 0.004);
  }

  private syncShock(c: typeof settings.anvilfall, g: typeof settings.global, fade: number): void {
    if (!this.landed) {
      this.shock.visible = false;
      return;
    }
    const since = Math.max(0, this.age - this.landedAt - c.shockDelay);
    const t = saturate(since / this.shockTime);
    _shock.origin.copy(_land);
    _shock.axis.set(0, 1, 0);
    _shock.side.copy(this.side);
    _shock.span = c.shockSpan;
    _shock.t = t;
    _shock.fade = fade * (1 - t) * (1 - t);
    _shock.seed = this.seed * 100;
    this.shock.sync(c, _shock, g);
    this.shock.visible = _shock.fade > 0.004;
  }

  private syncParticles(c: typeof settings.anvilfall, g: typeof settings.global): void {
    const load = this.impactLoad;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * load * g.particleSpeed * 0.2;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = 1.6 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
  }

  /** The colour steel throws sparks at this heat, pulled towards the spark setting. */
  private sparkTint(c: typeof settings.anvilfall): THREE.Color {
    blackbodyColor(heatToKelvin(saturate(c.heat), _hard), _tint);
    return _tint.lerp(getColor(c.colorSparkA), 1 - saturate(c.sparkHeatTint));
  }

  /** Throws `total` particles outwards from places round the foot. */
  private ringEmit(system: ParticleSystem, total: number, radius: number, height: number, up: number, scatter: number): void {
    if (total <= 0) return;
    const per = Math.max(1, Math.round(total / CONTACT_BATCHES));
    let left = total;
    for (let i = 0; i < CONTACT_BATCHES && left > 0; i++) {
      const angle = (i / CONTACT_BATCHES + this.seed) * TAU;
      const cx = Math.cos(angle);
      const cz = Math.sin(angle);
      _pos.copy(_land);
      _pos.x += cx * radius;
      _pos.z += cz * radius;
      _pos.y = height;
      _dir.set(cx, Math.max(up, 0.05), cz).normalize();
      _emit.position = _pos;
      _emit.direction = _dir;
      _emit.radius = scatter;
      system.emit(Math.min(per, left), _emit);
      left -= per;
    }
  }

  onTravel(dt: number): void {
    this.sync(1, 0);
    // The light falls with the anvil.
    this.position.copy(this.anvil.position);
    this.position.y += settings.anvilfall.anvilSize * 0.4;
    this.ctx.shake.rumble(settings.anvilfall.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.anvilfall;
    const g = settings.global;
    const time = frame.uTime.value;
    const load = this.impactLoad;

    this.landed = true;
    this.landedAt = this.age;
    this.landingPoint(_land);

    for (let i = 0; i < FOOT_MARKS; i++) {
      this.markSlots[i] = this.dish.mark(0, 0, time, 1);
    }
    this.dish.setVisible(true);
    this.sync(1, 0);

    const rim = Math.max(c.anvilSize * 0.5, 0.1);

    // Dust rolls out along the floor.
    _emit.speed = c.dustSpeed * load;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 1.0;
    _emit.sizeVariance = 0.55;
    _emit.life = c.dustLifetime;
    _emit.lifeVariance = 0.45;
    _emit.spin = 0.4;
    _emit.tint = null;
    _emit.time = time;
    this.ringEmit(this.dust, Math.round(c.dustCount * g.particleCount), rim * 1.15, c.dustHeight, 0.55, rim * 0.6);

    // Chips of floor, thrown flatter the more they spray.
    _emit.speed = c.chipSpeed * load;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.55;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.75;
    _emit.life = c.chipLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 11;
    this.ringEmit(this.chips, Math.round(c.chipCount * g.particleCount), rim, 0.05, 1 - saturate(c.chipSpray), rim * 0.4);

    // Sparks, the colour the steel's heat makes them.
    _emit.speed = c.sparkSpeed * load;
    _emit.speedVariance = 0.9;
    _emit.spread = 0.5;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = this.sparkTint(c);
    this.ringEmit(this.sparks, Math.round(c.sparkCount * g.particleCount), rim * 0.9, 0.08, 0.35, rim * 0.3);
    _emit.tint = null;

    this.ctx.shake.add(c.impactShake * load * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * load * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * load * 0.9 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.anvilfall;
    const g = settings.global;

    // `t` runs 0 to 1 while it stands, then 1 to 2 while it sinks away.
    const fadePhase = t <= 1 ? 0 : saturate((t - 1 - c.exitStart) / Math.max(1 - c.exitStart, 0.05));
    const fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));
    this.sync(fade, fadePhase);
    this.position.copy(_land).setY(c.lightHeight);

    // Dust keeps lifting off the dent for a moment after the landing.
    const settle = this.phase === AbilityPhase.IMPACT ? 1 - saturate(t / 0.7) : 0;
    const rate = c.dustRate * settle * this.impactLoad;
    const count = Math.round(this.dustEmitter.tick(dt, rate) * g.particleCount);
    if (count > 0) {
      _pos.copy(_land);
      _pos.y = c.dustHeight * 0.6;
      _emit.position = _pos;
      _emit.radius = Math.max(c.anvilSize * 0.8, 0.1);
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed * 0.3;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.8;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime * 0.8;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.dust.emit(count, _emit);
    }
    this.ctx.shake.rumble(c.settleRumble * fade * settle * g.cameraShake, dt);
  }

  onDestroy(): void {
    this.landed = false;
    this.landedAt = 0;
    this.markSlots.fill(null);
    this.dish.clearMarks();
    this.dish.setVisible(false);
    this.shock.visible = false;
  }

  dispose(): void {
    this.dish.dispose();
    this.shock.dispose();
    this.anvil.dispose();
    this.cache.dispose();
    this.anvilMaterial.dispose();
    super.dispose();
  }
}
