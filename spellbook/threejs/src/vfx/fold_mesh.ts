// Paper that folds without stretching (the reference's FoldMesh.js): a flat sheet with a crease
// pattern, folded from one number, `progress`. Every vertex is moved by a product of rigid
// motions, one for each crease, so the paper keeps every distance on it at every stage of the
// fold. Its other mode, FoldPattern.UNROLL, is a scroll: one continuous bend, the sheet placed by
// arc length from its free end. One draw call for the whole flock of sheets.
//
// A crease is a line on the unfolded sheet (which runs -0.5..0.5 on both axes) with a signed
// angle. The half of the sheet to the right of the line's direction moves; a positive angle lifts
// it (a valley, seen from above), a negative one drives it down (a mountain). Tables are written
// root first: the folds that carry other folds come first.
//
//   this.paper = new FoldMesh(this, { pattern: FoldPattern.CRANE, layout: FoldLayout.LINE, capacity: 24 });
//   this.paper.roll(seed);                                   // in onSpawn
//   this.paper.setColors(c.colorPaper, c.colorShade, c.colorTransmit, c.colorInk, c.colorCrease);
//   this.paper.setBasis(origin, direction, mirroredSide, length);   // every frame
//   this.paper.update(this.age, params);
//   this.paper.reset();                                      // in onDestroy

import * as THREE from "three/webgpu";
import { putColor } from "../color";
import { saturate } from "../math";
import { rand } from "../random";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import foldWesl from "./fold_mesh.wesl?raw";

/** The most creases a table can have. */
export const MAX_CREASES = 12;

/** Which crease table is loaded. */
export const FoldPattern = Object.freeze({
  /** No creases: a sheet, a page, a leaf. What a crane unfolds into. */
  FLAT: 0,
  /** A paper dart: keel, two nose folds, two wings. A rectangle will do. */
  DART: 1,
  /** A stylised crane: body, swept wings, tail, neck, head. It wants a square. */
  CRANE: 2,
  /** An accordion of parallel pleats, from `fanCreases(count)`. */
  FAN: 3,
  /** Not a crease pattern: the sheet wraps onto a spool, paid out by `payout`. */
  UNROLL: 4,
});

/** Where the sheets stand. */
export const FoldLayout = Object.freeze({
  /** Strung down the cast's line, lying flat, nose first: a flock. */
  LINE: 0,
  /** Standing upright around a circle, facing out: scrolls, banners, walls. */
  ZONE: 1,
  /** One sheet at the anchor, carried down the cast by `travel`. */
  SINGLE: 2,
});

/** Crease signs, so a table reads as folding instructions. */
export const VALLEY = 1;
export const MOUNTAIN = -1;

/** One crease. Everything is without units: shares of the unfolded sheet, half-turns, and shares
 * of `progress`. */
export interface Crease {
  /** A point on the crease's line, in sheet units (-0.5..0.5). */
  o?: number[];
  /** The line's direction, in sheet units. */
  dir?: number[];
  /** The fold's angle in half-turns: positive a valley, negative a mountain. */
  turns?: number;
  /** The progress at which this crease starts folding, and at which it's fully folded. */
  t0?: number;
  t1?: number;
  /** Multiplies the hinge's radius. */
  hinge?: number;
  /** The gate's direction through `o`: the fold only applies inside a slab along it (a cut, for
   * creases that are strips and not halves). */
  gate?: number[];
  /** The slab's bounds, in sheet units. */
  span?: number[];
}

// A paper dart. Root first: the keel, the two nose folds inside it, then the wings. The nose folds
// stop at 0.94 turns: a fold lying exactly flat on the sheet under it is two surfaces at the same
// depth.
const DART_CREASES: Crease[] = [
  { o: [0, 0], dir: [0, -1], turns: 0.12 * VALLEY, t0: 0, t1: 0.35 }, // keel, left half
  { o: [0, 0], dir: [0, 1], turns: 0.12 * VALLEY, t0: 0, t1: 0.35 }, // keel, right half
  { o: [0, 0.5], dir: [-0.7071, -0.7071], turns: 0.94 * VALLEY, t0: 0.15, t1: 0.7 }, // nose, left
  { o: [0, 0.5], dir: [0.7071, -0.7071], turns: 0.94 * VALLEY, t0: 0.15, t1: 0.7 }, // nose, right
  { o: [-0.16, 0], dir: [0, -1], turns: 0.8 * MOUNTAIN, t0: 0.55, t1: 1 }, // wing, left
  { o: [0.16, 0], dir: [0, 1], turns: 0.8 * MOUNTAIN, t0: 0.55, t1: 1 }, // wing, right
];

