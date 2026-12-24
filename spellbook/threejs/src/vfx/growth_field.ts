// Things that come out of the ground (the reference's vfx/GrowthField.js): instances of a unit
// shape erupting along the cast's line or across a zone: spikes, spears, ribs, thorns, slabs.
//
// A record of the field is dice and one timestamp. Every metre, radian and second is worked out
// from the params handed to `update()`, so a spell fills them from its settings every frame and a
// standing field follows its settings.
//
// The field owns placement and timing; the look is the spell's. It gives the geometry (a factory
// called as `factory(variant, shape)`, giving a unit shape: footprint within 0.5 of the axis on
// y = 0, tip at y = 1) and the material: a shape's options whose shader takes the vertex inputs
// listed in growth_field.wesl (where the reference patched a MeshStandardMaterial with
// patchGrowthMaterial). The field draws one mesh a variant with that material; `field.u` sets a
// number on all of them.
//
//   this.field = new GrowthField(this.group, {
//     geometry: (v, shape) => createSpearGeometry(v, shape),
//     material: umbralMaterial(),            // { name, source, blend, lit, uniforms, ... }
//     shape: this.fillShape(),
//     capacity: 240,
//   });
//   // spawn
//   this.field.plant(count, 0.22);
//   // travel, every frame
//   this.field.u.uRimGain.value = c.rimGain;
//   this.field.syncGeometry(this.fillShape());
//   this.field.triggerUpTo(this.age, this.u, c.riseStagger, c.frontBias, false);
//   this.field.update(this.age, this.fillParams(), 0);

import * as THREE from "three/webgpu";
import { attribute, cross, mix, positionGeometry, step, uniform, vec3 } from "three/tsl";
import { frame, fx } from "../frame";
import { Easing, lerp, saturate, smoothstep } from "../math";
import { rand } from "../random";
import { makeShape, type Shape, type ShapeOptions } from "../wesl";
import growthFieldWesl from "./growth_field.wesl?raw";
import { disruptUniforms, hookFieldsWesl } from "./hook_fields";

export { growthFieldWesl };

const TAU = Math.PI * 2;

const _position = new THREE.Vector3();
const _lean = new THREE.Vector3();
const _axis = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _tilt = new THREE.Quaternion();
const _spin = new THREE.Quaternion();
const _breachPos = new THREE.Vector3();
const _zero = new THREE.Vector3();
const _forward = new THREE.Vector3(0, 0, 1);
const _right = new THREE.Vector3(1, 0, 0);

/** Whether growth-field materials follow the scene hooks' disruption field (Spellbreak). Off by
 * default, as the reference draws it: its growth materials carry the disruption code but are never
 * handed the field's numbers, so whatever stands inside a Spellbreak stays whole there. Read when a
 * material is made: set it before the spells load. */
export const growthDisrupt = { enabled: false };

/** A growth material's `uDisruptRegion`, `uDisruptPower` and `uDisruptShard`: the hooks' own
 * vectors while `growthDisrupt.enabled`, a field switched off otherwise. */
export function growthDisruptUniforms(): ReturnType<typeof disruptUniforms> {
  if (growthDisrupt.enabled) return disruptUniforms();
  return { uDisruptRegion: new THREE.Vector4(0, 0, 0, 0), uDisruptPower: new THREE.Vector4(0, 0, 0, 0.35), uDisruptShard: new THREE.Vector4(6, 0, 0, 0) };
}

/** Where the field is laid out. */
export const GrowthLayout = Object.freeze({
  /** A band down the cast's line, widening with `widthCurve`. */
  LINE: 0,
  /** A ring about a centre, `innerRadius` to `radius`. */
  ZONE: 1,
});

/** How an instance arrives. */
export const GrowthEmerge = Object.freeze({
  /** Punches up out of the floor: buried, then slid into place. */
  PUSH: 0,
  /** Grows where it stands, from nothing. */
  SCALE: 1,
});

/** Every measurement `update` reads, with the reference's defaults. A params object only needs
 * the ones a spell sets. */
