// Tubes (the reference's vfx/Tube.js): a rod of light along a path, drawn three times as a core
// weighted towards its axis, a sheath weighted towards its silhouette and a wide halo. The path
// is a chord, a cracking whip, a standing vortex, a growing vine or a bow.
//
// A tube reads one block of a spell's settings, named with a prefix (`threadRadius`,
// `threadGlow`, ...); every metre is read from it each frame, so a standing tube follows its
// settings. The queries (`radiusAt`, `pointAt`, `tangentAt`, the tip and the crack) mirror the
// shader's shape, for particles and lights that ride the tube; the axis's slow drift (`wander`)
// is the one thing they leave out.
//
//   // In createShaders():
//   this.thread = new Tube({ path: TubePath.STRAIGHT, prefix: "thread", nodes: 48, sides: 8, renderOrder: 12 });
//   this.group.add(this.thread.group);
//   this.shapes.push(...this.thread.shapes);
//   // In onSpawn():   this.thread.visible = true;
//   // Each frame:     this.thread.sync(settings.slipstream, { origin, target, side, progress, fade, widthFade, seed, time }, settings.global);
//   // In onDestroy(): this.thread.visible = false;

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { frame, fx } from "../frame";
import { createBeamTubeGeometry } from "../geometry";
import { clamp, saturate, smoothstep } from "../math";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import { disruptUniforms, hookFieldsWesl } from "./hook_fields";
import { auditBlock, buildDefaults, buildKeys, num, str } from "./prefixed";
import tubeWesl from "./tube.wesl?raw";

/** The shape of a tube's axis. */
export const TubePath = Object.freeze({
  /** A chord: the beam. */
  STRAIGHT: 0,
  /** A loop travelling from the handle to the tip. */
  WHIP: 1,
  /** A vortex profile standing on the floor. */
  FUNNEL: 2,
  /** Grows from its base, tapers to nothing, recoils on a spring. */
  VINE: 3,
  /** A bow with an apex that can sit anywhere along it. */
  ARC: 4,
});

/** One of a tube's three draws. */
export const TubeLayer = Object.freeze({
  /** The rod, weighted towards its axis. */
  CORE: 0,
  /** The hollow round it, weighted towards its silhouette. */
  SHEATH: 1,
  /** The wide bloom, silhouette only. */
  HALO: 2,
});

export const TUBE_PATH_NAMES = Object.freeze(["STRAIGHT", "WHIP", "FUNNEL", "VINE", "ARC"]);

const TAU = Math.PI * 2;

/** The length a whip's loop eats, per (amplitude² / width). */
const WHIP_EATEN = 0.6266570686577501;

/** One tube's settings, without the prefix, and their neutral defaults. */
const TUBE_FIELDS = {
  // The radius profile (straight, whip and arc).
  radius: 0.62, // half-width at the far end, metres
  radiusNear: 0.22, // half-width at the muzzle, metres
  radiusCurve: 0.7, // under 1 opens early, over 1 stays thin then opens late
  flare: 0.9, // extra half-width where it lands, times the radius
  flareWidth: 0.22, // how much of the far end flares, as a share of the length
  throb: 0.06, // breathing, times the radius
  throbScale: 2.4,
  throbSpeed: 1.6,

  // The axis.
  wander: 0.06, // smooth drift of the axis, metres
  wanderScale: 0.9,
  wanderSpeed: 0.7,

  // The surface.
  ripple: 0.12, // radial break-up of the barrel, times the radius
  rippleBands: 1.6,
  rippleScale: 3.2,
  rippleSpeed: 2.4,
  streak: 0.9, // filaments streaming down the surface
  streakSharp: 0.45, // 0 a soft wash, 1 hard threads
  streakScale: 5.5,
  streakBands: 2.6,
  streakGlow: 1.1, // how hard the sheath's filaments burn to the core's colour
  flowSpeed: 7.0,
  bands: 0.0, // rings along the length, cycles per length (0: none)
  bandSharp: 2.0,
  bandDepth: 0.5,
  bandSpeed: 0.6,

  // The three layers.
  coreWidth: 0.38, // the core's radius, times the profile
  coreFill: 0.85,
  coreSharp: 1.4,
  edgePower: 2.2,
  sheathWidth: 1.0,
  sheathRim: 0.9,
  sheathFill: 0.18,
  sheathOpacity: 0.9,
  haloWidth: 1.9,
  haloRim: 3.4,
  haloOpacity: 0.5,

  // The ends.
  muzzleGlow: 1.5,
  muzzleLength: 0.1, // as a share of the length
  tipGlow: 1.6,
  tipLength: 0.06,

  // Whip.
  waveRate: 1.35, // loops per second from the handle to the tip
  waveWidth: 0.16,
  waveAmp: 0.3,
  waveGain: 2.2,
  waveCurve: 1.6,
  waveRoll: 0.0, // the plane the loop cracks in, radians (0: vertical)
  sag: 0.12, // how far it hangs under its own weight, metres
  crackRatio: 1.0, // tip speed over wave speed at which the crack fires

  // Funnel.
  throat: 0.55, // the vortex's waist, metres
  skirtFlare: 1.6,
  skirtHeight: 0.24,
  skirtCurve: 1.7,
  mouthFlare: 2.4,
  mouthStart: 0.55,
  mouthCurve: 1.4,
  spin: 0.9, // turns per second
  spinTwist: 1.6,
  sway: 0.35, // how far the axis precesses, metres
  swayScale: 0.5,
  swaySpeed: 0.25,
  swayCurve: 1.8,

  // Vine.
  tipTaper: 1.3,
  meander: 0.18, // helical wander of the stem, metres
  meanderTurns: 1.4,
  recoilAmp: 0.35, // how far the spring pulls the tip back, as a share
  recoilFreq: 2.6,
  recoilDamp: 3.4,
  recoilSway: 0.6,

  // Arc.
  arcHeight: 2.6, // the apex's height above the chord, metres
  arcLateral: 0.0,
  arcBias: 0.5, // where the apex sits, 0..1 along the chord
  arcCurve: 1.0,

  // Rendering.
  opacity: 1.0,
  glow: 2.2,
  softFade: 0.6, // metres of fade against the opaque scene

  // Colours.
  colorCore: "#ffffff",
  colorInner: "#d2f5ff",
  colorOuter: "#4ac7ff",
  colorHalo: "#0d33d9",
};

