// Thrown and falling bodies (the reference's vfx/Projectile.js): one to a few hundred rocks,
// needles, stars or blobs, each optionally dragging a ribbon trail. Two draw calls: the bodies
// (one mesh whose vertices are placed each frame) and one instanced strip that carries every trail.
//
// Every mode flies the same curve between two endpoints:
//
//   p(τ) = mix(launch, land, τ^pathCurve)
//        + up   · apex · sin(πτ)^apexCurve
//        + side · weaveSide · (1-τ)^decay · sin(2π·turns·τ + φ)
//        + up   · weaveUp   · (1-τ)^decay · sin(2π·turnsUp·τ + φ + ψ)
//
// The modes differ only in where the endpoints are and which coefficients aren't zero. `roll()`
// keeps unitless dice and nothing else; `update()` is given a timestamp and works every metre
// out again from its params, so a body in the air follows its settings.
//
//   // In createShaders(): the body is a unit shape (+Y arrives first when `align` is 1).
//   this.stars = new Projectile(this, { capacity: 40, geometry: createStarGeometry, trailNodes: 32, renderOrder: 12,
//     shape: (geometry) => ({ name: "Starfall:stars", source: starWesl, geometry, blend: "add", uniforms: { ... } }) });
//   // In onSpawn():
//   this.stars.roll(seed);
//   // Each frame:
//   this.stars.setBasis(this.origin, this.direction, this.side, this.length);
//   this.stars.update(this.age, { mode: FlightMode.FALL, count: 22 });
//   for (let k = 0; k < this.stars.arrivalCount; k++) this.stars.landPoint(this.stars.arrivals[k], out);
//   // In onDestroy():
//   this.stars.reset();
//
// The bodies are drawn with a plain three.js `material`, or with a shader of the spell's own
// (`shape`). That shader has a `@vertex` of its own; each vertex arrives already placed:
// `position` is where it is in cast space (add `floor_height()`), `uv` is the body geometry's, and
//   @location(2): xyz the vertex on the unit body, w the body's seed (0..1);
//   @location(3): xyz its normal in the world, w the body's flight (0 leaving, 1 landing, more
//                 while it lingers);
//   @location(4): x its birth flash (1 fading to 0), y its radius in metres, z its index, w
//                 seconds since it left.

import * as THREE from "three/webgpu";
import type { Ability } from "../ability";
import { getColor } from "../color";
import { lerp, saturate } from "../math";
import { rand } from "../random";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import projectileWesl from "./projectile.wesl?raw";

const TAU = Math.PI * 2;
/** The step in flight used to find a body's heading. */
const EPSILON = 0.004;

/** How a body gets from the hand to the ground: seven ways of choosing two endpoints. */
export const FlightMode = Object.freeze({
  /** Hand to target, flat, with an optional lift. Bolts, needles, darts. */
  LINE: "line",
  /** A lob. Launch, landing and apex are all live metres. */
  ARC: "arc",
  /** On the floor, turned by distance over radius so it never skates. */
  ROLL: "roll",
  /** From one shared vanishing point above and behind the caster. */
  FALL: "fall",
  /** Hand to target with a weave whose size decays to zero on arrival. */
  HOMING: "homing",
  /** As HOMING, with the lateral and vertical weaves at different rates. */
  LISSAJOUS: "lissajous",
  /** A fanned line cast whose bodies leave one after another. */
  VOLLEY: "volley",
});

/** Where a body's launch delay comes from. */
export const Stagger = Object.freeze({
  /** What the flight mode wants: a ripple for VOLLEY, the hash for FALL, none for the rest. */
  AUTO: "auto",
  NONE: "none",
  /** Index order: body 0 first, the last body last. */
  RIPPLE: "ripple",
  /** A hash of the landing point on a lattice, blended with a radial ordering. */
  HASH: "hash",
});

/**
 * An ordering key, 0..1, for a point on the floor: a hash of the lattice cell (`cell` metres) the
 * point is in, so neighbours share a key and a zone fills in patches. `seed` is the cast's, so no
 * two casts fill in the same order.
 */
export function spatialStagger(x: number, z: number, cell: number, seed: number): number {
  const size = Math.max(0.01, cell);
  const cx = Math.floor(x / size);
  const cz = Math.floor(z / size);
  // Two hashes of the same cell folded together: one sine hash alone bands along the diagonal.
  const a = Math.sin(cx * 127.1 + cz * 311.7 + seed * 74.7) * 43758.5453123;
  const b = Math.sin(cx * 269.5 + cz * 183.3 - seed * 41.3) * 24634.6345345;
  const h = (a - Math.floor(a)) * 0.65 + (b - Math.floor(b)) * 0.35;
  return h - Math.floor(h);
}

