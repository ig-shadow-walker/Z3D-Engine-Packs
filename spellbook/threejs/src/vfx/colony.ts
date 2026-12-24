// Many small things behaving as one (the reference's vfx/Colony.js): the hive school's four
// building blocks. They share a way of working: a structure without units is rolled once, and
// every metre in it comes from the settings each frame.
//
// - ColonySwarm: a flock that settles onto a shape (a ball, wall, spear, fist, ring or column),
//   morphs between two of them, carries a travelling density wave and can crawl on the floor. It
//   is a Swarm with the colony part of the flock's shader driven.
// - WebGraph: an orb web. Sagging strands between nodes, and the film in the faces those strands
//   bound. Two draw calls.
// - LatticeGrowth: a comb. Cells building outward from a seed, each on the lattice its own parent
//   defined, with candidates that land on a placed cell refused. One draw call.
// - PlateShell: a dome of plates. The Voronoi cells of a half sphere, each a solid plate that
//   flies in and locks, with exact seams. One draw call.
//
// Each is made in a spell's createShaders with the spell itself as its parent, placed and updated
// every frame, and reset in onDestroy. LatticeGrowth and PlateShell take `now`, the seconds their
// build has been running (both are staggered builds); ColonySwarm and WebGraph ignore it: their
// motion runs on the shaders' shared clock.
//
//   this.shell = new PlateShell(this, { capacity: 96 });                 // in createShaders
//   this.shell.setPlacement(centre, this.direction);                     // every frame
//   this.shell.update(sinceLanding, params);                             // keys of plateShellParams()
//   const closed = this.shell.progress(sinceLanding, params);            // 0..1
//   this.shell.plateCentre(index, params, out);                          // where a plate locks
//   this.shell.reset();                                                  // in onDestroy

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { clamp, hash11, saturate } from "../math";
import { rand } from "../random";
import { settings } from "../settings";
import type { Shape } from "../wesl";
import colonyWesl from "./colony.wesl?raw";
import filmWesl from "./colony_film.wesl?raw";
import latticeWesl from "./colony_lattice.wesl?raw";
import shellWesl from "./colony_shell.wesl?raw";
import strandWesl from "./colony_strand.wesl?raw";
import { Swarm, swarmParams, type ShapeHost, type SwarmOptions, type SwarmParams } from "./swarm";

const TAU = Math.PI * 2;

/** The golden angle, in radians: it spaces a spiral evenly. */
const GOLDEN_ANGLE = Math.PI * (3 - Math.sqrt(5));

/** A colour in a block of settings: a colour, or a "#rrggbb" string straight from a spell's
 * settings. */
export type Colour = THREE.Color | string;

const _v0 = new THREE.Vector3();
const _v1 = new THREE.Vector3();
const _v2 = new THREE.Vector3();
const _v3 = new THREE.Vector3();

function copyPicker(target: THREE.Color, value: Colour): void {
  target.copy(typeof value === "string" ? getColor(value) : value);
}

/** Fills `into` from `given`, every absent key from `defaults`. */
function resolve<T extends object>(into: T, defaults: T, given: Partial<T> | null | undefined): T {
  const src = (given ?? defaults) as Record<string, unknown>;
  const out = into as Record<string, unknown>;
  const base = defaults as Record<string, unknown>;
  for (const key in base) {
    const value = src[key];
    out[key] = value === undefined ? base[key] : value;
  }
  return into;
}

// ---------------------------------------------------------------------------------------------
// 1. A flock that settles onto a shape
// ---------------------------------------------------------------------------------------------

/** The shapes a colony can settle into: few enough that each reads from across the arena at agent
 * scale. They are written in a unit space (x across, y up, z downrange); the metres come
 * afterwards from `shapeWidth`, `shapeHeight` and `shapeDepth`. */
export const ColonyShape = Object.freeze({
  /** A ball: the resting state. */
  BALL: 0,
  /** A slab broadside to the caster. */
  WALL: 1,
  /** A shaft with a spindle head, pointing downrange. */
  SPEAR: 2,
  /** A closed fist: palm, four knuckles, a thumb folded across. */
  FIST: 3,
  /** A torus about the cast's line: a hoop to fly through. */
  RING: 4,
  /** A standing pillar. */
  COLUMN: 5,
});

/** Names for an editor, in `ColonyShape`'s order. */
export const COLONY_SHAPE_NAMES = Object.freeze(["ball", "wall", "spear", "fist", "ring", "column"]);

/** The keys `ColonySwarm.update()` reads on top of the flock's own. */
function colonyOwnParams() {
  return {
    // The shape.
    shapeA: ColonyShape.BALL as number, // ColonyShape.*
    shapeB: ColonyShape.BALL as number, // the shape being morphed toward
    shapeBlend: 0, // 0 all A, 1 all B: the fields are blended, so the middle is a shape too
    condense: 0, // 0 a flock, 1 the shape
    shapeWidth: 1.4, // metres: half-extent across
    shapeHeight: 1.4, // metres: half-extent up
    shapeDepth: 1.4, // metres: half-extent downrange
    shapeForward: 0, // metres from the lead, downrange
    shapeSide: 0, // metres from the lead, to the side
    shapeUp: 0, // metres above the lead
    shapeSpin: 0.35, // radians a second about the world's up
    shapeFill: 0.6, // 0 a shell of agents, 1 a solid body
    shapeSteps: 3, // descent steps, 1..4: 2 is soft, 4 is a shrink-wrap
    shapeSlack: 0.85, // the share of each step taken; below 1 stops hollows ringing
    shapeRough: 0.06, // slop off the surface, in the shape's own units: a crowd, not a membrane

    // The density wave.
    waveAmp: 0, // metres of bunching along the wave
    waveLength: 2.5, // metres between crests
    waveSpeed: 3, // metres a second the crests travel
    waveAlong: 0, // 0 the wave climbs, 1 it runs down the cast

    // Crawling.
    cling: 0, // 0 flying, 1 pinned to the floor
    floorY: 0, // metres: the floor's height
    crawlHeight: 0.12, // metres above the floor a crawler rides
  };
}

/** Every key `ColonySwarm.update()` reads: the flock's own (`swarmParams()`), and the shape, the
 * wave and the crawl. */
export function colonySwarmParams() {
  return { ...swarmParams(), ...colonyOwnParams() };
}

export type ColonySwarmParams = ReturnType<typeof colonySwarmParams>;

const COLONY_DEFAULTS = colonyOwnParams();

/** A `Swarm` that can settle onto a shape: everything a flock does, and a target shape, a morph
 * between two shapes, a travelling density wave and a floor-crawling mode. One draw call.
 *
 * Every agent rolls one point and walks it onto the shape's distance field, so it keeps its own
 * place in the shape and morphs across with it. Drive `condense` and `shapeBlend` from the
 * spell's beats: both of the block's ideas are transitions.
 *
 * The reference splices this into the flock's shader; here it is part of swarm.wesl, idle in a
 * plain Swarm. */
export class ColonySwarm extends Swarm {
  /** What `update()` was last given, of the colony's own keys. */
  private readonly _cp = colonyOwnParams();

  constructor(parent: ShapeHost, options: SwarmOptions = {}) {
    super(parent, options);
  }

  /** Gives the shader this frame's settings: every key of `colonySwarmParams()`, each falling
   * back to its default where it's absent. `_now` is ignored, as the flock's is: the shape's spin
   * and the density wave run on the shaders' shared clock, so a colony that has been in the air
   * for four seconds doesn't start its surge again when it settles. */
  update(_now: number, params?: Partial<ColonySwarmParams> | null): void {
    super.update(_now, params as Partial<SwarmParams> | null | undefined);

    const c = resolve(this._cp, COLONY_DEFAULTS, params as Partial<typeof COLONY_DEFAULTS> | null | undefined);
    const u = this.shape.u;
    u.uShapeA.value = clamp(Math.round(c.shapeA), 0, 5);
    u.uShapeB.value = clamp(Math.round(c.shapeB), 0, 5);
    u.uShapeBlend.value = c.shapeBlend;
    u.uCondense.value = c.condense;
    u.uShapeSize.value.set(c.shapeWidth, c.shapeHeight, c.shapeDepth);
    u.uShapeOffset.value.set(c.shapeForward, c.shapeSide, c.shapeUp);
    u.uShapeSpin.value = c.shapeSpin;
    u.uShapeFill.value = c.shapeFill;
    u.uShapeSteps.value = c.shapeSteps;
    u.uShapeSlack.value = c.shapeSlack;
    u.uShapeRough.value = c.shapeRough;

    u.uWaveAmp.value = c.waveAmp;
    u.uWaveLength.value = c.waveLength;
    u.uWaveSpeed.value = c.waveSpeed;
    // One number instead of a vector: 0 a wave climbing a funnel, 1 a wave running down the cast.
    _v0.set(0, 1, 0).lerp(_v1.copy(this._direction).setY(0.0001), saturate(c.waveAlong));
    if (_v0.lengthSq() < 1e-8) _v0.set(0, 1, 0);
    u.uWaveAxis.value.copy(_v0.normalize());

    u.uCling.value = c.cling;
    u.uFloorY.value = c.floorY;
    u.uCrawlHeight.value = c.crawlHeight;
  }

  /** Where the shape's centre is (the spell's space), for a light, a burst or an emitter: what
   * the shader's `colony_target` builds the shape around. */
  shapeCentre(out: THREE.Vector3): THREE.Vector3 {
    this.leadPoint(out);
    out.addScaledVector(this._direction, this._cp.shapeForward).addScaledVector(this._side, this._cp.shapeSide);
    out.y += this._cp.shapeUp;
    return out;
  }
}

// ---------------------------------------------------------------------------------------------
// 2. A web: the graph and the film between its strands
// ---------------------------------------------------------------------------------------------

