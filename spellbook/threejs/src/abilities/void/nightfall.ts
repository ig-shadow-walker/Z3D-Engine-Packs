// Nightfall: a dome of dark closes over the circle from the rim inward like a lid, holds, then
// opens from the top and thins, over a floor gone wet and black.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, type GroundParams } from "../../vfx/ground_field";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";

const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hub = new THREE.Vector3();
const _emit = {} as Emit;
const _floor: GroundParams = {};
const TAU = Math.PI * 2;

export default class Nightfall extends Ability {
  private dome!: VolumeHull;
  private floorField!: GroundField;
  private seed = 0;
  private veil!: ParticleSystem;
  private stars!: ParticleSystem;
  private veilEmitter!: RateEmitter;
  private starEmitter!: RateEmitter;

  createShaders(): void {
    this.dome = new VolumeHull({ hull: HullShape.DOME, medium: Medium.VOID, prefix: "night", maxSteps: 48, shadow: false, renderOrder: 12, seed: 0 });
    this.group.add(this.dome.mesh);

    this.floorField = new GroundField(this.group, { mode: GroundMode.WET, additive: false, depthTest: true, name: "nightfall.floor" });
    this.floorField.setVisible(false);

    this.seed = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.veil = particles.get("nightfall.veil", { capacity: 900, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.veil.uniforms.uDrag.value = 1.9;
    this.veil.uniforms.uEndSize.value = 2.4;
    this.veil.uniforms.uSizeIn.value = 0.18;
    this.veil.uniforms.uFadeIn.value = 0.24;
    this.veil.uniforms.uFadeOut.value = 0.45;

    this.stars = particles.get("nightfall.stars", { capacity: 500, shape: ParticleShape.SOFT, additive: true, softFade: 0.5 });
    this.stars.uniforms.uDrag.value = 1.1;
    this.stars.uniforms.uEndSize.value = 0.45;
    this.stars.uniforms.uSizeIn.value = 0.16;
    this.stars.uniforms.uFadeIn.value = 0.2;
    this.stars.uniforms.uFadeOut.value = 0.5;

    this.veilEmitter = new RateEmitter();
    this.starEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return (this.dome.mesh.visible ? 1 : 0) + (this.floorField.object3D.visible ? 1 : 0);
  }

  get impactDuration(): number {
    const c = settings.nightfall;
    return Math.max(0.2, (c.closeTime + c.holdTime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    const c = settings.nightfall;
    return Math.max(0.2, c.openTime + c.settleTime);
  }

  get radius(): number {
    return Math.max(0.1, settings.nightfall.zoneRadius);
  }

  /** The middle of the circle, on the floor. */
  private hubPoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** 0 open, 1 sealed: closing over the impact, opening at the start of the fade. */
  private seal(): number {
    const c = settings.nightfall;
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.FADE) return 1 - Easing.inOutCubic(saturate(this.fadeTime / Math.max(0.05, c.openTime)));
    return Easing.inOutCubic(saturate(this.impactTime / Math.max(0.05, c.closeTime)));
  }

  /** 0..1 through the fade's last stretch, after the dome has opened. */
  private settle(): number {
    const c = settings.nightfall;
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate((this.fadeTime - c.openTime) / Math.max(0.05, c.settleTime));
  }

  /** The lid, as an offset on the dome's height bias: the rim closes first (an aperture
   * narrowing towards the zenith), then the crown fills in. */
  private lidBias(seal: number): number {
    const c = settings.nightfall;
    const share = Math.min(0.99, Math.max(0.01, c.lidRimShare));
    const rimPhase = saturate(seal / share);
    const fillPhase = saturate((seal - share) / (1 - share));
    const rho = saturate(c.lidOpenRim) * (1 - Math.pow(rimPhase, Math.max(0.05, c.lidCurve)));
    const aperture = 1 / Math.sqrt(Math.max(0.004, 1 - rho * rho));
    return lerp(aperture, c.lidSeal, Easing.inOutCubic(fillPhase));
  }

  private domeFade(): number {
    const c = settings.nightfall;
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.FADE) return 1 - Easing.inQuad(this.settle());
    return Easing.outQuad(saturate(this.impactTime / Math.max(0.02, c.formTime)));
  }

  /** The light gutters, and the closing dome smothers it. */
  lightShimmer(): number {
    const c = settings.nightfall;
    const w = c.lightStruggle * this.age;
    const flutter = 0.84 + 0.16 * Math.sin(w) * Math.sin(w * 0.41);
    return flutter * (1 - saturate(c.lightSmother) * this.seal());
  }

  private syncNight(): void {
    const c = settings.nightfall;
    const g = settings.global;
    const R = this.radius;
    const seal = this.seal();
    const fade = this.domeFade();

    // The dome.
    this.hubPoint(_hub);
    this.dome.place(_hub, this.direction).setSize(R * c.domeSpread, R * c.domeHeight, R * c.domeSpread).setFade(fade).sync(c, g);
    this.dome.material.uniforms.uHeightBias.value = c.nightHeightBias + this.lidBias(seal);

    // The floor.
    const opening = this.phase === AbilityPhase.FADE ? Easing.inQuad(saturate(this.fadeTime / Math.max(0.05, c.openTime))) : 0;
    _floor.centre = _hub;
    _floor.yaw = Math.atan2(this.direction.x, this.direction.z);
    _floor.height = c.floorHeight;
    _floor.radius = R * c.floorSpread;
    _floor.grow = this.phase === AbilityPhase.IMPACT ? Easing.outCubic(saturate(this.impactTime / Math.max(0.02, c.floorGrow))) : 1;
    _floor.recede = opening;
    _floor.fade = fade;
    _floor.seed = this.seed;
    _floor.edge = c.floorEdge;
    _floor.ragged = c.floorRagged;
    _floor.raggedScale = c.floorRaggedScale;
    _floor.warp = c.floorWarp;
    _floor.relief = c.floorRelief;
    _floor.normalStep = c.floorNormalStep;
    _floor.ambient = c.floorAmbient;
    _floor.wrap = c.floorWrap;
    _floor.specular = c.floorSpecular;
    _floor.gloss = c.floorGloss;
    _floor.parallax = c.floorParallax;
    _floor.cell = c.floorCell;
    _floor.depth = c.floorDepth;
    _floor.lift = c.floorLift;
    _floor.detail = c.floorDetail;
    _floor.speed = c.floorSpeed;
    _floor.flow = c.floorFlow;
    _floor.windAngle = c.floorWind;
    _floor.additive = false;
    _floor.emissive = c.floorEmissive * g.glow;
    _floor.opacity = c.floorOpacity * lerp(saturate(c.floorShallow), 1, seal);
    _floor.opacityScale = g.opacity;
    _floor.depthFade = c.floorDepthFade;
    _floor.colorBase = c.colorFloor;
    _floor.colorEdge = c.colorFloorEdge;
    _floor.colorGlow = c.colorFloorGlow;
    _floor.colorDeep = c.colorFloorDeep;
    _floor.noiseStrength = g.noiseStrength;
    _floor.noiseFrequency = g.noiseFrequency;
    _floor.noiseSpeed = g.noiseSpeed;
    this.floorField.update(_floor);

    // The two particle systems.
    this.veil.setGradient(getColor(c.colorVeilA), getColor(c.colorVeilB), getColor(c.colorVeilC), getColor(c.colorVeilD));
    this.veil.uniforms.uGravity.value.set(0, c.veilRise, 0);
    this.veil.uniforms.uSizeScale.value = c.veilSize * g.particleSize;
    this.veil.uniforms.uLifeScale.value = c.veilLifetime * 0.5 * g.particleLifetime;
    this.veil.uniforms.uSpeedScale.value = c.veilSpeed * g.particleSpeed;
    this.veil.uniforms.uOpacity.value = c.veilOpacity * g.opacity;
    this.veil.uniforms.uTurbulence.value = c.veilTurbulence * g.turbulence;

    this.stars.setGradient(getColor(c.colorStarA), getColor(c.colorStarB), getColor(c.colorStarC), getColor(c.colorStarD));
    this.stars.uniforms.uGravity.value.set(0, c.starRise, 0);
    this.stars.uniforms.uSizeScale.value = c.starSize * g.particleSize * 7;
    this.stars.uniforms.uLifeScale.value = c.starLifetime * 0.5 * g.particleLifetime;
    this.stars.uniforms.uSpeedScale.value = c.starSpeed * g.particleSpeed;
    this.stars.uniforms.uOpacity.value = g.opacity;
    this.stars.uniforms.uGlow.value = 1.6 * g.glow;
    this.stars.uniforms.uTurbulence.value = c.starTurbulence * g.turbulence;
  }

  /** Dark breath off the rim, and the stars inside. */
  private nightFx(dt: number, scale: number): void {
    const c = settings.nightfall;
    const g = settings.global;
    const time = frame.uTime.value;
    const R = this.radius;
    this.hubPoint(_hub);

    const veilCount = Math.round(this.veilEmitter.tick(dt, c.veilRate * scale) * g.particleCount);
    if (veilCount > 0) {
      const a = rand() * TAU;
      const seat = R * c.veilSeat;
      _pos.set(_hub.x + Math.cos(a) * seat, 0.1, _hub.z + Math.sin(a) * seat);
      _emit.position = _pos;
      _emit.radius = R * 0.16;
      _emit.direction = _dir.set(Math.cos(a) * 0.25, 1, Math.sin(a) * 0.25).normalize();
      _emit.speed = c.veilSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.75;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 1.0;
      _emit.sizeVariance = 0.5;
      _emit.life = c.veilLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.25;
      _emit.tint = null;
      _emit.time = time;
      this.veil.emit(veilCount, _emit);
    }

    const starCount = Math.round(this.starEmitter.tick(dt, c.starRate * scale) * g.particleCount);
    if (starCount > 0) {
      const a = rand() * TAU;
      const seat = R * c.starSeat * Math.sqrt(rand());
      _pos.set(_hub.x + Math.cos(a) * seat, randRange(0.1, R * c.domeHeight * 0.7), _hub.z + Math.sin(a) * seat);
      _emit.position = _pos;
      _emit.radius = R * 0.1;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.starSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.75;
      _emit.life = c.starLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.stars.emit(starCount, _emit);
    }
  }

  onSpawn(): void {
    this.veilEmitter.reset();
    this.starEmitter.reset();
    this.seed = rand() * 100;
    this.floorField.setVisible(true);
    this.syncNight();
  }

  onTravel(_dt: number): void {
    this.syncNight();
    this.pointAt(this.u, this.position);
    this.position.y = settings.nightfall.lightHeight * 0.5;
  }

  onImpact(): void {
    const c = settings.nightfall;
    const g = settings.global;
    this.ctx.flash.trigger(getColor(c.colorFall), c.castDim * g.explosionIntensity);
    this.ctx.shake.add(c.sealShake * g.explosionIntensity * g.cameraShake);
  }

  onFade(dt: number, _t: number): void {
    const c = settings.nightfall;
    this.syncNight();
    this.hubPoint(this.position);
    this.position.y = c.lightHeight;

    const seal = this.seal();
    this.nightFx(dt, this.domeFade() * (0.4 + 0.6 * seal));
    this.ctx.shake.rumble((seal > 0.995 ? c.holdRumble : c.rumble) * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.dome.setFade(0);
    this.floorField.setVisible(false);
  }

  dispose(): void {
    this.dome.dispose();
    this.floorField.dispose();
    super.dispose();
  }
}
