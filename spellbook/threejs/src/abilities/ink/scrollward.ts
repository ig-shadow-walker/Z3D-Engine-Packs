// Scrollward: a ring of scrolls stands up around the aimed circle and pays itself out into a
// wall of writing, holds, then winds back onto its rolls and goes.
//
// One FoldMesh in UNROLL mode with the ZONE layout: each sheet is placed by arc length from its
// free end, an arc of constant curvature where it's paid out and an Archimedean spiral where it's
// still wound. A cast keeps one seed; every metre is read from the settings each frame.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { FoldLayout, FoldMesh, FoldPattern, foldMeshParams } from "../../vfx/fold_mesh";

/** The most scrolls (the `scrolls` setting is clamped here). */
const MAX_SCROLLS = 20;
/** The grid across a scroll and along it: along has to resolve the spiral's turns. */
const SEGMENTS_ACROSS = 10;
const SEGMENTS_ALONG = 80;

const _paper = foldMeshParams();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
/** The mirrored side vector (see syncPaper). */
const _basis = new THREE.Vector3();

export default class Scrollward extends Ability {
  private paper!: FoldMesh;
  private dust!: ParticleSystem;
  private flakes!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private flakeEmitter!: RateEmitter;
  /** The one thing a cast keeps, so two rings don't stand in the same places. */
  private seed = 0;
  /** The cast's beats, all without units, worked out every frame: pay 0..1 through the payout,
   * appear 0..1 the wave that brings the scrolls into being, wind 0..1 through the wind-back,
   * fade 1..0 master opacity. */
  private readonly b = { pay: 0, appear: 0, wind: 0, fade: 1 };

  createShaders(): void {
    // The wall: one draw for every scroll in it.
    this.paper = new FoldMesh(this, {
      pattern: FoldPattern.UNROLL,
      layout: FoldLayout.ZONE,
      capacity: MAX_SCROLLS,
      segments: SEGMENTS_ACROSS,
      segmentsV: SEGMENTS_ALONG,
      renderOrder: 4,
      name: "Scrollward:scrolls",
    });
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Dust off a roll that has been somewhere a long time. Not added light: it sits in front of
    // the wall and dims it.
    this.dust = particles.get("scrollward.dust", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 0.6 });
    this.dust.uniforms.uDrag.value = 2.6;
    this.dust.uniforms.uEndSize.value = 2.4;
    this.dust.uniforms.uSizeIn.value = 0.16;
    this.dust.uniforms.uFadeIn.value = 0.2;
    this.dust.uniforms.uFadeOut.value = 0.45;

    // Flakes off the edge of an old sheet: they have a chord and flutter.
    this.flakes = particles.get("scrollward.flakes", { capacity: 1000, shape: ParticleShape.LEAF, additive: false, lit: true, softFade: 0.3 });
    this.flakes.uniforms.uDrag.value = 2.1;
    this.flakes.uniforms.uEndSize.value = 0.9;
    this.flakes.uniforms.uSizeIn.value = 0.07;
    this.flakes.uniforms.uFadeIn.value = 0.06;
    this.flakes.uniforms.uFadeOut.value = 0.55;

