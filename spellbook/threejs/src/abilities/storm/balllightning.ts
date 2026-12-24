// Fulminant Orb (the reference's abilities/storm/BalllightningAbility.js): a caged ball of
// current that walks downrange.
//
// The filaments orbit rather than radiate: great slow loops round a point, each on its own
// inclined plane, so they pass in front of the orb and behind it. Inside the cage is a pressure
// shell, nearly all rim; the cage is sized in multiples of that shell's live radius, so it opens
// in step when the shell expands at the discharge. It travels at walking pace, bobbing and
// drifting off the aim line, and lays a wake of burns on the floor. Now and then a spike earths
// it; once it has landed the spike stays and a ring of ground current runs round the footprint.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { FilamentPaths, type FilamentRole, filamentLook } from "../../vfx/filament_paths";
import { Shell, ShellMode, type ShellState } from "../../vfx/shell";

const TAU = Math.PI * 2;

/** Samples along one filament: an orbit is a smooth curve with no corners to resolve. */
const SAMPLES = 72;

/** Filaments across the cage, the spike and the ring. */
const CAPACITY = 48;

// Role slots on the shared strip, structural first: the capacity is handed out in role order,
// so the cage can't be starved by the ring.
const ROLE_CAGE = 0;
const ROLE_SPIKE = 1;
const ROLE_RING = 2;

const _orb = new THREE.Vector3();
const _pole = new THREE.Vector3();
const _from = new THREE.Vector3();
const _to = new THREE.Vector3();
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _emit = {} as Emit;

type Config = typeof settings.balllightning;

export default class BallLightning extends Ability {
  private paths!: FilamentPaths;
  private cageRole!: FilamentRole;
  private spikeRole!: FilamentRole;
  private ringRole!: FilamentRole;
  /** The pressure ball the cage is wrapped round. */
  private shell!: Shell;
  private look = filamentLook();
  private state!: ShellState & { origin: THREE.Vector3; axis: THREE.Vector3; side: THREE.Vector3 };
  /** Rolled each cast so no two orbs wear the same cage. */
  private seed = 0;
  /** 0..1 of the discharge, from the phase clock. */
  private discharge = 0;
  /** When the orb landed, seconds of age; -1 until it has. */
  private impactAt = -1;
  /** Metres of travel already paid out in wake burns. */
  private wakeDistance = 0;

  private motes!: ParticleSystem;
  private sparks!: ParticleSystem;
  private smoke!: ParticleSystem;
  private debris!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private sparkEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;

