// Railcoil (the reference's abilities/storm/RailcoilAbility.js): the shot that is already there.
//
// There is no travelling front. The front is held at the caster for the whole wind-up while
// helical coils collapse inward along the barrel, and on the frame they meet it is at the
// target: a channel the length of the cast exists one frame after none did. Everything after
// that is decay, three things at once: the hot palette of the tube and the filaments cools to a
// cold one, the channel droops, and it breaks. The tube's width collapses early and leaves the
// filaments, drawn as up to three disconnected segments, each eaten from one end on a clock
// offset by a noise sample at its own place on the channel, so it comes apart in a different
// order every cast.
//
// A cast keeps one seed and two flags. The decay clock is
// (age - windUp - flashHold) / (lifetime + fadeTime), worked out again every frame.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { clamp, Easing, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { FilamentPaths, type FilamentLook } from "../../vfx/filament_paths";
import { Tube, TubePath, type TubeState } from "../../vfx/tube";
import type { Shape } from "../../wesl";

/** Samples along one filament: a 26 m segment at 80 nodes is a node every 32 cm. */
const FILAMENT_SAMPLES = 80;
/** Filaments across all four roles. */
const FILAMENT_CAPACITY = 40;
/** Role 0 is the coil that survives the shot; roles 1..3 are channel segments. */
const RINGDOWN_ROLE = 0;
/** Roles left for the break-up: `segments` stops here. */
const MAX_SEGMENTS = 3;

const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _from = new THREE.Vector3();
const _to = new THREE.Vector3();
const _emit = {} as Emit;
/** The look handed to the filaments, filled from the settings every frame. */
const _look: FilamentLook = {};

type Config = typeof settings.railcoil;
type Global = typeof settings.global;

export default class Railcoil extends Ability {
  /** The channel: the only part with a solid silhouette. */
  private channel!: Tube;
  /** Four collapsing coils during the wind-up, then one ring-down coil and three segments. */
  private paths!: FilamentPaths;
  /** Rolled each cast so two shots don't break up in the same order. */
  private seed = 0;
  /** The one-shot at the muzzle has run. */
  private fired = false;
  /** The front has been handed to the impact phase. */
  private handedOver = false;
  private state!: TubeState & { origin: THREE.Vector3; target: THREE.Vector3; side: THREE.Vector3 };

  private sparks!: ParticleSystem;
  private motes!: ParticleSystem;
  private smoke!: ParticleSystem;
  private sparkEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;

