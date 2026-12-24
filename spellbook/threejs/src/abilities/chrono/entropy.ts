// Entropy Wave: a ring of decay crosses the floor, the whole circle stands rusted, mossed, pitted
// and bleached for a beat, and then the decay goes back to the point it came from.
//
// The spell holds the age hook and writes one field into it every frame: a radius, a strength,
// five wear terms each with its own onset. `lead` is the leading edge as a share of the field's
// radius; the aged disc, the refraction ring on the floor and the annulus the particles start in
// all read it. On the way back the disc's inner cut rises too, so it shrinks as a ring.
//
// The particles read the field back: dust, flakes and spores only lift where the ground has aged
// (`ageAt`), flakes only once it has rusted and spores once it has mossed. Nothing here puts the
// floor back: giving the hook back does. A cast keeps a seed and two flags.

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
import { DistortionFacing, DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { Hook, sceneHooks, type AgeToken } from "../../vfx/scene_hooks";

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _front: DistortionParams = {};

export default class Entropy extends Ability {
  /** The front: a shock ring lying on the floor it bends. */
  private ring!: DistortionField;
  /** Rolled per cast. */
  private seed = 0;
  private peaked = false;
  private restored = false;
  /** The age hook, while a cast holds it. */
  private ageHook: AgeToken | null = null;
  /**
   * The cast's beats, all fractions, worked out again every frame.
   *   lead    0..1  the leading edge, as a share of the field's radius
   *   inner   0..1  the field's inner cut: the trailing edge of the way back
   *   amount  0..1  the whole field's strength
   *   age     0..1  how old the zone is, which is what the five onsets read
   *   move    0..1  1 while the front travels, 0 while it's parked
   */
  private readonly b = { lead: 0, inner: 0, amount: 0, age: 0, move: 1 };

  /** Fine dust lifting out of the pitting. */
  private motes!: ParticleSystem;
  /** Rust flakes peeling off. */
  private flakes!: ParticleSystem;
  /** Moss spores, once there is moss. */
  private spores!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private flakeEmitter!: RateEmitter;
  private sporeEmitter!: RateEmitter;

  createShaders(): void {
    // Flat on the floor: the wave is a thing happening to the floor, and a ring facing the
    // camera would stand up as a bubble.
    this.ring = new DistortionField({ mode: DistortionMode.SHOCK, facing: DistortionFacing.GROUND, name: "Entropy:front" });
    this.group.add(this.ring.object3D);
    this.shapes.push(...this.ring.shapes);

    sceneHooks.observe(this.ring.material);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Not additive: dust that adds light reads as embers.
    this.motes = particles.get("entropy.motes", { capacity: 1600, shape: ParticleShape.SOFT, additive: false, curl: true, softFade: 0.5 });
    this.motes.uniforms.uDrag.value = 1.7;
    this.motes.uniforms.uEndSize.value = 1.6;
    this.motes.uniforms.uSizeIn.value = 0.1;
    this.motes.uniforms.uFadeIn.value = 0.15;
    this.motes.uniforms.uFadeOut.value = 0.35;

    // Lit chips: matter, seen against the floor.
    this.flakes = particles.get("entropy.flakes", { capacity: 900, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.flakes.uniforms.uDrag.value = 1.1;
    this.flakes.uniforms.uEndSize.value = 0.6;
    this.flakes.uniforms.uSizeIn.value = 0.05;
    this.flakes.uniforms.uFadeOut.value = 0.5;

    // Leaves, so they aren't a third cloud of round blobs.
    this.spores = particles.get("entropy.spores", { capacity: 900, shape: ParticleShape.LEAF, additive: false, lit: true, softFade: 0.4 });
    this.spores.uniforms.uDrag.value = 1.9;
    this.spores.uniforms.uEndSize.value = 0.9;
    this.spores.uniforms.uSizeIn.value = 0.08;
    this.spores.uniforms.uFadeIn.value = 0.2;
    this.spores.uniforms.uFadeOut.value = 0.4;

    this.moteEmitter = new RateEmitter();
    this.flakeEmitter = new RateEmitter();
    this.sporeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return 0;
  }

  /** The spread and the hold share the impact phase. */
  get impactDuration(): number {
    const c = settings.entropy;
    return Math.max(0.05, (c.spreadTime + c.holdTime) * settings.global.lifetime);
  }

  /** The way back is the whole fade. */
  get fadeDuration(): number {
    return Math.max(0.05, settings.entropy.retreatTime);
  }

  /** The light is taken further down as the field peaks. */
  lightShimmer(): number {
    return 1 - saturate(settings.entropy.lightDrain) * this.b.amount;
  }

  /** How far through its own onset a wear term is, 0..1. The rest of the age is rescaled, so a
   * late term still reaches full strength when the zone is fully aged. */
  private onset(delay: number): number {
    const d = saturate(delay);
    return saturate((this.b.age - d) / Math.max(1 - d, 1e-3));
  }

  /** The beats. `t`: 0..1 through the impact phase, then 1..2 through the fade. */
  private resolveBeats(t: number): void {
    const c = settings.entropy;
    const b = this.b;

    if (this.phase === AbilityPhase.TRAVEL) {
      const reach = saturate(c.seedReach) * Easing.outQuad(this.u);
      b.lead = reach;
      b.inner = 0;
      b.amount = reach;
      b.age = 0;
      b.move = 1;
      return;
    }

    if (t <= 1) {
      const total = Math.max(1e-3, c.spreadTime + c.holdTime);
      const spread = saturate(c.spreadTime / total);
      if (t < spread) {
        const k = saturate(t / Math.max(spread, 1e-3));
        // A power: under 1 the front leaves hard and arrives slowly.
        b.lead = lerp(saturate(c.seedReach), 1, Math.pow(k, Math.max(0.05, c.spreadCurve)));
        b.amount = Easing.outCubic(k);
        b.move = 1;
      } else {
        b.lead = 1;
        b.amount = 1;
        b.move = 0;
      }
      b.inner = 0;
      b.age = saturate(t);
      return;
    }

    const s = saturate(t - 1);
    b.lead = 1 - Math.pow(s, Math.max(0.05, c.retreatCurve));
    // The trailing edge: without it the disc shrinks as a blob, which reads as a fade.
    b.inner = clamp(c.retreatTrail * s, 0, 0.98);
    const hold = saturate(c.restoreHold);
    b.amount = 1 - Easing.inQuad(saturate((s - hold) / Math.max(1 - hold, 1e-3)));
    b.age = 1;
    b.move = 1;
  }

  /** The circle's centre: it rides the front while the cast travels. */
  private zoneCentre(out: THREE.Vector3): THREE.Vector3 {
    const s = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    return this.pointAt(s, out);
  }

  /** The field's outer radius at full spread, metres. */
  private fieldRadius(): number {
    const c = settings.entropy;
    return Math.max(0.05, c.fieldSpread * c.zoneRadius);
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.flakeEmitter.reset();
    this.sporeEmitter.reset();
    this.peaked = false;
    this.restored = false;
    this.seed = rand() * 100;

    // Given back however the cast ends, which is what puts the floor back.
    this.ageHook = this.borrow(sceneHooks.acquire(Hook.AGE, this));

    this.ring.visible = true;

    this.resolveBeats(0);
    this.sync();
    this.castFx();
  }

  /** Writes the field, publishes it, then draws what reads it (the particles read the published
   * field through `ageAt`). */
  private sync(): void {
    this.zoneCentre(_centre);
    this.syncAge();
    sceneHooks.apply();
    this.syncFront();
    this.syncParticles();

    // The light is at the circle's centre, a little off the floor.
    this.position.copy(_centre);
    this.position.y = settings.entropy.frontLift;
  }

  /** The one field: five weights, five onsets, one radius. */
  private syncAge(): void {
    const c = settings.entropy;
    const b = this.b;
    if (!this.ageHook) return;

    const radius = Math.max(0.05, this.fieldRadius() * Math.max(b.lead, 1e-3));

    this.ageHook
      .atPoint(_centre)
      .field(radius, clamp(c.fieldEdge, 0.01, 1), saturate(c.fieldAmount) * saturate(b.amount), clamp(b.inner, 0, 0.98))
      .wear(c.wearRust * this.onset(c.rustOnset), c.wearDust * this.onset(c.dustOnset), c.wearMoss * this.onset(c.mossOnset), c.wearPit * this.onset(c.pitOnset), c.wearBleach * this.onset(c.bleachOnset))
      .scale(Math.max(0.05, c.fieldGrain))
      .colours(c.colorRust, c.colorDust, c.colorMoss)
      .blend(1);
  }

  /** The refraction ring riding the leading edge. */
  private syncFront(): void {
    const c = settings.entropy;
    const b = this.b;
    const extent = this.fieldRadius();

    // Exactly twice the falloff's radius, or the window is cut square at the corners.
    _front.width = extent * 2;
    _front.height = extent * 2;
    _front.radius = extent;
    _front.wave = extent * saturate(b.lead);
    _front.thickness = c.frontThickness;
    _front.compression = c.frontCompression;
    _front.rarefaction = c.frontRarefaction;
    _front.rings = c.frontRings;
    _front.ringGap = c.frontRingGap;
    _front.ringDecay = c.frontRingDecay;
    _front.window = c.frontWindow;
    _front.maxOffset = c.frontMaxOffset;

    // A parked front still shimmers, but only a little.
    _front.strength = c.frontStrength * saturate(b.amount) * lerp(saturate(c.frontFalloff), 1, saturate(b.move));
    _front.opacity = c.frontOpacity * saturate(b.amount);
    _front.depthReject = c.frontDepthReject;
    _front.depthFade = c.frontDepthFade;
    _front.perspective = c.frontPerspective;
    _front.perspectiveRef = c.frontPerspectiveRef;
    _front.seed = this.seed;

    this.ring.setAnchorXYZ(_centre.x, c.frontLift, _centre.z);
    this.ring.update(_front);
  }

  /** The three particle systems, coloured and scaled again every frame. */
  private syncParticles(): void {
    const c = settings.entropy;
    const g = settings.global;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = c.moteOpacity * g.opacity;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.flakes.setGradient(getColor(c.colorFlakeA), getColor(c.colorFlakeB), getColor(c.colorFlakeC), getColor(c.colorFlakeD));
    this.flakes.uniforms.uGravity.value.set(0, c.flakeGravity, 0);
    this.flakes.uniforms.uSizeScale.value = c.flakeSize * g.particleSize * 7;
    this.flakes.uniforms.uLifeScale.value = c.flakeLifetime * 0.5 * g.particleLifetime;
    this.flakes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.flakes.uniforms.uOpacity.value = g.opacity;

    this.spores.setGradient(getColor(c.colorSporeA), getColor(c.colorSporeB), getColor(c.colorSporeC), getColor(c.colorSporeD));
    this.spores.uniforms.uGravity.value.set(0, c.sporeRise, 0);
    this.spores.uniforms.uSizeScale.value = c.sporeSize * g.particleSize * 7;
    this.spores.uniforms.uLifeScale.value = c.sporeLifetime * 0.5 * g.particleLifetime;
    this.spores.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spores.uniforms.uOpacity.value = g.opacity;
    this.spores.uniforms.uGlow.value = c.sporeGlow * g.glow;
    this.spores.uniforms.uTurbulence.value = c.sporeTurbulence * g.turbulence;
  }

  /** A random point in the live annulus, on the floor: even over its area (the square root). */
  private annulusPoint(out: THREE.Vector3): THREE.Vector3 {
    const b = this.b;
    const extent = this.fieldRadius();
    const outer = Math.max(0.05, extent * saturate(b.lead));
    const inner = outer * clamp(b.inner, 0, 0.98);
    const bearing = rand() * TAU;
    const u = rand();
    const r = Math.sqrt(inner * inner + u * (outer * outer - inner * inner));
    out.copy(_centre);
    out.x += Math.cos(bearing) * r;
    out.z += Math.sin(bearing) * r;
    out.y = 0;
    return out;
  }

  /** What comes off the floor. Each system takes one point in the annulus and asks the
   * published field how aged the ground is there; the answer scales its rate. `scale`: 0..1. */
  private shedFx(dt: number, scale: number): void {
    const c = settings.entropy;
    const g = settings.global;
    const time = frame.uTime.value;
    const bias = saturate(c.ageBias);

    // Dust out of the pitting.
    this.annulusPoint(_pos);
    let bite = sceneHooks.ageAt(_pos.x, _pos.z);
    let count = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale * (bite > bias ? bite : 0)) * g.particleCount);
    if (count > 0) {
      _pos.y = randRange(0.02, 0.22);
      _emit.position = _pos;
      _emit.radius = 0.35;
      _emit.anchor = null;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.size = 0.5;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.2;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(count, _emit);
    }

    // Rust flakes, once the rust has started.
    this.annulusPoint(_pos);
    bite = sceneHooks.ageAt(_pos.x, _pos.z) * this.onset(c.rustOnset);
    count = Math.round(this.flakeEmitter.tick(dt, c.flakeRate * scale * (bite > bias ? bite : 0)) * g.particleCount);
    if (count > 0) {
      _pos.y = randRange(0.02, 0.14);
      // They lift and blow out from the centre, the way the front that loosened them went.
      _dir.set(_pos.x - _centre.x, 0, _pos.z - _centre.z);
      if (_dir.lengthSq() < 1e-6) _dir.set(0, 0, 1);
      _dir.normalize().setY(0.85).normalize();

      _emit.position = _pos;
      _emit.radius = 0.25;
      _emit.anchor = null;
      _emit.direction = _dir;
      _emit.speed = c.flakeSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.6;
      _emit.inherit = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.7;
      _emit.life = c.flakeLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = c.flakeSpin;
      _emit.tint = null;
      _emit.time = time;
      this.flakes.emit(count, _emit);
    }

    // Moss spores, once there is moss: the last to come.
    this.annulusPoint(_pos);
    bite = sceneHooks.ageAt(_pos.x, _pos.z) * this.onset(c.mossOnset);
    count = Math.round(this.sporeEmitter.tick(dt, c.sporeRate * scale * (bite > bias ? bite : 0)) * g.particleCount);
    if (count > 0) {
      _pos.y = randRange(0.02, 0.3);
      _emit.position = _pos;
      _emit.radius = 0.4;
      _emit.anchor = null;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.sporeSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1;
      _emit.inherit = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.75;
      _emit.life = c.sporeLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 2.5;
      _emit.tint = null;
      _emit.time = time;
      this.spores.emit(count, _emit);
    }
  }

  /** The seed leaving the caster's hand. */
  private castFx(): void {
    const c = settings.entropy;
    const g = settings.global;

    _pos.copy(this.origin).addScaledVector(this.direction, c.handForward).setY(c.handHeight);

    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.castBurstSize * 0.3,
      endRadius: c.castBurstSize * g.explosionIntensity,
      life: 0.4,
      intensity: c.castBurstIntensity,
      opacity: 0.7,
      fresnel: 2.0,
      displace: 0.35,
      colorA: getColor(c.colorCastA),
      colorB: getColor(c.colorCastB),
      colorC: getColor(c.colorCastC),
    });

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
  }

  onTravel(dt: number): void {
    this.resolveBeats(0);
    this.sync();
    this.shedFx(dt, saturate(this.b.amount));
  }

  /** The seed lands and the wave starts across the floor. */
  onImpact(): void {
    const c = settings.entropy;
    const g = settings.global;

    this.resolveBeats(0);
    this.zoneCentre(_pos);

    this.ctx.decals.spawn(DecalType.DUSTRING, _pos, {
      radius: this.fieldRadius() * 0.4 * g.explosionIntensity,
      life: 1.3,
      intensity: 0.8,
      colorA: getColor(c.colorCastA),
      colorB: getColor(c.colorCastB),
    });

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    this.resolveBeats(t);
    const b = this.b;

    // The wave reaching the rim: a flag on the beat, so re-timing the spread moves it.
    if (!this.peaked && b.lead >= 0.995 && t <= 1) {
      this.peaked = true;
      this.peakFx();
    }
    // The floor starting to come back: the first frame the wear is falling.
    if (!this.restored && t > 1 && b.amount < 0.999) {
      this.restored = true;
      this.restoreFx();
    }

    this.sync();
    this.shedFx(dt, t <= 1 ? 1 : saturate(b.amount));

    if (t <= 1) this.ctx.shake.rumble(settings.entropy.rumble * settings.global.cameraShake, dt);
  }

  /** The front arriving at the rim. */
  private peakFx(): void {
    const c = settings.entropy;
    const g = settings.global;

    this.zoneCentre(_pos);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.peakRingRadius * g.explosionIntensity,
      life: 1.1,
      width: 0.06,
      intensity: c.peakRingIntensity,
      colorA: getColor(c.colorRingA),
      colorB: getColor(c.colorRingB),
    });
  }

  /** The stone coming back: the quietest beat. */
  private restoreFx(): void {
    const c = settings.entropy;
    const g = settings.global;

    this.ctx.flash.trigger(getColor(c.colorRestoreFlash), c.restoreFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.3 * g.explosionIntensity;
  }

  onDestroy(): void {
    // The hook is given back through `borrow`, which is what puts the floor back.
    this.ageHook = null;
    this.peaked = false;
    this.restored = false;
    this.ring.visible = false;
    this.b.amount = 0;
    this.b.lead = 0;
  }

  dispose(): void {
    this.ring.dispose();
    super.dispose();
  }
}