const FIELD_NAMES = Object.freeze(Object.keys(TUBE_FIELDS));

/** What each path changes from the neutral defaults. */
const PATH_DEFAULTS: Record<number, Record<string, number>> = {
  [TubePath.WHIP]: { radius: 0.16, radiusNear: 0.09, radiusCurve: 1.6, flare: 0, flareWidth: 0.1, wander: 0.02, streakScale: 9, glow: 2.6, tipGlow: 2.4, tipLength: 0.04 },
  [TubePath.FUNNEL]: {
    flare: 0, flareWidth: 0.1, throb: 0.03, wander: 0.05, rippleScale: 2.2, streakScale: 2.6, flowSpeed: -2.5, streakSharp: 0.6,
    coreWidth: 0.94, coreFill: 0.2, sheathWidth: 1.0, haloWidth: 1.22, haloRim: 2.2, glow: 1.2,
  },
  [TubePath.VINE]: { radius: 0.22, throb: 0.02, wander: 0.03, ripple: 0.25, streak: 0.35, bands: 7, bandDepth: 0.45, coreWidth: 0.55, coreFill: 0.5, haloWidth: 1.5, haloRim: 2.6, glow: 1.1 },
  [TubePath.ARC]: { flare: 0.3, flareWidth: 0.3 },
};

/** A settings fragment for one tube: its fields with the prefix on, at the path's defaults. */
export function tubeDefaults(prefix = "tube", path: number = TubePath.STRAIGHT, overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return buildDefaults(FIELD_NAMES, TUBE_FIELDS, PATH_DEFAULTS[path] ?? {}, prefix, overrides);
}

/** The bare name to prefixed name map for one tube. */
export function tubeKeys(prefix = "tube"): Record<string, string> {
  return buildKeys(FIELD_NAMES, prefix);
}

/** What a spell tells a tube each frame: rolls and times only. */
export interface TubeState {
  /** The ends and the cast's side, in the spell's space (left out: as they were). */
  origin?: THREE.Vector3 | null;
  target?: THREE.Vector3 | null;
  side?: THREE.Vector3 | null;
  /** 0..1 of the column that exists yet. */
  progress?: number;
  /** Its alpha. */
  fade?: number;
  /** Its radius: the collapse to a thread. */
  widthFade?: number;
  /** A roll from the cast. */
  seed?: number;
  /** Seconds since the path's own beat began. */
  time?: number;
  /** Vine: the front, 0..1. */
  grow?: number;
  /** Vine: seconds since the recoil was set off (under 0: not yet). */
  snapAge?: number;
}

const DEFAULT_STATE: TubeState = { origin: null, target: null, side: null, progress: 1, fade: 1, widthFade: 1, seed: 0, time: 0, grow: 1, snapAge: -1 };

export interface TubeOptions {
  path?: number;
  prefix?: string;
  /** Rings along its length, and facets round it. */
  nodes?: number;
  sides?: number;
  /** The halo's; the sheath draws one later and the core two. */
  renderOrder?: number;
}

const _lat = new THREE.Vector3();
const _pa = new THREE.Vector3();
const _pb = new THREE.Vector3();

