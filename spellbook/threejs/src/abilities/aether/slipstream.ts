// Slipstream: a blade of vacuum drawn along the aimed line. Almost nothing is drawn: a hairline
// thread, and the world behind the blade sliding sideways through one refraction emitter. The
// blade is invisible square-on and strongest seen nearly edge-on, which is how the caster sees it.
//
// Travel: the cut runs along the blade's length (drawn further, not scaled). The cut: for
// `lifetime` seconds the refraction spikes by `refractCut` and decays. The heal: strength,
// coverage, wake and the thread's radius all run down over `fadeTime`, leaving a line of dust.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { DistortionFacing, DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { Tube, TubePath, type TubeState } from "../../vfx/tube";

const _up = new THREE.Vector3(0, 1, 0);
const _from = new THREE.Vector3();
const _to = new THREE.Vector3();
const _axis = new THREE.Vector3();
const _normal = new THREE.Vector3();
const _plane = new THREE.Vector3();
const _anchor = new THREE.Vector3();
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _warp: DistortionParams = {};
const _emit = {} as Emit;

export default class Slipstream extends Ability {
  /** The blade: placed by the cast's own basis, without its own hairline (the thread is the
   * hairline, and two of them fight). */
  private blade!: DistortionField;
  /** The hairline. Few nodes and sides: a straight tube 1.6 cm across needs no more. */
  private thread!: Tube;
  /** The one thing a cast rolls. */
  private seed = 0;
  private state!: TubeState & { origin: THREE.Vector3; target: THREE.Vector3; side: THREE.Vector3 };
  /** Slow, small motes drawn into the seam along the part of the line already cut. */
  private dust!: ParticleSystem;
  private dustEmitter!: RateEmitter;