/** Every key `update()` reads, with its default and its unit. */
export function projectileParams() {
  return {
    /* what is flying */
    mode: FlightMode.ARC as string, // FlightMode.*
    stagger: Stagger.AUTO as string, // Stagger.*
    count: 1, // live bodies, up to the capacity
    radius: 0.35, // body radius, metres
    sizeJitter: 0.25, // the fraction it varies by
    stretch: 1, // scale along the aligned axis (needs `align`)
    align: 0, // 0 tumbles freely, 1 lays +Y along the heading
    spin: 4, // tumble, radians a second
    flash: 0.12, // seconds the birth flash takes to fade

    /* the launch */
    handForward: 0.55, // metres downrange of the caster
    handSide: 0.34, // metres to the caster's side
    handHeight: 1.35, // metres off the floor
    fanWidth: 0.5, // VOLLEY: half the width of the fan the bodies leave in, metres

    /* the landing */
    landHeight: 0.0, // metres off the floor at the target
    spreadSide: 0, // metres either way across the cast line
    spreadForward: 0, // metres either way along it
    landInZone: false, // land on the far disc instead of the line's end
    zoneRadius: 4, // that disc, metres
    zoneBias: 0.5, // 0.5 even, less crowds the rim, more crowds the middle

    /* the curve */
    pathCurve: 1, // easing exponent on launch to land (more than 1 speeds up)
    apex: 1.6, // loft, metres
    apexCurve: 1, // more than 1 flattens the top of the lob
    weaveSide: 0, // lateral weave at launch, metres
    weaveUp: 0, // vertical weave at launch, metres
    weaveTurns: 1.5, // lateral cycles over the flight
    weaveTurnsUp: 2.5, // vertical cycles over the flight
    weavePhase: Math.PI * 0.5, // radians the vertical weave leads by
    weaveDecay: 1.6, // more than 0 pulls the weave to zero exactly at the target

    /* the fall */
    skyBack: 9, // metres behind the caster the vanishing point sits
    skyHeight: 26, // metres above the floor
    skyScatter: 0.4, // metres of spread about it (0: every body leaves the same point)

    /* the clock */
    flightTime: 0.7, // seconds one body is in the air
    speedJitter: 0.15, // the fraction it varies by
    lead: 0, // seconds before the first body leaves
    window: 0.9, // seconds the staggered launches are spread over
    fillBias: -1, // 1 fills outward from the centre, -1 inward from the rim
    fillScatter: 0.55, // 0 radial order only, 1 the hash only
    hashCell: 1.1, // the hash lattice's size, metres
    linger: 0, // seconds a landed body stays on the floor
    sink: 1.2, // body radii it sinks over that time

    /* the rut */
    load: 1, // ROLL: the most the body presses on the floor, 0..1

    /* the trail */
    trailSpan: 0.3, // seconds of flight the tail reaches back over
    trailBurn: 0.22, // seconds the tail takes to catch up after landing
    trailWidth: 0.16, // metres at the head
    trailTaper: 1.4, // more than 1 sharpens the tail to a point
    trailLift: 0, // metres the tail floats above the flown path
    trailOpacity: 1,
    trailGlow: 1.4,
    trailCore: 2.2, // how tightly light crowds the centre line
    trailHeadBias: 0.45, // more than 0 keeps the brightness near the body
    trailNoise: 0.5,
    trailNoiseScale: 1.6, // features a metre
    trailNoiseSpeed: 0.6,
    trailSoftFade: 0.4, // metres of soft fade against the scene
  };
}

export type ProjectileParams = ReturnType<typeof projectileParams>;

const DEFAULT_PARAMS = projectileParams();

export interface ProjectileOptions {
  /** The most bodies. Default 48. */
  capacity?: number;
  /** The body, in unit space. A factory is run again when `shapeKey` changes. */
  geometry: THREE.BufferGeometry | (() => THREE.BufferGeometry);
  /** Names the settings the shape is made from: `syncGeometry()` rebuilds when it changes. */
  shapeKey?: (() => string) | null;
  /** The bodies' material: a plain three.js one (the bodies are then an ordinary lit mesh). */
  material?: THREE.Material;
  /** Or a shader of the spell's own: given the bodies' geometry, the options of its shape (see
   * the notes above for what its `@vertex` reads). */
  shape?: (geometry: THREE.BufferGeometry) => ShapeOptions;
  /** Makes the strip of trails. Default true. */
  trail?: boolean;
  /** Samples along one trail. Default 28. */
  trailNodes?: number;
  /** The trails add light (else ordinary transparency). Default true. */
  trailAdditive?: boolean;
  /** The reference's render layer for the bodies. Unused: every shape here is drawn in one pass. */
  layer?: number;
  renderOrder?: number;
  castShadow?: boolean;
  name?: string;
}

/** One body's rolls: every field is unitless. */
export interface Dice {
  /** 0..1, for anything. */
  seed: number;
  /** 0..1 of a turn: the bearing of the landing point. */
  angle: number;
  /** 0..1: the radius fraction before the bias exponent. */
  radial: number;
  /** -1..1 across the cast line, and along it. */
  lateral: number;
  depth: number;
  /** -1..1: flight time, and radius. */
  speed: number;
  size: number;
  /** 0..1 of a turn: the weave's phase. */
  phase: number;
  /** -1..1: the weave's size and handedness, and the tumble rate. */
  weave: number;
  spin: number;
  /** The tumble axis, length 1. */
  axis: THREE.Vector3;
}

