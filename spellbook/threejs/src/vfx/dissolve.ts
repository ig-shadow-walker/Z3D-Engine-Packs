// Taking away something that is already drawn (the reference's vfx/Dissolve.js), three ways:
//
// - CUBES (DissolveMode.VOXEL): the matter comes apart into cubes that drift and wink out, bigger
//   cubes as it goes.
// - EROSION (DissolveMode.EROSION): a threshold on a noise field with a burning edge, on the
//   object or in the world.
// - GRANULAR (DissolveMode.GRANULAR): the thing becomes a heap that flows downhill and settles at
//   its angle of repose: a mesh of its own, `DissolveField`.
//
// Cubes and erosion are a patch on whatever is drawing the thing, so they are functions its
// shader calls (vfx/dissolve.wesl) and one uniform among its numbers:
//
//   const options = { name, source, blend: "opaque", lit: true, uniforms: { ... } };
//   const box = patchDissolveMaterial(options, { mode: DissolveMode.VOXEL });   // before makeShape
//   // every frame:
//   _dissolve.progress = k; _dissolve.cell = c.cellSize; ...
//   syncDissolve(box, _dissolve);
//
//   // in the shader:
//   import z3d_pack_spellbook::vfx::dissolve::{dissolve_read, dissolve_resolve, dissolve_vertex, dissolve_cut, dissolve_glow};
//   // vertex:
//   let d = dissolve_read(u_dis(0u), u_dis(1u), u_dis(2u), u_dis(3u), u_dis(4u), u_dis(5u), u_dis(6u), u_dis(7u), u_dis(8u));
//   let cell = dissolve_resolve(d, rest);
//   let p = dissolve_vertex(d, cell, rest, time());
//   // fragment:
//   let edge = dissolve_cut(d, in.local, in.rest_world, in.dis_k);
//   s.emissive = glow_units(dissolve_glow(d, in.dis_k, edge));
//
// Hand the same box to several materials (`uniforms: box`) and they dissolve as one event.
//
// The heap:
//
//   this.heap = new DissolveField(this.group);                               // createShaders
//   this.heap.roll();                                                        // onSpawn
//   this.heap.setBasis(this.origin, this.direction, this.side, this.length); // every frame
//   this.heap.update(this.age, _heap);
//   this.heap.frontPoint(this.age, _heap, _pos);                             // where to hang the dust
//   this.heap.reset();                                                       // onDestroy

import * as THREE from "three/webgpu";
import { putColor } from "../color";
import { frame, fx } from "../frame";
import { rand } from "../random";
import { settings } from "../settings";
import { makeShape, type Shape, type ShapeOptions } from "../wesl";
import dissolveText from "./dissolve.wesl?raw";
import heapWesl from "./dissolve_heap.wesl?raw";

/** What a material's shader imports the dissolve from (`includes` of its shape; added by
 * `patchDissolveMaterial`). */
export const dissolveWesl: string = dissolveText;

/** Rungs of the cubes' ladder at most: six doublings is 64 times the cell. */
export const MAX_RUNGS = 6;
/** Lobes alive at once in a heap at most. */
export const MAX_LOBES = 24;

export const DissolveMode = Object.freeze({
  /** The matter comes apart into a ladder of cubes. A patch on a material. */
  VOXEL: 0,
  /** The matter becomes a heap at its angle of repose. A `DissolveField`. */
  GRANULAR: 1,
  /** Noise-threshold erosion with a burning edge. A patch on a material. */
  EROSION: 2,
});

/** Where the erosion's noise field is sampled. */
export const DissolveSpace = Object.freeze({
  /** On the object: the pattern rides along with it. */
  LOCAL: 0,
  /** In the world: several meshes dissolve as one event. */
  WORLD: 1,
});

