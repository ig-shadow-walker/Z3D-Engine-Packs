// Standing shells (the reference's vfx/Shell.js): a dome, a blast cone, a train of rings, a sun
// disc or a pressure ball that a spell owns and holds, drawn once. The impact bursts
// (`ctx.bursts`) are the ones that are fired and forgotten; a shell stands while its spell tunes
// it. Both are exported from here, as in the reference.
//
// A shell reads one block of a spell's settings, named with a prefix (`domeRadius`, `domeGlow`,
// ...). It is driven with a life of 0..1, never with a radius: the shell goes from `radius` to
// `radiusEnd` itself, on the block's `expand` curve.
//
//   // In createShaders():
//   this.dome = new Shell({ mode: ShellMode.DOME, prefix: "dome", nodes: 40, sides: 56 });
//   this.group.add(this.dome.group);
//   this.shapes.push(...this.dome.shapes);
//   // In onSpawn():   this.dome.visible = true;
//   // Each frame:     this.dome.sync(settings.thunderclap, { origin, axis, side, span, t, fade, seed }, settings.global);
//   // In onDestroy(): this.dome.visible = false;
//
// The ring train (RING_TRAIN) is a standing wave: rings leave the origin a `spacing` apart at
// `ringSpeed`, fold off the far end and cross the ones still going out. Each ring reads the
// wave's envelope where it is: at a node it pinches to the axis and goes dark, at an antinode it
// blooms. `resonantSpacing(n)` is the spacing that fits `n` half-waves on the run (the nodes then
// stand still), `nodePosition(i)` is where they are and `standingAt(s)` the envelope.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { frame, fx } from "../frame";
import { createBeamRingGeometry, createBeamTubeGeometry } from "../geometry";
import { clamp, saturate } from "../math";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import { gradeUniforms, hookFieldsWesl } from "./hook_fields";
import { auditBlock, buildDefaults, buildKeys, num, str } from "./prefixed";
import shellWesl from "./shell.wesl?raw";

export { BurstMode, BurstSystem } from "../effects/bursts";

/** What a shell is. */
export const ShellMode = Object.freeze({
  /** A hemisphere on the floor. */
  DOME: 0,
  /** An open blast cone along an axis. */
  CONE: 1,
  /** A reflecting train of rings: standing waves. */
  RING_TRAIN: 2,
  /** A ground disc with a corona. */
  SUNDISC: 3,
  /** A near-invisible ball that is all rim. */
  PRESSURE: 4,
});

export const SHELL_MODE_NAMES = Object.freeze(["DOME", "CONE", "RING_TRAIN", "SUNDISC", "PRESSURE"]);

const TAU = Math.PI * 2;

