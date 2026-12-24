// The spells' shared geometry, made in code (the reference's assets/ProceduralGeometry.js and
// effects/RibbonGeometry.js): crystals and rocks, the parameter-space strips, tubes and discs
// that shaders bend into bolts and beams, and the ribbon laid along a line of points.
//
// Crystals and rocks are deterministic in their `seed`. A ribbon's per-vertex dice come from the
// cast's random numbers.
//
// What the reference kept in named attributes is in `fx0`..`fx3` here (four numbers each), as
// the spellbook's shaders read them:
//
//   bolt ribbon  position (t, side, 0)       fx0 (strand, 0, 0, 0), one an instance
//   beam tube    position (t, around, 0)     fx0 zeros
//   beam ring    position (band, around, 0)  fx0 (ring, 0, 0, 0), one an instance
//   ribbon       position in the world       fx0 (normal, dist)  fx1 (side, random, 0, 0)
//                                            fx2 (centre, 0)     fx3 (tangent, 0)

import * as THREE from "three/webgpu";
import { clamp, hash11, smoothstep } from "./math";
import { rand } from "./random";

const TAU = Math.PI * 2;

/* ---------------------------------------------------------------------- */
/* Crystal                                                                 */
/* ---------------------------------------------------------------------- */

/** Where a crystal's rings sit, as shares of the way to the tip. */
const RING_HEIGHTS = [0, 0.22, 0.5, 0.75, 0.92];

function profileRadius(t: number, taper: number): number {
  return taper + (1 - taper) * Math.pow(1 - t, 1.15);
}

export interface CrystalOptions {
  /** The same seed always gives the same crystal. */
  seed?: number;
  /** Facets around the prism (5 to 8 read best). */
  sides?: number;
  /** The tip's radius as a share of the base's. */
  taper?: number;
  /** How far facets are pushed off a clean prism. */
  roughness?: number;
  /** The sideways curve from base to tip. */
  bend?: number;
}

/** A closed solid as shared corners and triangles (wound to face outwards). */
export interface Solid {
  positions: number[];
  indices: number[];
}

/**
 * One ice crystal: a tapered, faceted, slightly bent prism. Its base ring is on y = 0 with a
 * radius of 0.5 and its tip is at y = 1, so footprint and height scale apart and `y` is how far
 * up the crystal a point is. The corners are the five rings (`facets` each), then the tip, then
 * the middle of the base.
 */
export function crystal({ seed = 1, sides = 6, taper = 0.13, roughness = 0.28, bend = 0.22 }: CrystalOptions = {}): Solid {
  const facets = Math.max(3, Math.round(sides));
  const tipRadius = Math.min(0.9, Math.max(0.01, taper));

  // One bend direction a crystal, so a field leans rather than every spike curving one way.
  const bendAngle = hash11(seed * 1.77) * TAU;
  const bendX = Math.cos(bendAngle);
  const bendZ = Math.sin(bendAngle);
  const axisOffset = (t: number) => bend * 0.5 * Math.pow(t, 1.6);

  // The angles are jittered once and shared by every ring, so facets stay straight edges.
  const angles: number[] = [];
  for (let i = 0; i < facets; i++) {
    const jitter = (hash11(seed * 3.13 + i * 7.7) - 0.5) * (TAU / facets) * 0.55 * roughness * 3;
    angles.push((i / facets) * TAU + jitter);
  }

  const positions: number[] = [];
  RING_HEIGHTS.forEach((t, ring) => {
    const baseR = profileRadius(t, tipRadius) * 0.5;
    const drift = axisOffset(t);
    const y = t + (hash11(seed * 5.9 + ring * 2.3) - 0.5) * 0.06 * roughness * (t > 0 ? 1 : 0);
    angles.forEach((angle, i) => {
      // Rounder where it leaves the ground, more ragged towards the tip.
      const wobble = 1 + (hash11(seed * 11.1 + ring * 13.7 + i * 3.9) - 0.5) * roughness * 1.3 * (0.35 + 0.65 * t);
      const r = Math.max(0.002, baseR * wobble);
      positions.push(Math.cos(angle) * r + bendX * drift, y, Math.sin(angle) * r + bendZ * drift);
    });
  });

  // The tip sits a little off the axis, so it reads as chipped.
  const apexDrift = axisOffset(1);
  const apex = positions.length / 3;
  positions.push(bendX * apexDrift + (hash11(seed * 17.3) - 0.5) * 0.09 * roughness, 1, bendZ * apexDrift + (hash11(seed * 19.7) - 0.5) * 0.09 * roughness);
  const floorCentre = positions.length / 3;
  positions.push(0, 0, 0);

  const indices: number[] = [];
  const rings = RING_HEIGHTS.length;
  for (let ring = 0; ring < rings - 1; ring++) {
    const lower = ring * facets;
    const upper = (ring + 1) * facets;
    for (let i = 0; i < facets; i++) {
      const j = (i + 1) % facets;
      indices.push(lower + i, upper + i, lower + j, lower + j, upper + i, upper + j);
    }
  }
  const top = (rings - 1) * facets;
  for (let i = 0; i < facets; i++) {
    const j = (i + 1) % facets;
    indices.push(top + i, apex, top + j);
    indices.push(floorCentre, i, j);
  }
  return { positions, indices };
}

