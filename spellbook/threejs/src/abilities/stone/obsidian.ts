// Obsidian Bloom: a ring of volcanic glass opening out of the floor (the reference's
// ObsidianAbility.js). The heat front runs out to the zone and the floor vitrifies behind it; the
// blades punch up from the centre outward, leaning out from the middle; they stand and glint;
// then they break into flakes of the same glass.
//
// The blades aren't faceted: glass breaks along smooth curved shells that meet in razor edges,
// with rib marks spreading from where each face was struck. All of that is in the mesh
// (`createConchoidalGeometry`); the material is near-black, nearly mirror-smooth, white at the
// silhouette.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { GrowthField, GrowthLayout, growthParams, growthDisruptUniforms } from "../../vfx/growth_field";
import { ShatterField, ShatterLayout, shatterParams } from "../../vfx/shatter_field";
import type { Shape, ShapeOptions } from "../../wesl";
import obsidianWesl from "./obsidian.wesl?raw";

const TAU = Math.PI * 2;

/** The most blades in one bloom. */
const MAX_SHARDS = 120;
/** Distinct blade outlines. */
const VARIANTS = 3;
/** Distinct flake outlines. */
const FLAKE_VARIANTS = 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();

const _growth = growthParams();
const _shatter = shatterParams();
const _glaze = groundFieldParams();
const _flakeLook = {
  colorA: new THREE.Color(),
  colorB: new THREE.Color(),
  colorEdge: new THREE.Color(),
  colorScene: new THREE.Color(),
  opacity: 1,
  glow: 1,
  rim: 1,
  rimPower: 2.4,
  shade: 1,
  ambient: 0.3,
  fadeStart: 0.6,
  soft: 0.3,
  sceneMix: 0,
  refract: 0.4,
  saturation: 0.35,
};

interface BladeShape {
  sides: number;
  rings: number;
  arc: number;
  taper: number;
  tipCurve: number;
  tipRise: number;
  bulge: number;
  dish: number;
  dishBias: number;
  dishStretch: number;
  ripple: number;
  ripplePitch: number;
  shear: number;
  chip: number;
}

/** 0..1 from a number, so a rebuilt blade is the same blade. */
function hash1(n: number): number {
  const s = Math.sin(n * 127.1) * 43758.5453;
  return s - Math.floor(s);
}

const clampInt = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, Math.round(v)));

/** A shard of volcanic glass on a growth field's unit shape (footprint within 0.5 of the axis on
 * y = 0, the point at y = 1): a conchoidal fracture, in the mesh.
 *
 * Each of the `sides` faces is a grid, `arc` by `rings`, and each vertex inside it is pushed
 * inward by `dish`, weighted by `sin(pi u)` across the face so the push is nothing at both edges:
 * curved faces meeting in sharp edges. The dish is deepest one radius from the point the face was
 * struck at (`u = 0.5, v = dishBias`) and shallows past it, and the rib marks are rings about that
 * same point. Each face owns its vertices, so smooth normals average inside a face and never
 * across an edge. The radius at each height is worked out per bearing, not per face, so the two
 * faces meeting at an edge agree there. */