/** The body's unit geometry, as the projectile keeps it. */
interface Body {
  positions: Float32Array;
  normals: Float32Array;
  uvs: Float32Array;
  indices: number[];
  vertices: number;
}

function bodyOf(geometry: THREE.BufferGeometry): Body {
  if (!geometry.getAttribute("normal")) geometry.computeVertexNormals();
  const position = geometry.getAttribute("position");
  const normal = geometry.getAttribute("normal");
  const uv = geometry.getAttribute("uv");
  const vertices = position.count;
  const positions = new Float32Array(vertices * 3);
  const normals = new Float32Array(vertices * 3);
  const uvs = new Float32Array(vertices * 2);
  for (let i = 0; i < vertices; i++) {
    positions[i * 3] = position.getX(i);
    positions[i * 3 + 1] = position.getY(i);
    positions[i * 3 + 2] = position.getZ(i);
    normals[i * 3] = normal.getX(i);
    normals[i * 3 + 1] = normal.getY(i);
    normals[i * 3 + 2] = normal.getZ(i);
    if (uv) {
      uvs[i * 2] = uv.getX(i);
      uvs[i * 2 + 1] = uv.getY(i);
    }
  }
  const index = geometry.getIndex();
  const indices = index ? Array.from(index.array as ArrayLike<number>) : Array.from({ length: vertices }, (_, i) => i);
  return { positions, normals, uvs, indices, vertices };
}

const _point = new THREE.Vector3();
const _heading = new THREE.Vector3();
const _behind = new THREE.Vector3();
const _spin = new THREE.Quaternion();
const _aligned = new THREE.Quaternion();
const _turned = new THREE.Vector3();
const UP = new THREE.Vector3(0, 1, 0);

/**
 * Bodies in flight, and their trails. A spell owns it: made in `createShaders()`, rolled in
 * `onSpawn()`, flown by `update()` every frame, hidden by `reset()` in `onDestroy()`.
 */
export class Projectile {
  readonly capacity: number;
  /** The bodies' mesh. */
  readonly mesh: THREE.Mesh;
  /** The bodies' shape, when they're drawn with a shader of the spell's own. */
  readonly shape: Shape | null;
  readonly material: THREE.Material;
  /** The trails' shape and mesh (null without trails). */
  readonly trailShape: Shape | null = null;
  readonly trailMesh: THREE.Mesh | null = null;
  readonly trailGeometry: THREE.InstancedBufferGeometry | null = null;

  /** Each body's rolls. */
  readonly dice: Dice[] = [];
  /** The bodies that landed on the last `update()`, by index: read `arrivalCount` of them. */
  readonly arrivals: Int32Array;
  arrivalCount = 0;
  /** ROLL: where the body touches the floor, and how hard (0..1). */
  readonly contact = new THREE.Vector3();
  contactLoad = 0;
  liveBodies = 0;
  liveTrails = 0;
  /** The cast's seed, as given to `roll()`. */
  seed = 0;

  private readonly geometryFactory: (() => THREE.BufferGeometry) | null;
  private readonly shapeKey: (() => string) | null;
  private shapeHash = "";
  private body!: Body;
  private positions!: THREE.BufferAttribute;
  private normals!: THREE.BufferAttribute;
  private uvs!: THREE.BufferAttribute;
  private fx0!: THREE.BufferAttribute;
  private fx1!: THREE.BufferAttribute;
  private fx2!: THREE.BufferAttribute;
  private readonly trailLaunch: THREE.InstancedBufferAttribute | null = null;
  private readonly trailLand: THREE.InstancedBufferAttribute | null = null;
  private readonly trailDice: THREE.InstancedBufferAttribute | null = null;

  private readonly launchPoints: THREE.Vector3[] = [];
  private readonly landPoints: THREE.Vector3[] = [];
  private readonly slotPoints: THREE.Vector3[] = [];
  private readonly landedFlags: Uint8Array;

  private readonly origin = new THREE.Vector3();
  private readonly direction = new THREE.Vector3(0, 0, 1);
  private readonly side = new THREE.Vector3(1, 0, 0);
  private length = 1;
  /** What the last `update()` was given, defaults filled in. */
  private readonly p: ProjectileParams = projectileParams();

