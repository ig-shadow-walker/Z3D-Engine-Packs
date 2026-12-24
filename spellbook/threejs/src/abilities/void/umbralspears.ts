// Umbral Spears: a line of near-black blades comes up out of the caster's shadow behind a
// travelling front, a ring of them thrown up around the far end; they stand, then withdraw (the
// reference's UmbralSpearsAbility.js). Darker than the floor: the blades have no shading but a
// rim, the haze and chips are not additive, and the band pooled under them shades the floor.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, type GroundParams } from "../../vfx/ground_field";
import { GrowthEmerge, GrowthField, GrowthLayout, type GrowthParams, growthDisruptUniforms } from "../../vfx/growth_field";
import type { Shape, ShapeOptions } from "../../wesl";
import umbralWesl from "./umbralspears.wesl?raw";

/** The most spears a cast. */
const MAX_SPEARS = 240;
const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _shadowDir = new THREE.Vector3();
const _anchor = new THREE.Vector3();

// The params of the two shared systems, filled from the settings every frame.
const _growth: GrowthParams = {};
const _shape: { sides: number; taper: number; barb: number; barbAt: number; rough: number; twist: number } = { sides: 5, taper: 0.16, barb: 1.25, barbAt: 0.3, rough: 0.34, twist: 0.35 };
const _shadow: GroundParams = {};

/** A barbed blade on the unit shape: five rings and an apex, the third ring pushed back out past
 * the shoulder so the outline isn't a cone. `twist` turns each ring a little further than the
 * last, so the facets run up the blade as flutes. */
