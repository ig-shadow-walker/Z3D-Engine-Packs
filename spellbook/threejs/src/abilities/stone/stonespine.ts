// Stone Spine: plates, not spikes. A heave front runs the aimed line and slabs of floor tear
// loose behind it, each hinged along one edge: it doesn't rise, it swings, so the face that comes
// up is the one that was underground. Grit slides off the tilted tops toward the hinge, dust
// breaks out of the seam; the field holds, then the plates drop back flat and sink (the
// reference's StonespineAbility.js).
//
// The hinge is the instance's own turn, not a shader: the slab's pivot edge is on the instance's
// origin, so swinging about a line in the world is an ordinary rotation applied after the plate's
// three sizes.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, clamp, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GrowthField, GrowthLayout, growthParams, type GrowthParams, growthDisruptUniforms } from "../../vfx/growth_field";
import type { Shape, ShapeOptions } from "../../wesl";
import slabWesl from "./stonespine.wesl?raw";

const TAU = Math.PI * 2;

/** The most plates a cast. */
const MAX_SLABS = 96;
/** Distinct slab outlines. */
const SLAB_VARIANTS = 3;
/** How many points one frame's sand is split between, so it isn't a hose. */
const SAND_BATCHES = 4;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hinge = new THREE.Vector3();
const _tip = new THREE.Vector3();
const _axis = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _yaw = new THREE.Quaternion();
const _swing = new THREE.Quaternion();
const _scale = new THREE.Vector3();

interface SlabShape {
  edgeSamples: number;
  ragged: number;
  chamfer: number;
  topInset: number;
  tear: number;
}

/** A growth field's measurements plus the hinge's, which the field has never heard of. */
type SlabParams = GrowthParams & {
  slabThickness?: number;
  slabThicknessJitter?: number;
  hingeAngle?: number;
  hingeJitter?: number;
  hingeAlign?: number;
  hingeShift?: number;
  heave?: number;
  burial?: number;
  slabRetract?: number;
};

/** One chunky irregular quad prism, hinged on its own origin. Not a growth field's usual unit
 * shape: x runs 0 on the hinge edge to 1 at the far edge (scaled by the reach), y 0 on the torn
 * underside to 1 on the dressed top face (the thickness), z -0.5..0.5 along the hinge (the
 * width). The hinge edge is one straight segment: it's a fracture, and a ragged one would rock
 * the plate on its corners. */
