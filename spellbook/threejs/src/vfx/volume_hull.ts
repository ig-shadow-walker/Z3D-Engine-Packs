// Raymarched volumes (the reference's vfx/VolumeHull.js): a medium (flame, smoke, ash, spores,
// sand, mist, boiling gas, a void) marched inside a simple hull (a box, cylinder, cone, dome or
// sphere). The shader is volume_hull.wesl; each hull, medium, step budget and shadow choice is
// its own cut of it.
//
// A hull's 53 values are named in the spell's settings with a prefix (`nightSteps`,
// `nightDensity`, `nightColorCore`, ...), so a spell can carry two hulls.
//
//   // createShaders():
//   this.dome = new VolumeHull({ hull: HullShape.DOME, medium: Medium.VOID, prefix: "night", maxSteps: 48, shadow: false, seed: 0 });
//   this.group.add(this.dome.mesh);
//   // every frame it shows:
//   this.dome.place(hub, this.direction).setSize(r, h, r).setFade(fade).sync(settings.nightfall, settings.global);
//   // what a spell changes over its settings goes in after `sync`:
//   this.dome.material.uniforms.uHeightBias.value = c.nightHeightBias + lid;
//   // onDestroy():
//   this.dome.setFade(0);
//
// A hull's frame: a box, cylinder or dome stands on its anchor (y up from 0 to the size's y), a
// sphere is centred on it, and a cone has its apex on it and opens along its own +z. Sizes are
// metres, from `setSize` only (never the mesh's scale): half-extents across and the full height.
// `place` turns the hull about the vertical; a spell that needs another turn sets
// `mesh.quaternion` before `sync`.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { frame, fx } from "../frame";
import { rand } from "../random";
import { makeShape, type Shape } from "../wesl";
import { pickBlocks } from "./ground_field";
import { auditBlock, num } from "./prefixed";
import volumeHullWesl from "./volume_hull.wesl?raw";

/** The hull a medium is marched in. `setSize(x, y, z)`: BOX x and z half-widths, y its height
 * from the anchor up; CYLINDER x and z radii, y its height; CONE x and y its radii at the far
 * end, z its length; DOME (the upper half) and SPHERE x, y and z radii. */
export const HullShape = Object.freeze({ BOX: 0, CYLINDER: 1, CONE: 2, DOME: 3, SPHERE: 4 });

/** What fills the hull. FLAME is emissive and its grain follows the hull; ASH is smoke with
 * embers; SPORE is thin, with glints; GAS_BOIL has bubbles that swell and pop; VOID darkens
 * what's behind it, with stars. */
export const Medium = Object.freeze({ FLAME: 0, SMOKE: 1, ASH: 2, SPORE: 3, SAND: 4, MIST: 5, GAS_BOIL: 6, VOID: 7 });

export const HULL_NAMES = ["BOX", "CYLINDER", "CONE", "DOME", "SPHERE"];
export const MEDIUM_NAMES = ["FLAME", "SMOKE", "ASH", "SPORE", "SAND", "MIST", "GAS_BOIL", "VOID"];

/** The field samples a frame the whole scene may spend on raymarched volumes (covered pixels x
 * steps x (1 + shadow taps): see `cost`). A budget, not a measurement. */
export const VOLUME_SAMPLE_BUDGET = 20e6;

// The unit hulls, shared: a little outside the shapes they stand for (their flat sides
// circumscribe the round ones), in the frame the shader intersects.
const _geometryCache = new Map<number, THREE.BufferGeometry>();

function unitHull(shape: number): THREE.BufferGeometry {
  const slot = shape === HullShape.DOME ? HullShape.SPHERE : shape;
  let geometry = _geometryCache.get(slot);
  if (geometry) return geometry;

  const RADIAL = 20;
  const circumscribe = 1 / Math.cos(Math.PI / RADIAL);

  switch (shape) {
    case HullShape.BOX:
      geometry = new THREE.BoxGeometry(2, 1, 2).translate(0, 0.5, 0);
      break;
    case HullShape.CYLINDER:
      geometry = new THREE.CylinderGeometry(circumscribe, circumscribe, 1, RADIAL, 1).translate(0, 0.5, 0);
      break;
    case HullShape.CONE:
      // Apex on the origin, base circle at z = 1.
      geometry = new THREE.ConeGeometry(circumscribe, 1, RADIAL, 1).translate(0, -0.5, 0).rotateX(-Math.PI / 2);
      break;
    default:
      geometry = new THREE.SphereGeometry(1 / Math.cos(Math.PI / 12), 24, 12);
      break;
  }

  geometry.name = `VolumeHull:${HULL_NAMES[slot] ?? slot}`;
  _geometryCache.set(slot, geometry);
  return geometry;
}