/** A crystal with a flat normal a facet: separate triangles. */
export function createCrystalGeometry(options: CrystalOptions = {}): THREE.BufferGeometry {
  const solid = crystal(options);
  const positions = new Float32Array(solid.indices.length * 3);
  solid.indices.forEach((index, i) => {
    positions[i * 3] = solid.positions[index * 3];
    positions[i * 3 + 1] = solid.positions[index * 3 + 1];
    positions[i * 3 + 2] = solid.positions[index * 3 + 2];
  });
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
  return geometry;
}

/** A short, wide crystal: the ankle-high rubble around the main spikes. */
export function shardOptions(seed = 5, sides = 5): CrystalOptions {
  return { seed: seed * 2.7 + 41, sides, taper: 0.22, roughness: 0.55, bend: 0.35 };
}

export function createShardGeometry(seed = 5, sides = 5): THREE.BufferGeometry {
  return createCrystalGeometry(shardOptions(seed, sides));
}

/* ---------------------------------------------------------------------- */
/* Asteroid                                                                */
/* ---------------------------------------------------------------------- */

function lattice(ix: number, iy: number, iz: number, seed: number): number {
  return hash11(ix * 127.1 + iy * 311.7 + iz * 74.7 + seed * 19.19);
}

/** Value noise on a smoothstepped lattice, 0..1. */
function valueNoise3(x: number, y: number, z: number, seed: number): number {
  const ix = Math.floor(x);
  const iy = Math.floor(y);
  const iz = Math.floor(z);
  const fx = x - ix;
  const fy = y - iy;
  const fz = z - iz;
  const ux = fx * fx * (3 - 2 * fx);
  const uy = fy * fy * (3 - 2 * fy);
  const uz = fz * fz * (3 - 2 * fz);

  const c000 = lattice(ix, iy, iz, seed);
  const c100 = lattice(ix + 1, iy, iz, seed);
  const c010 = lattice(ix, iy + 1, iz, seed);
  const c110 = lattice(ix + 1, iy + 1, iz, seed);
  const c001 = lattice(ix, iy, iz + 1, seed);
  const c101 = lattice(ix + 1, iy, iz + 1, seed);
  const c011 = lattice(ix, iy + 1, iz + 1, seed);
  const c111 = lattice(ix + 1, iy + 1, iz + 1, seed);

  const x00 = c000 + (c100 - c000) * ux;
  const x10 = c010 + (c110 - c010) * ux;
  const x01 = c001 + (c101 - c001) * ux;
  const x11 = c011 + (c111 - c011) * ux;
  const y0 = x00 + (x10 - x00) * uy;
  const y1 = x01 + (x11 - x01) * uy;
  return y0 + (y1 - y0) * uz;
}

/** Signed fbm over the value noise, about -1..1. */
function fbmValue(x: number, y: number, z: number, seed: number, octaves: number): number {
  let value = 0;
  let amplitude = 0.5;
  let frequency = 1;
  for (let i = 0; i < octaves; i++) {
    value += amplitude * (valueNoise3(x * frequency, y * frequency, z * frequency, seed + i * 7.7) * 2 - 1);
    frequency *= 2.03;
    amplitude *= 0.5;
  }
  return value;
}

