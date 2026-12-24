// Skyfracture (the reference's abilities/aether/SkyfractureAbility.js): the effect arrives
// before the cause.
//
// A white fracture pattern inks itself across the floor along the cast line with nothing above
// it: no shake, no dust, no light in the sky. `skyGap` later the sky splits along the same
// shape, and `pressureGap` after that the pressure arrives.
//
// The floor pattern and the sky pattern are the same pattern in plan view. A crack is a pure
// function of the seed and the trunk's ends, so two strips given the same seed, the same branch
// settings and two parallel trunks of the same length make the same geometry, one moved in y.
// The floor copy is placed far enough below the floor that no branch can reach back up, and the
// strip's floor clamp then lands every vertex on `groundHeight` without touching x or z: an
// exact projection from above.
//
// They are two strips, not two roles of one: the per-filament roll reads the filament's index
// across the whole strip, so a second role would roll a different fracture.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { clamp, Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { FilamentPaths, type FilamentLook } from "../../vfx/filament_paths";
import { GroundField, GroundMode, type GroundParams } from "../../vfx/ground_field";
import { Shell, ShellMode, type ShellState } from "../../vfx/shell";

const _up = new THREE.Vector3(0, 1, 0);
const _from = new THREE.Vector3();
const _to = new THREE.Vector3();
const _mid = new THREE.Vector3();
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();

// Two look bags, one a copy, so neither is read with the other's colours in it.
const _skyLook: FilamentLook = {};
const _floorLook: FilamentLook = {};
const _wet: GroundParams = {};
const _emit = {} as Emit;

type Global = typeof settings.global;

/** What differs between the two copies' looks. */
interface Own {
  width: number;
  glowWidth: number;
  glowOpacity: number;
  flicker: number;
  flickerSpeed: number;
  strandFlash: number;
  coreSharp: number;
  glowFalloff: number;
  softFade: number;
  opacity: number;
  glow: number;
  colorCore: string;
  colorInner: string;
  colorOuter: string;
  colorHalo: string;
}

export default class Skyfracture extends Ability {
  /** Beat one: built first and drawn first. */
  private floorPaths!: FilamentPaths;
  private skyPaths!: FilamentPaths;
  /** The wet stone. Laid over the floor, not added to it: the floor under the fracture has to
   * go darker and glossier for the white filaments to read as a reflection lying in something. */
  private wet!: GroundField;
  /** Beat three: a nearly invisible shell, centred on the line. */
  private wave!: Shell;
  /** Both copies read the same one. */
  private seed = 0;
  /** The cast's age when the front landed. */
  private landedAt = 0;
  /** Latched so the sky's one-shot goes on one frame, and the pressure's. */
  private tore = false;
  private burst = false;
  /** Filaments drawn now. */
  private live = 0;
  private shellState!: ShellState & { origin: THREE.Vector3; axis: THREE.Vector3; side: THREE.Vector3 };

  private dust!: ParticleSystem;
  private glint!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private glintEmitter!: RateEmitter;

