// Godspear (the reference's abilities/lumen/GodspearAbility.js): a colonnade of lit air walked
// down the aimed line. A rank of volumetric light shafts stands along the cast, leaning with the
// sun by `shaftTilt`; each shaft is a real in-scattering integral, brightest seen along its own
// axis, and lands in a bright band on the floor that comes from the same integral. A caustic net
// (the canopy's light, folded) runs in a lane down the line, its front locked to the sweep.
//
// Four beats. Sweep: a lit window `sweepWidth` wide runs from the caster's feet to the far end.
// Flood: on landing the window opens to the whole rank over `floodTime`. Retract: over the fade
// it closes back down by `retract` while it dims. Out.
//
// A cast keeps one seed; every metre is worked out from the settings each frame. The only
// particles are ash off the floor under the band, tinted by how lit the shafts are where it's
// born.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { Caustics, CausticShape, CausticSource, causticsParams } from "../../vfx/caustics";
import { LightShaft, ShaftLayout, lightShaftParams } from "../../vfx/light_shaft";

/** The most shafts in the colonnade. */
const MAX_SHAFTS = 8;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _anchor = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _axis = new THREE.Vector3(0, -1, 0);
const _sun = new THREE.Vector3(0, 1, 0);
const _probe = new THREE.Vector3();
const _tint = new THREE.Color();

/** Filled from `settings.godspear` every frame. */
const _shaft = lightShaftParams();
const _net = causticsParams();

export default class Godspear extends Ability {
  private shafts!: LightShaft;
  private net!: Caustics;
  private ash!: ParticleSystem;
  private ashEmitter!: RateEmitter;
  /** The one roll a cast makes. */
  private _seed = 0;
  /** Shafts drawn this frame. */
  private _live = 0;

  createShaders(): void {
    // LINE: the cast is a line and the rank is the line.
    this.shafts = new LightShaft(this.group, {
      capacity: MAX_SHAFTS,
      layout: ShaftLayout.LINE,
      sides: 12,
      maxSteps: 48,
      renderOrder: 10,
      name: "Godspear:Shafts",
    });

    // SCROLL: no liquid to bind to. LANE: it runs down the line with a front.
    this.net = new Caustics(this.group, {
      source: CausticSource.SCROLL,
      shape: CausticShape.LANE,
      additive: true,
      renderOrder: 7,
      name: "Godspear:Net",
    });

    this._seed = 0;
    this._live = 0;
  }

  createParticles(): void {
    // Grit off the floor.
    this.ash = this.ctx.particles.get("godspear.ash", { capacity: 700, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.5 });
    this.ash.uniforms.uDrag.value = 1.5;
    this.ash.uniforms.uEndSize.value = 0.55;
    this.ash.uniforms.uSizeIn.value = 0.1;
    this.ash.uniforms.uFadeIn.value = 0.14;
    this.ash.uniforms.uFadeOut.value = 0.45;

    this.ashEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this._live;
  }

  /** The colonnade stands after the sweep lands. */
  get impactDuration(): number {
    return Math.max(0.05, settings.godspear.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.godspear.fadeTime);
  }

  /** A slow breath, not a flicker. */
  lightShimmer(): number {
    const c = settings.godspear;
    return 1 - c.lightFlicker * 0.5 * (1 - Math.cos(this.age * c.lightFlickerSpeed * Math.PI * 2));
  }

  /** The shafts' own up: from straight up towards the sun by `shaftTilt` (the light then travels
   * away from the sun and down onto the floor). */
  private _shaftUp(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.godspear;
    _sun.copy(frame.uLightDir.value as THREE.Vector3);
    if (_sun.lengthSq() < 1e-8) _sun.set(0, 1, 0);
    _sun.normalize();
    out.set(0, 1, 0).lerp(_sun, saturate(c.shaftTilt));
    if (out.lengthSq() < 1e-8) out.set(0, 1, 0);
    return out.normalize();
  }

  /** Where along the line the lit window is, 0..1. */
  private _sweep(): number {
    return this.phase === AbilityPhase.TRAVEL ? saturate(this.u) : 1;
  }

