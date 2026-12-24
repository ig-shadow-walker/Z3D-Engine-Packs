// Sheet Lightning (the reference's abilities/storm/SheetLightningAbility.js): a far cast that
// strobes the scene's key light. The stage dims while it charges, then a train of flashes fires
// inside a slab of mist, each with its own strength and width, and one afterglow lets go.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { FilamentPaths, filamentLook } from "../../vfx/filament_paths";
import { Hook, type KeyLightToken, sceneHooks } from "../../vfx/scene_hooks";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";

/** Filaments it may draw at once, across its three roles: they're filled in order and the last
 * takes what's left. */
const CAPACITY = 48;

/** Nodes along one filament. */
const SAMPLES = 72;

/** Points across the zone one frame's motes are split between. */
const MOTE_BATCHES = 4;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _from = new THREE.Vector3();
const _to = new THREE.Vector3();
const _tint = new THREE.Color();
const _look = filamentLook();

/** 0..1 from a number, the same every time: a pulse must look the same whenever it's drawn. */
function hash1(n: number): number {
  const s = Math.sin(n * 127.1) * 43758.5453;
  return s - Math.floor(s);
}

export default class SheetLightning extends Ability {
  private paths!: FilamentPaths;
  private cloud!: VolumeHull;
  // The settings with the cloud's emission shadowed (it carries the pulse).
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private cloudView!: any;
  /** The scene's key light while a cast has it. */
  private sun: KeyLightToken | null = null;
  private seed = 0;
  /** So the opening jolt fires on the frame the sheet does. */
  private opened = false;
  private motes!: ParticleSystem;
  private haze!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private hazeEmitter!: RateEmitter;

  createShaders(): void {
    // The discharge: three roles, two draws.
    this.paths = new FilamentPaths(this.group, { samples: SAMPLES, capacity: CAPACITY, renderOrder: 11 });

    // The slab of mist it's buried in: a round footprint, and the one medium that scatters more
    // than it absorbs, so a light inside it reads through it.
    this.cloud = new VolumeHull({ hull: HullShape.CYLINDER, medium: Medium.MIST, prefix: "cloud", maxSteps: 32, additive: false, renderOrder: 12 });
    this.group.add(this.cloud.mesh);

    // A view of the settings: every key reads through to the block but `cloudEmission`, which is
    // worked out from the block's value each frame.
    this.cloudView = Object.create(settings.sheetlightning);

    this.sun = null;
    this.seed = 0;
    this.opened = false;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // What the flash catches in the air: there only while there's light.
    this.motes = particles.get("sheetlightning.motes", { capacity: 1600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.5 });
    this.motes.uniforms.uDrag.value = 1.9;
    this.motes.uniforms.uEndSize.value = 0.2;
    this.motes.uniforms.uSizeIn.value = 0.06;
    this.motes.uniforms.uFadeIn.value = 0.05;
    this.motes.uniforms.uFadeOut.value = 0.45;

    // The cloud's ragged underside, which hides what's behind it.
    this.haze = particles.get("sheetlightning.haze", { capacity: 900, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.3 });
    this.haze.uniforms.uDrag.value = 1.4;
    this.haze.uniforms.uEndSize.value = 2.6;
    this.haze.uniforms.uSizeIn.value = 0.16;
    this.haze.uniforms.uFadeIn.value = 0.2;
    this.haze.uniforms.uFadeOut.value = 0.4;

    this.moteEmitter = new RateEmitter();
    this.hazeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.paths.liveCount;
  }

  /** Seconds between pulses. */
  private period(): number {
    return 1 / Math.max(0.5, settings.sheetlightning.strobeRate);
  }

  /** Pulses in the train. */
  private flashCount(): number {
    return Math.max(1, Math.round(settings.sheetlightning.flashes));
  }

  /** The strobe train and its tail. */
  get impactDuration(): number {
    const c = settings.sheetlightning;
    const train = this.flashCount() * this.period();
    return Math.max(0.05, (train + Math.max(0.01, c.afterglow)) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.sheetlightning.fadeTime);
  }

  /** Seconds since the sheet fired; negative while it charges. */
  private clock(): number {
    if (this.phase === AbilityPhase.FADE) return this.impactDuration + this.fadeTime;
    if (this.phase === AbilityPhase.IMPACT) return this.impactTime;
    return -1;
  }

