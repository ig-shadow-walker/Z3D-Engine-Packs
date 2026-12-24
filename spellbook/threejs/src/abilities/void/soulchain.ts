// Soul Tether (the reference's abilities/void/SoulchainAbility.js): a chain of discrete iron
// links thrown down the line. The links are threaded on FilamentPaths' LINK catenary, spaced by
// arc length, each turned a quarter from its neighbour; the slack snaps taut with an overshoot,
// the links shiver, then part one at a time from the far end and fly on a closed form of the
// time since they broke.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createLinkAttributes, createLinkGeometry, ghostIronShape, syncGhostIron, type LinkAttributes } from "../../materials/ghost_iron";
import { clamp, Easing, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { FilamentPaths, filamentLook } from "../../vfx/filament_paths";
import type { Shape } from "../../wesl";

const TAU = Math.PI * 2;

/** The most links. */
const MAX_LINKS = 56;
/** Samples in the arc-length table. */
const ARC_SAMPLES = 48;
/** Iron fragments a break may throw in one frame. */
const MAX_BREAKS_PER_FRAME = 8;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _prev = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _from = new THREE.Vector3();
const _to = new THREE.Vector3();
const _n1 = new THREE.Vector3();
const _n2 = new THREE.Vector3();
const _sa = new THREE.Vector3();
const _sb = new THREE.Vector3();
const _tan = new THREE.Vector3();
const _ax = new THREE.Vector3();
const _ay = new THREE.Vector3();
const _az = new THREE.Vector3();
const _axis = new THREE.Vector3();
const _q = new THREE.Quaternion();
const _frayA = new THREE.Vector3();
const _frayB = new THREE.Vector3();

export default class Soulchain extends Ability {
  private paths!: FilamentPaths;
  private linkAttributes!: LinkAttributes;
  private linkGeometry!: THREE.InstancedBufferGeometry;
  private links!: Shape;
  private builtLength = -1;
  private builtWidth = -1;
  private builtBar = -1;
  private shards!: ParticleSystem;
  private motes!: ParticleSystem;
  private haze!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private hazeEmitter!: RateEmitter;
  private seed = 0;
  /** Four dice per link slot: throw bearing, pitch, spin axis, phase. */
  private dice = new Float32Array(MAX_LINKS * 4);
  /** `age` at which the chain went taut, or -1. */
  private tautAt = -1;
  /** `age` at which links began to part, or -1. */
  private breakAt = -1;
  /** How many breaks have already thrown their shards. */
  private brokenSeen = 0;
  private count = 0;
  private broken = 0;
  /** Metres of sag this frame, read by the links and the strip alike. */
  private sag = 0;
  private arc = new Float32Array(ARC_SAMPLES + 1);
  private readonly look = filamentLook();

  createShaders(): void {
    this.paths = new FilamentPaths(this.group, { samples: 80, capacity: 24, renderOrder: 11 });

    this.linkAttributes = createLinkAttributes(MAX_LINKS);
    this.linkGeometry = this.buildLinkGeometry();
    this.links = this.shape(ghostIronShape(this.linkGeometry));
    this.links.mesh.castShadow = true;
    this.links.mesh.receiveShadow = true;
    this.links.mesh.frustumCulled = false;
    this.links.mesh.renderOrder = 2;
    this.links.mesh.visible = false;
  }

  /** One link at the settings' dimensions. */
  private buildLinkGeometry(): THREE.InstancedBufferGeometry {
    const c = settings.soulchain;
    const length = Math.max(0.02, c.linkLength);
    const width = clamp(c.linkWidth, 0.01, length * 0.98);
    const bar = clamp(c.linkThickness, 0.002, width * 0.9);
    this.builtLength = length;
    this.builtWidth = width;
    this.builtBar = bar;
    return createLinkGeometry(length, width, bar, this.linkAttributes);
  }

  /** Rebuilds the link when one of its three dimensions has moved. */
  private syncLinkGeometry(): void {
    const c = settings.soulchain;
    const length = Math.max(0.02, c.linkLength);
    const width = clamp(c.linkWidth, 0.01, length * 0.98);
    const bar = clamp(c.linkThickness, 0.002, width * 0.9);
    if (Math.abs(length - this.builtLength) < 1e-5 && Math.abs(width - this.builtWidth) < 1e-5 && Math.abs(bar - this.builtBar) < 1e-6) return;
    const old = this.linkGeometry;
    this.linkGeometry = this.buildLinkGeometry();
    this.links.mesh.geometry = this.linkGeometry;
    old.dispose();
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Iron off a parting link.
    this.shards = particles.get("soulchain.shards", { capacity: 900, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.shards.uniforms.uDrag.value = 0.7;
    this.shards.uniforms.uEndSize.value = 0.6;
    this.shards.uniforms.uFadeOut.value = 0.55;

    // What was bound in the iron, leaving it.
    this.motes = particles.get("soulchain.motes", { capacity: 1200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.7;
    this.motes.uniforms.uEndSize.value = 0.18;
    this.motes.uniforms.uSizeIn.value = 0.07;
    this.motes.uniforms.uFadeIn.value = 0.09;
    this.motes.uniforms.uFadeOut.value = 0.42;

    // Cold breath sinking off the chain; not additive, so it hides the links behind it.
    this.haze = particles.get("soulchain.haze", { capacity: 900, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.haze.uniforms.uDrag.value = 2.1;
    this.haze.uniforms.uEndSize.value = 2.4;
    this.haze.uniforms.uSizeIn.value = 0.14;
    this.haze.uniforms.uFadeIn.value = 0.2;
    this.haze.uniforms.uFadeOut.value = 0.35;

    this.moteEmitter = new RateEmitter();
    this.hazeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.count + this.paths.liveCount;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.soulchain.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.soulchain.fadeTime);
  }

  /** The soul light breathes on the clock of the pulse along the links. */
  lightShimmer(): number {
    return 0.78 + 0.22 * Math.sin(this.age * settings.soulchain.soulPulseSpeed * Math.PI);
  }

  /** Where the chain leaves the caster's hand. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.soulchain;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** How much of the throw has been paid out, 0..1. */
  private get paid(): number {
    return this.phase === AbilityPhase.TRAVEL ? Math.max(0.001, this.u) : 1;
  }

  /** Both anchors, the chain's own frame (as the shader's) and this frame's sag. The sag
   * overshoots on the snap, so it's driven in metres and the strip is handed `taut = 0`. */
  private resolveChain(): void {
    const c = settings.soulchain;
    const paid = this.paid;

    this.handPoint(_from);
    this.pointAt(paid, _to);
    _to.y = lerp(c.handHeight, c.endHeight, paid);

    _dir.subVectors(_to, _from);
    const span = Math.max(_dir.length(), 1e-4);
    _dir.multiplyScalar(1 / span);
    if (Math.abs(_dir.y) > 0.9) _n1.set(1, 0, 0);
    else _n1.set(0, 1, 0);
    _n1.crossVectors(_dir, _n1).normalize();
    _n2.crossVectors(_dir, _n1).normalize();

    const taut = this.tautAt < 0 ? 0 : Easing.outBack(saturate((this.age - this.tautAt) / Math.max(0.02, c.tautTime)));
    // Scaled by the throw: the droop belongs to how much chain is in the air.
    this.sag = paid * (c.chainSag + (c.chainSagHeld - c.chainSag) * taut);
  }

  /** A point on the chain at `t` (0 the hand, 1 the far anchor): the shader's LINK curve, sway
   * and all. */
  private chainPoint(t: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.soulchain;
    out.lerpVectors(_from, _to, t);
    const k = Math.max(c.chainCurve, 0.01);
    const ck = Math.cosh(k);
    const bow = (ck - Math.cosh(k * (2 * t - 1))) / Math.max(ck - 1, 1e-4);
    out.y -= this.sag * bow;
    const sway = Math.sin(frame.uTime.value * c.chainSwingSpeed + this.seed) * c.chainSwing * Math.sin(t * Math.PI);
    return out.addScaledVector(_n1, sway);
  }

  /** The unit tangent at `t`, by a central difference on the same curve. */
  private chainTangent(t: number, out: THREE.Vector3): THREE.Vector3 {
    const h = 0.004;
    this.chainPoint(clamp(t - h, 0, 1), _sa);
    this.chainPoint(clamp(t + h, 0, 1), _sb);
    out.subVectors(_sb, _sa);
    return out.lengthSq() > 1e-12 ? out.normalize() : out.copy(_dir);
  }

  /** Walks the curve and fills the arc-length table; returns its total in metres. */
  private measureChain(): number {
    const arc = this.arc;
    this.chainPoint(0, _prev);
    arc[0] = 0;
    for (let i = 1; i <= ARC_SAMPLES; i++) {
      this.chainPoint(i / ARC_SAMPLES, _pos);
      arc[i] = arc[i - 1] + _pos.distanceTo(_prev);
      _prev.copy(_pos);
    }
    return arc[ARC_SAMPLES];
  }

  /** The curve parameter `s` metres along the chain. */
  private tAtArc(s: number): number {
    const arc = this.arc;
    const total = arc[ARC_SAMPLES];
    if (!(s > 0) || !(total > 1e-5)) return 0;
    if (s >= total) return 1;
    let i = 1;
    while (i < ARC_SAMPLES && arc[i] < s) i++;
    const lo = arc[i - 1];
    const hi = arc[i];
    const f = hi > lo ? (s - lo) / (hi - lo) : 0;
    return (i - 1 + f) / ARC_SAMPLES;
  }

  /** Threads the links along the curve. */
  private syncLinks(fade: number): number {
    const c = settings.soulchain;
    const g = settings.global;

    this.syncLinkGeometry();
    const arcLength = this.measureChain();

    // The link count falls out of the arc length: a deeper droop is a longer chain.
    const spacing = Math.max(0.02, this.builtLength * (1 - clamp(c.linkOverlap, 0, 0.9)));
    const count = clamp(Math.floor(arcLength / spacing), 1, MAX_LINKS);
    this.count = count;

    const breakAge = this.breakAt < 0 ? -1 : Math.max(0, this.age - this.breakAt);
    const breakStep = 1 / Math.max(0.1, c.breakRate);
    this.broken = breakAge < 0 ? 0 : clamp(Math.floor(breakAge / breakStep), 0, count);

    // The rattle dies away once the chain hangs still; full while it's thrown.
    const settled = this.tautAt < 0 ? 0 : Math.max(0, this.age - this.tautAt);
    const jangle = this.tautAt < 0 ? 1 : Math.exp(-c.rattleDecay * settled);
    const rattle = c.rattleAmp * jangle * g.randomness;
    const shiver = c.rattleSway * jangle * g.randomness;

    const time = frame.uTime.value;
    const dice = this.dice;
    const { fx1, fx2, fx3, fx4 } = this.linkAttributes;
    const life = Math.max(0.05, c.breakLife);

    for (let i = 0; i < count; i++) {
      const s = (i + 0.5) * spacing;
      const t = this.tAtArc(s);
      this.chainPoint(t, _pos);
      this.chainTangent(t, _tan);

      // The section frame, off the chain's own n1, so the twist keeps its phase as it bends.
      _ax.copy(_n1).addScaledVector(_tan, -_n1.dot(_tan));
      if (_ax.lengthSq() > 1e-8) _ax.normalize();
      else _ax.set(0, 1, 0).cross(_tan).normalize();
      _ay.crossVectors(_tan, _ax).normalize();

      const phase = dice[i * 4 + 3] * TAU;
      const roll = i * c.linkTwist + rattle * Math.sin(time * c.rattleRate + phase);

      // z is the hole's normal, x the long axis along the chain.
      _az.copy(_ax).multiplyScalar(Math.cos(roll)).addScaledVector(_ay, Math.sin(roll));
      _ax.copy(_tan);
      _ay.crossVectors(_az, _ax).normalize();

      _pos.addScaledVector(_az, shiver * Math.sin(time * c.rattleRate * 0.63 + phase * 1.7));

      // 0 is the far end: the first to let go.
      const j = count - 1 - i;
      const freeFor = breakAge < 0 ? -1 : breakAge - j * breakStep;

      let broke: number;
      if (freeFor <= 0) {
        broke = -1;
      } else if (freeFor >= life) {
        // Gone: collapsed to a point rather than shuffling the stations.
        broke = 1;
        _ax.set(0, 0, 0);
        _ay.set(0, 0, 0);
        _az.set(0, 0, 0);
      } else {
        broke = freeFor / life;
        // A closed form against the live settings.
        const bearing = dice[i * 4] * TAU;
        const pitch = (dice[i * 4 + 1] - 0.5) * c.breakSpread;
        _axis.copy(_az).multiplyScalar(Math.cos(bearing)).addScaledVector(_ay, Math.sin(bearing)).addScaledVector(_ax, pitch);
        if (_axis.lengthSq() > 1e-8) _axis.normalize();
        else _axis.copy(_az);

        _pos.addScaledVector(_axis, c.breakSpeed * freeFor);
        _pos.y += 0.5 * c.breakGravity * freeFor * freeFor;

        _q.setFromAxisAngle(_axis, c.breakSpin * freeFor);
        _ax.applyQuaternion(_q);
        _ay.applyQuaternion(_q);
        _az.applyQuaternion(_q);
      }

      fx1.setXYZW(i, _ax.x, _ax.y, _ax.z, _pos.x);
      fx2.setXYZW(i, _ay.x, _ay.y, _ay.z, _pos.y);
      fx3.setXYZW(i, _az.x, _az.y, _az.z, _pos.z);
      fx4.setX(i, count > 1 ? i / (count - 1) : 0);
      fx4.setZ(i, broke);
    }

    this.linkGeometry.instanceCount = count;
    fx1.needsUpdate = true;
    fx2.needsUpdate = true;
    fx3.needsUpdate = true;
    fx4.needsUpdate = true;

    syncGhostIron(this.links, saturate(c.linkOpacity * fade * g.opacity));
    this.links.mesh.visible = fade > 0.02 && c.linkOpacity > 0.001;
    return arcLength;
  }

  /** The spirit thread the links are strung on, and the fray at the broken end. */
  private syncTether(fade: number): void {
    const c = settings.soulchain;
    const g = settings.global;
    const look = this.look;

    look.width = c.tetherWidth;
    look.glowWidth = c.tetherGlowWidth;
    look.glowOpacity = c.tetherGlowOpacity;
    look.jitter = c.tetherJitter;
    look.jitterScale = c.tetherJitterScale;
    look.octaves = c.tetherOctaves;
    look.jitterFalloff = c.tetherJitterFalloff;
    look.crawl = c.tetherCrawl;
    look.pinch = c.tetherPinch;
    look.restrike = c.tetherRestrike;
    look.flicker = c.tetherFlicker;
    look.flickerSpeed = c.tetherFlickerSpeed;
    look.strandFlash = c.tetherStrandFlash;
    look.coreSharp = c.tetherCoreSharp;
    look.glowFalloff = c.tetherGlowFalloff;
    look.softFade = c.tetherSoftFade;
    look.opacity = c.tetherOpacity;
    look.glow = c.tetherGlow;
    look.colorCore = c.colorTetherCore;
    look.colorInner = c.colorTetherInner;
    look.colorOuter = c.colorTetherOuter;
    look.colorHalo = c.colorTetherHalo;
    look.randomness = g.randomness;
    look.noiseStrength = g.noiseStrength;
    look.noiseFrequency = g.noiseFrequency;
    look.noiseSpeed = g.noiseSpeed;
    look.opacityScale = g.opacity;
    look.glowScale = g.glow;

    // The thread retracts with the links rather than hanging on past them.
    const remaining = this.count > 0 ? saturate((this.count - this.broken) / this.count) : 0;

    const tether = this.paths.role(0);
    tether.count = Math.max(0, Math.round(c.tetherCount));
    tether.style(c.tetherKink, 1, 1, 1);
    tether.ends(0.02, 0.04, 0.12, 0.12);
    // `taut` is 0: the collapse is already in the sag.
    tether.link(_from, _to, this.sag, c.chainCurve, c.chainSwing, c.chainSwingSpeed, 0, c.tetherSpread);
    tether.draw(remaining, c.tetherTipLength, -1e4, c.tetherTipGlow);

    const fray = this.paths.role(1);
    if (this.broken > 0 && remaining > 0.001) {
      const t = this.tAtArc(this.arc[ARC_SAMPLES] * remaining);
      this.chainPoint(t, _frayA);
      this.chainTangent(t, _frayB);
      _frayB.multiplyScalar(c.frayReach).add(_frayA);

      fray.count = Math.max(1, Math.round(c.frayCount));
      fray.style(c.frayKink, c.frayWidth, c.frayDim, 1);
      fray.ends(0.02, 0.6, 0.05, 0.9);
      fray.crack(_frayA, _frayB, c.frayAngle, c.frayLength, c.frayFalloff, c.fraySpread, c.frayStart, c.fraySag, c.frayForkBias);
      fray.draw(2, c.tetherTipLength, -1e4, c.tetherTipGlow);
    } else {
      fray.retire();
    }

    this.paths.sync(look, fade, this.seed);
  }

  private syncParticles(): void {
    const c = settings.soulchain;
    const g = settings.global;

    this.shards.setGradient(getColor(c.colorShardA), getColor(c.colorShardB), getColor(c.colorShardC), getColor(c.colorShardD));
    this.shards.uniforms.uGravity.value.set(0, c.shardGravity, 0);
    this.shards.uniforms.uSizeScale.value = c.shardSize * g.particleSize * 7;
    this.shards.uniforms.uLifeScale.value = g.particleLifetime;
    this.shards.uniforms.uSpeedScale.value = g.particleSpeed;
    this.shards.uniforms.uOpacity.value = g.opacity;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 1.2 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.haze.setGradient(getColor(c.colorHazeA), getColor(c.colorHazeB), getColor(c.colorHazeC), getColor(c.colorHazeD));
    this.haze.uniforms.uGravity.value.set(0, c.hazeRise, 0);
    this.haze.uniforms.uSizeScale.value = c.hazeSize * g.particleSize;
    this.haze.uniforms.uLifeScale.value = c.hazeLifetime * 0.5 * g.particleLifetime;
    this.haze.uniforms.uSpeedScale.value = c.hazeSpeed * g.particleSpeed;
    this.haze.uniforms.uOpacity.value = c.hazeOpacity * g.opacity;
    this.haze.uniforms.uTurbulence.value = 0.3 * g.turbulence;
  }

  /** Soul motes off the length of the chain, and cold haze under it. */
  private chainFx(dt: number, scale: number): void {
    const c = settings.soulchain;
    const g = settings.global;
    const time = frame.uTime.value;

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      this.chainPoint(rand(), _pos);
      _emit.position = _pos;
      _emit.radius = this.builtWidth * 1.5 + 0.05;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    const hazeCount = Math.round(this.hazeEmitter.tick(dt, c.hazeRate * scale) * g.particleCount);
    if (hazeCount > 0) {
      this.chainPoint(rand(), _pos);
      _emit.position = _pos;
      _emit.radius = this.builtLength * 2 + 0.2;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.hazeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.5;
      _emit.life = c.hazeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;
      this.haze.emit(hazeCount, _emit);
    }
  }

  /** Shards and a mote burst for every link that has parted since last frame. */
  private breakFx(): void {
    const c = settings.soulchain;
    const g = settings.global;
    if (this.broken <= this.brokenSeen) return;

    let budget = MAX_BREAKS_PER_FRAME;
    while (this.brokenSeen < this.broken && budget-- > 0) {
      const index = Math.max(0, this.count - 1 - this.brokenSeen);
      this.brokenSeen++;

      const s = (index + 0.5) * Math.max(0.02, this.builtLength * (1 - clamp(c.linkOverlap, 0, 0.9)));
      this.chainPoint(this.tAtArc(s), _pos);

      _emit.position = _pos;
      _emit.radius = this.builtWidth * 0.6;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.2).setY(0.8).normalize();
      _emit.speed = c.shardSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.7;
      _emit.life = c.shardLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 11;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.shards.emit(Math.round(c.shardPerBreak * g.particleCount), _emit);

      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed * 3;
      _emit.size = 0.11;
      _emit.life = c.moteLifetime;
      _emit.spin = 0;
      this.motes.emit(Math.round(6 * g.particleCount), _emit);
    }
    this.brokenSeen = Math.min(this.brokenSeen, this.count);
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.hazeEmitter.reset();
    this.tautAt = -1;
    this.breakAt = -1;
    this.brokenSeen = 0;
    this.broken = 0;

    // One set of dice per link slot, stable however many links the sag makes.
    this.seed = rand() * 100;
    const fx4 = this.linkAttributes.fx4;
    for (let i = 0; i < MAX_LINKS; i++) {
      this.dice[i * 4] = rand();
      this.dice[i * 4 + 1] = rand();
      this.dice[i * 4 + 2] = rand();
      this.dice[i * 4 + 3] = rand();
      fx4.setY(i, hash11(this.seed + i * 3.77));
    }
    fx4.needsUpdate = true;

    this.paths.visible = true;
    this.resolveChain();
    this.syncLinks(1);
    this.syncTether(1);
    this.syncParticles();
  }

  onTravel(dt: number): void {
    const c = settings.soulchain;
    this.resolveChain();
    this.syncLinks(1);
    this.syncTether(1);
    this.syncParticles();
    this.chainFx(dt, 1);

    // The light rides the travelling end.
    this.position.copy(_to);
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.soulchain;
    const g = settings.global;

    this.tautAt = this.age;
    this.resolveChain();

    this.pointAt(1, _pos);
    _pos.y = c.endHeight;
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.55,
      intensity: c.burstIntensity,
      opacity: 0.8,
      fresnel: 1.8,
      displace: 0.4,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.pointAt(1, _dir);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _dir, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.55,
      width: 0.05,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // The jangle: motes thrown off the chain the instant the slack goes.
    this.chainPoint(randRange(0.3, 0.9), _pos);
    _emit.position = _pos;
    _emit.radius = Math.max(0.5, this.length * 0.28);
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.moteSpeed * 4;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.7;
    _emit.life = c.moteLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.motes.emit(Math.round(70 * g.particleCount), _emit);

    this.ctx.shake.add(c.snapShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorSnapFlash), c.snapFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.8 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // 0..1 the chain hangs taut and rattles, 1..2 it comes apart.
    if (t > 1 && this.breakAt < 0) this.breakAt = this.age;

    const dying = saturate(t - 1);
    // The links leave one at a time; only the last fifth is a fade.
    const fade = 1 - Easing.inCubic(saturate((dying - 0.8) / 0.2));

    this.resolveChain();
    this.syncLinks(fade);
    this.syncTether(fade);
    this.syncParticles();
    this.breakFx();
    this.chainFx(dt, fade * (t <= 1 ? 0.7 : 0.35));

    this.position.copy(_to);
  }

  onDestroy(): void {
    this.linkGeometry.instanceCount = 0;
    this.links.mesh.visible = false;
    this.paths.clear();
    this.paths.visible = false;
    this.count = 0;
    this.broken = 0;
    this.brokenSeen = 0;
    this.tautAt = -1;
    this.breakAt = -1;
  }

  dispose(): void {
    this.paths.dispose();
    super.dispose();
  }
}
