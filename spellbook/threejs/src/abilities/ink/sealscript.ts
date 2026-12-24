// Seal Script: a column of characters written top to bottom in the air over a wash of ink.
//
// Ten seal-script skeletons are unitless cubics in an em box; every control point becomes metres
// each frame, and every stroke is written in turn with an entry, a body and an exit. The strokes
// are solid (a round brush swept along each spine), each character is barrelled towards the
// reader and turned a little further than the one above it, so the column is an object hanging
// in the world rather than a pane facing the camera.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { BrushStroke, BrushTip, brushStrokeParams } from "../../vfx/brush_stroke";
import { InkDiffusion, InkMode, inkDiffusionParams } from "../../vfx/ink_diffusion";

/** One stroke: a cubic's four control points in the em box (-0.5..0.5 on both axes), then a
 * weight on the pressure curve. */
type Glyph = readonly (readonly number[])[];

/** Ten seal-script characters, strokes in the order they're written. */
const GLYPHS: readonly Glyph[] = [
  // 日 sun: the two verticals bow outward at the waist.
  [
    [-0.26, 0.44, -0.29, 0.26, -0.29, -0.26, -0.26, -0.44, 1.0],
    [-0.26, 0.44, -0.09, 0.475, 0.09, 0.475, 0.26, 0.44, 0.92],
    [0.26, 0.44, 0.29, 0.26, 0.29, -0.26, 0.26, -0.44, 1.0],
    [-0.27, 0.01, -0.09, 0.035, 0.09, 0.035, 0.27, 0.01, 0.84],
    [-0.26, -0.44, -0.09, -0.475, 0.09, -0.475, 0.26, -0.44, 0.92],
  ],
  // 月 moon: tall, and the left wall falls further.
  [
    [-0.2, 0.46, -0.25, 0.2, -0.25, -0.2, -0.19, -0.5, 1.0],
    [-0.2, 0.46, -0.06, 0.49, 0.08, 0.49, 0.22, 0.45, 0.9],
    [0.22, 0.45, 0.27, 0.2, 0.27, -0.16, 0.22, -0.44, 1.0],
    [-0.23, 0.12, -0.08, 0.15, 0.09, 0.15, 0.25, 0.12, 0.8],
    [-0.24, -0.18, -0.08, -0.15, 0.09, -0.15, 0.25, -0.18, 0.8],
  ],
  // 山 mountain: the base is written last.
  [
    [0.0, 0.46, 0.005, 0.2, -0.005, -0.1, 0.0, -0.4, 1.0],
    [-0.3, 0.18, -0.325, 0.03, -0.325, -0.2, -0.3, -0.4, 0.9],
    [0.3, 0.18, 0.325, 0.03, 0.325, -0.2, 0.3, -0.4, 0.9],
    [-0.36, -0.4, -0.12, -0.445, 0.12, -0.445, 0.36, -0.4, 1.0],
  ],
  // 川 river: three strokes.
  [
    [-0.28, 0.44, -0.33, 0.18, -0.31, -0.18, -0.26, -0.44, 0.95],
    [0.0, 0.42, -0.025, 0.14, 0.005, -0.16, 0.025, -0.44, 0.95],
    [0.28, 0.44, 0.33, 0.18, 0.31, -0.18, 0.26, -0.44, 0.95],
  ],
  // 王 king: three bars of different widths through one stem.
  [
    [-0.3, 0.44, -0.1, 0.465, 0.1, 0.465, 0.3, 0.44, 0.9],
    [-0.22, 0.02, -0.07, 0.04, 0.07, 0.04, 0.22, 0.02, 0.8],
    [0.0, 0.46, 0.008, 0.16, -0.008, -0.14, 0.0, -0.44, 1.0],
    [-0.35, -0.44, -0.11, -0.468, 0.11, -0.468, 0.35, -0.44, 0.95],
  ],
  // 中 centre: the through-stroke overruns the box at both ends and is written last.
  [
    [-0.24, 0.3, -0.27, 0.18, -0.27, -0.04, -0.24, -0.17, 0.9],
    [-0.24, 0.3, -0.08, 0.335, 0.08, 0.335, 0.24, 0.3, 0.85],
    [0.24, 0.3, 0.27, 0.18, 0.27, -0.04, 0.24, -0.17, 0.9],
    [-0.24, -0.17, -0.08, -0.2, 0.08, -0.2, 0.24, -0.17, 0.85],
    [0.0, 0.5, 0.008, 0.18, -0.008, -0.16, 0.0, -0.5, 1.05],
  ],
  // 木 tree: two splayed legs leave the stem.
  [
    [-0.34, 0.2, -0.11, 0.235, 0.11, 0.235, 0.34, 0.2, 0.9],
    [0.0, 0.46, 0.006, 0.18, -0.006, -0.12, 0.0, -0.46, 1.0],
    [-0.02, 0.13, -0.11, 0.02, -0.21, -0.18, -0.32, -0.42, 0.78],
    [0.02, 0.13, 0.11, 0.02, 0.21, -0.18, 0.32, -0.42, 0.78],
  ],
  // 水 water: five strokes, all curved.
  [
    [0.0, 0.46, 0.01, 0.16, -0.01, -0.14, 0.0, -0.46, 1.0],
    [-0.03, 0.22, -0.16, 0.1, -0.25, -0.08, -0.28, -0.34, 0.78],
    [0.03, 0.22, 0.16, 0.1, 0.25, -0.08, 0.28, -0.34, 0.78],
    [-0.29, 0.3, -0.37, 0.16, -0.39, 0.0, -0.33, -0.13, 0.68],
    [0.29, 0.3, 0.37, 0.16, 0.39, 0.0, 0.33, -0.13, 0.68],
  ],
  // 石 stone: six strokes, the widest silhouette.
  [
    [-0.38, 0.32, -0.2, 0.42, 0.06, 0.46, 0.36, 0.45, 0.9],
    [-0.08, 0.44, -0.2, 0.24, -0.32, 0.02, -0.4, -0.34, 0.9],
    [-0.06, 0.0, -0.075, -0.14, -0.075, -0.3, -0.06, -0.44, 0.88],
    [-0.06, 0.0, 0.06, 0.03, 0.19, 0.03, 0.31, 0.0, 0.84],
    [0.31, 0.0, 0.325, -0.14, 0.325, -0.3, 0.31, -0.44, 0.88],
    [-0.06, -0.44, 0.06, -0.472, 0.19, -0.472, 0.31, -0.44, 0.84],
  ],
  // 田 field: the box, then the cross inside it.
  [
    [-0.28, 0.42, -0.31, 0.2, -0.31, -0.2, -0.28, -0.42, 1.0],
    [-0.28, 0.42, -0.09, 0.455, 0.09, 0.455, 0.28, 0.42, 0.9],
    [0.28, 0.42, 0.31, 0.2, 0.31, -0.2, 0.28, -0.42, 1.0],
    [0.0, 0.42, 0.008, 0.14, -0.008, -0.14, 0.0, -0.42, 0.85],
    [-0.3, 0.0, -0.1, 0.025, 0.1, 0.025, 0.3, 0.0, 0.85],
    [-0.28, -0.42, -0.09, -0.455, 0.09, -0.455, 0.28, -0.42, 0.9],
  ],
];