/** The numbers of a cube or erosion dissolve, with units (the reference's `dissolveParams()`). */
export function dissolveParams() {
  return {
    progress: 0, // 0 intact, 1 gone
    seed: 0,
    space: DissolveSpace.LOCAL as number,

    /* --- cubes --- */
    voxel: 1, // 0..1: how much of the cube behaviour is on
    cell: 0.12, // metres: the finest rung
    rungs: 4, // doublings, 1..MAX_RUNGS
    take: 0.55, // the share of cells a rung claims
    span: 0.22, // progress one cell takes to let go
    block: 0.7, // 0..1: how far a chunk snaps to the lattice
    facet: 0.5, // the sub-lattice's size, as a share of the cell
    hold: 0.45, // 0..1 of a cell's life before it starts shrinking
    drift: 0.9, // metres a chunk travels
    driftBiasX: 0, // added to every chunk's drift direction
    driftBiasY: 0.35,
    driftBiasZ: 0,
    lift: 0.35, // metres up
    gravity: 0.8, // metres of fall, on k squared
    tumble: 1.6, // radians a chunk turns
    wobble: 0.06, // metres of wander
    wobbleRate: 5.5, // radians a second

    /* --- erosion --- */
    erode: 0, // 0..1: how much of the threshold behaviour is on
    noiseScale: 2.4, // features a metre
    warp: 0.35, // metres of domain warp
    edge: 0.12, // the burning band's width, in noise units
    biasX: 0, // turns the rash into a front
    biasY: 0,
    biasZ: 0,
    biasAmount: 0, // how far the threshold shifts a metre along the bias

    /* --- colours --- */
    colorEdge: "#ff9a3c" as string | THREE.Color, // the burning edge
    colorEmber: "#a06bff" as string | THREE.Color, // a chunk lighting up as it lets go
    glow: 1.2,
  };
}

export type DissolveParams = ReturnType<typeof dissolveParams>;

const DISSOLVE_DEFAULTS = dissolveParams();
const _color = new THREE.Color();

/** A dissolve as a shader takes it: the nine vec4s `dissolve_read` unpacks. Hand the same box to
 * several materials and they dissolve as one event. */
export interface DissolveBox {
  uDis: THREE.Vector4[];
}

function writeDissolve(u: THREE.Vector4[], params: Partial<DissolveParams> | null | undefined): void {
  const p = params ?? DISSOLVE_DEFAULTS;
  const num = <K extends keyof DissolveParams>(key: K): number => (p[key] === undefined ? DISSOLVE_DEFAULTS[key] : p[key]) as number;
  u[0].set(num("progress"), num("seed"), num("space"), num("voxel"));
  u[1].set(num("cell"), Math.max(1, Math.min(MAX_RUNGS, Math.round(num("rungs")))), num("take"), num("span"));
  u[2].set(num("block"), num("facet"), num("hold"), num("drift"));
  u[3].set(num("driftBiasX"), num("driftBiasY"), num("driftBiasZ"), num("lift"));
  u[4].set(num("gravity"), num("tumble"), num("wobble"), num("wobbleRate"));
  u[5].set(num("erode"), num("noiseScale"), num("warp"), num("edge"));
  u[6].set(num("biasX"), num("biasY"), num("biasZ"), num("biasAmount"));
  putColor(_color, p.colorEdge, DISSOLVE_DEFAULTS.colorEdge);
  u[7].set(_color.r, _color.g, _color.b, num("glow"));
  putColor(_color, p.colorEmber, DISSOLVE_DEFAULTS.colorEmber);
  u[8].set(_color.r, _color.g, _color.b, 0);
}

/** A box for a patched material: the reference's numbers, with `overrides`. */
export function dissolveUniforms(overrides: Partial<DissolveParams> = {}): DissolveBox {
  const box: DissolveBox = { uDis: Array.from({ length: 9 }, () => new THREE.Vector4()) };
  writeDissolve(box.uDis, { ...DISSOLVE_DEFAULTS, ...overrides });
  return box;
}

/** Push a params block into a box (or into a shape's numbers: `shape.u` or `field.u`). Anything
 * absent falls back to `dissolveParams()`. */
export function syncDissolve<T extends DissolveBox | Shape["u"] | null | undefined>(target: T, params?: Partial<DissolveParams> | null): T {
  const u = target?.uDis;
  if (!u) return target;
  writeDissolve(Array.isArray(u) ? u : (u.value as THREE.Vector4[]), params);
  return target;
}

/** Teach a material to dissolve: its shape's options get the dissolve's functions to import and
 * its box among their numbers. Call it before the shape is made; the shader calls the functions
 * (see the top of this file).
 *
 * `uniforms`: a box to share. Hand the same one to several materials and they dissolve as one
 * event. Left out, a box is made with the mode's switches on (cubes for everything but erosion,
 * the threshold for everything but cubes).
 *
 * Returns the box. */