function tubeUniforms(layer: number, path: number): Record<string, number | THREE.Vector3 | THREE.Vector4 | THREE.Color> {
  const f = TUBE_FIELDS;
  return {
    // The scene hooks' disruption field: the hooks' own vectors, so the tube follows them.
    ...disruptUniforms(),
    uPath: path, uLayer: layer,
    uOrigin: new THREE.Vector3(), uTarget: new THREE.Vector3(0, 0, 1), uSide: new THREE.Vector3(1, 0, 0),
    uSeed: 0, uProgress: 1, uFade: 1, uWidthFade: 1,
    uRadius: f.radius, uRadiusNear: f.radiusNear, uRadiusCurve: f.radiusCurve, uRadiusScale: 1, uFlare: f.flare, uFlareWidth: f.flareWidth,
    uThrob: f.throb, uThrobScale: f.throbScale, uThrobSpeed: f.throbSpeed,
    uWander: f.wander, uWanderScale: f.wanderScale, uWanderSpeed: f.wanderSpeed,
    uWavePhase: 0, uWaveWidth: f.waveWidth, uWaveAmp: f.waveAmp, uWaveGain: f.waveGain, uWaveCurve: f.waveCurve, uWaveRoll: f.waveRoll, uSag: f.sag,
    uThroat: f.throat, uSkirtFlare: f.skirtFlare, uSkirtHeight: f.skirtHeight, uSkirtCurve: f.skirtCurve, uMouthFlare: f.mouthFlare, uMouthStart: f.mouthStart, uMouthCurve: f.mouthCurve,
    uSpin: f.spin, uSpinTwist: f.spinTwist, uSway: f.sway, uSwayScale: f.swayScale, uSwaySpeed: f.swaySpeed, uSwayCurve: f.swayCurve,
    uGrow: 1, uTipTaper: f.tipTaper, uMeander: f.meander, uMeanderTurns: f.meanderTurns, uRecoil: 1, uRecoilSway: f.recoilSway,
    uArcHeight: f.arcHeight, uArcLateral: f.arcLateral, uArcBias: f.arcBias, uArcCurve: f.arcCurve,
    uRipple: f.ripple, uRippleBands: f.rippleBands, uRippleScale: f.rippleScale, uRippleSpeed: f.rippleSpeed,
    uStreak: f.streak, uStreakSharp: f.streakSharp, uStreakScale: f.streakScale, uStreakBands: f.streakBands, uStreakGlow: f.streakGlow, uFlowSpeed: f.flowSpeed,
    uBands: f.bands, uBandSharp: f.bandSharp, uBandDepth: f.bandDepth, uBandSpeed: f.bandSpeed,
    uCoreSharp: f.coreSharp, uCoreFill: f.coreFill, uEdgePower: f.edgePower, uSheathRim: f.sheathRim, uSheathFill: f.sheathFill, uHaloRim: f.haloRim, uLayerOpacity: 1,
    uMuzzleGlow: f.muzzleGlow, uMuzzleLength: f.muzzleLength, uTipGlow: f.tipGlow, uTipLength: f.tipLength,
    uOpacity: 1, uGlow: f.glow, uSoftFade: f.softFade,
    uColorCore: new THREE.Color(1, 1, 1), uColorInner: new THREE.Color(0.82, 0.96, 1), uColorOuter: new THREE.Color(0.29, 0.78, 1), uColorHalo: new THREE.Color(0.05, 0.2, 0.85),
    uGlobalGlow: 1,
  };
}

/** One layer of a tube: a mesh on `geometry` drawn with the tube's shader. */
export function createTubeShape(geometry: THREE.BufferGeometry, layer: number = TubeLayer.CORE, path: number = TubePath.STRAIGHT, name = "Tube"): Shape {
  return makeShape(fx, { name, source: tubeWesl, includes: [hookFieldsWesl], geometry, blend: "add", readsDepth: true, uniforms: tubeUniforms(layer, path) });
}

export class Tube {
  readonly path: number;
  readonly prefix: string;
  readonly keys: Record<string, string>;
  readonly group = new THREE.Group();
  readonly geometry: THREE.BufferGeometry;
  /** Its shapes (the halo, the sheath, the core): add them to the spell's `shapes`. */
  readonly shapes: Shape[] = [];
  readonly materials: Record<string, THREE.Material> = {};
  readonly meshes: Record<string, THREE.Mesh> = {};
  private readonly order: [Shape, number][];

  // The frame, worked out once a sync and used by every query.
  private readonly _origin = new THREE.Vector3();
  private readonly _target = new THREE.Vector3();
  private readonly _sideRef = new THREE.Vector3(1, 0, 0);
  private readonly _dir = new THREE.Vector3(0, 0, 1);
  private readonly _n1 = new THREE.Vector3(1, 0, 0);
  private readonly _n2 = new THREE.Vector3(0, 1, 0);
  private readonly _up = new THREE.Vector3(0, 1, 0);
  private readonly _side = new THREE.Vector3(1, 0, 0);
  private _span = 1;

  /** The settings as last read, with the global multipliers on: `sync` writes them, the
   * queries read them. */
  private readonly _r: Record<string, number> = {};