  /** `fade`: 1 while the colonnade is lit, down to 0 on the way out; `width`: 0..1 of the rank
   * lit at once. */
  private _sync(fade: number, width: number): void {
    const c = settings.godspear;
    const g = settings.global;
    const sweep = this._sweep();

    // The rank, centred on the middle of the cast: shaft 0 at the caster's feet, the last on the
    // target.
    this._shaftUp(_up);
    _axis.copy(_up).negate();
    this.pointAt(0.5, _anchor);
    this.shafts.setPlacement(_anchor, this.direction, _up);

    const count = Math.max(1, Math.min(MAX_SHAFTS, Math.round(c.shaftCount)));
    _shaft.layout = ShaftLayout.LINE;
    _shaft.count = count;
    // From the cast's own length, so a short cast gets a short colonnade.
    _shaft.spacing = (this.length * c.shaftSpan) / Math.max(1, count - 1);
    _shaft.ring = 0;
    _shaft.scatter = c.shaftScatter;
    _shaft.seed = this._seed;

    _shaft.length = c.shaftLength;
    _shaft.radiusMouth = c.shaftRadiusMouth;
    _shaft.radiusFoot = c.shaftRadiusFoot;
    _shaft.lengthJitter = c.shaftLengthJitter;
    _shaft.radiusJitter = c.shaftRadiusJitter;
    _shaft.hullPad = c.shaftPad;

    _shaft.steps = c.steps;
    _shaft.jitter = c.jitter;
    _shaft.density = c.density;
    _shaft.extinct = c.extinct;
    _shaft.soft = c.soft;
    _shaft.axialCurve = c.axialCurve;
    _shaft.axialMouth = c.axialMouth;
    _shaft.anisotropy = c.anisotropy;
    _shaft.contact = c.contact;

    _shaft.gobo = c.gobo;
    _shaft.goboScale = c.goboScale;
    _shaft.goboBias = c.goboBias;
    _shaft.goboDrift = c.goboDrift;

    _shaft.mote = c.shaftMote;

    _shaft.bounce = c.bounce;
    _shaft.poolSoft = c.poolSoft;
    _shaft.landBand = c.landBand;

    _shaft.fade = fade;
    _shaft.sweep = sweep;
    _shaft.sweepWidth = width;
    _shaft.intensity = c.intensity;

    _shaft.colorMouth = c.colorMouth;
    _shaft.colorFoot = c.colorFoot;
    _shaft.colorMote = c.colorMote;
    _shaft.colorPool = c.colorPool;

    _shaft.noiseStrength = g.noiseStrength;
    _shaft.noiseFrequency = g.noiseFrequency;
    _shaft.noiseSpeed = g.noiseSpeed;
    _shaft.opacityScale = g.opacity;

    this.shafts.update(_shaft);
    this._live = this.shafts.instanceCount;

    this._syncNet(fade, sweep);
  }

  /** The caustic net. Its lane is twice the cast's length from the origin with the front at half
   * the sweep, so the front stands on the lit shaft all the way down. */
  private _syncNet(fade: number, sweep: number): void {
    const c = settings.godspear;
    const g = settings.global;

    _net.centre = this.origin;
    _net.lightAxis = _axis;
    // The lane's local +Z is downrange.
    _net.yaw = Math.atan2(this.direction.x, this.direction.z);
    _net.height = c.netHeight;
    _net.radius = c.netWidth;
    _net.length = this.length * 2;
    _net.front = saturate(sweep * 0.5);
    _net.fade = fade;
    _net.now = this.age;
    _net.seed = this._seed;

    _net.depth = c.netDepth;
    _net.ior = c.netIor;
    _net.dispersion = c.netDispersion;
    _net.sampleStep = c.netStep;
    _net.absorb = c.netAbsorb;

    _net.foldFloor = c.netFoldFloor;
    _net.threshold = c.netThreshold;
    _net.gain = c.netGain;
    _net.sharpness = c.netSharp;
    _net.rolloff = c.netRolloff;

    _net.sourceAmp = c.netAmp;
    _net.cellScale = c.netCellScale;
    _net.cellRatio = c.netCellRatio;
    _net.cellJitter = c.netCellJitter;
    _net.driftAngle = c.netDriftAngle;
    _net.driftSpeed = c.netDriftSpeed;
    _net.boil = c.netBoil;
    _net.ridgeMix = c.netRidgeMix;
    _net.ridgeScale = c.netRidgeScale;
    _net.ridgePower = c.netRidgePower;

    _net.penumbra = c.netPenumbra;
    _net.laneWidth = c.netWidth;
    _net.laneFeather = c.netFeather;
    _net.spanBack = c.netBack;
    _net.spanFront = c.netAhead;

    _net.additive = true;
    _net.emissive = c.netEmissive * g.glow;
    _net.opacity = c.netOpacity;
    _net.wash = c.netWash;
    _net.fringeAt = c.netFringeAt;
    _net.depthFade = c.netDepthFade;
    _net.colorNet = c.colorNet;
    _net.colorFringe = c.colorFringe;
    _net.colorWash = c.colorWash;

    _net.noiseStrength = g.noiseStrength;
    _net.noiseFrequency = g.noiseFrequency;
    _net.noiseSpeed = g.noiseSpeed;
    _net.opacityScale = g.opacity;

    this.net.update(_net);
  }

