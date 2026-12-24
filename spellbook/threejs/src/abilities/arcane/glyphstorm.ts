// Glyphstorm: a blizzard of written cards thrown down the line.
//
// The cards keep their own facing: `billboard` blends a card between its own frame and the
// camera's, and at 0.22 the formation's churn rolls every card through its own edge-on angle at
// its own moment, so the storm flickers. `edgeStretch` and `edgeGain` keep an edge-on card a
// bright line and not a gap.
//
// Three beats: the cards gather at the hand and are written in (`gather`, `reveal`); the lead
// runs down the line with the formation strung out behind it; through the impact the cards come
// down, flatten and go out in a wave while a hex lattice charges across the floor under them.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { LeadPath, Silhouette, Swarm, swarmParams } from "../../vfx/swarm";

/** The most cards: a little over the 13 x 8 x 4 lattice the spell ships with, so dragging
 * `cards` up finds the lattice's limit before this one. */
const MAX_CARDS = 384;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _lead = new THREE.Vector3();
const _swarm = swarmParams();
const _ground = groundFieldParams();

export default class Glyphstorm extends Ability {
  private swarm!: Swarm;
  private burn!: GroundField;
  private ink!: ParticleSystem;
  private sparks!: ParticleSystem;
  private inkEmitter!: RateEmitter;
  private sparkEmitter!: RateEmitter;
  /** The cast's age when the lattice took (below 0: not yet). */
  private tookAt = -1;
  /** The one thing a cast keeps. */
  private seed = 0;

