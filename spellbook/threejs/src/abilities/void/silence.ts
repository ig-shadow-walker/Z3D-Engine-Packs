// Silence (the reference's abilities/void/SilenceAbility.js): a sphere of the world stops being
// drawn. The hole hook is the whole effect; around it a thin rim marks the cut, and dust falls
// in towards it.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { uprightQuad } from "../../vfx/quads";
import { Hook, type HoleToken, sceneHooks } from "../../vfx/scene_hooks";
import type { Shape } from "../../wesl";
import rimWesl from "./silence_rim.wesl?raw";

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hub = new THREE.Vector3();

export default class Silence extends Ability {
  private rim!: Shape;
  private hole: HoleToken | null = null;
  private _seed = 0;
  private dust!: ParticleSystem;
  private dustEmitter!: RateEmitter;

  createShaders(): void {
    this.rim = this.shape({
      name: "SilenceRim",
      source: rimWesl,
      geometry: uprightQuad(),
      blend: "blend",
      depthTest: true,
      depthWrite: false,
      uniforms: {
        uAnchor: new THREE.Vector3(),
        uExtent: 1,
        uSquash: 1,
        uRingAt: 0.77,
        uRimWidth: 0.07,
        uWaver: 0.03,
        uWaverSpeed: 0.5,
        uSeed: 0,
        uRimOpacity: 0.9,
        uInnerBias: 0.6,
        uLipGain: 0.5,
        uLipCeiling: 0.6,
        uFade: 0,
        uColorRim: new THREE.Color(),
        uColorLip: new THREE.Color(),
      },
    });
    this.rim.mesh.renderOrder = 14;
    this.rim.mesh.visible = false;
  }

  createParticles(): void {
    this.dust = this.ctx.particles.get("silence.dust", { capacity: 1200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.5 });
    this.dust.uniforms.uDrag.value = 0.6;
    this.dust.uniforms.uEndSize.value = 0.3;
    this.dust.uniforms.uSizeIn.value = 0.08;
    this.dust.uniforms.uFadeIn.value = 0.12;
    this.dust.uniforms.uFadeOut.value = 0.45;
    this.dustEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return (this.rim.mesh.visible ? 1 : 0) + (this.hole ? 1 : 0);
  }
  get impactDuration(): number {
    const c = settings.silence;
    return Math.max(0.1, (c.openTime + c.holdTime) * settings.global.lifetime);
  }
  get fadeDuration(): number {
    const c = settings.silence;
    return Math.max(0.1, c.closeTime + c.settleTime);
  }
  lightShimmer(): number {
    return 1;
  }

  private _hubPoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(settings.silence.holeLift);
  }

  private _radius(): number {
    const c = settings.silence;
    const full = Math.max(0.01, c.zoneRadius);
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.FADE) {
      const k = saturate(this.fadeTime / Math.max(0.02, c.closeTime));
      return full * (1 - Easing.inCubic(k));
    }
    const k = saturate(this.impactTime / Math.max(0.02, c.openTime));
    return full * Easing.outCubic(k) * (1 + c.openBounce * Math.sin(Math.PI * k));
  }

  private _rimFade(): number {
    const c = settings.silence;
    if (this.phase === AbilityPhase.TRAVEL) return c.rimTravel * saturate(this.u);
    if (this.phase !== AbilityPhase.FADE) return 1;
    return 1 - saturate((this.fadeTime - c.closeTime) / Math.max(0.02, c.settleTime));
  }

  private _ringRadius(): number {
    const c = settings.silence;
    if (this.phase === AbilityPhase.TRAVEL) {
      const full = Math.max(0.01, c.zoneRadius);
      return full * lerp(c.gatherRadius, c.rimSwell, Easing.outQuad(saturate(this.u)));
    }
    return Math.max(0.01, this._radius() * c.rimSwell);
  }

  private _sync(): void {
    const c = settings.silence;
    const g = settings.global;

    this._hubPoint(_hub);
    const radius = this._radius();

    if (this.hole) {
      this.hole.atPoint(_hub).size(radius, c.holeSquash).blend(saturate(c.holeWeight));
    }

    // The rim.
    const u = this.rim.u;
    const ring = this._ringRadius();
    const extent = Math.max(0.02, ring * Math.max(1.02, c.rimPad));
    const fade = this._rimFade();

    u.uAnchor.value.copy(_hub);
    u.uExtent.value = extent;
    u.uSquash.value = c.holeSquash;
    u.uRingAt.value = ring / extent;
    u.uRimWidth.value = c.rimWidth / extent;
    u.uWaver.value = c.rimWaver / extent;
    u.uWaverSpeed.value = c.rimWaverSpeed * g.noiseSpeed;
    u.uSeed.value = this._seed;
    u.uRimOpacity.value = c.rimOpacity * g.opacity;
    u.uInnerBias.value = c.rimInnerBias;
    u.uLipGain.value = c.lipGain * g.glow;
    u.uLipCeiling.value = c.lipCeiling;
    u.uFade.value = fade;
    u.uColorRim.value.copy(getColor(c.colorRim));
    u.uColorLip.value.copy(getColor(c.colorLip));
    this.rim.mesh.visible = fade > 0.001;

    // The dust.
    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize * 7;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;
  }

  private _dustFx(dt: number, scale: number): void {
    const c = settings.silence;
    const g = settings.global;
    const count = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (count <= 0) return;

    const radius = Math.max(0.05, this._radius() || c.zoneRadius * 0.6);
    const bearing = rand() * TAU;
    const shell = radius * Math.max(1.05, c.dustSpawn);

    this._hubPoint(_hub);
    _dir.set(Math.cos(bearing), 0, Math.sin(bearing));
    _pos.copy(_hub).addScaledVector(_dir, shell);
    _pos.y = _hub.y + (rand() - 0.5) * radius * 1.4;

    _emit.position = _pos;
    _emit.radius = radius * 0.25;
    _emit.direction = _dir.multiplyScalar(-1);
    _emit.speed = c.dustSpeed;
    _emit.speedVariance = 0.5;
    _emit.spread = 0.35;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.dustSize;
    _emit.sizeVariance = 0.6;
    _emit.life = c.dustLifetime;
    _emit.lifeVariance = 0.45;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.dust.emit(count, _emit);
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this._seed = rand() * 100;
    this.hole = this.borrow(sceneHooks.acquire(Hook.HOLE, this));
    this._sync();
  }

  onTravel(dt: number): void {
    this._sync();
    this.pointAt(this.u, this.position);
    this.position.y = settings.silence.holeLift * 0.5;
    this.ctx.shake.rumble(settings.silence.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.silence;
    const g = settings.global;
    this.ctx.flash.trigger(getColor(c.colorDim), c.castDim * g.explosionIntensity);
    // (The reference also gives the shake's decay and frequency; the pack's shake has one of each.)
    this.ctx.shake.add(c.openShake * g.explosionIntensity * g.cameraShake);
  }

  onFade(dt: number, _t: number): void {
    this._sync();
    this._hubPoint(this.position);
    const open = saturate(this._radius() / Math.max(0.01, settings.silence.zoneRadius));
    this._dustFx(dt, open);
  }

  onDestroy(): void {
    sceneHooks.reclaim(this);
    this.hole = null;
    this.rim.mesh.visible = false;
    this.rim.u.uFade.value = 0;
  }
}
