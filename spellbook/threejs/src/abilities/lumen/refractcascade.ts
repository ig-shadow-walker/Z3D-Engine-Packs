// Refraction Cascade: a shot that reaches the far end by bouncing (the reference's
// RefractCascadeAbility.js). Panes of glass hang in a zig-zag down the aimed line; the shot
// leaves the hand, strikes the first, comes off at the reflected angle, crosses to the next, and
// lands on the floor at the end, losing width and light at every bounce.
//
// The path is authored and the panes follow it: each pane's normal is the bisector of the two
// legs meeting on it, `normalize(out − in)`, so a pane can't be aimed wrong. Every metre is read
// from the live settings each frame, and a bounce fires when the front crosses its pane's share
// of the live path.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { cascadeBeamShape, createCascadeBeamGeometry, MAX_BEAM_SEGMENTS, syncCascadeBeam, type BeamState } from "../../materials/cascade_beam";
import { clamp, Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { Mirror, mirrorParams } from "../../vfx/mirror";
import type { Shape } from "../../wesl";

const TAU = Math.PI * 2;
const WORLD_UP = new THREE.Vector3(0, 1, 0);

/** Panes the cascade may hang: one a leg, less the run to the floor. */
const MAX_PANES = MAX_BEAM_SEGMENTS - 1;
/** Samples along one leg. */
const BEAM_NODES = 24;
/** Facets around a leg. */
const BEAM_SIDES = 18;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _in = new THREE.Vector3();
const _out = new THREE.Vector3();
const _normal = new THREE.Vector3();
const _along = new THREE.Vector3();
const _floor = new THREE.Vector3();
const _mirror = mirrorParams();
const _beamState: BeamState = { progress: 1, fade: 1, seed: 0 };

export default class RefractCascade extends Ability {
  private panes: Mirror[] = [];
  private beamGeometry!: THREE.InstancedBufferGeometry;
  private beam!: Shape;
  private sparks!: ParticleSystem;
  private motes!: ParticleSystem;
  private dust!: ParticleSystem;
  private sparkEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;
  private dustEmitter!: RateEmitter;
  /** The polyline: the hand, every pane in order, then the floor. Rewritten every frame. */
  private nodes: THREE.Vector3[] = [];
  /** Each pane's arrival, as a share of the whole path. */
  private arrive = new Float32Array(MAX_PANES);
  /** Which panes have been struck this cast. */
  private struck = new Uint8Array(MAX_PANES);
  /** The one dice roll a cast makes. */
  private seed = 0;
  /** Legs live this frame: panes + 1. */
  private legs = 2;

  createShaders(): void {
    for (let i = 0; i < MAX_PANES; i++) {
      const pane = new Mirror({ resolution: 320, doubleSided: true, renderOrder: 4, name: `RefractCascade:pane${i}` });
      pane.visible = false;
      this.group.add(pane.object3D);
      this.shapes.push(...pane.shapes);
      this.panes.push(pane);
    }

    // Every leg, one draw.
    this.beamGeometry = createCascadeBeamGeometry(BEAM_NODES, BEAM_SIDES, MAX_BEAM_SEGMENTS);
    this.beam = this.shape(cascadeBeamShape(this.beamGeometry));
    this.beam.mesh.renderOrder = 12;

    for (let i = 0; i < MAX_BEAM_SEGMENTS + 1; i++) this.nodes.push(new THREE.Vector3());
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Sparks off the bounces and along the beam: velocity-stretched streaks.
    this.sparks = particles.get("refractcascade.sparks", { capacity: 2000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.6;
    this.sparks.uniforms.uEndSize.value = 0.24;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.04;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    // Glass dust round the panes: it says there is a solid thing there.
    this.motes = particles.get("refractcascade.motes", { capacity: 1400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.6;
    this.motes.uniforms.uEndSize.value = 0.2;
    this.motes.uniforms.uSizeIn.value = 0.07;
    this.motes.uniforms.uFadeIn.value = 0.1;
    this.motes.uniforms.uFadeOut.value = 0.42;

    // Dust off the floor at the far end: not additive, so it occludes.
    this.dust = particles.get("refractcascade.dust", { capacity: 1000, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.dust.uniforms.uDrag.value = 1.8;
    this.dust.uniforms.uEndSize.value = 2.6;
    this.dust.uniforms.uSizeIn.value = 0.12;
    this.dust.uniforms.uFadeIn.value = 0.16;
    this.dust.uniforms.uFadeOut.value = 0.32;

    this.sparkEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
    this.dustEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.legs + this.paneCount;
  }
  get impactDuration(): number {
    return Math.max(0.05, settings.refractcascade.lifetime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.05, settings.refractcascade.fadeTime);
  }
  /** Glass rings; it doesn't gutter. */
  lightShimmer(): number {
    const c = settings.refractcascade;
    return 1 - c.lightPulse * (0.5 - 0.5 * Math.cos(this.age * c.lightPulseSpeed * TAU));
  }

  /** Panes hanging this cast, 1..4. */
  private get paneCount(): number {
    return clamp(Math.round(settings.refractcascade.paneCount), 1, MAX_PANES);
  }

  /** Where the shot leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.refractcascade;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** Where pane `i` hangs. */
  private panePoint(i: number, count: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.refractcascade;
    const share = count <= 1 ? 0.5 : i / (count - 1);
    const at = clamp(lerp(c.paneFirst, c.paneLast, share), 0.02, 0.99);
    // Alternating sides, the throw tapering downrange.
    const sign = (i % 2 === 0 ? 1 : -1) * (c.paneSide < 0 ? -1 : 1);
    const throw_ = c.paneOffset * Math.pow(Math.max(0.01, c.paneOffsetTaper), i) * sign;

    this.pointAt(at, out);
    out.addScaledVector(this.side, throw_);
    out.y = c.paneAltitude + c.paneRise * i + c.paneBob * Math.sin(this.age * c.paneBobSpeed * TAU + i * 1.7 + this.seed);
    return out;
  }

  /** Rewrites the polyline and each pane's arrival from the live settings. Returns the legs. */
  private resolveNodes(): number {
    const c = settings.refractcascade;
    const count = this.paneCount;

    this.handPoint(this.nodes[0]);
    for (let i = 0; i < count; i++) this.panePoint(i, count, this.nodes[i + 1]);
    this.pointAt(1, this.nodes[count + 1]);
    this.nodes[count + 1].y = c.endHeight;

    // The front reaches a pane when it reaches the pane, not when a timer says so.
    let total = 0;
    for (let i = 0; i <= count; i++) total += this.nodes[i].distanceTo(this.nodes[i + 1]);
    total = Math.max(total, 1e-4);
    let cursor = 0;
    for (let i = 0; i < count; i++) {
      cursor += this.nodes[i].distanceTo(this.nodes[i + 1]);
      this.arrive[i] = cursor / total;
    }
    for (let i = count; i < MAX_PANES; i++) this.arrive[i] = 2;

    this.legs = count + 1;
    return this.legs;
  }

  /** A point on the drawn path at `s`, 0..1 of the whole polyline. */
  private pathPoint(s: number, out: THREE.Vector3): THREE.Vector3 {
    const legs = this.legs;
    let total = 0;
    for (let i = 0; i < legs; i++) total += this.nodes[i].distanceTo(this.nodes[i + 1]);
    total = Math.max(total, 1e-4);

    const want = saturate(s) * total;
    let cursor = 0;
    for (let i = 0; i < legs; i++) {
      const length = this.nodes[i].distanceTo(this.nodes[i + 1]);
      if (want <= cursor + length || i === legs - 1) {
        const local = length <= 1e-5 ? 0 : saturate((want - cursor) / length);
        return out.copy(this.nodes[i]).lerp(this.nodes[i + 1], local);
      }
      cursor += length;
    }
    return out.copy(this.nodes[legs]);
  }

  /** How far the light has got along the whole polyline, 0..1. */
  private get progress(): number {
    return this.phase === AbilityPhase.TRAVEL ? this.u : 1;
  }

  /** How far pane `i` has faded in: each comes up over `paneStagger` of the span before the beam
   * gets to it. */
  private paneGrow(i: number): number {
    const c = settings.refractcascade;
    if (this.phase !== AbilityPhase.TRAVEL) return 1;
    const lead = Math.max(0.01, c.paneStagger);
    return saturate((this.u - (this.arrive[i] - lead)) / lead);
  }

  onSpawn(): void {
    this.sparkEmitter.reset();
    this.moteEmitter.reset();
    this.dustEmitter.reset();
    this.struck.fill(0);

    // The one thing a cast captures.
    this.seed = rand() * 100;

    this.syncUniforms(1);
    this.muzzleFx();
  }

  /** The live settings and this frame's polyline into the panes, the beam and the particles. */
  private syncUniforms(fade: number): void {
    const c = settings.refractcascade;
    const g = settings.global;
    const count = this.resolveNodes();
    const panes = count - 1;

    for (let i = 0; i < MAX_PANES; i++) {
      const pane = this.panes[i];
      if (i >= panes) {
        pane.visible = false;
        continue;
      }
      const grow = this.paneGrow(i) * fade;
      if (grow <= 0.01) {
        pane.visible = false;
        continue;
      }

      // The normal is the bisector of the legs meeting on the pane.
      _in.subVectors(this.nodes[i + 1], this.nodes[i]).normalize();
      _out.subVectors(this.nodes[i + 2], this.nodes[i + 1]).normalize();
      _normal.subVectors(_out, _in);
      // Collinear legs: face the incoming light.
      if (_normal.lengthSq() < 1e-8) _normal.copy(_in).multiplyScalar(-1);
      _normal.normalize();

      // An in-plane axis that keeps the pane standing up, then rolled about the normal (the one
      // turn that can't break the reflection).
      _along.crossVectors(WORLD_UP, _normal);
      if (_along.lengthSq() < 1e-8) _along.copy(this.side);
      _along.normalize();
      const roll = c.paneRoll + c.paneRollStep * i;
      _along.applyAxisAngle(_normal, roll).normalize();

      pane.visible = true;
      pane.setPlacement(this.nodes[i + 1], _normal, _along);

      const scale = lerp(c.paneGrowScale, 1, Easing.outCubic(grow));
      const m = _mirror;
      m.width = Math.max(0.05, c.paneWidth * scale);
      m.height = Math.max(0.05, c.paneTall * scale);
      m.opacity = c.paneOpacity * g.opacity * grow;
      m.edgeFade = c.paneEdgeFade;
      m.corner = c.paneCorner;
      m.seed = this.seed + i * 3.7;
      m.resolution = c.paneResolution;
      m.reflectivity = c.paneReflectivity;
      m.fresnel = c.paneFresnel * g.fresnel;
      m.fresnelPower = c.paneFresnelPower;
      m.roughness = c.paneRoughness;
      m.blurRadius = c.paneBlurRadius;
      m.blurTaps = c.paneBlurTaps;
      m.roughStretch = c.paneRoughStretch;
      m.ripple = c.paneRipple * g.noiseStrength;
      m.rippleScale = c.paneRippleScale * g.noiseFrequency;
      m.rippleSpeed = c.paneRippleSpeed * g.noiseSpeed;
      // Nearer panes are struck first and get the budget first.
      m.priority = c.panePriority * (1 + (panes - i) * 0.15);
      m.colorTint = c.colorPaneTint;
      m.colorBase = c.colorPaneBase;
      pane.update(m);
    }

    // The beam.
    const state = _beamState;
    state.progress = this.progress;
    state.fade = fade;
    state.seed = this.seed;
    this.beamGeometry.instanceCount = count;
    syncCascadeBeam(this.beam.u, this.nodes, count, state);

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.beamGlow * 0.4 * g.glow;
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

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = 0.3 * g.turbulence;
  }

  /** The flash at the caster's hand as the shot leaves it. */
  private muzzleFx(): void {
    const c = settings.refractcascade;
    const g = settings.global;

    this.handPoint(_pos);
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.muzzleSize * 0.2,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.3,
      intensity: c.muzzleIntensity,
      opacity: 0.85,
      fresnel: 1.6,
      displace: 0.4,
      colorA: getColor(c.colorMuzzleA),
      colorB: getColor(c.colorMuzzleB),
      colorC: getColor(c.colorMuzzleC),
    });

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  /** One bounce: a shell at the pane and sparks leaving along the outgoing leg. */
  private bounceFx(index: number): void {
    const c = settings.refractcascade;
    const g = settings.global;

    _pos.copy(this.nodes[index + 1]);

    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.bounceSize * 0.2,
      endRadius: c.bounceSize * g.explosionIntensity,
      life: 0.36,
      intensity: c.bounceIntensity,
      opacity: 0.8,
      fresnel: 1.8,
      displace: 0.3,
      squash: 0.75,
      colorA: getColor(c.colorBounceA),
      colorB: getColor(c.colorBounceB),
      colorC: getColor(c.colorBounceC),
    });

    _out.subVectors(this.nodes[index + 2], this.nodes[index + 1]).normalize();
    _emit.position = _pos;
    _emit.radius = 0.14;
    _emit.direction = _dir.copy(_out);
    _emit.speed = c.sparkSpeed * 1.6;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.5;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.15;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(c.bounceSparks * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorBounceC), c.bounceFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.55 * g.explosionIntensity;
  }

  /** Sparks shed along the drawn part of the cascade, motes round the panes, dust at the far
   * end. `scale` thins it once the beam is only holding. */
  private shedFx(dt: number, scale: number): void {
    const c = settings.refractcascade;
    const g = settings.global;
    const time = frame.uTime.value;
    const reach = Math.max(0.02, this.progress);

    const sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * scale) * g.particleCount);
    if (sparkCount > 0) {
      this.pathPoint(randRange(0.02, 1) * reach, _pos);
      _emit.position = _pos;
      _emit.radius = c.beamRadiusNear * 2.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.sparks.emit(sparkCount, _emit);
    }

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      // Round a pane the beam has already reached.
      const panes = this.legs - 1;
      let pick = 0;
      for (let i = panes - 1; i >= 0; i--) {
        if (this.arrive[i] <= reach) {
          pick = i;
          break;
        }
      }
      _pos.copy(this.nodes[pick + 1]);
      _emit.position = _pos;
      _emit.radius = c.moteScatter;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    // Dust only once the last leg stands on the floor.
    if (this.progress < 0.999) return;
    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (dustCount > 0) {
      this.pointAt(1, _pos).setY(0.1);
      _emit.position = _pos;
      _emit.radius = c.scorchRadius * 2.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.75;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }
  }

  onTravel(dt: number): void {
    const c = settings.refractcascade;
    this.syncUniforms(1);

    // Polled against the live geometry, never scheduled.
    const panes = this.legs - 1;
    for (let i = 0; i < panes; i++) {
      if (!this.struck[i] && this.u >= this.arrive[i]) {
        this.struck[i] = 1;
        this.bounceFx(i);
      }
    }

    // The light rides the head of the beam along the drawn path.
    this.pathPoint(this.u, this.position);

    this.shedFx(dt, 1);
    this.ctx.shake.rumble(c.rumble * 0.5 * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.refractcascade;
    const g = settings.global;
    const time = frame.uTime.value;

    this.syncUniforms(1);
    // A pane the front skipped past inside one long frame still gets its bounce.
    const panes = this.legs - 1;
    for (let i = 0; i < panes; i++) {
      if (!this.struck[i]) {
        this.struck[i] = 1;
        this.bounceFx(i);
      }
    }

    _pos.copy(this.nodes[this.legs]);
    this.pointAt(1, _floor);

    // The shell where the last leg lands.
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.7,
      displace: 0.5,
      squash: 0.85,
      colorA: getColor(c.colorBounceA),
      colorB: getColor(c.colorBounceB),
      colorC: getColor(c.colorBounceC),
    });

    // The ring and the burn on the floor under it.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _floor, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.55,
      width: 0.045,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });
    this.ctx.decals.spawn(DecalType.SCORCH, _floor, {
      radius: c.scorchRadius * randRange(1.5, 2.3),
      life: c.scorchLife,
      intensity: c.scorchIntensity,
      colorA: getColor(c.colorScorch),
      colorB: getColor(c.colorEmber),
      height: 0.015,
    });

    // Sparks out of the landing, dust off the floor under it.
    _emit.position = _pos;
    _emit.radius = 0.24;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.4).setY(0.7).normalize();
    _emit.speed = c.sparkSpeed * 2.1;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.18;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.burstSparks * g.particleCount), _emit);

    this.pointAt(1, _pos);
    _emit.position = _pos;
    _emit.radius = c.scorchRadius * 2;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed * 2.0;
    _emit.spread = 1.0;
    _emit.size = 1.2;
    _emit.life = c.dustLifetime * 1.2;
    _emit.spin = 0.4;
    this.dust.emit(Math.round(c.burstDust * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // Cubic on the way out: light doesn't dim, it stops.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.syncUniforms(fade);
    this.pathPoint(1, this.position);
    this.shedFx(dt, fade * (t <= 1 ? 0.55 : 0.2));
    this.ctx.shake.rumble(settings.refractcascade.rumble * fade * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    for (const pane of this.panes) pane.visible = false;
    this.struck.fill(0);
    this.legs = 2;
    this.beamGeometry.instanceCount = 1;
    this.beam.u.uFade.value = 0;
  }

  dispose(): void {
    for (const pane of this.panes) pane.dispose();
    this.beamGeometry.dispose();
    super.dispose();
  }
}