/** Characters the column can hold. */
const MAX_CHARS = 6;
/** Stroke slots: six for each character, as 石 and 田 have six. */
const MAX_STROKES = MAX_CHARS * 6;
/** Bristles a stroke. */
const BRISTLES = 10;
/** Samples down one spine: a character stroke turns once. */
const SAMPLES = 20;

const _brush = brushStrokeParams();
const _wash = inkDiffusionParams();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _anchor = new THREE.Vector3();
const _right = new THREE.Vector3();
const _normal = new THREE.Vector3();
const _charRight = new THREE.Vector3();
const _charNormal = new THREE.Vector3();
const _charCentre = new THREE.Vector3();
const _p0 = new THREE.Vector3();
const _p1 = new THREE.Vector3();
const _p2 = new THREE.Vector3();
const _p3 = new THREE.Vector3();

export default class Sealscript extends Ability {
  private brush!: BrushStroke;
  private wash!: InkDiffusion;
  private motes!: ParticleSystem;
  private drips!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private dripEmitter!: RateEmitter;
  /** The one thing a cast keeps: the characters, their drift and the bristles' dice come from it. */
  private seed = 0;
  /** Strokes laid out this frame. */
  private strokeTotal = 0;
  /** The last stroke has landed. */
  private finished = false;

  createShaders(): void {
    // Thirty-six stroke slots in one draw. A round brush: the bristles sit on a disc, so the
    // mark has grain through its depth as well as across it.
    this.brush = new BrushStroke(this, { strokes: MAX_STROKES, bristles: BRISTLES, samples: SAMPLES, sides: 6, tip: BrushTip.ROUND, renderOrder: 8, name: "SealScript" });

    // The wash the column is written over: a flat pool with a line at its rim.
    this.wash = new InkDiffusion(this.group, { mode: InkMode.WASH, sources: 4, satellites: 1, renderOrder: 5, name: "SealWash" });
    this.shapes.push(this.wash.shape);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Pigment lifting off the wet strokes. Not added light: ink isn't one.
    this.motes = particles.get("sealscript.motes", { capacity: 800, shape: ParticleShape.SOFT, additive: false, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 2.1;
    this.motes.uniforms.uEndSize.value = 1.4;
    this.motes.uniforms.uSizeIn.value = 0.1;
    this.motes.uniforms.uFadeIn.value = 0.14;
    this.motes.uniforms.uFadeOut.value = 0.42;

    // Ink run off the bottom of a stroke, falling into the wash.
    this.drips = particles.get("sealscript.drips", { capacity: 400, shape: ParticleShape.SOFT, additive: false, softFade: 0.2 });
    this.drips.uniforms.uDrag.value = 0.35;
    this.drips.uniforms.uEndSize.value = 0.5;
    this.drips.uniforms.uSizeIn.value = 0.04;
    this.drips.uniforms.uFadeIn.value = 0.03;
    this.drips.uniforms.uFadeOut.value = 0.65;

    this.moteEmitter = new RateEmitter();
    this.dripEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.brush.count;
  }

  /** A beat's length in seconds under the global lifetime setting. */
  private span(seconds: number): number {
    return Math.max(0.01, seconds * settings.global.lifetime);
  }

  /** The lead, the writing and the hold. */
  get impactDuration(): number {
    const c = settings.sealscript;
    return this.span(c.leadTime) + this.span(c.writeTime) + this.span(c.holdTime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.sealscript.fadeTime);
  }

  /** Ink doesn't gutter: a slow breath. */
  lightShimmer(): number {
    return 0.93 + 0.07 * Math.sin(this.age * 1.9);
  }

  private charCount(): number {
    return Math.max(1, Math.min(MAX_CHARS, Math.round(settings.sealscript.chars)));
  }

  /** The glyph in slot `k`, from the seed. */
  private glyphOf(k: number): Glyph {
    return GLYPHS[Math.floor(hash11(this.seed * 3.7 + k * 17.31) * GLYPHS.length) % GLYPHS.length];
  }

  /** Where the writing stands: the far end of the aimed line, on the floor. */
  private anchorPoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** How much of the whole column has been written, 0 to 1. */
  private progress(): number {
    const c = settings.sealscript;
    return saturate((this.age - this.span(c.leadTime)) / this.span(c.writeTime));
  }

  /** Lays every stroke of every character out in drawing order. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private layout(c: any): void {
    const chars = this.charCount();
    const em = Math.max(0.02, c.emSize);
    const pitch = em * c.charPitch;

    // The paper faces back at the caster, fixed in the world; the caster's right is the
    // characters' +x, so the writing isn't mirrored.
    this.anchorPoint(_anchor);
    _normal.copy(this.direction).multiplyScalar(-1);
    _right.copy(this.side);

    // The timeline, in stroke units: one a stroke, `charPause` between characters.
    let total = 0;
    for (let k = 0; k < chars; k++) total += this.glyphOf(k).length;
    total += Math.max(0, chars - 1) * Math.max(0, c.charPause);
    const invTotal = 1 / Math.max(total, 1e-4);
    const span = (1 + Math.max(0, c.strokeOverlap)) * invTotal;

    let slot = 0;
    let units = 0;
    for (let k = 0; k < chars; k++) {
      const glyph = this.glyphOf(k);

      // Each character turned about world up, symmetrically about the column's middle.
      const twist = c.charTwist * (k - (chars - 1) * 0.5);
      const ct = Math.cos(twist);
      const st = Math.sin(twist);
      _charRight.set(_right.x * ct + _right.z * st, 0, -_right.x * st + _right.z * ct);
      _charNormal.set(_normal.x * ct + _normal.z * st, 0, -_normal.x * st + _normal.z * ct);

      // Character 0 is written first, at the top; heights are measured up from `baseHeight`.
      const drift = (hash11(this.seed * 1.13 + k * 5.77) - 0.5) * 2 * c.columnDrift;
      _charCentre
        .copy(_anchor)
        .addScaledVector(_charRight, drift)
        .setY(c.baseHeight + (chars - 1 - k) * pitch);

      // The brush is drier at the bottom of the column than at the top.
      const load = c.strokeInk * (1 - saturate(c.inkFalloff) * (chars > 1 ? k / (chars - 1) : 0));

      for (let s = 0; s < glyph.length && slot < MAX_STROKES; s++) {
        const g = glyph[s];
        const stroke = this.brush.stroke(slot);
        this.place(g, 0, 1, em, c, _p0);
        this.place(g, 2, 3, em, c, _p1);
        this.place(g, 4, 5, em, c, _p2);
        this.place(g, 6, 7, em, c, _p3);
        stroke.curve(_p0, _p1, _p2, _p3);
        // Even weight: the four pressure points come off the settings, the glyph only scales them.
        const w = g[8];
        stroke.pressure(c.pressEntry * w, c.pressSwell * w, c.pressHold * w, c.pressExit * w);
        stroke.ink(load);
        stroke.timing(units * invTotal, span);
        stroke.active = true;
        units += 1;
        slot += 1;
      }
      units += Math.max(0, c.charPause);
    }

    this.strokeTotal = slot;
    this.brush.setStrokeCount(slot);
  }

  /** One em-box control point into the world, in the current character's frame. The bow is a
   * function of the point's own x: the middle of the box comes towards the reader and the edges
   * fall away. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private place(g: readonly number[], ix: number, iy: number, em: number, c: any, out: THREE.Vector3): THREE.Vector3 {
    const x = g[ix];
    const y = g[iy];
    const bow = c.columnBow * (1 - 4 * x * x);
    out.copy(_charCentre);
    out.addScaledVector(_charRight, x * em);
    out.y += y * em;
    out.addScaledVector(_charNormal, bow);
    return out;
  }

  /** The stroke the brush is on now, or -1 before it starts. */
  private activeStroke(): number {
    const u = this.progress();
    if (u <= 0 || this.strokeTotal <= 0) return -1;
    let best = -1;
    for (let i = 0; i < this.strokeTotal; i++) {
      if (this.brush.headOf(i) > 0.001) best = i;
    }
    return best;
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.dripEmitter.reset();
    this.finished = false;

    this.seed = rand() * 100;
    this.brush.roll(this.seed);
    this.wash.reset();
    this.wash.roll(this.seed);
    this.wash.setVisible(true);

    this.sync(1);
  }

  /** The settings into the brush, the wash and the two particle systems. `fade`: 1 while the
   * column stands, to 0 as it goes. */
  private sync(fade: number): void {
    const c = settings.sealscript;
    const g = settings.global;

    this.layout(c);

    const b = _brush;
    b.paper = _dir.copy(this.direction).multiplyScalar(-1);
    b.width = c.strokeWidth;
    b.depth = c.depth;
    b.ferruleDepth = c.ferruleDepth;
    b.bristleWidth = c.bristleWidth;
    b.splay = c.splay;
    b.wobble = c.wobble;
    b.fibreScale = c.fibreScale;

    b.inkLoad = c.inkLoad;
    b.flowLength = c.flowLength;
    b.flowDwell = c.flowDwell;
    b.speedRef = c.speedRef;
    b.edgeStarve = c.edgeStarve;
    b.loadJitter = c.loadJitter;
    b.dryBand = c.dryBand;
    b.dryThin = c.dryThin;
    b.skipScale = c.skipScale;
    b.skipSoft = c.skipSoft;
    b.skipContrast = c.skipContrast;

    b.poolSwell = c.poolSwell;
    b.poolCurve = c.poolCurve;
    b.pigment = c.pigment;

    b.progress = this.progress();
    b.headTaper = c.headTaper;
    b.wetLength = c.wetLength;

    b.bleed = c.bleed;
    b.fibreEdge = c.fibreEdge;
    b.dryPigment = c.dryPigment;
    b.wetGain = c.wetGain;
    b.opacity = c.opacity * g.opacity;
    b.fade = fade;
    b.lit = c.lit;
    b.backLit = c.backLit;
    b.ceiling = c.ceiling;
    b.softFade = c.softFade;
    b.tint = c.tint;
    b.tintDensity = c.tintDensity;
    b.tintJitter = c.tintJitter;

    b.colorWash = c.colorWash;
    b.colorBody = c.colorBody;
    b.colorInk = c.colorInk;
    b.colorPool = c.colorPool;

    this.brush.update(0, b);

    // The wash the column stands on.
    this.anchorPoint(_centre);
    this.wash.setPlacement(_centre, this.direction);

    const w = _wash;
    w.radius = Math.max(0.2, c.zoneRadius);
    w.height = c.washHeight;
    w.spread = c.washSpread;
    w.spreadPower = c.washPower;
    w.edge = c.washEdge;
    w.clipSoft = c.washClip;
    w.sources = c.washSources;
    w.sourceScatter = c.washScatter;
    w.sourceDelay = c.washDelay;
    w.core = c.washCore;
    w.falloff = c.washFalloff;
    w.film = c.washFilm;
    w.granulation = c.washGranulation;
    w.granScale = c.washGranScale;
    w.ring = c.washRing;
    w.ringWidth = c.washRingWidth;
    w.dryTime = c.washDryTime;
    w.wetDarken = c.washWetDarken;
    w.gloss = c.washGloss;
    w.glossPower = c.washGlossPower;
    w.meniscus = c.washMeniscus;
    w.opacity = c.washOpacity * g.opacity;
    w.fade = fade;
    w.ceiling = c.washCeiling;
    w.softFade = c.washSoftFade;
    w.tint = c.washTint;
    w.tintDensity = c.washTintDensity;
    w.colorWash = c.colorFilmA;
    w.colorBody = c.colorFilmB;
    w.colorDeep = c.colorFilmC;
    w.colorPool = c.colorFilmD;
    w.colorRing = c.colorFilmRing;
    w.colorWet = c.colorFilmWet;
    w.colorGloss = c.colorFilmGloss;
    this.wash.update(this.age, w);

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = c.moteOpacity * g.opacity;
    // Not times the global glow: ink doesn't glow.
    this.motes.uniforms.uGlow.value = c.moteGlow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.drips.setGradient(getColor(c.colorDripA), getColor(c.colorDripB), getColor(c.colorDripC), getColor(c.colorDripD));
    this.drips.uniforms.uGravity.value.set(0, c.dripGravity, 0);
    this.drips.uniforms.uSizeScale.value = c.dripSize * g.particleSize * 7;
    this.drips.uniforms.uLifeScale.value = c.dripLifetime * 0.5 * g.particleLifetime;
    this.drips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.drips.uniforms.uOpacity.value = c.dripOpacity * g.opacity;
    this.drips.uniforms.uGlow.value = 0.2;
  }

  /** Motes off the brush, and drips off the strokes it has already written. `scale`: thinned
   * once the brush has stopped. */
  private writeFx(dt: number, scale: number): void {
    const c = settings.sealscript;
    const g = settings.global;
    const time = frame.uTime.value;
    const active = this.activeStroke();

    // Motes off the tip of the brush.
    if (active >= 0) {
      const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
      if (moteCount > 0) {
        this.brush.tipPoint(active, _pos);
        _emit.position = _pos;
        _emit.radius = Math.max(0.02, c.strokeWidth * 2.5);
        _emit.direction = _dir.set(0, 1, 0);
        _emit.speed = c.moteSpeed;
        _emit.speedVariance = 0.8;
        _emit.spread = 1.0;
        _emit.inherit = null;
        _emit.anchor = null;
        _emit.size = 0.07;
        _emit.sizeVariance = 0.7;
        _emit.life = c.moteLifetime;
        _emit.lifeVariance = 0.55;
        _emit.spin = 0;
        _emit.tint = null;
        _emit.time = time;
        this.motes.emit(moteCount, _emit);
      }
    }

    // Drips off the bottom of a stroke already laid down, where ink goes.
    const written = active >= 0 ? active + 1 : this.strokeTotal;
    if (written > 0) {
      const dripCount = Math.round(this.dripEmitter.tick(dt, c.dripRate * scale) * g.particleCount);
      if (dripCount > 0) {
        const i = Math.floor(rand() * written) % Math.max(1, this.strokeTotal);
        const t = 0.35 + rand() * 0.6;
        this.brush.pointAt(i, Math.min(t, this.brush.headOf(i)), _pos);
        _emit.position = _pos;
        _emit.radius = Math.max(0.015, c.strokeWidth * 1.5);
        _emit.direction = _dir.set(0, -1, 0);
        _emit.speed = c.dripSpeed;
        _emit.speedVariance = 0.6;
        _emit.spread = 0.25;
        _emit.inherit = null;
        _emit.anchor = null;
        _emit.size = 0.09;
        _emit.sizeVariance = 0.7;
        _emit.life = c.dripLifetime;
        _emit.lifeVariance = 0.4;
        _emit.spin = 0;
        _emit.tint = null;
        _emit.time = time;
        this.drips.emit(dripCount, _emit);
      }
    }
  }

  /** The last stroke lands: once. */
  private checkFinish(): void {
    if (this.finished) return;
    if (this.progress() < 0.999) return;

    this.finished = true;
    const c = settings.sealscript;
    const g = settings.global;

    this.anchorPoint(_pos);
    _pos.y = c.baseHeight;

    _emit.position = _pos;
    _emit.radius = Math.max(0.05, c.emSize * 0.5);
    _emit.direction = _dir.set(0, -1, 0);
    _emit.speed = c.dripSpeed * 1.4;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.6;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.85;
    _emit.life = c.dripLifetime * 1.2;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.drips.emit(Math.round(c.dripBurst * g.particleCount), _emit);

    this.ctx.shake.add(c.finishShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  /** The lamp rides the brush, and settles at the foot of the column after. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private placeLight(c: any): void {
    const active = this.activeStroke();
    if (active >= 0) {
      this.brush.tipPoint(active, this.position);
      return;
    }
    this.anchorPoint(this.position);
    this.position.y = c.baseHeight;
  }

  onTravel(dt: number): void {
    const c = settings.sealscript;
    // The beats run off the cast's age, not the phases.
    this.sync(1);
    this.checkFinish();
    this.placeLight(c);
    this.writeFx(dt, 1);
  }

  onImpact(): void {
    // Nothing fires here: the brush arriving isn't one of the column's beats.
    this.sync(1);
  }

  onFade(dt: number, t: number): void {
    const c = settings.sealscript;
    this.checkFinish();

    // Hangs on, then lets go.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.sync(fade);

    this.placeLight(c);
    // The brush sheds until the writing is done, and then only drips.
    this.writeFx(dt, this.finished ? lerp(0.25, 0, saturate(t - 1)) : 1);
    if (!this.finished) this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.finished = false;
    this.strokeTotal = 0;
    this.brush.reset();
    this.wash.reset();
  }
}