export function disposeVolumeHullGeometry(): void {
  for (const geometry of _geometryCache.values()) geometry.dispose();
  _geometryCache.clear();
}

// Every value of a hull's block, by its suffix, with the neutral default.
const FIELDS: Record<string, number | string> = {
  // The march: steps (the cost), the step dither, metres of fade where it meets the scene.
  Steps: 36, Jitter: 1, Contact: 0.9,
  // The silhouette: headroom inside the hull, the footprint's rounding, how density falls with
  // height, the far edge's feather, and for a cone: the peak off its axis and its opening's length.
  Margin: 0.18, Round: 0.35, HeightBias: 0.35, Feather: 0.25, Hollow: 0, Throat: 0.12,
  // The field: density and its curve, edge softness, features per metre, erosion, domain warp,
  // octaves and the fine octaves' gain.
  Density: 1.6, DensityCurve: 1, Softness: 0.45, NoiseFrequency: 1.4, NoiseStrength: 0.85, NoiseWarp: 0.25, Octaves: 4, Detail: 0.5,
  // Advection, metres a second: the scene's flow, along the hull's axis, buoyant rise; a swirl
  // about the axis in radians a second; how much the eddies are pancaked.
  FlowX: 0, FlowY: 0, FlowZ: 0, Jet: 0, Rise: 0.6, Swirl: 0, Flatten: 0,
  // Optics: absorption per metre, scattering, the multi-scatter floor, forward scatter, emission
  // and its curve by density, the taps towards the sun with their strength and reach, opacity.
  Absorption: 1.4, Scatter: 1, Ambient: 0.25, Anisotropy: 0.25, Emission: 0, EmissionCurve: 1, ShadowTaps: 1, ShadowStrength: 1, ShadowLength: 0.6,
  Opacity: 1,
  // GAS_BOIL: pops a second, cells per metre, a bubble's size in its cell, the burst's swell,
  // the lattice's warp, how far bubbles eat the cloud, the pop's flash.
  BoilRate: 0.5, BoilScale: 1.6, BoilSize: 0.72, BoilPop: 0.55, BoilWarp: 1.1, BoilDepth: 0.8, BoilFlash: 2.2,
  // ASH, SPORE, VOID: the fraction of cells with a point, cells per metre, a point's size in
  // its cell and its brightness.
  SpeckDensity: 0.12, SpeckScale: 2.2, SpeckSize: 0.3, SpeckGlow: 3,
  // VOID: extra occlusion.
  VoidBite: 0.4,
  // Colours: core, mid, edge, deep, the key light, the event flash, the points.
  ColorCore: "#ffffff", ColorMid: "#b0b0b0", ColorEdge: "#606060", ColorDeep: "#181818", ColorLight: "#fff4e0", ColorEvent: "#ffb060", ColorSpeck:
  "#c0d0ff",
};

/** The suffixes: a hull's keys are its prefix plus each. */
export const VOLUME_HULL_KEYS = Object.keys(FIELDS);

