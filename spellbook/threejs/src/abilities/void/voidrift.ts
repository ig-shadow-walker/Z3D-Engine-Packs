// Void Rift: a slit torn along the aimed line, lying in the floor plane so the camera looks down
// into it. A black interior with three star shells moving at the wrong rate, a white-hot fracture
// rim with a crown of cracks, and a lens at the same anchor bending the floor round the lip. Motes
// near it spiral in and are eaten at the rim; closing runs the tear backwards and leaves a hairline.
//
// It opens on two fronts: the portal's own threshold unzips the wound across its width, and the
// spell marches the ends outward from a small nick at `tearSpeed` while the width never changes.
// Both are worked out from the cast's age every frame.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { Portal, type PortalParams } from "../../vfx/portal";

const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _axis = new THREE.Vector3();
const _emit = {} as Emit;
/** Refilled every frame and handed to the portal. */
const _rift: PortalParams = {};
/** Refilled every frame and handed to the lens. */
const _lens: DistortionParams = {};

export default class Voidrift extends Ability {
  private rift!: Portal;
  private lens!: DistortionField;
  private motes!: ParticleSystem;
  private embers!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private emberEmitter!: RateEmitter;
  /** Rolled per cast: the tear grain and the starfield. */
  private seed = 0;
  /** How many floor stains the racing ends have laid. */
  private stains = 0;