  createShaders(): void {
    // Straight: a rail shot is a chord; the sag lives on the filaments.
    this.channel = new Tube({ path: TubePath.STRAIGHT, prefix: "channel", nodes: 72, sides: 18, renderOrder: 11 });
    this.group.add(this.channel.group);
    this.shapes.push(...this.channel.shapes);

    this.paths = new FilamentPaths(this.group, { samples: FILAMENT_SAMPLES, capacity: FILAMENT_CAPACITY, renderOrder: 12 });

    this.seed = 0;
    this.fired = false;
    this.handedOver = false;

    this.state = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 0, fade: 1, widthFade: 1, seed: 0, time: 0 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Sparks: rail metal, thrown out of the muzzle and shed off the channel while it is hot.
    this.sparks = particles.get("railcoil.sparks", { capacity: 3000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.5;
    this.sparks.uniforms.uEndSize.value = 0.22;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    // The ionised air the channel leaves behind: these outlive the channel.
    this.motes = particles.get("railcoil.motes", { capacity: 2600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.7;
    this.motes.uniforms.uEndSize.value = 0.18;
    this.motes.uniforms.uSizeIn.value = 0.05;
    this.motes.uniforms.uFadeIn.value = 0.07;
    this.motes.uniforms.uFadeOut.value = 0.4;

    this.smoke = particles.get("railcoil.smoke", { capacity: 1400, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.smoke.uniforms.uDrag.value = 1.8;
    this.smoke.uniforms.uEndSize.value = 3.0;
    this.smoke.uniforms.uSizeIn.value = 0.12;
    this.smoke.uniforms.uFadeIn.value = 0.18;
    this.smoke.uniforms.uFadeOut.value = 0.32;

    this.sparkEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    // Filaments are drawn twice (halo and core); the channel is three layers.
    return this.paths.liveCount * 2 + this.channel.drawCalls;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.railcoil.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.railcoil.fadeTime);
  }

  /** Seconds the coils take to close. */
  private get windUp(): number {
    return Math.max(0.01, settings.railcoil.windUp);
  }

  /** How far the coils have collapsed, 0..1. */
  private get charge(): number {
    return saturate(this.age / this.windUp);
  }

  /** True once the coils have met and the shot exists. */
  private get armed(): boolean {
    return this.age >= this.windUp;
  }

  /** How far through the decay the channel is, 0..1: the shot begins when the coils meet,
   * stands at full white for `flashHold`, then dies over `lifetime + fadeTime`. */
  private get decay(): number {
    const c = settings.railcoil;
    const span = Math.max(0.05, c.lifetime * settings.global.lifetime + c.fadeTime);
    return saturate((this.age - this.windUp - Math.max(0, c.flashHold)) / span);
  }

  /** The channel gutters harder the deader it is. */
  lightShimmer(): number {
    const c = settings.railcoil;
    const depth = saturate(c.lightFlicker) * (0.3 + 0.7 * this.decay);
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const noise = hash11(step * 1.7 + 3.1);
    return 1 - depth * noise;
  }

  /** The breech, at the caster's hip. */
  private breechPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.railcoil;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** The muzzle: the far end of the barrel, where the coils meet. */
  private muzzlePoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.railcoil;
    this.breechPoint(out);
    return out.addScaledVector(this.direction, c.barrelLength);
  }

  /** A point `f` of the way along the barrel, 0 the breech, 1 the muzzle. */
  private barrelPoint(f: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.railcoil;
    this.breechPoint(out);
    return out.addScaledVector(this.direction, c.barrelLength * f);
  }

  /** A point `s` of the way along the shot, muzzle to target, with the sag applied. The droop
   * is one arch over the whole span, so the broken segments stay parts of a single line. */
  private shotPoint(s: number, droop: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.railcoil;
    const t = saturate(s);
    this.muzzlePoint(out);
    // The far end of the shot is the end of the cast line, not the end of the barrel.
    _dir.copy(this.origin).addScaledVector(this.direction, this.length).sub(out);
    _dir.y = c.endHeight - out.y;
    out.addScaledVector(_dir, t);
    out.y += droop * Math.sin(t * Math.PI);
    return out;
  }

  /** Metres the dead channel has drooped by, at this point in the decay. */
  private droop(): number {
    const c = settings.railcoil;
    return -c.channelSag * Math.pow(this.decay, Math.max(0.05, c.channelSagCurve));
  }

  /** The front is at the caster or at the target, with no frame in which it is anywhere else;
   * the frame's seconds aren't read. The hand-over to the impact phase is held back by
   * `flashHold`, so the full-length shot gets one beat at full white before the decay. */
  advance(_dt: number): boolean {
    const c = this.config;
    const armed = this.age >= Math.max(0.01, c.windUp);

    this.front = armed ? this.length : 0;
    this.u = armed ? 1 : 0;
    this.pointAt(this.u, this.position);

    const done = this.age >= Math.max(0.01, c.windUp) + Math.max(0, c.flashHold);
    const handOver = done && !this.handedOver;
    this.handedOver = done;
    return handOver;
  }

  onSpawn(): void {
    this.sparkEmitter.reset();
    this.moteEmitter.reset();
    this.smokeEmitter.reset();

    this.seed = rand() * 100;
    this.fired = false;
    this.handedOver = false;

    this.paths.clear();
    this.channel.visible = true;
    this.sync(1);
  }

  /** Everything the spell draws. `phaseFade`: 1 while the cast is lit, falling to 0 at the end. */
  private sync(phaseFade: number): void {
    const c = settings.railcoil;
    const g = settings.global;
    const decay = this.decay;
    // The cooling ramp: one number, read by the tube and the filaments alike.
    const cool = Math.pow(decay, Math.max(0.05, c.coolCurve));

    this.syncChannel(c, g, phaseFade, decay, cool);
    this.syncFilaments(c, g, phaseFade, decay, cool);
    this.syncParticleLook(c, g);
  }

  /** The tube: drawn only once the shot exists, and collapsing as it dies. */
  private syncChannel(c: Config, g: Global, phaseFade: number, decay: number, cool: number): void {
    const state = this.state;

    this.muzzlePoint(state.origin);
    // The tube is straight, so its far end goes on the sagged curve's end.
    this.shotPoint(1, this.droop(), state.target);
    state.side.copy(this.side);
    state.progress = this.armed ? 1 : 0;
    state.widthFade = lerp(1, 0.08, saturate(decay / Math.max(0.02, c.channelCollapse)));
    state.fade = phaseFade * (1 - Easing.inQuad(decay));
    state.seed = this.seed;
    state.time = this.age;

    this.channel.sync(c, state, g);
    for (const shape of this.channel.shapes) this.cool(shape.u, c, cool);
  }

  /** Blends a shape's four colours from the hot palette towards the cold one, straight after
   * whoever owns them wrote the hot values. */
  private cool(u: Shape["u"], c: Config, k: number): void {
    (u.uColorCore.value as THREE.Color).lerp(getColor(c.colorCoolCore), k);
    (u.uColorInner.value as THREE.Color).lerp(getColor(c.colorCoolInner), k);
    (u.uColorOuter.value as THREE.Color).lerp(getColor(c.colorCoolOuter), k);
    (u.uColorHalo.value as THREE.Color).lerp(getColor(c.colorCoolHalo), k);
  }

  private fillLook(c: Config, g: Global): void {
    _look.width = c.width;
    _look.glowWidth = c.glowWidth;
    _look.glowOpacity = c.glowOpacity;
    _look.jitter = c.jitter;
    _look.jitterScale = c.jitterScale;
    _look.octaves = c.octaves;
    _look.jitterFalloff = c.jitterFalloff;
    _look.crawl = c.crawl;
    _look.pinch = c.pinch;
    _look.restrike = c.restrike;
    _look.flicker = c.flicker;
    _look.flickerSpeed = c.flickerSpeed;
    _look.strandFlash = c.strandFlash;
    _look.coreSharp = c.coreSharp;
    _look.glowFalloff = c.glowFalloff;
    _look.softFade = c.softFade;
    _look.opacity = c.opacity;
    _look.glow = c.glow;
    // The hot palette; the cold end is applied to the uniforms afterwards.
    _look.colorCore = c.channelColorCore;
    _look.colorInner = c.channelColorInner;
    _look.colorOuter = c.channelColorOuter;
    _look.colorHalo = c.channelColorHalo;
    _look.randomness = g.randomness;
    _look.noiseStrength = g.noiseStrength;
    _look.noiseFrequency = g.noiseFrequency;
    _look.noiseSpeed = g.noiseSpeed;
    _look.opacityScale = g.opacity;
    _look.glowScale = g.glow;
  }

  /** The four role slots: coils before the shot, the ring-down and the broken channel after it. */
  private syncFilaments(c: Config, g: Global, phaseFade: number, decay: number, cool: number): void {
    if (this.armed) this.layDecay(c, decay);
    else this.layCoils(c);

    this.fillLook(c, g);
    this.paths.sync(_look, phaseFade, this.seed);
    for (const shape of this.paths.shapes) this.cool(shape.u, c, cool);
  }

  /** The wind-up: `coilCount` helices collapsing inward along the barrel. One number, `gather`,
   * slides the coils' centres to the muzzle, shortens their spans to nothing and closes their
   * radii. */
  private layCoils(c: Config): void {
    const count = clamp(Math.round(c.coilCount), 1, 4);
    const gather = Math.pow(this.charge, Math.max(0.05, c.coilGather));
    const radius = lerp(c.coilRadius, c.coilRadiusEnd, gather);
    // The coils brighten as they close.
    const bright = c.coilDim * (0.3 + 0.7 * this.charge);
    const half = Math.max(0.5 * c.coilSpan * (1 - gather), 0.004);

    for (let i = 0; i < 4; i++) {
      const role = this.paths.role(i);
      if (i >= count) {
        role.retire();
        continue;
      }
      const base = (i + 0.5) / count;
      const centre = lerp(base, 1, gather);
      this.barrelPoint(saturate(centre - half), _from);
      this.barrelPoint(saturate(centre + half), _to);

      role.count = Math.max(1, Math.round(c.coilFilaments));
      role
        .helix(_from, _to, radius, radius * 0.82, c.coilTurns, c.coilSpin, c.coilLift, c.coilSpread, c.coilTaper)
        .style(c.coilKink, c.coilWidth, bright, 1)
        .ends(0.7, 0.7, 0.85, 0.85)
        .draw(2, 0.08, -1e4, 0);
    }
  }

  /** The decay: one ring-down coil, and the channel broken into segments. Role 0 keeps being
   * the same coil, so it answers to the coil's own radius, kink, width, spread and taper. */
  private layDecay(c: Config, decay: number): void {
    // Role 0: the coil that survives.
    const alive = saturate(1 - decay / Math.max(0.02, c.ringdownLife));
    const ring = this.paths.role(RINGDOWN_ROLE);
    const filaments = Math.round(c.ringdownFilaments);
    if (alive <= 0 || filaments <= 0) {
      ring.retire();
    } else {
      const droop = this.droop();
      this.shotPoint(0, droop, _from);
      this.shotPoint(1, droop, _to);
      ring.count = filaments;
      // It starts at the radius the coils closed to and blooms outward as it unwinds.
      const radius = lerp(c.coilRadiusEnd, c.ringdownRadius, 1 - alive);
      ring
        .helix(_from, _to, radius, radius * 0.6, c.ringdownTurns, c.ringdownSpin, 0, c.coilSpread, c.coilTaper)
        .style(c.coilKink, c.coilWidth, c.ringdownDim * alive, 1)
        .ends(0.8, 0.8, 0.9, 0.9)
        .draw(2, 0.1, -1e4, 0);
    }

    // Roles 1..3: the channel, coming apart.
    const segments = clamp(Math.round(c.segments), 1, MAX_SEGMENTS);
    const droop = this.droop();
    const gap = Math.max(0, c.segmentGap) * 0.5;
    const tip = Math.max(0.01, c.dissolveTip);
    const stagger = clamp(c.dissolveStagger, 0, 0.95);
    const spread = Math.max(0, c.segmentSpread);

    for (let i = 0; i < MAX_SEGMENTS; i++) {
      const role = this.paths.role(i + 1);
      if (i >= segments) {
        role.retire();
        continue;
      }

      const a = saturate(i / segments + gap);
      const b = saturate((i + 1) / segments - gap);
      const mid = (a + b) * 0.5;

      // The dissolve clock, sampled along the channel rather than off the index, so the order
      // doesn't depend on how many segments there are.
      const noise = hash11(mid * c.dissolveNoise + this.seed * 0.137);
      const k = saturate((decay - noise * stagger) / Math.max(0.05, 1 - stagger));
      if (k >= 1) {
        role.retire();
        continue;
      }

      this.shotPoint(a, droop, _from);
      this.shotPoint(b, droop, _to);
      // Half of them are eaten from the far end: the front only clips from the top of the
      // path, so the anchors are swapped.
      const reverse = noise > 0.5;
      const from = reverse ? _to : _from;
      const to = reverse ? _from : _to;

      // The chord deviation of this stretch of the shared sag arch.
      const localSag = droop * (Math.sin(mid * Math.PI) - 0.5 * (Math.sin(a * Math.PI) + Math.sin(b * Math.PI)));

      role.count = Math.max(1, Math.round(c.segmentFilaments));
      role
        .line(from, to, localSag, spread * 0.35, spread, 1.0, 0.2, 0.25, 1)
        // It frays as it goes: a dying segment kinks harder and thins out.
        .style(c.segmentKink * (1 + k * c.segmentFray), c.segmentWidth * (1 - 0.55 * k), 1 - k, 1)
        .ends(0.7, 0.7, 0.9, 0.9)
        .draw(1 + tip - k * (1 + 2 * tip), tip, -1e4, 0.5);
    }
  }

  /** The three particle systems' looks. */
  private syncParticleLook(c: Config, g: Global): void {
    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = 0.7 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
    this.sparks.uniforms.uTurbulence.value = 0.25 * g.turbulence;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 0.9 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.3 * g.turbulence;
  }

  /** The shot, on the frame the coils meet. */
  private fire(): void {
    const c = settings.railcoil;
    const g = settings.global;
    const time = frame.uTime.value;

    this.muzzlePoint(_pos);

    this.ctx.bursts.spawn(BurstMode.STORM, _pos, {
      radius: c.muzzleSize * 0.15,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.4,
      intensity: c.muzzleIntensity,
      opacity: 0.9,
      fresnel: 1.6,
      displace: 0.5,
      squash: 0.7,
      colorA: getColor(c.colorMuzzleA),
      colorB: getColor(c.colorMuzzleB),
      colorC: getColor(c.colorMuzzleC),
    });

    _emit.position = _pos;
    _emit.radius = 0.18;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.sparkSpeed * 2.4;
    _emit.speedVariance = 0.7;
    // Tight: metal coming off a rail, not a firework.
    _emit.spread = 0.32;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.24;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.fireSparks * g.particleCount), _emit);

    // The scorch line, laid whole because the shot arrived whole.
    const marks = Math.max(0, Math.round(c.scorchMarks));
    for (let i = 0; i < marks; i++) {
      const s = marks > 1 ? i / (marks - 1) : 0.5;
      this.shotPoint(s, 0, _pos);
      _pos.y = 0.012;
      _pos.addScaledVector(this.side, randRange(-c.scorchJitter, c.scorchJitter));
      this.ctx.decals.spawn(DecalType.SCORCH, _pos, {
        radius: c.scorchRadius * randRange(0.75, 1.3),
        life: c.scorchLife,
        intensity: c.scorchIntensity,
        colorA: getColor(c.colorScorch),
        colorB: getColor(c.colorScorchEmber),
        height: 0.012,
      });
    }

    this.ctx.shake.add(c.recoilShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFireFlash), c.fireFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * c.fireLight * g.explosionIntensity;
  }

  /** Sparks, motes and haze off the channel while it dies. */
  private channelFx(dt: number): void {
    const c = settings.railcoil;
    const g = settings.global;
    const time = frame.uTime.value;
    const decay = this.decay;
    const droop = this.droop();
    // Sparks only while it is hot; motes all the way, and hardest at the end.
    const hot = 1 - saturate(decay / Math.max(0.02, c.channelCollapse));

    const sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * hot) * g.particleCount);
    if (sparkCount > 0) {
      this.shotPoint(rand(), droop, _pos);
      _emit.position = _pos;
      _emit.radius = 0.14;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.sparkSpeed * 0.5;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.14;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.sparks.emit(sparkCount, _emit);
    }

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * (0.35 + 0.65 * decay)) * g.particleCount);
    if (moteCount > 0) {
      this.shotPoint(rand(), droop, _pos);
      _emit.position = _pos;
      _emit.radius = 0.3;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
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

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate) * g.particleCount);
    if (smokeCount > 0) {
      this.shotPoint(rand(), droop, _pos);
      _emit.position = _pos;
      _emit.radius = 0.4;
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
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }
  }

  /** Sparks spat out of the barrel while the coils close. */
  private chargeFx(dt: number): void {
    const c = settings.railcoil;
    const g = settings.global;
    const charge = this.charge;

    const count = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * 0.35 * charge) * g.particleCount);
    if (count <= 0) return;

    this.barrelPoint(randRange(0.2, 1), _pos);
    _emit.position = _pos;
    _emit.radius = c.coilRadius * (1 - charge) + 0.06;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.4).setY(0.5).normalize();
    _emit.speed = c.sparkSpeed * 0.5;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime * 0.7;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(count, _emit);
  }

  onTravel(dt: number): void {
    const c = settings.railcoil;
    const g = settings.global;

    // The one-shot goes on the frame the front jumped, not on the phase change.
    if (this.armed && !this.fired) {
      this.fired = true;
      this.fire();
    }

    this.sync(1);

    if (this.armed) {
      this.lightAt();
      this.channelFx(dt);
    } else {
      this.muzzlePoint(this.position);
      this.chargeFx(dt);
      this.ctx.shake.rumble(c.chargeShake * this.charge * g.cameraShake, dt);
    }
  }

  /** Nothing loud here: the shot already happened, `flashHold` ago. */
  onImpact(): void {
    this.lightAt();
  }

  onFade(dt: number, t: number): void {
    // The look is driven by the decay, which spans both halves; this only takes the last of it
    // off at the very end.
    const fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));
    this.sync(fade);
    this.lightAt();
    this.channelFx(dt);
  }

  /** Puts the light on the channel: near the muzzle at first, drifting downrange as it cools. */
  private lightAt(): void {
    this.shotPoint(lerp(0.15, 0.5, this.decay), this.droop(), this.position);
  }

  onDestroy(): void {
    this.paths.clear();
    this.channel.visible = false;
    this.fired = false;
    this.handedOver = false;
  }

  dispose(): void {
    this.channel.dispose();
    this.paths.dispose();
    super.dispose();
  }
}
