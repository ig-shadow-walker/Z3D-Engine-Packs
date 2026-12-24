// Thornwake: a bramble erupts along the aimed line (the reference's ThornwakeAbility.js). A growth
// front runs the cast; curved, barbed thorns punch up out of the floor behind it on staggered
// clocks, throwing soil and leaf; a knot of them closes over the impact point; the bed stands,
// then withers back into the ground.
//
// Vines thread the thorns into one mass: each picks two standing thorns near each other (a
// deterministic walk from two dice of its own) and hangs a sagging strand from low on one to high
// on the other, worked out again every frame from where the thorns are now. They hang slack while
// the field comes up and pull taut when the front lands. Twelve vines are three FilamentPaths of
// four LINK roles each (a role carries one pair of anchors).

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { FilamentPaths, MAX_FILAMENT_ROLES, filamentLook } from "../../vfx/filament_paths";
import { GrowthEmerge, GrowthField, GrowthLayout, type GrowthParams, growthDisruptUniforms } from "../../vfx/growth_field";
import type { ShapeOptions } from "../../wesl";
import thornWesl from "./thornwake.wesl?raw";

const TAU = Math.PI * 2;

/** The most thorns a cast. */
const MAX_THORNS = 96;
/** Distinct thorn silhouettes. */
const VARIANTS = 3;
/** Filament strips; each holds four vines. */
const WEAVES = 3;
const MAX_VINES = WEAVES * MAX_FILAMENT_ROLES;
/** Parallel filaments one vine may carry. */
const MAX_VINE_STRANDS = 4;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _target = new THREE.Vector3();
const _va = new THREE.Vector3();
const _vb = new THREE.Vector3();
const _probe = new THREE.Vector3();

interface ThornShape {
  sides: number;
  taper: number;
  curve: number;
  barbs: number;
  barbLength: number;
  barbTilt: number;
  barbSpread: number;
  rough: number;
}

/** Ring heights up the shaft, crowded low where the taper works. */
const RING_T = [0, 0.1, 0.24, 0.42, 0.62, 0.82];

/** A tapered, swept, barbed spike on the unit shape (footprint within 0.5 of the axis, point at
 * 1). The axis drifts sideways by `curve` t^1.7 so the thorn hooks over; the radius is
 * 0.5 (1 - t)^taper, a needle with a thick heel; the barbs point back down the stem. */
