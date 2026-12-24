// Debris (the reference's vfx/ShatterField.js): a fixed pool of fragments thrown in bursts, each
// flying a closed-form arc (gravity and drag), tumbling, shrinking and coming to rest on the
// floor. A burst keeps only dice and the moment it happened: every metre and second is read from
// the params given to `update()`, so a fragment in the air follows its settings, and a clock
// that runs backwards flies the debris back to where it broke off.
//
//   // In createShaders(): the fragment shapes (unit size, centred on their own origin), by variant.
//   this.shards = new ShatterField(this, { geometry: createRubbleGeometry, capacity: 128 });
//   // In onSpawn() and onDestroy():
//   this.shards.clear();
//   // On a break: 12 fragments from 60% of the way down the line, a little left of it.
//   this.shards.burst(this.age, 12, 0.6, -0.3);
//   // Each frame: the look, then the flight (`p` from shatterParams(), filled from settings).
//   this.shards.sync({ colorA: getColor(c.colorShardA), opacity: c.shardOpacity });
//   const live = this.shards.update(this.age, p);
//   // Where fragment 3 is now (for a trail or a light).
//   this.shards.positionOf(3, this.age, p, out);
//
// `now` is any clock of the spell's (its age, or a bent one). A fragment whose age is negative
// isn't drawn (it hasn't broken off yet); one that outlives `lifetime` is retired for good.
//
// The fragments are one mesh whose vertices are placed each frame. A field made with
// `scene: true` shows the scene behind each fragment (`sceneMix`, `refract`, `saturation`,
// `colorScene`); without it the fragments are solid. A spell's own material goes in as `shape`:
// its shader has no `@vertex` and reads a fragment's life from `uv.x` and its seed from `uv.y`.

import * as THREE from "three/webgpu";
import type { Ability } from "../ability";
import { saturate } from "../math";
import { rand } from "../random";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import shatterWesl from "./shatter_field.wesl?raw";

/** Where fragments start. */
export const ShatterLayout = {
  /** Along the cast line: `along` of the way down it, `lateral` of `width` to the side. */
  LINE: 0,
  /** Inside a disc of `radius` about `centre`. */
  ZONE: 1,
} as const;

/** The flight, read fresh by every `update()`. */
export interface ShatterParams {
  layout: number;
  /** The start of the line, on the floor (the origin of cast space if null). */
  origin: THREE.Vector3 | null;
  /** Down the line, flat, length 1: also the way fragments are thrown (+z if null). */
  direction: THREE.Vector3 | null;
  /** Across the line, length 1 (+x if null). */
  side: THREE.Vector3 | null;
  /** Metres down the line. */
  length: number;
  /** The middle of a zone: the far end of the line if null. */
  centre: THREE.Vector3 | null;
  /** Metres: the zone the fragments start inside. */
  radius: number;
  /** Metres: the half-width of the line that a burst's `lateral` is a fraction of. */
  width: number;
  /** Metres of scatter about a fragment's starting point, and metres that point is above the floor. */
  spawnRadius: number;
  spawnHeight: number;
  /** Metres a second, and the fraction it varies by. */
  speed: number;
  speedJitter: number;
  /** 0 throws every fragment along `direction`, 1 any way at all. */
  spread: number;
  /** How much straight up is folded into the throw. */
  upBias: number;
  /** Metres a second: the velocity of whatever broke, and how much of it the fragments keep. */
  inherit: THREE.Vector3 | null;
  inheritScale: number;
  /** Metres a second squared (negative falls), and drag a second (0 is a plain ballistic arc). */
  gravity: number;
  drag: number;
  /** Metres (the fragment shapes are unit size), and the fraction it varies by. */
  size: number;
  sizeJitter: number;
  /** The share of its size a fragment has lost by the end of its life, and how late that bites. */
  shrink: number;
  shrinkPower: number;
  /** Radians a second of tumble, and the fraction it varies by. */
  spin: number;
  spinJitter: number;
  /** Seconds a fragment lasts. */
  lifetime: number;
  /** Metres: fragments never sink below this plus part of their own size. */
  floor: number;
  /** The share of its tumble a fragment keeps once it's on the floor. */
  floorSpin: number;
  /** Scales every jitter above (`settings.global.randomness`). */
  randomness: number;
}

