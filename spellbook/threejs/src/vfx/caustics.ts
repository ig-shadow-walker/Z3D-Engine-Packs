// The net of light a water surface throws on the floor (the reference's vfx/Caustics.js): one
// quad on the ground whose shader works the pattern out from a height field (caustics.wesl), so
// the pattern and the water above it are the same thing seen twice.
//
// The height field is picked when the net is made: SCROLL (two drifting worley lattices), WAVE
// (the swell, crest and ripples a LiquidSurface draws) or CUSTOM (a WGSL chunk of the spell's
// own). So is the projector's falloff: DISC, CONE or LANE.
//
//   this.water = new LiquidSurface({ mode: LiquidMode.WAVE });                 // in createShaders
//   this.group.add(this.water.object3D);
//   this.net = new Caustics(this.group, { source: CausticSource.WAVE, shape: CausticShape.LANE });
//   this.net.bindSource(this.water.uniforms);       // one height field, two consumers
//
//   const _net = causticsParams();                  // module scope
//   _net.centre = this.origin;                      // every frame
//   _net.yaw = yaw;
//   _net.depth = c.causticDepth;
//   _net.front = this.u;
//   this.net.update(_net);
//
// `bindSource` follows the surface's numbers (the reference shares its uniform boxes; here they
// are copied across when the net is updated and again as it is drawn).

import * as THREE from "three/webgpu";
import { putColor } from "../color";
import { frame, fx } from "../frame";
import { settings } from "../settings";
import { makeShape, type Shape, type UniformValue } from "../wesl";
import causticsWesl from "./caustics.wesl?raw";
import { pickBlocks } from "./ground_field";
import { acquireGroundQuad, releaseGroundQuad } from "./quads";

/** Where the refracting height field comes from: fixed when the net is made. */
export const CausticSource = Object.freeze({
  SCROLL: 0,
  WAVE: 1,
  CUSTOM: 2,
});

/** How the projector's own falloff shapes the net: fixed when the net is made. */
export const CausticShape = Object.freeze({
  DISC: 0,
  CONE: 1,
  LANE: 2,
});

export const CAUSTIC_SOURCE_NAMES = Object.freeze(["SCROLL", "WAVE", "CUSTOM"]);
export const CAUSTIC_SHAPE_NAMES = Object.freeze(["DISC", "CONE", "LANE"]);

/** Ripple packets the WAVE source carries: the same count as LiquidSurface. */
export const CAUSTIC_RIPPLE_SLOTS = 8;

/** The numbers `bindSource` takes from a liquid surface: all of them unless told otherwise. */
export const CAUSTIC_BOUND_KEYS = Object.freeze([
  "uHalf",
  "uSeed",
  "uNow",
  "uWaveAmp",
  "uWaveLength",
  "uWaveSpeed",
  "uWaveAngle",
  "uChop",
  "uChopScale",
  "uChopSpeed",
  "uWaveFront",
  "uCrestHeight",
  "uCrestBack",
  "uCrestFace",
  "uCrestWidth",
  "uCrestFeather",
  "uCrestBreak",
  "uCrestBreakScale",
  "uRipples",
  "uRippleAmp",
  "uRippleSpeed",
  "uRippleLength",
  "uRippleWidth",
  "uRippleDecay",
  "uRippleSpread",
]);

