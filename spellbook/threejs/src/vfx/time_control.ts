// What a chrono spell does to the clock (the reference's vfx/TimeControl.js). Three things, and
// two of them draw nothing:
//
// - Regions of bent time (`timeField`): up to four spheres every particle system and time-aware
//   shader reads. Inside one the clock is `hold + (clock - hold) * rate`: rate 0 holds everything
//   at the moment the region locked, -1 runs it backwards, 0.2 is slow motion.
// - A recording of the caster (`TimeRecorder`) and ghosts replaying it (`GhostRig`). A cast given
//   a `caster` gets real copies of it, posed from the recording; without one a ghost is a figure
//   of human size. Either is drawn with the ghost material (vfx/ghost.wesl) or a spell's own.
// - A clock that turns round (`reverseTime`, `reverseRate`, `TimeWarpClock`, `RewindGate`): hand
//   its time to anything worked out from a clock and it runs backwards.
//
//   // A stasis field, whole:
//   onSpawn() {
//     this.region = this.borrow(timeField.acquire());   // null when all four are taken
//     this.region?.lock();
//   }
//   onTravel() {
//     const c = settings.stasisfield;
//     if (!this.region) return;
//     this.region.centre.copy(this.origin).setY(c.domeHeight);
//     this.warp.radius = c.zoneRadius;
//     this.warp.core = c.holdCore;
//     this.warp.strength = c.holdStrength;
//     this.warp.rate = 0;
//     this.region.sync(this.warp);                       // every frame
//   }
//   onDestroy() { this.region = null; }                  // the cast gives the slot back itself
//
// Spells give places in their own space (the floor at 0). The regions are kept in the world, as
// particles are: the real floor's height is added on the way in. A shape of a spell's own
// follows them with `uTimeRegionCount: 0, uTimeRegion: frame.uTimeRegion, uTimeRegionWarp:
// frame.uTimeRegionWarp` in its uniforms (the count copied from `frame.uTimeRegionCount` each
// frame) and the reference's `warpedTime` loop in its shader.

import * as THREE from "three/webgpu";
import type { Ability } from "../ability";
import { putColor } from "../color";
import { frame, MAX_TIME_REGIONS } from "../frame";
import { clamp, saturate } from "../math";
import type { Shape, ShapeOptions } from "../wesl";
import ghostWesl from "./ghost.wesl?raw";

export { MAX_TIME_REGIONS };

const _pos = new THREE.Vector3();
const _quat = new THREE.Quaternion();
const _scale = new THREE.Vector3();
const UP = new THREE.Vector3(0, 1, 0);
/** Where a lookup landed: two ring slots and the blend between them. */
const _cursor = { index: 0, next: 0, blend: 0, inside: false };
const _slerp = new Float32Array(4);

/* ---------------------------------------------------------------------- */
/* 1. The time field                                                       */
/* ---------------------------------------------------------------------- */

export interface TimeRegionParams {
  /** Metres: the outer edge, past which the clock is untouched. */
  radius: number;
  /** 0..1 of the radius held at full strength. */
  core: number;
  /** 0..1 master weight; 0 is a region that does nothing. */
  strength: number;
  /** The clock's rate inside: 0 stasis, -1 rewind, 0.2 slow, 1 as outside. */
  rate: number;
}

/** One region's numbers, with their defaults. Read on every `sync()`. */
export function timeRegionParams(): TimeRegionParams {
  return { radius: 6, core: 0.65, strength: 1, rate: 0 };
}

/** How strongly a region holds a world point, 0..1 (`time_region_falloff` in the shaders). */
function falloff(x: number, y: number, z: number, region: THREE.Vector4, warp: THREE.Vector4): number {
  const outer = Math.max(region.w, 1e-4);
  const inner = Math.min(saturate(warp.y) * outer, outer - 1e-3);
  const dx = x - region.x;
  const dy = y - region.y;
  const dz = z - region.z;
  const d = Math.sqrt(dx * dx + dy * dy + dz * dz);
  const s = saturate((d - inner) / (outer - inner));
  return saturate(warp.x) * (1 - s * s * (3 - 2 * s));
}

/**
 * One slot of the field. It keeps its slot and the moment it locked; every metre and rate arrives
 * through `sync()`, from the spell's settings, each frame. `centre` is written by the spell, in
 * the spell's own space.
 */
export class TimeRegion {
  readonly centre = new THREE.Vector3();
  private _hold = 0;
  /** Pool-side. */
  _live = false;

  constructor(private readonly field: TimeField, readonly index: number) {}

  /** True between `acquire()` and `release()`. */
  get isLive(): boolean {
    return this._live;
  }

  /** The moment this region locked, on the clock `lock()` was given. */
  get hold(): number {
    return this._hold;
  }

  /**
   * Stamps the moment the region snapped shut: everything inside is held at it, mirrored about
   * it or slowed around it. The frame's clock by default (a stasis field); a rewind that reaches
   * further back passes an earlier moment.
   */
  lock(now: number = frame.uTime.value): this {
    this._hold = now;
    return this;
  }