/** One shell's settings, without the prefix. */
const SHELL_FIELDS = {
  // The expansion.
  radius: 0.6, // radius at t = 0, metres
  radiusEnd: 4.0, // radius at t = 1, metres
  expand: 5.0, // the curve between them: 1 - (1 - t)^expand; over 1 is fast then easing out
  height: 1.0, // how tall it is along its axis, times the radius
  span: 6.0, // the cone's length or the ring train's run, metres (state.span overrides it)
  lift: 0.04, // how far it hovers above its anchor along the axis, metres

  // The surface.
  displace: 0.22, // the billow along the normal, times the radius
  noiseScale: 1.8, // billow features per unit of radius
  noiseSpeed: 0.6, // how fast the billow crawls, Hz
  turbulence: 1.0, // a master on the billow

  // Shading.
  fill: 0.25, // how much body the shell keeps (0: rim only)
  rim: 1.0, // the rim's strength
  rimPower: 2.2, // how tight the rim is
  seal: 1.4, // dome: the brightness where it meets the floor
  sealWidth: 0.12, // how wide that band is, as a share of the sweep
  edge: 1.2, // cone: the brightness of the leading lip
  edgeWidth: 0.16, // how wide the lip is, as a share of the length
  coneCurve: 1.0, // cone: under 1 bells out early, over 1 stays needle-thin
  dissolve: 0.9, // how hard the dissolve over its life bites (0: it fades evenly)

  // The ring train.
  rings: 10, // how many rings are live
  spacing: 1.6, // metres between launched rings: the wavelength
  ringSpeed: 7.0, // metres a second they travel at
  ringThickness: 0.16, // one ring's thickness, metres
  ringSharp: 1.6, // how hard its profile falls off
  reflect: 1.0, // 0: rings die at the far end, 1: they come back whole
  standing: 1.0, // how much of the standing envelope shapes them
  swell: 0.45, // extra radius at an antinode, times the radius

  // The sun disc.
  coronaReach: 1.8, // how far past the rim the disc is drawn, times the radius
  corona: 1.3, // the brightness of the filaments licking off the rim
  coronaLength: 0.55, // how far they reach, times the radius
  coronaScale: 5.0, // filament features per radius
  coronaWarp: 0.45, // how far the filaments are bent out of straight spokes
  coronaSpeed: 0.7, // how fast they crawl, Hz
  coronaSharp: 0.72, // their threshold: low fills the corona in
  granule: 0.45, // convection cells across the disc's face
  granuleScale: 6.0, // cells per radius
  rimWidth: 0.18, // the hot band inside the rim, times the radius

  // Drawing.
  opacity: 1.0,
  glow: 1.8,
  softFade: 0.6, // metres over which it fades into what it touches

  // Colour.
  colorBody: "#2f6f9a",
  colorRim: "#d0f0ff", // the rim, the seal and the leading lip
  colorEdge: "#ffffff", // the hottest mark it has
  colorCorona: "#ffb44a", // the sun disc's filaments
};

const FIELD_NAMES = Object.freeze(Object.keys(SHELL_FIELDS));

/** What each mode changes from the neutral defaults. */
const MODE_DEFAULTS: Record<number, Record<string, number | string>> = {
  [ShellMode.CONE]: { fill: 0.14, rim: 1.2, rimPower: 1.6, displace: 0.12, radius: 0.05, radiusEnd: 2.4 },
  [ShellMode.RING_TRAIN]: { radius: 0.5, radiusEnd: 1.4, expand: 2, fill: 0, displace: 0, glow: 2.4 },
  [ShellMode.SUNDISC]: {
    radius: 0.4, radiusEnd: 3.2, height: 0.02, fill: 0.7, rim: 0.4, displace: 0, dissolve: 0.4, glow: 2.6, lift: 0.03,
    colorBody: "#ff9a1f", colorRim: "#ffe07a", colorEdge: "#ffffff", colorCorona: "#ffd27a",
  },
  [ShellMode.PRESSURE]: { fill: 0.02, rim: 1.6, rimPower: 3.4, displace: 0.06, dissolve: 1.2, glow: 1.2 },
};

/** The block to spread into a spell's settings: every key prefixed, tuned for the mode. */
export function shellDefaults(prefix = "shell", mode: number = ShellMode.DOME, overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return buildDefaults(FIELD_NAMES, SHELL_FIELDS, MODE_DEFAULTS[mode] ?? {}, prefix, overrides);
}

/** The bare name to prefixed name map for one shell. */
export function shellKeys(prefix = "shell"): Record<string, string> {
  return buildKeys(FIELD_NAMES, prefix);
}

/** What a spell tells a shell each frame: dice rolls and its life, never metres. */
export interface ShellState {
  origin?: THREE.Vector3 | null;
  /** Length 1; it starts as straight up. */
  axis?: THREE.Vector3 | null;
  /** Length 1: where the seam round the axis sits. */
  side?: THREE.Vector3 | null;
  /** Metres; 0 reads the block's `span`. */
  span?: number;
  /** 0..1 through the shell's life. */
  t?: number;
  fade?: number;
  seed?: number;
}

export interface ShellOptions {
  /** ShellMode.*; fixed once made. */
  mode?: number;
  /** The settings prefix ("shell"). */
  prefix?: string;
  /** Dome, cone and ball: samples along t, and facets around. */
  nodes?: number;
  sides?: number;
  /** Ring train: the most rings it can draw. */
  rings?: number;
  /** Facets around one ring or the disc. */
  segments?: number;
  renderOrder?: number;
  /** Gives the rim of a dome, cone or ball the direction to the camera. The reference never
   * does (its rim term reads a direction nothing sets), so its shells are drawn with the rim
   * dark and this is off. */
  viewRim?: boolean;
}