/** Every key `update()` takes, with its default and its unit. */
export function causticsParams() {
  return {
    // Where it is (the spell's own vectors, never copied out).
    centre: null as THREE.Vector3 | null, // on the floor: the quad's centre
    lightAxis: null as THREE.Vector3 | null, // unit, the direction light travels. Default straight down
    yaw: 0, // radians about +Y; local +Z is downrange
    height: 0.015, // metres above the floor the quad sits at
    radius: 6, // metres: the projector's reach (DISC and CONE), and the quad's size
    length: 18, // metres: LANE only, how far downrange the lane runs

    // The beats.
    fade: 1, // 0..1 master fade
    front: 0.5, // 0..1 LANE: where the wave's front is
    now: 0, // seconds since the cast began
    seed: 0,

    // Refraction.
    depth: 1.4, // metres of water between the surface and the floor
    ior: 1.333, // water. The shader gets 1 - 1/ior
    dispersion: 0.06, // 0..1 how far R and B sit either side of G
    sampleStep: 0.09, // metres between the Hessian's taps: the net's finest detail
    absorb: 0.18, // 1/metres, extinction down the water column

    // The fold.
    foldFloor: 0.22, // keeps 1/|det| finite; the widest a filament can get
    threshold: 1.15, // compression under this is flat water, and black
    gain: 0.55,
    sharpness: 1.35, // exponent on the surviving compression
    rolloff: 0.22, // soft clip on the peak

    // SCROLL only.
    sourceAmp: 0.16, // metres of relief in the fake surface
    cellScale: 0.55, // cells per metre
    cellRatio: 1.63, // second lattice's scale, as a multiple of the first
    cellJitter: 0.85, // 0..1 how far a feature point wanders in its cell
    driftAngle: 0.7, // radians, the bearing the lattice drifts on
    driftSpeed: 0.12, // cells per second
    boil: 0.9, // radians per second the feature points orbit
    ridgeMix: 0.12, // 0..1 of the direct worley-difference net
    ridgeScale: 2.2, // how tight a direct vein is
    ridgePower: 6,

    // WAVE only, and each is left alone while bindSource() drives it.
    half: 8, // metres, half-extent of the surface (both axes)
    waveAmp: 0.16, // metres: the swell, split over the four waves
    waveLength: 5.5, // metres
    waveSpeed: 1.6, // metres/second
    waveAngle: 0.4, // radians
    chop: 0.05, // metres
    chopScale: 0.55, // cycles per metre
    chopSpeed: 0.3, // metres/second
    waveFront: 0.5, // 0..1 along the surface's +X
    crestHeight: 1.1, // metres
    crestBack: 3.2, // metres
    crestFace: 0.5, // metres
    crestWidth: 0.8, // 0..1
    crestFeather: 0.25, // 0..1
    crestBreak: 0.35, // 0..1
    crestBreakScale: 0.6, // cycles per metre
    rippleAmp: 0.12, // metres
    rippleSpeed: 3.2, // metres/second
    rippleLength: 1.1, // metres
    rippleWidth: 0.7, // metres
    rippleDecay: 1.4, // seconds
    rippleSpread: 3, // metres

    // The projector.
    penumbra: 0.35, // 0..1 of the reach, over which the edge dies
    coneAngle: 0.45, // radians, half-angle (CONE)
    projectorHeight: 5, // metres up the axis to the apex (CONE)
    laneWidth: 2.6, // metres, half-width (LANE)
    laneFeather: 0.9, // metres (LANE)
    spanBack: 2, // metres behind the front the net survives (LANE)
    spanFront: 7, // metres ahead of it

    // Output.
    additive: true, // caustics are light; false lays it over the floor instead, for oil and ink
    emissive: 1,
    opacity: 1,
    wash: 0.18, // the lit pool between the filaments
    fringeAt: 1.6, // where on the fold the colour hands over to the fringe
    depthFade: 0.45, // metres of soft fade against standing geometry
    colorNet: "#9fe6ff" as string | THREE.Color, // the filaments
    colorFringe: "#ffffff" as string | THREE.Color, // the very top of a fold
    colorWash: "#2a6d86" as string | THREE.Color, // the general light in the pool

    // The spellbook's own multipliers (1: neutral).
    noiseStrength: 1,
    noiseFrequency: 1,
    noiseSpeed: 1,
    opacityScale: 1,
  };
}

export type CausticsParams = ReturnType<typeof causticsParams>;

