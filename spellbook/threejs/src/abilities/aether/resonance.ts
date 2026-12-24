// Resonance: a chord struck down the aimed line.
//
// The strike: a front runs out from the caster's hand and a train of compression rings follows
// it; the far end of the run is the front, and nothing has come back yet. The ring: once the
// front lands, the standing pattern builds over `establishTrips` crossings of the line. The
// decay: the reflection damps, the nodes smear back into a plain outbound line and it goes out.
//
// The nodes are real: the ring train folds each ring off the far end and shapes it by the
// outbound wave added to its reflection. Nothing here draws a node; the spell asks the shell
// where the still places are (`nodePosition`), how hard the air is worked at a metre
// (`standingAt`: the pockets' strength, the dust's rate, the light's pulse) and which spacing
// fits `halfWaves` half-waves on this cast (`resonantSpacing`), which it feeds back so the
// pattern stands still.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { BurstMode, Shell, ShellMode, shellKeys, type ShellState } from "../../vfx/shell";

/** Refraction pockets made with the spell. They sit on every few antinodes, so four span a
 * line of eight. */
const MAX_POCKETS = 4;
/** The most rings the train can draw: `chordRings` stops here. */
const RING_CAPACITY = 24;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _node = new THREE.Vector3();
const _next = new THREE.Vector3();
const _far = new THREE.Vector3();
const _shock: DistortionParams = {};

export default class Resonance extends Ability {
  /** The train: one draw, however many rings. */
  private chord!: Shell;
  private keys!: Record<string, string>;
  /** The pockets: nothing of their own to see, they bend what is behind them. */
  private pockets: DistortionField[] = [];
  /** The settings with the three keys the spell works out laid over them: every other key reads
   * through to the live block, which is never written to. */
  private tuned!: Record<string, any>;
  private state!: ShellState & { origin: THREE.Vector3; axis: THREE.Vector3; side: THREE.Vector3; span: number };
  private seed = 0;
  /** When the front landed, and when its reflection arrived (-1: not yet). */
  private struckAt = -1;
  private reflectedAt = -1;
  /** The standing wave's amplitude at the first antinode: the light's pulse. */
  private breath = 1;
  /** 0..1: how far the standing pattern has formed. */
  private establish = 0;
  private liveSpan = 1;

  private dust!: ParticleSystem;
  private grit!: ParticleSystem;
  private sparks!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;
  private sparkEmitter!: RateEmitter;

