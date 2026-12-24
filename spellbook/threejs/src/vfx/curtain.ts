// Curtains (the reference's vfx/Curtain.js): vertical sheets of light in air with a travelling
// ripple, as rain, aurora or shafts of light, in a rank, a ring or scattered over a disc, with an
// optional floor under them that goes wet and takes a pool of light under each sheet.
//
// A sheet carries only dice (nine rolls each, made in `roll()`). Every metre (spacing, width,
// height, lean, ripple) is read from the params each frame, so a standing curtain follows its
// settings. Coverage and brightness fall off up a sheet on two curves of their own (`alpha*`,
// `emission*`): they are meant to differ.
//
//   // In a spell's createShaders():
//   this.veil = new Curtain({ capacity: 12, mode: CurtainMode.AURORA, layout: CurtainLayout.RING, floor: true });
//   this.group.add(this.veil.object3D);
//   this.shapes.push(...this.veil.shapes);   // so the real floor's height reaches its shaders
//   // In onSpawn():  this.veil.reset(); this.veil.roll(); this.veil.visible = true;
//   // Each frame:    this.veil.setPlacement(centre, this.direction, up); this.veil.update(this.age, params);
//   // In onDestroy(): this.veil.reset();

import * as THREE from "three/webgpu";
import { copyColor } from "../color";
import { fx } from "../frame";
import { rand } from "../random";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import curtainWesl from "./curtain.wesl?raw";
import floorWesl from "./curtain_floor.wesl?raw";
import layoutWesl from "./curtain_layout.wesl?raw";

/** What the sheets look like. */
export const CurtainMode = Object.freeze({
  /** Streaks running down the face. */
  RAIN: 0,
  /** Banded in several hues, slow, with a coloured hem. */
  AURORA: 1,
  /** A tapered shaft of light with gaps in the canopy and dust motes. */
  SHAFT: 2,
});

/** Where the sheets stand. */
export const CurtainLayout = Object.freeze({
  /** A rank side by side along the placement's `along`: a wall. */
  LINE: 0,
  /** Standing round a circle. */
  RING: 1,
  /** Scattered over a disc, each at its own bearing: light shafts. */
  SCATTER: 2,
});

/** The most sheets the floor lays pools under. */
const FLOOR_SHEETS = 32;