export interface CausticsOptions {
  source?: number;
  shape?: number;
  /** CUSTOM: a WGSL chunk with `fn caustic_height(xz: vec2<f32>) -> f32` and
   * `fn caustic_ridge(xz: vec2<f32>) -> f32`. It can read the net's own numbers (`u_seed()`,
   * `time()`, ...) and the ones given in `uniforms`. */
  custom?: string;
  /** More numbers for the shader (`uLens` is `u_lens()`), reached through `uniforms`. */
  uniforms?: Record<string, UniformValue> | null;
  /** Caustics are light; false lays the net over the floor instead. */
  additive?: boolean;
  depthTest?: boolean;
  renderOrder?: number;
  name?: string | null;
}

/** A uniform as a liquid surface holds it. */
type Box = { value: unknown };

const _axis = new THREE.Vector3(0, -1, 0);

export class Caustics {
  readonly parent: THREE.Object3D | null;
  readonly source: number;
  readonly shape: number;
  geometry: THREE.BufferGeometry | null;
  readonly material: THREE.Material;
  readonly mesh: THREE.Mesh;
  private readonly fxShape: Shape;
  /** What a liquid surface drives, by key. */
  private readonly _bound = new Map<string, Box>();
  /** The net's own packets (what the shader reads unless a surface drives them). */
  private readonly _ripples: THREE.Vector4[] = [];
  /** The packets the shader reads. */
  private readonly _shown: THREE.Vector4[] = [];
  private _rippleNext = 0;
  private _additive: boolean;

  constructor(parent: THREE.Object3D | null, options: CausticsOptions = {}) {
    const { source = CausticSource.SCROLL as number, shape = CausticShape.DISC as number, custom = "", uniforms = null, additive = true, depthTest = true, renderOrder = 7, name = null } = options;

    if (source === CausticSource.CUSTOM && !custom) {
      throw new Error("Caustics: CausticSource.CUSTOM needs options.custom: a WGSL chunk with fn caustic_height(xz: vec2<f32>) -> f32 and fn caustic_ridge(xz: vec2<f32>) -> f32");
    }

    this.parent = parent;
    this.source = source;
    this.shape = shape;
    this.geometry = acquireGroundQuad();

    for (let i = 0; i < CAUSTIC_RIPPLE_SLOTS; i++) {
      this._ripples.push(new THREE.Vector4(0, 0, -1e4, 0));
      this._shown.push(new THREE.Vector4(0, 0, -1e4, 0));
    }

    this.fxShape = makeShape(fx, {
      name: name ?? `Caustics:${CAUSTIC_SOURCE_NAMES[source] ?? source}/${CAUSTIC_SHAPE_NAMES[shape] ?? shape}`,
      source: pickBlocks(causticsWesl, [CAUSTIC_SOURCE_NAMES[source], CAUSTIC_SHAPE_NAMES[shape]]).replace("// CAUSTIC_CUSTOM_SOURCE", source === CausticSource.CUSTOM ? custom : ""),
      geometry: this.geometry,
      blend: "premultiplied",
      readsDepth: true,
      depthTest,
      uniforms: {
        uQuadSize: new THREE.Vector2(12, 12),
        uAnchor: new THREE.Vector3(),
        uYaw: 0,
        uLightAxis: new THREE.Vector3(0, -1, 0),
        uRadius: 6,
        uLength: 18,
        uSeed: 0,
        uNow: 0,
        uDepth: 1.4,
        uBend: 1 - 1 / 1.333,
        uDispersion: 0.06,
        uStep: 0.09,
        uAbsorb: 0.18,
        uFoldFloor: 0.22,
        uThreshold: 1.15,
        uGain: 0.55,
        uSharpness: 1.35,
        uRolloff: 0.22,
        // SCROLL
        uSourceAmp: 0.16,
        uCellScale: 0.55,
        uCellRatio: 1.63,
        uCellJitter: 0.85,
        uDrift: new THREE.Vector2(0.08, 0.09),
        uBoil: 0.9,
        uRidgeMix: 0.12,
        uRidgeScale: 2.2,
        uRidgePower: 6,
        // WAVE: the set a surface can drive
        uHalf: new THREE.Vector2(8, 8),
        uWaveAmp: new THREE.Vector4(0.16, 0.11, 0.07, 0.04),
        uWaveLength: new THREE.Vector4(5.5, 3.1, 1.9, 1.1),
        uWaveSpeed: new THREE.Vector4(1.6, 1.2, 0.9, 0.7),
        uWaveAngle: new THREE.Vector4(0.4, 1.1, 2.2, 3.4),
        uChop: 0.05,
        uChopScale: 0.55,
        uChopSpeed: 0.3,
        uWaveFront: 0.5,
        uCrestHeight: 1.1,
        uCrestBack: 3.2,
        uCrestFace: 0.5,
        uCrestWidth: 0.8,
        uCrestFeather: 0.25,
        uCrestBreak: 0.35,
        uCrestBreakScale: 0.6,
        uRipples: this._shown,
        uRippleAmp: 0.12,
        uRippleSpeed: 3.2,
        uRippleLength: 1.1,
        uRippleWidth: 0.7,
        uRippleDecay: 1.4,
        uRippleSpread: 3,
        // The projector
        uPenumbra: 0.35,
        uConeAngle: 0.45,
        uProjHeight: 5,
        uLaneWidth: 2.6,
        uLaneFeather: 0.9,
        uFront: 0.5,
        uSpanBack: 2,
        uSpanFront: 7,
        // Output
        uFade: 1,
        uOpacity: 1,
        uEmissive: 1,
        uWash: 0.18,
        uFringeAt: 1.6,
        uDepthFade: 0.45,
        uAdditive: additive ? 1 : 0,
        uColorNet: new THREE.Color(0.62, 0.9, 1),
        uColorFringe: new THREE.Color(1, 1, 1),
        uColorWash: new THREE.Color(0.16, 0.43, 0.53),
        uGlobalGlow: 1,
        uShaderIntensity: 1,
        ...(uniforms ?? {}),
      },
    });
    this.material = this.fxShape.material;
    this.mesh = this.fxShape.mesh;
    this.mesh.renderOrder = renderOrder;
    this.mesh.frustumCulled = false;
    // A surface's numbers are taken again as the net is drawn, so the two never differ by a frame.
    this.mesh.onBeforeRender = () => this._pull();
    this._additive = additive;

    parent?.add(this.mesh);
  }

