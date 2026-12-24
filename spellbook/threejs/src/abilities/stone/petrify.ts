// Petrify: a column of stone that gathers out of the air and then lets go (the reference's
// PetrifyAbility.js). The gaze runs the aimed line; behind it grey plates appear on a shell around
// the cast axis and converge inward until they lock against the column's surface. The column
// stands. Then it crumbles from the caster's end forward: the plates shrink to nothing while, in
// the same volume, a fall of sand takes over.
//
// The gathering is the placing, not the scaling: a plate's place is `axis(s) + radial(θ) · r`,
// with `r` running from the shell down to the column's surface on that plate's own arrival clock,
// a swirl about the axis on the way in, a roll about its own normal, a wander along the axis
// while it is still out there, and a damped spring that carries it past the surface. The sand's
// clock starts `sandLead` seconds before the crumble, in the tail of the hold, so there is no
// frame with neither.
//
// A plate's record holds dice and one timestamp: every metre, radian and second is worked out
// from the settings each frame.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GrowthField, growthDisruptUniforms } from "../../vfx/growth_field";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";
import type { Shape, ShapeOptions } from "../../wesl";
import petrifyWesl from "./petrify.wesl?raw";

/** The most plates in one column. */
const MAX_FACETS = 264;
/** Distinct plate outlines. */
const VARIANTS = 3;
const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _radial = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _place = new THREE.Vector3();
const _scale = new THREE.Vector3();
const _quat = new THREE.Quaternion();
const _roll = new THREE.Quaternion();

interface FacetShape {
  sides: number;
  taper: number;
  rough: number;
  shoulder: number;
}

/** One plate: dice and one timestamp. */
interface Facet {
  /** 0..1 down the cast line. */
  along: number;
  /** 0..1 of a turn about the cast axis. */
  angle: number;
  /** 0..1 of a turn about the plate's own normal. */
  roll: number;
  /** -1..1: how far out it starts. */
  shellRoll: number;
  /** -1..1: its wander along the axis while it is still out there. */
  driftRoll: number;
  /** -1..1. */
  sizeRoll: number;
  /** ±1: which way round the axis it comes in. */
  swirlSign: number;
  /** 0..1 of `accreteStagger`. */
  stagger: number;
  /** The age it was released at, or -1. */
  accreteAt: number;
  /** Its arrival puff has gone. */
  landed: boolean;
}

/** 0..1 from a number, so a rebuilt plate is the same plate. */
function hash1(n: number): number {
  const s = Math.sin(n * 127.1) * 43758.5453;
  return s - Math.floor(s);
}

/** One stone plate: an irregular prism with three rings and two caps, on a growth field's unit
 * shape (footprint within 0.5 of the axis on y = 0, the far face at y = 1). Its +y is its normal,
 * not its length: it lies flat against the column with +y pointing away from it. The shoulder
 * ring keeps it from being a plain frustum: broken stone is widest a little way off the face it
 * came from. */
