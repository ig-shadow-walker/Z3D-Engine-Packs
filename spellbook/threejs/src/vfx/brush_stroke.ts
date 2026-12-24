// A loaded brush (the reference's BrushStroke.js): brush marks with brush dynamics. A pressure
// curve that swells and lifts, ink that pools where the brush slows or turns, an edge that wicks
// into the paper, and a dry tail that comes apart into separate streaks, because every bristle is
// drawn by itself and runs out of ink by itself. One draw call for every stroke and bristle.
//
//   this.brush = new BrushStroke(this, { strokes: 3, bristles: 24 });   // in createShaders
//   this.brush.roll(seed);                                              // in onSpawn
//   this.brush.stroke(0).curve(p0, p1, p2, p3).pressure(0.12, 1, 0.8, 0.02).ink(9).timing(0, 1);
//   this.brush.update(0, params);                                       // every frame
//   this.brush.reset();                                                 // in onDestroy

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { rand } from "../random";
import type { Shape, ShapeOptions } from "../wesl";
import brushWesl from "./brush_stroke.wesl?raw";

/** How the bristles are packed into the ferrule: it decides where the dry streaks appear. */
export const BrushTip = Object.freeze({
  /** A flat brush: bristles in one rank across the width. */
  FLAT: 0,
  /** A round brush: bristles on a golden-angle disc, so streaks split in depth too. */
  ROUND: 1,
  /** A worn brush whose bristles have clumped into three tufts, with gaps between. */
  SPLIT: 2,
});

/** The tips' names, in order. */
export const BRUSH_TIP_NAMES = ["FLAT", "ROUND", "SPLIT"];

/** What makes the brush's shape: a spell (`Ability.shape`). */
export interface ShapeHost {
  shape(options: ShapeOptions): Shape;
}

export interface BrushStrokeOptions {
  /** Marks the brush can hold at once. */
  strokes?: number;
  /** Bristles a mark: how finely the dry tail frays. */
  bristles?: number;
  /** Segments along a spine. */
  samples?: number;
  /** Vertices around the swept ellipse. */
  sides?: number;
  tip?: number;
  depthWrite?: boolean;
  renderOrder?: number;
  name?: string | null;
}

export type BrushStrokeParams = ReturnType<typeof brushStrokeParams>;

const _dir = new THREE.Vector3();
const _side = new THREE.Vector3();
const _mid = new THREE.Vector3();
const _tmp = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

/** One mark of the brush. A spell sets everything on it every frame. */
export class Stroke {
  /** The spine: a cubic Bézier's four control points, in the spell's space. */
  readonly p0 = new THREE.Vector3();
  readonly p1 = new THREE.Vector3();
  readonly p2 = new THREE.Vector3();
  readonly p3 = new THREE.Vector3();
  /** The pressure curve's control points (in ferrule half-widths). */
  pressEntry = 0.15;
  pressSwell = 1;
  pressHold = 0.85;
  pressExit = 0.05;
  /** Where in the brush's `progress` this stroke is written. */
  drawStart = 0;
  drawSpan = 1;
  /** Ink in the ferrule, in metre-pigment: the metres of full-pressure stroke it can lay. */
  load = 9;
  /** Set by `roll()`: shifts this stroke's bristle noise. */
  seed = 0;
  /** Left out entirely when false. */
  active = true;

  constructor(private readonly brush: BrushStroke, readonly index: number) {}

  /** The spine as a cubic. */
  curve(p0: THREE.Vector3, p1: THREE.Vector3, p2: THREE.Vector3, p3: THREE.Vector3): this {
    this.p0.copy(p0);
    this.p1.copy(p1);
    this.p2.copy(p2);
    this.p3.copy(p3);
    return this;
  }

  /** A stroke from `from` to `to`, bowed `bow` metres sideways in the paper's plane and lifted
   * `lift` metres along its normal in the middle: one arc. */
  line(from: THREE.Vector3, to: THREE.Vector3, bow = 0, lift = 0): this {
    const paper = this.brush.paper;
    _dir.copy(to).sub(from);
    const span = _dir.length();
    if (span > 1e-5) _dir.multiplyScalar(1 / span);
    else _dir.set(0, 0, 1);
    _side.copy(_dir).cross(paper);
    if (_side.lengthSq() < 1e-8) _side.copy(_dir).cross(_up);
    if (_side.lengthSq() < 1e-8) _side.set(1, 0, 0);
    _side.normalize();

    this.p0.copy(from);
    this.p3.copy(to);
    _mid.copy(_side).multiplyScalar(bow).addScaledVector(paper, lift);
    this.p1.copy(from).lerp(to, 1 / 3).add(_mid);
    this.p2.copy(from).lerp(to, 2 / 3).add(_mid);
    return this;
  }