  place(position: THREE.Vector3): this {
    this.centre.copy(position);
    return this;
  }

  placeXYZ(x: number, y: number, z: number): this {
    this.centre.set(x, y, z);
    return this;
  }

  /** Gives the shaders this frame's centre and numbers. */
  sync(p?: Partial<TimeRegionParams> | null): this {
    if (!this._live) return this;
    frame.uTimeRegion[this.index].set(this.centre.x, this.centre.y + frame.castFloor, this.centre.z, Math.max(p?.radius ?? 0, 0));
    frame.uTimeRegionWarp[this.index].set(saturate(p?.strength ?? 1), saturate(p?.core ?? 0.65), this._hold, p?.rate ?? 0);
    return this;
  }

  /** How strongly this region holds a point (in the spell's space), 0..1. */
  weightAt(pos: THREE.Vector3): number {
    if (!this._live) return 0;
    return falloff(pos.x, pos.y + frame.castFloor, pos.z, frame.uTimeRegion[this.index], frame.uTimeRegionWarp[this.index]);
  }

  /** Gives the slot back and leaves it bending nothing. Returns null. */
  release(): null {
    this.field.release(this);
    return null;
  }

  /** Pool-side. */
  _claim(now: number): void {
    this._live = true;
    this._hold = now;
    this.centre.set(0, 0, 0);
    frame.uTimeRegion[this.index].set(0, 0, 0, 0);
    frame.uTimeRegionWarp[this.index].set(0, 0, now, 1);
  }

  /** Pool-side. Strength 0 and rate 1 both bend nothing: both are written. */
  _retire(): void {
    this._live = false;
    this._hold = 0;
    frame.uTimeRegion[this.index].set(0, 0, 0, 0);
    frame.uTimeRegionWarp[this.index].set(0, 0, 0, 1);
  }
}

/** The pool of time regions, and the CPU's copy of what the shaders work out. */
export class TimeField {
  private readonly regions: TimeRegion[] = [];

  constructor() {
    for (let i = 0; i < MAX_TIME_REGIONS; i++) this.regions.push(new TimeRegion(this, i));
  }

  get liveCount(): number {
    let n = 0;
    for (const region of this.regions) if (region._live) n++;
    return n;
  }

  /**
   * Claims a slot, locked at `now`. Null when all four are taken: guard every use, and keep it
   * with `this.borrow(...)` so the cast gives it back when it ends however it ends.
   */
  acquire(now: number = frame.uTime.value): TimeRegion | null {
    for (const region of this.regions) {
      if (region._live) continue;
      region._claim(now);
      this.repack();
      return region;
    }
    return null;
  }

  /** Gives a slot back. Fine with null, or with a region already given back. */
  release(region: TimeRegion | null | undefined): null {
    if (!region || this.regions[region.index] !== region || !region._live) return null;
    region._retire();
    this.repack();
    return null;
  }

  /**
   * The clock a point (in the spell's space) lives on: `warpedTime` in the reference's shaders.
   * For placing something on a held effect; a shader that follows the regions bends itself.
   */
  clockAt(clock: number, pos: THREE.Vector3): number {
    const count = frame.uTimeRegionCount.value;
    if (count < 0.5) return clock;
    let bent = clock;
    for (let i = 0; i < MAX_TIME_REGIONS && i < count; i++) {
      const warp = frame.uTimeRegionWarp[i];
      const w = falloff(pos.x, pos.y + frame.castFloor, pos.z, frame.uTimeRegion[i], warp);
      bent += (warp.z + (bent - warp.z) * warp.w - bent) * w;
    }
    return bent;
  }

  /** How held a point (in the spell's space) is, 0..1: the strongest region wins. */
  weightAt(pos: THREE.Vector3): number {
    const count = frame.uTimeRegionCount.value;
    if (count < 0.5) return 0;
    let held = 0;
    for (let i = 0; i < MAX_TIME_REGIONS && i < count; i++) {
      held = Math.max(held, falloff(pos.x, pos.y + frame.castFloor, pos.z, frame.uTimeRegion[i], frame.uTimeRegionWarp[i]));
    }
    return held;
  }

  /** Retires every region (a scene being cleared). */
  reset(): this {
    for (const region of this.regions) region._retire();
    frame.uTimeRegionCount.value = 0;
    return this;
  }

  /** The count is the highest slot in use plus one: a free slot below it bends nothing. */
  private repack(): void {
    let high = 0;
    for (let i = 0; i < MAX_TIME_REGIONS; i++) if (this.regions[i]._live) high = i + 1;
    frame.uTimeRegionCount.value = high;
  }
}

/** The one pool. */
export const timeField = new TimeField();

/* ---------------------------------------------------------------------- */
/* 2. The recorder                                                         */
/* ---------------------------------------------------------------------- */