  constructor(ability: Ability, options: ProjectileOptions) {
    const { capacity = 48, geometry, shapeKey = null, trail = true, trailNodes = 28, trailAdditive = true, renderOrder = 2, castShadow = false } = options;
    this.capacity = Math.max(1, Math.round(capacity));

    /* the bodies */

    this.geometryFactory = typeof geometry === "function" ? geometry : null;
    this.shapeKey = shapeKey;
    const made = typeof geometry === "function" ? geometry() : geometry;
    const merged = this.buildBodies(made);
    made.dispose();

    if (options.shape) {
      this.shape = ability.shape(options.shape(merged));
      this.mesh = this.shape.mesh;
      this.material = this.shape.material;
    } else {
      if (!options.material) throw new Error("Projectile: give the bodies a material or a shape.");
      this.shape = null;
      this.material = options.material;
      this.mesh = new THREE.Mesh(merged, options.material);
      this.mesh.name = options.name ?? "Projectile";
      this.mesh.frustumCulled = false;
      ability.lifted.add(this.mesh);
    }
    this.mesh.castShadow = castShadow;
    this.mesh.receiveShadow = castShadow;
    this.mesh.renderOrder = renderOrder;
    this.mesh.visible = false;

    /* the trails */

    if (trail) {
      const nodes = Math.max(2, Math.round(trailNodes));
      // The ladder every trail is drawn on, in parameter space: `position = (v, side, 0)`, v from
      // 0 at the tail to 1 at the head, side -1 or 1 across the ribbon.
      const positions = new Float32Array(nodes * 2 * 3);
      for (let i = 0; i < nodes; i++) {
        const v = i / (nodes - 1);
        const o = i * 6;
        positions[o] = v;
        positions[o + 1] = -1;
        positions[o + 3] = v;
        positions[o + 4] = 1;
      }
      const indices: number[] = [];
      for (let i = 0; i < nodes - 1; i++) {
        const a = i * 2;
        indices.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
      }

      // A body's flight beside each ribbon: (launch, delay), (land, flight time), dice.
      this.trailLaunch = new THREE.InstancedBufferAttribute(new Float32Array(this.capacity * 4), 4);
      this.trailLand = new THREE.InstancedBufferAttribute(new Float32Array(this.capacity * 4), 4);
      this.trailDice = new THREE.InstancedBufferAttribute(new Float32Array(this.capacity * 4), 4);
      for (const attribute of [this.trailLaunch, this.trailLand, this.trailDice]) attribute.setUsage(THREE.DynamicDrawUsage);

      const strip = new THREE.InstancedBufferGeometry();
      strip.setAttribute("position", new THREE.BufferAttribute(positions, 3));
      strip.setAttribute("fx0", this.trailLaunch);
      strip.setAttribute("fx1", this.trailLand);
      strip.setAttribute("fx2", this.trailDice);
      strip.setIndex(indices);
      strip.instanceCount = 0;
      this.trailGeometry = strip;

      this.trailShape = ability.shape({
        name: `${options.name ?? "Projectile"}:trails`,
        source: projectileWesl,
        geometry: strip,
        blend: trailAdditive ? "add" : "blend",
        readsDepth: true,
        doubleSided: true,
        uniforms: {
          uClock: 0,
          uSideAxis: new THREE.Vector3(1, 0, 0),
          uPathCurve: 1, uApex: 0, uApexCurve: 1,
          uWeaveSide: 0, uWeaveUp: 0, uWeaveTurns: 1, uWeaveTurnsUp: 1, uWeavePhase: Math.PI * 0.5, uWeaveDecay: 1.6,
          uTrailSpan: 0.35, uTrailBurn: 0.25, uTrailWidth: 0.18, uTrailTaper: 1.4, uTrailLift: 0,
          uColorA: new THREE.Color("#ffffff"), uColorB: new THREE.Color("#ffc27a"), uColorC: new THREE.Color("#a03a12"), uColorD: new THREE.Color("#100806"),
          uOpacity: 1, uGlow: 1.4, uCore: 2.2, uHeadBias: 0.45,
          uNoise: 0.5, uNoiseScale: 1.6, uNoiseSpeed: 0.6, uSoftFade: 0.4,
          uGlobalGlow: 1,
          // 1: the trails add light.
          uAdditive: trailAdditive ? 1 : 0,
        },
      });
      this.trailMesh = this.trailShape.mesh;
      // After the smoke (10) so a plume can hide it, before the additive particles (12).
      this.trailMesh.renderOrder = 11;
      this.trailMesh.visible = false;
    }

    /* the dice */

    for (let i = 0; i < this.capacity; i++) {
      this.dice.push({ seed: 0, angle: 0, radial: 0, lateral: 0, depth: 0, speed: 0, size: 0, phase: 0, weave: 0, spin: 0, axis: new THREE.Vector3(0, 1, 0) });
      this.launchPoints.push(new THREE.Vector3());
      this.landPoints.push(new THREE.Vector3());
      this.slotPoints.push(new THREE.Vector3());
    }
    this.landedFlags = new Uint8Array(this.capacity);
    this.arrivals = new Int32Array(this.capacity);
  }