  /** Where the tip is, in the spell's space. */
  readonly tipPoint = new THREE.Vector3();
  /** How fast it moves, metres a second. */
  tipSpeed = 0;
  /** How fast a whip's loop travels, metres a second. */
  waveSpeed = 0;
  /** A whip's crack: `fired` is true for the one frame its tip goes over the crack speed. */
  readonly crack = { fired: false, point: new THREE.Vector3(), speed: 0, at: 0 };
  private _armed = false;
  private readonly _defaults: Record<string, unknown>;
  private _checked = false;

  constructor({ path = TubePath.STRAIGHT as number, prefix = "tube", nodes = 96, sides = 26, renderOrder = 11 }: TubeOptions = {}) {
    this.path = path;
    this.prefix = prefix;
    this.keys = tubeKeys(prefix);

    this.group.name = `Tube:${prefix}`;
    this.group.matrixAutoUpdate = false;

    // One geometry, three shapes.
    this.geometry = createBeamTubeGeometry(nodes, sides);

    const made: Record<string, Shape> = {};
    // Halo first, then sheath, then core.
    for (const [layer, name, order] of [[TubeLayer.HALO, "halo", renderOrder], [TubeLayer.SHEATH, "sheath", renderOrder + 1], [TubeLayer.CORE, "core", renderOrder + 2]] as [number, string, number][]) {
      const shape = createTubeShape(this.geometry, layer, path, `Tube:${prefix}:${name}`);
      shape.mesh.renderOrder = order;
      this.group.add(shape.mesh);
      this.shapes.push(shape);
      this.materials[name] = shape.material;
      this.meshes[name] = shape.mesh;
      made[name] = shape;
    }
    this.order = [[made.core, TubeLayer.CORE], [made.sheath, TubeLayer.SHEATH], [made.halo, TubeLayer.HALO]];

    for (const name of FIELD_NAMES) {
      const value = (TUBE_FIELDS as Record<string, number | string>)[name];
      if (typeof value === "number") this._r[name] = value;
    }
    this._r.grow = 1;
    this._r.recoil = 1;
    this._r.widthFade = 1;
    this._r.wavePhase = 0;

    this._defaults = tubeDefaults(prefix, path);
  }

  /** Always three: core, sheath and halo. */
  get drawCalls(): number {
    return 3;
  }

  set visible(value: boolean) {
    this.group.visible = value;
  }

  get visible(): boolean {
    return this.group.visible;
  }