// Each medium's own values over the neutral ones.
const MEDIUM_DEFAULTS: Record<string, number | string>[] = [
  // FLAME
  { Steps: 40, Density: 2.4, DensityCurve: 1.2, Softness: 0.35, NoiseFrequency: 2.4, NoiseStrength: 1, NoiseWarp: 0.35, Margin: 0.3, Rise: 2.6,
    Absorption: 0.9, Scatter: 0.35, Anisotropy: 0.4, Emission: 7, EmissionCurve: 1.5, ShadowTaps: 0, Ambient: 0.1, Feather: 0.3, ColorCore: "#fff2c0",
    ColorMid: "#ffb03a", ColorEdge: "#e0400f", ColorDeep: "#2a0a04", ColorLight: "#ffd9a0", ColorEvent: "#ffe0a0" },
  // SMOKE
  { Steps: 32, Density: 1.7, Absorption: 2.6, Scatter: 2.4, Anisotropy: 0.2, Emission: 0, NoiseFrequency: 1.1, Rise: 0.9, ShadowTaps: 1, Ambient:
    0.42, ColorCore: "#d2d2d2", ColorMid: "#8e8e8e", ColorEdge: "#4a4a4a", ColorDeep: "#1a1a1a", ColorLight: "#fff4e0" },
  // ASH
  { Steps: 36, Density: 2, Absorption: 3, Scatter: 1.9, Anisotropy: 0.1, Emission: 1.6, EmissionCurve: 0.7, NoiseFrequency: 1.6, Detail: 0.8, Rise:
    0.2, FlowY: -0.4, ShadowTaps: 1, Ambient: 0.34, SpeckDensity: 0.1, SpeckScale: 3.4, SpeckSize: 0.16, SpeckGlow: 9, ColorCore: "#8a7a6a", ColorMid:
    "#5c2a10", ColorEdge: "#2a1a12", ColorDeep: "#1a1210", ColorLight: "#ffcf9a", ColorEvent: "#ff7a2a" },
  // SPORE
  { Steps: 28, Density: 0.9, Absorption: 0.5, Scatter: 1.4, Anisotropy: 0.5, Emission: 2.2, EmissionCurve: 0.6, NoiseFrequency: 1.8, Detail: 0.9,
    Rise: 0.35, Flatten: 0.4, ShadowTaps: 0, Ambient: 0.5, SpeckDensity: 0.16, SpeckScale: 2.8, SpeckSize: 0.2, SpeckGlow: 7, ColorCore: "#c8ff9a",
    ColorMid: "#7ad0a0", ColorEdge: "#2a6b4a", ColorDeep: "#0e2018", ColorLight: "#d8ffe8" },
  // SAND
  { Steps: 34, Density: 2.2, Absorption: 3.4, Scatter: 2.4, Anisotropy: 0.05, Emission: 0, NoiseFrequency: 2.2, Detail: 1, Rise: -0.3, ShadowTaps: 1,
    Ambient: 0.4, ColorCore: "#c8b48a", ColorMid: "#9a8460", ColorEdge: "#565049", ColorDeep: "#221f1c", ColorLight: "#ffe8c0" },
  // MIST
  { Steps: 24, Density: 0.85, DensityCurve: 1.4, Softness: 0.7, Absorption: 0.9, Scatter: 2, Anisotropy: 0.72, Emission: 0, Octaves: 2,
    NoiseFrequency: 0.7, NoiseStrength: 0.55, Margin: 0.1, Rise: 0.15, Flatten: 0.5, ShadowTaps: 0, Ambient: 0.55, ColorCore: "#e8f0ff", ColorMid:
    "#b0c0d8", ColorEdge: "#68788c", ColorDeep: "#2a3340", ColorLight: "#ffffff" },
  // GAS_BOIL
  { Steps: 38, Density: 1.8, Absorption: 2.2, Scatter: 1.9, Anisotropy: 0.15, Emission: 1.4, EmissionCurve: 0.5, NoiseFrequency: 0.9, Octaves: 3,
    Rise: 0.5, ShadowTaps: 1, Ambient: 0.4, ColorCore: "#c8d86a", ColorMid: "#9aa83a", ColorEdge: "#4a5a18", ColorDeep: "#161c08", ColorLight:
    "#f0ffc0", ColorEvent: "#e8ff9a" },
  // VOID
  { Steps: 30, Density: 1.8, DensityCurve: 0.8, Softness: 0.55, Absorption: 1.9, Scatter: 0.25, Ambient: 0.06, Anisotropy: 0, Emission: 1,
    EmissionCurve: 0.35, NoiseFrequency: 0.6, NoiseStrength: 0.5, Octaves: 3, Rise: 0.1, ShadowTaps: 0, VoidBite: 1.1, SpeckDensity: 0.09, SpeckScale:
    1.8, SpeckSize: 0.14, SpeckGlow: 14, ColorCore: "#0a0a18", ColorMid: "#050510", ColorEdge: "#020206", ColorDeep: "#000000", ColorLight: "#20203a",
    ColorSpeck: "#c0d0ff" },
];