const WORLD_UP = new THREE.Vector3(0, 1, 0);
const _lat = new THREE.Vector3();

const DEFAULT_STATE: ShellState = { origin: null, axis: null, side: null, span: 0, t: 0, fade: 1, seed: 0 };

function shellUniforms(mode: number, viewRim: boolean): Record<string, number | THREE.Vector3 | THREE.Vector4 | THREE.Color> {
  const f = SHELL_FIELDS;
  return {
    uMode: mode, uViewRim: viewRim ? 1 : 0, uCount: 1,
    uOrigin: new THREE.Vector3(), uAxis: new THREE.Vector3(0, 1, 0), uSide: new THREE.Vector3(1, 0, 0),
    uSeed: 0, uAge: 0, uFade: 1,
    uRadius: f.radius, uHeight: f.height, uSpan: f.span, uLift: f.lift,
    uDisplace: f.displace, uNoiseScale: f.noiseScale, uNoiseSpeed: f.noiseSpeed,
    uFill: f.fill, uRim: f.rim, uRimPower: f.rimPower, uSeal: f.seal, uSealWidth: f.sealWidth, uEdge: f.edge, uEdgeWidth: f.edgeWidth, uConeCurve: f.coneCurve, uDissolve: f.dissolve,
    uSpacing: f.spacing, uRingSpeed: f.ringSpeed, uRingThickness: f.ringThickness, uRingSharp: f.ringSharp, uReflect: f.reflect, uStanding: f.standing, uSwell: f.swell,
    uCoronaReach: f.coronaReach, uCorona: f.corona, uCoronaLength: f.coronaLength, uCoronaScale: f.coronaScale, uCoronaWarp: f.coronaWarp, uCoronaSpeed: f.coronaSpeed, uCoronaSharp: f.coronaSharp,
    uGranule: f.granule, uGranuleScale: f.granuleScale, uRimWidth: f.rimWidth,
    uOpacity: 1, uGlow: f.glow, uSoftFade: f.softFade,
    uColorBody: new THREE.Color(0.18, 0.44, 0.6), uColorRim: new THREE.Color(0.82, 0.94, 1), uColorEdge: new THREE.Color(1, 1, 1), uColorCorona: new THREE.Color(1, 0.7, 0.29),
    uGlobalGlow: 1, uShaderIntensity: 1,
    // Graded with the picture while a spell holds the grade hook.
    ...gradeUniforms(),
  };
}

/** One shell's shape (the reference's `createShellMaterial`, with its mesh). */
export function createShellShape(geometry: THREE.BufferGeometry, mode: number = ShellMode.DOME, name = "Shell", viewRim = false): Shape {
  // The shader reads a ring's index from fx0; the grid has none.
  if (!geometry.getAttribute("fx0")) {
    geometry.setAttribute("fx0", new THREE.BufferAttribute(new Float32Array(geometry.getAttribute("position").count * 4), 4));
  }
  return makeShape(fx, { name, source: shellWesl, includes: [hookFieldsWesl], geometry, blend: "add", readsDepth: true, doubleSided: true, uniforms: shellUniforms(mode, viewRim) });
}

export class Shell {
  readonly mode: number;
  readonly prefix: string;
  readonly keys: Record<string, string>;
  /** The most rings it can draw (1 unless it is a ring train). */
  capacity: number;
  readonly group = new THREE.Group();
  readonly geometry: THREE.BufferGeometry;
  /** Its shape: add it to the spell's `shapes`. */
  readonly shapes: Shape[] = [];
  readonly material: THREE.Material;
  readonly mesh: THREE.Mesh;

  private readonly _origin = new THREE.Vector3();
  private readonly _axis = new THREE.Vector3(0, 1, 0);
  private readonly _sideRef = new THREE.Vector3(1, 0, 0);