// A crane, stylised. The sheet's +v is the head end. Root first: the spine lifts both halves into
// the body, the wings break back out of them, and the tail, neck and head are gated strips down
// the middle. The windows are laid end to end, so the bird assembles in the order it would be
// folded.
const CRANE_CREASES: Crease[] = [
  { o: [0, 0], dir: [0, -1], turns: 0.55 * VALLEY, t0: 0, t1: 0.45 }, // spine, left half
  { o: [0, 0], dir: [0, 1], turns: 0.55 * VALLEY, t0: 0, t1: 0.45 }, // spine, right half
  { o: [-0.17, 0], dir: [0, -1], turns: 0.35 * MOUNTAIN, t0: 0.3, t1: 0.7 }, // wing break, left
  { o: [0.17, 0], dir: [0, 1], turns: 0.35 * MOUNTAIN, t0: 0.3, t1: 0.7 }, // wing break, right
  { o: [0, -0.22], dir: [1, 0], turns: 0.5 * VALLEY, t0: 0.45, t1: 0.75, gate: [0, 1], span: [-0.13, 0.13] }, // tail: a strip, not a half
  { o: [0, 0.15], dir: [-1, 0], turns: 0.6 * VALLEY, t0: 0.55, t1: 0.9, gate: [0, 1], span: [-0.11, 0.11] }, // neck
  { o: [0, 0.35], dir: [-1, 0], turns: 0.75 * MOUNTAIN, t0: 0.8, t1: 1, gate: [0, 1], span: [-0.11, 0.11], hinge: 0.6 }, // head
];

/** An accordion of `count` parallel pleats (2 to MAX_CREASES); `turns` is the first fold's
 * half-turns (1 lies flat). The first crease turns the sheet by the angle and every one after it
 * by twice that the other way, because each has to undo its parent and go as far again. */
export function fanCreases(count = 8, turns = 0.5): Crease[] {
  const n = Math.max(2, Math.min(MAX_CREASES, Math.round(count)));
  const table: Crease[] = [];
  for (let i = 0; i < n; i++) {
    const u = -0.5 + ((i + 1) / (n + 1)) * 1;
    const magnitude = i === 0 ? turns : turns * 2;
    const sign = i % 2 === 0 ? VALLEY : MOUNTAIN;
    table.push({
      o: [u, 0],
      dir: [0, 1], // the moving flap is everything to the right of this pleat
      turns: magnitude * sign,
      // Pleats close outward from the first, a beat apart, so the fan opens like a fan.
      t0: (i / n) * 0.5,
      t1: 0.5 + (i / n) * 0.5,
    });
  }
  return table;
}

/** The crease tables by `FoldPattern` (UNROLL and FLAT have none). */
export const CREASE_PATTERNS: Readonly<Record<number, Crease[]>> = Object.freeze({
  [FoldPattern.FLAT]: [],
  [FoldPattern.DART]: DART_CREASES,
  [FoldPattern.CRANE]: CRANE_CREASES,
  [FoldPattern.FAN]: fanCreases(8),
  [FoldPattern.UNROLL]: [],
});

/** What makes the flock's shape: a spell (`Ability.shape`). */
export interface ShapeHost {
  shape(options: ShapeOptions): Shape;
}

export interface FoldMeshOptions {
  /** A `FoldPattern`; `setPattern()` changes it later. */
  pattern?: number;
  /** A `FoldLayout`. */
  layout?: number;
  /** Sheets in the pool. */
  capacity?: number;
  /** The grid across the sheet. A crease is only as sharp as the grid: 24 is a crane; a scroll
   * wants 12 across and 48 along. */
  segments?: number;
  /** The grid along the sheet; as `segments` if left out. UNROLL spends nearly everything here. */
  segmentsV?: number;
  renderOrder?: number;
  name?: string;
}

export type FoldMeshParams = ReturnType<typeof foldMeshParams>;