  /** Reads everything from the settings and feeds the three layers. Call it every frame.
   * `c`: the spell's settings; `state`: rolls and times; `g`: the global multipliers. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  sync(c: Record<string, any>, state?: TubeState | null, g: typeof settings.global = settings.global): void {
    const s = state || DEFAULT_STATE;
    const K = this.keys;
    const D = this._defaults as Record<string, number>;
    const r = this._r;

    if (!this._checked) this.audit(c);

    // The cast's own geometry.
    if (s.origin) this._origin.copy(s.origin);
    if (s.target) this._target.copy(s.target);
    if (s.side) this._sideRef.copy(s.side);
    this.buildFrame();

    // Profile.
    r.radius = num(c[K.radius], D[K.radius]);
    r.radiusNear = num(c[K.radiusNear], D[K.radiusNear]);
    r.radiusCurve = num(c[K.radiusCurve], D[K.radiusCurve]);
    r.flare = num(c[K.flare], D[K.flare]);
    r.flareWidth = num(c[K.flareWidth], D[K.flareWidth]);
    r.throb = num(c[K.throb], D[K.throb]);
    r.throbScale = num(c[K.throbScale], D[K.throbScale]);
    r.throbSpeed = num(c[K.throbSpeed], D[K.throbSpeed]) * g.animationSpeed;
    r.widthFade = s.widthFade ?? 1;

    // Funnel.
    r.throat = num(c[K.throat], D[K.throat]);
    r.skirtFlare = num(c[K.skirtFlare], D[K.skirtFlare]);
    r.skirtHeight = num(c[K.skirtHeight], D[K.skirtHeight]);
    r.skirtCurve = num(c[K.skirtCurve], D[K.skirtCurve]);
    r.mouthFlare = num(c[K.mouthFlare], D[K.mouthFlare]);
    r.mouthStart = num(c[K.mouthStart], D[K.mouthStart]);
    r.mouthCurve = num(c[K.mouthCurve], D[K.mouthCurve]);
    r.sway = num(c[K.sway], D[K.sway]);
    r.swayScale = num(c[K.swayScale], D[K.swayScale]);
    r.swaySpeed = num(c[K.swaySpeed], D[K.swaySpeed]) * g.animationSpeed;
    r.swayCurve = num(c[K.swayCurve], D[K.swayCurve]);

    // Whip.
    const time = s.time ?? 0;
    r.waveRate = num(c[K.waveRate], D[K.waveRate]) * g.animationSpeed;
    r.waveWidth = num(c[K.waveWidth], D[K.waveWidth]);
    r.waveAmp = num(c[K.waveAmp], D[K.waveAmp]);
    r.waveGain = num(c[K.waveGain], D[K.waveGain]);
    r.waveCurve = num(c[K.waveCurve], D[K.waveCurve]);
    r.waveRoll = num(c[K.waveRoll], D[K.waveRoll]);
    r.sag = num(c[K.sag], D[K.sag]);
    r.crackRatio = num(c[K.crackRatio], D[K.crackRatio]);
    // The loop's position along the whip: it enters at the handle at 0 and leaves the tip at 1.
    r.wavePhase = time * r.waveRate;

    // Vine.
    r.grow = saturate(s.grow ?? 1);
    r.tipTaper = num(c[K.tipTaper], D[K.tipTaper]);
    r.meander = num(c[K.meander], D[K.meander]);
    r.meanderTurns = num(c[K.meanderTurns], D[K.meanderTurns]);
    r.recoilAmp = num(c[K.recoilAmp], D[K.recoilAmp]);
    r.recoilFreq = num(c[K.recoilFreq], D[K.recoilFreq]) * g.animationSpeed;
    r.recoilDamp = num(c[K.recoilDamp], D[K.recoilDamp]);
    r.recoilSway = num(c[K.recoilSway], D[K.recoilSway]);
    const snapAge = s.snapAge ?? -1;
    r.snapAge = snapAge;
    r.recoil = this.springAt(snapAge);

    // Arc.
    r.arcHeight = num(c[K.arcHeight], D[K.arcHeight]);
    r.arcLateral = num(c[K.arcLateral], D[K.arcLateral]);
    r.arcBias = num(c[K.arcBias], D[K.arcBias]);
    r.arcCurve = num(c[K.arcCurve], D[K.arcCurve]);

    // Surface.
    r.ripple = num(c[K.ripple], D[K.ripple]) * g.noiseStrength;
    r.rippleBands = num(c[K.rippleBands], D[K.rippleBands]);
    r.rippleScale = num(c[K.rippleScale], D[K.rippleScale]) * g.noiseFrequency;
    r.rippleSpeed = num(c[K.rippleSpeed], D[K.rippleSpeed]) * g.noiseSpeed;
    r.streak = num(c[K.streak], D[K.streak]);
    r.streakSharp = num(c[K.streakSharp], D[K.streakSharp]);
    r.streakScale = num(c[K.streakScale], D[K.streakScale]) * g.noiseFrequency;
    r.streakBands = num(c[K.streakBands], D[K.streakBands]);
    r.streakGlow = num(c[K.streakGlow], D[K.streakGlow]);
    r.flowSpeed = num(c[K.flowSpeed], D[K.flowSpeed]) * g.noiseSpeed;
    r.bands = num(c[K.bands], D[K.bands]);
    r.bandSharp = num(c[K.bandSharp], D[K.bandSharp]);
    r.bandDepth = num(c[K.bandDepth], D[K.bandDepth]);
    r.bandSpeed = num(c[K.bandSpeed], D[K.bandSpeed]) * g.animationSpeed;
    r.spin = num(c[K.spin], D[K.spin]) * g.animationSpeed;
    r.spinTwist = num(c[K.spinTwist], D[K.spinTwist]);
    // The drift is noise: it answers to the noise sliders and to randomness.
    r.wander = num(c[K.wander], D[K.wander]) * g.randomness * g.noiseStrength;
    r.wanderScale = num(c[K.wanderScale], D[K.wanderScale]) * g.noiseFrequency;
    r.wanderSpeed = num(c[K.wanderSpeed], D[K.wanderSpeed]) * g.noiseSpeed;

    // Layers, ends, render.
    r.coreWidth = num(c[K.coreWidth], D[K.coreWidth]);
    r.coreFill = num(c[K.coreFill], D[K.coreFill]);
    r.coreSharp = num(c[K.coreSharp], D[K.coreSharp]);
    r.edgePower = num(c[K.edgePower], D[K.edgePower]);
    r.sheathWidth = num(c[K.sheathWidth], D[K.sheathWidth]);
    r.sheathRim = num(c[K.sheathRim], D[K.sheathRim]);
    r.sheathFill = num(c[K.sheathFill], D[K.sheathFill]);
    r.sheathOpacity = num(c[K.sheathOpacity], D[K.sheathOpacity]);
    r.haloWidth = num(c[K.haloWidth], D[K.haloWidth]);
    r.haloRim = num(c[K.haloRim], D[K.haloRim]);
    r.haloOpacity = num(c[K.haloOpacity], D[K.haloOpacity]);
    r.muzzleGlow = num(c[K.muzzleGlow], D[K.muzzleGlow]);
    r.muzzleLength = num(c[K.muzzleLength], D[K.muzzleLength]);
    r.tipGlow = num(c[K.tipGlow], D[K.tipGlow]);
    r.tipLength = num(c[K.tipLength], D[K.tipLength]);
    r.opacity = num(c[K.opacity], D[K.opacity]) * g.opacity;
    r.glow = num(c[K.glow], D[K.glow]);
    r.softFade = num(c[K.softFade], D[K.softFade]);

    r.seed = s.seed ?? 0;
    r.progress = this.path === TubePath.VINE ? r.grow : (s.progress ?? 1);
    r.fade = s.fade ?? 1;

    this.measureTip();

    const defaults = this._defaults as Record<string, string>;
    const core = getColor(str(c[K.colorCore], defaults[K.colorCore]));
    const inner = getColor(str(c[K.colorInner], defaults[K.colorInner]));
    const outer = getColor(str(c[K.colorOuter], defaults[K.colorOuter]));
    const halo = getColor(str(c[K.colorHalo], defaults[K.colorHalo]));
    for (const [shape, layer] of this.order) this.push(shape, layer, core, inner, outer, halo, g.glow);
  }

  /** The half-width at `t` along the tube (0..1), metres, before a layer's own width (times
   * `coreWidth`, `sheathWidth` or `haloWidth` for one layer's silhouette). */
  radiusAt(t: number): number {
    const r = this._r;
    const u = saturate(t);
    let out: number;

    if (this.path === TubePath.FUNNEL) {
      const skirt = r.skirtFlare * Math.pow(1 - smoothstep(0, Math.max(r.skirtHeight, 1e-3), u), Math.max(r.skirtCurve, 0.05));
      const mouth = r.mouthFlare * Math.pow(smoothstep(Math.min(r.mouthStart, 0.99), 1, u), Math.max(r.mouthCurve, 0.05));
      out = r.throat + skirt + mouth;
    } else if (this.path === TubePath.VINE) {
      const s = saturate(u / Math.max(r.grow, 1e-3));
      out = r.radius * Math.pow(1 - s, Math.max(r.tipTaper, 0.01));
    } else {
      out = r.radiusNear + (r.radius - r.radiusNear) * Math.pow(u, Math.max(r.radiusCurve, 0.01));
      out *= 1 + r.flare * smoothstep(1 - Math.max(r.flareWidth, 1e-3), 1, u);
    }

    out *= 1 + r.throb * Math.sin((u * r.throbScale - frame.uTime.value * r.throbSpeed) * TAU);
    return Math.max(out * r.widthFade, 1e-4);
  }

