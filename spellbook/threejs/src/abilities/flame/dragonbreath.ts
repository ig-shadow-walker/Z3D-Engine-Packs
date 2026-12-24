// Wyrm's Breath (the reference's abilities/flame/DragonbreathAbility.js): a cone of flame out of
// the caster's hand. One raymarched cone is the breath, a fan of filaments are the tongues licking
// out past its mouth, and a rut burnt into the floor follows the front.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { FilamentPaths, filamentLook } from "../../vfx/filament_paths";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";

const TAU = Math.PI * 2;

/** Force samples the burn keeps along its track. */
const CONTACTS = 20;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _apex = new THREE.Vector3();
const _mouth = new THREE.Vector3();
const _from = new THREE.Vector3();
const _to = new THREE.Vector3();
const _fwd = new THREE.Vector3();
const _right = new THREE.Vector3();
const _localUp = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _basis = new THREE.Matrix4();
const _burn = groundFieldParams();
const _look = filamentLook();

export default class Dragonbreath extends Ability {
  private hull!: VolumeHull;
  private scorch!: GroundField;
  private tongues!: FilamentPaths;
  private embers!: ParticleSystem;
  private drips!: ParticleSystem;
  private smoke!: ParticleSystem;
  private emberEmitter!: RateEmitter;
  private dripEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  private shellEmitter!: RateEmitter;
  private seed = 0;
  private contactDistance = 0;