// Metres, seconds, 0..1 shares.
const DEFAULTS = {
  // The layout.
  count: 7, // sheets drawn
  spacing: 1.4, // metres between sheets (line)
  radius: 5, // metres (ring, scatter)
  scatter: 0.35, // metres of slop off each sheet's nominal place
  seed: 0,

  // A sheet's body.
  width: 4,
  widthJitter: 0.25, // as a share either way
  height: 5,
  heightJitter: 0.2,
  base: 0, // metres the foot sits above the anchor's plane
  taper: 1, // the width's factor at the head (under 1 for a shaft)
  lean: 0.6, // metres the head is pushed along the sheet's normal
  leanJitter: 0.5,
  rise: 1, // 0..1 how far the curtain has risen
  riseSpread: 0.45, // 0..1 how staggered that is across the sheets

  // The travelling ripple.
  rippleAmp: 0.5, // metres
  rippleLength: 3.2, // metres along the sheet, crest to crest
  rippleSpeed: 1.1, // metres a second
  rippleCurve: 1.2, // the power of height: 0 rigid, more pins the foot
  foldAmp: 0.9, // the second, longer fold
  foldLength: 9,
  foldSpeed: 0.45,
  rippleNoise: 0.18, // metres of noise on top
  rippleNoiseScale: 0.35, // cycles a metre
  rippleNoiseSpeed: 0.15,
  phaseSpread: 1, // turns of phase between sheets

  // The two curves: coverage and radiance at the foot and the head, and the power between.
  alphaBase: 1,
  alphaTop: 0,
  alphaCurve: 2.4,
  emissionBase: 1,
  emissionTop: 0.35,
  emissionCurve: 0.7,

  body: 0.25, // 0..1 how much coverage the sheet may have at all
  footFade: 0.03, // of the height
  headFade: 0.25, // of the height
  edgeFade: 0.3, // across the sheet
  graze: 1, // 0..1 how much seeing a sheet edge-on thickens it
  grazeFloor: 0.12, // the least facing that is worked from
  softFade: 0.5, // metres of fade against what it touches
  opacity: 1,
  glow: 1.2,
  tintSpread: 0.4, // 0..1 how far apart neighbouring sheets are tinted

  // Rain.
  streakDensity: 9, // lanes a metre across the face
  streakRepeat: 2.4, // streaks up a sheet
  streakSpeed: 1.6, // sheet heights a second
  streakSpeedJitter: 0.35,
  streakWidth: 0.14, // 0..1 of a lane
  streakTail: 0.09, // 0..1 of a repeat: the trailing smear
  streakDuty: 0.55, // 0..1 of the lanes carry a streak
  haze: 0.35, // the veil between the streaks

  // Aurora.
  rayScale: 0.9, // cycles a metre of the rays
  raySpeed: 0.07,
  raySharp: 0.45,
  bandScale: 0.12, // cycles a metre of the hue band
  bandSpeed: 0.04,
  hem: 0.12, // 0..1 of the height: the coloured band along the bottom

  // Shaft.
  coreWidth: 0.45, // 0..1 of the half-width
  canopy: 0.4, // 0..1 how much light the canopy stops
  canopySoft: 0.25,
  canopyScale: 0.6, // cycles a metre along the sheet
  mote: 0.7,
  moteScale: 2.2, // motes a metre
  moteSize: 0.06,
  moteDrift: 0.06, // metres a second the motes settle

  colorA: "#5fffc0",
  colorB: "#3a9aff",
  colorC: "#c05fff",
  colorHem: "#ff5f9a",
  colorCore: "#e8f0c0",
  colorMote: "#ffffff",
  colorBody: "#101c2a", // what the sheet covers with, apart from what it shines

  // The floor.
  floorSize: 18, // metres, the quad's whole extent
  floorFade: 0.35, // the share of its half-extent it fades over
  wet: 0.7, // 0..1 how wet the stone is
  wetDark: 0.55, // 0..1 how much that darkens it
  sheen: 0.8, // the reflection's strength
  sheenRough: 1.1, // cycles a metre of the surface's ripple
  sheenSpeed: 0.5,
  floorFresnel: 1.4,
  pool: 1, // 0..1 over the pools under the sheets
  poolWidth: 1.6, // metres either side of a sheet
  poolLength: 1, // 0..1 of the sheet's own half-width
  poolSoft: 1.1, // metres of feather
  rings: 0.8, // 0..1 over the impact rings
  ringScale: 0.55, // cells a metre
  ringPeriod: 0.9, // seconds a ring
  ringRadius: 0.5, // metres a ring reaches
  ringWidth: 0.035,
  floorOpacity: 1,
  colorWet: "#101c2a",
  colorPool: "#2a4258",
  colorRing: "#c8dcea",
};

export type CurtainParams = typeof DEFAULTS;

/** A fresh params object with every key at its default. */
export function curtainParams(): CurtainParams {
  return { ...DEFAULTS };
}

const num = (v: number | undefined | null, d: number): number => (v === undefined || v === null ? d : v);

const _ax = new THREE.Vector3();
const _ay = new THREE.Vector3();
const _az = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _along = new THREE.Vector3();
const _norm = new THREE.Vector3();

export interface CurtainOptions {
  /** The most sheets. */
  capacity?: number;
  /** Quads across a sheet (the ripple lives here) and up it. */
  segmentsX?: number;
  segmentsY?: number;
  mode?: number;
  layout?: number;
  /** The wet, lit floor under the sheets. */
  floor?: boolean;
  renderOrder?: number;
  name?: string;
}

export class Curtain {
  readonly capacity: number;
  readonly group = new THREE.Group();
  readonly geometry: THREE.InstancedBufferGeometry;
  /** Its shapes (the sheets, then the floor if it has one): add them to the spell's `shapes`. */
  readonly shapes: Shape[] = [];
  readonly mesh: THREE.Mesh;
  readonly material: THREE.Material;
  floorMesh: THREE.Mesh | null = null;
  floorMaterial: THREE.Material | null = null;
  private readonly sheets: Shape;
  private floorShape: Shape | null = null;
  private readonly diceA: Float32Array;
  private readonly diceB: Float32Array;
  /** x: the sheet's phase/hue/reveal roll, y: its slot. */
  private readonly seeds: Float32Array;
  private sheetDice: THREE.Vector4[] | null = null;
  private sheetJitter: THREE.Vector4[] | null = null;