  /** One pulse of the train, 0..1: a hard attack and a fall, its strength and width from its
   * index and the cast's seed, and now and then a second stroke. */
  private pulseAt(index: number, local: number): number {
    const c = settings.sheetlightning;
    const decay = Math.max(0.2, c.flashDecay);
    const amp = 1 - saturate(c.flashVary) * hash1(index * 3.7 + this.seed);
    const width = Math.max(0.005, c.flashWidth) * (0.55 + 0.9 * hash1(index * 7.1 + this.seed + 4.3));

    let env = local >= 0 && local < width ? Math.pow(1 - local / width, decay) : 0;

    if (hash1(index * 11.9 + this.seed + 9.7) < saturate(c.doubleChance)) {
      const at = local - width * Math.max(0.2, c.doubleGap);
      if (at >= 0 && at < width) {
        env = Math.max(env, Math.pow(1 - at / width, decay) * Math.max(0, c.doubleLevel));
      }
    }
    return env * amp;
  }

  /** How lit the world is, 0..1, `t` seconds after the sheet fired. */
  private pulse(t: number): number {
    if (t < 0) return 0;
    const c = settings.sheetlightning;
    const period = this.period();
    const flashes = this.flashCount();
    const index = Math.floor(t / period);

    if (index >= flashes) {
      // The tail: one decay, no more snaps.
      const over = t - flashes * period;
      const tail = Math.max(0.01, c.afterglow);
      const k = saturate(1 - over / tail);
      return k * k * Math.max(0, c.afterglowLevel);
    }
    return this.pulseAt(index, t - index * period);
  }

  /** The cast's light rides the same envelope as the sun. */
  lightShimmer(): number {
    const c = settings.sheetlightning;
    const t = this.clock();
    if (t < 0) return saturate(c.keyCharge / Math.max(0.01, c.keyFlash));
    return Math.max(saturate(c.sheetIdle), this.pulse(t));
  }

