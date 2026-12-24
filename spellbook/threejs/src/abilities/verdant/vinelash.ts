// Verdant Lash (the reference's abilities/verdant/VinelashAbility.js): a vine grows down the line,
// leafing as it goes, then snaps back and sheds.
//
// It grows rather than flies: the stem is a Tube on the VINE path, where the front is the length,
// so the radius tapers to nothing at the growing tip. The leaf flock's lag is worked out as a
// share of the grown stem each frame, so the leaves always cover exactly the stem so far.
//
// At full extension it snaps: a damped cosine hauls the curve back and lets it ring past its
// length. The leaves come off because the geometry moves: the strip rate follows the tip's speed,
// which the tube measures on the spring's own clock.
//
// The bark is one lit mesh swept along the tube's live curve every frame (`pointAt`, `radiusAt`,
// `tangentAt`); the tube itself is only the sap, added, hidden by the bark it sits inside except
// at the rim and the bare tapering tip.
//
// A cast keeps a seed and the moment the snap fired.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createBarkGeometry, syncVineBark, vineBarkShape } from "../../materials/vine_bark";
import { Easing, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { LeadPath, Silhouette, Swarm, type SwarmParams } from "../../vfx/swarm";
import { Tube, TubePath, type TubeState } from "../../vfx/tube";
import type { Shape } from "../../wesl";

const TAU = Math.PI * 2;

/** Rings along the bark sweep: where the meander helix stops faceting. */
const BARK_NODES = 56;
/** Facets round the section. */
const BARK_SIDES = 10;
/** The most leaves (`leafCount` is held to it). */
const LEAF_CAPACITY = 224;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _tan = new THREE.Vector3();
const _n1 = new THREE.Vector3();
const _n2 = new THREE.Vector3();
const _prev = new THREE.Vector3();

export default class Vinelash extends Ability {
  /** The sap column, and the authority on the curve. */
  private vine!: Tube;
  private barkGeometry!: THREE.BufferGeometry;
  private bark!: Shape;
  private leaves!: Swarm;
  private torn!: ParticleSystem;
  private pollen!: ParticleSystem;
  private chips!: ParticleSystem;
  private tornEmitter!: RateEmitter;
  private pollenEmitter!: RateEmitter;
  /** Rolled for each cast. */
  private seed = 0;
  /** The age at which the snap fired, or -1 while the vine is still growing. */
  private snapAt = -1;
  /** Metres of growth already paid out in bark chips. */
  private chipDistance = 0;
  private state!: TubeState & { origin: THREE.Vector3; target: THREE.Vector3; side: THREE.Vector3 };
  private flock: Partial<SwarmParams> = {};
  // Per-ring scratch for the sweep.
  private ringPoint = new Float32Array(BARK_NODES * 3);
  private ringTangent = new Float32Array(BARK_NODES * 3);
  private ringRadius = new Float32Array(BARK_NODES);
  private ringArc = new Float32Array(BARK_NODES);

  createShaders(): void {
    this.vine = new Tube({ path: TubePath.VINE, prefix: "vine", nodes: 96, sides: 18, renderOrder: 11 });
    this.group.add(this.vine.group);
    this.shapes.push(...this.vine.shapes);

    this.barkGeometry = createBarkGeometry(BARK_NODES, BARK_SIDES);
    this.bark = this.shape(vineBarkShape(this.barkGeometry));
    this.bark.mesh.castShadow = true;
    this.bark.mesh.receiveShadow = true;
    this.bark.mesh.frustumCulled = false;
    this.bark.mesh.renderOrder = 2;
    this.bark.mesh.visible = false;

    // Lit foliage, not embers.
    this.leaves = new Swarm(this, { capacity: LEAF_CAPACITY, silhouette: Silhouette.LEAF, additive: false, renderOrder: 12 });

    this.state = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 1, fade: 1, widthFade: 1, seed: 0, time: 0, grow: 0, snapAge: -1 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // The leaves that come off in the snap: real particles, free of the stem.
    this.torn = particles.get("vinelash.torn", { capacity: 1200, shape: ParticleShape.LEAF, additive: false, lit: true, softFade: 0.3 });
    this.torn.uniforms.uDrag.value = 1.9;
    this.torn.uniforms.uEndSize.value = 0.9;
    this.torn.uniforms.uSizeIn.value = 0.05;
    this.torn.uniforms.uFadeIn.value = 0.06;
    this.torn.uniforms.uFadeOut.value = 0.5;

    // Pollen shaken off the stem as it grows.
    this.pollen = particles.get("vinelash.pollen", { capacity: 1400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.45 });
    this.pollen.uniforms.uDrag.value = 1.5;
    this.pollen.uniforms.uEndSize.value = 0.2;
    this.pollen.uniforms.uSizeIn.value = 0.08;
    this.pollen.uniforms.uFadeIn.value = 0.1;
    this.pollen.uniforms.uFadeOut.value = 0.45;

    // Bark shed behind the front.
    this.chips = particles.get("vinelash.chips", { capacity: 800, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.5;
    this.chips.uniforms.uEndSize.value = 0.7;
    this.chips.uniforms.uFadeOut.value = 0.6;

    this.tornEmitter = new RateEmitter();
    this.pollenEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.leaves.count;
  }

  /** The vine holds and rings after the snap, then withers. */
  get impactDuration(): number {
    return Math.max(0.05, settings.vinelash.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.vinelash.fadeTime);
  }

  /** Sap light pulses on the bark's sap clock. */
  lightShimmer(): number {
    return 0.82 + 0.18 * Math.sin(this.age * settings.vinelash.sapPulseSpeed * Math.PI);
  }

  /** Where the stem sprouts. */
  private rootPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.vinelash;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** Where it would reach at full extension. */
  private reachPoint(out: THREE.Vector3): THREE.Vector3 {
    this.pointAt(1, out);
    out.y = settings.vinelash.endHeight;
    return out;
  }

  /** How far the vine has grown, 0..1 of the cast line. */
  private get grow(): number {
    return this.phase === AbilityPhase.TRAVEL ? Math.max(0.001, this.u) : 1;
  }

  /** Seconds since the recoil was set off; -1 while it is still growing. */
  private get snapAge(): number {
    return this.snapAt < 0 ? -1 : Math.max(0, this.age - this.snapAt);
  }

  /** The cast's state and the live block into the sap column. `fade`: its alpha; `widthFade`: its
   * radius, the collapse to a thread. */
  private syncVine(fade: number, widthFade: number): void {
    const state = this.state;
    this.rootPoint(state.origin);
    this.reachPoint(state.target);
    state.side.copy(this.side);
    state.fade = fade;
    state.widthFade = widthFade;
    state.seed = this.seed;
    state.time = this.age;
    state.grow = this.grow;
    state.snapAge = this.snapAge;
    // The VINE path reads `grow` in its place.
    state.progress = state.grow;
    this.vine.sync(settings.vinelash, state, settings.global);
  }

  /** Sweeps the bark onto the tube's curve as it is now. Two passes: the spine (centre, tangent,
   * radius and arc length per ring), then the skin, whose normals lean back by the radius's slope
   * so the tapering tip is lit as a cone, not a disc. */
  private syncBark(fade: number): void {
    const c = settings.vinelash;
    const grow = this.grow;
    const span = this.vine.span;

    const position = this.barkGeometry.getAttribute("position") as THREE.BufferAttribute;
    const shape = this.barkGeometry.getAttribute("fx0") as THREE.BufferAttribute;
    const pa = position.array as Float32Array;
    const na = shape.array as Float32Array;
    const rp = this.ringPoint;
    const rt = this.ringTangent;
    const rr = this.ringRadius;
    const ra = this.ringArc;

    let arc = 0;
    for (let i = 0; i < BARK_NODES; i++) {
      const t = (i / (BARK_NODES - 1)) * grow;
      this.vine.pointAt(t, _pos);
      this.vine.tangentAt(t, _tan);
      if (i > 0) arc += _pos.distanceTo(_prev);
      _prev.copy(_pos);
      // Node swellings, in metres of stem so they keep their spacing on a longer cast.
      const material = t * span;
      const bulge = 1 + c.barkSwell * (0.5 + 0.5 * Math.sin(material * c.barkNodes * TAU));
      rp[i * 3] = _pos.x;
      rp[i * 3 + 1] = _pos.y;
      rp[i * 3 + 2] = _pos.z;
      rt[i * 3] = _tan.x;
      rt[i * 3 + 1] = _tan.y;
      rt[i * 3 + 2] = _tan.z;
      rr[i] = this.vine.radiusAt(t) * c.barkScale * bulge;
      ra[i] = arc;
    }

    for (let i = 0; i < BARK_NODES; i++) {
      _tan.set(rt[i * 3], rt[i * 3 + 1], rt[i * 3 + 2]);
      // The section's frame, square to the cast's own side, so the bark's seam stays put.
      _n1.copy(this.side).addScaledVector(_tan, -this.side.dot(_tan));
      if (_n1.lengthSq() > 1e-8) _n1.normalize();
      else _n1.set(0, 1, 0).cross(_tan).normalize();
      _n2.crossVectors(_tan, _n1).normalize();

      const lo = i > 0 ? i - 1 : i;
      const hi = i < BARK_NODES - 1 ? i + 1 : i;
      const ds = ra[hi] - ra[lo];
      const slope = ds > 1e-5 ? (rr[hi] - rr[lo]) / ds : 0;
      const nScale = 1 / Math.sqrt(1 + slope * slope);

      const r = rr[i];
      const t = (i / (BARK_NODES - 1)) * grow;
      const material = t * span;
      for (let j = 0; j < BARK_SIDES; j++) {
        const k = i * BARK_SIDES + j;
        const angle = (j / BARK_SIDES) * TAU;
        const ca = Math.cos(angle);
        const sa = Math.sin(angle);
        const nx = _n1.x * ca + _n2.x * sa;
        const ny = _n1.y * ca + _n2.y * sa;
        const nz = _n1.z * ca + _n2.z * sa;
        pa[k * 3] = rp[i * 3] + nx * r;
        pa[k * 3 + 1] = rp[i * 3 + 1] + ny * r;
        pa[k * 3 + 2] = rp[i * 3 + 2] + nz * r;
        na[k * 4] = (nx - _tan.x * slope) * nScale;
        na[k * 4 + 1] = (ny - _tan.y * slope) * nScale;
        na[k * 4 + 2] = (nz - _tan.z * slope) * nScale;
        na[k * 4 + 3] = material;
      }
    }
    position.needsUpdate = true;
    shape.needsUpdate = true;

    syncVineBark(this.bark);
    this.bark.u.uOpacity.value = saturate(fade) * settings.global.opacity;
    this.bark.mesh.visible = grow > 0.01 && fade > 0.02;
  }

  /** The leaf flock. Its lag is the grown stem as a share of the lead's rate, so its ranks run from
   * the root to the growing tip on every frame. `strip`: 0..1 through the shedding. */
  private syncLeaves(strip: number, fade: number): void {
    const c = settings.vinelash;
    const g = settings.global;
    const p = this.flock;
    const grow = this.grow;

    this.leaves.setBasis(this.origin, this.direction, this.side, this.length);
    this.leaves.setColors(getColor(c.colorLeafA), getColor(c.colorLeafB), getColor(c.colorLeafC), getColor(c.colorLeafD));

    const rate = (c.speed * g.speed) / Math.max(0.1, this.length);

    p.count = Math.min(LEAF_CAPACITY, Math.round(c.leafCount * g.particleCount));
    p.leadMode = LeadPath.LINE;
    p.leadS = grow;
    p.leadRate = rate;
    p.leadRise = c.leafLeadRise;
    p.handForward = c.handForward;
    p.handSide = c.handSide;
    p.handHeight = c.handHeight;
    p.endHeight = c.endHeight;

    p.latticeX = c.leafLatticeX;
    p.latticeY = c.leafLatticeY;
    p.latticeZ = c.leafLatticeZ;
    p.spacingSide = c.leafSpacingSide;
    p.spacingUp = c.leafSpacingUp;
    p.lag = (c.leafSpan * grow) / Math.max(0.01, rate);
    p.jitter = c.leafJitter * g.randomness;
    p.churn = c.leafChurn * g.animationSpeed;
    p.breathe = c.leafBreathe;
    p.breatheRate = c.leafBreatheRate * g.animationSpeed;
    p.wander = c.leafWander * g.turbulence;
    p.wanderScale = c.leafWanderScale * g.noiseFrequency;
    p.wanderSpeed = c.leafWanderSpeed * g.noiseSpeed;
    p.gather = c.leafGather;

    p.size = c.leafSize * g.particleSize;
    p.aspect = c.leafAspect;
    p.sizeJitter = c.leafSizeJitter * g.randomness;
    p.billboard = c.leafBillboard;
    p.bank = c.leafBank;
    p.bankMax = c.leafBankMax;
    p.dihedral = c.leafFold;
    p.flapRate = c.leafFlapRate * g.animationSpeed;
    p.curl = c.leafCurl;
    p.edgeStretch = c.leafEdgeStretch;
    p.edgeGain = c.leafEdgeGain;
    // Unfurling and stripping are one control read from both ends.
    p.reveal = saturate(grow) * (1 - saturate(strip));
    p.revealSpread = c.leafRevealSpread;

    p.silhouette = Silhouette.LEAF;
    p.lit = c.leafLit;
    p.tint = c.leafTint;
    p.tintJitter = c.leafTintJitter * g.randomness;
    p.tintAlong = c.leafTintAlong;
    p.opacity = c.leafOpacity * fade * g.opacity;
    p.glow = c.leafGlow * g.glow;
    p.softFade = c.leafSoftFade;

    this.leaves.update(this.age, p);
  }

  /** The live gradients and scales into the three particle systems. */
  private syncParticles(): void {
    const c = settings.vinelash;
    const g = settings.global;

    this.torn.setGradient(getColor(c.colorTornA), getColor(c.colorTornB), getColor(c.colorTornC), getColor(c.colorTornD));
    this.torn.uniforms.uGravity.value.set(0, c.tornGravity, 0);
    this.torn.uniforms.uSizeScale.value = c.tornSize * g.particleSize * 7;
    this.torn.uniforms.uLifeScale.value = g.particleLifetime;
    this.torn.uniforms.uSpeedScale.value = g.particleSpeed;
    this.torn.uniforms.uOpacity.value = g.opacity;
    this.torn.uniforms.uTurbulence.value = 0.5 * g.turbulence;

    this.pollen.setGradient(getColor(c.colorPollenA), getColor(c.colorPollenB), getColor(c.colorPollenC), getColor(c.colorPollenD));
    this.pollen.uniforms.uGravity.value.set(0, c.pollenRise, 0);
    this.pollen.uniforms.uSizeScale.value = c.pollenSize * g.particleSize * 7;
    this.pollen.uniforms.uLifeScale.value = c.pollenLifetime * 0.5 * g.particleLifetime;
    this.pollen.uniforms.uSpeedScale.value = g.particleSpeed;
    this.pollen.uniforms.uOpacity.value = g.opacity;
    this.pollen.uniforms.uGlow.value = 1.1 * g.glow;
    this.pollen.uniforms.uTurbulence.value = c.pollenTurbulence * g.turbulence;

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;
  }

  /** Pollen off the length of the stem, and bark chips off the front (per metre of travel). */
  private growthFx(dt: number, scale: number): void {
    const c = settings.vinelash;
    const g = settings.global;
    const time = frame.uTime.value;
    const grow = this.grow;

    const pollenCount = Math.round(this.pollenEmitter.tick(dt, c.pollenRate * scale) * g.particleCount);
    if (pollenCount > 0) {
      const s = rand() * grow;
      this.vine.pointAt(s, _pos);
      _emit.position = _pos;
      _emit.radius = this.vine.radiusAt(s) * 2.2 + 0.06;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.pollenSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.6;
      _emit.life = c.pollenLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.pollen.emit(pollenCount, _emit);
    }

    const step = 1 / Math.max(0.05, c.chipRate);
    let guard = 0;
    while (this.front - this.chipDistance >= step && guard++ < 24) {
      this.chipDistance += step;
      const s = saturate(this.chipDistance / Math.max(0.1, this.length));
      this.vine.pointAt(s, _pos);
      _emit.position = _pos;
      _emit.radius = this.vine.radiusAt(s) * 1.4 + 0.04;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.3).setY(-0.5).normalize();
      _emit.speed = c.chipSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.chipLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = time;
      this.chips.emit(Math.max(1, Math.round(g.particleCount)), _emit);
    }

    this.ctx.shake.rumble(c.rumble * g.cameraShake, dt);
  }

  /** Leaves torn off by the recoil, at a rate that follows the tip's speed. */
  private stripFx(dt: number): void {
    const c = settings.vinelash;
    const g = settings.global;
    const over = Math.max(0, this.vine.tipSpeed - c.stripThreshold);
    if (over <= 0) {
      this.tornEmitter.tick(dt, 0);
      return;
    }
    const count = Math.round(this.tornEmitter.tick(dt, over * c.stripRate) * g.particleCount);
    if (count <= 0) return;
    const s = randRange(0.15, 1);
    this.vine.pointAt(s, _pos);
    this.tornEmit(_pos, this.vine.radiusAt(s) * 2.5 + 0.1, count, 1);
  }

  /** One batch of torn leaves: the trickle and the snap's burst. */
  private tornEmit(position: THREE.Vector3, radius: number, count: number, force: number): void {
    const c = settings.vinelash;
    _emit.position = position;
    _emit.radius = radius;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.35).setY(0.7).normalize();
    _emit.speed = c.tornSpeed * force;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.14;
    _emit.sizeVariance = 0.8;
    _emit.life = c.tornLifetime;
    _emit.lifeVariance = 0.55;
    _emit.spin = c.tornSpin;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.torn.emit(count, _emit);
  }

  onSpawn(): void {
    this.tornEmitter.reset();
    this.pollenEmitter.reset();
    this.chipDistance = 0;
    this.snapAt = -1;

    this.seed = rand() * 100;
    this.leaves.roll(this.seed);
    this.vine.visible = true;
    this.bark.u.uWither.value = 0;

    this.syncVine(1, 1);
    this.syncBark(1);
    this.syncLeaves(0, 1);
    this.syncParticles();
  }

  onTravel(dt: number): void {
    this.syncVine(1, 1);
    this.syncBark(1);
    this.syncLeaves(0, 1);
    this.syncParticles();
    this.growthFx(dt, 1);

    // The light rides the growing tip.
    this.position.copy(this.vine.tipPoint);
  }

  onImpact(): void {
    const c = settings.vinelash;
    const g = settings.global;

    // The one timestamp: the recoil is a function of age - snapAt against live settings.
    this.snapAt = this.age;
    this.syncVine(1, 1);

    _pos.copy(this.vine.tipPoint);

    // Leaf litter where the tip was.
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.4,
      displace: 0.7,
      squash: 0.85,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // Dust kicked off the floor beneath it.
    this.pointAt(1, _dir);
    this.ctx.decals.spawn(DecalType.DUSTRING, _dir, {
      radius: c.dustRadius * g.explosionIntensity,
      life: c.dustLife,
      intensity: c.dustIntensity,
      colorA: getColor(c.colorDust),
      colorB: getColor(c.colorBurstA),
    });

    // The leaves that leave all at once.
    this.vine.pointAt(0.6, _pos);
    this.tornEmit(_pos, Math.max(0.4, this.length * 0.3), Math.round(c.stripBurst * g.particleCount), 1.6);

    this.ctx.shake.add(c.snapShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorSnapFlash), c.snapFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.9 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.vinelash;

    // `t` runs 0..1 while the vine holds and the spring rings out, then 1..2 while it withers:
    // thinner before it goes.
    const dying = saturate(t - 1);
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(dying);
    const widthFade = Math.max(0.04, 1 - 0.9 * Easing.outQuad(dying));

    this.syncVine(fade, widthFade);
    this.syncBark(fade);

    const strip = saturate(this.snapAge / Math.max(0.05, c.stripFade));
    this.syncLeaves(strip, fade);
    this.syncParticles();

    this.bark.u.uWither.value = c.witherDarken * Easing.outQuad(dying);

    this.stripFx(dt);
    this.growthFx(dt, fade * (t <= 1 ? 0.5 : 0.2));

    this.position.copy(this.vine.tipPoint);
  }

  onDestroy(): void {
    this.leaves.reset();
    this.bark.mesh.visible = false;
    this.vine.visible = false;
    this.snapAt = -1;
    this.bark.u.uWither.value = 0;
  }

  dispose(): void {
    this.vine.dispose();
    this.leaves.dispose();
    this.barkGeometry.dispose();
    super.dispose();
  }
}
