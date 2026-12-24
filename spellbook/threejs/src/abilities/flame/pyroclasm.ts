// Pyroclasm (the reference's abilities/flame/PyroclasmAbility.js): a dome of hot ash that forms
// over the circle, contracts and stands up, holds, then lets go as a low surge that scours the
// floor. One raymarched dome is the ash, a heat column shimmers over it, and the burn on the floor
// is drawn by the surge's own front.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { DistortionFacing, DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();

const _scour = groundFieldParams();

const _haze: DistortionParams = {};

export default class Pyroclasm extends Ability {
  private hull!: VolumeHull;
  private haze!: DistortionField;
  private scour!: GroundField;
  private embers!: ParticleSystem;
  private pall!: ParticleSystem;
  private grit!: ParticleSystem;
  private emberEmitter!: RateEmitter;
  private pallEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;
  private seed = 0;
  private collapsed = false;
  private blasted = false;

  createShaders() {
    this.hull = new VolumeHull({
      hull: HullShape.DOME,
      medium: Medium.ASH,
      prefix: "ash",
      maxSteps: 56,
      renderOrder: 12,
    });
    this.group.add(this.hull.mesh);

    this.haze = new DistortionField({
      mode: DistortionMode.HEAT,
      facing: DistortionFacing.UPRIGHT,
      name: "pyroclasm.heat",
    });
    this.group.add(this.haze.object3D);
    this.shapes.push(...this.haze.shapes);

    this.scour = new GroundField(this.group, {
      mode: GroundMode.SCOUR,
      additive: false,
      name: "pyroclasm.scour",
    });
    this.scour.setVisible(false);

    this.seed = 0;

    this.collapsed = false;
    this.blasted = false;
  }

  createParticles() {
    const particles = this.ctx.particles;
    this.embers = particles.get("pyroclasm.embers", {
      capacity: 2400,
      shape: ParticleShape.SOFT,
      additive: true,
      curl: true,
      softFade: 0.4,
    });
    this.embers.uniforms.uDrag.value = 1.1;
    this.embers.uniforms.uEndSize.value = 0.2;
    this.embers.uniforms.uSizeIn.value = 0.05;
    this.embers.uniforms.uFadeIn.value = 0.06;
    this.embers.uniforms.uFadeOut.value = 0.42;
    this.pall = particles.get("pyroclasm.pall", {
      capacity: 2000,
      shape: ParticleShape.SMOKE,
      additive: false,
      curl: true,
      softFade: 1.2,
    });
    this.pall.uniforms.uDrag.value = 1.9;
    this.pall.uniforms.uEndSize.value = 3.4;
    this.pall.uniforms.uSizeIn.value = 0.12;
    this.pall.uniforms.uFadeIn.value = 0.18;
    this.pall.uniforms.uFadeOut.value = 0.32;
    this.grit = particles.get("pyroclasm.grit", {
      capacity: 1600,
      shape: ParticleShape.CHIP,
      additive: false,
      lit: true,
      softFade: 0.25,
    });
    this.grit.uniforms.uDrag.value = 0.28;
    this.grit.uniforms.uEndSize.value = 0.75;
    this.grit.uniforms.uFadeOut.value = 0.72;

    this.emberEmitter = new RateEmitter();
    this.pallEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
  }

  get instanceCount() {
    return 3;
  }

  get impactDuration() {
    const c = settings.pyroclasm;
    return Math.max(0.1, (c.collapseTime + c.holdTime) * settings.global.lifetime);
  }

  get fadeDuration() {
    const c = settings.pyroclasm;
    return Math.max(0.1, c.blastTime + c.settleTime);
  }

  lightShimmer() {
    return 0.82 + 0.18 * Math.sin(this.age * 4.1) * Math.sin(this.age * 1.7);
  }