export function growthParams() {
  return {
    // The mode and the basis (the spell's own vectors).
    layout: GrowthLayout.LINE as number,
    emerge: GrowthEmerge.PUSH as number,
    origin: null as THREE.Vector3 | null, // on the floor
    direction: null as THREE.Vector3 | null, // flat, length 1
    side: null as THREE.Vector3 | null, // to the side, length 1
    length: 10, // metres down the line
    centre: null as THREE.Vector3 | null, // a zone's middle: the far end of the line if left out
    radius: 4, // metres, a zone's outer radius
    innerRadius: 0, // metres, its inner radius (0 fills the disc)

    // The line's footprint (metres unless noted).
    widthNear: 0.5, // the band's half-width at the caster
    width: 2.5, // and at the far end
    widthCurve: 1, // under 1 flares early, over 1 stays narrow then opens out
    frontBias: 1, // under 1 crowds instances toward the far end
    clumping: 1, // over 1 pulls them toward the centre line
    scatter: 0.5, // more sideways jitter, as a share of the half-width there

    // The zone's footprint.
    radialCurve: 1, // under 1 pushes the band toward the rim
    radialJitter: 0, // metres of wander along the radius
    angleJitter: 0, // radians of wander in bearing

    // The group held back by `plant`.
    clusterRadius: -1, // metres; under 0: 1.25 of the far half-width

    // The silhouette.
    heightNear: 0.5, // metres at the near end (the centre)
    height: 3, // metres at the far end (the rim)
    heightCurve: 1,
    heightJitter: 0.4, // plus or minus this share
    crown: 0, // 0..1: how much shorter the flanks are than the spine
    crownPower: 1.4, // how sharply that falls off
    peak: 1, // a swell at the far end
    peakWidth: 0.25, // the share of the cast it covers
    rubble: 0, // 0..1: the chance an instance is wreckage
    rubbleScale: 0.3, // its height's factor then
    rubbleSpread: 1.25, // and its radius's
    minHeight: 0.02,

    radiusNear: 0.3, // metres, the base radius at the near end (the centre)
    radius2: -1, // metres at the far end (the rim); under 0: the same
    radiusCurve: 0.6,
    radiusJitter: 0.4,
    minRadius: 0.01,

    // Orientation.
    lean: 0, // radians away from the caster (outward from a zone's centre)
    leanJitter: 0,
    leanRamp: 0.65, // 0 leans everything equally, 1 only the far end
    leanForward: 0.75, // the weight of "away from the caster" in the lean
    leanOutward: 0.85, // the weight of "out across the band"
    twist: 1, // 0..1 of a full turn of random yaw
    tilt: 0, // radians of extra random tip, any bearing

    // Where the base sits.
    baseHeight: 0, // metres above the floor
    baseJitter: 0,

    // The eruption.
    riseTime: 0.18, // seconds from buried to full height
    riseOvershoot: 0.25, // how far past full height the punch carries
    settle: 0.5, // seconds the overshoot rings for
    springRate: 14, // radians a second of that ring
    emergeSink: 0.85, // the share of its height an instance starts buried by
    birthScale: 0.86, // the footprint's scale as it breaks through
    birthFade: 0.18, // seconds the birth flash decays over
    breachAt: 0.25, // how far out an instance is when `onBreach` fires

    // Withdrawal.
    sinkDepth: 0.4, // metres a withdrawing instance drops beyond its own height

    // The spellbook's `settings.global.randomness`: multiplies every jitter.
    randomness: 1,
  };
}

export type GrowthParams = Partial<ReturnType<typeof growthParams>>;

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type GrowthShapeParams = any;

/** Dice and one timestamp. */
interface GrowthRecord {
  along: number; // 0..1 down the line, before frontBias
  lateral: number; // -1..1 across the band, before clumping
  scatter: number; // -1..1 more sideways (or bearing) jitter
  angle: number; // 0..1 of a turn: its bearing in the cluster, or in a zone
  radial: number; // 0..1, even over a disc
  cluster: boolean; // held back for the group at the far end (the centre)
  rubbleRoll: number;
  heightRoll: number;
  radiusRoll: number;
  leanRoll: number;
  tiltRoll: number;
  tiltBearing: number;
  baseRoll: number;
  yaw: number;
  stagger: number; // 0..1 of the caller's stagger
  eruptTime: number; // the age it was set off at, or -1 while buried
  breached: boolean;
}

export interface GrowthOptions {
  /** Makes variant `variant`'s unit shape. It needs `position`; a `normal` is used when the
   * material's shader takes `n`, and a four-number attribute `extra` when it takes `e`. */
  geometry: (variant: number, shape: GrowthShapeParams) => THREE.BufferGeometry;
  /** The spell's material: a shape's options (without geometry) whose shader takes a field's
   * vertex inputs. growth_field.wesl and hook_fields.wesl are included for it. */
  material: Omit<ShapeOptions, "geometry">;
  /** The first shape params, handed to the factory. */
  shape?: GrowthShapeParams;
  /** Distinct silhouettes, each its own draw call. */
  variants?: number;
  /** The most instances a cast. */
  capacity?: number;
  renderOrder?: number;
  castShadow?: boolean;
  receiveShadow?: boolean;
}

