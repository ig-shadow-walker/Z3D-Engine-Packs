// Photon Lattice (the reference's abilities/lumen/PhotonLatticeAbility.js): a grid of thin beams
// hanging over the circle. Three families of beams (across, up and downrange) cross at the grid's
// nodes, and every node is bright only because two beams add there: nothing is drawn at the
// nodes. The beams grow from their own midpoints while the cast travels, lock with a ring on the
// floor, stand, and draw back into their midpoints as they fade.
//
// A cast keeps one seed; the grid is worked out from the settings each frame.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { MAX_PHOTON_BEAMS, createPhotonBeamGeometry, photonBeamCount, photonBeamShape } from "../../materials/photon_beam";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import type { Shape } from "../../wesl";

/** The most nodes on an axis. */
const MAX_NODES = 5;

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

export default class Photonlattice extends Ability {
  private geometry!: THREE.InstancedBufferGeometry;
  private beams!: Shape;
  private motes!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  /** The one roll a cast makes. */
  private seed = 0;
  /** Beams drawn this frame. */
  private live = 0;

  createShaders(): void {
    this.geometry = createPhotonBeamGeometry(MAX_PHOTON_BEAMS, 6);
    this.beams = this.shape(photonBeamShape(this.geometry));
    // Drawn from the hull's back faces, so every ray into it gets exactly one fragment, inside
    // the lattice or out.
    this.beams.material.side = THREE.BackSide;
    this.beams.mesh.frustumCulled = false;
    this.beams.mesh.renderOrder = 12;
    this.beams.mesh.visible = false;
  }