  /** One mesh with room for every body: its vertices are placed by `update()`. */
  private buildBodies(unit: THREE.BufferGeometry): THREE.BufferGeometry {
    const body = bodyOf(unit);
    this.body = body;
    const vertices = body.vertices * this.capacity;
    this.positions = new THREE.BufferAttribute(new Float32Array(vertices * 3), 3);
    this.normals = new THREE.BufferAttribute(new Float32Array(vertices * 3), 3);
    this.uvs = new THREE.BufferAttribute(new Float32Array(vertices * 2), 2);
    this.fx0 = new THREE.BufferAttribute(new Float32Array(vertices * 4), 4);
    this.fx1 = new THREE.BufferAttribute(new Float32Array(vertices * 4), 4);
    this.fx2 = new THREE.BufferAttribute(new Float32Array(vertices * 4), 4);
    const indices: number[] = [];
    const uvs = this.uvs.array as Float32Array;
    for (let i = 0; i < this.capacity; i++) {
      const start = i * body.vertices;
      for (let j = 0; j < body.indices.length; j++) indices.push(start + body.indices[j]);
      uvs.set(body.uvs, start * 2);
    }
    const merged = new THREE.BufferGeometry();
    for (const attribute of [this.positions, this.normals, this.fx0, this.fx1, this.fx2]) attribute.setUsage(THREE.DynamicDrawUsage);
    merged.setAttribute("position", this.positions);
    merged.setAttribute("normal", this.normals);
    merged.setAttribute("uv", this.uvs);
    merged.setAttribute("fx0", this.fx0);
    merged.setAttribute("fx1", this.fx1);
    merged.setAttribute("fx2", this.fx2);
    merged.setIndex(indices);
    merged.setDrawRange(0, 0);
    // Placed in cast space each frame, so its own bounds mean nothing.
    merged.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    return merged;
  }

  /** Bodies drawn on the last update: for the spell's `instanceCount`. */
  get count(): number {
    return this.liveBodies;
  }

  /** One for the bodies, one more if they carry trails. */
  get drawCalls(): number {
    return this.trailMesh ? 2 : 1;
  }

  /** The trails' numbers, for anything the params don't cover. */
  get trailUniforms(): Shape["u"] | null {
    return this.trailShape ? this.trailShape.u : null;
  }

  /** Head to tail colours: `THREE.Color`s or `#rrggbb` strings from a settings block. Without
   * `d` the tail has `c`. */
  setTrailColors(a: THREE.Color | string, b: THREE.Color | string, c: THREE.Color | string, d?: THREE.Color | string | null): void {
    if (!this.trailShape) return;
    const u = this.trailShape.u;
    u.uColorA.value.copy(typeof a === "string" ? getColor(a) : a);
    u.uColorB.value.copy(typeof b === "string" ? getColor(b) : b);
    u.uColorC.value.copy(typeof c === "string" ? getColor(c) : c);
    const tail = d ?? c;
    u.uColorD.value.copy(typeof tail === "string" ? getColor(tail) : tail);
  }

  /** Rebuilds the body geometry when a shape setting moves (only with a factory and a key). */
  syncGeometry(): void {
    if (!this.geometryFactory || !this.shapeKey) return;
    const key = String(this.shapeKey());
    if (key === this.shapeHash) return;
    this.shapeHash = key;

    const previous = this.mesh.geometry;
    const made = this.geometryFactory();
    this.mesh.geometry = this.buildBodies(made);
    made.dispose();
    previous.dispose();
  }

  /** The cast's frame: call it every frame before `update()`. */
  setBasis(origin: THREE.Vector3, direction: THREE.Vector3, side: THREE.Vector3, length: number): this {
    this.origin.copy(origin);
    this.direction.copy(direction);
    this.side.copy(side);
    this.length = Math.max(0.01, length);
    return this;
  }

  /** Rolls every body's dice again: in `onSpawn()` only. `seed` is the cast's (rolled here if
   * left out). */
  roll(seed: number = rand() * 100): this {
    this.seed = seed;
    for (let i = 0; i < this.capacity; i++) {
      const d = this.dice[i];
      d.seed = rand();
      d.angle = rand();
      d.radial = rand();
      d.lateral = rand() * 2 - 1;
      d.depth = rand() * 2 - 1;
      d.speed = rand() * 2 - 1;
      d.size = rand() * 2 - 1;
      d.phase = rand();
      d.weave = rand() * 2 - 1;
      d.spin = rand() * 2 - 1;

      // Even over the sphere: the angle from a uniform cosine, or the axes bunch at the poles.
      const phi = Math.acos(rand() * 2 - 1);
      const theta = rand() * TAU;
      const sinPhi = Math.sin(phi);
      d.axis.set(sinPhi * Math.cos(theta), Math.cos(phi), sinPhi * Math.sin(theta));
    }
    this.landedFlags.fill(0);
    this.arrivalCount = 0;
    return this;
  }