interface Instances {
  /** (x, y, z, seed) an instance. */
  place: THREE.InstancedBufferAttribute;
  /** Its lean and turn, a quaternion. */
  turn: THREE.InstancedBufferAttribute;
  /** (radius, height, birth flash 1..0, 0). */
  size: THREE.InstancedBufferAttribute;
}

export class GrowthField {
  readonly parent: THREE.Object3D;
  readonly factory: GrowthOptions["geometry"];
  readonly variants: number;
  readonly capacity: number;
  readonly slots: number;
  /** Called the frame an instance breaks the surface (chips, a puff, a mark). Set it once. */
  onBreach: null | ((index: number, position: THREE.Vector3, radius: number, height: number) => void) = null;
  readonly meshes: THREE.Mesh[] = [];
  /** One shape a variant, all with the spell's material. */
  readonly shapes: Shape[] = [];
  /** The material's numbers: setting one sets it on every variant (vectors and colours are
   * shared by them already). */
  readonly u: Shape["u"] = {};
  readonly records: GrowthRecord[] = [];
  private readonly instances: Instances[] = [];
  private readonly wantsNormals: boolean;
  private readonly wantsExtra: boolean;
  private _count = 0;
  private readonly _shadowScale = uniform(1);
  private _clusterStart: number;
  private readonly _used: Int32Array;
  private _shapeKeys: string[] | null = null;
  private _shapeValues: Float64Array | null = null;

  constructor(parent: THREE.Object3D, options: GrowthOptions) {
    const { geometry, material, shape = null, variants = 3, capacity = 288, renderOrder = 2, castShadow = true, receiveShadow = true } = options;
    if (typeof geometry !== "function") throw new Error("GrowthField: options.geometry must be a factory");
    if (!material) throw new Error("GrowthField: options.material is required");

    this.parent = parent;
    this.factory = geometry;
    this.variants = Math.max(1, Math.round(variants));
    this.capacity = Math.max(1, Math.round(capacity));
    this.slots = Math.ceil(this.capacity / this.variants);
    this.wantsNormals = /@location\(6\)/.test(material.source);
    this.wantsExtra = /@location\(7\)/.test(material.source);

    const uniforms = material.uniforms ?? {};
    for (let v = 0; v < this.variants; v++) {
      const attr = () => new THREE.InstancedBufferAttribute(new Float32Array(this.slots * 4), 4).setUsage(THREE.DynamicDrawUsage);
      const instances: Instances = { place: attr(), turn: attr(), size: attr() };
      // An instance's seed belongs to its slot.
      for (let i = 0; i < this.slots; i++) instances.place.array[i * 4 + 3] = rand() * 10;
      this.instances.push(instances);

      const made = makeShape(fx, { ...material, uniforms, includes: [hookFieldsWesl, growthFieldWesl, ...(material.includes ?? [])], geometry: this._buildGeometry(v, shape) });
      const mesh = made.mesh;
      // Where an instance stands, for three's own lighting and for the shadow it casts (the
      // shader places the picture itself).
      const a = attribute("fx0", "vec4");
      const q = attribute("fx1", "vec4");
      const b = attribute("fx2", "vec4");
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      const placed = (local: any) => {
        // (An instance a spell placed itself has its own size along z in `b.w`.)
        const scaled = local.mul(vec3(b.x, b.y, mix(b.x, b.w, step(1e-6, b.w))));
        const turned = scaled.add(cross(q.xyz, cross(q.xyz, scaled).add(scaled.mul(q.w))).mul(2));
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        return turned.add(a.xyz).add(vec3(0, made.floor as any, 0));
      };
      const node = made.material as THREE.NodeMaterial;
      node.positionNode = placed(positionGeometry);
      // The shadow's shape: the instance shrunk toward its middle by `shadowScale`.
      const middle = vec3(0, 0.5, 0);
      node.castShadowPositionNode = placed(middle.add(positionGeometry.sub(middle).mul(this._shadowScale)));
      mesh.castShadow = castShadow;
      mesh.receiveShadow = receiveShadow;
      mesh.frustumCulled = false;
      mesh.renderOrder = renderOrder;
      parent.add(mesh);
      this.meshes.push(mesh);
      this.shapes.push(made);
    }
    for (const key of Object.keys(this.shapes[0].u)) {
      const targets = this.shapes.map((s) => s.u[key]);
      this.u[key] = {
        get value() {
          return targets[0].value;
        },
        set value(v) {
          for (const t of targets) t.value = v;
        },
      };
    }

    for (let i = 0; i < this.capacity; i++) {
      this.records.push({ along: 0, lateral: 0, scatter: 0, angle: 0, radial: 0, cluster: false, rubbleRoll: 0, heightRoll: 0, radiusRoll: 0, leanRoll: 0, tiltRoll: 0, tiltBearing: 0, baseRoll: 0, yaw: 0, stagger: 0, eruptTime: -1, breached: false });
    }
    this._clusterStart = this.capacity;
    this._used = new Int32Array(this.variants);

    if (shape) {
      this._shapeKeys = Object.keys(shape);
      this._shapeValues = new Float64Array(this._shapeKeys.length);
      for (let k = 0; k < this._shapeKeys.length; k++) this._shapeValues[k] = +shape[this._shapeKeys[k]];
    }
  }