  createShaders(): void {
    this.hull = new VolumeHull({ hull: HullShape.CONE, medium: Medium.FLAME, prefix: "flame", maxSteps: 56, renderOrder: 12 });
    this.group.add(this.hull.mesh);

    this.scorch = new GroundField(this.group, { mode: GroundMode.RUT, marks: CONTACTS, additive: false, name: "dragonbreath.burn" });
    this.scorch.setVisible(false);

    this.tongues = new FilamentPaths(this.group, { samples: 56, capacity: 24, renderOrder: 13 });
    this.tongues.visible = false;

    this.seed = 0;
    this.contactDistance = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Sparks blown out of the mouth.
    this.embers = particles.get("dragonbreath.embers", { capacity: 3000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.embers.uniforms.uDrag.value = 1.5;
    this.embers.uniforms.uEndSize.value = 0.22;
    this.embers.uniforms.uSizeIn.value = 0.03;
    this.embers.uniforms.uFadeIn.value = 0.04;
    this.embers.uniforms.uFadeOut.value = 0.45;

    // Burning drops falling off the underside.
    this.drips = particles.get("dragonbreath.drips", { capacity: 1200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.35 });
    this.drips.uniforms.uDrag.value = 0.9;
    this.drips.uniforms.uEndSize.value = 0.28;
    this.drips.uniforms.uSizeIn.value = 0.06;
    this.drips.uniforms.uFadeIn.value = 0.07;
    this.drips.uniforms.uFadeOut.value = 0.5;

    // Smoke off the burnt floor.
    this.smoke = particles.get("dragonbreath.smoke", { capacity: 2000, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.smoke.uniforms.uDrag.value = 1.8;
    this.smoke.uniforms.uEndSize.value = 3.1;
    this.smoke.uniforms.uSizeIn.value = 0.12;
    this.smoke.uniforms.uFadeIn.value = 0.16;
    this.smoke.uniforms.uFadeOut.value = 0.3;

    this.emberEmitter = new RateEmitter();
    this.dripEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
    this.shellEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.tongues.liveCount;
  }
  get impactDuration(): number {
    return Math.max(0.1, settings.dragonbreath.sustainTime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.05, settings.dragonbreath.fadeTime);
  }
  lightShimmer(): number {
    return 0.88 + 0.12 * Math.sin(this.age * 17.3) * Math.sin(this.age * 6.1);
  }

  /** 0 to 1 through the fade: the breath guttering out. */
  private gutter(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / Math.max(0.05, settings.dragonbreath.fadeTime));
  }

  private fadeAmount(): number {
    return 1 - Easing.inQuad(this.gutter());
  }

  /** How far down the cast's line the mouth of the cone is, as a share of its length. */
  private reachFraction(): number {
    const c = settings.dragonbreath;
    if (this.phase === AbilityPhase.TRAVEL) return this.u * c.reach;
    if (this.phase !== AbilityPhase.FADE) return c.reach;
    return c.reach * lerp(1, c.dieback, Easing.inQuad(this.gutter()));
  }

  /** The caster's hand: the cone's apex. */
  private apexPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.dragonbreath;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** The middle of the cone's far end. */
  private mouthPoint(out: THREE.Vector3): THREE.Vector3 {
    this.pointAt(this.reachFraction(), out);
    out.y = settings.dragonbreath.endHeight;
    return out;
  }

  private axisPoint(f: number, out: THREE.Vector3): THREE.Vector3 {
    this.apexPoint(_apex);
    this.mouthPoint(_mouth);
    return out.copy(_apex).lerp(_mouth, f);
  }

  private span(): number {
    this.apexPoint(_apex);
    this.mouthPoint(_mouth);
    return Math.max(0.05, _apex.distanceTo(_mouth));
  }

  private mouthRadius(): number {
    return this.span() * settings.dragonbreath.coneFlare;
  }

  /** Turns the cone so its +z runs from the hand to the mouth. */
  private placeCone(): void {
    const mesh = this.hull.mesh;
    _fwd.subVectors(_mouth, _apex);
    const span = _fwd.length();
    if (span < 1e-4) _fwd.copy(this.direction);
    else _fwd.divideScalar(span);

    _right.crossVectors(_up, _fwd);
    if (_right.lengthSq() < 1e-8) _right.copy(this.side);
    _right.normalize();
    _localUp.crossVectors(_fwd, _right).normalize();

    _basis.makeBasis(_right, _localUp, _fwd);
    mesh.quaternion.setFromRotationMatrix(_basis);
    mesh.position.copy(_apex);
    mesh.updateMatrix();
  }

  private yaw(): number {
    return Math.atan2(this.direction.x, this.direction.z);
  }

  onSpawn(): void {
    this.emberEmitter.reset();
    this.dripEmitter.reset();
    this.smokeEmitter.reset();
    this.shellEmitter.reset();
    this.contactDistance = 0;
    this.scorch.clearMarks();

    this.seed = rand() * 100;

    this.scorch.setVisible(false);
    this.sync(1);
    this.muzzleFx();
  }

  private sync(fade: number): void {
    this.apexPoint(_apex);
    this.mouthPoint(_mouth);
    this.syncVolume(fade);
    this.syncTongues(fade);
    this.syncBurn(fade);
    this.syncParticles();
  }

  private syncVolume(fade: number): void {
    const c = settings.dragonbreath;
    const g = settings.global;
    const span = Math.max(0.05, _apex.distanceTo(_mouth));

    // The hull is drawn slack around the flame, which is cut back inside it by its margin.
    const k = Math.max(1, c.coneSlack) / Math.max(0.2, 1 - c.flameMargin);
    const half = span * c.coneFlare;

    this.placeCone();
    this.hull
      .setSize(half * k, half * c.coneSquash * k, span * k)
      .setFade(fade)
      .sync(c, g);
  }

  private syncTongues(fade: number): void {
    const c = settings.dragonbreath;
    const g = settings.global;
    const span = Math.max(0.05, _apex.distanceTo(_mouth));
    const role = this.tongues.role(0);

    _from.copy(_apex).lerp(_mouth, c.tongueStart);
    _to.copy(_apex).lerp(_mouth, c.tongueOvershoot);

    role.count = Math.max(0, Math.round(c.tongueCount));
    role.line(_from, _to, c.tongueSag, c.tongueNear, span * c.coneFlare * c.tongueFan, c.tongueSpreadCurve, c.tongueTwist, c.tongueTwistSpeed, c.tongueConverge);
    role.style(c.tongueKink, c.tongueWidthScale, c.tongueDim, c.tongueGroundDamp);
    role.ends(c.tongueFadeStart, c.tongueFadeEnd, c.tongueTaperStart, c.tongueTaperEnd);

    const lick = c.tongueLickBase + c.tongueLickDepth * Math.sin(this.age * c.tongueLickSpeed * TAU);
    const drawn = this.phase === AbilityPhase.TRAVEL ? Math.min(this.u, lick) : lick;
    role.draw(drawn, c.tongueTipLength, c.tongueFloor, c.tongueTipGlow);

    _look.width = c.tongueWidth;
    _look.glowWidth = c.tongueGlowWidth;
    _look.glowOpacity = c.tongueGlowOpacity;
    _look.jitter = c.tongueJitter;
    _look.jitterScale = c.tongueJitterScale;
    _look.octaves = c.tongueOctaves;
    _look.jitterFalloff = c.tongueJitterFalloff;
    _look.crawl = c.tongueCrawl;
    _look.pinch = c.tonguePinch;
    _look.restrike = c.tongueRestrike;
    _look.flicker = c.tongueFlicker;
    _look.flickerSpeed = c.tongueFlickerSpeed;
    _look.strandFlash = c.tongueStrandFlash;
    _look.coreSharp = c.tongueCoreSharp;
    _look.glowFalloff = c.tongueGlowFalloff;
    _look.softFade = c.tongueSoftFade;
    _look.opacity = c.tongueOpacity;
    _look.glow = c.tongueGlow;
    _look.colorCore = c.colorTongueCore;
    _look.colorInner = c.colorTongueInner;
    _look.colorOuter = c.colorTongueOuter;
    _look.colorHalo = c.colorTongueHalo;
    _look.randomness = g.randomness;
    _look.noiseStrength = g.noiseStrength;
    _look.noiseFrequency = g.noiseFrequency;
    _look.noiseSpeed = g.noiseSpeed;
    _look.opacityScale = g.opacity;
    _look.glowScale = g.glow;

    this.tongues.sync(_look, fade, this.seed);
    this.tongues.visible = fade > 0.01 && role.count > 0;
  }

  private syncBurn(fade: number): void {
    const c = settings.dragonbreath;
    const g = settings.global;

    // The track runs from under the hand to where the breath reaches at full stretch.
    const full = Math.max(0.3, this.length * c.reach - c.handForward);
    const now = Math.max(0, this.length * this.reachFraction() - c.handForward);

    _pos.set(_apex.x, 0, _apex.z);
    _burn.centre = _pos;
    _burn.yaw = this.yaw();
    _burn.height = c.scorchHeight;
    _burn.length = full;
    _burn.progress = saturate(now / full);
    _burn.fade = fade;
    _burn.seed = this.seed;

    _burn.edge = c.scorchEdge;
    _burn.raggedScale = c.scorchRaggedScale;

    _burn.relief = c.scorchRelief;
    _burn.normalStep = c.scorchNormalStep;
    _burn.ambient = c.scorchAmbient;
    _burn.wrap = c.scorchWrap;
    _burn.specular = c.scorchSpecular;
    _burn.gloss = c.scorchGloss;
    _burn.parallax = c.scorchParallax;

    _burn.width = Math.max(0.05, this.mouthRadius() * c.scorchWidth);
    _burn.depth = c.scorchDepth;
    _burn.lift = c.scorchLift;
    _burn.thickness = c.scorchThickness;
    _burn.seam = c.scorchSeam;
    _burn.cell = c.scorchCell;
    _burn.swirl = c.scorchWander;
    _burn.sharp = c.scorchSharp;
    _burn.detail = c.scorchDetail;

    _burn.additive = false;
    _burn.emissive = c.scorchEmissive;
    _burn.opacity = c.scorchOpacity;
    _burn.depthFade = c.scorchDepthFade;
    _burn.colorBase = c.colorScorchBase;
    _burn.colorEdge = c.colorScorchEdge;
    _burn.colorGlow = c.colorScorchGlow;
    _burn.colorDeep = c.colorScorchDeep;

    _burn.noiseStrength = g.noiseStrength;
    _burn.noiseFrequency = g.noiseFrequency;
    _burn.noiseSpeed = g.noiseSpeed;
    _burn.opacityScale = g.opacity;

    this.scorch.update(_burn);
    this.scorch.setVisible(fade > 0.004 && _burn.progress > 0.002);
  }

  private syncParticles(): void {
    const c = settings.dragonbreath;
    const g = settings.global;

    this.embers.setGradient(getColor(c.colorEmberA), getColor(c.colorEmberB), getColor(c.colorEmberC), getColor(c.colorEmberD));
    this.embers.uniforms.uGravity.value.set(0, c.emberGravity, 0);
    this.embers.uniforms.uSizeScale.value = c.emberSize * g.particleSize * 7;
    this.embers.uniforms.uLifeScale.value = c.emberLifetime * 0.5 * g.particleLifetime;
    this.embers.uniforms.uSpeedScale.value = g.particleSpeed;
    this.embers.uniforms.uOpacity.value = g.opacity;
    this.embers.uniforms.uGlow.value = c.emberGlow * g.glow;
    this.embers.uniforms.uStretch.value = c.emberStretch;
    this.embers.uniforms.uTurbulence.value = 0.3 * g.turbulence;

    this.drips.setGradient(getColor(c.colorDripA), getColor(c.colorDripB), getColor(c.colorDripC), getColor(c.colorDripD));
    this.drips.uniforms.uGravity.value.set(0, c.dripGravity, 0);
    this.drips.uniforms.uSizeScale.value = c.dripSize * g.particleSize * 7;
    this.drips.uniforms.uLifeScale.value = c.dripLifetime * 0.5 * g.particleLifetime;
    this.drips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.drips.uniforms.uOpacity.value = g.opacity;
    this.drips.uniforms.uGlow.value = c.dripGlow * g.glow;
    this.drips.uniforms.uTurbulence.value = c.dripTurbulence * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.35 * g.turbulence;
  }

  /** Posts the force samples the burn is drawn from, one each step the front covers. */
  private postContacts(): void {
    const c = settings.dragonbreath;
    const full = Math.max(0.3, this.length * c.reach - c.handForward);
    const step = Math.max(1 / Math.max(0.05, c.markRate), full / (CONTACTS - 1));
    const time = frame.uTime.value;

    while (this.front - this.contactDistance >= step) {
      this.contactDistance += step;
      const s = saturate((this.contactDistance - c.handForward) / full);
      this.scorch.mark(0, s, time, lerp(c.markNear, 1, s));
    }
  }

  /** The flash at the hand as the breath starts. */
  private muzzleFx(): void {
    const c = settings.dragonbreath;
    const g = settings.global;

    this.apexPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.muzzleSize * 0.25,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.4,
      intensity: c.muzzleIntensity,
      opacity: 0.8,
      fresnel: 1.4,
      displace: 0.6,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _emit.position = _pos;
    _emit.radius = 0.16;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.emberSpeed * 1.2;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.18;
    _emit.sizeVariance = 0.7;
    _emit.life = c.emberLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.embers.emit(Math.round(30 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  /** What the breath throws off while it burns: embers out of the mouth, drips of fire off its
   * underside, smoke off the burn, and fireballs rolling at the mouth. */
  private breathFx(dt: number, scale: number): void {
    const c = settings.dragonbreath;
    const g = settings.global;
    const time = frame.uTime.value;
    const span = this.span();
    const mouthRadius = this.mouthRadius();

    const emberCount = Math.round(this.emberEmitter.tick(dt, c.emberRate * scale) * g.particleCount);
    if (emberCount > 0) {
      this.axisPoint(randRange(0.6, 1.0), _pos);
      _emit.position = _pos;
      _emit.radius = mouthRadius * 0.65;
      _emit.direction = _dir.subVectors(_mouth, _apex).normalize();
      _emit.speed = c.emberSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = c.emberSpread;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.16;
      _emit.sizeVariance = 0.7;
      _emit.life = c.emberLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.embers.emit(emberCount, _emit);
    }

    const dripCount = Math.round(this.dripEmitter.tick(dt, c.dripRate * scale) * g.particleCount);
    if (dripCount > 0) {
      const f = randRange(c.dripSeat * 0.6, c.dripSeat * 1.25);
      this.axisPoint(f, _pos);
      _pos.y -= span * c.coneFlare * f * c.coneSquash * 0.7;
      _emit.position = _pos;
      _emit.radius = mouthRadius * f * 0.5;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.dripSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.7;
      _emit.life = c.dripLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.drips.emit(dripCount, _emit);
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale) * g.particleCount);
    if (smokeCount > 0) {
      this.pointAt(randRange(0.05, 1) * this.reachFraction(), _pos).setY(0.18);
      _emit.position = _pos;
      _emit.radius = mouthRadius * c.scorchWidth;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.85;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }

    const shells = this.shellEmitter.tick(dt, c.mouthBurstRate * scale);
    for (let i = 0; i < shells; i++) {
      this.axisPoint(randRange(0.8, 1.05), _pos);
      this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
        radius: c.mouthBurstSize * 0.2,
        endRadius: c.mouthBurstSize * g.explosionIntensity,
        life: 0.55,
        intensity: c.mouthBurstIntensity,
        opacity: 0.45,
        fresnel: 1.5,
        displace: 0.7,
        squash: 0.75,
        colorA: getColor(c.colorBurstA),
        colorB: getColor(c.colorBurstB),
        colorC: getColor(c.colorBurstC),
      });
    }
  }

  onTravel(dt: number): void {
    const c = settings.dragonbreath;
    this.sync(1);
    this.postContacts();

    // The light rides inside the flame.
    this.axisPoint(saturate(c.lightSpan), this.position);

    this.breathFx(dt, this.u);
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.dragonbreath;
    const g = settings.global;

    this.postContacts();

    this.apexPoint(_apex);
    this.mouthPoint(_mouth);
    _pos.copy(_mouth);

    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.mouthBurstSize * 0.25,
      endRadius: c.mouthBurstSize * 1.6 * g.explosionIntensity,
      life: 0.8,
      intensity: c.mouthBurstIntensity * 1.4,
      opacity: 0.8,
      fresnel: 1.4,
      displace: 0.75,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.8 * g.explosionIntensity;
  }

  onFade(dt: number, _t: number): void {
    const c = settings.dragonbreath;
    const fade = this.fadeAmount();

    this.sync(fade);
    this.axisPoint(saturate(c.lightSpan), this.position);

    this.breathFx(dt, fade);
    this.ctx.shake.rumble(c.rumble * fade * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.contactDistance = 0;
    this.hull.setFade(0);
    this.tongues.clear();
    this.tongues.visible = false;
    this.scorch.clearMarks();
    this.scorch.setVisible(false);
  }

  dispose(): void {
    this.hull.dispose();
    this.tongues.dispose();
    this.scorch.dispose();
    super.dispose();
  }
}