  /** Hides everything; the projectile can be used again. */
  reset(): void {
    this.liveBodies = 0;
    this.liveTrails = 0;
    this.arrivalCount = 0;
    this.contactLoad = 0;
    this.mesh.visible = false;
    this.mesh.geometry.setDrawRange(0, 0);
    if (this.trailGeometry) this.trailGeometry.instanceCount = 0;
    if (this.trailMesh) this.trailMesh.visible = false;
    this.landedFlags.fill(0);
  }

  /** Fills `p` from the caller's block, defaults where it says nothing. */
  private resolve(params: Partial<ProjectileParams>): ProjectileParams {
    const p = this.p as Record<string, unknown>;
    const from = params as Record<string, unknown>;
    const defaults = DEFAULT_PARAMS as Record<string, unknown>;
    for (const key in defaults) {
      const value = from[key];
      p[key] = value === undefined ? defaults[key] : value;
    }
    return this.p;
  }

  /** How many bodies this cast flies. */
  private bodyCount(p: ProjectileParams): number {
    return Math.max(0, Math.min(this.capacity, Math.round(p.count)));
  }

  /** Where a body leaves from, metres. Writes `launchPoints[i]`. */
  private resolveLaunch(i: number, p: ProjectileParams): THREE.Vector3 {
    const d = this.dice[i];
    const out = this.launchPoints[i];

    if (p.mode === FlightMode.FALL) {
      // One shared vanishing point, above and behind the caster, with a little scatter.
      out.copy(this.origin).addScaledVector(this.direction, -p.skyBack + d.depth * p.skyScatter).addScaledVector(this.side, d.lateral * p.skyScatter);
      out.y = p.skyHeight;
      return out;
    }

    out.copy(this.origin).addScaledVector(this.direction, p.handForward).addScaledVector(this.side, p.handSide);

    // A volley leaves the hand as a fan rather than from one point.
    if (p.mode === FlightMode.VOLLEY) {
      const total = this.bodyCount(p);
      const fan = total > 1 ? (i / (total - 1)) * 2 - 1 : 0;
      out.addScaledVector(this.side, fan * p.fanWidth);
    }

    out.y = p.mode === FlightMode.ROLL ? this.radius(i, p) : p.handHeight;
    return out;
  }

  /** Where a body lands, metres. Writes `landPoints[i]`. */
  private resolveLand(i: number, p: ProjectileParams): THREE.Vector3 {
    const d = this.dice[i];
    const out = this.landPoints[i];

    if (p.mode === FlightMode.FALL || p.landInZone) {
      // Even over the disc at bias 0.5.
      const radius = p.zoneRadius * Math.pow(saturate(d.radial), Math.max(0.05, p.zoneBias));
      const angle = d.angle * TAU;
      out.copy(this.origin).addScaledVector(this.direction, this.length + radius * Math.sin(angle)).addScaledVector(this.side, radius * Math.cos(angle));
    } else {
      out.copy(this.origin).addScaledVector(this.direction, this.length + d.depth * p.spreadForward).addScaledVector(this.side, d.lateral * p.spreadSide);
    }

    out.y = p.mode === FlightMode.ROLL ? this.radius(i, p) : p.landHeight;
    return out;
  }

  /** Body radius, metres. */
  private radius(i: number, p: ProjectileParams): number {
    return Math.max(0.005, p.radius * (1 + p.sizeJitter * this.dice[i].size));
  }

  /** A body's launch delay, seconds (after its landing point is known). */
  private launchDelay(i: number, p: ProjectileParams): number {
    let mode = p.stagger;
    if (mode === Stagger.AUTO) {
      mode = p.mode === FlightMode.FALL ? Stagger.HASH : p.mode === FlightMode.VOLLEY ? Stagger.RIPPLE : Stagger.NONE;
    }

    let order = 0;
    if (mode === Stagger.RIPPLE) {
      const total = this.bodyCount(p);
      order = total > 1 ? i / (total - 1) : 0;
    } else if (mode === Stagger.HASH) {
      const land = this.landPoints[i];
      // Radial ordering first: 1 fills outward from the centre, -1 inward from the rim.
      const radial = saturate(Math.pow(saturate(this.dice[i].radial), Math.max(0.05, p.zoneBias)));
      const radialOrder = saturate(0.5 + p.fillBias * (radial - 0.5));
      const hashed = spatialStagger(land.x, land.z, p.hashCell, this.seed);
      order = saturate(lerp(radialOrder, hashed, saturate(p.fillScatter)));
    }

    return p.lead + p.window * order;
  }

  /** A body's flight time, seconds. */
  private flightTime(i: number, p: ProjectileParams): number {
    return Math.max(0.02, p.flightTime * (1 + p.speedJitter * this.dice[i].speed));
  }

