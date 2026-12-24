// Filaments on parametric paths (the reference's vfx/FilamentPaths.js): one strip of ribbons
// drawn twice, a wide halo under a hot core, whose every path the vertex shader makes. A
// filament's role is found from its index and the live counts of four role slots, and the role
// picks the path it's threaded along: nine modes (PathMode).
//
// Fill the roles from the spell's settings every frame, in metres and radians, then sync:
//
//   this.paths = new FilamentPaths(this.group, { samples: 72, capacity: 48 });
//   // every frame:
//   const bolt = this.paths.role(0);
//   bolt.count = c.strands;
//   bolt.line(_hand, _target, c.sag, c.spreadNear, c.spread, c.spreadCurve, c.twist, c.twistSpeed, c.converge);
//   bolt.ends(0, 1, 0, 1);                 // pinned at the hand, tapering at the tip
//   bolt.draw(this.u, c.tipLength, -1e4, c.tipGlow);
//   this.paths.sync(_look, fade, this.seed);
//   // onDestroy: this.paths.clear();
//
// A ground-hugging role (MEANDER, RIM, a CHAIN that skims the floor) wants style()'s ground damp
// near 0.3 and draw()'s floor height at the floor, or its kinks bury half of it.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { frame, fx } from "../frame";
import { createBoltRibbonGeometry } from "../geometry";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import filamentWesl from "./filament_paths.wesl?raw";
import { disruptUniforms, hookFieldsWesl } from "./hook_fields";

/** Which parametric path a role is threaded along. */
export const PathMode = Object.freeze({
  /** The bolt: a straight axis, a fan opening downrange, and the kinks. */
  LINE: 0,
  /** A coil round the axis between two points. */
  HELIX: 1,
  /** Great slow loops round a point, each on its own inclined plane. */
  ORBIT: 2,
  /** A committed veer running outward from a centre. */
  MEANDER: 3,
  /** An arc travelling round a boundary, lifting over it at mid-span. */
  RIM: 4,
  /** A polyline through the scattered nodes, with a clock that lights it hop by hop. */
  CHAIN: 5,
  /** A sagging catenary between two points, slack to taut. */
  LINK: 6,
  /** A spiral collapsing from one radius to another as it travels. */
  SPIRAL_IN: 7,
  /** A branching fracture: trunk, branches, twigs. */
  CRACK: 8,
});

/** The two passes: the same ribbons, a different width and profile. */
export const FilamentPass = Object.freeze({
  CORE: 0, // the hot filament
  GLOW: 1, // the wide halo it sits in
});

/** Role slots a strip has. */
export const MAX_FILAMENT_ROLES = 4;

/** Nodes a CHAIN may thread. */
export const MAX_CHAIN_NODES = 12;

const _dir = new THREE.Vector3();
const _lat = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _flat = new THREE.Vector3();

/** The look every role shares, read fresh on every sync(); a missing field falls back to the
 * default in filamentLook(), so a settings block that uses these names works as it is. */
export interface FilamentLook {
  /** Half-width of the core ribbon, metres. */
  width?: number;
  /** The halo's half-width as a multiple of `width`. */
  glowWidth?: number;
  /** The halo's alpha against the core's. */
  glowOpacity?: number;
  /** Metres of sideways kink, before a role's own multiplier. */
  jitter?: number;
  /** Kinks a metre of path. */
  jitterScale?: number;
  /** 1..5 octaves of value noise. */
  octaves?: number;
  /** Amplitude multiplier an octave. */
  jitterFalloff?: number;
  /** How fast the kinks slide along, a second. */
  crawl?: number;
  /** 0..1 of the path the kink is eased in over at each end. */
  pinch?: number;
  /** Whole re-shapes a second. */
  restrike?: number;
  /** 0..1 depth of the whole bundle's brightness stutter. */
  flicker?: number;
  /** Steps a second the stutter is quantised to. */
  flickerSpeed?: number;
  /** 0..1 depth of each filament's own blink. */
  strandFlash?: number;
  /** Exponent on the core's edge falloff: higher is thinner. */
  coreSharp?: number;
  /** The same for the halo. */
  glowFalloff?: number;
  /** Metres of depth fade against the scene. */
  softFade?: number;
  opacity?: number;
  glow?: number;
  colorCore?: string;
  colorInner?: string;
  colorOuter?: string;
  colorHalo?: string;
  /** settings.global, for a spell that wants them: the first two multiply `jitter`. */
  randomness?: number;
  noiseStrength?: number;
  /** Multiplies `jitterScale`. */
  noiseFrequency?: number;
  /** Multiplies `crawl`. */
  noiseSpeed?: number;
  /** Multiplies `opacity`. */
  opacityScale?: number;
  /** Multiplies `glow`. */
  glowScale?: number;
}