  /** The point on the mean axis at `t` (0..1), in the spell's space: the slow drift (`wander`)
   * is the one thing left out. */
  pointAt(t: number, out: THREE.Vector3): THREE.Vector3 {
    return this.axisInto(t, this.drive(), out);
  }

  /** The axis's direction at `t`, length 1. */
  tangentAt(t: number, out: THREE.Vector3): THREE.Vector3 {
    const h = 1e-3;
    const drive = this.drive();
    this.axisInto(clamp(t - h, 0, 1), drive, _pa);
    this.axisInto(clamp(t + h, 0, 1), drive, _pb);
    out.subVectors(_pb, _pa);
    return out.lengthSq() > 1e-12 ? out.normalize() : out.copy(this._dir);
  }

  /** The chord's length, metres. */
  get span(): number {
    return this._span;
  }

  /** The funnel's radius at its top. */
  get mouthRadius(): number {
    return this.radiusAt(1);
  }

  /** The funnel's radius at the floor. */
  get skirtRadius(): number {
    return this.radiusAt(0);
  }

  /** What drives the path this frame: the whip's loop position, or the vine's recoil age. */
  private drive(): number {
    if (this.path === TubePath.WHIP) return this._r.wavePhase;
    if (this.path === TubePath.VINE) return this._r.snapAge;
    return 0;
  }

  /** The vine's damped spring: 1 at rest, under 1 hauled back, over 1 overshooting. */
  private springAt(age: number): number {
    if (!(age >= 0)) return 1;
    const r = this._r;
    return 1 - r.recoilAmp * Math.exp(-r.recoilDamp * age) * Math.cos(TAU * r.recoilFreq * age);
  }

  private buildFrame(): void {
    this._dir.subVectors(this._target, this._origin);
    this._span = Math.max(this._dir.length(), 0.01);
    this._dir.multiplyScalar(1 / this._span);

    _lat.copy(this._sideRef).addScaledVector(this._dir, -this._sideRef.dot(this._dir));
    if (_lat.lengthSq() > 1e-8) this._n1.copy(_lat).normalize();
    else this._n1.set(0, 1, 0).cross(this._dir).normalize();
    this._n2.crossVectors(this._dir, this._n1).normalize();

    this._up.set(0, 1, 0).addScaledVector(this._dir, -this._dir.y);
    if (this._up.lengthSq() > 1e-8) this._up.normalize();
    else this._up.copy(this._n1);
    this._side.crossVectors(this._dir, this._up).normalize();
  }