function createFacetGeometry(seed: number, shape: Partial<FacetShape> | null): THREE.BufferGeometry {
  const sides = Math.max(4, Math.min(9, Math.round(shape?.sides ?? 6)));
  const taper = Math.max(0.05, Math.min(1.6, shape?.taper ?? 0.66));
  const rough = Math.max(0, Math.min(1, shape?.rough ?? 0.44));
  const shoulder = Math.max(0.05, Math.min(0.95, shape?.shoulder ?? 0.62));

  // One jittered set of bearings shared by all three rings, so the side faces stay planes.
  const angles: number[] = [];
  for (let i = 0; i < sides; i++) {
    const wobble = (hash1(seed * 3.13 + i * 7.7) - 0.5) * (TAU / sides) * 0.6 * rough * 2;
    angles.push((i / sides) * TAU + wobble);
  }

  const ringY = [0, shoulder, 1];
  const ringR = [0.5 * lerp(0.78, 1, taper * 0.5), 0.5, 0.5 * taper];

  const rings = ringY.map((y, ring) =>
    angles.map((angle, i) => {
      const chip = 1 + (hash1(seed * 11.1 + ring * 13.7 + i * 3.9) - 0.5) * rough * 1.15;
      const r = Math.max(0.004, ringR[ring] * chip);
      return [Math.cos(angle) * r, y, Math.sin(angle) * r];
    }),
  );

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

  // Both caps are fans off their own centre. The outer one is off the axis, so the face that
  // catches the light is never quite flat.
  const inner = [0, 0, 0];
  const outer = [(hash1(seed * 17.3) - 0.5) * 0.12 * rough, 1, (hash1(seed * 19.7) - 0.5) * 0.12 * rough];
  const base = rings[0];
  const top = rings[2];
  for (let i = 0; i < sides; i++) {
    const j = (i + 1) % sides;
    push(inner); push(base[j]); push(base[i]);
    push(top[i]); push(top[j]); push(outer);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  return geometry;
}

/** The stone (the reference's `createPetrifyMaterial`). */
function petrifyMaterial(): Omit<ShapeOptions, "geometry"> {
  return {
    name: "Petrify plates",
    source: petrifyWesl,
    blend: "blend",
    lit: true,
    doubleSided: false,
    depthWrite: true,
    uniforms: {
      uColorStone: new THREE.Color(), uColorShade: new THREE.Color(), uColorSeam: new THREE.Color(), uColorPale: new THREE.Color(),
      uGrain: 0.75, uGrainScale: 5.5, uSeamDepth: 0.6, uFacetSharp: 0.6, uBirthPale: 0.55, uEmission: 0.06,
      uStoneRoughness: 0.88, uOpacity: 1,
      ...growthDisruptUniforms(),
    },
  };
}

/** The palette and every shading control from the settings (the reference material's `sync`). */
function syncPetrify(u: Shape["u"]): void {
  const c = settings.petrify;
  const g = settings.global;

  u.uColorStone.value.copy(getColor(c.colorStone));
  u.uColorShade.value.copy(getColor(c.colorShade));
  u.uColorSeam.value.copy(getColor(c.colorSeam));
  u.uColorPale.value.copy(getColor(c.colorPale));

  u.uGrain.value = c.grain * g.shaderIntensity;
  u.uGrainScale.value = c.grainScale * g.noiseFrequency;
  u.uSeamDepth.value = c.seamDepth;
  u.uFacetSharp.value = c.facetSharp;
  u.uBirthPale.value = c.birthPale;
  u.uEmission.value = c.emission * g.glow;

  u.uStoneRoughness.value = c.stoneRoughness;
  u.uOpacity.value = c.opacity * g.opacity;
}

export default class Petrify extends Ability {
  private field!: GrowthField;
  /** The sand that replaces the column. */
  private sand!: VolumeHull;
  private dust!: ParticleSystem;
  private grit!: ParticleSystem;
  private grains!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;
  private grainEmitter!: RateEmitter;
  private _shape: FacetShape = { sides: 6, taper: 0.66, rough: 0.44, shoulder: 0.62 };
  private records: Facet[] = [];
  private _activeCount = 0;
  /** Metres of crumble front already paid out in ground marks. */
  private _duneDistance = 0;

  createShaders(): void {
    this.field = new GrowthField(this.group, {
      geometry: (variant, shape) => createFacetGeometry(4.7 + variant * 19.3, shape),
      material: petrifyMaterial(),
      shape: this._shape,
      variants: VARIANTS,
      capacity: MAX_FACETS,
      renderOrder: 2,
      castShadow: true,
      receiveShadow: true,
    });

    // A box, not a cylinder: the column lies along the floor and the sand doesn't, so the grains
    // fill the column's footprint taken straight down. Few steps: the hull is long and fills
    // much of the view.
    this.sand = new VolumeHull({ hull: HullShape.BOX, medium: Medium.SAND, prefix: "sand", maxSteps: 32, renderOrder: 12 });
    this.group.add(this.sand.mesh);

    this.records = [];
    for (let i = 0; i < MAX_FACETS; i++) {
      this.records.push({ along: 0, angle: 0, roll: 0, shellRoll: 0, driftRoll: 0, sizeRoll: 0, swirlSign: 1, stagger: 0, accreteAt: -1, landed: false });
    }

    this._activeCount = 0;
    this._duneDistance = 0;
  }

  /** The plates' shape from the settings (the field remakes them when it changes). */
  private _syncGeometry(): void {
    const c = settings.petrify;
    const shape = this._shape;
    shape.sides = c.facetSides;
    shape.taper = c.facetTaper;
    shape.rough = c.facetRough;
    shape.shoulder = c.facetShoulder;
    this.field.syncGeometry(shape);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Rock dust hanging round the column: not additive, so it hides what's behind it.
    this.dust = particles.get("petrify.dust", { capacity: 2200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.dust.uniforms.uDrag.value = 2.1;
    this.dust.uniforms.uEndSize.value = 3.0;
    this.dust.uniforms.uSizeIn.value = 0.12;
    this.dust.uniforms.uFadeIn.value = 0.18;
    this.dust.uniforms.uFadeOut.value = 0.32;

    // Chips flicked off as a plate knocks into the column.
    this.grit = particles.get("petrify.grit", { capacity: 1600, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.3;
    this.grit.uniforms.uEndSize.value = 0.75;
    this.grit.uniforms.uFadeOut.value = 0.7;

    // The fall of sand, as grains: stretched along their speed just enough to read as falling.
    this.grains = particles.get("petrify.grains", { capacity: 3000, shape: ParticleShape.STREAK, additive: false, stretch: true, softFade: 0.3 });
    this.grains.uniforms.uDrag.value = 0.9;
    this.grains.uniforms.uEndSize.value = 0.5;
    this.grains.uniforms.uSizeIn.value = 0.04;
    this.grains.uniforms.uFadeIn.value = 0.06;
    this.grains.uniforms.uFadeOut.value = 0.45;

    this.dustEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
    this.grainEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this._activeCount;
  }

  /** The column stands for `holdTime`, then the fade crumbles it. */
  get impactDuration(): number {
    return Math.max(0.1, settings.petrify.holdTime * settings.global.lifetime);
  }

  /** The crumble, plus the tail the sand keeps falling for once every plate has gone. */
  get fadeDuration(): number {
    const c = settings.petrify;
    return Math.max(0.1, c.crumbleTime + c.sandTail);
  }

  /** Stone doesn't gutter or glint. */
  lightShimmer(): number {
    return 1;
  }

  /** Metres of column between the caster and the target. */
  private _span(): number {
    return Math.max(0.2, this.length - settings.petrify.axisForward);
  }

  /** A point on the column's axis at `s` along it, 0..1. The sag is a half-sine: nothing at both
   * ends. */
  private _axisPoint(s: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.petrify;
    const t = saturate(s);
    out.copy(this.origin).addScaledVector(this.direction, c.axisForward + t * this._span());
    out.y = lerp(c.axisHeight, c.endHeight, t) - c.axisSag * Math.sin(t * Math.PI);
    return out;
  }

  /** The column's surface radius at `s`, metres. */
  private _surfaceRadius(s: number): number {
    const c = settings.petrify;
    return lerp(c.columnRadiusNear, c.columnRadius, Math.pow(saturate(s), Math.max(0.05, c.columnCurve)));
  }

  /** How far one plate is through its arrival: 0 to 1 with a damped overshoot past 1, negative
   * while it hasn't been released. */
  private _arrival(record: Facet): number {
    if (record.accreteAt < 0) return -1;
    const c = settings.petrify;
    const elapsed = this.age - record.accreteAt;
    if (elapsed < 0) return -1;

    const time = Math.max(0.02, c.accreteTime);
    if (elapsed <= time) return Easing.outQuint(saturate(elapsed / time));

    // Past the surface and back: the knock of a plate hitting something.
    const after = elapsed - time;
    const spring = Math.sin(after * c.springRate) * Math.exp(-after / Math.max(0.05, c.settle));
    return 1 + c.overshoot * spring;
  }

  /** How far one plate is through its own collapse, 0..1. The front runs the line:
   * `crumbleStagger` is the share of the crumble spent travelling, `crumbleSpan` how long one
   * plate takes once its turn comes, both as shares of `crumbleTime`. */
  private _crumbleOf(record: Facet): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    const c = settings.petrify;
    const k = saturate(this.fadeTime / Math.max(0.05, c.crumbleTime));
    const stagger = saturate(c.crumbleStagger);
    const span = Math.max(0.05, c.crumbleSpan);
    return saturate((k * (1 + stagger) - record.along * stagger) / span);
  }

  /** Where the crumble front has reached, 0..1 along the line. */
  private _crumbleFront(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    const c = settings.petrify;
    const k = saturate(this.fadeTime / Math.max(0.05, c.crumbleTime));
    const stagger = saturate(c.crumbleStagger);
    return stagger > 1e-3 ? saturate((k * (1 + stagger)) / stagger) : k;
  }

  /** Seconds the sand has been falling for: `sandLead` seconds ahead of the crumble, out of the
   * tail of the hold. */
  private _sandAge(): number {
    const c = settings.petrify;
    if (this.phase === AbilityPhase.FADE) return c.sandLead + this.fadeTime;
    if (this.phase === AbilityPhase.IMPACT) return Math.max(0, c.sandLead - (this.impactDuration - this.impactTime));
    return 0;
  }

  onSpawn(): void {
    const c = settings.petrify;

    this.dustEmitter.reset();
    this.gritEmitter.reset();
    this.grainEmitter.reset();
    this._duneDistance = 0;

    const wanted = Math.min(MAX_FACETS, Math.max(1, Math.round(c.facetCount)));
    this._activeCount = wanted;
    this.field.clear();
    this.field.plant(wanted, 0);

    for (let i = 0; i < wanted; i++) {
      const record = this.records[i];
      record.accreteAt = -1;
      record.landed = false;
      // Spread evenly along the line with a jitter, so a sparse column still covers it.
      record.along = (i + rand()) / wanted;
      record.angle = rand();
      record.roll = rand();
      record.shellRoll = randRange(-1, 1);
      record.driftRoll = randRange(-1, 1);
      record.sizeRoll = randRange(-1, 1);
      record.swirlSign = rand() < 0.5 ? -1 : 1;
      record.stagger = rand();
    }

    for (let i = wanted; i < MAX_FACETS; i++) this.records[i].accreteAt = -1;

    this._sync(0);
  }

  /** Releases every plate the gaze has reached. `limit`: 0..1. */
  private _triggerUpTo(limit: number): void {
    const c = settings.petrify;
    for (let i = 0; i < this._activeCount; i++) {
      const record = this.records[i];
      if (record.accreteAt >= 0) continue;
      if (record.along > limit) continue;
      record.accreteAt = this.age + record.stagger * c.accreteStagger;
    }
  }

  /** Places every plate from the settings, and the sand. */
  private _sync(dt: number): void {
    const c = settings.petrify;
    const g = settings.global;

    this._syncGeometry();
    syncPetrify(this.field.u);
    this._syncParticles();

    const birthFade = Math.max(0.02, c.birthFade);
    const jitter = g.randomness;

    for (let i = 0; i < this._activeCount; i++) {
      const record = this.records[i];
      const arrival = this._arrival(record);

      // Not released yet: out of view.
      if (arrival < 0) {
        this.field.parkInstance(i);
        continue;
      }

      const lock = Math.max(0, Math.min(1.3, arrival));
      const crumble = this._crumbleOf(record);
      const s = record.along;

      // Where it is: a point on the shell, sliding onto the surface.
      const shell = c.shellRadius * (1 + record.shellRoll * c.shellJitter * jitter);
      const radius = lerp(shell, this._surfaceRadius(s), lock);
      const theta = record.angle * TAU + c.swirl * (1 - lock) * record.swirlSign;

      _radial.copy(this.side).multiplyScalar(Math.cos(theta));
      _radial.addScaledVector(_up, Math.sin(theta));

      this._axisPoint(s, _place);
      _place.addScaledVector(_radial, radius);
      _place.addScaledVector(this.direction, c.shellDrift * record.driftRoll * (1 - lock) * jitter);
      // It falls as it goes to pieces.
      if (crumble > 0) _place.y -= c.crumbleDrop * crumble * crumble;

      // The arrival puff, once, as it touches the column.
      if (!record.landed && arrival > 0.82) {
        record.landed = true;
        this._landFx(_place);
      }

      // Which way it faces: +y is the plate's normal.
      _quat.setFromUnitVectors(_up, _radial);
      _roll.setFromAxisAngle(_up, record.roll * TAU + c.tumble * (1 - lock) * record.swirlSign + c.crumbleSpin * crumble);
      _quat.multiply(_roll);

      // How big.
      const plate = lerp(c.facetSizeNear, c.facetSize, s) * (1 + record.sizeRoll * c.facetSizeJitter * jitter);
      const grow = Math.min(1, arrival) * (1 - crumble);

      _scale.set(plate, Math.max(0.004, plate * c.facetThickness), plate);
      _scale.multiplyScalar(Math.max(0.0001, grow));

      this.field.placeInstance(i, _place, _quat, _scale, saturate(1 - (this.age - record.accreteAt) / birthFade));
    }
    this.field.commitPlaced();

    this._syncSand();
    if (dt > 0) this._grainFx(dt);
  }

  /** Places, sizes and thins the sand. The box is the column's footprint taken down to the
   * floor: half-width from the column radius, height from the axis plus a plate's worth of
   * headroom, half-length from the span. */
  private _syncSand(): void {
    const c = settings.petrify;
    const g = settings.global;
    const age = this._sandAge();

    let fade = Easing.outQuad(saturate(age / Math.max(0.05, c.sandOnset)));
    if (this.phase === AbilityPhase.FADE) {
      fade *= 1 - Easing.inQuad(saturate((this.fadeTime - c.crumbleTime) / Math.max(0.05, c.sandTail)));
    }
    fade = saturate(fade * c.sandDust);

    const span = this._span();
    this._axisPoint(0.5, _centre);
    // The box stands on the floor: the anchor is under the middle of the axis.
    _centre.y = 0;

    const half = Math.max(c.columnRadius, c.columnRadiusNear) * c.sandGirth;
    const top = Math.max(c.axisHeight, c.endHeight) + c.columnRadius + c.sandHead;

    this.sand.place(_centre, this.direction).setSize(half, top, span * 0.5).setFade(fade).sync(c, g);
  }

  private _syncParticles(): void {
    const c = settings.petrify;
    const g = settings.global;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = 0.3 * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;

    this.grains.setGradient(getColor(c.colorGrainA), getColor(c.colorGrainB), getColor(c.colorGrainC), getColor(c.colorGrainD));
    this.grains.uniforms.uGravity.value.set(0, c.grainGravity, 0);
    this.grains.uniforms.uSizeScale.value = c.grainSize * g.particleSize * 7;
    this.grains.uniforms.uLifeScale.value = c.grainLifetime * 0.5 * g.particleLifetime;
    this.grains.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grains.uniforms.uOpacity.value = c.grainOpacity * g.opacity;
    this.grains.uniforms.uStretch.value = c.grainStretch;
  }

  /** A few chips as a plate knocks into the column. Only some plates throw anything: two hundred
   * puffs at once would bury the column. */
  private _landFx(position: THREE.Vector3): void {
    const c = settings.petrify;
    const g = settings.global;
    if (rand() > 0.35) return;
    const time = frame.uTime.value;

    _emit.position = _pos.copy(position);
    _emit.radius = c.columnRadius * 0.5;
    _emit.direction = _dir.copy(_radial);
    _emit.speed = c.gritSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.08;
    _emit.sizeVariance = 0.7;
    _emit.life = c.gritLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 6;
    _emit.tint = null;
    _emit.time = time;
    this.grit.emit(Math.round(3 * g.particleCount), _emit);
  }

  /** The haze the gathering sheds, along whatever part of the column exists. */
  private _dustFx(dt: number, reach: number): void {
    const c = settings.petrify;
    const g = settings.global;
    const count = Math.round(this.dustEmitter.tick(dt, c.dustRate) * g.particleCount);
    if (count <= 0) return;

    const s = rand() * Math.max(0.02, reach);
    this._axisPoint(s, _pos);
    _emit.position = _pos;
    _emit.radius = c.shellRadius * 0.4;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.7;
    _emit.sizeVariance = 0.5;
    _emit.life = c.dustLifetime;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.3;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.dust.emit(count, _emit);
  }

  /** The grains, and the dust rings where they land: both off the crumble front, so the fall
   * travels the line as the collapse does. */
  private _grainFx(dt: number): void {
    const c = settings.petrify;
    const g = settings.global;
    if (this.phase !== AbilityPhase.FADE) return;
    const front = this._crumbleFront();
    if (front <= 0) return;

    const count = Math.round(this.grainEmitter.tick(dt, c.grainRate) * g.particleCount);
    if (count > 0) {
      const s = rand() * front;
      this._axisPoint(s, _pos);
      _emit.position = _pos;
      _emit.radius = this._surfaceRadius(s) * 1.1;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.grainSpeed;
      _emit.speedVariance = 0.6;
      _emit.spread = 0.35;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.6;
      _emit.life = c.grainLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.grains.emit(count, _emit);
    }

    // Lumps as well as grains: a column sheds lumps and then dissolves.
    const chips = Math.round(this.gritEmitter.tick(dt, c.gritRate) * g.particleCount);
    if (chips > 0) {
      const s = rand() * front;
      this._axisPoint(s, _pos);
      _emit.position = _pos;
      _emit.radius = this._surfaceRadius(s);
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.gritSpeed * 0.5;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.5;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.7;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 5;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.grit.emit(chips, _emit);
    }

    // The dust rings the fall leaves on the floor.
    const step = 1 / Math.max(0.05, c.duneRate);
    const reached = front * this._span();
    while (reached - this._duneDistance >= step) {
      this._duneDistance += step;
      const s = saturate(this._duneDistance / this._span());
      this._axisPoint(s, _pos);
      _pos.y = 0;
      _pos.x += this.side.x * randRange(-0.5, 0.5) * c.columnRadius;
      _pos.z += this.side.z * randRange(-0.5, 0.5) * c.columnRadius;

      this.ctx.decals.spawn(DecalType.DUSTRING, _pos, {
        radius: c.duneRadius * randRange(0.7, 1.3),
        life: c.duneLife,
        intensity: c.duneIntensity,
        colorA: getColor(c.colorDune),
        colorB: getColor(c.colorDuneEdge),
        height: 0.014,
      });
    }
  }

  onTravel(dt: number): void {
    this._triggerUpTo(this.u);
    this._sync(dt);
    this._dustFx(dt, this.u);

    // The light rides the front, on the axis.
    this._axisPoint(this.u, this.position);

    this.ctx.shake.rumble(settings.petrify.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.petrify;
    const g = settings.global;

    // Everything still waiting goes now: the far end of the column closes.
    this._triggerUpTo(1);

    this._axisPoint(1, _pos);

    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.35,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.9,
      intensity: c.burstIntensity,
      opacity: 0.7,
      fresnel: 0.9,
      displace: 0.5,
      squash: 0.85,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The floor under the far end takes the weight.
    this.pointAt(1, _pos);
    this.ctx.decals.spawn(DecalType.CRACK, _pos, {
      radius: c.crackRadius,
      life: c.crackLife,
      width: 0.5,
      intensity: c.crackIntensity,
      colorA: getColor(c.colorCrack),
      colorB: getColor(c.colorCrackEdge),
    });

    _emit.position = _pos;
    _emit.radius = c.crackRadius * 0.6;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.gritSpeed * 1.8;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.85;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.7;
    _emit.life = c.gritLifetime * 1.3;
    _emit.lifeVariance = 0.5;
    _emit.spin = 8;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.grit.emit(Math.round(c.burstGrit * g.particleCount), _emit);

    this.ctx.shake.add(c.lockShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.6 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.petrify;
    this._sync(dt);

    // The light sits on the middle of the column while it stands, and follows the collapse down
    // the line once it lets go.
    if (this.phase === AbilityPhase.FADE) this._axisPoint(this._crumbleFront(), this.position);
    else this._axisPoint(0.5, this.position);

    // The column keeps shedding while it stands.
    this._dustFx(dt, 1);

    if (this.phase === AbilityPhase.FADE && t < 1.4) {
      this.ctx.shake.rumble(c.crumbleShake * settings.global.cameraShake * 0.3, dt);
    }
  }

  onDestroy(): void {
    this._activeCount = 0;
    this.field.clear();
    this.sand.setFade(0);
  }

  dispose(): void {
    this.field.dispose();
    this.sand.dispose();
    super.dispose();
  }
}