export interface WebGraphOptions {
  /** The most rings and spokes `rings` and `spokes` can ask for. */
  maxRings?: number;
  maxSpokes?: number;
  /** Segments along one strand: ten is enough for a sag. */
  samples?: number;
  /** Quads a film panel has along each side. The panel is curved: 1 would draw its two triangles
   * straight across the belly. */
  filmSubdiv?: number;
  additive?: boolean;
  renderOrder?: number;
  name?: string | null;
}

/** Every key `WebGraph.update()` reads. `rings` and `spokes` are the structure: changing either
 * rewrites the attributes on that frame. */
export function webGraphParams() {
  return {
    // The graph.
    rings: 5, // rings of chords outside the hub, a whole number
    spokes: 12, // radials, a whole number
    radius: 3.2, // metres to the outer ring
    squash: 0.82, // 1 round, below 1 an ellipse lying down
    ringCurve: 1.35, // above 1 crowds the rings toward the rim, as a real web does
    ringJitter: 0.12, // a share of a ring's radius
    spokeJitter: 0.22, // a share of a spoke's spacing
    twist: 0.25, // radians of shear per unit of radius
    droop: 0.35, // metres the whole disc sags at the rim
    depth: 0.28, // metres of out-of-plane scatter

    // The strands.
    slack: 0.09, // sag as a share of a strand's own span
    sway: 0.05, // metres of breeze out of the plane
    swayRate: 1.7, // radians a second
    strandWidth: 0.02, // metres
    widthJitter: 0.35, // plus or minus a share
    chordWidth: 0.75, // what chords are multiplied by, so the radials read as the frame
    strandOpacity: 1.0,
    strandGlow: 1.1,
    silkPower: 22, // the fibre highlight's exponent: the band across the threads
    silkGain: 1.6,
    coreBias: 0.5, // how much brighter a thread's spine is than its edge

    // The film.
    dish: 0.07, // metres each panel bellies between its four threads
    grazePower: 2.6, // higher is a thinner rim of visibility
    filmOpacity: 0.55,
    filmBands: 2.2, // times round the gradient from head-on to edge-on
    filmShift: 0.7, // each face's offset along it
    filmSheen: 0.8,
    filmSheenPower: 34,
    filmFill: 0.8, // 0..1 of the faces that carry any film at all: never let it reach 1
    tearBias: 0.65, // 1 tears the rim first, 0 tears evenly
    filmGlow: 1.0,

    // The spinning.
    grow: 1, // 0..1 of the web that has been spun
    growFeather: 0.18, // the width of the spinning front
    orderScatter: 0.25, // 0 the film fills ring by ring, 1 at random

    // Colour: none worked out from another.
    strandColor: "#efe7d2" as Colour,
    silkColor: "#ffffff" as Colour,
    filmA: "#9fe8d8" as Colour,
    filmB: "#cfd2ff" as Colour,
    filmC: "#ffd9b0" as Colour,
    filmD: "#8fa8c8" as Colour,
    filmSheenColor: "#ffffff" as Colour,
  };
}

export type WebGraphParams = ReturnType<typeof webGraphParams>;

const WEB_DEFAULTS = webGraphParams();

/** The web field's numbers, which the strands' shader and the film's both read. */
function webFieldUniforms() {
  return {
    uAnchor: new THREE.Vector3(), uAxisX: new THREE.Vector3(1, 0, 0), uAxisY: new THREE.Vector3(0, 1, 0), uNormalAxis: new THREE.Vector3(0, 0, 1),
    uRings: 5, uSpokes: 12, uRadius: 3, uSquash: 0.85, uRingCurve: 1.3, uRingJitter: 0.1, uSpokeJitter: 0.2, uTwist: 0.2, uDroop: 0.3, uDepth: 0.25,
    uSlack: 0.08, uSway: 0.04, uSwayRate: 1.6, uSeed: 0, uGrow: 1, uGrowFeather: 0.2,
  };
}

/** An orb web: radial strands from a hub out to a rim, chords between them, every strand sagging
 * by a share of its own span, and the film in the faces those strands bound. Two draw calls.
 *
 * A node is (ring, spoke) and nothing else; ring -1 is the hub. Every metre is a setting, so the
 * whole web re-spans with `radius`, film included: the film is built from the same functions the
 * strands are (colony.wesl).
 *
 * The film is a grazing-angle effect: it isn't there head-on. Put the caster somewhere they will
 * move, and keep `filmFill` under 1. */
export class WebGraph {
  readonly maxRings: number;
  readonly maxSpokes: number;
  readonly samples: number;
  readonly subdivision: number;
  readonly strandShape: Shape;
  readonly filmShape: Shape;
  readonly strandGeometry: THREE.InstancedBufferGeometry;
  readonly filmGeometry: THREE.BufferGeometry;
  readonly strandMaterial: THREE.Material;
  readonly filmMaterial: THREE.Material;
  readonly strandMesh: THREE.Mesh;
  readonly filmMesh: THREE.Mesh;
  /** The cast's number: it feeds the shader's rolls. */
  seed = 0;
  /** Live strands and film panels. */
  strands = 0;
  faces = 0;

  // Per strand: the two nodes it joins (ring, spoke each), and where it comes in the spinning
  // and its kind (0 a radial, 1 a chord).
  private readonly ends: THREE.InstancedBufferAttribute;
  private readonly info: THREE.InstancedBufferAttribute;
  // Per film vertex: its face's four corner nodes, two to an attribute.
  private readonly inner: THREE.BufferAttribute;
  private readonly outer: THREE.BufferAttribute;
  private readonly vertsPerFace: number;
  private readonly indexPerFace: number;
  private topology = -1;
  private readonly _p = webGraphParams();