export class FoldMesh {
  readonly capacity: number;
  readonly geometry: THREE.InstancedBufferGeometry;
  readonly material: THREE.Material;
  readonly mesh: THREE.Mesh;
  /** The pattern last loaded by name. */
  pattern: number;
  /** Sheets drawn on the last update. */
  liveSheets = 0;
  /** The seed of the last `roll()`. */
  seed = 0;

  private readonly shape: Shape;
  // Each sheet's rolls: (lateral, along, lift, size) and (bearing, phase, tint, stagger).
  private readonly dice: Float32Array;
  private readonly diceB: Float32Array;
  private readonly diceAttr: THREE.InstancedBufferAttribute;
  private readonly diceBAttr: THREE.InstancedBufferAttribute;
  private readonly creaseLine: THREE.Vector4[] = [];
  private readonly creaseFold: THREE.Vector4[] = [];
  private readonly creaseGate: THREE.Vector4[] = [];
  private readonly origin = new THREE.Vector3();
  private readonly direction = new THREE.Vector3(0, 0, 1);
  private readonly side = new THREE.Vector3(1, 0, 0);
  private readonly up = new THREE.Vector3(0, 1, 0);
  private length = 1;
  /** The last settings `update()` took. */
  private readonly p = foldMeshParams();
  private shown = true;
  private live = false;

