// Afterimage: a fan of blades flies down the line, and every `snapGap` seconds sheds a copy of
// itself that stops where it was and holds the shape it had. No copy is stored: each is the same
// body worked out at `min(age, k × snapGap)`, so the row re-places itself when a setting changes.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { afterimageShape, createAfterimageGeometry, MAX_FINS, MAX_SNAPS, syncAfterimage, type AfterimageState } from "../../materials/afterimage";
import { clamp, Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { timeField, timeRegionParams, type TimeRegion } from "../../vfx/time_control";
import type { Shape } from "../../wesl";

const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hold = new THREE.Vector3();
const _emit = {} as Emit;

export default class Afterimage extends Ability {
  private geometry!: THREE.InstancedBufferGeometry;
  private body!: Shape;
  private state!: AfterimageState;
  /** The stasis bubble on the newest frozen copy (null when the field's four slots are taken). */
  private region: TimeRegion | null = null;
  private readonly regionParams = timeRegionParams();
  /** Copies whose instant has already passed. Counts shutter clicks, nothing else. */
  private frozen = 0;
  /** Copies drawn this frame, the live head included. */
  private live = 1;
  private seed = 0;
  /** What the body sheds as it flies: slow and long-lived, so the stasis bubble can be seen to
   * stop them. */
  private motes!: ParticleSystem;
  /** The shutter click: streaks thrown sideways as a copy is left behind. */
  private shear!: ParticleSystem;
  private moteEmitter!: RateEmitter;

  createShaders(): void {
    this.geometry = createAfterimageGeometry();
    this.body = this.shape(afterimageShape(this.geometry));
    this.body.mesh.renderOrder = 12;

    this.state = { origin: new THREE.Vector3(), dir: new THREE.Vector3(0, 0, 1), side: new THREE.Vector3(1, 0, 0), length: 1, age: 0, seed: 0, fade: 1 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.motes = particles.get("afterimage.motes", { capacity: 1800, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.45 });
    this.motes.uniforms.uDrag.value = 1.5;
    this.motes.uniforms.uEndSize.value = 0.2;
    this.motes.uniforms.uSizeIn.value = 0.08;
    this.motes.uniforms.uFadeIn.value = 0.1;
    this.motes.uniforms.uFadeOut.value = 0.5;

    // Thrown across the line of travel: the copy is being left behind, and anything thrown
    // forward reads as exhaust.
    this.shear = particles.get("afterimage.shear", { capacity: 1400, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.3 });
    this.shear.uniforms.uDrag.value = 2.6;
    this.shear.uniforms.uEndSize.value = 0.15;
    this.shear.uniforms.uSizeIn.value = 0.02;
    this.shear.uniforms.uFadeIn.value = 0.02;
    this.shear.uniforms.uFadeOut.value = 0.5;

    this.moteEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.afterimage.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.afterimage.fadeTime);
  }

  /** A held light. It steps rather than swells: one level for each copy shed. */
  lightShimmer(): number {
    const c = settings.afterimage;
    const step = this.frozen % Math.max(1, Math.round(c.lightSteps));
    return 1 - c.lightStagger * (step / Math.max(1, Math.round(c.lightSteps)));
  }

  /** How far down the line the body had travelled at `age` seconds: the same closed form the
   * vertex shader works out. */
  private progressAt(age: number): number {
    const c = settings.afterimage;
    const speed = Math.max(0.01, c.speed * settings.global.speed);
    const travel = Math.max(this.length / speed, 1e-4);
    return Math.pow(saturate(age / travel), Math.max(0.05, c.flightCurve));
  }

  /** The instant copy `k` is showing. `k = 0` is the live body. */
  private shownAgeOf(k: number): number {
    const c = settings.afterimage;
    return k <= 0 ? this.age : Math.min(this.age, k * c.snapGap);
  }

  /** Where copy `k` is (the shader's `centre`: sway, bow and settling included). Returns its
   * progress along the line. */
  private bodyPoint(k: number, out: THREE.Vector3): number {
    const c = settings.afterimage;
    const shown = this.shownAgeOf(k);
    const held = Math.max(this.age - shown, 0);
    const s = this.progressAt(shown);

    this.pointAt(s, out);
    out.addScaledVector(this.side, Math.sin((s * c.swayWaves + this.seed) * Math.PI * 2) * c.sway);
    out.y += lerp(c.liftNear, c.lift, s) + c.arc * Math.sin(s * Math.PI) - held * c.holdSink;
    return s;
  }

  /** Copies standing behind the body, 0..MAX_SNAPS. */
  private snapCount(): number {
    return clamp(Math.round(settings.afterimage.snaps), 0, MAX_SNAPS);
  }

  /** Gives the shader the cast's frame and clock, and re-counts the row. */
  private syncBody(fade: number): void {
    const state = this.state;
    state.origin.copy(this.origin);
    state.dir.copy(this.direction);
    state.side.copy(this.side);
    state.length = this.length;
    state.age = this.age;
    state.seed = this.seed;
    state.fade = fade;
    syncAfterimage(this.body, state);

    // Copy by copy, so lowering `snaps` drops the oldest copies rather than half of the newest
    // one's fan.
    const copies = this.snapCount();
    this.live = copies + 1;
    this.geometry.instanceCount = this.live * MAX_FINS;
  }

  /** The stasis bubble, placed and given its numbers every frame. */
  private syncRegion(): void {
    const region = this.region;
    if (!region) return;
    const c = settings.afterimage;
    const p = this.regionParams;

    // On the newest copy that has frozen; on the body itself before any has.
    this.bodyPoint(Math.min(this.frozen, this.snapCount()), _hold);
    region.place(_hold);

    p.radius = c.holdRadius;
    p.core = c.holdCore;
    p.strength = c.holdStrength;
    p.rate = c.holdRate;
    region.sync(p);
  }

  private syncParticles(dt: number, fade: number): void {
    const c = settings.afterimage;
    const g = settings.global;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = c.moteOpacity * g.opacity;
    this.motes.uniforms.uGlow.value = c.moteGlow * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.shear.setGradient(getColor(c.colorShearA), getColor(c.colorShearB), getColor(c.colorShearC), getColor(c.colorShearD));
    this.shear.uniforms.uGravity.value.set(0, c.shearGravity, 0);
    this.shear.uniforms.uSizeScale.value = c.shearSize * g.particleSize * 7;
    this.shear.uniforms.uLifeScale.value = c.shearLifetime * 0.5 * g.particleLifetime;
    this.shear.uniforms.uSpeedScale.value = g.particleSpeed;
    this.shear.uniforms.uOpacity.value = g.opacity;
    this.shear.uniforms.uGlow.value = c.shearGlow * g.glow;
    this.shear.uniforms.uStretch.value = c.shearStretch;

    if (dt <= 0) return;
    const count = Math.round(this.moteEmitter.tick(dt, c.moteRate * fade) * g.particleCount);
    if (count <= 0) return;

    this.bodyPoint(0, _pos);
    _emit.position = _pos;
    _emit.radius = c.moteSpread;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.4).setY(0.35).normalize();
    _emit.speed = c.moteSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.7;
    _emit.life = c.moteLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.motes.emit(count, _emit);
  }

  /** Fires the shutter for every copy whose instant has just passed. Only on a real frame: a
   * freeze is an event, and the count only goes up within a cast. */
  private pollFreezes(dt: number): void {
    if (dt <= 0) return;
    const c = settings.afterimage;
    const gap = Math.max(1e-3, c.snapGap);
    const due = Math.min(this.snapCount(), Math.floor(this.age / gap));
    while (this.frozen < due) {
      this.frozen++;
      this.freezeFx(this.frozen);
    }
  }

  /** The click: a ring of shear, a mark on the floor, and the bubble locking again. */
  private freezeFx(copy: number): void {
    const c = settings.afterimage;
    const g = settings.global;
    const now = frame.uTime.value;

    this.bodyPoint(copy, _pos);

    // Thrown sideways, in the plane the copy is being left behind through.
    _emit.position = _pos;
    _emit.radius = c.shearSpread;
    _emit.direction = _dir.copy(this.side);
    _emit.speed = c.shearSpeed;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.17;
    _emit.sizeVariance = 0.8;
    _emit.life = c.shearLifetime;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = now;
    this.shear.emit(Math.round(c.shearPerSnap * g.particleCount), _emit);

    // A thin ring on the floor under the copy: the record of an instant, which expires.
    _pos.y = 0;
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.snapRingRadius,
      life: c.snapRingLife,
      width: c.snapRingWidth,
      intensity: c.snapRingIntensity,
      colorA: getColor(c.colorSnapRingA),
      colorB: getColor(c.colorSnapRingB),
    });

    // The bubble follows the newest held moment, and stamps the instant it's holding.
    this.region?.lock(now);
    this.lightBoost = c.lightIntensity * c.snapPunch * g.explosionIntensity;
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.frozen = 0;
    this.live = 1;
    this.seed = rand() * 10;

    // May be null; the cast gives it back however it ends. It's locked at this instant.
    this.region = this.borrow(timeField.acquire());
    this.region?.lock(frame.uTime.value);

    this.syncBody(1);
    this.syncRegion();
    this.syncParticles(0, 1);
  }

  onTravel(dt: number): void {
    this.pollFreezes(dt);
    this.syncBody(1);
    this.syncRegion();
    this.syncParticles(dt, 1);

    // The light rides the live body, which is above the floor.
    this.bodyPoint(0, this.position);
    this.ctx.shake.rumble(settings.afterimage.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.afterimage;
    const g = settings.global;

    this.bodyPoint(0, _pos);

    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.arrivalSize * 0.25,
      endRadius: c.arrivalSize * g.explosionIntensity,
      life: 0.8,
      intensity: c.arrivalIntensity,
      opacity: 0.6,
      fresnel: 2.0,
      displace: 0.3,
      squash: 0.9,
      colorA: getColor(c.colorArrivalA),
      colorB: getColor(c.colorArrivalB),
      colorC: getColor(c.colorArrivalC),
    });

    _emit.position = _pos;
    _emit.radius = c.shearSpread * 1.6;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.3).setY(0.5).normalize();
    _emit.speed = c.shearSpeed * 1.7;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.2;
    _emit.sizeVariance = 0.8;
    _emit.life = c.shearLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.shear.emit(Math.round(c.arrivalShear * g.particleCount), _emit);

    this.ctx.shake.add(c.arrivalShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.arrivalFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // The row holds through `t <= 1` and then lets go, cubic: the frozen moments hang on and
    // then vanish together rather than dimming.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));

    this.pollFreezes(dt);
    this.syncBody(fade);
    this.syncRegion();
    this.syncParticles(dt, fade * 0.35);

    this.bodyPoint(0, this.position);
  }

  onDestroy(): void {
    // The slot is free on the frame the cast ends (the cast gives it back too).
    this.region?.release();
    this.region = null;
    this.frozen = 0;
    this.live = 1;
    this.geometry.instanceCount = MAX_FINS;
    this.body.u.uFade.value = 0;
  }
}
