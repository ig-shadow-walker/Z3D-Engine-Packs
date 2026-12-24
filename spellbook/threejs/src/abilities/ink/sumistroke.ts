// Sumi Stroke: one enormous brushstroke dragged down the aimed line, which runs out of ink
// before it gets to the end.
//
// Three marks from one brush: the tuck (the brush set down and pushed back against its heading,
// which gives the stroke a blunt, pooled head), the stroke itself, and a thin shoulder streak
// beside it that dies a third of the way down. Nothing says where the tail frays: it frays where
// the ink ran out, which follows from the load, how long the brush dwells at the start and how
// hard the body presses.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { BrushStroke, BrushTip, brushStrokeParams, type Stroke } from "../../vfx/brush_stroke";

// The three marks, in the order the brush holds them (a bristle's dice live in its slot).
const TUCK = 0;
const MAIN = 1;
const SHOULDER = 2;

/** Bristles in the ferrule: how finely the tail frays. */
const BRISTLES = 24;
/** Samples down one spine: set by how smooth the swelling has to be. */
const SAMPLES = 56;
/** Steps in the runout integral below. */
const RUNOUT_STEPS = 28;

const _brush = brushStrokeParams();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _from = new THREE.Vector3();
const _to = new THREE.Vector3();
const _c1 = new THREE.Vector3();
const _c2 = new THREE.Vector3();
const _deriv = new THREE.Vector3();
const _leg = new THREE.Vector3();
const _paperUp = new THREE.Vector3(0, 1, 0);

export default class Sumistroke extends Ability {
  private brush!: BrushStroke;
  private mist!: ParticleSystem;
  private flakes!: ParticleSystem;
  private spatter!: ParticleSystem;
  private mistEmitter!: RateEmitter;
  private flakeEmitter!: RateEmitter;
  /** The one thing a cast keeps: everything else comes from the settings each frame. */
  private seed = 0;
  /** Where the median bristle starts letting go, and where it's spent, along the main spine:
   * worked out every frame. */
  private frayT = 1;
  private dryT = 1;
  /** The brush has come off the paper. */
  private brushLifted = false;

  createShaders(): void {
    // One flat brush, three marks, one draw call: a single rank of bristles gives a dry tail
    // clean, parallel streaks.
    this.brush = new BrushStroke(this, { strokes: 3, bristles: BRISTLES, samples: SAMPLES, sides: 6, tip: BrushTip.FLAT, renderOrder: 6, name: "SumiStroke" });
    this.brush.setPaper(_paperUp);
  }

  createParticles(): void {
    const particles = this.ctx.particles;
    // None of the particles are added light: ink sits on the world, it doesn't shine.

    // Pigment mist off the wet part of the mark.
    this.mist = particles.get("sumistroke.mist", { capacity: 900, shape: ParticleShape.SOFT, additive: false, curl: true, softFade: 0.5 });
    this.mist.uniforms.uDrag.value = 2.4;
    this.mist.uniforms.uEndSize.value = 1.5;
    this.mist.uniforms.uSizeIn.value = 0.1;
    this.mist.uniforms.uFadeIn.value = 0.12;
    this.mist.uniforms.uFadeOut.value = 0.4;

    // Flying white: paper fibre lifted by a brush with nothing left to lay down.
    this.flakes = particles.get("sumistroke.flakes", { capacity: 700, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.2 });
    this.flakes.uniforms.uDrag.value = 1.1;
    this.flakes.uniforms.uEndSize.value = 0.7;
    this.flakes.uniforms.uSizeIn.value = 0.05;
    this.flakes.uniforms.uFadeIn.value = 0.04;
    this.flakes.uniforms.uFadeOut.value = 0.55;

    // Droplets flung at the set-down and at the lift.
    this.spatter = particles.get("sumistroke.spatter", { capacity: 400, shape: ParticleShape.SOFT, additive: false, softFade: 0.15 });
    this.spatter.uniforms.uDrag.value = 0.5;
    this.spatter.uniforms.uEndSize.value = 0.35;
    this.spatter.uniforms.uSizeIn.value = 0.03;
    this.spatter.uniforms.uFadeIn.value = 0.02;
    this.spatter.uniforms.uFadeOut.value = 0.6;

    this.mistEmitter = new RateEmitter();
    this.flakeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.brush.count;
  }