/** The most samples a track keeps. */
export const MAX_TRACK_SAMPLES = 240;
/** The most bones (or parts) a track records. */
export const MAX_TRACK_BONES = 128;
/** position(3) + quaternion(4). Scale isn't recorded. */
const FLOATS_PER_BONE = 7;

export interface RecorderParams {
  /** Samples a second. */
  rate: number;
  /** Seconds of history kept. */
  window: number;
}

export function recorderParams(): RecorderParams {
  return { rate: 30, window: 2.5 };
}

/**
 * What a recording follows under `source`, in the order a `GhostRig` copied from the same source
 * finds them: every skeleton's bones, or, for a caster with no skeleton, every object under it
 * (so a figure built of moving parts is replayed too).
 */
function trackedNodes(source: THREE.Object3D): THREE.Object3D[] {
  const seen = new Set<THREE.Object3D>();
  const nodes: THREE.Object3D[] = [];
  source.traverse((node) => {
    const skinned = node as THREE.SkinnedMesh;
    if (!skinned.isSkinnedMesh || !skinned.skeleton) return;
    for (const bone of skinned.skeleton.bones) {
      if (!bone || seen.has(bone)) continue;
      seen.add(bone);
      nodes.push(bone);
    }
  });
  if (nodes.length === 0) {
    source.traverse((node) => {
      if (node !== source) nodes.push(node);
    });
  }
  return nodes;
}

/**
 * A ring of the caster's transform and pose, by time. Per sample: the time, the caster's
 * position (in the spell's space: the floor at 0) and rotation, and every followed bone's own
 * position and rotation. Playback is by
 * the delay asked for, so changing a delay while the game is paused walks the ghosts through
 * the recording.
 */
export class TimeRecorder {
  readonly capacity: number;
  readonly boneCeiling: number;
  private readonly time: Float32Array;
  private readonly root: Float32Array;
  private readonly pose: Float32Array | null;
  /** The rig being watched, or null. */
  source: THREE.Object3D | null = null;
  /** What's recorded of it, matched by index to every `GhostRig`'s. */
  readonly bones: THREE.Object3D[] = [];
  private count = 0;
  private cursor = 0;
  private last = -1e9;

  /** `bones: 0` records the caster's transform only. */
  constructor({ capacity = 120, bones = MAX_TRACK_BONES }: { capacity?: number; bones?: number } = {}) {
    this.capacity = clamp(Math.round(capacity), 2, MAX_TRACK_SAMPLES);
    this.boneCeiling = clamp(Math.round(bones), 0, MAX_TRACK_BONES);
    this.time = new Float32Array(this.capacity);
    this.root = new Float32Array(this.capacity * FLOATS_PER_BONE);
    this.pose = this.boneCeiling > 0 ? new Float32Array(this.capacity * this.boneCeiling * FLOATS_PER_BONE) : null;
  }

  get boneCount(): number {
    return this.bones.length;
  }

  get sampleCount(): number {
    return this.count;
  }

  /** The newest sample's time (-Infinity on an empty track). */
  get newest(): number {
    return this.count ? this.time[this.slot(this.count - 1)] : -Infinity;
  }

  /** The oldest sample's time (Infinity on an empty track). */
  get oldest(): number {
    return this.count ? this.time[this.slot(0)] : Infinity;
  }

  /** Seconds between the oldest and newest sample. */
  get span(): number {
    return this.count > 1 ? this.newest - this.oldest : 0;
  }

  /** Watches a rig (null: none; `sample` then records the transform it's given). */
  attach(source: THREE.Object3D | null): this {
    this.source = source ?? null;
    this.bones.length = 0;
    this.clear();
    if (!source || this.boneCeiling === 0) return this;
    const nodes = trackedNodes(source);
    for (const node of nodes) if (this.bones.length < this.boneCeiling) this.bones.push(node);
    if (nodes.length > this.boneCeiling) {
      console.warn(`TimeRecorder: the rig has ${nodes.length} bones and the ceiling is ${this.boneCeiling}; the rest will hold their pose.`);
    }
    return this;
  }

  detach(): this {
    return this.attach(null);
  }

  /** Empties the track. */
  clear(): this {
    this.count = 0;
    this.cursor = 0;
    this.last = -1e9;
    return this;
  }