  createShaders(): void {
    this.chord = new Shell({ mode: ShellMode.RING_TRAIN, prefix: "chord", rings: RING_CAPACITY, segments: 108, renderOrder: 14 });
    this.group.add(this.chord.group);
    this.shapes.push(...this.chord.shapes);
    this.keys = shellKeys("chord");

    for (let i = 0; i < MAX_POCKETS; i++) {
      const field = new DistortionField({ mode: DistortionMode.SHOCK, name: `resonance.pocket${i}` });
      field.visible = false;
      this.group.add(field.object3D);
      this.shapes.push(...field.shapes);
      this.pockets.push(field);
    }

    this.tuned = Object.create(settings.resonance);

    this.state = { origin: new THREE.Vector3(), axis: new THREE.Vector3(0, 0, 1), side: new THREE.Vector3(1, 0, 0), span: 1, t: 0, fade: 1, seed: 0 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Dust lifted off the floor at the antinodes.
    this.dust = particles.get("resonance.dust", { capacity: 2000, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.dust.uniforms.uDrag.value = 1.5;
    this.dust.uniforms.uEndSize.value = 0.2;
    this.dust.uniforms.uSizeIn.value = 0.05;
    this.dust.uniforms.uFadeIn.value = 0.08;
    this.dust.uniforms.uFadeOut.value = 0.4;

    // Grit bouncing on the floor under them.
    this.grit = particles.get("resonance.grit", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.3;
    this.grit.uniforms.uEndSize.value = 0.7;
    this.grit.uniforms.uFadeOut.value = 0.7;

    this.sparks = particles.get("resonance.sparks", { capacity: 2000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.3;
    this.sparks.uniforms.uEndSize.value = 0.25;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    this.dustEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
    this.sparkEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.chord.instanceCount;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.resonance.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.resonance.fadeTime);
  }

  /** The light breathes with the standing wave. */
  lightShimmer(): number {
    const c = settings.resonance;
    return 1 - c.lightPulse + c.lightPulse * this.breath;
  }

  /** Where the chord is struck: ahead of the caster, at the line's height. */
  private strikePoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.resonance;
    out.copy(this.origin).addScaledVector(this.direction, c.originForward).addScaledVector(this.side, c.originSide);
    out.y = c.lineHeight;
    return out;
  }

  /** The middle of the stretch between nodes `i` and `i + 1`: where the air moves most. */
  private antinodePoint(i: number, out: THREE.Vector3): THREE.Vector3 {
    this.chord.nodePosition(i, out);
    this.chord.nodePosition(i + 1, _next);
    return out.lerp(_next, 0.5);
  }

  private get antinodeCount(): number {
    return Math.max(1, this.chord.nodeCount - 1);
  }

  /** Which antinode pocket `i` of `want` sits on: spread along the line. */
  private pocketIndex(i: number, want: number): number {
    const stride = Math.max(1, Math.floor(this.antinodeCount / Math.max(1, want)));
    return Math.min(i * stride, this.antinodeCount - 1);
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.gritEmitter.reset();
    this.sparkEmitter.reset();

    this.seed = rand() * 100;
    this.struckAt = -1;
    this.reflectedAt = -1;
    this.breath = 1;
    this.establish = 0;

    this.chord.visible = true;
    this.sync(1);
    this.strikeFx();
  }

  /** Feeds the train, the pockets and the particles from the settings. `fade`: 1 to 0 as the
   * cast goes out. */
  private sync(fade: number): void {
    const c = settings.resonance;
    const g = settings.global;
    const K = this.keys;
    const state = this.state;
    const travelling = this.phase === AbilityPhase.TRAVEL;

    // The run: from the strike to the front while it travels, then the whole line.
    this.strikePoint(state.origin);
    state.axis.copy(this.direction);
    state.side.copy(this.side);

    const reach = (travelling ? this.u : 1) * this.length - c.originForward;
    state.span = Math.max(0.3, reach);
    this.liveSpan = state.span;
    state.seed = this.seed;
    state.fade = fade;

    // How far the pattern has got: a wavefront left the hand when the front landed, and the
    // pattern is whole `establishTrips` crossings later.
    const sinceStrike = this.struckAt >= 0 ? this.age - this.struckAt : 0;
    const travelled = sinceStrike * c.chordRingSpeed * g.speed;
    const trips = Math.max(0.05, c.establishTrips);
    this.establish = travelling ? 0 : saturate(travelled / (state.span * trips));
    const decay = this.phase === AbilityPhase.FADE ? saturate(this.fadeTime / this.fadeDuration) : 0;
    state.t = this.establish;

    // The three keys the spell works out: the locked wavelength, the ring count that tiles it,
    // and the reflection its clock beats.
    const tuned = this.tuned;
    const lock = saturate(c.lockSpacing);
    tuned[K.spacing] = lerp(c.chordSpacing, this.chord.resonantSpacing(c.halfWaves), lock);
    tuned[K.rings] = lerp(c.chordRings, Math.round(c.halfWaves), lock);
    tuned[K.reflect] = c.chordReflect * this.establish * (1 - Easing.inQuad(decay));

    this.chord.sync(tuned, state, g);

    // The pockets, on the antinodes and nowhere else.
    const want = clamp(Math.round(c.pockets), 0, MAX_POCKETS);
    const established = this.establish;

    this.antinodePoint(0, _pos);
    this.breath = saturate(this.chord.standingAt(_pos.distanceTo(state.origin)));

    for (let i = 0; i < MAX_POCKETS; i++) {
      const field = this.pockets[i];
      // Pocket 0 rides the front out during the strike.
      const riding = i === 0;
      if (i >= want || fade <= 0.01 || (established <= 0.02 && !riding)) {
        field.visible = false;
        continue;
      }

      this.antinodePoint(this.pocketIndex(i, want), _node);
      let amp = saturate(this.chord.standingAt(_node.distanceTo(state.origin)));

      if (riding) {
        _pos.copy(state.origin).addScaledVector(state.axis, state.span).lerp(_node, established);
        amp = lerp(1, amp, established);
      } else {
        _pos.copy(_node);
        amp *= established;
      }

      field.visible = true;
      field.setAnchor(_pos);
      _shock.width = c.pocketWidth;
      _shock.height = c.pocketHeight;
      _shock.radius = c.pocketRadius;
      _shock.window = c.pocketWindow;
      _shock.wave = c.pocketWave;
      _shock.thickness = c.pocketThickness;
      _shock.compression = c.pocketCompression;
      _shock.rarefaction = c.pocketRarefaction;
      _shock.rings = c.pocketRings;
      _shock.ringGap = c.pocketRingGap;
      _shock.ringDecay = c.pocketRingDecay;
      _shock.strength = c.pocketStrength * amp * fade;
      _shock.maxOffset = c.pocketMaxOffset;
      _shock.opacity = c.pocketOpacity;
      _shock.depthReject = c.pocketDepthReject;
      _shock.depthFade = c.pocketDepthFade;
      _shock.perspective = c.pocketPerspective;
      _shock.perspectiveRef = c.pocketPerspectiveRef;
      _shock.seed = this.seed + i;
      field.update(_shock);
    }

    // The particle systems.
    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize * 7;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = g.opacity;
    this.dust.uniforms.uGlow.value = 1.1 * g.glow;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = c.gritLifetime * 0.5 * g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = 1.4 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
  }

  /** Dust lifted, grit bounced and sparks thrown at the antinodes, each weighted by how hard the
   * air is worked there. `scale` thins all three. */
  private antinodeFx(dt: number, scale: number): void {
    const c = settings.resonance;
    const g = settings.global;
    const time = frame.uTime.value;
    const count = this.antinodeCount;
    const origin = this.state.origin;

    let dustBudget = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    let gritBudget = Math.round(this.gritEmitter.tick(dt, c.gritRate * scale) * g.particleCount);
    const sparkBudget = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * scale) * g.particleCount);
    if (dustBudget <= 0 && gritBudget <= 0 && sparkBudget <= 0) return;

    const perDust = Math.max(1, Math.round(dustBudget / count));
    const perGrit = Math.max(1, Math.round(gritBudget / count));

    for (let i = 0; i < count; i++) {
      if (dustBudget <= 0 && gritBudget <= 0) break;
      this.antinodePoint(i, _pos);
      const amp = saturate(this.chord.standingAt(_pos.distanceTo(origin)));
      if (amp < 0.15) continue;

      if (dustBudget > 0) {
        const n = Math.min(dustBudget, Math.round(perDust * amp));
        if (n > 0) {
          _emit.position = _pos;
          _emit.radius = this.chord.radius * 0.85;
          _emit.anchor = null;
          _emit.inherit = null;
          _emit.direction = _dir.copy(this.side).multiplyScalar(randRange(-1, 1)).setY(0.75).normalize();
          _emit.speed = c.dustSpeed * amp;
          _emit.speedVariance = 0.7;
          _emit.spread = 0.9;
          _emit.size = 1;
          _emit.sizeVariance = 0.6;
          _emit.life = c.dustLifetime;
          _emit.lifeVariance = 0.45;
          _emit.spin = 0;
          _emit.tint = null;
          _emit.time = time;
          this.dust.emit(n, _emit);
          dustBudget -= n;
        }
      }

      if (gritBudget > 0) {
        const n = Math.min(gritBudget, Math.round(perGrit * amp));
        if (n > 0) {
          _pos.y = 0.05;
          _emit.position = _pos;
          _emit.radius = this.chord.radius * 0.7;
          _emit.anchor = null;
          _emit.inherit = null;
          _emit.direction = _dir.set(0, 1, 0);
          _emit.speed = c.gritSpeed * amp;
          _emit.speedVariance = 0.6;
          _emit.spread = 0.55;
          _emit.size = 1;
          _emit.sizeVariance = 0.7;
          _emit.life = c.gritLifetime;
          _emit.lifeVariance = 0.5;
          _emit.spin = 7;
          _emit.tint = null;
          _emit.time = time;
          this.grit.emit(n, _emit);
          gritBudget -= n;
        }
      }
    }

    if (sparkBudget > 0) {
      this.antinodePoint(Math.floor(rand() * count), _pos);
      _emit.position = _pos;
      _emit.radius = this.chord.radius;
      _emit.anchor = null;
      _emit.inherit = null;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1;
      _emit.size = 1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.sparks.emit(sparkBudget, _emit);
    }
  }

  /** The strike: a pressure burst and a fan of sparks down the line. */
  private strikeFx(): void {
    const c = settings.resonance;
    const g = settings.global;

    this.strikePoint(_pos);
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.strikeSize * 0.25,
      endRadius: c.strikeSize * g.explosionIntensity,
      life: 0.45,
      intensity: c.strikeIntensity,
      opacity: 0.8,
      fresnel: 2.0,
      displace: 0.3,
      colorA: getColor(c.colorStrikeA),
      colorB: getColor(c.colorStrikeB),
      colorC: getColor(c.colorStrikeC),
    });

    _emit.position = _pos;
    _emit.radius = 0.16;
    _emit.anchor = null;
    _emit.inherit = null;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.sparkSpeed * 1.3;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.7;
    _emit.size = 1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(c.strikeSparks * g.particleCount), _emit);