  /** The flight: the same curve `path_at` in projectile.wesl draws the trail along. */
  private pathPoint(i: number, tau: number, out: THREE.Vector3): THREE.Vector3 {
    const p = this.p;
    const d = this.dice[i];
    const t = saturate(tau);
    const s = Math.pow(t, Math.max(0.01, p.pathCurve));

    out.lerpVectors(this.launchPoints[i], this.landPoints[i], s);
    out.y += p.apex * Math.pow(Math.max(0, Math.sin(Math.PI * t)), Math.max(0.05, p.apexCurve));

    const decay = Math.pow(1 - t, Math.max(0, p.weaveDecay));
    const phase = d.phase * TAU;
    out.addScaledVector(this.side, p.weaveSide * d.weave * decay * Math.sin(TAU * p.weaveTurns * t + phase));
    out.y += p.weaveUp * d.weave * decay * Math.sin(TAU * p.weaveTurnsUp * t + phase + p.weavePhase);
    return out;
  }

  /** The heading at `tau`, length 1: found by stepping, so it follows every setting. */
  private heading(i: number, tau: number, out: THREE.Vector3): THREE.Vector3 {
    this.pathPoint(i, tau - EPSILON, _behind);
    this.pathPoint(i, tau + EPSILON, out);
    out.sub(_behind);
    if (out.lengthSq() < 1e-10) return out.copy(this.direction);
    return out.normalize();
  }

  /**
   * Rebuilds every body and trail from the live params. `now` is seconds since the cast began
   * (or any clock of the spell's); `params` is a block from `projectileParams()` or the spell's
   * settings (a missing key takes its default). `arrivals[0 .. arrivalCount]` then holds the
   * bodies that landed on this call; they aren't raised again.
   */
  update(now: number, params: Partial<ProjectileParams>): void {
    const p = this.resolve(params);
    this.syncGeometry();

    const count = this.bodyCount(p);
    const linger = Math.max(0, p.linger);
    const trailBurn = Math.max(0.001, p.trailBurn);
    const align = saturate(p.align);
    const body = this.body;
    const positions = this.positions.array as Float32Array;
    const normals = this.normals.array as Float32Array;
    const fx0 = this.fx0.array as Float32Array;
    const fx1 = this.fx1.array as Float32Array;
    const fx2 = this.fx2.array as Float32Array;

    let bodySlot = 0;
    let trailSlot = 0;
    this.arrivalCount = 0;
    this.contactLoad = 0;

    for (let i = 0; i < count; i++) {
      const d = this.dice[i];
      const launch = this.resolveLaunch(i, p);
      const land = this.resolveLand(i, p);

      const delay = this.launchDelay(i, p);
      const flight = this.flightTime(i, p);
      // Seconds since this body left.
      const since = now - delay;
      const tau = since / flight;

      // Arrivals, worked out again rather than remembered.
      if (tau >= 1) {
        if (!this.landedFlags[i]) {
          this.landedFlags[i] = 1;
          this.arrivals[this.arrivalCount++] = i;
        }
      } else if (this.landedFlags[i]) {
        // A setting can put a landed body back in the air.
        this.landedFlags[i] = 0;
      }

      if (tau < 0) continue;

      // Seconds since landing (negative in flight).
      const over = (tau - 1) * flight;

      if (this.trailLaunch && this.trailLand && this.trailDice && (tau <= 1 || over <= trailBurn)) {
        this.trailLaunch.setXYZW(trailSlot, launch.x, launch.y, launch.z, delay);
        this.trailLand.setXYZW(trailSlot, land.x, land.y, land.z, flight);
        this.trailDice.setXYZW(trailSlot, d.seed, d.phase, d.weave, d.spin);
        trailSlot++;
      }

      if (tau > 1 && over > linger) continue;

      const held = Math.min(tau, 1);
      this.pathPoint(i, held, _point);
      const radius = this.radius(i, p);

      // A body sinks into the floor as it lingers rather than blinking out.
      if (over > 0 && p.sink > 0) {
        _point.y -= (over / Math.max(0.001, linger)) * p.sink * radius;
      }

      this.slotPoints[bodySlot].copy(_point);

      if (p.mode === FlightMode.ROLL) {
        // Rolling: the point of contact is at rest, so the angle is distance over radius and
        // nothing else. A body moving along `direction` turns about `side`, forward.
        const travelled = launch.distanceTo(_point);
        _spin.setFromAxisAngle(this.side, -travelled / Math.max(0.01, radius));
        // Where the body presses, and how hard: flat while it rolls, zero once it stops.
        this.contact.copy(_point).setY(0);
        this.contactLoad = tau <= 1 ? saturate(p.load) : 0;
      } else {
        _spin.setFromAxisAngle(d.axis, p.spin * d.spin * Math.max(0, since));
      }

      if (align > 0) {
        this.heading(i, held, _heading);
        _aligned.setFromUnitVectors(UP, _heading);
        _spin.slerp(_aligned, align);
      }

      const sx = radius;
      const sy = radius * Math.max(0.01, p.stretch);
      const flash = saturate(1 - since / Math.max(0.001, p.flash));
      const start = bodySlot * body.vertices;
      for (let j = 0; j < body.vertices; j++) {
        const from = j * 3;
        const at3 = (start + j) * 3;
        const at4 = (start + j) * 4;
        const lx = body.positions[from];
        const ly = body.positions[from + 1];
        const lz = body.positions[from + 2];
        _turned.set(lx * sx, ly * sy, lz * sx).applyQuaternion(_spin);
        positions[at3] = _point.x + _turned.x;
        positions[at3 + 1] = _point.y + _turned.y;
        positions[at3 + 2] = _point.z + _turned.z;
        // (Normals through an uneven scale: divided by it, then turned.)
        _turned.set(body.normals[from] / sx, body.normals[from + 1] / sy, body.normals[from + 2] / sx).applyQuaternion(_spin).normalize();
        normals[at3] = _turned.x;
        normals[at3 + 1] = _turned.y;
        normals[at3 + 2] = _turned.z;
        fx0[at4] = lx;
        fx0[at4 + 1] = ly;
        fx0[at4 + 2] = lz;
        fx0[at4 + 3] = d.seed;
        fx1[at4] = _turned.x;
        fx1[at4 + 1] = _turned.y;
        fx1[at4 + 2] = _turned.z;
        fx1[at4 + 3] = tau;
        fx2[at4] = flash;
        fx2[at4 + 1] = radius;
        fx2[at4 + 2] = i;
        fx2[at4 + 3] = since;
      }
      bodySlot++;
    }

    this.liveBodies = bodySlot;
    this.liveTrails = trailSlot;

    this.mesh.geometry.setDrawRange(0, bodySlot * body.indices.length);
    this.mesh.visible = bodySlot > 0;
    if (bodySlot > 0) {
      this.positions.needsUpdate = true;
      this.normals.needsUpdate = true;
      this.fx0.needsUpdate = true;
      this.fx1.needsUpdate = true;
      this.fx2.needsUpdate = true;
    }

    if (this.trailShape && this.trailGeometry && this.trailMesh) {
      this.trailGeometry.instanceCount = trailSlot;
      this.trailMesh.visible = trailSlot > 0 && p.trailWidth > 0 && p.trailOpacity > 0;
      if (trailSlot > 0) {
        this.trailLaunch!.needsUpdate = true;
        this.trailLand!.needsUpdate = true;
        this.trailDice!.needsUpdate = true;
      }

      const u = this.trailShape.u;
      u.uClock.value = now;
      u.uSideAxis.value.copy(this.side);
      u.uPathCurve.value = p.pathCurve;
      u.uApex.value = p.apex;
      u.uApexCurve.value = p.apexCurve;
      u.uWeaveSide.value = p.weaveSide;
      u.uWeaveUp.value = p.weaveUp;
      u.uWeaveTurns.value = p.weaveTurns;
      u.uWeaveTurnsUp.value = p.weaveTurnsUp;
      u.uWeavePhase.value = p.weavePhase;
      u.uWeaveDecay.value = p.weaveDecay;
      u.uTrailSpan.value = p.trailSpan;
      u.uTrailBurn.value = p.trailBurn;
      u.uTrailWidth.value = p.trailWidth;
      u.uTrailTaper.value = p.trailTaper;
      u.uTrailLift.value = p.trailLift;
      u.uOpacity.value = p.trailOpacity;
      u.uGlow.value = p.trailGlow;
      u.uCore.value = p.trailCore;
      u.uHeadBias.value = p.trailHeadBias;
      u.uNoise.value = p.trailNoise;
      u.uNoiseScale.value = p.trailNoiseScale;
      u.uNoiseSpeed.value = p.trailNoiseSpeed;
      u.uSoftFade.value = p.trailSoftFade;
      u.uGlobalGlow.value = settings.global.glow;
    }
  }