  /**
   * Writes a sample if one is due: not when `now` hasn't moved on far enough for `p.rate` (so a
   * paused frame writes nothing), and not when `now` is earlier than the newest sample (a
   * reversed clock pointed at its own recorder). With no rig attached it records `position` and
   * `quaternion` (where the cast's caster stands, in the spell's space) as the caster's
   * transform. True if a sample was written.
   */
  sample(now: number, p?: Partial<RecorderParams> | null, position?: THREE.Vector3, quaternion?: THREE.Quaternion): boolean {
    const source = this.source;
    if (!source && !position) return false;
    if (this.count > 0) {
      if (now < this.last) return false;
      const rate = clamp(p?.rate ?? 30, 1, 240);
      if (now - this.last < 1 / rate) return false;
    }

    const slot = this.cursor;
    this.cursor = (this.cursor + 1) % this.capacity;
    if (this.count < this.capacity) this.count++;
    this.time[slot] = now;
    this.last = now;

    if (source) {
      source.updateWorldMatrix(true, false);
      source.matrixWorld.decompose(_pos, _quat, _scale);
      // Kept in the spell's space, as every place a spell works with is.
      _pos.y -= frame.castFloor;
    } else {
      _pos.copy(position!);
      if (quaternion) _quat.copy(quaternion);
      else _quat.identity();
    }
    const r = slot * FLOATS_PER_BONE;
    this.root[r + 0] = _pos.x;
    this.root[r + 1] = _pos.y;
    this.root[r + 2] = _pos.z;
    this.root[r + 3] = _quat.x;
    this.root[r + 4] = _quat.y;
    this.root[r + 5] = _quat.z;
    this.root[r + 6] = _quat.w;

    const pose = this.pose;
    if (!pose) return true;
    const base = slot * this.boneCeiling * FLOATS_PER_BONE;
    for (let b = 0; b < this.bones.length; b++) {
      const bone = this.bones[b];
      const o = base + b * FLOATS_PER_BONE;
      pose[o + 0] = bone.position.x;
      pose[o + 1] = bone.position.y;
      pose[o + 2] = bone.position.z;
      pose[o + 3] = bone.quaternion.x;
      pose[o + 4] = bone.quaternion.y;
      pose[o + 5] = bone.quaternion.z;
      pose[o + 6] = bone.quaternion.w;
    }
    return true;
  }

  /** Drops samples older than `now - p.window`. */
  trim(now: number, p?: Partial<RecorderParams> | null): this {
    const window = Math.max(p?.window ?? 2.5, 0);
    while (this.count > 1 && now - this.time[this.slot(0)] > window) this.count--;
    return this;
  }

  /**
   * The caster's transform at `t`. False when `t` is off either end of the track (the outputs
   * are then the nearest sample's: a ghost with no history should hide).
   */
  transformAt(t: number, outPosition: THREE.Vector3, outQuaternion: THREE.Quaternion): boolean {
    this.locate(t);
    if (this.count === 0) return false;
    const a = _cursor.index * FLOATS_PER_BONE;
    const b = _cursor.next * FLOATS_PER_BONE;
    const k = _cursor.blend;
    const r = this.root;
    outPosition.set(r[a + 0] + (r[b + 0] - r[a + 0]) * k, r[a + 1] + (r[b + 1] - r[a + 1]) * k, r[a + 2] + (r[b + 2] - r[a + 2]) * k);
    THREE.Quaternion.slerpFlat(_slerp as unknown as number[], 0, r as unknown as number[], a + 3, r as unknown as number[], b + 3, k);
    outQuaternion.set(_slerp[0], _slerp[1], _slerp[2], _slerp[3]);
    return _cursor.inside;
  }

  /**
   * Drives a ghost's bones to the pose at `t` (their own position and rotation; scale is the
   * copy's). False when `t` is off the end of the track. A ghost with nothing to pose (the
   * stand-in figure) is only told whether `t` is on the track.
   */
  poseAt(t: number, ghost: GhostRig | null | undefined): boolean {
    this.locate(t);
    if (this.count === 0) return false;
    const pose = this.pose;
    const bones = ghost?.bones;
    if (!pose || !bones || bones.length === 0) return _cursor.inside;

    const stride = this.boneCeiling * FLOATS_PER_BONE;
    const a = _cursor.index * stride;
    const b = _cursor.next * stride;
    const k = _cursor.blend;
    const n = Math.min(bones.length, this.bones.length);
    for (let i = 0; i < n; i++) {
      const bone = bones[i];
      if (!bone) continue;
      const oa = a + i * FLOATS_PER_BONE;
      const ob = b + i * FLOATS_PER_BONE;
      bone.position.set(pose[oa + 0] + (pose[ob + 0] - pose[oa + 0]) * k, pose[oa + 1] + (pose[ob + 1] - pose[oa + 1]) * k, pose[oa + 2] + (pose[ob + 2] - pose[oa + 2]) * k);
      THREE.Quaternion.slerpFlat(_slerp as unknown as number[], 0, pose as unknown as number[], oa + 3, pose as unknown as number[], ob + 3, k);
      bone.quaternion.set(_slerp[0], _slerp[1], _slerp[2], _slerp[3]);
    }
    return _cursor.inside;
  }

  /** The ring slot of the `i`-th sample from the oldest. */
  private slot(i: number): number {
    return (this.cursor - this.count + i + this.capacity * 2) % this.capacity;
  }

