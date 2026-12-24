// Dawnbreak (the reference's abilities/lumen/DawnbreakAbility.js): the sun is borrowed and swept
// across the sky over the zone, low and red at each end and white overhead. The key light hook
// carries the light; a daystar is drawn where that light comes from, and motes lift off the
// floor in it.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { daystarShape } from "../../materials/daystar";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { Hook, type KeyLightToken, lightDirection, sceneHooks } from "../../vfx/scene_hooks";
import type { Shape } from "../../wesl";

const DUST_BATCHES = 3;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _base = new THREE.Vector3();
const _want = new THREE.Vector3();
const _tint = new THREE.Color();

export default class Dawnbreak extends Ability {
  private disc!: Shape;
  private sun: KeyLightToken | null = null;
  private _seed = 0;
  private _warm = 0;
  private readonly _centre = new THREE.Vector3();
  private motes!: ParticleSystem;
  private moteEmitter!: RateEmitter;

  createShaders(): void {
    this.disc = this.shape(daystarShape());
    this.disc.mesh.renderOrder = 8;
  }

  createParticles(): void {
    this.motes = this.ctx.particles.get("dawnbreak.motes", { capacity: 1400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.5 });
    this.motes.uniforms.uDrag.value = 1.8;
    this.motes.uniforms.uEndSize.value = 0.5;
    this.motes.uniforms.uSizeIn.value = 0.1;
    this.motes.uniforms.uFadeIn.value = 0.18;
    this.motes.uniforms.uFadeOut.value = 0.45;
    this.moteEmitter = new RateEmitter();
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.dawnbreak.sweepTime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.05, settings.dawnbreak.settleTime);
  }
  get instanceCount(): number {
    return 1;
  }
  lightShimmer(): number {
    return lerp(1, Math.max(0.01, settings.dawnbreak.lightNoon), this._warm);
  }

  private _centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  // The direction the light travels under the hook: the game's own sun blended towards the
  // borrowed one, as the hook blends it.
  private _sunDirection(out: THREE.Vector3, azimuth: number, elevation: number, weight: number): THREE.Vector3 {
    sceneHooks.sunDirection(_base);
    lightDirection(_want, azimuth, elevation);
    out.copy(_base).lerp(_want, saturate(weight));
    if (out.lengthSq() < 1e-8) out.copy(_want);
    return out.normalize();
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this._seed = rand() * 100;
    this._warm = 0;
    this.sun = this.borrow(sceneHooks.acquire(Hook.KEY_LIGHT, this));
    this._sync(0, 0, 1);
  }

  private _sync(d: number, weight: number, fade: number): void {
    const c = settings.dawnbreak;
    const g = settings.global;
    const u = this.disc.u;

    // The arc.
    const along = saturate(d);
    const climb = Math.pow(Math.sin(Math.PI * along), Math.max(0.05, c.elevCurve));
    const elevation = lerp(c.elevLow, c.elevHigh, climb);
    const azimuth = c.azStart + c.azSweep * along;
    const w = saturate(weight * c.sunWeight);
    this._warm = saturate(climb);

    _tint.copy(getColor(c.colorHorizon)).lerp(getColor(c.colorZenith), this._warm);

    if (this.sun) {
      this.sun.aim(azimuth, elevation).tint(_tint).brightness(lerp(c.intensityLow, c.intensityHigh, this._warm)).blend(w);
    }

    // The daystar.
    this._centrePoint(this._centre);
    this._sunDirection(_dir, azimuth, elevation, w);
    u.uCentre.value.copy(this._centre).addScaledVector(_dir, -c.discDistance);
    u.uSize.value = Math.max(0.01, c.discSize);
    u.uSpan.value = Math.max(c.discReach, c.haloSize * (1 + c.flareLength));
    u.uSeed.value = this._seed;
    u.uFade.value = fade * w;
    u.uWarm.value = this._warm;
    u.uSoft.value = c.discSoft;
    u.uLimb.value = c.discLimb;
    u.uHalo.value = c.haloSize;
    u.uHaloFalloff.value = c.haloFalloff;
    u.uFlare.value = c.flare;
    u.uFlareLength.value = c.flareLength;
    u.uFlareWidth.value = c.flareWidth;
    u.uGranule.value = c.granule;
    u.uGranuleScale.value = c.granuleScale * g.noiseFrequency;
    u.uGranuleSpeed.value = c.granuleSpeed * g.noiseSpeed;
    u.uGlow.value = c.discGlow * g.glow;
    u.uShaderIntensity.value = g.shaderIntensity;
    u.uOpacity.value = c.discOpacity * g.opacity;
    u.uColorCore.value.copy(getColor(c.colorDisc));
    u.uColorLow.value.copy(getColor(c.colorDiscLow));
    u.uColorHalo.value.copy(getColor(c.colorHalo));
    this.disc.mesh.visible = fade * w > 0;

    // The dust.
    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = c.moteSpeed * g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = c.discGlow * 0.35 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    // The local light.
    this._centrePoint(this.position);
    this.position.y = c.lightHeight;
  }

  private _dustFx(dt: number, scale: number): void {
    const c = settings.dawnbreak;
    const g = settings.global;

    const graze = lerp(Math.max(0.01, c.moteGraze), 1, this._warm);
    let count = Math.round(this.moteEmitter.tick(dt, c.moteRate * graze * scale) * g.particleCount);
    if (count <= 0) return;

    const spread = Math.max(0.1, c.zoneRadius * c.moteSpread);

    _emit.radius = c.moteJitter;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.moteSpeed;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.7;
    _emit.life = c.moteLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;

    const batches = Math.min(count, DUST_BATCHES);
    const per = Math.ceil(count / batches);
    while (count > 0) {
      const angle = randRange(0, Math.PI * 2);
      const radius = spread * Math.sqrt(rand());
      _pos.copy(this._centre);
      _pos.x += Math.cos(angle) * radius;
      _pos.z += Math.sin(angle) * radius;
      _pos.y = randRange(0.05, Math.max(0.06, c.moteHeight));
      _emit.position = _pos;
      this.motes.emit(Math.min(per, count), _emit);
      count -= per;
    }
  }

  onTravel(dt: number): void {
    const c = settings.dawnbreak;
    const reach = Math.pow(saturate(this.u), Math.max(0.05, c.reachCurve));
    this._sync(0, reach, 1);
    this._dustFx(dt, 0.6);
  }

  onImpact(): void {
    const c = settings.dawnbreak;
    const g = settings.global;
    this._sync(0, 1, 1);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.crestFlash * g.explosionIntensity);
  }

  onFade(dt: number, t: number): void {
    const along = saturate(t);
    const letGo = t <= 1 ? 1 : 1 - Easing.inOutQuad(saturate(t - 1));
    this._sync(along, letGo, letGo);
    this._dustFx(dt, letGo);
  }

  onDestroy(): void {
    this.sun?.release();
    this.sun = null;
    this._warm = 0;
    this.disc.u.uFade.value = 0;
    this.disc.mesh.visible = false;
  }
}