/** The canonical look with its defaults. */
export function filamentLook(): Required<FilamentLook> {
  return {
    width: 0.032,
    glowWidth: 6.2,
    glowOpacity: 0.44,

    jitter: 1,
    jitterScale: 1.4,
    octaves: 4,
    jitterFalloff: 0.55,
    crawl: 2.4,
    pinch: 0.16,
    restrike: 21,

    flicker: 0.26,
    flickerSpeed: 30,
    strandFlash: 0.45,

    coreSharp: 4.4,
    glowFalloff: 2.3,
    softFade: 0.7,

    opacity: 1,
    glow: 2.2,
    colorCore: "#ffffff",
    colorInner: "#dcd2ff",
    colorOuter: "#8f6bff",
    colorHalo: "#290d8c",

    randomness: 1,
    noiseStrength: 1,
    noiseFrequency: 1,
    noiseSpeed: 1,
    opacityScale: 1,
    glowScale: 1,
  };
}

/** What both passes share by identity: one write moves the halo and the core together. */
interface RoleStore {
  uMode: THREE.Vector4;
  uCount: THREE.Vector4;
  uFrom: THREE.Vector4[];
  uTo: THREE.Vector4[];
  uShape: THREE.Vector4[];
  uShape2: THREE.Vector4[];
  uStyle: THREE.Vector4[];
  uEnds: THREE.Vector4[];
  uDraw: THREE.Vector4[];
  uNodes: THREE.Vector4[];
}

/** One of the four role slots. Every setter is positional (they're called every frame), takes
 * resolved metres and radians in the order of the two vectors it fills, and returns the role. */
export class FilamentRole {
  constructor(private readonly _u: RoleStore, readonly index: number) {
    this._u.uMode.setComponent(index, PathMode.LINE);
    this._u.uCount.setComponent(index, 0);
    this.style(1, 1, 1, 1);
    this.ends(1, 1, 1, 1);
    this.draw(2, 0.08, -1e4, 0);
  }

  /** Live filaments in this role. 0 retires it. */
  get count(): number {
    return this._u.uCount.getComponent(this.index);
  }
  set count(n: number) {
    this._u.uCount.setComponent(this.index, Math.max(0, Math.round(n)));
  }

  /** Shorthand for `count = 0`. */
  retire(): void {
    this._u.uCount.setComponent(this.index, 0);
  }

  /** The role's own modifiers on the shared look: a multiplier on the jitter, a multiplier on
   * the width, 0..1 alpha (how secondary the role is), and 0..1 on the kink's height (0.3 for
   * anything flat). */
  style(kink: number, width: number, dim: number, groundDamp: number): this {
    this._u.uStyle[this.index].set(kink, width, dim, groundDamp);
    return this;
  }

  /** How each end finishes, 0 (square) to 1 (tapered to nothing). A bolt leaving a hand wants
   * `ends(0, 1, 0, 1)`; an arc with two loose ends the default `ends(1, 1, 1, 1)`. */
  ends(fadeStart: number, fadeEnd: number, taperStart: number, taperEnd: number): this {
    this._u.uEnds[this.index].set(fadeStart, fadeEnd, taperStart, taperEnd);
    return this;
  }

  /** The travelling front and the floor: 0..1 of the path that exists (2 draws it whole), 0..1
   * of the path the front is smeared over, the height the result is kept above (-1e4 for none),
   * and the core colour added at the front. */
  draw(progress: number, tipLength: number, floorY: number, tipGlow: number): this {
    this._u.uDraw[this.index].set(progress, tipLength, floorY, tipGlow);
    return this;
  }