  /** The pressure curve: `entry` and `exit` are met exactly, `swell` and `hold` pull at the
   * body. A sumi stroke is about (0.12, 1.0, 0.8, 0.02); seal script (0.75, 0.9, 0.9, 0.7). */
  pressure(entry: number, swell: number, hold: number, exit: number): this {
    this.pressEntry = entry;
    this.pressSwell = swell;
    this.pressHold = hold;
    this.pressExit = exit;
    return this;
  }

  /** Metre-pigment in the ferrule. Less, and the tail frays sooner. */
  ink(load: number): this {
    this.load = load;
    return this;
  }

  /** The window of the brush's `progress` this stroke is written in. */
  timing(start: number, span: number): this {
    this.drawStart = start;
    this.drawSpan = span;
    return this;
  }

  /** How far this stroke has been written, 0 to 1 of its own length. */
  get head(): number {
    const u = this.brush.uniforms.uProgress.value;
    return Math.max(0, Math.min(1, (u - this.drawStart) / Math.max(this.drawSpan, 1e-4)));
  }
}

export class BrushStroke {
  readonly strokes: number;
  readonly bristles: number;
  readonly samples: number;
  readonly sides: number;
  /** Bristles in all: `strokes * bristles`. */
  readonly capacity: number;
  readonly geometry: THREE.InstancedBufferGeometry;
  readonly material: THREE.Material;
  readonly mesh: THREE.Mesh;
  /** The plane the writing lies in, as its normal. */
  readonly paper = new THREE.Vector3(0, 1, 0);
  /** The seed of the last `roll()`. */
  seed = 0;

  private readonly shape: Shape;
  // Per bristle: the spine's control points with the pressure curve in their w (fx0..fx3), the
  // stroke's draw start, draw span, seed and load (fx4), and the bristle's place across and
  // through the ferrule, its load die and its seed (fx5).
  private readonly points: THREE.InstancedBufferAttribute[];
  private readonly strokeAttr: THREE.InstancedBufferAttribute;
  private readonly brushAttr: THREE.InstancedBufferAttribute;
  private readonly handles: Stroke[] = [];
  private liveStrokes: number;
  private liveInstances = 0;
  private tipLayout: number;
  private readonly p = brushStrokeParams();