  /** Brackets `t` (a binary search: every ghost asks for a different, old moment). */
  private locate(t: number): boolean {
    const n = this.count;
    if (n === 0) {
      _cursor.index = 0;
      _cursor.next = 0;
      _cursor.blend = 0;
      _cursor.inside = false;
      return false;
    }
    if (n === 1) {
      _cursor.index = this.slot(0);
      _cursor.next = _cursor.index;
      _cursor.blend = 0;
      _cursor.inside = false;
      return false;
    }
    const time = this.time;
    let lo = 0;
    let hi = n - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (time[this.slot(mid)] <= t) lo = mid;
      else hi = mid - 1;
    }
    const a = this.slot(lo);
    const b = this.slot(Math.min(lo + 1, n - 1));
    const ta = time[a];
    const tb = time[b];
    _cursor.index = a;
    _cursor.next = b;
    _cursor.blend = tb > ta ? saturate((t - ta) / (tb - ta)) : 0;
    _cursor.inside = t >= time[this.slot(0)] && t <= time[this.slot(n - 1)];
    return _cursor.inside;
  }
}

/* ---------------------------------------------------------------------- */
/* 3. Ghosts                                                               */
/* ---------------------------------------------------------------------- */

export interface GhostLook {
  /** Where the skin was bright, where it was dark, and the fresnel edge. */
  tint: string | THREE.Color;
  deep: string | THREE.Color;
  rimColor: string | THREE.Color;
  /** 0..1 how far the skin is washed towards tint and deep. */
  bleach: number;
  /** 0..1 master opacity (each ghost's dimming goes here). */
  fade: number;
  /** 0..1 how much thinner the ghost is head-on than edge-on. */
  facing: number;
  /** The edge's glow, and its tightness. */
  rim: number;
  rimPower: number;
  /** The bands' glow, bands a metre of height, and metres a second they travel down the body. */
  glow: number;
  bandScale: number;
  bandSpeed: number;
  /** 0..1 dissolve (1 removes the ghost), its noise's features a metre, the burning edge's width and glow. */
  erode: number;
  erodeScale: number;
  edge: number;
  edgeGlow: number;
  /** So two ghosts don't dissolve alike. */
  seed: number;
}

/** How a ghost looks, with the reference's defaults: close to the caster, dimmer. */
export function ghostLook(): GhostLook {
  return {
    tint: "#d5be8c", deep: "#3b3526", rimColor: "#f2e6c4", bleach: 0.7,
    fade: 1, facing: 0.35, rim: 1.4, rimPower: 2.6,
    glow: 0.35, bandScale: 5.5, bandSpeed: 0.9,
    erode: 0, erodeScale: 3.4, edge: 0.14, edgeGlow: 2.2, seed: 0,
  };
}

/** The stand-in figure's height in metres (the reference's character). */
export const STAND_IN_HEIGHT = 1.78;

/**
 * The figure a ghost is drawn on when the cast has no caster to copy: a rounded body of human
 * size standing on its feet at the origin, facing +z. Head, shoulders, waist and legs are one
 * turned profile, flattened front to back.
 */