  get object3D(): THREE.Mesh {
    return this.mesh;
  }

  /** The shader's numbers (a CUSTOM chunk's own among them). */
  get uniforms(): Shape["u"] {
    return this.fxShape.u;
  }

  /** Always one. */
  get drawCalls(): number {
    return 1;
  }

  /** How many of its numbers a liquid surface drives. */
  get boundCount(): number {
    return this._bound.size;
  }

  setVisible(visible: boolean): void {
    this.mesh.visible = visible;
  }

  /** Takes the height field's numbers from a liquid surface (`water.uniforms`), so the wave and
   * the light under it are one field: `update()` then leaves those alone. `keys`: which of them
   * (default all). Returns how many are bound. */
  bindSource(uniforms: Record<string, Box> | null | undefined, keys: readonly string[] = CAUSTIC_BOUND_KEYS): number {
    if (!uniforms) return 0;
    const mine = this.fxShape.u;
    for (const key of keys) {
      const box = uniforms[key];
      if (!box || typeof box !== "object" || !("value" in box)) continue;
      if (!(key in mine)) continue;
      this._bound.set(key, box);
    }
    this._pull();
    return this._bound.size;
  }

  /** Gives the numbers back to this net: they keep the values they had, and its own packets
   * return. */
  unbindSource(): void {
    if (!this._bound.size) return;
    if (this._bound.has("uRipples")) {
      for (let i = 0; i < CAUSTIC_RIPPLE_SLOTS; i++) this._shown[i].copy(this._ripples[i]);
    }
    this._bound.clear();
  }