  /** The zone's centre, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  get radius(): number {
    return Math.max(0.1, settings.sheetlightning.zoneRadius);
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.hazeEmitter.reset();
    this.opened = false;
    this.seed = rand() * 100;

    // The scene's sun, borrowed: given back however the cast ends.
    this.sun = this.borrow(sceneHooks.acquire(Hook.KEY_LIGHT, this));

    this.paths.visible = true;
    this.cloud.setFade(0);
    this.sync(0, 0);
  }

  /** Gives everything the settings and the beat. `env`: 0..1 how lit this frame is; `master`:
   * 0..1 the cast's own life. */
  private sync(env: number, master: number): void {
    const c = settings.sheetlightning;
    const g = settings.global;

    this.centrePoint(_centre);
    const R = this.radius;
    const span = R * Math.max(0.05, c.sheetSpan);

    this.syncKey(env, master);

    // The discharge. Every role is drawn whole: a sheet is already everywhere when it's seen.
    const main = Math.min(20, Math.max(0, Math.round(c.strands)));
    const cross = Math.min(CAPACITY - main, Math.max(0, Math.round(c.crossStrands)));
    const feelers = Math.min(CAPACITY - main - cross, Math.max(0, Math.round(c.feelerCount)));

    // The main fracture, running downrange through the cloud.
    _from.copy(_centre).addScaledVector(this.direction, -span);
    _to.copy(_centre).addScaledVector(this.direction, span);
    _from.y = c.sheetHeight;
    _to.y = c.sheetHeight;
    this.paths
      .role(0)
      .crack(_from, _to, c.crackAngle, c.crackLength, c.crackFalloff, c.crackSpread, c.crackStart, c.sheetSag, c.crackForkBias)
      .style(1, 1, 1, 1)
      .ends(0, 1, 0.35, 0.35)
      .draw(2, 0.08, -1e4, 0);
    this.paths.role(0).count = main;

    // The same fracture across it, lower down: two cuts at right angles make a sheet.
    _from.copy(_centre).addScaledVector(this.side, -span);
    _to.copy(_centre).addScaledVector(this.side, span);
    _from.y = c.sheetHeight - c.sheetDrop;
    _to.y = c.sheetHeight - c.sheetDrop;
    this.paths
      .role(1)
      .crack(_from, _to, c.crackAngle, c.crackLength, c.crackFalloff, c.crackSpread, c.crackStart, c.sheetSag * 0.6, c.crackForkBias)
      .style(1, 0.85, 1, 1)
      .ends(0, 1, 0.35, 0.35)
      .draw(2, 0.08, -1e4, 0);
    this.paths.role(1).count = cross;

    // The feelers hanging out of the belly, stopped well above the floor so they read as
    // reaching into the haze.
    _from.copy(_centre);
    _from.y = c.sheetHeight - c.sheetDrop * 0.5;
    _to.copy(_centre);
    _to.y = Math.max(c.feelerFloor, c.sheetHeight - c.feelerDrop);
    this.paths
      .role(2)
      .crack(_from, _to, c.crackAngle * 1.35, c.crackLength, c.crackFalloff, c.crackSpread * 1.4, c.crackStart, c.feelerSag, c.crackForkBias)
      .style(1, 0.7, 0.55, 1)
      .ends(0.1, 1, 0.2, 0.9)
      .draw(2, 0.1, c.feelerFloor, 0);
    this.paths.role(2).count = feelers;

    this.paths.role(3).count = 0;

    this.fillLook(env);
    this.paths.sync(_look, master, this.seed);

    // The cloud it's buried in. Its emission is the sheet: it rests at `cloudIdle` between
    // pulses, as ionised air keeps glowing a moment.
    const thickness = Math.max(0.1, c.cloudThickness);
    const view = this.cloudView;
    if (Object.getPrototypeOf(view) !== c) Object.setPrototypeOf(view, c);
    const idle = saturate(c.cloudIdle);
    view.cloudEmission = c.cloudEmission * (idle + (1 - idle) * env);

    _pos.copy(_centre);
    _pos.y = Math.max(0.2, c.cloudLift) - thickness * 0.5;
    this.cloud
      .place(_pos, this.direction)
      .setSize(R * Math.max(0.1, c.cloudSpan), thickness, R * Math.max(0.1, c.cloudSpan))
      .setFade(master)
      .sync(view, g);

    // Particles.
    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = c.sheetGlow * 0.5 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.haze.setGradient(getColor(c.colorHazeA), getColor(c.colorHazeB), getColor(c.colorHazeC), getColor(c.colorHazeD));
    this.haze.uniforms.uGravity.value.set(0, c.hazeRise, 0);
    this.haze.uniforms.uSizeScale.value = c.hazeSize * g.particleSize;
    this.haze.uniforms.uLifeScale.value = c.hazeLifetime * 0.5 * g.particleLifetime;
    this.haze.uniforms.uSpeedScale.value = c.hazeSpeed * g.particleSpeed;
    this.haze.uniforms.uOpacity.value = c.hazeOpacity * g.opacity * master;
    this.haze.uniforms.uTurbulence.value = 0.5 * g.turbulence;
  }

  /** Writes the sun: its brightness, its tint and how much of the scene's own sun still shows.
   * It's never aimed: a whole cloud base lights at once, so the shadows keep their bearings. */
  private syncKey(env: number, master: number): void {
    const c = settings.sheetlightning;
    const charging = this.phase === AbilityPhase.TRAVEL;

    // The charge ramps the weight in, not the brightness: the dim arrives as the world's own
    // light being taken away.
    const arm = saturate(this.age / Math.max(0.02, c.armTime));
    const level = charging ? Math.max(0, c.keyCharge) : lerp(Math.max(0, c.keyDark), Math.max(0, c.keyFlash), env);
    const weight = saturate(c.keyWeight) * (charging ? arm : master);

    _tint.copy(getColor(c.colorKeyDark)).lerp(getColor(c.colorKeyFlash), env);

    if (this.sun) this.sun.brightness(level).tint(_tint).blend(weight);
  }