  /** LINE: the bolt. A straight axis bowed by `sag` (metres at mid-span; negative droops), a
   * fan `spreadNear` metres wide at `from` opening to `spread` at `to` (`spreadCurve` above 1
   * stays tight then flares), rolling `twist` turns end to end and `twistSpeed` turns a second;
   * `converge` 0..1 is how hard the far end is pinned to `to`. */
  line(from: THREE.Vector3, to: THREE.Vector3, sag: number, spreadNear: number, spread: number, spreadCurve: number, twist: number, twistSpeed: number, converge: number): this {
    return this._set(PathMode.LINE, from, to, sag, spreadNear, spread, spreadCurve, twist, twistSpeed, converge, 0);
  }

  /** HELIX: a coil wound round the axis, `radius` metres at `from` and `radiusEnd` at `to`,
   * `turns` full turns, turning `spin` turns a second, bowed by `sag`; `phaseSpread` 1 spreads
   * the filaments evenly round the coil; `taperCurve` is how late the radius changes. */
  helix(from: THREE.Vector3, to: THREE.Vector3, radius: number, radiusEnd: number, turns: number, spin: number, sag: number, phaseSpread: number, taperCurve: number): this {
    return this._set(PathMode.HELIX, from, to, radius, radiusEnd, turns, spin, sag, phaseSpread, taperCurve, 0);
  }

  /** ORBIT: loops round `centre`, about the axis towards `pole`. `arc` is the turns one
   * filament covers, `spin` turns a second, `wobble` 0..1 off a clean circle, `tilt` radians the
   * plane is tipped with `tiltSpread` radians of variation, `radiusJitter` a fraction. */
  orbit(centre: THREE.Vector3, pole: THREE.Vector3, radius: number, arc: number, spin: number, wobble: number, tilt: number, tiltSpread: number, radiusJitter: number): this {
    return this._set(PathMode.ORBIT, centre, pole, radius, arc, spin, wobble, tilt, tiltSpread, radiusJitter, 0);
  }

  /** MEANDER: a veer running out from `centre` in the plane whose normal points at `up`, from
   * `inner` metres to `reach` (`curve` below 1 sprints out), veering `wander` radians, lifting
   * `arch` metres at mid-span, floating `hug` metres over the plane, the whole crawl turning
   * `spin` turns a second. */
  meander(centre: THREE.Vector3, up: THREE.Vector3, inner: number, reach: number, curve: number, wander: number, arch: number, hug: number, spin: number): this {
    return this._set(PathMode.MEANDER, centre, up, inner, reach, curve, wander, arch, hug, spin, 0);
  }

  /** RIM: an arc travelling round a boundary of `radius` metres: `span` turns long, `speed`
   * turns a second, hopping `lift` metres at mid-span, `jitter` 0..1 radial wobble, `hug` metres
   * over the plane, `phase` turns of offset (for a second ring). */
  rim(centre: THREE.Vector3, up: THREE.Vector3, radius: number, span: number, speed: number, lift: number, jitter: number, hug: number, phase: number): this {
    return this._set(PathMode.RIM, centre, up, radius, span, speed, lift, jitter, hug, phase, 0);
  }

  /** CHAIN: a polyline through the nodes set with setNode(), from node 0 at `from` to the last
   * at `to`. `scatter` and `lift` scale the nodes' fractions (metres), each hop bows `sag`
   * metres and `bow` metres sideways, alternating. `lit` is the front in hops (far past the node
   * count lights it all), `hold` the hops a lit hop stays full, `overlap` the hops it then
   * decays over, `tip` how much of a hop the front is smeared over. */
  chain(from: THREE.Vector3, to: THREE.Vector3, scatter: number, lift: number, sag: number, bow: number, lit: number, hold: number, overlap: number, tip: number): this {
    return this._set(PathMode.CHAIN, from, to, scatter, lift, sag, bow, lit, hold, overlap, tip);
  }

  /** LINK: a catenary drooping `slack` metres (`curve`: 1 rope, 3 heavy chain, 0.01 a
   * parabola), swaying `swing` metres at `swingSpeed` radians a second; `taut` 1 pulls the sag
   * out; `spread` metres between parallel filaments. */
  link(from: THREE.Vector3, to: THREE.Vector3, slack: number, curve: number, swing: number, swingSpeed: number, taut: number, spread: number): this {
    return this._set(PathMode.LINK, from, to, slack, curve, swing, swingSpeed, taut, spread, 0, 0);
  }