/** Every param with its default. */
export function shatterParams(): ShatterParams {
  return {
    layout: ShatterLayout.LINE,
    origin: null,
    direction: null,
    side: null,
    length: 10,
    centre: null,
    radius: 4,
    width: 1,

    spawnRadius: 0.5,
    spawnHeight: 0.4,

    speed: 6,
    speedJitter: 0.6,
    spread: 0.45,
    upBias: 0.5,
    inherit: null,
    inheritScale: 1,

    gravity: -18,
    drag: 0.8,

    size: 0.28,
    sizeJitter: 0.55,
    shrink: 0.7,
    shrinkPower: 1.6,
    spin: 9,
    spinJitter: 0.8,

    lifetime: 1.4,

    floor: 0.0,
    floorSpin: 0.25,

    randomness: 1,
  };
}

export interface ShatterOptions {
  /** Makes each fragment shape: a body inside a unit sphere, centred on its own origin (the
   * tumble turns it about that point). */
  geometry: (variant: number) => THREE.BufferGeometry;
  /** Different fragment shapes: fragment `i` has shape `i % variants`. Default 2. */
  variants?: number;
  /** The most fragments alive at once (a burst past it replaces the oldest). Default 192. */
  capacity?: number;
  /** A material of the spell's own, in place of the built-in one: given the field's geometry,
   * the options of a shape whose shader has no `@vertex`. `sync()` then does nothing. */
  shape?: (geometry: THREE.BufferGeometry) => ShapeOptions;
  /** Added light, for glowing debris. */
  additive?: boolean;
  /** Fragments hide what's behind them from later transparent things. Default true (not for
   * `additive` or `scene` fields). */
  depthWrite?: boolean;
  /** Shows the scene behind each fragment, bent along its surface (the reference's
   * `setSceneTexture`). Not with `additive`. */
  scene?: boolean;
  renderOrder?: number;
  castShadow?: boolean;
  receiveShadow?: boolean;
  name?: string;
}

/** The fragments' look. A colour left out stays as it was. */
export interface ShatterLook {
  /** A fresh fragment, and one at the end of its life. */
  colorA?: THREE.Color;
  colorB?: THREE.Color;
  /** The glowing rim. */
  colorEdge?: THREE.Color;
  /** Tints the scene seen through a fragment. */
  colorScene?: THREE.Color;
  opacity?: number;
  glow?: number;
  rim?: number;
  rimPower?: number;
  /** 0 flat colour, 1 fully lit by the sun; and the light its shadowed side keeps. */
  shade?: number;
  ambient?: number;
  /** The share of its life after which a fragment fades out. */
  fadeStart?: number;
  /** Metres of soft fade where a fragment meets the scene (0: none). */
  soft?: number;
  /** How much of a fragment is the scene behind it, how far that's bent (in screens), and how
   * much of its colour it keeps. */
  sceneMix?: number;
  refract?: number;
  saturation?: number;
}

/** One fragment: dice and the moment it was thrown. */
export interface ShatterRecord {
  /** When it was thrown (on the clock given to `burst()`), or -1 for none. */
  born: number;
  /** 0..1 down the cast line it came off, and -1..1 across it. */
  along: number;
  lateral: number;
  /** 0..1 of a turn, and 0..1 of the radius: where in a zone. */
  angle: number;
  radial: number;
  /** Scatter about its starting point, the way it's thrown and the axis it tumbles about: each
   * a point on the unit sphere. */
  offX: number;
  offY: number;
  offZ: number;
  dirX: number;
  dirY: number;
  dirZ: number;
  axisX: number;
  axisY: number;
  axisZ: number;
  /** -1..1 each. */
  speedRoll: number;
  sizeRoll: number;
  spinRoll: number;
  /** 0..10. */
  seed: number;
}

const _v = new THREE.Vector3();
const _rand = new THREE.Vector3();
const _axis = new THREE.Vector3();
const _position = new THREE.Vector3();
const _spin = new THREE.Quaternion();
const _turned = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _zero = new THREE.Vector3();
const _forward = new THREE.Vector3(0, 0, 1);
const _right = new THREE.Vector3(1, 0, 0);

