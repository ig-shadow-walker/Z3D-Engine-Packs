// Eclipse: the moon crosses a sun laid on the floor. The whole stage goes cold and dim before
// anything is drawn: the spell holds the grade and the key light hooks and leans on them as the
// front travels, then the corona opens round a black disc and, at second contact, beads of
// light run round the limb.
//
// Two things draw: the corona (a sundisc Shell) and the umbra over it (one floor quad). A cast
// keeps a seed and one flag.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { umbraShape } from "../../materials/umbra";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { releaseGroundQuad } from "../../vfx/quads";
import { Hook, sceneHooks, type GradeToken, type KeyLightToken } from "../../vfx/scene_hooks";
import { Shell, ShellMode, type ShellState } from "../../vfx/shell";
import type { Shape } from "../../wesl";

const TAU = Math.PI * 2;

/** The most places round the ring a frame's particles start from. */
const DRAIN_ARCS = 4;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();

export default class Eclipse extends Ability {
  /** The sun on the floor. */
  private corona!: Shell;
  /** The moon over it. */
  private umbra!: Shape;

  private grade: GradeToken | null = null;
  private key: KeyLightToken | null = null;

  private seed = 0;
  /** Second contact has fired. */
  private contact = false;
  /** 0..1: the beads, which is also how far the light comes back. */
  private flare = 0;

  private centre = new THREE.Vector3();
  private shell!: ShellState & { origin: THREE.Vector3; axis: THREE.Vector3; side: THREE.Vector3 };

  /** Colour pulled in towards the disc. */
  private drain!: ParticleSystem;
  /** Light thrown off the limb. */
  private sparks!: ParticleSystem;
  private drainEmitter!: RateEmitter;
  private sparkEmitter!: RateEmitter;