function createSlabGeometry(variant: number, shape: SlabShape | null): THREE.BufferGeometry {
  const s = shape ?? ({} as Partial<SlabShape>);
  const samples = Math.max(6, Math.min(22, Math.round(s.edgeSamples ?? 12)));
  const ragged = Math.max(0, s.ragged ?? 0.3);
  const chamfer = clamp(s.chamfer ?? 0.18, 0, 0.6);
  const inset = clamp(s.topInset ?? 0.16, 0, 0.5);
  const tear = clamp(s.tear ?? 0.36, 0, 0.9);
  const seed = 4.1 + variant * 19.7;

  // The outline, walked from one hinge corner round to the other.
  const px = new Float64Array(samples);
  const pz = new Float64Array(samples);
  for (let i = 0; i < samples; i++) {
    const t = i / (samples - 1);
    let x;
    let z;
    if (t < 0.36) {
      x = t / 0.36;
      z = -0.5;
    } else if (t < 0.64) {
      x = 1;
      z = -0.5 + (t - 0.36) / 0.28;
    } else {
      x = 1 - (t - 0.64) / 0.36;
      z = 0.5;
    }

    // A jitter on each axis, not a push off the centre: that would round the corners off.
    x += (hash11(seed * 3.7 + i * 5.31) - 0.5) * ragged * 0.34;
    z += (hash11(seed * 9.13 + i * 2.87) - 0.5) * ragged * 0.3;

    // The two hinge corners are pinned.
    if (i === 0 || i === samples - 1) x = 0;
    px[i] = Math.max(0, x);
    pz[i] = z;
  }

  let cx = 0;
  let cz = 0;
  for (let i = 0; i < samples; i++) {
    cx += px[i];
    cz += pz[i];
  }
  cx /= samples;
  cz /= samples;

  // Three rings: torn bottom, shoulder, inset top.
  const shoulderY = 1 - chamfer;
  const shrink = Math.min(0.45, inset * chamfer * 1.8);

  const by = new Float64Array(samples);
  const tx = new Float64Array(samples);
  const tz = new Float64Array(samples);
  for (let i = 0; i < samples; i++) {
    // The underside is ragged, except along the hinge, which stays flat on the floor.
    const hold = Math.min(1, px[i] / 0.3);
    by[i] = tear * hash11(seed * 13.9 + i * 7.13) * hold;
    tx[i] = lerp(px[i], cx, shrink);
    tz[i] = lerp(pz[i], cz, shrink);
  }

  const positions: number[] = [];
  const push = (x: number, y: number, z: number) => positions.push(x, y, z);
  for (let i = 0; i < samples; i++) {
    const j = (i + 1) % samples;
    // The flank: torn underside up to the shoulder.
    push(px[i], by[i], pz[i]);
    push(px[i], shoulderY, pz[i]);
    push(px[j], shoulderY, pz[j]);
    push(px[i], by[i], pz[i]);
    push(px[j], shoulderY, pz[j]);
    push(px[j], by[j], pz[j]);
    // The bevel: shoulder out to the inset top rim.
    push(px[i], shoulderY, pz[i]);
    push(tx[i], 1, tz[i]);
    push(tx[j], 1, tz[j]);
    push(px[i], shoulderY, pz[i]);
    push(tx[j], 1, tz[j]);
    push(px[j], shoulderY, pz[j]);
  }

  const bottomY = tear * 0.5;
  for (let i = 0; i < samples; i++) {
    const j = (i + 1) % samples;
    // The top face, then the underside.
    push(cx, 1, cz);
    push(tx[j], 1, tz[j]);
    push(tx[i], 1, tz[i]);
    push(cx, bottomY, cz);
    push(px[i], by[i], pz[i]);
    push(px[j], by[j], pz[j]);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  return geometry;
}

/** The plates' material (the reference's `createSlabMaterial`): solid stone, one face of each
 * wall. */
function slabMaterial(): Omit<ShapeOptions, "geometry"> {
  return {
    name: "Stonespine slabs",
    source: slabWesl,
    blend: "opaque",
    lit: true,
    doubleSided: false,
    uniforms: {
      uColorFace: new THREE.Color(), uColorFlank: new THREE.Color(), uColorSoil: new THREE.Color(), uColorSoilDeep: new THREE.Color(), uColorDust: new THREE.Color(),
      uSoilLine: 0.74, uSoilBlur: 0.2, uSoilSmear: 0.3, uGrain: 0.55, uGrainScale: 3.2, uSpeckle: 0.5, uSpeckleScale: 24, uDamp: 0.45, uDustFilm: 0.4,
      uRim: 0.5, uRimPower: 2.6, uRoughFace: 0.82, uRoughSoil: 0.98, uBirthDust: 0.9, uGlow: 1.0,
      ...growthDisruptUniforms(),
    },
  };
}

/** The palette and every shading control from the settings (the reference material's `sync`). */
function syncSlab(u: Shape["u"]): void {
  const c = settings.stonespine;
  const g = settings.global;

  u.uColorFace.value.copy(getColor(c.colorFace));
  u.uColorFlank.value.copy(getColor(c.colorFlank));
  u.uColorSoil.value.copy(getColor(c.colorSoil));
  u.uColorSoilDeep.value.copy(getColor(c.colorSoilDeep));
  u.uColorDust.value.copy(getColor(c.colorDust));

  u.uSoilLine.value = c.soilLine;
  u.uSoilBlur.value = c.soilBlur;
  u.uSoilSmear.value = c.soilSmear;
  u.uGrain.value = c.grain * g.shaderIntensity;
  u.uGrainScale.value = c.grainScale * g.noiseFrequency;
  u.uSpeckle.value = c.speckle * g.shaderIntensity;
  u.uSpeckleScale.value = c.speckleScale * g.noiseFrequency;
  u.uDamp.value = c.damp;
  u.uDustFilm.value = c.dustFilm;
  u.uRim.value = c.rim * g.fresnel;
  u.uRimPower.value = c.rimPower;
  u.uRoughFace.value = c.roughFace;
  u.uRoughSoil.value = c.roughSoil;
  u.uBirthDust.value = c.birthDust;
  u.uGlow.value = c.glow * g.glow;
}

/** A growth field whose instances swing on a hinge where the field's own would slide up (the
 * reference's `SlabField`): it keeps the planting, the front, the stagger, the springy overshoot
 * and the records, and places the instances itself. The field's height is the plate's reach, its
 * radius half the plate's width, its emergence the swing, and its position the plate's site: the
 * hinge sits `hingeShift` reaches behind it. */
class SlabField extends GrowthField {
  /** The swing of the last plate resolved, radians. */
  private _theta = 0;
  /** Its reach, thickness and half-width, in metres. */
  private _reach = 1;
  private _thick = 0.2;
  private _half = 0.5;

  /** Works out one plate's frame into `_hinge` (the point it pivots about), `_tip` (the flat
   * bearing its far edge points along before the swing) and `_axis` (the hinge line). Gives the
   * swing in radians. */
  private _resolveFrame(index: number, now: number, p: SlabParams): number {
    const record = this.records[index];
    const jitter = p.randomness ?? 1;
    const direction = p.direction ?? _up;

    // Each plate's own bearing, blended toward the cast's heading as vectors (angles wrap).
    const bearing = record.yaw * TAU;
    _tip.set(Math.cos(bearing), 0, Math.sin(bearing));
    const align = saturate(p.hingeAlign ?? 0);
    if (align > 0) {
      _tip.x = lerp(_tip.x, direction.x, align);
      _tip.z = lerp(_tip.z, direction.z, align);
      _tip.y = 0;
    }
    if (_tip.lengthSq() < 1e-8) _tip.copy(direction);
    _tip.normalize();

    // -(up × tip): the sign that makes a positive swing lift the far edge.
    _axis.set(-_tip.z, 0, _tip.x);

    this._reach = this.heightOf(index, p);
    this._half = this.radiusOf(index, p);
    this._thick = Math.max(0.01, (p.slabThickness ?? 0.2) * (1 + record.radiusRoll * (p.slabThicknessJitter ?? 0) * jitter));

    const emerge = this.emergenceOf(index, now, p);
    const settled = Math.min(1, Math.max(0, emerge));

    // The swing rides the raw emergence, overshoot included, so the plate rocks past its angle
    // and back as it slams home.
    let theta = (p.hingeAngle ?? 0.9) * Math.max(0, emerge) * (1 + record.leanRoll * (p.hingeJitter ?? 0) * jitter);

    const retract = saturate(p.slabRetract ?? 0);
    if (retract > 0) theta *= 1 - saturate(retract * 1.6);

    this.positionOf(index, p, _hinge);
    _hinge.addScaledVector(_tip, -this._reach * (p.hingeShift ?? 0));
    _hinge.y += (p.heave ?? 0) * Math.max(0, emerge) - (1 - settled) * (this._thick + (p.burial ?? 0.4));
    if (retract > 0) _hinge.y -= Easing.inCubic(retract) * (this._thick + (p.sinkDepth ?? 0.4) + (p.heave ?? 0));

    this._theta = Math.max(0, theta);
    return this._theta;
  }

  /** A point on a plate's top face and the way rubble slides off it. `u`: 0 at the hinge, 1 at
   * the far edge. The slide is the downhill tangent of the tilted face, which points back toward
   * the hinge. Gives the swing in radians, or -1 while the plate is buried. */
  sampleTop(index: number, u: number, now: number, p: SlabParams, outPoint: THREE.Vector3, outSlide: THREE.Vector3): number {
    if (index < 0 || index >= this.count) return -1;
    if (this.emergenceOf(index, now, p) < 0) return -1;

    const theta = this._resolveFrame(index, now, p);
    const cos = Math.cos(theta);
    const sin = Math.sin(theta);

    const along = this._reach * saturate(u);
    outPoint.copy(_hinge);
    outPoint.addScaledVector(_tip, along * cos - this._thick * sin);
    outPoint.y += along * sin + this._thick * cos;

    outSlide.copy(_tip).multiplyScalar(-cos);
    outSlide.y = -sin;
    if (outSlide.lengthSq() < 1e-8) outSlide.set(0, -1, 0);
    outSlide.normalize();
    return theta;
  }

  /** Places every plate: the unit prism scaled to metres, yawed so its +x lies along the plate's
   * bearing, swung about the hinge line, and put where the hinge belongs. */
  update(now: number, p: SlabParams, retract = 0): void {
    const birthFade = Math.max(0.02, p.birthFade ?? 0.18);
    p.slabRetract = retract;

    for (let i = 0; i < this.count; i++) {
      const record = this.records[i];
      const emerge = this.emergenceOf(i, now, p);

      if (emerge < 0) {
        // Still buried: out of view.
        this.parkInstance(i);
        continue;
      }

      const theta = this._resolveFrame(i, now, p);
      const settled = Math.min(1, emerge);
      const scale = lerp(p.birthScale ?? 0.86, 1, settled);

      _yaw.setFromAxisAngle(_up, Math.atan2(-_tip.z, _tip.x));
      _swing.setFromAxisAngle(_axis, theta);
      _swing.multiply(_yaw);

      _scale.set(this._reach, this._thick, this._half * 2).multiplyScalar(scale);
      this.placeInstance(i, _hinge, _swing, _scale, saturate(1 - (now - record.eruptTime) / birthFade));

      // The moment the plate cracks the floor.
      if (!record.breached && emerge > (p.breachAt ?? 0.25)) {
        record.breached = true;
        if (this.onBreach) this.onBreach(i, _hinge, this._half, this._reach);
      }
    }
    this.commitPlaced();
  }
}

export default class Stonespine extends Ability {
  private field!: SlabField;
  private dust!: ParticleSystem;
  private grit!: ParticleSystem;
  private sand!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;
  private sandEmitter!: RateEmitter;
  /** The geometry's shape controls. */
  private _shape: SlabShape = { edgeSamples: 12, ragged: 0.3, chamfer: 0.18, topInset: 0.16, tear: 0.36 };
  /** The field's measurements, filled from the settings every frame. */
  private _growth: SlabParams = growthParams();
  private _sandPoint = new THREE.Vector3();
  private _sandSlide = new THREE.Vector3();

  createShaders(): void {
    this._readShape();
    this._growth.layout = GrowthLayout.LINE;

    this.field = new SlabField(this.group, {
      geometry: createSlabGeometry,
      material: slabMaterial(),
      shape: this._shape,
      variants: SLAB_VARIANTS,
      capacity: MAX_SLABS,
      renderOrder: 2,
    });
    this.field.onBreach = (index, position, half, reach) => this._breachFx(index, position, half, reach);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // The rolling ground dust: not additive, so it hides what's behind it.
    this.dust = particles.get("stonespine.dust", { capacity: 2600, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.dust.uniforms.uDrag.value = 2.1;
    this.dust.uniforms.uEndSize.value = 3.6;
    this.dust.uniforms.uSizeIn.value = 0.12;
    this.dust.uniforms.uFadeIn.value = 0.15;
    this.dust.uniforms.uFadeOut.value = 0.32;

    // Chips thrown out of the seam, lit by the scene.
    this.grit = particles.get("stonespine.grit", { capacity: 2000, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.24;
    this.grit.uniforms.uEndSize.value = 0.85;
    this.grit.uniforms.uFadeOut.value = 0.7;

    // The fine stuff that slides off the tilted top faces.
    this.sand = particles.get("stonespine.sand", { capacity: 2200, shape: ParticleShape.SOFT, additive: false, curl: true, softFade: 0.5 });
    this.sand.uniforms.uDrag.value = 1.2;
    this.sand.uniforms.uEndSize.value = 0.5;
    this.sand.uniforms.uSizeIn.value = 0.06;
    this.sand.uniforms.uFadeIn.value = 0.05;
    this.sand.uniforms.uFadeOut.value = 0.45;

    this.dustEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
    this.sandEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.field.count;
  }
  get impactDuration(): number {
    return Math.max(0.2, settings.stonespine.lifetime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    const c = settings.stonespine;
    return Math.max(0.2, c.sinkDelay + c.sinkTime);
  }
  /** Stone doesn't gutter: a slow settle on the dust's light. */
  lightShimmer(): number {
    return 0.92 + 0.08 * Math.sin(this.age * 4.1);
  }

  /** The geometry's shape controls from the settings. */
  private _readShape(): SlabShape {
    const c = settings.stonespine;
    const s = this._shape;
    s.edgeSamples = c.edgeSamples;
    s.ragged = c.ragged;
    s.chamfer = c.chamfer;
    s.topInset = c.topInset;
    s.tear = c.tear;
    return s;
  }

  /** The field's measurements from the settings. Its `height` is the plate's reach and its
   * `radius` half the plate's width across the hinge. */
  private _readGrowth(): SlabParams {
    const c = settings.stonespine;
    const g = settings.global;
    const p = this._growth;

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

    p.heightNear = c.reachNear;
    p.height = c.reach;
    p.heightCurve = c.reachCurve;
    p.heightJitter = c.reachJitter;
    p.minHeight = c.minReach;
    p.crown = c.crown;
    p.crownPower = c.crownPower;
    p.peak = c.peak;
    p.peakWidth = c.peakWidth;
    p.rubble = c.rubble;
    p.rubbleScale = c.rubbleScale;
    p.rubbleSpread = c.rubbleSpread;

    p.radiusNear = c.plateWidth;
    p.radius2 = c.plateWidthFar;
    p.radiusCurve = c.plateWidthCurve;
    p.radiusJitter = c.plateWidthJitter;
    p.minRadius = c.minWidth;

    p.riseTime = c.riseTime;
    p.riseOvershoot = c.riseOvershoot;
    p.settle = c.settle;
    p.springRate = c.springRate;
    p.birthScale = c.birthScale;
    p.birthFade = c.birthFade;
    p.breachAt = c.breachAt;
    p.sinkDepth = c.sinkDepth;

    p.randomness = g.randomness;

    // The hinge.
    p.slabThickness = c.thickness;
    p.slabThicknessJitter = c.thicknessJitter;
    p.hingeAngle = c.hingeAngle;
    p.hingeJitter = c.hingeJitter;
    p.hingeAlign = c.hingeAlign;
    p.hingeShift = c.hingeShift;
    p.heave = c.heave;
    p.burial = c.burial;
    return p;
  }

  /** The palette and every shading control, and the three particle systems' looks. */
  private _syncUniforms(): void {
    const c = settings.stonespine;
    const g = settings.global;

    syncSlab(this.field.u);
    this.field.syncGeometry(this._readShape());

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;

    this.sand.setGradient(getColor(c.colorSandA), getColor(c.colorSandB), getColor(c.colorSandC), getColor(c.colorSandD));
    this.sand.uniforms.uGravity.value.set(0, c.sandFall, 0);
    this.sand.uniforms.uSizeScale.value = c.sandSize * g.particleSize * 7;
    this.sand.uniforms.uLifeScale.value = c.sandLifetime * 0.5 * g.particleLifetime;
    this.sand.uniforms.uSpeedScale.value = c.sandSpeed * g.particleSpeed;
    this.sand.uniforms.uOpacity.value = g.opacity;
    this.sand.uniforms.uTurbulence.value = c.sandTurbulence * g.turbulence;
  }

  onSpawn(): void {
    const c = settings.stonespine;

    this.dustEmitter.reset();
    this.gritEmitter.reset();
    this.sandEmitter.reset();

    // The cast's dice: which plate goes where and which way each one falls.
    this.field.plant(Math.round(c.slabCount), c.clusterShare);

    this._syncUniforms();
    this.field.update(this.age, this._readGrowth(), 0);
  }

  /** The seam opening: a puff of dust out of the crack, chips off the lip, a fracture mark and a
   * ring hugging the ground. It lands on the hinge line: the gap the plate left. */
  private _breachFx(index: number, position: THREE.Vector3, half: number, reach: number): void {
    const c = settings.stonespine;
    const g = settings.global;
    const time = frame.uTime.value;

    _pos.copy(position);
    _pos.y = 0.06;

    _emit.position = _pos;
    _emit.radius = half * 0.9;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.25).setY(1).normalize();
    _emit.speed = c.gritSpeed;
    _emit.speedVariance = 0.75;
    _emit.spread = 0.8;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.7;
    _emit.life = c.gritLifetime;
    _emit.lifeVariance = 0.45;
    _emit.spin = 8;
    _emit.tint = null;
    _emit.time = time;
    this.grit.emit(Math.round(c.breachGrit * g.particleCount), _emit);

    _emit.radius = half * 1.2;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 1.0;
    _emit.size = 0.75;
    _emit.sizeVariance = 0.5;
    _emit.life = c.dustLifetime * 0.8;
    _emit.spin = 0.4;
    this.dust.emit(Math.round(c.breachDust * g.particleCount), _emit);

    // Only a share of the plates mark the floor: forty fracture marks on one another would be
    // one flat black smear.
    if (hash11(index * 7.31 + 1.7) < 0.55) {
      this.ctx.decals.spawn(DecalType.CRACK, _pos, {
        radius: c.crackRadius * (0.7 + reach * 0.12),
        life: c.crackLife,
        width: c.crackWidth,
        intensity: c.crackIntensity,
        colorA: getColor(c.colorCrack),
        colorB: getColor(c.colorCrackEdge),
        height: 0.014,
      });
    }
    if (hash11(index * 3.97 + 11.3) < 0.4) {
      this.ctx.decals.spawn(DecalType.DUSTRING, _pos, {
        radius: c.ringRadius,
        life: c.ringLife,
        intensity: 0.8,
        colorA: getColor(c.colorRingA),
        colorB: getColor(c.colorRingB),
        height: 0.018,
      });
    }
  }

  /** What the field sheds as it goes: dust and chips along the travelling front, and sand running
   * downhill off the plates that are already over. `scale`: 0..1, thinned out once the field is
   * only standing. */
  private _fieldFx(dt: number, scale: number): void {
    const c = settings.stonespine;
    const g = settings.global;
    const time = frame.uTime.value;
    const reach = this.phase === AbilityPhase.TRAVEL ? Math.max(0.02, this.u) : 1;

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (dustCount > 0) {
      this.pointAt(rand() * reach, _pos).setY(0.12);
      _emit.position = _pos;
      _emit.radius = lerp(c.widthNear, c.width, reach) * 0.9;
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
      this.dust.emit(dustCount, _emit);
    }

    const gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate * scale) * g.particleCount);
    if (gritCount > 0) {
      this.pointAt(rand() * reach, _pos).setY(0.08);
      _emit.position = _pos;
      _emit.radius = lerp(c.widthNear, c.width, reach) * 0.7;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.3).setY(1).normalize();
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.85;
      _emit.size = 0.1;
      _emit.life = c.gritLifetime;
      _emit.spin = 9;
      _emit.time = time;
      this.grit.emit(gritCount, _emit);
    }

    // Rubble sliding off the top faces.
    let sandCount = Math.round(this.sandEmitter.tick(dt, c.sandRate * scale) * g.particleCount);
    const live = this.field.count;
    if (sandCount > 0 && live > 0) {
      const p = this._growth;
      const batches = Math.min(sandCount, SAND_BATCHES);
      const per = Math.ceil(sandCount / batches);

      _emit.speedVariance = 0.6;
      _emit.spread = 0.45;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.6;
      _emit.life = c.sandLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.time = time;

      while (sandCount > 0) {
        const index = Math.floor(rand() * live);
        const theta = this.field.sampleTop(index, randRange(0.25, 1), this.age, p, this._sandPoint, this._sandSlide);
        // A plate that has barely moved has nothing to shed: the slope is the permission.
        if (theta > 0.12) {
          _emit.position = this._sandPoint;
          _emit.radius = 0.12;
          _emit.direction = this._sandSlide;
          _emit.speed = c.sandSpeed * (0.4 + Math.sin(Math.min(theta, Math.PI * 0.5)));
          this.sand.emit(Math.min(per, sandCount), _emit);
        }
        sandCount -= per;
      }
    }
  }

  onTravel(dt: number): void {
    const c = settings.stonespine;
    this._syncUniforms();

    const p = this._readGrowth();
    this.field.triggerUpTo(this.age, this.u, c.riseStagger, c.frontBias, false);
    this.field.update(this.age, p, 0);

    this._fieldFx(dt, 1);
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.stonespine;
    const g = settings.global;
    const time = frame.uTime.value;

    // Everything still buried goes now, the ring at the far end included.
    this.field.triggerUpTo(this.age, 1, c.riseStagger, c.frontBias, true);

    this.pointAt(1, _pos).setY(0.5);
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.3,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 1.0,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.1,
      displace: 0.7,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.pointAt(1, _pos);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.7,
      width: 0.07,
      intensity: 0.85,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });
    this.ctx.decals.spawn(DecalType.CRACK, _pos, {
      radius: c.crackRadius * 2.6,
      life: c.crackLife * 1.4,
      width: c.crackWidth,
      intensity: c.crackIntensity * 1.3,
      colorA: getColor(c.colorCrack),
      colorB: getColor(c.colorCrackEdge),
      height: 0.014,
    });

    _pos.y = 0.4;
    _emit.position = _pos;
    _emit.radius = c.clusterRadius * 0.8;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.gritSpeed * 1.8;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.15;
    _emit.sizeVariance = 0.8;
    _emit.life = c.gritLifetime * 1.4;
    _emit.lifeVariance = 0.5;
    _emit.spin = 11;
    _emit.tint = null;
    _emit.time = time;
    this.grit.emit(Math.round(c.burstGrit * g.particleCount), _emit);

    _emit.speed = c.dustSpeed * 2.6;
    _emit.spread = 1.0;
    _emit.size = 1.6;
    _emit.life = c.dustLifetime * 1.4;
    _emit.spin = 0.5;
    this.dust.emit(Math.round(c.burstDust * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.4 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.stonespine;
    this._syncUniforms();

    // `t` runs 0..1 while the field stands, then 1..2 while it falls back.
    let retract = 0;
    if (this.phase === AbilityPhase.FADE) retract = saturate((this.fadeTime - c.sinkDelay) / Math.max(0.05, c.sinkTime));

    const p = this._readGrowth();
    this.field.update(this.age, p, retract);

    // The field keeps trickling while it stands and stops as it drops back: plates that are flat
    // have no slope for anything to run down.
    if (retract < 0.7) this._fieldFx(dt, (t <= 1 ? 0.45 : 0.2) * (1 - retract));

    this.pointAt(1, this.position);
  }

  onDestroy(): void {
    this.field.clear();
  }

  dispose(): void {
    this.field.dispose();
    super.dispose();
  }
}