/** A hull's settings block: the neutral values, the medium's own over them, then `overrides`
 * (keyed with the prefix). */
export function volumeHullDefaults(prefix: string, medium: number = Medium.SMOKE, overrides: Record<string, number | string> = {}): Record<string, number | string> {
  const tuning = MEDIUM_DEFAULTS[medium] ?? {};
  const block: Record<string, number | string> = {};
  for (const suffix of VOLUME_HULL_KEYS) block[prefix + suffix] = suffix in tuning ? tuning[suffix] : FIELDS[suffix];
  return Object.assign(block, overrides);
}

const _keyCache = new Map<string, Record<string, string>>();

function keysFor(prefix: string): Record<string, string> {
  let keys = _keyCache.get(prefix);
  if (keys) return keys;
  keys = {};
  for (const suffix of VOLUME_HULL_KEYS) keys[suffix] = prefix + suffix;
  _keyCache.set(prefix, keys);
  return keys;
}

export interface VolumeHullOptions {
  hull?: number;
  medium?: number;
  /** What its settings are named with. */
  prefix?: string;
  /** The most samples a ray takes (the settings' steps are capped by it). */
  maxSteps?: number;
  /** Taps towards the sun, for a lit side and a dark side. Off for flame, void and spores. */
  shadow?: boolean;
  /** Added to the scene instead of laid over it. */
  additive?: boolean;
  renderOrder?: number;
  /** Where its noise starts. */
  seed?: number;
}

// The settings read straight into the uniform of the same name.
const STRAIGHT = ["Jitter", "Contact", "Margin", "Round", "HeightBias", "Feather", "Hollow", "Throat", "DensityCurve", "Softness", "Octaves", "Detail", "Flatten", "Absorption", "Scatter", "Ambient", "Anisotropy", "EmissionCurve", "ShadowStrength", "ShadowLength", "BoilScale", "BoilSize", "BoilPop", "BoilWarp", "BoilDepth", "SpeckDensity", "SpeckScale", "SpeckSize", "VoidBite"];

const _dir = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

export class VolumeHull {
  readonly hull: number;
  readonly medium: number;
  readonly prefix: string;
  readonly maxSteps: number;
  readonly shadowCompiled: boolean;
  readonly mesh: THREE.Mesh;
  /** `material.uniforms` is the shader's numbers (`uniforms`), as in the reference. */
  readonly material: THREE.Material & { uniforms: Shape["u"] };
  private readonly shape: Shape;
  private readonly _keys: Record<string, string>;
  private readonly _defaults: Record<string, number | string>;
  private _fade = 1;
  private _steps = 0;
  private _shadowTaps = 0;
  private _checked = false;