  constructor(parent: ShapeHost, { maxRings = 8, maxSpokes = 16, samples = 10, filmSubdiv = 2, additive = false, renderOrder = 11, name = null }: WebGraphOptions = {}) {
    this.maxRings = Math.max(1, Math.round(maxRings));
    this.maxSpokes = Math.max(3, Math.round(maxSpokes));
    this.samples = Math.max(2, Math.round(samples));
    this.subdivision = Math.max(1, Math.round(filmSubdiv));
    const label = name ?? "WebGraph";

    // The strands: one strip a strand, facing the camera. Radials and chords in one buffer.
    const maxStrands = this.maxRings * this.maxSpokes * 2;
    const columns = this.samples + 1;
    const stripPos = new Float32Array(columns * 2 * 3);
    const stripUv = new Float32Array(columns * 2 * 2);
    for (let i = 0; i < columns; i++) {
      const u = i / this.samples;
      for (let row = 0; row < 2; row++) {
        const v = i * 2 + row;
        stripPos[v * 3] = u;
        stripPos[v * 3 + 1] = row === 0 ? -1 : 1;
        stripPos[v * 3 + 2] = 0;
        stripUv[v * 2] = u;
        stripUv[v * 2 + 1] = row;
      }
    }
    const stripIndex = new Uint16Array(this.samples * 6);
    for (let i = 0; i < this.samples; i++) {
      const a = i * 2;
      const o = i * 6;
      stripIndex[o] = a;
      stripIndex[o + 1] = a + 2;
      stripIndex[o + 2] = a + 1;
      stripIndex[o + 3] = a + 1;
      stripIndex[o + 4] = a + 2;
      stripIndex[o + 5] = a + 3;
    }
    this.ends = new THREE.InstancedBufferAttribute(new Float32Array(maxStrands * 4), 4);
    this.info = new THREE.InstancedBufferAttribute(new Float32Array(maxStrands * 4), 4);

    const strandGeometry = new THREE.InstancedBufferGeometry();
    strandGeometry.setAttribute("position", new THREE.BufferAttribute(stripPos, 3));
    strandGeometry.setAttribute("uv", new THREE.BufferAttribute(stripUv, 2));
    strandGeometry.setAttribute("fx0", this.ends);
    strandGeometry.setAttribute("fx1", this.info);
    strandGeometry.setIndex(new THREE.BufferAttribute(stripIndex, 1));
    strandGeometry.instanceCount = 0;
    // Placed by the shader: its own bounds mean nothing.
    strandGeometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    this.strandGeometry = strandGeometry;

    // The film: one small grid a face, which the shader bends onto the face's four strands.
    const maxFaces = this.maxRings * this.maxSpokes;
    const sub = this.subdivision;
    const vpf = (sub + 1) * (sub + 1);
    this.vertsPerFace = vpf;
    this.indexPerFace = sub * sub * 6;
    this.inner = new THREE.BufferAttribute(new Float32Array(maxFaces * vpf * 4), 4);
    this.outer = new THREE.BufferAttribute(new Float32Array(maxFaces * vpf * 4), 4);
    // The index never changes: every face has the same shape, and the draw range hides the
    // faces that aren't in use.
    const filmIndex = new Uint16Array(maxFaces * this.indexPerFace);
    for (let f = 0; f < maxFaces; f++) {
      const base = f * vpf;
      let o = f * this.indexPerFace;
      for (let a = 0; a < sub; a++) {
        for (let b = 0; b < sub; b++) {
          const v00 = base + a * (sub + 1) + b;
          const v10 = base + (a + 1) * (sub + 1) + b;
          const v11 = base + (a + 1) * (sub + 1) + b + 1;
          const v01 = base + a * (sub + 1) + b + 1;
          filmIndex[o++] = v00;
          filmIndex[o++] = v10;
          filmIndex[o++] = v11;
          filmIndex[o++] = v00;
          filmIndex[o++] = v11;
          filmIndex[o++] = v01;
        }
      }
    }
    const filmGeometry = new THREE.BufferGeometry();
    filmGeometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(maxFaces * vpf * 3), 3));
    filmGeometry.setAttribute("fx0", this.inner);
    filmGeometry.setAttribute("fx1", this.outer);
    filmGeometry.setIndex(new THREE.BufferAttribute(filmIndex, 1));
    filmGeometry.setDrawRange(0, 0);
    filmGeometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    this.filmGeometry = filmGeometry;

    const blend = additive ? "add" : "blend";
    this.filmShape = parent.shape({
      name: `${label}:film`,
      source: filmWesl,
      includes: [colonyWesl],
      geometry: filmGeometry,
      blend,
      doubleSided: true,
      depthWrite: false,
      uniforms: {
        ...webFieldUniforms(),
        uDish: 0.06, uOrderScatter: 0.25,
        uFilmA: new THREE.Color("#9fe8d8"), uFilmB: new THREE.Color("#cfd2ff"), uFilmC: new THREE.Color("#ffd9b0"), uFilmD: new THREE.Color("#8fa8c8"), uFilmSheenColor: new THREE.Color("#ffffff"),
        uGrazePower: 2.5, uFilmOpacity: 0.55, uFilmBands: 2.0, uFilmShift: 0.6, uFilmSheen: 0.8, uFilmSheenPower: 36, uFilmFill: 0.82, uTearBias: 0.6, uFilmGlow: 1,
        uGlobalGlow: 1, uAdditive: additive ? 1 : 0,
      },
    });
    this.filmMaterial = this.filmShape.material;
    this.filmMesh = this.filmShape.mesh;
    this.filmMesh.renderOrder = renderOrder;
    this.filmMesh.visible = false;

    this.strandShape = parent.shape({
      name: `${label}:strands`,
      source: strandWesl,
      includes: [colonyWesl],
      geometry: strandGeometry,
      blend,
      doubleSided: true,
      depthWrite: false,
      uniforms: {
        ...webFieldUniforms(),
        uStrandWidth: 0.02, uWidthJitter: 0.35, uChordWidth: 0.75,
        uStrandColor: new THREE.Color("#efe7d2"), uSilkColor: new THREE.Color("#ffffff"), uSilkPower: 22, uSilkGain: 1.6, uStrandOpacity: 1, uStrandGlow: 1.1, uCoreBias: 0.5,
        uGlobalGlow: 1, uAdditive: additive ? 1 : 0,
      },
    });
    this.strandMaterial = this.strandShape.material;
    this.strandMesh = this.strandShape.mesh;
    // The strands draw over their own film.
    this.strandMesh.renderOrder = renderOrder + 1;
    this.strandMesh.visible = false;
  }

  /** Two: the strands and the film. */
  get drawCalls(): number {
    return 2;
  }

  /** Live strands (a spell's `instanceCount`). */
  get count(): number {
    return this.strands;
  }

  /** Rolls the web again. The seed only feeds the shader's rolls, so this is safe at any time. */
  roll(seed: number = rand() * 100): this {
    this.seed = seed;
    this.strandShape.u.uSeed.value = seed;
    this.filmShape.u.uSeed.value = seed;
    return this;
  }

  /** Hides the web, ready for the next cast. */
  reset(): void {
    this.strandMesh.visible = false;
    this.filmMesh.visible = false;
  }

  /** Where the web hangs and which way it faces. `anchor`: the hub, in metres. `normal`: out of
   * the web's plane (for a line cast the cast's direction, so the web stands across the lane).
   * `up`: what the web's own up is built from (the world's if absent). */
  setPlacement(anchor: THREE.Vector3, normal: THREE.Vector3, up?: THREE.Vector3 | null): this {
    _v0.copy(normal);
    if (_v0.lengthSq() < 1e-8) _v0.set(0, 0, 1);
    _v0.normalize();
    _v1.copy(up ?? _v2.set(0, 1, 0));
    if (_v1.lengthSq() < 1e-8) _v1.set(0, 1, 0);
    // Squared off against the normal, so a caster aiming steeply downhill doesn't get a web
    // sheared into a sliver.
    _v1.addScaledVector(_v0, -_v1.dot(_v0));
    if (_v1.lengthSq() < 1e-8) _v1.set(0, 1, 0).addScaledVector(_v0, -_v0.y);
    _v1.normalize();
    _v3.crossVectors(_v1, _v0).normalize();
    for (const u of [this.strandShape.u, this.filmShape.u]) {
      u.uAnchor.value.copy(anchor);
      u.uNormalAxis.value.copy(_v0);
      u.uAxisY.value.copy(_v1);
      u.uAxisX.value.copy(_v3);
    }
    return this;
  }

  /** Writes the strands and the faces of a `rings` x `spokes` web: whole numbers only, no
   * positions. */
  private rebuild(rings: number, spokes: number): void {
    const ends = this.ends.array;
    const info = this.info.array;
    let n = 0;
    // Radials first, hub outward: the frame is laid before the spiral.
    for (let r = 0; r < rings; r++) {
      const order = 0.45 * ((r + 1) / rings);
      for (let j = 0; j < spokes; j++) {
        ends[n * 4] = r - 1;
        ends[n * 4 + 1] = j;
        ends[n * 4 + 2] = r;
        ends[n * 4 + 3] = j;
        info[n * 4] = order;
        info[n * 4 + 1] = 0;
        n++;
      }
    }
    // Then the spiral, rim inward: the way the animal walks it.
    for (let r = 0; r < rings; r++) {
      const order = 0.5 + 0.5 * (1 - (r + 1) / rings);
      for (let j = 0; j < spokes; j++) {
        ends[n * 4] = r;
        ends[n * 4 + 1] = j;
        ends[n * 4 + 2] = r;
        ends[n * 4 + 3] = (j + 1) % spokes;
        info[n * 4] = order;
        info[n * 4 + 1] = 1;
        n++;
      }
    }
    this.strands = n;
    this.ends.needsUpdate = true;
    this.info.needsUpdate = true;
    this.strandGeometry.instanceCount = n;

    // The faces. The corners go round in the order the edge curves expect: c0-c1 is the inner
    // chord, c3-c2 the outer, c0-c3 and c1-c2 the two radials. Swap a pair and the film turns
    // inside out.
    const sub = this.subdivision;
    const vpf = this.vertsPerFace;
    const pos = this.filmGeometry.attributes.position.array;
    const inner = this.inner.array;
    const outer = this.outer.array;
    let f = 0;
    for (let r = 0; r < rings; r++) {
      for (let j = 0; j < spokes; j++) {
        const jn = (j + 1) % spokes;
        const base = f * vpf;
        for (let a = 0; a <= sub; a++) {
          for (let b = 0; b <= sub; b++) {
            const v = base + a * (sub + 1) + b;
            pos[v * 3] = a / sub;
            pos[v * 3 + 1] = b / sub;
            pos[v * 3 + 2] = 0;
            inner[v * 4] = r - 1;
            inner[v * 4 + 1] = j;
            inner[v * 4 + 2] = r - 1;
            inner[v * 4 + 3] = jn;
            outer[v * 4] = r;
            outer[v * 4 + 1] = jn;
            outer[v * 4 + 2] = r;
            outer[v * 4 + 3] = j;
          }
        }
        f++;
      }
    }
    this.faces = f;
    this.filmGeometry.attributes.position.needsUpdate = true;
    this.inner.needsUpdate = true;
    this.outer.needsUpdate = true;
    this.filmGeometry.setDrawRange(0, f * this.indexPerFace);
  }

  /** Gives the shaders this frame's settings (every key falls back to `webGraphParams()` where
   * it's absent), rewriting the attributes first if `rings` or `spokes` changed. `_now` is
   * ignored: the breeze runs on the shaders' shared clock, and the spinning is `grow`, which the
   * spell drives from its own beats. */
  update(_now: number, params?: Partial<WebGraphParams> | null): void {
    const p = resolve(this._p, WEB_DEFAULTS, params);

    const rings = clamp(Math.round(p.rings), 1, this.maxRings);
    const spokes = clamp(Math.round(p.spokes), 3, this.maxSpokes);
    const hash = rings * 1024 + spokes;
    if (hash !== this.topology) {
      this.topology = hash;
      this.rebuild(rings, spokes);
    }

    for (const s of [this.strandShape.u, this.filmShape.u]) {
      s.uRings.value = rings;
      s.uSpokes.value = spokes;
      s.uRadius.value = p.radius;
      s.uSquash.value = p.squash;
      s.uRingCurve.value = p.ringCurve;
      s.uRingJitter.value = p.ringJitter;
      s.uSpokeJitter.value = p.spokeJitter;
      s.uTwist.value = p.twist;
      s.uDroop.value = p.droop;
      s.uDepth.value = p.depth;
      s.uSlack.value = p.slack;
      s.uSway.value = p.sway;
      s.uSwayRate.value = p.swayRate;
      s.uGrow.value = p.grow;
      s.uGrowFeather.value = p.growFeather;
      s.uGlobalGlow.value = settings.global.glow;
    }

    const su = this.strandShape.u;
    su.uStrandWidth.value = p.strandWidth;
    su.uWidthJitter.value = p.widthJitter;
    su.uChordWidth.value = p.chordWidth;
    su.uStrandOpacity.value = p.strandOpacity;
    su.uStrandGlow.value = p.strandGlow;
    su.uSilkPower.value = p.silkPower;
    su.uSilkGain.value = p.silkGain;
    su.uCoreBias.value = p.coreBias;
    copyPicker(su.uStrandColor.value, p.strandColor);
    copyPicker(su.uSilkColor.value, p.silkColor);

    const fu = this.filmShape.u;
    fu.uDish.value = p.dish;
    fu.uGrazePower.value = p.grazePower;
    fu.uFilmOpacity.value = p.filmOpacity;
    fu.uFilmBands.value = p.filmBands;
    fu.uFilmShift.value = p.filmShift;
    fu.uFilmSheen.value = p.filmSheen;
    fu.uFilmSheenPower.value = p.filmSheenPower;
    fu.uFilmFill.value = p.filmFill;
    fu.uTearBias.value = p.tearBias;
    fu.uFilmGlow.value = p.filmGlow;
    fu.uOrderScatter.value = p.orderScatter;
    copyPicker(fu.uFilmA.value, p.filmA);
    copyPicker(fu.uFilmB.value, p.filmB);
    copyPicker(fu.uFilmC.value, p.filmC);
    copyPicker(fu.uFilmD.value, p.filmD);
    copyPicker(fu.uFilmSheenColor.value, p.filmSheenColor);

    const shown = p.grow > 0.001 && p.radius > 0;
    this.strandMesh.visible = shown && p.strandOpacity > 0 && p.strandWidth > 0;
    this.filmMesh.visible = shown && p.filmOpacity > 0 && p.filmFill > 0;
  }

  /** Where node (`ring`, `spoke`) is (the spell's space); ring -1 is the hub. Without the
   * per-node jitter, which is rolled in the shader: within `ringJitter` of where the strand is.
   * `p`: what `update()` was given. */
  nodePoint(ring: number, spoke: number, p: Partial<WebGraphParams>, out: THREE.Vector3): THREE.Vector3 {
    const rings = Math.max(1, Math.round(p.rings ?? WEB_DEFAULTS.rings));
    const spokes = Math.max(3, Math.round(p.spokes ?? WEB_DEFAULTS.spokes));
    const radius = p.radius ?? WEB_DEFAULTS.radius;
    const curve = Math.max(p.ringCurve ?? WEB_DEFAULTS.ringCurve, 0.05);
    const rho = Math.pow(saturate((ring + 1) / rings), curve);
    const a = (spoke / spokes) * TAU + (p.twist ?? WEB_DEFAULTS.twist) * rho;

    const s = this.strandShape.u;
    const x = Math.cos(a) * rho * radius;
    const y = Math.sin(a) * rho * radius * (p.squash ?? WEB_DEFAULTS.squash) - (p.droop ?? WEB_DEFAULTS.droop) * rho * rho;
    return out.copy(s.uAnchor.value).addScaledVector(s.uAxisX.value, x).addScaledVector(s.uAxisY.value, y);
  }

  dispose(): void {
    this.strandMesh.removeFromParent();
    this.filmMesh.removeFromParent();
    this.strandGeometry.dispose();
    this.filmGeometry.dispose();
    this.strandMaterial.dispose();
    this.filmMaterial.dispose();
  }
}