/** One fragment shape, as the field keeps it. */
interface Body {
  positions: Float32Array;
  normals: Float32Array;
  indices: ArrayLike<number>;
  vertices: number;
}

function bodyOf(geometry: THREE.BufferGeometry): Body {
  if (!geometry.getAttribute("normal")) geometry.computeVertexNormals();
  const position = geometry.getAttribute("position");
  const normal = geometry.getAttribute("normal");
  const vertices = position.count;
  const positions = new Float32Array(vertices * 3);
  const normals = new Float32Array(vertices * 3);
  for (let i = 0; i < vertices; i++) {
    positions[i * 3] = position.getX(i);
    positions[i * 3 + 1] = position.getY(i);
    positions[i * 3 + 2] = position.getZ(i);
    normals[i * 3] = normal.getX(i);
    normals[i * 3 + 1] = normal.getY(i);
    normals[i * 3 + 2] = normal.getZ(i);
  }
  const index = geometry.getIndex();
  const indices = index ? Array.from(index.array) : Array.from({ length: vertices }, (_, i) => i);
  return { positions, normals, indices, vertices };
}

/**
 * A pool of debris a spell owns: made in `createShaders()`, thrown by `burst()`, flown by
 * `update()` every frame, emptied by `clear()` in `onSpawn()` and `onDestroy()`.
 */
export class ShatterField {
  readonly variants: number;
  readonly capacity: number;
  /** The fragments, by index. */
  readonly records: ShatterRecord[] = [];
  readonly shape: Shape;
  readonly mesh: THREE.Mesh;
  /** The built-in material's numbers (null with a material of the spell's own). */
  readonly uniforms: Shape["u"] | null;

  private readonly bodies: Body[] = [];
  /** Where each fragment's vertices start in the mesh. */
  private readonly starts: Int32Array;
  /** Fragments whose vertices are already out of sight. */
  private readonly parked: Uint8Array;
  private readonly positions: THREE.BufferAttribute;
  private readonly normals: THREE.BufferAttribute;
  private readonly uvs: THREE.BufferAttribute;
  private cursor = 0;
  private live = 0;

  constructor(ability: Ability, options: ShatterOptions) {
    const { geometry, variants = 2, capacity = 192, additive = false, depthWrite = true, scene = false, renderOrder = 6, castShadow = false, receiveShadow = false } = options;
    if (typeof geometry !== "function") throw new Error("ShatterField: options.geometry must be a factory");

    this.variants = Math.max(1, Math.round(variants));
    this.capacity = Math.max(1, Math.round(capacity));

    for (let v = 0; v < this.variants; v++) {
      const made = geometry(v);
      this.bodies.push(bodyOf(made));
      made.dispose();
    }

    // One mesh holding every fragment, each with its variant's triangles.
    this.starts = new Int32Array(this.capacity);
    this.parked = new Uint8Array(this.capacity);
    let vertices = 0;
    const indices: number[] = [];
    for (let i = 0; i < this.capacity; i++) {
      const body = this.bodies[i % this.variants];
      this.starts[i] = vertices;
      for (let j = 0; j < body.indices.length; j++) indices.push(vertices + body.indices[j]);
      vertices += body.vertices;
    }
    this.positions = new THREE.BufferAttribute(new Float32Array(vertices * 3), 3);
    this.normals = new THREE.BufferAttribute(new Float32Array(vertices * 3), 3);
    this.uvs = new THREE.BufferAttribute(new Float32Array(vertices * 2), 2);
    this.positions.setUsage(THREE.DynamicDrawUsage);
    this.normals.setUsage(THREE.DynamicDrawUsage);
    this.uvs.setUsage(THREE.DynamicDrawUsage);
    const merged = new THREE.BufferGeometry();
    merged.setAttribute("position", this.positions);
    merged.setAttribute("normal", this.normals);
    merged.setAttribute("uv", this.uvs);
    merged.setIndex(indices);

    if (options.shape) {
      this.shape = ability.shape(options.shape(merged));
      this.uniforms = null;
    } else {
      this.shape = ability.shape({
        name: options.name ?? "ShatterField",
        source: shatterWesl,
        geometry: merged,
        blend: scene ? "refract" : additive ? "add" : "blend",
        readsDepth: true,
        doubleSided: true,
        depthWrite,
        // A field that reads the scene is its own shader.
        replace: scene
          ? [
              ["return vec3<f32>(0.0); // SHATTER_SCENE", "return scene_color(uv);"],
              ["const SHATTER_SCENE: bool = false;", "const SHATTER_SCENE: bool = true;"],
            ]
          : [],
        uniforms: {
          uColorA: new THREE.Color(1, 1, 1), uColorB: new THREE.Color(0.4, 0.6, 0.8), uColorEdge: new THREE.Color(1, 1, 1), uColorScene: new THREE.Color(1, 1, 1),
          uOpacity: 1, uGlow: 1, uRim: 0.8, uRimPower: 2.4, uShade: 1, uAmbient: 0.35, uFadeStart: 0.6, uSoft: 0,
          uSceneMix: 0.75, uRefract: 0.05, uSaturation: 0.3,
          uGlobalGlow: 1, uShaderIntensity: 1,
          // 0: ordinary transparency, 1: added light, 2: premultiplied.
          uBlend: scene ? 2 : additive ? 1 : 0,
        },
      });
      this.uniforms = this.shape.u;
    }
    this.mesh = this.shape.mesh;
    this.mesh.castShadow = castShadow;
    this.mesh.receiveShadow = receiveShadow;
    this.mesh.renderOrder = renderOrder;
    this.mesh.visible = false;

    for (let i = 0; i < this.capacity; i++) {
      this.records.push({
        born: -1, along: 1, lateral: 0, angle: 0, radial: 0,
        offX: 0, offY: 0, offZ: 0, dirX: 0, dirY: 1, dirZ: 0, axisX: 0, axisY: 1, axisZ: 0,
        speedRoll: 0, sizeRoll: 0, spinRoll: 0, seed: 0,
      });
      this.park(i);
    }
  }