  /** The lift, then the soak, then the stand. */
  get impactDuration(): number {
    const c = settings.sumistroke;
    return Math.max(0.05, (c.liftTime + c.holdTime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.sumistroke.fadeTime);
  }

  /** Ink doesn't gutter: the lamp on the wet head only breathes. */
  lightShimmer(): number {
    return 0.92 + 0.08 * Math.sin(this.age * 2.1);
  }

  /** How much of the whole set of marks has been written, 0 to 1: pinned to the front while it
   * travels, then the overshoot past the target is paid out over `liftTime`. */
  private progress(): number {
    const c = settings.sumistroke;
    const span = Math.max(0.1, this.length + c.endOvershoot - c.startInset);
    if (this.phase === AbilityPhase.TRAVEL) return saturate((this.front - c.startInset) / span);
    const landed = saturate((this.length - c.startInset) / span);
    const lift = Easing.outCubic(saturate(this.impactTime / Math.max(0.01, c.liftTime)));
    return lerp(landed, 1, lift);
  }

  /** Lays out the three spines and their pressure curves. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private layout(c: any): void {
    const lift = c.paperLift;

    // The span the stroke covers.
    _from.copy(this.origin).addScaledVector(this.direction, c.startInset);
    _from.y = lift;
    _to.copy(this.origin).addScaledVector(this.direction, this.length + c.endOvershoot);
    _to.y = lift;

    // The stroke. Where the two inner control points sit is the brush's speed: bunched at the
    // entry it dwells and pools, spread at the exit it rushes and frays.
    _leg.copy(_to).sub(_from);
    const skew = saturate(c.bowSkew);
    _c1.copy(_from).addScaledVector(_leg, c.entryDwell);
    _c2.copy(_to).addScaledVector(_leg, -c.exitRush);
    // Only the inner points bow, so the set-down point stays on the aimed line.
    _c1.addScaledVector(this.side, c.bow * (1 - Math.abs(skew - 0.33) * 1.5));
    _c2.addScaledVector(this.side, c.bow * (1 - Math.abs(skew - 0.67) * 1.5));

    const main = this.brush.stroke(MAIN);
    main.curve(_from, _c1, _c2, _to);
    main.pressure(c.mainEntry, c.mainSwell, c.mainHold, c.mainExit);
    main.ink(c.mainLoad);
    main.timing(c.mainStart, c.mainSpan);

    // The tuck: a short mark that starts behind the set-down point and travels forward into
    // it, slowing into the join, where its ink pools.
    const ta = c.pressAngle;
    _dir.copy(this.direction).multiplyScalar(Math.cos(ta)).addScaledVector(this.side, Math.sin(ta));
    _c1.copy(_from).addScaledVector(_dir, c.pressLength);
    _c1.y = lift;

    const tuck = this.brush.stroke(TUCK);
    _c2.copy(_c1).lerp(_from, 0.45);
    _pos.copy(_c1).lerp(_from, 0.88);
    tuck.curve(_c1, _c2, _pos, _from);
    tuck.pressure(c.pressEntry, c.pressSwell, c.pressHold, c.pressExit);
    tuck.ink(c.pressLoad);
    tuck.timing(c.pressStart, c.pressSpan);

    // The shoulder streak: laid along the main stroke, to its side, so it stays parallel
    // through the bow.
    const shoulder = this.brush.stroke(SHOULDER);
    const end = saturate(c.shoulderScale);
    this.brush.pointAt(MAIN, 0, _from);
    this.brush.pointAt(MAIN, end * 0.34, _c1);
    this.brush.pointAt(MAIN, end * 0.67, _c2);
    this.brush.pointAt(MAIN, end, _to);
    _from.addScaledVector(this.side, c.shoulderOffset);
    _c1.addScaledVector(this.side, c.shoulderOffset);
    _c2.addScaledVector(this.side, c.shoulderOffset);
    _to.addScaledVector(this.side, c.shoulderOffset);
    shoulder.curve(_from, _c1, _c2, _to);
    shoulder.pressure(c.shoulderEntry, c.shoulderSwell, c.shoulderHold, c.shoulderExit);
    shoulder.ink(c.shoulderLoad);
    shoulder.timing(c.shoulderStart, c.shoulderSpan);
  }

  /** Speed along a spine at `t`, metres per unit of its parameter. */
  private speedAt(stroke: Stroke, t: number): number {
    const m = 1 - t;
    _deriv.set(0, 0, 0);
    _leg.copy(stroke.p1).sub(stroke.p0);
    _deriv.addScaledVector(_leg, 3 * m * m);
    _leg.copy(stroke.p2).sub(stroke.p1);
    _deriv.addScaledVector(_leg, 6 * m * t);
    _leg.copy(stroke.p3).sub(stroke.p2);
    _deriv.addScaledVector(_leg, 3 * t * t);
    return Math.max(_deriv.length(), 1e-3);
  }

  /** Metre-pigment spent per unit of the spine's parameter at `t`: the brush shader's
   * `pigment_at(t) * |B'(t)|`. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private depositionAt(stroke: Stroke, t: number, c: any): number {
    const sp = this.speedAt(stroke, t);
    const pr = Math.max(this.brush.pressureOf(MAIN, t), 0);
    const pig = pr * (c.flowLength + c.flowDwell * (c.speedRef / sp)) * c.pigment;
    return pig * sp;
  }

  /** Marches the brush shader's ink integral forward along the main stroke and notes where the
   * median bristle (no edge starvation, no jitter) frays and where it's spent, so the particles
   * come off the right parts of the mark. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private measureRunout(c: any): void {
    const stroke = this.brush.stroke(MAIN);
    const load = Math.max(0, stroke.load * c.inkLoad);
    const fraySpend = Math.max(0, load - Math.max(c.dryBand, 1e-3));

    const h = 1 / RUNOUT_STEPS;
    let acc = 0;
    let prev = this.depositionAt(stroke, 0, c);
    this.frayT = 1;
    this.dryT = 1;
    let foundFray = fraySpend <= 0;
    if (foundFray) this.frayT = 0;

    for (let i = 1; i <= RUNOUT_STEPS; i++) {
      const t = i * h;
      const rate = this.depositionAt(stroke, t, c);
      const before = acc;
      acc += 0.5 * (prev + rate) * h;
      prev = rate;
      const step = acc - before;
      if (!foundFray && acc >= fraySpend) {
        foundFray = true;
        this.frayT = t - h + h * (step > 1e-9 ? (fraySpend - before) / step : 0);
      }
      if (acc >= load) {
        this.dryT = t - h + h * (step > 1e-9 ? (load - before) / step : 0);
        break;
      }
    }
    if (this.frayT > this.dryT) this.frayT = this.dryT;
  }

  onSpawn(): void {
    this.mistEmitter.reset();
    this.flakeEmitter.reset();
    this.brushLifted = false;

    this.seed = rand() * 100;
    this.brush.roll(this.seed);

    this.sync(1, 0);
    this.tuckFx();
  }

  /** The settings into the brush and the three particle systems. `fade`: 1 while the mark
   * stands, to 0 as it goes; `soak`: 0 to 1, how far the ink has wicked into the paper. */
  private sync(fade: number, soak: number): void {
    const c = settings.sumistroke;
    const g = settings.global;

    this.layout(c);
    this.measureRunout(c);

    const b = _brush;
    b.paper = _paperUp;

    b.width = c.width;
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

    // The soak: the edge softens after the brush has come off, the body doesn't.
    b.bleed = c.bleed + c.bleedSoak * saturate(soak);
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

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize * 7;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    // Not times the global glow: ink doesn't glow.
    this.mist.uniforms.uGlow.value = c.mistGlow;
    this.mist.uniforms.uTurbulence.value = c.mistTurbulence * g.turbulence;

    this.flakes.setGradient(getColor(c.colorFlakeA), getColor(c.colorFlakeB), getColor(c.colorFlakeC), getColor(c.colorFlakeD));
    this.flakes.uniforms.uGravity.value.set(0, c.flakeGravity, 0);
    this.flakes.uniforms.uSizeScale.value = c.flakeSize * g.particleSize * 7;
    this.flakes.uniforms.uLifeScale.value = c.flakeLifetime * 0.5 * g.particleLifetime;
    this.flakes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.flakes.uniforms.uOpacity.value = c.flakeOpacity * g.opacity;
    this.flakes.uniforms.uGlow.value = 0.25;
    this.flakes.uniforms.uTurbulence.value = 0.2 * g.turbulence;

    this.spatter.setGradient(getColor(c.colorSpatterA), getColor(c.colorSpatterB), getColor(c.colorSpatterC), getColor(c.colorSpatterD));
    this.spatter.uniforms.uGravity.value.set(0, c.spatterGravity, 0);
    this.spatter.uniforms.uSizeScale.value = c.spatterSize * g.particleSize * 7;
    this.spatter.uniforms.uLifeScale.value = c.spatterLifetime * 0.5 * g.particleLifetime;
    this.spatter.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spatter.uniforms.uOpacity.value = c.spatterOpacity * g.opacity;
    this.spatter.uniforms.uGlow.value = 0.2;
  }

  /** Droplets thrown as the loaded brush is set down: backward and up. */
  private tuckFx(): void {
    const c = settings.sumistroke;
    const g = settings.global;

    this.brush.pointAt(TUCK, 1, _pos);

    _emit.position = _pos;
    _emit.radius = Math.max(0.05, c.width * 0.8);
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.5).setY(0.85).normalize();
    _emit.speed = c.spatterSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.14;
    _emit.sizeVariance = 0.85;
    _emit.life = c.spatterLifetime;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.spatter.emit(Math.round(c.spatterTuck * g.particleCount), _emit);

    this.lightBoost = c.lightIntensity * 0.3 * g.explosionIntensity;
  }