  createShaders(): void {
    // Added light: a mark is ink on fire, and two cards over each other should get brighter.
    this.swarm = new Swarm(this, { capacity: MAX_CARDS, silhouette: Silhouette.CARD, additive: true, renderOrder: 12, name: "Glyphstorm:cards" });
    // Shaded, not added: the etch between the traces has to come out darker than the floor.
    this.burn = new GroundField(this.group, { mode: GroundMode.LATTICE, additive: false, renderOrder: 7, name: "Glyphstorm:lattice" });

    _swarm.leadMode = LeadPath.LINE;
    _swarm.silhouette = Silhouette.CARD;
    this.tookAt = -1;
    this.seed = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Ink: the loose marks that never made it onto a card.
    this.ink = particles.get("glyphstorm.ink", { capacity: 1200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.ink.uniforms.uDrag.value = 1.5;
    this.ink.uniforms.uEndSize.value = 0.3;
    this.ink.uniforms.uSizeIn.value = 0.08;
    this.ink.uniforms.uFadeIn.value = 0.1;
    this.ink.uniforms.uFadeOut.value = 0.45;

    // Sparks struck off a card as it touches the floor.
    this.sparks = particles.get("glyphstorm.sparks", { capacity: 1600, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.5;
    this.sparks.uniforms.uEndSize.value = 0.22;
    this.sparks.uniforms.uSizeIn.value = 0.03;
    this.sparks.uniforms.uFadeIn.value = 0.04;
    this.sparks.uniforms.uFadeOut.value = 0.5;

    this.inkEmitter = new RateEmitter();
    this.sparkEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.swarm.count;
  }

  /** The settle, then the lattice holding. */
  get impactDuration(): number {
    const c = settings.glyphstorm;
    return Math.max(0.05, (c.settleTime + c.lifetime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.glyphstorm.fadeTime);
  }

  /** Seconds the cards take to come down, on the phase's clock. */
  private get settleSpan(): number {
    return Math.max(0.02, settings.glyphstorm.settleTime * settings.global.lifetime);
  }

  /** A step down to `lightSettle` once the storm is on the floor, and no shimmer: the cards
   * blink enough. */
  lightShimmer(): number {
    const c = settings.glyphstorm;
    if (this.phase === AbilityPhase.TRAVEL) return 1;
    return this.tookAt >= 0 ? c.lightSettle : 1;
  }

  onSpawn(): void {
    this.inkEmitter.reset();
    this.sparkEmitter.reset();

    // The seed shifts the whole lattice, so two casts don't deal the same cards to the same cells.
    this.seed = rand() * 100;
    this.swarm.roll(this.seed);
    this.tookAt = -1;

    this.syncParticles();
    this.syncSwarm(0, 0);
    this.syncBurn(0, 0, 1);
    this.muzzleFx();
  }

  /** Where the cards are written out of. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.glyphstorm;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** The flock. `s`: 0..1 down the cast's line the lead has reached; `settle`: 0..1 through the
   * landing. */
  private syncSwarm(s: number, settle: number): void {
    const c = settings.glyphstorm;
    const g = settings.global;

    this.swarm.setBasis(this.origin, this.direction, this.side, this.length);
    this.swarm.setColors(c.colorCardA, c.colorCardB, c.colorCardC, c.colorCardD);

    const ease = Easing.outCubic(settle);

    _swarm.count = Math.min(MAX_CARDS, Math.max(0, Math.round(c.cards)));

    // The lead.
    _swarm.leadMode = LeadPath.LINE;
    _swarm.leadS = s;
    // So the shader can rewind the lead by each rank's lag. Zero once the storm has arrived: a
    // standing lead with a live rate would keep stringing the formation out.
    _swarm.leadRate = this.phase === AbilityPhase.TRAVEL ? (c.speed * g.speed) / Math.max(0.01, this.length) : 0;
    _swarm.leadRise = c.leadRise * (1 - ease);
    _swarm.handForward = c.handForward;
    _swarm.handSide = c.handSide;
    _swarm.handHeight = c.handHeight;
    _swarm.endHeight = lerp(c.flightHeight, c.settleHeight, ease);

    // The formation.
    _swarm.latticeX = c.latticeX;
    _swarm.latticeY = c.latticeY;
    _swarm.latticeZ = c.latticeZ;
    _swarm.spacingSide = c.spacingSide;
    // The formation flattens as it lands: the cards spread out across the floor.
    _swarm.spacingUp = c.spacingUp * lerp(1, c.settleSpacing, ease);
    _swarm.lag = c.lag;
    _swarm.jitter = c.formJitter * g.randomness;
    _swarm.churn = c.churn * lerp(1, c.settleChurn, ease);
    _swarm.breathe = c.breathe;
    _swarm.breatheRate = c.breatheRate;
    _swarm.wander = c.wander;
    _swarm.wanderScale = c.wanderScale * g.noiseFrequency;
    _swarm.wanderSpeed = c.wanderSpeed * g.noiseSpeed;
    _swarm.gather = lerp(lerp(c.gatherTight, c.gatherStorm, saturate(s / Math.max(1e-3, c.gatherRamp))), c.settleGather, ease);

    // The body.
    _swarm.size = c.cardSize;
    _swarm.aspect = c.cardAspect;
    _swarm.sizeJitter = c.cardSizeJitter * g.randomness;
    _swarm.billboard = c.billboard;
    _swarm.bank = c.bank;
    _swarm.bankMax = c.bankMax;
    _swarm.dihedral = c.dihedral;
    _swarm.flapRate = c.flapRate;
    _swarm.curl = c.curl;
    _swarm.edgeStretch = c.edgeStretch;
    _swarm.edgeGain = c.edgeGain;
    // Forward on the way out, backward on the way down: the wave that wrote the cards in takes
    // them away.
    _swarm.reveal = this.phase === AbilityPhase.TRAVEL ? saturate(s / Math.max(1e-3, c.revealRamp)) : 1 - saturate((settle - 0.45) / 0.55);
    _swarm.revealSpread = c.revealSpread;

    // The silhouette.
    _swarm.silhouette = Silhouette.CARD;
    _swarm.glyphWeight = c.glyphWeight;
    _swarm.glyphStrokes = Math.round(c.glyphStrokes);
    _swarm.cardFrame = c.cardFrame;
    _swarm.lit = c.cardLit;

    _swarm.tint = c.tint;
    _swarm.tintJitter = c.tintJitter;
    _swarm.tintAlong = c.tintAlong;
    _swarm.opacity = c.cardOpacity * g.opacity * (1 - c.settleDim * ease);
    _swarm.glow = c.cardGlow * g.glow;
    _swarm.softFade = c.cardSoft;

    this.swarm.update(this.age, _swarm);
  }

  /** The lattice. `grow`: 0..1 the charge crossing the footprint; `recede`: 0..1 the outside
   * eaten back; `fade`: 0..1 over everything. */
  private syncBurn(grow: number, recede: number, fade: number): void {
    const c = settings.glyphstorm;
    const g = settings.global;

    this.pointAt(1, _pos);
    _ground.centre = _pos;
    _ground.yaw = Math.atan2(this.direction.x, this.direction.z);
    _ground.height = c.burnHeight;
    _ground.radius = Math.max(0.1, c.burnRadius);

    _ground.grow = grow;
    _ground.recede = recede;
    _ground.fade = fade;
    _ground.seed = this.seed;

    _ground.edge = c.burnEdge;
    _ground.ragged = c.burnRagged;
    _ground.raggedScale = c.burnRaggedScale;
    _ground.warp = c.burnWarp;

    _ground.relief = c.burnRelief;
    _ground.normalStep = c.burnNormalStep;
    _ground.ambient = c.burnAmbient;
    _ground.wrap = c.burnWrap;
    _ground.specular = c.burnSpecular;
    _ground.gloss = c.burnGloss;
    _ground.parallax = c.burnParallax;

    _ground.cell = c.burnCell;
    _ground.cellJitter = c.burnCellJitter;
    _ground.seam = c.burnSeam;
    _ground.thickness = c.burnThickness;
    _ground.lift = c.burnLift;
    _ground.depth = c.burnDepth;
    _ground.speed = c.burnSpeed;

    _ground.additive = false;
    _ground.emissive = c.burnEmissive;
    _ground.opacity = c.burnOpacity;
    _ground.depthFade = c.burnDepthFade;
    _ground.colorBase = c.colorBurnBase;
    _ground.colorEdge = c.colorBurnEdge;
    _ground.colorGlow = c.colorBurnGlow;
    _ground.colorDeep = c.colorBurnDeep;

    _ground.noiseStrength = g.noiseStrength;
    _ground.noiseFrequency = g.noiseFrequency;
    _ground.noiseSpeed = g.noiseSpeed;
    _ground.opacityScale = g.opacity;

    this.burn.setVisible(grow > 0.001 && fade > 0.001);
    this.burn.update(_ground);
  }

  /** The particles' colours and scales, every frame. */
  private syncParticles(): void {
    const c = settings.glyphstorm;
    const g = settings.global;

    this.ink.setGradient(getColor(c.colorInkA), getColor(c.colorInkB), getColor(c.colorInkC), getColor(c.colorInkD));
    this.ink.uniforms.uGravity.value.set(0, c.inkRise, 0);
    this.ink.uniforms.uSizeScale.value = c.inkSize * g.particleSize * 7;
    this.ink.uniforms.uLifeScale.value = c.inkLifetime * 0.5 * g.particleLifetime;
    this.ink.uniforms.uSpeedScale.value = g.particleSpeed;
    this.ink.uniforms.uOpacity.value = g.opacity;
    this.ink.uniforms.uGlow.value = 1.0 * g.glow;
    this.ink.uniforms.uTurbulence.value = c.inkTurbulence * g.turbulence;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = 1.2 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
  }

  /** The knot of light the cards are written out of. */
  private muzzleFx(): void {
    const c = settings.glyphstorm;
    const g = settings.global;

    this.handPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.muzzleSize * 0.25,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.35,
      intensity: c.muzzleIntensity,
      opacity: 0.85,
      fresnel: 1.4,
      displace: 0.45,
      colorA: getColor(c.colorMuzzleA),
      colorB: getColor(c.colorMuzzleB),
      colorC: getColor(c.colorMuzzleC),
    });

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.35 * g.explosionIntensity;
  }

  /** Ink shed by the storm, and sparks struck off the landing: each rate times its scale. */
  private stormFx(dt: number, inkScale: number, sparkScale: number): void {
    const c = settings.glyphstorm;
    const g = settings.global;
    const time = frame.uTime.value;

    const inkCount = Math.round(this.inkEmitter.tick(dt, c.inkRate * inkScale) * g.particleCount);
    if (inkCount > 0) {
      // Off the lead, not the cast's line: the storm is strung out behind a point ahead of most
      // of it.
      this.swarm.leadPoint(_lead);
      _emit.position = _lead;
      _emit.radius = c.spacingSide * c.latticeX * 0.5;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.4).setY(0.4).normalize();
      _emit.speed = c.inkSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.7;
      _emit.life = c.inkLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.ink.emit(inkCount, _emit);
    }

    const sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * sparkScale) * g.particleCount);
    if (sparkCount > 0) {
      this.pointAt(1, _pos);
      _pos.y = c.settleHeight;
      _emit.position = _pos;
      _emit.radius = c.burnRadius * 0.7;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.16;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.sparks.emit(sparkCount, _emit);
    }
  }