  /** Where the band stands on the floor. */
  private _bandPoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(this._sweep(), out).setY(0);
  }

  /** Ash off the floor under the band, tinted between unlit grit and grit standing in a beam by
   * how lit the shafts are where it's born. */
  private _ashFx(dt: number, scale: number): void {
    const c = settings.godspear;
    const g = settings.global;
    const count = Math.round(this.ashEmitter.tick(dt, c.ashRate * scale) * g.particleCount);
    if (count <= 0) return;

    this._bandPoint(_pos);
    _pos.y = c.ashSize * 4;

    _probe.copy(_pos);
    _probe.y = Math.max(_probe.y, c.shaftRadiusFoot * 0.5);
    const lit = this.shafts.irradianceAt(_probe, _shaft);
    _tint.copy(getColor(c.colorAshD)).lerp(getColor(c.colorAshA), saturate(lit));

    _emit.position = _pos;
    _emit.radius = c.ashSpread;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.3).setY(1).normalize();
    _emit.speed = c.ashSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.ashLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = _tint;
    _emit.time = frame.uTime.value;
    this.ash.emit(count, _emit);
  }

  /** The ash system's own numbers (metres a second live here, not on the emit). */
  private _syncAsh(): void {
    const c = settings.godspear;
    const g = settings.global;
    this.ash.setGradient(getColor(c.colorAshA), getColor(c.colorAshB), getColor(c.colorAshC), getColor(c.colorAshD));
    this.ash.uniforms.uGravity.value.set(0, c.ashRise, 0);
    this.ash.uniforms.uSizeScale.value = c.ashSize * g.particleSize * 7;
    this.ash.uniforms.uLifeScale.value = c.ashLifetime * 0.5 * g.particleLifetime;
    this.ash.uniforms.uSpeedScale.value = g.particleSpeed;
    this.ash.uniforms.uOpacity.value = g.opacity;
    this.ash.uniforms.uGlow.value = c.intensity * 0.8 * g.glow;
    this.ash.uniforms.uTurbulence.value = c.ashTurbulence * g.turbulence;
  }

  /** The light rides the band, lifted off the floor. */
  private _placeLight(): void {
    this._bandPoint(this.position);
    this.position.y = settings.godspear.lightHeight;
  }

  onSpawn(): void {
    const c = settings.godspear;
    const g = settings.global;

    this.ashEmitter.reset();
    this._seed = rand() * 100;

    this.shafts.reset();
    this.shafts.roll(this._seed);
    this.net.reset();
    this.net.setVisible(true);

    this._sync(1, c.sweepWidth);
    this._syncAsh();

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this._placeLight();
  }

  onTravel(dt: number): void {
    const c = settings.godspear;
    this._sync(1, c.sweepWidth);
    this._syncAsh();
    this._ashFx(dt, 1);
    this._placeLight();
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.godspear;
    const g = settings.global;

    this.pointAt(1, _pos);
    _pos.y = c.shaftRadiusFoot;

    // A flare of air where the spear plants, and nothing else: the band is already there.
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.55,
      intensity: c.burstIntensity,
      opacity: 0.8,
      fresnel: 2.1,
      displace: 0.3,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.6 * g.explosionIntensity;
  }

  /** `t`: 0..1 through the flood and hold, then 1..2 through the retract. */
  onFade(dt: number, t: number): void {
    const c = settings.godspear;
    const held = t <= 1;

    let width: number;
    let fade: number;
    if (held) {
      // The window opens from the travelling slit to the whole rank.
      const open = Easing.outCubic(saturate(t / Math.max(0.01, c.floodTime)));
      width = lerp(c.sweepWidth, 1, open);
      fade = 1;
    } else {
      // ...and closes again by `retract`, so the colonnade withdraws into where it landed.
      const gone = saturate(t - 1);
      width = lerp(1, lerp(1, c.sweepWidth, saturate(c.retract)), Easing.inOutQuad(gone));
      fade = 1 - Easing.inCubic(gone);
    }

    this._sync(fade, width);
    this._syncAsh();
    this._ashFx(dt, fade * (held ? 0.7 : 0.3));
    this._placeLight();
  }

  onDestroy(): void {
    this._live = 0;
    this.shafts.reset();
    this.net.clearRipples();
    this.net.setVisible(false);
  }

  dispose(): void {
    this.shafts.dispose();
    this.net.dispose();
    super.dispose();
  }
}