  /** `parent`: the spell, which makes the shape. */
  constructor(parent: ShapeHost, options: FoldMeshOptions = {}) {
    const { pattern = FoldPattern.CRANE, layout = FoldLayout.LINE, capacity = 32, segments = 20, segmentsV = segments, renderOrder = 4, name = "FoldMesh" } = options;

    this.capacity = Math.max(1, capacity | 0);

    // The sheet's grid.
    const nx = Math.max(1, segments | 0);
    const nz = Math.max(1, segmentsV | 0);
    const vertices = (nx + 1) * (nz + 1);
    const sheet = new Float32Array(vertices * 2);
    for (let j = 0; j <= nz; j++) {
      for (let i = 0; i <= nx; i++) {
        const o = (j * (nx + 1) + i) * 2;
        sheet[o] = i / nx - 0.5;
        sheet[o + 1] = j / nz - 0.5;
      }
    }
    const indices = new Uint16Array(nx * nz * 6);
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

    this.dice = new Float32Array(this.capacity * 4);
    this.diceB = new Float32Array(this.capacity * 4);
    const slots = new Float32Array(this.capacity * 4);
    for (let i = 0; i < this.capacity; i++) slots[i * 4] = i;
    this.diceAttr = new THREE.InstancedBufferAttribute(this.dice, 4);
    this.diceBAttr = new THREE.InstancedBufferAttribute(this.diceB, 4);

    const geometry = new THREE.InstancedBufferGeometry();
    // The shader places every vertex: the positions are only there because a geometry has them.
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(vertices * 3), 3));
    // Each vertex's place on its unfolded sheet.
    geometry.setAttribute("uv", new THREE.BufferAttribute(sheet, 2));
    geometry.setIndex(new THREE.BufferAttribute(indices, 1));
    geometry.setAttribute("fx0", this.diceAttr);
    geometry.setAttribute("fx1", this.diceBAttr);
    geometry.setAttribute("fx2", new THREE.InstancedBufferAttribute(slots, 4));
    geometry.instanceCount = 0;
    geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    this.geometry = geometry;

    // The crease table lives in uniforms, made once.
    for (let i = 0; i < MAX_CREASES; i++) {
      this.creaseLine.push(new THREE.Vector4(0, 0, 0, 1));
      this.creaseFold.push(new THREE.Vector4(0, 0, 1, 1));
      this.creaseGate.push(new THREE.Vector4(0, 0, -9, 9));
    }

    this.shape = parent.shape({
      name,
      source: foldWesl,
      geometry,
      // Paper, not light: blended, and it writes depth so the flaps of a sheet and the sheets of
      // a flock hide each other properly.
      blend: "blend",
      depthWrite: true,
      doubleSided: true,
      uniforms: {
        uSeed: 0,
        uMode: pattern === FoldPattern.UNROLL ? 1 : 0,

        uOrigin: new THREE.Vector3(),
        uForward: new THREE.Vector3(0, 0, 1),
        uSide: new THREE.Vector3(1, 0, 0),
        uUp: new THREE.Vector3(0, 1, 0),
        uLength: 12,

        uLayout: layout,
        uCount: 0,
        uTravel: 0,
        uSpread: DEFAULTS.spread,
        uStretch: DEFAULTS.stretch,
        uLift: DEFAULTS.lift,
        uLiftJitter: DEFAULTS.liftJitter,
        uRadius: DEFAULTS.radius,
        uRadiusJitter: DEFAULTS.radiusJitter,
        uArc: DEFAULTS.arc,
        uArcPhase: DEFAULTS.arcPhase,

        uPitch: DEFAULTS.pitch,
        uYaw: DEFAULTS.yaw,
        uYawJitter: DEFAULTS.yawJitter,
        uRoll: DEFAULTS.roll,
        uRollJitter: DEFAULTS.rollJitter,
        uBob: DEFAULTS.bob,
        uBobRate: DEFAULTS.bobRate,
        uTumble: DEFAULTS.tumble,
        uSizeJitter: DEFAULTS.sizeJitter,

        uSpreadStagger: DEFAULTS.foldStagger,
        uReveal: DEFAULTS.reveal,
        uRevealSpread: DEFAULTS.revealSpread,

        uSheetSize: new THREE.Vector2(DEFAULTS.sheetWidth, DEFAULTS.sheetLength),
        uProgress: DEFAULTS.progress,
        uFoldGain: DEFAULTS.foldGain,
        uHinge: DEFAULTS.hinge,
        uStageEase: DEFAULTS.stageEase,
        uThickness: DEFAULTS.thickness,
        uCreaseCount: 0,
        uCreaseLine: this.creaseLine,
        uCreaseFold: this.creaseFold,
        uCreaseGate: this.creaseGate,

        uPayout: DEFAULTS.payout,
        uCore: DEFAULTS.core,
        uPaper: DEFAULTS.paper,
        uCurl: DEFAULTS.curl,
        uSpoolClimb: DEFAULTS.spoolClimb,
        uSpin: DEFAULTS.spin,

        uShaderIntensity: 1,
        uColorPaper: new THREE.Color(DEFAULTS.colorPaper),
        uColorShade: new THREE.Color(DEFAULTS.colorShade),
        uColorTransmit: new THREE.Color(DEFAULTS.colorTransmit),
        uColorInk: new THREE.Color(DEFAULTS.colorInk),
        uColorCrease: new THREE.Color(DEFAULTS.colorCrease),

        uAmbient: DEFAULTS.ambient,
        uWrap: DEFAULTS.wrap,
        uTransmit: DEFAULTS.transmit,
        uTransmitPower: DEFAULTS.transmitPower,
        uSheen: DEFAULTS.sheen,
        uGloss: DEFAULTS.gloss,

        uGrain: DEFAULTS.grain,
        uGrainScale: DEFAULTS.grainScale,
        uGrainAngle: DEFAULTS.grainAngle,
        uGrainAniso: DEFAULTS.grainAniso,
        uFleck: DEFAULTS.fleck,
        uLaid: DEFAULTS.laid,
        uLaidPitch: DEFAULTS.laidPitch,
        uChainPitch: DEFAULTS.chainPitch,

        uCreaseGlow: DEFAULTS.creaseGlow,
        uCreaseDark: DEFAULTS.creaseDark,
        uCreaseSharp: DEFAULTS.creaseSharp,

        uInk: DEFAULTS.ink,
        uInkRows: DEFAULTS.inkRows,
        uInkCols: DEFAULTS.inkCols,
        uInkFill: DEFAULTS.inkFill,
        uInkWeight: DEFAULTS.inkWeight,
        uInkMargin: DEFAULTS.inkMargin,
        uInkSeed: DEFAULTS.inkSeed,
        uInkGhost: DEFAULTS.inkGhost,

        uEdge: DEFAULTS.edge,
        uTintSpread: DEFAULTS.tintSpread,
        uOpacity: DEFAULTS.opacity,
        uWoundShade: DEFAULTS.woundShade,
        // Blended here, so a sheet that's part there is part transparent, not dithered.
        uCutout: 0,
      },
    });
    this.material = this.shape.material;
    this.mesh = this.shape.mesh;
    this.mesh.renderOrder = renderOrder;
    this.mesh.castShadow = false;
    this.mesh.receiveShadow = false;
    this.mesh.visible = false;

    this.pattern = pattern;
    this.setPattern(pattern);
    this.roll(0);
  }

  get uniforms(): Shape["u"] {
    return this.shape.u;
  }

  /** Sheets drawn on the last update (for `Ability.instanceCount`). */
  get count(): number {
    return this.liveSheets;
  }

  /** One, however many sheets. */
  get drawCalls(): number {
    return 1;
  }

  /** Shows or hides the whole flock, whatever `update()` decides. */
  get visible(): boolean {
    return this.shown;
  }

  set visible(v: boolean) {
    this.shown = !!v;
    this.mesh.visible = this.shown && this.live;
  }

  /** Where the flock stands: a `FoldLayout`. */
  get layout(): number {
    return this.uniforms.uLayout.value;
  }

  set layout(l: number) {
    this.uniforms.uLayout.value = l | 0;
  }

  /** Loads a crease table: a `FoldPattern` (which also switches between folding and unrolling)
   * or a table of the spell's own. Free to call every frame. */
  setPattern(pattern: number | Crease[]): this {
    const table = Array.isArray(pattern) ? pattern : (CREASE_PATTERNS[pattern] ?? []);
    const n = Math.min(MAX_CREASES, table.length);
    for (let i = 0; i < MAX_CREASES; i++) {
      const line = this.creaseLine[i];
      const fold = this.creaseFold[i];
      const gate = this.creaseGate[i];
      if (i >= n) {
        fold.set(0, 0, 1, 1);
        continue;
      }
      const c = table[i];
      const dx = c.dir?.[0] ?? 0;
      const dy = c.dir?.[1] ?? 1;
      const len = Math.hypot(dx, dy) || 1;
      line.set(c.o?.[0] ?? 0, c.o?.[1] ?? 0, dx / len, dy / len);
      fold.set(c.turns ?? 0, c.t0 ?? 0, c.t1 ?? 1, c.hinge ?? 1);
      if (c.gate) {
        const gl = Math.hypot(c.gate[0], c.gate[1]) || 1;
        gate.set(c.gate[0] / gl, c.gate[1] / gl, c.span?.[0] ?? -9, c.span?.[1] ?? 9);
      } else {
        gate.set(0, 0, -9, 9);
      }
    }
    this.uniforms.uCreaseCount.value = n;
    if (!Array.isArray(pattern)) {
      this.pattern = pattern;
      this.uniforms.uMode.value = pattern === FoldPattern.UNROLL ? 1 : 0;
    }
    return this;
  }

  /** The five colours (`#rrggbb` or colours): the sheet, its shaded side, the light coming
   * through it, the ink, the crease. */
  setColors(paper?: string | THREE.Color, shade?: string | THREE.Color, transmit?: string | THREE.Color, ink?: string | THREE.Color, crease?: string | THREE.Color): this {
    const u = this.uniforms;
    putColor(u.uColorPaper.value, paper, DEFAULTS.colorPaper);
    putColor(u.uColorShade.value, shade, DEFAULTS.colorShade);
    putColor(u.uColorTransmit.value, transmit, DEFAULTS.colorTransmit);
    putColor(u.uColorInk.value, ink, DEFAULTS.colorInk);
    putColor(u.uColorCrease.value, crease, DEFAULTS.colorCrease);
    return this;
  }

  /** The cast's frame: call it every frame. The sheets' up is `direction × side`, so with a
   * spell's own side (direction × up) they'd hang under the floor: pass the side mirrored. */
  setBasis(origin: THREE.Vector3, direction: THREE.Vector3, side: THREE.Vector3, length: number): this {
    this.origin.copy(origin);
    this.direction.copy(direction);
    this.side.copy(side);
    this.up.crossVectors(this.direction, this.side).normalize();
    if (this.up.lengthSq() < 0.5) this.up.set(0, 1, 0);
    this.length = Math.max(0.01, length);
    return this;
  }

  /** Rolls the sheets' dice again: where each sits across and along the lane, how high, how big,
   * its bearing, its bob's phase, its tint and its place in the fold's stagger. Call it from
   * `onSpawn` only. */
  roll(seed = rand() * 100): this {
    this.seed = seed;
    this.uniforms.uSeed.value = seed;
    for (let i = 0; i < this.capacity; i++) {
      const o = i * 4;
      this.dice[o] = rand();
      this.dice[o + 1] = rand();
      this.dice[o + 2] = rand();
      this.dice[o + 3] = rand();
      this.diceB[o] = rand();
      this.diceB[o + 1] = rand();
      this.diceB[o + 2] = rand();
      this.diceB[o + 3] = rand();
    }
    this.diceAttr.needsUpdate = true;
    this.diceBAttr.needsUpdate = true;
    return this;
  }

  /** Hides the flock, ready for the next cast. */
  reset(): this {
    this.liveSheets = 0;
    this.geometry.instanceCount = 0;
    this.live = false;
    this.mesh.visible = false;
    return this;
  }

  /** `p` from the caller's block, with the defaults where it says nothing. */
  private resolve(params: Partial<FoldMeshParams>): FoldMeshParams {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const p = this.p as any;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const from = params as any;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const defaults = DEFAULTS as any;
    for (const key in DEFAULTS) {
      const value = from[key];
      p[key] = value === undefined ? defaults[key] : value;
    }
    return this.p;
  }

  /** Gives the shader this frame's settings: a spell's own settings block will do, and anything
   * it leaves out is as `foldMeshParams()`. The first argument is unused (as in the reference):
   * the sheets stand on the shared time and fold on `progress`. */
  update(_now: number, params?: Partial<FoldMeshParams> | null): this {
    const p = this.resolve(params ?? DEFAULTS);
    const u = this.uniforms;

    const count = Math.max(0, Math.min(this.capacity, Math.round(p.count)));
    this.liveSheets = count;
    this.geometry.instanceCount = count;
    this.live = count > 0 && p.opacity > 0 && p.sheetWidth > 0 && p.sheetLength > 0;
    this.mesh.visible = this.shown && this.live;

    u.uOrigin.value.copy(this.origin);
    u.uForward.value.copy(this.direction);
    u.uSide.value.copy(this.side);
    u.uUp.value.copy(this.up);
    u.uLength.value = this.length;

    u.uCount.value = count;
    u.uTravel.value = p.travel;
    u.uSpread.value = p.spread;
    u.uStretch.value = p.stretch;
    u.uLift.value = p.lift;
    u.uLiftJitter.value = p.liftJitter;
    u.uRadius.value = p.radius;
    u.uRadiusJitter.value = p.radiusJitter;
    u.uArc.value = p.arc;
    u.uArcPhase.value = p.arcPhase;

    u.uPitch.value = p.pitch;
    u.uYaw.value = p.yaw;
    u.uYawJitter.value = p.yawJitter;
    u.uRoll.value = p.roll;
    u.uRollJitter.value = p.rollJitter;
    u.uBob.value = p.bob;
    u.uBobRate.value = p.bobRate;
    u.uTumble.value = p.tumble;
    u.uSizeJitter.value = p.sizeJitter;

    u.uSpreadStagger.value = p.foldStagger;
    u.uReveal.value = p.reveal;
    u.uRevealSpread.value = p.revealSpread;

    // The sheet and the fold. The aspect multiplies the across axis.
    u.uSheetSize.value.set(p.sheetWidth * p.aspect, p.sheetLength);
    u.uProgress.value = p.progress;
    u.uFoldGain.value = p.foldGain;
    u.uHinge.value = p.hinge;
    u.uStageEase.value = p.stageEase;
    u.uThickness.value = p.thickness;

    u.uPayout.value = p.payout;
    u.uCore.value = p.core;
    u.uPaper.value = p.paper;
    u.uCurl.value = p.curl;
    u.uSpoolClimb.value = p.spoolClimb;
    u.uSpin.value = p.spin;

    // Shading.
    u.uShaderIntensity.value = settings.global.shaderIntensity;
    u.uAmbient.value = p.ambient;
    u.uWrap.value = p.wrap;
    u.uTransmit.value = p.transmit;
    u.uTransmitPower.value = p.transmitPower;
    u.uSheen.value = p.sheen;
    u.uGloss.value = p.gloss;

    u.uGrain.value = p.grain;
    u.uGrainScale.value = p.grainScale;
    u.uGrainAngle.value = p.grainAngle;
    u.uGrainAniso.value = p.grainAniso;
    u.uFleck.value = p.fleck;
    u.uLaid.value = p.laid;
    u.uLaidPitch.value = p.laidPitch;
    u.uChainPitch.value = p.chainPitch;

    u.uCreaseGlow.value = p.creaseGlow;
    u.uCreaseDark.value = p.creaseDark;
    u.uCreaseSharp.value = p.creaseSharp;

    u.uInk.value = p.ink;
    u.uInkRows.value = p.inkRows;
    u.uInkCols.value = p.inkCols;
    u.uInkFill.value = p.inkFill;
    u.uInkWeight.value = p.inkWeight;
    u.uInkMargin.value = p.inkMargin;
    u.uInkSeed.value = p.inkSeed;
    u.uInkGhost.value = p.inkGhost;

    u.uEdge.value = p.edge;
    u.uTintSpread.value = p.tintSpread;
    u.uOpacity.value = p.opacity;
    u.uWoundShade.value = p.woundShade;
    return this;
  }

  /** Where sheet `index` stands: the shader's placement (not its fold), for hanging a light, a
   * burst or an emitter on a sheet. `p`: the block `update()` is given. */
  sheetPoint(index: number, p: Partial<FoldMeshParams>, out: THREE.Vector3): THREE.Vector3 {
    const i = Math.max(0, Math.min(this.capacity - 1, index | 0)) * 4;
    const d0 = this.dice[i];
    const d1 = this.dice[i + 1];
    const d2 = this.dice[i + 2];
    const b0 = this.diceB[i];
    const count = Math.max(1, Math.min(this.capacity, Math.round(p.count ?? DEFAULTS.count)));
    const layout = this.uniforms.uLayout.value;

    if (layout === FoldLayout.ZONE) {
      const arc = p.arc ?? DEFAULTS.arc;
      const bearing = (p.arcPhase ?? DEFAULTS.arcPhase) + ((index + 0.5) / count) * arc + (b0 - 0.5) * 0.35 * (arc / count);
      const r = (p.radius ?? DEFAULTS.radius) * (1 + (d0 - 0.5) * 2 * (p.radiusJitter ?? DEFAULTS.radiusJitter));
      out.copy(this.origin).addScaledVector(this.side, Math.cos(bearing) * r).addScaledVector(this.direction, Math.sin(bearing) * r);
    } else if (layout === FoldLayout.SINGLE) {
      out.copy(this.origin).addScaledVector(this.direction, (p.travel ?? 0) * this.length);
    } else {
      const along = (p.travel ?? 0) * this.length + (d1 - 0.5) * 2 * (p.stretch ?? DEFAULTS.stretch);
      out.copy(this.origin).addScaledVector(this.direction, along).addScaledVector(this.side, (d0 - 0.5) * 2 * (p.spread ?? DEFAULTS.spread));
    }
    out.addScaledVector(this.up, (p.lift ?? DEFAULTS.lift) + (d2 - 0.5) * 2 * (p.liftJitter ?? DEFAULTS.liftJitter));
    return out;
  }

  /** Where the spool of sheet `index` is (UNROLL only): the roll climbs as the paper pays out, so
   * this is where dust comes off and where a light wants to be. */
  spoolPoint(index: number, p: Partial<FoldMeshParams>, out: THREE.Vector3): THREE.Vector3 {
    this.sheetPoint(index, p, out);
    const length = p.sheetLength ?? DEFAULTS.sheetLength;
    const payout = saturate(p.payout ?? DEFAULTS.payout);
    const climb = saturate(p.spoolClimb ?? DEFAULTS.spoolClimb);
    const kappa = p.curl ?? DEFAULTS.curl;
    const a = payout * length;
    // The shader's arc, with its guard.
    const run = Math.abs(kappa) > 1e-3 ? Math.sin(kappa * a) / kappa : a;
    const axis = this.uniforms.uLayout.value === FoldLayout.ZONE ? this.up : this.direction;
    return out.addScaledVector(axis, run * climb);
  }

  dispose(): void {
    this.geometry.dispose();
    this.material.dispose();
    this.mesh.parent?.remove(this.mesh);
  }
}

