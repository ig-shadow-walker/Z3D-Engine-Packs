// Firewalk (the reference's abilities/flame/FirewalkAbility.js): a trail of burning footprints.
// Something unseen walks the aimed line and each footfall ignites heel to toe, throwing a short
// pillar of flame; a raymarched flame column stands on the newest print, and a scorched lane
// follows the walk.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { clamp, Easing, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";
import type { Shape } from "../../wesl";
import {
  createPrintAttribute, createPrintGeometry, pillarShape, soleShape, syncPillars, syncPlacement, syncSole, type Placement,
} from "../../materials/firewalk";

/** The most footfalls one cast has. */
const MAX_PRINTS = 26;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _print = new THREE.Vector3();
const _lane = groundFieldParams();

export default class Firewalk extends Ability {
  private prints!: THREE.InstancedBufferAttribute;
  private soleGeometry!: THREE.InstancedBufferGeometry;
  private pillarGeometry!: THREE.InstancedBufferGeometry;
  private soles!: Shape;
  private pillars!: Shape;
  private pyre!: VolumeHull;
  private lane!: GroundField;
  private motes!: ParticleSystem;
  private smoke!: ParticleSystem;
  private sparks!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  /** Prints currently placed on the line: a count, re-derived every frame. */
  private live = 0;
  /** The most recent print to have been stepped on, or -1. */
  private newest = -1;
  /** One dice roll per cast, for the lane. */
  private seed = 0;
  private placement: Placement = {
    origin: new THREE.Vector3(), forward: new THREE.Vector3(0, 0, 1), side: new THREE.Vector3(1, 0, 0),
    start: 0.9, step: 1.15, stride: 0.32, wander: 0.05, lift: 0.015, now: 0,
  };