  constructor(parent: ShapeHost, { strokes = 6, bristles = 14, samples = 40, sides = 6, tip = BrushTip.FLAT, depthWrite = false, renderOrder = 7, name = null }: BrushStrokeOptions = {}) {
    this.strokes = Math.max(1, Math.round(strokes));
    this.bristles = Math.max(1, Math.round(bristles));
    this.samples = Math.max(2, Math.round(samples));
    this.sides = Math.max(3, Math.round(sides));
    this.capacity = this.strokes * this.bristles;

    // The swept strip: x along the spine, y around the ellipse (the indices close the ring).
    const rings = this.samples + 1;
    const vertexCount = rings * this.sides;
    const positions = new Float32Array(vertexCount * 3);
    for (let i = 0; i < rings; i++) {
      const u = i / this.samples;
      for (let j = 0; j < this.sides; j++) {
        const v = (i * this.sides + j) * 3;
        positions[v + 0] = u;
        positions[v + 1] = j / this.sides;
        positions[v + 2] = 0;
      }
    }
    const indices = new Uint16Array(this.samples * this.sides * 6);
    let k = 0;
    for (let i = 0; i < this.samples; i++) {
      for (let j = 0; j < this.sides; j++) {
        const j1 = (j + 1) % this.sides;
        const a = i * this.sides + j;
        const b = i * this.sides + j1;
        const c = (i + 1) * this.sides + j;
        const d = (i + 1) * this.sides + j1;
        indices[k++] = a;
        indices[k++] = c;
        indices[k++] = b;
        indices[k++] = b;
        indices[k++] = c;
        indices[k++] = d;
      }
    }

    const instanced = () => new THREE.InstancedBufferAttribute(new Float32Array(this.capacity * 4), 4).setUsage(THREE.DynamicDrawUsage);
    this.points = [instanced(), instanced(), instanced(), instanced()];
    this.strokeAttr = instanced();
    this.brushAttr = instanced();

    const geometry = new THREE.InstancedBufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    this.points.forEach((attribute, i) => geometry.setAttribute(`fx${i}`, attribute));
    geometry.setAttribute("fx4", this.strokeAttr);
    geometry.setAttribute("fx5", this.brushAttr);
    geometry.setIndex(new THREE.BufferAttribute(indices, 1));
    geometry.instanceCount = 0;
    // Placed by the shader: its own bounds mean nothing.
    geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    this.geometry = geometry;

    this.shape = parent.shape({
      name: name ?? "BrushStroke",
      source: brushWesl,
      geometry,
      blend: "blend",
      readsDepth: true,
      // Both sides: with a depth near zero the ellipse is a flat ribbon.
      doubleSided: true,
      depthWrite,
      uniforms: {
        uPaper: new THREE.Vector3(0, 1, 0),

        uWidth: 0.34, uDepth: 0.035, uFerruleDepth: 0, uBristles: this.bristles, uBristleWidth: 1.7, uSplay: 0.18, uWobble: 0.012, uFibreScale: 2.4,

        uFlowLength: 0.65, uFlowDwell: 0.35, uSpeedRef: 12, uEdgeStarve: 0.55, uLoadJitter: 0.35, uDryBand: 2.6, uDryThin: 0.55, uSkipScale: 3.4, uSkipSoft: 0.12, uSkipContrast: 1.8,

        uPoolSwell: 0.45, uPoolCurve: 0.35, uPigment: 1,

        uProgress: 1, uHeadTaper: 0.05, uWetLength: 0.9,

        uBleed: 0.22, uFibreEdge: 0.16, uDryPigment: 0.7, uWetGain: 0.3, uOpacity: 1, uFade: 1, uLit: 0.35, uBackLit: 0.72, uCeiling: 0.62, uSoftFade: 0.12,

        uColorA: new THREE.Color("#b6a893"), uColorB: new THREE.Color("#544a41"), uColorC: new THREE.Color("#1b1815"), uColorD: new THREE.Color("#070605"),
        uTint: 0.04, uTintDensity: 0.82, uTintJitter: 0.08,
      },
    });
    this.material = this.shape.material;
    this.mesh = this.shape.mesh;
    this.mesh.renderOrder = renderOrder;
    this.mesh.visible = false;

    for (let i = 0; i < this.strokes; i++) this.handles.push(new Stroke(this, i));
    this.liveStrokes = this.strokes;
    this.tipLayout = tip;

    this.roll(0);
    this.retip(tip);
  }

  get object3D(): THREE.Mesh {
    return this.mesh;
  }

  get uniforms(): Shape["u"] {
    return this.shape.u;
  }

  /** One, however many strokes and bristles. */
  get drawCalls(): number {
    return 1;
  }

  /** Bristles drawn on the last update (for `Ability.instanceCount`). */
  get count(): number {
    return this.liveInstances;
  }

  /** Strokes the spell is using now. */
  get strokeCount(): number {
    return this.liveStrokes;
  }

  get tip(): number {
    return this.tipLayout;
  }

  /** How many of the strokes are written this cast (at most `strokes`). */
  setStrokeCount(n: number): this {
    this.liveStrokes = Math.max(0, Math.min(this.strokes, Math.round(n)));
    return this;
  }

  /** Stroke `i`. Out of range gives the last one. */
  stroke(i: number): Stroke {
    return this.handles[Math.max(0, Math.min(this.strokes - 1, i | 0))];
  }

  /** The plane the writing lies in, as its normal: up for a stroke on the floor, the way it
   * faces for writing that hangs in the air. */
  setPaper(normal: THREE.Vector3): this {
    this.paper.copy(normal);
    if (this.paper.lengthSq() < 1e-8) this.paper.set(0, 1, 0);
    this.paper.normalize();
    this.uniforms.uPaper.value.copy(this.paper);
    return this;
  }

  /** The four colours: wicked edge, body, full ink, pooled (`#rrggbb` or colours). */
  setColors(a: string | THREE.Color, b: string | THREE.Color, c: string | THREE.Color, d?: string | THREE.Color | null): this {
    const u = this.uniforms;
    u.uColorA.value.copy(typeof a === "string" ? getColor(a) : a);
    u.uColorB.value.copy(typeof b === "string" ? getColor(b) : b);
    u.uColorC.value.copy(typeof c === "string" ? getColor(c) : c);
    const pool = d ?? c;
    u.uColorD.value.copy(typeof pool === "string" ? getColor(pool) : pool);
    return this;
  }