  /** The filaments' look. The pulse touches only the glow, which rests at `sheetIdle`: the
   * fracture keeps its shape through the train, as strokes go down the same channel. */
  private fillLook(env: number): void {
    const c = settings.sheetlightning;
    const g = settings.global;
    const idle = saturate(c.sheetIdle);

    _look.width = c.sheetWidth;
    _look.glowWidth = c.sheetGlowWidth;
    _look.glowOpacity = c.sheetGlowOpacity;

    _look.jitter = c.sheetJitter;
    _look.jitterScale = c.sheetJitterScale;
    _look.octaves = c.sheetOctaves;
    _look.jitterFalloff = c.sheetJitterFalloff;
    _look.crawl = c.sheetCrawl;
    _look.pinch = c.sheetPinch;
    _look.restrike = c.sheetRestrike;

    _look.flicker = c.sheetFlicker;
    _look.flickerSpeed = c.sheetFlickerSpeed;
    _look.strandFlash = c.sheetStrandFlash;

    _look.coreSharp = c.sheetCoreSharp;
    _look.glowFalloff = c.sheetGlowFalloff;
    _look.softFade = c.sheetSoftFade;

    _look.opacity = c.sheetOpacity;
    _look.glow = c.sheetGlow * (idle + (1 - idle) * env);
    _look.colorCore = c.colorSheetCore;
    _look.colorInner = c.colorSheetInner;
    _look.colorOuter = c.colorSheetOuter;
    _look.colorHalo = c.colorSheetHalo;

    _look.randomness = g.randomness;
    _look.noiseStrength = g.noiseStrength;
    _look.noiseFrequency = g.noiseFrequency;
    _look.noiseSpeed = g.noiseSpeed;
    _look.opacityScale = g.opacity;
    _look.glowScale = g.glow;
  }

  /** Motes and haze. The motes' rate follows the pulse: the air is only seeded while there's
   * light to find it with. */
  private airFx(dt: number, env: number, master: number): void {
    const c = settings.sheetlightning;
    const g = settings.global;
    const time = frame.uTime.value;
    const R = this.radius;

    this.centrePoint(_centre);

    let moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * env) * g.particleCount);
    if (moteCount > 0) {
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.7;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      const batches = Math.min(moteCount, MOTE_BATCHES);
      const per = Math.ceil(moteCount / batches);
      while (moteCount > 0) {
        // Through the whole column of air under the cloud, not a shell at its base.
        _pos.copy(_centre);
        _pos.y = Math.max(0.4, c.cloudLift) * (0.15 + 0.75 * rand());
        _emit.position = _pos;
        _emit.radius = R * 0.9;
        this.motes.emit(Math.min(per, moteCount), _emit);
        moteCount -= per;
      }
    }

    const hazeCount = Math.round(this.hazeEmitter.tick(dt, c.hazeRate * master) * g.particleCount);
    if (hazeCount > 0) {
      _pos.copy(_centre);
      _pos.y = Math.max(0.2, c.cloudLift) - Math.max(0.1, c.cloudThickness) * 0.5;
      _emit.position = _pos;
      _emit.radius = R * Math.max(0.1, c.cloudSpan) * 0.8;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.hazeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 1.4;
      _emit.sizeVariance = 0.6;
      _emit.life = c.hazeLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0.25;
      _emit.tint = null;
      _emit.time = time;
      this.haze.emit(hazeCount, _emit);
    }
  }

  onTravel(dt: number): void {
    const c = settings.sheetlightning;

    // The cloud fades in with the charge; the fracture stays dark.
    const arm = saturate(this.age / Math.max(0.02, c.armTime));
    this.sync(0, arm);

    // The cast's light sits at the sheet's height, so the train rakes down.
    this.centrePoint(this.position);
    this.position.y = Math.max(0.2, c.sheetHeight);

    this.airFx(dt, 0, arm);
  }

  onImpact(): void {
    // The train is worked out from the impact's clock; only the jolt waits for it.
    this.opened = false;
  }

  onFade(dt: number, _t: number): void {
    const c = settings.sheetlightning;

    const t = this.clock();
    const env = this.pulse(t);
    // The hook and the cloud let go together over `releaseTime`, from the end of the impact.
    const master = this.phase === AbilityPhase.FADE ? 1 - saturate(this.fadeTime / Math.max(0.05, c.releaseTime)) : 1;

    if (!this.opened && t >= 0) {
      this.opened = true;
      this.ctx.shake.add(c.openShake * settings.global.explosionIntensity);
    }

    this.sync(env, master);

    this.centrePoint(this.position);
    this.position.y = Math.max(0.2, c.sheetHeight);

    this.airFx(dt, env * master, master);
    // A low roll, weighted by the pulse.
    this.ctx.shake.rumble(c.rollRumble * env * master, dt);
  }

  onDestroy(): void {
    sceneHooks.reclaim(this);
    this.sun = null;
    this.opened = false;
    this.paths.clear();
    this.paths.visible = false;
    this.cloud.setFade(0);
  }

  dispose(): void {
    this.paths.dispose();
    this.cloud.dispose();
    super.dispose();
  }
}