  /** The settings as last read, with the global multipliers on: `sync` writes them, the
   * queries read them. */
  private readonly _r: Record<string, number> = {};
  private readonly _defaults: Record<string, unknown>;
  private _checked = false;

  constructor({ mode = ShellMode.DOME as number, prefix = "shell", nodes = 48, sides = 48, rings = 24, segments = 96, renderOrder = 14, viewRim = false }: ShellOptions = {}) {
    this.mode = mode;
    this.prefix = prefix;
    this.keys = shellKeys(prefix);
    this.capacity = Math.max(1, Math.round(rings));

    this.group.name = `Shell:${prefix}`;
    this.group.matrixAutoUpdate = false;

    if (mode === ShellMode.RING_TRAIN) {
      this.geometry = createBeamRingGeometry(this.capacity, segments);
    } else if (mode === ShellMode.SUNDISC) {
      // One ring with its inner lip at the centre is a disc.
      this.capacity = 1;
      this.geometry = createBeamRingGeometry(1, segments);
    } else {
      this.geometry = createBeamTubeGeometry(nodes, sides);
    }

    const shape = createShellShape(this.geometry, mode, `Shell:${prefix}`, viewRim);
    this.shapes.push(shape);
    this.material = shape.material;
    this.mesh = shape.mesh;
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = renderOrder;
    this.group.add(this.mesh);

    for (const name of FIELD_NAMES) {
      const value = (SHELL_FIELDS as Record<string, number | string>)[name];
      if (typeof value === "number") this._r[name] = value;
    }
    this._r.liveRadius = SHELL_FIELDS.radius;
    this._r.liveSpan = SHELL_FIELDS.span;
    this._r.count = this.capacity;

    this._defaults = shellDefaults(prefix, mode);
  }

  /** Always one. */
  get drawCalls(): number {
    return 1;
  }

  set visible(value: boolean) {
    this.group.visible = value;
  }

  get visible(): boolean {
    return this.group.visible;
  }