  private axisInto(t: number, drive: number, out: THREE.Vector3): THREE.Vector3 {
    const r = this._r;
    let axial = t;
    _lat.set(0, 0, 0);

    switch (this.path) {
      case TubePath.WHIP: {
        const w = Math.max(r.waveWidth, 1e-3);
        const x = (t - drive) / w;
        const lobe = Math.exp(-x * x);
        const amp = r.waveAmp * (1 + (r.waveGain - 1) * Math.pow(saturate(drive), Math.max(r.waveCurve, 0.05)));
        axial = t - ((WHIP_EATEN * amp * amp) / w) * smoothstep(-1.6, 1.6, x);
        const c = Math.cos(r.waveRoll);
        const sn = Math.sin(r.waveRoll);
        _lat.copy(this._up).multiplyScalar(c).addScaledVector(this._side, sn);
        _lat.multiplyScalar(amp * lobe * this._span);
        _lat.addScaledVector(this._up, -r.sag * Math.sin(saturate(t) * Math.PI));
        break;
      }
      case TubePath.FUNNEL: {
        const ang = (frame.uTime.value * r.swaySpeed + t * r.swayScale) * TAU + r.seed * 6.283;
        const amount = r.sway * Math.pow(saturate(t), Math.max(r.swayCurve, 0.05));
        _lat.copy(this._side).multiplyScalar(Math.cos(ang) * amount);
        _lat.addScaledVector(this._up, Math.sin(ang) * amount);
        break;
      }
      case TubePath.VINE: {
        // `drive` is the recoil's age here, so the tip's speed can be measured by nudging it.
        const recoil = this.springAt(drive);
        axial = t * recoil;
        const coil = (t * r.meanderTurns + r.seed) * TAU;
        _lat.copy(this._n1).multiplyScalar(Math.cos(coil) * r.meander * t);
        _lat.addScaledVector(this._n2, Math.sin(coil) * r.meander * t);
        _lat.addScaledVector(this._side, r.recoilSway * (1 - recoil) * Math.sin(saturate(t) * Math.PI));
        break;
      }
      case TubePath.ARC: {
        const b = clamp(r.arcBias, 0.05, 0.95);
        const k = t < b ? t / b : (1 - t) / (1 - b);
        const bell = Math.pow(smoothstep(0, 1, saturate(k)), Math.max(r.arcCurve, 0.05));
        _lat.copy(this._up).multiplyScalar(r.arcHeight * bell);
        _lat.addScaledVector(this._side, r.arcLateral * bell);
        break;
      }
      default:
        break;
    }

    return out.copy(this._origin).addScaledVector(this._dir, axial * this._span).add(_lat);
  }

  /** Where the tip is, how fast it moves, and whether a whip's crack fires this frame. */
  private measureTip(): void {
    const r = this._r;
    const tipT = this.path === TubePath.VINE ? r.grow : 1;
    const drive = this.drive();
    this.axisInto(tipT, drive, this.tipPoint);

    let rate = 0;
    if (this.path === TubePath.WHIP) rate = r.waveRate;
    // The vine's driver is seconds.
    else if (this.path === TubePath.VINE && r.snapAge >= 0) rate = 1;

    if (rate === 0) {
      this.tipSpeed = 0;
      this.waveSpeed = 0;
      this.crack.fired = false;
      this._armed = false;
      return;
    }

    const h = 1e-3;
    this.axisInto(tipT, drive - h, _pa);
    this.axisInto(tipT, drive + h, _pb);
    this.tipSpeed = (_pa.distanceTo(_pb) / (2 * h)) * rate;

    // The loop crosses the whole length in one unit of its position.
    this.waveSpeed = this.path === TubePath.WHIP ? this._span * r.waveRate : 0;

    const threshold = this.waveSpeed * Math.max(r.crackRatio, 0.01);
    const over = this.waveSpeed > 0 && this.tipSpeed >= threshold;
    this.crack.fired = over && !this._armed;
    if (this.crack.fired) {
      this.crack.point.copy(this.tipPoint);
      this.crack.speed = this.tipSpeed;
      this.crack.at = frame.uTime.value;
    }
    this._armed = over;
  }