  createParticles(): void {
    // Small motes hanging in the box: not node markers.
    this.motes = this.ctx.particles.get("photonlattice.mote", { capacity: 640, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.5;
    this.motes.uniforms.uEndSize.value = 0.3;
    this.motes.uniforms.uSizeIn.value = 0.14;
    this.motes.uniforms.uFadeIn.value = 0.2;
    this.motes.uniforms.uFadeOut.value = 0.4;
    this.moteEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.photonlattice.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.photonlattice.fadeTime);
  }

  /** One slow swell. */
  lightShimmer(): number {
    const c = settings.photonlattice;
    return 1 + c.lightSway * Math.sin(this.age * c.lightSwaySpeed * TAU);
  }

  /** Where the grid hangs: over the middle of the circle. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** `fade`: 0..1 master; `assemble`: 0..1 of each beam drawn; `locked`: 0..1 of the standing
   * grid's behaviour. */
  private sync(fade: number, assemble: number, locked: number): void {
    const c = settings.photonlattice;
    const g = settings.global;
    const u = this.beams.u;

    this.centrePoint(_centre);
    u.uAnchor.value.copy(_centre);
    u.uAlong.value.copy(this.direction);
    u.uSide.value.copy(this.side);
    u.uUp.value.copy(_up);

    const gx = Math.max(1, Math.min(MAX_NODES, Math.round(c.gridX)));
    const gy = Math.max(1, Math.min(MAX_NODES, Math.round(c.gridY)));
    const gz = Math.max(1, Math.min(MAX_NODES, Math.round(c.gridZ)));
    u.uGrid.value.set(gx, gy, gz);

    // Across and downrange come off the circle; height is its own metre.
    const reach = Math.max(0.05, c.zoneRadius * c.latticeSpread);
    u.uSpan.value.set(reach, Math.max(0.05, c.latticeHeight), reach);
    u.uLift.value = c.latticeLift;
    u.uOverhang.value = Math.max(0, c.latticeOverhang);
    u.uSpin.value = c.latticeSpin + this.age * c.latticeSpinSpeed;
    u.uSeed.value = this.seed;

    u.uRadius.value = Math.max(0.001, c.beamRadius);
    u.uHaloScale.value = Math.max(1, c.haloScale);
    u.uHullPad.value = Math.max(1.2, c.hullPad);
    u.uDensity.value = Math.max(0, c.density) * g.glow;
    u.uCoreGain.value = Math.max(0, c.coreGain);
    u.uHaloGain.value = Math.max(0, c.haloGain);
    u.uEndTaper.value = Math.max(0.001, c.endTaper);
    u.uEndTint.value = saturate(c.endTint);
    u.uIntensity.value = Math.max(0, c.intensity);

    u.uColorCore.value.copy(getColor(c.colorCore));
    u.uColorHalo.value.copy(getColor(c.colorHalo));
    u.uColorEnd.value.copy(getColor(c.colorEnd));

    u.uAssemble.value = saturate(assemble);
    u.uStagger.value = Math.max(0, Math.min(0.95, c.stagger));
    u.uFlicker.value = saturate(c.flicker) * g.turbulence;
    u.uFlickerSpeed.value = c.flickerSpeed * g.noiseSpeed;
    u.uFade.value = saturate(fade) * g.opacity;

    // The travelling band, held down while the beams are still drawing in.
    u.uPulse.value = Math.max(0, c.pulse) * lerp(0.33, 1, saturate(locked));
    u.uPulseWidth.value = Math.max(0.005, c.pulseWidth);
    const walk = this.age * c.pulseSpeed;
    u.uPulseAt.value = walk - Math.floor(walk);
    u.uGlobalGlow.value = g.glow;
    u.uShaderIntensity.value = g.shaderIntensity;

    this.live = Math.min(MAX_PHOTON_BEAMS, photonBeamCount(gx, gy, gz));
    this.geometry.instanceCount = this.live;
    this.beams.mesh.visible = this.live > 0 && u.uFade.value > 0.0005;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    // Metres a second live on the uniform, so the motes already out speed up too.
    this.motes.uniforms.uSpeedScale.value = c.moteSpeed * g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity * fade;
    this.motes.uniforms.uGlow.value = c.intensity * 1.1 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;
  }

  /** Motes seeded through a ball the size of the lattice. */
  private moteFx(dt: number, scale: number): void {
    const c = settings.photonlattice;
    const g = settings.global;
    const count = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (count <= 0) return;

    this.centrePoint(_pos);
    _pos.y = c.latticeLift;

    _emit.position = _pos;
    _emit.radius = Math.max(c.zoneRadius * c.latticeSpread, c.latticeHeight) * c.moteSpread;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = 1;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.moteLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.motes.emit(count, _emit);
  }

  /** The light hangs in the middle of the grid. */
  private placeLight(): void {
    this.centrePoint(this.position);
    this.position.y = settings.photonlattice.latticeLift;
  }

  onSpawn(): void {
    const c = settings.photonlattice;
    const g = settings.global;
    this.moteEmitter.reset();
    this.seed = rand() * 100;
    this.sync(1, 0, 0);
    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.placeLight();
  }

  onTravel(dt: number): void {
    // The assemble front is the cast's progress.
    const assemble = Easing.outQuad(saturate(this.u));
    this.sync(1, assemble, 0);
    this.moteFx(dt, assemble * 0.5);
    this.placeLight();
  }

  onImpact(): void {
    const c = settings.photonlattice;
    const g = settings.global;
    this.centrePoint(_pos);
    // A thin ring on the floor and a flash; no burst shell.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.shockRadius * g.explosionIntensity,
      life: c.shockLife,
      width: 0.04,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });
    this.ctx.shake.add(c.lockShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.lockFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.photonlattice;
    const held = t <= 1;
    let assemble: number;
    let fade: number;
    if (held) {
      assemble = 1;
      fade = 1;
    } else {
      // The beams draw back into their midpoints; the brightness comes off on a cubic, so the
      // last thing left is a short bright stub at each beam's middle.
      const gone = saturate(t - 1);
      assemble = lerp(1, 1 - saturate(c.retract), Easing.inOutQuad(gone));
      fade = 1 - Easing.inCubic(gone);
    }
    this.sync(fade, assemble, 1);
    this.moteFx(dt, fade * (held ? 1 : 0.35));
    this.placeLight();
  }

  onDestroy(): void {
    this.live = 0;
    this.geometry.instanceCount = 0;
    this.beams.u.uFade.value = 0;
    this.beams.u.uAssemble.value = 0;
    this.beams.mesh.visible = false;
  }
}
