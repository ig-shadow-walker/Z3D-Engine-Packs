// Hourglass (the reference's abilities/chrono/HourglassAbility.js): a column of sand pours
// through a waist in the air onto a heap that grows on its own angle of repose; the flow stalls,
// turns, and the sand runs back up, gravity inside the glass turning with it.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { clamp, Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { type GravityToken, Hook, sceneHooks } from "../../vfx/scene_hooks";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";

const TAU = Math.PI * 2;
const DEG = Math.PI / 180;

/** The least the shaders' clock is taken as, when a travel is divided by it. */
const CLOCK_FLOOR = 0.01;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _waist = new THREE.Vector3();
const _apex = new THREE.Vector3();
const _floor = new THREE.Vector3();
const _ground = groundFieldParams();

// A cone's apex is its anchor and it opens along its own +z: one turned to open upward, one
// downward.
const _zAxis = new THREE.Vector3(0, 0, 1);
const _qUp = new THREE.Quaternion().setFromUnitVectors(_zAxis, new THREE.Vector3(0, 1, 0));
const _qDown = new THREE.Quaternion().setFromUnitVectors(_zAxis, new THREE.Vector3(0, -1, 0));

/** The lengths of the impact's three beats, seconds. */
const _win = { drain: 0, stall: 0, rise: 0, total: 0 };

export default class Hourglass extends Ability {
  /** The falling column: a cone with its apex at the waist, opening upward. */
  private sand!: VolumeHull;
  /** The heap: a cone with its apex at the top, opening downward. */
  private dune!: VolumeHull;
  private scour!: GroundField;
  private seed = 0;
  /** How long the travel took: the flow's clock carries on from it. */
  private travelSeconds = 0;
  private warned = false;
  private turned = false;
  /** Gravity while a cast has it. */
  private grav: GravityToken | null = null;
  /** Gravity's scale at the waist this frame. */
  private gravity = 1;
  /** The spell's beats this frame: `seat` 0..1 how far the glass has seated, `level` 0..1 how
   * much sand is on the heap, `flow` 1 pouring down and -1 running back up, `travel` the seconds
   * of flow (signed), `turn` 0..1 how stalled the flow is. */
  private b = { seat: 0, level: 0, flow: 1, travel: 0, turn: 0, fade: 1 };
  private grains!: ParticleSystem;
  private dust!: ParticleSystem;
  private motes!: ParticleSystem;
  private grainEmitter!: RateEmitter;
  private dustEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;

  createShaders(): void {
    this.sand = new VolumeHull({ hull: HullShape.CONE, medium: Medium.SAND, prefix: "sand", maxSteps: 40, renderOrder: 12 });
    this.sand.mesh.quaternion.copy(_qUp);
    this.group.add(this.sand.mesh);

    this.dune = new VolumeHull({ hull: HullShape.CONE, medium: Medium.SAND, prefix: "dune", maxSteps: 32, renderOrder: 11 });
    this.dune.mesh.quaternion.copy(_qDown);
    this.group.add(this.dune.mesh);

    this.scour = new GroundField(this.group, { mode: GroundMode.SCOUR, additive: false, name: "Hourglass:scour" });
    this.scour.setVisible(false);

    sceneHooks.observe(this.sand.material);

    this.seed = 0;
    this.travelSeconds = 0;
    this.warned = false;
    this.turned = false;
    this.grav = null;
    this.gravity = 1;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Grains through the neck.
    this.grains = particles.get("hourglass.grains", { capacity: 2400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.2 });
    this.grains.uniforms.uDrag.value = 0.35;
    this.grains.uniforms.uEndSize.value = 0.7;
    this.grains.uniforms.uSizeIn.value = 0.04;
    this.grains.uniforms.uFadeIn.value = 0.05;
    this.grains.uniforms.uFadeOut.value = 0.5;

    // Dust where they land.
    this.dust = particles.get("hourglass.dust", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 0.9 });
    this.dust.uniforms.uDrag.value = 1.9;
    this.dust.uniforms.uEndSize.value = 2.4;
    this.dust.uniforms.uSizeIn.value = 0.14;
    this.dust.uniforms.uFadeIn.value = 0.18;
    this.dust.uniforms.uFadeOut.value = 0.32;