export interface AsteroidOptions {
  seed?: number;
  /** Icosphere subdivisions, 0 to 3. */
  detail?: number;
  /** Low-frequency deformation, times the radius. */
  lumpiness?: number;
  /** Lumps a unit of radius. */
  noiseScale?: number;
  /** High-frequency chipping. */
  roughness?: number;
  /** Flat fracture faces sliced off it. */
  cuts?: number;
  /** How far in those planes bite, times the radius. */
  cutDepth?: number;
  /** Impact bowls punched into it. */
  craters?: number;
  /** How deep those bowls go, times the radius. */
  craterDepth?: number;
  /** Their angular radius, radians. */
  craterSize?: number;
}

/**
 * A meteor: a fractured, cratered ball of rock about a unit across its radius, as separate
 * triangles (flat facets). Lumps from noise, flat faces where planes slice it, and bowls with a
 * heaped rim; each a function of the corner's direction, so the facets stay joined.
 */
export function createAsteroidGeometry({
  seed = 1, detail = 3, lumpiness = 0.26, noiseScale = 1.5, roughness = 0.16, cuts = 7, cutDepth = 0.2, craters = 5, craterDepth = 0.18, craterSize = 0.5,
}: AsteroidOptions = {}): THREE.BufferGeometry {
  const base = new THREE.IcosahedronGeometry(1, clamp(Math.round(detail), 0, 3));
  let geometry: THREE.BufferGeometry = base;
  if (base.index) {
    geometry = base.toNonIndexed();
    base.dispose();
  }
  const array = geometry.attributes.position.array as Float32Array;

  // A point on the unit sphere for a pair of numbers.
  const direction = (a: number, b: number) => {
    const phi = Math.acos(2 * hash11(a) - 1);
    const theta = hash11(b) * TAU;
    const sinPhi = Math.sin(phi);
    return { x: sinPhi * Math.cos(theta), y: Math.cos(phi), z: sinPhi * Math.sin(theta) };
  };

  const planes: { x: number; y: number; z: number; offset: number }[] = [];
  for (let i = 0; i < Math.max(0, Math.round(cuts)); i++) {
    const n = direction(seed * 2.3 + i * 9.1, seed * 5.7 + i * 4.3);
    // How far along its normal the plane sits: 1 touches, less shaves a face off.
    planes.push({ ...n, offset: 1 - cutDepth * (0.35 + 0.9 * hash11(seed * 13.1 + i * 6.7)) });
  }

  const bowls: { x: number; y: number; z: number; radius: number; depth: number }[] = [];
  for (let i = 0; i < Math.max(0, Math.round(craters)); i++) {
    const c = direction(seed * 3.1 + i * 12.9, seed * 7.7 + i * 5.3);
    bowls.push({ ...c, radius: Math.max(0.08, craterSize * (0.45 + 0.8 * hash11(seed * 11.3 + i * 3.7))), depth: craterDepth * (0.5 + hash11(seed * 17.9 + i * 2.1)) });
  }

  for (let i = 0; i < array.length; i += 3) {
    const x = array[i];
    const y = array[i + 1];
    const z = array[i + 2];

    // The lumpy body.
    let radius = 1;
    radius += fbmValue(x * noiseScale, y * noiseScale, z * noiseScale, seed, 3) * lumpiness;
    radius += fbmValue(x * noiseScale * 4.3, y * noiseScale * 4.3, z * noiseScale * 4.3, seed + 31.7, 2) * roughness * 0.5;

    // Craters, before the cuts so a cut can shear one in half.
    for (const bowl of bowls) {
      const angle = Math.acos(clamp(x * bowl.x + y * bowl.y + z * bowl.z, -1, 1));
      const q = angle / bowl.radius;
      if (q >= 1.4) continue;
      radius -= bowl.depth * Math.max(0, 1 - q * q);
      radius += bowl.depth * 0.5 * smoothstep(0.72, 1.0, q) * (1 - smoothstep(1.0, 1.4, q));
    }

    radius = Math.max(0.35, radius);
    let px = x * radius;
    let py = y * radius;
    let pz = z * radius;

    // Slice off the flat faces: what's outside a plane lands on it.
    for (const plane of planes) {
      const over = px * plane.x + py * plane.y + pz * plane.z - plane.offset;
      if (over <= 0) continue;
      px -= plane.x * over;
      py -= plane.y * over;
      pz -= plane.z * over;
    }

    array[i] = px;
    array[i + 1] = py;
    array[i + 2] = pz;
  }

  geometry.attributes.position.needsUpdate = true;
  geometry.computeVertexNormals();
  geometry.computeBoundingSphere();
  return geometry;
}

/* ---------------------------------------------------------------------- */
/* Parameter-space strips: bolt, beam                                      */
/* ---------------------------------------------------------------------- */

