// Black Ice: a sheet of meltwater that freezes into a mirror (the reference's
// BlackIceAbility.js). Three layers off the floor: a pool of meltwater with a meniscus rim, the
// mirror, and a crust of ice plates at a third of an alpha. The freeze is one number going from
// 0 to 1: the mirror's blur sharpens, its ripple stops and its reflectivity rises; the thaw runs
// the same states backwards (`sharp = freeze × (1 − thaw)`), opening with the sheet cracking.
//
// Every beat is measured from the moment the front landed, and every metre is read from the live
// settings each frame.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, type GroundParams } from "../../vfx/ground_field";
import { Mirror, mirrorBudget, type MirrorParams } from "../../vfx/mirror";

const TAU = Math.PI * 2;

/** World up: the sheet's normal. */
const UP = new THREE.Vector3(0, 1, 0);

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();

export default class BlackIce extends Ability {
  private pool!: GroundField;
  private sheet!: Mirror;
  private crust!: GroundField;
  private mist!: ParticleSystem;
  private glints!: ParticleSystem;
  private spray!: ParticleSystem;
  private mistEmitter!: RateEmitter;
  private glintEmitter!: RateEmitter;
  private mirror: MirrorParams & { opacity: number } = { opacity: 0 };
  private poolPar: GroundParams = {};
  private crustPar: GroundParams = {};
  /** The zone centre, refreshed every frame. */
  private centre = new THREE.Vector3();
  /** Re-rolled each cast so two sheets don't freeze in the same pattern. */
  private seed = 0;
  /** The age the front landed, or -1. Every beat is measured from it. */
  private landedAt = -1;
  /** The crack the thaw opens with, once. */
  private cracked = false;