  constructor({ capacity = 16, segmentsX = 32, segmentsY = 16, mode = CurtainMode.AURORA as number, layout = CurtainLayout.LINE as number, floor = false, renderOrder = 8, name = "Curtain" }: CurtainOptions = {}) {
    this.capacity = Math.max(1, Math.round(capacity));
    this.group.name = name;
    this.group.matrixAutoUpdate = false;

    // The sheets: one grid, drawn once a sheet with that sheet's dice.
    const plane = new THREE.PlaneGeometry(1, 1, Math.max(1, segmentsX | 0), Math.max(1, segmentsY | 0));
    this.diceA = new Float32Array(this.capacity * 4);
    this.diceB = new Float32Array(this.capacity * 4);
    this.seeds = new Float32Array(this.capacity * 4);
    for (let i = 0; i < this.capacity; i++) this.seeds[i * 4 + 1] = i;

    const geometry = new THREE.InstancedBufferGeometry();
    geometry.setAttribute("position", plane.getAttribute("position"));
    geometry.setAttribute("uv", plane.getAttribute("uv"));
    geometry.setIndex(plane.getIndex());
    geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(this.diceA, 4));
    geometry.setAttribute("fx1", new THREE.InstancedBufferAttribute(this.diceB, 4));
    geometry.setAttribute("fx2", new THREE.InstancedBufferAttribute(this.seeds, 4));
    geometry.instanceCount = 0;
    geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    this.geometry = geometry;

    const color = (hex: string) => new THREE.Color(hex);
    this.sheets = makeShape(fx, {
      name: `${name}:sheets`,
      source: curtainWesl,
      includes: [layoutWesl],
      geometry,
      blend: "premultiplied",
      readsDepth: true,
      uniforms: {
        uAnchor: new THREE.Vector3(), uAxisX: new THREE.Vector3(1, 0, 0), uAxisY: new THREE.Vector3(0, 1, 0), uAxisZ: new THREE.Vector3(0, 0, 1),
        uLayout: layout, uCount: DEFAULTS.count, uSpacing: DEFAULTS.spacing, uRadius: DEFAULTS.radius, uScatter: DEFAULTS.scatter, uSeed: DEFAULTS.seed,
        uMode: mode,
        uWidth: DEFAULTS.width, uWidthJitter: DEFAULTS.widthJitter, uHeight: DEFAULTS.height, uHeightJitter: DEFAULTS.heightJitter, uBase: DEFAULTS.base, uTaper: DEFAULTS.taper,
        uLean: DEFAULTS.lean, uLeanJitter: DEFAULTS.leanJitter, uRise: DEFAULTS.rise, uRiseSpread: DEFAULTS.riseSpread,
        uRippleAmp: DEFAULTS.rippleAmp, uRippleLength: DEFAULTS.rippleLength, uRippleSpeed: DEFAULTS.rippleSpeed, uRippleCurve: DEFAULTS.rippleCurve,
        uFoldAmp: DEFAULTS.foldAmp, uFoldLength: DEFAULTS.foldLength, uFoldSpeed: DEFAULTS.foldSpeed,
        uRippleNoise: DEFAULTS.rippleNoise, uRippleNoiseScale: DEFAULTS.rippleNoiseScale, uRippleNoiseSpeed: DEFAULTS.rippleNoiseSpeed, uPhaseSpread: DEFAULTS.phaseSpread,
        uAlphaBase: DEFAULTS.alphaBase, uAlphaTop: DEFAULTS.alphaTop, uAlphaCurve: DEFAULTS.alphaCurve,
        uEmissionBase: DEFAULTS.emissionBase, uEmissionTop: DEFAULTS.emissionTop, uEmissionCurve: DEFAULTS.emissionCurve,
        uBody: DEFAULTS.body, uFootFade: DEFAULTS.footFade, uHeadFade: DEFAULTS.headFade, uEdgeFade: DEFAULTS.edgeFade,
        uGraze: DEFAULTS.graze, uGrazeFloor: DEFAULTS.grazeFloor, uSoftFade: DEFAULTS.softFade,
        uStreakDensity: DEFAULTS.streakDensity, uStreakRepeat: DEFAULTS.streakRepeat, uStreakSpeed: DEFAULTS.streakSpeed, uStreakSpeedJitter: DEFAULTS.streakSpeedJitter,
        uStreakWidth: DEFAULTS.streakWidth, uStreakTail: DEFAULTS.streakTail, uStreakDuty: DEFAULTS.streakDuty, uHaze: DEFAULTS.haze,
        uRayScale: DEFAULTS.rayScale, uRaySpeed: DEFAULTS.raySpeed, uRaySharp: DEFAULTS.raySharp, uBandScale: DEFAULTS.bandScale, uBandSpeed: DEFAULTS.bandSpeed, uHem: DEFAULTS.hem,
        uCoreWidth: DEFAULTS.coreWidth, uCanopy: DEFAULTS.canopy, uCanopySoft: DEFAULTS.canopySoft, uCanopyScale: DEFAULTS.canopyScale,
        uMote: DEFAULTS.mote, uMoteScale: DEFAULTS.moteScale, uMoteSize: DEFAULTS.moteSize, uMoteDrift: DEFAULTS.moteDrift,
        uColorA: color(DEFAULTS.colorA), uColorB: color(DEFAULTS.colorB), uColorC: color(DEFAULTS.colorC), uColorHem: color(DEFAULTS.colorHem),
        uColorCore: color(DEFAULTS.colorCore), uColorMote: color(DEFAULTS.colorMote), uColorBody: color(DEFAULTS.colorBody),
        uTintSpread: DEFAULTS.tintSpread, uGlow: DEFAULTS.glow, uOpacity: DEFAULTS.opacity,
        uGlobalGlow: 1, uShaderIntensity: 1,
      },
    });
    this.shapes.push(this.sheets);
    this.mesh = this.sheets.mesh;
    this.material = this.sheets.material;
    this.mesh.renderOrder = renderOrder;
    this.group.add(this.mesh);

