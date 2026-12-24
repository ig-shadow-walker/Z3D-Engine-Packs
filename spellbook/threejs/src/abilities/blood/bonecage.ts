// Bone Cage: a call runs out to a circle, a ring of ribs comes up through the floor rim first,
// lays over into a dome, stands, then withers and goes back under (the reference's
// BonecageAbility.js). Dry bone lit by the scene: no glow, chips and dust that aren't additive,
// and a broken floor where each rib came through.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { boneMaterial, createBoneRibGeometry, setBoneWither, syncBone, type BoneRibShape } from "../../materials/bone_rib";
import { Easing, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams, type GroundParams } from "../../vfx/ground_field";
import { GrowthEmerge, GrowthField, GrowthLayout, growthParams } from "../../vfx/growth_field";

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hand = new THREE.Vector3();

export default class Bonecage extends Ability {
  private ribs!: GrowthField;
  private ribShape: Required<BoneRibShape> = { ribSides: 7, ribRings: 12, ribFlatten: 0.44, ribTwist: 0.18, ribGroove: 0.3, ribHead: 1.05, ribNeck: 0.52, ribShaft: 0.7, ribTaper: 0.1, ribKnuckle: 0.2, ribWarp: 0.28 };
  private ribParams = growthParams();
  /** The broken floor: a crater where each rib came through. */
  private ground!: GroundField;
  private floorParams: GroundParams = groundFieldParams();
  private grit!: ParticleSystem;
  private dust!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private centre = new THREE.Vector3();
  /** Seconds since the call landed. */
  private riseTime = 0;
  private seed = 0;