/** Every key `update()` takes, with its default and its unit. */
export function foldMeshParams() {
  return {
    // How many.
    count: 12, // live sheets, clamped to capacity

    // The sheet.
    sheetWidth: 0.42, // metres across (the u axis)
    sheetLength: 0.42, // metres along (the v axis)
    aspect: 1, // multiplier on the width. CRANE wants 1.
    sizeJitter: 0.18, // +/- fraction per sheet
    thickness: 0.0008, // metres of paper, per stacked flap

    // The fold: the one slider.
    progress: 1, // 0 flat, 1 folded. Run it backwards to unfold.
    foldGain: 1, // multiplier on every crease angle; >1 overfolds
    hinge: 0.02, // metres: the crease radius. Under one grid cell it kinks.
    stageEase: 1, // 0 linear stage windows, 1 smoothstepped
    foldStagger: 0.35, // fraction of progress spread across the flock

    // UNROLL.
    payout: 0.5, // 0..1 of the sheet off the roll
    core: 0.03, // metres: the spool's core radius
    paper: 0.0006, // metres: paper thickness. Sets how fast the roll grows.
    curl: 0.35, // 1/metres of residual curvature in the paid-out run
    spoolClimb: 1, // 0 spool fixed and the sheet falls, 1 the wall rises
    spin: 0, // radians of phase on the roll

    // The flock.
    travel: 0, // 0..1 of the cast the flock has covered
    spread: 1.2, // metres of lateral scatter (LINE)
    stretch: 1.6, // metres of along-line scatter (LINE)
    lift: 1.2, // metres off the floor
    liftJitter: 0.5, // +/- metres
    radius: 3.5, // metres (ZONE)
    radiusJitter: 0.12, // +/- fraction
    arc: 6.283185307179586, // radians the ZONE ring covers
    arcPhase: 0, // radians

    // Attitude.
    pitch: 0, // radians, nose up
    yaw: 0, // radians
    yawJitter: 0.5, // +/- radians
    roll: 0, // radians of bank
    rollJitter: 0.35, // +/- radians
    bob: 0.09, // metres of vertical breathing
    bobRate: 2.1, // radians/second
    tumble: 0, // radians/second about the sheet's normal

    // Appearing.
    reveal: 1, // 0..1: sheets appear as this passes their dice
    revealSpread: 0.3, // width of that wave

    // Shading.
    ambient: 0.45, // floor under the diffuse term
    wrap: 0.35, // how far light bends around the sheet, 0..1
    transmit: 0.55, // how much light comes through from behind
    transmitPower: 6, // tightness of that lobe
    sheen: 0.25, // grazing specular
    gloss: 24, // specular exponent

    grain: 0.5, // how much fibre shows in the albedo
    grainScale: 55, // fibres per metre
    grainAngle: 0.2, // radians: the machine direction
    grainAniso: 9, // how far the fibres are stretched along it
    fleck: 0.3, // sparse darker specks in the pulp
    laid: 0.16, // the regular ribbing of a laid sheet
    laidPitch: 42, // lines per metre, the fine ones
    chainPitch: 1.6, // lines per metre, the coarse chain lines

    creaseGlow: 0.5, // how much a mountain crease catches
    creaseDark: 0.35, // how much a valley crease holds shadow
    creaseSharp: 1.6, // exponent on the band profile: apparent width

    // The writing.
    ink: 0, // 0 blank paper, 1 fully written
    inkRows: 14, // characters down the sheet
    inkCols: 5, // columns across
    inkFill: 0.8, // fraction of cells that carry a mark
    inkWeight: 0.07, // stroke half-width, cell units
    inkMargin: 0.08, // fraction of the sheet left blank at the edges
    inkSeed: 3.7, // shifts the whole text
    inkGhost: 0.35, // how much the writing shows through the back

    // The sheet as an object.
    edge: 0.02, // deckle: fraction of the sheet the edge thins over
    tintSpread: 0.06, // +/- per-sheet brightness walk
    opacity: 1,
    woundShade: 0.35, // how much darker the paper is on the roll

    // Colour: five pickers, none derived (set with setColors()).
    colorPaper: "#efe7d6",
    colorShade: "#b6a992",
    colorTransmit: "#ffe9bd",
    colorInk: "#241d18",
    colorCrease: "#fffaf0",
  };
}

const DEFAULTS = foldMeshParams();