  /** Rolls the bristles' dice again (how much ink each starts with next to its neighbours, and
   * where its contact noise sits). Call it from `onSpawn` only. */
  roll(seed = rand() * 100): this {
    this.seed = seed;
    const brush = this.brushAttr.array;
    for (let i = 0; i < this.capacity; i++) {
      brush[i * 4 + 2] = rand();
      brush[i * 4 + 3] = rand();
    }
    this.brushAttr.needsUpdate = true;
    // From the seed, so the same seed writes the same strokes.
    for (let s = 0; s < this.strokes; s++) this.handles[s].seed = ((seed * 0.6180339887 + s * 0.7548776662) % 1) * 100;
    return this;
  }

  /** Lays the bristles out in the ferrule. */
  retip(tip: number): this {
    this.tipLayout = tip;
    const brush = this.brushAttr.array;
    const n = this.bristles;
    for (let b = 0; b < n; b++) {
      let across;
      let through = 0;
      if (tip === BrushTip.ROUND) {
        // Vogel's spiral: fills a disc with no clumps and no preferred axis.
        const r = Math.sqrt((b + 0.5) / n);
        const a = b * 2.399963229728653;
        across = r * Math.cos(a);
        through = r * Math.sin(a);
      } else if (tip === BrushTip.SPLIT) {
        const tufts = 3;
        const per = Math.max(1, Math.ceil(n / tufts));
        const tuft = Math.min(tufts - 1, Math.floor(b / per));
        const within = per > 1 ? ((b % per) / (per - 1) - 0.5) * 2 : 0;
        // Much narrower than a tuft's share of the ferrule: the paper between the tufts is
        // what makes a split brush.
        across = ((tuft + 0.5) / tufts - 0.5) * 2 + within * (0.42 / tufts);
      } else {
        across = n > 1 ? ((b + 0.5) / n - 0.5) * 2 : 0;
      }
      for (let s = 0; s < this.strokes; s++) {
        const i = s * n + b;
        brush[i * 4 + 0] = across;
        brush[i * 4 + 1] = through;
      }
    }
    this.brushAttr.needsUpdate = true;
    return this;
  }

  /** Hides the brush, ready for the next cast. */
  reset(): this {
    this.liveInstances = 0;
    this.liveStrokes = this.strokes;
    this.geometry.instanceCount = 0;
    this.mesh.visible = false;
    for (let s = 0; s < this.strokes; s++) {
      const stroke = this.handles[s];
      stroke.active = true;
      stroke.p0.set(0, 0, 0);
      stroke.p1.set(0, 0, 0);
      stroke.p2.set(0, 0, 0);
      stroke.p3.set(0, 0, 0);
      stroke.timing(0, 1);
    }
    return this;
  }

  /** `p` from the caller's block, with the defaults where it says nothing. */
  private resolve(params: Partial<BrushStrokeParams>): BrushStrokeParams {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const p = this.p as any;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const from = params as any;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const defaults = DEFAULT_PARAMS as any;
    for (const key in DEFAULT_PARAMS) {
      const value = from[key];
      p[key] = value === undefined ? defaults[key] : value;
    }
    return this.p;
  }