  /** Instances planted now. */
  get count(): number {
    return this._count;
  }

  /** How much of its shadow an instance casts, 1..0: the shadow's shape is the instance shrunk
   * toward its middle by this. For a material whose shader takes its instances apart (a
   * dissolve), so their shadows go with them. */
  get shadowScale(): number {
    return this._shadowScale.value;
  }

  set shadowScale(scale: number) {
    this._shadowScale.value = saturate(scale);
  }

  get drawCalls(): number {
    return this.variants;
  }

  /* --- Geometry --- */

  private _buildGeometry(variant: number, shape: GrowthShapeParams): THREE.InstancedBufferGeometry {
    const unit = this.factory(variant, shape);
    const geometry = new THREE.InstancedBufferGeometry();
    const position = unit.getAttribute("position");
    const corners = position.count;
    geometry.setAttribute("position", position);
    if (unit.index) geometry.setIndex(unit.index);
    const { place, turn, size } = this.instances[variant];
    geometry.setAttribute("fx0", place);
    geometry.setAttribute("fx1", turn);
    geometry.setAttribute("fx2", size);
    const local = new Float32Array(corners * 4);
    for (let i = 0; i < corners; i++) local.set([position.getX(i), position.getY(i), position.getZ(i), 0], i * 4);
    geometry.setAttribute("fx3", new THREE.BufferAttribute(local, 4));
    if (this.wantsNormals) {
      if (!unit.getAttribute("normal")) unit.computeVertexNormals();
      const normal = unit.getAttribute("normal");
      const n = new Float32Array(corners * 4);
      for (let i = 0; i < corners; i++) n.set([normal.getX(i), normal.getY(i), normal.getZ(i), 0], i * 4);
      geometry.setAttribute("fx4", new THREE.BufferAttribute(n, 4));
    }
    if (this.wantsExtra) geometry.setAttribute("fx5", unit.getAttribute("extra") ?? new THREE.BufferAttribute(new Float32Array(corners * 4), 4));
    geometry.instanceCount = 0;
    return geometry;
  }

  /** Remakes the unit shapes when a shape param moved (facets, taper and bend are in the
   * geometry). True if it did. */
  syncGeometry(shape: GrowthShapeParams): boolean {
    if (!shape) return false;
    if (!this._shapeKeys || !this._shapeValues) {
      this._shapeKeys = Object.keys(shape);
      this._shapeValues = new Float64Array(this._shapeKeys.length).fill(NaN);
    }
    let changed = false;
    for (let k = 0; k < this._shapeKeys.length; k++) {
      const value = +shape[this._shapeKeys[k]];
      if (value !== this._shapeValues[k]) {
        this._shapeValues[k] = value;
        changed = true;
      }
    }
    if (!changed) return false;

    for (let v = 0; v < this.variants; v++) {
      const mesh = this.meshes[v];
      const previous = mesh.geometry as THREE.InstancedBufferGeometry;
      const geometry = this._buildGeometry(v, shape);
      geometry.instanceCount = previous.instanceCount;
      mesh.geometry = geometry;
      previous.dispose();
    }
    return true;
  }

  /* --- Planting: the only place the dice are rolled --- */

  /** Rolls a fresh field (in `onSpawn`). `clusterShare`, 0..1, holds the last of the count back
   * from the travelling front: on a line they land in a ring about the far end, in a zone inside
   * `innerRadius`. Returns how many were planted. */
  plant(count: number, clusterShare = 0): number {
    const wanted = Math.min(this.capacity, Math.max(0, Math.round(count)));
    const clustered = Math.round(wanted * saturate(clusterShare));

    this._count = wanted;
    this._clusterStart = wanted - clustered;
    const spine = Math.max(1, this._clusterStart);

    for (let i = 0; i < wanted; i++) {
      const record = this.records[i];
      const cluster = i >= this._clusterStart;
      record.cluster = cluster;
      record.eruptTime = -1;
      record.breached = false;
      record.yaw = rand();
      record.stagger = rand();
      record.heightRoll = rand() * 2 - 1;
      record.radiusRoll = rand() * 2 - 1;
      record.leanRoll = rand() * 2 - 1;
      record.tiltRoll = rand() * 2 - 1;
      record.tiltBearing = rand();
      record.baseRoll = rand() * 2 - 1;
      record.scatter = rand() * 2 - 1;
      record.rubbleRoll = rand();
      record.lateral = rand() * 2 - 1;
      record.angle = rand();
      // The root keeps a disc evenly filled.
      record.radial = Math.sqrt(rand());
      // One instance a slot down the line with a jitter inside it, so a sparse field still
      // covers the whole cast.
      record.along = cluster ? 1 : (i + rand()) / spine;
    }

    for (let i = wanted; i < this.capacity; i++) this.records[i].eruptTime = -1;
    this._setCounts(0);
    return wanted;
  }