  /** Where a drawn body is: `slot` counts the bodies drawn on the last update. */
  slotPosition(slot: number, out: THREE.Vector3): THREE.Vector3 {
    return out.copy(this.slotPoints[Math.max(0, Math.min(this.liveBodies - 1, slot))]);
  }

  /** Where body `index` lands, metres (after `update()`). */
  landPoint(index: number, out: THREE.Vector3): THREE.Vector3 {
    return out.copy(this.landPoints[Math.max(0, Math.min(this.capacity - 1, index))]);
  }

  /** Where body `index` is at `tau` of its flight (after `update()`). */
  pointAt(index: number, tau: number, out: THREE.Vector3): THREE.Vector3 {
    return this.pathPoint(Math.max(0, Math.min(this.capacity - 1, index)), tau, out);
  }

  /** The heading of body `index` at `tau`, length 1. */
  headingAt(index: number, tau: number, out: THREE.Vector3): THREE.Vector3 {
    return this.heading(Math.max(0, Math.min(this.capacity - 1, index)), tau, out);
  }

  dispose(): void {
    this.mesh.parent?.remove(this.mesh);
    this.mesh.geometry.dispose();
    if (this.trailMesh) {
      this.trailMesh.parent?.remove(this.trailMesh);
      this.trailGeometry?.dispose();
      this.trailShape?.material.dispose();
    }
  }
}