  createShaders(): void {
    // Both strips get the same samples and capacity, so a filament's index means the same thing
    // in both, which keeps the seeds lined up.
    this.floorPaths = new FilamentPaths(this.group, { samples: 96, capacity: 24, renderOrder: 8 });
    this.skyPaths = new FilamentPaths(this.group, { samples: 96, capacity: 24, renderOrder: 12 });

    this.wet = new GroundField(this.group, { mode: GroundMode.WET, additive: false, name: "skyfracture.wet" });

    this.wave = new Shell({ mode: ShellMode.PRESSURE, prefix: "wave", renderOrder: 14 });
    this.group.add(this.wave.group);
    this.shapes.push(...this.wave.shapes);

    this.seed = 0;
    this.landedAt = 0;
    this.tore = false;
    this.burst = false;
    this.live = 0;

    this.shellState = { origin: new THREE.Vector3(), axis: new THREE.Vector3(0, 1, 0), side: new THREE.Vector3(1, 0, 0), span: 0, t: 0, fade: 1, seed: 0 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Beat three only.
    this.dust = particles.get("skyfracture.dust", { capacity: 2000, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.dust.uniforms.uDrag.value = 1.7;
    this.dust.uniforms.uEndSize.value = 3.4;
    this.dust.uniforms.uSizeIn.value = 0.1;
    this.dust.uniforms.uFadeIn.value = 0.14;
    this.dust.uniforms.uFadeOut.value = 0.35;

    // Beat two: what falls out of a hole in the sky.
    this.glint = particles.get("skyfracture.glint", { capacity: 1400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.glint.uniforms.uDrag.value = 0.9;
    this.glint.uniforms.uEndSize.value = 0.2;
    this.glint.uniforms.uSizeIn.value = 0.05;
    this.glint.uniforms.uFadeIn.value = 0.05;
    this.glint.uniforms.uFadeOut.value = 0.5;

    this.dustEmitter = new RateEmitter();
    this.glintEmitter = new RateEmitter();
  }

  /** The whole reversed sequence happens inside the impact phase, so the phase is at least as
   * long as the sequence. */
  get impactDuration(): number {
    const c = settings.skyfracture;
    const total = c.skyGap + c.skyDraw + c.pressureGap + c.pressureRise + c.lifetime;
    return Math.max(0.05, total * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.skyfracture.fadeTime);
  }

  get instanceCount(): number {
    // Both copies, both passes.
    return this.live * 4;
  }

  /** The trunk's start in plan, on the floor. */
  private planFrom(out: THREE.Vector3): THREE.Vector3 {
    return out.copy(this.origin).addScaledVector(this.direction, settings.skyfracture.crackLead);
  }

  /** The trunk's end in plan, on the floor. */
  private planTo(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out);
  }

  /** How far below the floor the flattened copy has to sit for the floor clamp to be an exact
   * projection. A crack walks two generations: a first branch's tip is `len * lengthFrac` from
   * its root and a second's `len * lengthFrac^2 * depthFalloff` further, so the worst case in y
   * is the sum, with the sag's bow on top. The kink can't add to it: the floor copy runs with
   * no ground damping, so its kink has no y at all. */
  private sinkDepth(): number {
    const c = settings.skyfracture;
    const span = Math.max(0.1, this.length);
    const f = Math.max(0, c.crackLengthFrac);
    const reach = span * (f + f * f * Math.max(0, c.crackDepthFalloff));
    return reach + Math.abs(c.skySag) + Math.max(0, c.groundClearance);
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.glintEmitter.reset();

    this.seed = rand() * 100;
    this.landedAt = 0;
    this.tore = false;
    this.burst = false;
    this.live = 0;

    this.wet.setVisible(true);
    this.wave.visible = true;
    this.floorPaths.visible = true;
    this.skyPaths.visible = true;

    this.sync(0, 0, 0, 0);
  }

  /** The live settings and the three beats, into everything. `floorT`: how much of the floor
   * pattern has inked. `skyT`: how much of the sky has torn open. `waveT`: the pressure front's
   * own life. `heal`: the way back to an undisturbed room. All 0..1. */
  private sync(floorT: number, skyT: number, waveT: number, heal: number): void {
    const c = settings.skyfracture;
    const g = settings.global;

    const count = Math.max(1, Math.round(c.crackCount));
    this.live = count;
    const master = 1 - Easing.inCubic(heal);

    this.planFrom(_from);
    this.planTo(_to);
    _mid.addVectors(_from, _to).multiplyScalar(0.5);

    // Beat one: the floor copy, sunk and then clamped.
    const sink = c.groundHeight - this.sinkDepth();
    _from.y = sink;
    _to.y = sink;

    const floorRole = this.floorPaths.role(0);
    floorRole.count = count;
    floorRole
      // No bow on the floor copy: the sag only moves y, which the clamp flattens.
      .crack(_from, _to, c.crackAngle, c.crackLengthFrac, c.crackDepthFalloff, c.crackSpread, c.crackStart, 0, c.crackForkBias)
      // No ground damping: the kink keeps its plan offset and loses its y.
      .style(1, 1, 0, 0)
      .ends(0, 1, 0, 1)
      .draw(floorT * (1 + c.floorTipLength * 2), c.floorTipLength, c.groundHeight, c.floorTipGlow);

    this.fillLook(_floorLook, g, {
      width: c.floorWidth,
      glowWidth: c.floorGlowWidth,
      glowOpacity: c.floorGlowOpacity,
      flicker: c.floorFlicker,
      flickerSpeed: c.floorFlickerSpeed,
      strandFlash: c.floorStrandFlash,
      coreSharp: c.floorCoreSharp,
      glowFalloff: c.floorGlowFalloff,
      softFade: c.floorSoftFade,
      opacity: c.floorOpacity,
      // The reflection brightens when there is something to reflect.
      glow: c.floorGlow + c.floorSkyBoost * skyT,
      colorCore: c.colorFloorCore,
      colorInner: c.colorFloorInner,
      colorOuter: c.colorFloorOuter,
      colorHalo: c.colorFloorHalo,
    });
    this.floorPaths.sync(_floorLook, master, this.seed);

    // Beat two: the same crack, lifted. One height at both ends: a tilted trunk would give the
    // crack a different frame to branch off.
    _from.y = c.skyHeight;
    _to.y = c.skyHeight;

    const skyRole = this.skyPaths.role(0);
    skyRole.count = count;
    skyRole
      .crack(_from, _to, c.crackAngle, c.crackLengthFrac, c.crackDepthFalloff, c.crackSpread, c.crackStart, c.skySag, c.crackForkBias)
      .style(1, 1, 0, 1)
      .ends(0, 1, 0, 1)
      .draw(skyT * (1 + c.skyTipLength * 2), c.skyTipLength, -1e4, c.skyTipGlow);

    this.fillLook(_skyLook, g, {
      width: c.skyWidth,
      glowWidth: c.skyGlowWidth,
      glowOpacity: c.skyGlowOpacity,
      flicker: c.skyFlicker,
      flickerSpeed: c.skyFlickerSpeed,
      strandFlash: c.skyStrandFlash,
      coreSharp: c.skyCoreSharp,
      glowFalloff: c.skyGlowFalloff,
      softFade: c.skySoftFade,
      opacity: c.skyOpacity,
      glow: c.skyGlow,
      colorCore: c.colorSkyCore,
      colorInner: c.colorSkyInner,
      colorOuter: c.colorSkyOuter,
      colorHalo: c.colorSkyHalo,
    });
    // `skyT` gates the draw; this gates the whole strip, so its halo isn't sitting in the sky at
    // no length before the gap has run out.
    this.skyPaths.sync(_skyLook, master * (skyT > 0 ? 1 : 0), this.seed);

    // The wet stone under all of it.
    _mid.y = 0;
    _wet.centre = _mid;
    // The field's own +Z is downrange, so the yaw is the cast's bearing.
    _wet.yaw = Math.atan2(this.direction.x, this.direction.z);
    _wet.height = c.groundHeight * 0.5;
    _wet.radius = Math.max(0.5, this.length * 0.5 * c.wetSpan + c.wetMargin);
    _wet.grow = floorT;
    _wet.recede = heal;
    _wet.fade = master;
    _wet.seed = this.seed;
    _wet.edge = c.wetEdge;
    _wet.ragged = c.wetRagged;
    _wet.raggedScale = c.wetRaggedScale;
    _wet.warp = c.wetWarp;
    _wet.relief = c.wetRelief;
    _wet.normalStep = c.wetNormalStep;
    _wet.ambient = c.wetAmbient;
    _wet.wrap = c.wetWrap;
    _wet.specular = c.wetSpecular;
    _wet.gloss = c.wetGloss;
    _wet.parallax = c.wetParallax;
    _wet.cell = c.wetCell;
    _wet.lift = c.wetLift;
    _wet.depth = c.wetDepth;
    _wet.detail = c.wetDetail;
    _wet.speed = c.wetSpeed;
    _wet.flow = c.wetFlow;
    _wet.windAngle = c.wetWind;
    _wet.additive = false;
    _wet.emissive = c.wetEmissive;
    _wet.opacity = c.wetOpacity;
    _wet.depthFade = c.wetDepthFade;
    _wet.colorBase = c.colorWetBase;
    _wet.colorEdge = c.colorWetEdge;
    _wet.colorGlow = c.colorWetGlow;
    _wet.colorDeep = c.colorWetDeep;
    _wet.noiseStrength = g.noiseStrength;
    _wet.noiseFrequency = g.noiseFrequency;
    _wet.noiseSpeed = g.noiseSpeed;
    _wet.opacityScale = g.opacity;
    this.wet.update(_wet);

    // Beat three: the pressure front.
    const shell = this.shellState;
    shell.origin.copy(_mid);
    shell.axis.copy(_up);
    shell.side.copy(this.side);
    shell.span = this.length;
    shell.t = waveT;
    shell.fade = master * (waveT > 0 ? 1 : 0);
    shell.seed = this.seed;
    this.wave.sync(c, shell, g);

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.glint.setGradient(getColor(c.colorGlintA), getColor(c.colorGlintB), getColor(c.colorGlintC), getColor(c.colorGlintD));
    this.glint.uniforms.uGravity.value.set(0, c.glintFall, 0);
    this.glint.uniforms.uSizeScale.value = c.glintSize * g.particleSize * 7;
    this.glint.uniforms.uLifeScale.value = c.glintLifetime * 0.5 * g.particleLifetime;
    this.glint.uniforms.uSpeedScale.value = g.particleSpeed;
    this.glint.uniforms.uOpacity.value = g.opacity;
    this.glint.uniforms.uGlow.value = 1.4 * g.glow;
    this.glint.uniforms.uTurbulence.value = c.glintTurbulence * g.turbulence;
  }

  /** One copy's look. The kink group and the restrike clock come from the shared settings for
   * both copies: with no ground damping the floor copy drops the vertical half of the kink and
   * keeps the plan half identical to the sky's. */
  private fillLook(look: FilamentLook, g: Global, own: Own): void {
    const c = settings.skyfracture;

    look.jitter = c.crackJitter;
    look.jitterScale = c.crackJitterScale;
    look.octaves = c.crackOctaves;
    look.jitterFalloff = c.crackJitterFalloff;
    look.crawl = c.crackCrawl;
    look.pinch = c.crackPinch;
    look.restrike = c.crackRestrike;

    look.width = own.width;
    look.glowWidth = own.glowWidth;
    look.glowOpacity = own.glowOpacity;
    look.flicker = own.flicker;
    look.flickerSpeed = own.flickerSpeed;
    look.strandFlash = own.strandFlash;
    look.coreSharp = own.coreSharp;
    look.glowFalloff = own.glowFalloff;
    look.softFade = own.softFade;
    look.opacity = own.opacity;
    look.glow = own.glow;
    look.colorCore = own.colorCore;
    look.colorInner = own.colorInner;
    look.colorOuter = own.colorOuter;
    look.colorHalo = own.colorHalo;

    look.randomness = g.randomness;
    look.noiseStrength = g.noiseStrength;
    look.noiseFrequency = g.noiseFrequency;
    look.noiseSpeed = g.noiseSpeed;
    look.opacityScale = g.opacity;
    look.glowScale = g.glow;
  }

  /** Seconds since the floor pattern finished inking. */
  private get sinceLanding(): number {
    return Math.max(0, this.age - this.landedAt);
  }

  onTravel(dt: number): void {
    const c = settings.skyfracture;

    // Beat one, and nothing else.
    this.sync(this.u, 0, 0, 0);

    this.position.copy(this.pointAt(this.u, _pos));
    this.position.y = c.groundHeight;

    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  /** The only thing that happens when the front lands is that a clock starts. */
  onImpact(): void {
    this.landedAt = this.age;
  }

  onFade(dt: number, t: number): void {
    const c = settings.skyfracture;
    const g = settings.global;

    const since = this.sinceLanding;
    const heal = saturate(t - 1);

    const skyT = saturate((since - c.skyGap) / Math.max(0.01, c.skyDraw));
    const waveT = saturate((since - c.skyGap - c.skyDraw - c.pressureGap) / Math.max(0.01, c.pressureRise));

    this.sync(1, skyT, waveT, heal);

    // The light climbs to the fracture as it opens.
    this.pointAt(0.5, this.position);
    this.position.y = lerp(c.groundHeight, c.skyHeight * 0.75, Easing.outQuad(skyT));

    // Beat two's one-shot.
    if (!this.tore && skyT > 0) {
      this.tore = true;
      this.ctx.flash.trigger(getColor(c.colorSkyFlash), c.skyFlash * g.explosionIntensity);
      this.lightBoost = c.lightIntensity * 0.9 * g.explosionIntensity;
      this.glintBurst(Math.round(c.glintBurst * g.particleCount));
    }

    // Beat three's one-shot.
    if (!this.burst && waveT > 0) {
      this.burst = true;
      this.ctx.shake.add(c.pressureShake * g.explosionIntensity * g.cameraShake);
      this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
    }

    // The two continuous emitters, each gated by its own beat.
    if (skyT > 0) this.glintFx(dt, skyT * (1 - heal));
    if (waveT > 0) this.dustFx(dt, waveT, (1 - waveT * 0.4) * (1 - heal));
  }

  /** Motes shaken loose along the sky fracture and falling out of it. */
  private glintFx(dt: number, scale: number): void {
    const c = settings.skyfracture;
    const g = settings.global;
    const count = Math.round(this.glintEmitter.tick(dt, c.glintRate * scale) * g.particleCount);
    if (count <= 0) return;

    this.pointAt(randRange(0.02, 1), _pos);
    _pos.y = c.skyHeight;
    _emit.position = _pos;
    _emit.radius = this.length * 0.22;
    _emit.direction = _dir.set(0, -1, 0);
    _emit.speed = c.glintSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.glintLifetime;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.glint.emit(count, _emit);
  }

  /** The one-shot on the frame the sky opens. */
  private glintBurst(count: number): void {
    if (count <= 0) return;
    const c = settings.skyfracture;

    this.pointAt(0.5, _pos);
    _pos.y = c.skyHeight;
    _emit.position = _pos;
    _emit.radius = this.length * 0.45;
    _emit.direction = _dir.set(0, -1, 0);
    _emit.speed = c.glintSpeed * 1.8;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.13;
    _emit.sizeVariance = 0.8;
    _emit.life = c.glintLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.glint.emit(count, _emit);
  }

  /** Dust lifted off the floor by the pressure front, at the radius the shell has reached. */
  private dustFx(dt: number, waveT: number, scale: number): void {
    const c = settings.skyfracture;
    const g = settings.global;
    const count = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (count <= 0) return;

    const radius = this.wave.radius;
    // Around the ring, not inside it.
    const theta = randRange(0, Math.PI * 2);
    const r = radius * randRange(0.82, 1.0);
    this.pointAt(0.5, _pos);
    _pos.x += Math.cos(theta) * r;
    _pos.z += Math.sin(theta) * r;
    _pos.y = 0.1;

    _emit.position = _pos;
    _emit.radius = clamp(radius * 0.1, 0.2, 2.5);
    _emit.direction = _dir.set(Math.cos(theta) * 0.6, 1, Math.sin(theta) * 0.6).normalize();
    _emit.speed = c.dustSpeed * (1 - waveT * 0.5);
    _emit.speedVariance = 0.75;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 1.1;
    _emit.sizeVariance = 0.5;
    _emit.life = c.dustLifetime;
    _emit.lifeVariance = 0.45;
    _emit.spin = 0.35;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.dust.emit(count, _emit);
  }

  onDestroy(): void {
    this.live = 0;
    this.floorPaths.clear();
    this.skyPaths.clear();
    this.wet.setVisible(false);
    this.wave.visible = false;
  }

  dispose(): void {
    this.floorPaths.dispose();
    this.skyPaths.dispose();
    this.wet.dispose();
    this.wave.dispose();
    super.dispose();
  }
}
