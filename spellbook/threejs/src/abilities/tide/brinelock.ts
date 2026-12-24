// Brinelock (the reference's abilities/tide/BrinelockAbility.js): a lane of brine thrown up in
// splash crowns, and stopped.
//
// Four beats. A splash front runs down the aimed line, punching a crown into the brine every
// `crownSpacing` metres. It lands, throws the big one, and the lane rings for `lockDelay` seconds.
// Then the water goes glassy still and locks: a glaze front sweeps the lane over `glazeTime` and
// every crown in it stops mid-air as clear ice. It stands for the rest of `lifetime` and melts back
// over `fadeTime`.
//
// The ice is the water evaluated at the frame it stopped. A crown is one analytic ripple packet in
// the LiquidSurface, a closed-form function of its own age, so `surfaceAt` (a line-for-line mirror
// of the sheet shader's `lq_ripples_at`) can ask the water's height at any finger's footprint on
// the frozen frame. Every frame each finger's height roll is rewritten so the GrowthField's own
// resolver hands back exactly the sampled metres (height, near height and height jitter are pinned
// to 1). `randomness` is pinned to 1 in the growth params and the jitters carry the global
// multiplier themselves, so it can't change what the water did.
//
// The lane is drawn at full length from the first frame and this spell owns the crowns: eight
// records as fractions of the cast (down the line, across the lane), a timestamp and a strength,
// converted against this frame's sheet and handed to the pool every frame, so a crown stays where
// it was punched.
//
// The swell and chop ride the effects' clock and are ramped to zero over `stillTime` before the
// lock, so nothing pops when the water's clock stops.
//
// A cast keeps a seed, the crowns, and the moment of the lock.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { brineIceMaterial, syncBrineIce } from "../../materials/brine_ice";
import { clamp, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GrowthEmerge, GrowthField, GrowthLayout, type GrowthParams } from "../../vfx/growth_field";
import { LiquidMode, LiquidSurface, liquidParams } from "../../vfx/liquid_surface";

const TAU = Math.PI * 2;

/** Crowns held at once: the sheet's ripple slots (`RIPPLE_SLOTS` in vfx/liquid_surface). */
const CROWN_SLOTS = 8;
/** The most fingers of ice (`blades` is held to it). */
const MAX_BLADES = 216;
/** Distinct finger silhouettes. */
const BLADE_VARIANTS = 3;
/** The lane's grid resolution. */
const LANE_SEGMENTS = 128;

const _liq = liquidParams();
// The lava terms the module ships on: brine has no skin, isn't self-lit and has no glowing seams.
_liq.crust = 0;
_liq.emissive = 0;
_liq.seamGlow = 0;
_liq.meltGlow = 0;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _rel = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

interface FingerShape {
  facets: number;
  rings: number;
  taper: number;
  waist: number;
  bead: number;
  beadAt: number;
  beadWidth: number;
  shapeTwist: number;
  facetJitter: number;
}

/** A compact-support lobe: 1 at `at`, 0 outside `at ± w`, smooth at the join (so a bead near the
 * tip still closes to a point). */
function lobe(v: number, at: number, w: number): number {
  const x = (v - at) / Math.max(w, 1e-3);
  const k = 1 - x * x;
  return k <= 0 ? 0 : k * Math.sqrt(k);
}

/** One frozen splash finger in unit space (footprint within 0.5 at y = 0, tip at y = 1): a
 * tapering stalk, necked under the bead of water it was about to shed. Variant 0 keeps one bead,
 * 1 has pinched once (a big bead under a small one), 2 has lost it (a waisted stub). */