  /** 0 to 1 through the contraction. */
  private collapseBeat() {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase !== AbilityPhase.IMPACT) return 1;
    return saturate(this.impactTime / Math.max(0.02, settings.pyroclasm.collapseTime));
  }

  /** 0 to 1 through the blast front's run outward. */
  private blastBeat() {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / Math.max(0.02, settings.pyroclasm.blastTime));
  }

  /** 0 to 1 through the settle after it. */
  private settleBeat() {
    if (this.phase !== AbilityPhase.FADE) return 0;
    const c = settings.pyroclasm;
    return saturate((this.fadeTime - c.blastTime) / Math.max(0.05, c.settleTime));
  }

  /** How far the density has turned inside out, 0 to 1. */
  private invert() {
    return Easing.outCubic(this.blastBeat());
  }

  private fadeAmount() {
    if (this.phase !== AbilityPhase.FADE) return 1;
    return 1 - Easing.inQuad(this.settleBeat());
  }

  /** The middle of the footprint. */
  private centrePoint(out: THREE.Vector3) {
    return this.pointAt(1, out).setY(0);
  }

  private handPoint(out: THREE.Vector3) {
    const c = settings.pyroclasm;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward);
    out.y = c.handHeight;
    return out;
  }

  /** The ash's radius on the floor now, in metres. */
  private ashRadius() {
    const c = settings.pyroclasm;
    const R = Math.max(0.05, c.zoneRadius);
    if (this.phase === AbilityPhase.FADE) {
      return R * lerp(c.collapseRadius, c.blastSpread, Easing.outCubic(this.blastBeat()));
    }
    return R * lerp(c.formSpread, c.collapseRadius, Easing.inOutCubic(this.collapseBeat()));
  }

  /** Its height: it stands up as it narrows and runs low once it lets go. */
  private ashHeight() {
    const c = settings.pyroclasm;
    const R = Math.max(0.05, c.zoneRadius);
    if (this.phase === AbilityPhase.FADE) {
      return R * lerp(c.compressHeight, c.blastHeight, Easing.outCubic(this.blastBeat()));
    }
    return R * lerp(c.formHeight, c.compressHeight, Easing.inOutCubic(this.collapseBeat()));
  }

  /** How far the char reaches: a seat under the dome, then the surge's own skirt. */
  private charFront() {
    const c = settings.pyroclasm;
    const seat = Math.max(0.05, c.zoneRadius) * c.charSeat;
    return this.phase === AbilityPhase.FADE ? Math.max(seat, this.ashRadius()) : seat;
  }

  private yaw() {
    return Math.atan2(this.direction.x, this.direction.z);
  }

  onSpawn() {
    this.emberEmitter.reset();
    this.pallEmitter.reset();
    this.gritEmitter.reset();

    this.collapsed = false;
    this.blasted = false;
    this.seed = rand() * 100;

    this.scour.setVisible(false);
    this.sync(1);
    this.muzzleFx();
  }

  private sync(fade: number) {
    this.centrePoint(_centre);
    this.syncVolume(fade);
    this.syncHaze(fade);
    this.syncScour(fade);
    this.syncParticles();
  }

  /** The dome, and what the inversion changes over its block's values. */
  private syncVolume(fade: number) {
    const c = settings.pyroclasm;
    const g = settings.global;
    const travelling = this.phase === AbilityPhase.TRAVEL;

    const radius = this.ashRadius();
    const height = this.ashHeight();
    const invert = this.invert();
    const margin = lerp(c.ashMargin, c.blastMargin, invert);

    // The medium's surface sits its margin inside the hull, so the hull is sized for the ash to come out at the radius asked for.
    const k = Math.max(1, c.hullSlack) / Math.max(0.2, 1 - margin);

    this.hull
      .place(_centre)
      .setSize(radius * k, height * k, radius * k)
      .setFade(travelling ? 0 : fade)
      .sync(c, g);
    const u = this.hull.material.uniforms;
    u.uHeightBias.value = lerp(c.ashHeightBias, c.blastHeightBias, invert);
    u.uDensityCurve.value = lerp(c.ashDensityCurve, c.blastDensityCurve, invert);
    u.uMargin.value = margin;
    u.uNoiseStrength.value *= lerp(1, c.blastErosion, invert);
    u.uDensity.value *= lerp(1, c.blastDensity, invert);
    u.uRise.value = lerp(c.ashRise, c.blastRise, invert) * g.noiseSpeed;
  }

  /** The heat standing over it: on the front while it travels, on the dome after. */
  private syncHaze(fade: number) {
    const c = settings.pyroclasm;
    const g = settings.global;
    const travelling = this.phase === AbilityPhase.TRAVEL;

    const radius = travelling ? Math.max(0.05, c.zoneRadius) * c.collapseRadius : this.ashRadius();
    const anchor = travelling ? this.position : _centre;
    this.haze.setAnchorXYZ(anchor.x, c.hazeLift, anchor.z);

    _haze.width = radius * c.hazeWidth * (travelling ? c.hazeTravel : 1);
    _haze.height = radius * c.hazeHeight;
    _haze.strength = c.hazeStrength;
    _haze.opacity = fade;
    _haze.seed = this.seed;
    _haze.frequency = c.hazeFrequency * g.noiseFrequency;
    _haze.speed = c.hazeSpeed * g.noiseSpeed;
    _haze.sourceBias = c.hazeSourceBias;
    _haze.spread = c.hazeSpread;
    _haze.vertical = c.hazeVertical;
    _haze.flicker = c.hazeFlicker;
    _haze.perspective = c.hazePerspective;
    _haze.perspectiveRef = c.hazePerspectiveRef;
    _haze.depthReject = c.hazeDepthReject;
    _haze.depthFade = c.hazeDepthFade;
    this.haze.update(_haze);
    this.haze.visible = fade > 0.01;
  }

  /** The floor, drawn by the front passing over it. */
  private syncScour(fade: number) {
    const c = settings.pyroclasm;
    const g = settings.global;
    const radius = Math.max(0.1, Math.max(0.05, c.zoneRadius) * c.scorchSpread);

    _scour.centre = _centre;
    _scour.yaw = this.yaw();
    _scour.height = c.scorchHeight;
    _scour.radius = radius;
    _scour.grow = saturate(this.charFront() / radius);
    _scour.recede = 0;
    _scour.fade = fade;
    _scour.seed = this.seed;

    _scour.edge = c.scorchEdge;
    _scour.ragged = c.scorchRagged;
    _scour.raggedScale = c.scorchRaggedScale;
    _scour.warp = c.scorchWarp;

    _scour.relief = c.scorchRelief;
    _scour.normalStep = c.scorchNormalStep;
    _scour.ambient = c.scorchAmbient;
    _scour.wrap = c.scorchWrap;
    _scour.specular = c.scorchSpecular;
    _scour.gloss = c.scorchGloss;
    _scour.parallax = c.scorchParallax;

    _scour.depth = c.scorchDepth;
    _scour.lift = c.scorchLift;
    _scour.arms = c.scorchArms;
    _scour.swirl = c.scorchSwirl;
    _scour.sharp = c.scorchSharp;
    _scour.detail = c.scorchDetail;
    _scour.speed = c.scorchTurn;

    _scour.additive = false;
    _scour.emissive = c.scorchEmissive;
    _scour.opacity = c.scorchOpacity;
    _scour.depthFade = c.scorchDepthFade;
    _scour.colorBase = c.colorScorchBase;
    _scour.colorEdge = c.colorScorchEdge;
    _scour.colorGlow = c.colorScorchGlow;
    _scour.colorDeep = c.colorScorchDeep;

    _scour.noiseStrength = g.noiseStrength;
    _scour.noiseFrequency = g.noiseFrequency;
    _scour.noiseSpeed = g.noiseSpeed;
    _scour.opacityScale = g.opacity;

    this.scour.update(_scour);
    this.scour.setVisible(this.phase !== AbilityPhase.TRAVEL && fade > 0.004);
  }

  private syncParticles() {
    const c = settings.pyroclasm;
    const g = settings.global;

    this.embers.setGradient(
      getColor(c.colorEmberA),
      getColor(c.colorEmberB),
      getColor(c.colorEmberC),
      getColor(c.colorEmberD)
    );
    this.embers.uniforms.uGravity.value.set(0, c.emberFall, 0);
    this.embers.uniforms.uSizeScale.value = c.emberSize * g.particleSize * 7;
    this.embers.uniforms.uLifeScale.value = c.emberLifetime * 0.5 * g.particleLifetime;
    this.embers.uniforms.uSpeedScale.value = g.particleSpeed;
    this.embers.uniforms.uOpacity.value = g.opacity;
    this.embers.uniforms.uGlow.value = c.emberGlow * g.glow;
    this.embers.uniforms.uTurbulence.value = c.emberTurbulence * g.turbulence;

    this.pall.setGradient(
      getColor(c.colorPallA),
      getColor(c.colorPallB),
      getColor(c.colorPallC),
      getColor(c.colorPallD)
    );
    this.pall.uniforms.uGravity.value.set(0, c.pallRise, 0);
    this.pall.uniforms.uSizeScale.value = c.pallSize * g.particleSize;
    this.pall.uniforms.uLifeScale.value = c.pallLifetime * 0.5 * g.particleLifetime;
    this.pall.uniforms.uSpeedScale.value = c.pallSpeed * g.particleSpeed;
    this.pall.uniforms.uOpacity.value = c.pallOpacity * g.opacity;
    this.pall.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.grit.setGradient(
      getColor(c.colorGritA),
      getColor(c.colorGritB),
      getColor(c.colorGritC),
      getColor(c.colorGritD)
    );
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;
  }

  /** The cough of hot ash at the caster's hand as the front leaves it. */
  private muzzleFx() {
    const c = settings.pyroclasm;
    const g = settings.global;

    this.handPoint(_pos);

    _emit.position = _pos;
    _emit.radius = 0.24;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.7).setY(0.5).normalize();
    _emit.speed = c.pallSpeed * 2.4;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.7;
    _emit.sizeVariance = 0.6;
    _emit.life = c.pallLifetime * 0.6;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.5;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.pall.emit(Math.round(14 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.35 * g.explosionIntensity;
  }

  /** Grit and ash thrown up under the front while it runs out. */
  private frontFx(dt: number) {
    const c = settings.pyroclasm;
    const g = settings.global;
    const time = frame.uTime.value;

    const gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate) * g.particleCount);
    if (gritCount > 0) {
      _emit.position = _pos.copy(this.position).setY(0.06);
      _emit.radius = Math.max(0.05, c.zoneRadius) * 0.12;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.45).setY(1).normalize();
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.8;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = time;
      this.grit.emit(gritCount, _emit);
    }

    const pallCount = Math.round(this.pallEmitter.tick(dt, c.pallRate * 0.35) * g.particleCount);
    if (pallCount > 0) {
      _emit.position = _pos.copy(this.position).setY(0.2);
      _emit.radius = Math.max(0.05, c.zoneRadius) * 0.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.pallSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.size = 0.6;
      _emit.sizeVariance = 0.5;
      _emit.life = c.pallLifetime * 0.7;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.time = time;
      this.pall.emit(pallCount, _emit);
    }
  }

  /** What the standing dome sheds: embers raining down inside it, pall leaking off its skirt, grit at its foot. */
  private domeFx(dt: number, scale: number) {
    const c = settings.pyroclasm;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = this.ashRadius();
    const height = this.ashHeight();

    const emberCount = Math.round(this.emberEmitter.tick(dt, c.emberRate * scale) * g.particleCount);
    if (emberCount > 0) {
      const a = rand() * TAU;
      const r = radius * c.emberInset * Math.sqrt(rand());
      _pos.set(_centre.x + Math.cos(a) * r, height * c.emberCeiling * rand(), _centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.1;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.emberSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.7;
      _emit.life = c.emberLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.embers.emit(emberCount, _emit);
    }

    const pallCount = Math.round(this.pallEmitter.tick(dt, c.pallRate * scale) * g.particleCount);
    if (pallCount > 0) {
      const a = rand() * TAU;
      const r = radius * randRange(0.78, 1.04);
      _pos.set(_centre.x + Math.cos(a) * r, randRange(0.05, 0.45) * height, _centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.16;
      _emit.direction = _dir.set(Math.cos(a), 0.32, Math.sin(a)).normalize();
      _emit.speed = c.pallSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.75;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.95;
      _emit.sizeVariance = 0.5;
      _emit.life = c.pallLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.tint = null;
      _emit.time = time;
      this.pall.emit(pallCount, _emit);
    }

    const gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate * scale) * g.particleCount);
    if (gritCount > 0) {
      const a = rand() * TAU;
      const r = radius * randRange(0.6, 1.02);
      _pos.set(_centre.x + Math.cos(a) * r, 0.05, _centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.1;
      _emit.direction = _dir.set(Math.cos(a) * 0.7, 1, Math.sin(a) * 0.7).normalize();
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.7;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = time;
      this.grit.emit(gritCount, _emit);
    }
  }

  /** The contraction bottoms out: a compressed thump, no spread. */
  private collapseFx() {
    const c = settings.pyroclasm;
    const g = settings.global;

    _pos.copy(_centre).setY(this.ashHeight() * 0.4);
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.15,
      endRadius: c.burstSize * 0.55 * g.explosionIntensity,
      life: 0.5,
      intensity: c.burstIntensity,
      opacity: 0.6,
      fresnel: 1.7,
      displace: 0.7,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.collapseFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.7 * g.explosionIntensity;
  }

  /** The moment it lets go. */
  private blastFx() {
    const c = settings.pyroclasm;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = Math.max(0.05, c.zoneRadius);

    _pos.copy(_centre).setY(radius * c.blastHeight * 0.5);
    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.blastBurstSize * 0.2,
      endRadius: c.blastBurstSize * g.explosionIntensity,
      life: 0.9,
      intensity: c.blastBurstIntensity,
      opacity: 0.85,
      fresnel: 1.4,
      displace: 0.75,
      squash: 0.55,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _centre, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.75,
      width: 0.05,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    _pos.copy(_centre).setY(radius * c.blastHeight * 0.45);
    _emit.position = _pos;
    _emit.radius = radius * c.collapseRadius;
    _emit.direction = _dir.set(0, 0.55, 0);
    _emit.speed = c.emberSpeed * 5.5;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.8;
    _emit.life = c.emberLifetime * 1.3;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.embers.emit(Math.round(c.emberBurst * g.particleCount), _emit);

    _emit.speed = c.pallSpeed * 4.5;
    _emit.spread = 1.0;
    _emit.size = 1.4;
    _emit.life = c.pallLifetime * 1.25;
    _emit.spin = 0.6;
    this.pall.emit(Math.round(c.pallBurst * g.particleCount), _emit);

    _pos.copy(_centre).setY(0.1);
    _emit.position = _pos;
    _emit.radius = radius * c.collapseRadius * 1.2;
    _emit.direction = _dir.set(0, 0.75, 0);
    _emit.speed = c.gritSpeed * 2.4;
    _emit.spread = 1.0;
    _emit.size = 0.13;
    _emit.life = c.gritLifetime * 1.3;
    _emit.spin = 11;
    this.grit.emit(Math.round(c.gritBurst * g.particleCount), _emit);

    this.ctx.shake.add(c.blastShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.blastFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.8 * g.explosionIntensity;
  }

  onTravel(dt: number) {
    this.sync(1);
    this.position.y = 0.4;

    this.frontFx(dt);
    this.ctx.shake.rumble(settings.pyroclasm.rumble * 0.5 * settings.global.cameraShake, dt);
  }

  /** The front arrives: the dome snaps into being at the full footprint. */
  onImpact() {
    const c = settings.pyroclasm;
    const g = settings.global;

    this.centrePoint(_centre);

    _pos.copy(_centre).setY(Math.max(0.05, c.zoneRadius) * c.formHeight * 0.35);
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.8,
      intensity: c.burstIntensity,
      opacity: 0.7,
      fresnel: 1.5,
      displace: 0.65,
      squash: 0.6,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.9 * g.explosionIntensity;
  }

  onFade(dt: number, _t: number) {
    const c = settings.pyroclasm;
    this.centrePoint(_centre);
    if (!this.collapsed && this.collapseBeat() >= 1) {
      this.collapsed = true;
      this.collapseFx();
    }
    if (!this.blasted && this.phase === AbilityPhase.FADE) {
      this.blasted = true;
      this.blastFx();
    }

    const fade = this.fadeAmount();
    this.sync(fade);
    this.position.copy(_centre);
    this.position.y = this.ashHeight() * saturate(c.lightHeight);

    this.domeFx(dt, fade * (this.phase === AbilityPhase.FADE ? 0.55 : 1));
    this.ctx.shake.rumble(c.rumble * fade * settings.global.cameraShake, dt);
  }

  onDestroy() {
    this.collapsed = false;
    this.blasted = false;
    this.haze.visible = false;
    this.hull.setFade(0);
    this.scour.setVisible(false);
  }

  dispose() {
    this.hull.dispose();
    this.haze.dispose();
    this.scour.dispose();
    super.dispose();
  }
}