const FAR = new THREE.Sphere(new THREE.Vector3(), 1e4);

/**
 * The strip a lightning filament is drawn on: a ladder of quads in parameter space.
 * `position = (t, side, 0)`: `t` runs 0 to 1 from the caster's hand to the impact and `side` is
 * -1 or 1 across the ribbon. One instance is one filament; `fx0.x` is its index. The shader turns
 * that into a world position, so one strip serves a bolt of any length and shape.
 *
 * @param nodes   samples along the bolt
 * @param strands the most filaments (draw fewer with `instanceCount`)
 */
export function createBoltRibbonGeometry(nodes = 72, strands = 24): THREE.InstancedBufferGeometry {
  const steps = Math.max(2, Math.round(nodes));
  const count = Math.max(1, Math.round(strands));

  const positions = new Float32Array(steps * 2 * 3);
  for (let i = 0; i < steps; i++) {
    const t = i / (steps - 1);
    const o = i * 6;
    positions[o + 0] = t;
    positions[o + 1] = -1;
    positions[o + 3] = t;
    positions[o + 4] = 1;
  }

  const indices = new Uint16Array((steps - 1) * 6);
  for (let i = 0; i < steps - 1; i++) {
    const a = i * 2;
    indices.set([a, a + 1, a + 2, a + 1, a + 3, a + 2], i * 6);
  }

  const strandIndex = new Float32Array(count * 4);
  for (let i = 0; i < count; i++) strandIndex[i * 4] = i;

  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(strandIndex, 4));
  geometry.setIndex(new THREE.BufferAttribute(indices, 1));
  geometry.instanceCount = count;
  geometry.boundingSphere = FAR.clone();
  return geometry;
}

/**
 * The column a beam is drawn on: a tube in parameter space. `position = (t, a, 0)`: `t` runs 0 to
 * 1 from the muzzle to the impact and `a` 0 to 1 once around the barrel (the seam column is
 * doubled so `a` reaches 1).
 */