    this.ctx.shake.add(c.strikeShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.strikeFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.6 * g.explosionIntensity;
  }

  /** The reflection: the wavefront reaches the far end and comes back. */
  private reflectFx(): void {
    const c = settings.resonance;
    const g = settings.global;

    this.pointAt(1, _far).setY(c.lineHeight);
    this.ctx.bursts.spawn(BurstMode.AIR, _far, {
      radius: c.reflectSize * 0.2,
      endRadius: c.reflectSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.reflectIntensity,
      opacity: 0.85,
      fresnel: 2.2,
      displace: 0.35,
      squash: 0.7,
      colorA: getColor(c.colorStrikeA),
      colorB: getColor(c.colorStrikeB),
      colorC: getColor(c.colorStrikeC),
    });

    _emit.position = _far;
    _emit.radius = this.chord.radius * 0.8;
    _emit.anchor = null;
    _emit.inherit = null;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.6).setY(0.55).normalize();
    _emit.speed = c.sparkSpeed * 1.8;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.9;
    _emit.size = 1;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(c.reflectSparks * g.particleCount), _emit);

    this.ctx.shake.add(c.reflectShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onTravel(dt: number): void {
    this.sync(1);
    this.antinodeFx(dt, 0.25);
  }

  onImpact(): void {
    this.struckAt = this.age;
    this.sync(1);
  }

  onFade(dt: number, t: number): void {
    const c = settings.resonance;
    // `t` runs 0..1 through the hold and 1..2 through the decay.
    const decay = t <= 1 ? 0 : saturate(t - 1);

    this.sync(1 - Easing.inCubic(decay));

    // The reflection arrives one crossing of the line after the strike.
    if (this.reflectedAt < 0 && this.struckAt >= 0) {
      const travelled = (this.age - this.struckAt) * c.chordRingSpeed * settings.global.speed;
      if (travelled >= this.liveSpan) {
        this.reflectedAt = this.age;
        this.reflectFx();
      }
    }

    // The light sits on the middle antinode.
    this.antinodePoint(Math.floor(this.antinodeCount / 2), this.position);

    this.antinodeFx(dt, this.establish * (1 - decay));
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake * this.establish * this.breath * (1 - decay), dt);
  }

  onDestroy(): void {
    for (let i = 0; i < this.pockets.length; i++) this.pockets[i].visible = false;
    this.chord.visible = false;
    this.struckAt = -1;
    this.reflectedAt = -1;
  }

  dispose(): void {
    this.chord.dispose();
    for (let i = 0; i < this.pockets.length; i++) this.pockets[i].dispose();
    super.dispose();
  }
}