    // Motes hanging around the glass.
    this.motes = particles.get("hourglass.motes", { capacity: 1600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.5;
    this.motes.uniforms.uEndSize.value = 0.2;
    this.motes.uniforms.uSizeIn.value = 0.08;
    this.motes.uniforms.uFadeIn.value = 0.12;
    this.motes.uniforms.uFadeOut.value = 0.42;

    this.grainEmitter = new RateEmitter();
    this.dustEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return 0;
  }

  private windows(): typeof _win {
    const c = settings.hourglass;
    const life = Math.max(0.05, settings.global.lifetime);
    _win.drain = Math.max(0.02, c.drainTime) * life;
    _win.stall = Math.max(0.02, c.stallTime) * life;
    _win.rise = Math.max(0.02, c.riseTime) * life;
    _win.total = _win.drain + _win.stall + _win.rise;
    return _win;
  }

  /** The drain, the stall and the rise. */
  get impactDuration(): number {
    return this.windows().total;
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.hourglass.settleTime);
  }

  /** A slow tick, swelling at the turn. */
  lightShimmer(): number {
    const c = settings.hourglass;
    const breath = 0.5 - 0.5 * Math.cos(this.age * c.lightTickRate);
    return 1 + c.lightSwell * this.b.turn - c.lightFlicker * breath;
  }

  /** The beats at `t`: 0..1 through the impact, 1..2 through the fade. */
  private resolveBeats(t: number): void {
    const c = settings.hourglass;
    const b = this.b;
    const w = this.windows();
    const seatSec = Math.max(0.02, c.seatTime) * Math.max(0.05, settings.global.lifetime);

    if (this.phase === AbilityPhase.TRAVEL) {
      // The glass on its way out: a little sand already running.
      b.seat = saturate(c.seedFill) * Easing.outQuad(this.u);
      b.level = 0;
      b.flow = 1;
      b.travel = this.age;
      b.turn = 0;
      b.fade = 1;
      return;
    }

    // Seconds since the glass seated.
    const s = t <= 1 ? saturate(t) * w.total : w.total + (t - 1) * this.fadeDuration;
    const afterStall = w.drain + w.stall;

    if (s <= w.drain) {
      b.flow = 1;
      b.travel = s;
      b.level = saturate(s / w.drain);
    } else if (s <= afterStall) {
      // The stall: the flow eases through zero, and its travel is that eased flow summed.
      const k = (s - w.drain) / w.stall;
      b.flow = Math.cos(Math.PI * k);
      b.travel = w.drain + (w.stall / Math.PI) * Math.sin(Math.PI * k);
      b.level = 1;
    } else {
      b.flow = -1;
      b.travel = w.drain - (s - afterStall);
      b.level = saturate(1 - (s - afterStall) / w.rise);
    }

    b.travel += this.travelSeconds;
    b.turn = 1 - Math.abs(b.flow);
    b.seat = lerp(saturate(c.seedFill), 1, Easing.outCubic(saturate(s / seatSec)));
    b.fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
  }

  /** Under the glass, on the floor: it rides the cast out, then stays at the target. */
  private floorPoint(out: THREE.Vector3): THREE.Vector3 {
    const s = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    return this.pointAt(s, out);
  }

  private waistY(): number {
    const c = settings.hourglass;
    return c.waistHeight * c.zoneRadius * this.b.seat;
  }

  /** The neck of the glass. */
  private waistPoint(out: THREE.Vector3): THREE.Vector3 {
    this.floorPoint(out);
    out.y = this.waistY();
    return out;
  }

  /** The top of the heap. */
  private pileApex(out: THREE.Vector3): THREE.Vector3 {
    this.floorPoint(out);
    out.y = this.pileHeight();
    return out;
  }

  private pileHeight(): number {
    const c = settings.hourglass;
    return Math.max(0, this.waistY() * c.pileFill * saturate(this.b.level));
  }

  /** The heap's foot, from its height and the sand's angle of repose. */
  private pileRadius(height: number): number {
    const c = settings.hourglass;
    const slope = Math.tan(clamp(c.reposeAngle, 5, 85) * DEG);
    return Math.min(height / Math.max(slope, 0.05), c.pileMax * c.zoneRadius);
  }

  onSpawn(): void {
    this.grainEmitter.reset();
    this.dustEmitter.reset();
    this.moteEmitter.reset();

    this.warned = false;
    this.turned = false;
    this.travelSeconds = 0;
    this.seed = rand() * 100;

    // Gravity, borrowed: given back however the cast ends.
    this.grav = this.borrow(sceneHooks.acquire(Hook.GRAVITY, this));

    this.scour.setVisible(true);
    this.scour.clearMarks();

    this.resolveBeats(0);
    this.sync();
    this.castFx();
  }