    if (floor) this.buildFloor(name, renderOrder, layout);

    this.roll();
  }

  private buildFloor(name: string, renderOrder: number, layout: number): void {
    this.sheetDice = Array.from({ length: FLOOR_SHEETS }, () => new THREE.Vector4(0, 0, 0, 0));
    // Each sheet's jitter across, four to a vector.
    this.sheetJitter = Array.from({ length: FLOOR_SHEETS / 4 }, () => new THREE.Vector4(0, 0, 0, 0));
    const color = (hex: string) => new THREE.Color(hex);
    this.floorShape = makeShape(fx, {
      name: `${name}:floor`,
      source: floorWesl,
      includes: [layoutWesl],
      geometry: new THREE.PlaneGeometry(1, 1, 1, 1),
      blend: "premultiplied",
      readsDepth: true,
      uniforms: {
        uAnchor: new THREE.Vector3(), uAxisX: new THREE.Vector3(1, 0, 0), uAxisY: new THREE.Vector3(0, 1, 0), uAxisZ: new THREE.Vector3(0, 0, 1),
        uLayout: layout, uCount: DEFAULTS.count, uSpacing: DEFAULTS.spacing, uRadius: DEFAULTS.radius, uScatter: DEFAULTS.scatter, uSeed: DEFAULTS.seed,
        uFloorSize: DEFAULTS.floorSize, uFloorFade: DEFAULTS.floorFade, uWet: DEFAULTS.wet, uWetDark: DEFAULTS.wetDark,
        uSheen: DEFAULTS.sheen, uSheenRough: DEFAULTS.sheenRough, uSheenSpeed: DEFAULTS.sheenSpeed, uFresnel: DEFAULTS.floorFresnel,
        uPool: DEFAULTS.pool, uPoolWidth: DEFAULTS.poolWidth, uPoolLength: DEFAULTS.poolLength, uPoolSoft: DEFAULTS.poolSoft,
        uRings: DEFAULTS.rings, uRingScale: DEFAULTS.ringScale, uRingPeriod: DEFAULTS.ringPeriod, uRingRadius: DEFAULTS.ringRadius, uRingWidth: DEFAULTS.ringWidth,
        uColorWet: color(DEFAULTS.colorWet), uColorPool: color(DEFAULTS.colorPool), uColorRing: color(DEFAULTS.colorRing),
        uFloorOpacity: DEFAULTS.floorOpacity, uSheetHalf: DEFAULTS.width * 0.5,
        uGlobalGlow: 1, uShaderIntensity: 1,
        uSheetDice: this.sheetDice, uSheetJitter: this.sheetJitter,
      },
    });
    this.shapes.push(this.floorShape);
    this.floorMesh = this.floorShape.mesh;
    this.floorMaterial = this.floorShape.material;
    // Under the sheets.
    this.floorMesh.renderOrder = renderOrder - 1;
    this.group.add(this.floorMesh);
  }

  /** What to add to the spell's group. */
  get object3D(): THREE.Group {
    return this.group;
  }

  /** The sheets' shader's numbers. */
  get uniforms(): Shape["u"] {
    return this.sheets.u;
  }

  /** One, or two with the floor. */
  get drawCalls(): number {
    return this.floorMesh ? 2 : 1;
  }

  /** Sheets drawn this frame. */
  get instanceCount(): number {
    return this.geometry.instanceCount;
  }

  get visible(): boolean {
    return this.group.visible;
  }

  set visible(v: boolean) {
    this.group.visible = !!v;
  }

  /** Rain, aurora or shaft: it can change at any time. */
  get mode(): number {
    return this.sheets.u.uMode.value;
  }

  set mode(m: number) {
    this.sheets.u.uMode.value = m | 0;
  }

  /** Line, ring or scatter: it can change at any time, and the floor follows. */
  get layout(): number {
    return this.sheets.u.uLayout.value;
  }

  set layout(l: number) {
    this.sheets.u.uLayout.value = l | 0;
    if (this.floorShape) this.floorShape.u.uLayout.value = l | 0;
  }

  /** Places the curtain: `anchor` is its foot (the spell's space, metres), `along` the layout's
   * +X (for a wall across a cast, the cast's side, not its direction), `up` the sheets' up axis
   * (tilt it, towards the sun say, for slanted shafts). */
  setPlacement(anchor: THREE.Vector3, along: THREE.Vector3, up: THREE.Vector3): this {
    _ax.copy(along).normalize();
    _az.crossVectors(up, _ax).normalize();
    _ay.crossVectors(_ax, _az).normalize();
    for (const shape of this.shapes) {
      shape.u.uAnchor.value.copy(anchor);
      shape.u.uAxisX.value.copy(_ax);
      shape.u.uAxisY.value.copy(_ay);
      shape.u.uAxisZ.value.copy(_az);
    }
    return this;
  }

  /** Rolls every sheet's dice again: at the start of a cast and nowhere else. `seed` is the
   * cast's own number for the layout. */
  roll(seed: number = rand() * 100): this {
    for (const shape of this.shapes) shape.u.uSeed.value = seed;
    for (let i = 0; i < this.capacity; i++) {
      const o = i * 4;
      this.diceA[o + 0] = rand(); // disc radius
      this.diceA[o + 1] = rand(); // disc angle
      this.diceA[o + 2] = rand(); // bearing
      this.diceA[o + 3] = rand(); // jitter along
      this.diceB[o + 0] = rand(); // jitter across
      this.diceB[o + 1] = rand(); // width
      this.diceB[o + 2] = rand(); // height
      this.diceB[o + 3] = rand(); // lean
      this.seeds[o] = rand(); // phase, hue, reveal
    }
    this.geometry.getAttribute("fx0").needsUpdate = true;
    this.geometry.getAttribute("fx1").needsUpdate = true;
    this.geometry.getAttribute("fx2").needsUpdate = true;

    if (this.sheetDice && this.sheetJitter) {
      for (let i = 0; i < FLOOR_SHEETS; i++) {
        const src = (i < this.capacity ? i : 0) * 4;
        this.sheetDice[i].set(this.diceA[src + 0], this.diceA[src + 1], this.diceA[src + 2], this.diceA[src + 3]);
        this.sheetJitter[i >> 2].setComponent(i & 3, this.diceB[src + 0]);
      }
    }
    return this;
  }

  /** Hides it, ready for the next cast. */
  reset(): this {
    this.geometry.instanceCount = 0;
    this.group.visible = false;
    return this;
  }

  /** Gives the shaders this frame's numbers. `_now` (seconds since the cast began) is taken as
   * the reference takes it: a curtain's motion rides the shared clock, so it doesn't restart
   * with each cast. */
  update(_now: number, p: Partial<CurtainParams>): this {
    const u = this.sheets.u;
    const g = settings.global;

    const count = Math.max(0, Math.min(this.capacity, Math.round(num(p.count, DEFAULTS.count))));
    this.geometry.instanceCount = count;
    for (const shape of this.shapes) {
      const l = shape.u;
      l.uCount.value = count;
      l.uSpacing.value = num(p.spacing, DEFAULTS.spacing);
      l.uRadius.value = num(p.radius, DEFAULTS.radius);
      l.uScatter.value = num(p.scatter, DEFAULTS.scatter);
      if (p.seed !== undefined && p.seed !== null) l.uSeed.value = p.seed;
      l.uGlobalGlow.value = g.glow;
      l.uShaderIntensity.value = g.shaderIntensity;
    }

    u.uWidth.value = num(p.width, DEFAULTS.width);
    u.uWidthJitter.value = num(p.widthJitter, DEFAULTS.widthJitter);
    u.uHeight.value = num(p.height, DEFAULTS.height);
    u.uHeightJitter.value = num(p.heightJitter, DEFAULTS.heightJitter);
    u.uBase.value = num(p.base, DEFAULTS.base);
    u.uTaper.value = num(p.taper, DEFAULTS.taper);
    u.uLean.value = num(p.lean, DEFAULTS.lean);
    u.uLeanJitter.value = num(p.leanJitter, DEFAULTS.leanJitter);
    u.uRise.value = num(p.rise, DEFAULTS.rise);
    // Under 1: at 1 every sheet would pop in at once or never appear.
    u.uRiseSpread.value = Math.min(num(p.riseSpread, DEFAULTS.riseSpread), 0.95);

    u.uRippleAmp.value = num(p.rippleAmp, DEFAULTS.rippleAmp);
    u.uRippleLength.value = num(p.rippleLength, DEFAULTS.rippleLength);
    u.uRippleSpeed.value = num(p.rippleSpeed, DEFAULTS.rippleSpeed);
    u.uRippleCurve.value = num(p.rippleCurve, DEFAULTS.rippleCurve);
    u.uFoldAmp.value = num(p.foldAmp, DEFAULTS.foldAmp);
    u.uFoldLength.value = num(p.foldLength, DEFAULTS.foldLength);
    u.uFoldSpeed.value = num(p.foldSpeed, DEFAULTS.foldSpeed);
    u.uRippleNoise.value = num(p.rippleNoise, DEFAULTS.rippleNoise);
    u.uRippleNoiseScale.value = num(p.rippleNoiseScale, DEFAULTS.rippleNoiseScale);
    u.uRippleNoiseSpeed.value = num(p.rippleNoiseSpeed, DEFAULTS.rippleNoiseSpeed);
    u.uPhaseSpread.value = num(p.phaseSpread, DEFAULTS.phaseSpread);

    u.uAlphaBase.value = num(p.alphaBase, DEFAULTS.alphaBase);
    u.uAlphaTop.value = num(p.alphaTop, DEFAULTS.alphaTop);
    u.uAlphaCurve.value = num(p.alphaCurve, DEFAULTS.alphaCurve);
    u.uEmissionBase.value = num(p.emissionBase, DEFAULTS.emissionBase);
    u.uEmissionTop.value = num(p.emissionTop, DEFAULTS.emissionTop);
    u.uEmissionCurve.value = num(p.emissionCurve, DEFAULTS.emissionCurve);

    u.uBody.value = num(p.body, DEFAULTS.body);
    u.uFootFade.value = num(p.footFade, DEFAULTS.footFade);
    u.uHeadFade.value = num(p.headFade, DEFAULTS.headFade);
    u.uEdgeFade.value = num(p.edgeFade, DEFAULTS.edgeFade);
    u.uGraze.value = num(p.graze, DEFAULTS.graze);
    u.uGrazeFloor.value = num(p.grazeFloor, DEFAULTS.grazeFloor);
    u.uSoftFade.value = num(p.softFade, DEFAULTS.softFade);
    u.uOpacity.value = num(p.opacity, DEFAULTS.opacity);
    u.uGlow.value = num(p.glow, DEFAULTS.glow);
    u.uTintSpread.value = num(p.tintSpread, DEFAULTS.tintSpread);

    u.uStreakDensity.value = num(p.streakDensity, DEFAULTS.streakDensity);
    u.uStreakRepeat.value = num(p.streakRepeat, DEFAULTS.streakRepeat);
    u.uStreakSpeed.value = num(p.streakSpeed, DEFAULTS.streakSpeed);
    u.uStreakSpeedJitter.value = num(p.streakSpeedJitter, DEFAULTS.streakSpeedJitter);
    u.uStreakWidth.value = num(p.streakWidth, DEFAULTS.streakWidth);
    u.uStreakTail.value = num(p.streakTail, DEFAULTS.streakTail);
    u.uStreakDuty.value = num(p.streakDuty, DEFAULTS.streakDuty);
    u.uHaze.value = num(p.haze, DEFAULTS.haze);

    u.uRayScale.value = num(p.rayScale, DEFAULTS.rayScale);
    u.uRaySpeed.value = num(p.raySpeed, DEFAULTS.raySpeed);
    u.uRaySharp.value = num(p.raySharp, DEFAULTS.raySharp);
    u.uBandScale.value = num(p.bandScale, DEFAULTS.bandScale);
    u.uBandSpeed.value = num(p.bandSpeed, DEFAULTS.bandSpeed);
    u.uHem.value = num(p.hem, DEFAULTS.hem);

    u.uCoreWidth.value = num(p.coreWidth, DEFAULTS.coreWidth);
    u.uCanopy.value = num(p.canopy, DEFAULTS.canopy);
    u.uCanopySoft.value = num(p.canopySoft, DEFAULTS.canopySoft);
    u.uCanopyScale.value = num(p.canopyScale, DEFAULTS.canopyScale);
    u.uMote.value = num(p.mote, DEFAULTS.mote);
    u.uMoteScale.value = num(p.moteScale, DEFAULTS.moteScale);
    u.uMoteSize.value = num(p.moteSize, DEFAULTS.moteSize);
    u.uMoteDrift.value = num(p.moteDrift, DEFAULTS.moteDrift);

    copyColor(u.uColorA.value, p.colorA || DEFAULTS.colorA);
    copyColor(u.uColorB.value, p.colorB || DEFAULTS.colorB);
    copyColor(u.uColorC.value, p.colorC || DEFAULTS.colorC);
    copyColor(u.uColorHem.value, p.colorHem || DEFAULTS.colorHem);
    copyColor(u.uColorCore.value, p.colorCore || DEFAULTS.colorCore);
    copyColor(u.uColorMote.value, p.colorMote || DEFAULTS.colorMote);
    copyColor(u.uColorBody.value, p.colorBody || DEFAULTS.colorBody);

    if (this.floorShape) {
      const f = this.floorShape.u;
      f.uFloorSize.value = num(p.floorSize, DEFAULTS.floorSize);
      f.uFloorFade.value = num(p.floorFade, DEFAULTS.floorFade);
      f.uWet.value = num(p.wet, DEFAULTS.wet);
      f.uWetDark.value = num(p.wetDark, DEFAULTS.wetDark);
      f.uSheen.value = num(p.sheen, DEFAULTS.sheen);
      f.uSheenRough.value = num(p.sheenRough, DEFAULTS.sheenRough);
      f.uSheenSpeed.value = num(p.sheenSpeed, DEFAULTS.sheenSpeed);
      f.uFresnel.value = num(p.floorFresnel, DEFAULTS.floorFresnel);
      f.uPool.value = num(p.pool, DEFAULTS.pool);
      f.uPoolWidth.value = num(p.poolWidth, DEFAULTS.poolWidth);
      f.uPoolLength.value = num(p.poolLength, DEFAULTS.poolLength);
      f.uPoolSoft.value = num(p.poolSoft, DEFAULTS.poolSoft);
      f.uRings.value = num(p.rings, DEFAULTS.rings);
      f.uRingScale.value = num(p.ringScale, DEFAULTS.ringScale);
      f.uRingPeriod.value = num(p.ringPeriod, DEFAULTS.ringPeriod);
      f.uRingRadius.value = num(p.ringRadius, DEFAULTS.ringRadius);
      f.uRingWidth.value = num(p.ringWidth, DEFAULTS.ringWidth);
      f.uFloorOpacity.value = num(p.floorOpacity, DEFAULTS.floorOpacity);
      // The pools follow the sheets' width as it is now.
      f.uSheetHalf.value = num(p.width, DEFAULTS.width) * 0.5;
      copyColor(f.uColorWet.value, p.colorWet || DEFAULTS.colorWet);
      copyColor(f.uColorPool.value, p.colorPool || DEFAULTS.colorPool);
      copyColor(f.uColorRing.value, p.colorRing || DEFAULTS.colorRing);
    }
    return this;
  }

  /** A point on sheet `index` (0 to count - 1), in the spell's space: where to hang an emitter.
   * `across` is -1..1 over the sheet's width, `height` 0..1 up it. It's where the shader puts the
   * sheet, without the travelling ripple (droplets should leave a clean line). `p` is what
   * `update` was given. */
  sheetPoint(index: number, p: Partial<CurtainParams>, out: THREE.Vector3, across = 0, height = 0): THREE.Vector3 {
    const l = this.sheets.u;
    const n = Math.max(1, Math.min(this.capacity, Math.round(num(p.count, DEFAULTS.count))));
    const slot = Math.max(0, Math.min(n - 1, index | 0));
    const o = slot * 4;

    const dRadius = this.diceA[o + 0];
    const dAngle = this.diceA[o + 1];
    const dBearing = this.diceA[o + 2];
    const dJitterAlong = this.diceA[o + 3];
    const dJitterAcross = this.diceB[o + 0];

    const ax = l.uAxisX.value as THREE.Vector3;
    const ay = l.uAxisY.value as THREE.Vector3;
    const az = l.uAxisZ.value as THREE.Vector3;
    const radius = num(p.radius, DEFAULTS.radius);
    const spacing = num(p.spacing, DEFAULTS.spacing);

    if (l.uLayout.value === CurtainLayout.RING) {
      const a = ((slot + 0.5) / n) * Math.PI * 2;
      const c = Math.cos(a);
      const s = Math.sin(a);
      _norm.copy(ax).multiplyScalar(c).addScaledVector(az, s);
      _along.copy(ax).multiplyScalar(-s).addScaledVector(az, c);
      _centre.copy(l.uAnchor.value).addScaledVector(_norm, radius);
    } else if (l.uLayout.value === CurtainLayout.SCATTER) {
      const rr = radius * Math.sqrt(Math.min(Math.max(dRadius, 0), 1));
      const aa = dAngle * Math.PI * 2;
      _centre.copy(l.uAnchor.value).addScaledVector(ax, Math.cos(aa) * rr).addScaledVector(az, Math.sin(aa) * rr);
      const b = dBearing * Math.PI * 2;
      _along.copy(ax).multiplyScalar(Math.cos(b)).addScaledVector(az, Math.sin(b));
      _norm.crossVectors(_along, ay).normalize();
    } else {
      _centre.copy(l.uAnchor.value).addScaledVector(ax, (slot - (n - 1) * 0.5) * spacing);
      _along.copy(ax);
      _norm.copy(az);
    }

    const scatter = num(p.scatter, DEFAULTS.scatter);
    _centre.addScaledVector(_along, (dJitterAlong - 0.5) * scatter * 2).addScaledVector(_norm, (dJitterAcross - 0.5) * scatter * 2);

    const hh = Math.min(Math.max(height, 0), 1);
    const w = num(p.width, DEFAULTS.width) * (1 + (this.diceB[o + 1] - 0.5) * 2 * num(p.widthJitter, DEFAULTS.widthJitter)) * (1 + (num(p.taper, DEFAULTS.taper) - 1) * hh);
    const tall = num(p.height, DEFAULTS.height) * (1 + (this.diceB[o + 2] - 0.5) * 2 * num(p.heightJitter, DEFAULTS.heightJitter));
    const lean = num(p.lean, DEFAULTS.lean) * (1 + (this.diceB[o + 3] - 0.5) * 2 * num(p.leanJitter, DEFAULTS.leanJitter));

    return out.copy(_centre).addScaledVector(_along, across * w * 0.5).addScaledVector(ay, num(p.base, DEFAULTS.base) + hh * tall).addScaledVector(_norm, lean * hh);
  }

  dispose(): void {
    this.group.visible = false;
    this.geometry.dispose();
    this.material.dispose();
    if (this.floorMesh && this.floorMaterial) {
      this.floorMesh.geometry.dispose();
      this.floorMaterial.dispose();
    }
    this.group.parent?.remove(this.group);
  }
}