  /** Live fragments as of the last `update()`: for the spell's `instanceCount`. */
  get count(): number {
    return this.live;
  }

  /** Draw calls while anything is in the air. */
  get drawCalls(): number {
    return 1;
  }

  /** The look, from the spell's settings. Anything left out takes its default. */
  sync(look: ShatterLook): void {
    const u = this.uniforms;
    if (!u) return;

    if (look.colorA) u.uColorA.value.copy(look.colorA);
    if (look.colorB) u.uColorB.value.copy(look.colorB);
    if (look.colorEdge) u.uColorEdge.value.copy(look.colorEdge);
    if (look.colorScene) u.uColorScene.value.copy(look.colorScene);

    u.uOpacity.value = look.opacity ?? 1;
    u.uGlow.value = look.glow ?? 1;
    u.uRim.value = look.rim ?? 0.8;
    u.uRimPower.value = look.rimPower ?? 2.4;
    u.uShade.value = look.shade ?? 1;
    u.uAmbient.value = look.ambient ?? 0.35;
    u.uFadeStart.value = look.fadeStart ?? 0.6;
    u.uSoft.value = look.soft ?? 0;
    u.uSceneMix.value = look.sceneMix ?? 0.75;
    u.uRefract.value = look.refract ?? 0.05;
    u.uSaturation.value = look.saturation ?? 0.3;
  }

  /**
   * Throws `count` fragments at `now` (the clock `update()` is given): the only place dice are
   * rolled. `along` is 0..1 down the cast line (or the share of a zone's radius) the break
   * happened at, `lateral` -1..1 across the line. Past the capacity the oldest are replaced.
   * Returns how many were thrown.
   */
  burst(now: number, count: number, along = 1, lateral = 0): number {
    const wanted = Math.max(0, Math.round(count));
    let thrown = 0;

    for (let n = 0; n < wanted; n++) {
      const index = this.cursor;
      this.cursor = (this.cursor + 1) % this.capacity;

      const record = this.records[index];
      record.born = now;
      record.along = saturate(along);
      record.lateral = lateral;
      record.angle = rand();
      record.radial = Math.sqrt(rand());
      record.seed = rand() * 10;
      record.speedRoll = rand() * 2 - 1;
      record.sizeRoll = rand() * 2 - 1;
      record.spinRoll = rand() * 2 - 1;

      randomUnit(_rand);
      record.offX = _rand.x;
      record.offY = _rand.y;
      record.offZ = _rand.z;

      randomUnit(_rand);
      record.dirX = _rand.x;
      record.dirY = _rand.y;
      record.dirZ = _rand.z;

      randomUnit(_rand);
      record.axisX = _rand.x;
      record.axisY = _rand.y;
      record.axisZ = _rand.z;

      thrown++;
    }

    return thrown;
  }