  private sync(): void {
    this.waistPoint(_waist);
    this.gravity = this.syncGravity();
    this.syncHulls();
    this.syncScour();
    this.syncParticles(this.gravity);
    this.position.copy(_waist);
  }

  /** Writes the well of turned gravity around the glass, and reads back its scale at the waist. */
  private syncGravity(): number {
    const c = settings.hourglass;
    const b = this.b;

    if (this.grav) {
      this.grav
        .atPoint(_waist)
        .well(Math.max(0.05, c.gravityRadius * c.zoneRadius), clamp(c.gravityEdge, 0.01, 1))
        .scale(b.flow * c.gravityInside, c.gravityOutside)
        .blend(saturate(b.seat) * saturate(b.fade));
    }

    sceneHooks.apply();
    return sceneHooks.gravityAt(_waist.x, _waist.y, _waist.z);
  }

  /** The two cones. Their sizes are divided by what the medium's margin keeps empty, so the
   * settings mean the size of the sand and not of the hull around it. */
  private syncHulls(): void {
    const c = settings.hourglass;
    const g = settings.global;
    const b = this.b;
    const radius = c.zoneRadius;

    // The falling column: a cone that empties by shrinking.
    const open = lerp(1, saturate(c.bulbEmpty), saturate(b.level));
    const bulbR = Math.max(1e-3, c.bulbRadius * radius * b.seat * open);
    const bulbL = Math.max(1e-3, c.bulbHeight * radius * b.seat * open);
    const kSand = Math.max(1, c.hullSlack) / Math.max(0.2, 1 - c.sandMargin);
    this.sand
      .place(_waist)
      .setSize(bulbR * kSand, bulbR * kSand, bulbL * kSand)
      .setFade(b.fade * saturate(b.seat))
      .sync(c, g);

    // The heap: a cone that grows on its own angle of repose.
    const pileH = this.pileHeight();
    const pileR = this.pileRadius(pileH);
    const kDune = Math.max(1, c.hullSlack) / Math.max(0.2, 1 - c.duneMargin);
    _apex.set(_waist.x, Math.max(1e-3, pileH), _waist.z);
    this.dune
      .place(_apex)
      .setSize(Math.max(1e-3, pileR) * kDune, Math.max(1e-3, pileR) * kDune, Math.max(1e-3, pileH) * kDune)
      .setFade(b.fade * saturate(b.level * 8))
      .sync(c, g);

    // The advection, as a displacement: the shader multiplies these by its clock, so the noise
    // has moved by the flow's signed travel, and runs back when the flow turns.
    const clock = Math.max(frame.uTime.value, CLOCK_FLOOR);
    const carry = (b.travel * g.noiseSpeed) / clock;
    const su = this.sand.material.uniforms;
    su.uJet.value = -c.streamJet * carry;
    su.uRise.value = -c.streamFall * carry;
    const du = this.dune.material.uniforms;
    du.uJet.value = c.settleJet * carry;
    du.uRise.value = -c.settleFall * carry;
  }

  /** The floor the sand has scoured. */
  private syncScour(): void {
    const c = settings.hourglass;
    const g = settings.global;
    const b = this.b;

    _ground.centre = this.floorPoint(_floor);
    _ground.yaw = 0;
    _ground.height = c.scourHeight;
    _ground.radius = Math.max(0.1, c.scourSpread * c.zoneRadius);

    _ground.grow = Easing.outCubic(saturate(b.seat));
    _ground.recede = Easing.inQuad(saturate(1 - b.fade));
    _ground.fade = b.fade;
    _ground.seed = this.seed;

    _ground.edge = c.scourEdge;
    _ground.ragged = c.scourRagged;
    _ground.raggedScale = c.scourRaggedScale;
    _ground.warp = c.scourWarp;

    _ground.relief = c.scourRelief;
    _ground.normalStep = c.scourNormalStep;
    _ground.ambient = c.scourAmbient;
    _ground.wrap = c.scourWrap;
    _ground.specular = c.scourSpecular;
    _ground.gloss = c.scourGloss;
    _ground.parallax = c.scourParallax;

    _ground.depth = c.scourDepth;
    _ground.lift = c.scourLift;
    _ground.arms = c.scourArms;
    _ground.swirl = c.scourSwirl;
    _ground.sharp = c.scourSharp;
    _ground.detail = c.scourDetail;
    _ground.speed = c.scourTurn;

    _ground.additive = false;
    _ground.emissive = c.scourEmissive * lerp(1, c.scourTurnGlow, saturate(b.turn));
    _ground.opacity = c.scourOpacity;
    _ground.depthFade = c.scourDepthFade;
    _ground.colorBase = c.colorScourBase;
    _ground.colorEdge = c.colorScourEdge;
    _ground.colorGlow = c.colorScourGlow;
    _ground.colorDeep = c.colorScourDeep;

    _ground.noiseStrength = g.noiseStrength;
    _ground.noiseFrequency = g.noiseFrequency;
    _ground.noiseSpeed = g.noiseSpeed;
    _ground.opacityScale = g.opacity;

    this.scour.update(_ground);
  }