function createSpearGeometry(variant: number, shape: typeof _shape | null): THREE.BufferGeometry {
  const seed = 3.1 + variant * 27.7;
  const sides = Math.max(4, Math.min(8, Math.round(shape?.sides ?? 5)));
  const taper = Math.max(0.02, Math.min(0.8, shape?.taper ?? 0.16));
  const barb = Math.max(0.2, Math.min(2, shape?.barb ?? 1.25));
  const barbAt = Math.max(0.05, Math.min(0.8, shape?.barbAt ?? 0.3));
  const rough = Math.max(0, Math.min(1, shape?.rough ?? 0.34));
  const twist = shape?.twist ?? 0.35;

  const hash = (n: number) => {
    const s = Math.sin(n * 127.1) * 43758.5453;
    return s - Math.floor(s);
  };

  // Rings: floor, shoulder, barb, waist, neck; then the apex.
  const ringY = [0, barbAt * 0.35, barbAt, lerp(barbAt, 1, 0.45), lerp(barbAt, 1, 0.8)];
  const ringR = [0.5 * 0.72, 0.5, 0.5 * barb, 0.5 * Math.max(taper, 0.03) * 1.6, 0.5 * Math.max(taper, 0.03) * 0.55];

  const rings = ringY.map((y, ring) => {
    const spin = twist * TAU * y;
    const points: number[][] = [];
    for (let i = 0; i < sides; i++) {
      const wobble = (hash(seed * 3.13 + i * 7.7) - 0.5) * (TAU / sides) * 0.5 * rough * 2;
      const angle = (i / sides) * TAU + wobble + spin;
      const chip = 1 + (hash(seed * 11.1 + ring * 13.7 + i * 3.9) - 0.5) * rough * 1.2 * (0.3 + 0.7 * y);
      const r = Math.max(0.003, ringR[ring] * chip);
      points.push([Math.cos(angle) * r, y, Math.sin(angle) * r]);
    }
    return points;
  });

  const positions: number[] = [];
  const push = (p: number[]) => positions.push(p[0], p[1], p[2]);

  for (let ring = 0; ring < rings.length - 1; ring++) {
    const lower = rings[ring];
    const upper = rings[ring + 1];
    for (let i = 0; i < sides; i++) {
      const j = (i + 1) % sides;
      push(lower[i]); push(lower[j]); push(upper[i]);
      push(lower[j]); push(upper[j]); push(upper[i]);
    }
  }

  const apex = [(hash(seed * 17.3) - 0.5) * 0.06 * rough, 1, (hash(seed * 19.7) - 0.5) * 0.06 * rough];
  const floor = [0, 0, 0];
  const neck = rings[rings.length - 1];
  const base = rings[0];
  for (let i = 0; i < sides; i++) {
    const j = (i + 1) % sides;
    push(neck[i]); push(neck[j]); push(apex);
    push(floor); push(base[j]); push(base[i]);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  return geometry;
}

/** The blades' material (the reference's `createUmbralMaterial`): solid, one face of each wall. */
function umbralMaterial(): Omit<ShapeOptions, "geometry"> {
  return {
    name: "Umbral spears",
    source: umbralWesl,
    blend: "opaque",
    lit: true,
    doubleSided: false,
    uniforms: {
      uColorBody: new THREE.Color(), uColorRim: new THREE.Color(), uColorBirth: new THREE.Color(),
      uRimPower: 4.2, uRimInner: 0.55, uRimGain: 1.35, uRimCeiling: 0.82, uRimShadowBias: 0.6, uRimTip: 0.45, uRimGrain: 0.5, uRimGrainScale: 7.5, uBirthRim: 0.9,
      // The whole field's rim, punched up when the front lands.
      uImpactRim: 0,
      ...growthDisruptUniforms(),
    },
  };
}

/** The palette and every rim control from the settings (the reference material's `sync`). */
function syncUmbral(u: Shape["u"], impactRim: number): void {
  const c = settings.umbralspears;
  const g = settings.global;
  u.uColorBody.value.copy(getColor(c.colorBody));
  u.uColorRim.value.copy(getColor(c.colorRim));
  u.uColorBirth.value.copy(getColor(c.colorBirth));
  u.uRimPower.value = c.rimPower;
  u.uRimInner.value = c.rimInner;
  u.uRimGain.value = c.rimGain * g.glow;
  u.uRimCeiling.value = c.rimCeiling;
  u.uRimShadowBias.value = c.rimShadowBias * g.fresnel;
  u.uRimTip.value = c.rimTip;
  u.uRimGrain.value = c.rimGrain * g.shaderIntensity;
  u.uRimGrainScale.value = c.rimGrainScale * g.noiseFrequency;
  u.uBirthRim.value = c.birthRim;
  u.uImpactRim.value = impactRim;
}

export default class Umbralspears extends Ability {
  private field!: GrowthField;
  /** The shadow pooled at the bases: a track with a mark under each spear. */
  private shadow!: GroundField;
  private gloom!: ParticleSystem;
  private grit!: ParticleSystem;
  private gloomEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;
  /** The age the front landed at, or -1. */
  private impactAt = -1;
  private seed = 0;

  createShaders(): void {
    this.fillShape();
    this.field = new GrowthField(this.group, {
      geometry: createSpearGeometry,
      material: umbralMaterial(),
      shape: _shape,
      variants: 3,
      capacity: MAX_SPEARS,
      renderOrder: 2,
      // The spears' own shadows are half of the pooled shadow; the band below deepens them.
      castShadow: true,
      receiveShadow: false,
    });
    this.field.onBreach = (index, position, radius, height) => this.onBreach(index, position, radius, height);

    this.shadow = new GroundField(this.group, { mode: GroundMode.RUT, marks: 16, additive: false, depthTest: true, name: "UmbralShadow" });
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Dark haze pooling around the bases.
    this.gloom = particles.get("umbralspears.gloom", { capacity: 2400, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.gloom.uniforms.uDrag.value = 2.0;
    this.gloom.uniforms.uEndSize.value = 2.8;
    this.gloom.uniforms.uSizeIn.value = 0.14;
    this.gloom.uniforms.uFadeIn.value = 0.2;
    this.gloom.uniforms.uFadeOut.value = 0.35;

    // Chips kicked off the floor as a spear breaks through, lit by the scene.
    this.grit = particles.get("umbralspears.grit", { capacity: 1800, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.28;
    this.grit.uniforms.uEndSize.value = 0.8;
    this.grit.uniforms.uFadeOut.value = 0.7;

    this.gloomEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.field.count;
  }
  get impactDuration(): number {
    return Math.max(0.1, settings.umbralspears.lifetime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    const c = settings.umbralspears;
    return Math.max(0.1, c.sinkDelay + c.sinkTime);
  }
  /** Darkness is steady. */
  lightShimmer(): number {
    return 1;
  }

  /** Where the caster's shadow points, flat: away from the sun (the cast's heading under a sun
   * straight overhead). */
  private shadowDirection(out: THREE.Vector3): THREE.Vector3 {
    out.copy(frame.uLightDir.value).multiplyScalar(-1).setY(0);
    if (out.lengthSq() < 1e-6) out.copy(this.direction);
    return out.normalize();
  }

  /** The geometry's shape controls. */
  private fillShape(): typeof _shape {
    const c = settings.umbralspears;
    _shape.sides = c.spearSides;
    _shape.taper = c.spearTaper;
    _shape.barb = c.spearBarb;
    _shape.barbAt = c.spearBarbAt;
    _shape.rough = c.spearRough;
    _shape.twist = c.spearTwist;
    return _shape;
  }

  private fillGrowth(): GrowthParams {
    const c = settings.umbralspears;
    const g = settings.global;
    const p = _growth;

    p.layout = GrowthLayout.LINE;
    p.emerge = GrowthEmerge.PUSH;
    p.origin = this.origin;
    p.direction = this.direction;
    p.side = this.side;
    p.length = this.length;

    p.widthNear = c.widthNear;
    p.width = c.width;
    p.widthCurve = c.widthCurve;
    p.frontBias = c.frontBias;
    p.clumping = c.clumping;
    p.scatter = c.scatter;
    p.clusterRadius = c.clusterRadius;

    p.heightNear = c.heightNear;
    p.height = c.height;
    p.heightCurve = c.heightCurve;
    p.heightJitter = c.heightJitter;
    p.crown = c.crown;
    p.crownPower = c.crownPower;
    p.peak = c.peak;
    p.peakWidth = c.peakWidth;
    p.rubble = c.rubble;
    p.rubbleScale = c.rubbleScale;
    p.rubbleSpread = c.rubbleSpread;
    p.minHeight = c.minHeight;

    p.radiusNear = c.radiusNear;
    p.radius2 = c.radius2;
    p.radiusCurve = c.radiusCurve;
    p.radiusJitter = c.radiusJitter;
    p.minRadius = c.minRadius;

    // How much of the shadow's bearing lies along the cast decides how far downrange the blades
    // tip.
    const along = this.shadowDirection(_shadowDir).dot(this.direction);
    p.lean = c.lean;
    p.leanJitter = c.leanJitter;
    p.leanRamp = c.leanRamp;
    p.leanForward = c.leanForward + along * c.shadowLean;
    p.leanOutward = c.leanOutward;
    p.twist = c.twist;
    p.tilt = c.tilt;

    p.baseHeight = 0;
    p.baseJitter = 0;

    p.riseTime = c.riseTime;
    p.riseOvershoot = c.riseOvershoot;
    p.settle = c.settle;
    p.springRate = c.springRate;
    p.emergeSink = c.emergeSink;
    p.birthScale = c.birthScale;
    p.birthFade = c.birthFade;
    p.breachAt = c.breachAt;
    p.sinkDepth = c.sinkDepth;

    p.randomness = g.randomness;
    return p;
  }

  /** The shadow band: offset along the shadow's bearing, following the front, and fading as the
   * field withdraws. */
  private fillShadow(front: number, fade: number): GroundParams {
    const c = settings.umbralspears;
    const g = settings.global;
    const p = _shadow;

    this.shadowDirection(_shadowDir);
    _anchor.copy(this.origin).addScaledVector(_shadowDir, c.shadowOffset);

    p.centre = _anchor;
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.shadowHeight;
    p.length = this.length;
    // (A rut pads its quad by the radius: the band's, not the cast's.)
    p.radius = c.shadowWidth * 2.2;
    p.width = c.shadowWidth;
    p.progress = front;
    p.grow = 1;
    p.recede = 0;
    p.fade = fade;
    p.seed = this.seed;

    p.edge = c.shadowEdge;
    p.ragged = c.shadowRagged;
    p.raggedScale = c.shadowRaggedScale;
    p.warp = c.shadowWarp;

    // A shadow is flat: just enough relief for the pooled patches to have an edge.
    p.relief = c.shadowRelief;
    p.normalStep = 0.08;
    p.ambient = c.shadowAmbient;
    p.wrap = 0.6;
    p.specular = 0;
    p.gloss = 24;
    p.parallax = 0;

    p.depth = c.shadowDepth;
    // No spoil ridges: a shadow has no lip.
    p.lift = 0;
    p.thickness = 0.02;
    p.seam = c.shadowPool;
    p.cell = 1;
    p.sharp = c.shadowSharp;
    p.detail = 0;
    p.swirl = c.shadowWander;
    p.speed = 1;
    p.flow = 0;
    p.windAngle = 0;

    p.markLife = c.shadowMarkLife;
    p.markRadius = c.shadowWidth;

    p.additive = false;
    p.emissive = c.shadowEmissive * g.glow;
    p.opacity = c.shadowOpacity;
    p.depthFade = 0.4;
    p.colorBase = c.colorShadow;
    p.colorDeep = c.colorShadowDeep;
    p.colorEdge = c.colorShadowEdge;
    p.colorGlow = c.colorShadowFront;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
    return p;
  }

  onSpawn(): void {
    const c = settings.umbralspears;

    this.gloomEmitter.reset();
    this.gritEmitter.reset();
    this.impactAt = -1;
    this.seed = rand() * 100;

    this.shadow.clearMarks();
    this.shadow.setVisible(true);
    this.field.plant(Math.min(MAX_SPEARS, Math.max(1, Math.round(c.spearCount))), c.clusterShare);

    this.sync(0, 0, 1);
  }

  /** Chips, and a pool of darkness under a spear as it breaks the surface. */
  private onBreach(_index: number, position: THREE.Vector3, radius: number, height: number): void {
    const c = settings.umbralspears;
    const g = settings.global;

    const s = saturate(_pos.copy(position).sub(this.origin).dot(this.direction) / this.length);
    this.shadow.mark(0, s, this.age, saturate(0.35 + height / Math.max(0.1, c.height)));

    _emit.position = _pos.copy(position).setY(0.05);
    _emit.radius = radius * 1.4;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.25).setY(1).normalize();
    _emit.speed = c.gritSpeed;
    _emit.speedVariance = 0.75;
    _emit.spread = 0.8;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.7;
    _emit.life = c.gritLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 7;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.grit.emit(Math.round(c.breachGrit * g.particleCount), _emit);
  }

  /** How much more rim the impact is still worth. */
  private impactRim(): number {
    const c = settings.umbralspears;
    if (this.impactAt < 0) return 0;
    const k = saturate((this.age - this.impactAt) / Math.max(0.05, c.impactRimTime));
    return c.impactRim * (1 - Easing.outQuad(k));
  }

  /** Reads everything again and rebuilds the field. `front`: 0..1, how far the front has come;
   * `retract`: 0..1, the field withdrawing; `fade`: 0..1 on the shadow band. */
  private sync(front: number, retract: number, fade: number): void {
    syncUmbral(this.field.u, this.impactRim());

    this.field.syncGeometry(this.fillShape());
    this.field.update(this.age, this.fillGrowth(), retract);
    this.shadow.update(this.fillShadow(front, fade));

    this.syncParticles();
  }

  private syncParticles(): void {
    const c = settings.umbralspears;
    const g = settings.global;

    this.gloom.setGradient(getColor(c.colorGloomA), getColor(c.colorGloomB), getColor(c.colorGloomC), getColor(c.colorGloomD));
    this.gloom.uniforms.uGravity.value.set(0, c.gloomRise, 0);
    this.gloom.uniforms.uSizeScale.value = c.gloomSize * g.particleSize;
    this.gloom.uniforms.uLifeScale.value = c.gloomLifetime * 0.5 * g.particleLifetime;
    this.gloom.uniforms.uSpeedScale.value = c.gloomSpeed * g.particleSpeed;
    this.gloom.uniforms.uOpacity.value = c.gloomOpacity * g.opacity;
    this.gloom.uniforms.uTurbulence.value = 0.35 * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;
  }

  /** Haze rolling off whatever part of the field stands, pushed toward the shadow's side. */
  private gloomFx(dt: number, reach: number, scale: number): void {
    const c = settings.umbralspears;
    const g = settings.global;
    const count = Math.round(this.gloomEmitter.tick(dt, c.gloomRate * scale) * g.particleCount);
    if (count <= 0) return;

    const s = rand() * Math.max(0.02, reach);
    this.pointAt(s, _pos).setY(0.16);
    _pos.addScaledVector(this.shadowDirection(_shadowDir), c.shadowOffset * 0.5);

    _emit.position = _pos;
    _emit.radius = lerp(c.widthNear, c.width, s);
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.gloomSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.9;
    _emit.sizeVariance = 0.5;
    _emit.life = c.gloomLifetime;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.4;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.gloom.emit(count, _emit);
  }

  /** The trickle of grit still coming off the blades after they've arrived. */
  private gritFx(dt: number, reach: number, scale: number): void {
    const c = settings.umbralspears;
    const g = settings.global;
    const count = Math.round(this.gritEmitter.tick(dt, c.gritRate * scale) * g.particleCount);
    if (count <= 0) return;

    const s = rand() * Math.max(0.02, reach);
    this.pointAt(s, _pos).setY(0.05);
    _emit.position = _pos;
    _emit.radius = lerp(c.widthNear, c.width, s);
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.gritSpeed * 0.4;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.07;
    _emit.sizeVariance = 0.7;
    _emit.life = c.gritLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 6;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.grit.emit(count, _emit);
  }

  onTravel(dt: number): void {
    const c = settings.umbralspears;
    this.field.triggerUpTo(this.age, this.u, c.riseStagger, c.frontBias, false);
    this.sync(this.u, 0, 1);
    this.gloomFx(dt, this.u, 1);
    this.gritFx(dt, this.u, 1);

    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.umbralspears;
    const g = settings.global;

    // Everything still buried goes up now, the ring at the far end included.
    this.field.triggerUpTo(this.age, 1, c.riseStagger, c.frontBias, true);
    this.impactAt = this.age;

    // No burst and no flash: the impact is a punch of rim, chips and a knock.
    this.pointAt(1, _pos).setY(0.08);
    _emit.position = _pos;
    _emit.radius = c.width * 0.8;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.35).setY(1).normalize();
    _emit.speed = c.gritSpeed * 1.7;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.75;
    _emit.life = c.gritLifetime * 1.3;
    _emit.lifeVariance = 0.5;
    _emit.spin = 9;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.grit.emit(Math.round(c.impactGrit * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.7 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.umbralspears;

    let retract = 0;
    if (this.phase === AbilityPhase.FADE) retract = saturate((this.fadeTime - c.sinkDelay) / Math.max(0.05, c.sinkTime));
    // The band goes with the spears, not before them.
    this.sync(1, retract, 1 - Easing.inQuad(retract));

    this.pointAt(1, this.position);
    if (retract < 0.7) {
      this.gloomFx(dt, 1, t <= 1 ? 0.7 : 0.35);
      this.gritFx(dt, 1, t <= 1 ? 0.4 : 0.15);
    }
  }

  onDestroy(): void {
    this.field.clear();
    this.shadow.clearMarks();
    this.shadow.setVisible(false);
    this.impactAt = -1;
  }

  dispose(): void {
    this.field.dispose();
    this.shadow.dispose();
    super.dispose();
  }
}