// ---------------------------------------------------------------------------------------------
// 3. A comb: lattice growth
// ---------------------------------------------------------------------------------------------

/** One comb cell in its own space: circumradius 1 across, height 1 up, open at the top with a rim
 * and a recess. Not a prism: the wall's thickness, the shadowed recess behind it and the floor
 * down there are what say hive. Every face carries a kind (0 outer wall, 1 rim, 2 inner wall,
 * 3 the recess's floor, 4 underside), so the shader can light the recess alone. Normals are flat
 * and written out, and the cell is drawn two-sided.
 *
 * `wall`: wall thickness as a share of the circumradius; `depth`: the recess's depth as a share
 * of the height. */
function buildCombCell(sides: number, wall: number, depth: number) {
  const n = Math.max(3, Math.round(sides));
  const inner = clamp(1 - wall, 0.05, 0.98);
  const yFloor = clamp(1 - depth, 0.02, 0.98);

  // A side: outer wall (4), rim (4), inner wall (4), recess floor (3), underside (3).
  const verts = n * 18;
  const position = new Float32Array(verts * 3);
  // The normal, and the face's kind.
  const normal = new Float32Array(verts * 4);
  const index = new Uint16Array(n * 24);
  let v = 0;
  let o = 0;

  const put = (x: number, y: number, z: number, nx: number, ny: number, nz: number, k: number): number => {
    position[v * 3] = x;
    position[v * 3 + 1] = y;
    position[v * 3 + 2] = z;
    normal[v * 4] = nx;
    normal[v * 4 + 1] = ny;
    normal[v * 4 + 2] = nz;
    normal[v * 4 + 3] = k;
    return v++;
  };
  const quad = (a: number, b: number, c: number, d: number): void => {
    index[o++] = a;
    index[o++] = b;
    index[o++] = c;
    index[o++] = a;
    index[o++] = c;
    index[o++] = d;
  };

  for (let k = 0; k < n; k++) {
    const a0 = ((k + 0.5) / n) * TAU;
    const a1 = ((k + 1.5) / n) * TAU;
    const x0 = Math.cos(a0);
    const z0 = Math.sin(a0);
    const x1 = Math.cos(a1);
    const z1 = Math.sin(a1);
    // A wall's normal is the bisector of its two corners.
    const mx = x0 + x1;
    const mz = z0 + z1;
    const ml = Math.hypot(mx, mz) || 1;
    const nx = mx / ml;
    const nz = mz / ml;

    // The outer wall.
    quad(put(x0, 0, z0, nx, 0, nz, 0), put(x1, 0, z1, nx, 0, nz, 0), put(x1, 1, z1, nx, 0, nz, 0), put(x0, 1, z0, nx, 0, nz, 0));
    // The rim, between the outer and inner polygons at full height.
    quad(put(x0, 1, z0, 0, 1, 0, 1), put(x1, 1, z1, 0, 1, 0, 1), put(x1 * inner, 1, z1 * inner, 0, 1, 0, 1), put(x0 * inner, 1, z0 * inner, 0, 1, 0, 1));
    // The inner wall, down into the recess: its normal points inward.
    quad(put(x0 * inner, 1, z0 * inner, -nx, 0, -nz, 2), put(x1 * inner, 1, z1 * inner, -nx, 0, -nz, 2), put(x1 * inner, yFloor, z1 * inner, -nx, 0, -nz, 2), put(x0 * inner, yFloor, z0 * inner, -nx, 0, -nz, 2));
    // The floor of the recess.
    const f0 = put(0, yFloor, 0, 0, 1, 0, 3);
    const f1 = put(x0 * inner, yFloor, z0 * inner, 0, 1, 0, 3);
    const f2 = put(x1 * inner, yFloor, z1 * inner, 0, 1, 0, 3);
    index[o++] = f0;
    index[o++] = f1;
    index[o++] = f2;
    // The underside.
    const u0 = put(0, 0, 0, 0, -1, 0, 4);
    const u1 = put(x1, 0, z1, 0, -1, 0, 4);
    const u2 = put(x0, 0, z0, 0, -1, 0, 4);
    index[o++] = u0;
    index[o++] = u1;
    index[o++] = u2;
  }

  return { position, normal, index };
}

/** Buckets in the refusal's spatial hash: a power of two. */
const LATTICE_BUCKETS = 2048;

export interface LatticeGrowthOptions {
  /** The most cells it will ever hold. */
  capacity?: number;
  /** A cell's sides: 6 is a hive; 4 and 8 read too. */
  sides?: number;
  /** Wall thickness, as a share of a cell's radius. */
  wall?: number;
  /** How deep the recess goes, as a share of a cell's height. */
  recess?: number;
  renderOrder?: number;
  /** Kept from the reference. Neither does anything here: a shape placed by its own vertex
   * shader would cast its unplaced mesh's shadow, not the comb's. */
  castShadow?: boolean;
  receiveShadow?: boolean;
  name?: string | null;
}

/** Every key `LatticeGrowth.update()` reads. */
export function latticeGrowthParams() {
  return {
    // The structure: changing any of these grows the comb again.
    cells: 120, // cells to try for, a whole number
    seed: 0, // the growth's dice
    drift: 0.16, // turns of lattice drift a child may take from its parent
    refuse: 0.94, // lattice units: candidates closer than this to a placed cell are refused
    climb: 0.15, // 0..1: how readily it starts a new layer instead of spreading
    outward: 0.55, // 0..1: how much it prefers candidates further from the seed
    layers: 4, // the most stacked layers, a whole number

    // The metres.
    pitch: 0.34, // between the centres of neighbouring cells
    cellRadius: 0.2, // one cell's circumradius
    sizeJitter: 0.12, // plus or minus a share, on height and radius
    heightBase: 0.22, // a cell's height far from the seed
    heightPeak: 1.1, // and at the seed
    heightFalloff: 5, // lattice units over which the one falls to the other
    layerHeight: 0.26, // between stacked layers
    baseY: 0, // the floor the comb stands on
    rise: 0.35, // metres a cell climbs out of the floor as it lands

    // The clock.
    stagger: 0.012, // seconds between one cell and the next
    growTime: 0.22, // seconds a cell takes to land
    overshoot: 0.28, // the share it overshoots by on the way
    retract: 1, // 1 fully built, 0 fully withdrawn

    // The look.
    tintRadius: 7, // lattice units over which the gradient is walked
    tintJitter: 0.14,
    wrap: 0.45, // 0 a hard terminator, 1 fully wrapped
    rimPow: 3.2,
    rimGain: 0.5,
    sheenPow: 42,
    sheenGain: 0.6,
    coreGlow: 0.7, // how hot the recess is
    flashGain: 1.4,
    glow: 1.0,

    // Colour: none worked out from another.
    combA: "#e8d27a" as Colour,
    combB: "#c8a03c" as Colour,
    combC: "#8a6218" as Colour,
    combD: "#3a2a10" as Colour,
    coreColor: "#ffd24a" as Colour,
    rimColor: "#fff0b0" as Colour,
    sheenColor: "#fffbe8" as Colour,
    flashColor: "#fff6c8" as Colour,
  };
}

export type LatticeGrowthParams = ReturnType<typeof latticeGrowthParams>;

const LATTICE_DEFAULTS = latticeGrowthParams();

/** A comb: cells building outward from a seed, each one on the lattice its own parent defined,
 * each landing on its own staggered clock. One draw call however many cells.
 *
 * It is not a hex grid filled by radius. Each cell carries its own lattice frame, inherited from
 * its parent and turned by up to `drift` of a turn; a child buds one lattice unit away along one
 * of its parent's six directions. Locally the packing is exactly hexagonal, but two branches that
 * went round opposite sides of a void come back out of register, and the candidate that lands
 * within `refuse` of a placed cell is thrown away. That refusal puts a seam where two growth
 * fronts met, a hole where three did, and gives the comb a jagged edge that follows its own
 * history. `refuse` and `drift` are one control: start at 0.94 and 0.16. */