export function patchDissolveMaterial(
  material: Omit<ShapeOptions, "geometry">,
  { mode = DissolveMode.VOXEL as number, space = DissolveSpace.LOCAL as number, uniforms = null as DissolveBox | null } = {},
): DissolveBox {
  const box = uniforms ?? dissolveUniforms({ space, voxel: mode === DissolveMode.EROSION ? 0 : 1, erode: mode === DissolveMode.VOXEL ? 0 : 1 });
  material.uniforms = { ...(material.uniforms ?? {}), uDis: box.uDis };
  if (!material.includes?.includes(dissolveWesl)) material.includes = [...(material.includes ?? []), dissolveWesl];
  return box;
}

/** The numbers of a heap, with units (the reference's `heapParams()`): a snow avalanche, with a
 * 33 degree angle of repose, released a few times a second, over-steep by 12 degrees and
 * relaxing within half a second. */
export function heapParams() {
  return {
    /* --- the footprint --- */
    halfWidth: 3.2, // metres either side of the cast's line the sheet covers
    floor: 0.005, // metres: the height the heap sits at (off zero to beat the floor)
    heightGain: 1, // multiplier on the whole heap

    /* --- the lobe train --- */
    lobes: 16, // lobes alive at once, up to MAX_LOBES. This is the cost.
    rate: 5, // lobes released a second
    frontSpeed: 7, // m/s the release point advances down the line
    volume: 1.4, // cubic metres a lobe
    volumeJitter: 0.45, // plus or minus this share
    repose: 0.58, // radians: the angle the heap refuses to exceed
    excess: 0.21, // radians above repose at release
    slump: 2.4, // 1/s the excess decays at
    creep: 1.6, // m/s a lobe's centre crawls forward as it collapses
    scatter: 0.9, // metres of sideways scatter on release
    widen: 1.4, // over 1 stretches a lobe across the line

    /* --- the deposit left behind --- */
    bed: 0.22, // metres of settled deposit in the tail
    bedRamp: 2.5, // metres it takes to reach that depth behind the front
    bedWidth: 2.6, // metres, half-width
    bedCurve: 0.6, // how sharply it thins toward its edges

    /* --- shading --- */
    ambient: 0.5, // the floor under the diffuse term
    wrap: 0.5, // how far light bends round a grain
    fresh: 0.7, // seconds a lobe counts as fresh for
    grain: 0.12, // speckle depth
    grainScale: 70, // grains a metre
    glint: 0.5, // pinpoint sparkle
    glintScale: 120,
    toe: 0.06, // metres of height the heap fades out over
    opacity: 1,

    /* --- colour: four pickers, none worked out from another (see `setColors`) --- */
    colorFresh: "#f2f6fb",
    colorSettled: "#cfd8e4",
    colorFace: "#ffffff",
    colorDeep: "#6d7f96",
  };
}

export type HeapParams = ReturnType<typeof heapParams>;

const HEAP_DEFAULTS = heapParams();

export interface DissolveFieldOptions {
  /** Grid cells down the cast. The lobes are metres across, so this decides whether a ridge is
   * a ridge or a staircase; 96 is generous and 48 is honest. */
  along?: number;
  /** Grid cells across it. */
  across?: number;
  renderOrder?: number;
  name?: string;
}

/** The granular heap: one mesh, one draw call, no state but its seed. Everything else (where
 * each lobe was released, how big it was, how far it has collapsed) is worked out from `now` and
 * the params handed to `update`. */
export class DissolveField {
  readonly geometry: THREE.BufferGeometry;
  readonly shape: Shape;
  readonly mesh: THREE.Mesh;
  readonly material: THREE.Material;
  seed = 0;
  private readonly _origin = new THREE.Vector3();
  private readonly _direction = new THREE.Vector3(0, 0, 1);
  private readonly _side = new THREE.Vector3(1, 0, 0);
  private _length = 1;
  private readonly _p = heapParams();