export function createBeamTubeGeometry(nodes = 96, sides = 26): THREE.BufferGeometry {
  const steps = Math.max(2, Math.round(nodes));
  const facets = Math.max(3, Math.round(sides));
  const columns = facets + 1;

  const positions = new Float32Array(steps * columns * 3);
  let v = 0;
  for (let i = 0; i < steps; i++) {
    const t = i / (steps - 1);
    for (let j = 0; j < columns; j++) {
      positions[v++] = t;
      positions[v++] = j / facets;
      positions[v++] = 0;
    }
  }

  const indices = new Uint16Array((steps - 1) * facets * 6);
  let k = 0;
  for (let i = 0; i < steps - 1; i++) {
    for (let j = 0; j < facets; j++) {
      const a = i * columns + j;
      const b = a + columns;
      indices[k++] = a;
      indices[k++] = b;
      indices[k++] = a + 1;
      indices[k++] = b;
      indices[k++] = b + 1;
      indices[k++] = a + 1;
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("fx0", new THREE.BufferAttribute(new Float32Array(steps * columns * 4), 4));
  geometry.setIndex(new THREE.BufferAttribute(indices, 1));
  geometry.boundingSphere = FAR.clone();
  return geometry;
}

/**
 * The shock discs that race down a beam: an instanced flat ring in parameter space.
 * `position = (band, a, 0)`: `band` is 0 at the inner lip and 1 at the outer, `a` once around.
 * One instance is one disc; `fx0.x` is its index (the shader spaces the discs along the column
 * from it).
 */
export function createBeamRingGeometry(rings = 10, segments = 44): THREE.InstancedBufferGeometry {
  const count = Math.max(1, Math.round(rings));
  const facets = Math.max(6, Math.round(segments));
  const columns = facets + 1;

  const positions = new Float32Array(2 * columns * 3);
  let v = 0;
  for (let band = 0; band < 2; band++) {
    for (let j = 0; j < columns; j++) {
      positions[v++] = band;
      positions[v++] = j / facets;
      positions[v++] = 0;
    }
  }

  const indices = new Uint16Array(facets * 6);
  let k = 0;
  for (let j = 0; j < facets; j++) {
    const a = j;
    const b = columns + j;
    indices[k++] = a;
    indices[k++] = b;
    indices[k++] = a + 1;
    indices[k++] = b;
    indices[k++] = b + 1;
    indices[k++] = a + 1;
  }

  const ringIndex = new Float32Array(count * 4);
  for (let i = 0; i < count; i++) ringIndex[i * 4] = i;

  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(ringIndex, 4));
  geometry.setIndex(new THREE.BufferAttribute(indices, 1));
  geometry.instanceCount = count;
  geometry.boundingSphere = FAR.clone();
  return geometry;
}

/* ---------------------------------------------------------------------- */
/* Ribbon                                                                  */
/* ---------------------------------------------------------------------- */

const _tangent = new THREE.Vector3();
const _side = new THREE.Vector3();
const _view = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _p = new THREE.Vector3();
const _normal = new THREE.Vector3();

export const RibbonMode = Object.freeze({
  /** Lies in the ground plane. */
  FLAT: "flat",
  /** Always faces the camera. */
  BILLBOARD: "billboard",
  /** Keeps the normal given with each build. */
  ORIENTED: "oriented",
  /** A standing curtain: its lower edge on the line, its upper edge `width` above it. */
  UPRIGHT: "upright",
});

export interface RibbonBuild {
  /** The ribbon's width in metres (it straddles the line, except UPRIGHT). */
  width?: number;
  mode?: string;
  /** For BILLBOARD. */
  cameraPosition?: THREE.Vector3 | null;
  /** For ORIENTED. */
  normal?: THREE.Vector3 | null;
  /** A width multiplier along the ribbon: (0..1 along it, the point's index). */
  widthProfile?: ((t: number, i: number) => number) | null;
  /** Radians the ribbon rolls about its line from one end to the other, and where it starts. */
  twist?: number;
  twistPhase?: number;
  /** How many of the points to use (all of them otherwise). */
  count?: number;
}

/**
 * A strip of quads along a line of points, made once and rebuilt in place as the line moves.
 *
 * Per vertex: `position` in the world, `uv` (x along, y across), `fx0` = (normal, the share of
 * the length along), `fx1` = (-1 or 1 for its edge, a fixed random number, 0, 0); with
 * `{ frame: true }` also `fx2` = the line's point it was offset from and `fx3` = the line's
 * tangent there.
 */
export class RibbonGeometry {
  readonly geometry = new THREE.BufferGeometry();
  readonly hasFrame: boolean;
  readonly positions: Float32Array;
  readonly uvs: Float32Array;
  /** (normal, dist) a vertex. */
  readonly fx0: Float32Array;
  /** (side, random, 0, 0) a vertex. */
  readonly fx1: Float32Array;
  readonly centers: Float32Array | null;
  readonly tangents: Float32Array | null;
  segmentCount = 0;

  constructor(readonly maxSegments = 128, { frame = false }: { frame?: boolean } = {}) {
    this.hasFrame = frame;
    const vertexCount = (maxSegments + 1) * 2;
    this.positions = new Float32Array(vertexCount * 3);
    this.uvs = new Float32Array(vertexCount * 2);
    this.fx0 = new Float32Array(vertexCount * 4);
    this.fx1 = new Float32Array(vertexCount * 4);
    this.centers = frame ? new Float32Array(vertexCount * 4) : null;
    this.tangents = frame ? new Float32Array(vertexCount * 4) : null;

    for (let i = 0; i < vertexCount; i++) {
      this.fx1[i * 4] = i % 2 === 0 ? -1 : 1;
      this.fx1[i * 4 + 1] = rand();
    }

    const indices = new Uint16Array(maxSegments * 6);
    for (let s = 0; s < maxSegments; s++) {
      const a = s * 2;
      indices.set([a, a + 1, a + 2, a + 2, a + 1, a + 3], s * 6);
    }

    const dynamic = (array: Float32Array, size: number) => new THREE.BufferAttribute(array, size).setUsage(THREE.DynamicDrawUsage);
    this.geometry.setAttribute("position", dynamic(this.positions, 3));
    this.geometry.setAttribute("uv", dynamic(this.uvs, 2));
    this.geometry.setAttribute("fx0", dynamic(this.fx0, 4));
    this.geometry.setAttribute("fx1", new THREE.BufferAttribute(this.fx1, 4));
    if (this.centers && this.tangents) {
      this.geometry.setAttribute("fx2", dynamic(this.centers, 4));
      this.geometry.setAttribute("fx3", dynamic(this.tangents, 4));
    }
    this.geometry.setIndex(new THREE.BufferAttribute(indices, 1));
    this.geometry.setDrawRange(0, 0);
    this.geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1000);
  }

  /** Lays the ribbon along `points` (two or more). */
  build(points: THREE.Vector3[], options: RibbonBuild): this {
    const count = Math.min(options.count ?? points.length, this.maxSegments + 1);
    if (count < 2) {
      this.segmentCount = 0;
      this.geometry.setDrawRange(0, 0);
      return this;
    }

    const { width = 0.5, mode = RibbonMode.BILLBOARD, cameraPosition = null, normal = null, widthProfile = null, twist = 0, twistPhase = 0 } = options;

    // Arc length first, so uvs and profiles go by distance, not by index.
    let total = 0;
    for (let i = 1; i < count; i++) total += points[i].distanceTo(points[i - 1]);
    const invTotal = total > 1e-5 ? 1 / total : 0;

    let travelled = 0;
    for (let i = 0; i < count; i++) {
      const point = points[i];
      if (i > 0) travelled += point.distanceTo(points[i - 1]);
      const t = travelled * invTotal;

      if (i === 0) _tangent.copy(points[1]).sub(points[0]);
      else if (i === count - 1) _tangent.copy(points[count - 1]).sub(points[count - 2]);
      else _tangent.copy(points[i + 1]).sub(points[i - 1]);
      if (_tangent.lengthSq() < 1e-10) _tangent.set(0, 0, 1);
      _tangent.normalize();

      const upright = mode === RibbonMode.UPRIGHT;
      if (upright) {
        _side.copy(_up);
      } else if (mode === RibbonMode.FLAT) {
        _side.crossVectors(_tangent, _up);
      } else if (mode === RibbonMode.ORIENTED && normal) {
        _side.crossVectors(_tangent, normal);
      } else {
        _view.copy(cameraPosition ?? _up).sub(point);
        _side.crossVectors(_tangent, _view);
      }
      if (_side.lengthSq() < 1e-10) _side.set(1, 0, 0);
      _side.normalize();

      if (twist !== 0) _side.applyAxisAngle(_tangent, twist * t + twistPhase);
      _normal.crossVectors(_tangent, _side).normalize();

      const scaled = width * (widthProfile ? widthProfile(t, i) : 1);
      // Upright ribbons grow from the line; the others straddle it.
      const lowOffset = upright ? 0 : -scaled * 0.5;
      const highOffset = upright ? scaled : scaled * 0.5;

      const i2 = i * 2;
      _p.copy(point).addScaledVector(_side, lowOffset);
      this.positions[i2 * 3 + 0] = _p.x;
      this.positions[i2 * 3 + 1] = _p.y;
      this.positions[i2 * 3 + 2] = _p.z;
      _p.copy(point).addScaledVector(_side, highOffset);
      this.positions[(i2 + 1) * 3 + 0] = _p.x;
      this.positions[(i2 + 1) * 3 + 1] = _p.y;
      this.positions[(i2 + 1) * 3 + 2] = _p.z;

      for (let v = 0; v < 2; v++) {
        const o = (i2 + v) * 4;
        this.fx0[o + 0] = _normal.x;
        this.fx0[o + 1] = _normal.y;
        this.fx0[o + 2] = _normal.z;
        this.fx0[o + 3] = t;
        if (this.centers && this.tangents) {
          this.centers[o + 0] = point.x;
          this.centers[o + 1] = point.y;
          this.centers[o + 2] = point.z;
          this.tangents[o + 0] = _tangent.x;
          this.tangents[o + 1] = _tangent.y;
          this.tangents[o + 2] = _tangent.z;
        }
      }

      this.uvs[i2 * 2 + 0] = t;
      this.uvs[i2 * 2 + 1] = 0;
      this.uvs[(i2 + 1) * 2 + 0] = t;
      this.uvs[(i2 + 1) * 2 + 1] = 1;
    }

    this.segmentCount = count - 1;
    const names = this.hasFrame ? ["position", "uv", "fx0", "fx2", "fx3"] : ["position", "uv", "fx0"];
    for (const name of names) (this.geometry.attributes[name] as THREE.BufferAttribute).needsUpdate = true;
    this.geometry.setDrawRange(0, this.segmentCount * 6);
    return this;
  }

  /** Nothing to draw until it's built again. */
  clear(): void {
    this.segmentCount = 0;
    this.geometry.setDrawRange(0, 0);
  }

  dispose(): void {
    this.geometry.dispose();
  }
}