  onTravel(dt: number): void {
    const c = settings.glyphstorm;

    this.syncParticles();
    this.syncSwarm(this.u, 0);
    this.syncBurn(0, 0, 1);
    this.stormFx(dt, saturate(this.u / Math.max(1e-3, c.revealRamp)), 0);

    // The light rides the lead, not the point on the floor under it.
    this.swarm.leadPoint(this.position);
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onFade(dt: number, t: number): void {
    const c = settings.glyphstorm;

    this.syncParticles();

    if (t <= 1) {
      // The cards come down, the lattice takes.
      const settle = saturate(this.impactTime / this.settleSpan);
      const started = this.impactTime - this.settleSpan * saturate(c.burnLead);
      const grow = saturate(started / Math.max(0.02, c.burnGrow));

      this.syncSwarm(1, settle);
      this.syncBurn(grow, 0, 1);
      this.stormFx(dt, 1 - settle * 0.8, settle < 1 ? 1 : 0.25);

      if (grow > 0 && this.tookAt < 0) {
        this.tookAt = this.age;
        this.ctx.flash.trigger(getColor(c.colorSettleFlash), c.settleFlash * settings.global.explosionIntensity);
        this.landFx();
      }

      this.pointAt(1, this.position);
      this.position.y = lerp(c.flightHeight, c.settleHeight, Easing.outCubic(settle));
      return;
    }

    // The lattice burns out: eaten back from the rim, a charge running out.
    const out = saturate(t - 1);
    this.syncSwarm(1, 1);
    this.syncBurn(1, Easing.inQuad(out), 1 - Easing.inCubic(out));
    this.stormFx(dt, 0, 0.2 * (1 - out));

    this.pointAt(1, this.position);
    this.position.y = c.settleHeight;
  }

  /** The moment the charge finds the floor. */
  private landFx(): void {
    const c = settings.glyphstorm;
    const g = settings.global;

    this.pointAt(1, _pos);
    _pos.y = c.settleHeight;

    _emit.position = _pos;
    _emit.radius = c.burnRadius * 0.5;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.sparkSpeed * 2.1;
    _emit.speedVariance = 0.9;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.22;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime * 1.5;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(c.sparkBurst * g.particleCount), _emit);

    this.ctx.shake.add(c.settleShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onDestroy(): void {
    this.swarm.reset();
    this.burn.setVisible(false);
    this.tookAt = -1;
  }

  dispose(): void {
    this.swarm.dispose();
    this.burn.dispose();
    super.dispose();
  }
}