  /** `gravity`: the scale at the waist, so the grains fall the way the glass says. */
  private syncParticles(gravity: number): void {
    const c = settings.hourglass;
    const g = settings.global;

    this.grains.setGradient(getColor(c.colorGrainA), getColor(c.colorGrainB), getColor(c.colorGrainC), getColor(c.colorGrainD));
    this.grains.uniforms.uGravity.value.set(0, c.grainGravity * gravity, 0);
    this.grains.uniforms.uSizeScale.value = c.grainSize * g.particleSize * 7;
    this.grains.uniforms.uLifeScale.value = c.grainLifetime * 0.5 * g.particleLifetime;
    this.grains.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grains.uniforms.uOpacity.value = g.opacity;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise * gravity, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise * gravity, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = c.moteGlow * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;
  }

  /** The puff at the hand as the glass is thrown. */
  private castFx(): void {
    const c = settings.hourglass;
    const g = settings.global;

    _pos.copy(this.origin).addScaledVector(this.direction, c.handForward).setY(c.handHeight);

    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.seatBurstSize * 0.3,
      endRadius: c.seatBurstSize * 0.6 * g.explosionIntensity,
      life: 0.3,
      intensity: c.seatBurstIntensity * 0.7,
      opacity: 0.75,
      fresnel: 1.8,
      displace: 0.4,
      colorA: getColor(c.colorSeatA),
      colorB: getColor(c.colorSeatB),
      colorC: getColor(c.colorSeatC),
    });
    this.lightBoost = c.lightIntensity * 0.3 * g.explosionIntensity;
  }

  /** Grains through the neck, dust where they land and motes around the glass. `gravity` decides
   * which way is down: the grains leave the waist while it's positive and the heap once it has
   * turned. */
  private glassFx(dt: number, scale: number, gravity: number): void {
    const c = settings.hourglass;
    const g = settings.global;
    const time = frame.uTime.value;
    const b = this.b;
    const rate = Math.abs(b.flow) * scale;
    const falling = gravity >= 0;

    this.waistPoint(_waist);
    this.pileApex(_apex);
    const source = falling ? _waist : _apex;
    const sink = falling ? _apex : _waist;

    const grainCount = Math.round(this.grainEmitter.tick(dt, c.grainRate * rate) * g.particleCount);
    if (grainCount > 0) {
      _emit.position = source;
      _emit.radius = c.neckRadius;
      _emit.anchor = null;
      _emit.direction = _dir.set(0, falling ? -1 : 1, 0);
      _emit.speed = c.grainSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = c.grainSpread;
      _emit.inherit = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.grainLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = c.grainSpin;
      _emit.tint = null;
      _emit.time = time;
      this.grains.emit(grainCount, _emit);
    }

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * rate) * g.particleCount);
    if (dustCount > 0) {
      _pos.copy(sink);
      _emit.position = _pos;
      _emit.radius = c.dustSpread;
      _emit.anchor = null;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.35;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      // On a shell around the bulb, anywhere up its height.
      const bearing = rand() * TAU;
      const shell = c.bulbRadius * c.zoneRadius * c.moteShell * randRange(0.55, 1.1);
      _pos.copy(_waist);
      _pos.x += Math.cos(bearing) * shell;
      _pos.z += Math.sin(bearing) * shell;
      _pos.y = randRange(0.1, Math.max(0.2, _waist.y + c.bulbHeight * c.zoneRadius));
      _emit.position = _pos;
      _emit.radius = 0.25;
      _emit.anchor = null;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1;
      _emit.inherit = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }
  }

  onTravel(dt: number): void {
    this.resolveBeats(0);
    this.sync();
    this.glassFx(dt, saturate(this.b.seat), this.gravity);
  }

  onImpact(): void {
    const c = settings.hourglass;
    const g = settings.global;

    this.travelSeconds = this.age;
    this.resolveBeats(0);

    // The glass seats.
    this.waistPoint(_pos);
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.seatBurstSize * 0.25,
      endRadius: c.seatBurstSize * g.explosionIntensity,
      life: 0.5,
      intensity: c.seatBurstIntensity,
      opacity: 0.85,
      fresnel: 1.7,
      displace: 0.45,
      squash: 0.8,
      colorA: getColor(c.colorSeatA),
      colorB: getColor(c.colorSeatB),
      colorC: getColor(c.colorSeatC),
    });

    this.floorPoint(_pos);
    this.ctx.decals.spawn(DecalType.DUSTRING, _pos, {
      radius: c.scourSpread * c.zoneRadius * g.explosionIntensity,
      life: 1.1,
      intensity: 0.9,
      colorA: getColor(c.colorScourBase),
      colorB: getColor(c.colorScourEdge),
    });

    this.ctx.shake.add(c.seatShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    this.resolveBeats(t);
    const b = this.b;

    if (!this.warned && b.turn >= saturate(settings.hourglass.warnAt)) {
      this.warned = true;
      this.warnFx();
    }
    if (!this.turned && b.flow < 0) {
      this.turned = true;
      this.turnFx();
    }

    this.sync();
    this.glassFx(dt, t <= 1 ? 1 : b.fade, this.gravity);

    if (t <= 1) {
      this.ctx.shake.rumble(settings.hourglass.rumble * settings.global.cameraShake, dt);
    }
  }

  /** The flow has all but stopped: a thin shell and a ring say it's about to turn. */
  private warnFx(): void {
    const c = settings.hourglass;
    const g = settings.global;

    this.waistPoint(_pos);
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.warnBurstSize * 0.15,
      endRadius: c.warnBurstSize * g.explosionIntensity,
      life: 0.75,
      intensity: c.warnBurstIntensity,
      opacity: 0.7,
      fresnel: 2.4,
      displace: 0.25,
      colorA: getColor(c.colorWarnA),
      colorB: getColor(c.colorWarnB),
      colorC: getColor(c.colorWarnC),
    });

    this.floorPoint(_pos);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.warnRingRadius * g.explosionIntensity,
      life: 0.9,
      width: 0.04,
      intensity: c.warnRingIntensity,
      colorA: getColor(c.colorRingA),
      colorB: getColor(c.colorRingB),
    });

    this.ctx.flash.trigger(getColor(c.colorWarnFlash), c.warnFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  /** The turn: the heap throws its sand back up. */
  private turnFx(): void {
    const c = settings.hourglass;
    const g = settings.global;
    const time = frame.uTime.value;

    this.waistPoint(_pos);
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.turnBurstSize * 0.2,
      endRadius: c.turnBurstSize * g.explosionIntensity,
      life: 0.85,
      intensity: c.turnBurstIntensity,
      opacity: 0.9,
      fresnel: 1.6,
      displace: 0.55,
      squash: 0.85,
      colorA: getColor(c.colorTurnA),
      colorB: getColor(c.colorTurnB),
      colorC: getColor(c.colorTurnC),
    });

    this.pileApex(_pos);
    _pos.y = Math.max(0.05, _pos.y * 0.4);
    _emit.position = _pos;
    _emit.radius = Math.max(0.2, this.pileRadius(this.pileHeight()) * 0.9);
    _emit.anchor = null;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.grainSpeed * 2.2;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.85;
    _emit.inherit = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.75;
    _emit.life = c.grainLifetime * 1.6;
    _emit.lifeVariance = 0.5;
    _emit.spin = c.grainSpin * 1.4;
    _emit.tint = null;
    _emit.time = time;
    this.grains.emit(Math.round(c.grainBurst * g.particleCount), _emit);

    this.floorPoint(_pos);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.turnRingRadius * g.explosionIntensity,
      life: 0.7,
      width: 0.05,
      intensity: c.turnRingIntensity,
      colorA: getColor(c.colorRingA),
      colorB: getColor(c.colorRingB),
    });

    this.ctx.shake.add(c.turnShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorTurnFlash), c.turnFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onDestroy(): void {
    this.grav = null;
    this.warned = false;
    this.turned = false;
    this.travelSeconds = 0;
    this.sand.setFade(0);
    this.dune.setFade(0);
    this.scour.setVisible(false);
    this.scour.clearMarks();
  }

  dispose(): void {
    this.sand.dispose();
    this.dune.dispose();
    this.scour.dispose();
    super.dispose();
  }
}