  /**
   * Reads everything from the settings again and feeds the shader.
   *
   * @param c      the spell's settings block (`settings.<id>`)
   * @param state  { origin, axis, side, span, t, fade, seed }: dice rolls and the life only
   * @param g      `settings.global`
   */
  sync(c: Record<string, any>, state?: ShellState | null, g: typeof settings.global = settings.global): void {
    const s = state || DEFAULT_STATE;
    const K = this.keys;
    const D = this._defaults as Record<string, number>;
    const DS = this._defaults as Record<string, string>;
    const r = this._r;
    const u = this.shapes[0].u;

    if (!this._checked) this.audit(c);

    if (s.origin) this._origin.copy(s.origin);
    if (s.axis) this._axis.copy(s.axis);
    if (s.side) this._sideRef.copy(s.side);
    if (this._axis.lengthSq() < 1e-8) this._axis.copy(WORLD_UP);
    this._axis.normalize();
    // The seam's reference has to be off the axis, or the frame collapses.
    _lat.copy(this._sideRef).addScaledVector(this._axis, -this._sideRef.dot(this._axis));
    if (_lat.lengthSq() < 1e-8) {
      this._sideRef.set(0, 0, 1).cross(this._axis);
      if (this._sideRef.lengthSq() < 1e-8) this._sideRef.set(1, 0, 0);
      this._sideRef.normalize();
    }

    const t = saturate(s.t ?? 0);

    // The expansion: both ends are settings, t is the spell's clock.
    r.radius = num(c[K.radius], D[K.radius]);
    r.radiusEnd = num(c[K.radiusEnd], D[K.radiusEnd]);
    r.expand = num(c[K.expand], D[K.expand]);
    const eased = 1 - Math.pow(1 - t, Math.max(r.expand, 0.05));
    r.liveRadius = Math.max(r.radius + (r.radiusEnd - r.radius) * eased, 1e-4);

    r.height = num(c[K.height], D[K.height]);
    r.span = num(c[K.span], D[K.span]);
    r.liveSpan = Math.max(s.span || r.span, 0.05);
    r.lift = num(c[K.lift], D[K.lift]);

    r.displace = num(c[K.displace], D[K.displace]) * g.turbulence * num(c[K.turbulence], D[K.turbulence]);
    r.noiseScale = num(c[K.noiseScale], D[K.noiseScale]) * g.noiseFrequency;
    r.noiseSpeed = num(c[K.noiseSpeed], D[K.noiseSpeed]) * g.noiseSpeed;

    r.fill = num(c[K.fill], D[K.fill]);
    r.rim = num(c[K.rim], D[K.rim]) * g.fresnel;
    r.rimPower = num(c[K.rimPower], D[K.rimPower]);
    r.seal = num(c[K.seal], D[K.seal]);
    r.sealWidth = num(c[K.sealWidth], D[K.sealWidth]);
    r.edge = num(c[K.edge], D[K.edge]);
    r.edgeWidth = num(c[K.edgeWidth], D[K.edgeWidth]);
    r.coneCurve = num(c[K.coneCurve], D[K.coneCurve]);
    r.dissolve = num(c[K.dissolve], D[K.dissolve]);

    r.count = clamp(Math.round(num(c[K.rings], D[K.rings])), 1, this.capacity);
    r.spacing = num(c[K.spacing], D[K.spacing]);
    r.ringSpeed = num(c[K.ringSpeed], D[K.ringSpeed]) * g.speed;
    r.ringThickness = num(c[K.ringThickness], D[K.ringThickness]);
    r.ringSharp = num(c[K.ringSharp], D[K.ringSharp]);
    r.reflect = num(c[K.reflect], D[K.reflect]);
    r.standing = num(c[K.standing], D[K.standing]);
    r.swell = num(c[K.swell], D[K.swell]);

    r.coronaReach = num(c[K.coronaReach], D[K.coronaReach]);
    r.corona = num(c[K.corona], D[K.corona]);
    r.coronaLength = num(c[K.coronaLength], D[K.coronaLength]);
    r.coronaScale = num(c[K.coronaScale], D[K.coronaScale]) * g.noiseFrequency;
    r.coronaWarp = num(c[K.coronaWarp], D[K.coronaWarp]);
    r.coronaSpeed = num(c[K.coronaSpeed], D[K.coronaSpeed]) * g.noiseSpeed;
    r.coronaSharp = num(c[K.coronaSharp], D[K.coronaSharp]);
    r.granule = num(c[K.granule], D[K.granule]);
    r.granuleScale = num(c[K.granuleScale], D[K.granuleScale]) * g.noiseFrequency;
    r.rimWidth = num(c[K.rimWidth], D[K.rimWidth]);

    r.opacity = num(c[K.opacity], D[K.opacity]) * g.opacity;
    r.glow = num(c[K.glow], D[K.glow]);
    r.softFade = num(c[K.softFade], D[K.softFade]);
    r.age = t;
    r.seed = s.seed ?? 0;
    r.fade = s.fade ?? 1;

    u.uOrigin.value.copy(this._origin);
    u.uAxis.value.copy(this._axis);
    u.uSide.value.copy(this._sideRef);
    u.uSeed.value = r.seed;
    u.uAge.value = r.age;
    u.uFade.value = r.fade;

    u.uRadius.value = r.liveRadius;
    u.uHeight.value = r.height;
    u.uSpan.value = r.liveSpan;
    u.uLift.value = r.lift;

    u.uDisplace.value = r.displace;
    u.uNoiseScale.value = r.noiseScale;
    u.uNoiseSpeed.value = r.noiseSpeed;

    u.uFill.value = r.fill;
    u.uRim.value = r.rim;
    u.uRimPower.value = r.rimPower;
    u.uSeal.value = r.seal;
    u.uSealWidth.value = r.sealWidth;
    u.uEdge.value = r.edge;
    u.uEdgeWidth.value = r.edgeWidth;
    u.uConeCurve.value = r.coneCurve;
    u.uDissolve.value = r.dissolve;

    u.uSpacing.value = r.spacing;
    u.uRingSpeed.value = r.ringSpeed;
    u.uRingThickness.value = r.ringThickness;
    u.uRingSharp.value = r.ringSharp;
    u.uReflect.value = r.reflect;
    u.uStanding.value = r.standing;
    u.uSwell.value = r.swell;

    u.uCoronaReach.value = r.coronaReach;
    u.uCorona.value = r.corona;
    u.uCoronaLength.value = r.coronaLength;
    u.uCoronaScale.value = r.coronaScale;
    u.uCoronaWarp.value = r.coronaWarp;
    u.uCoronaSpeed.value = r.coronaSpeed;
    u.uCoronaSharp.value = r.coronaSharp;
    u.uGranule.value = r.granule;
    u.uGranuleScale.value = r.granuleScale;
    u.uRimWidth.value = r.rimWidth;

    u.uOpacity.value = r.opacity;
    u.uGlow.value = r.glow;
    u.uSoftFade.value = r.softFade;
    u.uColorBody.value.copy(getColor(str(c[K.colorBody], DS[K.colorBody])));
    u.uColorRim.value.copy(getColor(str(c[K.colorRim], DS[K.colorRim])));
    u.uColorEdge.value.copy(getColor(str(c[K.colorEdge], DS[K.colorEdge])));
    u.uColorCorona.value.copy(getColor(str(c[K.colorCorona], DS[K.colorCorona])));
    u.uGlobalGlow.value = g.glow;
    u.uShaderIntensity.value = g.shaderIntensity;

    u.uCount.value = r.count;
    if (this.mode === ShellMode.RING_TRAIN) (this.geometry as THREE.InstancedBufferGeometry).instanceCount = r.count;
  }