  /** Takes everything away (in `onDestroy`). */
  clear(): void {
    this._count = 0;
    this._clusterStart = this.capacity;
    this._setCounts(0);
  }

  private _setCounts(count: number): void {
    for (const mesh of this.meshes) {
      (mesh.geometry as THREE.InstancedBufferGeometry).instanceCount = count;
      mesh.visible = count > 0;
    }
  }

  /* --- Triggering --- */

  /** Sets off everything the travelling front has reached (a line). `limit`: how far down the
   * line the front is, 0..1; `stagger`: seconds of random delay between neighbours; `frontBias`:
   * the same number `update` is given; `includeCluster`: the far group too. */
  triggerUpTo(now: number, limit: number, stagger: number, frontBias = 1, includeCluster = false): void {
    for (let i = 0; i < this._count; i++) {
      const record = this.records[i];
      if (record.eruptTime >= 0) continue;
      if (record.cluster) {
        if (!includeCluster) continue;
      } else if (Math.pow(record.along, frontBias) > limit) {
        continue;
      }
      record.eruptTime = now + record.stagger * stagger;
    }
  }

  /** Sets off everything the front has reached along the radius (a zone). `invert` fills from
   * the rim inward. */
  triggerRadial(now: number, limit: number, stagger: number, invert = false, includeCluster = true): void {
    for (let i = 0; i < this._count; i++) {
      const record = this.records[i];
      if (record.eruptTime >= 0) continue;
      if (record.cluster && !includeCluster) continue;
      const r = invert ? 1 - record.radial : record.radial;
      if (!record.cluster && r > limit) continue;
      record.eruptTime = now + record.stagger * stagger;
    }
  }

  /** Sets off the lot. */
  triggerAll(now: number, stagger: number): void {
    for (let i = 0; i < this._count; i++) {
      const record = this.records[i];
      if (record.eruptTime >= 0) continue;
      record.eruptTime = now + record.stagger * stagger;
    }
  }

  /** Sets off one instance, `delay` seconds from now. */
  triggerIndex(now: number, index: number, delay = 0): void {
    if (index < 0 || index >= this._count) return;
    const record = this.records[index];
    if (record.eruptTime >= 0) return;
    record.eruptTime = now + delay;
  }

  /** Whether every planted instance has been set off. */
  get isFullyTriggered(): boolean {
    for (let i = 0; i < this._count; i++) if (this.records[i].eruptTime < 0) return false;
    return true;
  }

  /* --- Resolving: every metre, radian and second comes from here --- */

  /** Where along the curves an instance is read: 0 at the caster, 1 at the far end. */
  private _curveT(record: GrowthRecord, p: GrowthParams): number {
    if ((p.layout ?? GrowthLayout.LINE) === GrowthLayout.ZONE) return record.radial;
    if (record.cluster) return 1;
    return Math.pow(saturate(record.along), p.frontBias ?? 1);
  }

  /** The line's half-width at `t`, in metres. */
  private _halfWidth(t: number, p: GrowthParams): number {
    return lerp(p.widthNear ?? 0.5, p.width ?? 2.5, Math.pow(saturate(t), p.widthCurve ?? 1));
  }

  /** How far to the side, as a share of the half-width there (signed). */
  private _lateralNorm(record: GrowthRecord, p: GrowthParams): number {
    const raw = record.lateral;
    const clumped = Math.sign(raw) * Math.pow(Math.abs(raw), p.clumping ?? 1);
    return clumped + record.scatter * (p.scatter ?? 0);
  }

  /** How far off the spine: 0 on the axis, 1 at the edge. */
  private _edgeNorm(record: GrowthRecord, p: GrowthParams): number {
    if ((p.layout ?? GrowthLayout.LINE) === GrowthLayout.ZONE) return saturate(Math.abs(record.lateral));
    if (record.cluster) return record.radial;
    return saturate(Math.abs(this._lateralNorm(record, p)));
  }