function createConchoidalGeometry(seed: number, shape: Partial<BladeShape> | null): THREE.BufferGeometry {
  const sides = clampInt(shape?.sides ?? 6, 4, 9);
  const rings = clampInt(shape?.rings ?? 5, 2, 8);
  const arc = clampInt(shape?.arc ?? 3, 2, 6);
  const taper = Math.max(0.01, Math.min(0.9, shape?.taper ?? 0.14));
  const tipCurve = Math.max(0.2, shape?.tipCurve ?? 1.7);
  const tipRise = Math.max(0.01, Math.min(0.6, shape?.tipRise ?? 0.15));
  const bulge = Math.max(0, Math.min(1, shape?.bulge ?? 0.22));
  const dish = Math.max(0, Math.min(0.95, shape?.dish ?? 0.3));
  const dishBias = Math.max(0, Math.min(1, shape?.dishBias ?? 0.18));
  const dishStretch = Math.max(0.1, shape?.dishStretch ?? 1.35);
  const ripple = Math.max(0, Math.min(0.4, shape?.ripple ?? 0.045));
  const ripplePitch = Math.max(0, shape?.ripplePitch ?? 2.6);
  const shear = shape?.shear ?? 0.32;
  const chip = Math.max(0, Math.min(1, shape?.chip ?? 0.3));

  // Where the faces hand over to the point.
  const capBase = 1 - tipRise;

  // The bearings, jittered once and shared by every ring.
  const angles = new Float64Array(sides + 1);
  for (let k = 0; k < sides; k++) {
    const wobble = (hash1(seed * 3.13 + k * 7.7) - 0.5) * (TAU / sides) * 0.55;
    angles[k] = (k / sides) * TAU + wobble;
  }
  angles[sides] = angles[0] + TAU;

  // The radius at every (ring, bearing).
  const radial = new Float64Array((rings + 1) * (sides + 1));
  let widest = 1e-6;
  for (let j = 0; j <= rings; j++) {
    const v = (j / rings) * capBase;
    const body = taper + (1 - taper) * Math.pow(1 - v, tipCurve);
    const swell = 1 + bulge * Math.sin(Math.PI * v);
    const base = 0.5 * body * swell;
    for (let k = 0; k < sides; k++) {
      const r = base * (1 + (hash1(seed * 11.1 + k * 13.7 + j * 3.9) - 0.5) * chip);
      radial[j * (sides + 1) + k] = r;
      if (r > widest) widest = r;
    }
    radial[j * (sides + 1) + sides] = radial[j * (sides + 1)];
  }
  // The widest point of the blade is exactly the unit footprint.
  const norm = 0.5 / widest;
  for (let i = 0; i < radial.length; i++) radial[i] *= norm;

  const positions: number[] = [];
  const index: number[] = [];

  // The faces.
  for (let f = 0; f < sides; f++) {
    const first = positions.length / 3;
    const phase = hash1(seed * 23.9 + f * 5.3);

    for (let j = 0; j <= rings; j++) {
      const v = (j / rings) * capBase;
      const rowA = radial[j * (sides + 1) + f];
      const rowB = radial[j * (sides + 1) + f + 1];
      const dv = (v - dishBias) * dishStretch;

      for (let i = 0; i <= arc; i++) {
        const u = i / arc;
        const across = Math.sin(Math.PI * u);
        const du = (u - 0.5) * 2;
        const d = Math.sqrt(du * du + dv * dv);
        // Deepest one radius out from the blow, shallowing beyond it.
        const bow = d * Math.exp(1 - d) * across;
        const rib = ripple * Math.sin((d * ripplePitch + phase) * TAU) * across;
        const angle = lerp(angles[f], angles[f + 1], u) + shear * v;
        const r = Math.max(0.004, lerp(rowA, rowB, u) * (1 - dish * bow - rib));
        positions.push(Math.cos(angle) * r, v, Math.sin(angle) * r);
      }
    }

    const stride = arc + 1;
    for (let j = 0; j < rings; j++) {
      for (let i = 0; i < arc; i++) {
        const v0 = first + j * stride + i;
        const v1 = v0 + 1;
        const v2 = v0 + stride;
        const v3 = v2 + 1;
        index.push(v0, v1, v2, v1, v3, v2);
      }
    }
  }

  // The point, with vertices of its own: the join to the faces is a hard edge.
  const apex = positions.length / 3;
  positions.push((hash1(seed * 31.7) - 0.5) * taper * 0.5, 1, (hash1(seed * 37.1) - 0.5) * taper * 0.5);

  const capFirst = positions.length / 3;
  let capCount = 0;
  for (let f = 0; f < sides; f++) {
    const phase = hash1(seed * 23.9 + f * 5.3);
    const j = rings;
    const v = capBase;
    const rowA = radial[j * (sides + 1) + f];
    const rowB = radial[j * (sides + 1) + f + 1];
    const dv = (v - dishBias) * dishStretch;
    // `arc` steps, not one more: the last is the next face's first, so the ring closes.
    for (let i = 0; i < arc; i++) {
      const u = i / arc;
      const across = Math.sin(Math.PI * u);
      const du = (u - 0.5) * 2;
      const d = Math.sqrt(du * du + dv * dv);
      const bow = d * Math.exp(1 - d) * across;
      const rib = ripple * Math.sin((d * ripplePitch + phase) * TAU) * across;
      const angle = lerp(angles[f], angles[f + 1], u) + shear * v;
      const r = Math.max(0.004, lerp(rowA, rowB, u) * (1 - dish * bow - rib));
      positions.push(Math.cos(angle) * r, v, Math.sin(angle) * r);
      capCount++;
    }
  }
  for (let i = 0; i < capCount; i++) index.push(apex, capFirst + i, capFirst + ((i + 1) % capCount));

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setIndex(index);
  // Smooth across a shell, hard at every edge.
  geometry.computeVertexNormals();
  return geometry;
}