export class LatticeGrowth {
  readonly capacity: number;
  readonly geometry: THREE.InstancedBufferGeometry;
  readonly material: THREE.Material;
  readonly mesh: THREE.Mesh;
  readonly shape: Shape;
  /** Cells that survived the refusal. */
  cells = 0;

  // Per cell: its place in lattice units and its layer; and its turn (a share of a turn), its
  // number in the build order, its dice and its distance from the seed.
  private readonly place: THREE.InstancedBufferAttribute;
  private readonly info: THREE.InstancedBufferAttribute;
  // The structure, all without units.
  private readonly _x: Float32Array;
  private readonly _z: Float32Array;
  private readonly _layer: Int32Array;
  private readonly _turn: Float32Array;
  private readonly _rad: Float32Array;
  /** The refusal's spatial hash: the last cell put in each bucket, and the one before each. */
  private readonly _head = new Int32Array(LATTICE_BUCKETS);
  private readonly _next: Int32Array;
  private readonly structure = { cells: -1, seed: NaN, drift: NaN, refuse: NaN, climb: NaN, outward: NaN, layers: -1 };
  private readonly _p = latticeGrowthParams();

  constructor(parent: ShapeHost, options: LatticeGrowthOptions = {}) {
    this.capacity = Math.max(1, Math.round(options.capacity ?? 192));
    const cell = buildCombCell(options.sides ?? 6, options.wall ?? 0.24, options.recess ?? 0.62);

    const geometry = new THREE.InstancedBufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(cell.position, 3));
    geometry.setAttribute("fx0", new THREE.BufferAttribute(cell.normal, 4));
    geometry.setIndex(new THREE.BufferAttribute(cell.index, 1));
    this.place = new THREE.InstancedBufferAttribute(new Float32Array(this.capacity * 4), 4);
    this.info = new THREE.InstancedBufferAttribute(new Float32Array(this.capacity * 4), 4);
    geometry.setAttribute("fx1", this.place);
    geometry.setAttribute("fx2", this.info);
    geometry.instanceCount = 0;
    // Placed by the shader: its own bounds mean nothing.
    geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    this.geometry = geometry;

    this.shape = parent.shape({
      name: options.name ?? "LatticeGrowth",
      source: latticeWesl,
      includes: [colonyWesl],
      geometry,
      blend: "opaque",
      doubleSided: true,
      depthWrite: true,
      uniforms: {
        uAnchor: new THREE.Vector3(), uAxisX: new THREE.Vector3(1, 0, 0), uAxisZ: new THREE.Vector3(0, 0, 1), uNow: 0,
        uCellPitch: 0.32, uCellRadius: 0.19, uSizeJitter: 0.12, uHeightBase: 0.2, uHeightPeak: 1, uHeightFalloff: 5, uLayerHeight: 0.25, uBaseY: 0, uRise: 0.3,
        uStagger: 0.012, uGrowTime: 0.22, uOvershoot: 0.25, uRetract: 1,
        uCombA: new THREE.Color("#e8d27a"), uCombB: new THREE.Color("#c8a03c"), uCombC: new THREE.Color("#8a6218"), uCombD: new THREE.Color("#3a2a10"),
        uCoreColor: new THREE.Color("#ffd24a"), uRimColor: new THREE.Color("#fff0b0"), uSheenColor: new THREE.Color("#fffbe8"), uFlashColor: new THREE.Color("#fff6c8"),
        uTintRadius: 7, uTintJitter: 0.14, uWrap: 0.45, uRimPow: 3.2, uRimGain: 0.5, uSheenPow: 42, uSheenGain: 0.6, uCoreGlow: 0.7, uFlashGain: 1.4, uGlow: 1, uGlobalGlow: 1,
      },
    });
    this.material = this.shape.material;
    this.mesh = this.shape.mesh;
    this.mesh.renderOrder = options.renderOrder ?? 2;
    this.mesh.castShadow = false;
    this.mesh.receiveShadow = false;
    this.mesh.visible = false;

    this._x = new Float32Array(this.capacity);
    this._z = new Float32Array(this.capacity);
    this._layer = new Int32Array(this.capacity);
    this._turn = new Float32Array(this.capacity);
    this._rad = new Float32Array(this.capacity);
    this._next = new Int32Array(this.capacity);
  }

  get uniforms(): Shape["u"] {
    return this.shape.u;
  }

  /** One, however many cells. */
  get drawCalls(): number {
    return 1;
  }

  /** Cells that survived the refusal (a spell's `instanceCount`). */
  get count(): number {
    return this.cells;
  }

  /** Hides the comb, ready for the next cast. */
  reset(): void {
    this.mesh.visible = false;
  }

  /** Where the comb sits and which way its lattice points. `anchor`: the seed cell, in metres.
   * `forward`: the lattice's second axis (the first is worked out from it), so a cast's direction
   * is the natural thing to pass; absent is +z. */
  setPlacement(anchor: THREE.Vector3, forward?: THREE.Vector3 | null): this {
    const u = this.shape.u;
    u.uAnchor.value.copy(anchor);
    _v0.copy(forward ?? _v1.set(0, 0, 1));
    _v0.y = 0;
    if (_v0.lengthSq() < 1e-8) _v0.set(0, 0, 1);
    _v0.normalize();
    u.uAxisZ.value.copy(_v0);
    u.uAxisX.value.set(_v0.z, 0, -_v0.x);
    return this;
  }

  private bucket(ix: number, iz: number, layer: number): number {
    return (((ix * 73856093) ^ (iz * 19349663) ^ (layer * 83492791)) >>> 0) & (LATTICE_BUCKETS - 1);
  }

  /** Whether a candidate lands on top of something already placed. */
  private refused(x: number, z: number, layer: number, refuse: number): boolean {
    const r2 = refuse * refuse;
    const cx = Math.floor(x);
    const cz = Math.floor(z);
    for (let dx = -1; dx <= 1; dx++) {
      for (let dz = -1; dz <= 1; dz++) {
        let i = this._head[this.bucket(cx + dx, cz + dz, layer)];
        while (i >= 0) {
          if (this._layer[i] === layer) {
            const ex = this._x[i] - x;
            const ez = this._z[i] - z;
            if (ex * ex + ez * ez < r2) return true;
          }
          i = this._next[i];
        }
      }
    }
    return false;
  }

  /** Runs the growth: lattice coordinates and nothing else. */
  private grow(count: number, seed: number, drift: number, refuse: number, climb: number, outward: number, layers: number): void {
    this._head.fill(-1);

    const put = (x: number, z: number, layer: number, turn: number, n: number): void => {
      this._x[n] = x;
      this._z[n] = z;
      this._layer[n] = layer;
      this._turn[n] = turn;
      this._rad[n] = Math.hypot(x, z);
      const b = this.bucket(Math.floor(x), Math.floor(z), layer);
      this._next[n] = this._head[b];
      this._head[b] = n;
    };

    put(0, 0, 0, hash11(seed * 3.7) * drift, 0);
    let n = 1;

    // A breadth-first frontier: the parent moves on only when it has budded BRANCH times or is
    // enclosed, which keeps the frontier a ring. Taking the newest cell as the parent every time
    // grows a single chain. One child a parent gives a spiral, six a disc with no history in it;
    // three leaves the lobes.
    const BRANCH = 3;
    let head = 0;
    let budded = 0;
    const budget = count * 16;
    for (let attempt = 0; attempt < budget && n < count; attempt++) {
      // The frontier can run out before the count is met when refusals are dense: the interior
      // tries again.
      if (head >= n) {
        head = 0;
        budded = 0;
      }
      const parent = head;
      const px = this._x[parent];
      const pz = this._z[parent];
      const pl = this._layer[parent];
      const pt = this._turn[parent];
      const plen = Math.hypot(px, pz);

      let best = -1e9;
      let bx = 0;
      let bz = 0;
      let bl = 0;
      let bt = 0;
      let found = false;
      for (let k = 0; k < 7; k++) {
        let cx: number;
        let cz: number;
        let cl: number;
        let ct: number;
        let score: number;
        if (k === 6) {
          if (climb <= 0 || pl + 1 >= layers) continue;
          cx = px;
          cz = pz;
          cl = pl + 1;
          ct = pt;
          // Climbing competes with spreading, so a blocked front goes up on its own.
          score = hash11(seed + parent * 5.13 + 77.1) * 0.5 + climb * 2 - 1;
        } else {
          // The child's frame is its parent's, turned: there is no lattice of the world's here.
          const turn = pt + (hash11(seed + n * 7.13 + k * 2.71) - 0.5) * drift;
          const a = (k / 6 + pt) * TAU;
          cx = px + Math.cos(a);
          cz = pz + Math.sin(a);
          cl = pl;
          ct = turn;
          const radial = Math.hypot(cx, cz) - plen;
          score = hash11(seed + parent * 13.77 + k * 4.31) + outward * radial;
        }
        if (score <= best) continue;
        if (this.refused(cx, cz, cl, refuse)) continue;
        best = score;
        bx = cx;
        bz = cz;
        bl = cl;
        bt = ct;
        found = true;
      }

      if (!found) {
        // Every direction refused: this cell is enclosed and will never bud.
        head++;
        budded = 0;
        continue;
      }
      put(bx, bz, bl, bt, n);
      n++;
      budded++;
      if (budded >= BRANCH) {
        head++;
        budded = 0;
      }
    }

    this.cells = n;
    const place = this.place.array;
    const info = this.info.array;
    for (let i = 0; i < n; i++) {
      place[i * 4] = this._x[i];
      place[i * 4 + 1] = this._z[i];
      place[i * 4 + 2] = this._layer[i];
      info[i * 4] = this._turn[i];
      // The number in the build order: the stagger multiplies it.
      info[i * 4 + 1] = i;
      info[i * 4 + 2] = hash11(seed + i * 1.913 + 0.37);
      info[i * 4 + 3] = this._rad[i];
    }
    this.place.needsUpdate = true;
    this.info.needsUpdate = true;
    this.geometry.instanceCount = n;
  }

  /** Gives the shader this frame's settings (every key falls back to `latticeGrowthParams()`
   * where it's absent), growing the comb again first if its structure changed. `now`: seconds the
   * build has been running (the stagger is measured against it). */
  update(now: number, params?: Partial<LatticeGrowthParams> | null): void {
    const p = resolve(this._p, LATTICE_DEFAULTS, params);

    const count = clamp(Math.round(p.cells), 1, this.capacity);
    const layers = Math.max(1, Math.round(p.layers));
    const s = this.structure;
    if (s.cells !== count || s.seed !== p.seed || s.drift !== p.drift || s.refuse !== p.refuse || s.climb !== p.climb || s.outward !== p.outward || s.layers !== layers) {
      s.cells = count;
      s.seed = p.seed;
      s.drift = p.drift;
      s.refuse = p.refuse;
      s.climb = p.climb;
      s.outward = p.outward;
      s.layers = layers;
      this.grow(count, p.seed, Math.max(p.drift, 0), Math.max(p.refuse, 0.01), saturate(p.climb), p.outward, layers);
    }

    const u = this.shape.u;
    u.uNow.value = now;
    u.uCellPitch.value = p.pitch;
    u.uCellRadius.value = p.cellRadius;
    u.uSizeJitter.value = p.sizeJitter;
    u.uHeightBase.value = p.heightBase;
    u.uHeightPeak.value = p.heightPeak;
    u.uHeightFalloff.value = p.heightFalloff;
    u.uLayerHeight.value = p.layerHeight;
    u.uBaseY.value = p.baseY;
    u.uRise.value = p.rise;
    u.uStagger.value = p.stagger;
    u.uGrowTime.value = p.growTime;
    u.uOvershoot.value = p.overshoot;
    u.uRetract.value = p.retract;
    u.uTintRadius.value = p.tintRadius;
    u.uTintJitter.value = p.tintJitter;
    u.uWrap.value = p.wrap;
    u.uRimPow.value = p.rimPow;
    u.uRimGain.value = p.rimGain;
    u.uSheenPow.value = p.sheenPow;
    u.uSheenGain.value = p.sheenGain;
    u.uCoreGlow.value = p.coreGlow;
    u.uFlashGain.value = p.flashGain;
    u.uGlow.value = p.glow;
    u.uGlobalGlow.value = settings.global.glow;
    copyPicker(u.uCombA.value, p.combA);
    copyPicker(u.uCombB.value, p.combB);
    copyPicker(u.uCombC.value, p.combC);
    copyPicker(u.uCombD.value, p.combD);
    copyPicker(u.uCoreColor.value, p.coreColor);
    copyPicker(u.uRimColor.value, p.rimColor);
    copyPicker(u.uSheenColor.value, p.sheenColor);
    copyPicker(u.uFlashColor.value, p.flashColor);

    this.mesh.visible = this.cells > 0 && p.retract > 0 && p.cellRadius > 0;
  }

  /** Where cell `index` stands (the spell's space), for an emitter, a light or a decal: from the
   * same numbers the shader reads, so it lands on the cell. `p`: what `update()` was given.
   * `height`: 0 the cell's base, 1 its rim. */
  cellPoint(index: number, p: Partial<LatticeGrowthParams>, out: THREE.Vector3, height = 1): THREE.Vector3 {
    const i = clamp(Math.round(index), 0, Math.max(0, this.cells - 1));
    const u = this.shape.u;
    const pitch = p.pitch ?? LATTICE_DEFAULTS.pitch;
    const far = saturate(this._rad[i] / Math.max(p.heightFalloff ?? LATTICE_DEFAULTS.heightFalloff, 0.01));
    const peak = p.heightPeak ?? LATTICE_DEFAULTS.heightPeak;
    const base = p.heightBase ?? LATTICE_DEFAULTS.heightBase;
    const h = peak * (1 - far) + base * far;
    out.copy(u.uAnchor.value).addScaledVector(u.uAxisX.value, this._x[i] * pitch).addScaledVector(u.uAxisZ.value, this._z[i] * pitch);
    out.y = (p.baseY ?? LATTICE_DEFAULTS.baseY) + this._layer[i] * (p.layerHeight ?? LATTICE_DEFAULTS.layerHeight) + h * height;
    return out;
  }

  dispose(): void {
    this.mesh.removeFromParent();
    this.geometry.dispose();
    this.material.dispose();
  }
}