  /** The middle of a zone, or of the group at the far end. */
  private _anchor(p: GrowthParams, out: THREE.Vector3): THREE.Vector3 {
    if (p.centre) return out.copy(p.centre);
    return out.copy(p.origin ?? _zero).addScaledVector(p.direction ?? _forward, p.length ?? 0);
  }

  private _position(record: GrowthRecord, p: GrowthParams, out: THREE.Vector3): THREE.Vector3 {
    const layout = p.layout ?? GrowthLayout.LINE;
    const side = p.side ?? _right;

    if (layout === GrowthLayout.ZONE) {
      const outer = p.radius ?? 4;
      const inner = Math.min(outer, p.innerRadius ?? 0);
      const angle = (record.angle + record.scatter * ((p.angleJitter ?? 0) / TAU)) * TAU;
      let r;
      if (record.cluster) {
        // The core group stands inside the ring, never on it.
        r = inner * record.radial;
      } else {
        r = lerp(inner, outer, Math.pow(saturate(record.radial), p.radialCurve ?? 1));
        r += record.lateral * (p.radialJitter ?? 0);
      }
      this._anchor(p, out);
      out.x += Math.cos(angle) * r;
      out.z += Math.sin(angle) * r;
      return out;
    }

    if (record.cluster) {
      const authored = p.clusterRadius ?? -1;
      const reach = (authored >= 0 ? authored : this._halfWidth(1, p) * 1.25) * record.radial;
      const angle = record.angle * TAU;
      this._anchor(p, out);
      out.x += Math.cos(angle) * reach;
      out.z += Math.sin(angle) * reach;
      return out;
    }

    const t = this._curveT(record, p);
    out.copy(p.origin ?? _zero).addScaledVector(p.direction ?? _forward, t * (p.length ?? 0));
    return out.addScaledVector(side, this._lateralNorm(record, p) * this._halfWidth(t, p));
  }

  /** An instance's full height in metres. */
  private _height(record: GrowthRecord, p: GrowthParams): number {
    const t = this._curveT(record, p);
    const jitter = p.randomness ?? 1;

    let h = lerp(p.heightNear ?? 0.5, p.height ?? 3, Math.pow(saturate(t), p.heightCurve ?? 1));

    // The swell at the far end.
    const peak = p.peak ?? 1;
    if (peak !== 1) h *= 1 + (peak - 1) * smoothstep(1 - (p.peakWidth ?? 0.25), 1, t);

    // A domed silhouette: the flanks are shorter than the spine.
    const crown = saturate(p.crown ?? 0);
    if (crown > 0) h *= lerp(1, 1 - crown, Math.pow(this._edgeNorm(record, p), p.crownPower ?? 1.4));

    h *= 1 + record.heightRoll * (p.heightJitter ?? 0) * jitter;
    if (record.rubbleRoll < (p.rubble ?? 0)) h *= p.rubbleScale ?? 0.3;

    return Math.max(p.minHeight ?? 0.02, h);
  }

  /** An instance's base radius in metres. */
  private _radius(record: GrowthRecord, p: GrowthParams): number {
    const t = this._curveT(record, p);
    const near = p.radiusNear ?? 0.3;
    const far = (p.radius2 ?? -1) >= 0 ? (p.radius2 as number) : near;
    const jitter = 1 + record.radiusRoll * (p.radiusJitter ?? 0) * (p.randomness ?? 1);
    const grow = lerp(near, far, Math.pow(saturate(t), p.radiusCurve ?? 0.6));
    const spread = record.rubbleRoll < (p.rubble ?? 0) ? (p.rubbleSpread ?? 1.25) : 1;
    return Math.max(p.minRadius ?? 0.01, grow * jitter * spread);
  }

  /** How far out of the ground: 0 to 1 with a springy overshoot past 1; negative while buried. */
  private _emergence(record: GrowthRecord, now: number, p: GrowthParams): number {
    if (record.eruptTime < 0) return -1;
    const elapsed = now - record.eruptTime;
    if (elapsed < 0) return -1;

    const riseTime = Math.max(0.02, p.riseTime ?? 0.18);
    const rise = Easing.outQuint(saturate(elapsed / riseTime));
    if (elapsed <= riseTime) return rise;

    // The punch carries past full height and settles back.
    const after = elapsed - riseTime;
    const spring = Math.sin(after * (p.springRate ?? 14)) * Math.exp(-after / Math.max(0.05, p.settle ?? 0.5));
    return 1 + (p.riseOvershoot ?? 0.25) * spring;
  }