  createShaders(): void {
    // It sits low in the order: a blade should lose to a lens rather than win.
    this.blade = new DistortionField({ mode: DistortionMode.BLADE, facing: DistortionFacing.WORLD, edge: false, renderOrder: 2, name: "slipstream.blade" });
    this.group.add(this.blade.object3D);
    this.shapes.push(...this.blade.shapes);

    this.thread = new Tube({ path: TubePath.STRAIGHT, prefix: "thread", nodes: 48, sides: 8, renderOrder: 12 });
    this.group.add(this.thread.group);
    this.shapes.push(...this.thread.shapes);

    this.state = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 0, fade: 1, widthFade: 1, seed: 0, time: 0 };
  }

  createParticles(): void {
    // Nearly empty by design: a full cast lands under a hundred live particles.
    this.dust = this.ctx.particles.get("slipstream.dust", { capacity: 900, shape: ParticleShape.SOFT, additive: false, curl: true, softFade: 0.5 });
    this.dust.uniforms.uDrag.value = 2.2;
    this.dust.uniforms.uEndSize.value = 1.6;
    this.dust.uniforms.uSizeIn.value = 0.1;
    this.dust.uniforms.uFadeIn.value = 0.12;
    this.dust.uniforms.uFadeOut.value = 0.55;

    this.dustEmitter = new RateEmitter();
  }

  /** The cut holds wide open for this long: short on purpose. */
  get impactDuration(): number {
    return Math.max(0.02, settings.slipstream.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.slipstream.fadeTime);
  }

  /** Nothing here is instanced: one quad and three barrels of a hairline. */
  get instanceCount(): number {
    return 0;
  }

  /** A point on the cutting edge at `s` along the cast, 0..1. The edge leaves the hand at
   * `cutHeight` and arrives at `endHeight`. */
  private edgePoint(s: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.slipstream;
    const t = saturate(s);
    out.copy(this.origin).addScaledVector(this.direction, lerp(c.bladeLead, this.length, t)).addScaledVector(this.side, c.bladeSide);
    out.y = lerp(c.cutHeight, c.endHeight, t);
    return out;
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.seed = rand() * 100;

    this.blade.visible = true;
    this.thread.visible = true;

    // Once before the first frame is drawn, or the blade stands at the last cast's length for a
    // frame.
    this.sync(0, 0, 0);
  }

  /** Feeds the settings and the beat to the blade, the thread and the dust. `cut`: 0..1 of the
   * blade's length opened; `spike`: 0..1 of the cut beat's extra refraction; `heal`: 0..1 of the
   * way back to undisturbed air. */
  private sync(cut: number, spike: number, heal: number): void {
    const c = settings.slipstream;
    const g = settings.global;

    // The plane.
    this.edgePoint(0, _from);
    this.edgePoint(1, _to);

    _axis.subVectors(_to, _from);
    const span = Math.max(0.05, _axis.length());
    _axis.multiplyScalar(1 / span);

    // The crosses `setBasis` makes, here as well: the anchor sits half a blade below the cutting
    // edge, and only this knows which way "below" ended up once the plane was made square to a
    // tilted axis.
    _normal.crossVectors(_axis, _up);
    if (_normal.lengthSq() < 1e-8) _normal.set(1, 0, 0);
    else _normal.normalize();
    _plane.crossVectors(_normal, _axis).normalize();

    const height = Math.max(0.05, c.bladeHeight);
    _anchor.copy(_from).addScaledVector(_plane, -height * 0.5);

    this.blade.setBasis(_axis, _up);
    this.blade.setAnchor(_anchor);

    // The refraction. Amplitude and mask are separate: `strength` is the amplitude, the
    // silhouette lives in `cut`, `wake` and `opacity`.
    const open = 1 - Easing.inQuad(heal);
    _warp.width = span;
    _warp.height = height;
    _warp.cut = clamp(cut, 0.001, 1);
    _warp.strength = c.refractStrength * open + c.refractCut * spike;
    // Metres in the settings, shares of the height in the module.
    _warp.edge = clamp(c.refractEdgeWidth / height, 0.002, 1);
    _warp.edgeGain = c.refractEdgeGain;
    _warp.wake = clamp((c.refractWakeDepth / height) * (1 - heal * 0.8), 0.02, 1);
    _warp.grazing = Math.max(0.05, c.refractGrazing);
    _warp.ripple = c.refractRipple;
    _warp.rippleScale = c.refractRippleScale * g.noiseFrequency;
    _warp.rippleSpeed = c.refractRippleSpeed * g.noiseSpeed;
    _warp.opacity = c.refractOpacity * open;
    _warp.depthReject = c.refractDepthReject;
    _warp.depthFade = c.refractDepthFade;
    _warp.perspective = c.refractPerspective;
    _warp.perspectiveRef = c.refractPerspectiveRef;
    _warp.seed = this.seed;
    this.blade.update(_warp);

    // The hairline. It collapses to a filament before it goes out, rather than just dimming.
    const state = this.state;
    state.origin.copy(_from);
    state.target.copy(_to);
    state.side.copy(this.side);
    state.progress = cut;
    state.fade = 1 - Easing.inCubic(heal);
    state.widthFade = 1 - Easing.outQuad(heal) * 0.92;
    state.seed = this.seed;
    state.time = this.age;
    this.thread.sync(c, state, g);

    // The dust.
    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize * 7;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;
  }

  /** Motes drawn into the seam behind the front. `cut`: 0..1 of the line opened; `scale`: thins
   * them as the cut heals. */
  private dustFx(dt: number, cut: number, scale: number): void {
    const c = settings.slipstream;
    const g = settings.global;
    const count = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (count <= 0) return;

    this.edgePoint(randRange(0.04, 1) * Math.max(0.04, cut), _pos);
    _emit.position = _pos;
    _emit.radius = c.dustSpread;
    // Towards the seam, not away from it: a low-pressure line, not a smoke trail.
    _emit.direction = _dir.copy(this.side).multiplyScalar(-0.25).setY(0.9).normalize();
    _emit.speed = c.dustSpeed;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.6;
    _emit.life = c.dustLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.dust.emit(count, _emit);
  }

  onTravel(dt: number): void {
    this.sync(this.u, 0, 0);

    // The light rides the cutting edge, not the floor beneath it.
    this.edgePoint(this.u, this.position);

    this.dustFx(dt, this.u, 1);
    this.ctx.shake.rumble(settings.slipstream.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.slipstream;
    const g = settings.global;

    // No shell, no burn, no shockwave: the event is a spike in the refraction (in `sync`), plus
    // a breath of dust, a flick of the camera and a faint flash.
    this.edgePoint(0.85, _pos);
    _emit.position = _pos;
    _emit.radius = this.length * 0.32;
    _emit.direction = _dir.copy(this.side).multiplyScalar(-0.2).setY(1).normalize();
    _emit.speed = c.dustSpeed * 2.4;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.7;
    _emit.life = c.dustLifetime * 1.3;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.dust.emit(Math.round(c.dustCut * g.particleCount), _emit);

    this.ctx.shake.add(c.cutShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorCutFlash), c.cutFlash * g.explosionIntensity);
  }

  onFade(dt: number, t: number): void {
    const c = settings.slipstream;

    // `t` runs 0..1 through the cut and 1..2 through the heal.
    const held = saturate(t);
    const heal = saturate(t - 1);
    // The spike decays over the hold on its own exponent.
    const spike = t <= 1 ? Math.pow(1 - held, Math.max(0.05, c.refractCutSharp)) : 0;

    this.sync(1, spike, heal);
    this.edgePoint(1, this.position);

    this.dustFx(dt, 1, (1 - heal) * 0.45);
  }

  onDestroy(): void {
    this.blade.visible = false;
    this.thread.visible = false;
  }

  dispose(): void {
    this.blade.dispose();
    this.thread.dispose();
    super.dispose();
  }
}