// ---------------------------------------------------------------------------------------------
// 4. A dome of plates: shell tessellation
// ---------------------------------------------------------------------------------------------

/** The most corners a plate's polygon may have. A Voronoi cell over a Fibonacci half sphere is
 * nearly always a hexagon; twelve is plenty of headroom. Every plate takes the same number of
 * vertices whatever its real side count: unused ones sit on the last real corner and draw as
 * triangles with no area. */
const MAX_PLATE_SIDES = 12;

/** Vertices a plate: two fan centres, two rims, four a side wall. */
const PLATE_VERTS = 2 + 6 * MAX_PLATE_SIDES;

/** Indices a plate: two fans and a quad a side. */
const PLATE_INDICES = 12 * MAX_PLATE_SIDES;

/** How far out the polygon each cell starts as reaches, before any clipping: several times any
 * real cell's reach, so it never contributes an edge of its own. */
const PLATE_SEED_RADIUS = 2.2;

export interface PlateShellOptions {
  /** The most plates it will ever hold (12..400). */
  capacity?: number;
  renderOrder?: number;
  /** Kept from the reference. Neither does anything here: a shape placed by its own vertex
   * shader would cast its unplaced mesh's shadow, not the dome's. */
  castShadow?: boolean;
  receiveShadow?: boolean;
  name?: string | null;
}

/** Every key `PlateShell.update()` reads. */
export function plateShellParams() {
  return {
    // The tessellation: changing any of these cuts the dome again.
    sites: 46, // plates, a whole number, at least 12
    seed: 0,
    jitter: 0.35, // wobble on the Fibonacci sites: 0 is too regular

    // The metres.
    radiusX: 3.2,
    radiusY: 2.4, // a dome is squatter than a half sphere
    radiusZ: 3.2,
    thickness: 0.12, // metres a plate is thick, inward
    seam: 0.045, // 0..1: how far the rim is drawn in toward the plate's centre
    flyOut: 2.6, // metres a plate starts out from where it locks
    tumbleSpin: 1.9, // radians it starts turned about its own axis
    tumbleSwing: 1.1, // radians it starts tipped off the dome

    // The clock.
    stagger: 0.013, // seconds between one plate locking and the next
    lockTime: 0.34, // seconds one takes to arrive
    orderScatter: 0.3, // 0 they lock from the ground up, 1 at random
    retract: 1, // 1 the dome is closed, 0 it is gone

    // The look.
    tintHeight: 0.85, // how much of the gradient the dome's height walks
    tintJitter: 0.16,
    wrap: 0.35,
    rimPow: 3.0,
    rimGain: 0.65,
    sheenPow: 56,
    sheenGain: 0.9,
    seamGlow: 0.35, // how hot the side walls are
    arriveGain: 1.6, // the flash as a plate locks
    glow: 1.0,

    // Colour: none worked out from another.
    plateA: "#5a4a22" as Colour,
    plateB: "#8a7028" as Colour,
    plateC: "#c8a83c" as Colour,
    plateD: "#e8d888" as Colour,
    rimColor: "#fff2c0" as Colour,
    sheenColor: "#ffffff" as Colour,
    seamColor: "#ffb43a" as Colour,
    arriveColor: "#fff0b8" as Colour,
  };
}

export type PlateShellParams = ReturnType<typeof plateShellParams>;

const SHELL_DEFAULTS = plateShellParams();

/** A dome made of interlocking chitin plates: a Voronoi tessellation of a half sphere, each cell a
 * solid plate with a rim and a side wall, each flying in from outside and locking against its
 * neighbours. One draw call however many plates.
 *
 * Why the seams are exact: two points on a unit sphere are equally far from a third exactly when
 * the third lies on the plane through the origin whose normal is their difference. So a cell is
 * an intersection of half-spaces through the origin and can be cut by ordinary polygon clipping:
 * start each cell as a wide polygon in the tangent plane at its site, clip it by one plane for
 * every other site, and put what survives back on the sphere. The edge cell i gets from the plane
 * between i and j lies in the same plane cell j gets, cut by the same third planes, so two plates
 * that meet at a seam share their corners. The ground line is one more plane through the origin
 * (y >= 0).
 *
 * Let it finish, and keep `seam` small: everything this is worth is in the last tenth of a
 * second, when the last plates drop into holes exactly their own shape. */
export class PlateShell {
  readonly capacity: number;
  readonly geometry: THREE.BufferGeometry;
  readonly material: THREE.Material;
  readonly mesh: THREE.Mesh;
  readonly shape: Shape;
  /** Plates in the tessellation. */
  plates = 0;

  // Per vertex: its corner on the unit sphere (the position), its plate's centre, its face's
  // normal, its face (side, rim, side wall) and its plate (two places in the order, dice).
  private readonly aDir: THREE.BufferAttribute;
  private readonly aCentre: THREE.BufferAttribute;
  private readonly aNrm: THREE.BufferAttribute;
  private readonly aFace: THREE.BufferAttribute;
  private readonly aPlate: THREE.BufferAttribute;
  // The tessellation: the sites, each live plate's centre, its corners and how many are real.
  private readonly _sites: Float32Array;
  private readonly _centres: Float32Array;
  private readonly _poly: Float32Array;
  private readonly _polyCount: Int32Array;
  // The clipper's two scratch polygons, and the vertices each holds.
  private readonly _slots = MAX_PLATE_SIDES * 4;
  private readonly _clipA = new Float32Array(MAX_PLATE_SIDES * 4 * 3);
  private readonly _clipB = new Float32Array(MAX_PLATE_SIDES * 4 * 3);
  private readonly structure = { sites: -1, seed: NaN, jitter: NaN };
  private readonly _p = plateShellParams();