  /** Gives the shader this frame's settings and strokes. The first argument is unused (as in
   * the reference): the only thing that moves a mark is `progress`. */
  update(_now: number, params?: Partial<BrushStrokeParams> | null): void {
    const p = this.resolve(params ?? DEFAULT_PARAMS);
    const u = this.uniforms;

    // Every bristle of every stroke in use. A stroke that isn't active keeps its place (its
    // bristles' dice live there) with its draw window pushed past the end of the clock.
    const n = this.bristles;
    const [a0, a1, a2, a3] = this.points.map((attribute) => attribute.array);
    const st = this.strokeAttr.array;
    let live = 0;
    for (let s = 0; s < this.liveStrokes; s++) {
      const stroke = this.handles[s];
      const base = s * n;
      const parked = !stroke.active;
      for (let b = 0; b < n; b++) {
        const v4 = (base + b) * 4;
        a0[v4 + 0] = stroke.p0.x;
        a0[v4 + 1] = stroke.p0.y;
        a0[v4 + 2] = stroke.p0.z;
        a0[v4 + 3] = stroke.pressEntry;
        a1[v4 + 0] = stroke.p1.x;
        a1[v4 + 1] = stroke.p1.y;
        a1[v4 + 2] = stroke.p1.z;
        a1[v4 + 3] = stroke.pressSwell;
        a2[v4 + 0] = stroke.p2.x;
        a2[v4 + 1] = stroke.p2.y;
        a2[v4 + 2] = stroke.p2.z;
        a2[v4 + 3] = stroke.pressHold;
        a3[v4 + 0] = stroke.p3.x;
        a3[v4 + 1] = stroke.p3.y;
        a3[v4 + 2] = stroke.p3.z;
        a3[v4 + 3] = stroke.pressExit;
        st[v4 + 0] = parked ? 1e4 : stroke.drawStart;
        st[v4 + 1] = Math.max(stroke.drawSpan, 1e-4);
        st[v4 + 2] = stroke.seed;
        st[v4 + 3] = stroke.load * p.inkLoad;
      }
      if (!parked) live = base + n;
    }
    for (const attribute of this.points) attribute.needsUpdate = true;
    this.strokeAttr.needsUpdate = true;

    this.liveInstances = live;
    this.geometry.instanceCount = live;
    this.mesh.visible = live > 0 && p.opacity > 0 && p.fade > 0 && p.width > 0;

    // The brush.
    u.uWidth.value = p.width;
    u.uDepth.value = p.depth;
    u.uFerruleDepth.value = p.ferruleDepth;
    u.uBristles.value = this.bristles;
    u.uBristleWidth.value = p.bristleWidth;
    u.uSplay.value = p.splay;
    u.uWobble.value = p.wobble;
    u.uFibreScale.value = p.fibreScale;

    // Ink.
    u.uFlowLength.value = p.flowLength;
    u.uFlowDwell.value = p.flowDwell;
    u.uSpeedRef.value = p.speedRef;
    u.uEdgeStarve.value = p.edgeStarve;
    u.uLoadJitter.value = p.loadJitter;
    u.uDryBand.value = p.dryBand;
    u.uDryThin.value = p.dryThin;
    u.uSkipScale.value = p.skipScale;
    u.uSkipSoft.value = p.skipSoft;
    u.uSkipContrast.value = p.skipContrast;

    // Pooling.
    u.uPoolSwell.value = p.poolSwell;
    u.uPoolCurve.value = p.poolCurve;
    u.uPigment.value = p.pigment;

    // The beat.
    u.uProgress.value = p.progress;
    u.uHeadTaper.value = p.headTaper;
    u.uWetLength.value = p.wetLength;

    // The mark.
    u.uBleed.value = p.bleed;
    u.uFibreEdge.value = p.fibreEdge;
    u.uDryPigment.value = p.dryPigment;
    u.uWetGain.value = p.wetGain;
    u.uOpacity.value = p.opacity;
    u.uFade.value = p.fade;
    u.uLit.value = p.lit;
    u.uBackLit.value = p.backLit;
    u.uCeiling.value = p.ceiling;
    u.uSoftFade.value = p.softFade;
    u.uTint.value = p.tint;
    u.uTintDensity.value = p.tintDensity;
    u.uTintJitter.value = p.tintJitter;

    this.setColors(p.colorWash, p.colorBody, p.colorInk, p.colorPool);
    if (p.paper) this.setPaper(p.paper);
  }

  // The same cubic the shader draws, for hanging a light or an emitter on the brush.

  /** The spine of stroke `i` at `t`. */
  pointAt(i: number, t: number, out: THREE.Vector3): THREE.Vector3 {
    const s = this.stroke(i);
    const m = 1 - t;
    out.set(0, 0, 0);
    out.addScaledVector(s.p0, m * m * m);
    out.addScaledVector(s.p1, 3 * m * m * t);
    out.addScaledVector(s.p2, 3 * m * t * t);
    out.addScaledVector(s.p3, t * t * t);
    return out;
  }

  /** The unit tangent of stroke `i` at `t` (+z if it has none). */
  tangentAt(i: number, t: number, out: THREE.Vector3): THREE.Vector3 {
    const s = this.stroke(i);
    const m = 1 - t;
    out.set(0, 0, 0);
    _tmp.copy(s.p1).sub(s.p0);
    out.addScaledVector(_tmp, 3 * m * m);
    _tmp.copy(s.p2).sub(s.p1);
    out.addScaledVector(_tmp, 6 * m * t);
    _tmp.copy(s.p3).sub(s.p2);
    out.addScaledVector(_tmp, 3 * t * t);
    if (out.lengthSq() < 1e-10) out.set(0, 0, 1);
    return out.normalize();
  }

