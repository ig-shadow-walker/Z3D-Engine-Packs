// Grovecall: a far cast that answers the circle with six trees (the reference's
// GrovecallAbility.js). The call runs out along the floor to the aimed point, cracking roots as it
// goes; when it lands a wave runs round the ring and the trunks come up out of the ground, three
// metres in half a second, canopies opening at the top of the climb. Shafts of light come down
// through them along the sun's own direction, leaves shed while the grove stands, then it sinks
// back and takes the light with it.
//
// The shafts are a Curtain in SHAFT mode hung `shaftTop` metres over the circle with the sun's
// direction as their up axis, long enough to reach the floor from there.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { Curtain, CurtainLayout, CurtainMode, type CurtainParams } from "../../vfx/curtain";
import { GrowthEmerge, GrowthField, GrowthLayout, type GrowthParams, growthDisruptUniforms } from "../../vfx/growth_field";
import type { ShapeOptions } from "../../wesl";
import groveWesl from "./grovecall.wesl?raw";

const TAU = Math.PI * 2;

/** The most trunks a cast. */
const MAX_TREES = 12;
/** Distinct tree silhouettes. */
const VARIANTS = 3;
/** The most light shafts. */
const MAX_SHAFTS = 16;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _shaftUp = new THREE.Vector3();
const _shaftAlong = new THREE.Vector3();
const _shaftAnchor = new THREE.Vector3();

/** The curtain's live params: only what the reference sets, the rest stays at the defaults. */
const _shaft: Partial<CurtainParams> = {};

interface TreeShape {
  sides: number;
  trunkTaper: number;
  trunkBase: number;
  trunkLean: number;
  canopyBase: number;
  branchStubs: number;
  branchLength: number;
  branchTilt: number;
  canopyDiscs: number;
  canopyRadius: number;
  canopySpread: number;
  canopyDome: number;
  rough: number;
}

/** Ring heights up the trunk, as shares of the trunk's own length. */
const TRUNK_T = [0, 0.2, 0.42, 0.66, 0.86, 1];
/** Facets round one canopy disc. */
const DISC_SIDES = 7;

/** A tree on the unit shape (footprint within 0.5 of the axis, top at 1): a tapered, leaning
 * trunk capped at both ends, short pyramid branch stubs out of it, and a crown of shallow cones
 * at random bearings, so the outline is ragged from every side. */