  constructor(parent: ShapeHost, options: PlateShellOptions = {}) {
    this.capacity = clamp(Math.round(options.capacity ?? 64), 12, 400);

    const verts = this.capacity * PLATE_VERTS;
    this.aDir = new THREE.BufferAttribute(new Float32Array(verts * 3), 3);
    this.aCentre = new THREE.BufferAttribute(new Float32Array(verts * 4), 4);
    this.aNrm = new THREE.BufferAttribute(new Float32Array(verts * 4), 4);
    this.aFace = new THREE.BufferAttribute(new Float32Array(verts * 4), 4);
    this.aPlate = new THREE.BufferAttribute(new Float32Array(verts * 4), 4);

    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", this.aDir);
    geometry.setAttribute("fx0", this.aCentre);
    geometry.setAttribute("fx1", this.aNrm);
    geometry.setAttribute("fx2", this.aFace);
    geometry.setAttribute("fx3", this.aPlate);

    // The index never changes: every plate has the same layout of vertices, and the corners a
    // plate doesn't use sit on its last real one.
    const M = MAX_PLATE_SIDES;
    const index = new Uint16Array(this.capacity * PLATE_INDICES);
    let o = 0;
    for (let p = 0; p < this.capacity; p++) {
      const base = p * PLATE_VERTS;
      const outerCentre = base;
      const outerRim = base + 1;
      const innerCentre = base + 1 + M;
      const innerRim = base + 2 + M;
      const wall = base + 2 + 2 * M;
      for (let j = 0; j < M; j++) {
        const jn = (j + 1) % M;
        // The outer face, wound to face away from the dome's centre; the inner the other way.
        index[o++] = outerCentre;
        index[o++] = outerRim + j;
        index[o++] = outerRim + jn;
        index[o++] = innerCentre;
        index[o++] = innerRim + jn;
        index[o++] = innerRim + j;
        // The side wall: four vertices of its own, so it has its own normal.
        const w = wall + j * 4;
        index[o++] = w;
        index[o++] = w + 1;
        index[o++] = w + 2;
        index[o++] = w;
        index[o++] = w + 2;
        index[o++] = w + 3;
      }
    }
    geometry.setIndex(new THREE.BufferAttribute(index, 1));
    geometry.setDrawRange(0, 0);
    geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    this.geometry = geometry;

    this.shape = parent.shape({
      name: options.name ?? "PlateShell",
      source: shellWesl,
      includes: [colonyWesl],
      geometry,
      blend: "opaque",
      // Only a plate's outside is drawn, as in the reference.
      doubleSided: false,
      depthWrite: true,
      uniforms: {
        uAnchor: new THREE.Vector3(), uAxisX: new THREE.Vector3(1, 0, 0), uAxisZ: new THREE.Vector3(0, 0, 1), uNow: 0,
        uRadius: new THREE.Vector3(3, 2.2, 3), uThickness: 0.12, uSeam: 0.05, uFlyOut: 2.4, uTumbleSpin: 1.8, uTumbleSwing: 1.1,
        uStagger: 0.014, uLockTime: 0.34, uOrderScatter: 0.3, uRetract: 1,
        uPlateA: new THREE.Color("#5a4a22"), uPlateB: new THREE.Color("#8a7028"), uPlateC: new THREE.Color("#c8a83c"), uPlateD: new THREE.Color("#e8d888"),
        uRimColor: new THREE.Color("#fff2c0"), uSheenColor: new THREE.Color("#ffffff"), uSeamColor: new THREE.Color("#ffb43a"), uArriveColor: new THREE.Color("#fff0b8"),
        uTintHeight: 0.85, uTintJitter: 0.16, uWrap: 0.35, uRimPow: 3, uRimGain: 0.65, uSheenPow: 56, uSheenGain: 0.9, uSeamGlow: 0.35, uArriveGain: 1.6, uGlow: 1, uGlobalGlow: 1,
      },
    });
    this.material = this.shape.material;
    this.mesh = this.shape.mesh;
    this.mesh.renderOrder = options.renderOrder ?? 2;
    this.mesh.castShadow = false;
    this.mesh.receiveShadow = false;
    this.mesh.visible = false;

    this._sites = new Float32Array(this.capacity * 3);
    this._centres = new Float32Array(this.capacity * 3);
    this._poly = new Float32Array(this.capacity * MAX_PLATE_SIDES * 3);
    this._polyCount = new Int32Array(this.capacity);
  }

  get uniforms(): Shape["u"] {
    return this.shape.u;
  }

  /** One, however many plates. */
  get drawCalls(): number {
    return 1;
  }

  /** Plates in the tessellation (a spell's `instanceCount`). */
  get count(): number {
    return this.plates;
  }

  /** Hides the dome, ready for the next cast. */
  reset(): void {
    this.mesh.visible = false;
  }

  /** Where the dome stands (its base is at `anchor.y`) and which way its z axis points (absent:
   * +z). */
  setPlacement(anchor: THREE.Vector3, forward?: THREE.Vector3 | null): this {
    const u = this.shape.u;
    u.uAnchor.value.copy(anchor);
    _v0.copy(forward ?? _v1.set(0, 0, 1));
    _v0.y = 0;
    if (_v0.lengthSq() < 1e-8) _v0.set(0, 0, 1);
    _v0.normalize();
    u.uAxisZ.value.copy(_v0);
    u.uAxisX.value.set(_v0.z, 0, -_v0.x);
    return this;
  }

  /** Clips a polygon by the half-space `dot(x, m) <= 0`, whose plane passes through the origin
   * (Sutherland-Hodgman, in 3D). Returns how many vertices it wrote to `dst`. */
  private clip(src: Float32Array, n: number, dst: Float32Array, mx: number, my: number, mz: number): number {
    let out = 0;
    for (let a = 0; a < n; a++) {
      const b = (a + 1) % n;
      const ax = src[a * 3];
      const ay = src[a * 3 + 1];
      const az = src[a * 3 + 2];
      const bx = src[b * 3];
      const by = src[b * 3 + 1];
      const bz = src[b * 3 + 2];
      const da = ax * mx + ay * my + az * mz;
      const db = bx * mx + by * my + bz * mz;
      const keepA = da <= 0;
      if (keepA && out < this._slots) {
        dst[out * 3] = ax;
        dst[out * 3 + 1] = ay;
        dst[out * 3 + 2] = az;
        out++;
      }
      if (keepA !== db <= 0 && out < this._slots) {
        // The crossing point: both cells that share this plane work it out from the same two
        // ends.
        const t = da / (da - db);
        dst[out * 3] = ax + (bx - ax) * t;
        dst[out * 3 + 1] = ay + (by - ay) * t;
        dst[out * 3 + 2] = az + (bz - az) * t;
        out++;
      }
    }
    return out;
  }

  /** Cuts the dome: `sites` plates (at least 12) from `seed`, with `jitter` of wobble on the
   * Fibonacci sites. `update()` calls it when any of the three changed. Returns the plates made. */
  tessellate(sites: number, seed: number, jitter: number): number {
    const n = clamp(Math.round(sites), 12, this.capacity);
    const S = this._sites;

    // The sites: a Fibonacci half sphere. Point i of n is at height (i + 0.5) / n, which spreads
    // area evenly because a sphere's area is even in height. A jittered lattice, not a random
    // scatter: random points clump, and a clumped Voronoi gives one plate the size of four.
    for (let i = 0; i < n; i++) {
      const y = (i + 0.5) / n;
      const r = Math.sqrt(Math.max(1 - y * y, 0));
      const phi = i * GOLDEN_ANGLE + seed;
      let x = Math.cos(phi) * r;
      let z = Math.sin(phi) * r;
      let yy = y;
      if (jitter > 0) {
        const j = jitter / Math.sqrt(n);
        x += (hash11(seed + i * 3.71) - 0.5) * 2 * j;
        yy += (hash11(seed + i * 7.13 + 5.1) - 0.5) * 2 * j;
        z += (hash11(seed + i * 11.9 + 9.7) - 0.5) * 2 * j;
        // A site jittered under the ground line would own a cell the clip throws away whole, so
        // it's folded back up.
        yy = Math.abs(yy);
      }
      const len = Math.hypot(x, yy, z) || 1;
      S[i * 3] = x / len;
      S[i * 3 + 1] = yy / len;
      S[i * 3 + 2] = z / len;
    }

    // One cell at a time.
    let live = 0;
    for (let i = 0; i < n; i++) {
      const sx = S[i * 3];
      const sy = S[i * 3 + 1];
      const sz = S[i * 3 + 2];

      // A tangent basis at the site, and an octagon out at the seed radius.
      _v0.set(sx, sy, sz);
      _v1.set(0, 1, 0);
      if (Math.abs(sy) > 0.9) _v1.set(1, 0, 0);
      _v2.crossVectors(_v1, _v0).normalize();
      _v3.crossVectors(_v0, _v2).normalize();

      let src = this._clipA;
      let dst = this._clipB;
      let count = 8;
      for (let k = 0; k < 8; k++) {
        const a = (k / 8) * TAU;
        src[k * 3] = sx + (_v2.x * Math.cos(a) + _v3.x * Math.sin(a)) * PLATE_SEED_RADIUS;
        src[k * 3 + 1] = sy + (_v2.y * Math.cos(a) + _v3.y * Math.sin(a)) * PLATE_SEED_RADIUS;
        src[k * 3 + 2] = sz + (_v2.z * Math.cos(a) + _v3.z * Math.sin(a)) * PLATE_SEED_RADIUS;
      }

      for (let j = 0; j < n && count >= 3; j++) {
        if (j === i) continue;
        count = this.clip(src, count, dst, S[j * 3] - sx, S[j * 3 + 1] - sy, S[j * 3 + 2] - sz);
        const swap = src;
        src = dst;
        dst = swap;
      }
      // The ground line: one more plane through the origin, so the dome's rim is as exact as
      // every other seam.
      if (count >= 3) {
        count = this.clip(src, count, dst, 0, -1, 0);
        const swap = src;
        src = dst;
        dst = swap;
      }

      if (count < 3) {
        this._polyCount[live] = 0;
        continue;
      }

      const k = Math.min(count, MAX_PLATE_SIDES);
      let cx = 0;
      let cy = 0;
      let cz = 0;
      for (let v = 0; v < k; v++) {
        const px = src[v * 3];
        const py = src[v * 3 + 1];
        const pz = src[v * 3 + 2];
        const len = Math.hypot(px, py, pz) || 1;
        const base = (live * MAX_PLATE_SIDES + v) * 3;
        this._poly[base] = px / len;
        this._poly[base + 1] = py / len;
        this._poly[base + 2] = pz / len;
        cx += px / len;
        cy += py / len;
        cz += pz / len;
      }
      const clen = Math.hypot(cx, cy, cz) || 1;
      this._centres[live * 3] = cx / clen;
      this._centres[live * 3 + 1] = cy / clen;
      this._centres[live * 3 + 2] = cz / clen;
      this._polyCount[live] = k;
      live++;
    }

    this.plates = live;
    this.writeVertices(seed);
    this.geometry.setDrawRange(0, live * PLATE_INDICES);
    return live;
  }

