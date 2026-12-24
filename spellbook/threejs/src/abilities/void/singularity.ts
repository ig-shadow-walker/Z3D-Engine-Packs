// Singularity: a gravity well opened over the aimed circle.
//
// Three beats: it forms as a seed thrown downrange, pulls for a long couple of seconds while
// everything nearby winds inward, then inverts: the lens flips sign for a moment and everything
// is thrown back out. The lens (a Distortion LENS bending the frame round the well) is the spell;
// the streams fall in on a closed-form orbit, the horizon is a disc darker than what it covers,
// dust motes on a contracting lattice wind in, and the floor opens into a funnel under it.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createBoltRibbonGeometry } from "../../geometry";
import { horizonShape, infallShape, syncHorizon, syncInfall, type WellState } from "../../materials/singularity";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import type { Shape } from "../../wesl";
import { DistortionFacing, DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { LeadPath, Silhouette, Swarm, swarmParams } from "../../vfx/swarm";

/** The most infall streams. */
const MAX_STREAMS = 160;
/** Samples along one stream's tail. */
const TRAIL_NODES = 22;
/** The most dust motes. */
const MAX_MOTES = 288;

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _floor = new THREE.Vector3();
const _lens: DistortionParams = {};
const _ground = groundFieldParams();
const _flock = swarmParams();

export default class Singularity extends Ability {
  private streamGeometry!: THREE.InstancedBufferGeometry;
  private streams!: Shape;
  private horizon!: Shape;
  private lens!: DistortionField;
  private funnel!: GroundField;
  private motes!: Swarm;
  private dust!: ParticleSystem;
  private shards!: ParticleSystem;
  private sparks!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private shardEmitter!: RateEmitter;
  /** Rolled each cast so no two wells draw the same disc. */
  private seed = 0;
  /** The collapse has fired. */
  private inverted = false;
  private streamCount = 1;
  /** The cast's beats, all 0..1, refilled every frame: how much of the well exists, how far
   * through the pull, the collapse impulse, the outward throw, the master opacity. */
  private b = { open: 0, pull: 0, flip: 0, blow: 0, fade: 1 };
  private state!: WellState;

  createShaders(): void {
    // The infall: one ribbon a stream, one draw.
    this.streamGeometry = createBoltRibbonGeometry(TRAIL_NODES, MAX_STREAMS);
    this.streams = this.shape(infallShape(this.streamGeometry));
    this.streams.mesh.renderOrder = 11;

    // The horizon, drawn over the streams so they end at it.
    this.horizon = this.shape(horizonShape());
    this.horizon.mesh.renderOrder = 13;

    this.lens = new DistortionField({ mode: DistortionMode.LENS, facing: DistortionFacing.BILLBOARD, name: "Singularity:lens" });
    this.group.add(this.lens.object3D);
    this.shapes.push(...this.lens.shapes);

    this.funnel = new GroundField(this.group, { mode: GroundMode.FUNNEL, additive: false, name: "Singularity:funnel" });
    this.funnel.setVisible(false);

    this.motes = new Swarm(this, { capacity: MAX_MOTES, silhouette: Silhouette.MOTE, additive: true, renderOrder: 12 });

    this.state = { centre: new THREE.Vector3(), age: 0, seed: 0, open: 0, pull: 0, blow: 0, fade: 1, count: 1 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Dust on the particles' swirl path: the offset from the well contracts over a mote's life,
    // so each runs an inward spiral. Emitted at rest so the anchor doesn't drift.
    this.dust = particles.get("singularity.dust", { capacity: 2400, shape: ParticleShape.SOFT, additive: true, swirl: true, softFade: 0.4 });
    this.dust.uniforms.uDrag.value = 1.2;
    this.dust.uniforms.uEndSize.value = 0.35;
    this.dust.uniforms.uSizeIn.value = 0.1;
    this.dust.uniforms.uFadeIn.value = 0.12;
    this.dust.uniforms.uFadeOut.value = 0.45;

    // Chips torn off the floor: lit, silhouetted against the glow.
    this.shards = particles.get("singularity.shards", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.shards.uniforms.uDrag.value = 0.4;
    this.shards.uniforms.uEndSize.value = 0.7;
    this.shards.uniforms.uFadeOut.value = 0.6;

    // What the collapse spits back out.
    this.sparks = particles.get("singularity.sparks", { capacity: 1600, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.1;
    this.sparks.uniforms.uEndSize.value = 0.2;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.4;

    this.dustEmitter = new RateEmitter();
    this.shardEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.streamCount + this.motes.count;
  }

  /** Form and pull share the impact phase; the collapse owns the fade. */
  get impactDuration(): number {
    const c = settings.singularity;
    return Math.max(0.05, (c.formTime + c.pullTime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    const c = settings.singularity;
    return Math.max(0.05, c.invertTime + c.throwTime);
  }

  /** The well breathes slowly. */
  lightShimmer(): number {
    const c = settings.singularity;
    return 1 - c.lightBreathe * (0.5 - 0.5 * Math.cos(this.age * c.lightBreatheRate));
  }

  /** Where the well hangs: a seed riding the front low, then at `wellHeight` over the circle. */
  private wellPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.singularity;
    const s = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    this.pointAt(s, out);
    out.y = lerp(c.launchHeight, c.wellHeight, Easing.outQuad(s));
    return out;
  }

  /** The floor point under the well. */
  private floorPoint(out: THREE.Vector3): THREE.Vector3 {
    const s = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    return this.pointAt(s, out);
  }

  /** The beats from the phase clock: `t` 0..1 through the impact phase, then 1..2 through the
   * fade. The splits are fractions of their own phase, so the lifetime setting stretches the
   * pull without sliding the form. */
  private resolveBeats(t: number): void {
    const c = settings.singularity;
    const b = this.b;

    if (this.phase === AbilityPhase.TRAVEL) {
      b.open = c.seedOpen * Easing.outQuad(this.u);
      b.pull = 0;
      b.flip = 0;
      b.blow = 0;
      b.fade = 1;
      return;
    }

    if (t <= 1) {
      const formFrac = saturate(c.formTime / Math.max(c.formTime + c.pullTime, 1e-3));
      const f = saturate(t / Math.max(formFrac, 1e-3));
      b.open = lerp(c.seedOpen, 1, Easing.outCubic(f));
      b.pull = saturate((t - formFrac) / Math.max(1 - formFrac, 1e-3));
      b.flip = 0;
      b.blow = 0;
      b.fade = 1;
      return;
    }

    const flipFrac = saturate(c.invertTime / Math.max(c.invertTime + c.throwTime, 1e-3));
    const s = saturate(t - 1);
    // The impulse: 1 on the frame the well lets go, gone `invertTime` later.
    b.flip = 1 - saturate(s / Math.max(flipFrac, 1e-3));
    b.blow = Easing.outCubic(s);
    b.open = 1;
    b.pull = 1;
    // The well holds through the whole flip and only then dies.
    b.fade = 1 - Easing.inCubic(saturate((s - flipFrac) / Math.max(1 - flipFrac, 1e-3)));
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.shardEmitter.reset();
    this.inverted = false;

    this.seed = rand() * 100;
    this.motes.roll(this.seed);

    this.lens.visible = true;
    this.funnel.setVisible(true);
    this.funnel.clearMarks();

    this.resolveBeats(0);
    this.sync();
    this.castFx();
  }

  /** Everything that draws, from the settings and the beats; every part gets the same centre. */
  private sync(): void {
    const c = settings.singularity;
    const b = this.b;
    const state = this.state;

    this.wellPoint(state.centre);
    state.age = this.age;
    state.seed = this.seed;
    state.open = b.open;
    state.pull = b.pull;
    state.blow = b.blow;
    state.fade = b.fade;

    this.streamCount = Math.max(1, Math.min(MAX_STREAMS, Math.round(c.streams)));
    state.count = this.streamCount;
    this.streamGeometry.instanceCount = this.streamCount;
    this.streams.mesh.visible = true;
    syncInfall(this.streams, state);

    this.horizon.mesh.visible = true;
    syncHorizon(this.horizon, state);

    this.syncLens();
    this.syncFunnel();
    this.syncMotes();
    this.syncParticles();

    // The light lives on the well.
    this.position.copy(state.centre);
  }

  /** The lens. Its falloff is metres in its own plane, and the quad is exactly twice it. */
  private syncLens(): void {
    const c = settings.singularity;
    const b = this.b;

    const radius = c.lensRadius * c.zoneRadius * lerp(c.lensSeed, 1, b.open);
    _lens.width = radius * 2;
    _lens.height = radius * 2;
    _lens.radius = radius;
    _lens.window = c.lensWindow;
    _lens.core = c.lensCore;
    _lens.maxOffset = c.lensMax;

    // A power on the open beat: the lens deepens rather than dissolving in.
    const ramp = Math.pow(saturate(b.open), Math.max(0.05, c.lensCurve));
    _lens.strength = c.lensStrength * ramp * (1 + c.lensPull * b.pull) * (1 + c.lensBurst * b.flip) * b.fade;
    _lens.swirl = c.lensSwirl * (1 + c.lensSwirlPull * b.pull);

    // The sign flips on the collapse: sampling inward magnifies.
    const flipping = c.lensFlips && b.flip > 0.001;
    _lens.invert = flipping || c.lensInverted ? 1 : 0;
    _lens.fold = c.lensFold;

    _lens.depthReject = c.lensDepthReject;
    _lens.depthFade = c.lensDepthFade;
    _lens.perspective = c.lensPerspective;
    _lens.perspectiveRef = c.lensPerspectiveRef;
    _lens.opacity = c.lensOpacity * b.fade;
    _lens.seed = this.seed;

    this.lens.setAnchor(this.state.centre);
    this.lens.update(_lens);
  }

  /** The hole the well pulls the floor into; it deepens as the pull tightens. */
  private syncFunnel(): void {
    const c = settings.singularity;
    const g = settings.global;
    const b = this.b;

    _ground.centre = this.floorPoint(_floor);
    _ground.yaw = 0;
    _ground.height = c.funnelHeight;
    _ground.radius = c.funnelRadius * c.zoneRadius * lerp(c.funnelSeed, 1, b.open);
    _ground.grow = Easing.outCubic(saturate(b.open));
    _ground.recede = Easing.inQuad(saturate(1 - b.fade));
    _ground.fade = b.fade;
    _ground.seed = this.seed;

    _ground.edge = c.funnelEdge;
    _ground.ragged = c.funnelRagged;
    _ground.raggedScale = c.funnelRaggedScale;
    _ground.warp = c.funnelWarp;

    _ground.relief = c.funnelRelief;
    _ground.parallax = c.funnelParallax;
    _ground.cell = c.funnelCell;
    _ground.cellJitter = c.funnelCellJitter;
    _ground.seam = c.funnelSeam;
    _ground.thickness = c.funnelThickness;
    _ground.lift = c.funnelLift;
    _ground.depth = c.funnelDepth * lerp(1, c.funnelDeepen, b.pull);
    _ground.sharp = c.funnelSharp;
    _ground.detail = c.funnelDetail;

    _ground.additive = false;
    _ground.emissive = c.funnelEmissive;
    _ground.opacity = c.funnelOpacity;
    _ground.depthFade = c.funnelDepthFade;
    _ground.colorBase = c.colorFunnelBase;
    _ground.colorEdge = c.colorFunnelEdge;
    _ground.colorGlow = c.colorFunnelGlow;
    _ground.colorDeep = c.colorFunnelDeep;

    _ground.noiseStrength = g.noiseStrength;
    _ground.noiseFrequency = g.noiseFrequency;
    _ground.noiseSpeed = g.noiseSpeed;
    _ground.opacityScale = g.opacity;

    this.funnel.update(_ground);
  }

  /** The dust: a lattice about the well (the POINT lead is the far end of the cast line) whose
   * spacing contracts on the pull and is thrown out on the collapse. */
  private syncMotes(): void {
    const c = settings.singularity;
    const g = settings.global;
    const b = this.b;
    const p = _flock;

    p.count = Math.round(c.moteCount * g.particleCount);
    p.leadMode = LeadPath.POINT;
    p.endHeight = c.wellHeight;

    p.latticeX = c.moteLatticeX;
    p.latticeY = c.moteLatticeY;
    p.latticeZ = c.moteLatticeZ;

    const squeeze = lerp(1, c.moteCollapse, Easing.inOutCubic(b.pull));
    const eject = 1 + c.moteEject * b.blow;
    p.spacingSide = c.moteSpacing * squeeze * eject;
    p.spacingUp = c.moteSpacingUp * squeeze * eject;
    p.jitter = c.moteJitter * squeeze * g.randomness;
    p.lag = c.moteLag;
    // Not ramped: it's a rate on the shared clock, so changing it mid-cast slews the flock.
    p.churn = c.moteChurn;
    p.breathe = c.moteBreathe;
    p.breatheRate = c.moteBreatheRate;
    p.wander = c.moteWander * g.turbulence;
    p.wanderScale = c.moteWanderScale * g.noiseFrequency;
    p.wanderSpeed = c.moteWanderSpeed * g.noiseSpeed;
    p.gather = c.moteGather;

    p.size = c.moteSize * g.particleSize;
    p.aspect = c.moteAspect;
    p.sizeJitter = c.moteSizeJitter * g.randomness;
    p.billboard = 1;
    p.bank = 0;
    p.bankMax = 0;
    p.dihedral = 0;
    p.flapRate = 0;
    p.curl = 0;
    p.edgeStretch = c.moteEdgeStretch;
    p.reveal = saturate(b.open);
    p.revealSpread = c.moteRevealSpread;

    p.silhouette = Silhouette.MOTE;
    p.edgeGain = 1;
    p.lit = 0;
    p.tint = c.moteTint;
    p.tintJitter = c.moteTintJitter;
    p.tintAlong = c.moteTintAlong;
    p.opacity = c.moteOpacity * g.opacity * b.fade;
    p.glow = c.moteGlow * g.glow;
    p.softFade = c.moteSoftFade;

    this.motes.setColors(c.colorMoteA, c.colorMoteB, c.colorMoteC, c.colorMoteD);
    this.motes.setBasis(this.origin, this.direction, this.side, this.length);
    this.motes.update(this.age, p);
  }

  /** The three particle systems, recoloured and rescaled every frame. */
  private syncParticles(): void {
    const c = settings.singularity;
    const g = settings.global;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize * 7;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uGlow.value = c.dustGlow * g.glow;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;
    // Radians a second about the well, and a negative expansion so the offset closes on it.
    this.dust.uniforms.uSwirl.value = c.dustSwirl * (1 + c.dustSwirlPull * this.b.pull);
    this.dust.uniforms.uSwirlExpand.value = c.dustContract;

    this.shards.setGradient(getColor(c.colorShardA), getColor(c.colorShardB), getColor(c.colorShardC), getColor(c.colorShardD));
    this.shards.uniforms.uGravity.value.set(0, c.shardGravity, 0);
    this.shards.uniforms.uSizeScale.value = c.shardSize * g.particleSize * 7;
    this.shards.uniforms.uLifeScale.value = c.shardLifetime * 0.5 * g.particleLifetime;
    this.shards.uniforms.uSpeedScale.value = g.particleSpeed;
    this.shards.uniforms.uOpacity.value = g.opacity;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.sparkGlow * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
  }

  /** The seed leaving the caster's hand. */
  private castFx(): void {
    const c = settings.singularity;
    const g = settings.global;

    this.wellPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.castBurstSize * 0.9,
      endRadius: c.castBurstSize * 0.15,
      life: 0.35,
      intensity: c.castBurstIntensity,
      opacity: 0.85,
      fresnel: 2.2,
      displace: 0.35,
      colorA: getColor(c.colorCastA),
      colorB: getColor(c.colorCastB),
      colorC: getColor(c.colorCastC),
    });

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  /** Dust drawn off the floor and chips torn out of it, both seeded on a ring at the disc's
   * outer radius. `scale`: thinned once the well is only holding. */
  private wellFx(dt: number, scale: number): void {
    const c = settings.singularity;
    const g = settings.global;
    const time = frame.uTime.value;
    const b = this.b;
    const rim = c.discOuter * c.zoneRadius * lerp(c.discSeed, 1, b.open);

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (dustCount > 0) {
      const bearing = rand() * TAU;
      const r = rim * randRange(c.dustRing, 1.15);
      _pos.copy(this.state.centre);
      _pos.x += Math.cos(bearing) * r;
      _pos.z += Math.sin(bearing) * r;
      _pos.y += randRange(-1, 1) * c.dustSpread;

      _emit.position = _pos;
      _emit.radius = c.dustSpread;
      // Anchored on the well: the swirl turns each particle's offset from it.
      _emit.anchor = this.state.centre;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = 0;
      _emit.speedVariance = 0;
      _emit.spread = 1;
      _emit.inherit = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.35;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }

    const shardCount = Math.round(this.shardEmitter.tick(dt, c.shardRate * scale) * g.particleCount);
    if (shardCount > 0) {
      const bearing = rand() * TAU;
      const r = rim * randRange(0.5, 1.3);
      this.floorPoint(_pos);
      _pos.x += Math.cos(bearing) * r;
      _pos.z += Math.sin(bearing) * r;
      _pos.y += 0.08;

      // Thrown at the well.
      _dir.copy(this.state.centre).sub(_pos).normalize();

      _emit.position = _pos;
      _emit.radius = c.shardSpread;
      _emit.anchor = null;
      _emit.direction = _dir;
      _emit.speed = c.shardSpeed;
      _emit.speedVariance = 0.5;
      _emit.spread = 0.35;
      _emit.inherit = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.65;
      _emit.life = c.shardLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = time;
      this.shards.emit(shardCount, _emit);
    }
  }

  onTravel(dt: number): void {
    this.resolveBeats(0);
    this.sync();
    this.wellFx(dt, settings.singularity.travelEmission);
    this.ctx.shake.rumble(settings.singularity.rumble * settings.global.cameraShake, dt);
  }

  /** The well opens. */
  onImpact(): void {
    const c = settings.singularity;
    const g = settings.global;

    this.resolveBeats(0);
    this.wellPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.formBurstSize * g.explosionIntensity,
      endRadius: c.formBurstSize * 0.12,
      life: 0.55,
      intensity: c.formBurstIntensity,
      opacity: 0.9,
      fresnel: 2.4,
      displace: 0.4,
      squash: 0.85,
      colorA: getColor(c.colorFormA),
      colorB: getColor(c.colorFormB),
      colorC: getColor(c.colorFormC),
    });

    // The ground snapping as the well seats.
    this.floorPoint(_pos);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.formRingRadius * g.explosionIntensity,
      life: 0.55,
      width: 0.07,
      intensity: c.formRingIntensity,
      colorA: getColor(c.colorRingA),
      colorB: getColor(c.colorRingB),
    });

    this.ctx.shake.add(c.formShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFormFlash), c.formFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.7 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // The collapse fires on the first frame of the fade, the frame the lens changes sign.
    if (t > 1 && !this.inverted) {
      this.inverted = true;
      this.invertFx();
    }

    this.resolveBeats(t);
    this.sync();

    const b = this.b;
    // Dust is drawn in right up to the flip, then stops dead.
    this.wellFx(dt, t <= 1 ? lerp(1, settings.singularity.holdEmission, b.pull) : 0);

    if (t <= 1) {
      this.ctx.shake.rumble(settings.singularity.rumble * (1 + b.pull * settings.singularity.rumblePull) * settings.global.cameraShake, dt);
    }
  }

  /** The well lets go and throws everything back out. */
  private invertFx(): void {
    const c = settings.singularity;
    const g = settings.global;
    const time = frame.uTime.value;

    this.wellPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.STORM, _pos, {
      radius: c.collapseSize * 0.15,
      endRadius: c.collapseSize * g.explosionIntensity,
      life: 0.8,
      intensity: c.collapseIntensity,
      opacity: 0.95,
      fresnel: 1.5,
      displace: 0.7,
      colorA: getColor(c.colorCollapseA),
      colorB: getColor(c.colorCollapseB),
      colorC: getColor(c.colorCollapseC),
    });

    _emit.position = _pos;
    _emit.radius = c.horizonRadius * 1.5;
    _emit.anchor = null;
    _emit.direction = _dir.set(0, 0.25, 0);
    _emit.speed = c.sparkSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 1;
    _emit.inherit = null;
    _emit.size = 0.2;
    _emit.sizeVariance = 0.75;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.collapseSparks * g.particleCount), _emit);

    // The same emit block again: the sizes' and lives' variance carry over.
    this.floorPoint(_pos);
    _emit.position = _pos;
    _emit.radius = c.discOuter * c.zoneRadius * 0.7;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.shardSpeed * c.collapseThrow;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.9;
    _emit.size = 0.15;
    _emit.life = c.shardLifetime * 1.4;
    _emit.spin = 12;
    this.shards.emit(Math.round(c.collapseShards * g.particleCount), _emit);

    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.collapseRingRadius * g.explosionIntensity,
      life: 0.7,
      width: 0.05,
      intensity: c.collapseRingIntensity,
      colorA: getColor(c.colorRingA),
      colorB: getColor(c.colorRingB),
    });
    this.ctx.decals.spawn(DecalType.CRACK, _pos, {
      radius: c.crackRadius,
      life: c.crackLife,
      width: c.crackBranches,
      intensity: c.crackIntensity,
      colorA: getColor(c.colorCrackA),
      colorB: getColor(c.colorCrackB),
    });

    this.ctx.shake.add(c.collapseShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorCollapseFlash), c.collapseFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 2 * g.explosionIntensity;
  }

  onDestroy(): void {
    this.lens.visible = false;
    this.funnel.setVisible(false);
    this.funnel.clearMarks();
    this.motes.reset();
    this.inverted = false;
    this.streamCount = 1;
    this.streamGeometry.instanceCount = 1;
    this.streams.u.uFade.value = 0;
    this.streams.u.uOpen.value = 0;
    this.horizon.u.uFade.value = 0;
  }

  dispose(): void {
    this.lens.dispose();
    this.funnel.dispose();
    this.motes.dispose();
    super.dispose();
  }
}