  /** What the moving brush sheds, split where the ink runs out. `scale`: 0 once the brush has
   * come off the paper. */
  private brushFx(dt: number, scale: number): void {
    const c = settings.sumistroke;
    const g = settings.global;
    const time = frame.uTime.value;
    const head = saturate(this.brush.headOf(MAIN));
    if (head <= 0.001) return;

    // Pigment mist, off the wet part only.
    const wet = Math.min(head, this.frayT);
    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale * (wet > 0.01 ? 1 : 0)) * g.particleCount);
    if (mistCount > 0) {
      // Towards the head: a brush throws mist where it's moving.
      const t = wet * (1 - rand() * rand());
      this.brush.pointAt(MAIN, t, _pos);
      _pos.y += c.paperLift;
      this.brush.tangentAt(MAIN, t, _dir);
      // Sideways off the stroke, with a little rise.
      _dir.cross(_paperUp).setY(0.5).normalize();
      _emit.position = _pos;
      _emit.radius = Math.max(0.04, this.brush.widthAt(MAIN, t) * 1.2);
      _emit.direction = _dir;
      _emit.speed = c.mistSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.7;
      _emit.life = c.mistLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.mist.emit(mistCount, _emit);
    }

    // Flying white: paper fibre torn up past the runout only.
    const dryRun = Math.max(0, head - this.frayT);
    const flakeCount = Math.round(this.flakeEmitter.tick(dt, c.flakeRate * scale * (dryRun > 0.005 ? 1 : 0)) * g.particleCount);
    if (flakeCount > 0) {
      // Towards the far end of the dry run, where the bristles are scraping.
      const first = rand();
      const t = this.frayT + Math.max(first, rand()) * dryRun;
      this.brush.pointAt(MAIN, t, _pos);
      _pos.y += c.paperLift;
      // Dragged forward along the stroke, and up.
      this.brush.tangentAt(MAIN, t, _dir);
      _dir.multiplyScalar(0.7).setY(0.7).normalize();
      _emit.position = _pos;
      _emit.radius = Math.max(0.04, this.brush.widthAt(MAIN, t) * 1.4);
      _emit.direction = _dir;
      _emit.speed = c.flakeSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.75;
      _emit.inherit = null;
      _emit.anchor = null;
      // Past where the median bristle is spent the fibre is coarser.
      _emit.size = t > this.dryT ? 0.15 : 0.1;
      _emit.sizeVariance = 0.9;
      _emit.life = c.flakeLifetime;
      _emit.lifeVariance = 0.6;
      _emit.spin = c.flakeSpin;
      _emit.tint = null;
      _emit.time = time;
      this.flakes.emit(flakeCount, _emit);
    }
  }

  /** The brush comes off the paper: once, `liftTime` after the front lands. */
  private checkLift(): void {
    const c = settings.sumistroke;
    if (this.brushLifted) return;
    if (this.phase === AbilityPhase.TRAVEL) return;
    if (this.impactTime < c.liftTime) return;

    this.brushLifted = true;
    const g = settings.global;
    const time = frame.uTime.value;

    this.brush.pointAt(MAIN, 1, _pos);
    _pos.y += c.paperLift;

    _emit.position = _pos;
    _emit.radius = Math.max(0.05, c.width * 1.2);
    // Forward and up: the brush is still moving as it leaves the paper.
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.7).setY(0.7).normalize();
    _emit.speed = c.spatterSpeed * 1.3;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.9;
    _emit.life = c.spatterLifetime * 1.2;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.spatter.emit(Math.round(c.spatterLift * g.particleCount), _emit);

    this.ctx.shake.add(c.liftShake * g.explosionIntensity * g.cameraShake);
  }

  /** The lamp on the wet head, or on the last wet place once it has gone. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private placeLight(c: any): void {
    const t = Math.min(saturate(this.brush.headOf(MAIN)), Math.max(this.frayT, 0.02));
    this.brush.pointAt(MAIN, t, this.position);
    this.position.y = c.paperLift + c.lightHeight;
  }

  onTravel(dt: number): void {
    const c = settings.sumistroke;
    this.sync(1, 0);
    this.placeLight(c);
    this.brushFx(dt, 1);
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    // Nothing fires here: the brush is still being dragged through the overshoot.
    this.sync(1, 0);
  }

  onFade(dt: number, t: number): void {
    const c = settings.sumistroke;
    this.checkLift();

    // The soak runs on its own clock from the lift: it's the paper's, not the phase's.
    const soaked = saturate((this.impactTime - c.liftTime) / Math.max(0.05, c.soakTime));
    // The mark hangs on and then goes.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.sync(fade, soaked);

    this.placeLight(c);
    // The brush sheds until it's off the paper, and then stops.
    this.brushFx(dt, this.brushLifted ? 0 : 1);
    if (!this.brushLifted) this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.brushLifted = false;
    this.frayT = 1;
    this.dryT = 1;
    this.brush.reset();
  }
}