  /* --- Reading back, for spells that thread things between instances --- */

  /** Where instance `index` stands at these params, in the spell's space. */
  positionOf(index: number, p: GrowthParams, out: THREE.Vector3): THREE.Vector3 {
    return this._position(this.records[index], p, out);
  }

  /** Metres. */
  heightOf(index: number, p: GrowthParams): number {
    return this._height(this.records[index], p);
  }

  /** Metres. */
  radiusOf(index: number, p: GrowthParams): number {
    return this._radius(this.records[index], p);
  }

  /** 0..1 (and a little past) out of the ground, or negative while buried. */
  emergenceOf(index: number, now: number, p: GrowthParams): number {
    return this._emergence(this.records[index], now, p);
  }

  /** Where instance `index`'s tip is, leaving its lean out. */
  tipOf(index: number, p: GrowthParams, out: THREE.Vector3): THREE.Vector3 {
    this._position(this.records[index], p, out);
    out.y += this._height(this.records[index], p);
    return out;
  }

  /* --- The frame --- */

  /** Places every instance from the params. `now`: the spell's age; `retract`: 0..1, the whole
   * field withdrawing into the floor. */
  update(now: number, p: GrowthParams, retract = 0): void {
    const variants = this.variants;
    const used = this._used;
    used.fill(0);

    const emergeMode = p.emerge ?? GrowthEmerge.PUSH;
    const birthFade = Math.max(0.02, p.birthFade ?? 0.18);
    const jitter = p.randomness ?? 1;
    const layout = p.layout ?? GrowthLayout.LINE;
    const direction = p.direction ?? _forward;
    const side = p.side ?? _right;
    const sink = retract > 0 ? Easing.inCubic(saturate(retract)) : 0;

    for (let i = 0; i < this._count; i++) {
      const record = this.records[i];
      const variant = i % variants;
      const slot = (i / variants) | 0;
      const at = slot * 4;
      const { place, turn, size } = this.instances[variant];
      const emerge = this._emergence(record, now, p);

      if (emerge < 0) {
        // Still buried: parked out of view.
        place.array[at] = 0;
        place.array[at + 1] = -999;
        place.array[at + 2] = 0;
        turn.array[at] = 0;
        turn.array[at + 1] = 0;
        turn.array[at + 2] = 0;
        turn.array[at + 3] = 1;
        size.array[at] = 0.0001;
        size.array[at + 1] = 0.0001;
        size.array[at + 2] = 0;
        used[variant] = Math.max(used[variant], slot + 1);
        continue;
      }

      const height = this._height(record, p);
      const radius = this._radius(record, p);

      // The moment it breaks the surface.
      if (!record.breached && emerge > (p.breachAt ?? 0.25)) {
        record.breached = true;
        if (this.onBreach) {
          this._position(record, p, _breachPos);
          this.onBreach(i, _breachPos, radius, height);
        }
      }

      // The lean: away from the caster, and outward across the band.
      const outward = layout === GrowthLayout.ZONE || record.cluster ? record.radial : this._lateralNorm(record, p);

      if (layout === GrowthLayout.ZONE) {
        // Outward is away from the centre here, not sideways.
        const angle = record.angle * TAU;
        _lean
          .set(Math.cos(angle), 0, Math.sin(angle))
          .multiplyScalar((p.leanOutward ?? 0.85) * record.radial)
          .addScaledVector(direction, p.leanForward ?? 0);
      } else {
        _lean
          .copy(direction)
          .multiplyScalar(p.leanForward ?? 0.75)
          .addScaledVector(side, outward * (p.leanOutward ?? 0.85));
      }
      if (_lean.lengthSq() < 1e-6) _lean.copy(direction);
      _lean.normalize();

      const t = this._curveT(record, p);
      const leanRamp = p.leanRamp ?? 0.65;
      const leanAngle = (p.lean ?? 0) * lerp(1 - leanRamp, 1, t) * (1 + record.leanRoll * (p.leanJitter ?? 0) * jitter);

      // Turning about (up × lean) tips the instance's own +Y toward `lean`.
      _axis.crossVectors(_up, _lean);
      if (_axis.lengthSq() < 1e-8) _axis.set(1, 0, 0);
      _axis.normalize();
      _tilt.setFromAxisAngle(_axis, leanAngle);

      const tilt = p.tilt ?? 0;
      if (tilt !== 0) {
        // A second tip on a random bearing, so a field never looks combed.
        const bearing = record.tiltBearing * TAU;
        _axis.set(Math.cos(bearing), 0, Math.sin(bearing));
        _spin.setFromAxisAngle(_axis, tilt * record.tiltRoll * jitter);
        _tilt.multiply(_spin);
      }

      _spin.setFromAxisAngle(_up, record.yaw * TAU * (p.twist ?? 1));
      _tilt.multiply(_spin);

      // Slid up out of the floor, or grown where it stands.
      const settled = Math.min(1, emerge);
      this._position(record, p, _position);
      _position.y += (p.baseHeight ?? 0) * (1 + record.baseRoll * (p.baseJitter ?? 0) * jitter);

      let scale = lerp(p.birthScale ?? 0.86, 1, settled);
      if (emergeMode === GrowthEmerge.PUSH) {
        _position.y += (emerge - 1) * height * (p.emergeSink ?? 0.85);
      } else {
        scale *= Math.max(0.0001, emerge);
      }

      if (sink > 0) _position.y -= sink * (height + radius + (p.sinkDepth ?? 0.4));

      place.array[at] = _position.x;
      place.array[at + 1] = _position.y;
      place.array[at + 2] = _position.z;
      turn.array[at] = _tilt.x;
      turn.array[at + 1] = _tilt.y;
      turn.array[at + 2] = _tilt.z;
      turn.array[at + 3] = _tilt.w;
      size.array[at] = radius * scale;
      size.array[at + 1] = height * scale;
      size.array[at + 2] = saturate(1 - (now - record.eruptTime) / birthFade);
      used[variant] = Math.max(used[variant], slot + 1);
    }

    for (let v = 0; v < variants; v++) {
      (this.meshes[v].geometry as THREE.InstancedBufferGeometry).instanceCount = used[v];
      this.meshes[v].visible = used[v] > 0;
      this.instances[v].place.needsUpdate = true;
      this.instances[v].turn.needsUpdate = true;
      this.instances[v].size.needsUpdate = true;
      this.shapes[v].floor.value = frame.castFloor;
    }
  }