  /** How far stroke `i` has been written, 0 to 1 of its own length. */
  headOf(i: number): number {
    return this.stroke(i).head;
  }

  /** Where the brush is now on stroke `i`. */
  tipPoint(i: number, out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(i, this.headOf(i), out);
  }

  /** The pressure curve of stroke `i` at `t`. */
  pressureOf(i: number, t: number): number {
    const s = this.stroke(i);
    const m = 1 - t;
    return m * m * m * s.pressEntry + 3 * m * m * t * s.pressSwell + 3 * m * t * t * s.pressHold + t * t * t * s.pressExit;
  }

  /** The half-width of stroke `i`'s mark at `t`, in metres. */
  widthAt(i: number, t: number): number {
    return Math.max(0, this.pressureOf(i, t)) * this.p.width;
  }

  dispose(): void {
    this.geometry.dispose();
    this.material.dispose();
    this.mesh.parent?.remove(this.mesh);
  }
}

/** Every key `update()` takes, with its default and its unit. `inkLoad` multiplies each
 * stroke's own load: the load is a stroke's, how wet the cast is one number. */
export function brushStrokeParams() {
  return {
    // The brush.
    width: 0.34, // metres, ferrule half-width at pressure 1
    depth: 0.035, // metres, half-thickness through the paper's normal
    ferruleDepth: 0, // metres the bristles spread through that normal (ROUND tips)
    bristleWidth: 1.7, // >1 overlaps into a solid stroke, <1 separates
    splay: 0.18, // fraction the bristles fan out at full pressure
    wobble: 0.012, // metres of per-bristle lateral wander
    fibreScale: 2.4, // features per metre of that wander
    paper: null as THREE.Vector3 | null, // the paper's normal; setPaper() otherwise

    // Ink.
    inkLoad: 1, // multiplier on every stroke's own metre-pigment load
    flowLength: 0.65, // pigment laid per metre of travel, at pressure 1
    flowDwell: 0.35, // extra pigment laid per metre when the brush dwells
    speedRef: 12, // metres per unit t at which the brush is "at speed"
    edgeStarve: 0.55, // load multiplier at the edge of the ferrule
    loadJitter: 0.35, // +/- fraction of load, per bristle
    dryBand: 2.6, // metre-pigment over which a bristle goes wet -> dry
    dryThin: 0.55, // width multiplier when a bristle is fully dry
    skipScale: 3.4, // features per metre of the contact noise
    skipSoft: 0.12, // softness of the contact threshold
    skipContrast: 1.8, // pushes the value noise off its central pile

    // Pooling.
    poolSwell: 0.45, // fraction the stroke widens per unit of extra pigment
    poolCurve: 0.35, // extra pigment per 1/metre of spine curvature
    pigment: 1, // overall density multiplier

    // The beat.
    progress: 1, // 0..1 across the whole set of strokes
    headTaper: 0.05, // fraction of the drawn length the moving head tapers over
    wetLength: 0.9, // metres behind the head that still read wet

    // The mark.
    bleed: 0.22, // fraction of the bristle half-width the edge wicks over
    fibreEdge: 0.16, // capillary roughness of that edge
    dryPigment: 0.7, // density multiplier where a bristle is dry
    wetGain: 0.3, // extra density in the wet band behind the head
    opacity: 1,
    fade: 1, // the spell's own fade, 0..1
    lit: 0.35, // 0 flat pigment, 1 wrapped diffuse
    backLit: 0.72, // the floor of that wrap
    ceiling: 0.62, // max linear luminance
    softFade: 0.12, // metres of depth feather against solid geometry
    tint: 0.04, // where in the gradient a zero-density mark sits
    tintDensity: 0.82, // how far density walks it
    tintJitter: 0.08, // +/- per bristle

    // Four colours, none derived from another.
    colorWash: "#b6a893" as string | THREE.Color, // the palest wicked edge
    colorBody: "#544a41" as string | THREE.Color,
    colorInk: "#1b1815" as string | THREE.Color,
    colorPool: "#070605" as string | THREE.Color,
  };
}

const DEFAULT_PARAMS = brushStrokeParams();