  /** SPIRAL_IN: a spiral from `radius` at `from` collapsing to `radiusEnd` at `to`, `turns`
   * turns on the way, `spin` turns a second; `curve` above 1 lingers wide; `phaseSpread` 1
   * spreads the filaments evenly; `wobble` 0..1 radial. */
  spiralIn(from: THREE.Vector3, to: THREE.Vector3, radius: number, radiusEnd: number, turns: number, spin: number, curve: number, phaseSpread: number, wobble: number): this {
    return this._set(PathMode.SPIRAL_IN, from, to, radius, radiusEnd, turns, spin, curve, phaseSpread, wobble, 0);
  }

  /** CRACK: a fracture three generations deep. Filament 0 is the trunk from `from` to `to`; the
   * rest fork off it and off each other at `angle` radians (`spread` a fraction of variation),
   * each `lengthFrac` of its parent's length and `depthFalloff` shorter again a generation, no
   * earlier than `start` 0..1 along the parent, bowed `sag` metres; `forkBias` 0..1 slides the
   * split between branches and twigs. */
  crack(from: THREE.Vector3, to: THREE.Vector3, angle: number, lengthFrac: number, depthFalloff: number, spread: number, start: number, sag: number, forkBias: number): this {
    return this._set(PathMode.CRACK, from, to, angle, lengthFrac, depthFalloff, spread, start, sag, forkBias, 0);
  }

  private _set(mode: number, from: THREE.Vector3, to: THREE.Vector3, a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number): this {
    const i = this.index;
    const u = this._u;
    u.uMode.setComponent(i, mode);
    u.uFrom[i].set(from.x, from.y, from.z, 0);
    u.uTo[i].set(to.x, to.y, to.z, 0);
    u.uShape[i].set(a, b, c, d);
    u.uShape2[i].set(e, f, g, h);
    return this;
  }
}

function fillVector<T>(count: number, make: () => T): T[] {
  return Array.from({ length: count }, make);
}

export interface FilamentOptions {
  /** Nodes along one filament: the ceiling on how fine a kink can be. */
  samples?: number;
  /** The most filaments across all roles. */
  capacity?: number;
  /** The halo draws here, the core at +2. */
  renderOrder?: number;
}

export class FilamentPaths {
  readonly capacity: number;
  readonly geometry: THREE.InstancedBufferGeometry;
  /** The role blocks and the chain's nodes, shared by both passes. */
  readonly uniforms: RoleStore;
  readonly group = new THREE.Group();
  /** The halo, then the core. */
  readonly shapes: Shape[] = [];
  readonly materials: THREE.Material[] = [];
  readonly meshes: THREE.Mesh[] = [];
  readonly glowMaterial: THREE.Material;
  readonly coreMaterial: THREE.Material;
  readonly roles: FilamentRole[];
  private readonly glow: Shape;
  private readonly core: Shape;
  private _nodeCount = 2;

