// Shrapnel Bloom: a machined canister (a real bolt) is thrown at the circle and lets go; its
// fragments are hot steel that ricochet off the floor, cool from white to grey as they skitter,
// dent the floor where they first land, and sink with it at the end.
//
// The ricochet: every fragment flies a piecewise ballistic, worked out again from the live
// settings every frame. At each contact its vertical speed flips and is scaled by `restitution`,
// its speed along the floor loses `friction`, and its tumble keeps `tumbleKeep`; below
// `stopSpeed` it settles and slides out. The throw speed is fitted so the first touchdown lands
// on the zone's ring (`R = v²·sin(2θ)/g`).

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { Easing, clamp, saturate } from "../../math";
import { ParticleShape, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { HardMesh, HardShape, ShapeCache, blackbodyColor, boltShape, createHardSurfaceMaterial, heatToKelvin, plateShape, syncHardSurfaceMaterial, type HardSurfaceMaterial } from "../../vfx/hard_surface";
import { ShatterField, type ShatterRecord } from "../../vfx/shatter_field";

/** The most fragments in the air (`fragCount` is clamped to it). */
const CAPACITY = 96;
/** Two silhouettes: a torn plate and a bolt. */
const VARIANTS = 2;
/** Craters the floor carries: the first touchdowns sign it, the rest just bounce. */
const POCK_MARKS = 14;
/** Shape cache slots: the two fragment kinds and the canister. */
const SLOT_PLATE = 0;
const SLOT_BOLT = 1;
const SLOT_CANISTER = 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _land = new THREE.Vector3();
const _contact = new THREE.Vector3();
const _outgoing = new THREE.Vector3();
const _tint = new THREE.Color();
// eslint-disable-next-line @typescript-eslint/no-explicit-any
const _hard: any = {};
// eslint-disable-next-line @typescript-eslint/no-explicit-any
const _pock: any = groundFieldParams();
const _dummy = new THREE.Object3D();
const _vel = new THREE.Vector3();
const _axis = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _bearing = new THREE.Vector3();
const _wild = new THREE.Vector3();

/** The live flight numbers (the reference's `_throw` params). */
const _throw = {
  centre: new THREE.Vector3(),
  radius: 0,
  spawnRadius: 0,
  spawnHeight: 0,
  range: 4,
  elevation: 0.62,
  speedScale: 1,
  speedJitter: 0,
  spread: 0.3,
  gravity: -20,
  restitution: 0.45,
  friction: 0.3,
  tumbleKeep: 0.82,
  bounces: 4,
  stopSpeed: 0.6,
  slide: 3,
  groundSpin: 0.24,
  seat: 0.34,
  floor: 0,
  size: 0.25,
  sizeJitter: 0,
  shrink: 0,
  shrinkPower: 1.6,
  spin: 0,
  spinJitter: 0,
  lifetime: 1.4,
  randomness: 1,
};
type Throw = typeof _throw;

/** Where a fragment was thrown from (the field's ZONE anchor). */
function anchorOf(r: ShatterRecord, p: Throw, out: THREE.Vector3): THREE.Vector3 {
  out.copy(p.centre);
  const angle = r.angle * Math.PI * 2;
  const radius = p.radius * r.radial * saturate(r.along);
  out.x += Math.cos(angle) * radius;
  out.z += Math.sin(angle) * radius;
  out.y += p.spawnHeight;
  out.x += r.offX * p.spawnRadius;
  out.y += r.offY * p.spawnRadius;
  out.z += r.offZ * p.spawnRadius;
  return out;
}

/** A fragment's un-shrunk size, metres. */
function baseSizeOf(r: ShatterRecord, p: Throw): number {
  return Math.max(0.001, p.size * (1 + r.sizeRoll * p.sizeJitter * p.randomness));
}

/** The height a resting fragment's centre sits at above the floor. */
function seatOf(r: ShatterRecord, p: Throw): number {
  return baseSizeOf(r, p) * p.seat;
}

/** Launch velocity: out along the fragment's bearing at `elevation`, at the speed whose
 * ballistic range is the zone's radius. */
function velocityOf(r: ShatterRecord, p: Throw, out: THREE.Vector3): THREE.Vector3 {
  const spread = saturate(p.spread);
  const elevation = clamp(p.elevation, 0.03, 1.5);
  const angle = r.angle * Math.PI * 2;
  _bearing.set(Math.cos(angle), 0, Math.sin(angle));
  out.copy(_bearing).multiplyScalar(Math.cos(elevation)).addScaledVector(_up, Math.sin(elevation));
  _wild.set(r.dirX, r.dirY, r.dirZ);
  out.lerp(_wild, spread);
  if (out.lengthSq() < 1e-8) out.copy(_up);
  out.normalize();

  const g = Math.abs(p.gravity);
  const range = Math.max(p.range, 0.05);
  // sin(2θ) collapses at a vertical or grazing launch: the floor keeps the speed finite.
  const fitted = Math.sqrt((range * g) / Math.max(Math.sin(2 * elevation), 0.06));
  const speed = fitted * p.speedScale * (1 + r.speedRoll * p.speedJitter * p.randomness);
  return out.multiplyScalar(speed);
}

/** Spin seconds the last `flight()` gathered (damped at every bounce, so the tumble doesn't jump). */
let _turns = 0;

/** The piecewise ballistic: where a fragment is `t` seconds after it was thrown. */
function flight(r: ShatterRecord, p: Throw, t: number, out: THREE.Vector3): THREE.Vector3 {
  anchorOf(r, p, out);
  velocityOf(r, p, _vel);

  const floorY = p.floor + seatOf(r, p);
  const g = Math.min(p.gravity, -0.01);
  const bounce = saturate(p.restitution);
  const mu = saturate(p.friction);
  const keep = saturate(p.tumbleKeep);
  const maxBounces = Math.max(0, Math.round(p.bounces));
  const stop = Math.max(p.stopSpeed, 0.02);
  const slide = Math.max(p.slide, 0);
  const ground = saturate(p.groundSpin);

  let x = out.x;
  let y = Math.max(out.y, floorY);
  let z = out.z;
  let vx = _vel.x;
  let vy = _vel.y;
  let vz = _vel.z;
  let remain = Math.max(0, t);
  let rate = 1;
  let turns = 0;
  let hits = 0;

  for (let step = 0; step <= maxBounces + 1; step++) {
    const rel = Math.max(y - floorY, 0);
    const disc = vy * vy - 2 * g * rel;
    const hit = (-vy - Math.sqrt(Math.max(disc, 0))) / g;
    // Sitting on the floor with nothing left (or a NaN).
    if (!(hit > 1e-6)) break;

    if (hit >= remain) {
      x += vx * remain;
      z += vz * remain;
      y += vy * remain + 0.5 * g * remain * remain;
      turns += rate * remain;
      remain = 0;
      break;
    }

    x += vx * hit;
    z += vz * hit;
    y = floorY;
    // The speed it arrives with (<= 0).
    const into = vy + g * hit;
    vx *= 1 - mu;
    vz *= 1 - mu;
    turns += rate * hit;
    rate *= keep;
    remain -= hit;
    hits++;

    const rebound = hits > maxBounces ? 0 : -bounce * into;
    // (Settled: it slides from here, its vertical speed gone.)
    if (rebound < stop) break;
    vy = rebound;
  }

  if (remain > 0) {
    // Settled: it slides out what is left of its speed along the floor.
    const decay = slide > 1e-3 ? (1 - Math.exp(-slide * remain)) / slide : remain;
    x += vx * decay;
    z += vz * decay;
    y = floorY;
    turns += rate * ground * decay;
  }

  _turns = turns;
  return out.set(x, y, z);
}

/** Where and when a fragment first touches and how it leaves: the time since it was thrown,
 * or -1 for one that never comes down. */
function firstBounce(r: ShatterRecord, p: Throw, outPoint: THREE.Vector3, outVel: THREE.Vector3): number {
  anchorOf(r, p, outPoint);
  velocityOf(r, p, outVel);
  const floorY = p.floor + seatOf(r, p);
  const g = Math.min(p.gravity, -0.01);
  const rel = Math.max(outPoint.y - floorY, 0);
  const disc = outVel.y * outVel.y - 2 * g * rel;
  const hit = (-outVel.y - Math.sqrt(Math.max(disc, 0))) / g;
  if (!(hit > 1e-6)) return -1;
  outPoint.x += outVel.x * hit;
  outPoint.z += outVel.z * hit;
  outPoint.y = floorY;
  const into = outVel.y + g * hit;
  const mu = saturate(p.friction);
  outVel.x *= 1 - mu;
  outVel.z *= 1 - mu;
  outVel.y = -saturate(p.restitution) * into;
  return hit;
}

export default class Shrapnel extends Ability {
  private steel!: HardSurfaceMaterial;
  private shapeCache!: ShapeCache;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private plate: any;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private bolt: any;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private canisterShape: any;
  /** The fragments' dice (the field is never drawn: the bodies are steel). */
  private field!: ShatterField;
  private frags: HardMesh[] = [];
  private canister!: HardMesh;
  private pocks!: GroundField;
  private sparks!: ParticleSystem;
  private smoke!: ParticleSystem;
  private burst = false;
  private burstAt = 0;
  /** The one dice roll: the sheaf's resting phase, 0..1 of a turn. */
  private seed = 0;
  private live = 0;
  /** Fragments past their lifetime (the field retires them for good). */
  private retired = new Uint8Array(CAPACITY);
  /** Has each fragment's first contact been signed. */
  private bounced = new Uint8Array(CAPACITY);
  /** The marks the ground field handed back, and whose fragment made them. */
  private markSlots: (THREE.Vector4 | null)[] = new Array(POCK_MARKS).fill(null);
  private markFragment = new Int32Array(POCK_MARKS);
  private markCount = 0;

  createShaders(): void {
    this.steel = createHardSurfaceMaterial({ environment: this.ctx.environment, flatShading: false });

    this.shapeCache = new ShapeCache({ capacity: 3 });
    this.plate = plateShape({ cornerSteps: 4, boltSegments: 12, boltInset: 0.2 });
    this.bolt = boltShape({ shankSegments: 14, threadSteps: 5 });
    this.canisterShape = boltShape({ shankSegments: 18, threadSteps: 6 });

    // The fragments' dice. Its own drawing is never shown: the bodies are drawn in steel below.
    this.field = new ShatterField(this, { geometry: () => new THREE.TetrahedronGeometry(0.5), variants: VARIANTS, capacity: CAPACITY, renderOrder: 2, name: "ShrapnelDice" });

    for (let v = 0; v < VARIANTS; v++) {
      const mesh = new HardMesh(this, this.fragmentGeometry(v), this.steel, CAPACITY / VARIANTS);
      mesh.castShadow = true;
      mesh.receiveShadow = true;
      mesh.renderOrder = 2;
      mesh.count = 0;
      mesh.visible = false;
      mesh.name = `Shrapnel:frags${v}`;
      this.frags.push(mesh);
    }

    this.canister = new HardMesh(this, this.shapeCache.get(SLOT_CANISTER, HardShape.BOLT, this.canisterShape), this.steel);
    this.canister.castShadow = true;
    this.canister.renderOrder = 2;
    this.canister.name = "Shrapnel:canister";

    // A nick in the floor shades it; it never lights it.
    this.pocks = new GroundField(this.group, { mode: GroundMode.POCK, marks: POCK_MARKS, additive: false, depthTest: true, name: "ShrapnelPocks" });
    this.pocks.setVisible(false);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.sparks = particles.get("shrapnel.sparks", { capacity: 3000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.5;
    this.sparks.uniforms.uEndSize.value = 0.22;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.44;

    // Propellant smoke, not additive: it hides the fragments crossing it.
    this.smoke = particles.get("shrapnel.smoke", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.smoke.uniforms.uDrag.value = 1.9;
    this.smoke.uniforms.uEndSize.value = 3.0;
    this.smoke.uniforms.uSizeIn.value = 0.1;
    this.smoke.uniforms.uFadeIn.value = 0.14;
    this.smoke.uniforms.uFadeOut.value = 0.32;
  }

  get instanceCount(): number {
    return this.live + (this.burst ? 0 : 1);
  }

  get impactDuration(): number {
    const c = settings.shrapnel;
    return Math.max(0.4, (c.holdTime + c.smokeLifetime * 0.5) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.2, settings.shrapnel.fadeTime);
  }

  private get sinceBurst(): number {
    return this.burst ? Math.max(0, this.age - this.burstAt) : 0;
  }

  /** The steel's temperature, 0..1: Newton's cooling from `heatStart` once it has burst. */
  private get heatNow(): number {
    const c = settings.shrapnel;
    if (!this.burst) return saturate(c.heatStart);
    return saturate(c.heatStart) * Math.exp(-Math.max(c.coolRate, 0) * this.sinceBurst);
  }

  /** One fragment silhouette: 0 a torn plate, 1 a bolt; centred each time it's rebuilt. */
  private fragmentGeometry(variant: number): THREE.BufferGeometry {
    const c = settings.shrapnel;
    let geometry: THREE.BufferGeometry;
    if (variant === 0) {
      const s = this.plate;
      s.width = Math.max(c.plateWidth, 0.1);
      s.depth = Math.max(c.plateDepth, 0.1);
      s.thickness = Math.max(c.plateThickness, 0.01);
      s.bevel = Math.max(c.plateBevel, 0);
      s.corner = clamp(c.plateCorner, 0, 0.5);
      s.bolts = Math.max(0, Math.round(c.plateBolts));
      s.boltRadius = Math.max(c.plateBoltRadius, 0.005);
      geometry = this.shapeCache.get(SLOT_PLATE, HardShape.PLATE, s);
    } else {
      const s = this.bolt;
      s.length = Math.max(c.boltLength, 0.4);
      s.headHeight = Math.max(c.boltHead, 0.1);
      s.shankRadius = clamp(c.boltShank, 0.05, 0.48);
      s.threadTurns = Math.max(c.boltThread, 0);
      s.threadDepth = Math.max(c.boltThreadDepth, 0);
      geometry = this.shapeCache.get(SLOT_BOLT, HardShape.BOLT, s);
    }
    if (this.shapeCache.changed) geometry.center();
    return geometry;
  }

  onSpawn(): void {
    this.seed = rand();
    this.burst = false;
    this.burstAt = 0;
    this.markCount = 0;
    this.markSlots.fill(null);
    this.bounced.fill(0);
    this.retired.fill(0);

    this.field.clear();
    this.pocks.clearMarks();
    this.pocks.setVisible(false);
    this.canister.visible = true;

    this.sync(1, 0);
  }

  /** Everything from the live settings: `fade` 1 to 0 as the cast goes, `fadePhase` 0..1
   * through the fade only (the floor drop). */
  private sync(fade: number, fadePhase: number): void {
    const c = settings.shrapnel;
    const g = settings.global;
    this.landingPoint(_land);
    this.syncSteel(c, g);
    this.syncCanister(c);
    this.syncFragments(c, g, fadePhase);
    this.syncPocks(c, g, fade);
    this.syncParticles(c, g);
  }

  private landingPoint(out: THREE.Vector3): THREE.Vector3 {
    this.pointAt(1, out);
    out.y = 0;
    return out;
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private syncSteel(c: any, g: any): void {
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

    _hard.heat = this.heatNow;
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

    syncHardSurfaceMaterial(this.steel, _hard);
  }

  /** The canister on its arc over the cast line: `apex·sin(πu)`, tumbling end over end. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private syncCanister(c: any): void {
    if (this.burst) {
      this.canister.visible = false;
      this.canister.update();
      return;
    }
    const s = this.canisterShape;
    s.length = Math.max(c.canisterLength, 0.4);
    s.headHeight = Math.max(c.canisterHead, 0.1);
    s.shankRadius = clamp(c.canisterShank, 0.05, 0.48);
    s.threadTurns = Math.max(c.canisterThread, 0);
    s.washer = Math.max(c.canisterWasher, 0);
    this.canister.geometry = this.shapeCache.get(SLOT_CANISTER, HardShape.BOLT, s);

    const u = this.phase === AbilityPhase.TRAVEL ? saturate(this.u) : 1;
    this.pointAt(u, this.canister.position);
    this.canister.position.y = c.canisterHeight * (1 - u) + c.chargeHeight * u + c.canisterApex * Math.sin(Math.PI * u);
    this.canister.scale.setScalar(Math.max(c.canisterSize, 0.02));
    this.canister.rotation.set(c.canisterSpin * this.age, this.seed * Math.PI * 2, Math.atan2(this.direction.x, this.direction.z));
    this.canister.visible = true;
    this.canister.update();
  }

  /** The sheaf: the live flight numbers, then every fragment flown again and drawn. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private syncFragments(c: any, g: any, fadePhase: number): void {
    for (let v = 0; v < VARIANTS; v++) this.frags[v].geometry = this.fragmentGeometry(v);

    _throw.centre.copy(_land);
    _throw.radius = c.chargeRadius;
    _throw.spawnRadius = c.chargeRadius;
    _throw.spawnHeight = c.chargeHeight;

    // The launch, fitted to the aim indicator.
    _throw.range = Math.max(c.zoneRadius, 0.1);
    _throw.elevation = c.elevation;
    _throw.speedScale = c.speedScale;
    _throw.speedJitter = c.speedJitter;
    _throw.spread = c.spread;
    _throw.gravity = c.gravity;

    // The ricochet.
    _throw.restitution = c.restitution;
    _throw.friction = c.friction;
    _throw.tumbleKeep = c.tumbleKeep;
    _throw.bounces = c.bounces;
    _throw.stopSpeed = c.stopSpeed;
    _throw.slide = c.slide;
    _throw.groundSpin = c.groundSpin;
    _throw.seat = c.seat;
    // The exit: the floor drops away under the settled pieces.
    _throw.floor = -c.exitSink * Easing.inQuad(saturate(fadePhase));

    // The bodies.
    _throw.size = c.fragSize;
    _throw.sizeJitter = c.fragSizeJitter;
    _throw.shrink = c.fragShrink;
    _throw.shrinkPower = c.fragShrinkPower;
    _throw.spin = c.fragSpin;
    _throw.spinJitter = c.fragSpinJitter;
    _throw.lifetime = c.fragLifetime * g.lifetime;
    _throw.randomness = g.randomness;

    this.updateFragments(this.age);
  }

  /** The field's frame loop with the ricochet's flight (no floor clamp: the solver owns the
   * floor) and a tumble read from the gathered spin seconds. */
  private updateFragments(now: number): void {
    const p = _throw;
    const lifetime = Math.max(0.02, p.lifetime);
    const shrink = saturate(p.shrink);
    const used = [0, 0];
    let live = 0;

    for (let i = 0; i < CAPACITY; i++) {
      const record = this.field.records[i];
      const variant = i % VARIANTS;
      const slot = (i / VARIANTS) | 0;
      const born = this.retired[i] ? -1 : record.born;
      const age = born < 0 ? -1 : now - born;
      const life = age / lifetime;

      if (age < 0 || life >= 1) {
        if (born >= 0 && life >= 1) this.retired[i] = 1;
        _dummy.position.set(0, -999, 0);
        _dummy.quaternion.identity();
        _dummy.scale.setScalar(0.0001);
        _dummy.updateMatrix();
        this.frags[variant].setMatrixAt(slot, _dummy.matrix);
        used[variant] = Math.max(used[variant], slot + 1);
        continue;
      }

      const size = baseSizeOf(record, p) * (1 - shrink * Math.pow(life, p.shrinkPower));
      flight(record, p, age, _dummy.position);
      const rate = p.spin * (1 + record.spinRoll * p.spinJitter * p.randomness);
      _axis.set(record.axisX, record.axisY, record.axisZ);
      if (_axis.lengthSq() < 1e-8) _axis.copy(_up);
      _axis.normalize();
      _dummy.quaternion.setFromAxisAngle(_axis, rate * _turns);
      _dummy.scale.setScalar(Math.max(size, 0.0005));
      _dummy.updateMatrix();
      this.frags[variant].setMatrixAt(slot, _dummy.matrix);
      used[variant] = Math.max(used[variant], slot + 1);
      live++;
    }

    for (let v = 0; v < VARIANTS; v++) {
      this.frags[v].count = used[v];
      this.frags[v].visible = live > 0;
      this.frags[v].update();
    }
    this.live = live;
  }

  private recordLive(i: number): ShatterRecord | null {
    const record = this.field.records[i];
    return record.born >= 0 && !this.retired[i] ? record : null;
  }

  /** The craters, worked out again from the solver every frame so they follow the settings. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private syncPocks(c: any, g: any, fade: number): void {
    const radius = Math.max(c.pockRadius, 0.5);

    for (let i = 0; i < this.markCount; i++) {
      const slot = this.markSlots[i];
      if (!slot) continue;
      const record = this.recordLive(this.markFragment[i]);
      if (!record || firstBounce(record, _throw, _contact, _outgoing) < 0) continue;
      slot.x = (_contact.x - _land.x) / radius;
      slot.y = (_contact.z - _land.z) / radius;
      slot.w = saturate(c.pockLoad);
    }

    const p = _pock;
    p.centre = _land;
    p.yaw = 0;
    p.height = c.pockHeight;
    p.radius = radius;
    p.length = radius * 2;
    p.grow = 1;
    p.recede = 0;
    p.progress = 1;
    p.fade = fade;
    p.seed = this.seed * 100;

    p.edge = c.pockEdge;
    p.ragged = c.pockRagged;
    p.raggedScale = c.pockRaggedScale;
    p.warp = c.pockWarp;

    p.relief = c.pockRelief;
    p.normalStep = c.pockNormalStep;
    p.ambient = c.pockAmbient;
    p.wrap = c.pockWrap;
    p.specular = c.pockSpecular;
    p.gloss = c.pockGloss;
    p.parallax = c.pockParallax;

    p.depth = c.pockDepth;
    p.lift = c.pockLift;
    p.thickness = c.pockRimWidth;
    p.detail = c.pockGrain;
    p.speed = c.pockDig;
    p.markLife = c.pockLife;
    p.markRadius = c.pockMarkRadius;

    p.additive = false;
    // The scorch is the fragment's own temperature: it fades with the cooling.
    p.emissive = c.pockEmissive * (0.25 + 0.75 * this.heatNow);
    p.opacity = c.pockOpacity;
    p.depthFade = c.pockDepthFade;
    p.colorBase = c.colorPockBase;
    p.colorEdge = c.colorPockEdge;
    p.colorGlow = c.colorPockGlow;
    p.colorDeep = c.colorPockDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;

    this.pocks.update(p);
    this.pocks.setVisible(this.markCount > 0 && fade > 0.004);
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private syncParticles(c: any, g: any): void {
    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = 1.8 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = c.smokeTurbulence * g.turbulence;
  }

  /** The tint sparks leave at: the black-body colour of the steel that threw them, let back
   * toward the first gradient stop by `sparkHeatTint`. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private sparkTint(c: any): THREE.Color {
    blackbodyColor(heatToKelvin(this.heatNow, _hard), _tint);
    return _tint.lerp(getColor(c.colorSparkA), 1 - saturate(c.sparkHeatTint));
  }

  /** A crater and a spray wherever a fragment has just touched down for the first time. */
  private pollContacts(): void {
    const c = settings.shrapnel;
    const g = settings.global;
    const time = frame.uTime.value;
    const count = Math.round(c.bounceSparks * g.particleCount);

    for (let i = 0; i < CAPACITY; i++) {
      if (this.bounced[i]) continue;
      const record = this.recordLive(i);
      if (!record) continue;
      const hit = firstBounce(record, _throw, _contact, _outgoing);
      if (hit < 0 || this.age - record.born < hit) continue;

      this.bounced[i] = 1;

      if (this.markCount < POCK_MARKS) {
        const index = this.markCount++;
        this.markFragment[index] = i;
        // Written now too: `syncPocks` has already run this frame.
        const radius = Math.max(c.pockRadius, 0.5);
        this.markSlots[index] = this.pocks.mark((_contact.x - _land.x) / radius, (_contact.z - _land.z) / radius, time, saturate(c.pockLoad));
        this.pocks.setVisible(true);
      }

      if (count > 0) {
        _pos.copy(_contact);
        _emit.position = _pos;
        _emit.radius = 0.05;
        // Along the outgoing velocity: sparks off a ricochet leave the way it did.
        _emit.direction = _dir.copy(_outgoing).normalize();
        _emit.speed = c.sparkSpeed * 0.55;
        _emit.speedVariance = 0.7;
        _emit.spread = 0.35;
        _emit.inherit = null;
        _emit.anchor = null;
        _emit.size = 0.1;
        _emit.sizeVariance = 0.7;
        _emit.life = c.sparkLifetime * 0.7;
        _emit.lifeVariance = 0.5;
        _emit.spin = 0;
        _emit.tint = this.sparkTint(c);
        _emit.time = time;
        this.sparks.emit(count, _emit);
        _emit.tint = null;
      }
    }
  }

  onTravel(dt: number): void {
    this.sync(1, 0);
    // The light rides the canister.
    this.position.copy(this.canister.position);
    this.ctx.shake.rumble(settings.shrapnel.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.shrapnel;
    const g = settings.global;
    const time = frame.uTime.value;

    this.burst = true;
    this.burstAt = this.age;
    this.landingPoint(_land);

    // `along = 1`: every fragment from the circle's centre, scattered inside `chargeRadius`.
    this.field.burst(this.age, Math.min(Math.round(c.fragCount), CAPACITY), 1, 0);
    this.sync(1, 0);

    _pos.copy(_land);
    _pos.y = c.chargeHeight;

    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.5,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.4,
      displace: 0.7,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _emit.position = _pos;
    _emit.radius = Math.max(c.chargeRadius, 0.05);
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.sparkSpeed;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.18;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = this.sparkTint(c);
    _emit.time = time;
    this.sparks.emit(Math.round(c.burstSparks * g.particleCount), _emit);
    _emit.tint = null;

    _emit.speed = c.smokeSpeed;
    _emit.speedVariance = 0.75;
    _emit.spread = 0.95;
    _emit.size = 0.85;
    _emit.sizeVariance = 0.5;
    _emit.life = c.smokeLifetime;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.5;
    this.smoke.emit(Math.round(c.smokeCount * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onFade(_dt: number, t: number): void {
    const c = settings.shrapnel;
    // `t` 0..1 while the pieces move, then 1..2 while the floor drops out from under them.
    const fadePhase = t <= 1 ? 0 : saturate(t - 1);
    const fade = t <= 1 ? 1 : 1 - Easing.inQuad(fadePhase);
    this.sync(fade, fadePhase);
    this.pollContacts();
    this.position.copy(_land).setY(c.lightHeight);
  }

  onDestroy(): void {
    this.burst = false;
    this.burstAt = 0;
    this.markCount = 0;
    this.markSlots.fill(null);
    this.bounced.fill(0);
    this.field.clear();
    this.pocks.clearMarks();
    this.pocks.setVisible(false);
    this.live = 0;
    for (const frag of this.frags) {
      frag.count = 0;
      frag.update();
    }
    this.canister.visible = false;
    this.canister.update();
  }

  dispose(): void {
    this.pocks.dispose();
    this.shapeCache.dispose();
    this.steel.dispose();
    for (const frag of this.frags) frag.dispose();
    this.canister.dispose();
    super.dispose();
  }
}