  /** Removes every fragment. */
  clear(): void {
    for (let i = 0; i < this.capacity; i++) this.records[i].born = -1;
    this.live = 0;
    this.cursor = 0;
    this.mesh.visible = false;
  }

  /** Where a fragment was thrown from. Writes `out`. */
  private anchorOf(record: ShatterRecord, p: Partial<ShatterParams>, out: THREE.Vector3): THREE.Vector3 {
    const layout = p.layout ?? ShatterLayout.LINE;
    const origin = p.origin ?? _zero;
    const direction = p.direction ?? _forward;
    const side = p.side ?? _right;

    if (layout === ShatterLayout.ZONE) {
      const centre = p.centre;
      if (centre) out.copy(centre);
      else out.copy(origin).addScaledVector(direction, p.length ?? 0);
      const angle = record.angle * Math.PI * 2;
      const r = (p.radius ?? 0) * record.radial * saturate(record.along);
      out.x += Math.cos(angle) * r;
      out.z += Math.sin(angle) * r;
    } else {
      out.copy(origin).addScaledVector(direction, record.along * (p.length ?? 0));
      out.addScaledVector(side, record.lateral * (p.width ?? 0));
    }

    out.y += p.spawnHeight ?? 0;
    const scatter = p.spawnRadius ?? 0;
    out.x += record.offX * scatter;
    out.y += record.offY * scatter;
    out.z += record.offZ * scatter;
    return out;
  }

  /** A fragment's velocity as it's thrown, metres a second. Writes `out`. */
  private velocityOf(record: ShatterRecord, p: Partial<ShatterParams>, out: THREE.Vector3): THREE.Vector3 {
    const jitter = p.randomness ?? 1;
    const spread = saturate(p.spread ?? 0.45);

    _rand.set(record.dirX, record.dirY, record.dirZ);
    out.copy(p.direction ?? _forward);
    out.addScaledVector(_up, p.upBias ?? 0);
    if (out.lengthSq() < 1e-8) out.copy(_up);
    out.normalize().lerp(_rand, spread);
    if (out.lengthSq() < 1e-8) out.copy(_rand);
    out.normalize();

    const speed = (p.speed ?? 0) * (1 + record.speedRoll * (p.speedJitter ?? 0) * jitter);
    out.multiplyScalar(speed);
    if (p.inherit) out.addScaledVector(p.inherit, p.inheritScale ?? 1);
    return out;
  }

  /** Where a fragment is `t` seconds after it was thrown: the exact arc under gravity and drag. */
  private flight(record: ShatterRecord, p: Partial<ShatterParams>, t: number, out: THREE.Vector3): THREE.Vector3 {
    this.anchorOf(record, p, out);
    this.velocityOf(record, p, _v);

    const g = p.gravity ?? 0;
    const k = p.drag ?? 0;

    if (k > 1e-3) {
      const e = Math.exp(-k * t);
      const decay = (1 - e) / k;
      // The fall speed drag settles at, metres a second.
      const terminal = g / k;
      out.x += _v.x * decay;
      out.z += _v.z * decay;
      out.y += (_v.y - terminal) * decay + terminal * t;
    } else {
      out.x += _v.x * t;
      out.z += _v.z * t;
      out.y += _v.y * t + 0.5 * g * t * t;
    }
    return out;
  }

  /** Where fragment `index` is at `now`, in cast space (for trails and lights). A fragment that
   * isn't there is far under the floor. */
  positionOf(index: number, now: number, p: Partial<ShatterParams>, out: THREE.Vector3): THREE.Vector3 {
    const record = this.records[index];
    if (record.born < 0) return out.set(0, -999, 0);
    return this.flight(record, p, Math.max(0, now - record.born), out);
  }