  /** @param parent the spell's group (or null: add `object3D` yourself) */
  constructor(parent: THREE.Object3D | null, options: FilamentOptions = {}) {
    const samples = Math.max(2, Math.round(options.samples ?? 72));
    this.capacity = Math.max(1, Math.round(options.capacity ?? 48));

    this.geometry = createBoltRibbonGeometry(samples, this.capacity);
    this.geometry.instanceCount = 0;

    const shared: RoleStore = {
      uMode: new THREE.Vector4(),
      uCount: new THREE.Vector4(),
      uFrom: fillVector(MAX_FILAMENT_ROLES, () => new THREE.Vector4()),
      uTo: fillVector(MAX_FILAMENT_ROLES, () => new THREE.Vector4(0, 1, 0, 0)),
      uShape: fillVector(MAX_FILAMENT_ROLES, () => new THREE.Vector4()),
      uShape2: fillVector(MAX_FILAMENT_ROLES, () => new THREE.Vector4()),
      uStyle: fillVector(MAX_FILAMENT_ROLES, () => new THREE.Vector4(1, 1, 1, 1)),
      uEnds: fillVector(MAX_FILAMENT_ROLES, () => new THREE.Vector4(1, 1, 1, 1)),
      uDraw: fillVector(MAX_FILAMENT_ROLES, () => new THREE.Vector4(2, 0.08, -1e4, 0)),
      uNodes: fillVector(MAX_CHAIN_NODES, () => new THREE.Vector4()),
    };
    this.uniforms = shared;

    this.group.name = "FilamentPaths";
    this.group.matrixAutoUpdate = false;

    // The halo first, so the core adds on top of it.
    const made: Shape[] = [];
    for (const pass of [FilamentPass.GLOW, FilamentPass.CORE]) {
      const glow = pass === FilamentPass.GLOW;
      const shape = makeShape(fx, {
        name: glow ? "FilamentPaths:halo" : "FilamentPaths:core",
        source: filamentWesl,
        includes: [hookFieldsWesl],
        geometry: this.geometry,
        blend: "add",
        readsDepth: true,
        uniforms: {
          ...shared,
          uNodeCount: 2, uPass: pass, uSeed: 0, uRestrike: 21, uFade: 1,
          uJitter: 1, uJitterScale: 1.4, uOctaves: 4, uJitterFalloff: 0.55, uCrawl: 2.4, uPinch: 0.16,
          uWidth: 0.032, uWidthScale: glow ? 6.2 : 1, uStrandFlash: 0.45, uFlickerSpeed: 30, uFlicker: 0.26,
          uCoreSharp: 4.4, uGlowFalloff: 2.3, uPassOpacity: glow ? 0.44 : 1, uSoftFade: 0.7, uOpacity: 1, uGlow: 2.2, uGlobalGlow: 1,
          uColorCore: new THREE.Color(1, 1, 1), uColorInner: new THREE.Color(0.86, 0.82, 1), uColorOuter: new THREE.Color(0.56, 0.42, 1), uColorHalo: new THREE.Color(0.16, 0.05, 0.55),
          ...disruptUniforms(),
        },
      });
      shape.mesh.renderOrder = (options.renderOrder ?? 11) + (glow ? 0 : 2);
      this.group.add(shape.mesh);
      this.shapes.push(shape);
      this.materials.push(shape.material);
      this.meshes.push(shape.mesh);
      made.push(shape);
    }
    [this.glow, this.core] = made;
    this.glowMaterial = this.glow.material;
    this.coreMaterial = this.core.material;

    this.roles = [];
    for (let i = 0; i < MAX_FILAMENT_ROLES; i++) this.roles.push(new FilamentRole(shared, i));

    // Two nodes is the least a chain has: a straight hop.
    this.setNode(0, 0, 0, 0);
    this.setNode(1, 1, 0, 0);

    if (parent) parent.add(this.group);
  }

  /** The two meshes. Add this to the spell's group if you passed no parent. */
  get object3D(): THREE.Group {
    return this.group;
  }

  /** Two: four roles or one, forty filaments or three. */
  get drawCalls(): number {
    return this.meshes.length;
  }

  /** Filaments drawn this frame, after the capacity clamp. */
  get liveCount(): number {
    return this.geometry.instanceCount;
  }

  set visible(v: boolean) {
    this.group.visible = v;
  }
  get visible(): boolean {
    return this.group.visible;
  }

  /** Role slot `i`, 0 to MAX_FILAMENT_ROLES - 1. */
  role(i: number): FilamentRole {
    return this.roles[i];
  }

  /** How many of the chain's nodes are live (2 to MAX_CHAIN_NODES); returns what it kept. */
  setNodeCount(n: number): number {
    this._nodeCount = Math.max(2, Math.min(MAX_CHAIN_NODES, Math.round(n)));
    for (const shape of this.shapes) shape.u.uNodeCount.value = this._nodeCount;
    return this._nodeCount;
  }

  get nodeCount(): number {
    return this._nodeCount;
  }

  /** One chain node as fractions: `along` 0..1 from the role's `from` to its `to`, `lateral`
   * -1..1 scaled by the role's scatter, `lift` 0..1 scaled by the role's lift. */
  setNode(i: number, along: number, lateral: number, lift: number): void {
    if (i < 0 || i >= MAX_CHAIN_NODES) return;
    this.uniforms.uNodes[i].set(along, lateral, lift, 0);
  }