/** A flake of the same glass, for the break: the same shape with the proportions of something
 * that came off a face. */
function createFlakeGeometry(variant: number): THREE.BufferGeometry {
  return createConchoidalGeometry(71.3 + variant * 13.9, {
    sides: 4 + variant,
    rings: 3,
    arc: 3,
    taper: 0.55,
    tipCurve: 0.9,
    tipRise: 0.3,
    bulge: 0.1,
    dish: 0.55,
    dishBias: 0.3,
    dishStretch: 1.1,
    ripple: 0.06,
    ripplePitch: 2.2,
    shear: 0.1,
    chip: 0.5,
  });
}

/** The glass (the reference's `createObsidianMaterial`): see-through as it breaks, and still
 * hiding what's behind it. */
function obsidianMaterial(): Omit<ShapeOptions, "geometry"> {
  return {
    name: "Obsidian blades",
    source: obsidianWesl,
    blend: "blend",
    lit: true,
    doubleSided: false,
    depthWrite: true,
    uniforms: {
      uColorGlass: new THREE.Color(), uColorDeep: new THREE.Color(), uColorSheen: new THREE.Color(), uColorBleed: new THREE.Color(), uColorHeat: new THREE.Color(),
      uFresnel: 0.85, uFresnelPower: 4.5, uGlint: 2.4, uGlintSharp: 220, uBleed: 0.6, uBleedPower: 2.2, uHeat: 3.2, uHeatBand: 2.4, uBanding: 0.45, uBandScale: 2.2, uEmission: 0.04,
      uGlassRough: 0.07, uGlassMetal: 0, uOpacity: 1,
      ...growthDisruptUniforms(),
    },
  };
}

/** The palette and every shading control from the settings (the reference material's `sync`). */
function syncObsidian(u: Shape["u"]): void {
  const c = settings.obsidian;
  const g = settings.global;

  u.uColorGlass.value.copy(getColor(c.colorGlass));
  u.uColorDeep.value.copy(getColor(c.colorDeep));
  u.uColorSheen.value.copy(getColor(c.colorSheen));
  u.uColorBleed.value.copy(getColor(c.colorBleed));
  u.uColorHeat.value.copy(getColor(c.colorHeat));

  u.uFresnel.value = c.fresnel * g.shaderIntensity;
  u.uFresnelPower.value = c.fresnelPower;
  u.uGlint.value = c.glint * g.glow;
  u.uGlintSharp.value = c.glintSharp;
  u.uBleed.value = c.bleed * g.shaderIntensity;
  u.uBleedPower.value = c.bleedPower;
  u.uHeat.value = c.heat * g.glow;
  u.uHeatBand.value = c.heatBand;
  u.uBanding.value = c.banding * g.shaderIntensity;
  u.uBandScale.value = c.bandScale * g.noiseFrequency;
  u.uEmission.value = c.emission * g.glow;

  u.uGlassRough.value = c.glassRough;
  u.uGlassMetal.value = c.glassMetal;
}

export default class Obsidian extends Ability {
  private field!: GrowthField;
  private flakes!: ShatterField;
  /** The vitrified floor. */
  private glaze!: GroundField;
  private chips!: ParticleSystem;
  private ash!: ParticleSystem;
  private glints!: ParticleSystem;
  private glintEmitter!: RateEmitter;
  /** The geometry's shape controls. */
  private _shape: BladeShape = { sides: 6, rings: 5, arc: 3, taper: 0.14, tipCurve: 1.7, tipRise: 0.15, bulge: 0.22, dish: 0.3, dishBias: 0.18, dishStretch: 1.35, ripple: 0.045, ripplePitch: 2.6, shear: 0.32, chip: 0.3 };
  /** Rolled a cast, so two blooms don't glaze the floor the same. */
  private _seed = 0;
  /** The age the bloom was let go at, or -1. */
  private _bloomAt = -1;
  /** Set at the break. */
  private _broke = false;