  constructor(options: VolumeHullOptions = {}) {
    const {
      hull = HullShape.SPHERE as number,
      medium = Medium.SMOKE as number,
      prefix = "volume",
      maxSteps = 48,
      shadow = medium !== Medium.FLAME && medium !== Medium.VOID && medium !== Medium.SPORE,
      additive = false,
      renderOrder = 12,
      seed = rand() * 97,
    } = options;

    this.hull = hull;
    this.medium = medium;
    this.prefix = prefix;
    this.maxSteps = Math.max(4, Math.round(maxSteps));
    this.shadowCompiled = !!shadow;

    this._keys = keysFor(prefix);
    this._defaults = volumeHullDefaults(prefix, medium);

    const blocks = [HULL_NAMES[hull], MEDIUM_NAMES[medium]];
    if (this.shadowCompiled) blocks.push("SHADOW");
    this.shape = makeShape(fx, {
      name: `VolumeHull:${HULL_NAMES[hull]}:${MEDIUM_NAMES[medium]}`,
      source: pickBlocks(volumeHullWesl, blocks).replace("const VH_MAX_STEPS: i32 = 48;", `const VH_MAX_STEPS: i32 = ${this.maxSteps};`),
      geometry: unitHull(hull),
      blend: "premultiplied",
      readsDepth: true,
      depthTest: false,
      uniforms: {
        // Where the hull is: its anchor in the spell's space, its turn (a quaternion) and its size.
        uAnchor: new THREE.Vector3(), uTurn: new THREE.Vector4(0, 0, 0, 1), uSize: new THREE.Vector3(1, 1, 1),
        uSeed: seed, uSteps: 32, uJitter: 1, uContact: 0.9,
        uRound: 0.35, uMargin: 0.18, uHeightBias: 0.35, uFeather: 0.25, uHollow: 0, uThroat: 0.12,
        uDensity: 1.6, uDensityCurve: 1, uSoftness: 0.45, uNoiseFrequency: 1.4, uNoiseStrength: 0.85, uNoiseWarp: 0.25, uOctaves: 4, uDetail: 0.5,
        uFlow: new THREE.Vector3(), uJet: 0, uRise: 0.6, uSwirl: 0, uFlatten: 0,
        uAbsorption: 1.4, uScatter: 1, uAmbient: 0.25, uAnisotropy: 0.25, uEmission: 0, uEmissionCurve: 1,
        uShadowTaps: 1, uShadowStrength: 1, uShadowLength: 0.6, uOpacity: 1,
        uBoilRate: 0.5, uBoilScale: 1.6, uBoilSize: 0.72, uBoilPop: 0.55, uBoilWarp: 1.1, uBoilDepth: 0.8, uBoilFlash: 2.2,
        uSpeckDensity: 0.12, uSpeckScale: 2.2, uSpeckSize: 0.3, uSpeckGlow: 3, uVoidBite: 0.4,
        uColorCore: new THREE.Color(1, 1, 1), uColorMid: new THREE.Color(0.7, 0.7, 0.7), uColorEdge: new THREE.Color(0.35, 0.35, 0.35), uColorDeep: new THREE.Color(0.08, 0.08, 0.08),
        uColorLight: new THREE.Color(1, 0.95, 0.88), uColorEvent: new THREE.Color(1, 0.7, 0.35), uColorSpeck: new THREE.Color(0.75, 0.82, 1),
        // The spellbook's multipliers.
        uGlobalGlow: 1, uShaderIntensity: 1, uAdditive: additive ? 1 : 0,
      },
    });
    // Drawn from its back faces with no depth test, so it still draws with the camera inside
    // it; the shader stops the march at the scene's depth itself.
    this.shape.material.side = THREE.BackSide;
    this.material = Object.assign(this.shape.material, { uniforms: this.shape.u });

    this.mesh = this.shape.mesh;
    this.mesh.renderOrder = renderOrder;
    this.mesh.visible = false;
  }

  get uniforms(): Shape["u"] {
    return this.shape.u;
  }

  /** Puts the anchor at `position` (the spell's space) and turns the hull about the vertical to
   * face along `direction` (its +z). */
  place(position: THREE.Vector3, direction: THREE.Vector3 | null = null): this {
    this.mesh.position.copy(position);
    if (direction) {
      _dir.copy(direction).setY(0);
      if (_dir.lengthSq() > 1e-8) this.mesh.quaternion.setFromAxisAngle(_up, Math.atan2(_dir.x, _dir.z));
    }
    this.mesh.updateMatrix();
    return this;
  }

  /** Sizes the hull in metres (see `HullShape`). */
  setSize(x: number, y = x, z = x): this {
    this.shape.u.uSize.value.set(Math.max(x, 1e-3), Math.max(y, 1e-3), Math.max(z, 1e-3));
    return this;
  }

  /** 0..1: thins the medium (`sync` multiplies the density by it), and hides the hull at 0. */
  setFade(k: number): this {
    this._fade = k > 0 ? (k < 1 ? k : 1) : 0;
    this.mesh.visible = this._fade > 0.002;
    return this;
  }