  createShaders(): void {
    // No writeDepth: the motes are drawn after it and must reach the rim before they vanish.
    this.rift = new Portal({ renderOrder: 7, name: "voidrift.rift" });
    this.group.add(this.rift.object3D);
    this.shapes.push(...this.rift.shapes);

    // Facing the camera, not the floor: a lens lying on the floor it bends would be cut by the
    // floor's own depth.
    this.lens = new DistortionField({ mode: DistortionMode.LENS, renderOrder: 4, name: "voidrift.lens" });
    this.group.add(this.lens.object3D);
    this.shapes.push(...this.lens.shapes);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // The swirl orbits each mote about where it was born and shrinks the orbit to nothing
    // (a negative uSwirlExpand): it converges on the rift and is gone.
    this.motes = particles.get("voidrift.motes", { capacity: 1200, shape: ParticleShape.SOFT, additive: true, swirl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 0.9;
    this.motes.uniforms.uEndSize.value = 0.1;
    this.motes.uniforms.uSizeIn.value = 0.1;
    this.motes.uniforms.uFadeIn.value = 0.14;
    this.motes.uniforms.uFadeOut.value = 0.62;

    // Embers shed by the fracture as it opens.
    this.embers = particles.get("voidrift.embers", { capacity: 1000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.embers.uniforms.uDrag.value = 1.6;
    this.embers.uniforms.uEndSize.value = 0.2;
    this.embers.uniforms.uSizeIn.value = 0.03;
    this.embers.uniforms.uFadeIn.value = 0.04;
    this.embers.uniforms.uFadeOut.value = 0.42;

    this.moteEmitter = new RateEmitter();
    this.emberEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return 1 + (this.lens.visible ? 1 : 0);
  }

  /** The rift stands open. */
  get impactDuration(): number {
    return Math.max(0.05, settings.voidrift.holdTime * settings.global.lifetime);
  }

  /** The tear runs backwards, then the hairline burns off. */
  get fadeDuration(): number {
    const c = settings.voidrift;
    return Math.max(0.1, c.closeTime + c.afterTime);
  }

  /** The aperture's centre, on the cast line and off the floor. */
  private riftCentre(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.voidrift;
    this.pointAt(saturate(c.centreBias), out);
    out.y = c.riftHeight;
    return out;
  }

  /** The aperture's local +Y. At `tilt` 0 it is -side, which puts the plane's normal straight up:
   * the rift lies in the floor plane. `tilt` rolls it about the cast line. */
  private riftAxis(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.voidrift;
    out.copy(this.side).multiplyScalar(-Math.cos(c.tilt));
    out.y += Math.sin(c.tilt);
    return out.normalize();
  }

  /** The full half-length the tear may reach, metres. */
  private fullHalf(): number {
    const c = settings.voidrift;
    return Math.max(0.05, this.length * 0.5 * c.riftSpan);
  }

  /** The slit's half-length now: the ends race at `tearSpeed` off the cast's clock. */
  private halfLength(retract: number): number {
    const c = settings.voidrift;
    const full = this.fullHalf();
    const seed = Math.min(full, Math.max(0.01, c.tearSeed));
    const open = Math.min(full, seed + c.tearSpeed * this.age);
    return lerp(open, seed, saturate(c.closeDraw) * Easing.inCubic(retract));
  }

  /** How much of the full length the ends have paid out, 0..1. */
  private tearReach(): number {
    const full = this.fullHalf();
    return saturate(this.halfLength(0) / Math.max(1e-3, full));
  }

  /** The threshold handed to the portal: rising unzips the wound, falling un-tears it in the same
   * places; `afterOpen` leaves a hairline. */
  private openAmount(retract: number, after: number): number {
    const c = settings.voidrift;
    const born = saturate(this.age / Math.max(0.02, c.openTime));
    const shut = 1 - Easing.inCubic(retract);
    return Math.max(c.afterOpen * (1 - after), Math.min(born, shut));
  }

  /** The live settings and the beat into both draw calls and both particle systems.
   * `retract`: 0..1 the ends pulling back; `after`: 0..1 the hairline burning off. */
  private syncRift(retract: number, after: number): void {
    const c = settings.voidrift;
    const g = settings.global;

    const half = this.halfLength(retract);
    const open = this.openAmount(retract, after);
    // The portal's glow isn't scaled by its opacity, so the afterimage fades the four glows.
    const glow = lerp(1, c.afterGlow, after) * (1 - Easing.inQuad(after));

    this.riftCentre(_centre);
    this.riftAxis(_axis);
    this.rift.setPlacement(_centre, this.direction, _axis);

    _rift.radiusX = half;
    _rift.radiusY = Math.max(0.02, c.riftWidth);
    _rift.margin = c.margin;
    _rift.open = open;
    _rift.seam = c.seam;
    _rift.tearJag = c.tearJag;
    _rift.tearScale = c.tearScale * g.noiseFrequency;
    _rift.tearCrawl = c.tearCrawl * g.noiseSpeed;
    _rift.edgeSoft = c.edgeSoft;
    _rift.seed = this.seed;
    _rift.opacity = c.opacity * g.opacity * (1 - after);

    _rift.rim = c.rim;
    _rift.rimGlow = c.rimGlow * glow * g.glow;
    _rift.core = c.core;
    _rift.coreGlow = c.coreGlow * glow * g.glow;
    _rift.throat = c.throat;
    _rift.throatGlow = c.throatGlow * glow * g.glow;
    _rift.crackCount = c.crackCount;
    _rift.crackWidth = c.crackWidth;
    _rift.crackLength = c.crackLength;
    _rift.crackGlow = c.crackGlow * glow * g.glow;

    _rift.parallax = c.parallax;
    _rift.swirl = c.swirl * g.noiseSpeed;
    _rift.interiorFade = c.interiorFade;
    _rift.starSize = c.starSize;
    _rift.starTwinkle = c.starTwinkle;
    _rift.starGain = c.starGain * g.glow;
    _rift.starScaleA = c.starScaleA;
    _rift.starScaleB = c.starScaleB;
    _rift.starScaleC = c.starScaleC;
    _rift.starDepthA = c.starDepthA;
    _rift.starDepthB = c.starDepthB;
    _rift.starDepthC = c.starDepthC;
    _rift.starDriftA = c.starDriftA * g.noiseSpeed;
    _rift.starDriftB = c.starDriftB * g.noiseSpeed;
    _rift.starDriftC = c.starDriftC * g.noiseSpeed;
    _rift.nebulaScale = c.nebulaScale * g.noiseFrequency;
    _rift.nebulaSpeed = c.nebulaSpeed * g.noiseSpeed;
    _rift.nebulaGain = c.nebulaGain;
    _rift.nebulaDepth = c.nebulaDepth;

    _rift.colorVoid = c.colorVoid;
    _rift.colorRim = c.colorRim;
    _rift.colorCore = c.colorCore;
    _rift.colorCrack = c.colorCrack;
    _rift.colorThroat = c.colorThroat;
    _rift.colorStarA = c.colorStarA;
    _rift.colorStarB = c.colorStarB;
    _rift.colorStarC = c.colorStarC;
    _rift.colorNebulaA = c.colorNebulaA;
    _rift.colorNebulaB = c.colorNebulaB;
    this.rift.update(_rift);

    // The lens, at the same anchor, a little wider than the hole.
    const lensR = Math.max(0.05, half * c.lensRadius);
    this.lens.setAnchorXYZ(_centre.x, c.lensLift, _centre.z);
    _lens.radius = lensR;
    _lens.width = lensR * c.lensQuad;
    _lens.height = lensR * c.lensQuad;
    // The global distortion gain is applied once, by the emitter.
    _lens.strength = c.lensStrength * (1 - after) * Easing.outQuad(saturate(this.age / 0.18));
    _lens.window = c.lensWindow;
    _lens.core = c.lensCore;
    _lens.swirl = c.lensSwirl;
    _lens.maxOffset = c.lensMax;
    _lens.opacity = 1 - after;
    _lens.seed = this.seed;
    _lens.depthReject = c.lensDepthReject;
    _lens.depthFade = c.lensDepthFade;
    _lens.perspective = c.lensPerspective;
    _lens.perspectiveRef = c.lensPerspectiveRef;
    this.lens.update(_lens);

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteSink, 0);
    this.motes.uniforms.uSwirl.value = c.moteSpin;
    this.motes.uniforms.uSwirlExpand.value = c.motePull;
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 1.1 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.embers.setGradient(getColor(c.colorEmberA), getColor(c.colorEmberB), getColor(c.colorEmberC), getColor(c.colorEmberD));
    this.embers.uniforms.uGravity.value.set(0, c.emberGravity, 0);
    this.embers.uniforms.uSizeScale.value = c.emberSize * g.particleSize * 7;
    this.embers.uniforms.uLifeScale.value = c.emberLifetime * 0.5 * g.particleLifetime;
    this.embers.uniforms.uSpeedScale.value = g.particleSpeed;
    this.embers.uniforms.uOpacity.value = g.opacity;
    this.embers.uniforms.uGlow.value = 1.4 * g.glow;
    this.embers.uniforms.uStretch.value = c.emberStretch;
    this.embers.uniforms.uTurbulence.value = 0.2 * g.turbulence;
  }

  /** A point on the aperture's plane, `u` along it (-1..1) and `v` across: the shader's
   * `anchor + ax * x + ay * y`, so a mote born at the rim is born at the drawn rim. */
  private riftPoint(u: number, v: number, retract: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.voidrift;
    this.riftCentre(out);
    this.riftAxis(_axis);
    out.addScaledVector(this.direction, u * this.halfLength(retract));
    out.addScaledVector(_axis, v * c.riftWidth);
    return out;
  }

  private resetEmit(): void {
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
  }

  /** Motes drawn in and embers shed. `scale` 0..1 thins them once the rift only holds. */
  private riftFx(dt: number, scale: number, retract: number): void {
    const c = settings.voidrift;
    const g = settings.global;

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      // Born in a ball round a point on the rift, which the swirl also turns about.
      this.riftPoint(randRange(-1, 1), 0, retract, _pos);
      this.resetEmit();
      _emit.position = _pos;
      _emit.radius = c.moteSpread;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.moteDrift;
      _emit.speedVariance = 0.5;
      _emit.spread = 0.4;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.45;
      this.motes.emit(moteCount, _emit);
    }

    const emberCount = Math.round(this.emberEmitter.tick(dt, c.emberRate * scale) * g.particleCount);
    if (emberCount > 0) {
      const v = randRange(-1, 1);
      this.riftPoint(randRange(-1, 1), v, retract, _pos);
      this.resetEmit();
      _emit.position = _pos;
      _emit.radius = 0.06;
      // Off the lip, away from the plane on the side it was born.
      _emit.direction = _dir.copy(_axis).multiplyScalar(v >= 0 ? 0.35 : -0.35).setY(0.9).normalize();
      _emit.speed = c.emberSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.75;
      _emit.size = 0.14;
      _emit.sizeVariance = 0.7;
      _emit.life = c.emberLifetime;
      _emit.lifeVariance = 0.5;
      this.embers.emit(emberCount, _emit);
    }
  }

  /** Stains laid on the floor as the ends race past (a count of events, not a distance). */
  private stainFx(): void {
    const c = settings.voidrift;
    const full = this.fullHalf();
    const half = this.halfLength(0);
    const step = 1 / Math.max(0.05, c.scorchRate);
    const wanted = Math.min(64, Math.floor((half * 2) / step));

    while (this.stains < wanted) {
      // Alternate ends, so each front lays its own marks.
      const side = this.stains % 2 === 0 ? 1 : -1;
      const u = ((this.stains + 1) / Math.max(1, wanted)) * side;
      this.riftPoint(u, randRange(-0.9, 0.9), 0, _pos);
      _pos.y = 0;
      this.stains++;

      this.ctx.decals.spawn(DecalType.SCORCH, _pos, {
        radius: c.scorchRadius * randRange(0.75, 1.3),
        life: c.scorchLife,
        intensity: c.scorchIntensity * saturate(half / Math.max(0.05, full)),
        colorA: getColor(c.colorScorch),
        colorB: getColor(c.colorScorchEdge),
        height: 0.012,
      });
    }
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.emberEmitter.reset();
    this.stains = 0;
    this.seed = rand() * 100;

    this.rift.visible = true;
    this.lens.visible = true;
    this.syncRift(0, 0);
  }

  onTravel(dt: number): void {
    this.syncRift(0, 0);
    this.riftFx(dt, this.tearReach(), 0);
    this.stainFx();

    // The light sits in the rift: the hole lights the floor, nothing travels.
    this.riftCentre(this.position);

    this.ctx.shake.rumble(settings.voidrift.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.voidrift;
    const g = settings.global;

    this.riftCentre(_pos);

    // The shell of displaced air over the middle of the rift.
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.7,
      displace: 0.55,
      squash: 0.55,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that snaps out across the floor as the ends stop.
    this.riftCentre(_pos).setY(0);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.7,
      width: 0.05,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // Embers off the whole length at once.
    this.riftCentre(_pos);
    this.resetEmit();
    _emit.position = _pos;
    _emit.radius = this.halfLength(0) * 0.8;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.emberSpeed * 2.0;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.size = 0.18;
    _emit.sizeVariance = 0.8;
    _emit.life = c.emberLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    this.embers.emit(Math.round(c.burstEmbers * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.voidrift;

    // `t` 0..1 while the rift stands, 1..2 while it shuts; the second half is split between the
    // close and the hairline by the live pair of times.
    const k = saturate(t - 1);
    const share = c.closeTime / Math.max(0.05, c.closeTime + c.afterTime);
    const retract = saturate(k / Math.max(1e-3, share));
    const after = saturate((k - share) / Math.max(1e-3, 1 - share));

    this.syncRift(retract, after);
    this.riftCentre(this.position);

    // It eats while open and stops the moment it starts to shut.
    this.riftFx(dt, (t <= 1 ? 1 : 1 - retract) * 0.8, retract);
  }

  onDestroy(): void {
    this.rift.visible = false;
    this.lens.visible = false;
    this.stains = 0;
  }

  dispose(): void {
    this.rift.dispose();
    this.lens.dispose();
    super.dispose();
  }
}