  createShaders(): void {
    this.corona = new Shell({ mode: ShellMode.SUNDISC, prefix: "disc", segments: 128, renderOrder: 5 });
    this.group.add(this.corona.group);
    this.shapes.push(...this.corona.shapes);

    this.umbra = this.shape(umbraShape());
    this.umbra.mesh.frustumCulled = false;
    this.umbra.mesh.renderOrder = 4;

    this.shell = { origin: new THREE.Vector3(), axis: new THREE.Vector3(0, 1, 0), side: new THREE.Vector3(1, 0, 0), span: 1, t: 0, fade: 0, seed: 0 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Not additive: colour leaving the room is darker than the room.
    this.drain = particles.get("eclipse.drain", { capacity: 1100, shape: ParticleShape.SOFT, additive: false, curl: true, softFade: 0.5 });
    this.drain.uniforms.uDrag.value = 0.9;
    this.drain.uniforms.uEndSize.value = 0.35;
    this.drain.uniforms.uSizeIn.value = 0.08;
    this.drain.uniforms.uFadeIn.value = 0.14;
    this.drain.uniforms.uFadeOut.value = 0.5;

    this.sparks = particles.get("eclipse.sparks", { capacity: 900, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.3 });
    this.sparks.uniforms.uDrag.value = 1.3;
    this.sparks.uniforms.uEndSize.value = 0.2;
    this.sparks.uniforms.uSizeIn.value = 0.03;
    this.sparks.uniforms.uFadeIn.value = 0.05;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    this.drainEmitter = new RateEmitter();
    this.sparkEmitter = new RateEmitter();
  }

  /** A beat's length in seconds, under the global lifetime. */
  private span(seconds: number): number {
    return Math.max(0.01, seconds * settings.global.lifetime);
  }

  /** The corona opening, then totality. */
  get impactDuration(): number {
    const c = settings.eclipse;
    return this.span(c.openTime) + this.span(c.holdTime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.eclipse.closeTime);
  }

  get instanceCount(): number {
    return 2;
  }

  /** The light is held down through totality and let back by the beads. */
  lightShimmer(): number {
    return lerp(saturate(settings.eclipse.lightTotality), 1, this.flare);
  }

  /** Where the zone is: the far end of the aimed line, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** 0..1: how far the corona has opened, from the impact phase's `t`. */
  private openAmount(t: number): number {
    return saturate((Math.min(t, 1) * this.impactDuration) / this.span(settings.eclipse.openTime));
  }

  /** 0..1: how near `open` is to second contact, squared. */
  private beadAmount(open: number): number {
    const c = settings.eclipse;
    const d = Math.abs(open - saturate(c.beadAt)) / Math.max(1e-3, c.beadWindow);
    const k = Math.max(0, 1 - d);
    return k * k;
  }

  onSpawn(): void {
    this.drainEmitter.reset();
    this.sparkEmitter.reset();
    this.contact = false;
    this.flare = 0;
    this.seed = rand() * 100;

    // Given back however the cast ends, which is what puts the stage's light back.
    this.grade = this.borrow(sceneHooks.acquire(Hook.GRADE, this));
    this.key = this.borrow(sceneHooks.acquire(Hook.KEY_LIGHT, this));

    this.corona.visible = true;
    this.umbra.mesh.visible = true;

    this.sync(0, 0, 0);
  }

  /** The hooks, the corona, the umbra and the particles from the settings and the cast as they
   * are now. `wrong` is how far the stage has gone cold, `open` how far the corona has opened. */
  private sync(wrong: number, open: number, fade: number): void {
    const c = settings.eclipse;
    const g = settings.global;

    this.centrePoint(this.centre);
    const drive = saturate(wrong);

    if (this.grade) {
      this.grade
        .saturate(c.gradeSaturation)
        .temper(c.gradeTemper)
        .raise(c.gradeLift)
        .darken(c.gradeVignette)
        .blend(drive * saturate(c.gradeWeight));
    }
    if (this.key) {
      this.key.tint(getColor(c.colorCold)).brightness(c.keyDim).blend(drive * saturate(c.keyWeight));
    }

    const s = this.shell;
    s.origin.copy(this.centre);
    s.axis.set(0, 1, 0);
    s.side.copy(this.side);
    s.span = Math.max(0.05, c.zoneRadius);
    s.t = saturate(open);
    s.fade = fade;
    s.seed = this.seed;
    this.corona.sync(c, s);

    const radius = Math.max(0.01, this.corona.radius * c.umbraScale);
    this.flare = this.beadAmount(saturate(open)) * fade;

    const u = this.umbra.u;
    u.uCentre.value.copy(this.centre);
    u.uCentre.value.y = c.umbraLift;
    u.uRadius.value = radius;
    u.uReach.value = Math.max(1.02, c.umbraReach);
    u.uSeed.value = this.seed;
    u.uFade.value = fade;
    u.uEdge.value = c.umbraEdge;
    u.uShade.value = c.umbraShade;
    u.uOpacity.value = c.umbraOpacity * g.opacity;
    u.uRim.value = c.rimGlow * g.glow;
    u.uRimWidth.value = c.rimWidth;
    u.uBead.value = this.flare * c.beadFlash;
    u.uBeadCount.value = c.beadCount;
    u.uBeadSize.value = c.beadSize;
    u.uBeadWidth.value = c.beadWidth;
    u.uBeadSpin.value = c.beadSpin;
    u.uColorUmbra.value.copy(getColor(c.colorUmbra));
    u.uColorLimb.value.copy(getColor(c.colorLimb));
    u.uColorBead.value.copy(getColor(c.colorBead));
    u.uGlobalGlow.value = g.glow;
    u.uShaderIntensity.value = g.shaderIntensity;

    this.drain.setGradient(getColor(c.colorDrainA), getColor(c.colorDrainB), getColor(c.colorDrainC), getColor(c.colorDrainD));
    this.drain.uniforms.uGravity.value.set(0, c.drainRise, 0);
    this.drain.uniforms.uSizeScale.value = c.drainSize * g.particleSize * 7;
    this.drain.uniforms.uLifeScale.value = c.drainLifetime * 0.5 * g.particleLifetime;
    this.drain.uniforms.uSpeedScale.value = g.particleSpeed;
    this.drain.uniforms.uOpacity.value = g.opacity;
    this.drain.uniforms.uTurbulence.value = c.drainTurbulence * g.turbulence;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.rimGlow * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;

    this.position.copy(this.centre);
    this.position.y = c.lightHeight;
  }

  /** Motes starting on a ring outside the disc and falling in towards it. */
  private drainFx(dt: number, scale: number): void {
    const c = settings.eclipse;
    const g = settings.global;
    let count = Math.round(this.drainEmitter.tick(dt, c.drainRate * scale) * g.particleCount);
    if (count <= 0) return;

    const ring = Math.max(0.2, c.zoneRadius * c.drainRadius);

    _emit.radius = c.drainJitter;
    _emit.speed = c.drainSpeed;
    _emit.speedVariance = 0.5;
    _emit.spread = 0.22;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.6;
    _emit.life = c.drainLifetime;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;

    const batches = Math.min(count, DRAIN_ARCS);
    const per = Math.ceil(count / batches);
    while (count > 0) {
      const angle = randRange(0, TAU);
      const cos = Math.cos(angle);
      const sin = Math.sin(angle);
      _pos.set(this.centre.x + cos * ring, randRange(0.05, Math.max(0.06, c.drainHeight)), this.centre.z + sin * ring);
      _emit.position = _pos;
      _emit.direction = _dir.set(-cos, 0, -sin).normalize();
      this.drain.emit(Math.min(per, count), _emit);
      count -= per;
    }
  }

  /** Streaks off the limb, outward and up. */
  private sparkFx(count: number, speedScale: number): void {
    if (count <= 0) return;
    const c = settings.eclipse;
    const radius = Math.max(0.01, this.corona.radius * c.umbraScale);

    _emit.radius = radius * 0.06;
    _emit.speed = c.sparkSpeed * speedScale;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.55;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;

    const batches = Math.min(count, DRAIN_ARCS);
    const per = Math.ceil(count / batches);
    let left = count;
    while (left > 0) {
      const angle = randRange(0, TAU);
      const cos = Math.cos(angle);
      const sin = Math.sin(angle);
      _pos.set(this.centre.x + cos * radius, c.umbraLift + radius * 0.04, this.centre.z + sin * radius);
      _emit.position = _pos;
      _emit.direction = _dir.set(cos, 0.55, sin).normalize();
      this.sparks.emit(Math.min(per, left), _emit);
      left -= per;
    }
  }

  /** Nothing is drawn yet: the stage going wrong is the whole of the travel. */
  onTravel(dt: number): void {
    const c = settings.eclipse;
    const wrong = Math.pow(saturate(this.u), Math.max(0.05, c.wrongCurve)) * saturate(c.anticipateWeight);
    this.sync(wrong, 0, 0);
    this.drainFx(dt, wrong);
  }

  onImpact(): void {
    this.sync(settings.eclipse.anticipateWeight, 0, 0);
  }

  onFade(dt: number, t: number): void {
    const c = settings.eclipse;
    const g = settings.global;
    const open = this.openAmount(t);
    const letGo = t <= 1 ? 1 : 1 - Easing.inOutQuad(saturate(t - 1));

    const wrong = lerp(saturate(c.anticipateWeight), 1, open) * letGo;
    this.sync(wrong, open, letGo);

    // Second contact: the beads, once.
    if (!this.contact && open >= saturate(c.beadAt)) {
      this.contact = true;
      this.sparkFx(Math.round(c.sparkBurst * g.particleCount), 1.6);
      this.ctx.flash.trigger(getColor(c.colorFlash), c.contactFlash * g.explosionIntensity);
      this.lightBoost = c.lightIntensity * 0.9 * g.explosionIntensity;
    }

    this.sparkFx(Math.round(this.sparkEmitter.tick(dt, c.sparkRate * open * letGo) * g.particleCount), 1);
    this.drainFx(dt, wrong * 0.45);
  }

  onDestroy(): void {
    this.grade?.release();
    this.key?.release();
    this.grade = null;
    this.key = null;
    this.contact = false;
    this.flare = 0;
    this.umbra.u.uFade.value = 0;
    this.umbra.mesh.visible = false;
    this.corona.visible = false;
  }

  dispose(): void {
    this.corona.dispose();
    this.umbra.material.dispose();
    releaseGroundQuad();
    super.dispose();
  }
}