  private push(shape: Shape, layer: number, core: THREE.Color, inner: THREE.Color, outer: THREE.Color, halo: THREE.Color, globalGlow: number): void {
    const r = this._r;
    const u = shape.u;

    u.uOrigin.value.copy(this._origin);
    u.uTarget.value.copy(this._target);
    u.uSide.value.copy(this._sideRef);
    u.uSeed.value = r.seed;
    u.uProgress.value = r.progress;
    u.uFade.value = r.fade;
    u.uWidthFade.value = r.widthFade;

    u.uRadius.value = r.radius;
    u.uRadiusNear.value = r.radiusNear;
    u.uRadiusCurve.value = r.radiusCurve;
    u.uFlare.value = r.flare;
    u.uFlareWidth.value = r.flareWidth;
    u.uThrob.value = r.throb;
    u.uThrobScale.value = r.throbScale;
    u.uThrobSpeed.value = r.throbSpeed;

    u.uWander.value = r.wander;
    u.uWanderScale.value = r.wanderScale;
    u.uWanderSpeed.value = r.wanderSpeed;

    u.uWavePhase.value = r.wavePhase;
    u.uWaveWidth.value = r.waveWidth;
    u.uWaveAmp.value = r.waveAmp;
    u.uWaveGain.value = r.waveGain;
    u.uWaveCurve.value = r.waveCurve;
    u.uWaveRoll.value = r.waveRoll;
    u.uSag.value = r.sag;

    u.uThroat.value = r.throat;
    u.uSkirtFlare.value = r.skirtFlare;
    u.uSkirtHeight.value = r.skirtHeight;
    u.uSkirtCurve.value = r.skirtCurve;
    u.uMouthFlare.value = r.mouthFlare;
    u.uMouthStart.value = r.mouthStart;
    u.uMouthCurve.value = r.mouthCurve;
    u.uSpin.value = r.spin;
    u.uSpinTwist.value = r.spinTwist;
    u.uSway.value = r.sway;
    u.uSwayScale.value = r.swayScale;
    u.uSwaySpeed.value = r.swaySpeed;
    u.uSwayCurve.value = r.swayCurve;

    u.uGrow.value = r.grow;
    u.uTipTaper.value = r.tipTaper;
    u.uMeander.value = r.meander;
    u.uMeanderTurns.value = r.meanderTurns;
    u.uRecoil.value = r.recoil;
    u.uRecoilSway.value = r.recoilSway;

    u.uArcHeight.value = r.arcHeight;
    u.uArcLateral.value = r.arcLateral;
    u.uArcBias.value = r.arcBias;
    u.uArcCurve.value = r.arcCurve;

    u.uRipple.value = r.ripple;
    u.uRippleBands.value = r.rippleBands;
    u.uRippleScale.value = r.rippleScale;
    u.uRippleSpeed.value = r.rippleSpeed;
    u.uStreak.value = r.streak;
    u.uStreakSharp.value = r.streakSharp;
    u.uStreakScale.value = r.streakScale;
    u.uStreakBands.value = r.streakBands;
    u.uStreakGlow.value = r.streakGlow;
    u.uFlowSpeed.value = r.flowSpeed;
    u.uBands.value = r.bands;
    u.uBandSharp.value = r.bandSharp;
    u.uBandDepth.value = r.bandDepth;
    u.uBandSpeed.value = r.bandSpeed;

    u.uCoreSharp.value = r.coreSharp;
    u.uCoreFill.value = r.coreFill;
    u.uEdgePower.value = r.edgePower;
    u.uSheathRim.value = r.sheathRim;
    u.uSheathFill.value = r.sheathFill;
    u.uHaloRim.value = r.haloRim;

    u.uMuzzleGlow.value = r.muzzleGlow;
    u.uMuzzleLength.value = r.muzzleLength;
    u.uTipGlow.value = r.tipGlow;
    u.uTipLength.value = r.tipLength;

    // Which of the three radii this layer is, and how hard it is drawn.
    switch (layer) {
      case TubeLayer.CORE:
        u.uRadiusScale.value = r.coreWidth;
        u.uLayerOpacity.value = 1;
        u.uGlow.value = r.glow;
        break;
      case TubeLayer.SHEATH:
        u.uRadiusScale.value = r.sheathWidth;
        u.uLayerOpacity.value = r.sheathOpacity;
        u.uGlow.value = r.glow;
        break;
      default:
        u.uRadiusScale.value = r.haloWidth;
        u.uLayerOpacity.value = r.haloOpacity;
        u.uGlow.value = r.glow * 0.8;
        break;
    }

    u.uOpacity.value = r.opacity;
    u.uSoftFade.value = r.softFade;
    u.uColorCore.value.copy(core);
    u.uColorInner.value.copy(inner);
    u.uColorOuter.value.copy(outer);
    u.uColorHalo.value.copy(halo);
    u.uGlobalGlow.value = globalGlow;
  }

  /** Warns once about a settings block that lacks some of the tube's fields. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private audit(c: Record<string, any>): void {
    this._checked = true;
    auditBlock(`Tube:${this.prefix}`, this.keys, FIELD_NAMES, c, `tubeDefaults('${this.prefix}', TubePath.${TUBE_PATH_NAMES[this.path]})`);
  }

  dispose(): void {
    this.geometry.dispose();
    for (const key of Object.keys(this.materials)) this.materials[key].dispose();
    this.group.parent?.remove(this.group);
  }
}