function createTreeGeometry(seed: number, shape: TreeShape): THREE.BufferGeometry {
  const { trunkTaper, trunkBase, trunkLean, canopyBase, branchLength, branchTilt, canopyRadius, canopySpread, canopyDome, rough } = shape;
  const faces = Math.max(3, Math.min(8, Math.round(shape.sides)));
  const stubs = Math.max(0, Math.min(6, Math.round(shape.branchStubs)));
  const discs = Math.max(1, Math.min(8, Math.round(shape.canopyDiscs)));

  // The trunk runs a little way into the crown so the two never look like separate things.
  const trunkTop = Math.min(0.96, canopyBase + 0.28);
  const bendAngle = hash11(seed * 1.77) * TAU;
  const bendX = Math.cos(bendAngle);
  const bendZ = Math.sin(bendAngle);

  const trunkRadius = (u: number) => Math.max(0.006, trunkBase * Math.pow(Math.max(0.02, 1 - u * 0.9), trunkTaper));
  const drift = (u: number) => trunkLean * Math.pow(u, 1.4);

  const positions: number[] = [];
  const push = (p: number[]) => positions.push(p[0], p[1], p[2]);

  // The trunk.
  const angles: number[] = [];
  for (let i = 0; i < faces; i++) {
    const jitter = (hash11(seed * 3.13 + i * 7.7) - 0.5) * (TAU / faces) * 0.5 * rough;
    angles.push((i / faces) * TAU + jitter);
  }
  const rings = TRUNK_T.map((u, ringIndex) => {
    const r0 = trunkRadius(u);
    const dx = bendX * drift(u);
    const dz = bendZ * drift(u);
    const y = u * trunkTop;
    return angles.map((angle, i) => {
      const wobble = 1 + (hash11(seed * 11.1 + ringIndex * 13.7 + i * 3.9) - 0.5) * rough * 0.9;
      const r = Math.max(0.004, r0 * wobble);
      return [Math.cos(angle) * r + dx, y, Math.sin(angle) * r + dz];
    });
  });
  for (let ring = 0; ring < rings.length - 1; ring++) {
    const lower = rings[ring];
    const upper = rings[ring + 1];
    for (let i = 0; i < faces; i++) {
      const j = (i + 1) % faces;
      push(lower[i]); push(lower[j]); push(upper[i]);
      push(lower[j]); push(upper[j]); push(upper[i]);
    }
  }

  // Both ends capped: an open tube shows as a black notch when a shaft passes behind it.
  const top = rings[rings.length - 1];
  const base = rings[0];
  const topCentre = [bendX * drift(1), trunkTop, bendZ * drift(1)];
  const floorCentre = [0, 0, 0];
  for (let i = 0; i < faces; i++) {
    const j = (i + 1) % faces;
    push(top[i]); push(top[j]); push(topCentre);
    push(floorCentre); push(base[j]); push(base[i]);
  }

  // The branch stubs: without them the crown floats and reads as a mushroom.
  for (let k = 0; k < stubs; k++) {
    const roll = hash11(seed * 23.7 + k * 5.13);
    const u = 0.45 + 0.45 * ((k + 0.4 * roll) / Math.max(1, stubs));
    const bearing = (k * 0.61803 + 0.35 * hash11(seed * 31.1 + k * 9.7)) * TAU;
    const cos = Math.cos(bearing);
    const sin = Math.sin(bearing);

    const r = trunkRadius(u);
    const cx = bendX * drift(u) + cos * r * 0.7;
    const cy = u * trunkTop;
    const cz = bendZ * drift(u) + sin * r * 0.7;

    let dxx = cos;
    let dyy = branchTilt;
    let dzz = sin;
    const dl = Math.hypot(dxx, dyy, dzz) || 1;
    dxx /= dl; dyy /= dl; dzz /= dl;

    const length = branchLength * (0.7 + 0.6 * hash11(seed * 41.3 + k * 3.7));
    const tip = [cx + dxx * length, cy + dyy * length, cz + dzz * length];

    let ux = -dzz;
    let uy = 0;
    let uz = dxx;
    const ul = Math.hypot(ux, uy, uz) || 1;
    ux /= ul; uy /= ul; uz /= ul;
    const vx = dyy * uz - dzz * uy;
    const vy = dzz * ux - dxx * uz;
    const vz = dxx * uy - dyy * ux;

    const root = Math.max(0.01, r * 0.5);
    const ring: number[][] = [];
    for (let i = 0; i < 3; i++) {
      const a = (i / 3) * TAU + roll * TAU;
      const ca = Math.cos(a) * root;
      const sa = Math.sin(a) * root;
      ring.push([cx + ux * ca + vx * sa, cy + uy * ca + vy * sa, cz + uz * ca + vz * sa]);
    }
    for (let i = 0; i < 3; i++) {
      const j = (i + 1) % 3;
      push(ring[i]); push(ring[j]); push(tip);
    }
  }

  // The canopy: shallow cones off the axis, each tipped its own way.
  for (let k = 0; k < discs; k++) {
    const h1 = hash11(seed * 53.1 + k * 7.9);
    const h2 = hash11(seed * 61.7 + k * 11.3);
    const h3 = hash11(seed * 71.9 + k * 13.1);

    const offAngle = h1 * TAU;
    const offR = canopySpread * Math.sqrt(h2);
    // Kept inside the unit footprint, so an instance's radius stays true.
    let radius = canopyRadius * (0.7 + 0.6 * h3);
    radius = Math.min(radius, Math.max(0.06, 0.5 - offR));

    const cx = bendX * drift(1) + Math.cos(offAngle) * offR;
    const cy = lerp(canopyBase, 0.99, hash11(seed * 83.3 + k * 3.3));
    const cz = bendZ * drift(1) + Math.sin(offAngle) * offR;

    const tipBearing = hash11(seed * 97.1 + k * 5.7) * TAU;
    const tipAngle = (0.15 + 0.45 * hash11(seed * 101.3 + k * 2.9)) * (0.3 + 0.7 * rough);
    const nx = Math.cos(tipBearing) * Math.sin(tipAngle);
    const ny = Math.cos(tipAngle);
    const nz = Math.sin(tipBearing) * Math.sin(tipAngle);

    let ux = -nz;
    let uy = 0;
    let uz = nx;
    const ul = Math.hypot(ux, uy, uz) || 1;
    ux /= ul; uy /= ul; uz /= ul;
    const vx = ny * uz - nz * uy;
    const vy = nz * ux - nx * uz;
    const vz = nx * uy - ny * ux;

    const apex = [cx + nx * canopyDome, cy + ny * canopyDome, cz + nz * canopyDome];
    const rim: number[][] = [];
    for (let i = 0; i < DISC_SIDES; i++) {
      const a = (i / DISC_SIDES) * TAU + h1 * TAU;
      const rr = radius * (1 + (hash11(seed * 113.7 + k * 17.3 + i * 4.1) - 0.5) * rough * 0.8);
      const ca = Math.cos(a) * rr;
      const sa = Math.sin(a) * rr;
      rim.push([cx + ux * ca + vx * sa, cy + uy * ca + vy * sa, cz + uz * ca + vz * sa]);
    }
    for (let i = 0; i < DISC_SIDES; i++) {
      const j = (i + 1) % DISC_SIDES;
      push(apex); push(rim[i]); push(rim[j]);
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  return geometry;
}

/** The trees' material (the reference's `createGroveMaterial`): lit, see-through, both sides
 * drawn (the canopy discs are single fans), writing depth. */
function groveMaterial(): Omit<ShapeOptions, "geometry"> {
  return {
    name: "Grovecall trees",
    source: groveWesl,
    blend: "blend",
    lit: true,
    doubleSided: true,
    depthWrite: true,
    uniforms: {
      uColorBark: new THREE.Color(), uColorBarkDeep: new THREE.Color(), uColorLeaf: new THREE.Color(),
      uColorLeafDeep: new THREE.Color(), uColorLeafGlow: new THREE.Color(), uColorSap: new THREE.Color(),
      uSplit: 0.5, uSplitSoft: 0.06, uBarkGrain: 0.6, uBarkScale: 7.0, uLeafMottle: 0.65, uLeafScale: 3.4,
      uBacklight: 1.6, uBacklightSharp: 2.4, uSapGlow: 2.2, uGlow: 1.0, uOpacity: 1, uRoughness: 0.82,
      ...growthDisruptUniforms(),
    },
  };
}

export default class Grovecall extends Ability {
  private field!: GrowthField;
  private curtain!: Curtain;
  private leaves!: ParticleSystem;
  private pollen!: ParticleSystem;
  private soil!: ParticleSystem;
  private leafEmitter!: RateEmitter;
  private pollenEmitter!: RateEmitter;
  private treeShape!: TreeShape;
  /** The centre of the circle. */
  private centre = new THREE.Vector3();
  private params: GrowthParams = {};
  private seed = 0;
  /** The age the call landed at, or -1. */
  private callTime = -1;
  /** Metres of the run-out already paid out in root cracks. */
  private callDistance = 0;

  createShaders(): void {
    this.treeShape = { sides: 5, trunkTaper: 0.55, trunkBase: 0.19, trunkLean: 0.14, canopyBase: 0.52, branchStubs: 4, branchLength: 0.3, branchTilt: 0.45, canopyDiscs: 5, canopyRadius: 0.34, canopySpread: 0.16, canopyDome: 0.16, rough: 0.4 };
    this.fillShape();

    this.field = new GrowthField(this.group, {
      geometry: (variant, shape) => createTreeGeometry(11.3 + variant * 27.1, shape),
      material: groveMaterial(),
      shape: this.treeShape,
      variants: VARIANTS,
      capacity: MAX_TREES,
      renderOrder: 2,
    });
    this.field.onBreach = (index, position, radius, height) => this.onBreach(index, position, radius, height);

    this.curtain = new Curtain({ capacity: MAX_SHAFTS, segmentsX: 20, segmentsY: 10, mode: CurtainMode.SHAFT, layout: CurtainLayout.SCATTER, floor: false, renderOrder: 9, name: "Grovecall:shafts" });
    this.group.add(this.curtain.object3D);
    this.shapes.push(...this.curtain.shapes);

    this.params = { layout: GrowthLayout.ZONE, emerge: GrowthEmerge.PUSH, origin: this.origin, direction: this.direction, side: this.side, centre: this.centre, length: 1 };
    this.seed = 0;
    this.callTime = -1;
    this.callDistance = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Leaves: lit and not added, so a leaf falling through a shaft is lit by it.
    this.leaves = particles.get("grovecall.leaves", { capacity: 2400, shape: ParticleShape.LEAF, additive: false, lit: true, curl: true, softFade: 0.3 });
    this.leaves.uniforms.uDrag.value = 2.4;
    this.leaves.uniforms.uEndSize.value = 0.95;
    this.leaves.uniforms.uSizeIn.value = 0.03;
    this.leaves.uniforms.uFadeIn.value = 0.05;
    this.leaves.uniforms.uFadeOut.value = 0.35;

    // Pollen hanging in the beams: added light.
    this.pollen = particles.get("grovecall.pollen", { capacity: 1600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.5 });
    this.pollen.uniforms.uDrag.value = 1.7;
    this.pollen.uniforms.uEndSize.value = 0.25;
    this.pollen.uniforms.uSizeIn.value = 0.1;
    this.pollen.uniforms.uFadeIn.value = 0.2;
    this.pollen.uniforms.uFadeOut.value = 0.55;

    // Soil off the roots.
    this.soil = particles.get("grovecall.soil", { capacity: 1400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.soil.uniforms.uDrag.value = 0.4;
    this.soil.uniforms.uEndSize.value = 0.7;
    this.soil.uniforms.uFadeOut.value = 0.6;

    this.leafEmitter = new RateEmitter();
    this.pollenEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.field.count + this.curtain.instanceCount;
  }
  get impactDuration(): number {
    return Math.max(0.2, settings.grovecall.lifetime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.2, settings.grovecall.fadeTime);
  }
  /** The live footprint, metres. */
  get radius(): number {
    return Math.max(0.1, settings.grovecall.zoneRadius);
  }
  /** Dappled, not flickering: a slow two-rate breath, like light through leaves. */
  lightShimmer(): number {
    return 0.86 + 0.14 * Math.sin(this.age * 2.6) * Math.sin(this.age * 5.9);
  }

  private fillShape(): TreeShape {
    const c = settings.grovecall;
    const s = this.treeShape;
    s.sides = c.treeSides;
    s.trunkTaper = c.trunkTaper;
    s.trunkBase = c.trunkBase;
    s.trunkLean = c.trunkLean;
    s.canopyBase = c.canopyBase;
    s.branchStubs = c.branchStubs;
    s.branchLength = c.branchLength;
    s.branchTilt = c.branchTilt;
    s.canopyDiscs = c.canopyDiscs;
    s.canopyRadius = c.canopyRadius;
    s.canopySpread = c.canopySpread;
    s.canopyDome = c.canopyDome;
    s.rough = c.treeRough;
    return s;
  }

  private fillParams(): GrowthParams {
    const c = settings.grovecall;
    const p = this.params;
    const R = this.radius;

    this.pointAt(1, this.centre).setY(0);
    p.origin = this.origin;
    p.direction = this.direction;
    p.side = this.side;
    p.length = this.length;
    p.centre = this.centre;

    // The band the trunks stand in, both ends off the circle's one radius.
    p.radius = R * c.ringOuter;
    p.innerRadius = Math.min(R * c.ringOuter, R * c.ringInner);
    p.radialCurve = c.radialCurve;
    p.radialJitter = c.radialJitter;
    p.angleJitter = c.angleJitter;

    p.heightNear = c.heightNear;
    p.height = c.treeHeight;
    p.heightCurve = c.heightCurve;
    p.heightJitter = c.heightJitter;
    p.crown = 0;
    p.peak = 1;
    p.rubble = 0;

    p.radiusNear = c.treeRadius;
    p.radius2 = c.treeRadius2;
    p.radiusCurve = c.radiusCurve;
    p.radiusJitter = c.radiusJitter;

    p.lean = c.lean;
    p.leanJitter = c.leanJitter;
    p.leanRamp = 1;
    p.leanForward = c.leanForward;
    p.leanOutward = c.leanOutward;
    p.twist = c.twist;
    p.tilt = c.tilt;

    p.riseTime = c.growTime;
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

  /** The palette and every shading control into the bark and leaf. */
  private syncMaterial(): void {
    const c = settings.grovecall;
    const g = settings.global;
    const u = this.field.u;

    u.uColorBark.value.copy(getColor(c.colorBark));
    u.uColorBarkDeep.value.copy(getColor(c.colorBarkDeep));
    u.uColorLeaf.value.copy(getColor(c.colorLeaf));
    u.uColorLeafDeep.value.copy(getColor(c.colorLeafDeep));
    u.uColorLeafGlow.value.copy(getColor(c.colorLeafGlow));
    u.uColorSap.value.copy(getColor(c.colorSap));

    u.uSplit.value = c.canopySplit;
    u.uSplitSoft.value = c.canopySoft;
    u.uBarkGrain.value = c.barkGrain * g.shaderIntensity;
    u.uBarkScale.value = c.barkScale * g.noiseFrequency;
    u.uLeafMottle.value = c.leafMottle * g.shaderIntensity;
    u.uLeafScale.value = c.leafScale * g.noiseFrequency;
    u.uBacklight.value = c.backlight * g.shaderIntensity;
    u.uBacklightSharp.value = c.backlightSharp;
    u.uSapGlow.value = c.sapGlow;
    u.uGlow.value = c.groveGlow * g.glow;

    u.uRoughness.value = c.leafRough;
    u.uOpacity.value = c.groveOpacity * g.opacity;
  }

  /** How far the grove has arrived, 0..1: over the wave plus one tree's climb from the call. */
  private grown(): number {
    if (this.callTime < 0) return 0;
    const c = settings.grovecall;
    const span = Math.max(0.05, c.sweepTime + c.growTime);
    return saturate((this.age - this.callTime) / span);
  }

  /** Hangs the shafts off the sun and works out every metre of them. `rise`: 0..1 how far they
   * have come in; `fade`: 0..1, to zero as the grove sinks. */
  private syncShafts(rise: number, fade: number): void {
    const c = settings.grovecall;
    const g = settings.global;

    _shaftUp.copy(frame.uLightDir.value as THREE.Vector3).normalize();
    const vertical = Math.max(0.25, _shaftUp.y);
    // Down the light: the sheets grow from their anchor along this.
    _shaftUp.negate();

    // Across the light, so the placement leaves the up axis exactly on the sun.
    _shaftAlong.crossVectors(_shaftUp, _up);
    if (_shaftAlong.lengthSq() < 1e-6) _shaftAlong.copy(this.direction);
    _shaftAlong.normalize();

    _shaftAnchor.copy(this.centre);
    _shaftAnchor.y = c.shaftTop;
    this.curtain.setPlacement(_shaftAnchor, _shaftAlong, _shaftUp);

    // The drop to the floor down the light, from wherever the sun is.
    const drop = (c.shaftTop / vertical) * c.shaftOvershoot;

    _shaft.count = fade > 0.002 ? Math.min(MAX_SHAFTS, Math.round(c.shafts)) : 0;
    _shaft.radius = this.radius * c.shaftSpread;
    _shaft.scatter = c.shaftScatter;

    _shaft.width = c.shaftWidth;
    _shaft.widthJitter = c.shaftWidthJitter;
    _shaft.height = drop;
    _shaft.heightJitter = c.shaftHeightJitter;
    _shaft.base = 0;
    _shaft.taper = c.shaftTaper;
    _shaft.lean = c.shaftLean;
    _shaft.leanJitter = c.shaftLeanJitter;
    _shaft.rise = rise;
    _shaft.riseSpread = c.shaftRiseSpread;

    _shaft.rippleAmp = c.shaftRipple;
    _shaft.rippleLength = c.shaftRippleLength;
    _shaft.rippleSpeed = c.shaftRippleSpeed * g.noiseSpeed;
    _shaft.rippleCurve = 1.0;
    _shaft.foldAmp = c.shaftFold;
    _shaft.foldLength = c.shaftFoldLength;
    _shaft.foldSpeed = c.shaftFoldSpeed * g.noiseSpeed;
    _shaft.rippleNoise = 0;
    _shaft.phaseSpread = 1;

    _shaft.alphaBase = c.shaftAlphaBase;
    _shaft.alphaTop = c.shaftAlphaTop;
    _shaft.alphaCurve = c.shaftAlphaCurve;
    _shaft.emissionBase = c.shaftEmissionBase;
    _shaft.emissionTop = c.shaftEmissionTop;
    _shaft.emissionCurve = c.shaftEmissionCurve;

    _shaft.body = c.shaftBody;
    _shaft.footFade = c.shaftFootFade;
    _shaft.headFade = c.shaftHeadFade;
    _shaft.edgeFade = c.shaftEdgeFade;
    _shaft.graze = c.shaftGraze;
    _shaft.grazeFloor = c.shaftGrazeFloor;
    _shaft.softFade = c.shaftSoftFade;
    _shaft.tintSpread = c.shaftTintSpread;
    _shaft.opacity = c.shaftOpacity * fade * g.opacity;
    _shaft.glow = c.shaftGlow * g.glow;

    _shaft.coreWidth = c.shaftCore;
    _shaft.canopy = c.shaftCanopy;
    _shaft.canopySoft = c.shaftCanopySoft;
    _shaft.canopyScale = c.shaftCanopyScale * g.noiseFrequency;
    _shaft.mote = c.shaftMote;
    _shaft.moteScale = c.shaftMoteScale;
    _shaft.moteSize = c.shaftMoteSize;
    _shaft.moteDrift = c.shaftMoteDrift * g.noiseSpeed;

    _shaft.colorCore = c.colorShaft;
    _shaft.colorA = c.colorShaftEdge;
    _shaft.colorMote = c.colorShaftMote;
    _shaft.colorBody = c.colorShaftBody;

    this.curtain.update(this.age, _shaft);
  }

  onSpawn(): void {
    const c = settings.grovecall;

    this.leafEmitter.reset();
    this.pollenEmitter.reset();
    this.seed = rand() * 100;
    this.callTime = -1;
    this.callDistance = 0;

    this.field.plant(c.trees, 0);
    this.curtain.roll(this.seed);
    this.curtain.visible = true;

    this.fillShape();
    this.field.syncGeometry(this.treeShape);
    this.syncMaterial();
    this.field.update(this.age, this.fillParams(), 0);
    this.syncShafts(0, 0);
  }

  /** One trunk breaking the surface: roots split the floor, soil goes up, and the opening canopy
   * throws its own litter. */
  private onBreach(index: number, position: THREE.Vector3, radius: number, _height: number): void {
    const c = settings.grovecall;
    const g = settings.global;
    const time = frame.uTime.value;

    _emit.position = position;
    _emit.radius = radius * 1.2;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.soilSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.75;
    _emit.life = c.soilLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 10;
    _emit.tint = null;
    _emit.time = time;
    this.soil.emit(Math.round(c.soilBreach * g.particleCount), _emit);

    this.ctx.decals.spawn(DecalType.CRACK, position, {
      radius: c.rootRadius * randRange(0.8, 1.25),
      life: c.rootLife,
      width: c.rootWidth,
      intensity: c.rootIntensity,
      colorA: getColor(c.colorRootA),
      colorB: getColor(c.colorRootB),
    });
    this.ctx.decals.spawn(DecalType.DUSTRING, position, {
      radius: c.duffRadius * randRange(0.8, 1.2),
      life: c.duffLife,
      intensity: c.duffIntensity,
      colorA: getColor(c.colorDuffA),
      colorB: getColor(c.colorDuffB),
    });

    // From the crown, not the roots, so the two read as one tree.
    _pos.copy(position);
    _pos.y += this.field.heightOf(index, this.params) * 0.8;
    _emit.position = _pos;
    _emit.radius = this.field.radiusOf(index, this.params) * 1.1;
    _emit.direction = _dir.set(0, -0.2, 0);
    _emit.speed = c.leafSpeed * 1.6;
    _emit.spread = 1.0;
    _emit.size = 0.16;
    _emit.life = c.leafLifetime;
    _emit.spin = c.leafSpin;
    this.leaves.emit(Math.round(c.leafBurst * g.particleCount), _emit);
  }

  /** Root cracks laid along the floor as the call runs out to the circle. */
  private callFx(): void {
    const c = settings.grovecall;
    const step = 1 / Math.max(0.05, c.callRate);

    while (this.front - this.callDistance >= step) {
      this.callDistance += step;
      const s = saturate(this.callDistance / this.length);
      this.pointAt(s, _pos);
      const wander = 0.4 + s * 0.6;
      _pos.x += this.side.x * randRange(-wander, wander);
      _pos.z += this.side.z * randRange(-wander, wander);

      this.ctx.decals.spawn(DecalType.CRACK, _pos, {
        radius: c.callRadius * randRange(0.7, 1.4),
        life: c.callLife,
        width: c.rootWidth,
        intensity: c.rootIntensity * 0.7,
        colorA: getColor(c.colorRootA),
        colorB: getColor(c.colorRootB),
      });
    }
  }

  /** Leaves shedding off the canopies and pollen hanging in the beams. */
  private groveFx(dt: number, scale: number): void {
    const c = settings.grovecall;
    const g = settings.global;
    const time = frame.uTime.value;
    const count = this.field.count;
    if (count < 1) return;

    const leafCount = Math.round(this.leafEmitter.tick(dt, c.leafRate * scale) * g.particleCount);
    if (leafCount > 0) {
      // Off a canopy, not off the ring.
      const i = Math.min(count - 1, (rand() * count) | 0);
      const emerge = this.field.emergenceOf(i, this.age, this.params);
      if (emerge > 0.4) {
        this.field.positionOf(i, this.params, _pos);
        _pos.y += this.field.heightOf(i, this.params) * randRange(0.62, 0.98);
        _emit.position = _pos;
        _emit.radius = this.field.radiusOf(i, this.params);
        _emit.direction = _dir.set(0, -0.4, 0);
        _emit.speed = c.leafSpeed;
        _emit.speedVariance = 0.8;
        _emit.spread = 1.0;
        _emit.inherit = null;
        _emit.anchor = null;
        _emit.size = 0.15;
        _emit.sizeVariance = 0.7;
        _emit.life = c.leafLifetime;
        _emit.lifeVariance = 0.45;
        _emit.spin = c.leafSpin;
        _emit.tint = null;
        _emit.time = time;
        this.leaves.emit(leafCount, _emit);
      }
    }

    const pollenCount = Math.round(this.pollenEmitter.tick(dt, c.pollenRate * scale) * g.particleCount);
    if (pollenCount > 0) {
      const angle = rand() * TAU;
      const r = this.radius * c.shaftSpread * Math.sqrt(rand());
      _pos.copy(this.centre);
      _pos.x += Math.cos(angle) * r;
      _pos.z += Math.sin(angle) * r;
      _pos.y = c.shaftTop * randRange(0.15, 0.85);
      _emit.position = _pos;
      _emit.radius = c.shaftWidth * 0.5;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.pollenSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.size = 0.08;
      _emit.sizeVariance = 0.6;
      _emit.life = c.pollenLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.time = time;
      this.pollen.emit(pollenCount, _emit);
    }
  }

  private syncParticles(): void {
    const c = settings.grovecall;
    const g = settings.global;

    this.leaves.setGradient(getColor(c.colorLeafA), getColor(c.colorLeafB), getColor(c.colorLeafC), getColor(c.colorLeafD));
    this.leaves.uniforms.uGravity.value.set(0, c.leafGravity, 0);
    this.leaves.uniforms.uSizeScale.value = c.leafSize * g.particleSize * 7;
    this.leaves.uniforms.uLifeScale.value = c.leafLifetime * 0.5 * g.particleLifetime;
    this.leaves.uniforms.uSpeedScale.value = g.particleSpeed;
    this.leaves.uniforms.uOpacity.value = g.opacity;
    this.leaves.uniforms.uTurbulence.value = c.leafDrift * g.turbulence;

    this.pollen.setGradient(getColor(c.colorPollenA), getColor(c.colorPollenB), getColor(c.colorPollenC), getColor(c.colorPollenD));
    this.pollen.uniforms.uGravity.value.set(0, c.pollenRise, 0);
    this.pollen.uniforms.uSizeScale.value = c.pollenSize * g.particleSize * 7;
    this.pollen.uniforms.uLifeScale.value = c.pollenLifetime * 0.5 * g.particleLifetime;
    this.pollen.uniforms.uSpeedScale.value = g.particleSpeed;
    this.pollen.uniforms.uOpacity.value = g.opacity;
    this.pollen.uniforms.uGlow.value = 0.9 * g.glow;
    this.pollen.uniforms.uTurbulence.value = c.pollenTurbulence * g.turbulence;

    this.soil.setGradient(getColor(c.colorSoilA), getColor(c.colorSoilB), getColor(c.colorSoilC), getColor(c.colorSoilD));
    this.soil.uniforms.uGravity.value.set(0, c.soilGravity, 0);
    this.soil.uniforms.uSizeScale.value = c.soilSize * g.particleSize * 7;
    this.soil.uniforms.uLifeScale.value = g.particleLifetime;
    this.soil.uniforms.uSpeedScale.value = g.particleSpeed;
    this.soil.uniforms.uOpacity.value = g.opacity;
  }

  onTravel(dt: number): void {
    const c = settings.grovecall;
    const p = this.fillParams();

    this.fillShape();
    this.field.syncGeometry(this.treeShape);
    this.syncMaterial();
    this.syncParticles();

    // Nothing is triggered yet; the field is still updated so the settings reshape what is
    // about to arrive.
    this.field.update(this.age, p, 0);
    this.syncShafts(0, 0);

    this.callFx();
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  /** The call lands: a wave runs round the ring and lets the trunks go, starting on the far side
   * and breaking towards the caster. */
  onImpact(): void {
    const c = settings.grovecall;
    const g = settings.global;
    const time = frame.uTime.value;
    const p = this.fillParams();

    this.callTime = this.age;

    const count = this.field.count;
    for (let i = 0; i < count; i++) {
      this.field.positionOf(i, p, _pos);
      // The bearing from each tree's live place, against the heading: 0 is the far side.
      const bearing = Math.atan2(_pos.x - this.centre.x, _pos.z - this.centre.z);
      const heading = Math.atan2(this.direction.x, this.direction.z);
      let turn = (bearing - heading) / TAU;
      turn -= Math.floor(turn);
      const delay = turn * c.sweepTime + hash11(i * 7.31 + this.seed) * c.sweepStagger;
      this.field.triggerIndex(this.age, i, delay);
    }

    _centre.copy(this.centre);
    _pos.copy(this.centre).setY(c.treeHeight * 0.35);

    this.ctx.bursts.spawn(BurstMode.STORM, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.8,
      intensity: c.burstIntensity,
      opacity: 0.8,
      fresnel: 1.4,
      displace: 0.6,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _emit.position = _pos;
    _emit.radius = this.radius * 0.9;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.leafSpeed * 2.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.18;
    _emit.sizeVariance = 0.8;
    _emit.life = c.leafLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = c.leafSpin * 1.5;
    _emit.tint = null;
    _emit.time = time;
    this.leaves.emit(Math.round(c.burstLeaves * g.particleCount), _emit);

    _emit.position = _centre;
    _emit.radius = this.radius * 0.7;
    _emit.speed = c.soilSpeed * 1.5;
    _emit.size = 0.13;
    _emit.life = c.soilLifetime * 1.2;
    _emit.spin = 12;
    this.soil.emit(Math.round(c.burstSoil * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const p = this.fillParams();

    this.fillShape();
    this.field.syncGeometry(this.treeShape);
    this.syncMaterial();
    this.syncParticles();

    const retract = t <= 1 ? 0 : saturate(t - 1);
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(retract);

    this.field.update(this.age, p, retract);
    // The shafts hold while the grove stands and die with the canopies that gate them.
    this.syncShafts(this.grown(), fade);

    this.groveFx(dt, fade * (t <= 1 ? 1 : 0.35));

    // The light sits in the middle of the grove once it has arrived.
    this.position.copy(this.centre).setY(settings.grovecall.treeHeight * 0.45);
  }

  onDestroy(): void {
    this.field.clear();
    this.curtain.reset();
    this.callTime = -1;
  }

  dispose(): void {
    this.field.dispose();
    this.curtain.dispose();
    super.dispose();
  }
}