  createShaders(): void {
    // One attribute, two meshes: the sole and the pillar place a print from the same numbers.
    this.prints = createPrintAttribute(MAX_PRINTS);
    this.soleGeometry = createPrintGeometry(this.prints, true);
    this.pillarGeometry = createPrintGeometry(this.prints, false);

    this.soles = this.shape(soleShape(this.soleGeometry));
    // Under the pillars, over the lane.
    this.soles.mesh.renderOrder = 7;
    this.pillars = this.shape(pillarShape(this.pillarGeometry));
    this.pillars.mesh.renderOrder = 12;

    // The volume rides the print that just lit.
    this.pyre = new VolumeHull({ hull: HullShape.CYLINDER, medium: Medium.FLAME, prefix: "pyre", maxSteps: 40, renderOrder: 13 });
    this.group.add(this.pyre.mesh);

    // The scorched lane: a rut, each footfall a contact sample on it.
    this.lane = new GroundField(this.group, { mode: GroundMode.RUT, marks: MAX_PRINTS, additive: false, name: "Firewalk:lane" });
    this.lane.setVisible(false);

    this.live = 0;
    this.newest = -1;
    this.seed = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Embers lifting off a burning print.
    this.motes = particles.get("firewalk.motes", { capacity: 2200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.35 });
    this.motes.uniforms.uDrag.value = 1.3;
    this.motes.uniforms.uEndSize.value = 0.18;
    this.motes.uniforms.uSizeIn.value = 0.05;
    this.motes.uniforms.uFadeIn.value = 0.07;
    this.motes.uniforms.uFadeOut.value = 0.4;

    // Haze off the lane.
    this.smoke = particles.get("firewalk.smoke", { capacity: 1600, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.smoke.uniforms.uDrag.value = 1.8;
    this.smoke.uniforms.uEndSize.value = 3.0;
    this.smoke.uniforms.uSizeIn.value = 0.12;
    this.smoke.uniforms.uFadeIn.value = 0.18;
    this.smoke.uniforms.uFadeOut.value = 0.32;

    // Sparks kicked out by each footfall.
    this.sparks = particles.get("firewalk.sparks", { capacity: 2000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.5;
    this.sparks.uniforms.uEndSize.value = 0.25;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    this.moteEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
  }

  /** Two instanced meshes over the same prints. */
  get instanceCount(): number {
    return this.live * 2;
  }
  get impactDuration(): number {
    return Math.max(0.05, settings.firewalk.lifetime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.05, settings.firewalk.fadeTime);
  }
  /** Fire gutters: a hard, quantised stutter. */
  lightShimmer(): number {
    const c = settings.firewalk;
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const noise = Math.abs(Math.sin(step * 91.7) * 43758.5453) % 1;
    return 1 - saturate(c.lightFlicker) * noise;
  }

  private stepLength(): number {
    return Math.max(0.05, settings.firewalk.stepLength);
  }

  private printCount(): number {
    const c = settings.firewalk;
    const reach = this.length - c.startOffset;
    if (reach < 0) return 0;
    return clamp(Math.floor(reach / this.stepLength()) + 1, 0, MAX_PRINTS);
  }

  private printDistance(index: number): number {
    return settings.firewalk.startOffset + index * this.stepLength();
  }

  private birth(index: number): number {
    return this.prints.array[index * 4 + 3];
  }

  private setBirth(index: number, time: number): void {
    this.prints.array[index * 4 + 3] = time;
    this.prints.needsUpdate = true;
  }

  /** Where print `index` is, as the shaders place it. */
  private printPoint(index: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.firewalk;
    const side = index % 2 === 0 ? -1 : 1;
    const wander = this.prints.array[index * 4 + 2] ?? 0;
    out.copy(this.origin).addScaledVector(this.direction, this.printDistance(index)).addScaledVector(this.side, side * c.stride + wander * c.wander);
    out.y = c.printLift;
    return out;
  }

  private yaw(): number {
    return Math.atan2(this.direction.x, this.direction.z);
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.smokeEmitter.reset();
    this.lane.clearMarks();

    this.newest = -1;
    this.seed = rand() * 100;

    const data = this.prints.array;
    for (let i = 0; i < MAX_PRINTS; i++) {
      data[i * 4 + 1] = rand() * 100;
      data[i * 4 + 2] = rand() * 2 - 1;
      data[i * 4 + 3] = -1;
    }
    this.prints.needsUpdate = true;

    this.sync(1);
    this.castFx();
  }

  private sync(fade: number): void {
    this.live = this.printCount();
    this.soleGeometry.instanceCount = this.live;
    this.pillarGeometry.instanceCount = this.live;

    const c = settings.firewalk;
    const p = this.placement;
    p.origin.copy(this.origin);
    p.forward.copy(this.direction);
    p.side.copy(this.side);
    p.start = c.startOffset;
    p.step = this.stepLength();
    p.stride = c.stride;
    p.wander = c.wander;
    p.lift = c.printLift;
    p.now = this.age;
    syncPlacement(this.soles, p);
    syncPlacement(this.pillars, p);
    syncSole(this.soles, fade);
    syncPillars(this.pillars, fade);

    this.syncPyre(fade);
    this.syncLane(fade);
    this.syncParticles();
  }

  /** The volume, standing on whichever print lit most recently. */
  private syncPyre(fade: number): void {
    const c = settings.firewalk;
    const g = settings.global;

    if (this.newest < 0) {
      this.pyre.setFade(0).sync(c, g);
      return;
    }

    this.printPoint(this.newest, _print);
    const since = this.age - this.birth(this.newest);
    // It burns down on its print and jumps to the next when that one lights.
    const heat = Math.exp(-Math.max(since, 0) / Math.max(0.05, c.pyreLinger));

    // Sized out by its margin, so the flame (not the hull) is the size asked for.
    const k = Math.max(1, c.pyreSlack) / Math.max(0.2, 1 - c.pyreMargin);
    this.pyre
      .place(_print)
      .setSize(c.pyreWidth * k, c.pyreHeight * k, c.pyreWidth * k)
      .setFade(heat * fade)
      .sync(c, g);
  }

  /** The scorched lane, drawn by the walk's own progress down the line. */
  private syncLane(fade: number): void {
    const c = settings.firewalk;
    const g = settings.global;

    _lane.centre = this.origin;
    _lane.yaw = this.yaw();
    _lane.height = c.laneHeight;
    _lane.radius = c.laneReach;
    _lane.length = this.length;

    // The rut draws everything behind its progress: the walker while it travels.
    _lane.grow = 1;
    _lane.recede = 0;
    _lane.progress = this.phase === AbilityPhase.TRAVEL ? saturate(this.u) : 1;
    _lane.fade = fade;
    _lane.seed = this.seed;

    _lane.edge = c.laneEdge;
    _lane.ragged = c.laneRagged;
    _lane.raggedScale = c.laneRaggedScale;
    _lane.warp = c.laneWarp;

    _lane.relief = c.laneRelief;
    _lane.normalStep = c.laneNormalStep;
    _lane.ambient = c.laneAmbient;
    _lane.wrap = c.laneWrap;
    _lane.specular = c.laneSpecular;
    _lane.gloss = c.laneGloss;
    _lane.parallax = c.laneParallax;

    _lane.cell = c.laneCell;
    _lane.seam = c.laneSeam;
    _lane.thickness = c.laneThickness;
    _lane.width = c.laneWidth;
    _lane.depth = c.laneDepth;
    _lane.lift = c.laneLift;
    _lane.sharp = c.laneSharp;
    _lane.detail = c.laneDetail;
    _lane.swirl = c.laneSwirl;

    _lane.markLife = c.laneMarkLife;
    _lane.markRadius = c.laneMarkRadius;

    _lane.additive = false;
    _lane.emissive = c.laneEmissive;
    _lane.opacity = c.laneOpacity;
    _lane.depthFade = c.laneDepthFade;
    _lane.colorBase = c.colorLaneBase;
    _lane.colorEdge = c.colorLaneEdge;
    _lane.colorGlow = c.colorLaneGlow;
    _lane.colorDeep = c.colorLaneDeep;

    _lane.noiseStrength = g.noiseStrength;
    _lane.noiseFrequency = g.noiseFrequency;
    _lane.noiseSpeed = g.noiseSpeed;
    _lane.opacityScale = g.opacity;

    this.lane.update(_lane);
    this.lane.setVisible(fade > 0.004);
  }

  private syncParticles(): void {
    const c = settings.firewalk;
    const g = settings.global;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = c.moteGlow * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.3 * g.turbulence;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.soleGlow * 0.5 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
  }

  /** Lights every print the front has passed (only while it travels). */
  private igniteReached(): void {
    const count = this.printCount();
    for (let i = 0; i < count; i++) {
      if (this.birth(i) >= 0) continue;
      if (this.printDistance(i) > this.front) break;
      this.setBirth(i, this.age);
      this.newest = i;
      this.footfall(i);
    }
  }

  /** One footfall: a contact sample on the lane, sparks kicked forward, a kick and a punch of light. */
  private footfall(index: number): void {
    const c = settings.firewalk;
    const g = settings.global;

    this.printPoint(index, _print);

    const across = ((index % 2 === 0 ? -1 : 1) * c.stride) / Math.max(0.05, c.laneReach);
    this.lane.mark(clamp(across, -1, 1), saturate(this.printDistance(index) / this.length), frame.uTime.value, 1);

    const sparks = Math.round(c.sparkStamp * g.particleCount);
    if (sparks > 0) {
      _emit.position = _pos.copy(_print).setY(c.printLift + 0.02);
      _emit.radius = c.footWidth * 0.5;
      // Kicked forward and out, the way grit goes when a boot lands on it.
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.55).setY(0.8).normalize();
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.sparks.emit(sparks, _emit);
    }

    this.ctx.shake.add(c.stampShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.35 * g.explosionIntensity;
  }

  /** The flare as the first step is taken. */
  private castFx(): void {
    const c = settings.firewalk;
    const g = settings.global;

    this.printPoint(0, _pos);
    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.footLength * 0.4,
      endRadius: c.footLength * 2.2 * g.explosionIntensity,
      life: 0.45,
      intensity: 1.4,
      opacity: 0.7,
      fresnel: 1.5,
      displace: 0.6,
      squash: 0.55,
      colorA: getColor(c.colorPillarC),
      colorB: getColor(c.colorPillarB),
      colorC: getColor(c.colorFlash),
    });

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  /** Embers off the lit prints (weighted to the newest) and haze off the lane. */
  private trailFx(dt: number, scale: number): void {
    const c = settings.firewalk;
    const g = settings.global;
    const time = frame.uTime.value;
    const lit = this.newest + 1;
    if (lit <= 0) return;

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      const pick = Math.min(lit - 1, Math.floor((1 - rand() * rand()) * lit));
      this.printPoint(pick, _pos);
      _emit.position = _pos;
      _emit.radius = c.footLength * 0.45;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.7;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale) * g.particleCount);
    if (smokeCount > 0) {
      // Smoke comes off the lane, not off a print: it is the floor burning.
      const pick = Math.min(lit - 1, Math.floor(rand() * lit));
      this.printPoint(pick, _pos).setY(0.12);
      _emit.position = _pos;
      _emit.radius = c.laneWidth * 1.4;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }
  }

  /** The light on the newest print. */
  private placeLight(): void {
    const c = settings.firewalk;
    if (this.newest < 0) {
      this.position.copy(this.origin);
      this.position.y = c.lightHeight;
      return;
    }
    this.printPoint(this.newest, this.position);
    this.position.y = c.printLift + c.lightHeight;
  }

  onTravel(dt: number): void {
    this.igniteReached();
    this.sync(1);
    this.placeLight();
    this.trailFx(dt, 1);
    this.ctx.shake.rumble(settings.firewalk.rumble * settings.global.cameraShake, dt);
  }

  /** The walk reaches the end: anything the front skipped past lights now. */
  onImpact(): void {
    const count = this.printCount();
    for (let i = 0; i < count; i++) {
      if (this.birth(i) >= 0) continue;
      this.setBirth(i, this.age);
      this.newest = i;
      this.footfall(i);
    }
  }

  onFade(dt: number, t: number): void {
    // Cubic on the way out: the prints hang on as scars, then let go.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.sync(fade);
    this.placeLight();
    this.trailFx(dt, fade * (t <= 1 ? 0.7 : 0.3));
    this.ctx.shake.rumble(settings.firewalk.rumble * 0.4 * fade * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.newest = -1;
    this.live = 0;
    this.soleGeometry.instanceCount = 0;
    this.pillarGeometry.instanceCount = 0;
    this.soles.u.uFade.value = 0;
    this.pillars.u.uFade.value = 0;
    this.pyre.setFade(0);
    this.lane.setVisible(false);
    this.lane.clearMarks();
  }
}