  /** Writes every live plate's vertices from the tessellation. */
  private writeVertices(seed: number): void {
    const M = MAX_PLATE_SIDES;
    const dir = this.aDir.array;
    const cen = this.aCentre.array;
    const nrm = this.aNrm.array;
    const face = this.aFace.array;
    const plate = this.aPlate.array;

    for (let p = 0; p < this.plates; p++) {
      const k = this._polyCount[p];
      const base = p * PLATE_VERTS;
      const ccx = this._centres[p * 3];
      const ccy = this._centres[p * 3 + 1];
      const ccz = this._centres[p * 3 + 2];
      const dice = hash11(seed + p * 2.713 + 0.91);
      // The base plates lock first: a dome that closes from the ground up is being built, one
      // that closes from the top down is being dropped on you.
      const orderY = 1 - clamp(ccy, 0, 1);
      const orderHash = hash11(seed + p * 5.317 + 13.3);

      const put = (slot: number, dx: number, dy: number, dz: number, nx: number, ny: number, nz: number, side: number, rim: number, wall: number): void => {
        const v = base + slot;
        dir[v * 3] = dx;
        dir[v * 3 + 1] = dy;
        dir[v * 3 + 2] = dz;
        cen[v * 4] = ccx;
        cen[v * 4 + 1] = ccy;
        cen[v * 4 + 2] = ccz;
        nrm[v * 4] = nx;
        nrm[v * 4 + 1] = ny;
        nrm[v * 4 + 2] = nz;
        face[v * 4] = side;
        face[v * 4 + 1] = rim;
        face[v * 4 + 2] = wall;
        plate[v * 4] = orderY;
        plate[v * 4 + 1] = orderHash;
        plate[v * 4 + 2] = dice;
      };

      // The fan centres. The outer face's normal is the plate's own centre at every vertex, not
      // the vertex's direction: a flat normal over a curved position is what makes the dome read
      // as panels.
      put(0, ccx, ccy, ccz, ccx, ccy, ccz, 0, 0, 0);
      put(1 + M, ccx, ccy, ccz, -ccx, -ccy, -ccz, 1, 0, 0);

      for (let j = 0; j < M; j++) {
        // Vertices past the real side count sit on the last real corner.
        const a = Math.min(j, k - 1);
        const ax = this._poly[(p * M + a) * 3];
        const ay = this._poly[(p * M + a) * 3 + 1];
        const az = this._poly[(p * M + a) * 3 + 2];
        put(1 + j, ax, ay, az, ccx, ccy, ccz, 0, 1, 0);
        put(2 + M + j, ax, ay, az, -ccx, -ccy, -ccz, 1, 1, 0);
      }

      for (let j = 0; j < M; j++) {
        // Real edges are (j, j + 1), the last going back to 0; the spare ones have both ends on
        // the last real corner and vanish.
        const j0 = Math.min(j, k - 1);
        const j1 = j + 1 < k ? j + 1 : j + 1 === k ? 0 : j0;
        const ax = this._poly[(p * M + j0) * 3];
        const ay = this._poly[(p * M + j0) * 3 + 1];
        const az = this._poly[(p * M + j0) * 3 + 2];
        const bx = this._poly[(p * M + j1) * 3];
        const by = this._poly[(p * M + j1) * 3 + 1];
        const bz = this._poly[(p * M + j1) * 3 + 2];

        // The wall's outward normal: square to the edge and to the plate's own axis, turned to
        // face away from the plate's centre.
        _v0.set(bx - ax, by - ay, bz - az);
        _v1.set(ccx, ccy, ccz);
        _v2.crossVectors(_v0, _v1);
        if (_v2.lengthSq() < 1e-12) _v2.set(ax - ccx, ay - ccy, az - ccz);
        _v2.normalize();
        _v3.set((ax + bx) * 0.5 - ccx, (ay + by) * 0.5 - ccy, (az + bz) * 0.5 - ccz);
        if (_v2.dot(_v3) < 0) _v2.multiplyScalar(-1);

        const w = 2 + 2 * M + j * 4;
        put(w, ax, ay, az, _v2.x, _v2.y, _v2.z, 0, 1, 1);
        put(w + 1, bx, by, bz, _v2.x, _v2.y, _v2.z, 0, 1, 1);
        put(w + 2, bx, by, bz, _v2.x, _v2.y, _v2.z, 1, 1, 1);
        put(w + 3, ax, ay, az, _v2.x, _v2.y, _v2.z, 1, 1, 1);
      }
    }

    this.aDir.needsUpdate = true;
    this.aCentre.needsUpdate = true;
    this.aNrm.needsUpdate = true;
    this.aFace.needsUpdate = true;
    this.aPlate.needsUpdate = true;
  }

  /** Gives the shader this frame's settings (every key falls back to `plateShellParams()` where
   * it's absent), cutting the dome again first if `sites`, `seed` or `jitter` changed. `now`:
   * seconds the build has been running (the lock stagger is measured against it). */
  update(now: number, params?: Partial<PlateShellParams> | null): void {
    const p = resolve(this._p, SHELL_DEFAULTS, params);

    const sites = clamp(Math.round(p.sites), 12, this.capacity);
    const s = this.structure;
    if (s.sites !== sites || s.seed !== p.seed || s.jitter !== p.jitter) {
      s.sites = sites;
      s.seed = p.seed;
      s.jitter = p.jitter;
      this.tessellate(sites, p.seed, Math.max(p.jitter, 0));
    }

    const u = this.shape.u;
    u.uNow.value = now;
    u.uRadius.value.set(p.radiusX, p.radiusY, p.radiusZ);
    u.uThickness.value = p.thickness;
    u.uSeam.value = p.seam;
    u.uFlyOut.value = p.flyOut;
    u.uTumbleSpin.value = p.tumbleSpin;
    u.uTumbleSwing.value = p.tumbleSwing;
    u.uStagger.value = p.stagger;
    u.uLockTime.value = p.lockTime;
    u.uOrderScatter.value = p.orderScatter;
    u.uRetract.value = p.retract;
    u.uTintHeight.value = p.tintHeight;
    u.uTintJitter.value = p.tintJitter;
    u.uWrap.value = p.wrap;
    u.uRimPow.value = p.rimPow;
    u.uRimGain.value = p.rimGain;
    u.uSheenPow.value = p.sheenPow;
    u.uSheenGain.value = p.sheenGain;
    u.uSeamGlow.value = p.seamGlow;
    u.uArriveGain.value = p.arriveGain;
    u.uGlow.value = p.glow;
    u.uGlobalGlow.value = settings.global.glow;
    copyPicker(u.uPlateA.value, p.plateA);
    copyPicker(u.uPlateB.value, p.plateB);
    copyPicker(u.uPlateC.value, p.plateC);
    copyPicker(u.uPlateD.value, p.plateD);
    copyPicker(u.uRimColor.value, p.rimColor);
    copyPicker(u.uSheenColor.value, p.sheenColor);
    copyPicker(u.uSeamColor.value, p.seamColor);
    copyPicker(u.uArriveColor.value, p.arriveColor);

    this.mesh.visible = this.plates > 0 && p.retract > 0;
  }

  /** 0..1 of the dome that has locked, `now` seconds into the build: what a spell asks to know
   * when to fire the impact. `p`: what `update()` was given. */
  progress(now: number, p: Partial<PlateShellParams>): number {
    const stagger = p.stagger ?? SHELL_DEFAULTS.stagger;
    const lock = Math.max(p.lockTime ?? SHELL_DEFAULTS.lockTime, 1e-3);
    const span = Math.max(this.plates - 1, 1) * stagger + lock;
    return saturate(now / span);
  }

  /** Where plate `index`'s centre locks (the spell's space), for a light, an emitter or a decal.
   * The fly-in is left out: this is where the plate is going. */
  plateCentre(index: number, p: Partial<PlateShellParams>, out: THREE.Vector3): THREE.Vector3 {
    const i = clamp(Math.round(index), 0, Math.max(0, this.plates - 1));
    const u = this.shape.u;
    const rx = (p.radiusX ?? SHELL_DEFAULTS.radiusX) * this._centres[i * 3];
    const ry = (p.radiusY ?? SHELL_DEFAULTS.radiusY) * this._centres[i * 3 + 1];
    const rz = (p.radiusZ ?? SHELL_DEFAULTS.radiusZ) * this._centres[i * 3 + 2];
    out.copy(u.uAnchor.value).addScaledVector(u.uAxisX.value, rx).addScaledVector(u.uAxisZ.value, rz);
    out.y += ry;
    return out;
  }

  dispose(): void {
    this.mesh.removeFromParent();
    this.geometry.dispose();
    this.material.dispose();
  }
}