  /** Where node `i` of a CHAIN role is, in metres (the shader's own line), so what a spell
   * fires at a node lands on it. */
  nodePoint(roleIndex: number, i: number, out: THREE.Vector3): THREE.Vector3 {
    const u = this.uniforms;
    const from = u.uFrom[roleIndex];
    const to = u.uTo[roleIndex];
    const shape = u.uShape[roleIndex];
    const f = u.uNodes[Math.max(0, Math.min(MAX_CHAIN_NODES - 1, i))];

    _flat.set(to.x - from.x, 0, to.z - from.z);
    if (_flat.lengthSq() > 1e-8) {
      _dir.copy(_flat).normalize();
      _lat.crossVectors(_up, _dir).normalize();
    } else {
      _lat.set(1, 0, 0);
    }

    out.set(from.x + (to.x - from.x) * f.x, from.y + (to.y - from.y) * f.x, from.z + (to.z - from.z) * f.x);
    out.addScaledVector(_lat, f.y * shape.x);
    out.y += f.z * shape.y;
    return out;
  }

  /** Gives both passes the look and the cast's state: every frame. `fade` is 1 while lit,
   * falling to 0 as it blows out; `seed` the cast's one dice roll. */
  sync(look: FilamentLook, fade = 1, seed = 0): void {
    // A role that overruns the capacity is cut short (earlier roles win), not wrapped into the
    // next role's filaments.
    const counts = this.uniforms.uCount;
    let total = 0;
    for (let i = 0; i < MAX_FILAMENT_ROLES; i++) {
      const want = counts.getComponent(i);
      const room = Math.max(0, this.capacity - total);
      const got = Math.min(want, room);
      counts.setComponent(i, got);
      total += got;
    }
    this.geometry.instanceCount = total;

    const randomness = look.randomness ?? 1;
    for (const shape of this.shapes) {
      const u = shape.u;
      u.uFade.value = fade;
      u.uSeed.value = seed;
      u.uRestrike.value = look.restrike ?? 21;

      // The kinks: the one place the global noise multipliers bite.
      u.uJitter.value = (look.jitter ?? 1) * randomness * (look.noiseStrength ?? 1);
      u.uJitterScale.value = (look.jitterScale ?? 1.4) * (look.noiseFrequency ?? 1);
      u.uOctaves.value = Math.round(look.octaves ?? 4);
      u.uJitterFalloff.value = look.jitterFalloff ?? 0.55;
      u.uCrawl.value = (look.crawl ?? 2.4) * (look.noiseSpeed ?? 1);
      u.uPinch.value = look.pinch ?? 0.16;

      u.uWidth.value = look.width ?? 0.032;
      u.uStrandFlash.value = look.strandFlash ?? 0.45;
      u.uFlickerSpeed.value = look.flickerSpeed ?? 30;
      u.uFlicker.value = look.flicker ?? 0.26;
      u.uCoreSharp.value = look.coreSharp ?? 4.4;
      u.uGlowFalloff.value = look.glowFalloff ?? 2.3;
      u.uSoftFade.value = look.softFade ?? 0.7;

      u.uOpacity.value = (look.opacity ?? 1) * (look.opacityScale ?? 1);
      u.uGlow.value = (look.glow ?? 2.2) * (look.glowScale ?? 1);
      u.uGlobalGlow.value = settings.global.glow;
      u.uColorCore.value.copy(getColor(look.colorCore ?? "#ffffff"));
      u.uColorInner.value.copy(getColor(look.colorInner ?? "#dcd2ff"));
      u.uColorOuter.value.copy(getColor(look.colorOuter ?? "#8f6bff"));
      u.uColorHalo.value.copy(getColor(look.colorHalo ?? "#290d8c"));

      shape.floor.value = frame.castFloor;
    }
    // The only two numbers the passes don't share.
    this.glow.u.uWidthScale.value = look.glowWidth ?? 6.2;
    this.glow.u.uPassOpacity.value = look.glowOpacity ?? 0.44;
  }

  /** Retires every role and stops drawing (a spell's onDestroy); it can be used again. */
  clear(): void {
    this.uniforms.uCount.set(0, 0, 0, 0);
    this.geometry.instanceCount = 0;
    for (const shape of this.shapes) shape.u.uFade.value = 0;
  }

  dispose(): void {
    this.geometry.dispose();
    for (const material of this.materials) material.dispose();
    this.group.parent?.remove(this.group);
  }
}