    this.dustEmitter = new RateEmitter();
    this.flakeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.paper.count;
  }

  /** The payout and the hold share the impact phase. */
  get impactDuration(): number {
    const c = settings.scrollward;
    return Math.max(0.05, (c.unrollTime + c.holdTime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.scrollward.windTime);
  }

  /** A lamp in a room, not a flame: it breathes with the paper. */
  lightShimmer(): number {
    return 1 + 0.05 * Math.sin(this.age * settings.scrollward.bobRate);
  }

  /** `t`: 0 to 1 through the impact phase, then 1 to 2 through the fade. */
  private resolveBeats(t: number): void {
    const c = settings.scrollward;
    const b = this.b;

    if (this.phase === AbilityPhase.TRAVEL) {
      // The rolls are already lying on the circle; the cast is what wakes them.
      b.pay = 0;
      b.appear = Easing.outQuad(this.u);
      b.wind = 0;
      b.fade = 1;
      return;
    }

    b.appear = 1;

    if (t <= 1) {
      const payFrac = saturate(c.unrollTime / Math.max(c.unrollTime + c.holdTime, 1e-3));
      b.pay = saturate(t / Math.max(payFrac, 1e-3));
      b.wind = 0;
      b.fade = 1;
      return;
    }

    b.pay = 1;
    const s = saturate(t - 1);
    b.wind = s;
    // The wall holds full opacity for the first `windHold` of the fade, so it's seen winding.
    const hold = saturate(c.windHold);
    b.fade = 1 - Easing.inCubic(saturate((s - hold) / Math.max(1 - hold, 1e-3)));
  }

  /** 0 to 1 of the sheet off the roll. */
  private payout(): number {
    const c = settings.scrollward;
    const b = this.b;
    if (this.phase === AbilityPhase.TRAVEL) return c.payoutSeed;
    const out = lerp(c.payoutSeed, c.payoutEnd, Easing.outCubic(b.pay));
    return lerp(out, c.rewind, Easing.inOutCubic(b.wind));
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.flakeEmitter.reset();

    this.seed = rand() * 100;
    this.paper.roll(this.seed);
    this.paper.visible = true;

    this.resolveBeats(0);
    this.sync();
  }

  private sync(): void {
    this.syncPaper();
    this.syncParticles();

    // The lamp climbs inside the ring with the wall.
    const c = settings.scrollward;
    this.pointAt(1, this.position);
    this.position.y = c.lift + c.lightHeight * this.payout() * c.sheetLength;
  }

  /** The ring. The side is mirrored so the sheets' up (direction × side) points up, and the
   * origin is the circle, not the caster. */
  private syncPaper(): void {
    const c = settings.scrollward;
    const g = settings.global;
    const b = this.b;
    const p = _paper;
    const payout = this.payout();

    p.count = Math.max(0, Math.min(MAX_SCROLLS, Math.round(c.scrolls)));

    p.sheetWidth = c.sheetWidth;
    p.sheetLength = c.sheetLength;
    p.aspect = c.aspect;
    p.sizeJitter = c.sizeJitter * g.randomness;
    p.thickness = c.thickness;

    p.payout = payout;
    p.core = c.core;
    p.paper = c.paper;
    // The run relaxes as it comes off.
    p.curl = lerp(c.curlRoll, c.curlFlat, saturate(payout));
    p.spoolClimb = c.spoolClimb;
    p.spin = c.spin;

    p.radius = c.ringRadius * c.zoneRadius;
    p.radiusJitter = c.radiusJitter;
    p.arc = c.arc;
    p.arcPhase = c.arcPhase;
    p.lift = c.lift;
    p.liftJitter = c.liftJitter * g.randomness;
    p.bob = c.bob;
    p.bobRate = c.bobRate;

    p.pitch = c.pitch;
    p.yaw = 0;
    p.yawJitter = c.yawJitter * g.randomness;
    p.roll = 0;
    p.rollJitter = c.rollJitter * g.randomness;
    p.tumble = c.tumble;

    p.reveal = b.appear;
    p.revealSpread = c.revealSpread;

    p.ambient = c.ambient;
    p.wrap = c.wrap;
    p.transmit = c.transmit;
    p.transmitPower = c.transmitPower;
    p.sheen = c.sheen;
    p.gloss = c.gloss;

    p.grain = c.grain;
    p.grainScale = c.grainScale;
    p.grainAngle = c.grainAngle;
    p.grainAniso = c.grainAniso;
    p.fleck = c.fleck;
    p.laid = c.laid;
    p.laidPitch = c.laidPitch;
    p.chainPitch = c.chainPitch;

    p.creaseGlow = c.creaseGlow;
    p.creaseDark = c.creaseDark;
    p.creaseSharp = c.creaseSharp;

    p.ink = c.ink;
    p.inkRows = c.inkRows;
    p.inkCols = c.inkCols;
    p.inkFill = c.inkFill;
    p.inkWeight = c.inkWeight;
    p.inkMargin = c.inkMargin;
    p.inkSeed = c.inkSeed;
    p.inkGhost = c.inkGhost;

    p.edge = c.edge;
    p.tintSpread = c.tintSpread;
    p.woundShade = c.woundShade;
    p.opacity = c.paperOpacity * g.opacity * b.fade;

    this.paper.setColors(c.colorPaper, c.colorShade, c.colorTransmit, c.colorInk, c.colorCrease);
    _basis.copy(this.side).negate();
    this.paper.setBasis(this.pointAt(1, _centre), this.direction, _basis, this.length);
    this.paper.update(this.age, p);
  }

  /** The two particle systems, re-coloured and re-scaled every frame. */
  private syncParticles(): void {
    const c = settings.scrollward;
    const g = settings.global;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.flakes.setGradient(getColor(c.colorFlakeA), getColor(c.colorFlakeB), getColor(c.colorFlakeC), getColor(c.colorFlakeD));
    this.flakes.uniforms.uGravity.value.set(0, c.flakeGravity, 0);
    this.flakes.uniforms.uSizeScale.value = c.flakeSize * g.particleSize * 7;
    this.flakes.uniforms.uLifeScale.value = c.flakeLifetime * 0.5 * g.particleLifetime;
    this.flakes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.flakes.uniforms.uOpacity.value = g.opacity;
  }

  /** Where a scroll's spool is now: the dust comes off it as it climbs. */
  private spoolPoint(index: number, out: THREE.Vector3): THREE.Vector3 {
    const count = Math.max(1, Math.round(_paper.count));
    return this.paper.spoolPoint(index % count, _paper, out);
  }

  /** Dust and flakes off the turning spools. `scale`: the emission ramp, 0 to 1. */
  private wallFx(dt: number, scale: number): void {
    const c = settings.scrollward;
    const g = settings.global;
    const time = frame.uTime.value;
    if (scale <= 0) return;

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (dustCount > 0) {
      this.spoolPoint(Math.floor(rand() * MAX_SCROLLS), _pos);
      _emit.position = _pos;
      _emit.radius = c.sheetWidth * 0.6;
      _emit.anchor = null;
      // Downward: dust falls off a turning roll, it isn't blown off one.
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = c.dustSpread;
      _emit.inherit = null;
      _emit.size = 0.45;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.25;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }

    const flakeCount = Math.round(this.flakeEmitter.tick(dt, c.flakeRate * scale) * g.particleCount);
    if (flakeCount > 0) {
      this.spoolPoint(Math.floor(rand() * MAX_SCROLLS), _pos);
      _emit.position = _pos;
      _emit.radius = c.sheetWidth * 0.5;
      _emit.anchor = null;
      _emit.direction = _dir.set(0, -0.35, 0).normalize();
      _emit.speed = c.flakeSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = c.flakeSpread;
      _emit.inherit = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.6;
      _emit.life = c.flakeLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = c.flakeSpin;
      _emit.tint = null;
      _emit.time = time;
      this.flakes.emit(flakeCount, _emit);
    }
  }

  onTravel(dt: number): void {
    this.resolveBeats(0);
    this.sync();
    // A roll that isn't turning barely sheds; the ramp is the reveal.
    this.wallFx(dt, this.b.appear * 0.12);
    this.ctx.shake.rumble(settings.scrollward.rumble * settings.global.cameraShake, dt);
  }

  /** The stand-up: the frame the ring starts to pay out. */
  onImpact(): void {
    const c = settings.scrollward;
    const g = settings.global;
    const time = frame.uTime.value;

    this.resolveBeats(0);
    this.sync();

    // Dust knocked off the floor at the foot of a few scrolls, spread round the live ones.
    const marks = Math.max(0, Math.min(MAX_SCROLLS, Math.round(c.markCount)));
    const live = Math.max(1, Math.round(_paper.count));
    for (let i = 0; i < marks; i++) {
      this.paper.sheetPoint(Math.floor((i * live) / Math.max(marks, 1)), _paper, _pos);
      this.ctx.decals.spawn(DecalType.DUSTRING, _pos, {
        radius: c.markRadius * g.explosionIntensity,
        life: c.markLife,
        intensity: c.markIntensity,
        growth: 0.35,
        colorA: getColor(c.colorMarkA),
        colorB: getColor(c.colorMarkB),
        height: 0.011,
      });
    }

    // The puff of a room's worth of old paper being moved at once.
    this.pointAt(1, _pos);
    _pos.y = c.lift;
    _emit.position = _pos;
    _emit.radius = c.ringRadius * c.zoneRadius;
    _emit.anchor = null;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed * 1.5;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.size = 0.55;
    _emit.sizeVariance = 0.55;
    _emit.life = c.dustLifetime * 1.2;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.3;
    _emit.tint = null;
    _emit.time = time;
    this.dust.emit(Math.round(c.dustBurst * g.particleCount), _emit);

    _emit.direction = _dir.set(0, 0.6, 0).normalize();
    _emit.speed = c.flakeSpeed * 1.6;
    _emit.spread = 1.0;
    _emit.size = 0.11;
    _emit.life = c.flakeLifetime;
    _emit.spin = c.flakeSpin * 1.2;
    this.flakes.emit(Math.round(c.flakeBurst * g.particleCount), _emit);

    this.ctx.shake.add(c.standShake * g.explosionIntensity * g.cameraShake);
    // No screen flash: paper standing up isn't an explosion.
    this.lightBoost = c.lightIntensity * 0.2 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    this.resolveBeats(t);
    this.sync();

    const b = this.b;
    // The rolls shed while they turn, either way: hard through the payout, again winding back.
    const turning = t <= 1 ? 1 - Easing.inQuad(b.pay) : Easing.outQuad(1 - b.wind) * 0.7;
    this.wallFx(dt, turning * b.fade);

    if (t <= 1) {
      this.ctx.shake.rumble(settings.scrollward.rumble * (1 - Easing.inQuad(b.pay)) * settings.global.cameraShake, dt);
    }
  }

  onDestroy(): void {
    this.paper.reset();
  }

  dispose(): void {
    this.paper.dispose();
    super.dispose();
  }
}