  createShaders(): void {
    this._fillShape();

    this.field = new GrowthField(this.group, {
      geometry: (variant, shape) => createConchoidalGeometry(4.7 + variant * 19.3, shape),
      material: obsidianMaterial(),
      shape: this._shape,
      variants: VARIANTS,
      capacity: MAX_SHARDS,
      renderOrder: 2,
    });
    this.field.onBreach = (index, position, radius, height) => this._onBreach(index, position, radius, height);

    this.flakes = new ShatterField(this, { geometry: createFlakeGeometry, variants: FLAKE_VARIANTS, capacity: 192, renderOrder: 6 });

    // Darkened, reflective stone: what a floor looks like after glass was poured over it. The
    // heat is in its colours.
    this.glaze = new GroundField(this.group, { mode: GroundMode.WET, additive: false, renderOrder: 5, name: "obsidian.glaze" });
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Chips of glass, lit by the scene: dark against the flash.
    this.chips = particles.get("obsidian.chips", { capacity: 1400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.3;
    this.chips.uniforms.uEndSize.value = 0.7;
    this.chips.uniforms.uFadeOut.value = 0.65;

    // Ash off the pour.
    this.ash = particles.get("obsidian.ash", { capacity: 1000, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.ash.uniforms.uDrag.value = 1.8;
    this.ash.uniforms.uEndSize.value = 2.8;
    this.ash.uniforms.uSizeIn.value = 0.12;
    this.ash.uniforms.uFadeIn.value = 0.18;
    this.ash.uniforms.uFadeOut.value = 0.35;

    // The sun catching an edge: small and short-lived.
    this.glints = particles.get("obsidian.glints", { capacity: 700, shape: ParticleShape.SOFT, additive: true, softFade: 0.3 });
    this.glints.uniforms.uDrag.value = 2.4;
    this.glints.uniforms.uEndSize.value = 0.1;
    this.glints.uniforms.uSizeIn.value = 0.03;
    this.glints.uniforms.uFadeIn.value = 0.04;
    this.glints.uniforms.uFadeOut.value = 0.5;

    this.glintEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.field.count + this.flakes.count;
  }
  /** The bloom opening plus the hold. */
  get impactDuration(): number {
    const c = settings.obsidian;
    return Math.max(0.1, (c.bloomTime + c.holdTime) * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.1, settings.obsidian.fadeTime);
  }
  /** The zone's radius in metres. */
  get radius(): number {
    return Math.max(0.1, settings.obsidian.zoneRadius);
  }

  /** 0..1 through the ring opening. */
  private _bloom(): number {
    if (this._bloomAt < 0) return 0;
    const c = settings.obsidian;
    return saturate((this.age - this._bloomAt) / Math.max(0.02, c.bloomTime));
  }

  /** 0..1 through the break, once the fade has started. */
  private _break(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / Math.max(0.02, settings.obsidian.breakTime));
  }

  /** The light is the magma, not the glass: it comes up with the bloom and is gone well before
   * the hold ends, so the standing blades are lit by the scene. */
  lightShimmer(): number {
    const c = settings.obsidian;
    if (this.phase === AbilityPhase.TRAVEL) return 0.25 + 0.35 * this.u;
    const bloom = this._bloom();
    const cool = saturate((this.age - this._bloomAt - c.bloomTime) / Math.max(0.05, c.birthFade * 3));
    return Math.max(0.05, bloom * (1 - Easing.inQuad(cool)));
  }

  private _fillShape(): BladeShape {
    const c = settings.obsidian;
    const s = this._shape;
    s.sides = c.faceSides;
    s.rings = c.faceRings;
    s.arc = c.faceArc;
    s.taper = c.tipTaper;
    s.tipCurve = c.tipCurve;
    s.tipRise = c.tipRise;
    s.bulge = c.bulge;
    s.dish = c.dish;
    s.dishBias = c.dishBias;
    s.dishStretch = c.dishStretch;
    s.ripple = c.ripple;
    s.ripplePitch = c.ripplePitch;
    s.shear = c.shear;
    s.chip = c.chip;
    return s;
  }

  private _fillGrowth(): typeof _growth {
    const c = settings.obsidian;
    const p = _growth;
    const R = this.radius;

    this._centrePoint(_centre);

    p.layout = GrowthLayout.ZONE;
    p.origin = this.origin;
    p.direction = this.direction;
    p.side = this.side;
    p.length = this.length;
    p.centre = _centre;
    p.radius = R * c.ringOuter;
    p.innerRadius = Math.min(R * c.ringOuter, R * c.ringInner);
    p.radialCurve = c.radialCurve;
    p.radialJitter = c.radialJitter;
    p.angleJitter = c.angleJitter;
    p.clusterRadius = c.clusterRadius;

    p.heightNear = c.heightNear;
    p.height = c.bladeHeight;
    p.heightCurve = c.heightCurve;
    p.heightJitter = c.heightJitter;
    p.crown = c.crown;
    p.crownPower = c.crownPower;
    p.peak = c.peak;
    p.rubble = c.rubble;
    p.rubbleScale = c.rubbleScale;
    p.rubbleSpread = c.rubbleSpread;

    p.radiusNear = c.bladeRadius;
    p.radius2 = c.bladeRadius2;
    p.radiusCurve = c.radiusCurve;
    p.radiusJitter = c.radiusJitter;

    p.lean = c.lean;
    p.leanJitter = c.leanJitter;
    p.leanRamp = c.leanRamp;
    p.leanOutward = c.leanOutward;
    p.leanForward = c.leanForward;
    p.twist = c.twist;
    p.tilt = c.tilt;

    p.riseTime = c.riseTime;
    p.riseOvershoot = c.riseOvershoot;
    p.settle = c.settle;
    p.springRate = c.springRate;
    p.emergeSink = c.emergeSink;
    p.birthScale = c.birthScale;
    p.birthFade = c.birthFade;
    p.breachAt = c.breachAt;
    p.sinkDepth = c.sinkDepth;

    p.randomness = settings.global.randomness;
    return p;
  }

  private _fillShatter(): typeof _shatter {
    const c = settings.obsidian;
    const p = _shatter;

    this._centrePoint(_centre);

    p.layout = ShatterLayout.ZONE;
    p.origin = this.origin;
    p.direction = this.direction;
    p.side = this.side;
    p.length = this.length;
    p.centre = _centre;
    p.radius = this.radius * c.ringOuter;

    p.spawnRadius = c.flakeSpawnRadius;
    p.spawnHeight = c.flakeSpawnHeight;

    p.speed = c.flakeSpeed;
    p.speedJitter = c.flakeSpeedJitter;
    p.spread = c.flakeSpread;
    p.upBias = c.flakeUp;
    p.inherit = null;
    p.inheritScale = 1;

    p.gravity = c.flakeGravity;
    p.drag = c.flakeDrag;

    p.size = c.flakeSize;
    p.sizeJitter = c.flakeJitter;
    p.shrink = c.flakeShrink;
    p.shrinkPower = c.flakeShrinkPower;
    p.spin = c.flakeSpin;
    p.spinJitter = c.flakeSpinJitter;

    p.lifetime = c.flakeLife;
    p.floor = c.flakeFloor;
    p.floorSpin = c.flakeFloorSpin;

    p.randomness = settings.global.randomness;
    return p;
  }

  /** The glaze: `grow`, 0..1, spreading outward; `fade`, 0..1, over the lot. */
  private _fillGlaze(grow: number, fade: number): typeof _glaze {
    const c = settings.obsidian;
    const g = settings.global;
    const p = _glaze;

    this._centrePoint(_centre);

    p.centre = _centre;
    // The field's own +z is downrange, so its turn is the cast's bearing.
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.glazeHeight;
    p.radius = this.radius * Math.max(0.05, c.glazeSpan);

    p.grow = grow;
    p.recede = 0;
    p.fade = fade;
    p.seed = this._seed;

    p.edge = c.glazeEdge;
    p.ragged = c.glazeRagged;
    p.raggedScale = c.glazeRaggedScale;
    p.warp = c.glazeWarp;

    p.relief = c.glazeRelief;
    p.normalStep = c.glazeNormalStep;
    p.ambient = c.glazeAmbient;
    p.wrap = c.glazeWrap;
    p.specular = c.glazeSpecular;
    p.gloss = c.glazeGloss;
    p.parallax = c.glazeParallax;

    p.detail = c.glazeDetail;
    p.flow = c.glazeFlow;
    p.sharp = c.glazeSharp;

    p.additive = false;
    p.emissive = c.glazeEmissive * g.glow;
    p.opacity = c.glazeOpacity;
    p.colorBase = c.colorGlazeBase;
    p.colorEdge = c.colorGlazeEdge;
    p.colorGlow = c.colorGlazeGlow;
    p.colorDeep = c.colorGlazeDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
    return p;
  }

  /** The zone's centre, on the floor. */
  private _centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** The three particle systems' looks, the flakes' look and the glass. `fade`: 0..1 on the
   * blades' opacity. */
  private _syncLooks(fade: number): void {
    const c = settings.obsidian;
    const g = settings.global;

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = c.chipLifetime * 0.5 * g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;

    this.ash.setGradient(getColor(c.colorAshA), getColor(c.colorAshB), getColor(c.colorAshC), getColor(c.colorAshD));
    this.ash.uniforms.uGravity.value.set(0, c.ashRise, 0);
    this.ash.uniforms.uSizeScale.value = c.ashSize * g.particleSize;
    this.ash.uniforms.uLifeScale.value = c.ashLifetime * 0.5 * g.particleLifetime;
    this.ash.uniforms.uSpeedScale.value = c.ashSpeed * g.particleSpeed;
    this.ash.uniforms.uOpacity.value = c.ashOpacity * g.opacity;
    this.ash.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.glints.setGradient(getColor(c.colorGlintA), getColor(c.colorGlintB), getColor(c.colorGlintC), getColor(c.colorGlintD));
    this.glints.uniforms.uGravity.value.set(0, c.glintRise, 0);
    this.glints.uniforms.uSizeScale.value = c.glintSize * g.particleSize * 7;
    this.glints.uniforms.uLifeScale.value = c.glintLifetime * 0.5 * g.particleLifetime;
    this.glints.uniforms.uSpeedScale.value = g.particleSpeed;
    this.glints.uniforms.uOpacity.value = g.opacity;
    this.glints.uniforms.uGlow.value = c.glint * 0.4 * g.glow;

    _flakeLook.colorA.copy(getColor(c.colorFlakeA));
    _flakeLook.colorB.copy(getColor(c.colorFlakeB));
    _flakeLook.colorEdge.copy(getColor(c.colorFlakeEdge));
    _flakeLook.colorScene.copy(getColor(c.colorFlakeScene));
    _flakeLook.opacity = c.flakeOpacity * g.opacity;
    _flakeLook.glow = c.flakeGlow * g.glow;
    _flakeLook.rim = c.flakeRim;
    _flakeLook.rimPower = c.flakeRimPower;
    _flakeLook.shade = c.flakeShade;
    _flakeLook.ambient = c.flakeAmbient;
    _flakeLook.fadeStart = c.flakeFadeStart;
    _flakeLook.soft = c.flakeSoft;
    _flakeLook.sceneMix = c.flakeSceneMix;
    _flakeLook.refract = c.flakeRefract;
    _flakeLook.saturation = c.flakeSaturation;
    this.flakes.sync(_flakeLook);

    syncObsidian(this.field.u);
    this.field.u.uOpacity.value = c.glassOpacity * g.opacity * fade;
  }

  onSpawn(): void {
    const c = settings.obsidian;

    this.glintEmitter.reset();
    this._bloomAt = -1;
    this._broke = false;
    this._seed = rand() * 100;

    this.field.clear();
    this.field.plant(Math.min(MAX_SHARDS, Math.round(c.shards)), c.clusterShare);
    this.flakes.clear();
    this.glaze.setVisible(true);

    this._syncLooks(1);
    this.glaze.update(this._fillGlaze(0, 1));
    this.field.update(this.age, this._fillGrowth(), 0);
  }

  /** A blade breaking the surface: chips, ash, and one glint at the tip while it is still its
   * own light. */
  private _onBreach(_index: number, position: THREE.Vector3, radius: number, height: number): void {
    const c = settings.obsidian;
    const g = settings.global;
    const time = frame.uTime.value;

    _pos.copy(position);
    _pos.y = 0.05;
    _emit.position = _pos;
    _emit.radius = radius * 1.4;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.chipSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.75;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.chipLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 9;
    _emit.tint = null;
    _emit.time = time;
    this.chips.emit(Math.round(c.breachChips * g.particleCount), _emit);

    _emit.radius = radius * 2;
    _emit.speed = c.ashSpeed;
    _emit.spread = 0.9;
    _emit.size = 0.7;
    _emit.life = c.ashLifetime;
    _emit.spin = 0.3;
    this.ash.emit(Math.round(c.breachAsh * g.particleCount), _emit);

    _pos.copy(position);
    _pos.y = height * 0.85;
    _emit.position = _pos;
    _emit.radius = radius * 0.6;
    _emit.speed = c.glintSpeed;
    _emit.spread = 1.0;
    _emit.size = 0.08;
    _emit.life = c.glintLifetime;
    _emit.spin = 0;
    this.glints.emit(Math.max(1, Math.round(2 * g.particleCount)), _emit);
  }

  /** Sparkles off the standing glass, on the blades themselves. */
  private _glintFx(dt: number, scale: number): void {
    const c = settings.obsidian;
    const g = settings.global;
    const count = Math.round(this.glintEmitter.tick(dt, c.glintRate * scale) * g.particleCount);
    if (count <= 0) return;

    const p = this._fillGrowth();
    const live = Math.max(1, this.field.count);
    const pick = Math.floor(rand() * live) % live;
    this.field.tipOf(pick, p, _pos);
    _pos.y *= 0.55 + 0.45 * rand();

    _emit.position = _pos;
    _emit.radius = this.field.radiusOf(pick, p) * 1.2;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.glintSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.07;
    _emit.sizeVariance = 0.8;
    _emit.life = c.glintLifetime;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.glints.emit(count, _emit);
  }

  /** The break: one burst of flakes, one jolt, one cloud of ash. */
  private _shatterFx(): void {
    const c = settings.obsidian;
    const g = settings.global;
    const time = frame.uTime.value;

    this.flakes.burst(this.age, Math.round(c.flakes * g.particleCount), 1, 0);

    this._centrePoint(_pos);
    _pos.y = Math.max(0.1, c.flakeSpawnHeight * 0.6);
    _emit.position = _pos;
    _emit.radius = this.radius * c.ringOuter;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.chipSpeed * 1.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.8;
    _emit.life = c.chipLifetime * 1.2;
    _emit.lifeVariance = 0.55;
    _emit.spin = 12;
    _emit.tint = null;
    _emit.time = time;
    this.chips.emit(Math.round(c.breakChips * g.particleCount), _emit);

    _emit.speed = c.ashSpeed * 1.6;
    _emit.size = 1.1;
    _emit.life = c.ashLifetime;
    _emit.spin = 0.4;
    this.ash.emit(Math.round(c.breakAsh * g.particleCount), _emit);

    this.ctx.shake.add(c.breakShake * g.explosionIntensity);
  }

  onTravel(dt: number): void {
    const c = settings.obsidian;

    this._syncLooks(1);
    this.field.syncGeometry(this._fillShape());
    this.field.update(this.age, this._fillGrowth(), 0);
    this.flakes.update(this.age, this._fillShatter());

    // The pour runs out ahead of the bloom, as far along as the front is.
    this.glaze.update(this._fillGlaze(this.u, 1));

    this.ctx.shake.rumble(c.rumble * this.u, dt);
  }

  onImpact(): void {
    const c = settings.obsidian;
    const g = settings.global;

    this._bloomAt = this.age;
    this._broke = false;

    this.ctx.shake.add(c.bloomShake * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  onFade(dt: number, _t: number): void {
    const c = settings.obsidian;

    const bloom = this._bloom();
    const broke = this._break();

    // The blades keep their opacity until the break and then lose it fast.
    const solid = broke <= 0 ? 1 : 1 - Easing.inCubic(broke);

    this._syncLooks(solid);
    this.field.syncGeometry(this._fillShape());

    // From the centre out, on the clock the ring opens on.
    this.field.triggerRadial(this.age, bloom, c.riseStagger, false, true);
    this.field.update(this.age, this._fillGrowth(), broke);

    if (this.phase !== AbilityPhase.FADE) {
      this._broke = false;
    } else if (!this._broke) {
      this._broke = true;
      this._shatterFx();
    }
    this.flakes.update(this.age, this._fillShatter());

    // The glaze outlives the glass: the floor stays vitrified through the fade and goes with the
    // cast.
    this.glaze.update(this._fillGlaze(1, this.phase === AbilityPhase.FADE ? 1 - saturate(this.fadeTime / this.fadeDuration) : 1));

    // The light sits at the middle of the ring, at blade height.
    this._centrePoint(this.position);
    this.position.y = Math.max(0.2, c.bladeHeight * 0.5);

    this._glintFx(dt, solid * (0.35 + 0.65 * bloom));
  }

  onDestroy(): void {
    this.field.clear();
    this.flakes.clear();
    this.glaze.clearMarks();
    this.glaze.setVisible(false);
    this._bloomAt = -1;
    this._broke = false;
  }

  dispose(): void {
    this.field.dispose();
    this.flakes.dispose();
    this.glaze.dispose();
    super.dispose();
  }
}