function createThornGeometry(seed: number, shape: ThornShape): THREE.BufferGeometry {
  const { curve, barbLength, barbTilt, barbSpread, rough } = shape;
  const faces = Math.max(3, Math.min(8, Math.round(shape.sides)));
  const barbCount = Math.max(0, Math.min(5, Math.round(shape.barbs)));
  const power = Math.max(0.2, shape.taper);

  const bendAngle = hash11(seed * 1.77) * TAU;
  const bendX = Math.cos(bendAngle);
  const bendZ = Math.sin(bendAngle);

  const shaftRadius = (t: number) => 0.5 * Math.pow(Math.max(1e-4, 1 - t), power);
  const drift = (t: number) => curve * 0.5 * Math.pow(t, 1.7);

  // Jittered once and shared by every ring, so the facets stay straight edges up the shaft.
  const angles: number[] = [];
  for (let i = 0; i < faces; i++) {
    const jitter = (hash11(seed * 3.13 + i * 7.7) - 0.5) * (TAU / faces) * 0.5 * rough;
    angles.push((i / faces) * TAU + jitter);
  }

  const rings = RING_T.map((t, ringIndex) => {
    const baseR = shaftRadius(t);
    const dx = bendX * drift(t);
    const dz = bendZ * drift(t);
    const y = t + (hash11(seed * 5.9 + ringIndex * 2.3) - 0.5) * 0.05 * rough * (t > 0 ? 1 : 0);
    return angles.map((angle, i) => {
      const wobble = 1 + (hash11(seed * 11.1 + ringIndex * 13.7 + i * 3.9) - 0.5) * rough * 1.2;
      const r = Math.max(0.002, baseR * wobble);
      return [Math.cos(angle) * r + dx, y, Math.sin(angle) * r + dz];
    });
  });

  const apex = [bendX * drift(1) + (hash11(seed * 17.3) - 0.5) * 0.05 * rough, 1, bendZ * drift(1) + (hash11(seed * 19.7) - 0.5) * 0.05 * rough];
  const floorCentre = [0, 0, 0];

  const positions: number[] = [];
  const push = (p: number[]) => positions.push(p[0], p[1], p[2]);

  for (let ring = 0; ring < rings.length - 1; ring++) {
    const lower = rings[ring];
    const upper = rings[ring + 1];
    for (let i = 0; i < faces; i++) {
      const j = (i + 1) % faces;
      push(lower[i]); push(lower[j]); push(upper[i]);
      push(lower[j]); push(upper[j]); push(upper[i]);
    }
  }

  const top = rings[rings.length - 1];
  const base = rings[0];
  for (let i = 0; i < faces; i++) {
    const j = (i + 1) % faces;
    // The point, then the underside.
    push(top[i]); push(top[j]); push(apex);
    push(floorCentre); push(base[j]); push(base[i]);
  }

  // The barbs, on golden-ratio bearings with a scatter (even spacing stacks into a helix).
  for (let k = 0; k < barbCount; k++) {
    const roll = hash11(seed * 23.7 + k * 5.13);
    const t = 0.16 + 0.64 * ((k + 0.3 + 0.4 * roll) / Math.max(1, barbCount));
    const bearing = (k * 0.61803 + barbSpread * hash11(seed * 31.1 + k * 9.7)) * TAU;
    const cos = Math.cos(bearing);
    const sin = Math.sin(bearing);

    const shaft = shaftRadius(t);
    const cx = bendX * drift(t) + cos * shaft * 0.75;
    const cy = t;
    const cz = bendZ * drift(t) + sin * shaft * 0.75;

    // Outward, then tipped towards the floor by the tilt.
    let dxx = cos;
    let dyy = barbTilt;
    let dzz = sin;
    const dl = Math.hypot(dxx, dyy, dzz) || 1;
    dxx /= dl; dyy /= dl; dzz /= dl;

    const length = barbLength * (0.75 + 0.5 * hash11(seed * 41.3 + k * 3.7));
    const tip = [cx + dxx * length, cy + dyy * length, cz + dzz * length];

    let ux = -dzz;
    let uy = 0;
    let uz = dxx;
    const ul = Math.hypot(ux, uy, uz) || 1;
    ux /= ul; uy /= ul; uz /= ul;
    const vx = dyy * uz - dzz * uy;
    const vy = dzz * ux - dxx * uz;
    const vz = dxx * uy - dyy * ux;

    const root = Math.max(0.012, shaft * 0.55);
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

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  return geometry;
}

/** The thorns' material (the reference's `createBarkMaterial`): lit, see-through, front faces
 * only, writing depth. */
function barkMaterial(): Omit<ShapeOptions, "geometry"> {
  return {
    name: "Thornwake thorns",
    source: thornWesl,
    blend: "blend",
    lit: true,
    doubleSided: false,
    depthWrite: true,
    uniforms: {
      uColorBark: new THREE.Color(), uColorHeart: new THREE.Color(), uColorMoss: new THREE.Color(),
      uColorTip: new THREE.Color(), uColorSap: new THREE.Color(),
      uGrain: 0.6, uGrainScale: 5.5, uMoss: 0.42, uMossScale: 2.4, uTipStart: 0.6, uTipSharp: 1.8, uTipGlow: 1.5,
      uTaper: 2.3, uBarbEdge: 0.055, uBarbSpan: 0.075, uSapGlow: 2.4, uGlow: 1.0, uOpacity: 1, uRoughness: 0.74,
      ...growthDisruptUniforms(),
    },
  };
}

export default class Thornwake extends Ability {
  private field!: GrowthField;
  private weaves: FilamentPaths[] = [];
  private chaff!: ParticleSystem;
  private motes!: ParticleSystem;
  private soil!: ParticleSystem;
  private chaffEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;
  private thornShape!: ThornShape;
  private params: GrowthParams = {};
  private look = filamentLook();
  private seed = 0;
  /** Which thorn each vine starts from, 0..1. */
  private vineStart = new Float32Array(MAX_VINES);
  /** How far ahead each vine begins looking for a partner, 0..1. */
  private vineStep = new Float32Array(MAX_VINES);
  /** The age each vine first had both ends clear, or -1. */
  private vineTime = new Float32Array(MAX_VINES);
  private liveStrands = 0;
  /** The age the cinch is measured from: the impact. */
  private cinchFrom = 1e9;

  createShaders(): void {
    this.thornShape = { sides: 5, taper: 2.3, curve: 0.48, barbs: 3, barbLength: 0.19, barbTilt: -0.5, barbSpread: 0.62, rough: 0.34 };
    this.fillShape();

    this.field = new GrowthField(this.group, {
      geometry: (variant, shape) => createThornGeometry(3.7 + variant * 19.3, shape),
      material: barkMaterial(),
      shape: this.thornShape,
      variants: VARIANTS,
      capacity: MAX_THORNS,
      renderOrder: 2,
    });
    this.field.onBreach = (index, position, radius, height) => this.onBreach(index, position, radius, height);

    // Few samples: a vine is a metre or two of smooth sag.
    this.weaves = [];
    for (let w = 0; w < WEAVES; w++) {
      this.weaves.push(new FilamentPaths(this.group, { samples: 36, capacity: MAX_FILAMENT_ROLES * MAX_VINE_STRANDS, renderOrder: 10 }));
    }

    this.params = { layout: GrowthLayout.LINE, emerge: GrowthEmerge.PUSH, origin: this.origin, direction: this.direction, side: this.side, length: 1 };
    this.seed = 0;
    this.liveStrands = 0;
    this.cinchFrom = 1e9;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Leaf and husk torn off the growth: matter, lit and not added.
    this.chaff = particles.get("thornwake.chaff", { capacity: 2400, shape: ParticleShape.LEAF, additive: false, lit: true, softFade: 0.3 });
    this.chaff.uniforms.uDrag.value = 1.9;
    this.chaff.uniforms.uEndSize.value = 0.85;
    this.chaff.uniforms.uSizeIn.value = 0.05;
    this.chaff.uniforms.uFadeIn.value = 0.06;
    this.chaff.uniforms.uFadeOut.value = 0.45;

    // Spores lifting off the bed: added, curled, slow.
    this.motes = particles.get("thornwake.motes", { capacity: 1800, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.5 });
    this.motes.uniforms.uDrag.value = 1.5;
    this.motes.uniforms.uEndSize.value = 0.2;
    this.motes.uniforms.uSizeIn.value = 0.08;
    this.motes.uniforms.uFadeIn.value = 0.12;
    this.motes.uniforms.uFadeOut.value = 0.5;

    // Soil kicked out of the hole a thorn came through.
    this.soil = particles.get("thornwake.soil", { capacity: 1600, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.soil.uniforms.uDrag.value = 0.4;
    this.soil.uniforms.uEndSize.value = 0.7;
    this.soil.uniforms.uFadeOut.value = 0.6;

    this.chaffEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.field.count + this.liveStrands;
  }
  /** The bed stands after the front lands. */
  get impactDuration(): number {
    return Math.max(0.1, settings.thornwake.lifetime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.1, settings.thornwake.fadeTime);
  }
  /** Growth doesn't gutter: a slow breath. */
  lightShimmer(): number {
    return 0.88 + 0.12 * Math.sin(this.age * 4.1) * Math.sin(this.age * 1.7);
  }

  private fillShape(): ThornShape {
    const c = settings.thornwake;
    const s = this.thornShape;
    s.sides = c.thornSides;
    s.taper = c.thornTaper;
    s.curve = c.thornCurve;
    s.barbs = c.thornBarbs;
    s.barbLength = c.thornBarbLength;
    s.barbTilt = c.thornBarbTilt;
    s.barbSpread = c.thornBarbSpread;
    s.rough = c.thornRough;
    return s;
  }

  private fillParams(): GrowthParams {
    const c = settings.thornwake;
    const p = this.params;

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

    p.radiusNear = c.radiusNear;
    p.radius2 = c.radius2;
    p.radiusCurve = c.radiusCurve;
    p.radiusJitter = c.radiusJitter;

    p.lean = c.lean;
    p.leanJitter = c.leanJitter;
    p.leanRamp = c.leanRamp;
    p.leanForward = c.leanForward;
    p.leanOutward = c.leanOutward;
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

  /** The shared filament look, from the `vine*` settings. */
  private fillLook(): ReturnType<typeof filamentLook> {
    const c = settings.thornwake;
    const g = settings.global;
    const look = this.look;

    look.width = c.vineWidth;
    look.glowWidth = c.vineGlowWidth;
    look.glowOpacity = c.vineGlowOpacity;

    look.jitter = c.vineKink;
    look.jitterScale = c.vineKinkScale;
    look.octaves = c.vineOctaves;
    look.jitterFalloff = c.vineKinkFalloff;
    look.crawl = c.vineCrawl;
    look.pinch = c.vinePinch;
    look.restrike = c.vineRestrike;

    look.flicker = c.vineFlicker;
    look.flickerSpeed = c.vineFlickerSpeed;
    look.strandFlash = c.vineStrandFlash;

    look.coreSharp = c.vineCoreSharp;
    look.glowFalloff = c.vineGlowFalloff;
    look.softFade = c.vineSoftFade;

    look.opacity = c.vineOpacity;
    look.glow = c.vineGlow;
    look.colorCore = c.colorVineCore;
    look.colorInner = c.colorVineInner;
    look.colorOuter = c.colorVineOuter;
    look.colorHalo = c.colorVineHalo;

    look.randomness = g.randomness;
    look.noiseStrength = g.noiseStrength;
    look.noiseFrequency = g.noiseFrequency;
    look.noiseSpeed = g.noiseSpeed;
    look.opacityScale = g.opacity;
    look.glowScale = g.glow;
    return look;
  }

  /** The palette and every shading control into the bark. */
  private syncMaterial(): void {
    const c = settings.thornwake;
    const g = settings.global;
    const u = this.field.u;

    u.uColorBark.value.copy(getColor(c.colorBark));
    u.uColorHeart.value.copy(getColor(c.colorHeart));
    u.uColorMoss.value.copy(getColor(c.colorMoss));
    u.uColorTip.value.copy(getColor(c.colorTip));
    u.uColorSap.value.copy(getColor(c.colorSap));

    u.uGrain.value = c.barkGrain * g.shaderIntensity;
    u.uGrainScale.value = c.barkGrainScale * g.noiseFrequency;
    u.uMoss.value = c.mossAmount * g.shaderIntensity;
    u.uMossScale.value = c.mossScale * g.noiseFrequency;
    u.uTipStart.value = c.tipStart;
    u.uTipSharp.value = c.tipSharp;
    u.uTipGlow.value = c.tipGlow;
    // The shader rebuilds the shaft's profile from the same exponent as the geometry.
    u.uTaper.value = c.thornTaper;
    u.uBarbEdge.value = c.barbEdge;
    u.uBarbSpan.value = c.barbSpan;
    u.uSapGlow.value = c.sapGlow;
    u.uGlow.value = c.barkGlow * g.glow;

    u.uRoughness.value = c.barkRough;
    u.uOpacity.value = c.barkOpacity * g.opacity;
  }

  /** The height a share `grip` of the way up thorn `index` is now, riding the PUSH placement
   * down while the thorn is still coming out of the ground. */
  private gripHeight(index: number, emerge: number, grip: number, p: GrowthParams): number {
    const height = this.field.heightOf(index, p);
    const settled = Math.min(1, Math.max(0, emerge));
    return height * ((settled - 1) * (p.emergeSink ?? 0.85) + grip * settled);
  }

  /** Threads every vine again from where the thorns stand now. `fade`: 1 while the bramble
   * stands, to 0 as it withers. */
  private syncVines(fade: number): void {
    const c = settings.thornwake;
    const p = this.params;
    const look = this.fillLook();

    const count = this.field.count;
    const wanted = Math.max(0, Math.min(MAX_VINES, Math.round(c.vines)));
    const strands = Math.max(1, Math.min(MAX_VINE_STRANDS, Math.round(c.vineStrands)));
    const reach = Math.max(1, Math.min(MAX_THORNS - 1, Math.round(c.vineReach)));
    const maxSpan = Math.max(0.05, c.vineMaxSpan);
    const gate = c.vineBirth;
    const grow = Math.max(0.02, c.vineGrow);

    // Slack while the field comes up; it cinches once the front has landed.
    const cinch =
      this.phase === AbilityPhase.TRAVEL
        ? c.vineTaut
        : lerp(c.vineTaut, c.vineCinch, Easing.outCubic(saturate((this.age - this.cinchFrom) / Math.max(0.02, c.cinchTime))));

    let strandTotal = 0;

    for (let v = 0; v < MAX_VINES; v++) {
      const role = this.weaves[(v / MAX_FILAMENT_ROLES) | 0].role(v % MAX_FILAMENT_ROLES);

      if (v >= wanted || count < 2) {
        role.retire();
        this.vineTime[v] = -1;
        continue;
      }

      // Where it roots. A die on a thorn still buried walks back down the cast to the nearest
      // one standing, so the weave chases the front out.
      let a = Math.min(count - 1, Math.floor(this.vineStart[v] * count));
      let emergeA = this.field.emergenceOf(a, this.age, p);
      for (let k = 1; k < count && emergeA < gate; k++) {
        a = (a - 1 + count) % count;
        emergeA = this.field.emergenceOf(a, this.age, p);
      }
      if (emergeA < gate) {
        role.retire();
        this.vineTime[v] = -1;
        continue;
      }

      // The partner: the first neighbour whose live span fits, starting at a die of its own so
      // vines rooted near each other don't all reach for the same one.
      this.field.positionOf(a, p, _va);
      _va.y += this.gripHeight(a, emergeA, c.vineGripLow, p);

      const first = 1 + Math.floor(this.vineStep[v] * reach);
      let b = -1;
      for (let k = 0; k < reach; k++) {
        const offset = 1 + ((first - 1 + k) % reach);
        const candidate = (a + offset) % count;
        if (candidate === a) continue;
        const e = this.field.emergenceOf(candidate, this.age, p);
        if (e < gate) continue;
        this.field.positionOf(candidate, p, _probe);
        _probe.y += this.gripHeight(candidate, e, c.vineGripHigh, p);
        if (_probe.distanceTo(_va) > maxSpan) continue;
        b = candidate;
        _vb.copy(_probe);
        break;
      }

      if (b < 0) {
        role.retire();
        this.vineTime[v] = -1;
        continue;
      }

      // Stamped on the frame the pair first became threadable.
      if (this.vineTime[v] < 0) this.vineTime[v] = this.age;
      const drawn = saturate((this.age - this.vineTime[v]) / grow);

      role.count = strands;
      role.link(_va, _vb, c.vineSlack, c.vineCurve, c.vineSwing, c.vineSwingSpeed, saturate(cinch), c.vineSpread);
      role.style(1, 1, 1, c.vineGroundDamp);
      role.ends(c.vineEndFade, c.vineEndFade, c.vineEndTaper, c.vineEndTaper);
      role.draw(drawn, c.vineTipLength, c.vineFloor, c.vineTipGlow * (1 - drawn));

      strandTotal += strands;
    }

    for (let w = 0; w < WEAVES; w++) this.weaves[w].sync(look, fade, this.seed + w * 3.1);
    this.liveStrands = strandTotal;
  }

  onSpawn(): void {
    const c = settings.thornwake;

    this.chaffEmitter.reset();
    this.moteEmitter.reset();
    this.seed = rand() * 100;
    this.cinchFrom = 1e9;

    for (let v = 0; v < MAX_VINES; v++) {
      this.vineStart[v] = rand();
      this.vineStep[v] = rand();
      this.vineTime[v] = -1;
    }

    this.field.plant(c.thorns, c.clusterShare);

    this.fillShape();
    this.field.syncGeometry(this.thornShape);
    this.syncMaterial();
    this.fillParams();
    this.field.update(this.age, this.params, 0);
    this.syncVines(1);
  }

  /** One thorn breaking the surface: chips, litter and a split in the floor. */
  private onBreach(index: number, position: THREE.Vector3, radius: number, _height: number): void {
    const c = settings.thornwake;
    const g = settings.global;
    const time = frame.uTime.value;

    _emit.position = position;
    _emit.radius = radius * 1.4;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.soilSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.85;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.soilLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 9;
    _emit.tint = null;
    _emit.time = time;
    this.soil.emit(Math.round(c.soilBreach * g.particleCount), _emit);

    _emit.speed = c.chaffSpeed;
    _emit.spread = 1.0;
    _emit.size = 0.18;
    _emit.life = c.chaffLifetime;
    _emit.spin = c.chaffSpin;
    this.chaff.emit(Math.round(c.chaffBreach * g.particleCount), _emit);

    this.ctx.decals.spawn(DecalType.DUSTRING, position, {
      radius: c.dustRadius * randRange(0.7, 1.3),
      life: c.dustLife,
      intensity: c.dustIntensity,
      colorA: getColor(c.colorDustA),
      colorB: getColor(c.colorDustB),
    });

    // Only some breaches split the floor, or the corridor turns into a mat of cracks.
    if (hash11(index * 3.77 + this.seed) < c.crackChance) {
      this.ctx.decals.spawn(DecalType.CRACK, position, {
        radius: c.crackRadius * randRange(0.7, 1.4),
        life: c.crackLife,
        width: c.crackWidth,
        intensity: c.crackIntensity,
        colorA: getColor(c.colorCrackA),
        colorB: getColor(c.colorCrackB),
      });
    }
  }

  /** The steady shed off the standing bed, only from the part the front has passed. */
  private fieldFx(dt: number, scale: number): void {
    const c = settings.thornwake;
    const g = settings.global;
    const time = frame.uTime.value;
    const reach = this.phase === AbilityPhase.TRAVEL ? Math.max(0.03, this.u) : 1;

    const chaffCount = Math.round(this.chaffEmitter.tick(dt, c.chaffRate * scale) * g.particleCount);
    if (chaffCount > 0) {
      const s = rand() * reach;
      this.pointAt(s, _pos);
      _pos.y = lerp(c.heightNear, c.height, s) * 0.55;
      _emit.position = _pos;
      _emit.radius = lerp(c.widthNear, c.width, s) * 1.1;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.chaffSpeed * 0.55;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.16;
      _emit.sizeVariance = 0.7;
      _emit.life = c.chaffLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = c.chaffSpin;
      _emit.tint = null;
      _emit.time = time;
      this.chaff.emit(chaffCount, _emit);
    }

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      const s = rand() * reach;
      this.pointAt(s, _pos);
      _pos.y = lerp(c.heightNear, c.height, s) * 0.4;
      _emit.position = _pos;
      _emit.radius = lerp(c.widthNear, c.width, s) * 1.3;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 1.0;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }
  }

  private syncParticles(): void {
    const c = settings.thornwake;
    const g = settings.global;

    this.chaff.setGradient(getColor(c.colorChaffA), getColor(c.colorChaffB), getColor(c.colorChaffC), getColor(c.colorChaffD));
    this.chaff.uniforms.uGravity.value.set(0, c.chaffGravity, 0);
    this.chaff.uniforms.uSizeScale.value = c.chaffSize * g.particleSize * 7;
    this.chaff.uniforms.uLifeScale.value = c.chaffLifetime * 0.5 * g.particleLifetime;
    this.chaff.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chaff.uniforms.uOpacity.value = g.opacity;
    this.chaff.uniforms.uTurbulence.value = 0.5 * g.turbulence;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 0.8 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.soil.setGradient(getColor(c.colorSoilA), getColor(c.colorSoilB), getColor(c.colorSoilC), getColor(c.colorSoilD));
    this.soil.uniforms.uGravity.value.set(0, c.soilGravity, 0);
    this.soil.uniforms.uSizeScale.value = c.soilSize * g.particleSize * 7;
    this.soil.uniforms.uLifeScale.value = g.particleLifetime;
    this.soil.uniforms.uSpeedScale.value = g.particleSpeed;
    this.soil.uniforms.uOpacity.value = g.opacity;
  }

  onTravel(dt: number): void {
    const c = settings.thornwake;
    const p = this.fillParams();

    this.fillShape();
    this.field.syncGeometry(this.thornShape);
    this.syncMaterial();
    this.syncParticles();

    this.field.triggerUpTo(this.age, this.u, c.riseStagger, c.frontBias, false);
    this.field.update(this.age, p, 0);
    this.syncVines(1);

    this.fieldFx(dt, 1);
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.thornwake;
    const g = settings.global;
    const time = frame.uTime.value;

    // The knot at the end goes up now, and the weave starts pulling taut.
    this.field.triggerUpTo(this.age, 1, c.riseStagger, c.frontBias, true);
    this.cinchFrom = this.age;

    this.pointAt(1, _target);
    _pos.copy(_target).setY(c.height * 0.4);

    this.ctx.bursts.spawn(BurstMode.STORM, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.5,
      displace: 0.7,
      squash: 0.85,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.decals.spawn(DecalType.CRACK, _target, {
      radius: c.crackRadius * 3.2,
      life: c.crackLife * 1.3,
      width: c.crackWidth * 1.4,
      intensity: c.crackIntensity * 1.3,
      colorA: getColor(c.colorCrackA),
      colorB: getColor(c.colorCrackB),
    });
    this.ctx.decals.spawn(DecalType.DUSTRING, _target, {
      radius: c.dustRadius * 3.0,
      life: c.dustLife * 1.4,
      intensity: c.dustIntensity * 1.2,
      colorA: getColor(c.colorDustA),
      colorB: getColor(c.colorDustB),
    });

    _emit.position = _pos;
    _emit.radius = c.clusterRadius;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.chaffSpeed * 1.8;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.2;
    _emit.sizeVariance = 0.8;
    _emit.life = c.chaffLifetime * 1.3;
    _emit.lifeVariance = 0.6;
    _emit.spin = c.chaffSpin * 1.4;
    _emit.tint = null;
    _emit.time = time;
    this.chaff.emit(Math.round(c.burstChaff * g.particleCount), _emit);

    _emit.position = _target;
    _emit.radius = c.clusterRadius * 0.7;
    _emit.speed = c.soilSpeed * 1.6;
    _emit.size = 0.11;
    _emit.life = c.soilLifetime * 1.2;
    _emit.spin = 11;
    this.soil.emit(Math.round(c.burstSoil * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.6 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.thornwake;
    const p = this.fillParams();

    this.fillShape();
    this.field.syncGeometry(this.thornShape);
    this.syncMaterial();
    this.syncParticles();

    // The field sinks on the second half; the vines go with it, fading out a moment ahead.
    const retract = t <= 1 ? 0 : saturate(t - 1);
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(retract);

    // Whatever the front never reached still comes up.
    this.field.triggerUpTo(this.age, 1, c.riseStagger, c.frontBias, true);
    this.field.update(this.age, p, retract);
    this.syncVines(fade);

    this.fieldFx(dt, fade * (t <= 1 ? 0.55 : 0.2));

    // The light settles onto the knot at the far end.
    this.pointAt(1, this.position).setY(c.height * 0.35);
  }

  onDestroy(): void {
    this.field.clear();
    for (let w = 0; w < WEAVES; w++) this.weaves[w].clear();
    this.liveStrands = 0;
  }

  dispose(): void {
    this.field.dispose();
    for (let w = 0; w < WEAVES; w++) this.weaves[w].dispose();
    super.dispose();
  }
}