  createShaders(): void {
    this.ribs = new GrowthField(this.group, {
      geometry: createBoneRibGeometry,
      material: boneMaterial(),
      shape: this.ribShape,
      variants: 3,
      capacity: 288,
      renderOrder: 2,
      castShadow: true,
      receiveShadow: true,
    });
    this.ribs.onBreach = (_index, position, radius, height) => this.onBreach(position, radius, height);

    this.ribParams.layout = GrowthLayout.ZONE;
    this.ribParams.emerge = GrowthEmerge.PUSH;
    this.ribParams.centre = new THREE.Vector3();
    this.ribParams.origin = new THREE.Vector3();
    this.ribParams.direction = new THREE.Vector3(0, 0, 1);
    this.ribParams.side = new THREE.Vector3(1, 0, 0);

    this.ground = new GroundField(this.group, { mode: GroundMode.POCK, marks: 16, additive: false, depthTest: true, renderOrder: 6, name: "BonecageFloor" });
    this.floorParams.centre = new THREE.Vector3();
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Chips of flagstone, lit by the scene.
    this.grit = particles.get("bonecage.grit", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.3;
    this.grit.uniforms.uEndSize.value = 0.7;
    this.grit.uniforms.uFadeOut.value = 0.65;

    // Bone dust: pale, not additive.
    this.dust = particles.get("bonecage.dust", { capacity: 1100, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.dust.uniforms.uDrag.value = 2.2;
    this.dust.uniforms.uEndSize.value = 2.6;
    this.dust.uniforms.uSizeIn.value = 0.16;
    this.dust.uniforms.uFadeIn.value = 0.2;
    this.dust.uniforms.uFadeOut.value = 0.35;

    this.dustEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.ribs.count;
  }
  get impactDuration(): number {
    const c = settings.bonecage;
    return Math.max(0.2, (c.raiseTime + c.closeTime + c.holdTime) * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.2, settings.bonecage.crumbleTime);
  }
  get radius(): number {
    return Math.max(0.1, settings.bonecage.zoneRadius);
  }
  /** The cage smothers its light as it shuts. */
  lightShimmer(): number {
    const c = settings.bonecage;
    return 1 - saturate(c.lightSmother) * this.closure();
  }

  /** The middle of the cage, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** The casting hand. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.bonecage;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** 0..1: the ring coming up. */
  private raise(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    return saturate(this.riseTime / Math.max(0.05, settings.bonecage.raiseTime));
  }

  /** 0..1: the ribs laying over into a dome. */
  private closure(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    const c = settings.bonecage;
    return Easing.outCubic(saturate((this.riseTime - c.raiseTime) / Math.max(0.05, c.closeTime)));
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.riseTime = 0;
    this.seed = rand() * 100;

    this.ribs.clear();
    this.ribs.plant(Math.round(settings.bonecage.ribCount), 0);
    this.ground.clearMarks();
    this.ground.setVisible(false);
    setBoneWither(this.ribs.u, 0);

    this.sync(0);
    this.muzzleFx();
  }

  /** Chips, a puff of dust and a crater where a rib breaks the surface. */
  private onBreach(position: THREE.Vector3, radius: number, height: number): void {
    const c = settings.bonecage;
    const g = settings.global;
    const R = this.radius;

    // (Stamped with the effects' clock, which a crater's weathering is read against.)
    this.ground.mark((position.x - this.centre.x) / R, (position.z - this.centre.z) / R, frame.uTime.value, saturate(0.4 + (radius / Math.max(0.05, c.ribGirth)) * 0.6));

    const chips = Math.round(c.breachGrit * g.particleCount);
    if (chips > 0) {
      _emit.position = _pos.copy(position).setY(0.05);
      _emit.radius = radius * 1.6;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.grit.emit(chips, _emit);
    }

    const puff = Math.round(c.breachDust * g.particleCount * saturate(height / Math.max(0.1, c.ribLength)));
    if (puff > 0) {
      _emit.position = _pos.copy(position).setY(0.08);
      _emit.radius = radius * 2.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.6;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.55;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.dust.emit(puff, _emit);
    }
  }

  /** Reads everything again and rebuilds the cage. `rot`: 0..1, the cage going back under. */
  private sync(rot: number): void {
    const c = settings.bonecage;
    const g = settings.global;
    const R = this.radius;
    const close = this.closure();

    this.centrePoint(this.centre);

    const shape = this.ribShape;
    shape.ribSides = Math.max(4, Math.round(c.ribSides));
    shape.ribRings = Math.max(5, Math.round(c.ribRings));
    shape.ribFlatten = c.ribFlatten;
    shape.ribTwist = c.ribTwist;
    shape.ribGroove = c.ribGroove;
    shape.ribHead = c.ribHead;
    shape.ribNeck = c.ribNeck;
    shape.ribShaft = c.ribShaft;
    shape.ribTaper = c.ribTaper;
    shape.ribKnuckle = c.ribKnuckle;
    shape.ribWarp = c.ribWarp;
    this.ribs.syncGeometry(shape);

    const p = this.ribParams;
    p.centre!.copy(this.centre);
    p.origin!.copy(this.origin);
    p.direction!.copy(this.direction);
    p.side!.copy(this.side);

    p.radius = R * c.ribRing;
    p.innerRadius = R * c.ribInner;
    p.radialCurve = c.ribRadialCurve;
    p.radialJitter = c.ribRadialJitter;
    p.angleJitter = c.ribAngleJitter;

    p.heightNear = c.ribLengthInner;
    p.height = c.ribLength;
    p.heightCurve = c.ribLengthCurve;
    p.heightJitter = c.ribLengthJitter;
    p.minHeight = 0.05;

    p.radiusNear = c.ribGirthInner;
    p.radius2 = c.ribGirth;
    p.radiusCurve = c.ribGirthCurve;
    p.radiusJitter = c.ribGirthJitter;
    p.minRadius = 0.02;

    // Negative: the ribs lean in over the middle, further as the cage shuts.
    p.lean = -(c.ribLeanOpen + (c.ribLeanShut - c.ribLeanOpen) * close);
    p.leanJitter = c.ribLeanJitter;
    p.leanRamp = c.ribLeanRamp;
    p.leanForward = 0;
    p.leanOutward = 1;
    p.twist = c.ribRoll;
    p.tilt = c.ribTilt;

    p.riseTime = c.ribRiseTime;
    p.riseOvershoot = c.ribOvershoot;
    p.settle = c.ribSettle;
    p.springRate = c.ribSpring;
    p.emergeSink = c.ribSink;
    p.birthScale = c.ribBirthScale;
    p.birthFade = c.ribBirthFade;
    p.breachAt = c.ribBreachAt;
    p.sinkDepth = c.ribSinkDepth;
    p.randomness = g.randomness;

    this.ribs.update(this.age, p, rot);

    syncBone(this.ribs.u);
    setBoneWither(this.ribs.u, rot * c.witherDepth);
    this.ribs.u.uOpacity.value = c.boneOpacity * g.opacity * (1 - Easing.inQuad(rot) * c.crumbleFade);

    const f = this.floorParams;
    f.centre!.copy(this.centre);
    f.yaw = 0;
    f.height = c.floorHeight;
    f.radius = R * c.floorRadius;
    f.grow = 1;
    f.recede = 0;
    f.fade = 1 - Easing.inQuad(rot);
    f.seed = this.seed;

    f.edge = c.floorEdge;
    f.ragged = c.floorRagged;
    f.raggedScale = c.floorRaggedScale;
    f.warp = c.floorWarp;

    f.relief = c.floorRelief;
    f.normalStep = c.floorNormalStep;
    f.ambient = c.floorAmbient;
    f.specular = c.floorSpecular;
    f.gloss = c.floorGloss;
    f.parallax = c.floorParallax;

    f.cell = c.floorCell;
    f.lift = c.floorLift;
    f.depth = c.floorDepth;
    f.detail = c.floorDetail;
    f.sharp = c.floorSharp;
    f.speed = c.floorSpeed;
    f.markLife = c.floorMarkLife;
    f.markRadius = c.floorMarkRadius;

    f.emissive = c.floorEmissive;
    f.opacity = c.floorOpacity;
    f.depthFade = c.floorDepthFade;
    f.colorBase = c.colorFloorBase;
    f.colorEdge = c.colorFloorEdge;
    f.colorGlow = c.colorFloorGlow;
    f.colorDeep = c.colorFloorDeep;

    f.noiseStrength = g.noiseStrength;
    f.noiseFrequency = g.noiseFrequency;
    f.noiseSpeed = g.noiseSpeed;
    f.opacityScale = g.opacity;

    // Nothing to draw until the first rib is through.
    this.ground.setVisible(this.ground.markCount > 0 && f.fade > 0.004);
    this.ground.update(f);

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = 0.3 * g.turbulence;
  }

  /** The cast: a dull thump at the hand, no light. */
  private muzzleFx(): void {
    const c = settings.bonecage;
    const g = settings.global;
    this.handPoint(_hand);

    this.ctx.bursts.spawn(BurstMode.EARTH, _hand, {
      radius: c.muzzleSize * 0.3,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.45,
      intensity: c.muzzleIntensity,
      opacity: 0.4,
      fresnel: 1.1,
      displace: 0.35,
      squash: 0.8,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _emit.position = _hand;
    _emit.radius = 0.2;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.5).setY(0.4).normalize();
    _emit.speed = c.dustSpeed;
    _emit.speedVariance = 0.6;
    _emit.spread = 0.8;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.4;
    _emit.sizeVariance = 0.5;
    _emit.life = c.dustLifetime;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.3;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.dust.emit(Math.round(12 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.3 * g.explosionIntensity;
  }

  /** Dust sifting up off the floor inside the ring. */
  private cageFx(dt: number, scale: number): void {
    const c = settings.bonecage;
    const g = settings.global;
    const count = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (count <= 0) return;

    const bearing = rand() * TAU;
    const r = this.radius * c.ribRing * Math.sqrt(rand());
    _pos.set(this.centre.x + Math.cos(bearing) * r, c.dustBirthHeight, this.centre.z + Math.sin(bearing) * r);

    _emit.position = _pos;
    _emit.radius = this.radius * 0.12;
    _emit.direction = _dir.set(Math.cos(bearing) * 0.25, 1, Math.sin(bearing) * 0.25).normalize();
    _emit.speed = c.dustSpeed * 0.6;
    _emit.speedVariance = 0.5;
    _emit.spread = 0.6;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.6;
    _emit.sizeVariance = 0.5;
    _emit.life = c.dustLifetime;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.2;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.dust.emit(count, _emit);
  }

  onTravel(dt: number): void {
    const c = settings.bonecage;
    this.sync(0);
    this.position.y = c.lightHeight * 0.5;
    this.cageFx(dt, 0.25);

    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.bonecage;
    const g = settings.global;
    this.riseTime = 0;
    this.centrePoint(this.centre);

    _pos.copy(this.centre).setY(c.ribLength * 0.2);
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.burstSize * 0.3,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.8,
      intensity: c.burstIntensity,
      opacity: 0.28,
      fresnel: 1.4,
      displace: 0.4,
      squash: 0.35,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.bonecage;
    if (t <= 1) this.riseTime += dt;

    // Rim first: the ring comes up from the outside in.
    this.ribs.triggerRadial(this.age, this.raise(), c.riseStagger, true, true);

    const rot = t <= 1 ? 0 : saturate(t - 1);
    this.sync(rot);

    this.centrePoint(this.position);
    this.position.y = c.lightHeight;
    this.cageFx(dt, (1 - rot) * (t <= 1 ? 1 : 0.4));
  }

  onDestroy(): void {
    this.riseTime = 0;
    this.ribs.clear();
    this.ground.clearMarks();
    this.ground.setVisible(false);
    setBoneWither(this.ribs.u, 0);
  }

  dispose(): void {
    this.ribs.dispose();
    this.ground.dispose();
    super.dispose();
  }
}