  /** Puts a fragment's vertices out of sight. */
  private park(i: number): void {
    if (this.parked[i]) return;
    this.parked[i] = 1;
    const body = this.bodies[i % this.variants];
    const positions = this.positions.array as Float32Array;
    const uvs = this.uvs.array as Float32Array;
    const start = this.starts[i];
    for (let j = 0; j < body.vertices; j++) {
      const at = (start + j) * 3;
      positions[at] = 0;
      positions[at + 1] = -999;
      positions[at + 2] = 0;
      uvs[(start + j) * 2] = 1;
    }
  }

  /** Flies every fragment again from `p` and redraws them. Returns how many are live. */
  update(now: number, p: Partial<ShatterParams>): number {
    const lifetime = Math.max(0.02, p.lifetime ?? 1.4);
    const jitter = p.randomness ?? 1;
    const floor = p.floor ?? 0;
    const shrink = saturate(p.shrink ?? 0);
    const shrinkPower = p.shrinkPower ?? 1.6;
    const positions = this.positions.array as Float32Array;
    const normals = this.normals.array as Float32Array;
    const uvs = this.uvs.array as Float32Array;
    let live = 0;

    for (let i = 0; i < this.capacity; i++) {
      const record = this.records[i];
      const age = record.born < 0 ? -1 : now - record.born;
      const life = age / lifetime;

      if (age < 0 || life >= 1) {
        // Gone for good, or not thrown yet.
        if (record.born >= 0 && life >= 1) record.born = -1;
        this.park(i);
        continue;
      }

      // Its size, before the flight: the floor needs it.
      const size = Math.max(0.001, (p.size ?? 0.25) * (1 + record.sizeRoll * (p.sizeJitter ?? 0) * jitter)) * (1 - shrink * Math.pow(life, shrinkPower));

      this.flight(record, p, age, _position);

      const rest = floor + size * 0.35;
      let grounded = false;
      if (_position.y < rest) {
        _position.y = rest;
        grounded = true;
      }

      // A fragment on the floor keeps `floorSpin` of its tumble rather than stopping dead.
      const rate = (p.spin ?? 0) * (1 + record.spinRoll * (p.spinJitter ?? 0) * jitter) * (grounded ? saturate(p.floorSpin ?? 0.25) : 1);
      _axis.set(record.axisX, record.axisY, record.axisZ);
      if (_axis.lengthSq() < 1e-8) _axis.copy(_up);
      _axis.normalize();
      _spin.setFromAxisAngle(_axis, rate * age);

      const body = this.bodies[i % this.variants];
      const start = this.starts[i];
      for (let j = 0; j < body.vertices; j++) {
        const from = j * 3;
        const at = (start + j) * 3;
        _turned.set(body.positions[from] * size, body.positions[from + 1] * size, body.positions[from + 2] * size).applyQuaternion(_spin);
        positions[at] = _position.x + _turned.x;
        positions[at + 1] = _position.y + _turned.y;
        positions[at + 2] = _position.z + _turned.z;
        _turned.set(body.normals[from], body.normals[from + 1], body.normals[from + 2]).applyQuaternion(_spin);
        normals[at] = _turned.x;
        normals[at + 1] = _turned.y;
        normals[at + 2] = _turned.z;
        uvs[(start + j) * 2] = life;
        uvs[(start + j) * 2 + 1] = record.seed;
      }
      this.parked[i] = 0;
      live++;
    }

    this.positions.needsUpdate = true;
    this.normals.needsUpdate = true;
    this.uvs.needsUpdate = true;
    this.mesh.visible = live > 0;
    if (this.uniforms) {
      this.uniforms.uGlobalGlow.value = settings.global.glow;
      this.uniforms.uShaderIntensity.value = settings.global.shaderIntensity;
    }

    this.live = live;
    return live;
  }

  dispose(): void {
    this.mesh.parent?.remove(this.mesh);
    this.mesh.geometry.dispose();
    this.shape.material.dispose();
  }
}

/** A point on the unit sphere, evenly spread. Writes `out`. */
function randomUnit(out: THREE.Vector3): THREE.Vector3 {
  const z = rand() * 2 - 1;
  const angle = rand() * Math.PI * 2;
  const r = Math.sqrt(Math.max(0, 1 - z * z));
  return out.set(Math.cos(angle) * r, z, Math.sin(angle) * r);
}