  /** The shell's radius now, metres: what its rim is standing on. */
  get radius(): number {
    return this._r.liveRadius;
  }

  /** The run, metres: the cone's length or the ring train's line. */
  get span(): number {
    return this._r.liveSpan;
  }

  /** Rings drawn now (1 unless it is a ring train). */
  get instanceCount(): number {
    return this.mode === ShellMode.RING_TRAIN ? this._r.count : 1;
  }

  /** The standing wave's amplitude `s` metres along the run, 0..1: the shader's envelope, for a
   * spell that puts dust or a burst where the air is being squeezed. */
  standingAt(s: number): number {
    const r = this._r;
    const lambda = Math.max(r.spacing, 0.05);
    const k = TAU / lambda;
    const w = k * r.ringSpeed;
    const envelope = Math.abs(Math.sin(k * (s - r.liveSpan)));
    const breath = Math.abs(Math.cos(w * frame.uTime.value - k * r.liveSpan));
    const mixAmount = saturate(r.reflect * r.standing);
    return 1 + (envelope * breath - 1) * mixAmount;
  }

  /** Metres between neighbouring nodes: half a wavelength. */
  get nodeSpacing(): number {
    return Math.max(this._r.spacing, 0.05) * 0.5;
  }

  /** How many nodes fit on the run, with the one at the far end. */
  get nodeCount(): number {
    return Math.max(1, Math.floor(this._r.liveSpan / this.nodeSpacing) + 1);
  }

  /** Where node `i` is, counted back from the reflecting far end: node 0 is the far end. */
  nodePosition(i: number, out: THREE.Vector3): THREE.Vector3 {
    const s = Math.max(this._r.liveSpan - i * this.nodeSpacing, 0);
    return out.copy(this._origin).addScaledVector(this._axis, this._r.lift + s);
  }

  /** The wavelength that fits exactly `n` half-waves on the run, metres. Fed back as the block's
   * `spacing`, the nodes stop drifting and stand still. */
  resonantSpacing(n: number): number {
    return (2 * this._r.liveSpan) / Math.max(Math.round(n), 1);
  }

  /** Warns once about a settings block that lacks the shell's keys. */
  private audit(c: Record<string, any>): void {
    this._checked = true;
    auditBlock(`Shell:${this.prefix}`, this.keys, FIELD_NAMES, c, `shellDefaults('${this.prefix}', ShellMode.${SHELL_MODE_NAMES[this.mode]})`);
  }

  dispose(): void {
    this.geometry.dispose();
    this.material.dispose();
    this.group.parent?.remove(this.group);
  }
}