  /* --- For a spell that places its instances itself (the reference's subclass that overrides
   * `update`): `parkInstance` or `placeInstance` for every planted instance, then `commitPlaced`.
   * A placed instance has a size on each axis: its shader reads the third from `b.w`, and places
   * a vertex with `a.xyz + grow_turn(q, l.xyz * vec3(b.x, b.y, b.w))`. --- */

  /** Instance `index` is still buried: out of view. */
  parkInstance(index: number): void {
    const { place, turn, size } = this.instances[index % this.variants];
    const at = ((index / this.variants) | 0) * 4;
    place.array[at] = 0;
    place.array[at + 1] = -999;
    place.array[at + 2] = 0;
    turn.array[at] = 0;
    turn.array[at + 1] = 0;
    turn.array[at + 2] = 0;
    turn.array[at + 3] = 1;
    size.array[at] = 0.0001;
    size.array[at + 1] = 0.0001;
    size.array[at + 2] = 0;
    size.array[at + 3] = 0.0001;
  }

  /** Instance `index` as the spell placed it: the unit shape scaled, turned, moved. */
  placeInstance(index: number, position: THREE.Vector3, turn: THREE.Quaternion, scale: THREE.Vector3, birth: number): void {
    const instances = this.instances[index % this.variants];
    const at = ((index / this.variants) | 0) * 4;
    instances.place.array[at] = position.x;
    instances.place.array[at + 1] = position.y;
    instances.place.array[at + 2] = position.z;
    instances.turn.array[at] = turn.x;
    instances.turn.array[at + 1] = turn.y;
    instances.turn.array[at + 2] = turn.z;
    instances.turn.array[at + 3] = turn.w;
    instances.size.array[at] = scale.x;
    instances.size.array[at + 1] = scale.y;
    instances.size.array[at + 2] = birth;
    instances.size.array[at + 3] = scale.z;
  }

  /** Draws what was parked and placed this frame. */
  commitPlaced(): void {
    for (let v = 0; v < this.variants; v++) {
      const used = Math.ceil(Math.max(0, this._count - v) / this.variants);
      (this.meshes[v].geometry as THREE.InstancedBufferGeometry).instanceCount = used;
      this.meshes[v].visible = used > 0;
      this.instances[v].place.needsUpdate = true;
      this.instances[v].turn.needsUpdate = true;
      this.instances[v].size.needsUpdate = true;
      this.shapes[v].floor.value = frame.castFloor;
    }
  }

  /** Geometry, meshes and the material's shapes. */
  dispose(): void {
    for (const shape of this.shapes) {
      shape.mesh.geometry.dispose();
      shape.material.dispose();
      shape.mesh.parent?.remove(shape.mesh);
    }
    this.meshes.length = 0;
    this.shapes.length = 0;
    this.onBreach = null;
  }
}
