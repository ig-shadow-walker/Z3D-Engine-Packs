// Mycelial Web: the ability that is under the floor. Nothing draws a network: a fungal mat runs
// out beneath the flagstones and the only thing on screen is light escaping through the stone's
// seams and pores (the seep quad), plus a damp patch where the network stops (a GroundField WET,
// darker than the floor) and sparse spores and vapour.
//
// Beats: run (the growth front travels the line), knot (the mat creeps past the target and the
// far end goes damp), rot (abandoned from the caster outward while the damp dries rim-inward).

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { myceliumSeepShape, seepSync, type SeepState } from "../../materials/mycelium_seep";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { releaseGroundQuad } from "../../vfx/quads";
import type { Shape } from "../../wesl";

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _mid = new THREE.Vector3();
const _far = new THREE.Vector3();
const _hand = new THREE.Vector3();

export default class Mycelium extends Ability {
  private seep!: Shape;
  private damp!: GroundField;
  private dampParams = groundFieldParams();
  private state: SeepState = { length: 1, grow: 0, retreat: 0, fade: 1, seed: 0 };
  /** Re-rolled per cast so two mats do not partition the floor the same way. */
  private seed = 0;
  /** Seconds since the front landed. Drives the creep and nothing else. */
  private knotTime = 0;
  /** Metres of front travel already paid out in spore puffs. */
  private puffDistance = 0;
  private spores!: ParticleSystem;
  private vapour!: ParticleSystem;
  private sporeEmitter!: RateEmitter;
  private vapourEmitter!: RateEmitter;