  constructor(parent: THREE.Object3D, { along = 72, across = 40, renderOrder = 3, name = "DissolveField" }: DissolveFieldOptions = {}) {
    // The grid: each vertex carries (along 0..1, across -0.5..0.5, 0, 0). The shader places it.
    const nx = Math.max(2, along | 0);
    const nz = Math.max(2, across | 0);
    const vertices = (nx + 1) * (nz + 1);
    const grid = new Float32Array(vertices * 4);
    for (let j = 0; j <= nz; j++) {
      for (let i = 0; i <= nx; i++) {
        const o = (j * (nx + 1) + i) * 4;
        grid[o] = i / nx;
        grid[o + 1] = j / nz - 0.5;
      }
    }
    const indices = new Uint32Array(nx * nz * 6);
    let w = 0;
    for (let j = 0; j < nz; j++) {
      for (let i = 0; i < nx; i++) {
        const a = j * (nx + 1) + i;
        const b = a + 1;
        const c = a + nx + 1;
        const d = c + 1;
        indices[w++] = a;
        indices[w++] = c;
        indices[w++] = b;
        indices[w++] = b;
        indices[w++] = c;
        indices[w++] = d;
      }
    }
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(vertices * 3), 3));
    geometry.setAttribute("fx0", new THREE.BufferAttribute(grid, 4));
    geometry.setIndex(new THREE.BufferAttribute(indices, 1));
    // Placed by the shader: its own bounds mean nothing.
    geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    this.geometry = geometry;

    this.shape = makeShape(fx, {
      name,
      source: heapWesl,
      geometry,
      blend: "blend",
      doubleSided: true,
      depthWrite: true,
      uniforms: {
        uNow: 0, uSeed: 0,
        uOrigin: new THREE.Vector3(), uForward: new THREE.Vector3(0, 0, 1), uSide: new THREE.Vector3(1, 0, 0), uLength: 12,
        uHalfWidth: HEAP_DEFAULTS.halfWidth, uFloor: HEAP_DEFAULTS.floor, uHeightGain: HEAP_DEFAULTS.heightGain,
        uLobes: HEAP_DEFAULTS.lobes, uRate: HEAP_DEFAULTS.rate, uFrontSpeed: HEAP_DEFAULTS.frontSpeed, uVolume: HEAP_DEFAULTS.volume, uVolumeJitter: HEAP_DEFAULTS.volumeJitter,
        uRepose: HEAP_DEFAULTS.repose, uExcess: HEAP_DEFAULTS.excess, uSlump: HEAP_DEFAULTS.slump, uCreep: HEAP_DEFAULTS.creep, uScatter: HEAP_DEFAULTS.scatter, uWiden: HEAP_DEFAULTS.widen,
        uBed: HEAP_DEFAULTS.bed, uBedRamp: HEAP_DEFAULTS.bedRamp, uBedWidth: HEAP_DEFAULTS.bedWidth, uBedCurve: HEAP_DEFAULTS.bedCurve,
        uShaderIntensity: 1,
        uColorFresh: new THREE.Color(HEAP_DEFAULTS.colorFresh), uColorSettled: new THREE.Color(HEAP_DEFAULTS.colorSettled), uColorFace: new THREE.Color(HEAP_DEFAULTS.colorFace), uColorDeep: new THREE.Color(HEAP_DEFAULTS.colorDeep),
        uAmbient: HEAP_DEFAULTS.ambient, uWrap: HEAP_DEFAULTS.wrap, uFresh: HEAP_DEFAULTS.fresh, uGrain: HEAP_DEFAULTS.grain, uGrainScale: HEAP_DEFAULTS.grainScale,
        uGlint: HEAP_DEFAULTS.glint, uGlintScale: HEAP_DEFAULTS.glintScale, uToe: HEAP_DEFAULTS.toe, uOpacity: HEAP_DEFAULTS.opacity,
      },
    });
    this.mesh = this.shape.mesh;
    this.material = this.shape.material;
    this.mesh.name = name;
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = renderOrder;
    this.mesh.visible = false;
    parent.add(this.mesh);
  }

  get uniforms(): Shape["u"] {
    return this.shape.u;
  }

  /** One, however deep the heap. */
  get drawCalls(): number {
    return 1;
  }

  get visible(): boolean {
    return this.mesh.visible;
  }

  set visible(v: boolean) {
    this.mesh.visible = !!v;
  }

  /** The cast's frame, in cast space (the floor at 0). Called once a frame by the spell. */
  setBasis(origin: THREE.Vector3, direction: THREE.Vector3, side: THREE.Vector3, length: number): this {
    this._origin.copy(origin);
    this._direction.copy(direction);
    this._side.copy(side);
    this._length = Math.max(0.01, length);
    return this;
  }

  /** Seeds the lobe train again. Call from `onSpawn` and nowhere else. */
  roll(seed: number = rand() * 100): this {
    this.seed = seed;
    this.shape.u.uSeed.value = seed;
    return this;
  }

  /** Hides the heap. It can be used again. */
  reset(): this {
    this.mesh.visible = false;
    this.shape.u.uNow.value = 0;
    return this;
  }

  /** Four pickers, none worked out from another. */
  setColors(fresh?: string | THREE.Color, settled?: string | THREE.Color, face?: string | THREE.Color, deep?: string | THREE.Color): this {
    const u = this.shape.u;
    putColor(u.uColorFresh.value, fresh, HEAP_DEFAULTS.colorFresh);
    putColor(u.uColorSettled.value, settled, HEAP_DEFAULTS.colorSettled);
    putColor(u.uColorFace.value, face, HEAP_DEFAULTS.colorFace);
    putColor(u.uColorDeep.value, deep, HEAP_DEFAULTS.colorDeep);
    return this;
  }

  /** `now`: seconds since the cast began (the lobe train is an event with a start, so it runs
   * on the cast's own clock). `params`: anything absent falls back to `heapParams()`. */
  update(now: number, params?: Partial<HeapParams> | null): this {
    const p = this._p;
    const from = (params ?? HEAP_DEFAULTS) as Record<string, unknown>;
    for (const key in HEAP_DEFAULTS) {
      const value = from[key];
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      (p as any)[key] = value === undefined ? (HEAP_DEFAULTS as any)[key] : value;
    }
    const u = this.shape.u;
    this.shape.floor.value = frame.castFloor;

    u.uNow.value = now;
    u.uOrigin.value.copy(this._origin);
    u.uForward.value.copy(this._direction);
    u.uSide.value.copy(this._side);
    u.uLength.value = this._length;

    u.uHalfWidth.value = p.halfWidth;
    u.uFloor.value = p.floor;
    u.uHeightGain.value = p.heightGain;
    u.uLobes.value = Math.max(1, Math.min(MAX_LOBES, Math.round(p.lobes)));
    u.uRate.value = p.rate;
    u.uFrontSpeed.value = p.frontSpeed;
    u.uVolume.value = p.volume;
    u.uVolumeJitter.value = p.volumeJitter;
    u.uRepose.value = p.repose;
    u.uExcess.value = p.excess;
    u.uSlump.value = p.slump;
    u.uCreep.value = p.creep;
    u.uScatter.value = p.scatter;
    u.uWiden.value = p.widen;
    u.uBed.value = p.bed;
    u.uBedRamp.value = p.bedRamp;
    u.uBedWidth.value = p.bedWidth;
    u.uBedCurve.value = p.bedCurve;
    u.uShaderIntensity.value = settings.global.shaderIntensity;
    u.uAmbient.value = p.ambient;
    u.uWrap.value = p.wrap;
    u.uFresh.value = p.fresh;
    u.uGrain.value = p.grain;
    u.uGrainScale.value = p.grainScale;
    u.uGlint.value = p.glint;
    u.uGlintScale.value = p.glintScale;
    u.uToe.value = p.toe;
    u.uOpacity.value = p.opacity;

    this.mesh.visible = p.opacity > 0 && p.heightGain > 0;
    return this;
  }

  /** Where the release point is now, on the floor, in cast space: what the shader's front does,
   * on the CPU (a spell hangs its dust, light and shake on it). */
  frontPoint(now: number, p: Partial<HeapParams> | null | undefined, out: THREE.Vector3): THREE.Vector3 {
    const speed = p?.frontSpeed ?? HEAP_DEFAULTS.frontSpeed;
    const along = Math.min(now * speed, this._length);
    return out
      .copy(this._origin)
      .addScaledVector(this._direction, along)
      .setY((p?.floor ?? HEAP_DEFAULTS.floor) + (p?.bed ?? HEAP_DEFAULTS.bed));
  }

  /** The height of the youngest lobe, metres: where the crest is. */
  crestHeight(now: number, p?: Partial<HeapParams> | null): number {
    const c = p ?? HEAP_DEFAULTS;
    const rate = Math.max(c.rate ?? HEAP_DEFAULTS.rate, 1e-3);
    const age = (now * rate - Math.floor(now * rate)) / rate;
    const slope = Math.max(0.06, Math.min(1.45, (c.repose ?? 0.6) + (c.excess ?? 0.2) * Math.exp(-(c.slump ?? 2) * age)));
    const tn = Math.tan(slope);
    const volume = Math.max(c.volume ?? HEAP_DEFAULTS.volume, 1e-5);
    return Math.cbrt((3 * volume * tn * tn) / Math.PI) * (c.heightGain ?? 1);
  }

  dispose(): void {
    this.geometry.dispose();
    this.material.dispose();
    this.mesh.parent?.remove(this.mesh);
  }
}