  /** Copies what the bound surface holds now. */
  private _pull(): void {
    if (!this._bound.size) return;
    const mine = this.fxShape.u;
    for (const [key, box] of this._bound) {
      const value = box.value;
      if (key === "uRipples") {
        const packets = value as THREE.Vector4[];
        for (let i = 0; i < CAUSTIC_RIPPLE_SLOTS; i++) {
          if (packets[i]) this._shown[i].copy(packets[i]);
        }
      } else if (typeof value === "number") {
        mine[key].value = value;
      } else {
        mine[key].value.copy(value);
      }
    }
  }

  /** Posts a ripple packet for a net that isn't driven by a surface. `u` and `v` are -1..1
   * across the half-extent, `now` the cast's clock. Returns the slot (null while a surface
   * drives the packets: post it there). */
  ripple(u: number, v: number, strength = 1, now = 0): THREE.Vector4 | null {
    if (this._bound.has("uRipples")) return null;
    const slot = this._ripples[this._rippleNext];
    slot.set(u, v, now, strength);
    this._shown[this._rippleNext].copy(slot);
    this._rippleNext = (this._rippleNext + 1) % CAUSTIC_RIPPLE_SLOTS;
    return slot;
  }

  clearRipples(): void {
    if (this._bound.has("uRipples")) return;
    for (let i = 0; i < CAUSTIC_RIPPLE_SLOTS; i++) {
      this._ripples[i].set(0, 0, -1e4, 0);
      this._shown[i].copy(this._ripples[i]);
    }
    this._rippleNext = 0;
  }

  /** Ready for the next cast: its packets blanked, and shown. */
  reset(): void {
    this.clearRipples();
    this.mesh.visible = true;
  }