  createShaders(): void {
    // Over the damp: the wet stone is composited before light is added on top of it.
    this.seep = this.shape(myceliumSeepShape());
    this.seep.mesh.renderOrder = 8;
    this.seep.mesh.frustumCulled = false;
    this.seep.mesh.visible = false;

    // A disc at the far end rather than a lane: the water pools where the network stops.
    this.damp = new GroundField(this.group, { mode: GroundMode.WET, additive: false, depthTest: true, renderOrder: 6, name: "MyceliumDamp" });
    this.damp.setVisible(false);
    this.dampParams.centre = new THREE.Vector3();
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Spores: additive and curled, drifting up out of the seams, kept sparse.
    this.spores = particles.get("mycelium.spores", { capacity: 1400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.35 });
    this.spores.uniforms.uEndSize.value = 0.4;
    this.spores.uniforms.uSizeIn.value = 0.18;
    this.spores.uniforms.uFadeIn.value = 0.22;
    this.spores.uniforms.uFadeOut.value = 0.5;

    // Vapour off the damp stone: non-additive and heavy.
    this.vapour = particles.get("mycelium.vapour", { capacity: 900, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.vapour.uniforms.uDrag.value = 2.6;
    this.vapour.uniforms.uEndSize.value = 2.8;
    this.vapour.uniforms.uSizeIn.value = 0.2;
    this.vapour.uniforms.uFadeIn.value = 0.25;
    this.vapour.uniforms.uFadeOut.value = 0.35;

    this.sporeEmitter = new RateEmitter();
    this.vapourEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    // Two meshes, neither instanced.
    return 2;
  }

  get impactDuration(): number {
    const c = settings.mycelium;
    return Math.max(0.2, (c.creepTime + c.holdTime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.2, settings.mycelium.rotTime);
  }

  /** A slow breathe, not a flicker: light from under the floor has no business snapping. */
  lightShimmer(): number {
    const c = settings.mycelium;
    return 1 - saturate(c.lightBreathe) * 0.5 * (1 - Math.cos(this.age * c.lightBreatheRate * Math.PI * 2));
  }

  /** Where the cast leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.mycelium;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** How far past the target the mat has crept, 0..1. */
  private creep(): number {
    const c = settings.mycelium;
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    return Easing.outCubic(saturate(this.knotTime / Math.max(0.05, c.creepTime)));
  }

  /** The mat's full length in metres, creep included. */
  private reach(): number {
    const c = settings.mycelium;
    return this.length * (1 + Math.max(0, c.creepReach) * this.creep());
  }

  /** Half-width of the lane at `s` along it, metres (the shader's taper). */
  private laneHalf(s: number): number {
    const c = settings.mycelium;
    return Math.max(0.02, c.laneHalfWidth * (1 - saturate(c.laneTaper) * saturate(s)));
  }

  onSpawn(): void {
    this.sporeEmitter.reset();
    this.vapourEmitter.reset();
    this.knotTime = 0;
    this.puffDistance = 0;

    // The one thing a cast captures, besides the moment the front landed.
    this.seed = rand() * 100;

    this.damp.clearMarks();
    this.damp.setVisible(false);
    this.seep.mesh.visible = true;

    this.sync(0, 1);
    this.muzzleFx();
  }

  /** The live settings into the seep quad, the damp and both particle systems. `retreat`: 0..1
   * how far the mat has been abandoned from the caster; `fade`: the master dim. */
  private sync(retreat: number, fade: number): void {
    const c = settings.mycelium;
    const g = settings.global;
    const creep = this.creep();
    const reach = this.reach();

    // The seep quad. The grow is divided by the creep, so the drawn front sits at the same world
    // point during travel however far the mat will eventually reach.
    const state = this.state;
    state.length = reach;
    state.grow = this.phase === AbilityPhase.TRAVEL ? saturate((this.u * this.length) / Math.max(reach, 0.01)) : 1;
    state.retreat = retreat;
    state.fade = fade;
    state.seed = this.seed;
    seepSync(this.seep, state);

    // Centred on the middle of the mat and yawed onto the heading, re-derived as it creeps.
    this.pointAt(0.5 * (reach / Math.max(this.length, 0.01)), _mid);
    this.seep.u.uCentre.value.set(_mid.x, c.seepHeight, _mid.z);
    this.seep.u.uYaw.value = Math.atan2(this.direction.x, this.direction.z);
    this.seep.mesh.visible = fade > 0.004;

    // The damp: dries from the rim inward while the glow dies back from the caster outward.
    this.pointAt(1, _far);
    const p = this.dampParams;
    p.centre!.copy(_far);
    p.yaw = 0;
    p.height = c.dampHeight;
    p.radius = Math.max(0.1, c.dampRadius);
    p.grow = creep;
    p.recede = retreat;
    p.fade = fade;
    p.seed = this.seed;

    p.edge = c.dampEdge;
    p.ragged = c.dampRagged;
    p.raggedScale = c.dampRaggedScale;
    p.warp = c.dampWarp;
    p.relief = c.dampRelief;
    p.ambient = c.dampAmbient;
    p.specular = c.dampSpecular;
    p.gloss = c.dampGloss;
    p.cell = c.dampCell;
    p.lift = c.dampLift;
    p.depth = c.dampDepth;
    p.flow = c.dampFlow;
    p.detail = c.dampDetail;
    p.speed = c.dampSpeed;
    p.windAngle = c.dampWindAngle;
    p.emissive = c.dampEmissive * g.glow;
    p.opacity = c.dampOpacity;
    p.depthFade = c.dampDepthFade;
    p.colorBase = c.colorDampBase;
    p.colorEdge = c.colorDampEdge;
    p.colorGlow = c.colorDampGlow;
    p.colorDeep = c.colorDampDeep;
    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;

    this.damp.setVisible(creep > 0.001 && fade > 0.004);
    this.damp.update(p);

    // The two particle systems.
    this.spores.setGradient(getColor(c.colorSporeA), getColor(c.colorSporeB), getColor(c.colorSporeC), getColor(c.colorSporeD));
    this.spores.uniforms.uGravity.value.set(0, c.sporeSag, 0);
    this.spores.uniforms.uDrag.value = Math.max(0.05, c.sporeDrag);
    this.spores.uniforms.uSizeScale.value = c.sporeSize * g.particleSize * 7;
    this.spores.uniforms.uLifeScale.value = c.sporeLifetime * 0.5 * g.particleLifetime;
    this.spores.uniforms.uSpeedScale.value = c.sporeRise * g.particleSpeed;
    this.spores.uniforms.uOpacity.value = g.opacity;
    this.spores.uniforms.uGlow.value = c.sporeGlow * g.glow;
    this.spores.uniforms.uTurbulence.value = c.sporeTurbulence * g.turbulence;

    this.vapour.setGradient(getColor(c.colorVapourA), getColor(c.colorVapourB), getColor(c.colorVapourC), getColor(c.colorVapourD));
    this.vapour.uniforms.uGravity.value.set(0, c.vapourRise, 0);
    this.vapour.uniforms.uSizeScale.value = c.vapourSize * g.particleSize;
    this.vapour.uniforms.uLifeScale.value = c.vapourLifetime * 0.5 * g.particleLifetime;
    this.vapour.uniforms.uSpeedScale.value = c.vapourSpeed * g.particleSpeed;
    this.vapour.uniforms.uOpacity.value = c.vapourOpacity * g.opacity;
    this.vapour.uniforms.uTurbulence.value = 0.25 * g.turbulence;
  }

  /** The cough of spores at the hand as the mat is put into the ground. */
  private muzzleFx(): void {
    const c = settings.mycelium;
    const g = settings.global;

    this.handPoint(_hand);

    this.ctx.bursts.spawn(BurstMode.EARTH, _hand, {
      radius: c.muzzleSize * 0.3,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.55,
      intensity: c.muzzleIntensity,
      opacity: 0.35,
      fresnel: 1.2,
      displace: 0.4,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.emitSpores(Math.round(14 * g.particleCount), _hand, 0.2);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.35 * g.explosionIntensity;
  }

  /** Releases `count` spores in a ball of `spread` metres about `at`. */
  private emitSpores(count: number, at: THREE.Vector3, spread: number): void {
    if (count <= 0) return;
    const c = settings.mycelium;

    _emit.position = at;
    _emit.radius = spread;
    _emit.direction = _dir.set(0, 1, 0);
    // Unit speed: the metres a second live in uSpeedScale, rewritten every frame.
    _emit.speed = 1;
    _emit.speedVariance = c.sporeSpeedVariance;
    _emit.spread = c.sporeSpread;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.07;
    _emit.sizeVariance = 0.65;
    _emit.life = 1;
    _emit.lifeVariance = 0.45;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.spores.emit(count, _emit);
  }

  /** Spores leaking out along the lit part of the mat, and vapour off the damp. `scale`: 0..1,
   * thinned out once the mat is only holding. */
  private laneFx(dt: number, scale: number): void {
    const c = settings.mycelium;
    const g = settings.global;
    const reach = this.phase === AbilityPhase.TRAVEL ? Math.max(0.02, this.u) : 1;

    const sporeCount = Math.round(this.sporeEmitter.tick(dt, c.sporeRate * scale) * g.particleCount);
    if (sporeCount > 0) {
      const s = rand() * reach;
      this.pointAt(s, _pos);
      // Off the spine by a real fraction of the lane, so the leak follows the band.
      const half = this.laneHalf(s);
      _pos.addScaledVector(this.side, randRange(-half, half));
      _pos.y = c.sporeBirthHeight;
      this.emitSpores(sporeCount, _pos, half * 0.25 + 0.05);
    }

    const vapourCount = Math.round(this.vapourEmitter.tick(dt, c.vapourRate * scale) * g.particleCount);
    if (vapourCount > 0) {
      // Off the damp once the front has landed; off the growth front before that.
      const at = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
      this.pointAt(at, _pos);
      const bearing = rand() * Math.PI * 2;
      const spill = Math.max(0.1, c.dampRadius) * 0.75 * Math.sqrt(rand());
      _pos.x += Math.cos(bearing) * spill;
      _pos.z += Math.sin(bearing) * spill;
      _pos.y = c.vapourBirthHeight;

      _emit.position = _pos;
      _emit.radius = Math.max(0.1, c.dampRadius) * 0.2;
      _emit.direction = _dir.set(Math.cos(bearing) * 0.4, 1, Math.sin(bearing) * 0.4).normalize();
      _emit.speed = 1;
      _emit.speedVariance = 0.55;
      _emit.spread = 0.5;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = 1;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.2;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.vapour.emit(vapourCount, _emit);
    }
  }

  /** A puff of spores every `1 / puffRate` metres of front travel (distance-driven, so the puffs
   * are evenly spaced whatever the speed). */
  private frontFx(): void {
    const c = settings.mycelium;
    const g = settings.global;
    const step = 1 / Math.max(0.05, c.puffRate);

    while (this.front - this.puffDistance >= step) {
      this.puffDistance += step;
      const s = saturate(this.puffDistance / this.length);
      this.pointAt(s, _pos);
      const half = this.laneHalf(s);
      _pos.addScaledVector(this.side, randRange(-half, half));
      _pos.y = c.sporeBirthHeight;
      this.emitSpores(Math.round(c.puffSpores * g.particleCount), _pos, half * 0.3 + 0.06);
    }
  }

  onTravel(dt: number): void {
    const c = settings.mycelium;

    this.sync(0, 1);

    // The light rides the growth front, low: this is light coming out of the floor.
    this.position.y = c.lightHeight;

    this.frontFx();
    this.laneFx(dt, 1);
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.mycelium;
    const g = settings.global;

    this.knotTime = 0;
    this.pointAt(1, _far);

    // The mat knotting up: a low, wide, almost transparent shell.
    _pos.copy(_far).setY(c.dampHeight + 0.05);
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 1.0,
      intensity: c.burstIntensity,
      opacity: 0.3,
      fresnel: 1.3,
      displace: 0.45,
      squash: 0.22,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _pos.copy(_far).setY(c.sporeBirthHeight);
    this.emitSpores(Math.round(c.burstSpores * g.particleCount), _pos, Math.max(0.1, c.dampRadius) * 0.6);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.mycelium;

    if (t <= 1) this.knotTime += dt;

    // `t` runs 0..1 while the mat holds, then 1..2 while it rots. The die-back is eased out and
    // the dim eased in.
    const rot = t <= 1 ? 0 : saturate(t - 1);
    const retreat = Easing.outQuad(rot) * saturate(c.dieBack);
    const fade = 1 - Easing.inQuad(rot);

    this.sync(retreat, fade);

    // The light settles into the knot at the far end and sinks with it.
    this.pointAt(lerp(1, 1 + Math.max(0, c.creepReach) * 0.5, this.creep()), this.position);
    this.position.y = c.lightHeight * (1 - 0.5 * rot);

    this.laneFx(dt, fade * (t <= 1 ? 0.7 : 0.3));
  }

  onDestroy(): void {
    this.knotTime = 0;
    this.puffDistance = 0;
    this.seep.mesh.visible = false;
    this.seep.u.uFade.value = 0;
    this.damp.setVisible(false);
    this.damp.clearMarks();
  }

  dispose(): void {
    this.seep.material.dispose();
    releaseGroundQuad();
    this.damp.dispose();
    super.dispose();
  }
}