  /** Reads the hull's block out of `c` (the spell's settings) with the spellbook's multipliers
   * `g` (`settings.global`). Call it every frame the hull shows. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  sync(c: Record<string, any>, g?: Record<string, any> | null): this {
    const K = this._keys;
    const D = this._defaults;
    const u = this.shape.u;
    const read = (suffix: string): number => num(c[K[suffix]], D[K[suffix]] as number);

    if (!this._checked) this._audit(c);

    // The step count is a uniform, so the quality scales it with no rebuild.
    const quality = num(g?.volumeQuality, 1);
    this._steps = Math.max(4, Math.min(this.maxSteps, Math.round(read("Steps") * quality)));
    u.uSteps.value = this._steps;
    for (const suffix of STRAIGHT) u[`u${suffix}`].value = read(suffix);

    // The fade thins the medium.
    u.uDensity.value = read("Density") * this._fade;
    u.uNoiseFrequency.value = read("NoiseFrequency") * num(g?.noiseFrequency, 1);
    u.uNoiseStrength.value = read("NoiseStrength") * num(g?.noiseStrength, 1) * num(g?.turbulence, 1);
    u.uNoiseWarp.value = read("NoiseWarp") * num(g?.turbulence, 1);

    // Metres a second, so the noise speed belongs to all of them.
    const speed = num(g?.noiseSpeed, 1);
    u.uFlow.value.set(read("FlowX") * speed, read("FlowY") * speed, read("FlowZ") * speed);
    u.uJet.value = read("Jet") * speed;
    u.uRise.value = read("Rise") * speed;
    u.uSwirl.value = read("Swirl") * speed;

    u.uEmission.value = read("Emission") * num(g?.glow, 1);
    this._shadowTaps = this.shadowCompiled ? Math.max(0, Math.min(2, Math.round(read("ShadowTaps") * quality))) : 0;
    u.uShadowTaps.value = this._shadowTaps;
    u.uOpacity.value = read("Opacity") * num(g?.opacity, 1);

    u.uBoilRate.value = read("BoilRate") * speed;
    u.uBoilFlash.value = read("BoilFlash") * num(g?.glow, 1);
    u.uSpeckGlow.value = read("SpeckGlow") * num(g?.glow, 1);

    u.uColorCore.value.copy(getColor(c[K.ColorCore] ?? D[K.ColorCore]));
    u.uColorMid.value.copy(getColor(c[K.ColorMid] ?? D[K.ColorMid]));
    u.uColorEdge.value.copy(getColor(c[K.ColorEdge] ?? D[K.ColorEdge]));
    u.uColorDeep.value.copy(getColor(c[K.ColorDeep] ?? D[K.ColorDeep]));
    u.uColorLight.value.copy(getColor(c[K.ColorLight] ?? D[K.ColorLight]));
    u.uColorEvent.value.copy(getColor(c[K.ColorEvent] ?? D[K.ColorEvent]));
    u.uColorSpeck.value.copy(getColor(c[K.ColorSpeck] ?? D[K.ColorSpeck]));

    u.uGlobalGlow.value = num(g?.glow, 1);
    u.uShaderIntensity.value = num(g?.shaderIntensity, 1);

    // Where the hull is, for the shader (the mesh's own place is where it sorts).
    const q = this.mesh.quaternion;
    u.uAnchor.value.copy(this.mesh.position);
    u.uTurn.value.set(q.x, q.y, q.z, q.w);
    this.mesh.updateMatrix();
    this.shape.floor.value = frame.castFloor;

    return this;
  }

  /** The steps marched last frame, and the shadow taps taken. */
  get steps(): number {
    return this._steps;
  }

  get shadowTaps(): number {
    return this._shadowTaps;
  }

  /** The field samples a frame this hull costs when it covers so many pixels (compare the
   * scene's total with `VOLUME_SAMPLE_BUDGET`). */
  cost(coveredPixels: number): number {
    return coveredPixels * this._steps * (1 + this._shadowTaps);
  }

  dispose(): void {
    this.material.dispose();
    this.mesh.parent?.remove(this.mesh);
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private _audit(c: Record<string, any>): void {
    this._checked = true;
    auditBlock(`VolumeHull:${this.prefix}`, this._keys, VOLUME_HULL_KEYS, c, `volumeHullDefaults('${this.prefix}', Medium.${MEDIUM_NAMES[this.medium]})`);
  }
}