  /** Reads every measurement and places the quad: call it every frame the net shows. */
  update(p: Partial<CausticsParams>): void {
    const u = this.fxShape.u;
    const bound = this._bound;

    const nf = p.noiseFrequency ?? 1;
    const ns = p.noiseStrength ?? 1;
    const nsp = p.noiseSpeed ?? 1;

    const radius = Math.max(0.05, p.radius ?? 6);
    const length = Math.max(0.2, p.length ?? 18);
    u.uRadius.value = radius;
    u.uLength.value = length;
    if (!bound.has("uSeed")) u.uSeed.value = p.seed ?? 0;
    if (!bound.has("uNow")) u.uNow.value = p.now ?? 0;

    // Refraction.
    const ior = Math.max(1.0001, p.ior ?? 1.333);
    u.uDepth.value = Math.max(0, p.depth ?? 1.4);
    u.uBend.value = 1 - 1 / ior;
    u.uDispersion.value = Math.max(0, Math.min(1, p.dispersion ?? 0.06));
    u.uStep.value = Math.max(0.005, (p.sampleStep ?? 0.09) / Math.max(nf, 0.05));
    u.uAbsorb.value = Math.max(0, p.absorb ?? 0.18);

    // The fold.
    u.uFoldFloor.value = Math.max(0.001, p.foldFloor ?? 0.22);
    u.uThreshold.value = Math.max(0, p.threshold ?? 1.15);
    u.uGain.value = Math.max(0, p.gain ?? 0.55);
    u.uSharpness.value = Math.max(0.05, p.sharpness ?? 1.35);
    u.uRolloff.value = Math.max(0, p.rolloff ?? 0.22);

    // SCROLL.
    u.uSourceAmp.value = (p.sourceAmp ?? 0.16) * ns;
    u.uCellScale.value = Math.max(0.01, (p.cellScale ?? 0.55) * nf);
    u.uCellRatio.value = Math.max(0.05, p.cellRatio ?? 1.63);
    u.uCellJitter.value = Math.max(0, Math.min(1, p.cellJitter ?? 0.85));
    const driftAngle = p.driftAngle ?? 0.7;
    const driftSpeed = (p.driftSpeed ?? 0.12) * nsp;
    u.uDrift.value.set(Math.cos(driftAngle) * driftSpeed, Math.sin(driftAngle) * driftSpeed);
    u.uBoil.value = (p.boil ?? 0.9) * nsp;
    u.uRidgeMix.value = Math.max(0, p.ridgeMix ?? 0.12);
    u.uRidgeScale.value = Math.max(0.01, p.ridgeScale ?? 2.2);
    u.uRidgePower.value = Math.max(0.1, p.ridgePower ?? 6);

    // WAVE: only what nobody else is driving.
    if (this.source === CausticSource.WAVE && bound.size < CAUSTIC_BOUND_KEYS.length) {
      const half = Math.max(0.2, p.half ?? 8);
      if (!bound.has("uHalf")) u.uHalf.value.set(half, half);
      if (!bound.has("uWaveAmp")) {
        const amp = (p.waveAmp ?? 0.16) * ns;
        u.uWaveAmp.value.set(amp, amp * 0.68, amp * 0.44, amp * 0.26);
      }
      if (!bound.has("uWaveLength")) {
        const len = Math.max(0.05, p.waveLength ?? 5.5);
        u.uWaveLength.value.set(len, len * 0.56, len * 0.35, len * 0.2);
      }
      if (!bound.has("uWaveSpeed")) {
        const spd = (p.waveSpeed ?? 1.6) * nsp;
        u.uWaveSpeed.value.set(spd, spd * 0.75, spd * 0.56, spd * 0.44);
      }
      if (!bound.has("uWaveAngle")) {
        const ang = p.waveAngle ?? 0.4;
        u.uWaveAngle.value.set(ang, ang + 0.7, ang + 1.8, ang + 3.0);
      }
      if (!bound.has("uChop")) u.uChop.value = (p.chop ?? 0.05) * ns;
      if (!bound.has("uChopScale")) u.uChopScale.value = Math.max(0.01, (p.chopScale ?? 0.55) * nf);
      if (!bound.has("uChopSpeed")) u.uChopSpeed.value = (p.chopSpeed ?? 0.3) * nsp;
      if (!bound.has("uWaveFront")) u.uWaveFront.value = p.waveFront ?? 0.5;
      if (!bound.has("uCrestHeight")) u.uCrestHeight.value = Math.max(0, p.crestHeight ?? 1.1);
      if (!bound.has("uCrestBack")) u.uCrestBack.value = Math.max(0.02, p.crestBack ?? 3.2);
      if (!bound.has("uCrestFace")) u.uCrestFace.value = Math.max(0.01, p.crestFace ?? 0.5);
      if (!bound.has("uCrestWidth")) u.uCrestWidth.value = Math.max(0, Math.min(1, p.crestWidth ?? 0.8));
      if (!bound.has("uCrestFeather")) u.uCrestFeather.value = Math.max(0.001, p.crestFeather ?? 0.25);
      if (!bound.has("uCrestBreak")) u.uCrestBreak.value = Math.max(0, Math.min(1, p.crestBreak ?? 0.35));
      if (!bound.has("uCrestBreakScale")) u.uCrestBreakScale.value = Math.max(0.01, (p.crestBreakScale ?? 0.6) * nf);
      if (!bound.has("uRippleAmp")) u.uRippleAmp.value = (p.rippleAmp ?? 0.12) * ns;
      if (!bound.has("uRippleSpeed")) u.uRippleSpeed.value = Math.max(0.01, (p.rippleSpeed ?? 3.2) * nsp);
      if (!bound.has("uRippleLength")) u.uRippleLength.value = Math.max(0.05, p.rippleLength ?? 1.1);
      if (!bound.has("uRippleWidth")) u.uRippleWidth.value = Math.max(0.02, p.rippleWidth ?? 0.7);
      if (!bound.has("uRippleDecay")) u.uRippleDecay.value = Math.max(0.02, p.rippleDecay ?? 1.4);
      if (!bound.has("uRippleSpread")) u.uRippleSpread.value = Math.max(0.05, p.rippleSpread ?? 3);
    }
    this._pull();

    // The projector.
    const penumbra = Math.max(0.02, Math.min(1, p.penumbra ?? 0.35));
    const coneAngle = Math.max(0.01, Math.min(1.5, p.coneAngle ?? 0.45));
    const projHeight = Math.max(0.05, p.projectorHeight ?? 5);
    const laneWidth = Math.max(0.05, p.laneWidth ?? 2.6);
    const laneFeather = Math.max(0.02, p.laneFeather ?? 0.9);
    const spanBack = Math.max(0, p.spanBack ?? 2);
    const spanFront = Math.max(0, p.spanFront ?? 7);
    u.uPenumbra.value = penumbra;
    u.uConeAngle.value = coneAngle;
    u.uProjHeight.value = projHeight;
    u.uLaneWidth.value = laneWidth;
    u.uLaneFeather.value = laneFeather;
    u.uFront.value = Math.max(0, Math.min(1, p.front ?? 0.5));
    u.uSpanBack.value = spanBack;
    u.uSpanFront.value = spanFront;

    // Output.
    u.uFade.value = p.fade ?? 1;
    u.uOpacity.value = (p.opacity ?? 1) * (p.opacityScale ?? 1);
    u.uEmissive.value = p.emissive ?? 1;
    u.uWash.value = Math.max(0, p.wash ?? 0.18);
    u.uFringeAt.value = Math.max(0, p.fringeAt ?? 1.6);
    u.uDepthFade.value = Math.max(0.001, p.depthFade ?? 0.45);
    putColor(u.uColorNet.value, p.colorNet || undefined, "#9fe6ff");
    putColor(u.uColorFringe.value, p.colorFringe || undefined, "#ffffff");
    putColor(u.uColorWash.value, p.colorWash || undefined, "#2a6d86");
    u.uGlobalGlow.value = settings.global.glow;
    u.uShaderIntensity.value = settings.global.shaderIntensity;
    this.setAdditive(p.additive ?? true);

    // The axis the projector points down.
    if (p.lightAxis) {
      _axis.copy(p.lightAxis);
      if (_axis.lengthSq() < 1e-8) _axis.set(0, -1, 0);
      _axis.normalize();
    } else {
      _axis.set(0, -1, 0);
    }
    u.uLightAxis.value.copy(_axis);

    // The quad: as big as the projector's footprint, and no bigger.
    let across: number;
    let down: number;
    if (this.shape === CausticShape.LANE) {
      across = (laneWidth + laneFeather) * 2 + 0.4;
      down = length + spanFront + spanBack + laneFeather * 2 + 0.4;
    } else if (this.shape === CausticShape.CONE) {
      // A leaning cone lands off-centre: grow the quad to hold the slid ellipse.
      const drop = Math.max(0.2, Math.abs(_axis.y));
      const reach = projHeight * Math.tan(coneAngle) * (1 + penumbra);
      const slide = (projHeight * Math.hypot(_axis.x, _axis.z)) / drop;
      across = (Math.max(radius, reach + slide) + 0.4) * 2;
      down = across;
    } else {
      across = (radius + 0.4) * 2;
      down = across;
    }
    u.uQuadSize.value.set(across, down);

    const yaw = p.yaw ?? 0;
    const centre = p.centre;
    const height = p.height ?? 0.015;
    if (centre) {
      this.mesh.position.set(centre.x, centre.y + height, centre.z);
    } else {
      this.mesh.position.y = height;
    }
    // (The shader places the quad from these; the mesh's own place is where it sorts.)
    u.uAnchor.value.copy(this.mesh.position);
    u.uYaw.value = yaw;
    this.mesh.updateMatrix();
    this.fxShape.floor.value = frame.castFloor;
  }

  /** Added to the floor, or laid over it: free to change every frame. */
  setAdditive(additive: boolean): void {
    if (additive === this._additive) return;
    this._additive = additive;
    this.fxShape.u.uAdditive.value = additive ? 1 : 0;
  }

  dispose(): void {
    this.parent?.remove(this.mesh);
    this.material.dispose();
    releaseGroundQuad();
    this.geometry = null;
  }
}