function createCrownFingerGeometry(variant: number, shape: FingerShape): THREE.BufferGeometry {
  const facets = clamp(Math.round(shape.facets), 4, 24);
  const rings = clamp(Math.round(shape.rings), 3, 32);
  const taper = Math.max(0.05, shape.taper);
  const waist = saturate(shape.waist);
  const twist = shape.shapeTwist;
  const jitter = Math.max(0, shape.facetJitter);
  const width = clamp(shape.beadWidth, 0.03, 0.45);

  let beadA = clamp(shape.beadAt, 0.2, 1 - width);
  let sizeA = Math.max(0, shape.bead);
  let beadB = 0;
  let sizeB = 0;
  let stalk = taper;
  let neck = waist;
  if (variant === 1) {
    beadA = clamp(shape.beadAt * 0.74, 0.2, 1 - width);
    sizeA *= 0.82;
    beadB = clamp(shape.beadAt * 1.16, beadA + width * 0.6, 1 - width * 0.65);
    sizeB = sizeA * 0.5;
  } else if (variant === 2) {
    sizeA *= 0.14;
    stalk = taper * 0.72;
    neck = Math.min(0.85, waist * 1.5);
  }

  // Divided by the worst case of the facet jitter, so the footprint is exactly 0.5.
  const scale = 0.5 / (1 + jitter);
  const levels = rings + 1;
  const positions = new Float32Array(levels * facets * 3);
  const indices: number[] = [];
  let write = 0;
  for (let i = 0; i < levels; i++) {
    const v = i / rings;
    let r = Math.pow(Math.max(0, 1 - v), stalk);
    // The neck: thinnest just under the drop it is shedding.
    const pinch = lobe(v, beadA * 0.6, 0.34);
    r *= 1 - neck * pinch;
    r += sizeA * lobe(v, beadA, width);
    if (sizeB > 0) r += sizeB * lobe(v, beadB, width * 0.65);
    // Never exactly zero, or the tip's normals go to NaN.
    r = Math.max(r, 0.006);
    const spin = twist * v * TAU;
    for (let f = 0; f < facets; f++) {
      const theta = (f / facets) * TAU + spin;
      // Per (variant, facet, level band), so the finger doesn't shimmer when rebuilt.
      const wobble = 1 + (hash11(variant * 91.7 + f * 13.3 + Math.floor(v * 3) * 5.1) - 0.5) * 2 * jitter;
      const rr = r * wobble * scale;
      positions[write++] = Math.cos(theta) * rr;
      positions[write++] = v;
      positions[write++] = Math.sin(theta) * rr;
    }
  }
  for (let i = 0; i < rings; i++) {
    for (let f = 0; f < facets; f++) {
      const next = (f + 1) % facets;
      const lowNear = i * facets + f;
      const lowFar = i * facets + next;
      const highNear = (i + 1) * facets + f;
      const highFar = (i + 1) * facets + next;
      indices.push(lowNear, highNear, lowFar, lowFar, highNear, highFar);
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  return geometry;
}

/** One crown: fractions of the cast, a timestamp and a strength. */
interface Crown {
  /** 0..1 down the cast. */
  along: number;
  /** -1..1 across the lane. */
  across: number;
  /** The cast's age when it was punched (-1: never). */
  born: number;
  strength: number;
}

export default class Brinelock extends Ability {
  private pool!: LiquidSurface;
  private ice!: GrowthField;
  private spray!: ParticleSystem;
  private frost!: ParticleSystem;
  private shards!: ParticleSystem;
  private sprayEmitter!: RateEmitter;
  private shardEmitter!: RateEmitter;
  private fingerShape: FingerShape = { facets: 9, rings: 13, taper: 1.35, waist: 0.34, bead: 0.38, beadAt: 0.82, beadWidth: 0.15, shapeTwist: 0.22, facetJitter: 0.16 };
  private crowns: Crown[] = [];
  /** Each crown's centre on the sheet, metres: (x along, z across) pairs. */
  private crownParam = new Float32Array(CROWN_SLOTS * 2);
  private nextCrown = 0;
  private growth: GrowthParams = {};
  /** Rolled for each cast so two lanes don't freeze in the same pattern. */
  private seed = 0;
  /** The cast's age when the brine locked, or -1. */
  private lockAt = -1;
  private locked = false;
  /** The share of the lane already paid out in crowns. */
  private crownAt = 0;
  /** Fingers drawn last frame. */
  private live = 0;
  /** The water's clock, frozen at the lock. */
  private waterNow = 0;

  createShaders(): void {
    // The brine: a heightfield is a solid, so a crown hides the lane behind it.
    this.pool = new LiquidSurface({ segments: LANE_SEGMENTS, mode: LiquidMode.POOL, depthWrite: true, doubleSide: true, renderOrder: 3, name: "brinelock.lane" });
    this.group.add(this.pool.object3D);

    // The ice: it takes the stage's shadows and throws none.
    this.fillShape();
    this.ice = new GrowthField(this.group, {
      geometry: createCrownFingerGeometry,
      material: brineIceMaterial(),
      shape: this.fingerShape,
      variants: BLADE_VARIANTS,
      capacity: MAX_BLADES,
      renderOrder: 2,
      castShadow: false,
      receiveShadow: true,
    });
    this.ice.onBreach = (_index, position, radius, height) => this.frostFx(position, radius, height);

    this.crowns = [];
    for (let i = 0; i < CROWN_SLOTS; i++) this.crowns.push({ along: 0, across: 0, born: -1, strength: 0 });
    this.nextCrown = 0;

    this.growth = {
      layout: GrowthLayout.LINE,
      // Ice arrives where the water already was: it doesn't push out of the floor.
      emerge: GrowthEmerge.SCALE,
      origin: new THREE.Vector3(),
      direction: new THREE.Vector3(0, 0, 1),
      side: new THREE.Vector3(1, 0, 0),
      length: 1,
      // Pinned: the height ramp is neutral so the height roll alone carries the water.
      heightNear: 1,
      height: 1,
      heightCurve: 1,
      heightJitter: 1,
      crown: 0,
      peak: 1,
      rubble: 0,
      randomness: 1,
    };

    this.seed = 0;
    this.lockAt = -1;
    this.locked = false;
    this.crownAt = 0;
    this.live = 0;
    this.waterNow = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // The brine in the air while the lane is live.
    this.spray = particles.get("brinelock.spray", { capacity: 3000, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.3 });
    this.spray.uniforms.uDrag.value = 1.5;
    this.spray.uniforms.uEndSize.value = 0.3;
    this.spray.uniforms.uSizeIn.value = 0.05;
    this.spray.uniforms.uFadeIn.value = 0.05;
    this.spray.uniforms.uFadeOut.value = 0.45;

    // What comes off a finger the instant it locks: slow, rising, hanging.
    this.frost = particles.get("brinelock.frost", { capacity: 2200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.5 });
    this.frost.uniforms.uDrag.value = 2.2;
    this.frost.uniforms.uEndSize.value = 0.5;
    this.frost.uniforms.uSizeIn.value = 0.08;
    this.frost.uniforms.uFadeIn.value = 0.14;
    this.frost.uniforms.uFadeOut.value = 0.5;

    // Chips off the melting ice: lit and solid against the glow.
    this.shards = particles.get("brinelock.shards", { capacity: 1400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.shards.uniforms.uDrag.value = 0.4;
    this.shards.uniforms.uEndSize.value = 0.55;
    this.shards.uniforms.uFadeOut.value = 0.6;

    this.sprayEmitter = new RateEmitter();
    this.shardEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  /** The lane rings, locks and stands, all inside the impact. */
  get impactDuration(): number {
    return Math.max(0.1, settings.brinelock.lifetime * settings.global.lifetime);
  }

  /** The melt. */
  get fadeDuration(): number {
    return Math.max(0.1, settings.brinelock.fadeTime);
  }

  /** Seconds since the lock beat should have started (-1 while travelling). Measured across the
   * phase boundary, because `lockDelay` can be dragged past `lifetime`. */
  private lockElapsed(): number {
    if (this.phase === AbilityPhase.TRAVEL) return -1;
    if (this.phase === AbilityPhase.IMPACT) return this.impactTime;
    return this.impactDuration + this.fadeTime;
  }

  /** 0..1 how far the swell has died on its way to the lock. */
  private still(): number {
    if (this.locked) return 1;
    const c = settings.brinelock;
    const window = Math.max(0.02, c.stillTime);
    return saturate((this.lockElapsed() - (c.lockDelay - window)) / window);
  }

  /** 0..1 how far the water has handed over to the ice. */
  private handover(): number {
    if (!this.locked) return 0;
    return saturate((this.age - this.lockAt) / Math.max(0.02, settings.brinelock.waterFade));
  }

  /** 0..1 the glaze front, sweeping the lane from the caster outward. */
  private glaze(): number {
    if (!this.locked) return 0;
    return saturate((this.age - this.lockAt) / Math.max(0.02, settings.brinelock.glazeTime));
  }

  /** 0..1 how far the ice has melted back into the lane. */
  private melt(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / this.fadeDuration);
  }

  /** A slot for a new crown: a free one, else the oldest (never the newest). */
  private takeSlot(): number {
    let best = 0;
    let bestAge = -1;
    for (let i = 0; i < CROWN_SLOTS; i++) {
      const record = this.crowns[i];
      if (record.strength <= 0) return i;
      const age = this.age - record.born;
      if (age > bestAge) {
        bestAge = age;
        best = i;
      }
    }
    const slot = this.nextCrown;
    this.nextCrown = (this.nextCrown + 1) % CROWN_SLOTS;
    return bestAge > 0 ? best : slot;
  }

  private pushCrown(along: number, across: number, strength: number): Crown {
    const record = this.crowns[this.takeSlot()];
    record.along = along;
    record.across = across;
    record.born = this.age;
    record.strength = Math.max(0, strength);
    return record;
  }

  /** Where a crown was punched. Worked out live: nothing is stored. */
  private crownWorld(record: Crown, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.brinelock;
    out.copy(this.origin).addScaledVector(this.direction, record.along * this.length).addScaledVector(this.side, record.across * c.laneWidth);
    out.y = c.poolHeight;
    return out;
  }

  /** A point in the sheet's own frame, metres: x along, z across (written to `out.x`, `out.z`). */
  private paramOf(point: THREE.Vector3, out: THREE.Vector3): THREE.Vector3 {
    const u = this.pool.uniforms;
    _rel.copy(point).sub(u.uAnchor.value);
    return out.set(_rel.dot(u.uAxisX.value), 0, _rel.dot(u.uAxisZ.value));
  }

  /** Converts every crown into this frame's sheet fractions and hands them to the pool (the
   * reference writes its uniform array; here the slots are refilled before `update()`, which
   * uploads them). Keeps the sheet-space centres for `surfaceAt`. */
  private writeCrowns(halfX: number, halfZ: number): void {
    this.pool.clearRipples();
    for (let i = 0; i < CROWN_SLOTS; i++) {
      const record = this.crowns[i];
      if (record.strength <= 0) {
        this.crownParam[i * 2] = 0;
        this.crownParam[i * 2 + 1] = 0;
        continue;
      }
      this.crownWorld(record, _pos);
      this.paramOf(_pos, _pos);
      this.crownParam[i * 2] = _pos.x;
      this.crownParam[i * 2 + 1] = _pos.z;
      this.pool.ripple(_pos.x / halfX, _pos.z / halfZ, record.strength, record.born);
    }
  }

  /** The brine's height above its mean plane at a point, metres: a line-for-line mirror of the
   * sheet shader's ripples at the frozen clock. The swell, chop and detail aren't mirrored: by the
   * lock they are zero. */
  private surfaceAt(point: THREE.Vector3): number {
    const c = settings.brinelock;
    this.paramOf(point, _rel);
    const px = _rel.x;
    const pz = _rel.z;
    const speed = c.rippleSpeed;
    const width = Math.max(c.rippleWidth * c.rippleWidth, 1e-4);
    const decayTime = Math.max(c.rippleDecay, 0.02);
    const spread = Math.max(c.rippleSpread, 0.05);
    const wavelength = TAU / Math.max(c.rippleLength, 0.05);
    let sum = 0;
    for (let i = 0; i < CROWN_SLOTS; i++) {
      const record = this.crowns[i];
      if (record.strength <= 0) continue;
      const age = this.waterNow - record.born;
      if (age < 0) continue;
      const dx = px - this.crownParam[i * 2];
      const dz = pz - this.crownParam[i * 2 + 1];
      const d = Math.sqrt(dx * dx + dz * dz);
      const x = d - age * speed;
      const env = Math.exp(-(x * x) / width);
      const decay = Math.exp(-age / decayTime) / (1 + d / spread);
      sum += record.strength * c.rippleAmp * env * decay * Math.cos(x * wavelength);
    }
    return sum;
  }

  onSpawn(): void {
    const c = settings.brinelock;
    this.sprayEmitter.reset();
    this.shardEmitter.reset();

    this.seed = rand() * 100;
    this.lockAt = -1;
    this.locked = false;
    this.crownAt = 0;
    this.live = 0;
    this.waterNow = 0;
    this.nextCrown = 0;
    for (const record of this.crowns) {
      record.along = 0;
      record.across = 0;
      record.born = -1;
      record.strength = 0;
    }

    this.pool.reset();
    this.pool.visible = true;
    this.ice.clear();
    // The dice are rolled once, here: the fingers stand where the cast put them and only their
    // heights answer to the water.
    this.ice.plant(Math.max(1, Math.min(MAX_BLADES, Math.round(c.blades))));
    // One crown at the caster's feet, so the first frame already has water in the air.
    this.pushCrown(0, 0, c.crownStrength * 0.7);
    this.sync();
  }

  /** The live shape settings into the factory's numbers. */
  private fillShape(): void {
    const c = settings.brinelock;
    const s = this.fingerShape;
    s.facets = c.facets;
    s.rings = c.rings;
    s.taper = c.taper;
    s.waist = c.waist;
    s.bead = c.bead;
    s.beadAt = c.beadAt;
    s.beadWidth = c.beadWidth;
    s.shapeTwist = c.shapeTwist;
    s.facetJitter = c.facetJitter;
  }

  /** The lane, the crowns and the ice from the live settings, in that order. */
  private sync(): void {
    const c = settings.brinelock;
    const g = settings.global;
    const still = this.still();
    const handover = this.handover();
    const alive = 1 - still;
    // The water's clock stops at the lock; the ice keeps running on the cast's age.
    this.waterNow = this.locked ? this.lockAt : this.age;

    // The lane.
    this.pointAt(0.5, _centre);
    _centre.y = c.poolHeight;
    this.pool.setPlacement(_centre, this.direction, _up);

    const halfX = Math.max(0.05, this.length * c.laneLength * 0.5);
    const halfZ = Math.max(0.05, c.laneWidth);
    _liq.sizeX = halfX * 2;
    _liq.sizeZ = halfZ * 2;
    _liq.fill = 1;
    _liq.round = c.round;
    _liq.edgeSoft = c.edgeSoft;
    _liq.edgeNoise = c.edgeNoise;
    _liq.edgeScale = c.edgeScale;
    _liq.seed = this.seed;
    _liq.opacity = lerp(c.poolOpacity, c.lockedOpacity, handover) * g.opacity;
    _liq.contactFade = c.contactFade;

    // The swell dies before the lock, not on it.
    _liq.waveAmpA = c.waveAmpA * alive;
    _liq.waveAmpB = c.waveAmpB * alive;
    _liq.waveAmpC = c.waveAmpC * alive;
    _liq.waveAmpD = c.waveAmpD * alive;
    _liq.waveLengthA = c.waveLengthA;
    _liq.waveLengthB = c.waveLengthB;
    _liq.waveLengthC = c.waveLengthC;
    _liq.waveLengthD = c.waveLengthD;
    _liq.waveSpeedA = c.waveSpeedA;
    _liq.waveSpeedB = c.waveSpeedB;
    _liq.waveSpeedC = c.waveSpeedC;
    _liq.waveSpeedD = c.waveSpeedD;
    _liq.waveAngleA = c.waveAngleA;
    _liq.waveAngleB = c.waveAngleB;
    _liq.waveAngleC = c.waveAngleC;
    _liq.waveAngleD = c.waveAngleD;
    _liq.steepness = c.steepness;

    _liq.chop = c.chop * alive;
    _liq.chopScale = c.chopScale * g.noiseFrequency;
    _liq.chopSpeed = c.chopSpeed * g.noiseSpeed;
    _liq.detail = c.detail * alive;
    _liq.detailScale = c.detailScale * g.noiseFrequency;
    _liq.detailSpeed = c.detailSpeed * g.noiseSpeed;

    // The crowns aren't faded by the lock: they are the shape the ice claims.
    _liq.rippleAmp = c.rippleAmp;
    _liq.rippleSpeed = c.rippleSpeed;
    _liq.rippleLength = c.rippleLength;
    _liq.rippleWidth = c.rippleWidth;
    _liq.rippleDecay = c.rippleDecay;
    _liq.rippleSpread = c.rippleSpread;

    _liq.flowAngle = c.flowAngle;
    _liq.flowSpeed = c.flowSpeed * alive;
    _liq.flowRadial = c.flowRadial * alive;
    _liq.flowRadialFall = c.flowRadialFall;
    _liq.flowEddy = c.flowEddy * alive;
    _liq.flowEddyScale = c.flowEddyScale * g.noiseFrequency;
    _liq.flowEddySpeed = c.flowEddySpeed * g.noiseSpeed;
    _liq.flowGravity = c.flowGravity;

    _liq.foam = c.foam * (1 - handover);
    _liq.foamScale = c.foamScale * g.noiseFrequency;
    _liq.foamSharp = c.foamSharp;
    _liq.foamCrest = c.foamCrest;
    _liq.foamSpeed = c.foamSpeed;

    _liq.poolDepth = c.poolDepth;
    _liq.depthTint = c.depthTint;
    _liq.translucency = c.translucency;
    _liq.ambient = c.ambient;
    _liq.specular = c.specular;
    _liq.shininess = c.shininess;
    _liq.fresnel = c.fresnel * g.fresnel;
    _liq.envIntensity = c.envIntensity;
    _liq.skyIntensity = c.skyIntensity;
    _liq.glow = c.poolGlow * g.glow;
    _liq.normalEps = c.normalEps;

    _liq.colorDeep = c.colorDeep;
    _liq.colorShallow = c.colorShallow;
    _liq.colorFoam = c.colorFoam;
    _liq.colorSpec = c.colorSpec;
    _liq.colorSky = c.colorSky;

    this.writeCrowns(halfX, halfZ);
    this.pool.update(this.waterNow, _liq);
    this.pool.visible = _liq.opacity > 0.002;

    // The ice.
    this.syncIce();

    // The particle systems.
    this.spray.setGradient(getColor(c.colorSprayA), getColor(c.colorSprayB), getColor(c.colorSprayC), getColor(c.colorSprayD));
    this.spray.uniforms.uGravity.value.set(0, c.sprayGravity, 0);
    this.spray.uniforms.uSizeScale.value = c.spraySize * g.particleSize * 7;
    this.spray.uniforms.uLifeScale.value = c.sprayLifetime * 0.5 * g.particleLifetime;
    this.spray.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spray.uniforms.uOpacity.value = g.opacity;
    this.spray.uniforms.uGlow.value = c.poolGlow * 0.7 * g.glow;
    this.spray.uniforms.uTurbulence.value = c.sprayTurbulence * g.turbulence;

    this.frost.setGradient(getColor(c.colorFrostA), getColor(c.colorFrostB), getColor(c.colorFrostC), getColor(c.colorFrostD));
    this.frost.uniforms.uGravity.value.set(0, c.frostRise, 0);
    this.frost.uniforms.uSizeScale.value = c.frostSize * g.particleSize * 7;
    this.frost.uniforms.uLifeScale.value = c.frostLifetime * 0.5 * g.particleLifetime;
    this.frost.uniforms.uSpeedScale.value = g.particleSpeed;
    this.frost.uniforms.uOpacity.value = g.opacity;
    this.frost.uniforms.uGlow.value = c.iceGlow * 0.8 * g.glow;
    this.frost.uniforms.uTurbulence.value = c.frostTurbulence * g.turbulence;

    this.shards.setGradient(getColor(c.colorShardA), getColor(c.colorShardB), getColor(c.colorShardC), getColor(c.colorShardD));
    this.shards.uniforms.uGravity.value.set(0, c.shardGravity, 0);
    this.shards.uniforms.uSizeScale.value = c.shardSize * g.particleSize * 7;
    this.shards.uniforms.uLifeScale.value = c.shardLifetime * 0.5 * g.particleLifetime;
    this.shards.uniforms.uSpeedScale.value = g.particleSpeed;
    this.shards.uniforms.uOpacity.value = g.opacity;

    // The light, riding the lane.
    this.pointAt(this.phase === AbilityPhase.TRAVEL ? this.u : 0.6, this.position);
    this.position.y = c.poolHeight + c.lightHeight;
  }

  /** The field of ice, every finger taking the height the water has under it. */
  private syncIce(): void {
    const c = settings.brinelock;
    const g = settings.global;
    const p = this.growth;
    (p.origin as THREE.Vector3).copy(this.origin);
    (p.direction as THREE.Vector3).copy(this.direction);
    (p.side as THREE.Vector3).copy(this.side);
    p.length = this.length;
    p.widthNear = c.laneWidth * c.bladeSpreadNear;
    p.width = c.laneWidth * c.bladeSpread;
    p.widthCurve = 1;
    p.clumping = c.bladeClumping;
    p.frontBias = c.bladeFrontBias;
    // The global randomness is folded into the jitters here (see the header).
    p.scatter = c.bladeScatter * g.randomness;
    p.minHeight = c.iceFloor;
    p.radiusNear = c.bladeRadius;
    p.radius2 = c.bladeRadiusTip;
    p.radiusCurve = c.bladeRadiusCurve;
    p.radiusJitter = c.bladeRadiusJitter * g.randomness;
    p.minRadius = 0.004;
    p.lean = c.bladeLean;
    p.leanJitter = c.bladeLeanJitter * g.randomness;
    p.leanRamp = c.bladeLeanRamp;
    p.leanForward = c.bladeLeanForward;
    p.leanOutward = c.bladeLeanOutward;
    p.twist = c.bladeTwist;
    p.tilt = c.bladeTilt * g.randomness;
    p.baseHeight = c.poolHeight;
    p.baseJitter = 0;
    p.riseTime = c.riseTime;
    p.riseOvershoot = c.riseOvershoot;
    p.settle = c.settle;
    p.springRate = c.springRate;
    p.birthScale = c.birthScale;
    p.birthFade = c.birthFade;
    p.emergeSink = 0;
    p.sinkDepth = c.sinkDepth;

    this.fillShape();
    this.ice.syncGeometry(this.fingerShape);

    // The glaze front: nothing is set off before the lock.
    if (this.locked) this.ice.triggerUpTo(this.age, this.glaze(), c.glazeStagger, c.bladeFrontBias);

    // The handover: every finger takes the height the water has at its footprint on the frozen
    // frame, worked out every frame from the live settings.
    const records = this.ice.records;
    const gain = c.iceGain;
    for (let i = 0; i < this.ice.count; i++) {
      this.ice.positionOf(i, p, _pos);
      records[i].heightRoll = this.surfaceAt(_pos) * gain - 1;
    }
    syncBrineIce(this.ice.u);
    this.ice.update(this.age, p, this.melt());
    this.live = this.locked ? this.ice.count : 0;
  }

  /** Crowns punched into the lane as the splash front runs down it. */
  private layCrowns(): void {
    const c = settings.brinelock;
    // A share of the cast, so nothing in metres survives between frames.
    const step = Math.max(0.02, c.crownSpacing / Math.max(this.length, 0.1));
    while (this.u - this.crownAt >= step) {
      this.crownAt += step;
      const record = this.pushCrown(saturate(this.crownAt), randRange(-1, 1) * c.crownWander, c.crownStrength * (1 + randRange(-1, 1) * c.crownJitter));
      this.crownWorld(record, _pos);
      this.sprayBurst(_pos, c.sprayPerCrown, 1);
    }
  }

  /** A handful of droplets thrown out of one crown: wide and shallow. */
  private sprayBurst(point: THREE.Vector3, count: number, scale: number): void {
    const c = settings.brinelock;
    const g = settings.global;
    const total = Math.round(count * g.particleCount);
    if (total <= 0) return;
    _emit.position = point;
    _emit.radius = c.rippleWidth * 0.6;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.spraySpeed * scale;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.spraySize;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sprayLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.spray.emit(total, _emit);
  }

  /** The continuous shed off the standing water. */
  private laneFx(dt: number): void {
    const c = settings.brinelock;
    const g = settings.global;
    const gate = 1 - this.handover();
    const count = Math.round(this.sprayEmitter.tick(dt, c.sprayRate * gate) * g.particleCount);
    if (count <= 0) return;
    // On the drawn part of the lane.
    const reach = this.phase === AbilityPhase.TRAVEL ? Math.max(0.05, this.u) : 1;
    this.pointAt(rand() * reach, _pos);
    _pos.addScaledVector(this.side, randRange(-1, 1) * c.laneWidth * 0.85);
    _pos.y = c.poolHeight;
    _emit.position = _pos;
    _emit.radius = c.laneWidth * 0.3;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.spraySpeed * 0.6;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.spraySize * 0.8;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sprayLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.spray.emit(count, _emit);
  }

  /** One finger has locked (the field's breach): the cold coming out of it. */
  private frostFx(position: THREE.Vector3, radius: number, height: number): void {
    const c = settings.brinelock;
    const g = settings.global;
    const count = Math.round(c.frostPerBlade * g.particleCount);
    if (count <= 0) return;
    _pos.copy(position);
    _pos.y += height * 0.6;
    _emit.position = _pos;
    _emit.radius = radius * 2.5;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.frostSpeed;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.frostSize;
    _emit.sizeVariance = 0.6;
    _emit.life = c.frostLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.frost.emit(count, _emit);
  }

  /** Chips coming off the ice as it goes back to water. */
  private meltFx(dt: number): void {
    const c = settings.brinelock;
    const g = settings.global;
    const gate = this.melt();
    if (gate <= 0) return;
    const count = Math.round(this.shardEmitter.tick(dt, c.shardRate * gate) * g.particleCount);
    if (count <= 0) return;
    this.pointAt(rand(), _pos);
    _pos.addScaledVector(this.side, randRange(-1, 1) * c.laneWidth * c.bladeSpread);
    _pos.y = c.poolHeight + c.rippleAmp * 0.5;
    _emit.position = _pos;
    _emit.radius = c.laneWidth * 0.4;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.shardSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.85;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.shardSize;
    _emit.sizeVariance = 0.7;
    _emit.life = c.shardLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 7;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.shards.emit(count, _emit);
  }

  onTravel(dt: number): void {
    this.layCrowns();
    this.sync();
    this.laneFx(dt);
    this.ctx.shake.rumble(settings.brinelock.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.brinelock;
    const g = settings.global;

    // The big one, at the far end, dead centre.
    const record = this.pushCrown(1, 0, c.crownStrength * c.impactCrown);
    this.crownWorld(record, _pos);

    // The sheet of spray thrown off it.
    this.ctx.bursts.spawn(BurstMode.WATER, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.8,
      displace: 0.55,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring across the floor.
    this.pointAt(1, _centre);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _centre, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.55,
      width: 0.06,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // Brine thrown outside the waterline: spaced along the lane with a jittered offset,
    // alternating sides.
    const marks = Math.max(0, Math.round(c.brineMarks));
    for (let i = 0; i < marks; i++) {
      const along = (i + randRange(-0.35, 0.35)) / Math.max(1, marks);
      this.pointAt(saturate(along), _pos);
      _pos.addScaledVector(this.side, randRange(1, 1.9) * c.laneWidth * (i % 2 === 0 ? 1 : -1));
      this.ctx.decals.spawn(DecalType.FOAM, _pos, {
        radius: c.brineRadius * randRange(0.7, 1.3),
        life: c.brineLife,
        intensity: c.brineIntensity,
        colorA: getColor(c.colorBrine),
        colorB: getColor(c.colorBrineEdge),
        height: 0.012,
      });
    }
    // (As the reference: from wherever the scratch point was left, the last stain or the crown.)
    this.sprayBurst(_pos, c.sprayPerCrown * 3, 1.6);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.7 * g.explosionIntensity;
  }

  /** The lock: the frame the brine stops being water. All it keeps is a timestamp. */
  private lock(): void {
    const c = settings.brinelock;
    const g = settings.global;
    this.locked = true;
    this.lockAt = this.age;

    this.pointAt(0.5, _centre);
    _centre.y = c.poolHeight;
    this.ctx.bursts.spawn(BurstMode.FROST, _centre, {
      radius: c.burstSize * 0.3,
      endRadius: c.burstSize * 1.6 * g.explosionIntensity,
      life: 0.75,
      intensity: c.burstIntensity * 0.8,
      opacity: 0.7,
      fresnel: 2.0,
      displace: 0.35,
      squash: 0.45,
      colorA: getColor(c.colorLockFlash),
      colorB: getColor(c.colorIce),
      colorC: getColor(c.colorSeam),
    });

    // Rime creeping out from under the frozen lane.
    const marks = Math.max(0, Math.round(c.brineMarks));
    for (let i = 0; i < marks; i++) {
      this.pointAt(saturate((i + 0.5) / Math.max(1, marks)), _pos);
      _pos.addScaledVector(this.side, randRange(-1, 1) * c.laneWidth);
      this.ctx.decals.spawn(DecalType.FROST, _pos, {
        radius: c.brineRadius * randRange(1.0, 1.8),
        life: c.brineLife * 1.4,
        intensity: c.brineIntensity * 1.3,
        colorA: getColor(c.colorIce),
        colorB: getColor(c.colorSeam),
        height: 0.014,
      });
    }

    this.ctx.shake.add(c.lockShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorLockFlash), c.lockFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.1 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    if (!this.locked && this.lockElapsed() >= settings.brinelock.lockDelay) this.lock();
    this.sync();
    this.laneFx(dt);
    this.meltFx(dt);
    // The lane rumbles while it is water and goes quiet the instant it locks.
    if (!this.locked && t <= 1) this.ctx.shake.rumble(settings.brinelock.rumble * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.live = 0;
    this.locked = false;
    this.lockAt = -1;
    this.crownAt = 0;
    this.ice.clear();
    this.pool.reset();
    this.pool.visible = false;
  }

  dispose(): void {
    this.pool.dispose();
    this.ice.dispose();
    super.dispose();
  }
}