  createShaders(): void {
    // Bottom of the sandwich: the meltwater.
    this.pool = new GroundField(this.group, { mode: GroundMode.POOL, additive: false, renderOrder: 2, name: "BlackIce:pool" });

    // A floor sheet is never seen from underneath.
    this.sheet = new Mirror({ resolution: 384, renderOrder: 4, doubleSided: false, depthWrite: false, name: "BlackIce:sheet" });
    this.group.add(this.sheet.object3D);
    this.shapes.push(...this.sheet.shapes);

    // Top of the sandwich: the plate crust, at a third of an alpha.
    this.crust = new GroundField(this.group, { mode: GroundMode.PLATE, additive: false, renderOrder: 6, name: "BlackIce:crust" });

    this.poolPar = { centre: new THREE.Vector3() };
    this.crustPar = { centre: new THREE.Vector3() };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Cold fog over the sheet: not additive, so it occludes.
    this.mist = particles.get("blackice.mist", { capacity: 2200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.mist.uniforms.uDrag.value = 2.4;
    this.mist.uniforms.uEndSize.value = 3.2;
    this.mist.uniforms.uSizeIn.value = 0.12;
    this.mist.uniforms.uFadeIn.value = 0.2;
    this.mist.uniforms.uFadeOut.value = 0.34;

    // Crystals lighting up along the freeze front.
    this.glints = particles.get("blackice.glints", { capacity: 1800, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.glints.uniforms.uDrag.value = 1.6;
    this.glints.uniforms.uEndSize.value = 0.16;
    this.glints.uniforms.uSizeIn.value = 0.05;
    this.glints.uniforms.uFadeIn.value = 0.07;
    this.glints.uniforms.uFadeOut.value = 0.36;

    // Water flecks on the landing, ice flecks on the thaw.
    this.spray = particles.get("blackice.spray", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.spray.uniforms.uDrag.value = 0.35;
    this.spray.uniforms.uEndSize.value = 0.6;
    this.spray.uniforms.uFadeOut.value = 0.7;

    this.mistEmitter = new RateEmitter();
    this.glintEmitter = new RateEmitter();
  }

  /** The reference publishes the reflections rendered this frame here. */
  get instanceCount(): number {
    return this.sheet.visible ? mirrorBudget.rendered : 0;
  }
  get impactDuration(): number {
    return Math.max(0.1, settings.blackice.lifetime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.1, settings.blackice.thawTime);
  }
  /** Ice breathes: a slow cosine, never a stutter. */
  lightShimmer(): number {
    const c = settings.blackice;
    return 1 - c.lightPulse * (0.5 - 0.5 * Math.cos(this.age * c.lightPulseSpeed * TAU));
  }

  /** Seconds since the front landed, or -1 while it is still travelling. */
  private since(): number {
    return this.landedAt < 0 ? -1 : this.age - this.landedAt;
  }

  /** 0..1: the meltwater spreading to the full circle. */
  private flood(): number {
    const since = this.since();
    if (since < 0) return 0;
    return saturate(since / Math.max(0.02, settings.blackice.floodTime));
  }

  /** 0..1: the freeze, from open water to a mirror finish. */
  private freeze(): number {
    const c = settings.blackice;
    const since = this.since();
    if (since < 0) return 0;
    return saturate((since - c.freezeDelay) / Math.max(0.02, c.freezeTime));
  }

  /** 0..1: the sheet going back to water and away. */
  private thaw(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / Math.max(0.05, settings.blackice.thawTime));
  }

  /** 0..1: how sharp the reflection is. The thaw runs the freeze backwards through the same
   * states. */
  private sharpness(): number {
    return this.freeze() * (1 - this.thaw());
  }

  private fillMirror(): MirrorParams & { opacity: number } {
    const c = settings.blackice;
    const g = settings.global;
    const p = this.mirror;
    const sharp = this.sharpness();
    const thaw = this.thaw();

    const span = c.zoneRadius * c.sheetSpan * 2;
    p.width = span;
    p.height = span;
    // A disc, not a rectangle.
    p.corner = 1;
    p.edgeFade = c.sheetEdgeFade;
    p.seed = this.seed;

    p.roughness = lerp(c.roughWet, c.roughIce, sharp);
    p.blurRadius = c.blurRadius;
    p.blurTaps = c.blurTaps;
    p.roughStretch = c.roughStretch;

    p.reflectivity = lerp(c.reflectWet, c.reflectIce, sharp);
    p.fresnel = c.fresnel;
    p.fresnelPower = c.fresnelPower;

    // Ice doesn't ripple: this is what makes the freeze read as a phase change.
    p.ripple = c.ripple * (1 - sharp);
    p.rippleScale = c.rippleScale * g.noiseFrequency;
    p.rippleSpeed = c.rippleSpeed * g.noiseSpeed;

    p.opacity = c.sheetOpacity * g.opacity * this.flood() * (1 - thaw * thaw);
    p.resolution = c.resolution;
    p.priority = c.mirrorPriority;
    p.colorTint = c.colorTint;
    p.colorBase = c.colorSheet;
    return p;
  }

  /** The meltwater underneath. Its motion stops on the same term the reflection does. */
  private fillPool(): GroundParams {
    const c = settings.blackice;
    const g = settings.global;
    const p = this.poolPar;
    const wet = 1 - this.sharpness();

    p.centre!.copy(this.centre);
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.poolHeight;
    p.radius = c.zoneRadius * c.poolSpan;
    p.seed = this.seed;

    p.grow = this.flood();
    p.recede = this.thaw();
    p.fade = saturate(this.flood() * 4);

    p.edge = c.poolEdge;
    p.ragged = c.poolRagged;
    p.raggedScale = c.poolRaggedScale;
    p.warp = c.poolWarp;

    p.relief = c.poolRelief;
    p.normalStep = c.poolNormalStep;
    p.ambient = c.poolAmbient;
    p.wrap = c.poolWrap;
    p.specular = c.poolSpecular;
    p.gloss = c.poolGloss;
    p.parallax = c.poolParallax;

    p.cell = c.poolCell;
    p.thickness = c.poolThickness;
    p.lift = c.poolLift * (0.25 + 0.75 * wet);
    p.depth = c.poolDepth;
    p.detail = c.poolDetail;
    p.speed = c.poolSpeed * wet;
    p.flow = c.poolFlow * wet;
    p.windAngle = c.poolWind;

    p.additive = false;
    p.emissive = c.poolEmissive;
    p.opacity = c.poolOpacity;
    p.depthFade = c.poolDepthFade;
    p.colorBase = c.colorPoolBase;
    p.colorEdge = c.colorPoolEdge;
    p.colorGlow = c.colorPoolGlow;
    p.colorDeep = c.colorPoolDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
    return p;
  }

  /** The plate crust over the top. Its growth front is the freeze. */
  private fillCrust(): GroundParams {
    const c = settings.blackice;
    const g = settings.global;
    const p = this.crustPar;

    p.centre!.copy(this.centre);
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.crustHeight;
    p.radius = c.zoneRadius * c.crustSpan;
    p.seed = this.seed;

    p.grow = this.freeze();
    p.recede = this.thaw();
    p.fade = saturate(this.freeze() * 3);

    p.edge = c.crustEdge;
    p.ragged = c.crustRagged;
    p.raggedScale = c.crustRaggedScale;
    p.warp = c.crustWarp;

    p.relief = c.crustRelief;
    p.normalStep = c.crustNormalStep;
    p.ambient = c.crustAmbient;
    p.wrap = c.crustWrap;
    p.specular = c.crustSpecular;
    p.gloss = c.crustGloss;
    p.parallax = c.crustParallax;

    p.cell = c.crustCell;
    p.cellJitter = c.crustCellJitter;
    p.seam = c.crustSeam;
    p.thickness = c.crustThickness;
    p.lift = c.crustLift;
    p.detail = c.crustDetail;
    // The quad is yawed onto the cast: in its frame downrange is +Z.
    p.windAngle = 0;

    p.additive = false;
    p.emissive = c.crustEmissive;
    p.opacity = c.crustOpacity;
    p.depthFade = c.crustDepthFade;
    p.colorBase = c.colorCrustBase;
    p.colorEdge = c.colorCrustEdge;
    p.colorGlow = c.colorCrustGlow;
    p.colorDeep = c.colorCrustDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
    return p;
  }

  onSpawn(): void {
    this.mistEmitter.reset();
    this.glintEmitter.reset();
    this.landedAt = -1;
    this.cracked = false;
    this.seed = rand() * 100;

    this.sheet.visible = false;
    this.syncUniforms();
    this.syncFields();
  }

  /** The live settings into the three particle systems. */
  private syncUniforms(): void {
    const c = settings.blackice;
    const g = settings.global;

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = 0.3 * g.turbulence;

    this.glints.setGradient(getColor(c.colorGlintA), getColor(c.colorGlintB), getColor(c.colorGlintC), getColor(c.colorGlintD));
    this.glints.uniforms.uGravity.value.set(0, c.glintRise, 0);
    this.glints.uniforms.uSizeScale.value = c.glintSize * g.particleSize * 7;
    this.glints.uniforms.uLifeScale.value = c.glintLifetime * 0.5 * g.particleLifetime;
    this.glints.uniforms.uSpeedScale.value = c.glintSpeed * g.particleSpeed;
    this.glints.uniforms.uOpacity.value = g.opacity;
    this.glints.uniforms.uGlow.value = 0.85 * g.glow;
    this.glints.uniforms.uTurbulence.value = c.glintTurbulence * g.turbulence;

    this.spray.setGradient(getColor(c.colorSprayA), getColor(c.colorSprayB), getColor(c.colorSprayC), getColor(c.colorSprayD));
    this.spray.uniforms.uGravity.value.set(0, c.sprayGravity, 0);
    this.spray.uniforms.uSizeScale.value = c.spraySize * g.particleSize * 7;
    this.spray.uniforms.uLifeScale.value = c.sprayLifetime * 0.5 * g.particleLifetime;
    this.spray.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spray.uniforms.uOpacity.value = g.opacity;
  }

  /** Re-places and re-reads all three layers. The mirror shows only while its opacity does. */
  private syncFields(): void {
    const c = settings.blackice;
    this.pointAt(1, this.centre);

    this.pool.update(this.fillPool());
    this.crust.update(this.fillCrust());

    const mirror = this.fillMirror();
    // `along` is the cast heading, made square to the floor's normal.
    _pos.copy(this.centre).setY(c.sheetHeight);
    this.sheet.setPlacement(_pos, UP, this.direction);
    this.sheet.update(mirror);
    this.sheet.visible = mirror.opacity > 0.02;
  }

  /** Fog crawling over the sheet and crystals on the freeze front. `scale` thins it once the
   * sheet is only holding. */
  private sheetFx(dt: number, scale: number): void {
    const c = settings.blackice;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = c.zoneRadius * c.poolSpan;

    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale) * g.particleCount);
    if (mistCount > 0) {
      _pos.copy(this.centre).setY(0.1);
      _emit.position = _pos;
      _emit.radius = radius * this.flood();
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.mistSpeed;
      _emit.speedVariance = 0.8;
      // Nearly flat: cold fog lies down and creeps.
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.25;
      _emit.tint = null;
      _emit.time = time;
      this.mist.emit(mistCount, _emit);
    }

    const glintCount = Math.round(this.glintEmitter.tick(dt, c.glintRate * scale) * g.particleCount);
    if (glintCount > 0) {
      // On the front itself, not anywhere in the circle.
      const front = radius * this.freeze();
      const angle = rand() * TAU;
      const at = Math.max(0, front + randRange(-c.crustEdge, c.crustEdge));
      _pos.copy(this.centre);
      _pos.x += Math.cos(angle) * at;
      _pos.z += Math.sin(angle) * at;
      _pos.y = 0.08;
      _emit.position = _pos;
      _emit.radius = c.crustEdge * 0.6;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.glintSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 0.9;
      _emit.size = 0.06;
      _emit.sizeVariance = 0.6;
      _emit.life = c.glintLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.time = time;
      this.glints.emit(glintCount, _emit);
    }
  }

  onTravel(dt: number): void {
    const c = settings.blackice;
    this.syncUniforms();
    this.syncFields();
    // The light rides the front on its way out, then sits on the sheet.
    this.position.y = 0.35;
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.blackice;
    const g = settings.global;
    const time = frame.uTime.value;

    this.landedAt = this.age;
    this.pointAt(1, this.centre);
    _pos.copy(this.centre).setY(0.3);

    // The shell of freezing air over the landing.
    this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.8,
      intensity: c.burstIntensity,
      opacity: 0.7,
      fresnel: 1.5,
      displace: 0.4,
      squash: 0.45,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that runs out across the stone.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, this.centre, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.7,
      width: 0.05,
      intensity: 0.75,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // Water thrown off the landing.
    _emit.position = _pos;
    _emit.radius = c.zoneRadius * 0.4;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.spraySpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sprayLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 6;
    _emit.tint = null;
    _emit.time = time;
    this.spray.emit(Math.round(c.impactSpray * g.particleCount), _emit);

    _emit.radius = c.zoneRadius * 0.6;
    _emit.speed = c.mistSpeed * 2.4;
    _emit.spread = 1.0;
    _emit.size = 1.3;
    _emit.life = c.mistLifetime * 1.2;
    _emit.spin = 0.4;
    this.mist.emit(Math.round(c.impactMist * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.6 * g.explosionIntensity;

    this.syncUniforms();
    this.syncFields();
  }

  onFade(dt: number, t: number): void {
    // The thaw opens with the sheet cracking, once.
    if (this.phase === AbilityPhase.FADE && !this.cracked) {
      this.cracked = true;
      this.crackFx();
    }

    this.syncUniforms();
    this.syncFields();
    this.position.copy(this.centre);
    this.position.y = 0.25;

    // The fog thickens as the ice gives its cold up, and thins out with it.
    const boil = t <= 1 ? 0.75 : 1.1 * (1 - this.thaw());
    this.sheetFx(dt, boil);
  }

  /** The sheet letting go: ice flecks off the whole disc. */
  private crackFx(): void {
    const c = settings.blackice;
    const g = settings.global;

    _pos.copy(this.centre).setY(0.1);
    _emit.position = _pos;
    _emit.radius = c.zoneRadius * c.crustSpan * 0.8;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.spraySpeed * 0.7;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.75;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sprayLifetime * 1.3;
    _emit.lifeVariance = 0.55;
    _emit.spin = 8;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.spray.emit(Math.round(c.thawSpray * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * 0.5 * g.explosionIntensity * g.cameraShake);
  }

  onDestroy(): void {
    this.sheet.visible = false;
    this.landedAt = -1;
    this.cracked = false;
    this.pool.update(this.fillPool());
    this.crust.update(this.fillCrust());
  }

  dispose(): void {
    this.sheet.dispose();
    this.pool.dispose();
    this.crust.dispose();
    super.dispose();
  }
}