  createShaders(): void {
    this.paths = new FilamentPaths(this.group, { samples: SAMPLES, capacity: CAPACITY, renderOrder: 11 });
    this.cageRole = this.paths.role(ROLE_CAGE);
    this.spikeRole = this.paths.role(ROLE_SPIKE);
    this.ringRole = this.paths.role(ROLE_RING);

    // A pressure shell sweeps its polar angle a full half-turn: a ball, not a dome.
    this.shell = new Shell({ mode: ShellMode.PRESSURE, prefix: "orb", nodes: 48, sides: 48, renderOrder: 14 });
    this.group.add(this.shell.group);
    this.shapes.push(...this.shell.shapes);

    this.state = { origin: new THREE.Vector3(), axis: new THREE.Vector3(0, 1, 0), side: new THREE.Vector3(1, 0, 0), span: 0, t: 0, fade: 1, seed: 0 };

    this.seed = 0;
    this.discharge = 0;
    this.impactAt = -1;
    this.wakeDistance = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // The ionised air the orb drags with it: what gives the orb a volume to read against.
    this.motes = particles.get("balllightning.motes", { capacity: 2400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 2.2;
    this.motes.uniforms.uEndSize.value = 0.18;
    this.motes.uniforms.uSizeIn.value = 0.06;
    this.motes.uniforms.uFadeIn.value = 0.1;
    this.motes.uniforms.uFadeOut.value = 0.45;

    // Sparks shed by the cage.
    this.sparks = particles.get("balllightning.sparks", { capacity: 2400, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.5;
    this.sparks.uniforms.uEndSize.value = 0.25;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    // Haze off the wake. Not additive, so it occludes.
    this.smoke = particles.get("balllightning.smoke", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.smoke.uniforms.uDrag.value = 1.8;
    this.smoke.uniforms.uEndSize.value = 3.0;
    this.smoke.uniforms.uSizeIn.value = 0.12;
    this.smoke.uniforms.uFadeIn.value = 0.16;
    this.smoke.uniforms.uFadeOut.value = 0.3;

    // Chips, at the discharge only.
    this.debris = particles.get("balllightning.debris", { capacity: 1000, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.debris.uniforms.uDrag.value = 0.25;
    this.debris.uniforms.uEndSize.value = 0.8;
    this.debris.uniforms.uFadeOut.value = 0.7;

    this.moteEmitter = new RateEmitter();
    this.sparkEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.paths.liveCount + this.shell.instanceCount;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.balllightning.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.balllightning.fadeTime);
  }

  /** The hum: two sines whose rates are in an awkward ratio, summed and folded into 0..1, so
   * the light wobbles without a countable pulse. */
  lightShimmer(): number {
    const c = settings.balllightning;
    const first = Math.sin(this.age * c.humRate * TAU);
    const second = Math.sin(this.age * c.humRate * c.humBeat * TAU + 1.7);
    return 1 - saturate(c.humDepth) * (0.5 - 0.25 * (first + second));
  }

  /** Where the orb is. The bob and the drift are worked out from the age, not accumulated. */
  private orbPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.balllightning;
    const u = saturate(this.u);
    this.pointAt(u, out);
    // The forward and the lateral offset both ease out of the hand.
    out.addScaledVector(this.direction, c.handForward * (1 - u));
    out.addScaledVector(this.side, c.handSide * (1 - u));
    out.addScaledVector(this.side, Math.sin(this.age * c.wanderRate * TAU) * c.wanderAmp * u);
    out.y = lerp(c.handHeight, c.endHeight, u) + Math.sin(this.age * c.bobRate * TAU) * c.bobAmp;
    return out;
  }

  /** The earthing spike's brightness, 0 when there is none. The clock is cut into `earthRate`
   * slots a second and the slot's number decides; once the orb has landed the spike is
   * permanent. */
  private spikeLevel(c: Config): number {
    if (this.phase !== AbilityPhase.TRAVEL) return 1;
    const rate = Math.max(0.05, c.earthRate);
    const slot = Math.floor(this.age * rate);
    if (hash11(this.seed * 3.17 + slot * 61.7) >= saturate(c.earthChance)) return 0;
    const within = this.age * rate - slot;
    return 1 - saturate(within / Math.max(0.02, c.earthDuty));
  }

  /** Where on the shell the current spike leaves. */
  private spikeFrom(c: Config, out: THREE.Vector3): THREE.Vector3 {
    const rate = Math.max(0.05, c.earthRate);
    const slot = Math.floor(this.age * rate);
    const angle = hash11(this.seed + slot * 17.31) * TAU;
    const r = this.shell.radius;
    this.orbPoint(out);
    out.addScaledVector(this.side, Math.cos(angle) * r * c.spikeExit);
    out.addScaledVector(this.direction, Math.sin(angle) * r * c.spikeExit);
    out.y -= r * c.spikeDrop;
    return out;
  }

  private fillLook(): void {
    const c = settings.balllightning;
    const g = settings.global;
    const l = this.look;

    l.width = c.width;
    l.glowWidth = c.glowWidth;
    l.glowOpacity = c.glowOpacity;
    l.jitter = c.jitter;
    l.jitterScale = c.jitterScale;
    l.octaves = c.octaves;
    l.jitterFalloff = c.jitterFalloff;
    l.crawl = c.crawl;
    l.pinch = c.pinch;
    l.restrike = c.restrike;
    l.flicker = c.flicker;
    l.flickerSpeed = c.flickerSpeed;
    l.strandFlash = c.strandFlash;
    l.coreSharp = c.coreSharp;
    l.glowFalloff = c.glowFalloff;
    l.softFade = c.softFade;
    l.opacity = c.opacity;
    l.glow = c.glow;
    l.colorCore = c.colorCore;
    l.colorInner = c.colorInner;
    l.colorOuter = c.colorOuter;
    l.colorHalo = c.colorHalo;

    l.randomness = g.randomness;
    l.noiseStrength = g.noiseStrength;
    l.noiseFrequency = g.noiseFrequency;
    l.noiseSpeed = g.noiseSpeed;
    l.opacityScale = g.opacity;
    l.glowScale = g.glow;
  }

  /** One frame of the orb: the shell, then the three roles, then the look. The shell goes
   * first: two of the roles are sized in multiples of its radius, which only means this frame's
   * once it has been synced. `fade`: 1 while lit, falling to 0 as it dies. */
  private sync(fade: number): void {
    const c = settings.balllightning;
    const g = settings.global;
    const state = this.state;

    this.orbPoint(state.origin);
    state.axis.set(0, 1, 0);
    state.side.copy(this.side);
    state.span = this.length;
    state.t = this.discharge;
    state.fade = fade;
    state.seed = this.seed;
    this.shell.sync(c, state, g);

    this.fillLook();
    this.syncCage(c, fade);
    this.syncSpike(c, fade);
    this.syncRing(c, fade);
    this.paths.sync(this.look, fade, this.seed);
  }

  /** The cage: loops round the orb. The pole is a point along the mean orbital axis, leaning
   * along the heading by `orbitLean` metres, which tips the whole cage into the travel. */
  private syncCage(c: Config, fade: number): void {
    const role = this.cageRole;
    const count = Math.round(c.orbitCount * (this.impactAt < 0 ? 1 : c.orbitBurst));
    if (count < 1) return void role.retire();

    this.orbPoint(_orb);
    _pole.copy(_orb).addScaledVector(this.direction, c.orbitLean);
    _pole.y += 1;

    role.count = count;
    role.orbit(_orb, _pole, this.shell.radius * c.orbitRadius, c.orbitArc, c.orbitSpin, c.orbitWobble, c.orbitTilt, c.orbitTiltSpread, c.orbitJitter);
    role.style(c.orbitKink, c.orbitWidth, c.orbitDim * fade, c.orbitGroundDamp);
    // Both ends loose and tapered.
    role.ends(1, 1, 1, 1);
    role.draw(2, 0.1, -1e4, 0);
  }

  /** The occasional earthing spike, and the permanent one after it lands. */
  private syncSpike(c: Config, fade: number): void {
    const role = this.spikeRole;
    const level = this.spikeLevel(c);
    if (level <= 0) return void role.retire();

    const grounded = this.impactAt >= 0;
    role.count = Math.max(1, Math.round(c.spikeStrands * (grounded ? c.spikeBurst : 1)));

    this.spikeFrom(c, _from);
    _to.copy(_from);
    // Never a zero-length line, even when the orb has sunk to the floor.
    _to.y = Math.min(c.spikeFloor, _from.y - 0.05);
    _to.addScaledVector(this.side, (hash11(this.seed + 4.9) - 0.5) * 2 * c.spikeWander);

    role.line(_from, _to, c.spikeSag, c.spikeNear, c.spikeSpread, c.spikeCurve, c.spikeTwist, c.spikeTwistSpeed, c.spikeConverge);
    role.style(c.spikeKink, c.spikeWidth, c.spikeDim * level * fade, c.spikeGroundDamp);
    role.ends(0, 1, 0, 1);
    role.draw(2, 0.12, c.spikeFloor, c.spikeTipGlow);
  }

  /** The ring of ground current the discharge lays down: arcs travelling round the footprint. */
  private syncRing(c: Config, fade: number): void {
    const role = this.ringRole;
    if (this.impactAt < 0 || c.ringCount < 1) return void role.retire();

    const since = this.age - this.impactAt;
    const grow = saturate(since / Math.max(0.02, c.ringGrow));

    this.pointAt(1, _from);
    _from.y = c.ringFloor;
    _pole.set(_from.x, _from.y + 1, _from.z);

    role.count = Math.round(c.ringCount);
    role.rim(_from, _pole, this.shell.radius * c.ringRadius, c.ringSpan, c.ringSpeed, c.ringLift, c.ringJitter, c.ringHug, c.ringPhase);
    role.style(c.ringKink, c.ringWidth, c.ringDim * fade, c.ringGroundDamp);
    role.ends(1, 1, 1, 1);
    role.draw(grow + c.ringTip, c.ringTip, c.ringFloor, c.ringTipGlow);
  }

  /** The live gradients and scales of all four particle systems. */
  private syncParticles(): void {
    const c = settings.balllightning;
    const g = settings.global;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = c.glow * 0.5 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.glow * 0.6 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
    this.sparks.uniforms.uTurbulence.value = 0.25 * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.35 * g.turbulence;

    this.debris.setGradient(getColor(c.colorDebrisA), getColor(c.colorDebrisB), getColor(c.colorDebrisC), getColor(c.colorDebrisD));
    this.debris.uniforms.uGravity.value.set(0, c.debrisGravity, 0);
    this.debris.uniforms.uSizeScale.value = c.debrisSize * g.particleSize * 7;
    this.debris.uniforms.uLifeScale.value = c.debrisLifetime * 0.5 * g.particleLifetime;
    this.debris.uniforms.uSpeedScale.value = g.particleSpeed;
    this.debris.uniforms.uOpacity.value = g.opacity;
  }

  /** Motes, sparks and smoke shed while the orb is alive. Motes are born on the shell, not at
   * its centre. `scale`: thinned once the orb is only discharging. */
  private orbFx(dt: number, scale: number): void {
    const c = settings.balllightning;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = this.shell.radius;

    this.orbPoint(_orb);

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      _emit.position = _orb;
      _emit.radius = radius * c.moteShell;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.08;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    const sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * scale) * g.particleCount);
    if (sparkCount > 0) {
      _emit.position = _orb;
      _emit.radius = radius * c.orbitRadius;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.9;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.14;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.sparks.emit(sparkCount, _emit);
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale) * g.particleCount);
    if (smokeCount > 0) {
      // Off the floor under the orb: the wake smouldering, not the orb.
      _pos.set(_orb.x, 0.15, _orb.z);
      _emit.position = _pos;
      _emit.radius = c.scorchRadius * 2.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.8;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }
  }

  /** The wake of burns the orb leaves on the floor as it passes over it. */
  private wakeFx(): void {
    const c = settings.balllightning;
    const step = 1 / Math.max(0.05, c.wakeRate);

    while (this.front - this.wakeDistance >= step) {
      this.wakeDistance += step;
      const s = saturate(this.wakeDistance / this.length);
      this.pointAt(s, _pos);

      this.ctx.decals.spawn(DecalType.ARC, _pos, {
        radius: c.wakeRadius * randRange(0.7, 1.2),
        life: c.wakeLife,
        width: c.wakeBranches,
        intensity: c.wakeIntensity,
        colorA: getColor(c.colorEmber),
        colorB: getColor(c.colorArc),
      });
      this.ctx.decals.spawn(DecalType.SCORCH, _pos, {
        radius: c.scorchRadius * randRange(0.7, 1.3),
        life: c.scorchLife,
        intensity: c.scorchIntensity,
        colorA: getColor(c.colorScorch),
        colorB: getColor(c.colorEmber),
        height: 0.015,
      });
    }
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.sparkEmitter.reset();
    this.smokeEmitter.reset();

    this.seed = rand() * 100;
    this.discharge = 0;
    this.impactAt = -1;
    this.wakeDistance = 0;

    this.shell.visible = true;
    this.syncParticles();
    this.sync(1);
    this.orbPoint(this.position);

    const c = settings.balllightning;
    const g = settings.global;
    this.orbPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.STORM, _pos, {
      radius: c.muzzleSize * 0.2,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.35,
      intensity: c.muzzleIntensity,
      opacity: 0.9,
      fresnel: 1.5,
      displace: 0.4,
      colorA: getColor(c.colorMuzzleA),
      colorB: getColor(c.colorMuzzleB),
      colorC: getColor(c.colorMuzzleC),
    });
    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
  }

  onTravel(dt: number): void {
    this.sync(1);
    this.syncParticles();
    // The light rides the orb, not the floor line.
    this.orbPoint(this.position);

    this.orbFx(dt, 1);
    this.wakeFx();
    this.ctx.shake.rumble(settings.balllightning.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.balllightning;
    const g = settings.global;
    const time = frame.uTime.value;

    this.impactAt = this.age;
    this.orbPoint(_orb);
    this.pointAt(1, _pos);

    // The shell of ionised air the cage becomes.
    this.ctx.bursts.spawn(BurstMode.STORM, _orb, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.8,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.6,
      displace: 0.55,
      squash: 0.85,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that snaps outward across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.7,
      width: 0.05,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // A wide burn where it grounded out: the wake burn, scaled up.
    this.ctx.decals.spawn(DecalType.ARC, _pos, {
      radius: c.wakeRadius * 3.4,
      life: c.wakeLife * 1.8,
      width: c.wakeBranches,
      intensity: c.wakeIntensity * 1.6,
      colorA: getColor(c.colorEmber),
      colorB: getColor(c.colorArc),
    });
    this.ctx.decals.spawn(DecalType.SCORCH, _pos, {
      radius: c.scorchRadius * 3.0,
      life: c.scorchLife * 1.4,
      intensity: c.scorchIntensity * 1.4,
      colorA: getColor(c.colorScorch),
      colorB: getColor(c.colorEmber),
      height: 0.015,
    });

    // The cage letting go.
    _emit.position = _orb;
    _emit.radius = 0.35;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.4).setY(0.7).normalize();
    _emit.speed = c.sparkSpeed * 2.6;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.2;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime * 1.6;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.burstSparks * g.particleCount), _emit);

    _emit.radius = this.shell.radius;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.moteSpeed * 3.0;
    _emit.spread = 1.0;
    _emit.size = 0.1;
    _emit.life = c.moteLifetime * 1.4;
    this.motes.emit(Math.round(c.burstMotes * g.particleCount), _emit);

    _emit.position = _pos;
    _emit.radius = c.scorchRadius * 2.4;
    _emit.speed = c.debrisSpeed * 1.8;
    _emit.spread = 0.85;
    _emit.size = 0.14;
    _emit.life = c.debrisLifetime * 1.3;
    _emit.spin = 10;
    this.debris.emit(Math.round(c.burstDebris * g.particleCount), _emit);

    _emit.speed = c.smokeSpeed * 2.4;
    _emit.spread = 1.0;
    _emit.size = 1.4;
    _emit.life = c.smokeLifetime * 1.3;
    _emit.spin = 0.5;
    this.smoke.emit(Math.round(38 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.impactLightPunch * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // `t` runs 0..1 through the discharge, then 1..2 as it dies. The shell's expansion is
    // driven by the first half and holds through the second.
    this.discharge = saturate(t);
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));

    this.sync(fade);
    this.syncParticles();
    this.orbPoint(this.position);
    this.orbFx(dt, fade * lerp(0.7, 0.2, saturate(t - 1)));
  }

  onDestroy(): void {
    this.paths.clear();
    this.shell.visible = false;
    this.discharge = 0;
    this.impactAt = -1;
    this.wakeDistance = 0;
  }

  dispose(): void {
    this.paths.dispose();
    this.shell.dispose();
    super.dispose();
  }
}