export function standInGeometry(): THREE.BufferGeometry {
  // Height (a share of the figure's) and radius (metres) along the body.
  const PROFILE = [[0, 0], [0, 0.085], [0.05, 0.1], [0.28, 0.12], [0.5, 0.175], [0.62, 0.15], [0.74, 0.19], [0.815, 0.205], [0.855, 0.1], [0.875, 0.065], [0.905, 0.095], [0.945, 0.105], [0.985, 0.07], [1, 0]];
  const STEPS = 4;
  const SIDES = 20;
  const FLATTEN = 0.62;

  // The profile, eased between its points.
  const rings: number[][] = [];
  for (let i = 0; i < PROFILE.length - 1; i++) {
    for (let k = 0; k < STEPS; k++) {
      const t = k / STEPS;
      const e = t * t * (3 - 2 * t);
      rings.push([PROFILE[i][0] + (PROFILE[i + 1][0] - PROFILE[i][0]) * t, PROFILE[i][1] + (PROFILE[i + 1][1] - PROFILE[i][1]) * e]);
    }
  }
  rings.push(PROFILE[PROFILE.length - 1]);

  const n = rings.length;
  const position: number[] = [];
  const normal: number[] = [];
  const uv: number[] = [];
  const index: number[] = [];
  const _n = new THREE.Vector3();
  for (let i = 0; i < n; i++) {
    const [h, r] = rings[i];
    const [h0, r0] = rings[Math.max(i - 1, 0)];
    const [h1, r1] = rings[Math.min(i + 1, n - 1)];
    const dy = (h1 - h0) * STAND_IN_HEIGHT;
    const dr = r1 - r0;
    for (let s = 0; s <= SIDES; s++) {
      const theta = (s / SIDES) * Math.PI * 2;
      const cos = Math.cos(theta);
      const sin = Math.sin(theta);
      position.push(r * cos, h * STAND_IN_HEIGHT, r * sin * FLATTEN);
      // A turned, flattened surface's normal: (f cos dy, -f dr, sin dy).
      _n.set(FLATTEN * cos * dy, -FLATTEN * dr, sin * dy);
      if (_n.lengthSq() > 0) _n.normalize();
      else _n.set(0, 1, 0);
      normal.push(_n.x, _n.y, _n.z);
      uv.push(s / SIDES, h);
    }
  }
  for (let i = 0; i < n - 1; i++) {
    for (let s = 0; s < SIDES; s++) {
      const a = i * (SIDES + 1) + s;
      const b = a + SIDES + 1;
      index.push(a, b, a + 1, b, b + 1, a + 1);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(position, 3));
  geometry.setAttribute("normal", new THREE.Float32BufferAttribute(normal, 3));
  geometry.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  geometry.setIndex(index);
  return geometry;
}

/**
 * The ghost material (the reference's `createGhostMaterial`): lit like a body, washed towards a
 * tint by its own brightness, with a fresnel edge, bands travelling down it and a dissolve, all
 * measured in the world so two ghosts a metre apart differ. For `ability.shape(...)`.
 */
export function ghostShape(geometry: THREE.BufferGeometry = standInGeometry()): ShapeOptions {
  return {
    name: "Ghost",
    source: ghostWesl,
    geometry,
    blend: "blend",
    lit: true,
    doubleSided: false,
    uniforms: {
      uGhostTint: new THREE.Color(1, 1, 1), uGhostDeep: new THREE.Color(0.1, 0.1, 0.1), uGhostRimColor: new THREE.Color(1, 1, 1),
      uGhostBase: new THREE.Color(1, 1, 1), uGhostRoughness: 0.85,
      uGhostBleach: 0.7, uGhostFade: 1, uGhostFacing: 0.35, uGhostRim: 1.4, uGhostRimPower: 2.6,
      uGhostGlow: 0.35, uGhostBandScale: 5.5, uGhostBandSpeed: 0.9,
      uGhostErode: 0, uGhostErodeScale: 3.4, uGhostEdge: 0.14, uGhostEdgeGlow: 2.2, uGhostSeed: 0,
    },
  };
}

/** Gives a ghost material's uniforms a look. */
export function applyGhostLook(u: Shape["u"], look?: Partial<GhostLook> | null): Shape["u"] {
  const l = look ?? {};
  putColor(u.uGhostTint.value, l.tint, "#d5be8c");
  putColor(u.uGhostDeep.value, l.deep, "#3b3526");
  putColor(u.uGhostRimColor.value, l.rimColor, "#f2e6c4");
  u.uGhostBleach.value = saturate(l.bleach ?? 0.7);
  u.uGhostFade.value = saturate(l.fade ?? 1);
  u.uGhostFacing.value = saturate(l.facing ?? 0.35);
  u.uGhostRim.value = Math.max(l.rim ?? 1.4, 0);
  u.uGhostRimPower.value = Math.max(l.rimPower ?? 2.6, 0.05);
  u.uGhostGlow.value = Math.max(l.glow ?? 0.35, 0);
  u.uGhostBandScale.value = l.bandScale ?? 5.5;
  u.uGhostBandSpeed.value = l.bandSpeed ?? 0.9;
  u.uGhostErode.value = saturate(l.erode ?? 0);
  u.uGhostErodeScale.value = Math.max(l.erodeScale ?? 3.4, 1e-3);
  u.uGhostEdge.value = Math.max(l.edge ?? 0.14, 1e-3);
  u.uGhostEdgeGlow.value = Math.max(l.edgeGlow ?? 2.2, 0);
  u.uGhostSeed.value = l.seed ?? 0;
  return u;
}

/** Walks two hierarchies of the same shape at once. */
function parallelTraverse(a: THREE.Object3D, b: THREE.Object3D, visit: (a: THREE.Object3D, b: THREE.Object3D) => void): void {
  visit(a, b);
  const n = Math.min(a.children.length, b.children.length);
  for (let i = 0; i < n; i++) parallelTraverse(a.children[i], b.children[i], visit);
}

export interface GhostRigOptions {
  /** The caster to copy (it can come later, through `setSource()`). */
  source?: THREE.Object3D | null;
  /** A shape of the spell's own to draw the ghost with (made with `ability.shape(...)` on
   * `standInGeometry()`, from a shader without a `@vertex`), in place of the ghost material. */
  shape?: Shape;
  renderOrder?: number;
}

/**
 * One echo of the caster. Given a caster it's a real copy of its meshes: skinned meshes on a
 * skeleton of the copy's own, which a `TimeRecorder` can drive to any past pose (geometry is
 * shared with the caster). With no caster it's the stand-in figure. `setSource()` builds the
 * copy: call it when a cast starts, not every frame (it does nothing if the caster is the same).
 */
export class GhostRig {
  readonly object3D = new THREE.Group();
  /** Its material, and the stand-in figure's mesh. */
  readonly shape: Shape;
  /** The copy's bones, matched by index to `TimeRecorder.bones`. */
  bones: THREE.Object3D[] = [];
  readonly meshes: THREE.Mesh[] = [];
  source: THREE.Object3D | null = null;
  private clone: THREE.Object3D | null = null;
  private readonly renderOrder: number;

  constructor(ability: Ability, options: GhostRigOptions = {}) {
    this.object3D.name = "GhostRig";
    this.renderOrder = options.renderOrder ?? 4;
    this.shape = options.shape ?? ability.shape(ghostShape());
    this.shape.mesh.renderOrder = this.renderOrder;
    this.object3D.add(this.shape.mesh);
    ability.lifted.add(this.object3D);
    if (options.source) this.setSource(options.source);
  }

  /** One for each mesh of the caster (one for the stand-in figure). */
  get drawCalls(): number {
    return this.source ? this.meshes.length : 1;
  }

  get boneCount(): number {
    return this.bones.length;
  }

  /** True when it's a copy of a caster (false: the stand-in figure). */
  get hasSource(): boolean {
    return this.source !== null;
  }

  get visible(): boolean {
    return this.object3D.visible;
  }

  set visible(value: boolean) {
    this.object3D.visible = !!value;
  }

  /**
   * Builds the copy of `source` (null: back to the stand-in figure). The copy stands at the
   * rig's own place and heading, whatever the caster's are. Always true: there's a figure either way.
   */
  setSource(source: THREE.Object3D | null): boolean {
    if (this.source === source) return true;
    this.teardown();
    if (!source) return true;

    const clone = source.clone(true);
    clone.position.set(0, 0, 0);
    clone.quaternion.identity();
    const map = new Map<THREE.Object3D, THREE.Object3D>();
    parallelTraverse(source, clone, (a, b) => map.set(a, b));

    // The ghost material starts from the first material's colour and roughness.
    if (this.shape.u.uGhostBase) {
      let first: THREE.Material | null = null;
      source.traverse((node) => {
        const material = (node as THREE.Mesh).material;
        if (first || !material) return;
        first = Array.isArray(material) ? material[0] : material;
      });
      const skin = first as (THREE.MeshStandardMaterial & { isMeshBasicMaterial?: boolean }) | null;
      if (skin?.color?.isColor) this.shape.u.uGhostBase.value.copy(skin.color);
      else this.shape.u.uGhostBase.value.set(1, 1, 1);
      this.shape.u.uGhostRoughness.value = typeof skin?.roughness === "number" ? skin.roughness : 0.85;
    }

    for (const [original, copy] of map) {
      const mesh = copy as THREE.Mesh;
      if (!mesh.isMesh) continue;
      mesh.material = this.shape.material;
      mesh.castShadow = false;
      mesh.receiveShadow = false;
      // The copy is driven by bones the frustum test knows nothing about.
      mesh.frustumCulled = false;
      mesh.renderOrder = this.renderOrder;
      this.meshes.push(mesh);

      const skinned = original as THREE.SkinnedMesh;
      if (!skinned.isSkinnedMesh || !skinned.skeleton) continue;
      const bones: THREE.Bone[] = [];
      let complete = true;
      for (const bone of skinned.skeleton.bones) {
        const cloned = map.get(bone);
        if (!cloned) {
          complete = false;
          break;
        }
        bones.push(cloned as THREE.Bone);
      }
      if (!complete) {
        // Bound to the caster's own skeleton it would mirror the caster exactly.
        console.warn("GhostRig: the caster's skeleton reaches outside the copied objects; not binding.");
        continue;
      }
      const inverses = skinned.skeleton.boneInverses.map((m) => new THREE.Matrix4().copy(m));
      (copy as THREE.SkinnedMesh).bind(new THREE.Skeleton(bones, inverses), skinned.bindMatrix);
    }

    // What playback drives, found as `TimeRecorder.attach()` finds it.
    for (const node of trackedNodes(source)) {
      const cloned = map.get(node);
      if (cloned) this.bones.push(cloned);
    }

    this.shape.mesh.visible = false;
    this.object3D.add(clone);
    this.clone = clone;
    this.source = source;
    return true;
  }

  /** Stands the ghost somewhere (in the spell's space), turned `heading` radians about +y (0 faces
   * +z), or by a rotation straight off the recorder. */
  place(position: THREE.Vector3, heading: number | THREE.Quaternion = 0): this {
    this.object3D.position.copy(position);
    if (typeof heading === "number") this.object3D.quaternion.setFromAxisAngle(UP, heading);
    else if (heading) this.object3D.quaternion.copy(heading);
    return this;
  }

  /** Its size against the caster's own (a shrinking echo reads as a receding one). */
  setScale(scale: number): this {
    this.object3D.scale.setScalar(scale);
    return this;
  }

  /** Gives the ghost material this frame's look (nothing, for a shape of the spell's own). */
  sync(look?: Partial<GhostLook> | null): this {
    if (this.shape.u.uGhostTint) applyGhostLook(this.shape.u, look);
    return this;
  }

  /** Lets the copy go. Its geometry is the caster's; the material is the spell's shape's. */
  dispose(): void {
    this.teardown();
    this.object3D.parent?.remove(this.object3D);
  }

  private teardown(): void {
    if (this.clone) this.object3D.remove(this.clone);
    this.clone = null;
    this.bones = [];
    this.meshes.length = 0;
    this.source = null;
    this.shape.mesh.visible = true;
  }
}

/** The caster a cast was given (`cast({ ..., caster })`), or null. */
export function findCaster(ability: Ability): THREE.Object3D | null {
  return ability.caster ?? null;
}

/* ---------------------------------------------------------------------- */
/* 4. Reverse                                                              */
/* ---------------------------------------------------------------------- */

export interface ReverseParams {
  /** Times forward speed before the turn. */
  rate: number;
  /** Seconds of the spell's age at which time stops going forward. */
  turnAt: number;
  /** Seconds held at the turn. */
  hold: number;
  /** Times the speed it then runs backwards at. */
  back: number;
  /** The earliest moment the clock may reach, in seconds. */
  floor: number;
}

export function reverseParams(): ReverseParams {
  return { rate: 1, turnAt: 0.55, hold: 0.12, back: 1.8, floor: 0 };
}

/**
 * The bent clock for a spell `age` seconds old: forward at `rate`, held, then backwards at `back`
 * down to `floor`. Hand it to anything worked out from a clock and it runs the beat.
 */
export function reverseTime(age: number, p?: Partial<ReverseParams> | null): number {
  const rate = p?.rate ?? 1;
  const turn = Math.max(p?.turnAt ?? 0.55, 0);
  const hold = Math.max(p?.hold ?? 0.12, 0);
  const back = p?.back ?? 1.8;
  const floor = p?.floor ?? 0;
  if (age <= turn) return Math.max(floor, age * rate);
  const peak = turn * rate;
  if (age <= turn + hold) return Math.max(floor, peak);
  return Math.max(floor, peak - (age - turn - hold) * back);
}

/**
 * That clock's speed: `rate` on the way out, 0 at the top and at the floor, `-back` on the way
 * home. Emit while it's positive; stop while it isn't.
 */
export function reverseRate(age: number, p?: Partial<ReverseParams> | null): number {
  const rate = p?.rate ?? 1;
  const turn = Math.max(p?.turnAt ?? 0.55, 0);
  const hold = Math.max(p?.hold ?? 0.12, 0);
  const back = p?.back ?? 1.8;
  const floor = p?.floor ?? 0;
  if (age <= turn) return age * rate <= floor ? 0 : rate;
  if (age <= turn + hold) return 0;
  return turn * rate - (age - turn - hold) * back <= floor ? 0 : -back;
}

/**
 * A clock moved on by a rate each frame, for a rate that doesn't come from settings. Prefer
 * `reverseTime` where it does: a clock that's been added up can't be worked out again from
 * changed settings.
 */
export class TimeWarpClock {
  /** The bent clock: hand this to what should follow it. */
  now = 0;
  /** The signed step the last `advance()` took. */
  step = 0;
  /** The rate last asked for. */
  rate = 1;
  private sign = 1;
  /** True on the frame the direction changed. */
  turned = false;

  constructor(start = 0) {
    this.reset(start);
  }

  reset(start = 0): this {
    this.now = start;
    this.step = 0;
    this.rate = 1;
    this.sign = 1;
    this.turned = false;
    return this;
  }

  /** Moves on by `dt` seconds at `rate` (negative runs it backwards), kept between `floor` and
   * `ceiling`. Gives the signed step it took. */
  advance(dt: number, rate = 1, floor = -Infinity, ceiling = Infinity): number {
    this.rate = rate;
    const next = clamp(this.now + dt * rate, floor, ceiling);
    this.step = next - this.now;
    this.now = next;
    const sign = this.step > 1e-9 ? 1 : this.step < -1e-9 ? -1 : 0;
    this.turned = sign !== 0 && sign !== this.sign;
    if (sign !== 0) this.sign = sign;
    return this.step;
  }

  /** +1, -1, or the last direction while it stands still. */
  get direction(): number {
    return this.sign;
  }

  get reversing(): boolean {
    return this.step < 0;
  }

  get stalled(): boolean {
    return this.step === 0;
  }

  /** The seconds for what can't be undone (rate emitters, arcs, decals): never negative. */
  get emitDt(): number {
    return Math.max(0, this.step);
  }

  /** How much clock passed, either way. */
  get spanDt(): number {
    return Math.abs(this.step);
  }
}

/**
 * A one-shot that arms again when time runs back past it: for a beat a spell fires at a moment,
 * on a clock that can turn round. `mark` is read each call, so it can come from settings.
 */
export class RewindGate {
  private side = -1;
  /** How many times it has fired, either way. */
  crossings = 0;

  /** Arms it on the "before" side, so the first crossing forward fires even from on the mark. */
  reset(): this {
    this.side = -1;
    this.crossings = 0;
    return this;
  }

  /** True once the clock is past the mark. */
  get past(): boolean {
    return this.side > 0;
  }

  /** +1: `time` crossed `mark` forwards, -1: backwards, 0: neither. */
  poll(time: number, mark: number): number {
    const side = time >= mark ? 1 : -1;
    if (side === this.side) return 0;
    this.side = side;
    this.crossings++;
    return side;
  }
}
